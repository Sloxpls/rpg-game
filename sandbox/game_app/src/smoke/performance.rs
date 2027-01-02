//! Measures the same drive every time. `tools/check-performance.ps1` runs it and compares.
use super::*;
use crate::wilds::{
    View, village,
    weather::{self, Kind},
};
use bevy::{
    camera::visibility::{NoFrustumCulling, VisibleEntities},
    core_pipeline::prepass::DepthPrepass,
    diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin as SystemInfo},
    render::{
        batching::NoAutomaticBatching, occlusion_culling::OcclusionCulling, renderer::RenderDevice,
    },
    time::TimeUpdateStrategy,
};
use game_core::MainCamera;
use game_rendering::{
    Preset, Quality,
    gpu_time::{GpuFrameTime, GpuTimer},
};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

const STEP: Duration = Duration::from_nanos(16_666_667);

/// What the drive consists of, and for how many frames.
pub(crate) const PARTS: [(&str, usize); 3] =
    [("loading", 240), ("standing", 300), ("driving", 850)];

/// Frames after the drive, in which a picture of its end is saved.
const AFTER: usize = 10;

/// Which way to steer, and between which frames of the drive. This turn avoids the trees.
const TURNS: [(KeyCode, usize, usize); 1] = [(KeyCode::KeyD, 200, 230)];

/// Prepares the drive: the default world at full throttle, in fixed game steps, as fast as the
/// computer can. `end` runs after each part. `started` is when the game began to load.
pub(crate) fn route(
    app: &mut App,
    started: Instant,
    mut end: impl FnMut(&mut World, &str) + Send + Sync + 'static,
) {
    menu::add_pointer_test(app);
    // Waiting for the monitor would hide how long a frame takes.
    app.add_systems(Startup, |world: &mut World| {
        display::Settings::change(world, &["vsync", "off"]).unwrap();
    });
    app.insert_resource(TimeUpdateStrategy::ManualDuration(STEP));
    app.add_systems(
        PreUpdate,
        (|mut frame: Local<usize>, mut keys: ResMut<ButtonInput<KeyCode>>| {
            *frame += 1;
            let Some(driven) = frame.checked_sub(PARTS[0].1 + PARTS[1].1) else {
                return;
            };
            if driven == 0 {
                keys.press(KeyCode::KeyW);
            }
            for (key, from, to) in TURNS {
                if driven == from {
                    keys.press(key);
                } else if driven == to {
                    keys.release(key);
                }
            }
        })
        .after(bevy::input::InputSystems)
        .before(game_core::ReadActions),
    );
    let mut load = Load::new(started);
    app.add_systems(First, move |world: &mut World, mut frame: Local<usize>| {
        *frame += 1;
        let mut last = 0;
        for (name, frames) in PARTS {
            last += frames;
            if *frame == last + 1 {
                end(world, name);
            }
        }
        if *frame <= PARTS[0].1 {
            load.frame(world, *frame);
        } else if *frame > last + AFTER {
            world.write_message(AppExit::Success);
        }
    });
}

/// How long a player waits for the menu, for the first picture of the world and for all of it.
struct Load {
    /// The start of the game, and then of the frame that builds the world.
    from: Instant,
    frames: usize,
    parts: usize,
    last: Duration,
}

impl Load {
    fn new(from: Instant) -> Self {
        Self {
            from,
            frames: 0,
            parts: 0,
            last: Duration::ZERO,
        }
    }

    fn frame(&mut self, world: &World, frame: usize) {
        // The graphics card gets a frame while the next one is prepared, so it is done at the
        // start of the third.
        if frame == 3 {
            report("load.menu_s", self.from.elapsed().as_secs_f64());
        }
        if *world.resource::<State<Phase>>().get() == Phase::Sandbox {
            self.frames += 1;
            if self.frames == 2 {
                report("load.first_picture_s", self.from.elapsed().as_secs_f64());
            }
            let meshes = world.resource::<Assets<Mesh>>().len();
            let parts = meshes + world.resource::<Assets<Image>>().len();
            if std::mem::replace(&mut self.parts, parts) != parts {
                self.last = self.from.elapsed();
            }
            if frame == PARTS[0].1 {
                report("load.complete_s", self.last.as_secs_f64());
            }
        }
        // Files load in the background and need time, not frames.
        if self.frames != 1 && self.frames != 2 {
            sleep(STEP);
        }
        if frame > 3 && self.frames == 0 {
            self.from = Instant::now();
        }
    }
}

