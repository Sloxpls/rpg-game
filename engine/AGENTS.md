# Engine adapters

Paths start at the workspace root. `app/` means `sandbox/game_app/src/`.
Use `cargo test --locked` with the package arguments below. For a vehicle change read the [physics guide](game_physics/AGENTS.md).

| Task | Start here | Filter or package |
| --- | --- | --- |
| Engine sound and volume | `app/snowmobile_audio.rs`, `app/audio_controls.rs`, `engine/game_audio/src/`, `config/audio.default.ron`, [audio guide](../docs/SPITFIRE_AUDIO.md) | `-p game_app --lib audio` |
| Keys and camera | `config/controls.ron`, `app/controls.rs`, `config/camera.ron`, `engine/game_camera/src/lib.rs` | `-p game_app --lib controls`, `-p game_camera` |
| Window and graphics settings | `engine/game_rendering/src/display.rs`, `config/window.ron` | `-p game_rendering` |
| Materials, textures and models | [Asset pipeline](../docs/ASSET_PIPELINE.md), `engine/game_rendering/src/assets.rs` for lookup, `material.rs` for materials, `models.rs` for models, stand-ins and reloading | `-p game_rendering` |
| Missing or unused asset files | `app/assets.rs`, `app/sound.rs`, `engine/game_rendering/src/assets.rs`, `tools/check-assets.ps1`, [guide](../docs/ASSET_PIPELINE.md#missing-and-unused-files) | `-p game_app --bin game_app assets` |
| Object profiles | `engine/game_core/src/object.rs`, `engine/game_physics/tests/objects.rs` | `-p game_core object`, `-p game_physics --test objects` |
| Chunk coordinates and sky dome | `engine/game_core/src/grid.rs`, `engine/game_rendering/src/sky.rs` | `-p game_core`, `-p game_rendering` |
| Terrain from a height map | [Guide](../docs/TERRAIN.md), `engine/game_core/src/terrain.rs`, `engine/game_rendering/src/terrain.rs`, `attach_terrain` in `engine/game_physics/src/lib.rs` | `-p game_core terrain`, `-p game_physics --test terrain`, `-p game_rendering terrain` |
| Storage | `engine/game_storage/src/lib.rs` for file operations, decision 016 for Winter Valley saves | `-p game_storage` |
| Walking and collision | `engine/game_physics/src/controller.rs` and `queries.rs` | `-p game_physics` |
| Physics measurements and limits | [Baseline](../docs/PHYSICS_BASELINE.md), `engine/game_physics/tests/` | `-p game_physics --test baseline --test forces` |
| Vehicle dynamics | `engine/game_physics/src/vehicle.rs` | `-p game_physics vehicle` |

Keep game-specific settings in the caller. Tests here read the package's own `fixtures/` folder, never a game's `config/` or `assets/`, and the architecture check enforces it. Check [dependency direction](../docs/ARCHITECTURE.md#dependency-direction) before changing an interface.
