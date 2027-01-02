# Terrain from a height map

For a game with a fixed landscape. Winter Valley computes its endless ground from a seed instead, see [modules](MODULES.md#winter-valley-terrain).

```rust
let map = HeightMap::load("content/terrain/hills.ron")?;
commands.spawn((
    Terrain(Arc::new(map)),
    SurfaceMaterial("slate".into()),
    Transform::from_xyz(-64., 0., -64.), // the first corner
));
```

`SimulationPlugin` adds the collision and `PresentationPlugin` the picture. Both use the same triangles, and `HeightMap::height` gives the ground at any point without a physics query. Despawning the entity removes everything.

## Files

`hills.ron` describes the map, and `hills.r16` beside it holds the heights: unsigned 16 bit, little endian, row by row from north (-Z) to south. Terrain editors export this as R16 or RAW.

```ron
(columns: 129, rows: 129, spacing: 1.0, lowest: 0.0, highest: 24.0)
```

Columns and rows are a multiple of 32 plus 1, such as 129, 513 or 1025. `spacing` is the distance between two samples in metres. `lowest` and `highest` are the heights of the values 0 and 65535. `HeightMap::from_fn` makes a map from code.

An area in `content/areas` can name one with `terrain: Some((map: "hills", material: "slate"))`. Players then start in its middle.

## Detail

The map is drawn in patches of 32 × 32 cells. Patches within 1.5 patch widths of the camera show every sample, and each doubling of the distance halves the detail. Where two levels meet, the finer side skips points, so both end in the same points and no gap can open. The collision always has every sample.

A map of 1025 × 1025 samples builds its collision in 0.45 s in a release build on a Ryzen 9 7900X.

## Limits

- The entity must not be rotated or scaled.
- There is one material for the whole map. Blending by height, slope or mask is open in 6.05 and 6.06.
- The collision is a triangle mesh. Avian 0.8 has a smaller shape for height maps, but spheres pass through it, which put the camera up to 5.5 m under the ground.
- Slopes that almost face away from the sun can show thin shadow stripes, see 10.26 in the [backlog](ROADMAP-BACKLOG.md).

`cargo test --locked -p game_app --bin game_app terrain_probe -- --ignored` saves pictures as `target/terrain-*.png`.
