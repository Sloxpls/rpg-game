//! Walking and collision slice in an authored courtyard.
use bevy::prelude::*;
use game_core::{BodyKind, BoxSize, MotionRequest, Player, SteerPlayer, SurfaceMaterial};
use game_physics::{ControllerPlugin, SimulationPlugin};
use game_sessions::{
    Controls, LocalActor, RemoteControls, SessionPhase, SessionPlugin, SessionProtocol, alone,
};

const PROTOCOL: SessionProtocol = SessionProtocol::new("rpg-courtyard/session/3");

/// How close a player must be to pick up a rune stone, in metres.
const REACH: f32 = 1.8;

pub struct CourtyardPlugin;

/// A stone that hums until someone picks it up.
#[derive(Component)]
pub struct Rune;

/// What the player carries. Only exists when playing alone, like the stone itself.
#[derive(Resource, Default)]
pub struct Satchel {
    pub runes: u32,
    /// A stone is close enough to pick up.
    pub within_reach: bool,
}

impl Plugin for CourtyardPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SessionPlugin {
            protocol: PROTOCOL,
            spawn_actor,
        })
        .add_plugins((SimulationPlugin, ControllerPlugin))
        .add_systems(Startup, courtyard)
        .add_systems(OnEnter(SessionPhase::Playing), place_rune.run_if(alone))
        .add_systems(OnExit(SessionPhase::Playing), |mut commands: Commands| {
            commands.remove_resource::<Satchel>()
        })
        .add_systems(
            Update,
            (
                walk.in_set(SteerPlayer),
                pick_up.run_if(resource_exists::<Satchel>),
            ),
        );
    }
}

fn courtyard(mut commands: Commands) {
    let mut stone = |at: [f32; 3], size: [f32; 3], material: &str| {
        commands.spawn((
            Transform::from_translation(at.into()),
            BoxSize(size.into()),
            BodyKind::Static,
            SurfaceMaterial(material.into()),
        ));
    };
    stone([0., -0.5, 0.], [22., 1., 28.], "courtyard");
    for x in [-10.5, 10.5] {
        stone([x, 0.8, 0.], [1., 1.6, 28.], "stone");
    }
    for z in [-13.5, 13.5] {
        stone([0., 0.8, z], [22., 1.6, 1.], "stone");
    }
    for x in [-2.4, 2.4] {
        stone([x, 1.5, -6.], [0.85, 3., 0.85], "stone");
        stone([x, 3.2, -6.], [1.05, 0.4, 1.05], "rune");
    }
    stone([0., 0.12, -9.], [5., 0.24, 3.], "stone");
    for x in [-5., 5.] {
        stone([x, 0.42, 0.], [2.4, 0.84, 2.4], "stone");
    }
}

/// On the low platform behind the gateway.
fn place_rune(mut commands: Commands) {
    commands.init_resource::<Satchel>();
    commands.spawn((
        Rune,
        DespawnOnExit(SessionPhase::Playing),
        Transform::from_xyz(0., 0.54, -9.).with_rotation(Quat::from_rotation_y(0.6)),
        BoxSize(Vec3::new(0.3, 0.6, 0.18)),
        SurfaceMaterial("rune".into()),
    ));
}

fn pick_up(
    mut commands: Commands,
    controls: Res<Controls>,
    mut satchel: ResMut<Satchel>,
    player: Query<&Transform, With<LocalActor>>,
    runes: Query<(Entity, &Transform), With<Rune>>,
) {
    let near = player.single().ok().and_then(|player| {
        runes
            .iter()
            .find(|(_, rune)| rune.translation.distance(player.translation) < REACH)
    });
    let take = near.filter(|_| controls.interact);
    if let Some((rune, _)) = take {
        commands.entity(rune).despawn();
        satchel.runes += 1;
    }
    satchel.within_reach = near.is_some() && take.is_none();
}

