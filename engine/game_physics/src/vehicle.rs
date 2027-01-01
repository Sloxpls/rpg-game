//! A rigid machine on sprung contact points, pushed by one driven belt.
//! The consumer supplies dimensions, tuning and control. Nothing here knows the game's vehicles.
use super::*;
use avian3d::interpolation::TransformEasingSystems;
use game_core::ExternalMotion;
use serde::Deserialize;

/// Contact rays start this far above the machine's origin, which rests at ground level.
const MOUNT: f32 = 0.6;
/// Sideways grip builds up with the slip angle below this speed in m/s as if moving at it.
const SLOW: f32 = 0.35;
/// A parked machine becomes immovable after this many seconds at rest.
const SETTLE: f32 = 0.5;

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
            (attach, choose_body, drive).chain().in_set(DriveVehicles),
        );
    }
}

/// What covers the solid ground at a place. The default is firm and grips fully.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    /// Depth in metres of loose material that a machine can sink into.
    pub loose: f32,
    /// 0 for full grip, 1 for bare ice.
    pub slick: f32,
    /// Metres the surface has already been pressed down here. What lies below is firmer.
    pub rut: f32,
}

type Lookup = dyn Fn(Vec3) -> Ground + Send + Sync;

/// Optional lookup of the ground cover at a contact point, supplied by the consumer.
#[derive(Resource)]
pub struct GroundCover(Box<Lookup>);

impl GroundCover {
    pub fn new(lookup: impl Fn(Vec3) -> Ground + Send + Sync + 'static) -> Self {
        Self(Box::new(lookup))
    }

    pub fn at(&self, point: Vec3) -> Ground {
        (self.0)(point)
    }
}

/// Dimensions and tuning in SI units. Forward is -Z and the origin is at ground level.
#[derive(Component, Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[require(VehicleControl, VehicleState)]
pub struct Vehicle {
    mass: f32,
    center_of_mass: Vec3,
    /// Resistance to pitch, yaw and roll in kg·m².
    inertia: Vec3,
    /// Solid boxes as size and center.
    hull: Vec<(Vec3, Vec3)>,
    runners: Vec<Runner>,
    belt: Belt,
    balance: Balance,
    cover: Cover,
    /// Newtons per (m/s)².
    air_drag: f32,
}

/// One sprung contact point.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Runner {
    /// Sideways and lengthwise position.
    at: Vec2,
    kind: RunnerKind,
    /// N/m.
    spring: f32,
    /// N per m/s.
    damping: f32,
    /// Distance from full extension to the bump stop.
    travel: f32,
    /// How far the spring is compressed when the origin is at ground level.
    sag: f32,
    /// Largest sideways force as a share of the load.
    side_grip: f32,
    /// Resistance to sliding forwards as a share of the load.
    glide: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
enum RunnerKind {
    Steered,
    Driven,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Belt {
    top_speed: f32,
    reverse_speed: f32,
    /// Engine limits: force in N at low speed and power in W above that.
    force: f32,
    power: f32,
    /// Moving mass of belt and drivetrain in kg.
    mass: f32,
    /// Largest push as a share of the load.
    grip: f32,
    /// Resistance with the throttle released, and with the brake on, in N.
    coast: f32,
    brake: f32,
    /// The rider eases off when the belt runs this much faster than the ground: metres per
    /// second at rest, and a share of the speed on top.
    spin: f32,
    spin_share: f32,
    /// Share of the sideways grip that a spinning or locked belt keeps.
    spin_side: f32,
}

/// Help from the rider's body. Zero strength and lean give a machine without a rider's help.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Balance {
    /// N·m per radian away from the ground's tilt.
    strength: f32,
    /// N·m per radian/s.
    damping: f32,
    /// Largest correction in N·m. Harder forces than this roll the machine over.
    limit: f32,
    /// N·m from leaning fully into a turn.
    lean: f32,
    /// N·m of yaw that catches a skid, per radian beyond a normal slip angle.
    catch: f32,
}

