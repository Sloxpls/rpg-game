//! The host owns the fish in hand, the decision to keep it and temporary ground loot.
use super::{
    action::{DROP_FISH, KEEP, PICKUP, REEL, WHACK},
    fishing::Line,
    items::*,
    world::*,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub(super) const LIMIT: usize = 32;
const LIFETIME: f64 = 300.;
const REACH: f32 = 2.;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Dropped {
    pub unit: Instance,
    pub point: [f32; 3],
    expires: f64,
}

pub(super) fn hits(g: u32) -> u8 {
    match g {
        0..1000 => 1,
        1000..3000 => 2,
        _ => 3,
    }
}

pub(super) fn pulls(g: u32) -> u8 {
    2 + hits(g) * 2
}

impl WorldState {
    pub(super) fn valid_drops(&self, defs: &Catalog) -> bool {
        self.ground_fish.len() <= LIMIT
            && self.ground_fish.iter().all(|(&id, d)| {
                id > 0
                    && id < self.next
                    && !self.chest.0.contains_key(&id)
                    && self.members.values().all(|m| !m.pack.0.contains_key(&id))
                    && Vec3::from(d.point).is_finite()
                    && d.expires.is_finite()
                    && defs.worth(d.unit).is_some()
                    && d.unit.grams > 0
                    && d.unit.condition <= 100
            })
    }

    pub(super) fn expire(&mut self, now: f64) -> bool {
        let n = self.ground_fish.len();
        self.ground_fish.retain(|_, d| d.expires > now);
        n != self.ground_fish.len()
    }

    pub(super) fn nearby_fish(&self, at: Vec3) -> Option<(Serial, Instance)> {
        self.ground_fish
            .iter()
            .map(|(&id, d)| (id, d.unit, at.distance_squared(d.point.into())))
            .filter(|(_, _, dist)| *dist <= REACH * REACH)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(id, u, _)| (id, u))
    }

    /// Return true only when the persistent pack or serial counter changed.
    pub(super) fn handle_catch(
        &mut self,
        defs: &Catalog,
        player: u64,
        at: Vec3,
        request: u64,
        now: f64,
    ) -> bool {
        let Some(m) = self.members.get_mut(&player) else {
            return false;
        };
        if !m.accept(request) {
            return false;
        }
        if !at.is_finite() {
            return false;
        }
        let id = (request as u32) >> 8;
        let op = request as u8;
        let mut landed = false;
        match (op, id, m.line) {
            (REEL, 0, Line::Reeling(i, kind, g, left))
                if at.xz().distance(self.holes[i].point.into()) <= 1.6 =>
            {
                m.line = if left == 1 {
                    if let Some(key) = m.giant.take() {
                        // The first to land a giant has it. Everyone else pulls up nothing.
                        let tale = self.tales.get_mut(&key);
                        let Some(tale) = tale.filter(|t| t.giant.is_some_and(|f| f.grams == g))
                        else {
                            m.line = Line::Missed;
                            return false;
                        };
                        tale.giant = None;
                        tale.landed += 1;
                        landed = true;
                    }
                    Line::Caught(kind, g, hits(g))
                } else {
                    Line::Reeling(i, kind, g, left - 1)
                };
            }
            (WHACK, 0, Line::Caught(kind, g, left)) if left > 0 => {
                m.line = Line::Caught(kind, g, left - 1);
            }
            (KEEP, 0, Line::Caught(kind, g, 0)) => {
                if !m.pack.insert(defs, PACK, self.next, Instance::new(kind, g)) {
                    return false;
                }
                self.next += 1;
                m.line = Line::Idle;
            }
            (DROP_FISH, _, line) if self.ground_fish.len() < LIMIT => {
                let (serial, unit) = if id == 0 {
                    let Line::Caught(kind, g, 0) = line else {
                        return false;
                    };
                    if self.next > MAX_SERIAL {
                        return false;
                    }
                    self.next += 1;
                    m.line = Line::Idle;
                    (self.next - 1, Instance::new(kind, g))
                } else {
                    let Some(&u) = m.pack.0.get(&id) else {
                        return false;
                    };
                    if defs.worth(u).is_none() {
                        return false;
                    }
                    m.pack.0.remove(&id);
                    m.check_hand();
                    (id, u)
                };
                // Spread consecutive catches around the player's feet.
                let side = if serial % 2 == 0 { -1. } else { 1. };
                let offset =
                    Vec2::new(0.92 * side, 0.) + Vec2::from_angle(serial as f32 * 2.4) * 0.32;
                let p = at.xz() + offset;
                let y = crate::wilds::height(self.seed, p);
                self.ground_fish.insert(
                    serial,
                    Dropped {
                        unit,
                        point: [p.x, y, p.y],
                        expires: now + LIFETIME,
                    },
                );
            }
            (PICKUP, _, _) => {
                let Some(d) = self.ground_fish.get(&id) else {
                    return false;
                };
                if now >= d.expires
                    || at.distance(d.point.into()) > REACH
                    || !m.pack.insert(defs, PACK, id, d.unit)
                {
                    return false;
                }
                self.ground_fish.remove(&id);
            }
            _ => return false,
        }
        m.success = true;
        landed || matches!(op, KEEP | DROP_FISH | PICKUP)
    }
}

