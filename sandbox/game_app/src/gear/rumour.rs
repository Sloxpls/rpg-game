//! Rumours about the lake beside a village. While one is told, all fish there tend to be longer and
//! heavier. One huge fish bites rarely, only in that lake, and belongs to whoever lands it first.
use super::{fishing, items::*, world::*};
use crate::wilds::{lakes, village};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Villages with a story in one world.
const LIMIT: usize = 64;
/// How far from a village its lake can be, in metres. Finding it should take a little effort.
const AWAY: [f32; 2] = [400., 1100.];
/// A lake has to be this deep somewhere near the shore, which leaves out ponds.
const DEEP: f32 = 2.5;
/// How far from that place the huge fish can be.
const AROUND: f32 = 150.;
/// Compared with the largest usual fish of its kind.
const SIZE: [f32; 2] = [1.8, 2.2];
/// How often it takes the jig, at the depth it likes and elsewhere.
const BITES: [f32; 2] = [0.10, 0.04];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Giant {
    pub kind: Item,
    pub grams: u32,
    /// A good place in its lake.
    pub at: [f32; 2],
    /// Which lake that is, once the host has found out.
    pub lake: Option<[i32; 2]>,
}

/// What one village tells.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tale {
    /// Giants from this village that were landed already.
    pub landed: u32,
    pub giant: Option<Giant>,
}

/// Villages by their square.
pub type Tales = std::collections::BTreeMap<[i32; 2], Tale>;

pub(super) fn valid(tales: &Tales, defs: &Catalog) -> bool {
    tales.len() <= LIMIT
        && tales.values().filter_map(|tale| tale.giant).all(|giant| {
            defs.0.get(&giant.kind).is_some_and(|d| d.fish.is_some())
                && (1..=PACK).contains(&giant.grams)
                && Vec2::from(giant.at).is_finite()
        })
}

/// A place in the lake of a village, which is the same for all its rumours.
fn water(seed: u32, village: &village::Village) -> Option<Vec2> {
    let [x, z] = village.key().map(|part| part as u32);
    let roll = |n: u32| fishing::chance([seed ^ 0x1a4e, x, z, n]);
    (0..2000)
        .map(|n| {
            let way = Vec2::from_angle(roll(2 * n) * std::f32::consts::TAU);
            village.at + way * (AWAY[0] + (AWAY[1] - AWAY[0]) * roll(2 * n + 1))
        })
        .find(|&at| lakes::fits(seed, at) && lakes::depth(seed, at) >= DEEP)
}

/// Whether one can walk straight over the ice, so that both places are in the same lake.
fn same_ice(seed: u32, from: Vec2, to: Vec2) -> bool {
    let steps = (from.distance(to) / 2.).ceil().max(1.);
    (0..=steps as i32).all(|step| {
        let at = from.lerp(to, step as f32 / steps);
        lakes::spot(seed, lakes::surface(at)).is_some()
    })
}

/// A fish in the lake of this village, different after every landed one.
fn invent(defs: &Catalog, seed: u32, village: &village::Village, landed: u32) -> Option<Giant> {
    let [x, z] = village.key().map(|part| part as u32);
    let roll = |n: u32| fishing::chance([seed ^ 0x6b1d, x, z ^ landed.rotate_left(16), n]);
    let kinds: Vec<_> = defs
        .0
        .iter()
        .filter_map(|(&kind, def)| Some((kind, def.fish.as_ref()?)))
        .collect();
    let shore = water(seed, village)?;
    let first = (roll(0) * kinds.len() as f32) as usize;
    let size = SIZE[0] + (SIZE[1] - SIZE[0]) * roll(1);
    // Not every kind finds water it likes in this lake.
    (0..kinds.len()).find_map(|next| {
        let (kind, fish) = kinds[(first + next) % kinds.len()];
        let at = (0..300).find_map(|n| {
            let way = Vec2::from_angle(roll(10 + 2 * n) * std::f32::consts::TAU);
            let at = shore + way * AROUND * roll(11 + 2 * n);
            let good = lakes::fits(seed, at)
                && fish.likes(lakes::depth(seed, at))
                && same_ice(seed, shore, at);
            good.then_some(at)
        })?;
        Some(Giant {
            kind,
            grams: ((fish.max_g() as f32 * size) as u32).min(PACK),
            at: at.to_array(),
            lake: None,
        })
    })
}

