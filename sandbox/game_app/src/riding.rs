//! Connects ridden machines to the engine's vehicle simulation.
use bevy::prelude::*;
use game_core::ExternalMotion;
use game_physics::{DriveVehicles, Vehicle, VehicleControl, VehiclePlugin, VehicleState};
use game_player::Snowmobile;

/// Simulates every `Snowmobile` that no other computer supplies.
pub struct RidingPlugin(Vehicle);

impl RidingPlugin {
    pub fn load(path: &str) -> Result<Self, String> {
        Vehicle::load(path).map(Self)
    }
}

#[derive(Resource)]
struct Model(Vehicle);

impl Plugin for RidingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(VehiclePlugin)
            .insert_resource(Model(self.0.clone()))
            .add_systems(
                FixedUpdate,
                (
                    (equip, control).chain().before(DriveVehicles),
                    report.after(DriveVehicles),
                ),
            );
    }
}

type New = (With<Snowmobile>, Without<Vehicle>);

fn equip(mut commands: Commands, model: Res<Model>, new: Query<Entity, New>) {
    for machine in &new {
        commands.entity(machine).insert(model.0.clone());
    }
}

fn control(mut machines: Query<(&Snowmobile, &mut VehicleControl)>) {
    for (sled, mut control) in &mut machines {
        *control = VehicleControl {
            throttle: sled.throttle,
            brake: sled.brake,
            steer: sled.ski_angle,
            lean: (sled.ski_angle / 0.25).clamp(-1., 1.),
            parked: sled.rider.is_none(),
        };
    }
}

fn report(mut machines: Query<(&VehicleState, &mut Snowmobile), Without<ExternalMotion>>) {
    for (state, mut sled) in &mut machines {
        sled.grounded = state.contacts > 0;
        sled.speed = state.speed;
        sled.slip = state.belt_speed - if sled.grounded { state.speed } else { 0. };
        sled.sink = state.sink.iter().copied().fold(0., f32::max);
        // The model lists the left and right ski first.
        sled.skis = [0, 1].map(|ski| state.runners.get(ski).copied().unwrap_or(0.));
    }
}
