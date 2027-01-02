use super::*;
use crate::gear::{action::Action, session};
fn setup() -> (Catalog, WorldState) {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let mut world = WorldState::fresh(&defs);
    for id in 1..=2 {
        world.members.insert(id, Member::default());
    }
    (defs, world)
}
#[test]
fn host_checks_reach_retries_races_and_capacity() {
    let (defs, mut c) = setup();
    assert!(!c.carry(&defs, 1, Vec3::ZERO, Action::Take(2).request(1)));
    assert!(c.carry(&defs, 1, LOCKER, Action::Take(2).request(2)));
    assert!(!c.carry(&defs, 2, LOCKER, Action::Take(2).request(1)));
    assert!(c.carry(&defs, 1, LOCKER, Action::Store(2).request(3)));
    // Leave room for exactly eight logs.
    let heavy = Instance::new(9, PACK - 12000);
    let serial = c.next;
    c.next += 1;
    let pack = &mut c.members.get_mut(&1).unwrap().pack;
    assert!(pack.insert(&defs, PACK, serial, heavy));
    for i in 4..=11 {
        assert!(c.carry(&defs, 1, PILE, Action::Gather.request(i)));
        assert!(!c.carry(&defs, 1, PILE, Action::Gather.request(i)));
    }
    assert_eq!(c.logs, 4);
    assert!(!c.carry(&defs, 1, PILE, Action::Gather.request(12)));
    let why = reply(&c, &defs, &c.members[&1], Action::Gather.request(12) as u32);
    assert_eq!(
        why,
        "Too heavy. That weighs 1.50 kg and there is room for 0.00 kg"
    );
    assert!(!c.carry(&defs, 1, LOCKER, Action::Take(2).request(13)));
    assert_eq!(c.chest.0[&2].kind, 2);
    assert_eq!(c.members[&1].pack.grams(), u64::from(PACK));
    let wire = session::encode(&c);
    assert_eq!(session::decode(&wire, &defs), Some(c));
    assert!(session::decode(&wire[1..], &defs).is_none());
    assert!(session::decode(&wire[..wire.len() - 1], &defs).is_none());
}
#[test]
fn reject_bad_catalog() {
    let path = std::env::temp_dir().join(format!("winter-gear-{}.ron", std::process::id()));
    for source in [
        "invalid",
        "[(id:1,name:\"Wood\",grams:0,stack:1)]",
        "[(id:1,name:\"Can\",grams:10,empty:Some(11),stack:1)]",
    ] {
        std::fs::write(&path, source).unwrap();
        assert!(Catalog::load(path.to_str().unwrap()).is_err());
    }
    std::fs::remove_file(path).unwrap();
}
