//! Houses that can be entered. The door is always open and faces +Z.
use super::super::{chunk::Geometry, land::height};
use bevy::prelude::*;

pub(super) type Tint = [f32; 3];
pub(super) const OCHRE: Tint = [0.46, 0.23, 0.04];
const RED: Tint = [0.16, 0.016, 0.011];
const WHITE: Tint = [0.78, 0.79, 0.78];
const SNOW: Tint = [0.90, 0.94, 1.];
const WOOD: Tint = [0.20, 0.10, 0.05];
const PINE: Tint = [0.44, 0.27, 0.13];
const DARK: Tint = [0.05, 0.06, 0.08];
const GLOW: Tint = [1.9, 1.05, 0.34];
const BLUE: Tint = [0.05, 0.12, 0.22];
const GREEN: Tint = [0.05, 0.13, 0.07];
/// Every village has one of these as its usual color. Shops are always ochre.
pub(super) const PAINTS: [Tint; 5] = [RED, [0.55, 0.56, 0.52], BLUE, GREEN, [0.24, 0.13, 0.07]];

const WALL: f32 = 0.12;
const FLOOR: f32 = 0.06;
const DOOR: f32 = 0.7;
const DOOR_TOP: f32 = 2.2;
/// Lengthwise places in the shop, from its centre towards the door.
const COUNTER: f32 = -1.1;
pub(super) const CUSTOMER: f32 = 0.7;
pub(super) const KEEPER: Vec3 = Vec3::new(0., FLOOR, -2.2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
    Shop,
    Home,
}

pub(super) struct House {
    pub at: Vec2,
    /// Direction of the door in radians from +Z.
    pub turn: f32,
    pub half: Vec3,
    pub tint: Tint,
    pub usage: Use,
    /// Varies the furniture.
    pub seed: f32,
}

/// The space inside a house, in the world.
pub(in crate::wilds) struct Room {
    pose: Transform,
    half: Vec3,
}

impl Room {
    pub fn contains(&self, point: Vec3) -> bool {
        let p = self.pose.rotation.inverse() * (point - self.pose.translation);
        p.x.abs() < self.half.x && p.z.abs() < self.half.z && (0. ..self.half.y * 2.).contains(&p.y)
    }
}

/// An opening in a wall: its middle, half its width, and its lower and upper edge.
type Gap = (f32, f32, f32, f32);

/// Pieces of a wall along X whose outside is at Z 0 and faces +Z.
fn wall(
    g: &mut Geometry,
    pose: Transform,
    [length, top]: [f32; 2],
    gaps: &[Gap],
    tint: Tint,
    solid: bool,
) {
    let mut piece = |x: [f32; 2], y: [f32; 2]| {
        let (w, h) = ((x[1] - x[0]) / 2., (y[1] - y[0]) / 2.);
        if w <= 0. || h <= 0. {
            return;
        }
        let at = |z| Vec3::new(x[0] + w, y[0] + h, z);
        if solid {
            g.block(pose, at(-WALL), Vec3::new(w, h, WALL), tint);
        } else {
            // Painted outside and bare wood inside.
            let half = Vec3::new(w, h, WALL / 2.);
            g.block(pose, at(-WALL / 2.), half, tint);
            g.block(pose, at(-WALL * 1.5), half, PINE);
        }
    };
    let mut from = -length;
    for &(x, w, low, high) in gaps {
        // Only the door lets anyone through.
        if solid && low > 0. {
            continue;
        }
        piece([from, x - w], [-0.4, top]);
        piece([x - w, x + w], [-0.4, low]);
        piece([x - w, x + w], [high, top]);
        from = x + w;
    }
    piece([from, length], [-0.4, top]);
    if solid {
        return;
    }
    for &(x, w, low, high) in gaps {
        let middle = (low + high) / 2.;
        let tall = (high - low) / 2.;
        for side in [-1., 1.] {
            let at = Vec3::new(x + side * (w + 0.03), middle, -WALL);
            g.block(pose, at, Vec3::new(0.06, tall + 0.08, WALL + 0.03), WHITE);
        }
        let at = Vec3::new(x, high + 0.04, -WALL);
        g.block(pose, at, Vec3::new(w + 0.09, 0.05, WALL + 0.04), WHITE);
        if low > 0. {
            let at = Vec3::new(x, low - 0.04, -WALL);
            g.block(pose, at, Vec3::new(w + 0.12, 0.05, WALL + 0.07), WHITE);
            for bar in [Vec3::new(0.025, tall, 0.025), Vec3::new(w, 0.025, 0.025)] {
                g.block(pose, Vec3::new(x, middle, -WALL), bar, WHITE);
            }
        }
    }
}

