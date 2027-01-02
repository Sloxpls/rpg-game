//! The engine, brake and grip of the driven belt.
use super::{settings::Belt, *};

impl Belt {
    /// Advance the belt over ground moving at `ground`. Returns the push on the machine in N.
    pub(super) fn step(
        &self,
        speed: &mut f32,
        control: &VehicleControl,
        ground: f32,
        grip: f32,
        stiffness: f32,
        dt: f32,
    ) -> f32 {
        let throttle = if control.parked {
            0.
        } else {
            control.throttle.clamp(-1., 1.)
        };
        let top = if throttle < 0. {
            self.reverse_speed
        } else {
            self.top_speed
        };
        let along = *speed * throttle.signum();
        let governor = ((top - along) / (top * 0.1)).clamp(0., 1.);
        // A rider feels the belt break loose and eases off instead of letting it race.
        // Sliding backwards, the belt still has to turn forwards.
        let slip = along - (ground * throttle.signum()).max(0.);
        let most = self.spin + self.spin_share * ground.abs();
        let feather = ((most - slip) / (most * 0.5)).clamp(0., 1.);
        let engine = throttle * self.force.min(self.power / along.max(1.)) * governor * feather;
        // The belt holds the machine on a slope when it stands still without throttle.
        let holding = throttle == 0. && ground.abs() < 0.4;
        let resistance = if control.brake || control.parked || holding {
            self.brake
        } else {
            self.coast * (1. - 3. * throttle.abs()).max(0.)
        };
        let inertia = self.mass / dt;
        let slow = |speed: f32, by: f32| speed - speed.clamp(-by, by);
        let total = inertia + stiffness;
        let gripping = slow(
            (inertia * *speed + engine + stiffness * ground) / total,
            resistance / total,
        );
        let push = stiffness * (gripping - ground);
        if push.abs() <= grip {
            *speed = gripping;
            return push;
        }
        let push = push.clamp(-grip, grip);
        *speed = slow(*speed + (engine - push) / inertia, resistance / inertia);
        push
    }
}
