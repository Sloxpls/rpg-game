//! Measures what driving uses. Guests report it and the host collects it.
use super::*;
use crate::multiplayer::{SLED, SessionVehicle, SledCommands};
use bevy::ecs::system::SystemParam;
use game_core::ExternalMotion;
use game_network::HOST_ID;
use game_physics::{Vehicle, VehicleControl, VehicleState};
use game_player::{NpcSnowmobile, Snowmobile};
use std::collections::BTreeMap;

/// Seconds between reports to the host.
const REPORT: f32 = 1.;
/// How close a machine must be to the service point, in metres.
const YARD: f32 = 9.;

/// Live values of a machine that this computer simulates.
struct Meter {
    kind: game_app::SledKind,
    /// The host's values when they were last read.
    seen: Sled,
    left: [f32; 3],
    /// Used since the last report.
    unsent: [f32; 3],
}

#[derive(Resource, Default)]
pub(crate) struct Meters {
    machines: BTreeMap<u8, Meter>,
    clock: f32,
    pub(crate) protected: bool,
}

/// The number of a machine in the shared state. There is only one in singleplayer.
pub(super) fn number(vehicle: Option<&SessionVehicle>) -> u8 {
    vehicle.map_or(1, |vehicle| vehicle.id)
}

#[cfg(feature = "debug-tools")]
pub(crate) fn request_mounted_service(
    world: &mut World,
    action: impl FnOnce(u8) -> Action,
) -> Result<(), &'static str> {
    use game_app::actors::NetworkPlay;
    use game_camera::CameraTarget;
    use game_core::Player;

    let rider = world
        .query_filtered::<Entity, (With<Player>, With<CameraTarget>)>()
        .single(world)
        .map_err(|_| "Enter Winter Valley first")?;
    let networked = world.get_resource::<NetworkPlay>().is_some();
    let machine = world
        .query::<(&Snowmobile, Option<&SessionVehicle>)>()
        .iter(world)
        .find(|(sled, vehicle)| sled.rider == Some(rider) && (vehicle.is_some() || !networked))
        .map(|(_, vehicle)| number(vehicle))
        .ok_or("Mount a sled first")?;
    let local = world
        .get_resource::<NetworkPlay>()
        .map_or(HOST_ID, |net| net.local_id);
    let state = world
        .get_resource::<WorldState>()
        .ok_or("Equipment is still loading")?;
    if state
        .garages
        .get(&machine)
        .is_some_and(|slot| slot.trial.is_some())
    {
        return Err("Test rides already have full fuel and condition");
    }
    let seq = state
        .members
        .get(&local)
        .ok_or("Equipment is still loading")?
        .ack
        .saturating_add(1);
    let mut request = world
        .get_resource_mut::<Request>()
        .ok_or("Equipment is still loading")?;
    if request.command != 0 {
        return Err("Wait for the current equipment request");
    }
    request.command = action(machine).request(seq);
    Ok(())
}

type Driven<'a> = (
    &'a VehicleState,
    &'a VehicleControl,
    Option<&'a Vehicle>,
    &'a mut Snowmobile,
    Option<&'a SessionVehicle>,
);
type Simulated = (Without<ExternalMotion>, Without<NpcSnowmobile>);

