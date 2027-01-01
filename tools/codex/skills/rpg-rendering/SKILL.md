---
name: rpg-rendering
description: Work on materials, lighting, grass, avatar or snowmobile presentation.
---

Read docs/ASSET_PIPELINE.md. Keep visual paths and child meshes in game_rendering. Check transform ownership before adding animation. Keep the physics surface separate from the material ID and preserve the common asset root in the app and renderer.

Run cargo test --locked -p game_rendering and the independent headless checks in docs/DEVELOPMENT.md. For visible changes inspect the relevant winter and meadow views in all three presets. Test reload and fallback for material edits. Record resolution, adapter and observable artifacts.
