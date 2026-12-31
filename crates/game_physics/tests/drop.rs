use bevy::{mesh::MeshPlugin, prelude::*, time::TimeUpdateStrategy};
use game_core::Block;
use game_physics::SimulationPlugin;
use std::time::Duration;

#[test]
fn cube_falls_and_rests_on_the_floor() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        MeshPlugin,
        SimulationPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.finish();
    app.cleanup();

    let block = |size, dynamic| Block {
        size,
        dynamic,
        material: "sample".into(),
    };
    app.world_mut().spawn((
        block(Vec3::new(12., 0.4, 12.), false),
        Transform::from_xyz(0., -0.2, 0.),
    ));
    let cube = app
        .world_mut()
        .spawn((block(Vec3::ONE, true), Transform::from_xyz(0., 4., 0.)))
        .id();
    for frame in 1..=180 {
        app.update();
        let y = app.world().get::<Transform>(cube).unwrap().translation.y;
        if frame == 30 {
            assert!((0.5..4.0).contains(&y), "expected a falling cube at {y}");
        }
        if frame >= 150 {
            assert!((y - 0.5).abs() < 0.05, "unstable height at {frame}: {y}");
        }
    }
}
