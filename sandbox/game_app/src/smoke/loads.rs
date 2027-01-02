//! Opens and closes the world again and again, to find what stays behind.
use super::*;
use bevy::{
    diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin as SystemInfo},
    render::renderer::RenderDevice,
};
use std::sync::{Arc, Mutex};

const LOADS: usize = 12;
/// Frames in the world and then in the menu.
const PLAY: usize = 240;
const REST: usize = 120;

/// What is in memory while the menu is open.
#[derive(Clone, Copy, Debug)]
struct Sample {
    entities: u32,
    meshes: usize,
    images: usize,
    materials: usize,
    /// In MiB.
    ram: f64,
    graphics: f64,
}

fn sample(world: &World) -> Sample {
    let store = world.resource::<DiagnosticsStore>();
    let ram = store.get(&SystemInfo::PROCESS_MEM_USAGE);
    let report = world.resource::<RenderDevice>().wgpu_device();
    let report = report.generate_allocator_report();
    Sample {
        entities: world.entities().count_spawned(),
        meshes: world.resource::<Assets<Mesh>>().len(),
        images: world.resource::<Assets<Image>>().len(),
        materials: world.resource::<Assets<StandardMaterial>>().len(),
        ram: ram.and_then(|ram| ram.value()).unwrap_or(0.) * 1024.,
        graphics: report.map_or(0., |r| r.total_allocated_bytes as f64 / 1048576.),
    }
}

#[test]
#[ignore = "requires a desktop GPU"]
fn repeated_loads_leave_nothing_behind() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = build_app(false).unwrap();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    // Judged at the end, because a failed check inside the running app keeps its window open.
    let samples = Arc::new(Mutex::new((Vec::new(), Vec::new())));
    let results = Arc::clone(&samples);
    app.add_systems(First, move |world: &mut World, mut frame: Local<usize>| {
        *frame += 1;
        let (played, rested) = &mut *samples.lock().unwrap();
        match *frame % (PLAY + REST) {
            1 => world.resource_mut::<NextState<Phase>>().set(Phase::Sandbox),
            PLAY => {
                played.push(sample(world));
                world.resource_mut::<NextState<Phase>>().set(Phase::Menu);
            }
            0 => {
                rested.push(sample(world));
                println!("load {}: {:.0?}", rested.len(), rested.last().unwrap());
            }
            _ => {}
        }
        if rested.len() == LOADS {
            world.write_message(AppExit::Success);
        }
    });
    assert_eq!(app.run(), AppExit::Success);
    let (played, rested) = &*results.lock().unwrap();
    println!("in the world: {:.0?}", played[LOADS - 1]);
    // The world really was there, and the first load may fill caches.
    let first = &rested[1];
    for (played, rested) in played.iter().zip(rested).skip(1) {
        assert!(played.meshes > first.meshes + 20 && played.entities > first.entities + 100);
        let counts = |s: &Sample| (s.entities, s.meshes, s.images, s.materials);
        assert_eq!(counts(rested), counts(first));
        assert!(rested.graphics < first.graphics + 8.);
    }
    // RAM goes up and down by itself. A leak of 5 MiB in each load would show.
    let last = &rested[LOADS - 1];
    assert!(first.ram > 0. && last.ram < first.ram + 5. * (LOADS - 2) as f64);
}
