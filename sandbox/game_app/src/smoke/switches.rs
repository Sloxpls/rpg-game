//! Switches between the snowmobile models in the running world, to find stalls and leftovers.
use super::*;
use game_app::SledKind;
use game_player::Snowmobile;
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

/// Frames until the world stands still, and for each switch.
const SETTLE: usize = 300;
const SHOW: usize = 150;
const ROUNDS: usize = 3;

struct Switch {
    kind: SledKind,
    /// Milliseconds until the model is shown, and the two longest frames until the next switch.
    shown: Option<f32>,
    worst: [f32; 2],
    meshes: usize,
    materials: usize,
}

#[test]
#[ignore = "requires a desktop GPU"]
fn switching_models_neither_stalls_nor_leaks() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = build_app(false).unwrap();
    app.add_systems(Startup, |world: &mut World| {
        display::Settings::change(world, &["vsync", "off"]).unwrap();
        world.resource_mut::<NextState<Phase>>().set(Phase::Sandbox);
    });
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    let log = Arc::new(Mutex::new((Vec::new(), Vec::<Switch>::new())));
    let results = Arc::clone(&log);
    let (mut last, mut began) = (Instant::now(), Instant::now());
    app.add_systems(First, move |world: &mut World, mut frame: Local<usize>| {
        *frame += 1;
        let now = Instant::now();
        let took = (now - last).as_secs_f32() * 1000.;
        last = now;
        let (calm, switches) = &mut *log.lock().unwrap();
        let Some(since) = frame.checked_sub(SETTLE) else {
            if *frame > SETTLE - 100 {
                calm.push(took);
            }
            return;
        };
        if let Some(switch) = switches.last_mut()
            && since > 0
        {
            switch.worst[1] = switch.worst[1].max(took.min(switch.worst[0]));
            switch.worst[0] = switch.worst[0].max(took);
            if switch.shown.is_none() {
                let mut shown = world.query_filtered::<(), With<game_app::avatar::Imported>>();
                if shown.iter(world).next().is_some() {
                    switch.shown = Some((now - began).as_secs_f32() * 1000.);
                }
            }
            if since % SHOW == 0 {
                let mut sleds = world.query_filtered::<&SledKind, With<Snowmobile>>();
                assert_eq!(sleds.iter(world).next(), Some(&switch.kind));
                switch.meshes = world.resource::<Assets<Mesh>>().len();
                switch.materials = world.resource::<Assets<StandardMaterial>>().len();
            }
        }
        if since % SHOW == 0 {
            // The first one is shown already.
            let kind = SledKind::ALL[(since / SHOW + 1) % 4];
            if since / SHOW == ROUNDS * 4 {
                world.write_message(AppExit::Success);
                return;
            }
            let sled = world
                .query_filtered::<Entity, With<Snowmobile>>()
                .iter(world)
                .next()
                .unwrap();
            // Only the new model may set the mark again.
            let mut sled = world.entity_mut(sled);
            sled.remove::<game_app::avatar::Imported>();
            let name = kind.asset();
            debug::console::execute(world, &format!("spawn sled {name}")).unwrap();
            began = Instant::now();
            switches.push(Switch {
                kind,
                shown: None,
                worst: [0.; 2],
                meshes: 0,
                materials: 0,
            });
        }
    });
    assert_eq!(app.run(), AppExit::Success);
    let (calm, switches) = &mut *results.lock().unwrap();
    calm.sort_by(f32::total_cmp);
    println!(
        "calm: median {:.1} ms, worst {:.1} ms",
        calm[calm.len() / 2],
        calm[calm.len() - 1]
    );
    let calm = calm[calm.len() - 1];
    for (i, switch) in switches.iter().enumerate() {
        let shown = switch.shown.expect("the model appears");
        let [worst, next] = switch.worst;
        println!(
            "{}: shown after {shown:.1} ms, longest frames {worst:.1} and {next:.1} ms, {} meshes",
            switch.kind.asset(),
            switch.meshes
        );
        // Loading happens beside the game. One dropped frame at 60 FPS would fail here.
        assert!(shown < 250. && worst < calm + 16.);
        // The same model later: nothing stayed behind from the others.
        if let Some(later) = switches.get(i + 4) {
            assert!(later.meshes <= switch.meshes + 4);
            assert_eq!(later.materials, switch.materials);
        }
    }
}
