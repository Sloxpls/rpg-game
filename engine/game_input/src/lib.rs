//! Utilities for desktop action providers and optional debug routing.
use bevy::prelude::*;

#[cfg(feature = "debug-tools")]
pub mod debug;

/// Desktop action providers publish their sample here before debug routing.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SampleDesktopActions;

/// Apply a radial dead zone and convert stick Y to forward-negative movement.
pub fn stick_movement(stick: Vec2, dead_zone: f32) -> Vec2 {
    if !stick.is_finite() {
        return Vec2::ZERO;
    }
    let amount = ((stick.length() - dead_zone) / (1. - dead_zone)).clamp(0., 1.);
    Vec2::new(stick.x, -stick.y).normalize_or_zero() * amount
}
