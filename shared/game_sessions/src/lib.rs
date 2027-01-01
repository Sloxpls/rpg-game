//! Private sessions for games that simulate their local and remote actors on the host.
use bevy::{prelude::*, state::app::StatesPlugin};
use game_core::{ExternalMotion, GroundContact, SpawnPlayer, SteerPlayer};
use game_network::{CAPACITY, HOST_ID, NetworkSession, NetworkState, PlayerInput, PlayerPose};

pub use game_network::{Connectivity, SessionProtocol};
#[cfg(feature = "desktop")]
mod menu;
#[cfg(feature = "desktop")]
pub use menu::LobbyMenuPlugin;

#[derive(States, Default, Hash, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    #[default]
    Menu,
    Playing,
}

#[derive(Resource, Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum StartMode {
    Menu,
    #[default]
    Singleplayer,
    Host,
    Join,
}

impl StartMode {
    pub fn parse(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Self, &'static str> {
        let usage = "Expected one of --menu, --singleplayer, --host or --join";
        let Some(arg) = args.next() else {
            return Ok(Self::Menu);
        };
        let start = match arg.to_str() {
            Some("--menu") => Self::Menu,
            Some("--singleplayer") => Self::Singleplayer,
            Some("--host") => Self::Host,
            Some("--join") => Self::Join,
            _ => return Err(usage),
        };
        if args.next().is_some() {
            return Err(usage);
        }
        Ok(start)
    }
}

/// The current input sample. The game decides how to apply it.
#[derive(Resource, Default, Clone, Copy)]
pub struct Controls {
    pub drive: f32,
    pub turn: f32,
    pub sprint: bool,
    pub jump: bool,
    pub brake: bool,
}

#[derive(Component)]
pub struct LocalActor;

#[derive(Component, Default)]
pub struct RemoteControls(pub Controls);

#[derive(Component)]
struct Participant {
    player: u64,
    slot: usize,
    last_jump: u32,
}

#[derive(Component)]
struct TargetPose {
    pose: Transform,
    sequence: u64,
}

#[derive(Resource, Default)]
struct JumpCounter(u32);

/// Consumer-owned model and gameplay components for an actor at a spawn slot.
#[derive(Resource)]
struct SpawnActor(fn(&mut World, usize) -> Entity);

#[derive(Resource)]
pub struct Room {
    protocol: SessionProtocol,
    connectivity: Connectivity,
    pub(crate) session: Option<NetworkSession>,
    pub(crate) screen: StartMode,
    pub(crate) notice: String,
}

impl Room {
    pub fn set_connectivity(&mut self, connectivity: Connectivity) {
        self.connectivity = connectivity;
    }

    pub fn host(&mut self) {
        self.stop();
        self.screen = StartMode::Host;
        match NetworkSession::host(self.protocol, self.connectivity) {
            Ok(session) => self.session = Some(session),
            Err(error) => self.notice = error.to_string(),
        }
    }

    pub fn join(&mut self, code: &str) {
        self.stop();
        self.screen = StartMode::Join;
        match NetworkSession::join(self.protocol, code, self.connectivity) {
            Ok(session) => self.session = Some(session),
            Err(error) => self.notice = error.to_string(),
        }
    }

    pub fn session(&self) -> Option<&NetworkSession> {
        self.session.as_ref()
    }

    pub fn stop(&mut self) {
        self.session = None;
        self.screen = StartMode::Menu;
        self.notice.clear();
    }
}

pub struct SessionPlugin {
    pub protocol: SessionProtocol,
    pub spawn_actor: fn(&mut World, usize) -> Entity,
}

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<StatesPlugin>() {
            app.add_plugins(StatesPlugin);
        }
        app.insert_resource(Room {
            protocol: self.protocol,
            connectivity: Connectivity::Internet,
            session: None,
            screen: StartMode::Menu,
            notice: String::new(),
        })
        .insert_resource(SpawnActor(self.spawn_actor))
        .init_state::<SessionPhase>()
        .init_resource::<StartMode>()
        .init_resource::<Controls>()
        .init_resource::<JumpCounter>()
        .add_systems(Startup, boot)
        .add_systems(OnEnter(SessionPhase::Playing), spawn_local)
        .add_systems(OnExit(SessionPhase::Playing), end_session)
        .add_systems(Update, wait_for_start.run_if(in_state(SessionPhase::Menu)))
        .add_systems(
            Update,
            (sync_players, send_input, interpolate)
                .chain()
                .before(SpawnPlayer)
                .before(SteerPlayer)
                .run_if(in_state(SessionPhase::Playing)),
        )
        .add_systems(PostUpdate, publish.run_if(in_state(SessionPhase::Playing)));
    }
}

fn boot(start: Res<StartMode>, mut room: ResMut<Room>, mut next: ResMut<NextState<SessionPhase>>) {
    match *start {
        StartMode::Menu => {}
        StartMode::Singleplayer => next.set(SessionPhase::Playing),
        StartMode::Host => room.host(),
        StartMode::Join => room.screen = StartMode::Join,
    }
}

fn wait_for_start(room: Res<Room>, mut next: ResMut<NextState<SessionPhase>>) {
    if room.session().is_some_and(|session| {
        matches!(
            session.state(),
            NetworkState::Hosting { .. }
                | NetworkState::HostConnected(_)
                | NetworkState::GuestConnected(_)
        ) && session.lobby().started
    }) {
        next.set(SessionPhase::Playing);
    }
}

