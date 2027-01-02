# Physics baseline

Numbers to compare with before and after a change to the physics, Avian or the vehicle. The scenes are fixed in code, so anyone can repeat them.

## The scene

[baseline.rs](../engine/game_physics/tests/baseline.rs) runs 600 steps at 60 Hz. 100 boxes of 1 m fall in four shifted layers, while one tracked vehicle settles, drives at 60 % throttle, turns and brakes. The inputs are counted in physics steps. It uses the engine's own [fixtures](../engine/game_physics/fixtures/), so tuning a game does not change it.

| Check | Result | Tolerance in the test |
| --- | --- | --- |
| Same run twice at 60 FPS | Identical | 1 cm |
| 30 and 144 FPS against 60 FPS | Identical end positions | 1 cm |
| Boxes at rest | Bottom layer at 0.4998 m, top at 3.4995 m, fastest 1.4 mm/s | 0.45 m, 4.6 m, 0.1 m/s |

Repeatability between different processors or operating systems has not been tested. Avian has a separate feature for it.

## Cost of a step

Run it alone: `cargo test --release --locked -p game_physics --test baseline tick_cost -- --ignored --nocapture`. It prints five passes.

| Date and setup | Median | 95 % | 99 % |
| --- | --- | --- | --- |
| 2027-01-02, Ryzen 9 7900X, Windows 11, Rust 1.101, Avian 0.8.0 | 0.19 ms | 0.85 ms | 1.0 ms |

A step at 60 Hz may take 16.7 ms. The high values come from the boxes while they fall on each other. Compare only on the same computer, and treat changes below 10 % as noise.

## Resting boxes

A box that lies still for half a second falls asleep and is left out of the calculation. [sleeping.rs](../engine/game_physics/tests/sleeping.rs) checks that 100 boxes in 50 stacks all sleep, that a thrown box wakes only the stack it hits, that a machine pushes a sleeping box, and that boxes fall when the ground below them is removed. Machines never sleep.

| Boxes at rest | Kept awake | Asleep |
| --- | --- | --- |
| 100 | 0.45 ms | 0.17 ms |
| 1,000 | 1.69 ms | 0.20 ms |

An empty scene takes 0.13 ms. Measured on the same computer and date: `cargo test --release --locked -p game_physics --test sleeping sleeping_cost -- --ignored --nocapture`.

## Forces against formulas

[forces.rs](../engine/game_physics/tests/forces.rs) measures two seconds with six substeps.

| Scene | Largest error | Tolerance |
| --- | --- | --- |
| Fall of 1 and 1000 kg | 0.14 % | 1 % |
| Force on 1, 10 and 1000 kg, torque on 1 and 100 kg·m² | Under 0.01 % | 1 % |
| Linear and angular damping of 0.1, 0.4 and 2 | 1.1 % at 2 | 2 % |
| Vehicle springs with 100 and 200 kg more | 0.5 % | 5 % |

[assembly.rs](../engine/game_physics/tests/assembly.rs) does the same with a second machine, a four-wheeler described only by [quad.ron](../engine/game_physics/fixtures/quad.ron).

| Four-wheeler | Measured | By hand |
| --- | --- | --- |
| Weight on all springs, and on the rear axle | 4120 and 2219 N | 4120 and 2219 N |
| The same with 120 kg at the back | 5298 and 3457 N | 5297 and 3459 N |
| Pulling away on firm ground and on ice | 6.33 and 0.99 m/s² | 5.96 and 1.00 m/s² |
| Strongest cornering on firm ground and on ice | 0.75 and 0.16 g | At most 0.78 and 0.19 g |

On firm ground it pulls harder than the formula, which leaves out that the back end goes down and takes more weight.

The drop, slide, bounce, thin wall, slope, step and platform cases are in [drop.rs](../engine/game_physics/tests/drop.rs) and [contacts.rs](../engine/game_physics/src/contacts.rs).

## The same route on snow, ice and firm ground

The vehicle fixture drives at full throttle to 8 m/s and then brakes until it stands. The test is `snow_ice_and_firm_ground_differ_on_the_same_route` in [vehicle/tests.rs](../engine/game_physics/src/vehicle/tests.rs).

| Ground | Distance to 8 m/s | Stopping distance | Most the belt spins ahead |
| --- | --- | --- | --- |
| Firm | 5.3 m | 5.9 m | 0.4 m/s |
| Packed snow, 15 cm loose | 6.2 m | 5.6 m | 0.5 m/s |
| Deep snow, 90 cm loose | 15.1 m | 5.2 m | 3.2 m/s |
| Bare ice | 16.5 m | 13.2 m | 4.3 m/s |

The machine never sinks below 47 cm or nine tenths of the loose snow, whichever is less, even with 50 m of loose snow and a spinning belt. An earlier rut that is deeper counts instead. In Winter Valley the drawn snow lies exactly as deep as the rut that a machine feels there.

Two ways to carry a machine are compared in [decision 031](decisions/031-sprung-or-sliding-chassis.md).

## Far from the origin

Positions are 32 bit numbers, so they get coarser with distance. `cargo test --locked -p game_physics --test terrain far_from -- --ignored --nocapture` walks 16 m at 4 m/s, places a box and compares ground heights, at the same distance along X and Z.

| Distance | Walked instead of 16.00 m | Most one step is off |
| --- | --- | --- |
| 0 and 1 km | 16.00 m | 0.0 mm |
| 4 km | 16.01 m | 0.2 mm |
| 16 and 64 km | 15.94 m | 0.3 mm |
| 128 km | 16.88 m | 3.6 mm |
| 256 km | 15.00 m | 4.2 mm |

Ground heights matched and the box lay still everywhere. Up to 64 km nothing needs to change. At top speed a snowmobile needs more than 40 minutes to get there. Beyond that, walking speed is wrong by 6 %, and a game would have to move its origin along with the player. Drawing far away was not measured.

## Limits

**Joints are switched off.** Avian solves them only with its `xpbd_joints` feature. Without it a joint is accepted and does nothing. No game uses joints, so only the tests enable it. Add the feature to the workspace dependency together with the first joint.

**Heavy things on light joints stretch.** A chain of ten 1 kg links swings down from level with a weight at the end. The table shows the largest gap at a joint in ten seconds.

| Weight | 6 substeps | 12 | 24 | 48 |
| --- | --- | --- | --- | --- |
| 1 kg | 79 mm | 30 mm | 10 mm | 2 mm |
| 10 kg | 173 mm | 108 mm | 36 mm | 7 mm |
| 100 kg | 7.9 m | 276 mm | 57 mm | 29 mm |

For towing or ropes, keep the links within ten times each other's mass or raise `SubstepCount`, which makes every step more expensive. Contacts, springs and the vehicle need no change of solver.
