# 030 · One desktop startup for new games

[Decision 013](013-engine-boundaries.md) postponed a convenience layer until real applications duplicated the same setup. Both prototypes had the same 60 lines of startup, and all three apps had the same system that keeps the camera out of walls.

[game_desktop](../../shared/game_desktop/src/lib.rs) now holds them. It may use the engine and `game_sessions`, and nothing in the engine may use it. Games depend on it only in their desktop feature, so their headless builds still exclude the camera and renderer. `GameFiles` receives absolute folders from the game and contains no game names.

Winter Valley uses only `CameraClearancePlugin`. Its startup adds streamed terrain, debug rendering and its own menus, and forcing that through a shared function would need an option for each difference.

Sky, fog and keys stay in each game. They look alike in the prototypes today, but each game should be able to change them alone.

M6.01 added sound heard from the camera and `Hud`, a corner text that both prototypes needed. What can be picked up, its reach and its effect stay in each game. The two rules are similar, but one counts stones and the other fills a tank, so nothing was extracted. The stone and the can exist only when nobody else can join, until M7.02 shares objects between players.

The cost is one more package, and a third game that needs a different order of plugins must either extend `GameFiles` or start itself.
