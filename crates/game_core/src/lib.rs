//! Data shared by independent plugins. Behavior and device or engine adapters live with their owners.

mod content;
use bevy::prelude::*;
pub use content::{read_ron, valid_id};

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Phase {
    #[default]
    Loading,
    Menu,
    Sandbox,
}

/// Full extents in metres, shared by collision and presentation.
#[derive(Component)]
pub struct BoxSize(pub Vec3);

#[derive(Component, PartialEq, Eq, Debug)]
pub enum BodyKind {
    Static,
    Dynamic,
}

#[derive(Component)]
pub struct SurfaceMaterial(pub String);

/// The single flat surface on which the sandbox controller can spawn.
#[derive(Component)]
pub struct Walkable;

#[derive(Component)]
pub struct Player;

/// Other participants have avatars but never own this desktop's camera.
#[derive(Component)]
pub struct RemotePlayer;

/// Pose-only participant. The host, not local physics, controls its transform.
#[derive(Component)]
pub struct Replica;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct SessionPlayer(pub u64);

/// Present only during a network game. Singleplayer retains its original lifecycle.
#[derive(Resource)]
pub struct NetworkPlay {
    pub local_id: u64,
    pub authoritative: bool,
}

/// Authenticated input for one simulated guest. The app supplies it before steering.
#[derive(Component, Default)]
pub struct RemoteControl {
    pub actions: Actions,
    pub yaw: f32,
    pub manual_yaw: f32,
}

/// A parked machine keeps its world pose while the rider walks away.
#[derive(Component, Default)]
pub struct Snowmobile {
    pub parked: Option<Transform>,
}

#[derive(Component)]
pub struct SnowmobileStart;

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
    /// Signed character-relative travel (positive forward) and yaw (positive right).
    pub drive: f32,
    pub turn: f32,
    pub sprint: bool,
    pub slow: bool,
    pub jump: bool,
    pub toggle_ride: bool,
    pub brake: bool,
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
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SteerPlayer;
