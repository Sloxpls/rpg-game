//! Compares two ways to carry a machine: the engine's `Vehicle` on springs that feel the ground
//! with rays, and a rigid body that slides on its own colliders. Both get the same mass, engine
//! and brake. Results and the choice are in docs/decisions/031-sprung-or-sliding-chassis.md.
use avian3d::prelude::*;
use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{BodyKind, BoxSize};
use game_physics::{DriveVehicles, SimulationPlugin, Vehicle, VehicleControl, VehiclePlugin};
use std::time::Duration;

const MASS: f32 = 355.;
/// Where the runners of the engine's tracked fixture touch the ground.
const RUNNERS: [Vec2; 6] = [
    Vec2::new(-0.51, -0.9),
    Vec2::new(0.51, -0.9),
    Vec2::new(-0.22, -0.15),
    Vec2::new(0.22, -0.15),
    Vec2::new(-0.22, 0.98),
    Vec2::new(0.22, 0.98),
];
const RADIUS: f32 = 0.12;
/// The belt of the fixture holds 0.95 of the weight on four of six runners.
const GRIP: f32 = 0.95 * MASS * 9.81 * 4. / 6.;

/// The sliding chassis. Its colliders carry it, and one force at ground level drives it.
#[derive(Component)]
struct Slider;

fn slide(
    spatial: SpatialQuery,
    mut machines: Query<(Entity, Forces, &VehicleControl), With<Slider>>,
) {
    for (id, mut body, control) in &mut machines {
        let (at, rotation) = (body.position(), body.rotation());
        let (up, forward) = (rotation * Vec3::Y, rotation * Vec3::NEG_Z);
        let filter = SpatialQueryFilter::default().with_excluded_entities([id]);
        let near = spatial.cast_ray(at + up * 0.5, Dir3::new(-up).unwrap(), 0.6, true, &filter);
        let velocity = body.linear_velocity();
        body.apply_force(-velocity * velocity.length() * 0.6);
        if near.is_none() {
            continue;
        }
        let speed = velocity.dot(forward);
        let governor = ((25. - speed) / 2.5).clamp(0., 1.);
        let mut push = control.throttle * 2600_f32.min(42000. / speed.max(1.)) * governor;
        if control.brake {
            push -= speed.clamp(-1., 1.) * 3200.;
        }
        body.apply_force_at_point(forward * push.clamp(-GRIP, GRIP), at);
    }
}

struct Rig {
    app: App,
    id: Entity,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Sprung,
    Sliding,
}

const THROTTLE: VehicleControl = VehicleControl {
    throttle: 1.,
    brake: false,
    steer: 0.,
    lean: 0.,
    parked: false,
};
const BRAKE: VehicleControl = VehicleControl {
    throttle: 0.,
    brake: true,
    ..THROTTLE
};
const COAST: VehicleControl = VehicleControl {
    throttle: 0.,
    ..THROTTLE
};

impl Rig {
    /// A machine at rest on ground that rises `slope` degrees ahead. `load` moves the center of
    /// mass sideways. Extra boxes are given as center and size.
    fn new(kind: Kind, slope: f32, load: f32, boxes: &[(Transform, Vec3)]) -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            SimulationPlugin,
            VehiclePlugin,
        ))
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )))
        .add_systems(FixedUpdate, slide.in_set(DriveVehicles));
        app.finish();
        app.cleanup();
        let tilt = Quat::from_rotation_x(slope.to_radians());
        let world = app.world_mut();
        let surface = game_physics::ContactSurface::new(0.05, 0.).unwrap();
        world.spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(40., 2., 1000.)),
            surface,
            Transform::from_translation(tilt * Vec3::NEG_Y).with_rotation(tilt),
        ));
        for (pose, size) in boxes {
            world.spawn((BodyKind::Static, BoxSize(*size), surface, *pose));
        }
        app.update();
        let center = Vec3::new(load, 0.42, 0.03);
        let pose = Transform::from_translation(tilt * Vec3::Y * 0.05).with_rotation(tilt);
        let id = app.world_mut().spawn(pose).id();
        match kind {
            Kind::Sprung => {
                let vehicle = Vehicle::load("fixtures/tracked.ron").unwrap();
                app.world_mut().entity_mut(id).insert(vehicle);
                app.update();
                app.world_mut().entity_mut(id).insert(CenterOfMass(center));
            }
            Kind::Sliding => {
                let feet = RUNNERS.map(|at| {
                    let at = Vec3::new(at.x, RADIUS, at.y);
                    (at, Quat::IDENTITY, Collider::sphere(RADIUS))
                });
                app.world_mut().entity_mut(id).insert((
                    Slider,
                    VehicleControl::default(),
                    RigidBody::Dynamic,
                    Collider::compound(feet.into()),
                    // The layer of dynamic boxes, which collides with everything solid.
                    CollisionLayers::from_bits(1 << 1, u32::MAX),
                    Friction::new(0.05),
                    Restitution::new(0.05),
                    Mass(MASS),
                    CenterOfMass(center),
                    AngularInertia::new(Vec3::new(190., 210., 65.)),
                    (NoAutoMass, NoAutoCenterOfMass, NoAutoAngularInertia),
                    AngularDamping(0.4),
                    SleepingDisabled,
                ));
            }
        }
        let mut rig = Self { app, id };
        let hold = if slope == 0. { COAST } else { BRAKE };
        rig.run(1.5, hold, |_| ());
        rig
    }

    fn run(&mut self, seconds: f32, control: VehicleControl, mut each: impl FnMut(&Self)) {
        *self.app.world_mut().get_mut(self.id).unwrap() = control;
        for _ in 0..(seconds * 60.).round() as usize {
            self.app.update();
            each(self);
        }
    }
    fn at(&self) -> Vec3 {
        self.app.world().get::<Position>(self.id).unwrap().0
    }
    fn rotation(&self) -> Quat {
        self.app.world().get::<Rotation>(self.id).unwrap().0
    }
    fn velocity(&self) -> Vec3 {
        self.app.world().get::<LinearVelocity>(self.id).unwrap().0
    }
}

