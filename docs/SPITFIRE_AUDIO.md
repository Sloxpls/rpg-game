# Spitfire 340 audio

The generic mixer, playback helpers and backend completion observation live in
`engine/game_audio`. `sandbox/game_app/src/snowmobile_audio.rs` owns local rider
selection, the engine state machine and RPM approximation. All four snowmobile models use it.
Vehicle physics is read-only input to this presentation code.

## What the game plays

The game plays one continuous voice that `snowmobile_audio/hybrid.rs` computes from three recordings in
`assets/audio/spitfire_hybrid`: idle, medium and full. It follows a model of engine speed with a clutch, and adds a whine from the speed of the track.

1. Mounting plays the startup recording once. The engine gives no drive and the brake holds until it has ended.
2. Then the continuous voice starts. It has no loop points to hear, because it blends the recordings where their waves match.
3. Dismounting, losing the rider, removing the machine or changing machines stops and removes every voice.

If the startup sound never reports its end, as without a sound device, the engine starts after 8 seconds. With `startup: 0.0` in the
settings it starts at once. `spitfire_audio_device_lifecycle` checks all of this twice on a real sound device.

The following sections up to [adjusting the sound](#adjusting-the-sound) describe the earlier mixer with separate loops. It only runs in tests without an audio
plugin. The startup recording still comes from there.

## Lifecycle of the earlier mixer

Startup loads handles only. Mounting creates one retained startup voice. `Starting`
creates no idle, medium or full-throttle entities. The generic engine marks the
one-shot finished only after an actual `AudioSink` reports `empty()`. No duration
timer or missing entity is treated as successful playback. Missing assets or an
unavailable device therefore leave the engine safely in `Starting` until dismount.
Bevy logs asset/device errors. There is deliberately no timed fallback to loops.

On completion the app removes startup and creates four loop voices, initially
mixing only idle. Subsequent frames enable RPM mixing only once the idle sink exists. Two full recordings alternate
between mounts; only one has a nonzero gain. Dismount, rider loss, machine removal
and changing machines stop and despawn every owned voice and reset the mixer.
The local rider must carry `CameraTarget`; remote occupied machines do not trigger
local engine audio. Plugin composition registers each plugin once.

The order is steering -> completion observation -> vehicle audio -> mixer -> sink
synchronization. Queued voice playback settings are initialized before Bevy creates
sinks in PostUpdate. Playback completion follows the backend's consumed sample
stream, not a physical speaker measurement; device buffering and one update of
handoff latency remain platform dependent.

## Local processing

Run from any working directory:

```powershell
./tools/process-spitfire-audio.ps1
# If FFmpeg is not on PATH:
./tools/process-spitfire-audio.ps1 -FFmpeg 'C:/path/to/ffmpeg.exe'
python tools/test_process_spitfire_audio.py
```

Requires FFmpeg, Python and NumPy. The script never downloads anything. It always
reads the five original WAVs in `assets/audio/snowmobile` and writes stereo 48 kHz
PCM16 to `assets/audio/spitfire_tuned`. Originals are never overwritten. The helper
also writes `analysis.json` with source/output SHA-256, LUFS, RMS, peaks, spectral
centroid stability, envelope stability, selected times and continuity measurements,
and paired SVG waveform envelopes. Repeat runs on the same tool versions produce
identical WAV bytes. Tool version changes can change decoding or analysis results.

Candidate sections are ranked by relative RMS, spectral centroid movement and
spectral flux using 100 ms analysis frames. The best 1.5 s region is selected, then
the end is aligned by stereo waveform correlation within an 80 ms search window.
A 120 ms cosine overlap with correlation-aware power compensation joins the tail
back into the head. Both stereo channels share the alignment and crossfade. The
output omits the consumed overlap, so the final-to-first sample transition is an
ordinary adjacent sample pair. This is not a fade to silence or a volume-only fix.

The extraction's startup [291,294] and idle [293,296] overlap by one second. Local
PCM comparison confirmed correlation 1.0. Idle selection excludes the first 1.05 s,
keeping that startup tail out of its loop. The complete startup recording remains a
one-shot, with only 5 ms edge de-clicking and attenuation.

## Measured output

Measurements before runtime gains, using FFmpeg 9.1 on the supplied recordings:

| Clip | Original LUFS | Tuned LUFS | Selected source seconds | Loop duration |
| --- | ---: | ---: | --- | ---: |
| Startup | -7.5 | -17.5 | Complete recording | One-shot, 3.000 s |
| Idle | -9.1 | -20.0 | 1.500–2.990 | 1.370 s |
| Medium | -8.3 | -11.5 | 0.000–1.477 | 1.357 s |
| Full 1 | -7.7 | -8.8 | 1.450–2.913 | 1.343 s |
| Full 2 | -7.7 | -8.8 | 2.600–4.033 | 1.313 s |

Full 1's wrap step relative to its internal 99th-percentile sample step falls from
4.71 to 0.435; Full 2 falls from 1.73 to 0.204. This gain-independent measure shows
the discontinuity was fixed independently of attenuation. All loops pass the
maximum 1.5 continuity ratio check. Medium falls from 2.50 to 0.209 and idle from
0.835 to 0.288. No processed samples clip. The sources reach full scale; any existing distortion
cannot be undone by attenuation.
The short, noisy source recordings still contain natural variation; automated
spectral stability is a proxy for steady RPM, not a measured tachometer signal.
Longer clean sustained recordings would reduce audible repetition further.

Bevy 0.20.1 uses Rodio 0.22.2 `repeat_infinite()` for looping. Rodio buffers the
source and returns the first sample immediately at the wrap. A device-free Rust
regression verifies eight repetitions of stereo PCM without inserted silence or
missing samples. No backend replacement or per-loop entity restart is needed.
Hardware underruns and subjective loop quality still require listening on the
intended output device.

## Adjusting the sound

The master, music and effects sliders save to the Git-ignored `preferences/audio.ron`, with the previous version beside it. Only these
three gains override the shared defaults on startup. Drag a slider or hover
and press Left/Right. Changes apply immediately and save on release; save failures
are shown beside the value. The other gains can be edited in `config/audio.default.ron`
and take effect after restart. To try other gains without sharing them, copy that file to the
Git-ignored `config/audio.ron`, which then replaces it on this computer. `master`, `startup`, `idle`, `medium` and
`full_throttle` accept finite gains from 0 to 1. `master` scales everything, `music` the menu
theme and `effects` the sounds of the world. A file without `effects` comes from a version whose master volume did not
reach the music. It is read so that everything stays as loud as it was.

## Other players

You hear the machine of another driver from where it is, fully up to 6 m and not at all from 250 m. In between it is half as loud at twice the distance. Poses on the network carry no throttle, so `snowmobile_audio/hybrid/others.rs` guesses it from how the machine moves. An empty machine is silent.

The medium-only plateau spans normalized audio RPM 0.36–0.72. Equal-power fades
connect idle and medium over 0.08–0.36 and medium and full over 0.72–0.98. Audio RPM
rises over a 0.5 s response time to make the medium transition audible. Pitch ranges
are modest and mixer-smoothed. Change `weights` and the response constants in the
sandbox adapter to alter transitions; no vehicle simulation settings are changed.

For different processing gains, edit the explicit dB values in the Python helper
and rerun the PowerShell entry point. Do not edit the processed files as new inputs.

The original and tuned recordings are tracked in this repository. Their distribution
rights have not been verified, so settle that before releasing the game. See [asset sources](ASSET_SOURCES.md).

## Verification commands

```powershell
cargo fmt --all -- --check
cargo check --locked --workspace
cargo test --locked -p game_audio -p game_app --lib
# Requires an audio device; plays two mount cycles:
cargo test --locked -p game_app --lib spitfire_audio_device_lifecycle -- --ignored --nocapture
```

Headless lifecycle tests cover no startup loop entities, delayed/missing sink,
completion, no repeated startup, dismount, cancellation, remount, rider locality and
mixer reset. The ignored device test exercises real sink completion, all RPM layers,
both full recordings and cleanup without modifying physics.
