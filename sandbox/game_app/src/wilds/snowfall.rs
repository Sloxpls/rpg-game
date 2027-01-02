//! A single camera-local mesh for falling and wind-driven snow.
use super::{land::random, weather::Weather};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, VisibilitySystems},
    image::ImageSampler,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    time::{Real, Virtual},
};
use game_world::Phase;

const LIGHT: usize = 400;
const STORM: usize = 720;
const RADIUS: f32 = 18.;

#[derive(Component)]
struct Snowfall;

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        app.add_systems(OnEnter(Phase::Sandbox), spawn).add_systems(
            PostUpdate,
            paint
                .after(TransformSystems::Propagate)
                .before(VisibilitySystems::VisibilityPropagate)
                .run_if(in_state(Phase::Sandbox)),
        );
    }
}

fn spawn(
    mut commands: Commands,
    camera: Query<Entity, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(camera) = camera.single() else { return };
    let indices = (0..(LIGHT + STORM) as u32)
        .flat_map(|i| [4 * i, 4 * i + 1, 4 * i + 2, 4 * i, 4 * i + 2, 4 * i + 3])
        .collect();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_indices(Indices::U32(indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.; 3]; 4 * (LIGHT + STORM)])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            [[0., 0.], [0., 1.], [1., 1.], [1., 0.]].repeat(LIGHT + STORM),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.; 4]; 4 * (LIGHT + STORM)]);
    commands.spawn((
        Snowfall,
        Name::new("Winter Valley snowfall"),
        DespawnOnExit(Phase::Sandbox),
        ChildOf(camera),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            base_color_texture: Some(images.add(flake())),
            cull_mode: None,
            ..default()
        })),
        NoFrustumCulling,
        NotShadowCaster,
        Visibility::Hidden,
    ));
}

