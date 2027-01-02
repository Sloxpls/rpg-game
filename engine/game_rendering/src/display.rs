use bevy::{
    camera::Exposure,
    core_pipeline::tonemapping::Tonemapping,
    pbr::ScreenSpaceAmbientOcclusionQualityLevel,
    post_process::dof::{DepthOfField, DepthOfFieldMode},
    prelude::*,
    window::{MonitorSelection, PresentMode, WindowMode},
};
use serde::Deserialize;
use std::time::{Duration, Instant};

#[derive(Deserialize, Clone, Copy, Debug, Default)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}
impl Mode {
    fn window_mode(self) -> WindowMode {
        match self {
            Self::Windowed | Self::Borderless => WindowMode::Windowed,
            // Avoid exclusive mode changes. Windows can reject them and abort winit.
            Self::Fullscreen => WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
        }
    }
}

/// A game's window and graphics choices, read from its own RON file.
#[derive(Deserialize, Resource, Clone)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub title: String,
    width: u32,
    height: u32,
    mode: Mode,
    vsync: bool,
    fps_limit: u32,
    #[serde(default)]
    pub graphics: Graphics,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub struct Graphics {
    pub render_percent: u32,
    pub msaa: u8,
    pub anisotropy: u16,
    pub shadow_size: usize,
    pub ambient_occlusion: AmbientOcclusion,
    pub hdr: bool,
    pub tonemapping: ToneMapping,
    pub bloom_intensity: f32,
    pub color_saturation: f32,
    pub exposure_ev100: f32,
    pub depth_of_field: FocusMode,
    pub dof_focus_distance: f32,
    pub dof_aperture_f_stops: f32,
    pub motion_blur_shutter: f32,
    pub motion_blur_samples: u32,
    /// The game decides where its `ShaderPreviewPlugin` appears.
    pub shader_preview: bool,
}

#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum AmbientOcclusion {
    #[default]
    Off,
    Low,
    Medium,
    High,
}

#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToneMapping {
    #[default]
    TonyMcMapface,
    Linear,
    ReinhardLuminance,
    AcesFitted,
    Agx,
}

#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
pub enum FocusMode {
    #[default]
    Off,
    Gaussian,
    Bokeh,
}

impl Default for Graphics {
    fn default() -> Self {
        Self {
            render_percent: 100,
            msaa: 4,
            anisotropy: 1,
            shadow_size: 2048,
            ambient_occlusion: AmbientOcclusion::Off,
            hdr: false,
            tonemapping: ToneMapping::default(),
            bloom_intensity: 0.,
            color_saturation: 1.,
            exposure_ev100: Exposure::EV100_BLENDER,
            depth_of_field: FocusMode::Off,
            dof_focus_distance: 8.,
            dof_aperture_f_stops: 0.5,
            motion_blur_shutter: 0.,
            motion_blur_samples: 3,
            shader_preview: false,
        }
    }
}