fn spawn(
    world: &mut World,
    slot: usize,
    player: Option<u64>,
    local: bool,
    externally_moved: bool,
) -> Entity {
    let make = world.resource::<SpawnActor>().0;
    let entity = make(world, slot);
    let mut actor = world.entity_mut(entity);
    actor.insert(DespawnOnExit(SessionPhase::Playing));
    if local {
        actor.insert(LocalActor);
    } else {
        actor.insert(RemoteControls::default());
    }
    if externally_moved {
        actor.insert(ExternalMotion);
    }
    if let Some(player) = player {
        actor.insert(Participant {
            player,
            slot,
            last_jump: 0,
        });
    }
    entity
}

fn spawn_local(world: &mut World) {
    let id = world
        .resource::<Room>()
        .session()
        .map(|session| session.lobby().local_id);
    spawn(world, 0, id, true, id.is_some_and(|id| id != HOST_ID));
}

fn end_session(
    mut room: ResMut<Room>,
    mut controls: ResMut<Controls>,
    mut jumps: ResMut<JumpCounter>,
) {
    let failure = room.session().and_then(|session| match session.state() {
        NetworkState::Failed(error) => Some(error.to_string()),
        NetworkState::Disconnected | NetworkState::Stopped => Some("Session closed.".into()),
        _ => None,
    });
    room.stop();
    room.notice = failure.unwrap_or_default();
    *controls = default();
    *jumps = default();
}

fn sync_players(world: &mut World) {
    let Some(session) = world.resource::<Room>().session() else {
        return;
    };
    if matches!(
        session.state(),
        NetworkState::Disconnected | NetworkState::Failed(_) | NetworkState::Stopped
    ) {
        world
            .resource_mut::<NextState<SessionPhase>>()
            .set(SessionPhase::Menu);
        return;
    }
    let lobby = session.lobby();
    let is_host = lobby.local_id == HOST_ID;
    let inputs = is_host.then(|| session.remote_inputs());
    let snapshot = (!is_host).then(|| session.world_snapshot());
    let roster = snapshot
        .as_ref()
        .map_or(&lobby.players, |snapshot| &snapshot.players);
    let mut actors = Vec::new();
    for (entity, player) in world.query::<(Entity, &Participant)>().iter(world) {
        if player.player == lobby.local_id || roster.contains(&player.player) {
            actors.push((player.player, player.slot, entity));
        }
    }
    let removed: Vec<_> = world
        .query::<(Entity, &Participant)>()
        .iter(world)
        .filter_map(|(entity, player)| {
            (player.player != lobby.local_id && !roster.contains(&player.player)).then_some(entity)
        })
        .collect();
    for entity in removed {
        world.despawn(entity);
    }
    if let Some(inputs) = inputs {
        for (player, input) in inputs {
            let entity =
                if let Some(&(_, _, entity)) = actors.iter().find(|actor| actor.0 == player) {
                    entity
                } else {
                    let Some(slot) =
                        (1..CAPACITY).find(|slot| actors.iter().all(|actor| actor.1 != *slot))
                    else {
                        continue;
                    };
                    let entity = spawn(world, slot, Some(player), false, false);
                    actors.push((player, slot, entity));
                    entity
                };
            let mut query = world.query::<(&mut Participant, &mut RemoteControls)>();
            if let Ok((mut participant, mut remote)) = query.get_mut(world, entity) {
                remote.0 = Controls {
                    drive: input.drive,
                    turn: input.turn,
                    sprint: input.sprint,
                    jump: input.jump_count != participant.last_jump,
                    brake: input.slow,
                };
                participant.last_jump = input.jump_count;
            }
        }
    } else if let Some(snapshot) = snapshot {
        for pose in snapshot.poses {
            let entity =
                if let Some(&(_, _, entity)) = actors.iter().find(|actor| actor.0 == pose.id) {
                    entity
                } else if pose.id != lobby.local_id {
                    spawn(world, 0, Some(pose.id), false, true)
                } else {
                    continue;
                };
            let mut actor = world.entity_mut(entity);
            let target = Transform::from_translation(pose.position.into())
                .with_rotation(Quat::from_array(pose.rotation).normalize());
            match actor.get::<TargetPose>() {
                Some(previous) if previous.sequence >= snapshot.sequence => continue,
                None => {
                    actor.insert(target);
                }
                _ => {}
            }
            actor.insert(TargetPose {
                pose: target,
                sequence: snapshot.sequence,
            });
        }
    }
}

fn send_input(room: Res<Room>, controls: Res<Controls>, mut jumps: ResMut<JumpCounter>) {
    let Some(session) = room.session() else {
        return;
    };
    if session.lobby().local_id == HOST_ID {
        return;
    }
    if controls.jump {
        jumps.0 = jumps.0.wrapping_add(1);
    }
    session.set_input(PlayerInput {
        drive: controls.drive.clamp(-1., 1.),
        turn: controls.turn.clamp(-1., 1.),
        sprint: controls.sprint,
        // The slow-action bit is the held brake in the isolated snowmobile protocol.
        slow: controls.brake,
        jump_count: jumps.0,
        ..default()
    });
}

fn interpolate(time: Res<Time>, mut actors: Query<(&mut Transform, &TargetPose)>) {
    let blend = -(-time.delta_secs() / 0.075).exp_m1();
    for (mut transform, target) in &mut actors {
        transform.translation = transform.translation.lerp(target.pose.translation, blend);
        transform.rotation = transform.rotation.slerp(target.pose.rotation, blend);
    }
}

fn publish(room: Res<Room>, actors: Query<(&Participant, &Transform, Option<&GroundContact>)>) {
    let Some(session) = room.session() else {
        return;
    };
    if session.lobby().local_id != HOST_ID {
        return;
    }
    session.set_poses(
        actors
            .iter()
            .map(|(participant, pose, ground)| PlayerPose {
                id: participant.player,
                position: pose.translation.to_array(),
                rotation: pose.rotation.to_array(),
                crouched: ground.is_some_and(|ground| ground.crouched),
            })
            .collect(),
    );
}
