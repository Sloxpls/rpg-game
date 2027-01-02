# Winter Valley outdoors

Paths start at the workspace root. `app/` means `sandbox/game_app/src/`.
Run a filter with `cargo test --locked -p game_app --bin game_app <filter>`.

| Task | Start here | Filter or package |
| --- | --- | --- |
| Terrain, trees and streaming | `app/wilds.rs`, `app/wilds/land.rs`, `app/wilds/chunk.rs` for construction, `chunk/vegetation.rs` for props, `chunk/mesh.rs` for snow and face batches, `surface.rs` for textures | `wilds::` |
| Snow tracks | `app/wilds/trail.rs`, `app/wilds/share.rs`, decision 018 | `wilds::trail` |
| Sky, time of day and map | `app/wilds/sky.rs` for rendering, `sky/clock.rs` for time and messages, `sky/tests.rs` for probes, `app/wilds/map.rs`, decision 021 | `wilds::sky`, `wilds::map` |
| Weather and snowfall | `app/wilds/weather.rs`, `app/wilds/snowfall.rs`, `app/wilds/share.rs` | `weather`, `wilds::snowfall` |
| Lakes and fishing spots | `app/wilds/lakes.rs` | `lakes` |
| Villages | `app/wilds/village.rs` for placement and names, `village/house.rs` for buildings, `village/keeper.rs` for the shopkeeper, `village/folk.rs` and `village/paths.rs` for the people, `village/evening.rs` for lamp hours, `village/smoke.rs`, pictures with the ignored `evening_window`, `villagers_window` and `rumour_window`, decisions 020, 024 and 033 | `village`, `smoke` |
| Marked snowmobile routes | `app/wilds/routes.rs`, `app/wilds/village.rs`, decision 026 | `wilds::routes` |
| Reindeer | `app/wilds/wildlife.rs` for herds and movement, `wildlife/animation.rs` for gait and joints | `wilds::wildlife` |
| Reindeer owner who chases a rider | `app/wilds/pursuit.rs`. Runs locally. `NpcSnowmobile` keeps the machine out of sessions, mounting, fuel and wear. | `pursuit` |
| Persisted snow | `app/wilds/save.rs`, decision 018 | `wilds::save` |

Read `app/wilds.rs` for registration and chunk lifecycle. When changing a surface, check both collision and visible geometry against the same seed. For a visual change alone keep physics untouched.
