use bevy::prelude::*;
use game_core::ReadActions;
use game_desktop::{Environment, GameFiles};
use game_rpg::CourtyardPlugin;
use game_sessions::{Controls, SessionPhase};

const FILES: GameFiles = GameFiles {
    root: env!("CARGO_MANIFEST_DIR"),
    shared_assets: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/shared"),
};

fn main() -> AppExit {
    game_desktop::run(build())
}

fn build() -> Result<App, String> {
    let mut app = FILES.app("RPG Courtyard", CourtyardPlugin)?;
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
        let rendering = FILES.presentation(&mut app);
        app.add_plugins(FILES.asset_plugin())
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
        FILES.check().unwrap();
    }
}
