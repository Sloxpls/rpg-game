# From the Winter Valley sandbox to a modular game engine

**Step 1 audited the workspace. Step 2 grouped the existing packages under `engine/` and `sandbox/`.** Use this plan to evaluate changes against the source. [ROADMAP.md](docs/ROADMAP.md) owns checkpoint status and approval order. [AGENTS.md](AGENTS.md) governs repository work. The plan itself grants no permission to change gameplay, move files or start the next batch.

The design target is a shared Rust and Bevy foundation for two independent games, a fantasy RPG and a snowmobile game. Winter Valley is the working test bed. Keep it runnable throughout. The [game concepts](docs/ROADMAP.md#game-directions) are examples for testing the design. Exact gameplay remains open.

## Step 1 audit

The audit at `28cfc59` found nine packages in one workspace, one desktop binary (`game_app`) and a `camera_framing` example. These links follow the packages to their current locations. There are no independent game entry points, dedicated server or shared gameplay framework. See the [module map](docs/MODULES.md), [runtime order](docs/ARCHITECTURE.md) and [resolved stack](docs/TECH_STACK.md).

| Existing evidence | Consequence for the migration |
| --- | --- |
| [Workspace](Cargo.toml) and [app manifest](sandbox/game_app/Cargo.toml) | Only the app joins features. Six libraries depend on `game_core`. Neither core nor the Bevy-free network library depends on another local package. Preserve the 14 local dependency edges. |
| [Player steering](sandbox/game_player/src/lib.rs) and [collision controller](engine/game_physics/src/controller.rs) | Walking and riding use the same kinematic capsule in frame-time `Update`. The shipped fixed clock is 60 Hz for Avian simulation. Riding adds clearance checks. A parked sled has a pose and model, with no separate body. Changing the clock or introducing suspension changes behavior. |
| [Winter course](content/areas/winter.ron) and [world loader](sandbox/game_world/src/lib.rs) | Hills are pitched boxes. The one walkable slab sets spawn and bounds. Snow and slate select visible materials. They do not define tire, ski or track grip. |
| [Menu](sandbox/game_app/src/menu.rs), [multiplayer adapter](sandbox/game_app/src/multiplayer.rs) and [wire data](sandbox/game_network/src/gameplay.rs) | The Iroh prototype already supports local host-authoritative walking with up to seven guests and 20 Hz snapshots. Keep the existing protocol. Internet relay and two-network acceptance remain open under MP.04. Network play omits the sled. |
| [Architecture check](tools/check-architecture.ps1) and [CI](.github/workflows/checks.yml) | Local path dependencies outside `game_app` can only target `game_core`. Only `game_physics` can depend directly on Avian. CI separately tests the seven packages left after excluding the app and renderer. A desktop build with debug tools disabled still links graphics. |

**Audit baseline on Windows at `28cfc59`.** Formatting, locked workspace check, Clippy with warnings denied, Cargo tests, architecture boundaries, independent headless tests and the app check without default features passed. The `profile-systems` build and isolated renderer tests with `gpu-timing` also passed. Nextest passed 73 tests. Ten desktop probes and one public-relay diagnostic were ignored. M1.01 added separate pre-move and post-move desktop runs.

## Step 2 package move

**M1.01 moved each package intact**, including tests and examples. The workspace and package names stayed the same. The last column describes the boundaries after M1.02 and remaining work. See [decision 013](docs/decisions/013-engine-boundaries.md).

| Package | Current directory | Boundary to address later |
| --- | --- | --- |
| `game_core` | [`engine/game_core`](engine/game_core/) | Keep shared contracts small. The sandbox owns phase, session identity, ride actions, sled state and the mounted start marker. |
| `game_camera` | [`engine/game_camera`](engine/game_camera/) | Reuse orbit math. Consumers select which entity to follow with `CameraTarget`. |
| `game_input` | [`engine/game_input`](engine/game_input/) | The app owns desktop sampling and the bindings that map jump to brake and E to ride. Keep stick normalization and the input sampling set here. The app owns debug input routing. |
| `game_physics` | [`engine/game_physics`](engine/game_physics/) | Keep Avian, queries and capsule resolution. The app owns sled clearance and marks externally moved actors before capsule attachment. |
| `game_rendering` | [`engine/game_rendering`](engine/game_rendering/) | Retain material loading, quality and GPU utilities. The app owns the avatar and sled model. Grass selection and scene defaults remain candidates for later work. |
| `game_world` | [`sandbox/game_world`](sandbox/game_world/) | The box schema, area path, walkable start and mounted flag describe this sandbox. Extract shared loading only when another world needs it. |
| `game_player` | [`sandbox/game_player`](sandbox/game_player/) | Walking, riding, bounds and guest spawning share code. Separate walking from vehicle and session decisions with parity tests. |
| `game_network` | [`sandbox/game_network`](sandbox/game_network/) | Transport is independent of Bevy but coupled to the invitation format, roster and walker packets. Evaluate transport reuse separately from replication. |
| `game_app` | [`sandbox/game_app`](sandbox/game_app/) | Keep the runnable menu, plugin registration, input capture, camera clearance bridge, network adapter, diagnostics and probes together. |

### Mechanical changes

The [root manifest](Cargo.toml) discovers `engine/*` and `sandbox/*` and defines the shared path to `engine/game_core`. The [app manifest](sandbox/game_app/Cargo.toml) reaches camera, input, physics and rendering through `../../engine/<package>`. The three sandbox siblings retain their `../<package>` paths. Every consumer of core still inherits it from the workspace.

Run from the root. All packages are still two levels deep, so tests using `../../` and desktop probes using `CARGO_MANIFEST_DIR/../..` reach the same fixtures. Keeping package names preserves the [Windows launcher](Start-RPG.bat), [debug launcher](tools/run-game.ps1), [framing script](tools/check-framing.ps1), CI package selection and the [profiler](sandbox/game_app/src/profiler.rs) filter for `game_` system names.

### Acceptance

Compare with `f96d0b8` using the [package move checks](docs/DEVELOPMENT.md#package-move-verification). Normalize package paths and path-derived IDs in Cargo metadata. Verify all 44 Rust files, content, configuration, assets and lockfile by hash. Check the same nine packages, 14 targets, 14 local dependency edges, features, tests and ignored cases. The [roadmap](docs/ROADMAP.md#m1-workspace-and-consumer-boundaries) records the result.

Compare the winter drive, dismount, remount, debug overlays, camera framing and local co-op using the same build settings. Check the recorded player positions and camera projections separately from live HUD and network timing. MP.04 has its own acceptance test for public relay and cross-network connectivity.

## After the move

M1.02 finished the sandbox contract separation. M1.03 requires separate approval. Test one consumer at a time. A walking-only app should be able to omit ride state, the menu, networking, visual assets and physical devices. A vehicle scenario should use the same physics adapter without importing the RPG. Keep simulation inputs injectable and render smoothing separate from host state.

When adding independent applications under `games/rpg` and `games/snowmobile`, give each its own startup, plugin set and content roots. Keep the sandbox as a third consumer. Extend the dependency checker to recognize the actual composition roots, forbid reverse and cross-game edges and test a forbidden edge. Update CI's headless selection in the same batch so new desktop packages cannot enter it silently. Do not create empty packages, a catch-all SDK or a framework ahead of use.

## Design constraints for later experiments

- **Physics.** Work in metres, kilograms and seconds with +Y up. Extend existing drop, contact, sweep and controller tests. Measure cost per fixed tick at the shipped 60 Hz before varying substeps or comparing 120 Hz. Check mass, inertia, torque, joint drift, tunneling and repeatability with tolerances. Isolate solver configuration and contact modeling before comparing a replacement backend.
- **Mechanics.** Prototype a chassis with sprung ski and track contacts using casts or a few contact samples. Apply suspension, drive and braking forces at their contact points. Use relative velocity for damping, opposite reactions on dynamic supports and explicit travel limits. Test static sag, energy decay, load transfer, traction, hills, jumps and landing. Avoid counting grip twice through solver friction and custom forces. Require a second assembly before generalizing the parts.
- **Terrain.** Derive geometry and collision from the same height samples. Query physical surfaces independently of visible materials. Compare hard ground, ice and snow. Try directional grip and bounded snow depth or sinkage before deformation, compaction or streaming. Derive visuals from authoritative terrain changes. Measure precision and memory at the actual map scale.
- **Content and presentation.** Prefer validated, versioned data for new persistent definitions. Separate authored profiles, runtime state and presentation. Reuse Bevy rendering and hardware-independent GPU paths. Keep physics CPU-testable. Add audio, animation, interaction or a shared inventory only as a working slice needs them. Game code owns spells, catches, rewards and prices.
- **Persistence and networking.** Keep stable save IDs distinct from Bevy entities and session IDs. Test migrations and corrupt input. Build on local host authority, bounded commands and snapshots. Measure delay, loss and prediction error before adding reconciliation. A headless host test does not require operating a dedicated service. Avoid assuming deterministic cross-platform physics.

Use the [roadmap](docs/ROADMAP.md) for milestones, outstanding checks and performance targets. Choose implementation details from measured results and actual game needs.
