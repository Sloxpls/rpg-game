//! Trees, rocks and forest obstacles for visible and physical chunks.
use super::*;

/// One ring of a round shape: distance from the axis, height and color.
type Ring = (f32, f32, Tint);

impl Geometry {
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

    pub(super) fn detail(&mut self, world_seed: u32, f: Feature, p: Vec3, solid: bool) {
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
}
