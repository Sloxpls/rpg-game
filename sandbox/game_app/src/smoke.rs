mod layouts;
mod loads;
pub(crate) mod performance;
mod reload;
mod rider;
pub(crate) mod sight;
mod switches;
mod terrain;
use super::*;
use bevy::{
    core_pipeline::prepass::{MotionVectorPrepass, ViewPrepassTextures},
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    post_process::{
        dof::{
            AuxiliaryDepthOfFieldTexture, DepthOfField, DepthOfFieldMode, DepthOfFieldPipelines,
        },
        motion_blur::{MotionBlur, pipeline::MotionBlurPipelineId},
    },
    render::render_resource::PipelineCache,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use game_app::debug_input::DebugControls;

#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn shader_probe() {
    use bevy::render::render_resource::{CachedPipelineState, PipelineDescriptor};
    use bevy::shader::{Shader, ShaderCacheError};
    use game_rendering::SHADER_PREVIEW_PATH;

    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let variant = std::env::var("RPG_SHADER_PROBE").unwrap_or_else(|_| "valid".into());
    let mut settings = display::Settings::load("config/window.ron").unwrap();
    settings.graphics = display::Graphics {
        shader_preview: variant != "disabled",
        ..default()
    };
    let mut asset_root = "assets".to_owned();
    match variant.as_str() {
        "valid" | "disabled" => (),
        "scaled" => {
            settings.graphics.render_percent = 75;
            settings.graphics.msaa = 1;
        }
        "invalid" | "missing" => {
            // Separate asset root; never overwrite the shipped shader or user files.
            let root = format!("target/shader-probe-{}-{variant}", std::process::id());
            std::fs::create_dir_all(format!("{root}/shaders")).unwrap();
            std::fs::create_dir_all(format!("{root}/materials")).unwrap();
            std::fs::copy(
                "assets/materials/grass.ron",
                format!("{root}/materials/grass.ron"),
            )
            .unwrap();
            if variant == "invalid" {
                std::fs::write(
                    format!("{root}/{SHADER_PREVIEW_PATH}"),
                    "@fragment fn fragment() -> @location(0) vec4<f32> { return missing_symbol; }",
                )
                .unwrap();
            }
            asset_root = root;
        }
        _ => panic!("Unknown shader probe: {variant}"),
    }
    let mut app = build_with_assets(false, settings, &asset_root).unwrap();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    app.world_mut().resource_mut::<DebugControls>().overlay = true;
    let render_variant = variant.clone();
    app.sub_app_mut(bevy::render::RenderApp).add_systems(
        bevy::render::Render,
        (move |mut frame: Local<u32>, cache: Res<PipelineCache>, server: Res<AssetServer>| {
            *frame += 1;
            if *frame != 45 { return; }
            let shader = server.get_handle::<Shader>(SHADER_PREVIEW_PATH);
            if render_variant == "disabled" {
                assert!(shader.is_none());
                return;
            }
            let shader = shader.expect("preview shader should have an asset handle");
            let states: Vec<_> = cache.pipelines().filter_map(|pipeline| {
                let PipelineDescriptor::RenderPipelineDescriptor(desc) = &pipeline.descriptor else { return None; };
                desc.fragment.as_ref().filter(|fragment| fragment.shader.id() == shader.id()).map(|_| &pipeline.state)
            }).collect();
            assert!(!states.is_empty(), "preview pipeline should have been queued");
            if render_variant == "missing" {
                assert!(matches!(server.load_state(shader.id()), bevy::asset::LoadState::Failed(_)));
                assert!(states.iter().all(|state| !matches!(state, CachedPipelineState::Ok(_))));
            } else {
                assert!(matches!(server.load_state(shader.id()), bevy::asset::LoadState::Loaded));
                if render_variant == "invalid" {
                    assert!(states.iter().any(|state| matches!(state, CachedPipelineState::Err(ShaderCacheError::CreateShaderModule(error)) if error.contains("missing_symbol"))));
                    assert!(states.iter().all(|state| !matches!(state, CachedPipelineState::Ok(_))));
                } else {
                    assert!(states.iter().all(|state| matches!(state, CachedPipelineState::Ok(_))));
                }
            }
        }).in_set(bevy::render::RenderSystems::Cleanup),
    );
    // The same deterministic camera, resolution and HUD across variants, then
    // cycle to overview and close for the valid shader.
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
        move |mut frame: Local<u32>, mut commands: Commands, mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if let Some(preset) = match *frame {
                55 => Some("default"),
                95 if variant == "valid" => Some("overview"),
                135 if variant == "valid" => Some("close"),
                _ => None,
            } {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!(
                        "target/shader-{variant}-{preset}.png"
                    )));
            }
            if *frame == if variant == "valid" { 160 } else { 80 } {
                exit.write(AppExit::Success);
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}