/// The glowing parts are drawn by `furnish`: the top of a lamp post, and the bulb in a room.
pub(super) const LANTERN: Vec3 = Vec3::new(0., 3.1, 0.);
pub(super) const FLAME: Vec3 = Vec3::new(0.16, 0.2, 0.16);
pub(super) const BULB: Vec3 = Vec3::new(0.17, 0.1, 0.17);

pub(super) fn lamp(g: &mut Geometry, pose: Transform) {
    g.block(pose, Vec3::Y * 1.5, Vec3::new(0.06, 1.5, 0.06), DARK);
    g.block(pose, Vec3::Y * 3.35, Vec3::new(0.22, 0.05, 0.22), SNOW);
}

impl House {
    pub fn room(&self, seed: u32) -> Room {
        Room {
            pose: Transform::from_translation(self.at.extend(height(seed, self.at)).xzy())
                .with_rotation(Quat::from_rotation_y(self.turn)),
            half: self.half,
        }
    }

    /// Where the lamp hangs, above the floor.
    pub fn light(&self) -> Vec3 {
        Vec3::Y * (self.half.y * 2. - 0.55)
    }

    /// Turn a place in the plan of the house into a place in the world.
    pub fn place(&self, local: Vec2) -> Vec2 {
        self.at + (Quat::from_rotation_y(self.turn) * local.extend(0.).xzy()).xz()
    }

    /// A place in the world in the plan of the house.
    pub fn local(&self, at: Vec2) -> Vec2 {
        (Quat::from_rotation_y(-self.turn) * (at - self.at).extend(0.).xzy()).xz()
    }

    /// Some homes are mirrored.
    fn side(&self) -> f32 {
        if (self.seed * 53.) % 1. < 0.5 {
            -1.
        } else {
            1.
        }
    }

    /// How someone lies in the bed of a home, seen from its floor.
    pub fn bed(&self) -> Transform {
        let Vec3 { x, z, .. } = self.half;
        // On their back, with the feet towards the door.
        Transform::from_xyz((x - 0.85) * self.side(), 0.74, -z + 2.26).with_rotation(
            Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
                * Quat::from_rotation_y(std::f32::consts::PI),
        )
    }

    /// The top of the chimney.
    pub fn chimney(&self) -> Vec3 {
        let Vec3 { x, y, z } = self.half;
        Vec3::new(x * 0.5, y * 2. + z * 0.72 * 0.95 + 0.8, -z * 0.3)
    }

    /// Lit glass in every window, only to be seen from outside.
    pub fn panes(&self) -> Mesh {
        let mut points = vec![];
        for (side, gaps) in self.walls() {
            for (x, w, low, high) in gaps.into_iter().filter(|gap| gap.2 > 0.) {
                // Counterclockwise from outside.
                points.extend(
                    [[x - w, low], [x + w, low], [x + w, high], [x - w, high]]
                        .map(|[x, y]| (side * Vec3::new(x, y, -WALL)).to_array()),
                );
            }
        }
        let indices = (0..points.len() as u32 / 4)
            .flat_map(|i| [0, 1, 2, 0, 2, 3].map(|corner| 4 * i + corner))
            .collect();
        Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; points.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(bevy::mesh::Indices::U32(indices))
    }

    /// Every outer wall with its openings. Walls face +Z, seen from their own pose.
    fn walls(&self) -> [(Transform, Vec<Gap>); 4] {
        let Vec3 { x, z, .. } = self.half;
        let window = |x, w| (x, w, 1.05, 1.95);
        let shop = self.usage == Use::Shop;
        let aside = if shop { -1.8 } else { 0. };
        let quarter = std::f32::consts::FRAC_PI_2;
        let wall = |turn, out, gaps| {
            let turn = Transform::from_rotation(Quat::from_rotation_y(turn));
            (turn * Transform::from_xyz(0., 0., out), gaps)
        };
        [
            wall(
                0.,
                z,
                vec![
                    window(-0.6 * x, 0.55),
                    (0., DOOR, 0., DOOR_TOP),
                    window(0.6 * x, 0.55),
                ],
            ),
            // The shop's shelves cover its back wall.
            wall(
                2. * quarter,
                z,
                if shop {
                    vec![]
                } else {
                    vec![window(-0.5 * x, 0.5), window(0.5 * x, 0.5)]
                },
            ),
            wall(quarter, x, vec![window(aside, 0.5)]),
            wall(-quarter, x, vec![window(-aside, 0.5)]),
        ]
    }

