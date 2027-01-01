# Roadmap backlog

Open ideas and checks from the numbered phases. None of them is approved work. Pick from the [roadmap](ROADMAP.md) first. Finished items are in the [history](ROADMAP-HISTORY.md). Keep the IDs stable.

| Existing phase | Disposition |
| --- | --- |
| [0](ROADMAP-HISTORY.md#phase-0), [3](ROADMAP-HISTORY.md#phase-3), [4](ROADMAP-HISTORY.md#phase-4) | Completed sandbox foundations. Preserve as regressions. |
| [1](#phase-1) | 1.12 waits for 6.04. Current pointer behavior is 4.18. |
| [2](#phase-2) | Diagnostics through 2.24. Historical Git issue 2.25 is outside the engine queue. |
| [5](#phase-5) | 5.03a waits for recoverable exclusive switching. Profile presets in 5.28. |
| [6](#phase-6), [7](#phase-7), [8](#phase-8) | Existing boxes, materials and placeholder rig seed M4–M6. |
| [9](#phase-9), [10](#phase-10) | Grass, sun, shadows and fog are available. Choose additions by scene. |
| [11](#phase-11), [12](#phase-12), [13](#phase-13) | Interaction, audio and UI. Menu exists. The gameplay use of E is currently limited to the sled. |
| [14](#phase-14), [MP](ROADMAP.md#phase-mp) | Saves and private sessions. Local walking works. Public relay and cross-network tests remain open. |
| [15](#phase-15), [16](#phase-16) | Performance and demonstration scenes. The shipped winter course complements the meadow. |

## Phase 1

### Camera system

- [ ] **1.12** Prevent clipping on slopes and ridges. **Blocked by 6.04**

## Phase 2

### Development and debugging tools

- [ ] **2.25** Historical setup issue, retired from scheduling. The earlier checkout lacked writable Git metadata. The primary history now includes the diagnostics in `60214b4`. The memory, profiler, GPU timing, draw and grass sources at `28cfc59` match the saved `1383623` versions. No history import was performed or verified. Keep the saved work intact.

## Phase 5

### Graphics foundation

- [ ] **5.03a** Revisit exclusive fullscreen after a recoverable Windows mode switch is available. The winit 0.30.13 exclusive mode test returned DISP_CHANGE_FAILED and aborted on cleanup. Verify that an unsupported mode leaves the application running.
- [ ] **5.28** Profile low, medium, high and ultra presets on the same scene

## Phase 6

### Terrain and world architecture

- [ ] **6.02** Load a heightmap
- [ ] **6.03** Generate a terrain mesh from height samples
- [ ] **6.04** Generate matching terrain collision and test alignment
- [ ] **6.05** Blend terrain materials using masks
- [ ] **6.06** Place textures using slope and elevation
- [ ] **6.07** Paint terrain layers
- [ ] **6.08** Place rocks and cliffs
- [ ] **6.09** Build roads and paths
- [ ] **6.10** Define water levels and shorelines
- [ ] **6.11** Add terrain level of detail without visible cracks
- [ ] **6.12** Build terrain editing tools
- [ ] **6.14** Switch between two distinct areas at runtime
- [ ] **6.15** Load and unload chunks by distance
- [ ] **6.16** Stream assets asynchronously during travel
- [ ] **6.17** Preserve world changes across chunk unloads
- [ ] **6.18** Define named spawn locations
- [ ] **6.20** Place authored objects by asset ID
- [ ] **6.21** Apply area-specific environment overrides
- [ ] **6.22** Test separate interiors and return points
- [ ] **6.23** Evaluate coordinate precision at large distances
- [ ] **6.24** Evaluate a 512 × 512 m test region after chunk loading and profiling. The current maps use single slabs.

## Phase 7

### Asset management

- [ ] **7.02** Create an asset registry with stable IDs across asset types
- [ ] **7.03** Load models and textures asynchronously
- [ ] **7.04** Cache and reuse loaded assets
- [ ] **7.05** Provide fallback models and textures
- [ ] **7.06** Validate references and report missing files before launch
- [ ] **7.08** Extend hot reload to models and textures
- [ ] **7.09** Import GLB and glTF models with consistent scale and axes
- [ ] **7.10** Convert PNG textures to optimized KTX2 assets
- [ ] **7.11** Generate simple colliders where appropriate and allow authored overrides
- [ ] **7.12** Track asset source, license and attribution
- [ ] **7.13** Verify a large binary LFS round trip using the existing GLB and KTX2 patterns
- [ ] **7.14** Detect unused assets
- [ ] **7.15** Replace a model without changing its collider or gameplay data

## Phase 8

### Character models and animation

- [ ] **8.02** Load a rigged GLB character
- [ ] **8.03** Verify skeleton import and joint transforms
- [ ] **8.04** Standardize humanoid bone names and rest pose
- [ ] **8.05** Swap character models without changing the controller
- [ ] **8.06** Support modular clothing
- [ ] **8.07** Attach equipment to sockets
- [ ] **8.08** Customize character materials
- [ ] **8.09** Build an animation graph
- [ ] **8.10** Blend between clips without popping
- [ ] **8.11** Add idle breathing
- [ ] **8.12** Add a walking clip
- [ ] **8.13** Add a running clip
- [ ] **8.14** Add a sprinting clip
- [ ] **8.15** Animate turns
- [ ] **8.16** Blend directional locomotion
- [ ] **8.17** Animate jumping
- [ ] **8.18** Animate falling
- [ ] **8.19** Animate landing
- [ ] **8.20** Animate crouching
- [ ] **8.21** Align feet to uneven ground
- [ ] **8.22** Test inverse kinematics
- [ ] **8.23** Layer upper and lower body animations
- [ ] **8.24** Emit timed animation events without making clips authoritative for movement

## Phase 9

### Environment and vegetation

- [ ] **9.02** Support multiple grass types
- [ ] **9.03** Apply vegetation density maps
- [ ] **9.04** Animate wind
- [ ] **9.05** Displace grass around moving characters
- [ ] **9.06** Place trees
- [ ] **9.07** Place bushes
- [ ] **9.08** Place flowers
- [ ] **9.09** Place rocks
- [ ] **9.10** Place fallen branches
- [ ] **9.11** Scatter ground debris
- [ ] **9.12** Distribute objects using terrain rules
- [ ] **9.13** Verify GPU instancing
- [ ] **9.14** Scale vegetation detail with distance
- [ ] **9.15** Configure vegetation collisions independently of meshes
- [ ] **9.16** Reproduce placement from a seed
- [ ] **9.17** Switch biome visuals without rebuilding terrain

## Phase 10

### Lighting and atmosphere

- [ ] **10.04** Add sky lighting
- [ ] **10.05** Test environment maps
- [ ] **10.06** Balance indoor lighting
- [ ] **10.07** Add point lights
- [ ] **10.09** Expose lighting quality settings
- [ ] **10.11** Add clouds
- [ ] **10.12** Evaluate atmospheric scattering
- [ ] **10.14** Evaluate volumetric fog
- [ ] **10.18** Evaluate rain
- [ ] **10.19** Evaluate snow
- [ ] **10.20** Evaluate thunder and lightning
- [ ] **10.21** Test wind across vegetation and particles
- [ ] **10.22** Test wet surfaces
- [ ] **10.23** Blend weather transitions
- [ ] **10.24** Measure weather particle cost

## Phase 11

### Interaction system

- [ ] **11.01** Map a general interact action alongside the existing ride toggle
- [ ] **11.02** Detect nearby targets
- [ ] **11.03** Enforce interaction distance
- [ ] **11.04** Validate line of sight
- [ ] **11.05** Highlight the selected object
- [ ] **11.06** Display the interaction prompt
- [ ] **11.07** Choose between multiple actions
- [ ] **11.08** Support hold-to-interact and cancellation
- [ ] **11.09** Dispatch interaction events to independent plugins
- [ ] **11.10** Test a door
- [ ] **11.11** Test a switch
- [ ] **11.12** Test a pickup without implementing permanent inventory rules

## Phase 12

### Audio foundation

- [ ] **12.01** Create an audio plugin and mixer
- [ ] **12.02** Play positional 3D sounds
- [ ] **12.03** Control master volume
- [ ] **12.04** Control music volume
- [ ] **12.05** Control environmental volume
- [ ] **12.06** Control effects volume
- [ ] **12.07** Choose footsteps by surface
- [ ] **12.08** Play area ambience
- [ ] **12.09** Apply distance attenuation
- [ ] **12.10** Crossfade audio between areas
- [ ] **12.11** Test indoor and outdoor sound environments
- [ ] **12.12** Define audio assets by ID and validate missing files

## Phase 13

### User interface

- [ ] **13.02** Build a pause menu
- [ ] **13.03** Expose graphics settings
- [ ] **13.04** Expose audio settings
- [ ] **13.05** Expose control settings
- [ ] **13.06** Edit and persist keybindings
- [ ] **13.07** Expose camera settings
- [ ] **13.08** Display loading progress
- [ ] **13.09** Connect interaction prompts to the HUD
- [ ] **13.10** Test resolution-independent layouts
- [ ] **13.11** Verify ultrawide menus and HUD
- [ ] **13.12** Expose UI scaling
- [ ] **13.13** Add accessibility settings
- [ ] **13.14** Test palettes for deuteranopia
- [ ] **13.15** Pair important colors with icons or text
- [ ] **13.16** Allow customizable highlight colors
- [ ] **13.17** Verify critical information without red-green distinctions

## Phase 14

### Save and loading

- [ ] **14.02** Assign stable persistent entity IDs
- [ ] **14.03** Restore player position
- [ ] **14.04** Restore the active area
- [ ] **14.05** Persist world modifications
- [ ] **14.06** Allow modules to own their save data
- [ ] **14.07** Support multiple save slots
- [ ] **14.12** Store user preferences separately from gameplay saves

## Phase 15

### Performance and scalability

- [ ] **15.01** Record an optimized-build baseline on a repeatable route
- [ ] **15.02** Measure frustum culling
- [ ] **15.03** Evaluate occlusion culling
- [ ] **15.04** Measure mesh instancing
- [ ] **15.05** Measure texture compression
- [ ] **15.06** Tune mesh and terrain detail distances
- [ ] **15.07** Measure asynchronous loading stalls
- [ ] **15.08** Release unused assets and verify memory recovery
- [ ] **15.09** Verify physics sleeping
- [ ] **15.10** Profile spatial partitioning
- [ ] **15.11** Profile expensive ECS systems
- [ ] **15.12** Automate performance comparisons
- [ ] **15.13** Run a repeated-load memory leak test
- [ ] **15.14** Record FPS and frame-time percentiles at 3440 × 1440
- [ ] **15.15** Record peak VRAM and RAM
- [ ] **15.16** Measure initial loading time
- [ ] **15.17** Verify simulation frequency under load

## Phase 16

### Technical demonstration world

- [ ] **16.02** Forest for vegetation and performance
- [ ] **16.03** Mountain for terrain and slope limits
- [ ] **16.04** Cliff for falling and camera behavior
- [ ] **16.05** Lake for water rendering
- [ ] **16.06** River for shoreline blending
- [ ] **16.07** House with working interior transitions
- [ ] **16.08** Staircase for step handling
- [ ] **16.09** Bridge for collision and traversal
- [ ] **16.10** Cave for lighting and camera clearance
- [ ] **16.11** Training area for interactions
- [ ] **16.12** Physics playground with movable objects
- [ ] **16.13** Run the full exploration route and document reproducible regressions
- [ ] **16.14** Add a marked straight lane to the meadow for camera regression testing. Verify the player retraces the lane through successive W/S reversals and that landmarks stay legible during the turn.
- [ ] **16.15** Blend the meadow into the horizon. At spawn, press C once at 3440 x 1440 to see both outer corners of the square ground plane. Verify the corners disappear at both reference widths without changing the walkable area.
