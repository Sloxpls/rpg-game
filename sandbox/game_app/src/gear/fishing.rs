//! Session-only holes and lines. Only the host advances bites and awards items.
use super::{items::*, world::*};
use crate::wilds::lakes;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub(super) mod view;

pub const AUGER: Item = 2;
pub const ROD: Item = 3;
pub const JIG: Item = 4;
/// Holes in one session.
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
            && (20.0..=60.).contains(&self.wait_s)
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

    /// Whether it prefers this depth.
    pub fn likes(&self, depth: f32) -> bool {
        (self.depth.0..=self.depth.1).contains(&depth)
    }

    pub fn range(&self) -> [f32; 2] {
        self.depth.into()
    }

    /// The heaviest usual one.
    pub fn max_g(&self) -> u32 {
        self.max_g
    }

    /// How likely this species is at a depth. Strays are rare but possible.
    fn chance(&self, depth: f32) -> f32 {
        let shallower = (self.depth.0 - depth).max(0.);
        let deeper = (depth - self.depth.1).max(0.);
        // Fish can feed below their preferred depth. Retain a meaningful
        // chance there, while keeping deep-water species uncommon in shallows.
        let shallow_weight = (1. - shallower / 2.5).max(0.03);
        let deep_weight = 0.13 + 0.87 * (-deeper / 2.5).exp();
        self.common * shallow_weight * deep_weight
    }
}

pub(super) const CARBON: Item = 13;
pub(super) const GLOW: Item = 14;

// A basin consistently favours one of the two rarer species, even after restart.
fn favourite(seed: u32, lake: [i32; 2]) -> Item {
    if chance([seed, lake[0] as u32, lake[1] as u32, 71]) < 0.5 {
        11
    } else {
        12
    }
}

