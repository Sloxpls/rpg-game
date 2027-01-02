//! Changes the files of a model and a texture while the game shows them.
use super::*;
use game_app::avatar::Imported;
use game_physics::{Vehicle, VehicleState};
use game_player::Snowmobile;
use game_rendering::StandIn;
use std::{path::PathBuf, time::Duration};

/// Frames for each step. The files are looked at once per second.
const STEP: usize = 130;

fn copy(from: &str, to: &str) {
    std::fs::create_dir_all(PathBuf::from(to).parent().unwrap()).unwrap();
    std::fs::copy(from, to).unwrap();
}

/// The visible left ski: whose it is, and how it is turned.
fn ski(world: &mut World) -> (String, Quat) {
    let mut parts = world.query::<(&Name, &Transform, &InheritedVisibility)>();
    let mut skis = parts
        .iter(world)
        .filter(|(name, _, seen)| seen.get() && name.as_str().ends_with("Ski.L"));
    let (name, pose, _) = skis.next().expect("a model with skis");
    let found = (name.to_string(), pose.rotation);
    assert!(skis.next().is_none(), "one machine, one left ski");
    found
}

/// How the rider holds the left arm, which only the animation does.
fn shoulder(world: &mut World) -> Quat {
    let mut bones = world.query::<(&Name, &Transform)>();
    let mut arms = bones
        .iter(world)
        .filter(|(name, _)| name.as_str() == "upper_arm.L");
    arms.next().expect("a rider with arms").1.rotation
}

#[test]
#[ignore = "requires a desktop GPU"]
fn changed_files_appear_without_a_restart() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    // A failed check inside the running app would keep its window open.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        hook(info);
        std::process::exit(1);
    }));
    let root = format!("target/reload-{}", std::process::id());
    let model = format!("{root}/models/spitfire_340.glb");
    let texture = format!("{root}/textures/color/snow.png");
    let ghost = format!("{root}/models/ghost.glb");
    copy("assets/models/spitfire_340.glb", &model);
    let rider = format!("{root}/models/{}.glb", game_app::avatar::RIDER_MODEL);
    copy("assets/models/winter_valley_rider.glb", &rider);
    for name in ["snow", "slate"] {
        let file = format!("textures/color/{name}.png");
        copy(&format!("assets/shared/{file}"), &format!("{root}/{file}"));
        let file = format!("materials/{name}.ron");
        copy(&format!("assets/shared/{file}"), &format!("{root}/{file}"));
    }
    copy(
        "assets/materials/marker.ron",
        &format!("{root}/materials/marker.ron"),
    );
    let settings = display::Settings::load("config/window.ron").unwrap();
    let mut app = build_area(false, settings, &root, "winter").unwrap();
    let before = std::sync::Mutex::new(None);
    let pose = std::sync::Mutex::new(None);
    app.add_systems(First, move |world: &mut World, mut frame: Local<usize>| {
        *frame += 1;
        std::thread::sleep(Duration::from_millis(20));
        let sled = world
            .query_filtered::<Entity, With<Snowmobile>>()
            .iter(world)
            .next();
        // What the simulation knows about the machine, and when it last changed.
        let rules = |world: &World| {
            let sled = world.entity(sled.unwrap());
            assert!(sled.contains::<Imported>() && sled.contains::<VehicleState>());
            (sled.id(), sled.get_ref::<Vehicle>().unwrap().last_changed())
        };
        let bones = |world: &mut World| {
            let mut names = world.query::<(Entity, &Name)>();
            let chest = names.iter(world).find(|(_, name)| name.as_str() == "chest");
            chest.expect("a rider").0
        };
        let picture = |world: &mut World, name: &str| {
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/reload-{name}.png")));
        };
        let stand_ins = |world: &mut World| world.query::<&StandIn>().iter(world).count();
        match *frame {
            STEP => {
                assert!(ski(world).0.starts_with("Spitfire"));
                *before.lock().unwrap() = Some(rules(world));
                *pose.lock().unwrap() = Some((bones(world), shoulder(world)));
                picture(world, "before");
                // A model that does not exist.
                let scene = {
                    let server = world.resource::<AssetServer>();
                    game_rendering::model_scene(server, "ghost")
                };
                world.spawn((scene, Transform::from_xyz(3., 0., -4.)));
            }
            n if n == STEP + 20 => {
                copy("assets/models/saga_440.glb", &model);
                copy("assets/shared/textures/color/slate.png", &texture);
                // The same rider again, as after an export without changes.
                let bytes = std::fs::read(&rider).unwrap();
                std::fs::write(&rider, bytes).unwrap();
            }
            n if n == STEP * 2 + 40 => {
                assert_eq!(stand_ins(world), 1);
                assert!(ski(world).0.starts_with("Saga"), "{:?}", ski(world));
                assert_eq!(Some(rules(world)), *before.lock().unwrap());
                picture(world, "after");
                // A new skeleton in the same seated pose.
                let (old, bent) = pose.lock().unwrap().unwrap();
                assert_ne!(bones(world), old);
                let off = shoulder(world).angle_between(bent);
                assert!(off < 0.1, "the arm is off by {off}");
                world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::KeyA);
            }
            n if n == STEP * 2 + 80 => {
                // The new parts move with the handlebar.
                assert!(ski(world).1.angle_between(Quat::IDENTITY) > 0.05);
                std::fs::write(&model, b"broken").unwrap();
                copy("assets/models/korp_850.glb", &ghost);
            }
            n if n == STEP * 3 + 100 => {
                assert!(world.entity(sled.unwrap()).contains::<Imported>());
                let mut parts = world.query::<&Name>();
                let mut skis = |kind: &str| {
                    let named = |name: &&Name| name.starts_with(kind) && name.ends_with("Ski.L");
                    parts.iter(world).filter(named).count()
                };
                assert_eq!([skis("Saga"), skis("Korp")], [1, 1]);
                assert_eq!(stand_ins(world), 0);
                picture(world, "broken");
            }
            n if n == STEP * 3 + 120 => {
                world.write_message(AppExit::Success);
            }
            _ => {}
        }
    });
    assert_eq!(app.run(), AppExit::Success);
    std::fs::remove_dir_all(root).unwrap();
}
