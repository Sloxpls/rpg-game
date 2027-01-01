# From the Winter Valley sandbox to a modular game engine

**Step 1 covers the audit and steering documents. Step 2 is a proposed package move.** Use this plan to evaluate changes against the source. [ROADMAP.md](docs/ROADMAP.md) owns checkpoint status and approval order. [AGENTS.md](AGENTS.md) governs repository work. The plan itself grants no permission to change gameplay, move files or start the next batch.

The design target is a shared Rust and Bevy foundation for two independent games, a fantasy RPG and a snowmobile game. Winter Valley is the working test bed. Keep it runnable throughout. The [game concepts](docs/ROADMAP.md#game-directions) are examples for testing the design. Exact gameplay remains open.

## Step 1 audit

At `28cfc59` there are nine packages in one workspace, one desktop binary (`game_app`) and a `camera_framing` example. The packages live under `crates/`. There are no independent game entry points, dedicated server or shared gameplay framework. See the [module map](docs/MODULES.md), [runtime order](docs/ARCHITECTURE.md) and [resolved stack](docs/TECH_STACK.md).

| Existing evidence | Consequence for the migration |
| --- | --- |
| [Workspace](Cargo.toml) and [app manifest](crates/game_app/Cargo.toml) | Only the app joins features. Six libraries depend on `game_core`. Neither core nor the Bevy-free network library depends on another local package. Preserve the 14 local dependency edges. |
| [Player steering](crates/game_player/src/lib.rs) and [collision controller](crates/game_physics/src/controller.rs) | Walking and riding use the same kinematic capsule in frame-time `Update`. The shipped fixed clock is 60 Hz for Avian simulation. Riding adds clearance checks. A parked sled has a pose and model, with no separate body. Changing the clock or introducing suspension changes behavior. |
| [Winter course](content/areas/winter.ron) and [world loader](crates/game_world/src/lib.rs) | Hills are pitched boxes. The one walkable slab sets spawn and bounds. Snow and slate select visible materials. They do not define tire, ski or track grip. |
| [Menu](crates/game_app/src/menu.rs), [multiplayer adapter](crates/game_app/src/multiplayer.rs) and [wire data](crates/game_network/src/gameplay.rs) | The Iroh prototype already supports local host-authoritative walking with up to seven guests and 20 Hz snapshots. Keep the existing protocol. Internet relay and two-network acceptance remain open under MP.04. Network play omits the sled. |
| [Architecture check](tools/check-architecture.ps1) and [CI](.github/workflows/checks.yml) | Local path dependencies outside `game_app` can only target `game_core`. Only `game_physics` can depend directly on Avian. CI separately tests the seven packages left after excluding the app and renderer. A desktop build with debug tools disabled still links graphics. |

**Audit baseline on Windows at `28cfc59`.** Formatting, locked workspace check, Clippy with warnings denied, Cargo tests, architecture boundaries, independent headless tests and the app check without default features passed. The `profile-systems` build and isolated renderer tests with `gpu-timing` also passed. Nextest passed 73 tests. Ten desktop probes and one public-relay diagnostic were ignored. This is a source and build baseline. Run the desktop comparisons for M1.01 before moving packages.

## Step 2 package move

**M1.01 is a relocation only.** Keep one workspace and every package name. Each row moves the entire current `crates/<package>` directory, including tests and examples. The right column records work that remains *after* the move. See [decision 013](docs/decisions/013-engine-boundaries.md).

| Package | Proposed destination | Boundary to address later |
| --- | --- | --- |
| `game_core` | `engine/game_core` | Keep shared contracts small. Move sandbox phases, ride state, session policy and game-specific actions to their owners. |
| `game_camera` | `engine/game_camera` | Reuse orbit math. Let the consumer select the target instead of assuming a local `Player` without `RemotePlayer`. |
| `game_input` | `engine/game_input` | Separate device sampling from the sandbox bindings that map jump to brake and E to ride. |
| `game_physics` | `engine/game_physics` | Keep Avian, queries and capsule resolution. Separate the sled clearance rule and the choice of which actors simulate locally. |
| `game_rendering` | `engine/game_rendering` | Retain material loading, quality and GPU utilities. Isolate the avatar, sled model, grass selection and scene defaults. |
| `game_world` | `sandbox/game_world` | The box schema, area path, walkable start and mounted flag describe this sandbox. Extract shared loading only when another world needs it. |
| `game_player` | `sandbox/game_player` | Walking, riding, bounds and guest spawning share code. Separate walking from vehicle and session decisions with parity tests. |
| `game_network` | `sandbox/game_network` | Transport is independent of Bevy but coupled to the invitation format, roster and walker packets. Evaluate transport reuse separately from replication. |
| `game_app` | `sandbox/game_app` | Keep the runnable menu, plugin registration, input capture, camera clearance bridge, network adapter, diagnostics and probes together. |

### Mechanical changes

1. Capture the package names, targets, features and local edges from `cargo metadata --locked --no-deps --format-version 1`. Record the [verification baseline](docs/DEVELOPMENT.md#full-verification) and the [desktop runs](docs/DEVELOPMENT.md#winter-drive-smoke-test) before moving anything.
2. Move the nine packages as a unit. Set workspace members to `["engine/*", "sandbox/*"]` and the shared `game_core` path to `engine/game_core`. In the app manifest point camera, input, physics and rendering at `../../engine/<package>`. The three sandbox siblings retain their `../<package>` references. All consumers of core still inherit it from the workspace.
3. Keep `config/`, `content/`, `assets/`, `tools/` and `target/` at the root. Run from that root. Package tests use `../../` and desktop probes derive the root from `CARGO_MANIFEST_DIR/../..`. A path check against the proposed destinations preserved all 36 literal `../../` fixture references in Rust. This checks path resolution only. Check [Start-RPG.bat](Start-RPG.bat), the [session launcher](tools/run-game.ps1), [framing script](tools/check-framing.ps1), CI and both copies of the steering skills. Update current path references and links with the move.
4. Compare metadata by package name, ignoring absolute paths and path-derived IDs. Verify every Rust file, fixture and asset is byte-identical across its move. Expect no lockfile, dependency, feature, protocol, import, tuning or schedule change. Investigate any unexpected diff before proceeding.

### Acceptance

Run the development checks again, including the architecture check, independent headless tests and desktop build without debug tools. Compare the same package graph, test cases and ignored tests. The [profiler](crates/game_app/src/profiler.rs) currently selects system names beginning with `game_`. Verify the original launch command and profile build still work.

Exercise the winter menu, drive, wall stop, dismount, remount and re-entry. Run the meadow camera and debug probes and the local host and guest probes. Check the same content, camera ownership, HUD and captures under the same settings. Record hardware or network constraints explicitly. MP.04 has its own acceptance test. A local pass cannot establish relay connectivity.

Stop the relocation if it requires a source rewrite. Resolve the path or build assumption first. Keep the move independently reviewable so it can be reverted without undoing gameplay work.

## After the move

M1.02 and later work require separate approval. Test one consumer at a time. A walking-only app should be able to omit ride state, the menu, networking, visual assets and physical devices. A vehicle scenario should use the same physics adapter without importing the RPG. Keep simulation inputs injectable and render smoothing separate from host state.

When adding independent applications under `games/rpg` and `games/snowmobile`, give each its own startup, plugin set and content roots. Keep the sandbox as a third consumer. Extend the dependency checker to recognize the actual composition roots, forbid reverse and cross-game edges and test a forbidden edge. Update CI's headless selection in the same batch so new desktop packages cannot enter it silently. Do not create empty packages, a catch-all SDK or a framework ahead of use.

## Design constraints for later experiments

- **Physics.** Work in metres, kilograms and seconds with +Y up. Extend existing drop, contact, sweep and controller tests. Measure cost per fixed tick at the shipped 60 Hz before varying substeps or comparing 120 Hz. Check mass, inertia, torque, joint drift, tunneling and repeatability with tolerances. Isolate solver configuration and contact modeling before comparing a replacement backend.
- **Mechanics.** Prototype a chassis with sprung ski and track contacts using casts or a few contact samples. Apply suspension, drive and braking forces at their contact points. Use relative velocity for damping, opposite reactions on dynamic supports and explicit travel limits. Test static sag, energy decay, load transfer, traction, hills, jumps and landing. Avoid counting grip twice through solver friction and custom forces. Require a second assembly before generalizing the parts.
- **Terrain.** Derive geometry and collision from the same height samples. Query physical surfaces independently of visible materials. Compare hard ground, ice and snow. Try directional grip and bounded snow depth or sinkage before deformation, compaction or streaming. Derive visuals from authoritative terrain changes. Measure precision and memory at the actual map scale.
- **Content and presentation.** Prefer validated, versioned data for new persistent definitions. Separate authored profiles, runtime state and presentation. Reuse Bevy rendering and hardware-independent GPU paths. Keep physics CPU-testable. Add audio, animation, interaction or a shared inventory only as a working slice needs them. Game code owns spells, catches, rewards and prices.
- **Persistence and networking.** Keep stable save IDs distinct from Bevy entities and session IDs. Test migrations and corrupt input. Build on local host authority, bounded commands and snapshots. Measure delay, loss and prediction error before adding reconciliation. A headless host test does not require operating a dedicated service. Avoid assuming deterministic cross-platform physics.

Use the [roadmap](docs/ROADMAP.md) for milestones, outstanding checks and performance targets. Choose implementation details from measured results and actual game needs.
