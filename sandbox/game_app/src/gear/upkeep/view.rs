//! The service point at the camp and the gauges in the lower right corner.
use super::{meters::number, *};
use crate::{
    gear::{LocalWalker, Panel},
    multiplayer::SessionVehicle,
};
use bevy::text::FontSize;
use game_player::{NpcSnowmobile, Snowmobile};
use game_world::Phase;

#[derive(Component)]
pub(in crate::gear) struct Gauges;

pub(in crate::gear) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    let drum = meshes.add(Cylinder::new(0.3, 0.88));
    let red = materials.add(Color::srgb(0.72, 0.10, 0.07));
    let steel = materials.add(Color::srgb(0.13, 0.21, 0.24));
    let wood = materials.add(Color::srgb(0.62, 0.40, 0.22));
    // Two fuel drums beside a workbench with a tool box.
    for (mesh, material, at, size) in [
        (&drum, &red, [-0.75, 0.44, 0.], [1., 1., 1.]),
        (&drum, &red, [-0.75, 0.44, 0.66], [1., 1., 1.]),
        (&cube, &steel, [-0.75, 0.93, 0.], [0.12, 0.1, 0.12]),
        (&cube, &wood, [0.45, 0.78, 0.], [1.4, 0.08, 0.7]),
        (&cube, &wood, [-0.15, 0.37, 0.], [0.1, 0.74, 0.6]),
        (&cube, &wood, [1.05, 0.37, 0.], [0.1, 0.74, 0.6]),
        (&cube, &red, [0.55, 0.95, 0.], [0.55, 0.26, 0.28]),
        (&cube, &steel, [0.55, 1.11, 0.], [0.3, 0.05, 0.05]),
    ] {
        commands.spawn((
            DespawnOnExit(Phase::Sandbox),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(SERVICE_POINT + Vec3::from(at)).with_scale(size.into()),
        ));
    }
    commands.spawn((
        DespawnOnExit(Phase::Sandbox),
        Gauges,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(18.),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.02, 0.07, 0.10, 0.91)),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            right: px(22),
            bottom: px(102),
            padding: UiRect::all(px(14)),
            ..default()
        },
    ));
}

/// Speed and the state of the machine that the local player rides or stands beside.
pub(in crate::gear) fn draw(
    (world, tuning, panel, meters): (Res<WorldState>, Res<Tuning>, Res<Panel>, Res<Meters>),
    players: LocalWalker,
    machines: Query<(&Snowmobile, &Transform, Option<&SessionVehicle>), Without<NpcSnowmobile>>,
    mut gauges: Query<(&mut Text, &mut TextColor, &mut Visibility), With<Gauges>>,
) {
    let (Ok((mut text, mut color, mut visible)), Ok((player, pose, _))) =
        (gauges.single_mut(), players.single())
    else {
        return;
    };
    let ridden = machines
        .iter()
        .find(|(sled, ..)| sled.rider == Some(player));
    let shown = ridden.or_else(|| {
        machines
            .iter()
            .map(|machine| (machine, machine.1.translation.distance(pose.translation)))
            .filter(|(_, distance)| *distance <= REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(machine, _)| machine)
    });
    let state = shown
        .filter(|_| !panel.open && panel.showroom.is_none())
        .and_then(|(sled, _, vehicle)| {
            let id = number(vehicle);
            let left = meters
                .left(id)
                .or_else(|| Some(world.sleds.get(&id)?.parts()))?;
            Some((
                sled.speed,
                id,
                if meters.protected || world.garages.get(&id).is_some_and(|s| s.trial.is_some()) {
                    tuning.new_sled().parts()
                } else {
                    left
                },
            ))
        });
    let Some((speed, id, [fuel, belt, body])) = state else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    let percent = |value: f32, of: u32| (value / of as f32 * 100.).ceil() as u32;
    let [fuel, belt, body] = [
        percent(fuel, tuning.tank),
        percent(belt, WHOLE),
        percent(body, WHOLE),
    ];
    let mut line = String::new();
    if ridden.is_some() {
        line = format!("{:.0} km/h\n", speed.abs() * 3.6);
    }
    if let Some(slot) = world.garages.get(&id) {
        line += slot.kind().name();
        if slot.trial.is_some() {
            line += "   TEST RIDE";
        }
        line.push('\n');
    }
    if meters.protected {
        line += "DEV  Sled protected\n";
    }
    line += &format!("Fuel   {fuel:3} %\nBelt   {belt:3} %\nEngine {body:3} %");
    for (bad, advice) in [
        (fuel == 0, "OUT OF FUEL. Get off and use a fuel can"),
        (belt == 0, "BELT BROKE. Get off and use a spare belt"),
        (
            belt > 0 && belt < tuning.worn as u32,
            "BELT WORN. Less pull",
        ),
        (body < tuning.weak as u32, "DAMAGED. Less power"),
    ] {
        if bad {
            line += &format!("\n{advice}");
        }
    }
    let low = fuel <= 20 || belt <= tuning.worn as u32 || body < tuning.weak as u32;
    color.set_if_neq(TextColor(if low {
        Color::srgb(1., 0.68, 0.28)
    } else {
        Color::srgb(0.87, 0.96, 1.)
    }));
    text.set_if_neq(Text::new(line));
    visible.set_if_neq(Visibility::Inherited);
}
