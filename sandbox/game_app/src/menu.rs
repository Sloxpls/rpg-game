//! The main menu: routes between its screens, the lobby and the game.
use bevy::{clipboard::Clipboard, prelude::*, ui::RelativeCursorPosition};
use game_app::{actors::NetworkPlay, controls::Bindings};
use game_core::{Actions, ReadActions};
use game_network::{Connectivity, NetworkSession, NetworkState};
use game_player::RideActions;
use game_sessions::StartMode;
use game_world::Phase;
use lobby::Screen;
use settings::{Line, Settings};
use view::Choice;

mod lobby;
#[cfg(test)]
mod multiplayer_tests;
mod pause;
#[cfg(all(test, feature = "debug-tools"))]
mod probe;
mod settings;
#[cfg(test)]
mod tests;
mod view;
#[cfg(test)]
use lobby::PROTOCOL;
pub(super) use lobby::Selection;
pub(super) use pause::Pause;
#[cfg(all(test, feature = "debug-tools"))]
pub(super) use probe::{add_pointer_test, show_screen};
#[cfg(all(test, feature = "debug-tools"))]
pub(super) use settings::Settings as MenuSettings;
pub(super) use settings::prefer;

pub(super) struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_state(Phase::Menu)
            .add_plugins(crate::audio_controls::AudioControlsPlugin)
            .init_resource::<Selection>()
            .init_resource::<Pause>()
            .insert_resource(StartMode::Menu)
            .init_resource::<Bindings>()
            .init_resource::<UiScale>()
            .init_resource::<Clipboard>()
            .configure_sets(
                PreUpdate,
                ReadActions
                    .run_if(not(in_state(Phase::Menu)))
                    .run_if(not(pause::open)),
            )
            .add_systems(
                OnEnter(Phase::Menu),
                (view::open, reset, enter_start_mode).chain(),
            )
            .add_plugins(crate::multiplayer::MultiplayerPlugin)
            .add_systems(
                PreUpdate,
                pause::control
                    .after(bevy::input::InputSystems)
                    .before(ReadActions)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                Update,
                (
                    (navigate, settings::resize, view::draw)
                        .chain()
                        .run_if(in_state(Phase::Menu)),
                    settings::resize.run_if(in_state(Phase::Sandbox)),
                    settings::apply.run_if(settings::is_pending),
                    view::ask.run_if(in_state(Phase::Sandbox)),
                ),
            )
            .add_systems(OnExit(Phase::Sandbox), pause::close);
        // Tests use the shipped settings, whatever the person at this computer prefers.
        let folder = (!cfg!(test)).then_some(game_app::preferences::FOLDER.as_ref());
        let settings = Settings::open(folder, app.world_mut());
        app.insert_resource(settings);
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

/// Move the mark with the arrows or the mouse. Returns whether the marked choice was made.
fn point(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    buttons: &Query<(&Choice, &RelativeCursorPosition)>,
    count: usize,
    index: &mut usize,
    last: &mut Option<usize>,
) -> bool {
    let hover = buttons
        .iter()
        .find(|(choice, pos)| choice.0 < count && pos.cursor_over())
        .map(|(c, _)| c.0);
    let click = mouse.just_pressed(MouseButton::Left) && hover.is_some();
    if (click || hover != *last)
        && let Some(i) = hover
    {
        *index = i;
    }
    *last = hover;
    if keys.just_pressed(KeyCode::ArrowDown) {
        *index = (*index + 1) % count;
    } else if keys.just_pressed(KeyCode::ArrowUp) {
        *index = (*index + count - 1) % count;
    }
    click || keys.just_pressed(KeyCode::Enter)
}

fn navigate(
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    mut selection: ResMut<Selection>,
    mut clipboard: ResMut<Clipboard>,
    mut next: ResMut<NextState<Phase>>,
    (mut exit, mut commands): (MessageWriter<AppExit>, Commands),
    (mut settings, mut bindings): (ResMut<Settings>, ResMut<Bindings>),
    buttons: Query<(&Choice, &RelativeCursorPosition)>,
) {
    let count = selection.screen.count();
    let s = &mut *selection;
    if settings.waiting.is_some() {
        if let Some(&key) = keys.get_just_pressed().next() {
            s.notice = settings.press(key, &mut bindings);
        }
        return;
    }
    let chosen = point(&keys, &mouse, &buttons, count, &mut s.index, &mut s.hover);
    if keys.just_pressed(KeyCode::Escape) {
        s.leave();
    } else if s.screen == Screen::Join
        && (keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight))
        && keys.just_pressed(KeyCode::KeyV)
    {
        s.paste_join(&mut clipboard);
    } else if chosen {
        match (s.screen, s.index) {
            (Screen::Main, 0) => next.set(Phase::Sandbox),
            (Screen::Main, 1) => s.host(),
            (Screen::Main, 2) => s.show(Screen::Join),
            (Screen::Main, 3) => s.show(Screen::Settings),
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
            (screen @ (Screen::Settings | Screen::Keys), line) => {
                let line = Line::at(screen, line);
                match settings.choose(line, &mut bindings) {
                    Some(message) => s.notice = message,
                    None if line == Line::Keys => s.show(Screen::Keys),
                    None => s.leave(),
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
}
