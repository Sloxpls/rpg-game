# Architecture

[Winter Valley](../README.md) runs as one Bevy application. The [engine packages](../engine/) hold shared contracts and adapters. The [sandbox packages](../sandbox/) own the desktop app, player and world. The private-session code shared by the prototypes lives under [shared/](../shared/). See [decision 013](decisions/013-engine-boundaries.md) for why they are separated.

## Dependency direction

```text
game_app
  ├─ game_core
  ├─ game_world, game_player, game_physics ──→ game_core
  ├─ game_camera, game_rendering ────────────→ game_core
  └─ game_input, game_audio, game_network, game_storage   (no local dependencies)

game_app, game_rpg, game_snowmobile ──→ game_sessions
                                          └─ game_core, game_network

game_rpg, game_snowmobile ──→ game_core, game_physics

game_app, game_rpg, game_snowmobile ──→ game_desktop
                                          ├─ game_core, game_camera, game_physics, game_rendering
                                          └─ game_sessions
```

Arrows represent Cargo dependencies. [game_app](../sandbox/game_app/src/main.rs) composes plugins and connects features that cannot import each other. For example, `game_desktop` reads the desired camera sight line from `game_camera`, queries `game_physics` and returns an obstruction distance. Camera tests can omit both Avian and rendering.

[game_core](../engine/game_core/src/lib.rs) holds the shared action and motion contracts, actor markers, scheduling sets and RON helpers. The sandbox phase is defined by `game_world`, session identity by `game_app`, and ride actions by `game_player`. The [dependency check](../tools/check-architecture.ps1) enforces package edges and headless dependency limits. It cannot tell whether a shared type belongs to a game.

## Standalone composition

The [RPG courtyard](../games/rpg/src/lib.rs) and [snowmobile course](../games/snowmobile/src/lib.rs) each spawn their own scene and publish a `MotionRequest` before the engine resolves capsule movement. The RPG consumes `Actions` for walking and jumping. The snowmobile owns a throttle, steering and brake sample and an acceleration model. Each desktop entry point samples its own keys and chooses its sky. [game_desktop](../shared/game_desktop/src/lib.rs) starts the window, camera, renderer, sound and lobby from the settings in the game's folder, see [decision 030](decisions/030-shared-desktop-startup.md) and [Start a new game](NEW_GAME.md). Their headless builds use the same gameplay plugins with synthetic input and exclude the camera and rendering dependencies.

The prototypes share the [session adapter](../shared/game_sessions/src/lib.rs) for their lobby and host-authoritative actor updates. Each provides a spawn function and interprets the common control sample. Winter Valley keeps its own actor selection, mounted controls and update order. All three use [replica poses](../shared/game_sessions/src/replica.rs) for host snapshots, sequence checks, initial placement and visual smoothing. Each game gives the Bevy-free worker its own `SessionProtocol` ID. The [temporary portal](../tools/dev-portal.ps1) launches one game and mode per process.

