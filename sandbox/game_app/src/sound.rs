//! Every sound of the game by name. Code asks for a sound, and only this file knows its path.
use bevy::{audio::AudioSource, prelude::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    MenuTheme,
    EngineStart,
    EngineIdle,
    EngineMid,
    /// Two recordings of full throttle that take turns.
    EngineFull1,
    EngineFull2,
}

impl Sound {
    pub const ALL: [Self; 6] = [
        Self::MenuTheme,
        Self::EngineStart,
        Self::EngineIdle,
        Self::EngineMid,
        Self::EngineFull1,
        Self::EngineFull2,
    ];

    /// The file under `assets/`.
    pub fn path(self) -> &'static str {
        match self {
            Self::MenuTheme => "audio/music/menu_theme.wav",
            Self::EngineStart => "audio/spitfire_tuned/spitfire_start.wav",
            Self::EngineIdle => "audio/spitfire_tuned/spitfire_idle.wav",
            Self::EngineMid => "audio/spitfire_tuned/spitfire_mid.wav",
            Self::EngineFull1 => "audio/spitfire_tuned/spitfire_full_1.wav",
            Self::EngineFull2 => "audio/spitfire_tuned/spitfire_full_2.wav",
        }
    }

    pub fn load(self, server: &AssetServer) -> Handle<AudioSource> {
        server.load(self.path())
    }
}
