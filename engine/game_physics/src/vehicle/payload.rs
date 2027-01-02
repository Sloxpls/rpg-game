//! Weight on top of the machine's own, such as cargo or a second person.
use super::*;

/// Put this on a machine to load it, and remove it to get the empty machine back. The weight
/// counts as one point.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Payload {
    mass: f32,
    at: Vec3,
}

impl Payload {
    /// `at` is relative to the machine's origin. Forward is -Z.
    pub fn new(mass: f32, at: Vec3) -> Result<Self, String> {
        if !(0.0..=5000.).contains(&mass) {
            return Err(format!("payload must be 0 to 5000 kg, found {mass}"));
        }
        if !(at.is_finite() && at.abs().max_element() <= 10.) {
            return Err(format!("payload must be within 10 m, found {at}"));
        }
        Ok(Self { mass, at })
    }

    pub fn mass(&self) -> f32 {
        self.mass
    }
}

type Changes = Or<(Changed<Payload>, Changed<Vehicle>)>;

/// Runs after the body exists, and only when the load or the machine has changed.
pub(super) fn carry(
    mut commands: Commands,
    mut unloaded: RemovedComponents<Payload>,
    changed: Query<Entity, (With<Payload>, Changes)>,
    vehicles: Query<(&Vehicle, Option<&Payload>)>,
) {
    for entity in changed.iter().chain(unloaded.read()) {
        let Ok((vehicle, payload)) = vehicles.get(entity) else {
            continue;
        };
        let (own, center) = (vehicle.mass, vehicle.center_of_mass);
        let Payload { mass, at } = payload.copied().unwrap_or(Payload {
            mass: 0.,
            at: center,
        });
        let total = own + mass;
        let middle = (center * own + at * mass) / total;
        // Avian moves a tensor to another point, which also gives the one of the payload.
        let inertia = AngularInertia::new(vehicle.inertia)
            .tensor()
            .shifted(own, center - middle)
            .shifted(mass, at - middle);
        commands.entity(entity).insert((
            Mass(total),
            CenterOfMass(middle),
            if mass == 0. {
                AngularInertia::new(vehicle.inertia)
            } else {
                AngularInertia::from_tensor(inertia)
            },
        ));
    }
}
