# Roadmap

What to do next. Finished work is in the [history](ROADMAP-HISTORY.md) and open ideas are in the [backlog](ROADMAP-BACKLOG.md). Open those only to look up an ID.

## Four development branches

Choose one numbered branch per developer. These queues assign existing checkpoint IDs, not new gameplay features. The descriptions and completion criteria below remain authoritative.

| Branch | Ordered queue | Backlog candidates (not approved) |
| --- | --- | --- |
| [branch-1](https://github.com/Sloxpls/rpg-game/tree/roadmap/branch-1) | V0.1.10 → V0.1.11 → V0.1.14 → V0.1.4h | Phases 6, 9, 10 |
| [branch-2](https://github.com/Sloxpls/rpg-game/tree/roadmap/branch-2) | 10.25 → MP.04 → MP.09 → MP.11 → MP.14 | Phase 14 |
| [branch-3](https://github.com/Sloxpls/rpg-game/tree/roadmap/branch-3) | M6.01 → M8.01 → M8.02 | Phases 7, 8, 11, 12, 13 |
| [branch-4](https://github.com/Sloxpls/rpg-game/tree/roadmap/branch-4) | M9.01 → M7.02 (after MP.04) | Phases 5, 15, 16 |

### Parallel work protocol

- On “I'm working on branch N, what's next?”, read AGENTS.md and the latest master roadmap, inspect the assigned branch and open pull requests, then propose the first unfinished, unblocked checkpoint in that queue. Never invent version numbers or take another queue's task without agreement.
- Before editing, obtain owner approval and open a draft PR for the checkpoint listing its ID, expected files/modules and dependencies. Check other open PRs for overlapping reservations; coordinate before proceeding. A draft PR is a coordination signal, not an atomic lock.
- Start from a clean working tree, fetch origin, switch to the assigned numbered branch and merge origin/master normally. Preserve existing work; never force push. Work and push only to the assigned branch.
- If blocked, record the prerequisite and select the next independent checkpoint in the same queue. Backlog candidates are not approved tasks; propose one only after the active queue is exhausted or blocked. Keep IDs stable.
- Test, commit and push to the assigned branch; mark the PR ready for review with verification evidence. Merge into master only after review, passing required checks and coordination of shared files. Update the roadmap/history through the PR; do not mark untested work complete. Sync master before the next task.
- New version ranges (including V0.2.x onward) must be defined and assigned by the team before implementation. Existing specialty branches are retained to preserve any work.

## Now

- [ ] **V0.1.10** Verify workshop repairs, dense forest obstacles, sled protection and carrying both ice rods in a two-player session. Both players need the same session version.

- [ ] **V0.1.11** Ride the red X snowmobile routes from the first village and onward. Check that the marks are easy to follow both ways and that the bends, slopes and clearings are rideable. See [decision 026](decisions/026-snowmobile-routes.md).

- [ ] **10.25** Verify the blizzard trail reset in a two-player desktop session. Drive through deep snow, switch to Blizzard and compare the restored ground on the host and guest, including a guest who joins during the storm. Automated driving, local network and save/reopen checks cover the reset.

- [ ] **V0.1.14** Play the snowmobile shop by hand in a two-player session. Buy and switch sleds as host and guest, reconnect and check that the garage, fuel and damage are kept. Judge how each model feels to drive. See [decision 028](decisions/028-snowmobile-garage.md).

- [ ] **V0.1.4h** Listen to the Spitfire engine while starting, idling, driving and stepping off, and judge loudness and transitions. Startup, cleanup, the continuous sound and the saved volumes are built and pass on a real sound device. See [what the game plays](SPITFIRE_AUDIO.md#what-the-game-plays).

[Version 0.1](ROADMAP-HISTORY.md#version-01) of Winter Valley is verified locally. Nobody has yet played the whole loop by hand between two separate networks. The next gameplay step requires owner approval.

## How we work

1. This file is the single checklist. Select the first unblocked open step in your assigned numbered queue; use [Now](#now) for shared playtest priorities. Use the backlog for the detailed IDs. Keep IDs stable. Earlier commits titled M1 and M2 refer to the original camera and debug work, now recorded in phases 1 and 2.
2. Before implementation, propose one small batch with IDs, scope, dependencies, risks, observable pass conditions and expected cost. Recommend the least expensive suitable model available in the user's environment, reasoning effort and whether a switch would help. Wait for owner approval. Setup, review and planning do not complete implementation checkpoints.
3. Follow [AGENTS.md](../AGENTS.md) and the [shared Git workflow](DEVELOPMENT.md#shared-git-workflow). Start clean and pull with rebase. Preserve local changes. If blocked, record the prerequisite ID or external condition and what will prove it resolved. Revisit it when available.
4. Add regression coverage for behavior changes. Run the required checks and relevant smoke tests. Give new issues a stable ID, reproduction steps and a verification goal. Keep failed or untested work open. A passing desktop test cannot prove a headless dependency boundary.
5. Move a verified step to the history with a short verification note, and keep this file short. Review and stage only the intended changes, commit, synchronize as described in the parallel work protocol, recheck affected changes and push normally. Report the commit, failures and skipped checks. Obtain separate approval for the next batch.

## Milestones

| Milestone | Outcome | Status and related work |
| --- | --- | --- |
| M0 | Audit and [boundary proposal](decisions/013-engine-boundaries.md) | Complete. |
| M1 | [Workspace and consumer boundaries](ROADMAP-HISTORY.md#m1-workspace-and-consumer-boundaries) | M1.01–M1.18 verified. All three apps share asset lookup and replica poses. See the [task guides](../AGENTS.md). |
| M2 | [Physics validation](#m2-through-m5-simulation) | Extend phase 3 with measurements and missing cases. |
| M3 | Reusable mechanics | Compare with current winter driving. Requires M2 evidence. |
| M4 | Object definitions and characters | The [rigged rider](ROADMAP-HISTORY.md#phase-8) is the default Winter Valley player and shares wardrobe changes in multiplayer. Build from 4, 6, 7, 8 and 11. |
| M5 | Terrain and traction | [Height map terrain](TERRAIN.md) with matching collision is done. See 6, 9 and 16 for materials and test scenes. |
| M6 | [Presentation and shared gameplay](#m6-through-m9-products-and-tools) | V0.1.4e verified Blender sled presentation. [Phase 10](ROADMAP-HISTORY.md#phase-10) verified the shared sky, weather and snowmobile headlight locally. Select from 5, 7–13 as real game slices need them. |
| M7 | Saves and networked simulation | 14 and [MP](#phase-mp). MP.10 and MP.13 verified locally, including returning guests with their gear, money and sleds. MP.04 remains open before MP.09. |
| M8 | [Independent game slices](#game-directions) | Winter Valley 0.1 verified locally. Design approval required for each slice. |
| M9 | Optimization and tooling | 2, 5.28, 15 and 16. Measure throughout development. |

## M2 through M5 simulation


## M6 through M9 products and tools

- [ ] **M6.01** Exercise common input, rendering and positional audio in both consumers. Use one concrete action or item transaction in each before extracting shared gameplay. Keep game rules local.
- [ ] **M7.02** Extend the [walking prototype](#phase-mp) to replicated props after MP.04. Vehicles are done in V0.1.3. Run a headless host with two clients under simulated delay and loss. Verify authority, late join and ownership changes. Keep offline singleplayer independent.
- [ ] **M8.01** After design approval, demonstrate the [fantasy RPG slice](#fantasy-rpg) without adding RPG rules to the engine.
- [ ] **M8.02** After design approval, demonstrate the [snowmobile slice](#snowmobile-game) without introducing fishing or trade rules into the engine.
- [ ] **M9.01** Use the [performance targets](#performance-targets-to-validate) and phase 15 measurements to select one bottleneck. Compare the same build profile and route before and after a fix. Keep tools that help reproduce the result.

## Phase MP

Part of M7. Keep singleplayer offline and simulation on the local host. The prototype uses Iroh with optional relaying. Verify the [cross-network and clipboard checks](DEVELOPMENT.md#network-verification) before MP.09. Confirm relay terms before release. The owner reports a working internet session and the forced public-relay test passes. The path type between two networks was not recorded, so MP.04 stays open.

- [ ] **MP.04** Copy and paste a self-contained invitation with a temporary token. Test direct and relayed connections across networks without router changes. Reject malformed, expired or revoked invitations. Never export private keys or log tokens.
- [ ] **MP.09** Replicate physics objects and collisions. Compare both clients after impacts.
- [ ] **MP.11** Add input prediction and reconciliation. Measure correction and traffic under latency, jitter and packet loss.
- [ ] **MP.14** Run extended direct and relay sessions with 2, 4 and 8 players. Record frame time, bandwidth, relay policy and supported capacity.

## Game directions

These are proposed tests of the architecture. Confirm rules and scope with the owner before gameplay work. Winter Valley is the main game and follows [Game design](GAME_DESIGN.md). A small playable experiment can inform a milestone before the entire engine is complete.

### Fantasy RPG

Explore a small area, pick up and equip an item, cast a projectile, defeat one opponent, gain experience, trade with an NPC and reload progress. The game defines spells, damage, leveling, items, characters and prices. Reuse collision queries, movement, presentation and storage.

### Snowmobile game

Mount, cross a hill, lose and recover grip on ice, reach a lake, fish, carry the catch to town, sell it and buy an upgrade. The game defines the route, machine tuning, fishing rules, catch values and upgrades. Reuse validated physical parts and the same interaction and storage facilities where they fit. Winter Valley covers this loop with driving, five fish species, village shops and four snowmobiles.

## Performance targets to validate

Use an optimized build on the Ryzen 9 7900X, RTX 3060 12 GB and 32 GB RAM at 3440 × 1440. Record the scene, settings and build for every comparison.

| Metric | Proposed target |
| --- | --- |
| Frame rate | At least 60 FPS |
| Frame time | 16.67 ms or less |
| VRAM | Under 10 GB |
| RAM | Under 16 GB |
| Initial map load | Under 5 seconds |
| Physics | 60 Hz |

These are goals. [Performance](PERFORMANCE.md) has the measured values, which all meet them in Winter Valley.
