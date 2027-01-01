use bevy::{
    clipboard::Clipboard,
    prelude::*,
    text::FontSize,
    ui::{FocusPolicy, RelativeCursorPosition},
};
use game_app::actors::NetworkPlay;
use game_core::{Actions, ReadActions};
use game_network::{Connectivity, NetworkSession, NetworkState, PathKind, SessionProtocol};
use game_player::RideActions;
use game_sessions::StartMode;
use game_world::Phase;

/// Winter Valley's session format. Change the version when older builds can no longer join.
const PROTOCOL: SessionProtocol = SessionProtocol::new("rpg-game/session/12");

pub(super) struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_state(Phase::Menu)
            .add_plugins(crate::audio_controls::AudioControlsPlugin)
            .init_resource::<Selection>()
            .insert_resource(StartMode::Menu)
            .init_resource::<Clipboard>()
            .configure_sets(PreUpdate, ReadActions.run_if(not(in_state(Phase::Menu))))
            .add_systems(
                OnEnter(Phase::Menu),
                (open, reset, enter_start_mode).chain(),
            )
            .add_plugins(crate::multiplayer::MultiplayerPlugin)
            .add_systems(
                PreUpdate,
                leave_game
                    .after(bevy::input::InputSystems)
                    .before(ReadActions)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(Update, navigate.run_if(in_state(Phase::Menu)));
    }
}

fn enter_start_mode(
    mut start: ResMut<StartMode>,
    mut selection: ResMut<Selection>,
    mut next: ResMut<NextState<Phase>>,
) {
    match std::mem::replace(&mut *start, StartMode::Menu) {
        StartMode::Menu => {}
        StartMode::Singleplayer => next.set(Phase::Sandbox),
        StartMode::Host => selection.host(),
        StartMode::Join => selection.show(Screen::Join),
    }
}

fn leave_game(
    inventory: Option<Res<crate::gear::Panel>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<Phase>>,
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    #[cfg(feature = "debug-tools")]
    if debug.is_some_and(|d| d.console) {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && !inventory.is_some_and(|p| p.open) {
        next.set(Phase::Menu);
    }
}

fn reset(
    mut selection: ResMut<Selection>,
    mut actions: ResMut<Actions>,
    mut ride_actions: ResMut<RideActions>,
    mut clock: ResMut<Time<Virtual>>,
    #[cfg(feature = "debug-tools")] debug: Option<ResMut<game_app::debug_input::DebugControls>>,
) {
    let disconnected = selection.session.as_ref().is_some_and(|s| {
        matches!(
            s.state(),
            NetworkState::Disconnected | NetworkState::Failed(_)
        )
    });
    selection.back();
    if disconnected {
        selection.notice = "Connection to host closed.".into();
    }
    *actions = default();
    *ride_actions = default();
    clock.unpause();
    #[cfg(feature = "debug-tools")]
    if let Some(mut debug) = debug {
        *debug = default();
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Screen {
    #[default]
    Main,
    Host,
    Join,
}

impl Screen {
    fn options(self) -> &'static [&'static str] {
        match self {
            Self::Main => &OPTIONS,
            Self::Host => &["Copy Invite", "Start Game", "Stop Hosting"],
            Self::Join => &["Paste & Connect", "Back / Disconnect"],
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Main => "Winter Valley",
            Self::Host => "Host Game",
            Self::Join => "Join Game",
        }
    }
}

#[derive(Resource)]
pub(super) struct Selection {
    screen: Screen,
    index: usize,
    hover: Option<usize>,
    notice: String,
    connectivity: Connectivity,
    pub(super) session: Option<NetworkSession>,
    profile: Option<std::path::PathBuf>,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            screen: Screen::Main,
            index: 0,
            hover: None,
            notice: String::new(),
            connectivity: Connectivity::Internet,
            session: None,
            profile: if cfg!(test) {
                None
            } else {
                std::env::var_os("LOCALAPPDATA")
                    .or_else(|| std::env::var_os("HOME"))
                    .map(|dir| std::path::PathBuf::from(dir).join("WinterValley/player.key"))
            },
        }
    }
}