The engine supplies [square grid math](../engine/game_core/src/grid.rs) and [sky geometry](../engine/game_rendering/src/sky.rs). Winter Valley chooses the cell size, streaming radii, clock, weather and shader. Desktop apps choose a local directory and the [shared asset library](ASSET_PIPELINE.md#shared-desktop-assets) before installing the asset plugin.

The sections below describe Winter Valley.

## Who owns each update

| State | Writer | Consumers |
| --- | --- | --- |
| Desktop phase, selection and session lifetime | `game_app::menu` and the multiplayer adapter | World, input routing, cursor and scoped entities |
| Box transform at spawn, `BoxSize`, `BodyKind`, `SurfaceMaterial`, walkable and mounted start | `game_world` | Physics, player spawner, material and grass systems |
| Local `Actions` and `RideActions` | Sandbox desktop bindings or an injected provider, then optional sandbox debug routing | Orbit, steering and guest input sampling use `Actions`. Only local riding uses `RideActions`. |
| `ViewYaw`, `ManualYawDelta`, `VerticalFov` | Orbit plugin | Steering and guest input sampling use yaw. Presentation uses FOV. |
| Facing and requested movement | `game_player` for simulated actors | Controller, chase camera and avatar |
| `Snowmobile` entity: rider, gear, ski angle and machine pose | `game_player` for local machines, the multiplayer adapter for machines driven elsewhere | Riding bridge, equipment prompts and sled rig |
| Capsule position and `GroundContact` | `game_physics` for simulated actors | Steering, camera, animation, HUD and host snapshots |
| Active model, owned sleds and test rides | `gear::dealer` on the host, stored in `WorldState` | Riding bridge (hull and driving profile), sled rig and world save. See [decision 028](decisions/028-snowmobile-garage.md). |
| Reindeer and the owner who chases you | `wilds::wildlife` and `wilds::pursuit` on each computer. They are not sent to other players, and `NpcSnowmobile` keeps the owner's machine out of mounting, fuel and wear. | Bevy renderer and the local rider |
| Dynamic prop transforms | Avian in `game_physics` | Queries and rendering |
| Admitted participants, input and pose packets | `game_network` worker | Desktop menu and multiplayer adapter |
| Actor mapping, `RemoteControl` and guest replica poses | Multiplayer adapter with player spawning helpers | Host steering, guest camera and avatars |
| Main camera transform | Presentation at creation, then orbit or detached debug flight | Bevy renderer |
| `GroundCover` (loose depth and slickness at a point) | Winter Valley's terrain and marked routes, from the world seed, plus driven snow | Vehicle simulation. Without it the ground is firm. |
| `Environment` (sky, fog, sun, sky light, startup camera pose) | App composition before startup, with engine defaults as fallback | Presentation reads it once at startup |
| Winter Valley sky clock | The local world in singleplayer and the host in multiplayer | Guests advance between reliable phase samples. The sky, lighting, and fog read the resulting time. |
| Winter Valley weather | The local world in singleplayer and the host in multiplayer | Guests receive reliable transition snapshots and blend locally. The sky, distance fog, sunlight, and snowfall read the same weather weights. |
| Avatar rig, visual animation state and visible sled | Sandbox avatar plugin | Bevy renderer |

Shape, body and material descriptors are independent. An invisible collider needs no material. A visual box can omit `BodyKind`. The current area loader supplies both. Respawn to change the box shape. Material reload changes renderer resources while preserving body geometry.

## Runtime order

1. **Startup.** `build_app` loads window settings and calls `build_area` with `wilderness` and `assets`, which adds the streamed terrain. Tests pass the ID of an authored area instead. The desktop menu sets `Phase::Menu` and gates the `ReadActions` set. Without that menu, `WorldPlugin` advances the initial `Loading` state to `Sandbox`. Entering the sandbox spawns the loaded area.
2. **PreUpdate.** After Bevy device input, the app handles cursor capture and Escape before `ReadActions`. Desktop input samples controls, then optional debug routing can consume them. Orbit reads the result and publishes steering references. The physics adapter attaches bodies to eligible boxes.
3. **Fixed simulation.** [PhysicsSettings](../engine/game_physics/src/settings.rs) configures the fixed clock and downward gravity. The shipped values are 60 Hz and 9.81 m/s². Vehicles apply suspension, grip and engine forces in `FixedUpdate`. Avian advances rigid bodies and the adapter reports trigger changes in `FixedPostUpdate`. A frame can contain zero or several fixed steps.
4. **Update.** In network play the app synchronizes participants, samples guest input and interpolates replicas before `SpawnPlayer`. Newly walkable geometry supplies the local spawn. In `PreparePlayer` the app selects the camera target, scopes the actor to the sandbox phase and applies the mounted start or the session identity. It marks guest replicas with `ExternalMotion` before the controller attaches capsules. Both steps complete before `SteerPlayer`. Steering computes displacement using virtual frame time. After capsule resize, the controller schedules `LimitPlayerMotion` for consumer adjustments before collision resolution. Winter Valley registers nothing there, because a ridden machine is a rigid body and its rider skips the controller. Without the controller, steering applies bounded horizontal movement directly. The renderer builds visual geometry from descriptors.
5. **PostUpdate.** The host publishes player poses to its worker. `PlaceSnowmobiles` joins riders and machines. A guest then samples its input and the host hands machines over and publishes them. Chase computes the desired camera position, the app checks `CheckSightLine`, then orbit resolves the obstruction. The avatar and sled rig read those poses. Camera and avatar work finish before transform propagation.

The avatar selects an in-place clip from the resolved player pose, ground contact and mount state. On the Spitfire it follows the machine transform. After Bevy evaluates the clip, the avatar adjusts the shoulders and arms to follow the steering. The authored pose and hand adjustments affect the visible skeleton only.

The local wardrobe reads the player's preferences. The host accepts a wardrobe request for its authenticated sender and includes the equipped jacket, headwear, pants, gloves and boots in the shared equipment state. Remote avatars use that state for mesh visibility, including when a guest joins an ongoing session.
6. **Exit.** `DespawnOnExit` removes scoped area and player entities. Their visual children follow. Snowmobiles and their snow particles have their own exit markers. The network adapter clears `NetworkPlay` and guest samples. Returning to the menu drops the session, clears actions and unpauses virtual time. Re-entry uses the loaded area and opens the world save again.

### Input and camera ownership

The orbit plugin publishes `ViewYaw` for camera-relative stick input and `ManualYawDelta` for deliberate horizontal mouse movement. Opposite stick directions across gaps shorter than 150 ms preserve the steering axis. Reversals delay automatic follow by 150 ms. Automatic yaw is capped at 240°/s and does not steer the keyboard-driven character. For a `Carried` player horizontal mouse movement is a glance relative to the machine and never steers it.

During F4 free flight the debug input adapter takes the action sample and leaves neutral controls for the player. The app replaces `MainCamera` with its private `Detached` marker. On return it restores the marker before the chase plugin runs. Detached flight uses real time and can move while the simulation is paused.

Winter Valley places snowmobile riders before the camera reads their pose. The first-person view places the camera at the local actor's standing, crouching or seated eye height. The avatar system uses that view's actor ID to hide the local model until chase or detached flight resumes.

### Riding and walking

The [world loader](../sandbox/game_world/src/lib.rs) marks the walkable surface with `SnowmobileStart`. The [app](../sandbox/game_app/src/actors.rs) spawns a `Snowmobile` ridden by the new local player in singleplayer and on the host. The multiplayer adapter adds one for each guest. The [player's riding module](../sandbox/game_player/src/riding.rs) owns parking, remounting and mounted steering. Each `Snowmobile` is its own entity and its `Transform` is the pose of the machine. The machine records its rider, so it never carries two players. Dismounting leaves it in place, clears steering velocity and requests a step to the side. Mounting takes the nearest free machine within two metres. A machine whose rider disappears stays where it was and becomes free. The machine always carries its rider, who has the `Carried` marker so the walking [controller](../engine/game_physics/src/controller.rs) skips them. The [riding bridge](../sandbox/game_app/src/riding.rs) connects each machine to the engine's [vehicle simulation](../engine/game_physics/src/vehicle.rs), which runs in `FixedUpdate` with smoothing between steps. `ExternalMotion` on a machine means that another computer simulates it. See [decision 017](decisions/017-vehicle-physics.md). The [avatar plugin](../sandbox/game_app/src/avatar.rs) builds the visible sled on that entity.

### Private sessions

Singleplayer starts no endpoint. Hosting or joining starts the Iroh and Tokio worker. `game_app` owns the clipboard, menu, session handoff and mapping from authenticated session IDs to entities. [game_network](../shared/game_network/src/lib.rs) owns invitation validation, admission, bounded lobby state and datagrams. The ECS adapter exchanges bounded samples through short mutex guards.

- The host simulates its local player and every guest on foot. Guest actors on the host carry `RemotePlayer` and `RemoteControl`. They use the normal steering and capsule systems.
- On a guest, all players carry `ExternalMotion`, except the local one while it drives. Steering and controller attachment skip them. The first pose snaps into place and later poses blend toward the latest sample. Each desktop follows its own `CameraTarget`.
- The [vehicle adapter](../sandbox/game_app/src/multiplayer/vehicles.rs) lets the driver's computer simulate its machine. The host raises a claim number at every change of driver and ignores poses with an older number. It refuses impossible jumps by raising the claim, which returns the driver to the last accepted pose. Others play the poses back 100 ms late on the [driver's clock](../shared/game_sessions/src/playback.rs) for even motion.
- Mounting and stepping off are reliable commands. A guest stands still after stepping off until the host confirms.
- Equipment uses the [reliable channel](decisions/015-session-channels-and-vehicles.md). Guests send commands, the host applies them and publishes the shared state when it changes.
- Pressed snow travels as commands from drivers and as ordered messages from the host, which checks every stroke. See [decision 018](decisions/018-shared-snow.md).
- The driver's computer measures fuel, wear and damage and reports them once a second. The host keeps the values in the shared state. See [decision 019](decisions/019-sled-upkeep.md).
- Inputs and full snapshots travel at 20 Hz. This cadence is independent of the physics tick. Stale sequences are rejected and missing input becomes neutral after 500 ms. A pose transmits ID, position, rotation and crouch. Animation stays local.
- Only the host saves the world. A guest is recognized by a lasting identity and gets its pack, money and sleds back. See [decision 016](decisions/016-world-saves.md).
- Collisions between players, replicated props and prediction of walking are not implemented. See [decision 012](decisions/012-local-host.md) and [MP.04 verification](DEVELOPMENT.md#network-verification).

## Adding a capability

Start in the [owning module](MODULES.md). Use a plugin for independent registration and a crate when it isolates dependencies or tests. Give each field one writer per mode. Name the producer and consumer sets when ordering matters within a frame. Test the transition between modes, especially for replicas and free flight.

Keep simulation usable with synthetic controls and no window, audio device, renderer or live network. Keep Avian behind the physics adapter and visual file resolution in rendering. For shared gameplay, first identify the concrete behavior each game needs. Leave tuning, rules and content with the consumer. See [decision 002](decisions/002-feature-boundaries.md) for the current plugin boundaries.

