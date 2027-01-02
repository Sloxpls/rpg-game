//! The main menu: routes between its screens, the lobby and the game.
use bevy::{clipboard::Clipboard, prelude::*, ui::RelativeCursorPosition};
use game_app::actors::NetworkPlay;
use game_core::{Actions, ReadActions};
use game_network::{Connectivity, NetworkSession, NetworkState};
use game_player::RideActions;
use game_sessions::StartMode;
use game_world::Phase;
use lobby::Screen;
use view::Choice;

<<<<<<< HEAD
mod lobby;
#[cfg(test)]
mod multiplayer_tests;
#[cfg(all(test, feature = "debug-tools"))]
mod probe;
#[cfg(test)]
mod tests;
mod view;
#[cfg(test)]
use lobby::PROTOCOL;
pub(super) use lobby::Selection;
#[cfg(all(test, feature = "debug-tools"))]
pub(super) use probe::add_pointer_test;
=======
/// Winter Valley's session format. Change the version when older builds can no longer join.
const PROTOCOL: SessionProtocol = SessionProtocol::new("rpg-game/session/13");
>>>>>>> 0eab209 (Add synchronized Winter Valley weather)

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
                (view::open, reset, enter_start_mode).chain(),
            )
            .add_plugins(crate::multiplayer::MultiplayerPlugin)
            .add_systems(
                PreUpdate,
                leave_game
                    .after(bevy::input::InputSystems)
                    .before(ReadActions)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                Update,
                (navigate, view::draw).chain().run_if(in_state(Phase::Menu)),
            );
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

fn navigate(
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    mut selection: ResMut<Selection>,
    mut clipboard: ResMut<Clipboard>,
    mut next: ResMut<NextState<Phase>>,
    (mut exit, mut commands): (MessageWriter<AppExit>, Commands),
    buttons: Query<(&Choice, &RelativeCursorPosition)>,
) {
    let count = selection.screen.options().len();
    let hover = buttons
        .iter()
        .find(|(choice, pos)| choice.0 < count && pos.cursor_over())
        .map(|(c, _)| c.0);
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
}
