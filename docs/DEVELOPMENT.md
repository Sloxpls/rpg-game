# Development

Start at the workspace root. [Setup](#setup) · [Required checks](#full-verification) · [Winter drive](#winter-drive-smoke-test) · [Network](#network-verification) · [Desktop probes](#desktop-regression-checks)

## Shared Git workflow

The shared branch is `master` at [Sloxpls/rpg-game](https://github.com/Sloxpls/rpg-game). Each developer should use their own authenticated GitHub account with write access to the repository. Git for Windows includes Git Credential Manager, which handles browser sign-in when required. For a new clone, run:

```powershell
git clone https://github.com/Sloxpls/rpg-game.git
Set-Location rpg-game
git config --local pull.rebase true
```

For an existing clone, the last command enables rebasing by default; confirm the upstream with `git branch -vv` and remote with `git remote -v`. Before each approved development task or checkpoint batch:

```powershell
git rev-parse --show-toplevel
git status --short --branch
# Continue only with a clean working tree.
git pull --rebase
```

In Claude Code, a hook in `.claude/settings.json` runs [`tools/session-sync.sh`](../tools/session-sync.sh) at startup and after `/clear`. It pulls with rebase when tracked files are clean and reports the result. It skips uncommitted changes and aborts a conflicting rebase. Still pull before each later task in the same session.

Proceed only if the pull succeeds. After making and verifying the intended changes, review the diff, stage only those changes, then:

```powershell
git diff --cached --check
git diff --cached
git commit -m "Describe the verified change"
git pull --rebase
# If the rebase incorporated upstream changes, rerun affected checks before pushing.
git push
git status --short --branch
```

Stop on failed commands, unresolved conflicts or unexpected local edits; preserve both developers' work. Never use a force push to resolve a rejected push. Normal pushes for approved work are authorized, but starting the next roadmap batch still requires approval.

Git needs access to GitHub and permission to update local metadata. If a command fails, preserve the work, resolve the reported problem and verify synchronization against the upstream branch. Keep the primary checkout authoritative. Do not copy history from old build directories.

## Setup

On Windows install Visual Studio Build Tools with Desktop development with C++ and Windows SDK, then Rust via rustup using the MSVC host. On Ubuntu install build-essential, pkg-config, libasound2-dev, libudev-dev, libx11-dev, libxi-dev, libxkbcommon-dev, libwayland-dev and libvulkan1. Use a graphics driver with Vulkan or DX12 support for the window.

If dependencies were fetched into target/cargo-home on Windows, set `$env:CARGO_HOME="$PWD\target\cargo-home"` in each new PowerShell session before running Cargo. Cleaning target also removes this local cache.

Run `cargo fetch --locked` and `cargo tree --locked -d` from the root. Keep `Cargo.lock` tracked. See [Toolchain](TECH_STACK.md) for version and feature ownership. Start the sandbox with `cargo run --release --locked -p game_app`.

Run `cargo test -p game_physics --test drop` to simulate three seconds without opening a window. The test checks that the cube falls and remains within 0.05 units of its expected resting height during the final half second.

## Focused checks

Use the smallest check that exercises the change during development. Run from the workspace root and keep the Cargo cache between edits. Avoid simultaneous Cargo commands competing for the same build directory.

- For instructions and documentation, check the diff and relevant links or commands. No Rust build is needed.
- For content or configuration, run the owning loader or validation tests. Exercise affected gameplay when behavior changes.
- For an isolated Rust edit, check formatting for that package and run its relevant tests, e.g. `cargo fmt -p game_player -- --check` and `cargo test --locked -p game_player`. Use `cargo check --locked -p game_app` for a quick integration check when needed. Test affected callers and run the relevant desktop probe for visible changes.
- For launcher changes, verify the affected launcher, working directory and build mode. Use `cargo build --locked -p game_app` for a development build. The developer portal and `run-game.ps1` use the `play` profile instead. It keeps the checks and material reloading of a development build, but the first build of each game takes three to six minutes. Later builds take about ten seconds. Reserve release builds for performance measurements and distribution.

Escalate to [full verification](#full-verification) for shared contracts, architecture, dependency or feature changes, broad impact, uncertain scope, milestone sign-off or releases. Report what actually ran and any remaining gaps. CI still runs the workspace checks on pushes and pull requests.

## Full verification

Run the four workspace checks from the root. CI uses the locked graph. For a source edit, format the intended files before checking. Avoid formatting unrelated work.

```sh
cargo fmt --all -- --check
cargo check --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

Also run the [boundary checks](#checking-module-boundaries). Use `cargo nextest run --locked --workspace` when available for faster feedback. Keep the full Cargo run for verification. The default test runs skip desktop GPU probes and the forced-relay diagnostic. Record what you ran, failures and skipped checks. Historical test counts and screenshots describe earlier builds.

For visible changes, exercise the affected path using the [controls](../README.md#playing-winter-valley) and applicable desktop probes. Check held A/D, W/S with mouse steering, camera-relative stick walking, sprint, pointer release and recapture after Alt+Tab. Check F1 metrics, F2 outlines and grid, F4 free flight and return to chase, then quit. Use the meadow probes for grass and camera comparisons.

## Checking module boundaries

From the project root in PowerShell, run the dependency check and the independent headless build. The check reads Cargo metadata and the active dependency tree. A workspace build alone can hide dependencies through Cargo feature unification.

```powershell
./tools/sync-skills.ps1 -Check
./tools/check-architecture.ps1 -TestHeadless
./tools/check-assets.ps1
cargo check --locked -p game_app --no-default-features
```

The [skill sync script](../tools/sync-skills.ps1) keeps the Codex and Claude Code skill copies identical to `tools/codex/skills/`. Run it without `-Check` after editing a skill.

The [architecture script](../tools/check-architecture.ps1) checks local package edges, Avian ownership, a Bevy-free transport dependency tree and headless dependency trees. It also checks that the rule rejects forbidden sample edges. With `-TestHeadless` it runs the workspace packages that omit the desktop and renderer, then each game independently with desktop features disabled. CI uses the same selection. The final command verifies the sandbox desktop build without debug tools. It still enables rendering.

For a focused edit, select one crate with `cargo test -p game_player` or `cargo test -p game_camera`. The app integration test uses synthetic mouse and keyboard state and exercises plugin ordering, camera-relative motion and player cleanup. It links the application dependencies but needs no display.

## Developer portal

On Windows, open [Start-Dev-Portal.bat](../Start-Dev-Portal.bat) with PowerShell 7 and Cargo installed. Choose a game and mode. For a local multiplayer test, launch Host and Join for the same game, copy the host invitation, paste it in the guest window, then start from the host. The portal stays open while each game runs. The **Open logs** button opens the per-launch build and error logs under `target/dev-portal/`.

Run `cargo test --locked --test local_session -p game_rpg -p game_snowmobile --no-default-features` for the two real local multiplayer paths. Run `cargo test --locked -p game_network --test session_protocol` for wrong-game rejection. These tests use direct connections and leave the clipboard alone.

## Standalone apps

Launch each application separately and choose **Singleplayer**. In the RPG, walk through the courtyard gateway, jump, pick up the rune stone with E and approach the end wall. On the snowmobile course, accelerate, steer, brake and find the fuel can. Close either window to exit.

```powershell
cargo run --locked -p game_rpg
cargo run --locked -p game_snowmobile
cargo test --locked -p game_rpg --no-default-features
cargo test --locked -p game_snowmobile --no-default-features
```

The headless tests supply input to the same gameplay systems as the desktop apps. They exercise RPG walking, jumping and wall collision plus snowmobile acceleration, braking and steering in reverse. The desktop builds resolve their bundled cameras and materials from their package paths, so launching from a different working directory also works within the checkout.

## Moving packages

Every package under `engine/`, `sandbox/`, `games/` and `shared/` sits two levels below the root. The binary resolves `config/`, `content/` and `assets/` from the working directory. Cargo runs package tests from their package directories. Several tests use `../../` and hidden-window probes set the working directory relative to `CARGO_MANIFEST_DIR`. Keep both directory depths intact. The launchers, CI exclusions and profiler also rely on package names.

## Village and snowmobile shop probes

After changes to villages, houses, the shop or the map, run `cargo test --locked -p game_app --bin game_app village_window -- --ignored` and inspect `target/village-*.png`.

After changes to the snowmobile models, the workshop shop or the F5 console, run `cargo test --locked -p game_app --bin game_app showroom_probe -- --ignored` and inspect `target/sled-*.png`.

## Graphics quality probes

### Winter Valley sky

Run the dedicated desktop probe from the workspace root.

```powershell
cargo test --locked --release -p game_app --bin game_app wilds::sky::tests::cycle_desktop_probe -- --exact --ignored --nocapture
```

Inspect `target/sky-{default,overview,close}.png` for the three camera presets at dawn. The probe submits `time set 8`, `time set 17` and `time set 20` through the debug console. In `target/sky-{sun,dusk,moon}.png`, check the sun in two positions, the warm dusk haze, and the moon and stars over dark snow and ice. The probe also checks that the dome stays centered on the scene camera and that the moon appears in the rendered image.

Run the winter drive with `RPG_NIGHT_DRIVE` set to `imported` or `procedural` to capture the headlight at midnight. Compare frames 50, 75, 170, 345 and 455 in `target/headlight-<model>-<frame>.png` for the stop, crawl, faster drive, parked sled and reverse. The probe asserts brighter light during the drive, a low beam in reverse and no beam when parked. Clear the variable for the daytime drive.

Run `cargo test --locked -p game_app --bin game_app wilds::snowfall::weather_desktop_probe -- --exact --ignored --nocapture` to capture the four weather conditions, the midpoint of the transition into a blizzard, all three camera presets during the blizzard, and the return to clear. Compare the horizon and near terrain in `target/weather-*.png`. Run the same command with the filter `weather_reaches_existing_and_late_guests` and omit the arguments after the filter to check the private-session path without a GPU.

### Rendering settings

Run `cargo test --locked -p game_app --bin game_app scaled_window -- --ignored --nocapture` separately from the native `debug_window` test. They share capture names and each needs its own desktop event loop. The scaled test checks 75% resolution before and after ultrawide resizing, MSAA off and 1024 shadows. Inspect target/debug-smoke-{45,75,105,815}.png for the three camera presets, diagnostic overlays and ultrawide HUD.

For isolated graphics comparisons, run these GPU probes from PowerShell. Each starts a separate hidden window at the configured 1280 x 720 reference resolution, takes a screenshot of the same stationary scene, and exits. Restore the stock window configuration before running if it has been customized.

```powershell
foreach ($variant in 'native','no-msaa','anisotropy','no-shadow','low-shadow','high-shadow') {
    $env:RPG_QUALITY_PROBE = $variant
    cargo test -p game_app --bin game_app quality_probe -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Quality probe failed: $variant" }
}
Remove-Item Env:RPG_QUALITY_PROBE
```

Compare `target/quality-<variant>.png` against `target/quality-native.png`. Look for smoother pillar and grass edges with 4x MSAA, retained checkerboard detail farther down the grazing-angle test strip with 16x anisotropy, disappearance of cast shadows when disabled, and sharper shadow boundaries as map resolution increases. The checkerboard uses a test-only mipmapped image with the global default sampler; it is not a production texture-loading feature. The probe checks the sampler descriptor in Bevy's render world, MSAA on the camera and directional shadow settings. The scene uses the same fixed simulation time and one changed graphics setting per run. These visual comparisons are not frame-time benchmarks.

## Scene post-processing probes

Run the same GPU probe with the following variants (one process each). Use the stock 1280 x 720 window. `post-reference` uses HDR, MSAA off and the default TonyMcMapface curve. All variants keep the same test-only corner, enhanced ambient illumination and emissive sphere. The reference leaves SSAO and bloom off, saturation neutral and physical exposure at EV100 9.7.

```powershell
foreach ($variant in 'post-reference','post-ao-low','post-ao-high','post-aces','post-agx','post-linear','post-reinhard','post-bloom','post-bloom-msaa','post-grayscale','post-bright','post-dark','post-scaled') {
    $env:RPG_QUALITY_PROBE = $variant
    cargo test -p game_app --bin game_app quality_probe -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Post-processing probe failed: $variant" }
}
Remove-Item Env:RPG_QUALITY_PROBE
```

Compare `target/quality-<variant>.png` against the reference: check indirect contact shading around the gray block and wall, highlight roll-off of the tone curves, a halo around the sphere without excessive washout at bloom 0.15, grayscale scene but colored HUD, and EV100 8.7/10.7 brightening/darkening lit meshes. The scaled variant combines medium SSAO, bloom, saturation 0.8 and 75% resolution; it should fill the window and preserve the HUD. The probe verifies the camera components and presence of actual SSAO render-world textures. SSAO variants require a supported GPU. See [decision 007](decisions/007-scene-post-processing.md) for compatibility and fallback.

## Optional lens-effect probes

Run the existing GPU probe separately for each variant at 1280 x 720. The test-only striped panels sit near, at the avatar's depth, and in the distance. The default probe uses LDR and MSAA off; the lens variants use a deliberately exaggerated f/0.05 for comparison.

```powershell
foreach ($variant in 'lens-reference','lens-gaussian','lens-bokeh','lens-gaussian-far','lens-bokeh-msaa','lens-motion-reference','lens-motion-enabled','lens-motion-msaa','lens-motion-combined') {
    $env:RPG_QUALITY_PROBE = $variant
    cargo test -p game_app --bin game_app quality_probe -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Lens probe failed: $variant" }
}
Remove-Item Env:RPG_QUALITY_PROBE
```

Compare `target/quality-lens-reference.png` to Gaussian and bokeh at 8 m and Gaussian at 19 m: the in-focus striped panel should stay sharper than the other depths. Bokeh with 4x MSAA tests multisampled depth. The motion variants record `-still` (frame 50), `-object` (frame 58, moving panel only), the unsuffixed capture (frame 65, moving panel and deterministic mouse-driven camera turn), and `-settled` (frame 90, movement stopped). Compare matching frames of the reference and enabled runs: blur should appear only with motion and disappear once the view stops. The combined variant uses HDR, medium SSAO, bloom, Gaussian, motion blur and 75% internal resolution. The HUD stays sharp. The probe checks the actual compiled render pipelines, auxiliary bokeh texture, motion-vector prepass texture and scene-camera settings. These captures use synthetic simulation time, as in the other quality probes.

Run the scaled desktop regression test with both optional effects enabled to exercise camera presets, diagnostic overlays, free flight and resizing:

```powershell
$env:RPG_LENS_SMOKE = '1'
cargo test -p game_app --bin game_app scaled_window -- --ignored --nocapture
Remove-Item Env:RPG_LENS_SMOKE
```

## Custom WGSL shader probes

Set `shader_preview: true` in the graphics block of `config/window.ron` and restart from the workspace root. The opt-in cube uses Bevy's normal mesh vertex stage and a file-backed plain WGSL fragment stage, with a UV checkerboard. It participates in the sandbox lifecycle and has no collision body, shadow or depth prepass. The logger distinguishes an asset load error from a native shader-module compile error, and reports the path `shaders/preview.wgsl` with the pipeline result. Bevy's own validation message provides the WGSL error detail. The preview is off by default, so the default scene skips this shader.

Run the desktop probes in separate processes:

```powershell
foreach ($variant in 'disabled','valid','scaled','missing','invalid') {
    $env:RPG_SHADER_PROBE = $variant
    cargo test -p game_app --bin game_app shader_probe -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Shader probe failed: $variant" }
}
Remove-Item Env:RPG_SHADER_PROBE
```

Inspect `target/shader-<variant>-default.png`; the valid variant also captures `-overview.png` and `-close.png`. The normal 1280 x 720 preview uses 4x MSAA, and the scaled variant uses 75% scene resolution with MSAA off and the native-resolution HUD. Missing and invalid variants use separate asset directories under `target`, so no shipped shader is changed. The disabled variant confirms there is no shader handle; valid variants assert the real GPU pipeline is ready; the missing variant asserts asset failure and no ready pipeline; the invalid variant asserts native shader-module failure for an undefined symbol. The non-preview scene must still render normally in the failure variants. These are native desktop probes, not a general validation service for arbitrary shader interfaces or a hot-reload guarantee. See [decision 008](decisions/008-custom-shader-preview.md).

## PBR texture material probes

Run each probe by its full test name with `--exact`. A filter of `material_probe` also selects the depth and surface probes. Running three window event loops in one process fails with `RecreationAttempt` on Windows.

The existing material palette accepts the named PBR format documented in [Asset pipeline](ASSET_PIPELINE.md), while preserving legacy color tuples. The desktop probe creates PNGs and material definitions in a unique asset directory under `target`, without changing the shipped sandbox.

```powershell
foreach ($variant in 'reference','maps','scaled','reload') {
    $env:RPG_MATERIAL_PROBE = $variant
    cargo test --locked -p game_app --bin game_app material_probe::material_probe -- --exact --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Material probe failed: $variant" }
}
Remove-Item Env:RPG_MATERIAL_PROBE
```

Compare `target/material-reference-default.png` (constant colors/factors) with `target/material-maps-default.png`, `-overview.png`, `-close.png` and `target/material-scaled-default.png`. The top row, left to right, is base color (blue/orange checks), normal (alternating light/dark shading), roughness (narrow specular highlight on smooth stripes), and the bottom row is metallic (reflectivity stripes), ambient occlusion (subtle alternating indirect-light attenuation) and combined maps (shared ORM image). The map probes assert texture handles and factors, UVs and tangents, the CPU image formats and actual GPU image uploads in sRGB or linear space, including distinct color/data handles for the same ID and shared packed ORM handles. The reload probe verifies the stable shared material handle, startup fallback for missing/corrupt PNGs, recovery after repairing them, preservation of the last usable material on invalid edited references and malformed RON, and successful replacement followed by restoration of a legacy tuple. Inspect `target/material-reload-{initial,retained,recovered,legacy}.png` for the corresponding visible results.

The native render uses 1280 x 720 with 4x MSAA; the scaled variant uses 75% scene resolution with MSAA off. Reload requires a debug build. These probes use synthetic time and synchronous pipeline compilation; they do not establish frame-rate cost or validate other hardware/backends. See [decision 009](decisions/009-pbr-texture-materials.md) for GPU/CPU tradeoffs and the limits of the current texture-loading workflow.

## Surface depth and displacement evaluation

Run the height probe variants in separate desktop processes from the workspace root:

```powershell
foreach ($variant in 'flat','occlusion','relief','geometry','scaled','reload') {
    $env:RPG_HEIGHT_PROBE = $variant
    cargo test --locked -p game_app --bin game_app material_probe::depth::height_probe -- --exact --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Height probe failed: $variant" }
}
Remove-Item Env:RPG_HEIGHT_PROBE
```

The probe builds matching 64 x 64 color, normal and depth PNG fixtures in a separate asset root. Compare `target/material-depth-<variant>-{default,overview,close}.png`. `flat` uses base color and normal mapping only, `occlusion` adds the production depth map (0.05 scale, 16 layers maximum), `relief` adds Bevy's five-step binary refinement, and `geometry` replaces the reference plane with a truly displaced 64 x 64 quad grid (0.2 m maximum recess on a 4 m surface). All use the same camera presets and lighting. The `scaled` variant uses occlusion mapping at 75% scene scale with MSAA off and the native-resolution HUD. The probe checks the actual linear GPU depth texture, material settings, vertex counts, tangent attributes and a physics ray through a recessed joint: the box collider remains at the undisplaced front plane in every variant. The mesh geometry test separately asserts vertex count, depth range and actual position changes. The debug-only `reload` variant uses the normal production cuboid mesh, tests adding a missing depth image, repairing it, and removing the depth reference without changing handles or collision. Inspect `target/material-depth-reload-{initial,retained,recovered,removed}.png`.

See [decision 010](decisions/010-surface-depth.md) for the displacement tradeoffs.

## Emission and opacity probes

Run each desktop variant in a separate process from the workspace root:

```powershell
foreach ($variant in 'native','hdr','bloom','scaled','reload') {
    $env:RPG_SURFACE_PROBE = $variant
    cargo test --locked -p game_app --bin game_app material_probe::surface::surface_probe -- --exact --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Surface probe failed: $variant" }
}
Remove-Item Env:RPG_SURFACE_PROBE
```

Inspect `target/material-surface-<variant>-{default,overview,close}.png`. The top row is a very dark reference, a uniform orange emissive panel and a patterned emissive panel. Compare the matching HDR and bloom captures to see the glow around emitting regions. The bottom row is the same orange RGBA map with four alpha levels, over a blue backing: opaque (all bands solid), mask (opacity 0.8, cutoff 0.5, two bands discarded), and blend (opacity 0.5, fractional transparency). `native` uses 1280 x 720 with 4x MSAA; HDR and bloom retain that resolution, while `scaled` uses 75% scene scale, MSAA off and HDR/bloom. The probe checks material factors, alpha modes, texture pixels and the actual GPU color image formats.

The debug `reload` variant renders two objects sharing a material: inspect `target/material-surface-reload-{initial,retained,recovered,legacy}.png`. It checks that a missing emissive image and an invalid cutoff retain the original mask; adding the image and correcting the definition atomically enables emission and blend, then a legacy tuple restores an opaque color-only material. Physics rays and shared material handles must remain unchanged throughout. See [decision 011](decisions/011-emission-opacity.md) for limitations.

The original GPU comparisons used Windows, an RTX 3060, Vulkan and driver 621.47. See [phase 5](ROADMAP-HISTORY.md#phase-5) for outcomes and the historical development notes at `28cfc59` for individual captures. Synthetic-time debug readings are unsuitable for release performance comparisons.

## Camera framing

Run `cargo run -p game_app --example camera_framing` from the repository root with a GPU and the stock meadow and camera settings. The example uses offscreen targets and synthetic desktop input. It writes the four views at both widths to `target/framing-<width>-<preset>.png`. Compare each pair at the same height and inspect the avatar and horizon.

The check compares 2560 x 1440 and 3440 x 1440. The orbit views check initial framing, both zoom limits, mouse motion and heading retention. They compare three points around the avatar to within 0.1 pixel. The first-person check covers eye height, avatar visibility, mouse pitch and position during scroll input. The wider view should add 440 pixels per side. Physical mouse sensitivity and OS display scaling require a separate manual check.

## GPU frame time

Run `cargo run --release --locked -p game_app` from the workspace root. Select Singleplayer, press F1 and wait for the GPU line to settle. Compare a stationary view with driving at the same resolution. Toggle F1 off and on to start a fresh sample window. The separate Frame line includes display waits.

The GPU line averages completed samples in milliseconds over each HUD refresh. A pair of timestamps brackets Bevy's root render graph, including camera and shadow work. Presentation, later readback commands and CPU simulation fall outside that interval. One asynchronous readback can be in flight. The timer skips busy frames and stops issuing timestamps when F1 is hidden.

- **Waiting for sample** means no result has arrived in this window.
- **Unavailable** means the window received only failed readbacks or invalid timestamp pairs.
- **Unsupported** means this renderer cannot provide safe encoder timestamps. The game still runs. This also covers the macOS presentation workaround used by Bevy 0.20.1.

The timer is part of `debug-tools`. For focused tests run `cargo test -p game_rendering --features gpu-timing`. Grass visibility checks use GPU culling whenever the renderer supports it, including builds without debug tools. See [decision 003](decisions/003-gpu-timing-and-culling.md).

## Opaque draws

Select Singleplayer and press F1 while driving. Use the debug window probe for the meadow fixture. The Opaque row samples Bevy's indexed and non-indexed Opaque3d indirect buffers once per HUD refresh, after GPU culling. Each snapshot covers one frame across the opaque views.

- **Calls** counts multi-draw batch sets, including sets with zero surviving commands.
- **Draws** counts commands in those sets after culling. Multiple commands can share one call.
- **Tris** counts submitted triangle-list primitives, including instances. Each visible meadow grass tile adds 1,950 triangles. Clipping and pixel visibility happen later.

This excludes shadows, UI, transparent geometry, debug lines and direct draws. A missing sample or an adapter without GPU culling and multi-draw count support shows unavailable. Builds with the HUD enable copying indirect buffers. The readback runs asynchronously after the GPU timing interval and stops when F1 closes. Use a build without debug tools for performance baselines.

## Memory readings

Run `cargo run --release --locked -p game_app`, select Singleplayer, press F1 and leave the panel open for several seconds. All memory values use MiB.

- **Game RAM** shows the game process's resident memory from Bevy's system diagnostics. On Windows this is the working set.
- **GPU allocations** shows live allocations tracked by the game's wgpu allocator when the backend exposes a report. It excludes unused reserved space and can include host-visible memory.
- **VRAM free / total** covers the entire active NVIDIA adapter, including other applications. Compare with `nvidia-smi --query-gpu=pci.bus_id,memory.free,memory.total --format=csv` using the PCI address from the startup log.

Only builds with the `debug-tools` feature include the panel. Bevy samples the process in the background. While the panel is open, a worker checks GPU memory about every two seconds. The driver query uses the selected adapter's PCI address and a two-second timeout. Missing counters, a missing NVIDIA utility or an unmatched adapter give an unavailable reading. Close and reopen F1 to request a new sample. To test parsing and the headless fallback, run `cargo test -p game_app --bin game_app`.

## CPU profiling

Run `cargo run --release --locked -p game_app --features profile-systems` from the workspace root. Use Winter Valley at 1280 x 720 and let startup settle. Compare a stationary window with sustained driving, then repeat with F1, F2 and F4 separately. Keep the same build profile and resolution across comparisons.

For the slowest systems on a drive that is the same every time, run the [measured drive](PERFORMANCE.md#the-drive) with system timings. It prints them for the loading, standing and driving part. Pictures and sound take part, so run nothing else meanwhile. The timings themselves make frames slower, so compare frame times with [check-performance.ps1](PERFORMANCE.md#compare-a-change) instead.

```powershell
cargo test --release --locked -p game_app --bin game_app --features profile-systems drive_profile -- --ignored --nocapture
```

Every two seconds the terminal lists completed game system calls in descending order of total elapsed time. Total is in milliseconds. Mean and peak are microseconds per call. Identical full system names share a row. The first window may include startup work. Use the reported window length when comparing totals.

The timer measures CPU-side elapsed time inside Bevy system spans, including waits and nested work. Parallel systems can overlap. Adding the rows cannot recover frame time or CPU utilization. GPU execution, deferred commands outside the span and engine or third-party systems are excluded. The profiler itself adds overhead. Use a normal build for frame-rate comparisons. The layer collects system names starting with `game_`. If the table is empty, check that RUST_LOG allows INFO spans from bevy_ecs.

## Memory after repeated loads

This opens and closes Winter Valley 12 times, for about 80 seconds. It fails when entities, meshes, images or materials stay behind in the menu, or when memory keeps growing. It saves nothing.

```powershell
cargo test --locked -p game_app --bin game_app repeated_loads -- --ignored --nocapture
```

## Desktop regression checks

Run `cargo test -p game_app --bin game_app debug_window -- --ignored` separately on Windows with a GPU. The hidden window uses synchronous pipeline compilation so early captures include meshes. Inspect target/debug-smoke-{45,75,105,135,240,285}.png for the normal, wireframe, combined, grid, paused inspector and free camera views. The test changes its working directory to the project root.

Run `./tools/check-framing.ps1 target/reference -Record` once with a fresh directory, then `./tools/check-framing.ps1 target/reference` on the same GPU, driver and build profile. The script requires six new PNGs and compares their SHA-256 hashes exactly. Review any differences before recording another baseline.

On Windows launch `./tools/run-game.ps1` from PowerShell. It runs a uniquely named copy beside the Cargo binary, so another terminal can rebuild and test while the game stays open. Normal exit removes that session copy.

Startup errors write one escaped stderr record with level, module, content and error fields. Material load and reload warnings include the material ID and preserve fallback behavior.

## Physics regression checks

Run `cargo test -p game_physics` for the layer matrix, trigger crossings, slide and bounce comparisons, high-speed impacts, shape casts and fixed-step tests. The frame-rate comparison distributes exactly 60 physics ticks over 30, 60 and 144 frames to avoid rounding the final tick away.

The desktop smoke test also adds a wall behind the player after returning to chase mode. Compare target/debug-smoke-360.png with target/debug-smoke-470.png for retraction and recovery. The headless camera test compares a wall, a 0.5 m slit and a 1.2 m doorway.

## Player collision

Run `cargo test -p game_app --bin game_app sprint_cannot_cross` for a 2 cm wall at 5, 30, 60 and 144 FPS. The controller tests in game_physics cover a corner, loss of support and a tilted floor. Use F2 to see the player capsule and F1 to check the grounded indicator. During the hidden desktop test, inspect debug-smoke-135.png for capsule alignment and debug-smoke-240.png for ground contact while paused.

## Display checks

The GPU smoke test exercises the F5 commands for a live resize from 1280 × 720 to 3440 × 1440, a VSync request change and a 30 FPS cap. It times 30 frames, captures debug-smoke-815.png and restores the original size. The frame limiter sleeps on real time at the end of the app schedule. A busy renderer, the operating system timer resolution and VSync can all lower the observed rate.

The window component test checks three display modes and invalid requests. For an interactive monitor check use F5 and enter `mode borderless`, `mode fullscreen` and `mode windowed`. Check the taskbar, input focus and the restored client size.

## Colors

Nothing important may be told by color alone. Say it in words too, or give it its own shape. `cargo test --locked -p game_app --bin game_app map_colors` compares the map colors for eyes that cannot tell red from green. Look at the screens the same way with

```powershell
cargo test --locked -p game_app --bin game_app screens_without -- --ignored
```

It saves the ride with a nearly empty tank and the map as `target/sight-*.png`, each also as seen with protanopia and deuteranopia. If `ice_fishing_window` ran before, it also converts its picture of a bite.

## Screen layouts

This opens 14 screens, from the main menu to the shops, in six window shapes from 960 × 640 to 5120 × 1440 and at 80, 100 and 150 % interface size. It fails when a text leaves the window, overlaps another one or is covered, and when a screen does not open. Add a new screen to its `View` list. It takes about a minute and saves pictures as `target/layout-<screen>-<width>.png`.

```powershell
cargo test --locked -p game_app --bin game_app screens_fit_every_window -- --ignored --nocapture
```

## Winter drive smoke test

The test opens the desktop menu, clicks Host Game and Join Game (returning with Esc), then clicks Singleplayer. Check `target/menu-8.png`, `target/menu-15.png` and `target/menu-25.png` for focus, copy/paste actions and status. The headless menu tests cover keyboard navigation, returning to the menu, re-entry, Quit and connection lifecycle. The GPU test uses direct-only connectivity and does not change the desktop clipboard. `pause_window` covers Esc during play and writes `target/pause-*.png`.

Run `cargo test -p game_app --bin game_app winter_drive -- --ignored --nocapture` with a graphics adapter and desktop session. Inspect `target/winter-*.png` for the procedurally generated slopes, dismount, remount, map (frame 509), camera views and collision overlay. Run `cargo test --locked -p game_app --bin game_app wilds::` for chunk seams, habitat distribution, ice traversal, unloading and map samples. The original debug window test still uses the meadow.

## Network verification

Run `cargo test --locked -p game_network --test reliable` for large shared state, late guests, ordered commands and messages to single guests.

Run `cargo test -p game_network` to validate invitation bounds, expiry, rotation, revocation, actual QUIC version and authorization failures, unreachable host handling and direct connectivity between two processes. The processes exchange an ephemeral test invitation through a temporary file, removed by the parent test, and do not print it.

For an explicit public-relay check, on an internet-connected machine run:

```sh
cargo test -p game_network --test two_process forced_relay -- --ignored --nocapture
```

The forced-relay diagnostic disables all direct IP transports and checks that both processes report the relay path. It requires the public relay service and is ignored by default. For MP.04 acceptance, additionally test on two separate networks (for example home broadband and mobile hotspot) using the actual host and join menus. Copy the invitation over a private channel, paste it on the guest, confirm both sides show the same authenticated session and record direct or relay path. Stop the host and confirm the guest disconnects. Repeat on a network that cannot establish a direct connection and observe relay. Never include the invitation in logs or screenshots. No router changes or VPN installation should be required. Do not mark MP.04 complete until the cross-network checks pass.

For co-op, the default transport tests also exercise the seven-guest capacity, full rejection, unique session labels, departure, late join and movement/pose datagrams exchanged by separate processes. The game app tests run two independent headless Bevy worlds using the real menu, transport, movement controller, physics and cameras:

```sh
cargo test -p game_app --bin game_app multiplayer_
cargo test -p game_app --bin game_app multiplayer_window -- --ignored --nocapture
cargo test -p game_app --bin game_app multiplayer_guest_window -- --ignored --nocapture
```

The headless tests cover driving, a refused jump, stepping off at speed, two players reaching for one machine and leaving at full speed. They delay everything received by 80 ms on both sides with `set_receive_delay`.

The desktop smoke starts a direct private lobby and shows a guest driving its snowmobile on the host. Inspect `target/multiplayer-lobby.png` and `target/multiplayer-world.png` for the connected roster and two mounted riders. The guest desktop probe joins a running session and receives changing poses from a headless host; inspect `target/multiplayer-guest.png` for the local camera and the host driving beside a walking guest. Use the actual host and join menus across two devices for public internet verification. While hosting, copy the invite before starting if you want to send it to a late joiner. Stop hosting to revoke the invite.

**Open network check.** The forced public-relay test passes with both processes on one computer. MP.04 stays open until the clipboard and the direct and relayed paths are recorded between two separate networks.
