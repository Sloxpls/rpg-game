# Where to change the sandbox

See [runtime order](ARCHITECTURE.md#runtime-order) for scheduling and the [package map](../ENGINE_MIGRATION_PLAN.md#step-2-package-move) for ownership and remaining dependencies on sandbox behavior. Run Cargo commands from the workspace root.

## Winter Valley terrain

[Streaming](../sandbox/game_app/src/wilds.rs) keeps a 9 by 9 visual window around the camera target and collision within one chunk of each player. [Land](../sandbox/game_app/src/wilds/land.rs) owns the shared seed, heights and habitat distribution. It also gives the loose snow depth and the slickness of ice, which the terrain colors show and the vehicle simulation reads through `GroundCover`. [Trails](../sandbox/game_app/src/wilds/trail.rs) store the snow that machines press down in a 12.5 cm grid per driven terrain quad. The visible surface and `GroundCover` read the same grid. [Share](../sandbox/game_app/src/wilds/share.rs) exchanges pressed snow and the sky clock between players. [Save](../sandbox/game_app/src/wilds/save.rs) stores pressed snow beside the world save. See [decision 018](decisions/018-shared-snow.md). `carve` in [wilds.rs](../sandbox/game_app/src/wilds.rs) redraws only the quads that change. [Geometry](../sandbox/game_app/src/wilds/chunk.rs) builds each chunk. [Vegetation](../sandbox/game_app/src/wilds/chunk/vegetation.rs) omits foliage on the physics side. [Mesh](../sandbox/game_app/src/wilds/chunk/mesh.rs) draws pressed snow and partitions faces. [Surface](../sandbox/game_app/src/wilds/surface.rs) generates the repeating snow and ice textures. [Sky](../sandbox/game_app/src/wilds/sky.rs) uses the [day and night clock](../sandbox/game_app/src/wilds/sky/clock.rs) for celestial motion and the camera-relative sky. Its shader and camera fog share the horizon color so distant terrain fades into the sky. [Village](../sandbox/game_app/src/wilds/village.rs) decides where villages are and how they differ, [house](../sandbox/game_app/src/wilds/village/house.rs) builds the houses into the chunks and [keeper](../sandbox/game_app/src/wilds/village/keeper.rs) adds shopkeepers and lamps. Use `village::near` for the village at a place and `village::rooms` to ask what is indoors. See [decision 024](decisions/024-villages.md). [Map](../sandbox/game_app/src/wilds/map.rs) samples the same field and caches it until the view moves. Coordinates still use engine floating point precision, so very distant travel can produce jitter.

## Current package owners

[Weather](../sandbox/game_app/src/wilds/weather.rs) schedules conditions and blends their weights. The reliable world exchange sends weather transitions with the clock and snow tracks. [Snowfall](../sandbox/game_app/src/wilds/snowfall.rs) draws falling and wind-driven snow using those weights. See [decision 022](decisions/022-winter-valley-weather.md).

| Package | Start here | Focused coverage |
| --- | --- | --- |
| [game_app](../sandbox/game_app/src/main.rs) | Plugin composition, app startup and the camera clearance bridge. [Menu](../sandbox/game_app/src/menu.rs), its [lobby](../sandbox/game_app/src/menu/lobby.rs), the [question](../sandbox/game_app/src/menu/pause.rs) that Esc asks during play, [cursor](../sandbox/game_app/src/cursor.rs) and [multiplayer](../sandbox/game_app/src/multiplayer.rs) own desktop sessions and ECS replication. [Vehicles](../sandbox/game_app/src/multiplayer/vehicles.rs) owns claims and driver simulation, and [Track](../sandbox/game_app/src/multiplayer/track.rs) plays back remote machines. [Actor setup](../sandbox/game_app/src/actors.rs) assigns lifecycle scope, authority and camera targets. | `cargo test --locked -p game_app --bin game_app` for menu, networking and collision. [meadow.rs](../sandbox/game_app/tests/meadow.rs) also covers winter riding and re-entry. |
| Winter Valley fishing | [Lakes](../sandbox/game_app/src/wilds/lakes.rs) samples the unclamped basin and identifies connected ice on first drilling. [Fishing](../sandbox/game_app/src/gear/fishing.rs) owns session holes and host bite timing. [Catch handling](../sandbox/game_app/src/gear/catch.rs) validates pulls, hits, backpack transfers and temporary drops on the host. A fresh catch stays in the session until kept or picked up. [Tackle](../sandbox/game_app/src/gear/fishing/view.rs) draws the rod and stick. [Fish models](../sandbox/game_app/src/gear/trophy.rs) show held and dropped fish. | Run the game_app binary tests filtered by `fishing`, `gear::catch`, `shared_ice_hole` and `wilds::lakes`. Run `ice_fishing_window` separately with `-- --ignored` on desktop. |
| Winter Valley inventory | [Input](../sandbox/game_app/src/gear/inventory.rs) and [grid](../sandbox/game_app/src/gear/grid.rs) share slot coordinates. The [slot rules](../sandbox/game_app/src/gear/slots.rs) validate moves on the host. | Run `cargo test --locked --workspace --bin game_app inventory_window -- --ignored` with a desktop GPU. |
| Winter Valley equipment | See [how the gear code is divided](#winter-valley-gear). [Save](../sandbox/game_app/src/gear/save.rs) owns host saves, profile binding, migration and the active session format. See [decision 016](decisions/016-world-saves.md). Items are defined in [items.ron](../content/items.ron). [Upkeep](../sandbox/game_app/src/gear/upkeep.rs) measures fuel, belt wear and damage, and draws the gauges. Its numbers are in [upkeep.ron](../config/upkeep.ron), see [decision 019](decisions/019-sled-upkeep.md). [Shop](../sandbox/game_app/src/gear/shop.rs) checks and applies trades on the host. The [village](../sandbox/game_app/src/wilds/village.rs) holds its place and buildings. See [decision 020](decisions/020-village-and-shop.md). | `cargo test --locked -p game_app --bin game_app gear::` and `cargo test --locked -p game_app --bin game_app returning_profile`. |
| [game_rpg](../games/rpg/src/lib.rs) | The RPG courtyard scene and walking input. [Desktop entry point](../games/rpg/src/main.rs). | Headless walking, jumping and wall collision. |
| [game_snowmobile](../games/snowmobile/src/lib.rs) | The snowmobile course and kinematic driving. [Desktop entry point](../games/snowmobile/src/main.rs). | Headless acceleration, braking and reverse steering. |
| [game_core](../engine/game_core/src/lib.rs) | Shared action and motion contracts, actor markers, system sets, [chunk coordinates and neighborhoods](../engine/game_core/src/grid.rs), [RON and ID helpers](../engine/game_core/src/content.rs). | ID validation. Check all consumers of a changed type. |
| [game_world](../sandbox/game_world/src/lib.rs) | `Phase`, `Area::load`, validation and `WorldPlugin`. See [area definitions](CONTENT_SYSTEM.md). | Invalid geometry, [headless load and unload](../sandbox/game_world/tests/sandbox.rs). |
| [game_input](../engine/game_input/src/lib.rs) | Stick normalization and the input sampling system set. The app owns [desktop sampling](../sandbox/game_app/src/controls.rs), [bindings](../sandbox/game_app/src/controls/bindings.rs) and [debug routing](../sandbox/game_app/src/debug_input.rs). | Physical keys, stick dead zone, pointer release and optional debug handoff. |
| [game_storage](../engine/game_storage/src/lib.rs) | `SaveFile` and `SaveLock`: safe writes, backups, damaged files and files from another version. Free of Bevy. The game decides what the bytes mean. | `cargo test --locked -p game_storage` |
| [game_player](../sandbox/game_player/src/lib.rs) | `PlayerPlugin`, `RideActions`, bounds, `spawn_guest`, walking, riding, parking and teleport. | Steering and movement without devices or physics. App tests cover the combined controller. |
| [game_camera](../engine/game_camera/src/lib.rs) | `OrbitPlugin`, `CameraTarget`, view yaw, presets, sight line and camera recovery. | Configuration and zoom. See [framing example](../sandbox/game_app/examples/camera_framing.rs). |
| [game_physics](../engine/game_physics/src/lib.rs) | Avian body creation, [settings](../engine/game_physics/src/settings.rs), [capsule controller](../engine/game_physics/src/controller.rs), [queries](../engine/game_physics/src/queries.rs) and [collider overlay](../engine/game_physics/src/debug.rs). | [Contacts](../engine/game_physics/src/contacts.rs) and [fixed-step drop tests](../engine/game_physics/tests/drop.rs). |
| [game_rendering](../engine/game_rendering/src/lib.rs) | Presentation, [asset lookup](../engine/game_rendering/src/assets.rs), [sky geometry](../engine/game_rendering/src/sky.rs) and main camera creation. Each app chooses its sky, fog, sun and startup camera with [Environment](../engine/game_rendering/src/environment.rs). [Display](../engine/game_rendering/src/display.rs) reads the window and graphics settings of a game and paces frames. See the visual modules below. | Material and quality tests plus [desktop probes](DEVELOPMENT.md#graphics-quality-probes). |
| [game_sessions](../shared/game_sessions/src/lib.rs) | Prototype lobby, input and authoritative poses. Common startup modes and [replica poses](../shared/game_sessions/src/replica.rs) for all three apps. | [RPG](../games/rpg/tests/local_session.rs) and [snowmobile](../games/snowmobile/tests/local_session.rs) host and guest tests. |
| [game_network](../shared/game_network/src/lib.rs) | Invitation format and authorization, consumer-supplied `SessionProtocol` IDs, [Iroh worker](../shared/game_network/src/transport.rs), [lobby, input and snapshot data](../shared/game_network/src/gameplay.rs). [Reliable state and commands](../shared/game_network/src/reliable.rs). No ECS dependency. | [Channel tests](../shared/game_network/tests/reliable.rs), [two-process tests](../shared/game_network/tests/two_process.rs) and [network verification](DEVELOPMENT.md#network-verification). |

## Winter Valley gear

[gear.rs](../sandbox/game_app/src/gear.rs) only registers systems and sets their order. Every feature keeps its rules, messages and tests in its own file and its drawing in a `view.rs` beside it.

| File in `gear/` | Owns |
| --- | --- |
| [world.rs](../sandbox/game_app/src/gear/world.rs) | `WorldState`, the shared state that is saved and sent. Features add their own rules to it. |
| [items.rs](../sandbox/game_app/src/gear/items.rs), [slots.rs](../sandbox/game_app/src/gear/slots.rs) | The item catalog, bags, weight and slots |
| [action.rs](../sandbox/game_app/src/gear/action.rs) | What a player can ask for, its number in messages and the feature that decides it |
| [places.rs](../sandbox/game_app/src/gear/places.rs) | Where E or F does something |
| [dealer.rs](../sandbox/game_app/src/gear/dealer.rs) and [sled_kind.rs](../sandbox/game_app/src/sled_kind.rs) | Purchases, saved garage and temporary rides. [Decision 028](decisions/028-snowmobile-garage.md) covers how the machine changes. |
| [camp.rs](../sandbox/game_app/src/gear/camp.rs), [fishing.rs](../sandbox/game_app/src/gear/fishing.rs), [shop.rs](../sandbox/game_app/src/gear/shop.rs), [upkeep.rs](../sandbox/game_app/src/gear/upkeep.rs) | The rules of one feature and the reply to the player. They do not call each other, except that the shop shares one message with the camp. |
| [input.rs](../sandbox/game_app/src/gear/input.rs), [inventory.rs](../sandbox/game_app/src/gear/inventory.rs) | Keys and mouse to one pending action |
| [session.rs](../sandbox/game_app/src/gear/session.rs) | The host runs the actions, saves and sends the state. A guest sends its action. |
| [save.rs](../sandbox/game_app/src/gear/save.rs) | The file format, older versions and who owns what |
| [hint.rs](../sandbox/game_app/src/gear/hint.rs), [grid.rs](../sandbox/game_app/src/gear/grid.rs), [icons.rs](../sandbox/game_app/src/gear/icons.rs) | The hint and the backpack window |

To add a feature, write its file, give it an action and a `Part` in `action.rs`, call it from `session.rs` and register its systems in `gear.rs`. Action numbers and the fields of `WorldState` are shared with guests, so a change there needs a new session ID. A change to the saved fields needs a new save version.

## Presentation and diagnostics

| Task | Entry point |
| --- | --- |
| Material definitions, image references, fallback and reload | [material.rs](../engine/game_rendering/src/material.rs) and [asset pipeline](ASSET_PIPELINE.md) |
| Scene scale, MSAA, texture sampling, shadows and post-processing | [display.rs](../engine/game_rendering/src/display.rs), [quality.rs](../engine/game_rendering/src/quality.rs) and [window.ron](../config/window.ron) |
| Avatar gait, riding pose and sled geometry | [avatar.rs](../sandbox/game_app/src/avatar.rs). [Soft boxes](../sandbox/game_app/src/avatar/shape.rs) are the shared building block. |
| Procedural grass geometry and culling | [grass.rs](../engine/game_rendering/src/grass.rs) |
| Custom WGSL preview | [shader_preview.rs](../engine/game_rendering/src/shader_preview.rs) and [preview.wgsl](../assets/shaders/preview.wgsl) |
| GPU timestamps, opaque commands and triangle counts | [gpu_time.rs](../engine/game_rendering/src/gpu_time.rs) and [draws.rs](../engine/game_rendering/src/gpu_time/draws.rs) under `gpu-timing` |
| F1–F5, free flight, inspection and memory | [debug.rs](../sandbox/game_app/src/debug.rs), [console.rs](../sandbox/game_app/src/debug/console.rs) and [memory.rs](../sandbox/game_app/src/debug/memory.rs) |
| CPU profiling | [profiler.rs](../sandbox/game_app/src/profiler.rs) filters ECS spans by the `game_` prefix. [profile-systems](DEVELOPMENT.md#cpu-profiling) enables debug tools. |

## Movement and camera tuning

The [movement](../config/movement.ron) and [camera](../config/camera.ron) files load at startup. Speeds are metres per second, distances are metres, pitch limits are radians down from horizontal, and sensitivity scales relative pointer motion.

The initial camera sits 20 degrees above horizontal relative to a pivot 1.8 metres above the player origin. Its sight line tilts up by 9% of the vertical field of view to keep the horizon visible and place the avatar near the lower third. Set vertical_fov_degrees between 30 and 110. The default is 60. Wider windows show more on either side while preserving vertical coverage.

Set min_distance, distance and max_distance in metres, in ascending order. zoom_step is metres per scroll step and zoom_time is the smoothing time constant in seconds. Zoom moves the camera without changing its lens.

The optional `presets` list in camera.ron adds views in cycle order after the startup view. Each entry supplies `distance` in metres and `pitch` in radians within the shared limits. Invalid entries stop startup with their zero-based index. The input adapter sends `next_camera_preset` on a C press. OrbitPlugin blends both values using zoom_time and leaves steering and FOV alone. Vertical mouse movement takes immediate control of pitch.

In movement.ron, steering_time controls how quickly velocity changes and turn_time controls stick-facing smoothing. Both use seconds and smaller values give a faster response. On foot, releasing movement uses 55% of the steering time constant. Riding has separate response values in `game_player`. The avatar blends its stride and torso motion using actual travel speed and side-steps when the travel is sideways.

In camera.ron, follow_time controls how quickly the camera swings behind the player and position_time controls how closely it tracks movement. Both are positive time constants in seconds. Smaller values tighten the response.

## Physics and camera clearance

The desktop loads `config/physics.ron` on startup. Set `fixed_hz` to an integer from 15 through 240 and `gravity` to a downward acceleration from 0 through 100 metres per second squared. The shipped values are 60 and 9.81. The player uses a 1.8 metre tall, 0.35 metre radius kinematic capsule. Movement is swept in Update using virtual frame time. Dynamic props use the fixed clock. The capsule uses the latest physics scene and keeps the configured horizontal edge margin.

Use `game_physics::SceneQuery` in systems that need the nearest solid hit. The ray and sphere methods return an entity and travel distance in metres. World geometry and dynamic props block queries. A static `TriggerZone` on a box reports `TriggerChange` messages for props without blocking sight lines. Attach a validated `ContactSurface` before body creation to override friction and restitution independently of rendering.

In PostUpdate the orbit plugin calculates a desired sight line. The application sweeps a 0.35 m sphere from the avatar pivot to the requested camera position in `CheckSightLine`. The orbit plugin retracts immediately with a 2 cm margin and uses the zoom time constant to ease back. Detached flight bypasses this step.

## Sandbox movement

On foot, W/S and A/D move along and across the character heading and never turn it. Horizontal mouse motion turns the character both at rest and in motion. On a snowmobile A/D steers instead. Vertical motion adjusts camera pitch. While `Carried`, the mouse only turns the view, which returns after one second. The app captures the cursor during focused gameplay. Holding the right mouse button releases the pointer and suspends mouse look and zoom. While aiming, stick movement does not override facing. The desktop loads physical key names and a radial stick dead zone from config/controls.ron. Keyboard movement takes priority over the strongest connected left stick. The stick magnitude beyond the dead zone scales continuously to full speed. F1 through F5 are reserved for desktop tools.

Movement settings use metres and seconds. Slow speed is 2 m/s, ordinary travel is 4 m/s and sprinting is 8 m/s. The launch speed is 5 m/s. Air control scales steering response to 22 percent by default. The physics adapter keeps a 0.35 m radius and changes capsule height from 1.8 to 1.2 m when crouching. An upward sweep checks headroom before standing.

The controller section of physics.ron limits slopes to 45 degrees, steps to 0.25 m and downward snap to 0.18 m by default. GroundContact exposes the surface normal, headroom and movement state. The visual rig reads those states and eases back from a landing over the next few frames. MovingPlatform on a box takes a constant translation velocity in m/s. Rotation and network synchronization remain outside this controller.

## Snowmobile

Engine audio uses the generic playback and mixer adapter in `engine/game_audio`.
The sandbox's `snowmobile_audio.rs` owns mount/startup/loop sequencing and reads
vehicle telemetry without changing physics. See [Spitfire audio](SPITFIRE_AUDIO.md)
for local processing, completion semantics, regression tests and `config/audio.default.ron`.

The area supplies the mounted start. The app spawns a ridden `Snowmobile` entity for each player and maps controls to actions. `game_player` handles mounting, riding, braking and parking for any number of machines. Use the `Snowmobiles` parameter to ask whether a player rides or can mount. The app's [riding bridge](../sandbox/game_app/src/riding.rs) passes the controls to the engine's [vehicle simulation](../engine/game_physics/src/vehicle.rs) and reports speed, ground contact, track slip and ski height back. See [decision 017](decisions/017-vehicle-physics.md). The sandbox avatar plugin poses the rider and draws the sled. A rider carries `Carried`, which pauses the walking controller. On a guest, the host's snapshots create the machines.

- Edit [snowmobile.ron](../config/snowmobile.ron) and restart to change mass, springs, dampers, grip, engine, brake, rider balance and how the machine copes with ice and deep snow. Units are kg, N, W, metres and seconds. The code is split by topic under `engine/game_physics/src/vehicle/`: `settings.rs` reads and checks the file, `ground.rs` handles snow and ice, `belt.rs` the engine and brake, `balance.rs` the rider and `body.rs` parking and outside moves. `vehicle.rs` joins them in one fixed step. The `snowmobile` block in `config/movement.ron` holds only the ski angle, the steering response and how fast the rider shifts weight.
- `sandbox/game_app/src/controls.rs` reads the held `reverse` binding from `config/controls.ron`. The timer, direction, braking and steering response live in `sandbox/game_player/src/snowmobile.rs`. Parking clears the gear and timer. Select a gear once per press after one second of game time.
- `sandbox/game_app/src/avatar/sled.rs` owns the ski pivots, tread loop, reverse lamps and a fixed pool of 240 cosmetic snow clumps per sled. Tread travel uses signed displacement plus track slip. The skis follow the ground height that the simulation reports. Keep suspension contacts in `game_physics` and their visuals in the rig. Remote poses carry steering but omit slip and individual suspension heights. [Model binding](../sandbox/game_app/src/avatar/sled/model.rs) animates each imported rig and removes its procedural fallback once ready. See [Blender export](ASSET_PIPELINE.md#blender-snowmobiles).

## Adding a feature

Start in the package that owns the state. Use a plugin when the behavior needs independent registration. A crate makes sense when it keeps dependencies isolated or gives the feature its own testable boundary.

The workspace discovers `engine/*`, `sandbox/*`, `games/*` and `shared/*`. Place engine adapters in `engine/` and Winter Valley rules and composition in `sandbox/`. A Bevy adapter inherits the workspace version and enables only the needed features. A plain Rust library can omit Bevy, as `game_network` and `game_storage` do. `game_app` composes engine and sandbox packages. The games compose engine packages and the shared session adapter. The adapter depends on core and the Bevy-free transport. Engine and sandbox feature packages can depend locally only on `game_core`. Put composition tests under [game_app/tests](../sandbox/game_app/tests/) or beside private app systems.

Review any lockfile diff, update this map and run the [checks](DEVELOPMENT.md#full-verification). Revisit the [dependency check](../tools/check-architecture.ps1) and CI together when introducing another application or a new presentation package.
