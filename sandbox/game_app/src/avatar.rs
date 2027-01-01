use bevy::prelude::*;
use game_core::{GroundContact, Locomotion, Player};
use game_player::Snowmobile;

pub struct AvatarPlugin;

impl Plugin for AvatarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (avatar, build_sled, position_sled, animate)
                .chain()
                .before(TransformSystems::Propagate),
        );
    }
}

// Animation state belongs to this particular visual rig, never to the controller.
#[derive(Component)]
struct Gait {
    last: Vec3,
    stride: f32,
    swing: f32,
    bend: f32,
}

impl Gait {
    fn advance(&mut self, position: Vec3, dt: f32) {
        if dt <= 0. {
            return;
        }
        let distance = position.xz().distance(self.last.xz());
        self.last = position;
        let speed = distance / dt;
        // Longer steps at sprint speed. Keep phase continuous when stopping or turning.
        let run = ((speed - 4.) / 4.).clamp(0., 1.);
        self.stride = (self.stride + distance * (3. - run * 0.9)) % std::f32::consts::TAU;
        let target = (speed / 4.).min(1.) * 0.55 + run * 0.18;
        self.swing += (target - self.swing) * -(-dt / 0.075).exp_m1();
    }
}

#[derive(Component)]
enum Joint {
    Limb(f32, f32),
    Torso,
}

fn avatar(
    mut commands: Commands,
    players: Query<(Entity, &Transform), Added<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (player, transform) in &players {
        commands.entity(player).insert((
            Visibility::default(),
            Gait {
                last: transform.translation,
                stride: 0.,
                swing: 0.,
                bend: 0.,
            },
        ));
        let suit = materials.add(Color::srgb(0.09, 0.16, 0.28));
        let jacket = materials.add(Color::srgb(1., 0.43, 0.055));
        let helmet = materials.add(Color::srgb(0.96, 0.95, 0.88));
        let torso = commands
            .spawn((
                ChildOf(player),
                Joint::Torso,
                Visibility::default(),
                Transform::from_xyz(0., 0.81, 0.),
            ))
            .id();
        let mut part = |parent, size: Vec3, pos: Vec3, mat: &Handle<StandardMaterial>| {
            commands.spawn((
                ChildOf(parent),
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(pos),
            ));
        };
        part(torso, Vec3::new(0.53, 0.64, 0.34), Vec3::Y * 0.29, &jacket);
        part(torso, Vec3::new(0.4, 0.4, 0.4), Vec3::Y * 0.84, &helmet);
        part(
            torso,
            Vec3::new(0.36, 0.14, 0.06),
            Vec3::new(0., 0.85, -0.2),
            &suit,
        );
        part(
            torso,
            Vec3::new(0.36, 0.44, 0.18),
            Vec3::new(0., 0.32, 0.24),
            &suit,
        );
        for side in [-1., 1.] {
            for (x, y, length, sign, mat) in [
                (0.15, 0.81, 0.81, side, &suit),
                (0.36, 1.38, 0.65, -side, &jacket),
            ] {
                let pivot = commands
                    .spawn((
                        ChildOf(player),
                        Transform::from_xyz(x * side, y, 0.),
                        Visibility::default(),
                        Joint::Limb(sign, y),
                    ))
                    .id();
                commands.spawn((
                    ChildOf(pivot),
                    Mesh3d(meshes.add(Cuboid::new(0.18, length, 0.23))),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0., -length * 0.5, 0.),
                ));
            }
        }
    }
}

type Walker<'a> = (
    &'a Transform,
    &'a mut Gait,
    Option<&'a GroundContact>,
    Option<&'a Snowmobile>,
);

fn animate(
    time: Res<Time>,
    mut walkers: Query<Walker, Without<Joint>>,
    mut joints: Query<(&Joint, &ChildOf, &mut Transform)>,
) {
    for (transform, mut gait, contact, _) in &mut walkers {
        let target = match contact {
            Some(c) if c.crouched => 1.,
            Some(c) if c.state == Locomotion::Landing => 0.32,
            _ => 0.,
        };
        gait.bend += (target - gait.bend) * -(-time.delta_secs() / 0.055).exp_m1();
        gait.advance(transform.translation, time.delta_secs());
    }
    for (joint, parent, mut pose) in &mut joints {
        if let Ok((_, gait, _, sled)) = walkers.get(parent.parent()) {
            if sled.is_some_and(|s| s.parked.is_none()) {
                let (y, angle) = match joint {
                    Joint::Torso => (0.77, -0.22),
                    Joint::Limb(_, height) if *height < 1. => (0.77, 0.87),
                    Joint::Limb(..) => (1.3, 1.06),
                };
                pose.translation.y = y;
                pose.rotation = Quat::from_rotation_x(angle);
                continue;
            }
            let swing = gait.stride.sin() * gait.swing;
            match joint {
                Joint::Limb(sign, height) => {
                    let leg = *height < 1.;
                    pose.translation.y = height - if leg { 0.52 } else { 0.58 } * gait.bend;
                    let bend = if leg {
                        (pose.translation.y / height).clamp(0., 1.).acos()
                    } else {
                        -gait.bend * 0.55
                    };
                    pose.rotation =
                        Quat::from_rotation_x(sign * swing * (1. - 0.75 * gait.bend) + bend);
                }
                Joint::Torso => {
                    pose.rotation = Quat::from_rotation_y(swing * 0.18)
                        * Quat::from_rotation_x(-gait.swing * 0.16 - gait.bend * 0.55);
                    pose.translation.y = 0.81 - 0.52 * gait.bend - swing * swing * 0.10;
                }
            }
        }
    }
}

