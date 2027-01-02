use bevy::{
    camera::{Exposure, Hdr, RenderTarget, visibility::RenderLayers},
    core_pipeline::{core_3d::DEPTH_PREPASS_TEXTURE_SUPPORTED, tonemapping::Tonemapping},
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::{bloom::Bloom, dof::DepthOfField, motion_blur::MotionBlur},
    prelude::*,
    render::{render_resource::TextureFormat, renderer::RenderDevice, view::ColorGrading},
    window::PrimaryWindow,
};
use game_core::MainCamera;

#[derive(Resource, Clone, Copy)]
pub struct Quality {
    pub render_percent: u32,
    pub msaa: Msaa,
    pub anisotropy: u16,
    pub shadow_size: usize,
    pub ambient_occlusion: Option<ScreenSpaceAmbientOcclusionQualityLevel>,
    pub hdr: bool,
    pub tonemapping: Tonemapping,
    pub bloom_intensity: f32,
    pub color_saturation: f32,
    pub exposure_ev100: f32,
    pub depth_of_field: Option<DepthOfField>,
    pub motion_blur_shutter: f32,
    pub motion_blur_samples: u32,
}

/// How much work the graphics card gets. A preset leaves the colors and effects of a game alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Preset {
    Low,
    Medium,
    High,
    Ultra,
}

impl Preset {
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Ultra => "Ultra",
        }
    }

    /// The preset that these values belong to, if any.
    pub fn of(quality: &Quality) -> Option<Self> {
        let values = |q: &Quality| (q.render_percent, q.msaa, q.shadow_size);
        Self::ALL.into_iter().find(|preset| {
            let mut changed = *quality;
            preset.apply(&mut changed);
            values(&changed) == values(quality)
        })
    }

    pub fn apply(self, quality: &mut Quality) {
        let (percent, msaa, shadows) = match self {
            Self::Low => (75, Msaa::Off, 1024),
            Self::Medium => (100, Msaa::Off, 1024),
            Self::High => (100, Msaa::Sample4, 2048),
            Self::Ultra => (100, Msaa::Sample4, 4096),
        };
        quality.render_percent = percent;
        quality.shadow_size = shadows;
        // The two do not work together.
        if quality.ambient_occlusion.is_none() {
            quality.msaa = msaa;
        }
    }
}

impl Default for Quality {
    fn default() -> Self {
        Self {
            render_percent: 100,
            msaa: Msaa::Sample4,
            anisotropy: 1,
            shadow_size: 2048,
            ambient_occlusion: None,
            hdr: false,
            tonemapping: Tonemapping::default(),
            bloom_intensity: 0.,
            color_saturation: 1.,
            exposure_ev100: Exposure::EV100_BLENDER,
            depth_of_field: None,
            motion_blur_shutter: 0.,
            motion_blur_samples: 3,
        }
    }
}

// Only the scene camera receives these effects. The scaled output camera and UI
// continue to present in display color space.
pub(super) fn configure_camera(
    quality: &Quality,
    camera: &mut EntityCommands,
    device: Option<&RenderDevice>,
) {
    camera.insert((
        quality.tonemapping,
        Exposure {
            ev100: quality.exposure_ev100,
        },
    ));
    if quality.hdr {
        camera.insert(Hdr);
        if quality.color_saturation != 1. {
            let mut grading = ColorGrading::default();
            grading.global.post_saturation = quality.color_saturation;
            camera.insert(grading);
        }
        if quality.bloom_intensity > 0. {
            camera.insert(Bloom {
                intensity: quality.bloom_intensity,
                ..Bloom::NATURAL
            });
        }
    }
    if let Some(quality_level) = quality.ambient_occlusion {
        // Match Bevy's SSAO plugin capability gate. Skip its prepasses as well
        // if the renderer cannot actually execute the effect.
        if device.is_some_and(|device| device.limits().max_storage_textures_per_shader_stage >= 5) {
            camera.insert(ScreenSpaceAmbientOcclusion {
                quality_level,
                ..default()
            });
        } else {
            warn!("SSAO requested but unavailable on this renderer; continuing without it");
        }
    }
    if let Some(dof) = quality.depth_of_field {
        if DEPTH_PREPASS_TEXTURE_SUPPORTED {
            camera.insert(dof);
        } else {
            warn!(
                "Depth of field requested but depth textures are unsupported; continuing without it"
            );
        }
    }
    // Do not request the motion-vector prepass at all when blur is disabled.
    if quality.motion_blur_shutter > 0. && quality.motion_blur_samples > 0 {
        camera.insert(MotionBlur {
            shutter_angle: quality.motion_blur_shutter,
            samples: quality.motion_blur_samples,
        });
    }
}

