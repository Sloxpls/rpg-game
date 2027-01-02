# 025. Workshops, forest obstacles and held rods

Both computers generate the workshop from the village layout and the dense forest from the terrain seed. Session 15 keeps machines with different collision layouts apart. The save format stays unchanged. Existing worlds gain obstacles in some spruce areas.

The host validates the workshop position, machine proximity, damage and balance before charging. Since V0.1.17 the price follows the wear of belt and engine, from 25 to 200 kr in `upkeep.ron`. The camp remains free. Workshop repairs leave fuel and cans unchanged. The driver measures wear as before. The developer override skips consumption and loss of power locally without writing new fuel or health into a save.

The existing held item serial also identifies a rod. Only fish can be released or dropped. A lowered line takes over the same rod model during fishing.
