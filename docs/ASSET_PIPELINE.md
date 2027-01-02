# Asset pipeline

Run from the workspace root. [game_app](../sandbox/game_app/src/main.rs) resolves `assets/` to an absolute path for both Bevy's asset plugin and the [presentation plugin](../engine/game_rendering/src/lib.rs). Keep these roots aligned. [Area data](CONTENT_SYSTEM.md) carries material IDs. The [material loader](../engine/game_rendering/src/material.rs) turns them into visual resources.

Winter Valley [generates](../sandbox/game_app/src/wilds/surface.rs) its snow and ice textures. Its snowmobiles are exported models in `assets/models`, and the reindeer is in `assets/shared/models`. The avatar and the fallback sled are procedural. The `winter` test area uses [snow](../assets/shared/materials/snow.ron) and [slate](../assets/shared/materials/slate.ron) color textures plus a solid marker material, and the `meadow` test area uses a solid grass material and procedural grass geometry.

Winter Valley uses the [workspace asset directory](../assets/). The [RPG](../games/rpg/assets/) and [snowmobile](../games/snowmobile/assets/) prototypes each use a local material palette with the same renderer. Keep physical surface properties separate from appearance.

## Shared desktop assets

All three desktop apps register [the file reader](../engine/game_rendering/src/assets.rs) before Bevy's asset plugin. Use `PresentationPlugin::with_shared_assets` with the app, the absolute game asset directory and the absolute [shared directory](../assets/shared/). Pass the same game directory to Bevy. The single-root constructor still works for isolated tools. See [decision 027](decisions/027-shared-desktop-assets.md).

Use the same relative path in either root. The game file wins. If absent, the reader uses the shared copy. Invalid local content follows normal error handling. A file's metadata comes from its own directory. Folder enumeration selects the first existing directory without merging listings. Use explicit relative paths for individual files. Restart after switching between the local and the shared copy of a file. A change to a file in use is [loaded while the game runs](#changing-files-while-the-game-runs).

[Stone](../assets/shared/materials/stone.ron) and [snowpack](../assets/shared/materials/snowpack.ron) keep their original IDs. The library also holds the snow and slate textures and the reindeer model. Put an asset there when nothing in it belongs to one game. For a different stone color in one game, put `materials/stone.ron` under that game's asset root. Textures use the same lookup independently. Keep game rules and physical surfaces outside this library.

Each game has a test that calls `game_rendering::check_materials` with its own and the shared directory. It reports invalid values and missing textures without opening a window.

## Material IDs

Use lowercase ASCII letters, digits and underscores for stable IDs. The renderer maps `sample` to `assets/materials/sample.ron`. Store three normalized sRGB channels as a tuple, for example `(0.25, 0.55, 1.0)`, or use the named PBR fields below. Objects with the same ID share a `StandardMaterial` handle.

## Textured materials

To try a textured surface, save `assets/materials/brick.ron` with the following fields and provide the referenced PNGs. Select `material: "brick"` in an area file. No change to world geometry or physics is needed.

```ron
(
    base_color: (1.0, 1.0, 1.0),
    base_color_texture: Some("brick"),
    normal_map_texture: Some("brick_normal"),
    roughness: 1.0,
    metallic: 1.0,
    metallic_roughness_texture: Some("brick_orm"),
    occlusion_texture: Some("brick_orm"),
)
```

