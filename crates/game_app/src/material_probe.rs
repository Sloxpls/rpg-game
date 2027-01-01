//! Desktop integration probes: actual PNG files, production SurfaceMaterial
//! loading, prepared GPU images, and rendered PBR comparisons.
mod depth;
mod surface;

use super::*;
use bevy::render::{
    render_asset::RenderAssets,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
    texture::GpuImage,
    view::screenshot::{Screenshot, save_to_disk},
};
use game_core::{BoxSize, SurfaceMaterial};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAP_IDS: [&str; 6] = ["base", "normal", "rough", "metal", "ao", "combined"];

fn png(root: &Path, path: &str, pixel: impl Fn(u32, u32) -> [u8; 4]) {
    let bytes = (0..64)
        .flat_map(|y| (0..64).flat_map(|x| pixel(x, y)).collect::<Vec<_>>())
        .collect();
    Image::new(
        Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
    .try_into_dynamic()
    .unwrap()
    .save(root.join(path))
    .unwrap();
}

fn definition(root: &Path, id: &str, source: &str) {
    fs::write(root.join("materials").join(format!("{id}.ron")), source).unwrap();
}

fn fixture_root(variant: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(format!(
        "target/material-probe-{variant}-{}-{nonce}",
        std::process::id()
    ));
    for folder in ["materials", "textures/color", "textures/data"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    for id in ["grass", "floor", "sample"] {
        fs::copy(
            format!("assets/materials/{id}.ron"),
            root.join(format!("materials/{id}.ron")),
        )
        .unwrap();
    }
    // Deliberately reuse the checker ID in different color-space directories.
    png(&root, "textures/color/checker.png", |x, y| {
        if (x / 8 + y / 8) % 2 == 0 {
            [35, 115, 230, 255]
        } else {
            [235, 155, 35, 255]
        }
    });
    png(&root, "textures/data/checker.png", |x, _| {
        if x / 8 % 2 == 0 {
            [211, 128, 224, 255]
        } else {
            [44, 128, 224, 255]
        }
    });
    png(&root, "textures/data/rough.png", |x, _| {
        [255, if x / 16 % 2 == 0 { 28 } else { 230 }, 0, 255]
    });
    png(&root, "textures/data/metal.png", |x, _| {
        [255, 255, if x / 16 % 2 == 0 { 0 } else { 255 }, 255]
    });
    png(&root, "textures/data/orm.png", |x, y| {
        [
            if x / 8 % 2 == 0 { 10 } else { 255 },
            if y / 16 % 2 == 0 { 45 } else { 220 },
            if x / 16 % 2 == 0 { 0 } else { 255 },
            255,
        ]
    });
    root
}

fn map_definitions(root: &Path, reference: bool) {
    for (id, scalars, maps) in [
        (
            "base",
            "base_color: (1., 1., 1.)",
            ", base_color_texture: Some(\"checker\")",
        ),
        (
            "normal",
            "base_color: (0.6, 0.6, 0.6), roughness: 0.55",
            ", normal_map_texture: Some(\"checker\")",
        ),
        (
            "rough",
            "base_color: (0.5, 0.5, 0.5), roughness: 1.0",
            ", metallic_roughness_texture: Some(\"rough\")",
        ),
        (
            "metal",
            "base_color: (0.85, 0.58, 0.25), roughness: 0.45, metallic: 1.0",
            ", metallic_roughness_texture: Some(\"metal\")",
        ),
        (
            "ao",
            "base_color: (0.65, 0.65, 0.65), roughness: 1.0",
            ", occlusion_texture: Some(\"orm\")",
        ),
        (
            "combined",
            "base_color: (1., 1., 1.), roughness: 1.0, metallic: 1.0",
            ", base_color_texture: Some(\"checker\"), normal_map_texture: Some(\"checker\"), metallic_roughness_texture: Some(\"orm\"), occlusion_texture: Some(\"orm\")",
        ),
    ] {
        definition(
            root,
            id,
            &format!("({scalars}{})", if reference { "" } else { maps }),
        );
    }
}

fn panel(commands: &mut Commands, name: &str, x: f32, y: f32) {
    commands.spawn((
        SurfaceMaterial(name.into()),
        BoxSize(Vec3::new(2.4, 1.75, 0.25)),
        Transform::from_xyz(x, y, -2.5),
    ));
}

fn panels(mut commands: Commands, mut ambient: ResMut<GlobalAmbientLight>) {
    // Identical positions and lights in the reference and mapped runs. A large
    // ambient component makes the occlusion-only map easy to distinguish.
    ambient.brightness = 850.;
    for (index, id) in MAP_IDS.into_iter().enumerate() {
        panel(
            &mut commands,
            id,
            (index % 3) as f32 * 2.65 - 2.65,
            if index < 3 { 3.8 } else { 1.8 },
        );
    }
    for (x, y) in [(2.65, 3.8), (-2.65, 1.8)] {
        commands.spawn((
            PointLight {
                intensity: 95_000.,
                range: 6.,
                radius: 0.15,
                ..default()
            },
            Transform::from_xyz(x, y + 0.6, 0.5),
        ));
    }
}

type BlockMaterials<'w, 's> = Query<
    'w,
    's,
    (
        &'static SurfaceMaterial,
        &'static MeshMaterial3d<StandardMaterial>,
        &'static Mesh3d,
    ),
>;

fn material_for<'a>(
    id: &str,
    blocks: &'a BlockMaterials,
    materials: &'a Assets<StandardMaterial>,
) -> &'a StandardMaterial {
    let (_, handle, _) = blocks
        .iter()
        .find(|(surface, _, _)| surface.0 == id)
        .unwrap_or_else(|| panic!("missing panel {id}"));
    materials.get(&handle.0).unwrap()
}

