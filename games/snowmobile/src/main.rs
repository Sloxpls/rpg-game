use bevy::prelude::*;
use game_camera::{CameraTarget, CheckSightLine, OrbitPlugin, SightLine};
use game_core::{ReadActions, SpawnPlayer};
use game_rendering::display::DisplayPlugin;
use game_sessions::{Controls, LobbyMenuPlugin, LocalActor, SessionPhase, StartMode};
use game_snowmobile::CoursePlugin;

fn main() -> AppExit {
    match run() {
        Ok(exit) => exit,
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}

fn run() -> Result<AppExit, String> {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
    let orbit = OrbitPlugin::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/camera.ron"))?;
    let display = DisplayPlugin::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/window.ron"))?;
    let mut app = App::new();
    app.insert_resource(StartMode::parse(std::env::args_os().skip(1))?);
    let presentation = game_rendering::PresentationPlugin::with_shared_assets(
        &mut app,
        assets,
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/shared"),
    );
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: assets.into(),
                ..default()
            })
            .set(display.window(true))
            .set(display.image_plugin()),
    )
    .add_plugins((
        display,
        CoursePlugin,
        LobbyMenuPlugin("Snowmobile Test Course"),
        orbit,
        presentation,
    ))
    .insert_resource(environment())
    .add_systems(Update, select_target.after(SpawnPlayer))
    .add_systems(
        PreUpdate,
        read_keys
            .in_set(ReadActions)
            .after(bevy::input::InputSystems)
            .run_if(in_state(SessionPhase::Playing)),
    )
    .add_systems(PostUpdate, clear_camera.in_set(CheckSightLine));
    Ok(app.run())
}

/// This game's own sky, fog and sun, independent of the engine defaults.
fn environment() -> game_rendering::Environment {
    game_rendering::Environment {
        sky: Color::srgb(0.55, 0.79, 0.96),
        fog: FogFalloff::Linear {
            start: 20.,
            end: 54.,
        },
        sun: Transform::from_xyz(5., 8., 3.).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    }
}

fn select_target(mut commands: Commands, actors: Query<Entity, Added<LocalActor>>) {
    for entity in &actors {
        commands.entity(entity).insert(CameraTarget);
    }
}

fn clear_camera(scene: game_physics::SceneQuery, mut line: ResMut<SightLine>) {
    line.obstruction = Dir3::new(line.offset).ok().and_then(|direction| {
        scene
            .sphere(line.pivot, direction, line.offset.length(), 0.35)
            .map(|hit| hit.distance)
    });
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
        DisplayPlugin::load("config/window.ron").unwrap();
        OrbitPlugin::load("config/camera.ron").unwrap();
        let problems = game_rendering::check_materials("assets", "../../assets/shared");
        assert!(problems.is_empty(), "{problems:#?}");
    }
}
