mod avatar;
#[cfg(feature = "gpu-timing")]
pub mod gpu_time;
mod grass;
mod material;
mod quality;
mod shader_preview;
pub use quality::Quality;
pub use shader_preview::{SHADER_PREVIEW_PATH, ShaderPreviewPlugin};

pub use avatar::AvatarPlugin;
use bevy::prelude::*;
use game_core::{MainCamera, VerticalFov};
pub use grass::GrassPlugin;
use std::path::PathBuf;

const SKY: Color = Color::srgb(0.55, 0.79, 0.96);

pub struct PresentationPlugin {
    asset_root: PathBuf,
}

impl Default for PresentationPlugin {
    fn default() -> Self {
        Self::with_asset_root("assets")
    }
}

impl PresentationPlugin {
    pub fn with_asset_root(root: impl Into<PathBuf>) -> Self {
        Self {
            asset_root: root.into(),
        }
    }
}

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Quality>()
            .insert_resource(ClearColor(SKY))
            .insert_resource(material::Palette::new(self.asset_root.clone()))
            .add_systems(Startup, (setup, quality::scale_output).chain())
            .add_systems(Update, quality::resize)
            .add_systems(Update, material::draw_blocks.before(material::settle))
            .add_systems(Update, material::settle);
        #[cfg(debug_assertions)]
        app.add_systems(Update, material::refresh.before(material::settle));
    }
}

fn setup(
    mut commands: Commands,
    fov: Option<Res<VerticalFov>>,
    quality: Res<Quality>,
    device: Option<Res<bevy::render::renderer::RenderDevice>>,
) {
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
            color: SKY,
            falloff: FogFalloff::Linear {
                start: 20.,
                end: 54.,
            },
            ..default()
        },
        Transform::from_xyz(8., 7., 11.).looking_at(Vec3::Y, Vec3::Y),
    ));
    quality::configure_camera(&quality, &mut camera, device.as_deref());
    if quality.shadow_size > 0 {
        commands.insert_resource(bevy::light::DirectionalLightShadowMap {
            size: quality.shadow_size,
        });
    }
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: quality.shadow_size > 0,
            ..default()
        },
        Transform::from_xyz(5., 8., 3.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
