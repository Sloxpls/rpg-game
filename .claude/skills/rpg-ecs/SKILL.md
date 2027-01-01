---
name: rpg-ecs
description: Review Bevy plugin boundaries, lifecycle, system order and authority.
---

Read docs/ARCHITECTURE.md and the matching section of docs/MODULES.md. Trace each component from writer to reader per mode. Winter Valley composes plugins in game_app. The standalone games compose engine plugins at their own entry points. Keep game_core contracts small. Keep game_network independent of Bevy and map its samples to actors in the app. Avoid new dependencies between features.

Test entry, exit and re-entry with a headless App. Check same-frame ordering across ReadActions, SpawnPlayer, SteerPlayer, controller movement and camera updates. For network changes verify that the host simulates actors, replicas skip physics and each camera follows its local player. Run relevant app tests and ./tools/check-architecture.ps1 -TestHeadless to check each game without its desktop feature.
