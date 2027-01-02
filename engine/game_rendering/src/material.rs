//! File-backed block materials. World content refers to stable IDs only.
use super::AssetRoots;
use bevy::{asset::LoadState, image::ImageLoaderSettings, prelude::*};
use game_core::{BoxSize, SurfaceMaterial, read_ron, valid_id};
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum OpacityMode {
    #[default]
    Opaque,
    Mask(f32),
    Blend,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Definition {
    base_color: [f32; 3],
    base_color_texture: Option<String>,
    normal_map_texture: Option<String>,
    flip_normal_map_y: bool,
    roughness: f32,
    metallic: f32,
    metallic_roughness_texture: Option<String>,
    occlusion_texture: Option<String>,
    depth_map_texture: Option<String>,
    parallax_depth_scale: f32,
    emissive: [f32; 3],
    emissive_texture: Option<String>,
    opacity: f32,
    alpha_mode: OpacityMode,
}

impl Default for Definition {
    fn default() -> Self {
        Self {
            base_color: [1.; 3],
            base_color_texture: None,
            normal_map_texture: None,
            flip_normal_map_y: false,
            roughness: 0.5,
            metallic: 0.,
            metallic_roughness_texture: None,
            occlusion_texture: None,
            depth_map_texture: None,
            parallax_depth_scale: 0.05,
            emissive: [0.; 3],
            emissive_texture: None,
            opacity: 1.,
            alpha_mode: OpacityMode::Opaque,
        }
    }
}

impl Definition {
    fn load(root: &AssetRoots, id: &str) -> Result<Self, String> {
        if !valid_id(id) {
            return Err(format!("Invalid material ID: {id}"));
        }
        let path = root.resolve(&Path::new("materials").join(format!("{id}.ron")));
        let path = path.to_str().ok_or("Material path must be UTF-8")?;
        // Keep the original tuple format. RON's struct and tuple encodings
        // are distinct; try the old format only if the new one cannot parse.
        let value = match read_ron::<Self>(path) {
            Ok(value) => value,
            Err(error) => Self {
                base_color: read_ron::<[f32; 3]>(path).map_err(|_| error)?,
                ..default()
            },
        };
        value
            .validate()
            .map_err(|error| format!("{path}: {error}"))?;
        Ok(value)
    }

    fn validate(&self) -> Result<(), String> {
        if !self.base_color.iter().all(|v| (0.0..=1.0).contains(v)) {
            return Err("expected base_color sRGB channels in 0..=1".into());
        }
        for (field, value) in [
            ("roughness", self.roughness),
            ("metallic", self.metallic),
            ("opacity", self.opacity),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!("expected {field} in 0..=1"));
            }
        }
        // Bound HDR values to keep ordinary material emission well within
        // the scene's floating-point color range. Values above 1 are valid.
        if !self.emissive.iter().all(|v| (0.0..=10_000.0).contains(v)) {
            return Err("expected emissive linear RGB channels in 0..=10000".into());
        }
        if let OpacityMode::Mask(cutoff) = self.alpha_mode
            && !(0.0..=1.0).contains(&cutoff)
        {
            return Err("expected alpha_mode mask cutoff in 0..=1".into());
        }
        // Keep the experiment in the shallow range recommended by Bevy.
        // Omit the depth map entirely to disable the extra shader work.
        if !(0.001..=0.1).contains(&self.parallax_depth_scale) {
            return Err("expected parallax_depth_scale in 0.001..=0.1".into());
        }
        for (field, id) in [
            ("base_color_texture", &self.base_color_texture),
            ("normal_map_texture", &self.normal_map_texture),
            (
                "metallic_roughness_texture",
                &self.metallic_roughness_texture,
            ),
            ("occlusion_texture", &self.occlusion_texture),
            ("depth_map_texture", &self.depth_map_texture),
            ("emissive_texture", &self.emissive_texture),
        ] {
            if id.as_ref().is_some_and(|id| !valid_id(id)) {
                return Err(format!(
                    "invalid {field} ID; expected lowercase ASCII letters, digits or underscores"
                ));
            }
        }
        Ok(())
    }

    fn material(&self, server: &AssetServer) -> StandardMaterial {
        StandardMaterial {
            base_color: Color::srgba(
                self.base_color[0],
                self.base_color[1],
                self.base_color[2],
                self.opacity,
            ),
            base_color_texture: texture(server, &self.base_color_texture, true),
            emissive: LinearRgba::rgb(self.emissive[0], self.emissive[1], self.emissive[2]),
            emissive_texture: texture(server, &self.emissive_texture, true),
            alpha_mode: match self.alpha_mode {
                OpacityMode::Opaque => AlphaMode::Opaque,
                OpacityMode::Mask(cutoff) => AlphaMode::Mask(cutoff),
                OpacityMode::Blend => AlphaMode::Blend,
            },
            normal_map_texture: texture(server, &self.normal_map_texture, false),
            flip_normal_map_y: self.flip_normal_map_y,
            perceptual_roughness: self.roughness,
            metallic: self.metallic,
            metallic_roughness_texture: texture(server, &self.metallic_roughness_texture, false),
            occlusion_texture: texture(server, &self.occlusion_texture, false),
            depth_map: texture(server, &self.depth_map_texture, false),
            parallax_depth_scale: self.parallax_depth_scale,
            ..default()
        }
    }
}

