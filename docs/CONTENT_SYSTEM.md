# Area definitions

Copy content/areas/test.ron to a new lowercase ID and change its id to match the filename stem. Select the ID in game_app via Area::load. Restart after edits.

Each object requires center (world coordinates), size (full positive extents), material (stable ID) and dynamic (boolean). Y points up. The test slab spans Y = -0.4 to 0. A unit cube should settle near Y = 0.5.

Unknown fields, missing data, nonfinite coordinates, nonpositive extents, empty lists and invalid IDs fail startup. Material files resolve separately so visual errors can recover.