impl Selection {
    fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.index = 0;
        self.hover = None;
        self.notice.clear();
    }

    fn back(&mut self) {
        self.session = None;
        self.show(Screen::Main);
    }

    fn host(&mut self) {
        self.show(Screen::Host);
        match NetworkSession::host(PROTOCOL, self.connectivity) {
            Ok(session) => self.session = Some(session),
            Err(error) => self.notice = error.to_string(),
        }
    }

    fn copy_invite(&mut self, clipboard: &mut Clipboard) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let code = match session.invite_code() {
            Ok(code) => code,
            Err(error) => {
                self.notice = if session.state() == NetworkState::Starting {
                    "Please wait for the invite.".into()
                } else {
                    error.to_string()
                };
                return;
            }
        };
        self.notice = match clipboard.set_text(code) {
            Ok(()) => "Invite copied. Share it privately.".into(),
            Err(_) => "Clipboard unavailable. Try again.".into(),
        };
    }

    fn paste_join(&mut self, clipboard: &mut Clipboard) {
        if self.session.as_ref().is_some_and(|session| {
            matches!(
                session.state(),
                NetworkState::Starting | NetworkState::GuestConnected(_)
            )
        }) {
            self.notice = "Use Back / Disconnect to end this connection.".into();
            return;
        }
        let code = match clipboard.fetch_text().poll_result() {
            Some(Ok(code)) => code,
            _ => {
                self.notice = "Clipboard has no readable text.".into();
                return;
            }
        };
        self.join_code(&code);
    }

    fn join_code(&mut self, code: &str) {
        // A failed previous attempt must not mask a new clipboard error.
        self.session = None;
        let result = match &self.profile {
            Some(path) => {
                NetworkSession::join_with_profile(PROTOCOL, code, self.connectivity, path.clone())
            }
            None if cfg!(test) => NetworkSession::join(PROTOCOL, code, self.connectivity),
            None => Err(game_network::NetworkError::Profile),
        };
        match result {
            Ok(session) => {
                self.session = Some(session);
                self.notice.clear();
            }
            Err(error) => self.notice = error.to_string(),
        }
    }

    fn status(&self) -> String {
        let state = self.session.as_ref().map(NetworkSession::state);
        let message = match (self.screen, state) {
            (Screen::Main, _) => HELP.into(),
            (Screen::Host, Some(NetworkState::Starting)) => "Starting private session. Checking relay connectivity...".into(),
            (Screen::Host, Some(NetworkState::Hosting { relay_ready: true })) => "Share privately. Copy again after the code rotates every 15 minutes.\nSelect Start Game when ready.".into(),
            (Screen::Host, Some(NetworkState::Hosting { relay_ready: false })) => "Hosting (direct addresses only). Relay is unavailable.\nCopy the invitation to test LAN/direct connectivity.".into(),
            (Screen::Host, Some(NetworkState::HostConnected(path))) => if self.session.as_ref().unwrap().lobby().players.len() == 2 { format!("Guest connected ({}). Copy Invite or Start Game.", describe_path(path)) } else { "Guests connected. Copy Invite or Start Game.".into() },
            (Screen::Join, Some(NetworkState::Starting)) => "Connecting to host...".into(),
            (Screen::Join, Some(NetworkState::GuestConnected(path))) => format!("Connected ({}). Waiting for the host to start.", describe_path(path)),
            (_, Some(NetworkState::Disconnected | NetworkState::Stopped)) => "Session closed.".into(),
            (_, Some(NetworkState::Failed(error))) => error.to_string(),
            (Screen::Join, _) => "Copy the host's invitation, then choose Paste & Connect or press Ctrl+V.".into(),
            (Screen::Host, _) => "No active host.".into(),
        };
        let message = if matches!(
            state,
            Some(
                NetworkState::Hosting { .. }
                    | NetworkState::HostConnected(_)
                    | NetworkState::GuestConnected(_)
            )
        ) {
            let lobby = self.session.as_ref().unwrap().lobby();
            let names = lobby
                .players
                .iter()
                .map(|&id| {
                    let name = game_network::player_name(id);
                    if id == lobby.local_id {
                        format!("{name} (you)")
                    } else {
                        name
                    }
                })
                .collect::<Vec<_>>()
                .join("  |  ");
            format!(
                "{message}\nPrivate lobby: {}/{}\n{names}",
                lobby.players.len(),
                game_network::CAPACITY
            )
        } else {
            message
        };
        if self.notice.is_empty() {
            message
        } else {
            format!("{message}\n{}", self.notice)
        }
    }
}

fn describe_path(path: PathKind) -> &'static str {
    match path {
        PathKind::Direct => "direct",
        PathKind::Relay => "relay",
        PathKind::Unknown => "path pending",
    }
}

#[derive(Component)]
struct Choice(usize);
#[derive(Component)]
enum MenuText {
    Heading,
    Button(usize),
    Hint,
}
const OPTIONS: [&str; 4] = ["Singleplayer", "Host Game", "Join Game", "Quit"];
const ICE: Color = Color::srgb(0.55, 0.87, 1.);
const DARK: Color = Color::srgb(0.04, 0.09, 0.16);
const NORMAL: Color = Color::srgb(0.10, 0.19, 0.29);
const HELP: &str = "Select with arrows or mouse. Enter to confirm.";

fn label(value: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextColor(color),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        FocusPolicy::Pass,
    )
}

