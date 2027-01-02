//! Fishable area follows the terrain mesh. Depth uses the basin before the ice clamp.
use super::land::{ICE, STEP, bottom, height, seeded_random};
use bevy::prelude::*;
use std::collections::HashSet;

// Use the same diagonal as Geometry::build. A sloping fourth corner
// belongs to the neighbouring triangle, not necessarily the ice underfoot.
fn triangle(p: Vec2) -> [IVec2; 3] {
    let grid = p / STEP as f32;
    let base = grid.floor();
    let q = base.as_ivec2();
    [
        q + IVec2::X,
        q + IVec2::Y,
        if (grid - base).element_sum() <= 1. {
            q
        } else {
            q + IVec2::ONE
        },
    ]
}
pub(crate) fn check(seed: u32, at: Vec3) -> Result<Vec2, &'static str> {
    if !at.is_finite() || !(ICE - 0.25..=ICE + 1.35).contains(&at.y) {
        return Err("Stand on the ice to drill");
    }
    let p = at.xz();
    if triangle(p)
        .into_iter()
        .any(|q| height(seed, q.as_vec2() * STEP as f32) > ICE)
    {
        return Err("Move off the bank onto solid ice");
    }
    if depth(seed, p) < 0.3 {
        return Err("Too shallow  /  find at least 0.3 m");
    }
    Ok(p)
}
pub(crate) fn spot(seed: u32, at: Vec3) -> Option<Vec2> {
    check(seed, at).ok()
}
pub(crate) fn fits(seed: u32, p: Vec2) -> bool {
    [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
        .into_iter()
        .all(|d| spot(seed, surface(p + d * 0.22)).is_some())
}
pub(crate) fn depth(seed: u32, p: Vec2) -> f32 {
    (ICE - bottom(seed, p)).max(0.)
}
pub(crate) fn surface(p: Vec2) -> Vec3 {
    Vec3::new(p.x, ICE, p.y)
}

/// What people call a lake. It follows from the seed, so it is the same on every computer.
pub(crate) fn name(seed: u32, lake: [i32; 2]) -> String {
    let pick = |channel, all: &[&'static str]| {
        all[(seeded_random(seed, lake.into(), channel) * all.len() as f32) as usize]
    };
    let first = pick(
        2000,
        &[
            "Svart", "Kvit", "Blank", "Djup", "Lang", "Stor", "Lille", "Krok", "Rund", "Bred",
            "Stille", "Skodde", "Natt", "Sol", "Maane", "Stjerne", "Storm", "Vind", "Jern",
            "Kobber", "Solv", "Trolls", "Hulder", "Nokke", "Bever", "Oter", "Rev", "Gaupe", "Hare",
            "Rype", "Trane", "Lom", "Myr", "Furu", "Selje", "Older", "Lyng", "Mose", "Hest",
            "Kongs",
        ],
    );
    let last = pick(2001, &["vatnet", "tjernet", "vannet", "putten", "loken"]);
    format!("{first}{last}")
}

// The minimum grid coordinate identifies a connected basin within this world.
// Trace one basin at a time in small slices. Retain the last basin for nearby holes.
#[derive(Default)]
pub(crate) struct Lakes {
    pending: Vec<IVec2>,
    ice: HashSet<IVec2>,
    lowest: [i32; 2],
}
impl Lakes {
    pub fn survey(&mut self, seed: u32, p: Vec2) -> Option<[i32; 2]> {
        let start = triangle(p)[2];
        if self.pending.is_empty() {
            if self.ice.contains(&start) {
                return Some(self.lowest);
            }
            self.ice.clear();
            self.lowest = start.to_array();
            self.pending.push(start);
        }
        for _ in 0..512 {
            let Some(q) = self.pending.pop() else {
                return Some(self.lowest);
            };
            if self.ice.contains(&q) || height(seed, q.as_vec2() * STEP as f32) > ICE {
                continue;
            }
            self.ice.insert(q);
            self.lowest = self.lowest.min(q.to_array());
            for dir in [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y] {
                self.pending.push(q + dir);
            }
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::super::DEFAULT_SEED as SEED;
    use super::*;
    #[test]
    fn frozen_triangle_does_not_require_a_frozen_fourth_corner() {
        for x in 6..48 {
            for z in -55..-8 {
                let base = Vec2::new(x as f32, z as f32) * STEP as f32;
                for fraction in [0.2, 0.8] {
                    let p = base + Vec2::splat(fraction * STEP as f32);
                    let opposite = if fraction < 0.5 {
                        base + Vec2::splat(STEP as f32)
                    } else {
                        base
                    };
                    if fits(SEED, p) && height(SEED, opposite) > ICE {
                        assert_eq!(check(SEED, surface(p)), Ok(p));
                        assert!(spot(SEED, surface(opposite)).is_none());
                        return;
                    }
                }
            }
        }
        panic!("no drillable triangle found by the starting shore");
    }
    #[test]
    fn lakes_have_lasting_names_that_rarely_repeat() {
        let all: Vec<_> = (0..200)
            .map(|x| name(SEED, [x * 31 - 900, x * 17]))
            .collect();
        assert_eq!(all[3], name(SEED, [93 - 900, 51]));
        assert!(all.iter().collect::<HashSet<_>>().len() > 110);
        // Places next to each other do not share a part by pattern.
        assert!(all.windows(2).filter(|pair| pair[0] == pair[1]).count() < 5);
    }

    #[test]
    fn same_basin_independent_of_visit_order() {
        let p = Vec2::new(72., -86.);
        let q = p + Vec2::X * 12.;
        assert_eq!(spot(SEED, surface(p)), Some(p));
        assert!(spot(SEED, surface(Vec2::ZERO)).is_none());
        assert_ne!(depth(SEED, p), depth(SEED, q));
        assert_ne!(depth(SEED, p), depth(SEED + 1, p));
        let survey = |p| {
            let mut lakes = Lakes::default();
            (0..1000).find_map(|_| lakes.survey(SEED, p))
        };
        let id = survey(p);
        assert!(id.is_some());
        assert_eq!(id, survey(q));
    }
}
