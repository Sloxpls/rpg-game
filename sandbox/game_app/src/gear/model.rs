//! Game rules. No input devices, renderer, or network transport.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Item = u16;
pub const WOOD: Item = 1;
pub const PACK: u32 = 12000;
pub const CHEST: u32 = 60000;
pub const SLOTS: u8 = 36;
pub const PILE: Vec3 = Vec3::new(1.5, 0., -5.);
pub const LOCKER: Vec3 = Vec3::new(5., 0., -4.);
pub const SERVICE_POINT: Vec3 = Vec3::new(-4., 0., -5.);
/// What every world starts with for long trips: fuel cans, drive belts and tool kits.
pub(super) const SPARES: [Item; 6] = [6, 6, 7, 7, 8, 8];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id: Item,
    pub name: String,
    pub grams: u32,
    pub stack: u16,
    #[serde(default)]
    pub variable_weight: bool,
    #[serde(default)]
    pub fish: Option<super::fishing::Fish>,
    /// The shop sells it at this price in kronor.
    #[serde(default)]
    pub buy: Option<u32>,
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
                || row
                    .buy
                    .is_some_and(|price| !(1..=super::shop::PURSE).contains(&price))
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
        if !(1..=8).all(|id| catalog.0.contains_key(&id)) || !Camp::fresh(&catalog).valid(&catalog)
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
    pub(super) fn valid(&self, defs: &Catalog, limit: u32) -> bool {
        let mut counts = BTreeMap::<Item, usize>::new();
        for v in self.0.values() {
            let Some(d) = defs.0.get(&v.kind) else {
                return false;
            };
            let count = counts.entry(v.kind).or_default();
            *count += 1;
            if *count > usize::from(d.stack)
                || v.grams == 0
                || v.condition > 100
                || (!d.variable_weight && v.grams != d.grams)
            {
                return false;
            }
        }
        self.slots_valid() && self.grams() <= u64::from(limit)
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
        let Some(slot) = self.free_slot(unit.kind, limit) else {
            return false;
        };
        self.0.insert(id, Instance { slot, ..unit });
        if !self.valid(defs, limit) {
            self.0.remove(&id);
            return false;
        }
        true
    }
    fn transfer(&mut self, to: &mut Bag, defs: &Catalog, limit: u32, id: Serial) -> bool {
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

/// Add the spares that fit. Saves from before they existed get them once.
pub(super) fn supply(chest: &mut Bag, next: &mut Serial, defs: &Catalog) {
    for kind in SPARES {
        if chest.insert(defs, CHEST, *next, Instance::new(kind, defs.0[&kind].grams)) {
            *next += 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Wood,
    Chest,
    Service,
    Shop,
}
pub fn target(pos: Vec3) -> Option<Target> {
    if pos.distance(PILE) <= 2.35 {
        Some(Target::Wood)
    } else if pos.distance(LOCKER) <= 2.35 {
        Some(Target::Chest)
    } else if pos.distance(SERVICE_POINT) <= 2.35 {
        Some(Target::Service)
    } else if pos.xz().distance(crate::wilds::village::SHOP) <= 3. {
        Some(Target::Shop)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    Gather,
    Move(Serial, u8, bool),
    Store(Serial),
    Take(Serial),
    Fish(super::fishing::Input),
    /// Refuel and repair at the camp.
    Service,
    /// Use a carried item on the nearest machine.
    Use(Serial),
    Buy(Item),
    Sell(Serial),
    /// Sell every fish in the backpack.
    SellAll,
}
/// Low command bytes after the 144 that move items.
pub const SERVICE: u8 = 152;
pub const USE: u8 = 153;
pub const BUY: u8 = 154;
pub const SELL: u8 = 155;
pub const SELL_ALL: u8 = 156;
impl Action {
    pub fn request(self, seq: u32) -> u64 {
        let op = match self {
            Self::Fish(input) => input as u64,
            Self::Gather => 1,
            Self::Service => u64::from(SERVICE),
            Self::Use(id) => u64::from(USE) | (u64::from(id) << 8),
            Self::Buy(kind) => u64::from(BUY) | (u64::from(kind) << 8),
            Self::Sell(id) => u64::from(SELL) | (u64::from(id) << 8),
            Self::SellAll => u64::from(SELL_ALL),
            Self::Move(id, to, chest) => {
                (u64::from(id) << 8) | (8 + u64::from(to) + if chest { 72 } else { 0 })
            }
            Self::Store(id) => 2 | (u64::from(id) << 8),
            Self::Take(id) => 3 | (u64::from(id) << 8),
        };
        (u64::from(seq) << 32) | op
    }
}

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Member {
    pub pack: Bag,
    pub ack: u32,
    pub success: bool,
    /// Kronor.
    #[serde(default)]
    pub money: u32,
    #[serde(default)]
    pub line: super::fishing::Line,
}
#[derive(Resource, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Camp {
    #[serde(default)]
    pub holes: Vec<super::fishing::Hole>,
    pub seed: u32,
    pub next: Serial,
    pub logs: u8,
    pub chest: Bag,
    pub members: BTreeMap<u64, Member>,
    /// Machines by their number in the session.
    #[serde(default)]
    pub sleds: BTreeMap<u8, super::sled::Sled>,
}
impl Camp {
    pub fn fresh(defs: &Catalog) -> Self {
        let mut chest = Bag::default();
        for id in 2..=8 {
            let kind = if id == 8 { 3 } else { id.min(4) as Item };
            let unit = Instance::new(kind, defs.0[&kind].grams);
            chest.0.insert(
                id,
                Instance {
                    slot: chest.free_slot(kind, CHEST).unwrap(),
                    ..unit
                },
            );
        }
        let mut next = 9;
        supply(&mut chest, &mut next, defs);
        Self {
            sleds: BTreeMap::new(),
            holes: vec![],
            seed: crate::wilds::DEFAULT_SEED,
            next,
            logs: 12,
            chest,
            members: BTreeMap::new(),
        }
    }
    pub fn valid(&self, defs: &Catalog) -> bool {
        super::fishing::valid(self, defs)
            && self.logs <= 12
            && self.sleds.len() <= game_network::CAPACITY
            && self.sleds.values().all(super::sled::Sled::valid)
            && unique(
                std::iter::once(&self.chest).chain(self.members.values().map(|m| &m.pack)),
                self.next,
            )
            && self.chest.valid(defs, CHEST)
            && self.members.len() <= game_network::CAPACITY
            && self
                .members
                .values()
                .all(|m| m.pack.valid(defs, PACK) && m.money <= super::shop::PURSE)
    }
    /// Only call on the host with an authenticated player's simulated position.
    pub fn apply(&mut self, defs: &Catalog, player: u64, at: Vec3, request: u64) -> bool {
        let Some(m) = self.members.get_mut(&player) else {
            return false;
        };
        let seq = (request >> 32) as u32;
        if seq == 0 || seq <= m.ack {
            return false;
        }
        m.ack = seq;
        let id = (request as u32) >> 8;
        m.success = match (target(at), request as u32) {
            (Some(Target::Wood), 1)
                if self.logs > 0
                    && m.pack.insert(
                        defs,
                        PACK,
                        self.next,
                        Instance::new(WOOD, defs.0[&WOOD].grams),
                    ) =>
            {
                self.logs -= 1;
                self.next += 1;
                true
            }
            (Some(Target::Chest), op) if op == 2 | (id << 8) => {
                m.pack.transfer(&mut self.chest, defs, CHEST, id)
            }
            (Some(Target::Chest), op) if op == 3 | (id << 8) => {
                self.chest.transfer(&mut m.pack, defs, PACK, id)
            }
            (place, op) if (8..152).contains(&(op as u8)) && at.is_finite() => {
                let code = op as u8 - 8;
                let from_chest = code >= 72;
                let to = code % 72;
                (place == Some(Target::Chest) || (!from_chest && to < SLOTS))
                    && super::slots::relocate(
                        &mut m.pack,
                        &mut self.chest,
                        defs,
                        id,
                        from_chest,
                        to,
                    )
            }
            _ => false,
        };
        m.success
    }
}
