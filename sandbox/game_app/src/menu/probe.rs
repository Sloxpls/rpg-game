//! Real windows: pointer input in the menu and a host and a guest on a local connection.
use super::*;

pub(crate) fn add_pointer_test(app: &mut App) {
    app.world_mut().resource_mut::<Selection>().connectivity = Connectivity::DirectOnly;
    app.add_systems(
        PreUpdate,
        drive_pointer
            .after(bevy::input::InputSystems)
            .before(bevy::ui::UiSystems::Focus),
    );
}

/// Shows a screen of the menu without choosing it, by its place among the choices.
pub(crate) fn show_screen(world: &mut World, index: usize) {
    let screen = [
        Screen::Main,
        Screen::Host,
        Screen::Join,
        Screen::Settings,
        Screen::Keys,
    ][index];
    world.resource_mut::<Selection>().show(screen);
}

fn drive_pointer(
    mut frame: Local<u32>,
    window: Single<&mut Window>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    buttons: Query<(&Choice, &bevy::ui::UiGlobalTransform)>,
    selection: Res<Selection>,
    mut commands: Commands,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    *frame += 1;
    match *frame {
        10 | 20 | 30 => {
            let index = match *frame {
                10 => 1,
                20 => 2,
                _ => 0,
            };
            let (_, transform) = buttons
                .iter()
                .find(|(choice, _)| choice.0 == index)
                .unwrap();
            // Feed UI hit testing without requesting a desktop cursor warp from winit.
            window
                .into_inner()
                .bypass_change_detection()
                .set_physical_cursor_position(Some(transform.translation.as_dvec2()));
            mouse.press(MouseButton::Left);
        }
        11 | 21 | 31 => {
            mouse.release(MouseButton::Left);
        }
        18 | 28 => keys.press(KeyCode::Escape),
        19 | 29 => keys.release(KeyCode::Escape),
        8 | 15 | 25 => {
            assert!(
                selection.screen
                    == match *frame {
                        15 => Screen::Host,
                        25 => Screen::Join,
                        _ => Screen::Main,
                    },
                "{}",
                selection.status()
            );
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/menu-{}.png", *frame)));
        }
        _ => {}
    }
}

