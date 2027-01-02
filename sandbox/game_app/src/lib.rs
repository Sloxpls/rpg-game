//! Winter Valley plugins shared by the desktop app and its test compositions.
pub mod actors;
pub mod avatar;
pub mod controls;
#[cfg(feature = "debug-tools")]
pub mod debug_input;
pub mod preferences;
mod riding;
mod sled_kind;
pub use riding::RidingPlugin;
pub use sled_kind::SledKind;
mod sound;
pub use sound::Sound;
mod snowmobile_audio;
pub use snowmobile_audio::{AudioSettings, SnowmobileAudioPlugin};
