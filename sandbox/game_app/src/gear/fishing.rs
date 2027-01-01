//! Session-only holes and lines. Only the host advances bites and awards items.
use super::{items::*, world::*};
use crate::wilds::lakes;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const LIMIT: usize = 256;
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fish {
    min_g: u32,
    max_g: u32,
    wait_s: f64,
    strike_s: f64,
    /// It mostly bites between these depths in metres.
    depth: (f32, f32),
    /// Compared with other species at their best depth.
    common: f32,
    shape: f32,
    /// How the bite feels.
    bite: String,
    /// Kronor for a kilo.
    pub sell: u32,
}
impl Fish {
    pub fn valid(&self) -> bool {
        self.min_g > 0
            && self.min_g < self.max_g
            && self.max_g <= PACK
            && (2.0..=60.).contains(&self.wait_s)
            && (0.5..=5.).contains(&self.strike_s)
            && self.depth.0 >= 0.
            && self.depth.0 < self.depth.1
            && self.depth.1.is_finite()
            && (0.01..=100.).contains(&self.common)
            && (0.001..=0.1).contains(&self.shape)
            && !self.bite.trim().is_empty()
            && (1..=10_000).contains(&self.sell)
    }

    // A fixed length-weight curve keeps old saves and individual fish consistent.
    pub fn length_cm(&self, g: u32) -> f32 {
        (g as f32 / self.shape).cbrt()
    }

    /// How likely this species is at a depth. Strays are rare but possible.
    fn chance(&self, depth: f32) -> f32 {
        let outside = (self.depth.0 - depth).max(depth - self.depth.1).max(0.);
        self.common * (1. - outside / 2.5).max(0.03)
    }
}

/// Pick a species for a depth with a roll from 0 to 1.
fn species(defs: &Catalog, depth: f32, roll: f32) -> Item {
    let fish = || {
        defs.0
            .values()
            .filter_map(|d| Some((d.id, d.fish.as_ref()?.chance(depth))))
    };
    let mut left = roll * fish().map(|(_, chance)| chance).sum::<f32>();
    let mut last = 0;
    for (kind, chance) in fish() {
        last = kind;
        left -= chance;
        if left < 0. {
            break;
        }
    }
    last
}

/// A number from 0 to 1 that the host can derive again for the same event.
fn chance(event: [u32; 4]) -> f32 {
    let mut roll = 0_u32;
    for part in event {
        roll = (roll ^ part).wrapping_mul(0x9e3779b9);
        roll = (roll ^ (roll >> 16)).wrapping_mul(0x7feb352d);
        roll = (roll ^ (roll >> 15)).wrapping_mul(0x846ca68b);
        roll ^= roll >> 16;
    }
    (roll >> 8) as f32 / 16_777_216.
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub point: [f32; 2],
    pub(super) lake: Option<[i32; 2]>,
}
/// Hole, time of the next event and the species that is coming.
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum Line {
    #[default]
    Idle,
    Waiting(usize, f64, Item),
    Jigged(usize, f64, Item),
    Bite(usize, f64, Item),
    Missed,
    Landed(Item, u32),
    Full,
}
impl Line {
    pub(super) fn active(self) -> Option<(usize, f64, Item)> {
        match self {
            Self::Waiting(i, t, kind) | Self::Jigged(i, t, kind) | Self::Bite(i, t, kind) => {
                Some((i, t, kind))
            }
            _ => None,
        }
    }
}
#[derive(Clone, Copy)]
pub enum Input {
    Drill = 4,
    Lower = 5,
    Jig = 6,
    Strike = 7,
}
pub fn valid(c: &WorldState, defs: &Catalog) -> bool {
    let known = |kind| defs.0.get(&kind).is_some_and(|d| d.fish.is_some());
    c.holes.len() <= LIMIT
        && c.holes.iter().all(|h| Vec2::from(h.point).is_finite())
        && c.members.values().all(|m| match m.line {
            Line::Landed(kind, _) => known(kind),
            line => line
                .active()
                .is_none_or(|(i, t, kind)| i < c.holes.len() && t.is_finite() && known(kind)),
        })
}
fn has(m: &Member, kind: Item) -> bool {
    m.pack.0.values().any(|v| v.kind == kind && v.condition > 0)
}
fn tackle(m: &Member) -> bool {
    has(m, 3) && has(m, 4)
}
fn nearest(holes: &[Hole], p: Vec2) -> Option<usize> {
    holes
        .iter()
        .enumerate()
        .map(|(i, h)| (i, p.distance_squared(h.point.into())))
        .filter(|(_, d)| *d <= 1.6 * 1.6)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}
