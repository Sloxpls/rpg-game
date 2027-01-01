# Game design

**Winter Valley is the main game.** It is an open, procedurally generated hunting and fishing game in a Nordic winter, for singleplayer and private multiplayer. The owner approved this direction on 2027-01-01. Exact numbers and rules still need approval when each step is proposed. [Version 0.1](ROADMAP-HISTORY.md#version-01) is verified locally. The [roadmap](ROADMAP.md) lists what comes next.

Ice fishing and snowmobile driving matter most. Give them the most depth and the best feel. Scrap Mechanic, SnowRunner, The Hunter: Call of the Wild, Fishing Planet, My Summer Car, The Long Dark and Valheim are inspirations. Keep the game original.

## Core loop

Prepare equipment, pack the snowmobile, explore, find a lake, drill, fish, hunt, gather and return to a village to sell. Money buys better equipment, machines, parts and building materials, which allow longer expeditions.

## Decisions

- **World size.** Limit the world to 16 × 16 km. The terrain is generated from one shared seed. Single-precision coordinates lose the accuracy the controller needs somewhat beyond that distance.
- **Driving feel.** Realistic but forgiving. Weight, suspension, grip and snow depth decide how a machine behaves, and the rider's balance helps within limits. Snow is a depth per place instead of voxels. See [decision 017](decisions/017-vehicle-physics.md).
- **Snowmobile simulation.** The driver's computer simulates the machine being driven, so steering responds at once. The host decides ownership, fuel, cargo and every other lasting value, and can refuse impossible positions. See [decision 015](decisions/015-session-channels-and-vehicles.md).
- **Everything else is host-authoritative.** This covers economy, items, catches, animals, buildings and world state.
- **No hunger.** There is no hunger bar and no required eating. Cold and weather create the pressure.
- **Data-driven content.** Define items, fish, animals, machines, parts and prices in validated configuration files.
- **Saves and multiplayer from the start.** Design every lasting mechanic with both in mind.
- **Modest hardware.** The game should run on computers with limited processor power.

## Vision by area

These are goals for later versions unless version 0.1 lists them.

| Area | Direction |
| --- | --- |
| World | Spruce, pine, birch and rare larch forests, bogs, river valleys, cliffs and high mountains. Lakes with their own depth maps and fish populations. Long distances between villages, abandoned places to find and custom map markers. |
| Ice fishing | Augers, physical holes, rods, lines, jigs, lures and bait. Perch, pike, roach, bream, whitefish, zander, burbot, trout and char with their own behavior. Depth, time, temperature and weather matter. Jigging, bites, hook setting and fighting the fish. Individual sizes and weights, a fishing log, records and sonar. |
| Snowmobiles | Several models and classes. Suspension, track, weight transfer and lean. Deep snow, ice, track spin and varying grip. Getting stuck, rolling over and towing. Fuel, cargo, sleds and trailers. Each machine has its own odometer, and distance driven unlocks parts to buy and fit in a garage. |
| Hunting | Moose, bear, wolf, deer, hare, lemming and birds with dynamic behavior, tracks in snow and reactions to sound. Rifles, ammunition and traps. Meat, fur and hides to sell. |
| Survival | Day and night, temperature, wind, snowfall, fog, storms and changing snow depth. Body temperature, insulating clothes, firewood, fire and shelter. Northern lights. |
| Building | Wind shelters, fire pits, wood stores, fishing huts, log cabins, garages, workshops and storage. |
| Economy | Several villages with different supply and demand. Prices fall when much is sold and recover over time. Trade between distant places, orders, side jobs and competitions. |

## Open questions

- Should progress also count new places, deliveries and hard terrain? Distance alone rewards driving in circles.
- How do two machines simulated on different computers tow each other?
