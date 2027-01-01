//! Emissive and alpha-mode comparisons through the production material loader.
use super::*;
use game_core::BodyKind;

const INITIAL: &str = "(base_color_texture: Some(\"alpha\"), opacity: 0.8, alpha_mode: mask(0.5))";
const EDITED: &str = "(base_color_texture: Some(\"alpha\"), emissive: (3., 1., 0.2), emissive_texture: Some(\"late_glow\"), opacity: 0.5, alpha_mode: blend)";
const IDS: [&str; 6] = [
    "dark",
    "solid_glow",
    "mapped_glow",
    "opaque",
    "masked",
    "blended",
];

fn fixtures(root: &Path) {
    // Same RGB, four distinct alpha values. At opacity 0.8 and cutoff 0.5
    // the first two bands disappear and the other two remain fully opaque.
    png(root, "textures/color/alpha.png", |x, _| {
        [240, 150, 25, [0, 102, 204, 255][(x / 16) as usize]]
    });
    png(root, "textures/color/glow.png", |x, y| {
        match (x / 16 + y / 16) % 4 {
            0 => [0, 0, 0, 255],
            1 => [240, 120, 25, 255],
            2 => [25, 120, 240, 255],
            _ => [0, 0, 0, 255],
        }
    });
    for (id, source) in [
        ("dark", "(base_color: (0.03, 0.03, 0.03))"),
        (
            "solid_glow",
            "(base_color: (0.03, 0.03, 0.03), emissive: (4., 0.8, 0.15))",
        ),
        (
            "mapped_glow",
            "(base_color: (0.03, 0.03, 0.03), emissive: (4., 4., 4.), emissive_texture: Some(\"glow\"))",
        ),
        (
            "opaque",
            "(base_color_texture: Some(\"alpha\"), opacity: 0.2)",
        ),
        ("masked", INITIAL),
        (
            "blended",
            "(base_color_texture: Some(\"alpha\"), opacity: 0.5, alpha_mode: blend)",
        ),
        ("backing", "(0.08, 0.35, 0.85)"),
        ("shared", INITIAL),
    ] {
        definition(root, id, source);
    }
}

fn backing(commands: &mut Commands, x: f32, y: f32) {
    commands.spawn((
        SurfaceMaterial("backing".into()),
        BoxSize(Vec3::new(2.4, 1.75, 0.15)),
        Transform::from_xyz(x, y, -2.95),
    ));
}

fn panels(mut commands: Commands) {
    for (i, id) in IDS.into_iter().enumerate() {
        let x = (i % 3) as f32 * 2.65 - 2.65;
        let y = if i < 3 { 3.8 } else { 1.8 };
        if i >= 3 {
            backing(&mut commands, x, y);
        }
        panel(&mut commands, id, x, y);
    }
}

#[derive(Component)]
struct SolidCutout;

fn reload_panels(mut commands: Commands) {
    for x in [-1.4, 1.4] {
        backing(&mut commands, x, 2.);
        commands.spawn((
            SolidCutout,
            SurfaceMaterial("shared".into()),
            BodyKind::Static,
            BoxSize(Vec3::new(2.4, 1.75, 0.25)),
            Transform::from_xyz(x, 2., -2.5),
        ));
    }
}

fn verify_surfaces(
    blocks: &BlockMaterials,
    materials: &Assets<StandardMaterial>,
    images: &Assets<Image>,
) {
    let get = |id| material_for(id, blocks, materials);
    assert_eq!(get("dark").emissive, LinearRgba::BLACK);
    assert_eq!(get("solid_glow").emissive, LinearRgba::rgb(4., 0.8, 0.15));
    assert!(get("solid_glow").emissive_texture.is_none());
    let mapped = get("mapped_glow");
    assert_eq!(mapped.emissive, LinearRgba::rgb(4., 4., 4.));
    let glow = images
        .get(mapped.emissive_texture.as_ref().unwrap())
        .unwrap();
    assert_eq!(
        glow.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb
    );
    assert_eq!(get("opaque").alpha_mode, AlphaMode::Opaque);
    assert_eq!(get("masked").alpha_mode, AlphaMode::Mask(0.5));
    assert_eq!(get("blended").alpha_mode, AlphaMode::Blend);
    let rgba = get("opaque").base_color_texture.as_ref().unwrap();
    for (id, opacity) in [("opaque", 0.2), ("masked", 0.8), ("blended", 0.5)] {
        let mat = get(id);
        assert_eq!(mat.base_color, Color::srgba(1., 1., 1., opacity));
        assert_eq!(mat.base_color_texture.as_ref(), Some(rgba));
    }
    let image = images.get(rgba).unwrap();
    assert_eq!(
        image.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb
    );
    let data = image.data.as_ref().unwrap();
    assert_eq!([0, 16, 32, 48].map(|x| data[x * 4 + 3]), [0, 102, 204, 255],);
}

fn verify_gpu_images(
    mut frame: Local<u32>,
    server: Res<AssetServer>,
    gpu: Res<RenderAssets<GpuImage>>,
) {
    *frame += 1;
    if *frame == 45 {
        for path in ["textures/color/alpha.png", "textures/color/glow.png"] {
            let handle = server.get_handle::<Image>(path).unwrap();
            let image = gpu.get(handle.id()).expect("actual GPU color image");
            assert_eq!(
                image.texture_descriptor.format,
                TextureFormat::Rgba8UnormSrgb
            );
            assert!(image.had_data);
        }
    }
}

