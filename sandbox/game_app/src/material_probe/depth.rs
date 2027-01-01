//! A controlled planar-surface comparison for roadmap 5.25. Only the small
//! parallax material configuration is production code; displaced mesh and
//! relief-method experiments stay here, not in the world or physics crates.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, VertexAttributeValues},
    pbr::ParallaxMappingMethod,
    render::render_resource::PrimitiveTopology,
};
use game_app::debug_input::DebugControls;
use game_core::BodyKind;

const WIDTH: f32 = 4.0;
const SCALE: f32 = 0.05;
const FRONT: f32 = 0.25;
const BASE: &str = "(base_color_texture: Some(\"tiles\"), normal_map_texture: Some(\"tiles_normal\"), roughness: 0.8)";
const MAPPED: &str = "(base_color_texture: Some(\"tiles\"), normal_map_texture: Some(\"tiles_normal\"), roughness: 0.8, depth_map_texture: Some(\"tiles_depth\"), parallax_depth_scale: 0.05)";

// Four rounded tiles per axis, with black at the top and white in the joints.
// Shift the pattern by half a tile so actual displacement varies at the edge.
fn depth(u: f32, v: f32) -> f32 {
    let edge = |coord: f32| {
        let t = (coord * 4. + 0.5).rem_euclid(1.);
        t.min(1. - t)
    };
    let t = ((edge(u).min(edge(v)) - 0.05) / 0.17).clamp(0., 1.);
    1. - t * t * (3. - 2. * t)
}

fn surface_normal(u: f32, v: f32) -> Vec3 {
    let e = 1. / 256.;
    let du = (depth(u + e, v) - depth(u - e, v)) / (2. * e);
    let dv = (depth(u, v + e) - depth(u, v - e)) / (2. * e);
    Vec3::new(SCALE * du, -SCALE * dv, 1.).normalize()
}

fn uv(x: u32, y: u32) -> (f32, f32) {
    ((x as f32 + 0.5) / 64., (y as f32 + 0.5) / 64.)
}

fn depth_png(root: &Path) {
    png(root, "textures/data/tiles_depth.png", |x, y| {
        let (u, v) = uv(x, y);
        let d = (depth(u, v) * 255.).round() as u8;
        [d, d, d, 255]
    });
}

fn fixtures(root: &Path, variant: &str) {
    png(root, "textures/color/tiles.png", |x, y| {
        let (u, v) = uv(x, y);
        let tile = ((u * 4. + 0.5).floor() + (v * 4. + 0.5).floor()) as u32;
        let color = if tile.is_multiple_of(2) {
            [190., 140., 85.]
        } else {
            [125., 166., 185.]
        };
        let tint = depth(u, v);
        let rgb = color.map(|c| (c * (1. - tint) + 52. * tint).round() as u8);
        [rgb[0], rgb[1], rgb[2], 255]
    });
    png(root, "textures/data/tiles_normal.png", |x, y| {
        let (u, v) = uv(x, y);
        let rgb = surface_normal(u, v)
            .to_array()
            .map(|n| ((n * 0.5 + 0.5) * 255.).round() as u8);
        [rgb[0], rgb[1], rgb[2], 255]
    });
    if variant != "reload" {
        depth_png(root);
    }
    let source = match variant {
        "flat" | "reload" => BASE,
        // Geometry uses its own displaced normals, rather than double-applying the map.
        "geometry" => "(base_color_texture: Some(\"tiles\"), roughness: 0.8)",
        _ => MAPPED,
    };
    definition(root, "depth_panel", source);
}

#[derive(Component)]
struct DepthPanel;

fn setup(mut commands: Commands) {
    commands.spawn((
        DepthPanel,
        SurfaceMaterial("depth_panel".into()),
        BodyKind::Static,
        BoxSize(Vec3::new(WIDTH, WIDTH, FRONT * 2.)),
        Transform::from_xyz(0., 2.5, -2.8).with_rotation(Quat::from_rotation_y(0.7)),
    ));
}

