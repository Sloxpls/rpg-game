//! Persistent identities stay on the host. Session numbers only appear on the wire.
use super::model::*;
use game_network::HOST_ID;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const VERSION: u8 = 3;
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
                if n == 0 || n > def.stack {
                    return Err("Invalid legacy count".into());
                }
                for _ in 0..n {
                    bag.0.insert(next, Instance::new(kind, def.grams));
                    next += 1;
                }
            }
            bag.arrange(PACK)?;
            Ok(bag)
        };
        let pack = convert(old.pack)?;
        let chest = convert(old.chest)?;
        Ok(Self {
            version: VERSION,
            seed: crate::wilds::DEFAULT_SEED,
            next,
            logs: old.logs,
            chest,
            packs: BTreeMap::from([(OWNER.into(), pack)]),
        })
    }
    fn valid(&self, defs: &Catalog) -> bool {
        self.version == VERSION
            && self.logs <= 12
            && self.chest.valid(defs, CHEST)
            && self.packs.iter().all(|(id, b)| {
                (id == OWNER || (id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())))
                    && b.valid(defs, PACK)
            })
            && unique(
                std::iter::once(&self.chest).chain(self.packs.values()),
                self.next,
            )
    }
}

#[derive(Default)]
pub(super) struct Store {
    path: Option<PathBuf>,
    lock: Option<fs::File>,
    offline: BTreeMap<String, Bag>,
    online: BTreeMap<u64, String>,
    pub recovered: bool,
    /// There was no earlier world to open.
    pub fresh: bool,
    pub dirty: bool,
}

