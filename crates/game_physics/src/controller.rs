use super::*;
use game_core::{GroundContact, MotionRequest, Player, SteerPlayer};

pub struct ControllerPlugin;
impl Plugin for ControllerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Limits>()
            .add_systems(
                Update,
                attach.after(game_core::SpawnPlayer).before(SteerPlayer),
            )
            .add_systems(
                Update,
                (resize, sled_clearance, move_player)
                    .chain()
                    .after(SteerPlayer),
            );
    }
}

#[derive(Component, Default)]
struct Motor {
    vertical: f32,
    landing: f32,
    platform: Option<(Entity, Vec3)>,
}

type NewWalker = (
    With<Player>,
    Without<RigidBody>,
    Without<game_core::Replica>,
);

fn attach(mut commands: Commands, players: Query<Entity, NewWalker>) {
    for entity in &players {
        commands.entity(entity).insert((
            RigidBody::Kinematic,
            CustomPositionIntegration,
            capsule(false),
            CollisionLayers::new(Layer::Walker, [Layer::World, Layer::Prop]),
            Motor::default(),
            MotionRequest::default(),
            GroundContact::default(),
        ));
    }
}

use game_core::Locomotion;

#[derive(Resource, Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Limits {
    slope_degrees: f32,
    step_height: f32,
    snap: f32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            slope_degrees: 45.,
            step_height: 0.25,
            snap: 0.18,
        }
    }
}
impl Limits {
    pub(super) fn valid(&self) -> bool {
        (1.0..=85.).contains(&self.slope_degrees)
            && (0.0..=0.5).contains(&self.step_height)
            && (0.0..=0.5).contains(&self.snap)
    }
}

fn capsule(crouch: bool) -> Collider {
    Collider::capsule_endpoints(
        0.35,
        Vec3::Y * 0.35,
        Vec3::Y * if crouch { 0.85 } else { 1.45 },
    )
}

fn solids() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([Layer::World, Layer::Prop])
}

fn resize(
    mut commands: Commands,
    time: Res<Time>,
    spatial: SpatialQuery,
    mut players: Query<(Entity, &Transform, &MotionRequest, &mut GroundContact)>,
) {
    if time.delta().is_zero() {
        return;
    }
    for (id, pose, request, mut ground) in &mut players {
        if request.crouch == ground.crouched {
            continue;
        }
        if !request.crouch
            && spatial
                .cast_shape(
                    &Collider::sphere(0.35),
                    pose.translation + Vec3::Y * 0.85,
                    Quat::IDENTITY,
                    Dir3::Y,
                    &ShapeCastConfig {
                        max_distance: 0.605,
                        ..default()
                    },
                    &solids(),
                )
                .is_some()
        {
            ground.ceiling = true;
            continue;
        }
        ground.crouched = request.crouch;
        ground.ceiling = false;
        commands.entity(id).insert(capsule(request.crouch));
    }
}

// Keep the skis and rear track clear of walls in the direction of travel.
// The regular capsule sweep still owns ground contact, sliding and slopes.
fn sled_clearance(
    scene: super::SceneQuery,
    mut riders: Query<(&Transform, &game_core::Snowmobile, &mut MotionRequest)>,
) {
    for (pose, sled, mut request) in &mut riders {
        if sled.parked.is_some() {
            continue;
        }
        let delta = request.displacement;
        let Ok(dir) = Dir3::new(Vec3::new(delta.x, 0., delta.y)) else {
            continue;
        };
        let alignment = pose.forward().dot(*dir);
        let reach = 0.6 + if alignment >= 0. { 1.15 } else { 0.55 } * alignment.abs();
        let radius = 0.25;
        let length = delta.length();
        if let Some(hit) = scene.sphere(
            pose.translation + Vec3::Y * 1.1,
            dir,
            length + reach - radius,
            radius,
        ) {
            request.displacement *= ((hit.distance + radius - reach) / length).clamp(0., 1.);
        }
    }
}

