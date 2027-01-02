//! Which material covers which part of a height map.
use super::HeightMap;
use bevy::prelude::*;
use serde::Deserialize;
use std::{path::Path, sync::Arc};

/// Most layers on top of the base material.
pub const LAYERS: usize = 3;

/// A material painted over the ones before it. It covers everything that its conditions leave.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub material: String,
    /// Starts at the first angle in degrees and covers fully from the second. The second can be
    /// smaller, for a material that ends where it gets steep.
    pub slope: Option<(f32, f32)>,
    /// The same for the height in metres.
    pub height: Option<(f32, f32)>,
    /// An `.r8` file beside the map with one byte per sample, from 0 for nothing to 255.
    pub mask: Option<String>,
}

/// The layers of the [`Terrain`](super::Terrain) on the same entity.
#[derive(Component, Clone, Debug)]
pub struct Layers {
    pub materials: Vec<String>,
    /// Share of each layer at every sample of the map. The base material gets the rest.
    shares: Arc<[[u8; LAYERS]]>,
}

/// 0 at the first value, 1 at the second and smooth between them.
fn ramp((from, to): (f32, f32), value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0., 1.);
    part * part * (3. - 2. * part)
}

impl Layers {
    /// Work out the shares once. Masks are read from `folder`.
    pub fn load(map: &HeightMap, layers: &[Layer], folder: &str) -> Result<Self, String> {
        if layers.len() > LAYERS {
            return Err(format!("at most {LAYERS} layers, found {}", layers.len()));
        }
        let mut masks = Vec::new();
        for layer in layers {
            let name = &layer.material;
            let ramps = [layer.slope, layer.height];
            if !crate::valid_id(name) {
                return Err(format!("invalid material ID of a layer: {name}"));
            }
            for (from, to) in ramps.into_iter().flatten() {
                if !(from.is_finite() && to.is_finite() && from != to) {
                    return Err(format!("layer {name}: {from} to {to} is no range"));
                }
            }
            masks.push(match &layer.mask {
                Some(mask) => Some(read_mask(map, mask, folder)?),
                None => None,
            });
        }
        let (columns, rows) = (map.columns(), map.rows());
        let samples = (0..rows).flat_map(|z| (0..columns).map(move |x| (x, z)));
        let shares = samples.enumerate().map(|(i, (x, z))| {
            let slope = map.normal(x, z).y.clamp(-1., 1.).acos().to_degrees();
            let height = map.sample(x, z);
            let (mut left, mut shares) = (1., [0; LAYERS]);
            // The last layer lies on top, so it takes its share first.
            for (k, (layer, mask)) in layers.iter().zip(&masks).enumerate().rev() {
                let share = layer.slope.map_or(1., |range| ramp(range, slope))
                    * layer.height.map_or(1., |range| ramp(range, height))
                    * mask.as_ref().map_or(1., |mask| f32::from(mask[i]) / 255.);
                shares[k] = (left * share * 255.).round() as u8;
                left *= 1. - share;
            }
            shares
        });
        Ok(Self {
            materials: layers.iter().map(|layer| layer.material.clone()).collect(),
            shares: shares.collect(),
        })
    }

    /// Shares at a sample of `map`, from 0 to 1.
    pub fn at(&self, map: &HeightMap, x: u32, z: u32) -> [f32; LAYERS] {
        self.shares[(z * map.columns() + x) as usize].map(|share| f32::from(share) / 255.)
    }
}

fn read_mask(map: &HeightMap, name: &str, folder: &str) -> Result<Vec<u8>, String> {
    if !crate::valid_id(name) {
        return Err(format!("invalid mask ID: {name}"));
    }
    let path = Path::new(folder).join(name).with_extension("r8");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let expected = (map.columns() * map.rows()) as usize;
    if bytes.len() != expected {
        return Err(format!(
            "{}: expected {expected} bytes, found {}",
            path.display(),
            bytes.len()
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(material: &str) -> Layer {
        Layer {
            material: material.into(),
            ..default()
        }
    }

    /// Flat up to x = 16 and then rising at 45 degrees.
    fn bank() -> HeightMap {
        HeightMap::from_fn([33, 33], 1., |p| (p.x - 16.).max(0.)).unwrap()
    }

    #[test]
    fn slope_and_height_choose_the_material_and_the_last_layer_is_on_top() {
        let map = bank();
        let rock = Layer {
            slope: Some((20., 40.)),
            ..layer("rock")
        };
        let snow = Layer {
            height: Some((10., 12.)),
            ..layer("snow")
        };
        let low = Layer {
            slope: Some((40., 20.)),
            ..layer("grass")
        };
        let layers = Layers::load(&map, &[rock, snow, low], "").unwrap();
        assert_eq!(layers.materials, ["rock", "snow", "grass"]);
        assert_eq!(layers.at(&map, 4, 4), [0., 0., 1.]);
        assert_eq!(layers.at(&map, 20, 4), [1., 0., 0.]);
        assert_eq!(layers.at(&map, 30, 4), [0., 1., 0.]);
        // Height 11 is half way.
        let [rock, snow, _] = layers.at(&map, 27, 9);
        assert!((rock - 0.5).abs() < 0.01 && (snow - 0.5).abs() < 0.01);
    }

    #[test]
    fn a_mask_paints_by_hand_and_wrong_ones_are_named() {
        let dir = std::env::temp_dir().join(format!("terrain-mask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let folder = dir.to_str().unwrap();
        let map = bank();
        let path = Layer {
            mask: Some("path".into()),
            ..layer("gravel")
        };
        let load = |layer: &Layer| Layers::load(&map, std::slice::from_ref(layer), folder);
        assert!(load(&path).unwrap_err().contains("path.r8"));
        let mut bytes = vec![0; 33 * 33];
        bytes[2 * 33 + 5] = 255;
        std::fs::write(dir.join("path.r8"), &bytes[1..]).unwrap();
        assert!(load(&path).unwrap_err().contains("1089 bytes"));
        std::fs::write(dir.join("path.r8"), &bytes).unwrap();
        let layers = load(&path).unwrap();
        assert_eq!(layers.at(&map, 5, 2), [1., 0., 0.]);
        assert_eq!(layers.at(&map, 2, 5), [0.; 3]);

        for (mask, slope, material) in [
            (Some("../path"), None, "rock"),
            (None, Some((3., 3.)), "rock"),
            (None, Some((f32::NAN, 3.)), "rock"),
            (None, None, "Rock!"),
        ] {
            let wrong = Layer {
                mask: mask.map(Into::into),
                slope,
                ..layer(material)
            };
            assert!(load(&wrong).is_err(), "{wrong:?}");
        }
        assert!(Layers::load(&map, &vec![layer("rock"); 4], "").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
