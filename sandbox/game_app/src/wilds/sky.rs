//! Camera-relative sky and local time of day for Winter Valley.
use super::land::noise;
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
use game_rendering::Environment;
use game_world::Phase;
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    time::Duration,
};

const DAY: Duration = Duration::from_secs(30 * 60);
const NIGHT: Duration = Duration::from_secs(15 * 60);
// Both bodies stay within the highest view the chase camera can reach.
const MAX_ELEVATION: f32 = 22. * PI / 180.;
const DAY_HAZE: Vec3 = Vec3::new(0.66, 0.74, 0.86);
const NIGHT_HAZE: Vec3 = Vec3::new(0.018, 0.035, 0.075);
const DUSK_HAZE: Vec3 = Vec3::new(0.55, 0.28, 0.22);

#[derive(Resource)]
struct SkyClock {
    dawn: Duration,
    #[cfg(test)]
    offset: Duration,
}

impl SkyClock {
    fn elapsed(&self, time: &Time) -> Duration {
        let elapsed = time.elapsed().saturating_sub(self.dawn);
        #[cfg(test)]
        let elapsed = elapsed + self.offset;
        elapsed
    }
}

struct SkyFrame {
    sun: Vec3,
    moon: Vec3,
    daylight: f32,
    twilight: f32,
    haze: Vec3,
}

