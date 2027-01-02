//! Korp engine, captured engine-order profiles and a non-looping powerband bridge.
use super::{Input, RATE, alpha, lerp, smooth};
use std::f32::consts::PI;

const F: [f32; 4] = [37.2, 80., 130.5, 128.];
const ROW: usize = 6000;
const ROWS: usize = 43;
const BANK: [&[u8]; 4] = [
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/korp800/idle.wav"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/korp800/mid-bank.wav"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/korp800/full.wav"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/korp800/bridge.wav"
    )),
];

fn len(k: usize) -> usize {
    if k == 1 {
        ROW
    } else {
        (BANK[k].len() - 44) / 2
    }
}
fn read(k: usize, i: usize) -> f32 {
    let n = 44 + 2 * i;
    i16::from_le_bytes([BANK[k][n], BANK[k][n + 1]]) as f32 / 32768.
}
fn at(k: usize, p: f32, row: f32) -> f32 {
    let n = len(k);
    let p = if k == 3 {
        p.clamp(0., (n - 2) as f32)
    } else {
        p.rem_euclid(n as f32)
    };
    let i = p.floor() as usize;
    let j = (i + 1) % n;
    let t = p - i as f32;
    if k != 1 {
        return lerp(read(k, i), read(k, j), t);
    }
    let row = row.clamp(0., (ROWS - 1) as f32);
    let a = row.floor() as usize;
    let b = (a + 1).min(ROWS - 1);
    let x = lerp(read(k, a * ROW + i), read(k, a * ROW + j), t);
    let y = lerp(read(k, b * ROW + i), read(k, b * ROW + j), t);
    lerp(x, y, row - a as f32)
}
fn actual_rpm(r: f32) -> f32 {
    2200. + 5900. * ((r - 1600.) / 4600.).clamp(0., 1.)
}
pub(super) fn rpm_step(rpm: &mut f32, clutch: &mut bool, gas: f32, kmh: f32, dt: f32) {
    // Keep engine-state RPM normalized for the existing UI and simulation.
    let mut r = actual_rpm(*rpm);
    let free = 2200. + 5900. * gas.clamp(0., 1.).powf(0.72);
    if *clutch {
        if r < 2750. || (kmh < 10. && free < 3000.) {
            *clutch = false;
        }
    } else if gas > 0.025 && r > 3500. {
        *clutch = true;
    }
    let coast = if *clutch {
        2900. + 1200. * smooth(10., 65., kmh)
    } else {
        2200.
    };
    let target = coast.max(free).clamp(2200., 8100.);
    let delta = target - r;
    let fast = !*clutch && delta < 0.;
    let tau = if delta > 0. {
        0.11
    } else if fast {
        0.23
    } else {
        0.39
    };
    let down = if fast { 7600. } else { 4600. };
    r += (delta * (1. - (-dt / tau).exp())).clamp(-down * dt, 12000. * dt);
    *rpm = 1600. + 4600. * ((r - 2200.) / 5900.).clamp(0., 1.);
}

