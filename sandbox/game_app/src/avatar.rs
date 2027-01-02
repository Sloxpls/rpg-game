use bevy::{app::AnimationSystems, camera::visibility::VisibilitySystems, prelude::*};
use game_camera::{CheckSightLine, FirstPersonView};
use game_core::{GroundContact, Locomotion, Player};
use game_player::{PlaceSnowmobiles, Snowmobile};

mod exhaust;
mod outfit;
mod rider;
mod shape;
mod sled;
mod snow_dust;
pub use exhaust::smoke_texture;
pub use outfit::{Boots, Garment, Gloves, Headwear, Jacket, Outfit, Pants, RemoteOutfit};
pub use rider::RIDER_MODEL;
pub use sled::{Imported, SledVisual};

pub struct AvatarPlugin;

impl Plugin for AvatarPlugin {
    fn build(&self, app: &mut App) {
        exhaust::install(app);
        snow_dust::install(app);
        app.init_resource::<Outfit>()
            .add_systems(
                PostUpdate,
                (
                    avatar,
                    sled::build_sled,
                    sled::select_model,
                    sled::advance_rig,
                    sled::update_headlights,
                    sled::animate_parts,
                    sled::drive,
                    animate,
                    rider::load,
                    rider::spawn,
                    rider::dress,
                    rider::drive,
                )
                    .chain()
                    .after(PlaceSnowmobiles)
                    .before(AnimationSystems)
                    .before(TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                rider::steer_hands
                    .after(AnimationSystems)
                    .after(rider::drive)
                    .before(TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                show_players
                    .after(avatar)
                    .after(CheckSightLine)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

type PlayerAvatar = (With<Player>, With<Gait>);

fn show_players(
    view: Option<Res<FirstPersonView>>,
    mut players: Query<(Entity, &mut Visibility), PlayerAvatar>,
) {
    let first_person = view.and_then(|view| view.0);
    for (entity, mut visibility) in &mut players {
        visibility.set_if_neq(if first_person == Some(entity) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

// Animation state belongs to this particular visual rig, never to the controller.
#[derive(Component)]
struct Gait {
    last: Vec3,
    stride: f32,
    swing: f32,
    speed: f32,
    bend: f32,
    /// Direction of travel as the body sees it: right and forward.
    travel: Vec2,
}

impl Gait {
    fn advance(&mut self, pose: &Transform, dt: f32) {
        if dt <= 0. {
            return;
        }
        let step = (pose.translation - self.last).with_y(0.);
        let distance = step.length();
        self.last = pose.translation;
        let speed = distance / dt;
        self.speed += (speed.min(10.) - self.speed) * -(-dt / 0.075).exp_m1();
        // Longer steps at sprint speed. Keep phase continuous when stopping or turning.
        let run = ((speed - 4.) / 4.).clamp(0., 1.);
        self.stride = (self.stride + distance * (3. - run * 0.9)) % std::f32::consts::TAU;
        let target = (speed / 4.).min(1.) * 0.55 + run * 0.18;
        self.swing += (target - self.swing) * -(-dt / 0.075).exp_m1();
        if distance > 0.0001 {
            let local = pose.rotation.inverse() * step;
            let way = Vec2::new(local.x, -local.z).normalize_or_zero();
            self.travel = self.travel.lerp(way, -(-dt / 0.075).exp_m1());
        }
    }
}

/// Someone who lives here, built like a player but dressed for indoors. They look along -Z.
#[derive(Component, Clone)]
pub struct Figure {
    pub coat: Color,
    pub hat: Color,
    pub hair: Color,
    pub beard: bool,
    pub apron: bool,
}

#[derive(Component)]
enum Joint {
    Limb(f32, f32),
    Torso,
}

type Newcomer<'a> = (Entity, &'a Transform, Option<&'a Figure>);
type Arrived = Or<(Added<Player>, Added<Figure>)>;

fn avatar(
    mut commands: Commands,
    players: Query<Newcomer, Arrived>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (player, transform, figure) in &players {
        commands.entity(player).insert((
            Visibility::default(),
            Gait {
                last: transform.translation,
                stride: 0.,
                swing: 0.,
                speed: 0.,
                bend: 0.,
                travel: Vec2::Y,
            },
        ));
        let suit = materials.add(Color::srgb(0.09, 0.16, 0.28));
        let jacket = materials.add(figure.map_or(Color::srgb(1., 0.43, 0.055), |f| f.coat));
        let helmet = materials.add(Color::srgb(0.96, 0.95, 0.88));
        let torso = commands
            .spawn((
                ChildOf(player),
                Joint::Torso,
                Visibility::default(),
                Transform::from_xyz(0., 0.81, 0.),
            ))
            .id();
        let glass = materials.add(StandardMaterial {
            base_color: Color::srgb(0.05, 0.07, 0.10),
            perceptual_roughness: 0.15,
            ..default()
        });
        let mut part = |parent, size: Vec3, round, pos: Vec3, mat: &Handle<StandardMaterial>| {
            commands.spawn((
                ChildOf(parent),
                Mesh3d(meshes.add(shape::soft_box(size, round))),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(pos),
            ));
        };
        part(
            torso,
            Vec3::new(0.53, 0.64, 0.34),
            0.13,
            Vec3::Y * 0.29,
            &jacket,
        );
        if let Some(figure) = figure {
            let skin = materials.add(Color::srgb(0.80, 0.56, 0.43));
            let hat = materials.add(figure.hat);
            let hair = materials.add(figure.hair);
            let apron = materials.add(Color::srgb(0.80, 0.77, 0.68));
            for (size, round, at, mat) in [
                ([0.29, 0.34, 0.31], 0.11, [0., 0.78, 0.], &skin),
                ([0.33, 0.20, 0.35], 0.09, [0., 0.94, 0.01], &hat),
                ([0.35, 0.07, 0.37], 0.03, [0., 0.87, 0.01], &hat),
                ([0.31, 0.20, 0.14], 0.06, [0., 0.76, 0.11], &hair),
                ([0.06, 0.07, 0.07], 0.03, [0., 0.77, -0.17], &skin),
                ([0.035, 0.045, 0.02], 0.01, [-0.065, 0.82, -0.152], &glass),
                ([0.035, 0.045, 0.02], 0.01, [0.065, 0.82, -0.152], &glass),
            ] {
                part(torso, size.into(), round, at.into(), mat);
            }
            if figure.apron {
                let size = Vec3::new(0.40, 0.62, 0.03);
                part(torso, size, 0.01, Vec3::new(0., 0.20, -0.175), &apron);
            }
            if figure.beard {
                let size = Vec3::new(0.25, 0.17, 0.12);
                part(torso, size, 0.05, Vec3::new(0., 0.67, -0.12), &hair);
            }
        } else {
            part(
                torso,
                Vec3::new(0.4, 0.4, 0.42),
                0.17,
                Vec3::Y * 0.84,
                &helmet,
            );
            part(
                torso,
                Vec3::new(0.34, 0.16, 0.10),
                0.05,
                Vec3::new(0., 0.86, -0.185),
                &glass,
            );
            part(
                torso,
                Vec3::new(0.36, 0.44, 0.18),
                0.07,
                Vec3::new(0., 0.32, 0.24),
                &suit,
            );
        }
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
                    Mesh3d(meshes.add(shape::soft_box(Vec3::new(0.18, length, 0.23), 0.075))),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0., -length * 0.5, 0.),
                ));
            }
        }
    }
}

type Walker<'a> = (&'a Transform, &'a mut Gait, Option<&'a GroundContact>);
type Ridden<'a> = (
    &'a Snowmobile,
    &'a Transform,
    Has<sled::Imported>,
    Option<&'a crate::SledKind>,
);

fn animate(
    time: Res<Time>,
    mut walkers: Query<Walker, Without<Joint>>,
    machines: Query<Ridden, Without<Joint>>,
    mut joints: Query<(&Joint, &ChildOf, &mut Transform)>,
) {
    for (transform, mut gait, contact) in &mut walkers {
        let target = match contact {
            Some(c) if c.crouched => 1.,
            Some(c) if c.state == Locomotion::Landing => 0.32,
            _ => 0.,
        };
        gait.bend += (target - gait.bend) * -(-time.delta_secs() / 0.055).exp_m1();
        gait.advance(transform, time.delta_secs());
    }
    for (joint, parent, mut pose) in &mut joints {
        if let Ok((body, gait, _)) = walkers.get(parent.parent()) {
            let x = match joint {
                Joint::Torso => 0.,
                Joint::Limb(sign, height) if *height < 1. => 0.15 * sign,
                Joint::Limb(sign, _) => -0.36 * sign,
            };
            pose.scale = Vec3::ONE;
            (pose.translation.x, pose.translation.z) = (x, 0.);
            if let Some((sled, machine, imported, kind)) = machines
                .iter()
                .find(|(sled, ..)| sled.rider == Some(parent.parent()))
            {
                // The Spitfire has a longer saddle, lower boards and a closer grip.
                let (mut pivot, angle, spread) = match joint {
                    Joint::Torso if imported => (Vec3::new(0., 0.77, 0.37), 0.14, 0.),
                    Joint::Limb(sign, height) if *height < 1. && imported => {
                        // Shorten the straight leg to approximate a bent knee above the board.
                        pose.scale.y = 0.8;
                        (Vec3::new(0.265 * sign, 0.77, 0.37), 0.60, -0.29 * sign)
                    }
                    Joint::Limb(sign, _) if imported => {
                        (Vec3::new(-0.25 * sign, 1.30, 0.29), 0.98, 0.30 * sign)
                    }
                    Joint::Torso => (Vec3::new(x, 0.77, 0.), -0.22, 0.),
                    Joint::Limb(_, height) if *height < 1. => (Vec3::new(x, 0.77, 0.), 0.87, 0.),
                    Joint::Limb(..) => (Vec3::new(x, 1.3, 0.), 1.06, 0.),
                };
                if imported && kind.is_some_and(|k| *k != crate::SledKind::Spitfire) {
                    pivot.z -= 0.185;
                }
                // The rider follows the machine's tilt and leans into the turn.
                let tilt = body.rotation.inverse()
                    * machine.rotation
                    * Quat::from_rotation_z(-sled.ski_angle.clamp(-0.3, 0.3));
                pose.translation = tilt * pivot;
                pose.rotation = tilt * Quat::from_rotation_y(spread) * Quat::from_rotation_x(angle);
                continue;
            }
            let swing = gait.stride.sin() * gait.swing;
            // Side-step with short steps, so that the legs do not pass through each other.
            let (aside, ahead) = (gait.travel.x * 0.35, gait.travel.y.abs());
            match joint {
                Joint::Limb(sign, height) => {
                    let leg = *height < 1.;
                    pose.translation.y = height - if leg { 0.52 } else { 0.58 } * gait.bend;
                    let bend = if leg {
                        (pose.translation.y / height).clamp(0., 1.).acos()
                    } else {
                        -gait.bend * 0.55
                    };
                    let step = sign * swing * (1. - 0.75 * gait.bend);
                    let (ahead, aside) = if leg {
                        (ahead, aside)
                    } else {
                        (ahead.max(0.35), 0.)
                    };
                    pose.rotation = Quat::from_rotation_z(step * aside)
                        * Quat::from_rotation_x(step * ahead + bend);
                }
                Joint::Torso => {
                    pose.rotation = Quat::from_rotation_y(swing * 0.18 * ahead)
                        * Quat::from_rotation_x(-gait.swing * 0.16 * ahead - gait.bend * 0.55);
                    pose.translation.y = 0.81 - 0.52 * gait.bend - swing * swing * 0.10;
                }
            }
        }
    }
}

#[test]
fn stopping_blends_back_to_idle_without_resetting_phase() {
    let mut gait = Gait {
        last: Vec3::ZERO,
        stride: 0.,
        swing: 0.,
        speed: 0.,
        bend: 0.,
        travel: Vec2::Y,
    };
    let position = Transform::from_translation(Vec3::X * 0.4);
    gait.advance(&position, 0.1);
    let (phase, swing) = (gait.stride, gait.swing);
    gait.advance(&position, 0.016);
    assert_eq!(gait.stride, phase);
    assert!(gait.swing > 0. && gait.swing < swing);
    gait.advance(&position, 0.6);
    assert!(gait.swing < 0.001);
}

#[test]
fn travel_is_seen_from_the_body() {
    let facing = Quat::from_rotation_y(1.2);
    for (way, expected) in [
        (Vec3::NEG_Z, Vec2::Y),
        (Vec3::Z, Vec2::NEG_Y),
        (Vec3::X, Vec2::X),
        (Vec3::NEG_X, Vec2::NEG_X),
    ] {
        let mut gait = Gait {
            last: Vec3::ZERO,
            stride: 0.,
            swing: 0.,
            speed: 0.,
            bend: 0.,
            travel: Vec2::Y,
        };
        for step in 1..60 {
            let at = facing * way * step as f32 * 0.07;
            let pose = Transform::from_translation(at).with_rotation(facing);
            gait.advance(&pose, 1. / 60.);
        }
        assert!(gait.travel.distance(expected) < 0.01, "{:?}", gait.travel);
    }
}
