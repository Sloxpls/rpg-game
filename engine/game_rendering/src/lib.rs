mod assets;
use assets::AssetRoots;
pub mod display;
mod environment;
#[cfg(feature = "gpu-timing")]
pub mod gpu_time;
mod grass;
mod material;
#[cfg(feature = "gpu-timing")]
pub mod memory;
mod quality;
mod shader_preview;
mod sky;
mod terrain;
pub use assets::missing_assets;
pub use environment::Environment;
pub use material::check_materials;
pub use quality::{Preset, Quality};
pub use shader_preview::{SHADER_PREVIEW_PATH, ShaderPreviewPlugin};
pub use sky::sky_dome;

use bevy::prelude::*;
use game_core::{MainCamera, VerticalFov};
pub use grass::GrassPlugin;
use std::path::PathBuf;

pub struct PresentationPlugin {
    asset_root: AssetRoots,
}

impl Default for PresentationPlugin {
    fn default() -> Self {
        Self::with_asset_root("assets")
    }
}

impl PresentationPlugin {
    /// Register the default file reader before adding Bevy's AssetPlugin.
    /// Pass absolute directories so material definitions and Bevy use identical roots.
    pub fn with_shared_assets(app: &mut App, local: &str, shared: impl Into<PathBuf>) -> Self {
        Self {
            asset_root: AssetRoots::register(app, local, shared.into()),
        }
    }

    pub fn with_asset_root(root: impl Into<PathBuf>) -> Self {
        Self {
            asset_root: AssetRoots::local(root.into()),
        }
    }
}

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Quality>()
            .init_resource::<Environment>()
            .insert_resource(material::Palette::new(self.asset_root.clone()))
            .add_systems(Startup, (setup, quality::scale_output).chain())
            .add_systems(
                Update,
                (
                    (quality::update, quality::scale_output).run_if(resource_changed::<Quality>),
                    quality::resize,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                lens.run_if(resource_exists_and_changed::<VerticalFov>),
            )
            .add_systems(Update, material::draw_blocks.before(material::settle))
            .add_systems(Update, terrain::draw.before(material::settle))
            .add_systems(Update, material::settle);
        #[cfg(debug_assertions)]
        app.add_systems(Update, material::refresh.before(material::settle));
    }
}

/// Follow a field of view that the player changes.
fn lens(fov: Res<VerticalFov>, mut cameras: Query<&mut Projection, With<MainCamera>>) {
    for mut projection in &mut cameras {
        if let Projection::Perspective(lens) = &mut *projection {
            lens.fov = fov.0;
        }
    }
}

fn setup(
    mut commands: Commands,
    fov: Option<Res<VerticalFov>>,
    quality: Res<Quality>,
    environment: Res<Environment>,
    device: Option<Res<bevy::render::renderer::RenderDevice>>,
) {
    commands.insert_resource(ClearColor(environment.sky));
    let mut lens = PerspectiveProjection::default();
    if let Some(fov) = fov {
        lens.fov = fov.0;
    }
    let mut camera = commands.spawn((
        MainCamera,
        Camera3d::default(),
        quality.msaa,
        Projection::Perspective(lens),
        DistanceFog {
            color: environment.sky,
            directional_light_color: environment.fog_glow,
            directional_light_exponent: 12.,
            falloff: environment.fog.clone(),
        },
        AmbientLight {
            color: environment.ambient_color,
            brightness: environment.ambient_brightness,
            ..default()
        },
        environment.camera,
    ));
    quality::configure_camera(&quality, &mut camera, device.as_deref());
    if quality.shadow_size > 0 {
        commands.insert_resource(bevy::light::DirectionalLightShadowMap {
            size: quality.shadow_size,
        });
    }
    commands.spawn((
        quality::Sun,
        DirectionalLight {
            color: environment.sun_color,
            illuminance: environment.sun_lux,
            shadow_maps_enabled: quality.shadow_size > 0,
            ..default()
        },
        environment.sun,
    ));
}

/// The file of a model under an asset directory.
pub fn model_path(id: &str) -> String {
    format!("models/{id}.glb")
}

/// Resolve the first scene of an authored model under the shared asset root.
pub fn model_scene(server: &AssetServer, id: &str) -> WorldAssetRoot {
    assert!(game_core::valid_id(id));
    WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(model_path(id))))
}
