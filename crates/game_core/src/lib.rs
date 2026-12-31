use bevy::prelude::*;
use serde::de::DeserializeOwned;
use std::fs;

#[derive(Component)]
pub struct Block {
    pub size: Vec3,
    pub dynamic: bool,
    pub material: String,
}

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Phase {
    #[default]
    Loading,
    Sandbox,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

pub fn read_ron<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    ron::from_str(&source).map_err(|e| format!("{path}: {e}"))
}

#[test]
fn rejects_paths() {
    assert!(valid_id("sample_1"));
    assert!(!valid_id("../sample"));
    assert!(!valid_id(""));
}
