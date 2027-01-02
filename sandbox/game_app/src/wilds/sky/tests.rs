use super::*;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

#[test]
fn weather_preserves_clear_sky_and_blends_visibility() {
    let phase = DAY / 2;
    let baseline = SkyFrame::at(phase);
    let mut frame = SkyFrame::at(phase);
    frame.apply_weather(Vec4::X);
    assert_eq!(frame.haze, baseline.haze);
    assert!((frame.visibility - baseline.visibility).abs() < 0.001);
    frame.apply_weather(Vec4::W);
    assert!((frame.visibility - 115.).abs() < 0.001);

    frame = SkyFrame::at(phase);
    frame.apply_weather((Vec4::W + Vec4::Z) / 2.);
    assert!((24. ..115.).contains(&frame.visibility));
    frame = SkyFrame::at(phase);
    frame.apply_weather(Vec4::Z);
    assert!((frame.visibility - 24.).abs() < 0.001);
    assert!(frame.environment().sun_lux < baseline.environment().sun_lux / 3.);
}

#[test]
fn exact_phase_lengths_and_celestial_arcs() {
    let second = Duration::from_secs(1);
    assert!(SkyFrame::at(Duration::ZERO).sun.abs_diff_eq(Vec3::X, 1e-6));
    assert!(SkyFrame::at(DAY - second).sun.y > 0.);
    assert!(SkyFrame::at(DAY).sun.abs_diff_eq(Vec3::NEG_X, 1e-6));
    assert!(SkyFrame::at(DAY + second).moon.y > 0.);
    assert!(SkyFrame::at(DAY + NIGHT - second).moon.y > 0.);
    assert!(SkyFrame::at(DAY + NIGHT).sun.abs_diff_eq(Vec3::X, 1e-6));

    let morning = SkyFrame::at(DAY / 4);
    let afternoon = SkyFrame::at(DAY * 3 / 4);
    let evening = SkyFrame::at(DAY + NIGHT / 4);
    let late_night = SkyFrame::at(DAY + NIGHT * 3 / 4);
    assert!(morning.sun.x > 0. && afternoon.sun.x < 0.);
    assert!(evening.moon.x > 0. && late_night.moon.x < 0.);
    assert!(SkyFrame::at(DAY / 2).sun.y > morning.sun.y);
    assert!(SkyFrame::at(DAY + NIGHT / 2).moon.y > evening.moon.y);
}

#[test]
fn lighting_fades_across_dawn_and_dusk() {
    let noon = SkyFrame::at(DAY / 2);
    let midnight = SkyFrame::at(DAY + NIGHT / 2);
    assert_eq!(noon.daylight, 1.);
    assert_eq!(midnight.daylight, 0.);
    let day = noon.environment();
    let night = midnight.environment();
    assert!(day.sun_lux > night.sun_lux && night.sun_lux > 0.);
    assert!(day.ambient_brightness > night.ambient_brightness);
    assert!(day.sun.forward().as_vec3().abs_diff_eq(-noon.sun, 1e-6));
    assert!(
        night
            .sun
            .forward()
            .as_vec3()
            .abs_diff_eq(-midnight.moon, 1e-6)
    );
    let step = Duration::from_millis(100);
    for boundary in [DAY, DAY + NIGHT] {
        let before = SkyFrame::at(boundary - step);
        let after = SkyFrame::at(boundary + step);
        assert!(before.haze.abs_diff_eq(after.haze, 0.002));
        assert!(before.environment().sun_lux < 0.1);
        assert!(after.environment().sun_lux < 0.1);
    }
}

#[test]
fn clock_hours_and_network_samples_respect_cycle_boundaries() {
    assert_eq!(hour_phase(6), Some(Duration::ZERO));
    assert_eq!(hour_phase(12), Some(DAY / 2));
    assert_eq!(hour_phase(15), Some(DAY * 3 / 4));
    assert_eq!(hour_phase(18), Some(DAY));
    assert_eq!(hour_phase(0), Some(DAY + NIGHT / 2));
    assert_eq!(hour_phase(23), Some(DAY + NIGHT * 5 / 12));
    assert_eq!(hour_phase(24), None);

    let now = Duration::from_secs(31);
    let mut clock = SkyClock {
        anchor: now,
        phase: DAY,
        networked: true,
        revision: 0,
    };
    clock.receive(now, &[1, 2]);
    clock.receive(now, &(CYCLE.as_millis() as u32).to_le_bytes());
    assert_eq!(clock.elapsed(now), DAY);
    let after_wrap = now + NIGHT + Duration::from_millis(17);
    assert_eq!(clock.sample(after_wrap), 17_u32.to_le_bytes());
    clock.receive(after_wrap, &17_u32.to_le_bytes());
    assert_eq!(clock.elapsed(after_wrap), Duration::from_millis(17));
}

