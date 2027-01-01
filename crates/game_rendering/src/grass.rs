use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoCpuCulling,
    prelude::*,
    render::{
        RenderApp, batching::gpu_preprocessing::GpuPreprocessingSupport,
        render_resource::PrimitiveTopology,
    },
};
use game_core::{BoxSize, SurfaceMaterial};

#[derive(Resource, Default)]
struct GpuGrassCulling(bool);

pub struct GrassPlugin;
impl Plugin for GrassPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpuGrassCulling>()
            .add_systems(Update, plant);
    }

    fn finish(&self, app: &mut App) {
        // The PBR plugin initializes preprocessing support during plugin finalization.
        let enabled = app
            .get_sub_app(RenderApp)
            .and_then(|render| render.world().get_resource::<GpuPreprocessingSupport>())
            .is_some_and(GpuPreprocessingSupport::is_culling_supported);
        app.insert_resource(GpuGrassCulling(enabled));
    }
}

fn plant(
    culling: Res<GpuGrassCulling>,
    mut commands: Commands,
    blocks: Query<(Entity, &BoxSize, &SurfaceMaterial), Added<SurfaceMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (ground, size, material) in &blocks {
        if material.0 != "grass" {
            continue;
        }
        let tile = meshes.add(grass_tile());
        let mat = materials.add(StandardMaterial {
            cull_mode: None,
            perceptual_roughness: 1.,
            ..default()
        });
        let nx = (size.0.x / 10.).ceil() as usize;
        let nz = (size.0.z / 10.).ceil() as usize;
        let dx = size.0.x / nx as f32;
        let dz = size.0.z / nz as f32;
        for i in 0..nx {
            for j in 0..nz {
                let x = (i as f32 + 0.5) * dx - size.0.x * 0.5;
                let z = (j as f32 + 0.5) * dz - size.0.z * 0.5;
                commands
                    .spawn((
                        ChildOf(ground),
                        Mesh3d(tile.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_xyz(x, size.0.y * 0.5, z).with_scale(Vec3::new(
                            dx / 10.,
                            1.,
                            dz / 10.,
                        )),
                    ))
                    .insert_if(NoCpuCulling, || culling.0);
            }
        }
    }
}

// One repeatable ten-metre patch. Each tuft shares a root and fans out at the tips.
fn grass_tile() -> Mesh {
    let mut seed = 43_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f32 / u32::MAX as f32
    };
    let mut points = Vec::new();
    let mut colors = Vec::new();
    for _ in 0..650 {
        let x = random() * 9.7 - 4.85;
        let z = random() * 9.7 - 4.85;
        let h = 0.045 + random() * 0.115;
        let glow = random() * 0.28;
        for i in 0..3 {
            let (s, c) = (i as f32 * 2.094 + x).sin_cos();
            points.extend([
                [x - 0.025 * c, 0., z - 0.025 * s],
                [x + 0.025 * c, 0., z + 0.025 * s],
                [x + 0.085 * s, h, z - 0.085 * c],
            ]);
            let base = [0.055, 0.18, 0.025, 1.];
            colors.extend([base, base, [0.26 + glow, 0.52 + glow, 0.08, 1.]]);
        }
    }
    let normals = vec![[0., 1., 0.]; points.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

#[test]
fn only_full_gpu_culling_skips_cpu_tests_for_grass() {
    use bevy::{app::SubApp, render::batching::gpu_preprocessing::GpuPreprocessingMode};

    for (mode, expected) in [
        (GpuPreprocessingMode::None, false),
        (GpuPreprocessingMode::PreprocessingOnly, false),
        (GpuPreprocessingMode::Culling, true),
    ] {
        let mut app = App::new();
        let mut render = SubApp::new();
        render.insert_resource(GpuPreprocessingSupport {
            max_supported_mode: mode,
        });
        app.insert_sub_app(RenderApp, render);
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_plugins(GrassPlugin);
        app.finish();
        app.cleanup();
        let ground = app
            .world_mut()
            .spawn((
                BoxSize(Vec3::new(20., 1., 10.)),
                SurfaceMaterial("grass".into()),
            ))
            .id();
        app.update();
        let world = app.world_mut();
        let mut patches = world.query_filtered::<Has<NoCpuCulling>, With<Mesh3d>>();
        assert_eq!(patches.iter(world).collect::<Vec<_>>(), vec![expected; 2]);
        assert!(world.get::<NoCpuCulling>(ground).is_none());
    }
}