#[test]
#[ignore = "requires desktop GPU and workspace working directory"]
fn multiplayer_window() {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use game_core::Player;
    use game_network::PlayerInput;
    use game_player::RemotePlayer;
    use std::time::{Duration, Instant};

    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    app.world_mut().resource_mut::<Selection>().connectivity = Connectivity::DirectOnly;
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_secs_f64(1. / 60.),
    ));
    #[derive(Resource, Default)]
    struct Smoke {
        frame: u32,
        guest: Option<NetworkSession>,
        lobby_frame: Option<u32>,
        world_frame: Option<u32>,
        started: Option<Instant>,
        /// The machine as the guest drives it.
        vehicle: Option<game_network::DrivenVehicle>,
    }
    app.init_resource::<Smoke>();
    app.add_systems(
        PreUpdate,
        (|mut smoke: ResMut<Smoke>, mut keys: ResMut<ButtonInput<KeyCode>>| {
            smoke.frame += 1;
            let frame = smoke.frame;
            match frame {
                4 => keys.press(KeyCode::ArrowDown),
                5 => keys.release(KeyCode::ArrowDown),
                7 => keys.press(KeyCode::Enter),
                8 => keys.release(KeyCode::Enter),
                _ => {}
            }
            if let Some(at) = smoke.lobby_frame {
                match frame - at {
                    5 => keys.press(KeyCode::ArrowDown),
                    6 => keys.release(KeyCode::ArrowDown),
                    8 => keys.press(KeyCode::Enter),
                    9 => keys.release(KeyCode::Enter),
                    _ => {}
                }
            }
        })
        .after(bevy::input::InputSystems)
        .before(ReadActions),
    );
    app.add_systems(
        Last,
        |mut smoke: ResMut<Smoke>,
         selection: Res<Selection>,
         phase: Res<State<Phase>>,
         players: Query<(&Transform, Has<RemotePlayer>), With<Player>>,
         mode: Option<Res<NetworkPlay>>,
         mut commands: Commands,
         mut exit: MessageWriter<AppExit>| {
            let frame = smoke.frame;
            let started = *smoke.started.get_or_insert_with(Instant::now);
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "multiplayer desktop smoke timed out"
            );
            if let Some(session) = &selection.session {
                if smoke.guest.is_none()
                    && let Ok(code) = session.invite_code()
                {
                    smoke.guest = Some(
                        NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap(),
                    );
                }
                if session.lobby().players.len() == 2
                    && *phase.get() == Phase::Menu
                    && smoke.lobby_frame.is_none()
                {
                    smoke.lobby_frame = Some(frame);
                }
            }
            if smoke.lobby_frame.is_some_and(|at| frame - at == 3) {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("target/multiplayer-lobby.png"));
            }
            if mode.is_some() && players.iter().count() == 2 {
                let at = *smoke.world_frame.get_or_insert(frame);
                let age = frame - at;
                let Smoke { guest, vehicle, .. } = &mut *smoke;
                if let Some(guest) = guest {
                    // A bare session stands in for the guest's game and drives its machine.
                    if vehicle.is_none() {
                        let id = guest.lobby().local_id;
                        *vehicle = guest
                            .world_snapshot()
                            .vehicles
                            .iter()
                            .find(|state| state.driver == Some(id))
                            .map(|state| state.vehicle);
                    }
                    if let Some(vehicle) = vehicle {
                        vehicle.pose.time += 1. / 60.;
                        if vehicle.pose.position[2] > -4. {
                            vehicle.pose.position[2] -= 0.1;
                        }
                    }
                    guest.set_input(PlayerInput {
                        vehicle: *vehicle,
                        ..default()
                    });
                }
                if age == 90 {
                    let (p, _) = players.iter().find(|(_, remote)| *remote).unwrap();
                    assert!(p.translation.z < -3., "{:?}", p.translation);
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk("target/multiplayer-world.png"));
                }
                if age == 110 {
                    exit.write(AppExit::Success);
                }
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}

