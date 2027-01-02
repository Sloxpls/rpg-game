use super::{action::Action, items::Catalog, places::LOCKER, world::WorldState, *};
use game_network::HOST_ID;

mod wardrobe;
#[test]
#[ignore = "requires a desktop GPU"]
fn ice_fishing_window() {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    crate::menu::add_pointer_test(&mut app);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    app.add_systems(
        PreUpdate,
        (|mut frame: Local<u32>,
          mut keys: ResMut<ButtonInput<KeyCode>>,
          mut players: Query<&mut Transform, With<game_core::Player>>,
          world: Option<ResMut<WorldState>>,
          defs: Res<Catalog>,
          time: Res<Time>,
          mut mouse: ResMut<ButtonInput<MouseButton>>,
          mut w: Single<&mut Window>| {
            if *frame >= 100 {
                w.bypass_change_detection().focused = true
            }
            *frame += 1;
            match *frame {
                60 => {
                    keys.press(KeyCode::KeyE);
                }
                61 => {
                    keys.release(KeyCode::KeyE);
                }
                70 => {
                    let mut world = world.unwrap();
                    for item in 2..=4 {
                        assert!(world.carry(
                            &defs,
                            HOST_ID,
                            LOCKER,
                            Action::Take(item).request(item)
                        ));
                    }
                    players.single_mut().unwrap().translation = Vec3::new(72., -4., -86.);
                }
                120 | 135 | 350 => {
                    mouse.press(MouseButton::Left);
                }
                121 | 136 | 351 => {
                    mouse.release(MouseButton::Left);
                }
                130 => {
                    keys.press(KeyCode::Digit2);
                }
                131 => {
                    keys.release(KeyCode::Digit2);
                }
                150 => {
                    keys.press(KeyCode::KeyJ);
                }
                360..=500 if *frame % 2 == 0 => {
                    let line = world.unwrap().members[&HOST_ID].line;
                    match line {
                        fishing::Line::Reeling(..) if *frame % 12 == 0 => {
                            keys.press(KeyCode::KeyF);
                        }
                        fishing::Line::Caught(_, _, 1..) if *frame >= 460 && *frame % 12 == 0 => {
                            keys.press(KeyCode::KeyH);
                        }
                        _ => {}
                    }
                }
                361..=501 => {
                    keys.release(KeyCode::KeyF);
                    keys.release(KeyCode::KeyH);
                }
                510 => {
                    keys.press(KeyCode::KeyG);
                }
                511 => {
                    keys.release(KeyCode::KeyG);
                }
                540 => {
                    keys.press(KeyCode::KeyB);
                }
                541 => {
                    keys.release(KeyCode::KeyB);
                }
                550 => {
                    keys.press(KeyCode::KeyI);
                }
                551 => {
                    keys.release(KeyCode::KeyI);
                }
                557 | 560 | 578 => {
                    let grid = inventory::Layout::new(w.size(), true, false);
                    let pos = if *frame == 560 {
                        Vec2::new(25., 25.)
                    } else {
                        grid.pos(9) + Vec2::splat(grid.cell / 2.)
                    };
                    w.bypass_change_detection().set_cursor_position(Some(pos));
                    if *frame == 557 {
                        mouse.press(MouseButton::Left);
                    }
                    if *frame == 560 {
                        mouse.release(MouseButton::Left);
                    }
                    if *frame == 578 {
                        keys.press(KeyCode::ShiftLeft);
                        mouse.press(MouseButton::Right);
                    }
                }
                565 | 572 => {
                    keys.press(KeyCode::KeyI);
                }
                566 | 573 => {
                    keys.release(KeyCode::KeyI);
                }
                568 => {
                    keys.press(KeyCode::KeyB);
                }
                569 => {
                    keys.release(KeyCode::KeyB);
                }
                579 => {
                    keys.release(KeyCode::ShiftLeft);
                    mouse.release(MouseButton::Right);
                }
                160 => {
                    // Advance to the bite without rendering thousands of waiting frames.
                    let mut world = world.unwrap();
                    let m = world.members.get_mut(&HOST_ID).unwrap();
                    let fishing::Line::Jigged(_, deadline, _) = &mut m.line else {
                        panic!("missing jig")
                    };
                    assert!(*deadline > 0.);
                    *deadline = time.elapsed_secs_f64() + 2.75;
                }
                151 => {
                    keys.release(KeyCode::KeyJ);
                }
                _ => (),
            }
        })
        .after(bevy::input::InputSystems)
        .before(game_core::ReadActions),
    );
    app.add_systems(
        Last,
        |mut frame: Local<u32>,
         world: Option<Res<WorldState>>,
         mut commands: Commands,
         mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if *frame == 115 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("target/drill.png"));
            }
            if matches!(*frame, 180 | 335 | 390 | 455 | 525 | 563) {
                let world = world.unwrap();
                if *frame >= 525 {
                    assert_eq!(world.ground_fish.len(), 1);
                }
                let line = world.members[&HOST_ID].line;
                assert!(matches!(
                    (*frame, line),
                    (180, fishing::Line::Jigged(..))
                        | (335, fishing::Line::Bite(..))
                        | (390, fishing::Line::Reeling(..))
                        | (455, fishing::Line::Caught(..))
                        | (525 | 563, fishing::Line::Idle)
                ));
                println!("Fishing {} {line:?}", *frame);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("target/fishing-{}.png", *frame)));
            } else if *frame == 575 {
                assert!(world.unwrap().members[&HOST_ID].pack.first(9).is_some());
            } else if *frame == 590 {
                assert!(world.as_ref().unwrap().ground_fish.is_empty());
                let m = &world.unwrap().members[&HOST_ID];
                assert_eq!(m.line, fishing::Line::Idle);
                assert!(m.pack.first(9).is_none());
                exit.write(AppExit::Success);
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}

