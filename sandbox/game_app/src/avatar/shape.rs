//! A box with soft edges, the building block of riders and machines.
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

/// `round` is the edge radius in metres, limited to half the shortest side.
pub(super) fn soft_box(size: Vec3, round: f32) -> Mesh {
    let half = size / 2.;
    let round = round.min(half.min_element());
    let inner = half - Vec3::splat(round);
    let (mut points, mut normals, mut faces) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    for axis in 0..3 {
        for side in [-1., 1.] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let first = points.len() as u32;
            // Two steps around each edge and one flat span between them.
            let lines = |k: usize| {
                let (h, i) = (half[k], inner[k]);
                let bevel = i + round * 0.414;
                [-h, -bevel, -i, i, bevel, h]
            };
            for b in lines(v) {
                for a in lines(u) {
                    let mut p = Vec3::ZERO;
                    p[axis] = side * half[axis];
                    p[u] = a;
                    p[v] = b;
                    let core = p.clamp(-inner, inner);
                    let normal = (p - core).normalize_or(Vec3::AXES[axis] * side);
                    points.push((core + normal * round).to_array());
                    normals.push(normal.to_array());
                }
            }
            for row in 0..5 {
                for column in 0..5 {
                    let a = first + row * 6 + column;
                    let [b, c, d] = [a + 1, a + 6, a + 7];
                    faces.extend(if side > 0. {
                        [a, b, d, a, d, c]
                    } else {
                        [a, d, b, a, c, d]
                    });
                }
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(faces))
}

#[test]
fn soft_boxes_keep_their_size_and_face_outwards() {
    for (size, round) in [
        (Vec3::new(0.5, 0.6, 0.3), 0.1),
        (Vec3::new(0.16, 0.08, 1.4), 9.),
    ] {
        let mesh = soft_box(size, round);
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let most = points
            .iter()
            .map(|p| Vec3::from(*p))
            .fold(Vec3::ZERO, Vec3::max);
        assert!(most.distance(size / 2.) < 1e-5);
        let Some(Indices::U32(faces)) = mesh.indices() else {
            panic!();
        };
        for face in faces.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(points[face[i] as usize]));
            assert!((b - a).cross(c - a).dot(a + b + c) >= -1e-9);
        }
    }
}
