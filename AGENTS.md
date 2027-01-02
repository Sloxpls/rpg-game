# Working in rpg-game

Winter Valley, an open Nordic hunting and fishing game, lives in `sandbox/` and is the main game. Its engine is in `engine/`, session code in `shared/` and two small prototypes in `games/`. It uses Rust, Bevy and Avian.

## Read only what the task needs

Find the task below and open those files first. Then follow imports as needed. Do not read whole documents or the whole project up front.

- Search for the name first, then read that part of a large file. Unit tests usually sit at the end of a file or in a `tests.rs` beside it.
- [Modules](docs/MODULES.md) explains each part in more detail, [Architecture](docs/ARCHITECTURE.md) covers ownership and system order, and [decisions](docs/decisions/) explain why. Read the matching section when you change ownership, order or a shared contract.
- [README](README.md) is the player guide. Check it only when controls or settings change.
- When you move or add a main file, update this table. Keep this file below 10 KB.

`app/` means `sandbox/game_app/src/`. Run the tests of a row with `cargo test --locked -p game_app --bin game_app <filter>`.

| Task | Start here | Filter or package |
| --- | --- | --- |
| Fishing and lakes | `app/gear/fishing.rs`, `app/wilds/lakes.rs`, looks in `app/gear/fishing/view.rs` | `fishing`, `lakes` |
| Items, weights and prices | `content/items.ron`, `app/gear/items.rs` | `gear::` |
| Backpack window | `app/gear/inventory.rs`, `app/gear/grid.rs`, `app/gear/slots.rs`, `app/gear/icons.rs` | `gear::` |
| Shop and village | `app/gear/shop.rs`, `app/wilds/village.rs` (places, names), `app/wilds/village/house.rs`, `app/wilds/village/keeper.rs`, decisions 020 and 024 | `shop`, `village` |
| Fuel, belt and damage | `app/gear/upkeep.rs`, `app/gear/upkeep/meters.rs`, `config/upkeep.ron`, decision 019 | `gear::upkeep` |
| Woodpile and supply cache | `app/gear/camp.rs`, `app/gear/places.rs` | `gear::camp` |
| Gear keys, hint and sync | `app/gear/input.rs`, `app/gear/hint.rs`, `app/gear/session.rs`, `app/gear/action.rs` | `gear::` |
| World save | `app/gear/save.rs`, `app/gear/world.rs`, `app/wilds/save.rs`, `engine/game_storage/src/lib.rs`, decision 016 | `gear::save`, `wilds::save`, `-p game_storage` |
| Terrain, trees and streaming | `app/wilds.rs`, `app/wilds/land.rs`, `app/wilds/chunk.rs`, `app/wilds/surface.rs` | `wilds::` |
| Marked snowmobile routes | `app/wilds/routes.rs`, `app/wilds/village.rs`, decision 026 | `wilds::routes` |
| Snow tracks | `app/wilds/trail.rs`, `app/wilds/share.rs`, decision 018 | `wilds::trail` |
| Sky, time of day and map | `app/wilds/sky.rs`, `app/wilds/map.rs`, decision 021 | `wilds::sky`, `wilds::map` |
| Weather and snowfall | `app/wilds/weather.rs`, `app/wilds/snowfall.rs`, `app/wilds/share.rs` | `weather`, `wilds::snowfall` |
| Snowmobile driving | `engine/game_physics/src/vehicle.rs`, then only the file you need beside it: `ground.rs` (snow, ice), `belt.rs`, `balance.rs`, `body.rs`, `settings.rs`. `app/riding.rs`, `config/snowmobile.ron`, decision 017 | `-p game_physics vehicle` |
| Mounting, gears and walking | `sandbox/game_player/src/` | `-p game_player` |
| Snowmobile and rider looks | `app/avatar.rs`, `app/avatar/sled.rs`, `app/avatar/sled/model.rs` | `-p game_app --lib avatar` |
| Engine sound and volume | `app/snowmobile_audio.rs`, `app/audio_controls.rs`, `engine/game_audio/src/`, `config/audio.default.ron`, [audio guide](docs/SPITFIRE_AUDIO.md) | `-p game_app --lib audio` |
| Keys and camera | `config/controls.ron`, `app/controls.rs`, `config/camera.ron`, `engine/game_camera/src/lib.rs` | `-p game_app --lib controls`, `-p game_camera` |
| Menu and lobby | `app/menu.rs`, `app/menu/lobby.rs` (session, status texts), `app/menu/pause.rs` (Esc during play), looks in `app/menu/view.rs` | `menu` |
| Multiplayer | `app/multiplayer.rs`, `app/multiplayer/vehicles.rs`, `app/multiplayer/track.rs`, decision 015 | `multiplayer` |
| Transport and invitations | `shared/game_network/src/` | `-p game_network` |
| Window and graphics settings | `engine/game_rendering/src/display.rs`, `config/window.ron` | `-p game_rendering` |
| Materials, textures and models | [Asset pipeline](docs/ASSET_PIPELINE.md), `engine/game_rendering/src/material.rs` | `-p game_rendering` |
| Debug tools (F1–F5) | `app/debug.rs`, `app/debug/console.rs` | `debug` |
| Prototypes | `games/rpg/src/`, `games/snowmobile/src/`, `shared/game_sessions/src/lib.rs` | `-p game_rpg`, `-p game_snowmobile` |
| App startup | `app/main.rs` | [full verification](docs/DEVELOPMENT.md#full-verification) |

## Scope and approvals

- Use [ROADMAP.md](docs/ROADMAP.md) as the single checklist. Read it to choose or finish a step. Open its history and backlog only to look up an ID. Follow “How we work” for selection, approval, blockers and verification. Keep setup and review tasks separate from implementation progress. Start only the approved checkpoint or related batch.
- Keep layout changes separate from changes to behavior, public contracts, simulation timing or dependencies. Preserve the two-level package layout, root content paths, launcher commands, CI coverage and headless build. See [decision 013](docs/decisions/013-engine-boundaries.md).
- For gameplay, follow [GAME_DESIGN.md](docs/GAME_DESIGN.md). Confirm new gameplay requirements with the owner. Use the apps under `games/` as prototypes.

## Shared repository workflow

Check `git rev-parse --show-toplevel` and `git status --short --branch` before Git operations. The shared upstream is `origin/master` at https://github.com/Sloxpls/rpg-game.git. Before each approved task or batch, verify a clean tree and run `git pull --rebase`. Resolve local changes, conflicts, authentication or permission failures before editing. Never automatically discard or stash another developer's work.

After verification, review and stage only the intended changes. Review the staged diff, commit, run `git pull --rebase` again and rerun affected checks if upstream changed. Run `git push` and confirm synchronization. Normal shared-branch pushes for approved work are pre-approved. Never force-push or rewrite published history. Report the pushed commit and any failures. A blocked push is not a successful sync.

## Engineering boundaries

Decide where new code goes before writing it. Take the first answer that fits.

1. Is it a rule, number, look or item of one game (fish, fuel, prices, village)? Keep it in that game.
2. Does the engine or `shared/` already do it? Use or extend that. Never copy it into a game.
3. Could any game use it without knowing this one, and does it isolate a dependency or have two real uses? Put it in `engine/`, or in `shared/` for sessions and networking. The game passes in its own settings.
4. Otherwise keep it in the game, in its own module with few links to other modules. Move it when a second game needs it.

Save files go through `game_storage`. Move existing code in its own commit, without changing how the game plays.

- Keep one Cargo workspace. `game_app` composes engine and sandbox packages. Apps under `games/` depend locally on engine packages and the shared session adapter. `game_app` can also use the shared transport directly. Keep the transport Bevy-free and shared session code independent of every game. Other engine and sandbox feature packages can depend locally only on `game_core`. Update the architecture check and headless CI selection together when additional composition roots are approved.
- Keep shared contracts small. Start in the owning module. Extract a crate for a concrete isolation benefit. Share gameplay only after two use cases demonstrate the same requirement. Future games and the sandbox may consume the engine. The engine must remain independent of games, the sandbox and optional gameplay.
- Keep Avian in `game_physics` and visual asset resolution in `game_rendering`. Keep simulation testable without a window, renderer, audio device, physical input or live session. Translate devices into actions. Keep authoritative motion separate from visual interpolation.
- Preserve offline singleplayer and the existing local host model. Keep network I/O off the frame loop. Never log invitations or tokens. Use stable IDs and versioned formats for future saves. Keep session IDs and Bevy entities transient.
- Check `Cargo.lock` and `cargo tree --locked` for resolved versions. Consult matching crate documentation and examples before using an API. Avoid speculative schemas, empty packages and unnecessary dependencies. Never use unsafe Rust without explicit approval.

## Verification and steering

Read the matching `tools/codex/skills/rpg-<topic>/SKILL.md` for checkpoint, ECS, controls, physics, content, rendering or diagnostics work. Treat `tools/codex/skills/` as the source. When changing a skill, keep the tracked `.agents/skills/` (Codex) and `.claude/skills/` (Claude Code) copies identical to it by running `./tools/sync-skills.ps1`. CI rejects mismatched copies. See [Development](docs/DEVELOPMENT.md) for the Windows Cargo cache and exact commands.

Add regression tests for changed behavior. Prefer headless Bevy App tests for lifecycle and system ordering. Exercise malformed content. Use [focused checks](docs/DEVELOPMENT.md#focused-checks) for routine work. Run [full verification](docs/DEVELOPMENT.md#full-verification) for cross-cutting changes, dependency or feature changes, milestone sign-off and releases. Keep CI coverage intact. Smoke-test visible changes and report exact failures and skipped checks. Update related docs and record significant tradeoffs under `docs/decisions/`. Never claim verification without executing it.
