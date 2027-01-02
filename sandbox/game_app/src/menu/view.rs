//! How the menu looks.
use super::*;
use bevy::{text::FontSize, ui::FocusPolicy};
use lobby::{HELP, OPTIONS};

#[derive(Component)]
pub(super) struct Choice(pub(super) usize);
/// Holds the lines of the menu, closer together on a long screen.
#[derive(Component)]
pub(super) struct Page;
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

fn button(i: usize, name: &str) -> impl Bundle {
    (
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
    )
}

pub(super) fn open(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(Phase::Menu),
            Page,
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
            for i in 0..OPTIONS.len().max(Line::COUNT) {
                root.spawn(button(i, ""));
            }
            root.spawn((
                MenuText::Hint,
                label(HELP, 15., ICE),
                TextLayout::justify(Justify::Center),
                Node {
                    margin: UiRect::top(px(12)),
                    // The volumes in the corner need the rest of a small window.
                    max_width: px(340),
                    ..default()
                },
            ));
        });
}

pub(super) fn draw(
    mut labels: Query<(&MenuText, &mut Text, &mut TextFont)>,
    (selection, settings, bindings): (Res<Selection>, Res<Settings>, Res<Bindings>),
    scale: Res<UiScale>,
    mut buttons: Query<(&Choice, &mut BackgroundColor, &mut BorderColor, &mut Node)>,
    mut page: Query<&mut Node, (With<Page>, Without<Choice>)>,
) {
    let s = &*selection;
    let status = s.status();
    let options = s.screen.options();
    let long = matches!(s.screen, Screen::Settings | Screen::Keys);
    let (gap, height, width, letters) = if long {
        (px(4), px(30), px(350), FontSize::Px(16.))
    } else {
        (px(10), px(48), px(340), FontSize::Px(20.))
    };
    for mut page in &mut page {
        if page.row_gap != gap {
            page.row_gap = gap;
        }
    }
    for (role, mut text, mut font) in &mut labels {
        if matches!(role, MenuText::Button(_)) && font.font_size != letters {
            font.font_size = letters;
        }
        let value = match role {
            MenuText::Heading => s.screen.title(),
            MenuText::Button(index) if long && *index < s.screen.count() => {
                &settings.label(Line::at(s.screen, *index), &bindings, scale.0)
            }
            MenuText::Button(index) => options.get(*index).copied().unwrap_or(""),
            MenuText::Hint => &status,
        };
        if text.0 != value {
            text.0 = value.into();
        }
    }
    for (choice, mut bg, mut border, mut node) in &mut buttons {
        let display = if choice.0 < s.screen.count() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if node.height != height {
            node.height = height;
            node.width = width;
        }
        mark(choice.0 == s.index, &mut bg, &mut border);
    }
}

fn mark(active: bool, bg: &mut Mut<BackgroundColor>, border: &mut Mut<BorderColor>) {
    bg.set_if_neq(BackgroundColor(if active {
        Color::srgb(0.12, 0.34, 0.5)
    } else {
        NORMAL
    }));
    border.set_if_neq(BorderColor::all(if active { ICE } else { NORMAL }));
}

/// The question over the game.
#[derive(Component)]
pub(super) struct Question;

pub(super) fn ask(
    mut commands: Commands,
    pause: Res<Pause>,
    net: Option<Res<NetworkPlay>>,
    shown: Query<Entity, With<Question>>,
    mut buttons: Query<(&Choice, &mut BackgroundColor, &mut BorderColor)>,
) {
    let Some(index) = pause.marked() else {
        for question in &shown {
            commands.entity(question).despawn();
        }
        return;
    };
    for (choice, mut bg, mut border) in &mut buttons {
        mark(choice.0 == index, &mut bg, &mut border);
    }
    if !shown.is_empty() {
        return;
    }
    let (about, options) = pause::question(net.as_deref());
    commands
        .spawn((
            Question,
            DespawnOnExit(Phase::Sandbox),
            // Above the map, the backpack and its tooltip.
            GlobalZIndex(200),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(10),
                ..default()
            },
            BackgroundColor(DARK.with_alpha(0.82)),
        ))
        .with_children(|root| {
            // With the text on top, the released cursor appears over Resume, in the middle.
            root.spawn(label("Leave the game?", 42., Color::WHITE));
            root.spawn((
                label(about, 17., ICE),
                Node {
                    margin: UiRect::bottom(px(14)),
                    max_width: percent(90),
                    ..default()
                },
            ));
            for (i, name) in options.into_iter().enumerate() {
                root.spawn(button(i, name));
            }
        });
}
