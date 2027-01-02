use bevy::prelude::*;
use game_core::ReadActions;
use game_desktop::{Emitter, Environment, GameFiles, Hud, clip};
use game_sessions::{Controls, SessionPhase};
use game_snowmobile::{CoursePlugin, FuelCan, Tank};

const FILES: GameFiles = GameFiles {
    root: env!("CARGO_MANIFEST_DIR"),
    shared_assets: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/shared"),
};

fn main() -> AppExit {
    game_desktop::run(build())
}

fn build() -> Result<App, String> {
    let mut app = FILES.app("Snowmobile Test Course", CoursePlugin)?;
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
        .add_systems(Update, (beep, show));
}

/// A beacon on the can, heard across the course.
fn beep(
    mut commands: Commands,
    mut sounds: ResMut<Assets<AudioSource>>,
    cans: Query<Entity, Added<FuelCan>>,
) {
    for can in &cans {
        // One soft beep each second and silence in between.
        let sound = clip(1., |t| {
            let fade = (t / 0.15 * std::f32::consts::PI).sin().max(0.);
            let on = if t < 0.15 { fade } else { 0. };
            on * 0.6 * (t * 880. * std::f32::consts::TAU).sin()
        });
        commands.entity(can).insert((
            AudioPlayer::new(sounds.add(sound)),
            Emitter::playback(PlaybackSettings::LOOP),
            Emitter {
                volume: 0.6,
                near: 8.,
                far: 80.,
            },
        ));
    }
}

fn show(tank: Option<Res<Tank>>, mut hud: ResMut<Hud>) {
    hud.0 = tank.map_or(String::new(), |tank| {
        let hint = if tank.within_reach {
            "E   Pick up the fuel can\n"
        } else {
            ""
        };
        let full = (tank.fuel * 10.).round() as usize;
        let meter = "#".repeat(full) + &"-".repeat(10 - full);
        format!("{hint}Fuel  [{meter}]  {:.0} %", tank.fuel * 100.)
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

fn read_keys(keys: Res<ButtonInput<KeyCode>>, mut input: ResMut<Controls>) {
    let axis =
        |positive, negative| f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative));
    *input = Controls {
        drive: axis(KeyCode::KeyW, KeyCode::KeyS),
        turn: axis(KeyCode::KeyD, KeyCode::KeyA),
        brake: keys.pressed(KeyCode::Space),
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
    fn course_window() {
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
                    said(world, "40 %");
                    let mut player = world.query_filtered::<&mut Transform, With<LocalActor>>();
                    player.single_mut(world).unwrap().translation = Vec3::new(12., 0.1, -14.);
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
                    said(world, "90 %");
                    assert!(world.query::<&FuelCan>().iter(world).next().is_none());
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
                let name = format!("{}/../../target/course-{}.png", FILES.root, *frame);
                world
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(name));
            }
        }
        let mut app = FILES
            .hidden_app("Snowmobile Test Course", CoursePlugin)
            .unwrap();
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

    #[test]
    fn settings_and_materials_are_valid() {
        FILES.check().unwrap();
    }
}
