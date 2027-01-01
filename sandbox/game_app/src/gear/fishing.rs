//! Session-only holes and lines. Only the host advances bites and awards items.
use super::model::*;
use crate::wilds::lakes;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const LIMIT: usize = 256;
const PERCH: Item = 5;
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Perch {
    min_g: u32,
    max_g: u32,
    wait_s: f64,
    strike_s: f64,
}
impl Perch {
    pub fn valid(self) -> bool {
        self.min_g > 0
            && self.min_g < self.max_g
            && self.max_g <= PACK
            && (2.0..=60.).contains(&self.wait_s)
            && (0.5..=5.).contains(&self.strike_s)
    }
}
// A fixed length-weight curve keeps old saves and individual fish consistent.
pub fn length_cm(g: u32) -> f32 {
    (g as f32 / 0.013).cbrt()
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub point: [f32; 2],
    pub(super) lake: Option<[i32; 2]>,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum Line {
    #[default]
    Idle,
    Waiting(usize, f64),
    Jigged(usize, f64),
    Bite(usize, f64),
    Missed,
    Landed(u32),
    Full,
}
impl Line {
    pub(super) fn active(self) -> Option<(usize, f64)> {
        match self {
            Self::Waiting(i, t) | Self::Jigged(i, t) | Self::Bite(i, t) => Some((i, t)),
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
pub fn valid(c: &Camp) -> bool {
    c.holes.len() <= LIMIT
        && c.holes.iter().all(|h| Vec2::from(h.point).is_finite())
        && c.members.values().all(|m| {
            m.line
                .active()
                .is_none_or(|(i, t)| i < c.holes.len() && t.is_finite())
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
pub fn input(c: &Camp, m: &Member, at: Vec3, jig: bool) -> Option<Input> {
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

pub fn advance(m: &mut Member, holes: &[Hole], at: Vec3, now: f64, rules: Perch) -> bool {
    let Some((i, t)) = m.line.active() else {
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
            Line::Bite(i, now + rules.strike_s)
        };
    } else {
        return false;
    }
    true
}

impl Camp {
    pub(super) fn fish(
        &mut self,
        defs: &Catalog,
        id: u64,
        at: Vec3,
        command: u64,
        now: f64,
    ) -> bool {
        let Some(m) = self.members.get_mut(&id) else {
            return false;
        };
        let seq = (command >> 32) as u32;
        if seq <= m.ack {
            return false;
        }
        m.ack = seq;
        m.success = false;
        let Some(p) = lakes::spot(self.seed, at) else {
            return false;
        };
        let rules = defs.0[&PERCH].perch.unwrap();
        let near = nearest(&self.holes, p);
        let op = command as u32;
        match (op, m.line) {
            (4, _) if near.is_none() && has(m, 2) && self.holes.len() < LIMIT => {
                let offset = p + Vec2::X * 0.75;
                let point = lakes::spot(self.seed, lakes::surface(offset))
                    .filter(|&q| nearest(&self.holes, q).is_none())
                    .unwrap_or(p);
                self.holes.push(Hole {
                    point: point.to_array(),
                    lake: None,
                });
                m.line = Line::Idle;
            }
            (5, line) if line.active().is_none() && tackle(m) => {
                let Some(i) = near else { return false };
                let depth = lakes::depth(self.seed, self.holes[i].point.into());
                let factor = 0.65 + 0.07 * (depth - 4.).abs().min(9.) as f64;
                m.line = Line::Waiting(i, now + rules.wait_s * factor);
            }
            (6, Line::Waiting(i, t)) => m.line = Line::Jigged(i, now + (t - now) * 0.45),
            (7, Line::Bite(i, end))
                if now < end && tackle(m) && p.distance(self.holes[i].point.into()) <= 1.6 =>
            {
                let mut roll = self.seed
                    ^ self.next.wrapping_mul(0x9e3779b9)
                    ^ (i as u32)
                    ^ seq.rotate_left(13);
                roll = (roll ^ (roll >> 16)).wrapping_mul(0x7feb352d);
                roll = (roll ^ (roll >> 15)).wrapping_mul(0x846ca68b);
                let g = rules.min_g + (roll ^ (roll >> 16)) % (rules.max_g - rules.min_g + 1);
                if !m
                    .pack
                    .insert(defs, PACK, self.next, Instance::new(PERCH, g))
                {
                    m.line = Line::Full;
                    return false;
                }
                self.next += 1;
                m.line = Line::Landed(g);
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

pub fn hint(c: &Camp, m: &Member, at: Vec3) -> Option<String> {
    let p = lakes::spot(c.seed, at)?;
    let Some(i) = nearest(&c.holes, p) else {
        return Some(format!(
            "Ice   {:.1} m    {}",
            lakes::depth(c.seed, p),
            if c.holes.len() >= LIMIT {
                "Hole limit reached"
            } else if has(m, 2) {
                "F   Drill hole"
            } else {
                "Need hand auger"
            }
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
        Line::Bite(..) => ">>>   BITE !    F   STRIKE   <<<",
        Line::Missed => "Missed!    F   Lower jig again",
        Line::Full => "Backpack full",
        Line::Landed(g) => {
            return Some(format!(
                "{lake}   {depth:.1} m\nPerch   {g} g   {:.1} cm     F   Fish again",
                length_cm(g)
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
    use game_network::HOST_ID as ID;
    const AT: Vec3 = Vec3::new(72., -4., -86.);
    #[test]
    fn host_checks_ice_gear_distance_time_and_capacity() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut c = Camp::fresh(&defs);

        let rules = defs.0[&5].perch.unwrap();
        c.members.insert(ID, Member::default());
        let send = |c: &mut Camp, op, seq, at, now| {
            c.fish(&defs, ID, at, Action::Fish(op).request(seq), now)
        };
        let tick = |c: &mut Camp, at, now| {
            advance(c.members.get_mut(&ID).unwrap(), &c.holes, at, now, rules)
        };
        send(&mut c, Input::Drill, 1, AT, 0.);
        assert!(c.holes.is_empty());
        for id in 2..=4 {
            assert!(c.apply(&defs, ID, LOCKER, Action::Take(id).request(id)));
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
        tick(&mut c, AT, 12.);
        tick(&mut c, AT, 14.);
        assert_eq!(c.members[&ID].line, Line::Missed);
        send(&mut c, Input::Lower, 12, AT, 15.);
        tick(&mut c, AT, 25.);
        assert!(send(&mut c, Input::Strike, 13, AT, 25.1));
        assert!(!send(&mut c, Input::Strike, 13, AT, 25.1));
        assert_eq!(c.next, 10);
        assert_eq!(c.members[&ID].pack.0[&9].kind, 5);
        c.members
            .get_mut(&ID)
            .unwrap()
            .pack
            .0
            .get_mut(&9)
            .unwrap()
            .grams = PACK - 5165;
        send(&mut c, Input::Lower, 14, AT, 26.);
        tick(&mut c, AT, 36.);
        assert!(!send(&mut c, Input::Strike, 15, AT, 36.1));
        assert_eq!(c.members[&ID].line, Line::Full);
        assert_eq!(c.next, 10);
        assert!(c.valid(&defs));
    }
    #[test]
    fn invalid_perch_settings_fail_loading() {
        let path = std::env::temp_dir().join(format!("perch-{}.ron", std::process::id()));
        let data = include_str!("../../../../content/items.ron");
        for invalid in [
            data.replace("1.4", "0.0"),
            data.replace("1350", "10"),
            data.replace("6.0", "NaN"),
        ] {
            std::fs::write(&path, invalid).unwrap();
            assert!(Catalog::load(path.to_str().unwrap()).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }
}
