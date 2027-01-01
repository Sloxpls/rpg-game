//! Pressed snow on disk, in its own file beside the world save. See decision 018.
use super::trail::{AREA, Field, Trails};
use crate::gear::WorldFile;
use bevy::prelude::*;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::{
    fs,
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    thread::JoinHandle,
};

/// Ends with the format version.
const HEADER: &[u8; 8] = b"WVSNOW\0\x01";
/// Seconds between saves while the snow changes.
const INTERVAL: f32 = 30.;
/// Quads handled at a time, so that the game never waits long for the saving thread.
const BATCH: usize = 64;

/// Write a quad. `read_quad` is the opposite.
pub fn write_quad(out: &mut impl Write, quad: IVec2, cells: &[i8; AREA]) -> io::Result<()> {
    out.write_all(&quad.x.to_le_bytes())?;
    out.write_all(&quad.y.to_le_bytes())?;
    out.write_all(&cells.map(i8::cast_unsigned))
}

pub fn read_quad(from: &mut impl Read) -> io::Result<(IVec2, [i8; AREA])> {
    let mut cells = [0; AREA];
    let quad = IVec2::new(number(from)? as i32, number(from)? as i32);
    from.read_exact(&mut cells)?;
    Ok((quad, cells.map(u8::cast_signed)))
}

fn number(from: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    from.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

enum Content {
    Snow(Field),
    Missing,
    /// Unreadable or from another world.
    Foreign,
    /// Written by a newer version of the game.
    Newer,
}

fn load(path: &Path, seed: u32) -> io::Result<Content> {
    let raw = match fs::read(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Content::Missing),
        raw => raw?,
    };
    let Some((header, packed)) = raw.split_first_chunk::<8>() else {
        return Ok(Content::Foreign);
    };
    if header != HEADER {
        let newer = header[..7] == HEADER[..7];
        return Ok(if newer {
            Content::Newer
        } else {
            Content::Foreign
        });
    }
    // Damage shows as a decoding error or a wrong checksum at the end.
    let read = || -> io::Result<Option<Field>> {
        let mut data = ZlibDecoder::new(packed);
        if number(&mut data)? != seed {
            return Ok(None);
        }
        let mut field = Field::new(seed);
        for _ in 0..number(&mut data)? {
            let (quad, cells) = read_quad(&mut data)?;
            field.merge(quad, &cells);
        }
        Ok((data.read(&mut [0])? == 0).then_some(field))
    };
    Ok(match read() {
        Ok(Some(field)) => Content::Snow(field),
        _ => Content::Foreign,
    })
}

fn store(trails: &Trails, path: &Path) -> io::Result<()> {
    // Changes made from here on belong to the next save, even if this one includes some.
    trails.write().set_unsaved(false);
    let write = || -> io::Result<()> {
        let (seed, quads) = {
            let field = trails.read();
            (field.seed(), field.pressed())
        };
        let mut data = ZlibEncoder::new(HEADER.to_vec(), Compression::fast());
        data.write_all(&seed.to_le_bytes())?;
        data.write_all(&u32::try_from(quads.len()).unwrap().to_le_bytes())?;
        for batch in quads.chunks(BATCH) {
            let cells: Vec<_> = {
                let field = trails.read();
                batch
                    .iter()
                    .map(|&quad| *field.cells(quad).expect("quads are never removed"))
                    .collect()
            };
            for (&quad, cells) in batch.iter().zip(&cells) {
                write_quad(&mut data, quad, cells)?;
            }
        }
        let temp = path.with_extension("snow.tmp");
        let mut file = fs::File::create(&temp)?;
        file.write_all(&data.finish()?)?;
        file.sync_all()?;
        drop(file);
        if path.exists() {
            fs::rename(path, path.with_extension("snow.bak"))?;
        }
        fs::rename(temp, path)
    };
    write().inspect_err(|_| trails.write().set_unsaved(true))
}

#[derive(Resource)]
pub struct Archive {
    /// None when the existing file must stay as it is.
    path: Option<PathBuf>,
    trails: Trails,
    timer: f32,
    job: Option<JoinHandle<io::Result<()>>>,
}

impl Archive {
    /// Read the snow that belongs to this world.
    pub fn open(world: &WorldFile, trails: &Trails) -> Self {
        let path = world.path.with_extension("snow");
        let path = match restore(&path, world.fresh, trails) {
            Ok(()) => Some(path),
            Err(error) => {
                warn!("Snow tracks will not be saved: {error}");
                None
            }
        };
        Self {
            path,
            trails: trails.clone(),
            timer: 0.,
            job: None,
        }
    }

    fn collect(&mut self) {
        let Some(job) = self.job.take() else { return };
        match job.join() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => warn!("Cannot save snow tracks: {error}"),
            Err(_) => warn!("Saving snow tracks stopped unexpectedly"),
        }
    }
}

