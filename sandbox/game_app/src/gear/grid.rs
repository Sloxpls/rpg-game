//! Retained inventory cards. Rebuild only on inventory, selection or layout changes.
use super::{
    LocalWalker, Panel,
    inventory::{Layout, beside, item},
    items::*,
    places::{Target, nearby},
    shop::Market,
    world::WorldState,
};
use bevy::{prelude::*, text::FontSize, window::PrimaryWindow};
use game_network::HOST_ID;
use game_player::Snowmobiles;
use game_world::Phase;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Grid {
    root: Option<Entity>,
    details: Option<Entity>,
    highlight: Option<Entity>,
    last: Option<Layout>,
    hotbar_hidden: bool,
    selected: u8,
    hover: Option<u8>,
    dragging: Option<Serial>,
    pack: Bag,
    chest: Bag,
    money: u32,
    notice: String,
}
#[derive(Component)]
pub(super) struct Ghost;
#[derive(Resource, Default)]
pub(super) struct Icons(BTreeMap<Item, Handle<Image>>);
pub(super) fn load(
    mut icons: ResMut<Icons>,
    defs: Res<Catalog>,
    mut images: ResMut<Assets<Image>>,
) {
    for &kind in defs.0.keys() {
        icons
            .0
            .entry(kind)
            .or_insert_with(|| images.add(super::icons::icon(kind)));
    }
}
fn rect(p: Vec2, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(p.x),
        top: px(p.y),
        width: px(w),
        height: px(h),
        ..default()
    }
}
fn label(p: Vec2, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s.into()),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Node {
            position_type: PositionType::Absolute,
            left: px(p.x),
            top: px(p.y),
            ..default()
        },
    )
}
type Scene<'w, 's> = (
    LocalWalker<'w, 's>,
    Snowmobiles<'w, 's>,
    Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    Res<'w, UiScale>,
);
pub(super) fn draw(
    mut commands: Commands,
    mut panel: ResMut<Panel>,
    (world, defs): (Res<WorldState>, Res<Catalog>),
    icons: Res<Icons>,
    (players, machines, windows, scale): Scene,
    mut ghost: Query<&mut Node, With<Ghost>>,
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    let Ok((player, pose, id)) = players.single() else {
        return;
    };
    let Ok(window) = windows.single() else { return };
    let Some(me) = world.members.get(&id.map_or(HOST_ID, |p| p.0)) else {
        return;
    };
    let at = nearby(world.seed, pose, machines.carries(player));
    let other = beside(at, &world, &defs);
    let layout = Layout::new(window.size() / scale.0, panel.open, other.is_some());
    let market = match at {
        Some(Target::Shop(village)) => Some(Market::new(&defs, village)),
        _ => None,
    };
    let shop = market.is_some();
    let other = other.unwrap_or(&world.chest);
    let s = layout.cell;
    #[cfg(feature = "debug-tools")]
    let hotbar_hidden = debug.is_some_and(|debug| debug.console);
    #[cfg(not(feature = "debug-tools"))]
    let hotbar_hidden = false;
    let first_slot = if hotbar_hidden { 9 } else { 0 };
    let (selected, hover, dragging) = (
        panel.ui.selected,
        panel.ui.hover.filter(|&slot| slot >= first_slot),
        panel.ui.drag.map(|(_, id)| id),
    );
    let pointer = panel.ui.pointer.unwrap_or_default() + Vec2::splat(5.);
    if dragging.is_some()
        && let Ok(mut node) = ghost.single_mut()
    {
        node.left = px(pointer.x);
        node.top = px(pointer.y);
    }
    let describe = || {
        hover
            .and_then(|n| Some((n, item(me, other, n)?)))
            .map(|(n, (id, u))| {
                let name = &defs.0[&u.kind].name;
                if let Some(market) = market.as_ref().filter(|_| n >= SLOTS) {
                    let price = market.price(u.kind).unwrap_or(0);
                    let usual = defs.0[&u.kind].buy.unwrap_or(0);
                    let bonus = match u.kind {
                        13 => "   +0.45 s to strike",
                        14 => "   Attracts trout and char",
                        _ => "",
                    };
                    return format!(
                        "{name}   {} g   {price} kr (usually {usual}){bonus}",
                        u.grams
                    );
                }
                if let Some(fish) = &defs.0[&u.kind].fish {
                    let cm = fish.length_cm(u.grams);
                    let usual = defs.worth(u).unwrap_or(0);
                    let value = match &market {
                        Some(market) => {
                            format!("{} kr (usually {usual})", market.worth(u).unwrap_or(0))
                        }
                        None => format!("about {usual} kr"),
                    };
                    let controls = if n < SLOTS && !shop {
                        "  |  RMB hold/stow  Shift+RMB delete"
                    } else {
                        ""
                    };
                    return format!("{name}  {} g  {cm:.1} cm  {value}{controls}", u.grams);
                }
                if n < SLOTS && !shop && super::fishing::rod(u.kind) {
                    return format!("{name}  {}%  |  RMB hold/stow", u.condition);
                }
                let line = format!("{}  #{}   {} g   {}%", name, id, u.grams, u.condition);
                line
            })
            .unwrap_or_else(|| match &market {
                Some(market) => market.board(),
                None => "Select a slot to inspect gear".into(),
            })
    };
    let highlight = || {
        if let Some(n) = hover {
            rect(layout.pos(n), s - 3., s - 3.)
        } else {
            Node {
                display: Display::None,
                ..default()
            }
        }
    };
    let Panel { grid, notice, .. } = &mut *panel;
    if grid.last == Some(layout)
        && grid.hotbar_hidden == hotbar_hidden
        && grid.selected == selected
        && grid.dragging == dragging
        && grid.pack == me.pack
        && (!layout.chest || grid.chest == *other)
        && grid.money == me.money
        && (!layout.open || grid.notice == *notice)
    {
        if hover != grid.hover && layout.open {
            grid.hover = hover;
            if let Some(id) = grid.details {
                commands.entity(id).insert(Text::new(describe()));
            }
            if let Some(id) = grid.highlight {
                commands.entity(id).insert(highlight());
            }
        }
        return;
    }
    grid.last = Some(layout);
    grid.hotbar_hidden = hotbar_hidden;
    grid.selected = selected;
    grid.hover = hover;
    grid.dragging = dragging;
    grid.pack.clone_from(&me.pack);
    if layout.chest {
        grid.chest.clone_from(other)
    }
    grid.money = me.money;
    grid.notice.clone_from(notice);
    if let Some(old) = grid.root.take() {
        commands.entity(old).despawn();
    }
    let root = commands
        .spawn((
            DespawnOnExit(Phase::Sandbox),
            GlobalZIndex(90),
            rect(Vec2::ZERO, layout.size.x, layout.size.y),
        ))
        .id();
    grid.root = Some(root);
    let white = Color::srgb(0.94, 0.98, 1.);
    let mint = Color::srgb(0.42, 0.92, 0.84);
    let gold = Color::srgb(1., 0.72, 0.35);
    let ink = Color::srgba(0.024, 0.065, 0.10, 0.97);
    let muted = Color::srgb(0.63, 0.75, 0.80);
    let pos = |x: f32, y: f32| Vec2::new(layout.left + x * s, layout.top + y * s);

    if layout.open {
        commands.spawn((
            ChildOf(root),
            rect(Vec2::ZERO, layout.size.x, layout.size.y),
            BackgroundColor(Color::srgba(0.01, 0.03, 0.05, 0.53)),
        ));
        let footer = if layout.chest { 7.95 } else { 3.1 };
        commands.spawn((
            ChildOf(root),
            rect(pos(-0.25, -0.87), 9.45 * s, (footer + 1.97) * s),
            BackgroundColor(ink),
        ));
        commands.spawn((
            ChildOf(root),
            rect(pos(-0.25, -0.87), 9.45 * s, 3.),
            BackgroundColor(mint),
        ));
        commands.spawn((
            ChildOf(root),
            label(pos(0., -0.64), "FIELD PACK", s * 0.34, white),
        ));
        commands.spawn((
            ChildOf(root),
            label(pos(3.6, -0.59), format!("{} kr", me.money), s * 0.25, gold),
        ));
        commands.spawn((
            ChildOf(root),
            label(
                pos(5.96, -0.59),
                format!("{:.2} / {} kg", me.pack.grams() as f32 / 1000., PACK / 1000),
                s * 0.25,
                mint,
            ),
        ));
        commands.spawn((
            ChildOf(root),
            rect(pos(5.96, -0.20), s * 2.9, 4.),
            BackgroundColor(Color::srgb(0.13, 0.24, 0.30)),
        ));
        commands.spawn((
            ChildOf(root),
            rect(
                pos(5.96, -0.20),
                s * 2.9 * me.pack.grams() as f32 / PACK as f32,
                4.,
            ),
            BackgroundColor(mint),
        ));
        if layout.chest {
            commands.spawn((
                ChildOf(root),
                label(
                    pos(0., 3.18),
                    market.as_ref().map_or("SUPPLY CACHE".into(), |market| {
                        format!("{} SHOP", market.village.name().to_uppercase())
                    }),
                    s * 0.29,
                    gold,
                ),
            ));
            commands.spawn((
                ChildOf(root),
                label(
                    pos(5.96, 3.2),
                    if let Some(market) = &market {
                        format!("Your fish: {} kr", market.catch(&me.pack))
                    } else {
                        format!("{:.2} / 60 kg", world.chest.grams() as f32 / 1000.)
                    },
                    s * 0.25,
                    gold,
                ),
            ));
        }
        // Lines with prices are longer.
        let size = if shop { 0.215 } else { 0.25 };
        grid.details = Some(
            commands
                .spawn((
                    ChildOf(root),
                    label(pos(0., footer), describe(), s * size, white),
                ))
                .id(),
        );
        let help = if shop {
            "Shift+click buys or sells   Enter sells all fish   I / Esc close"
        } else if layout.chest {
            "Drag to swap   Shift+click moves one   I / Esc close"
        } else {
            "Drag fish outside slots to drop    1-9 select    I / Esc close"
        };
        let msg = if !notice.is_empty() && notice != "Item moved" {
            notice.as_str()
        } else {
            help
        };
        commands.spawn((
            ChildOf(root),
            label(pos(0., footer + 0.47), msg, s * 0.216, muted),
        ));
    }
    if !hotbar_hidden {
        let bar = layout.pos(0);
        commands.spawn((
            ChildOf(root),
            rect(bar - Vec2::splat(6.), s * 9. + 9., s + 9.),
            BackgroundColor(ink),
        ));
    }
    for n in first_slot..layout.count() {
        let p = layout.pos(n);
        let active = n == selected;
        let rim = if active {
            mint
        } else {
            Color::srgb(0.19, 0.30, 0.36)
        };
        commands.spawn((ChildOf(root), rect(p, s - 3., s - 3.), BackgroundColor(rim)));
        let fill = if active {
            Color::srgb(0.07, 0.29, 0.30)
        } else {
            Color::srgb(0.063, 0.13, 0.18)
        };
        let pad = if active { 2.5 } else { 1. };
        commands.spawn((
            ChildOf(root),
            rect(p + Vec2::splat(pad), s - 3. - 2. * pad, s - 3. - 2. * pad),
            BackgroundColor(fill),
        ));
        if let Some((id, u)) = item(me, other, n) {
            let icon = &icons.0[&u.kind];
            if dragging == Some(id) {
                commands.spawn((
                    ChildOf(root),
                    Ghost,
                    GlobalZIndex(100),
                    rect(pointer, s * 0.8, s * 0.8),
                    ImageNode::new(icon.clone()),
                ));
            } else {
                commands.spawn((
                    ChildOf(root),
                    rect(p + Vec2::splat(s * 0.12), s * 0.74, s * 0.74),
                    ImageNode::new(icon.clone()),
                ));
            }
            let bag = if n < SLOTS { &me.pack } else { other };
            let count = bag.0.values().filter(|v| v.slot == u.slot).count();
            if let Some(market) = market.as_ref().filter(|_| n >= SLOTS) {
                commands.spawn((
                    ChildOf(root),
                    rect(p + Vec2::new(0., s * 0.68), s - 3., s * 0.28),
                    BackgroundColor(ink),
                ));
                commands.spawn((
                    ChildOf(root),
                    label(
                        p + Vec2::new(s * 0.08, s * 0.69),
                        format!("{} kr", market.price(u.kind).unwrap_or(0)),
                        s * 0.215,
                        gold,
                    ),
                ));
            }
            if count > 1 {
                commands.spawn((
                    ChildOf(root),
                    rect(p + Vec2::new(s * 0.48, s * 0.63), s * 0.45, s * 0.29),
                    BackgroundColor(ink),
                ));
                commands.spawn((
                    ChildOf(root),
                    label(
                        p + Vec2::new(s * 0.52, s * 0.64),
                        format!("x{count}"),
                        s * 0.215,
                        gold,
                    ),
                ));
            }
        }
        if n < 9 {
            commands.spawn((
                ChildOf(root),
                label(
                    p + Vec2::new(5., 2.),
                    (n + 1).to_string(),
                    s * 0.22,
                    if active { mint } else { muted },
                ),
            ));
        }
    }
    if layout.open {
        grid.highlight = Some(
            commands
                .spawn((
                    ChildOf(root),
                    highlight(),
                    BackgroundColor(Color::srgba(0.6, 0.86, 1., 0.22)),
                ))
                .id(),
        );
    }
}

