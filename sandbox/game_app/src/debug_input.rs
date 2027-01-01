use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use game_core::{Actions, ReadActions};
use game_input::SampleDesktopActions;
use game_player::RideActions;

pub struct DebugInputPlugin;

#[derive(Resource, Default)]
pub struct DebugControls {
    pub overlay: bool,
    pub colliders: bool,
    pub wireframe: bool,
    pub console: bool,
    pub line: String,
    pub submitted: Option<String>,
    pub flying: bool,
    pub flight: Actions,
    pub lift: f32,
}

impl Plugin for DebugInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugControls>()
            .add_message::<KeyboardInput>()
            .add_systems(
                PreUpdate,
                route.in_set(ReadActions).after(SampleDesktopActions),
            );
    }
}

fn route(
    keys: Res<ButtonInput<KeyCode>>,
    mut events: MessageReader<KeyboardInput>,
    mut actions: ResMut<Actions>,
    mut ride_actions: ResMut<RideActions>,
    mut debug: ResMut<DebugControls>,
) {
    debug.overlay ^= keys.just_pressed(KeyCode::F1);
    debug.colliders ^= keys.just_pressed(KeyCode::F2);
    debug.wireframe ^= keys.just_pressed(KeyCode::F3);
    debug.flying ^= keys.just_pressed(KeyCode::F4);
    let was_open = debug.console;
    debug.console ^= keys.just_pressed(KeyCode::F5);
    debug.submitted = None;
    for event in events.read() {
        if !debug.console || !event.state.is_pressed() {
            continue;
        }
        match event.key_code {
            KeyCode::Escape => {
                debug.console = false;
                debug.line.clear();
            }
            KeyCode::Backspace => {
                debug.line.pop();
            }
            KeyCode::Enter | KeyCode::NumpadEnter if !event.repeat && debug.submitted.is_none() => {
                debug.submitted = Some(std::mem::take(&mut debug.line));
            }
            _ => {
                if let Some(text) = &event.text {
                    for c in text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ') {
                        if debug.line.len() < 96 {
                            debug.line.push(c);
                        }
                    }
                }
            }
        }
    }
    if debug.console || was_open {
        *actions = Actions::default();
        *ride_actions = default();
        debug.flight = Actions::default();
        debug.lift = 0.;
        return;
    }
    if debug.flying {
        debug.flight = std::mem::take(&mut *actions);
        *ride_actions = default();
        // Detached flight keeps lateral movement on the turn keys.
        if debug.flight.turn != 0. || debug.flight.drive != 0. {
            debug.flight.movement =
                Vec2::new(debug.flight.turn, -debug.flight.drive).normalize_or_zero();
        }
        debug.lift = u8::from(keys.pressed(KeyCode::KeyE)) as f32
            - u8::from(keys.pressed(KeyCode::KeyQ)) as f32;
    }
}
