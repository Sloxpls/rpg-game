//! Fuel, drive belt and damage of snowmobiles. The driver's computer measures the use, because
//! it simulates the machine. The host keeps the values, saves them and decides about repairs.
use super::{LocalWalker, Panel, action::*, items::*, places::*, world::*};
use crate::multiplayer::{SLED, SessionVehicle, SledCommands};
use bevy::{ecs::system::SystemParam, prelude::*, text::FontSize};
use game_core::ExternalMotion;
use game_network::HOST_ID;
use game_physics::{VehicleControl, VehicleState};
use game_player::Snowmobile;
use game_world::Phase;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CAN: Item = 6;
pub const BELT: Item = 7;
pub const KIT: Item = 8;
/// Belt and body are stored in hundredths of a percent.
pub const WHOLE: u32 = 10_000;
/// Millilitres in one percent of a fuel can.
const CAN_PART: u32 = 50;
/// A field repair restores half of the body.
const KIT_REPAIRS: u32 = WHOLE / 2;
/// Seconds between reports to the host.
const REPORT: f32 = 1.;
/// A single report can never claim more than this. Fuel and belt last far longer in practice.
const MOST: Sled = Sled {
    fuel: 200,
    belt: 500,
    body: WHOLE,
};
/// How close a player must be to a machine, and a machine to the service point, in metres.
const REACH: f32 = 2.5;
const YARD: f32 = 9.;

#[derive(Resource, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub tank: u32,
    idle: f32,
    full: f32,
    belt_minutes: f32,
    spin_wear: f32,
    knock: f32,
    harm: f32,
    weak: f32,
    limp: f32,
}

impl Tuning {
    pub fn load(path: &str) -> Result<Self, String> {
        let tuning: Self = game_core::read_ron(path)?;
        tuning.validate().map_err(|e| format!("{path}: {e}"))?;
        Ok(tuning)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value, min, max) in [
            ("tank", self.tank as f32, 100., 100_000.),
            ("idle", self.idle, 0., 10_000.),
            ("full", self.full, self.idle.max(0.), 10_000.),
            ("belt_minutes", self.belt_minutes, 1., 10_000.),
            ("spin_wear", self.spin_wear, 0., 10.),
            ("knock", self.knock, 1., 100.),
            ("harm", self.harm, 0., 100.),
            ("weak", self.weak, 1., 100.),
            ("limp", self.limp, 0., 1.),
        ] {
            if !(min..=max).contains(&value) {
                return Err(format!("{name} must be in {min}..={max}"));
            }
        }
        Ok(())
    }

    pub fn new_sled(&self) -> Sled {
        Sled {
            fuel: self.tank,
            belt: WHOLE,
            body: WHOLE,
        }
    }

    /// Fuel, belt and body used up in a moment of driving.
    fn usage(&self, throttle: f32, belt_speed: f32, slip: f32, knock: f32, dt: f32) -> [f32; 3] {
        let load = throttle.abs().min(1.);
        // Most of the fuel follows the engine's work, some just its throttle.
        let work = load * (0.4 + 0.6 * (belt_speed.abs() / 20.).min(1.));
        let fuel = (self.idle + (self.full - self.idle) * work) * dt / 60.;
        let belt = load * (1. + slip.abs() * self.spin_wear) * dt / (self.belt_minutes * 60.);
        let body = (knock - self.knock).max(0.) * self.harm / 100.;
        [fuel, belt * WHOLE as f32, body * WHOLE as f32]
    }

    /// Share of the engine's pull that is missing.
    fn weakness(&self, left: [f32; 3]) -> f32 {
        if left[0] <= 0. || left[1] <= 0. {
            return 1.;
        }
        let health = (left[2] / WHOLE as f32 * 100. / self.weak).clamp(0., 1.);
        (1. - self.limp) * (1. - health)
    }
}

impl Default for Tuning {
    fn default() -> Self {
        ron::from_str(include_str!("../../../../config/upkeep.ron")).expect("shipped settings")
    }
}

/// What is left of a machine: millilitres of fuel, belt and body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sled {
    pub fuel: u32,
    pub belt: u32,
    pub body: u32,
}

