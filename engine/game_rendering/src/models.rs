//! Models from files: where they are, what stands in for a broken one, and reloading.
use bevy::prelude::*;

/// The file of a model under an asset directory.
pub fn model_path(id: &str) -> String {
    format!("models/{id}.glb")
}

/// Resolve the first scene of an authored model under the shared asset root. Loads in the
/// background. Everything that shows the same model shares its meshes, and they are freed when
/// the last one is gone.
pub fn model_scene(server: &AssetServer, id: &str) -> WorldAssetRoot {
    assert!(game_core::valid_id(id));
    WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(model_path(id))))
}

/// A bright box of one metre in place of a model that cannot be read.
#[derive(Component)]
pub struct StandIn;

type Root<'a> = (Entity, &'a WorldAssetRoot, Option<&'a Children>);

pub(super) fn stand_in(
    mut commands: Commands,
    server: Res<AssetServer>,
    loaded: Res<Assets<WorldAsset>>,
    roots: Query<Root>,
    boxes: Query<(), With<StandIn>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (root, scene, children) in &roots {
        let children = children.into_iter().flat_map(|list| list.iter());
        let old = children.into_iter().find(|&child| boxes.contains(child));
        // A model that broke while it was shown stays as it was.
        let broken = !loaded.contains(&scene.0) && server.load_state(&scene.0).is_failed();
        match old {
            None if broken => {
                let material = StandardMaterial {
                    unlit: true,
                    ..super::material::fallback()
                };
                commands.spawn((
                    ChildOf(root),
                    StandIn,
                    Mesh3d(meshes.add(Cuboid::from_length(1.))),
                    MeshMaterial3d(materials.add(material)),
                    Transform::from_xyz(0., 0.5, 0.),
                ));
            }
            Some(old) if !broken => commands.entity(old).despawn(),
            _ => {}
        }
    }
}

#[cfg(debug_assertions)]
type Files = std::collections::HashMap<bevy::asset::AssetPath<'static>, super::material::Stamp>;

/// Look once per second whether the file of a shown model or texture has changed.
#[cfg(debug_assertions)]
pub(super) fn reload(
    (time, mut elapsed): (Res<Time<Real>>, Local<f32>),
    server: Res<AssetServer>,
    palette: Res<super::material::Palette>,
    images: Res<Assets<Image>>,
    roots: Query<&WorldAssetRoot>,
    mut seen: Local<Files>,
) {
    *elapsed += time.delta_secs();
    if *elapsed < 1. {
        return;
    }
    *elapsed = 0.;
    let models = roots.iter().filter_map(|root| server.get_path(&root.0));
    let images = images.ids().filter_map(|id| server.get_path(id));
    // Pictures inside a model have a label and come with it. A model is asked for with the label of
    // its scene, or Bevy finds nothing to reload.
    let used: std::collections::HashSet<_> = models
        .chain(images.filter(|path| path.label().is_none()))
        .map(|path| path.into_owned())
        .collect();
    seen.retain(|path, _| used.contains(path));
    for path in used {
        let now = super::material::stamp(&palette.root.resolve(path.path()));
        let old = seen.insert(path.clone(), now);
        if old.is_some_and(|old| old != now) && now.is_some() {
            info!("Reloading {}", path.path().display());
            server.reload(path);
        }
    }
}

/// Materials keep the old picture on the graphics card until they change themselves.
#[cfg(debug_assertions)]
pub(super) fn refresh_textures(
    mut changes: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    (mut materials, mut images): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<Image>>),
    quality: Res<crate::Quality>,
) {
    let changed: Vec<_> = changes
        .read()
        .filter_map(|change| match change {
            AssetEvent::Modified { id } if server.get_path(*id).is_some() => Some(*id),
            _ => None,
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    for &id in &changed {
        // Material files name their textures in this folder.
        if server
            .get_path(id)
            .is_some_and(|path| path.path().starts_with("textures"))
        {
            crate::tiling::prepare_once(&mut images, id, &quality);
        }
    }
    let uses = |material: &StandardMaterial| {
        [
            &material.base_color_texture,
            &material.normal_map_texture,
            &material.metallic_roughness_texture,
            &material.occlusion_texture,
            &material.depth_map,
            &material.emissive_texture,
        ]
        .into_iter()
        .flatten()
        .any(|image| changed.contains(&image.id()))
    };
    let stale: Vec<_> = materials
        .iter()
        .filter_map(|(id, material)| uses(material).then_some(id))
        .collect();
    for id in stale {
        // Borrowing it for writing marks it as changed.
        if let Some(mut material) = materials.get_mut(id) {
            let same = material.clone();
            *material = same;
        }
    }
}

#[test]
fn a_missing_model_gets_one_stand_in_until_it_exists() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<WorldAsset>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .add_systems(Update, stand_in);
    let scene = model_scene(app.world().resource::<AssetServer>(), "ghost");
    let id = scene.0.id();
    app.world_mut().spawn(scene);
    let count = |app: &mut App| {
        let mut boxes = app.world_mut().query::<&StandIn>();
        boxes.iter(app.world()).count()
    };
    for _ in 0..500 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(2));
        if count(&mut app) > 0 {
            break;
        }
    }
    app.update();
    assert_eq!(count(&mut app), 1);
    let model = WorldAsset::new(World::new());
    let mut models = app.world_mut().resource_mut::<Assets<WorldAsset>>();
    models.insert(id, model).unwrap();
    app.update();
    assert_eq!(count(&mut app), 0);
}
