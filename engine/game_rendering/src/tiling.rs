//! Makes material textures repeat, and stay calm far away.
use crate::Quality;
use bevy::{
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{TextureDimension, TextureFormat},
};

/// Prepare a material's texture when it has loaded, and again when a development build reloads it.
pub(super) fn prepare_once(images: &mut Assets<Image>, id: AssetId<Image>, quality: &Quality) {
    // Borrowing for writing would send it to the graphics card again.
    let fresh = |image: &Image| matches!(image.sampler, ImageSampler::Default);
    if images.get(id).is_some_and(fresh)
        && let Some(mut image) = images.get_mut(id)
    {
        prepare(&mut image, quality);
    }
}

/// Repeat in both directions, and add the smaller copies that PNG files lack. Does nothing to an
/// image that has been through this.
fn prepare(image: &mut Image, quality: &Quality) {
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: quality.anisotropy,
        ..default()
    });
    let form = &image.texture_descriptor;
    let srgb = form.format == TextureFormat::Rgba8UnormSrgb;
    let plain = srgb || form.format == TextureFormat::Rgba8Unorm;
    let single = form.mip_level_count == 1 && form.size.depth_or_array_layers == 1;
    if !(plain && single && form.dimension == TextureDimension::D2) {
        return;
    }
    let mut size = image.size();
    let Some(data) = &mut image.data else { return };
    let (mut from, mut levels) = (0, 1);
    while size.max_element() > 1 {
        let next = (size / 2).max(UVec2::ONE);
        let start = data.len();
        for y in 0..next.y {
            for x in 0..next.x {
                let texel = average(
                    &data[from..start],
                    size,
                    UVec2::new(x, y) * size / next,
                    srgb,
                );
                data.extend(texel);
            }
        }
        (from, size, levels) = (start, next, levels + 1);
    }
    image.texture_descriptor.mip_level_count = levels;
}

/// Mix four neighbours as light, not as stored values, or edges would get darker with distance.
fn average(level: &[u8], size: UVec2, at: UVec2, srgb: bool) -> [u8; 4] {
    let texel = |dx, dy| {
        let p = (at + UVec2::new(dx, dy)).min(size - 1);
        let i = (p.y * size.x + p.x) as usize * 4;
        let [r, g, b, a] = [0, 1, 2, 3].map(|k| f32::from(level[i + k]) / 255.);
        if srgb {
            Srgba::new(r, g, b, a).into()
        } else {
            LinearRgba::new(r, g, b, a)
        }
    };
    let sum = texel(0, 0) + texel(1, 0) + texel(0, 1) + texel(1, 1);
    let mean = sum * 0.25;
    let [r, g, b, a] = if srgb {
        Srgba::from(mean).to_f32_array()
    } else {
        mean.to_f32_array()
    };
    [r, g, b, a].map(|part| (part * 255.).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, render::render_resource::Extent3d};

    fn checkers(width: u32, height: u32, format: TextureFormat) -> Image {
        let texel = |i: u32| {
            let light = (i % width + i / width).is_multiple_of(2);
            let value = if light { 255 } else { 0 };
            [value, value, value, 255]
        };
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let data = (0..width * height).flat_map(texel).collect();
        let usage = RenderAssetUsages::default();
        Image::new(size, TextureDimension::D2, data, format, usage)
    }

    #[test]
    fn textures_repeat_and_get_every_smaller_copy_once() {
        for (format, gray) in [
            (TextureFormat::Rgba8UnormSrgb, 188),
            (TextureFormat::Rgba8Unorm, 128),
        ] {
            let mut image = checkers(8, 4, format);
            prepare(&mut image, &Quality::default());
            let once = image.clone();
            assert_eq!(image.texture_descriptor.mip_level_count, 4);
            let data = image.data.as_ref().unwrap();
            // 8 x 4, 4 x 2, 2 x 1 and 1 x 1.
            assert_eq!(data.len(), (32 + 8 + 2 + 1) * 4);
            assert_eq!(data[32 * 4..33 * 4], [gray, gray, gray, 255]);
            let ImageSampler::Descriptor(sampler) = &image.sampler else {
                panic!("expected its own sampler")
            };
            assert!(matches!(sampler.address_mode_u, ImageAddressMode::Repeat));
            assert!(matches!(sampler.address_mode_v, ImageAddressMode::Repeat));
            assert_eq!(sampler.anisotropy_clamp, Quality::default().anisotropy);
            prepare(&mut image, &Quality::default());
            assert_eq!(image.data, once.data);
        }
    }
}