impl Sled {
    pub fn valid(&self) -> bool {
        self.fuel <= 100_000 && self.belt <= WHOLE && self.body <= WHOLE
    }

    fn parts(&self) -> [f32; 3] {
        [self.fuel as f32, self.belt as f32, self.body as f32]
    }

    fn wear(&mut self, used: Sled) {
        self.fuel = self.fuel.saturating_sub(used.fuel.min(MOST.fuel));
        self.belt = self.belt.saturating_sub(used.belt.min(MOST.belt));
        self.body = self.body.saturating_sub(used.body.min(MOST.body));
    }

    /// Use one carried item on this machine. Returns what remains of the item's condition.
    fn apply(&mut self, unit: Instance, tank: u32) -> Option<u8> {
        match unit.kind {
            CAN => {
                let poured = tank
                    .saturating_sub(self.fuel)
                    .min(u32::from(unit.condition) * CAN_PART);
                self.fuel += poured;
                // A can stays, full or empty. The camp fills it again.
                (poured > 0).then(|| unit.condition - poured.div_ceil(CAN_PART) as u8)
            }
            BELT if self.belt < WHOLE * 9 / 10 && unit.condition > 0 => {
                self.belt = WHOLE * u32::from(unit.condition) / 100;
                Some(0)
            }
            KIT if self.body < WHOLE && unit.condition > 0 => {
                self.body = (self.body + KIT_REPAIRS).min(WHOLE);
                Some(0)
            }
            _ => None,
        }
    }
}

impl WorldState {
    /// Service a machine at the camp or use a carried item on it. Only call on the host, with
    /// the machine within reach of the player.
    pub fn repair(
        &mut self,
        tuning: &Tuning,
        player: u64,
        at: Vec3,
        request: u64,
        machine: Option<u8>,
    ) -> bool {
        let Some(m) = self.members.get_mut(&player) else {
            return false;
        };
        if !m.accept(request) {
            return false;
        }
        let sled = machine.and_then(|id| self.sleds.get_mut(&id));
        m.success = if request as u8 == SERVICE {
            let mut changed = false;
            if target(at) == Some(Target::Service) {
                for can in m.pack.0.values_mut().filter(|u| u.kind == CAN) {
                    changed |= can.condition < 100;
                    can.condition = 100;
                }
                if let Some(sled) = sled {
                    changed |= *sled != tuning.new_sled();
                    *sled = tuning.new_sled();
                }
            }
            changed
        } else {
            let id = (request as u32) >> 8;
            let unit = m.pack.0.get(&id).copied();
            match unit
                .zip(sled)
                .map(|(u, sled)| (u, sled.apply(u, tuning.tank)))
            {
                Some((unit, Some(left))) => {
                    if unit.kind == CAN {
                        m.pack.0.get_mut(&id).unwrap().condition = left;
                    } else {
                        m.pack.0.remove(&id);
                    }
                    true
                }
                _ => false,
            }
        };
        m.success
    }
}

/// Tell the player what came of a refill or a repair.
pub(super) fn reply(m: &Member, op: u8) -> &'static str {
    match (m.success, op) {
        (true, SERVICE) => "Refuelled and repaired",
        (true, _) => "Done",
        (false, SERVICE) => "Nothing to fix. Park the sled closer",
        (false, _) => "Not needed, empty or too far from a sled",
    }
}

/// Live values of a machine that this computer simulates.
struct Meter {
    /// The host's values when they were last read.
    seen: Sled,
    left: [f32; 3],
    /// Used since the last report.
    unsent: [f32; 3],
}

#[derive(Resource, Default)]
pub(super) struct Meters {
    machines: BTreeMap<u8, Meter>,
    clock: f32,
}

/// The number of a machine in the shared state. There is only one in singleplayer.
fn number(vehicle: Option<&SessionVehicle>) -> u8 {
    vehicle.map_or(1, |vehicle| vehicle.id)
}

type Driven<'a> = (
    &'a VehicleState,
    &'a VehicleControl,
    &'a mut Snowmobile,
    Option<&'a SessionVehicle>,
);

