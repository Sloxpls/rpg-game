//! Persistent identities stay on the host. Session numbers only appear on the wire.
use super::{camp, items::*, upkeep::Sled, world::*};
use bevy::prelude::Resource;
use game_network::HOST_ID;
use game_storage::{OnDamage, Reject, SaveFile, SaveLock};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const VERSION: u8 = 6;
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
    /// Each player's kronor.
    #[serde(default)]
    purses: BTreeMap<String, u32>,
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
        })
    }
    fn valid(&self, defs: &Catalog) -> bool {
        let known = |id: &String| {
            id == OWNER || (id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        self.version == VERSION
            && self.logs <= camp::LOGS
            && self.chest.valid(defs, CHEST)
            && self
                .packs
                .iter()
                .all(|(id, b)| known(id) && b.valid(defs, PACK))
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
            if matches!(world.version, 4 | 5) {
                // Nobody had money before version 5, and packs held less before version 6.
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
        store.purses = world.purses;
        Ok((
            store,
            WorldState {
                sleds: BTreeMap::new(),
                holes: vec![],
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
        self.sleds = self.garage(state);
        state.sleds.retain(|id, _| owners.contains_key(id));
        for (&id, owner) in &owners {
            if self.owners.get(&id) != Some(owner) {
                let saved = self.keys.get(owner).and_then(|key| self.sleds.get(key));
                state.sleds.insert(id, saved.copied().unwrap_or(new));
            }
        }
        self.owners = owners;
        true
    }

    /// Everyone's own machine as it is now. After a rejoin the newest one counts.
    fn garage(&self, state: &WorldState) -> BTreeMap<String, Sled> {
        let mut sleds = self.sleds.clone();
        let mut owned: Vec<_> = self.owners.iter().collect();
        owned.sort_by_key(|(_, owner)| **owner);
        for (id, owner) in owned {
            if let (Some(key), Some(sled)) = (self.keys.get(owner), state.sleds.get(id)) {
                sleds.insert(key.clone(), *sled);
            }
        }
        sleds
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
        let world = World {
            version: VERSION,
            seed: state.seed,
            next: state.next,
            logs: state.logs,
            chest: state.chest.clone(),
            packs,
            sleds: self.garage(state),
            purses,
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
mod tests {
    use super::*;
    use crate::gear::{action::Action, camp::SPARES, places::*, session};
    use std::fs;
    fn defs() -> Catalog {
        Catalog::load("../../content/items.ron").unwrap()
    }
    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "v014-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn old_solo_save_migrates_once_and_survives_corruption() {
        let dir = folder("legacy");
        let path = dir.join("solo.ron");
        let legacy = dir.join("old.ron");
        let raw = "(version:1,pack:({2:1,3:1,4:5}),chest:({1:8}),logs:4)";
        fs::write(&legacy, raw).unwrap();
        let defs = defs();
        let (mut store, mut state) = Store::open(&path, Some(&legacy), &defs).unwrap();
        assert!(Store::open(&path, None, &defs).is_err());
        store.reconcile(&mut state, vec![]);
        assert_eq!(state.members[&HOST_ID].pack.0.len(), 7);
        // Eight logs, and the spares that every older world gets.
        assert_eq!(state.chest.grams(), 12000 + 14700);
        assert_eq!(state.logs, 4);
        store.flush(&state, &defs).unwrap();
        assert!(state.carry(&defs, HOST_ID, PILE, Action::Gather.request(1)));
        store.dirty = true;
        store.flush(&state, &defs).unwrap();
        drop(store);
        assert_eq!(fs::read_to_string(&legacy).unwrap(), raw);
        fs::write(&path, "(version:99)").unwrap();
        assert!(Store::open(&path, None, &defs).is_err());
        fs::write(&path, "partial").unwrap();
        let (mut recovered, mut state) = Store::open(&path, None, &defs).unwrap();
        assert!(recovered.recovered);
        assert_eq!(state.logs, 4);
        recovered.reconcile(&mut state, vec![]);
        recovered.flush(&state, &defs).unwrap();
        assert_eq!(
            fs::read_to_string(path.with_extension("ron.damaged")).unwrap(),
            "partial"
        );
        drop(recovered);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn version_two_arranges_once_and_retains_moved_slots() {
        let dir = folder("slots");
        let path = dir.join("old.ron");
        let defs = defs();
        fs::write(&path,r#"(version:2,seed:123,next:4,logs:4,chest:({}),packs:{"owner":({1:(kind:2,grams:4800,condition:88),2:(kind:5,grams:325,condition:100),3:(kind:4,grams:15,condition:100)})})"#).unwrap();
        let (mut store, mut c) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut c, vec![]);
        assert_eq!(c.members[&HOST_ID].pack.0[&2].slot, 9);
        assert!(c.carry(&defs, HOST_ID, PILE, Action::Move(1, 8, false).request(1)));
        assert!(!c.carry(&defs, HOST_ID, PILE, Action::Move(1, 36, false).request(2)));
        store.dirty = true;
        store.flush(&c, &defs).unwrap();
        drop(store);
        let (mut store, mut c) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut c, vec![]);
        let pack = &c.members[&HOST_ID].pack.0;
        assert_eq!(
            (pack[&1].slot, pack[&1].condition, pack[&2].grams),
            (8, 88, 325)
        );
        // The spares came once, not again with the second load.
        assert_eq!(c.chest.0.len(), SPARES.len());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn reconnect_with_new_slot_restores_exact_item_and_seed() {
        let dir = folder("host");
        let path = dir.join("host.ron");
        let defs = defs();
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let (mut store, mut state) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut state, vec![(2, a.clone())]);
        state.seed = 121212;
        let catch = Instance {
            kind: 5,
            grams: 723,
            condition: 83,
            slot: 9,
        };
        state.chest.0.insert(15, Instance { slot: 12, ..catch });
        state.next = 16;
        assert!(state.carry(&defs, 2, LOCKER, Action::Take(15).request(1)));
        store.reconcile(&mut state, vec![(3, b.clone())]);
        assert!(state.members[&3].pack.0.is_empty());
        store.flush(&state, &defs).unwrap();
        drop(store);
        let (mut store, mut state) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut state, vec![(2, b), (8, a)]);
        assert_eq!(state.seed, 121212);
        assert!(state.members[&2].pack.0.is_empty());
        assert_eq!(state.members[&8].pack.0[&15], catch);
        assert_eq!(state.members[&8].pack.grams(), 723);
        assert_eq!(state.members[&8].ack, 0);
        let wire = session::encode(&state);
        assert_eq!(session::decode(&wire, &defs).unwrap(), state);
        state.chest.0.insert(15, catch);
        assert!(!state.valid(&defs));
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
}
