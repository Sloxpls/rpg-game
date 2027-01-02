# 033 Villagers and rumours about huge fish

**Chosen on 2027-01-02 in steps V0.1.20 to V0.1.24.** The owner approved the steps and the rules for rumours. The numbers below are choices that can be changed.

## People

- Villagers are only looks. Every computer moves them by itself from the seed and the shared clock, and nothing is sent. No rule may depend on where one stands.
- They look like the shopkeeper instead of the rider. The rider model only has two jackets and riding gear, so everyone would look like a driver.
- Small talk is made up on the player's own computer. One person per village knows the rumours, and the others say who.

## Rumours

- The [host](../../sandbox/game_app/src/gear/rumour.rs) makes up a rumour when someone asks in a village that has none. A player has to be on foot in the village. Everyone in the session then sees the mark on the map.
- A rumour names a kind of fish and a place whose depth that kind likes, in the lake of that village. The fish weighs 1.8 to 2.2 times the usual maximum and sells at the normal price for a kilo.
- Each village has one lake, chosen from the seed between 400 m and 1.1 km away and at least 2.5 m deep somewhere. All its rumours are about that lake. The owner asked for one certain lake on 2027-01-02, and then for some effort to get there.
- Every lake has a [name](../../sandbox/game_app/src/wilds/lakes.rs) that follows from the seed and where it lies. Rumours, the map and fishing holes use it. There are 200 names, so two lakes far apart can share one. Nothing is saved or sent for a name, and changing the list renames the lakes of existing worlds.
- While a rumour is told, every fish in its lake is likely to be bigger. On average fish weigh about twice as much as elsewhere and are about a quarter longer, and the largest weigh 25 % more than the usual maximum. Small ones still bite. This ends when the huge fish is landed and starts again with the next rumour. Requested by the owner.
- The huge fish takes the jig in 10 % of the drops at a depth it likes and in 4 % elsewhere, anywhere in that lake and nowhere else. A missed strike does not scare it away.
- The first player to land it has it. Anyone else who has it on the line at that moment pulls up nothing. The village then has a new rumour for the next one who asks.
- At most 64 villages in a world have a rumour.

World saves keep rumours from version 9. Older saves still open, and an older game refuses a newer save. Sessions need version 24 on both sides.

## Known limits

The rumour ends when the fish is landed, but the fish itself is saved only after the player keeps it. Someone who loses the connection in between loses the fish, as with any other catch.
