//! Two complete headless games on a real local connection.
use super::*;
use crate::gear::{places::LOCKER, world::WorldState};
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use game_app::actors::SessionPlayer;
use game_core::{ExternalMotion, MainCamera, Player};
use game_player::{RemotePlayer, Snowmobile};
use std::{
    thread,
    time::{Duration, Instant},
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, TransformPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .insert_resource(game_world::Area::wilderness())
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<RideActions>()
        .insert_resource(crate::gear::items::Catalog::load("../../content/items.ron").unwrap())
        .add_plugins((crate::wilds::WildsPlugin, crate::gear::GearPlugin))
        .add_plugins((
            game_world::WorldPlugin,
            game_app::actors::SandboxPlayerPlugin,
            game_player::PlayerPlugin::load("../../config/movement.ron").unwrap(),
            game_camera::OrbitPlugin::load("../../config/camera.ron").unwrap(),
            game_physics::SimulationPlugin,
            game_physics::ControllerPlugin,
            game_app::RidingPlugin::load("../../config/snowmobile.ron").unwrap(),
            MenuPlugin,
        ));
    app.world_mut().spawn((MainCamera, Transform::default()));
    app.finish();
    app.cleanup();
    app.update();
    app.world_mut().resource_mut::<Selection>().connectivity = Connectivity::DirectOnly;
    app
}
fn tap(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
}
/// Answer the question that Esc asks.
fn leave(app: &mut App) {
    tap(app, KeyCode::Escape);
    assert_eq!(
        *app.world().resource::<State<Phase>>().get(),
        Phase::Sandbox
    );
    tap(app, KeyCode::ArrowDown);
    tap(app, KeyCode::Enter);
}
fn poses(app: &mut App) -> Vec<(u64, Vec3, bool, bool)> {
    let world = app.world_mut();
    let mut players: Vec<_> = world
        .query::<(
            &SessionPlayer,
            &Transform,
            Has<RemotePlayer>,
            Has<ExternalMotion>,
        )>()
        .iter(world)
        .map(|(id, pose, remote, replica)| (id.0, pose.translation, remote, replica))
        .collect();
    players.sort_by_key(|p| p.0);
    players
}
fn tick(host: &mut App, guest: &mut App) {
    host.update();
    guest.update();
    thread::sleep(Duration::from_millis(12));
}
#[track_caller]
fn until(host: &mut App, guest: &mut App, mut condition: impl FnMut(&mut App, &mut App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition(host, guest) {
        assert!(
            Instant::now() < deadline,
            "host/guest gameplay transition timed out: {:?} {:?}",
            (machines(host), poses(host)),
            (machines(guest), poses(guest))
        );
        tick(host, guest);
    }
}

/// Host and join through the real menus. Returns both games in the world.
fn connect() -> (App, App) {
    connect_pair(app(), app())
}
fn connect_pair(mut host: App, mut guest: App) -> (App, App) {
    tap(&mut host, KeyCode::ArrowDown);
    tap(&mut host, KeyCode::Enter);
    until(&mut host, &mut guest, |h, _| {
        h.world()
            .resource::<Selection>()
            .session
            .as_ref()
            .unwrap()
            .invite_code()
            .is_ok()
    });
    let code = host
        .world()
        .resource::<Selection>()
        .session
        .as_ref()
        .unwrap()
        .invite_code()
        .unwrap();
    {
        let mut menu = guest.world_mut().resource_mut::<Selection>();
        menu.show(Screen::Join);
        menu.join_code(&code);
    }
    until(&mut host, &mut guest, |h, g| {
        h.world()
            .resource::<Selection>()
            .session
            .as_ref()
            .unwrap()
            .lobby()
            .players
            .len()
            == 2
            && g.world()
                .resource::<Selection>()
                .session
                .as_ref()
                .unwrap()
                .lobby()
                .players
                .len()
                == 2
    });
    tap(&mut host, KeyCode::ArrowDown);
    tap(&mut host, KeyCode::Enter);
    until(&mut host, &mut guest, |h, g| {
        poses(h).len() == 2 && poses(g).len() == 2
    });
    (host, guest)
}

#[test]
fn wardrobe_swaps_reach_the_host_guest_and_late_joiners() {
    use game_app::{
        actors::NetworkPlay,
        avatar::{Boots, Gloves, Headwear, Jacket, Outfit, Pants, RemoteOutfit},
    };
    use game_network::HOST_ID;

    fn remote_outfit(app: &mut App, player: u64) -> Option<Outfit> {
        let world = app.world_mut();
        world
            .query_filtered::<(&SessionPlayer, &RemoteOutfit), With<RemotePlayer>>()
            .iter(world)
            .find_map(|(id, outfit)| (id.0 == player).then_some(outfit.0))
    }

    let (mut host, mut guest) = connect();
    let guest_id = guest.world().resource::<NetworkPlay>().local_id;
    let host_outfit = Outfit {
        jacket: Jacket::Fjord,
        headwear: Headwear::Helmet,
        pants: Pants::Moss,
        ..default()
    };
    let guest_outfit = Outfit {
        jacket: Jacket::Ember,
        headwear: Headwear::Beanie,
        gloves: Gloves::Ochre,
        ..default()
    };
    host.insert_resource(host_outfit);
    guest.insert_resource(guest_outfit);
    until(&mut host, &mut guest, |host, guest| {
        remote_outfit(host, guest_id) == Some(guest_outfit)
            && remote_outfit(guest, HOST_ID) == Some(host_outfit)
    });

    let guest_outfit = Outfit {
        jacket: Jacket::Fjord,
        boots: Boots::Ivory,
        headwear: Headwear::Trapper,
        ..guest_outfit
    };
    guest.insert_resource(guest_outfit);
    until(&mut host, &mut guest, |host, _| {
        remote_outfit(host, guest_id) == Some(guest_outfit)
    });

    let code = host
        .world()
        .resource::<Selection>()
        .session
        .as_ref()
        .unwrap()
        .invite_code()
        .unwrap();
    let mut late = app();
    {
        let mut menu = late.world_mut().resource_mut::<Selection>();
        menu.show(Screen::Join);
        menu.join_code(&code);
    }
    until(&mut host, &mut late, |_, late| {
        guest.update();
        remote_outfit(late, HOST_ID) == Some(host_outfit)
            && remote_outfit(late, guest_id) == Some(guest_outfit)
    });
    assert_eq!(*host.world().resource::<Outfit>(), host_outfit);
    assert_eq!(*guest.world().resource::<Outfit>(), guest_outfit);
}

#[cfg(feature = "debug-tools")]
#[test]
fn time_changes_reach_the_host_existing_guests_and_late_guests() {
    use crate::{multiplayer::TIME_SET, wilds::sky};
    use bevy::time::Virtual;

    let (mut host, mut guest) = connect();
    assert!(sky::request_hour(host.world_mut(), 15).unwrap());
    let near = |app: &App, seconds| {
        sky::elapsed(app.world()).abs_diff(Duration::from_secs(seconds))
            < Duration::from_millis(500)
    };
    until(&mut host, &mut guest, |h, g| near(h, 1350) && near(g, 1350));

    let session = guest
        .world()
        .resource::<Selection>()
        .session
        .as_ref()
        .unwrap();
    assert!(session.send_command(vec![TIME_SET, 24]));
    assert!(session.send_command(vec![TIME_SET, 1, 2]));
    for _ in 0..10 {
        tick(&mut host, &mut guest);
    }
    assert!(near(&host, 1350));

    guest.world_mut().resource_mut::<Time<Virtual>>().pause();
    let before = sky::elapsed(guest.world());
    tick(&mut host, &mut guest);
    assert!(sky::elapsed(guest.world()) > before);
    assert!(!sky::request_hour(guest.world_mut(), 0).unwrap());
    until(&mut host, &mut guest, |h, g| near(h, 2250) && near(g, 2250));

    let code = host
        .world()
        .resource::<Selection>()
        .session
        .as_ref()
        .unwrap()
        .invite_code()
        .unwrap();
    let mut late = app();
    {
        let mut menu = late.world_mut().resource_mut::<Selection>();
        menu.show(Screen::Join);
        menu.join_code(&code);
    }
    until(&mut host, &mut late, |h, late| {
        guest.update();
        late.world().resource::<State<Phase>>().get() == &Phase::Sandbox
            && sky::elapsed(h.world()).abs_diff(sky::elapsed(late.world()))
                < Duration::from_millis(150)
            && sky::elapsed(h.world()).abs_diff(sky::elapsed(guest.world()))
                < Duration::from_millis(150)
    });
}

#[cfg(feature = "debug-tools")]
#[test]
fn weather_reaches_existing_and_late_guests() {
    use crate::{
        multiplayer::WEATHER_SET,
        wilds::weather::{self, Kind},
    };

    let (mut host, mut guest) = connect();
    assert_eq!(weather::current(host.world()), (Kind::Clear, Vec4::X));
    assert_eq!(weather::current(guest.world()), (Kind::Clear, Vec4::X));
    assert!(weather::request(host.world_mut(), Kind::Foggy).unwrap());
    until(&mut host, &mut guest, |h, g| {
        weather::current(h.world()).0 == Kind::Foggy && weather::current(g.world()).0 == Kind::Foggy
    });

    let session = guest
        .world()
        .resource::<Selection>()
        .session
        .as_ref()
        .unwrap();
    assert!(session.send_command(vec![WEATHER_SET, 255]));
    assert!(session.send_command(vec![WEATHER_SET, Kind::Clear as u8, 0]));
    for _ in 0..10 {
        tick(&mut host, &mut guest);
    }
    assert_eq!(weather::current(host.world()).0, Kind::Foggy);

    guest
        .world_mut()
        .resource_mut::<Time<bevy::time::Virtual>>()
        .pause();
    assert!(!weather::request(guest.world_mut(), Kind::Blizzard).unwrap());
    assert_eq!(weather::current(guest.world()).0, Kind::Foggy);
    until(&mut host, &mut guest, |h, g| {
        let (host_kind, host_weights) = weather::current(h.world());
        let (guest_kind, guest_weights) = weather::current(g.world());
        host_kind == Kind::Blizzard
            && guest_kind == host_kind
            && guest_weights.z > 0.
            && guest_weights.abs_diff_eq(host_weights, 0.04)
    });
    guest
        .world_mut()
        .resource_mut::<Time<bevy::time::Virtual>>()
        .unpause();

    let code = host
        .world()
        .resource::<Selection>()
        .session
        .as_ref()
        .unwrap()
        .invite_code()
        .unwrap();
    let mut late = app();
    {
        let mut menu = late.world_mut().resource_mut::<Selection>();
        menu.show(Screen::Join);
        menu.join_code(&code);
    }
    until(&mut host, &mut late, |h, late| {
        guest.update();
        if late.world().resource::<State<Phase>>().get() != &Phase::Sandbox {
            return false;
        }
        let (host_kind, host_weights) = weather::current(h.world());
        let (late_kind, late_weights) = weather::current(late.world());
        late_kind == host_kind && late_weights.abs_diff_eq(host_weights, 0.04)
    });
}

/// Every machine as its position and the session ID of its driver, in a stable order.
fn machines(app: &mut App) -> Vec<(Vec3, Option<u64>)> {
    let world = app.world_mut();
    let players: Vec<_> = world
        .query::<(Entity, &SessionPlayer)>()
        .iter(world)
        .map(|(entity, id)| (entity, id.0))
        .collect();
    let mut machines: Vec<_> = world
        .query::<(&crate::multiplayer::SessionVehicle, &Snowmobile, &Transform)>()
        .iter(world)
        .map(|(vehicle, sled, pose)| {
            let driver = players
                .iter()
                .find(|(entity, _)| sled.rider == Some(*entity));
            (vehicle.id, pose.translation, driver.map(|(_, id)| *id))
        })
        .collect();
    machines.sort_by_key(|machine| machine.0);
    machines
        .into_iter()
        .map(|(_, at, driver)| (at, driver))
        .collect()
}
fn press_ride(app: &mut App) {
    app.world_mut().resource_mut::<RideActions>().toggle_ride = true;
    app.update();
    app.world_mut().resource_mut::<RideActions>().toggle_ride = false;
}
fn move_player(app: &mut App, id: u64, to: Vec3) {
    let world = app.world_mut();
    let mut actors = world.query::<(&SessionPlayer, &mut Transform)>();
    for (player, mut pose) in actors.iter_mut(world) {
        if player.0 == id {
            pose.translation = to;
        }
    }
}
fn agree(host: &mut App, guest: &mut App) -> bool {
    let (host, guest) = (machines(host), machines(guest));
    host.len() == guest.len()
        && host
            .iter()
            .zip(&guest)
            .all(|(h, g)| h.1 == g.1 && h.0.distance(g.0) < 0.02)
}

#[test]
fn multiplayer_walkers_share_authoritative_world_and_keep_independent_cameras() {
    let (mut host, mut guest) = connect();
    until(&mut host, &mut guest, |_, g| !poses(g)[1].3);
    tick(&mut host, &mut guest);
    for (app, authoritative) in [(&mut host, true), (&mut guest, false)] {
        let world = app.world_mut();
        let local_id = world.resource::<NetworkPlay>().local_id;
        let mut actors = world.query::<(
            &SessionPlayer,
            Has<game_core::MotionRequest>,
            Has<game_camera::CameraTarget>,
        )>();
        for (session, has_controller, camera_target) in actors.iter(world) {
            // A guest simulates itself while it rides its own machine.
            assert_eq!(has_controller, authoritative || session.0 == local_id);
            assert_eq!(camera_target, session.0 == local_id);
        }
    }
    press_ride(&mut host);
    press_ride(&mut guest);
    until(&mut host, &mut guest, |h, g| {
        [h, g]
            .iter_mut()
            .all(|app| machines(app).iter().all(|m| m.1.is_none()))
    });
    for _ in 0..20 {
        tick(&mut host, &mut guest);
    }
    let initial = poses(&mut host);
    assert!(!initial[0].2 && !initial[0].3 && initial[1].2 && !initial[1].3);
    let guest_initial = poses(&mut guest);
    assert!(guest_initial[0].2 && guest_initial[0].3 && !guest_initial[1].2 && guest_initial[1].3);
    host.world_mut().resource_mut::<Actions>().movement = Vec2::NEG_Y;
    guest.world_mut().resource_mut::<Actions>().movement = Vec2::X;
    for _ in 0..90 {
        tick(&mut host, &mut guest);
    }
    *host.world_mut().resource_mut::<Actions>() = default();
    *guest.world_mut().resource_mut::<Actions>() = default();
    for _ in 0..40 {
        tick(&mut host, &mut guest);
    }

    let host_poses = poses(&mut host);
    let guest_poses = poses(&mut guest);
    assert!(
        host_poses[0].1.distance(initial[0].1) > 2.,
        "{host_poses:?}"
    );
    assert!(
        host_poses[1].1.distance(initial[1].1) > 2.,
        "{host_poses:?}"
    );
    let host_move = (host_poses[0].1 - initial[0].1).xz().normalize();
    let guest_move = (host_poses[1].1 - initial[1].1).xz().normalize();
    assert!(
        host_move.dot(guest_move).abs() < 0.4,
        "{host_move:?} {guest_move:?}"
    );
    for (h, g) in host_poses.iter().zip(&guest_poses) {
        assert!(h.1.distance(g.1) < 0.15, "{h:?} != {g:?}");
    }
    for (app, local) in [(&mut host, host_poses[0].1), (&mut guest, guest_poses[1].1)] {
        let world = app.world_mut();
        let camera = world
            .query_filtered::<&Transform, With<MainCamera>>()
            .single(world)
            .unwrap();
        assert!(camera.translation.distance(local + Vec3::Y * 1.8) < 9.);
        assert!(
            camera
                .forward()
                .dot((local + Vec3::Y * 1.8 - camera.translation).normalize())
                > 0.98
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<Snowmobile>>()
                .iter(world)
                .count(),
            2
        );
    }
    let guest_id = guest.world().resource::<NetworkPlay>().local_id;
    {
        let w = host.world_mut();
        let mut actors = w.query::<(&SessionPlayer, &mut Transform)>();
        for (player, mut pose) in actors.iter_mut(w) {
            if player.0 == guest_id {
                pose.translation = LOCKER + Vec3::Z;
            }
        }
    }
    until(&mut host, &mut guest, |_, g| {
        poses(g)[1].1.distance(LOCKER) < 1.5
    });
    tap(&mut guest, KeyCode::KeyF);
    tap(&mut guest, KeyCode::Enter);
    tap(&mut guest, KeyCode::KeyI);
    until(&mut host, &mut guest, |h, g| {
        [h, g].iter().all(|app| {
            let camp = app.world().resource::<WorldState>();
            camp.members
                .get(&guest_id)
                .is_some_and(|m| m.pack.0.get(&2).is_some_and(|item| item.kind == 2))
                && !camp.chest.0.contains_key(&2)
        })
    });
    leave(&mut guest);
    until(&mut host, &mut guest, |h, _| poses(h).len() == 1);
    assert!(guest.world().get_resource::<NetworkPlay>().is_none());
    assert_eq!(
        guest
            .world_mut()
            .query::<&Mesh3d>()
            .iter(guest.world())
            .count(),
        0
    );
    let world = guest.world_mut();
    assert_eq!(
        world
            .query_filtered::<Entity, With<Player>>()
            .iter(world)
            .count(),
        0
    );
    leave(&mut host);
    assert!(host.world().resource::<Selection>().session.is_none());
}

#[test]
fn each_driver_simulates_its_own_machine_across_a_slow_connection() {
    let (mut host, mut guest) = connect();
    for app in [&mut host, &mut guest] {
        let session = &app.world().resource::<Selection>().session;
        session
            .as_ref()
            .unwrap()
            .set_receive_delay(Duration::from_millis(80));
    }
    let id = guest.world().resource::<NetworkPlay>().local_id;
    // Index 0 is the machine the host started on and 1 the guest's. IDs have no fixed order.
    let swap = std::cell::Cell::new(false);
    let machines = |app: &mut App| {
        let mut list = machines(app);
        if swap.get() {
            list.reverse();
        }
        list
    };
    until(&mut host, &mut guest, |h, g| {
        [h, g]
            .iter_mut()
            .all(|app| machines(app).iter().filter(|m| m.1.is_some()).count() == 2)
            && !poses(g)[1].3
    });
    swap.set(machines(&mut host)[0].1 != Some(1));

    // The guest's machine answers at once, before the host can know about it.
    let start = machines(&mut guest)[1].0;
    guest.world_mut().resource_mut::<Actions>().drive = 1.;
    for _ in 0..7 {
        tick(&mut host, &mut guest);
    }
    let near = machines(&mut guest)[1].0.distance(start);
    let far = machines(&mut host)[1].0.distance(start);
    assert!(near > 0.02 && far < near / 2., "{near} {far}");
    host.world_mut().resource_mut::<Actions>().drive = 0.5;
    for _ in 0..90 {
        tick(&mut host, &mut guest);
    }
    for app in [&mut host, &mut guest] {
        *app.world_mut().resource_mut::<Actions>() = default();
        app.world_mut().resource_mut::<RideActions>().brake = true;
    }
    for _ in 0..30 {
        tick(&mut host, &mut guest);
    }
    until(&mut host, &mut guest, agree);
    let at = machines(&mut host);
    assert!(
        at[1].0.distance(start) > 5. && at[0].0.length() > 1.5,
        "{at:?}"
    );
    // The avatar sits on its machine in both games.
    for app in [&mut host, &mut guest] {
        for (pose, machine) in poses(app).iter().zip(machines(app)) {
            assert!(pose.1.distance(machine.0) < 0.001);
        }
    }

    // The host refuses an impossible jump and the guest continues from the accepted place.
    let world = guest.world_mut();
    let mut driven =
        world.query_filtered::<(&Snowmobile, &mut Transform), Without<ExternalMotion>>();
    driven.single_mut(world).unwrap().1.translation.x += 900.;
    for _ in 0..3 {
        tick(&mut host, &mut guest);
    }
    assert!(machines(&mut guest)[1].0.distance(at[1].0) > 800.);
    until(&mut host, &mut guest, |h, g| {
        agree(h, g) && machines(g)[1].0.distance(at[1].0) < 1.
    });
    assert!(machines(&mut host)[1].0.distance(at[1].0) < 1.);

    // Step off while rolling. The machine stays where the guest left it.
    guest.world_mut().resource_mut::<RideActions>().brake = false;
    guest.world_mut().resource_mut::<Actions>().drive = 1.;
    for _ in 0..40 {
        tick(&mut host, &mut guest);
    }
    let left = machines(&mut guest)[1].0;
    press_ride(&mut guest);
    *guest.world_mut().resource_mut::<Actions>() = default();
    until(&mut host, &mut guest, |h, g| {
        agree(h, g) && machines(g)[1].1.is_none() && poses(g)[1].3
    });
    // It was still rolling when the key was pressed.
    assert!(machines(&mut host)[1].0.distance(left) < 0.3);
    let left = machines(&mut host)[1].0;
    until(&mut host, &mut guest, |_, g| {
        (0.9..1.4).contains(&poses(g)[1].1.xz().distance(left.xz()))
    });

    // Both reach for the same machine in the same moment. Exactly one gets it.
    press_ride(&mut host);
    for player in [1, id] {
        move_player(&mut host, player, left + Vec3::X * 0.8);
    }
    until(&mut host, &mut guest, |h, g| {
        agree(h, g) && poses(g).iter().all(|p| p.1.distance(left) < 1.2)
    });
    press_ride(&mut guest);
    for _ in 0..12 {
        tick(&mut host, &mut guest);
    }
    press_ride(&mut host);
    for _ in 0..40 {
        tick(&mut host, &mut guest);
    }
    until(&mut host, &mut guest, agree);
    let driver = machines(&mut host)[1].1;
    assert!(driver.is_some());
    assert_eq!(machines(&mut host)[0].1, None);

    // Hand the machine to the guest, who then leaves the game at full speed.
    if driver == Some(1) {
        press_ride(&mut host);
        until(&mut host, &mut guest, |h, g| {
            agree(h, g) && machines(g)[1].1.is_none()
        });
        press_ride(&mut guest);
    }
    until(&mut host, &mut guest, |h, g| {
        machines(h)[1].1 == Some(id) && !poses(g)[1].3
    });
    guest.world_mut().resource_mut::<Actions>().drive = 1.;
    for _ in 0..100 {
        tick(&mut host, &mut guest);
    }
    leave(&mut guest);
    until(&mut host, &mut guest, |h, _| poses(h).len() == 1);
    tick(&mut host, &mut guest);
    let parked = machines(&mut host);
    assert!(parked[1].1.is_none() && parked[1].0.distance(left) > 3.);
    for _ in 0..20 {
        tick(&mut host, &mut guest);
    }
    // It can settle on its suspension but does not roll away or fall.
    let rested = machines(&mut host)[1].0;
    assert!(rested.distance(parked[1].0) < 0.3, "{rested} {parked:?}");
    // The host can take the machine that stayed behind.
    move_player(&mut host, 1, rested);
    press_ride(&mut host);
    assert_eq!(machines(&mut host)[1].1, Some(1));
}

#[test]
fn returning_profile_restores_gear_after_host_restart() {
    use crate::{
        gear::{
            SaveFolder,
            items::{Catalog, Instance},
            shop::Market,
        },
        wilds::village,
    };
    let dir = std::env::temp_dir().join(format!(
        "wv-rejoin-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let start = |name: &str| {
        let mut host = app();
        let mut guest = app();
        host.insert_resource(SaveFolder(dir.join("server")));
        guest.insert_resource(SaveFolder(dir.join("client")));
        guest.world_mut().resource_mut::<Selection>().profile = Some(dir.join(name));
        let (mut host, mut guest) = connect_pair(host, guest);
        let id = guest.world().resource::<NetworkPlay>().local_id;
        until(&mut host, &mut guest, |_, g| {
            g.world().resource::<WorldState>().members.contains_key(&id)
        });
        (host, guest, id)
    };
    let stop = |mut h: App, mut g: App| {
        leave(&mut g);
        until(&mut h, &mut g, |h, _| {
            h.world().resource::<WorldState>().members.len() == 1
        });
        leave(&mut h);
    };
    let (mut h, mut g, id) = start("alice.key");
    until(&mut h, &mut g, |_, g| !poses(g)[1].3);
    press_ride(&mut g);
    // Wait for the authoritative dismount before moving the actor, otherwise
    // the in-flight dismount places them back next to their vehicle.
    until(&mut h, &mut g, |h, g| {
        poses(g)[1].3 && machines(h).iter().all(|m| m.1 != Some(id)) && !poses(h)[1].3
    });
    move_player(&mut h, id, LOCKER + Vec3::Z);
    until(&mut h, &mut g, |_, g| poses(g)[1].1.distance(LOCKER) < 1.5);
    tap(&mut g, KeyCode::KeyF);
    // Drag the auger directly from the shared cache to hotbar key 9.
    let window = Window {
        focused: true,
        ..default()
    };
    let layout = crate::gear::inventory::Layout::new(window.size(), true, true);
    let window = g
        .world_mut()
        .spawn((window, bevy::window::PrimaryWindow))
        .id();
    for (n, press) in [(36, true), (8, false)] {
        g.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(layout.pos(n) + Vec2::splat(layout.cell / 2.)));
        let mut mouse = g.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        if press {
            mouse.press(MouseButton::Left)
        } else {
            mouse.release(MouseButton::Left)
        }
        g.update();
    }
    g.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset_all();
    tap(&mut g, KeyCode::KeyI);
    until(&mut h, &mut g, |_, g| {
        g.world().resource::<WorldState>().members[&id]
            .pack
            .0
            .contains_key(&2)
    });
    // Sell a catch in the village and buy a jig from the shelf.
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let counter = village::counter(h.world().resource::<WorldState>().seed);
    move_player(&mut h, id, counter);
    until(&mut h, &mut g, |_, g| poses(g)[1].1.distance(counter) < 1.5);
    {
        let mut camp = h.world_mut().resource_mut::<WorldState>();
        let serial = camp.next;
        camp.next += 1;
        let pike = Instance {
            slot: 20,
            ..Instance::new(9, 4000)
        };
        let m = camp.members.get_mut(&id).unwrap();
        m.pack.0.insert(serial, pike);
        m.money = 1;
    }
    tap(&mut g, KeyCode::KeyF);
    let money = |g: &App| g.world().resource::<WorldState>().members[&id].money;
    g.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(None);
    let market = Market::new(
        &defs,
        village::home(h.world().resource::<WorldState>().seed),
    );
    let worth = market.worth(Instance::new(9, 4000)).unwrap();
    let shelf = defs.stock().0[&4].slot;
    // The host's idling machine makes it send the state now and then.
    until(&mut h, &mut g, |_, g| money(g) == 1);
    tap(&mut g, KeyCode::Enter);
    until(&mut h, &mut g, |_, g| money(g) == worth + 1);
    g.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(layout.pos(36 + shelf) + Vec2::splat(layout.cell / 2.)));
    g.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ShiftLeft);
    g.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    g.update();
    g.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    g.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset_all();
    let left = worth + 1 - market.price(4).unwrap();
    until(&mut h, &mut g, |_, g| money(g) == left);
    tap(&mut g, KeyCode::KeyI);
    stop(h, g);
    let (h, g, id) = start("bob.key");
    assert_eq!(g.world().resource::<WorldState>().members[&id].money, 0);
    assert!(
        g.world().resource::<WorldState>().members[&id]
            .pack
            .0
            .is_empty()
    );
    assert!(!g.world().resource::<WorldState>().chest.0.contains_key(&2));
    stop(h, g);
    let (h, g, id) = start("alice.key");
    let auger = g.world().resource::<WorldState>().members[&id].pack.0[&2];
    assert_eq!((auger.kind, auger.slot), (2, 8));
    let me = &g.world().resource::<WorldState>().members[&id];
    assert_eq!(me.money, left);
    assert!(me.pack.0.values().any(|unit| unit.kind == 4));
    stop(h, g);
    assert!(!dir.join("client").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shared_ice_hole_and_independent_catches() {
    use crate::gear::{action::Action, fishing::Line, items::Catalog};
    use game_network::HOST_ID;
    let (mut h, mut g) = connect();
    let id = g.world().resource::<NetworkPlay>().local_id;
    until(&mut h, &mut g, |h, g| {
        !poses(g)[1].3 && h.world().resource::<WorldState>().members.contains_key(&id)
    });
    press_ride(&mut h);
    press_ride(&mut g);
    until(&mut h, &mut g, |h, g| {
        poses(g)[1].3 && machines(h).iter().all(|m| m.1.is_none())
    });
    let at = Vec3::new(72., -4., -86.);
    move_player(&mut h, HOST_ID, at);
    move_player(&mut h, id, at + Vec3::X * 1.5);
    let defs = Catalog::load("../../content/items.ron").unwrap();
    {
        let mut c = h.world_mut().resource_mut::<WorldState>();
        for (player, items) in [(HOST_ID, vec![2, 3, 4]), (id, vec![8, 5])] {
            for item in items {
                let seq = c.members[&player].ack + 1;
                assert!(c.carry(&defs, player, LOCKER, Action::Take(item).request(seq)));
            }
        }
    }
    until(&mut h, &mut g, |_, g| {
        poses(g)[1].1.distance(at + Vec3::X * 1.5) < 1.
    });
    tap(&mut h, KeyCode::KeyF);
    until(&mut h, &mut g, |_, g| {
        g.world().resource::<WorldState>().holes.len() == 1
    });
    tap(&mut h, KeyCode::KeyF);
    tap(&mut g, KeyCode::KeyF);
    until(&mut h, &mut g, |_, g| {
        matches!(
            g.world().resource::<WorldState>().members[&id].line,
            Line::Waiting(..)
        )
    });
    tap(&mut g, KeyCode::KeyJ);
    until(&mut h, &mut g, |h, _| {
        matches!(
            h.world().resource::<WorldState>().members[&id].line,
            Line::Jigged(..)
        )
    });
    // Skip only the long wait. Keep real network delivery and strike windows.
    {
        let now = h.world().resource::<Time>().elapsed_secs_f64();
        let mut camp = h.world_mut().resource_mut::<WorldState>();
        for (&player, m) in &mut camp.members {
            match &mut m.line {
                Line::Waiting(_, deadline, _) | Line::Jigged(_, deadline, _) => {
                    assert!(*deadline > now);
                    *deadline = now + if player == HOST_ID { 2. } else { 0.3 };
                }
                _ => panic!("missing line"),
            }
        }
    }
    until(&mut h, &mut g, |_, g| {
        matches!(
            g.world().resource::<WorldState>().members[&id].line,
            Line::Bite(..)
        )
    });
    tap(&mut g, KeyCode::KeyF);
    until(&mut h, &mut g, |h, _| {
        matches!(
            h.world().resource::<WorldState>().members[&HOST_ID].line,
            Line::Bite(..)
        )
    });
    tap(&mut h, KeyCode::KeyF);
    until(&mut h, &mut g, |_, g| {
        g.world()
            .resource::<WorldState>()
            .members
            .values()
            .all(|m| matches!(m.line, Line::Reeling(..)))
    });
    for player in [HOST_ID, id] {
        for _ in 0..12 {
            let m = &g.world().resource::<WorldState>().members[&player];
            let ack = m.ack;
            let key = match m.line {
                Line::Reeling(..) => KeyCode::KeyF,
                Line::Caught(_, _, 0) => KeyCode::KeyK,
                Line::Caught(..) => KeyCode::KeyH,
                _ => panic!("lost catch"),
            };
            tap(if player == HOST_ID { &mut h } else { &mut g }, key);
            until(&mut h, &mut g, |_, g| {
                g.world().resource::<WorldState>().members[&player].ack > ack
            });
            if key == KeyCode::KeyK {
                break;
            }
        }
    }
    assert_eq!(
        *h.world().resource::<WorldState>(),
        *g.world().resource::<WorldState>()
    );
    assert_eq!(h.world().resource::<WorldState>().next, 17);
}

#[test]
fn pressed_snow_is_shared_reaches_late_guests_and_survives_a_restart() {
    use crate::{gear::SaveFolder, wilds::pressed_snow};
    let dir = std::env::temp_dir().join(format!("wv-snow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let open = |name: &str| {
        let mut app = app();
        app.insert_resource(SaveFolder(dir.join(name)));
        app
    };
    let (mut h, mut g) = connect_pair(open("server"), open("client"));
    let id = g.world().resource::<NetworkPlay>().local_id;
    until(&mut h, &mut g, |_, g| !poses(g)[1].3);
    press_ride(&mut h);
    press_ride(&mut g);
    until(&mut h, &mut g, |h, g| {
        poses(g)[1].3 && machines(h).iter().all(|m| m.1.is_none()) && !poses(h)[1].3
    });
    // Everyone moves to deep snow, each beside a machine of their own.
    let starts: Vec<_> = crate::wilds::deep_starts().collect();
    let first = starts[0];
    let second = *starts
        .iter()
        .find(|at| (15. ..80.).contains(&at.distance(first)))
        .unwrap();
    let world = h.world_mut();
    let mut sleds = world.query_filtered::<&mut Transform, With<Snowmobile>>();
    for (mut pose, at) in sleds.iter_mut(world).zip([first, second]) {
        *pose = Transform::from_translation(at);
    }
    move_player(&mut h, 1, first + Vec3::X);
    move_player(&mut h, id, second + Vec3::X);
    until(&mut h, &mut g, |_, g| {
        poses(g)[1].1.distance(second) < 1.5
            && machines(g).iter().any(|m| m.0.distance(second) < 1.)
    });
    press_ride(&mut h);
    press_ride(&mut g);
    until(&mut h, &mut g, |h, g| {
        !poses(g)[1].3 && machines(h).iter().all(|m| m.1.is_some())
    });
    for app in [&mut h, &mut g] {
        app.world_mut().resource_mut::<Actions>().drive = 1.;
    }
    for _ in 0..100 {
        tick(&mut h, &mut g);
    }
    for app in [&mut h, &mut g] {
        *app.world_mut().resource_mut::<Actions>() = default();
        app.world_mut().resource_mut::<RideActions>().brake = true;
    }
    for _ in 0..60 {
        tick(&mut h, &mut g);
    }
    until(&mut h, &mut g, |h, g| pressed_snow(h) == pressed_snow(g));
    let near = |app: &App, at: Vec3| {
        pressed_snow(app)
            .iter()
            .filter(|(quad, _)| (IVec2::from(*quad).as_vec2() * 3.).distance(at.xz()) < 8.)
            .count()
    };
    assert!(near(&h, first) > 2 && near(&h, second) > 2);

    // A third player joins afterwards and sees all of it.
    let code = h.world().resource::<Selection>().session.as_ref().unwrap();
    let code = code.invite_code().unwrap();
    let mut late = open("late");
    {
        let mut menu = late.world_mut().resource_mut::<Selection>();
        menu.show(Screen::Join);
        menu.join_code(&code);
    }
    until(&mut h, &mut late, |h, late| {
        g.update();
        !pressed_snow(h).is_empty() && pressed_snow(h) == pressed_snow(late)
    });
    drop((g, late));
    // Machines still settle behind the question, so compare with the snow at the moment of leaving.
    tap(&mut h, KeyCode::Escape);
    tap(&mut h, KeyCode::ArrowDown);
    let snow = pressed_snow(&h);
    tap(&mut h, KeyCode::Enter);
    assert!(h.world().resource::<Selection>().session.is_none());

    let (mut h, mut g) = connect_pair(open("server"), open("client"));
    assert_eq!(pressed_snow(&h), snow);
    until(&mut h, &mut g, |h, g| pressed_snow(h) == pressed_snow(g));
    #[cfg(feature = "debug-tools")]
    {
        use crate::wilds::weather::{self, Kind};

        assert!(weather::request(h.world_mut(), Kind::Blizzard).unwrap());
        // Change back before the guest reads the blizzard. The reset still has to arrive.
        h.update();
        assert!(pressed_snow(&h).is_empty());
        assert!(!pressed_snow(&g).is_empty());
        assert!(weather::request(h.world_mut(), Kind::Clear).unwrap());
        until(&mut h, &mut g, |h, g| {
            pressed_snow(h).is_empty()
                && pressed_snow(g).is_empty()
                && weather::current(g.world()).0 == Kind::Clear
        });
        for _ in 0..15 {
            tick(&mut h, &mut g);
        }
        assert!(pressed_snow(&h).is_empty() && pressed_snow(&g).is_empty());
        leave(&mut h);
        drop((h, g));
        (h, g) = connect_pair(open("server"), open("client"));
        assert!(pressed_snow(&h).is_empty());
    }
    drop((h, g));
    for guest in ["client", "late"] {
        assert!(!dir.join(guest).exists());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(feature = "debug-tools")]
#[test]
fn solo_mounted_service_preserves_the_other_sled_values() {
    use crate::gear::{
        action::Action,
        upkeep::{Meters, Sled, Tuning, WHOLE, request_mounted_service},
    };

    let mut solo = app();
    tap(&mut solo, KeyCode::Enter);
    solo.world_mut().resource_mut::<Meters>().protected = true;
    let worn = Sled {
        fuel: 750,
        belt: 3000,
        body: 4000,
    };
    solo.world_mut()
        .resource_mut::<WorldState>()
        .sleds
        .insert(1, worn);
    let repaired = Sled {
        belt: WHOLE,
        body: WHOLE,
        ..worn
    };
    request_mounted_service(solo.world_mut(), Action::RepairMounted).unwrap();
    solo.update();
    assert_eq!(solo.world().resource::<WorldState>().sleds[&1], repaired);
    *solo
        .world_mut()
        .resource_mut::<WorldState>()
        .sleds
        .get_mut(&1)
        .unwrap() = worn;
    request_mounted_service(solo.world_mut(), Action::RefuelMounted).unwrap();
    solo.update();
    let tank = solo.world().resource::<Tuning>().tank;
    assert_eq!(
        solo.world().resource::<WorldState>().sleds[&1],
        Sled { fuel: tank, ..worn }
    );

    crate::gear::dealer::trial(solo.world_mut(), "saga").unwrap();
    solo.update();
    assert_eq!(
        request_mounted_service(solo.world_mut(), Action::RepairMounted),
        Err("Test rides already have full fuel and condition")
    );
    let seq = solo.world().resource::<WorldState>().members[&1].ack + 1;
    solo.world_mut()
        .resource_mut::<crate::gear::action::Request>()
        .command = Action::RepairMounted(1).request(seq);
    solo.update();
    let state = solo.world().resource::<WorldState>();
    assert!(!state.members[&1].success);
    assert_eq!(state.sleds[&1], Sled { fuel: tank, ..worn });
}

#[test]
fn fuel_and_wear_follow_the_driver_and_stay_with_each_owner() {
    use crate::gear::{SaveFolder, upkeep::WHOLE};
    let dir = std::env::temp_dir().join(format!("wv-fuel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let start = || {
        let (mut host, mut guest) = (app(), app());
        host.insert_resource(SaveFolder(dir.join("server")));
        guest.world_mut().resource_mut::<Selection>().profile = Some(dir.join("guest.key"));
        let (mut h, mut g) = connect_pair(host, guest);
        until(&mut h, &mut g, |_, g| {
            !poses(g)[1].3 && g.world().resource::<WorldState>().sleds.len() == 2
        });
        (h, g)
    };
    // The machine that the guest rides, as a number and its values on one computer.
    let ridden = |app: &mut App| {
        let id = guest_machine(app);
        (id, app.world().resource::<WorldState>().sleds[&id])
    };
    let (mut h, mut g) = start();
    let (id, new) = ridden(&mut g);
    guest_drive(&mut g, 1.);
    until(&mut h, &mut g, |h, g| {
        let fuel = |app: &mut App| ridden(app).1.fuel;
        fuel(h) < new.fuel - 20 && fuel(g) < new.fuel
    });
    guest_drive(&mut g, 0.);
    // An empty tank stops the guest's engine, although only the host decides the value.
    let worn = crate::gear::upkeep::Sled {
        fuel: 0,
        belt: 7000,
        body: WHOLE / 2,
    };
    h.world_mut()
        .resource_mut::<WorldState>()
        .sleds
        .insert(id, worn);
    until(&mut h, &mut g, |_, g| ridden(g).1 == worn);
    g.world_mut().resource_mut::<RideActions>().brake = true;
    for _ in 0..120 {
        tick(&mut h, &mut g);
    }
    g.world_mut().resource_mut::<RideActions>().brake = false;
    let at = poses(&mut g)[1].1;
    guest_drive(&mut g, 1.);
    for _ in 0..60 {
        tick(&mut h, &mut g);
    }
    assert!(poses(&mut g)[1].1.distance(at) < 0.3);
    guest_drive(&mut g, 0.);
    leave(&mut g);
    until(&mut h, &mut g, |h, _| poses(h).len() == 1);
    leave(&mut h);

    // The worn machine waits for its owner, and the host's own is still nearly new.
    let (mut h, mut g) = start();
    let (id, sled) = ridden(&mut g);
    assert_eq!(sled, worn);
    let camp = h.world().resource::<WorldState>();
    let other = camp
        .sleds
        .iter()
        .find(|(other, _)| **other != id)
        .unwrap()
        .1;
    assert!(other.fuel > new.fuel * 9 / 10 && other.body == WHOLE);
    #[cfg(feature = "debug-tools")]
    {
        use crate::{
            gear::{
                action::Action,
                upkeep::{Meters, Tuning, request_mounted_service},
            },
            multiplayer::EQUIPMENT,
        };

        let player = g.world().resource::<NetworkPlay>().local_id;
        let other_id = *camp.sleds.keys().find(|&&key| key != id).unwrap();
        let other_before = *other;
        let seq = g.world().resource::<WorldState>().members[&player].ack + 1;
        let mut rejected = vec![EQUIPMENT];
        rejected.extend(Action::RepairMounted(other_id).request(seq).to_le_bytes());
        assert!(
            g.world()
                .resource::<Selection>()
                .session
                .as_ref()
                .unwrap()
                .send_command(rejected)
        );
        until(&mut h, &mut g, |_, g| {
            g.world().resource::<WorldState>().members[&player].ack == seq
        });
        assert!(!g.world().resource::<WorldState>().members[&player].success);
        assert_eq!(ridden(&mut g).1, worn);

        // Freeze driving wear so each command's effect can be compared exactly.
        for app in [&mut h, &mut g] {
            app.world_mut().resource_mut::<Meters>().protected = true;
        }
        let tank = h.world().resource::<Tuning>().tank;
        request_mounted_service(g.world_mut(), Action::RefuelMounted).unwrap();
        let refuelled = crate::gear::upkeep::Sled { fuel: tank, ..worn };
        until(&mut h, &mut g, |h, g| {
            ridden(h).1 == refuelled && ridden(g).1 == refuelled
        });
        request_mounted_service(g.world_mut(), Action::RepairMounted).unwrap();
        let repaired = crate::gear::upkeep::Sled {
            belt: WHOLE,
            body: WHOLE,
            ..refuelled
        };
        until(&mut h, &mut g, |h, g| {
            ridden(h).1 == repaired && ridden(g).1 == repaired
        });
        for app in [&h, &g] {
            let other = app.world().resource::<WorldState>().sleds[&other_id];
            assert_eq!(
                (other.belt, other.body),
                (other_before.belt, other_before.body)
            );
            assert!(other.fuel <= other_before.fuel);
        }
    }
    leave(&mut g);
    leave(&mut h);
    drop((h, g));
    std::fs::remove_dir_all(dir).unwrap();
}

fn guest_machine(app: &mut App) -> u8 {
    let world = app.world_mut();
    let riders: Vec<_> = world
        .query::<(&crate::multiplayer::SessionVehicle, &Snowmobile)>()
        .iter(world)
        .filter_map(|(vehicle, sled)| Some((vehicle.id, sled.rider?)))
        .collect();
    riders
        .into_iter()
        .find(|(_, rider)| world.get::<SessionPlayer>(*rider).is_some_and(|p| p.0 != 1))
        .unwrap()
        .0
}
fn guest_drive(app: &mut App, drive: f32) {
    app.world_mut().resource_mut::<Actions>().drive = drive;
}

#[test]
fn rejoining_a_running_game_never_adds_a_machine() {
    let dir = std::env::temp_dir().join(format!("wv-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let guest = || {
        let mut guest = app();
        guest.world_mut().resource_mut::<Selection>().profile = Some(dir.join("guest.key"));
        guest
    };
    let (mut h, mut g) = connect_pair(app(), guest());
    until(&mut h, &mut g, |h, g| {
        !poses(g)[1].3 && machines(h).len() == 2 && machines(g).len() == 2
    });
    let id = guest_machine(&mut g);
    // A machine that the game drives stays on the host and takes no place in the session.
    h.world_mut().spawn((
        game_player::NpcSnowmobile,
        Snowmobile::default(),
        Transform::from_xyz(0., 200., 0.),
    ));
    for round in 0..3 {
        // Burn some fuel, then leave while riding, on foot, or by closing the game.
        guest_drive(&mut g, 1.);
        let fuel = |app: &App| app.world().resource::<WorldState>().sleds[&id].fuel;
        let before = fuel(&h);
        until(&mut h, &mut g, |h, _| fuel(h) + 5 < before);
        guest_drive(&mut g, 0.);
        if round == 1 {
            press_ride(&mut g);
            until(&mut h, &mut g, |h, g| {
                poses(g)[1].3 && machines(h)[usize::from(id) - 1].1.is_none()
            });
        }
        let burnt = fuel(&h);
        if round < 2 {
            leave(&mut g);
        }
        drop(g);
        g = guest();
        until(&mut h, &mut g, |h, _| poses(h).len() == 1);
        assert_eq!(machines(&mut h).len(), 2);
        let code = {
            let session = h.world().resource::<Selection>().session.as_ref();
            session.unwrap().invite_code().unwrap()
        };
        {
            let mut menu = g.world_mut().resource_mut::<Selection>();
            menu.show(Screen::Join);
            menu.join_code(&code);
        }
        until(&mut h, &mut g, |h, g| {
            poses(h).len() == 2 && poses(g).len() == 2 && !poses(g)[1].3
        });
        until(&mut h, &mut g, |_, g| {
            g.world().resource::<WorldState>().sleds.len() == 2 && machines(g).len() == 2
        });
        assert_eq!(machines(&mut h).len(), 2);
        assert_eq!(guest_machine(&mut g), id);
        // The same machine, with the fuel that was left.
        let left = fuel(&h);
        assert!(left <= burnt && left + 200 > burnt, "{left} {burnt}");
    }
    drop((h, g));
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(feature = "debug-tools")]
#[test]
fn guest_test_ride_is_visible_to_both_drivers_and_never_grants_ownership() {
    use game_app::SledKind;
    let (mut h, mut g) = connect();
    until(&mut h, &mut g, |_, g| {
        !poses(g)[1].3 && g.world().resource::<WorldState>().garages.len() == 2
    });
    let id = guest_machine(&mut g);
    for (name, kind) in [("korp", SledKind::Korp), ("owned", SledKind::Spitfire)] {
        crate::gear::dealer::trial(g.world_mut(), name).unwrap();
        let ready = |app: &mut App| {
            let world = app.world_mut();
            let slot = &world.resource::<WorldState>().garages[&id];
            assert_eq!(slot.fleet.active, SledKind::Spitfire);
            assert!(slot.fleet.parked.is_empty());
            slot.kind() == kind
                && world
                    .query::<(&crate::multiplayer::SessionVehicle, &SledKind)>()
                    .iter(world)
                    .any(|(v, k)| v.id == id && *k == kind)
        };
        until(&mut h, &mut g, |h, g| ready(h) && ready(g));
        assert_eq!(machines(&mut h).len(), 2);
    }
}

fn session(app: &App) -> &game_network::NetworkSession {
    let menu = app.world().resource::<Selection>();
    menu.session.as_ref().unwrap()
}

/// Cut the guest's connection, do something meanwhile and wait until it is back.
fn cut(host: &mut App, guest: &mut App, noticed: bool, meanwhile: impl FnOnce(&mut App, &mut App)) {
    let id = session(guest).lobby().local_id;
    let before = session(host).reconnections(id);
    session(guest).cut_connection(noticed, Duration::from_millis(600));
    until(host, guest, |_, g| {
        session(g).state() == NetworkState::Reconnecting
    });
    meanwhile(host, guest);
    until(host, guest, |h, g| {
        // Nobody disappears or appears twice at any moment.
        assert_eq!((poses(h).len(), poses(g).len()), (2, 2));
        assert_eq!((machines(h).len(), machines(g).len()), (2, 2));
        session(h).reconnections(id) == before + 1
            && matches!(session(g).state(), NetworkState::GuestConnected(_))
    });
}

#[test]
fn a_lost_connection_keeps_actor_machine_and_requests() {
    use game_app::avatar::{Boots, Gloves, Jacket, Outfit, Pants};
    let (mut host, mut guest) = connect();
    let id = session(&guest).lobby().local_id;
    let riding = |app: &mut App| machines(app).iter().any(|m| m.1 == Some(id));
    until(&mut host, &mut guest, |h, g| {
        machines(h).len() == 2 && riding(h) && riding(g) && !poses(g)[1].3
    });
    let actor = |app: &mut App| {
        let world = app.world_mut();
        let mut actors = world.query::<(Entity, &SessionPlayer)>();
        let found = actors.iter(world).find(|(_, player)| player.0 == id);
        found.unwrap().0
    };
    let same = (actor(&mut host), actor(&mut guest));
    let member = |app: &App, id| app.world().resource::<WorldState>().members[&id].ack;

    // The guest drives on without the host and is seen there afterwards.
    let start = poses(&mut host)[1].1;
    cut(&mut host, &mut guest, false, |h, g| {
        g.world_mut().resource_mut::<Actions>().drive = 1.;
        for _ in 0..30 {
            tick(h, g);
        }
        *g.world_mut().resource_mut::<Actions>() = default();
        g.world_mut().resource_mut::<RideActions>().brake = true;
    });
    until(&mut host, &mut guest, |h, g| {
        agree(h, g) && poses(h)[1].1.distance(start) > 0.5
    });
    assert_eq!((actor(&mut host), actor(&mut guest)), same);

    // A wish to step off waits until the connection is back.
    cut(&mut host, &mut guest, true, |h, g| {
        press_ride(g);
        for _ in 0..5 {
            tick(h, g);
        }
    });
    until(&mut host, &mut guest, |h, g| {
        agree(h, g) && !riding(h) && !riding(g)
    });

    // A request that never arrived is sent again, and the host takes it once.
    let before = member(&host, id);
    let command = (u64::from(before + 1) << 32) | 4;
    {
        let mut request = guest
            .world_mut()
            .resource_mut::<crate::gear::action::Request>();
        request.command = command;
        request.sent = true;
    }
    cut(&mut host, &mut guest, true, |_, _| {});
    until(&mut host, &mut guest, |h, g| {
        member(h, id) == before + 1 && member(g, id) == before + 1
    });
    assert_eq!((actor(&mut host), actor(&mut guest)), same);

    // An outfit chosen without a connection is seen by the host afterwards.
    let outfit = Outfit {
        jacket: Jacket::Fjord,
        pants: Pants::Moss,
        gloves: Gloves::Ochre,
        boots: Boots::Ivory,
        ..default()
    };
    cut(&mut host, &mut guest, true, |_, g| {
        *g.world_mut().resource_mut::<Outfit>() = outfit;
    });
    until(&mut host, &mut guest, |h, g| {
        [h, g].map(|app| app.world().resource::<WorldState>().members[&id].outfit) == [outfit; 2]
    });

    // The host quits while the guest is connected. That ends the game for both.
    leave(&mut host);
    until(&mut host, &mut guest, |_, g| {
        *g.world().resource::<State<Phase>>().get() == Phase::Menu
    });
    let menu = guest.world().resource::<Selection>();
    assert_eq!(menu.notice, "Connection to host closed.");
}