impl WorldState {
    /// Someone asks the people of a village. Returns whether that started a new rumour.
    pub(super) fn ask(&mut self, defs: &Catalog, player: u64, at: Vec3, request: u64) -> bool {
        let Some(member) = self.members.get_mut(&player) else {
            return false;
        };
        if !member.accept(request) || !at.is_finite() {
            return false;
        }
        let here = at.xz();
        let Some(village) = village::near(self.seed, here)
            .filter(|village| village.at.distance(here) <= village::YARD)
        else {
            return false;
        };
        let known = self.tales.get(&village.key()).copied();
        if known.is_none() && self.tales.len() >= LIMIT {
            return false;
        }
        let mut tale = known.unwrap_or_default();
        if tale.giant.is_some() {
            member.success = true;
            return false;
        }
        tale.giant = invent(defs, self.seed, &village, tale.landed);
        member.success = tale.giant.is_some();
        if member.success {
            self.tales.insert(village.key(), tale);
        }
        member.success
    }

    /// Whether people tell of this lake now.
    pub(super) fn famous(tales: &Tales, lake: Option<[i32; 2]>) -> bool {
        lake.is_some()
            && tales
                .values()
                .any(|tale| tale.giant.is_some_and(|giant| giant.lake == lake))
    }

    /// The village whose giant takes a jig that is lowered here, if one does.
    pub(super) fn tempted(
        tales: &Tales,
        defs: &Catalog,
        lake: Option<[i32; 2]>,
        depth: f32,
        roll: f32,
    ) -> Option<[i32; 2]> {
        let lake = lake?;
        let mut left = roll;
        tales.iter().find_map(|(&key, tale)| {
            let giant = tale.giant.filter(|giant| giant.lake == Some(lake))?;
            let likes = defs.0[&giant.kind].fish.as_ref()?.likes(depth);
            left -= BITES[usize::from(!likes)];
            (left < 0.).then_some(key)
        })
    }
}

/// Find out which lake a rumour is about, a little at a time.
#[derive(Default)]
pub(super) struct Survey {
    lakes: lakes::Lakes,
    current: Option<[i32; 2]>,
}

impl Survey {
    /// Returns whether a lake is found.
    pub fn advance(&mut self, tales: &mut Tales, seed: u32) -> bool {
        let open = |tale: &Tale| tale.giant.is_some_and(|giant| giant.lake.is_none());
        // Finish one lake before starting another.
        let key = match self.current {
            Some(key) => key,
            None => match tales.iter().find(|(_, tale)| open(tale)) {
                Some((&key, _)) => key,
                None => return false,
            },
        };
        self.current = Some(key);
        let Some(giant) = tales.get_mut(&key).and_then(|tale| tale.giant.as_mut()) else {
            (self.current, self.lakes) = default();
            return false;
        };
        let Some(lake) = self.lakes.survey(seed, giant.at.into()) else {
            return false;
        };
        giant.lake = Some(lake);
        self.current = None;
        true
    }
}

