use super::*;
use bevy::ecs::system::SystemParam;

/// Nearest solid hit. Distance is measured along the cast in metres.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub entity: Entity,
    pub distance: f32,
}

#[derive(SystemParam)]
pub struct SceneQuery<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
}

impl SceneQuery<'_, '_> {
    pub fn ray(&self, origin: Vec3, direction: Dir3, length: f32) -> Option<Hit> {
        if !origin.is_finite() || !length.is_finite() || length <= 0. {
            return None;
        }
        self.spatial
            .cast_ray(
                origin,
                direction,
                length,
                true,
                &SpatialQueryFilter::from_mask([Layer::World, Layer::Prop]),
            )
            .map(|hit| Hit {
                entity: hit.entity,
                distance: hit.distance,
            })
    }
    pub fn sphere(&self, origin: Vec3, direction: Dir3, length: f32, radius: f32) -> Option<Hit> {
        if !origin.is_finite()
            || !length.is_finite()
            || length <= 0.
            || !radius.is_finite()
            || radius <= 0.
        {
            return None;
        }
        self.spatial
            .cast_shape(
                &Collider::sphere(radius),
                origin,
                Quat::IDENTITY,
                direction,
                &ShapeCastConfig {
                    max_distance: length,
                    ..default()
                },
                &SpatialQueryFilter::from_mask([Layer::World, Layer::Prop]),
            )
            .map(|hit| Hit {
                entity: hit.entity,
                distance: hit.distance,
            })
    }
}
