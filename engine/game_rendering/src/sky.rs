//! Inward-facing sky geometry. The game selects the radius, shader and lighting.
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};
use std::f32::consts::{PI, TAU};

/// Build an inward-facing sphere for a camera-relative sky.
pub fn sky_dome(radius: f32) -> Mesh {
    const COLUMNS: u32 = 48;
    const ROWS: u32 = 24;
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for row in 0..=ROWS {
        let v = row as f32 / ROWS as f32;
        let (rise, span) = ((v - 0.5) * PI).sin_cos();
        for column in 0..=COLUMNS {
            let u = column as f32 / COLUMNS as f32;
            let (s, c) = (u * TAU).sin_cos();
            points.push([c * span * radius, rise * radius, s * span * radius]);
            if row < ROWS && column < COLUMNS {
                let a = row * (COLUMNS + 1) + column;
                let b = a + COLUMNS + 1;
                faces.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; points.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_indices(Indices::U32(faces))
}

#[test]
fn dome_uses_the_requested_radius_and_complete_triangles() {
    let mesh = sky_dome(25.);
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("missing positions")
    };
    assert_eq!(points.len(), 49 * 25);
    assert!(
        points
            .iter()
            .all(|p| (Vec3::from_array(*p).length() - 25.).abs() < 1e-4)
    );
    let faces = mesh.indices().unwrap();
    assert_eq!(faces.len(), 48 * 24 * 6);
    assert!(faces.iter().all(|i| i < points.len()));
}