| Field | Default | Meaning |
| --- | --- | --- |
| `base_color` | `(1., 1., 1.)` | sRGB multiplier/tint, each channel 0..1. |
| `base_color_texture` | `None` | `assets/textures/color/<id>.png`, loaded as sRGB. |
| `normal_map_texture` | `None` | `assets/textures/data/<id>.png`, linear tangent-space RGB. Use OpenGL (+Y) normals. |
| `flip_normal_map_y` | `false` | Set true for DirectX (-Y) normal maps. |
| `roughness` | `0.5` | Perceptual roughness factor 0..1, multiplied by G when a map is present. |
| `metallic` | `0.0` | Metallic factor 0..1, multiplied by B when a map is present. |
| `metallic_roughness_texture` | `None` | `assets/textures/data/<id>.png`, linear green roughness, blue metallic. |
| `occlusion_texture` | `None` | `assets/textures/data/<id>.png`, linear red ambient visibility (0 dark, 1 open). |
| `depth_map_texture` | `None` | Experimental `assets/textures/data/<id>.png`, linear red depth (0 raised, 1 recessed). |
| `parallax_depth_scale` | `0.05` | Relative UV depth, 0.001 through 0.1. Omit the depth map to disable parallax. |
| `emissive` | `(0., 0., 0.)` | Linear RGB emission, each channel 0..10000; values above 1 support HDR highlights. |
| `emissive_texture` | `None` | `assets/textures/color/<id>.png`, sRGB emission multiplier. |
| `opacity` | `1.0` | Linear base-color alpha, 0..1. Multiplied by base-color texture alpha. |
| `alpha_mode` | `opaque` | `opaque`, `mask(cutoff)` (cutoff 0..1), or `blend`. |

Use 8-bit RGB/RGBA PNGs. Texture IDs contain no extension, slash, or traversal. Color and data directories are deliberately separate because an image handle is cached by path, not sampling color space. For roughness alone use the green channel and `metallic: 0.0`; for metallic alone put white in green to preserve the scalar roughness. Set a factor to 1 to use the full corresponding map range. A glTF-style ORM texture can use red for AO, green for roughness and blue for metallic, referenced by both fields with the same handle. Material AO affects indirect lighting and is independent of screen-space AO. The normal map uses mesh UV0, normals and generated tangents; maps do not modify geometry. Textures use the default sampler unless overridden by Bevy asset metadata. PNG loading does not generate a mip chain; compressed/mipmapped asset authoring is separate future work.

