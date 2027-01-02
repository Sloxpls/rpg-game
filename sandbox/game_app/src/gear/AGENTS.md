# Winter Valley gear

Paths start at the workspace root. `app/` means `sandbox/game_app/src/`.
Run a filter with `cargo test --locked -p game_app --bin game_app <filter>`.

| Task | Start here | Filter or package |
| --- | --- | --- |
| Fishing and lakes | `app/gear/fishing.rs`, `app/wilds/lakes.rs`, looks in `app/gear/fishing/view.rs` | `fishing`, `lakes` |
| Talking and rumours | `app/gear/talk.rs` for what people say, `app/gear/rumour.rs` for the host's rules, decision 033 | `rumour` |
| Items, weights and prices | `content/items.ron`, `app/gear/items.rs` | `gear::` |
| Backpack window | `app/gear/inventory.rs`, `app/gear/grid.rs`, `app/gear/slots.rs`, `app/gear/icons.rs` | `gear::` |
| Shop and village | `app/gear/shop.rs`, `app/wilds/village.rs` (places, names), `app/wilds/village/house.rs`, `app/wilds/village/keeper.rs`, decisions 020 and 024 | `shop`, `village` |
| Snowmobile shop, garage and test rides | `app/sled_kind.rs`, `app/gear/dealer.rs`, `app/gear/dealer/view.rs`, decision 028 | `dealer`, `older_sled`, `guest_test_ride` |
| Fuel, belt and damage | `app/gear/upkeep.rs`, `app/gear/upkeep/meters.rs`, `config/upkeep.ron`, decision 019 | `gear::upkeep` |
| Woodpile and supply cache | `app/gear/camp.rs`, `app/gear/places.rs` | `gear::camp` |
| Gear keys, hint and sync | `app/gear/input.rs`, `app/gear/hint.rs`, `app/gear/session.rs`, `app/gear/action.rs` | `gear::` |
| World save | `app/gear/save.rs`, `app/gear/world.rs`, `app/wilds/save.rs`, `engine/game_storage/src/lib.rs`, decision 016 | `gear::save`, `wilds::save`, `-p game_storage` |

For a base price or bite window start with the species entry in `content/items.ron`. Village adjustments live in `Market` in `shop.rs`. For visuals start with the feature's `view.rs`. Read `app/gear.rs` for system registration and order only.
Check session compatibility for shared fields or action numbers and save migration for persisted fields. See [module ownership](../../../../docs/MODULES.md#winter-valley-gear).
