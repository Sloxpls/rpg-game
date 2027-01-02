
use bevy::{audio::AudioSinkPlayback, prelude::*};
use game_audio::{AudioMixer, PlaybackFinished, play_loop_handle, play_tracked_once};
use game_camera::CameraTarget;
use game_core::ExternalMotion;
use game_player::Snowmobile;
use serde::{Deserialize, Serialize};

const CHANNELS: [&str; 4] = [
    "snowmobile_idle",
    "snowmobile_mid",
    "snowmobile_full_1",
    "snowmobile_full_2",
];

#[derive(Resource, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    pub startup: f32,
    pub idle: f32,
    pub medium: f32,
    pub full_throttle: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master: 0.8,
            music: 0.35,
            startup: 0.55,
            idle: 0.25,
            medium: 0.8,
            full_throttle: 0.9,
        }
    }
}

impl AudioSettings {
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        use std::io::Write;
        self.validate()?;
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|error| error.to_string())?;
        let temp = path.with_extension(format!("ron.{}.tmp", std::process::id()));

        let write = || -> std::io::Result<()> {
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&temp, path)
        };

        write().map_err(|error| error.to_string())
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let settings: Self = game_core::read_ron(path)?;
        settings.validate()?;
        Ok(settings)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("master", self.master),
            ("music", self.music),
            ("startup", self.startup),
            ("idle", self.idle),
            ("medium", self.medium),
            ("full_throttle", self.full_throttle),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("audio {name} must be finite and between 0 and 1"));
            }
        }
        Ok(())
    }
}

#[derive(Resource, Default)]
struct EngineAssets {
    startup: Handle<bevy::audio::AudioSource>,
    loops: [Handle<bevy::audio::AudioSource>; 4],
}

#[derive(Default, Debug, PartialEq)]
enum EnginePhase {
    #[default]
    Off,
    Starting(Entity),
    Running,
}

#[derive(Resource, Default)]
struct EngineState {
    phase: EnginePhase,
    mounted: Option<(Entity, Entity)>,
    idle_voice: Option<Entity>,
    rpm: f32,
    use_full_2: bool,
}

#[derive(Component)]
struct EngineVoice;

pub struct SnowmobileAudioPlugin;

impl Plugin for SnowmobileAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EngineState>()
            .init_resource::<AudioSettings>()
            .add_systems(Startup, preload)
            .add_systems(
                Update,
                update_engine
                    .after(game_core::SteerPlayer)
                    .after(game_audio::report_finished)
                    .before(game_audio::update_mixer),
            );
    }
}

fn preload(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut mixer: ResMut<AudioMixer>,
) {
    commands.insert_resource(EngineAssets {
        startup: assets.load("audio/spitfire_tuned/spitfire_start.wav"),
        loops: ["idle", "mid", "full_1", "full_2"]
            .map(|name| assets.load(format!("audio/spitfire_tuned/spitfire_{name}.wav"))),
    });

    reset_mix(&mut mixer);
}