pub(super) fn placement(c: &WorldState, m: &Member, at: Vec3) -> Result<Vec2, &'static str> {
    if !has(m, 2) {
        return Err("Need a working hand auger");
    }
    let p = lakes::check(c.seed, at)?;
    if c.holes.len() >= LIMIT {
        return Err("Session hole limit reached");
    }
    if nearest(&c.holes, p).is_some() {
        return Err("Already by a hole  /  move 1.6 m away");
    }
    [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y, Vec2::ZERO]
        .into_iter()
        .map(|d| p + d * 0.75)
        .find(|&q| nearest(&c.holes, q).is_none() && lakes::fits(c.seed, q))
        .ok_or("Move farther from the shore or another hole")
}
pub(super) fn tool(
    c: &WorldState,
    m: &Member,
    at: Vec3,
    jig: bool,
    kind: Option<Item>,
) -> Result<Input, &'static str> {
    if !jig {
        match kind {
            Some(2) => return placement(c, m, at).map(|_| Input::Drill),
            Some(3 | 4) | None => {}
            Some(0) => return Err("Empty slot  /  select your auger or rod"),
            _ => return Err("Select the auger or ice rod to fish"),
        }
    }
    lakes::check(c.seed, at)?;
    let op = input(c, m, at, jig).ok_or("Lower the jig first  /  one jig per drop")?;
    match op {
        Input::Drill if kind.is_some() => Err("Move to a hole or select the hand auger"),
        Input::Drill => placement(c, m, at).map(|_| op),
        Input::Lower if !tackle(m) => Err("Need an ice rod and jig"),
        _ => Ok(op),
    }
}
pub fn input(c: &WorldState, m: &Member, at: Vec3, jig: bool) -> Option<Input> {
    let p = lakes::spot(c.seed, at)?;
    if jig {
        return matches!(m.line, Line::Waiting(..)).then_some(Input::Jig);
    }
    Some(if m.line.active().is_some() {
        Input::Strike
    } else if nearest(&c.holes, p).is_some() {
        Input::Lower
    } else {
        Input::Drill
    })
}

/// Find out which lake a new hole belongs to, one hole at a time. Returns whether one is done.
pub fn survey(holes: &mut [Hole], lakes: &mut lakes::Lakes, seed: u32) -> bool {
    // Holes stay in drilling order. Finish the current survey before starting another.
    if let Some(hole) = holes.iter_mut().find(|h| h.lake.is_none())
        && let Some(lake) = lakes.survey(seed, hole.point.into())
    {
        hole.lake = Some(lake);
        return true;
    }
    false
}

pub fn advance(m: &mut Member, holes: &[Hole], at: Vec3, now: f64, defs: &Catalog) -> bool {
    let Some((i, t, kind)) = m.line.active() else {
        return false;
    };
    if !at.is_finite()
        || (at.y - lakes::surface(holes[i].point.into()).y).abs() > 1.35
        || at.xz().distance(holes[i].point.into()) > 1.6
        || !tackle(m)
    {
        m.line = Line::Idle;
    } else if now >= t {
        m.line = if matches!(m.line, Line::Bite(..)) {
            Line::Missed
        } else {
            let strike = defs.0[&kind].fish.as_ref().map_or(1., |f| f.strike_s);
            Line::Bite(i, now + strike, kind)
        };
    } else {
        return false;
    }
    true
}

impl WorldState {
    pub(super) fn fish(
        &mut self,
        defs: &Catalog,
        id: u64,
        at: Vec3,
        command: u64,
        now: f64,
    ) -> bool {
        let Some(player) = self.members.get(&id) else {
            return false;
        };
        let drill = if command as u32 == Input::Drill as u32 {
            placement(self, player, at).ok()
        } else {
            None
        };
        let Some(m) = self.members.get_mut(&id) else {
            return false;
        };
        if !m.accept(command) {
            return false;
        }
        let seq = m.ack;
        let Some(p) = lakes::spot(self.seed, at) else {
            return false;
        };
        let fish = |kind: Item| defs.0.get(&kind).and_then(|d| d.fish.as_ref());
        let roll = |i: usize, channel: u32| {
            chance([
                self.seed,
                self.next,
                i as u32 | (channel << 16),
                seq ^ (id as u32).rotate_left(16),
            ])
        };
        let near = nearest(&self.holes, p);
        let op = command as u32;
        match (op, m.line) {
            (4, _) => {
                let Some(point) = drill else { return false };
                self.holes.push(Hole {
                    point: point.to_array(),
                    lake: None,
                });
                m.line = Line::Idle;
            }
            (5, line) if line.active().is_none() && tackle(m) => {
                let Some(i) = near else { return false };
                let depth = lakes::depth(self.seed, self.holes[i].point.into());
                let kind = species(defs, depth, roll(i, 1));
                let Some(rules) = fish(kind) else {
                    return false;
                };
                let patience = 0.7 + 0.6 * f64::from(roll(i, 2));
                m.line = Line::Waiting(i, now + rules.wait_s * patience, kind);
            }
            (6, Line::Waiting(i, t, kind)) => {
                m.line = Line::Jigged(i, now + (t - now) * 0.45, kind)
            }
            (7, Line::Bite(i, end, kind))
                if now < end && tackle(m) && p.distance(self.holes[i].point.into()) <= 1.6 =>
            {
                let Some(rules) = fish(kind) else {
                    return false;
                };
                // Most fish are small, and a big one is worth remembering.
                let size = roll(i, 3).powi(2);
                let g = rules.min_g + ((rules.max_g - rules.min_g) as f32 * size).round() as u32;
                if !m.pack.insert(defs, PACK, self.next, Instance::new(kind, g)) {
                    m.line = Line::Full;
                    return false;
                }
                self.next += 1;
                m.line = Line::Landed(kind, g);
                m.success = true;
                return true;
            }
            (7, Line::Waiting(..) | Line::Jigged(..)) => m.line = Line::Missed,
            _ => return false,
        }
        m.success = true;
        false // Only a landed fish changes the save.
    }
}