fn restore(path: &Path, fresh: bool, trails: &Trails) -> io::Result<()> {
    let backup = path.with_extension("snow.bak");
    let seed = trails.read().seed();
    for file in [path, &backup] {
        let content = if fresh && file.exists() {
            Content::Foreign
        } else {
            load(file, seed)?
        };
        match content {
            Content::Snow(mut field) => {
                // The visible chunks are built after this and read everything.
                field.take_changed();
                field.set_unsaved(file != path);
                *trails.write() = field;
                return Ok(());
            }
            Content::Missing => {}
            Content::Foreign => {
                let aside = file.with_added_extension("old");
                warn!("Keeping unusable snow tracks as {}", aside.display());
                fs::rename(file, aside)?;
            }
            Content::Newer => return Err(io::Error::other("the file is from a newer version")),
        }
    }
    Ok(())
}

/// Save on another thread now and then.
pub fn regularly(time: Res<Time>, archive: Option<ResMut<Archive>>) {
    let Some(mut archive) = archive else { return };
    archive.timer += time.delta_secs();
    if archive.job.as_ref().is_some_and(JoinHandle::is_finished) {
        archive.collect();
    }
    if archive.timer < INTERVAL || archive.job.is_some() || !archive.trails.read().unsaved() {
        return;
    }
    let Some(path) = archive.path.clone() else {
        return;
    };
    archive.timer = 0.;
    let trails = archive.trails.clone();
    archive.job = Some(std::thread::spawn(move || store(&trails, &path)));
}

/// Save what is left before the world closes.
pub fn finish(archive: Option<ResMut<Archive>>) {
    let Some(mut archive) = archive else { return };
    archive.collect();
    if let Some(path) = &archive.path
        && archive.trails.read().unsaved()
        && let Err(error) = store(&archive.trails, path)
    {
        warn!("Cannot save snow tracks: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wilds::land::DEFAULT_SEED;

    fn world(dir: &Path, fresh: bool) -> WorldFile {
        WorldFile {
            path: dir.join("winter-solo.ron"),
            fresh,
        }
    }
    fn open(world: &WorldFile, seed: u32) -> (Archive, Trails) {
        let trails = Trails::new(seed);
        (Archive::open(world, &trails), trails)
    }
    fn mark(trails: &Trails, x: i32) {
        let mut cells = [0; AREA];
        cells[100] = 30;
        cells[101] = -9;
        trails.write().merge(IVec2::new(x, 1), &cells);
    }
    fn save(archive: Archive) {
        let mut app = App::new();
        app.insert_resource(archive).add_systems(Update, finish);
        app.update();
    }
    fn marks(trails: &Trails) -> Vec<i32> {
        let mut marks: Vec<_> = trails.read().pressed().iter().map(|q| q.x).collect();
        marks.sort();
        marks
    }

    #[test]
    fn snow_survives_restarts_damage_and_new_worlds() {
        let dir = std::env::temp_dir().join(format!("winter-snow-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("winter-solo.snow");
        let seed = DEFAULT_SEED;
        let old = world(&dir, false);

        let (archive, trails) = open(&world(&dir, true), seed);
        mark(&trails, -2);
        save(archive);
        let (archive, trails) = open(&old, seed);
        assert_eq!(marks(&trails), [-2]);
        assert_eq!(trails.read().cells(IVec2::new(-2, 1)).unwrap()[101], -9);
        assert!(!trails.read().unsaved());
        mark(&trails, 3);
        save(archive);

        // A damaged file is kept aside and the previous save takes over.
        let mut raw = fs::read(&file).unwrap();
        let middle = raw.len() / 2;
        raw[middle] ^= 0x55;
        fs::write(&file, &raw).unwrap();
        let (archive, trails) = open(&old, seed);
        assert_eq!(marks(&trails), [-2]);
        assert_eq!(fs::read(dir.join("winter-solo.snow.old")).unwrap(), raw);
        save(archive);
        assert_eq!(marks(&open(&old, seed).1), [-2]);

        // A newer file is neither read nor replaced.
        let good = fs::read(&file).unwrap();
        let mut newer = good.clone();
        newer[7] += 1;
        fs::write(&file, &newer).unwrap();
        let (archive, trails) = open(&old, seed);
        mark(&trails, 5);
        save(archive);
        assert_eq!(fs::read(&file).unwrap(), newer);
        fs::write(&file, &good).unwrap();

        // Another world never gets these tracks.
        assert!(marks(&open(&old, seed + 1).1).is_empty());
        fs::write(&file, &good).unwrap();
        assert!(marks(&open(&world(&dir, true), seed).1).is_empty());
        assert!(!file.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_continues_in_the_background() {
        let dir = std::env::temp_dir().join(format!("winter-snow-job-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (archive, trails) = open(&world(&dir, true), DEFAULT_SEED);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(200),
            ))
            .insert_resource(archive)
            .add_systems(Last, regularly);
        mark(&trails, 1);
        for _ in 0..140 {
            app.update();
        }
        assert!(trails.read().unsaved());
        for _ in 0..20 {
            app.update();
        }
        app.world_mut().resource_mut::<Archive>().collect();
        assert!(!trails.read().unsaved());
        assert_eq!(marks(&open(&world(&dir, false), DEFAULT_SEED).1), [1]);
        fs::remove_dir_all(dir).unwrap();
    }
}
