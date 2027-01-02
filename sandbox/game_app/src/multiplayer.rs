mod track;
mod vehicles;

pub(super) use vehicles::SessionVehicle;

use bevy::prelude::*;
use game_app::actors::{NetworkPlay, SessionPlayer};
use game_core::{
    Actions, ExternalMotion, GroundContact, ManualYawDelta, Player, SpawnPlayer, ViewYaw,
};
use game_network::{NetworkState, PlayerInput, PlayerPose};
use game_player::{PlaceSnowmobiles, RemoteControl, RemotePlayer};
use game_world::Phase;

use crate::menu::Selection;

/// First byte of a command from a guest. The rest belongs to the feature that reads it.
pub(super) const EQUIPMENT: u8 = 1;
const RIDE: u8 = 2;
pub(super) const SNOW: u8 = 3;
pub(super) const SLED: u8 = 4;
pub(super) const TIME_SET: u8 = 5;
pub(super) const WEATHER_SET: u8 = 6;

/// Equipment commands received by the host, waiting for the gear rules.
#[derive(Resource, Default)]
pub(super) struct EquipmentCommands(pub Vec<(u64, Vec<u8>)>);

/// Pressed snow received by the host, waiting for the terrain.
#[derive(Resource, Default)]
pub(super) struct SnowCommands(pub Vec<(u64, Vec<u8>)>);

/// Fuel and wear reported by drivers, waiting for the gear rules.
#[derive(Resource, Default)]
pub(super) struct SledCommands(pub Vec<(u64, Vec<u8>)>);

pub(super) struct MultiplayerPlugin;
impl Plugin for MultiplayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GuestSample>()
            .init_resource::<EquipmentCommands>()
            .init_resource::<SnowCommands>()
            .init_resource::<SledCommands>()
            .init_resource::<vehicles::GuestRide>()
            .init_resource::<vehicles::Visitors>()
            .add_systems(
                Update,
                (sync_session, vehicles::request, interpolate, track::play)
                    .chain()
                    .before(SpawnPlayer)
                    .run_if(in_state(Phase::Sandbox))
                    .run_if(resource_exists::<NetworkPlay>),
            )
            .add_systems(
                PostUpdate,
                (
                    sample_guest,
                    vehicles::hand_off,
                    (publish_host, vehicles::publish),
                )
                    .chain()
                    .after(PlaceSnowmobiles)
                    .run_if(in_state(Phase::Sandbox))
                    .run_if(resource_exists::<NetworkPlay>),
            )
            .add_systems(OnExit(Phase::Sandbox), cleanup);
    }
}

#[derive(Resource, Default)]
struct GuestSample {
    look: f32,
    jumps: u32,
}

#[derive(Component, Default)]
struct InputCursor {
    slot: usize,
    look: f32,
    jumps: u32,
}

#[derive(Component)]
struct TargetPose {
    pose: Transform,
    sequence: u64,
}

fn cleanup(mut commands: Commands) {
    commands.remove_resource::<NetworkPlay>();
    commands.insert_resource(GuestSample::default());
    commands.insert_resource(EquipmentCommands::default());
    commands.insert_resource(SnowCommands::default());
    commands.insert_resource(SledCommands::default());
    commands.insert_resource(vehicles::GuestRide::default());
    commands.insert_resource(vehicles::Visitors::default());
}

fn actor(world: &mut World, id: u64) -> Option<Entity> {
    world
        .query::<(Entity, &SessionPlayer)>()
        .iter(world)
        .find(|(_, player)| player.0 == id)
        .map(|(entity, _)| entity)
}

