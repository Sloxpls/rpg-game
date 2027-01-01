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
