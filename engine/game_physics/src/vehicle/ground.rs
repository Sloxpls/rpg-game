//! How the ground holds a machine: ice, loose snow, ruts and the hole a spinning belt digs.
use super::{
    settings::{Cover, RunnerKind},
    *,
};

/// What covers the solid ground at a place. The default is firm and grips fully.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    /// Depth in metres of loose material that a machine can sink into.
    pub loose: f32,
    /// 0 for full grip, 1 for bare ice.
    pub slick: f32,
    /// Metres the surface has already been pressed down here. What lies below is firmer.
    pub rut: f32,
}

type Lookup = dyn Fn(Vec3) -> Ground + Send + Sync;

/// Optional lookup of the ground cover at a contact point, supplied by the consumer.
#[derive(Resource)]
pub struct GroundCover(Box<Lookup>);

impl GroundCover {
    pub fn new(lookup: impl Fn(Vec3) -> Ground + Send + Sync + 'static) -> Self {
        Self(Box::new(lookup))
    }

    pub fn at(&self, point: Vec3) -> Ground {
        (self.0)(point)
    }
}

impl Cover {
    /// Move one runner's sinking below the rut towards what the ground allows at this speed.
    pub(super) fn settle(
        &self,
        sink: &mut f32,
        ground: Ground,
        speed: f32,
        slip: f32,
        trench: f32,
        dt: f32,
    ) {
        let churn = slip.abs() * self.churn;
        let rest = self.max_sink.min(ground.loose * 0.7);
        let planing = 1. + (speed / self.plane_speed).powi(2);
        // Even at full speed a quarter of the sinking remains.
        let fresh = ((rest * (0.25 + 0.75 / planing) + churn).min(rest) - ground.rut).max(0.);
        // Snow that has been driven on gives way much less.
        let firm = (ground.rut / 0.05).min(1.) * 0.6;
        let target =
            (fresh * (1. - firm) + trench).min((self.deepest(ground) - ground.rut).max(0.));
        let target = target.max(0.);
        // It takes half a second at rest or two metres of travel to pack the snow below.
        *sink += (target - *sink) * -(-dt * (2. + speed.abs() / 2.)).exp_m1();
    }

    pub(super) fn deepest(&self, ground: Ground) -> f32 {
        self.max_dig.min(ground.loose * 0.9)
    }

    /// A belt that spins under a standing machine digs a hole. Driving on or backing up fills it.
    pub(super) fn trench(&self, trench: &mut f32, ground: Ground, speed: f32, slip: f32, dt: f32) {
        if slip < -1. {
            // Backing up pushes the snow behind the belt into the hole.
            *trench -= 0.15 * dt;
        } else if slip > 2. && speed.abs() < 1. {
            *trench += slip * self.dig * dt;
        } else {
            *trench -= speed.abs() * 0.2 * dt;
        }
        *trench = trench.clamp(0., self.deepest(ground));
    }

    /// How far the rider can tilt the machine here, from 0 on firm ground to 1 in deep snow.
    pub(super) fn softness(&self, ground: Ground, speed: f32) -> f32 {
        ((ground.loose - ground.rut) / 0.4).clamp(0., 1.) * (speed.abs() / 4.).min(1.)
    }

    /// Side and belt grip as shares of the grip on firm ground.
    pub(super) fn grips(&self, ground: Ground, sink: f32, kind: RunnerKind) -> (f32, f32) {
        let loose_side = match kind {
            RunnerKind::Steered => self.loose_steer,
            RunnerKind::Driven => self.loose_side,
        };
        let deep = (sink / self.max_sink).clamp(0., 1.);
        let slick = ground.slick.clamp(0., 1.);
        let share =
            |on_slick: f32, in_loose: f32| 1f32.lerp(on_slick, slick) * 1f32.lerp(in_loose, deep);
        (
            share(self.slick_side, loose_side),
            share(self.slick_belt, self.loose_belt),
        )
    }
}
