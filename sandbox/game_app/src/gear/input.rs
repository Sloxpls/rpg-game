//! Turns keys and the mouse into one pending request.
use super::{
    LocalWalker, Panel,
    action::{Action, Request},
    fishing,
    inventory::{self, beside},
    items::Catalog,
    places::{Target, nearby},
    shop, upkeep,
    world::WorldState,
};
use bevy::prelude::*;
use game_network::HOST_ID;
use game_player::{RideActions, Snowmobiles};

pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut devices: inventory::Devices,
    mut ride: ResMut<RideActions>,
    (players, machines): (LocalWalker, Snowmobiles),
    (world, defs): (Res<WorldState>, Res<Catalog>),
    (mut panel, mut request): (ResMut<Panel>, ResMut<Request>),
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    #[cfg(feature = "debug-tools")]
    if debug.is_some_and(|d| d.console || d.flying) {
        return;
    }
    if super::wardrobe::claim(&mut panel, &keys) {
        *devices.2 = default();
        *ride = default();
        return;
    }
    let Ok((player, pose, id)) = players.single() else {
        return;
    };
    let Some(me) = world.members.get(&id.map_or(HOST_ID, |p| p.0)) else {
        return;
    };
    let at = nearby(world.seed, pose, machines.carries(player));
    if keys.just_pressed(KeyCode::KeyI) || (panel.open && keys.just_pressed(KeyCode::Escape)) {
        panel.open = !panel.open;
        panel.ui.drag = None;
        panel.notice.clear();
    }
    let at_dealer = matches!(at, Some(Target::Workshop)) && !panel.open;
    if !at_dealer {
        panel.showroom = None;
    } else if keys.just_pressed(KeyCode::KeyY) {
        panel.showroom = panel.showroom.is_none().then_some(0);
        panel.notice.clear();
        ride.toggle_ride = false;
        return;
    }
    if let Some(selected) = panel.showroom {
        use game_app::SledKind;
        ride.toggle_ride = false;
        if keys.just_pressed(KeyCode::Escape) {
            panel.showroom = None;
        } else if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::ArrowDown) {
            let count = SledKind::ALL.len();
            let step = if keys.just_pressed(KeyCode::ArrowUp) {
                count - 1
            } else {
                1
            };
            panel.showroom = Some((selected + step) % count);
            panel.notice.clear();
        } else if keys.just_pressed(KeyCode::Enter) && request.command == 0 {
            let kind = SledKind::ALL[selected];
            request.command = Action::SelectSled(kind).request(me.ack.saturating_add(1));
            panel.notice = "Waiting for workshop...".into();
        }
        return;
    }
    let mut action = None;
    // The existing mount action retains E when the parked sled is within reach.
    let can_mount = machines.can_mount(player, pose.translation);
    if (ride.toggle_ride && !can_mount) || keys.just_pressed(KeyCode::KeyF) {
        match at {
            Some(Target::Wood) if world.logs > 0 => {
                ride.toggle_ride = false;
                action = Some(Action::Gather);
            }
            Some(Target::Chest | Target::Shop(_)) => {
                ride.toggle_ride = false;
                panel.open = !panel.open;
                panel.ui.drag = None;
                panel.notice.clear();
            }
            Some(Target::Workshop) if !panel.open => {
                ride.toggle_ride = false;
                action = Some(Action::Workshop);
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
    let other = beside(at, &world, &defs);
    if let Some(gesture) = inventory::read(devices, &keys, &mut panel, me, other) {
        action = Some(gesture);
    }
    if panel.open {
        ride.toggle_ride = false;
        // Enter remains a keyboard shortcut to take the first supply.
        if at_chest
            && keys.just_pressed(KeyCode::Enter)
            && let Some(&id) = world.chest.0.keys().next()
        {
            action = Some(Action::Take(id));
        }
        if let Some(Target::Shop(village)) = at {
            if keys.just_pressed(KeyCode::Enter) {
                action = Some(Action::SellAll);
            }
            action = action.and_then(|action| {
                shop::gesture(&shop::Market::new(&defs, village), me, action).unwrap_or_else(
                    |reason| {
                        panel.notice = reason;
                        None
                    },
                )
            });
        }
    }
    let jig = keys.just_pressed(KeyCode::KeyJ);
    let held = me.pack.first(panel.ui.selected);
    let free = !panel.open && !machines.carries(player);
    if free && keys.just_pressed(KeyCode::KeyB) {
        action = world
            .nearby_fish(pose.translation)
            .map(|(id, _)| Action::Pickup(id));
    } else if free && matches!(me.line, fishing::Line::Caught(..)) {
        action = if keys.just_pressed(KeyCode::KeyH) {
            Some(Action::Whack)
        } else if keys.just_pressed(KeyCode::KeyK) {
            Some(Action::Keep)
        } else if keys.just_pressed(KeyCode::KeyG) {
            Some(Action::DropFish(0))
        } else {
            None
        };
    } else if free && matches!(me.line, fishing::Line::Reeling(..)) {
        action = (keys.just_pressed(KeyCode::KeyF) || use_tool).then_some(Action::Reel);
    } else if free
        && keys.just_pressed(KeyCode::KeyG)
        && let fishing::Line::Holding(id) = me.line
        && !fishing::rod(me.pack.0[&id].kind)
    {
        action = Some(Action::DropFish(id));
    } else if use_tool
        && !panel.open
        && !machines.carries(player)
        && let Some((id, _)) = held.filter(|(_, u)| {
            defs.0[&u.kind].fish.is_some()
                || (fishing::rod(u.kind)
                    && me.line.active().is_none()
                    && !matches!(
                        fishing::input(&world, me, pose.translation, false),
                        Some(fishing::Input::Lower)
                    ))
        })
    {
        action = Some(Action::Hold(id));
    } else if use_tool
        && !panel.open
        && !machines.carries(player)
        && let Some((id, _)) = held.filter(|(_, unit)| upkeep::verb(unit.kind).is_some())
    {
        action = Some(Action::Use(id));
    } else if !panel.open
        && !machines.carries(player)
        && at.is_none()
        && (keys.just_pressed(KeyCode::KeyF) || jig || use_tool)
    {
        let selected = held.map(|(_, unit)| unit.kind);
        let result = fishing::tool(
            &world,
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