fn spawn_actor(world: &mut World, slot: usize) -> Entity {
    let x = if slot == 0 {
        0.
    } else {
        (slot as f32 - 4.) * 1.15
    };
    let z = if slot == 0 { 4. } else { 6. };
    let mut actor = world.spawn((Player, Transform::from_xyz(x, 0.02, z)));
    #[cfg(feature = "desktop")]
    actor.insert(Visibility::default());
    actor.with_children(|parts| {
        for (height, size, material) in [
            (0.53, Vec3::new(0.35, 0.94, 0.24), "stone"),
            (1.1, Vec3::new(0.59, 0.72, 0.36), "cloak"),
            (1.63, Vec3::splat(0.34), "rune"),
        ] {
            parts.spawn((
                Transform::from_xyz(0., height, 0.),
                BoxSize(size),
                SurfaceMaterial(material.into()),
            ));
        }
    });
    actor.id()
}

fn walk(
    time: Res<Time>,
    actions: Res<Controls>,
    mut actors: Query<(&mut Transform, &mut MotionRequest, Option<&RemoteControls>), With<Player>>,
) {
    let dt = time.delta_secs();
    for (mut pose, mut motion, remote) in &mut actors {
        let actions = remote.map_or(*actions, |input| input.0);
        pose.rotate_y(-actions.turn * 2.4 * dt);
        let speed = if actions.sprint { 6. } else { 3.5 };
        motion.displacement = pose.forward().xz() * (actions.drive * speed * dt);
        motion.jump_speed = if actions.jump { 5. } else { 0. };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_rune_is_taken_once_from_close_by_and_is_back_in_a_new_game() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, CourtyardPlugin));
        app.finish();
        app.cleanup();
        let use_it = |app: &mut App| {
            app.world_mut().resource_mut::<Controls>().interact = true;
            app.update();
            app.world_mut().resource_mut::<Controls>().interact = false;
            app.update();
            let world = app.world_mut();
            let left = world.query::<&Rune>().iter(world).count();
            let satchel = world.resource::<Satchel>();
            (satchel.runes, left, satchel.within_reach)
        };
        let go = |app: &mut App, z: f32| {
            let world = app.world_mut();
            let mut player = world.query_filtered::<&mut Transform, With<LocalActor>>();
            player.single_mut(world).unwrap().translation = Vec3::new(0., 0.3, z);
            app.update();
        };
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(use_it(&mut app), (0, 1, false));
        go(&mut app, -7.8);
        assert!(app.world().resource::<Satchel>().within_reach);
        assert_eq!(use_it(&mut app), (1, 0, false));
        assert_eq!(use_it(&mut app), (1, 0, false));
        for phase in [SessionPhase::Menu, SessionPhase::Playing] {
            let gone = phase == SessionPhase::Menu;
            app.world_mut()
                .resource_mut::<NextState<SessionPhase>>()
                .set(phase);
            app.update();
            app.update();
            assert_eq!(app.world().contains_resource::<Satchel>(), !gone);
        }
        assert_eq!(use_it(&mut app), (0, 1, false));
    }

    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use game_core::GroundContact;
    use std::time::Duration;

    #[test]
    fn walks_jumps_and_stops_at_the_courtyard_wall_headlessly() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, CourtyardPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1. / 60.,
            )));
        app.finish();
        app.cleanup();
        for _ in 0..8 {
            app.update();
        }
        let world = app.world_mut();
        let player = world
            .query_filtered::<Entity, With<Player>>()
            .single(world)
            .unwrap();
        let position = |app: &App| app.world().get::<Transform>(player).unwrap().translation;
        assert!(world.get::<GroundContact>(player).unwrap().normal.is_some());
        app.world_mut().resource_mut::<Controls>().drive = 1.;
        for _ in 0..60 {
            app.update();
        }
        assert!((0.3..0.8).contains(&position(&app).z));
        app.world_mut().resource_mut::<Controls>().jump = true;
        app.update();
        app.world_mut().resource_mut::<Controls>().jump = false;
        for _ in 0..15 {
            app.update();
        }
        assert!(position(&app).y > 0.7);
        for _ in 0..310 {
            app.update();
        }
        assert!(
            (-12.67..-12.5).contains(&position(&app).z),
            "{:?}",
            position(&app)
        );
    }
}