impl Quality {
    pub fn image_plugin(self) -> ImagePlugin {
        let mut plugin = ImagePlugin::default_linear();
        plugin.default_sampler.anisotropy_clamp = self.anisotropy;
        plugin
    }

    fn extent(&self, window: &Window) -> UVec2 {
        ((window.physical_size() * self.render_percent + UVec2::splat(50)) / 100).max(UVec2::ONE)
    }
}

/// Shows the scene enlarged when it is drawn smaller than the window.
#[derive(Component)]
pub(super) struct Canvas;

/// The camera that shows the canvas.
#[derive(Component)]
pub(super) struct CanvasCamera;

/// The light whose shadows follow the quality.
#[derive(Component)]
pub(super) struct Sun;

type CanvasPart = Or<(With<Canvas>, With<CanvasCamera>)>;

// Keep the interface at native resolution. At 100% skip the extra pass entirely.
pub(super) fn scale_output(
    mut commands: Commands,
    quality: Res<Quality>,
    camera: Single<(Entity, &mut Camera), With<MainCamera>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut images: ResMut<Assets<Image>>,
    canvas: Query<(Entity, Option<&Sprite>), CanvasPart>,
) {
    let (id, mut camera) = camera.into_inner();
    if quality.render_percent == 100 {
        if !canvas.is_empty() {
            for (part, _) in &canvas {
                commands.entity(part).despawn();
            }
            camera.order = 0;
            commands.entity(id).insert(RenderTarget::default());
        }
        return;
    }
    let Some(window) = window else {
        // Offscreen callers own their render target rather than a desktop canvas.
        return;
    };
    let size = quality.extent(&window);
    if let Some(sprite) = canvas.iter().find_map(|(_, sprite)| sprite) {
        fit(&mut images, &sprite.image, size);
        return;
    }
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
    image.sampler = bevy::image::ImageSampler::linear();
    let handle = images.add(image);
    camera.order = -1;
    commands
        .entity(id)
        .insert(RenderTarget::Image(handle.clone().into()));
    let layer = RenderLayers::layer(1);
    commands.spawn((CanvasCamera, Camera2d, Msaa::Off, layer.clone()));
    commands.spawn((
        Canvas,
        Sprite {
            image: handle,
            custom_size: Some(window.size()),
            ..default()
        },
        layer,
    ));
}

fn fit(images: &mut Assets<Image>, handle: &Handle<Image>, size: UVec2) {
    if let Some(image) = images.get(handle)
        && image.size() != size
    {
        let mut extent = image.texture_descriptor.size;
        extent.width = size.x;
        extent.height = size.y;
        images.get_mut(handle).unwrap().resize(extent);
    }
}

/// Follow a change while the game runs. Resolution scale has its own system, and the remaining
/// values are only read at the start.
pub(super) fn update(
    mut commands: Commands,
    quality: Res<Quality>,
    mut cameras: Query<&mut Msaa, With<MainCamera>>,
    mut suns: Query<&mut DirectionalLight, With<Sun>>,
) {
    for mut msaa in &mut cameras {
        msaa.set_if_neq(quality.msaa);
    }
    for mut sun in &mut suns {
        sun.shadow_maps_enabled = quality.shadow_size > 0;
    }
    if quality.shadow_size > 0 {
        commands.insert_resource(bevy::light::DirectionalLightShadowMap {
            size: quality.shadow_size,
        });
    }
}

type ChangedPrimaryWindow = (With<PrimaryWindow>, Changed<Window>);

