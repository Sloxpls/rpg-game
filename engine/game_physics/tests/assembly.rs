//! A second machine from the same parts: four wheels, other dimensions and tuning. Its forces are
//! compared with values worked out by hand, and a payload has to change them as it should.
use avian3d::prelude::*;
use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{BodyKind, BoxSize};
use game_physics::{
    Ground, GroundCover, Payload, SimulationPlugin, Vehicle, VehicleControl, VehiclePlugin,
    VehicleState,
};
use std::time::Duration;

const G: f32 = 9.81;
// The values of fixtures/quad.ron that the calculations need.
const MASS: f32 = 420.;
const SPRINGS: [f32; 4] = [9510., 9510., 11090., 11090.];
const SAG: f32 = 0.10;
/// From the middle to either axle, the center of mass behind the middle, and its height.
const AXLE: f32 = 0.65;
const BACK: f32 = 0.05;
const HIGH: f32 = 0.50;
const GRIP: f32 = 0.80;
/// Rolling resistance as a share of the weight.
const GLIDE: f32 = 0.015;

const COAST: VehicleControl = VehicleControl {
    throttle: 0.,
    brake: false,
    steer: 0.,
    lean: 0.,
    parked: false,
};
const THROTTLE: VehicleControl = VehicleControl {
    throttle: 1.,
    ..COAST
};

struct Rig {
    app: App,
    id: Entity,
}

impl Rig {
    fn new(file: &str, slick: f32) -> Self {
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
        .insert_resource(GroundCover::new(move |_| Ground { slick, ..default() }));
        app.finish();
        app.cleanup();
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(2000., 2., 2000.)),
            Transform::from_xyz(0., -1., 0.),
        ));
        let vehicle = Vehicle::load(&format!("fixtures/{file}.ron")).unwrap();
        let id = app.world_mut().spawn((vehicle, Transform::default())).id();
        let mut rig = Self { app, id };
        rig.run(2., COAST);
        rig
    }

    fn step(&mut self) {
        self.app.update();
    }

    fn run(&mut self, seconds: f32, control: VehicleControl) {
        *self.app.world_mut().get_mut(self.id).unwrap() = control;
        for _ in 0..(seconds * 60.).round() as usize {
            self.step();
        }
    }

    fn get<T: Component + Clone>(&self) -> T {
        self.app.world().get::<T>(self.id).unwrap().clone()
    }

    fn speed(&self) -> f32 {
        self.get::<VehicleState>().speed
    }

    /// Force of each spring at rest, in newtons.
    fn loads(&self) -> [f32; 4] {
        let pressed = self.get::<VehicleState>().runners;
        std::array::from_fn(|i| SPRINGS[i] * (pressed[i] + SAG))
    }

    fn load(&mut self, payload: Option<Payload>) {
        let mut machine = self.app.world_mut().entity_mut(self.id);
        match payload {
            Some(payload) => machine.insert(payload),
            None => machine.remove::<Payload>(),
        };
        self.run(2., COAST);
    }
}

fn near(name: &str, value: f32, expected: f32, share: f32) {
    println!("{name}: {value:.2}, expected {expected:.2}");
    assert!(
        (value / expected - 1.).abs() < share,
        "{name}: {value} instead of {expected}"
    );
}

/// Share of the weight on the rear axle with the weight `behind` the middle.
fn rear_share(behind: f32) -> f32 {
    (AXLE + behind) / (2. * AXLE)
}

#[test]
fn the_springs_carry_the_weight_where_it_is() {
    let [a, b, c, d] = Rig::new("quad", 0.).loads();
    near("all springs", a + b + c + d, MASS * G, 0.01);
    near("rear axle", c + d, MASS * G * rear_share(BACK), 0.01);
    near("left and right", a + c, b + d, 0.01);
}

#[test]
fn the_push_ends_where_the_grip_ends() {
    for (slick, share) in [(0., 1.), (1., 0.25)] {
        let mut rig = Rig::new("quad", slick);
        rig.run(0.5, THROTTLE);
        let before = rig.speed();
        rig.run(0.5, THROTTLE);
        // Pulling away moves weight to the driven axle, which then grips better.
        let grip = GRIP * share;
        let limit = grip * G * rear_share(BACK) / (1. - grip * HIGH / (2. * AXLE)) - GLIDE * G;
        let pull = (rig.speed() - before) / 0.5;
        near(&format!("pull at grip {grip}"), pull, limit, 0.08);
    }
}

