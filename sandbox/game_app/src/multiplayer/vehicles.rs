//! Machines in a session. The host decides who rides what. The driver's computer simulates the
//! ridden machine and everyone else plays back its poses. See decision 015.
use super::{RIDE, TargetPose, actor, track::*};
use bevy::prelude::*;
use game_app::actors::{NetworkPlay, SessionPlayer};
use game_camera::CameraTarget;
use game_core::{ExternalMotion, GroundContact};
use game_network::{CAPACITY, DrivenVehicle, VehiclePose, VehicleState};
use game_player::{RemoteControl, RemotePlayer, RideActions, Snowmobile, Snowmobiles, take_over};
use game_world::{Phase, SnowmobileStart};

use crate::menu::Selection;
use std::collections::BTreeMap;

/// A driver can move this fast before the host refuses the pose. `movement.ron` allows 100 m/s.
const MAX_SPEED: f32 = 110.;
/// Covers a connection that was silent for a while.
const MAX_LEAP: f32 = 200.;

#[derive(Component)]
pub(crate) struct SessionVehicle {
    pub id: u8,
    pub claim: u32,
    /// Used only by the host.
    owner: u64,
    rider: Option<Entity>,
    /// Metres the driver may still move.
    allowance: f32,
}

impl SessionVehicle {
    /// Known only to the host.
    pub fn owner(&self) -> u64 {
        self.owner
    }

    fn new(id: u8, claim: u32) -> Self {
        Self {
            id,
            claim,
            owner: 0,
            rider: None,
            allowance: 0.,
        }
    }
}

/// The lasting identity behind every session number that the host has seen. A returning guest
/// has a new number.
#[derive(Resource, Default)]
pub(super) struct Visitors(pub BTreeMap<u64, String>);

/// The machine this guest simulates.
#[derive(Resource, Default)]
pub(super) struct GuestRide(Option<Held>);

#[derive(Clone, Copy)]
struct Held {
    id: u8,
    claim: u32,
    machine: Entity,
    /// The guest asked to step off and waits for the host.
    released: bool,
}

impl GuestRide {
    /// The local player's pose comes from its machine, not from the host.
    pub fn is_held(&self) -> bool {
        self.0.is_some()
    }
}

fn machines(world: &mut World) -> Vec<(Entity, u8)> {
    world
        .query::<(Entity, &SessionVehicle)>()
        .iter(world)
        .map(|(machine, vehicle)| (machine, vehicle.id))
        .collect()
}

// Host

/// Give a newcomer a machine. Someone who returns gets their own back, unless another player
/// rides it. A full world reuses a free one, preferably from someone who left.
pub(super) fn provide(world: &mut World, guest: Entity, id: u64, roster: &[u64]) {
    if world
        .query_filtered::<(), With<SnowmobileStart>>()
        .iter(world)
        .next()
        .is_none()
    {
        return;
    }
    let pose = *world.get::<Transform>(guest).unwrap();
    let known = machines(world);
    let full = known.len() >= CAPACITY;
    let free: Vec<_> = known
        .into_iter()
        .map(|(machine, _)| machine)
        .filter(|&machine| {
            let rider = world.get::<Snowmobile>(machine).unwrap().rider;
            rider.is_none_or(|rider| world.get_entity(rider).is_err())
        })
        .collect();
    let owner = |machine: Entity| world.get::<SessionVehicle>(machine).unwrap().owner;
    let visitors = &world.resource::<Visitors>().0;
    let me = visitors.get(&id);
    let own = free
        .iter()
        .copied()
        .find(|&machine| me.is_some() && visitors.get(&owner(machine)) == me);
    let any = || {
        free.iter()
            .copied()
            .min_by_key(|&machine| roster.contains(&owner(machine)))
    };
    if own.is_none() && !full {
        world.spawn((
            Snowmobile::ridden_by(guest),
            pose,
            DespawnOnExit(Phase::Sandbox),
        ));
    } else if let Some(machine) = own.or_else(any) {
        let mut machine = world.entity_mut(machine);
        *machine.get_mut::<Snowmobile>().unwrap() = Snowmobile::ridden_by(guest);
        machine.get_mut::<SessionVehicle>().unwrap().owner = id;
        machine.insert(pose);
    }
}