Builds with Rust `debug_assertions` poll material definitions once per second using real time. This is separate from the desktop `debug-tools` feature. Invalid initial definitions or image loading failures produce a warning and magenta fallback. Later errors retain the last usable material; a definition is applied only once all its referenced images have loaded. Edit the definition or repair a missing/corrupt referenced image to recover. A changed picture is loaded again too, see [changing files](#changing-files-while-the-game-runs). Restart release builds after editing.

## Emission and opacity

A surface can emit color even with dark base color and little incident light. For example:

```ron
(
    base_color: (0.03, 0.03, 0.03),
    emissive: (4.0, 4.0, 4.0),
    emissive_texture: Some("indicator"),
)
```

The linear emissive RGB is multiplied by the sRGB texture's decoded RGB (black emits nothing). Set a nonzero factor to enable emission; omitting the texture gives uniform emission. Set `hdr: true` and an optional `bloom_intensity` in the window graphics settings for bright highlights and a glow halo. Without HDR, highlights have a limited display range. This adds visible surface light, not a physical light source illuminating nearby objects; use a scene light for that. Bevy's default emissive exposure weight remains unchanged.

For a cutout, use an RGBA PNG with transparent areas:

```ron
(
    base_color_texture: Some("leaf"),
    opacity: 1.0,
    alpha_mode: mask(0.5),
)
```

The effective alpha is the scalar opacity times the texture's linear alpha channel (or 1 without a texture). `opaque` ignores alpha, `mask(cutoff)` discards values below the cutoff and renders the remainder as opaque, and `blend` uses ordinary straight-alpha compositing. Omit the texture to use constant opacity. Prefer mask for hard holes and foliage silhouettes; blending is useful for partial transparency but can introduce sorting artifacts with overlapping or intersecting surfaces. This is not refractive glass or order-independent transparency. Alpha changes appearance only: a box still has its original collider and area material ID. Do not expect holes in a texture to create holes in collision. These modes use Bevy's existing render paths and do not alter the procedural grass geometry. See [decision 011](decisions/011-emission-opacity.md).

## Experimental surface depth

Add `depth_map_texture: Some("brick_depth")` and optionally `parallax_depth_scale: 0.03` to a textured material definition. The existing linear texture directory is reused. Bevy samples the red channel; invert a conventional white-high height map before use, so black is the top and white is the deepest recess. Use a matching base color and preferably a tangent-space normal map with the same UV layout. Shallow, smoothly beveled details on planar surfaces work best. The scale is relative to UV extent, not metres. The experiment uses Bevy's parallax occlusion method with its default 16 maximum layers (angle-dependent); relief mapping was evaluated separately, not exposed as another production shader variant.

Parallax changes the texture lookup, not vertex positions, silhouettes, collision, shadows or the actual depth buffer. Very oblique views, face edges and intersecting surfaces can show stretching or discontinuities, and depth-dependent effects such as SSAO can disagree with the apparent surface. Prefer normal-only or geometric detail when these limitations matter. Do not use a material depth map for navigable terrain: use [height map terrain](TERRAIN.md), whose picture and collision match. See [decision 010](decisions/010-surface-depth.md).

## Blender rider

Open [winter_valley_rider.blend](../art/characters/winter_valley_rider.blend) in Blender 5.2. The **Rider Workshop** scene contains the humanoid rig and named actions. Use the timeline markers to preview a clip. **Spitfire Rider Fit** previews the seated loop on the stock sled at its game scale and forward offset.

The rider geometry is original. Synty's Snow Kit was a visual reference for the faceting and winter layering. The fitting scene embeds the repository's existing [Spitfire model](ASSET_SOURCES.md).

Toggle one jacket and one headwear collection in the Outliner. The Fur trapper collection contains a single mesh weighted to the head bone, including both ear flaps and the brass buttons. Trousers, gloves and boots have separate collections. Fit new clothes in the armature's rest pose and transfer weights from the garment they replace. Keep the existing bone names and rest transforms so both outfits can use the same animations.

The character uses metres, +Y forward and +Z up. Its locomotion clips run in place. Export the shared rig with both jackets and both headwear choices from the workspace root with Blender 5.2 on PATH.

```powershell
blender -b art/characters/winter_valley_rider.blend --python-exit-code 1 --python tools/export-rider.py
```

The export writes `assets/models/winter_valley_rider.glb` with the eight named clips and eleven named Wardrobe meshes. The exporter copies the skinned trousers, gloves and boots and changes the main material for each alternate color. Each choice changes mesh visibility on the same live skeleton. The runtime uses the player pose to drive the visible rig. Village figures stay procedural, and players use the procedural model if the rig cannot load. A development build [loads a new export](#changing-files-while-the-game-runs) while it runs.

Run `cargo test --locked -p game_app --bin game_app rider_model_probe -- --ignored` on a desktop GPU to exercise the character through the menu and game controls. Set `RPG_RIDER_MEADOW=1` for the meadow lighting or `RPG_RIDER_WARDROBE=1` to exercise the Fjord jacket, fur trapper hat, moss bib, ochre gloves and ivory boots. The probe saves the three camera presets and movement poses in `target/rider-*.png`. Run the `wardrobe_window` probe with the same test flags to verify the O shortcut, the live switches and saved preferences.

## Blender snowmobiles

Winter Valley reads [sled_visual.ron](../config/sled_visual.ron) at startup. The default `Some("spitfire_340")` selects scene 0 in `assets/models/spitfire_340.glb`. Use `None` for a procedural starter. Each vehicle displays its owner’s current model. Git LFS supplies all models. The `saga_440`, `fjell_600` and `korp_850` identifiers select matching GLBs in `assets/models` and driving profiles in `config`. Players do not need Blender.

Save the Blender scene, then run this from the repository root in PowerShell, supplying your local source path.

```powershell
./tools/export-sled.ps1 -Source 'C:\workspace\Winter-Valley-Snowmobiles\Spitfire-340.blend'
```

The script finds Blender on PATH or in the standard Windows installation folder. Pass `-Blender` for another executable. It exports only the named root and its descendants to a temporary GLB, then replaces the target after a successful export. The source scene is left untouched. Restart the game to load the result.

For another compatible model, pass `-Model trail_340 -Root 'Trail 340'` and select `Some("trail_340")` in the RON file. Model IDs accept lowercase ASCII letters, digits and underscores. Use metres, +Y forward and +Z up in Blender. Place the root empty at ground level with identity rotation and scale. The exporter zeros its position and converts to -Z forward and +Y up. Keep studio cameras and lights outside this hierarchy.

Use direct children with origins on their steering or axle pivots. A prefix separated by ` | ` or ` / ` is optional.

| Node | Game motion |
| --- | --- |
| `Ski.L`, `Ski.R` | Steering and local suspension travel |
| `Handlebar` or `Handlebar & brake levers` | Steering |
| `Idlers 01` through `Idlers 06` | Axle rotation from travel and slip. The first pair is required. |

The supplied Spitfire uses a 1.24 visual scale and a 0.19 m forward offset to fit the existing rider and machine. These settings affect appearance only. Other models need compatible proportions and pivot conventions. The imported belt is static. Remote machines use the steering and pose available in the existing protocol. The procedural rig stays visible until a drawable scene with the required pivots is ready. Missing or invalid assets retain it.

Run `cargo test --locked -p game_app --bin game_app sled_model_probe -- --ignored` with the stock configuration. In a separate process set `RPG_MISSING_SLED=1` for the missing-file probe and clear it afterward. Compare `target/sled-model.png` and `target/sled-fallback.png`.

## Loading and freeing

`game_rendering::model_scene` loads a model in the background. Bevy keeps one copy for everything that shows it and frees it when the last one is gone. That is enough here, so there is no cache of our own. In Winter Valley another snowmobile appears after 8 ms, the first time and later, and no frame took longer than 7 ms. Going through all four models three times left no meshes or materials behind. Measured in a release build on a Ryzen 9 7900X and RTX 3060, with files that Windows had read before:

```powershell
cargo test --release --locked -p game_app --bin game_app switching_models -- --ignored --nocapture
```

Until a model is there, nothing is shown. A snowmobile shows its procedural sled meanwhile. A model that cannot be read is replaced by a bright box of one metre, the `StandIn`. A broken material turns bright too.

## Changing files while the game runs

Builds with `debug_assertions`, which includes the developer portal, look once per second whether a model, texture or material in use has changed, and load it again. Export from Blender over the old file and the machine or the rider changes while you play. Its physics, fuel and damage stay as they are, because they never come from the model. If the new file is broken, the game logs an error and keeps showing the old one. Sounds, shaders and terrain need a restart.

`cargo test --locked -p game_app --bin game_app changed_files -- --ignored` changes a copy of the files and saves pictures as `target/reload-*.png`.

## Missing and unused files

Each desktop game checks its files before the window opens and prints one line for every missing file or broken material. It starts anyway, because the renderer replaces broken materials and a missing model or sound is left out. Winter Valley lists what it refers to in [assets.rs](../sandbox/game_app/src/assets.rs), and its sounds by name in [sound.rs](../sandbox/game_app/src/sound.rs). A test fails when a listed file is missing. Add a new model, sound or shader there.

Every asset needs a row in [asset sources](ASSET_SOURCES.md) that says where it comes from and under which license. Run `./tools/check-assets.ps1` to find files without a row and files that nothing names. CI runs it too. It looks for the path in quotes, or the ID for models, materials and textures, in Rust, RON and shader files. Files that are kept on purpose stand at the top of the script with a reason. It deletes nothing.

## Other assets

Reserve glTF/GLB for models, PNG/KTX2 for textures and WGSL for shaders. The opt-in shader preview loads `assets/shaders/preview.wgsl` through Bevy's `AssetServer` and custom `Material` pipeline; it is not a new material-definition format. Keep plain WGSL free of preprocessor directives. Bevy 0.20.1 uses WESL for shader imports and conditional definitions. Restart after editing the preview shader (no new file watcher). See [shader probes](DEVELOPMENT.md#custom-wgsl-shader-probes). Git LFS patterns cover GLB and KTX2. Install LFS before adding those files.
