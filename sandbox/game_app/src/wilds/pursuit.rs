use bevy::prelude::*;
use game_core::Player;
use game_player::Snowmobile;
use game_camera::CameraTarget;
use game_world::Phase;

use super::{Stream, land};
use super::wildlife::Reindeer;

const SPAWN_DELAY: f32 = 2.0;
const SPAWN_DISTANCE: f32 = 35.0;
const ESCAPE_DISTANCE: f32 = 500.0;
const MAX_SPEED: f32 = 25.0;
const IMPACT_SPEED: f32 = 3.0;
const IMPACT_RADIUS: f32 = 1.15;
const STOP_DISTANCE: f32 = 4.0;

#[derive(Component)]
struct Pursuer;

#[derive(Component)]
struct PursuitDriver;

#[derive(Resource, Default)]
struct Pursuit {
    pending: Option<f32>,
    previous: Option<Vec3>,
    machine: Option<Entity>,
    driver: Option<Entity>,
    stuck_time: f32,
    on_foot: bool,
    hits: u32,
    cooldown: f32,
    knockout: f32,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Pursuit>()
        .add_systems(
            Update,
            (detect_impact, spawn_pursuer, chase, melee)
                .chain()
                .run_if(in_state(Phase::Sandbox)),
        )
        .add_systems(OnExit(Phase::Sandbox), cleanup);
}

fn detect_impact(
    mut commands: Commands,
    mut pursuit: ResMut<Pursuit>,
    players: Query<Entity, (With<Player>, With<CameraTarget>)>,
    sleds: Query<(&Snowmobile, &Transform), Without<Pursuer>>,
    animals: Query<(Entity, &Transform), With<Reindeer>>,
) {
    let Some(player) = players.iter().next() else {
        pursuit.previous = None;
        return;
    };

    let Some((sled, pose)) = sleds.iter()
        .find(|(sled, _)| sled.rider == Some(player))
    else {
        pursuit.previous = None;
        return;
    };

    let front = pose.translation
        + pose.rotation * Vec3::new(0.0, 0.0, -0.85);

    let previous = pursuit.previous.replace(front)
        .unwrap_or(front);

    if sled.speed.abs() < IMPACT_SPEED {
        return;
    }

    if previous.distance(front) > 20.0 {
        return;
    }

    let segment = front - previous;

    for (entity, animal) in &animals {
        let target = animal.translation;

        let t = if segment.length_squared() > 0.0001 {
            ((target - previous).dot(segment)
                / segment.length_squared())
                .clamp(0.0, 1.0)
        } else {
            0.0
        };

        let nearest = previous + segment * t;

        if nearest.xz().distance(target.xz()) < IMPACT_RADIUS
            && (nearest.y - target.y).abs() < 1.5
        {
            commands.entity(entity).despawn();

            if pursuit.machine.is_none()
                && pursuit.pending.is_none()
            {
                pursuit.pending = Some(SPAWN_DELAY); println!("[PURSUIT] Reindeer hit!");
            }

            break;
        }
    }
}

fn spawn_pursuer(
    mut commands: Commands,
    time: Res<Time>,
    stream: Option<Res<Stream>>,
    mut pursuit: ResMut<Pursuit>,
    players: Query<&Transform, (With<Player>, With<CameraTarget>)>,
) {
    if pursuit.machine.is_some() {
        return;
    }

    let Some(remaining) = pursuit.pending else {
        return;
    };

    let remaining = remaining - time.delta_secs();

    pursuit.pending = Some(remaining);

    if remaining > 0.0 {
        return;
    }

    let Some(seed) = stream.and_then(|s| s.seed) else { println!("[PURSUIT] Missing terrain seed");
        return;
    };

    let Some(player) = players.iter().next() else {
        return;
    };

    let forward = (player.rotation * Vec3::NEG_Z)
        .xz()
        .normalize_or_zero();

    let mut spawn = None;

    for i in 0..16 {
        let angle = i as f32 * 0.3926991;

        let direction = Vec2::new(
            -forward.x * angle.cos()
                + forward.y * angle.sin(),
            -forward.x * angle.sin()
                - forward.y * angle.cos(),
        );

        let p = player.translation.xz()
            + direction * SPAWN_DISTANCE;

        let h = land::height(seed, p);

        if h <= land::ICE + 0.5 {
            continue;
        }

        let flat = [
            Vec2::X, -Vec2::X,
            Vec2::Y, -Vec2::Y
        ].iter().all(|offset| {
            (land::height(seed, p + *offset * 2.0) - h)
                .abs() < 0.6
        });

        if flat || i >= 8 {
            spawn = Some(Vec3::new(p.x, h + 0.15, p.y));
            break;
        }
    }

    let Some(position) = spawn else {
        pursuit.pending = Some(1.0); println!("[PURSUIT] No suitable terrain");
        return;
    };

    let direction = (player.translation - position)
        .xz()
        .normalize_or_zero();

    let yaw = (-direction.x).atan2(-direction.y);

    let driver = commands.spawn((
        Name::new("Reindeer owner"), PursuitDriver,
        game_app::avatar::Figure {
            coat: Color::srgb(0.15, 0.28, 0.18),
            hat: Color::srgb(0.12, 0.12, 0.14),
            hair: Color::srgb(0.25, 0.18, 0.12),
            beard: true,
        },
        Transform::default(),
    )).id();

    let machine = commands.spawn((
        Name::new("Pursuer snowmobile"),
        Pursuer,
        Snowmobile::ridden_by(driver),
        Transform::from_translation(position)
            .with_rotation(Quat::from_rotation_y(yaw)),
    )).id();

    pursuit.machine = Some(machine); println!("[PURSUIT] Spawned at {:?}", position);
    pursuit.driver = Some(driver);
    pursuit.pending = None;
    pursuit.stuck_time = 0.0;
    pursuit.on_foot = false;
    pursuit.hits = 0;
    pursuit.cooldown = 0.0;
    pursuit.knockout = 0.0;
}

