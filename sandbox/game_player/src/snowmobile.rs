//! Drive tuning and gear selection. No renderer or hardware dependencies.
use super::{RideActions, Snowmobile};
use bevy::prelude::*;
use game_core::Actions;
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DriveProfile {
    forward_speed: f32,
    reverse_speed: f32,
    throttle_time: f32,
    coast_time: f32,
    brake_time: f32,
    max_ski_degrees: f32,
    steering_time: f32,
    turn_rate: f32,
}

impl Default for DriveProfile {
    fn default() -> Self {
        Self {
            forward_speed: 16.,
            reverse_speed: 6.,
            throttle_time: 0.38,
            coast_time: 0.7,
            brake_time: 0.09,
            max_ski_degrees: 29.,
            steering_time: 0.075,
            turn_rate: 1.85,
        }
    }
}

pub(super) struct Drive {
    pub speed: f32,
    pub response: f32,
    pub yaw: f32,
}

impl DriveProfile {
    pub fn validate(self) -> Result<(), &'static str> {
        for (name, value, max) in [
            ("forward_speed", self.forward_speed, 100.),
            ("reverse_speed", self.reverse_speed, 100.),
            ("throttle_time", self.throttle_time, 10.),
            ("brake_time", self.brake_time, 10.),
            ("coast_time", self.coast_time, 10.),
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

    pub fn drive(
        self,
        sled: &mut Snowmobile,
        a: &Actions,
        ride: RideActions,
        mouse: f32,
        dt: f32,
        velocity: f32,
    ) -> Drive {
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
        let speed = if braking {
            0.
        } else if demand < 0. {
            demand * self.reverse_speed
        } else {
            demand * self.forward_speed
        };
        let response = if braking {
            self.brake_time
        } else if speed == 0. {
            self.coast_time
        } else {
            self.throttle_time
        };
        let limit = self.max_ski_degrees.to_radians();
        let turn = (a.turn + stick.x - mouse / (self.turn_rate * dt.max(0.001))).clamp(-1., 1.);
        sled.ski_angle += (turn * limit - sled.ski_angle) * -(-dt / self.steering_time).exp_m1();
        // Keep the skis steerable at rest. Reverse travel reverses the yaw.
        let yaw = -sled.ski_angle / limit * self.turn_rate * dt * (velocity / 2.).clamp(-1., 1.);
        Drive {
            speed,
            response,
            yaw,
        }
    }
}

#[test]
fn shift_brakes_before_reversing_and_changes_yaw_sign() {
    let tune = DriveProfile::default();
    let mut sled = Snowmobile::default();
    let mut ride = RideActions {
        reverse: true,
        ..default()
    };
    let mut a = Actions {
        drive: 1.,
        turn: 1.,
        ..default()
    };
    for _ in 0..9 {
        tune.drive(&mut sled, &a, ride, 0., 0.1, 8.);
    }
    assert!(!sled.reverse);
    let forward = tune.drive(&mut sled, &a, ride, 0., 0.1, 8.);
    assert!(sled.reverse && forward.speed == 0. && forward.yaw < 0.);
    for _ in 0..15 {
        tune.drive(&mut sled, &a, ride, 0., 0.1, 0.);
    }
    assert!(sled.reverse);
    ride.reverse = false;
    assert_eq!(tune.drive(&mut sled, &a, ride, 0., 0.1, 0.).yaw, 0.);
    let back = tune.drive(&mut sled, &a, ride, 0., 0.1, -3.);
    assert!(back.yaw > 0. && back.speed == -6.);
    a.drive = -1.;
    assert_eq!(tune.drive(&mut sled, &a, ride, 0., 0.1, -3.).speed, 0.);
    ride.reverse = true;
    for _ in 0..60 {
        tune.drive(&mut sled, &a, ride, 0., 1. / 60., 0.);
    }
    assert!(!sled.reverse);
    assert!(
        DriveProfile {
            brake_time: 0.,
            ..tune
        }
        .validate()
        .is_err()
    );
    assert!(
        DriveProfile {
            turn_rate: f32::NAN,
            ..tune
        }
        .validate()
        .is_err()
    );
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
            tune.drive(&mut sled, &Actions::default(), held, 0., 1. / 60., 0.);
        }
        tune.drive(
            &mut sled,
            &Actions::default(),
            RideActions::default(),
            0.,
            1. / 60.,
            0.,
        );
    }
    for _ in 0..90 {
        tune.drive(&mut sled, &Actions::default(), held, 0., 0., 0.);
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
            src.replace("brake_time: 0.09", "brake_time: 0."),
            "snowmobile.brake_time",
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
