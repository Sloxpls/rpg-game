//! Winter Valley plugins shared by the desktop app and its test compositions.
pub mod avatar;
pub mod controls;
mod riding;
pub use riding::{MountedSpawnPlugin, sled_clearance};