impl Graphics {
    pub fn quality(self) -> Result<crate::Quality, &'static str> {
        if !(50..=100).contains(&self.render_percent) {
            return Err("Expected render_percent 50..100");
        }
        if !matches!(self.anisotropy, 1 | 2 | 4 | 8 | 16) {
            return Err("Expected anisotropy 1, 2, 4, 8 or 16");
        }
        if !matches!(self.shadow_size, 0 | 512 | 1024 | 2048 | 4096) {
            return Err("Expected shadow_size 0, 512, 1024, 2048 or 4096");
        }
        if !matches!(self.ambient_occlusion, AmbientOcclusion::Off) && self.msaa != 1 {
            return Err("Ambient occlusion requires msaa 1");
        }
        if !(0.0..=1.0).contains(&self.bloom_intensity) {
            return Err("Expected bloom_intensity 0..1");
        }
        if !(0.0..=2.0).contains(&self.color_saturation) {
            return Err("Expected color_saturation 0..2");
        }
        if !(0.0..=20.0).contains(&self.exposure_ev100) {
            return Err("Expected exposure_ev100 0..20");
        }
        if !self.hdr && (self.bloom_intensity > 0. || self.color_saturation != 1.) {
            return Err("Bloom and color grading require hdr: true");
        }
        if !(0.5..=100.0).contains(&self.dof_focus_distance) {
            return Err("Expected dof_focus_distance 0.5..100 metres");
        }
        if !(0.05..=32.0).contains(&self.dof_aperture_f_stops) {
            return Err("Expected dof_aperture_f_stops 0.05..32");
        }
        if !(0.0..=1.0).contains(&self.motion_blur_shutter) {
            return Err("Expected motion_blur_shutter 0..1");
        }
        if !(1..=8).contains(&self.motion_blur_samples) {
            return Err("Expected motion_blur_samples 1..8");
        }
        let depth_of_field = match self.depth_of_field {
            FocusMode::Off => None,
            FocusMode::Gaussian => Some(DepthOfFieldMode::Gaussian),
            FocusMode::Bokeh => Some(DepthOfFieldMode::Bokeh),
        }
        .map(|mode| DepthOfField {
            mode,
            focal_distance: self.dof_focus_distance,
            aperture_f_stops: self.dof_aperture_f_stops,
            // Bound pixel-space blur work even with an exaggerated aperture.
            max_circle_of_confusion_diameter: 16.,
            ..default()
        });
        Ok(crate::Quality {
            render_percent: self.render_percent,
            msaa: match self.msaa {
                1 => Msaa::Off,
                4 => Msaa::Sample4,
                _ => return Err("Expected msaa 1 or 4"),
            },
            anisotropy: self.anisotropy,
            shadow_size: self.shadow_size,
            ambient_occlusion: match self.ambient_occlusion {
                AmbientOcclusion::Off => None,
                AmbientOcclusion::Low => Some(ScreenSpaceAmbientOcclusionQualityLevel::Low),
                AmbientOcclusion::Medium => Some(ScreenSpaceAmbientOcclusionQualityLevel::Medium),
                AmbientOcclusion::High => Some(ScreenSpaceAmbientOcclusionQualityLevel::High),
            },
            hdr: self.hdr,
            tonemapping: match self.tonemapping {
                ToneMapping::TonyMcMapface => Tonemapping::TonyMcMapface,
                ToneMapping::Linear => Tonemapping::Linear,
                ToneMapping::ReinhardLuminance => Tonemapping::ReinhardLuminance,
                ToneMapping::AcesFitted => Tonemapping::AcesFitted,
                ToneMapping::Agx => Tonemapping::AgX,
            },
            bloom_intensity: self.bloom_intensity,
            color_saturation: self.color_saturation,
            exposure_ev100: self.exposure_ev100,
            depth_of_field,
            motion_blur_shutter: self.motion_blur_shutter,
            motion_blur_samples: self.motion_blur_samples,
        })
    }
}

impl Settings {
    pub fn load(path: &str) -> Result<Self, String> {
        let settings: Self = game_core::read_ron(path)?;
        settings.validate().map_err(String::from)?;
        Ok(settings)
    }

    fn validate(&self) -> Result<(), &'static str> {
        self.graphics.quality()?;
        if self.title.trim().is_empty() {
            return Err("Expected window title");
        }
        if !(640..=7680).contains(&self.width) || !(360..=4320).contains(&self.height) {
            return Err("Expected width 640..7680 and height 360..4320");
        }
        if self.fps_limit != 0 && !(15..=500).contains(&self.fps_limit) {
            return Err("Use fps 0 or 15..500");
        }
        Ok(())
    }

    fn present(&self) -> PresentMode {
        if self.vsync {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        }
    }
    fn window(&self, visible: bool) -> Window {
        Window {
            title: self.title.clone(),
            visible,
            resolution: (self.width, self.height).into(),
            mode: self.mode.window_mode(),
            decorations: !matches!(self.mode, Mode::Borderless),
            present_mode: self.present(),
            ..default()
        }
    }

    pub fn fullscreen(&self) -> bool {
        matches!(self.mode, Mode::Fullscreen)
    }

    pub fn vsync(&self) -> bool {
        self.vsync
    }

    /// Applies a console-style request, such as `["mode", "fullscreen"]`, before a window opens.
    pub fn adjust(&mut self, words: &[&str]) -> Result<(), &'static str> {
        match words {
            ["resolution", w, h] => {
                self.width = w.parse().map_err(|_| "Expected width")?;
                self.height = h.parse().map_err(|_| "Expected height")?;
                self.mode = Mode::Windowed;
            }
            ["mode", mode] => {
                self.mode = match *mode {
                    "windowed" => Mode::Windowed,
                    "borderless" => Mode::Borderless,
                    "fullscreen" => Mode::Fullscreen,
                    _ => return Err("Use windowed, borderless or fullscreen"),
                }
            }
            ["vsync", "on"] => self.vsync = true,
            ["vsync", "off"] => self.vsync = false,
            ["fps", fps] => self.fps_limit = fps.parse().map_err(|_| "Expected FPS limit")?,
            _ => {
                return Err(
                    "resolution W H | mode windowed/borderless/fullscreen | vsync on/off | fps N",
                );
            }
        }
        self.validate()
    }

    /// Applies a request like [`Self::adjust`] to the open window.
    pub fn change(world: &mut World, words: &[&str]) -> Result<String, &'static str> {
        let mut next = world.resource::<Self>().clone();
        next.adjust(words)?;
        let mut windows = world.query_filtered::<&mut Window, With<bevy::window::PrimaryWindow>>();
        let mut window = windows.single_mut(world).map_err(|_| "No primary window")?;
        if matches!(words[0], "resolution" | "mode") {
            window.mode = next.mode.window_mode();
            window.decorations = !matches!(next.mode, Mode::Borderless);
            if !matches!(next.mode, Mode::Fullscreen) {
                window
                    .resolution
                    .set_physical_resolution(next.width, next.height);
            }
        }
        if words[0] == "vsync" {
            window.present_mode = next.present();
        }
        let reply = format!(
            "{:?}   Windowed size {} x {}   VSync {}   FPS limit {}",
            next.mode, next.width, next.height, next.vsync, next.fps_limit
        );
        world.insert_resource(next);
        Ok(reply)
    }
}

