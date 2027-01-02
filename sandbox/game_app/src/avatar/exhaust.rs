// Cosmetic two-stroke exhaust. No changes to riding, audio or multiplayer authority.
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
use std::collections::{HashMap, HashSet};

// Body-local coordinates: positive X is right, negative Z is forward.
// Adjust for the imported model if its actual outlet is elsewhere.
const OUTLET: Vec3 = Vec3::new(0.15, 0.17, -0.48);
const MAX_PARTICLES: usize = 480;
const MAX_EMIT_DISTANCE: f32 = 85.;

#[derive(Component)]
struct ExhaustCloud;

#[derive(Resource, Default)]
struct Exhaust {
    emitters: HashMap<Entity, Emitter>,
    particles: Vec<Puff>,
    seed: u32,
}

#[derive(Default)]
struct Emitter {
    rider: Option<Entity>,
    age: f32,
    carry: f32,
    last: Option<Vec3>,
}

struct Puff {
    position: Vec3,
    velocity: Vec3,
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
        app.init_resource::<Exhaust>()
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
    mut state: ResMut<Exhaust>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    *state = Exhaust {
        seed: 0x7d4a_23f1,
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
        ExhaustCloud,
        Name::new("Two-stroke exhaust haze"),
        DespawnOnExit(Phase::Sandbox),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            base_color_texture: Some(images.add(smoke_texture())),
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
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

pub fn smoke_texture() -> Image {
    const SIZE: u32 = 128;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) * (2. / SIZE as f32) - Vec2::ONE;
            let warp = Vec2::new(
                noise(p.x * 3., p.y * 3., 11) - 0.5,
                noise(p.x * 3., p.y * 3., 29) - 0.5,
            ) * 0.32;
            let q = p + warp;
            let density = 0.56 * noise(q.x * 4., q.y * 4., 13)
                + 0.28 * noise(q.x * 9., q.y * 9., 41)
                + 0.16 * noise(q.x * 18., q.y * 18., 71);
            let edge = smooth((1. - p.length()) / 0.24);
            let core = (1. - q.length_squared()).max(0.).powf(1.7);
            let alpha = (core * edge * (0.30 + 0.95 * density)).clamp(0., 1.);
            pixels.extend([255, 255, 255, (alpha * 255.) as u8]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE,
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

fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 16_777_216.
}

#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    mut state: ResMut<Exhaust>,
    sleds: Query<(Entity, &Snowmobile, &GlobalTransform)>,
    cameras: Query<(&GlobalTransform, Option<&AmbientLight>), With<Camera3d>>,
    directional: Query<(&DirectionalLight, &GlobalTransform)>,
    headlights: Query<(&SpotLight, &GlobalTransform)>,
    mut cloud: Query<(&Mesh3d, &mut Visibility), With<ExhaustCloud>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some((camera, ambient)) = cameras.iter().next() else {
        return;
    };
    let Ok((handle, mut visibility)) = cloud.single_mut() else {
        return;
    };
    let Some(mut mesh) = meshes.get_mut(&handle.0) else {
        return;
    };
    let dt = time.delta_secs().clamp(0., 0.1);
    if dt <= 0. {
        return;
    }
    let state = &mut *state;
    let wind = Vec3::new(0.20, 0.24, 0.10);
    // Detached particles have drag and buoyancy; they do not follow the sled.
    for p in &mut state.particles {
        p.age += dt;
        p.velocity += (wind - p.velocity) * (1. - (-dt / 0.58).exp());
        p.position += p.velocity * dt;
        p.radius += p.growth * dt / (1.0 + 0.65 * p.age);
        p.angle += p.spin * dt;
    }
    state.particles.retain(|p| {
        p.age < p.life && p.position.distance_squared(camera.translation()) < 160. * 160.
    });

    let mut present = HashSet::new();
    for (entity, sled, pose) in &sleds {
        present.insert(entity);
        let emitter = state.emitters.entry(entity).or_default();
        let Some(rider) = sled.rider else {
            *emitter = Emitter::default();
            continue;
        };
        let started = emitter.rider != Some(rider);
        if started {
            emitter.rider = Some(rider);
            emitter.age = 0.;
            emitter.carry = 3.; // short initial exhaust puff, even if start audio is muted
            emitter.last = None;
        }
        let rotation = pose.rotation();
        let outlet = pose.translation() + rotation * OUTLET;
        let previous = emitter.last.replace(outlet).unwrap_or(outlet);
        let previous = if previous.distance(outlet) > 5. {
            outlet
        } else {
            previous
        };
        let gas = sled.throttle.abs().clamp(0., 1.);
        // Dense only during start, then a light blue haze. More gas, more exhaust flow.
        if emitter.age < 0.28 {
            emitter.age += dt;
            continue;
        }
        let startup = 1. - smooth((emitter.age - 0.28) / 2.2);
        let cold = (-emitter.age / 7.).exp();
        let idle_boost = 1. - smooth(sled.speed.abs() / 2.0);
        let rate = 5.5 + gas * 9. + startup * 58. + cold * 2. + idle_boost * 4.5;
        emitter.age += dt;
        if outlet.distance_squared(camera.translation()) > MAX_EMIT_DISTANCE * MAX_EMIT_DISTANCE {
            emitter.carry = 0.;
            continue;
        }
        emitter.carry += rate * dt;
        let count = (emitter.carry.floor() as usize).min(12);
        emitter.carry -= count as f32;
        // Actual displacement also works for remote sleds whose position is replicated.
        let travel = ((outlet - previous) / dt).clamp_length_max(40.);
        for i in 0..count {
            let pos = previous.lerp(outlet, (i as f32 + 0.5) / count.max(1) as f32);
            let seed = &mut state.seed;
            let spread = rotation
                * Vec3::new(
                    (random(seed) - 0.5) * 0.20,
                    (random(seed) - 0.5) * 0.12,
                    (random(seed) - 0.5) * 0.23,
                );
            let theta = random(seed) * std::f32::consts::TAU;
            let swirl = Vec3::new(
                theta.cos() * 2.6,
                0.40 + random(seed) * 0.45,
                theta.sin() * 2.6,
            );
            let jet = rotation
                * (Vec3::new(0.10, 0.18, 0.90 + gas * 1.35) * (1. - startup * 0.65)
                    + swirl * startup);
            let puff = Puff {
                position: pos + spread * 0.25,
                velocity: jet + spread + travel * 0.30,
                age: 0.,
                life: 2.20 + random(seed) * 1.20 + startup * 3.8,
                radius: 0.09 + random(seed) * 0.055 + startup * 0.055,
                growth: 0.24 + random(seed) * 0.11 + startup * 0.22,
                opacity: 0.15 + gas * 0.025 + startup * 0.28 + cold * 0.025 + idle_boost * 0.045,
                angle: random(seed) * std::f32::consts::TAU,
                spin: (random(seed) - 0.5) * 0.65,
            };
            if state.particles.len() >= MAX_PARTICLES {
                break;
            }
            state.particles.push(puff);
        }
    }
    state.emitters.retain(|id, _| present.contains(id));
    visibility.set_if_neq(if state.particles.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });

    // Back-to-front billboards, one mesh/material for all the machines.
    let origin = camera.translation();
    let right = camera.rotation() * Vec3::X;
    let up = camera.rotation() * Vec3::Y;
    let brightness = ambient.map_or(1., |a| (a.brightness / 900.).clamp(0.06, 1.));

    let (sunward, sun_strength, sun_tint) = directional
        .iter()
        .max_by(|a, b| a.0.illuminance.total_cmp(&b.0.illuminance))
        .map(|(light, pose)| {
            let c = light.color.to_linear();
            (
                pose.rotation() * Vec3::Z,
                (light.illuminance / 13500.).clamp(0., 1.).sqrt(),
                Vec3::new(c.red, c.green, c.blue),
            )
        })
        .unwrap_or((Vec3::Y, 0., Vec3::ONE));
    let mut order: Vec<_> = (0..state.particles.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        state.particles[b]
            .position
            .distance_squared(origin)
            .total_cmp(&state.particles[a].position.distance_squared(origin))
    });
    let mut positions = vec![[0.; 3]; 4 * MAX_PARTICLES];
    let mut colors = vec![[0.; 4]; 4 * MAX_PARTICLES];
    for (slot, i) in order.into_iter().enumerate() {
        let p = &state.particles[i];
        let t = p.age / p.life;
        let fade_in = smooth(p.age / 0.105);
        let fade_out = 1. - smooth((t - 0.18) / 0.82);
        let dilution = (0.17 / p.radius.max(0.17)).powf(0.48);
        let a = p.opacity * fade_in * fade_out * dilution;
        let (sin, cos) = p.angle.sin_cos();
        let x = (right * cos + up * sin) * p.radius;
        let y = (up * cos - right * sin) * p.radius * 0.88;
        let quad = [
            p.position - x + y,
            p.position - x - y,
            p.position + x - y,
            p.position + x + y,
        ];

        let mut lamp_glow = 0.0_f32;

        for (light, pose) in &headlights {
            if light.intensity <= 0. {
                continue;
            }

            let delta = p.position - pose.translation();
            let distance = delta.length();

            if distance > light.range || distance < 0.05 {
                continue;
            }

            let forward = pose.rotation() * Vec3::NEG_Z;
            let angle = forward.dot(delta / distance);

            let cone = smooth(
                (angle - light.outer_angle.cos())
                    / (light.inner_angle.cos() - light.outer_angle.cos()).max(0.001),
            );

            let falloff = 1. / (1. + distance * distance * 0.22);
            let power = (light.intensity / 90000.).clamp(0., 2.);

            lamp_glow = lamp_glow.max(cone * falloff * power);
        }
        for j in 0..4 {
            positions[4 * slot + j] = quad[j].to_array();
            // Soft oil-blue tint, not dark diesel soot.
            let edge = (quad[j] - p.position).normalize_or_zero();
            let sun_side = (0.5 + 0.5 * edge.dot(sunward)).clamp(0., 1.);
            let backlight = sunward
                .dot((p.position - origin).normalize_or_zero())
                .max(0.)
                .powf(3.);
            let base = Vec3::new(0.18, 0.40, 0.85) * brightness;
            let lit = base + sun_tint * sun_strength * (0.10 + 0.30 * sun_side + 0.16 * backlight);
            let illuminated = lit + Vec3::new(0.42, 0.68, 1.0) * lamp_glow * 0.75;
            colors[4 * slot + j] = [
                illuminated.x,
                illuminated.y,
                illuminated.z,
                (a * (1. + lamp_glow * 0.35)).min(0.85),
            ];
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}
