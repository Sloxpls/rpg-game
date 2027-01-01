//! Cosmetic rig driven by the resolved vehicle pose. No input or collision ownership.
use super::*;
use game_core::ExternalMotion;
mod model;
pub use model::SledVisual;
pub(super) use model::{Imported, drive};
use std::f32::consts::PI;

#[derive(Component, Default)]
pub(super) struct Rig {
    previous: Option<Vec3>,
    phase: f32,
    travel: f32,
    steering: f32,
    skis: [f32; 2],
    warning: Option<f32>,
    emitted: u32,
    carry: f32,
    speed: f32,
    depth: f32,
    seed: u32,
}

#[derive(Component)]
pub(super) enum Part {
    Ski(usize),
    Lug(usize),
    Warning,
}

#[derive(Component, Clone, Copy)]
pub(super) struct Headlight {
    low_power: f32,
    high_power: f32,
    low_range: f32,
    high_range: f32,
}

const WIDE_BEAM: Headlight = Headlight {
    low_power: 90_000.,
    high_power: 800_000.,
    low_range: 24.,
    high_range: 72.,
};
const DISTANCE_BEAM: Headlight = Headlight {
    low_power: 350_000.,
    high_power: 2_400_000.,
    low_range: 50.,
    high_range: 115.,
};
const FULL_BEAM_SPEED: f32 = 24.;

#[derive(Component)]
pub(super) struct Snow {
    body: Entity,
    slot: u32,
    /// Seconds left to live.
    life: f32,
    size: f32,
    velocity: Vec3,
    spin: Vec3,
    /// Height of the snow where the clump was thrown up.
    floor: f32,
}

const LUGS: usize = 22;
/// Snow clumps per machine, and how many of them fly up per metre in shallow snow.
const POOL: u32 = 240;
const FLAKES_PER_METRE: f32 = 7.;
/// Seconds a clump takes to melt into the snow after it lands.
const MELT: f32 = 0.35;
const RUN: f32 = 1.25;
const RADIUS: f32 = 0.15;
const ARC: f32 = PI * RADIUS;
const LOOP: f32 = 2. * (RUN + ARC);

// Bottom run moves towards +Z as the machine travels along -Z.
fn belt(index: usize, phase: f32) -> Transform {
    let d = (phase + index as f32 * LOOP / LUGS as f32).rem_euclid(LOOP);
    let (z, y, pitch) = if d < RUN {
        (d, -RADIUS, 0.)
    } else if d < RUN + ARC {
        let a = (d - RUN) / RADIUS;
        (RUN + RADIUS * a.sin(), -RADIUS * a.cos(), -a)
    } else if d < 2. * RUN + ARC {
        (2. * RUN + ARC - d, RADIUS, -PI)
    } else {
        let a = (d - 2. * RUN - ARC) / RADIUS;
        (-RADIUS * a.sin(), RADIUS * a.cos(), -PI - a)
    };
    Transform::from_xyz(0., 0.19 + y, z + 0.38 - RUN / 2.)
        .with_rotation(Quat::from_rotation_x(pitch))
        .with_scale(Vec3::new(0.56, 0.057, 0.055))
}