pub(super) fn reply(m: &Member, op: u8) -> &'static str {
    match (m.success, op) {
        (true, KEEP | PICKUP) => "Fish in backpack",
        (true, DROP_FISH) => "Fish dropped",
        (true, _) => "",
        (false, _) if matches!(m.line, Line::Caught(_, _, 1..)) => "Whack the fish first",
        (false, KEEP) => "Pack full. Make room or press G to drop",
        (false, PICKUP) => "Check distance and backpack space",
        (false, DROP_FISH) => "Cannot drop here. Check ground space and fish",
        _ => "",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::action::Action;
    use game_network::HOST_ID;
    #[test]
    fn large_catch_requires_hits_then_can_change_owner_once_and_expire() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut c = WorldState::fresh(&defs);
        let at = Vec3::new(72., -4., -86.);
        let guest = HOST_ID + 1;
        let serial = c.next;
        c.members.insert(
            HOST_ID,
            Member {
                line: Line::Caught(9, 4100, hits(4100)),
                ..default()
            },
        );
        c.members.insert(guest, Member::default());
        let send =
            |c: &mut WorldState, a: Action, n| c.handle_catch(&defs, HOST_ID, at, a.request(n), 1.);
        assert!(!send(&mut c, Action::Keep, 1));
        assert!(!send(&mut c, Action::DropFish(0), 2));
        for n in 3..=5 {
            assert!(!send(&mut c, Action::Whack, n));
            assert!(!send(&mut c, Action::Whack, n));
            assert_eq!(
                c.members[&HOST_ID].line,
                Line::Caught(9, 4100, (5 - n) as u8)
            );
        }
        assert!(send(&mut c, Action::DropFish(0), 6));
        assert_eq!(c.nearby_fish(at).unwrap().0, serial);
        assert_eq!(
            super::super::session::decode(&super::super::session::encode(&c), &defs),
            Some(c.clone())
        );
        let pick = Action::Pickup(serial);
        assert!(!c.handle_catch(&defs, guest, at + Vec3::X * 5., pick.request(1), 2.));
        assert!(c.handle_catch(&defs, guest, at, pick.request(2), 2.));
        assert!(!send(&mut c, pick, 7));
        assert_eq!(c.members[&guest].pack.0[&serial].grams, 4100);
        assert!(c.handle_catch(&defs, guest, at, Action::DropFish(serial).request(3), 3.));
        assert!(!c.expire(302.9));
        assert!(c.expire(303.));
        assert!(c.ground_fish.is_empty());
        assert!(c.valid(&defs));
    }
}
