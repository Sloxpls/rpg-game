# Area definitions

Copy content/areas/test.ron to a new lowercase ID and change its id to match the filename stem. Select the ID in game_app via Area::load. Restart after edits.

Each object requires center (world coordinates), size (full positive extents), material (stable ID) and dynamic (boolean). Y points up. The test slab spans Y = -0.4 to 0. A unit cube should settle near Y = 0.5.

Unknown fields, missing data, nonfinite coordinates, nonpositive extents, empty lists and invalid IDs fail startup. Material files resolve separately so visual errors can recover. The area stores only a material ID; PBR values and texture IDs live in [material definitions](ASSET_PIPELINE.md#textured-materials) owned by game_rendering.

The default meadow marks one static slab with walkable: true. Its X and Z extents must each be at least two metres. The player plugin spawns the walker at the top centre. The edge margin defaults to 0.6 metres in config/movement.ron. If a margin exceeds the available half extent, movement on that axis is limited to the centre.

The world exports shape, body type and material as distinct components. The grass plugin decorates objects with the grass material. Changing the material leaves the walking boundary and rigid body unchanged.

A material depth map is an optional surface-appearance effect, not a terrain heightmap. Actual terrain height samples must drive matching render geometry and collision (6.02–6.04).
