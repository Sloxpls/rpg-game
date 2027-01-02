//! Runs the shared state. The host opens the save, decides every request and sends the result.
//! A guest sends its request and reads the answer.
use super::{
    Panel,
    action::{
        Action, Part, Request, WORKSHOP, mounted_service, needs_wear, part, requested_outfit,
    },
    camp, dealer, fishing,
    items::Catalog,
    save::{SaveFolder, Store, WorldFile},
    shop, upkeep,
    world::WorldState,
};
use crate::multiplayer::{EQUIPMENT, EquipmentCommands};
use bevy::prelude::*;
use game_app::{
    actors::{NetworkPlay, SessionPlayer},
    avatar::{Outfit, RemoteOutfit},
};
use game_camera::CameraTarget;
use game_core::Player;
use game_network::HOST_ID;
use game_player::Snowmobiles;

/// The open save and what still has to be saved or sent.
#[derive(Default, Resource)]
pub(super) struct Ledger {
    store: Store,
    pub save_error: bool,
    lakes: crate::wilds::lakes::Lakes,
    rumours: super::rumour::Survey,
    /// Seconds since wear was last saved and sent.
    unsaved: f32,
    unsent: f32,
    /// Guests have not heard of the latest wear.
    stale: bool,
    cached: std::sync::Arc<[u8]>,
    /// How often this guest's connection came back.
    connection: u32,
}

pub(super) fn begin(
    mut commands: Commands,
    defs: Res<Catalog>,
    net: Option<Res<NetworkPlay>>,
    folder: Option<Res<SaveFolder>>,
) {
    let mut panel = Panel::default();
    let mut ledger = Ledger::default();
    let mut world = WorldState::fresh(&defs);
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
        match Store::open(&path, solo.then_some(legacy.as_path()), &defs) {
            Ok((store, loaded)) => {
                if store.recovered {
                    panel.notice = "Backup restored. Damaged save preserved.".into();
                }
                commands.insert_resource(WorldFile {
                    path: path.clone(),
                    fresh: store.fresh,
                });
                ledger.store = store;
                world = loaded;
            }
            Err(e) => {
                warn!("Cannot open world: {e}");
                ledger.save_error = true;
            }
        }
    }
    commands.insert_resource(world);
    commands.insert_resource(panel);
    commands.insert_resource(ledger);
    commands.insert_resource(Request::default());
}
/// Save the wear that no other change has saved yet.
pub(super) fn close(
    world: Option<Res<WorldState>>,
    ledger: Option<ResMut<Ledger>>,
    defs: Res<Catalog>,
) {
    let (Some(world), Some(mut ledger)) = (world, ledger) else {
        return;
    };
    if ledger.store.worn && !ledger.save_error {
        ledger.store.dirty = true;
        if let Err(e) = ledger.store.flush(&world, &defs) {
            warn!("Cannot save world: {e}");
        }
    }
}
pub(super) fn end(mut commands: Commands) {
    commands.insert_resource(upkeep::Meters::default());
    commands.remove_resource::<WorldState>();
    commands.remove_resource::<WorldFile>();
    commands.remove_resource::<Panel>();
    commands.remove_resource::<Ledger>();
    commands.remove_resource::<Request>();
}

