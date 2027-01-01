//! Game rules. No input devices, renderer, or network transport.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Item = u16;
pub const WOOD: Item = 1;
pub const PACK: u32 = 12000;
pub const CHEST: u32 = 60000;
const SLOTS: usize = 12;
pub const PILE: Vec3 = Vec3::new(1.5, 0., -5.);
pub const LOCKER: Vec3 = Vec3::new(5., 0., -4.);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id: Item,
    pub name: String,
    pub grams: u32,
    pub stack: u16,
}
#[derive(Resource)]
pub struct Catalog(pub BTreeMap<Item, Definition>);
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
                || defs.insert(id, row).is_some()
            {
                return Err(format!("{path}: duplicate or invalid item {id}"));
            }
        }
        let catalog = Self(defs);
        if !catalog.0.contains_key(&WOOD) || !Camp::default().valid(&catalog) {
            return Err(format!("{path}: invalid starting supplies"));
        }
        Ok(catalog)
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bag(pub BTreeMap<Item, u16>);
impl Bag {
    pub fn grams(&self, defs: &Catalog) -> u64 {
        self.0
            .iter()
            .map(|(id, n)| u64::from(defs.0[id].grams) * u64::from(*n))
            .sum()
    }
    fn valid(&self, defs: &Catalog, limit: u32) -> bool {
        self.0.len() <= SLOTS
            && self
                .0
                .iter()
                .all(|(id, n)| *n > 0 && defs.0.get(id).is_some_and(|d| *n <= d.stack))
            && self.grams(defs) <= u64::from(limit)
    }
    pub fn add_one(&mut self, defs: &Catalog, limit: u32, id: Item) -> bool {
        let Some(d) = defs.0.get(&id) else {
            return false;
        };
        if self.0.get(&id).copied().unwrap_or(0) >= d.stack
            || (self.0.len() >= SLOTS && !self.0.contains_key(&id))
            || self.grams(defs) + u64::from(d.grams) > u64::from(limit)
        {
            return false;
        }
        *self.0.entry(id).or_default() += 1;
        true
    }
    fn transfer(&mut self, to: &mut Bag, defs: &Catalog, limit: u32, id: Item) -> bool {
        let Some(n) = self.0.get_mut(&id) else {
            return false;
        };
        if *n == 0 || !to.add_one(defs, limit, id) {
            return false;
        }
        *n -= 1;
        if *n == 0 {
            self.0.remove(&id);
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Wood,
    Chest,
}
pub fn target(pos: Vec3) -> Option<Target> {
    if pos.distance(PILE) <= 2.35 {
        Some(Target::Wood)
    } else if pos.distance(LOCKER) <= 2.35 {
        Some(Target::Chest)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    Gather,
    Store(Item),
    Take(Item),
}
impl Action {
    pub fn request(self, seq: u32) -> u64 {
        let op = match self {
            Self::Gather => 1,
            Self::Store(id) => 2 | (u64::from(id) << 8),
            Self::Take(id) => 3 | (u64::from(id) << 8),
        };
        (u64::from(seq) << 32) | op
    }
}

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Member {
    pub pack: Bag,
    pub ack: u32,
    pub success: bool,
}
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Camp {
    pub logs: u8,
    pub chest: Bag,
    pub members: BTreeMap<u64, Member>,
}
impl Default for Camp {
    fn default() -> Self {
        Self {
            logs: 12,
            chest: Bag(BTreeMap::from([(2, 1), (3, 1), (4, 5)])),
            members: BTreeMap::new(),
        }
    }
}
impl Camp {
    pub fn valid(&self, defs: &Catalog) -> bool {
        self.logs <= 12
            && self.chest.valid(defs, CHEST)
            && self.members.len() <= game_network::CAPACITY
            && self.members.values().all(|m| m.pack.valid(defs, PACK))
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
        let id = (request >> 8) as Item;
        m.success = match (target(at), request as u32) {
            (Some(Target::Wood), 1) if self.logs > 0 && m.pack.add_one(defs, PACK, WOOD) => {
                self.logs -= 1;
                true
            }
            (Some(Target::Chest), op) if op == 2 | (u32::from(id) << 8) => {
                m.pack.transfer(&mut self.chest, defs, CHEST, id)
            }
            (Some(Target::Chest), op) if op == 3 | (u32::from(id) << 8) => {
                self.chest.transfer(&mut m.pack, defs, PACK, id)
            }
            _ => false,
        };
        m.success
    }
}
