//! A few lines of text in the corner during play.
use bevy::{prelude::*, text::FontSize};
use game_sessions::SessionPhase;

/// What the corner says. The game writes it, and an empty text shows nothing.
#[derive(Resource, Default)]
pub struct Hud(pub String);

#[derive(Component)]
struct Corner;

fn open(mut commands: Commands) {
    commands.spawn((
        Corner,
        DespawnOnExit(SessionPhase::Playing),
        Text::default(),
        TextFont {
            font_size: FontSize::Px(22.),
            ..default()
        },
        // Readable on snow as well as in the dark.
        BackgroundColor(Color::srgba(0.02, 0.05, 0.08, 0.72)),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            bottom: px(20),
            padding: UiRect::axes(px(14), px(10)),
            ..default()
        },
    ));
}

fn write(hud: Res<Hud>, mut corner: Query<(&mut Text, &mut Visibility), With<Corner>>) {
    for (mut text, mut visibility) in &mut corner {
        if text.0 != hud.0 {
            text.0.clone_from(&hud.0);
            *visibility = if hud.0.is_empty() {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Hud>()
        .add_systems(OnEnter(SessionPhase::Playing), open)
        .add_systems(PostUpdate, write.before(bevy::ui::UiSystems::Prepare));
}
