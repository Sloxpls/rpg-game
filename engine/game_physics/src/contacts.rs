use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

fn simulation() -> App {
    let mut app = App::new();
    let step = Duration::from_secs_f64(1. / 60.);
    app.add_plugins((MinimalPlugins, TransformPlugin, SimulationPlugin))
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(TimeUpdateStrategy::ManualDuration(step));
    app.finish();
    app.cleanup();
    app
}

#[test]
fn falling_body_crosses_sensor_once_without_landing() {
    let mut app = simulation();
    let zone = app
        .world_mut()
        .spawn((
            TriggerZone,
            BodyKind::Static,
            BoxSize(Vec3::new(4., 1., 4.)),
            Transform::default(),
        ))
        .id();
    let other = app
        .world_mut()
        .spawn((
            BodyKind::Dynamic,
            BoxSize(Vec3::ONE),
            Transform::from_xyz(0., 3., 0.),
        ))
        .id();
    let mut changes = Vec::new();
    for _ in 0..80 {
        app.update();
        changes.extend(
            app.world_mut()
                .resource_mut::<Messages<TriggerChange>>()
                .drain(),
        );
    }
    assert_eq!(
        changes,
        [true, false].map(|entered| TriggerChange {
            zone,
            other,
            entered
        })
    );
    assert!(app.world().get::<Transform>(other).unwrap().translation.y < -2.);
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once(|scene: SceneQuery| {
            assert!(scene.ray(Vec3::Y * 2., Dir3::NEG_Y, 3.).is_none());
        })
        .unwrap();
}

fn trajectory(friction: f32, bounce: f32) -> (f32, f32) {
    let mut app = simulation();
    let surface = ContactSurface::new(friction, bounce).unwrap();
    app.world_mut().spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(40., 1., 40.)),
        Transform::from_xyz(0., -0.5, 0.),
        surface,
    ));
    let cube = app
        .world_mut()
        .spawn((
            BodyKind::Dynamic,
            BoxSize(Vec3::ONE),
            Transform::from_xyz(0., 2., 0.),
            LinearVelocity(Vec3::X * 3.),
            surface,
        ))
        .id();
    let mut peak = 0.0_f32;
    for frame in 0..100 {
        app.update();
        if frame > 40 {
            peak = peak.max(app.world().get::<Transform>(cube).unwrap().translation.y);
        }
    }
    (
        app.world().get::<Transform>(cube).unwrap().translation.x,
        peak,
    )
}

#[test]
fn surfaces_control_slide_and_rebound() {
    assert!(ContactSurface::new(-1., 0.).is_none());
    assert!(ContactSurface::new(f32::NAN, 0.).is_none());
    assert!(ContactSurface::new(1., 1.1).is_none());
    let (slide, rest) = trajectory(0., 0.);
    let (grip, _) = trajectory(0.8, 0.);
    let (_, bounce) = trajectory(0., 0.9);
    assert!(slide > grip + 1., "{slide} vs {grip}");
    assert!(rest < 0.6 && bounce > 1., "{rest} vs {bounce}");
}

#[test]
fn swept_ccd_stops_fast_body_at_thin_wall() {
    let distance = |swept: bool| {
        let mut app = simulation();
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(0.05, 10., 10.)),
            Transform::from_xyz(2., 0., 0.),
        ));
        let mut body = app.world_mut().spawn((
            BodyKind::Dynamic,
            BoxSize(Vec3::splat(0.2)),
            Transform::default(),
            LinearVelocity(Vec3::X * 300.),
        ));
        if !swept {
            body.insert(SweptCcd::new().with_filter(avian3d::dynamics::ccd::CcdFilter::NONE));
        }
        let id = body.id();
        for _ in 0..5 {
            app.update();
        }
        app.world().get::<Transform>(id).unwrap().translation.x
    };
    let discrete = distance(false);
    let swept = distance(true);
    assert!(
        swept <= 2. && discrete > 2.,
        "discrete {discrete}, swept {swept}"
    );
}

