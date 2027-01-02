//! Pictures of height map terrain, and the cost of its levels of detail on a large map.
use super::*;
use game_core::{MainCamera, Player, SurfaceMaterial, terrain::*};
use std::{sync::Arc, time::Instant};

/// Fly over the large map at this height and speed per frame.
const FLIGHT: (f32, f32) = (60., 2.);

#[derive(Resource, Default)]
struct Large(Option<f32>);

fn fly(large: Res<Large>, mut cameras: Query<&mut Transform, With<MainCamera>>) {
    if let (Some(z), Ok(mut camera)) = (large.0, cameras.single_mut()) {
        let eye = Vec3::new(30., FLIGHT.0, z);
        *camera = Transform::from_translation(eye).looking_to(Vec3::new(0.2, -0.25, -1.), Vec3::Y);
    }
}

#[test]
#[ignore = "requires a desktop GPU and workspace working directory"]
fn terrain_probe() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut settings = display::Settings::load("config/window.ron").unwrap();
    settings.adjust(&["vsync", "off"]).unwrap();
    let mut app = build_area(false, settings, "assets", "hills").unwrap();
    app.init_resource::<Large>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / 60.),
        ))
        .add_systems(
            PostUpdate,
            fly.after(game_camera::CheckSightLine)
                .before(TransformSystems::Propagate),
        )
        .add_systems(
            PreUpdate,
            (|mut frame: Local<u32>, mut keys: ResMut<ButtonInput<KeyCode>>| {
                *frame += 1;
                match *frame {
                    30 => keys.press(KeyCode::KeyW),
                    640 => keys.release(KeyCode::KeyW),
                    _ => {}
                }
            })
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
        )
        .add_systems(Last, steps);
    assert_eq!(app.run(), AppExit::Success);
}

fn steps(
    world: &mut World,
    mut frame: Local<u32>,
    mut last: Local<Option<Instant>>,
    mut times: Local<Vec<f32>>,
) {
    *frame += 1;
    let now = Instant::now();
    let took = last
        .replace(now)
        .map_or(0., |last| (now - last).as_secs_f32() * 1000.);
    let picture = |world: &mut World, name: &str| {
        world
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/terrain-{name}.png")));
    };
    match *frame {
        60 => picture(world, "start"),
        450 => picture(world, "ridge"),
        640 => {
            let mut players = world.query_filtered::<&Transform, With<Player>>();
            let at = players.single(world).unwrap().translation;
            println!("walked to {at:.1}");
            assert!(at.z < -36., "the walker crossed the ridge: {at}");
            picture(world, "north");
        }
        660 => {
            let old = world
                .query_filtered::<Entity, With<Terrain>>()
                .single(world)
                .unwrap();
            world.despawn(old);
            let wave = |p: Vec2, size: f32, high: f32| {
                high * (p.x / size).sin() * (p.y / size * 1.3 + p.x / size * 0.4).cos()
            };
            let shape = |p| wave(p, 90., 22.) + wave(p, 31., 6.) + wave(p, 7., 0.8);
            let map = HeightMap::from_fn([1025; 2], 1., shape).unwrap();
            let middle = map.size() / 2.;
            world.spawn((
                Terrain(Arc::new(map)),
                SurfaceMaterial("slate".into()),
                Transform::from_xyz(-middle.x, 0., -middle.y),
            ));
            world.resource_mut::<Large>().0 = Some(400.);
        }
        700 => picture(world, "large"),
        720..=1019 => {
            *world.resource_mut::<Large>().0.as_mut().unwrap() -= FLIGHT.1;
            times.push(took);
        }
        1020 => {
            picture(world, "large-far");
            times.sort_by(f32::total_cmp);
            let at = |part: f32| times[(times.len() as f32 * part) as usize];
            println!(
                "flight over 1 km²: median {:.1} ms, 99 % {:.1} ms, worst {:.1} ms",
                at(0.5),
                at(0.99),
                at(0.9999)
            );
        }
        1050 => {
            world.write_message(AppExit::Success);
        }
        _ => {}
    }
}
