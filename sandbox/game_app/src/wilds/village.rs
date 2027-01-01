//! The village is at the same place in every world. Its ground is level for any seed.
use super::{
    chunk::Geometry,
    land::{SIDE, height},
};
use bevy::prelude::*;

pub const VILLAGE: Vec2 = Vec2::new(264., -1080.);
/// Level ground ends here, and the wild terrain takes over completely at `EDGE`.
pub const YARD: f32 = 46.;
pub const EDGE: f32 = 115.;
/// Where customers stand, in front of the counter.
pub const SHOP: Vec2 = Vec2::new(VILLAGE.x, VILLAGE.y - 7.6);

/// Where a customer stands in a world with this seed.
#[cfg(test)]
pub(crate) fn counter(seed: u32) -> Vec3 {
    SHOP.extend(height(seed, SHOP) + 0.1).xzy()
}

type Tint = [f32; 3];
const RED: Tint = [0.16, 0.016, 0.011];
const OCHRE: Tint = [0.46, 0.23, 0.04];
const WHITE: Tint = [0.78, 0.79, 0.78];
const SNOW: Tint = [0.90, 0.94, 1.];
const WOOD: Tint = [0.20, 0.10, 0.05];
const DARK: Tint = [0.05, 0.06, 0.08];
const GLOW: Tint = [1.9, 1.05, 0.34];

struct House {
    at: Vec2,
    /// Direction of the door, in degrees from +Z.
    turn: f32,
    half: Vec3,
    tint: Tint,
}

const HOUSES: [House; 7] = [
    house([0., -14.], 0., [5.2, 1.6, 3.4], OCHRE),
    house([-19., -12.], 35., [3.6, 1.4, 2.8], RED),
    house([20., -11.], -40., [4.2, 1.4, 2.9], RED),
    house([-25., 7.], 85., [3.4, 1.35, 2.7], RED),
    house([26., 9.], -95., [3.8, 1.5, 3.0], RED),
    house([-13., -31.], 15., [3.2, 1.3, 2.6], RED),
    house([14., -32.], -20., [4.4, 1.5, 3.1], RED),
];
const LAMPS: [[f32; 2]; 5] = [[-7., -7.5], [7., -7.5], [-14., 4.], [14., 5.], [-5., 26.]];

const fn house(at: [f32; 2], turn: f32, half: [f32; 3], tint: Tint) -> House {
    House {
        at: Vec2::from_array(at),
        turn,
        half: Vec3::from_array(half),
        tint,
    }
}

/// Add the buildings whose centre is in this chunk.
pub(super) fn build(g: &mut Geometry, seed: u32, key: IVec2, solid: bool) {
    let origin = (key * SIDE).as_vec2();
    let inside = |at: Vec2| (at / SIDE as f32).floor().as_ivec2() == key;
    let place = |at: Vec2, turn: f32| {
        let p = at - origin;
        Transform::from_xyz(p.x, height(seed, at), p.y)
            .with_rotation(Quat::from_rotation_y(turn.to_radians()))
    };
    for (i, house) in HOUSES.iter().enumerate() {
        let at = VILLAGE + house.at;
        if inside(at) {
            raise(g, place(at, house.turn), house, i == 0, solid);
        }
    }
    for at in LAMPS.map(|at| VILLAGE + Vec2::from(at)) {
        if inside(at) {
            let pose = place(at, 0.);
            g.block(pose, Vec3::Y * 1.5, Vec3::new(0.06, 1.5, 0.06), DARK);
            g.block(pose, Vec3::Y * 3.1, Vec3::new(0.16, 0.2, 0.16), GLOW);
            g.block(pose, Vec3::Y * 3.35, Vec3::new(0.22, 0.05, 0.22), SNOW);
        }
    }
}

