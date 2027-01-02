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
    for slot in 0..game_network::CAPACITY {
        for (i, mat) in [&dark, &red, &dark, &wood].into_iter().enumerate() {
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
        let tip = hand + direction * 0.56 + Vec3::Y * lift;
        rods[slot] = Some([hand, hand.lerp(tip, 0.7), tip, hole]);
    }
    for (Segment(slot, i), mut transform, mut visibility) in &mut parts {
        let segment = if *i == 3 {
            sticks[*slot]
        } else {
            rods[*slot].map(|p| (p[*i], p[*i + 1]))
        };
        let Some((a, b)) = segment else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let radius = [0.022, 0.017, 0.007, 0.035][*i];
        *transform = Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(
                Vec3::Y,
                (b - a).normalize_or(Vec3::Y),
            ))
            .with_scale(Vec3::new(radius, a.distance(b), radius));
        visibility.set_if_neq(Visibility::Inherited);
    }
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
