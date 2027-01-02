# 031 · Keep the sprung chassis

M3.01 asked whether a chassis carried by its own colliders would drive better than the engine's vehicle, which stands on springs that feel the ground with rays ([decision 017](017-vehicle-physics.md)). [chassis.rs](../../engine/game_physics/tests/chassis.rs) gives both the same mass, engine, brake and highest grip, and drives them over the same ground.

| Measurement | Springs | Sliding colliders |
| --- | --- | --- |
| Speed after 2 and 8 s on flat ground | 12.3 and 24.2 m/s | 11.3 and 24.2 m/s |
| Braking distance from there | 47 m | 41 m |
| Speed after 4 s up 20° | 12.6 m/s | 9.2 m/s |
| Strongest jolt over 6 cm ridges, in one step | 0.08 m/s | 5.4 m/s |
| Time in the air after a 2 m ramp | 2.1 s | 1.1 s |
| Strongest jolt at landing, in one step | 1.8 m/s | 4.0 m/s |
| Most tilted in the jump, 1 is upright | 0.99 | 0.75 |
| Roll with the load 15 cm to the side | 2.8° | 0° |

**Decision.** Keep the springs. On smooth ground the two are alike. On ridges and landings the sliding chassis hits hard, and it cannot show weight moving, which decides grip on a slope. Snow that gives way also needs the ray, because the collider of the ground stays where it is.

The sliding chassis is a plain rigid body without the rider's balance, and its grip is a fixed limit. It lives only in the test. No game changed. A chassis with wheels on joints was not built, because joints need a solver feature that is off and more steps, see the [physics baseline](../PHYSICS_BASELINE.md#limits).
