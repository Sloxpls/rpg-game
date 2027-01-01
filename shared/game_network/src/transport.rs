use crate::gameplay::{GameState, TICK, encode_input, encode_snapshot};
use crate::{
    HOST_ID, Invitation, InviteError, InviteIssuer, Lobby, PROOF_LEN, PlayerId, PlayerInput,
    PlayerPose, WorldSnapshot,
};
use iroh::{
    Endpoint, EndpointAddr, RelayMode,
    endpoint::{Connection, QuicTransportConfig, presets},
};
use std::{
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
    Hosting { relay_ready: bool },
    HostConnected(PathKind),
    GuestConnected(PathKind),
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
    Join(Invitation),
}

/// One background network worker. Dropping this handle cancels the session without
/// waiting on the rendering thread. The endpoint and its private key stay on the worker.
pub struct NetworkSession {
    updates: watch::Receiver<Snapshot>,
    game: Arc<Mutex<GameState>>,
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
            Request::Join(Invitation::parse(code)?),
            connectivity,
            protocol,
        )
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

    /// Keep a full eight-player packet below the datagram budget.
    pub fn set_app_data(&self, data: Vec<u8>) -> bool {
        if data.len() > crate::gameplay::MAX_APP_DATA {
            return false;
        }
        let mut game = self.game.lock().unwrap();
        if game.local_id != HOST_ID {
            return false;
        }
        game.snapshot.app_data = data;
        true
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

async fn run(
    request: Request,
    connectivity: Connectivity,
    protocol: SessionProtocol,
    updates: &watch::Sender<Snapshot>,
    mut cancellation: oneshot::Receiver<()>,
    game: &Arc<Mutex<GameState>>,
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
                .build(),
        );
    let builder = if connectivity == Connectivity::RelayOnly {
        builder.clear_ip_transports()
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
                Request::Host => host(&endpoint, connectivity, updates, game).await,
                Request::Join(invite) => join(&endpoint, invite, protocol.0.as_bytes(), updates, game).await,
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
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(renew_at) => {
                // A new invitation does not disconnect already admitted players.
                let next = issuer.issue(serialized.clone())?;
                updates.send_modify(|snapshot| snapshot.invite = Some(next));
                renew_at = tokio::time::Instant::now() + crate::INVITE_LIFETIME;
            }
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else { break; };
                let Ok(Ok(connection)) = timeout(HANDSHAKE_TIMEOUT, incoming).await else { continue; };
                match timeout(HANDSHAKE_TIMEOUT, authenticate(&connection, &issuer, game)).await {
                    Ok(Ok(Some(id))) => {
                        set_state(updates, NetworkState::HostConnected(path_kind(&connection)));
                        let shared = game.clone();
                        let updates = updates.clone();
                        peers.spawn(async move {
                            host_peer(&connection, id, &shared, &updates).await;
                            id
                        });
                    }
                    _ => connection.close(1u8.into(), b"invitation rejected"),
                }
            }
            result = peers.join_next(), if !peers.is_empty() => {
                if let Some(Ok(id)) = result { game.lock().unwrap().depart(id); }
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
) -> Result<Option<PlayerId>, NetworkError> {
    let (mut send, mut receive) = connection
        .accept_bi()
        .await
        .map_err(|_| NetworkError::Handshake)?;
    let proof = receive
        .read_to_end(PROOF_LEN)
        .await
        .map_err(|_| NetworkError::Handshake)?;
    let result = issuer.authorize(&proof);
    let id = match result {
        Ok(()) => game.lock().unwrap().admit(),
        Err(_) => None,
    };
    let response = match result {
        Ok(()) if id.is_some() => 0,
        Ok(()) => 4,
        Err(InviteError::Expired) => 1,
        Err(InviteError::UnsupportedVersion) => 2,
        Err(_) => 3,
    };
    // A cancelled or failed handshake must not leak capacity.
    let mut reservation = Reservation { game, id };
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
    Ok(id)
}

struct Reservation<'a> {
    game: &'a Arc<Mutex<GameState>>,
    id: Option<PlayerId>,
}
impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.game.lock().unwrap().depart(id);
        }
    }
}

async fn join(
    endpoint: &Endpoint,
    invite: Invitation,
    protocol: &'static [u8],
    updates: &watch::Sender<Snapshot>,
    game: &Arc<Mutex<GameState>>,
) -> Result<NetworkState, NetworkError> {
    let address = decode_address(invite.address())?;
    if address.ip_addrs().next().is_none() && address.relay_urls().next().is_none() {
        return Err(NetworkError::NoAddress);
    }
    let connection = timeout(CONNECT_TIMEOUT, endpoint.connect(address, protocol))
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
            connection.close(1u8.into(), b"join failed");
            return Err(error);
        }
    };
    game.lock().unwrap().local_id = id;
    guest_peer(&connection, game, updates).await;
    Ok(NetworkState::Disconnected)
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

async fn host_peer(
    connection: &Connection,
    id: PlayerId,
    game: &Mutex<GameState>,
    updates: &watch::Sender<Snapshot>,
) {
    let mut poll = interval(TICK);
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut sequence = 0;
    loop {
        tokio::select! {
            _ = connection.closed() => break,
            data = connection.read_datagram() => {
                let Ok(data) = data else { break; };
                game.lock().unwrap().accept_input(id, &data);
            }
            _ = poll.tick() => {
                sequence += 1;
                let snapshot = game.lock().unwrap().outgoing_snapshot(sequence);
                let _ = connection.send_datagram(encode_snapshot(&snapshot).into());
                set_state(updates, NetworkState::HostConnected(path_kind(connection)));
            }
        }
    }
}

async fn guest_peer(
    connection: &Connection,
    game: &Mutex<GameState>,
    updates: &watch::Sender<Snapshot>,
) {
    let mut poll = interval(TICK);
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut sequence = 0;
    set_state(updates, NetworkState::GuestConnected(path_kind(connection)));
    loop {
        tokio::select! {
            _ = connection.closed() => break,
            data = connection.read_datagram() => {
                let Ok(data) = data else { break; };
                game.lock().unwrap().accept_snapshot(&data);
            }
            _ = poll.tick() => {
                sequence += 1;
                let input = {
                    let game = game.lock().unwrap();
                    game.local_sampled.filter(|at| at.elapsed() < Duration::from_millis(500)).map(|_| game.local_input)
                };
                if let Some(input) = input { let _ = connection.send_datagram(encode_input(sequence, input).into()); }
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
