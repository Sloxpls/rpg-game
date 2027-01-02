use super::Panel;
use bevy::{prelude::*, text::FontSize, ui::RelativeCursorPosition};
use game_app::{
    avatar::{Garment, Outfit},
    preferences,
};
use game_world::Phase;
use std::path::PathBuf;

#[derive(Resource)]
pub(super) struct WardrobeFile(pub(super) PathBuf);

pub(super) fn restore(file: Option<Res<WardrobeFile>>, mut outfit: ResMut<Outfit>) {
    let Some(file) = file else { return };
    match preferences::load(&file.0, |_| Ok(())) {
        Ok(Some(saved)) => *outfit = saved,
        Ok(None) => {}
        Err(error) => warn!("Could not read wardrobe preferences: {error}"),
    }
}

/// Whether the wardrobe owns this frame, including the key that closes it.
pub(super) fn claim(panel: &mut Panel, keys: &ButtonInput<KeyCode>) -> bool {
    let toggle = keys.just_pressed(KeyCode::KeyO);
    if panel.wardrobe {
        panel.wardrobe = !toggle && !keys.just_pressed(KeyCode::Escape);
        return true;
    }
    if toggle && !panel.open && panel.showroom.is_none() {
        panel.wardrobe = true;
        return true;
    }
    false
}

#[derive(Component)]
pub(super) struct Wardrobe;

#[derive(Component)]
pub(super) enum Choice {
    Wear(Garment),
    Close,
}

const ICE: Color = Color::srgb(0.69, 0.87, 0.98);
const GOLD: Color = Color::srgb(1., 0.78, 0.35);

fn text(value: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

fn button(choice: Choice, label: &str) -> impl Bundle {
    (
        RelativeCursorPosition::default(),
        choice,
        Node {
            padding: UiRect::axes(px(8), px(6)),
            border: UiRect::all(px(1)),
            ..default()
        },
        BackgroundColor::default(),
        BorderColor::default(),
        children![text(label, 15., Color::WHITE)],
    )
}

pub(super) fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Wardrobe,
            DespawnOnExit(Phase::Sandbox),
            GlobalZIndex(115),
            Visibility::Hidden,
            BackgroundColor(Color::srgba(0.02, 0.07, 0.11, 0.96)),
            Node {
                position_type: PositionType::Absolute,
                top: px(22),
                right: px(22),
                width: px(310),
                max_width: percent(86),
                padding: UiRect::all(px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(7),
                ..default()
            },
        ))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                children![
                    text("Wardrobe", 22., Color::WHITE),
                    button(Choice::Close, "Close"),
                ],
            ));
            for (slot, options) in [
                ("Headwear", Garment::HEADWEAR.as_slice()),
                ("Jacket", Garment::JACKETS.as_slice()),
                ("Pants", Garment::PANTS.as_slice()),
                ("Gloves", Garment::GLOVES.as_slice()),
                ("Boots", Garment::BOOTS.as_slice()),
            ] {
                panel.spawn(text(slot, 15., ICE));
                panel
                    .spawn(Node {
                        column_gap: px(6),
                        ..default()
                    })
                    .with_children(|row| {
                        for &garment in options {
                            row.spawn(button(Choice::Wear(garment), garment.label()));
                        }
                    });
            }
            panel.spawn(text("Backpack   -   Empty", 15., ICE));
        });
}

pub(super) fn select(
    mut panel: ResMut<Panel>,
    mouse: Res<ButtonInput<MouseButton>>,
    choices: Query<(&Choice, &RelativeCursorPosition)>,
    mut outfit: ResMut<Outfit>,
    file: Option<Res<WardrobeFile>>,
) {
    if !panel.wardrobe || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some((choice, _)) = choices.iter().find(|(_, pointer)| pointer.cursor_over()) else {
        return;
    };
    match *choice {
        Choice::Close => panel.wardrobe = false,
        Choice::Wear(garment) => {
            let selected = garment.select(*outfit);
            if outfit.set_if_neq(selected)
                && let Some(file) = &file
                && let Err(error) = preferences::save(&file.0, &selected)
            {
                warn!("Could not save wardrobe preferences: {error}");
            }
        }
    }
}

pub(super) fn draw(
    panel: Res<Panel>,
    outfit: Res<Outfit>,
    mut roots: Query<&mut Visibility, With<Wardrobe>>,
    mut choices: Query<(
        &Choice,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    for mut visibility in &mut roots {
        visibility.set_if_neq(if panel.wardrobe {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if !panel.wardrobe {
        return;
    }
    for (choice, pointer, mut fill, mut border) in &mut choices {
        let selected = matches!(*choice, Choice::Wear(garment) if garment.worn(*outfit));
        let hovered = pointer.cursor_over();
        let color = match (selected, hovered) {
            (true, _) => Color::srgb(0.24, 0.22, 0.17),
            (false, true) => Color::srgb(0.15, 0.25, 0.32),
            (false, false) => Color::srgb(0.09, 0.16, 0.21),
        };
        fill.set_if_neq(BackgroundColor(color));
        border.set_if_neq(BorderColor::all(if selected { GOLD } else { Color::NONE }));
    }
}

#[test]
fn wardrobe_has_its_own_toggle_and_leaves_drop_fish_alone() {
    let mut keys = ButtonInput::default();
    let mut panel = Panel::default();
    keys.press(KeyCode::KeyG);
    assert!(!claim(&mut panel, &keys));
    keys.press(KeyCode::KeyO);
    panel.open = true;
    assert!(!claim(&mut panel, &keys));
    panel.open = false;
    assert!(claim(&mut panel, &keys));
    assert!(panel.wardrobe);
    keys.clear();
    keys.press(KeyCode::Escape);
    assert!(claim(&mut panel, &keys));
    assert!(!panel.wardrobe);
}
