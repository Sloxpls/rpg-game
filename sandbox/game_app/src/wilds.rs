//! Runtime composition for the playable Winter Valley world.
mod chunk;
pub(crate) mod lakes;
mod land;
mod map;
mod sky;
mod surface;

use bevy::prelude::*;
use game_camera::CameraTarget;
use game_core::Player;
use game_world::Phase;
pub(crate) use land::DEFAULT_SEED;
use land::SIDE;
use std::collections::{HashMap, HashSet};

pub struct WildsPlugin;
impl Plugin for WildsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(sky::environment())
            .add_systems(OnEnter(Phase::Sandbox), (begin, sky::spawn))
            .add_systems(PreUpdate, stream.run_if(in_state(Phase::Sandbox)))
            .add_systems(Update, map::update.run_if(in_state(Phase::Sandbox)))
            .add_systems(PostUpdate, sky::follow.before(TransformSystems::Propagate))
            .add_systems(OnExit(Phase::Sandbox), end);
    }
}

#[derive(Resource, Default)]
struct Stream {
    surfaces: surface::Surfaces,
    seed: Option<u32>,
    visible: HashMap<IVec2, Entity>,
    physical: HashMap<IVec2, Entity>,
    focus: Vec<IVec2>,
    queue: Vec<IVec2>,
}

fn begin(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Stream {
        surfaces: surface::create(&mut images, &mut materials),
        ..default()
    });
    map::setup(&mut commands);
}
fn end(mut commands: Commands) {
    commands.remove_resource::<Stream>();
    commands.remove_resource::<game_physics::GroundCover>();
    commands.remove_resource::<map::Atlas>();
}

fn sector(pos: Vec2) -> IVec2 {
    (pos / SIDE as f32).floor().as_ivec2()
}
fn square(center: IVec2, r: i32) -> impl Iterator<Item = IVec2> {
    (-r..=r).flat_map(move |z| (-r..=r).map(move |x| center + IVec2::new(x, z)))
}
fn at(key: IVec2) -> Transform {
    Transform::from_xyz((key.x * SIDE) as f32, 0., (key.y * SIDE) as f32)
}
fn retain(active: &mut HashMap<IVec2, Entity>, wanted: &HashSet<IVec2>, commands: &mut Commands) {
    active.retain(|key, entity| {
        if wanted.contains(key) {
            true
        } else {
            commands.entity(*entity).despawn();
            false
        }
    });
}

fn stream(
    mut commands: Commands,
    mut world: ResMut<Stream>,
    camp: Option<Res<crate::gear::model::Camp>>,
    mut meshes: ResMut<Assets<Mesh>>,
    players: Query<(&Transform, Has<CameraTarget>), With<Player>>,
) {
    let seed = camp.map_or(DEFAULT_SEED, |c| c.seed);
    if world.seed != Some(seed) {
        world.seed = Some(seed);
        commands.insert_resource(game_physics::GroundCover::new(move |at| {
            land::ground(seed, at)
        }));
        world.focus.clear();
        for (_, e) in world.visible.drain() {
            commands.entity(e).despawn();
        }
        for (_, e) in world.physical.drain() {
            commands.entity(e).despawn();
        }
    }
    let centre = players
        .iter()
        .find(|(_, local)| *local)
        .map_or(IVec2::ZERO, |(t, _)| sector(t.translation.xz()));
    let mut focus = vec![centre];
    for (pose, _) in &players {
        let key = sector(pose.translation.xz());
        if !focus.contains(&key) {
            focus.push(key);
        }
    }
    // Collision follows every player, including guests beyond the host's horizon.
    // The local view alone needs detailed meshes.
    if world.focus != focus {
        let solids: HashSet<_> = focus.iter().flat_map(|&c| square(c, 1)).collect();
        retain(&mut world.physical, &solids, &mut commands);
        for key in solids {
            world.physical.entry(key).or_insert_with(|| {
                let g = chunk::Geometry::build(seed, key, true);
                commands
                    .spawn((
                        DespawnOnExit(Phase::Sandbox),
                        at(key),
                        game_physics::terrain_surface(g.points, g.faces),
                    ))
                    .id()
            });
        }
        let wanted: HashSet<_> = square(centre, 4).collect();
        retain(&mut world.visible, &wanted, &mut commands);
        let mut pending: Vec<_> = wanted
            .into_iter()
            .filter(|k| !world.visible.contains_key(k))
            .collect();
        pending.sort_by_key(|&k| std::cmp::Reverse((k - centre).length_squared()));
        world.queue = pending;
        world.focus = focus;
    }
    // Materialize the immediate neighbourhood first, then spread distant work over frames.
    let budget = if world.visible.is_empty() { 9 } else { 1 };
    for _ in 0..budget {
        let Some(key) = world.queue.pop() else { break };
        let chunk::Meshes { snow, ice, props } =
            chunk::Geometry::build(seed, key, false).meshes(seed, key);
        let surfaces = world.surfaces.clone();
        let id = commands
            .spawn((
                DespawnOnExit(Phase::Sandbox),
                at(key),
                Visibility::default(),
            ))
            .with_children(|chunk| {
                for (mesh, material) in [
                    (snow, surfaces.snow),
                    (ice, surfaces.ice),
                    (props, surfaces.props),
                ] {
                    if let Some(mesh) = mesh {
                        chunk.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material)));
                    }
                }
            })
            .id();
        world.visible.insert(key, id);
    }
}

