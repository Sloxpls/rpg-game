//! Where villages are and how each one differs. Everything follows from the world's seed, so every
//! computer finds the same villages without sending them.
mod evening;
mod folk;
mod house;
mod keeper;
mod paths;
#[cfg(all(test, feature = "debug-tools"))]
mod probe;
pub(super) mod smoke;

use super::{
    chunk::Geometry,
    land::{
        SIDE, height,
        regions::{EASE, SAFE, under_mountain},
        seeded_random,
    },
};
use bevy::prelude::*;
pub(super) use evening::light_up;
#[cfg(all(test, feature = "debug-tools"))]
pub(crate) use folk::empty;
pub(crate) use folk::{People, Person};
pub(super) use folk::{gather, live};
pub(super) use house::Room;
use house::{House, Use};
pub(super) use keeper::{furnish, greet};

/// The first village is at the same place in every world.
pub const HOME: Vec2 = Vec2::new(264., -1080.);
/// Level ground ends here, and the wild terrain takes over completely at `EDGE`.
pub const YARD: f32 = 46.;
pub const EDGE: f32 = 115.;
/// At most one village per square of this size, in metres.
const REGION: f32 = 1500.;
/// How far a village can be from the middle of its square. It never reaches the next one.
const STRAY: f32 = 380.;
const SHARE: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Village {
    pub at: Vec2,
    seed: u32,
    key: IVec2,
}

/// Where one square has room for a village, if the ground there allows it.
fn plan(seed: u32, key: IVec2) -> Option<Village> {
    let roll = |channel| seeded_random(seed, key, channel);
    let at = if key == IVec2::NEG_Y {
        HOME
    } else if key == IVec2::ZERO || roll(50) >= SHARE {
        // Everyone starts in the middle square.
        return None;
    } else {
        key.as_vec2() * REGION + (Vec2::new(roll(51), roll(52)) * 2. - 1.) * STRAY
    };
    Some(Village { at, seed, key })
}

fn find(seed: u32, key: IVec2) -> Option<Village> {
    plan(seed, key).filter(|v| !under_mountain(seed, v.at))
}

fn square_of(p: Vec2) -> IVec2 {
    (p / REGION).round().as_ivec2()
}

/// The village within `reach` of a place. This runs for every height, so the cheap checks come first.
fn within(seed: u32, p: Vec2, reach: f32) -> Option<Village> {
    plan(seed, square_of(p))
        .filter(|v| v.at.distance_squared(p) < reach * reach && !under_mountain(seed, v.at))
}

/// The only village whose ground can reach this place.
pub fn near(seed: u32, p: Vec2) -> Option<Village> {
    within(seed, p, EDGE)
}

/// Metres to the closest village as far as its calm surroundings reach, and a large number beyond.
pub fn distance(seed: u32, p: Vec2) -> f32 {
    // The first village lies off centre, so its surroundings cross into the next square.
    let other = within(seed, p, SAFE + EASE).map_or(f32::MAX, |v| v.at.distance(p));
    other.min(HOME.distance(p))
}

/// The closest villages, nearest first.
pub fn closest(seed: u32, p: Vec2) -> Vec<Village> {
    let mut all = nearby(seed, p);
    all.truncate(3);
    all
}

pub(super) fn nearby(seed: u32, p: Vec2) -> Vec<Village> {
    let key = square_of(p);
    let mut all: Vec<_> = super::square(key, 3)
        .filter_map(|key| find(seed, key))
        .collect();
    all.sort_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)));
    all
}

/// Places for houses around the square, each with room for the largest house at any angle.
const PLOTS: [[f32; 2]; 10] = [
    [-19., -12.],
    [20., -11.],
    [-25., 7.],
    [26., 9.],
    [-13., -31.],
    [14., -32.],
    [-12., 26.],
    [13., 27.],
    [-36., -9.],
    [37., -6.],
];
const LAMPS: [[f32; 2]; 5] = [[-7., -6.], [7., -6.], [-13., 3.], [14., 4.], [0., 18.]];
const SHOP: [f32; 2] = [0., -14.];

impl Village {
    /// A fixed roll from 0 to 1 for this village. Channels below 100 are for looks.
    pub fn roll(&self, channel: u32) -> f32 {
        seeded_random(self.seed, self.key, 1000 + channel)
    }

    fn pick<T: Copy>(&self, channel: u32, all: &[T]) -> T {
        all[(self.roll(channel) * all.len() as f32) as usize]
    }

    pub fn name(&self) -> String {
        let names = [
            "Gran", "Sten", "Elg", "Ravn", "Ulv", "Frost", "Is", "Bjork", "Fjell", "Nord", "Hav",
            "Snaer", "Orn", "Vinter", "Kald", "Tind",
        ];
        // Count through the list, so that close villages never start alike.
        let start = (seeded_random(self.seed, IVec2::ZERO, 1000) * names.len() as f32) as i32;
        let index = start + self.key.x * 7 + self.key.y * 3;
        let first = names[index.rem_euclid(names.len() as i32) as usize];
        let last = self.pick(
            1,
            &[
                "vik", "by", "heim", "nes", "dal", "stad", "sund", "foss", "voll", "berg",
            ],
        );
        format!("{first}{last}")
    }

