use super::*;
use bevy::text::FontSize;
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
            bottom: px(22),
            padding: UiRect::all(px(14)),
            ..default()
        },
    ));
}
pub(super) fn draw(
    camp: Res<Camp>,
    defs: Res<Catalog>,
    panel: Res<Panel>,
    players: LocalWalker,
    machines: Snowmobiles,
    mut hud: Query<(&mut Text, &mut BackgroundColor), With<Hint>>,
    mut logs: Query<(&Log, &mut Visibility)>,
) {
    if camp.is_changed() {
        for (log, mut visible) in &mut logs {
            visible.set_if_neq(if log.0 < camp.logs {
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
    let Some(me) = camp.members.get(&id.map_or(HOST_ID, |p| p.0)) else {
        return;
    };
    let at = nearby(pose, machines.carries(player));
    let mut line = String::from("I   Backpack");
    if panel.open {
        line = format!(
            "FIELD KIT      {:.2} / {} kg\n",
            me.pack.grams() as f32 / 1000.,
            PACK / 1000
        );
        let chest = at == Some(Target::Chest);
        if chest {
            let _ = writeln!(
                line,
                "Cache          {:.2} / {} kg",
                camp.chest.grams() as f32 / 1000.,
                CHEST / 1000
            );
        }
        let list = rows(me, &camp, at);
        if list.is_empty() {
            line.push_str("\nEmpty");
        }
        let selected = panel.row.min(list.len().saturating_sub(1));
        let offset = selected.saturating_sub(7);
        for (i, action) in list.iter().enumerate().skip(offset).take(8) {
            let (id, source, label) = match action {
                Action::Store(id) => (*id, &me.pack, if chest { "Store" } else { "" }),
                Action::Take(id) => (*id, &camp.chest, "Take"),
                _ => continue,
            };
            let select = if i == selected { ">" } else { " " };
            let unit = source.0[&id];
            let _ = write!(
                line,
                "\n{select} {label}   {}  #{id}    {} g   {}%",
                defs.0[&unit.kind].name, unit.grams, unit.condition
            );
            if unit.kind == 5 {
                let _ = write!(line, "   {:.1} cm", fishing::length_cm(unit.grams));
            }
        }
        if !list.is_empty() {
            let _ = write!(
                line,
                "\n{}/{}   Weight / condition",
                selected + 1,
                list.len()
            );
        }
        if chest {
            line.push_str("\n\nUp / Down   Select     Enter   Move one");
        }
        line.push_str("\nI   Close");
    }
    let key = if machines.can_mount(player, pose.translation) {
        "F"
    } else {
        "E"
    };
    match at {
        Some(Target::Wood) if camp.logs > 0 => {
            let _ = write!(line, "\n{key}   Collect firewood  ({})", camp.logs);
        }
        Some(Target::Chest) if !panel.open => {
            let _ = write!(line, "\n{key}   Open supply cache");
        }
        _ => {}
    }
    let mut fishing_here = false;
    if !panel.open
        && !machines.carries(player)
        && let Some(hint) = fishing::hint(&camp, me, pose.translation)
    {
        fishing_here = true;
        let _ = write!(line, "\n{hint}");
    }
    if (at.is_some() || panel.open || fishing_here) && !panel.notice.is_empty() {
        let _ = write!(line, "\n{}", panel.notice);
    }
    if panel.save_error {
        line.push_str("\nSave unavailable. Original file preserved.");
    }
    background.set_if_neq(BackgroundColor(
        if !panel.open && matches!(me.line, fishing::Line::Bite(..)) {
            Color::srgb(0.65, 0.16, 0.015)
        } else {
            Color::srgba(0.02, 0.07, 0.10, 0.91)
        },
    ));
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
    camp: Res<Camp>,
    existing: Query<(), With<IceHole>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut kit: Local<Option<HoleKit>>,
) {
    // Holes are append-only for one session. All markers share one mesh and two materials.
    for hole in camp.holes.iter().skip(existing.iter().len()) {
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
