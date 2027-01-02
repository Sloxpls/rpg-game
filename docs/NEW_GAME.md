# Start a new game

A new game brings its own rules, scene, keys and settings. Window, camera, rendering, physics and private sessions come from the engine. The [RPG courtyard](../games/rpg/) is the smallest complete example, with about 200 lines of its own code.

1. Copy `games/rpg/` to `games/<name>/`. Keep it two levels below the root. Cargo finds it by itself.
2. In `Cargo.toml` change the package and binary name to `game_<name>`.
3. In `src/lib.rs` build the scene and the rules in one plugin. Give `SessionProtocol::new` a name of its own, so that other games' invitations are refused. This part must run without a window.
4. In `src/main.rs` choose the title, sky and keys. [game_desktop](../shared/game_desktop/src/lib.rs) starts the rest from `config/window.ron` and `config/camera.ron`.
5. Put the game's own materials, textures, models and sounds in `games/<name>/assets/`. Anything missing there is taken from [assets/shared](../assets/shared/), see [shared assets](ASSET_PIPELINE.md#shared-desktop-assets).
6. Keep the test that calls `FILES.check()`. It finds invalid settings and materials without a window.
7. Add the package to the two lists in [dev-portal.ps1](../tools/dev-portal.ps1) to launch it from the portal. The architecture check and CI pick it up by themselves.

Run it with `cargo run --locked -p game_<name>` and test it with `cargo test --locked -p game_<name>`.

## What to take from where

| Need | Package |
| --- | --- |
| Window, chase camera, looks, sound, lobby and a line of text in one call | `shared/game_desktop` |
| Walking, boxes, triggers, moving platforms, tracked vehicles | `engine/game_physics` |
| Materials, sky, graphics settings | `engine/game_rendering` |
| Sound loops, mixing, sounds with a place or made in code | `engine/game_audio` |
| Save files that survive crashes | `engine/game_storage` |
| Stick dead zone and input order | `engine/game_input` |
| Square map chunks, common markers, RON files | `engine/game_core` |
| Landscape from a height map, with collision | [Terrain](TERRAIN.md) |
| Objects described once in a file and placed many times | [object.rs](../engine/game_core/src/object.rs) in `engine/game_core` |
| Lobby, shared controls and player poses | `shared/game_sessions` |

A game that needs another startup, like Winter Valley with its streamed world and menus, adds the same plugins itself and skips `GameFiles::app`. Never depend on another game. If two games need the same code, move it to the engine or `shared/` first, see the [engineering boundaries](../AGENTS.md#engineering-boundaries).
