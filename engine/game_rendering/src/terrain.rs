//! Draws height map terrain in patches, with less detail far away.
use crate::material::Palette;
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use game_core::{
    MainCamera, SurfaceMaterial,
    terrain::{Edges, HeightMap, Layers, PATCH, Surface, Terrain},
};

mod layers;
use layers::{Mixed, Mixture};

/// Patches closer than this many patch widths have every detail. Each doubling halves it.
const NEAR: f32 = 1.5;
/// The camera moves this part of a patch before the detail is looked at again.
const SLACK: f32 = 0.125;
/// Metres that one repeat of the material covers.
const REPEAT: f32 = 4.;

#[derive(Component)]
pub(super) struct Drawn {
    eye: Vec2,
    patches: Vec<(Entity, Look)>,
}

/// Cells per quad in a patch and along its edges.
type Look = (u32, Edges);

fn step(map: &HeightMap, patch: IVec2, eye: Vec2) -> u32 {
    let eye = eye / map.patch_size();
    let low = patch.as_vec2();
    let distance = (low - eye).max(eye - low - 1.).max(Vec2::ZERO).length();
    let halvings = (distance / NEAR).max(0.5).log2().ceil();
    1 << (halvings as u32).min(PATCH.ilog2())
}

/// The looks of all patches, row by row. Shared edges use the coarser side on both.
fn looks(map: &HeightMap, eye: Vec2) -> Vec<Look> {
    let count = map.patches().as_ivec2();
    let all = (0..count.y).flat_map(|z| (0..count.x).map(move |x| IVec2::new(x, z)));
    all.map(|at| {
        let own = step(map, at, eye);
        let beside = [IVec2::NEG_X, IVec2::X, IVec2::NEG_Y, IVec2::Y].map(|side| {
            let other = at + side;
            let inside = other.cmpge(IVec2::ZERO).all() && other.cmplt(count).all();
            if inside {
                own.max(step(map, other, eye))
            } else {
                own
            }
        });
        (own, beside)
    })
    .collect()
}

fn mesh(map: &HeightMap, surface: Surface, layers: Option<&Layers>) -> Mesh {
    let shares = layers.map(|layers| {
        let share = |p: &Vec3| {
            let at = map.grid(p.xz());
            Vec3::from(layers.at(map, at.x, at.y)).extend(1.)
        };
        surface.points.iter().map(share).collect::<Vec<_>>()
    });
    let uvs: Vec<_> = surface.points.iter().map(|p| p.xz() / REPEAT).collect();
    let tangents: Vec<_> = surface
        .normals
        .iter()
        .map(|n| (Vec3::X - n * n.x).normalize().extend(1.))
        .collect();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, surface.points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, surface.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
    .with_inserted_indices(Indices::U32(surface.faces.into_flattened()));
    if let Some(shares) = shares {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, shares);
    }
    mesh
}

type Ground<'a> = (
    Entity,
    &'a Terrain,
    &'a SurfaceMaterial,
    Option<&'a Layers>,
    &'a Transform,
    Option<&'a mut Drawn>,
);

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(layers::plugin)
        .add_systems(Update, draw.before(crate::material::settle));
}

