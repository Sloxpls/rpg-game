// Cosmetic world-space powder and track spray. Riding physics are unchanged.
use super::sled::Rig;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, VisibilitySystems},
    image::ImageSampler,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use game_player::Snowmobile;
use game_world::Phase;
use std::collections::HashMap;

const MAX_PARTICLES: usize = 2400;
const EMIT_RANGE: f32 = 95.;
// Match the procedural belt (sled.rs): 0.56 m wide, 0.15 m radius,
// rear axle at z=1.005 and front axle at z=-0.245.
const TRACK_HALF_WIDTH: f32 = 0.28;
const TRACK_RADIUS: f32 = 0.15;
const TRACK_REAR_AXLE: f32 = 1.005;
const TRACK_FRONT_AXLE: f32 = -0.245;
const MAX_MOUNDS: usize = 96;
const MW: usize = 7;
const ML: usize = 7;
const MV: usize = MW * ML;
const REAR_LAMP: Vec3 = Vec3::new(0., 0.51, 1.12);

#[derive(Component)]
struct PowderCloud;

#[derive(Component)]
struct SnowMounds;

#[derive(Resource, Default)]
struct Powder {
    previous: HashMap<Entity, Vec3>,
    particles: Vec<Particle>,
    mounds: Vec<Mound>,
    seed: u32,
}

struct Mound {
    owner: Entity,
    center: Vec3,
    ground: [Vec3; MV],
    height: f32,
    age: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Dust,
    Spray,
    Grain,
}

struct Particle {
    layer: Layer,
    position: Vec3,
    velocity: Vec3,
    floor: f32,
    age: f32,
    life: f32,
    radius: f32,
    growth: f32,
    opacity: f32,
    angle: f32,
    spin: f32,
}

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        app.init_resource::<Powder>()
            .add_systems(OnEnter(Phase::Sandbox), spawn)
            .add_systems(
                PostUpdate,
                update
                    .after(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate)
                    .run_if(in_state(Phase::Sandbox)),
            );
    }
}

fn spawn(
    mut commands: Commands,
    mut state: ResMut<Powder>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    *state = Powder {
        seed: 0x931a_08e7,
        particles: Vec::with_capacity(MAX_PARTICLES),
        mounds: Vec::with_capacity(MAX_MOUNDS),
        ..default()
    };
    let indices = (0..MAX_PARTICLES as u32)
        .flat_map(|i| [4 * i, 4 * i + 1, 4 * i + 2, 4 * i, 4 * i + 2, 4 * i + 3])
        .collect();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_indices(Indices::U32(indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.; 3]; 4 * MAX_PARTICLES])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            [[0., 0.], [0., 1.], [1., 1.], [1., 0.]].repeat(MAX_PARTICLES),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.; 4]; 4 * MAX_PARTICLES]);
    commands.spawn((
        PowderCloud,
        Name::new("Track powder cloud"),
        DespawnOnExit(Phase::Sandbox),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            base_color_texture: Some(images.add(powder_texture())),
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
    let indices = (0..MAX_MOUNDS).flat_map(|m| {
        (0..ML - 1).flat_map(move |z| {
            (0..MW - 1).flat_map(move |x| {
                let i = (m * MV + z * MW + x) as u32;
                [i, i + MW as u32, i + 1,
                 i + 1, i + MW as u32, i + MW as u32 + 1]
            })
        })
    }).collect();
    let mound_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_indices(Indices::U32(indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.; 3]; MAX_MOUNDS * MV])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; MAX_MOUNDS * MV]);
    commands.spawn((
        SnowMounds, Name::new("Settling track snow"),
        DespawnOnExit(Phase::Sandbox),
        Mesh3d(meshes.add(mound_mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.91, 0.94, 0.97),
            perceptual_roughness: 0.96,
            cull_mode: None,
            ..default()
        })),
        Transform::default(), Visibility::Hidden, NoFrustumCulling, NotShadowCaster,
    ));
}

fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 16_777_216.
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Track speed breaks up the snow; actual travel spreads it into a powder wake.
fn powder_mix(track_speed: f32, ground_speed: f32) -> f32 {
    let pulverized = smooth((track_speed.abs() - 2.2) / 10.3);
    let wake = smooth(ground_speed.abs() / 8.3);
    pulverized * (0.45 + 0.55 * wake)
}