fn chase(
    mut commands: Commands,
    time: Res<Time>,
    stream: Option<Res<Stream>>,
    mut pursuit: ResMut<Pursuit>,
    players: Query<
        &Transform,
        (With<Player>, With<CameraTarget>, Without<Pursuer>)
    >,
    mut machines: Query<
        (&mut Snowmobile, &Transform),
        With<Pursuer>
    >,
) {
    let Some(entity) = pursuit.machine else {
        return;
    };

    let Some(player) = players.iter().next() else {
        return;
    };

    let Ok((mut sled, pose)) = machines.get_mut(entity) else {
        remove_pursuer(&mut commands, &mut pursuit);
        return;
    };

    if pursuit.on_foot {
        sled.throttle = 0.0;
        sled.brake = true;
        return;
    }

    let delta = player.translation.xz()
        - pose.translation.xz();

    let distance = delta.length();

    if distance > ESCAPE_DISTANCE
        || pose.translation.y < -30.0
    {
        remove_pursuer(&mut commands, &mut pursuit);
        return;
    }

    if distance < 5.0 && sled.speed.abs() < 2.0 {
        pursuit.on_foot = true;
        sled.throttle = 0.0;
        sled.brake = true;
        sled.hand_over(None);

        if let Some(driver) = pursuit.driver {
            commands.entity(driver).insert(
                Transform::from_translation(
                    pose.translation + pose.rotation * Vec3::X
                )
            );
        }
        return;
    }

    let dt = time.delta_secs().min(0.1);

    let forward = (pose.rotation * Vec3::NEG_Z)
        .xz()
        .normalize_or_zero();

    let right = (pose.rotation * Vec3::X)
        .xz()
        .normalize_or_zero();

    let mut desired = delta.normalize_or_zero();

    // Prefer a passable route over steep terrain.
    if let Some(seed) = stream.and_then(|s| s.seed) {
        let p = pose.translation.xz();
        let h = land::height(seed, p);

        let mut best = -1000.0_f32;

        for angle in [
            0.0_f32, 0.35, -0.35,
            0.7, -0.7, 1.2, -1.2
        ] {
            let d = Vec2::new(
                desired.x * angle.cos()
                    - desired.y * angle.sin(),
                desired.x * angle.sin()
                    + desired.y * angle.cos(),
            );

            let next = p + d * 8.0;
            let next_h = land::height(seed, next);

            let slope = (next_h - h).abs() / 8.0;

            let score = d.dot(delta.normalize_or_zero())
                - slope * 2.5
                - if next_h <= land::ICE + 0.3 {
                    2.0
                } else {
                    0.0
                };

            if score > best {
                best = score;
                desired = d;
            }
        }
    }

    let error = desired.dot(right)
        .atan2(desired.dot(forward));

    let steering = (error * 0.8).clamp(-0.55, 0.55);

    sled.ski_angle += (steering - sled.ski_angle)
        * (dt * 5.0).min(1.0);

    sled.lean = (sled.ski_angle * 1.5)
        .clamp(-1.0, 1.0);

    let corner_speed = MAX_SPEED
        * (1.0 - error.abs().min(1.5) * 0.45);

    let target_speed = ((distance - STOP_DISTANCE) * 0.8)
        .clamp(0.0, corner_speed.max(3.0));

    sled.brake = distance < STOP_DISTANCE
        || sled.speed > target_speed + 2.0;

    sled.throttle = if sled.brake {
        0.0
    } else {
        ((target_speed - sled.speed) * 0.25)
            .clamp(0.0, 1.0)
    };

    if distance > 12.0 && sled.speed.abs() < 0.5 {
        pursuit.stuck_time += dt;
    } else {
        pursuit.stuck_time = 0.0;
    }

    // Reverse briefly if trapped.
    if pursuit.stuck_time > 5.0 {
        sled.brake = false;
        sled.throttle = -0.65;
        sled.ski_angle = -steering;

        if pursuit.stuck_time > 8.0 {
            pursuit.stuck_time = 0.0;
        }
    }

    if let Some(driver) = pursuit.driver {
        commands.entity(driver).insert(
            pose.with_scale(Vec3::ONE)
        );
    }
}

