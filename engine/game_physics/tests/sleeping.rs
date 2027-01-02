//! Boxes at rest stop costing time, and wake up when something happens to them.
use avian3d::prelude::{LinearVelocity, Sleeping};
use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{BodyKind, BoxSize};
use game_physics::*;
use std::time::{Duration, Instant};

/// Two boxes high, and far enough apart that no stack touches another.
const STACKS: usize = 50;

fn app(stacks: usize) -> (App, Vec<Entity>, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        PhysicsSettings::load("fixtures/physics.ron").unwrap(),
        SimulationPlugin,
        VehiclePlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 60.,
    )));
    app.finish();
    app.cleanup();
    let world = app.world_mut();
    let floor = world
        .spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(400., 2., 400.)),
            Transform::from_xyz(0., -1., 0.),
        ))
        .id();
    let boxes = (0..stacks * 2)
        .map(|index| {
            let (x, z) = (index / 2 % 10, index / 20);
            let y = 0.5 + 1.02 * (index % 2) as f32;
            world
                .spawn((
                    BodyKind::Dynamic,
                    BoxSize(Vec3::ONE),
                    Transform::from_xyz(x as f32 * 4., y, z as f32 * 4.),
                ))
                .id()
        })
        .collect();
    (app, boxes, floor)
}

fn run(app: &mut App, steps: usize) {
    for _ in 0..steps {
        app.update();
    }
}

fn asleep(app: &App, boxes: &[Entity]) -> usize {
    let sleeping = |id: &&Entity| app.world().get::<Sleeping>(**id).is_some();
    boxes.iter().filter(sleeping).count()
}

#[test]
fn resting_boxes_sleep_and_only_the_touched_stack_wakes() {
    let (mut app, boxes, _) = app(STACKS);
    run(&mut app, 10);
    assert_eq!(asleep(&app, &boxes), 0, "they are still settling");
    run(&mut app, 170);
    assert_eq!(asleep(&app, &boxes), boxes.len());
    let places: Vec<_> = boxes
        .iter()
        .map(|&id| *app.world().get::<Transform>(id).unwrap())
        .collect();

    // A thrown box hits the first stack.
    let mut thrown = app.world_mut().spawn((
        BodyKind::Dynamic,
        BoxSize(Vec3::splat(0.5)),
        Transform::from_xyz(-3., 1.5, 0.),
    ));
    thrown.insert(LinearVelocity(Vec3::new(12., 1., 0.)));
    run(&mut app, 30);
    assert_eq!(asleep(&app, &boxes), boxes.len() - 2);
    let moved = |index: usize| {
        let now = app.world().get::<Transform>(boxes[index]).unwrap();
        now.translation.distance(places[index].translation)
    };
    assert!(moved(1) > 0.05, "{}", moved(1));
    assert!((2..boxes.len()).all(|index| moved(index) == 0.));
    run(&mut app, 400);
    assert_eq!(asleep(&app, &boxes), boxes.len(), "the hit stack rests");
}

#[test]
fn a_machine_wakes_the_box_it_drives_into() {
    let (mut app, _, _) = app(0);
    let machine = app.world_mut().spawn((
        Vehicle::load("fixtures/tracked.ron").unwrap(),
        Transform::from_xyz(0., 0.1, 0.),
    ));
    let machine = machine.id();
    let parcel = app
        .world_mut()
        .spawn((
            BodyKind::Dynamic,
            BoxSize(Vec3::ONE),
            Transform::from_xyz(0., 0.5, -12.),
        ))
        .id();
    run(&mut app, 180);
    assert_eq!(asleep(&app, &[parcel]), 1);
    app.world_mut()
        .get_mut::<VehicleControl>(machine)
        .unwrap()
        .throttle = 1.;
    run(&mut app, 240);
    let at = app.world().get::<Transform>(parcel).unwrap().translation;
    assert!(at.distance(Vec3::new(0., 0.5, -12.)) > 0.5, "{at:?}");
}

#[test]
fn boxes_fall_when_the_ground_below_them_is_removed() {
    let (mut app, boxes, floor) = app(2);
    run(&mut app, 180);
    assert_eq!(asleep(&app, &boxes), boxes.len());
    app.world_mut().despawn(floor);
    run(&mut app, 60);
    for id in boxes {
        let y = app.world().get::<Transform>(id).unwrap().translation.y;
        assert!(y < -2., "{y}");
    }
}

/// Run alone in a release build and compare with docs/PHYSICS_BASELINE.md.
#[test]
#[ignore = "measures time"]
fn sleeping_cost() {
    let median = |app: &mut App| {
        let mut times: Vec<f32> = (0..300)
            .map(|_| {
                let start = Instant::now();
                app.update();
                start.elapsed().as_secs_f32() * 1000.
            })
            .collect();
        times.sort_by(f32::total_cmp);
        times[150]
    };
    for stacks in [0, 50, 500] {
        let (mut awake, boxes, _) = app(stacks);
        awake.insert_resource(avian3d::prelude::TimeToSleep(f32::MAX));
        let (mut resting, others, _) = app(stacks);
        run(&mut awake, 180);
        run(&mut resting, 180);
        assert_eq!(asleep(&awake, &boxes), 0);
        assert_eq!(asleep(&resting, &others), others.len());
        println!(
            "{} boxes: awake {:.3} ms, asleep {:.3} ms",
            boxes.len(),
            median(&mut awake),
            median(&mut resting)
        );
    }
}
