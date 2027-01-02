//! Terrain from a height map. Physics and rendering build the same triangles from it.
use crate::read_ron;
use bevy::prelude::*;
use serde::Deserialize;
use std::{path::Path, sync::Arc};

mod layers;
pub use layers::{LAYERS, Layer, Layers};

/// Cells along one side of a patch, the unit that is drawn with one level of detail.
pub const PATCH: u32 = 32;

/// Heights in metres on a regular grid. The first sample is at the origin, columns go along X
/// and rows along Z.
#[derive(Debug, PartialEq)]
pub struct HeightMap {
    columns: u32,
    rows: u32,
    spacing: f32,
    heights: Vec<f32>,
}

/// Ground with its first corner at the entity's position. Rotation and scale stay at identity.
#[derive(Component, Clone)]
pub struct Terrain(pub Arc<HeightMap>);

/// Describes the samples in the `.r16` file with the same name.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    columns: u32,
    rows: u32,
    /// Metres between two samples.
    spacing: f32,
    /// Height in metres of the sample values 0 and 65535.
    lowest: f32,
    highest: f32,
}

/// Triangles that face up, in the coordinates of the map.
#[derive(Default)]
pub struct Surface {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
}

/// Cells per quad on the edges towards -X, +X, -Z and +Z.
pub type Edges = [u32; 4];

impl HeightMap {
    /// Read a `.ron` description and the raw samples beside it: unsigned 16 bit, little endian,
    /// row by row. Terrain editors call this format R16 or RAW.
    pub fn load(path: &str) -> Result<Self, String> {
        let header: Header = read_ron(path)?;
        let samples = Path::new(path).with_extension("r16");
        let bytes = std::fs::read(&samples).map_err(|e| format!("{}: {e}", samples.display()))?;
        Self::decode(&header, &bytes).map_err(|e| format!("{path}: {e}"))
    }

    fn decode(header: &Header, bytes: &[u8]) -> Result<Self, String> {
        let &Header {
            columns,
            rows,
            spacing,
            lowest,
            highest,
        } = header;
        if !(lowest.is_finite() && highest.is_finite() && lowest < highest) {
            return Err("lowest must be below highest".into());
        }
        let expected = u64::from(columns) * u64::from(rows) * 2;
        if bytes.len() as u64 != expected {
            return Err(format!(
                "expected {expected} bytes of samples, found {}",
                bytes.len()
            ));
        }
        let (samples, _) = bytes.as_chunks();
        let heights = samples.iter().map(|&sample| {
            let part = f32::from(u16::from_le_bytes(sample)) / f32::from(u16::MAX);
            lowest + (highest - lowest) * part
        });
        Self::checked(columns, rows, spacing, heights.collect())
    }

    /// Sample a function of the position in metres.
    pub fn from_fn(
        [columns, rows]: [u32; 2],
        spacing: f32,
        height: impl Fn(Vec2) -> f32,
    ) -> Result<Self, String> {
        let at = |z: u32, x: u32| height(UVec2::new(x, z).as_vec2() * spacing);
        let heights = (0..rows).flat_map(|z| (0..columns).map(move |x| (z, x)));
        let heights = heights.map(|(z, x)| at(z, x)).collect();
        Self::checked(columns, rows, spacing, heights)
    }

    fn checked(columns: u32, rows: u32, spacing: f32, heights: Vec<f32>) -> Result<Self, String> {
        for (name, samples) in [("columns", columns), ("rows", rows)] {
            if !(PATCH + 1..=8193).contains(&samples) || !(samples - 1).is_multiple_of(PATCH) {
                return Err(format!(
                    "{name} must be a multiple of {PATCH} plus 1, up to 8193, found {samples}"
                ));
            }
        }
        if !(0.1..=100.).contains(&spacing) {
            return Err(format!("spacing must be 0.1 to 100 m, found {spacing}"));
        }
        if !heights.iter().all(|height| height.is_finite()) {
            return Err("heights must be finite".into());
        }
        Ok(Self {
            columns,
            rows,
            spacing,
            heights,
        })
    }

    pub fn columns(&self) -> u32 {
        self.columns
    }

    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// Length along X and Z in metres.
    pub fn size(&self) -> Vec2 {
        self.cells().as_vec2() * self.spacing
    }

    /// Patches along X and Z.
    pub fn patches(&self) -> UVec2 {
        self.cells() / PATCH
    }

    /// Side of a patch in metres.
    pub fn patch_size(&self) -> f32 {
        PATCH as f32 * self.spacing
    }

    fn cells(&self) -> UVec2 {
        UVec2::new(self.columns - 1, self.rows - 1)
    }

