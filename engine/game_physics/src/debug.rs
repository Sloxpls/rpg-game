//! The Avian-specific visualization stays inside the physics adapter.
use super::*;

pub struct ColliderDebugPlugin;

#[derive(Resource, Default)]
pub struct ShowColliders(pub bool);

impl Plugin for ColliderDebugPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShowColliders>()
            .add_plugins(PhysicsDebugPlugin)
            .add_systems(PostUpdate, configure.before(TransformSystems::Propagate));
        let mut store = app.world_mut().resource_mut::<GizmoConfigStore>();
        let (config, physics) = store.config_mut::<PhysicsGizmos>();
        config.enabled = false;
        config.depth_bias = -0.005;
        config.line.width = 3.;
        *physics = PhysicsGizmos::colliders(Color::srgb(1., 0.68, 0.07));
    }
}

fn configure(show: Res<ShowColliders>, mut store: ResMut<GizmoConfigStore>) {
    if show.is_changed() {
        store.config_mut::<PhysicsGizmos>().0.enabled = show.0;
    }
}
