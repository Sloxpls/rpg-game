//! A shop with fixed prices. The host owns every purse and decides every trade.
use super::{action::*, camp, items::*, places::*, world::*};
use bevy::prelude::*;

/// Kronor that fit in a purse.
pub const PURSE: u32 = 1_000_000;

impl Catalog {
    /// What the shop pays for a fish. It buys nothing else.
    pub fn worth(&self, unit: Instance) -> Option<u32> {
        let fish = self.0.get(&unit.kind)?.fish.as_ref()?;
        let kronor = u64::from(unit.grams) * u64::from(fish.sell) / 1000;
        Some(u32::try_from(kronor).unwrap_or(PURSE).clamp(1, PURSE))
    }

    pub fn price(&self, kind: Item) -> Option<u32> {
        self.0.get(&kind)?.buy
    }

    /// What all fish in a bag are worth.
    pub fn catch(&self, bag: &Bag) -> u32 {
        bag.0.values().filter_map(|&unit| self.worth(unit)).sum()
    }
}

impl WorldState {
    /// Only call on the host with an authenticated player's simulated position.
    pub(super) fn trade(&mut self, defs: &Catalog, player: u64, at: Vec3, request: u64) -> bool {
        let Some(m) = self.members.get_mut(&player) else {
            return false;
        };
        if !m.accept(request) {
            return false;
        }
        if target(at) != Some(Target::Shop) {
            return false;
        }
        let id = (request as u32) >> 8;
        m.success = match request as u8 {
            BUY => {
                let kind = Item::try_from(id).unwrap_or(0);
                let Some(price) = defs.price(kind).filter(|price| *price <= m.money) else {
                    return false;
                };
                let unit = Instance::new(kind, defs.0[&kind].grams);
                let fits = m.pack.insert(defs, PACK, self.next, unit);
                if fits {
                    self.next += 1;
                    m.money -= price;
                }
                fits
            }
            SELL => {
                let worth = m.pack.0.get(&id).and_then(|&unit| defs.worth(unit));
                if let Some(worth) = worth {
                    m.pack.0.remove(&id);
                    m.money = (m.money + worth).min(PURSE);
                }
                worth.is_some()
            }
            SELL_ALL => {
                let worth = defs.catch(&m.pack);
                m.pack.0.retain(|_, unit| defs.worth(*unit).is_none());
                m.money = (m.money + worth).min(PURSE);
                worth > 0
            }
            _ => false,
        };
        m.check_hand();
        m.success
    }
}

/// Tell the player what came of a trade.
pub(super) fn reply(defs: &Catalog, m: &Member, op: u32) -> String {
    let buy = op as u8 == BUY;
    match m.success {
        true if buy => "Bought".into(),
        true => "Sold".into(),
        false if buy => Item::try_from(op >> 8)
            .ok()
            .and_then(|kind| Some((kind, defs.0.get(&kind)?.grams)))
            .and_then(|(kind, grams)| m.pack.refusal(defs, PACK, kind, grams))
            .unwrap_or_else(|| camp::OUT_OF_REACH.into()),
        false => "The shop did not buy that".into(),
    }
}

/// The counter works like the supply cache, but moving an item across is a trade.
pub(super) fn gesture(
    defs: &Catalog,
    m: &Member,
    action: Action,
) -> Result<Option<Action>, String> {
    let action = match action {
        Action::Store(id) => Action::Sell(id),
        Action::Move(id, to, false) if to >= SLOTS => Action::Sell(id),
        Action::Take(id) => Action::Buy(id as Item),
        Action::Move(id, to, true) if to < SLOTS => Action::Buy(id as Item),
        // Goods stay where they are on the shelf.
        Action::Move(_, _, true) => return Ok(None),
        other => other,
    };
    match action {
        Action::Buy(kind) => {
            let price = defs.price(kind).ok_or("Not for sale")?;
            if m.money < price {
                return Err(format!("You need {} kr more", price - m.money));
            }
        }
        Action::Sell(id) if m.pack.0.get(&id).and_then(|&u| defs.worth(u)).is_none() => {
            return Err("The shop only buys fish".into());
        }
        Action::SellAll if defs.catch(&m.pack) == 0 => return Err("No fish to sell".into()),
        _ => {}
    }
    Ok(Some(action))
}

