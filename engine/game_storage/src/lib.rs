//! Save files that survive crashes, damage and older programs. The game decides what the bytes
//! mean. Every step leaves either the new file or the previous one in place.
//!
//! Next to `world.ron` this uses `world.ron.bak` for the previous version, `world.ron.tmp` while
//! writing, and `world.ron.damaged` or `world.ron.old` for files it could not use.
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

/// Why a game cannot use the content of a file.
#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    /// Broken, or not meant for this world. The backup is tried instead.
    Damaged(String),
    /// Written by another version of the game. Nothing is touched, and loading fails.
    Unsupported(String),
}

/// What to do with a damaged file when the backup cannot replace it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnDamage {
    /// Fail and leave everything as it is. For progress that nobody wants to lose.
    Refuse,
    /// Move the files aside and begin without them. For data that can be made again.
    StartOver,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Loaded<T> {
    /// None when there is nothing to load.
    pub value: Option<T>,
    /// The value is older than the last save, and should be written again.
    pub from_backup: bool,
    /// Unusable files under their new names.
    pub aside: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct SaveFile {
    path: PathBuf,
    on_damage: OnDamage,
}

/// Keeps other programs from opening the same save. Released when dropped.
#[derive(Debug)]
pub struct SaveLock(#[expect(dead_code, reason = "the open file holds the lock")] File);

impl SaveLock {
    /// Lock `world.lock` beside `world.ron`. Creates the folder.
    pub fn acquire(path: &Path) -> Result<Self, String> {
        let folder = path.parent().ok_or("Missing save folder")?;
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))
            .map_err(|e| e.to_string())?;
        file.try_lock().map_err(|_| "World is already open")?;
        Ok(Self(file))
    }
}

/// The content of a file, or None if it does not exist.
pub fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        raw => raw.map(Some),
    }
}

impl SaveFile {
    pub fn new(path: impl Into<PathBuf>, on_damage: OnDamage) -> Self {
        Self {
            path: path.into(),
            on_damage,
        }
    }

    fn beside(&self, extension: &str) -> PathBuf {
        self.path.with_added_extension(extension)
    }

    /// Read the save, or its backup if the save is missing or damaged.
    pub fn load<T>(&self, parse: impl Fn(&[u8]) -> Result<T, Reject>) -> Result<Loaded<T>, String> {
        // None without a file. The inner error is damage.
        let open = |path: &Path| -> Result<Option<Result<T, String>>, String> {
            let Some(raw) = read(path).map_err(|e| e.to_string())? else {
                return Ok(None);
            };
            match parse(&raw) {
                Ok(value) => Ok(Some(Ok(value))),
                Err(Reject::Damaged(why)) => Ok(Some(Err(why))),
                Err(Reject::Unsupported(why)) => Err(why),
            }
        };
        let damage = match open(&self.path)? {
            Some(Ok(value)) => {
                return Ok(Loaded {
                    value: Some(value),
                    from_backup: false,
                    aside: vec![],
                });
            }
            Some(Err(why)) => Some(why),
            None => None,
        };
        // Look at both files before moving anything.
        let backup = self.beside("bak");
        let (value, backup_damage) = match open(&backup)? {
            Some(Ok(value)) => (Some(value), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, None),
        };
        let mut unusable = vec![];
        if let Some(why) = damage.as_ref().or(backup_damage.as_ref())
            && value.is_none()
            && self.on_damage == OnDamage::Refuse
        {
            return Err(why.clone());
        }
        if damage.is_some() {
            unusable.push(&self.path);
        }
        if backup_damage.is_some() {
            unusable.push(&backup);
        }
        Ok(Loaded {
            from_backup: value.is_some(),
            value,
            aside: self.move_aside(&unusable)?,
        })
    }

    /// Begin without the files of an earlier world, but keep them under other names.
    pub fn retire(&self) -> Result<Vec<PathBuf>, String> {
        let backup = self.beside("bak");
        let old: Vec<_> = [&self.path, &backup]
            .into_iter()
            .filter(|path| path.exists())
            .collect();
        self.move_aside(&old)
    }

    fn move_aside(&self, files: &[&PathBuf]) -> Result<Vec<PathBuf>, String> {
        let extension = match self.on_damage {
            OnDamage::Refuse => "damaged",
            OnDamage::StartOver => "old",
        };
        files
            .iter()
            .map(|file| {
                let aside = file.with_added_extension(extension);
                fs::rename(file, &aside).map_err(|e| e.to_string())?;
                Ok(aside)
            })
            .collect()
    }

