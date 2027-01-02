use bevy::prelude::*;
use game_core::ReadActions;
use game_desktop::{Emitter, Environment, GameFiles, Hud, clip};
use game_rpg::{CourtyardPlugin, Rune, Satchel};
use game_sessions::{Controls, SessionPhase};

const FILES: GameFiles = GameFiles {
    root: env!("CARGO_MANIFEST_DIR"),
    shared_assets: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/shared"),
};

fn main() -> AppExit {
    game_desktop::run(build())
}

fn build() -> Result<App, String> {
    let mut app = FILES.app("RPG Courtyard", CourtyardPlugin)?;
    add_desktop(&mut app);
    Ok(app)
}

fn add_desktop(app: &mut App) {
    app.insert_resource(environment())
        .add_systems(
            PreUpdate,
            read_keys
                .in_set(ReadActions)
                .after(bevy::input::InputSystems)
                .run_if(in_state(SessionPhase::Playing)),
        )
        .add_systems(Update, (hum, show));
}

/// The stone glows and hums, louder from close by.
fn hum(
    mut commands: Commands,
    mut sounds: ResMut<Assets<AudioSource>>,
    runes: Query<Entity, Added<Rune>>,
) {
    for rune in &runes {
        // Whole turns of every tone fit in the two seconds, so the loop has no seam.
        let sound = clip(2., |t| {
            let tone = |hertz: f32| (t * hertz * std::f32::consts::TAU).sin();
            let swell = 0.8 + 0.2 * tone(0.5);
            swell * (0.45 * tone(110.) + 0.25 * tone(165.5) + 0.15 * tone(330.))
        });
        commands.entity(rune).insert((
            AudioPlayer::new(sounds.add(sound)),
            Emitter::playback(PlaybackSettings::LOOP),
            Emitter {
                volume: 0.5,
                near: 4.,
                far: 30.,
            },
            children![PointLight {
                color: Color::srgb(0.3, 0.9, 1.),
                intensity: 60_000.,
                range: 6.,
                ..default()
            }],
        ));
    }
}

fn show(satchel: Option<Res<Satchel>>, mut hud: ResMut<Hud>) {
    hud.0 = satchel.map_or(String::new(), |satchel| {
        let hint = if satchel.within_reach {
            "E   Pick up the rune stone\n"
        } else {
            ""
        };
        format!("{hint}Rune stones: {}", satchel.runes)
    });
}

/// This game's own sky, fog and sun, independent of the engine defaults.
fn environment() -> Environment {
    Environment {
        sky: Color::srgb(0.55, 0.79, 0.96),
        fog: FogFalloff::Linear {
            start: 20.,
            end: 54.,
        },
        sun: Transform::from_xyz(5., 8., 3.).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    }
}

fn read_keys(keys: Res<ButtonInput<KeyCode>>, mut actions: ResMut<Controls>) {
    let axis =
        |positive, negative| f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative));
    *actions = Controls {
        drive: axis(KeyCode::KeyW, KeyCode::KeyS),
        turn: axis(KeyCode::KeyD, KeyCode::KeyA),
        sprint: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        jump: keys.just_pressed(KeyCode::Space),
        interact: keys.just_pressed(KeyCode::KeyE),
        ..default()
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_sessions::LocalActor;

    /// The real game in a hidden window: the keys, the sound and the text in the corner.
    #[test]
    #[ignore = "requires a desktop GPU and an audio output device"]
    fn courtyard_window() {
        use bevy::{
            audio::{AudioSinkPlayback, SpatialAudioSink},
            render::view::screenshot::{Screenshot, save_to_disk},
        };
        fn script(world: &mut World, mut frame: Local<u32>, mut far: Local<f32>) {
            *frame += 1;
            let heard = |world: &mut World| {
                let mut sinks = world.query::<&SpatialAudioSink>();
                let sink = sinks.single(world).expect("an audio device");
                assert!(!sink.is_paused());
                sink.volume().to_linear()
            };
            let said = |world: &World, text: &str| {
                let hud = &world.resource::<Hud>().0;
                assert!(hud.contains(text), "{hud}");
            };
            match *frame {
                100 => {
                    *far = heard(world);
                    said(world, "Rune stones: 0");
                    let mut player = world.query_filtered::<&mut Transform, With<LocalActor>>();
                    player.single_mut(world).unwrap().translation = Vec3::new(1.1, 0.3, -8.4);
                }
                200 => {
                    let near = heard(world);
                    assert!(near > *far * 1.5, "{near} {}", *far);
                    said(world, "E   Pick up");
                    world
                        .resource_mut::<ButtonInput<KeyCode>>()
                        .press(KeyCode::KeyE);
                }
                201 => world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .release(KeyCode::KeyE),
                230 => {
                    said(world, "Rune stones: 1");
                    assert!(world.query::<&Rune>().iter(world).next().is_none());
                    assert!(
                        world
                            .query::<&SpatialAudioSink>()
                            .iter(world)
                            .next()
                            .is_none()
                    );
                }
                260 => {
                    world.write_message(AppExit::Success);
                }
                _ => {}
            }
            if [190, 240].contains(&*frame) {
                let name = format!("{}/../../target/courtyard-{}.png", FILES.root, *frame);
                world
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(name));
            }
        }
        let mut app = FILES.hidden_app("RPG Courtyard", CourtyardPlugin).unwrap();
        add_desktop(&mut app);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / 60.),
        ))
        .add_systems(
            PreUpdate,
            script.after(bevy::input::InputSystems).before(ReadActions),
        );
        assert_eq!(app.run(), AppExit::Success);
    }

    // A standalone scene using this game's asset roots without its world or a GPU.
    #[test]
    fn standalone_scene_combines_local_and_shared_assets() {
        use game_core::{BoxSize, SurfaceMaterial, grid::ChunkGrid};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let rendering = FILES.presentation(&mut app);
        app.add_plugins(FILES.asset_plugin())
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_plugins(rendering);
        let grid = ChunkGrid::new(12);
        let blocks = [
            ("courtyard", [0.27, 0.39, 0.23]),
            ("stone", [0.53, 0.48, 0.39]),
            ("snowpack", [0.84, 0.89, 0.96]),
        ];
        let entities: Vec<_> = blocks
            .into_iter()
            .enumerate()
            .map(|(i, (id, rgb))| {
                let at = grid.origin(IVec2::new(i as i32, 0));
                let entity = app
                    .world_mut()
                    .spawn((at, BoxSize(Vec3::ONE), SurfaceMaterial(id.into())))
                    .id();
                (entity, rgb)
            })
            .collect();
        app.update();
        let world = app.world();
        for (entity, [r, g, b]) in entities {
            let handle = world
                .get::<MeshMaterial3d<StandardMaterial>>(entity)
                .unwrap();
            let material = world
                .resource::<Assets<StandardMaterial>>()
                .get(&handle.0)
                .unwrap();
            assert_eq!(material.base_color, Color::srgb(r, g, b));
        }
    }

    #[test]
    fn settings_and_materials_are_valid() {
        FILES.check().unwrap();
    }
}