#[cfg(test)]
mod tests {
    use super::*;
    const AT: Vec3 = Vec3::new(
        crate::wilds::village::SHOP.x,
        7.,
        crate::wilds::village::SHOP.y,
    );

    fn setup() -> (Catalog, WorldState) {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut world = WorldState::fresh(&defs);
        world.members.insert(1, Member::default());
        for (kind, grams) in [(5, 500), (9, 4000), (10, 1000)] {
            let pack = &mut world.members.get_mut(&1).unwrap().pack;
            assert!(pack.insert(&defs, PACK, world.next, Instance::new(kind, grams)));
            world.next += 1;
        }
        (defs, world)
    }

    #[test]
    fn sell_a_catch_and_buy_equipment_at_fixed_prices() {
        let (defs, mut c) = setup();
        let total = defs.catch(&c.members[&1].pack);
        assert!(total > 200);
        let fish: Vec<_> = c.members[&1].pack.0.keys().copied().collect();
        // Out of reach, or an unknown item.
        assert!(!c.trade(&defs, 1, Vec3::ZERO, Action::SellAll.request(1)));
        assert!(!c.trade(&defs, 1, AT, Action::Sell(2).request(2)));
        assert!(!c.trade(&defs, 1, AT, Action::Buy(7).request(3)));
        assert!(c.trade(&defs, 1, AT, Action::Sell(fish[0]).request(4)));
        // A repeated request does not pay twice.
        assert!(!c.trade(&defs, 1, AT, Action::Sell(fish[0]).request(4)));
        assert!(c.trade(&defs, 1, AT, Action::SellAll.request(5)));
        assert_eq!(c.members[&1].money, total);
        assert!(c.members[&1].pack.0.is_empty());
        assert!(!c.trade(&defs, 1, AT, Action::SellAll.request(6)));

        let price = defs.price(4).unwrap();
        let next = c.next;
        assert!(c.trade(&defs, 1, AT, Action::Buy(4).request(7)));
        assert_eq!(c.members[&1].money, total - price);
        assert_eq!(c.members[&1].pack.0[&next].kind, 4);
        // Fish are never for sale, gear is never bought back.
        assert!(!c.trade(&defs, 1, AT, Action::Buy(5).request(8)));
        assert!(!c.trade(&defs, 1, AT, Action::Sell(next).request(9)));
        // A full backpack or an empty purse costs nothing.
        c.members.get_mut(&1).unwrap().money = PURSE;
        for seq in 10..20 {
            c.trade(&defs, 1, AT, Action::Buy(6).request(seq));
        }
        let m = &c.members[&1];
        assert_eq!(m.pack.0.values().filter(|u| u.kind == 6).count(), 6);
        assert_eq!(m.money, PURSE - 6 * defs.price(6).unwrap());
        let why = reply(&defs, m, Action::Buy(6).request(0) as u32);
        assert!(why.starts_with("Too heavy. That weighs 4.50 kg"), "{why}");
        c.members.get_mut(&1).unwrap().money = price - 1;
        assert!(!c.trade(&defs, 1, AT, Action::Buy(4).request(20)));
        assert_eq!(c.members[&1].money, price - 1);
        assert!(c.valid(&defs));
    }

    #[test]
    fn moving_across_the_counter_is_a_trade() {
        let (defs, mut c) = setup();
        let fish = *c.members[&1].pack.0.keys().next().unwrap();
        let m = c.members.get_mut(&1).unwrap();
        let mut act = |money, action| {
            m.money = money;
            gesture(&defs, m, action)
        };
        for action in [Action::Store(fish), Action::Move(fish, SLOTS + 3, false)] {
            assert!(matches!(act(0, action), Ok(Some(Action::Sell(id))) if id == fish));
        }
        for action in [Action::Take(7), Action::Move(7, 12, true)] {
            assert!(act(0, action).is_err_and(|e| e.contains("kr more")));
            assert!(matches!(act(PURSE, action), Ok(Some(Action::Buy(7)))));
        }
        assert!(matches!(act(0, Action::Move(7, SLOTS, true)), Ok(None)));
        assert!(act(0, Action::Store(2)).is_err());
        assert!(matches!(
            act(0, Action::Move(fish, 12, false)),
            Ok(Some(Action::Move(..)))
        ));
    }
}
