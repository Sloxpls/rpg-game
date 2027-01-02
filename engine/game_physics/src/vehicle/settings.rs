//! Dimensions and tuning of a machine, read from a file and checked before use.
use super::*;
use serde::Deserialize;

/// Dimensions and tuning in SI units. Forward is -Z and the origin is at ground level.
#[derive(Component, Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[require(VehicleControl, VehicleState)]
pub struct Vehicle {
    pub(super) mass: f32,
    pub(super) center_of_mass: Vec3,
    /// Resistance to pitch, yaw and roll in kg·m².
    pub(super) inertia: Vec3,
    /// Solid boxes as size and center.
    pub(super) hull: Vec<(Vec3, Vec3)>,
    pub(super) runners: Vec<Runner>,
    pub(super) belt: Belt,
    pub(super) balance: Balance,
    pub(super) cover: Cover,
    /// Newtons per (m/s)².
    pub(super) air_drag: f32,
}

/// One sprung contact point.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Runner {
    /// Sideways and lengthwise position.
    pub(super) at: Vec2,
    pub(super) kind: RunnerKind,
    /// N/m.
    pub(super) spring: f32,
    /// N per m/s.
    pub(super) damping: f32,
    /// Distance from full extension to the bump stop.
    pub(super) travel: f32,
    /// How far the spring is compressed when the origin is at ground level.
    pub(super) sag: f32,
    /// Largest sideways force as a share of the load.
    pub(super) side_grip: f32,
    /// Resistance to sliding forwards as a share of the load.
    pub(super) glide: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub(super) enum RunnerKind {
    Steered,
    Driven,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Belt {
    pub(super) top_speed: f32,
    pub(super) reverse_speed: f32,
    /// Engine limits: force in N at low speed and power in W above that.
    pub(super) force: f32,
    pub(super) power: f32,
    /// Moving mass of belt and drivetrain in kg.
    pub(super) mass: f32,
    /// Largest push as a share of the load.
    pub(super) grip: f32,
    /// Resistance with the throttle released, and with the brake on, in N.
    pub(super) coast: f32,
    pub(super) brake: f32,
    /// The rider eases off when the belt runs this much faster than the ground: metres per
    /// second at rest, and a share of the speed on top.
    pub(super) spin: f32,
    pub(super) spin_share: f32,
    /// Share of the sideways grip that a spinning or locked belt keeps.
    pub(super) spin_side: f32,
}

/// Help from the rider's body. Zero strength and lean give a machine without a rider's help.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Balance {
    /// N·m per radian away from the ground's tilt.
    pub(super) strength: f32,
    /// N·m per radian/s.
    pub(super) damping: f32,
    /// Largest correction in N·m. Harder forces than this roll the machine over.
    pub(super) limit: f32,
    /// N·m from leaning fully into a turn.
    pub(super) lean: f32,
    /// N·m of yaw that catches a skid, per radian beyond a normal slip angle.
    pub(super) catch: f32,
}

/// How the machine copes with slick and loose ground. Grips are shares of the grip on firm ground.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cover {
    pub(super) slick_side: f32,
    pub(super) slick_belt: f32,
    pub(super) loose_side: f32,
    /// Side grip of the steered runners. They wash out in loose ground where the belt holds.
    pub(super) loose_steer: f32,
    pub(super) loose_belt: f32,
    /// Roll in radians that a full lean reaches in deep loose ground, where the inner side sinks.
    pub(super) lean: f32,
    /// How sharply the tilted machine carves. 1 is the turn that balances the tilt.
    pub(super) carve: f32,
    /// Deepest the runners sink at rest, in metres. The hull carries the rest.
    pub(super) max_sink: f32,
    /// Speed in m/s that halves the sinking, because the machine starts to plane.
    pub(super) plane_speed: f32,
    /// Resistance per runner in N per metre of sinking, and the speed in m/s that doubles it.
    pub(super) plow: f32,
    pub(super) plow_speed: f32,
    /// Extra sinking in metres for each m/s the belt spins, while it still moves forward.
    pub(super) churn: f32,
    /// Deepest a spinning belt can dig, in metres. The hull rests on the snow before that.
    pub(super) max_dig: f32,
    /// Metres per second of digging for each m/s the belt spins while the machine stands.
    pub(super) dig: f32,
}