#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn debug_window() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut settings = display::Settings::load("config/window.ron").unwrap();
    settings.title = "Title from the settings".into();
    let mut app = build_configured(false, settings).unwrap();
    let world = app.world_mut();
    let window = world.query::<&Window>().single(world).unwrap();
    assert_eq!(window.title, "Title from the settings");
    assert!(!window.visible);
    run_smoke(app);
}

#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn scaled_window() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut settings = display::Settings::load("config/window.ron").unwrap();
    settings.graphics = display::Graphics {
        render_percent: 75,
        msaa: 1,
        anisotropy: 8,
        shadow_size: 1024,
        ..default()
    };
    if std::env::var("RPG_LENS_SMOKE").as_deref() == Ok("1") {
        // Exercise the real chase camera, overlays and resize with both lens effects.
        settings.graphics.depth_of_field = display::FocusMode::Gaussian;
        settings.graphics.dof_aperture_f_stops = 0.05;
        settings.graphics.motion_blur_shutter = 0.5;
    }
    let mut app = build_configured(false, settings).unwrap();
    app.add_systems(
        PreUpdate,
        verify_scaled
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
    );
    run_smoke(app);
}

// Render the same test-only geometry with one setting changed per process.
#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn quality_probe() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let variant = std::env::var("RPG_QUALITY_PROBE").unwrap_or_else(|_| "native".into());
    let mut settings = display::Settings::load("config/window.ron").unwrap();
    let mut graphics = display::Graphics::default();
    let post = variant.starts_with("post-");
    let lens = variant.starts_with("lens-");
    let moving = variant.starts_with("lens-motion-");
    if post {
        // Isolate effects from MSAA and keep the baseline identical across probes.
        graphics.hdr = true;
        graphics.msaa = 1;
    }
    if lens {
        graphics.msaa = 1;
        graphics.dof_aperture_f_stops = 0.05;
    }
    match variant.as_str() {
        "native" => (),
        "no-msaa" => graphics.msaa = 1,
        "anisotropy" => graphics.anisotropy = 16,
        "no-shadow" => graphics.shadow_size = 0,
        "low-shadow" => graphics.shadow_size = 512,
        "high-shadow" => graphics.shadow_size = 4096,
        "post-reference" => (),
        "post-ao-low" => graphics.ambient_occlusion = display::AmbientOcclusion::Low,
        "post-ao-high" => graphics.ambient_occlusion = display::AmbientOcclusion::High,
        "post-aces" => graphics.tonemapping = display::ToneMapping::AcesFitted,
        "post-agx" => graphics.tonemapping = display::ToneMapping::Agx,
        "post-linear" => graphics.tonemapping = display::ToneMapping::Linear,
        "post-reinhard" => graphics.tonemapping = display::ToneMapping::ReinhardLuminance,
        "post-bloom" => graphics.bloom_intensity = 0.15,
        "post-bloom-msaa" => {
            graphics.bloom_intensity = 0.15;
            graphics.msaa = 4;
        }
        "post-grayscale" => graphics.color_saturation = 0.,
        "post-bright" => graphics.exposure_ev100 -= 1.,
        "post-dark" => graphics.exposure_ev100 += 1.,
        "post-scaled" => {
            graphics.render_percent = 75;
            graphics.ambient_occlusion = display::AmbientOcclusion::Medium;
            graphics.bloom_intensity = 0.15;
            graphics.color_saturation = 0.8;
        }
        "lens-reference" | "lens-motion-reference" => (),
        "lens-gaussian" => graphics.depth_of_field = display::FocusMode::Gaussian,
        "lens-bokeh" => graphics.depth_of_field = display::FocusMode::Bokeh,
        "lens-gaussian-far" => {
            graphics.depth_of_field = display::FocusMode::Gaussian;
            graphics.dof_focus_distance = 19.;
        }
        "lens-bokeh-msaa" => {
            graphics.depth_of_field = display::FocusMode::Bokeh;
            graphics.msaa = 4;
        }
        "lens-motion-enabled" => graphics.motion_blur_shutter = 0.5,
        "lens-motion-msaa" => {
            graphics.motion_blur_shutter = 0.5;
            graphics.msaa = 4;
        }
        "lens-motion-combined" => {
            graphics.hdr = true;
            graphics.render_percent = 75;
            graphics.ambient_occlusion = display::AmbientOcclusion::Medium;
            graphics.bloom_intensity = 0.15;
            graphics.depth_of_field = display::FocusMode::Gaussian;
            graphics.motion_blur_shutter = 0.5;
        }
        _ => panic!("Unknown quality probe: {variant}"),
    }
    settings.graphics = graphics;
    let mut app = build_configured(false, settings).unwrap();
    // Check the descriptor that Bevy actually passes to GPU sampler creation.
    app.sub_app_mut(bevy::render::RenderApp).add_systems(
        bevy::render::RenderStartup,
        move |sampler: Res<bevy::render::render_resource::DefaultImageSamplerDescriptor>| {
            assert_eq!(sampler.0.anisotropy_clamp, graphics.anisotropy);
        },
    );
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ))
    .insert_resource(Probe { variant, graphics })
    .add_systems(Startup, probe_fixture)
    .add_systems(Last, capture_probe);
    if post {
        app.add_systems(Startup, post_fixture);
    }
    if post || lens {
        app.add_systems(Last, verify_post_processing);
        app.world_mut().resource_mut::<DebugControls>().overlay = true;
        // Verify that SSAO has allocated real GPU resources, not just a camera marker.
        let expect_ao = graphics.quality().unwrap().ambient_occlusion.is_some();
        app.sub_app_mut(bevy::render::RenderApp).add_systems(
            bevy::render::Render,
            (move |mut frame: Local<u32>,
                   views: Query<&bevy::pbr::ScreenSpaceAmbientOcclusionResources>| {
                *frame += 1;
                if *frame == 40 {
                    assert_eq!(!views.is_empty(), expect_ao);
                }
            })
            .in_set(bevy::render::RenderSystems::Cleanup),
        );
    }
    if lens {
        app.add_systems(Startup, lens_fixture)
            .add_systems(Last, verify_lens_components);
        if moving {
            app.add_systems(Update, move_lens_fixture).add_systems(
                PreUpdate,
                drive_lens_camera
                    .after(bevy::input::InputSystems)
                    .before(game_core::ReadActions),
            );
        }
        let quality = graphics.quality().unwrap();
        app.sub_app_mut(bevy::render::RenderApp)
            .insert_resource(quality)
            .add_systems(
                bevy::render::Render,
                verify_lens_pipelines.in_set(bevy::render::RenderSystems::Cleanup),
            );
    }
    assert_eq!(app.run(), AppExit::Success);
}

