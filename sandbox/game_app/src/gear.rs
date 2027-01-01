//! Winter Valley equipment and contextual interaction.
pub(crate) mod fishing;
mod grid;
mod icons;
pub(crate) mod inventory;
pub(crate) mod model;
mod shop;
pub(crate) mod sled;
mod slots;
mod state;
mod tackle;
mod view;

use crate::multiplayer::{EQUIPMENT, EquipmentCommands};
use bevy::prelude::*;
use game_app::actors::{NetworkPlay, SessionPlayer};
use game_camera::CameraTarget;
use game_network::HOST_ID;
use game_player::{RideActions, Snowmobiles};
use game_world::Phase;
use model::*;
use std::path::PathBuf;

pub struct GearPlugin;
impl Plugin for GearPlugin {
    fn build(&self, app: &mut App) {
        if !cfg!(test) {
            app.insert_resource(SaveFolder("saves".into()));
        }
        app.init_resource::<grid::Icons>()
            .init_resource::<sled::Tuning>()
            .init_resource::<sled::Meters>()
            .add_systems(
                FixedUpdate,
                sled::measure
                    .after(game_physics::DriveVehicles)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                Last,
                close
                    .run_if(on_message::<AppExit>)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                OnEnter(Phase::Sandbox),
                (begin, view::spawn, sled::spawn, tackle::spawn, grid::load),
            )
            .add_systems(
                PreUpdate,
                input
                    .in_set(game_core::ClaimActions)
                    .after(game_core::ReadActions)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                PostUpdate,
                (
                    sync,
                    view::draw,
                    sled::draw,
                    view::holes,
                    tackle::animate,
                    grid::draw,
                    view::preview,
                )
                    .chain()
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(OnExit(Phase::Sandbox), (close, end).chain());
    }
}
#[derive(Resource)]
pub(crate) struct SaveFolder(pub PathBuf);
/// The open world save, for features that keep their own file beside it. Missing on a guest and
/// when nothing may be saved.
#[derive(Resource)]
pub(crate) struct WorldFile {
    pub path: PathBuf,
    /// The world started now, so files left beside it belong to an earlier one.
    pub fresh: bool,
}
/// The local player's pending action, kept until the host acknowledges it.
#[derive(Resource, Default)]
struct Request {
    command: u64,
    sent: bool,
}
#[derive(Default, Resource)]
pub(crate) struct Panel {
    ui: inventory::Controls,
    grid: grid::Grid,
    lakes: crate::wilds::lakes::Lakes,
    pub(crate) open: bool,
    notice: String,
    save_error: bool,
    store: state::Store,
    /// Seconds since wear was last saved and sent.
    unsaved: f32,
    unsent: f32,
    /// Guests have not heard of the latest wear.
    stale: bool,
    cached: std::sync::Arc<[u8]>,
}
fn begin(
    mut commands: Commands,
    defs: Res<Catalog>,
    net: Option<Res<NetworkPlay>>,
    folder: Option<Res<SaveFolder>>,
) {
    let mut panel = Panel::default();
    let mut camp = Camp::fresh(&defs);
    if let Some(dir) = folder
        && net.as_ref().is_none_or(|n| n.authoritative)
    {
        let solo = net.is_none();
        let path = dir.0.join(if solo {
            "winter-solo.ron"
        } else {
            "winter-host.ron"
        });
        let legacy = dir.0.join("winter-gear.ron");
        match state::Store::open(&path, solo.then_some(legacy.as_path()), &defs) {
            Ok((store, loaded)) => {
                if store.recovered {
                    panel.notice = "Backup restored. Damaged save preserved.".into();
                }
                commands.insert_resource(WorldFile {
                    path: path.clone(),
                    fresh: store.fresh,
                });
                panel.store = store;
                camp = loaded;
            }
            Err(e) => {
                warn!("Cannot open world: {e}");
                panel.save_error = true;
            }
        }
    }
    commands.insert_resource(camp);
    commands.insert_resource(panel);
    commands.insert_resource(Request::default());
}
/// Save the wear that no other change has saved yet.
fn close(camp: Option<Res<Camp>>, panel: Option<ResMut<Panel>>, defs: Res<Catalog>) {
    let (Some(camp), Some(mut panel)) = (camp, panel) else {
        return;
    };
    if panel.store.worn && !panel.save_error {
        panel.store.dirty = true;
        if let Err(e) = panel.store.flush(&camp, &defs) {
            warn!("Cannot save world: {e}");
        }
    }
}
fn end(mut commands: Commands) {
    commands.insert_resource(sled::Meters::default());
    commands.remove_resource::<Camp>();
    commands.remove_resource::<WorldFile>();
    commands.remove_resource::<Panel>();
    commands.remove_resource::<Request>();
}
type LocalWalker<'w, 's> =
    Query<'w, 's, (Entity, &'static Transform, Option<&'static SessionPlayer>), With<CameraTarget>>;
fn nearby(pose: &Transform, riding: bool) -> Option<Target> {
    if riding {
        None
    } else {
        target(pose.translation)
    }
}
/// The bag that the backpack is shown together with.
fn beside<'a>(at: Option<Target>, camp: &'a Camp, defs: &'a Catalog) -> Option<&'a Bag> {
    match at {
        Some(Target::Chest) => Some(&camp.chest),
        Some(Target::Shop) => Some(defs.stock()),
        _ => None,
    }
}
fn input(
    keys: Res<ButtonInput<KeyCode>>,
    devices: inventory::Devices,
    mut ride: ResMut<RideActions>,
    (players, machines): (LocalWalker, Snowmobiles),
    (camp, defs): (Res<Camp>, Res<Catalog>),
    (mut panel, mut request): (ResMut<Panel>, ResMut<Request>),
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    #[cfg(feature = "debug-tools")]
    if debug.is_some_and(|d| d.console || d.flying) {
        return;
    }
    let Ok((player, pose, id)) = players.single() else {
        return;
    };
    let Some(me) = camp.members.get(&id.map_or(HOST_ID, |p| p.0)) else {
        return;
    };
    let at = nearby(pose, machines.carries(player));
    if keys.just_pressed(KeyCode::KeyI) || (panel.open && keys.just_pressed(KeyCode::Escape)) {
        panel.open = !panel.open;
        panel.ui.drag = None;
        panel.notice.clear();
    }
    let mut action = None;
    // The existing mount action retains E when the parked sled is within reach.
    let can_mount = machines.can_mount(player, pose.translation);
    if (ride.toggle_ride && !can_mount) || keys.just_pressed(KeyCode::KeyF) {
        match at {
            Some(Target::Wood) if camp.logs > 0 => {
                ride.toggle_ride = false;
                action = Some(Action::Gather);
            }
            Some(Target::Chest | Target::Shop) => {
                ride.toggle_ride = false;
                panel.open = !panel.open;
                panel.ui.drag = None;
                panel.notice.clear();
            }
            Some(Target::Service) => {
                ride.toggle_ride = false;
                action = Some(Action::Service);
            }
            _ => {}
        }
    }
    let use_tool = devices.1.just_pressed(MouseButton::Left)
        && !devices.1.pressed(MouseButton::Right)
        && devices.0.single().is_ok_and(|w| w.focused);
    let at_chest = at == Some(Target::Chest);
    let other = beside(at, &camp, &defs);
    if let Some(gesture) = inventory::read(devices, &keys, &mut panel, me, other) {
        action = Some(gesture);
    }
    if panel.open {
        ride.toggle_ride = false;
        // Enter remains a keyboard shortcut to take the first supply.
        if at_chest
            && keys.just_pressed(KeyCode::Enter)
            && let Some(&id) = camp.chest.0.keys().next()
        {
            action = Some(Action::Take(id));
        }
        if at == Some(Target::Shop) {
            if keys.just_pressed(KeyCode::Enter) {
                action = Some(Action::SellAll);
            }
            action = action.and_then(|action| {
                shop::gesture(&defs, me, action).unwrap_or_else(|reason| {
                    panel.notice = reason;
                    None
                })
            });
        }
    }
    let jig = keys.just_pressed(KeyCode::KeyJ);
    let held = me.pack.first(panel.ui.selected);
    if use_tool
        && !panel.open
        && !machines.carries(player)
        && let Some((id, _)) = held.filter(|(_, unit)| sled::verb(unit.kind).is_some())
    {
        action = Some(Action::Use(id));
    } else if !panel.open
        && !machines.carries(player)
        && at.is_none()
        && (keys.just_pressed(KeyCode::KeyF) || jig || use_tool)
    {
        let selected = held.map(|(_, unit)| unit.kind);
        let result = fishing::tool(
            &camp,
            me,
            pose.translation,
            jig,
            if use_tool {
                Some(selected.unwrap_or(0))
            } else {
                None
            },
        );
        match result {
            Ok(input) => action = Some(Action::Fish(input)),
            Err(reason) => panel.notice = reason.into(),
        }
    }
    if let Some(action) = action
        && request.command == 0
    {
        request.command = action.request(me.ack.saturating_add(1));
        panel.notice = match action {
            Action::Fish(fishing::Input::Strike) => "Setting hook...",
            Action::Fish(fishing::Input::Jig) => "Jigging...",
            _ => "Waiting...",
        }
        .into();
    }
}

fn sync(
    mut camp: ResMut<Camp>,
    defs: Res<Catalog>,
    (mut request, mut panel): (ResMut<Request>, ResMut<Panel>),
    (net, mut received): (Option<Res<NetworkPlay>>, ResMut<EquipmentCommands>),
    (menu, time): (Res<crate::menu::Selection>, Res<Time>),
    players: Query<(Entity, &Transform, Option<&SessionPlayer>), With<game_core::Player>>,
    (machines, mut garage): (Snowmobiles, sled::Garage),
) {
    let local = net.as_ref().map_or(HOST_ID, |n| n.local_id);
    let session = menu.session.as_ref();
    if net.as_ref().is_some_and(|n| !n.authoritative) {
        let Some(session) = session else { return };
        garage.report(session, time.delta_secs());
        let raw = session.shared_state();
        if raw != panel.cached
            && let Some(next) = state::decode(&raw, &defs)
        {
            *camp = next;
            panel.cached = raw;
        }
        if request.command != 0 && !request.sent {
            let mut message = vec![EQUIPMENT];
            message.extend(request.command.to_le_bytes());
            request.sent = session.send_command(message);
        }
    } else {
        let mut commands: Vec<_> = std::mem::take(&mut received.0)
            .into_iter()
            .filter_map(|(id, raw)| Some((id, u64::from_le_bytes(raw.try_into().ok()?))))
            .collect();
        if request.command != 0 && !request.sent {
            request.sent = true;
            commands.push((local, request.command));
        }
        let peers = session.map(|s| s.peer_identities()).unwrap_or_default();
        let mut changed = panel.store.reconcile(&mut camp, peers);
        let owners = garage.owners(net.is_some());
        changed |= panel
            .store
            .park(&mut camp, owners, garage.tuning.new_sled());
        let position = |id| {
            players
                .iter()
                .find(|(_, _, player)| player.map_or(HOST_ID, |p| p.0) == id)
                .filter(|(e, _, _)| !machines.carries(*e))
                .map_or(Vec3::INFINITY, |(_, pose, _)| pose.translation)
        };
        let close_to = |id, at: Vec3| {
            players.iter().any(|(_, pose, player)| {
                player.map_or(HOST_ID, |p| p.0) == id && pose.translation.distance(at) < 60.
            })
        };
        panel.unsent += time.delta_secs();
        panel.unsaved += time.delta_secs();
        if garage.collect(&mut camp, close_to, time.delta_secs()) {
            panel.store.worn = true;
            panel.stale = true;
        }
        // The whole state is sent, so wear only travels every other second.
        if panel.stale && panel.unsent >= 2. {
            panel.unsent = 0.;
            panel.stale = false;
            changed = true;
        }
        if panel.store.worn && panel.unsaved >= 30. {
            panel.unsaved = 0.;
            panel.store.dirty = true;
        }
        let now = time.elapsed_secs_f64();
        let Camp {
            members,
            holes,
            seed,
            ..
        } = &mut *camp;
        // Holes stay in drilling order. Finish the current survey before starting another.
        if let Some(hole) = holes.iter_mut().find(|h| h.lake.is_none())
            && let Some(lake) = panel.lakes.survey(*seed, hole.point.into())
        {
            hole.lake = Some(lake);
            changed = true;
        }
        for (&id, m) in members {
            changed |= fishing::advance(m, holes, position(id), now, &defs);
        }
        for (id, command) in commands {
            // Without an actor the player is out of reach, and the request is refused.
            let at = position(id);
            changed = true;
            let dirty = if matches!(command as u8, SERVICE | USE) {
                let machine = garage.nearest(at);
                camp.repair(&garage.tuning, id, at, command, machine)
            } else if (BUY..=SELL_ALL).contains(&(command as u8)) {
                camp.trade(&defs, id, at, command)
            } else if (4..=7).contains(&(command as u32)) {
                camp.fish(&defs, id, at, command, now)
            } else {
                camp.apply(&defs, id, at, command)
            };
            panel.store.dirty |= dirty;
        }
        if panel.store.dirty
            && !panel.save_error
            && let Err(e) = panel.store.flush(&camp, &defs)
        {
            warn!("Cannot save world: {e}");
            panel.save_error = true;
        }
        if changed
            && let Some(session) = session
            && !session.set_shared_state(state::encode(&camp))
        {
            warn!("Equipment state is too large to send to guests");
        }
    }
    if request.command != 0
        && let Some(m) = camp.members.get(&local)
        && m.ack >= (request.command >> 32) as u32
    {
        let refusal = camp.explain(&defs, m, request.command as u32);
        panel.notice = if (4..=7).contains(&(request.command as u32)) {
            if m.success || matches!(m.line, fishing::Line::Full) {
                ""
            } else {
                "Check gear and distance"
            }
        } else if matches!(request.command as u8, SERVICE | USE) {
            match (m.success, request.command as u8) {
                (true, SERVICE) => "Refuelled and repaired",
                (true, _) => "Done",
                (false, SERVICE) => "Nothing to fix. Park the sled closer",
                (false, _) => "Not needed, empty or too far from a sled",
            }
        } else if (BUY..=SELL_ALL).contains(&(request.command as u8)) {
            match (m.success, request.command as u8) {
                (true, BUY) => "Bought",
                (true, _) => "Sold",
                (false, BUY) => refusal.as_str(),
                (false, _) => "The shop did not buy that",
            }
        } else if m.success {
            "Item moved"
        } else {
            refusal.as_str()
        }
        .into();
        *request = Request::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Catalog, Camp) {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut camp = Camp::fresh(&defs);
        for id in 1..=2 {
            camp.members.insert(id, Member::default());
        }
        (defs, camp)
    }
    #[test]
    fn host_checks_reach_retries_races_and_capacity() {
        let (defs, mut c) = setup();
        assert!(!c.apply(&defs, 1, Vec3::ZERO, Action::Take(2).request(1)));
        assert!(c.apply(&defs, 1, LOCKER, Action::Take(2).request(2)));
        assert!(!c.apply(&defs, 2, LOCKER, Action::Take(2).request(1)));
        assert!(c.apply(&defs, 1, LOCKER, Action::Store(2).request(3)));
        // Leave room for exactly eight logs.
        let heavy = Instance::new(9, PACK - 12000);
        let serial = c.next;
        c.next += 1;
        let pack = &mut c.members.get_mut(&1).unwrap().pack;
        assert!(pack.insert(&defs, PACK, serial, heavy));
        for i in 4..=11 {
            assert!(c.apply(&defs, 1, PILE, Action::Gather.request(i)));
            assert!(!c.apply(&defs, 1, PILE, Action::Gather.request(i)));
        }
        assert_eq!(c.logs, 4);
        assert!(!c.apply(&defs, 1, PILE, Action::Gather.request(12)));
        let why = c.explain(&defs, &c.members[&1], Action::Gather.request(12) as u32);
        assert_eq!(
            why,
            "Too heavy. That weighs 1.50 kg and there is room for 0.00 kg"
        );
        assert!(!c.apply(&defs, 1, LOCKER, Action::Take(2).request(13)));
        assert_eq!(c.chest.0[&2].kind, 2);
        assert_eq!(c.members[&1].pack.grams(), u64::from(PACK));
        let wire = state::encode(&c);
        assert_eq!(state::decode(&wire, &defs), Some(c));
        assert!(state::decode(&wire[1..], &defs).is_none());
        assert!(state::decode(&wire[..wire.len() - 1], &defs).is_none());
    }
    #[test]
    fn reject_bad_catalog() {
        let path = std::env::temp_dir().join(format!("winter-gear-{}.ron", std::process::id()));
        for source in ["invalid", "[(id:1,name:\"Wood\",grams:0,stack:1)]"] {
            std::fs::write(&path, source).unwrap();
            assert!(Catalog::load(path.to_str().unwrap()).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(all(test, feature = "debug-tools"))]
mod probe;
