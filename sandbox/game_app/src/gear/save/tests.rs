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
fn cans_from_older_worlds_get_the_weight_of_their_contents() {
    let dir = folder("cans");
    let path = dir.join("solo.ron");
    let defs = defs();
    // Exactly 30 kg under the old rules, with a full, a half and an empty can.
    let old = r#"(version:7,seed:123,next:6,logs:4,chest:({5:(kind:6,grams:4500,condition:0,slot:0)}),packs:{"owner":({1:(kind:6,grams:4500,condition:100,slot:0),2:(kind:6,grams:4500,condition:50,slot:1),3:(kind:6,grams:4500,condition:0,slot:2),4:(kind:9,grams:16500,condition:100,slot:3)})})"#;
    fs::write(&path, old).unwrap();
    for _ in 0..2 {
        let (mut store, mut world) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut world, vec![]);
        let pack = &world.members[&HOST_ID].pack;
        let cans = [1, 2, 3].map(|id| (pack.0[&id].condition, pack.0[&id].grams));
        assert_eq!(cans, [(100, 4500), (50, 2650), (0, 800)]);
        assert_eq!((pack.grams(), world.chest.grams()), (24450, 800));
        store.dirty = true;
        store.flush(&world, &defs).unwrap();
    }
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains(&format!("version:{VERSION}"))
    );
    // A can with a weight that does not match its contents is not accepted any more.
    fs::write(&path, old.replace("version:7", "version:8")).unwrap();
    fs::remove_file(path.with_extension("ron.bak")).ok();
    assert!(Store::open(&path, None, &defs).is_err());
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

