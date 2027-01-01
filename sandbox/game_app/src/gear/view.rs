//! The hint in the lower left corner and the props of the camp.
use super::{
    LocalWalker, Panel, fishing, items::Catalog, places::*, session::Ledger, upkeep,
    world::WorldState,
};
use bevy::{prelude::*, text::FontSize};
use game_camera::CameraTarget;
use game_network::HOST_ID;
use game_player::Snowmobiles;
use game_world::Phase;
use std::fmt::Write;

#[derive(Component)]
pub(super) struct Hint;
#[derive(Component)]
pub(super) struct Log(u8);

pub(super) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let ring = meshes.add(Annulus::new(0.165, 0.215));
    commands.spawn((
        DespawnOnExit(Phase::Sandbox),
        Mesh3d(ring),
        MeshMaterial3d(materials.add(Color::srgb(0.05, 0.98, 0.68))),
        Preview,
        Visibility::Hidden,
        Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    ));
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    let bark = materials.add(Color::srgb(0.39, 0.19, 0.09));
    let wood = materials.add(Color::srgb(0.83, 0.57, 0.31));
    let steel = materials.add(Color::srgb(0.13, 0.21, 0.24));
    let orange = materials.add(Color::srgb(0.96, 0.37, 0.07));
    let bundle = |p: Vec3, size: Vec3, material: &Handle<StandardMaterial>| {
        (
            DespawnOnExit(Phase::Sandbox),
            Mesh3d(cube.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(p).with_scale(size),
        )
    };
    for n in 0..12u8 {
        let at = PILE
            + Vec3::new(
                (f32::from(n % 4) - 1.5) * 0.20,
                0.1 + f32::from(n / 4) * 0.19,
                0.,
            );
        commands.spawn((bundle(at, Vec3::new(0.185, 0.18, 0.93), &bark), Log(n)));
        commands.spawn((
            bundle(at + Vec3::Z * 0.47, Vec3::new(0.16, 0.15, 0.02), &wood),
            Log(n),
        ));
    }
    for (offset, size, mat) in [
        ([0., 0.33, 0.], [1.38, 0.66, 0.86], &steel),
        ([0., 0.70, 0.], [1.44, 0.14, 0.92], &orange),
        ([0., 0.80, 0.], [1.39, 0.06, 0.89], &steel),
        ([0., 0.59, 0.45], [0.20, 0.24, 0.06], &wood),
    ] {
        commands.spawn(bundle(LOCKER + Vec3::from_array(offset), size.into(), mat));
    }
    commands.spawn((
        DespawnOnExit(Phase::Sandbox),
        Hint,
        Text::new("I   Backpack"),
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
    (panel, ledger): (Res<Panel>, Res<Ledger>),
    players: LocalWalker,
    machines: Snowmobiles,
    mut hud: Query<(&mut Text, &mut BackgroundColor), With<Hint>>,
    mut logs: Query<(&Log, &mut Visibility)>,
) {
    if world.is_changed() {
        for (log, mut visible) in &mut logs {
            visible.set_if_neq(if log.0 < world.logs {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
    let Ok((player, pose, id)) = players.single() else {
        return;
    };
    let Ok((mut text, mut background)) = hud.single_mut() else {
        return;
    };
    let Some(me) = world.members.get(&id.map_or(HOST_ID, |p| p.0)) else {
        return;
    };
    let at = nearby(pose, machines.carries(player));
    let mut line = String::from("I   Backpack");
    if let Some((_, u)) = me.pack.first(panel.ui.selected) {
        let _ = write!(line, "   /   {}", defs.0[&u.kind].name);
        if matches!(u.kind, 2..=4) && !machines.carries(player) {
            line.push_str("   LMB  Use");
        }
        if let Some(verb) = upkeep::verb(u.kind).filter(|_| !machines.carries(player)) {
            let _ = write!(line, " {}%   LMB  {verb}", u.condition);
        }
    }
    let key = if machines.can_mount(player, pose.translation) {
        "F"
    } else {
        "E"
    };
    match at {
        Some(Target::Wood) if world.logs > 0 => {
            let _ = write!(line, "\n{key}   Collect firewood  ({})", world.logs);
        }
        Some(Target::Service) => {
            let _ = write!(line, "\n{key}   Refuel and repair");
        }
        Some(Target::Shop) if !panel.open => {
            let _ = write!(line, "\n{key}   Open shop  ({} kr)", me.money);
        }
        Some(Target::Chest) if !panel.open => {
            let _ = write!(line, "\n{key}   Open supply cache");
        }
        _ => {}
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
    if !panel.open && !panel.notice.is_empty() && panel.notice != "Item moved" {
        let _ = write!(line, "\n{}", panel.notice);
    }
    if ledger.save_error {
        line.push_str("\nSave unavailable. Original file preserved.");
    }
    background.set_if_neq(BackgroundColor(if panel.open {
        Color::NONE
    } else if matches!(me.line, fishing::Line::Bite(..)) {
        Color::srgb(0.65, 0.16, 0.015)
    } else {
        Color::srgba(0.02, 0.07, 0.10, 0.91)
    }));
    if panel.open {
        line.clear()
    }
    text.set_if_neq(Text::new(line));
}

#[derive(Component)]
pub(super) struct IceHole;

type HoleKit = (
    Handle<Mesh>,
    Handle<StandardMaterial>,
    Handle<StandardMaterial>,
);
pub(super) fn holes(
    mut commands: Commands,
    world: Res<WorldState>,
    existing: Query<(), With<IceHole>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut kit: Local<Option<HoleKit>>,
) {
    // Holes are append-only for one session. All markers share one mesh and two materials.
    for hole in world.holes.iter().skip(existing.iter().len()) {
        let (disc, rim, water) = kit.get_or_insert_with(|| {
            (
                meshes.add(Cylinder::new(1., 0.018)),
                materials.add(Color::srgb(0.87, 0.96, 1.)),
                materials.add(Color::srgb(0.015, 0.065, 0.095)),
            )
        });
        let p = crate::wilds::lakes::surface(hole.point.into());
        let mark = |radius: f32, y: f32, mat: &Handle<StandardMaterial>| {
            (
                DespawnOnExit(Phase::Sandbox),
                Mesh3d(disc.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(p + Vec3::Y * y)
                    .with_scale(Vec3::new(radius, 1., radius)),
            )
        };
        commands.spawn((IceHole, mark(0.22, 0.008, rim)));
        commands.spawn(mark(0.155, 0.023, water));
    }
}

#[derive(Component)]
pub(super) struct Preview;
type PreviewMarker<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (
        With<Preview>,
        Without<CameraTarget>,
        Without<game_player::Snowmobile>,
    ),
>;
pub(super) fn preview(
    world: Res<WorldState>,
    panel: Res<Panel>,
    players: LocalWalker,
    machines: Snowmobiles,
    mut marker: PreviewMarker,
) {
    let Ok((mut pose, mut visible)) = marker.single_mut() else {
        return;
    };
    let position = (|| {
        let (e, actor, id) = players.single().ok()?;
        if panel.open || machines.carries(e) {
            return None;
        }
        let me = world.members.get(&id.map_or(HOST_ID, |p| p.0))?;
        if me.pack.first(panel.ui.selected)?.1.kind != 2 {
            return None;
        }
        fishing::placement(&world, me, actor.translation).ok()
    })();
    if let Some(p) = position {
        pose.translation = crate::wilds::lakes::surface(p) + Vec3::Y * 0.025;
        visible.set_if_neq(Visibility::Inherited);
    } else {
        visible.set_if_neq(Visibility::Hidden);
    }
}
