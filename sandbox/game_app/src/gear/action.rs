//! What a player asks the host to do, and its number on the wire. The low byte selects the
//! action, the next three carry a serial number and the high half counts requests.
use super::{
    fishing,
    items::{Item, Serial},
};
use bevy::prelude::Resource;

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
}
pub fn part(command: u64) -> Part {
    if (REEL..=PICKUP).contains(&(command as u8)) {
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
        ]);
        for (action, expected) in all {
            let command = action.request(u32::MAX);
            assert_eq!((command >> 32) as u32, u32::MAX);
            assert_eq!(part(command), expected);
        }
    }
}