/// Use fuel and wear down the ridden machine, after every step of its simulation.
pub(super) fn measure(
    time: Res<Time>,
    tuning: Res<Tuning>,
    world: Option<Res<WorldState>>,
    mut meters: ResMut<Meters>,
    mut machines: Query<Driven, Without<ExternalMotion>>,
) {
    let Some(world) = world else { return };
    for (state, control, mut sled, vehicle) in &mut machines {
        let id = number(vehicle);
        let Some(&seen) = world.sleds.get(&id) else {
            continue;
        };
        let meter = meters.machines.entry(id).or_insert_with(|| Meter {
            seen,
            left: seen.parts(),
            unsent: [0.; 3],
        });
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
        if sled.rider.is_some() {
            let slip = state.belt_speed - state.speed;
            let running = tuning.weakness(meter.left) < 1.;
            let mut used = tuning.usage(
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

#[derive(SystemParam)]
pub(super) struct Garage<'w, 's> {
    pub tuning: Res<'w, Tuning>,
    meters: ResMut<'w, Meters>,
    reports: ResMut<'w, SledCommands>,
    machines: Query<
        'w,
        's,
        (
            &'static Snowmobile,
            &'static Transform,
            Option<&'static SessionVehicle>,
            Has<ExternalMotion>,
        ),
    >,
}

impl Garage<'_, '_> {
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

    /// The nearest machine that a player on foot can work on.
    pub fn nearest(&self, at: Vec3) -> Option<u8> {
        let reach = if target(at) == Some(Target::Service) {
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
    fn used(&mut self, dt: f32) -> Vec<(u8, Sled)> {
        self.meters.clock += dt;
        if self.meters.clock < REPORT {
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
                used.push((id, sled));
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
    pub fn report(&mut self, session: &game_network::NetworkSession, dt: f32) {
        for (id, used) in self.used(dt) {
            let mut message = vec![SLED, id];
            for value in [used.fuel, used.belt, used.body] {
                message.extend((value.min(WHOLE) as u16).to_le_bytes());
            }
            if !session.send_command(message)
                && let Some(meter) = self.meters.machines.get_mut(&id)
            {
                for (unsent, used) in meter.unsent.iter_mut().zip(used.parts()) {
                    *unsent += used;
                }
            }
        }
    }

    /// Collect everybody's use on the host. Returns whether anything changed.
    pub fn collect(
        &mut self,
        world: &mut WorldState,
        near: impl Fn(u64, Vec3) -> bool,
        dt: f32,
    ) -> bool {
        let mut used = self.used(dt);
        for (player, message) in std::mem::take(&mut self.reports.0) {
            let &[id, a, b, c, d, e, f] = &message[..] else {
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
                used.push((id, Sled { fuel, belt, body }));
            }
        }
        let mut changed = false;
        for (id, used) in used {
            if let Some(sled) = world.sleds.get_mut(&id) {
                let before = *sled;
                sled.wear(used);
                changed |= *sled != before;
            }
        }
        changed
    }
}

/// What using the selected item does to a machine within reach.
pub(super) fn verb(kind: Item) -> Option<&'static str> {
    match kind {
        CAN => Some("Pour fuel"),
        BELT => Some("Replace drive belt"),
        KIT => Some("Repair"),
        _ => None,
    }
}

#[derive(Component)]
pub(super) struct Gauges;

pub(super) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    let drum = meshes.add(Cylinder::new(0.3, 0.88));
    let red = materials.add(Color::srgb(0.72, 0.10, 0.07));
    let steel = materials.add(Color::srgb(0.13, 0.21, 0.24));
    let wood = materials.add(Color::srgb(0.62, 0.40, 0.22));
    // Two fuel drums beside a workbench with a tool box.
    for (mesh, material, at, size) in [
        (&drum, &red, [-0.75, 0.44, 0.], [1., 1., 1.]),
        (&drum, &red, [-0.75, 0.44, 0.66], [1., 1., 1.]),
        (&cube, &steel, [-0.75, 0.93, 0.], [0.12, 0.1, 0.12]),
        (&cube, &wood, [0.45, 0.78, 0.], [1.4, 0.08, 0.7]),
        (&cube, &wood, [-0.15, 0.37, 0.], [0.1, 0.74, 0.6]),
        (&cube, &wood, [1.05, 0.37, 0.], [0.1, 0.74, 0.6]),
        (&cube, &red, [0.55, 0.95, 0.], [0.55, 0.26, 0.28]),
        (&cube, &steel, [0.55, 1.11, 0.], [0.3, 0.05, 0.05]),
    ] {
        commands.spawn((
            DespawnOnExit(Phase::Sandbox),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(SERVICE_POINT + Vec3::from(at)).with_scale(size.into()),
        ));
    }
    commands.spawn((
        DespawnOnExit(Phase::Sandbox),
        Gauges,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(18.),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.02, 0.07, 0.10, 0.91)),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            right: px(22),
            bottom: px(102),
            padding: UiRect::all(px(14)),
            ..default()
        },
    ));
}

/// Speed and the state of the machine that the local player rides or stands beside.
pub(super) fn draw(
    (world, tuning, panel, meters): (Res<WorldState>, Res<Tuning>, Res<Panel>, Res<Meters>),
    players: LocalWalker,
    machines: Query<(&Snowmobile, &Transform, Option<&SessionVehicle>)>,
    mut gauges: Query<(&mut Text, &mut TextColor, &mut Visibility), With<Gauges>>,
) {
    let (Ok((mut text, mut color, mut visible)), Ok((player, pose, _))) =
        (gauges.single_mut(), players.single())
    else {
        return;
    };
    let ridden = machines
        .iter()
        .find(|(sled, ..)| sled.rider == Some(player));
    let shown = ridden.or_else(|| {
        machines
            .iter()
            .map(|machine| (machine, machine.1.translation.distance(pose.translation)))
            .filter(|(_, distance)| *distance <= REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(machine, _)| machine)
    });
    let state = shown
        .filter(|_| !panel.open)
        .and_then(|(sled, _, vehicle)| {
            let id = number(vehicle);
            let left = match meters.machines.get(&id) {
                Some(meter) => meter.left,
                None => world.sleds.get(&id)?.parts(),
            };
            Some((sled.speed, left))
        });
    let Some((speed, [fuel, belt, body])) = state else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    let percent = |value: f32, of: u32| (value / of as f32 * 100.).ceil() as u32;
    let [fuel, belt, body] = [
        percent(fuel, tuning.tank),
        percent(belt, WHOLE),
        percent(body, WHOLE),
    ];
    let mut line = String::new();
    if ridden.is_some() {
        line = format!("{:.0} km/h\n", speed.abs() * 3.6);
    }
    line += &format!("Fuel   {fuel:3} %\nBelt   {belt:3} %\nEngine {body:3} %");
    for (bad, advice) in [
        (fuel == 0, "OUT OF FUEL. Get off and use a fuel can"),
        (belt == 0, "BELT BROKE. Get off and use a spare belt"),
        (body < tuning.weak as u32, "DAMAGED. Less power"),
    ] {
        if bad {
            line += &format!("\n{advice}");
        }
    }
    let low = fuel <= 20 || belt <= 15 || body < tuning.weak as u32;
    color.set_if_neq(TextColor(if low {
        Color::srgb(1., 0.68, 0.28)
    } else {
        Color::srgb(0.87, 0.96, 1.)
    }));
    text.set_if_neq(Text::new(line));
    visible.set_if_neq(Visibility::Inherited);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Tuning, WorldState) {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let tuning = Tuning::default();
        tuning.validate().unwrap();
        let mut world = WorldState::fresh(&defs);
        world.members.insert(1, Member::default());
        world.sleds.insert(1, tuning.new_sled());
        for (seq, id) in [(1, 9), (2, 11), (3, 13)] {
            assert!(world.carry(&defs, 1, LOCKER, Action::Take(id).request(seq)));
        }
        (tuning, world)
    }

    #[test]
    fn a_tank_lasts_a_long_drive_and_spinning_wears_the_belt() {
        let tuning = Tuning::default();
        let minutes = |used: f32, of: u32| of as f32 / used / 60.;
        let cruise = tuning.usage(1., 24., 0., 0., 1.);
        assert!((10. ..16.).contains(&minutes(cruise[0], tuning.tank)));
        assert!(minutes(cruise[1], WHOLE) > 45.);
        let spin = tuning.usage(1., 4., 4., 0., 1.);
        assert!(spin[0] < cruise[0] && spin[1] > cruise[1] * 2.);
        assert!(tuning.usage(0., 0., 0., 0., 1.)[0] > 0.);
        // Normal bumps are free. A tree at 10 m/s hurts and two or three of them cripple.
        assert_eq!(tuning.usage(1., 20., 0., 2., 1.)[2], 0.);
        let tree = tuning.usage(1., 20., 0., 10., 1.)[2] / WHOLE as f32;
        assert!((0.3..0.5).contains(&tree));
    }

    #[test]
    fn only_an_empty_tank_or_a_broken_belt_stops_the_machine() {
        let tuning = Tuning::default();
        let whole = tuning.new_sled();
        let weak = |sled: Sled| tuning.weakness(sled.parts());
        assert_eq!(weak(whole), 0.);
        assert_eq!(
            weak(Sled {
                body: 6000,
                ..whole
            }),
            0.
        );
        let broken = weak(Sled { body: 0, ..whole });
        assert!(broken > 0.3 && broken < 0.7);
        assert_eq!(weak(Sled { fuel: 0, ..whole }), 1.);
        assert_eq!(weak(Sled { belt: 0, ..whole }), 1.);
    }

    #[test]
    fn carried_items_and_the_camp_put_a_machine_right() {
        let (tuning, mut world) = world();
        let away = Vec3::new(300., 0., 0.);
        let mut seq = 3;
        let mut act = |world: &mut WorldState, action: Action, at, machine| {
            seq += 1;
            world.repair(&tuning, 1, at, action.request(seq), machine)
        };
        // Nothing to do yet, and the items stay.
        for id in [9, 11, 13] {
            assert!(!act(&mut world, Action::Use(id), away, Some(1)));
        }
        assert_eq!(world.members[&1].pack.0.len(), 3);
        world.sleds.insert(
            1,
            Sled {
                fuel: 9000,
                belt: 0,
                body: 1000,
            },
        );
        assert!(!act(&mut world, Action::Use(9), away, None));
        // Three litres fit, so two stay in the can.
        assert!(act(&mut world, Action::Use(9), away, Some(1)));
        assert_eq!(world.sleds[&1].fuel, tuning.tank);
        assert_eq!(world.members[&1].pack.0[&9].condition, 40);
        assert!(act(&mut world, Action::Use(11), away, Some(1)));
        assert!(act(&mut world, Action::Use(13), away, Some(1)));
        assert_eq!((world.sleds[&1].belt, world.sleds[&1].body), (WHOLE, 6000));
        assert_eq!(world.members[&1].pack.0.len(), 1);
        // Someone else's item or an old request does nothing.
        assert!(!act(&mut world, Action::Use(10), away, Some(1)));
        let old = Action::Service.request(1);
        assert!(!world.repair(&tuning, 1, SERVICE_POINT, old, Some(1)));

        let act = |world: &mut WorldState, at, seq| {
            world.repair(&tuning, 1, at, Action::Service.request(seq), Some(1))
        };
        assert!(!act(&mut world, away, 50));
        assert!(act(&mut world, SERVICE_POINT, 51));
        assert_eq!(world.sleds[&1], tuning.new_sled());
        assert_eq!(world.members[&1].pack.0[&9].condition, 100);
        assert!(!act(&mut world, SERVICE_POINT, 52));
    }

    #[test]
    fn bad_settings_name_the_field() {
        let good = include_str!("../../../../config/upkeep.ron");
        for (from, to, field) in [
            ("tank: 12000", "tank: 0", "tank"),
            ("limp: 0.45", "limp: 2.", "limp"),
            ("idle: 120.", "idle: 5000.", "full"),
        ] {
            assert!(good.contains(from));
            let tuning: Tuning = ron::from_str(&good.replace(from, to)).unwrap();
            assert!(tuning.validate().unwrap_err().contains(field));
        }
    }
}
