use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub const CAPACITY: usize = 8;
pub const HOST_ID: u64 = 1;
pub const TICK: Duration = Duration::from_millis(50);
const INPUT_TIMEOUT: Duration = Duration::from_millis(500);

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
    /// Optional game-defined, repeated command. The host checks and deduplicates it.
    pub command: u64,
    pub sprint: bool,
    pub slow: bool,
    pub crouch: bool,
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
    /// Optional bounded state owned by the game protocol.
    pub app_data: Vec<u8>,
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
    input: PlayerInput,
    sequence: u64,
    received: Option<Instant>,
}

/// All access is under a short-lived mutex; never held over an await.
#[derive(Default)]
pub(super) struct GameState {
    pub local_id: PlayerId,
    pub started: bool,
    pub snapshot: WorldSnapshot,
    pub local_input: PlayerInput,
    pub local_sampled: Option<Instant>,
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
            players: lobby.players,
            app_data: self.snapshot.app_data.clone(),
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
            | u8::from(input.command != 0) << 3,
    );
    if input.command != 0 {
        bytes.extend(input.command.to_le_bytes());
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
    let command = if flags & 8 == 0 { 0 } else { r.id()? };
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
            command,
            sprint: flags & 1 != 0,
            slow: flags & 2 != 0,
            crouch: flags & 4 != 0,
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
    if !snapshot.app_data.is_empty() {
        bytes.extend((snapshot.app_data.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&snapshot.app_data);
    }
    bytes
}

pub(super) const MAX_APP_DATA: usize = 640;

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
        let position = [r.float()?, r.float()?, r.float()?];
        let rotation = [r.float()?, r.float()?, r.float()?, r.float()?];
        if !(0.99..=1.01).contains(&rotation.iter().map(|v| v * v).sum::<f32>()) {
            return None;
        }
        poses.push(PlayerPose {
            id,
            position,
            rotation,
            crouched: r.boolean()?,
        });
    }
    let app_data = if r.0.is_empty() {
        Vec::new()
    } else {
        let n = u16::from_le_bytes(r.take()?) as usize;
        if n == 0 || n > MAX_APP_DATA || n != r.0.len() {
            return None;
        }
        r.0.to_vec()
    };
    Some(WorldSnapshot {
        app_data,
        sequence,
        started,
        players,
        poses,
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
    fn application_commands_are_optional_and_bounded() {
        let mut input = PlayerInput::default();
        for command in [0, 1, u64::MAX] {
            input.command = command;
            let mut packet = encode_input(2, input);
            assert_eq!(decode_input(&packet), Some((2, input)));
            packet.push(0);
            assert!(decode_input(&packet).is_none());
        }
    }

    #[test]
    fn snapshot_rejects_stale_invalid_and_duplicate_actors() {
        let mut guest = GameState {
            local_id: 2,
            ..Default::default()
        };
        let snapshot = WorldSnapshot {
            sequence: 10,
            app_data: vec![8, 9, 10],
            started: true,
            players: vec![1, 2],
            poses: vec![PlayerPose {
                id: 2,
                position: [3., 0., 0.],
                rotation: [0., 0., 0., 1.],
                crouched: false,
            }],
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
