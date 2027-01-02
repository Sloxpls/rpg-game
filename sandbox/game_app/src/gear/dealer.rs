//! One live machine per owner. The workshop stores the others with their own condition.
use super::{
    action::{SELECT_SLED, TRIAL},
    places::workshop,
    upkeep::Sled,
    world::{Member, WorldState},
};
use crate::multiplayer::SessionVehicle;
use bevy::prelude::*;
use game_app::SledKind;
use game_player::{NpcSnowmobile, Snowmobile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) mod view;

/// Only these fields go to disk. The active machine's condition is in the existing sled save.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fleet {
    pub active: SledKind,
    pub parked: BTreeMap<SledKind, Sled>,
}

impl Fleet {
    pub fn valid(&self) -> bool {
        !self.parked.contains_key(&self.active)
            && (self.active == SledKind::Spitfire || self.parked.contains_key(&SledKind::Spitfire))
            && self.parked.values().all(Sled::valid)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub owner: u64,
    pub fleet: Fleet,
    pub trial: Option<SledKind>,
}

impl Slot {
    pub fn kind(&self) -> SledKind {
        self.trial.unwrap_or(self.fleet.active)
    }
}

impl WorldState {
    /// The caller checks the actor and the machine in the host world. Never trust a client price.
    pub(super) fn select_sled(
        &mut self,
        player: u64,
        command: u64,
        at: Vec3,
        machine: Option<u8>,
        fresh: Sled,
    ) -> bool {
        let Some(member) = self.members.get_mut(&player) else {
            return false;
        };
        if !member.accept(command) {
            return false;
        }
        let Some(id) = machine else { return false };
        let Some(slot) = self.garages.get_mut(&id).filter(|s| s.owner == player) else {
            return false;
        };
        let Some(condition) = self.sleds.get_mut(&id) else {
            return false;
        };
        let op = command as u8;
        let index = (command as u32 >> 8) as usize;
        let selection = SledKind::ALL.get(index).copied();
        if op == TRIAL && cfg!(feature = "debug-tools") && (selection.is_some() || index == 255) {
            slot.trial = selection;
            member.success = true;
            return true;
        }
        let Some(kind) = selection else { return false };
        if op != SELECT_SLED || !workshop(self.seed, at) {
            return false;
        }
        let fleet = &mut slot.fleet;
        if kind != fleet.active {
            let next = if let Some(parked) = fleet.parked.remove(&kind) {
                parked
            } else {
                let Some(balance) = member.money.checked_sub(kind.price()) else {
                    return false;
                };
                member.money = balance;
                fresh
            };
            fleet.parked.insert(fleet.active, *condition);
            fleet.active = kind;
            *condition = next;
        }
        slot.trial = None;
        member.success = true;
        true
    }
}

pub(super) fn reply(member: &Member, op: u32) -> String {
    if !member.success {
        return "Check funds and park your own unoccupied sled within 9 m of you at the workshop."
            .into();
    }
    let Some(kind) = SledKind::ALL.get((op >> 8) as usize) else {
        return "Returned to your own sled".into();
    };
    if op as u8 == TRIAL {
        format!("{} test ride. F5: spawn sled owned to return.", kind.name())
    } else {
        format!("{} ready. Balance {} kr", kind.name(), member.money)
    }
}

type Selected<'a> = (Entity, Option<&'a SessionVehicle>, Option<&'a SledKind>);

/// Map the authoritative selection to both the local simulator and remote visuals.
pub(super) fn equip(
    mut commands: Commands,
    world: Res<WorldState>,
    machines: Query<Selected, (With<Snowmobile>, Without<NpcSnowmobile>)>,
    network: Option<Res<game_app::actors::NetworkPlay>>,
) {
    for (entity, vehicle, current) in &machines {
        if network.is_some() && vehicle.is_none() {
            continue;
        }
        let id = vehicle.map_or(1, |v| v.id);
        if let Some(slot) = world.garages.get(&id)
            && current.copied().unwrap_or_default() != slot.kind()
        {
            commands.entity(entity).insert(slot.kind());
        }
    }
}

#[cfg(feature = "debug-tools")]
pub(crate) fn trial(world: &mut World, name: &str) -> Result<String, &'static str> {
    use super::action::{Action, Request};
    let name = name.to_ascii_lowercase().replace('-', "_");
    let selection = if name == "owned" {
        None
    } else {
        Some(
            SledKind::ALL
                .into_iter()
                .find(|k| {
                    let asset = k.asset();
                    asset == name || asset.split('_').next() == Some(&name)
                })
                .ok_or("Choose spitfire, saga, fjell, korp or owned")?,
        )
    };
    let local = world
        .get_resource::<game_app::actors::NetworkPlay>()
        .map_or(game_network::HOST_ID, |net| net.local_id);
    let member = world
        .get_resource::<WorldState>()
        .and_then(|w| w.members.get(&local))
        .ok_or("Enter Winter Valley first")?;
    let command = Action::Trial(selection).request(member.ack.saturating_add(1));
    let mut request = world
        .get_resource_mut::<Request>()
        .ok_or("No active garage")?;
    if request.command != 0 {
        return Err("Wait for the previous request");
    }
    request.command = command;
    request.sent = false;
    Ok(match selection {
        Some(k) => format!(
            "Requested {} test ride. Use spawn sled owned to return.",
            k.name()
        ),
        None => "Requested your own snowmobile".into(),
    })
}

type Parked<'a> = (Entity, &'a Snowmobile, Option<&'a SessionVehicle>);

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Delivery<'w, 's> {
    commands: Commands<'w, 's>,
    sleds: Query<'w, 's, Parked<'static>, Without<NpcSnowmobile>>,
}

impl Delivery<'_, '_> {
    pub fn beside(&mut self, id: u8, actor: &Transform, seed: u32) {
        let Some((entity, _, _)) = self
            .sleds
            .iter()
            .find(|(_, s, v)| s.rider.is_none() && v.map_or(1, |v| v.id) == id)
        else {
            return;
        };
        let at = actor.translation + actor.right() * 1.65;
        let y = crate::wilds::height(seed, at.xz()).max(actor.translation.y - 0.5);
        self.commands
            .entity(entity)
            .insert(Transform::from_xyz(at.x, y + 0.12, at.z).with_rotation(actor.rotation));
    }
}

#[cfg(test)]
mod tests;
