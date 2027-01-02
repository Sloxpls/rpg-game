use crate::gameplay::{ABSENCE, Cut, GameState, TICK, encode_input, encode_snapshot};
use crate::reliable;
use crate::{
    HOST_ID, Invitation, InviteError, InviteIssuer, Lobby, PROOF_LEN, PlayerId, PlayerInput,
    PlayerPose, RESUME, VehicleState, WorldSnapshot,
};
use iroh::{
    Endpoint, EndpointAddr, RelayMode,
    endpoint::{Connection, ConnectionError, QuicTransportConfig, presets},
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tokio::{
    sync::{oneshot, watch},
    time::{interval, timeout},
};

/// Identifies one game and protocol version. Peers connect only when their IDs match exactly.
/// Each consumer owns its ID and changes it when the session format becomes incompatible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SessionProtocol(&'static str);

impl SessionProtocol {
    /// Panics unless the ID has 1 to 255 bytes, the limit for a TLS ALPN name.
    /// Assign the result to a constant to check it at compile time.
    pub const fn new(id: &'static str) -> Self {
        assert!(
            !id.is_empty() && id.len() <= 255,
            "Session protocol ID must have 1 to 255 bytes"
        );
        Self(id)
    }
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const RELAY_TIMEOUT: Duration = Duration::from_secs(8);
/// Silence after which a connection counts as lost.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10);
const REASON_TIMEOUT: Duration = Duration::from_millis(250);
const RETRY_PAUSE: Duration = Duration::from_secs(1);

/// Reasons for closing a connection. Only the last one lets the guest come back.
const ENDED: u8 = 0;
const REJECTED: u8 = 1;
const REPLACED: u8 = 2;
const CUT: u8 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Connectivity {
    Internet,
    DirectOnly,
    /// Diagnostics only. Prevent a direct network path to exercise the relay.
    RelayOnly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathKind {
    Direct,
    Relay,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetworkError {
    Worker,
    Profile,
    AlreadyConnected,
    Bind,
    NoAddress,
    Connect,
    Timeout,
    Handshake,
    Full,
    Invite(InviteError),
}

impl std::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invite(error) => error.fmt(f),
            other => f.write_str(match other {
                Self::Profile => "Could not load player identity. Check the local profile.",
                Self::AlreadyConnected => "This player is already connected.",
                Self::Worker => "Could not start network worker",
                Self::Bind => "Could not open network endpoint",
                Self::NoAddress => "No usable network address",
                Self::Connect => "Connection failed (host offline, unreachable or incompatible)",
                Self::Timeout => "Connection timed out",
                Self::Handshake => "Network handshake failed",
                Self::Full => "Lobby is full",
                Self::Invite(_) => unreachable!(),
            }),
        }
    }
}

impl std::error::Error for NetworkError {}
impl From<InviteError> for NetworkError {
    fn from(error: InviteError) -> Self {
        Self::Invite(error)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetworkState {
    Starting,
    Hosting {
        relay_ready: bool,
    },
    HostConnected(PathKind),
    GuestConnected(PathKind),
    /// A guest lost the connection and tries to get its place back.
    Reconnecting,
    Disconnected,
    Failed(NetworkError),
    Stopped,
}

struct Snapshot {
    state: NetworkState,
    invite: Option<Invitation>,
}

enum Request {
    Host,
    Join(Invitation, Option<std::path::PathBuf>),
}

/// One background network worker. Dropping this handle cancels the session without
/// waiting on the rendering thread. The endpoint and its private key stay on the worker.
pub struct NetworkSession {
    updates: watch::Receiver<Snapshot>,
    game: Arc<Mutex<GameState>>,
    reliable: reliable::Handle,
    cancel: Option<oneshot::Sender<()>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl NetworkSession {
    pub fn host(
        protocol: SessionProtocol,
        connectivity: Connectivity,
    ) -> Result<Self, NetworkError> {
        Self::start(Request::Host, connectivity, protocol)
    }

    pub fn join(
        protocol: SessionProtocol,
        code: &str,
        connectivity: Connectivity,
    ) -> Result<Self, NetworkError> {
        Self::start(
            Request::Join(Invitation::parse(code)?, None),
            connectivity,
            protocol,
        )
    }

    /// Use a persistent endpoint only when the game explicitly opts in.
    pub fn join_with_profile(
        protocol: SessionProtocol,
        code: &str,
        connectivity: Connectivity,
        path: std::path::PathBuf,
    ) -> Result<Self, NetworkError> {
        Self::start(
            Request::Join(Invitation::parse(code)?, Some(path)),
            connectivity,
            protocol,
        )
    }

    /// Host-only binding between transient connection numbers and authenticated public IDs.
    pub fn peer_identities(&self) -> Vec<(PlayerId, String)> {
        self.game.lock().unwrap().identities()
    }

    fn start(
        request: Request,
        connectivity: Connectivity,
        protocol: SessionProtocol,
    ) -> Result<Self, NetworkError> {
        let (updates, receiver) = watch::channel(Snapshot {
            state: NetworkState::Starting,
            invite: None,
        });
        let (cancel, cancellation) = oneshot::channel();
        let game = Arc::new(Mutex::new(if matches!(request, Request::Host) {
            GameState::host()
        } else {
            GameState::default()
        }));
        let worker_game = game.clone();
        let (reliable, mut worker_reliable) = reliable::channels();
        let worker = thread::Builder::new()
            .name("game-network".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(runtime) = result {
                    runtime.block_on(run(
                        request,
                        connectivity,
                        protocol,
                        &updates,
                        cancellation,
                        &worker_game,
                        &mut worker_reliable,
                    ));
                    runtime.shutdown_timeout(Duration::from_secs(2));
                } else {
                    set_state(&updates, NetworkState::Failed(NetworkError::Worker));
                }
            })
            .map_err(|_| NetworkError::Worker)?;
        Ok(Self {
            updates: receiver,
            game,
            reliable,
            cancel: Some(cancel),
            worker: Some(worker),
        })
    }

    pub fn state(&self) -> NetworkState {
        let state = self.updates.borrow().state;
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
            && matches!(
                state,
                NetworkState::Starting
                    | NetworkState::Hosting { .. }
                    | NetworkState::HostConnected(_)
                    | NetworkState::GuestConnected(_)
                    | NetworkState::Reconnecting
            )
        {
            NetworkState::Failed(NetworkError::Worker)
        } else {
            state
        }
    }

    /// Return the private bearer code for an explicit clipboard copy.
    pub fn invite_code(&self) -> Result<String, NetworkError> {
        let update = self.updates.borrow();
        let invite = update.invite.as_ref().ok_or(InviteError::Unauthorized)?;
        if crate::unix_seconds()? >= invite.expires_at {
            return Err(InviteError::Expired.into());
        }
        Ok(invite.code())
    }

    pub fn lobby(&self) -> Lobby {
        self.game.lock().unwrap().lobby()
    }

    pub fn start_game(&self) -> bool {
        let mut game = self.game.lock().unwrap();
        if game.local_id != HOST_ID
            || !matches!(
                self.state(),
                NetworkState::Hosting { .. } | NetworkState::HostConnected(_)
            )
        {
            return false;
        }
        game.started = true;
        true
    }

    pub fn set_input(&self, input: PlayerInput) {
        let mut game = self.game.lock().unwrap();
        game.local_input = input;
        game.local_sampled = Some(Instant::now());
    }

    pub fn remote_inputs(&self) -> Vec<(PlayerId, PlayerInput)> {
        self.game.lock().unwrap().remote_inputs()
    }

    pub fn set_poses(&self, poses: Vec<PlayerPose>) {
        let mut game = self.game.lock().unwrap();
        if game.local_id == HOST_ID {
            game.snapshot.poses = poses;
        }
    }

    /// Machines and their drivers. At most `CAPACITY` with distinct IDs and distinct drivers.
    pub fn set_vehicles(&self, vehicles: Vec<VehicleState>) {
        let mut game = self.game.lock().unwrap();
        if game.local_id == HOST_ID {
            game.snapshot.vehicles = vehicles;
        }
    }

    /// Diagnostics only. Hold everything this side receives for a while, as a distant peer would.
    pub fn set_receive_delay(&self, delay: Duration) {
        self.game.lock().unwrap().receive_delay = delay;
    }

    /// How often a player lost the connection and came back. What was under way then is gone, so
    /// send again whatever has no answer yet. A guest knows only its own number.
    pub fn reconnections(&self, player: PlayerId) -> u32 {
        self.game.lock().unwrap().reconnections(player)
    }

    /// Diagnostics only. Cut this guest's connection and stay offline for a while. The host either
    /// notices at once or keeps believing in the old connection.
    pub fn cut_connection(&self, noticed: bool, offline: Duration) {
        self.game.lock().unwrap().cut = Some(Cut { noticed, offline });
    }

    /// Publish the state every guest should hold, such as inventories and the shared world.
    /// Guests always receive the newest state but can skip intermediate ones.
    /// Returns false on a guest or above `MAX_SHARED_STATE` bytes. The previous state then stays.
    #[must_use]
    pub fn set_shared_state(&self, state: Vec<u8>) -> bool {
        if state.len() > reliable::MAX_SHARED_STATE || !self.is_host() {
            return false;
        }
        self.reliable.shared.send_replace(state.into());
        true
    }

    /// The newest state from the host. Empty until the host has published one.
    pub fn shared_state(&self) -> Arc<[u8]> {
        self.reliable.shared.borrow().clone()
    }

    /// Queue a command for the host. Commands arrive once and in order while connected.
    /// Returns false on the host, above `MAX_COMMAND` bytes or while the queue is full.
    #[must_use]
    pub fn send_command(&self, command: Vec<u8>) -> bool {
        command.len() <= reliable::MAX_COMMAND
            && !self.is_host()
            && self.reliable.outgoing.try_send(command).is_ok()
    }

    /// Take the commands received since the last call, tagged with the authenticated sender.
    /// The sender may have left the lobby since. Validate every command before applying it.
    pub fn take_commands(&self) -> Vec<(PlayerId, Vec<u8>)> {
        let mut incoming = self.reliable.incoming.lock().unwrap();
        std::iter::from_fn(|| incoming.try_recv().ok()).collect()
    }

    /// Queue a message for one guest. Messages arrive once and in order while it is connected.
    /// Returns false for an unknown player, above `MAX_MESSAGE` bytes or while the queue is full.
    #[must_use]
    pub fn send_message(&self, to: PlayerId, message: Vec<u8>) -> bool {
        let outboxes = self.reliable.outboxes.lock().unwrap();
        message.len() <= reliable::MAX_MESSAGE
            && outboxes
                .get(&to)
                .is_some_and(|outbox| outbox.try_send(message).is_ok())
    }

    /// Take the messages from the host since the last call. A full queue pauses the host.
    pub fn take_messages(&self) -> Vec<Vec<u8>> {
        let mut messages = self.reliable.messages.lock().unwrap();
        std::iter::from_fn(|| messages.try_recv().ok()).collect()
    }

    fn is_host(&self) -> bool {
        self.game.lock().unwrap().local_id == HOST_ID
    }

    pub fn world_snapshot(&self) -> WorldSnapshot {
        self.game.lock().unwrap().snapshot.clone()
    }

    fn cancel(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            let _ = cancel.send(());
        }
    }

    /// Blocking shutdown for command-line callers and tests only.
    pub fn stop_and_join(mut self) -> Result<(), NetworkError> {
        self.cancel();
        self.worker.take().map_or(Ok(()), |worker| {
            worker.join().map_err(|_| NetworkError::Worker)
        })
    }
}

impl Drop for NetworkSession {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn set_state(updates: &watch::Sender<Snapshot>, state: NetworkState) {
    updates.send_if_modified(|snapshot| {
        if snapshot.state == state {
            return false;
        }
        snapshot.state = state;
        true
    });
}

fn profile_key(path: &std::path::Path) -> std::io::Result<iroh::SecretKey> {
    use std::{
        fs,
        io::{Error, ErrorKind, Write},
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes
            .try_into()
            .map_err(|_| Error::from(ErrorKind::InvalidData))?,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let mut bytes = [0u8; 32];
            getrandom::fill(&mut bytes).map_err(|_| Error::from(ErrorKind::Other))?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(path)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            bytes
        }
        Err(e) => return Err(e),
    };
    Ok(iroh::SecretKey::from_bytes(&bytes))
}

async fn run(
    request: Request,
    connectivity: Connectivity,
    protocol: SessionProtocol,
    updates: &watch::Sender<Snapshot>,
    mut cancellation: oneshot::Receiver<()>,
    game: &Arc<Mutex<GameState>>,
    reliable: &mut reliable::Worker,
) {
    let builder = Endpoint::builder(presets::Minimal)
        .relay_mode(match connectivity {
            Connectivity::Internet | Connectivity::RelayOnly => RelayMode::Default,
            Connectivity::DirectOnly => RelayMode::Disabled,
        })
        .alpns(if matches!(request, Request::Host) {
            vec![protocol.0.as_bytes().to_vec()]
        } else {
            vec![]
        })
        .transport_config(
            QuicTransportConfig::builder()
                .keep_alive_interval(Duration::from_secs(3))
                .max_idle_timeout(IDLE_TIMEOUT.try_into().ok())
                .build(),
        );
    let builder = if connectivity == Connectivity::RelayOnly {
        builder.clear_ip_transports()
    } else {
        builder
    };
    let builder = if let Request::Join(_, Some(path)) = &request {
        let Ok(key) = profile_key(path) else {
            set_state(updates, NetworkState::Failed(NetworkError::Profile));
            return;
        };
        builder.secret_key(key)
    } else {
        builder
    };
    let bind = builder.bind();
    let endpoint = tokio::select! {
        _ = &mut cancellation => { set_state(updates, NetworkState::Stopped); return; },
        result = timeout(CONNECT_TIMEOUT, bind) => match result {
            Ok(Ok(endpoint)) => endpoint,
            Ok(Err(_)) => { set_state(updates, NetworkState::Failed(NetworkError::Bind)); return; },
            Err(_) => { set_state(updates, NetworkState::Failed(NetworkError::Timeout)); return; },
        }
    };
    let result = tokio::select! {
        _ = &mut cancellation => Ok(NetworkState::Stopped),
        result = async {
            match request {
                Request::Host => host(&endpoint, connectivity, updates, game, reliable).await,
                Request::Join(invite,_) => join(&endpoint, invite, protocol.0.as_bytes(), updates, game, reliable).await,
            }
        } => result,
    };
    // Drop the invitation before closing the endpoint, so it cannot be copied during shutdown.
    updates.send_modify(|snapshot| {
        snapshot.invite = None;
        snapshot.state = result.unwrap_or_else(NetworkState::Failed);
    });
    let _ = timeout(Duration::from_secs(3), endpoint.close()).await;
}

// Iroh 1.7 serializes RelayUrl as a newtype but reads a plain URL string.
// Keep the rpg1 wire format readable by guests using the default RON decoder.
fn encode_address(address: &EndpointAddr) -> Result<String, NetworkError> {
    ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::UNWRAP_NEWTYPES)
        .to_string(address)
        .map_err(|_| NetworkError::NoAddress)
}

fn decode_address(encoded: &str) -> Result<EndpointAddr, InviteError> {
    if let Ok(address) = ron::from_str(encoded) {
        return Ok(address);
    }
    // Older hosts wrote Relay(("url")). Only unwrap that exact field,
    // then validate the entire endpoint with the same typed decoder.
    let mut fixed = String::new();
    let mut rest = encoded;
    while let Some((before, after)) = rest.split_once("Relay((\"") {
        let (url, tail) = after.split_once("\"))").ok_or(InviteError::Malformed)?;
        if url.contains('"') {
            return Err(InviteError::Malformed);
        }
        fixed.push_str(before);
        fixed.push_str("Relay(\"");
        fixed.push_str(url);
        fixed.push_str("\")");
        rest = tail;
    }
    if fixed.is_empty() {
        return Err(InviteError::Malformed);
    }
    fixed.push_str(rest);
    ron::from_str(&fixed).map_err(|_| InviteError::Malformed)
}

async fn host(
    endpoint: &Endpoint,
    connectivity: Connectivity,
    updates: &watch::Sender<Snapshot>,
    game: &Arc<Mutex<GameState>>,
    reliable: &reliable::Worker,
) -> Result<NetworkState, NetworkError> {
    // Do not wait indefinitely in a restrictive network. A direct-only invite is useful on LAN.
    if connectivity != Connectivity::DirectOnly {
        let _ = timeout(RELAY_TIMEOUT, endpoint.online()).await;
    }
    let mut address = endpoint.addr();
    if connectivity == Connectivity::DirectOnly {
        // Include loopback for deterministic local, separate-process development tests.
        for socket in endpoint.bound_sockets() {
            if socket.ip().is_unspecified() {
                let loopback = if socket.is_ipv4() {
                    std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
                } else {
                    std::net::IpAddr::V6(std::net::Ipv6Addr::LOCALHOST)
                };
                address = address.with_ip_addr(std::net::SocketAddr::new(loopback, socket.port()));
            }
        }
    }
    let relay_ready = address.relay_urls().next().is_some();
    if connectivity == Connectivity::RelayOnly && !relay_ready {
        return Err(NetworkError::NoAddress);
    }
    if !relay_ready && address.ip_addrs().next().is_none() {
        return Err(NetworkError::NoAddress);
    }
    let serialized = encode_address(&address)?;
    let mut issuer = InviteIssuer::default();
    let invite = issuer.issue(serialized.clone())?;
    let mut renew_at = tokio::time::Instant::now() + crate::INVITE_LIFETIME;
    updates.send_modify(|snapshot| {
        snapshot.invite = Some(invite);
        snapshot.state = NetworkState::Hosting { relay_ready };
    });
    let mut peers = tokio::task::JoinSet::new();
    let mut connections = BTreeMap::<PlayerId, Connection>::new();
    let mut absences = interval(RETRY_PAUSE);
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(renew_at) => {
                // A new invitation does not disconnect already admitted players.
                let next = issuer.issue(serialized.clone())?;
                updates.send_modify(|snapshot| snapshot.invite = Some(next));
                renew_at = tokio::time::Instant::now() + crate::INVITE_LIFETIME;
            }
            _ = absences.tick() => game.lock().unwrap().expire(Instant::now()),
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else { break; };
                let Ok(Ok(connection)) = timeout(HANDSHAKE_TIMEOUT, incoming).await else { continue; };
                match timeout(HANDSHAKE_TIMEOUT, authenticate(&connection, &issuer, game)).await {
                    Ok(Ok(Some((id, number)))) => {
                        if let Some(old) = connections.insert(id, connection.clone()) {
                            old.close(REPLACED.into(), b"replaced");
                        }
                        set_state(updates, NetworkState::HostConnected(path_kind(&connection)));
                        let shared = game.clone();
                        let updates = updates.clone();
                        let state = reliable.shared.subscribe();
                        let commands = reliable.incoming.clone();
                        let messages = reliable::outbox(&reliable.outboxes, id);
                        peers.spawn(async move {
                            tokio::select! {
                                _ = host_peer(&connection, id, &shared, &updates) => {}
                                _ = reliable::publish(&connection, state, messages) => {}
                                _ = reliable::receive_commands(&connection, id, &commands, &shared) => {}
                            }
                            let lost = was_lost(&connection).await;
                            connection.close(ENDED.into(), b"session ended");
                            (id, number, lost)
                        });
                    }
                    _ => connection.close(REJECTED.into(), b"invitation rejected"),
                }
            }
            result = peers.join_next(), if !peers.is_empty() => {
                if let Some(Ok((id, number, lost))) = result
                    && game.lock().unwrap().disconnect(id, number, lost)
                {
                    connections.remove(&id);
                    reliable.outboxes.lock().unwrap().remove(&id);
                }
                if peers.is_empty() { set_state(updates, NetworkState::Hosting { relay_ready }); }
            }
        }
    }
    issuer.revoke();
    Ok(NetworkState::Stopped)
}