fn flake() -> Image {
    const SIZE: u32 = 16;
    let mut pixels = Vec::with_capacity((4 * SIZE * SIZE) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let uv = (Vec2::new(x as f32, y as f32) + 0.5) * (2. / SIZE as f32) - Vec2::ONE;
            let alpha = ((1. - uv.length()) / 0.36).clamp(0., 1.);
            pixels.extend([255, 255, 255, (255. * alpha) as u8]);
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

fn paint(
    weather: Res<Weather>,
    state: Option<Res<crate::gear::world::WorldState>>,
    (real, game): (Res<Time<Real>>, Res<Time<Virtual>>),
    camera: Query<(&GlobalTransform, &AmbientLight), With<Camera3d>>,
    mut snow: Query<(&Mesh3d, &mut Visibility), With<Snowfall>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Ok((camera, ambient)), Ok((handle, mut visibility))) =
        (camera.single(), snow.single_mut())
    else {
        return;
    };
    let now = weather.now(&real, &game);
    let weights = weather.weights(now);
    if weights.y + weights.z <= 0. {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    let Some(mut mesh) = meshes.get_mut(&handle.0) else {
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let origin = camera.translation();
    // No snow falls inside houses.
    let seed = state.map_or(super::DEFAULT_SEED, |world| world.seed);
    let rooms = super::village::rooms(seed, origin.xz());
    let world_to_view = camera.rotation().inverse();
    let seconds = now.as_secs_f64();
    let brightness = 2.4 * (ambient.brightness / 900.).clamp(0.06, 1.);
    let mut positions = Vec::with_capacity(4 * (LIGHT + STORM));
    let mut colors = Vec::with_capacity(positions.capacity());
    for (count, intensity, velocity, size, stretch) in [
        (LIGHT, weights.y, Vec3::new(0.55, -1.65, 0.18), 0.041, 1.4),
        (STORM, weights.z, Vec3::new(10., -4., 3.2), 0.045, 3.0),
    ] {
        // Wrap each axis before converting to f32 to keep long sessions smooth.
        let travel = velocity
            .as_dvec3()
            .mul_add(bevy::math::DVec3::splat(seconds), -origin.as_dvec3())
            .rem_euclid(bevy::math::DVec3::splat(f64::from(2. * RADIUS)))
            .as_vec3();
        let axis = (world_to_view * velocity).truncate().normalize_or(Vec2::Y);
        let axis = axis.extend(0.) * size * stretch;
        let side = Vec3::new(-axis.y, axis.x, 0.) / stretch;
        for i in 0..count {
            let id = IVec2::new(i as i32, count as i32);
            let start = Vec3::new(random(id, 4), random(id, 5), random(id, 6)) * (2. * RADIUS);
            let offset = (start + travel).rem_euclid(Vec3::splat(2. * RADIUS)) - RADIUS;
            let point = world_to_view * offset;
            let roofed = rooms.iter().any(|room| room.contains(origin + offset));
            let edge = ((RADIUS - offset.abs().max_element()) / 2.).clamp(0., 1.);
            let near = ((-point.z - 0.5) / 2.).clamp(0., 1.);
            let open = if roofed { 0. } else { intensity };
            let alpha = open * edge * near * (0.50 + random(id, 7) * 0.40);
            positions.extend(
                [
                    point + axis + side,
                    point - axis + side,
                    point - axis - side,
                    point + axis - side,
                ]
                .map(|v| v.to_array()),
            );
            colors.extend([[brightness * 0.91, brightness * 0.96, brightness, alpha]; 4]);
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

#[cfg(all(test, feature = "debug-tools"))]
#[test]
#[ignore = "requires a desktop GPU"]
fn weather_desktop_probe() {
    use super::weather::{Kind, current};
    use bevy::{
        input::{
            ButtonState,
            keyboard::{Key, KeyboardInput},
        },
        render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
        time::TimeUpdateStrategy,
    };
    use game_app::debug_input::DebugControls;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct Captures(usize);

    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    app.init_resource::<Captures>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    app.add_systems(
        PreUpdate,
        (|mut tick: Local<u32>,
          mut keys: ResMut<ButtonInput<KeyCode>>,
          mut debug: ResMut<DebugControls>,
          mut keyboard: MessageWriter<KeyboardInput>,
          window: Single<Entity, With<Window>>| {
            *tick += 1;
            match *tick {
                7 => keys.press(KeyCode::Enter),
                8 => keys.release(KeyCode::Enter),
                310 | 335 => keys.press(KeyCode::KeyC),
                311 | 336 => keys.release(KeyCode::KeyC),
                36 | 76 | 156 | 236 | 361 => debug.console = false,
                _ => {}
            }
            let line = match *tick {
                35 => "time set 12",
                75 => "weather set foggy",
                155 => "weather set light snow",
                235 => "weather set blizzard",
                360 => "weather set clear",
                _ => return,
            };
            debug.console = true;
            debug.line = line.into();
            keyboard.write(KeyboardInput {
                key_code: KeyCode::Enter,
                logical_key: Key::Enter,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: *window,
            });
        })
        .after(bevy::input::InputSystems)
        .before(game_core::ReadActions),
    );
    app.add_systems(Last, |world: &mut World, mut tick: Local<u32>| {
        *tick += 1;
        let (label, kind, settled, falling) = match *tick {
            65 => ("clear", Kind::Clear, true, false),
            145 => ("foggy", Kind::Foggy, true, false),
            225 => ("light-snow", Kind::LightSnow, true, true),
            265 => ("transition", Kind::Blizzard, false, true),
            300 => ("blizzard", Kind::Blizzard, true, true),
            325 => ("overview", Kind::Blizzard, true, true),
            350 => ("close", Kind::Blizzard, true, true),
            430 => ("cleared", Kind::Clear, true, false),
            460 => {
                assert_eq!(world.resource::<Captures>().0, 8);
                world.write_message(AppExit::Success);
                return;
            }
            _ => return,
        };
        let (target, weights) = current(world);
        assert_eq!(target, kind);
        if settled {
            assert!(weights[kind as usize] > 0.999);
        } else {
            assert!((0.3..0.7).contains(&weights.z));
        }
        let visibility = world
            .query_filtered::<&Visibility, With<Snowfall>>()
            .single(world)
            .unwrap();
        assert_eq!(*visibility != Visibility::Hidden, falling);
        world
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/weather-{label}.png")))
            .observe(
                |_: On<ScreenshotCaptured>, mut captures: ResMut<Captures>| {
                    captures.0 += 1;
                },
            );
    });
    assert_eq!(app.run(), AppExit::Success);
}
