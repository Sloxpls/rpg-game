# 018 · Share pressed snow as strokes and save it as quads

**Accepted by the owner on 2027-01-01.** Implemented in step V0.1.4d.

## Why

Each computer used to derive the tracks of remote machines from their poses, so players saw slightly different ruts. A late guest saw none, and all tracks disappeared with the session.

## What

- **Strokes.** The computer that simulates a machine knows exactly how deep each ski and the belt press. It describes that as short strokes of 13 bytes in whole centimetres and 5 mm depth steps, at most 180 per second and machine. Guests send theirs to the host as commands. The host drops strokes that are too long, deeper than the loose snow or more than 60 m from the player, and passes the rest on to the others.
- **Quads.** A 3 m quad is 576 depths. A newcomer gets every pressed quad, nearest first and compressed, at no more than 16 quads every 50 ms. A guest that falls far behind also gets quads instead of old strokes.
- **Merging.** Ruts only get deeper and banks never fill a rut. The result is therefore the same in any order and with repetitions, so strokes and quads can overlap freely.

Other players' strokes are applied 100 ms late, because their machines are also [shown that late](015-session-channels-and-vehicles.md).

`game_network` gained one more stream per guest for ordered messages from the host: `send_message` and `take_messages`, up to 16 KiB each. A full queue refuses the message and the host tries again later. This changes the wire format, so all session IDs were raised.

## Saving

The host and singleplayer keep pressed snow in `winter-host.snow` and `winter-solo.snow` beside the [world save](016-world-saves.md). Guests save nothing. The file has a format version, the world seed, the quads and a checksum from the zlib format. It is written by a separate thread every 30 seconds while the snow changes, and when the world or the game closes. The previous file stays as `.snow.bak`. An unusable file, or one from another world, is renamed to `.snow.old`. A file from a newer version is left alone and nothing is saved over it.

The snow has its own file because it grows with the driven distance, while the equipment file is rewritten after every item move. An unusable snow file also never blocks the equipment.

A generated 10 km drive gave 435 kB on disk. Saving took 0.10 s on the other thread and loading 0.12 s in a development build.

## Alternatives

- **Only quads.** Simple, but a moving machine changes the same quads many times per second. By estimate that costs the host about ten times more upload.
- **Only strokes.** The list would grow every time someone drives in the same track.
- **The shared state.** It is limited to 64 KiB and is resent after every change.

## Consequences

- After a crash up to 30 seconds of tracks can be missing.
- The merge rules apply between blizzard resets. See [decision 022](022-winter-valley-weather.md#blizzard-track-resets) for reset ordering.
- A guest whose jump is refused by the host keeps the strokes it made there on its own screen until it rejoins.
- People on foot still walk at the height of the untouched snow.
