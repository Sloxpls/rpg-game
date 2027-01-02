mod animation;
use super::{Stream, land};
use animation::{animate_reindeer, find_joints};
use bevy::prelude::*;
use game_core::Player;
use game_world::Phase;

pub const REINDEER: &str = "reindeer";
const MAX_HERDS: usize = 4;
const SPAWN_DISTANCE: f32 = 120.0;
const DESPAWN_DISTANCE: f32 = 400.0;
const HERD_SPACING: f32 = 110.0;

const WALK_SPEED: f32 = 1.2;
const RUN_SPEED: f32 = 5.5;

const MODEL_SCALE: f32 = 1.0;
const MODEL_YAW: f32 = 0.0;
const FOOT_OFFSET: f32 = 0.0;

pub(super) fn install(app: &mut App) {
    app.init_resource::<Wildlife>()
        .add_systems(
            Update,
            (spawn_herds, move_reindeer, find_joints, animate_reindeer)
                .chain()
                .run_if(in_state(Phase::Sandbox)),
        )
        .add_systems(OnExit(Phase::Sandbox), cleanup);
}

#[derive(Resource)]
struct Wildlife {
    random: u32,
    timer: f32,
    next_herd: u32,
    seed: Option<u32>,
}

impl Default for Wildlife {
    fn default() -> Self {
        Self {
            random: 812367,
            timer: 0.0,
            next_herd: 0,
            seed: None,
        }
    }
}

impl Wildlife {
    fn random(&mut self) -> f32 {
        self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);

        (self.random >> 8) as f32 / 16777216.0
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Behaviour {
    Idle,
    Walking,
    Alert,
    Fleeing,
    Regrouping,
}

#[derive(Component)]
#[require(animation::Gait)]
pub(super) struct Reindeer {
    herd: u32,
    direction: Vec2,
    speed: f32,
    variation: f32,
    phase: f32,
    fear: f32,
    reaction: f32,
    behaviour: Behaviour,
}

#[cfg(test)]
impl Reindeer {
    /// One that only stands there.
    pub fn standing() -> Self {
        Self {
            herd: 0,
            direction: Vec2::X,
            speed: 0.,
            variation: 0.,
            phase: 0.,
            fear: 0.,
            reaction: 0.,
            behaviour: Behaviour::Idle,
        }
    }
}

fn ground(seed: u32, p: Vec2) -> f32 {
    land::height(seed, p) + FOOT_OFFSET
}

fn suitable(seed: u32, p: Vec2) -> bool {
    let h = land::height(seed, p);

    if !h.is_finite() || h <= land::ICE + 0.5 {
        return false;
    }

    for offset in [Vec2::X * 2.0, -Vec2::X * 2.0, Vec2::Y * 2.0, -Vec2::Y * 2.0] {
        let next = land::height(seed, p + offset);

        if next <= land::ICE + 0.3 || (next - h).abs() > 1.2 {
            return false;
        }
    }

    true
}

fn cleanup(
    mut commands: Commands,
    mut wildlife: ResMut<Wildlife>,
    animals: Query<Entity, With<Reindeer>>,
) {
    for entity in &animals {
        commands.entity(entity).despawn();
    }

    *wildlife = Wildlife::default();
}

fn spawn_herds(
    mut commands: Commands,
    time: Res<Time>,
    stream: Option<Res<Stream>>,
    mut wildlife: ResMut<Wildlife>,
    assets: Option<Res<AssetServer>>,
    players: Query<&Transform, With<Player>>,
    animals: Query<(Entity, &Reindeer, &Transform)>,
) {
    let Some(assets) = assets else {
        return;
    };

    let Some(seed) = stream.and_then(|s| s.seed) else {
        return;
    };

    let Some(player) = players.iter().next() else {
        return;
    };

    if wildlife.seed != Some(seed) {
        for (entity, _, _) in &animals {
            commands.entity(entity).despawn();
        }

        *wildlife = Wildlife::default();
        wildlife.seed = Some(seed);
        wildlife.random = seed;
        return;
    }

    wildlife.timer -= time.delta_secs();

    if wildlife.timer > 0.0 {
        return;
    }

    wildlife.timer = 3.0;

    let player_pos = player.translation.xz();

    let mut herds = std::collections::HashSet::new();
    let mut nearby = Vec::new();

    for (entity, animal, transform) in &animals {
        let p = transform.translation.xz();

        if p.distance(player_pos) > DESPAWN_DISTANCE {
            commands.entity(entity).despawn();
        } else {
            herds.insert(animal.herd);
            nearby.push(p);
        }
    }

    if herds.len() >= MAX_HERDS {
        return;
    }

    let mut location = None;

    for _ in 0..16 {
        let angle = wildlife.random() * std::f32::consts::TAU;

        let direction = Vec2::new(angle.cos(), angle.sin());

        let distance = SPAWN_DISTANCE + wildlife.random() * 65.0;

        let center = player_pos + direction * distance;

        if !suitable(seed, center) {
            continue;
        }

        if nearby.iter().any(|p| p.distance(center) < HERD_SPACING) {
            continue;
        }

        location = Some((center, direction));
        break;
    }

    let Some((center, direction)) = location else {
        return;
    };

    let herd = wildlife.next_herd;
    wildlife.next_herd += 1;

    let count = 5 + (wildlife.random() * 11.0) as usize;

    let mut positions = Vec::new();

    for i in 0..count * 3 {
        if positions.len() >= count {
            break;
        }

        let angle = i as f32 * 2.399963;
        let radius = 3.0 * (i as f32 + 1.0).sqrt();

        let p = center + Vec2::new(angle.cos(), angle.sin()) * radius;

        if suitable(seed, p) {
            positions.push(p);
        }
    }

    if positions.len() < 5 {
        return;
    }

    for p in positions {
        let variation = 0.88 + wildlife.random() * 0.24;
        #[expect(
            clippy::approx_constant,
            reason = "Keep the original seeded phase range"
        )]
        let phase = wildlife.random() * 6.28;
        let reaction = 0.3 + wildlife.random() * 0.8;

