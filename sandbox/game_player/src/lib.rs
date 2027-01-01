//! Sandbox locomotion. Does not read hardware, own a camera or create meshes.
use bevy::prelude::*;
use game_core::{
    Actions, BoxSize, NetworkPlay, Phase, Player, RemoteControl, RemotePlayer, Replica,
    SessionPlayer, ViewYaw, Walkable, read_ron,
};
use serde::Deserialize;

#[derive(Resource, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Movement {
    slow_speed: f32,
    jump_speed: f32,
    air_control: f32,
    walk_speed: f32,
    sprint_speed: f32,
    edge_margin: f32,
    steering_time: f32,
    turn_time: f32,
    turn_degrees_per_second: f32,
}

pub struct PlayerPlugin(Movement);

impl PlayerPlugin {
    pub fn load(path: &str) -> Result<Self, String> {
        let config: Movement = read_ron(path)?;
        if ![
            config.walk_speed,
            config.slow_speed,
            config.jump_speed,
            config.sprint_speed,
            config.steering_time,
            config.turn_time,
            config.turn_degrees_per_second,
        ]
        .iter()
        .all(|v| v.is_finite() && *v > 0.0)
            || !(0.01..=1.).contains(&config.air_control)
            || config.slow_speed > config.walk_speed
            || config.walk_speed > config.sprint_speed
            || !config.edge_margin.is_finite()
            || config.edge_margin < 0.0
        {
            return Err(format!(
                "{path}: expected ordered positive speeds, air_control in 0.01..=1, positive response times and a nonnegative edge margin"
            ));
        }
        Ok(Self(config))
    }
}

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0)
            .init_resource::<Actions>()
            .init_resource::<ViewYaw>()
            .init_resource::<game_core::ManualYawDelta>()
            .add_systems(
                Update,
                (
                    spawn.in_set(game_core::SpawnPlayer),
                    walk.in_set(game_core::SteerPlayer),
                )
                    .chain(),
            );
    }
}

#[derive(Component)]
struct Bounds {
    min: Vec2,
    max: Vec2,
}

/// Relocate on the current slab without carrying momentum across the jump.
pub fn teleport(world: &mut World, destination: Vec2) -> Result<(), &'static str> {
    let mut query =
        world.query_filtered::<(&mut Transform, &Bounds, &mut Steering), (With<Player>, Without<RemotePlayer>, Without<Replica>)>();
    let (mut pose, bounds, mut steering) =
        query.single_mut(world).map_err(|_| "Expected one player")?;
    if !destination.is_finite()
        || !destination.cmpge(bounds.min).all()
        || !destination.cmple(bounds.max).all()
    {
        return Err("Destination outside walkable bounds");
    }
    pose.translation.x = destination.x;
    pose.translation.z = destination.y;
    steering.velocity = Vec2::ZERO;
    Ok(())
}

#[derive(Component, Default)]
struct Steering {
    velocity: Vec2,
    facing: Quat,
}

impl Steering {
    fn advance(&mut self, target: Vec2, dt: f32, response: f32) -> Vec2 {
        // Integrate exponential velocity smoothing over the frame, including reversals.
        let blend = -(-dt / response).exp_m1();
        let difference = self.velocity - target;
        self.velocity -= difference * blend;
        if target == Vec2::ZERO && self.velocity.length_squared() < 0.0001 {
            self.velocity = Vec2::ZERO;
        }
        target * dt + difference * (response * blend)
    }
}

fn spawn(
    mut commands: Commands,
    surfaces: Query<(&Transform, &BoxSize, Has<game_core::SnowmobileStart>), Added<Walkable>>,
    settings: Res<Movement>,
    network: Option<Res<NetworkPlay>>,
) {
    for (surface, size, ride) in &surfaces {
        let center = surface.translation.xz();
        let half = (size.0.xz() * 0.5 - Vec2::splat(settings.edge_margin)).max(Vec2::ZERO);
        let mut player = commands.spawn((
            DespawnOnExit(Phase::Sandbox),
            Player,
            Steering::default(),
            Bounds {
                min: center - half,
                max: center + half,
            },
            Transform::from_translation(surface.translation + Vec3::Y * size.0.y * 0.5),
        ));
        if let Some(network) = &network {
            player.insert(SessionPlayer(network.local_id));
            if !network.authoritative {
                player.insert(Replica);
            }
        } else if ride {
            player.insert(game_core::Snowmobile::default());
        }
    }
}