#[test]
fn a_corner_is_no_tighter_than_the_tyres_hold() {
    let sideways = |slick: f32| {
        let mut rig = Rig::new("quad", slick);
        while rig.speed() < 9. {
            rig.run(0.1, THROTTLE);
        }
        let turn = VehicleControl {
            steer: 0.3,
            ..COAST
        };
        let (mut most, mut upright) = (0_f32, 1_f32);
        rig.run(0.5, turn);
        for _ in 0..6 {
            // The mean of half a second, so that a bounce on the springs does not count.
            let mut pull = 0.;
            for _ in 0..30 {
                let before = rig.get::<LinearVelocity>().0;
                rig.step();
                let after = rig.get::<LinearVelocity>().0;
                let angle = before.angle_between(after);
                pull += after.length() * angle * 60. / 30.;
                upright = upright.min((rig.get::<Rotation>().0 * Vec3::Y).y);
            }
            most = most.max(pull);
        }
        assert!(upright > 0.95, "the machine tipped: {upright}");
        most / G
    };
    let (firm, ice) = (sideways(0.), sideways(1.));
    println!("most sideways: {firm:.2} g on firm ground, {ice:.2} g on ice");
    assert!((0.5..0.82).contains(&firm));
    assert!((0.1..0.25).contains(&ice));
}

#[test]
fn a_payload_changes_the_machine_until_it_is_removed() {
    let mut rig = Rig::new("quad", 0.);
    let parts = |rig: &Rig| {
        let inertia = rig.get::<AngularInertia>();
        (rig.get::<Mass>(), rig.get::<CenterOfMass>(), inertia)
    };
    let empty = (rig.loads(), parts(&rig));
    let time_to = |rig: &mut Rig, speed: f32| {
        let mut steps = 0_u32;
        rig.run(0., THROTTLE);
        while rig.speed() < speed {
            rig.step();
            steps += 1;
            assert!(steps < 3000);
        }
        let brake = VehicleControl {
            brake: true,
            ..COAST
        };
        rig.run(6., brake);
        steps
    };
    let quick = time_to(&mut rig, 18.);

    let (mass, behind) = (120., 0.60);
    let payload = Payload::new(mass, Vec3::new(0., 0.9, behind)).unwrap();
    rig.load(Some(payload));
    let [a, b, c, d] = rig.loads();
    near("loaded", a + b + c + d, (MASS + mass) * G, 0.01);
    // The lower back end moves both weights a little further back.
    let tilt = (rig.get::<Rotation>().0 * Vec3::NEG_Z).y;
    let rear = MASS * rear_share(BACK + HIGH * tilt) + mass * rear_share(behind + 0.9 * tilt);
    near("loaded rear axle", c + d, rear * G, 0.01);
    let (total, _, inertia) = parts(&rig);
    assert_eq!(total.0, MASS + mass);
    // By hand: both masses around their common center, for turning left and right.
    let apart = MASS * mass / (MASS + mass) * (behind - BACK).powi(2);
    near(
        "turning",
        inertia.tensor().to_mat3().y_axis.y,
        190. + apart,
        0.01,
    );
    let slow = time_to(&mut rig, 18.);
    println!("18 m/s after {quick} steps empty and {slow} loaded");
    assert!(slow as f32 > quick as f32 * 1.1);

    rig.load(None);
    let (loads, after) = (rig.loads(), parts(&rig));
    assert_eq!(after, empty.1);
    for (now, before) in loads.into_iter().zip(empty.0) {
        near("spring after unloading", now, before, 0.01);
    }
    let again = time_to(&mut rig, 18.);
    assert!(quick.abs_diff(again) <= 2, "{quick} and {again} steps");
    for (mass, at) in [
        (-1., Vec3::ZERO),
        (f32::NAN, Vec3::ZERO),
        (5., Vec3::X * 20.),
    ] {
        assert!(Payload::new(mass, at).is_err());
    }
}

#[test]
fn both_assemblies_drive_in_one_world() {
    let mut rig = Rig::new("quad", 0.);
    let tracked = Vehicle::load("fixtures/tracked.ron").unwrap();
    let pose = Transform::from_xyz(6., 0., 0.);
    let other = rig.app.world_mut().spawn((tracked, pose)).id();
    rig.run(1., COAST);
    *rig.app.world_mut().get_mut(other).unwrap() = THROTTLE;
    rig.run(4., THROTTLE);
    let state = rig.app.world().get::<VehicleState>(other).unwrap();
    println!(
        "wheels {:.1} m/s, track {:.1} m/s",
        rig.speed(),
        state.speed
    );
    assert_eq!((rig.get::<VehicleState>().contacts, state.contacts), (4, 6));
    assert!(rig.speed() > 12. && state.speed > 12.);
}
