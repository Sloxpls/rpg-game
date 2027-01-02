//! Keyboard showroom at a village workshop. The host resolves every purchase.
use super::*;
use crate::gear::Panel;
use bevy::text::FontSize;
use game_app::actors::NetworkPlay;
use game_network::HOST_ID;
use game_world::Phase;

#[derive(Component)]
pub(in crate::gear) struct Showroom;

#[derive(Component)]
pub(in crate::gear) enum Label {
    Balance,
    Row(SledKind),
    Status,
}

fn label(size: f32, text: &str, color: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

const ICE: Color = Color::srgb(0.69, 0.87, 0.98);
const GOLD: Color = Color::srgb(1., 0.78, 0.35);
const PANEL: Color = Color::srgba(0.02, 0.07, 0.11, 0.97);

pub(in crate::gear) fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Showroom,
            DespawnOnExit(Phase::Sandbox),
            Visibility::Hidden,
            GlobalZIndex(110),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(94),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                BackgroundColor(PANEL),
                Node {
                    width: percent(94),
                    max_width: px(550),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(20)),
                    row_gap: px(7),
                    ..default()
                },
            ))
            .with_children(|card| {
                card.spawn((Label::Balance, label(15., "", ICE)));
                card.spawn(label(26., "Snowmobile shop", Color::WHITE));
                for kind in SledKind::ALL {
                    card.spawn((
                        Label::Row(kind),
                        label(17., "", Color::WHITE),
                        BackgroundColor(Color::NONE),
                        Node {
                            width: percent(100),
                            padding: UiRect::axes(px(12), px(9)),
                            ..default()
                        },
                    ));
                }
                card.spawn((Label::Status, label(15., "", GOLD)));
                card.spawn(label(
                    14.,
                    "Up / Down   Choose     Enter   Buy or switch     Y   Close",
                    ICE,
                ));
            });
        });
}

pub(in crate::gear) fn draw(
    panel: Res<Panel>,
    world: Res<WorldState>,
    network: Option<Res<NetworkPlay>>,
    mut screen: Query<&mut Visibility, With<Showroom>>,
    mut labels: Query<(
        &Label,
        &mut Text,
        &mut TextColor,
        Option<&mut BackgroundColor>,
    )>,
) {
    let Ok(mut visible) = screen.single_mut() else {
        return;
    };
    let owner = network.map_or(HOST_ID, |net| net.local_id);
    let Some((selected, member)) = panel.showroom.zip(world.members.get(&owner)) else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    visible.set_if_neq(Visibility::Inherited);
    let slot = world.garages.values().find(|s| s.owner == owner);
    for (label, mut text, mut color, background) in &mut labels {
        let line = match label {
            Label::Balance => format!("WORKSHOP     /     Balance   {} kr", member.money),
            Label::Status if !panel.notice.is_empty() => panel.notice.clone(),
            Label::Status => "Park within 9 m. Switching owned sleds is free.".into(),
            Label::Row(kind) => {
                let marked = *kind == SledKind::ALL[selected];
                color.set_if_neq(TextColor(if marked { PANEL } else { Color::WHITE }));
                if let Some(mut bg) = background {
                    bg.set_if_neq(BackgroundColor(if marked {
                        GOLD
                    } else {
                        Color::srgb(0.08, 0.16, 0.22)
                    }));
                }
                let detail = match kind {
                    SledKind::Spitfire => "Starter",
                    SledKind::Saga => "Agile trail",
                    SledKind::Fjell => "Deep snow",
                    SledKind::Korp => "High speed",
                };
                let price = match slot {
                    Some(s) if s.fleet.active == *kind && s.trial.is_none() => "Active".into(),
                    Some(s) if s.fleet.active == *kind || s.fleet.parked.contains_key(kind) => {
                        "Owned".into()
                    }
                    _ => format!("{} kr", kind.price()),
                };
                format!(
                    "{} {name:<13} {detail:<12} {price:>8}",
                    if marked { ">" } else { " " },
                    name = kind.name()
                )
            }
        };
        text.set_if_neq(Text::new(line));
    }
}
