//! Chunk construction and shared geometry primitives.
mod mesh;
mod vegetation;

use super::{
    land::*,
    surface::REPEAT,
    trail::{CELL, CELLS, Field},
};
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use std::collections::HashMap;

const N: usize = (SIDE / STEP) as usize;
type Tint = [f32; 3];
const SNOW: Tint = [0.84, 0.90, 0.98];
/// Snow at the bottom of a rut.
const PRESSED: Tint = [0.50, 0.63, 0.82];
const NEEDLES: Tint = [0.030, 0.105, 0.062];
const CREVICE: Tint = [0.011, 0.040, 0.027];

fn mix(a: Tint, b: Tint, t: f32) -> Tint {
    Vec3::from(a).lerp(b.into(), t).to_array()
}

#[derive(Default)]
pub struct Geometry {
    pub points: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
    /// One color per corner.
    colors: Vec<[Tint; 3]>,
}

/// The visible parts of a chunk. A part without faces is None.
pub struct Meshes {
    pub snow: Option<Mesh>,
    pub ice: Option<Mesh>,
    pub props: Option<Mesh>,
    pub land: Land,
}

/// How to draw a quad of driven snow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    /// Left open for a mesh of its own.
    Near,
    /// Every fourth grid point, in the chunk's own mesh.
    Far,
}

/// What a chunk needs to redraw its snow when machines press it down.
#[derive(Component)]
pub struct Land {
    key: IVec2,
    points: Vec<Vec3>,
    slopes: Vec<Vec3>,
    colors: Vec<[Tint; 3]>,
    /// The entity with the chunk's snow mesh.
    pub snow: Option<Entity>,
    /// Entities of driven quads near the player.
    pub near: HashMap<IVec2, Entity>,
    pub stale: bool,
}

#[derive(Default)]
struct Patch {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Patch {
    fn corner(&mut self, at: Vec3, normal: Vec3, [r, g, b]: Tint) {
        self.positions.push(at);
        self.normals.push(normal.normalize());
        self.colors.push([r, g, b, 1.]);
    }

