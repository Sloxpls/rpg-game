use super::land::*;
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};

const N: usize = (SIDE / STEP) as usize;
type Tint = [f32; 3];
const SNOW: Tint = [0.78, 0.88, 0.99];

#[derive(Default)]
pub struct Geometry {
    pub points: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
    colors: Vec<Tint>,
}

impl Geometry {
    fn face(&mut self, face: [u32; 3], color: Tint) {
        self.faces.push(face);
        self.colors.push(color);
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

    fn detail(&mut self, f: Feature, p: Vec3, solid: bool) {
        let scale = f.size;
        let up = Vec3::Y * scale;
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
            Biome::Spruce => {
                for i in 0..4 {
                    let r = (1.68 - i as f32 * 0.29) * scale * (0.78 + f.variant * 0.43);
                    let root = p + up * (0.84 + i as f32 * 1.22);
                    self.taper(root, r, 0.035, 2.85 * scale, 8, [0.024, 0.125, 0.104]);
                    self.taper(
                        root + up * (0.40 + f.variant * 0.31),
                        r * (0.89 - f.variant * 0.08),
                        0.025,
                        (2.54 - f.variant * 0.28) * scale,
                        8,
                        SNOW,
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
                    self.taper(
                        root,
                        1.42 * scale,
                        0.65 * scale,
                        1.28 * scale,
                        7,
                        [0.065, 0.21, 0.14],
                    );
                    self.taper(
                        root + up * 0.93,
                        0.97 * scale,
                        0.12 * scale,
                        0.80 * scale,
                        7,
                        SNOW,
                    );
                }
            }
            Biome::Birch => {
                for i in 0..6 {
                    let a = i as f32 * 2.4 + f.variant * 6.;
                    self.taper(
                        p + up * (0.45 + i as f32 * 0.65),
                        scale * 0.235,
                        scale * 0.22,
                        0.09 * scale,
                        5,
                        [0.055, 0.045, 0.05],
                    );
                    let root = p + up * (1.9 + i as f32 * 0.48);
                    let axis = Vec3::new(a.sin(), 1.6, a.cos()).normalize();
                    let index = self.points.len();
                    self.taper(root, scale * 0.10, scale * 0.02, scale * 2.4, 4, bark);
                    let rot = Quat::from_rotation_arc(Vec3::Y, axis);
                    for v in &mut self.points[index..] {
                        *v = root + rot * (*v - root);
                    }
                    let crown = root + axis * scale * 2.1;
                    self.taper(
                        crown - up * 0.55,
                        0.38 * scale,
                        0.87 * scale,
                        0.96 * scale,
                        6,
                        [0.42, 0.52, 0.57],
                    );
                    self.taper(
                        crown + up * 0.40,
                        0.88 * scale,
                        0.27 * scale,
                        scale,
                        6,
                        SNOW,
                    );
                }
            }
            _ => unreachable!(),
        }
    }

    pub fn build(key: IVec2, solid: bool) -> Self {
        let mut g = Self::default();
        let origin = (key * SIDE).as_vec2();
        for z in 0..=N {
            for x in 0..=N {
                let p = Vec2::new(x as f32, z as f32) * STEP as f32;
                g.points.push(Vec3::new(p.x, height(origin + p), p.y));
            }
        }
        for z in 0..N {
            for x in 0..N {
                let a = (z * (N + 1) + x) as u32;
                let b = a + N as u32 + 1;
                for face in [[a, b, a + 1], [a + 1, b, b + 1]] {
                    let [v, w, u] = face.map(|i| g.points[i as usize]);
                    let k = random(key * N as i32 + IVec2::new(x as i32, z as i32), 33);
                    let tint = if v.y == ICE && w.y == ICE && u.y == ICE {
                        [0.105 + k * 0.045, 0.41 + k * 0.07, 0.62 + k * 0.09]
                    } else {
                        [0.76 + k * 0.04, 0.855 + k * 0.03, 0.97]
                    };
                    g.face(face, tint);
                }
            }
        }
        let cells = SIDE / 6;
        for z in 0..cells {
            for x in 0..cells {
                let Some(f) = feature(key * cells + IVec2::new(x, z)) else {
                    continue;
                };
                let p = f.point - origin;
                g.detail(f, Vec3::new(p.x, height(f.point), p.y), solid);
            }
        }
        g
    }

    pub fn mesh(self) -> Mesh {
        let mut positions = Vec::with_capacity(self.faces.len() * 3);
        let mut normals = Vec::with_capacity(positions.capacity());
        let mut colors = Vec::with_capacity(positions.capacity());
        for (face, [r, g, b]) in self.faces.into_iter().zip(self.colors) {
            let [a, bp, c] = face.map(|i| self.points[i as usize]);
            let normal = (bp - a).cross(c - a).normalize_or_zero().to_array();
            positions.extend([a.to_array(), bp.to_array(), c.to_array()]);
            normals.extend([normal; 3]);
            colors.extend([[r, g, b, 1.]; 3]);
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    }
}

#[test]
fn shared_edges_match_across_negative_chunks_and_physics() {
    let a = Geometry::build(IVec2::NEG_X, false);
    let b = Geometry::build(IVec2::ZERO, true);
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
