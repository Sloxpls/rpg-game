use bevy::prelude::*;
use game_core::ReadActions;
use game_desktop::{Environment, GameFiles};
use game_sessions::{Controls, SessionPhase};
use game_snowmobile::CoursePlugin;

const FILES: GameFiles = GameFiles {
    root: env!("CARGO_MANIFEST_DIR"),
    shared_assets: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/shared"),
};

fn main() -> AppExit {
    game_desktop::run(build())
}

fn build() -> Result<App, String> {
    let mut app = FILES.app("Snowmobile Test Course", CoursePlugin)?;
    app.insert_resource(environment()).add_systems(
        PreUpdate,
        read_keys
            .in_set(ReadActions)
            .after(bevy::input::InputSystems)
            .run_if(in_state(SessionPhase::Playing)),
    );
    Ok(app)
}

/// This game's own sky, fog and sun, independent of the engine defaults.
fn environment() -> Environment {
    Environment {
        sky: Color::srgb(0.55, 0.79, 0.96),
        fog: FogFalloff::Linear {
            start: 20.,
            end: 54.,
        },
        sun: Transform::from_xyz(5., 8., 3.).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    }
}

fn read_keys(keys: Res<ButtonInput<KeyCode>>, mut input: ResMut<Controls>) {
    let axis =
        |positive, negative| f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative));
    *input = Controls {
        drive: axis(KeyCode::KeyW, KeyCode::KeyS),
        turn: axis(KeyCode::KeyD, KeyCode::KeyA),
        brake: keys.pressed(KeyCode::Space),
        ..default()
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_materials_are_valid() {
        FILES.check().unwrap();
    }
}
