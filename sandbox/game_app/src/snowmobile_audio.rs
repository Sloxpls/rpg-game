mod hybrid;

use crate::{Sound, preferences};
use bevy::{audio::AudioSinkPlayback, prelude::*};
use game_audio::{AudioMixer, PlaybackFinished, play_loop_handle, play_tracked_once};
use game_camera::CameraTarget;
use game_core::ExternalMotion;
use game_player::Snowmobile;
use serde::{Deserialize, Serialize};
use std::path::Path;

const CHANNELS: [&str; 7] = [
    "snowmobile_idle",
    "snowmobile_mid",
    "snowmobile_full_1",
    "snowmobile_full_2",
    "snowmobile_cvt",
    "snowmobile_track",
    "snowmobile_clutch_idle",
];

#[derive(Resource, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    /// All sounds of the world, such as engines. Files of older versions do not have it.
    #[serde(default = "missing")]
    pub effects: f32,
    pub startup: f32,
    pub idle: f32,
    pub medium: f32,
    pub full_throttle: f32,
    pub speed_whine: f32,
    pub cvt: f32,
    pub track: f32,
    pub clutch_idle: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master: 0.8,
            music: 0.35,
            effects: 1.,
            startup: 0.55,
            idle: 0.25,
            medium: 0.8,
            full_throttle: 0.9,
            speed_whine: 0.5,
            cvt: 0.38,
            track: 0.42,
            clutch_idle: 0.22,
        }
    }
}

const MISSING: f32 = -1.;
fn missing() -> f32 {
    MISSING
}

impl AudioSettings {
    /// How loud the sounds of the world are.
    pub fn loudness(&self) -> f32 {
        self.master * self.effects
    }

    /// The master volume of older versions did not reach the music, so it was the volume of the
    /// effects. Everything sounds as loud as before.
    fn upgraded(mut self) -> Self {
        if self.effects == MISSING {
            self.effects = std::mem::replace(&mut self.master, 1.);
        }
        self
    }

    /// Write this computer's own copy.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        preferences::save(path, self)
    }

    /// This computer's own copy, or none before the first change.
    pub fn load_own(path: &Path) -> Result<Option<Self>, String> {
        let own = preferences::load(path, |own: &Self| own.clone().upgraded().validate())?;
        Ok(own.map(Self::upgraded))
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let settings = game_core::read_ron::<Self>(path)?.upgraded();
        settings.validate()?;
        Ok(settings)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("master", self.master),
            ("music", self.music),
            ("effects", self.effects),
            ("startup", self.startup),
            ("idle", self.idle),
            ("medium", self.medium),
            ("full_throttle", self.full_throttle),
            ("speed_whine", self.speed_whine),
            ("cvt", self.cvt),
            ("track", self.track),
            ("clutch_idle", self.clutch_idle),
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
    loops: [Handle<bevy::audio::AudioSource>; CHANNELS.len()],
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
        hybrid::install(app);
        app.init_resource::<EngineState>()
            .init_resource::<AudioSettings>()
            .add_systems(Startup, preload)
            .add_systems(
                Update,
                update_engine
                    .run_if(|live: Option<Res<hybrid::Live>>| live.is_none())
                    .after(game_core::SteerPlayer)
                    .after(game_audio::report_finished)
                    .before(game_audio::update_mixer),
            );
    }
}

fn preload(
    live: Option<Res<hybrid::Live>>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut mixer: ResMut<AudioMixer>,
) {
    commands.insert_resource(EngineAssets {
        startup: Sound::EngineStart.load(&assets),
        loops: if live.is_some() {
            std::array::from_fn(|_| Handle::default())
        } else {
            [
                Sound::EngineIdle.load(&assets),
                Sound::EngineMid.load(&assets),
                Sound::EngineFull1.load(&assets),
                Sound::EngineFull2.load(&assets),
                Handle::default(),
                Handle::default(),
                Handle::default(),
            ]
        },
    });

    reset_mix(&mut mixer);
}

