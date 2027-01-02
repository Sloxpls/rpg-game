# 032 · Keep the place of a guest whose connection breaks

**Chosen on 2027-01-02 in step MP.12.** The owner approved the step, not each detail below.

## What happens

- After 10 seconds of silence a connection counts as lost. The guest then tries to reconnect for up to a minute, and the host keeps its place just as long.
- The place keeps its number. The guest's figure, machine, pack and open requests therefore stay the same, and nobody can appear twice. The figure stands still meanwhile. The guest can go on driving and sees a message.
- A host that quits says so. That ends the session at once, without attempts to reconnect. If the host's computer or its network dies, the guests give up after a minute.
- A guest that leaves on purpose frees its place at once.

## How the host knows who it is

Every connection is encrypted and proves the key of the other computer. The host gives a place back only to the key that had it. No invitation is needed, so it also works after the code has expired, and there is no new secret that could leak. Whoever starts over with an invitation within that minute gets a new place, and the old one ends.

## What games have to do

What was on its way when the connection broke can be lost. `NetworkSession::reconnections` counts up when a player is back. Send again whatever has no answer yet. Winter Valley repeats an open equipment request, which the host takes only once, and sends the pressed snow again. Poses and the shared state need nothing.

## Alternatives

Letting the guest join again as a new player would have been less work. It would have moved the guest to the start, because [a returning guest](016-world-saves.md) is a new actor.
