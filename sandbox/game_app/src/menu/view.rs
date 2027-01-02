//! How the menu looks.
use super::*;
use bevy::{text::FontSize, ui::FocusPolicy};
use lobby::{HELP, OPTIONS};

#[derive(Component)]
pub(super) struct Choice(pub(super) usize);
#[derive(Component)]
pub(super) enum MenuText {
    Heading,
    Button(usize),
    Hint,
}
const ICE: Color = Color::srgb(0.55, 0.87, 1.);
const DARK: Color = Color::srgb(0.04, 0.09, 0.16);
const NORMAL: Color = Color::srgb(0.10, 0.19, 0.29);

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

pub(super) fn open(mut commands: Commands) {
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

pub(super) fn draw(
    mut labels: Query<(&MenuText, &mut Text)>,
    selection: Res<Selection>,
    mut buttons: Query<(&Choice, &mut BackgroundColor, &mut BorderColor, &mut Node)>,
) {
    let s = &*selection;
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
    for (choice, mut bg, mut border, mut node) in &mut buttons {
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