fn draw(
    mut commands: Commands,
    mut grounds: Query<Ground>,
    cameras: Query<&Transform, With<MainCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut materials, mut mixed): (
        ResMut<Assets<StandardMaterial>>,
        Option<ResMut<Assets<Mixed>>>,
    ),
    server: Res<AssetServer>,
    mut palette: ResMut<Palette>,
) {
    let Ok(camera) = cameras.single() else { return };
    for (entity, Terrain(map), material, layers, place, drawn) in &mut grounds {
        let eye = (camera.translation - place.translation).xz();
        let count = map.patches();
        let at = |i: usize| UVec2::new(i as u32 % count.x, i as u32 / count.x);
        let layers = layers.filter(|_| mixed.is_some());
        let mut build = |i: usize, (step, edges): Look| {
            Mesh3d(meshes.add(mesh(map, map.patch(at(i), step, edges), layers)))
        };
        let Some(mut drawn) = drawn else {
            let mixture = layers.zip(mixed.as_mut()).map(|(layers, mixed)| {
                let ids = std::iter::once(&material.0).chain(&layers.materials);
                Mixture::new(ids, &mut palette, &mut materials, mixed, &server)
            });
            let material = palette.handle(&material.0, &mut materials, &server);
            commands.entity(entity).insert_if_new(Visibility::default());
            let patches = looks(map, eye).into_iter().enumerate().map(|(i, look)| {
                let mut part = commands.spawn((ChildOf(entity), build(i, look)));
                match &mixture {
                    Some(mixture) => part.insert(MeshMaterial3d(mixture.shown.clone())),
                    None => part.insert(MeshMaterial3d(material.clone())),
                };
                (part.id(), look)
            });
            let patches = patches.collect();
            commands.entity(entity).insert(Drawn { eye, patches });
            if let Some(mixture) = mixture {
                commands.entity(entity).insert(mixture);
            }
            continue;
        };
        if drawn.eye.distance(eye) < map.patch_size() * SLACK {
            continue;
        }
        drawn.eye = eye;
        // All in the same frame, because neighbours have to agree on their edge.
        for (i, look) in looks(map, eye).into_iter().enumerate() {
            let (part, old) = &mut drawn.patches[i];
            if *old != look {
                *old = look;
                commands.entity(*part).insert(build(i, look));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn map() -> HeightMap {
        HeightMap::from_fn([513, 257], 1., |p| p.x * 0.1 + (p.y * 0.3).sin()).unwrap()
    }

    #[test]
    fn detail_falls_with_distance_and_neighbours_agree() {
        let map = map();
        for eye in [
            Vec2::new(5., 100.),
            Vec2::new(-900., 40.),
            Vec2::new(300., 300.),
        ] {
            let looks = looks(&map, eye);
            let width = map.patches().x as usize;
            assert_eq!(looks.len(), width * map.patches().y as usize);
            for (i, (_, edges)) in looks.iter().enumerate() {
                if (i + 1) % width != 0 {
                    assert_eq!(edges[1], looks[i + 1].1[0]);
                }
                if let Some((_, below)) = looks.get(i + width) {
                    assert_eq!(edges[3], below[2]);
                }
            }
        }
        let steps: Vec<_> = looks(&map, Vec2::new(5., 16.))
            .iter()
            .map(|l| l.0)
            .collect();
        assert_eq!(
            steps[..16],
            [1, 1, 2, 2, 4, 4, 4, 8, 8, 8, 8, 8, 8, 16, 16, 16]
        );
    }

    #[test]
    fn patches_follow_the_camera_without_new_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .insert_resource(Palette::new(crate::AssetRoots::local(
                "fixtures/shared".into(),
            )))
            .add_systems(Update, draw);
        let camera = app
            .world_mut()
            .spawn((MainCamera, Transform::default()))
            .id();
        let place = Transform::from_xyz(-256., 3., -128.);
        let ground = (
            Terrain(Arc::new(map())),
            SurfaceMaterial("stone".into()),
            place,
        );
        let ground = app.world_mut().spawn(ground).id();
        app.update();
        let parts = |app: &mut App| {
            let mut query = app.world_mut().query::<(Entity, &Mesh3d)>();
            let parts = query.iter(app.world()).map(|(e, mesh)| (e, mesh.0.clone()));
            parts.collect::<Vec<_>>()
        };
        let before = parts(&mut app);
        assert_eq!(before.len(), 16 * 8);
        let go = |app: &mut App, x| {
            app.world_mut()
                .get_mut::<Transform>(camera)
                .unwrap()
                .translation
                .x = x;
            app.update();
        };
        go(&mut app, 2.);
        assert_eq!(parts(&mut app), before);
        go(&mut app, 200.);
        let after = parts(&mut app);
        assert!(before.iter().zip(&after).all(|(a, b)| a.0 == b.0));
        assert!(before.iter().zip(&after).any(|(a, b)| a.1 != b.1));
        app.world_mut().despawn(ground);
        app.update();
        assert!(parts(&mut app).is_empty());
    }
}
