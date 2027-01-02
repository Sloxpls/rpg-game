# 012. Private sessions with a local host

The desktop must remain playable offline. A friend should be able to join an invited session without configuring a router or installing a VPN.

The local host simulates walking. Guests submit input. Snowmobiles are simulated by their driver, see [decision 015](015-session-channels-and-vehicles.md). Closing the host ends the session. This avoids operating a dedicated game server and makes the host responsible for availability and upload capacity. World saves belong to the host, see [decision 016](016-world-saves.md).

The [desktop menu](../../sandbox/game_app/src/menu.rs) owns session entry and the clipboard. [game_network](../../shared/game_network/src/lib.rs) runs independently of Bevy. The [ECS adapter](../../sandbox/game_app/src/multiplayer.rs) maps participants to actors. Keep invitation tokens private and out of logs and captures.

## Transport and admission

The prototype uses Iroh 1.7.0 with the minimal preset plus default production relays. The public endpoint address is carried in the invitation so no DNS-based endpoint publication or application rendezvous service is required. Automatic router mapping is disabled by omitting Iroh's portmapper feature. A host owns an ephemeral endpoint key and a random 256-bit invitation token, valid for 15 minutes according to the host's monotonic clock. The invite has an explicit version and a bounded encoded address. The guest checks the version and expiry before dialing; the host checks the proof again after QUIC authenticates the endpoint. Closing the host revokes the invite and drops connections. Network I/O and shutdown run on the worker independently of the frame loop.

## Walking co-op

The lobby supports one host and up to seven guests. Connections are authenticated before admission and receive a host-assigned monotonic session ID. Display labels are generated from these IDs, avoiding duplicate or impersonated names without needing a user-account schema. Admission and rejection use a reliable bidirectional stream, then the current roster, start flag and authoritative player poses are repeated in full QUIC datagrams. The host derives identity from the authenticated connection. Inputs omit the target player ID.

A 20 Hz datagram cadence avoids reliable-stream head-of-line blocking for replaceable state. Fixed, bounded little-endian fields fit into a single datagram even at capacity. The transport rejects malformed, non-finite, out-of-range and stale input, and movement becomes neutral after 500 ms without a fresh sample. Jump pulses and relative look accumulation survive frame-to-network sampling. Full roster/pose snapshots allow late join and recover naturally from dropped datagrams. The client exponentially blends toward the newest pose and has no gameplay prediction yet. The host simulates all player movement with the existing controller. Physics object replication is deferred to MP.09. Network sessions have no dedicated game server, but public relay service availability is still an external dependency.

## Open verification

Local direct connections and the forced public-relay test have passed on one computer. MP.04 still needs clipboard, direct and relayed tests on two networks. Follow [Network verification](../DEVELOPMENT.md#network-verification) and confirm relay terms, capacity and latency before promising internet support.
