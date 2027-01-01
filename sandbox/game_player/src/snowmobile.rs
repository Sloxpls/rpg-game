//! Gear selection and the driver's controls. The app connects them to a simulated machine. No renderer or hardware dependencies.
use super::{RideActions, Snowmobile};
use bevy::prelude::*;
use game_core::Actions;
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DriveProfile {
    max_ski_degrees: f32,
    steering_time: f32,
    /// Yaw in radians/s that a full steering movement with the mouse corresponds to.
    turn_rate: f32,
}

impl Default for DriveProfile {
    fn default() -> Self {
        Self {
            max_ski_degrees: 29.,
            steering_time: 0.12,
            turn_rate: 1.85,
        }
    }
}

/// Above this speed in m/s the full ski angle would only slide, so less of it is used.
const STEADY: f32 = 14.;

impl DriveProfile {
    pub fn validate(self) -> Result<(), &'static str> {
        for (name, value, max) in [
            ("steering_time", self.steering_time, 10.),
            ("max_ski_degrees", self.max_ski_degrees, 45.),
            ("turn_rate", self.turn_rate, 10.),
        ] {
            if !(0.001..=max).contains(&value) {
                return Err(name);
            }
        }
        Ok(())
    }

    pub fn drive(self, sled: &mut Snowmobile, a: &Actions, ride: RideActions, mouse: f32, dt: f32) {
        let velocity = sled.speed;
        if !ride.reverse {
            sled.shift_hold = 0.;
        } else if sled.shift_hold < 1. {
            sled.shift_hold += dt;
            if sled.shift_hold >= 1. - 1e-5 {
                sled.shift_hold = 1.;
                sled.reverse = !sled.reverse;
            }
        }
        let stick = a.movement.clamp_length_max(1.);
        let throttle = (a.drive.max(0.) - stick.y).clamp(0., 1.);
        let direction = if sled.reverse { -1. } else { 1. };
        let demand = throttle * direction;
        // Brake first when a new gear opposes the current motion.
        let braking = ride.brake
            || a.drive < 0.
            || stick.y > 0.1
            || (velocity.abs() > 0.35 && demand * velocity < 0.);
        sled.brake = braking;
        sled.throttle = if braking { 0. } else { demand };
        let limit = self.max_ski_degrees.to_radians() / (1. + (velocity / STEADY).powi(2));
        let turn = (a.turn + stick.x - mouse / (self.turn_rate * dt.max(0.001))).clamp(-1., 1.);
        sled.ski_angle += (turn * limit - sled.ski_angle) * -(-dt / self.steering_time).exp_m1();
    }
}

#[test]
fn shift_brakes_before_reversing_and_speed_limits_the_skis() {
    let tune = DriveProfile::default();
    let mut sled = Snowmobile {
        speed: 8.,
        ..default()
    };
    let ride = RideActions {
        reverse: true,
        ..default()
    };
    let mut a = Actions {
        drive: 1.,
        turn: 1.,
        ..default()
    };
    for _ in 0..9 {
        tune.drive(&mut sled, &a, ride, 0., 0.1);
    }
    assert!(!sled.reverse && !sled.brake && sled.throttle == 1.);
    tune.drive(&mut sled, &a, ride, 0., 0.1);
    assert!(sled.reverse && sled.brake && sled.throttle == 0.);
    let fast = sled.ski_angle;
    sled.speed = 0.;
    for _ in 0..15 {
        tune.drive(&mut sled, &a, ride, 0., 0.1);
    }
    assert!(sled.reverse && !sled.brake && sled.throttle == -1.);
    assert!(fast > 0.2 && sled.ski_angle > fast * 1.2);
    a.drive = -1.;
    tune.drive(&mut sled, &a, RideActions::default(), 0., 0.1);
    assert!(sled.brake && sled.throttle == 0.);
    for _ in 0..60 {
        tune.drive(&mut sled, &a, ride, 0., 1. / 60.);
    }
    assert!(!sled.reverse);
    for bad in [0., f32::NAN] {
        assert!(
            DriveProfile {
                turn_rate: bad,
                ..tune
            }
            .validate()
            .is_err()
        );
    }
}

#[test]
fn short_presses_do_not_accumulate_and_a_pause_does_not_shift() {
    let tune = DriveProfile::default();
    let mut sled = Snowmobile::default();
    let held = RideActions {
        reverse: true,
        ..default()
    };
    for _ in 0..3 {
        for _ in 0..40 {
            tune.drive(&mut sled, &Actions::default(), held, 0., 1. / 60.);
        }
        tune.drive(
            &mut sled,
            &Actions::default(),
            RideActions::default(),
            0.,
            1. / 60.,
        );
    }
    for _ in 0..90 {
        tune.drive(&mut sled, &Actions::default(), held, 0., 0.);
    }
    assert!(!sled.reverse);
}

#[test]
fn bad_vehicle_settings_report_the_field_or_parse_error() {
    let path = std::env::temp_dir().join(format!("drive-{}.ron", std::process::id()));
    let file = path.to_str().unwrap();
    let src = include_str!("../../../config/movement.ron");
    for (text, field) in [
        (
            src.replace("steering_time: 0.12", "steering_time: 0."),
            "snowmobile.steering_time",
        ),
        ("(".into(), file),
    ] {
        std::fs::write(&path, text).unwrap();
        assert!(
            super::PlayerPlugin::load(file)
                .err()
                .unwrap()
                .contains(field)
        );
    }
    std::fs::remove_file(path).unwrap();
}
