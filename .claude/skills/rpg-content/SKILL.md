---
name: rpg-content
description: Edit validated RON settings, area definitions or world spawning.
---

Read docs/CONTENT_SYSTEM.md. Trace the owning loader through game_core helpers. Distinguish decoding from semantic validation. Keep material IDs separate from visual paths and physical surfaces. Preserve root-relative data lookup and package-relative test paths.

Exercise a valid fixture, malformed syntax and an invalid value with useful context. Run cargo test --locked -p game_core -p game_world and the owning package tests. For lifecycle changes run cargo test --locked -p game_app --test meadow and verify mounted entry in the winter area, on-foot entry, cleanup and re-entry.
