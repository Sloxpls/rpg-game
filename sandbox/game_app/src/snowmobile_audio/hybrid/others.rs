//! The engines of other players, heard from where they drive.
use super::*;
use bevy::audio::SpatialListener;
use game_audio::{Emitter, ears};
use game_player::NpcSnowmobile;

/// Metres of full volume, and metres until an engine is no longer heard.
const REACH: (f32, f32) = (6., 250.);

/// Poses do not carry the throttle, so the engine is guessed from how the machine moves.
#[derive(Component)]
struct Distant {
    control: Arc<Shared>,
    last: Vec3,
    speed: f32,
    gas: f32,
    rpm: f32,
    clutch: bool,
}

impl Distant {
    fn follow(&mut self, at: Vec3, dt: f32) {
        let moved = at.distance(std::mem::replace(&mut self.last, at));
        // A jump over the map is not a fast ride.
        let speed = if moved < 5. { moved / dt } else { self.speed };
        let before = self.speed;
        self.speed += (speed - before) * -(-dt / 0.2).exp_m1();
        let pull = (self.speed - before) / dt;
        let gas = if self.speed > 0.5 && pull > -1. {
            (0.12 + self.speed / 40. + pull.max(0.) / 6.).min(1.)
        } else {
            0.
        };
        self.gas += (gas - self.gas) * -(-dt / 0.15).exp_m1();
        if self.gas < 0.01 {
            self.gas = 0.;
        }
        let kmh = self.speed * 3.6;
        if self.control.is_korp() {
            korp::rpm_step(&mut self.rpm, &mut self.clutch, self.gas, kmh, dt);
        } else {
            rpm_step(&mut self.rpm, &mut self.clutch, self.gas, kmh, dt);
        }
    }
}

type Replica = (With<ExternalMotion>, Without<NpcSnowmobile>);

fn listen(
    mut commands: Commands,
    cameras: Query<Entity, (With<Camera3d>, Without<SpatialListener>)>,
) {
    for camera in &cameras {
        commands.entity(camera).insert(ears());
    }
}

fn start_and_stop(
    mut commands: Commands,
    mut audio: ResMut<Assets<SpitfireSource>>,
    sleds: Query<(Entity, &Snowmobile, &Transform), Replica>,
    kinds: Query<&SledKind>,
    local: Query<(), With<CameraTarget>>,
    voices: Query<(Entity, &ChildOf), With<Distant>>,
) {
    let driven = |sled: &Snowmobile| sled.rider.is_some_and(|rider| !local.contains(rider));
    for (voice, parent) in &voices {
        let sled = sleds.get(parent.parent());
        if !sled.is_ok_and(|(_, sled, _)| driven(sled)) {
            commands.entity(voice).despawn();
        }
    }
    for (machine, sled, place) in &sleds {
        if !driven(sled) || voices.iter().any(|(_, parent)| parent.parent() == machine) {
            continue;
        }
        let control = Arc::new(Shared::new());
        control.set_korp(kinds.get(machine).is_ok_and(|kind| *kind == SledKind::Korp));
        commands.spawn((
            ChildOf(machine),
            AudioPlayer(audio.add(SpitfireSource {
                control: control.clone(),
            })),
            Emitter::playback(PlaybackSettings::ONCE),
            Emitter {
                volume: 1.,
                near: REACH.0,
                far: REACH.1,
            },
            Distant {
                control,
                last: place.translation,
                speed: 0.,
                gas: 0.,
                rpm: 1600.,
                clutch: false,
            },
        ));
    }
}

