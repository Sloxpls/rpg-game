---
name: rpg-ecs
description: Design or review Bevy plugin boundaries, lifecycle and system ordering.
---

Trace each component from writer to reader using docs/ARCHITECTURE.md. Keep plugin composition in game_app and share only contracts in game_core.
Exercise entry, exit and re-entry in a headless App. Check ordering with a same-frame producer and consumer. Run tools/check-architecture.ps1 and cargo test --locked --workspace --exclude game_app --exclude game_rendering.
