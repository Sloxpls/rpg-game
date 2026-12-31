use bevy::prelude::*;
use game_core::{Block, read_ron, valid_id};
use std::collections::HashMap;

pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Palette>()
            .add_systems(Startup, setup)
            .add_systems(Update, draw_blocks);
        #[cfg(debug_assertions)]
        app.add_systems(Update, refresh);
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(8., 7., 11.).looking_at(Vec3::Y, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(5., 8., 3.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

#[derive(Resource, Default)]
struct Palette(HashMap<String, Handle<StandardMaterial>>);

fn color(id: &str) -> Result<Color, String> {
    if !valid_id(id) {
        return Err(format!("Invalid material ID: {id}"));
    }
    let path = format!("assets/materials/{id}.ron");
    let rgb: [f32; 3] = read_ron(&path)?;
    if !rgb.iter().all(|v| (0.0..=1.0).contains(v)) {
        return Err(format!("{path}: expected sRGB channels in 0..=1"));
    }
    Ok(Color::srgb(rgb[0], rgb[1], rgb[2]))
}

fn draw_blocks(
    mut commands: Commands,
    blocks: Query<(Entity, &Block), Added<Block>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut palette: ResMut<Palette>,
) {
    for (entity, block) in &blocks {
        let handle = palette.0.entry(block.material.clone()).or_insert_with(|| {
            let base_color = color(&block.material).unwrap_or_else(|e| {
                warn!("{e}. Using fallback material");
                Color::srgb(1., 0., 1.)
            });
            materials.add(StandardMaterial {
                base_color,
                ..default()
            })
        });
        commands.entity(entity).insert((
            Mesh3d(meshes.add(Cuboid::from_size(block.size))),
            MeshMaterial3d(handle.clone()),
        ));
    }
}

#[cfg(debug_assertions)]
fn refresh(
    time: Res<Time>,
    mut elapsed: Local<f32>,
    palette: Res<Palette>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut failures: Local<HashMap<String, String>>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 1.0 {
        return;
    }
    *elapsed = 0.0;
    for (id, handle) in &palette.0 {
        match color(id) {
            Ok(value) => {
                failures.remove(id);
                if let Some(mut material) = materials.get_mut(handle)
                    && material.base_color != value
                {
                    material.base_color = value;
                }
            }
            Err(e) => {
                if failures.get(id) != Some(&e) {
                    warn!("{e}. Keeping previous material");
                    failures.insert(id.clone(), e);
                }
            }
        }
    }
}

#[test]
fn shipped_materials_are_valid() {
    for id in ["floor", "sample"] {
        let path = format!("../../assets/materials/{id}.ron");
        let rgb: [f32; 3] = read_ron(&path).unwrap();
        assert!(rgb.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}
