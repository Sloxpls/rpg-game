//! How the cost of finding things grows with the size of the world.
use avian3d::prelude::*;
use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{BodyKind, BoxSize};
use game_physics::SimulationPlugin;
use std::time::{Duration, Instant};

const RAYS: usize = 2000;

/// Boxes of 1 m on a square grid, 4 m apart. Every tenth one can move.
fn world(count: usize) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, SimulationPlugin))
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )));
    app.finish();
    app.cleanup();
    let side = (count as f32).sqrt().ceil() as usize;
    for i in 0..count {
        let kind = if i % 10 == 0 {
            BodyKind::Dynamic
        } else {
            BodyKind::Static
        };
        let at = Vec3::new((i % side) as f32, 0.125, (i / side) as f32) * 4.;
        app.world_mut()
            .spawn((kind, BoxSize(Vec3::ONE), Transform::from_translation(at)));
    }
    let width = side as f32 * 4. + 20.;
    app.world_mut().spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(width, 1., width)),
        Transform::from_xyz(width / 2. - 10., -0.5, width / 2. - 10.),
    ));
    for _ in 0..90 {
        app.update();
    }
    app
}

/// Short rays straight down over the grid, as the springs of a vehicle use them.
fn look(app: &mut App, count: usize) -> usize {
    let side = (count as f32).sqrt().ceil() as usize;
    let world = app.world_mut();
    world
        .run_system_cached_with(
            |In(side): In<usize>, spatial: SpatialQuery| {
                let filter = SpatialQueryFilter::default();
                let boxes = (0..RAYS).filter(|i| {
                    let (x, z) = (i * 7 % side, i * 13 % side);
                    let from = Vec3::new(x as f32 * 4., 2., z as f32 * 4.);
                    let hit = spatial.cast_ray(from, Dir3::NEG_Y, 3., true, &filter);
                    // The top of a box is at 1 m and the ground at 0 m.
                    hit.is_some_and(|hit| (hit.distance - 1.).abs() < 0.05)
                });
                boxes.count()
            },
            side,
        )
        .unwrap()
}

#[test]
fn rays_find_the_right_box_in_a_large_world() {
    for count in [100, 2500] {
        assert_eq!(look(&mut world(count), count), RAYS, "{count} boxes");
    }
}

/// `cargo test --release --locked -p game_physics --test spatial spatial_cost -- --ignored --nocapture`
#[test]
#[ignore = "measures time and needs a release build"]
fn spatial_cost() {
    let middle = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    for count in [100, 1000, 10_000, 40_000] {
        let mut app = world(count);
        // Long enough for the loose boxes to fall asleep.
        for _ in 0..120 {
            app.update();
        }
        let rays = middle(
            (0..30)
                .map(|_| {
                    let start = Instant::now();
                    std::hint::black_box(look(&mut app, count));
                    start.elapsed().as_secs_f64() * 1e9 / RAYS as f64
                })
                .collect(),
        );
        let step = middle(
            (0..100)
                .map(|_| {
                    let start = Instant::now();
                    app.update();
                    start.elapsed().as_secs_f64() * 1000.
                })
                .collect(),
        );
        println!("{count} objects: {rays:.0} ns per ray, {step:.2} ms per step");
    }
}