/// Spawn an authenticated guest on the host using the same controller and walkable bounds.
/// Slot is a compact lobby position, not a network-selected coordinate.
pub fn spawn_guest(world: &mut World, id: u64, slot: usize) -> Option<Entity> {
    let settings = *world.get_resource::<Movement>()?;
    let (surface, size) = {
        let mut surfaces = world.query_filtered::<(&Transform, &BoxSize), With<Walkable>>();
        let (surface, size) = surfaces.single(world).ok()?;
        (*surface, size.0)
    };
    let center = surface.translation.xz();
    let half = (size.xz() * 0.5 - Vec2::splat(settings.edge_margin)).max(Vec2::ZERO);
    let offset = Vec2::new((slot % 4) as f32 * 2., (slot / 4) as f32 * 2.);
    let at = (center + offset).clamp(center - half, center + half);
    Some(
        world
            .spawn((
                DespawnOnExit(Phase::Sandbox),
                Player,
                RemotePlayer,
                SessionPlayer(id),
                RemoteControl::default(),
                Steering::default(),
                Bounds {
                    min: center - half,
                    max: center + half,
                },
                Transform::from_xyz(at.x, surface.translation.y + size.y * 0.5, at.y),
            ))
            .id(),
    )
}

type Walker<'a> = (
    &'a mut Transform,
    &'a Bounds,
    &'a mut Steering,
    Option<&'a mut game_core::MotionRequest>,
    Option<&'a game_core::GroundContact>,
    Option<&'a mut game_core::Snowmobile>,
    Option<&'a mut RemoteControl>,
);

