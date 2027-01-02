//! The menu on its own, without a window.
use super::*;

#[test]
fn portal_route_is_consumed_once() {
    use bevy::state::app::StatesPlugin;
    for (flag, expected) in [
        ("--singleplayer", StartMode::Singleplayer),
        ("--host", StartMode::Host),
        ("--join", StartMode::Join),
    ] {
        assert_eq!(StartMode::parse([flag.into()].into_iter()), Ok(expected));
    }
    assert!(StartMode::parse(["--join".into(), "--host".into()].into_iter()).is_err());
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_state::<Phase>()
        .init_resource::<Selection>()
        .insert_resource(StartMode::Join)
        .add_systems(Update, enter_start_mode);
    app.update();
    assert!(app.world().resource::<Selection>().screen == Screen::Join);
    assert_eq!(*app.world().resource::<StartMode>(), StartMode::Menu);
    app.world_mut().resource_mut::<Selection>().back();
    app.update();
    assert!(app.world().resource::<Selection>().screen == Screen::Main);
}

#[test]
fn menu_routes_and_recreates_one_player() {
    use bevy::state::app::StatesPlugin;
    use game_core::{Player, read_ron};
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Actions>()
        .insert_resource(read_ron::<game_world::Area>("../../content/areas/winter.ron").unwrap())
        .add_plugins((
            game_world::WorldPlugin,
            game_app::actors::SandboxPlayerPlugin,
            game_player::PlayerPlugin::load("../../config/movement.ron").unwrap(),
            MenuPlugin,
        ));
    let tap = |app: &mut App, key| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    };
    let players = |app: &mut App| {
        let w = app.world_mut();
        w.query_filtered::<Entity, With<Player>>().iter(w).count()
    };
    app.update();
    app.world_mut().resource_mut::<Selection>().connectivity = Connectivity::DirectOnly;
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::Enter);
    assert!(app.world().resource::<Selection>().screen == Screen::Host);
    assert!(app.world().resource::<Selection>().session.is_some());
    assert_eq!(players(&mut app), 0);
    tap(&mut app, KeyCode::Escape);
    assert!(app.world().resource::<Selection>().session.is_none());
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::Enter);
    assert!(app.world().resource::<Selection>().screen == Screen::Join);
    app.world_mut()
        .resource_mut::<Selection>()
        .join_code("invalid");
    assert!(
        app.world()
            .resource::<Selection>()
            .notice
            .contains("Invalid")
    );
    assert_eq!(players(&mut app), 0);
    for _ in 0..2 {
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(players(&mut app), 1);
        // Esc only asks. Esc again or Enter goes back to the game.
        for resume in [KeyCode::Escape, KeyCode::Enter] {
            tap(&mut app, KeyCode::Escape);
            assert!(app.world().resource::<Pause>().open());
            assert_eq!(players(&mut app), 1);
            tap(&mut app, resume);
            assert!(!app.world().resource::<Pause>().open());
            assert_eq!(players(&mut app), 1);
        }
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert!(!app.world().resource::<Pause>().open());
        assert_eq!(players(&mut app), 0);
    }
    tap(&mut app, KeyCode::ArrowUp);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn settings_change_the_size_and_the_next_key_goes_to_the_chosen_control() {
    use bevy::state::app::StatesPlugin;
    use game_app::controls::Control;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Actions>()
        .init_resource::<RideActions>()
        .add_plugins(MenuPlugin);
    let mut window = Window::default();
    window.resolution.set(1920., 1080.);
    app.world_mut().spawn((window, bevy::window::PrimaryWindow));
    app.update();
    let tap = |app: &mut App, keys: &[KeyCode]| {
        for &key in keys {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.update();
        }
    };
    let shown = |app: &mut App| {
        let world = app.world_mut();
        let mut lines = world.query::<(&Choice, &Node, &Children)>();
        let lines: Vec<_> = lines
            .iter(world)
            .filter(|(_, node, _)| node.display == Display::Flex)
            .map(|(_, _, children)| world.get::<Text>(children[0]).unwrap().0.clone())
            .collect();
        lines
    };
    use KeyCode::*;
    assert_eq!(shown(&mut app), lobby::OPTIONS);
    tap(&mut app, &[ArrowDown, ArrowDown, ArrowDown, Enter]);
    assert!(app.world().resource::<Selection>().screen == Screen::Settings);
    assert_eq!(shown(&mut app).len(), Line::count(Screen::Settings));
    tap(&mut app, &[ArrowDown, ArrowDown, ArrowDown, Enter]);
    assert_eq!(app.world().resource::<UiScale>().0, 1.25);
    assert!(shown(&mut app)[3].ends_with("125 %"));
    tap(&mut app, &[ArrowDown, ArrowDown, ArrowDown, Enter]);
    assert!(app.world().resource::<Selection>().screen == Screen::Keys);
    assert_eq!(shown(&mut app).len(), Line::COUNT);
    // Arrows and Enter are ordinary keys while a control waits for one.
    tap(&mut app, &[Enter, ArrowUp]);
    let keys = |app: &App, control| {
        let bindings = app.world().resource::<Bindings>();
        bindings.keys(control).to_vec()
    };
    assert_eq!(keys(&app, Control::Forward), [ArrowUp]);
    assert!(shown(&mut app)[0].ends_with("Up arrow"));
    tap(&mut app, &[Enter, Enter]);
    assert_eq!(keys(&app, Control::Forward), [ArrowUp]);
    let notice = app.world().resource::<Selection>().notice.clone();
    assert!(notice.contains("fixed use"), "{notice}");
    // Esc first cancels the choice and then leaves the screen. Back does the same.
    tap(&mut app, &[Enter, Escape]);
    assert!(app.world().resource::<Selection>().screen == Screen::Keys);
    tap(&mut app, &[Escape]);
    assert!(app.world().resource::<Selection>().screen == Screen::Settings);
    tap(&mut app, &[Escape]);
    assert_eq!(shown(&mut app), lobby::OPTIONS);
    tap(
        &mut app,
        &[
            ArrowUp, ArrowUp, Enter, ArrowUp, ArrowUp, Enter, ArrowUp, ArrowUp, Enter,
        ],
    );
    assert_eq!(keys(&app, Control::Forward), [KeyW]);
    tap(&mut app, &[ArrowDown, Enter, ArrowUp, Enter]);
    assert!(app.world().resource::<Selection>().screen == Screen::Main);
    assert_eq!(app.should_exit(), None);
}