fn raise(g: &mut Geometry, pose: Transform, house: &House, shop: bool, solid: bool) {
    let Vec3 { x, y, z } = house.half;
    let eaves = y * 2.;
    let rise = z * 0.72;
    // The walls continue below the ground so that no gap can show.
    g.block(
        pose,
        Vec3::Y * (y - 0.2),
        Vec3::new(x, y + 0.2, z),
        house.tint,
    );
    g.roof(
        pose,
        Vec3::new(x + 0.35, eaves, z + 0.45),
        rise,
        [SNOW, house.tint],
    );
    g.block(
        pose,
        Vec3::new(x * 0.5, eaves + rise * 0.95, -z * 0.3),
        Vec3::new(0.32, 0.75, 0.32),
        DARK,
    );
    if shop {
        let front = z + 1.5;
        g.block(
            pose,
            Vec3::new(0., 0.5, front),
            Vec3::new(1.9, 0.5, 0.35),
            WOOD,
        );
        g.block(
            pose,
            Vec3::new(0., 1.03, front),
            Vec3::new(2.05, 0.05, 0.45),
            WHITE,
        );
        for side in [-1., 1.] {
            let at = Vec3::new(side * 2.6, 1.3, front + 0.5);
            g.block(pose, at, Vec3::new(0.08, 1.3, 0.08), WHITE);
        }
        let top = Vec3::new(0., 2.68, z + 1.1);
        g.block(pose, top, Vec3::new(3., 0.08, 1.15), SNOW);
    }
    if solid {
        return;
    }
    for (sx, sz) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
        let at = Vec3::new(sx * x, y, sz * z);
        g.block(pose, at, Vec3::new(0.11, y, 0.11), WHITE);
    }
    // The shop's door is beside its counter.
    let door = if shop { x * 0.72 } else { 0. };
    g.block(
        pose,
        Vec3::new(door, 0.95, z),
        Vec3::new(0.52, 0.97, 0.07),
        WHITE,
    );
    g.block(
        pose,
        Vec3::new(door, 0.93, z),
        Vec3::new(0.42, 0.88, 0.10),
        WOOD,
    );
    let windows = if shop { [-0.72, 0.] } else { [-0.58, 0.58] };
    for (at, half) in windows
        .map(|side| (Vec3::new(side * x, y * 1.08, z), Vec2::new(0.55, 0.42)))
        .into_iter()
        .chain([-1., 1.].map(|side| {
            (
                Vec3::new(side * x * 0.5, y * 1.08, -z),
                Vec2::new(0.5, 0.42),
            )
        }))
    {
        g.block(pose, at, half.extend(0.07), WHITE);
        g.block(pose, at, (half - 0.09).extend(0.09), GLOW);
        g.block(pose, at, Vec3::new(0.03, half.y - 0.05, 0.11), WHITE);
    }
    if shop {
        // A sign with a fish.
        let sign = Vec3::new(0., 3.45, z + 1.5);
        g.block(pose, sign, Vec3::new(1.7, 0.62, 0.06), [0.03, 0.10, 0.20]);
        g.gem(
            pose,
            sign + Vec3::X * 0.2,
            Vec3::new(0.95, 0.36, 0.3),
            WHITE,
        );
        g.gem(
            pose,
            sign - Vec3::X * 0.62,
            Vec3::new(0.3, 0.42, 0.26),
            WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DEFAULT_SEED, land};
    use super::*;

    #[test]
    fn the_village_is_level_open_and_dry_for_every_seed() {
        for seed in [DEFAULT_SEED, 1, 2, 77, 121212, u32::MAX] {
            let level = height(seed, VILLAGE);
            assert!(level > land::ICE + 3., "{seed}: {level}");
            for i in 0..36 {
                let out = Vec2::from_angle(i as f32 * 0.1745);
                assert_eq!(height(seed, VILLAGE + out * (YARD - 1.)), level);
                // No step where the wild terrain begins.
                let mut last = level;
                for r in YARD as i32..EDGE as i32 + 10 {
                    let h = height(seed, VILLAGE + out * r as f32);
                    assert!((h - last).abs() < 0.9, "{seed} {r}: {last} {h}");
                    last = h;
                }
            }
            for x in -9..9 {
                for z in -9..9 {
                    let cell = (VILLAGE / 6.).floor().as_ivec2() + IVec2::new(x, z);
                    assert!(
                        land::feature(seed, cell).is_none_or(|f| f.point.distance(VILLAGE) > YARD)
                    );
                }
            }
        }
    }

    #[test]
    fn buildings_are_solid_and_leave_the_counter_free() {
        let count = |solid| {
            let mut g = Geometry::default();
            for x in -2..=2 {
                for z in -2..=2 {
                    let key = (VILLAGE / SIDE as f32).floor().as_ivec2() + IVec2::new(x, z);
                    build(&mut g, DEFAULT_SEED, key, solid);
                }
            }
            g.faces.len()
        };
        assert!(count(true) > HOUSES.len() * 30 && count(false) > count(true));
        for (i, house) in HOUSES.iter().enumerate() {
            let turn = Quat::from_rotation_y(-house.turn.to_radians());
            let local = turn * (SHOP - VILLAGE - house.at).extend(0.).xzy();
            let gap = (local.abs() - house.half).xz().max_element();
            assert!(gap > 1.5, "{i}: {gap}");
            assert!(house.at.length() + house.half.x < YARD);
        }
    }
}
