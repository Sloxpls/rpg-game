//! Low winter sun, haze and a painted sky that fades into the same haze.
use super::land::noise;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::Indices,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use game_core::MainCamera;
use game_rendering::Environment;
use game_world::Phase;
use std::f32::consts::{FRAC_PI_2, TAU};

const SIZE: UVec2 = UVec2::new(1024, 256);
const RADIUS: f32 = 800.;
/// The texture stores a third of the light, so the sun can be brighter than white.
const BRIGHT: f32 = 3.;
const HAZE: LinearRgba = LinearRgba::rgb(0.66, 0.74, 0.86);

/// Towards the sun, about 30 degrees above the horizon.
fn sun() -> Vec3 {
    Vec3::new(-0.84, 0.52, 0.30).normalize()
}

pub(super) fn environment() -> Environment {
    Environment {
        sky: HAZE.into(),
        fog: FogFalloff::from_visibility_contrast_squared(205., 0.05),
        fog_glow: Color::srgba(1., 0.80, 0.55, 0.10),
        sun: Transform::IDENTITY.looking_to(-sun(), Vec3::Y),
        sun_color: Color::srgb(1., 0.945, 0.86),
        sun_lux: 13_500.,
        ambient_color: Color::srgb(0.72, 0.84, 1.),
        ambient_brightness: 900.,
        ..default()
    }
}

#[derive(Component)]
pub(super) struct Sky;

fn color(dir: Vec3) -> Vec3 {
    let up = dir.y.max(0.);
    let haze = HAZE.to_vec3();
    let middle = Vec3::new(0.27, 0.49, 0.83);
    let zenith = Vec3::new(0.085, 0.22, 0.56);
    let ease = |t: f32| 1. - (1. - t.clamp(0., 1.)).powi(2);
    let mut sky = haze
        .lerp(middle, ease(up / 0.34))
        .lerp(zenith, ((up - 0.2) / 0.8).clamp(0., 1.));
    let toward = dir.dot(sun()).max(0.);
    let warm = Vec3::new(1., 0.79, 0.52);
    sky = sky.lerp(warm, toward.powi(6) * 0.30 * (1. - up));
    // Clouds lie on a flat layer, so they shrink and merge towards the horizon.
    let p = dir.xz() / (up + 0.11) * 1.7;
    let mut shape = 0.;
    for (i, weight) in [0.52, 0.26, 0.14, 0.08].into_iter().enumerate() {
        let scale = 2_f32.powi(i as i32);
        shape += weight * noise(p * Vec2::new(0.62, 1.) * scale, 71 + i as u32);
    }
    let cover = ((shape - 0.50) / 0.24).clamp(0., 1.);
    let cover = cover * cover * (3. - 2. * cover) * ((up - 0.03) / 0.16).clamp(0., 1.);
    let lit = Vec3::new(1.02, 1., 0.99) + warm * toward.powi(4) * 0.45;
    let shade = Vec3::new(0.62, 0.70, 0.84);
    sky = sky.lerp(shade.lerp(lit, 1. - cover * 0.45), cover * 0.82);
    sky + warm * toward.powi(260) * 1.1 + Vec3::new(1., 0.95, 0.84) * disc(toward)
}

fn disc(toward: f32) -> f32 {
    2. * ((toward - 0.99945) / 0.0003).clamp(0., 1.)
}

fn texture() -> Image {
    let mut data = Vec::with_capacity((SIZE.x * SIZE.y * 4) as usize);
    for y in 0..SIZE.y {
        // Rows are denser near the horizon, where most of the visible sky is.
        let rise = (y as f32 / (SIZE.y - 1) as f32).powi(2) * FRAC_PI_2;
        for x in 0..SIZE.x {
            let (s, c) = (x as f32 / SIZE.x as f32 * TAU).sin_cos();
            let light = color(Vec3::new(c * rise.cos(), rise.sin(), s * rise.cos())) / BRIGHT;
            let srgb = Color::linear_rgb(light.x, light.y, light.z).to_srgba();
            // A little grain hides the steps in the slow gradients.
            let grain = super::land::random(IVec2::new(x as i32, y as i32), 79) - 0.5;
            data.extend(
                [srgb.red, srgb.green, srgb.blue]
                    .map(|v| (v * 255. + grain).round().clamp(0., 255.) as u8),
            );
            data.push(255);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE.x,
            height: SIZE.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// A dome seen from inside. The lowest ring hides the gap below the horizon.
fn dome() -> Mesh {
    const COLUMNS: u32 = 64;
    const ROWS: u32 = 20;
    let (mut points, mut uvs, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    for row in 0..=ROWS {
        let v = (row as f32 - 1.).max(0.) / (ROWS - 1) as f32;
        let rise = if row == 0 { -0.5 } else { v * v * FRAC_PI_2 };
        for column in 0..=COLUMNS {
            let u = column as f32 / COLUMNS as f32;
            let (s, c) = (u * TAU).sin_cos();
            points.push([c * rise.cos(), rise.sin(), s * rise.cos()].map(|v| v * RADIUS));
            uvs.push([
                u,
                v * (SIZE.y - 1) as f32 / SIZE.y as f32 + 0.5 / SIZE.y as f32,
            ]);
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(faces))
}

pub(super) fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        DespawnOnExit(Phase::Sandbox),
        Sky,
        Mesh3d(meshes.add(dome())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::linear_rgb(BRIGHT, BRIGHT, BRIGHT),
            base_color_texture: Some(images.add(texture())),
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        })),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// The sky has no edge to drive towards.
pub(super) fn follow(
    camera: Query<&Transform, (With<MainCamera>, Without<Sky>)>,
    mut sky: Query<&mut Transform, With<Sky>>,
) {
    let (Ok(camera), Ok(mut sky)) = (camera.single(), sky.single_mut()) else {
        return;
    };
    sky.translation = camera.translation;
}

#[test]
fn the_sky_meets_the_haze_and_wraps_around() {
    for i in 0..32 {
        let (s, c) = (i as f32 / 32. * TAU).sin_cos();
        let horizon = color(Vec3::new(c, 0., s));
        // Only the glow near the sun may differ from the fog.
        assert!(horizon.distance(HAZE.to_vec3()) < 0.15, "{horizon}");
    }
    assert!(color(sun()).x > 2. && color(Vec3::Y).x < 0.9);
}
