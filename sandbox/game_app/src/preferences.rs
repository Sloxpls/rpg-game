//! What a player prefers on this computer, such as volumes and keys. Kept in its own folder, so
//! that saved worlds can be deleted, copied or shared without it.
use bevy::prelude::warn;
use game_storage::{OnDamage, Reject, SaveFile};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;

/// Relative to the working directory, and ignored by Git.
pub const FOLDER: &str = "preferences";

/// Write one file. The previous version stays beside it.
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|error| error.to_string())?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    file(path)
        .write(text.as_bytes())
        .map_err(|error| error.to_string())
}

/// Read one file, or nothing before the first change. A damaged file is kept under another name
/// and never stops the game.
pub fn load<T: DeserializeOwned>(
    path: &Path,
    check: impl Fn(&T) -> Result<(), String>,
) -> Result<Option<T>, String> {
    let loaded = file(path).load(|bytes| {
        let value = ron::de::from_bytes(bytes).map_err(|e| Reject::Damaged(e.to_string()))?;
        check(&value).map_err(Reject::Damaged)?;
        Ok(value)
    })?;
    for aside in loaded.aside {
        warn!("Moved damaged preferences to {}", aside.display());
    }
    Ok(loaded.value)
}

fn file(path: &Path) -> SaveFile {
    SaveFile::new(path, OnDamage::StartOver)
}
