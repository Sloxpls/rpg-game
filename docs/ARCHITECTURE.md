# Architecture

The sandbox is one executable assembled from Bevy plugins. Each feature crate can depend on game_core. Only game_app combines features. The two presentation-only plugins for grass and the placeholder avatar stay in game_rendering because they share its dependencies and can be registered separately.

## Ownership

| Data | Writer | Readers |
| --- | --- | --- |
| Desktop phase transitions | game_app menu | WorldPlugin and state-scoped systems |
| Private endpoint, invitation authorization, connection status, lobby and pose/input datagrams | game_network worker | game_app menu and multiplayer adapter |
| SessionPlayer, RemotePlayer, Replica, RemoteControl | game_app multiplayer and game_player spawn | game_player, game_physics, game_camera, game_rendering |
| Area entities | game_world | State-scoped entities and systems |
| BoxSize and Walkable | game_world | Player spawner |
| BoxSize and BodyKind | game_world | Avian adapter |
| BoxSize and SurfaceMaterial | game_world | Mesh, material and grass systems |
| Actions | One input provider | Camera and player |
| ViewYaw and ManualYawDelta | Orbit plugin | Camera and player |
| VerticalFov | Orbit plugin at startup | Presentation plugin sets the perspective lens |
| Player facing and requested displacement | Player steering | Physics controller |
| Player position and ground normal | Capsule controller in game_physics | Camera, avatar and debug HUD |
| MainCamera transform | Orbit plugin after initial setup | Bevy renderer |
| Physics body transforms | Avian | Bevy renderer |
| Limb transforms | Avatar plugin | Bevy renderer |

The visual and physical descriptors are separate components. An invisible collider needs no material. A visual box can omit BodyKind. Area files currently produce both. Treat descriptors as spawn data and respawn the entity to change its shape. Material settings and texture references use the separate renderer-owned asset reload path. Bevy uploads images; game_world only supplies the stable material ID.

## Lifecycle

1. game_app reads configuration, loads the area and registers the plugins in one place. The desktop starts in Menu with gameplay input disabled. Singleplayer requests Sandbox. Without the desktop menu, WorldPlugin advances Loading to Sandbox automatically. OnEnter spawns the area's objects.
2. In PreUpdate, the desktop adapter publishes one Actions sample in ReadActions after Bevy input processing. The camera publishes horizontal drag in radians through ManualYawDelta. ViewYaw supplies camera-relative stick steering. Opposite stick directions share the same steering axis across gaps shorter than 150 ms. Reversals delay automatic follow by 150 ms and automatic yaw is capped at 240 degrees per second. The physics adapter attaches bodies to eligible boxes.
3. In Update, the player plugin creates a controller on a newly added Walkable and computes displacement. Keyboard drive follows the character. The player integrates held turn input over time and adds manual yaw once per unpaused frame while aiming, including at rest. Automatic camera follow never feeds back into keyboard steering. ControllerPlugin attaches the capsule between SpawnPlayer and SteerPlayer. After steering it resolves displacement against the scene. When that plugin is absent, the standalone controller applies the bounded movement directly. The rendering systems build meshes and grass from visual descriptors.
4. In PostUpdate, the camera eases toward the player position and turns behind their facing direction unless manual orbit is held. Avatar animation uses actual distance traveled. Both update before transform propagation.
5. Leaving Sandbox despawns the area and player through DespawnOnExit. Their visual children follow automatically. Re-entering spawns the current Area resource again.

A missing device adapter leaves Actions available to tests or alternate input providers. A missing orbit plugin leaves yaw at zero. A missing renderer leaves the controller and physics fully testable.

## Private connection prototype

The desktop starts networking only in Host Game or Paste & Connect. game_network owns an Iroh endpoint and Tokio runtime on a dedicated worker thread. The menu reads status and lobby snapshots, transfers the session into gameplay without rebinding, and cancels the worker on return to the menu. The headless crate owns invitation parsing, versioned ALPN, authorization, a bounded eight-player roster and validated gameplay datagrams. game_app owns the operating-system clipboard, session lifecycle and the mapping from connection-assigned IDs to ECS actors.

The host and guest share the existing walking controller contract: host guest actors have RemoteControl and use the same movement and Avian adapter as the local actor. A guest desktop creates pose-only Replica actors, including its own local actor; steering and physics attachment ignore replicas. The camera follows the player without RemotePlayer, while the existing AvatarPlugin presents every Player. Input samples and bounded full pose snapshots travel at 20 Hz on encrypted QUIC datagrams. A monotonically increasing sequence rejects stale updates; absent peer inputs become neutral after 500 ms. A guest smooths authoritative transforms without extrapolation. Network mode does not spawn snowmobiles until MP.10. Physics props and collisions between peers are outside MP.07-08.

Singleplayer never creates an endpoint. Network I/O is outside the frame loop; the ECS adapter only copies bounded data under short mutex guards. All rendering uses the same Bevy GPU path irrespective of connectivity.

## Extension rules

The optional debug plugin lives at the desktop composition boundary. Its input adapter consumes the current Actions sample during free flight and leaves neutral controls for the player. The camera trades its MainCamera marker for a private Detached marker until F4 restores it, so the flight and chase systems never both drive it. Avian owns collider outlines. The desktop tool draws a separate scale grid on the walkable slab. The headless packages keep graphics features disabled when built without game_app.

Start with a private module in the feature that owns the behavior. Give it a plugin when it needs independent registration. Create a crate when it benefits from a separate dependency graph or isolated tests. Add a shared type to game_core only when independent crates need to agree on it. Prefer one writer per field and schedule the consumer after the producer when both run in the same frame.

For example, to replace the avatar, register another visual plugin that adds children to entities marked Player. Keep the rig and animation state private to that plugin. To add a gamepad, implement the existing Actions contract in game_input. Select one writer or combine devices there.

See [module map](MODULES.md) and [decision 002](decisions/002-feature-boundaries.md).
