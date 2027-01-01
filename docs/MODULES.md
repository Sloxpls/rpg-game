# Where to change the game

| Change | Owner | Entry point |
| --- | --- | --- |
| Register or replace a feature | game_app | src/main.rs |
| Window size and title | game_app | config/window.ron |
| Shared ECS contracts and content helpers | game_core | src/lib.rs and src/content.rs |
| Area loading and spawn data | game_world | Area, WorldPlugin and content/areas |
| Keyboard or mouse mappings | game_input | DesktopInputPlugin |
| Movement speed and edge margin | game_player | PlayerPlugin and config/movement.ron |
| Third-person view and look sensitivity | game_camera | OrbitPlugin and config/camera.ron |
| Collision bodies and Avian configuration | game_physics | SimulationPlugin |
| Meshes, materials, lights, fog and main camera creation | game_rendering | PresentationPlugin |
| Material definition validation, image references, fallback/reload | game_rendering | src/material.rs; assets/materials and assets/textures |
| Avatar model and gait | game_rendering | AvatarPlugin in src/avatar.rs |
| Scene resolution, MSAA, texture sampling, directional shadows, SSAO, HDR, tone mapping, bloom, grading, exposure, depth of field and motion blur | game_rendering | Quality and PresentationPlugin; startup values in config/window.ron |
| Grass geometry, density and visibility checks | game_rendering | GrassPlugin in src/grass.rs |
| Opt-in custom WGSL preview and compilation diagnostics | game_rendering | ShaderPreviewPlugin in src/shader_preview.rs; assets/shaders/preview.wgsl |
| GPU timestamps and readback | game_rendering | GpuTimerPlugin in src/gpu_time.rs (gpu-timing feature) |
| Opaque draw commands and triangle counts | game_rendering | src/gpu_time/draws.rs |
| Debug command dispatch and inspection | game_app | src/debug/console.rs |
| Debug HUD and free flight | game_app | DebugPlugin in src/debug.rs |
| Process RAM, GPU allocations and adapter memory | game_app | src/debug/memory.rs |
| Debug shortcuts and control routing | game_input | DebugInputPlugin in src/debug.rs |
| Avian collider visualization | game_physics | ColliderDebugPlugin in src/debug.rs |

The movement and camera files load at startup. Speeds are metres per second, distances are metres, pitch limits are radians down from horizontal, and sensitivity scales relative pointer motion. Material settings and texture references can reload during a debug run; loaded texture pixel edits still need a restart.

The camera sits 20 degrees above the horizontal through a pivot 1.8 metres above the ground. Its sight line tilts up by 9% of the vertical field of view to keep the horizon visible and place the avatar near the lower third. Set vertical_fov_degrees between 30 and 110. The default is 60. Wider windows show more on either side while preserving vertical coverage.

Set min_distance, distance and max_distance in metres, in ascending order. zoom_step is metres per scroll step and zoom_time is the smoothing time constant in seconds. Zoom moves the camera without changing its lens.

The optional `presets` list in camera.ron adds views in cycle order after the startup view. Each entry supplies `distance` in metres and `pitch` in radians within the shared limits. Invalid entries stop startup with their zero-based index. The input adapter sends `next_camera_preset` on a C press. OrbitPlugin blends both values using zoom_time and leaves steering and FOV alone. A vertical drag takes immediate control of pitch.

In movement.ron, steering_time controls how quickly velocity changes and turn_time controls stick-facing smoothing. Both use seconds and smaller values give a faster response. Braking takes 55% of the steering time constant. The avatar blends its stride and torso motion using actual travel speed.

In camera.ron, follow_time controls how quickly the camera swings behind the player and position_time controls how closely it tracks movement. Both are positive time constants in seconds. Smaller values tighten the response.

## Adding a feature crate

1. Create a package under crates. Cargo discovers it through the workspace glob.
2. Inherit Bevy with workspace = true. Request only the additional features the crate uses. Reference game_core if shared data is needed.
3. Export a Bevy plugin and keep its systems, assets and local state private. Cover it in isolation. Put cross-feature tests under crates/game_app/tests.
4. Add its path dependency to crates/game_app/Cargo.toml and register it in game_app/src/main.rs. Run Cargo to update Cargo.lock and review its diff.
5. Update this map and run the [checks](DEVELOPMENT.md).

