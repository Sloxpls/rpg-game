# 027 Local asset overrides and a shared library

Winter Valley and both prototypes have their own asset roots. Each app also passes the shared directory to the renderer. The engine has no knowledge of the workspace layout or game names.

A relative asset path resolves to the local file first. The same rule applies to material definitions and to files Bevy loads asynchronously. The metadata sidecar follows the selected asset. A malformed local override must surface an error so authors can fix it. Existing material handles retain the last successful definition during reload.

The desktop reader uses one logical path per file. This keeps scene references and texture handles stable across games. A directory listing comes from one root, so a game that needs files from both roots should request them by relative path. Switching a loaded texture or model between roots requires restarting the game. A game can still opt into a single root.

The shared library contains visual or audio files only. Physical surfaces, economy, controls and simulation rules remain with their owners. See [asset authoring](../ASSET_PIPELINE.md#shared-desktop-assets) and the [independent scene test](../../games/rpg/src/main.rs).
