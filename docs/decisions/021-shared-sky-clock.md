# 021 · Shared Winter Valley sky clock

The host sets the multiplayer time of day. Any connected player can use the debug console to request an hour from 0 to 23. The host checks the range and applies the request, then sends the current phase of the 45-minute cycle on the existing reliable world-message stream. Guests receive a sample on arrival, after a time change, and about once a second during play.

Multiplayer sky time advances at normal speed on every machine. Local debug pause and speed controls still affect the singleplayer sky. Guests advance between samples, so network delay can briefly put a guest’s sky behind the host’s.

The new messages use Winter Valley session ID 12 so everyone in a session has the same clock protocol. Sky time starts at sunrise for a new session.
