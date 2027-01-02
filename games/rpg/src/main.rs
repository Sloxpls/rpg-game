use bevy::prelude::*;
use game_camera::{CameraTarget, CheckSightLine, OrbitPlugin, SightLine};
use game_core::{ReadActions, SpawnPlayer};
use game_rendering::display::DisplayPlugin;
use game_rpg::CourtyardPlugin;
use game_sessions::{Controls, LobbyMenuPlugin, LocalActor, SessionPhase, StartMode};

fn main() -> AppExit {
    match run() {
        Ok(exit) => exit,
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");

fn presentation(app: &mut App) -> game_rendering::PresentationPlugin {
    game_rendering::PresentationPlugin::with_shared_assets(
        app,
        ASSETS,
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/shared"),
    )
}

fn run() -> Result<AppExit, String> {
    let orbit = OrbitPlugin::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/camera.ron"))?;
    let display = DisplayPlugin::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/window.ron"))?;
    let mut app = App::new();
    app.insert_resource(StartMode::parse(std::env::args_os().skip(1))?);
    let presentation = presentation(&mut app);
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: ASSETS.into(),
                ..default()
            })
            .set(display.window(true))
            .set(display.image_plugin()),
    )
    .add_plugins((
        display,
        CourtyardPlugin,
        LobbyMenuPlugin("RPG Courtyard"),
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

fn read_keys(keys: Res<ButtonInput<KeyCode>>, mut actions: ResMut<Controls>) {
    let axis =
        |positive, negative| f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative));
    *actions = Controls {
        drive: axis(KeyCode::KeyW, KeyCode::KeyS),
        turn: axis(KeyCode::KeyD, KeyCode::KeyA),
        sprint: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        jump: keys.just_pressed(KeyCode::Space),
        ..default()
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    // A standalone scene using this game's asset roots without its world or a GPU.
    #[test]
    fn standalone_scene_combines_local_and_shared_assets() {
        use game_core::{BoxSize, SurfaceMaterial, grid::ChunkGrid};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let rendering = presentation(&mut app);
        app.add_plugins(AssetPlugin {
            file_path: ASSETS.into(),
            ..default()
        })
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .add_plugins(rendering);
        let grid = ChunkGrid::new(12);
        let blocks = [
            ("courtyard", [0.27, 0.39, 0.23]),
            ("stone", [0.53, 0.48, 0.39]),
            ("snowpack", [0.84, 0.89, 0.96]),
        ];
        let entities: Vec<_> = blocks
            .into_iter()
            .enumerate()
            .map(|(i, (id, rgb))| {
                let at = grid.origin(IVec2::new(i as i32, 0));
                let entity = app
                    .world_mut()
                    .spawn((at, BoxSize(Vec3::ONE), SurfaceMaterial(id.into())))
                    .id();
                (entity, rgb)
            })
            .collect();
        app.update();
        let world = app.world();
        for (entity, [r, g, b]) in entities {
            let handle = world
                .get::<MeshMaterial3d<StandardMaterial>>(entity)
                .unwrap();
            let material = world
                .resource::<Assets<StandardMaterial>>()
                .get(&handle.0)
                .unwrap();
            assert_eq!(material.base_color, Color::srgb(r, g, b));
        }
    }

    #[test]
    fn settings_and_materials_are_valid() {
        DisplayPlugin::load("config/window.ron").unwrap();
        OrbitPlugin::load("config/camera.ron").unwrap();
        let problems = game_rendering::check_materials("assets", "../../assets/shared");
        assert!(problems.is_empty(), "{problems:#?}");
    }
}
