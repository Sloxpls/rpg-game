//! How the screens look to players who cannot tell red from green.
use super::*;
use crate::gear::world::WorldState;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

/// Full protanopia and deuteranopia by Machado, Oliveira and Fernandes, 2009. Row by row, for
/// linear colors.
pub(crate) const EYES: [(&str, [f32; 9]); 2] = [
    (
        "protan",
        [
            0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116,
            1.051998,
        ],
    ),
    (
        "deutan",
        [
            0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.011820, 0.042940,
            0.968881,
        ],
    ),
];

pub(crate) fn seen(eye: &[f32; 9], [r, g, b]: [u8; 3]) -> [u8; 3] {
    let color = Color::srgb_u8(r, g, b).to_linear().to_vec3();
    let color = Mat3::from_cols_array(eye).transpose() * color;
    let color = LinearRgba::from_vec3(color.clamp(Vec3::ZERO, Vec3::ONE));
    let [r, g, b, _] = Srgba::from(color).to_u8_array();
    [r, g, b]
}

/// Saves `<name>-<eye>.png` beside a picture.
fn convert(name: &str) {
    let bytes = std::fs::read(format!("{name}.png")).unwrap();
    let picture = Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        default(),
    );
    let picture = picture.unwrap().try_into_dynamic().unwrap().to_rgb8();
    for (eye, matrix) in EYES {
        let mut picture = picture.clone();
        let mut known = std::collections::HashMap::new();
        for pixel in picture.as_chunks_mut::<3>().0 {
            let color = *pixel;
            let color = known.entry(color).or_insert_with(|| seen(&matrix, color));
            *pixel = *color;
        }
        picture.save(format!("{name}-{eye}.png")).unwrap();
    }
}

#[test]
#[ignore = "requires a desktop GPU"]
fn screens_without_red_and_green() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = build_app(false).unwrap();
    app.add_systems(
        PreUpdate,
        (|world: &mut World, mut frame: Local<usize>| {
            *frame += 1;
            world.resource_mut::<ButtonInput<KeyCode>>().release_all();
            match *frame {
                5 => world.resource_mut::<NextState<Phase>>().set(Phase::Sandbox),
                60 => {
                    for sled in world.resource_mut::<WorldState>().sleds.values_mut() {
                        (sled.fuel, sled.belt) = (sled.fuel / 10, sled.belt / 10);
                    }
                }
                30 | 120 | 180 => {
                    let name = match *frame {
                        30 => "opening",
                        120 => "riding",
                        _ => "map",
                    };
                    world
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(format!("target/sight-{name}.png")));
                }
                130 => world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::KeyM),
                210 => {
                    world.write_message(AppExit::Success);
                }
                _ => {}
            }
        })
        .in_set(bevy::input::InputSystems)
        .after(bevy::input::keyboard::keyboard_input_system),
    );
    assert_eq!(app.run(), AppExit::Success);
    for name in ["sight-riding", "sight-map"] {
        convert(&format!("target/{name}"));
    }
    // The fishing probe leaves this one.
    if std::path::Path::new("target/fishing-335.png").exists() {
        convert("target/fishing-335");
    }
}
