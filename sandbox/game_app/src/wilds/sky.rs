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

#[derive(Resource)]
pub(super) struct SkyClock {
    anchor: Duration,
    phase: Duration,
    networked: bool,
    pub(super) revision: u64,
}

impl SkyClock {
    fn now(&self, real: &Time<Real>, game: &Time<Virtual>) -> Duration {
        if self.networked {
            real.elapsed()
        } else {
            game.elapsed()
        }
    }

    fn elapsed(&self, now: Duration) -> Duration {
        self.phase + now.saturating_sub(self.anchor)
    }

    fn set(&mut self, now: Duration, phase: Duration) {
        self.anchor = now;
        self.phase = phase;
        self.revision += 1;
    }

    pub(super) fn sample(&self, now: Duration) -> [u8; 4] {
        let millis = self.elapsed(now).as_millis() % CYCLE.as_millis();
        (millis as u32).to_le_bytes()
    }

    pub(super) fn receive(&mut self, now: Duration, message: &[u8]) {
        let Ok(bytes) = message.try_into() else {
            return;
        };
        let phase = Duration::from_millis(u32::from_le_bytes(bytes).into());
        if phase < CYCLE {
            self.set(now, phase);
        }
    }
}

fn hour_phase(hour: u8) -> Option<Duration> {
    match hour {
        6..18 => Some(DAY * u32::from(hour - 6) / 12),
        0..24 => Some(DAY + NIGHT * u32::from((hour + 6) % 24) / 12),
        _ => None,
    }
}

fn set_phase(world: &mut World, phase: Duration) -> Result<(), &'static str> {
    let clock = world
        .get_resource::<SkyClock>()
        .ok_or("Enter Winter Valley first")?;
    let now = clock.now(
        world.resource::<Time<Real>>(),
        world.resource::<Time<Virtual>>(),
    );
    world.resource_mut::<SkyClock>().set(now, phase);
    Ok(())
}

pub(crate) fn accept_hour(world: &mut World, command: &[u8]) {
    if let [hour] = command
        && let Some(phase) = hour_phase(*hour)
    {
        let _ = set_phase(world, phase);
    }
}

#[cfg(feature = "debug-tools")]
pub(crate) fn request_hour(world: &mut World, hour: u8) -> Result<bool, &'static str> {
    let phase = hour_phase(hour).ok_or("Hour must be a whole number from 0 to 23")?;
    if world
        .get_resource::<NetworkPlay>()
        .is_some_and(|mode| !mode.authoritative)
    {
        let session = world
            .get_resource::<crate::menu::Selection>()
            .and_then(|menu| menu.session.as_ref())
            .ok_or("No multiplayer session")?;
        if !session.send_command(vec![crate::multiplayer::TIME_SET, hour]) {
            return Err("Could not send time change. Try again.");
        }
        return Ok(false);
    }
    set_phase(world, phase)?;
    Ok(true)
}

#[cfg(test)]
pub(crate) fn elapsed(world: &World) -> Duration {
    let clock = world.resource::<SkyClock>();
    clock.elapsed(clock.now(
        world.resource::<Time<Real>>(),
        world.resource::<Time<Virtual>>(),
    ))
}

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
mod tests {
    use super::*;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

    #[test]
    fn weather_preserves_clear_sky_and_blends_visibility() {
        let phase = DAY / 2;
        let baseline = SkyFrame::at(phase);
        let mut frame = SkyFrame::at(phase);
        frame.apply_weather(Vec4::X);
        assert_eq!(frame.haze, baseline.haze);
        assert!((frame.visibility - baseline.visibility).abs() < 0.001);
        frame.apply_weather(Vec4::W);
        assert!((frame.visibility - 115.).abs() < 0.001);

        frame = SkyFrame::at(phase);
        frame.apply_weather((Vec4::W + Vec4::Z) / 2.);
        assert!((24. ..115.).contains(&frame.visibility));
        frame = SkyFrame::at(phase);
        frame.apply_weather(Vec4::Z);
        assert!((frame.visibility - 24.).abs() < 0.001);
        assert!(frame.environment().sun_lux < baseline.environment().sun_lux / 3.);
    }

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
    fn clock_hours_and_network_samples_respect_cycle_boundaries() {
        assert_eq!(hour_phase(6), Some(Duration::ZERO));
        assert_eq!(hour_phase(12), Some(DAY / 2));
        assert_eq!(hour_phase(15), Some(DAY * 3 / 4));
        assert_eq!(hour_phase(18), Some(DAY));
        assert_eq!(hour_phase(0), Some(DAY + NIGHT / 2));
        assert_eq!(hour_phase(23), Some(DAY + NIGHT * 5 / 12));
        assert_eq!(hour_phase(24), None);

        let now = Duration::from_secs(31);
        let mut clock = SkyClock {
            anchor: now,
            phase: DAY,
            networked: true,
            revision: 0,
        };
        clock.receive(now, &[1, 2]);
        clock.receive(now, &(CYCLE.as_millis() as u32).to_le_bytes());
        assert_eq!(clock.elapsed(now), DAY);
        let after_wrap = now + NIGHT + Duration::from_millis(17);
        assert_eq!(clock.sample(after_wrap), 17_u32.to_le_bytes());
        clock.receive(after_wrap, &17_u32.to_le_bytes());
        assert_eq!(clock.elapsed(after_wrap), Duration::from_millis(17));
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
            assert_eq!(elapsed(app.world()), Duration::ZERO);
            app.update();
            assert_eq!(elapsed(app.world()), step);
            app.world_mut().resource_mut::<Time<Virtual>>().pause();
            app.update();
            assert_eq!(elapsed(app.world()), step);
            #[cfg(feature = "debug-tools")]
            {
                assert!(request_hour(app.world_mut(), 0).unwrap());
                assert!(request_hour(app.world_mut(), 24).is_err());
                app.update();
                assert_eq!(elapsed(app.world()), DAY + NIGHT / 2);
            }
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
        use bevy::{
            input::{
                ButtonState,
                keyboard::{Key, KeyboardInput},
            },
            render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
        };
        use game_app::debug_input::DebugControls;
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
              mut debug: ResMut<DebugControls>,
              mut keyboard: MessageWriter<KeyboardInput>,
              window: Single<Entity, With<Window>>,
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
                        let hour = match *tick {
                            135 => 8,
                            165 => 17,
                            _ => 20,
                        };
                        debug.console = true;
                        debug.line = format!("time set {hour}");
                        keyboard.write(KeyboardInput {
                            key_code: KeyCode::Enter,
                            logical_key: Key::Enter,
                            state: ButtonState::Pressed,
                            text: None,
                            repeat: false,
                            window: *window,
                        });
                        let time = hour_phase(hour).unwrap();
                        let frame = SkyFrame::at(time);
                        let direction = if time < DAY { frame.sun } else { frame.moon };
                        camera.1.translation.y = 25.;
                        camera
                            .1
                            .look_to(Vec3::new(direction.x, 0.02, direction.z), Vec3::Y);
                    }
                    136 | 166 | 196 => debug.console = false,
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
             clock: Option<Res<SkyClock>>,
             game: Res<Time<Virtual>>,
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
                let expected_hour = match label {
                    "sun" => 8,
                    "dusk" => 17,
                    "moon" => 20,
                    _ => 6,
                };
                assert!(
                    clock
                        .unwrap()
                        .elapsed(game.elapsed())
                        .abs_diff(hour_phase(expected_hour).unwrap())
                        < Duration::from_secs(3)
                );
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
