use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{ExternalMotion, MotionRequest};
use game_sessions::{
    Connectivity, Controls, LocalActor, RemoteControls, Room, SessionPhase, StartMode,
};
use game_snowmobile::{CoursePlugin, FuelCan};
use std::time::{Duration, Instant};

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(StartMode::Menu)
        .add_plugins((MinimalPlugins, TransformPlugin, CoursePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )));
    app.finish();
    app.cleanup();
    app.world_mut()
        .resource_mut::<Room>()
        .set_connectivity(Connectivity::DirectOnly);
    app
}

fn until(host: &mut App, guest: &mut App, mut condition: impl FnMut(&mut App, &mut App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(22);
    while !condition(host, guest) {
        assert!(
            Instant::now() < deadline,
            "local multiplayer transition timed out"
        );
        host.update();
        guest.update();
        std::thread::sleep(Duration::from_millis(12));
    }
}

fn local(app: &mut App) -> Option<(Vec3, bool, bool)> {
    let world = app.world_mut();
    let mut local = world
        .query_filtered::<(&Transform, Has<ExternalMotion>, Has<MotionRequest>), With<LocalActor>>(
        );
    local
        .single(world)
        .ok()
        .map(|(pose, external, controller)| (pose.translation, external, controller))
}

fn peer(app: &mut App) -> Option<Vec3> {
    let world = app.world_mut();
    let mut remote = world.query_filtered::<&Transform, With<RemoteControls>>();
    remote.single(world).ok().map(|pose| pose.translation)
}

#[test]
fn the_host_simulates_guest_input_and_the_guest_uses_authoritative_poses() {
    let (mut host, mut guest) = (app(), app());
    host.world_mut().resource_mut::<Room>().host();
    until(&mut host, &mut guest, |host, _| {
        host.world()
            .resource::<Room>()
            .session()
            .is_some_and(|session| session.invite_code().is_ok())
    });
    let invitation = host
        .world()
        .resource::<Room>()
        .session()
        .unwrap()
        .invite_code()
        .unwrap();
    guest.world_mut().resource_mut::<Room>().join(&invitation);
    until(&mut host, &mut guest, |host, guest| {
        [host, guest].into_iter().all(|app| {
            app.world()
                .resource::<Room>()
                .session()
                .unwrap()
                .lobby()
                .players
                .len()
                == 2
        })
    });
    assert!(
        host.world()
            .resource::<Room>()
            .session()
            .unwrap()
            .start_game()
    );
    until(&mut host, &mut guest, |host, guest| {
        local(host).is_some_and(|(_, external, controller)| !external && controller)
            && local(guest).is_some_and(|(_, external, controller)| external && !controller)
            && peer(host).zip(peer(guest)).is_some()
    });
    // Things to pick up are not shared yet, so nobody in a session sees any.
    for app in [&mut host, &mut guest] {
        let world = app.world_mut();
        assert_eq!(world.query::<&FuelCan>().iter(world).count(), 0);
    }
    let before = peer(&mut host).unwrap();
    guest.world_mut().resource_mut::<Controls>().drive = 1.;
    until(&mut host, &mut guest, |host, guest| {
        peer(host).is_some_and(|pose| {
            before.z - pose.z > 2.
                && local(guest).is_some_and(|(local_pose, _, _)| pose.distance(local_pose) < 0.9)
        })
    });
    guest.world_mut().resource_mut::<Controls>().drive = 0.;
    guest
        .world_mut()
        .resource_mut::<NextState<SessionPhase>>()
        .set(SessionPhase::Menu);
    until(&mut host, &mut guest, |host, guest| {
        local(guest).is_none() && peer(guest).is_none() && peer(host).is_none()
    });
}
