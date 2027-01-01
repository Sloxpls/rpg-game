//! Winter Valley plugins shared by the desktop app and its test compositions.
pub mod actors;
pub mod avatar;
pub mod controls;
#[cfg(feature = "debug-tools")]
pub mod debug_input;
mod riding;
pub use riding::RidingPlugin;
mod snowmobile_audio;
pub use snowmobile_audio::{AudioSettings, SnowmobileAudioPlugin};
