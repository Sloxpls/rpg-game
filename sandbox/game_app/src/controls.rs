//! Winter Valley keyboard, pointer and gamepad bindings.
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
};
use game_core::{Actions, ReadActions};
use game_player::RideActions;

mod bindings;
pub use bindings::{Bindings, Control, key_name};
pub struct DesktopInputPlugin;

impl Plugin for DesktopInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bindings>()
            .init_resource::<Actions>()
            .init_resource::<RideActions>()
            .add_systems(
                PreUpdate,
                read_controls
                    .in_set(ReadActions)
                    .in_set(game_input::SampleDesktopActions)
                    .after(bevy::input::InputSystems),
            );
    }
}

fn read_controls(
    keys: Res<ButtonInput<KeyCode>>,
    bindings: Res<Bindings>,
    pads: Query<&Gamepad>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    output: (ResMut<Actions>, ResMut<RideActions>),
) {
    let (mut actions, mut ride_actions) = output;
    let down = |key| u8::from(keys.pressed(key)) as f32;
    let keyboard = Vec2::new(
        down(bindings.right) - down(bindings.left),
        down(bindings.back) - down(bindings.forward),
    );
    let pad = pads
        .iter()
        .map(|pad| bindings.stick(pad.left_stick()))
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .unwrap_or_default();
    let pointer = mouse.pressed(MouseButton::Right);
    *ride_actions = RideActions {
        toggle_ride: keys.just_pressed(bindings.ride),
        reverse: keys.pressed(bindings.reverse),
        brake: keys.pressed(bindings.jump),
    };
    *actions = Actions {
        next_camera_preset: keys.just_pressed(bindings.preset),
        zoom: if pointer {
            0.
        } else {
            match scroll.unit {
                MouseScrollUnit::Line => scroll.delta.y,
                MouseScrollUnit::Pixel => scroll.delta.y / 40.,
            }
        },
        movement: if keyboard == Vec2::ZERO {
            pad
        } else {
            Vec2::ZERO
        },
        turn: keyboard.x,
        drive: -keyboard.y,
        jump: keys.just_pressed(bindings.jump),
        slow: keys.pressed(bindings.slow),
        crouch: bindings.crouch.iter().any(|key| keys.pressed(*key)),
        sprint: bindings.sprint.iter().any(|key| keys.pressed(*key)),
        orbit_held: !pointer && motion.delta != Vec2::ZERO,
        orbit: if !pointer { motion.delta } else { Vec2::ZERO },
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_preserves_forward_speed_and_look_stops_on_release() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .add_plugins(DesktopInputPlugin);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::KeyD);
        keys.press(KeyCode::KeyR);
        keys.press(KeyCode::ShiftRight);
        keys.press(KeyCode::Space);
        keys.press(KeyCode::KeyE);
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::AltLeft);

        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::ONE;
        *app.world_mut().resource_mut::<AccumulatedMouseScroll>() = AccumulatedMouseScroll {
            unit: MouseScrollUnit::Pixel,
            delta: Vec2::new(0., 40.),
        };
        app.update();
        let sample = app.world().resource::<Actions>();
        assert_eq!(sample.zoom, 1.);
        assert_eq!((sample.drive, sample.turn), (1., 1.));
        assert_eq!(sample.movement, Vec2::ZERO);
        assert!(sample.sprint && sample.jump && sample.slow && sample.crouch);
        let ride = app.world().resource::<RideActions>();
        assert!(ride.toggle_ride && ride.brake);
        assert!(sample.orbit_held);
        assert_eq!(sample.orbit, Vec2::ONE);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        assert_eq!(app.world().resource::<Actions>().orbit, Vec2::ZERO);
        assert!(!app.world().resource::<Actions>().orbit_held);
        assert_eq!(app.world().resource::<Actions>().zoom, 0.);
        let held = app.world().resource::<Actions>();
        let ride = app.world().resource::<RideActions>();
        assert!(!held.jump && !ride.toggle_ride);
        assert!(ride.brake && ride.reverse);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        let mut pad = Gamepad::default();
        pad.analog_mut().set(GamepadAxis::LeftStickY, 0.59);
        app.world_mut().spawn(pad);
        app.update();
        assert!((app.world().resource::<Actions>().movement.y + 0.5).abs() < 0.001);
        app.world_mut().resource_mut::<Bindings>().forward = KeyCode::ArrowUp;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        app.update();
        assert_eq!(app.world().resource::<Actions>().drive, 1.);
        assert_eq!(app.world().resource::<Actions>().movement, Vec2::ZERO);
    }
}

#[cfg(all(test, feature = "debug-tools"))]
mod debug_tests {
    use super::*;
    use crate::debug_input::{DebugControls, DebugInputPlugin};
    #[test]
    fn flight_consumes_player_actions_until_toggled_off() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .add_plugins((DesktopInputPlugin, DebugInputPlugin));
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        for key in [
            KeyCode::F1,
            KeyCode::F2,
            KeyCode::F4,
            KeyCode::KeyW,
            KeyCode::KeyE,
            KeyCode::KeyR,
            KeyCode::Space,
        ] {
            keys.press(key);
        }
        app.update();
        let controls = app.world().resource::<DebugControls>();
        assert!(controls.flying && controls.overlay && controls.colliders);
        assert_eq!(controls.flight.movement, Vec2::NEG_Y);
        assert_eq!(controls.lift, 1.);
        assert_eq!(app.world().resource::<Actions>().movement, Vec2::ZERO);
        let ride = app.world().resource::<RideActions>();
        assert!(!ride.toggle_ride && !ride.brake && !ride.reverse);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
        keys.release(KeyCode::F4);
        keys.press(KeyCode::F3);
        keys.press(KeyCode::F4);
        app.update();
        assert!(!app.world().resource::<DebugControls>().flying);
        assert_eq!(app.world().resource::<Actions>().drive, 1.);
        let controls = app.world().resource::<DebugControls>();
        assert!(controls.wireframe && controls.colliders);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
        keys.release(KeyCode::F2);
        keys.press(KeyCode::F2);
        keys.press(KeyCode::F5);
        keys.release(KeyCode::KeyE);
        keys.press(KeyCode::KeyE);
        app.update();
        let controls = app.world().resource::<DebugControls>();
        assert!(controls.console && controls.wireframe && !controls.colliders);
        assert_eq!(app.world().resource::<Actions>().drive, 0.);
        assert_eq!(app.world().resource::<Actions>().movement, Vec2::ZERO);
        let ride = app.world().resource::<RideActions>();
        assert!(!ride.toggle_ride && !ride.brake && !ride.reverse);
    }
}
