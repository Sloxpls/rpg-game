# Engine and games roadmap

**M1.01 Â· Package move verified.** Five packages now live in `engine/` and four in `sandbox/`. The [package map](../ENGINE_MIGRATION_PLAN.md#step-2-package-move) describes what each package still owns. Winter Valley remains the playable sandbox.

**M1.04 Â· Developer portal and local private sessions verified.** The temporary portal launches all three games. The RPG and snowmobile prototypes share a lobby and host-authoritative session adapter. Winter Valley retains its existing session flow. MP.04 remains open. The owner reports a working internet session and the forced public-relay test now passes. The path type between two networks was not recorded.

**M1.05 and M1.06 Â· Engine and transport independence verified.** Each app supplies its own scene environment and session protocol ID. Adding a game needs no change to the engine or the shared transport.

**Version 0.1 of Winter Valley is the active list.** [V0.1.1](#version-01) is verified. [V0.1.2](#version-01) is verified. [V0.1.3](#version-01) is verified locally. [V0.1.4](#version-01) is verified locally. [V0.1.4a](#version-01), [V0.1.4b](#version-01), [V0.1.4c](#version-01) [V0.1.4d](#version-01) and [V0.1.4f](#version-01) are verified locally. [V0.1.5](#version-01) was verified locally in parallel. [V0.1.4e](#version-01) is verified locally for the Spitfire presentation. [V0.1.6](#version-01) is verified locally, which completes the list. The next step requires owner approval. The engine milestones below support it and are chosen when a step needs them.

[Architecture](ARCHITECTURE.md) Â· [Module map](MODULES.md) Â· [Development checks](DEVELOPMENT.md#full-verification) Â· [Decision 013](decisions/013-engine-boundaries.md) Â· [Existing checkpoints](#existing-checkpoints)

**Winter Valley lighting verified locally.** [Phase 10](#phase-10) covers the shared day and night cycle, darker nights, and the speed-sensitive snowmobile headlight.

## How we work

1. This file is the single checklist. Select the first open step in [version 0.1](#version-01). Use the linked existing IDs for its detailed work. Keep IDs stable. Earlier commits titled M1 and M2 refer to the original camera and debug work, now recorded in phases 1 and 2.
2. Before implementation, propose one small batch with IDs, scope, dependencies, risks, observable pass conditions and expected cost. Recommend the least expensive suitable model available in the user's environment, reasoning effort and whether a switch would help. Wait for owner approval. Setup, review and planning do not complete implementation checkpoints.
3. Follow [AGENTS.md](../AGENTS.md) and the [shared Git workflow](DEVELOPMENT.md#shared-git-workflow). Start clean and pull with rebase. Preserve local changes. If blocked, record the prerequisite ID or external condition and what will prove it resolved. Revisit it when available.
4. Add regression coverage for behavior changes. Run the required checks and relevant smoke tests. Give new issues a stable ID, reproduction steps and a verification goal. Keep failed or untested work open. A passing desktop test cannot prove a headless dependency boundary.
5. Update verified boxes, phase index and header together. Review and stage only the intended changes, commit, pull with rebase, recheck affected changes and push normally. Report the commit, failures and skipped checks. Obtain separate approval for the next batch.

## Version 0.1

The goal is a complete loop for two players over the internet. Each drives to the same lake, drills, catches fish, brings them to a village, sells them, buys equipment and can continue later from a save. See [Game design](GAME_DESIGN.md). Hunting, building, weather and dynamic prices come after 0.1.

- [x] **V0.1.1** Send inventories and commands over a reliable channel, separate from poses. Keep equipment working for host and guest, serve late guests and carry more than 640 bytes.
- [x] **V0.1.2** Make the snowmobile its own object instead of a part of the player. Keep the current driving, parking and remounting unchanged.
- [x] **V0.1.3** Give each player a snowmobile in multiplayer, simulated by its driver. Covers MP.10. Test simultaneous mount requests and departure while driving.
- [x] **V0.1.3a** Improve the look of Winter Valley with light, sky, snow, ice, trees and softer shapes. Requested by the owner. Keep the terrain shape and collision unchanged.
- [x] **V0.1.4** Add a lasting player identity, items with individual properties and a versioned world save that includes the seed. Keep a departing guest's belongings. Covers MP.13 and the needed parts of phase 14.
- [x] **V0.1.4a** Simulate the snowmobile as a machine with weight, suspension, side grip and a driven track. Test slopes, jumps, walls, long turns and real terrain.
- [x] **V0.1.4b** Give ice, packed snow and powder their own grip and resistance. Add a snow depth to the whole world that machines sink into.
- [x] **V0.1.4c** Leave visible tracks that pack the snow and change later driving. Allow getting stuck.
- [x] **V0.1.4d** Share changed snow between players and store it in the world save.
- [x] **V0.1.4f** Keep track spin and skids realistic, lean and carve in deep snow, and steer machines without the mouse.
- [x] **V0.1.4e** Export a Blender snowmobile and load it in Winter Valley. Animate skis, handlebars and wheels, retain procedural fallback and verify the existing simulation and multiplayer views.
- [x] **V0.1.4g** Give snowmobiles fuel, a wearing drive belt and damage, with spares to carry and a service point at the camp. Requested by the owner.
- [ ] **V0.1.4h** Spitfire audio: synchronize startup and idle, clean up on dismount, process seamless engine loops and expose persistent audio gains. See [audio verification](SPITFIRE_AUDIO.md).
- [x] **V0.1.5** Give lakes an identity and depth, drill holes and catch one species. Make the bite and hook setting feel immediate.
- [ ] **V0.1.6** Add two more species, a village and a shop with fixed prices.

**V0.1.1 verification.** On Windows, 100 workspace tests and the architecture, headless and lint checks passed. New tests cover 64 KiB of state, a late guest, 600 ordered commands from two guests and an oversized command that disconnects only its sender. Both local multiplayer window probes and the winter drive passed. The forced public-relay test also passed with both processes on one computer. Two separate networks were not tested with this build. At this step multiplayer equipment lasted only for the session.

**V0.1.2 verification.** On Windows, 103 workspace tests and the architecture, headless, feature and lint checks passed. New tests cover two players mounting one machine in the same frame, choosing the nearest free machine and a rider who disappears. The winter drive covers driving, reverse, parking and remounting. Its positions stayed within 0.1 mm of the previous build and its screenshots differed no more than two runs of that build. Both local multiplayer window probes passed. Multiplayer started on foot without machines until V0.1.3.

**V0.1.3 verification.** On Windows, 111 workspace tests and the architecture, headless, feature and lint checks passed. Two complete headless games on a local connection with 80 ms of added delay in each direction cover immediate guest steering, a refused jump, stepping off while rolling, two players reaching for one machine and leaving at full speed. Other tests cover playback with uneven packets, old claims, a full world and damaged packets. Both multiplayer window probes and the winter drive passed. Packet loss and two separate networks were not tested with this build. The prototypes use new session IDs because the shared packet format changed.

**V0.1.3a verification.** On Windows, 115 workspace tests and the architecture, headless, feature and lint checks passed. Captures of the start, spruce, pine, birch, shore and lake views were inspected, and the winter drive and both multiplayer window probes passed. GPU time on an RTX 3060 at 1280 Ã— 720 in an optimized build went from 0.8â€“1.3 ms to 1.1â€“1.4 ms. Building a wooded chunk in a development build went from about 2.5 ms to 7â€“9 ms, so streaming now builds one chunk per frame instead of two. Slower graphics cards were not tested.

**V0.1.4 verification.** Local Windows tests restored the original guest's auger after restarting the host and connecting a different profile in the same slot. The guest wrote no world file. Tests also cover a non-default terrain seed, individual weight and condition, version 1 migration, autosave, locking and recovery. See [decision 016](decisions/016-world-saves.md). Persistent IDs cover players and items. Other entities and player positions remain open.

**V0.1.4a verification.** On Windows, 132 workspace tests and the architecture, headless, feature and lint checks passed. Engine tests cover settling and holding on slopes, acceleration, braking, long turns at four speeds, a jump, a wall, a slope that is too steep, parking without terrain and smooth motion at 240 FPS. Eight machines crossed the streamed terrain for 20 seconds at full throttle without sinking or flying off. The slow-connection multiplayer game, the winter drive and both multiplayer window probes passed. The feel has not been judged by a person yet. Two separate networks and packet loss were not tested with this build.

**V0.1.4b verification.** On Windows, 140 workspace tests and the architecture, headless, feature and lint checks passed. On flat ground the shipped machine reaches 12.2 m/s in two seconds on packed snow, 4.0 on bare ice and 3.5 in deep snow. Top speeds are 24, 23 and 14 m/s. It stops from top speed in 47 m on packed snow and 91 m on ice. Tests also cover recovery from a slide on ice, a slope in deep snow and the spread of snow over the map. Captures of packed snow, deep snow and ice were inspected. The winter drive and both multiplayer window probes passed. The feel has not been judged by a person yet.

**V0.1.4c verification.** On Windows, 153 workspace tests and the architecture, headless, feature and lint checks passed. In a test on real terrain a machine reached 7 m/s after three seconds in fresh deep snow and 19 m/s in its own track. Tests also cover banks, lake ice, redrawing near and far tracks, digging in on a slope, backing out and a full turn in level deep snow. Captures of ruts, banks, snow clumps and the stuck hint were inspected. The winter drive and both multiplayer window probes passed. The feel has not been judged by a person yet.

**V0.1.4d verification.** On Windows, 159 workspace tests and the architecture, headless, feature and lint checks passed. Two complete headless games drive in deep snow over a real local connection and end with identical tracks. A third player who joins afterwards gets all of them, and they remain after the host restarts. Other tests cover strokes and quads in any order, impossible strokes, damaged, foreign and newer files, saving in the background and a guest that stops reading. A generated 10 km drive takes 435 kB on disk. The winter drive, fishing, inventory, sled model, debug and both multiplayer window probes passed. Two separate networks and sessions with more than three players were not tested with this build.

**V0.1.4f verification.** On Windows, 161 workspace tests and the architecture, headless, feature and lint checks passed. Simulated full-throttle turns in 0.3 and 0.9 m of loose snow went from as much as 20 m/s of track spin and skids past 90 degrees to less than 4 m/s and 12 degrees, leaning 15 to 24 degrees inwards. Fresh deep snow gives 4.2 m/s after two seconds and 13 m/s at most. Other tests cover the free view and its return. Captures of deep-snow turns were inspected. The winter drive, fishing, inventory, sled model, debug and both multiplayer window probes passed. The feel has not been judged by a person yet.

**V0.1.6 verification.** On Windows, 171 workspace tests and the architecture, headless, feature and lint checks passed. In a headless game over a real local connection a guest sells a fish, buys a jig and finds the same money after both restart, while another guest starts with none. Other tests cover species by depth, every trade and refusal, invalid prices and fish, the map marker, and a level, dry village with free access to the counter for six seeds. Captures of the village, shop window and map were inspected. All seven window probes passed. Nobody has yet played the whole loop by hand between two separate networks. See [decision 020](decisions/020-village-and-shop.md).

**V0.1.4g verification.** On Windows, 166 workspace tests and the architecture, headless, feature and lint checks passed. In a complete headless game over a real local connection a guest burns fuel, stops with an empty tank and gets the same worn machine back after both restart. Other tests cover consumption, every item, the service point, migration of older saves, invalid settings and the force of a wall impact. Captures of the gauges, warnings and service point were inspected. All seven window probes passed. The numbers have not been tuned by playing a long trip. See [decision 019](decisions/019-sled-upkeep.md).

**V0.1.4e verification.** Workspace tests, lint, independent headless builds and the no-default-features check passed. Blender 5.3.1 exported the Spitfire 340. An invalid root preserved the last good GLB. The Windows 1280 x 720 Vulkan probes on an RTX 3060 showed the imported model, a missing-file fallback, mounting and dismounting, and both local multiplayer views. The [export guide](ASSET_PIPELINE.md#blender-snowmobiles) describes the visual fit and static belt. No physics or network formats changed.

**V0.1.5 verification.** On Windows, 123 workspace tests passed. Two local games shared one drilled hole and landed separate perch. Tests cover lake identity, depth, missing gear, range, early and late strikes, duplicate commands and pack capacity. The 1280 x 720 fishing probe showed the bite and a 443 g catch. Both multiplayer window probes and the winter drive passed. Holes last for the session. Perch use the existing saved item weight to derive length. Separate networks and public relays were not tested.

## Phase index

| Milestone | Outcome | Status and related work |
| --- | --- | --- |
| M0 | [Audit](../ENGINE_MIGRATION_PLAN.md#step-1-audit) and [boundary proposal](decisions/013-engine-boundaries.md) | Review complete. |
| M1 | [Workspace and consumer boundaries](#m1-workspace-and-consumer-boundaries) | M1.01â€“M1.08 verified. Each prototype runs independently and uses the common private-session code. |
| M2 | [Physics validation](#m2-through-m5-simulation) | Extend phase 3 with measurements and missing cases. |
| M3 | Reusable mechanics | Compare with current winter driving. Requires M2 evidence. |
| M4 | Object definitions and characters | Build from 4, 6, 7 and 11. |
| M5 | Terrain and traction | 6.02â€“6.04 unlock 1.12. See 9 and 16 for test scenes. |
| M6 | [Presentation and shared gameplay](#m6-through-m9-products-and-tools) | V0.1.4e verified Blender sled presentation. Phase 10 verified the shared sky and snowmobile headlight locally. Select from 5, 7â€“13 as real game slices need them. |
| M7 | Saves and networked simulation | 14 and [MP](#phase-mp). MP.13 verified locally for seed, equipment and woodpile. MP.04 remains open before MP.09â€“10. |
| M8 | [Independent game slices](#game-directions) | Winter Valley V0.1.5 verified locally through ice fishing. Trade and upgrades remain open. Design approval required for each slice. |
| M9 | Optimization and tooling | 2, 5.28, 15 and 16. Measure throughout development. |

## M1 workspace and consumer boundaries

- [x] **M1.01** Move the existing packages according to the [move map](../ENGINE_MIGRATION_PLAN.md#step-2-package-move). Preserve source bytes, package names, 14 local edges, features, lockfile, fixtures and launch commands. Compare metadata and all [acceptance checks](../ENGINE_MIGRATION_PLAN.md#acceptance) before and after the move. No new game entry points in this batch.
- [x] **M1.02** Isolate sandbox policy in separately reviewed pieces. Start with riding. Prove walking without sled state and unchanged winter steering, braking, obstacle clearance, parking, remounting and re-entry. Keep menu state, game-specific bindings, roster policy and concrete visuals with the consumer. Verify per-mode ownership in [Architecture](ARCHITECTURE.md).
- [x] **M1.03** Prove independent composition. Launch minimal RPG and snowmobile consumers separately with their own startup and content selection. Neither may depend on the other or the sandbox. Retain the sandbox, test an invalid dependency edge and demonstrate simulation without desktop plugins. Update the checker and CI alongside new composition roots.
- [x] **M1.04** Add a temporary developer portal that selects a game and mode. Launch separate host and guest windows from the portal. Reuse private sessions for both prototypes, preserve the Winter Valley session flow, reject cross-game invites and verify host authority, guest movement and disconnects.
- [x] **M1.05** Let each app choose its sky, fog, sun and startup camera pose. Keep the current values as engine defaults. Prove an unchanged appearance in all three apps.
- [x] **M1.06** Let each app supply its session protocol ID so that a new game needs no transport change. Keep the three existing IDs byte for byte and reject invitations from another game.
- [x] **M1.07** Give the engine one package for safe save files and use it for the Winter Valley world and its pressed snow. Keep file names, formats and behavior. Add a checklist to `AGENTS.md` for where new code belongs.
- [x] **M1.08** Move window and graphics settings into the engine. Each app supplies its own `config/window.ron`. Keep the look and startup window of all three apps.

**M1.01 verification on Windows against `f96d0b8`.** All 44 Rust files, the lockfile, configuration, content and assets matched by hash. After normalizing paths, Cargo reported the same nine packages, 14 targets, 14 local dependencies and features. Workspace, architecture, headless and feature checks passed before and after the move. Both runs passed 73 regular tests and all ten desktop probes run separately, including local host and guest windows. Both launchers worked.

All nine winter positions and parked states, 30 camera measurements and six framing images matched exactly. Live overlays and session startup varied with timing. The public-relay diagnostic stays separate under MP.04.

**M1.02 riding batch.** The sandbox player owns mounted controls and parking in its riding module. The app supplies sled clearance between capsule resize and motion resolution. A headless regression test walks across uneven ground with no sled state, even with ride input. The desktop winter probe matched all nine recorded positions, parked states and course screenshots from M1.01.

**M1.02 mounted spawn, bindings and visuals batch.** The app converts the area's mounted start into player sled state before steering in singleplayer. The app also owns the existing desktop bindings and the avatar and sled rig. Headless checks covered first-frame mounting, re-entry and co-op walking. The winter probe matched all nine recorded poses, parked states and course screenshots from the previous batch. Both local multiplayer window probes passed.

**M1.02 phase, session and action batch.** The world owns the sandbox phase. The app owns session identity, actor scope, camera selection and debug input. The sandbox player owns ride actions. The engine consumes shared movement and camera actions plus an external-motion marker. Headless walking and riding tests and both local co-op window probes passed. All nine winter samples and screenshots, six camera reference images and 30 camera measurements matched the baseline.

**M1.03 verification.** The RPG courtyard and snowmobile course each built separately and opened a 1280 Ã— 720 window from outside the repository root. Both responded to keyboard input and exited cleanly. Their independent headless tests passed, and the dependency checker rejected four sample edges covering game-to-sandbox, cross-game and reverse dependencies. Winter Valley's nine recorded positions, parked states and screenshots matched M1.02. Both local multiplayer window probes passed.

**M1.04 verification.** On Windows, the portal opened RPG singleplayer and separate snowmobile host and join windows. It opened Winter Valley directly in singleplayer, and Escape returned to the normal menu. Direct local host-and-guest tests for both prototypes verified authority, guest movement and disconnect cleanup. A wrong-game invite was rejected. Winter Valley's host and guest desktop probes passed, and the nine winter drive samples matched M1.03. Public relays are tracked separately.

**M1.05 and M1.06 verification.** On Windows, captures of the RPG courtyard and snowmobile course, all six framing images and the first three winter captures matched the previous build. Later winter captures and positions varied between two runs of the previous build, and the new build stayed within a similar range. Workspace, architecture, headless and feature checks passed, along with both local multiplayer window probes. A client with a different protocol ID was rejected. Old and new builds were not connected to each other, and public relays remain under MP.04.

**M1.08 verification.** On Windows, captures of the RPG courtyard and snowmobile course matched the previous build in every sampled pixel, with the same titles and window sizes. A changed size and render scale took effect in the snowmobile course. Workspace, architecture, headless and feature checks passed, along with all seven Winter Valley window probes and two quality probes.

## M2 through M5 simulation

- [ ] **M2.01** Record a repeatable headless baseline. Fix inputs, tick count, scene size, hardware and tolerances. Reuse drop, friction, bounce, high-speed wall, slope and platform tests. Compare tick cost and results at different display rates.
- [ ] **M2.02** Add mass, force, torque, joint drift, spring sag and damping decay scenarios. Identify modeling or solver limits before changing backends.
- [ ] **M3.01** Compare a contact-based chassis against the sandbox on a fixed route. Measure acceleration, braking, hill climbing, flight, landing and response to a shifted load. Keep the existing driving test available for comparison.
- [ ] **M3.02** Demonstrate a second assembly reusing suspension and contact behavior with different geometry and tuning. Check reaction forces and grip limits.
- [ ] **M4.01** Load and validate a versioned object profile. Reject malformed content and invalid references. Spawn two instances with independent runtime state.
- [ ] **M4.02** Exercise interaction, mount, dismount and a rider or cargo mass change. Verify the effect on motion and restore on removal. Reuse 11.01â€“11.12 where applicable.
- [ ] **M5.01** Complete matching terrain geometry and collision in 6.02â€“6.04, then revisit camera clipping in 1.12. Test the same slope and ridge from both directions.
- [ ] **M5.02** Compare snow, ice and hard ground on the same route. Measure slip and stopping distance. Bound any sinkage prototype and verify the visual surface follows physical state.

## M6 through M9 products and tools

- [ ] **M6.01** Exercise common input, rendering and positional audio in both consumers. Use one concrete action or item transaction in each before extracting shared gameplay. Keep game rules local.
- [ ] **M7.01** Verify round-trip saves, format migration and recovery from corrupt data with stable IDs. Build on 14.01â€“14.12. The local host owns world saves.
- [ ] **M7.02** Extend the [walking prototype](#phase-mp) to replicated props and vehicles after MP.04. Run a headless host with two clients under simulated delay and loss. Verify authority, late join and ownership changes. Keep offline singleplayer independent.
- [ ] **M8.01** After design approval, demonstrate the [fantasy RPG slice](#fantasy-rpg) without adding RPG rules to the engine.
- [ ] **M8.02** After design approval, demonstrate the [snowmobile slice](#snowmobile-game) without introducing fishing or trade rules into the engine.
- [ ] **M9.01** Use the [performance targets](#performance-targets-to-validate) and phase 15 measurements to select one bottleneck. Compare the same build profile and route before and after a fix. Keep tools that help reproduce the result.

## Game directions

These are proposed tests of the architecture. Confirm rules and scope with the owner before gameplay work. Winter Valley is the main game and follows [Game design](GAME_DESIGN.md). A small playable experiment can inform a milestone before the entire engine is complete.

### Fantasy RPG

Explore a small area, pick up and equip an item, cast a projectile, defeat one opponent, gain experience, trade with an NPC and reload progress. The game defines spells, damage, leveling, items, characters and prices. Reuse collision queries, movement, presentation and storage.

### Snowmobile game

Mount, cross a hill, lose and recover grip on ice, reach a lake, fish, carry the catch to town, sell it and buy an upgrade. The game defines the route, machine tuning, fishing rules, catch values and upgrades. Reuse validated physical parts and the same interaction and storage facilities where they fit. Winter Valley currently exercises driving, walking, drilling and perch fishing.

## Existing checkpoints

The numbered phases retain their original scope, IDs and verification history. Use the milestone index above for priority. A completed experiment proves only the behavior described. Open ideas remain candidates, including weather, large maps, exclusive fullscreen and advanced animation.

| Existing phase | Disposition |
| --- | --- |
| [0](#phase-0), [3](#phase-3), [4](#phase-4) | Completed sandbox foundations. Preserve as regressions. |
| [1](#phase-1) | 1.12 waits for 6.04. Current pointer behavior is 4.18. |
| [2](#phase-2) | Diagnostics through 2.24. Historical Git issue 2.25 is outside the engine queue. |
| [5](#phase-5) | 5.03a waits for recoverable exclusive switching. Profile presets in 5.28. |
| [6](#phase-6), [7](#phase-7), [8](#phase-8) | Existing boxes, materials and placeholder rig seed M4â€“M6. |
| [9](#phase-9), [10](#phase-10) | Grass, sun, shadows and fog are available. Choose additions by scene. |
| [11](#phase-11), [12](#phase-12), [13](#phase-13) | Interaction, audio and UI. Menu exists. The gameplay use of E is currently limited to the sled. |
| [14](#phase-14), [MP](#phase-mp) | Saves and private sessions. Local walking works. Public relay and cross-network tests remain open. |
| [15](#phase-15), [16](#phase-16) | Performance and demonstration scenes. The shipped winter course complements the meadow. |

## Phase MP

Part of M7. Keep singleplayer offline and simulation on the local host. The prototype uses Iroh with optional relaying. Verify the [cross-network and clipboard checks](DEVELOPMENT.md#network-verification) before MP.09â€“10. Confirm relay terms before release.

- [x] **MP.01** Reuse 13.01 for the desktop main menu. Verify pointer and keyboard navigation, visible focus and exit.
- [x] **MP.02** Route Singleplayer into winter and back. Verified clean re-entry and cursor ownership. The initial Host and Join notices were replaced by the MP.03â€“08 session screens.
- [x] **MP.03** Prototype Iroh outside the frame loop. Test a host and guest in two processes, shutdown, version mismatch and connection failure.
- [ ] **MP.04** Copy and paste a self-contained invitation with a temporary token. Test direct and relayed connections across networks without router changes. Reject malformed, expired or revoked invitations. Never export private keys or log tokens.
- [x] **MP.05** Show a private lobby with host, capacity and connected players. Verify full lobby rejection and departure.
- [x] **MP.06** Assign session player IDs and authorize actions by connection. Test duplicate names and spoofed inputs.
- [x] **MP.07** Simulate guest movement on the host. Verify two independent players, inputs and cameras.
- [x] **MP.08** Replicate authoritative snapshots and interpolate remote poses. Test late join and stale updates.
- [ ] **MP.09** Replicate physics objects and collisions. Compare both clients after impacts.
- [x] **MP.10** Synchronize snowmobile steering, parking and ownership. Test simultaneous mount requests.
- [ ] **MP.11** Add input prediction and reconciliation. Measure correction and traffic under latency, jitter and packet loss.
- [ ] **MP.12** Handle disconnect, timeout and authenticated reconnect without duplicate actors. End the session when the host quits.
- [x] **MP.13** Integrate phase 14 versioned host saves. Verify reload with stable IDs and guests unable to overwrite the world.
- [ ] **MP.14** Run extended direct and relay sessions with 2, 4 and 8 players. Record frame time, bandwidth, relay policy and supported capacity.

**Verification (2027-01-01):** MP.03 and MP.05-08 passed separate-process direct QUIC transport, protocol/version and authorization rejection, eight-participant lobby capacity, unique IDs and action validation, two independent Bevy player controllers/cameras, departure and late-join snapshots, and stale-update rejection. Host and guest desktop captures and the singleplayer winter regression passed on RTX 3060/Vulkan. MP.04 remains open: invitation expiry/revocation and the direct loopback path passed, but the explicit forced public-relay diagnostic returned `Failed(NoAddress)` and the configured public relay hostnames did not resolve in the execution environment. Verify actual clipboard sharing, direct internet and relay connectivity on two separate networks before closing MP.04. No router mapping was enabled.

## Phase 0

### Modular architecture

- [x] **0.01** Build the Rust workspace with pinned Bevy and Avian versions and a tracked lockfile
- [x] **0.02** Compose independent plugins in game_app
- [x] **0.03** Share ECS data through game_core and keep Avian in game_physics
- [x] **0.04** Separate device input, player movement and camera behavior
- [x] **0.05** Keep visual assets separate from area data
- [x] **0.06** Load validated RON configuration
- [x] **0.07** Run headless tests and enforce dependency boundaries in CI
- [x] **0.08** Document module ownership and the development workflow

## Phase 1

### Camera system

- [x] **1.01** Pull the camera back to an 8 m default orbit
- [x] **1.02** Show the horizon during normal exploration
- [x] **1.03** Frame the character near the lower third
- [x] **1.04** Set vertical FOV through configuration
- [x] **1.05** Zoom smoothly with the wheel or touchpad
- [x] **1.06** Clamp zoom to configurable limits
- [x] **1.07** Smooth camera rotation and position
- [x] **1.08** Follow the player automatically and preserve a held direction
- [x] **1.09** Added right-drag orbit and configurable sensitivity. See 4.18 for current capture behavior.
- [x] **1.10** Improve reversing. Fixed a camera jump at 30 FPS and unintended steering on S to W. Verified W to S to W and rapid alternation at 30, 60 and 144 FPS. A scripted game run confirmed straight travel and camera recovery.
- [x] **1.11** Keep the camera out of walls and restore its distance smoothly after clearing a corner.
- [ ] **1.12** Prevent clipping on slopes and ridges. **Blocked by 6.04**
- [x] **1.13** Handle obstructions between the avatar and camera, including narrow doorways.
- [x] **1.14** Press C to cycle smoothly through default, overview and close views. Verified invalid settings, held-key behavior and heading preservation in tests. Checked the full cycle in the rendered meadow at 1280 Ã— 720.
- [x] **1.15** Compared 3440 x 1440 with 2560 x 1440 using the [GPU framing check](DEVELOPMENT.md#camera-framing). All three presets matched within 0.1 pixel at startup, both zoom limits, during right-drag and after release.

## Phase 2

### Development and debugging tools

- [x] **2.01** Display FPS
- [x] **2.02** Display average frame time
- [x] **2.03** Count entities
- [x] **2.04** Display player coordinates
- [x] **2.05** Display player velocity
- [x] **2.06** Draw Avian colliders and the ground reference grid
- [x] **2.07** Detach and restore the camera without moving the player
- [x] **2.08** Toggle the overlay and allow builds without debug tools
- [x] **2.09** Profile CPU time by system. Verified [CPU-side timings](DEVELOPMENT.md#cpu-profiling) in two consecutive meadow windows and tested aggregation and reset with Bevy systems.
- [x] **2.10** Show [GPU frame time](DEVELOPMENT.md#gpu-frame-time) in F1. Verified RTX 3060 timestamps, the unsupported path and CPU fallback for grass culling. All six camera preset screenshots matched the baseline.
- [x] **2.11** Display [game RAM, GPU allocations and adapter VRAM](DEVELOPMENT.md#memory-readings) in F1. Verified the RTX 3060 readout, invalid driver output and unavailable counters.
- [x] **2.12** Report [opaque multi-draw calls and draw commands](DEVELOPMENT.md#opaque-draws) in F1. Verified 2 calls and 10 commands on the RTX 3060 and unavailable counters without indirect drawing.
- [x] **2.13** Report opaque triangle counts after culling. Verified 78,108 triangles at spawn and 58,608 after walking in the 1280 x 720 meadow.
- [x] **2.14** Display grounded state.
- [x] **2.15** Toggle mesh wireframes independently of colliders
- [x] **2.16** Inspect a selected entity and its components
- [x] **2.17** Add an in-game debug console
- [x] **2.18** Add a validated teleport command
- [x] **2.19** Spawn test objects by stable ID
- [x] **2.20** Adjust simulation time scale
- [x] **2.21** Pause and resume simulation while keeping debug controls responsive
- [x] **2.22** Automate reproducible screenshots and visual comparisons
- [x] **2.23** Record structured errors with module and content context
- [x] **2.24** Handle Windows executable locks. During 1.10, Cargo could not replace target/m1/debug/game_app.exe (OS error 5). Verified a rebuild and app tests with a running session copy. See [desktop checks](DEVELOPMENT.md#desktop-regression-checks).
- [ ] **2.25** Historical setup issue, retired from scheduling. The earlier checkout lacked writable Git metadata. The primary history now includes the diagnostics in `60214b4`. The memory, profiler, GPU timing, draw and grass sources at `28cfc59` match the saved `1383623` versions. No history import was performed or verified. Keep the saved work intact.

## Phase 3

### Physics foundation

- [x] **3.01** Register Avian3D behind the physics adapter
- [x] **3.02** Support static rigid bodies
- [x] **3.03** Support dynamic rigid bodies
- [x] **3.04** Verify falling cube contact and stable rest
- [x] **3.05** Load and validate dedicated physics settings
- [x] **3.06** Verify fixed-step behavior at different rendering frame rates
- [x] **3.07** Define collision layers
- [x] **3.08** Test collision masks and ignored pairs
- [x] **3.09** Expose shape casts through the physics adapter and test camera clearance
- [x] **3.10** Expose raycasts with hit distance and entity IDs
- [x] **3.11** Detect trigger entry and exit
- [x] **3.12** Test friction and sliding
- [x] **3.13** Test restitution and bounce
- [x] **3.14** Define reusable physical surface properties
- [x] **3.15** Evaluate continuous collision detection for fast objects. [Keep default sweeps](decisions/004-physics-queries.md).
- [x] **3.16** Add a kinematic capsule controller to the test player
- [x] **3.17** Detect stable ground contact and loss of support
- [x] **3.18** Apply gravity to the controller
- [x] **3.19** Resolve wall collisions without penetration
- [x] **3.20** Slide along walls and inside corners
- [x] **3.21** Detect slope normals
- [x] **3.22** Enforce a configurable maximum slope angle
- [x] **3.23** Traverse steps below a configurable height
- [x] **3.24** Snap to descending ground without hovering
- [x] **3.25** Detect low ceilings and block upward movement
- [x] **3.26** Detect falling and landing transitions
- [x] **3.27** Support moving platforms and carry the player with them
- [x] **3.28** Regression-test tunneling through thin walls at sprint speed

## Phase 4

### Character movement

- [x] **4.01** Move with WASD relative to the view (original mapping, superseded by 4.16)
- [x] **4.02** Sprint with Shift
- [x] **4.03** Smooth acceleration
- [x] **4.04** Smooth braking
- [x] **4.05** Turn gradually through direction changes
- [x] **4.06** Route movement through the physics controller.
- [x] **4.07** Add a walk-speed selector
- [x] **4.08** Jump from supported ground
- [x] **4.09** Crouch and prevent standing under low ceilings
- [x] **4.10** Tune air control
- [x] **4.11** Blend landing into idle or locomotion
- [x] **4.12** Test movement on uneven terrain
- [x] **4.13** Support analog input with dead zones
- [x] **4.14** Load configurable keybindings
- [x] **4.15** Expose idle, walking, running, jumping, falling, landing and crouching states independently of animation
- [x] **4.16** Hold A/D to turn continuously and W/S to drive along the character heading. The original right-drag control was superseded by 4.18.
- [x] **4.17** Added stationary mouse aiming before the capture change in 4.18. Verified 180-degree turns and release at 30, 60 and 144 FPS and stationary steering in the rendered meadow.
- [x] **4.18** Lock the cursor for mouse aiming by default. Hold the right mouse button for a free pointer and release to resume. Release capture when unfocused. GPU projection checks passed. Five of six PNGs differed from baseline215 after the first turn. The baseline is unchanged.

## Phase 5

### Graphics foundation

- [x] **5.01** Load validated graphics settings
- [x] **5.02** Select resolution
- [x] **5.03** Switch between windowed, borderless and [desktop fullscreen](decisions/005-desktop-fullscreen.md) modes
- [ ] **5.03a** Revisit exclusive fullscreen after a recoverable Windows mode switch is available. The winit 0.30.13 exclusive mode test returned DISP_CHANGE_FAILED and aborted on cleanup. Verify that an unsupported mode leaves the application running.
- [x] **5.04** Verify ultrawide rendering and resizing
- [x] **5.05** Toggle VSync
- [x] **5.06** Limit FPS
- [x] **5.07** Scale internal rendering resolution. Verified direct native output and 75% rendering at 960 x 540 and 2580 x 1080 with a native-resolution HUD, resize recovery, three camera presets and odd/DPI-scaled extents in ECS tests.
- [x] **5.08** Configure anti-aliasing. Verified off and 4x MSAA with isolated GPU captures of grass and pillar edges.
- [x] **5.09** Configure anisotropic filtering. Verified every accepted sampler clamp and compared 1x and 16x on a mipmapped grazing-angle test strip, with the render-world descriptor checked at startup.
- [x] **5.10** Configure shadow quality. Verified disabled, 512, 1024, 2048 and 4096 directional shadow maps and inspected the changed cast shadows. See [graphics probes](DEVELOPMENT.md#graphics-quality-probes).
- [x] **5.11** Evaluate ambient occlusion. Verified off, low and high contact shading, medium in the combined scaled probe, actual SSAO compute textures, and the no-device fallback. Keep off by default; require MSAA off and supported GPU limits.
- [x] **5.12** Configure tone mapping. Compared TonyMcMapface, linear, Reinhard luminance, ACES fitted and AgX with HDR scene captures and preserved the default appearance.
- [x] **5.13** Tune bloom. Verified optional intensity 0.15 on an emissive sphere with MSAA off and 4x, and no bloom at zero.
- [x] **5.14** Test color grading. Verified neutral, grayscale and partially desaturated scene output with the HUD unaffected, including the 75% scaled composition.
- [x] **5.15** Configure exposure. Verified validated physical EV100 configuration and brighter/darker lit surfaces at one stop around the default. See [post-processing probes](DEVELOPMENT.md#scene-post-processing-probes) and [decision 007](decisions/007-scene-post-processing.md).
- [x] **5.16** Evaluate optional depth of field. Verified Gaussian and bokeh focus at different scene depths, including 4x MSAA; keep off by default because fixed focus can blur the avatar as the camera distance changes. See [lens-effect probes](DEVELOPMENT.md#optional-lens-effect-probes) and [decision 007](decisions/007-scene-post-processing.md).
- [x] **5.17** Evaluate optional motion blur. Verified object and camera motion, sharp stationary and settled frames, 4x MSAA and combined scaled post-processing with a sharp HUD. Keep off by default. See [lens-effect probes](DEVELOPMENT.md#optional-lens-effect-probes) and [decision 007](decisions/007-scene-post-processing.md).
- [x] **5.18** Load a custom WGSL shader with diagnostics. Verified an opt-in file-backed material, real GPU pipeline creation, all three camera presets, 4x MSAA and scaled rendering, missing-file and compiler-error diagnostics with the rest of the scene intact. See [shader probes](DEVELOPMENT.md#custom-wgsl-shader-probes) and [decision 008](decisions/008-custom-shader-preview.md).
- [x] **5.19** Load base colors from material definitions
- [x] **5.20** Support base color textures. Verified actual sRGB GPU uploads, UV checkerboard/tint, shared handles and missing/corrupt PNG fallback and recovery.
- [x] **5.21** Support normal maps. Verified tangent-space shading, generated UVs/tangents and linear GPU images in all three camera presets.
- [x] **5.22** Support roughness maps. Verified packed green-channel roughness and scalar factors, with localized specular highlights on smooth stripes.
- [x] **5.23** Support metallic maps. Verified packed blue-channel metallic and scalar factors, with visible reflectivity variation.
- [x] **5.24** Support ambient occlusion maps. Verified red-channel indirect-light attenuation, shared ORM texture and combined PBR at native and 75% resolution. See [material probes](DEVELOPMENT.md#pbr-texture-material-probes) and [decision 009](decisions/009-pbr-texture-materials.md).
- [x] **5.25** Evaluate height maps and displacement. Verified optional linear depth maps and bounded GPU parallax occlusion against normal-only shading, relief mapping and a displaced mesh in all three presets and 75% rendering. Verified unchanged collision and material reload. Keep parallax opt-in; defer geometry-changing terrain displacement to matching mesh and collision work in 6.02â€“6.04. See [surface depth probes](DEVELOPMENT.md#surface-depth-and-displacement-evaluation) and [decision 010](decisions/010-surface-depth.md).
- [x] **5.26** Support emissive materials. Verified linear HDR emission, sRGB emissive textures, visible uniform/patterned emission with and without bloom, 75% rendering, and atomic material reload with failure recovery. See [surface probes](DEVELOPMENT.md#emission-and-opacity-probes) and [decision 011](decisions/011-emission-opacity.md).
- [x] **5.27** Support opacity and cutouts. Verified scalar/texture alpha, opaque, cutoff mask and blend against contrasting backing surfaces in all camera presets at native and 75% scene scale, with shared-handle reload and unchanged colliders. See [surface probes](DEVELOPMENT.md#emission-and-opacity-probes).
- [ ] **5.28** Profile low, medium, high and ultra presets on the same scene

## Phase 6

### Terrain and world architecture

- [x] **6.01** Load a flat meadow from an independent area definition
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
- [x] **6.13** Unload and re-enter the same area without duplicate players
- [ ] **6.14** Switch between two distinct areas at runtime
- [ ] **6.15** Load and unload chunks by distance
- [ ] **6.16** Stream assets asynchronously during travel
- [ ] **6.17** Preserve world changes across chunk unloads
- [ ] **6.18** Define named spawn locations
- [x] **6.19** Place basic boxes from RON
- [ ] **6.20** Place authored objects by asset ID
- [ ] **6.21** Apply area-specific environment overrides
- [ ] **6.22** Test separate interiors and return points
- [ ] **6.23** Evaluate coordinate precision at large distances
- [ ] **6.24** Evaluate a 512 Ã— 512 m test region after chunk loading and profiling. The current maps use single slabs.

## Phase 7

### Asset management

- [x] **7.01** Resolve material IDs centrally with missing-material diagnostics
- [ ] **7.02** Create an asset registry with stable IDs across asset types
- [ ] **7.03** Load models and textures asynchronously
- [ ] **7.04** Cache and reuse loaded assets
- [ ] **7.05** Provide fallback models and textures
- [ ] **7.06** Validate references and report missing files before launch
- [x] **7.07** Reload material colors in debug builds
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

- [x] **8.01** Animate placeholder limbs and torso from movement speed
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

- [x] **9.01** Render repeatable procedural grass patches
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

- [x] **10.01** Render directional sunlight
- [x] **10.02** Render dynamic shadows
- [x] **10.03** Tune ambient lighting
- [ ] **10.04** Add sky lighting
- [ ] **10.05** Test environment maps
- [ ] **10.06** Balance indoor lighting
- [ ] **10.07** Add point lights
- [x] **10.08** Add spotlights
- [ ] **10.09** Expose lighting quality settings
- [x] **10.10** Replace the flat sky color with a sky renderer
- [ ] **10.11** Add clouds
- [ ] **10.12** Evaluate atmospheric scattering
- [x] **10.13** Apply distance fog
- [ ] **10.14** Evaluate volumetric fog
- [x] **10.15** Position sun and moon
- [x] **10.16** Prototype a day and night cycle
- [x] **10.17** Configure time progression
- [x] **10.17a** Set the hour through the debug console and synchronize the clock to every player.
- [ ] **10.18** Evaluate rain
- [ ] **10.19** Evaluate snow
- [ ] **10.20** Evaluate thunder and lightning
- [ ] **10.21** Test wind across vegetation and particles
- [ ] **10.22** Test wet surfaces
- [ ] **10.23** Blend weather transitions
- [ ] **10.24** Measure weather particle cost

**10.10 and 10.15â€“10.17 verification.** The Winter Valley sky follows the camera. The sun and moon cross it in 30-minute and 15-minute arcs, respectively. The existing simulation pause and speed controls also apply to the sky. Tests cover the phase boundaries, lighting continuity, pause and world re-entry. On Windows with an RTX 3060 and Vulkan at 1280 Ã— 720, the [desktop probe](DEVELOPMENT.md#winter-valley-sky) captured the three camera presets at dawn, the sun in two positions, and the moon and stars over the lake. Each playerâ€™s clock starts at sunrise on entry. The probe samples the cycle by advancing the clock.

**10.17a verification.** On a local connection, the host set 15:00, a guest set midnight, and a late guest received the current time. Tests also cover invalid hours, malformed messages and a guestâ€™s local pause. The desktop probe set 08:00, 17:00 and 20:00 through the console and captured the sky at each hour. See [decision 021](decisions/021-shared-sky-clock.md).

**10.03 and 10.08 verification.** Winter Valley has dimmer ambient light and moonlight at night. The mounted snowmobile uses a wide beam close to the skis and a narrower beam farther ahead. Both brighten with forward speed. The 1280 Ã— 720 Vulkan night drive on an RTX 3060 checked the imported and procedural sleds at a stop, at 5 and 40 km/h, while parked, and in reverse. The headless test covers full beam output and replicated sled motion.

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

- [x] **13.01** Build a main menu (shared with MP.01)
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

- [x] **14.01** Define a versioned save format
- [ ] **14.02** Assign stable persistent entity IDs
- [ ] **14.03** Restore player position
- [ ] **14.04** Restore the active area
- [ ] **14.05** Persist world modifications
- [ ] **14.06** Allow modules to own their save data
- [ ] **14.07** Support multiple save slots
- [x] **14.08** Test autosaving
- [x] **14.09** Keep recoverable backup saves
- [x] **14.10** Detect corrupted saves without overwriting them
- [x] **14.11** Test migration from an older format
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
- [ ] **15.14** Record FPS and frame-time percentiles at 3440 Ã— 1440
- [ ] **15.15** Record peak VRAM and RAM
- [ ] **15.16** Measure initial loading time
- [ ] **15.17** Verify simulation frequency under load

## Phase 16

### Technical demonstration world

- [x] **16.01** Open meadow for camera and movement testing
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

## Performance targets to validate

Use an optimized build on the Ryzen 9 7900X, RTX 3060 12 GB and 32 GB RAM at 3440 Ã— 1440. Record the scene, settings and build for every comparison.

| Metric | Proposed target |
| --- | --- |
| Frame rate | At least 60 FPS |
| Frame time | 16.67 ms or less |
| VRAM | Under 10 GB |
| RAM | Under 16 GB |
| Initial map load | Under 5 seconds |
| Physics | 60 Hz |

These are goals. The debug overlay alone cannot verify them.

