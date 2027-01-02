# 013 · Separate the sandbox from reusable engine code in stages

**Accepted. Implemented in M1.01 through M1.08.** The text below records the reasoning at the time. See [Architecture](../ARCHITECTURE.md) for the current state. The workspace uses `engine/*`, `sandbox/*`, `games/*` and `shared/*`. [Decision 002](002-feature-boundaries.md) and the existing dependency check continue to apply.

## Why split in stages

The sandbox already proves that physics, world loading and movement can run without a renderer. Its nine packages have a simple dependency graph. The harder problem is deciding what the packages mean. At the start of M1.02, the input adapter owned the ride key, shared contracts held the parked pose, and the capsule controller limited travel to keep the skis clear. Moving a crate cannot change who owns that behavior.

The two candidate games need different rules. A fantasy character should be able to walk on a slope without importing a snowmobile, and a vehicle test should run without the Winter Valley menu or a network session.

## Migration sequence

1. **Move packages first.** Keep one Cargo workspace, the existing names and two directory levels per package. Group the five infrastructure candidates under `engine/` and four sandbox packages under `sandbox/`. Keep the existing dependency edges, features, tests and data roots. This is the entire scope of M1.01.
2. **Remove sandbox assumptions separately.** Start with mounted movement. Keep the existing behavior under test. Let the sandbox choose when to mount and how to steer. Pass the required clearance to physics and the resulting pose to presentation without making either adapter import sandbox types. Preserve a walking-only composition as a regression case. Repeat for lifecycle, camera targeting, bindings and content ownership. Change a shared contract only with its producers, consumers and tests.
3. **Prove independence.** When two applications are warranted, give each a small composition root and its own content selection. Extend the dependency check and the independent headless CI selection in the same change. A game can depend on engine packages and optional shared gameplay. Neither games nor engine packages can depend on the sandbox. The engine cannot depend on games or shared gameplay.

A candidate in `engine/` remains provisional while it contains sandbox-specific behavior. Keep new product rules in the consumer. Share a gameplay abstraction only when two concrete uses agree on its behavior. Isolate an adapter sooner if it materially reduces dependencies or enables headless testing.

## Mounted spawn and presentation

The first M1.02 change keeps sled clearance in the app. The physics controller provides `LimitPlayerMotion` between capsule resize and motion resolution, and the app uses the existing sphere query there. This keeps the sled dimensions with the consumer and allows a headless walker to compose the controller without the clearance system. Sled state lives in `game_player` and the start marker lives in `game_world`.

The world loader marks the authored start. The app applies it after the local player spawns and before steering, with `NetworkPlay` suppressing it in co-op. The app also owns the configurable controls and the procedural avatar and sled rig. This keeps the original control map and geometry while letting each sandbox crate retain its existing dependency direction.

## Phase, authority and input

The world defines the sandbox phase. The app scopes actors to that phase and passes the active phase to the reusable shader preview. The app maps session identities to entities. Before the physics controller runs, the app tags externally moved actors and chooses its local camera target. The engine can consume both markers without session data. The player separates local ride actions from shared movement and camera actions. The app clears both samples when returning to the menu or capturing input for debug tools.

Apply the same test to a proposed shared capability. If both games need to interact with nearby objects, the engine can supply a distance or line-of-sight query. Each game chooses eligible targets, costs and outcomes. Only move selection rules into shared gameplay once the two uses agree. Keep the dependency direction explicit.

```text
RPG, snowmobile game, sandbox  →  optional shared gameplay  →  engine
RPG, snowmobile game, sandbox  ────────────────────────────→  engine
```

These arrows describe the intended dependency direction. See the [current graph](../ARCHITECTURE.md#dependency-direction) for the existing packages.

## Independent composition

The RPG courtyard and snowmobile course each own their startup, scene, camera settings, material palette and keyboard bindings. They reuse the physics controller, camera and renderer. A desktop feature opts into graphics while leaving the same simulation available for headless tests. The snowmobile uses a kinematic capsule and independent controls as a composition test. Suspension and contact mechanics belong to later measured experiments.

Both packages keep their small amounts of startup and scene code local. The shared engine API is the gameplay boundary. Common private-session transport and lobby features live outside the engine. See [decision 014](014-dev-portal-sessions.md). The checker reads the package paths from Cargo metadata and CI runs the same headless selections that the checker verifies.

M1.05 moved the sky, fog, sun and startup camera pose into an `Environment` resource. Each app inserts its own values and the renderer reads them once at startup. The prototypes repeat the current default values so that a later engine change cannot alter their look. Changing the environment during play stays out of scope until a game needs it.

M1.08 moved window and graphics settings into `game_rendering` because they only choose values for its `Quality`. Each app reads its own `window.ron` through `DisplayPlugin`. The debug console that changes the window during play stays in Winter Valley.

## Costs and alternatives

- The first move leaves some sandbox concepts in infrastructure packages. Record those explicitly and keep M1 open until independent consumers work. Directory names alone cannot prove reuse.
- Renaming packages in the same change would touch imports, scripts, CI, feature names and the profiler's `game_` filter. Adding another directory level would also break test fixtures. Neither change improves the dependency graph.
- A single SDK that enables every plugin would make it easier to pull UI, rendering and networking into a simulation build. Keep plugin selection explicit. Introduce a convenience layer only when real applications duplicate the same setup.
- A full physics or transport rewrite would remove the baseline needed to compare behavior. Keep the existing controller and [local host](012-local-host.md) through the move. Evaluate new implementations in measured, independently approved work.
