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

/// What the driver has to know about fuel, belt and engine, given in percent.
fn warnings(
    [fuel, belt, body]: [u32; 3],
    tuning: &Tuning,
) -> impl Iterator<Item = &'static str> + use<> {
    let (worn, weak) = (tuning.worn as u32, tuning.weak as u32);
    [
        (fuel == 0, "OUT OF FUEL. Get off and use a fuel can"),
        ((1..=20).contains(&fuel), "LOW FUEL"),
        (belt == 0, "BELT BROKE. Get off and use a spare belt"),
        ((1..=worn).contains(&belt), "BELT WORN. Less pull"),
        (body < weak, "DAMAGED. Less power"),
    ]
    .into_iter()
    .filter_map(|(bad, warning)| bad.then_some(warning))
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
    // The color only repeats what the words say.
    let mut tint = Color::srgb(0.87, 0.96, 1.);
    for warning in warnings([fuel, belt, body], &tuning) {
        line += &format!("\n{warning}");
        tint = Color::srgb(1., 0.68, 0.28);
    }
    color.set_if_neq(TextColor(tint));
    text.set_if_neq(Text::new(line));
    visible.set_if_neq(Visibility::Inherited);
}

#[test]
fn every_problem_is_said_in_words() {
    let tuning: Tuning = game_core::read_ron("../../config/upkeep.ron").unwrap();
    let said = |parts| warnings(parts, &tuning).collect::<Vec<_>>();
    assert!(said([100; 3]).is_empty());
    assert!(said([21, 16, 50]).is_empty());
    for (parts, words) in [
        ([0, 100, 100], "OUT OF FUEL"),
        ([20, 100, 100], "LOW FUEL"),
        ([100, 0, 100], "BELT BROKE"),
        ([100, 15, 100], "BELT WORN"),
        ([100, 100, 49], "DAMAGED"),
    ] {
        let said = said(parts);
        assert!(said.len() == 1 && said[0].starts_with(words), "{said:?}");
    }
    assert_eq!(said([0; 3]).len(), 3);
}
