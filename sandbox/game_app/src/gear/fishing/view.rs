//! Rods and lines, holes in the ice and the ring that shows where the auger drills.
use super::{AUGER, Line, placement};
use crate::{
    gear::{LocalWalker, Panel, world::WorldState},
    wilds::lakes::surface,
};
use bevy::prelude::*;
use game_app::actors::SessionPlayer;
use game_camera::CameraTarget;
use game_core::Player;
use game_network::HOST_ID;
use game_player::Snowmobiles;
use game_world::Phase;

#[derive(Component)]
pub(in crate::gear) struct Segment(usize, usize);

pub(in crate::gear) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(Cylinder::new(1., 1.));
    let dark = mats.add(Color::srgb(0.04, 0.07, 0.09));
    let red = mats.add(Color::srgb(1., 0.19, 0.02));
    let wood = mats.add(Color::srgb(0.65, 0.35, 0.13));
    let brass = mats.add(Color::srgb(0.99, 0.66, 0.19));
    let line = mats.add(Color::srgb(0.73, 0.91, 1.));
    let cork = mats.add(Color::srgb(0.87, 0.64, 0.35));
    for slot in 0..game_network::CAPACITY {
        for (i, mat) in [
            &dark, &red, &line, &wood, &cork, &dark, &brass, &red, &dark, &brass, &dark, &brass,
        ]
        .into_iter()
        .enumerate()
        {
            commands.spawn((
                DespawnOnExit(Phase::Sandbox),
                Segment(slot, i),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Visibility::Hidden,
            ));
        }
    }
    let ring = meshes.add(Annulus::new(0.165, 0.215));
    commands.spawn((
        DespawnOnExit(Phase::Sandbox),
        Mesh3d(ring),
        MeshMaterial3d(mats.add(Color::srgb(0.05, 0.98, 0.68))),
        Preview,
        Visibility::Hidden,
        Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    ));
}

pub(in crate::gear) fn rods(
    world: Res<WorldState>,
    time: Res<Time>,
    mut swings: Local<[(u8, f32); game_network::CAPACITY]>,
    players: Query<(&Transform, Option<&SessionPlayer>), With<Player>>,
    mut parts: Query<(&Segment, &mut Transform, &mut Visibility), Without<Player>>,
) {
    let mut sticks = [None; game_network::CAPACITY];
    let mut rods = [None; game_network::CAPACITY];
    for (slot, (pose, player)) in players.iter().take(rods.len()).enumerate() {
        let id = player.map_or(HOST_ID, |p| p.0);
        let Some(m) = world.members.get(&id) else {
            continue;
        };
        if let Line::Caught(_, g, left) = m.line {
            let (last, start) = &mut swings[slot];
            let t = time.elapsed_secs();
            if *last != left {
                *start = if left < crate::gear::catch::hits(g) {
                    t
                } else {
                    t - 1.
                };
                *last = left;
            }
            let phase = ((t - *start) / 0.28).clamp(0., 1.);
            if left > 0 || phase < 1. {
                let grip = pose.translation + pose.rotation * Vec3::new(-0.39, 0.8, -0.10);
                let angle = 2.18 - 2.24 * (phase * std::f32::consts::PI).sin();
                let end = grip + pose.rotation * Vec3::new(angle.cos(), angle.sin(), 0.) * 0.91;
                sticks[slot] = Some((grip, end));
            }
            continue;
        }
        if let Line::Holding(serial) = m.line
            && super::rod(m.pack.0[&serial].kind)
        {
            let hand = pose.translation + pose.rotation * Vec3::new(0.43, 0.78, -0.10);
            let bob = 0.035 * (time.elapsed_secs() * 2.6).sin();
            let tip = hand + pose.rotation * Vec3::new(0.22, 0.45 + bob, -0.63);
            rods[slot] = Some((hand, tip, None));
            continue;
        }
        let Some((i, ..)) = m.line.active() else {
            continue;
        };
        let hole = surface(world.holes[i].point.into());
        let right = pose.rotation * Vec3::X;
        let delta = hole - pose.translation;
        let hand = pose.translation
            + Vec3::Y * 0.78
            + right * if delta.dot(right) < 0. { -0.36 } else { 0.36 };
        let t = time.elapsed_secs();
        let lift = match m.line {
            Line::Bite(..) => -0.24 + 0.07 * (t * 27.).sin(),
            Line::Reeling(_, _, _, left) => {
                0.22 + 0.12 * (t * 12.).sin() + 0.12 * f32::from(left % 2)
            }
            Line::Jigged(..) => 0.12 + 0.13 * (t * 9.).sin(),
            _ => 0.08,
        };
        let direction = (hole - hand).with_y(0.).try_normalize().unwrap_or(right);
        let tip = hand + direction * 0.68 + Vec3::Y * lift;
        rods[slot] = Some((hand, tip, Some(hole)));
    }
    for (Segment(slot, i), mut transform, mut visibility) in &mut parts {
        let segment = if *i == 3 {
            sticks[*slot].map(|(a, b)| (a, b, 0.035))
        } else {
            rods[*slot].and_then(|(hand, tip, hole)| rod_part(*i, hand, tip, hole))
        };
        let Some((a, b, radius)) = segment else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        *transform = Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(
                Vec3::Y,
                (b - a).normalize_or(Vec3::Y),
            ))
            .with_scale(Vec3::new(radius, a.distance(b), radius));
        visibility.set_if_neq(Visibility::Inherited);
    }
}

/// The reel axle is perpendicular to the blank. Only a lowered jig needs a line.
fn rod_part(i: usize, hand: Vec3, tip: Vec3, hole: Option<Vec3>) -> Option<(Vec3, Vec3, f32)> {
    let axis = (tip - hand).normalize_or(Vec3::NEG_Z);
    let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
    let reel = hand + axis * 0.16 - Vec3::Y * 0.066;
    let shaft = |d: f32| hand + axis * d;
    let axle = |d: f32| reel + side * d;
    let bend = hand.lerp(tip, 0.72) + Vec3::Y * if hole.is_some() { 0.046 } else { 0. };
    let crank = axle(0.061) + Vec3::Y * 0.047;
    Some(match i {
        0 => (shaft(0.12), bend, 0.018),
        1 => (bend, tip, 0.012),
        2 => (tip, hole?, 0.005),
        4 => (shaft(-0.15), shaft(0.12), 0.036),
        5 => (shaft(-0.18), shaft(-0.15), 0.04),
        6 => (shaft(0.11), shaft(0.15), 0.035),
        7 => (axle(-0.04), axle(0.04), 0.086),
        8 => (axle(0.04), axle(0.053), 0.068),
        9 => (axle(0.053), axle(0.068), 0.022),
        10 => (crank, crank + side * 0.04, 0.014),
        11 => (axle(-0.055), axle(-0.04), 0.06),
        _ => return None,
    })
}

#[derive(Component)]
pub(in crate::gear) struct IceHole;

type HoleKit = (
    Handle<Mesh>,
    Handle<StandardMaterial>,
    Handle<StandardMaterial>,
);
pub(in crate::gear) fn holes(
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
        let p = surface(hole.point.into());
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
pub(in crate::gear) struct Preview;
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
pub(in crate::gear) fn preview(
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
        if me.pack.first(panel.ui.selected)?.1.kind != AUGER {
            return None;
        }
        placement(&world, me, actor.translation).ok()
    })();
    if let Some(p) = position {
        pose.translation = surface(p) + Vec3::Y * 0.025;
        visible.set_if_neq(Visibility::Inherited);
    } else {
        visible.set_if_neq(Visibility::Hidden);
    }
}
