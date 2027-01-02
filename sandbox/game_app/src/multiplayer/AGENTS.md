# Multiplayer

Paths start at the workspace root. `app/` means `sandbox/game_app/src/`.
Run a filter with `cargo test --locked -p game_app --bin game_app <filter>`.

| Task | Start here | Filter or package |
| --- | --- | --- |
| Multiplayer | `app/multiplayer.rs`, `app/multiplayer/vehicles.rs`, `app/multiplayer/track.rs`, decision 015 | `multiplayer` |
| Player snapshots and smoothing | `shared/game_sessions/src/replica.rs` | `-p game_sessions replica` |
| Transport and invitations | `shared/game_network/src/` | `-p game_network` |
| Lobby | `app/menu/lobby.rs`, `shared/game_sessions/src/lib.rs` | `menu`, `-p game_sessions` |
| Gear actions and state | `app/gear/action.rs`, `app/gear/session.rs`, `app/gear/world.rs` | `gear::` |
| Shared weather, time and tracks | `app/wilds/share.rs`, decisions 018, 021 and 022 | `wilds::` |

Keep the host authoritative and remote interpolation visual. Check protocol compatibility when changing message formats. For cross-game session work use the [local session checks](../../../../docs/DEVELOPMENT.md#checking-module-boundaries).