pub(super) struct Voice {
    input: Input,
    pos: [f32; 4],
    active: usize,
    prev: usize,
    bridge_dest: usize,
    bridge_elapsed: f32,
    fade: f32,
    freq: f32,
    target_freq: f32,
    row: f32,
    gain: f32,
    master: f32,
    w_phase: f32,
    w_side: f32,
    w_freq: f32,
    w_hz: f32,
    w_amp: f32,
    w_target: f32,
    noise: u32,
    low: f32,
    high: f32,
    lo_a: f32,
    hi_a: f32,
    a40: f32,
    a55: f32,
    a110: f32,
}
impl Voice {
    pub(super) fn new() -> Self {
        Self {
            input: Input::default(),
            pos: [0.; 4],
            active: 0,
            prev: 0,
            bridge_dest: 2,
            bridge_elapsed: 0.,
            fade: 1.,
            freq: 2200. / 60.,
            target_freq: 2200. / 60.,
            row: 0.,
            gain: 0.,
            master: 0.,
            w_phase: 0.,
            w_side: 0.,
            w_freq: 180.,
            w_hz: 180.,
            w_amp: 0.,
            w_target: 0.,
            noise: 1234567,
            low: 0.,
            high: 0.,
            lo_a: 0.,
            hi_a: 0.,
            a40: alpha(0.04),
            a55: alpha(0.055),
            a110: alpha(0.11),
        }
    }
    fn switch(&mut self, k: usize) {
        if k == 3 {
            self.pos[3] = RATE * 0.12;
            self.bridge_elapsed = 0.;
        }
        let from = self.active;
        let fs = (self.freq / F[from]).clamp(0.38, 2.4);
        let ts = (self.freq / F[k]).clamp(0.38, 2.4);
        let period = RATE / F[k];
        let mut best = f32::NEG_INFINITY;
        let mut off = 0.;
        for i in -32..=32 {
            let d = period * i as f32 / 32.;
            let (mut xy, mut xx, mut yy) = (0., 0., 0.);
            for j in (0..576).step_by(4) {
                let x = at(from, self.pos[from] + j as f32 * fs, self.row);
                let y = at(k, self.pos[k] + d + j as f32 * ts, self.row);
                xy += x * y;
                xx += x * x;
                yy += y * y;
            }
            let score = xy / (xx * yy).max(1e-12).sqrt() - 0.025 * d.abs() / period;
            if score > best {
                best = score;
                off = d;
            }
        }
        self.pos[k] = (self.pos[k] + off).rem_euclid(len(k) as f32);
        self.prev = from;
        self.active = k;
        self.fade = 0.;
    }
    pub(super) fn update(&mut self, input: Input) {
        self.input = input;
        let r = actual_rpm(input.rpm);
        let gas = input.gas.clamp(0., 1.);
        let mut k = self.active;
        match k {
            0 if r > 3000. || (gas > 0.03 && r > 2650.) => k = 1,
            1 if r < 2700. && gas < 0.025 => k = 0,
            1 if r > 6850. => {
                k = 3;
                self.bridge_dest = 2;
            }
            2 if r < 6400. => {
                k = 3;
                self.bridge_dest = 1;
            }
            3 => {
                if r > 6850. {
                    self.bridge_dest = 2;
                } else if r < 6400. {
                    self.bridge_dest = 1;
                }
                if self.bridge_elapsed >= 0.085 && self.fade >= 1. {
                    k = self.bridge_dest;
                }
            }
            _ => {}
        }
        if k != self.active && self.fade >= 1. {
            self.switch(k);
        }
        self.target_freq = r / 60.;
        let kmh = input.speed.abs() * 3.6;
        // The game supplies track speed and already reduces gain for track slip.
        self.w_target = input.whine * 0.065 * smooth(12., 28., kmh);
        self.w_hz = 160. + 8.8 * kmh.clamp(0., 130.);
        self.lo_a = 1. - (-2. * PI * self.w_hz * 0.55 / RATE).exp();
        self.hi_a = 1. - (-2. * PI * self.w_hz * 1.65 / RATE).exp();
    }
    pub(super) fn sample(&mut self) -> f32 {
        self.freq += (self.target_freq - self.freq) * self.a40;
        self.row = ((self.freq * 60. - 2200.) / 100.).clamp(0., (ROWS - 1) as f32);
        if self.active == 3 {
            self.bridge_elapsed += 1. / RATE;
        }
        self.fade = (self.fade + 1. / (RATE * 0.045)).min(1.);
        let fade = 0.5 - 0.5 * (PI * self.fade).cos();
        let levels = [
            0.85 * self.input.idle / 0.25,
            self.input.mid / 0.8,
            0.94 * self.input.full / 0.9,
            0.5 * (self.input.mid / 0.8 + self.input.full / 0.9),
        ];
        let mut voices = [0.; 4];
        for (k, v) in voices.iter_mut().enumerate() {
            if k == 3 && self.active != 3 && (self.prev != 3 || self.fade >= 1.) {
                continue;
            }
            *v = at(k, self.pos[k], self.row) * levels[k];
            self.pos[k] += (self.freq / F[k]).clamp(0.38, 2.4);
            self.pos[k] = if k == 3 {
                self.pos[k].min((len(k) - 2) as f32)
            } else {
                self.pos[k].rem_euclid(len(k) as f32)
            };
        }
        self.gain += (0.78 + 0.22 * self.input.gas.clamp(0., 1.) - self.gain) * self.a55;
        let motor = lerp(voices[self.prev], voices[self.active], fade) * self.gain;
        self.w_amp += (self.w_target - self.w_amp) * self.a110;
        self.w_freq += (self.w_hz - self.w_freq) * self.a110;
        self.w_phase = (self.w_phase + 2. * PI * self.w_freq / RATE).rem_euclid(2. * PI);
        self.w_side = (self.w_side + 2. * PI * self.w_freq * 0.48 / RATE).rem_euclid(2. * PI);
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = self.noise as f32 / 2147483648. - 1.;
        self.low += (n - self.low) * self.lo_a;
        self.high += (n - self.high) * self.hi_a;
        let whine = self.w_amp
            * (1.85 * (self.high - self.low)
                + 0.28 * (self.w_phase + 0.1 * self.w_side.sin()).sin()
                + 0.19 * self.w_side.sin()
                + 0.1 * (2. * self.w_phase + 0.4).sin());
        self.master += (self.input.master - self.master) * self.a40;
        (motor + whine).clamp(-0.96, 0.96) * self.master * 0.8
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_plays_only_during_powerband_transition() {
        let mut v = Voice::new();
        let mut input = Input {
            master: 1.,
            rpm: 3500.,
            gas: 0.5,
            ..Input::default()
        };
        let run = |v: &mut Voice, input: Input, blocks: usize| {
            let mut saw_bridge = false;
            for _ in 0..blocks {
                v.update(input);
                saw_bridge |= v.active == 3;
                for _ in 0..128 {
                    let s = v.sample();
                    assert!(s.is_finite() && s.abs() <= 1.);
                }
            }
            saw_bridge
        };
        run(&mut v, input, 120);
        assert_eq!(v.active, 1);
        input.rpm = 6200.;
        input.gas = 1.;
        assert!(run(&mut v, input, 200));
        assert_eq!(v.active, 2);
        let pos = v.pos[3];
        assert!(!run(&mut v, input, 400));
        assert_eq!(pos, v.pos[3]);
        input.rpm = 3500.;
        input.gas = 0.5;
        assert!(run(&mut v, input, 200));
        assert_eq!(v.active, 1);
    }
    #[test]
    fn sample_bank_has_exact_dimensions() {
        assert_eq!(BANK[1].len(), 44 + ROW * ROWS * 2);
        assert!(BANK.iter().all(|b| b.starts_with(b"RIFF")));
    }
}