/// Applies one game's [`Settings`]. Pass `window` and `image_plugin` to Bevy's `DefaultPlugins`.
pub struct DisplayPlugin {
    settings: Settings,
    quality: crate::Quality,
}

impl DisplayPlugin {
    pub fn load(path: &str) -> Result<Self, String> {
        Ok(Self::new(Settings::load(path)?)?)
    }

    pub fn new(settings: Settings) -> Result<Self, &'static str> {
        let quality = settings.graphics.quality()?;
        Ok(Self { settings, quality })
    }

    pub fn window(&self, visible: bool) -> WindowPlugin {
        WindowPlugin {
            primary_window: Some(self.settings.window(visible)),
            ..default()
        }
    }

    pub fn image_plugin(&self) -> ImagePlugin {
        self.quality.image_plugin()
    }
}

impl Plugin for DisplayPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.quality)
            .insert_resource(self.settings.clone())
            .add_systems(Last, pace);
    }
}

/// Caps the frame rate. Real wall time keeps a debug pause from affecting frame pacing.
fn pace(settings: Res<Settings>, mut previous: Local<Option<Instant>>) {
    if settings.fps_limit == 0 {
        *previous = None;
        return;
    }
    if let Some(start) = *previous {
        let interval = Duration::from_secs_f64(1. / settings.fps_limit as f64);
        if let Some(wait) = interval.checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
    }
    *previous = Some(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::window::PrimaryWindow;

    #[test]
    fn rejects_invalid_changes_and_applies_valid_modes() {
        let mut world = World::new();
        let config = Settings::load("fixtures/window.ron").unwrap();
        let id = world.spawn((config.window(false), PrimaryWindow)).id();
        world.insert_resource(config);
        for words in [
            vec!["resolution", "0", "720"],
            vec!["fps", "-1"],
            vec!["fps", "501"],
            vec!["mode", "invalid"],
            vec!["vsync", "maybe"],
        ] {
            assert!(Settings::change(&mut world, &words).is_err());
        }
        assert_eq!(world.get::<Window>(id).unwrap().physical_width(), 1280);
        for mode in ["fullscreen", "borderless", "windowed"] {
            Settings::change(&mut world, &["mode", mode]).unwrap();
            let window = world.get::<Window>(id).unwrap();
            assert_eq!(window.decorations, mode != "borderless");
            assert!(matches!(
                (mode, window.mode),
                ("fullscreen", WindowMode::BorderlessFullscreen(_))
                    | ("borderless", WindowMode::Windowed)
                    | ("windowed", WindowMode::Windowed)
            ));
        }
        Settings::change(&mut world, &["resolution", "3440", "1440"]).unwrap();
        Settings::change(&mut world, &["vsync", "off"]).unwrap();
        Settings::change(&mut world, &["fps", "60"]).unwrap();
        let window = world.get::<Window>(id).unwrap();
        assert_eq!(window.physical_width(), 3440);
        assert_eq!(window.present_mode, PresentMode::AutoNoVsync);
        assert_eq!(world.resource::<Settings>().fps_limit, 60);
        assert!(Settings::load("Cargo.toml").is_err());
    }
}

#[cfg(test)]
mod graphics_tests {
    use super::*;

    #[test]
    fn plugin_applies_the_chosen_settings() {
        let mut settings = Settings::load("fixtures/window.ron").unwrap();
        settings.width = 1920;
        settings.graphics.render_percent = 75;
        settings.graphics.anisotropy = 8;
        let display = DisplayPlugin::new(settings.clone()).unwrap();
        let window = display.window(false).primary_window.unwrap();
        assert_eq!(window.physical_width(), 1920);
        assert!(!window.visible);
        assert_eq!(display.image_plugin().default_sampler.anisotropy_clamp, 8);
        let mut app = App::new();
        app.add_plugins(display);
        app.update();
        assert_eq!(app.world().resource::<crate::Quality>().render_percent, 75);
        assert_eq!(app.world().resource::<Settings>().width, 1920);

        settings.graphics.render_percent = 10;
        assert!(DisplayPlugin::new(settings).is_err());
    }

    #[test]
    fn legacy_defaults_and_invalid_quality_values() {
        let defaults = Graphics::default();
        let quality = defaults.quality().unwrap();
        assert_eq!(quality.msaa, Msaa::default());
        assert_eq!(quality.render_percent, 100);
        assert!(!quality.hdr);
        assert!(quality.ambient_occlusion.is_none());
        assert_eq!(quality.tonemapping, Tonemapping::default());
        assert_eq!(quality.bloom_intensity, 0.);
        assert_eq!(quality.color_saturation, 1.);
        assert_eq!(quality.exposure_ev100, Exposure::EV100_BLENDER);
        assert!(quality.depth_of_field.is_none());
        assert_eq!(quality.motion_blur_shutter, 0.);
        assert!(!defaults.shader_preview);
        assert_eq!(
            quality.shadow_size,
            bevy::light::DirectionalLightShadowMap::default().size
        );
        for graphics in [
            Graphics {
                render_percent: 49,
                ..defaults
            },
            Graphics {
                render_percent: 101,
                ..defaults
            },
            Graphics {
                msaa: 2,
                ..defaults
            },
            Graphics {
                anisotropy: 0,
                ..defaults
            },
            Graphics {
                anisotropy: 32,
                ..defaults
            },
            Graphics {
                shadow_size: 8192,
                ..defaults
            },
        ] {
            assert!(graphics.quality().is_err());
        }
        for anisotropy in [1, 2, 4, 8, 16] {
            let quality = Graphics {
                anisotropy,
                ..defaults
            }
            .quality()
            .unwrap();
            let sampler = quality.image_plugin().default_sampler;
            assert_eq!(sampler.anisotropy_clamp, anisotropy);
            assert_eq!(sampler.min_filter, bevy::image::ImageFilterMode::Linear);
            assert_eq!(sampler.mag_filter, bevy::image::ImageFilterMode::Linear);
            assert_eq!(sampler.mipmap_filter, bevy::image::ImageFilterMode::Linear);
        }
        for (msaa, expected) in [(1, Msaa::Off), (4, Msaa::Sample4)] {
            assert_eq!(
                Graphics { msaa, ..defaults }.quality().unwrap().msaa,
                expected
            );
        }
        for shadow_size in [0, 512, 1024, 2048, 4096] {
            assert_eq!(
                Graphics {
                    shadow_size,
                    ..defaults
                }
                .quality()
                .unwrap()
                .shadow_size,
                shadow_size
            );
        }
    }

    #[test]
    fn validates_post_processing_and_legacy_ron() {
        let path = std::env::temp_dir().join(format!("graphics-{}.ron", std::process::id()));
        let file = path.to_str().unwrap();
        for graphics in [
            "(ambient_occlusion:high,msaa:4)",
            "(ambient_occlusion:unknown)",
            "(tonemapping:unknown)",
            "(bloom_intensity:0.1)",
            "(color_saturation:0.5)",
            "(hdr:true,bloom_intensity:1.1)",
            "(hdr:true,bloom_intensity:NaN)",
            "(hdr:true,color_saturation:-0.1)",
            "(hdr:true,color_saturation:2.1)",
            "(exposure_ev100:inf)",
            "(exposure_ev100:-1.)",
            "(exposure_ev100:21.)",
            "(unknown:1)",
            "(shader_preview:1)",
        ] {
            std::fs::write(&path, graphics).unwrap();
            assert!(
                game_core::read_ron::<Graphics>(file)
                    .and_then(|settings| settings.quality().map_err(str::to_owned))
                    .is_err(),
                "{graphics}"
            );
        }
        // Existing files need not include new fields.
        std::fs::write(
            &path,
            "(render_percent:75,msaa:1,anisotropy:4,shadow_size:1024)",
        )
        .unwrap();
        let legacy = game_core::read_ron::<Graphics>(file)
            .unwrap()
            .quality()
            .unwrap();
        assert!(!legacy.hdr && legacy.ambient_occlusion.is_none());
        assert_eq!(legacy.exposure_ev100, Exposure::EV100_BLENDER);
        std::fs::write(&path, "(shader_preview:true)").unwrap();
        assert!(
            game_core::read_ron::<Graphics>(file)
                .unwrap()
                .shader_preview
        );
        for (name, expected) in [
            ("low", ScreenSpaceAmbientOcclusionQualityLevel::Low),
            ("medium", ScreenSpaceAmbientOcclusionQualityLevel::Medium),
            ("high", ScreenSpaceAmbientOcclusionQualityLevel::High),
        ] {
            std::fs::write(&path, format!("(msaa:1,ambient_occlusion:{name},hdr:true,bloom_intensity:0.15,color_saturation:0.5,exposure_ev100:10.7)")).unwrap();
            let quality = game_core::read_ron::<Graphics>(file)
                .unwrap()
                .quality()
                .unwrap();
            assert_eq!(quality.ambient_occlusion, Some(expected));
            assert!(quality.hdr);
            assert_eq!(quality.bloom_intensity, 0.15);
            assert_eq!(quality.color_saturation, 0.5);
            assert_eq!(quality.exposure_ev100, 10.7);
        }
        for (name, expected) in [
            ("tony_mc_mapface", Tonemapping::TonyMcMapface),
            ("linear", Tonemapping::Linear),
            ("reinhard_luminance", Tonemapping::ReinhardLuminance),
            ("aces_fitted", Tonemapping::AcesFitted),
            ("agx", Tonemapping::AgX),
        ] {
            std::fs::write(&path, format!("(tonemapping:{name})")).unwrap();
            assert_eq!(
                game_core::read_ron::<Graphics>(file)
                    .unwrap()
                    .quality()
                    .unwrap()
                    .tonemapping,
                expected
            );
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn validates_optional_lens_effects() {
        let path = std::env::temp_dir().join(format!("lens-{}.ron", std::process::id()));
        let file = path.to_str().unwrap();
        for invalid in [
            "(depth_of_field:",
            "(depth_of_field:unknown)",
            "(dof_focus_distance:0.1)",
            "(dof_focus_distance:101.)",
            "(dof_focus_distance:NaN)",
            "(dof_aperture_f_stops:0.)",
            "(dof_aperture_f_stops:33.)",
            "(dof_aperture_f_stops:inf)",
            "(motion_blur_shutter:-0.1)",
            "(motion_blur_shutter:1.1)",
            "(motion_blur_shutter:NaN)",
            "(motion_blur_samples:0)",
            "(motion_blur_samples:9)",
        ] {
            std::fs::write(&path, invalid).unwrap();
            assert!(
                game_core::read_ron::<Graphics>(file)
                    .and_then(|settings| settings.quality().map_err(str::to_owned))
                    .is_err(),
                "{invalid}"
            );
        }
        for (name, mode) in [
            ("gaussian", DepthOfFieldMode::Gaussian),
            ("bokeh", DepthOfFieldMode::Bokeh),
        ] {
            std::fs::write(&path, format!("(depth_of_field:{name},dof_focus_distance:4.5,dof_aperture_f_stops:0.125,motion_blur_shutter:0.5,motion_blur_samples:4)")).unwrap();
            let quality = game_core::read_ron::<Graphics>(file)
                .unwrap()
                .quality()
                .unwrap();
            let dof = quality.depth_of_field.unwrap();
            assert_eq!(dof.mode, mode);
            assert_eq!(dof.focal_distance, 4.5);
            assert_eq!(dof.aperture_f_stops, 0.125);
            assert_eq!(dof.max_circle_of_confusion_diameter, 16.);
            assert_eq!(quality.motion_blur_shutter, 0.5);
            assert_eq!(quality.motion_blur_samples, 4);
        }
        std::fs::write(&path, "()").unwrap();
        let legacy = game_core::read_ron::<Graphics>(file)
            .unwrap()
            .quality()
            .unwrap();
        assert!(legacy.depth_of_field.is_none());
        assert_eq!(legacy.motion_blur_shutter, 0.);
        std::fs::remove_file(path).unwrap();
    }
}
