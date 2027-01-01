//! The host owns slot assignments. A gesture names a serial, never a client-supplied item.
use super::model::*;

fn stacks(kind: Item) -> bool {
    matches!(kind, 1 | 4)
}
impl Bag {
    pub fn first(&self, slot: u8) -> Option<(Serial, Instance)> {
        self.0
            .iter()
            .find(|(_, u)| u.slot == slot)
            .map(|(&id, &u)| (id, u))
    }
    pub(super) fn slots_valid(&self) -> bool {
        let mut taken = [None; SLOTS as usize];
        for u in self.0.values() {
            let Some(cell) = taken.get_mut(u.slot as usize) else {
                return false;
            };
            if cell
                .replace(u.kind)
                .is_some_and(|k| k != u.kind || !stacks(k))
            {
                return false;
            }
        }
        true
    }
    pub(super) fn free_slot(&self, kind: Item, limit: u32) -> Option<u8> {
        if stacks(kind)
            && let Some(u) = self.0.values().find(|u| u.kind == kind)
        {
            return Some(u.slot);
        }
        let start = if limit == PACK && !matches!(kind, 2..=4 | 6..=8) {
            9
        } else {
            0
        };
        (start..SLOTS)
            .chain(0..start)
            .find(|&slot| self.first(slot).is_none())
    }
    pub(super) fn arrange(&mut self, limit: u32) -> Result<(), String> {
        for (id, mut u) in std::mem::take(&mut self.0) {
            u.slot = self
                .free_slot(u.kind, limit)
                .ok_or("Inventory does not fit")?;
            self.0.insert(id, u);
        }
        Ok(())
    }
}
fn move_stack(src: &mut Bag, dst: &mut Bag, from: u8, to: u8) {
    let mut group = Vec::new();
    src.0.retain(|&id, u| {
        if u.slot != from {
            return true;
        }
        group.push((id, Instance { slot: to, ..*u }));
        false
    });
    dst.0.extend(group);
}
pub(super) fn relocate(
    pack: &mut Bag,
    chest: &mut Bag,
    defs: &Catalog,
    id: Serial,
    from_chest: bool,
    to: u8,
) -> bool {
    let (src, dst) = if from_chest {
        (chest, pack)
    } else {
        (pack, chest)
    };
    let Some(&u) = src.0.get(&id) else {
        return false;
    };
    let cross = from_chest != (to >= SLOTS);
    let slot = to % SLOTS;
    let target = if cross {
        dst.first(slot)
    } else {
        src.first(slot)
    };
    let merge = stacks(u.kind) && target.is_some_and(|(_, v)| v.kind == u.kind);
    if !cross {
        for v in src.0.values_mut() {
            if v.slot == u.slot {
                v.slot = slot
            } else if !merge && v.slot == slot {
                v.slot = u.slot
            }
        }
        return true;
    }
    // Stage both sides so a failed capacity check cannot lose either stack.
    let (mut a, mut b) = (src.clone(), dst.clone());
    let mut held = Bag::default();
    if !merge {
        move_stack(&mut b, &mut held, slot, u.slot);
    }
    move_stack(&mut a, &mut b, u.slot, slot);
    a.0.extend(held.0);
    let (left, right) = if from_chest {
        (CHEST, PACK)
    } else {
        (PACK, CHEST)
    };
    if !a.valid(defs, left) || !b.valid(defs, right) {
        return false;
    }
    *src = a;
    *dst = b;
    true
}
