//! Reusable objects described in files. A profile says what every copy has in common. Whatever
//! changes during play belongs to the spawned entity.
use crate::{BodyKind, BoxSize, SurfaceMaterial, read_ron, valid_id};
use bevy::prelude::*;
use serde::Deserialize;
use std::path::Path;

/// Files of another version are refused instead of guessed at.
const VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ObjectProfile {
    version: u32,
    /// The same as the file name.
    id: String,
    /// Full extents in metres.
    size: [f32; 3],
    material: String,
    body: BodyKind,
}

/// The profile a spawned object came from.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct ObjectId(pub String);

impl ObjectProfile {
    /// Read `<folder>/<id>.ron`. The game tells which materials it has, because looking them up
    /// belongs to the renderer.
    pub fn load(
        folder: &Path,
        id: &str,
        has_material: impl Fn(&str) -> bool,
    ) -> Result<Self, String> {
        /// Read first, so that a newer file names its version and not an unknown field.
        #[derive(Deserialize)]
        struct Version {
            version: u32,
        }
        if !valid_id(id) {
            return Err(format!("invalid object ID {id:?}"));
        }
        let path = folder.join(id).with_extension("ron");
        let path = path.to_str().ok_or("object folder must be UTF-8")?;
        let Version { version } = read_ron(path)?;
        if version != VERSION {
            return Err(format!("{path}: version {version}, expected {VERSION}"));
        }
        let profile: Self = read_ron(path)?;
        if profile.id != id {
            return Err(format!("{path}: id is {:?}", profile.id));
        }
        if !profile.size.iter().all(|v| (0.01..=100.).contains(v)) {
            return Err(format!("{path}: size must be in 0.01..=100 m"));
        }
        if !valid_id(&profile.material) || !has_material(&profile.material) {
            return Err(format!("{path}: unknown material {:?}", profile.material));
        }
        Ok(profile)
    }

    /// One copy. Add its place, and anything the game wants to change on this copy alone.
    pub fn instance(&self) -> impl Bundle + use<> {
        (
            ObjectId(self.id.clone()),
            BoxSize(self.size.into()),
            SurfaceMaterial(self.material.clone()),
            self.body,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str =
        r#"(version: 1, id: "crate", size: (1., 0.8, 1.), material: "wood", body: Dynamic)"#;

    #[test]
    fn refuses_malformed_files_and_unknown_references() {
        let folder = std::env::temp_dir().join(format!("objects-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let load = |text: &str| {
            std::fs::write(folder.join("crate.ron"), text).unwrap();
            ObjectProfile::load(&folder, "crate", |id| id == "wood")
        };
        assert_eq!(load(GOOD).unwrap().size, [1., 0.8, 1.]);
        for (from, to, why) in [
            ("version: 1", "version: 2, glow: 3", "version 2"),
            ("version: 1, ", "", "version"),
            ("\"crate\"", "\"barrel\"", "barrel"),
            ("0.8", "-0.8", "size"),
            ("0.8", "NaN", "size"),
            ("\"wood\"", "\"gold\"", "gold"),
            ("\"wood\"", "\"../wood\"", "material"),
            ("Dynamic", "Flying", "crate.ron"),
            ("body", "glow: 1, body", "glow"),
            ("(version", "version", "crate.ron"),
        ] {
            assert!(GOOD.contains(from));
            let error = load(&GOOD.replace(from, to)).unwrap_err();
            assert!(error.contains(why), "{to}: {error}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
        for id in ["../crate", "", "crate"] {
            assert!(ObjectProfile::load(&folder, id, |_| true).is_err());
        }
    }
}
