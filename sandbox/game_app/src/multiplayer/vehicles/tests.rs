use super::*;
use game_core::Player;

fn host() -> World {
    let mut world = World::new();
    world.insert_resource(NetworkPlay {
        local_id: 1,
        authoritative: true,
    });
    world.init_resource::<Time>();
    world.init_resource::<Time<Real>>();
    world.init_resource::<Visitors>();
    world.spawn(SnowmobileStart);
    world
}

fn guest(world: &mut World, id: u64) -> Entity {
    let guest = world
        .spawn((
            Player,
            RemotePlayer,
            RemoteControl::default(),
            SessionPlayer(id),
            Transform::default(),
        ))
        .id();
    provide(world, guest, id, &[1, id]);
    hand_off(world);
    guest
}

fn machine(world: &mut World, rider: Entity) -> (Entity, u8, u32) {
    world
        .query::<(Entity, &Snowmobile, &SessionVehicle)>()
        .iter(world)
        .find(|(_, sled, _)| sled.rider == Some(rider))
        .map(|(entity, _, vehicle)| (entity, vehicle.id, vehicle.claim))
        .unwrap()
}

#[test]
fn many_visitors_never_exceed_what_a_session_can_carry() {
    let mut world = host();
    let resident = guest(&mut world, 2);
    for id in 3..30 {
        let visitor = guest(&mut world, id);
        let (at, ..) = machine(&mut world, visitor);
        // Leave the machine far away. The next visitor still starts on one.
        world.get_mut::<Transform>(at).unwrap().translation.x = 500.;
        world.despawn(visitor);
        assert!(machines(&mut world).len() <= CAPACITY);
    }
    assert_eq!(machines(&mut world).len(), CAPACITY);
    let last = guest(&mut world, 30);
    let (at, ..) = machine(&mut world, last);
    assert_eq!(world.get::<Transform>(at).unwrap().translation, Vec3::ZERO);
    assert!(world.get::<ExternalMotion>(at).is_some());
    machine(&mut world, resident);
}

#[test]
fn a_returning_guest_gets_the_same_machine_back() {
    let mut world = host();
    let join = |world: &mut World, id, name: &str| {
        world
            .resource_mut::<Visitors>()
            .0
            .insert(id, name.to_string());
        guest(world, id)
    };
    let alice = join(&mut world, 2, "alice");
    let (own, number, claim) = machine(&mut world, alice);
    for id in 3..8 {
        // Left far away, and found again at the start with a new claim.
        world.get_mut::<Transform>(own).unwrap().translation.x = 500.;
        let old = world.get::<Snowmobile>(own).unwrap().rider.unwrap();
        world.despawn(old);
        hand_off(&mut world);
        let alice = join(&mut world, id, "alice");
        let (at, again, newer) = machine(&mut world, alice);
        assert_eq!((at, again), (own, number));
        assert!(newer > claim);
        assert_eq!(world.get::<Transform>(at).unwrap().translation, Vec3::ZERO);
        assert_eq!(world.get::<SessionVehicle>(at).unwrap().owner(), id);
        assert_eq!(machines(&mut world).len(), 1);
    }
    // Another player gets one of their own. Nobody is thrown off a borrowed machine.
    let bob = join(&mut world, 8, "bob");
    let (spare, ..) = machine(&mut world, bob);
    let alice = world.get::<Snowmobile>(own).unwrap().rider.unwrap();
    world.despawn(alice);
    world.get_mut::<Snowmobile>(own).unwrap().rider = Some(bob);
    world.get_mut::<Snowmobile>(spare).unwrap().rider = None;
    hand_off(&mut world);
    let alice = join(&mut world, 9, "alice");
    let (third, ..) = machine(&mut world, alice);
    assert!(third != own && third != spare);
    assert_eq!(world.get::<Snowmobile>(own).unwrap().rider, Some(bob));
    // Even then the number stops growing.
    world.despawn(alice);
    let alice = join(&mut world, 10, "alice");
    assert_eq!(machine(&mut world, alice).0, third);
    assert_eq!(machines(&mut world).len(), 3);
}

#[test]
fn only_the_current_driver_with_a_current_claim_moves_a_machine() {
    let mut world = host();
    let (driver, other) = (guest(&mut world, 2), guest(&mut world, 3));
    let (at, id, claim) = machine(&mut world, driver);
    let driven = |claim, z, time| DrivenVehicle {
        id,
        claim,
        pose: VehiclePose {
            time,
            position: [0., 0., z],
            rotation: [0., 0., 0., 1.],
            ..default()
        },
    };
    let later = |world: &mut World| {
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(50));
    };
    later(&mut world);
    assert!(accept(&mut world, other, driven(claim, -1., 9.)).is_none());
    assert!(accept(&mut world, driver, driven(claim - 1, -1., 9.)).is_none());
    let z = |world: &World| world.get::<Track>(at).unwrap().newest().position[2];
    assert_eq!(z(&world), 0.);
    assert_eq!(accept(&mut world, driver, driven(claim, -1., 9.)), Some(at));
    assert_eq!(z(&world), -1.);
    accept(&mut world, driver, driven(claim, -900., 9.1));
    assert_eq!(z(&world), -1.);
    // The refusal raised the claim, so the old one no longer counts.
    assert!(accept(&mut world, driver, driven(claim, -1.1, 9.2)).is_none());
    assert_eq!(machine(&mut world, driver), (at, id, claim + 1));
}

#[test]
fn a_lost_wish_to_step_off_lets_the_guest_drive_on() {
    let mut world = World::new();
    let me = world.spawn((SessionPlayer(7), ExternalMotion)).id();
    let mine = (Snowmobile::ridden_by(me), SessionVehicle::new(3, 5));
    let machine = world
        .spawn((mine, Transform::default(), ExternalMotion))
        .id();
    world.insert_resource(GuestRide(Some(Held {
        id: 3,
        claim: 5,
        machine,
        released: true,
    })));
    // The host still has this guest on the machine.
    let pose = VehiclePose {
        rotation: [0., 0., 0., 1.],
        ..default()
    };
    let state = VehicleState {
        vehicle: DrivenVehicle {
            id: 3,
            claim: 5,
            pose,
        },
        driver: Some(7),
    };
    follow(&mut world, 7, &[state]);
    assert!(world.get::<ExternalMotion>(machine).is_some());
    resume(&mut world);
    follow(&mut world, 7, &[state]);
    assert!(world.get::<ExternalMotion>(machine).is_none());
    assert!(world.get::<ExternalMotion>(me).is_none());
    assert!(!world.resource::<GuestRide>().0.unwrap().released);
    // Without that wish a guest just drives on.
    resume(&mut world);
    assert!(world.resource::<GuestRide>().is_held());
}
