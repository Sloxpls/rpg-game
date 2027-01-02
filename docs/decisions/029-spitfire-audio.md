# 029 · Spitfire startup completion and local loop processing

Status: accepted for the owner-requested audio repair, 2027-01-02.

Keep the existing generic audio crate and sandbox adapter. The engine exposes a
retained one-shot and an explicit completion marker produced from `AudioSink::empty`.
The sandbox owns mount identity and the Off/Starting/Running lifecycle. Only asset
handles exist at application startup. Loops are created after completion, with RPM
mixing gated on the idle sink starting. Stop and remove owned voices on dismount.

A timer cannot establish completion while assets load, devices are unavailable or
playback stalls. Missing playback therefore fails closed: the engine stays in
Starting and can be cancelled by dismount. Completion reports backend consumption,
not physical speaker latency. A frame of handoff latency is acceptable; startup and
loops must never be scheduled concurrently. Mixer initialization updates both queued
PlaybackSettings and existing sinks, preventing stale gains across remounts.

Author PCM loops offline from the existing recordings, using deterministic stable
section selection, stereo correlation alignment and overlap crossfades. Keep Bevy's
buffered Rodio repeat backend: a sample-exact regression establishes that it adds no
padding between iterations. Avoid replacing a working audio backend to mask bad
recording boundaries. Short-source repetition and hardware underruns remain separate
listening concerns.

Keep the shared gains in validated `config/audio.default.ron`. The menu's master and
music sliders save to the Git-ignored `preferences/audio.ron` (`saves/audio.ron` until 14.12) on release and display
persistence failures. Generic audio contains no
snowmobile rules, and the sandbox only reads vehicle telemetry. No physics, session
formats or simulation timing changes are part of this decision.

See [processing and verification](../SPITFIRE_AUDIO.md). The recordings
are tracked in this repository and their distribution rights are unverified.
