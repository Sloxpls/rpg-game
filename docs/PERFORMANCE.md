# Performance

One measured drive through Winter Valley, the numbers it gave, and how to compare your own change with them.

## Compare a change

Close other programs, and measure before and after the change. Each call takes under a minute after the build.

```powershell
./tools/check-performance.ps1 -Record
# make the change
./tools/check-performance.ps1
```

The second call lists every value and fails when one is clearly worse: more than 10 % and 0.3 ms per frame, 25 % and 0.5 s of loading, 10 % and 50 MiB of memory, or 5 % more drawn. The worst single frame is shown but not judged, because other programs can cause it. References are kept in `target/performance`, since they only fit one computer. `-Size 1280x720` measures another window, and each size has its own reference.

`-Variant` changes one setting and shows the difference without judging it:

- `no-culling` also draws what the camera cannot see.
- `no-instancing` draws every object by itself.
- `Low`, `Medium`, `High` and `Ultra` are the [graphics presets](#graphics-presets).

If every frame is suddenly much slower while the graphics card's own time is unchanged, check out an older commit and measure that too. On 2027-01-02 every version took 6.7 ms instead of 3.2 ms for about half an hour, and later 3.2 ms again without a change or a restart. The cause was outside the game and is not known.

Each run saves the last moment of the drive as `target/performance/<variant>.png`, or `shipped.png` without a variant.

## The drive

The test [performance_route](../sandbox/game_app/src/smoke/performance.rs) starts the game in a hidden window, opens the default world through the menu, stands still for 300 frames and then drives for 850 frames at full throttle with one turn. That is 217 m and ends at 23 m/s. Every frame is a fixed step of 1/60 s, so the drive is the same at any speed of the computer. VSync is off. Three runs are made and the middle one counts.

The graphics timer, the counters and the memory are read every 50 frames, and those frames are left out of the frame times.

## Baseline

Measured on 2027-01-02 with a Ryzen 9 7900X, an RTX 3060 12 GB and Windows 11, in a release build with the shipped settings. The [targets](ROADMAP.md#performance-targets-to-validate) are for 3440 × 1440.

| | 3440 × 1440 | 1280 × 720 | Target |
| --- | --- | --- | --- |
| Driving, median frame | 3.2 ms (311 FPS) | 2.4 ms | 16.67 ms |
| Driving, 95 % and 99 % | 4.0 and 4.5 ms | 3.0 and 3.4 ms | 16.67 ms |
| Driving, graphics card | 3.0 ms | 1.3 ms | |
| Standing, median frame | 3.2 ms | 2.3 ms | 16.67 ms |
| Most RAM of the game | 540 MiB | 511 MiB | 16 GB |
| Most graphics memory in use | 394 MiB | 230 MiB | 10 GB |
| Graphics memory reserved | 768 MiB | 512 MiB | 10 GB |
| Start until the menu | 0.7 s | 0.7 s | |
| Singleplayer until the first picture | 0.26 s | 0.26 s | 5 s |
| Singleplayer until the whole view is there | 2.8 s | 2.8 s | 5 s |

At 3440 × 1440 the graphics card decides the frame rate, and at 1280 × 720 the processor does. Two sets of three runs differed by at most 0.02 ms in the median, 0.05 ms at 95 % and 0.13 ms at 99 %.

Loading frames are held at 60 FPS or less, as with a 60 Hz monitor. The files had been read before, so a first start after turning on the computer takes longer. It was not measured. The graphics memory is what the game itself asked for. The driver and Windows use more.

## Culling and instancing

At 3440 × 1440, while driving:

| | Shipped | Without culling | Without instancing |
| --- | --- | --- | --- |
| Median frame | 3.2 ms | 3.8 ms | 10.2 ms |
| 95 % | 4.0 ms | 5.0 ms | 19.7 ms |
| Objects given to the graphics card | 424 | 2,388 | 424 |
| Triangles in the main view | 219,000 | 510,000 | Not counted |
| Draw calls in the main view | 9 | 10 | 438 |

Both work and both are worth having. Instancing matters most, so new things should share meshes and materials where they can. Sky and falling snow are never culled, because they surround the camera.

## Graphics presets

`Preset` in [quality.rs](../engine/game_rendering/src/quality.rs) sets how much work the graphics card gets. It can change while a game runs and leaves colors and effects alone. The shipped settings equal High.

| While driving at 3440 × 1440 | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Resolution of the 3D picture | 75 % | 100 % | 100 % | 100 % |
| Smoothed edges (MSAA) | Off | Off | 4× | 4× |
| Shadow map | 1024 | 1024 | 2048 | 4096 |
| Median frame | 2.8 ms | 2.8 ms | 3.2 ms | 3.4 ms |
| 99 % | 3.9 ms | 4.0 ms | 4.6 ms | 5.3 ms |
| Graphics card | 2.1 ms | 2.6 ms | 3.0 ms | 3.2 ms |
| Most graphics memory in use | 256 MiB | 212 MiB | 394 MiB | 586 MiB |

On this computer the processor limits Low and Medium, so they gain little. A weaker graphics card gains more, which was not measured. Low needs more memory than Medium for the extra picture that is enlarged afterwards. The drive happens at dawn with hardly any shadows in view, so it does not show how the shadow sizes differ.

## Simulation under load

`simulation_rate_under_load` drives with the real clock and holds up every frame. It counts the physics steps for five seconds at each load.

```powershell
cargo test --release --locked -p game_app --bin game_app simulation_rate_under_load -- --ignored --nocapture
```

| Frame rate | 180 FPS | 25 | 10 | 5 | 2.5 |
| --- | --- | --- | --- | --- | --- |
| Physics steps per second | 59.9 | 60.0 | 60.1 | 59.9 | 37.5 |

The game keeps its speed down to 4 FPS. Frames longer than 0.25 s make it run slower instead of falling further behind.