fn texture(server: &AssetServer, id: &Option<String>, srgb: bool) -> Option<Handle<Image>> {
    let id = id.as_ref()?;
    // AssetServer caches by path, not by color-space setting. Separate color
    // and data paths even if an author uses the same ID for both.
    let role = if srgb { "color" } else { "data" };
    Some(
        server
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| {
                settings.is_srgb = srgb;
            })
            .load(format!("textures/{role}/{id}.png")),
    )
}

fn fallback() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(1., 0., 1.),
        ..default()
    }
}

// Poll failed texture metadata only, allowing a repaired missing/corrupt PNG
// to be requested again without retrying and logging a permanent failure each frame.
type Stamp = Option<(Option<SystemTime>, u64)>;

fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path)
        .ok()
        .map(|meta| (meta.modified().ok(), meta.len()))
}

struct Entry {
    handle: Handle<StandardMaterial>,
    requested: Option<Definition>,
    pending: Option<StandardMaterial>,
    failed_texture: Option<(PathBuf, Stamp)>,
    error: Option<String>,
}

impl Entry {
    fn new(handle: Handle<StandardMaterial>) -> Self {
        Self {
            handle,
            requested: None,
            pending: None,
            failed_texture: None,
            error: None,
        }
    }

    fn warn(&mut self, id: &str, error: String) {
        if self.error.as_ref() != Some(&error) {
            warn!(module="game_rendering", content=%id, error=%error, "Keeping previous material or startup fallback");
        }
        self.error = Some(error);
    }

    fn request(&mut self, root: &AssetRoots, id: &str, server: &AssetServer) {
        match Definition::load(root, id) {
            Ok(definition) => {
                let retry = self
                    .failed_texture
                    .as_ref()
                    .is_some_and(|(path, old)| stamp(&root.resolve(path)) != *old);
                if self.requested.as_ref() != Some(&definition) || retry {
                    self.pending = Some(definition.material(server));
                    self.requested = Some(definition);
                    self.failed_texture = None;
                }
            }
            Err(error) => {
                self.requested = None;
                self.pending = None;
                self.failed_texture = None;
                self.warn(id, error);
            }
        }
    }

    fn settle(
        &mut self,
        root: &AssetRoots,
        id: &str,
        server: &AssetServer,
        materials: &mut Assets<StandardMaterial>,
    ) {
        let Some(candidate) = self.pending.take() else {
            return;
        };
        let mut waiting = false;
        for handle in [
            &candidate.base_color_texture,
            &candidate.normal_map_texture,
            &candidate.metallic_roughness_texture,
            &candidate.occlusion_texture,
            &candidate.depth_map,
            &candidate.emissive_texture,
        ]
        .into_iter()
        .flatten()
        {
            match server.load_state(handle.id()) {
                LoadState::Loaded => (),
                LoadState::Failed(error) => {
                    let path = server.get_path(handle.id());
                    if let Some(path) = &path {
                        let relative = path.path().to_owned();
                        self.failed_texture =
                            Some((relative.clone(), stamp(&root.resolve(&relative))));
                    }
                    self.warn(id, format!("texture {path:?}: {error}"));
                    return;
                }
                _ => waiting = true,
            }
        }
        if waiting {
            self.pending = Some(candidate);
        } else {
            if let Some(mut material) = materials.get_mut(&self.handle) {
                *material = candidate;
            }
            self.error = None;
            self.failed_texture = None;
        }
    }
}

#[derive(Resource)]
pub(super) struct Palette {
    root: AssetRoots,
    entries: HashMap<String, Entry>,
}