    /// Height of a grid point.
    pub fn sample(&self, x: u32, z: u32) -> f32 {
        self.heights[(z * self.columns + x) as usize]
    }

    /// The grid point at a position, which has to be one.
    pub fn grid(&self, at: Vec2) -> UVec2 {
        (at / self.spacing).round().as_uvec2()
    }

    fn point(&self, x: u32, z: u32) -> Vec3 {
        let at = UVec2::new(x, z).as_vec2() * self.spacing;
        Vec3::new(at.x, self.sample(x, z), at.y)
    }

    /// Up from the ground at a grid point, the same for every patch that shares it.
    fn normal(&self, x: u32, z: u32) -> Vec3 {
        let last = self.cells();
        let (west, east) = (x.saturating_sub(1), (x + 1).min(last.x));
        let (north, south) = (z.saturating_sub(1), (z + 1).min(last.y));
        let along = self.point(east, z) - self.point(west, z);
        let across = self.point(x, south) - self.point(x, north);
        across.cross(along).normalize()
    }

    /// Height of the collision surface, or nothing outside the map.
    pub fn height(&self, at: Vec2) -> Option<f32> {
        let size = self.size();
        if !(at.cmpge(Vec2::ZERO).all() && at.cmple(size).all()) {
            return None;
        }
        let grid = at / self.spacing;
        let cell = grid.as_uvec2().min(self.cells() - 1);
        let part = grid - cell.as_vec2();
        let corner = |x, z| self.sample(cell.x + x, cell.y + z);
        let (right, down) = (corner(1, 0), corner(0, 1));
        // The same diagonal as in `patch`.
        Some(if part.x + part.y <= 1. {
            let here = corner(0, 0);
            here + (right - here) * part.x + (down - here) * part.y
        } else {
            let far = corner(1, 1);
            far + (down - far) * (1. - part.x) + (right - far) * (1. - part.y)
        })
    }