/// How the machine copes with slick and loose ground. Grips are shares of the grip on firm ground.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cover {
    slick_side: f32,
    slick_belt: f32,
    loose_side: f32,
    /// Side grip of the steered runners. They wash out in loose ground where the belt holds.
    loose_steer: f32,
    loose_belt: f32,
    /// Roll in radians that a full lean reaches in deep loose ground, where the inner side sinks.
    lean: f32,
    /// How sharply the tilted machine carves. 1 is the turn that balances the tilt.
    carve: f32,
    /// Deepest the runners sink at rest, in metres. The hull carries the rest.
    max_sink: f32,
    /// Speed in m/s that halves the sinking, because the machine starts to plane.
    plane_speed: f32,
    /// Resistance per runner in N per metre of sinking, and the speed in m/s that doubles it.
    plow: f32,
    plow_speed: f32,
    /// Extra sinking in metres for each m/s the belt spins, while it still moves forward.
    churn: f32,
    /// Deepest a spinning belt can dig, in metres. The hull rests on the snow before that.
    max_dig: f32,
    /// Metres per second of digging for each m/s the belt spins while the machine stands.
    dig: f32,
}

impl Cover {
    /// Move one runner's sinking below the rut towards what the ground allows at this speed.
    fn settle(&self, sink: &mut f32, ground: Ground, speed: f32, slip: f32, trench: f32, dt: f32) {
        let churn = slip.abs() * self.churn;
        let rest = self.max_sink.min(ground.loose * 0.7);
        let planing = 1. + (speed / self.plane_speed).powi(2);
        // Even at full speed a quarter of the sinking remains.
        let fresh = ((rest * (0.25 + 0.75 / planing) + churn).min(rest) - ground.rut).max(0.);
        // Snow that has been driven on gives way much less.
        let firm = (ground.rut / 0.05).min(1.) * 0.6;
        let target =
            (fresh * (1. - firm) + trench).min((self.deepest(ground) - ground.rut).max(0.));
        let target = target.max(0.);
        // It takes half a second at rest or two metres of travel to pack the snow below.
        *sink += (target - *sink) * -(-dt * (2. + speed.abs() / 2.)).exp_m1();
    }

    fn deepest(&self, ground: Ground) -> f32 {
        self.max_dig.min(ground.loose * 0.9)
    }

    /// A belt that spins under a standing machine digs a hole. Driving on or backing up fills it.
    fn trench(&self, trench: &mut f32, ground: Ground, speed: f32, slip: f32, dt: f32) {
        if slip < -1. {
            // Backing up pushes the snow behind the belt into the hole.
            *trench -= 0.15 * dt;
        } else if slip > 2. && speed.abs() < 1. {
            *trench += slip * self.dig * dt;
        } else {
            *trench -= speed.abs() * 0.2 * dt;
        }
        *trench = trench.clamp(0., self.deepest(ground));
    }

    /// How far the rider can tilt the machine here, from 0 on firm ground to 1 in deep snow.
    fn softness(&self, ground: Ground, speed: f32) -> f32 {
        ((ground.loose - ground.rut) / 0.4).clamp(0., 1.) * (speed.abs() / 4.).min(1.)
    }