    pub fn raise(&self, g: &mut Geometry, pose: Transform, solid: bool) {
        let Vec3 { x, y, z } = self.half;
        let eaves = y * 2.;
        let rise = z * 0.72;
        let shop = self.usage == Use::Shop;
        for (i, (side, gaps)) in self.walls().into_iter().enumerate() {
            let length = if i < 2 { x } else { z - 2. * WALL };
            wall(g, pose * side, [length, eaves], &gaps, self.tint, solid);
        }
        let floor = Vec3::new(x - 0.02, 0.1, z - 0.02);
        g.block(pose, Vec3::Y * (FLOOR - 0.1), floor, PINE);
        g.roof(
            pose,
            Vec3::new(x + 0.35, eaves, z + 0.45),
            rise,
            [SNOW, self.tint],
        );
        g.block(
            pose,
            Vec3::new(x * 0.5, eaves + rise * 0.95, -z * 0.3),
            Vec3::new(0.32, 0.75, 0.32),
            DARK,
        );
        if shop {
            self.shop(g, pose, solid);
        } else {
            self.home(g, pose, solid);
        }
        if solid {
            return;
        }
        let ceiling = Vec3::new(x - WALL, 0.02, z - WALL);
        g.block(pose, Vec3::Y * (eaves - 0.03), ceiling, PINE);
        for (sx, sz) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
            let at = Vec3::new(sx * x, y, sz * z);
            g.block(pose, at, Vec3::new(0.11, y, 0.11), WHITE);
        }
        // The door has swung out towards the wall.
        let hinge = pose
            * Transform::from_xyz(-DOOR - 0.05, 0., z + 0.06)
                .with_rotation(Quat::from_rotation_y(-2.1));
        let leaf = Vec3::new(DOOR - 0.03, DOOR_TOP / 2. - 0.06, 0.035);
        g.block(hinge, Vec3::new(DOOR, DOOR_TOP / 2. + 0.02, 0.), leaf, WOOD);
        let knob = Vec3::new(DOOR * 1.8, 1.05, 0.);
        g.block(hinge, knob, Vec3::new(0.03, 0.03, 0.08), DARK);
        // The cord of the lamp.
        let light = self.light();
        let cord = Vec3::new(0.015, (eaves - light.y) / 2., 0.015);
        g.block(pose, light.with_y((eaves + light.y) / 2.), cord, DARK);
    }

    fn shop(&self, g: &mut Geometry, pose: Transform, solid: bool) {
        let Vec3 { x, z, .. } = self.half;
        let wide = x - 2. * WALL;
        // Nobody walks around the counter.
        let counter = Vec3::new(0., 0.5, COUNTER);
        g.block(pose, counter, Vec3::new(wide, 0.5, 0.32), WOOD);
        let crate_at = Vec3::new(-x + 1., 0.35, 2.);
        g.block(pose, crate_at, Vec3::new(0.5, 0.35, 0.8), PINE);
        let barrel = Vec3::new(x - 0.85, 0.45, 2.9);
        g.block(pose, barrel, Vec3::new(0.33, 0.45, 0.33), WOOD);
        if solid {
            return;
        }
        let top = Vec3::new(wide, 0.04, 0.4);
        g.block(pose, Vec3::new(0., 1.02, COUNTER), top, WHITE);
        // A scale for the fish.
        let scale = Vec3::new(1.5, 1.14, COUNTER);
        g.block(pose, scale, Vec3::new(0.2, 0.08, 0.16), DARK);
        let pan = scale + Vec3::Y * 0.12;
        g.block(pose, pan, Vec3::new(0.3, 0.02, 0.2), [0.5, 0.53, 0.56]);
        // Fish on ice, and rods in a barrel.
        let ice = crate_at + Vec3::Y * 0.33;
        g.block(pose, ice, Vec3::new(0.44, 0.06, 0.74), SNOW);
        for i in 0..4 {
            let at = ice + Vec3::new(0., 0.1, i as f32 * 0.36 - 0.54);
            let tint = [[0.10, 0.20, 0.12], [0.45, 0.50, 0.55]][i % 2];
            g.gem(pose, at, Vec3::new(0.34, 0.07, 0.11), tint);
            g.gem(pose, at + Vec3::X * 0.34, Vec3::new(0.09, 0.03, 0.12), tint);
        }
        for i in 0..4 {
            let lean = Quat::from_rotation_z(0.12 - i as f32 * 0.08);
            let rod = pose * Transform::from_translation(barrel).with_rotation(lean);
            let at = Vec3::new(i as f32 * 0.1 - 0.15, 0.75, (i % 2) as f32 * 0.16 - 0.08);
            g.block(rod, at, Vec3::new(0.014, 0.8, 0.014), DARK);
        }
        // Goods on the shelves behind the keeper.
        let goods = [
            [0.42, 0.03, 0.02],
            [0.05, 0.14, 0.28],
            OCHRE,
            DARK,
            [0.55, 0.52, 0.42],
            [0.08, 0.22, 0.12],
        ];
        for row in 0..3 {
            let y = 0.7 + row as f32 * 0.72;
            let board = Vec3::new(0., y, -z + 0.5);
            g.block(pose, board, Vec3::new(wide - 0.3, 0.03, 0.24), WOOD);
            for i in 0..12 {
                let pick = (i * 5 + row * 7) % 11;
                let size = Vec3::new(0.14, 0.11, 0.14)
                    + Vec3::new(0.012, 0.014, 0.003) * ((pick * 3) % 8) as f32;
                let at = Vec3::new((i as f32 - 5.5) * 0.76, y + 0.03 + size.y, board.z);
                g.block(pose, at, size, goods[pick % goods.len()]);
            }
        }
        // A sign with a fish above the door.
        let sign = Vec3::new(0., 2.82, z + 0.08);
        g.block(pose, sign, Vec3::new(1.5, 0.46, 0.06), [0.03, 0.10, 0.20]);
        let fish = sign + Vec3::new(0.15, 0., 0.04);
        g.gem(pose, fish, Vec3::new(0.85, 0.28, 0.1), WHITE);
        let tail = fish - Vec3::X * 0.78;
        g.gem(pose, tail, Vec3::new(0.26, 0.34, 0.08), WHITE);
    }

    fn home(&self, g: &mut Geometry, pose: Transform, solid: bool) {
        let Vec3 { x, y, z } = self.half;
        let side = self.side();
        let at = |right: f32, up: f32, out: f32| Vec3::new(right * side, up, out);
        let stove = at(-x + 0.75, 0.55, -z + 0.72);
        g.block(pose, stove, Vec3::new(0.38, 0.55, 0.34), DARK);
        let bed = at(x - 0.85, 0.28, -z + 1.35);
        g.block(pose, bed, Vec3::new(0.52, 0.24, 1.02), WOOD);
        let table = at(x - 1.35, 0.42, z - 1.45);
        if solid {
            g.block(pose, table, Vec3::new(0.6, 0.38, 0.45), WOOD);
            return;
        }
        let (fire, pipe) = (stove + Vec3::new(0., 0.1, 0.34), y * 2. - 1.1);
        g.block(pose, fire, Vec3::new(0.2, 0.13, 0.015), GLOW);
        let flue = stove.with_y(1.1 + pipe / 2.);
        g.block(pose, flue, Vec3::new(0.08, pipe / 2., 0.08), DARK);
        let cloth = PAINTS[(self.seed * 31. % 1. * PAINTS.len() as f32) as usize];
        let blanket = bed + Vec3::new(0., 0.29, 0.25);
        g.block(pose, blanket, Vec3::new(0.54, 0.06, 0.79), cloth);
        let pillow = bed + Vec3::new(0., 0.31, -0.76);
        g.block(pose, pillow, Vec3::new(0.36, 0.07, 0.2), WHITE);
        g.block(
            pose,
            table.with_y(0.78),
            Vec3::new(0.62, 0.03, 0.47),
            PINE.map(|c| c * 0.8),
        );
        for (dx, dz) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
            let leg = table + Vec3::new(dx * 0.52, 0., dz * 0.38);
            g.block(pose, leg, Vec3::new(0.035, 0.36, 0.035), WOOD);
        }
        let cup = table.with_y(0.87) + Vec3::new(0.2, 0., -0.1);
        g.block(pose, cup, Vec3::new(0.05, 0.06, 0.05), WHITE);
        let bench = table + at(-0.95, 0., 0.);
        g.block(pose, bench.with_y(0.44), Vec3::new(0.16, 0.03, 0.45), WOOD);
        for end in [-1., 1.] {
            let leg = bench.with_y(0.24) + Vec3::Z * end * 0.36;
            g.block(pose, leg, Vec3::new(0.13, 0.18, 0.03), WOOD);
        }
        let rug = Vec3::new(1.1, 0.008, 0.8);
        g.block(pose, Vec3::Y * (FLOOR + 0.01), rug, cloth);
        // A shelf between the back windows.
        let shelf = Vec3::new(0., 1.5, -z + 0.4);
        g.block(pose, shelf, Vec3::new(0.7, 0.025, 0.15), WOOD);
        for i in 0..5 {
            let tall = 0.08 + (self.seed * 17. + i as f32 * 0.37) % 1. * 0.09;
            let at = shelf + Vec3::new(i as f32 * 0.24 - 0.48, 0.03 + tall, 0.);
            let tint = [WHITE, BLUE, OCHRE, RED][i % 4];
            g.block(pose, at, Vec3::new(0.06, tall, 0.06), tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::*, *};
    use crate::wilds::{DEFAULT_SEED, square};
    use game_physics::{ControllerPlugin, SimulationPlugin};

    /// A walker in front of every house goes through the door to its middle, and the shop's
    /// counter stops them within reach of the keeper.
    #[test]
    fn every_house_can_be_entered_and_the_counter_holds() {
        use game_core::{MotionRequest, Player, SteerPlayer};
        let seed = DEFAULT_SEED;
        let village = closest(seed, Vec2::ZERO)[1];
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            SimulationPlugin,
            ControllerPlugin,
        ))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / 60.),
        ));
        #[derive(Component)]
        struct Goal(Vec2);
        app.add_systems(
            Update,
            (|mut all: Query<(&Goal, &Transform, &mut MotionRequest)>| {
                for (goal, pose, mut step) in &mut all {
                    step.displacement = (goal.0 - pose.translation.xz()).clamp_length_max(0.05);
                }
            })
            .in_set(SteerPlayer),
        );
        app.finish();
        app.cleanup();
        for key in square(crate::wilds::sector(village.at), 1) {
            let g = Geometry::build(seed, key, true, None);
            let land = game_physics::terrain_surface(g.points, g.faces);
            app.world_mut().spawn((crate::wilds::at(key), land));
        }
        let mut walkers = vec![];
        for house in village.houses() {
            let out = Quat::from_rotation_y(house.turn) * Vec3::Z;
            let start = house.at + out.xz() * (house.half.z + 3.);
            let goal = if house.usage == Use::Shop {
                // Straight through the counter, to where the keeper stands.
                house.at + out.xz() * KEEPER.z
            } else {
                house.at
            };
            let at = start.extend(height(seed, start) + 0.1).xzy();
            let pose = Transform::from_translation(at);
            let id = app.world_mut().spawn((Player, Goal(goal), pose)).id();
            walkers.push((id, house));
        }
        for _ in 0..360 {
            app.update();
        }
        for (id, house) in walkers {
            let at = app.world().get::<Transform>(id).unwrap().translation;
            assert!(house.room(seed).contains(at + Vec3::Y), "{at}");
            let left = at.xz().distance(house.at);
            if house.usage == Use::Shop {
                assert!(
                    (0. ..0.1).contains(&(left + COUNTER + 0.32 + 0.35).abs()),
                    "{left}"
                );
                assert!(at.xz().distance(village.shop()) < 2.5);
            } else {
                assert!(left < 0.1, "{left}");
            }
        }
    }

    #[test]
    fn rooms_keep_weather_out_up_to_the_walls() {
        let village = home(DEFAULT_SEED);
        let rooms = rooms(DEFAULT_SEED, village.at);
        assert_eq!(rooms.len(), village.houses().len());
        let inside = |p: Vec3| rooms.iter().any(|room| room.contains(p));
        let counter = counter(DEFAULT_SEED);
        assert!(inside(counter + Vec3::Y) && !inside(counter + Vec3::Y * 5.));
        assert!(!inside(
            village
                .at
                .extend(height(DEFAULT_SEED, village.at) + 1.)
                .xzy()
        ));
    }
}