async fn authenticate(
    connection: &Connection,
    issuer: &InviteIssuer,
    game: &Arc<Mutex<GameState>>,
) -> Result<Option<(PlayerId, u32)>, NetworkError> {
    let (mut send, mut receive) = connection
        .accept_bi()
        .await
        .map_err(|_| NetworkError::Handshake)?;
    let proof = receive
        .read_to_end(PROOF_LEN)
        .await
        .map_err(|_| NetworkError::Handshake)?;
    // Proven by the handshake of the encrypted connection.
    let identity = connection.remote_id().to_string();
    let resumes = proof.len() == PROOF_LEN && proof[0] == RESUME;
    let admission = if resumes {
        let place = game.lock().unwrap().resume(&identity);
        place.ok_or(InviteError::Unauthorized.into())
    } else {
        let result = issuer.authorize(&proof).map_err(NetworkError::Invite);
        result.and_then(|_| game.lock().unwrap().admit_authenticated(identity))
    };
    let id = admission.ok();
    let number = id.map_or(0, |id| game.lock().unwrap().reconnections(id));
    let response = match admission {
        Ok(_) => 0,
        Err(NetworkError::Full) => 4,
        Err(NetworkError::AlreadyConnected) => 5,
        Err(NetworkError::Invite(InviteError::Expired)) => 1,
        Err(NetworkError::Invite(InviteError::UnsupportedVersion)) => 2,
        Err(_) => 3,
    };
    // A cancelled or failed handshake must not leak capacity.
    let mut reservation = Reservation {
        game,
        id,
        number,
        resumes,
    };
    let mut bytes = vec![response];
    if let Some(id) = id {
        bytes.extend(id.to_le_bytes());
    }
    send.write_all(&bytes)
        .await
        .map_err(|_| NetworkError::Handshake)?;
    send.finish().map_err(|_| NetworkError::Handshake)?;
    if id.is_none() {
        let _ = timeout(Duration::from_secs(1), connection.closed()).await;
    }
    reservation.id = None;
    Ok(id.map(|id| (id, number)))
}

