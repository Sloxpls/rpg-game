---
name: rpg-ecs
description: Review Bevy plugin boundaries, lifecycle, system order and authority.
---

Read docs/ARCHITECTURE.md and docs/MODULES.md. Trace each component from writer to reader per mode. The sandbox composes plugins in game_app. Keep game_core contracts small. Keep game_network independent of Bevy and map its samples to actors in the app. Avoid new dependencies between features.

Test entry, exit and re-entry with a headless App. Check same-frame ordering across ReadActions, SpawnPlayer, SteerPlayer, controller movement and camera updates. For network changes verify that the host simulates actors, replicas skip physics and each camera follows its local player. Run the relevant app tests, tools/check-architecture.ps1 and cargo test --locked --workspace --exclude game_app --exclude game_rendering.
