//! Stable garage IDs. The order here is also the workshop order.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(
    Component, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize,
)]
#[repr(u8)]
pub enum SledKind {
    #[default]
    Spitfire = 0,
    Saga = 1,
    Fjell = 2,
    Korp = 3,
}

impl SledKind {
    pub const ALL: [Self; 4] = [Self::Spitfire, Self::Saga, Self::Fjell, Self::Korp];

    pub fn asset(self) -> &'static str {
        match self {
            Self::Spitfire => "spitfire_340",
            Self::Saga => "saga_440",
            Self::Fjell => "fjell_600",
            Self::Korp => "korp_850",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Spitfire => "Spitfire 340",
            Self::Saga => "Saga 440",
            Self::Fjell => "Fjell 600",
            Self::Korp => "Korp 850",
        }
    }

    pub fn price(self) -> u32 {
        match self {
            Self::Spitfire => 0,
            Self::Saga => 5_000,
            Self::Fjell => 15_000,
            Self::Korp => 35_000,
        }
    }
}
