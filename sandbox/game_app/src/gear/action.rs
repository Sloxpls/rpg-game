//! What a player asks the host to do, and its number on the wire. The low byte selects the
//! action, the next three carry a serial number and the high half counts requests.
use super::{
    fishing,
    items::{Item, Serial},
};
use bevy::prelude::Resource;
use game_app::avatar::{Boots, Gloves, Headwear, Jacket, Outfit, Pants};

#[derive(Clone, Copy)]
pub enum Action {
    Gather,
    Move(Serial, u8, bool),
    Store(Serial),
    Take(Serial),
    Fish(fishing::Input),
    /// Refuel and repair at the camp.
    Service,
    Workshop,
    SelectSled(game_app::SledKind),
    #[cfg(feature = "debug-tools")]
    Trial(Option<game_app::SledKind>),
    #[cfg(feature = "debug-tools")]
    RepairMounted(u8),
    #[cfg(feature = "debug-tools")]
    RefuelMounted(u8),
    /// Use a carried item on the nearest machine.
    Use(Serial),
    Buy(Item),
    Sell(Serial),
    Hold(Serial),
    Release(Serial),
    Reel,
    Whack,
    Keep,
    DropFish(Serial),
    Pickup(Serial),
    /// Sell every fish in the backpack.
    SellAll,
    Wear(Outfit),
    /// Ask the people of a village for news.
    Ask,
}
/// Low command bytes after the 144 that move items.
pub const SERVICE: u8 = 152;
pub const USE: u8 = 153;
pub const BUY: u8 = 154;
pub const SELL: u8 = 155;
pub const SELL_ALL: u8 = 156;
pub const HOLD: u8 = 157;
pub const RELEASE: u8 = 158;
pub const REEL: u8 = 159;
pub const WHACK: u8 = 160;
pub const KEEP: u8 = 161;
pub const DROP_FISH: u8 = 162;
pub const PICKUP: u8 = 163;
pub const WORKSHOP: u8 = 164;
pub const SELECT_SLED: u8 = 165;
pub const TRIAL: u8 = 166;
pub const REPAIR_MOUNTED: u8 = 167;
pub const REFUEL_MOUNTED: u8 = 168;
const WEAR: u8 = 169;
const ASK: u8 = 170;

pub(super) fn requested_outfit(command: u64) -> Option<Outfit> {
    let [WEAR, jacket, headwear, extras @ 0..=7] = (command as u32).to_le_bytes() else {
        return None;
    };
    Some(Outfit {
        pants: if extras & 1 == 0 {
            Pants::Slate
        } else {
            Pants::Moss
        },
        gloves: if extras & 2 == 0 {
            Gloves::Leather
        } else {
            Gloves::Ochre
        },
        boots: if extras & 4 == 0 {
            Boots::Snow
        } else {
            Boots::Ivory
        },
        jacket: match jacket {
            0 => Jacket::Ember,
            1 => Jacket::Fjord,
            _ => return None,
        },
        headwear: match headwear {
            0 => Headwear::Helmet,
            1 => Headwear::Beanie,
            2 => Headwear::Trapper,
            _ => return None,
        },
    })
}

pub fn mounted_service(op: u8) -> bool {
    matches!(op, REPAIR_MOUNTED | REFUEL_MOUNTED)
}

impl Action {
    pub fn request(self, seq: u32) -> u64 {
        let op = match self {
            Self::Fish(input) => input as u64,
            Self::Gather => 1,
            Self::Workshop => WORKSHOP.into(),
            Self::SelectSled(kind) => u64::from(SELECT_SLED) | ((kind as u64) << 8),
            #[cfg(feature = "debug-tools")]
            Self::Trial(kind) => {
                u64::from(TRIAL) | (u64::from(kind.map_or(u8::MAX, |kind| kind as u8)) << 8)
            }
            #[cfg(feature = "debug-tools")]
            Self::RepairMounted(id) => u64::from(REPAIR_MOUNTED) | (u64::from(id) << 8),
            #[cfg(feature = "debug-tools")]
            Self::RefuelMounted(id) => u64::from(REFUEL_MOUNTED) | (u64::from(id) << 8),
            Self::Service => u64::from(SERVICE),
            Self::Use(id) => u64::from(USE) | (u64::from(id) << 8),
            Self::Buy(kind) => u64::from(BUY) | (u64::from(kind) << 8),
            Self::Sell(id) => u64::from(SELL) | (u64::from(id) << 8),
            Self::Hold(id) => u64::from(HOLD) | (u64::from(id) << 8),
            Self::Release(id) => u64::from(RELEASE) | (u64::from(id) << 8),
            Self::Reel => REEL.into(),
            Self::Whack => WHACK.into(),
            Self::Keep => KEEP.into(),
            Self::DropFish(id) => u64::from(DROP_FISH) | (u64::from(id) << 8),
            Self::Pickup(id) => u64::from(PICKUP) | (u64::from(id) << 8),
            Self::SellAll => u64::from(SELL_ALL),
            Self::Ask => ASK.into(),
            Self::Wear(outfit) => u64::from(u32::from_le_bytes([
                WEAR,
                u8::from(outfit.jacket == Jacket::Fjord),
                match outfit.headwear {
                    Headwear::Helmet => 0,
                    Headwear::Beanie => 1,
                    Headwear::Trapper => 2,
                },
                u8::from(outfit.pants == Pants::Moss)
                    | (u8::from(outfit.gloves == Gloves::Ochre) << 1)
                    | (u8::from(outfit.boots == Boots::Ivory) << 2),
            ])),
            Self::Move(id, to, chest) => {
                (u64::from(id) << 8) | (8 + u64::from(to) + if chest { 72 } else { 0 })
            }
            Self::Store(id) => 2 | (u64::from(id) << 8),
            Self::Take(id) => 3 | (u64::from(id) << 8),
        };
        (u64::from(seq) << 32) | op
    }
}

