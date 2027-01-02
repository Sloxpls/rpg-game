# 020 · Village, shop and three species

[Decision 024](024-villages.md) adds more villages and replaces the fixed prices and the open counter described here.

**Approved by the owner on 2027-01-01** as step V0.1.6. The place, species and prices below are defaults that playing can change.

## What

- **Village.** It is at the same place in every world, 1.1 km from the start. The terrain is level within 46 m of its centre and blends into the seed's own terrain over the next 69 m. Buildings belong to the terrain chunks, so they are drawn and solid on every computer without being sent.
- **Species.** Each fish in `items.ron` has a range of depths, a frequency, a bite, a waiting time and a price per kilo. The host picks the species when the jig is lowered. Preferred depths are relative weights. As of the fishing stabilization update, the weight below the preferred depth tapers toward 12% of the species' preferred-depth weight, so perch and pike remain regular catches in deep water. Deep-water species retain reduced odds in shallow water. Size follows the square of an even roll, so large fish are rare.
- **Trade.** The shop buys fish by weight and sells equipment at fixed prices. It uses the supply cache's window, with a shelf that never runs out. The host checks distance, money and room, and answers each request once.
- **Money.** Each player has a purse that follows the lasting identity, like the backpack. Save version 5 stores it. Session ID 10 keeps older builds out.

## Consequences

- Existing worlds change around the village. Tracks that were pressed there lie on the new ground.
- The line in the shared state names the coming species, so a modified guest could see it before the bite.
- The shop only buys fish. Equipment cannot be sold back.
- Prices do not react to supply. That belongs to a later version.
