//! Collision of height map terrain against the map itself.
use bevy::{ecs::system::RunSystemOnce, prelude::*};
use game_core::terrain::{HeightMap, Terrain};
use game_physics::{SceneQuery, SimulationPlugin};
use std::{sync::Arc, time::Duration};

fn world(map: &Arc<HeightMap>, place: Vec3) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, SimulationPlugin))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(20),
        ));
    app.finish();
    app.cleanup();
    let ground = (Terrain(map.clone()), Transform::from_translation(place));
    let ground = app.world_mut().spawn(ground).id();
    for _ in 0..3 {
        app.update();
    }
    (app, ground)
}

/// The height where a ray from above meets the ground.
fn hit(app: &mut App, at: Vec2) -> Option<f32> {
    let from = Vec3::new(at.x, 500., at.y);
    let ray = move |scene: SceneQuery| scene.ray(from, Dir3::NEG_Y, 1000.);
    let hit = app.world_mut().run_system_once(ray).unwrap();
    hit.map(|hit| 500. - hit.distance)
}

#[test]
fn collision_matches_the_height_map_everywhere() {
    // Not square, so that swapped axes show up.
    let shape = |p: Vec2| (p.x * 0.31).sin() * 6. + (p.y * 0.17).cos() * p.x * 0.2;
    let map = Arc::new(HeightMap::from_fn([65, 129], 1.5, shape).unwrap());
    let place = Vec3::new(-40., 7., 300.);
    let (mut app, ground) = world(&map, place);
    let size = map.size();
    let mut worst = 0_f32;
    for i in 1..2000 {
        let part = Vec2::new(i as f32 * 0.618_034, i as f32 * 0.754_877_7).fract();
        let local = size * part;
        let found = hit(&mut app, local + place.xz()).expect("ground");
        worst = worst.max((found - place.y - map.height(local).unwrap()).abs());
    }
    assert!(worst < 0.002, "{worst}");
    for outside in [-Vec2::ONE, size + 1.] {
        assert_eq!(hit(&mut app, outside + place.xz()), None);
    }
    // The collision goes with the terrain.
    app.world_mut().despawn(ground);
    app.update();
    app.update();
    assert_eq!(hit(&mut app, place.xz() + size / 2.), None);
}

/// The camera relies on this. Avian's height field fails here by several metres.
#[test]
fn a_sphere_never_passes_through_slopes_and_ridges() {
    let ridge = |p: Vec2| 14. * (1. - (p.y - 32.).abs() / 22.).max(0.) + (p.x / 9.).sin();
    let map = Arc::new(HeightMap::from_fn([129, 65], 1., ridge).unwrap());
    let (mut app, _) = world(&map, Vec3::ZERO);
    let check = move |scene: SceneQuery| {
        for i in 1..3000 {
            let part = |factor: f32| (i as f32 * factor).fract();
            let start = Vec2::new(20. + 88. * part(0.618_034), 15. + 34. * part(0.754_877_7));
            let from = Vec3::new(start.x, map.height(start).unwrap() + 1.8, start.y);
            let turn = Quat::from_rotation_y(part(0.569_840_3) * std::f32::consts::TAU);
            let direction = turn * Quat::from_rotation_x(part(0.314_159_3)) * Dir3::NEG_Z;
            let free = scene.sphere(from, direction, 14., 0.35);
            let free = free.map_or(14., |hit| hit.distance);
            for step in 0..(free / 0.1) as u32 {
                let at = from + direction * (step as f32 * 0.1);
                let above = map.height(at.xz()).map_or(f32::MAX, |ground| at.y - ground);
                assert!(
                    above > 0.3,
                    "cast {i} is {above} m above the ground at {at}"
                );
            }
        }
    };
    app.world_mut().run_system_once(check).unwrap();
}

#[test]
#[ignore = "measures the cost of large maps"]
fn terrain_cost() {
    for side in [129, 513, 1025] {
        let shape = |p: Vec2| (p.x * 0.05).sin() * 9. + (p.y * 0.03).cos() * 7.;
        let map = Arc::new(HeightMap::from_fn([side; 2], 1., shape).unwrap());
        let start = std::time::Instant::now();
        let (mut app, _) = world(&map, Vec3::ZERO);
        let built = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..100 {
            app.update();
        }
        let step = start.elapsed() / 100;
        println!("{side} samples: built in {built:.1?}, {step:.2?} per frame");
    }
}

/// How much walking, resting and ground heights suffer far away from the origin.
#[test]
#[ignore = "measures the precision at large distances"]
fn far_from_the_origin() {
    use game_core::{BodyKind, BoxSize, GroundContact, MotionRequest, Player};
    let map = Arc::new(HeightMap::from_fn([65; 2], 1., |p| (p.x * 0.3).sin()).unwrap());
    for km in [0., 1., 4., 16., 64., 128., 256.] {
        let place = Vec3::new(km * 1000., 0., km * 1000.);
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            SimulationPlugin,
            game_physics::ControllerPlugin,
        ))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_secs_f64(1. / 60.),
        ));
        app.finish();
        app.cleanup();
        let world = app.world_mut();
        world.spawn((Terrain(map.clone()), Transform::from_translation(place)));
        let floor = place + Vec3::new(100., -0.5, 0.);
        world.spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(40., 1., 40.)),
            Transform::from_translation(floor),
        ));
        let cube = (
            BodyKind::Dynamic,
            BoxSize(Vec3::ONE),
            Transform::from_translation(floor + Vec3::new(8., 1.02, 0.)),
        );
        let cube = world.spawn(cube).id();
        let walker = (Player, Transform::from_translation(floor + Vec3::Y * 0.5));
        let walker = world.spawn(walker).id();
        for _ in 0..5 {
            app.update();
        }
        let x = |app: &App, entity| app.world().get::<Transform>(entity).unwrap().translation.x;
        let (from, mut last) = (x(&app, walker), x(&app, walker));
        let step = 4. / 60.;
        let (mut uneven, mut airborne) = (0_f32, 0);
        for _ in 0..240 {
            let mut request = app.world_mut().get_mut::<MotionRequest>(walker).unwrap();
            request.displacement = Vec2::X * -step;
            app.update();
            let now = x(&app, walker);
            uneven = uneven.max((last - now - step).abs());
            last = now;
            let contact = app.world().get::<GroundContact>(walker).unwrap();
            airborne += u32::from(contact.normal.is_none());
        }
        let walked = from - last;
        let slid = (x(&app, cube) - floor.x - 8.).abs();
        let mut worst = 0_f32;
        for i in 1..300 {
            let part = Vec2::new(i as f32 * 0.618_034, i as f32 * 0.754_877_7).fract();
            let at = place.xz() + part * 64.;
            let found = hit(&mut app, at).unwrap_or(f32::NAN);
            worst = worst.max((found - map.height(at - place.xz()).unwrap()).abs());
        }
        println!(
            "{km} km: ground off by {:.1} mm, walked {walked:.2} of 16.00 m, steps off by {:.1} mm, \
             {airborne} steps in the air, cube slid {:.1} mm",
            worst * 1000.,
            uneven * 1000.,
            slid * 1000.
        );
    }
}
