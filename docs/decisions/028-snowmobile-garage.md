# 028 Workshop garage and test rides

Each profile owns a Spitfire and can buy each additional model once. The host checks the price, balance, workshop, on-foot player and proximity of their unoccupied machine. A switch keeps its entity and network number so existing rider and replication links survive. The selected model drives the local physics profile and all clients’ visual scenes. Changing profiles resets velocity and replaces the hull and mass.

World save 7 keeps the active machine’s condition in the existing sled record. A fleet adds the active model and parked machines with individual condition. Older worlds inherit the starter with their original wear. Saves use persistent profile keys. Session 19 sends the live selection and model-tagged wear so delayed reports can reach a parked machine.

An F5 test ride requires debug tools on the host. It uses the owner's existing machine, moving it beside the player if unoccupied. The ride has separate temporary protection and never enters the saved fleet. Use `spawn sled owned` to return. One existing engine sound set serves all models.
