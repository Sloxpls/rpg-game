//! Shops with their own prices. The host owns every purse and decides every trade.
use super::{action::*, camp, items::*, places::*, world::*};
use crate::wilds::village::Village;
use bevy::prelude::*;

/// Kronor that fit in a purse.
pub const PURSE: u32 = 1_000_000;

impl Catalog {
    /// What a fish usually brings. Shops buy nothing else.
    pub fn worth(&self, unit: Instance) -> Option<u32> {
        paid(unit, self.kilo(unit.kind)?)
    }

    fn kilo(&self, kind: Item) -> Option<u32> {
        Some(self.0.get(&kind)?.fish.as_ref()?.sell)
    }
}

fn paid(unit: Instance, kilo: u32) -> Option<u32> {
    let kronor = u64::from(unit.grams) * u64::from(kilo) / 1000;
    Some(u32::try_from(kronor).unwrap_or(PURSE).clamp(1, PURSE))
}

/// The cheapest and dearest village compared with the usual price of equipment and of fish.
const GEAR: [f32; 2] = [0.75, 1.35];
const FISH: [f32; 2] = [0.6, 1.5];

/// The prices of one village. They follow from the world's seed, so they stay the same and
/// guests know them too.
pub struct Market<'a> {
    defs: &'a Catalog,
    pub village: Village,
}

impl<'a> Market<'a> {
    pub fn new(defs: &'a Catalog, village: Village) -> Self {
        Self { defs, village }
    }

    fn local(&self, usual: u32, kind: Item, [low, high]: [f32; 2]) -> u32 {
        let share = low + (high - low) * self.village.roll(100 + u32::from(kind));
        // Shopkeepers like round numbers.
        ((usual as f32 * share / 5.).round() as u32 * 5).max(5)
    }

    /// What this shop asks for an item.
    pub fn price(&self, kind: Item) -> Option<u32> {
        let usual = self.defs.0.get(&kind)?.buy?;
        Some(self.local(usual, kind, GEAR))
    }

    /// What it pays for a kilo of this fish.
    pub fn kilo(&self, kind: Item) -> Option<u32> {
        Some(self.local(self.defs.kilo(kind)?, kind, FISH))
    }

    pub fn worth(&self, unit: Instance) -> Option<u32> {
        paid(unit, self.kilo(unit.kind)?)
    }

    /// What all fish in a bag are worth.
    pub fn catch(&self, bag: &Bag) -> u32 {
        bag.0.values().filter_map(|&unit| self.worth(unit)).sum()
    }