/// The module that decides about a command.
#[derive(Debug, PartialEq)]
pub enum Part {
    Camp,
    Fishing,
    Catch,
    Upkeep,
    Dealer,
    Shop,
    Wardrobe,
    Rumour,
}
pub fn part(command: u64) -> Part {
    if command as u8 == WEAR {
        Part::Wardrobe
    } else if command as u8 == ASK {
        Part::Rumour
    } else if (REEL..=PICKUP).contains(&(command as u8)) {
        Part::Catch
    } else if matches!(command as u8, SELECT_SLED | TRIAL) {
        Part::Dealer
    } else if matches!(command as u8, SERVICE | USE | WORKSHOP) || mounted_service(command as u8) {
        Part::Upkeep
    } else if (BUY..=SELL_ALL).contains(&(command as u8)) {
        Part::Shop
    } else if (4..=7).contains(&(command as u32)) {
        Part::Fishing
    } else {
        Part::Camp
    }
}

/// Whether wear has to reach the host first, because the command changes the machine or its
/// condition. Otherwise damage from just before a repair would arrive after it.
pub fn needs_wear(command: u64) -> bool {
    matches!(part(command), Part::Dealer | Part::Upkeep)
}

/// The local player's pending action, kept until the host acknowledges it.
#[derive(Resource, Default)]
pub struct Request {
    pub command: u64,
    pub sent: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_reaches_its_module() {
        use fishing::Input::*;
        let last = crate::gear::items::MAX_SERIAL;
        let all = [Drill, Lower, Jig, Strike].map(|input| (Action::Fish(input), Part::Fishing));
        let all = all.into_iter().chain([
            (Action::Gather, Part::Camp),
            (Action::Store(last), Part::Camp),
            (Action::Take(last), Part::Camp),
            (Action::Move(last, 0, false), Part::Camp),
            (Action::Move(last, 71, true), Part::Camp),
            (Action::Service, Part::Upkeep),
            (Action::Workshop, Part::Upkeep),
            (Action::SelectSled(game_app::SledKind::Korp), Part::Dealer),
            #[cfg(feature = "debug-tools")]
            (Action::Trial(None), Part::Dealer),
            #[cfg(feature = "debug-tools")]
            (Action::RepairMounted(1), Part::Upkeep),
            #[cfg(feature = "debug-tools")]
            (Action::RefuelMounted(1), Part::Upkeep),
            (Action::Use(last), Part::Upkeep),
            (Action::Buy(Item::MAX), Part::Shop),
            (Action::Sell(last), Part::Shop),
            (Action::Hold(last), Part::Camp),
            (Action::Release(last), Part::Camp),
            (Action::Reel, Part::Catch),
            (Action::Whack, Part::Catch),
            (Action::Keep, Part::Catch),
            (Action::DropFish(last), Part::Catch),
            (Action::Pickup(last), Part::Catch),
            (Action::SellAll, Part::Shop),
            (Action::Ask, Part::Rumour),
            (Action::Wear(Outfit::default()), Part::Wardrobe),
        ]);
        for (action, expected) in all {
            let command = action.request(u32::MAX);
            assert_eq!((command >> 32) as u32, u32::MAX);
            assert_eq!(part(command), expected);
        }
    }

    #[test]
    fn wardrobe_request_preserves_all_slots_and_rejects_unknown_garments() {
        for jacket in [Jacket::Ember, Jacket::Fjord] {
            for headwear in [Headwear::Helmet, Headwear::Beanie, Headwear::Trapper] {
                for pants in [Pants::Slate, Pants::Moss] {
                    for gloves in [Gloves::Leather, Gloves::Ochre] {
                        for boots in [Boots::Snow, Boots::Ivory] {
                            let outfit = Outfit {
                                jacket,
                                headwear,
                                pants,
                                gloves,
                                boots,
                            };
                            let request = Action::Wear(outfit).request(10);
                            assert_eq!(requested_outfit(request), Some(outfit));
                            assert!(requested_outfit(request | (2 << 8)).is_none());
                            assert!(requested_outfit(request | (3 << 16)).is_none());
                            assert!(requested_outfit(request | (8 << 24)).is_none());
                        }
                    }
                }
            }
        }
    }
}