impl SkyFrame {
    fn at(elapsed: Duration) -> Self {
        let phase = elapsed
            .as_secs_f64()
            .rem_euclid((DAY + NIGHT).as_secs_f64());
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
        }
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
                380. * smooth(0., 0.35, self.moon.y),
            )
        };
        Environment {
            sky: rgb(self.haze),
            fog: FogFalloff::from_visibility_contrast_squared(205., 0.05),
            fog_glow: color.with_alpha(0.10 * smooth(0., 0.20, self.sun.y)),
            sun: Transform::IDENTITY.looking_to(-direction, Vec3::Y),
            sun_color: color,
            sun_lux: lux,
            ambient_color: Color::srgb(0.46, 0.60, 1.)
                .mix(&Color::srgb(0.72, 0.84, 1.), self.daylight),
            ambient_brightness: 75. + 825. * self.daylight,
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
        self.haze = frame.haze.extend(0.);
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
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<Entity, With<Camera3d>>,
    materials: Option<ResMut<Assets<SkyMaterial>>>,
) {
    commands.insert_resource(SkyClock {
        dawn: time.elapsed(),
        #[cfg(test)]
        offset: Duration::ZERO,
    });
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

fn paint(
    clock: Res<SkyClock>,
    time: Res<Time>,
    dome: Query<&MeshMaterial3d<SkyMaterial>, With<Sky>>,
    materials: Option<ResMut<Assets<SkyMaterial>>>,
    camera: Query<(&mut AmbientLight, &mut DistanceFog), With<Camera3d>>,
    light: Query<(&mut DirectionalLight, &mut Transform)>,
    clear: Option<ResMut<ClearColor>>,
) {
    let frame = SkyFrame::at(clock.elapsed(&time));
    if let (Ok(handle), Some(mut materials)) = (dome.single(), materials)
        && let Some(mut material) = materials.get_mut(&handle.0)
    {
        material.update(&frame);
    }
    let env = frame.environment();
    if let Ok((mut ambient, mut fog)) = camera.single_inner() {
        ambient.color = env.ambient_color;
        ambient.brightness = env.ambient_brightness;
        fog.color = env.sky;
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
mod tests {
    use super::*;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

    #[test]
    fn exact_phase_lengths_and_celestial_arcs() {
        let second = Duration::from_secs(1);
        assert!(SkyFrame::at(Duration::ZERO).sun.abs_diff_eq(Vec3::X, 1e-6));
        assert!(SkyFrame::at(DAY - second).sun.y > 0.);
        assert!(SkyFrame::at(DAY).sun.abs_diff_eq(Vec3::NEG_X, 1e-6));
        assert!(SkyFrame::at(DAY + second).moon.y > 0.);
        assert!(SkyFrame::at(DAY + NIGHT - second).moon.y > 0.);
        assert!(SkyFrame::at(DAY + NIGHT).sun.abs_diff_eq(Vec3::X, 1e-6));

        let morning = SkyFrame::at(DAY / 4);
        let afternoon = SkyFrame::at(DAY * 3 / 4);
        let evening = SkyFrame::at(DAY + NIGHT / 4);
        let late_night = SkyFrame::at(DAY + NIGHT * 3 / 4);
        assert!(morning.sun.x > 0. && afternoon.sun.x < 0.);
        assert!(evening.moon.x > 0. && late_night.moon.x < 0.);
        assert!(SkyFrame::at(DAY / 2).sun.y > morning.sun.y);
        assert!(SkyFrame::at(DAY + NIGHT / 2).moon.y > evening.moon.y);
    }

    #[test]
    fn lighting_fades_across_dawn_and_dusk() {
        let noon = SkyFrame::at(DAY / 2);
        let midnight = SkyFrame::at(DAY + NIGHT / 2);
        assert_eq!(noon.daylight, 1.);
        assert_eq!(midnight.daylight, 0.);
        let day = noon.environment();
        let night = midnight.environment();
        assert!(day.sun_lux > night.sun_lux && night.sun_lux > 0.);
        assert!(day.ambient_brightness > night.ambient_brightness);
        assert!(day.sun.forward().as_vec3().abs_diff_eq(-noon.sun, 1e-6));
        assert!(
            night
                .sun
                .forward()
                .as_vec3()
                .abs_diff_eq(-midnight.moon, 1e-6)
        );
        let step = Duration::from_millis(100);
        for boundary in [DAY, DAY + NIGHT] {
            let before = SkyFrame::at(boundary - step);
            let after = SkyFrame::at(boundary + step);
            assert!(before.haze.abs_diff_eq(after.haze, 0.002));
            assert!(before.environment().sun_lux < 0.1);
            assert!(after.environment().sun_lux < 0.1);
        }
    }

    #[test]
    fn local_clock_starts_on_entry_and_resets_on_reentry() {
        let step = Duration::from_millis(100);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(step))
            .init_state::<Phase>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>();
        install(&mut app);
        app.update();
        assert!(!app.world().contains_resource::<SkyClock>());

        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<NextState<Phase>>()
                .set(Phase::Sandbox);
            app.update();
            let elapsed = |app: &App| {
                app.world()
                    .resource::<SkyClock>()
                    .elapsed(app.world().resource::<Time>())
            };
            assert_eq!(elapsed(&app), Duration::ZERO);
            app.update();
            assert_eq!(elapsed(&app), step);
            app.world_mut().resource_mut::<Time<Virtual>>().pause();
            app.update();
            assert_eq!(elapsed(&app), step);
            app.world_mut().resource_mut::<Time<Virtual>>().unpause();
            app.world_mut()
                .resource_mut::<NextState<Phase>>()
                .set(Phase::Menu);
            app.update();
            assert!(!app.world().contains_resource::<SkyClock>());
        }
    }

    #[cfg(feature = "debug-tools")]
    #[test]
    #[ignore = "requires a desktop GPU"]
    fn cycle_desktop_probe() {
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
        use game_core::MainCamera;

        #[derive(Resource, Default)]
        struct MoonCapture(bool);

        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
        let mut app = crate::build_app(false).unwrap();
        app.init_resource::<MoonCapture>();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )));
        app.add_systems(
            PreUpdate,
            (|mut tick: Local<u32>,
              mut keys: ResMut<ButtonInput<KeyCode>>,
              mut clock: Option<ResMut<SkyClock>>,
              mut camera: Single<(Entity, &mut Transform), With<Camera3d>>,
              mut commands: Commands| {
                *tick += 1;
                match *tick {
                    7 => keys.press(KeyCode::Enter),
                    8 => keys.release(KeyCode::Enter),
                    70 | 100 => keys.press(KeyCode::KeyC),
                    71 | 101 => keys.release(KeyCode::KeyC),
                    132 => {
                        commands.entity(camera.0).remove::<MainCamera>();
                    }
                    135 | 165 | 195 => {
                        let time = match *tick {
                            135 => Duration::from_secs(310),
                            165 => DAY - Duration::from_secs(65),
                            _ => DAY + Duration::from_secs(150),
                        };
                        clock.as_mut().unwrap().offset = time;
                        let frame = SkyFrame::at(time);
                        let direction = if time < DAY { frame.sun } else { frame.moon };
                        camera.1.translation.y = 25.;
                        camera
                            .1
                            .look_to(Vec3::new(direction.x, 0.02, direction.z), Vec3::Y);
                    }
                    _ => {}
                }
            })
            .after(bevy::input::InputSystems)
            .before(game_core::ReadActions),
        );
        app.add_systems(
            Last,
            |mut tick: Local<u32>,
             sky: Query<&GlobalTransform, With<Sky>>,
             camera: Single<&GlobalTransform, With<Camera3d>>,
             moon: Res<MoonCapture>,
             mut commands: Commands,
             mut exit: MessageWriter<AppExit>| {
                *tick += 1;
                let label = match *tick {
                    60 => "default",
                    90 => "overview",
                    125 => "close",
                    155 => "sun",
                    185 => "dusk",
                    215 => "moon",
                    235 => {
                        assert!(moon.0, "the rendered moon was not captured");
                        exit.write(AppExit::Success);
                        return;
                    }
                    _ => return,
                };
                assert_eq!(sky.single().unwrap().translation(), camera.translation());
                let mut capture = commands.spawn(Screenshot::primary_window());
                capture.observe(save_to_disk(format!("target/sky-{label}.png")));
                if label == "moon" {
                    capture.observe(
                        |capture: On<ScreenshotCaptured>, mut moon: ResMut<MoonCapture>| {
                            let (w, h) = (capture.width(), capture.height());
                            // The camera is aimed just below the moon. A clear-color-only
                            // sky (including a failed shader) never has a bright disc here.
                            moon.0 = (h / 8..h / 2).any(|y| {
                                (7 * w / 16..9 * w / 16).any(|x| {
                                    capture.get_color_at(x, y).unwrap().to_linear().red > 0.55
                                })
                            });
                        },
                    );
                }
            },
        );
        assert_eq!(app.run(), AppExit::Success);
    }
}
