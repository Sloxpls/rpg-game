//! Pictures of two villages from outside and inside.
use super::{
    super::{DEFAULT_SEED, sky, weather},
    *,
};
use crate::gear::{Panel, world::WorldState};
use bevy::{
    camera::visibility::VisibilitySystems,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use game_core::{MainCamera, Player};

/// A fixed view from and towards places in the world, instead of the chase camera.
#[derive(Resource, Default)]
struct View(Option<[Vec3; 2]>);

#[test]
#[ignore = "requires a desktop GPU"]
fn village_window() {
    run(direct);
}

/// Villagers from close by, and someone asleep.
#[test]
#[ignore = "requires a desktop GPU"]
fn villagers_window() {
    run(villagers);
}

/// Small talk, a rumour and its mark on the map, all with the keys a player uses.
#[test]
#[ignore = "requires a desktop GPU"]
fn rumour_window() {
    run(rumour);
}

/// Smoke and lamps at different hours, and smoke in a storm.
#[test]
#[ignore = "requires a desktop GPU"]
fn evening_window() {
    run(evening);
}

#[test]
#[ignore = "requires a desktop GPU"]
fn workshop_and_forest_window() {
    run(obstacles);
}

fn run<M>(script: impl bevy::ecs::system::IntoSystem<(), (), M> + 'static) {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    let script = bevy::ecs::system::IntoSystem::into_system(script);
    app.init_resource::<View>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / 60.),
        ));
    app.add_systems(
        PreUpdate,
        script
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
    );
    app.add_systems(
        PostUpdate,
        (|view: Res<View>, mut camera: Query<&mut GlobalTransform, With<MainCamera>>| {
            if let (Some([from, to]), Ok(mut camera)) = (view.0, camera.single_mut()) {
                *camera = Transform::from_translation(from)
                    .looking_at(to, Vec3::Y)
                    .into();
            }
        })
        .after(TransformSystems::Propagate)
        .before(bevy::light::SimulationLightSystems::UpdateDirectionalLightCascades)
        .before(VisibilitySystems::UpdateFrusta),
    );
    assert_eq!(app.run(), AppExit::Success);
}

fn villagers(world: &mut World, mut frame: Local<u32>) {
    *frame += 1;
    let village = home(DEFAULT_SEED);
    let stand = |at: Vec2, up| at.extend(height(DEFAULT_SEED, at) + up).xzy();
    let press = |world: &mut World, key, down| {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        if down {
            keys.press(key)
        } else {
            keys.release(key)
        }
    };
    match *frame {
        7 | 8 => press(world, KeyCode::Enter, *frame == 7),
        60 | 61 => press(world, KeyCode::KeyE, *frame == 60),
        70 => {
            world
                .query_filtered::<&mut Transform, With<Player>>()
                .single_mut(world)
                .unwrap()
                .translation = stand(village.place(Vec2::new(2., 4.)), 0.1);
            world.resource_mut::<View>().0 = Some([
                stand(village.place(Vec2::new(3., 30.)), 7.),
                stand(village.place(Vec2::new(0., 0.)), 1.),
            ]);
            assert!(sky::request_hour(world, 12).unwrap());
        }
        // Look at each of them in turn from the front.
        240..700 if *frame % 60 == 0 => {
            let mut folk = world.query_filtered::<&Transform, With<folk::Villager>>();
            let all: Vec<_> = folk.iter(world).copied().collect();
            let who = all[(*frame as usize / 60) % all.len()];
            world.resource_mut::<View>().0 = Some([
                who.translation + who.rotation * Vec3::new(1.2, 1.9, -3.6),
                who.translation + Vec3::Y * 1.,
            ]);
        }
        700 => {
            let house = &village.houses()[1];
            let pose = Transform::from_translation(stand(house.at, 0.))
                .with_rotation(Quat::from_rotation_y(house.turn));
            world.resource_mut::<View>().0 =
                Some([Vec3::new(0., 2.3, 2.2), Vec3::new(0., 0.6, -1.5)].map(|at| pose * at));
            assert!(sky::request_hour(world, 23).unwrap());
            // Midnight passes quickly for this picture.
            for (mut villager, _) in world
                .query::<(&mut folk::Villager, &Transform)>()
                .iter_mut(world)
            {
                villager.rush_home();
            }
            assert!(sky::request_hour(world, 3).unwrap());
        }
        235 | 295 | 355 | 415 | 475 | 535 | 790 => {
            let name = format!("target/village-folk-{}.png", *frame);
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(name));
        }
        810 => {
            world.write_message(AppExit::Success);
        }
        _ => {}
    }
}

