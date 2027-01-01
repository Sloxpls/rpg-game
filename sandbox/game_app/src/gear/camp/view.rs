//! The woodpile and the supply cache.
use crate::gear::{places::*, world::WorldState};
use bevy::prelude::*;
use game_world::Phase;

#[derive(Component)]
pub(in crate::gear) struct Log(u8);

pub(in crate::gear) fn spawn(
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
    for n in 0..super::LOGS {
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
}

/// Show as many logs as are left.
pub(in crate::gear) fn draw(world: Res<WorldState>, mut logs: Query<(&Log, &mut Visibility)>) {
    if !world.is_changed() {
        return;
    }
    for (log, mut visible) in &mut logs {
        visible.set_if_neq(if log.0 < world.logs {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