/// Let the host hear the rumour of the first village.
#[cfg(all(test, feature = "debug-tools"))]
pub(crate) fn start(world: &mut World) {
    world.resource_scope(|world, mut state: Mut<WorldState>| {
        let id = game_network::HOST_ID;
        let ask = super::action::Action::Ask.request(state.members[&id].ack + 1);
        let at = village::counter(state.seed);
        assert!(state.ask(world.resource::<Catalog>(), id, at, ask));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::{
        action::Action,
        fishing::{Input, Line},
        session::{decode, encode},
    };
    use game_network::HOST_ID as ID;

    fn world() -> (Catalog, WorldState, Vec3) {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut c = WorldState::fresh(&defs);
        c.members.insert(ID, Member::default());
        let at = village::counter(c.seed);
        (defs, c, at)
    }

    #[test]
    fn a_village_has_one_rumour_at_a_time_about_a_real_lake() {
        let (defs, mut c, at) = world();
        let ask = |c: &mut WorldState, at, n| c.ask(&defs, ID, at, Action::Ask.request(n));
        assert!(!ask(&mut c, Vec3::ZERO, 1) && !c.members[&ID].success);
        assert!(!ask(&mut c, Vec3::INFINITY, 2));
        assert!(ask(&mut c, at, 3) && c.members[&ID].success);
        let before = c.tales.clone();
        assert!(!ask(&mut c, at, 4) && c.members[&ID].success);
        assert_eq!(c.tales, before);
        let mut survey = Survey::default();
        assert!((0..5000).any(|_| survey.advance(&mut c.tales, c.seed)));
        assert!(!survey.advance(&mut c.tales, c.seed));
        let giant = c.tales.values().next().unwrap().giant.unwrap();
        assert!(giant.lake.is_some());
        assert!(c.valid(&defs));
        assert_eq!(decode(&encode(&c), &defs), Some(c.clone()));
        c.tales
            .values_mut()
            .next()
            .unwrap()
            .giant
            .as_mut()
            .unwrap()
            .kind = 2;
        assert!(!c.valid(&defs));
    }

    #[test]
    fn rumours_differ_and_name_fish_far_above_the_usual_size() {
        let (defs, c, _) = world();
        let mut kinds = std::collections::HashSet::new();
        for village in village::closest(c.seed, Vec2::ZERO) {
            let giants: Vec<_> = (0..12)
                .map(|landed| invent(&defs, c.seed, &village, landed).unwrap())
                .collect();
            for giant in &giants {
                let fish = defs.0[&giant.kind].fish.as_ref().unwrap();
                let size = giant.grams as f32 / fish.max_g() as f32;
                assert!((1.79..2.21).contains(&size), "{size}");
                let at = Vec2::from(giant.at);
                assert!(fish.likes(lakes::depth(c.seed, at)) && lakes::fits(c.seed, at));
                assert!((250.0..1250.).contains(&at.distance(village.at)), "{at}");
                // Every rumour of a village is about one lake.
                let lake = |at| {
                    let mut lakes = lakes::Lakes::default();
                    (0..5000).find_map(|_| lakes.survey(c.seed, at)).unwrap()
                };
                assert_eq!(lake(at), lake(giants[0].at.into()));
                kinds.insert(giant.kind);
            }
            assert!(giants.iter().any(|giant| giant.at != giants[0].at));
        }
        assert!(kinds.len() >= 3, "{kinds:?}");
    }

    #[test]
    fn every_village_has_its_own_lake() {
        for seed in [crate::wilds::DEFAULT_SEED, 1, 77] {
            for x in -4..=4 {
                for z in -4..=4 {
                    let village = village::closest(seed, Vec2::new(x as f32, z as f32) * 1500.)[0];
                    let lake = water(seed, &village);
                    assert!(lake.is_some(), "{seed} {}", village.name());
                }
            }
        }
    }

    #[test]
    fn the_host_gives_bigger_fish_only_in_the_lake_of_the_rumour() {
        let (defs, mut c, at) = world();
        for kind in [fishing::ROD, fishing::JIG] {
            let unit = Instance::new(kind, defs.0[&kind].grams);
            let pack = &mut c.members.get_mut(&ID).unwrap().pack;
            assert!(pack.insert(&defs, PACK, c.next, unit));
            c.next += 1;
        }
        assert!(c.ask(&defs, ID, at, Action::Ask.request(1)));
        let giant = c.tales.values_mut().next().unwrap().giant.as_mut().unwrap();
        giant.lake = Some([5, 5]);
        let spot = lakes::surface(giant.at.into());
        c.holes.push(fishing::Hole {
            point: giant.at,
            lake: None,
        });
        let mut seq = 1;
        let mut mean = |lake| {
            c.holes[0].lake = Some(lake);
            let mut share = vec![];
            for _ in 0..600 {
                c.members.get_mut(&ID).unwrap().line = Line::Idle;
                c.fish(
                    &defs,
                    ID,
                    spot,
                    Action::Fish(Input::Lower).request(seq + 1),
                    0.,
                );
                let m = c.members.get_mut(&ID).unwrap();
                let (_, bite, _) = m.line.active().unwrap();
                fishing::advance(m, &c.holes, spot, bite, &defs);
                let strike = Action::Fish(Input::Strike).request(seq + 2);
                c.fish(&defs, ID, spot, strike, bite + 0.1);
                seq += 2;
                let m = &c.members[&ID];
                let Line::Reeling(_, kind, g, _) = m.line else {
                    panic!("no fish");
                };
                if m.giant.is_none() {
                    share.push(g as f32 / defs.0[&kind].fish.as_ref().unwrap().max_g() as f32);
                }
            }
            share.iter().sum::<f32>() / share.len() as f32
        };
        let (usual, famous) = (mean([6, 5]), mean([5, 5]));
        assert!((1.5..2.2).contains(&(famous / usual)), "{usual} {famous}");
    }

    /// Two players fish in the lake of the rumour. The first to land it has it.
    #[test]
    fn the_giant_bites_rarely_only_in_its_lake_and_is_landed_once() {
        let (defs, mut c, at) = world();
        let guest = ID + 1;
        c.members.insert(guest, Member::default());
        for id in [ID, guest] {
            for kind in [fishing::ROD, fishing::JIG] {
                let unit = Instance::new(kind, defs.0[&kind].grams);
                let pack = &mut c.members.get_mut(&id).unwrap().pack;
                assert!(pack.insert(&defs, PACK, c.next, unit));
                c.next += 1;
            }
        }
        assert!(c.ask(&defs, ID, at, Action::Ask.request(1)));
        let (&key, tale) = c.tales.iter_mut().next().unwrap();
        let giant = tale.giant.as_mut().unwrap();
        giant.lake = Some([5, 5]);
        let giant = *giant;
        let spot = lakes::surface(giant.at.into());
        c.holes.push(fishing::Hole {
            point: giant.at,
            lake: Some([6, 5]),
        });
        let mut seq = 1;
        let mut lower = |c: &mut WorldState, id, now: f64| {
            seq += 1;
            c.members.get_mut(&id).unwrap().line = Line::Idle;
            c.fish(
                &defs,
                id,
                spot,
                Action::Fish(Input::Lower).request(seq),
                now,
            );
            assert!(c.members[&id].success);
            c.members[&id].giant.is_some()
        };
        assert!((0..400).all(|n| !lower(&mut c, ID, f64::from(n))));
        c.holes[0].lake = giant.lake;
        let bites = (0..1000)
            .filter(|&n| lower(&mut c, ID, f64::from(n)))
            .count();
        assert!((60..140).contains(&bites), "{bites}");
        for id in [ID, guest] {
            assert!((0..500).any(|_| lower(&mut c, id, 0.)));
            let (_, bite, kind) = c.members[&id].line.active().unwrap();
            assert_eq!(kind, giant.kind);
            fishing::advance(c.members.get_mut(&id).unwrap(), &c.holes, spot, bite, &defs);
            let strike = Action::Fish(Input::Strike).request(5000);
            c.fish(&defs, id, spot, strike, bite + 0.1);
            assert!(matches!(c.members[&id].line, Line::Reeling(_, _, g, _) if g == giant.grams));
        }
        assert!(c.valid(&defs));
        let reel = |c: &mut WorldState, id| {
            (0..8_u32).any(|n| c.handle_catch(&defs, id, spot, Action::Reel.request(6000 + n), 1.))
        };
        assert!(reel(&mut c, guest), "landing it has to be saved");
        assert!(matches!(c.members[&guest].line, Line::Caught(_, g, _) if g == giant.grams));
        assert_eq!(
            c.tales[&key],
            Tale {
                landed: 1,
                giant: None
            }
        );
        // The other one pulls up an empty line.
        assert!(!reel(&mut c, ID));
        assert_eq!(c.members[&ID].line, Line::Missed);
        assert!(c.ask(&defs, ID, at, Action::Ask.request(7000)));
        assert_ne!(c.tales[&key].giant.unwrap().at, giant.at);
    }
}
