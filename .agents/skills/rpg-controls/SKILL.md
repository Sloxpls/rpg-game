---
name: rpg-controls
description: Debug walking, riding, orbit, camera presets and desktop input.
---

Trace game_input through Actions, ViewYaw and ManualYawDelta to game_player and game_camera. Check cursor capture in game_app. Inject synthetic actions before steering and inspect camera follow after movement. Test held turns, rapid W/S reversal, stick reversals across a 150 ms gap, right-button pointer release, recapture and F4 handoff. Check the ride toggle and brake on the winter course when relevant.

Run cargo test --locked -p game_camera -p game_player -p game_input and cargo test --locked -p game_app --test meadow. For network input exercise the host and guest camera test in docs/DEVELOPMENT.md. For framing changes run the camera_framing example.
