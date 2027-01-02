//! Exercise the real plugin boundary with synthetic device input, no window or GPU.
use bevy::{
    input::mouse::AccumulatedMouseMotion, prelude::*, state::app::StatesPlugin,
    time::TimeUpdateStrategy,
};
use game_app::{actors::SandboxPlayerPlugin, controls::DesktopInputPlugin};
use game_camera::OrbitPlugin;
use game_core::{MainCamera, Player, ViewYaw, read_ron};
use game_player::PlayerPlugin;
use game_world::{Area, Phase, WorldPlugin};
use std::time::Duration;

#[test]
fn camera_presets_blend_once_per_press_and_wrap_without_turning() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            50,
        )))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseScroll>()
        .add_plugins((
            DesktopInputPlugin,
            OrbitPlugin::load("../../config/camera.ron").unwrap(),
        ));
    let actor = app
        .world_mut()
        .spawn((Player, game_camera::CameraTarget, Transform::default()))
        .id();
    let camera = app
        .world_mut()
        .spawn((MainCamera, Transform::default()))
        .id();
    let offset =
        |app: &App| app.world().get::<Transform>(camera).unwrap().translation - Vec3::Y * 1.8;

    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta
        .x = 100.;
    app.update();
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::ZERO;
    let heading = offset(&app).xz().normalize();
    app.world_mut()
        .get_mut::<Transform>(actor)
        .unwrap()
        .rotation = Quat::from_rotation_y(heading.x.atan2(heading.y));
    let mut previous = Some(8.);
    for orbit in [Some((12., 35_f32)), Some((5.5, 12.)), None, Some((8., 20.))] {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyC);
        keys.press(KeyCode::KeyC);
        app.update();
        let first = offset(&app).length();
        if let (Some((distance, _)), Some(previous)) = (orbit, previous) {
            assert!((first - previous) * (distance - first) > 0.);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        for _ in 0..30 {
            app.update();
        }
        let camera_view = app.world().resource::<game_camera::FirstPersonView>().0;
        let Some((distance, pitch)) = orbit else {
            let pose = app.world().get::<Transform>(camera).unwrap();
            assert_eq!(camera_view, Some(actor));
            assert_eq!(pose.translation, Vec3::Y * 1.65);
            assert!(pose.forward().xz().dot(-heading) > 0.999);
            previous = None;
            continue;
        };
        assert_eq!(camera_view, None);
        let view = offset(&app);
        assert!((view.length() - distance).abs() < 0.001);
        assert!((view.normalize().y - pitch.to_radians().sin()).abs() < 0.001);
        assert!(view.xz().normalize().dot(heading) > 0.999);
        previous = Some(distance);
    }
}

#[test]
fn meadow_steers_relative_to_view_and_reloads_without_duplicate_players() {
    let area: Area = read_ron("../../content/areas/meadow.ron").unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(area)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseScroll>()
        // Deliberately register the consumer before the producer. Scheduling must decide order.
        .add_plugins((
            OrbitPlugin::load("../../config/camera.ron").unwrap(),
            PlayerPlugin::load("../../config/movement.ron").unwrap(),
            DesktopInputPlugin,
            WorldPlugin,
            SandboxPlayerPlugin,
        ));
    let camera = app
        .world_mut()
        .spawn((MainCamera, Transform::default()))
        .id();
    app.update();
    let mut players = app.world_mut().query_filtered::<&Transform, With<Player>>();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);

    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::new(-95., 0.);
    app.update();
    let angle = app.world().resource::<ViewYaw>().0;
    let forward = Quat::from_rotation_y(angle) * Vec3::NEG_Z;
    let position = players.single(app.world()).unwrap().translation;
    assert!(position.normalize().dot(forward) > 0.999);
    let offset = app.world().get::<Transform>(camera).unwrap().translation - position;
    assert!(offset.xz().normalize().dot(-forward.xz()) > 0.999);

    app.world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Loading);
    app.update();
    assert_eq!(players.iter(app.world()).count(), 0);
    app.world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Sandbox);
    app.update();
    assert_eq!(players.iter(app.world()).count(), 1);
}

#[test]
fn chase_turns_behind_the_player_without_curving_a_held_strafe() {
    use game_core::Actions;
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        WorldPlugin,
        SandboxPlayerPlugin,
        PlayerPlugin::load("../../config/movement.ron").unwrap(),
        OrbitPlugin::load("../../config/camera.ron").unwrap(),
    ))
    .insert_resource(read_ron::<Area>("../../content/areas/meadow.ron").unwrap())
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        50,
    )));
    let camera = app
        .world_mut()
        .spawn((MainCamera, Transform::default()))
        .id();
    app.update();
    let mut players = app.world_mut().query_filtered::<&Transform, With<Player>>();
    app.world_mut().resource_mut::<Actions>().movement = Vec2::X;
    app.world_mut().resource_mut::<Actions>().orbit_held = true;
    for _ in 0..10 {
        app.update();
    }
    let mut offset = |app: &App| {
        let player = players.single(app.world()).unwrap();
        app.world().get::<Transform>(camera).unwrap().translation - player.translation
    };
    assert!(offset(&app).z > 4.);
    app.world_mut().resource_mut::<Actions>().orbit_held = false;
    app.update();
    let turning = offset(&app);
    assert!(turning.z > 3. && turning.x < -0.5);
    for _ in 0..35 {
        app.update();
    }
    let behind = offset(&app);
    assert!(behind.x < -4. && behind.z.abs() < 0.1);
    let pos = players.single(app.world()).unwrap().translation;
    assert!(pos.x > 5. && pos.z.abs() < 0.001);
    app.world_mut().resource_mut::<Actions>().movement = Vec2::NEG_Y;
    app.update();
    assert!(app.world().resource::<ViewYaw>().0 < -1.5);
}

