# Engine-first migration and development plan

## 1. Mission and authorization

Transform the existing RPG repository into a reusable, modular Rust game platform supporting two independent games:

- **Fantasy RPG:** exploration, magic, combat, character progression, equipment, NPCs and trading.
- **Snowmobile game:** challenging winter terrain, snowmobile driving, ice fishing, transporting fish to town, selling catches and upgrading equipment.

The engine is the shared technical foundation; neither game owns it. This document authorizes the architecture migration and corresponding documentation/roadmap rewrite, not implementation of every future feature. Prefer working, incremental solutions over theoretical completeness. Preserve existing behavior and user changes.

## 2. Codex execution instructions

- Read AGENTS.md, applicable repository skills, Cargo manifests, architecture documents and the complete current roadmap before editing. Inspect git status, existing code and uncommitted changes. Never discard user changes.
- Use the actual repository as the source of truth. The proposed paths below are targets, not claims about existing files.
- Group related migration work into coordinated batches; avoid repeatedly reading unchanged files or running redundant checks.
- Use Context7 or upstream documentation when uncertain about version-specific APIs. Verify compatibility before adding dependencies.
- Recommended model for the migration: GPT-6.2 High. Respect the repository's existing approval policy for subsequent implementation batches. This migration itself is approved; stop only for significant unresolved architecture decisions, destructive changes or unexpected blockers.
- Do not push, rewrite git history or delete unrelated files. Do not silently downgrade dependencies or replace working systems.

## 3. Technology baseline

The previously inspected root Cargo.toml declares Bevy 0.20.1, Avian3D 0.8.0, wgpu 30.0.2, Serde 1.0.230 and RON 0.12.3, with Cargo resolver 3. Recheck these against the current checkout.

Retain Rust, Bevy, Avian3D, wgpu, Serde and RON unless a demonstrated blocker justifies a change. Use Bevy as the ECS, scheduling and presentation foundation; Avian as the initial physics backend. Prefer Bevy's existing rendering facilities over a duplicate renderer. Evaluate Rapier only if physics validation exposes meaningful limitations. Evaluate Lightyear or another compatible networking solution through a small prototype before adoption. Use existing audio facilities initially. Keep dependency versions centralized and avoid unnecessary dependencies.

## 4. Target architecture

```text
repository/
  Cargo.toml
  engine/                 # reusable engine crates
    core/
    physics/
    mechanics/
    character/
    world/
    rendering/
    audio/
    networking/
    assets/
    input/
    animation/
    persistence/
    debug/
    sdk/
  framework/              # optional reusable gameplay systems
  games/
    rpg/
    snowmobile/
  sandbox/                # existing character and snowmobile test scenes
  tools/                  # development tools when needed
  assets/shared/
  docs/
```

This is a logical target, not a requirement to create empty crates. Adapt existing crate names and paths to minimize churn; update workspace membership and imports. Start with cohesive modules inside crates and split only when boundaries justify it. Existing game_core may be renamed or decomposed if inspection supports that decision. Keep a convenient executable entry point for the existing sandbox.

Dependency direction: games and sandbox depend on framework and/or engine SDK; framework depends on engine; engine never depends on framework or games. Avoid circular dependencies. Engine core contains only genuinely shared infrastructure. Optional modules are selected via plugins and Cargo features where useful. No RPG or snowmobile-specific content in engine crates. Shared assets are optional; each game owns its own content. Keep simulation independent of windows, rendering, audio and input devices. Headless execution must be a supported configuration.

## 5. Physics and mechanics target

Use composition rather than inheritance. An entity is assembled from physical, mechanical, visual, audio, control and interaction components. Profiles describe construction and parameters, not hardcoded behavior. Use SI units and explicit coordinate conventions. Use fixed-step simulation, initially 60 Hz with configurable substeps; benchmark 120 Hz where useful. Render interpolation must not alter authoritative simulation.

### Fundamental physics

Use the existing solver for rigid bodies, collision shapes, gravity, mass, inertia, forces, impulses, torque, contact friction, restitution, joints and continuous collision detection. Keep backend-specific details concentrated in physics integration; expose only useful shared operations, not a speculative universal wrapper. Apply forces at physical attachment/contact points so torque and load transfer emerge naturally. Avoid directly setting vehicle transforms or velocities to fake driving.

