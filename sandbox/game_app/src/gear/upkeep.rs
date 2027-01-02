//! Fuel, drive belt and damage of snowmobiles. The driver's computer measures the use, because
//! it simulates the machine. The host keeps the values, saves them and decides about repairs.
use super::{action::*, items::*, places::*, world::*};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

mod meters;
pub(super) mod view;
pub(crate) use meters::Meters;
#[cfg(feature = "debug-tools")]
pub(crate) use meters::request_mounted_service;
pub(super) use meters::{Garage, measure};

pub const CAN: Item = 6;
pub const BELT: Item = 7;
pub const KIT: Item = 8;
/// Belt and body are stored in hundredths of a percent.
pub const WHOLE: u32 = 10_000;
/// Millilitres in one percent of a fuel can.
const CAN_PART: u32 = 50;
/// A field repair restores half of the body.
const KIT_REPAIRS: u32 = WHOLE / 2;
/// Spares are kept while the part they replace is in better shape than this.
const GOOD: u32 = WHOLE * 9 / 10;
/// A single report can never claim more than this. Fuel and belt last far longer in practice.
const MOST: Sled = Sled {
    fuel: 200,
    belt: 500,
    body: WHOLE,
};
/// How close a player must be to a machine, in metres.
const REACH: f32 = 2.5;

#[derive(Resource, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub tank: u32,
    idle: f32,
    full: f32,
    engine: f32,
    pace: f32,
    belt_minutes: f32,
    spin_wear: f32,
    knock: f32,
    harm: f32,
    weak: f32,
    limp: f32,
    worn: f32,
    slack: f32,
    scratch: u32,
    wreck: u32,
}

impl Tuning {
    pub fn load(path: &str) -> Result<Self, String> {
        let tuning: Self = game_core::read_ron(path)?;
        tuning.validate().map_err(|e| format!("{path}: {e}"))?;
        Ok(tuning)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value, min, max) in [
            ("tank", self.tank as f32, 100., 100_000.),
            ("idle", self.idle, 0., 10_000.),
            ("full", self.full, self.idle.max(0.), 10_000.),
            ("engine", self.engine, 1., 1000.),
            ("pace", self.pace, 1., 100.),
            ("belt_minutes", self.belt_minutes, 1., 10_000.),
            ("spin_wear", self.spin_wear, 0., 10.),
            ("knock", self.knock, 1., 100.),
            ("harm", self.harm, 0., 100.),
            ("weak", self.weak, 1., 100.),
            ("limp", self.limp, 0., 1.),
            ("wreck", self.wreck as f32, self.scratch as f32, 100_000.),
            ("worn", self.worn, 1., 100.),
            ("slack", self.slack, 0., 1.),
        ] {
            if !(min..=max).contains(&value) {
                return Err(format!("{name} must be in {min}..={max}"));
            }
        }
        Ok(())
    }

    pub fn new_sled(&self) -> Sled {
        Sled {
            fuel: self.tank,
            belt: WHOLE,
            body: WHOLE,
        }
    }

    /// How much more fuel an engine of this many watts uses than the one that `full` describes.
    /// Strong engines rarely work at their limit, so the use grows slower than the power.
    fn thirst(&self, power: f32) -> f32 {
        (power / (self.engine * 1000.)).sqrt()
    }

    /// Fuel, belt and body used up in a moment of driving.
    fn usage(
        &self,
        thirst: f32,
        throttle: f32,
        belt_speed: f32,
        slip: f32,
        knock: f32,
        dt: f32,
    ) -> [f32; 3] {
        let load = throttle.abs().min(1.);
        // Most of the fuel follows the engine's work, some just its throttle.
        let work = load * (0.4 + 0.6 * belt_speed.abs() / self.pace);
        let fuel = thirst * (self.idle + (self.full - self.idle) * work) * dt / 60.;
        let belt = load * (1. + slip.abs() * self.spin_wear) * dt / (self.belt_minutes * 60.);
        let body = (knock - self.knock).max(0.) * self.harm / 100.;
        [fuel, belt * WHOLE as f32, body * WHOLE as f32]
    }

    /// What a workshop asks for putting belt and engine right. Nothing when both are whole.
    fn price(&self, sled: &Sled) -> Option<u32> {
        let missing = (WHOLE - sled.belt.min(WHOLE)) + (WHOLE - sled.body.min(WHOLE));
        (missing > 0).then(|| self.scratch + (self.wreck - self.scratch) * missing / (2 * WHOLE))
    }

    /// Share of the engine's pull that is missing.
    fn weakness(&self, left: [f32; 3]) -> f32 {
        if left[0] <= 0. || left[1] <= 0. {
            return 1.;
        }
        // Full pull above `from` percent, and the share `least` with nothing left.
        let pull = |left: f32, from: f32, least: f32| {
            least + (1. - least) * (left / WHOLE as f32 * 100. / from).clamp(0., 1.)
        };
        let belt = pull(left[1], self.worn, self.slack);
        let engine = pull(left[2], self.weak, self.limp);
        // The weakest link decides, so a tired machine always limps home.
        1. - belt.min(engine)
    }
}

impl Default for Tuning {
    fn default() -> Self {
        ron::from_str(include_str!("../../../../config/upkeep.ron")).expect("shipped settings")
    }
}

/// What is left of a machine: millilitres of fuel, belt and body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sled {
    pub fuel: u32,
    pub belt: u32,
    pub body: u32,
}