#[test]
fn forward_reverse_and_rapid_taps_keep_a_straight_path() {
    use game_core::Actions;
    for fps in [30, 60, 144] {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            WorldPlugin,
            SandboxPlayerPlugin,
            PlayerPlugin::load("../../config/movement.ron").unwrap(),
            OrbitPlugin::load("../../config/camera.ron").unwrap(),
        ))
        .insert_resource(read_ron::<Area>("../../content/areas/meadow.ron").unwrap())
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / fps as f64,
        )));
        let camera = app
            .world_mut()
            .spawn((MainCamera, Transform::default()))
            .id();
        app.update();
        let mut players = app.world_mut().query_filtered::<&Transform, With<Player>>();
        let mut previous = Vec2::Y;
        let mut step = |direction: Vec2, frames: usize| {
            app.world_mut().resource_mut::<Actions>().movement = direction;
            let mut z = 0.;
            for _ in 0..frames {
                app.update();
                let pos = players.single(app.world()).unwrap().translation;
                assert!(pos.x.abs() < 0.001, "lateral drift at {fps} fps: {pos:?}");
                z = pos.z;
                let offset = app.world().get::<Transform>(camera).unwrap().translation - pos;
                let back = offset.xz().normalize();
                assert!(
                    back.distance(previous) < 6. / fps as f32,
                    "camera jump at {fps} fps"
                );
                previous = back;
            }
            (z, previous)
        };
        let (start, _) = step(Vec2::NEG_Y, fps);
        for _ in 0..5 {
            assert!(step(Vec2::Y, fps / 10).1.y > 0.99);
            step(Vec2::ZERO, 1);
            assert!(step(Vec2::NEG_Y, fps / 10).1.y > 0.99);
        }
        let (reverse, back) = step(Vec2::Y, 2 * fps);
        assert!(reverse > start + 5. && back.y < -0.999);
        step(Vec2::ZERO, 1);
        let (forward, back) = step(Vec2::NEG_Y, 2 * fps);
        assert!(forward < reverse - 5. && back.y > 0.999);
    }
}

