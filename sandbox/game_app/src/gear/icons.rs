//! Small transparent inventory illustrations, rasterized once per asset set.
use super::items::Item;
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
        3 | 13 => {
            let teal = if kind == 13 { 0xfeb632 } else { teal };
            stroke((9., 55.), (54., 10.), 1.8, steel);
            stroke((9., 55.), (23., 41.), 4., amber);
            stroke((29., 45.), (29., 45.), 7., teal);
            stroke((29., 45.), (29., 45.), 3.5, dark);
            stroke((46., 18.), (55., 9.), 2.3, 0xff6539);
            stroke((55., 10.), (55., 41.), 0.8, steel);
            stroke((55., 41.), (51., 38.), 1.2, steel);
        }
        4 | 14 => {
            let amber = if kind == 14 { 0x70ff64 } else { amber };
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
        9 => {
            for i in 0..14 {
                stroke((5., 24. + i as f32 * 1.5), (17., 34.), 1.3, 0x93a24d);
            }
            stroke((19., 23.), (25., 29.), 3.2, 0x7d8f43);
            stroke((20., 45.), (26., 39.), 3., 0x7d8f43);
            stroke((19., 34.), (46., 34.), 7.5, 0x5f7d3a);
            stroke((46., 35.), (58., 37.), 3.6, 0x6d8a42);
            stroke((21., 39.), (50., 39.), 2.2, 0xe2dfae);
            for x in [22., 29., 36., 43.] {
                stroke((x, 31.), (x + 2., 31.), 1.6, 0xc4cf86);
            }
            stroke((48., 32.), (48., 32.), 2.4, dark);
        }
        10..=12 => {
            for i in 0..16 {
                stroke((9., 21. + i as f32 * 1.5), (22., 33.), 1.3, 0x8fa5b0);
            }
            stroke((32., 24.), (37., 17.), 3.4, 0x748b98);
            stroke((30., 43.), (27., 48.), 2.6, 0x8fa5b0);
            stroke((27., 33.), (46., 33.), 9.5, 0xc9d8de);
            stroke((25., 27.), (44., 26.), 3., 0x6f8896);
            stroke((29., 39.), (46., 39.), 2.6, 0xf4f8f8);
            if kind != 10 {
                let tint = if kind == 11 { 0x985424 } else { 0xed6843 };
                stroke((27., 36.), (45., 36.), 3., tint);
                for x in [27., 33., 39.] {
                    stroke((x, 30.), (x, 30.), 1.5, tint);
                }
            }
            stroke((50., 31.), (50., 31.), 2.6, dark);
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