impl Sled {
    pub fn valid(&self) -> bool {
        self.fuel <= 100_000 && self.belt <= WHOLE && self.body <= WHOLE
    }

    fn parts(&self) -> [f32; 3] {
        [self.fuel as f32, self.belt as f32, self.body as f32]
    }

    fn wear(&mut self, used: Sled) {
        self.fuel = self.fuel.saturating_sub(used.fuel.min(MOST.fuel));
        self.belt = self.belt.saturating_sub(used.belt.min(MOST.belt));
        self.body = self.body.saturating_sub(used.body.min(MOST.body));
    }

    fn restore_condition(&mut self) {
        self.belt = WHOLE;
        self.body = WHOLE;
    }

    /// Use one carried item on this machine. Returns what remains of the item's condition.
    fn apply(&mut self, unit: Instance, tank: u32) -> Option<u8> {
        match unit.kind {
            CAN => {
                let poured = tank
                    .saturating_sub(self.fuel)
                    .min(u32::from(unit.condition) * CAN_PART);
                self.fuel += poured;
                // A can stays, full or empty. The camp fills it again.
                (poured > 0).then(|| unit.condition - poured.div_ceil(CAN_PART) as u8)
            }
            BELT if self.belt < GOOD && unit.condition > 0 => {
                self.belt = WHOLE * u32::from(unit.condition) / 100;
                Some(0)
            }
            KIT if self.body < GOOD && unit.condition > 0 => {
                self.body = (self.body + KIT_REPAIRS).min(WHOLE);
                Some(0)
            }
            _ => None,
        }
    }
}

impl WorldState {
    /// Apply upkeep on the host after selecting a reachable or currently ridden machine.
    pub fn repair(
        &mut self,
        defs: &Catalog,
        tuning: &Tuning,
        player: u64,
        at: Vec3,
        request: u64,
        machine: Option<u8>,
    ) -> bool {
        let Some(m) = self.members.get_mut(&player) else {
            return false;
        };
        if !m.accept(request) {
            return false;
        }
        if machine
            .and_then(|id| self.garages.get(&id))
            .is_some_and(|slot| slot.trial.is_some())
        {
            return false;
        }
        let sled = machine.and_then(|id| self.sleds.get_mut(&id));
        let op = request as u8;
        m.success = if mounted_service(op) {
            if cfg!(feature = "debug-tools")
                && let Some(sled) = sled
            {
                if op == REPAIR_MOUNTED {
                    sled.restore_condition();
                } else {
                    sled.fuel = tuning.tank;
                }
                true
            } else {
                false
            }
        } else if op == WORKSHOP {
            if workshop(self.seed, at)
                && let Some(sled) = sled
                && let Some(price) = tuning.price(sled)
                && m.money >= price
            {
                m.money -= price;
                sled.restore_condition();
                true
            } else {
                false
            }
        } else if op == SERVICE {
            let mut changed = false;
            if camp(at) == Some(Target::Service) {
                changed = m.pack.fill(defs, PACK, CAN);
                if let Some(sled) = sled {
                    changed |= *sled != tuning.new_sled();
                    *sled = tuning.new_sled();
                }
            }
            changed
        } else {
            let id = (request as u32) >> 8;
            let unit = m.pack.0.get(&id).copied();
            match unit
                .zip(sled)
                .map(|(u, sled)| (u, sled.apply(u, tuning.tank)))
            {
                Some((unit, Some(left))) => {
                    if unit.kind == CAN {
                        let can = m.pack.0.get_mut(&id).unwrap();
                        can.condition = left;
                        can.grams = defs.0[&CAN].weight(left);
                    } else {
                        m.pack.0.remove(&id);
                    }
                    true
                }
                _ => false,
            }
        };
        m.success
    }
}

/// Tell the player what came of a refill or a repair. `price` is what a workshop asks now.
pub(super) fn reply(m: &Member, op: u8, price: Option<u32>) -> String {
    if let (false, WORKSHOP, Some(price)) = (m.success, op, price)
        && m.money < price
    {
        return format!("Need {price} kr for repairs");
    }
    // The camp fills every can, so one that is not full was too heavy to carry.
    let short = m
        .pack
        .0
        .values()
        .any(|u| u.kind == CAN && u.condition < 100);
    match (m.success, op) {
        (true, REPAIR_MOUNTED) => "Sled repaired",
        (false, REPAIR_MOUNTED) => "Could not repair the mounted sled",
        (true, REFUEL_MOUNTED) => "Sled refuelled",
        (false, REFUEL_MOUNTED) => "Could not refuel the mounted sled",
        (true, WORKSHOP) => "Engine and belt repaired",
        (false, WORKSHOP) => "Park a damaged sled closer to the workshop",
        (true, SERVICE) if short => "Done. You cannot carry more fuel in your cans",
        (false, SERVICE) if short => "Your backpack is too heavy for more fuel",
        (true, SERVICE) => "Refuelled and repaired",
        (true, _) => "Done",
        (false, SERVICE) => "Nothing to fix. Park the sled closer",
        (false, _) => "Not needed, empty or too far from a sled",
    }
    .into()
}

/// What using the selected item does to a machine within reach.
pub(super) fn verb(kind: Item) -> Option<&'static str> {
    match kind {
        CAN => Some("Pour fuel"),
        BELT => Some("Replace drive belt"),
        KIT => Some("Repair"),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
