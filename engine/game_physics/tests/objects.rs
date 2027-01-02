//! Two copies of one object profile live their own lives.
use avian3d::prelude::{LinearVelocity, Position};
use bevy::{prelude::*, time::TimeUpdateStrategy};
use game_core::{
    BodyKind, BoxSize, SurfaceMaterial,
    object::{ObjectId, ObjectProfile},
};
use std::{path::Path, time::Duration};

#[test]
fn two_copies_of_a_profile_have_their_own_state() {
    let folder = Path::new("fixtures/objects");
    let profile = ObjectProfile::load(folder, "crate", |id| id == "wood").unwrap();
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        game_physics::SimulationPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 60.,
    )));
    app.finish();
    app.cleanup();
    let world = app.world_mut();
    world.spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(30., 1., 30.)),
        Transform::from_xyz(0., -0.5, 0.),
    ));
    let [still, pushed] = [-5., 5.].map(|x| {
        let place = Transform::from_xyz(x, 0.5, 0.);
        world.spawn((profile.instance(), place)).id()
    });
    for _ in 0..30 {
        app.update();
    }
    app.world_mut().get_mut::<LinearVelocity>(pushed).unwrap().z = 4.;
    app.world_mut()
        .get_mut::<SurfaceMaterial>(pushed)
        .unwrap()
        .0 = "painted".into();
    for _ in 0..90 {
        app.update();
    }
    let at = |id| app.world().get::<Position>(id).unwrap().0;
    assert!(at(still).distance(Vec3::new(-5., 0.4, 0.)) < 0.02);
    assert!(at(pushed).z > 0.5, "{}", at(pushed));
    assert_eq!(app.world().get::<SurfaceMaterial>(still).unwrap().0, "wood");
    app.world_mut().despawn(pushed);
    app.update();
    let world = app.world();
    assert_eq!(
        world.get::<ObjectId>(still),
        Some(&ObjectId("crate".into()))
    );
}
