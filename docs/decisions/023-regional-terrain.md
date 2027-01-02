# 023 Regional terrain in Winter Valley

V0.1.8 targets 75% woodland and 25% open land across many seeds, including
about 3% high mountains. Count frozen lakes separately. Local trips can
pass through a single large forest or fell.

Use continuous fields for tree species and open ground. Reduce tree density
per forest cell to leave riding space as woodland expands. The same seeded
height function supplies meshes, collisions and map contours. Mountain
footprints fit within their own 4 km cells so a sample needs no neighbour
search. Long ridges offer a gentler approach than the sides. Vehicle power
and traction still determine how far a particular machine can climb.

Keep new relief at least 200 m from the start and village. Existing seeds
can gain new shoreline shapes, trees and ground heights elsewhere. This
can change lake identifiers and the terrain under saved positions. Both
players should use the same build.