fn remove_pursuer(
    commands: &mut Commands,
    pursuit: &mut Pursuit,
) {
    if let Some(entity) = pursuit.machine.take() {
        commands.entity(entity).despawn();
    }

    if let Some(entity) = pursuit.driver.take() {
        commands.entity(entity).despawn();
    }

    pursuit.pending = None;
    pursuit.stuck_time = 0.0;
    pursuit.on_foot = false;
    pursuit.hits = 0;
    pursuit.cooldown = 0.0;
    pursuit.knockout = 0.0;
}

fn cleanup(
    mut commands: Commands,
    mut pursuit: ResMut<Pursuit>,
) {
    remove_pursuer(&mut commands, &mut pursuit);
    *pursuit = Pursuit::default();
}
fn melee(
    local_players: Query<Entity, (With<Player>, With<CameraTarget>)>,
    mut player_sleds: Query<
        &mut Snowmobile,
        (Without<Pursuer>, Without<Player>, Without<PursuitDriver>)
    >,
    mut commands: Commands,
    time: Res<Time>,
    stream: Option<Res<Stream>>,
    mut pursuit: ResMut<Pursuit>,
    mut players: Query<
        &mut Transform,
        (With<Player>, With<CameraTarget>, Without<PursuitDriver>, Without<Pursuer>)
    >,
    mut drivers: Query<
        &mut Transform,
        (With<PursuitDriver>, Without<Player>, Without<Pursuer>)
    >,
    mut machines: Query<
        (&mut Snowmobile, &Transform),
        (With<Pursuer>, Without<Player>, Without<PursuitDriver>)
    >,
) {
    if !pursuit.on_foot {
        return;
    }

    let Some(driver_entity) = pursuit.driver else {
        return;
    };

    let Some(machine_entity) = pursuit.machine else {
        return;
    };

    let Some(seed) = stream.and_then(|s| s.seed) else {
        return;
    };

    let Some(mut player) = players.iter_mut().next() else {
        return;
    };

    let Ok(mut driver) = drivers.get_mut(driver_entity) else {
        return;
    };

    let Ok((mut sled, machine)) = machines.get_mut(machine_entity) else {
        return;
    };

    let dt = time.delta_secs().min(0.1);

    if pursuit.knockout > 0.0 {
        pursuit.knockout -= dt;

        if pursuit.knockout <= 0.0 {
            player.rotation = Quat::IDENTITY;
            remove_pursuer(&mut commands, &mut pursuit);
            pursuit.on_foot = false;
            pursuit.hits = 0;
            pursuit.cooldown = 0.0;
        } else {
            player.rotation = Quat::from_rotation_z(1.45);
        }
        return;
    }

    let delta = player.translation.xz()
        - driver.translation.xz();

    let distance = delta.length();

    pursuit.cooldown = (pursuit.cooldown - dt).max(0.0);

    // Return to the machine if the player escapes on foot or by sled.
    if distance > 20.0 {
        let back = machine.translation.xz()
            - driver.translation.xz();

        if back.length() < 1.0 {
            sled.hand_over(Some(driver_entity));
            pursuit.on_foot = false;
            pursuit.hits = 0;
            return;
        }

        let direction = back.normalize_or_zero();
        let p = driver.translation.xz()
            + direction * 5.0 * dt;

        driver.translation = Vec3::new(
            p.x, land::height(seed, p), p.y
        );

        driver.rotation = Quat::from_rotation_y(
            (-direction.x).atan2(-direction.y)
        );
        return;
    }

    let direction = delta.normalize_or_zero();

    if direction.length_squared() > 0.01 {
        driver.rotation = Quat::from_rotation_y(
            (-direction.x).atan2(-direction.y)
        );
    }

    if distance > 1.1 {
        let step = (5.0 * dt).min(distance - 1.0);
        let p = driver.translation.xz() + direction * step;

        driver.translation = Vec3::new(
            p.x, land::height(seed, p), p.y
        );
    }

    if distance < 1.3 && pursuit.cooldown <= 0.0 {
        pursuit.hits += 1;

        if let Some(player_entity) = local_players.iter().next() {
            for mut vehicle in &mut player_sleds {
                if vehicle.rider == Some(player_entity) {
                    vehicle.hand_over(None);

                    commands.entity(player_entity)
                        .remove::<game_core::Carried>();

                    player.translation.x += direction.x * 1.4;
                    player.translation.z += direction.y * 1.4;

                    println!("[PURSUIT] Player knocked off snowmobile");
                    break;
                }
            }
        }
        pursuit.cooldown = 1.2;

        println!("[PURSUIT] Hit {}", pursuit.hits);

        // Small knockback.
        player.translation.x += direction.x * 0.35;
        player.translation.z += direction.y * 0.35;

        if pursuit.hits >= 3 {
            pursuit.knockout = 8.0;
            println!("[PURSUIT] Knockout");
        }
    }

    // Temporary procedural attack motion.
    if pursuit.cooldown > 0.95 {
        let punch = ((pursuit.cooldown - 0.95)
            / 0.25 * std::f32::consts::PI).sin();

        driver.rotation *= Quat::from_rotation_x(
            -punch * 0.25
        );
    }
}