#[derive(Resource)]
struct Probe {
    variant: String,
    graphics: display::Graphics,
}

fn probe_fixture(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    // A mipmapped checkerboard at a grazing angle makes anisotropy observable.
    // No production content loader or external texture is needed.
    let mut image = Image::new_uninit(
        Extent3d {
            width: 512,
            height: 512,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    let mut bytes = Vec::new();
    for level in 0..10 {
        let size = 512 >> level;
        for y in 0..size {
            for x in 0..size {
                let value = if level >= 2 {
                    188
                } else if (((x << level) / 4) + ((y << level) / 4)) % 2 == 0 {
                    255
                } else {
                    0
                };
                bytes.extend([value, value, value, 255]);
            }
        }
    }
    image.texture_descriptor.mip_level_count = 10;
    image.data = Some(bytes);
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(4., 20.))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(image)),
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(-3., 0.2, -6.),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.2, 3., 1.2))),
        MeshMaterial3d(materials.add(Color::srgb(0.8, 0.55, 0.25))),
        Transform::from_xyz(2.5, 1.5, -2.),
    ));
}

fn post_fixture(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    // Test only: amplify indirect light so SSAO contact darkening is visible;
    // leave the production meadow lighting unchanged.
    ambient.brightness = 500.;
    let gray = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.55, 0.55),
        perceptual_roughness: 1.,
        reflectance: 0.,
        ..default()
    });
    for (size, center) in [
        (Vec3::new(4., 0.2, 4.), Vec3::new(0., 0.2, -5.)),
        (Vec3::new(1.4, 1.2, 1.4), Vec3::new(-0.2, 0.9, -5.)),
        (Vec3::new(0.2, 2., 3.5), Vec3::new(1.7, 1.3, -5.)),
        (Vec3::new(3.5, 2., 0.2), Vec3::new(0., 1.3, -6.7)),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(gray.clone()),
            Transform::from_translation(center),
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(0.35).mesh().uv(32, 16))),
        MeshMaterial3d(materials.add(StandardMaterial {
            emissive: LinearRgba::rgb(50., 150., 300.),
            ..default()
        })),
        Transform::from_xyz(2.5, 3.4, -2.),
    ));
}

