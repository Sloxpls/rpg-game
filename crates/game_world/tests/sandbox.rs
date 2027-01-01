use bevy::{prelude::*, state::app::StatesPlugin};
use game_core::{BodyKind, Phase, read_ron};
use game_world::{Area, WorldPlugin};

#[test]
fn loads_and_unloads_without_a_window() {
    let area: Area = read_ron("../../content/areas/test.ron").unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(area)
        .add_plugins(WorldPlugin);
    app.update();
    app.update();
    let world = app.world_mut();
    assert_eq!(world.resource::<State<Phase>>().get(), &Phase::Sandbox);
    let mut blocks = world.query::<&BodyKind>();
    assert!(blocks.iter(world).any(|b| *b == BodyKind::Dynamic));
    assert!(blocks.iter(world).any(|b| *b == BodyKind::Static));
    world.resource_mut::<NextState<Phase>>().set(Phase::Loading);
    app.update();
    assert_eq!(blocks.iter(app.world()).count(), 0);
}
