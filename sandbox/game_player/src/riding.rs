use bevy::prelude::*;
use game_core::GroundContact;

use super::Steering;

/// The local sample for mounting, gear selection and braking.
#[derive(Resource, Clone, Copy, Default)]
pub struct RideActions {
    pub toggle_ride: bool,
    pub brake: bool,
    pub reverse: bool,
}

/// A parked machine keeps its world pose while the rider walks away.
#[derive(Component, Default)]
pub struct Snowmobile {
    pub parked: Option<Transform>,
    /// Signed front ski angle in radians, positive to the right.
    pub ski_angle: f32,
    pub reverse: bool,
    pub(super) shift_hold: f32,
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
    sled.ski_angle = 0.;
    sled.reverse = false;
    sled.shift_hold = 0.;
    step_off
}
