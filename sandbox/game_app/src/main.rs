mod audio_controls;
mod cursor;
#[cfg(feature = "debug-tools")]
mod debug;
mod gear;
mod menu;
mod menu_music;
mod multiplayer;
#[cfg(feature = "profile-systems")]
mod profiler;
mod wilds;

use bevy::prelude::*;
use game_app::{
    RidingPlugin, SnowmobileAudioPlugin,
    actors::SandboxPlayerPlugin,
    avatar::AvatarPlugin,
    controls::{Bindings, DesktopInputPlugin},
};
use game_audio::AudioEnginePlugin;
use game_camera::OrbitPlugin;
use game_physics::SimulationPlugin;
use game_player::PlayerPlugin;
use game_rendering::{GrassPlugin, PresentationPlugin, display};
use game_world::{Area, Phase, WorldPlugin};

fn main() -> AppExit {
    let start = match game_sessions::StartMode::parse(std::env::args_os().skip(1)) {
        Ok(start) => start,
        Err(error) => {
            eprintln!("{error}");
            return AppExit::error();
        }
    };
    match build_app(true) {
        Ok(mut app) => {
            app.insert_resource(start);
            app.run()
        }
        Err(error) => {
            eprintln!("level=ERROR {error}");
            AppExit::error()
        }
    }
}

fn context(module: &str, content: &str, error: String) -> String {
    format!("module={module:?} content={content:?} error={error:?}")
}

fn build_app(visible: bool) -> Result<App, String> {
    let settings = display::Settings::load("config/window.ron")
        .map_err(|e| context("game_app", "config/window.ron", e))?;
    let mut app = build_area(visible, settings, "assets", "wilderness")?;
    app.insert_resource(gear::items::Catalog::load("content/items.ron")?)
        .insert_resource(gear::upkeep::Tuning::load("config/upkeep.ron")?)
        .add_plugins((
            menu::MenuPlugin,
            gear::GearPlugin,
            menu_music::MenuMusicPlugin,
        ));
    Ok(app)
}

#[cfg(all(test, feature = "debug-tools"))]
fn build_configured(visible: bool, settings: display::Settings) -> Result<App, String> {
    build_with_assets(visible, settings, "assets")
}

#[cfg(all(test, feature = "debug-tools"))]
fn build_with_assets(
    visible: bool,
    settings: display::Settings,
    asset_root: &str,
) -> Result<App, String> {
    build_area(visible, settings, asset_root, "meadow")
}

fn build_area(
    visible: bool,
    settings: display::Settings,
    asset_root: &str,
    id: &str,
) -> Result<App, String> {
    let shader_preview = settings.graphics.shader_preview;
    let area = if id == "wilderness" {
        Area::wilderness()
    } else {
        Area::load(id).map_err(|e| context("game_world", id, e))?
    };
    let display = display::DisplayPlugin::new(settings)?;
    // All sandbox content is resolved from the workspace working directory.
    let file_path = std::path::absolute(asset_root)
        .map_err(|e| context("game_app", asset_root, e.to_string()))?
        .into_os_string()
        .into_string()
        .map_err(|_| context("game_app", asset_root, "Asset root must be UTF-8".into()))?;

    let mut app = App::new();
    app.insert_resource(game_app::avatar::SledVisual::load("config/sled_visual.ron"));

    let presentation = PresentationPlugin::with_shared_assets(
        &mut app,
        &file_path,
        std::path::Path::new(&file_path).join("shared"),
    );
    let plugins = DefaultPlugins.set(display.image_plugin()).set(AssetPlugin {
        file_path,
        ..default()
    });

    #[cfg(test)]
    let plugins = plugins.set(bevy::winit::WinitPlugin {
        run_on_any_thread: true,
    });

    #[cfg(feature = "debug-tools")]
    let plugins = {
        let debug_flags = bevy::render::RenderDebugFlags::ALLOW_COPIES_FROM_INDIRECT_PARAMETERS;
        plugins
            .set(bevy::render::RenderPlugin {
                synchronous_pipeline_compilation: cfg!(test),
                debug_flags,
                ..default()
            })
            .set(bevy::pbr::PbrPlugin {
                debug_flags,
                ..default()
            })
    };

    #[cfg(feature = "profile-systems")]
    let plugins = plugins.set(bevy::log::LogPlugin {
        custom_layer: profiler::install,
        ..default()
    });

    app.insert_resource(
        Bindings::load("config/controls.ron")
            .map_err(|e| context("game_input", "config/controls.ron", e))?,
    )
    .add_systems(
        PreUpdate,
        cursor::sync
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
    )
    .insert_resource(area)
    .add_plugins((plugins.set(display.window(visible)), display))
    .add_plugins((
        AudioEnginePlugin,
        WorldPlugin,
        SandboxPlayerPlugin,
        DesktopInputPlugin,
        PlayerPlugin::load("config/movement.ron")
            .map_err(|e| context("game_player", "config/movement.ron", e))?,
        OrbitPlugin::load("config/camera.ron")
            .map_err(|e| context("game_camera", "config/camera.ron", e))?,
        game_physics::PhysicsSettings::load("config/physics.ron")
            .map_err(|e| context("game_physics", "config/physics.ron", e))?,
        SimulationPlugin,
        game_physics::ControllerPlugin,
        presentation,
        GrassPlugin,
        AvatarPlugin,
    ));

    app.add_systems(
        PostUpdate,
        camera_clearance.in_set(game_camera::CheckSightLine),
    );

    app.add_plugins(
        RidingPlugin::load("config/snowmobile.ron")
            .map_err(|e| context("game_app", "config/snowmobile.ron", e))?,
    );

    // Spitfire snowmobile engine audio.
    app.insert_resource(audio_controls::load_settings()?)
        .add_plugins(SnowmobileAudioPlugin);

    if id == "wilderness" {
        app.add_plugins(wilds::WildsPlugin);
    }

    if shader_preview {
        app.add_plugins(game_rendering::ShaderPreviewPlugin(Phase::Sandbox));
    }

    #[cfg(feature = "debug-tools")]
    app.add_plugins(debug::DebugPlugin);

    Ok(app)
}

fn camera_clearance(scene: game_physics::SceneQuery, mut line: ResMut<game_camera::SightLine>) {
    if let Ok(direction) = Dir3::new(line.offset) {
        line.obstruction = scene
            .sphere(line.pivot, direction, line.offset.length(), 0.35)
            .map(|hit| hit.distance);
    }
}

#[cfg(all(test, feature = "debug-tools"))]
mod smoke;

#[cfg(all(test, feature = "debug-tools"))]
mod material_probe;

#[cfg(test)]
mod tests;
