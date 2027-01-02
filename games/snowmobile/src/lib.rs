//! A kinematic snowmobile slice with its own course and driving input.
use bevy::prelude::*;
use game_core::{BodyKind, BoxSize, MotionRequest, Player, SteerPlayer, SurfaceMaterial};
use game_physics::{ControllerPlugin, SimulationPlugin};
use game_sessions::{
    Controls, LocalActor, RemoteControls, SessionPhase, SessionPlugin, SessionProtocol, alone,
};

const PROTOCOL: SessionProtocol = SessionProtocol::new("snowmobile-course/session/3");

/// How close a player must be to pick up a fuel can, in metres.
const REACH: f32 = 3.;
/// How full the tank is at the start, and how much a can adds, from 0 to 1.
const START: f32 = 0.4;
const CAN: f32 = 0.5;

pub struct CoursePlugin;

/// A fuel can with a beeping beacon.
#[derive(Component)]
pub struct FuelCan;

/// The fuel of the player. Only exists when playing alone, like the can itself.
#[derive(Resource)]
pub struct Tank {
    /// From 0 to 1.
    pub fuel: f32,
    /// A can is close enough to pick up.
    pub within_reach: bool,
}

#[derive(Component, Default)]
struct DriveSpeed(f32);

impl Plugin for CoursePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SessionPlugin {
            protocol: PROTOCOL,
            spawn_actor,
        })
        .add_plugins((SimulationPlugin, ControllerPlugin))
        .add_systems(Startup, course)
        .add_systems(OnEnter(SessionPhase::Playing), place_can.run_if(alone))
        .add_systems(OnExit(SessionPhase::Playing), |mut commands: Commands| {
            commands.remove_resource::<Tank>()
        })
        .add_systems(
            Update,
            (
                drive.in_set(SteerPlayer),
                refuel.run_if(resource_exists::<Tank>),
            ),
        );
    }
}

fn course(mut commands: Commands) {
    let mut block = |at: [f32; 3], size: [f32; 3], pitch, material: &str| {
        commands.spawn((
            Transform::from_translation(at.into()).with_rotation(Quat::from_rotation_x(pitch)),
            BoxSize(size.into()),
            BodyKind::Static,
            SurfaceMaterial(material.into()),
        ));
    };
    block([0., -0.5, -12.], [44., 1., 78.], 0., "snowpack");
    for x in [-21.5, 21.5] {
        block([x, 0.8, -12.], [1., 1.6, 78.], 0., "rock");
    }
    for z in [-50.5, 26.5] {
        block([0., 0.8, z], [44., 1.6, 1.], 0., "rock");
    }
    // The ramps meet the snow on each side and form a low crest.
    for (z, pitch) in [(-23., 0.19), (-30.85, -0.19)] {
        block([0., 0.59, z], [11., 0.34, 8.], pitch, "snowpack");
    }
    for (z, half_width) in [(-5., 5.), (-19., 6.), (-35., 6.)] {
        for x in [-half_width, half_width] {
            block([x, 0.62, z], [0.31, 1.24, 0.31], 0., "gate");
        }
    }
}

/// Off the marked course, so that the beacon helps to find it.
fn place_can(mut commands: Commands) {
    commands.insert_resource(Tank {
        fuel: START,
        within_reach: false,
    });
    commands.spawn((
        FuelCan,
        DespawnOnExit(SessionPhase::Playing),
        Transform::from_xyz(13., 0.3, -16.).with_rotation(Quat::from_rotation_y(0.5)),
        BoxSize(Vec3::new(0.45, 0.6, 0.25)),
        SurfaceMaterial("sled".into()),
        children![(
            Transform::from_xyz(0.12, 0.35, 0.),
            BoxSize(Vec3::splat(0.1)),
            SurfaceMaterial("track".into()),
        )],
    ));
}

fn refuel(
    mut commands: Commands,
    controls: Res<Controls>,
    mut tank: ResMut<Tank>,
    player: Query<&Transform, With<LocalActor>>,
    cans: Query<(Entity, &Transform), With<FuelCan>>,
) {
    let near = player.single().ok().and_then(|player| {
        cans.iter()
            .find(|(_, can)| can.translation.distance(player.translation) < REACH)
    });
    let take = near.filter(|_| controls.interact);
    if let Some((can, _)) = take {
        commands.entity(can).despawn();
        tank.fuel = (tank.fuel + CAN).min(1.);
    }
    tank.within_reach = near.is_some() && take.is_none();
}