// A two-triangle plane for the visual-only methods, versus a 64x64 quad
// grid genuinely displaced from the same analytic depth field. Both use the
// exact same UV parameterization, transform, camera and color texture.
fn patch(displaced: bool) -> Mesh {
    let cells = if displaced { 64u32 } else { 1 };
    let side = cells + 1;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let u = x as f32 / cells as f32;
            let v = y as f32 / cells as f32;
            let z = if displaced {
                FRONT - WIDTH * SCALE * depth(u, v)
            } else {
                FRONT
            };
            positions.push([(u - 0.5) * WIDTH, (0.5 - v) * WIDTH, z]);
            normals.push(if displaced {
                surface_normal(u, v).to_array()
            } else {
                Vec3::Z.to_array()
            });
            uvs.push([u, v]);
            if x < cells && y < cells {
                let a = y * side + x;
                indices.extend([a, a + side, a + 1, a + 1, a + side, a + side + 1]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices));
    mesh.generate_tangents().unwrap();
    mesh
}

#[test]
fn depth_geometry_comparison_is_bounded_and_changes_vertices() {
    let flat = patch(false);
    let displaced = patch(true);
    assert_eq!(flat.count_vertices(), 4);
    assert_eq!(displaced.count_vertices(), 65 * 65);
    assert_eq!(displaced.indices().unwrap().len(), 64 * 64 * 6);
    let Some(VertexAttributeValues::Float32x3(positions)) =
        displaced.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("expected positions")
    };
    assert!(
        positions
            .iter()
            .all(|p| p[2] >= FRONT - WIDTH * SCALE - 0.00001 && p[2] <= FRONT)
    );
    assert!(positions.iter().any(|p| p[2] < FRONT - 0.15));
    assert!(positions.iter().any(|p| p[2] == FRONT));
    assert_eq!(depth(0.375, 0.5), 1.);
}

