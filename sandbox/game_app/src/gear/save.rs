//! Persistent identities stay on the host. Session numbers only appear on the wire.
use super::{
    camp,
    dealer::{Fleet, Slot},
    items::*,
    upkeep::Sled,
    world::*,
};
use bevy::prelude::Resource;
use game_network::HOST_ID;
use game_storage::{OnDamage, Reject, SaveFile, SaveLock};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const VERSION: u8 = 9;
const OWNER: &str = "owner";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct World {
    version: u8,
    seed: u32,
    next: Serial,
    logs: u8,
    chest: Bag,
    packs: BTreeMap<String, Bag>,
    /// Each player's own machine.
    #[serde(default)]
    sleds: BTreeMap<String, Sled>,
    #[serde(default)]
    fleets: BTreeMap<String, Fleet>,
    /// Each player's kronor.
    #[serde(default)]
    purses: BTreeMap<String, u32>,
    /// Rumours by village.
    #[serde(default)]
    tales: super::rumour::Tales,
}
#[derive(Deserialize)]
struct OldBag(BTreeMap<Item, u16>);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Legacy {
    version: u8,
    logs: u8,
    pack: OldBag,
    chest: OldBag,
}

impl World {
    fn migrate(raw: &str, defs: &Catalog) -> Result<Self, String> {
        let old: Legacy = ron::from_str(raw).map_err(|e| e.to_string())?;
        if old.version != 1 {
            return Err("Unsupported equipment version".into());
        }
        let mut next = 1;
        let mut convert = |old: OldBag| -> Result<Bag, String> {
            let mut bag = Bag::default();
            for (kind, n) in old.0 {
                let def = defs.0.get(&kind).ok_or("Unknown legacy item")?;
                if !(1..=99).contains(&n) {
                    return Err("Invalid legacy count".into());
                }
                for _ in 0..n {
                    bag.0.insert(next, Instance::new(kind, def.grams));
                    next += 1;
                }
            }
            bag.arrange(defs, PACK)?;
            Ok(bag)
        };
        let pack = convert(old.pack)?;
        let mut chest = convert(old.chest)?;
        camp::supply(&mut chest, &mut next, defs);
        Ok(Self {
            version: VERSION,
            seed: crate::wilds::DEFAULT_SEED,
            next,
            logs: old.logs,
            chest,
            packs: BTreeMap::from([(OWNER.into(), pack)]),
            sleds: BTreeMap::new(),
            purses: BTreeMap::new(),
            fleets: BTreeMap::new(),
            tales: BTreeMap::new(),
        })
    }
    fn valid(&self, defs: &Catalog) -> bool {
        let known = |id: &String| {
            id == OWNER || (id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        self.version == VERSION
            && self.logs <= camp::LOGS
            && super::rumour::valid(&self.tales, defs)
            && self.chest.valid(defs, CHEST)
            && self
                .packs
                .iter()
                .all(|(id, b)| known(id) && b.valid(defs, PACK))
            && self
                .fleets
                .iter()
                .all(|(key, f)| self.sleds.contains_key(key) && f.valid())
            && self.sleds.iter().all(|(id, s)| known(id) && s.valid())
            && self
                .purses
                .iter()
                .all(|(id, money)| known(id) && *money <= super::shop::PURSE)
            && unique(
                std::iter::once(&self.chest).chain(self.packs.values()),
                self.next,
            )
    }
}

#[derive(Resource)]
pub(crate) struct SaveFolder(pub PathBuf);
/// The open world save, for features that keep their own file beside it. Missing on a guest and
/// when nothing may be saved.
#[derive(Resource)]
pub(crate) struct WorldFile {
    pub path: PathBuf,
    /// The world started now, so files left beside it belong to an earlier one.
    pub fresh: bool,
}

#[derive(Default)]
pub(super) struct Store {
    file: Option<SaveFile>,
    lock: Option<SaveLock>,
    offline: BTreeMap<String, Bag>,
    online: BTreeMap<u64, String>,
    /// Everyone seen in this session, and the owner of each machine in it.
    keys: BTreeMap<u64, String>,
    owners: BTreeMap<u8, u64>,
    sleds: BTreeMap<String, Sled>,
    fleets: BTreeMap<String, Fleet>,
    /// Money of players who are away.
    purses: BTreeMap<String, u32>,
    pub recovered: bool,
    /// There was no earlier world to open.
    pub fresh: bool,
    pub dirty: bool,
    /// Machines have worn a little. That can wait for the next regular save.
    pub worn: bool,
}

impl Store {
    pub fn open(
        path: &Path,
        legacy: Option<&Path>,
        defs: &Catalog,
    ) -> Result<(Self, WorldState), String> {
        let lock = SaveLock::acquire(path)?;
        let file = SaveFile::new(path, OnDamage::Refuse);
        let parse = |raw: &str| -> Result<World, String> {
            let mut world: World = ron::from_str(raw).map_err(|e| e.to_string())?;
            if world.version < 8 {
                // Fuel cans weighed the same full and empty.
                world.chest.weigh(defs);
                world.packs.values_mut().for_each(|bag| bag.weigh(defs));
            }
            if world.version == 2 {
                world.chest.arrange(defs, CHEST)?;
                for bag in world.packs.values_mut() {
                    bag.arrange(defs, PACK)?;
                }
                world.version = 3;
            }
            if world.version == 3 {
                camp::supply(&mut world.chest, &mut world.next, defs);
                world.version = 4;
            }
            if matches!(world.version, 4..=8) {
                // Nobody had money before version 5, packs held less before version 6 and
                // nobody told rumours before version 9.
                world.version = VERSION;
            }
            if !world.valid(defs) {
                return Err("Invalid world data".into());
            }
            Ok(world)
        };
        let loaded = file.load(|raw| {
            #[derive(Deserialize)]
            struct Header {
                version: u8,
            }
            let raw = str::from_utf8(raw).map_err(|e| Reject::Damaged(e.to_string()))?;
            if ron::from_str::<Header>(raw).is_ok_and(|h| !matches!(h.version, 2..=VERSION)) {
                return Err(Reject::Unsupported("Unsupported world version".into()));
            }
            parse(raw).map_err(Reject::Damaged)
        })?;
        let mut store = Self {
            file: Some(file),
            lock: Some(lock),
            recovered: !loaded.aside.is_empty(),
            dirty: loaded.from_backup || loaded.value.is_none(),
            ..Default::default()
        };
        let old = || -> Result<Option<World>, String> {
            let raw = legacy.map(game_storage::read).transpose();
            let Some(raw) = raw.map_err(|e| e.to_string())?.flatten() else {
                return Ok(None);
            };
            let raw = String::from_utf8(raw).map_err(|e| e.to_string())?;
            World::migrate(&raw, defs).map(Some)
        };
        let world = match loaded.value {
            Some(world) => Some(world),
            None => old()?,
        };
        let Some(world) = world else {
            store.fresh = true;
            return Ok((store, WorldState::fresh(defs)));
        };
        if !world.valid(defs) {
            return Err("Invalid world save".into());
        }
        store.offline = world.packs;
        store.sleds = world.sleds;
        store.fleets = world.fleets;
        store.purses = world.purses;
        Ok((
            store,
            WorldState {
                sleds: BTreeMap::new(),
                garages: BTreeMap::new(),
                tales: world.tales,
                holes: vec![],
                ground_fish: BTreeMap::new(),
                logs: world.logs,
                seed: world.seed,
                next: world.next,
                chest: world.chest,
                members: BTreeMap::new(),
            },
        ))
    }

    pub fn reconcile(&mut self, state: &mut WorldState, peers: Vec<(u64, String)>) -> bool {
        let mut roster = BTreeMap::from([(HOST_ID, OWNER.to_string())]);
        roster.extend(peers);
        if self.online == roster {
            return false;
        }
        // Detach first. The same identity can reconnect under a new number within one frame.
        for (id, key) in &self.online {
            if roster.get(id) != Some(key)
                && let Some(m) = state.members.remove(id)
            {
                self.offline.insert(key.clone(), m.pack);
                self.purses.insert(key.clone(), m.money);
            }
        }
        for (&id, key) in &roster {
            state.members.entry(id).or_insert_with(|| Member {
                pack: self.offline.remove(key).unwrap_or_default(),
                money: self.purses.remove(key).unwrap_or_default(),
                ..Default::default()
            });
        }
        self.keys.extend(roster.clone());
        self.online = roster;
        true
    }

    /// Give every machine the values its owner left it with, or those of a new one.
    pub fn park(&mut self, state: &mut WorldState, owners: BTreeMap<u8, u64>, new: Sled) -> bool {
        if self.owners == owners {
            return false;
        }
        (self.sleds, self.fleets) = self.garage(state);
        state.garages.retain(|id, _| owners.contains_key(id));
        state.sleds.retain(|id, _| owners.contains_key(id));
        for (&id, owner) in &owners {
            if self.owners.get(&id) != Some(owner) {
                let saved = self.keys.get(owner).and_then(|key| self.sleds.get(key));
                state.sleds.insert(id, saved.copied().unwrap_or(new));
                let fleet = self
                    .keys
                    .get(owner)
                    .and_then(|key| self.fleets.get(key))
                    .cloned()
                    .unwrap_or_default();
                state.garages.insert(
                    id,
                    Slot {
                        owner: *owner,
                        fleet,
                        trial: None,
                    },
                );
            }
        }
        self.owners = owners;
        true
    }

    /// Everyone's own machine as it is now. After a rejoin the newest one counts.
    fn garage(&self, state: &WorldState) -> (BTreeMap<String, Sled>, BTreeMap<String, Fleet>) {
        let mut fleets = self.fleets.clone();
        let mut sleds = self.sleds.clone();
        let mut owned: Vec<_> = self.owners.iter().collect();
        owned.sort_by_key(|(_, owner)| **owner);
        for (id, owner) in owned {
            if let (Some(key), Some(sled)) = (self.keys.get(owner), state.sleds.get(id)) {
                sleds.insert(key.clone(), *sled);
                if let Some(slot) = state.garages.get(id) {
                    fleets.insert(key.clone(), slot.fleet.clone());
                }
            }
        }
        (sleds, fleets)
    }

    pub fn flush(&mut self, state: &WorldState, defs: &Catalog) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if !self.dirty {
            return Ok(());
        }
        debug_assert!(self.lock.is_some());
        let mut packs = self.offline.clone();
        let mut purses = self.purses.clone();
        for (id, m) in &state.members {
            let key = self.online.get(id).ok_or("Unbound player")?;
            if packs.insert(key.clone(), m.pack.clone()).is_some() {
                return Err("Duplicate player".into());
            }
            purses.insert(key.clone(), m.money);
        }
        let (sleds, fleets) = self.garage(state);
        let world = World {
            version: VERSION,
            seed: state.seed,
            next: state.next,
            logs: state.logs,
            chest: state.chest.clone(),
            packs,
            sleds,
            fleets,
            purses,
            tales: state.tales.clone(),
        };
        if !world.valid(defs) {
            return Err("Invalid world state".into());
        }
        let raw = ron::to_string(&world).map_err(|e| e.to_string())?;
        file.write(raw.as_bytes()).map_err(|e| e.to_string())?;
        self.recovered = false;
        self.dirty = false;
        self.worn = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