impl Palette {
    pub(super) fn new(root: AssetRoots) -> Self {
        Self {
            root,
            entries: HashMap::new(),
        }
    }
}

fn block_mesh(size: Vec3) -> Mesh {
    let mut mesh = Mesh::from(Cuboid::from_size(size));
    // Generate once for every block so a debug reload can add a normal map
    // without replacing the mesh or changing any collision data.
    if let Err(error) = mesh.generate_tangents() {
        warn!(module="game_rendering", %error, "Block tangents unavailable");
    }
    mesh
}

pub(super) fn draw_blocks(
    mut commands: Commands,
    blocks: Query<(Entity, &BoxSize, &SurfaceMaterial), Added<SurfaceMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
    mut palette: ResMut<Palette>,
) {
    let Palette { root, entries } = &mut *palette;
    for (entity, size, material) in &blocks {
        let entry = entries.entry(material.0.clone()).or_insert_with(|| {
            let mut entry = Entry::new(materials.add(fallback()));
            entry.request(root, &material.0, &server);
            entry
        });
        commands.entity(entity).insert((
            Mesh3d(meshes.add(block_mesh(size.0))),
            MeshMaterial3d(entry.handle.clone()),
        ));
    }
}

pub(super) fn settle(
    server: Res<AssetServer>,
    mut palette: ResMut<Palette>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Palette { root, entries } = &mut *palette;
    for (id, entry) in entries {
        entry.settle(root, id, &server, &mut materials);
    }
}