### Mechanical components

Build reusable springs, dampers, joints, actuators, engines, brakes, transmission, wheels, skis and tracks. Use spring-damper forces based on displacement and relative velocity, separate compression/rebound damping, travel limits, bump stops and optional preload. Apply equal/opposite forces where both connected bodies are dynamic. Support direction-dependent contact grip, slip and traction. A snowmobile is an assembly of chassis, skis, suspension, powertrain and track contact elements; no universal requirement for a SnowmobileController in engine code. Game-specific input mapping and tuning remain permitted.

Start with stable raycast/shapecast or distributed contact approximations; use articulated rigid bodies where they materially improve behavior. Do not simulate every track link. Allow different fidelity levels only when needed. Test acceleration, braking, hills, jumps, landing, rider/load mass and center-of-mass changes. Avoid double-counting forces from custom contact models and solver friction.

### Terrain and environment

Start with heightfield/mesh terrain and material queries. Distinguish visual surface from physical contact properties. Define snow, ice, dirt and rock through material data. Add directional friction, snow depth, bearing resistance, compaction and sinkage incrementally. Begin with a bounded local grid or layered terrain approximation, not particle-level snow. Keep physical deformation authoritative and visual deformation derived. Plan chunk streaming, coordinate precision and persistence early; implement large-world features when actual map size requires them.

### Characters and objects

Provide reusable movement, ground detection, slopes, jumping, interaction, seating and mounting. A hybrid kinematic/dynamic character controller is acceptable; pure rigid-body simulation is not mandatory. Add ragdoll, IK and physical interactions as needed. Define reusable object assemblies and stable identifiers. Use versioned RON/Serde definitions for physical parameters, assets and component references; validate malformed data. Keep runtime state distinct from definitions.

## 6. Presentation and platform services

Rendering: use Bevy PBR, cameras, lighting, shadows, materials, animation and effects. Keep visual assets and presentation events separate from authoritative physics. GPU acceleration should be hardware-independent via wgpu; avoid CUDA-only requirements. CPU physics remains the default. Profile before optimizing.

Audio: positional sound, collision events and engine sound driven by RPM/load; game-specific audio assets remain in games. Input: translate device input into simulation commands shared by player, AI and network clients. Persistence: stable object IDs, versioned saves and explicit migrations; do not serialize transient ECS entity IDs as permanent identity. Networking: plan authority, command ticks, replication and state snapshots early. Start with headless server and simple replication; add prediction/reconciliation only after a working prototype. Do not assume cross-platform deterministic physics. UI, navigation, animation and debugging are optional services with clear ownership.

## 7. Optional gameplay framework

Build shared gameplay systems only when demonstrated by concrete game use cases. Candidate systems: attributes/resources, actions and effects, inventory, equipment, interaction, progression, economy, NPC navigation and save integration.

An action may define requirements, cost, duration, target, effects and cooldown. RPG spells can spawn projectiles, apply impulses, damage or status effects; fishing actions can use tools, consume stamina and produce items. The engine provides primitives; game code defines spells, fishing rules, XP curves, fish prices and quests. Do not force all game logic through a generic scripting language or universal ability system.

## 8. Roadmap and acceptance gates

| Phase | Deliverable | Acceptance gate |
|---|---|---|
| M0 | Repository audit and architecture decision | Existing functionality and dependencies mapped; migration risks documented |
| M1 | Engine/game separation | Workspace builds; existing sandbox runs; engine has no game dependencies; two independent game entry points or minimal smoke-test apps |
| M2 | Physics validation lab | Headless tests for gravity, mass, torque, contacts, joints, damping, high-speed collisions and repeatability; measured baseline |
| M3 | Reusable mechanics | Existing snowmobile uses shared components; stable hill, jump, braking and landing tests; second assembly demonstrates reuse |
| M4 | Data-driven objects and characters | Profiles load and validate; character can move, interact, mount/dismount; load changes affect vehicle physics |
| M5 | Terrain vertical slice | Snow, ice and hard ground produce distinct traction; bounded sinkage prototype; terrain test course |
| M6 | Presentation and shared gameplay | Both games use shared rendering/audio/input and demonstrated inventory/action/commerce primitives |
| M7 | Persistence and multiplayer prototype | Versioned saves; headless server; two clients replicate character and vehicle state under simulated latency |
| M8 | Independent game vertical slices | RPG and snowmobile loops playable without game-specific engine changes |
| M9 | Optimization and tooling | Measured performance bottlenecks addressed; useful debugging and asset workflows |

