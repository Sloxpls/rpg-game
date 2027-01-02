use super::*;
use crate::gear::{action::Action, items::Catalog, upkeep::Tuning};

#[test]
fn buying_and_switching_preserves_each_machines_condition() {
    let mut world = WorldState::fresh(&Catalog::load("../../content/items.ron").unwrap());
    world.members.insert(
        1,
        Member {
            money: 5000,
            ..default()
        },
    );
    let fresh = Tuning::default().new_sled();
    let mut worn = fresh;
    worn.fuel -= 485;
    world.sleds.insert(1, worn);
    world.garages.insert(
        1,
        Slot {
            owner: 1,
            fleet: default(),
            trial: None,
        },
    );
    let at = crate::wilds::village::home(world.seed)
        .workshop()
        .extend(0.)
        .xzy();
    let buy = |kind, seq| Action::SelectSled(kind).request(seq);
    assert!(!world.select_sled(1, buy(SledKind::Saga, 1), Vec3::INFINITY, Some(1), fresh));
    assert!(!world.select_sled(1, buy(SledKind::Korp, 2), at, Some(1), fresh));
    assert!(!world.select_sled(1, buy(SledKind::Saga, 3), at, None, fresh));
    assert_eq!(world.members[&1].money, 5000);
    assert!(world.select_sled(1, buy(SledKind::Saga, 4), at, Some(1), fresh));
    assert!(!world.select_sled(1, buy(SledKind::Saga, 4), at, Some(1), fresh));
    assert_eq!(world.members[&1].money, 0);
    assert_eq!(world.sleds[&1], fresh);
    world.sleds.get_mut(&1).unwrap().belt -= 500;
    assert!(world.select_sled(1, buy(SledKind::Spitfire, 5), at, Some(1), fresh));
    assert_eq!(world.sleds[&1], worn);
    assert!(world.select_sled(1, buy(SledKind::Saga, 6), at, Some(1), fresh));
    assert_eq!(world.sleds[&1].belt, fresh.belt - 500);
}
