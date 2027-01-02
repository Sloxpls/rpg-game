use super::*;
#[test]
fn content_context_keeps_multiline_failures_in_one_record() {
    let line = context("game_world", "meadow", "invalid\nobject".into());
    assert_eq!(
        line,
        r#"module="game_world" content="meadow" error="invalid\nobject""#
    );
}

/// The engine tests use settings of their own, so the shipped files are checked here.
#[test]
fn shipped_settings_and_materials_are_valid() {
    let window = display::Settings::load("../../config/window.ron").unwrap();
    display::DisplayPlugin::new(window).unwrap();
    game_physics::PhysicsSettings::load("../../config/physics.ron").unwrap();
    let problems = game_rendering::check_materials("../../assets", "../../assets/shared");
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn camera_retracts_at_walls_and_narrow_gaps_then_eases_out() {
    use game_core::{BodyKind, BoxSize, MainCamera, Player};
    for gap in [0., 0.5, 1.2] {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            SimulationPlugin,
            OrbitPlugin::load("../../config/camera.ron").unwrap(),
        ))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(32),
        ))
        .add_systems(
            PostUpdate,
            camera_clearance.in_set(game_camera::CheckSightLine),
        );
        app.finish();
        app.cleanup();
        app.world_mut()
            .spawn((Player, game_camera::CameraTarget, Transform::default()));
        let camera = app
            .world_mut()
            .spawn((MainCamera, Transform::default()))
            .id();
        let walls = [-1., 1.].map(|side| {
            app.world_mut()
                .spawn((
                    BodyKind::Static,
                    BoxSize(Vec3::new(4., 8., 0.2)),
                    Transform::from_xyz(side * (2. + gap * 0.5), 3., 4.),
                ))
                .id()
        });
        for _ in 0..4 {
            app.update();
        }
        let distance = |app: &App| {
            app.world()
                .get::<Transform>(camera)
                .unwrap()
                .translation
                .distance(Vec3::Y * 1.8)
        };
        let blocked = distance(&app);
        if gap > 1. {
            assert!((blocked - 8.).abs() < 0.001);
            continue;
        }
        assert!((3.5..4.).contains(&blocked), "{gap}: {blocked}");
        for wall in walls {
            app.world_mut().despawn(wall);
        }
        app.update();
        let first = distance(&app);
        assert!(first > blocked && first < 6., "{first}");
        for _ in 0..40 {
            app.update();
        }
        assert!((distance(&app) - 8.).abs() < 0.001);
    }
}

#[test]
fn sprint_cannot_cross_a_thin_wall_even_during_long_frames() {
    use game_core::{Actions, BodyKind, BoxSize, GroundContact, Player, Walkable};
    for fps in [5, 30, 60, 144] {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            SimulationPlugin,
            game_physics::ControllerPlugin,
            PlayerPlugin::load("../../config/movement.ron").unwrap(),
        ))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / fps as f64),
        ));
        app.finish();
        app.cleanup();
        app.world_mut().spawn((
            Walkable,
            BodyKind::Static,
            BoxSize(Vec3::new(30., 1., 30.)),
            Transform::from_xyz(0., -0.5, 0.),
        ));
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(10., 3., 0.02)),
            Transform::from_xyz(0., 1., -2.),
        ));
        app.insert_resource(Actions {
            movement: Vec2::NEG_Y,
            sprint: true,
            ..default()
        });
        for _ in 0..=fps {
            app.update();
            let world = app.world_mut();
            let (pose, contact) = world
                .query_filtered::<(&Transform, &GroundContact), With<Player>>()
                .single(world)
                .unwrap();
            assert!(
                pose.translation.z >= -1.645,
                "{fps} FPS: {:?}",
                pose.translation
            );
            if pose.translation.z < -1.6 {
                assert!(contact.normal.is_some());
            }
        }
        let world = app.world_mut();
        let pose = world
            .query_filtered::<&Transform, With<Player>>()
            .single(world)
            .unwrap();
        assert!(
            pose.translation.z < -1.6,
            "{fps} FPS: {:?}",
            pose.translation
        );
    }
}

#[test]
fn action_driven_walker_crosses_uneven_ground_and_steers_less_in_air_without_a_sled() {
    use game_core::{Actions, BodyKind, BoxSize, GroundContact, Locomotion, Player, Walkable};
    use game_player::{RideActions, Snowmobile};
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimulationPlugin,
        game_physics::ControllerPlugin,
        PlayerPlugin::load("../../config/movement.ron").unwrap(),
    ))
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    app.finish();
    app.cleanup();
    app.world_mut().spawn((
        Walkable,
        BodyKind::Static,
        BoxSize(Vec3::new(30., 1., 30.)),
        Transform::from_xyz(0., -0.5, 0.),
    ));
    for (x, height) in [(1.5, 0.15), (2.5, 0.30), (3.5, 0.15)] {
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(1., height, 3.)),
            Transform::from_xyz(x, height / 2., 0.),
        ));
    }
    for _ in 0..4 {
        app.update();
    }
    let world = app.world_mut();
    let id = world
        .query_filtered::<Entity, With<Player>>()
        .single(world)
        .unwrap();
    let pos = |app: &App| app.world().get::<Transform>(id).unwrap().translation;
    let state = |app: &App| app.world().get::<GroundContact>(id).unwrap().state;
    app.insert_resource(Actions {
        movement: Vec2::X,
        slow: true,
        ..default()
    });
    app.insert_resource(RideActions {
        toggle_ride: true,
        ..default()
    });
    let mut peak = 0.0_f32;
    for _ in 0..150 {
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&Snowmobile>().iter(world).count(), 0);
        peak = peak.max(pos(&app).y);
    }
    assert!(
        peak >= 0.29 && (4.4..5.2).contains(&pos(&app).x) && pos(&app).y < 0.01,
        "{peak} {:?}",
        pos(&app)
    );
    assert_eq!(state(&app), Locomotion::Walking);
    app.insert_resource(Actions {
        movement: Vec2::X,
        ..default()
    });
    for _ in 0..25 {
        app.update();
    }
    assert_eq!(state(&app), Locomotion::Running);
    app.world_mut().resource_mut::<Actions>().jump = true;
    app.update();
    assert_eq!(state(&app), Locomotion::Jumping);
    let at_jump = pos(&app);
    app.insert_resource(Actions {
        movement: Vec2::NEG_X,
        ..default()
    });
    for _ in 0..10 {
        app.update();
    }
    assert!(pos(&app).x > at_jump.x);
    app.insert_resource(Actions::default());
    for _ in 0..100 {
        app.update();
    }
    assert_eq!(state(&app), Locomotion::Idle);
}