fn verify_reload_panel(scene: &game_physics::SceneQuery, entity: Entity, pose: &Transform) {
    // The alpha holes never change the actual BoxSize collider.
    let origin = pose.translation + Vec3::new(-0.9, 0., 2.125);
    let hit = scene.ray(origin, Dir3::NEG_Z, 4.).unwrap();
    assert_eq!(hit.entity, entity);
    assert!((hit.distance - 2.).abs() < 0.001, "{hit:?}");
}

#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn surface_probe() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let variant = std::env::var("RPG_SURFACE_PROBE").unwrap_or_else(|_| "native".into());
    assert!(matches!(
        variant.as_str(),
        "native" | "hdr" | "bloom" | "scaled" | "reload"
    ));
    let reload = variant == "reload";
    assert!(
        !reload || cfg!(debug_assertions),
        "reload probe needs a debug build"
    );
    let root = fixture_root(&format!("surface-{variant}"));
    fixtures(&root);
    let mut settings = display::Settings::load("config/window.ron").unwrap();
    settings.graphics = display::Graphics::default();
    if matches!(variant.as_str(), "hdr" | "bloom" | "scaled") {
        settings.graphics.hdr = true;
    }
    if matches!(variant.as_str(), "bloom" | "scaled") {
        settings.graphics.bloom_intensity = 0.15;
    }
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
        app.add_systems(
            Last,
            move |mut frame: Local<u32>,
                  mut original: Local<Option<AssetId<StandardMaterial>>>,
                  panels: Query<
                (Entity, &MeshMaterial3d<StandardMaterial>, &Transform),
                With<SolidCutout>,
            >,
                  materials: Res<Assets<StandardMaterial>>,
                  images: Res<Assets<Image>>,
                  scene: game_physics::SceneQuery,
                  mut commands: Commands,
                  mut exit: MessageWriter<AppExit>| {
                *frame += 1;
                if matches!(*frame, 45 | 125 | 190 | 255 | 325) {
                    assert_eq!(panels.iter().count(), 2);
                    for (entity, handle, pose) in &panels {
                        assert_eq!(*original.get_or_insert(handle.0.id()), handle.0.id());
                        let mat = materials.get(&handle.0).unwrap();
                        match *frame {
                            45 | 125 | 190 => {
                                assert_eq!(mat.alpha_mode, AlphaMode::Mask(0.5));
                                assert_eq!(mat.base_color, Color::srgba(1., 1., 1., 0.8));
                                assert_eq!(mat.emissive, LinearRgba::BLACK);
                                assert!(mat.emissive_texture.is_none());
                                assert!(mat.base_color_texture.is_some());
                            }
                            255 => {
                                assert_eq!(mat.alpha_mode, AlphaMode::Blend);
                                assert_eq!(mat.base_color, Color::srgba(1., 1., 1., 0.5));
                                assert_eq!(mat.emissive, LinearRgba::rgb(3., 1., 0.2));
                                let img =
                                    images.get(mat.emissive_texture.as_ref().unwrap()).unwrap();
                                assert_eq!(
                                    img.texture_descriptor.format,
                                    TextureFormat::Rgba8UnormSrgb
                                );
                            }
                            325 => {
                                assert_eq!(mat.alpha_mode, AlphaMode::Opaque);
                                assert_eq!(mat.base_color, Color::srgb(0.25, 0.55, 0.8));
                                assert_eq!(mat.emissive, LinearRgba::BLACK);
                                assert!(
                                    mat.emissive_texture.is_none()
                                        && mat.base_color_texture.is_none()
                                );
                            }
                            _ => unreachable!(),
                        }
                        verify_reload_panel(&scene, entity, pose);
                    }
                }
                match *frame {
                    55 => capture(&mut commands, "surface-reload-initial"),
                    60 => definition(&root, "shared", EDITED),
                    126 => capture(&mut commands, "surface-reload-retained"),
                    130 => definition(&root, "shared", "(alpha_mode: mask(1.5))"),
                    191 => {
                        png(&root, "textures/color/late_glow.png", |x, _| {
                            if x / 8 % 2 == 0 {
                                [255; 4]
                            } else {
                                [0, 0, 0, 255]
                            }
                        });
                        definition(&root, "shared", EDITED);
                    }
                    256 => capture(&mut commands, "surface-reload-recovered"),
                    265 => definition(&root, "shared", "(0.25, 0.55, 0.8)"),
                    326 => capture(&mut commands, "surface-reload-legacy"),
                    350 => {
                        exit.write(AppExit::Success);
                    }
                    _ => (),
                }
            },
        );
    } else {
        app.add_systems(Startup, panels);
        app.sub_app_mut(bevy::render::RenderApp).add_systems(
            bevy::render::Render,
            verify_gpu_images.in_set(bevy::render::RenderSystems::Cleanup),
        );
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
                  images: Res<Assets<Image>>,
                  mut commands: Commands,
                  mut exit: MessageWriter<AppExit>| {
                *frame += 1;
                if *frame == 45 {
                    verify_surfaces(&blocks, &materials, &images);
                }
                if let Some(preset) = match *frame {
                    55 => Some("default"),
                    95 => Some("overview"),
                    135 => Some("close"),
                    _ => None,
                } {
                    capture(&mut commands, &format!("surface-{variant}-{preset}"));
                }
                if *frame == 160 {
                    exit.write(AppExit::Success);
                }
            },
        );
    }
    assert_eq!(app.run(), AppExit::Success);
}
