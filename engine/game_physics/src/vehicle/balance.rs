//! Help from the rider's body: staying upright, leaning into turns and catching a skid.
use super::{settings::Balance, *};

/// How the machine moves and stands right now.
pub(super) struct Stance {
    pub rotation: Quat,
    pub velocity: Vec3,
    /// Turning in radians per second about each world axis.
    pub spin: Vec3,
    /// Average ground normal under the loaded runners.
    pub level: Vec3,
    pub airborne: bool,
    /// Roll in radians that the rider asks for, and how far soft ground allows it.
    pub lean: f32,
    pub soft: f32,
}

impl Balance {
    /// Torque in N·m on the machine. `shift` is how far the rider leans, from -1 to 1.
    /// `carve` and `yaw_inertia` come from the machine's settings.
    pub(super) fn torque(&self, now: Stance, shift: f32, carve: f32, yaw_inertia: f32) -> Vec3 {
        let (rotation, velocity, spin, level) = (now.rotation, now.velocity, now.spin, now.level);
        let (up, forward) = (rotation * Vec3::Y, rotation * Vec3::NEG_Z);
        // The rider holds the machine level until it has tipped too far to save.
        if up.dot(level) <= 0.4 {
            return Vec3::ZERO;
        }
        let torque = if now.airborne {
            // In the air the body can only nudge the machine, in roll and pitch.
            (up.cross(level) * self.strength - spin.reject_from(up) * self.damping) * 0.2
        } else {
            let wanted = Quat::from_axis_angle(forward, now.lean * now.soft) * level;
            let roll =
                up.cross(wanted).dot(forward) * self.strength - spin.dot(forward) * self.damping;
            // Counter-steer once the tail has slid out further than in a clean turn.
            let level_speed = velocity.reject_from(up);
            let yaw = if velocity.dot(forward) > 3. {
                let skid = forward
                    .cross(level_speed)
                    .dot(up)
                    .atan2(level_speed.dot(forward));
                // A tilted machine carves on its edge, and deep snow resists any other turn.
                let tilted = -(rotation * Vec3::X).dot(level).clamp(-0.5, 0.5);
                let carved = -tilted * 9.81 * carve / level_speed.length().max(5.);
                let hold = (carved - spin.dot(up)) * yaw_inertia * 4. * now.soft;
                (skid - skid.clamp(-0.15, 0.15)) * self.catch - spin.dot(up) * 0.1 * self.catch
                    + hold
            } else {
                0.
            };
            forward * (roll + shift * self.lean) + up * yaw
        };
        torque.clamp_length_max(self.limit)
    }
}