#[cfg(all(test, feature = "debug-tools"))]
#[test]
fn hotbar_hides_while_the_f5_console_is_open() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    use game_app::debug_input::DebugInputPlugin;
    use game_camera::CameraTarget;

    let defs = Catalog::load("../../content/items.ron").unwrap();
    let mut world = WorldState::fresh(&defs);
    world.members.insert(HOST_ID, default());
    let mut app = App::new();
    app.add_plugins(DebugInputPlugin)
        .init_resource::<UiScale>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<game_core::Actions>()
        .init_resource::<game_player::RideActions>()
        .init_resource::<Icons>()
        .init_resource::<Panel>()
        .insert_resource(world)
        .insert_resource(defs)
        .add_systems(PostUpdate, draw);
    app.world_mut().spawn((CameraTarget, Transform::default()));
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    {
        let mut panel = app.world_mut().resource_mut::<Panel>();
        panel.open = true;
        panel.ui.selected = 2;
        panel.ui.hover = Some(2);
    }
    let check = |app: &mut App, visible: bool| {
        app.update();
        let world = app.world_mut();
        let mut labels = world.query::<&Text>();
        assert_eq!(labels.iter(world).any(|text| text.0 == "3"), visible);
        assert!(labels.iter(world).any(|text| text.0 == "FIELD PACK"));
        let panel = world.resource::<Panel>();
        assert_eq!(panel.ui.selected, 2);
        assert_eq!(panel.grid.hover, visible.then_some(2));
    };
    let toggle = |app: &mut App| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::F5);
    };
    check(&mut app, true);
    toggle(&mut app);
    check(&mut app, false);
    toggle(&mut app);
    check(&mut app, true);
    toggle(&mut app);
    check(&mut app, false);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Escape,
        logical_key: Key::Escape,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    });
    check(&mut app, true);
}
