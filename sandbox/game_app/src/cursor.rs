use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

pub(super) fn sync(
    phase: Option<Res<State<game_world::Phase>>>,
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    inventory: Option<Res<crate::gear::Panel>>,
    pause: Option<Res<crate::menu::Pause>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
) {
    let (window, mut cursor) = window.into_inner();
    if !window.visible {
        return;
    }
    let lock = window.focused
        && !inventory.is_some_and(|p| p.open || p.wardrobe)
        && !pause.is_some_and(|p| p.open())
        && !mouse.pressed(MouseButton::Right)
        && !phase.is_some_and(|s| *s.get() == game_world::Phase::Menu);
    let mode = if lock {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    // Discard raw motion from outside the game or from recentering the pointer.
    if !lock || cursor.grab_mode != mode {
        motion.delta = Vec2::ZERO;
    }
    if cursor.grab_mode != mode || cursor.visible == lock {
        cursor.grab_mode = mode;
        cursor.visible = !lock;
    }
}

#[test]
fn capture_tracks_button_and_focus_without_a_jump() {
    let mut app = App::new();
    app.init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .add_systems(Update, sync);
    let id = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow, CursorOptions::default()))
        .id();
    for (focused, pressed, locked, delta) in [
        (true, false, true, Vec2::ZERO),
        (true, false, true, Vec2::ONE),
        (true, true, false, Vec2::ZERO),
        (true, false, true, Vec2::ZERO),
        (false, false, false, Vec2::ZERO),
        (true, false, true, Vec2::ZERO),
    ] {
        app.world_mut().get_mut::<Window>(id).unwrap().focused = focused;
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        if pressed {
            mouse.press(MouseButton::Right);
        } else {
            mouse.release(MouseButton::Right);
        }
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta = Vec2::ONE;
        app.update();
        let cursor = app.world().get::<CursorOptions>(id).unwrap();
        assert_eq!(cursor.visible, !locked);
        assert_eq!(
            cursor.grab_mode,
            if locked {
                CursorGrabMode::Locked
            } else {
                CursorGrabMode::None
            }
        );
        assert_eq!(
            app.world().resource::<AccumulatedMouseMotion>().delta,
            delta
        );
    }
    let mut panel = crate::gear::Panel::default();
    panel.wardrobe = true;
    app.insert_resource(panel);
    app.update();
    assert!(app.world().get::<CursorOptions>(id).unwrap().visible);
    app.world_mut()
        .resource_mut::<crate::gear::Panel>()
        .wardrobe = false;
    app.update();
    assert!(!app.world().get::<CursorOptions>(id).unwrap().visible);

    app.insert_resource(State::new(game_world::Phase::Menu));
    app.update();
    let cursor = app.world().get::<CursorOptions>(id).unwrap();
    assert!(cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::None);
}
