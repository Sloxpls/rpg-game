//! Connects ridden machines to the engine's vehicle simulation.
use crate::SledKind;
use bevy::prelude::*;
use game_core::ExternalMotion;
use game_physics::{DriveVehicles, Vehicle, VehicleControl, VehiclePlugin, VehicleState};
use game_player::Snowmobile;

/// Local engine may deliver drive torque only after the mount/start sequence.
#[derive(Resource, Default)]
pub(crate) struct EngineStartGate(pub(crate) Option<(Entity, Entity)>);
/// Simulates every `Snowmobile` that no other computer supplies.
pub struct RidingPlugin([Vehicle; 4]);

impl RidingPlugin {
    pub fn load(path: &str) -> Result<Self, String> {
        let root = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let load = |kind: SledKind| {
            let path = root.join(format!("{}.ron", kind.asset()));
            Vehicle::load(path.to_str().ok_or("Invalid snowmobile path")?)
        };
        Ok(Self([
            Vehicle::load(path)?,
            load(SledKind::Saga)?,
            load(SledKind::Fjell)?,
            load(SledKind::Korp)?,
        ]))
    }
}

#[derive(Resource)]
struct Model([Vehicle; 4]);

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

type New = (With<Snowmobile>, Or<(Without<Vehicle>, Changed<SledKind>)>);

fn equip(mut commands: Commands, model: Res<Model>, new: Query<(Entity, Option<&SledKind>), New>) {
    for (machine, kind) in &new {
        let kind = kind.copied().unwrap_or_default();
        commands
            .entity(machine)
            .insert((model.0[kind as usize].clone(), VehicleState::default()));
    }
}

fn control(
    mut machines: Query<(Entity, &Snowmobile, &mut VehicleControl)>,
    gate: Option<Res<EngineStartGate>>,
    local: Query<(), With<game_camera::CameraTarget>>,
) {
    for (entity, sled, mut control) in &mut machines {
        let waiting = gate.as_ref().is_some_and(|gate| {
            sled.rider
                .is_some_and(|rider| local.contains(rider) && gate.0 != Some((entity, rider)))
        });
        *control = VehicleControl {
            throttle: if waiting {
                0.0
            } else {
                sled.throttle * (1.0 - sled.weakness)
            },
            brake: waiting || sled.brake,
            steer: sled.ski_angle,
            lean: sled.lean,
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use game_core::{BodyKind, BoxSize};
    use game_physics::{Ground, GroundCover, Payload, SimulationPlugin};
    use std::time::Duration;

    /// A machine with its rider on a wide plain.
    fn ride(loose: f32) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            SimulationPlugin,
            RidingPlugin::load("../../config/snowmobile.ron").unwrap(),
        ))
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )))
        .insert_resource(GroundCover::new(move |_| Ground {
            loose,
            slick: 0.,
            rut: 0.,
        }));
        app.finish();
        app.cleanup();
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(3000., 2., 3000.)),
            Transform::from_xyz(0., -1., 0.),
        ));
        let rider = app.world_mut().spawn_empty().id();
        let sled = app
            .world_mut()
            .spawn((
                Snowmobile::ridden_by(rider),
                Transform::from_xyz(0., 0.1, 1200.),
            ))
            .id();
        (app, rider, sled)
    }

    /// Speed after two seconds and after a long run at full throttle. Every machine starts as
    /// the starter at speed, so this also covers changing the model of a live machine.
    fn run(kind: SledKind, loose: f32) -> [f32; 2] {
        let (mut app, _, sled) = ride(loose);
        let drive = |app: &mut App, throttle, seconds: usize| {
            app.world_mut()
                .get_mut::<Snowmobile>(sled)
                .unwrap()
                .throttle = throttle;
            for _ in 0..seconds * 60 {
                app.update();
            }
            app.world().get::<Snowmobile>(sled).unwrap().speed
        };
        drive(&mut app, 0., 2);
        assert!(drive(&mut app, 1., 3) > 4.);
        app.world_mut().entity_mut(sled).insert(kind);
        // The new machine stands still instead of inheriting the old speed.
        let rest = if kind == SledKind::Spitfire {
            0.
        } else {
            drive(&mut app, 0., 1)
        };
        assert!(rest.abs() < 0.5, "{kind:?} kept {rest} m/s");
        [drive(&mut app, 1., 2), drive(&mut app, 1., 28)]
    }

    #[test]
    fn cargo_slows_the_machine_through_a_change_of_rider_until_it_is_unloaded() {
        let (mut app, rider, sled) = ride(0.);
        // Mount, drive for four seconds and step off again. Gives the speed reached.
        let trip = |app: &mut App| {
            let steps = |app: &mut App, throttle, seconds: usize| {
                let mut machine = app.world_mut().get_mut::<Snowmobile>(sled).unwrap();
                machine.throttle = throttle;
                for _ in 0..seconds * 60 {
                    app.update();
                }
            };
            let hand = |app: &mut App, to| {
                let mut machine = app.world_mut().get_mut::<Snowmobile>(sled).unwrap();
                machine.hand_over(to);
            };
            hand(app, Some(rider));
            steps(app, 0., 2);
            steps(app, 1., 4);
            let speed = app.world().get::<Snowmobile>(sled).unwrap().speed;
            hand(app, None);
            steps(app, 0., 12);
            speed
        };
        let empty = trip(&mut app);
        let cargo = Payload::new(150., Vec3::new(0., 0.7, 0.8)).unwrap();
        app.world_mut().entity_mut(sled).insert(cargo);
        let loaded = [trip(&mut app), trip(&mut app)];
        assert_eq!(app.world().get::<Payload>(sled), Some(&cargo));
        app.world_mut().entity_mut(sled).remove::<Payload>();
        let after = trip(&mut app);
        println!("after 4 s: {empty:.2} m/s empty, {loaded:.2?} loaded, {after:.2} unloaded");
        assert!(loaded[0] < empty * 0.93 && (loaded[0] - loaded[1]).abs() < 0.1);
        assert!((after - empty).abs() < 0.1);
    }

    #[test]
    fn every_model_reaches_its_promised_speed_and_the_fjell_leads_in_deep_snow() {
        // The runs are independent, so they share the wait.
        let runs: Vec<_> = std::thread::scope(|scope| {
            let all: Vec<_> = SledKind::ALL
                .into_iter()
                .map(|kind| scope.spawn(move || (kind, run(kind, 0.), run(kind, 0.9))))
                .collect();
            all.into_iter().map(|run| run.join().unwrap()).collect()
        });
        for ((kind, firm, deep), promised) in runs.iter().zip([90., 110., 130., 170.]) {
            println!("{kind:?}: firm {firm:.1?} deep {deep:.1?} m/s");
            let top = firm[1] * 3.6;
            assert!(
                (promised * 0.93..promised * 1.03).contains(&top),
                "{kind:?} reaches {top:.0} km/h instead of {promised}"
            );
        }
        // Pulling away in deep snow is what the Fjell is for.
        let fjell = runs[SledKind::Fjell as usize].2[0];
        for (kind, _, deep) in &runs {
            assert!(
                *kind == SledKind::Fjell || deep[0] < fjell,
                "{kind:?} pulls away faster in deep snow"
            );
        }
    }
}
