//! The physics body of a machine: when it is simulated, parked, or moved from outside.
use super::*;
use game_core::ExternalMotion;

/// A parked machine becomes immovable after this many seconds at rest.
const SETTLE: f32 = 0.5;

pub(super) fn notice_moves(mut vehicles: Query<(&Transform, &mut VehicleState)>) {
    for (pose, mut state) in &mut vehicles {
        if state.shown.is_some_and(|shown| shown != *pose) {
            state.moved = Some(*pose);
        }
    }
}

pub(super) fn apply_moves(mut vehicles: Query<(&mut Transform, &mut VehicleState)>) {
    for (mut pose, mut state) in &mut vehicles {
        if let Some(moved) = state.moved.take() {
            *pose = moved;
        }
    }
}

pub(super) fn remember_shown(mut vehicles: Query<(&Transform, &mut VehicleState)>) {
    for (pose, mut state) in &mut vehicles {
        state.shown = Some(*pose);
    }
}

type NeedsBody = Or<(Without<RigidBody>, Changed<Vehicle>)>;

pub(super) fn attach(mut commands: Commands, new: Query<(Entity, &Vehicle), NeedsBody>) {
    for (entity, vehicle) in &new {
        commands.entity(entity).insert((
            RigidBody::Kinematic,
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
            vehicle.collider(),
            CollisionLayers::new(Layer::Vehicle, [Layer::World, Layer::Prop, Layer::Vehicle]),
            Friction::new(0.15),
            Restitution::new(0.05),
            Mass(vehicle.mass),
            CenterOfMass(vehicle.center_of_mass),
            AngularInertia::new(vehicle.inertia),
            (NoAutoMass, NoAutoCenterOfMass, NoAutoAngularInertia),
            AngularDamping(0.4),
            SleepingDisabled,
        ));
    }
}

pub(super) fn solids() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([Layer::World, Layer::Prop])
}

type Body<'a> = (
    Entity,
    &'a RigidBody,
    &'a Transform,
    &'a VehicleControl,
    &'a mut VehicleState,
    Has<ExternalMotion>,
);

/// Simulate driven machines, follow external ones and let parked ones stand still, even
/// where no terrain is loaded.
pub(super) fn choose_body(
    mut commands: Commands,
    time: Res<Time>,
    spatial: SpatialQuery,
    mut vehicles: Query<Body, With<Vehicle>>,
) {
    for (entity, body, pose, control, mut state, external) in &mut vehicles {
        let lost = || {
            let above = pose.translation + Vec3::Y * 2.;
            spatial
                .cast_ray(above, Dir3::NEG_Y, 60., true, &solids())
                .is_none()
        };
        let wanted = if external {
            RigidBody::Kinematic
        } else if control.parked && (state.rest >= SETTLE || lost()) {
            RigidBody::Static
        } else {
            RigidBody::Dynamic
        };
        state.rest = if control.parked && !external && state.speed.abs() < 0.15 {
            state.rest + time.delta_secs()
        } else {
            0.
        };
        if *body == wanted {
            continue;
        }
        let mut entity = commands.entity(entity);
        // A machine changes hands or starts at rest.
        entity.insert((wanted, LinearVelocity::ZERO, AngularVelocity::ZERO));
        if wanted == RigidBody::Dynamic {
            entity.insert(TransformInterpolation);
        } else {
            entity.remove_with_requires::<TransformInterpolation>();
            (state.speed, state.belt_speed, state.contacts) = (0., 0., 0);
            state.runners.clear();
            state.pressed.clear();
        }
        (state.knock, state.velocity) = (0., None);
        if wanted == RigidBody::Static {
            // The rider has had time to tramp down the snow around the track.
            state.trench = 0.;
        }
    }
}