impl Vehicle {
    /// Position of every runner at ground level, and whether the belt is there.
    pub fn runner_points(&self) -> impl Iterator<Item = (Vec3, bool)> + '_ {
        self.runners
            .iter()
            .map(|r| (Vec3::new(r.at.x, 0., r.at.y), r.kind == RunnerKind::Driven))
    }

    /// The engine's greatest output in watts.
    pub fn power(&self) -> f32 {
        self.belt.power
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let vehicle: Self = game_core::read_ron(path)?;
        vehicle.validate().map_err(|e| format!("{path}: {e}"))?;
        Ok(vehicle)
    }

    fn validate(&self) -> Result<(), String> {
        let within = |name: &str, value: f32, min: f32, max: f32| {
            (min..=max)
                .contains(&value)
                .then_some(())
                .ok_or(format!("{name} must be in {min}..={max}"))
        };
        within("mass", self.mass, 20., 5000.)?;
        within("air_drag", self.air_drag, 0., 20.)?;
        within("inertia", self.inertia.min_element(), 1., 50_000.)?;
        within("inertia", self.inertia.max_element(), 1., 50_000.)?;
        let center = self.center_of_mass.abs().max_element();
        within("center_of_mass", center, 0., 5.)?;
        let count = |kind| self.runners.iter().filter(|r| r.kind == kind).count();
        if self.hull.is_empty()
            || count(RunnerKind::Driven) == 0
            || count(RunnerKind::Steered) == 0
            || self.runners.len() > 16
        {
            return Err("needs a hull and 2 to 16 runners, both Steered and Driven".into());
        }
        for (size, at) in &self.hull {
            within("hull size", size.min_element(), 0.01, 10.)?;
            within("hull size", size.max_element(), 0.01, 10.)?;
            within("hull center", at.abs().max_element(), 0., 10.)?;
        }
        for r in &self.runners {
            within("runner at", r.at.abs().max_element(), 0., 10.)?;
            // A stiffer spring or damper than this would overshoot in one step.
            within("spring", r.spring, 100., self.mass * 150.)?;
            within("damping", r.damping, 0., self.mass * 6.)?;
            within("travel", r.travel, 0.05, 1.)?;
            within("sag", r.sag, 0., r.travel)?;
            within("side_grip", r.side_grip, 0., 3.)?;
            within("glide", r.glide, 0., 1.)?;
        }
        let b = &self.belt;
        for (name, value, max) in [
            ("belt top_speed", b.top_speed, 100.),
            ("belt reverse_speed", b.reverse_speed, 100.),
            ("belt force", b.force, 100_000.),
            ("belt power", b.power, 1e6),
            ("belt mass", b.mass, 1000.),
        ] {
            within(name, value, 0.1, max)?;
        }
        within("belt grip", b.grip, 0., 3.)?;
        within("belt coast", b.coast, 0., 100_000.)?;
        within("belt brake", b.brake, 0., 100_000.)?;
        within("belt spin", b.spin, 0.5, 100.)?;
        within("belt spin_share", b.spin_share, 0., 10.)?;
        within("belt spin_side", b.spin_side, 0., 1.)?;
        let c = &self.cover;
        for share in [
            c.slick_side,
            c.slick_belt,
            c.loose_side,
            c.loose_steer,
            c.loose_belt,
        ] {
            within("cover grip", share, 0., 1.)?;
        }
        within("cover lean", c.lean, 0., 0.8)?;
        within("cover carve", c.carve, 0., 5.)?;
        within("cover max_sink", c.max_sink, 0.01, MOUNT - 0.1)?;
        within("cover plane_speed", c.plane_speed, 0.1, 100.)?;
        within("cover plow", c.plow, 0., 20_000.)?;
        within("cover plow_speed", c.plow_speed, 0.5, 1000.)?;
        within("cover max_dig", c.max_dig, c.max_sink, MOUNT - 0.05)?;
        within("cover churn", c.churn, 0., 1.)?;
        within("cover dig", c.dig, 0., 1.)?;
        let help = &self.balance;
        for value in [
            help.strength,
            help.damping,
            help.limit,
            help.lean,
            help.catch,
        ] {
            within("balance", value, 0., 100_000.)?;
        }
        Ok(())
    }

    pub(super) fn collider(&self) -> Collider {
        let boxes = self.hull.iter();
        Collider::compound(
            boxes
                .map(|(size, at)| {
                    (
                        *at,
                        Quat::IDENTITY,
                        Collider::cuboid(size.x, size.y, size.z),
                    )
                })
                .collect(),
        )
    }
}