#[derive(Component)]
struct SledModel(Entity);

fn build_sled(
    mut commands: Commands,
    riders: Query<Entity, Added<Snowmobile>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for rider in &riders {
        let body = commands
            .spawn((
                SledModel(rider),
                DespawnOnExit(game_world::Phase::Sandbox),
                Transform::default(),
                Visibility::default(),
            ))
            .id();
        let charcoal = materials.add(Color::srgb(0.055, 0.085, 0.13));
        let red = materials.add(Color::srgb(0.92, 0.075, 0.04));
        let alloy = materials.add(Color::srgb(0.47, 0.58, 0.67));
        let glass = materials.add(Color::srgb(0.09, 0.28, 0.39));
        let lamp = materials.add(StandardMaterial {
            emissive: LinearRgba::rgb(3., 0.04, 0.01),
            ..default()
        });
        let cube = meshes.add(Cuboid::new(1., 1., 1.));
        let mut part = |size: [f32; 3], at: [f32; 3], pitch, color: &Handle<StandardMaterial>| {
            commands.spawn((
                ChildOf(body),
                Mesh3d(cube.clone()),
                MeshMaterial3d(color.clone()),
                Transform::from_translation(at.into())
                    .with_scale(size.into())
                    .with_rotation(Quat::from_rotation_x(pitch)),
            ));
        };
        part([0.52, 0.34, 1.55], [0., 0.21, 0.38], 0., &charcoal);
        for i in 0..8 {
            part(
                [0.56, 0.055, 0.06],
                [0., 0.065, -0.28 + i as f32 * 0.19],
                0.,
                &alloy,
            );
        }
        part([0.86, 0.18, 2.1], [0., 0.44, 0.03], 0., &red);
        part([0.52, 0.25, 1.1], [0., 0.63, 0.29], 0., &charcoal);
        part([0.76, 0.44, 0.95], [0., 0.68, -0.77], -0.18, &red);
        part([0.64, 0.4, 0.08], [0., 1.01, -0.77], 0.42, &glass);
        part([0.88, 0.07, 0.08], [0., 1., -0.51], 0., &charcoal);
        part([0.42, 0.1, 0.08], [0., 0.51, 1.1], 0., &lamp);
        for x in [-0.51, 0.51] {
            part([0.14, 0.08, 1.38], [x, 0.07, -0.79], 0., &charcoal);
            part([0.14, 0.08, 0.34], [x, 0.14, -1.59], 0.52, &red);
            part([0.08, 0.44, 0.09], [x, 0.28, -0.74], 0.28, &alloy);
            part([0.33, 0.1, 0.13], [x * 0.8, 0.43, -0.74], 0., &charcoal);
            part([0.15, 0.12, 0.26], [x * 0.75, 0.41, -0.52], 0., &charcoal);
        }
    }
}

fn position_sled(
    riders: Query<(&Transform, &Snowmobile, Option<&GroundContact>)>,
    mut models: Query<(&SledModel, &mut Transform), Without<Snowmobile>>,
) {
    for (model, mut pose) in &mut models {
        if let Ok((rider, sled, contact)) = riders.get(model.0) {
            *pose = sled.parked.unwrap_or_else(|| {
                let up = contact.and_then(|c| c.normal).unwrap_or(Vec3::Y);
                (*rider).with_rotation(Quat::from_rotation_arc(Vec3::Y, up) * rider.rotation)
            });
        }
    }
}

#[test]
fn stopping_blends_back_to_idle_without_resetting_phase() {
    let mut gait = Gait {
        last: Vec3::ZERO,
        stride: 0.,
        swing: 0.,
        bend: 0.,
    };
    let position = Vec3::X * 0.4;
    gait.advance(position, 0.1);
    let (phase, swing) = (gait.stride, gait.swing);
    gait.advance(position, 0.016);
    assert_eq!(gait.stride, phase);
    assert!(gait.swing > 0. && gait.swing < swing);
    gait.advance(position, 0.6);
    assert!(gait.swing < 0.001);
}
