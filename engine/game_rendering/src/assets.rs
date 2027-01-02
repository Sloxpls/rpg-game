//! Local files override the same relative path in the shared desktop library.
use bevy::{
    asset::io::{
        AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceId, PathStream, Reader,
        file::FileAssetReader,
    },
    prelude::*,
};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) struct AssetRoots {
    local: PathBuf,
    shared: Option<PathBuf>,
}

impl AssetRoots {
    pub(super) fn local(local: PathBuf) -> Self {
        Self {
            local,
            shared: None,
        }
    }

    pub(super) fn with_shared(local: PathBuf, shared: PathBuf) -> Self {
        Self {
            local,
            shared: Some(shared),
        }
    }

    /// A relative folder in the local directory, then in the shared one.
    pub(super) fn folders(&self, relative: &Path) -> impl Iterator<Item = PathBuf> {
        let roots = [Some(&self.local), self.shared.as_ref()];
        roots
            .into_iter()
            .flatten()
            .map(move |root| root.join(relative))
    }

    pub(super) fn register(app: &mut App, local: &str, shared: PathBuf) -> Self {
        let roots = Self::with_shared(local.into(), shared.clone());
        let local_root = roots.local.clone();
        let source = AssetSourceBuilder::platform_default(local, None).with_reader(move || {
            Box::new(LibraryReader {
                local: FileAssetReader::new(&local_root),
                shared: FileAssetReader::new(&shared),
            })
        });
        app.register_asset_source(AssetSourceId::Default, source);
        roots
    }

    pub(super) fn resolve(&self, relative: &Path) -> PathBuf {
        if let Some(shared) = &self.shared
            && use_shared(&self.local, relative)
        {
            return shared.join(relative);
        }
        self.local.join(relative)
    }
}

/// Which of a game's asset paths exist neither in its own directory nor in the shared library.
/// Gives one line for each, in order and without repeats.
pub fn missing_assets(
    local: impl Into<PathBuf>,
    shared: impl Into<PathBuf>,
    used: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let roots = AssetRoots::with_shared(local.into(), shared.into());
    let used: std::collections::BTreeSet<_> = used.into_iter().collect();
    used.iter()
        .filter(|path| !roots.resolve(Path::new(path)).is_file())
        .map(|path| format!("missing asset {path}"))
        .collect()
}

// Only absence allows fallback. A broken or inaccessible local override must surface its error.
fn use_shared(local: &Path, relative: &Path) -> bool {
    matches!(local.join(relative).try_exists(), Ok(false))
}

struct LibraryReader {
    local: FileAssetReader,
    shared: FileAssetReader,
}

impl LibraryReader {
    fn source(&self, path: &Path) -> &FileAssetReader {
        if use_shared(self.local.root_path(), path) {
            &self.shared
        } else {
            &self.local
        }
    }
}

impl AssetReader for LibraryReader {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        self.source(path).read(path).await
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        // Metadata travels with its file, even when only the shared copy has a sidecar.
        self.source(path).read_meta(path).await
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        self.source(path).read_directory(path).await
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        self.source(path).is_directory(path).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::tasks::block_on;
    use std::fs;

    #[test]
    fn bevy_reads_each_asset_and_its_metadata_from_the_same_root() {
        let base = std::env::temp_dir().join(format!("asset-roots-{}", std::process::id()));
        let local = base.join("game");
        let shared = base.join("shared");
        let path = Path::new("textures/color/ice.png");
        for root in [&local, &shared] {
            fs::create_dir_all(root.join("textures/color")).unwrap();
        }
        fs::write(shared.join(path), b"common").unwrap();
        let meta = shared.join("textures/color/ice.png.meta");
        fs::write(&meta, b"sidecar").unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        crate::PresentationPlugin::with_shared_assets(&mut app, local.to_str().unwrap(), &shared);
        app.add_plugins(AssetPlugin::default());
        let server = app.world().resource::<AssetServer>();
        let reader = server.get_source(AssetSourceId::Default).unwrap().reader();
        let bytes = || {
            block_on(async {
                let mut data = Vec::new();
                reader
                    .read(path)
                    .await
                    .unwrap()
                    .read_to_end(&mut data)
                    .await
                    .unwrap();
                data
            })
        };
        assert_eq!(bytes(), b"common");
        assert_eq!(block_on(reader.read_meta_bytes(path)).unwrap(), b"sidecar");
        fs::write(local.join(path), b"unique").unwrap();
        assert_eq!(bytes(), b"unique");
        assert!(block_on(reader.read_meta_bytes(path)).is_err());
        fs::remove_file(local.join(path)).unwrap();
        assert_eq!(bytes(), b"common");
        fs::remove_file(shared.join(path)).unwrap();
        assert!(block_on(reader.read(path)).is_err());
        fs::remove_file(meta).unwrap();
        for root in [local, shared] {
            fs::remove_dir(root.join("textures/color")).unwrap();
            fs::remove_dir(root.join("textures")).unwrap();
            fs::remove_dir(root).unwrap();
        }
        fs::remove_dir(base).unwrap();
    }
}

#[test]
fn missing_assets_are_named_once_and_shared_ones_count() {
    let base = std::env::temp_dir().join(format!("missing-assets-{}", std::process::id()));
    let (local, shared) = (base.join("game"), base.join("shared"));
    std::fs::create_dir_all(local.join("models")).unwrap();
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(local.join("models/sled.glb"), b"").unwrap();
    std::fs::write(shared.join("wind.wav"), b"").unwrap();
    // A folder is no file.
    let used = [
        "models/sled.glb",
        "wind.wav",
        "b.png",
        "a.png",
        "b.png",
        "models",
    ];
    let found = missing_assets(&local, &shared, used.map(str::to_owned));
    assert_eq!(
        found,
        [
            "missing asset a.png",
            "missing asset b.png",
            "missing asset models"
        ]
    );
    std::fs::remove_dir_all(base).unwrap();
}
