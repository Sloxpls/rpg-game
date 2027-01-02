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
        tap(&mut app, KeyCode::Escape);
        assert_eq!(players(&mut app), 0);
    }
    tap(&mut app, KeyCode::ArrowUp);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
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
