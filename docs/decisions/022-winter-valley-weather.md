# 022 Winter Valley weather

Winter Valley owns the four weather presets and the automatic schedule. Every session opens clear and holds it for 12 minutes unless a player changes it. When a clear, light snow, or foggy period ends, the schedule rolls 70% clear, 14% light snow, 13% foggy and 3% blizzard. Clear periods last 8–16 minutes, light snow 8–14, and fog 6–12. A blizzard lasts 5–10 minutes from the start of its incoming blend, then starts a transition back to clear. The weather is session state and starts fresh on world entry.

Conditions blend for 15 seconds from the weather on screen, so a command during another transition starts at the current mix. The camera and sky use the same atmosphere. Falling and wind-driven snow share a bounded camera-local mesh. Solo weather follows virtual time, including the debug time controls. Multiplayer weather uses real time so a guest's debug pause cannot stall the transition.

The host sends the source mix, destination and age over the existing reliable world stream when weather changes and when a guest joins. Guests advance the blend between messages. Snapshot delivery may lag by the network transit time. The roster check used by the sky clock also protects weather commands. Weather snapshots were introduced in Winter Valley session protocol 13.

## Blizzard track resets

When Blizzard becomes the target weather, the host or solo game restores compacted snow and banks to the original surface. Driving leaves fresh ground while Blizzard is the target. Tracks can form again as soon as the weather targets another preset. The next snow save records the reset.

The host increments the snow generation and sends a reset over the ordered world stream before sending new snow data. Guests clear delayed strokes along with their local tracks. Snow commands carry the generation so the host can discard strokes sent before the reset. A late guest receives the current generation and the tracks formed since the last reset. This wire change requires Winter Valley session protocol 18.