#[derive(Component)]
struct LensMover;

fn lens_fixture(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Three striped targets at different view depths, with equal projected detail.
    let light = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    let dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.08),
        unlit: true,
        ..default()
    });
    for (center, size, moves) in [
        (Vec3::new(-1.6, 2.6, 4.5), Vec2::new(0.8, 1.4), false),
        (Vec3::new(0.5, 2.7, 0.), Vec2::new(1.4, 1.6), true),
        (Vec3::new(5., 1.5, -12.), Vec2::new(3., 3.), false),
    ] {
        let mut target =
            commands.spawn((Transform::from_translation(center), Visibility::default()));
        if moves {
            target.insert(LensMover);
        }
        let stripe = meshes.add(Cuboid::new(size.x / 12., size.y, 0.15));
        target.with_children(|parent| {
            for i in 0..12 {
                parent.spawn((
                    Mesh3d(stripe.clone()),
                    MeshMaterial3d(if i % 2 == 0 {
                        light.clone()
                    } else {
                        dark.clone()
                    }),
                    Transform::from_xyz((i as f32 + 0.5) * size.x / 12. - size.x / 2., 0., 0.),
                ));
            }
        });
    }
}

fn move_lens_fixture(mut frame: Local<u32>, mut target: Single<&mut Transform, With<LensMover>>) {
    *frame += 1;
    if (51..=65).contains(&*frame) {
        target.translation.x += 0.22;
    }
}

fn drive_lens_camera(
    mut frame: Local<u32>,
    mut motion: ResMut<bevy::input::mouse::AccumulatedMouseMotion>,
) {
    *frame += 1;
    if (60..=65).contains(&*frame) {
        motion.delta = Vec2::new(24., 0.);
    }
}

type LensCamera = (
    Option<&'static DepthOfField>,
    Option<&'static MotionBlur>,
    Has<MotionVectorPrepass>,
);

fn verify_lens_components(probe: Res<Probe>, camera: Single<LensCamera, With<Camera3d>>) {
    let quality = probe.graphics.quality().unwrap();
    let (dof, blur, motion_vectors) = *camera;
    assert_eq!(
        dof.map(|dof| (dof.mode, dof.focal_distance, dof.aperture_f_stops)),
        quality
            .depth_of_field
            .map(|dof| (dof.mode, dof.focal_distance, dof.aperture_f_stops))
    );
    let has_blur = quality.motion_blur_shutter > 0.;
    assert_eq!(
        blur.map(|blur| (blur.shutter_angle, blur.samples)),
        has_blur.then_some((quality.motion_blur_shutter, quality.motion_blur_samples))
    );
    assert_eq!(motion_vectors, has_blur);
}

