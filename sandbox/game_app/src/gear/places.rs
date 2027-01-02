//! Places where a player on foot can do something with E or F.
use bevy::prelude::*;

pub const PILE: Vec3 = Vec3::new(1.5, 0., -5.);
pub const LOCKER: Vec3 = Vec3::new(5., 0., -4.);
pub const SERVICE_POINT: Vec3 = Vec3::new(-4., 0., -5.);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Wood,
    Chest,
    Service,
    Shop,
}
pub fn target(pos: Vec3) -> Option<Target> {
    if pos.distance(PILE) <= 2.35 {
        Some(Target::Wood)
    } else if pos.distance(LOCKER) <= 2.35 {
        Some(Target::Chest)
    } else if pos.distance(SERVICE_POINT) <= 2.35 {
        Some(Target::Service)
    } else if pos.xz().distance(crate::wilds::village::SHOP) <= 3. {
        Some(Target::Shop)
    } else {
        None
    }
}

/// The place a player can use. Nobody can while riding.
pub fn nearby(pose: &Transform, riding: bool) -> Option<Target> {
    if riding {
        None
    } else {
        target(pose.translation)
    }
}
