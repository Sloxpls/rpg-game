---
name: rpg-content
description: Edit validated RON settings, area files or world spawning.
---

Read docs/CONTENT_SYSTEM.md and trace the file through game_core content helpers to its owner. Keep surface IDs separate from rendering paths.
Test a valid fixture, malformed syntax and an invalid value with useful context. Run cargo test -p game_core -p game_world and the owning crate tests. Verify area cleanup and respawn for lifecycle edits.