#[test]
fn walker_slides_into_corner_then_falls_when_support_is_removed() {
    let mut app = simulation();
    ControllerPlugin.build(&mut app);
    let floor = app
        .world_mut()
        .spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(20., 1., 20.)),
            Transform::from_xyz(0., -0.5, 0.),
        ))
        .id();
    for (center, size) in [
        (Vec3::new(1., 1., 0.), Vec3::new(0.05, 3., 10.)),
        (Vec3::new(0., 1., 2.), Vec3::new(10., 3., 0.05)),
    ] {
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(size),
            Transform::from_translation(center),
        ));
    }
    let player = app
        .world_mut()
        .spawn((game_core::Player, Transform::default()))
        .id();
    app.update();
    for _ in 0..35 {
        app.world_mut()
            .get_mut::<game_core::MotionRequest>(player)
            .unwrap()
            .displacement = Vec2::splat(0.09);
        app.update();
    }
    let position = app.world().get::<Transform>(player).unwrap().translation;
    assert!(
        (0.60..0.63).contains(&position.x) && (1.60..1.63).contains(&position.z),
        "{position}"
    );
    for _ in 0..12 {
        app.update();
        let normal = app
            .world()
            .get::<game_core::GroundContact>(player)
            .unwrap()
            .normal
            .unwrap();
        assert!(normal.y > 0.99);
    }
    app.world_mut().despawn(floor);
    for _ in 0..30 {
        app.update();
    }
    assert!(
        app.world()
            .get::<game_core::GroundContact>(player)
            .unwrap()
            .normal
            .is_none()
    );
    assert!(app.world().get::<Transform>(player).unwrap().translation.y < -1.);
}

#[test]
fn slope_reports_the_world_space_surface_normal() {
    let mut app = simulation();
    ControllerPlugin.build(&mut app);
    let tilt = Quat::from_rotation_z(20_f32.to_radians());
    let normal = tilt * Vec3::Y;
    app.world_mut().spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(20., 1., 20.)),
        Transform::from_translation(-normal * 0.5).with_rotation(tilt),
    ));
    let player = app
        .world_mut()
        .spawn((game_core::Player, Transform::from_xyz(0., 0.4, 0.)))
        .id();
    for _ in 0..45 {
        app.update();
    }
    let contact = app.world().get::<game_core::GroundContact>(player).unwrap();
    assert!(contact.normal.unwrap().dot(normal) > 0.999);
}

fn on_floor() -> (App, Entity) {
    let mut app = simulation();
    ControllerPlugin.build(&mut app);
    app.world_mut().spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(30., 1., 30.)),
        Transform::from_xyz(0., -0.5, 0.),
    ));
    let id = app
        .world_mut()
        .spawn((game_core::Player, Transform::default()))
        .id();
    for _ in 0..4 {
        app.update();
    }
    (app, id)
}

#[test]
fn jumps_only_from_support_and_cannot_stand_under_a_ceiling() {
    use game_core::{GroundContact, Locomotion, MotionRequest};
    let (mut app, id) = on_floor();
    let mut states = Vec::new();
    for tick in 0..90 {
        if tick == 0 || tick == 20 {
            app.world_mut()
                .get_mut::<MotionRequest>(id)
                .unwrap()
                .jump_speed = 5.;
        }
        app.update();
        let state = app.world().get::<GroundContact>(id).unwrap().state;
        if states.last() != Some(&state) {
            states.push(state);
        }
        assert!(app.world().get::<Transform>(id).unwrap().translation.y < 1.4);
    }
    assert_eq!(
        states,
        [
            Locomotion::Jumping,
            Locomotion::Falling,
            Locomotion::Landing,
            Locomotion::Idle
        ]
    );
    let roof = app
        .world_mut()
        .spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(4., 0.2, 4.)),
            Transform::from_xyz(0., 2.2, 0.),
        ))
        .id();
    app.update();
    app.world_mut()
        .get_mut::<MotionRequest>(id)
        .unwrap()
        .jump_speed = 5.;
    let mut hit = false;
    for _ in 0..40 {
        app.update();
        hit |= app.world().get::<GroundContact>(id).unwrap().ceiling;
        assert!(app.world().get::<Transform>(id).unwrap().translation.y < 0.31);
    }
    assert!(hit);
    app.world_mut().despawn(roof);
    app.world_mut().get_mut::<MotionRequest>(id).unwrap().crouch = true;
    app.update();
    let low = app
        .world_mut()
        .spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(4., 0.2, 4.)),
            Transform::from_xyz(0., 1.5, 0.),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    app.world_mut().get_mut::<MotionRequest>(id).unwrap().crouch = false;
    app.update();
    let status = app.world().get::<GroundContact>(id).unwrap();
    assert!(status.crouched && status.ceiling);
    app.world_mut().despawn(low);
    for _ in 0..3 {
        app.update();
    }
    assert!(!app.world().get::<GroundContact>(id).unwrap().crouched);
}

