//! Walking and collision slice in an authored courtyard.
use bevy::prelude::*;
use game_core::{BodyKind, BoxSize, MotionRequest, Player, SteerPlayer, SurfaceMaterial};
use game_physics::{ControllerPlugin, SimulationPlugin};
use game_sessions::{Controls, RemoteControls, SessionPlugin, SessionProtocol};

const PROTOCOL: SessionProtocol = SessionProtocol::new("rpg-courtyard/session/2");

pub struct CourtyardPlugin;

impl Plugin for CourtyardPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SessionPlugin {
            protocol: PROTOCOL,
            spawn_actor,
        })
        .add_plugins((SimulationPlugin, ControllerPlugin))
        .add_systems(Startup, courtyard)
        .add_systems(Update, walk.in_set(SteerPlayer));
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
