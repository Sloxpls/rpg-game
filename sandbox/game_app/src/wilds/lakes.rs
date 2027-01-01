//! Fishable area follows the terrain mesh. Depth uses the basin before the ice clamp.
use super::land::{ICE, STEP, bottom, height};
use bevy::prelude::*;
use std::collections::HashSet;

pub(crate) fn spot(seed: u32, at: Vec3) -> Option<Vec2> {
    if !at.is_finite() || !(ICE - 0.25..=ICE + 1.35).contains(&at.y) {
        return None;
    }
    let p = at.xz();
    let cell = (p / STEP as f32).floor();
    // Require a fully frozen quad so a hole cannot straddle the sloping bank.
    ([Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE]
        .into_iter()
        .all(|d| height(seed, (cell + d) * STEP as f32) == ICE)
        && depth(seed, p) >= 0.3)
        .then_some(p)
}
pub(crate) fn depth(seed: u32, p: Vec2) -> f32 {
    (ICE - bottom(seed, p)).max(0.)
}
pub(crate) fn surface(p: Vec2) -> Vec3 {
    Vec3::new(p.x, ICE, p.y)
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
        let start = (p / STEP as f32).floor().as_ivec2();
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
