//! A rigid machine on sprung contact points, pushed by one driven belt.
//! The consumer supplies dimensions, tuning and control. Nothing here knows the game's vehicles.
use super::*;
use avian3d::interpolation::TransformEasingSystems;
use balance::Stance;
use body::*;
use settings::RunnerKind;

mod balance;
mod belt;
mod body;
mod ground;
mod payload;
mod settings;
#[cfg(test)]
mod tests;
pub use ground::{Ground, GroundCover};
pub use payload::Payload;
pub use settings::Vehicle;

/// Contact rays start this far above the machine's origin, which rests at ground level.
const MOUNT: f32 = 0.6;
/// Sideways grip builds up with the slip angle below this speed in m/s as if moving at it.
const SLOW: f32 = 0.35;

pub struct VehiclePlugin;

/// Runs in FixedUpdate. Write `VehicleControl` before it and read `VehicleState` after it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DriveVehicles;

impl Plugin for VehiclePlugin {
    fn build(&self, app: &mut App) {
        // Smoothing between steps would undo a pose set from outside, so set it again.
        app.add_systems(
            RunFixedMainLoop,
            (
                notice_moves.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
                remember_shown
                    .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                    .after(TransformEasingSystems::Ease),
            ),
        )
        .add_systems(
            FixedFirst,
            apply_moves
                .after(TransformEasingSystems::Reset)
                .before(TransformEasingSystems::UpdateStart),
        )
        .add_systems(
            FixedUpdate,
            (attach, payload::carry, choose_body, drive)
                .chain()
                .in_set(DriveVehicles),
        );
    }
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct VehicleControl {
    /// Signed throttle. Negative drives backwards.
    pub throttle: f32,
    pub brake: bool,
    /// Angle of the steered runners in radians, positive to the right.
    pub steer: f32,
    /// Signed rider lean, positive to the right.
    pub lean: f32,
    /// Nobody drives. The machine brakes and then stands still.
    pub parked: bool,
}

#[derive(Component, Clone, Debug, Default)]
pub struct VehicleState {
    /// Signed forward speed in m/s.
    pub speed: f32,
    pub belt_speed: f32,
    /// Number of runners that touch the ground.
    pub contacts: usize,
    /// Ground height under each runner, relative to the origin and limited by the travel.
    pub runners: Vec<f32>,
    /// How deep each runner has sunk into loose ground below any rut, in metres.
    pub sink: Vec<f32>,
    /// Depth of each loaded runner below the untouched surface, or nothing in the air.
    pub pressed: Vec<Option<f32>>,
    /// Depth of the rut under each runner in the last step.
    ruts: Vec<f32>,
    /// Depth of the hole that the spinning belt has dug.
    pub trench: f32,
    /// Change of velocity in m/s during the last step. Hard impacts stand out.
    pub knock: f32,
    velocity: Option<Vec3>,
    /// The last smoothed pose, and a pose that something else has set since.
    shown: Option<Transform>,
    moved: Option<Transform>,
    rest: f32,
    /// Metres the machine has crept over its standing belt.
    stretch: f32,
}

struct Touch {
    runner: usize,
    point: Vec3,
    normal: Vec3,
    load: f32,
    side_grip: f32,
    belt_grip: f32,
    sink: f32,
    /// Horizontal axes in the plane of the ground.
    ahead: Vec3,
    side: Vec3,
    velocity: Vec3,
}

type Machine<'a> = (
    Forces,
    &'a RigidBody,
    &'a Vehicle,
    &'a VehicleControl,
    &'a mut VehicleState,
    Option<&'a Payload>,
);