fn handles(mat: &StandardMaterial) -> [&Option<Handle<Image>>; 4] {
    [
        &mat.base_color_texture,
        &mat.normal_map_texture,
        &mat.metallic_roughness_texture,
        &mat.occlusion_texture,
    ]
}

fn verify_maps(
    reference: bool,
    blocks: &BlockMaterials,
    materials: &Assets<StandardMaterial>,
    meshes: &Assets<Mesh>,
    images: &Assets<Image>,
) {
    let expected = [
        [true, false, false, false],
        [false, true, false, false],
        [false, false, true, false],
        [false, false, true, false],
        [false, false, false, true],
        [true, true, true, true],
    ];
    for (id, expected) in MAP_IDS.into_iter().zip(expected) {
        let mat = material_for(id, blocks, materials);
        for (index, (handle, expected)) in handles(mat).into_iter().zip(expected).enumerate() {
            assert_eq!(
                handle.is_some(),
                expected && !reference,
                "{id} slot {index}"
            );
            if let Some(handle) = handle {
                let image = images.get(handle).expect("texture must be decoded");
                assert_eq!(
                    image.texture_descriptor.format,
                    if index == 0 {
                        TextureFormat::Rgba8UnormSrgb
                    } else {
                        TextureFormat::Rgba8Unorm
                    }
                );
            }
        }
        let (_, _, mesh) = blocks
            .iter()
            .find(|(surface, _, _)| surface.0 == id)
            .unwrap();
        assert!(
            meshes
                .get(&mesh.0)
                .unwrap()
                .attribute(Mesh::ATTRIBUTE_TANGENT)
                .is_some()
        );
    }
    if !reference {
        let combined = material_for("combined", blocks, materials);
        assert_eq!(
            combined.metallic_roughness_texture,
            combined.occlusion_texture
        );
        assert_ne!(combined.base_color_texture, combined.normal_map_texture);
        assert_eq!(
            combined.base_color_texture,
            material_for("base", blocks, materials).base_color_texture
        );
        assert_eq!(
            combined.normal_map_texture,
            material_for("normal", blocks, materials).normal_map_texture
        );
        assert_eq!(
            material_for("rough", blocks, materials).perceptual_roughness,
            1.
        );
        assert_eq!(material_for("rough", blocks, materials).metallic, 0.);
        assert_eq!(material_for("metal", blocks, materials).metallic, 1.);
        assert_eq!(
            material_for("metal", blocks, materials).perceptual_roughness,
            0.45
        );
    }
}

