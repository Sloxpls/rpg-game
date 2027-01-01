use bevy::{ecs::system::SystemParam, prelude::*};
use game_core::{ExternalMotion, GroundContact, Player};

use super::Steering;

/// A player on foot can mount a free machine within this distance in metres.
const REACH: f32 = 2.;

/// The local sample for mounting, gear selection and braking.
#[derive(Resource, Clone, Copy, Default)]
pub struct RideActions {
    pub toggle_ride: bool,
    pub brake: bool,
    pub reverse: bool,
}

/// A machine in the world. Its own `Transform` is the pose of the machine, ridden or parked.
/// The rider is recorded only here, so a machine never carries two players.
/// With `ExternalMotion` another system supplies the pose and the machine carries its rider.
#[derive(Component, Default)]
#[require(Transform)]
pub struct Snowmobile {
    pub rider: Option<Entity>,
    /// Signed front ski angle in radians, positive to the right.
    pub ski_angle: f32,
    pub reverse: bool,
    /// Whether the ridden machine touches the ground.
    pub grounded: bool,
    pub(super) shift_hold: f32,
}

impl Snowmobile {
    pub fn ridden_by(rider: Entity) -> Self {
        Self {
            rider: Some(rider),
            ..default()
        }
    }

    /// Change rider with straight skis and forward gear.
    fn hand_over(&mut self, rider: Option<Entity>) {
        *self = Self { rider, ..default() };
    }
}

/// Runs in PostUpdate after movement. Order readers of a machine's pose after this set.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlaceSnowmobiles;

/// Read-only questions about the machines around a player.
#[derive(SystemParam)]
pub struct Snowmobiles<'w, 's> {
    machines: Query<'w, 's, (&'static Snowmobile, &'static Transform)>,
}

impl Snowmobiles<'_, '_> {
    pub fn carries(&self, player: Entity) -> bool {
        self.machines
            .iter()
            .any(|(sled, _)| sled.rider == Some(player))
    }

    pub fn can_mount(&self, player: Entity, at: Vec3) -> bool {
        !self.carries(player)
            && self
                .machines
                .iter()
                .any(|(sled, pose)| sled.rider.is_none() && pose.translation.distance(at) <= REACH)
    }
}

pub(super) type Machines<'w, 's> =
    Query<'w, 's, (Entity, &'static mut Snowmobile, &'static mut Transform), Without<Player>>;

pub(super) fn machine_of(machines: &Machines, rider: Entity) -> Option<Entity> {
    machines
        .iter()
        .find(|(_, sled, _)| sled.rider == Some(rider))
        .map(|(id, ..)| id)
}

