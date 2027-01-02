use crate::Sound;
use bevy::{audio::AudioSinkPlayback, prelude::*};
use game_audio::{AudioMixer, PlaybackFinished, play_loop_handle, play_tracked_once};
use game_camera::CameraTarget;
use game_core::ExternalMotion;
use game_player::Snowmobile;
use game_storage::{OnDamage, Reject, SaveFile};
use serde::{Deserialize, Serialize};
use std::path::Path;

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
    /// Write this computer's own copy.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|error| error.to_string())?;
        Self::file(path)
            .write(text.as_bytes())
            .map_err(|error| error.to_string())
    }

    /// This computer's own copy, or none before the first change. Damage never stops the game.
    pub fn load_own(path: &Path) -> Result<Option<Self>, String> {
        let loaded = Self::file(path).load(|bytes| {
            let settings: Self =
                ron::de::from_bytes(bytes).map_err(|e| Reject::Damaged(e.to_string()))?;
            settings.validate().map_err(Reject::Damaged)?;
            Ok(settings)
        })?;
        for aside in loaded.aside {
            warn!("Moved damaged volume settings to {}", aside.display());
        }
        Ok(loaded.value)
    }

    fn file(path: &Path) -> SaveFile {
        SaveFile::new(path, OnDamage::StartOver)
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

fn preload(mut commands: Commands, assets: Res<AssetServer>, mut mixer: ResMut<AudioMixer>) {
    commands.insert_resource(EngineAssets {
        startup: Sound::EngineStart.load(&assets),
        loops: [
            Sound::EngineIdle,
            Sound::EngineMid,
            Sound::EngineFull1,
            Sound::EngineFull2,
        ]
        .map(|sound| sound.load(&assets)),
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

    [(1.0 - low).sqrt(), (low * (1.0 - high)).sqrt(), high.sqrt()]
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

            mixer.set_immediate(CHANNELS[0], settings.master * settings.idle, 1.0);

            for (index, channel) in CHANNELS.iter().enumerate() {
                let voice = play_loop_handle(&mut commands, assets.loops[index].clone(), *channel);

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

    let load = (throttle * 0.60
        + (sled.sink / 0.45).clamp(0.0, 1.0) * 0.25
        + (sled.slip.abs() / 8.0).clamp(0.0, 1.0) * 0.15)
        .clamp(0.0, 1.0);

    // Motorvarv vid gaspådrag.
    let throttle_target = throttle * (0.72 + load * 0.18 + (speed / 20.0).clamp(0.0, 1.0) * 0.10);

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

    state.rpm += (target - state.rpm) * (1.0 - (-time.delta_secs().min(0.1) / response).exp());

    let response = if target > state.rpm {
        0.5
    } else if sled.brake {
        0.20
    } else {
        0.4
    };

    state.rpm += (target - state.rpm) * (1.0 - (-time.delta_secs().min(0.1) / response).exp());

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
mod tests;