struct Reservation<'a> {
    game: &'a Arc<Mutex<GameState>>,
    id: Option<PlayerId>,
    number: u32,
    /// Someone who failed to come back may try again.
    resumes: bool,
}
impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            let mut game = self.game.lock().unwrap();
            game.disconnect(id, self.number, self.resumes);
        }
    }
}

/// Whether a connection broke. Otherwise one side ended it on purpose.
async fn was_lost(connection: &Connection) -> bool {
    // A stream can end a moment before the connection knows why.
    match timeout(REASON_TIMEOUT, connection.closed()).await {
        Err(_) | Ok(ConnectionError::LocallyClosed) => false,
        Ok(ConnectionError::ApplicationClosed(close)) => close.error_code == CUT.into(),
        Ok(_) => true,
    }
}

async fn join(
    endpoint: &Endpoint,
    invite: Invitation,
    protocol: &'static [u8],
    updates: &watch::Sender<Snapshot>,
    game: &Arc<Mutex<GameState>>,
    reliable: &mut reliable::Worker,
) -> Result<NetworkState, NetworkError> {
    let address = decode_address(invite.address())?;
    if address.ip_addrs().next().is_none() && address.relay_urls().next().is_none() {
        return Err(NetworkError::NoAddress);
    }
    let connection = timeout(CONNECT_TIMEOUT, endpoint.connect(address.clone(), protocol))
        .await
        .map_err(|_| NetworkError::Timeout)?
        .map_err(|_| NetworkError::Connect)?;
    let result = timeout(
        HANDSHAKE_TIMEOUT,
        request_authorization(&connection, &invite.proof()),
    )
    .await
    .map_err(|_| NetworkError::Timeout)?;
    let id = match result {
        Ok(id) => id,
        Err(error) => {
            connection.close(REJECTED.into(), b"join failed");
            return Err(error);
        }
    };
    game.lock().unwrap().local_id = id;
    let mut connection = connection;
    let mut sequence = 0;
    loop {
        let next = {
            let mut streams = std::pin::pin!(async {
                tokio::select! {
                    _ = reliable::receive(&connection, &reliable.shared, &reliable.messages, game) => {}
                    _ = reliable::send_commands(&connection, &mut reliable.outgoing) => {}
                }
            });
            let cut = tokio::select! {
                cut = guest_peer(&connection, game, updates, &mut sequence) => cut,
                _ = &mut streams => None,
            };
            if cut.is_none() && !was_lost(&connection).await {
                connection.close(ENDED.into(), b"session ended");
                return Ok(NetworkState::Disconnected);
            }
            set_state(updates, NetworkState::Reconnecting);
            if let Some(cut) = cut {
                if cut.noticed {
                    connection.close(CUT.into(), b"cut");
                }
                tokio::time::sleep(cut.offline).await;
            }
            // The old streams stay open until now. Ending them would tell the host that we left.
            timeout(ABSENCE, resume(endpoint, &address, protocol, id)).await
        };
        let Ok(Some(next)) = next else {
            return Ok(NetworkState::Disconnected);
        };
        connection = next;
        game.lock().unwrap().reconnections += 1;
    }
}