/// Network worker handles transport and validates datagrams. Only this app adapter
/// maps authenticated participant IDs onto Bevy entities.
fn sync_session(world: &mut World) {
    let Some(mode) = world.get_resource::<NetworkPlay>() else {
        return;
    };
    let (local_id, authoritative) = (mode.local_id, mode.authoritative);
    let Some(session) = world.resource::<Selection>().session.as_ref() else {
        return;
    };
    if matches!(
        session.state(),
        NetworkState::Disconnected | NetworkState::Failed(_) | NetworkState::Stopped
    ) {
        world.resource_mut::<NextState<Phase>>().set(Phase::Menu);
        return;
    }
    let inputs = if authoritative {
        session.remote_inputs()
    } else {
        Vec::new()
    };
    let identities = if authoritative {
        session.peer_identities()
    } else {
        Vec::new()
    };
    let commands = if authoritative {
        session.take_commands()
    } else {
        Vec::new()
    };
    let snapshot = if authoritative {
        None
    } else {
        Some(session.world_snapshot())
    };
    let roster = snapshot.as_ref().map_or_else(
        || {
            std::iter::once(local_id)
                .chain(inputs.iter().map(|(id, _)| *id))
                .collect::<Vec<_>>()
        },
        |snapshot| snapshot.players.clone(),
    );
    let existing: Vec<_> = world
        .query::<(Entity, &SessionPlayer)>()
        .iter(world)
        .map(|(entity, id)| (entity, id.0))
        .collect();
    for &(entity, id) in &existing {
        if id != local_id && !roster.contains(&id) {
            world.despawn(entity);
        }
    }

    if authoritative {
        world
            .resource_mut::<vehicles::Visitors>()
            .0
            .extend(identities);
        for (id, input) in inputs {
            let entity = existing
                .iter()
                .find(|(_, key)| *key == id)
                .map(|(entity, _)| *entity)
                .or_else(|| {
                    let mut query = world.query::<&InputCursor>();
                    let slot = (1..game_network::CAPACITY)
                        .find(|slot| query.iter(world).all(|cursor| cursor.slot != *slot))?;
                    let entity = game_player::spawn_guest(world, slot)?;
                    world.entity_mut(entity).insert((
                        InputCursor { slot, ..default() },
                        SessionPlayer(id),
                        DespawnOnExit(Phase::Sandbox),
                    ));
                    vehicles::provide(world, entity, id, &roster);
                    Some(entity)
                });
            let Some(entity) = entity else {
                continue;
            };
            let mut query = world.query::<(&mut RemoteControl, &mut InputCursor)>();
            if let Ok((mut control, mut cursor)) = query.get_mut(world, entity) {
                let difference = input.look - cursor.look;
                let look = difference.sin().atan2(difference.cos());
                control.actions = Actions {
                    movement: Vec2::from_array(input.movement),
                    drive: input.drive,
                    turn: input.turn,
                    sprint: input.sprint,
                    slow: input.slow,
                    crouch: input.crouch,
                    jump: input.jump_count != cursor.jumps,
                    orbit_held: look.abs() > 0.0001,
                    ..default()
                };
                control.yaw = input.yaw;
                control.manual_yaw = look;
                cursor.look = input.look;
                cursor.jumps = input.jump_count;
            }
            if let Some(driven) = input.vehicle {
                vehicles::accept(world, entity, driven);
            }
        }
        for (id, command) in commands {
            match command.split_first() {
                Some((&EQUIPMENT, message)) => world
                    .resource_mut::<EquipmentCommands>()
                    .0
                    .push((id, message.to_vec())),
                Some((&SNOW, message)) => world
                    .resource_mut::<SnowCommands>()
                    .0
                    .push((id, message.to_vec())),
                Some((&SLED, message)) => world
                    .resource_mut::<SledCommands>()
                    .0
                    .push((id, message.to_vec())),
                Some((&RIDE, message)) => {
                    if let Some(rider) = actor(world, id) {
                        vehicles::command(world, rider, message);
                    }
                }
                Some((&TIME_SET, message)) if roster.contains(&id) => {
                    crate::wilds::sky::accept_hour(world, message);
                }
                Some((&WEATHER_SET, message)) if roster.contains(&id) => {
                    crate::wilds::weather::accept(world, message);
                }
                _ => {}
            }
        }
    } else if let Some(snapshot) = snapshot {
        vehicles::follow(world, local_id, &snapshot.vehicles);
        let held = world.resource::<vehicles::GuestRide>().is_held();
        for pose in snapshot.poses {
            if held && pose.id == local_id {
                continue;
            }
            let transform = Transform::from_translation(Vec3::from_array(pose.position))
                .with_rotation(Quat::from_array(pose.rotation).normalize());
            let entity =
                if let Some(&(entity, _)) = existing.iter().find(|(_, key)| *key == pose.id) {
                    entity
                } else if pose.id != local_id {
                    world
                        .spawn((
                            Player,
                            RemotePlayer,
                            ExternalMotion,
                            SessionPlayer(pose.id),
                            DespawnOnExit(Phase::Sandbox),
                            transform,
                            GroundContact::default(),
                        ))
                        .id()
                } else {
                    continue;
                };
            let mut entity = world.entity_mut(entity);
            if entity
                .get::<TargetPose>()
                .is_some_and(|target| target.sequence >= snapshot.sequence)
            {
                continue;
            }
            // First pose snaps, subsequent samples blend without extrapolation.
            if !entity.contains::<TargetPose>() {
                entity.insert(transform);
            }
            entity.insert((
                TargetPose {
                    pose: transform,
                    sequence: snapshot.sequence,
                },
                GroundContact {
                    crouched: pose.crouched,
                    ..default()
                },
            ));
        }
    }
}

