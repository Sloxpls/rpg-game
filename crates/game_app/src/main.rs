use bevy::prelude::*;
use game_core::read_ron;
use game_physics::SimulationPlugin;
use game_rendering::PresentationPlugin;
use game_world::{Area, WorldPlugin};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    title: String,
    width: u32,
    height: u32,
}

fn main() -> Result<AppExit, String> {
    let settings: Settings = read_ron("config/window.ron")?;
    if settings.width == 0 || settings.height == 0 {
        return Err("config/window.ron requires positive dimensions".into());
    }
    let area = Area::load("test")?;
    let window = Window {
        title: settings.title,
        resolution: (settings.width, settings.height).into(),
        ..default()
    };
    Ok(App::new()
        .insert_resource(area)
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins((WorldPlugin, SimulationPlugin, PresentationPlugin))
        .run())
}
