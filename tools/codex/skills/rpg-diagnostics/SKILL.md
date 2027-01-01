---
name: rpg-diagnostics
description: Profile the sandbox or modify the overlay, metrics and development tools.
---

Inspect the debug-tools gates, game_app diagnostics and the relevant adapter. The optional profile-systems layer filters system names by the game_ prefix. Choose a repeatable scene, resolution, build profile and sampling window. Use the winter course for normal startup and distinguish meadow probes from release timings.

Compare the same workload before and after the change. Separate elapsed frame time, CPU work and GPU timings. Report unsupported metrics explicitly. For desktop changes verify F1, F2 and F4 independently. Run cargo check --locked -p game_app --no-default-features and check the optional profiling build when affected.
