//! The shared state of a world. The host changes it, saves it and sends it to every guest.
//! Each module adds its own rules to `WorldState`.
use super::{
    camp,
    fishing::{self, Hole, Line},
    items::*,
    shop,
    upkeep::Sled,
};
use bevy::prelude::*;
use game_app::avatar::Outfit;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Member {
    pub pack: Bag,
    pub ack: u32,
    pub success: bool,
    /// Kronor.
    #[serde(default)]
    pub money: u32,
    #[serde(default)]
    pub line: Line,
    /// The village whose giant comes for the jig.
    #[serde(default)]
    pub giant: Option<[i32; 2]>,
    /// Session appearance. Each player's preference is stored on their own computer.
    #[serde(default)]
    pub outfit: Outfit,
}
impl Member {
    /// Take a request once. It has failed until its module says otherwise.
    pub fn accept(&mut self, request: u64) -> bool {
        let seq = (request >> 32) as u32;
        if seq <= self.ack {
            return false;
        }
        self.ack = seq;
        self.success = false;
        true
    }
}

/// The order of the fields is part of the message that guests read.
#[derive(Resource, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct WorldState {
    #[serde(default)]
    pub ground_fish: BTreeMap<Serial, super::catch::Dropped>,
    #[serde(default)]
    pub holes: Vec<Hole>,
    pub seed: u32,
    pub next: Serial,
    pub logs: u8,
    pub chest: Bag,
    pub members: BTreeMap<u64, Member>,
    /// Machines by their number in the session.
    #[serde(default)]
    pub sleds: BTreeMap<u8, Sled>,
    #[serde(default)]
    pub garages: BTreeMap<u8, super::dealer::Slot>,
    #[serde(default)]
    pub tales: super::rumour::Tales,
}
impl WorldState {
    pub fn fresh(defs: &Catalog) -> Self {
        let (chest, next) = camp::supplies(defs);
        Self {
            sleds: BTreeMap::new(),
            garages: BTreeMap::new(),
            tales: BTreeMap::new(),
            holes: vec![],
            ground_fish: BTreeMap::new(),
            seed: crate::wilds::DEFAULT_SEED,
            next,
            logs: camp::LOGS,
            chest,
            members: BTreeMap::new(),
        }
    }
    pub fn valid(&self, defs: &Catalog) -> bool {
        fishing::valid(self, defs)
            && self.valid_drops(defs)
            && super::rumour::valid(&self.tales, defs)
            && self.logs <= camp::LOGS
            && self.sleds.len() <= game_network::CAPACITY
            && self.sleds.values().all(Sled::valid)
            && self
                .garages
                .iter()
                .all(|(id, slot)| self.sleds.contains_key(id) && slot.fleet.valid())
            && unique(
                std::iter::once(&self.chest).chain(self.members.values().map(|m| &m.pack)),
                self.next,
            )
            && self.chest.valid(defs, CHEST)
            && self.members.len() <= game_network::CAPACITY
            && self
                .members
                .values()
                .all(|m| m.pack.valid(defs, PACK) && m.money <= shop::PURSE)
    }
}

impl Member {
    pub(super) fn check_hand(&mut self) {
        if let Line::Holding(id) = self.line
            && !self.pack.0.contains_key(&id)
        {
            self.line = Line::Idle;
        }
    }
}