M0–M1 are the immediate migration scope. Preserve and migrate existing completed work rather than reimplementing it. M2 onward are goals, not blanket authorization. Move small prerequisite work into M1 only if necessary to keep the repository functional. Rendering and game prototypes may advance in parallel with physics. Do not wait for a complete engine before testing actual gameplay.

### Physics validation requirements

Use automated, reproducible scenarios with tolerances, fixed inputs and recorded timing/configuration. Test static spring sag against analytical expectations, damping energy decay, load transfer, traction limits, joint stability, collision tunneling, character slopes, and frame-rate independence. Record CPU time per physics tick and representative scene complexity. Compare against the existing baseline before changing backend. If Avian fails, first isolate whether the issue is solver configuration, contact modeling or library limitation; compare a minimal Rapier prototype only when justified.

### RPG vertical slice

Move a character through a small environment, pick up/equip an item, cast a physical magic projectile, defeat an enemy, gain XP/level, trade with an NPC and save/load progress.

### Snowmobile vertical slice

Mount/dismount, drive across hills and uneven snow/ice, experience traction loss and recover, reach a frozen lake, drill/fish using game-specific rules, carry fish to town, sell the catch and buy an upgrade. Start with simple fishing and terrain models; improve simulation based on playtesting.

## 9. Performance and scope guardrails

Aim initially for stable 60 FPS on representative desktop hardware and a 60 Hz physics step with measured headroom. These are targets, not guarantees. Define a repeatable test scene and record hardware, resolution, settings and object counts. Test headless performance separately. Prefer stable, enjoyable approximations over expensive realism. Advanced deformable snow, fluid simulation, large-world streaming, full rollback, destruction, sophisticated editors and AAA visuals are stretch goals until validated. No requirement to build a general-purpose competitor to Unreal. Do not create empty modules, unnecessary abstractions or duplicate systems merely to match the diagram.

## 10. Immediate migration procedure

1. Inspect current tree, manifests, entry points, plugins, assets, tests, AGENTS.md and docs/ROADMAP.md. Record baseline build/test results and existing user changes.
2. Map existing modules to engine, optional framework, game or sandbox. Identify shared dependencies and game-specific leakage. Choose the smallest viable migration and document decisions.
3. Move or reorganize code incrementally. Update workspace paths, imports, plugin registration, asset paths, launch commands, tests and CI. Preserve current snowmobile and character behavior. Keep the existing sandbox executable accessible.
4. Establish separate RPG and snowmobile application boundaries, using minimal executable shells or smoke tests if actual game code does not exist. Do not invent finished gameplay.
5. Establish headless-compatible simulation boundaries and test the dependency direction. Avoid rewriting the physics implementation during structural migration unless required.
6. Update AGENTS.md and architecture documentation with permanent rules. Rewrite docs/ROADMAP.md around the engine-first phases above, preserving completed checkpoint history and mapping unfinished work. Add separate game roadmaps or clearly separated sections. Archive superseded goals where appropriate; never mark unverified work complete. Update README with new structure, commands and scope.
7. Run repository-required formatting, compilation, linting and tests. Where applicable: cargo fmt --all -- --check, cargo check --workspace, cargo clippy --workspace --all-targets, cargo test --workspace, plus relevant feature/headless checks and sandbox smoke tests. Use actual repository commands when different. Report GUI or hardware tests that cannot be executed.
8. Deliver a concise report: changed files, architecture decisions, dependency changes, preserved functionality, verification results, known blockers, deferred goals and next recommended checkpoint batch/model. Do not claim success for unrun checks.

## 11. Permanent engineering rules

Engine-first; composition over inheritance; data-driven definitions; physics-driven behavior where useful; simulation/presentation separation; headless support; explicit module dependencies; hardware-independent acceleration; reuse before reinvention; tests before large refactors; measured optimization; two real game use cases before speculative generalization. Keep related checkpoints batched and obtain approval for subsequent batches according to AGENTS.md.

The migration is complete when the repository has a working shared engine foundation, independent game boundaries, preserved existing test functionality, and an updated achievable roadmap—not when every long-term feature is implemented.
