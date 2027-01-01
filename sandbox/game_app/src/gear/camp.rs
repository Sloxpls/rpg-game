//! The camp at the start: the woodpile, the supply cache and moving items between slots.
use super::{items::*, places::*, slots, world::*};
use bevy::prelude::Vec3;

pub const WOOD: Item = 1;
/// Logs on a full woodpile.
pub const LOGS: u8 = 12;
/// What every world starts with for long trips: fuel cans, drive belts and tool kits.
pub const SPARES: [Item; 6] = [6, 6, 7, 7, 8, 8];
/// The camp hands out items 1 to 8, so the catalog must have them.
pub const SUPPLIES: Item = 8;

/// The supply cache of a new world and the next free serial number.
pub fn supplies(defs: &Catalog) -> (Bag, Serial) {
    let mut chest = Bag::default();
    for id in 2..=8 {
        let kind = if id == 8 { 3 } else { id.min(4) as Item };
        let unit = Instance::new(kind, defs.0[&kind].grams);
        chest.0.insert(
            id,
            Instance {
                slot: chest.free_slot(defs, kind, CHEST).unwrap(),
                ..unit
            },
        );
    }
    let mut next = 9;
    supply(&mut chest, &mut next, defs);
    (chest, next)
}

/// Add the spares that fit. Saves from before they existed get them once.
pub fn supply(chest: &mut Bag, next: &mut Serial, defs: &Catalog) {
    for kind in SPARES {
        if chest.insert(defs, CHEST, *next, Instance::new(kind, defs.0[&kind].grams)) {
            *next += 1;
        }
    }
}

impl WorldState {
    /// Collect wood or move an item. Only call on the host with an authenticated player's
    /// simulated position.
    pub fn carry(&mut self, defs: &Catalog, player: u64, at: Vec3, request: u64) -> bool {
        let Some(m) = self.members.get_mut(&player) else {
            return false;
        };
        if !m.accept(request) {
            return false;
        }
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
                    && slots::relocate(&mut m.pack, &mut self.chest, defs, id, from_chest, to)
            }
            _ => false,
        };
        m.success
    }
}

/// Tell the player what came of a request.
pub fn reply(world: &WorldState, defs: &Catalog, m: &Member, op: u32) -> String {
    if m.success {
        "Item moved".into()
    } else {
        refusal(world, defs, m, op).unwrap_or_else(|| OUT_OF_REACH.into())
    }
}
pub const OUT_OF_REACH: &str = "Out of reach, or someone else was first";

/// Why the host refused to move an item, as far as this player can see.
fn refusal(world: &WorldState, defs: &Catalog, m: &Member, op: u32) -> Option<String> {
    let id = op >> 8;
    let add = |bag: &Bag, limit, unit: Option<(Item, u32)>| {
        unit.and_then(|(kind, grams)| bag.refusal(defs, limit, kind, grams))
    };
    let held = |bag: &Bag| bag.0.get(&id).map(|u| (u.kind, u.grams));
    match op as u8 {
        1 if world.logs == 0 => Some("The woodpile is empty".into()),
        1 => add(&m.pack, PACK, Some((WOOD, defs.0[&WOOD].grams))),
        2 => add(&world.chest, CHEST, held(&m.pack)),
        3 => add(&m.pack, PACK, held(&world.chest)),
        code @ 8..152 => {
            let (from_chest, to) = (code - 8 >= 72, (code - 8) % 72);
            let (src, dst, limit) = if from_chest {
                (&world.chest, &m.pack, PACK)
            } else {
                (&m.pack, &world.chest, CHEST)
            };
            src.swap_refusal(dst, limit, id, to)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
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
        for source in ["invalid", "[(id:1,name:\"Wood\",grams:0,stack:1)]"] {
            std::fs::write(&path, source).unwrap();
            assert!(Catalog::load(path.to_str().unwrap()).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }
}