fn verify_gpu_depth(
    mut frame: Local<u32>,
    server: Res<AssetServer>,
    gpu: Res<RenderAssets<GpuImage>>,
) {
    *frame += 1;
    if *frame == 45 {
        let handle = server
            .get_handle::<Image>("textures/data/tiles_depth.png")
            .unwrap();
        let image = gpu.get(handle.id()).expect("actual GPU depth map");
        assert_eq!(image.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert!(image.had_data);
    }
}

fn verify_collider(scene: game_physics::SceneQuery, entity: Entity, pose: &Transform) {
    // Aim into a recessed joint; the collision must still hit the front plane,
    // not the apparent depth (or visual-only displaced mesh in the experiment).
    let origin = pose.transform_point(Vec3::new(-WIDTH / 8., 0., FRONT + 2.));
    let ray = Dir3::new(pose.rotation * Vec3::NEG_Z).unwrap();
    let hit = scene.ray(origin, ray, 4.).unwrap();
    assert_eq!(hit.entity, entity);
    assert!((hit.distance - 2.).abs() < 0.001, "{hit:?}");
}

#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn height_probe() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let variant = std::env::var("RPG_HEIGHT_PROBE").unwrap_or_else(|_| "occlusion".into());
    assert!(matches!(
        variant.as_str(),
        "flat" | "occlusion" | "relief" | "geometry" | "scaled" | "reload"
    ));
    let reload = variant == "reload";
    let mapped = matches!(variant.as_str(), "occlusion" | "relief" | "scaled");
    assert!(
        !reload || cfg!(debug_assertions),
        "reload probe needs a debug build"
    );
    let root = fixture_root(&format!("depth-{variant}"));
    fixtures(&root, &variant);
    let mut settings = display::Settings::load("config/window.ron").unwrap();
    settings.graphics = display::Graphics::default();
    if variant == "scaled" {
        settings.graphics.render_percent = 75;
        settings.graphics.msaa = 1;
    }
    let mut app = build_with_assets(false, settings, root.to_str().unwrap()).unwrap();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    app.world_mut().resource_mut::<DebugControls>().overlay = true;
    app.add_systems(Startup, setup);
    if mapped {
        app.sub_app_mut(bevy::render::RenderApp).add_systems(
            bevy::render::Render,
            verify_gpu_depth.in_set(bevy::render::RenderSystems::Cleanup),
        );
    }
    if !reload {
        app.add_systems(
            PreUpdate,
            (|mut frame: Local<u32>, mut keys: ResMut<ButtonInput<KeyCode>>| {
                *frame += 1;
                if matches!(*frame, 62 | 102) {
                    keys.press(KeyCode::KeyC);
                } else {
                    keys.release(KeyCode::KeyC);
                }
            })
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
        );
    }
    app.add_systems(
        Last,
        move |mut frame: Local<u32>,
              mut panel: Single<
            (
                Entity,
                &mut Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
                &Transform,
            ),
            With<DepthPanel>,
        >,
              mut meshes: ResMut<Assets<Mesh>>,
              mut materials: ResMut<Assets<StandardMaterial>>,
              images: Res<Assets<Image>>,
              scene: game_physics::SceneQuery,
              mut commands: Commands,
              mut exit: MessageWriter<AppExit>,
              mut original: Local<Option<(AssetId<StandardMaterial>, AssetId<Mesh>)>>| {
            *frame += 1;
            let (entity, mesh, handle, pose) = &mut *panel;
            // Leave the actual generated cuboid intact for the file-backed reload
            // check. The four comparison methods use an identical planar patch.
            if *frame == 10 && !reload {
                mesh.0 = meshes.add(patch(variant == "geometry"));
            }
            if variant == "relief" && *frame == 40 {
                materials
                    .get_mut(&handle.0)
                    .unwrap()
                    .parallax_mapping_method = ParallaxMappingMethod::DEFAULT_RELIEF_MAPPING;
            }
            if reload {
                if matches!(*frame, 45 | 125 | 195 | 265) {
                    let ids = (handle.0.id(), mesh.0.id());
                    assert_eq!(*original.get_or_insert(ids), ids);
                    let mat = materials.get(&handle.0).unwrap();
                    assert!(mat.base_color_texture.is_some() && mat.normal_map_texture.is_some());
                    assert_eq!(mat.depth_map.is_some(), *frame == 195);
                    assert_eq!(meshes.get(&mesh.0).unwrap().count_vertices(), 24);
                    verify_collider(scene, *entity, pose);
                }
                match *frame {
                    55 => capture(&mut commands, "depth-reload-initial"),
                    60 => definition(&root, "depth_panel", MAPPED),
                    126 => capture(&mut commands, "depth-reload-retained"),
                    130 => depth_png(&root),
                    196 => capture(&mut commands, "depth-reload-recovered"),
                    205 => definition(&root, "depth_panel", BASE),
                    266 => capture(&mut commands, "depth-reload-removed"),
                    290 => {
                        exit.write(AppExit::Success);
                    }
                    _ => {}
                }
            } else {
                if *frame == 45 {
                    let mat = materials.get(&handle.0).unwrap();
                    assert!(mat.base_color_texture.is_some());
                    assert_eq!(mat.depth_map.is_some(), mapped);
                    assert_eq!(mat.normal_map_texture.is_some(), variant != "geometry");
                    assert_eq!(mat.parallax_depth_scale, SCALE);
                    assert_eq!(mat.max_parallax_layer_count, 16.);
                    assert_eq!(
                        mat.parallax_mapping_method,
                        if variant == "relief" {
                            ParallaxMappingMethod::DEFAULT_RELIEF_MAPPING
                        } else {
                            ParallaxMappingMethod::Occlusion
                        }
                    );
                    if let Some(depth) = &mat.depth_map {
                        assert_eq!(
                            images.get(depth).unwrap().texture_descriptor.format,
                            TextureFormat::Rgba8Unorm
                        );
                    }
                    let mesh = meshes.get(&mesh.0).unwrap();
                    assert_eq!(
                        mesh.count_vertices(),
                        if variant == "geometry" { 65 * 65 } else { 4 }
                    );
                    assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
                    verify_collider(scene, *entity, pose);
                }
                if let Some(preset) = match *frame {
                    55 => Some("default"),
                    95 => Some("overview"),
                    135 => Some("close"),
                    _ => None,
                } {
                    capture(&mut commands, &format!("depth-{variant}-{preset}"));
                }
                if *frame == 160 {
                    exit.write(AppExit::Success);
                }
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}
