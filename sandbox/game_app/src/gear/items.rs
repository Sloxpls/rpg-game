//! Items, their catalog and the bags that hold them. Slot rules are in `slots.rs`.
use super::{camp, fishing::Fish, shop, world::WorldState};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Item = u16;
/// What a backpack and the supply cache hold, in grams.
pub const PACK: u32 = 30000;
pub const CHEST: u32 = 60000;
pub const SLOTS: u8 = 36;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id: Item,
    pub name: String,
    pub grams: u32,
    /// A container weighs this much with nothing left in it.
    #[serde(default)]
    pub empty: Option<u32>,
    /// How many share one slot.
    pub stack: u16,
    #[serde(default)]
    pub variable_weight: bool,
    #[serde(default)]
    pub fish: Option<Fish>,
    /// The shop sells it at this price in kronor.
    #[serde(default)]
    pub buy: Option<u32>,
}
impl Definition {
    /// What one weighs in this condition. Only containers get lighter.
    pub fn weight(&self, condition: u8) -> u32 {
        let empty = self.empty.unwrap_or(self.grams);
        empty + (self.grams - empty) * u32::from(condition.min(100)) / 100
    }
}
#[derive(Resource)]
pub struct Catalog(pub BTreeMap<Item, Definition>, Bag);
impl Catalog {
    pub fn load(path: &str) -> Result<Self, String> {
        let items: Vec<Definition> = game_core::read_ron(path)?;
        let mut defs = BTreeMap::new();
        for row in items {
            let id = row.id;
            if id == 0
                || row.name.trim().is_empty()
                || !(1..=CHEST).contains(&row.grams)
                || row.stack == 0
                || (row.variable_weight && (row.stack > 1 || row.empty.is_some()))
                || row
                    .empty
                    .is_some_and(|empty| !(1..=row.grams).contains(&empty))
                || row
                    .buy
                    .is_some_and(|price| !(1..=shop::PURSE).contains(&price))
                || defs.insert(id, row).is_some()
            {
                return Err(format!("{path}: duplicate or invalid item {id}"));
            }
        }
        let mut stock = Bag::default();
        for (d, slot) in defs.values().filter(|d| d.buy.is_some()).zip(0..) {
            let unit = Instance::new(d.id, d.grams);
            stock.0.insert(d.id.into(), Instance { slot, ..unit });
        }
        if stock.0.len() > usize::from(SLOTS) {
            return Err(format!("{path}: too many goods for the shop"));
        }
        for d in defs.values() {
            if let Some(fish) = &d.fish
                && !(d.variable_weight && fish.valid())
            {
                return Err(format!("{path}: invalid fish settings for item {}", d.id));
            }
        }
        if !defs.values().any(|d| d.fish.is_some()) {
            return Err(format!("{path}: no fish"));
        }
        let catalog = Self(defs, stock);
        if !(1..=camp::SUPPLIES).all(|id| catalog.0.contains_key(&id))
            || !WorldState::fresh(&catalog).valid(&catalog)
        {
            return Err(format!("{path}: invalid starting supplies"));
        }
        Ok(catalog)
    }

    /// The shop's shelf. The serial number of an article is its item number.
    pub fn stock(&self) -> &Bag {
        &self.1
    }
}
/// Serial numbers are scoped to a world. The low command byte selects the action.
pub type Serial = u32;
pub const MAX_SERIAL: Serial = 0x00ff_ffff;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub kind: Item,
    pub grams: u32,
    pub condition: u8,
    #[serde(default = "unplaced")]
    pub slot: u8,
}
fn unplaced() -> u8 {
    u8::MAX
}
impl Instance {
    pub fn new(kind: Item, grams: u32) -> Self {
        Self {
            kind,
            grams,
            condition: 100,
            slot: unplaced(),
        }
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bag(pub BTreeMap<Serial, Instance>);
impl Bag {
    pub fn grams(&self) -> u64 {
        self.0.values().map(|v| u64::from(v.grams)).sum()
    }
    /// Make containers as heavy as their contents. Older worlds stored the full weight.
    pub(super) fn weigh(&mut self, defs: &Catalog) {
        for unit in self.0.values_mut() {
            if let Some(d) = defs.0.get(&unit.kind).filter(|d| d.empty.is_some()) {
                unit.grams = d.weight(unit.condition);
            }
        }
    }
    /// Fill every container of a kind, as far as the limit allows. Tells whether any got more.
    pub(super) fn fill(&mut self, defs: &Catalog, limit: u32, kind: Item) -> bool {
        let Some(d) = defs.0.get(&kind) else {
            return false;
        };
        let mut room = u64::from(limit).saturating_sub(self.grams());
        let mut changed = false;
        for unit in self.0.values_mut().filter(|u| u.kind == kind) {
            let more = |condition| u64::from(d.weight(condition).saturating_sub(unit.grams));
            let level = (unit.condition + 1..=100).rev().find(|&c| more(c) <= room);
            if let Some(level) = level {
                room -= more(level);
                unit.condition = level;
                unit.grams = d.weight(level);
                changed = true;
            }
        }
        changed
    }
    pub(super) fn valid(&self, defs: &Catalog, limit: u32) -> bool {
        for v in self.0.values() {
            let Some(d) = defs.0.get(&v.kind) else {
                return false;
            };
            if v.grams == 0
                || v.condition > 100
                || (!d.variable_weight && v.grams != d.weight(v.condition))
            {
                return false;
            }
        }
        self.slots_valid(defs) && self.grams() <= u64::from(limit)
    }
    pub(super) fn insert(
        &mut self,
        defs: &Catalog,
        limit: u32,
        id: Serial,
        unit: Instance,
    ) -> bool {
        if !(1..=MAX_SERIAL).contains(&id) || self.0.contains_key(&id) {
            return false;
        }
        let Some(slot) = self.free_slot(defs, unit.kind, limit) else {
            return false;
        };
        self.0.insert(id, Instance { slot, ..unit });
        if !self.valid(defs, limit) {
            self.0.remove(&id);
            return false;
        }
        true
    }
    pub(super) fn transfer(
        &mut self,
        to: &mut Bag,
        defs: &Catalog,
        limit: u32,
        id: Serial,
    ) -> bool {
        let Some(&v) = self.0.get(&id) else {
            return false;
        };
        if !to.insert(defs, limit, id, v) {
            return false;
        }
        self.0.remove(&id);
        true
    }
}

pub(super) fn unique<'a>(bags: impl Iterator<Item = &'a Bag>, next: Serial) -> bool {
    let mut ids = std::collections::BTreeSet::new();
    (1..=MAX_SERIAL + 1).contains(&next)
        && bags
            .flat_map(|b| b.0.keys())
            .all(|&id| id > 0 && id < next && ids.insert(id))
}
