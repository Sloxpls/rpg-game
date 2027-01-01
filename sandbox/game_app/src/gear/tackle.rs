//! Visual rods and lines share one mesh. No physics or network entities.
use super::{fishing::Line, world::WorldState};
use crate::wilds::lakes::surface;
use bevy::prelude::*;
use game_app::actors::SessionPlayer;
use game_core::Player;
use game_network::HOST_ID;
use game_world::Phase;

#[derive(Component)]
pub(super) struct Segment(usize, usize);

pub(super) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(Cylinder::new(1., 1.));
    let dark = mats.add(Color::srgb(0.04, 0.07, 0.09));
    let red = mats.add(Color::srgb(1., 0.19, 0.02));
    for slot in 0..game_network::CAPACITY {
        for (i, mat) in [&dark, &red, &dark].into_iter().enumerate() {
            commands.spawn((
                DespawnOnExit(Phase::Sandbox),
                Segment(slot, i),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Visibility::Hidden,
            ));
        }
    }
}

pub(super) fn animate(
    world: Res<WorldState>,
    time: Res<Time>,
    players: Query<(&Transform, Option<&SessionPlayer>), With<Player>>,
    mut parts: Query<(&Segment, &mut Transform, &mut Visibility), Without<Player>>,
) {
    let mut rods = [None; game_network::CAPACITY];
    for (slot, (pose, player)) in players.iter().take(rods.len()).enumerate() {
        let id = player.map_or(HOST_ID, |p| p.0);
        let Some(m) = world.members.get(&id) else {
            continue;
        };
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
            Line::Jigged(..) => 0.12 + 0.13 * (t * 9.).sin(),
            _ => 0.08,
        };
        let direction = (hole - hand).with_y(0.).try_normalize().unwrap_or(right);
        let tip = hand + direction * 0.56 + Vec3::Y * lift;
        rods[slot] = Some([hand, hand.lerp(tip, 0.7), tip, hole]);
    }
    for (Segment(slot, i), mut transform, mut visibility) in &mut parts {
        let Some(points) = rods[*slot] else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (a, b) = (points[*i], points[*i + 1]);
        let radius = [0.022, 0.017, 0.007][*i];
        *transform = Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(
                Vec3::Y,
                (b - a).normalize_or(Vec3::Y),
            ))
            .with_scale(Vec3::new(radius, a.distance(b), radius));
        visibility.set_if_neq(Visibility::Inherited);
    }
}
