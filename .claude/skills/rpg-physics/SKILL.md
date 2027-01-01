---
name: rpg-physics
description: Change Avian integration, collision queries or controller tests.
---

Read game_physics and the BoxSize, BodyKind, MotionRequest and GroundContact contracts. Keep Avian inside game_physics. Verify the resolved avian3d version before using examples. Distinguish fixed-step body simulation from frame-time capsule movement and mounted clearance. Preserve the existing controller during layout work.

Run cargo test --locked -p game_physics including the drop and contact tests. Add reproducible scenarios with tolerances, fixed inputs and query misses for changed behavior. For visible changes compare F2 outlines with geometry on the winter course and use the meadow debug probe where appropriate.
