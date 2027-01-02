//! The hint in the lower left corner: the held item, what the use key does here and the latest message.
use super::{
    LocalWalker, Panel, fishing, items::Catalog, places::*, session::Ledger, upkeep,
    world::WorldState,
};
use crate::wilds::village::People;
use bevy::{prelude::*, text::FontSize};
use game_app::controls::{Bindings, Control, key_name};
use game_network::{HOST_ID, NetworkState};
use game_player::Snowmobiles;
use game_world::Phase;
use std::fmt::Write;

#[derive(Component)]
pub(super) struct Hint;

pub(super) fn spawn(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(Phase::Sandbox),
        Hint,
        Text::new("I   Backpack   /   O   Wardrobe"),
        TextFont {
            font_size: FontSize::Px(16.),
            ..default()
        },
        TextColor(Color::srgb(0.87, 0.96, 1.)),
        BackgroundColor(Color::srgba(0.02, 0.07, 0.10, 0.91)),
        Node {
            position_type: PositionType::Absolute,
            left: px(22),
            bottom: px(102),
            padding: UiRect::all(px(14)),
            ..default()
        },
    ));
}
pub(super) fn draw(
    world: Res<WorldState>,
    defs: Res<Catalog>,
    (panel, ledger, bindings): (Res<Panel>, Res<Ledger>, Res<Bindings>),
    menu: Res<crate::menu::Selection>,
    players: LocalWalker,
    (machines, garage, people): (Snowmobiles, upkeep::Garage, People),
    mut hud: Query<(&mut Text, &mut BackgroundColor), With<Hint>>,
) {
    let Ok((player, pose, id)) = players.single() else {
        return;
    };
    let Ok((mut text, mut background)) = hud.single_mut() else {
        return;
    };
    let Some(me) = world.members.get(&id.map_or(HOST_ID, |p| p.0)) else {
        return;
    };
    let at = nearby(world.seed, pose, machines.carries(player));
    let mut line = String::from("I   Backpack   /   O   Wardrobe");
    if let Some((_, u)) = me.pack.first(panel.ui.selected) {
        let _ = write!(line, "   /   {}", defs.0[&u.kind].name);
        if matches!(
            u.kind,
            fishing::AUGER | fishing::ROD | fishing::JIG | fishing::CARBON | fishing::GLOW
        ) && !machines.carries(player)
            && !matches!(
                me.line,
                fishing::Line::Caught(..) | fishing::Line::Reeling(..)
            )
        {
            if fishing::rod(u.kind)
                && me.line.active().is_none()
                && !matches!(
                    fishing::input(&world, me, pose.translation, false),
                    Some(fishing::Input::Lower)
                )
            {
                line.push_str("   LMB  Hold / stow");
            } else {
                line.push_str("   LMB  Use");
            }
        }
        if defs.0[&u.kind].fish.is_some() && !machines.carries(player) {
            line.push_str("   LMB  Hold / stow");
        }
        if let Some(verb) = upkeep::verb(u.kind).filter(|_| !machines.carries(player)) {
            let _ = write!(line, " {}%   LMB  {verb}", u.condition);
        }
    }
    let key = if machines.can_mount(player, pose.translation) {
        "F".into()
    } else {
        key_name(bindings.keys(Control::Ride)[0])
    };
    match at {
        Some(Target::Wood) if world.logs > 0 => {
            let _ = write!(line, "\n{key}   Collect firewood  ({})", world.logs);
        }
        Some(Target::Workshop) => {
            line.push('\n');
            if let Some(price) = garage.quote(&world, pose.translation) {
                let _ = write!(line, "{key}   Repair  {price} kr    /    ");
            }
            let _ = write!(line, "Y   Snowmobile shop  ({} kr)", me.money);
        }
        Some(Target::Service) => {
            let _ = write!(line, "\n{key}   Refuel and repair");
        }
        Some(Target::Shop(village)) if !panel.open => {
            let (keeper, place) = (village.keeper(), village.name());
            let _ = write!(
                line,
                "\n{key}   Trade with {keeper} in {place}  ({} kr)",
                me.money
            );
        }
        Some(Target::Chest) if !panel.open => {
            let _ = write!(line, "\n{key}   Open supply cache");
        }
        _ => {}
    }
    if at.is_none()
        && !machines.carries(player)
        && let Some(person) = people.near(pose.translation)
    {
        let _ = write!(line, "\n{key}   Talk to {}", person.name);
    }
    if let Some(speech) = panel
        .speech
        .as_ref()
        .filter(|speech| !speech.text.is_empty())
    {
        let _ = write!(line, "\n{}:  {}", speech.name, speech.text);
    }
    if !panel.open && machines.stuck(player) {
        line.push_str("\nStuck. Back out, or get off and on to tramp down the snow");
    }
    if !panel.open
        && !machines.carries(player)
        && let Some(hint) = fishing::hint(&world, &defs, me, pose.translation)
    {
        let _ = write!(line, "\n{hint}");
    }
    if !panel.open
        && !machines.carries(player)
        && let Some((_, u)) = world.nearby_fish(pose.translation)
    {
        let _ = write!(
            line,
            "\nB   Pick up {}   {} g",
            defs.0[&u.kind].name, u.grams
        );
    }
    if !panel.open && !panel.notice.is_empty() && panel.notice != "Item moved" {
        let _ = write!(line, "\n{}", panel.notice);
    }
    let session = menu.session.as_ref();
    if session.is_some_and(|session| session.state() == NetworkState::Reconnecting) {
        line.push_str("\nConnection lost. Trying to reconnect...");
    }
    if ledger.save_error {
        line.push_str("\nSave unavailable. Original file preserved.");
    }
    background.set_if_neq(BackgroundColor(if panel.open || panel.showroom.is_some() {
        Color::NONE
    } else if matches!(me.line, fishing::Line::Bite(..)) {
        Color::srgb(0.65, 0.16, 0.015)
    } else {
        Color::srgba(0.02, 0.07, 0.10, 0.91)
    }));
    if panel.open || panel.showroom.is_some() {
        line.clear()
    }
    text.set_if_neq(Text::new(line));
}