/// Use fuel and wear down the ridden machine, after every step of its simulation.
pub(in crate::gear) fn measure(
    time: Res<Time>,
    tuning: Res<Tuning>,
    world: Option<Res<WorldState>>,
    mut meters: ResMut<Meters>,
    mut machines: Query<Driven, Simulated>,
) {
    let Some(world) = world else { return };
    let protected = meters.protected;
    for (state, control, engine, mut sled, vehicle) in &mut machines {
        let id = number(vehicle);
        let Some(&seen) = world.sleds.get(&id) else {
            continue;
        };
        let slot = world.garages.get(&id);
        let kind = slot.map(|s| s.fleet.active).unwrap_or_default();
        if slot.is_some_and(|s| s.trial.is_some()) {
            sled.weakness = 0.;
            continue;
        }
        let meter = meters.machines.entry(id).or_insert_with(|| Meter {
            kind,
            seen,
            left: seen.parts(),
            unsent: [0.; 3],
        });
        if meter.kind != kind {
            *meter = Meter {
                kind,
                seen,
                left: seen.parts(),
                unsent: [0.; 3],
            };
        }
        for ((left, now), before) in meter
            .left
            .iter_mut()
            .zip(seen.parts())
            .zip(meter.seen.parts())
        {
            // More than before means fuel or repairs. Otherwise the host is only a little behind.
            *left = if now > before { now } else { left.min(now) };
        }
        meter.seen = seen;
        if protected {
            sled.weakness = 0.;
            continue;
        }
        if sled.rider.is_some() {
            let slip = state.belt_speed - state.speed;
            let running = tuning.weakness(meter.left) < 1.;
            let mut used = tuning.usage(
                engine.map_or(1., |engine| tuning.thirst(engine.power())),
                control.throttle,
                state.belt_speed,
                slip,
                state.knock,
                time.delta_secs(),
            );
            if !running {
                (used[0], used[1]) = (0., 0.);
            }
            for ((left, unsent), used) in meter.left.iter_mut().zip(&mut meter.unsent).zip(used) {
                let used = used.min(*left);
                *left -= used;
                *unsent += used;
            }
        }
        sled.weakness = tuning.weakness(meter.left);
    }
}

type Serviced<'a> = (
    &'a Snowmobile,
    &'a Transform,
    Option<&'a SessionVehicle>,
    Has<ExternalMotion>,
);

#[derive(SystemParam)]
pub(in crate::gear) struct Garage<'w, 's> {
    pub tuning: Res<'w, Tuning>,
    meters: ResMut<'w, Meters>,
    reports: ResMut<'w, SledCommands>,
    machines: Query<'w, 's, Serviced<'static>, Without<NpcSnowmobile>>,
}

impl Garage<'_, '_> {
    pub fn ridden(&self, rider: Entity, networked: bool) -> Option<u8> {
        self.machines
            .iter()
            .find(|(sled, _, vehicle, _)| {
                sled.rider == Some(rider) && (vehicle.is_some() || !networked)
            })
            .map(|(_, _, vehicle, _)| number(vehicle))
    }

    /// The price of a workshop repair for the machine that a player at this place would get.
    pub fn quote(&self, world: &WorldState, at: Vec3) -> Option<u32> {
        let id = self.nearest(at, true)?;
        let trial = |slot: &crate::gear::dealer::Slot| slot.trial.is_some();
        if world.garages.get(&id).is_some_and(trial) {
            return None;
        }
        self.tuning.price(world.sleds.get(&id)?)
    }

    #[cfg(test)]
    pub fn gauges(&self, id: u8) -> Option<[f32; 3]> {
        self.meters.left(id)
    }

    /// Read the gauges again after a repair. Wear that is still unsent stays subtracted.
    pub fn settle(&mut self, world: &WorldState) {
        for (id, meter) in &mut self.meters.machines {
            let active = world
                .garages
                .get(id)
                .map(|slot| slot.fleet.active)
                .unwrap_or_default();
            if let Some(&sled) = world.sleds.get(id)
                && meter.kind == active
            {
                meter.left = sled.parts();
                for (left, unsent) in meter.left.iter_mut().zip(meter.unsent) {
                    *left = (*left - unsent).max(0.);
                }
                meter.seen = sled;
            }
        }
    }

    /// Every machine with the session number of its owner.
    pub fn owners(&self, networked: bool) -> BTreeMap<u8, u64> {
        self.machines
            .iter()
            .filter(|(_, _, vehicle, _)| vehicle.is_some() || !networked)
            .map(|(_, _, vehicle, _)| {
                let owner = vehicle.map_or(HOST_ID, |vehicle| vehicle.owner());
                (number(vehicle), owner)
            })
            .collect()
    }

    /// Sales require the owner's empty machine in the service yard. A test ride may
    /// replace the player's current ride, but can never displace another rider.
    pub fn own(&self, actor: Entity, owner: u64, at: Vec3, trial: bool) -> Option<u8> {
        self.machines.iter().find_map(|(sled, pose, vehicle, _)| {
            let mine = vehicle.map_or(HOST_ID, |v| v.owner()) == owner;
            let available = if trial {
                sled.rider.is_none_or(|r| r == actor)
            } else {
                sled.rider.is_none() && pose.translation.distance(at) <= YARD
            };
            (mine && available).then(|| number(vehicle))
        })
    }