    /// Its square, which names it in saves and messages.
    pub fn key(&self) -> [i32; 2] {
        self.key.to_array()
    }

    pub fn keeper(&self) -> &'static str {
        let names = [
            "Astrid", "Sigrid", "Ingrid", "Solveig", "Maren", "Liv", "Torsten", "Leif", "Olav",
            "Halvard", "Arne", "Einar",
        ];
        self.pick(2, &names)
    }

    fn turn(&self) -> f32 {
        self.roll(3) * std::f32::consts::TAU
    }

    /// Turn a place in the village's own plan into a place in the world.
    fn place(&self, local: Vec2) -> Vec2 {
        self.at + (Quat::from_rotation_y(self.turn()) * local.extend(0.).xzy()).xz()
    }

    /// Open repair bay opposite the shop, facing the square.
    pub fn workshop(&self) -> Vec2 {
        self.place(Vec2::new(0., 10.))
    }

    /// Where customers stand, indoors in front of the counter.
    pub fn shop(&self) -> Vec2 {
        self.place(Vec2::from(SHOP) + Vec2::Y * house::CUSTOMER)
    }

    /// The shop and a different set of homes in every village.
    fn houses(&self) -> Vec<House> {
        let mut all = vec![House {
            at: self.place(SHOP.into()),
            turn: self.turn(),
            half: Vec3::new(5.2, 1.7, 4.2),
            tint: house::OCHRE,
            usage: Use::Shop,
            seed: 0.,
        }];
        let usual = self.pick(4, &house::PAINTS);
        for (i, plot) in PLOTS.into_iter().enumerate() {
            let roll = |n: u32| self.roll(10 + i as u32 * 8 + n);
            // A few plots are always built, so that no village is empty.
            if i >= 3 && roll(0) > 0.55 {
                continue;
            }
            let plot = Vec2::from(plot) + (Vec2::new(roll(1), roll(2)) * 2. - 1.) * 1.2;
            // Doors face the square, more or less.
            let facing = (-plot.x).atan2(-plot.y) + (roll(3) - 0.5) * 0.6;
            let paint = if roll(4) < 0.65 {
                usual
            } else {
                house::PAINTS[(roll(4) * 97. % 1. * house::PAINTS.len() as f32) as usize]
            };
            all.push(House {
                at: self.place(plot),
                turn: self.turn() + facing,
                half: Vec3::new(3.4, 1.45, 2.9)
                    + Vec3::new(1.2, 0.25, 0.7) * Vec3::new(roll(5), roll(6), roll(7)),
                tint: paint,
                usage: Use::Home,
                seed: roll(6),
            });
        }
        all
    }
}

/// The village with buildings in this chunk.
fn in_chunk(seed: u32, key: IVec2) -> Option<Village> {
    near(seed, ((key * SIDE).as_vec2()) + SIDE as f32 / 2.)
}

fn inside(key: IVec2, at: Vec2) -> bool {
    super::sector(at) == key
}

/// A pose on the ground in the space of a chunk.
fn pose(seed: u32, key: IVec2, at: Vec2, turn: f32) -> Transform {
    let p = at - (key * SIDE).as_vec2();
    Transform::from_xyz(p.x, height(seed, at), p.y).with_rotation(Quat::from_rotation_y(turn))
}

/// Add the buildings whose centre is in this chunk.
pub(super) fn build(g: &mut Geometry, seed: u32, key: IVec2, solid: bool) {
    let Some(village) = in_chunk(seed, key) else {
        return;
    };
    let bay = village.workshop();
    if inside(key, bay) {
        workshop(g, pose(seed, key, bay, village.turn()), solid);
    }
    for house in village.houses() {
        if inside(key, house.at) {
            house.raise(g, pose(seed, key, house.at, house.turn), solid);
        }
    }
    for at in LAMPS.map(|at| village.place(at.into())) {
        if inside(key, at) {
            house::lamp(g, pose(seed, key, at, 0.));
        }
    }
}

fn workshop(g: &mut Geometry, pose: Transform, solid: bool) {
    let steel = [0.07, 0.12, 0.17];
    let amber = [1., 0.44, 0.025];
    let mut block = |at: [f32; 3], half: [f32; 3], color| {
        g.block(pose, at.into(), half.into(), color);
    };
    for side in [-1., 1.] {
        block([side * 3.2, 1.65, 0.], [0.12, 1.75, 3.], steel);
        block([side * 3.2, 1.65, -3.], [0.18, 1.75, 0.16], amber);
    }
    block([0., 1.65, 3.], [3.3, 1.75, 0.12], steel);
    block([0., 3.5, 0.], [3.65, 0.17, 3.55], steel);
    block([0., 3.18, -3.1], [3.36, 0.32, 0.13], amber);
    block([0., 0.49, 2.45], [2.4, 0.52, 0.42], [0.58, 0.045, 0.02]);
    if !solid {
        block([0., 3.76, 0.], [3.7, 0.12, 3.6], [0.88, 0.94, 1.]);
        // A black spanner against the yellow lintel.
        block([0., 3.18, -3.25], [0.77, 0.065, 0.035], steel);
        for side in [-1., 1.] {
            for y in [3.04, 3.32] {
                block([side * 0.88, y, -3.25], [0.2, 0.07, 0.035], steel);
            }
            block([side * 0.72, 3.18, -3.25], [0.07, 0.16, 0.035], steel);
            block([side * 1.9, 3.28, 0.], [0.09, 0.06, 2.4], [1.8, 1.7, 1.3]);
        }
        for y in [0.3, 0.6, 0.9] {
            block([0., y, 2.01], [2.2, 0.027, 0.035], steel);
        }
    }
}