fn drive(
    time: Res<Time>,
    settings: Res<AudioSettings>,
    sleds: Query<&Transform, With<Snowmobile>>,
    kinds: Query<&SledKind>,
    mut voices: Query<(&mut Distant, &ChildOf)>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0. {
        return;
    }
    for (mut voice, parent) in &mut voices {
        let Ok(place) = sleds.get(parent.parent()) else {
            continue;
        };
        voice.control.set_korp(
            kinds
                .get(parent.parent())
                .is_ok_and(|kind| *kind == SledKind::Korp),
        );
        voice.follow(place.translation, dt);
        voice.control.write(Input {
            rpm: voice.rpm,
            gas: voice.gas,
            speed: voice.speed,
            master: settings.loudness(),
            idle: settings.idle,
            mid: settings.medium,
            full: settings.full_throttle,
            whine: settings.speed_whine,
        });
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (listen, start_and_stop, drive).chain());
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::SpatialAudioSink;

    #[test]
    fn only_other_drivers_are_heard_and_their_engine_follows_the_ride() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<SpitfireSource>()
            .insert_resource(AudioSettings {
                master: 0.5,
                effects: 0.5,
                ..default()
            })
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(20),
            ))
            .add_plugins(plugin);
        let world = app.world_mut();
        world.spawn(Camera3d::default());
        let me = world.spawn(CameraTarget).id();
        let friend = world.spawn_empty().id();
        // Mine, one that the game drives, an empty one and one that I simulate myself.
        world.spawn((Snowmobile::ridden_by(me), ExternalMotion));
        world.spawn((Snowmobile::ridden_by(friend), ExternalMotion, NpcSnowmobile));
        world.spawn((Snowmobile::default(), ExternalMotion));
        world.spawn(Snowmobile::ridden_by(friend));
        let theirs = world
            .spawn((
                Snowmobile::ridden_by(friend),
                ExternalMotion,
                SledKind::Korp,
            ))
            .id();
        let mut ride = |speed: f32, frames: usize| {
            for _ in 0..frames {
                let mut pose = app.world_mut().get_mut::<Transform>(theirs).unwrap();
                pose.translation.z -= speed * 0.02;
                app.update();
            }
            let mut voices = app.world_mut().query::<(&Distant, &ChildOf)>();
            let mut voices = voices.iter(app.world());
            let (voice, parent) = voices.next().unwrap();
            assert!(voices.next().is_none());
            assert_eq!(parent.parent(), theirs);
            assert!(voice.control.is_korp());
            voice.control.read()
        };
        let idle = ride(0., 10);
        assert_eq!((idle.rpm, idle.gas, idle.master), (1600., 0., 0.25));
        let fast = ride(20., 150);
        assert!(fast.rpm > 4000. && fast.gas > 0.5, "{}", fast.rpm);
        assert!((fast.speed - 20.).abs() < 0.5, "{}", fast.speed);
        let stopped = ride(0., 250);
        assert!(stopped.rpm < 1700. && stopped.gas == 0., "{}", stopped.rpm);
        let world = app.world_mut();
        let mut listeners = world.query::<(&SpatialListener, &Camera3d)>();
        assert_eq!(listeners.iter(world).count(), 1);
        world.get_mut::<Snowmobile>(theirs).unwrap().rider = None;
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&Distant>().iter(world).count(), 0);
    }

    #[test]
    #[ignore = "requires an audio output device"]
    fn a_distant_engine_fades_on_a_real_device() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            bevy::audio::AudioPlugin::default(),
            game_audio::AudioEnginePlugin,
        ))
        .insert_resource(AudioSettings {
            effects: 0.01,
            ..default()
        })
        .add_audio_source::<SpitfireSource>()
        .add_plugins(plugin);
        let world = app.world_mut();
        world.spawn(Camera3d::default());
        let friend = world.spawn_empty().id();
        let sled = (Snowmobile::ridden_by(friend), ExternalMotion);
        let sled = world.spawn(sled).id();
        for (distance, volume) in [(3., 1.), (20., 0.28), (100., 0.037), (300., 0.)] {
            let mut pose = app.world_mut().get_mut::<Transform>(sled).unwrap();
            pose.translation.x = distance;
            for _ in 0..20 {
                app.update();
                std::thread::sleep(Duration::from_millis(5));
            }
            let mut sinks = app.world_mut().query::<&SpatialAudioSink>();
            let sink = sinks.single(app.world()).expect("an audio device");
            let heard = sink.volume().to_linear();
            assert!((heard - volume).abs() < 0.01, "{distance} m: {heard}");
            assert_eq!(sink.is_paused(), volume == 0.);
        }
    }
}
