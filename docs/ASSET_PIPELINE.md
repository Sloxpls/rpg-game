# Assets

Use lowercase ASCII letters, digits and underscores for stable IDs. The renderer maps `sample` to `assets/materials/sample.ron`. Store three normalized sRGB channels as a legacy tuple, for example `(0.25, 0.55, 1.0)`, or use the named PBR fields below. Objects with the same ID share a `StandardMaterial` handle.

## Textured materials

For example, save `assets/materials/stone.ron` with the following fields and provide the referenced PNGs. Select `material: "stone"` in an area file. No change to world geometry or physics is needed.

```ron
(
    base_color: (1.0, 1.0, 1.0),
    base_color_texture: Some("stone"),
    normal_map_texture: Some("stone_normal"),
    roughness: 1.0,
    metallic: 1.0,
    metallic_roughness_texture: Some("stone_orm"),
    occlusion_texture: Some("stone_orm"),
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

Use 8-bit RGB/RGBA PNGs. Texture IDs contain no extension, slash, or traversal. Color and data directories are deliberately separate because an image handle is cached by path, not sampling color space. For roughness alone use the green channel and `metallic: 0.0`; for metallic alone put white in green to preserve the scalar roughness. Set a factor to 1 to use the full corresponding map range. A glTF-style ORM texture can use red for AO, green for roughness and blue for metallic, referenced by both fields with the same handle. Material AO affects indirect lighting and is independent of screen-space AO. The normal map uses mesh UV0, normals and generated tangents; maps do not modify geometry. Textures use the default sampler unless overridden by Bevy asset metadata. PNG loading does not generate a mip chain; compressed/mipmapped asset authoring is separate future work.

Debug builds poll material definitions once per second using real time. Invalid initial definitions or image loading failures produce a warning and magenta fallback. Later errors retain the last usable material; a definition is applied only once all its referenced images have loaded. Edit the definition or repair a missing/corrupt referenced image to recover. Texture pixel edits to an already loaded image require restarting; general texture hot reload is a later checkpoint. Restart release builds after editing. The meadow's shipped color-only materials remain unchanged.

## Experimental surface depth

Add `depth_map_texture: Some("stone_depth")` and optionally `parallax_depth_scale: 0.03` to a textured material definition. The existing linear texture directory is reused. Bevy samples the red channel; invert a conventional white-high height map before use, so black is the top and white is the deepest recess. Use a matching base color and preferably a tangent-space normal map with the same UV layout. Shallow, smoothly beveled details on planar surfaces work best. The scale is relative to UV extent, not metres. The experiment uses Bevy's parallax occlusion method with its default 16 maximum layers (angle-dependent); relief mapping was evaluated separately, not exposed as another production shader variant.

Parallax changes the texture lookup, not vertex positions, silhouettes, collision, shadows or the actual depth buffer. Very oblique views, face edges and intersecting surfaces can show stretching or discontinuities, and depth-dependent effects such as SSAO can disagree with the apparent surface. Prefer normal-only or geometric detail when these limitations matter. Do not use a material depth map for navigable terrain: the paired terrain mesh and collision work belongs to 6.02–6.04. See [decision 010](decisions/010-surface-depth.md).

## Other assets

Reserve glTF/GLB for models, PNG/KTX2 for textures and WGSL for shaders. The opt-in shader preview loads `assets/shaders/preview.wgsl` through Bevy's `AssetServer` and custom `Material` pipeline; it is not a new material-definition format. Keep plain WGSL free of preprocessor directives. Bevy 0.20.1 uses WESL for shader imports and conditional definitions. Restart after editing the preview shader (no new file watcher). See [shader probes](DEVELOPMENT.md#custom-wgsl-shader-probes). Git LFS patterns cover GLB and KTX2. Install LFS before adding those files.