#[derive(Debug)]
struct Result {
    /// Speed after two and eight seconds.
    pulls: [f32; 2],
    stops_in: f32,
    climbs_at: f32,
    /// Strongest jolt, as a change of vertical speed in one step, over 6 cm ridges.
    jolt: f32,
    air_time: f32,
    landing_jolt: f32,
    /// Lowest upward direction from takeoff until two seconds after landing.
    upright: f32,
    /// Degrees of roll at rest with the load 15 cm to the right.
    roll: f32,
}

fn measure(kind: Kind) -> Result {
    let mut flat = Rig::new(kind, 0., 0., &[]);
    flat.run(2., THROTTLE, |_| ());
    let two = flat.velocity().length();
    flat.run(6., THROTTLE, |_| ());
    let eight = flat.velocity().length();
    let from = flat.at();
    flat.run(6., BRAKE, |_| ());
    let stops_in = flat.at().distance(from);

    let mut hill = Rig::new(kind, 20., 0., &[]);
    hill.run(4., THROTTLE, |_| ());
    let climbs_at = hill.velocity().dot(hill.rotation() * Vec3::NEG_Z);

    let jolts = |rig: &mut Rig, seconds: f32, control| {
        let (mut last, mut worst) = (rig.velocity().y, 0_f32);
        rig.run(seconds, control, |rig| {
            let now = rig.velocity().y;
            worst = worst.max((now - last).abs());
            last = now;
        });
        worst
    };
    let ridges: Vec<_> = (0..12)
        .map(|i| {
            let pose = Transform::from_xyz(0., 0., -20. - 4. * i as f32)
                .with_rotation(Quat::from_rotation_x(45_f32.to_radians()));
            (pose, Vec3::new(20., 0.085, 0.085))
        })
        .collect();
    let mut rough = Rig::new(kind, 0., 0., &ridges);
    let jolt = jolts(&mut rough, 7., THROTTLE);

    // A ramp that rises 2 m over 10 m and ends in the air.
    let angle = 0.2_f32.atan();
    let tilt = Quat::from_rotation_x(angle);
    let length = 5. / angle.cos();
    let ramp = Transform::from_translation(Vec3::new(0., 1., -45.) + tilt * Vec3::NEG_Y * 0.5)
        .with_rotation(tilt);
    let mut jump = Rig::new(kind, 0., 0., &[(ramp, Vec3::new(20., 1., length * 2.))]);
    let (mut flying, mut upright, mut landing, mut last) = (0, 1_f32, 0_f32, 0.);
    jump.run(8., THROTTLE, |rig| {
        let (at, speed) = (rig.at(), rig.velocity().y);
        if at.z < -50.5 {
            let change = speed - last;
            // Nothing but gravity acts in the air.
            flying += usize::from((change + 9.81 / 60.).abs() < 0.02);
            landing = landing.max(change);
            upright = upright.min((rig.rotation() * Vec3::Y).y);
        }
        last = speed;
    });
    let mut loaded = Rig::new(kind, 0., 0.15, &[]);
    loaded.run(2., COAST, |_| ());
    let right = loaded.rotation() * Vec3::X;
    Result {
        pulls: [two, eight],
        stops_in,
        climbs_at,
        jolt,
        air_time: flying as f32 / 60.,
        landing_jolt: landing,
        upright,
        roll: -right.y.asin().to_degrees(),
    }
}

#[test]
fn springs_ride_softer_than_sliding_colliders_with_the_same_engine() {
    let [sprung, sliding] = [Kind::Sprung, Kind::Sliding].map(measure);
    println!("sprung  {sprung:.2?}\nsliding {sliding:.2?}");
    // The same engine, brake and grip give similar driving on smooth ground.
    for i in 0..2 {
        assert!((sprung.pulls[i] / sliding.pulls[i] - 1.).abs() < 0.15);
    }
    // Uphill the weight moves back to the belt. Only the springs turn that into more grip.
    assert!(sprung.climbs_at > sliding.climbs_at && sprung.climbs_at < sliding.climbs_at * 1.5);
    assert!((sprung.stops_in / sliding.stops_in - 1.).abs() < 0.35);
    // Springs take the ridges and the landing, and show a shifted load.
    assert!(sprung.jolt < 0.3 && sliding.jolt > sprung.jolt * 5.);
    assert!(sprung.landing_jolt < sliding.landing_jolt * 0.7);
    assert!(sprung.air_time > 0.5 && sprung.upright > 0.95);
    assert!((1. ..6.).contains(&sprung.roll) && sliding.roll.abs() < 0.5);
}