#[test]
fn local_clock_starts_on_entry_and_resets_on_reentry() {
    let step = Duration::from_millis(100);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(step))
        .init_state::<Phase>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>();
    install(&mut app);
    app.update();
    assert!(!app.world().contains_resource::<SkyClock>());

    for _ in 0..2 {
        app.world_mut()
            .resource_mut::<NextState<Phase>>()
            .set(Phase::Sandbox);
        app.update();
        assert_eq!(elapsed(app.world()), Duration::ZERO);
        app.update();
        assert_eq!(elapsed(app.world()), step);
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.update();
        assert_eq!(elapsed(app.world()), step);
        #[cfg(feature = "debug-tools")]
        {
            assert!(request_hour(app.world_mut(), 0).unwrap());
            assert!(request_hour(app.world_mut(), 24).is_err());
            app.update();
            assert_eq!(elapsed(app.world()), DAY + NIGHT / 2);
        }
        app.world_mut().resource_mut::<Time<Virtual>>().unpause();
        app.world_mut()
            .resource_mut::<NextState<Phase>>()
            .set(Phase::Menu);
        app.update();
        assert!(!app.world().contains_resource::<SkyClock>());
    }
}

#[cfg(feature = "debug-tools")]
#[test]
#[ignore = "requires a desktop GPU"]
fn cycle_desktop_probe() {
    use bevy::{
        input::{
            ButtonState,
            keyboard::{Key, KeyboardInput},
        },
        render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    };
    use game_app::debug_input::DebugControls;
    use game_core::MainCamera;

    #[derive(Resource, Default)]
    struct MoonCapture(bool);

    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    app.init_resource::<MoonCapture>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 60.,
    )));
    app.add_systems(
        PreUpdate,
        (|mut tick: Local<u32>,
          mut keys: ResMut<ButtonInput<KeyCode>>,
          mut debug: ResMut<DebugControls>,
          mut keyboard: MessageWriter<KeyboardInput>,
          window: Single<Entity, With<Window>>,
          mut camera: Single<(Entity, &mut Transform), With<Camera3d>>,
          mut commands: Commands| {
            *tick += 1;
            match *tick {
                7 => keys.press(KeyCode::Enter),
                8 => keys.release(KeyCode::Enter),
                70 | 100 => keys.press(KeyCode::KeyC),
                71 | 101 => keys.release(KeyCode::KeyC),
                132 => {
                    commands.entity(camera.0).remove::<MainCamera>();
                }
                135 | 165 | 195 => {
                    let hour = match *tick {
                        135 => 8,
                        165 => 17,
                        _ => 20,
                    };
                    debug.console = true;
                    debug.line = format!("time set {hour}");
                    keyboard.write(KeyboardInput {
                        key_code: KeyCode::Enter,
                        logical_key: Key::Enter,
                        state: ButtonState::Pressed,
                        text: None,
                        repeat: false,
                        window: *window,
                    });
                    let time = hour_phase(hour).unwrap();
                    let frame = SkyFrame::at(time);
                    let direction = if time < DAY { frame.sun } else { frame.moon };
                    camera.1.translation.y = 25.;
                    camera
                        .1
                        .look_to(Vec3::new(direction.x, 0.02, direction.z), Vec3::Y);
                }
                136 | 166 | 196 => debug.console = false,
                _ => {}
            }
        })
        .after(bevy::input::InputSystems)
        .before(game_core::ReadActions),
    );
    app.add_systems(
        Last,
        |mut tick: Local<u32>,
         sky: Query<&GlobalTransform, With<Sky>>,
         camera: Single<&GlobalTransform, With<Camera3d>>,
         clock: Option<Res<SkyClock>>,
         game: Res<Time<Virtual>>,
         moon: Res<MoonCapture>,
         mut commands: Commands,
         mut exit: MessageWriter<AppExit>| {
            *tick += 1;
            let label = match *tick {
                60 => "default",
                90 => "overview",
                125 => "close",
                155 => "sun",
                185 => "dusk",
                215 => "moon",
                235 => {
                    assert!(moon.0, "the rendered moon was not captured");
                    exit.write(AppExit::Success);
                    return;
                }
                _ => return,
            };
            let expected_hour = match label {
                "sun" => 8,
                "dusk" => 17,
                "moon" => 20,
                _ => 6,
            };
            assert!(
                clock
                    .unwrap()
                    .elapsed(game.elapsed())
                    .abs_diff(hour_phase(expected_hour).unwrap())
                    < Duration::from_secs(3)
            );
            assert_eq!(sky.single().unwrap().translation(), camera.translation());
            let mut capture = commands.spawn(Screenshot::primary_window());
            capture.observe(save_to_disk(format!("target/sky-{label}.png")));
            if label == "moon" {
                capture.observe(
                    |capture: On<ScreenshotCaptured>, mut moon: ResMut<MoonCapture>| {
                        let (w, h) = (capture.width(), capture.height());
                        // The camera is aimed just below the moon. A clear-color-only
                        // sky (including a failed shader) never has a bright disc here.
                        moon.0 = (h / 8..h / 2).any(|y| {
                            (7 * w / 16..9 * w / 16)
                                .any(|x| capture.get_color_at(x, y).unwrap().to_linear().red > 0.55)
                        });
                    },
                );
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}

#[test]
fn the_hour_matches_the_hour_command() {
    for hour in 0..24 {
        let phase = hour_phase(hour).unwrap();
        for day in [0, 3] {
            let read = clock::hour_of(phase + CYCLE * day);
            assert!((read - f32::from(hour)).abs() < 0.001, "{hour} {read}");
        }
    }
}