        commands.spawn((
            Name::new("Wild reindeer"),
            game_rendering::model_scene(&assets, REINDEER),
            Transform {
                translation: Vec3::new(p.x, ground(seed, p), p.y),
                rotation: Quat::from_rotation_y((-direction.x).atan2(-direction.y) + MODEL_YAW),
                scale: Vec3::splat(MODEL_SCALE * variation),
            },
            Reindeer {
                herd,
                direction,
                speed: 0.0,
                variation,
                phase,
                fear: 0.0,
                reaction,
                behaviour: Behaviour::Idle,
            },
        ));
    }
}

fn move_reindeer(
    time: Res<Time>,
    stream: Option<Res<Stream>>,
    players: Query<&Transform, (With<Player>, Without<Reindeer>)>,
    mut animals: Query<(&mut Reindeer, &mut Transform), Without<Player>>,
    mut previous: Local<Option<Vec2>>,
    mut player_speed: Local<f32>,
) {
    let Some(seed) = stream.and_then(|s| s.seed) else {
        return;
    };

    let Some(player) = players.iter().next() else {
        *previous = None;
        *player_speed = 0.0;
        return;
    };

    let dt = time.delta_secs().min(0.1);

    if dt <= 0.0 {
        return;
    }

    let clock = time.elapsed_secs();
    let player_pos = player.translation.xz();

    let measured_speed = previous
        .map_or(0.0, |p| p.distance(player_pos) / dt)
        .min(50.0);

    *previous = Some(player_pos);

    *player_speed += (measured_speed - *player_speed) * (dt * 3.0).min(1.0);

    let detection = 22.0 + (*player_speed * 4.0).min(110.0);

    let snapshot: Vec<_> = animals
        .iter_mut()
        .map(|(a, t)| (a.herd, t.translation.xz(), a.direction, a.behaviour))
        .collect();

    for (mut animal, mut transform) in &mut animals {
        let p = transform.translation.xz();
        let distance = p.distance(player_pos);

        let mut center = Vec2::ZERO;
        let mut separation = Vec2::ZERO;
        let mut alignment = Vec2::ZERO;
        let mut count = 0.0_f32;
        let mut herd_alarm = false;

        for &(herd, other, heading, state) in &snapshot {
            if herd != animal.herd {
                continue;
            }

            center += other;
            alignment += heading;
            count += 1.0;

            let delta = p - other;
            let d = delta.length();

            if d > 0.01 && d < 3.0 {
                separation += delta.normalize() * (3.0 - d);
            }

            if state == Behaviour::Fleeing && d > 0.01 && d < 25.0 {
                herd_alarm = true;
            }
        }

        center /= count.max(1.0);

        let cohesion = (center - p) * 0.07;
        let alignment = alignment.normalize_or_zero();
        let threatened = distance < detection;

        if threatened {
            animal.fear = (animal.fear + dt).min(5.0);
        } else if herd_alarm && distance < detection + 35.0 {
            animal.fear = animal.fear.max(animal.reaction + 0.1);
        } else {
            animal.fear = (animal.fear - dt * 0.35).max(0.0);
        }

        let cycle = clock * 0.045 + animal.herd as f32 * 1.73;

        let wander = Vec2::new(cycle.cos(), cycle.sin());

        let (desired, speed, state) = if animal.fear > animal.reaction {
            (
                (p - player_pos).normalize_or_zero()
                    + cohesion * 0.4
                    + separation * 0.5
                    + alignment * 0.25,
                RUN_SPEED * animal.variation,
                Behaviour::Fleeing,
            )
        } else if threatened {
            ((player_pos - p).normalize_or_zero(), 0.0, Behaviour::Alert)
        } else if animal.fear > 0.0 {
            (
                wander + cohesion + separation * 0.5,
                WALK_SPEED * 1.8,
                Behaviour::Regrouping,
            )
        } else if (cycle + animal.phase * 0.08).sin() > 0.25 {
            (
                wander + cohesion + separation * 0.5,
                WALK_SPEED * animal.variation,
                Behaviour::Walking,
            )
        } else {
            (animal.direction, 0.0, Behaviour::Idle)
        };

        animal.behaviour = state;

        let desired = desired.normalize_or_zero();

        if desired.length_squared() > 0.001 {
            let turn = if state == Behaviour::Fleeing {
                5.0
            } else {
                1.8
            };

            let current_angle = animal.direction.y.atan2(animal.direction.x);

            let desired_angle = desired.y.atan2(desired.x);

            let difference = (desired_angle - current_angle + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;

            let angle = current_angle + difference.clamp(-turn * dt, turn * dt);

            animal.direction = Vec2::new(angle.cos(), angle.sin());
        }

        animal.speed += (speed - animal.speed) * (dt * 2.8).min(1.0);

        let next = p + animal.direction * animal.speed * dt;

        if suitable(seed, next) {
            transform.translation.x = next.x;
            transform.translation.z = next.y;
        } else {
            animal.direction = Vec2::new(-animal.direction.y, animal.direction.x);

            animal.speed *= 0.5;
        }

        let current = transform.translation.xz();
        transform.translation.y = ground(seed, current);

        let yaw = (-animal.direction.x).atan2(-animal.direction.y) + MODEL_YAW;

        transform.rotation = transform
            .rotation
            .slerp(Quat::from_rotation_y(yaw), (dt * 5.0).min(1.0));
    }
}