    /// Replace the save. The previous one becomes the backup.
    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let temp = self.beside("tmp");
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        // Without this a power cut can leave an empty file behind the new name.
        file.sync_all()?;
        drop(file);
        if self.path.exists() {
            // Copy, so that the save itself is never missing.
            let stage = self.beside("bak.tmp");
            fs::copy(&self.path, &stage)?;
            fs::rename(stage, self.beside("bak"))?;
        }
        fs::rename(temp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "1:text" in this version of the game.
    fn parse(raw: &[u8]) -> Result<String, Reject> {
        let text = str::from_utf8(raw).map_err(|e| Reject::Damaged(e.to_string()))?;
        match text.split_once(':') {
            Some(("1", text)) => Ok(text.into()),
            Some(_) => Err(Reject::Unsupported("Newer version".into())),
            None => Err(Reject::Damaged("No version".into())),
        }
    }

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("game-storage-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_save_replaces_the_last_one_and_keeps_it_as_backup() {
        let dir = folder("write");
        let save = SaveFile::new(dir.join("a.ron"), OnDamage::Refuse);
        let nothing = save.load(parse).unwrap();
        assert!(nothing.value.is_none() && !nothing.from_backup);
        for text in ["1:one", "1:two", "1:three"] {
            save.write(text.as_bytes()).unwrap();
        }
        assert_eq!(names(&dir), ["a.ron", "a.ron.bak"]);
        assert_eq!(save.load(parse).unwrap().value.unwrap(), "three");
        // A crash between two steps can leave only the backup.
        fs::remove_file(dir.join("a.ron")).unwrap();
        let loaded = save.load(parse).unwrap();
        assert_eq!(loaded.value.unwrap(), "two");
        assert!(loaded.from_backup && loaded.aside.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_write_leaves_the_save_alone() {
        let dir = folder("fail");
        let save = SaveFile::new(dir.join("a.ron"), OnDamage::Refuse);
        save.write(b"1:one").unwrap();
        fs::create_dir(dir.join("a.ron.tmp")).unwrap();
        assert!(save.write(b"1:two").is_err());
        fs::remove_dir(dir.join("a.ron.tmp")).unwrap();
        fs::create_dir(dir.join("a.ron.bak.tmp")).unwrap();
        assert!(save.write(b"1:two").is_err());
        assert_eq!(save.load(parse).unwrap().value.unwrap(), "one");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_backup_replaces_a_damaged_save_which_is_kept() {
        for (on_damage, name) in [
            (OnDamage::Refuse, "a.ron.damaged"),
            (OnDamage::StartOver, "a.ron.old"),
        ] {
            let dir = folder(name);
            let save = SaveFile::new(dir.join("a.ron"), on_damage);
            save.write(b"1:one").unwrap();
            save.write(b"1:two").unwrap();
            fs::write(dir.join("a.ron"), [0xff, 0xfe]).unwrap();
            let loaded = save.load(parse).unwrap();
            assert_eq!(loaded.value.unwrap(), "one");
            assert!(loaded.from_backup);
            assert_eq!(loaded.aside, [dir.join(name)]);
            assert_eq!(fs::read(dir.join(name)).unwrap(), [0xff, 0xfe]);
            // The next save must not replace the good backup with the damaged file.
            save.write(b"1:three").unwrap();
            assert_eq!(fs::read(dir.join("a.ron.bak")).unwrap(), b"1:one");
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn without_a_usable_backup_the_game_chooses() {
        for backup in [None, Some("broken too")] {
            let dir = folder("choose");
            let path = dir.join("a.ron");
            fs::write(&path, "broken").unwrap();
            if let Some(backup) = backup {
                fs::write(dir.join("a.ron.bak"), backup).unwrap();
            }
            let before = names(&dir);
            assert!(SaveFile::new(&path, OnDamage::Refuse).load(parse).is_err());
            assert_eq!(names(&dir), before);
            let save = SaveFile::new(&path, OnDamage::StartOver);
            let loaded = save.load(parse).unwrap();
            assert!(loaded.value.is_none() && !loaded.from_backup);
            assert_eq!(loaded.aside.len(), before.len());
            assert!(!path.exists() && names(&dir).len() == before.len());
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn files_from_another_version_are_never_touched() {
        for on_damage in [OnDamage::Refuse, OnDamage::StartOver] {
            let dir = folder("version");
            let save = SaveFile::new(dir.join("a.ron"), on_damage);
            fs::write(dir.join("a.ron"), "2:new").unwrap();
            fs::write(dir.join("a.ron.bak"), "1:old").unwrap();
            assert_eq!(save.load(parse).unwrap_err(), "Newer version");
            // Not even a damaged save is moved when its backup is newer.
            fs::write(dir.join("a.ron"), "broken").unwrap();
            fs::write(dir.join("a.ron.bak"), "2:new").unwrap();
            assert!(save.load(parse).is_err());
            assert_eq!(names(&dir), ["a.ron", "a.ron.bak"]);
            save.retire().unwrap();
            assert!(save.load(parse).unwrap().value.is_none());
            assert_eq!(names(&dir).len(), 2);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn only_one_program_opens_a_save() {
        let dir = folder("lock");
        let path = dir.join("new/a.ron");
        let lock = SaveLock::acquire(&path).unwrap();
        assert!(SaveLock::acquire(&path).is_err());
        drop(lock);
        SaveLock::acquire(&path).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
