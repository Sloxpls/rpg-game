//! Finds broken materials in a game's asset directories before anybody plays it.
use super::*;
use std::collections::BTreeSet;

/// Every problem with the material files of a game and the shared library behind it, in order.
/// Checks the values and that each texture exists in either directory.
pub fn check_materials(local: impl Into<PathBuf>, shared: impl Into<PathBuf>) -> Vec<String> {
    let roots = AssetRoots::with_shared(local.into(), shared.into());
    let mut problems = Vec::new();
    let mut ids = BTreeSet::new();
    for folder in roots.folders(Path::new("materials")) {
        // A game without materials of its own has no such folder.
        let Ok(files) = std::fs::read_dir(folder) else {
            continue;
        };
        for path in files.flatten().map(|file| file.path()) {
            if path.extension().is_some_and(|extension| extension == "ron")
                && let Some(id) = path.file_stem().and_then(|stem| stem.to_str())
            {
                ids.insert(id.to_owned());
            }
        }
    }
    for id in &ids {
        match Definition::load(&roots, id) {
            Ok(definition) => problems.extend(
                definition
                    .textures()
                    .map(|path| roots.resolve(Path::new(&path)))
                    .filter(|path| !path.is_file())
                    .map(|path| format!("{id}: missing {}", path.display())),
            ),
            Err(error) => problems.push(error),
        }
    }
    problems
}

impl Definition {
    /// Paths of the textures under an asset directory.
    fn textures(&self) -> impl Iterator<Item = String> {
        [
            ("color", &self.base_color_texture),
            ("color", &self.emissive_texture),
            ("data", &self.normal_map_texture),
            ("data", &self.metallic_roughness_texture),
            ("data", &self.occlusion_texture),
            ("data", &self.depth_map_texture),
        ]
        .into_iter()
        .filter_map(|(role, id)| Some(texture_path(role, id.as_ref()?)))
    }
}

#[test]
fn reports_bad_values_and_missing_textures_in_both_directories() {
    let base = std::env::temp_dir().join(format!("check-materials-{}", std::process::id()));
    let (local, shared) = (base.join("game"), base.join("shared"));
    assert!(check_materials(&local, &shared).is_empty());
    for root in [&local, &shared] {
        std::fs::create_dir_all(root.join("materials")).unwrap();
    }
    std::fs::create_dir_all(shared.join("textures/color")).unwrap();
    std::fs::write(shared.join("textures/color/bark.png"), b"").unwrap();
    let material = |root: &Path, id: &str, text: &str| {
        std::fs::write(root.join(format!("materials/{id}.ron")), text).unwrap();
    };
    material(&local, "a_log", "(base_color_texture: Some(\"bark\"))");
    material(&shared, "plain", "(0.1, 0.2, 0.3)");
    assert!(check_materials(&local, &shared).is_empty());
    material(&local, "b_bad", "(roughness: 2.0)");
    material(&shared, "c_gone", "(normal_map_texture: Some(\"bark\"))");
    let problems = check_materials(&local, &shared);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("b_bad.ron"));
    assert!(problems[1].starts_with("c_gone: missing") && problems[1].contains("bark.png"));
    std::fs::remove_dir_all(base).unwrap();
}