pub(super) fn sync(
    mut world: ResMut<WorldState>,
    defs: Res<Catalog>,
    (mut request, mut panel, mut ledger): (ResMut<Request>, ResMut<Panel>, ResMut<Ledger>),
    (net, mut received): (Option<Res<NetworkPlay>>, ResMut<EquipmentCommands>),
    (menu, time, outfit): (Res<crate::menu::Selection>, Res<Time>, Res<Outfit>),
    players: Query<(Entity, &Transform, Option<&SessionPlayer>), With<Player>>,
    (machines, mut garage, mut delivery): (Snowmobiles, upkeep::Garage, dealer::Delivery),
) {
    let local = net.as_ref().map_or(HOST_ID, |n| n.local_id);
    let session = menu.session.as_ref();
    let authoritative = net.as_ref().is_none_or(|n| n.authoritative);
    if !authoritative {
        let Some(session) = session else { return };
        let connection = session.reconnections(local);
        if std::mem::replace(&mut ledger.connection, connection) != connection {
            // It may be lost. The host takes each request only once.
            request.sent = false;
        }
        let raw = session.shared_state();
        if raw != ledger.cached
            && let Some(next) = decode(&raw, &defs)
        {
            *world = next;
            ledger.cached = raw;
        }
        if request.command == 0
            && let Some(member) = world.members.get(&local)
            && member.outfit != *outfit
        {
            request.command = Action::Wear(*outfit).request(member.ack.saturating_add(1));
        }
        let needs_flush = !request.sent && needs_wear(request.command);
        let reported = garage.report(session, time.delta_secs(), needs_flush);
        if request.command != 0 && !request.sent && (!needs_flush || reported) {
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
        let mut changed = ledger.store.reconcile(&mut world, peers);
        if session.is_some()
            && let Some(member) = world.members.get_mut(&local)
            && member.outfit != *outfit
        {
            member.outfit = *outfit;
            changed = true;
        }
        let owners = garage.owners(net.is_some());
        changed |= ledger
            .store
            .park(&mut world, owners, garage.tuning.new_sled());
        let player = |id| {
            players
                .iter()
                .find(|(_, _, player)| player.map_or(HOST_ID, |p| p.0) == id)
        };
        let position = |id| {
            player(id)
                .filter(|(e, _, _)| !machines.carries(*e))
                .map_or(Vec3::INFINITY, |(_, pose, _)| pose.translation)
        };
        let close_to = |id, at: Vec3| {
            players.iter().any(|(_, pose, player)| {
                player.map_or(HOST_ID, |p| p.0) == id && pose.translation.distance(at) < 60.
            })
        };
        ledger.unsent += time.delta_secs();
        ledger.unsaved += time.delta_secs();
        let flush = commands.iter().any(|&(_, command)| needs_wear(command));
        if garage.collect(&mut world, close_to, time.delta_secs(), flush) {
            ledger.store.worn = true;
            ledger.stale = true;
        }
        // The whole state is sent, so wear only travels every other second.
        if ledger.stale && ledger.unsent >= 2. {
            ledger.unsent = 0.;
            ledger.stale = false;
            changed = true;
        }
        if ledger.store.worn && ledger.unsaved >= 30. {
            ledger.unsaved = 0.;
            ledger.store.dirty = true;
        }
        let now = time.elapsed_secs_f64();
        changed |= world.expire(now);
        let WorldState {
            members,
            holes,
            seed,
            tales,
            ..
        } = &mut *world;
        changed |= fishing::survey(holes, &mut ledger.lakes, *seed);
        if ledger.rumours.advance(tales, *seed) {
            ledger.store.dirty = true;
            changed = true;
        }
        for (&id, m) in members {
            changed |= fishing::advance(m, holes, position(id), now, &defs);
        }
        for (id, command) in commands {
            // Without an actor the player is out of reach, and the request is refused.
            let at = position(id);
            changed = true;
            let dirty = match part(command) {
                Part::Dealer => {
                    let trial = command as u8 == super::action::TRIAL;
                    let actor = player(id);
                    let machine =
                        actor.and_then(|(entity, _, _)| garage.own(entity, id, at, trial));
                    let success =
                        world.select_sled(id, command, at, machine, garage.tuning.new_sled());
                    if success
                        && trial
                        && let (Some(machine), Some((_, pose, _))) = (machine, actor)
                    {
                        delivery.beside(machine, pose, world.seed);
                    }
                    success && !trial
                }
                Part::Upkeep => {
                    let op = command as u8;
                    let machine = if mounted_service(op) {
                        player(id)
                            .and_then(|(rider, _, _)| garage.ridden(rider, net.is_some()))
                            .filter(|&machine| u32::from(machine) == (command as u32 >> 8))
                    } else {
                        garage.nearest(at, op == WORKSHOP)
                    };
                    let repaired = world.repair(&defs, &garage.tuning, id, at, command, machine);
                    if repaired {
                        garage.settle(&world);
                    }
                    repaired
                }
                Part::Catch => world.handle_catch(&defs, id, at, command, now),
                Part::Shop => world.trade(&defs, id, at, command),
                Part::Fishing => world.fish(&defs, id, at, command, now),
                Part::Camp => world.carry(&defs, id, at, command),
                Part::Rumour => world.ask(&defs, id, at, command),
                Part::Wardrobe => {
                    if let Some(member) = world.members.get_mut(&id)
                        && member.accept(command)
                        && let Some(outfit) = requested_outfit(command)
                    {
                        member.outfit = outfit;
                        member.success = true;
                    }
                    false
                }
            };
            ledger.store.dirty |= dirty;
        }
        if ledger.store.dirty
            && !ledger.save_error
            && let Err(e) = ledger.store.flush(&world, &defs)
        {
            warn!("Cannot save world: {e}");
            ledger.save_error = true;
        }
        if changed
            && let Some(session) = session
            && !session.set_shared_state(encode(&world))
        {
            warn!("Equipment state is too large to send to guests");
        }
    }
    if request.command != 0
        && let Some(m) = world.members.get(&local)
        && m.ack >= (request.command >> 32) as u32
    {
        let op = request.command as u32;
        if !authoritative && m.success && matches!(part(request.command), Part::Upkeep) {
            garage.settle(&world);
        }
        let part = part(request.command);
        *request = Request::default();
        panel.notice = match part {
            Part::Dealer => dealer::reply(m, op),
            Part::Upkeep => {
                let price = players
                    .iter()
                    .find(|(_, _, player)| player.map_or(HOST_ID, |p| p.0) == local)
                    .and_then(|(_, pose, _)| garage.quote(&world, pose.translation));
                upkeep::reply(m, op as u8, price)
            }
            Part::Catch => super::catch::reply(m, op as u8).into(),
            Part::Shop => shop::reply(&defs, m, op),
            Part::Fishing => fishing::reply(m).into(),
            Part::Camp => camp::reply(&world, &defs, m, op),
            Part::Wardrobe | Part::Rumour => return,
        };
    }
}

type Dressed<'a> = (Entity, &'a SessionPlayer, Option<&'a mut RemoteOutfit>);

pub(super) fn dress_replicas(
    mut commands: Commands,
    world: Res<WorldState>,
    mut players: Query<Dressed, (With<Player>, Without<CameraTarget>)>,
) {
    for (actor, id, current) in &mut players {
        let outfit = world
            .members
            .get(&id.0)
            .map(|member| RemoteOutfit(member.outfit));
        match (current, outfit) {
            (Some(mut current), Some(outfit)) => {
                current.set_if_neq(outfit);
            }
            (None, Some(outfit)) => {
                commands.entity(actor).insert(outfit);
            }
            (Some(_), None) => {
                commands.entity(actor).remove::<RemoteOutfit>();
            }
            (None, None) => {}
        }
    }
}

pub fn encode(c: &WorldState) -> Vec<u8> {
    ron::to_string(c)
        .expect("serializable equipment")
        .into_bytes()
}
pub fn decode(bytes: &[u8], defs: &Catalog) -> Option<WorldState> {
    let c: WorldState = ron::de::from_bytes(bytes).ok()?;
    (c.members.contains_key(&HOST_ID) && !c.members.contains_key(&0) && c.valid(defs)).then_some(c)
}