/// Where the sled is, to see that two runs drove the same way.
pub(crate) fn sled(world: &mut World) -> (f32, Vec3) {
    let mut sleds = world.query::<(&game_player::Snowmobile, &Transform)>();
    let (sled, pose) = sleds.iter(world).next().expect("the world has a sled");
    (sled.speed, pose.translation)
}

fn report(key: &str, value: impl Into<f64>) {
    println!("PERF {key} {:.3}", value.into());
}

/// Frame times and what the graphics card did since the last part.
#[derive(Resource, Default)]
struct Part {
    frames: Vec<f32>,
    last: Option<Instant>,
    draws: Vec<[f64; 3]>,
    visible: Vec<f64>,
}

/// The most that was in use, in MiB.
#[derive(Resource, Default)]
struct Peak {
    ram: f64,
    graphics: f64,
    reserved: f64,
}

/// Every this many frames the counters are read. That frame does not count.
const READ: usize = 50;

fn measure(world: &mut World, mut frame: Local<usize>) {
    *frame += 1;
    let now = Instant::now();
    let mut part = world.resource_mut::<Part>();
    if let Some(last) = part.last.replace(now) {
        part.frames.push((now - last).as_secs_f32() * 1000.);
    }
    if !frame.is_multiple_of(READ) {
        return;
    }
    let timer = world.resource::<GpuTimer>().clone();
    timer.set_enabled(true);
    let draws = timer.request_draws();
    let ram = world
        .resource::<DiagnosticsStore>()
        .get(&SystemInfo::PROCESS_MEM_USAGE)
        .and_then(|ram| ram.value())
        .unwrap_or(0.);
    let allocator = world.resource::<RenderDevice>().wgpu_device();
    let allocator = allocator.generate_allocator_report();
    let mut cameras = world.query_filtered::<&VisibleEntities, With<MainCamera>>();
    let visible = cameras.iter(world).next().map(|seen| {
        let meshes = seen.entities.get(&std::any::TypeId::of::<Mesh3d>());
        meshes.map_or(0, Vec::len) as f64
    });
    let mut peak = world.resource_mut::<Peak>();
    peak.ram = peak.ram.max(ram * 1024.);
    if let Some(now) = allocator {
        peak.graphics = peak
            .graphics
            .max(now.total_allocated_bytes as f64 / 1048576.);
        peak.reserved = peak
            .reserved
            .max(now.total_reserved_bytes as f64 / 1048576.);
    }
    let mut part = world.resource_mut::<Part>();
    part.visible.extend(visible);
    part.draws
        .extend(draws.map(|d| [d.calls as f64, d.draws as f64, d.triangles as f64]));
    part.last = None;
}