#[test]
fn no_input_reaches_the_game_behind_the_question() {
    use bevy::state::app::StatesPlugin;
    #[derive(Resource, Default)]
    struct Presses(u32);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Actions>()
        .init_resource::<RideActions>()
        .init_resource::<Presses>()
        .add_plugins(MenuPlugin)
        .add_systems(
            PreUpdate,
            (|mut actions: ResMut<Actions>| actions.drive = 1.).in_set(ReadActions),
        )
        .add_systems(
            Update,
            |keys: Res<ButtonInput<KeyCode>>,
             mouse: Res<ButtonInput<MouseButton>>,
             mut presses: ResMut<Presses>| {
                presses.0 += keys.get_just_pressed().len() as u32;
                presses.0 += mouse.get_just_pressed().len() as u32;
            },
        );
    app.world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Sandbox);
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Actions>().drive, 1.);
    // A held key repeats, which must not answer the question.
    for _ in 0..3 {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(app.world().resource::<Pause>().open());
    }
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyF);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert_eq!(app.world().resource::<Presses>().0, 0);
    assert_eq!(app.world().resource::<Actions>().drive, 0.);
    // The third choice closes the game.
    for key in [KeyCode::ArrowUp, KeyCode::Enter] {
        assert_eq!(app.should_exit(), None);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
    }
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn host_guest_and_solo_get_their_own_question() {
    let net = |authoritative| NetworkPlay {
        local_id: 1,
        authoritative,
    };
    let middle = |net: Option<&NetworkPlay>| pause::question(net).1[1];
    assert_eq!(middle(None), "Main Menu");
    assert_eq!(middle(Some(&net(true))), "End Game");
    assert_eq!(middle(Some(&net(false))), "Disconnect");
}

#[test]
fn menu_sessions_authenticate_and_back_disconnects() {
    use std::{
        thread,
        time::{Duration, Instant},
    };
    let wait = |selection: &Selection, expected: fn(NetworkState) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let state = selection.session.as_ref().unwrap().state();
            if expected(state) {
                break;
            }
            assert!(
                Instant::now() < deadline && !matches!(state, NetworkState::Failed(_)),
                "{state:?}"
            );
            thread::sleep(Duration::from_millis(20));
        }
    };
    let mut host = Selection {
        connectivity: Connectivity::DirectOnly,
        ..default()
    };
    host.host();
    wait(&host, |state| matches!(state, NetworkState::Hosting { .. }));
    let code = host.session.as_ref().unwrap().invite_code().unwrap();
    let mut guest = Selection {
        connectivity: Connectivity::DirectOnly,
        ..default()
    };
    guest.show(Screen::Join);
    guest.join_code(&code);
    wait(&host, |state| {
        matches!(state, NetworkState::HostConnected(_))
    });
    wait(&guest, |state| {
        matches!(state, NetworkState::GuestConnected(_))
    });
    assert!(guest.status().contains("Connected"));
    host.back();
    wait(&guest, |state| state == NetworkState::Disconnected);
    guest.back();
    assert!(guest.session.is_none());
}
