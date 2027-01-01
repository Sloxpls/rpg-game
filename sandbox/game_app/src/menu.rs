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
const PROTOCOL: SessionProtocol = SessionProtocol::new("rpg-game/session/4");

pub(super) struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_state(Phase::Menu)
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
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<Phase>>,
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    #[cfg(feature = "debug-tools")]
    if debug.is_some_and(|d| d.console) {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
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
        match NetworkSession::join(PROTOCOL, code, self.connectivity) {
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

#[test]
fn multiplayer_walkers_share_authoritative_world_and_keep_independent_cameras() {
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
    use game_app::actors::SessionPlayer;
    use game_core::{ExternalMotion, MainCamera, Player};
    use game_player::RemotePlayer;
    use game_player::Snowmobile;
    use std::{
        thread,
        time::{Duration, Instant},
    };

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1. / 60.,
            )))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(game_world::Area::wilderness())
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<RideActions>()
            .insert_resource(crate::gear::model::Catalog::load("../../content/items.ron").unwrap())
            .add_plugins((crate::wilds::WildsPlugin, crate::gear::GearPlugin))
            .add_plugins((
                game_world::WorldPlugin,
                game_app::actors::SandboxPlayerPlugin,
                game_player::PlayerPlugin::load("../../config/movement.ron").unwrap(),
                game_camera::OrbitPlugin::load("../../config/camera.ron").unwrap(),
                game_physics::SimulationPlugin,
                game_physics::ControllerPlugin,
                MenuPlugin,
            ));
        app.world_mut().spawn((MainCamera, Transform::default()));
        app.finish();
        app.cleanup();
        app.update();
        app.world_mut().resource_mut::<Selection>().connectivity = Connectivity::DirectOnly;
        app
    }
    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    }
    fn poses(app: &mut App) -> Vec<(u64, Vec3, bool, bool)> {
        let world = app.world_mut();
        let mut players: Vec<_> = world
            .query::<(
                &SessionPlayer,
                &Transform,
                Has<RemotePlayer>,
                Has<ExternalMotion>,
            )>()
            .iter(world)
            .map(|(id, pose, remote, replica)| (id.0, pose.translation, remote, replica))
            .collect();
        players.sort_by_key(|p| p.0);
        players
    }
    fn tick(host: &mut App, guest: &mut App) {
        host.update();
        guest.update();
        thread::sleep(Duration::from_millis(12));
    }
    fn until(
        host: &mut App,
        guest: &mut App,
        mut condition: impl FnMut(&mut App, &mut App) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !condition(host, guest) {
            assert!(
                Instant::now() < deadline,
                "host/guest gameplay transition timed out"
            );
            tick(host, guest);
        }
    }

    let (mut host, mut guest) = (app(), app());
    tap(&mut host, KeyCode::ArrowDown);
    tap(&mut host, KeyCode::Enter);
    until(&mut host, &mut guest, |h, _| {
        h.world()
            .resource::<Selection>()
            .session
            .as_ref()
            .unwrap()
            .invite_code()
            .is_ok()
    });
    let code = host
        .world()
        .resource::<Selection>()
        .session
        .as_ref()
        .unwrap()
        .invite_code()
        .unwrap();
    {
        let mut menu = guest.world_mut().resource_mut::<Selection>();
        menu.show(Screen::Join);
        menu.join_code(&code);
    }
    until(&mut host, &mut guest, |h, g| {
        h.world()
            .resource::<Selection>()
            .session
            .as_ref()
            .unwrap()
            .lobby()
            .players
            .len()
            == 2
            && g.world()
                .resource::<Selection>()
                .session
                .as_ref()
                .unwrap()
                .lobby()
                .players
                .len()
                == 2
    });
    tap(&mut host, KeyCode::ArrowDown);
    tap(&mut host, KeyCode::Enter);
    until(&mut host, &mut guest, |h, g| {
        poses(h).len() == 2 && poses(g).len() == 2
    });
    for (app, authoritative) in [(&mut host, true), (&mut guest, false)] {
        let world = app.world_mut();
        let local_id = world.resource::<NetworkPlay>().local_id;
        let mut actors = world.query::<(
            &SessionPlayer,
            Has<game_core::MotionRequest>,
            Has<game_camera::CameraTarget>,
        )>();
        for (session, has_controller, camera_target) in actors.iter(world) {
            assert_eq!(has_controller, authoritative);
            assert_eq!(camera_target, session.0 == local_id);
        }
    }
    for _ in 0..20 {
        tick(&mut host, &mut guest);
    }
    let initial = poses(&mut host);
    assert!(!initial[0].2 && !initial[0].3 && initial[1].2 && !initial[1].3);
    let guest_initial = poses(&mut guest);
    assert!(guest_initial[0].2 && guest_initial[0].3 && !guest_initial[1].2 && guest_initial[1].3);
    host.world_mut().resource_mut::<Actions>().movement = Vec2::NEG_Y;
    guest.world_mut().resource_mut::<Actions>().movement = Vec2::X;
    for _ in 0..90 {
        tick(&mut host, &mut guest);
    }
    *host.world_mut().resource_mut::<Actions>() = default();
    *guest.world_mut().resource_mut::<Actions>() = default();
    for _ in 0..40 {
        tick(&mut host, &mut guest);
    }

    let host_poses = poses(&mut host);
    let guest_poses = poses(&mut guest);
    assert!(
        host_poses[0].1.distance(initial[0].1) > 2.,
        "{host_poses:?}"
    );
    assert!(
        host_poses[1].1.distance(initial[1].1) > 2.,
        "{host_poses:?}"
    );
    let host_move = (host_poses[0].1 - initial[0].1).xz().normalize();
    let guest_move = (host_poses[1].1 - initial[1].1).xz().normalize();
    assert!(
        host_move.dot(guest_move).abs() < 0.4,
        "{host_move:?} {guest_move:?}"
    );
    for (h, g) in host_poses.iter().zip(&guest_poses) {
        assert!(h.1.distance(g.1) < 0.15, "{h:?} != {g:?}");
    }
    for (app, local) in [(&mut host, host_poses[0].1), (&mut guest, guest_poses[1].1)] {
        let world = app.world_mut();
        let camera = world
            .query_filtered::<&Transform, With<MainCamera>>()
            .single(world)
            .unwrap();
        assert!(camera.translation.distance(local + Vec3::Y * 1.8) < 9.);
        assert!(
            camera
                .forward()
                .dot((local + Vec3::Y * 1.8 - camera.translation).normalize())
                > 0.98
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<Snowmobile>>()
                .iter(world)
                .count(),
            0
        );
    }
    use crate::gear::model::{Camp, LOCKER};
    let guest_id = guest.world().resource::<NetworkPlay>().local_id;
    {
        let w = host.world_mut();
        let mut actors = w.query::<(&SessionPlayer, &mut Transform)>();
        for (player, mut pose) in actors.iter_mut(w) {
            if player.0 == guest_id {
                pose.translation = LOCKER + Vec3::Z;
            }
        }
    }
    until(&mut host, &mut guest, |_, g| {
        poses(g)[1].1.distance(LOCKER) < 1.5
    });
    tap(&mut guest, KeyCode::KeyF);
    tap(&mut guest, KeyCode::Enter);
    until(&mut host, &mut guest, |h, g| {
        [h, g].iter().all(|app| {
            let camp = app.world().resource::<Camp>();
            camp.members
                .get(&guest_id)
                .is_some_and(|m| m.pack.0.get(&2) == Some(&1))
                && !camp.chest.0.contains_key(&2)
        })
    });
    tap(&mut guest, KeyCode::Escape);
    until(&mut host, &mut guest, |h, _| poses(h).len() == 1);
    assert!(guest.world().get_resource::<NetworkPlay>().is_none());
    assert_eq!(
        guest
            .world_mut()
            .query::<&Mesh3d>()
            .iter(guest.world())
            .count(),
        0
    );
    let world = guest.world_mut();
    assert_eq!(
        world
            .query_filtered::<Entity, With<Player>>()
            .iter(world)
            .count(),
        0
    );
    tap(&mut host, KeyCode::Escape);
    assert!(host.world().resource::<Selection>().session.is_none());
}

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
                if let Some(guest) = &smoke.guest {
                    guest.set_input(PlayerInput {
                        drive: if age < 50 { 1. } else { 0. },
                        ..default()
                    });
                }
                if age == 90 {
                    let (p, _) = players.iter().find(|(_, remote)| *remote).unwrap();
                    assert!(p.translation.z < -0.5, "{:?}", p.translation);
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
    use game_network::{HOST_ID, PlayerPose};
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
                host.0.set_poses(vec![
                    PlayerPose {
                        id: HOST_ID,
                        position: [0., 0., -3.],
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
