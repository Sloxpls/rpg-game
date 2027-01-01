# 012. Private sessions with a local host

The desktop must remain playable offline. A friend should be able to join an invited session without configuring a router or installing a VPN.

The host process will own the simulation and world saves. Guests will submit input. Closing the host ends the session. This avoids a dedicated game server but makes the host responsible for availability and upload capacity.

Evaluate Iroh in MP.03–04. Direct paths are preferable, but restrictive networks may need a relay. Verify service limits, latency and availability before promising internet connectivity. A self-contained invitation avoids a separate short-code lookup service. It must include temporary authorization, never a private key.

MP.01–02 only implement desktop navigation in game_app. Bevy UI is already available there. Keep headless simulation independent of UI and defer new networking crates until the transport experiment.
