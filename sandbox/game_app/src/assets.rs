//! Finds missing and broken files before the window opens.
use crate::wilds;
use game_app::{
    SledKind, Sound,
    avatar::{RIDER_MODEL, SledVisual},
};

/// Every problem with the files that the game refers to. The game can start anyway, because
/// missing models, materials and sounds are replaced or left out.
pub fn problems(root: &str, sled: &SledVisual) -> Vec<String> {
    let (local, shared) = (format!("{root}/assets"), format!("{root}/assets/shared"));
    let models = SledKind::ALL.map(SledKind::asset);
    let models = models
        .into_iter()
        .chain(sled.model())
        .chain([wilds::REINDEER, RIDER_MODEL]);
    let used = Sound::ALL
        .into_iter()
        .map(|sound| sound.path().to_owned())
        .chain(models.map(game_rendering::model_path))
        .chain([wilds::SKY_SHADER, game_rendering::SHADER_PREVIEW_PATH].map(str::to_owned));
    let mut problems = game_rendering::missing_assets(&local, &shared, used);
    problems.extend(game_rendering::check_materials(local, shared));
    problems
}

#[test]
fn every_file_the_game_refers_to_exists() {
    let sled = SledVisual::load("../../config/sled_visual.ron");
    assert!(sled.model().is_some());
    let found = problems("../..", &sled);
    assert!(found.is_empty(), "{found:#?}");
    // Without the files, each of them is named once.
    let missing = problems("nowhere", &sled);
    for name in [
        "menu_theme.wav",
        "korp_850.glb",
        "reindeer.glb",
        "winter_valley_rider.glb",
        "winter_sky.wesl",
    ] {
        let count = missing.iter().filter(|line| line.contains(name)).count();
        assert_eq!(count, 1, "{name}: {missing:#?}");
    }
}
