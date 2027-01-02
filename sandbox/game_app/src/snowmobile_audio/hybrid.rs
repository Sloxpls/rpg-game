// Spitfire sound laboratory v10: one active register, short transitions.
mod others;
mod korp;
use crate::SledKind;
use super::{AudioSettings, EngineAssets, EnginePhase, EngineState, EngineVoice};
use bevy::{
    audio::{AddAudioSource, AudioPlayer, AudioSinkPlayback, Decodable, Source},
    prelude::*,
};
use game_audio::{PlaybackFinished, play_tracked_once};
use game_camera::CameraTarget;
use game_core::ExternalMotion;
use game_player::Snowmobile;
use std::{
    f32::consts::PI,
    num::{NonZeroU16, NonZeroU32},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
const RATE: f32 = 48_000.;
const FREQ: [f32; 3] = [56.726, 71.589, 102.623];
const SAMPLES: [&[u8]; 3] = [
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/spitfire_hybrid/idle.wav"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/spitfire_hybrid/mid.wav"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/spitfire_hybrid/full.wav"
    )),
];
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let v = ((x - a) / (b - a)).clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn alpha(t: f32) -> f32 {
    1. - (-1. / (RATE * t)).exp()
}
fn length(k: usize) -> usize {
    (SAMPLES[k].len() - 44) / 2
}
fn sample(k: usize, p: f32) -> f32 {
    let n = length(k);
    let p = p.rem_euclid(n as f32);
    let i = p.floor() as usize;
    let read = |j: usize| {
        let at = 44 + 2 * (j % n);
        i16::from_le_bytes([SAMPLES[k][at], SAMPLES[k][at + 1]]) as f32 / 32768.
    };
    lerp(read(i), read(i + 1), p - i as f32)
}
#[derive(Clone, Copy)]
struct Input {
    rpm: f32,
    gas: f32,
    speed: f32,
    master: f32,
    idle: f32,
    mid: f32,
    full: f32,
    whine: f32,
}
impl Default for Input {
    fn default() -> Self {
        Self {
            rpm: 1600.,
            gas: 0.,
            speed: 0.,
            master: 0.,
            idle: 0.25,
            mid: 0.8,
            full: 0.9,
            whine: 0.5,
        }
    }
}
struct Shared {
    values: [AtomicU32; 8],
    korp: AtomicU32,
}
impl Shared {
    fn new() -> Self {
        let v = Self {
            values: std::array::from_fn(|_| AtomicU32::new(0)),
            korp: AtomicU32::new(0),
        };
        v.write(Input::default());
        v
    }
    fn set_korp(&self, enabled: bool) {
        self.korp.store(u32::from(enabled), Ordering::Relaxed);
    }
    fn is_korp(&self) -> bool {
        self.korp.load(Ordering::Relaxed) != 0
    }
    fn write(&self, x: Input) {
        for (a, v) in self.values.iter().zip([
            x.rpm, x.gas, x.speed, x.master, x.idle, x.mid, x.full, x.whine,
        ]) {
            a.store(v.to_bits(), Ordering::Relaxed);
        }
    }
    fn read(&self) -> Input {
        let [rpm, gas, speed, master, idle, mid, full, whine] = self
            .values
            .each_ref()
            .map(|a| f32::from_bits(a.load(Ordering::Relaxed)));
        Input {
            rpm,
            gas,
            speed,
            master,
            idle,
            mid,
            full,
            whine,
        }
    }
}
#[derive(Asset, TypePath)]
struct SpitfireSource {
    control: Arc<Shared>,
}
impl Decodable for SpitfireSource {
    type Decoder = SpitfireDecoder;
    fn decoder(&self) -> Self::Decoder {
        SpitfireDecoder::new(self.control.clone())
    }
}
struct SpitfireDecoder {
    control: Arc<Shared>,
    korp: Option<korp::Voice>,
    input: Input,
    ticks: u32,
    pos: [f32; 3],
    active: usize,
    prev: usize,
    fade: f32,
    freq: f32,
    freq_target: f32,
    env: f32,
    env_target: f32,
    mid_low: f32,
    voice: f32,
    master: f32,
    w_phase: f32,
    w_side: f32,
    w_amp: f32,
    w_freq: f32,
    w_target: f32,
    w_hz: f32,
    noise: u32,
    low: f32,
    high: f32,
    lo_a: f32,
    hi_a: f32,
    a45: f32,
    a11: f32,
    a_mid: f32,
    a_voice_up: f32,
    a_voice_down: f32,
}
impl SpitfireDecoder {
    fn new(control: Arc<Shared>) -> Self {
        Self {
            control,
            korp: None,
            input: Input::default(),
            ticks: 0,
            pos: [0.; 3],
            active: 0,
            prev: 0,
            fade: 1.,
            freq: FREQ[0],
            freq_target: FREQ[0],
            env: 0.23,
            env_target: 0.23,
            mid_low: 0.,
            voice: 0.,
            master: 0.,
            w_phase: 0.,
            w_side: 0.,
            w_amp: 0.,
            w_freq: 200.,
            w_target: 0.,
            w_hz: 145.,
            noise: 2097151,
            low: 0.,
            high: 0.,
            lo_a: 0.,
            hi_a: 0.,
            a45: alpha(0.045),
            a11: alpha(0.11),
            a_mid: 1. - (-2. * PI * 4600. / RATE).exp(),
            a_voice_up: alpha(0.045),
            a_voice_down: alpha(0.20),
        }
    }
    fn switch(&mut self, k: usize) {
        let from = self.active;
        let fs = self.freq / FREQ[from];
        let ts = self.freq / FREQ[k];
        let period = RATE / FREQ[k];
        let mut best = f32::NEG_INFINITY;
        let mut best_off = 0.;
        for i in -32..=32 {
            let off = period * i as f32 / 32.;
            let (mut xy, mut xx, mut yy) = (0., 0., 0.);
            for j in (0..576).step_by(4) {
                let x = sample(from, self.pos[from] + j as f32 * fs);
                let y = sample(k, self.pos[k] + off + j as f32 * ts);
                xy += x * y;
                xx += x * x;
                yy += y * y;
            }
            let score = xy / (xx * yy).max(1e-12).sqrt() - 0.025 * off.abs() / period;
            if score > best {
                best = score;
                best_off = off;
            }
        }
        self.pos[k] = (self.pos[k] + best_off).rem_euclid(length(k) as f32);
        self.prev = from;
        self.active = k;
        self.fade = 0.;
    }
    fn refresh(&mut self) {
        self.input = self.control.read();
        let r = self.input.rpm.clamp(1600., 6200.);
        let gas = self.input.gas.clamp(0., 1.);
        let on = gas > 0.001;
        let mut target = self.active;
        if target == 0 && (on || r > 2450.) {
            target = 1;
        }
        if target == 1 {
            if !on && r < 2160. {
                target = 0;
            } else if r > 5250. {
                target = 2;
            }
        } else if target == 2 && r < 4850. {
            target = 1;
        }
        if target != self.active && self.fade >= 1. {
            self.switch(target);
        }
        self.freq_target = if r < 4000. {
            lerp(FREQ[0], FREQ[1], (r - 1600.) / 2400.)
        } else {
            lerp(FREQ[1], FREQ[2], (r - 4000.) / 2200.)
        };
        self.env_target = (0.23 + 0.62 * smooth(1600., 6200., r)) * (0.84 + 0.16 * gas);
        let kmh = self.input.speed.abs() * 3.6;
        self.w_target = self.input.whine
            * 0.075
            * smooth(19., 30., kmh)
            * lerp(0.70, 1., smooth(30., 65., kmh))
            * (0.77 + 0.23 * gas);
        self.w_hz = 145. + 9.4 * kmh.clamp(0., 100.);
        self.lo_a = 1. - (-2. * PI * self.w_hz * 0.55 / RATE).exp();
        self.hi_a = 1. - (-2. * PI * self.w_hz * 1.65 / RATE).exp();
    }
}
impl Iterator for SpitfireDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.ticks == 0 {
            if self.control.is_korp() {
                let input = self.control.read();
                self.korp.get_or_insert_with(korp::Voice::new).update(input);
            } else {
                if self.korp.take().is_some() {
                    self.master = 0.;
                }
                self.refresh();
            }
        }
        self.ticks = (self.ticks + 1) % 128;
        if let Some(voice) = &mut self.korp {
            return Some(voice.sample());
        }
        self.freq += (self.freq_target - self.freq) * self.a45;
        let voice_target = if self.input.gas > 0.001 { 1. } else { 0. };
        self.voice += (voice_target - self.voice)
            * if voice_target > self.voice {
                self.a_voice_up
            } else {
                self.a_voice_down
            };
        let voice_gain =
            self.env_target + 0.015 * self.voice * (1. - smooth(4000., 6200., self.input.rpm));
        self.env += (voice_gain - self.env) * self.a45;
        let mut voices = [0.; 3];
        for (k, v) in voices.iter_mut().enumerate() {
            *v = sample(k, self.pos[k]);
            self.pos[k] = (self.pos[k] + self.freq / FREQ[k]).rem_euclid(length(k) as f32);
        }
        self.mid_low += (voices[1] - self.mid_low) * self.a_mid;
        voices[1] = lerp(self.mid_low, voices[1], 0.20);
        // Original volume preferences remain usable; defaults match the lab.
        voices[0] *= self.input.idle / 0.25;
        voices[1] *= self.input.mid / 0.8;
        voices[2] *= self.input.full / 0.9;
        self.fade = (self.fade + 1. / (RATE * 0.035)).min(1.);
        let fade = 0.5 - 0.5 * (PI * self.fade).cos();
        let engine = lerp(voices[self.prev], voices[self.active], fade) * self.env;
        self.w_amp += (self.w_target - self.w_amp) * self.a11;
        self.w_freq += (self.w_hz - self.w_freq) * self.a11;
        self.w_phase = (self.w_phase + 2. * PI * self.w_freq / RATE).rem_euclid(2. * PI);
        self.w_side = (self.w_side + 2. * PI * self.w_freq * 0.48 / RATE).rem_euclid(2. * PI);
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = self.noise as f32 / 2147483648. - 1.;
        self.low += (n - self.low) * self.lo_a;
        self.high += (n - self.high) * self.hi_a;
        let texture = 4.2 * (self.high - self.low);
        let whine = self.w_amp
            * (0.44 * texture
                + 0.28 * (self.w_phase + 0.10 * self.w_side.sin()).sin()
                + 0.19 * self.w_side.sin()
                + 0.10 * (2. * self.w_phase + 0.4).sin());
        self.master += (self.input.master - self.master) * self.a45;
        Some((engine + whine).clamp(-0.95, 0.95) * self.master)
    }
}
impl Source for SpitfireDecoder {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> NonZeroU16 {
        NonZeroU16::new(1).unwrap()
    }
    fn sample_rate(&self) -> NonZeroU32 {
        NonZeroU32::new(48000).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
#[derive(Resource)]
pub(super) struct Live {
    control: Arc<Shared>,
    rpm: f32,
    clutch: bool,
    startup_elapsed: f32,
}
impl Default for Live {
    fn default() -> Self {
        Self {
            control: Arc::new(Shared::new()),
            rpm: 1600.,
            clutch: false,
            startup_elapsed: 0.0,
        }
    }
}
fn rpm_step(rpm: &mut f32, clutch: &mut bool, gas: f32, kmh: f32, dt: f32) {
    let free = 1600. + 4600. * gas.powf(0.77);
    if *clutch {
        if *rpm < 2450. || (kmh <= 10. && free < 2600.) {
            *clutch = false;
        }
    } else if gas > 0.02 && *rpm >= 3200. {
        *clutch = true;
    }
    let coast = if *clutch {
        2700. + 1000. * smooth(10., 55., kmh)
    } else {
        1600.
    };
    let delta = coast.max(free).clamp(1600., 6200.) - *rpm;
    let fast = !*clutch && delta < 0.;
    let tau = if delta > 0. {
        0.13
    } else if fast {
        lerp(0.16, 0.24, smooth(2.0, 8.0, kmh))
    } else {
        0.37
    };
    let down = if fast { 6500. } else { 4100. };
    *rpm += (delta * (1. - (-dt / tau).exp())).clamp(-down * dt, 8200. * dt);
}
pub(super) fn install(app: &mut App) {
    // Headless unit tests still exercise the previous mixer; the actual
    // audio-enabled game uses only this streaming source.
    if !app.is_plugin_added::<bevy::audio::AudioPlugin>() {
        return;
    }
    app.add_audio_source::<SpitfireSource>()
        .init_resource::<Live>()
        .init_resource::<crate::riding::EngineStartGate>()
        .add_plugins(others::plugin)
        .add_systems(
            Update,
            update
                .after(game_core::SteerPlayer)
                .after(game_audio::report_finished)
                .before(game_audio::update_mixer),
        );
}
#[allow(clippy::too_many_arguments)]
fn update(
    mut commands: Commands,
    assets: Res<EngineAssets>,
    asset_server: Res<AssetServer>,
    time: Res<Time>,
    settings: Res<AudioSettings>,
    mut state: ResMut<EngineState>,
    mut live: ResMut<Live>,
    mut gate: ResMut<crate::riding::EngineStartGate>,
    mut audio: ResMut<Assets<SpitfireSource>>,
    sleds: Query<(Entity, &Snowmobile), Without<ExternalMotion>>,
    kinds: Query<&SledKind>,
    local: Query<(), With<CameraTarget>>,
    voices: Query<(Entity, Option<&AudioSink>), With<EngineVoice>>,
    finished: Query<(), With<PlaybackFinished>>,
) {
    let sled = sleds
        .iter()
        .find(|(_, s)| s.rider.is_some_and(|r| local.contains(r)));
    let mounted = sled.and_then(|(e, s)| s.rider.map(|r| (e, r)));
    let is_korp = sled.is_some_and(|(e, _)| kinds.get(e).is_ok_and(|kind| *kind == SledKind::Korp));
    if mounted != state.mounted {
        gate.0 = None;
        live.control.write(Input::default());
        for (entity, sink) in &voices {
            if let Some(sink) = sink {
                sink.stop();
            }
            commands.entity(entity).despawn();
        }
        *live = Live::default();
        live.control.set_korp(is_korp);
        state.phase = EnginePhase::Off;
        state.idle_voice = None;
        state.rpm = 0.;
        state.mounted = mounted;
        if mounted.is_some() {
            if settings.startup <= 0.0 {
                let handle = audio.add(SpitfireSource {
                    control: live.control.clone(),
                });
                let voice = commands
                    .spawn((AudioPlayer(handle), PlaybackSettings::ONCE, EngineVoice))
                    .id();

                state.idle_voice = Some(voice);
                state.phase = EnginePhase::Running;
                return;
            }
            let e = play_tracked_once(
                &mut commands,
                if is_korp {
                    asset_server.load("audio/korp800/start.wav")
                } else {
                    assets.startup.clone()
                },
                settings.loudness() * settings.startup,
            );
            commands.entity(e).insert(EngineVoice);
            state.phase = EnginePhase::Starting(e);
        }
        return;
    }
    live.control.set_korp(is_korp);
    match state.phase {
        EnginePhase::Off => return,
        EnginePhase::Starting(e) => {
            live.startup_elapsed += time.delta_secs().min(0.1);

            let playing = voices
                .get(e)
                .ok()
                .and_then(|(_, sink)| sink)
                .is_some_and(|sink| !sink.empty());

            if !finished.contains(e) && (live.startup_elapsed < 8.0 || playing) {
                return;
            }
            commands.entity(e).despawn();
            let handle = audio.add(SpitfireSource {
                control: live.control.clone(),
            });
            let voice = commands
                .spawn((AudioPlayer(handle), PlaybackSettings::ONCE, EngineVoice))
                .id();
            state.idle_voice = Some(voice);
            state.phase = EnginePhase::Running;
        }
        EnginePhase::Running => {}
    }
    gate.0 = mounted;
    let Some((_, sled)) = sled else {
        return;
    };
    let gas = sled.throttle.abs().clamp(0., 1.);
    let speed = sled.speed.abs();

    let track_speed = (sled.slip + if sled.grounded { sled.speed } else { 0.0 }).abs();

    let whine_speed = track_speed;

    let coupling = (speed / track_speed.max(0.1)).clamp(0.0, 1.0);

    let whine_gain = 0.18 + 0.82 * smooth(0.05, 0.85, coupling);
    let live = &mut *live;
    let step: fn(&mut f32, &mut bool, f32, f32, f32) =
        if is_korp { korp::rpm_step } else { rpm_step };
    step(
        &mut live.rpm,
        &mut live.clutch,
        gas,
        speed * 3.6,
        time.delta_secs().min(0.1),
    );
    state.rpm = (live.rpm - 1600.) / 4600.;
    live.control.write(Input {
        rpm: live.rpm,
        gas,
        speed: whine_speed,
        master: settings.loudness(),
        idle: settings.idle,
        mid: settings.medium,
        full: settings.full_throttle,
        whine: settings.speed_whine * whine_gain,
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rpm_stays_up_while_stuck_and_declutches() {
        let (mut rpm, mut clutch) = (1600., false);
        for _ in 0..300 {
            rpm_step(&mut rpm, &mut clutch, 1., 0., 0.01);
        }
        assert!(rpm > 6100. && clutch);
        for _ in 0..150 {
            rpm_step(&mut rpm, &mut clutch, 0., 0., 0.01);
        }
        assert!(rpm < 1650. && !clutch);
    }
    #[test]
    fn decoder_pulses_finite() {
        let c = Arc::new(Shared::new());
        let mut d = SpitfireDecoder::new(c.clone());
        for i in 0..20 {
            c.write(Input {
                rpm: if i % 2 == 0 { 6200. } else { 1600. },
                gas: if i % 2 == 0 { 1. } else { 0. },
                master: 1.,
                ..Input::default()
            });
            for s in d.by_ref().take(4800) {
                assert!(s.is_finite() && s.abs() <= 1.);
            }
        }
    }
}