fn verify_lens_pipelines(
    mut frame: Local<u32>,
    quality: Res<game_rendering::Quality>,
    cache: Res<PipelineCache>,
    dof: Query<&DepthOfFieldPipelines>,
    auxiliary: Query<&AuxiliaryDepthOfFieldTexture>,
    blur: Query<&MotionBlurPipelineId>,
    prepasses: Query<&ViewPrepassTextures>,
) {
    *frame += 1;
    if *frame != 40 {
        return;
    }
    match quality.depth_of_field.map(|dof| dof.mode) {
        None => assert!(dof.is_empty()),
        Some(mode) => {
            let pipelines = match (mode, dof.single().unwrap()) {
                (
                    DepthOfFieldMode::Gaussian,
                    DepthOfFieldPipelines::Gaussian {
                        horizontal,
                        vertical,
                    },
                ) => [*horizontal, *vertical],
                (DepthOfFieldMode::Bokeh, DepthOfFieldPipelines::Bokeh { pass_0, pass_1 }) => {
                    [*pass_0, *pass_1]
                }
                _ => panic!("Wrong depth of field pipeline"),
            };
            assert!(
                pipelines
                    .into_iter()
                    .all(|id| cache.get_render_pipeline(id).is_some())
            );
        }
    }
    assert_eq!(
        !auxiliary.is_empty(),
        quality
            .depth_of_field
            .is_some_and(|dof| dof.mode == DepthOfFieldMode::Bokeh)
    );
    let has_blur = quality.motion_blur_shutter > 0.;
    assert_eq!(!blur.is_empty(), has_blur);
    assert_eq!(
        prepasses
            .iter()
            .any(|textures| textures.motion_vectors.is_some()),
        has_blur
    );
    if has_blur {
        assert!(
            cache
                .get_render_pipeline(blur.single().unwrap().0)
                .is_some()
        );
    }
}

type PostCamera = (
    &'static bevy::core_pipeline::tonemapping::Tonemapping,
    &'static bevy::camera::Exposure,
    Has<bevy::camera::Hdr>,
    Option<&'static bevy::post_process::bloom::Bloom>,
    Option<&'static bevy::render::view::ColorGrading>,
    Option<&'static bevy::pbr::ScreenSpaceAmbientOcclusion>,
);

fn verify_post_processing(probe: Res<Probe>, camera: Single<PostCamera, With<Camera3d>>) {
    let (tone, exposure, hdr, bloom, grading, ao) = *camera;
    let quality = probe.graphics.quality().unwrap();
    assert_eq!(*tone, quality.tonemapping);
    assert_eq!(exposure.ev100, quality.exposure_ev100);
    assert_eq!(hdr, quality.hdr);
    assert_eq!(
        bloom.map_or(0., |bloom| bloom.intensity),
        quality.bloom_intensity
    );
    assert_eq!(
        grading.map_or(1., |grading| grading.global.post_saturation),
        quality.color_saturation
    );
    assert_eq!(ao.map(|ao| ao.quality_level), quality.ambient_occlusion);
}

fn capture_probe(
    mut frame: Local<u32>,
    probe: Res<Probe>,
    camera: Single<(&Camera, &Msaa), With<Camera3d>>,
    light: Single<&DirectionalLight>,
    shadows: Res<bevy::light::DirectionalLightShadowMap>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    let moving = probe.variant.starts_with("lens-motion-");
    if *frame == 50 {
        let quality = probe.graphics.quality().unwrap();
        assert_eq!(
            camera.0.physical_target_size(),
            Some(UVec2::new(1280, 720) * quality.render_percent / 100)
        );
        assert_eq!(*camera.1, quality.msaa);
        assert_eq!(light.shadow_maps_enabled, quality.shadow_size != 0);
        if quality.shadow_size != 0 {
            assert_eq!(shadows.size, quality.shadow_size);
        }
    }
    let suffix = match (*frame, moving) {
        (50, false) | (65, true) => Some(""),
        (50, true) => Some("-still"),
        (58, true) => Some("-object"),
        (90, true) => Some("-settled"),
        _ => None,
    };
    if let Some(suffix) = suffix {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/quality-{}{suffix}.png",
                probe.variant
            )));
    }
    if *frame == if moving { 115 } else { 75 } {
        exit.write(AppExit::Success);
    }
}

