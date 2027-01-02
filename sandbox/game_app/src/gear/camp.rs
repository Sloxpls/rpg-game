//! The camp at the start: the woodpile, the supply cache and moving items between slots.
use super::{
    action::{HOLD, RELEASE},
    fishing::{Line, rod},
    items::*,
    places::*,
    slots,
    world::*,
};
use bevy::prelude::Vec3;

pub(super) mod view;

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
        m.success = match (super::places::camp(at), request as u32) {
            (_, op) if matches!(op as u8, HOLD | RELEASE) && at.is_finite() => {
                if !m.pack.0.get(&id).is_some_and(|u| {
                    defs.0[&u.kind].fish.is_some() || (op as u8 == HOLD && rod(u.kind))
                }) {
                    false
                } else if op as u8 == RELEASE {
                    m.pack.0.remove(&id);
                    if m.line == Line::Holding(id) {
                        m.line = Line::Idle;
                    }
                    true
                } else if m.line.active().is_some() || matches!(m.line, Line::Caught(..)) {
                    false
                } else {
                    m.line = if m.line == Line::Holding(id) {
                        Line::Idle
                    } else {
                        Line::Holding(id)
                    };
                    true
                }
            }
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
        m.check_hand();
        m.success && request as u8 != HOLD
    }
}

/// Tell the player what came of a request.
pub fn reply(world: &WorldState, defs: &Catalog, m: &Member, op: u32) -> String {
    if matches!(op as u8, HOLD | RELEASE) {
        return match (m.success, op as u8, m.line) {
            (true, RELEASE, _) => "Fish deleted",
            (true, _, Line::Holding(id)) if rod(m.pack.0[&id].kind) => "Holding ice rod",
            (true, _, Line::Holding(_)) => "Holding fish",
            (true, _, _) => "Item put away",
            (false, HOLD, line) if line.active().is_some() => "Finish fishing first",
            _ => "Select a fish or ice rod in your pack",
        }
        .into();
    }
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
mod tests;
