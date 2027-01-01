use super::*;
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
          camp: Option<ResMut<Camp>>,
          defs: Res<Catalog>| {
            *frame += 1;
            match *frame {
                60 => {
                    keys.press(KeyCode::KeyE);
                }
                61 => {
                    keys.release(KeyCode::KeyE);
                }
                70 => {
                    let mut camp = camp.unwrap();
                    for item in 2..=4 {
                        assert!(camp.apply(
                            &defs,
                            HOST_ID,
                            LOCKER,
                            Action::Take(item).request(item)
                        ));
                    }
                    players.single_mut().unwrap().translation = Vec3::new(72., -4., -86.);
                }
                120 | 135 | 370 => {
                    keys.press(KeyCode::KeyF);
                }
                121 | 136 | 371 => {
                    keys.release(KeyCode::KeyF);
                }
                150 => {
                    keys.press(KeyCode::KeyJ);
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
         camp: Option<Res<Camp>>,
         mut commands: Commands,
         mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if matches!(*frame, 180 | 335 | 390) {
                let line = camp.unwrap().members[&HOST_ID].line;
                assert!(matches!(
                    (*frame, line),
                    (180, fishing::Line::Jigged(..))
                        | (335, fishing::Line::Bite(..))
                        | (390, fishing::Line::Landed(_))
                ));
                println!("Fishing {} {line:?}", *frame);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("target/fishing-{}.png", *frame)));
            }
            if *frame == 410 {
                exit.write(AppExit::Success);
            }
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}