fn verify_scaled(
    mut frames: Local<u32>,
    scene: Single<(&Camera, &Msaa), With<Camera3d>>,
    shadows: Res<bevy::light::DirectionalLightShadowMap>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    *frames += 1;
    if matches!(*frames, 75 | 815 | 875) {
        let expected = if *frames == 815 {
            UVec2::new(2580, 1080)
        } else {
            UVec2::new(960, 540)
        };
        assert_eq!(scene.0.physical_target_size(), Some(expected));
        assert_eq!(*scene.1, Msaa::Off);
        assert_eq!(shadows.size, 1024);
    }
    if matches!(*frames, 45 | 75 | 105) {
        keys.press(KeyCode::KeyC);
    } else {
        keys.release(KeyCode::KeyC);
    }
}

fn run_smoke(mut app: App) {
    app.add_systems(
        PreUpdate,
        drive
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
    );
    assert_eq!(app.run(), AppExit::Success);
}

#[allow(clippy::too_many_arguments)]
fn drive(
    mut frames: Local<u32>,
    mut wall: Local<Option<Entity>>,
    sight: Res<game_camera::SightLine>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<bevy::input::mouse::AccumulatedMouseMotion>,
    players: Query<&Transform, With<game_core::Player>>,
    mut events: MessageWriter<KeyboardInput>,
    window: Single<(Entity, &Window)>,
    mut pacing_start: Local<Option<std::time::Instant>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    hud: Query<&Text>,
    controls: Res<DebugControls>,
) {
    *frames += 1;
    let frame = *frames;
    let key = match frame {
        50 | 110 => Some(KeyCode::F3),
        80 | 140 => Some(KeyCode::F2),
        150 => Some(KeyCode::F1),
        495 => Some(KeyCode::ControlLeft),
        575 => Some(KeyCode::Space),
        155 | 260 | 750 | 980 => Some(KeyCode::F5),
        265 | 290 => Some(KeyCode::F4),
        _ => None,
    };
    if let Some(key) = key {
        keys.release(key);
        keys.press(key);
    }
    if frame == 981 {
        mouse.press(MouseButton::Right);
    }
    if frame == 985 {
        mouse.release(MouseButton::Right);
    }
    if (981..1010).contains(&frame) {
        motion.delta = Vec2::new(12., 0.);
    }
    if frame == 1010 {
        let player = players.single().unwrap();
        if player.forward().x < 0.9 || player.translation.xz().distance(Vec2::new(2., 3.)) > 0.01 {
            exit.write(AppExit::error());
            return;
        }
        keys.press(KeyCode::KeyW);
    }
    if frame == 550 {
        keys.release(KeyCode::ControlLeft);
    }
    if frame == 576 {
        keys.release(KeyCode::Space);
    }
    let line = match frame {
        160 => "teleport 2 3",
        165 => "speed 0.5",
        170 => "spawn cube",
        185 => "pause",
        190 => "inspect last",
        250 => "resume",
        755 => "resolution 3440 1440",
        780 => "vsync off",
        790 => "fps 30",
        835 => "fps 0",
        840 => "vsync on",
        845 => "resolution 1280 720",
        880 => "mode borderless",
        910 => "mode fullscreen",
        940 => "mode windowed",
        _ => "",
    };
    if !line.is_empty() {
        for (key_code, logical_key) in [
            (KeyCode::KeyA, Key::Character(line.into())),
            (KeyCode::Enter, Key::Enter),
        ] {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                events.write(KeyboardInput {
                    key_code,
                    logical_key: logical_key.clone(),
                    state,
                    text: match &logical_key {
                        Key::Character(value) if state.is_pressed() => Some(value.clone()),
                        _ => None,
                    },
                    repeat: false,
                    window: window.0,
                });
            }
        }
    }
    if matches!(
        frame,
        45 | 75 | 105 | 135 | 240 | 285 | 360 | 470 | 545 | 625 | 730 | 815 | 1050
    ) {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/debug-smoke-{frame}.png")));
    }
    if frame == 235 {
        assert!(
            hud.iter()
                .any(|t| t.0.contains("PAUSED  0.5x") && t.0.contains("RigidBody"))
        );
        assert!(controls.overlay && !controls.wireframe && !controls.colliders);
        if !hud.iter().any(|text| text.0.contains("Grounded    yes")) {
            exit.write(AppExit::error());
        }
    }
    if frame == 285 {
        assert!(controls.flying && !controls.console);
    }
    if frame == 320 {
        assert!(!controls.flying);
        *wall = Some(
            commands
                .spawn((
                    game_core::BoxSize(Vec3::new(8., 8., 0.2)),
                    game_core::BodyKind::Static,
                    game_core::SurfaceMaterial("sample".into()),
                    Transform::from_xyz(2., 3., 7.),
                ))
                .id(),
        );
    }
    if frame == 375 {
        if sight.obstruction.is_none() {
            exit.write(AppExit::error());
            return;
        }
        commands.entity(wall.take().unwrap()).despawn();
    }
    if frame == 490 {
        assert!(sight.obstruction.is_none());
    }
    if frame == 795 {
        *pacing_start = Some(std::time::Instant::now());
    }
    if frame == 825 {
        let elapsed = pacing_start.take().unwrap().elapsed();
        if window.1.physical_width() != 3440
            || window.1.physical_height() != 1440
            || elapsed.as_secs_f32() < 0.96
            || window.1.present_mode != bevy::window::PresentMode::AutoNoVsync
        {
            error!(
                "Unexpected window or pacing: {:?} {:?}",
                window.1.resolution, elapsed
            );
            exit.write(AppExit::error());
        }
    }
    if frame == 875 && window.1.physical_width() != 1280 {
        exit.write(AppExit::error());
        return;
    }
    use bevy::window::WindowMode;
    if (frame == 905 && (window.1.decorations || !matches!(window.1.mode, WindowMode::Windowed)))
        || (frame == 935 && !matches!(window.1.mode, WindowMode::BorderlessFullscreen(_)))
        || (frame == 975
            && (!window.1.decorations || !matches!(window.1.mode, WindowMode::Windowed)))
    {
        exit.write(AppExit::error());
    } else if frame == 1075 {
        let player = players.single().unwrap();
        let turned = player.forward().x > 0.9 && player.translation.x > 2.2;
        exit.write(if turned {
            AppExit::Success
        } else {
            AppExit::error()
        });
    }
}

