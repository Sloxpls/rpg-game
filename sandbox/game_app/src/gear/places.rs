//! Places where a player on foot can do something with E or F.
use crate::wilds::village::{self, Village};
use bevy::prelude::*;

pub const PILE: Vec3 = Vec3::new(1.5, 0., -5.);
pub const LOCKER: Vec3 = Vec3::new(5., 0., -4.);
pub const SERVICE_POINT: Vec3 = Vec3::new(-4., 0., -5.);

#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    Wood,
    Chest,
    Service,
    Workshop,
    Shop(Village),
}
/// Places at the camp where everyone starts.
pub fn camp(pos: Vec3) -> Option<Target> {
    if pos.distance(PILE) <= 2.35 {
        Some(Target::Wood)
    } else if pos.distance(LOCKER) <= 2.35 {
        Some(Target::Chest)
    } else if pos.distance(SERVICE_POINT) <= 2.35 {
        Some(Target::Service)
    } else {
        None
    }
}

/// The shop that a customer stands in.
pub fn shop(seed: u32, pos: Vec3) -> Option<Village> {
    let p = pos.xz();
    village::near(seed, p).filter(|village| village.shop().distance(p) <= 3.)
}

pub fn workshop(seed: u32, pos: Vec3) -> bool {
    pos.is_finite()
        && village::near(seed, pos.xz()).is_some_and(|v| v.workshop().distance(pos.xz()) <= 3.5)
}

/// The place a player can use in this world. Nobody can while riding.
pub fn nearby(seed: u32, pose: &Transform, riding: bool) -> Option<Target> {
    if riding {
        None
    } else {
        let pos = pose.translation;
        camp(pos)
            .or_else(|| workshop(seed, pos).then_some(Target::Workshop))
            .or_else(|| shop(seed, pos).map(Target::Shop))
    }
}
