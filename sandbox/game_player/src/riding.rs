use bevy::prelude::*;
use game_core::{Actions, GroundContact};

use super::Steering;

/// The local sample for mounting and braking.
#[derive(Resource, Clone, Copy, Default)]
pub struct RideActions {
    pub toggle_ride: bool,
    pub brake: bool,
}

/// A parked machine keeps its world pose while the rider walks away.
#[derive(Component, Default)]
pub struct Snowmobile {
    pub parked: Option<Transform>,
}

pub(super) fn toggle_mount(
    sled: &mut Snowmobile,
    pose: &Transform,
    contact: Option<&GroundContact>,
    steering: &mut Steering,
) -> Vec2 {
    let step_off = match sled.parked {
        Some(parked) if parked.translation.distance(pose.translation) > 2. => return Vec2::ZERO,
        Some(_) => {
            sled.parked = None;
            Vec2::ZERO
        }
        None => {
            let normal = contact.and_then(|c| c.normal).unwrap_or(Vec3::Y);
            sled.parked =
                Some(pose.with_rotation(Quat::from_rotation_arc(Vec3::Y, normal) * pose.rotation));
            (pose.rotation * Vec3::X).xz() * 1.1
        }
    };
    steering.velocity = Vec2::ZERO;
    step_off
}

pub(super) fn drive(
    pose: &mut Transform,
    steering: &mut Steering,
    actions: Actions,
    input: Vec2,
    mouse: f32,
    dt: f32,
    brake: bool,
) -> (Vec3, f32, f32) {
    let throttle = actions.drive - input.y;
    let turn = (actions.turn + input.x).clamp(-1., 1.);
    pose.rotation = (Quat::from_rotation_y(mouse - turn * 1.85 * dt) * pose.rotation).normalize();
    steering.facing = pose.rotation;
    let direction = pose.rotation * Vec3::NEG_Z * throttle.clamp(-1., 1.);
    let (speed, response) = if brake {
        (0., 0.09)
    } else {
        let speed = if throttle < 0. { 6. } else { 16. };
        let response = if direction == Vec3::ZERO { 0.7 } else { 0.38 };
        (speed, response)
    };
    (direction, speed, response)
}