fn finish_part(world: &mut World, name: &str) {
    let timer = world.resource::<GpuTimer>().clone();
    let gpu = timer.take_window();
    let Part {
        mut frames,
        draws,
        visible,
        ..
    } = std::mem::take(&mut *world.resource_mut::<Part>());
    if name == "loading" {
        return;
    }
    frames.sort_by(f32::total_cmp);
    let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
    for (key, value) in [
        ("median_ms", at(0.5)),
        ("p95_ms", at(0.95)),
        ("p99_ms", at(0.99)),
        ("worst_ms", at(1.)),
    ] {
        report(&format!("{name}.{key}"), value);
    }
    if let GpuFrameTime::Measured(ms) = gpu {
        report(&format!("{name}.gpu_ms"), ms);
    }
    let mean = |values: &mut dyn Iterator<Item = f64>| {
        let values: Vec<_> = values.collect();
        values.iter().sum::<f64>() / values.len().max(1) as f64
    };
    if !draws.is_empty() {
        for (index, key) in ["calls", "draws", "triangles"].into_iter().enumerate() {
            report(
                &format!("{name}.{key}"),
                mean(&mut draws.iter().map(|d| d[index])),
            );
        }
    }
    report(
        &format!("{name}.visible"),
        mean(&mut visible.iter().copied()),
    );
    let (speed, at) = sled(world);
    report(&format!("{name}.sled_speed"), speed);
    report(&format!("{name}.sled_distance"), at.xz().length());
    // There is no room to drive between the houses.
    if name == "standing"
        && std::env::var("RPG_PERF_VARIANT").is_ok_and(|v| v.starts_with("village"))
    {
        world.write_message(AppExit::Success);
    }
    if name == "driving" {
        assert!(speed > 15., "the route must not end at a tree");
        let peak = world.resource::<Peak>();
        report("peak.ram_mib", peak.ram);
        report("peak.gpu_mib", peak.graphics);
        report("peak.gpu_reserved_mib", peak.reserved);
        let variant = std::env::var("RPG_PERF_VARIANT").unwrap_or_default();
        let name = if variant.is_empty() {
            "shipped"
        } else {
            &variant
        };
        std::fs::create_dir_all("target/performance").unwrap();
        world
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/performance/{name}.png")));
    }
}

/// One setting that differs from the shipped game.
fn apply(app: &mut App, variant: &str) {
    match variant {
        "" => {}
        "no-culling" => {
            app.add_systems(
                Update,
                |mut commands: Commands, new: Query<Entity, Added<Mesh3d>>| {
                    for mesh in &new {
                        commands.entity(mesh).insert(NoFrustumCulling);
                    }
                },
            );
        }
        "no-instancing" => {
            app.add_systems(
                Update,
                |mut commands: Commands, new: Query<Entity, Added<Mesh3d>>| {
                    for mesh in &new {
                        commands.entity(mesh).insert(NoAutomaticBatching);
                    }
                },
            );
        }
        // Draws only what nothing else hides. Bevy needs the depth of the scene for it first.
        "depth" | "occlusion" => {
            let hide = variant == "occlusion";
            app.add_systems(
                Update,
                move |mut commands: Commands, new: Query<Entity, Added<MainCamera>>| {
                    for camera in &new {
                        commands.entity(camera).insert(DepthPrepass);
                        if hide {
                            commands.entity(camera).insert(OcclusionCulling);
                        }
                    }
                },
            );
        }
        "no-exhaust" => {
            app.add_systems(
                Update,
                |mut commands: Commands, new: Query<(Entity, &Name), Added<Mesh3d>>| {
                    for (mesh, name) in &new {
                        if name.as_str() == "Two-stroke exhaust haze" {
                            commands.entity(mesh).despawn();
                        }
                    }
                },
            );
        }
        // Parked at the first village around noon, as it is and without its people, smoke and lamplight.
        "village" | "village-empty" => {
            app.add_systems(Update, |world: &mut World, mut done: Local<bool>| {
                let mut sleds =
                    world.query_filtered::<&mut Transform, With<game_player::Snowmobile>>();
                let Some(mut sled) = sleds.iter_mut(world).next().filter(|_| !*done) else {
                    return;
                };
                // From the edge, facing the square.
                let seed = crate::wilds::DEFAULT_SEED;
                let at = village::home(seed).at + Vec2::Y * 40.;
                let ground = crate::wilds::height(seed, at);
                *sled = Transform::from_translation(at.extend(ground + 0.6).xzy());
                crate::wilds::sky::request_hour(world, 11).unwrap();
                *done = true;
            });
            if variant == "village-empty" {
                village::empty(app);
            }
        }
        "light-snow" => weather::hold(app, Kind::LightSnow),
        "blizzard" => weather::hold(app, Kind::Blizzard),
        "foggy" => weather::hold(app, Kind::Foggy),
        "view-3" => app.world_mut().resource_mut::<View>().0 = 3,
        "view-5" => app.world_mut().resource_mut::<View>().0 = 5,
        name => {
            let preset = Preset::ALL.into_iter().find(|preset| preset.name() == name);
            let preset = preset.unwrap_or_else(|| panic!("Unknown variant: {name}"));
            preset.apply(&mut app.world_mut().resource_mut::<Quality>());
        }
    }
}