#[test]
fn keys_move_without_turning_and_mouse_steering_survives_camera_follow() {
    for fps in [30, 60, 144] {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            WorldPlugin,
            SandboxPlayerPlugin,
            DesktopInputPlugin,
            PlayerPlugin::load("../../config/movement.ron").unwrap(),
            OrbitPlugin::load("../../config/camera.ron").unwrap(),
        ))
        .insert_resource(read_ron::<Area>("../../content/areas/meadow.ron").unwrap())
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / fps as f64,
        )))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<bevy::input::mouse::AccumulatedMouseScroll>();
        let camera = app
            .world_mut()
            .spawn((MainCamera, Transform::default()))
            .id();
        app.update();
        let world = app.world_mut();
        let id = world
            .query_filtered::<Entity, With<Player>>()
            .single(world)
            .unwrap();
        let pose = |app: &App| *app.world().get::<Transform>(id).unwrap();
        let step = |app: &mut App, n| {
            for _ in 0..n {
                app.update();
            }
        };
        let key = |app: &mut App, key, down: bool| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            if down {
                keys.press(key);
            } else {
                keys.release(key);
            }
        };
        key(&mut app, KeyCode::KeyA, true);
        step(&mut app, fps / 2);
        let left = pose(&app);
        assert!(left.forward().z < -0.99999);
        assert!(left.translation.x < -1.5 && left.translation.z.abs() < 0.001);
        key(&mut app, KeyCode::KeyA, false);
        step(&mut app, fps / 4);
        assert!(pose(&app).rotation.abs_diff_eq(left.rotation, 0.00001));
        let rested = pose(&app);
        key(&mut app, KeyCode::KeyW, true);
        key(&mut app, KeyCode::KeyD, true);
        step(&mut app, fps / 2);
        let diagonal = pose(&app);
        let moved = diagonal.translation - rested.translation;
        assert!(diagonal.forward().z < -0.99999);
        assert!(moved.x > 1. && (moved.x + moved.z).abs() < 0.01);
        // Two keys are not faster than one.
        assert!(moved.length() < 2.01);
        key(&mut app, KeyCode::KeyD, false);

        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::new(200., 25.);
        app.update();
        let steered = pose(&app);
        assert!((steered.forward().x - 0.8_f32.sin()).abs() < 0.0001);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::ONE;
        step(&mut app, 2 * fps);
        let straight = pose(&app);
        assert!(straight.rotation.abs_diff_eq(steered.rotation, 0.00001));
        assert!((straight.translation - steered.translation).dot(*steered.forward()) > 7.);
        let offset =
            app.world().get::<Transform>(camera).unwrap().translation - straight.translation;
        assert!(offset.xz().normalize().dot(straight.forward().xz()) < -0.999);
        key(&mut app, KeyCode::KeyW, false);
        key(&mut app, KeyCode::KeyS, true);
        step(&mut app, fps);
        let reverse = pose(&app);
        assert!((reverse.translation - straight.translation).dot(*steered.forward()) < -3.);
        key(&mut app, KeyCode::KeyS, false);
        step(&mut app, fps / 2);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Right);
        let before = pose(&app);
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::new(-std::f32::consts::PI / 0.004, 0.);
        app.update();
        let aimed = pose(&app);
        assert!(aimed.forward().dot(*before.forward()) < -0.9999);
        assert!(aimed.translation.distance(before.translation) < 0.001);
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::new(0., 20.);
        app.update();
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::ZERO;
        step(&mut app, fps / 2);
        assert!(pose(&app).rotation.abs_diff_eq(aimed.rotation, 0.00001));
        key(&mut app, KeyCode::KeyW, true);
        step(&mut app, fps);
        assert!((pose(&app).translation - aimed.translation).dot(*aimed.forward()) > 3.);
        key(&mut app, KeyCode::KeyW, false);
        step(&mut app, fps);
        // Sideways follows where the mouse aimed.
        let stopped = pose(&app);
        key(&mut app, KeyCode::KeyD, true);
        step(&mut app, fps);
        let aside = pose(&app);
        assert!((aside.translation - stopped.translation).dot(*aimed.right()) > 3.);
        assert!(aside.rotation.abs_diff_eq(aimed.rotation, 0.00001));
    }
}

#[test]
fn winter_ride_brakes_parks_and_resets_on_reentry() {
    use game_core::Actions;
    use game_player::{RideActions, Snowmobile};
    const BRAKE: RideActions = RideActions {
        brake: true,
        toggle_ride: false,
        reverse: false,
    };
    let area: Area = read_ron("../../content/areas/winter.ron").unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, TransformPlugin))
        .insert_resource(area)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )))
        .add_plugins((
            WorldPlugin,
            SandboxPlayerPlugin,
            PlayerPlugin::load("../../config/movement.ron").unwrap(),
            game_physics::SimulationPlugin,
            game_physics::ControllerPlugin,
            game_app::RidingPlugin::load("../../config/snowmobile.ron").unwrap(),
        ));
    app.finish();
    app.cleanup();
    app.update();
    let pose = |app: &mut App| {
        let world = app.world_mut();
        let player = world
            .query_filtered::<&Transform, With<Player>>()
            .single(world)
            .unwrap()
            .translation;
        let (machine, sled) = world
            .query::<(&Transform, &Snowmobile)>()
            .single(world)
            .unwrap();
        (player, sled.rider.is_none().then_some(*machine))
    };
    let started = |app: &mut App| {
        let (player, parked) = pose(app);
        assert!(player.length() < 0.1 && parked.is_none(), "{player:?}");
    };
    started(&mut app);
    app.world_mut().resource_mut::<Actions>().drive = 1.;
    for _ in 0..60 {
        app.update();
    }
    let moving = pose(&mut app).0;
    assert!(moving.z < -2., "{moving:?}");
    app.insert_resource(BRAKE);
    for _ in 0..100 {
        app.update();
    }
    let stopped = pose(&mut app).0;
    assert!(stopped.distance(moving) < 5.);
    app.insert_resource(Actions::default());
    app.insert_resource(RideActions {
        toggle_ride: true,
        ..default()
    });
    app.update();
    let parked = pose(&mut app).1.unwrap();
    assert!(parked.translation.distance(stopped) < 0.05);
    app.insert_resource(RideActions::default());
    app.insert_resource(Actions {
        drive: -1.,
        ..default()
    });
    for _ in 0..60 {
        app.update();
    }
    app.insert_resource(Actions::default());
    app.insert_resource(RideActions {
        toggle_ride: true,
        ..default()
    });
    app.update();
    let (walker, still) = pose(&mut app);
    assert!(still.unwrap().translation.distance(parked.translation) < 0.05);
    assert!(walker.distance(parked.translation) > 2.);
    app.world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Loading);
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&Snowmobile>().iter(world).count(), 0);
    app.insert_resource(Actions::default());
    app.insert_resource(RideActions::default());
    app.world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Sandbox);
    app.update();
    started(&mut app);
}