/// Use a driver's pose if the claim is current and the distance possible.
/// Returns the machine when the claim matches, even if the pose was refused.
pub(super) fn accept(world: &mut World, rider: Entity, driven: DrivenVehicle) -> Option<Entity> {
    let now = world.resource::<Time>().elapsed_secs_f64();
    let (machine, _) = machines(world)
        .into_iter()
        .find(|(_, id)| *id == driven.id)?;
    let mut machine = world.entity_mut(machine);
    if machine.get::<SessionVehicle>()?.claim != driven.claim
        || machine.get::<Snowmobile>()?.rider != Some(rider)
    {
        return None;
    }
    let mut track = machine.get_mut::<Track>()?;
    let pose = track.on_host_clock(driven.pose, now);
    let last = *track.newest();
    if pose.time <= last.time {
        return Some(machine.id());
    }
    let distance = Vec3::from(pose.position).distance(last.position.into());
    let mut vehicle = machine.get_mut::<SessionVehicle>()?;
    if distance <= vehicle.allowance {
        vehicle.allowance -= distance;
        machine.get_mut::<Track>()?.push(pose);
    } else {
        // A new claim sends the driver back to the last accepted pose.
        vehicle.claim += 1;
    }
    Some(machine.id())
}

/// Apply a guest's wish to mount or step off. The normal riding rules decide the rest.
pub(super) fn command(world: &mut World, rider: Entity, message: &[u8]) {
    let current = machines(world)
        .into_iter()
        .map(|(machine, _)| machine)
        .find(|&machine| {
            world
                .get::<Snowmobile>(machine)
                .is_some_and(|sled| sled.rider == Some(rider))
        });
    if message.is_empty() {
        if current.is_none()
            && let Some(mut control) = world.get_mut::<RemoteControl>(rider)
        {
            control.toggle_ride = true;
        }
        return;
    }
    let Some(machine) =
        DrivenVehicle::from_bytes(message).and_then(|driven| accept(world, rider, driven))
    else {
        return;
    };
    // The host takes over where the driver stopped, then steps the rider off.
    let pose = transform(world.get::<Track>(machine).unwrap().newest());
    world
        .entity_mut(machine)
        .insert(pose)
        .remove::<(ExternalMotion, Track)>();
    take_over(world, rider, machine);
    world.entity_mut(rider).remove::<ExternalMotion>();
    if let Some(mut control) = world.get_mut::<RemoteControl>(rider) {
        control.toggle_ride = true;
    }
}

/// React to every change of rider: raise the claim and choose who simulates the machine.
pub(super) fn hand_off(world: &mut World) {
    if !world.resource::<NetworkPlay>().authoritative {
        return;
    }
    let now = world.resource::<Time>().elapsed_secs_f64();
    let real = world.resource::<Time<Real>>().delta_secs();
    let new: Vec<_> = world
        .query_filtered::<Entity, (With<Snowmobile>, Without<SessionVehicle>)>()
        .iter(world)
        .collect();
    for machine in new {
        let used = machines(world);
        let Some(id) = (1..=CAPACITY as u8).find(|id| used.iter().all(|(_, other)| other != id))
        else {
            warn!("More machines than a session can carry");
            continue;
        };
        let rider = world.get::<Snowmobile>(machine).unwrap().rider;
        let owner = rider.and_then(|rider| world.get::<SessionPlayer>(rider));
        let vehicle = SessionVehicle {
            owner: owner.map_or(0, |owner| owner.0),
            ..SessionVehicle::new(id, 0)
        };
        world.entity_mut(machine).insert(vehicle);
    }
    for (machine, _) in machines(world) {
        let sled = world.get::<Snowmobile>(machine).unwrap();
        let rider = sled.rider;
        let pose = measure(world.get::<Transform>(machine).unwrap(), sled, now);
        let mut vehicle = world.get_mut::<SessionVehicle>(machine).unwrap();
        vehicle.allowance = (vehicle.allowance + MAX_SPEED * real).min(MAX_LEAP);
        if vehicle.rider == rider {
            continue;
        }
        vehicle.rider = rider;
        vehicle.claim += 1;
        vehicle.allowance = 5.;
        if let Some(rider) = rider.filter(|&rider| world.get::<RemotePlayer>(rider).is_some()) {
            world.entity_mut(rider).insert(ExternalMotion);
            world
                .entity_mut(machine)
                .insert((ExternalMotion, Track::new(pose)));
        } else {
            world
                .entity_mut(machine)
                .remove::<(ExternalMotion, Track)>();
        }
    }
}

type Published<'a> = (
    &'a SessionVehicle,
    &'a Snowmobile,
    &'a Transform,
    Option<&'a Track>,
);

pub(super) fn publish(
    time: Res<Time>,
    mode: Res<NetworkPlay>,
    selection: Res<Selection>,
    vehicles: Query<Published>,
    players: Query<&SessionPlayer>,
) {
    let Some(session) = selection.session.as_ref().filter(|_| mode.authoritative) else {
        return;
    };
    session.set_vehicles(
        vehicles
            .iter()
            .map(|(vehicle, sled, pose, track)| VehicleState {
                vehicle: DrivenVehicle {
                    id: vehicle.id,
                    claim: vehicle.claim,
                    // Relay a driver's pose at once instead of the delayed picture of it.
                    pose: track.map_or_else(
                        || measure(pose, sled, time.elapsed_secs_f64()),
                        |track| *track.newest(),
                    ),
                },
                driver: sled
                    .rider
                    .and_then(|rider| players.get(rider).ok())
                    .map(|player| player.0),
            })
            .collect(),
    );
}