#[test]
fn older_sled_becomes_the_starter_and_only_purchases_survive_reopening() {
    use crate::gear::upkeep::Tuning;
    use bevy::prelude::Vec3Swizzles;
    use game_app::SledKind;
    let dir = folder("garage");
    let path = dir.join("solo.ron");
    fs::write(&path,r#"(version:6,seed:123,next:1,logs:4,chest:({}),packs:{},sleds:{"owner":(fuel:17500,belt:8000,body:9300)},purses:{"owner":35000})"#).unwrap();
    let defs = defs();
    let fresh = Tuning::default().new_sled();
    let open = || {
        let (mut store, mut world) = Store::open(&path, None, &defs).unwrap();
        store.reconcile(&mut world, vec![]);
        store.park(&mut world, BTreeMap::from([(1, HOST_ID)]), fresh);
        (store, world)
    };
    let (mut store, mut world) = open();
    assert_eq!(world.garages[&1].kind(), SledKind::Spitfire);
    let at = crate::wilds::village::home(world.seed)
        .workshop()
        .extend(0.)
        .xzy();
    let buy = Action::SelectSled(SledKind::Fjell).request(1);
    assert!(world.select_sled(HOST_ID, buy, at, Some(1), fresh));
    #[cfg(feature = "debug-tools")]
    assert!(world.select_sled(
        HOST_ID,
        Action::Trial(Some(SledKind::Korp)).request(2),
        at,
        Some(1),
        fresh
    ));
    store.dirty = true;
    store.flush(&world, &defs).unwrap();
    drop(store);
    let (store, world) = open();
    let slot = &world.garages[&1];
    assert_eq!(slot.trial, None);
    assert_eq!(slot.kind(), SledKind::Fjell);
    assert_eq!(slot.fleet.parked.len(), 1);
    assert_eq!(slot.fleet.parked[&SledKind::Spitfire].fuel, 17500);
    assert_eq!(world.members[&HOST_ID].money, 20000);
    drop(store);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_returning_guest_keeps_their_garage_and_never_gets_someone_elses() {
    use crate::gear::upkeep::Tuning;
    use bevy::prelude::Vec3Swizzles;
    use game_app::SledKind;
    let dir = folder("garage-rejoin");
    let path = dir.join("host.ron");
    let defs = defs();
    let fresh = Tuning::default().new_sled();
    let (alice, bob) = ("a".repeat(64), "b".repeat(64));
    let (mut store, mut world) = Store::open(&path, None, &defs).unwrap();
    store.reconcile(&mut world, vec![(2, alice.clone())]);
    store.park(&mut world, BTreeMap::from([(1, HOST_ID), (2, 2)]), fresh);
    world.members.get_mut(&2).unwrap().money = 5000;
    let at = crate::wilds::village::home(world.seed)
        .workshop()
        .extend(0.)
        .xzy();
    let buy = Action::SelectSled(SledKind::Saga).request(1);
    // Nobody can buy for, or switch, another player's machine.
    world.members.get_mut(&HOST_ID).unwrap().money = 5000;
    assert!(!world.select_sled(HOST_ID, buy, at, Some(2), fresh));
    assert_eq!(world.members[&HOST_ID].money, 5000);
    assert!(world.select_sled(2, buy, at, Some(2), fresh));
    world.sleds.get_mut(&2).unwrap().fuel -= 700;

    // Bob takes over the free machine while Alice is away.
    store.reconcile(&mut world, vec![(3, bob.clone())]);
    store.park(&mut world, BTreeMap::from([(1, HOST_ID), (2, 3)]), fresh);
    assert_eq!(world.garages[&2].kind(), SledKind::Spitfire);
    assert!(world.garages[&2].fleet.parked.is_empty());

    let check = |world: &WorldState, machine: u8, number: u64| {
        let slot = &world.garages[&machine];
        assert_eq!((slot.owner, slot.kind()), (number, SledKind::Saga));
        assert!(slot.fleet.parked.contains_key(&SledKind::Spitfire));
        assert_eq!(world.sleds[&machine].fuel, fresh.fuel - 700);
        assert_eq!(world.members[&number].money, 0);
    };
    // Alice comes back under a new number on another machine, and again after a restart.
    store.reconcile(&mut world, vec![(3, bob.clone()), (4, alice.clone())]);
    let owners = BTreeMap::from([(1, HOST_ID), (2, 3), (3, 4)]);
    store.park(&mut world, owners, fresh);
    check(&world, 3, 4);
    let wire = session::encode(&world);
    assert_eq!(session::decode(&wire, &defs).unwrap(), world);
    store.dirty = true;
    store.flush(&world, &defs).unwrap();
    drop(store);
    let (mut store, mut world) = Store::open(&path, None, &defs).unwrap();
    store.reconcile(&mut world, vec![(2, bob), (7, alice)]);
    let owners = BTreeMap::from([(1, HOST_ID), (2, 2), (5, 7)]);
    store.park(&mut world, owners, fresh);
    check(&world, 5, 7);
    assert_eq!(world.garages[&2].kind(), SledKind::Spitfire);
    drop(store);
    fs::remove_dir_all(dir).unwrap();
}

/// A host with a guest who is away. Both have a pack with fixed item numbers.
fn world_of(version: u8) -> String {
    let guest = "c".repeat(64);
    // Slots came with version 3, machines later and money with version 5.
    let slot = |slot| match version {
        2 => String::new(),
        _ => format!(",slot:{slot}"),
    };
    let newer = if version < 5 {
        String::new()
    } else {
        format!(
            r#",sleds:{{"owner":(fuel:17500,belt:8000,body:9300)}},purses:{{"owner":350,"{guest}":70}}"#
        )
    };
    format!(
        r#"(version:{version},seed:777,next:9,logs:3,chest:({{}}),packs:{{"owner":({{2:(kind:5,grams:325,condition:91{}),7:(kind:2,grams:4800,condition:88{})}}),"{guest}":({{5:(kind:5,grams:410,condition:64{})}})}}{newer})"#,
        slot(0),
        slot(9),
        slot(0),
    )
}

#[test]
fn every_older_version_keeps_its_items_numbers_and_owners() {
    let dir = folder("versions");
    let defs = defs();
    for version in 2..=VERSION {
        let path = dir.join(format!("{version}.ron"));
        fs::write(&path, world_of(version)).unwrap();
        let mut texts = vec![];
        for _ in 0..3 {
            let (mut store, mut world) = Store::open(&path, None, &defs).unwrap();
            store.reconcile(&mut world, vec![(4, "c".repeat(64))]);
            let item = |who, id| {
                let item: &Instance = &world.members[&who].pack.0[&id];
                (item.kind, item.grams, item.condition)
            };
            assert_eq!(item(HOST_ID, 2), (5, 325, 91), "{version}");
            assert_eq!(item(HOST_ID, 7), (2, 4800, 88), "{version}");
            assert_eq!(item(4, 5), (5, 410, 64), "{version}");
            assert_eq!((world.seed, world.logs), (777, 3));
            let money = if version < 5 { (0, 0) } else { (350, 70) };
            let purse = |who| world.members[&who].money;
            assert_eq!((purse(HOST_ID), purse(4)), money, "{version}");
            // New items never take a number that is in use.
            assert!(world.next >= 9 && world.valid(&defs));
            store.dirty = true;
            store.flush(&world, &defs).unwrap();
            texts.push(fs::read_to_string(&path).unwrap());
        }
        // Migration happens once. After that, loading and saving change nothing.
        assert!(texts[0].contains(&format!("version:{VERSION}")));
        assert!(texts[0] == texts[1] && texts[1] == texts[2], "{version}");
    }
    for version in [0, 1, VERSION + 1, 255] {
        let path = dir.join("other.ron");
        let text = world_of(version);
        fs::write(&path, &text).unwrap();
        assert!(Store::open(&path, None, &defs).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_save_cut_off_anywhere_gives_way_to_the_backup() {
    let dir = folder("cut");
    let path = dir.join("solo.ron");
    let backup = path.with_extension("ron.bak");
    let defs = defs();
    let whole = world_of(VERSION);
    for end in (0..whole.len()).step_by(11).chain([whole.len() - 1]) {
        fs::write(&path, &whole[..end]).unwrap();
        fs::write(&backup, &whole).unwrap();
        let (store, world) = Store::open(&path, None, &defs).unwrap();
        // Written again soon, so that there are two good files.
        assert!(store.recovered && store.dirty && !store.fresh, "{end}");
        assert_eq!((world.seed, world.next), (777, 9));
        assert_eq!(store.offline[OWNER].0[&7].condition, 88);
        drop(store);
        // Without a backup nothing is replaced by an empty world.
        fs::write(&path, &whole[..end]).unwrap();
        fs::remove_file(&backup).unwrap();
        assert!(Store::open(&path, None, &defs).is_err(), "{end}");
        assert_eq!(fs::read_to_string(&path).unwrap(), whole[..end]);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rumours_and_landed_giants_survive_reopening() {
    use crate::gear::action::Action;
    let dir = folder("rumours");
    let (path, defs) = (dir.join("world.ron"), defs());
    let (mut store, mut world) = Store::open(&path, None, &defs).unwrap();
    store.reconcile(&mut world, vec![]);
    let at = crate::wilds::village::counter(world.seed);
    assert!(world.ask(&defs, HOST_ID, at, Action::Ask.request(1)));
    world.tales.values_mut().next().unwrap().landed = 3;
    store.dirty = true;
    store.flush(&world, &defs).unwrap();
    drop(store);
    let (store, opened) = Store::open(&path, None, &defs).unwrap();
    assert!(!opened.tales.is_empty());
    assert_eq!(opened.tales, world.tales);
    drop(store);
    fs::remove_dir_all(dir).unwrap();
}
