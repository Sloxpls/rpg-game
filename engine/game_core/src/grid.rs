//! Square world chunks shared by streaming, collision and map queries.
use bevy::prelude::*;

/// Grid in the horizontal XZ plane with integer side lengths in metres.
#[derive(Clone, Copy)]
pub struct ChunkGrid(i32);

impl ChunkGrid {
    pub const fn new(side: i32) -> Self {
        assert!(side > 0, "chunk size must be positive");
        Self(side)
    }

    pub fn sector(self, pos: Vec2) -> IVec2 {
        (pos / self.0 as f32).floor().as_ivec2()
    }

    pub fn origin(self, key: IVec2) -> Transform {
        Transform::from_xyz((key.x * self.0) as f32, 0., (key.y * self.0) as f32)
    }
}

/// Inclusive neighborhood, in row order for deterministic streaming.
pub fn square(center: IVec2, r: i32) -> impl Iterator<Item = IVec2> {
    (-r..=r).flat_map(move |z| (-r..=r).map(move |x| center + IVec2::new(x, z)))
}

#[test]
fn negative_cells_and_row_order() {
    let grid = ChunkGrid::new(8);
    let key = grid.sector(Vec2::new(-0.1, -8.));
    assert_eq!(key, IVec2::NEG_ONE);
    assert_eq!(grid.origin(key).translation, Vec3::new(-8., 0., -8.));
    let cells: Vec<_> = square(key, 1).collect();
    assert_eq!(cells.len(), 9);
    assert_eq!(cells[0], IVec2::splat(-2));
    assert_eq!(cells[1], IVec2::new(-1, -2));
    assert_eq!(cells[8], IVec2::ZERO);
}
