//! Starts a desktop game on the engine: window, camera, looks, sound, lobby and private sessions.
//! The game adds its own rules, scene and keys. See docs/NEW_GAME.md.
use bevy::{prelude::*, winit::WinitPlugin};
use game_camera::{CameraTarget, CheckSightLine, OrbitPlugin, SightLine};
use game_core::{MainCamera, SpawnPlayer};
use game_rendering::{PresentationPlugin, display::DisplayPlugin};
use game_sessions::{LobbyMenuPlugin, LocalActor, StartMode};

mod hud;

pub use game_audio::{Emitter, clip};
pub use game_rendering::Environment;
pub use hud::Hud;

/// Where a game keeps its files, as absolute paths.
#[derive(Clone, Copy)]
pub struct GameFiles {
    /// Holds `config/window.ron`, `config/camera.ron` and `assets/`.
    pub root: &'static str,
    /// Assets that several games use. A file in the game's own `assets/` wins.
    pub shared_assets: &'static str,
}

impl GameFiles {
    fn path(&self, relative: &str) -> String {
        format!("{}/{relative}", self.root)
    }

    fn display(&self) -> Result<DisplayPlugin, String> {
        DisplayPlugin::load(&self.path("config/window.ron"))
    }

    fn orbit(&self) -> Result<OrbitPlugin, String> {
        OrbitPlugin::load(&self.path("config/camera.ron"))
    }

    /// The renderer for this game's materials. Add it after Bevy's asset plugin, but call this
    /// before, because it registers where files are read from.
    pub fn presentation(&self, app: &mut App) -> PresentationPlugin {
        PresentationPlugin::with_shared_assets(app, &self.path("assets"), self.shared_assets)
    }

    pub fn asset_plugin(&self) -> AssetPlugin {
        AssetPlugin {
            file_path: self.path("assets"),
            ..default()
        }
    }

    fn problems(&self) -> Vec<String> {
        game_rendering::check_materials(self.path("assets"), self.shared_assets)
    }

    /// Check the settings and materials without opening a window. For a test in each game.
    pub fn check(&self) -> Result<(), String> {
        self.display()?;
        self.orbit()?;
        let problems = self.problems();
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }

    /// The game's app with a lobby under `title`. Reads the start mode from the command line.
    pub fn app(&self, title: &'static str, game: impl Plugin) -> Result<App, String> {
        let start = StartMode::parse(std::env::args_os().skip(1))?;
        self.start(title, game, start, true)
    }

    /// The same app for a test: in singleplayer, without showing its window.
    pub fn hidden_app(&self, title: &'static str, game: impl Plugin) -> Result<App, String> {
        self.start(title, game, StartMode::Singleplayer, false)
    }

    fn start(
        &self,
        title: &'static str,
        game: impl Plugin,
        start: StartMode,
        visible: bool,
    ) -> Result<App, String> {
        let (orbit, display) = (self.orbit()?, self.display()?);
        // The renderer replaces broken materials, so the game can start anyway.
        for problem in self.problems() {
            eprintln!("{problem}");
        }
        let mut app = App::new();
        app.insert_resource(start);
        let presentation = self.presentation(&mut app);
        app.add_plugins(
            DefaultPlugins
                .set(self.asset_plugin())
                .set(display.window(visible))
                .set(display.image_plugin())
                .set(WinitPlugin {
                    // Tests do not run on the main thread.
                    run_on_any_thread: !visible,
                }),
        )
        .add_plugins((
            display,
            game,
            LobbyMenuPlugin(title),
            orbit,
            presentation,
            CameraClearancePlugin,
            game_audio::AudioEnginePlugin,
            hud::plugin,
        ))
        .add_systems(Update, (follow_local_actor.after(SpawnPlayer), listen));
        Ok(app)
    }
}

/// Run the app, or print why it could not be built.
pub fn run(app: Result<App, String>) -> AppExit {
    match app {
        Ok(mut app) => app.run(),
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}

fn follow_local_actor(mut commands: Commands, actors: Query<Entity, Added<LocalActor>>) {
    for entity in &actors {
        commands.entity(entity).insert(CameraTarget);
    }
}

/// Sounds with a place are heard from the camera.
fn listen(mut commands: Commands, cameras: Query<Entity, Added<MainCamera>>) {
    for camera in &cameras {
        commands.entity(camera).insert(game_audio::ears());
    }
}

/// Moves the chase camera in front of anything solid that blocks its view.
pub struct CameraClearancePlugin;

impl Plugin for CameraClearancePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, clear_camera.in_set(CheckSightLine));
    }
}

/// Space kept free around the camera, in metres.
const CLEARANCE: f32 = 0.35;

fn clear_camera(scene: game_physics::SceneQuery, mut line: ResMut<SightLine>) {
    line.obstruction = Dir3::new(line.offset).ok().and_then(|direction| {
        scene
            .sphere(line.pivot, direction, line.offset.length(), CLEARANCE)
            .map(|hit| hit.distance)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_names_the_broken_file() {
        let files = |root| GameFiles {
            root,
            shared_assets: "missing",
        };
        files(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures"))
            .check()
            .unwrap();
        let error = files("nowhere").check().unwrap_err();
        assert!(error.contains("nowhere/config/window.ron"), "{error}");
    }

    #[test]
    fn camera_retracts_at_walls_and_narrow_gaps_then_eases_out() {
        use game_core::{BodyKind, BoxSize, MainCamera, Player};
        for gap in [0., 0.5, 1.2] {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                TransformPlugin,
                game_physics::SimulationPlugin,
                OrbitPlugin::load("fixtures/config/camera.ron").unwrap(),
                CameraClearancePlugin,
            ))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(32),
            ));
            app.finish();
            app.cleanup();
            app.world_mut()
                .spawn((Player, CameraTarget, Transform::default()));
            let camera = app
                .world_mut()
                .spawn((MainCamera, Transform::default()))
                .id();
            let walls = [-1., 1.].map(|side| {
                app.world_mut()
                    .spawn((
                        BodyKind::Static,
                        BoxSize(Vec3::new(4., 8., 0.2)),
                        Transform::from_xyz(side * (2. + gap * 0.5), 3., 4.),
                    ))
                    .id()
            });
            for _ in 0..4 {
                app.update();
            }
            let distance = |app: &App| {
                app.world()
                    .get::<Transform>(camera)
                    .unwrap()
                    .translation
                    .distance(Vec3::Y * 1.8)
            };
            let blocked = distance(&app);
            if gap > 1. {
                assert!((blocked - 8.).abs() < 0.001);
                continue;
            }
            assert!((3.5..4.).contains(&blocked), "{gap}: {blocked}");
            for wall in walls {
                app.world_mut().despawn(wall);
            }
            app.update();
            let first = distance(&app);
            assert!(first > blocked && first < 6., "{first}");
            for _ in 0..40 {
                app.update();
            }
            assert!((distance(&app) - 8.).abs() < 0.001);
        }
    }
}