fn spawn_actor(world: &mut World, slot: usize) -> Entity {
    let x = if slot == 0 {
        0.
    } else {
        (slot as f32 - 4.) * 1.9
    };
    let z = if slot == 0 { 7. } else { 10. };
    let mut actor = world.spawn((
        Player,
        DriveSpeed::default(),
        Transform::from_xyz(x, 0.02, z),
    ));
    #[cfg(feature = "desktop")]
    actor.insert(Visibility::default());
    actor.with_children(|parts| {
        for (at, size, material) in [
            ([0., 0.48, 0.02], [0.82, 0.36, 1.94], "sled"),
            ([0., 0.72, 0.29], [0.53, 0.20, 0.92], "track"),
            ([0., 0.61, -0.66], [0.74, 0.43, 0.72], "sled"),
            ([0., 0.22, 0.42], [0.58, 0.34, 1.34], "track"),
            ([-0.53, 0.13, -0.70], [0.15, 0.14, 1.30], "track"),
            ([0.53, 0.13, -0.70], [0.15, 0.14, 1.30], "track"),
        ] {
            parts.spawn((
                Transform::from_translation(at.into()),
                BoxSize(size.into()),
                SurfaceMaterial(material.into()),
            ));
        }
    });
    actor.id()
}

fn drive(
    time: Res<Time>,
    input: Res<Controls>,
    mut sleds: Query<(
        &mut Transform,
        &mut MotionRequest,
        &mut DriveSpeed,
        Option<&RemoteControls>,
    )>,
) {
    let dt = time.delta_secs();
    for (mut pose, mut motion, mut speed, remote) in &mut sleds {
        let input = remote.map_or(*input, |input| input.0);
        let throttle = input.drive.clamp(-1., 1.);
        let (target, acceleration) = if input.brake {
            (0., 24.)
        } else if throttle == 0. {
            (0., 3.)
        } else {
            let limit = if throttle > 0. { 14. } else { 5. };
            (throttle * limit, 8.)
        };
        let change = acceleration * dt;
        speed.0 += (target - speed.0).clamp(-change, change);
        pose.rotate_y(-input.turn.clamp(-1., 1.) * 1.65 * dt);
        motion.displacement = pose.forward().xz() * (speed.0 * dt);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_can_fills_the_tank_once_from_close_by() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, CoursePlugin));
        app.finish();
        app.cleanup();
        let use_it = |app: &mut App| {
            app.world_mut().resource_mut::<Controls>().interact = true;
            app.update();
            app.world_mut().resource_mut::<Controls>().interact = false;
            app.update();
            let world = app.world_mut();
            let left = world.query::<&FuelCan>().iter(world).count();
            (world.resource::<Tank>().fuel, left)
        };
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(use_it(&mut app), (START, 1));
        let world = app.world_mut();
        let mut player = world.query_filtered::<&mut Transform, With<LocalActor>>();
        player.single_mut(world).unwrap().translation = Vec3::new(11., 0.1, -15.);
        app.update();
        assert!(app.world().resource::<Tank>().within_reach);
        assert_eq!(use_it(&mut app), (START + CAN, 0));
        assert_eq!(use_it(&mut app), (START + CAN, 0));
    }

    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use game_core::GroundContact;
    use std::time::Duration;

    #[test]
    fn accelerates_brakes_and_reverses_with_steering_headlessly() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, CoursePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1. / 60.,
            )));
        app.finish();
        app.cleanup();
        for _ in 0..8 {
            app.update();
        }
        let world = app.world_mut();
        let sled = world
            .query_filtered::<Entity, With<Player>>()
            .single(world)
            .unwrap();
        assert!(world.get::<GroundContact>(sled).unwrap().normal.is_some());
        let position = |app: &App| app.world().get::<Transform>(sled).unwrap().translation;
        let start = position(&app);
        app.world_mut().resource_mut::<Controls>().drive = 1.;
        for _ in 0..60 {
            app.update();
        }
        let moving = position(&app);
        assert!(moving.z < start.z - 3.5);
        app.world_mut().resource_mut::<Controls>().brake = true;
        for _ in 0..40 {
            app.update();
        }
        let stopped = position(&app);
        assert!((1.0..1.6).contains(&moving.distance(stopped)));
        assert_eq!(app.world().get::<DriveSpeed>(sled).unwrap().0, 0.);
        app.insert_resource(Controls {
            drive: -1.,
            turn: 1.,
            ..default()
        });
        for _ in 0..30 {
            app.update();
        }
        let pose = app.world().get::<Transform>(sled).unwrap();
        assert!(pose.forward().x > 0.65);
        assert!(pose.translation.z > stopped.z + 0.5);
    }
}
