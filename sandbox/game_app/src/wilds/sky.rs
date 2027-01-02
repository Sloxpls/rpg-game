//! Camera-relative sky and local time of day for Winter Valley.
use super::{land::noise, weather::Weather};
use crate::gear::world::WorldState;
use bevy::time::{Real, Virtual};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    mesh::Indices,
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, PrimitiveTopology, TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};
use game_app::actors::NetworkPlay;
use game_rendering::Environment;
use game_world::Phase;
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    time::Duration,
};

const DAY: Duration = Duration::from_secs(30 * 60);
const NIGHT: Duration = Duration::from_secs(15 * 60);
const CYCLE: Duration = DAY.saturating_add(NIGHT);
// Both bodies stay within the highest view the chase camera can reach.
const MAX_ELEVATION: f32 = 22. * PI / 180.;
const DAY_HAZE: Vec3 = Vec3::new(0.66, 0.74, 0.86);
const NIGHT_HAZE: Vec3 = Vec3::new(0.014, 0.028, 0.061);
const DUSK_HAZE: Vec3 = Vec3::new(0.55, 0.28, 0.22);

mod clock;
pub(super) use clock::SkyClock;
pub(crate) use clock::accept_hour;
#[cfg(test)]
pub(crate) use clock::elapsed;
#[cfg(test)]
use clock::hour_phase;
#[cfg(feature = "debug-tools")]
pub(crate) use clock::request_hour;

struct SkyFrame {
    sun: Vec3,
    moon: Vec3,
    daylight: f32,
    twilight: f32,
    haze: Vec3,
    overcast: f32,
    visibility: f32,
}

impl SkyFrame {
    fn at(elapsed: Duration) -> Self {
        let phase = elapsed.as_secs_f64().rem_euclid(CYCLE.as_secs_f64());
        let angle = if phase < DAY.as_secs_f64() {
            PI * (phase / DAY.as_secs_f64()) as f32
        } else {
            PI + PI * ((phase - DAY.as_secs_f64()) / NIGHT.as_secs_f64()) as f32
        };
        let (rise, across) = angle.sin_cos();
        let (height, depth) = MAX_ELEVATION.sin_cos();
        let sun = Vec3::new(across, rise * height, rise * depth);
        let daylight = smooth(-0.15, 0.10, sun.y);
        let twilight = smooth(-0.16, -0.02, sun.y) * (1. - smooth(0., 0.19, sun.y));
        Self {
            sun,
            moon: -sun,
            daylight,
            twilight,
            haze: NIGHT_HAZE
                .lerp(DAY_HAZE, daylight)
                .lerp(DUSK_HAZE, twilight * 0.55),
            overcast: 0.,
            visibility: 205.,
        }
    }

    fn apply_weather(&mut self, weights: Vec4) {
        self.overcast = weights.dot(Vec4::new(0., 0.64, 0.98, 0.46));
        let distances = Vec4::new(205., 145., 24., 115.);
        // Squared-exponential fog thickens smoothly when its density is blended.
        self.visibility = weights
            .dot(Vec4::ONE / (distances * distances))
            .sqrt()
            .recip();
        let cloud_haze =
            Vec3::new(0.033, 0.043, 0.062).lerp(Vec3::new(0.70, 0.74, 0.78), self.daylight);
        self.haze = self.haze.lerp(cloud_haze, self.overcast);
    }

    fn environment(&self) -> Environment {
        let (direction, color, lux) = if self.sun.y >= 0. {
            (
                self.sun,
                Color::srgb(1., 0.69, 0.46)
                    .mix(&Color::srgb(1., 0.945, 0.86), smooth(0., 0.29, self.sun.y)),
                13_500. * smooth(0., 0.35, self.sun.y),
            )
        } else {
            (
                self.moon,
                Color::srgb(0.52, 0.68, 1.),
                230. * smooth(0., 0.35, self.moon.y),
            )
        };
        Environment {
            sky: rgb(self.haze),
            fog: FogFalloff::from_visibility_contrast_squared(self.visibility, 0.05),
            fog_glow: color.with_alpha(0.10 * smooth(0., 0.20, self.sun.y) * (1. - self.overcast)),
            sun: Transform::IDENTITY.looking_to(-direction, Vec3::Y),
            sun_color: color,
            sun_lux: lux * (1. - 0.78 * self.overcast),
            ambient_color: Color::srgb(0.46, 0.60, 1.)
                .mix(&Color::srgb(0.72, 0.84, 1.), self.daylight),
            ambient_brightness: 50. + 850. * self.daylight,
            ..default()
        }
    }
}

fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let fraction = ((value - low) / (high - low)).clamp(0., 1.);
    fraction * fraction * (3. - 2. * fraction)
}

fn rgb(color: Vec3) -> Color {
    Color::linear_rgb(color.x, color.y, color.z)
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    sun_daylight: Vec4,
    #[uniform(0)]
    moon_twilight: Vec4,
    #[uniform(0)]
    haze: Vec4,
    #[texture(1)]
    #[sampler(2)]
    clouds: Handle<Image>,
}

impl SkyMaterial {
    fn update(&mut self, frame: &SkyFrame) {
        self.sun_daylight = frame.sun.extend(frame.daylight);
        self.moon_twilight = frame.moon.extend(frame.twilight);
        self.haze = frame.haze.extend(frame.overcast);
    }
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/winter_sky.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component)]
struct Sky;

pub(super) fn install(app: &mut App) {
    // The local multiplayer tests use the same world plugin without a renderer.
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default());
    }
    app.insert_resource(SkyFrame::at(Duration::ZERO).environment())
        .add_systems(OnEnter(Phase::Sandbox), spawn)
        .add_systems(OnExit(Phase::Sandbox), end)
        .add_systems(
            PostUpdate,
            paint
                .before(TransformSystems::Propagate)
                .run_if(in_state(Phase::Sandbox)),
        );
}

