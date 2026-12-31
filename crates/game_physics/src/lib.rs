use avian3d::prelude::*;
use bevy::prelude::*;
use game_core::Block;

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .add_systems(PreUpdate, attach_bodies);
    }
}

fn attach_bodies(mut commands: Commands, blocks: Query<(Entity, &Block), Added<Block>>) {
    for (entity, block) in &blocks {
        let body = if block.dynamic {
            RigidBody::Dynamic
        } else {
            RigidBody::Static
        };
        let s = block.size;
        commands
            .entity(entity)
            .insert((body, Collider::cuboid(s.x, s.y, s.z)));
    }
}