fn rumour(world: &mut World, mut frame: Local<u32>, mut who: Local<Option<Entity>>) {
    *frame += 1;
    let village = home(DEFAULT_SEED);
    let walk = |world: &mut World, to: Vec3| {
        let mut players = world.query_filtered::<&mut Transform, With<Player>>();
        players.single_mut(world).unwrap().translation = to;
    };
    for (key, at) in [
        (KeyCode::Enter, 7),
        (KeyCode::KeyE, 60),
        (KeyCode::KeyF, 420),
        (KeyCode::KeyF, 560),
        (KeyCode::KeyM, 620),
    ] {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        if *frame == at {
            keys.press(key);
        } else if *frame == at + 1 {
            keys.release(key);
        }
    }
    match *frame {
        70 => {
            let at = village.place(Vec2::new(2., 4.));
            walk(world, at.extend(height(DEFAULT_SEED, at) + 0.1).xzy());
            assert!(sky::request_hour(world, 12).unwrap());
        }
        // First someone who sends the player on, then the one who knows.
        400 | 540 => {
            let mut folk = world.query::<(Entity, &folk::Villager)>();
            *who = folk
                .iter(world)
                .find(|(_, v)| v.knows() == (*frame == 540))
                .map(|(e, _)| e);
            let pose = *world.get::<Transform>(who.unwrap()).unwrap();
            walk(
                world,
                pose.translation + pose.rotation * Vec3::new(0.3, 0.1, -1.6),
            );
        }
        480 => assert!(world.resource::<WorldState>().tales.is_empty()),
        619 => {
            let tales = &world.resource::<WorldState>().tales;
            let giant = tales[&village.key()].giant.unwrap();
            let lake = super::super::lakes::name(DEFAULT_SEED, giant.lake.unwrap());
            let mut texts = world.query::<&Text>();
            assert!(texts.iter(world).any(|text| text.contains(&lake)), "{lake}");
        }
        470 | 610 | 680 => {
            let name = format!("target/village-talk-{}.png", *frame);
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(name));
        }
        700 => {
            world.write_message(AppExit::Success);
        }
        _ => {}
    }
}

fn evening(world: &mut World, mut frame: Local<u32>) {
    *frame += 1;
    let village = home(DEFAULT_SEED);
    let stand = |at: Vec2, up| at.extend(height(DEFAULT_SEED, at) + up).xzy();
    match *frame {
        7 => world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter),
        8 => world
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Enter),
        60 => world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE),
        61 => world
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyE),
        70 => {
            world
                .query_filtered::<&mut Transform, With<Player>>()
                .single_mut(world)
                .unwrap()
                .translation = stand(village.place(Vec2::new(0., 6.)), 0.1);
            world.resource_mut::<View>().0 = Some([
                stand(village.place(Vec2::new(10., 34.)), 5.),
                stand(village.place(Vec2::new(0., -6.)), 4.),
            ]);
            assert!(sky::request_hour(world, 12).unwrap());
        }
        250 => assert!(sky::request_hour(world, 18).unwrap()),
        350 => assert!(sky::request_hour(world, 20).unwrap()),
        450 => assert!(sky::request_hour(world, 2).unwrap()),
        550 => {
            assert!(sky::request_hour(world, 13).unwrap());
            assert!(weather::request(world, weather::Kind::Blizzard).unwrap());
        }
        240 | 340 | 440 | 540 | 1500 => {
            let name = match *frame {
                240 => "noon",
                340 => "dusk",
                440 => "evening",
                540 => "midnight",
                _ => "storm",
            };
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/village-{name}.png")));
        }
        1520 => {
            world.write_message(AppExit::Success);
        }
        _ => {}
    }
}

fn obstacles(world: &mut World, mut frame: Local<u32>) {
    *frame += 1;
    let seed = DEFAULT_SEED;
    let stand = |at: Vec2| at.extend(height(seed, at)).xzy();
    let place = |world: &mut World, at: Vec2, camera: Vec2| {
        world
            .query_filtered::<&mut Transform, With<Player>>()
            .single_mut(world)
            .unwrap()
            .translation = stand(at) + Vec3::Y * 0.1;
        world.resource_mut::<View>().0 =
            Some([stand(camera) + Vec3::Y * 2.5, stand(at) + Vec3::Y * 1.3]);
    };
    match *frame {
        7 | 60 => world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(if *frame == 7 {
                KeyCode::Enter
            } else {
                KeyCode::KeyE
            }),
        8 | 61 => world
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(if *frame == 8 {
                KeyCode::Enter
            } else {
                KeyCode::KeyE
            }),
        70 => {
            assert!(sky::request_hour(world, 12).unwrap());
            let v = home(seed);
            place(world, v.workshop(), v.place(Vec2::new(1., -3.)));
        }
        185 | 320 => {
            let name = if *frame == 185 { "workshop" } else { "forest" };
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/{name}.png")));
        }
        200 => {
            use super::super::land::{Biome, feature};
            let log = super::super::square(IVec2::ZERO, 180)
                .filter_map(|cell| feature(seed, cell))
                .find(|f| f.tree == Some(Biome::Thicket) && (0.14..0.36).contains(&f.variant))
                .unwrap();
            let at = log.point;
            place(world, at, at + Vec2::new(4., 7.));
        }
        340 => {
            world.write_message(AppExit::Success);
        }
        _ => {}
    }
}

