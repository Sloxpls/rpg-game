//! Forces, joints and springs against their formulas. Where the solver has a limit, the test
//! measures it. See docs/PHYSICS_BASELINE.md.
use avian3d::prelude::*;
use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{BodyKind, BoxSize};
use game_physics::{SimulationPlugin, Vehicle, VehiclePlugin};
use std::time::Duration;

const HZ: f64 = 60.;

fn simulation(gravity: f32) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimulationPlugin,
        VehiclePlugin,
    ))
    .insert_resource(Time::<Fixed>::from_hz(HZ))
    .insert_resource(Gravity(Vec3::NEG_Y * gravity))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / HZ,
    )));
    app.finish();
    app.cleanup();
    // The first frame has no time to simulate.
    app.update();
    app
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * HZ as f32).round() as usize {
        app.update();
    }
}

fn cube(mass: f32, at: Vec3) -> impl Bundle {
    (
        BodyKind::Dynamic,
        BoxSize(Vec3::ONE),
        Mass(mass),
        AngularInertia::new(Vec3::splat(mass / 6.)),
        (NoAutoMass, NoAutoAngularInertia),
        SleepingDisabled,
        Transform::from_translation(at),
    )
}

fn near(name: &str, value: f32, expected: f32, share: f32) {
    println!("{name}: {value:.4}, formula {expected:.4}");
    assert!(
        (value - expected).abs() <= expected.abs() * share,
        "{name}: {value}, expected {expected}"
    );
}

#[test]
fn mass_changes_the_push_of_a_force_but_not_the_fall() {
    let mut app = simulation(9.81);
    let ids = [1., 1000.].map(|mass| {
        let at = Vec3::X * mass;
        app.world_mut().spawn(cube(mass, at)).id()
    });
    run(&mut app, 2.);
    for id in ids {
        let fallen = -app.world().get::<Position>(id).unwrap().y;
        near("fall in 2 s", fallen, 0.5 * 9.81 * 4., 0.01);
    }
    let mut app = simulation(0.);
    for (i, mass) in [1., 10., 1000.].into_iter().enumerate() {
        let force = ConstantForce::new(50., 0., 0.);
        let id = app
            .world_mut()
            .spawn((cube(mass, Vec3::Z * 10. * i as f32), force))
            .id();
        run(&mut app, 2.);
        let speed = app.world().get::<LinearVelocity>(id).unwrap().x;
        near(
            &format!("50 N on {mass} kg for 2 s"),
            speed,
            100. / mass,
            0.01,
        );
    }
}

#[test]
fn torque_turns_by_the_inertia() {
    let mut app = simulation(0.);
    for (i, mass) in [6., 600.].into_iter().enumerate() {
        let id = app
            .world_mut()
            .spawn((
                cube(mass, Vec3::Z * 10. * i as f32),
                ConstantTorque::new(0., 3., 0.),
            ))
            .id();
        run(&mut app, 2.);
        let spin = app.world().get::<AngularVelocity>(id).unwrap().y;
        let inertia = mass / 6.;
        near(
            &format!("3 N·m on {inertia} kg·m²"),
            spin,
            6. / inertia,
            0.01,
        );
    }
}

#[test]
fn damping_fades_speed_and_spin_exponentially() {
    let mut app = simulation(0.);
    for (i, damping) in [0.1, 0.4, 2.].into_iter().enumerate() {
        let id = app
            .world_mut()
            .spawn((
                cube(5., Vec3::Z * 50. * i as f32),
                LinearDamping(damping),
                AngularDamping(damping),
                LinearVelocity(Vec3::X * 10.),
                AngularVelocity(Vec3::Y * 10.),
            ))
            .id();
        run(&mut app, 2.);
        let expected = 10. * (-damping * 2.).exp();
        let speed = app.world().get::<LinearVelocity>(id).unwrap().x;
        let spin = app.world().get::<AngularVelocity>(id).unwrap().y;
        near(&format!("speed, damping {damping}"), speed, expected, 0.02);
        near(&format!("spin, damping {damping}"), spin, expected, 0.02);
    }
}

/// Largest gap in a chain of ten links that swings from one side with a weight at its end.
fn chain_drift(load: f32, substeps: u32) -> f32 {
    let mut app = simulation(9.81);
    app.insert_resource(SubstepCount(substeps));
    let world = app.world_mut();
    let mut before = world
        .spawn((RigidBody::Static, Transform::from_xyz(0., 20., 0.)))
        .id();
    let mut links = Vec::new();
    for i in 0..10 {
        let mass = if i == 9 { load } else { 1. };
        let link = world
            .spawn((
                RigidBody::Dynamic,
                Mass(mass),
                AngularInertia::new(Vec3::splat(mass * 0.05)),
                (NoAutoMass, NoAutoAngularInertia),
                SleepingDisabled,
                Transform::from_xyz(0.5 + i as f32, 20., 0.),
            ))
            .id();
        let (from, to) = (Vec3::X * if i == 0 { 0. } else { 0.5 }, Vec3::NEG_X * 0.5);
        world.spawn(
            SphericalJoint::new(before, link)
                .with_local_anchor1(from)
                .with_local_anchor2(to),
        );
        links.push((before, from, link, to));
        before = link;
    }
    let mut worst = 0_f32;
    for _ in 0..600 {
        app.update();
        let end = |id: Entity, local: Vec3| {
            let body = app.world().entity(id);
            body.get::<Position>().unwrap().0 + body.get::<Rotation>().unwrap().0 * local
        };
        for &(a, from, b, to) in &links {
            worst = worst.max(end(a, from).distance(end(b, to)));
        }
    }
    println!(
        "load {load}, {substeps} substeps: joints open {:.1} mm",
        worst * 1000.
    );
    worst
}

#[test]
fn joints_hold_a_light_chain_and_a_heavy_load_needs_more_substeps() {
    // Six substeps are the default of Avian and of every game here.
    let [light, heavy, fine] = [(1., 6), (100., 6), (100., 24)].map(|(l, s)| chain_drift(l, s));
    assert!(light < 0.12, "{light}");
    assert!(fine < 0.1 && fine < heavy / 4., "{fine} {heavy}");
}

#[test]
fn springs_sag_by_the_weight_on_them() {
    let text = std::fs::read_to_string("fixtures/tracked.ron").unwrap();
    let mut heights = Vec::new();
    for mass in [355., 455., 555.] {
        let path = std::env::temp_dir().join(format!("sag-{}-{mass}.ron", std::process::id()));
        let heavier = text.replace("mass: 355.", &format!("mass: {mass:?}"));
        assert!(mass == 355. || heavier != text);
        std::fs::write(&path, heavier).unwrap();
        let mut app = simulation(9.81);
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(50., 2., 50.)),
            Transform::from_xyz(0., -1., 0.),
        ));
        let id = app
            .world_mut()
            .spawn((
                Vehicle::load(path.to_str().unwrap()).unwrap(),
                Transform::from_xyz(0., 0.05, 0.),
            ))
            .id();
        std::fs::remove_file(path).unwrap();
        run(&mut app, 4.);
        heights.push(app.world().get::<Position>(id).unwrap().y);
    }
    // Six springs of 7200 N/m.
    let expected = 100. * 9.81 / (6. * 7200.);
    near("100 kg more", heights[0] - heights[1], expected, 0.05);
    near("200 kg more", heights[0] - heights[2], expected * 2., 0.05);
}