/// Try to get the place back until it works. Returns None when the host does not know us anymore.
async fn resume(
    endpoint: &Endpoint,
    address: &EndpointAddr,
    protocol: &'static [u8],
    id: PlayerId,
) -> Option<Connection> {
    let mut proof = [0; PROOF_LEN];
    proof[0] = RESUME;
    loop {
        let connect = endpoint.connect(address.clone(), protocol);
        if let Ok(Ok(connection)) = timeout(CONNECT_TIMEOUT, connect).await {
            let answer = request_authorization(&connection, &proof);
            match timeout(HANDSHAKE_TIMEOUT, answer).await {
                Ok(Ok(place)) if place == id => return Some(connection),
                Ok(Ok(_) | Err(NetworkError::Invite(_))) => {
                    connection.close(REJECTED.into(), b"join failed");
                    return None;
                }
                _ => {}
            }
        }
        tokio::time::sleep(RETRY_PAUSE).await;
    }
}

async fn request_authorization(
    connection: &Connection,
    proof: &[u8],
) -> Result<PlayerId, NetworkError> {
    let (mut send, mut receive) = connection
        .open_bi()
        .await
        .map_err(|_| NetworkError::Handshake)?;
    send.write_all(proof)
        .await
        .map_err(|_| NetworkError::Handshake)?;
    send.finish().map_err(|_| NetworkError::Handshake)?;
    let response = receive
        .read_to_end(9)
        .await
        .map_err(|_| NetworkError::Handshake)?;
    match response.as_slice() {
        [0, id @ ..] if id.len() == 8 => {
            let id = u64::from_le_bytes(id.try_into().unwrap());
            if id > HOST_ID {
                Ok(id)
            } else {
                Err(NetworkError::Handshake)
            }
        }
        [1] => Err(InviteError::Expired.into()),
        [2] => Err(InviteError::UnsupportedVersion.into()),
        [3] => Err(InviteError::Unauthorized.into()),
        [4] => Err(NetworkError::Full),
        [5] => Err(NetworkError::AlreadyConnected),
        _ => Err(NetworkError::Handshake),
    }
}