fn sample_guest(
    mode: Option<Res<NetworkPlay>>,
    selection: Res<Selection>,
    actions: Res<Actions>,
    yaw: Res<ViewYaw>,
    manual: Res<ManualYawDelta>,
    mut sample: ResMut<GuestSample>,
    (ride, driven): (Res<vehicles::GuestRide>, vehicles::Driven),
) {
    if mode.is_none_or(|mode| mode.authoritative) {
        return;
    }
    let Some(session) = &selection.session else {
        return;
    };
    sample.look = (sample.look + manual.0).rem_euclid(std::f32::consts::TAU);
    if actions.jump {
        sample.jumps = sample.jumps.wrapping_add(1);
    }
    session.set_input(PlayerInput {
        movement: actions.movement.clamp_length_max(1.).to_array(),
        drive: actions.drive.clamp(-1., 1.),
        turn: actions.turn.clamp(-1., 1.),
        yaw: yaw.0.rem_euclid(std::f32::consts::TAU),
        look: sample.look,
        jump_count: sample.jumps,
        sprint: actions.sprint,
        slow: actions.slow,
        crouch: actions.crouch,
        vehicle: driven.vehicle(&ride),
    });
}

fn interpolate(
    time: Res<Time>,
    mut replicas: Query<(&mut Transform, &TargetPose), With<ExternalMotion>>,
) {
    let blend = -(-time.delta_secs() / 0.075).exp_m1();
    for (mut transform, target) in &mut replicas {
        transform.translation = transform.translation.lerp(target.pose.translation, blend);
        transform.rotation = transform.rotation.slerp(target.pose.rotation, blend);
    }
}

fn publish_host(
    mode: Option<Res<NetworkPlay>>,
    selection: Res<Selection>,
    players: Query<(&SessionPlayer, &Transform, Option<&GroundContact>)>,
) {
    if mode.is_none_or(|mode| !mode.authoritative) {
        return;
    }
    if let Some(session) = &selection.session {
        session.set_poses(
            players
                .iter()
                .map(|(id, pose, ground)| PlayerPose {
                    id: id.0,
                    position: pose.translation.to_array(),
                    rotation: pose.rotation.to_array(),
                    crouched: ground.is_some_and(|ground| ground.crouched),
                })
                .collect(),
        );
    }
}
