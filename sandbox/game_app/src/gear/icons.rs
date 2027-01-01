//! Small transparent inventory illustrations, rasterized once per asset set.
use super::model::Item;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub(super) fn icon(kind: Item) -> Image {
    let mut pixels = vec![0; 64 * 64 * 4];
    let mut stroke = |a: (f32, f32), b: (f32, f32), r: f32, rgb: u32| {
        let a = Vec2::from(a);
        let d = Vec2::from(b) - a;
        for y in 0..64 {
            for x in 0..64 {
                let p = Vec2::new(x as f32, y as f32) - a;
                let t = (p.dot(d) / d.length_squared().max(0.001)).clamp(0., 1.);
                let alpha = ((r + 0.5 - (p - t * d).length()).clamp(0., 1.) * 255.) as u8;
                if alpha != 0 {
                    let i = 4 * (64 * y + x);
                    let [_, red, green, blue] = rgb.to_be_bytes();
                    pixels[i..i + 4].copy_from_slice(&[red, green, blue, alpha]);
                }
            }
        }
    };
    let steel = 0xd6e8ed;
    let teal = 0x5bcfca;
    let amber = 0xffac49;
    let dark = 0x213748;
    match kind {
        1 => {
            for (x, y) in [(0., 0.), (11., 9.), (13., -6.)] {
                stroke((12. + x, 42. + y), (37. + x, 17. + y), 8., 0x9e5431);
                stroke((9. + x, 39. + y), (34. + x, 14. + y), 1., 0xef9350);
                stroke((12. + x, 42. + y), (12. + x, 42. + y), 6., 0xffca7c);
                stroke((12. + x, 42. + y), (12. + x, 42. + y), 3., 0xb26835);
            }
        }
        2 => {
            stroke((12., 54.), (47., 19.), 2.5, steel);
            stroke((47., 19.), (39., 11.), 2.5, steel);
            stroke((39., 11.), (45., 5.), 3., amber);
            stroke((45., 21.), (54., 12.), 3.8, amber);
            for s in [0., 7., 14., 21.] {
                stroke((9. + s, 45. - s), (20. + s, 50. - s), 3.7, 0x1f969e);
                stroke((9. + s, 43. - s), (20. + s, 48. - s), 1.6, 0x83eee5);
            }
        }
        3 => {
            stroke((9., 55.), (54., 10.), 1.8, steel);
            stroke((9., 55.), (23., 41.), 4., amber);
            stroke((29., 45.), (29., 45.), 7., teal);
            stroke((29., 45.), (29., 45.), 3.5, dark);
            stroke((46., 18.), (55., 9.), 2.3, 0xff6539);
            stroke((55., 10.), (55., 41.), 0.8, steel);
            stroke((55., 41.), (51., 38.), 1.2, steel);
        }
        4 => {
            stroke((33., 31.), (33., 51.), 2., steel);
            stroke((33., 51.), (21., 55.), 2., steel);
            stroke((21., 55.), (16., 44.), 2., steel);
            stroke((33., 51.), (46., 44.), 2., steel);
            stroke((46., 44.), (45., 38.), 2., steel);
            stroke((33., 9.), (33., 34.), 6., amber);
            stroke((33., 23.), (33., 34.), 6., 0xf26336);
            stroke((33., 10.), (33., 10.), 2., dark);
        }
        5 => {
            for i in 0..16 {
                stroke((9., 21. + i as f32 * 1.5), (24., 33.), 1.4, amber);
            }
            stroke((29., 23.), (36., 16.), 4., 0x96a64e);
            stroke((38., 43.), (32., 50.), 3.5, 0xf98238);
            stroke((28., 33.), (46., 33.), 11., 0xb4ca65);
            stroke((30., 40.), (47., 40.), 3., 0xffda87);
            for x in [24., 31., 38.] {
                stroke((x, 24.), (x + 2., 33.), 2., 0x456750);
            }
            stroke((49., 30.), (49., 30.), 3., dark);
        }
        6 => {
            stroke((20., 24.), (20., 12.), 3., amber);
            stroke((20., 12.), (36., 12.), 3., amber);
            stroke((36., 12.), (36., 24.), 3., amber);
            stroke((46., 23.), (50., 15.), 5., steel);
            for x in 13..52 {
                stroke((x as f32, 25.), (x as f32, 53.), 3., 0xe3623c);
            }
            stroke((21., 30.), (43., 48.), 2., amber);
            stroke((43., 30.), (21., 48.), 2., amber);
        }
        8 => {
            for y in 30..52 {
                stroke((13., y as f32), (51., y as f32), 2., 0xc8302a);
            }
            stroke((24., 27.), (24., 18.), 2.4, steel);
            stroke((24., 18.), (40., 18.), 2.4, steel);
            stroke((40., 18.), (40., 27.), 2.4, steel);
            stroke((12., 37.), (52., 37.), 1.4, dark);
            stroke((32., 35.), (32., 41.), 3.4, amber);
        }
        _ => {
            for i in 0..48 {
                let d = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 48.);
                let p = Vec2::splat(32.) + d * Vec2::new(23., 17.);
                stroke(
                    p.into(),
                    p.into(),
                    4.,
                    if i % 3 == 0 { steel } else { 0x7994a9 },
                );
            }
        }
    }
    Image::new(
        Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
