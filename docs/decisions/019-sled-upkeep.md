# 019 · Fuel, belt wear and damage

**Requested by the owner on 2027-01-01.** Implemented in step V0.1.4g. The owner asked for fuel, damage and repairs so that long trips need planning. The numbers and details below are defaults that playing can change.

## What

- **Three values.** Each machine has fuel in millilitres, and a drive belt and body in hundredths of a percent. An empty tank or broken belt stops the engine. A belt below 15 % slips, down to 60 % of the pull. Damage only weakens the engine, down to 45 % of its pull. The worse of the two counts, so a crash never ends a trip by itself.
- **Use.** Fuel follows throttle, belt speed and the square root of the model's engine power, because strong engines rarely work at their limit. The belt wears with throttle and much faster when the track spins. Damage comes from sudden changes of velocity within one simulation step, which the engine reports as `VehicleState::knock`. Eight machines at full throttle for 20 seconds over real terrain only passed the limit in about a dozen steps, nearly all of them collisions.
- **Repairs.** A carried fuel can, belt or tool kit works anywhere. The camp refuels and repairs for free, and refills cans. Since V0.1.18 a can weighs what it holds, so the camp fills only as much as the backpack can carry. Session 22 keeps older builds out.
- **Authority.** The computer that simulates a machine measures its use, applies an empty tank at once and reports once a second. The host limits each report, ignores senders more than 60 m from the machine, keeps the values and decides all repairs.
- **Saving.** Each player's own machine is stored under the same lasting identity as the backpack. Save version 4 adds them, and gives older worlds the spares once. Wear is saved every 30 seconds and when the world or game closes. Session ID 9 keeps older builds out.
- **Debug commands.** `repair` restores the belt and body, and `refuel` fills the tank. The host checks that the requester is riding the specified sled, then saves and shares the result. Wear that is still pending is counted before every repair, so damage from just before it cannot return after it. Test rides already have temporary protection. These commands require debug tools on the host and use session protocol 20.

## Consequences

- Sleds still return to the start with each session, so nobody is stranded for good. Saving positions later needs another way out, such as towing.
- Belts and tool kits are used up. The [shop](020-village-and-shop.md) sells more since V0.1.6.
- Wear travels with the complete shared state, at most every two seconds.
- A modified guest can under-report its own use, as with its driving.
