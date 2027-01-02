//! Generated snow, ice and prop materials. Every texture repeats without seams.
use super::land::random;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Metres covered by one repetition. Chunks are a whole number of repetitions wide.
pub const REPEAT: f32 = 16.;
const SIZE: usize = 256;

#[derive(Default, Clone)]
pub struct Surfaces {
    pub snow: Handle<StandardMaterial>,
    pub ice: Handle<StandardMaterial>,
    pub props: Handle<StandardMaterial>,
    /// Lamps, which shine in the dark.
    pub glow: Handle<StandardMaterial>,
    /// Windows with light behind them.
    pub pane: Handle<StandardMaterial>,
}

/// Value noise that repeats after `cells` steps along each axis.
fn tiled(p: Vec2, cells: IVec2, channel: u32) -> f32 {
    let p = p * cells.as_vec2();
    let base = p.floor();
    let t = p - base;
    let t = t * t * (Vec2::splat(3.) - 2. * t);
    let at = |x, y| {
        random(
            (base.as_ivec2() + IVec2::new(x, y)).rem_euclid(cells),
            channel,
        )
    };
    let top = at(0, 0).lerp(at(1, 0), t.x);
    top.lerp(at(0, 1).lerp(at(1, 1), t.x), t.y)
}

/// Wind-packed snow: soft drifts, ripples across the wind and fine grain.
fn drifts(p: Vec2) -> f32 {
    let bend = Vec2::new(0., tiled(p, IVec2::splat(4), 51) * 0.10);
    tiled(p, IVec2::new(5, 8), 52) * 1.5
        + tiled(p + bend, IVec2::new(6, 30), 53) * 0.55
        + tiled(p + bend, IVec2::new(18, 64), 54) * 0.20
        + tiled(p, IVec2::splat(128), 55) * 0.07
}

/// Distance to the nearest crack in a repeating pattern of ice plates.
fn cracks(p: Vec2, cells: i32, channel: u32) -> f32 {
    let p = p * cells as f32;
    let base = p.floor().as_ivec2();
    let (mut first, mut second) = (f32::MAX, f32::MAX);
    for y in -1..=1 {
        for x in -1..=1 {
            let cell = base + IVec2::new(x, y);
            let key = cell.rem_euclid(IVec2::splat(cells));
            let point = cell.as_vec2() + Vec2::new(random(key, channel), random(key, channel + 1));
            let distance = p.distance(point);
            if distance < first {
                second = first;
                first = distance;
            } else {
                second = second.min(distance);
            }
        }
    }
    (second - first) / cells as f32
}

fn image(format: TextureFormat, texel: impl Fn(Vec2) -> [f32; 3]) -> Image {
    let mut level: Vec<[f32; 3]> = (0..SIZE * SIZE)
        .map(|i| texel(Vec2::new((i % SIZE) as f32, (i / SIZE) as f32) / SIZE as f32))
        .collect();
    let (mut data, mut size, mut levels) = (Vec::new(), SIZE, 0);
    // Smaller copies keep the distant ground calm instead of flickering.
    loop {
        for c in &level {
            data.extend(c.map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
            data.push(255);
        }
        levels += 1;
        if size == 1 {
            break;
        }
        let half = size / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                let sum = |k: usize| {
                    [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| level[(y + dy) * size + x + dx][k])
                        .sum::<f32>()
                };
                [sum(0) / 4., sum(1) / 4., sum(2) / 4.]
            })
            .collect();
        size = half;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

fn snow_normals() -> Image {
    let step = 1. / SIZE as f32;
    image(TextureFormat::Rgba8Unorm, |p| {
        let h = drifts(p);
        let slope = Vec2::new(
            drifts(p + Vec2::X * step) - h,
            drifts(p + Vec2::Y * step) - h,
        );
        // Green points towards smaller V, which matches the mesh tangents.
        let n = Vec3::new(-slope.x * 2.3, slope.y * 2.3, 1.).normalize();
        (n * 0.5 + 0.5).to_array()
    })
}

fn ice_color() -> Image {
    image(TextureFormat::Rgba8UnormSrgb, |p| {
        let bend = Vec2::new(tiled(p, IVec2::splat(9), 61), tiled(p, IVec2::splat(9), 62)) * 0.035;
        let line = |cells, channel, width: f32| {
            (1. - cracks(p + bend, cells, channel) / width).clamp(0., 1.)
        };
        let veins = line(3, 63, 0.011) * 0.34 + line(8, 65, 0.007) * 0.14;
        let cloud = tiled(p, IVec2::splat(6), 67) * 0.14 + tiled(p, IVec2::splat(22), 68) * 0.06;
        [
            0.66 + cloud + veins,
            0.76 + cloud + veins,
            0.80 + cloud + veins,
        ]
    })
}

pub fn create(images: &mut Assets<Image>, materials: &mut Assets<StandardMaterial>) -> Surfaces {
    Surfaces {
        snow: materials.add(StandardMaterial {
            perceptual_roughness: 0.82,
            reflectance: 0.35,
            normal_map_texture: Some(images.add(snow_normals())),
            ..default()
        }),
        ice: materials.add(StandardMaterial {
            perceptual_roughness: 0.4,
            reflectance: 0.45,
            base_color_texture: Some(images.add(ice_color())),
            ..default()
        }),
        props: materials.add(StandardMaterial {
            perceptual_roughness: 0.9,
            reflectance: 0.25,
            ..default()
        }),
        glow: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(1.9, 1.05, 0.34),
            unlit: true,
            ..default()
        }),
        pane: materials.add(StandardMaterial {
            base_color: Color::linear_rgba(1.5, 0.78, 0.24, 0.62),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
    }
}

#[test]
fn textures_repeat_without_seams() {
    for i in 0..16 {
        let t = i as f32 / 16.;
        for (a, b) in [
            (Vec2::new(0., t), Vec2::new(1., t)),
            (Vec2::new(t, 0.), Vec2::new(t, 1.)),
        ] {
            assert!((drifts(a) - drifts(b)).abs() < 1e-4);
            assert!((cracks(a, 3, 63) - cracks(b, 3, 63)).abs() < 1e-4);
        }
    }
    let image = ice_color();
    let texels: usize = (0..=8).map(|level| (SIZE >> level) * (SIZE >> level)).sum();
    assert_eq!(image.texture_descriptor.mip_level_count, 9);
    assert_eq!(image.data.unwrap().len(), texels * 4);
}