#[test]
#[ignore = "requires a desktop GPU"]
fn winter_drive() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = build_app(false).unwrap();
    menu::add_pointer_test(&mut app);
    let night_model = std::env::var("RPG_NIGHT_DRIVE").ok();
    if night_model.as_deref() == Some("procedural") {
        app.insert_resource(
            ron::from_str::<game_app::avatar::SledVisual>("(model:None,scale:1.,forward:0.)")
                .unwrap(),
        );
    }
    let night = night_model.is_some();
    let capture_prefix = match night_model.as_deref() {
        Some("procedural") => "headlight-procedural",
        Some(_) => "headlight-imported",
        None => "winter",
    };
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    app.add_systems(
        PreUpdate,
        (move |mut frame: Local<u32>,
               mut keys: ResMut<ButtonInput<KeyCode>>,
               mut commands: Commands| {
            *frame += 1;
            match *frame {
                42 if night => {
                    commands.queue(|world: &mut World| {
                        assert!(crate::wilds::sky::request_hour(world, 0).unwrap());
                    });
                }
                60 => {
                    keys.press(KeyCode::KeyW);
                }
                172 => {
                    keys.release(KeyCode::KeyW);
                    keys.press(KeyCode::Space);
                }
                310 => {
                    keys.release(KeyCode::Space);
                    keys.press(KeyCode::KeyE);
                }
                311 => {
                    keys.release(KeyCode::KeyE);
                    keys.press(KeyCode::KeyS);
                }
                322 => {
                    keys.release(KeyCode::KeyS);
                }
                355 => {
                    keys.press(KeyCode::KeyE);
                }
                356 => {
                    keys.release(KeyCode::KeyE);
                    keys.press(KeyCode::KeyR);
                }
                420 => {
                    keys.release(KeyCode::KeyR);
                    keys.press(KeyCode::KeyW);
                    keys.press(KeyCode::KeyD);
                }
                464 => {
                    keys.release(KeyCode::KeyD);
                    keys.release(KeyCode::KeyW);
                }
                480 | 523 => {
                    keys.press(KeyCode::KeyM);
                }
                481 | 524 => {
                    keys.release(KeyCode::KeyM);
                }
                474 | 514 => {
                    keys.press(KeyCode::KeyC);
                }
                475 | 515 => {
                    keys.release(KeyCode::KeyC);
                }
                549 => {
                    keys.press(KeyCode::F2);
                }
                _ => (),
            }
        })
        .after(bevy::input::InputSystems)
        .before(game_core::ReadActions),
    );
    app.add_systems(
        Last,
        move |mut frame: Local<u32>,
              riders: Query<&Transform, With<game_core::Player>>,
              machines: Query<
            (&game_player::Snowmobile, &Transform),
            Without<game_core::Player>,
        >,
              lamps: Query<&SpotLight>,
              mut low_beam: Local<f32>,
              mut commands: Commands,
              mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if matches!(
                *frame,
                50 | 130 | 170 | 280 | 345 | 390 | 418 | 455 | 469 | 509 | 544 | 574
            ) || night && *frame == 75
            {
                let (pose, (sled, machine)) =
                    (riders.single().unwrap(), machines.single().unwrap());
                println!(
                    "{} {:?} parked={} machine {:?} {:.1} m/s",
                    *frame,
                    pose.translation,
                    sled.rider.is_none(),
                    machine.translation,
                    sled.speed
                );
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!(
                        "target/{capture_prefix}-{}.png",
                        *frame
                    )));
                if night {
                    let beam: f32 = lamps.iter().map(|lamp| lamp.intensity).sum();
                    assert_eq!(lamps.iter().count(), 2);
                    match *frame {
                        50 => {
                            assert!(beam > 0.);
                            *low_beam = beam;
                        }
                        170 => assert!(beam > *low_beam * 1.4),
                        345 => assert_eq!(beam, 0.),
                        455 => assert!(beam < *low_beam * 1.07),
                        _ => (),
                    }
                }
                match *frame {
                    170 => assert!(pose.translation.z < -7. && pose.translation.y.is_finite()),
                    280 => assert!(pose.translation.z < -18.),
                    390 => assert!(!sled.reverse),
                    418 => assert!(sled.reverse),
                    455 => assert!(sled.ski_angle > 0.3 && sled.speed < -1.),
                    345 => assert!(sled.rider.is_none()),
                    469 => assert!(
                        sled.reverse && sled.rider.is_some() && pose.translation.x.abs() > 0.05
                    ),
                    _ => (),
                }
            }
            if *frame == 599 {
                exit.write(AppExit::Success);
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}