fn read(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(raw) => Ok(Some(raw)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
impl Store {
    pub fn open(
        path: &Path,
        legacy: Option<&Path>,
        defs: &Catalog,
    ) -> Result<(Self, Camp), String> {
        let parent = path.parent().ok_or("Missing save folder")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock().map_err(|_| "World is already open")?;
        let mut store = Self {
            path: Some(path.to_owned()),
            lock: Some(lock),
            ..Default::default()
        };
        let parse = |raw: &str| -> Result<World, String> {
            let mut world: World = ron::from_str(raw).map_err(|e| e.to_string())?;
            if world.version == 2 {
                world.chest.arrange(CHEST)?;
                for bag in world.packs.values_mut() {
                    bag.arrange(PACK)?;
                }
                world.version = VERSION;
            }
            if !world.valid(defs) {
                return Err("Invalid world data".into());
            }
            Ok(world)
        };
        let backup = path.with_extension("ron.bak");
        let world = match read(path) {
            Ok(Some(raw)) => {
                #[derive(Deserialize)]
                struct Header {
                    version: u8,
                }
                if ron::from_str::<Header>(&raw).is_ok_and(|h| !matches!(h.version, 2 | VERSION)) {
                    return Err("Unsupported world version".into());
                }
                match parse(&raw) {
                    Ok(w) => w,
                    Err(e) => {
                        let recovered = parse(&read(&backup)?.ok_or(e)?)?;
                        // Preserve the damaged primary separately before any replacement.
                        fs::copy(path, path.with_extension("ron.damaged"))
                            .map_err(|e| e.to_string())?;
                        store.recovered = true;
                        store.dirty = true;
                        recovered
                    }
                }
            }
            Err(e) => return Err(e),
            Ok(None) => {
                store.dirty = true;
                if let Some(raw) = read(&backup)? {
                    parse(&raw)?
                } else if let Some(raw) = legacy.map(read).transpose()?.flatten() {
                    World::migrate(&raw, defs)?
                } else {
                    store.fresh = true;
                    return Ok((store, Camp::fresh(defs)));
                }
            }
        };
        if !world.valid(defs) {
            return Err("Invalid world save".into());
        }
        store.offline = world.packs;
        Ok((
            store,
            Camp {
                holes: vec![],
                logs: world.logs,
                seed: world.seed,
                next: world.next,
                chest: world.chest,
                members: BTreeMap::new(),
            },
        ))
    }

    pub fn reconcile(&mut self, camp: &mut Camp, peers: Vec<(u64, String)>) -> bool {
        let mut roster = BTreeMap::from([(HOST_ID, OWNER.to_string())]);
        roster.extend(peers);
        if self.online == roster {
            return false;
        }
        // Detach first. The same identity can reconnect under a new number within one frame.
        for (id, key) in &self.online {
            if roster.get(id) != Some(key)
                && let Some(m) = camp.members.remove(id)
            {
                self.offline.insert(key.clone(), m.pack);
            }
        }
        for (&id, key) in &roster {
            camp.members.entry(id).or_insert_with(|| Member {
                pack: self.offline.remove(key).unwrap_or_default(),
                ..Default::default()
            });
        }
        self.online = roster;
        true
    }

    pub fn flush(&mut self, camp: &Camp, defs: &Catalog) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if !self.dirty {
            return Ok(());
        }
        debug_assert!(self.lock.is_some());
        let mut packs = self.offline.clone();
        for (id, m) in &camp.members {
            let key = self.online.get(id).ok_or("Unbound player")?;
            if packs.insert(key.clone(), m.pack.clone()).is_some() {
                return Err("Duplicate player".into());
            }
        }
        let world = World {
            version: VERSION,
            seed: camp.seed,
            next: camp.next,
            logs: camp.logs,
            chest: camp.chest.clone(),
            packs,
        };
        if !world.valid(defs) {
            return Err("Invalid world state".into());
        }
        let raw = ron::to_string(&world).map_err(|e| e.to_string())?;
        let temp = path.with_extension("ron.tmp");
        let write = || -> std::io::Result<()> {
            let mut file = fs::File::create(&temp)?;
            file.write_all(raw.as_bytes())?;
            file.sync_all()?;
            drop(file);
            if path.exists() && !self.recovered {
                let stage = path.with_extension("ron.bak.tmp");
                fs::copy(path, &stage)?;
                fs::rename(stage, path.with_extension("ron.bak"))?;
            }
            fs::rename(temp, path)
        };
        write().map_err(|e| e.to_string())?;
        self.recovered = false;
        self.dirty = false;
        Ok(())
    }
}

pub fn encode(c: &Camp) -> Vec<u8> {
    ron::to_string(c)
        .expect("serializable equipment")
        .into_bytes()
}
pub fn decode(bytes: &[u8], defs: &Catalog) -> Option<Camp> {
    let c: Camp = ron::de::from_bytes(bytes).ok()?;
    (c.members.contains_key(&HOST_ID) && !c.members.contains_key(&0) && c.valid(defs)).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let (mut store, mut camp) = Store::open(&path, Some(&legacy), &defs).unwrap();
        assert!(Store::open(&path, None, &defs).is_err());
        store.reconcile(&mut camp, vec![]);
        assert_eq!(camp.members[&HOST_ID].pack.0.len(), 7);
        assert_eq!(camp.chest.grams(), 12000);
        assert_eq!(camp.logs, 4);
        store.flush(&camp, &defs).unwrap();
        assert!(camp.apply(&defs, HOST_ID, PILE, Action::Gather.request(1)));
        store.dirty = true;
        store.flush(&camp, &defs).unwrap();
        drop(store);
        assert_eq!(fs::read_to_string(&legacy).unwrap(), raw);
        fs::write(&path, "(version:99)").unwrap();
        assert!(Store::open(&path, None, &defs).is_err());
        fs::write(&path, "partial").unwrap();
        let (mut recovered, mut camp) = Store::open(&path, None, &defs).unwrap();
        assert!(recovered.recovered);
        assert_eq!(camp.logs, 4);
        recovered.reconcile(&mut camp, vec![]);
        recovered.flush(&camp, &defs).unwrap();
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
        assert!(c.apply(&defs, HOST_ID, PILE, Action::Move(1, 8, false).request(1)));
        assert!(!c.apply(&defs, HOST_ID, PILE, Action::Move(1, 36, false).request(2)));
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
        let (mut store, mut camp) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut camp, vec![(2, a.clone())]);
        camp.seed = 121212;
        let catch = Instance {
            kind: 5,
            grams: 723,
            condition: 83,
            slot: 9,
        };
        camp.chest.0.insert(9, Instance { slot: 8, ..catch });
        camp.next = 10;
        assert!(camp.apply(&defs, 2, LOCKER, Action::Take(9).request(1)));
        store.reconcile(&mut camp, vec![(3, b.clone())]);
        assert!(camp.members[&3].pack.0.is_empty());
        store.flush(&camp, &defs).unwrap();
        drop(store);
        let (mut store, mut camp) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut camp, vec![(2, b), (8, a)]);
        assert_eq!(camp.seed, 121212);
        assert!(camp.members[&2].pack.0.is_empty());
        assert_eq!(camp.members[&8].pack.0[&9], catch);
        assert_eq!(camp.members[&8].pack.grams(), 723);
        assert_eq!(camp.members[&8].ack, 0);
        let wire = encode(&camp);
        assert_eq!(decode(&wire, &defs).unwrap(), camp);
        camp.chest.0.insert(9, catch);
        assert!(!camp.valid(&defs));
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
}
