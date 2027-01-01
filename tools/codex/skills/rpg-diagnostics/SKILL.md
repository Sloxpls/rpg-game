---
name: rpg-diagnostics
description: Profile the sandbox or modify the debug overlay, metrics and development tools.
---

Inspect game_app/src/debug.rs and the debug-tools feature gates. Establish a repeatable scene, resolution, build profile and sampling window. Separate elapsed frame time, CPU work and GPU timings. Report unsupported metrics explicitly.
Compare the same workload before and after the change. Verify F1, F2 and F4 independently and run cargo check -p game_app --no-default-features.
