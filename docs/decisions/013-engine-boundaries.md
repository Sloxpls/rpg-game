# 013 · Separate the sandbox from reusable engine code in stages

**Accepted for M1.01.** The workspace now uses `engine/*` and `sandbox/*`. Further separation in M1.02 and M1.03 remains proposed. [Decision 002](002-feature-boundaries.md) and the existing dependency check continue to apply.

## Why split in stages

The sandbox already proves that physics, world loading and movement can run without a renderer. Its nine packages have a simple dependency graph. The harder problem is deciding what the packages mean. For example, a ride key becomes an action in `game_input`, a parked pose lives on the player, and the capsule controller limits travel to keep the skis clear. Moving a crate cannot change who owns that behavior.

The two candidate games need different rules. A fantasy character should be able to walk on a slope without importing a snowmobile, and a vehicle test should run without the Winter Valley menu or a network session.

## Migration sequence

1. **Move packages first.** Keep one Cargo workspace, the existing names and two directory levels per package. Group the five infrastructure candidates under `engine/` and four sandbox packages under `sandbox/` as shown in the [move map](../../ENGINE_MIGRATION_PLAN.md#step-2-package-move). Keep the existing dependency edges, features, tests and data roots. This is the entire scope of M1.01.
2. **Remove sandbox assumptions separately.** Start with mounted movement. Keep the existing behavior under test. Let the sandbox choose when to mount and how to steer. Pass the required clearance to physics and the resulting pose to presentation without making either adapter import sandbox types. Preserve a walking-only composition as a regression case. Repeat for lifecycle, camera targeting, bindings and content ownership. Change a shared contract only with its producers, consumers and tests.
3. **Prove independence.** When two applications are warranted, give each a small composition root and its own content selection. Extend the dependency check and the independent headless CI selection in the same change. A game can depend on engine packages and optional shared gameplay. Neither games nor engine packages can depend on the sandbox. The engine cannot depend on games or shared gameplay.

A candidate in `engine/` remains provisional while it contains the specific dependencies listed in the move map. Keep new product rules in the consumer. Share a gameplay abstraction only when two concrete uses agree on its behavior. Isolate an adapter sooner if it materially reduces dependencies or enables headless testing.

## Example of a later split

The first M1.02 change keeps sled clearance in the app. The physics controller provides `LimitPlayerMotion` between capsule resize and motion resolution, and the app uses the existing sphere query there. This keeps the sled dimensions with the consumer and allows a headless walker to compose the controller without the clearance system. The shared mounted state still serves player spawning and presentation.

Today `game_world` and `game_player` agree on `game_core::SnowmobileStart`. Simply moving that type to `game_player` would force the world loader to import a sibling, violating the current check. Instead, the world loader could expose a sandbox spawn descriptor and the app could pass the mounted start to the player plugin before `SpawnPlayer`. Test the first frame and re-entry so that this bridge cannot create a second actor or mount a guest.

Apply the same test to a proposed shared capability. If both games need to interact with nearby objects, the engine can supply a distance or line-of-sight query. Each game chooses eligible targets, costs and outcomes. Only move selection rules into shared gameplay once the two uses agree. Keep the dependency direction explicit.

```text
RPG, snowmobile game, sandbox  →  optional shared gameplay  →  engine
RPG, snowmobile game, sandbox  ────────────────────────────→  engine
```

These arrows describe the intended dependency direction. M1.01 preserved the [current graph](../ARCHITECTURE.md#dependency-direction).

## Costs and alternatives

- The first move leaves some sandbox concepts in infrastructure packages. Record those explicitly and keep M1 open until independent consumers work. Directory names alone cannot prove reuse.
- Renaming packages in the same change would touch imports, scripts, CI, feature names and the profiler's `game_` filter. Adding another directory level would also break test fixtures. Neither change improves the dependency graph.
- A single SDK that enables every plugin would make it easier to pull UI, rendering and networking into a simulation build. Keep plugin selection explicit. Introduce a convenience layer only when real applications duplicate the same setup.
- A full physics or transport rewrite would remove the baseline needed to compare behavior. Keep the existing controller and [local host](012-local-host.md) through the move. Evaluate new implementations in measured, independently approved work.