pub(super) fn resize(
    window: Option<Single<&Window, ChangedPrimaryWindow>>,
    quality: Res<Quality>,
    canvas: Option<Single<&mut Sprite, With<Canvas>>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(window), Some(mut canvas)) = (window, canvas) else {
        return;
    };
    let size = quality.extent(&window);
    fit(&mut images, &canvas.image, size);
    if canvas.custom_size != Some(window.size()) {
        canvas.custom_size = Some(window.size());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::core_pipeline::prepass::MotionVectorPrepass;

    #[test]
    fn scaled_output_reuses_image_on_resize_and_native_skips_canvas() {
        for render_percent in [100, 75, 50] {
            let mut app = App::new();
            app.init_resource::<Assets<Image>>()
                .init_resource::<crate::Environment>()
                .insert_resource(Quality {
                    render_percent,
                    shadow_size: 0,
                    ..default()
                })
                .add_systems(Startup, (crate::setup, scale_output).chain())
                .add_systems(Update, resize);
            let window = app
                .world_mut()
                .spawn((
                    Window {
                        resolution: (1280, 720).into(),
                        ..default()
                    },
                    PrimaryWindow,
                ))
                .id();
            app.update();
            let world = app.world_mut();
            assert!(
                !world
                    .query::<&DirectionalLight>()
                    .single(world)
                    .unwrap()
                    .shadow_maps_enabled
            );
            let mut sprites = world.query_filtered::<&Sprite, With<Canvas>>();
            if render_percent == 100 {
                assert_eq!(sprites.iter(world).count(), 0);
                continue;
            }
            let handle = sprites.single(world).unwrap().image.clone();
            for (width, height, dpi) in [(1280, 720, 1.), (3441, 1441, 2.), (1280, 720, 1.)] {
                let mut window = app.world_mut().get_mut::<Window>(window).unwrap();
                window.resolution.set_physical_resolution(width, height);
                window.resolution.set_scale_factor_override(Some(dpi));
                app.update();
                let sprite = sprites.single(app.world()).unwrap();
                assert_eq!(sprite.image, handle);
                assert_eq!(
                    sprite.custom_size,
                    Some(Vec2::new(width as f32, height as f32) / dpi)
                );
                assert_eq!(
                    app.world()
                        .resource::<Assets<Image>>()
                        .get(&handle)
                        .unwrap()
                        .size(),
                    (UVec2::new(width, height) * render_percent + UVec2::splat(50)) / 100
                );
            }
        }
    }

    #[test]
    fn presets_change_a_running_game_and_back() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<crate::Environment>()
            .init_resource::<Quality>()
            .add_systems(Startup, (crate::setup, scale_output).chain())
            .add_systems(Update, (update, scale_output, resize).chain());
        let window = Window {
            resolution: (1280, 720).into(),
            ..default()
        };
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        for (preset, width, msaa, shadows) in [
            (Preset::Low, Some(960), Msaa::Off, 1024),
            (Preset::Ultra, None, Msaa::Sample4, 4096),
            (Preset::Low, Some(960), Msaa::Off, 1024),
            (Preset::Medium, None, Msaa::Off, 1024),
            (Preset::High, None, Msaa::Sample4, 2048),
        ] {
            preset.apply(&mut app.world_mut().resource_mut::<Quality>());
            app.update();
            let world = app.world_mut();
            let (camera, target, found) = world
                .query_filtered::<(&Camera, &RenderTarget, &Msaa), With<MainCamera>>()
                .single(world)
                .unwrap();
            assert_eq!(*found, msaa, "{preset:?}");
            assert_eq!(camera.order, if width.is_some() { -1 } else { 0 });
            assert_eq!(matches!(target, RenderTarget::Image(_)), width.is_some());
            let map = world.resource::<bevy::light::DirectionalLightShadowMap>();
            assert_eq!(map.size, shadows);
            let mut canvas = world.query_filtered::<&Sprite, With<Canvas>>();
            let image = canvas.iter(world).next().map(|sprite| sprite.image.id());
            let size = image.map(|id| world.resource::<Assets<Image>>().get(id).unwrap().width());
            assert_eq!(size, width, "{preset:?}");
            let mut cameras = world.query_filtered::<(), With<CanvasCamera>>();
            assert_eq!(cameras.iter(world).count(), width.iter().count());
        }
    }

    #[test]
    fn high_is_the_default_and_ambient_occlusion_keeps_msaa_off() {
        let (mut high, default) = (Quality::default(), Quality::default());
        assert_eq!(Preset::of(&default), Some(Preset::High));
        let odd = Quality {
            shadow_size: 512,
            ..default
        };
        assert_eq!(Preset::of(&odd), None);
        Preset::High.apply(&mut high);
        assert_eq!(
            (high.render_percent, high.msaa, high.shadow_size),
            (default.render_percent, default.msaa, default.shadow_size)
        );
        let mut shaded = Quality {
            ambient_occlusion: Some(ScreenSpaceAmbientOcclusionQualityLevel::Low),
            msaa: Msaa::Off,
            ..default
        };
        Preset::Ultra.apply(&mut shaded);
        assert_eq!(shaded.msaa, Msaa::Off);
    }

    #[test]
    fn offscreen_app_does_not_create_desktop_canvas() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<crate::Environment>()
            .insert_resource(Quality {
                render_percent: 75,
                ..default()
            })
            .add_systems(Startup, (crate::setup, scale_output).chain())
            .add_systems(Update, resize);
        app.update();
        let world = app.world_mut();
        assert_eq!(
            world
                .query_filtered::<Entity, With<Canvas>>()
                .iter(world)
                .count(),
            0
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<MainCamera>>()
                .iter(world)
                .count(),
            1
        );
    }

    #[test]
    fn only_scene_camera_receives_post_processing_and_no_device_skips_ssao() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<crate::Environment>()
            .insert_resource(Quality {
                render_percent: 75,
                msaa: Msaa::Off,
                hdr: true,
                tonemapping: Tonemapping::AgX,
                bloom_intensity: 0.15,
                color_saturation: 0.5,
                exposure_ev100: 10.7,
                ambient_occlusion: Some(ScreenSpaceAmbientOcclusionQualityLevel::Medium),
                ..default()
            })
            .add_systems(Startup, (crate::setup, scale_output).chain());
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        let world = app.world_mut();
        let camera = world
            .query_filtered::<Entity, With<MainCamera>>()
            .single(world)
            .unwrap();
        let scene = world.entity(camera);
        assert!(scene.contains::<Hdr>());
        assert_eq!(scene.get::<Tonemapping>(), Some(&Tonemapping::AgX));
        assert_eq!(scene.get::<Bloom>().unwrap().intensity, 0.15);
        assert_eq!(scene.get::<Exposure>().unwrap().ev100, 10.7);
        assert_eq!(
            scene.get::<ColorGrading>().unwrap().global.post_saturation,
            0.5
        );
        assert!(!scene.contains::<ScreenSpaceAmbientOcclusion>());
        let display = world
            .query_filtered::<Entity, With<Camera2d>>()
            .single(world)
            .unwrap();
        let display = world.entity(display);
        assert!(!display.contains::<Hdr>());
        assert!(!display.contains::<Bloom>());
        assert!(!display.contains::<ColorGrading>());
    }

    #[test]
    fn optional_lens_effects_only_attach_to_scene_camera() {
        for enabled in [false, true] {
            let mut app = App::new();
            app.init_resource::<Assets<Image>>()
                .init_resource::<crate::Environment>()
                .insert_resource(Quality {
                    render_percent: 75,
                    depth_of_field: enabled.then_some(DepthOfField {
                        focal_distance: 6.,
                        ..default()
                    }),
                    motion_blur_shutter: if enabled { 0.5 } else { 0. },
                    motion_blur_samples: 4,
                    ..default()
                })
                .add_systems(Startup, (crate::setup, scale_output).chain());
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            app.update();
            let world = app.world_mut();
            let scene = world
                .query_filtered::<Entity, With<MainCamera>>()
                .single(world)
                .unwrap();
            let scene = world.entity(scene);
            assert_eq!(
                scene.get::<DepthOfField>().map(|dof| dof.focal_distance),
                (enabled && DEPTH_PREPASS_TEXTURE_SUPPORTED).then_some(6.)
            );
            assert_eq!(
                scene
                    .get::<MotionBlur>()
                    .map(|blur| (blur.shutter_angle, blur.samples)),
                enabled.then_some((0.5, 4))
            );
            assert_eq!(scene.contains::<MotionVectorPrepass>(), enabled);
            let display = world
                .query_filtered::<Entity, With<Camera2d>>()
                .single(world)
                .unwrap();
            let display = world.entity(display);
            assert!(!display.contains::<DepthOfField>());
            assert!(!display.contains::<MotionBlur>());
            assert!(!display.contains::<MotionVectorPrepass>());
        }
    }
}