fn clouds() -> Image {
    const WIDTH: u32 = 512;
    const HEIGHT: u32 = 128;
    let mut data = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for y in 0..HEIGHT {
        let altitude = y as f32 / (HEIGHT - 1) as f32 * FRAC_PI_2;
        for x in 0..WIDTH {
            let (s, c) = (x as f32 / WIDTH as f32 * TAU).sin_cos();
            // The clouds shrink into a flat layer towards the horizon.
            let p = Vec2::new(c * 0.62, s) * (1.7 * altitude.cos() / (altitude.sin() + 0.11));
            let shape = 0.52 * noise(p, 71)
                + 0.26 * noise(p * 2., 72)
                + 0.14 * noise(p * 4., 73)
                + 0.08 * noise(p * 8., 74);
            data.push((255. * smooth(0.50, 0.74, shape)).round() as u8);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Inward-facing sphere. The shader uses world-space rays for the sky.
fn dome() -> Mesh {
    const COLUMNS: u32 = 48;
    const ROWS: u32 = 24;
    const RADIUS: f32 = 800.;
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for row in 0..=ROWS {
        let v = row as f32 / ROWS as f32;
        let (rise, span) = ((v - 0.5) * PI).sin_cos();
        for column in 0..=COLUMNS {
            let u = column as f32 / COLUMNS as f32;
            let (s, c) = (u * TAU).sin_cos();
            points.push([c * span * RADIUS, rise * RADIUS, s * span * RADIUS]);
            if row < ROWS && column < COLUMNS {
                let a = row * (COLUMNS + 1) + column;
                let b = a + COLUMNS + 1;
                faces.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; points.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_indices(Indices::U32(faces))
}

fn spawn(
    mut commands: Commands,
    (real, game): (Res<Time<Real>>, Res<Time<Virtual>>),
    network: Option<Res<NetworkPlay>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<Entity, With<Camera3d>>,
    materials: Option<ResMut<Assets<SkyMaterial>>>,
) {
    let mut clock = SkyClock {
        anchor: Duration::ZERO,
        phase: Duration::ZERO,
        networked: network.is_some(),
        revision: 0,
    };
    clock.anchor = clock.now(&real, &game);
    commands.insert_resource(clock);
    let (Some(mut materials), Ok(camera)) = (materials, camera.single()) else {
        return;
    };
    let frame = SkyFrame::at(Duration::ZERO);
    let mut material = SkyMaterial {
        sun_daylight: Vec4::ZERO,
        moon_twilight: Vec4::ZERO,
        haze: Vec4::ZERO,
        clouds: images.add(clouds()),
    };
    material.update(&frame);
    commands.spawn((
        Name::new("Winter Valley sky"),
        DespawnOnExit(Phase::Sandbox),
        Sky,
        Mesh3d(meshes.add(dome())),
        MeshMaterial3d(materials.add(material)),
        NoFrustumCulling,
        ChildOf(camera),
    ));
}

fn end(mut commands: Commands) {
    commands.remove_resource::<SkyClock>();
}

/// How far a camera inside a house sees in any weather, in metres.
const ROOM_VIEW: f32 = 90.;

fn paint(
    (clock, weather): (Res<SkyClock>, Option<Res<Weather>>),
    (real, game, mut indoors): (Res<Time<Real>>, Res<Time<Virtual>>, Local<f32>),
    dome: Query<&MeshMaterial3d<SkyMaterial>, With<Sky>>,
    materials: Option<ResMut<Assets<SkyMaterial>>>,
    camera: Query<(&mut AmbientLight, &mut DistanceFog, &GlobalTransform), With<Camera3d>>,
    (state, clear): (Option<Res<WorldState>>, Option<ResMut<ClearColor>>),
    light: Query<(&mut DirectionalLight, &mut Transform)>,
) {
    let mut frame = SkyFrame::at(clock.elapsed(clock.now(&real, &game)));
    if let Some(weather) = weather {
        frame.apply_weather(weather.weights(weather.now(&real, &game)));
    }
    if let (Ok(handle), Some(mut materials)) = (dome.single(), materials)
        && let Some(mut material) = materials.get_mut(&handle.0)
    {
        material.update(&frame);
    }
    let camera = camera.single_inner();
    if let Ok((.., eye)) = &camera {
        // Fog and drifting snow stay outside. Blend, because the camera passes through doorways.
        let seed = state.map_or(super::DEFAULT_SEED, |world| world.seed);
        let rooms = super::village::rooms(seed, eye.translation().xz());
        let roofed = rooms.iter().any(|room| room.contains(eye.translation()));
        let blend = -(-real.delta_secs() * 4.).exp_m1();
        *indoors += (f32::from(u8::from(roofed)) - *indoors) * blend;
        let clear = frame.visibility.max(ROOM_VIEW);
        frame.visibility += (clear - frame.visibility) * *indoors;
    }
    let env = frame.environment();
    if let Ok((mut ambient, mut fog, _)) = camera {
        ambient.color = env.ambient_color;
        ambient.brightness = env.ambient_brightness;
        fog.color = env.sky;
        fog.falloff = env.fog;
        fog.directional_light_color = env.fog_glow;
    }
    if let Ok((mut light, mut transform)) = light.single_inner() {
        light.color = env.sun_color;
        light.illuminance = env.sun_lux;
        transform.rotation = env.sun.rotation;
    }
    if let Some(mut clear) = clear {
        clear.0 = env.sky;
    }
}

#[cfg(test)]
mod tests;