// Center the mound behind the exit roller; follow the actual terrain at
// each sampled point instead of attaching the pile to the moving machine.
fn new_mound(
    owner: Entity, center: Vec3, rear: Vec3, deep: f32, scene: &game_physics::SceneQuery,
) -> Option<Mound> {
    let rear = rear.with_y(0.).normalize_or_zero();
    if rear.length_squared() < 0.5 { return None }
    let right = Vec3::Y.cross(rear);
    let mut ground = [Vec3::ZERO; MV];
    let width = TRACK_HALF_WIDTH * (0.90 + 0.22 * deep);
    let length = 0.30 + 0.10 * deep;
    for z in 0..ML {
        let v = z as f32 / (ML - 1) as f32 * 2. - 1.;
        for x in 0..MW {
            let u = x as f32 / (MW - 1) as f32 * 2. - 1.;
            let at = center + right * u * width + rear * v * length;
            let cast = at + Vec3::Y * 0.70;
            let hit = scene.ray(cast, Dir3::NEG_Y, 1.50)?;
            let floor = cast - Vec3::Y * hit.distance;
            // Do not put an artificial bank over a cliff, hole or tall prop.
            if (floor.y - center.y).abs() > 0.58 { return None }
            ground[z * MW + x] = floor - Vec3::Y * 0.004;
        }
    }
    Some(Mound { owner, center: ground[MV / 2], ground, height: 0., age: 0. })
}

fn bank_profile(x: usize, z: usize) -> f32 {
    let u = x as f32 / (MW - 1) as f32 * 2. - 1.;
    let v = z as f32 / (ML - 1) as f32 * 2. - 1.;
    // Rounded crest, slightly steeper toward the sled, feathered edges.
    let across = (1. - u * u).max(0.).powf(1.25);
    let along = (1. - v.abs()).max(0.).powf(0.75) * (1. - 0.18 * v);
    across * along * (0.93 + 0.07 * (x as f32 * 3.2 + z as f32 * 1.7).sin())
}

