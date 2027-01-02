//! Runtime composition for the playable Winter Valley world.
mod chunk;
pub(crate) mod lakes;
mod land;
mod map;
pub(crate) use map::bearing;
mod progress;
mod routes;
mod save;
mod share;
pub(crate) mod sky;
mod snowfall;
mod surface;
mod trail;
pub(crate) mod village;
pub(crate) mod weather;

use bevy::prelude::*;
use game_camera::CameraTarget;
use game_core::{
    Player,
    grid::{ChunkGrid, square},
};
use game_world::Phase;
use land::SIDE;
pub(crate) use land::{DEFAULT_SEED, height};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
pub(crate) use {sky::SKY_SHADER, wildlife::REINDEER};

pub struct WildsPlugin;
impl Plugin for WildsPlugin {
    fn build(&self, app: &mut App) {
        wildlife::install(app);
        pursuit::install(app);
        sky::install(app);
        snowfall::install(app);
        village::smoke::install(app);
        app.init_resource::<View>();
        app.add_systems(
            OnEnter(Phase::Sandbox),
            (begin, share::begin, weather::begin, progress::spawn),
        )
        .add_systems(PreUpdate, stream.run_if(in_state(Phase::Sandbox)))
        .add_systems(
            FixedUpdate,
            trail::mark
                .after(game_physics::DriveVehicles)
                .run_if(in_state(Phase::Sandbox)),
        )
        .add_systems(
            Update,
            (
                map::update,
                progress::draw,
                weather::advance.before(share::exchange),
                share::exchange,
                carve.after(share::exchange),
                village::greet,
                village::light_up,
                (village::gather, village::live).chain(),
            )
                .run_if(in_state(Phase::Sandbox)),
        )
        .add_systems(
            Last,
            (save::regularly, save::finish.run_if(on_message::<AppExit>))
                .chain()
                .run_if(in_state(Phase::Sandbox)),
        )
        .add_systems(
            OnExit(Phase::Sandbox),
            (save::finish, end, weather::end).chain(),
        );
    }
}

#[derive(Resource, Default)]
struct Stream {
    surfaces: surface::Surfaces,
    seed: Option<u32>,
    routes: Arc<routes::Routes>,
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
    commands.remove_resource::<trail::Trails>();
    commands.remove_resource::<save::Archive>();
    commands.remove_resource::<share::Exchange>();
    commands.remove_resource::<map::Atlas>();
}

/// Chunks drawn in each direction around the player. Fog hides the border.
#[derive(Resource)]
pub(crate) struct View(pub(crate) i32);

impl Default for View {
    fn default() -> Self {
        Self(4)
    }
}

const GRID: ChunkGrid = ChunkGrid::new(SIDE);

fn sector(pos: Vec2) -> IVec2 {
    GRID.sector(pos)
}

