use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub const CAPACITY: usize = 8;
pub const HOST_ID: u64 = 1;
pub const TICK: Duration = Duration::from_millis(50);
const INPUT_TIMEOUT: Duration = Duration::from_millis(500);
/// How long the host keeps the place of a guest whose connection was lost.
pub(super) const ABSENCE: Duration = Duration::from_secs(60);

/// IDs are assigned by the host, never selected by a client.
pub type PlayerId = u64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerInput {
    pub movement: [f32; 2],
    pub drive: f32,
    pub turn: f32,
    pub yaw: f32,
    /// Accumulated relative look angle, wrapped to one revolution.
    pub look: f32,
    pub jump_count: u32,
    pub sprint: bool,
    pub slow: bool,
    pub crouch: bool,
    /// The machine this player simulates. The game checks the claim and the pose.
    pub vehicle: Option<DrivenVehicle>,
}

/// The pose of a machine, measured on the clock of the computer that simulates it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehiclePose {
    /// Seconds on that clock. Only differences between poses are meaningful.
    pub time: f64,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    /// Signed steering angle in radians.
    pub steer: f32,
    pub reverse: bool,
    pub grounded: bool,
}

/// The host raises `claim` whenever the driver changes, so late packets from an earlier
/// driver never match.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrivenVehicle {
    pub id: u8,
    pub claim: u32,
    pub pose: VehiclePose,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleState {
    pub vehicle: DrivenVehicle,
    pub driver: Option<PlayerId>,
}

impl DrivenVehicle {
    /// The wire format, also for games that put a pose in a reliable command.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![self.id];
        bytes.extend(self.claim.to_le_bytes());
        bytes.extend(self.pose.time.to_le_bytes());
        let pose = &self.pose;
        for value in pose.position.into_iter().chain(pose.rotation) {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(pose.steer.to_le_bytes());
        bytes.push(u8::from(pose.reverse) | u8::from(pose.grounded) << 1);
        bytes
    }