    /// Prices for a kilo of every fish on one line.
    pub fn board(&self) -> String {
        let fish = self.defs.0.iter().filter_map(|(&kind, item)| {
            let short = item.name.split(' ').next_back()?;
            let (first, rest) = short.split_at_checked(1)?;
            let kilo = self.kilo(kind)?;
            Some(format!("  {}{rest} {kilo}", first.to_uppercase()))
        });
        format!("Pays/kg{}", fish.collect::<String>())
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
        let Some(village) = shop(self.seed, at) else {
            return false;
        };
        let market = Market::new(defs, village);
        let id = (request as u32) >> 8;
        m.success = match request as u8 {
            BUY => {
                let kind = Item::try_from(id).unwrap_or(0);
                let Some(price) = market.price(kind).filter(|price| *price <= m.money) else {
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
                let worth = m.pack.0.get(&id).and_then(|&unit| market.worth(unit));
                if let Some(worth) = worth {
                    m.pack.0.remove(&id);
                    m.money = (m.money + worth).min(PURSE);
                }
                worth.is_some()
            }
            SELL_ALL => {
                let worth = market.catch(&m.pack);
                m.pack.0.retain(|_, unit| market.worth(*unit).is_none());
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
    market: &Market,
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
            let price = market.price(kind).ok_or("Not for sale")?;
            if m.money < price {
                return Err(format!("You need {} kr more", price - m.money));
            }
        }
        Action::Sell(id) if m.pack.0.get(&id).and_then(|&u| market.worth(u)).is_none() => {
            return Err("The shop only buys fish".into());
        }
        Action::SellAll if market.catch(&m.pack) == 0 => return Err("No fish to sell".into()),
        _ => {}
    }
    Ok(Some(action))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wilds::{DEFAULT_SEED, village};

    fn setup() -> (Catalog, WorldState, Vec3) {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut world = WorldState::fresh(&defs);
        world.members.insert(1, Member::default());
        for (kind, grams) in [(5, 500), (9, 4000), (10, 1000)] {
            let pack = &mut world.members.get_mut(&1).unwrap().pack;
            assert!(pack.insert(&defs, PACK, world.next, Instance::new(kind, grams)));
            world.next += 1;
        }
        let at = village::counter(world.seed);
        (defs, world, at)
    }

    #[test]
    fn sell_a_catch_and_buy_equipment_at_the_shops_prices() {
        let (defs, mut c, at) = setup();
        let market = Market::new(&defs, village::home(DEFAULT_SEED));
        let total = market.catch(&c.members[&1].pack);
        assert!(total > 200);
        let fish: Vec<_> = c.members[&1].pack.0.keys().copied().collect();
        // Out of reach, or an unknown item.
        assert!(!c.trade(&defs, 1, Vec3::ZERO, Action::SellAll.request(1)));
        assert!(!c.trade(&defs, 1, at, Action::Sell(2).request(2)));
        assert!(!c.trade(&defs, 1, at, Action::Buy(7).request(3)));
        assert!(c.trade(&defs, 1, at, Action::Sell(fish[0]).request(4)));
        // A repeated request does not pay twice.
        assert!(!c.trade(&defs, 1, at, Action::Sell(fish[0]).request(4)));
        assert!(c.trade(&defs, 1, at, Action::SellAll.request(5)));
        assert_eq!(c.members[&1].money, total);
        assert!(c.members[&1].pack.0.is_empty());
        assert!(!c.trade(&defs, 1, at, Action::SellAll.request(6)));

        let price = market.price(4).unwrap();
        let next = c.next;
        assert!(c.trade(&defs, 1, at, Action::Buy(4).request(7)));
        assert_eq!(c.members[&1].money, total - price);
        assert_eq!(c.members[&1].pack.0[&next].kind, 4);
        // Fish are never for sale, gear is never bought back.
        assert!(!c.trade(&defs, 1, at, Action::Buy(5).request(8)));
        assert!(!c.trade(&defs, 1, at, Action::Sell(next).request(9)));
        // A full backpack or an empty purse costs nothing.
        c.members.get_mut(&1).unwrap().money = PURSE;
        for seq in 10..20 {
            c.trade(&defs, 1, at, Action::Buy(6).request(seq));
        }
        let m = &c.members[&1];
        assert_eq!(m.pack.0.values().filter(|u| u.kind == 6).count(), 6);
        assert_eq!(m.money, PURSE - 6 * market.price(6).unwrap());
        let why = reply(&defs, m, Action::Buy(6).request(0) as u32);
        assert!(why.starts_with("Too heavy. That weighs 4.50 kg"), "{why}");
        c.members.get_mut(&1).unwrap().money = price - 1;
        assert!(!c.trade(&defs, 1, at, Action::Buy(4).request(20)));
        assert_eq!(c.members[&1].money, price - 1);
        assert!(c.valid(&defs));
    }

    #[test]
    fn moving_across_the_counter_is_a_trade() {
        let (defs, mut c, _) = setup();
        let market = Market::new(&defs, village::home(DEFAULT_SEED));
        let fish = *c.members[&1].pack.0.keys().next().unwrap();
        let m = c.members.get_mut(&1).unwrap();
        let mut act = |money, action| {
            m.money = money;
            gesture(&market, m, action)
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

    #[test]
    fn every_village_has_its_own_lasting_prices_near_the_usual_ones() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let villages = village::closest(DEFAULT_SEED, bevy::math::Vec2::ZERO);
        let markets = villages.iter().map(|&v| Market::new(&defs, v));
        let markets: Vec<_> = markets.collect();
        assert_ne!(markets[0].board(), markets[1].board());
        for (&kind, item) in &defs.0 {
            for market in &markets {
                let prices = [
                    (market.price(kind), item.buy, GEAR),
                    (market.kilo(kind), defs.kilo(kind), FISH),
                ];
                for (local, usual, [low, high]) in prices {
                    assert_eq!(local.is_some(), usual.is_some());
                    let (Some(local), Some(usual)) = (local, usual) else {
                        continue;
                    };
                    let (local, usual) = (local as f32, usual as f32);
                    assert!((usual * low - 2.5..=usual * high + 2.5).contains(&local));
                    assert_eq!(local % 5., 0.);
                }
            }
        }
        // The same fish brings different money in different places, on the host too.
        let (_, mut world, _) = setup();
        let paid = villages.iter().enumerate().map(|(i, v)| {
            let at = v.shop().extend(3.).xzy();
            let fish = Instance::new(10, 2000);
            let m = world.members.get_mut(&1).unwrap();
            m.pack.0.clear();
            m.money = 0;
            assert!(m.pack.insert(&defs, PACK, 900, fish));
            assert!(world.trade(&defs, 1, at, Action::SellAll.request(i as u32 + 1)));
            assert_eq!(markets[i].worth(fish), Some(world.members[&1].money));
            world.members[&1].money
        });
        let paid: std::collections::BTreeSet<_> = paid.collect();
        assert!(paid.len() > 1, "{paid:?}");
    }
}