fn path_kind(connection: &Connection) -> PathKind {
    connection
        .paths()
        .iter()
        .find(|path| path.is_selected())
        .map_or(PathKind::Unknown, |path| {
            if path.is_ip() {
                PathKind::Direct
            } else if path.is_relay() {
                PathKind::Relay
            } else {
                PathKind::Unknown
            }
        })
}

/// The next datagram, held back by the diagnostic delay. Cancel-safe while `held` outlives it.
async fn receive(
    connection: &Connection,
    held: &mut VecDeque<(tokio::time::Instant, Vec<u8>)>,
    game: &Mutex<GameState>,
) -> Option<Vec<u8>> {
    loop {
        let due = held.front().map(|(due, _)| *due);
        tokio::select! {
            data = connection.read_datagram() => {
                let data = data.ok()?.to_vec();
                let delay = game.lock().unwrap().receive_delay;
                if delay.is_zero() && held.is_empty() {
                    return Some(data);
                }
                held.push_back((tokio::time::Instant::now() + delay, data));
            }
            _ = async { tokio::time::sleep_until(due.unwrap()).await }, if due.is_some() => {
                return held.pop_front().map(|(_, data)| data);
            }
        }
    }
}

async fn host_peer(
    connection: &Connection,
    id: PlayerId,
    game: &Mutex<GameState>,
    updates: &watch::Sender<Snapshot>,
) {
    let mut poll = interval(TICK);
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut held = VecDeque::new();
    loop {
        tokio::select! {
            _ = connection.closed() => break,
            data = receive(connection, &mut held, game) => {
                let Some(data) = data else { break; };
                game.lock().unwrap().accept_input(id, &data);
            }
            _ = poll.tick() => {
                let snapshot = {
                    let mut game = game.lock().unwrap();
                    let sequence = game.next_sequence(id);
                    game.outgoing_snapshot(sequence)
                };
                let _ = connection.send_datagram(encode_snapshot(&snapshot).into());
                set_state(updates, NetworkState::HostConnected(path_kind(connection)));
            }
        }
    }
}

