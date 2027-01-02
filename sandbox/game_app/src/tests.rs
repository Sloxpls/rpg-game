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
fn shipped_settings_are_valid() {
    let window = display::Settings::load("../../config/window.ron").unwrap();
    display::DisplayPlugin::new(window).unwrap();
    game_physics::PhysicsSettings::load("../../config/physics.ron").unwrap();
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

/// Walk across the sharp ridge of the test ground both ways, with the camera on every side.
#[test]
fn camera_and_walker_stay_above_the_same_ridge_from_both_directions() {
    use game_core::terrain::{HeightMap, Terrain};
    use game_core::{Actions, BoxSize, GroundContact, MainCamera, Player, Walkable};
    let map = std::sync::Arc::new(HeightMap::load("../../content/terrain/hills.ron").unwrap());
    let corner = -map.size() / 2.;
    // The camera may look in from beyond the edge, where there is no ground.
    let ground = |at: Vec3| map.height(at.xz() - corner).map_or(f32::MAX, |y| at.y - y);
    let (south, crest, north) = (-8., -34., -58.);
    for (from, to) in [(south, north), (north, south)] {
        // Chase distance, how far down the view is tilted, and how fast it circles the walker.
        for (zoom, tilt, circle) in [
            (0., -900., 0.),
            (10., -900., 0.),
            (0., 0., 6.),
            (-10., -900., 9.),
        ] {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                TransformPlugin,
                SimulationPlugin,
                game_physics::ControllerPlugin,
                PlayerPlugin::load("../../config/movement.ron").unwrap(),
                OrbitPlugin::load("../../config/camera.ron").unwrap(),
                game_desktop::CameraClearancePlugin,
            ))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1. / 60.),
            ));
            app.finish();
            app.cleanup();
            let world = app.world_mut();
            world.spawn((
                Terrain(map.clone()),
                Transform::from_xyz(corner.x, 0., corner.y),
            ));
            let level = map.height(Vec2::new(0., from) - corner).unwrap();
            let size = Vec3::new(map.size().x, 0., map.size().y);
            world.spawn((Walkable, BoxSize(size), Transform::from_xyz(0., level, 0.)));
            let camera = world.spawn((MainCamera, Transform::default())).id();
            app.update();
            let world = app.world_mut();
            let mut players = world.query_filtered::<(Entity, &mut Transform), With<Player>>();
            let (player, mut pose) = players.single_mut(world).unwrap();
            pose.translation = Vec3::new(0., level, from);
            world.entity_mut(player).insert(game_camera::CameraTarget);
            let (mut highest, mut nearest, mut pulled) = (0_f32, f32::MAX, false);
            let mut arrived = false;
            for frame in 0..1200 {
                let side = (to - from).signum();
                // Camera-relative, so that the walker keeps its course while the view turns.
                let view = app.world().resource::<game_core::ViewYaw>().0;
                let course = Vec2::from_angle(view).rotate(Vec2::Y * side);
                app.insert_resource(Actions {
                    movement: if frame < 30 { Vec2::ZERO } else { course },
                    sprint: true,
                    zoom: if frame == 1 { zoom } else { 0. },
                    orbit: match frame {
                        // Look along the way first.
                        0 if side > 0. => Vec2::new(std::f32::consts::PI / 0.004, 0.),
                        1 => Vec2::new(0., tilt),
                        _ => Vec2::X * circle,
                    },
                    orbit_held: true,
                    ..default()
                });
                app.update();
                let world = app.world();
                let pose = world.get::<Transform>(player).unwrap().translation;
                let eye = *world.get::<Transform>(camera).unwrap();
                highest = highest.max(pose.y);
                assert!(ground(pose) > -0.1, "{from} {zoom} {circle}: walker {pose}");
                if frame > 30 {
                    assert!(world.get::<GroundContact>(player).is_some());
                }
                // The corners of the near plane, for an ultrawide window.
                for (x, y) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                    let at = eye * Vec3::new(x * 0.14, y * 0.06, -0.1);
                    nearest = nearest.min(ground(at));
                }
                // Nothing covers the walker's head.
                let head = pose + Vec3::Y * 1.8;
                for part in 1..20 {
                    let at = eye.translation.lerp(head, part as f32 / 20.);
                    assert!(
                        ground(at) > 0.,
                        "{from} {zoom} {circle} {frame}: hidden at {at}"
                    );
                }
                pulled |= eye.translation.distance(head) < 4.5;
                if (pose.z - to) * side >= 0. {
                    arrived = true;
                    break;
                }
            }
            assert!(arrived, "{from} {zoom} {circle}");
            assert!(highest > map.height(Vec2::new(0., crest) - corner).unwrap() - 0.5);
            println!("{from} {zoom} {tilt} {circle}: nearest {nearest:.2} m, pulled in {pulled}");
            assert!(nearest > 0.05, "{from} {zoom} {circle}: {nearest}");
        }
    }
}
