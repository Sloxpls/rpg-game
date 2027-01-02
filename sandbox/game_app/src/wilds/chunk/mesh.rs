//! Terrain patches and partitioning chunk faces into snow, ice and props.
use super::*;

impl Land {
    /// World positions of this chunk's quads.
    pub fn quads(key: IVec2) -> impl Iterator<Item = IVec2> {
        let n = N as i32;
        (0..n * n).map(move |i| key * n + IVec2::new(i % n, i / n))
    }

    pub fn chunk_of(quad: IVec2) -> IVec2 {
        quad.div_euclid(IVec2::splat(N as i32))
    }

    pub(super) fn corners(quad: IVec2) -> [usize; 4] {
        let local = quad.rem_euclid(IVec2::splat(N as i32)).as_uvec2();
        let a = local.y as usize * (N + 1) + local.x as usize;
        [a, a + 1, a + N + 1, a + N + 2]
    }

    pub(super) fn sink(&self, patch: &mut Patch, quad: IVec2, step: i32, field: &Field) {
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
