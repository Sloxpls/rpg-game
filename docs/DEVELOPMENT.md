# Development

## Shared Git workflow

The shared branch is `master` at [Sloxpls/rpg-game](https://github.com/Sloxpls/rpg-game). Each developer should use their own authenticated GitHub account with write access to the repository. Git for Windows includes Git Credential Manager, which handles browser sign-in when required. For a new clone, run:

```powershell
git clone https://github.com/Sloxpls/rpg-game.git
Set-Location rpg-game
git config --local pull.rebase true
```

For an existing clone, the last command enables rebasing by default; confirm the upstream with `git branch -vv` and remote with `git remote -v`. Before each approved development task or checkpoint batch:

```powershell
git status --short --branch
# Continue only with a clean working tree.
git pull --rebase
```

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

An automated terminal needs network access to GitHub and permission to update Git metadata in `.git`. Test pull and push access before relying on it; a connected GitHub app alone does not grant those terminal permissions. If a managed sandbox denies `.git/config`, `.git/index.lock` or `.git/FETCH_HEAD`, the owner must enable the necessary Git operations in the permission profile or perform them from their normal local terminal. Do not bypass sandbox restrictions.

On Windows install Visual Studio Build Tools with Desktop development with C++ and Windows SDK, then Rust via rustup using the MSVC host. On Ubuntu install build-essential, pkg-config, libasound2-dev, libudev-dev, libx11-dev, libxi-dev, libxkbcommon-dev, libwayland-dev and libvulkan1. Use a graphics driver with Vulkan or DX12 support for the window.

From the project root run `cargo fetch --locked` and `cargo tree -d`. Keep Cargo.lock tracked. Run cargo fmt --all before verification.

If dependencies were fetched into target/cargo-home on Windows, set `$env:CARGO_HOME="$PWD\target\cargo-home"` in each new PowerShell session before running Cargo. Cleaning target also removes this local cache.

Run `cargo test -p game_physics --test drop` to simulate three seconds without opening a window. The test checks that the cube falls and remains within 0.05 units of its expected resting height during the final half second.

## Checking module boundaries

From the project root in PowerShell, run the dependency check and the independent headless build. The check reads Cargo metadata and the active dependency tree. A workspace build alone can hide dependencies through Cargo feature unification.

```powershell
./tools/check-architecture.ps1
cargo test --locked --workspace --exclude game_app --exclude game_rendering
```

For a focused edit, select one crate with `cargo test -p game_player` or `cargo test -p game_camera`. The app integration test uses synthetic mouse and keyboard state and exercises plugin ordering, camera-relative motion and player cleanup. It links the application dependencies but needs no display.

Run **cargo test -p game_app --bin game_app scaled_window -- --ignored --nocapture** separately from the native debug_window test. They share capture names and each needs its own desktop event loop. The scaled test checks 75% resolution before and after ultrawide resizing, MSAA off and 1024 shadows. Inspect target/debug-smoke-{45,75,105,815}.png for the three camera presets, diagnostic overlays and ultrawide HUD.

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

Verified 2026-12-31 on the RTX 3060 (Vulkan, driver 621.47) with all six probes, both desktop smoke runs and the full workspace checks. At the 3440 x 1440 smoke-test resize capture (frame 815, 30 FPS cap), native 100%/4x MSAA/2048 shadows showed 1.92 ms GPU time and 144 MiB tracked allocations; 75%/MSAA off/1024 shadows showed 1.23 ms and 80 MiB. Both reported 99,570 opaque triangles and 11 draw commands. These are individual debug HUD samples, not controlled per-setting performance benchmarks or a guarantee of savings on other GPUs.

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

Verified 2026-12-31 on the RTX 3060 (Vulkan, driver 621.47). All 13 probes passed and their PNGs were visually inspected. Low/high SSAO darkened indirect contacts, the five tone curves changed highlight/color response, bloom produced a localized glow with and without 4x MSAA, saturation zero desaturated the scene but not HUD text, and EV100 +/- 1 stop changed exposure in the expected direction. The combined 75% probe filled the window with sharp HUD text. Representative debug HUD captures at 1280 x 720 reported 1.15 ms GPU time / 127 MiB tracked allocations for the HDR reference, 1.69 ms / 144 MiB for low SSAO, 1.57 ms / 145 MiB for high SSAO, and 1.43 ms / 129 MiB for bloom. These are isolated samples during development, not controlled benchmarks; the timings do not establish that high SSAO is faster than low SSAO. The probe advances time synthetically, so its FPS display is not a measured real-time frame rate. Other GPU vendors/backends were not tested.

Both native and 75% desktop smoke tests also passed, including the 3440 x 1440 resize with native-resolution HUD and console. The complete workspace Nextest and Cargo test runs passed all 54 non-ignored tests; the three desktop-only tests were run separately.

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

Verified on Windows with an RTX 3060, Vulkan and driver 621.47 on 2026-12-31: all nine lens probe variants and the post-reference and post-scaled regressions passed. The native and scaled desktop smoke tests also passed, followed by the scaled test with both optional effects enabled; inspected screenshots include the 3440 x 1440 resize. Workspace nextest and Cargo tests passed all 56 non-desktop tests; the three desktop-only tests were exercised separately. The probe screenshots showed the expected depth-dependent sharpness, object-only blur against static geometry and broad motion blur during orbit. Stationary and settled images remained sharp with motion blur alone. At 1280 x 720, initial capture GPU time / tracked allocations in the stationary reference, Gaussian and bokeh captures were 1.10 ms / 119 MiB, 1.26 ms / 119 MiB and 1.57 ms / 123 MiB, respectively. Matching frame-65 camera-turn reference and motion-blur captures reported 1.02 ms / 119 MiB and 1.32 ms / 123 MiB. These are isolated debug HUD samples, not controlled performance benchmarks or measured real-time FPS. See [decision 007](decisions/007-scene-post-processing.md#depth-of-field-and-motion-blur-516517) for the tradeoffs.

## Custom WGSL shader probes

Set `shader_preview: true` in the graphics block of `config/window.ron` and restart from the workspace root. The opt-in cube uses Bevy's normal mesh vertex stage and a file-backed plain WGSL fragment stage, with a UV checkerboard. It participates in the sandbox lifecycle and has no collision body, shadow or depth prepass. The logger distinguishes an asset load error from a native shader-module compile error, and reports the path `shaders/preview.wgsl` with the pipeline result. Bevy's own validation message provides the WGSL error detail. The preview is off by default, so the normal meadow does not load or compile this shader.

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

Verified 2026-12-31 on Windows, RTX 3060 (Vulkan, driver 621.47). All five variants passed using the existing synchronous pipeline compilation test setting; other adapters/backends and asynchronous compilation in a normal app launch were not separately exercised. Inspection of all seven captures confirmed the checkerboard on each visible cube face in all three camera presets and in the scaled scene, with no change to the meadow in the missing and invalid variants. The missing-file log contained the asset path and the invalid WGSL log contained the path, pipeline ID and compiler line/column for `missing_symbol`. At the same 1280 x 720 resolution and 4x MSAA, the disabled/valid HUD snapshots reported 10/11 opaque draws, 78108/78120 submitted triangles, 143/144 MiB tracked GPU allocations and 1.18/1.54 ms GPU time. These isolated synthetic-time captures are not a controlled performance benchmark and do not establish the cost of the shader in isolation. Workspace Nextest and Cargo tests passed all 57 non-desktop tests; the four ignored desktop tests were exercised separately (five shader variants, native and scaled window regressions, and native quality probe). Module boundaries, the isolated rendering tests, independent headless tests and the build without debug tools also passed.

## PBR texture material probes

The existing material palette accepts the named PBR format documented in [Asset pipeline](ASSET_PIPELINE.md), while preserving legacy color tuples. The desktop probe creates PNGs and material definitions in a unique asset directory under `target`, without changing the shipped sandbox.

```powershell
foreach ($variant in 'reference','maps','scaled','reload') {
    $env:RPG_MATERIAL_PROBE = $variant
    cargo test -p game_app --bin game_app material_probe -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Material probe failed: $variant" }
}
Remove-Item Env:RPG_MATERIAL_PROBE
```

Compare `target/material-reference-default.png` (constant colors/factors) with `target/material-maps-default.png`, `-overview.png`, `-close.png` and `target/material-scaled-default.png`. The top row, left to right, is base color (blue/orange checks), normal (alternating light/dark shading), roughness (narrow specular highlight on smooth stripes), and the bottom row is metallic (reflectivity stripes), ambient occlusion (subtle alternating indirect-light attenuation) and combined maps (shared ORM image). The map probes assert texture handles and factors, UVs and tangents, the CPU image formats and actual GPU image uploads in sRGB or linear space, including distinct color/data handles for the same ID and shared packed ORM handles. The reload probe verifies the stable shared material handle, startup fallback for missing/corrupt PNGs, recovery after repairing them, preservation of the last usable material on invalid edited references and malformed RON, and successful replacement followed by restoration of a legacy tuple. Inspect `target/material-reload-{initial,retained,recovered,legacy}.png` for the corresponding visible results.

The native render uses 1280 x 720 with 4x MSAA; the scaled variant uses 75% scene resolution with MSAA off. Reload requires a debug build. These probes use synthetic time and synchronous pipeline compilation; they do not establish frame-rate cost or validate other hardware/backends. See [decision 009](decisions/009-pbr-texture-materials.md) for GPU/CPU tradeoffs and the limits of the current texture-loading workflow.

Verified on 2026-12-31 with Windows, an RTX 3060, Vulkan and driver 621.47. All four material probe variants passed. Inspection of all nine captures confirmed each map's expected contribution, consistent maps through the camera presets and render scale, the two magenta startup fallbacks, repaired textures, preservation of the old checker material, simultaneous replacement of both shared panels, and clean return to the original color-only format. Workspace Nextest and Cargo tests passed all 59 non-desktop tests; the isolated rendering tests, independent headless tests, module boundary check and build without debug tools also passed. All five shader regression variants, both desktop window smoke tests (including 3440 x 1440 at 75% scene scale), and the native quality probe passed. The inspected regression screenshots retain the meadow, collider overlay, free camera, quality strip and native-resolution HUD/console.

## Surface depth and displacement evaluation

Run the height probe variants in separate desktop processes from the workspace root:

```powershell
foreach ($variant in 'flat','occlusion','relief','geometry','scaled','reload') {
    $env:RPG_HEIGHT_PROBE = $variant
    cargo test -p game_app --bin game_app height_probe -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Height probe failed: $variant" }
}
Remove-Item Env:RPG_HEIGHT_PROBE
```

The probe builds matching 64 x 64 color, normal and depth PNG fixtures in a separate asset root. Compare `target/material-depth-<variant>-{default,overview,close}.png`. `flat` uses base color and normal mapping only, `occlusion` adds the production depth map (0.05 scale, 16 layers maximum), `relief` adds Bevy's five-step binary refinement, and `geometry` replaces the reference plane with a truly displaced 64 x 64 quad grid (0.2 m maximum recess on a 4 m surface). All use the same camera presets and lighting. The `scaled` variant uses occlusion mapping at 75% scene scale with MSAA off and the native-resolution HUD. The probe checks the actual linear GPU depth texture, material settings, vertex counts, tangent attributes and a physics ray through a recessed joint: the box collider remains at the undisplaced front plane in every variant. The mesh geometry test separately asserts vertex count, depth range and actual position changes. The debug-only `reload` variant uses the normal production cuboid mesh, tests adding a missing depth image, repairing it, and removing the depth reference without changing handles or collision. Inspect `target/material-depth-reload-{initial,retained,recovered,removed}.png`.

Verified 2026-12-31 on Windows, RTX 3060 (Vulkan, driver 621.47). All six variants passed and all 19 screenshots were inspected. Normal-only shading suggested bevels but did not shift the texture; the two parallax methods exposed apparent tile sides and shifted joints according to camera angle, with a flat silhouette and unchanged planar shadow. Relief refinement looked very similar to occlusion at these viewing distances. True displacement produced a visibly ridged silhouette and corresponding shadow; the independent physics query still hit the enclosing flat collider, demonstrating why visual-only geometry is not a physical terrain solution. The scaled output kept the effect with expected lower-resolution edges. Missing depth retained the initial material; recovery added visible parallax; removal restored the initial appearance. At 1280 x 720 with 4x MSAA, the default camera HUD snapshots for normal-only, occlusion, relief and geometry showed 78,110/78,110/78,110/86,300 opaque submitted triangles and GPU times of 1.56/1.26/1.05/1.51 ms respectively. The 8,190 additional triangles match the experiment mesh; these variable whole-scene debug samples are not a controlled performance benchmark and do not show that the extra parallax samples reduce GPU cost. Synthetic time and synchronous pipeline compilation are used; other adapters/backends and extreme viewing angles were not separately verified. See [decision 010](decisions/010-surface-depth.md).

Workspace checks passed on 2027-01-01: formatting, compilation, Clippy, Nextest and Cargo tests (60 non-desktop tests), isolated rendering/core/world/physics tests, the independent headless workspace, dependency boundaries and the build without debug tools. All four earlier PBR probe variants, the native and 75% window smoke checks (including 3440 x 1440), the native quality probe and the valid shader probe passed; the window and PBR regression captures were inspected. The six ignored desktop test entry points were exercised separately; the other shader failure and quality variants were not rerun for this isolated change.

## Emission and opacity probes

Run each desktop variant in a separate process from the workspace root:

```powershell
foreach ($variant in 'native','hdr','bloom','scaled','reload') {
    $env:RPG_SURFACE_PROBE = $variant
    cargo test -p game_app --bin game_app surface_probe -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "Surface probe failed: $variant" }
}
Remove-Item Env:RPG_SURFACE_PROBE
```

Inspect `target/material-surface-<variant>-{default,overview,close}.png`. The top row is a very dark reference, a uniform orange emissive panel and a patterned emissive panel. Compare the matching HDR and bloom captures to see the glow around emitting regions. The bottom row is the same orange RGBA map with four alpha levels, over a blue backing: opaque (all bands solid), mask (opacity 0.8, cutoff 0.5, two bands discarded), and blend (opacity 0.5, fractional transparency). `native` uses 1280 x 720 with 4x MSAA; HDR and bloom retain that resolution, while `scaled` uses 75% scene scale, MSAA off and HDR/bloom. The probe checks material factors, alpha modes, texture pixels and the actual GPU color image formats.

The debug `reload` variant renders two objects sharing a material: inspect `target/material-surface-reload-{initial,retained,recovered,legacy}.png`. It checks that a missing emissive image and an invalid cutoff retain the original mask; adding the image and correcting the definition atomically enables emission and blend, then a legacy tuple restores an opaque color-only material. Physics rays and shared material handles must remain unchanged throughout. See [decision 011](decisions/011-emission-opacity.md) for limitations.

Verified 2027-01-01 on Windows, RTX 3060 (Vulkan, driver 621.47). All five variants passed. Inspection of all 16 captures confirmed the dark reference, uniform orange emission, orange/blue emission pattern with dark gaps, the soft halo in the bloom comparison, all-solid opaque output, two missing cutout bands revealing the backing, and graded transparency through the other panel. The scaled variant retained these effects with the expected lower-resolution edges. Both shared reload panels retained their initial cutout through the missing image and invalid cutoff, changed together to emitting blended surfaces after repair, and returned to solid blue on the legacy definition. GPU image uploads, stable material handles and unmodified physics ray hits passed. This is a functional desktop comparison using synthetic time and synchronous pipeline compilation, not a controlled GPU performance benchmark. Other adapters/backends, dense intersecting translucent geometry and combined parallax/cutout materials were not specifically tested.

Formatting, workspace check, Clippy, Nextest and Cargo tests passed (60 non-desktop tests), as did isolated rendering and core/world tests, the independent headless workspace, architecture check and build without debug tools. Ten desktop regression runs also passed: four earlier PBR variants, occlusion/scaled/reload height variants, native and scaled window smoke tests (including the 3440 x 1440 resize), and the native quality probe. Representative regression screenshots were inspected. The separate custom shader and other height/quality variants were not rerun for this batch.

## Full verification

The default game_app build enables debug-tools. Check the smaller build with `cargo check -p game_app --no-default-features`. Verify F1 metrics update while walking, F2 displays the surface grid and F4 lets you fly above the field and return to chase mode. FPS and frame time are averages from the real frame clock over approximately 200 ms. Velocity uses player displacement over the same interval. Frame time includes waiting for display sync and is not GPU execution time.

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace
cargo test --workspace
```

Cargo runs tests from each package directory. The headless integration test uses MinimalPlugins and StatesPlugin. For the graphics and collision smoke test follow README.md. Check held A/D turns, W/S with mouse steering, camera-relative stick walking, Shift running, holding RMB for a visible pointer, recapture on release and after Alt+Tab, grass material reload and window shutdown.

## Camera framing

Run `cargo run -p game_app --example camera_framing` from the repository root with a GPU and the stock meadow and camera settings. The example uses offscreen targets and synthetic desktop input. It writes six preset views to `target/framing-<width>-<preset>.png`. Compare each pair at the same height and inspect the avatar and horizon.

The check compares 2560 x 1440 and 3440 x 1440. For each preset it checks the starting view, 5 m and 14 m zoom limits, mouse motion of 200 by 80 pixels and heading retention when motion stops. It compares projected feet, a point 1.85 m above them and a 2 m lateral offset to within 0.1 pixel. The wider view should add 440 pixels per side. Physical mouse sensitivity and OS display scaling require a separate manual check.

## GPU frame time

Run `cargo run --release --locked -p game_app` from the workspace root. Press F1 and wait for the GPU line to settle. Compare a stationary view with driving at the same resolution. Toggle F1 off and on to start a fresh sample window. The separate Frame line includes display waits.

The GPU line averages completed samples in milliseconds over each HUD refresh. A pair of timestamps brackets Bevy's root render graph, including camera and shadow work. Presentation, later readback commands and CPU simulation fall outside that interval. One asynchronous readback can be in flight. The timer skips busy frames and stops issuing timestamps when F1 is hidden.

- **Waiting for sample** means no result has arrived in this window.
- **Unavailable** means the window received only failed readbacks or invalid timestamp pairs.
- **Unsupported** means this renderer cannot provide safe encoder timestamps. The game still runs. This also covers the macOS presentation workaround used by Bevy 0.20.1.

The timer is part of `debug-tools`. For focused tests run `cargo test -p game_rendering --features gpu-timing`. Grass visibility checks use GPU culling whenever the renderer supports it, including builds without debug tools. See [decision 003](decisions/003-gpu-timing-and-culling.md).

## Opaque draws

Press F1 and move through the meadow. The Opaque row samples Bevy's indexed and non-indexed Opaque3d indirect buffers once per HUD refresh, after GPU culling. Each snapshot covers one frame across the opaque views.

- **Calls** counts multi-draw batch sets, including sets with zero surviving commands.
- **Draws** counts commands in those sets after culling. Multiple commands can share one call.
- **Tris** counts submitted triangle-list primitives, including instances. Each visible meadow grass tile adds 1,950 triangles. Clipping and pixel visibility happen later.

This excludes shadows, UI, transparent geometry, debug lines and direct draws. A missing sample or an adapter without GPU culling and multi-draw count support shows unavailable. Builds with the HUD enable copying indirect buffers. The readback runs asynchronously after the GPU timing interval and stops when F1 closes. Use a build without debug tools for performance baselines.

## Memory readings

Run `cargo run --release --locked -p game_app`, press F1 and leave the panel open for several seconds. All memory values use MiB.

- **Game RAM** shows the game process's resident memory from Bevy's system diagnostics. On Windows this is the working set.
- **GPU allocations** shows live allocations tracked by the game's wgpu allocator when the backend exposes a report. It excludes unused reserved space and can include host-visible memory.
- **VRAM free / total** covers the entire active NVIDIA adapter, including other applications. Compare with `nvidia-smi --query-gpu=pci.bus_id,memory.free,memory.total --format=csv` using the PCI address from the startup log.

Only builds with the `debug-tools` feature include the panel. Bevy samples the process in the background. While the panel is open, a worker checks GPU memory about every two seconds. The driver query uses the selected adapter's PCI address and a two-second timeout. Missing counters, a missing NVIDIA utility or an unmatched adapter give an unavailable reading. Close and reopen F1 to request a new sample. To test parsing and the headless fallback, run `cargo test -p game_app --bin game_app`.

## CPU profiling

Run `cargo run --release --locked -p game_app --features profile-systems` from the workspace root. Use the winter course at 1280 x 720 and let startup settle. Compare a stationary window with sustained driving, then repeat with F1, F2 and F4 separately. Keep the same build profile and resolution across comparisons.

Every two seconds the terminal lists completed game system calls in descending order of total elapsed time. Total is in milliseconds. Mean and peak are microseconds per call. Identical full system names share a row. The first window may include startup work. Use the reported window length when comparing totals.

The timer measures CPU-side elapsed time inside Bevy system spans, including waits and nested work. Parallel systems can overlap. Adding the rows cannot recover frame time or CPU utilization. GPU execution, deferred commands outside the span and engine or third-party systems are excluded. The profiler itself adds overhead. Use a normal build for frame-rate comparisons. If the table is empty, check that RUST_LOG allows INFO spans from bevy_ecs.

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

## Winter drive smoke test

The test opens the desktop menu, clicks Host Game and Join Game (returning with Esc), then clicks Singleplayer. Check `target/menu-8.png`, `target/menu-15.png` and `target/menu-25.png` for focus, copy/paste actions and status. The headless menu tests cover keyboard navigation, returning to the menu, re-entry, Quit and connection lifecycle. The GPU test uses direct-only connectivity and does not change the desktop clipboard.

Run `cargo test -p game_app --bin game_app winter_drive -- --ignored --nocapture` with a graphics adapter and desktop session. Inspect `target/winter-*.png` for the hill climb, wall stop, dismount, remount, camera views and collision overlay. The original debug window test still uses the meadow.

## Network verification

Run `cargo test -p game_network` to validate invitation bounds, expiry, rotation, revocation, actual QUIC version and authorization failures, unreachable host handling and direct connectivity between two processes. The processes exchange an ephemeral test invitation through a temporary file, removed by the parent test, and do not print it.

For an explicit public-relay check, on an internet-connected machine run:

```sh
cargo test -p game_network --test two_process forced_relay -- --ignored --nocapture
```

The forced-relay diagnostic disables all direct IP transports and checks that both processes report the relay path. It requires the public relay service and is ignored by default. For MP.04 acceptance, additionally test on two separate networks (for example home broadband and mobile hotspot) using the actual host and join menus. Copy the invitation over a private channel, paste it on the guest, confirm both sides show the same authenticated session and record direct or relay path. Stop the host and confirm the guest disconnects. Repeat on a network that cannot establish a direct connection and observe relay. Never include the invitation in logs or screenshots. No router changes or VPN installation should be required. Do not mark MP.04 complete until the cross-network checks pass.

For walking co-op, the default transport tests also exercise the seven-guest capacity, full rejection, unique session labels, departure, late join and movement/pose datagrams exchanged by separate processes. The game app test runs two independent headless Bevy worlds using the real menu, transport, movement controller, physics and cameras:

```sh
cargo test -p game_app --bin game_app multiplayer_walkers_share_authoritative_world_and_keep_independent_cameras
cargo test -p game_app --bin game_app multiplayer_window -- --ignored --nocapture
cargo test -p game_app --bin game_app multiplayer_guest_window -- --ignored --nocapture
```

The desktop smoke starts a direct private lobby and walks a connected guest on the host. Inspect `target/multiplayer-lobby.png` and `target/multiplayer-world.png` for the connected roster and two avatar rigs. The guest desktop probe joins a running session and receives changing poses from a headless host; inspect `target/multiplayer-guest.png` for the local camera and remote avatar. Use the actual host and join menus across two devices for public internet verification. While hosting, copy the invite before starting if you want to send it to a late joiner. Stop hosting to revoke the invite. Snowmobiles remain singleplayer-only until MP.10.

Verification on 2027-01-01: workspace fmt/check/Clippy (warnings denied), Nextest (73 passed, 11 skipped), Cargo test, architecture boundaries and no-default-feature app check passed. The host, guest and winter desktop smoke tests passed on Windows/RTX 3060/Vulkan (621.47). Inspected the lobby and both player viewpoints at 1280 x 720. The explicit public-relay diagnostic failed with `Failed(NoAddress)`; the four default public relay DNS lookups failed from the execution environment. The two-device direct/relay and OS clipboard checks remain pending. See MP.04 in ROADMAP.md.