/// Exercise the real asynchronous GLB path and the procedural replacement in separate processes.
#[test]
#[ignore = "requires a desktop GPU"]
fn sled_model_probe() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = build_app(false).unwrap();
    menu::add_pointer_test(&mut app);
    let missing = std::env::var_os("RPG_MISSING_SLED").is_some();
    if missing {
        app.insert_resource(
            ron::from_str::<game_app::avatar::SledVisual>(
                r#"(model:Some("missing_sled_fixture"),scale:1.,forward:0.)"#,
            )
            .unwrap(),
        );
    }
    app.add_systems(
        Last,
        move |mut frame: Local<u32>,
              machines: Query<(Entity, &Transform), With<game_player::Snowmobile>>,
              mut camera: Single<&mut GlobalTransform, With<game_core::MainCamera>>,
              parts: Query<(&Name, &InheritedVisibility)>,
              meshes: Query<(&ChildOf, &InheritedVisibility), With<Mesh3d>>,
              mut commands: Commands,
              mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if *frame < 50 {
                return;
            }
            let (owner, pose) = machines.single().unwrap();
            let center = pose.translation + Vec3::Y * 0.76;
            **camera = Transform::from_translation(center + Vec3::new(-2.95, 0.84, -2.62))
                .looking_at(center, Vec3::Y)
                .into();
            if *frame == 100 {
                for part in ["Ski.L", "Ski.R", "Handlebar", "Idlers 01"] {
                    assert_eq!(
                        parts
                            .iter()
                            .filter(|(name, v)| v.get() && name.as_str().ends_with(part))
                            .count(),
                        usize::from(!missing),
                        "{part}"
                    );
                }
                assert_eq!(
                    meshes.iter().any(|(p, v)| p.parent() == owner && v.get()),
                    missing
                );
                let name = if missing { "fallback" } else { "model" };
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("target/sled-{name}.png")));
            }
            if *frame == 120 {
                exit.write(AppExit::Success);
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}