fn drive(
    time: Res<Time>,
    spatial: SpatialQuery,
    cover: Option<Res<GroundCover>>,
    mut vehicles: Query<Machine>,
) {
    let dt = time.delta_secs();
    if dt <= 0. {
        return;
    }
    let filter = solids();
    for (mut body, kind, vehicle, control, mut state, payload) in &mut vehicles {
        if *kind != RigidBody::Dynamic {
            continue;
        }
        let mass = vehicle.mass + payload.map_or(0., Payload::mass);
        let (origin, rotation) = (body.position(), body.rotation());
        let velocity = body.linear_velocity();
        state.knock = state
            .velocity
            .replace(velocity)
            .map_or(0., |before| before.distance(velocity));
        let (up, forward) = (rotation * Vec3::Y, rotation * Vec3::NEG_Z);
        let Ok(down) = Dir3::new(-up) else { continue };
        state.runners.clear();
        state.sink.resize(vehicle.runners.len(), 0.);
        state.ruts.resize(vehicle.runners.len(), 0.);
        state.pressed.clear();
        state.pressed.resize(vehicle.runners.len(), None);
        let (mut trench, mut under_belt) = (state.trench, None);
        let slip = state.belt_speed - state.speed;
        let lean = control.lean.clamp(-1., 1.) * vehicle.cover.lean;
        let mut touching = Vec::with_capacity(vehicle.runners.len());
        for (index, runner) in vehicle.runners.iter().enumerate() {
            let mount = origin + rotation * Vec3::new(runner.at.x, MOUNT, runner.at.y);
            let reach = MOUNT + runner.sag;
            let hit = spatial
                .cast_ray(mount, down, reach, true, &filter)
                .filter(|hit| hit.normal.dot(up) > 0.3);
            let Some(hit) = hit else {
                state.runners.push(-runner.sag);
                continue;
            };
            let surface = mount - up * hit.distance;
            let ground = cover
                .as_ref()
                .map_or(Ground::default(), |cover| cover.at(surface));
            if runner.kind == RunnerKind::Driven {
                under_belt.get_or_insert(ground);
            }
            // The front drops less than the track into the hole.
            let hole = match runner.kind {
                RunnerKind::Driven => trench,
                RunnerKind::Steered => trench * 0.5,
            };
            let spin = match runner.kind {
                RunnerKind::Driven => slip,
                RunnerKind::Steered => 0.,
            };
            let speed = body.linear_velocity().length();
            // Leaning presses the inner side down into the snow and lifts the outer.
            let tilt = runner.at.x * lean.tan() * vehicle.cover.softness(ground, speed);
            // The runner stays as low as it was when a rut begins or ends.
            let before = std::mem::replace(&mut state.ruts[index], ground.rut);
            let sink = &mut state.sink[index];
            *sink = (*sink + before - ground.rut).max(0.);
            vehicle
                .cover
                .settle(sink, ground, speed, spin, hole + tilt, dt);
            let sink = *sink;
            let (side_grip, belt_grip) = vehicle.cover.grips(ground, sink, runner.kind);
            let distance = hit.distance + ground.rut + sink;
            let squeezed = reach - distance;
            if squeezed <= 0. {
                state.runners.push(-runner.sag);
                continue;
            }
            state
                .runners
                .push((squeezed - runner.sag).min(runner.travel - runner.sag));
            let point = mount - up * distance;
            let velocity = body.velocity_at_point(point);
            // Beyond its travel the spring meets a bump stop, several times as stiff.
            let stop = (squeezed - runner.travel).max(0.) * runner.spring * 4.;
            let load = runner.spring * squeezed.min(runner.travel) + stop
                - runner.damping * velocity.dot(up);
            if load <= 0. {
                continue;
            }
            state.pressed[index] = Some(ground.rut + sink);
            let heading = match runner.kind {
                RunnerKind::Steered => {
                    rotation * (Quat::from_rotation_y(-control.steer) * Vec3::NEG_Z)
                }
                RunnerKind::Driven => forward,
            };
            let ahead = heading.reject_from(hit.normal).normalize_or(heading);
            touching.push(Touch {
                runner: index,
                point,
                normal: hit.normal,
                load,
                side_grip: runner.side_grip * side_grip,
                belt_grip: vehicle.belt.grip * belt_grip,
                sink,
                ahead,
                side: ahead.cross(hit.normal),
                velocity,
            });
        }

        if let Some(ground) = under_belt {
            vehicle
                .cover
                .trench(&mut trench, ground, state.speed, slip, dt);
        }
        state.trench = trench;
        let on_belt = |t: &&Touch| vehicle.runners[t.runner].kind == RunnerKind::Driven;
        let belt_load: f32 = touching.iter().filter(on_belt).map(|t| t.load).sum();
        let most: f32 = touching
            .iter()
            .filter(on_belt)
            .map(|t| t.load * t.belt_grip)
            .sum();
        let over_ground = touching
            .iter()
            .filter(on_belt)
            .map(|t| t.velocity.dot(t.ahead) * t.load)
            .sum::<f32>()
            / belt_load.max(1.);
        // Strong enough to hold, weak enough never to reverse the motion within a step.
        let stiffness = if belt_load > 0. { mass * 0.4 / dt } else { 0. };
        let mut push = vehicle.belt.step(
            &mut state.belt_speed,
            control,
            over_ground,
            most,
            stiffness,
            dt,
        );
        // A standing belt holds on to one spot, so the machine does not creep down a slope.
        state.stretch = if state.belt_speed == 0. && over_ground.abs() < 0.4 && belt_load > 0. {
            state.stretch + over_ground * dt
        } else {
            0.
        };
        push = (push - state.stretch * mass * 60.).clamp(-most, most);
        // A belt that spins or locks has little grip left sideways.
        let used = push / most.max(1.);
        let spare = (1. - used * used)
            .max(0.)
            .sqrt()
            .max(vehicle.belt.spin_side);
        for touch in &touching {
            let runner = &vehicle.runners[touch.runner];
            let along = touch.velocity.dot(touch.ahead);
            let across = touch.velocity.dot(touch.side);
            let mut grip = touch.side_grip * touch.load;
            // Sliding resistance, and snow pushed aside that weighs more at speed.
            let drag = runner.glide * touch.load
                + vehicle.cover.plow
                    * touch.sink
                    * (1. + (along / vehicle.cover.plow_speed).powi(2));
            let mut force =
                touch.normal * touch.load - touch.ahead * (drag * (along / 0.5).clamp(-1., 1.));
            if runner.kind == RunnerKind::Driven {
                force += touch.ahead * (push * touch.load / belt_load.max(1.));
                grip *= spare;
            }
            // Full grip at a slip angle of about 10 degrees.
            let slip = across / (0.18 * along.abs().max(SLOW));
            let enough = 0.9 * mass / touching.len() as f32 * across.abs() / dt;
            force -= touch.side * (slip.clamp(-1., 1.) * grip).clamp(-enough, enough);
            body.apply_force_at_point(force, touch.point);
        }

        let velocity = body.linear_velocity();
        body.apply_force(-velocity * velocity.length() * vehicle.air_drag);
        let ground: Vec3 = touching.iter().map(|t| t.normal * t.load).sum();
        let level = ground.normalize_or(Vec3::Y);
        let soft = under_belt.map_or(0., |ground| {
            vehicle.cover.softness(ground, velocity.length())
        });
        if !control.parked {
            let stance = Stance {
                rotation,
                velocity,
                spin: body.angular_velocity(),
                level,
                airborne: touching.is_empty(),
                lean,
                soft,
            };
            let (carve, yaw_inertia) = (vehicle.cover.carve, vehicle.inertia.y);
            let shift = control.lean.clamp(-1., 1.);
            let help = &vehicle.balance;
            body.apply_torque(help.torque(stance, shift, carve, yaw_inertia));
        }
        state.contacts = touching.len();
        state.speed = velocity.dot(forward);
    }
}
