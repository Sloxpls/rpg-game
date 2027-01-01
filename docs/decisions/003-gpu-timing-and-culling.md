# 003 — GPU timing and grass visibility

Bevy's pass diagnostics can overlap. Adding pass durations would double-count nested work and omit gaps. The debug HUD instead times the root render graph with two hardware timestamps. The rendering crate uses Bevy's existing wgpu version directly because the query set types are outside Bevy's render resource exports. This keeps timestamp queries optional and avoids collecting statistics for every pass.

One reusable 16-byte readback buffer bounds memory and avoids synchronous polling. This trades sampling density for predictable overhead. A session number separates samples across overlay toggles and device resets. A late result cannot populate a new session.

The meadow has 100 static grass patches sharing one mesh and material. When Bevy reports full GPU culling support, only those patches opt out of CPU visibility tests. The GPU already processes their instance data. Devices with partial or absent support retain the CPU checks. The player, physics and world state continue to use their existing CPU components.

The offscreen 1280 × 720 debug comparison on an RTX 3060 showed no clear frame-rate gain in this scene. In one process, we alternated eight windows per mode, each with 35 settling frames followed by 130 measured stationary frames. The median of the per-window median update times was 11.72 ms with CPU visibility checks and 11.76 ms with GPU culling alone. The change removes repeated CPU checks while retaining the same image across all three camera presets at 2560 × 1440 and 3440 × 1440. Recheck the tradeoff with denser areas and optimized builds in phase 15.