fn species(defs: &Catalog, depth: f32, roll: f32, local: Option<Item>, glow: bool) -> Item {
    let fish = || {
        defs.0.values().filter_map(|d| {
            let base = d.fish.as_ref()?.chance(depth);
            let population = if Some(d.id) == local { 3. } else { 1. };
            let lure = if glow && matches!(d.id, 11 | 12) {
                2.5
            } else {
                1.
            };
            Some((d.id, base * population * lure))
        })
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

/// Where a fish lies between the smallest (0) and the largest usual one (1). In a lake that people
/// tell of, big ones are common and some are larger than usual.
fn size(roll: f32, famous: bool) -> f32 {
    if famous {
        roll.powf(0.8) * 1.25
    } else {
        roll.powi(2)
    }
}

/// A number from 0 to 1 that the host can derive again for the same event.
pub(super) fn chance(event: [u32; 4]) -> f32 {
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
    Holding(Serial),
    Waiting(usize, f64, Item),
    Jigged(usize, f64, Item),
    Bite(usize, f64, Item),
    Missed,
    /// Hole, species, weight and pulls left.
    Reeling(usize, Item, u32, u8),
    /// The catch stays out of the pack until the player decides its fate.
    Caught(Item, u32, u8),
}
impl Line {
    pub(super) fn active(self) -> Option<(usize, f64, Item)> {
        match self {
            Self::Reeling(i, kind, ..) => Some((i, 0., kind)),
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
pub(super) fn rod(kind: Item) -> bool {
    matches!(kind, ROD | CARBON)
}

pub fn valid(c: &WorldState, defs: &Catalog) -> bool {
    let known = |kind| defs.0.get(&kind).is_some_and(|d| d.fish.is_some());
    c.holes.len() <= LIMIT
        && c.holes.iter().all(|h| Vec2::from(h.point).is_finite())
        && c.members.values().all(|m| match m.line {
            Line::Caught(kind, g, left) => {
                known(kind) && (1..=PACK).contains(&g) && left <= super::catch::hits(g)
            }
            Line::Reeling(i, kind, g, left) => {
                i < c.holes.len()
                    && known(kind)
                    && (1..=PACK).contains(&g)
                    && (1..=super::catch::pulls(g)).contains(&left)
            }
            Line::Holding(id) => m
                .pack
                .0
                .get(&id)
                .is_some_and(|u| known(u.kind) || rod(u.kind)),
            line => line
                .active()
                .is_none_or(|(i, t, kind)| i < c.holes.len() && t.is_finite() && known(kind)),
        })
}
fn has(m: &Member, kind: Item) -> bool {
    m.pack.0.values().any(|v| v.kind == kind && v.condition > 0)
}
fn tackle(m: &Member) -> bool {
    (has(m, ROD) || has(m, CARBON)) && (has(m, JIG) || has(m, GLOW))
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
    if !has(m, AUGER) {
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
            Some(AUGER) => return placement(c, m, at).map(|_| Input::Drill),
            Some(ROD | JIG | CARBON | GLOW) | None => {}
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
    if matches!(m.line, Line::Holding(_)) && !at.is_finite() {
        m.line = Line::Idle;
        return true;
    }
    let Some((i, t, kind)) = m.line.active() else {
        return false;
    };
    if !at.is_finite()
        || (at.y - lakes::surface(holes[i].point.into()).y).abs() > 1.35
        || at.xz().distance(holes[i].point.into()) > 1.6
        || !tackle(m)
    {
        m.line = Line::Idle;
    } else if matches!(m.line, Line::Reeling(..)) {
        return false;
    } else if now >= t {
        m.line = if matches!(m.line, Line::Bite(..)) {
            Line::Missed
        } else {
            let strike = defs.0[&kind].fish.as_ref().map_or(1., |f| f.strike_s);
            Line::Bite(
                i,
                now + strike + if has(m, CARBON) { 0.45 } else { 0. },
                kind,
            )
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
        if matches!(m.line, Line::Caught(..) | Line::Reeling(..)) {
            return false;
        }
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
                let local = self.holes[i].lake.map(|lake| favourite(self.seed, lake));
                let lake = self.holes[i].lake;
                m.giant = Self::tempted(&self.tales, defs, lake, depth, roll(i, 4));
                let giant = m.giant.and_then(|key| self.tales.get(&key)?.giant);
                let kind = giant.map_or_else(
                    || species(defs, depth, roll(i, 1), local, has(m, GLOW)),
                    |giant| giant.kind,
                );
                let Some(rules) = fish(kind) else {
                    return false;
                };
                let wait = (rules.wait_s + 32. * (f64::from(roll(i, 2)) - 0.5)).clamp(20., 60.);
                m.line = Line::Waiting(i, now + wait, kind);
            }
            (6, Line::Waiting(i, t, kind)) => {
                m.line = Line::Jigged(i, (t - 20.).max(now + 1.).min(t), kind)
            }
            (7, Line::Bite(i, end, kind))
                if now < end && tackle(m) && p.distance(self.holes[i].point.into()) <= 1.6 =>
            {
                let Some(rules) = fish(kind) else {
                    return false;
                };
                // Most fish are small, and a big one is worth remembering.
                let size = size(roll(i, 3), Self::famous(&self.tales, self.holes[i].lake));
                let g = rules.min_g + ((rules.max_g - rules.min_g) as f32 * size).round() as u32;
                let g = g.min(PACK);
                // Someone else may have landed the giant meanwhile.
                let giant = m.giant.and_then(|key| self.tales.get(&key)?.giant);
                if giant.is_none() {
                    m.giant = None;
                }
                let g = giant.map_or(g, |giant| giant.grams);
                m.line = Line::Reeling(i, kind, g, super::catch::pulls(g));
            }
            (7, Line::Waiting(..) | Line::Jigged(..)) => m.line = Line::Missed,
            _ => return false,
        }
        m.success = true;
        false // Only keeping or picking up a catch adds it to the save.
    }
}

/// Tell the player why nothing happened. Progress is shown by `hint`.
pub fn reply(m: &Member) -> &'static str {
    if m.success {
        ""
    } else {
        "Check gear and distance"
    }
}

pub fn hint(c: &WorldState, defs: &Catalog, m: &Member, at: Vec3) -> Option<String> {
    if let Line::Caught(kind, g, left) = m.line {
        let d = &defs.0[&kind];
        let length = d.fish.as_ref()?.length_cm(g);
        let value = defs.worth(Instance::new(kind, g))?;
        let instruction = if left == 0 {
            "K   Keep     G   Drop".to_owned()
        } else {
            format!("H   Whack fish    {left} left")
        };
        return Some(format!(
            "{}   {g} g   {length:.1} cm   about {value} kr\n{instruction}",
            d.name
        ));
    }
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
        |lake| {
            let name = defs
                .0
                .get(&favourite(c.seed, lake))
                .map_or("", |d| d.name.as_str());
            let big = if WorldState::famous(&c.tales, hole.lake) {
                "  /  Big fish"
            } else {
                ""
            };
            format!("{}  /  {name}{big}", lakes::name(c.seed, lake))
        },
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
        Line::Reeling(_, _, g, left) => {
            let total = super::catch::pulls(g);
            let fish = if m.giant.is_some() {
                "It is HUGE!"
            } else {
                "Fish on!"
            };
            return Some(format!(
                "{fish}    F   Reel in\n{} / {total} pulls    {}% landed",
                total - left,
                100 * (total - left) as u16 / total as u16
            ));
        }
        Line::Caught(..) => return None,
        Line::Holding(id) if rod(m.pack.0[&id].kind) => "F   Lower jig",
        Line::Holding(_) => "F   Put away and fish",
        Line::Idle if !tackle(m) => "Need ice rod and jig",
        Line::Idle => "F   Lower jig",
    };
    Some(format!("{lake}   {depth:.1} m\n{tip}"))
}

#[cfg(test)]
mod tests;