pub(super) fn build_sled(
    mut commands: Commands,
    server: Option<Res<AssetServer>>,
    visual: Option<Res<SledVisual>>,
    machines: Query<Entity, Added<Snowmobile>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for body in &machines {
        commands
            .entity(body)
            .insert((Rig::default(), Visibility::default()));
        // The narrow cone illuminates the trail without adding glare near the skis.
        for (beam, name, inner_angle, outer_angle, pitch) in [
            (WIDE_BEAM, "Snowmobile wide beam", 0.15, 0.35, -0.025),
            (
                DISTANCE_BEAM,
                "Snowmobile distance beam",
                0.06,
                0.12,
                -0.015,
            ),
        ] {
            commands.spawn((
                Name::new(name),
                ChildOf(body),
                beam,
                SpotLight {
                    color: Color::srgb(1., 0.94, 0.83),
                    intensity: 0.,
                    range: beam.low_range,
                    inner_angle,
                    outer_angle,
                    ..default()
                },
                Transform::from_xyz(0., 0.75, -1.32).with_rotation(Quat::from_rotation_x(pitch)),
                Visibility::Hidden,
            ));
        }
        if let (Some(server), Some(visual)) = (&server, &visual) {
            model::request(&mut commands, body, server, visual);
        }
        let charcoal = materials.add(Color::srgb(0.055, 0.085, 0.13));
        let mut glossy = |color, metallic, perceptual_roughness| {
            materials.add(StandardMaterial {
                base_color: color,
                metallic,
                perceptual_roughness,
                ..default()
            })
        };
        let paint = glossy(Color::srgb(0.10, 0.74, 0.16), 0., 0.28);
        let alloy = glossy(Color::srgb(0.47, 0.58, 0.67), 0.3, 0.4);
        let glass = glossy(Color::srgb(0.07, 0.20, 0.29), 0., 0.1);
        let lamp = materials.add(StandardMaterial {
            emissive: LinearRgba::rgb(3., 0.04, 0.01),
            ..default()
        });
        let cube = meshes.add(Cuboid::new(1., 1., 1.));
        let mut soft = |size: [f32; 3]| {
            let size = Vec3::from(size);
            meshes.add(super::shape::soft_box(size, size.min_element() * 0.42))
        };
        let warning = materials.add(StandardMaterial {
            base_color: Color::srgb(0.6, 0., 0.),
            emissive: LinearRgba::rgb(1.3, 0., 0.),
            ..default()
        });
        let powder = materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.98, 1.),
            emissive: LinearRgba::rgb(0.85, 0.95, 1.1),
            ..default()
        });
        for slot in 0..POOL {
            commands.spawn((
                Snow {
                    body,
                    slot,
                    life: 0.,
                    size: 0.,
                    velocity: Vec3::ZERO,
                    spin: Vec3::ZERO,
                    floor: 0.,
                },
                DespawnOnExit(game_world::Phase::Sandbox),
                bevy::light::NotShadowCaster,
                Mesh3d(cube.clone()),
                MeshMaterial3d(powder.clone()),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        for i in 0..LUGS {
            commands.spawn((
                ChildOf(body),
                model::Procedural,
                Part::Lug(i),
                Mesh3d(cube.clone()),
                MeshMaterial3d(alloy.clone()),
                belt(i, 0.),
            ));
        }
        for (side, x) in [-0.51, 0.51].into_iter().enumerate() {
            let ski = commands
                .spawn((
                    ChildOf(body),
                    model::Procedural,
                    Part::Ski(side),
                    Visibility::default(),
                    Transform::from_xyz(x, 0.075, -0.79),
                ))
                .id();
            for (size, at, pitch, mat) in [
                ([0.16, 0.08, 1.38], [0., 0., 0.], 0., &charcoal),
                ([0.16, 0.08, 0.34], [0., 0.07, -0.80], 0.52, &paint),
                ([0.045, 0.034, 1.18], [0., -0.049, 0.], 0., &alloy),
                ([0.045, 0.06, 0.42], [0., 0.11, -0.55], 0.24, &paint),
            ] {
                commands.spawn((
                    ChildOf(ski),
                    Mesh3d(soft(size)),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(at.into())
                        .with_rotation(Quat::from_rotation_x(pitch)),
                ));
            }
            // Dark housings keep the red flash readable against the bodywork.
            commands.spawn((
                ChildOf(body),
                model::Procedural,
                Mesh3d(cube.clone()),
                MeshMaterial3d(charcoal.clone()),
                Transform::from_xyz(x * 0.59, 0.53, 1.10).with_scale(Vec3::new(0.20, 0.19, 0.09)),
            ));
            commands.spawn((
                ChildOf(body),
                Part::Warning,
                Mesh3d(cube.clone()),
                MeshMaterial3d(warning.clone()),
                Visibility::Hidden,
                Transform::from_xyz(x * 0.59, 0.53, 1.123)
                    .with_scale(Vec3::new(0.165, 0.16, 0.105)),
            ));
        }
        let mut part = |size: [f32; 3], at: [f32; 3], pitch, color: &Handle<StandardMaterial>| {
            commands.spawn((
                ChildOf(body),
                model::Procedural,
                Mesh3d(soft(size)),
                MeshMaterial3d(color.clone()),
                Transform::from_translation(at.into()).with_rotation(Quat::from_rotation_x(pitch)),
            ));
        };
        part([0.52, 0.28, 1.25], [0., 0.20, 0.38], 0., &charcoal);
        part([0.86, 0.18, 2.1], [0., 0.44, 0.03], 0., &paint);
        part([0.52, 0.25, 1.1], [0., 0.63, 0.29], 0., &charcoal);
        part([0.76, 0.44, 0.95], [0., 0.68, -0.77], -0.18, &paint);
        part([0.64, 0.4, 0.08], [0., 1.01, -0.77], 0.42, &glass);
        part([0.88, 0.07, 0.08], [0., 1., -0.51], 0., &charcoal);
        part([0.42, 0.1, 0.08], [0., 0.51, 1.1], 0., &lamp);
        for x in [-0.51, 0.51] {
            part([0.08, 0.44, 0.09], [x, 0.28, -0.74], 0.28, &alloy);
            part([0.33, 0.1, 0.13], [x * 0.8, 0.43, -0.74], 0., &charcoal);
            part([0.15, 0.12, 0.26], [x * 0.75, 0.41, -0.52], 0., &charcoal);
        }
    }
}

impl Rig {
    fn advance(&mut self, pose: &Transform, sled: &Snowmobile, dt: f32) {
        self.steering = sled.ski_angle;
        self.skis = sled.skis;
        // A spinning track turns faster than the ground passes.
        self.travel = sled.slip * dt;
        self.phase = (self.phase + self.travel).rem_euclid(LOOP);
        self.warning = if sled.reverse && sled.rider.is_some() {
            Some((self.warning.unwrap_or(0.) + dt) % 0.64)
        } else {
            None
        };
        self.emitted = 0;
        self.speed = 0.;
        let previous = self.previous.take();
        if !sled.grounded || sled.rider.is_none() {
            self.carry = 0.;
            return;
        }
        self.previous = Some(pose.translation);
        let Some(last) = previous else { return };
        let delta = pose.translation - last;
        if dt <= 0. || delta.length() > dt * 110. + 0.05 {
            return;
        }
        let travel = delta.dot(*pose.forward());
        self.travel += travel;
        self.phase = (self.phase + travel).rem_euclid(LOOP);
        self.speed = travel / dt;
        if self.speed.abs() > 0.45 || sled.slip.abs() > 2. {
            self.carry += (travel.abs() + sled.slip.abs() * dt)
                * FLAKES_PER_METRE
                * (0.3 + sled.sink * 14.).min(4.);
            self.depth = sled.sink;
            self.emitted = (self.carry.floor() as u32).min(POOL);
            self.carry = self.carry.fract();
            self.seed = self.seed.wrapping_add(self.emitted);
        }
    }
}

pub(super) fn advance_rig(
    time: Res<Time>,
    mut machines: Query<(&Transform, &Snowmobile, &mut Rig)>,
) {
    for (pose, sled, mut rig) in &mut machines {
        rig.advance(pose, sled, time.delta_secs());
    }
}

pub(super) fn update_headlights(
    time: Res<Time>,
    machines: Query<(&Snowmobile, &Rig, Has<ExternalMotion>)>,
    mut lamps: Query<(&ChildOf, &Headlight, &mut SpotLight, &mut Visibility)>,
) {
    let blend = -(-time.delta_secs() / 0.16).exp_m1();
    for (parent, beam, mut lamp, mut visible) in &mut lamps {
        let Ok((sled, rig, replica)) = machines.get(parent.parent()) else {
            continue;
        };
        if sled.rider.is_none() {
            lamp.intensity = 0.;
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        let forward = if replica { rig.speed } else { sled.speed };
        let speed = if sled.reverse { 0. } else { forward };
        let fraction = (speed / FULL_BEAM_SPEED).clamp(0., 1.);
        let power_span = beam.high_power - beam.low_power;
        let target = beam.low_power + power_span * fraction * fraction;
        let previous = lamp.intensity.max(beam.low_power);
        lamp.intensity = previous + (target - previous) * blend;
        lamp.range = beam.low_range
            + (beam.high_range - beam.low_range) * (lamp.intensity - beam.low_power) / power_span;
        visible.set_if_neq(Visibility::Inherited);
    }
}

pub(super) fn animate_parts(
    rigs: Query<(&Rig, Has<Imported>)>,
    mut parts: Query<(&ChildOf, &Part, &mut Transform, &mut Visibility)>,
) {
    for (parent, part, mut pose, mut visible) in &mut parts {
        let Ok((rig, imported)) = rigs.get(parent.parent()) else {
            continue;
        };
        match part {
            Part::Ski(side) => {
                pose.rotation = Quat::from_rotation_y(-rig.steering);
                pose.translation.y = 0.075 + rig.skis[*side];
            }
            Part::Lug(i) => *pose = belt(*i, rig.phase),
            Part::Warning => {
                if imported {
                    pose.translation = Vec3::new(pose.translation.x.signum() * 0.09, 0.47, 1.12);
                    pose.scale = Vec3::new(0.115, 0.05, 0.025);
                }
                *visible = if rig.warning.is_some_and(|t| t < 0.32) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                }
            }
        }
    }
}

// World-space pool. No per-frame entity creation or material allocation.
pub(super) fn spray(
    time: Res<Time>,
    rigs: Query<(&Rig, &Transform), Without<Snow>>,
    mut particles: Query<(&mut Snow, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    for (mut snow, mut pose, mut visible) in &mut particles {
        let Ok((rig, body)) = rigs.get(snow.body) else {
            continue;
        };
        let index = (rig.seed % POOL + POOL - snow.slot) % POOL;
        if index < rig.emitted {
            let n = (rig.seed.wrapping_sub(index) % 4096) as f32;
            let lateral = (n * 2.4).sin();
            let lift = (n * 1.73).cos() * 0.5 + 0.5;
            let dir = rig.speed.signum();
            let strength = (rig.speed.abs() / 16.).min(1.);
            let deep = (rig.depth / 0.28).min(1.);
            let back = dir * index as f32 / FLAKES_PER_METRE / (1. + deep * 3.);
            // In a turn the outer ski throws every third clump to the side.
            let turn = rig.steering * strength * 6.;
            let (from, throw) = if n as u32 % 3 == 0 && turn.abs() > 0.15 {
                let out = -turn.signum();
                let push = turn.abs().min(1.) * (1. + deep);
                (
                    Vec3::new(out * 0.55, 0.06, -0.7 + back),
                    Vec3::new(out * (1.2 + lift * 2.6) * push, 0.9 + lift * 1.6, 0.4),
                )
            } else {
                let start = if dir > 0. { 1.13 } else { -0.41 };
                (
                    Vec3::new(lateral * 0.23, 0.12, start + back),
                    Vec3::new(
                        lateral * (1.45 + deep * 0.6),
                        0.8 + lift * (1.65 + deep * 2.2) + strength,
                        dir * (0.6 + strength * 2. + lift * deep * 2.),
                    ),
                )
            };
            pose.translation = body.translation + body.rotation * from;
            pose.rotation = Quat::from_euler(EulerRot::XYZ, n, n * 1.3, n * 0.7);
            snow.velocity = body.rotation * throw;
            snow.spin = Vec3::new(lateral, lift, -lateral) * 9.;
            // Mostly fine grains with a few larger clumps.
            snow.size = 0.018 + 0.026 * lift.powi(2) + 0.045 * deep * lift.powi(8);
            snow.floor = body.translation.y + rig.depth;
            snow.life = 2.;
            *visible = Visibility::Inherited;
        }
        if snow.life <= 0. {
            continue;
        }
        snow.life -= dt;
        if snow.life <= 0. {
            *visible = Visibility::Hidden;
            continue;
        }
        snow.velocity.y -= 9.81 * dt;
        let step = snow.velocity * dt;
        if snow.life > MELT {
            pose.translation += step;
            pose.rotation = Quat::from_scaled_axis(snow.spin * dt) * pose.rotation;
            if snow.velocity.y < 0. && pose.translation.y < snow.floor {
                snow.life = MELT;
            }
        }
        pose.scale = Vec3::splat(snow.size * (snow.life / MELT).min(1.));
    }
}

#[test]
fn headlight_uses_forward_speed_and_switches_off_when_parked() {
    let (low, high) = (WIDE_BEAM.low_power, WIDE_BEAM.high_power);
    let mut app = App::new();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_secs(1));
    app.insert_resource(time)
        .add_systems(Update, update_headlights);
    let sled = app
        .world_mut()
        .spawn((Snowmobile::default(), Rig::default()))
        .id();
    let lamp = app
        .world_mut()
        .spawn((
            ChildOf(sled),
            WIDE_BEAM,
            SpotLight {
                intensity: 0.,
                ..default()
            },
        ))
        .id();
    let intensity = |app: &App| app.world().get::<SpotLight>(lamp).unwrap().intensity;
    let distance = app
        .world_mut()
        .spawn((
            ChildOf(sled),
            DISTANCE_BEAM,
            SpotLight {
                intensity: 0.,
                ..default()
            },
        ))
        .id();
    let reach = |app: &App| app.world().get::<SpotLight>(distance).unwrap().range;
    app.update();
    assert_eq!(intensity(&app), 0.);
    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().rider = Some(Entity::PLACEHOLDER);
    app.update();
    assert_eq!(intensity(&app), low);
    assert_eq!(reach(&app), DISTANCE_BEAM.low_range);

    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().speed = 4.;
    app.update();
    let crawl = intensity(&app);
    assert!(crawl > low && crawl < high / 4.);
    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().speed = FULL_BEAM_SPEED;
    app.update();
    assert!(intensity(&app) > crawl * 6.);
    assert!(reach(&app) > 110.);

    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().reverse = true;
    app.update();
    assert!(intensity(&app) < low * 1.02);

    let mut replica = app.world_mut().entity_mut(sled);
    replica.insert(ExternalMotion);
    replica.get_mut::<Snowmobile>().unwrap().reverse = false;
    replica.get_mut::<Rig>().unwrap().speed = FULL_BEAM_SPEED / 2.;
    app.update();
    assert!((high / 4. ..high / 2.).contains(&intensity(&app)));

    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().rider = None;
    app.update();
    assert_eq!(intensity(&app), 0.);
    assert_eq!(
        app.world().get::<SpotLight>(distance).unwrap().intensity,
        0.
    );
    assert_eq!(
        app.world().get::<Visibility>(lamp),
        Some(&Visibility::Hidden)
    );
}

#[test]
fn track_follows_ground_travel_only_and_warning_flashes() {
    let mut rig = Rig::default();
    let mut sled = Snowmobile::ridden_by(Entity::PLACEHOLDER);
    sled.grounded = true;
    sled.sink = 0.06;
    let mut pose = Transform::default();
    rig.advance(&pose, &sled, 0.1);
    pose.translation.z = -1.;
    rig.advance(&pose, &sled, 0.1);
    assert_eq!(rig.phase, 1.);
    assert!(rig.emitted > 0);
    rig.advance(&pose, &sled, 0.1);
    assert_eq!(rig.emitted, 0);
    sled.reverse = true;
    pose.translation.z = 0.;
    rig.advance(&pose, &sled, 0.1);
    assert_eq!(rig.phase, 0.);
    assert!(rig.warning.unwrap() < 0.32);
    pose.translation.z = 1.;
    sled.grounded = false;
    rig.advance(&pose, &sled, 0.25);
    sled.grounded = true;
    assert!(rig.warning.unwrap() > 0.32);
    assert_eq!((rig.phase, rig.emitted), (0., 0));
    sled.rider = None;
    rig.advance(&pose, &sled, 0.1);
    assert!(rig.warning.is_none());
    assert!(belt(0, -0.01).translation.distance(belt(0, 0.).translation) < 0.011);
}