fn open(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(Phase::Menu),
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(10),
                ..default()
            },
            BackgroundColor(DARK),
        ))
        .with_children(|root| {
            root.spawn(label("R P G    /    W I N T E R", 15., ICE));
            root.spawn((
                MenuText::Heading,
                label("Winter Valley", 42., Color::WHITE),
                Node {
                    margin: UiRect::bottom(px(14)),
                    ..default()
                },
            ));
            for (i, name) in OPTIONS.iter().enumerate() {
                root.spawn((
                    Choice(i),
                    RelativeCursorPosition::default(),
                    Node {
                        width: px(340),
                        max_width: percent(90),
                        height: px(48),
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(px(20)),
                        border: UiRect::left(px(4)),
                        ..default()
                    },
                    BorderColor::all(NORMAL),
                    BackgroundColor(NORMAL),
                    children![(MenuText::Button(i), label(name, 20., Color::WHITE))],
                ));
            }
            root.spawn((
                MenuText::Hint,
                label(HELP, 15., ICE),
                Node {
                    margin: UiRect::top(px(12)),
                    max_width: percent(90),
                    ..default()
                },
            ));
        });
}

fn navigate(
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    mut selection: ResMut<Selection>,
    mut clipboard: ResMut<Clipboard>,
    mut next: ResMut<NextState<Phase>>,
    (mut exit, mut commands): (MessageWriter<AppExit>, Commands),
    mut labels: Query<(&MenuText, &mut Text)>,
    mut buttons: Query<(
        &Choice,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
    )>,
) {
    let count = selection.screen.options().len();
    let hover = buttons
        .iter()
        .find(|(choice, pos, ..)| choice.0 < count && pos.cursor_over())
        .map(|(c, ..)| c.0);
    let click = mouse.just_pressed(MouseButton::Left) && hover.is_some();
    let s = &mut *selection;
    if (click || hover != s.hover)
        && let Some(i) = hover
    {
        s.index = i;
    }
    s.hover = hover;
    if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowUp) {
        let step = if keys.just_pressed(KeyCode::ArrowDown) {
            1
        } else {
            count - 1
        };
        s.index = (s.index + step) % count;
    }
    if keys.just_pressed(KeyCode::Escape) {
        s.back();
    } else if s.screen == Screen::Join
        && (keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight))
        && keys.just_pressed(KeyCode::KeyV)
    {
        s.paste_join(&mut clipboard);
    } else if click || keys.just_pressed(KeyCode::Enter) {
        match (s.screen, s.index) {
            (Screen::Main, 0) => next.set(Phase::Sandbox),
            (Screen::Main, 1) => s.host(),
            (Screen::Main, 2) => s.show(Screen::Join),
            (Screen::Main, _) => {
                exit.write(AppExit::Success);
            }
            (Screen::Host, 0) => s.copy_invite(&mut clipboard),
            (Screen::Host, 1) => {
                if let Some(session) = &s.session {
                    if session.start_game() {
                        commands.insert_resource(NetworkPlay {
                            local_id: game_network::HOST_ID,
                            authoritative: true,
                        });
                        next.set(Phase::Sandbox);
                    } else {
                        s.notice = "Wait for the host endpoint to become ready.".into();
                    }
                }
            }
            (Screen::Join, 0) => s.paste_join(&mut clipboard),
            _ => s.back(),
        }
    }
    if s.screen == Screen::Join
        && let Some(session) = &s.session
        && matches!(session.state(), NetworkState::GuestConnected(_))
        && session.lobby().started
    {
        commands.insert_resource(NetworkPlay {
            local_id: session.lobby().local_id,
            authoritative: false,
        });
        next.set(Phase::Sandbox);
    }
    let status = s.status();
    let options = s.screen.options();
    for (role, mut text) in &mut labels {
        let value = match role {
            MenuText::Heading => s.screen.title(),
            MenuText::Button(index) => options.get(*index).copied().unwrap_or(""),
            MenuText::Hint => &status,
        };
        if text.0 != value {
            text.0 = value.into();
        }
    }
    for (choice, _, mut bg, mut border, mut node) in &mut buttons {
        let display = if choice.0 < options.len() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let active = choice.0 == s.index;
        bg.set_if_neq(BackgroundColor(if active {
            Color::srgb(0.12, 0.34, 0.5)
        } else {
            NORMAL
        }));
        border.set_if_neq(BorderColor::all(if active { ICE } else { NORMAL }));
    }
}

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

#[cfg(all(test, feature = "debug-tools"))]
pub(super) fn add_pointer_test(app: &mut App) {
    app.world_mut().resource_mut::<Selection>().connectivity = Connectivity::DirectOnly;
    app.add_systems(
        PreUpdate,
        drive_pointer
            .after(bevy::input::InputSystems)
            .before(bevy::ui::UiSystems::Focus),
    );
}

#[cfg(all(test, feature = "debug-tools"))]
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

#[cfg(test)]
mod multiplayer_tests;

#[cfg(feature = "debug-tools")]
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

#[cfg(feature = "debug-tools")]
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
