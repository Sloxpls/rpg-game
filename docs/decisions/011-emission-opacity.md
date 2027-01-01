# Emission and opacity (5.26-5.27)

Extend the renderer-owned material definition and palette rather than creating a new shader or asset system. Map nonnegative, finite linear RGB emission (bounded to 10000 per channel) and optional sRGB emissive images to Bevy 0.20.1's `StandardMaterial`. The bound keeps authored values within a practical HDR range. The default is black emission with no image, and exposure weighting stays at Bevy's default. Emission affects surface appearance, and the existing HDR/bloom setting can create glow; no extra lights or global illumination are generated.

Map scalar opacity and the explicit `opaque`, `mask(cutoff)`, and `blend` modes to Bevy's base-color alpha and alpha modes. Use straight-alpha PNGs in the existing color directory. The texture's alpha is linear even when its RGB channels use sRGB decoding. Opaque defaults preserve legacy tuples and the existing meadow. The mask threshold is expressed in 0..1 and is compared to the effective alpha, including the scalar multiplier. Other blend modes, alpha-to-coverage, double-sided material configuration, and transmission/refraction are outside this batch.

## Tradeoffs

- Constant emission changes a material uniform. Textured emission adds a GPU color sample/bandwidth; optional bloom reuses the already existing post-process and retains its separate performance cost.
- Cutouts use GPU alpha thresholding and can write depth for surviving fragments. Masked surfaces can cost extra fragment/depth/shadow sampling relative to opaque solids; prefer them over blending when gradual transparency is unnecessary.
- Blending uses the transparent phase, with sorting on the CPU and potentially more GPU overdraw and blending traffic. Intersecting surfaces can sort incorrectly, and blended materials do not behave like opaque depth/shadow surfaces.
- The palette adds no new per-frame processing beyond its existing pending-image checks and debug refresh. Reuse its stable material handles and wait for every referenced image, including emissive maps, before updating an existing material. Missing/invalid edits must retain the previous material. No physics or terrain dependency is introduced; collision stays independent of visual alpha.

The desktop surface probe compares an unlit-looking dark reference, uniform emission and mapped emission, then opaque, masked and blended panels in front of contrasting backing surfaces. It exercises native rendering, HDR with and without bloom, 75% scaled rendering, the three camera presets, and debug reload from mask through a missing/invalid edit to a valid glowing blend and back to a legacy tuple. Reload probes also verify unchanged material handles and physics ray intersections.