#[test]
#[ignore = "requires a desktop GPU"]
fn inventory_window() {
    move_items(100, "inventory");
}

#[test]
#[ignore = "requires a desktop GPU"]
fn enlarged_inventory_window() {
    move_items(150, "inventory-large");
}

fn move_items(size: u32, name: &'static str) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    app.world_mut()
        .resource_mut::<crate::menu::MenuSettings>()
        .set_size(size);
    crate::menu::add_pointer_test(&mut app);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    app.add_systems(
        PreUpdate,
        (|mut frame: Local<u32>,
          mut keys: ResMut<ButtonInput<KeyCode>>,
          mut mouse: ResMut<ButtonInput<MouseButton>>,
          mut scroll: ResMut<bevy::input::mouse::AccumulatedMouseScroll>,
          mut players: Query<&mut Transform, With<game_core::Player>>,
          scale: Res<UiScale>,
          mut w: Single<&mut Window>| {
            *frame += 1;
            if (135..140).contains(&*frame) {
                // Five notches to the next slots.
                scroll.delta.y = -1.;
            }
            if *frame >= 70 {
                let w = w.bypass_change_detection();
                w.focused = true;
                let grid = inventory::Layout::new(w.size() / scale.0, true, true);
                let slot = match *frame {
                    85..=90 => 36,
                    91..=95 => 0,
                    96..=99 => 37,
                    100..=103 => 38,
                    104..=110 => 39,
                    111..=114 => 11,
                    _ => 1,
                };
                let at = grid.pos(slot) + Vec2::splat(grid.cell / 2.);
                w.set_cursor_position(Some(at * scale.0));
            }
            match *frame {
                60 => {
                    keys.press(KeyCode::KeyE);
                }
                61 => {
                    keys.release(KeyCode::KeyE);
                }
                70 => players.single_mut().unwrap().translation = LOCKER + Vec3::Z,
                78 => {
                    keys.press(KeyCode::KeyF);
                }
                79 => {
                    keys.release(KeyCode::KeyF);
                }
                85 | 104 => {
                    mouse.press(MouseButton::Left);
                }
                96 | 100 => {
                    keys.press(KeyCode::ShiftLeft);
                    mouse.press(MouseButton::Left);
                }
                91 | 97 | 101 | 111 => {
                    keys.release(KeyCode::ShiftLeft);
                    mouse.release(MouseButton::Left);
                }
                130 => {
                    keys.press(KeyCode::Escape);
                }
                131 => {
                    keys.release(KeyCode::Escape);
                    keys.press(KeyCode::Digit2);
                }
                132 => {
                    keys.release(KeyCode::Digit2);
                }
                144 | 150 => keys.press(KeyCode::F5),
                145 | 151 => keys.release(KeyCode::F5),
                _ => (),
            }
        })
        .after(bevy::input::InputSystems)
        .before(game_core::ReadActions),
    );
    app.add_systems(
        Last,
        move |mut frame: Local<u32>,
              world: Option<Res<WorldState>>,
              panel: Option<Res<Panel>>,
              camera: Query<&Transform, With<game_core::MainCamera>>,
              labels: Query<&Text>,
              mut height: Local<f32>,
              mut commands: Commands,
              mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if *frame == 120 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("target/{name}.png")));
                let c = world.unwrap();
                let bag = &c.members[&HOST_ID].pack;
                assert_eq!(bag.first(0).unwrap().1.kind, 2);
                assert_eq!(bag.first(1).unwrap().1.kind, 3);
                assert_eq!(bag.first(2).unwrap().1.kind, 4);
                assert_eq!(bag.first(11).unwrap().1.kind, 3);
            }
            if *frame == 134 {
                *height = camera.single().unwrap().translation.y;
            }
            if matches!(*frame, 143 | 147 | 153) {
                assert_eq!(labels.iter().any(|text| text.0 == "9"), *frame != 147);
            }
            if *frame == 155 {
                let p = panel.unwrap();
                assert!(!p.open);
                assert_eq!(p.ui.selected, 6);
                // Scrolling through the slots leaves the camera alone.
                let moved = camera.single().unwrap().translation.y - *height;
                assert!(moved.abs() < 0.02, "{moved}");
                exit.write(AppExit::Success);
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}
