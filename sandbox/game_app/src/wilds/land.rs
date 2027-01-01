//! Pure world queries shared by terrain, vegetation, physics and the map.
use super::village::{EDGE, VILLAGE, YARD};
use bevy::prelude::*;

pub const SIDE: i32 = 48;
pub const STEP: i32 = 3;
pub const ICE: f32 = -4.0;
pub const DEFAULT_SEED: u32 = 0x71a4_b992;

// Sky, surface textures and local tree shapes use a fixed visual pattern.
pub fn random(cell: IVec2, channel: u32) -> f32 {
    seeded_random(DEFAULT_SEED, cell, channel)
}
pub fn noise(p: Vec2, channel: u32) -> f32 {
    seeded_noise(DEFAULT_SEED, p, channel)
}

fn seeded_random(seed: u32, cell: IVec2, channel: u32) -> f32 {
    let mut h = seed
        ^ (cell.x as u32).wrapping_mul(0x9e3779b9)
        ^ (cell.y as u32).wrapping_mul(0x85ebca77)
        ^ channel.wrapping_mul(0xc2b2ae3d);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    ((h ^ (h >> 16)) >> 8) as f32 / 16777216.
}

fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn seeded_noise(seed: u32, p: Vec2, channel: u32) -> f32 {
    let base = p.floor();
    let f = p - base;
    let q = base.as_ivec2();
    let row = |r| {
        let v = seeded_random(seed, q + r, channel);
        v + (seeded_random(seed, q + r + IVec2::X, channel) - v) * smooth(f.x)
    };
    let a = row(IVec2::ZERO);
    a + (row(IVec2::Y) - a) * smooth(f.y)
}

pub fn height(seed: u32, p: Vec2) -> f32 {
    bottom(seed, p).max(ICE)
}

pub(super) fn bottom(seed: u32, p: Vec2) -> f32 {
    let wild = wilderness(seed, p);
    let out = p.distance(VILLAGE);
    if out >= EDGE {
        return wild;
    }
    let level = wilderness(seed, VILLAGE).max(0.);
    level + (wild - level) * smooth((out - YARD) / (EDGE - YARD))
}

fn wilderness(seed: u32, p: Vec2) -> f32 {
    let hills = 42. * (seeded_noise(seed, p / 185., 1) - 0.40)
        + 10. * (seeded_noise(seed, p / 66., 2) - 0.5)
        + 1.65 * (seeded_noise(seed, p / 21., 3) - 0.5);
    // A flat clearing for the entire lobby and a sheltered first lake to the east.
    let lake = ((p - Vec2::new(72., -86.)) * Vec2::new(1.05, 0.76)).length();
    let shore = lake + 9. * (seeded_noise(seed, p / 26., 4) - 0.5);
    let basin = (shore - 42.) * 0.24 + ICE;
    let terrain = hills.min(basin);
    terrain * smooth((p.length() - 14.) / 115.)
}

/// Broad, soft patches of drifted and wind-polished surface, from 0 to 1.
pub fn polish(p: Vec2) -> f32 {
    noise(p / 19., 31) * 0.6 + noise(p / 7., 32) * 0.4
}
/// How much ice shows through the thin snow on a lake.
pub fn bare_ice(p: Vec2) -> f32 {
    ((polish(p) - 0.44) / 0.22).clamp(0., 1.)
}

/// Depth in metres of loose snow. Deep in woodland and drifts, thin where the wind blows.
pub fn loose_snow(seed: u32, p: Vec2, h: f32) -> f32 {
    if h <= ICE {
        return 0.;
    }
    let drift = seeded_noise(seed, p / 48., 6) * 0.65 + seeded_noise(seed, p / 15., 7) * 0.35;
    let sheltered = match biome(seed, p, h) {
        Biome::Fell | Biome::Lake => 0.,
        _ => 0.16,
    };
    let windy = smooth((h - 5.) / 22.) * 0.22;
    let depth = smooth((drift + sheltered - windy - 0.44) / 0.3) * 0.9;
    // Packed where everyone starts and in the village.
    depth * smooth((p.length() - 20.) / 30.) * smooth((p.distance(VILLAGE) - YARD) / 30.)
}

/// What a machine drives on at a contact point.
pub fn ground(seed: u32, point: Vec3) -> game_physics::Ground {
    let p = point.xz();
    let h = height(seed, p);
    if point.y > h + 0.3 {
        // A rock or a trunk rather than the snow around it.
        return default();
    }
    game_physics::Ground {
        loose: loose_snow(seed, p, h),
        slick: if h <= ICE {
            0.6 + 0.4 * bare_ice(p)
        } else {
            0.
        },
        rut: 0.,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Fell,
    Spruce,
    Pine,
    Birch,
    Lake,
}
impl Biome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fell => "Open fell",
            Self::Spruce => "Spruce valley",
            Self::Pine => "Pine ridge",
            Self::Birch => "Birch hollow",
            Self::Lake => "Frozen lake",
        }
    }
}

