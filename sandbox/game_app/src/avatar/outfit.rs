use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pants {
    #[default]
    Slate,
    Moss,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gloves {
    #[default]
    Leather,
    Ochre,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Boots {
    #[default]
    Snow,
    Ivory,
}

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
    Trapper,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Outfit {
    pub pants: Pants,
    pub gloves: Gloves,
    pub boots: Boots,
    pub jacket: Jacket,
    pub headwear: Headwear,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct RemoteOutfit(pub Outfit);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garment {
    Pants(Pants),
    Gloves(Gloves),
    Boots(Boots),
    Jacket(Jacket),
    Headwear(Headwear),
}

impl Garment {
    pub const PANTS: [Self; 2] = [Self::Pants(Pants::Slate), Self::Pants(Pants::Moss)];
    pub const GLOVES: [Self; 2] = [Self::Gloves(Gloves::Leather), Self::Gloves(Gloves::Ochre)];
    pub const BOOTS: [Self; 2] = [Self::Boots(Boots::Snow), Self::Boots(Boots::Ivory)];
    pub const JACKETS: [Self; 2] = [Self::Jacket(Jacket::Ember), Self::Jacket(Jacket::Fjord)];
    pub const HEADWEAR: [Self; 3] = [
        Self::Headwear(Headwear::Helmet),
        Self::Headwear(Headwear::Beanie),
        Self::Headwear(Headwear::Trapper),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pants(Pants::Slate) => "Slate bib",
            Self::Pants(Pants::Moss) => "Moss bib",
            Self::Gloves(Gloves::Leather) => "Leather",
            Self::Gloves(Gloves::Ochre) => "Ochre",
            Self::Boots(Boots::Snow) => "Snow boots",
            Self::Boots(Boots::Ivory) => "Ivory boots",
            Self::Jacket(Jacket::Ember) => "Ember shell",
            Self::Jacket(Jacket::Fjord) => "Fjord anorak",
            Self::Headwear(Headwear::Helmet) => "Helmet",
            Self::Headwear(Headwear::Beanie) => "Beanie",
            Self::Headwear(Headwear::Trapper) => "Trapper",
        }
    }

    pub fn select(self, outfit: Outfit) -> Outfit {
        match self {
            Self::Pants(pants) => Outfit { pants, ..outfit },
            Self::Gloves(gloves) => Outfit { gloves, ..outfit },
            Self::Boots(boots) => Outfit { boots, ..outfit },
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
            "Wardrobe_Pants_Slate" => Some(Self::Pants(Pants::Slate)),
            "Wardrobe_Pants_Moss" => Some(Self::Pants(Pants::Moss)),
            "Wardrobe_Gloves_Leather" => Some(Self::Gloves(Gloves::Leather)),
            "Wardrobe_Gloves_Ochre" => Some(Self::Gloves(Gloves::Ochre)),
            "Wardrobe_Boots_Snow" => Some(Self::Boots(Boots::Snow)),
            "Wardrobe_Boots_Ivory" => Some(Self::Boots(Boots::Ivory)),
            "Wardrobe_Headwear_Trapper" => Some(Self::Headwear(Headwear::Trapper)),
            _ => None,
        }
    }
}

#[test]
fn wardrobe_preferences_from_two_slots_keep_the_original_clothes() {
    let saved: Outfit = ron::from_str("(jacket:Fjord,headwear:Beanie)").unwrap();
    assert_eq!(
        saved,
        Outfit {
            jacket: Jacket::Fjord,
            headwear: Headwear::Beanie,
            pants: Pants::Slate,
            gloves: Gloves::Leather,
            boots: Boots::Snow
        }
    );
}
