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

#[derive(Component)]
pub(super) struct Canvas;

// Keep the interface at native resolution. At 100% skip the extra pass entirely.
pub(super) fn scale_output(
    mut commands: Commands,
    quality: Res<Quality>,
    camera: Single<(Entity, &mut Camera), With<MainCamera>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut images: ResMut<Assets<Image>>,
) {
    if quality.render_percent == 100 {
        return;
    }
    let Some(window) = window else {
        // Offscreen callers own their render target rather than a desktop canvas.
        return;
    };
    let size = quality.extent(&window);
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
    image.sampler = bevy::image::ImageSampler::linear();
    let handle = images.add(image);
    let (id, mut camera) = camera.into_inner();
    camera.order = -1;
    commands
        .entity(id)
        .insert(RenderTarget::Image(handle.clone().into()));
    let layer = RenderLayers::layer(1);
    commands.spawn((Camera2d, Msaa::Off, layer.clone()));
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
    if let Some(image) = images.get(&canvas.image)
        && image.size() != size
    {
        let mut extent = image.texture_descriptor.size;
        extent.width = size.x;
        extent.height = size.y;
        images.get_mut(&canvas.image).unwrap().resize(extent);
    }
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