fn at(key: IVec2) -> Transform {
    GRID.origin(key)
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
    state: Option<Res<crate::gear::world::WorldState>>,
    (trails, file): (
        Option<Res<trail::Trails>>,
        Option<Res<crate::gear::WorldFile>>,
    ),
    mut meshes: ResMut<Assets<Mesh>>,
    players: Query<(&Transform, Has<CameraTarget>), With<Player>>,
    view: Res<View>,
) {
    let mut trails = trails.map(|trails| trails.clone());
    let seed = state.map_or(DEFAULT_SEED, |c| c.seed);
    if world.seed != Some(seed) {
        world.seed = Some(seed);
        world.routes = Arc::new(routes::Routes::new(seed));
        let routes = Arc::clone(&world.routes);
        let fresh = trail::Trails::new(seed);
        if let Some(file) = file {
            commands.insert_resource(save::Archive::open(&file, &fresh));
        }
        trails = Some(fresh.clone());
        commands.insert_resource(fresh.clone());
        commands.insert_resource(game_physics::GroundCover::new(move |at| {
            let mut ground = land::ground(seed, at);
            if ground.loose > 0. {
                ground.loose *= routes::snow_scale(routes.packed_snow(at.xz()));
                ground.rut = fresh.read().packed(at.xz());
            }
            ground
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
        let routes = Arc::clone(&world.routes);
        for key in solids {
            world.physical.entry(key).or_insert_with(|| {
                let g = chunk::Geometry::build(seed, key, true, routes.chunk(key));
                commands
                    .spawn((
                        DespawnOnExit(Phase::Sandbox),
                        at(key),
                        game_physics::terrain_surface(g.points, g.faces),
                    ))
                    .id()
            });
        }
        let wanted: HashSet<_> = square(centre, view.0).collect();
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
        let route = world.routes.chunk(key);
        let chunk::Meshes {
            snow,
            ice,
            props,
            mut land,
        } = chunk::Geometry::build(seed, key, false, route).meshes(seed, key, route);
        let surfaces = world.surfaces.clone();
        let id = commands
            .spawn((
                DespawnOnExit(Phase::Sandbox),
                at(key),
                Visibility::default(),
            ))
            .id();
        let [snow, ..] = [
            (snow, surfaces.snow),
            (ice, surfaces.ice),
            (props, surfaces.props),
        ]
        .map(|(mesh, material)| {
            let mesh = Mesh3d(meshes.add(mesh?));
            let part = (ChildOf(id), mesh, MeshMaterial3d(material));
            Some(commands.spawn(part).id())
        });
        village::furnish(&mut commands, &mut meshes, &world.surfaces, id, seed, key);
        land.snow = snow;
        // A chunk that was driven on earlier shows its tracks again.
        land.stale = trails.as_ref().is_some_and(|trails| {
            let field = trails.read();
            chunk::Land::quads(key).any(|quad| field.touched(quad))
        });
        commands.entity(id).insert(land);
        world.visible.insert(key, id);
    }
}

/// Driven snow within this many metres of the player is drawn in full detail.
const NEAR: f32 = 30.;

/// Redraw the snow that machines have pressed down.
fn carve(
    mut commands: Commands,
    world: Res<Stream>,
    trails: Option<Res<trail::Trails>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lands: Query<(Entity, &mut chunk::Land)>,
    players: Query<&Transform, With<CameraTarget>>,
    mut seen: Local<IVec2>,
) {
    let Some(trails) = trails else { return };
    let changed = trails.write().take_changed();
    let eye = players
        .iter()
        .next()
        .map_or(Vec2::ZERO, |p| p.translation.xz());
    let quad_size = land::STEP as f32;
    let here = (eye / quad_size).floor().as_ivec2();
    let moved = std::mem::replace(&mut *seen, here) != here;
    let field = trails.read();
    for &quad in &changed {
        let Some(&id) = world.visible.get(&chunk::Land::chunk_of(quad)) else {
            continue;
        };
        let Ok((_, mut land)) = lands.get_mut(id) else {
            continue;
        };
        if let Some(&near) = land.near.get(&quad).filter(|_| field.touched(quad)) {
            let mesh = Mesh3d(meshes.add(land.quad(quad, &field)));
            commands.entity(near).insert(mesh);
        } else {
            land.stale = true;
        }
    }
    let mut far_budget = 1;
    let around = sector(eye);
    for (&key, &id) in &world.visible {
        let Ok((_, mut land)) = lands.get_mut(id) else {
            continue;
        };
        let close = (key - around).abs().max_element() <= 1;
        let mut redraw = false;
        if land.stale || (moved && (close || !land.near.is_empty())) {
            for quad in chunk::Land::quads(key) {
                let distance = ((quad.as_vec2() + 0.5) * quad_size).distance(eye);
                let old = land.near.get(&quad).copied();
                // Some slack keeps quads at the limit from switching back and forth.
                let limit = NEAR + if old.is_some() { 6. } else { 0. };
                let near = distance < limit && field.touched(quad);
                match old {
                    None if near => {
                        let part = commands
                            .spawn((
                                ChildOf(id),
                                Mesh3d(meshes.add(land.quad(quad, &field))),
                                MeshMaterial3d(world.surfaces.snow.clone()),
                            ))
                            .id();
                        land.near.insert(quad, part);
                        redraw = true;
                    }
                    Some(part) if !near => {
                        commands.entity(part).despawn();
                        land.near.remove(&quad);
                        redraw = true;
                    }
                    _ => {}
                }
            }
        }
        // Distant tracks can wait for their turn.
        if !redraw && land.stale && far_budget > 0 {
            far_budget -= 1;
            redraw = true;
        }
        if redraw {
            land.stale = false;
            let mesh = land.mesh(&field, |quad| {
                field.touched(quad).then(|| {
                    if land.near.contains_key(&quad) {
                        chunk::Detail::Near
                    } else {
                        chunk::Detail::Far
                    }
                })
            });
            if let Some(snow) = land.snow {
                commands.entity(snow).insert(Mesh3d(meshes.add(mesh)));
            }
        }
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
    .init_resource::<View>()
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

/// Places with deep, fairly level snow and about 24 m of room ahead.
#[cfg(test)]
pub(crate) fn deep_starts() -> impl Iterator<Item = Vec3> {
    let seed = DEFAULT_SEED;
    let deep = move |p: Vec2| {
        let h = land::height(seed, p);
        h > land::ICE + 1. && land::loose_snow(seed, p, h) > 0.5
    };
    let level = move |p: Vec2| {
        (land::height(seed, p) - land::height(seed, p - Vec2::Y * 24.)).abs() < 1.5
            && !square(IVec2::ZERO, 5).any(|c| {
                land::feature(seed, (p / 6.).floor().as_ivec2() + c)
                    .is_some_and(|f| (f.point.x - p.x).abs() < 3.)
            })
    };
    square(IVec2::ZERO, 60)
        .map(|c| c.as_vec2() * 7.)
        .filter(move |&p| (0..5).all(|i| deep(p - Vec2::Y * i as f32 * 6.)) && level(p))
        .map(move |p| p.extend(land::height(seed, p) + 0.1).xzy())
}

/// Every pressed quad in a running game, in a stable order.
#[cfg(test)]
pub(crate) fn pressed_snow(app: &App) -> Vec<([i32; 2], Vec<i8>)> {
    let Some(trails) = app.world().get_resource::<trail::Trails>() else {
        return vec![];
    };
    let field = trails.read();
    let mut quads: Vec<_> = field
        .pressed()
        .into_iter()
        .map(|quad| (quad.to_array(), field.cells(quad).unwrap().to_vec()))
        .collect();
    quads.sort();
    quads
}

/// The detailed meshes lie as deep as the rut that a machine would feel there.
#[cfg(test)]
fn drawn_snow_matches_the_physics(app: &mut App, machine: Vec2) {
    let positions = |mesh: &Mesh| {
        let values = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        values.as_float3().unwrap().to_vec()
    };
    let untouched = trail::Field::new(DEFAULT_SEED);
    let mut lands = app.world_mut().query::<&chunk::Land>();
    let world = app.world();
    let cover = world.resource::<game_physics::GroundCover>();
    let meshes = world.resource::<Assets<Mesh>>();
    let (mut compared, mut worst) = (0, 0_f32);
    for land in lands.iter(world) {
        let origin = (land.key * land::SIDE).as_vec2();
        for (&quad, &id) in &land.near {
            let drawn = positions(meshes.get(world.get::<Mesh3d>(id).unwrap()).unwrap());
            let before = positions(&land.quad(quad, &untouched));
            assert_eq!(drawn.len(), before.len());
            for (drawn, before) in drawn.into_iter().zip(before) {
                let at = origin + Vec3::from(before).xz();
                let rut = cover.at(Vec3::from(before).with_x(at.x).with_z(at.y)).rut;
                // The machine feels the track below it only after leaving it.
                if rut > 0.02 && at.distance(machine) > 4. {
                    compared += 1;
                    worst = worst.max((before[1] - drawn[1] - rut).abs());
                }
            }
        }
    }
    println!("{compared} points, at most {:.1} mm apart", worst * 1000.);
    assert!(compared > 200 && worst < 0.01, "{compared} {worst}");
}

#[test]
fn a_machine_leaves_a_rut_that_is_seen_and_felt() {
    use game_physics::{GroundCover, Vehicle, VehicleControl, VehicleState};
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::state::app::StatesPlugin,
        TransformPlugin,
        game_physics::SimulationPlugin,
        game_physics::VehiclePlugin,
        WildsPlugin,
    ))
    .insert_state(Phase::Sandbox)
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<Assets<Mesh>>()
    .init_resource::<Assets<Image>>()
    .init_resource::<Assets<StandardMaterial>>()
    .insert_resource(Time::<Fixed>::from_hz(60.))
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    app.finish();
    app.cleanup();
    let seed = DEFAULT_SEED;
    let pose = Transform::from_translation(deep_starts().next().expect("deep snow"));
    let start = pose.translation.xz();
    let machine = app
        .world_mut()
        .spawn((
            Player,
            CameraTarget,
            game_player::Snowmobile::default(),
            Vehicle::load("../../config/snowmobile.ron").unwrap(),
            pose,
        ))
        .id();
    let drive = |app: &mut App, frames| {
        for _ in 0..frames {
            app.world_mut()
                .get_mut::<VehicleControl>(machine)
                .unwrap()
                .throttle = 1.;
            app.update();
        }
        let speed = app.world().get::<VehicleState>(machine).unwrap().speed;
        (speed, *app.world().get::<Transform>(machine).unwrap())
    };
    let (fresh, end) = drive(&mut app, 180);
    let track = end.translation.xz().lerp(start, 0.5);
    let left = end.rotation * Vec3::NEG_X * 0.22;
    let felt = |app: &App, at: Vec2| {
        let at = at + left.xz();
        app.world()
            .resource::<GroundCover>()
            .at(at.extend(land::height(seed, at)).xzy())
            .rut
    };
    println!("fresh {fresh:.1} m/s, rut {:.2} m", felt(&app, track));
    assert!(felt(&app, track) > 0.08);
    // The snow under the machine itself still counts as fresh.
    assert_eq!(felt(&app, end.translation.xz()), 0.);
    let count = app
        .world_mut()
        .query::<&chunk::Land>()
        .iter(app.world())
        .map(|land| land.near.len())
        .sum::<usize>();
    assert!(count > 4, "{count} detailed quads");
    drawn_snow_matches_the_physics(&mut app, end.translation.xz());
    // A second run in the same track is faster.
    *app.world_mut().get_mut::<Transform>(machine).unwrap() = pose;
    *app.world_mut().get_mut::<VehicleState>(machine).unwrap() = default();
    let (again, _) = drive(&mut app, 180);
    println!("again {again:.1} m/s");
    assert!(again > fresh + 1.);
    // Far from the track its detailed quads are gone, and back again they return.
    for (x, expected) in [(400., false), (0., true)] {
        app.world_mut()
            .get_mut::<Transform>(machine)
            .unwrap()
            .translation = pose.translation + Vec3::X * x;
        for _ in 0..90 {
            app.update();
        }
        let near = app
            .world_mut()
            .query::<&chunk::Land>()
            .iter(app.world())
            .any(|land| land.near.contains_key(&(track / 3.).floor().as_ivec2()));
        assert_eq!(near, expected);
    }
    weather::accept(app.world_mut(), &[weather::Kind::Blizzard as u8]);
    app.update();
    assert_eq!(felt(&app, track), 0.);
    assert!(pressed_snow(&app).is_empty());
    assert!(
        app.world_mut()
            .query::<&chunk::Land>()
            .iter(app.world())
            .all(|land| land.near.is_empty())
    );
    *app.world_mut().get_mut::<Transform>(machine).unwrap() = pose;
    *app.world_mut().get_mut::<VehicleState>(machine).unwrap() = default();
    let (_, storm_end) = drive(&mut app, 120);
    assert!(start.distance(storm_end.translation.xz()) > 10.);
    assert!(pressed_snow(&app).is_empty());

    weather::accept(app.world_mut(), &[weather::Kind::Clear as u8]);
    drive(&mut app, 60);
    assert!(!pressed_snow(&app).is_empty());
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
    .init_resource::<View>()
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
    let mut knocks = 0;
    for frame in 0..SECONDS * 60 {
        // Weave like a driver who looks for a way through.
        let steer = (frame as f32 / 50.).sin() * 0.2;
        for (i, &id) in machines.iter().enumerate() {
            let state = app.world().get::<VehicleState>(id).unwrap();
            let speed = state.speed;
            knocks += usize::from(state.knock > 2.5);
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
    // Trees and rocks damage a machine. Bumps and jumps on the way do not.
    assert!((1..40).contains(&knocks), "{knocks}");
}

mod wildlife;

mod pursuit;
