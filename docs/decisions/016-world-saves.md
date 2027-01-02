# 016 Winter Valley saves and guest identity

Version 4 adds each player's snowmobile, see [decision 019](019-sled-upkeep.md). Version 5 adds each player's money, see [decision 020](020-village-and-shop.md). Version 6 raises the backpack from 12 to 30 kg and drops the limits per kind of item. Only weight and slots count. Version 7 adds the garage, see [decision 028](028-snowmobile-garage.md). Version 8 makes fuel cans weigh what they hold, and older cans get their new weight when the world opens. Version 9 adds rumours, see [decision 033](033-rumours.md).

Winter Valley raises its session protocol ID whenever shared data changes. The current one is in [lobby.rs](../../sandbox/game_app/src/menu/lobby.rs). The prototypes have their own. A guest opts into a persistent Iroh endpoint key when joining. The transport loads or creates the key on its worker. The host uses the authenticated remote public key, rejects simultaneous use of the same identity and reserves a local owner entry. Guests on the same OS profile share one identity. This also makes their endpoint recognizable across hosts.

The host binds connection numbers to packs for the current session. Departures move the pack to an offline table before new arrivals are attached. A version 3 RON save combines both tables, the cache, remaining wood, seed and next item number. Session numbers and Bevy entities are transient. Only active packs and camp data travel to peers. Guests issue requests by item number. The host checks ownership, range, weight and stock before transferring the complete item.

Item numbers are unique within a world and fit the upper 24 bits of a command. The catalog defines default weight and whether an item accepts a variable weight. Condition starts at 100 percent. Each instance stores its slot. Only firewood and jigs can share slots. Fish keep individual weights and tools keep individual condition. Version 1 and 2 saves receive deterministic slots when loaded. The version bump prevents older programs from silently rewriting a new inventory.

The low command byte encodes the source container and destination slot for a drag. The upper 24 bits of the operation still name the source item. The host checks both bags before committing an exchange. The hotbar and backpack share capacity. Selection and pointer state stay local.

Singleplayer and hosted games have separate files. An exclusive file lock prevents concurrent writers. Saves are small and synchronous on change. Revisit frame time as offline packs grow. A synced temporary file replaces the primary after staging its previous version as a backup. Loading checks the version, item properties, capacities and unique numbers. An unreadable world without a usable recovery path disables saving for that session.

The file handling lives in `game_storage` in the engine, which the [pressed snow](018-shared-snow.md) also uses. The game parses the bytes and chooses what happens without a usable backup. The world refuses to open, and the snow starts over. A damaged world is renamed to `.ron.damaged` when its backup takes over.

The gear tests cover legacy migration, recovery, locking and item properties. The multiplayer restart test moves an auger, reconnects another profile to the same slot and then restores the original guest. Clients use isolated directories to check that joining never writes a world.