/// Step off the current machine or mount the nearest free one. Returns the step to the side.
pub(super) fn toggle_mount(
    machines: &mut Machines,
    rider: Entity,
    pose: &Transform,
    contact: Option<&GroundContact>,
    steering: &mut Steering,
) -> Vec2 {
    let current = machine_of(machines, rider);
    let target = current.or_else(|| {
        machines
            .iter()
            .filter(|(_, sled, _)| sled.rider.is_none())
            .map(|(id, _, parked)| (id, parked.translation.distance(pose.translation)))
            .filter(|(_, distance)| *distance <= REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    });
    let Some((_, mut sled, mut machine)) = target.and_then(|id| machines.get_mut(id).ok()) else {
        return Vec2::ZERO;
    };
    steering.velocity = Vec2::ZERO;
    steering.facing = pose.rotation;
    if current.is_some() {
        sled.hand_over(None);
        *machine = on_ground(pose, contact);
        (pose.rotation * Vec3::X).xz() * 1.1
    } else {
        sled.hand_over(Some(rider));
        Vec2::ZERO
    }
}

fn on_ground(pose: &Transform, contact: Option<&GroundContact>) -> Transform {
    let normal = contact.and_then(|c| c.normal).unwrap_or(Vec3::Y);
    pose.with_rotation(Quat::from_rotation_arc(Vec3::Y, normal) * pose.rotation)
}

/// The upright rider on a machine that can lean with the ground.
fn seat(machine: &Transform) -> Transform {
    let lean = Quat::from_rotation_arc(Vec3::Y, *machine.up());
    machine.with_rotation((lean.inverse() * machine.rotation).normalize())
}

/// Seat a rider on a given machine where the machine stands, at rest and in forward gear.
/// The caller has already decided that this rider gets the machine.
pub fn take_over(world: &mut World, rider: Entity, machine: Entity) {
    let Some(&at) = world.get::<Transform>(machine) else {
        return;
    };
    let pose = seat(&at);
    if let Some(mut sled) = world.get_mut::<Snowmobile>(machine) {
        sled.hand_over(Some(rider));
    }
    if let Ok(mut rider) = world.get_entity_mut(rider) {
        rider.insert((
            pose,
            GroundContact {
                normal: Some(*at.up()),
                ..default()
            },
        ));
        if let Some(mut steering) = rider.get_mut::<Steering>() {
            steering.velocity = Vec2::ZERO;
            steering.facing = pose.rotation;
        }
    }
}

type Placed<'a> = (&'a mut Snowmobile, &'a mut Transform, Has<ExternalMotion>);

/// Keep machines and riders together. A machine whose rider left stays where it was.
pub(super) fn place(
    mut machines: Query<Placed, Without<Player>>,
    mut riders: Query<(&mut Transform, Option<&mut GroundContact>), With<Player>>,
) {
    for (mut sled, mut machine, external) in &mut machines {
        let Some(rider) = sled.rider else { continue };
        match riders.get_mut(rider) {
            Ok((mut pose, contact)) if external => {
                *pose = seat(&machine);
                if let Some(mut contact) = contact {
                    contact.normal = sled.grounded.then_some(*machine.up());
                }
            }
            Ok((pose, contact)) => {
                *machine = on_ground(&pose, contact.as_deref());
                sled.grounded = contact.is_some_and(|contact| contact.normal.is_some());
            }
            Err(_) => sled.hand_over(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PlayerPlugin;
    use bevy::time::TimeUpdateStrategy;
    use game_core::{BoxSize, Walkable};
    use std::time::Duration;

    /// Two players who react to the same local input, one metre apart.
    fn app() -> (App, [Entity; 2]) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            PlayerPlugin::load("../../config/movement.ron").unwrap(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            20,
        )));
        for x in [0., 1.] {
            app.world_mut().spawn((
                Walkable,
                BoxSize(Vec3::new(40., 0., 40.)),
                Transform::from_xyz(x, 0., 0.),
            ));
        }
        app.update();
        let world = app.world_mut();
        let players: Vec<_> = world
            .query_filtered::<Entity, With<Player>>()
            .iter(world)
            .collect();
        (app, players.try_into().unwrap())
    }

    fn sled(app: &mut App, x: f32) -> Entity {
        app.world_mut()
            .spawn((Snowmobile::default(), Transform::from_xyz(x, 0., 0.)))
            .id()
    }

    fn toggle(app: &mut App) {
        app.world_mut().resource_mut::<RideActions>().toggle_ride = true;
        app.update();
        app.world_mut().resource_mut::<RideActions>().toggle_ride = false;
    }

    fn rider(app: &App, sled: Entity) -> Option<Entity> {
        app.world().get::<Snowmobile>(sled).unwrap().rider
    }

    #[test]
    fn one_machine_takes_one_of_two_simultaneous_riders() {
        let (mut app, players) = app();
        let only = sled(&mut app, 0.5);
        toggle(&mut app);
        let first = rider(&app, only).unwrap();
        assert!(players.contains(&first));
        app.update();
        assert_eq!(rider(&app, only), Some(first));
    }

    #[test]
    fn riders_take_the_nearest_free_machine_within_reach() {
        let (mut app, players) = app();
        let near = players.map(|player| {
            let x = app.world().get::<Transform>(player).unwrap().translation.x;
            // Put each machine on the outer side of its player.
            sled(&mut app, if x < 0.5 { x - 0.4 } else { x + 0.4 })
        });
        let far = sled(&mut app, 3.5);
        toggle(&mut app);
        assert_eq!(near.map(|id| rider(&app, id)), players.map(Some));
        assert_eq!(rider(&app, far), None);
    }

    #[test]
    fn an_external_machine_carries_its_upright_rider_and_hands_over_at_rest() {
        let (mut app, [rider, _]) = app();
        let machine = sled(&mut app, 0.);
        let lean = Transform::from_xyz(7., 3., -2.).with_rotation(
            Quat::from_rotation_arc(Vec3::Y, Vec3::new(0.2, 1., 0.1).normalize())
                * Quat::from_rotation_y(0.8),
        );
        app.world_mut()
            .entity_mut(rider)
            .insert((ExternalMotion, GroundContact::default()));
        app.world_mut().entity_mut(machine).insert((
            ExternalMotion,
            lean,
            Snowmobile {
                grounded: true,
                ..Snowmobile::ridden_by(rider)
            },
        ));
        app.update();
        let pose = *app.world().get::<Transform>(rider).unwrap();
        assert_eq!(pose.translation, lean.translation);
        assert!(pose.rotation.abs_diff_eq(Quat::from_rotation_y(0.8), 1e-5));
        // The rider becomes the source again without moving the machine.
        take_over(app.world_mut(), rider, machine);
        app.world_mut().entity_mut(rider).remove::<ExternalMotion>();
        app.world_mut()
            .entity_mut(machine)
            .remove::<ExternalMotion>();
        app.update();
        let after = *app.world().get::<Transform>(machine).unwrap();
        assert!(after.translation.distance(lean.translation) < 1e-5);
        assert!(after.rotation.abs_diff_eq(lean.rotation, 1e-5));
        assert!(app.world().get::<Snowmobile>(machine).unwrap().grounded);
    }

    #[test]
    fn a_machine_stays_behind_and_is_free_when_its_rider_disappears() {
        let (mut app, [first, second]) = app();
        let machine = sled(&mut app, 0.5);
        app.world_mut()
            .get_mut::<Snowmobile>(machine)
            .unwrap()
            .hand_over(Some(first));
        app.world_mut().resource_mut::<game_core::Actions>().drive = 1.;
        for _ in 0..10 {
            app.update();
        }
        let pose = |app: &App, id| *app.world().get::<Transform>(id).unwrap();
        let left = pose(&app, machine);
        assert_eq!(left, pose(&app, first));
        assert!(left.translation.z < -0.5);
        app.world_mut().despawn(first);
        app.insert_resource(game_core::Actions::default());
        app.update();
        assert_eq!(rider(&app, machine), None);
        assert_eq!(pose(&app, machine), left);
        app.world_mut()
            .get_mut::<Transform>(second)
            .unwrap()
            .translation = left.translation;
        toggle(&mut app);
        assert_eq!(rider(&app, machine), Some(second));
    }
}