pub fn biome(seed: u32, p: Vec2, h: f32) -> Biome {
    if h <= ICE {
        return Biome::Lake;
    }
    // One irregular woodland patch per region. Lowlands can flood a patch.
    let region = (p + Vec2::splat(160.)) / 320.;
    let key = region.floor().as_ivec2();
    let origin = key.as_vec2() * 320.;
    let centre = if key == IVec2::ZERO {
        Vec2::new(-65., -80.)
    } else {
        origin
            + Vec2::new(
                seeded_random(seed, key, 12) - 0.5,
                seeded_random(seed, key, 13) - 0.5,
            ) * 104.
    };
    let radius =
        57. + seeded_random(seed, key, 14) * 27. + (seeded_noise(seed, p / 34., 5) - 0.5) * 30.;
    if p.distance_squared(centre) > radius * radius {
        return Biome::Fell;
    }
    if key == IVec2::ZERO {
        return Biome::Spruce;
    }
    match seeded_random(seed, key, 15) {
        v if v < 0.44 => Biome::Spruce,
        v if v < 0.78 => Biome::Pine,
        _ => Biome::Birch,
    }
}

#[derive(Clone, Copy)]
pub struct Feature {
    pub point: Vec2,
    pub size: f32,
    pub tree: Option<Biome>,
    pub variant: f32,
}

pub fn feature(seed: u32, cell: IVec2) -> Option<Feature> {
    let p = (cell.as_vec2()
        + Vec2::splat(0.18)
        + Vec2::new(seeded_random(seed, cell, 20), seeded_random(seed, cell, 21)) * 0.64)
        * 6.;
    if p.length_squared() < 18. * 18.
        || (p.x.abs() < 3. && p.y.abs() < 82.)
        || p.distance(VILLAGE) < YARD + 4.
    {
        return None;
    }
    let y = height(seed, p);
    if y <= ICE + 0.45 {
        return None;
    }
    let kind = biome(seed, p, y);
    let chance = seeded_random(seed, cell, 22);
    let variant = seeded_random(seed, cell, 23);
    let (tree, size) = if chance < 0.038 {
        (None, 0.42 + seeded_random(seed, cell, 24).powi(2) * 1.62)
    } else if kind != Biome::Fell && chance < 0.61 {
        (Some(kind), 0.72 + seeded_random(seed, cell, 24) * 0.63)
    } else {
        return None;
    };
    Some(Feature {
        point: p,
        size,
        tree,
        variant,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_seed_changes_terrain_outside_spawn() {
        let p = Vec2::new(215., 421.);
        let first = height(DEFAULT_SEED, p);
        assert_ne!(first, height(121212, p));
        assert_eq!(height(DEFAULT_SEED, p), first);
    }
    #[test]
    fn snow_varies_from_packed_to_deep_and_ice_is_slick() {
        let seed = DEFAULT_SEED;
        let (mut packed, mut deep, mut land) = (0, 0, 0);
        for x in -100..100 {
            for z in -100..100 {
                let p = Vec2::new(x as f32, z as f32) * 9.;
                let h = height(seed, p);
                let here = ground(seed, p.extend(h).xzy());
                assert!((0. ..=0.9).contains(&here.loose));
                if h <= ICE {
                    assert!(here.loose == 0. && here.slick >= 0.6);
                } else {
                    assert_eq!(here.slick, 0.);
                    land += 1;
                    packed += usize::from(here.loose < 0.1);
                    deep += usize::from(here.loose > 0.4);
                }
            }
        }
        println!("packed {packed}, deep {deep} of {land}");
        assert!(packed * 5 > land && deep * 6 > land);
        assert_eq!(ground(seed, Vec3::ZERO), default());
        // The top of a rock is firm even in deep snow.
        assert_eq!(ground(seed, Vec3::new(90., 300., 400.)), default());
    }
    #[test]
    fn explore_all_habitats_and_keep_the_spawn_clear() {
        let seed = DEFAULT_SEED;
        assert_eq!(height(seed, Vec2::ZERO), 0.);
        assert_eq!(height(seed, Vec2::new(72., -86.)), ICE);
        let mut counts = [0; 5];
        for x in -180..180 {
            for z in -180..180 {
                let cell = IVec2::new(x, z);
                if let Some(item) = feature(seed, cell) {
                    assert!(height(seed, item.point) > ICE && item.point.length() > 18.);
                    counts[match item.tree {
                        Some(Biome::Spruce) => 0,
                        Some(Biome::Pine) => 1,
                        Some(Biome::Birch) => 2,
                        None => 3,
                        _ => panic!(),
                    }] += 1;
                } else {
                    counts[4] += 1;
                }
            }
        }
        assert!(counts[..4].iter().all(|n| *n > 0));
        assert!(counts[4] > 100000);
    }
}
