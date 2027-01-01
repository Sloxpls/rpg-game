# 014 · Temporary game portal and shared private sessions

The Windows [developer portal](../../Start-Dev-Portal.bat) is a test launcher. It starts the existing game binaries in separate processes and passes a startup mode. Each session runs a private executable copy so a running host does not block a build for the guest. The standalone launch commands and the release launcher remain available.

[game_network](../../shared/game_network/) owns the existing Bevy-free worker and wire types. Each app passes its own `SessionProtocol` ID, so a new game needs no transport change. The transport accepts a connection only when both IDs match. M1.06 moved the three existing IDs to their apps unchanged, so older builds stay compatible. [game_sessions](../../shared/game_sessions/) owns the reusable prototype lobby, session transitions, guest input collection and pose synchronization. It also exposes the startup modes used by all three apps.

The host runs the normal controller for local and guest actors. Each guest sends controls and displays authoritative transforms. The app supplies actor spawn and appearance and selects its local camera. The RPG consumes the shared input for walking and jumping. The snowmobile consumes it for throttle, steering and braking. On the snowmobile protocol the held-action wire field named `slow` carries braking, so no packet format change is needed.

Winter Valley continues to use its existing lobby and ECS adapter. The engine has no dependency on either shared session crate. The portal can be removed without affecting direct game launch or the shared session code.
