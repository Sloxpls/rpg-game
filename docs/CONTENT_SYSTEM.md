# Sandbox content

[game_app](../sandbox/game_app/src/main.rs) reads the settings in [config/](../config/) and selects `winter` in `build_app`. [Area::load](../sandbox/game_world/src/lib.rs) reads `content/areas/<id>.ron` relative to the workspace root. It validates the ID before opening the file, decodes RON and checks the geometry. The desktop selects a single area at startup. Returning to the course respawns the same loaded data.

| Fixture | What it exercises |
| --- | --- |
| [winter](../content/areas/winter.ron) | 120 × 120 m slab, pitched hills, walls and markers. Mounted start in singleplayer. Network sessions spawn walkers. |
| [meadow](../content/areas/meadow.ron) | 100 × 100 m grass slab with an on-foot start. Camera, debug and rendering regression scene. |
| [test](../content/areas/test.ron) | Static floor and pillar, dynamic cube and no player spawn. The floor top is at Y = 0. A unit cube rests near Y = 0.5 m. |

## Authoring an area

Copy a fixture to another lowercase file in `content/areas/` and set `id` to the filename stem. The [ID helper](../engine/game_core/src/content.rs) accepts nonempty strings of lowercase ASCII letters, digits and underscores. Use `meadow` as a starting point for walking. To exercise a new area, pass its ID to `build_area` in a test or approved app change. There is no runtime area picker.

Use a nonempty `objects` list. Distances are metres. +Y is up. At the initial player heading, forward is −Z and right is +X.

| Object field | Contract |
| --- | --- |
| `center` | Required finite world-space XYZ coordinates. |
| `size` | Required full XYZ extents, finite and strictly positive. |
| `material` | Required valid ID. The renderer resolves [material definitions](ASSET_PIPELINE.md#textured-materials). |
| `dynamic` | Required boolean. Selects a static or dynamic body. |
| `walkable` | Defaults to false. At most one object can set this flag. It must be static, level and at least 2 m across on both X and Z. |
| `snowmobile` | Defaults to false. Allowed only on the walkable slab. Network mode suppresses the mounted start. |
| `pitch_degrees` | Defaults to zero. Rotation about X from −45° through 45°. Collision and rendering use the same transform. |

Unknown fields, missing required values, ID mismatches and invalid geometry fail loading. The generic `read_ron` helper only reads and decodes. Use the owning loader when testing semantic validation.

## Spawn and ownership

The slab determines the spawn at its top center and the horizontal bounds. [Movement settings](../config/movement.ron) inset each edge by 0.6 m by default. Excessive margin collapses that axis to its center. Other static boxes can support the capsule without being spawn slabs.

The world creates separate shape, body and material descriptors. The grass plugin decorates boxes with the `grass` material. Contact friction and restitution are supplied separately through `ContactSurface` in physics. The current RON object format has no physical material field. A color, normal or depth texture cannot change collision or grip.

The [package move](../ENGINE_MIGRATION_PLAN.md#step-2-package-move) preserved the root data folders and package-relative test paths. The [RPG courtyard](../games/rpg/src/lib.rs) and [snowmobile course](../games/snowmobile/src/lib.rs) select their own authored geometry and package-local palettes. Introduce versioned profiles when a real object requires them. Use stable IDs for persistent objects and keep runtime transforms and session IDs separate from definitions.

## Verification

Run `cargo test --locked -p game_core -p game_world` and `cargo test --locked -p game_app --test meadow`. Exercise valid data, malformed syntax, an invalid value with useful context, cleanup and re-entry. Use the [winter drive](DEVELOPMENT.md#winter-drive-smoke-test) for visible course changes.
