use super::*;
use bevy::{
    clipboard::Clipboard,
    text::FontSize,
    ui::{FocusPolicy, RelativeCursorPosition},
};

pub struct LobbyMenuPlugin(pub &'static str);

#[derive(Resource)]
struct Title(&'static str);
#[derive(Resource, Default)]
struct Cursor(usize);
#[derive(Component)]
struct Choice(usize);
#[derive(Component)]
struct Detail;

const BG: Color = Color::srgb(0.045, 0.08, 0.13);
const NORMAL: Color = Color::srgb(0.11, 0.19, 0.29);
const FOCUS: Color = Color::srgb(0.15, 0.40, 0.54);
const ICE: Color = Color::srgb(0.65, 0.87, 0.97);

impl Plugin for LobbyMenuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Title(self.0))
            .init_resource::<Clipboard>()
            .init_resource::<Cursor>()
            .add_systems(OnEnter(SessionPhase::Menu), open)
            .add_systems(
                Update,
                navigate
                    .before(wait_for_start)
                    .run_if(in_state(SessionPhase::Menu)),
            )
            .add_systems(
                PreUpdate,
                leave
                    .after(bevy::input::InputSystems)
                    .run_if(in_state(SessionPhase::Playing)),
            );
    }
}

fn choices(screen: StartMode) -> &'static [&'static str] {
    match screen {
        StartMode::Host => &["Copy invite", "Start game", "Back / stop hosting"],
        StartMode::Join => &["Paste invite and connect", "Back / disconnect"],
        _ => &[
            "Singleplayer",
            "Host multiplayer",
            "Join multiplayer",
            "Quit",
        ],
    }
}

fn label(text: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        FocusPolicy::Pass,
    )
}

fn open(mut commands: Commands, title: Res<Title>, mut cursor: ResMut<Cursor>) {
    cursor.0 = 0;
    commands
        .spawn((
            DespawnOnExit(SessionPhase::Menu),
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(12),
                ..default()
            },
            BackgroundColor(BG),
        ))
        .with_children(|root| {
            root.spawn(label(title.0, 40., Color::WHITE));
            for (index, option) in choices(StartMode::Menu).iter().enumerate() {
                root.spawn((
                    Choice(index),
                    RelativeCursorPosition::default(),
                    Node {
                        width: px(360),
                        max_width: percent(90),
                        height: px(47),
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(px(20)),
                        ..default()
                    },
                    BackgroundColor(NORMAL),
                    children![label(option, 20., Color::WHITE)],
                ));
            }
            root.spawn((
                Detail,
                label("", 16., ICE),
                Node {
                    max_width: percent(90),
                    ..default()
                },
            ));
        });
}

fn leave(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<SessionPhase>>) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(SessionPhase::Menu);
    }
}

type MenuButtons<'a> = (
    &'a Choice,
    &'a RelativeCursorPosition,
    &'a Children,
    &'a mut Node,
    &'a mut BackgroundColor,
);