fn direct(world: &mut World, mut frame: Local<u32>) {
    *frame += 1;
    let key = |world: &mut World, key, frame: u32, at: u32| {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        if frame == at {
            keys.press(key);
        } else if frame == at + 1 {
            keys.release(key);
        }
    };
    let frame = *frame;
    key(world, KeyCode::Enter, frame, 7);
    key(world, KeyCode::KeyE, frame, 60);
    key(world, KeyCode::KeyF, frame, 300);
    key(world, KeyCode::KeyI, frame, 320);
    key(world, KeyCode::KeyM, frame, 340);
    key(world, KeyCode::KeyM, frame, 355);
    let seed = DEFAULT_SEED;
    let [first, second] = [0, 1].map(|i| closest(seed, Vec2::ZERO)[i]);
    let stand = |at: Vec2| at.extend(height(seed, at) + 0.1).xzy();
    let put = |world: &mut World, at: Vec2| {
        let mut players = world.query_filtered::<&mut Transform, With<Player>>();
        players.single_mut(world).unwrap().translation = stand(at);
    };
    let above = |village: Village, up| {
        let at = village.place(Vec2::new(14., 44.)).extend(0.).xzy();
        let ground = Vec3::Y * height(seed, village.at);
        [
            at + ground + Vec3::Y * up,
            stand(village.place(Vec2::new(0., -6.))),
        ]
    };
    // A view in the plan of a house, from one corner to the other.
    let within = |house: &House, from: Vec3, to: Vec3| {
        let pose = Transform::from_translation(house.at.extend(height(seed, house.at)).xzy())
            .with_rotation(Quat::from_rotation_y(house.turn));
        [from, to].map(|at| pose * at)
    };
    let shop = &first.houses()[0];
    let home = &first.houses()[1];
    let view = match frame {
        70 => {
            assert!(sky::request_hour(world, 12).unwrap());
            put(world, first.place(Vec2::new(0., 6.)));
            Some(above(first, 15.))
        }
        190 => Some(within(
            shop,
            Vec3::new(3., 2.2, 15.),
            Vec3::new(0., 1.6, 0.),
        )),
        210 => Some(within(
            shop,
            Vec3::new(3.6, 2.3, 3.4),
            Vec3::new(-1.2, 1., -3.),
        )),
        230 => {
            put(world, first.shop());
            None
        }
        400 => Some(within(
            home,
            Vec3::new(2.4, 2.1, 2.3),
            Vec3::new(-1., 0.7, -2.),
        )),
        420 => Some(within(
            home,
            Vec3::new(-2.4, 2.1, -2.),
            Vec3::new(1., 0.7, 2.2),
        )),
        440 => {
            put(world, home.at);
            None
        }
        500 => {
            assert!(weather::request(world, weather::Kind::Blizzard).unwrap());
            return;
        }
        // The storm takes 15 seconds to build up.
        1440 => Some(within(
            home,
            Vec3::new(2.4, 2.1, 2.3),
            Vec3::new(-1., 0.9, 2.9),
        )),
        1460 => {
            assert!(weather::request(world, weather::Kind::Clear).unwrap());
            assert!(sky::request_hour(world, 23).unwrap());
            put(world, first.place(Vec2::new(0., 6.)));
            Some(above(first, 12.))
        }
        2400 => {
            assert!(sky::request_hour(world, 12).unwrap());
            put(world, second.place(Vec2::new(0., 6.)));
            Some(above(second, 15.))
        }
        _ => {
            let name = match frame {
                185 => "outside",
                205 => "shop-front",
                225 => "shop-inside",
                295 => "shop-chase",
                318 => {
                    assert!(world.resource::<Panel>().open);
                    "shop-open"
                }
                350 => "map",
                415 => "home-1",
                435 => "home-2",
                495 => "home-chase",
                1455 => "storm-indoors",
                2390 => "night",
                2520 => "second",
                2540 => {
                    world.write_message(AppExit::Success);
                    return;
                }
                _ => return,
            };
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/village-{name}.png")));
            return;
        }
    };
    world.resource_mut::<View>().0 = view;
}
