//! Regional terrain fields. All distances are in metres.
use super::{
    super::village::{self, HOME},
    Biome, seeded_noise, seeded_random, smooth,
};
use bevy::prelude::*;

const RANGE: f32 = 4000.;
/// New relief keeps this far from the start and from villages, and then grows over `EASE`.
pub const SAFE: f32 = 200.;
pub const EASE: f32 = 160.;

// One possible massif per cell. Its longest flank fits inside the cell,
// so queries never have to search neighbouring cells.
// Returns uplift and the weight of forest scarps outside the approach.
fn mountain(seed: u32, p: Vec2) -> (f32, f32) {
    let cell = (p / RANGE).floor().as_ivec2();
    let roll = seeded_random(seed, cell, 41);
    if roll >= 0.45 {
        return (0., 1.);
    }
    let centre = (cell.as_vec2() + Vec2::splat(0.5)) * RANGE
        + Vec2::new(
            seeded_random(seed, cell, 42) - 0.5,
            seeded_random(seed, cell, 43) - 0.5,
        ) * 1400.;
    let d = p - centre;
    if d.length_squared() >= 1300. * 1300. || centre.distance_squared(HOME) < 1500. * 1500. {
        return (0., 1.);
    }
    // A long approach on one side and a steep headwall on the other.
    let axis = if roll < 0.21 { d } else { Vec2::new(d.y, -d.x) };
    let run = if axis.x < 0. { 1250. } else { 750. };
    let radius = Vec2::new(axis.x / run, axis.y / 320.).length();
    if radius >= 1. {
        return (0., smooth((radius - 1.) / 0.04));
    }
    let peak = 330. + 120. * seeded_random(seed, cell, 44);
    let ribs = (seeded_noise(seed, p / 145., 45) - 0.5) * 18.;
    (smooth(1. - radius) * (peak + ribs), 0.)
}

/// Whether a mountain rises within `SAFE` of a place. Villages are not built there.
pub fn under_mountain(seed: u32, p: Vec2) -> bool {
    let rises = |at| mountain(seed, at).0 > 0.;
    rises(p)
        || (0..8).any(|i| {
            let out = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
            rises(p + out * SAFE) || rises(p + out * SAFE / 2.)
        })
}

fn openness(seed: u32, p: Vec2) -> f32 {
    seeded_noise(seed, p / 840., 46) * 0.86 + seeded_noise(seed, p / 245., 47) * 0.14
}

pub(super) fn land_kind(seed: u32, p: Vec2) -> Biome {
    if mountain(seed, p).0 > 3. {
        return Biome::Highland;
    }
    if openness(seed, p) > 0.646 {
        return Biome::Fell;
    }
    match seeded_noise(seed, p / 570., 48) {
        v if v < 0.26 => Biome::Thicket,
        v if v < 0.46 => Biome::Spruce,
        v if v < 0.68 => Biome::Pine,
        _ => Biome::Birch,
    }
}

pub(super) fn relief(seed: u32, p: Vec2) -> f32 {
    let (peak, scarps) = mountain(seed, p);
    if scarps == 0. {
        return peak;
    }
    let clear = village::distance(seed, p).min(p.length());
    if clear <= SAFE {
        return peak;
    }
    // Short, broken scarps with tapered ends leave bypasses through the woods.
    let shelf = smooth((seeded_noise(seed, p / 175., 49) - 0.64) / 0.11);
    if shelf == 0. {
        return peak;
    }
    peak + scarps
        * 28.
        * shelf
        * smooth((clear - SAFE) / EASE)
        * smooth((0.646 - openness(seed, p)) / 0.16)
}

#[cfg(test)]
mod tests {
    use super::super::{DEFAULT_SEED, biome, height};
    use super::*;

    #[test]
    fn regional_coverage_and_slopes() {
        let (mut land, mut fell, mut high, mut steep, mut summit) = (0, 0, 0, 0, 0_f32);
        for seed in [DEFAULT_SEED, 1, 77, 121212] {
            for x in -160..160 {
                for y in -160..160 {
                    let p = Vec2::new(x as f32, y as f32) * 113.;
                    let h = height(seed, p);
                    match biome(seed, p, h) {
                        Biome::Lake => continue,
                        Biome::Highland => {
                            high += 1;
                            summit = summit.max(h);
                        }
                        Biome::Fell => fell += 1,
                        _ => {
                            if (height(seed, p + Vec2::X * 3.) - h).abs() > 3. {
                                steep += 1;
                            }
                        }
                    }
                    land += 1;
                }
            }
        }
        let percent = |n: i32| 100. * n as f32 / land as f32;
        println!(
            "forest {} fell {} high {} summit {summit} steep {steep}",
            percent(land - high - fell),
            percent(fell),
            percent(high)
        );
        assert!((74.0..76.0).contains(&percent(land - high - fell)));
        assert!((2.5..3.5).contains(&percent(high)));
        assert!(summit > 400. && steep > 100);
    }

    #[test]
    fn north_ridge_is_gentler_than_the_east_face() {
        let top = Vec2::new(-1362., -5605.);
        let h = |p| height(DEFAULT_SEED, p);
        let grade = |axis: Vec2, steps: i32| {
            (0..steps)
                .map(|i| {
                    let p = top + axis * 3. * i as f32;
                    (h(p) - h(p + axis * 3.)) / 3.
                })
                .fold(0_f32, f32::max)
        };
        assert!(h(top) > 400.);
        assert!(grade(Vec2::NEG_Y, 416) < 0.75);
        assert!(grade(Vec2::X, 106) > 1.5);
    }

    #[test]
    fn no_added_cliffs_near_village_or_start() {
        for seed in [DEFAULT_SEED, 1, 77, 121212, u32::MAX] {
            let villages = village::closest(seed, HOME).into_iter().map(|v| v.at);
            for centre in villages.chain([Vec2::ZERO]) {
                for x in -20..=20 {
                    for y in -20..=20 {
                        let d = Vec2::new(x as f32, y as f32) * 10.;
                        if d.length() <= SAFE {
                            assert_eq!(relief(seed, centre + d), 0.);
                        }
                    }
                }
            }
        }
    }
}