    /// One patch with quads of `step` cells. Coarser edges skip points, so that they end in the
    /// same points as a coarser neighbour and leave no gap.
    pub fn patch(&self, patch: UVec2, step: u32, edges: Edges) -> Surface {
        assert!(step.is_power_of_two() && step <= PATCH);
        let side = PATCH / step;
        let first = patch * PATCH;
        let mut surface = Surface::default();
        for z in 0..=side {
            for x in 0..=side {
                let [x, z] = [first.x + x * step, first.y + z * step];
                surface.points.push(self.point(x, z));
                surface.normals.push(self.normal(x, z));
            }
        }
        // Away from the middle on every edge, or faces would fold over in the last corner.
        let snap = |at: u32, far: bool, edge: u32| {
            let every = edge.max(step) / step;
            let kept = if far { at.div_ceil(every) } else { at / every };
            kept * every
        };
        let index = |x: u32, z: u32| {
            let mut to = UVec2::new(x, z);
            if x == 0 || x == side {
                to.y = snap(z, x == side, edges[usize::from(x == side)]);
            }
            if z == 0 || z == side {
                to.x = snap(x, z == side, edges[2 + usize::from(z == side)]);
            }
            to.y * (side + 1) + to.x
        };
        for z in 0..side {
            for x in 0..side {
                let (right, down) = (index(x + 1, z), index(x, z + 1));
                let faces = [
                    [index(x, z), down, right],
                    [right, down, index(x + 1, z + 1)],
                ];
                let solid = |[a, b, c]: &[u32; 3]| a != b && b != c && c != a;
                surface.faces.extend(faces.into_iter().filter(solid));
            }
        }
        surface
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn hills() -> HeightMap {
        HeightMap::from_fn([97, 65], 0.5, |p| (p.x * 0.7).sin() * 3. + p.y * p.x * 0.02).unwrap()
    }

    #[test]
    fn a_file_gives_its_samples_and_broken_ones_are_named() {
        let dir = std::env::temp_dir().join(format!("height-map-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hill.ron");
        let text = path.to_str().unwrap();
        let header = "(columns: 33, rows: 65, spacing: 2.0, lowest: -10.0, highest: 30.0)";
        std::fs::write(&path, header).unwrap();
        assert!(HeightMap::load(text).unwrap_err().contains("hill.r16"));
        let samples: Vec<u16> = (0..33 * 65).map(|i| i * 30).collect();
        let mut bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        bytes[..2].fill(0xff);
        std::fs::write(dir.join("hill.r16"), &bytes).unwrap();
        let map = HeightMap::load(text).unwrap();
        assert_eq!(
            (map.size(), map.patches()),
            (Vec2::new(64., 128.), UVec2::new(1, 2))
        );
        assert_eq!(map.sample(0, 0), 30.);
        assert!((map.sample(3, 2) - (-10. + 40. * 69. * 30. / 65535.)).abs() < 1e-4);

        std::fs::write(dir.join("hill.r16"), &bytes[1..]).unwrap();
        let error = HeightMap::load(text).unwrap_err();
        assert!(
            error.contains("hill.ron") && error.contains("4290 bytes"),
            "{error}"
        );
        for (from, to) in [
            ("33", "34"),
            ("33", "0"),
            ("33", "4294967295"),
            ("2.0", "0.0"),
            ("2.0", "NaN"),
            ("30.0", "-10.0"),
            ("30.0", "inf"),
            ("rows", "lines"),
        ] {
            std::fs::write(&path, header.replace(from, to)).unwrap();
            assert!(HeightMap::load(text).is_err(), "{to}");
        }
        std::fs::remove_dir_all(dir).unwrap();
        assert!(HeightMap::from_fn([33, 33], 1., |_| f32::NAN).is_err());
    }

    #[test]
    fn height_follows_the_drawn_triangles() {
        let map = hills();
        for patch in [UVec2::ZERO, UVec2::new(2, 1)] {
            let surface = map.patch(patch, 1, [1; 4]);
            assert_eq!(surface.faces.len() as u32, PATCH * PATCH * 2);
            for face in &surface.faces {
                let [a, b, c] = face.map(|i| surface.points[i as usize]);
                assert!((b - a).cross(c - a).y > 0.);
                for part in [[0.2, 0.3, 0.5], [0.6, 0.3, 0.1], [0.01, 0.01, 0.98]] {
                    let at = a * part[0] + b * part[1] + c * part[2];
                    let found = map.height(at.xz()).unwrap();
                    assert!((found - at.y).abs() < 1e-3, "{at}: {found}");
                }
            }
        }
        let end = map.size();
        assert_eq!(map.height(end), Some(map.sample(96, 64)));
        for outside in [Vec2::new(-0.1, 1.), end + 0.1, Vec2::NAN] {
            assert_eq!(map.height(outside), None);
        }
    }

    /// Edges that only one triangle uses, by the positions of their ends.
    fn open_edges(parts: &[Surface]) -> Vec<[Vec3; 2]> {
        let mut open = HashMap::new();
        for part in parts {
            for face in &part.faces {
                for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                    let ends = [face[from], face[to]].map(|i| part.points[i as usize]);
                    let key = ends.map(|p| p.to_array().map(f32::to_bits));
                    if open.remove(&[key[1], key[0]]).is_none() {
                        assert!(open.insert(key, ends).is_none(), "two faces overlap");
                    }
                }
            }
        }
        open.into_values().collect()
    }

    #[test]
    fn levels_of_detail_meet_without_gaps() {
        let map = hills();
        let end = map.size();
        for steps in [
            [1, 2, 8, 32, 1, 4],
            [1, 1, 1, 1, 1, 1],
            [16, 1, 32, 2, 32, 1],
        ] {
            let step = |x: u32, z: u32| -> u32 { steps[(z * 3 + x) as usize] };
            let parts: Vec<_> = (0..2_u32)
                .flat_map(|z| (0..3_u32).map(move |x| (x, z)))
                .map(|(x, z)| {
                    let edges = [
                        step(x.saturating_sub(1), z),
                        step((x + 1).min(2), z),
                        step(x, z.saturating_sub(1)),
                        step(x, (z + 1).min(1)),
                    ];
                    map.patch(UVec2::new(x, z), step(x, z), edges)
                })
                .collect();
            // Every edge inside the map belongs to two triangles, so only the border is open.
            for ends in open_edges(&parts) {
                let border = |p: Vec3| p.x == 0. || p.z == 0. || p.x == end.x || p.z == end.y;
                assert!(ends.into_iter().all(border), "{steps:?}: {ends:?}");
            }
            for part in &parts {
                for face in &part.faces {
                    let [a, b, c] = face.map(|i| part.points[i as usize]);
                    assert!((b - a).cross(c - a).y > 0., "{steps:?}");
                }
            }
        }
        // Without the matching edges, the test above would fail.
        let apart = [
            map.patch(UVec2::ZERO, 1, [1; 4]),
            map.patch(UVec2::X, 4, [4; 4]),
        ];
        let inner = |ends: &[Vec3; 2]| ends.iter().all(|p| p.x == 16.);
        assert!(open_edges(&apart).iter().any(inner));
    }
}