fn walk(
    time: Res<Time>,
    actions: Res<Actions>,
    yaw: Res<ViewYaw>,
    manual: Res<game_core::ManualYawDelta>,
    settings: Res<Movement>,
    mut players: Query<Walker, (With<Player>, Without<Replica>)>,
) {
    let dt = time.delta_secs();
    for (mut transform, bounds, mut steering, request, contact, machine, remote) in &mut players {
        let (actions, yaw, manual) = match remote {
            Some(mut remote) => {
                let sample = (
                    remote.actions,
                    remote.yaw,
                    std::mem::take(&mut remote.manual_yaw),
                );
                remote.actions.jump = false;
                sample
            }
            None => (*actions, yaw.0, manual.0),
        };
        let input = actions.movement.clamp_length_max(1.0);
        let stick_dir = Quat::from_rotation_y(yaw) * Vec3::new(input.x, 0., input.y);
        let speed = if actions.sprint {
            settings.sprint_speed
        } else {
            settings.walk_speed
        };
        let mut step_off = Vec2::ZERO;
        let riding = machine.is_some_and(|mut sled| {
            if actions.toggle_ride
                && dt > 0.
                && contact.is_none_or(|c| c.normal.is_some() && !c.crouched)
            {
                match sled.parked {
                    Some(parked) if parked.translation.distance(transform.translation) > 2. => {
                        return false;
                    }
                    Some(_) => sled.parked = None,
                    None => {
                        step_off = (transform.rotation * Vec3::X).xz() * 1.1;
                        let normal = contact.and_then(|c| c.normal).unwrap_or(Vec3::Y);
                        sled.parked = Some((*transform).with_rotation(
                            Quat::from_rotation_arc(Vec3::Y, normal) * transform.rotation,
                        ));
                    }
                }
                steering.velocity = Vec2::ZERO;
            }
            sled.parked.is_none()
        });
        let speed = if actions.slow || actions.crouch || contact.is_some_and(|c| c.crouched) {
            settings.slow_speed
        } else {
            speed
        };
        let aiming = actions.orbit_held && dt > 0.;
        let dir = if riding {
            let throttle = (actions.drive - input.y).clamp(-1., 1.);
            let turn = (actions.turn + input.x).clamp(-1., 1.);
            let mouse = if aiming { manual } else { 0. };
            transform.rotation =
                (Quat::from_rotation_y(mouse - turn * 1.85 * dt) * transform.rotation).normalize();
            steering.facing = transform.rotation;
            transform.rotation * Vec3::NEG_Z * throttle
        } else if actions.drive != 0. || actions.turn != 0. || aiming {
            let keyboard = -actions.turn * settings.turn_degrees_per_second.to_radians() * dt;
            let mouse = if aiming { manual } else { 0. };
            // Integrate heading directly so releasing a key stops angular motion immediately.
            let rotation = Quat::from_rotation_y(keyboard + mouse) * transform.rotation;
            transform.rotation = rotation.normalize();
            steering.facing = transform.rotation;
            if input != Vec2::ZERO {
                stick_dir
            } else {
                transform.rotation * Vec3::NEG_Z * actions.drive
            }
        } else {
            if input != Vec2::ZERO {
                steering.facing = Quat::from_rotation_y((-stick_dir.x).atan2(-stick_dir.z));
            }
            transform.rotation = transform
                .rotation
                .slerp(steering.facing, -(-dt / settings.turn_time).exp_m1());
            stick_dir
        };
        let start = transform.translation.xz();
        let speed = if riding {
            if actions.brake {
                0.
            } else if actions.drive - input.y < 0. {
                6.
            } else {
                16.
            }
        } else {
            speed
        };
        let response = if riding {
            if actions.brake {
                0.09
            } else if dir == Vec3::ZERO {
                0.7
            } else {
                0.38
            }
        } else if dir == Vec3::ZERO {
            settings.steering_time * 0.55
        } else {
            settings.steering_time
        };
        let response = if contact.is_some_and(|c| c.normal.is_none()) {
            response / settings.air_control
        } else {
            response
        };
        let next = start + step_off + steering.advance(dir.xz() * speed, dt, response);
        let end = next.clamp(bounds.min, bounds.max);
        if end.x != next.x {
            steering.velocity.x = 0.;
        }
        if end.y != next.y {
            steering.velocity.y = 0.;
        }
        if let Some(mut request) = request {
            request.displacement = end - start;
            request.crouch = !riding && actions.crouch;
            request.jump_speed = if !riding && actions.jump {
                settings.jump_speed
            } else {
                0.
            };
        } else {
            // Independent headless tests and camera tools can omit physics.
            transform.translation.x = end.x;
            transform.translation.z = end.y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn reversing_is_continuous_and_frame_rate_independent() {
        let simulate = |steps| {
            let mut motion = Steering {
                velocity: Vec2::X * 4.,
                ..default()
            };
            let mut distance = Vec2::ZERO;
            for _ in 0..steps {
                distance += motion.advance(Vec2::NEG_X * 4., 0.03 / steps as f32, 0.065);
            }
            assert!(motion.velocity.x > 0. && motion.velocity.x < 4.);
            distance
        };
        assert!(simulate(1).distance(simulate(6)) < 0.00001);
    }

    #[test]
    fn moves_without_devices_camera_renderer_or_physics() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            PlayerPlugin(Movement {
                slow_speed: 2.,
                jump_speed: 5.,
                air_control: 0.2,
                walk_speed: 4.0,
                sprint_speed: 8.0,
                edge_margin: 0.6,
                steering_time: 0.065,
                turn_time: 0.085,
                turn_degrees_per_second: 150.,
            }),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));
        app.world_mut().spawn((
            Walkable,
            BoxSize(Vec3::new(8., 2., 12.)),
            Transform::from_xyz(3., 1., 5.),
        ));
        app.update();
        app.world_mut().resource_mut::<Actions>().movement = Vec2::NEG_Y;
        app.update();
        let mut player = app.world_mut().query_filtered::<&Transform, With<Player>>();
        let first = player.single(app.world()).unwrap().translation;
        assert_eq!(first.y, 2.);
        assert!((4.6..5.).contains(&first.z));
        app.world_mut().resource_mut::<Actions>().sprint = true;
        app.update();
        let second = player.single(app.world()).unwrap().translation;
        assert!((0.4..0.8).contains(&(first.z - second.z)));
        app.world_mut().resource_mut::<ViewYaw>().0 = std::f32::consts::FRAC_PI_2;
        app.update();
        let facing = player.single(app.world()).unwrap().rotation * Vec3::NEG_Z;
        assert!(facing.x < -0.1 && facing.z < -0.1);
        for _ in 0..10 {
            app.update();
        }
        let edge = player.single(app.world()).unwrap().translation;
        assert!((edge.x + 0.4).abs() < 0.001);
        assert!(edge.z < second.z && edge.z > second.z - 0.6);
    }
}