#[cfg(debug_assertions)]
pub(super) fn refresh(
    time: Res<Time<Real>>,
    mut elapsed: Local<f32>,
    server: Res<AssetServer>,
    mut palette: ResMut<Palette>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 1.0 {
        return;
    }
    *elapsed = 0.0;
    let Palette { root, entries } = &mut *palette;
    for (id, entry) in entries {
        entry.request(root, id, &server);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_override_fails_loudly_and_removal_restores_shared_material() {
        let local = std::env::temp_dir().join(format!("local-palette-{}", std::process::id()));
        let folder = local.join("materials");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("stone.ron");
        let mut app = App::new();
        let roots = AssetRoots::register(
            &mut app,
            local.to_str().unwrap(),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/shared"),
        );
        let stone = Definition::load(&roots, "stone").unwrap();
        assert_eq!(stone.base_color, [0.53, 0.48, 0.39]);
        assert_eq!(
            Definition::load(&roots, "snowpack").unwrap().base_color,
            [0.84, 0.89, 0.96]
        );
        std::fs::write(&path, "(0.1, 0.2, 0.3)").unwrap();
        assert_eq!(
            Definition::load(&roots, "stone").unwrap().base_color,
            [0.1, 0.2, 0.3]
        );
        for invalid in ["(", "(base_color: (2.0, 0.0, 0.0))"] {
            std::fs::write(&path, invalid).unwrap();
            assert!(
                Definition::load(&roots, "stone")
                    .unwrap_err()
                    .contains("stone.ron")
            );
        }
        std::fs::remove_file(path).unwrap();
        assert_eq!(Definition::load(&roots, "stone").unwrap(), stone);
        assert!(Definition::load(&roots, "../stone").is_err());
        assert!(Definition::load(&roots, "absent").is_err());
        std::fs::remove_dir(folder).unwrap();
        std::fs::remove_dir(local).unwrap();
    }

    #[test]
    fn shipped_legacy_materials_are_valid() {
        for id in ["floor", "sample", "grass"] {
            let def = Definition::load(&AssetRoots::local("../../assets".into()), id).unwrap();
            assert_eq!(def.roughness, 0.5);
            assert_eq!(def.metallic, 0.);
            assert!(def.base_color_texture.is_none());
            assert!(def.normal_map_texture.is_none());
            assert!(def.depth_map_texture.is_none());
            assert_eq!(def.emissive, [0.; 3]);
            assert!(def.emissive_texture.is_none());
            assert_eq!(def.opacity, 1.);
            assert_eq!(def.alpha_mode, OpacityMode::Opaque);
        }
    }

    #[test]
    fn validates_pbr_definition_and_preserves_legacy_tuple() {
        let root = std::env::temp_dir().join(format!("rpg-material-{}", std::process::id()));
        std::fs::create_dir_all(root.join("materials")).unwrap();
        let path = root.join("materials/fixture.ron");
        let roots = AssetRoots::local(root.clone());
        for invalid in [
            "(base_color: (0.0, 0.0, 2.0))",
            "(metallic: NaN)",
            "(roughness: -0.1)",
            "(base_color_texture: Some(\"../x\"))",
            "(normal_map_texture: Some(\"\"))",
            "(occlusion_texture: Some(\"a.png\"))",
            "(metallic_roughness_texture: Some(\"No\"))",
            "(depth_map_texture: Some(\"../depth\"))",
            "(parallax_depth_scale: 0.0)",
            "(parallax_depth_scale: 0.101)",
            "(parallax_depth_scale: NaN)",
            "(emissive: (-1.0, 0.0, 0.0))",
            "(emissive: (0.0, NaN, 0.0))",
            "(emissive: (10001.0, 0.0, 0.0))",
            "(emissive_texture: Some(\"../glow\"))",
            "(opacity: -0.01)",
            "(opacity: 1.01)",
            "(opacity: NaN)",
            "(alpha_mode: mask(-0.1))",
            "(alpha_mode: mask(1.1))",
            "(alpha_mode: mask(NaN))",
            "(alpha_mode: unknown)",
            "(unknown: true)",
            "(roughness:",
            "(0.0, -0.1, 0.0)",
        ] {
            std::fs::write(&path, invalid).unwrap();
            let err = Definition::load(&roots, "fixture").unwrap_err();
            assert!(err.contains("fixture.ron"), "{invalid}: {err}");
        }
        std::fs::write(&path, "(0.2, 0.3, 0.4)").unwrap();
        assert_eq!(
            Definition::load(&roots, "fixture").unwrap(),
            Definition {
                base_color: [0.2, 0.3, 0.4],
                ..default()
            }
        );
        std::fs::write(&path, "(base_color_texture: Some(\"tiles\"), normal_map_texture: Some(\"normal\"), metallic_roughness_texture: Some(\"orm\"), occlusion_texture: Some(\"orm\"), roughness: 1.0, metallic: 1.0, flip_normal_map_y: true)").unwrap();
        let def = Definition::load(&roots, "fixture").unwrap();
        assert_eq!(def.base_color, [1.; 3]);
        assert_eq!(def.base_color_texture.as_deref(), Some("tiles"));
        assert_eq!(def.normal_map_texture.as_deref(), Some("normal"));
        assert_eq!(def.metallic_roughness_texture, def.occlusion_texture);
        assert_eq!(def.roughness, 1.);
        assert_eq!(def.metallic, 1.);
        assert!(def.flip_normal_map_y);
        assert!(def.depth_map_texture.is_none());
        assert_eq!(def.parallax_depth_scale, 0.05);
        std::fs::write(
            &path,
            "(depth_map_texture: Some(\"tiles_depth\"), parallax_depth_scale: 0.08)",
        )
        .unwrap();
        let depth = Definition::load(&roots, "fixture").unwrap();
        assert_eq!(depth.depth_map_texture.as_deref(), Some("tiles_depth"));
        assert_eq!(depth.parallax_depth_scale, 0.08);
        std::fs::write(
            &path,
            "(emissive: (4.0, 0.5, 0.1), emissive_texture: Some(\"glow\"), opacity: 0.8, alpha_mode: mask(0.5))",
        )
        .unwrap();
        let surface = Definition::load(&roots, "fixture").unwrap();
        assert_eq!(surface.emissive, [4., 0.5, 0.1]);
        assert_eq!(surface.emissive_texture.as_deref(), Some("glow"));
        assert_eq!(surface.opacity, 0.8);
        assert_eq!(surface.alpha_mode, OpacityMode::Mask(0.5));
        std::fs::write(&path, "(opacity: 0.25, alpha_mode: blend)").unwrap();
        let blend = Definition::load(&roots, "fixture").unwrap();
        assert_eq!(blend.opacity, 0.25);
        assert_eq!(blend.alpha_mode, OpacityMode::Blend);
        assert!(Definition::load(&roots, "../fixture").is_err());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root.join("materials")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn generated_block_mesh_has_uvs_and_tangents() {
        use bevy::mesh::VertexAttributeValues;
        let mesh = block_mesh(Vec3::new(1., 2., 3.));
        assert!(mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_some());
        let Some(VertexAttributeValues::Float32x4(tangents)) =
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
        else {
            panic!("expected generated tangents");
        };
        assert_eq!(tangents.len(), 24);
        assert!(tangents.iter().flatten().all(|value| value.is_finite()));
    }
}
