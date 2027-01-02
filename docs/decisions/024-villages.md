# 024 · Villages everywhere, houses to enter and local prices

**Requested by the owner on 2027-01-02** as step V0.1.9. Extends [decision 020](020-village-and-shop.md). Distances, counts and price ranges are defaults that playing can change.

## What

- **Places.** The world is divided into squares of 1.5 km. Each has a 70 % chance of one village, at most 380 m from its middle in each direction. A village is left out where a mountain of [decision 023](023-regional-terrain.md) rises within 200 m, and new cliffs keep that far from every village. That makes them much rarer than changes of woodland, which come about every 570 m. The square where everyone starts has none, and the first village stays 1.1 km from the start in every world.
- **Differences.** The world's seed and the square decide the name, direction, number of houses (4 to 11), their sizes and colors, the furniture and the shopkeeper. Villages close to each other never start with the same half of a name.
- **Houses.** Every house has a floor, an open doorway, windows, furniture and a lamp, and can be entered. The shop is a room with a counter across it. Snowfall stops at the walls and fog is thinner indoors.
- **Shopkeeper.** A figure behind the counter with a name, who looks at the nearest customer. It is only for looks. The host still decides about a trade from where the customer stands.
- **Prices.** Every shop has its own price for each item, 75 to 135 % of the usual one, and its own price for each species, 60 to 150 %. `items.ron` holds the usual prices. Shops still only buy fish, so goods cannot be bought in one village and sold in another.

## Why from the seed

Everything above is worked out from the seed on each computer. Nothing new is sent or saved, and old worlds get their villages when they are opened. Session ID 14 keeps out builds that would generate other ground.

## Consequences

- Old worlds change where a new village stands: the ground is level and earlier tracks lie on it. Money, gear and sleds are untouched.
- Prices never change within a world. Prices that react to supply belong to a later version, and then have to be saved.
- Doors always stand open. Doors that move need shared state.
- A village can stand where a lake was. Its ground is raised, which leaves a shore around it.
