# 017 · Simulate the snowmobile as a rigid machine on sprung contact points

**Accepted by the owner on 2027-01-01.** The machine is implemented in step V0.1.4a. Snow depth and ice are implemented in step V0.1.4b. Tracks and getting stuck are implemented in step V0.1.4c.

## Why

Riding used the walking capsule and tilted the model to fit the ground. Without mass, suspension or slip there is nothing for deep snow, ice or cargo to act on. The owner wants realistic driving first.

## What

[vehicle.rs](../../engine/game_physics/src/vehicle.rs) is a general engine module. A `Vehicle` is one rigid body with mass, inertia and hull boxes. Each fixed step it casts one ray per runner and applies forces where they touch the ground:

- **Suspension.** Spring, damper and a stiff bump stop.
- **Side grip.** Builds up with the slip angle and is limited by the load on that runner.
- **Belt.** Has its own speed and mass. Engine force, engine power, coasting resistance and the brake act on the belt. The ground only feels what the grip can carry, so the belt can spin or lock.
- **Rider balance.** A limited torque that keeps the machine level and leans into turns. Harder forces roll it over.

[config/snowmobile.ron](../../config/snowmobile.ron) holds all tuning. `game_app` connects `Snowmobile` to the engine, so `game_player` still runs without physics and the engine knows nothing about snowmobiles.

## Snow and ice

The consumer can supply a `GroundCover` lookup that returns loose depth and slickness for any point. Winter Valley calculates both from the world seed, so all players agree without sending or saving anything.

Terrain geometry and collision stay at the snow surface. Each runner sinks below it by up to 0.28 m, and speed lifts the machine again. Sinking adds resistance and lowers grip. Deeper snow than that is therefore not harder to drive in. People on foot do not sink yet.

## Tracks and getting stuck

The owner asked for voxel particles in deep snow. A grid of depths gives the same ruts and banks for driving at a fraction of the cost, and the loose clumps are cosmetic particles. Voxels remain possible for dug snow caves.

Each 3 m terrain quad gets a 12.5 cm grid when a machine first presses it. Quads with lake ice keep their surface. Quads within about 30 m of the player are drawn in full detail and the rest at a quarter of it. Collision stays at the untouched surface, and `Ground::rut` tells each runner how much lower the snow lies. A machine feels its own rut only after it has left it, so its own weight does not change the snow it stands on.

A belt that spins under a machine slower than 1 m/s digs until the hull would rest on the snow. Backing up fills the hole, and so does parking.

Tracks are shared between players and saved with the world, see [decision 018](018-shared-snow.md). Memory grows with the driven distance by roughly 0.5 MB per km. People on foot still walk at the height of the untouched snow.

## Traction and lean

The owner found that the machine spun too much. Measurements agreed: at full throttle in deep snow the belt ran up to 20 m/s faster than the ground, and a turn could swing the machine more than 90 degrees sideways, because a spinning belt lost most of its side grip. The mouse could also put the skis at full lock with a small movement.

- **Throttle.** The rider eases off when the belt outruns the ground by more than about 4 m/s. It still spins enough to throw snow and to dig in.
- **Lean.** A and D also shift the rider's weight. In deep snow the inner side sinks and the outer side rises, up to about 22 degrees, and the tilted machine carves. The turn follows from the balance between tilt and speed. Firm snow holds the machine nearly level.
- **Skis.** They wash out in loose snow, while the belt holds. Snow also resists turning the machine on the spot.
- **Resistance.** It now grows with the square of the speed, which keeps the top speed in deep snow at about 13 m/s.
- **Mouse.** It looks around and never steers a machine.

## Alternatives

- **Separate ski and track bodies joined by joints.** Closer to the real mechanics, but joints between light and heavy parts need small steps and can become unstable at speed. The contact model gives the same suspension travel and grip with one body.
- **Voxel terrain.** Useful for caves and holes, but it does not improve driving. A snow depth per place does that at a fraction of the cost.

## Consequences

- Every computer simulates only the machine it drives. Others follow the received poses, as in [decision 015](015-session-channels-and-vehicles.md).
- Acceleration, braking and turning take realistic distances. Full speed is 25 m/s instead of 16 m/s.
- A parked machine becomes immovable at rest, so it stays in place where no terrain is loaded.
- Mounting puts an overturned machine back on its track.