#[test]
fn negative_coordinates_and_distant_guests() {
    assert_eq!(sector(Vec2::new(-0.1, -48.)), IVec2::NEG_ONE);
    let far = sector(Vec2::new(768., -340.));
    let physical: HashSet<_> = square(IVec2::ZERO, 1).chain(square(far, 1)).collect();
    assert_eq!(physical.len(), 18);
    assert_eq!(square(far, 4).count(), 81);
}

#[test]
fn drive_across_ice_and_stream_past_the_original_world() {
    use game_core::{GroundContact, MotionRequest, SteerPlayer};
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        game_physics::SimulationPlugin,
        game_physics::ControllerPlugin,
    ))
    .init_resource::<Stream>()
    .init_resource::<Assets<Mesh>>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ))
    .add_systems(PreUpdate, stream)
    .add_systems(
        Update,
        (|mut riders: Query<&mut MotionRequest>| {
            for mut ride in &mut riders {
                ride.displacement = Vec2::NEG_Y * 0.2;
            }
        })
        .in_set(SteerPlayer),
    );
    app.finish();
    app.cleanup();
    let player = app
        .world_mut()
        .spawn((
            Player,
            CameraTarget,
            Transform::from_xyz(72., land::ICE + 0.08, -84.),
        ))
        .id();
    for _ in 0..122 {
        app.update();
    }
    let world = app.world();
    let at = world.get::<Transform>(player).unwrap().translation;
    assert!(at.z < -105. && (at.y - land::ICE).abs() < 0.03, "{at:?}");
    assert!(world.get::<GroundContact>(player).unwrap().normal.is_some());
    let stream = world.resource::<Stream>();
    assert_eq!(stream.physical.len(), 9);
    assert_eq!(stream.visible.len(), 81);
    assert!(stream.physical.contains_key(&IVec2::new(1, -4)));
    assert!(!stream.physical.contains_key(&IVec2::new(1, -1)));
}

#[test]
fn machines_cross_forest_rocks_and_hills_without_sinking_or_flying_off() {
    use game_physics::{Vehicle, VehicleControl, VehicleState};
    const SECONDS: usize = 20;
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        game_physics::SimulationPlugin,
        game_physics::VehiclePlugin,
    ))
    .init_resource::<Stream>()
    .init_resource::<Assets<Mesh>>()
    .insert_resource(Time::<Fixed>::from_hz(60.))
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ))
    .add_systems(PreUpdate, stream);
    app.finish();
    app.cleanup();
    let model = Vehicle::load("../../config/snowmobile.ron").unwrap();
    let machines: Vec<_> = (0..8)
        .map(|i| {
            let turn = Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4);
            let at = turn * Vec3::NEG_Z * 6.;
            let y = land::height(DEFAULT_SEED, at.xz()) + 0.2;
            let pose = Transform::from_translation(at.with_y(y)).with_rotation(turn);
            app.world_mut().spawn((Player, model.clone(), pose)).id()
        })
        .collect();
    let (mut overturned, mut farthest, mut fastest) = ([0; 8], 0_f32, 0_f32);
    for frame in 0..SECONDS * 60 {
        // Weave like a driver who looks for a way through.
        let steer = (frame as f32 / 50.).sin() * 0.2;
        for (i, &id) in machines.iter().enumerate() {
            let speed = app.world().get::<VehicleState>(id).unwrap().speed;
            *app.world_mut().get_mut::<VehicleControl>(id).unwrap() = VehicleControl {
                throttle: 1.,
                steer: steer / (1. + (speed / 14.).powi(2)),
                lean: steer * 4.,
                ..default()
            };
            let pose = app.world().get::<Transform>(id).unwrap();
            let above = pose.translation.y - land::height(DEFAULT_SEED, pose.translation.xz());
            assert!((-1. ..12.).contains(&above), "{i} {frame} {above} {pose:?}");
            overturned[i] += usize::from(pose.up().y < 0.3);
            farthest = farthest.max(pose.translation.length());
            fastest = fastest.max(speed);
        }
        app.update();
    }
    println!(
        "overturned frames {overturned:?}, farthest {farthest:.0} m, fastest {fastest:.1} m/s"
    );
    assert!(overturned.iter().filter(|&&frames| frames > 0).count() <= 4);
    assert!(farthest > 150. && fastest < 45.);
}
