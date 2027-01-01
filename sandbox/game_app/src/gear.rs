//! Winter Valley equipment and contextual interaction.
pub(crate) mod model;
mod state;
mod view;

use bevy::prelude::*;
use game_app::actors::{NetworkPlay, SessionPlayer};
use game_camera::CameraTarget;
use game_network::HOST_ID;
use game_player::{RideActions, Snowmobile};
use game_world::Phase;
use model::*;
use std::path::Path;

pub struct GearPlugin;
impl Plugin for GearPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Phase::Sandbox), (begin, view::spawn))
            .add_systems(
                PreUpdate,
                input
                    .after(game_core::ReadActions)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                PostUpdate,
                (sync, view::draw).chain().run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(OnExit(Phase::Sandbox), end);
    }
}
const SAVE: &str = "saves/winter-gear.ron";
/// The local player's pending action, kept until the host acknowledges it.
#[derive(Resource, Default)]
struct Request {
    command: u64,
    sent: bool,
}
#[derive(Default, Resource)]
struct Panel {
    open: bool,
    row: usize,
    notice: String,
    save_error: bool,
    cached: std::sync::Arc<[u8]>,
}
fn begin(mut commands: Commands, defs: Res<Catalog>, net: Option<Res<NetworkPlay>>) {
    let mut panel = Panel::default();
    let camp = if net.is_some() || cfg!(test) {
        Camp::default()
    } else {
        state::load(Path::new(SAVE), &defs).unwrap_or_else(|e| {
            warn!("Cannot load {SAVE}: {e}");
            panel.save_error = true;
            Camp::default()
        })
    };
    commands.insert_resource(camp);
    commands.insert_resource(panel);
    commands.insert_resource(Request::default());
}
fn end(mut commands: Commands) {
    commands.remove_resource::<Camp>();
    commands.remove_resource::<Panel>();
    commands.remove_resource::<Request>();
}
fn rows(member: &Member, camp: &Camp, at: Option<Target>) -> Vec<Action> {
    let mut list: Vec<_> = member.pack.0.keys().copied().map(Action::Store).collect();
    if at == Some(Target::Chest) {
        list.extend(camp.chest.0.keys().copied().map(Action::Take));
    }
    list
}

type LocalWalker<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        Option<&'static Snowmobile>,
        Option<&'static SessionPlayer>,
    ),
    With<CameraTarget>,
>;
fn nearby(pose: &Transform, sled: Option<&Snowmobile>) -> Option<Target> {
    if sled.is_some_and(|s| s.parked.is_none()) {
        None
    } else {
        target(pose.translation)
    }
}
fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut ride: ResMut<RideActions>,
    players: LocalWalker,
    camp: Res<Camp>,
    mut panel: ResMut<Panel>,
    mut request: ResMut<Request>,
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    #[cfg(feature = "debug-tools")]
    if debug.is_some_and(|d| d.console || d.flying) {
        return;
    }
    let Ok((pose, sled, id)) = players.single() else {
        return;
    };
    let Some(me) = camp.members.get(&id.map_or(HOST_ID, |p| p.0)) else {
        return;
    };
    let at = nearby(pose, sled);
    if keys.just_pressed(KeyCode::KeyI) {
        panel.open = !panel.open;
        panel.row = 0;
        panel.notice.clear();
    }
    let mut action = None;
    // The existing mount action retains E when the parked sled is within reach.
    let can_mount = sled
        .and_then(|s| s.parked)
        .is_some_and(|p| p.translation.distance(pose.translation) <= 2.);
    if (ride.toggle_ride && !can_mount) || keys.just_pressed(KeyCode::KeyF) {
        match at {
            Some(Target::Wood) if camp.logs > 0 => {
                ride.toggle_ride = false;
                action = Some(Action::Gather);
            }
            Some(Target::Chest) => {
                ride.toggle_ride = false;
                panel.open = !panel.open;
                panel.row = 0;
                panel.notice.clear();
            }
            _ => {}
        }
    }
    if panel.open {
        let list = rows(me, &camp, at);
        if !list.is_empty() {
            let n = list.len();
            if keys.just_pressed(KeyCode::ArrowDown) {
                panel.row = (panel.row + 1) % n;
            }
            if keys.just_pressed(KeyCode::ArrowUp) {
                panel.row = (panel.row + n - 1) % n;
            }
            panel.row = panel.row.min(n - 1);
            if at == Some(Target::Chest) && keys.just_pressed(KeyCode::Enter) {
                action = Some(list[panel.row]);
            }
        }
    }
    if let Some(action) = action
        && request.command == 0
    {
        request.command = action.request(me.ack.saturating_add(1));
        panel.notice = "Waiting...".into();
    }
}

