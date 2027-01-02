//! Data shared by independent plugins. Behavior and device or engine adapters live with their owners.

mod content;
pub mod grid;
pub mod object;
pub mod terrain;
use bevy::prelude::*;
pub use content::{read_ron, valid_id};

/// Full extents in metres, shared by collision and presentation.
#[derive(Component)]
pub struct BoxSize(pub Vec3);

#[derive(Component, serde::Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BodyKind {
    Static,
    Dynamic,
}

#[derive(Component)]
pub struct SurfaceMaterial(pub String);

/// A surface eligible for spawning walking actors.
#[derive(Component)]
pub struct Walkable;

#[derive(Component)]
pub struct Player;

/// A transform supplied by an external system, so the local controller skips this actor.
#[derive(Component)]
pub struct ExternalMotion;

/// An actor that sits on something else. The carrier sets its transform, so the local controller
/// skips it while its controls are still read here.
#[derive(Component)]
pub struct Carried;

#[derive(Component)]
pub struct MainCamera;

/// Vertical angle in radians. Horizontal coverage follows the viewport aspect ratio.
#[derive(Resource)]
pub struct VerticalFov(pub f32);

/// One local control sample, replaced every frame. Positive axes mean right and back.
/// Orbit is a relative look impulse (right, down), never an absolute camera angle.
#[derive(Resource, Default, Clone, Copy)]
pub struct Actions {
    /// Camera-relative movement, e.g. a gamepad stick.
    pub movement: Vec2,
    /// Signed travel relative to the character (positive forward), and sideways (positive right).
    /// What carries a player or a game without strafing can steer with `turn` instead.
    pub drive: f32,
    pub turn: f32,
    pub sprint: bool,
    pub slow: bool,
    pub jump: bool,
    pub crouch: bool,
    pub orbit_held: bool,
    pub orbit: Vec2,
    /// Relative wheel steps. Positive moves the camera closer.
    pub zoom: f32,
    /// One pulse per request to advance the chase camera preset.
    pub next_camera_preset: bool,
}

/// PreUpdate producers run in this set. Consumers can run after it without importing the device plugin.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadActions;

/// Interfaces take the input meant for them here, after `ReadActions` and before the camera.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClaimActions;

/// Camera-relative steering reference. Stable while holding a direction during auto-follow.
#[derive(Resource, Default)]
pub struct ViewYaw(pub f32);

/// This frame's horizontal orbit impulse in radians, independent of automatic follow.
#[derive(Resource, Default)]
pub struct ManualYawDelta(pub f32);

/// The optional physics adapter consumes a requested XZ displacement in metres.
#[derive(Component, Default)]
pub struct MotionRequest {
    pub displacement: Vec2,
    pub jump_speed: f32,
    pub crouch: bool,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locomotion {
    #[default]
    Idle,
    Walking,
    Running,
    Jumping,
    Falling,
    Landing,
    Crouching,
}

#[derive(Component, Default)]
pub struct GroundContact {
    pub normal: Option<Vec3>,
    pub crouched: bool,
    pub ceiling: bool,
    pub state: Locomotion,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpawnPlayer;
/// Apply consumer-owned components before physics attachment and first-frame steering.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PreparePlayer;
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SteerPlayer;
