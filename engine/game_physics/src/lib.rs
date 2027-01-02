use avian3d::prelude::*;
use bevy::prelude::*;
use game_core::{
    BodyKind, BoxSize,
    terrain::{Surface, Terrain},
};

#[cfg(feature = "debug-tools")]
pub mod debug;

#[cfg(test)]
mod contacts;
mod controller;
mod queries;
pub use controller::{ControllerPlugin, LimitPlayerMotion};
mod settings;
mod vehicle;
pub use queries::{Hit, SceneQuery};
pub use settings::PhysicsSettings;
pub use vehicle::{
    DriveVehicles, Ground, GroundCover, Payload, Vehicle, VehicleControl, VehiclePlugin,
    VehicleState,
};

#[derive(PhysicsLayer, Clone, Copy, Debug, Default)]
enum Layer {
    #[default]
    World,
    Prop,
    Zone,
    Walker,
    Vehicle,
}

fn layers(body: &BodyKind) -> CollisionLayers {
    match body {
        BodyKind::Static => {
            CollisionLayers::new(Layer::World, [Layer::Prop, Layer::Walker, Layer::Vehicle])
        }
        BodyKind::Dynamic => CollisionLayers::new(
            Layer::Prop,
            [
                Layer::World,
                Layer::Prop,
                Layer::Zone,
                Layer::Walker,
                Layer::Vehicle,
            ],
        ),
    }
}

/// Static terrain in chunk-local coordinates. The caller owns its transform and lifetime.
pub fn terrain_surface(vertices: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> impl Bundle {
    (
        RigidBody::Static,
        Collider::trimesh(vertices, triangles),
        layers(&BodyKind::Static),
    )
}

/// A height field would need less memory, but Avian 0.8 casts spheres through it, so that the
/// camera ends up under the ground. `tests/terrain.rs` checks such casts.
fn attach_terrain(mut commands: Commands, grounds: Query<(Entity, &Terrain), Added<Terrain>>) {
    for (entity, Terrain(map)) in &grounds {
        let count = map.patches();
        for patch in (0..count.y).flat_map(|z| (0..count.x).map(move |x| UVec2::new(x, z))) {
            let Surface { points, faces, .. } = map.patch(patch, 1, [1; 4]);
            commands.spawn((
                ChildOf(entity),
                Transform::IDENTITY,
                terrain_surface(points, faces),
            ));
        }
    }
}

pub struct SimulationPlugin;

/// Spawn descriptor for non-blocking static boxes that detect dynamic props.
#[derive(Component)]
pub struct TriggerZone;

/// Translation in metres per second for a kinematic box.
#[derive(Component)]
pub struct MovingPlatform(pub Vec3);

#[derive(Message, Debug, PartialEq)]
pub struct TriggerChange {
    pub zone: Entity,
    pub other: Entity,
    pub entered: bool,
}

/// Spawn-time contact coefficients, independent of the visible material.
#[derive(Component, Clone, Copy)]
pub struct ContactSurface {
    friction: f32,
    restitution: f32,
}

impl ContactSurface {
    pub fn new(friction: f32, restitution: f32) -> Option<Self> {
        (friction.is_finite() && friction >= 0. && (0.0..=1.).contains(&restitution)).then_some(
            Self {
                friction,
                restitution,
            },
        )
    }
}

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .add_message::<TriggerChange>()
            .add_systems(FixedPostUpdate, report_triggers)
            .add_systems(PreUpdate, (attach_bodies, attach_terrain));
    }
}

fn report_triggers(
    zones: Query<(), With<TriggerZone>>,
    mut starts: MessageReader<CollisionStart>,
    mut ends: MessageReader<CollisionEnd>,
    mut changes: MessageWriter<TriggerChange>,
) {
    for (a, b, entered) in starts
        .read()
        .map(|e| (e.collider1, e.collider2, true))
        .chain(ends.read().map(|e| (e.collider1, e.collider2, false)))
    {
        for (zone, other) in [(a, b), (b, a)] {
            if zones.contains(zone) {
                changes.write(TriggerChange {
                    zone,
                    other,
                    entered,
                });
            }
        }
    }
}

fn attach_bodies(
    mut commands: Commands,
    blocks: Query<(Entity, &BoxSize, &BodyKind), Without<RigidBody>>,
    zones: Query<(), With<TriggerZone>>,
    surfaces: Query<&ContactSurface>,
    platforms: Query<&MovingPlatform>,
) {
    for (entity, size, kind) in &blocks {
        let body = if *kind == BodyKind::Dynamic {
            RigidBody::Dynamic
        } else {
            RigidBody::Static
        };
        let s = size.0;
        let mut block = commands.entity(entity);
        block.insert(Collider::cuboid(s.x, s.y, s.z));
        if zones.contains(entity) {
            block.insert((
                RigidBody::Static,
                CollisionLayers::new(Layer::Zone, Layer::Prop),
                Sensor,
                CollisionEventsEnabled,
            ));
        } else {
            if let Ok(platform) = platforms.get(entity) {
                block.insert((
                    RigidBody::Kinematic,
                    LinearVelocity(platform.0),
                    layers(&BodyKind::Static),
                ));
            } else {
                block.insert((body, layers(kind)));
            }
            if let Ok(surface) = surfaces.get(entity) {
                block.insert((
                    Friction::new(surface.friction),
                    Restitution::new(surface.restitution),
                ));
            }
        }
    }
}

#[test]
fn layer_matrix_ignores_world_pairs_but_allows_props() {
    let terrain = layers(&BodyKind::Static);
    let prop = layers(&BodyKind::Dynamic);
    assert!(!terrain.interacts_with(terrain));
    assert!(terrain.interacts_with(prop) && prop.interacts_with(terrain));
    assert!(prop.interacts_with(prop));
    assert!(!prop.interacts_with(CollisionLayers::NONE));
}