/// `RPG_PERF_SIZE` is the window, such as `1280x720`. `RPG_PERF_VARIANT` changes one setting.
#[test]
#[ignore = "requires a desktop GPU and a release build"]
fn performance_route() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let size = std::env::var("RPG_PERF_SIZE").unwrap_or_else(|_| "3440x1440".into());
    let (width, height) = size.split_once('x').expect("a size such as 1280x720");
    let (width, height) = (width.to_owned(), height.to_owned());
    let started = Instant::now();
    let mut app = build_app(false).unwrap();
    apply(
        &mut app,
        &std::env::var("RPG_PERF_VARIANT").unwrap_or_default(),
    );
    app.add_systems(Startup, move |world: &mut World| {
        display::Settings::change(world, &["resolution", &width, &height]).unwrap();
    });
    crate::debug::without_overlay(&mut app);
    app.init_resource::<Part>().init_resource::<Peak>();
    route(&mut app, started, finish_part);
    app.add_systems(Last, measure);
    assert_eq!(app.run(), AppExit::Success);
}

/// Drives with the real clock while every frame is held up, and counts the physics steps.
#[test]
#[ignore = "requires a desktop GPU and a release build"]
fn simulation_rate_under_load() {
    /// The shortest frame in milliseconds, and the least steps per second.
    const LOADS: [(u64, f64); 5] = [(0, 59.), (40, 59.), (100, 59.), (200, 59.), (400, 0.)];
    const SECONDS: f64 = 5.;
    #[derive(Resource, Default)]
    struct Steps(u32);
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = build_app(false).unwrap();
    menu::add_pointer_test(&mut app);
    let rates = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let results = rates.clone();
    app.init_resource::<Steps>()
        .add_systems(FixedUpdate, |mut steps: ResMut<Steps>| steps.0 += 1)
        .add_systems(
            PreUpdate,
            (|mut frame: Local<usize>, mut keys: ResMut<ButtonInput<KeyCode>>| {
                *frame += 1;
                if *frame == PARTS[0].1 {
                    keys.press(KeyCode::KeyW);
                }
            })
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
        )
        .add_systems(
            First,
            move |mut frame: Local<usize>,
                  mut from: Local<Option<(Instant, u32, usize)>>,
                  mut last: Local<Option<Instant>>,
                  mut settle: Local<u32>,
                  steps: Res<Steps>,
                  mut exit: MessageWriter<AppExit>| {
                *frame += 1;
                if *frame < PARTS[0].1 {
                    return;
                }
                let mut rates = rates.lock().unwrap();
                let Some(&(load, _)) = LOADS.get(rates.len()) else {
                    exit.write(AppExit::Success);
                    return;
                };
                let held = last.map_or(Duration::ZERO, |last| last.elapsed());
                sleep(Duration::from_millis(load).saturating_sub(held));
                *last = Some(Instant::now());
                // The clock runs one frame behind, so the previous load would still count.
                if *settle < 3 {
                    *settle += 1;
                    return;
                }
                let (start, before, frames) = from.get_or_insert((Instant::now(), steps.0, 0));
                let seconds = start.elapsed().as_secs_f64();
                if seconds < SECONDS {
                    *frames += 1;
                    return;
                }
                let rate = f64::from(steps.0 - *before) / seconds;
                println!(
                    "PERF frames of at least {load} ms: {:.1} FPS, {rate:.1} steps per second",
                    *frames as f64 / seconds
                );
                rates.push(rate);
                *from = None;
                *settle = 0;
            },
        );
    assert_eq!(app.run(), AppExit::Success);
    for ((load, least), rate) in LOADS.iter().zip(results.lock().unwrap().iter()) {
        assert!(rate >= least && *rate < 61.5, "{load} ms: {rate}");
    }
}
