//! Mixes the materials of a terrain's layers in one shader.
use crate::material::Palette;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, PbrPlugin},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use game_core::terrain::LAYERS;

pub(super) type Mixed = ExtendedMaterial<StandardMaterial, Mix>;

/// Layers give their color, color texture and roughness. Reliefs are left out, because every layer
/// would need its own.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub(super) struct Mix {
    /// Color, and roughness in the last part.
    #[uniform(100)]
    surface: [Vec4; LAYERS],
    #[texture(101)]
    #[sampler(102)]
    first: Option<Handle<Image>>,
    #[texture(103)]
    #[sampler(104)]
    second: Option<Handle<Image>>,
    #[texture(105)]
    #[sampler(106)]
    third: Option<Handle<Image>>,
}

impl MaterialExtension for Mix {
    fn fragment_shader() -> ShaderRef {
        "embedded://game_rendering/terrain/layers.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        Self::fragment_shader()
    }
}

/// The materials a mixed one is made of, the base first.
#[derive(Component)]
pub(super) struct Mixture {
    parts: Vec<Handle<StandardMaterial>>,
    pub(super) shown: Handle<Mixed>,
}

impl Mixture {
    pub(super) fn new<'a>(
        ids: impl Iterator<Item = &'a String>,
        palette: &mut Palette,
        materials: &mut Assets<StandardMaterial>,
        mixed: &mut Assets<Mixed>,
        server: &AssetServer,
    ) -> Self {
        let parts: Vec<_> = ids
            .map(|id| palette.handle(id, materials, server))
            .collect();
        let shown = mixed.add(mix(&parts, materials));
        Self { parts, shown }
    }
}

fn mix(parts: &[Handle<StandardMaterial>], materials: &Assets<StandardMaterial>) -> Mixed {
    let part = |k: usize| parts.get(k).and_then(|part| materials.get(part));
    let base = StandardMaterial {
        normal_map_texture: None,
        depth_map: None,
        ..part(0).cloned().unwrap_or_default()
    };
    let picture = |k| part(k).and_then(|part| part.base_color_texture.clone());
    let extension = Mix {
        surface: std::array::from_fn(|k| {
            part(k + 1).map_or(Vec4::ONE, |part| {
                let color = part.base_color.to_linear().to_vec3();
                color.extend(part.perceptual_roughness)
            })
        }),
        first: picture(1),
        second: picture(2),
        third: picture(3),
    };
    Mixed { base, extension }
}

/// Materials change when their textures have loaded, and when their files change.
fn follow(
    mut changes: MessageReader<AssetEvent<StandardMaterial>>,
    grounds: Query<&Mixture>,
    materials: Res<Assets<StandardMaterial>>,
    mut mixed: ResMut<Assets<Mixed>>,
) {
    let changed: Vec<_> = changes
        .read()
        .filter_map(|change| match change {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    for ground in &grounds {
        if ground.parts.iter().any(|part| changed.contains(&part.id()))
            && let Some(mut shown) = mixed.get_mut(&ground.shown)
        {
            *shown = mix(&ground.parts, &materials);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    // Tests without a renderer keep the base material.
    if app.is_plugin_added::<PbrPlugin>() {
        bevy::asset::embedded_asset!(app, "layers.wesl");
        app.add_plugins(MaterialPlugin::<Mixed>::default())
            .add_systems(Update, follow);
    }
}

#[test]
fn every_layer_reaches_the_shader() {
    let mut materials = Assets::<StandardMaterial>::default();
    let mut add = |red: f32, roughness: f32| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(red, 0., 0.),
            perceptual_roughness: roughness,
            base_color_texture: Some(Handle::default()),
            normal_map_texture: Some(Handle::default()),
            ..default()
        })
    };
    let parts = [add(0.1, 0.2), add(0.3, 0.4), add(0.5, 0.6)];
    let Mixed { base, extension } = mix(&parts, &materials);
    assert_eq!(base.perceptual_roughness, 0.2);
    assert!(base.normal_map_texture.is_none());
    let surface = extension.surface.map(|part| [part.x, part.w]);
    assert_eq!(surface, [[0.3, 0.4], [0.5, 0.6], [1., 1.]]);
    assert!(extension.first.is_some() && extension.second.is_some());
    assert!(extension.third.is_none());
}
