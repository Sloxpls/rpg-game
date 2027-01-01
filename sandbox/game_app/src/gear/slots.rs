//! The host owns slot assignments. A gesture names a serial, never a client-supplied item.
use super::model::*;

impl Bag {
    fn count(&self, slot: u8) -> usize {
        self.0.values().filter(|u| u.slot == slot).count()
    }
    fn slot_grams(&self, slot: u8) -> u64 {
        let units = self.0.values().filter(|u| u.slot == slot);
        units.map(|u| u64::from(u.grams)).sum()
    }
    /// Why an item cannot be added, if it cannot.
    pub(super) fn refusal(
        &self,
        defs: &Catalog,
        limit: u32,
        kind: Item,
        grams: u32,
    ) -> Option<String> {
        let room = u64::from(limit).saturating_sub(self.grams());
        if u64::from(grams) > room {
            Some(too_heavy(grams.into(), room))
        } else if self.free_slot(defs, kind, limit).is_none() {
            Some("No free slot".into())
        } else {
            None
        }
    }
    pub fn first(&self, slot: u8) -> Option<(Serial, Instance)> {
        self.0
            .iter()
            .find(|(_, u)| u.slot == slot)
            .map(|(&id, &u)| (id, u))
    }
    pub(super) fn slots_valid(&self, defs: &Catalog) -> bool {
        let mut taken = [(0, 0); SLOTS as usize];
        for u in self.0.values() {
            let Some(cell) = taken.get_mut(u.slot as usize) else {
                return false;
            };
            if cell.1 > 0 && cell.0 != u.kind {
                return false;
            }
            *cell = (u.kind, cell.1 + 1);
            if cell.1 > defs.0.get(&u.kind).map_or(0, |d| d.stack) {
                return false;
            }
        }
        true
    }
    pub(super) fn free_slot(&self, defs: &Catalog, kind: Item, limit: u32) -> Option<u8> {
        let stack = usize::from(defs.0.get(&kind)?.stack);
        if stack > 1
            && let Some(u) = self
                .0
                .values()
                .find(|u| u.kind == kind && self.count(u.slot) < stack)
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
    pub(super) fn arrange(&mut self, defs: &Catalog, limit: u32) -> Result<(), String> {
        for (id, mut u) in std::mem::take(&mut self.0) {
            u.slot = self
                .free_slot(defs, u.kind, limit)
                .ok_or("Inventory does not fit")?;
            self.0.insert(id, u);
        }
        Ok(())
    }
}
fn too_heavy(grams: u64, room: u64) -> String {
    let [grams, room] = [grams, room].map(|g| g as f32 / 1000.);
    format!("Too heavy. That weighs {grams:.2} kg and there is room for {room:.2} kg")
}
impl Camp {
    /// Why the host refused to move an item, as far as this player can see.
    pub(super) fn explain(&self, defs: &Catalog, m: &Member, op: u32) -> String {
        let id = op >> 8;
        let add = |bag: &Bag, limit, unit: Option<(Item, u32)>| {
            unit.and_then(|(kind, grams)| bag.refusal(defs, limit, kind, grams))
        };
        let plain = |kind: Item| Some((kind, defs.0.get(&kind)?.grams));
        let held = |bag: &Bag| bag.0.get(&id).map(|u| (u.kind, u.grams));
        let reason = match op as u8 {
            1 if self.logs == 0 => Some("The woodpile is empty".into()),
            1 => add(&m.pack, PACK, plain(WOOD)),
            2 => add(&self.chest, CHEST, held(&m.pack)),
            3 => add(&m.pack, PACK, held(&self.chest)),
            BUY => add(&m.pack, PACK, Item::try_from(id).ok().and_then(plain)),
            code @ 8..152 => {
                let (from_chest, to) = (code - 8 >= 72, (code - 8) % 72);
                let (src, dst, limit) = if from_chest {
                    (&self.chest, &m.pack, PACK)
                } else {
                    (&m.pack, &self.chest, CHEST)
                };
                // Whole stacks change places.
                src.0.get(&id).and_then(|u| {
                    let grams = src.slot_grams(u.slot);
                    let room = u64::from(limit) + dst.slot_grams(to % SLOTS);
                    let room = room.saturating_sub(dst.grams());
                    (grams > room).then(|| too_heavy(grams, room))
                })
            }
            _ => None,
        };
        reason.unwrap_or_else(|| "Out of reach, or someone else was first".into())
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
    let target_bag = if cross { &*dst } else { &*src };
    let merge = target.is_some_and(|(_, v)| v.kind == u.kind)
        && src.count(u.slot) + target_bag.count(slot) <= usize::from(defs.0[&u.kind].stack);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_slots_and_weight_limit_a_bag() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut bag = Bag::default();
        let mut next = 1;
        let mut add = |bag: &mut Bag, kind, grams| {
            next += 1;
            bag.insert(&defs, PACK, next, Instance::new(kind, grams))
        };
        // More than the old limit of two cans, next to the auger.
        assert!(add(&mut bag, 2, 4800));
        for _ in 0..4 {
            assert!(add(&mut bag, 6, 4500));
        }
        // A full stack continues in the next slot.
        for _ in 0..25 {
            assert!(add(&mut bag, 4, 15));
        }
        let stacks: Vec<_> = (0..SLOTS).map(|slot| bag.count(slot)).collect();
        assert!(stacks.contains(&20) && stacks.contains(&5));
        assert_eq!(bag.refusal(&defs, PACK, 5, 300), None);
        for _ in 0..29 {
            assert!(add(&mut bag, 5, 100));
        }
        assert_eq!(
            bag.refusal(&defs, PACK, 5, 300).as_deref(),
            Some("No free slot")
        );
        assert!(!add(&mut bag, 5, 100) && add(&mut bag, 4, 15));
        let heavy = bag.refusal(&defs, PACK, 6, 4500).unwrap();
        assert!(heavy.starts_with("Too heavy"), "{heavy}");
    }

    #[test]
    fn stacks_merge_only_when_they_fit_in_one_slot() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let (mut pack, mut chest) = (Bag::default(), Bag::default());
        for id in 1..=32 {
            assert!(pack.insert(&defs, PACK, id, Instance::new(4, 15)));
        }
        let [full, rest] = [1, 32].map(|id| pack.0[&id].slot);
        assert!(relocate(&mut pack, &mut chest, &defs, 32, false, full));
        assert_eq!((pack.count(full), pack.count(rest)), (12, 20));
        // Into an empty slot the whole stack moves.
        assert!(relocate(&mut pack, &mut chest, &defs, 32, false, SLOTS));
        assert!(relocate(&mut pack, &mut chest, &defs, 1, false, SLOTS + 1));
        assert_eq!((chest.count(0), chest.count(1)), (12, 20));
        assert!(pack.valid(&defs, PACK) && chest.valid(&defs, CHEST));
    }
}