    fn mesh(self) -> Mesh {
        let tangents: Vec<_> = self
            .normals
            .iter()
            .map(|n| (Vec3::X - n * n.x).normalize().extend(1.).to_array())
            .collect();
        let uvs: Vec<_> = self
            .positions
            .iter()
            .map(|p| (p.xz() / REPEAT).to_array())
            .collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

impl Geometry {
    fn face(&mut self, face: [u32; 3], color: Tint) {
        self.faces.push(face);
        self.colors.push([color; 3]);
    }

    // Stacked tapered rings keep each woodland chunk in a single draw.
    fn taper(&mut self, at: Vec3, base: f32, top: f32, height: f32, sides: u32, color: Tint) {
        let first = self.points.len() as u32;
        for i in 0..sides {
            let (s, c) = (std::f32::consts::TAU * i as f32 / sides as f32).sin_cos();
            let dir = Vec3::new(c, 0., s);
            self.points
                .extend([at + dir * base, at + dir * top + Vec3::Y * height]);
        }
        for i in 0..sides {
            let a = first + 2 * i;
            let b = first + 2 * ((i + 1) % sides);
            self.face([a, a + 1, b], color);
            self.face([b, a + 1, b + 1], color);
            if i > 0 && i + 1 < sides {
                self.face([first + 1, b + 1, a + 1], color);
            }
        }
    }

    /// Add a convex shape around the origin of `pose`, with its faces turned outwards.
    fn hull(&mut self, pose: Transform, points: &[Vec3], faces: &[([u32; 3], Tint)]) {
        let first = self.points.len() as u32;
        let middle = points.iter().sum::<Vec3>() / points.len() as f32;
        self.points.extend(points.iter().map(|&p| pose * p));
        for &([a, b, c], tint) in faces {
            let [pa, pb, pc] = [a, b, c].map(|i| points[i as usize]);
            let out = (pb - pa).cross(pc - pa).dot(pa - middle) > 0.;
            let face = if out { [a, b, c] } else { [a, c, b] };
            self.face(face.map(|i| first + i), tint);
        }
    }

    /// A box with its centre at `at` in the space of `pose`.
    pub(super) fn block(&mut self, pose: Transform, at: Vec3, half: Vec3, tint: Tint) {
        let points: [Vec3; 8] = std::array::from_fn(|i| {
            let side = |bit: usize| if i & bit == 0 { -1. } else { 1. };
            at + half * Vec3::new(side(1), side(2), side(4))
        });
        let faces = [
            [0, 1, 2],
            [1, 2, 3],
            [4, 5, 6],
            [5, 6, 7],
            [0, 1, 4],
            [1, 4, 5],
            [2, 3, 6],
            [3, 6, 7],
            [0, 2, 4],
            [2, 4, 6],
            [1, 3, 5],
            [3, 5, 7],
        ];
        self.hull(pose, &points, &faces.map(|face| (face, tint)));
    }

    /// A gable roof with its eaves at `half.y` and the ridge along X.
    pub(super) fn roof(
        &mut self,
        pose: Transform,
        half: Vec3,
        rise: f32,
        [cover, gable]: [Tint; 2],
    ) {
        let points = [-1., 1.].map(|side| {
            let x = side * half.x;
            [
                Vec3::new(x, half.y, -half.z),
                Vec3::new(x, half.y, half.z),
                Vec3::new(x, half.y + rise, 0.),
            ]
        });
        let faces = [
            ([0, 1, 2], gable),
            ([3, 4, 5], gable),
            ([0, 2, 3], cover),
            ([2, 3, 5], cover),
            ([1, 2, 4], cover),
            ([2, 4, 5], cover),
            ([0, 1, 3], gable),
            ([1, 3, 4], gable),
        ];
        self.hull(pose, points.as_flattened(), &faces);
    }

    /// Two pyramids base to base.
    pub(super) fn gem(&mut self, pose: Transform, at: Vec3, half: Vec3, tint: Tint) {
        let points = [
            Vec3::NEG_X,
            Vec3::X,
            Vec3::NEG_Y,
            Vec3::Y,
            Vec3::NEG_Z,
            Vec3::Z,
        ]
        .map(|corner| at + corner * half);
        let faces: [_; 8] = std::array::from_fn(|i| {
            let i = i as u32;
            ([i & 1, 2 + (i >> 1 & 1), 4 + (i >> 2)], tint)
        });
        self.hull(pose, &points, &faces);
    }

    pub fn build(
        seed: u32,
        key: IVec2,
        solid: bool,
        route: Option<&super::routes::RouteChunk>,
    ) -> Self {
        let mut g = Self::default();
        let origin = (key * SIDE).as_vec2();
        for z in 0..=N {
            for x in 0..=N {
                let p = Vec2::new(x as f32, z as f32) * STEP as f32;
                g.points.push(Vec3::new(p.x, height(seed, origin + p), p.y));
            }
        }
        let shores: Vec<_> = g
            .points
            .iter()
            .map(|p| {
                if p.y == ICE && !solid {
                    shelter(seed, origin + p.xz())
                } else {
                    0.
                }
            })
            .collect();
        let snow: Vec<_> = g
            .points
            .iter()
            .map(|p| {
                if solid {
                    0.
                } else {
                    let at = origin + p.xz();
                    let packed = route.map_or(0., |r| r.packed_snow(at));
                    loose_snow(seed, at, p.y) * super::routes::snow_scale(packed)
                }
            })
            .collect();
        for z in 0..N {
            for x in 0..N {
                let a = (z * (N + 1) + x) as u32;
                let b = a + N as u32 + 1;
                for face in [[a, b, a + 1], [a + 1, b, b + 1]] {
                    let ice = face.iter().all(|&i| g.points[i as usize].y == ICE);
                    let tints = face.map(|i| {
                        let p = g.points[i as usize];
                        let at = origin + p.xz();
                        if ice {
                            // Snow drifts in from the shore and hides the edge of the grid.
                            let shore = shores[i as usize];
                            let bare = bare_ice(at) * (1. - shore);
                            mix(
                                mix([0.82, 0.90, 0.98], [0.17, 0.42, 0.56], bare),
                                [1.24, 1.16, 1.14],
                                shore,
                            )
                        } else {
                            // Packed snow is greyer and deep snow is white.
                            let deep = (snow[i as usize] / 0.6).min(1.);
                            let t = polish(at) * 0.3 + deep * 0.7;
                            let tint = mix([0.60, 0.72, 0.88], [0.97, 0.98, 1.], t);
                            let packed = route.map_or(0., |r| r.packed_snow(at));
                            mix(tint, [0.63, 0.72, 0.83], packed * 0.65)
                        }
                    });
                    g.faces.push(face);
                    g.colors.push(tints);
                }
            }
        }
        let cells = SIDE / 6;
        for z in 0..cells {
            for x in 0..cells {
                let Some(f) = feature(seed, key * cells + IVec2::new(x, z)) else {
                    continue;
                };
                if route.is_some_and(|r| r.clears(f.point)) {
                    continue;
                }
                let p = f.point - origin;
                g.detail(seed, f, Vec3::new(p.x, height(seed, f.point), p.y), solid);
            }
        }
        super::village::build(&mut g, seed, key, solid);
        if let Some(route) = route {
            route.build(&mut g, seed, origin, solid);
        }
        g
    }
}

/// 1 on ice beside the shore, 0 out on the lake.
fn shelter(seed: u32, at: Vec2) -> f32 {
    let land = |reach: f32| {
        (-1..=1).any(|x| {
            (-1..=1).any(|z| height(seed, at + Vec2::new(x as f32, z as f32) * reach) > ICE)
        })
    };
    let step = STEP as f32;
    if land(step) {
        1.
    } else if land(step * 2.) {
        0.55
    } else {
        0.
    }
}

#[test]
fn dense_forest_obstacles_match_their_physics() {
    for variant in [0.08, 0.22, 0.75] {
        let f = Feature {
            point: Vec2::ZERO,
            tree: Some(Biome::Thicket),
            variant,
            size: 1.,
        };
        let mut visible = Geometry::default();
        let mut solid = Geometry::default();
        visible.detail(DEFAULT_SEED, f, Vec3::ZERO, false);
        solid.detail(DEFAULT_SEED, f, Vec3::ZERO, true);
        assert!(visible.points.starts_with(&solid.points));
        assert!(visible.faces.starts_with(&solid.faces));
        assert!(!solid.faces.is_empty());
        let high = solid.points.iter().map(|p| p.y).fold(0., f32::max);
        let reach = solid
            .points
            .iter()
            .map(|p| p.xz().length())
            .fold(0., f32::max);
        match variant {
            v if v < 0.14 => assert!(high > 0.6 && high < 1. && reach < 0.6),
            v if v < 0.36 => assert!(reach > 2.5 && high < 1.),
            _ => assert!(high > 4.),
        }
    }
}

#[test]
fn shared_edges_match_across_negative_chunks_and_physics() {
    let a = Geometry::build(DEFAULT_SEED, IVec2::NEG_X, false, None);
    let b = Geometry::build(DEFAULT_SEED, IVec2::ZERO, true, None);
    for row in 0..=N {
        assert_eq!(
            a.points[row * (N + 1) + N] - Vec3::X * SIDE as f32,
            b.points[row * (N + 1)]
        );
    }
    assert!(a.faces.iter().take(2 * N * N).all(|f| {
        let [a, b, c] = f.map(|i| a.points[i as usize]);
        (b - a).cross(c - a).y > 0.
    }));
}

#[test]
fn every_face_lands_in_one_visible_part() {
    for key in [IVec2::ZERO, IVec2::new(1, -2), IVec2::new(-2, -2)] {
        let g = Geometry::build(DEFAULT_SEED, key, false, None);
        let faces = g.faces.len();
        let parts = g.meshes(DEFAULT_SEED, key);
        let count = |mesh: &Option<Mesh>| mesh.as_ref().map_or(0, |mesh| mesh.count_vertices());
        let (snow, ice, props) = (count(&parts.snow), count(&parts.ice), count(&parts.props));
        assert_eq!(snow + ice + props, faces * 3);
        assert!(ice > 0 || key != IVec2::new(1, -2));
    }
}

#[test]
fn driven_quads_meet_the_untouched_surface() {
    let field = Field::default();
    let parts =
        Geometry::build(DEFAULT_SEED, IVec2::ZERO, false, None).meshes(DEFAULT_SEED, IVec2::ZERO);
    let snow = parts.snow.as_ref().unwrap().count_vertices();
    let land = parts.land;
    let count = |detail: Option<Detail>| land.mesh(&field, |_| detail).count_vertices();
    assert_eq!(count(None), snow);
    assert_eq!(count(Some(Detail::Near)), 0);
    assert_eq!(count(Some(Detail::Far)), N * N * 49);
    // Without ruts the fine surface is the same two triangles.
    let mut patch = Patch::default();
    land.sink(&mut patch, IVec2::new(3, 2), 1, &field);
    let [a, right, down, across] = Land::corners(IVec2::new(3, 2)).map(|i| land.points[i]);
    let side = CELLS as usize;
    for (i, corner) in [
        (0, a),
        (side, right),
        (side * (side + 1), down),
        ((side + 1) * (side + 1) - 1, across),
    ] {
        assert!(patch.positions[i].distance(corner) < 1e-4);
    }
}