fn verify_gpu_images(
    mut frame: Local<u32>,
    server: Res<AssetServer>,
    gpu: Res<RenderAssets<GpuImage>>,
) {
    *frame += 1;
    if *frame != 45 {
        return;
    }
    for (path, format) in [
        ("textures/color/checker.png", TextureFormat::Rgba8UnormSrgb),
        ("textures/data/checker.png", TextureFormat::Rgba8Unorm),
        ("textures/data/rough.png", TextureFormat::Rgba8Unorm),
        ("textures/data/metal.png", TextureFormat::Rgba8Unorm),
        ("textures/data/orm.png", TextureFormat::Rgba8Unorm),
    ] {
        let handle = server.get_handle::<Image>(path).unwrap();
        let image = gpu
            .get(handle.id())
            .expect("texture must be uploaded to GPU");
        assert_eq!(image.texture_descriptor.format, format);
        assert!(image.had_data);
    }
}

fn reload_definitions(root: &Path) {
    definition(root, "shared", "(base_color_texture: Some(\"checker\"))");
    definition(root, "missing", "(base_color_texture: Some(\"missing\"))");
    definition(root, "corrupt", "(base_color_texture: Some(\"corrupt\"))");
    fs::write(root.join("textures/color/corrupt.png"), b"not a PNG").unwrap();
}

fn reload_panels(mut commands: Commands) {
    for (id, x, y) in [
        ("shared", -2.65, 3.8),
        ("shared", 0., 3.8),
        ("missing", -2.65, 1.8),
        ("corrupt", 0., 1.8),
    ] {
        panel(&mut commands, id, x, y);
    }
}

fn capture(commands: &mut Commands, name: &str) {
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/material-{name}.png")));
}

