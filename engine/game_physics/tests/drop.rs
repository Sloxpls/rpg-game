use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{BodyKind, BoxSize};
use game_physics::SimulationPlugin;
use std::time::Duration;

#[test]
fn cube_falls_and_rests_on_the_floor() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, SimulationPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
    app.finish();
    app.cleanup();

    app.world_mut().spawn((
        BoxSize(Vec3::new(12., 0.4, 12.)),
        BodyKind::Static,
        Transform::from_xyz(0., -0.2, 0.),
    ));
    let cube = app
        .world_mut()
        .spawn((
            BoxSize(Vec3::ONE),
            BodyKind::Dynamic,
            Transform::from_xyz(0., 4., 0.),
        ))
        .id();
    for frame in 1..=180 {
        app.update();
        let y = app.world().get::<Transform>(cube).unwrap().translation.y;
        if frame == 30 {
            assert!((0.5..4.0).contains(&y), "expected a falling cube at {y}");
        }
        if frame >= 150 {
            assert!((y - 0.5).abs() < 0.05, "unstable height at {frame}: {y}");
        }
    }
}

#[test]
fn same_fixed_steps_at_different_display_rates() {
    let mut heights = Vec::new();
    for fps in [30, 60, 144] {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            game_physics::PhysicsSettings::load("fixtures/physics.ron").unwrap(),
            SimulationPlugin,
        ));
        app.finish();
        app.cleanup();
        let cube = app
            .world_mut()
            .spawn((
                BoxSize(Vec3::ONE),
                BodyKind::Dynamic,
                Transform::from_xyz(0., 10., 0.),
            ))
            .id();
        let tick = app.world().resource::<Time<Fixed>>().timestep();
        assert_eq!(tick, Duration::from_secs_f64(1. / 60.));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.update();
        let mut previous = Duration::ZERO;
        for frame in 1..=fps {
            let elapsed = tick * 60 * frame / fps;
            app.insert_resource(TimeUpdateStrategy::ManualDuration(elapsed - previous));
            app.update();
            previous = elapsed;
        }
        assert_eq!(app.world().resource::<Time<Fixed>>().elapsed(), tick * 60);
        let y = app.world().get::<Transform>(cube).unwrap().translation.y;
        assert!((4.9..5.2).contains(&y), "{fps}: {y}");
        heights.push(y);
    }
    assert!(heights.windows(2).all(|p| (p[1] - p[0]).abs() < 0.0001));
}

#[test]
fn casts_report_nearest_solid_and_respect_clearance() {
    use bevy::ecs::system::RunSystemOnce;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, SimulationPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            50,
        )));
    app.finish();
    app.cleanup();
    let mut wall = Entity::PLACEHOLDER;
    for z in [8., 4.] {
        wall = app
            .world_mut()
            .spawn((
                BoxSize(Vec3::new(4., 4., 1.)),
                BodyKind::Static,
                Transform::from_xyz(0., 0., z),
            ))
            .id();
    }
    app.update();
    app.update();
    app.world_mut()
        .run_system_once(move |scene: game_physics::SceneQuery| {
            let ray = scene.ray(Vec3::ZERO, Dir3::Z, 10.).unwrap();
            let sphere = scene.sphere(Vec3::ZERO, Dir3::Z, 10., 0.3).unwrap();
            assert_eq!((ray.entity, sphere.entity), (wall, wall));
            assert!((ray.distance - 3.5).abs() < 0.001);
            assert!((sphere.distance - 3.2).abs() < 0.001);
            assert!(scene.ray(Vec3::ZERO, Dir3::Z, 3.).is_none());
            assert!(scene.sphere(Vec3::ZERO, Dir3::NEG_Z, 10., 0.3).is_none());
            assert!(scene.sphere(Vec3::ZERO, Dir3::Z, 10., f32::NAN).is_none());
        })
        .unwrap();
}

#[test]
fn slow_frames_keep_the_simulation_at_full_speed_up_to_a_quarter_second() {
    for (frame_ms, expected) in [(5, 60), (40, 60), (100, 60), (250, 60), (500, 30)] {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            game_physics::PhysicsSettings::load("fixtures/physics.ron").unwrap(),
            SimulationPlugin,
        ));
        app.finish();
        app.cleanup();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.update();
        let frame = Duration::from_millis(frame_ms);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
        for _ in 0..2000 / frame_ms {
            app.update();
        }
        let simulated = app.world().resource::<Time<Fixed>>().elapsed_secs() / 2.;
        let rate = simulated * 60.;
        assert!(
            (rate - expected as f32).abs() <= 1.,
            "{frame_ms} ms: {rate}"
        );
    }
}
