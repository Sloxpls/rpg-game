//! Smooth playback of a machine that another computer simulates.
use bevy::prelude::*;
use game_network::VehiclePose;
use game_player::Snowmobile;
use std::collections::VecDeque;

/// Show machines this many seconds late, so a new pose normally arrives before it is needed.
const DELAY: f64 = 0.1;
/// Faster changes are jumps, such as a machine that moved to a new rider.
const JUMP_SPEED: f32 = 110.;

/// Received poses by time, oldest first and never empty.
#[derive(Component)]
pub(super) struct Track {
    samples: VecDeque<VehiclePose>,
    head: f64,
    /// Host time minus driver time, fixed by the driver's first pose.
    offset: Option<f64>,
}

pub(super) fn measure(pose: &Transform, sled: &Snowmobile, time: f64) -> VehiclePose {
    VehiclePose {
        time,
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
        steer: sled.ski_angle,
        reverse: sled.reverse,
        grounded: sled.grounded,
    }
}

pub(super) fn transform(pose: &VehiclePose) -> Transform {
    Transform::from_translation(pose.position.into())
        .with_rotation(Quat::from_array(pose.rotation).normalize())
}

impl Track {
    pub fn new(pose: VehiclePose) -> Self {
        Self {
            head: pose.time,
            samples: [pose].into(),
            offset: None,
        }
    }

    pub fn newest(&self) -> &VehiclePose {
        &self.samples[self.samples.len() - 1]
    }

    /// Add a pose on the host's clock. Returns false for an old or repeated pose.
    pub fn push(&mut self, pose: VehiclePose) -> bool {
        let last = self.newest();
        if pose.time <= last.time {
            return false;
        }
        let distance = Vec3::from(pose.position).distance(last.position.into());
        if distance > JUMP_SPEED * (pose.time - last.time) as f32 {
            self.samples.clear();
            self.head = pose.time;
        }
        self.samples.push_back(pose);
        true
    }

    /// The pose translated from its driver's clock to the host's clock.
    pub fn on_host_clock(&mut self, mut pose: VehiclePose, now: f64) -> VehiclePose {
        pose.time += *self.offset.get_or_insert(now - pose.time);
        pose
    }

    /// Advance playback and return the pose to show. Never guesses beyond the newest pose.
    fn advance(&mut self, dt: f32) -> VehiclePose {
        let newest = self.newest().time;
        self.head += f64::from(dt);
        // Arrival times vary, so follow the average instead of every packet.
        let error = newest - DELAY - self.head;
        self.head += if error.abs() > 0.25 {
            error
        } else {
            error * f64::from(-(-dt / 1.).exp_m1())
        };
        self.head = self.head.min(newest);
        while self.samples.len() > 1 && self.samples[1].time <= self.head {
            self.samples.pop_front();
        }
        let a = self.samples[0];
        let Some(&b) = self.samples.get(1) else {
            return a;
        };
        let t = ((self.head - a.time) / (b.time - a.time)).clamp(0., 1.) as f32;
        let (from, to) = (transform(&a), transform(&b));
        VehiclePose {
            position: from.translation.lerp(to.translation, t).to_array(),
            rotation: from.rotation.slerp(to.rotation, t).to_array(),
            steer: a.steer.lerp(b.steer, t),
            ..a
        }
    }
}

pub(super) fn play(
    time: Res<Time>,
    mut machines: Query<(&mut Transform, &mut Snowmobile, &mut Track)>,
) {
    for (mut shown, mut sled, mut track) in &mut machines {
        let pose = track.advance(time.delta_secs());
        *shown = transform(&pose);
        sled.ski_angle = pose.steer;
        sled.reverse = pose.reverse;
        sled.grounded = pose.grounded;
        (sled.speed, sled.slip, sled.skis) = default();
        // Poses do not carry the sinking. Show the spray of ordinary snow.
        sled.sink = 0.06;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: f64, z: f32) -> VehiclePose {
        VehiclePose {
            time,
            position: [0., 0., z],
            rotation: [0., 0., 0., 1.],
            ..default()
        }
    }

    #[test]
    fn uneven_packets_still_play_at_an_even_speed() {
        // A driver at 16 m/s whose packets arrive 0 to 40 ms late.
        let mut track = Track::new(at(0., 0.));
        let (mut sent, mut last) = (1, 0.);
        let mut speeds = Vec::new();
        for frame in 1..=300 {
            let now = f64::from(frame) / 60.;
            while f64::from(sent) * 0.05 + f64::from(sent * 7 % 5) * 0.01 <= now {
                let time = f64::from(sent) * 0.05;
                assert!(track.push(at(time, time as f32 * 16.)));
                sent += 1;
            }
            let z = track.advance(1. / 60.).position[2];
            if frame > 60 {
                speeds.push((z - last) * 60.);
            }
            last = z;
        }
        for speed in speeds {
            assert!((15. ..17.).contains(&speed), "{speed}");
        }
        assert!((80. - last) / 16. < 0.2, "{last}");
    }

    #[test]
    fn a_silent_driver_stops_and_a_jump_is_not_blended() {
        let mut track = Track::new(at(1., 0.));
        assert!(track.push(at(1.05, 1.)));
        assert!(!track.push(at(1.05, 2.)) && !track.push(at(1., 2.)));
        for _ in 0..60 {
            track.advance(0.05);
        }
        assert_eq!(track.advance(0.05).position[2], 1.);
        assert!(track.push(at(1.1, 500.)));
        assert_eq!(track.advance(0.01).position[2], 500.);
        // Driver clocks start anywhere. The first pose lands on the host's time.
        assert_eq!(track.on_host_clock(at(900., 0.), 5.).time, 5.);
        assert_eq!(track.on_host_clock(at(900.5, 0.), 9.).time, 5.5);
    }
}
