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

/// One ring of a round shape: distance from the axis, height and color.
type Ring = (f32, f32, Tint);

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

impl Land {
    /// World positions of this chunk's quads.
    pub fn quads(key: IVec2) -> impl Iterator<Item = IVec2> {
        let n = N as i32;
        (0..n * n).map(move |i| key * n + IVec2::new(i % n, i / n))
    }

    pub fn chunk_of(quad: IVec2) -> IVec2 {
        quad.div_euclid(IVec2::splat(N as i32))
    }

    fn corners(quad: IVec2) -> [usize; 4] {
        let local = quad.rem_euclid(IVec2::splat(N as i32)).as_uvec2();
        let a = local.y as usize * (N + 1) + local.x as usize;
        [a, a + 1, a + N + 1, a + N + 2]
    }

    fn sink(&self, patch: &mut Patch, quad: IVec2, step: i32, field: &Field) {
        let [a, right, down, across] = Self::corners(quad);
        let local = quad.rem_euclid(IVec2::splat(N as i32));
        let face = 2 * (local.y as usize * N + local.x as usize);
        let first = patch.positions.len() as u32;
        let side = CELLS / step;
        for z in 0..=side {
            for x in 0..=side {
                let (u, v) = (x as f32 / side as f32, z as f32 / side as f32);
                // The same two triangles as the untouched surface.
                let (ids, weights, tints) = if x + z <= side {
                    ([a, down, right], [1. - u - v, v, u], self.colors[face])
                } else {
                    (
                        [right, down, across],
                        [1. - v, 1. - u, u + v - 1.],
                        self.colors[face + 1],
                    )
                };
                let blend = |values: [Vec3; 3]| -> Vec3 {
                    values.into_iter().zip(weights).map(|(v, w)| v * w).sum()
                };
                let node = quad * CELLS + IVec2::new(x, z) * step;
                let depth = field.shown(node);
                let rise = |axis: IVec2| {
                    (field.shown(node + axis * step) - field.shown(node - axis * step))
                        / (2. * step as f32 * CELL)
                };
                let normal = blend(ids.map(|i| self.slopes[i]));
                let pressed = (depth / 0.15).clamp(0., 1.) * 0.75;
                patch.corner(
                    blend(ids.map(|i| self.points[i])) - Vec3::Y * depth,
                    normal / normal.y + Vec3::new(rise(IVec2::X), 0., rise(IVec2::Y)),
                    mix(blend(tints.map(Vec3::from)).to_array(), PRESSED, pressed),
                );
            }
        }
        let row = side as u32 + 1;
        for z in 0..side as u32 {
            for x in 0..side as u32 {
                let a = first + z * row + x;
                let b = a + row;
                patch.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    /// One driven quad in full detail.
    pub fn quad(&self, quad: IVec2, field: &Field) -> Mesh {
        let mut patch = Patch::default();
        self.sink(&mut patch, quad, 1, field);
        patch.mesh()
    }

    /// The chunk's snow with its driven quads.
    pub fn mesh(&self, field: &Field, detail: impl Fn(IVec2) -> Option<Detail>) -> Mesh {
        let mut patch = Patch::default();
        for (i, quad) in Self::quads(self.key).enumerate() {
            match detail(quad) {
                Some(Detail::Near) => {}
                Some(Detail::Far) => self.sink(&mut patch, quad, 4, field),
                None => {
                    let [a, right, down, across] = Self::corners(quad);
                    for (face, ids) in [[a, down, right], [right, down, across]]
                        .into_iter()
                        .enumerate()
                    {
                        if ids.iter().all(|&i| self.points[i].y == ICE) {
                            continue;
                        }
                        for (id, tint) in ids.into_iter().zip(self.colors[2 * i + face]) {
                            patch.indices.push(patch.positions.len() as u32);
                            patch.corner(self.points[id], self.slopes[id], tint);
                        }
                    }
                }
            }
        }
        patch.mesh()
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

    /// A thin three-sided spike from `at` along `reach`.
    fn branch(&mut self, at: Vec3, reach: Vec3, radius: f32, color: Tint) {
        let first = self.points.len() as u32;
        let across = reach.any_orthonormal_vector() * radius;
        let turn = Quat::from_axis_angle(reach.normalize_or(Vec3::Y), std::f32::consts::TAU / 3.);
        self.points.extend([
            at + across,
            at + turn * across,
            at + turn * (turn * across),
            at + reach,
        ]);
        for face in [[0, 1, 3], [1, 2, 3], [2, 0, 3]] {
            self.face(face.map(|i| first + i), color);
        }
    }

    /// A closed shape of rings from the bottom up. Uneven rims make branches instead of cones.
    /// `seed` picks a different outline for every call.
    fn rings(&mut self, at: Vec3, rings: &[Ring], sides: u32, uneven: f32, seed: IVec2) {
        let first = self.points.len() as u32;
        let turn = random(seed, 40) * std::f32::consts::TAU;
        let mut tints = Vec::with_capacity(rings.len() * sides as usize);
        for (row, &(radius, y, tint)) in rings.iter().enumerate() {
            for i in 0..sides {
                let wild = random(seed + IVec2::new(i as i32, 0), 41) - 0.5;
                let tip = if i % 2 == 0 { 1. } else { 1. - uneven };
                let reach = radius * tip * (1. + wild * uneven * 0.7);
                let (s, c) = (turn + std::f32::consts::TAU * i as f32 / sides as f32).sin_cos();
                // Branch tips hang down.
                let droop = if row == 0 {
                    (tip - 1. + uneven) * radius * 0.35
                } else {
                    0.
                };
                self.points
                    .push(at + Vec3::new(c * reach, y - droop, s * reach));
                let patch = random(seed + IVec2::new(i as i32, row as i32), 42);
                tints.push(mix(tint, NEEDLES, patch * patch * uneven * 2.4));
            }
        }
        for row in 0..rings.len() as u32 - 1 {
            for i in 0..sides {
                let j = (i + 1) % sides;
                let [a, b] = [i, j].map(|i| row * sides + i);
                let [c, d] = [a + sides, b + sides];
                for face in [[a, c, b], [b, c, d]] {
                    self.faces.push(face.map(|i| first + i));
                    self.colors.push(face.map(|i| tints[i as usize]));
                }
            }
        }
    }

    fn detail(&mut self, world_seed: u32, f: Feature, p: Vec3, solid: bool) {
        let scale = f.size;
        let up = Vec3::Y * scale;
        let seed = (f.point * 8.).as_ivec2();
        let wood = [0.17, 0.079, 0.045];
        let Some(tree) = f.tree else {
            let start = self.points.len();
            let h = 0.56 + f.variant * 0.68;
            let gray = 0.12 + 0.12 * f.variant;
            self.taper(
                p - up * 0.58,
                scale,
                scale * 0.73,
                scale * (h + 0.58),
                6,
                [gray * 0.8, gray, gray * 1.25],
            );
            self.taper(
                p + up * h,
                scale * 0.75,
                scale * 0.42,
                scale * 0.19,
                6,
                SNOW,
            );
            // Shear the whole rock and its snow cap together. Apply the same
            // deformation to the collision mesh to keep the silhouettes aligned.
            let turn = Quat::from_rotation_y(f.variant * std::f32::consts::TAU);
            for v in &mut self.points[start..] {
                let mut local = *v - p;
                local.x *= 1.1 + f.variant * 0.54;
                local.z *= 0.86;
                local.x += local.y * (f.variant - 0.5) * 0.67;
                local.y += local.z * 0.21;
                *v = p + turn * local;
            }
            return;
        };
        if tree == Biome::Thicket && f.variant < 0.36 {
            if f.variant < 0.14 {
                self.taper(
                    p - up * 0.35,
                    0.49 * scale,
                    0.32 * scale,
                    1.04 * scale,
                    8,
                    wood,
                );
                self.taper(
                    p + up * 0.69,
                    0.34 * scale,
                    0.28 * scale,
                    0.09 * scale,
                    8,
                    SNOW,
                );
            } else {
                // Both collision and display use the same trunk laid across the local slope.
                let axis = Quat::from_rotation_y((f.variant - 0.14) * 14.28) * Vec3::X;
                let end = |sign: f32| {
                    let d = axis * (sign * 2.55 * scale);
                    (p + d).with_y(height(world_seed, f.point + d.xz()) + 0.31 * scale)
                };
                let (a, b) = (end(-1.), end(1.));
                let dir = (b - a).normalize();
                let first = self.points.len();
                self.taper(a, 0.43 * scale, 0.27 * scale, a.distance(b), 8, wood);
                // Unlike standing trees the broad end is exposed, so close it too.
                for i in 1..7 {
                    let k = first as u32;
                    self.face([k, k + i * 2, k + i * 2 + 2], [0.54, 0.31, 0.12]);
                }
                let turn = Quat::from_rotation_arc(Vec3::Y, dir);
                for point in &mut self.points[first..] {
                    *point = a + turn * (*point - a);
                }
                if !solid {
                    let snow = Transform::from_translation((a + b) * 0.5 + up * 0.32)
                        .with_rotation(Quat::from_rotation_arc(Vec3::X, dir));
                    self.block(snow, Vec3::ZERO, Vec3::new(2.42, 0.075, 0.21) * scale, SNOW);
                    for i in 1..5 {
                        let side = if i % 2 == 0 { 1. } else { -1. };
                        self.branch(
                            a.lerp(b, i as f32 / 5.),
                            up * 0.66 + dir.cross(up) * side * 0.58,
                            0.11,
                            wood,
                        );
                    }
                }
            }
            return;
        }
        let birch = tree == Biome::Birch;
        let bark = if birch { [0.85, 0.80, 0.72] } else { wood };
        self.taper(
            p - up * 0.5,
            0.23 * scale,
            0.10 * scale,
            5.6 * scale,
            6,
            bark,
        );
        if solid {
            return;
        }
        match tree {
            Biome::Spruce | Biome::Thicket => {
                let layers = 6;
                let width = 0.80 + f.variant * 0.35;
                for i in 0..layers {
                    let t = i as f32 / layers as f32;
                    let r = (1.72 * (1. - t).powf(0.85) + 0.12) * width * scale;
                    let h = (1.75 - t * 0.65) * scale;
                    self.rings(
                        p + up * (0.62 + 5.3 * t),
                        &[
                            (r, 0., NEEDLES),
                            (r * 0.80, h * 0.20, mix(NEEDLES, SNOW, 0.85)),
                            (r * 0.50, h * 0.44, mix(NEEDLES, SNOW, 0.22)),
                            (0.02, h, if i + 1 == layers { SNOW } else { CREVICE }),
                        ],
                        10,
                        0.30,
                        seed + IVec2::new(0, i * 17),
                    );
                }
            }
            Biome::Pine => {
                self.taper(
                    p + up * 4.8,
                    0.13 * scale,
                    0.07 * scale,
                    3.8 * scale,
                    6,
                    wood,
                );
                for i in 0..5 {
                    let a = i as f32 * 2.4 + f.variant * 6.;
                    let root = p
                        + up * (4.5 + i as f32 * 0.84)
                        + Vec3::new(a.sin(), 0., a.cos()) * scale * 0.62;
                    let r = (1.45 - i as f32 * 0.14) * scale;
                    self.rings(
                        root,
                        &[
                            (r * 0.45, 0., CREVICE),
                            (r, 0.34 * scale, [0.040, 0.115, 0.068]),
                            (r * 0.84, 0.74 * scale, SNOW),
                            (0.05, 1.22 * scale, SNOW),
                        ],
                        10,
                        0.20,
                        seed + IVec2::new(0, i * 17),
                    );
                }
            }
            Biome::Birch => {
                // Bare winter branches with frost on the thin twigs.
                let frost = [0.66, 0.71, 0.80];
                for i in 0..6 {
                    let y = 0.45 + i as f32 * 0.65 + random(seed + IVec2::new(i, 0), 43) * 0.3;
                    let around = scale * (0.23 - 0.0232 * (y + 0.5)) * 1.04;
                    self.taper(
                        p + up * y,
                        around,
                        around,
                        0.07 * scale,
                        6,
                        [0.055, 0.045, 0.05],
                    );
                }
                for i in 0..8 {
                    let a = i as f32 * 2.4 + f.variant * 6.;
                    let t = i as f32 / 7.;
                    let root = p + up * (1.9 + t * 2.9);
                    let axis = Vec3::new(a.sin(), 1.1 + t * 1.5, a.cos()).normalize();
                    let length = scale * (2.5 - t * 0.9);
                    self.branch(root, axis * length, scale * 0.055, bark);
                    for k in 0..7 {
                        let pick = |c| random(seed + IVec2::new(i * 11 + k, 7), c) - 0.5;
                        let at = root + axis * length * (0.35 + k as f32 * 0.105);
                        let side = Vec3::new(pick(44), pick(45) * 0.6 + 0.25, pick(46)) * 2.;
                        let twig = (axis * 0.55 + side) * scale * (1.05 - k as f32 * 0.07);
                        self.branch(at, twig, scale * 0.022, mix(bark, frost, 0.5));
                        self.branch(
                            at + twig * 0.5,
                            (twig.yzx() * 0.4 + twig * 0.35).with_y(twig.y * 0.2),
                            scale * 0.016,
                            frost,
                        );
                    }
                }
            }
            _ => unreachable!(),
        }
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

    fn part(&self, faces: impl Iterator<Item = usize>, slopes: Option<&[Vec3]>) -> Option<Mesh> {
        let (mut positions, mut normals) = (Vec::new(), Vec::new());
        let (mut colors, mut uvs, mut tangents) = (Vec::new(), Vec::new(), Vec::new());
        for index in faces {
            let ids = self.faces[index].map(|i| i as usize);
            let corners = ids.map(|i| self.points[i]);
            let [a, b, c] = corners;
            let flat = (b - a).cross(c - a).normalize_or_zero();
            for ((id, corner), [r, g, b]) in ids.into_iter().zip(corners).zip(self.colors[index]) {
                positions.push(corner.to_array());
                colors.push([r, g, b, 1.]);
                let Some(slopes) = slopes else {
                    normals.push(flat.to_array());
                    continue;
                };
                let normal = slopes[id];
                let tangent = (Vec3::X - normal * normal.x).normalize();
                normals.push(normal.to_array());
                tangents.push(tangent.extend(1.).to_array());
                uvs.push((corner.xz() / REPEAT).to_array());
            }
        }
        if positions.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        if slopes.is_some() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
        }
        Some(mesh)
    }

    pub fn meshes(self, seed: u32, key: IVec2) -> Meshes {
        // The land comes first, then trees and rocks.
        let origin = (key * SIDE).as_vec2();
        // The slope of the land itself, so neighbouring chunks share their normals.
        let slopes: Vec<_> = self.points[..(N + 1) * (N + 1)]
            .iter()
            .map(|p| {
                let at = origin + p.xz();
                let rise = |axis: Vec2| height(seed, at + axis) - height(seed, at - axis);
                Vec3::new(-rise(Vec2::X), 2., -rise(Vec2::Y)).normalize()
            })
            .collect();
        let land = 2 * N * N;
        let frozen = |&i: &usize| {
            self.faces[i]
                .iter()
                .all(|&p| self.points[p as usize].y == ICE)
        };
        Meshes {
            snow: self.part((0..land).filter(|i| !frozen(i)), Some(&slopes)),
            ice: self.part((0..land).filter(frozen), Some(&slopes)),
            props: self.part(land..self.faces.len(), None),
            land: Land {
                key,
                points: self.points[..(N + 1) * (N + 1)].to_vec(),
                colors: self.colors[..land].to_vec(),
                slopes,
                snow: None,
                near: default(),
                stale: false,
            },
        }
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