/// Ends with the connection, or early when a test cuts it.
async fn guest_peer(
    connection: &Connection,
    game: &Mutex<GameState>,
    updates: &watch::Sender<Snapshot>,
    sequence: &mut u64,
) -> Option<Cut> {
    let mut poll = interval(TICK);
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut held = VecDeque::new();
    set_state(updates, NetworkState::GuestConnected(path_kind(connection)));
    loop {
        tokio::select! {
            _ = connection.closed() => return None,
            data = receive(connection, &mut held, game) => {
                game.lock().unwrap().accept_snapshot(&data?);
            }
            _ = poll.tick() => {
                *sequence += 1;
                let input = {
                    let mut game = game.lock().unwrap();
                    if let Some(cut) = game.cut.take() {
                        return Some(cut);
                    }
                    game.local_sampled.filter(|at| at.elapsed() < Duration::from_millis(500)).map(|_| game.local_input)
                };
                if let Some(input) = input { let _ = connection.send_datagram(encode_input(*sequence, input).into()); }
                set_state(updates, NetworkState::GuestConnected(path_kind(connection)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROTOCOL: SessionProtocol = SessionProtocol::new("network-test/session/2");

    #[test]
    fn internet_invitation_round_trips_relay_and_multiple_ips() {
        let address = EndpointAddr::new(iroh::SecretKey::from_bytes(&[7; 32]).public())
            .with_relay_url("https://relay.example.org./".parse().unwrap())
            .with_ip_addr("192.0.2.1:12345".parse().unwrap())
            .with_ip_addr("192.168.0.2:12345".parse().unwrap());
        let mut issuer = InviteIssuer::default();
        let legacy = ron::to_string(&address).unwrap();
        assert_eq!(decode_address(&legacy).unwrap(), address);
        let invite = issuer.issue(encode_address(&address).unwrap()).unwrap();
        let parsed = Invitation::parse(&invite.code()).unwrap();
        assert_eq!(
            ron::from_str::<EndpointAddr>(parsed.address()).unwrap(),
            address
        );
        assert_eq!(decode_address(parsed.address()).unwrap(), address);
        assert!(issuer.authorize(&parsed.proof()).is_ok());
    }

    async fn wait_for(session: &NetworkSession, predicate: impl Fn(NetworkState) -> bool) {
        timeout(Duration::from_secs(25), async {
            loop {
                if predicate(session.state()) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("network state transition timed out");
    }

    #[tokio::test]
    async fn guest_can_join_an_older_host_with_a_mixed_address_invite() {
        let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
        wait_for(&host, |state| matches!(state, NetworkState::Hosting { .. })).await;
        let mut invite = Invitation::parse(&host.invite_code().unwrap()).unwrap();
        let mixed = decode_address(invite.address())
            .unwrap()
            .with_relay_url("https://relay.example.org./".parse().unwrap());
        invite.address = ron::to_string(&mixed).unwrap();
        // Keep the connection local while exercising the internet code format.
        let guest =
            NetworkSession::join(PROTOCOL, &invite.code(), Connectivity::DirectOnly).unwrap();
        wait_for(&guest, |s| !matches!(s, NetworkState::Starting)).await;
        assert!(matches!(guest.state(), NetworkState::GuestConnected(_)));
        assert_eq!(host.lobby().players.len(), 2);
        guest.stop_and_join().unwrap();
        host.stop_and_join().unwrap();
    }

    #[tokio::test]
    async fn an_oversized_command_only_disconnects_its_sender() {
        let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
        wait_for(&host, |state| matches!(state, NetworkState::Hosting { .. })).await;
        let code = host.invite_code().unwrap();
        let guest = NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap();
        wait_for(&guest, |s| matches!(s, NetworkState::GuestConnected(_))).await;
        let invite = Invitation::parse(&code).unwrap();
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        let address = decode_address(invite.address()).unwrap();
        let connection = endpoint
            .connect(address, PROTOCOL.0.as_bytes())
            .await
            .unwrap();
        request_authorization(&connection, &invite.proof())
            .await
            .unwrap();
        assert_eq!(host.lobby().players.len(), 3);
        let mut stream = connection.open_uni().await.unwrap();
        stream.write_all(&u32::MAX.to_le_bytes()).await.unwrap();
        timeout(HANDSHAKE_TIMEOUT, connection.closed())
            .await
            .unwrap();
        timeout(HANDSHAKE_TIMEOUT, async {
            while host.lobby().players.len() != 2 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert!(host.take_commands().is_empty());
        assert!(matches!(guest.state(), NetworkState::GuestConnected(_)));
        endpoint.close().await;
        guest.stop_and_join().unwrap();
        host.stop_and_join().unwrap();
    }

    #[tokio::test]
    async fn a_stranger_cannot_take_a_lost_place() {
        let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
        wait_for(&host, |state| matches!(state, NetworkState::Hosting { .. })).await;
        let code = host.invite_code().unwrap();
        let guest = NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap();
        wait_for(&guest, |s| matches!(s, NetworkState::GuestConnected(_))).await;
        guest.cut_connection(true, Duration::from_secs(2));
        wait_for(&guest, |s| s == NetworkState::Reconnecting).await;
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        let address = decode_address(Invitation::parse(&code).unwrap().address()).unwrap();
        let connection = endpoint
            .connect(address, PROTOCOL.0.as_bytes())
            .await
            .unwrap();
        let mut proof = [0; PROOF_LEN];
        proof[0] = RESUME;
        assert_eq!(
            request_authorization(&connection, &proof).await,
            Err(InviteError::Unauthorized.into())
        );
        endpoint.close().await;
        // The stranger has not spoiled it for the guest.
        wait_for(&guest, |s| matches!(s, NetworkState::GuestConnected(_))).await;
        assert_eq!(host.lobby().players.len(), 2);
        guest.stop_and_join().unwrap();
        host.stop_and_join().unwrap();
    }

    #[tokio::test]
    async fn incompatible_alpn_bad_proof_and_offline_host_fail() {
        let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
        wait_for(&host, |state| matches!(state, NetworkState::Hosting { .. })).await;
        let code = host.invite_code().unwrap();
        let invite = Invitation::parse(&code).unwrap();
        let address: EndpointAddr = ron::from_str(invite.address()).unwrap();
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        assert!(
            timeout(
                HANDSHAKE_TIMEOUT,
                endpoint.connect(address.clone(), b"network-test/session/3")
            )
            .await
            .is_ok_and(|result| result.is_err())
        );
        for (index, error) in [
            (0, InviteError::UnsupportedVersion),
            (1, InviteError::Unauthorized),
        ] {
            let connection = timeout(
                HANDSHAKE_TIMEOUT,
                endpoint.connect(address.clone(), PROTOCOL.0.as_bytes()),
            )
            .await
            .unwrap()
            .unwrap();
            let mut proof = invite.proof();
            proof[index] ^= 0x80;
            assert_eq!(
                timeout(
                    HANDSHAKE_TIMEOUT,
                    request_authorization(&connection, &proof)
                )
                .await
                .unwrap(),
                Err(NetworkError::Invite(error))
            );
            connection.close(0u8.into(), b"test complete");
        }
        endpoint.close().await;
        host.stop_and_join().unwrap();
        let guest = NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap();
        wait_for(&guest, |state| {
            matches!(
                state,
                NetworkState::Failed(NetworkError::Connect | NetworkError::Timeout)
            )
        })
        .await;
        guest.stop_and_join().unwrap();
    }
}