/// Tell the player why nothing happened. Progress is shown by `hint`.
pub fn reply(m: &Member) -> &'static str {
    if m.success || matches!(m.line, Line::Full) {
        ""
    } else {
        "Check gear and distance"
    }
}

pub fn hint(c: &WorldState, defs: &Catalog, m: &Member, at: Vec3) -> Option<String> {
    let p = lakes::spot(c.seed, at)?;
    let Some(i) = nearest(&c.holes, p) else {
        return Some(format!(
            "Ice   {:.1} m    {}",
            lakes::depth(c.seed, p),
            placement(c, m, at).err().unwrap_or("F   Drill hole")
        ));
    };
    let hole = c.holes[i];
    let lake = hole.lake.map_or_else(
        || "Surveying lake...".into(),
        |[x, z]| format!("Lake {x}/{z}"),
    );
    let depth = lakes::depth(c.seed, hole.point.into());
    let tip = match m.line {
        Line::Waiting(..) => "Line down    J   Jig     F   Strike",
        Line::Jigged(..) => "Jig moving...   Watch for a bite",
        Line::Bite(_, _, kind) => {
            let feel = defs.0[&kind].fish.as_ref().map_or("", |f| &f.bite);
            return Some(format!(
                "{lake}   {depth:.1} m\n>>>   BITE !   {feel}    F   STRIKE   <<<"
            ));
        }
        Line::Missed => "Missed!    F   Lower jig again",
        Line::Full if (0..SLOTS).all(|slot| m.pack.first(slot).is_some()) => {
            "No free slot. The fish got away"
        }
        Line::Full => "Too heavy for your backpack. The fish got away",
        Line::Landed(kind, g) => {
            let caught = &defs.0[&kind];
            let length = caught.fish.as_ref().map_or(0., |f| f.length_cm(g));
            let worth = defs.worth(Instance::new(kind, g)).unwrap_or(0);
            return Some(format!(
                "{lake}   {depth:.1} m\n{}   {g} g   {length:.1} cm   {worth} kr     F   Fish again",
                caught.name
            ));
        }
        Line::Idle if !tackle(m) => "Need ice rod and jig",
        Line::Idle => "F   Lower jig",
    };
    Some(format!("{lake}   {depth:.1} m\n{tip}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::{action::Action, places::LOCKER};
    use game_network::HOST_ID as ID;
    const AT: Vec3 = Vec3::new(72., -4., -86.);
    #[test]
    fn drill_again_after_landing_and_changing_lakes() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut c = WorldState::fresh(&defs);
        c.members.insert(ID, Member::default());
        for id in 2..=4 {
            assert!(c.carry(&defs, ID, LOCKER, Action::Take(id).request(id)));
        }
        let mut seq = 4;
        for (index, at) in [
            AT,
            AT + Vec3::X * 6.,
            (-100..100)
                .map(|i| Vec3::new(i as f32 * 30., -4., 600.))
                .find(|&at| placement(&c, &c.members[&ID], at).is_ok())
                .unwrap(),
        ]
        .into_iter()
        .enumerate()
        {
            let now = index as f64 * 20.;
            for (op, t) in [
                (Input::Drill, now),
                (Input::Lower, now + 0.1),
                (Input::Strike, now + 12.),
            ] {
                advance(c.members.get_mut(&ID).unwrap(), &c.holes, at, t, &defs);
                seq += 1;
                let action = input(&c, &c.members[&ID], at, false).unwrap();
                assert_eq!(action as u8, op as u8);
                c.fish(&defs, ID, at, Action::Fish(action).request(seq), t);
                assert!(c.members[&ID].success);
            }
            assert_eq!(c.holes.len(), index + 1);
            assert!(matches!(c.members[&ID].line, Line::Landed(..)));
        }
    }
    #[test]
    fn host_checks_ice_gear_distance_time_and_capacity() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut c = WorldState::fresh(&defs);
        c.members.insert(ID, Member::default());
        let send = |c: &mut WorldState, op, seq, at, now| {
            c.fish(&defs, ID, at, Action::Fish(op).request(seq), now)
        };
        let tick = |c: &mut WorldState, at, now| {
            advance(c.members.get_mut(&ID).unwrap(), &c.holes, at, now, &defs)
        };
        send(&mut c, Input::Drill, 1, AT, 0.);
        assert!(c.holes.is_empty());
        for id in 2..=4 {
            assert!(c.carry(&defs, ID, LOCKER, Action::Take(id).request(id)));
        }
        send(&mut c, Input::Drill, 5, Vec3::ZERO, 0.);
        assert!(c.holes.is_empty());
        send(&mut c, Input::Drill, 6, AT, 0.);
        send(&mut c, Input::Drill, 7, AT, 0.);
        assert_eq!(c.holes.len(), 1);
        send(&mut c, Input::Lower, 8, AT, 0.);
        send(&mut c, Input::Strike, 9, AT, 0.1);
        assert_eq!(c.members[&ID].line, Line::Missed);
        send(&mut c, Input::Lower, 10, AT, 1.);
        assert!(tick(&mut c, AT + Vec3::X * 4., 1.1));
        assert_eq!(c.members[&ID].line, Line::Idle);
        send(&mut c, Input::Lower, 11, AT, 2.);
        tick(&mut c, AT, 14.);
        tick(&mut c, AT, 17.);
        assert_eq!(c.members[&ID].line, Line::Missed);
        send(&mut c, Input::Lower, 12, AT, 18.);
        tick(&mut c, AT, 30.);
        assert!(send(&mut c, Input::Strike, 13, AT, 30.1));
        assert!(!send(&mut c, Input::Strike, 13, AT, 30.1));
        assert_eq!(c.next, 16);
        let caught = c.members[&ID].pack.0[&15];
        assert_eq!(c.members[&ID].line, Line::Landed(caught.kind, caught.grams));
        assert!(defs.worth(caught).is_some());
        c.members
            .get_mut(&ID)
            .unwrap()
            .pack
            .0
            .get_mut(&15)
            .unwrap()
            .grams = PACK - 5165;
        send(&mut c, Input::Lower, 14, AT, 31.);
        tick(&mut c, AT, 43.);
        assert!(!send(&mut c, Input::Strike, 15, AT, 43.1));
        assert_eq!(c.members[&ID].line, Line::Full);
        assert_eq!(c.next, 16);
        assert!(c.valid(&defs));
    }
    #[test]
    fn depth_decides_the_species_and_big_fish_are_rare() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let share = |depth: f32, kind: Item| {
            let caught = (0..1000).filter(|i| species(&defs, depth, *i as f32 / 1000.) == kind);
            caught.count() as f32 / 1000.
        };
        let (perch, pike, whitefish) = (5, 9, 10);
        assert!(share(1., pike) > 0.5 && share(1., whitefish) < 0.05);
        let most = share(4.5, pike).max(share(4.5, whitefish));
        assert!(share(4.5, perch) > most * 1.5);
        assert!(share(10., whitefish) > 0.8 && share(10., pike) < 0.1);
        // Every species can be caught in the first lake.
        let depths: Vec<_> = (0..30)
            .map(|i| lakes::depth(crate::wilds::DEFAULT_SEED, Vec2::new(72., -86. + i as f32)))
            .collect();
        for kind in [perch, pike, whitefish] {
            assert!(
                depths
                    .iter()
                    .any(|&depth| depth > 0.3 && share(depth, kind) > 0.4)
            );
        }
        // The rolls are spread evenly and differ between neighbouring events.
        let rolls: Vec<_> = (0..4000).map(|i| chance([7, i / 50, i % 50, 3])).collect();
        for tenth in 0..10 {
            let count = rolls.iter().filter(|r| (**r * 10.) as i32 == tenth).count();
            assert!((330..470).contains(&count), "{tenth}: {count}");
        }
    }
    #[test]
    fn invalid_fish_settings_fail_loading() {
        let path = std::env::temp_dir().join(format!("perch-{}.ron", std::process::id()));
        let data = include_str!("../../../../content/items.ron");
        for invalid in [
            data.replace("1.4", "0.0"),
            data.replace("1350", "10"),
            data.replace("wait_s: 6.0", "wait_s: NaN"),
            data.replace("(1.5, 7.0)", "(7.0, 1.5)"),
            data.replace("sell: 90", "sell: 0"),
            data.replace("buy: Some(700)", "buy: Some(0)"),
        ] {
            std::fs::write(&path, invalid).unwrap();
            assert!(Catalog::load(path.to_str().unwrap()).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }
}