fn reset_mix(mixer: &mut AudioMixer) {
    for channel in CHANNELS {
        mixer.set_immediate(channel, 0.0, 1.0);
        mixer.set_smoothing(channel, 0.12);
    }
    mixer.set_smoothing(CHANNELS[4], 0.22);
    mixer.set_smoothing(CHANNELS[5], 0.30);
    mixer.set_smoothing(CHANNELS[6], 0.18);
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

/// The physics reports signed slip relative to ground speed while grounded,
/// and signed belt velocity in the air (see riding::report).
fn track_speed(sled: &Snowmobile) -> f32 {
    (sled.slip + if sled.grounded { sled.speed } else { 0.0 }).abs()
}

fn drive_mix(sled: &Snowmobile) -> [(f32, f32); 2] {
    let belt_speed = track_speed(sled);
    let throttle = sled.throttle.abs().clamp(0.0, 1.0);
    let engagement = smoothstep(0.65, 3.8, belt_speed);
    let fast = smoothstep(3.0, 20.0, belt_speed);
    let strain = if sled.grounded {
        smoothstep(1.0, 7.0, sled.slip.abs())
    } else {
        0.0
    };

    // The CVT engages progressively; it can still be heard under engine braking.
    let cvt = engagement * (0.32 + 0.68 * throttle) * (0.55 + 0.45 * fast) * (1.0 + 0.2 * strain);
    let cvt_pitch = 1.10 + 1.30 * (belt_speed / 25.0).clamp(0.0, 1.0).sqrt();

    // Rubber lugs rotate independently of body speed. Snow contact adds texture,
    // especially during track spin, but an airborne track still makes some noise.
    let contact = if sled.grounded { 1.0 } else { 0.18 };
    let track = engagement * (0.30 + 0.70 * fast) * contact * (1.0 + 0.25 * strain);
    let track_pitch = 0.73 + 0.87 * (belt_speed / 25.0).clamp(0.0, 1.0);

    [(cvt.min(1.0), cvt_pitch), (track.min(1.0), track_pitch)]
}

/// A faint rattle from the unloaded primary clutch; weights and rollers
/// settle as the clutch engages. Releasing the throttle at speed must
/// not bring this idle-only texture back.
fn clutch_idle_mix(sled: &Snowmobile, rpm: f32) -> (f32, f32) {
    let engagement = smoothstep(0.35, 2.8, track_speed(sled));
    let rev = smoothstep(0.08, 0.33, rpm);
    let load = smoothstep(0.06, 0.32, sled.throttle.abs());
    let rolling = smoothstep(0.8, 3.2, sled.speed.abs());
    let gain = (1.0 - engagement) * (1.0 - rev) * (1.0 - load) * (1.0 - rolling);
    (gain, 0.97 + 0.12 * rpm.clamp(0.0, 1.0))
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
                settings.loudness() * settings.startup,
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

            mixer.set_immediate(CHANNELS[0], settings.loudness() * settings.idle, 1.0);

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
        0.28
    } else if sled.brake {
        0.55
    } else if speed < 5.0 {
        1.35
    } else {
        0.65
    };
    state.rpm += (target - state.rpm) * (1.0 - (-time.delta_secs().min(0.1) / response).exp());

    let rpm = state.rpm;
    let [idle, mid, full] = weights(rpm);

    mixer.set(
        CHANNELS[0],
        settings.loudness() * settings.idle * idle,
        0.98 + rpm * 0.16,
    );

    mixer.set(
        CHANNELS[1],
        settings.loudness() * settings.medium * mid,
        0.88 + rpm * 0.24,
    );

    let full_gain = settings.loudness() * settings.full_throttle * full;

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

    for (index, ((gain, pitch), level)) in drive_mix(sled)
        .into_iter()
        .zip([settings.cvt, settings.track])
        .enumerate()
    {
        mixer.set(
            CHANNELS[index + 4],
            settings.loudness() * level * gain,
            pitch,
        );
    }

    let (gain, pitch) = clutch_idle_mix(sled, rpm);
    mixer.set(
        CHANNELS[6],
        settings.loudness() * settings.clutch_idle * gain,
        pitch,
    );
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod drive_layer_tests {
    use super::*;

    #[test]
    fn drive_layers_follow_signed_belt_speed_and_contact() {
        let mut sled = Snowmobile::default();
        sled.grounded = true;
        assert_eq!(drive_mix(&sled).map(|(gain, _)| gain), [0.0, 0.0]);

        sled.speed = 14.0;
        let rolling = drive_mix(&sled);
        assert!(rolling[0].0 > 0.0 && rolling[1].0 > 0.0);

        sled.speed = -14.0;
        assert_eq!(drive_mix(&sled), rolling);

        sled.speed = 0.0;
        sled.slip = 14.0;
        sled.throttle = 1.0;
        let spinning = drive_mix(&sled);
        assert!(spinning[0].0 > rolling[0].0);
        assert!(spinning[1].0 >= rolling[1].0);
        assert_eq!(spinning[1].1, rolling[1].1);

        sled.grounded = false;
        sled.speed = 50.0; // Body velocity does not determine airborne track speed.
        let airborne = drive_mix(&sled);
        assert!(airborne[1].0 < spinning[1].0);
        assert_eq!(airborne[1].1, spinning[1].1);

        sled.slip = 0.0;
        assert_eq!(drive_mix(&sled).map(|(gain, _)| gain), [0.0, 0.0]);

        sled.grounded = true;
        sled.speed = 10.0;
        sled.slip = -10.0; // Locked track, body sliding.
        assert_eq!(drive_mix(&sled).map(|(gain, _)| gain), [0.0, 0.0]);
    }

    #[test]
    fn unloaded_clutch_rattles_only_near_idle() {
        let mut sled = Snowmobile::default();
        sled.grounded = true;
        assert_eq!(clutch_idle_mix(&sled, 0.0).0, 1.0);
        let easing = clutch_idle_mix(&sled, 0.18).0;
        assert!(easing > 0.0 && easing < 1.0);
        assert_eq!(clutch_idle_mix(&sled, 0.4).0, 0.0);

        sled.throttle = 1.0;
        assert_eq!(clutch_idle_mix(&sled, 0.0).0, 0.0);
        sled.throttle = 0.0;
        sled.speed = 8.0;
        assert_eq!(clutch_idle_mix(&sled, 0.0).0, 0.0);

        sled.speed = 0.0;
        sled.slip = 5.0;
        assert_eq!(clutch_idle_mix(&sled, 0.0).0, 0.0);
    }
}