    /// Returns None for a wrong length, invalid numbers or a rotation that is not normalized.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader(bytes);
        let vehicle = r.vehicle()?;
        r.0.is_empty().then_some(vehicle)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerPose {
    pub id: PlayerId,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub crouched: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldSnapshot {
    pub sequence: u64,
    pub started: bool,
    pub players: Vec<PlayerId>,
    pub poses: Vec<PlayerPose>,
    pub vehicles: Vec<VehicleState>,
}

#[derive(Clone, Debug)]
pub struct Lobby {
    pub local_id: PlayerId,
    pub started: bool,
    pub players: Vec<PlayerId>,
}

pub fn player_name(id: PlayerId) -> String {
    if id == HOST_ID {
        "Host".into()
    } else {
        format!("Player #{id}")
    }
}

#[derive(Default)]
struct Peer {
    identity: Option<String>,
    input: PlayerInput,
    sequence: u64,
    received: Option<Instant>,
    /// Snapshots sent, over all connections.
    sent: u64,
    /// How often this guest came back. Tells its connections apart.
    reconnections: u32,
    /// Since when it has no connection.
    absent: Option<Instant>,
}

/// Cuts a guest's connection, for tests.
#[derive(Clone, Copy)]
pub(super) struct Cut {
    /// Whether the host hears of it or still believes in the connection.
    pub noticed: bool,
    pub offline: Duration,
}

/// All access is under a short-lived mutex; never held over an await.
#[derive(Default)]
pub(super) struct GameState {
    pub local_id: PlayerId,
    pub started: bool,
    pub snapshot: WorldSnapshot,
    pub local_input: PlayerInput,
    pub local_sampled: Option<Instant>,
    /// Diagnostics only. Applied to everything this side receives.
    pub receive_delay: Duration,
    pub cut: Option<Cut>,
    /// How often this guest came back.
    pub reconnections: u32,
    peers: BTreeMap<PlayerId, Peer>,
    next_id: PlayerId,
}

impl GameState {
    pub fn host() -> Self {
        Self {
            local_id: HOST_ID,
            next_id: HOST_ID + 1,
            ..Default::default()
        }
    }

    pub fn lobby(&self) -> Lobby {
        Lobby {
            local_id: self.local_id,
            started: if self.local_id == HOST_ID {
                self.started
            } else {
                self.snapshot.started
            },
            players: if self.local_id == HOST_ID {
                std::iter::once(HOST_ID)
                    .chain(self.peers.keys().copied())
                    .collect()
            } else {
                self.snapshot.players.clone()
            },
        }
    }

    pub fn admit(&mut self) -> Option<PlayerId> {
        if self.peers.len() >= CAPACITY - 1 {
            return None;
        }
        let id = self.next_id;
        self.next_id = id.checked_add(1)?;
        self.peers.insert(id, Peer::default());
        Some(id)
    }

    pub fn admit_authenticated(
        &mut self,
        identity: String,
    ) -> Result<PlayerId, crate::NetworkError> {
        if let Some(id) = self.known(&identity) {
            if self.peers[&id].absent.is_none() {
                return Err(crate::NetworkError::AlreadyConnected);
            }
            // The player started over with an invitation instead of waiting.
            self.depart(id);
        }
        let id = self.admit().ok_or(crate::NetworkError::Full)?;
        self.peers.get_mut(&id).unwrap().identity = Some(identity);
        Ok(id)
    }

    fn known(&self, identity: &str) -> Option<PlayerId> {
        let mut peers = self.peers.iter();
        peers
            .find(|(_, peer)| peer.identity.as_deref() == Some(identity))
            .map(|(&id, _)| id)
    }

    /// Give a guest its place back, also when its old connection has not ended yet.
    /// Returns None for someone who has no place here.
    pub fn resume(&mut self, identity: &str) -> Option<PlayerId> {
        let id = self.known(identity)?;
        let peer = self.peers.get_mut(&id)?;
        peer.absent = None;
        peer.reconnections += 1;
        Some(id)
    }

    /// How often a player came back, on the host for everyone and on a guest for itself.
    pub fn reconnections(&self, id: PlayerId) -> u32 {
        if id == self.local_id {
            self.reconnections
        } else {
            self.peers.get(&id).map_or(0, |peer| peer.reconnections)
        }
    }

    /// A connection ended. Returns whether it was the player's newest one.
    pub fn disconnect(&mut self, id: PlayerId, connection: u32, lost: bool) -> bool {
        let Some(peer) = self.peers.get_mut(&id) else {
            return false;
        };
        if peer.reconnections != connection {
            return false;
        }
        if lost {
            peer.absent = Some(Instant::now());
        } else {
            self.depart(id);
        }
        true
    }

    /// Give up on guests that stayed away too long.
    pub fn expire(&mut self, now: Instant) {
        self.peers.retain(|_, peer| {
            peer.absent
                .is_none_or(|since| now.saturating_duration_since(since) < ABSENCE)
        });
    }

    /// The next number of a snapshot for this guest. It never starts over.
    pub fn next_sequence(&mut self, id: PlayerId) -> u64 {
        self.peers.get_mut(&id).map_or(0, |peer| {
            peer.sent += 1;
            peer.sent
        })
    }

    pub fn identities(&self) -> Vec<(PlayerId, String)> {
        self.peers
            .iter()
            .filter_map(|(&id, p)| Some((id, p.identity.clone()?)))
            .collect()
    }

    pub fn depart(&mut self, id: PlayerId) {
        self.peers.remove(&id);
    }

    pub fn accept_input(&mut self, id: PlayerId, bytes: &[u8]) {
        let Some((sequence, input)) = decode_input(bytes) else {
            return;
        };
        let Some(peer) = self.peers.get_mut(&id) else {
            return;
        };
        if sequence > peer.sequence {
            peer.sequence = sequence;
            peer.input = input;
            peer.received = Some(Instant::now());
        }
    }

    pub fn remote_inputs(&self) -> Vec<(PlayerId, PlayerInput)> {
        self.peers
            .iter()
            .map(|(&id, peer)| {
                let input = if peer.received.is_some_and(|t| t.elapsed() < INPUT_TIMEOUT) {
                    peer.input
                } else {
                    PlayerInput {
                        jump_count: peer.input.jump_count,
                        look: peer.input.look,
                        ..Default::default()
                    }
                };
                (id, input)
            })
            .collect()
    }

    pub fn outgoing_snapshot(&self, sequence: u64) -> WorldSnapshot {
        let lobby = self.lobby();
        WorldSnapshot {
            sequence,
            started: lobby.started,
            poses: self
                .snapshot
                .poses
                .iter()
                .filter(|pose| lobby.players.contains(&pose.id))
                .copied()
                .collect(),
            vehicles: if lobby.started {
                self.snapshot
                    .vehicles
                    .iter()
                    .map(|state| VehicleState {
                        driver: state.driver.filter(|id| lobby.players.contains(id)),
                        ..*state
                    })
                    .collect()
            } else {
                Vec::new()
            },
            players: lobby.players,
        }
    }

    pub fn accept_snapshot(&mut self, bytes: &[u8]) {
        let Some(snapshot) = decode_snapshot(bytes) else {
            return;
        };
        if snapshot.sequence > self.snapshot.sequence
            && snapshot.players.contains(&self.local_id)
            && (!self.snapshot.started || snapshot.started)
        {
            self.snapshot = snapshot;
        }
    }
}

pub(super) fn encode_input(sequence: u64, input: PlayerInput) -> Vec<u8> {
    let mut bytes = vec![1];
    bytes.extend(sequence.to_le_bytes());
    for value in [
        input.movement[0],
        input.movement[1],
        input.drive,
        input.turn,
        input.yaw,
        input.look,
    ] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(input.jump_count.to_le_bytes());
    bytes.push(
        u8::from(input.sprint)
            | u8::from(input.slow) << 1
            | u8::from(input.crouch) << 2
            | u8::from(input.vehicle.is_some()) << 3,
    );
    if let Some(vehicle) = input.vehicle {
        bytes.extend(vehicle.to_bytes());
    }
    bytes
}

fn decode_input(bytes: &[u8]) -> Option<(u64, PlayerInput)> {
    let mut r = Reader(bytes);
    if r.byte()? != 1 {
        return None;
    }
    let seq = r.id()?;
    let movement = [r.float()?, r.float()?];
    let drive = r.float()?;
    let turn = r.float()?;
    let yaw = r.float()?;
    let look = r.float()?;
    let jump_count = u32::from_le_bytes(r.take()?);
    let flags = r.byte()?;
    let vehicle = if flags & 8 != 0 {
        Some(r.vehicle()?)
    } else {
        None
    };
    if !r.0.is_empty()
        || flags > 15
        || [movement[0], movement[1], drive, turn]
            .iter()
            .any(|v| v.abs() > 1.)
        || yaw.abs() > std::f32::consts::TAU
        || look.abs() > std::f32::consts::TAU
    {
        return None;
    }
    Some((
        seq,
        PlayerInput {
            movement,
            drive,
            turn,
            yaw,
            look,
            jump_count,
            sprint: flags & 1 != 0,
            slow: flags & 2 != 0,
            crouch: flags & 4 != 0,
            vehicle,
        },
    ))
}

pub(super) fn encode_snapshot(snapshot: &WorldSnapshot) -> Vec<u8> {
    let mut bytes = vec![2];
    bytes.extend(snapshot.sequence.to_le_bytes());
    bytes.push(u8::from(snapshot.started));
    bytes.push(snapshot.players.len() as u8);
    for id in &snapshot.players {
        bytes.extend(id.to_le_bytes());
    }
    bytes.push(snapshot.poses.len() as u8);
    for pose in &snapshot.poses {
        bytes.extend(pose.id.to_le_bytes());
        for v in pose.position.into_iter().chain(pose.rotation) {
            bytes.extend(v.to_le_bytes());
        }
        bytes.push(u8::from(pose.crouched));
    }
    bytes.push(snapshot.vehicles.len() as u8);
    for state in &snapshot.vehicles {
        bytes.extend(state.driver.unwrap_or_default().to_le_bytes());
        bytes.extend(state.vehicle.to_bytes());
    }
    bytes
}

fn decode_snapshot(bytes: &[u8]) -> Option<WorldSnapshot> {
    let mut r = Reader(bytes);
    if r.byte()? != 2 {
        return None;
    }
    let sequence = r.id()?;
    let started = r.boolean()?;
    let count = usize::from(r.byte()?);
    if !(1..=CAPACITY).contains(&count) {
        return None;
    }
    let mut players = Vec::with_capacity(count);
    for _ in 0..count {
        let id = r.id()?;
        if id == 0 || players.contains(&id) {
            return None;
        }
        players.push(id);
    }
    if !players.contains(&HOST_ID) {
        return None;
    }
    let count = usize::from(r.byte()?);
    if count > players.len() || (!started && count != 0) {
        return None;
    }
    let mut poses = Vec::<PlayerPose>::with_capacity(count);
    for _ in 0..count {
        let id = r.id()?;
        if !players.contains(&id) || poses.iter().any(|p| p.id == id) {
            return None;
        }
        let (position, rotation) = (r.position()?, r.rotation()?);
        poses.push(PlayerPose {
            id,
            position,
            rotation,
            crouched: r.boolean()?,
        });
    }
    let count = usize::from(r.byte()?);
    if count > CAPACITY || (!started && count != 0) {
        return None;
    }
    let mut vehicles = Vec::<VehicleState>::with_capacity(count);
    for _ in 0..count {
        let driver = Some(r.id()?).filter(|id| *id != 0);
        let vehicle = r.vehicle()?;
        if driver.is_some_and(|id| !players.contains(&id))
            || vehicles.iter().any(|other| {
                other.vehicle.id == vehicle.id || (driver.is_some() && other.driver == driver)
            })
        {
            return None;
        }
        vehicles.push(VehicleState { vehicle, driver });
    }
    r.0.is_empty().then_some(WorldSnapshot {
        sequence,
        started,
        players,
        poses,
        vehicles,
    })
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_at_checked(N)?;
        self.0 = tail;
        head.try_into().ok()
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take::<1>()?[0])
    }
    fn id(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take()?))
    }
    fn float(&mut self) -> Option<f32> {
        let value = f32::from_le_bytes(self.take()?);
        value.is_finite().then_some(value)
    }
    fn position(&mut self) -> Option<[f32; 3]> {
        Some([self.float()?, self.float()?, self.float()?])
    }
    fn rotation(&mut self) -> Option<[f32; 4]> {
        let value = [self.float()?, self.float()?, self.float()?, self.float()?];
        (0.99..=1.01)
            .contains(&value.iter().map(|v| v * v).sum::<f32>())
            .then_some(value)
    }
    fn vehicle(&mut self) -> Option<DrivenVehicle> {
        let id = self.byte()?;
        let claim = u32::from_le_bytes(self.take()?);
        let time = f64::from_le_bytes(self.take()?);
        let (position, rotation) = (self.position()?, self.rotation()?);
        let steer = self.float()?;
        let flags = self.byte()?;
        if !(0. ..=1e9).contains(&time) || steer.abs() > 1. || flags > 3 {
            return None;
        }
        Some(DrivenVehicle {
            id,
            claim,
            pose: VehiclePose {
                time,
                position,
                rotation,
                steer,
                reverse: flags & 1 != 0,
                grounded: flags & 2 != 0,
            },
        })
    }
    fn boolean(&mut self) -> Option<bool> {
        match self.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vehicle(id: u8) -> DrivenVehicle {
        DrivenVehicle {
            id,
            claim: u32::MAX,
            pose: VehiclePose {
                time: 1234.5678,
                position: [8000., -4., -8000.],
                rotation: [0., 0., 0., 1.],
                steer: -0.5,
                reverse: true,
                grounded: true,
            },
        }
    }

    #[test]
    fn a_lost_place_is_kept_for_a_while_and_only_for_its_owner() {
        let mut host = GameState::host();
        let id = host.admit_authenticated("one".into()).unwrap();
        let again = host.admit_authenticated("one".into());
        assert_eq!(again, Err(crate::NetworkError::AlreadyConnected));
        assert!(host.disconnect(id, 0, true));
        assert_eq!(host.lobby().players, [HOST_ID, id]);
        assert_eq!(host.resume("two"), None);
        assert_eq!(host.resume("one"), Some(id));
        // The old connection ends late and must not take the place with it.
        assert!(!host.disconnect(id, 0, false));
        assert_eq!(host.lobby().players, [HOST_ID, id]);
        host.expire(Instant::now() + ABSENCE * 2);
        assert_eq!(host.lobby().players, [HOST_ID, id]);
        assert!(host.disconnect(id, 1, true));
        host.expire(Instant::now() + ABSENCE / 2);
        assert_eq!(host.lobby().players, [HOST_ID, id]);
        host.expire(Instant::now() + ABSENCE);
        assert_eq!(host.lobby().players, [HOST_ID]);
        assert_eq!(host.resume("one"), None);
    }

    #[test]
    fn driven_vehicles_survive_the_wire_and_reject_bad_values() {
        let input = PlayerInput {
            drive: 1.,
            vehicle: Some(vehicle(3)),
            ..Default::default()
        };
        let packet = encode_input(7, input);
        assert_eq!(decode_input(&packet), Some((7, input)));
        assert_eq!(decode_input(&packet[..packet.len() - 1]), None);
        let good = vehicle(3);
        assert_eq!(DrivenVehicle::from_bytes(&good.to_bytes()), Some(good));
        for change in [
            |pose: &mut VehiclePose| pose.time = f64::NAN,
            |pose: &mut VehiclePose| pose.time = -1.,
            |pose: &mut VehiclePose| pose.position[1] = f32::INFINITY,
            |pose: &mut VehiclePose| pose.rotation = [0.; 4],
            |pose: &mut VehiclePose| pose.steer = 2.,
        ] {
            let mut bad = good;
            change(&mut bad.pose);
            assert_eq!(DrivenVehicle::from_bytes(&bad.to_bytes()), None);
        }
    }

    #[test]
    fn snapshots_reject_a_shared_driver_and_drop_a_departed_one() {
        let mut host = GameState::host();
        let guest = host.admit().unwrap();
        host.started = true;
        let state = |id, driver| VehicleState {
            vehicle: vehicle(id),
            driver,
        };
        host.snapshot.vehicles = vec![state(1, Some(HOST_ID)), state(2, Some(guest))];
        let sent = host.outgoing_snapshot(1);
        assert_eq!(decode_snapshot(&encode_snapshot(&sent)), Some(sent.clone()));
        for bad in [state(2, Some(HOST_ID)), state(1, None), state(2, Some(99))] {
            let mut sent = sent.clone();
            sent.vehicles[1] = bad;
            assert_eq!(decode_snapshot(&encode_snapshot(&sent)), None);
        }
        host.depart(guest);
        assert_eq!(host.outgoing_snapshot(2).vehicles[1].driver, None);
    }
    #[test]
    fn capacity_names_departure_and_connection_bound_input() {
        let mut game = GameState::host();
        let ids: Vec<_> = (1..CAPACITY).map(|_| game.admit().unwrap()).collect();
        assert_eq!(game.admit(), None);
        assert_ne!(player_name(ids[0]), player_name(ids[1]));
        let input = PlayerInput {
            drive: 1.,
            ..Default::default()
        };
        game.accept_input(ids[0], &encode_input(2, input));
        game.accept_input(ids[0], &encode_input(1, PlayerInput::default()));
        let mut spoof = encode_input(3, input);
        spoof.extend(ids[1].to_le_bytes());
        game.accept_input(ids[1], &spoof);
        game.accept_input(HOST_ID, &encode_input(3, input));
        game.accept_input(
            ids[1],
            &encode_input(
                4,
                PlayerInput {
                    drive: f32::NAN,
                    ..input
                },
            ),
        );
        assert_eq!(game.remote_inputs()[0], (ids[0], input));
        assert_eq!(game.remote_inputs()[1], (ids[1], PlayerInput::default()));
        game.peers.get_mut(&ids[0]).unwrap().received = Some(Instant::now() - INPUT_TIMEOUT);
        assert_eq!(game.remote_inputs()[0].1.drive, 0.);
        game.depart(ids[0]);
        assert!(game.admit().unwrap() > *ids.last().unwrap());
    }

    #[test]
    fn a_full_lobby_with_vehicles_fits_in_one_datagram() {
        let players: Vec<_> = (1..=CAPACITY as u64).collect();
        let snapshot = WorldSnapshot {
            sequence: u64::MAX,
            started: true,
            poses: players
                .iter()
                .map(|&id| PlayerPose {
                    id,
                    position: [1.; 3],
                    rotation: [0., 0., 0., 1.],
                    crouched: true,
                })
                .collect(),
            vehicles: players
                .iter()
                .map(|&id| VehicleState {
                    vehicle: vehicle(id as u8),
                    driver: Some(id),
                })
                .collect(),
            players,
        };
        let packet = encode_snapshot(&snapshot);
        assert_eq!(decode_snapshot(&packet), Some(snapshot));
        // QUIC only promises a little over a kilobyte.
        assert!(packet.len() <= 900, "{} bytes", packet.len());
    }

    #[test]
    fn snapshot_rejects_stale_invalid_and_duplicate_actors() {
        let mut guest = GameState {
            local_id: 2,
            ..Default::default()
        };
        let snapshot = WorldSnapshot {
            sequence: 10,
            started: true,
            players: vec![1, 2],
            poses: vec![PlayerPose {
                id: 2,
                position: [3., 0., 0.],
                rotation: [0., 0., 0., 1.],
                crouched: false,
            }],
            vehicles: Vec::new(),
        };
        guest.accept_snapshot(&encode_snapshot(&snapshot));
        let mut stale = snapshot.clone();
        stale.sequence = 9;
        stale.poses[0].position[0] = 100.;
        guest.accept_snapshot(&encode_snapshot(&stale));
        stale.sequence = 11;
        stale.poses.push(stale.poses[0]);
        guest.accept_snapshot(&encode_snapshot(&stale));
        assert_eq!(guest.snapshot, snapshot);
        let mut malformed = encode_snapshot(&snapshot);
        malformed.pop();
        assert!(decode_snapshot(&malformed).is_none());
    }
}
