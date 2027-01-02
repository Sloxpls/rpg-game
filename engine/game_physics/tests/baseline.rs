//! The fixed scene behind docs/PHYSICS_BASELINE.md: 100 falling boxes and one driven machine.
use avian3d::prelude::{LinearVelocity, Position};
use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{BodyKind, BoxSize};
use game_physics::*;
use std::time::{Duration, Instant};

const TICKS: u32 = 600;

#[derive(Resource, Default)]
struct Tick(u32);

/// Throttle, a turn, then the brake, counted in physics steps so no display rate matters.
fn steer(mut tick: ResMut<Tick>, mut machines: Query<&mut VehicleControl>) {
    let now = tick.0;
    tick.0 += 1;
    for mut control in &mut machines {
        *control = VehicleControl {
            throttle: if (60..420).contains(&now) { 0.6 } else { 0. },
            steer: if (240..360).contains(&now) { 0.12 } else { 0. },
            brake: now >= 420,
            ..default()
        };
    }
}

fn scene() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        PhysicsSettings::load("fixtures/physics.ron").unwrap(),
        SimulationPlugin,
        VehiclePlugin,
    ))
    .init_resource::<Tick>()
    .add_systems(FixedUpdate, steer.before(DriveVehicles));
    app.finish();
    app.cleanup();
    let world = app.world_mut();
    world.spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(600., 2., 600.)),
        Transform::from_xyz(0., -1., 0.),
    ));
    for index in 0..100 {
        let (x, y, z) = (index % 5, index / 25, index / 5 % 5);
        // Every layer is shifted, so the boxes land on each other's edges.
        let shift = y as f32 * 0.2;
        world.spawn((
            BodyKind::Dynamic,
            BoxSize(Vec3::ONE),
            Transform::from_xyz(
                20. + x as f32 * 1.1 + shift,
                1. + y as f32 * 1.5,
                z as f32 * 1.1 + shift,
            ),
        ));
    }
    world.spawn((
        Vehicle::load("fixtures/tracked.ron").unwrap(),
        Transform::from_xyz(0., 0.1, 0.),
    ));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.update();
    app
}

#[derive(Debug)]
struct Outcome {
    machine: Vec3,
    fastest: f32,
    /// Mean position of the boxes, and the highest and lowest center.
    boxes: Vec3,
    top: f32,
    bottom: f32,
    /// Fastest box at the end.
    unrest: f32,
}

fn run(fps: u32) -> Outcome {
    let mut app = scene();
    let step = app.world().resource::<Time<Fixed>>().timestep();
    let frames = TICKS * fps / 60;
    let (mut previous, mut fastest) = (Duration::ZERO, 0_f32);
    for frame in 1..=frames {
        let elapsed = step * TICKS * frame / frames;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(elapsed - previous));
        app.update();
        previous = elapsed;
        let world = app.world_mut();
        let state = world.query::<&VehicleState>().single(world).unwrap();
        fastest = fastest.max(state.speed);
    }
    assert_eq!(app.world().resource::<Tick>().0, TICKS, "{fps} FPS");
    let world = app.world_mut();
    let machine = world
        .query_filtered::<&Position, With<Vehicle>>()
        .single(world)
        .unwrap()
        .0;
    let boxes: Vec<(Vec3, f32)> = world
        .query::<(&Position, &LinearVelocity, &BodyKind)>()
        .iter(world)
        .filter(|(_, _, kind)| **kind == BodyKind::Dynamic)
        .map(|(at, velocity, _)| (at.0, velocity.length()))
        .collect();
    assert_eq!(boxes.len(), 100);
    Outcome {
        machine,
        fastest,
        boxes: boxes.iter().map(|b| b.0).sum::<Vec3>() / 100.,
        top: boxes.iter().map(|b| b.0.y).fold(f32::MIN, f32::max),
        bottom: boxes.iter().map(|b| b.0.y).fold(f32::MAX, f32::min),
        unrest: boxes.iter().map(|b| b.1).fold(0., f32::max),
    }
}

#[test]
fn the_same_inputs_give_the_same_result_at_every_display_rate() {
    let reference = run(60);
    println!("60 FPS: {reference:?}");
    assert!(reference.bottom > 0.45 && reference.top < 4.6);
    assert!(reference.unrest < 0.1, "{}", reference.unrest);
    assert!(reference.fastest > 12. && reference.machine.y.abs() < 0.05);
    for fps in [60, 30, 144] {
        let other = run(fps);
        println!("{fps} FPS: {other:?}");
        assert!(reference.machine.distance(other.machine) < 0.01, "{fps}");
        assert!(reference.boxes.distance(other.boxes) < 0.01, "{fps}");
        assert!((reference.top - other.top).abs() < 0.01, "{fps}");
    }
}

/// Run alone in a release build and compare with docs/PHYSICS_BASELINE.md.
#[test]
#[ignore = "measures time"]
fn tick_cost() {
    let mut passes: Vec<[f32; 3]> = (0..5)
        .map(|_| {
            let mut app = scene();
            let step = app.world().resource::<Time<Fixed>>().timestep();
            app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
            let mut times: Vec<f32> = (0..TICKS)
                .map(|_| {
                    let start = Instant::now();
                    app.update();
                    start.elapsed().as_secs_f32() * 1000.
                })
                .collect();
            times.sort_by(f32::total_cmp);
            [0.5, 0.95, 0.99].map(|share| times[(TICKS as f32 * share) as usize])
        })
        .collect();
    for [median, p95, p99] in &passes {
        println!("median {median:.3} ms, 95 % {p95:.3} ms, 99 % {p99:.3} ms");
    }
    passes.sort_by(|a, b| a[0].total_cmp(&b[0]));
    println!("middle pass: {:?}", passes[2]);
}