#[test]
fn steps_respect_limits_and_snap_down() {
    for height in [0.15, 0.24, 0.32] {
        let (mut app, id) = on_floor();
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(2., height, 3.)),
            Transform::from_xyz(2., height * 0.5, 0.),
        ));
        for _ in 0..40 {
            app.world_mut()
                .get_mut::<game_core::MotionRequest>(id)
                .unwrap()
                .displacement = Vec2::X * 0.05;
            app.update();
        }
        let pos = app.world().get::<Transform>(id).unwrap().translation;
        if height > 0.25 {
            assert!(pos.x < 1. && pos.y < 0.01, "{pos}");
            continue;
        }
        assert!(
            pos.x > 1.6 && (pos.y - height).abs() < 0.01,
            "{height}: {pos}"
        );
        if height < 0.18 {
            app.world_mut()
                .get_mut::<game_core::MotionRequest>(id)
                .unwrap()
                .displacement = Vec2::X * 1.8;
            app.update();
            assert!(app.world().get::<Transform>(id).unwrap().translation.y < 0.01);
            assert!(
                app.world()
                    .get::<game_core::GroundContact>(id)
                    .unwrap()
                    .normal
                    .is_some()
            );
        }
    }
}

#[test]
fn moving_platform_carries_an_idle_player_and_releases_on_jump() {
    let mut app = simulation();
    ControllerPlugin.build(&mut app);
    let platform = app
        .world_mut()
        .spawn((
            BodyKind::Static,
            MovingPlatform(Vec3::X * 2.),
            BoxSize(Vec3::new(8., 1., 8.)),
            Transform::from_xyz(0., -0.5, 0.),
        ))
        .id();
    let player = app
        .world_mut()
        .spawn((game_core::Player, Transform::default()))
        .id();
    for _ in 0..62 {
        app.update();
    }
    let x = app.world().get::<Transform>(player).unwrap().translation.x;
    let base = app
        .world()
        .get::<Transform>(platform)
        .unwrap()
        .translation
        .x;
    assert!(x > 1.8 && (x - base).abs() < 0.1, "{x} vs {base}");
    app.world_mut()
        .get_mut::<game_core::MotionRequest>(player)
        .unwrap()
        .jump_speed = 5.;
    for _ in 0..12 {
        app.update();
    }
    assert!(app.world().get::<Transform>(player).unwrap().translation.x < x + 0.1);
}

#[test]
fn steep_incline_is_not_valid_support() {
    let mut app = simulation();
    ControllerPlugin.build(&mut app);
    let tilt = Quat::from_rotation_z(60_f32.to_radians());
    let normal = tilt * Vec3::Y;
    app.world_mut().spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(20., 1., 20.)),
        Transform::from_translation(-normal * 0.5).with_rotation(tilt),
    ));
    let player = app
        .world_mut()
        .spawn((game_core::Player, Transform::from_xyz(0., 0.4, 0.)))
        .id();
    for _ in 0..24 {
        if let Some(mut r) = app.world_mut().get_mut::<game_core::MotionRequest>(player) {
            r.displacement = Vec2::NEG_X * 0.04;
        }
        app.update();
        assert!(
            app.world()
                .get::<game_core::GroundContact>(player)
                .unwrap()
                .normal
                .is_none()
        );
    }
    assert!(app.world().get::<Transform>(player).unwrap().translation.y <= 0.4);
}