    /// Side and belt grip as shares of the grip on firm ground.
    fn grips(&self, ground: Ground, sink: f32, kind: RunnerKind) -> (f32, f32) {
        let loose_side = match kind {
            RunnerKind::Steered => self.loose_steer,
            RunnerKind::Driven => self.loose_side,
        };
        let deep = (sink / self.max_sink).clamp(0., 1.);
        let slick = ground.slick.clamp(0., 1.);
        let share =
            |on_slick: f32, in_loose: f32| 1f32.lerp(on_slick, slick) * 1f32.lerp(in_loose, deep);
        (
            share(self.slick_side, loose_side),
            share(self.slick_belt, self.loose_belt),
        )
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

impl Vehicle {
    /// Position of every runner at ground level, and whether the belt is there.
    pub fn runner_points(&self) -> impl Iterator<Item = (Vec3, bool)> + '_ {
        self.runners
            .iter()
            .map(|r| (Vec3::new(r.at.x, 0., r.at.y), r.kind == RunnerKind::Driven))
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let vehicle: Self = game_core::read_ron(path)?;
        vehicle.validate().map_err(|e| format!("{path}: {e}"))?;
        Ok(vehicle)
    }

    fn validate(&self) -> Result<(), String> {
        let within = |name: &str, value: f32, min: f32, max: f32| {
            (min..=max)
                .contains(&value)
                .then_some(())
                .ok_or(format!("{name} must be in {min}..={max}"))
        };
        within("mass", self.mass, 20., 5000.)?;
        within("air_drag", self.air_drag, 0., 20.)?;
        within("inertia", self.inertia.min_element(), 1., 50_000.)?;
        within("inertia", self.inertia.max_element(), 1., 50_000.)?;
        let center = self.center_of_mass.abs().max_element();
        within("center_of_mass", center, 0., 5.)?;
        let count = |kind| self.runners.iter().filter(|r| r.kind == kind).count();
        if self.hull.is_empty()
            || count(RunnerKind::Driven) == 0
            || count(RunnerKind::Steered) == 0
            || self.runners.len() > 16
        {
            return Err("needs a hull and 2 to 16 runners, both Steered and Driven".into());
        }
        for (size, at) in &self.hull {
            within("hull size", size.min_element(), 0.01, 10.)?;
            within("hull size", size.max_element(), 0.01, 10.)?;
            within("hull center", at.abs().max_element(), 0., 10.)?;
        }
        for r in &self.runners {
            within("runner at", r.at.abs().max_element(), 0., 10.)?;
            // A stiffer spring or damper than this would overshoot in one step.
            within("spring", r.spring, 100., self.mass * 150.)?;
            within("damping", r.damping, 0., self.mass * 6.)?;
            within("travel", r.travel, 0.05, 1.)?;
            within("sag", r.sag, 0., r.travel)?;
            within("side_grip", r.side_grip, 0., 3.)?;
            within("glide", r.glide, 0., 1.)?;
        }
        let b = &self.belt;
        for (name, value, max) in [
            ("belt top_speed", b.top_speed, 100.),
            ("belt reverse_speed", b.reverse_speed, 100.),
            ("belt force", b.force, 100_000.),
            ("belt power", b.power, 1e6),
            ("belt mass", b.mass, 1000.),
        ] {
            within(name, value, 0.1, max)?;
        }
        within("belt grip", b.grip, 0., 3.)?;
        within("belt coast", b.coast, 0., 100_000.)?;
        within("belt brake", b.brake, 0., 100_000.)?;
        within("belt spin", b.spin, 0.5, 100.)?;
        within("belt spin_share", b.spin_share, 0., 10.)?;
        within("belt spin_side", b.spin_side, 0., 1.)?;
        let c = &self.cover;
        for share in [
            c.slick_side,
            c.slick_belt,
            c.loose_side,
            c.loose_steer,
            c.loose_belt,
        ] {
            within("cover grip", share, 0., 1.)?;
        }
        within("cover lean", c.lean, 0., 0.8)?;
        within("cover carve", c.carve, 0., 5.)?;
        within("cover max_sink", c.max_sink, 0.01, MOUNT - 0.1)?;
        within("cover plane_speed", c.plane_speed, 0.1, 100.)?;
        within("cover plow", c.plow, 0., 20_000.)?;
        within("cover plow_speed", c.plow_speed, 0.5, 1000.)?;
        within("cover max_dig", c.max_dig, c.max_sink, MOUNT - 0.05)?;
        within("cover churn", c.churn, 0., 1.)?;
        within("cover dig", c.dig, 0., 1.)?;
        let help = &self.balance;
        for value in [
            help.strength,
            help.damping,
            help.limit,
            help.lean,
            help.catch,
        ] {
            within("balance", value, 0., 100_000.)?;
        }
        Ok(())
    }

    fn collider(&self) -> Collider {
        let boxes = self.hull.iter();
        Collider::compound(
            boxes
                .map(|(size, at)| {
                    (
                        *at,
                        Quat::IDENTITY,
                        Collider::cuboid(size.x, size.y, size.z),
                    )
                })
                .collect(),
        )
    }
}

impl Belt {
    /// Advance the belt over ground moving at `ground`. Returns the push on the machine in N.
    fn step(
        &self,
        speed: &mut f32,
        control: &VehicleControl,
        ground: f32,
        grip: f32,
        stiffness: f32,
        dt: f32,
    ) -> f32 {
        let throttle = if control.parked {
            0.
        } else {
            control.throttle.clamp(-1., 1.)
        };
        let top = if throttle < 0. {
            self.reverse_speed
        } else {
            self.top_speed
        };
        let along = *speed * throttle.signum();
        let governor = ((top - along) / (top * 0.1)).clamp(0., 1.);
        // A rider feels the belt break loose and eases off instead of letting it race.
        // Sliding backwards, the belt still has to turn forwards.
        let slip = along - (ground * throttle.signum()).max(0.);
        let most = self.spin + self.spin_share * ground.abs();
        let feather = ((most - slip) / (most * 0.5)).clamp(0., 1.);
        let engine = throttle * self.force.min(self.power / along.max(1.)) * governor * feather;
        // The belt holds the machine on a slope when it stands still without throttle.
        let holding = throttle == 0. && ground.abs() < 0.4;
        let resistance = if control.brake || control.parked || holding {
            self.brake
        } else {
            self.coast * (1. - 3. * throttle.abs()).max(0.)
        };
        let inertia = self.mass / dt;
        let slow = |speed: f32, by: f32| speed - speed.clamp(-by, by);
        let total = inertia + stiffness;
        let gripping = slow(
            (inertia * *speed + engine + stiffness * ground) / total,
            resistance / total,
        );
        let push = stiffness * (gripping - ground);
        if push.abs() <= grip {
            *speed = gripping;
            return push;
        }
        let push = push.clamp(-grip, grip);
        *speed = slow(*speed + (engine - push) / inertia, resistance / inertia);
        push
    }
}

fn notice_moves(mut vehicles: Query<(&Transform, &mut VehicleState)>) {
    for (pose, mut state) in &mut vehicles {
        if state.shown.is_some_and(|shown| shown != *pose) {
            state.moved = Some(*pose);
        }
    }
}

fn apply_moves(mut vehicles: Query<(&mut Transform, &mut VehicleState)>) {
    for (mut pose, mut state) in &mut vehicles {
        if let Some(moved) = state.moved.take() {
            *pose = moved;
        }
    }
}

fn remember_shown(mut vehicles: Query<(&Transform, &mut VehicleState)>) {
    for (pose, mut state) in &mut vehicles {
        state.shown = Some(*pose);
    }
}

fn attach(mut commands: Commands, new: Query<(Entity, &Vehicle), Without<RigidBody>>) {
    for (entity, vehicle) in &new {
        commands.entity(entity).insert((
            RigidBody::Kinematic,
            vehicle.collider(),
            CollisionLayers::new(Layer::Vehicle, [Layer::World, Layer::Prop, Layer::Vehicle]),
            Friction::new(0.15),
            Restitution::new(0.05),
            Mass(vehicle.mass),
            CenterOfMass(vehicle.center_of_mass),
            AngularInertia::new(vehicle.inertia),
            (NoAutoMass, NoAutoCenterOfMass, NoAutoAngularInertia),
            AngularDamping(0.4),
            SleepingDisabled,
        ));
    }
}

fn solids() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([Layer::World, Layer::Prop])
}