fn render_mounds(state: &Powder, mesh: &mut Mesh) {
    let mut positions = vec![[0.; 3]; MAX_MOUNDS * MV];
    let mut normals = vec![[0., 1., 0.]; MAX_MOUNDS * MV];
    for (m, bank) in state.mounds.iter().enumerate() {
        let mut points = bank.ground;
        let height = bank.height * (1. - smooth((bank.age - 1.2) / 4.0));
        for z in 0..ML {
            for x in 0..MW {
                let i = z * MW + x;
                points[i].y += height * bank_profile(x, z);
                positions[m * MV + i] = points[i].to_array();
            }
        }
        for z in 0..ML {
            for x in 0..MW {
                let dx = points[z * MW + (x + 1).min(MW - 1)]
                    - points[z * MW + x.saturating_sub(1)];
                let dz = points[(z + 1).min(ML - 1) * MW + x]
                    - points[z.saturating_sub(1) * MW + x];
                let normal = dz.cross(dx).normalize_or_zero();
                // Reversed track travel may reverse winding; normals still point up.
                let normal = if normal.y < 0. { -normal } else { normal };
                normals[m * MV + z * MW + x] = normal.to_array();
            }
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
}

impl Particle {
    fn advance(&mut self, dt: f32) {
        self.age += dt;
        self.angle += self.spin * dt;
        match self.layer {
            Layer::Dust => {
                // The initial jet rolls out of the track, then becomes drifting powder.
                let swirl = Vec3::new(
                    (self.angle + self.age * 1.7).sin() * 0.32,
                    (self.angle * 2. + self.age * 2.1).cos() * 0.23,
                    (self.angle - self.age).cos() * 0.24,
                ) * smooth(self.age / 0.4);
                let wind = Vec3::new(0.20, -0.18, 0.13) + swirl;
                self.velocity += (wind - self.velocity) * (1. - (-dt / 0.48).exp());
                self.radius += self.growth * dt / (1. + self.age * 0.85);
            }
            Layer::Spray | Layer::Grain => {
                let drag = if self.layer == Layer::Spray { 1.7 } else { 0.75 };
                self.velocity *= (-dt * drag).exp();
                self.velocity.y -= 9.81 * dt;
            }
        }
        self.position += self.velocity * dt;
        if self.position.y < self.floor {
            self.position.y = self.floor;
            self.velocity.y = self.velocity.y.max(0.);
            if self.layer != Layer::Dust {
                self.age = self.age.max(self.life - 0.12);
            }
        }
    }

    fn alpha(&self) -> f32 {
        // Solid chunks remain solid until they settle; they do not
        // evaporate in flight like the suspended powder.
        if self.layer == Layer::Grain {
            return self.opacity * smooth((self.life - self.age) / 0.10);
        }
        let age = self.age / self.life;
        let fade_in = smooth((self.age + 0.018) / if self.layer == Layer::Dust { 0.085 } else { 0.025 });
        let fade_out = 1. - smooth((age - 0.12) / 0.88);
        // As the cloud grows, the same snow mass is spread out.
        let dilution = if self.layer == Layer::Dust {
            (0.30 / self.radius.max(0.30)).powf(0.72)
        } else { 1. };
        self.opacity * fade_in * fade_out * dilution
    }
}

#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    mut state: ResMut<Powder>,
    machines: Query<(Entity, &Snowmobile, &Rig, &GlobalTransform)>,
    cameras: Query<(&GlobalTransform, Option<&AmbientLight>), With<Camera3d>>,
    directional: Query<(&DirectionalLight, &GlobalTransform)>,
    headlights: Query<(&SpotLight, &GlobalTransform)>,
    mut cloud: Query<(&Mesh3d, &mut Visibility), (With<PowderCloud>, Without<SnowMounds>)>,
    mut banks: Query<(&Mesh3d, &mut Visibility), (With<SnowMounds>, Without<PowderCloud>)>,
    scene: game_physics::SceneQuery,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some((camera, ambient)) = cameras.iter().next() else { return };
    let Ok((handle, mut visibility)) = cloud.single_mut() else { return };
    let dt = time.delta_secs().clamp(0., 0.1);
    if dt <= 0. { return }
    let origin = camera.translation();
    let state = &mut *state;
    for p in &mut state.particles {
        p.advance(dt);
    }
    state.particles.retain(|p| p.age < p.life && p.position.distance_squared(origin) < 145. * 145.);
    state.previous.retain(|id, _| machines.get(*id).is_ok());
    for bank in &mut state.mounds { bank.age += dt; }
    state.mounds.retain(|b| b.age < 5.2 && b.center.distance_squared(origin) < 70. * 70.);

    // Tail lights are approximated as a short red light cone from the actual
    // rear lamp location of the procedural rig. Brake lights scatter more.
    let mut tails = Vec::new();
    for (entity, sled, rig, pose) in &machines {
        let position = pose.translation();
        let rotation = pose.rotation();
        let previous = state.previous.insert(entity, position).unwrap_or(position);
        if position.distance_squared(origin) > EMIT_RANGE * EMIT_RANGE {
            continue;
        }
        if sled.rider.is_some() {
            tails.push((
                position + rotation * REAR_LAMP,
                rotation * Vec3::Z,
                if sled.brake { 1.0 } else { 0.43 },
            ));
        }
        let (count, ground_speed, depth) = rig.snow_output();
        if !sled.grounded || sled.rider.is_none() {
            continue;
        }
        // Positive track speed throws backwards in body space (+Z).
        let track_speed = ground_speed + sled.slip;
        let direction = track_speed.signum();
        let strength = (track_speed.abs() / 24.).clamp(0., 1.);
        let deep = (depth / 0.28).clamp(0., 1.);
        let fine_mix = powder_mix(track_speed, ground_speed);
        let coarse = 1. - fine_mix;
        let axle = if direction >= 0. { TRACK_REAR_AXLE } else { TRACK_FRONT_AXLE };
        // At slow speed the rotating track pushes a compact bank into its own
        // wake. More sink and belt slip produce a slightly higher bank.
        let bank_drive = smooth((track_speed.abs() - 0.55) / 3.0)
            * (1. - smooth((ground_speed.abs() - 2.) / 3.5))
            * smooth((depth - 0.035) / 0.20);
        if bank_drive > 0.025 {
            let rear = rotation * Vec3::Z * direction;
            let center = position + rotation * Vec3::new(0., 0., axle + direction * (TRACK_RADIUS + 0.28))
                + Vec3::Y * depth;
            let target_height = (0.045 + 0.16 * bank_drive)
                * (0.8 + 0.2 * (sled.slip.abs() / 4.).clamp(0., 1.));
            if let Some(bank) = state.mounds.iter_mut().rev().find(|b| {
                b.owner == entity && b.center.with_y(center.y).distance_squared(center) < 0.55 * 0.55
            }) {
                bank.age = 0.;
                bank.height += (target_height - bank.height).max(0.) * (1. - (-dt * 9.).exp());
            } else if state.mounds.len() < MAX_MOUNDS {
                if let Some(mut bank) = new_mound(entity, center, rear, deep, &scene) {
                    bank.height = target_height * 0.30;
                    state.mounds.push(bank);
                }
            }
        }
        if count == 0 { continue }
        let previous = if previous.distance(position) > dt * 110. + 0.2 {
            position
        } else {
            previous
        };
        let turn = rig.steering.clamp(-0.75, 0.75) * strength;
        // Many overlapping fine wisps instead of widely spaced round puffs.
        let count = count * if deep > 0.25 { 3 } else { 2 };
        let surface_velocity = (position - previous) / dt;
        for i in 0..count {
            if state.particles.len() >= MAX_PARTICLES { break }
            let seed = &mut state.seed;
            let roll = random(seed);
            let dust_share = (0.50 + 0.20 * deep) * fine_mix;
            let spray_share = (0.12 + (0.35 - 0.20 * deep) * fine_mix).min(0.47);
            let layer = if roll < dust_share {
                Layer::Dust
            } else if roll < dust_share + spray_share {
                Layer::Spray
            } else {
                Layer::Grain
            };
            let side = random(seed) * 2. - 1.;
            let lift = random(seed);
            let (radius, growth, life, opacity) = match layer {
                Layer::Dust => (
                    0.16 + 0.13 * lift + 0.08 * deep,
                    0.32 + 0.35 * deep + 0.12 * strength,
                    1.10 + 1.25 * deep + random(seed) * 0.45,
                    (0.13 + 0.18 * deep) * (0.35 + 0.65 * strength.max(deep))
                        * (0.35 + 0.65 * fine_mix),
                ),
                Layer::Spray => (0.017 + 0.022 * lift, 0., 0.55 + lift * 0.60, 0.85),
                Layer::Grain => (
                    0.022 + 0.027 * lift + coarse * (0.007 + 0.016 * deep * lift.powi(3)),
                    0.,
                    0.90 + lift * 0.4,
                    1.,
                ),
            };
            let f = (i as f32 + random(seed)) / count as f32;
            let body = previous.lerp(position, f);
            // Grain exits along the rising belt around its end roller.
            // Keep the source within the track width at every speed.
            let arc = 0.35 + random(seed) * 0.95;
            let local = Vec3::new(side * TRACK_HALF_WIDTH * 0.94,
                0.19 - TRACK_RADIUS * arc.cos(),
                axle + direction * TRACK_RADIUS * arc.sin());
            let floor = body.y + depth;
            let mut at = body + rotation * local;
            at.y = at.y.max(floor + 0.035);
            let upward = (0.60 + lift * (1.4 + 2.8 * deep)) * (0.55 + strength * 1.15);
            // Preserve the high speed powder wake. At crawling speeds give
            // the grain a more upright, narrower short rooster tail.
            let slow_up = 0.7 + 1.65 * lift + 0.65 * deep;
            let jet = rotation * Vec3::new(
                side * ((0.15 + deep * 0.22) * coarse
                    + (0.6 + 1.7 * deep + 0.7 * strength) * fine_mix) - turn * 2.8,
                slow_up * coarse + upward * fine_mix,
                direction * ((0.65 + lift * 0.70) * coarse
                    + (1.1 + (4.4 + lift * 2.7) * strength) * fine_mix),
            );
            let throw_scale = 0.25 + 0.75 * smooth(track_speed.abs() / 12.5);
            let velocity = jet * throw_scale + surface_velocity.with_y(0.) * (0.08 + 0.12 * strength);
            let mut p = Particle {
                layer,
                position: at,
                velocity,
                floor,
                age: 0.,
                life,
                radius,
                growth,
                opacity,
                angle: random(seed) * std::f32::consts::TAU,
                spin: (random(seed) - 0.5) * if layer == Layer::Grain { 11. } else { 1.8 },
            };
            // Age within the emission interval, eliminating the stacked
            // sheets that would otherwise appear at lower frame rates.
            p.advance((1. - f) * dt);
            state.particles.push(p);
        }
    }

    if let Ok((bank_handle, mut bank_visibility)) = banks.single_mut() {
        bank_visibility.set_if_neq(if state.mounds.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
        if !state.mounds.is_empty() {
            if let Some(mut bank_mesh) = meshes.get_mut(&bank_handle.0) {
                render_mounds(state, &mut bank_mesh);
            }
        }
    }
    let Some(mut mesh) = meshes.get_mut(&handle.0) else { return };
    visibility.set_if_neq(if state.particles.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    let right = camera.rotation() * Vec3::X;
    let up = camera.rotation() * Vec3::Y;
    let forward = camera.rotation() * Vec3::NEG_Z;
    let sky = ambient.map_or(0.18, |a| (a.brightness / 900.).clamp(0.025, 0.85));
    let (sunward, sun_strength, sun_tint) = directional
        .iter()
        .max_by(|a, b| a.0.illuminance.total_cmp(&b.0.illuminance))
        .map(|(light, pose)| {
            let c = light.color.to_linear();
            (pose.rotation() * Vec3::Z,
             (light.illuminance / 13500.).clamp(0., 1.).sqrt(),
             Vec3::new(c.red, c.green, c.blue))
        })
        .unwrap_or((Vec3::Y, 0., Vec3::ONE));
    let mut order: Vec<_> = (0..state.particles.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        forward.dot(state.particles[b].position - origin)
            .total_cmp(&forward.dot(state.particles[a].position - origin))
    });
    let mut positions = vec![[0.; 3]; 4 * MAX_PARTICLES];
    let mut colors = vec![[0.; 4]; 4 * MAX_PARTICLES];
    let mut uvs = vec![[0.; 2]; 4 * MAX_PARTICLES];
    for (slot, i) in order.into_iter().enumerate() {
        let p = &state.particles[i];
        let (sin, cos) = p.angle.sin_cos();
        let (x, y) = if p.layer == Layer::Spray {
            // Narrow streaks follow projected particle velocity, rather than
            // looking like spinning smoke sprites.
            let screen = Vec2::new(p.velocity.dot(right), p.velocity.dot(up));
            let axis = if screen.length_squared() > 0.01 { screen.normalize() } else { Vec2::Y };
            let long = right * axis.x + up * axis.y;
            let short = right * axis.y - up * axis.x;
            (short * p.radius, long * (p.radius + screen.length().min(12.) * 0.008))
        } else {
            let width = match p.layer {
                Layer::Dust => 1.23,
                Layer::Grain => 0.75 + 0.25 * (p.angle * 1.5).cos().abs(),
                Layer::Spray => 1.,
            };
            ((right * cos + up * sin) * p.radius * width,
             (up * cos - right * sin) * p.radius)
        };
        let quad = [p.position - x + y, p.position - x - y, p.position + x - y, p.position + x + y];
        let tile = match p.layer { Layer::Dust => 0., Layer::Spray => 1., Layer::Grain => 2. };
        let (u0, u1) = ((tile + 0.004) / 3., (tile + 0.996) / 3.);
        let tex = [[u0, 0.], [u0, 1.], [u1, 1.], [u1, 0.]];
        let mut head = Vec3::ZERO;
        for (light, pose) in &headlights {
            if light.intensity <= 0. { continue }
            let delta = p.position - pose.translation();
            let distance = delta.length();
            if distance < 0.05 || distance > light.range { continue }
            let angle = (pose.rotation() * Vec3::NEG_Z).dot(delta / distance);
            let cone = smooth((angle - light.outer_angle.cos())
                / (light.inner_angle.cos() - light.outer_angle.cos()).max(0.001));
            let amount = cone * (light.intensity / 90_000.).clamp(0., 2.)
                / (1. + distance * distance * 0.24);
            let c = light.color.to_linear();
            head = head.max(Vec3::new(c.red, c.green, c.blue) * amount);
        }
        let backlight = sunward.dot((p.position - origin).normalize_or_zero()).max(0.).powi(3);
        for j in 0..4 {
            positions[4 * slot + j] = quad[j].to_array();
            uvs[4 * slot + j] = tex[j];
            // Evaluate the glow over the billboard, rather than turning a
            // whole cloud sprite red when its centre enters the light cone.
            let mut red = 0.0_f32;
            for &(lamp, rear, power) in &tails {
                let delta = quad[j].lerp(p.position, 0.20) - lamp;
                let distance = delta.length();
                if !(0.04..6.0).contains(&distance) { continue }
                let cone = smooth((rear.dot(delta / distance) + 0.12) / 0.95);
                red = red.max(power * cone / (1. + distance * distance * 0.60));
            }
            let edge = (quad[j] - p.position).normalize_or_zero();
            let facing = 0.5 + 0.5 * edge.dot(sunward);
            let base = Vec3::new(0.85, 0.92, 1.0) * sky * 0.75;
            let sun = sun_tint * sun_strength * (0.38 + 0.27 * facing + 0.16 * backlight);
            let red_light = Vec3::new(1.0, 0.045, 0.025) * red * (1.30 - 0.65 * sun_strength);
            let lit = (base + sun + head * 0.70 + red_light).min(Vec3::splat(1.8));
            colors[4 * slot + j] = [lit.x, lit.y, lit.z, p.alpha().min(1.)];
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
}

#[test]
fn dust_lingers_and_expands_but_grains_settle() {
    let make = |layer| Particle {
        layer, position: Vec3::Y, velocity: Vec3::ZERO, floor: 0.,
        age: 0., life: 3., radius: 0.2, growth: 0.4,
        opacity: 0.5, angle: 0., spin: 0.,
    };
    let mut dust = make(Layer::Dust);
    let mut grain = make(Layer::Grain);
    for _ in 0..60 {
        dust.advance(1. / 60.);
        grain.advance(1. / 60.);
    }
    assert!(dust.radius > 0.4 && dust.position.y > 0.5 && dust.age < dust.life);
    assert_eq!(grain.position.y, 0.);
    assert!(grain.age >= grain.life - 0.12);
    assert!(dust.alpha() > 0.);
}

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add(salt.wrapping_mul(2246822519));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32, salt: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let u = smooth(x - x.floor());
    let v = smooth(y - y.floor());
    let a = hash(ix, iy, salt) * (1. - u) + hash(ix + 1, iy, salt) * u;
    let b = hash(ix, iy + 1, salt) * (1. - u) + hash(ix + 1, iy + 1, salt) * u;
    a * (1. - v) + b * v
}

fn powder_texture() -> Image {
    const SIZE: u32 = 128;
    // Three isolated atlas tiles: diffuse powder, fine spray and a near
    // opaque angular chunk with crystalline internal shading.
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 12) as usize);
    for y in 0..SIZE {
        for x in 0..3 * SIZE {
            let p = (Vec2::new((x % SIZE) as f32, y as f32) + 0.5) * (2. / SIZE as f32) - Vec2::ONE;
            let (alpha, shade) = if x < SIZE {
                let q = p + Vec2::new(
                    noise(p.x * 2.7, p.y * 2.7, 11) - 0.5,
                    noise(p.x * 2.7, p.y * 2.7, 29) - 0.5,
                ) * 0.27;
                let density = 0.63 + 0.24 * noise(q.x * 5., q.y * 5., 13)
                    + 0.13 * noise(q.x * 15., q.y * 15., 41);
                let edge = smooth((1. - p.length()) / 0.38);
                ((1. - q.length_squared()).max(0.).powf(1.15) * edge * density, 1.)
            } else if x < 2 * SIZE {
                let r = p.length() + (noise(p.x * 5., p.y * 5., 81) - 0.5) * 0.19;
                (smooth((0.82 - r) / 0.20), 1.)
            } else {
                // A slightly irregular hexagonal silhouette, with a bright
                // crust and blue-gray microfacets. Only the edge is soft.
                let q = p * Vec2::new(1.04, 0.95);
                let d = q.x.abs().max(0.5 * (q.x.abs() + 1.732 * q.y.abs()));
                let rough = (noise(q.x * 7., q.y * 7., 149) - 0.5) * 0.13;
                let alpha = smooth((0.82 - d - rough) / 0.065);
                let facet = (noise(q.x * 5., q.y * 5., 101) * 4.).floor() * 0.055;
                let shade = (0.89 - q.y * 0.10 + facet).clamp(0.72, 1.);
                (alpha, shade)
            };
            let gray = (shade * 255.) as u8;
            pixels.extend([gray, gray, 255, (alpha.clamp(0., 1.) * 255.) as u8]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE * 3,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}



#[test]
fn low_speed_snow_is_coarse_and_fast_snow_has_a_powder_wake() {
    assert_eq!(powder_mix(0., 0.), 0.);
    assert_eq!(powder_mix(2., 2.), 0.);
    assert!(powder_mix(5., 4.) < 0.25);
    assert!(powder_mix(9., 7.) > powder_mix(5., 4.));
    assert_eq!(powder_mix(20., 15.), 1.);
    assert!(powder_mix(20., 0.) < 0.5);
    assert_eq!(powder_mix(-20., -15.), 1.);
}

#[test]
fn mound_has_a_low_crest_and_feathered_edges() {
    assert!(bank_profile(MW / 2, ML / 2) > 0.8);
    for x in 0..MW {
        assert_eq!(bank_profile(x, 0), 0.);
        assert_eq!(bank_profile(x, ML - 1), 0.);
    }
    for z in 0..ML {
        assert_eq!(bank_profile(0, z), 0.);
        assert_eq!(bank_profile(MW - 1, z), 0.);
    }
}