    /// The nearest machine that a player on foot can work on.
    pub fn nearest(&self, at: Vec3, workshop: bool) -> Option<u8> {
        let reach = if workshop || camp(at) == Some(Target::Service) {
            YARD
        } else {
            REACH
        };
        self.machines
            .iter()
            .map(|(_, pose, vehicle, _)| (number(vehicle), pose.translation.distance(at)))
            .filter(|(_, distance)| *distance <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    /// The use measured here since the last report, once a second.
    fn used(&mut self, dt: f32, flush: bool) -> Vec<(u8, game_app::SledKind, Sled)> {
        self.meters.clock += dt;
        if !flush && self.meters.clock < REPORT {
            return vec![];
        }
        self.meters.clock = 0.;
        let mut used = vec![];
        for (&id, meter) in &mut self.meters.machines {
            let [fuel, belt, body] = meter.unsent.each_mut().map(|unsent| {
                let whole = unsent.floor();
                *unsent -= whole;
                whole as u32
            });
            let sled = Sled { fuel, belt, body };
            if sled != default() {
                used.push((id, meter.kind, sled));
            }
        }
        // A machine that someone else simulates now starts again from the host's values.
        let machines = &self.machines;
        self.meters.machines.retain(|id, _| {
            machines
                .iter()
                .any(|(_, _, vehicle, external)| !external && number(vehicle) == *id)
        });
        used
    }

    /// Tell the host what this guest's machine has used.
    pub fn report(&mut self, session: &game_network::NetworkSession, dt: f32, flush: bool) -> bool {
        let mut sent = true;
        for (id, kind, used) in self.used(dt, flush) {
            let mut message = vec![SLED, id, kind as u8];
            for value in [used.fuel, used.belt, used.body] {
                message.extend((value.min(WHOLE) as u16).to_le_bytes());
            }
            if !session.send_command(message) {
                sent = false;
                if let Some(meter) = self.meters.machines.get_mut(&id) {
                    for (unsent, used) in meter.unsent.iter_mut().zip(used.parts()) {
                        *unsent += used;
                    }
                }
            }
        }
        sent
    }

    /// Collect everybody's use on the host. Returns whether anything changed.
    pub fn collect(
        &mut self,
        world: &mut WorldState,
        near: impl Fn(u64, Vec3) -> bool,
        dt: f32,
        flush: bool,
    ) -> bool {
        let mut used = self.used(dt, flush);
        for (player, message) in std::mem::take(&mut self.reports.0) {
            let &[id, kind, a, b, c, d, e, f] = &message[..] else {
                continue;
            };
            // The report can arrive just after its sender stepped off.
            let at = self
                .machines
                .iter()
                .find(|(_, _, vehicle, _)| number(*vehicle) == id);
            if at.is_some_and(|(_, pose, ..)| near(player, pose.translation)) {
                let [fuel, belt, body] =
                    [[a, b], [c, d], [e, f]].map(|v| u32::from(u16::from_le_bytes(v)));
                if let Some(kind) = game_app::SledKind::ALL.get(kind as usize) {
                    used.push((id, *kind, Sled { fuel, belt, body }));
                }
            }
        }
        let mut changed = false;
        for (id, kind, used) in used {
            let Some(slot) = world.garages.get_mut(&id) else {
                continue;
            };
            let condition = if slot.fleet.active == kind {
                world.sleds.get_mut(&id)
            } else {
                slot.fleet.parked.get_mut(&kind)
            };
            if let Some(sled) = condition {
                let before = *sled;
                sled.wear(used);
                changed |= *sled != before;
            }
        }
        changed
    }
}

impl Meters {
    /// What is left of a machine that this computer simulates.
    pub(super) fn left(&self, id: u8) -> Option<[f32; 3]> {
        self.machines.get(&id).map(|meter| meter.left)
    }
}
