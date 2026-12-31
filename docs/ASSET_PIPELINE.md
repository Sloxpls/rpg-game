# Assets

Use lowercase ASCII letters, digits and underscores for stable IDs. The renderer maps sample to assets/materials/sample.ron. Store three normalized sRGB channels as a tuple, for example (0.25, 0.55, 1.0). Objects with the same ID share a handle.

Debug builds poll once per second. Invalid initial data produces a warning and magenta fallback. Later errors retain the last usable color. Correct the file to recover. Restart release builds after editing.

Reserve glTF/GLB for models, PNG/KTX2 for textures and WGSL for shaders. The sandbox only loads material tuples. Git LFS patterns cover GLB and KTX2. Install LFS before adding those files.
