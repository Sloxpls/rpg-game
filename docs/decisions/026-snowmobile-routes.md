# 026 Snowmobile routes

The owner approved a winding chain of routes through selected Winter Valley villages for V0.1.11. The chain starts at the first village, about 1.1 km north of the game spawn, and continues through up to three more villages. The other villages can still be reached by travelling cross-country.

[Routes](../../sandbox/game_app/src/wilds/routes.rs) tries nearby villages in order of distance. It searches a 12 m grid and tests the grade along and across each step. The search prefers gentler ground and goes around steep slopes and frozen lakes. A route ends at the edge of a village clearing. The search can stop the chain early where it cannot find a suitable path within its detour limit.

Red X markers stand about every 90 m and at both ends of a route. The packed lane is 2.5 m wide, with subtle grain over the existing snow material and soft edges that blend into the surrounding snow. The visible mesh samples the lane every half metre on the same terrain triangles used by collision. The terrain heights and saved driven snow continue to use their existing formats. Both ends of a private session need version 21 to agree on the trail surface and cleared obstacles.

For the owner's ride, start at the first village and look around the edge of its clearing for the red X. Follow the packed lane to the next village, cross its clearing and look for the next trail at the edge. Check the return direction as well, especially where a bend hides the next marker.