// Guest

/// Follow the host's view of every machine, except the pose of the one this guest simulates.
pub(super) fn follow(world: &mut World, local_id: u64, states: &[VehicleState]) {
    let me = actor(world, local_id);
    let held = world.resource::<GuestRide>().0;
    if let Some(held) = held
        && !states
            .iter()
            .any(|state| state.vehicle.id == held.id && state.driver == Some(local_id))
    {
        world.resource_mut::<GuestRide>().0 = None;
        if let Some(me) = me {
            world.entity_mut(me).insert(ExternalMotion);
        }
    }
    let known = machines(world);
    for &(machine, id) in &known {
        if states.iter().all(|state| state.vehicle.id != id) {
            world.despawn(machine);
        }
    }
    for state in states {
        let DrivenVehicle { id, claim, pose } = state.vehicle;
        let machine = known
            .iter()
            .find(|(_, known)| *known == id)
            .map(|(machine, _)| *machine)
            .unwrap_or_else(|| {
                world
                    .spawn((
                        Snowmobile::default(),
                        SessionVehicle::new(id, claim),
                        transform(&pose),
                        ExternalMotion,
                        Track::new(pose),
                        DespawnOnExit(Phase::Sandbox),
                    ))
                    .id()
            });
        if let Some(me) = me.filter(|_| state.driver == Some(local_id)) {
            if !held.is_some_and(|held| (held.id, held.claim) == (id, claim)) {
                drive(world, me, machine, state.vehicle);
            }
            continue;
        }
        let rider = state.driver.and_then(|driver| actor(world, driver));
        let mut machine = world.entity_mut(machine);
        machine.get_mut::<SessionVehicle>().unwrap().claim = claim;
        machine.get_mut::<Snowmobile>().unwrap().rider = rider;
        if let Some(mut track) = machine.get_mut::<Track>() {
            track.push(pose);
        } else {
            machine.insert((ExternalMotion, Track::new(pose)));
        }
    }
}

/// Start simulating a machine where the host says it stands.
fn drive(world: &mut World, me: Entity, machine: Entity, vehicle: DrivenVehicle) {
    world
        .entity_mut(machine)
        .insert(transform(&vehicle.pose))
        .remove::<(ExternalMotion, Track)>();
    world
        .entity_mut(me)
        .remove::<(ExternalMotion, TargetPose)>();
    take_over(world, me, machine);
    world.resource_mut::<GuestRide>().0 = Some(Held {
        id: vehicle.id,
        claim: vehicle.claim,
        machine,
        released: false,
    });
}

type Myself<'w, 's> =
    Query<'w, 's, (Entity, &'static Transform, Option<&'static GroundContact>), With<CameraTarget>>;

/// A guest asks the host instead of mounting by itself.
pub(super) fn request(
    mut commands: Commands,
    mode: Res<NetworkPlay>,
    selection: Res<Selection>,
    mut actions: ResMut<RideActions>,
    mut ride: ResMut<GuestRide>,
    (me, machines, driven): (Myself, Snowmobiles, Driven),
) {
    if mode.authoritative || !std::mem::take(&mut actions.toggle_ride) {
        return;
    }
    let (Some(session), Ok((me, pose, contact))) = (&selection.session, me.single()) else {
        return;
    };
    let mut message = vec![RIDE];
    if ride.is_held() {
        let Some(vehicle) = driven
            .vehicle(&ride)
            .filter(|_| contact.is_some_and(|contact| contact.normal.is_some()))
        else {
            return;
        };
        message.extend(vehicle.to_bytes());
        // Stand still until the host confirms where the machine was left.
        if session.send_command(message)
            && let Some(held) = &mut ride.0
        {
            held.released = true;
            commands.entity(me).insert(ExternalMotion);
            commands.entity(held.machine).insert(ExternalMotion);
        }
    } else if machines.can_mount(me, pose.translation) && !session.send_command(message) {
        warn!("The mount request could not be sent");
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Driven<'w, 's> {
    time: Res<'w, Time>,
    machines: Query<'w, 's, (&'static Transform, &'static Snowmobile)>,
}

impl Driven<'_, '_> {
    /// The pose to send while this guest simulates a machine.
    pub fn vehicle(&self, ride: &GuestRide) -> Option<DrivenVehicle> {
        let held = ride.0.filter(|held| !held.released)?;
        let (pose, sled) = self.machines.get(held.machine).ok()?;
        let pose: VehiclePose = measure(pose, sled, self.time.elapsed_secs_f64());
        Some(DrivenVehicle {
            id: held.id,
            claim: held.claim,
            pose,
        })
    }
}

#[cfg(test)]
mod tests {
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
}
