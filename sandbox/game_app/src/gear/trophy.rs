//! A held catch uses the same item on both peers. Pool the parts like the rods.
use super::{
    fishing::Line,
    items::{Catalog, Instance},
    world::WorldState,
    *,
};
use game_core::Player;
use game_network::HOST_ID;

#[derive(Component)]
pub(super) struct Part(usize, Transform);

pub(super) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(Sphere::new(1.).mesh().uv(12, 8));
    let silver = mats.add(Color::srgb(0.73, 0.82, 0.76));
    let back = mats.add(Color::srgb(0.17, 0.36, 0.34));
    let fin = mats.add(Color::srgb(0.83, 0.35, 0.12));
    let black = mats.add(Color::srgb(0.02, 0.03, 0.04));
    for slot in 0..game_network::CAPACITY + super::catch::LIMIT {
        // Normalized to one metre from tail to nose, suspended below the hand.
        for (mat, x, y, z, sx, sy, sz, tilt) in [
            (&silver, 0., -0.31, 0., 0.12, 0.40, 0.085, 0.),
            (&back, -0.05, -0.31, 0., 0.08, 0.36, 0.08, 0.),
            (&fin, -0.13, -0.33, 0., 0.045, 0.12, 0.018, -0.4),
            (&fin, -0.06, -0.77, 0., 0.045, 0.15, 0.018, -0.55),
            (&fin, 0.06, -0.77, 0., 0.045, 0.15, 0.018, 0.55),
            (&black, 0.025, -0.085, 0.069, 0.022, 0.022, 0.014, 0.),
            (&black, 0.025, -0.085, -0.069, 0.022, 0.022, 0.014, 0.),
        ] {
            let local = Transform::from_xyz(x, y, z)
                .with_scale(Vec3::new(sx, sy, sz))
                .with_rotation(Quat::from_rotation_z(tilt));
            commands.spawn((
                DespawnOnExit(Phase::Sandbox),
                Part(slot, local),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Visibility::Hidden,
            ));
        }
    }
}

pub(super) fn draw(
    camp: Res<WorldState>,
    defs: Res<Catalog>,
    players: Query<(&Transform, Option<&SessionPlayer>), With<Player>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility), Without<Player>>,
) {
    let mut hands = [None; game_network::CAPACITY + super::catch::LIMIT];
    for (hand, (pose, player)) in hands.iter_mut().zip(&players) {
        let id = player.map_or(HOST_ID, |p| p.0);
        let Some(m) = camp.members.get(&id) else {
            continue;
        };
        let u = match m.line {
            Line::Holding(serial) => m.pack.0[&serial],
            Line::Caught(kind, g, _) => Instance::new(kind, g),
            _ => continue,
        };
        let Some(fish) = &defs.0[&u.kind].fish else {
            continue;
        };
        let length = fish.length_cm(u.grams) * 0.01;
        *hand = Some(
            Transform::from_translation(
                pose.translation + pose.rotation * Vec3::new(0.49, 0.78, -0.10),
            )
            .with_rotation(pose.rotation * Quat::from_rotation_z(0.35))
            .with_scale(Vec3::splat(length)),
        );
    }
    for (slot, (&serial, d)) in camp.ground_fish.iter().enumerate() {
        let Some(fish) = &defs.0[&d.unit.kind].fish else {
            continue;
        };
        let length = fish.length_cm(d.unit.grams) * 0.01;
        hands[game_network::CAPACITY + slot] = Some(
            Transform::from_translation(Vec3::from(d.point) + Vec3::Y * (0.025 + length * 0.085))
                .with_rotation(
                    Quat::from_rotation_y(serial as f32 * 2.4)
                        * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                )
                .with_scale(Vec3::splat(length)),
        );
    }
    for (Part(slot, local), mut pose, mut visible) in &mut parts {
        if let Some(hand) = hands[*slot] {
            *pose = hand.mul_transform(*local);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}