#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn material_probe() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let variant = std::env::var("RPG_MATERIAL_PROBE").unwrap_or_else(|_| "maps".into());
    assert!(matches!(
        variant.as_str(),
        "maps" | "reference" | "scaled" | "reload"
    ));
    let root = fixture_root(&variant);
    let reload = variant == "reload";
    let reference = variant == "reference";
    assert!(
        !reload || cfg!(debug_assertions),
        "reload probe needs a debug build"
    );
    if reload {
        reload_definitions(&root);
    } else {
        map_definitions(&root, reference);
    }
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
    if reload {
        app.add_systems(Startup, reload_panels);
        app.add_systems(Last, move |mut frame: Local<u32>, mut original: Local<Option<AssetId<StandardMaterial>>>, blocks: BlockMaterials, materials: Res<Assets<StandardMaterial>>, server: Res<AssetServer>, mut commands: Commands, mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if matches!(*frame, 45 | 125 | 190 | 255 | 325) {
                let shared: Vec<_> = blocks.iter().filter(|(surface, _, _)| surface.0 == "shared").map(|(_,handle,_)| handle.0.id()).collect();
                assert_eq!(shared.len(), 2);
                assert_eq!(shared[0], shared[1]);
                let initial = *original.get_or_insert(shared[0]);
                assert_eq!(shared[0], initial, "reload must preserve the shared material handle");
                let mat = material_for("shared", &blocks, &materials);
                match *frame {
                    45 | 125 | 190 => {
                        assert_eq!(mat.base_color, Color::srgb(1., 1., 1.));
                        assert_eq!(mat.base_color_texture, server.get_handle::<Image>("textures/color/checker.png"));
                        assert!(mat.normal_map_texture.is_none());
                    }
                    255 => {
                        assert_eq!(mat.base_color, Color::srgb(0.25, 0.6, 0.9));
                        assert_eq!(mat.base_color_texture, server.get_handle::<Image>("textures/color/late.png"));
                        assert!(mat.normal_map_texture.is_some());
                        assert!(mat.base_color_texture.is_some());
                        assert_eq!(mat.metallic_roughness_texture, mat.occlusion_texture);
                        assert!(mat.occlusion_texture.is_some());
                    }
                    325 => {
                        assert_eq!(mat.base_color, Color::srgb(0.45, 0.55, 0.65));
                        assert!(handles(mat).into_iter().all(Option::is_none));
                        assert_eq!(mat.perceptual_roughness, 0.5);
                        assert_eq!(mat.metallic, 0.);
                    }
                    _ => unreachable!(),
                }
                for id in ["missing", "corrupt"] {
                    let mat = material_for(id, &blocks, &materials);
                    if *frame == 45 {
                        assert_eq!(mat.base_color, Color::srgb(1., 0., 1.));
                        assert!(mat.base_color_texture.is_none());
                    } else {
                        assert_eq!(mat.base_color, Color::srgb(1., 1., 1.));
                        assert!(mat.base_color_texture.is_some(), "{id} should recover after repairing PNG");
                    }
                }
            }
            let edited = "(base_color: (0.25, 0.6, 0.9), base_color_texture: Some(\"late\"), normal_map_texture: Some(\"checker\"), metallic_roughness_texture: Some(\"orm\"), occlusion_texture: Some(\"orm\"), roughness: 1.0, metallic: 1.0)";
            match *frame {
                55 => capture(&mut commands, "reload-initial"),
                60 => {
                    definition(&root, "shared", edited);
                    png(&root, "textures/color/missing.png", |_, _| [240, 180, 40, 255]);
                    png(&root, "textures/color/corrupt.png", |_, _| [25, 110, 230, 255]);
                }
                126 => capture(&mut commands, "reload-retained"),
                130 => definition(&root, "shared", "(roughness:"),
                190 => {
                    png(&root, "textures/color/late.png", |x, y| if (x / 8 + y / 8) % 2 == 0 { [255,255,255,255] } else { [80,80,80,255] });
                    definition(&root, "shared", edited);
                }
                256 => capture(&mut commands, "reload-recovered"),
                265 => definition(&root, "shared", "(0.45, 0.55, 0.65)"),
                326 => capture(&mut commands, "reload-legacy"),
                350 => { exit.write(AppExit::Success); }
                _ => (),
            }
        });
    } else {
        app.add_systems(Startup, panels);
        if !reference {
            app.sub_app_mut(bevy::render::RenderApp).add_systems(
                bevy::render::Render,
                verify_gpu_images.in_set(bevy::render::RenderSystems::Cleanup),
            );
        }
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
        app.add_systems(
            Last,
            move |mut frame: Local<u32>,
                  blocks: BlockMaterials,
                  materials: Res<Assets<StandardMaterial>>,
                  meshes: Res<Assets<Mesh>>,
                  images: Res<Assets<Image>>,
                  mut commands: Commands,
                  mut exit: MessageWriter<AppExit>| {
                *frame += 1;
                if *frame == 45 {
                    verify_maps(reference, &blocks, &materials, &meshes, &images);
                }
                if let Some(preset) = match *frame {
                    55 => Some("default"),
                    95 if variant == "maps" => Some("overview"),
                    135 if variant == "maps" => Some("close"),
                    _ => None,
                } {
                    capture(&mut commands, &format!("{variant}-{preset}"));
                }
                if *frame == if variant == "maps" { 160 } else { 80 } {
                    exit.write(AppExit::Success);
                }
            },
        );
    }
    assert_eq!(app.run(), AppExit::Success);
}