#[test]
#[ignore = "requires desktop GPU and workspace working directory"]
fn multiplayer_guest_window() {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use game_app::actors::SessionPlayer;
    use game_core::MainCamera;
    use game_network::{DrivenVehicle, HOST_ID, PlayerPose, VehiclePose, VehicleState};
    use game_player::RemotePlayer;
    use std::{
        thread,
        time::{Duration, Instant},
    };

    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let code = loop {
        if let Ok(code) = host.invite_code() {
            break code;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(20));
    };
    assert!(host.start_game());
    #[derive(Resource)]
    struct Host(NetworkSession);
    let mut app = crate::build_app(false).unwrap();
    app.insert_resource(Host(host)).insert_resource(
        bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1. / 60.)),
    );
    app.world_mut().resource_mut::<Selection>().connectivity = Connectivity::DirectOnly;
    #[derive(Default)]
    struct Smoke {
        frame: u32,
        at: Option<u32>,
        z: f32,
    }
    app.add_systems(
        Last,
        move |mut smoke: Local<Smoke>,
              host: Res<Host>,
              mut selection: ResMut<Selection>,
              mode: Option<Res<NetworkPlay>>,
              players: Query<(&SessionPlayer, &Transform, Has<RemotePlayer>)>,
              cameras: Query<&Transform, With<MainCamera>>,
              mut commands: Commands,
              mut exit: MessageWriter<AppExit>| {
            smoke.frame += 1;
            let frame = smoke.frame;
            assert!(frame < 1800, "guest desktop smoke timed out");
            if frame == 5 {
                selection.show(Screen::Join);
                selection.join_code(&code);
            }
            let lobby = host.0.lobby();
            if lobby.players.len() == 2 {
                let guest_id = lobby.players[1];
                // The full Bevy host controller is covered by the two-app test.
                // Here the real transport drives intentionally changing authoritative poses.
                if let Some(at) = smoke.at
                    && frame - at < 50
                {
                    smoke.z -= 0.045;
                }
                // The host rides beside the walking guest.
                let riding = [-1.5, 0., -3. + smoke.z * 2.];
                host.0.set_vehicles(vec![VehicleState {
                    vehicle: DrivenVehicle {
                        id: 1,
                        claim: 1,
                        pose: VehiclePose {
                            time: f64::from(frame) / 60.,
                            position: riding,
                            rotation: [0., 0., 0., 1.],
                            steer: 0.3,
                            reverse: false,
                            grounded: true,
                        },
                    },
                    driver: Some(HOST_ID),
                }]);
                host.0.set_poses(vec![
                    PlayerPose {
                        id: HOST_ID,
                        position: riding,
                        rotation: [0., 0., 0., 1.],
                        crouched: false,
                    },
                    PlayerPose {
                        id: guest_id,
                        position: [2., 0., smoke.z],
                        rotation: [0., 0., 0., 1.],
                        crouched: false,
                    },
                ]);
            }
            if mode.is_some() && players.iter().count() == 2 {
                let at = *smoke.at.get_or_insert(frame);
                if frame - at == 100 {
                    let (_, local, _) = players.iter().find(|(_, _, remote)| !*remote).unwrap();
                    assert!(local.translation.z < -1.5, "{:?}", local.translation);
                    let (_, host, _) = players.iter().find(|(_, _, remote)| *remote).unwrap();
                    assert!(host.translation.z < -5., "{:?}", host.translation);
                    let camera = cameras.single().unwrap();
                    assert!(
                        camera.forward().dot(
                            (local.translation + Vec3::Y * 1.8 - camera.translation).normalize()
                        ) > 0.98
                    );
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk("target/multiplayer-guest.png"));
                }
                if frame - at == 120 {
                    exit.write(AppExit::Success);
                }
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}

#[test]
#[ignore = "requires desktop GPU and workspace working directory"]
fn pause_window() {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    let drive = |mut frame: Local<u32>,
                 mut window: Single<&mut Window>,
                 mut keys: ResMut<ButtonInput<KeyCode>>,
                 mut mouse: ResMut<ButtonInput<MouseButton>>,
                 pause: Res<Pause>,
                 buttons: Query<(&Choice, &bevy::ui::UiGlobalTransform)>,
                 mut commands: Commands,
                 mut exit: MessageWriter<AppExit>| {
        *frame += 1;
        let mut shot = |name: &str| {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/pause-{name}.png")));
        };
        match *frame {
            7 => keys.press(KeyCode::Enter),
            8 => keys.release(KeyCode::Enter),
            90 | 130 => {
                assert!(!pause.open());
                keys.press(KeyCode::Escape);
            }
            91 | 131 => keys.release(KeyCode::Escape),
            // The cursor is released in the middle, and a click there only resumes.
            95 => {
                let middle = window.physical_size().as_dvec2() / 2.;
                window
                    .bypass_change_detection()
                    .set_physical_cursor_position(Some(middle));
            }
            110 => shot("resume"),
            115 => {
                assert!(pause.open());
                mouse.press(MouseButton::Left);
            }
            116 => mouse.release(MouseButton::Left),
            120 => assert!(!pause.open()),
            125 => shot("closed"),
            135 => {
                let (_, at) = buttons.iter().find(|(choice, _)| choice.0 == 1).unwrap();
                let at = at.translation.as_dvec2();
                window
                    .bypass_change_detection()
                    .set_physical_cursor_position(Some(at));
            }
            145 => shot("leave"),
            150 => mouse.press(MouseButton::Left),
            151 => mouse.release(MouseButton::Left),
            170 => shot("menu"),
            200 => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
    };
    app.add_systems(
        PreUpdate,
        drive
            .after(bevy::input::InputSystems)
            .before(bevy::ui::UiSystems::Focus)
            .before(pause::control),
    )
    .add_systems(Last, |mut frame: Local<u32>, phase: Res<State<Phase>>| {
        *frame += 1;
        match *frame {
            90..=149 => assert_eq!(*phase.get(), Phase::Sandbox),
            160.. => assert_eq!(*phase.get(), Phase::Menu),
            _ => {}
        }
    });
    assert_eq!(app.run(), AppExit::Success);
}

#[test]
#[ignore = "requires desktop GPU and workspace working directory"]
fn settings_window() {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    let drive = |mut frame: Local<u32>,
                 mut window: Single<&mut Window>,
                 mut mouse: ResMut<ButtonInput<MouseButton>>,
                 mut keys: ResMut<ButtonInput<KeyCode>>,
                 scale: Res<UiScale>,
                 selection: Res<Selection>,
                 buttons: Query<(
        &Choice,
        &bevy::ui::UiGlobalTransform,
        &bevy::ui::ComputedNode,
    )>,
                 texts: Query<(&view::MenuText, &Text, &bevy::ui::ComputedNode)>,
                 mut commands: Commands,
                 mut exit: MessageWriter<AppExit>| {
        *frame += 1;
        // Settings, the size twice, graphics, field of view, keys and then the one for riding.
        for (at, line) in [
            (10, 3),
            (20, 3),
            (30, 3),
            (40, 0),
            (44, 5),
            (50, 6),
            (60, 8),
        ] {
            if *frame == at {
                let (_, place, _) = buttons.iter().find(|(c, ..)| c.0 == line).unwrap();
                window
                    .bypass_change_detection()
                    .set_physical_cursor_position(Some(place.translation.as_dvec2()));
                mouse.press(MouseButton::Left);
            } else if *frame == at + 1 {
                mouse.release(MouseButton::Left);
            }
        }
        match *frame {
            18 | 38 | 78 => {
                let keys = *frame == 78;
                assert!(selection.screen == if keys { Screen::Keys } else { Screen::Settings });
                assert_eq!(scale.0, if *frame == 18 { 1. } else { 1.125 });
                // Every line lies inside the window, also at the largest size.
                let height = window.physical_height() as f32;
                let lines = buttons.iter().filter(|(.., node)| node.size().y > 0.);
                let mut count = 0;
                for (_, place, node) in lines {
                    count += 1;
                    let (middle, half) = (place.translation.y, node.size().y / 2.);
                    assert!(middle - half > 60. && middle + half < height - 30.);
                }
                assert_eq!(count, Line::count(selection.screen));
                for (role, text, node) in &texts {
                    // Wrapped text would be twice as high.
                    let one_line = node.size().y < 25. * scale.0;
                    let button = matches!(role, view::MenuText::Button(_));
                    assert!(one_line || !button, "wraps: {}", text.0);
                }
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("target/settings-{}.png", *frame)));
            }
            48 => {
                use game_rendering::{Preset, Quality};
                commands.queue(|world: &mut World| {
                    let quality = world.resource::<Quality>();
                    assert_eq!(Preset::of(quality), Some(Preset::Ultra));
                    let mut lenses =
                        world.query_filtered::<&Projection, With<game_core::MainCamera>>();
                    let Projection::Perspective(lens) = lenses.single(world).unwrap() else {
                        panic!("the scene needs a perspective");
                    };
                    assert!((lens.fov.to_degrees() - 70.).abs() < 0.01);
                });
            }
            70 => keys.press(KeyCode::KeyT),
            71 => keys.release(KeyCode::KeyT),
            95 => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
    };
    app.add_systems(
        PreUpdate,
        drive
            .after(bevy::input::InputSystems)
            .before(bevy::ui::UiSystems::Focus),
    );
    assert_eq!(app.run(), AppExit::Success);
}
