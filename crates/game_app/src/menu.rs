use bevy::{
    prelude::*,
    text::FontSize,
    ui::{FocusPolicy, RelativeCursorPosition},
};
use game_core::{Actions, Phase, ReadActions};

pub(super) struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_state(Phase::Menu)
            .init_resource::<Selection>()
            .configure_sets(PreUpdate, ReadActions.run_if(not(in_state(Phase::Menu))))
            .add_systems(OnEnter(Phase::Menu), (open, reset))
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

fn leave_game(
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<Phase>>,
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_input::debug::DebugControls>>,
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
    mut clock: ResMut<Time<Virtual>>,
    #[cfg(feature = "debug-tools")] debug: Option<ResMut<game_input::debug::DebugControls>>,
) {
    *selection = default();
    *actions = default();
    clock.unpause();
    #[cfg(feature = "debug-tools")]
    if let Some(mut debug) = debug {
        *debug = default();
    }
}

#[derive(Resource, Default)]
struct Selection {
    index: usize,
    details: bool,
    hover: Option<usize>,
}

#[derive(Component)]
struct Choice(usize);
#[derive(Component)]
struct Hint;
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
                    children![label(name, 20., Color::WHITE)],
                ));
            }
            root.spawn((
                Hint,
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
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut selection: ResMut<Selection>,
    mut next: ResMut<NextState<Phase>>,
    mut exit: MessageWriter<AppExit>,
    mut hint: Single<&mut Text, With<Hint>>,
    mut buttons: Query<(
        &Choice,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let hover = buttons
        .iter()
        .find(|(_, pos, _, _)| pos.cursor_over())
        .map(|(c, ..)| c.0);
    let click = mouse.just_pressed(MouseButton::Left) && hover.is_some();
    let s = &mut *selection;
    if (click || hover != s.hover)
        && let Some(i) = hover
    {
        s.index = i;
        s.details = false;
    }
    s.hover = hover;
    if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowUp) {
        let step = if keys.just_pressed(KeyCode::ArrowDown) {
            1
        } else {
            OPTIONS.len() - 1
        };
        s.index = (s.index + step) % OPTIONS.len();
        s.details = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        s.details = false;
        s.index = 0;
    } else if click || keys.just_pressed(KeyCode::Enter) {
        match s.index {
            0 => next.set(Phase::Sandbox),
            1 | 2 => s.details = true,
            _ => {
                exit.write(AppExit::Success);
            }
        }
    }
    let message = match (s.details, s.index) {
        (true, 1) => "Hosting is not available yet. No session started.    Esc to return",
        (true, 2) => "Joining by invite is not available yet.    Esc to return",
        _ => HELP,
    };
    if hint.0 != message {
        hint.0 = message.into();
    }
    for (choice, _, mut bg, mut border) in &mut buttons {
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
fn menu_routes_without_connecting_and_recreates_one_player() {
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
    for prefix in ["Hosting", "Joining"] {
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        let w = app.world_mut();
        assert!(
            w.query_filtered::<&Text, With<Hint>>()
                .single(w)
                .unwrap()
                .0
                .starts_with(prefix)
        );
        assert_eq!(players(&mut app), 0);
    }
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

#[cfg(all(test, feature = "debug-tools"))]
pub(super) fn add_pointer_test(app: &mut App) {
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
    buttons: Query<(&Choice, &bevy::ui::UiGlobalTransform)>,
    hint: Query<&Text, With<Hint>>,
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
        8 | 15 | 25 => {
            let text = &hint.single().unwrap().0;
            assert!(
                text.starts_with(match *frame {
                    15 => "Hosting",
                    25 => "Joining",
                    _ => HELP,
                }),
                "{text}"
            );
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/menu-{}.png", *frame)));
        }
        _ => {}
    }
}