CI checks the local dependency direction and rejects new GPU or window dependencies in the headless build. If a new feature needs rendering, keep its visual adapter in game_rendering unless an explicit architecture decision changes that boundary.

## CPU profiling

The optional `profile-systems` feature installs a tracing layer from `game_app/src/profiler.rs` during logger setup. It requires debug tools and enables ECS spans only. Normal builds omit the layer. See [CPU profiling](DEVELOPMENT.md#cpu-profiling).

## Physics and camera clearance

The desktop loads `config/physics.ron` on startup. Set `fixed_hz` to an integer from 15 through 240 and `gravity` to a downward acceleration from 0 through 100 metres per second squared. The shipped values are 60 and 9.81. The player uses a 1.8 metre tall, 0.35 metre radius kinematic capsule. Movement is swept in Update using virtual frame time. Dynamic props use the fixed clock. The capsule uses the latest physics scene and keeps the configured horizontal edge margin.

Use `game_physics::SceneQuery` in systems that need the nearest solid hit. The ray and sphere methods return an entity and travel distance in metres. World geometry and dynamic props block queries. A static `TriggerZone` on a box reports `TriggerChange` messages for props without blocking sight lines. Attach a validated `ContactSurface` before body creation to override friction and restitution independently of rendering.

In PostUpdate the orbit plugin calculates a desired sight line. The application sweeps a 0.35 m sphere from the avatar pivot to the requested camera position in `CheckSightLine`. The orbit plugin retracts immediately with a 2 cm margin and uses the zoom time constant to ease back. Detached flight bypasses this step.

### Sandbox movement

Keyboard A/D uses turn_degrees_per_second (150 by default). W/S drives along the character heading. Horizontal mouse motion turns the character both at rest and in motion. Vertical motion adjusts camera pitch. The app captures the cursor while focused. Holding the right mouse button releases the pointer and suspends mouse look and zoom. While aiming, stick movement does not override facing. The desktop loads physical key names and a radial stick dead zone from config/controls.ron. Keyboard movement takes priority over the strongest connected left stick. The stick magnitude beyond the dead zone scales continuously to full speed. F1 through F5 are reserved for desktop tools.

Movement settings use metres and seconds. Slow speed is 2 m/s, ordinary travel is 4 m/s and sprinting is 8 m/s. The launch speed is 5 m/s. Air control scales steering response to 22 percent by default. The physics adapter keeps a 0.35 m radius and changes capsule height from 1.8 to 1.2 m when crouching. An upward sweep checks headroom before standing.

The controller section of physics.ron limits slopes to 45 degrees, steps to 0.25 m and downward snap to 0.18 m by default. GroundContact exposes the surface normal, headroom and movement state. The visual rig reads those states and eases back from a landing over the next few frames. MovingPlatform on a box takes a constant translation velocity in m/s. Rotation and network synchronization remain outside this controller.

## Snowmobile

The area supplies the mounted start. game_input maps controls to actions and game_player handles riding, braking and parking. game_physics sweeps the existing controller and checks clearance in the direction of travel. game_rendering poses the rider and draws the sled. A parked sled has no separate physics body.

- Edit the `snowmobile` block in `config/movement.ron` and restart. Speeds are in m/s, response times in seconds (smaller means quicker), ski travel in degrees and turn rate in radians/s. The defaults preserve the previous speeds of 16 m/s forward and 6 m/s in reverse.
- `game_input` reads the held `reverse` binding from `config/controls.ron`. The timer, direction, braking and steering response live in `game_player/src/snowmobile.rs`. Parking clears the gear and timer. Select a gear once per press after one second of game time.
- `game_rendering/src/avatar/sled.rs` owns the ski pivots, tread loop, reverse lamps and a fixed pool of 40 snow particles per sled. Tread travel uses signed displacement after collision resolution. The skis and tread are visual parts without individual contact bodies. Keep future suspension contacts in `game_physics` and their visuals in the rig.