fn sync(
    mut camp: ResMut<Camp>,
    defs: Res<Catalog>,
    mut request: ResMut<Request>,
    mut panel: ResMut<Panel>,
    net: Option<Res<NetworkPlay>>,
    menu: Res<crate::menu::Selection>,
    players: Query<(&Transform, Option<&SessionPlayer>), With<game_core::Player>>,
) {
    let local = net.as_ref().map_or(HOST_ID, |n| n.local_id);
    let session = menu.session.as_ref();
    if net.as_ref().is_some_and(|n| !n.authoritative) {
        let Some(session) = session else { return };
        let raw = session.shared_state();
        if raw != panel.cached
            && let Some(next) = state::decode(&raw, &defs)
        {
            *camp = next;
            panel.cached = raw;
        }
        if request.command != 0 && !request.sent {
            request.sent = session.send_command(request.command.to_le_bytes().to_vec());
        }
    } else {
        let mut commands: Vec<_> = session
            .map(|s| s.take_commands())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, raw)| Some((id, u64::from_le_bytes(raw.try_into().ok()?))))
            .collect();
        if request.command != 0 && !request.sent {
            request.sent = true;
            commands.push((local, request.command));
        }
        let roster = session
            .map(|s| s.lobby().players)
            .unwrap_or_else(|| vec![HOST_ID]);
        let mut changed = false;
        if camp.members.keys().any(|id| !roster.contains(id)) {
            camp.members.retain(|id, _| roster.contains(id));
            changed = true;
        }
        for id in roster {
            if let std::collections::btree_map::Entry::Vacant(slot) = camp.members.entry(id) {
                slot.insert(Member::default());
                changed = true;
            }
        }
        for (id, command) in commands {
            // Without an actor the player is out of reach, and the request is refused.
            let at = players
                .iter()
                .find(|(_, player)| player.map_or(HOST_ID, |p| p.0) == id)
                .map_or(Vec3::INFINITY, |(pose, _)| pose.translation);
            changed = true;
            let ok = camp.apply(&defs, id, at, command);
            if ok
                && net.is_none()
                && !cfg!(test)
                && !panel.save_error
                && let Err(e) = state::save(Path::new(SAVE), &camp)
            {
                warn!("Cannot save {SAVE}: {e}");
                panel.save_error = true;
            }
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
        panel.notice = if m.success {
            "Item moved"
        } else {
            "Full, unavailable or out of reach"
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
        let mut camp = Camp::default();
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
        for i in 4..=11 {
            assert!(c.apply(&defs, 1, PILE, Action::Gather.request(i)));
            assert!(!c.apply(&defs, 1, PILE, Action::Gather.request(i)));
        }
        assert_eq!(c.logs, 4);
        assert!(!c.apply(&defs, 1, PILE, Action::Gather.request(12)));
        assert!(!c.apply(&defs, 1, LOCKER, Action::Take(2).request(13)));
        assert_eq!(c.chest.0[&2], 1);
        assert_eq!(c.members[&1].pack.grams(&defs), u64::from(PACK));
        let wire = state::encode(&c);
        assert_eq!(state::decode(&wire, &defs), Some(c));
        assert!(state::decode(&wire[1..], &defs).is_none());
        assert!(state::decode(&wire[..wire.len() - 1], &defs).is_none());
    }
    #[test]
    fn singleplayer_save_roundtrip_and_reject_bad_content() {
        let (defs, mut c) = setup();
        c.apply(&defs, 1, PILE, Action::Gather.request(1));
        let path = std::env::temp_dir().join(format!("winter-gear-{}.ron", std::process::id()));
        state::save(&path, &c).unwrap();
        let copy = state::load(&path, &defs).unwrap();
        assert_eq!(copy.members.len(), 1);
        assert_eq!(copy.members[&1].pack, c.members[&1].pack);
        assert_eq!(copy.logs, 11);
        assert_eq!(copy.chest, c.chest);
        for source in [
            "invalid",
            "(version:2,pack:({}),chest:({}),logs:0)",
            "(version:1,pack:({99:2}),chest:({}),logs:1)",
        ] {
            std::fs::write(&path, source).unwrap();
            assert!(state::load(&path, &defs).is_err());
        }
        for source in ["invalid", "[(id:1,name:\"Wood\",grams:0,stack:1)]"] {
            std::fs::write(&path, source).unwrap();
            assert!(Catalog::load(path.to_str().unwrap()).is_err());
        }
        std::fs::remove_file(path).unwrap();
    }
}
