use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Jacket {
    #[default]
    Ember,
    Fjord,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Headwear {
    #[default]
    Helmet,
    Beanie,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Outfit {
    pub jacket: Jacket,
    pub headwear: Headwear,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct RemoteOutfit(pub Outfit);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garment {
    Jacket(Jacket),
    Headwear(Headwear),
}

impl Garment {
    pub const JACKETS: [Self; 2] = [Self::Jacket(Jacket::Ember), Self::Jacket(Jacket::Fjord)];
    pub const HEADWEAR: [Self; 2] = [
        Self::Headwear(Headwear::Helmet),
        Self::Headwear(Headwear::Beanie),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Jacket(Jacket::Ember) => "Ember shell",
            Self::Jacket(Jacket::Fjord) => "Fjord anorak",
            Self::Headwear(Headwear::Helmet) => "Ivory helmet",
            Self::Headwear(Headwear::Beanie) => "Knit beanie",
        }
    }

    pub fn select(self, outfit: Outfit) -> Outfit {
        match self {
            Self::Jacket(jacket) => Outfit { jacket, ..outfit },
            Self::Headwear(headwear) => Outfit { headwear, ..outfit },
        }
    }

    pub fn worn(self, outfit: Outfit) -> bool {
        self.select(outfit) == outfit
    }

    pub(super) fn from_node(name: &str) -> Option<Self> {
        match name {
            "Wardrobe_Jacket_Ember" => Some(Self::Jacket(Jacket::Ember)),
            "Wardrobe_Jacket_Fjord" => Some(Self::Jacket(Jacket::Fjord)),
            "Wardrobe_Headwear_Helmet" => Some(Self::Headwear(Headwear::Helmet)),
            "Wardrobe_Headwear_Beanie" => Some(Self::Headwear(Headwear::Beanie)),
            _ => None,
        }
    }
}