fn navigate(
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    (mut room, mut cursor): (ResMut<Room>, ResMut<Cursor>),
    mut clipboard: ResMut<Clipboard>,
    (mut next, mut exit): (ResMut<NextState<SessionPhase>>, MessageWriter<AppExit>),
    mut buttons: Query<MenuButtons>,
    mut labels: Query<&mut Text, Without<Detail>>,
    mut detail: Query<&mut Text, With<Detail>>,
) {
    let options = choices(room.screen);
    let hovered = buttons
        .iter()
        .find(|(choice, hit, ..)| choice.0 < options.len() && hit.cursor_over())
        .map(|(choice, ..)| choice.0);
    let clicked = hovered.filter(|_| mouse.just_pressed(MouseButton::Left));
    if let Some(selected) = clicked {
        cursor.0 = selected;
    } else if keys.just_pressed(KeyCode::ArrowDown) {
        cursor.0 = (cursor.0 + 1) % options.len();
    } else if keys.just_pressed(KeyCode::ArrowUp) {
        cursor.0 = (cursor.0 + options.len() - 1) % options.len();
    }
    let previous_screen = room.screen;
    let paste = room.screen == StartMode::Join
        && (keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight))
        && keys.just_pressed(KeyCode::KeyV);
    if keys.just_pressed(KeyCode::Escape) {
        room.stop();
    } else if paste || clicked.is_some() || keys.just_pressed(KeyCode::Enter) {
        match (room.screen, if paste { 0 } else { cursor.0 }) {
            (StartMode::Menu, 0) => next.set(SessionPhase::Playing),
            (StartMode::Menu, 1) => room.host(),
            (StartMode::Menu, 2) => room.screen = StartMode::Join,
            (StartMode::Menu, 3) => {
                exit.write(AppExit::Success);
            }
            (StartMode::Host, 0) => {
                let result = room.session().map(NetworkSession::invite_code);
                room.notice = match result {
                    Some(Ok(code)) => {
                        if clipboard.set_text(code).is_ok() {
                            "Invitation copied.".into()
                        } else {
                            "Clipboard unavailable.".into()
                        }
                    }
                    Some(Err(error)) => error.to_string(),
                    None => "The host is not ready.".into(),
                };
            }
            (StartMode::Host, 1) => {
                if room.session().is_none_or(|session| !session.start_game()) {
                    room.notice = "Wait for the host to be ready.".into();
                }
            }
            (StartMode::Join, 0) => {
                if room.session().is_some_and(|session| {
                    matches!(
                        session.state(),
                        NetworkState::Starting | NetworkState::GuestConnected(_)
                    )
                }) {
                    room.notice = "Use Back / disconnect to end this connection.".into();
                } else {
                    match clipboard.fetch_text().poll_result() {
                        Some(Ok(code)) => room.join(&code),
                        _ => room.notice = "Copy the host's invitation first.".into(),
                    }
                }
            }
            (StartMode::Host, 2) | (StartMode::Join, 1) => room.stop(),
            _ => {}
        }
    }
    if room.screen != previous_screen {
        cursor.0 = 0;
    }
    let options = choices(room.screen);
    for (choice, _, children, mut node, mut color) in &mut buttons {
        let Some(option) = options.get(choice.0) else {
            node.display = Display::None;
            continue;
        };
        node.display = Display::Flex;
        color.set_if_neq(BackgroundColor(
            if choice.0 == cursor.0 || hovered == Some(choice.0) {
                FOCUS
            } else {
                NORMAL
            },
        ));
        for child in children.iter() {
            if let Ok(mut text) = labels.get_mut(child) {
                text.set_if_neq(Text::new(*option));
            }
        }
    }
    if let Ok(mut text) = detail.single_mut() {
        text.set_if_neq(Text::new(status(&room)));
    }
}

fn status(room: &Room) -> String {
    let description = match room.session().map(NetworkSession::state) {
        Some(NetworkState::Failed(error)) => error.to_string(),
        Some(NetworkState::Starting) => "Opening private session...".into(),
        Some(
            NetworkState::Hosting { .. }
            | NetworkState::HostConnected(_)
            | NetworkState::GuestConnected(_),
        ) => {
            let lobby = room.session().unwrap().lobby();
            let players = lobby
                .players
                .iter()
                .map(|id| {
                    let name = game_network::player_name(*id);
                    if *id == lobby.local_id {
                        format!("{name} (you)")
                    } else {
                        name
                    }
                })
                .collect::<Vec<_>>()
                .join("  |  ");
            let action = if room.screen == StartMode::Host {
                "Copy the invite, then start the game."
            } else {
                "Waiting for the host to start."
            };
            format!(
                "{} / {} in lobby\n{players}\n{action}",
                lobby.players.len(),
                CAPACITY
            )
        }
        Some(NetworkState::Reconnecting) => "Connection lost. Trying to reconnect...".into(),
        Some(NetworkState::Disconnected | NetworkState::Stopped) => "Session closed.".into(),
        None if room.screen == StartMode::Join => {
            "Copy the invitation, then click Paste or press Ctrl+V.".into()
        }
        _ => "Use arrows and Enter, or click a mode.".into(),
    };
    if room.notice.is_empty() {
        description
    } else {
        format!("{description}\n{}", room.notice)
    }
}
