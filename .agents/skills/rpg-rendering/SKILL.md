---
name: rpg-rendering
description: Work on materials, lighting, grass, avatar or snowmobile presentation.
---

Read docs/ASSET_PIPELINE.md. Keep asset lookup in game_rendering. The avatar and snowmobile rigs live in sandbox/game_app/src/avatar. Check transform ownership before adding animation. Keep the physics surface separate from the material ID and preserve the common asset root in the app and renderer.

Run cargo test --locked -p game_rendering and the independent headless checks in docs/DEVELOPMENT.md. For visible changes inspect the relevant Winter Valley and meadow views in all three presets. Test reload and fallback for material edits. Record resolution, adapter and observable artifacts.