fn move_player(
    time: Res<Time>,
    gravity: Res<Gravity>,
    limits: Res<Limits>,
    movement: MoveAndSlide,
    spatial: SpatialQuery,
    platforms: Query<&Position, With<MovingPlatform>>,
    mut players: Query<(
        &mut Transform,
        &Collider,
        &mut Motor,
        &mut MotionRequest,
        &mut GroundContact,
    )>,
) {
    let dt = time.delta_secs();
    if dt <= 0. {
        return;
    }
    let filter = solids();
    let config = MoveAndSlideConfig {
        skin_width: 0.002,
        ..default()
    };
    let min_y = limits.slope_degrees.to_radians().cos();
    for (mut pose, shape, mut motor, mut request, mut ground) in &mut players {
        let start = pose.translation;
        let carry = motor
            .platform
            .take()
            .and_then(|(id, previous)| platforms.get(id).ok().map(|pos| pos.0 - previous))
            .unwrap_or_default();
        let supported = ground.normal.is_some();
        let delta = std::mem::take(&mut request.displacement);
        let jump = std::mem::take(&mut request.jump_speed);
        if supported && !ground.crouched && jump > 0. {
            motor.vertical = jump;
        }
        motor.vertical += gravity.0.y * dt;
        let cast = |origin, dir, length| {
            spatial.cast_shape(
                shape,
                origin,
                Quat::IDENTITY,
                dir,
                &ShapeCastConfig {
                    max_distance: length,
                    ..default()
                },
                &filter,
            )
        };
        let mut blocked = false;
        let mut overhead = false;
        let mut velocity = Vec3::new(delta.x / dt, motor.vertical, delta.y / dt);
        if supported
            && motor.vertical <= 0.
            && let Some(n) = ground.normal
        {
            velocity.y = -(velocity.x * n.x + velocity.z * n.z) / n.y;
        }
        velocity += carry / dt;
        let output = movement.move_and_slide(
            shape,
            start,
            Quat::IDENTITY,
            velocity,
            time.delta(),
            &config,
            &filter,
            |hit| {
                if hit.normal.y < -0.01 {
                    overhead = true;
                }
                if hit.normal.y >= 0. && hit.normal.y < min_y {
                    blocked = true;
                    if let Ok(flat) = Dir3::new(Vec3::new(hit.normal.x, 0., hit.normal.z)) {
                        *hit.normal = flat;
                    }
                }
                MoveAndSlideHitResponse::Accept
            },
        );
        pose.translation = output.position;
        // A step needs clear headroom, an unobstructed raised sweep and a real tread.
        let stride = Vec3::new(delta.x, 0., delta.y);
        let rise = limits.step_height + 0.005;
        if blocked
            && supported
            && motor.vertical <= 0.
            && limits.step_height > 0.
            && let Ok(dir) = Dir3::new(stride)
        {
            let lifted = start + Vec3::Y * rise;
            let probe = lifted + stride + dir * 0.35;
            if let Some(top) = spatial.cast_ray(probe, Dir3::NEG_Y, rise, true, &filter)
                && top.normal.y >= min_y
                && top.distance > 0.
                && top.distance < rise - 0.002
                && cast(start, Dir3::Y, rise).is_none()
                && cast(lifted, dir, stride.length()).is_none()
            {
                pose.translation = lifted + stride - Vec3::Y * (top.distance - config.skin_width);
            }
        }
        let snap = if supported && motor.vertical <= 0. {
            limits.snap
        } else {
            0.
        };
        let support = cast(pose.translation + Vec3::Y * 0.02, Dir3::NEG_Y, 0.03 + snap)
            .filter(|hit| hit.normal1.y >= min_y && motor.vertical <= 0.);
        ground.normal = support.map(|hit| {
            if snap > 0. && hit.distance > 0.022 {
                pose.translation.y -= hit.distance - 0.022;
            }
            if let Ok(pos) = platforms.get(hit.entity) {
                motor.platform = Some((hit.entity, pos.0));
            }
            hit.normal1
        });
        ground.ceiling = overhead || (ground.crouched && !request.crouch);
        if ground.normal.is_some() {
            if !supported && motor.vertical < -0.5 {
                motor.landing = 0.12;
            }
            motor.vertical = 0.;
        } else if overhead && motor.vertical > 0. {
            motor.vertical = 0.;
        }
        let speed = (pose.translation - start - carry).xz().length() / dt;
        ground.state = if ground.normal.is_none() {
            if motor.vertical > 0. {
                Locomotion::Jumping
            } else {
                Locomotion::Falling
            }
        } else if ground.crouched {
            Locomotion::Crouching
        } else if motor.landing > 0. {
            Locomotion::Landing
        } else if speed < 0.05 {
            Locomotion::Idle
        } else if speed < 3. {
            Locomotion::Walking
        } else {
            Locomotion::Running
        };
        motor.landing = (motor.landing - dt).max(0.);
    }
}