/// The inside of every house around a place, for weather that should stay outdoors.
pub(super) fn rooms(seed: u32, p: Vec2) -> Vec<Room> {
    near(seed, p).map_or(vec![], |village| {
        village.houses().iter().map(|h| h.room(seed)).collect()
    })
}

/// The first village in a world with this seed.
pub(crate) fn home(seed: u32) -> Village {
    find(seed, IVec2::NEG_Y).unwrap()
}

/// Where a customer stands in that village.
#[cfg(test)]
pub(crate) fn counter(seed: u32) -> Vec3 {
    let at = home(seed).shop();
    at.extend(height(seed, at) + 0.1).xzy()
}

#[cfg(test)]
mod tests {
    use super::super::{DEFAULT_SEED, land, square};
    use super::*;
    use std::collections::HashSet;

    fn all(seed: u32, reach: i32) -> Vec<Village> {
        square(IVec2::ZERO, reach)
            .filter_map(|key| find(seed, key))
            .collect()
    }

    #[test]
    fn villages_are_spread_out_rarer_than_woods_and_differ_between_worlds() {
        for seed in [DEFAULT_SEED, 1, 77, u32::MAX] {
            let all = all(seed, 10);
            // About 0.7 of 441 squares of 1.5 km. The same area has 9,700 woodland patches.
            assert!((260..360).contains(&all.len()), "{}", all.len());
            assert_eq!(home(seed).at, HOME);
            for (i, a) in all.iter().enumerate() {
                assert!(a.at.length() > 1000.);
                assert_eq!(near(seed, a.at + Vec2::splat(70.)), Some(*a));
                for b in &all[..i] {
                    assert!(a.at.distance(b.at) > 2. * EDGE + 300.);
                }
            }
            let close = closest(seed, Vec2::ZERO);
            assert!(close.len() == 3 && close[2].at.length() < 4000.);
            let names: HashSet<_> = all.iter().map(Village::name).collect();
            assert!(names.len() > 80, "{}", names.len());
            for village in &all {
                let close = closest(seed, village.at);
                let names: HashSet<_> = close.iter().map(Village::name).collect();
                assert_eq!(names.len(), 3, "{names:?}");
            }
        }
        assert_ne!(all(1, 3), all(2, 3));
        assert!(near(1, Vec2::ZERO).is_none());
    }

    #[test]
    fn every_village_is_level_open_and_dry() {
        for village in all(DEFAULT_SEED, 3)
            .into_iter()
            .chain([1, 2, 77, 121212, u32::MAX].map(home))
        {
            let (seed, at) = (village.seed, village.at);
            let level = height(seed, at);
            assert!(level > land::ICE + 3., "{village:?}: {level}");
            for i in 0..36 {
                let out = Vec2::from_angle(i as f32 * 0.1745);
                assert_eq!(height(seed, at + out * (YARD - 1.)), level);
                // No step where the wild terrain begins.
                let mut last = level;
                for r in YARD as i32..EDGE as i32 + 10 {
                    let h = height(seed, at + out * r as f32);
                    assert!((h - last).abs() < 1.2, "{village:?} {r}: {last} {h}");
                    last = h;
                }
            }
            for cell in square((at / 6.).floor().as_ivec2(), 9) {
                assert!(land::feature(seed, cell).is_none_or(|f| f.point.distance(at) > YARD));
            }
        }
    }

    #[test]
    fn houses_vary_and_never_touch_each_other_or_the_lamps() {
        let villages = all(DEFAULT_SEED, 6);
        let counts: HashSet<_> = villages.iter().map(|v| v.houses().len()).collect();
        assert!(counts.len() >= 5 && counts.iter().all(|n| (4..=11).contains(n)));
        for village in villages {
            let houses = village.houses();
            let round = |h: &House| h.half.xz().length() + 0.4;
            for (i, a) in houses.iter().enumerate() {
                assert!(a.at.distance(village.at) + round(a) < YARD);
                for b in &houses[..i] {
                    assert!(a.at.distance(b.at) > round(a) + round(b) + 0.7);
                }
                for lamp in LAMPS.map(|at| village.place(at.into())) {
                    assert!(a.at.distance(lamp) > round(a) || a.usage == Use::Shop);
                }
            }
        }
    }
}