type Body<'a> = (
    Entity,
    &'a RigidBody,
    &'a Transform,
    &'a VehicleControl,
    &'a mut VehicleState,
    Has<ExternalMotion>,
);

/// Simulate driven machines, follow external ones and let parked ones stand still, even
/// where no terrain is loaded.
fn choose_body(
    mut commands: Commands,
    time: Res<Time>,
    spatial: SpatialQuery,
    mut vehicles: Query<Body, With<Vehicle>>,
) {
    for (entity, body, pose, control, mut state, external) in &mut vehicles {
        let lost = || {
            let above = pose.translation + Vec3::Y * 2.;
            spatial
                .cast_ray(above, Dir3::NEG_Y, 60., true, &solids())
                .is_none()
        };
        let wanted = if external {
            RigidBody::Kinematic
        } else if control.parked && (state.rest >= SETTLE || lost()) {
            RigidBody::Static
        } else {
            RigidBody::Dynamic
        };
        state.rest = if control.parked && !external && state.speed.abs() < 0.15 {
            state.rest + time.delta_secs()
        } else {
            0.
        };
        if *body == wanted {
            continue;
        }
        let mut entity = commands.entity(entity);
        // A machine changes hands or starts at rest.
        entity.insert((wanted, LinearVelocity::ZERO, AngularVelocity::ZERO));
        if wanted == RigidBody::Dynamic {
            entity.insert(TransformInterpolation);
        } else {
            entity.remove_with_requires::<TransformInterpolation>();
            (state.speed, state.belt_speed, state.contacts) = (0., 0., 0);
            state.runners.clear();
            state.pressed.clear();
        }
        (state.knock, state.velocity) = (0., None);
        if wanted == RigidBody::Static {
            // The rider has had time to tramp down the snow around the track.
            state.trench = 0.;
        }
    }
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

fn drive(
    time: Res<Time>,
    spatial: SpatialQuery,
    cover: Option<Res<GroundCover>>,
    mut vehicles: Query<(
        Forces,
        &RigidBody,
        &Vehicle,
        &VehicleControl,
        &mut VehicleState,
    )>,
) {
    let dt = time.delta_secs();
    if dt <= 0. {
        return;
    }
    let filter = solids();
    for (mut body, kind, vehicle, control, mut state) in &mut vehicles {
        if *kind != RigidBody::Dynamic {
            continue;
        }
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
        let stiffness = if belt_load > 0. {
            vehicle.mass * 0.4 / dt
        } else {
            0.
        };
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
        push = (push - state.stretch * vehicle.mass * 60.).clamp(-most, most);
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
            let enough = 0.9 * vehicle.mass / touching.len() as f32 * across.abs() / dt;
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
        // The rider holds the machine level until it has tipped too far to save.
        if !control.parked && up.dot(level) > 0.4 {
            let help = &vehicle.balance;
            let spin = body.angular_velocity();
            let torque = if touching.is_empty() {
                // In the air the body can only nudge the machine, in roll and pitch.
                (up.cross(level) * help.strength - spin.reject_from(up) * help.damping) * 0.2
            } else {
                let wanted = Quat::from_axis_angle(forward, lean * soft) * level;
                let roll = up.cross(wanted).dot(forward) * help.strength
                    - spin.dot(forward) * help.damping;
                // Counter-steer once the tail has slid out further than in a clean turn.
                let level_speed = velocity.reject_from(up);
                let yaw = if velocity.dot(forward) > 3. {
                    let skid = forward
                        .cross(level_speed)
                        .dot(up)
                        .atan2(level_speed.dot(forward));
                    // A tilted machine carves on its edge, and deep snow resists any other turn.
                    let tilted = -(rotation * Vec3::X).dot(level).clamp(-0.5, 0.5);
                    let carved =
                        -tilted * 9.81 * vehicle.cover.carve / level_speed.length().max(5.);
                    let hold = (carved - spin.dot(up)) * vehicle.inertia.y * 4. * soft;
                    (skid - skid.clamp(-0.15, 0.15)) * help.catch - spin.dot(up) * 0.1 * help.catch
                        + hold
                } else {
                    0.
                };
                forward * (roll + control.lean.clamp(-1., 1.) * help.lean) + up * yaw
            };
            body.apply_torque(torque.clamp_length_max(help.limit));
        }
        state.contacts = touching.len();
        state.speed = velocity.dot(forward);
    }
}

#[cfg(test)]
mod tests;
