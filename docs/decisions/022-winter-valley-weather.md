# 022 Winter Valley weather

Winter Valley owns the four weather presets and the automatic schedule. Every session opens clear and holds it for 12 minutes unless a player changes it. When a clear, light snow, or foggy period ends, the schedule rolls 70% clear, 14% light snow, 13% foggy and 3% blizzard. Clear periods last 8–16 minutes, light snow 8–14, and fog 6–12. A blizzard lasts 5–10 minutes from the start of its incoming blend, then starts a transition back to clear. The weather is session state and starts fresh on world entry.

Conditions blend for 15 seconds from the weather on screen, so a command during another transition starts at the current mix. The camera and sky use the same atmosphere. Falling and wind-driven snow share a bounded camera-local mesh. Solo weather follows virtual time, including the debug time controls. Multiplayer weather uses real time so a guest's debug pause cannot stall the transition.

The host sends the source mix, destination and age over the existing reliable world stream when weather changes and when a guest joins. Guests advance the blend between messages. Snapshot delivery may lag by the network transit time. The roster check used by the sky clock also protects weather commands. Winter Valley uses session protocol 13 so that every player in a session supports weather.