fn reset_mix(mixer: &mut AudioMixer) {
    for channel in CHANNELS {
        mixer.set_immediate(channel, 0.0, 1.0);
        mixer.set_smoothing(channel, 0.12);
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn weights(rpm: f32) -> [f32; 3] {
    let low = smoothstep(0.08, 0.36, rpm);
    let high = smoothstep(0.72, 0.98, rpm);

    [
        (1.0 - low).sqrt(),
        (low * (1.0 - high)).sqrt(),
        high.sqrt(),
    ]
}

#[allow(clippy::too_many_arguments)]
fn update_engine(
    mut commands: Commands,
    assets: Res<EngineAssets>,
    time: Res<Time>,
    settings: Res<AudioSettings>,
    mut state: ResMut<EngineState>,
    sleds: Query<(Entity, &Snowmobile), Without<ExternalMotion>>,
    local: Query<(), With<CameraTarget>>,
    voices: Query<(Entity, Option<&AudioSink>), With<EngineVoice>>,
    finished: Query<(), With<PlaybackFinished>>,
    mut mixer: ResMut<AudioMixer>,
) {
    let sled = sleds
        .iter()
        .find(|(_, s)| s.rider.is_some_and(|r| local.contains(r)));

    let mounted = sled.and_then(|(entity, s)| s.rider.map(|r| (entity, r)));

    if mounted != state.mounted {
        for (entity, sink) in &voices {
            if let Some(sink) = sink {
                sink.stop();
            }
            commands.entity(entity).despawn();
        }

        reset_mix(&mut mixer);
        state.phase = EnginePhase::Off;
        state.idle_voice = None;
        state.rpm = 0.0;
        state.mounted = mounted;

        if mounted.is_some() {
            state.use_full_2 = !state.use_full_2;

            let entity = play_tracked_once(
                &mut commands,
                assets.startup.clone(),
                settings.master * settings.startup,
            );

            commands.entity(entity).insert(EngineVoice);
            state.phase = EnginePhase::Starting(entity);
        }

        return;
    }

    match state.phase {
        EnginePhase::Off => return,

        EnginePhase::Starting(entity) => {
            if !finished.contains(entity) {
                return;
            }

            commands.entity(entity).despawn();
            reset_mix(&mut mixer);

            mixer.set_immediate(
                CHANNELS[0],
                settings.master * settings.idle,
                1.0,
            );

            for (index, channel) in CHANNELS.iter().enumerate() {
                let voice = play_loop_handle(
                    &mut commands,
                    assets.loops[index].clone(),
                    *channel,
                );

                commands.entity(voice).insert(EngineVoice);

                if index == 0 {
                    state.idle_voice = Some(voice);
                }
            }

            state.phase = EnginePhase::Running;
            return;
        }

        EnginePhase::Running => {}
    }

    if !state
        .idle_voice
        .is_some_and(|entity| voices.get(entity).is_ok_and(|(_, sink)| sink.is_some()))
    {
        return;
    }

    let Some((_, sled)) = sled else {
        return;
    };

    let throttle = sled.throttle.abs().clamp(0.0, 1.0);
    let speed = sled.speed.abs();

    let load = (
        throttle * 0.60
            + (sled.sink / 0.45).clamp(0.0, 1.0) * 0.25
            + (sled.slip.abs() / 8.0).clamp(0.0, 1.0) * 0.15
    )
        .clamp(0.0, 1.0);

    // Motorvarv vid gaspådrag.
    let throttle_target = throttle
        * (0.72
            + load * 0.18
            + (speed / 20.0).clamp(0.0, 1.0) * 0.10);

    // Mid börjar komma in redan vid låg rullhastighet.
let rolling = smoothstep(0.5, 3.0, speed);

// Behåll mellanregistret när gasen släpps.
let coast_target = rolling * 0.42;

let target = throttle_target.max(coast_target);

// Långsammare nedgång än uppgång.
// Ger en mjukare övergång från rullande till tomgång.
let response = if target > state.rpm {
    0.5
} else if speed < 5.0 {
    2.5
} else {
    0.8
};

state.rpm += (target - state.rpm)
    * (1.0 - (-time.delta_secs().min(0.1) / response).exp());

    let response = if target > state.rpm {
        0.5
    } else if sled.brake {
        0.20
    } else {
        0.4
    };

    state.rpm += (target - state.rpm)
        * (1.0 - (-time.delta_secs().min(0.1) / response).exp());

    let rpm = state.rpm;
    let [idle, mid, full] = weights(rpm);

    mixer.set(
        CHANNELS[0],
        settings.master * settings.idle * idle,
        0.98 + rpm * 0.16,
    );

    mixer.set(
        CHANNELS[1],
        settings.master * settings.medium * mid,
        0.88 + rpm * 0.24,
    );

    let full_gain = settings.master * settings.full_throttle * full;

    mixer.set(
        CHANNELS[2],
        if state.use_full_2 { 0.0 } else { full_gain },
        0.96 + rpm * 0.08,
    );

    mixer.set(
        CHANNELS[3],
        if state.use_full_2 { full_gain } else { 0.0 },
        0.96 + rpm * 0.08,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_audio::AudioSource as MixerSource;

    #[test]
    fn startup_only_preloads_handles() {
        let mut app = App::new();

        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<bevy::audio::AudioSource>()
            .add_plugins((game_audio::AudioEnginePlugin, SnowmobileAudioPlugin));

        app.update();

        assert_eq!(count::<AudioPlayer>(&mut app), 0);
        assert!(app.world().contains_resource::<EngineAssets>());
    }

    #[test]
    #[ignore = "requires local tuned recordings and a real audio output device"]
    fn spitfire_audio_device_lifecycle() {
        use std::time::{Duration, Instant};

        let mut app = App::new();

        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
                ..default()
            },
            bevy::audio::AudioPlugin::default(),
            game_audio::AudioEnginePlugin,
            SnowmobileAudioPlugin,
        ));

        let sled = mount(&mut app);

        for cycle in 0..2 {
            let deadline = Instant::now() + Duration::from_secs(12);
            let mut observed_sink = false;

            loop {
                app.update();

                match app.world().resource::<EngineState>().phase {
                    EnginePhase::Starting(entity) => {
                        observed_sink |= app.world().get::<AudioSink>(entity).is_some();
                        assert_eq!(count::<MixerSource>(&mut app), 0);
                    }

                    EnginePhase::Running => break,
                    EnginePhase::Off => panic!("mounted engine stayed off"),
                }

                assert!(
                    Instant::now() < deadline,
                    "startup never completed (check device and assets)"
                );

                std::thread::sleep(Duration::from_millis(10));
            }

            assert!(observed_sink);
            assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 0);

            for (throttle, seconds) in [(0.0, 1), (0.6, 2), (1.0, 5)] {
                app.world_mut()
                    .get_mut::<Snowmobile>(sled)
                    .unwrap()
                    .throttle = throttle;

                let end = Instant::now() + Duration::from_secs(seconds);

                while Instant::now() < end {
                    app.update();
                    assert_eq!(count::<MixerSource>(&mut app), 4);
                    assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 0);
                    std::thread::sleep(Duration::from_millis(10));
                }

                assert_eq!(count::<AudioSink>(&mut app), 4);
            }

            let rider = app.world().get::<Snowmobile>(sled).unwrap().rider;

            app.world_mut()
                .get_mut::<Snowmobile>(sled)
                .unwrap()
                .rider = None;

            app.update();
            assert_eq!(count::<EngineVoice>(&mut app), 0);

            if cycle == 0 {
                app.world_mut()
                    .get_mut::<Snowmobile>(sled)
                    .unwrap()
                    .rider = rider;
            }
        }
    }

    fn app() -> App {
        let mut app = App::new();

        app.add_plugins(MinimalPlugins)
            .init_resource::<EngineState>()
            .init_resource::<EngineAssets>()
            .init_resource::<AudioSettings>()
            .add_plugins(game_audio::AudioEnginePlugin)
            .add_systems(Update, update_engine.before(game_audio::update_mixer));

        app
    }

    fn mount(app: &mut App) -> Entity {
        let rider = app.world_mut().spawn(CameraTarget).id();
        app.world_mut().spawn(Snowmobile::ridden_by(rider)).id()
    }

    fn count<T: Component>(app: &mut App) -> usize {
        app.world_mut()
            .query_filtered::<Entity, With<T>>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn no_loops_until_backend_completion_and_no_startup_repeat() {
        let mut app = app();

        app.update();
        assert_eq!(count::<EngineVoice>(&mut app), 0);

        let sled = mount(&mut app);

        for _ in 0..100 {
            app.update();
            assert_eq!(count::<MixerSource>(&mut app), 0);
            assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 1);

            assert!(matches!(
                app.world().resource::<EngineState>().phase,
                EnginePhase::Starting(_)
            ));
        }

        let EnginePhase::Starting(start) = app.world().resource::<EngineState>().phase else {
            panic!()
        };

        app.world_mut().entity_mut(start).insert(PlaybackFinished);

        app.world_mut()
            .get_mut::<Snowmobile>(sled)
            .unwrap()
            .throttle = 1.0;

        app.update();
        assert_eq!(count::<MixerSource>(&mut app), 4);

        for _ in 0..20 {
            app.update();
        }

        assert_eq!(count::<MixerSource>(&mut app), 4);
        assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 0);

        for channel in &CHANNELS[1..] {
            assert_eq!(
                app.world()
                    .resource::<AudioMixer>()
                    .get(channel)
                    .unwrap()
                    .target_volume,
                0.0
            );
        }

        app.world_mut()
            .get_mut::<Snowmobile>(sled)
            .unwrap()
            .rider = None;

        app.update();
        assert_eq!(count::<EngineVoice>(&mut app), 0);

        assert!(
            app.world()
                .resource::<AudioMixer>()
                .channels()
                .all(|(_, c)| c.volume == 0.0 && c.target_volume == 0.0)
        );
    }

    #[test]
    fn cancelled_start_and_remount_cannot_release_stale_loops() {
        let mut app = app();
        let sled = mount(&mut app);

        app.update();

        let rider = app.world().get::<Snowmobile>(sled).unwrap().rider;

        app.world_mut()
            .get_mut::<Snowmobile>(sled)
            .unwrap()
            .rider = None;

        app.update();
        assert_eq!(count::<EngineVoice>(&mut app), 0);

        app.world_mut()
            .get_mut::<Snowmobile>(sled)
            .unwrap()
            .rider = rider;

        app.update();
        assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 1);
        assert_eq!(count::<MixerSource>(&mut app), 0);

        app.world_mut().despawn(sled);
        app.update();

        assert_eq!(count::<EngineVoice>(&mut app), 0);
    }

    #[test]
    fn remote_rider_is_silent_and_medium_has_a_plateau() {
        let mut app = app();
        let remote = app.world_mut().spawn_empty().id();

        app.world_mut().spawn(Snowmobile::ridden_by(remote));
        app.update();

        assert_eq!(count::<EngineVoice>(&mut app), 0);
        assert_eq!(weights(0.5), [0.0, 1.0, 0.0]);

        for i in 0..=100 {
            let w = weights(i as f32 / 100.0);
            assert!((w.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 0.0001);
        }
    }

    #[test]
    fn rolling_keeps_engine_in_medium_range_without_throttle() {
        let coast = smoothstep(0.8, 4.0, 8.0) * 0.42;
        assert!(coast > 0.4);

        let [idle, mid, full] = weights(coast);
        assert!(mid > idle);
        assert!(full < 0.01);
    }

    #[test]
    fn validates_persistent_settings() {
        assert!(AudioSettings::load("../../config/audio.default.ron").is_ok());

        for value in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            assert!(
                AudioSettings {
                    master: value,
                    ..default()
                }
                .validate()
                .is_err()
            );
        }

        assert!(ron::from_str::<AudioSettings>("(unknown: 1.0)").is_err());
    }
}
