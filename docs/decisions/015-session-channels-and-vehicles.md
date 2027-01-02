# 015 · Separate reliable session data from poses, and let drivers simulate their machines

**Accepted by the owner on 2027-01-01.** The channel is implemented in step V0.1.1. Driver simulation is implemented in step V0.1.3.

## Two kinds of data

Poses and input are replaced 20 times per second, so a lost packet does not matter. They stay in QUIC datagrams as described in [decision 012](012-local-host.md).

Inventories, purchases and catches must arrive. They previously traveled inside every pose packet, with a limit of 640 bytes and a largest possible equipment state of 548 bytes. Any addition could have exceeded the limit, which stopped the host. They now use three [QUIC streams](../../shared/game_network/src/reliable.rs) per guest.

| Direction | Call | Behavior |
| --- | --- | --- |
| Host to guests | `set_shared_state`, `shared_state` | Up to 64 KiB, sent when it changes. A late guest receives the current state at once. A slow guest can skip to the newest state. |
| Host to one guest | `send_message`, `take_messages` | Up to 16 KiB each. Messages arrive once and in order while connected, see [lost connections](032-reconnect.md). Added for [pressed snow](018-shared-snow.md). |
| Guest to host | `send_command`, `take_commands` | Up to 1 KiB each. Commands arrive once and in order while connected. The host tags them with the authenticated sender. |

Queues are bounded. A full queue pauses the sender instead of dropping commands. A peer that announces an oversized message is disconnected without affecting the others. The transport never interprets the bytes. Each game owns its format and validates every command.

The whole shared state is resent after a change. That is simple and sufficient for equipment. Split it by area or send differences when measurements show a need, for example once many lakes and buildings exist.

## Who simulates a snowmobile

Host simulation would delay a guest's steering by a full round trip plus smoothing. Prediction with correction would hide the delay, but it is the hardest option to build with suspension and snow contact. The driver's computer therefore simulates the machine being driven and the host relays its pose. Every computer already builds the same terrain collision.

The host numbers every change of driver. Each pose carries that number, so a late packet can never move a machine that has changed hands. Stepping off sends the final pose over the reliable channel, which keeps the machine exactly where the driver left it.

Others see a machine about 100 ms late plus the network delay. Each pose carries the driver's own time, so uneven packets still play back at an even speed. The same smoothing for walking can follow if it is needed.

A session holds at most eight machines. A newcomer to a full world gets a free one moved to the start, preferably one whose owner has left. Someone who returns under the same [lasting identity](016-world-saves.md) gets their own machine back, moved to the start, so rejoining never adds one. If another player is riding it, the newcomer gets a new one.

The cost is weaker protection against cheating, which is acceptable between invited friends. Collisions between machines can look slightly wrong. The host keeps lasting values and refuses movement above 110 m/s beyond a short allowance. Walking keeps its current host simulation. Towing between two drivers needs its own design after version 0.1.
