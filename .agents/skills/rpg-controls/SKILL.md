---
name: rpg-controls
description: Debug player steering, orbit, camera presets and desktop input.
---

Trace game_input Actions through ViewYaw to game_player and game_camera. Inject synthetic actions before movement and check camera follow after it.
Test held directions, rapid W/S reversal, a pause beyond 150 ms, manual orbit release and F4 handoff. Run cargo test -p game_camera -p game_player -p game_input and the app integration tests. For framing changes run the camera_framing example in docs/DEVELOPMENT.md.
