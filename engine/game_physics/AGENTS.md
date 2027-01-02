# Vehicle physics

| Task | Start here | Filter or package |
| --- | --- | --- |
| Snowmobile driving | `engine/game_physics/src/vehicle.rs`, then only the file you need beside it: `ground.rs` (snow, ice), `belt.rs`, `balance.rs`, `body.rs`, `payload.rs` (cargo), `settings.rs`. `app/riding.rs`, `config/snowmobile.ron`, decision 017 | `-p game_physics vehicle` |

Paths start at the repository root. `app/` means `sandbox/game_app/src/`.
Start with the relevant value in `config/snowmobile.ron` for tuning. For simulation changes inspect the matching function in `src/vehicle/` and its tests in `src/vehicle/tests.rs`. Run `cargo test --locked -p game_physics vehicle`. Mounting and gear selection belong to `sandbox/game_player/src/`.
