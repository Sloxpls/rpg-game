---
name: rpg-physics
description: Change Avian body setup, collision queries or physics tests.
---

Read game_physics and the BoxSize and BodyKind contracts. Keep Avian types inside the adapter. Verify the resolved avian3d version before using examples.
Run cargo test -p game_physics --test drop. Add deterministic tests for changed contacts or queries, including misses. For visible changes compare F2 outlines to geometry in the meadow.
