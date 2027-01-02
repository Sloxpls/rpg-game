//! The settings screen: interface size and keys. Volumes have their own sliders beside the menu.
use bevy::{prelude::*, window::PrimaryWindow};
use game_app::{
    controls::{Bindings, Control, key_name},
    preferences,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const SIZES: [u32; 4] = [80, 100, 125, 150];
/// The smallest space, in interface pixels, that every screen fits into.
const SPACE: Vec2 = Vec2::new(960., 640.);

/// Only what differs from the shipped keys, so that later changes to those still arrive.
type Keys = BTreeMap<Control, Vec<KeyCode>>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Interface {
    /// In percent.
    size: u32,
}

#[derive(Resource)]
pub(crate) struct Settings {
    /// None when nothing may be written, as in most tests.
    folder: Option<PathBuf>,
    shipped: Bindings,
    size: u32,
    /// The control that gets the next key.
    pub(super) waiting: Option<Control>,
}

/// What one line of the screen does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Line {
    Size,
    Key(Control),
    Reset,
    Back,
}

impl Line {
    pub(super) const COUNT: usize = Control::ALL.len() + 3;

    pub(super) fn at(index: usize) -> Self {
        match index {
            0 => Self::Size,
            i if i <= Control::ALL.len() => Self::Key(Control::ALL[i - 1]),
            i if i + 1 < Self::COUNT => Self::Reset,
            _ => Self::Back,
        }
    }
}

impl Settings {
    /// Take the shipped keys and put this player's own on top.
    pub(super) fn open(folder: Option<&Path>, bindings: &mut Bindings) -> Self {
        let mut settings = Self {
            folder: folder.map(Path::to_owned),
            shipped: bindings.clone(),
            size: 100,
            waiting: None,
        };
        let Some(folder) = folder else {
            return settings;
        };
        let known = |interface: &Interface| match SIZES.contains(&interface.size) {
            true => Ok(()),
            false => Err(format!("size must be one of {SIZES:?}")),
        };
        match preferences::load(&folder.join("interface.ron"), known) {
            Ok(Some(interface)) => settings.size = interface.size,
            Ok(None) => {}
            Err(error) => warn!("Ignoring the interface size: {error}"),
        }
        let valid = |keys: &Keys| bindings.with(keys).map(|_| ());
        match preferences::load(&folder.join("controls.ron"), valid) {
            Ok(Some(keys)) => *bindings = bindings.with(&keys).expect("checked while loading"),
            Ok(None) => {}
            Err(error) => warn!("Ignoring the changed keys: {error}"),
        }
        settings
    }

    #[cfg(all(test, feature = "debug-tools"))]
    pub(crate) fn set_size(&mut self, size: u32) {
        self.size = size;
    }

    fn write<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        preferences::save(&folder.join(name), value).map_err(|e| format!("Not saved: {e}"))
    }

    fn write_keys(&self, bindings: &Bindings) -> Result<(), String> {
        self.write("controls.ron", &bindings.changes(&self.shipped))
    }

    /// Carry out a line. Gives the message to show, or nothing for `Back`.
    pub(super) fn choose(&mut self, line: Line, bindings: &mut Bindings) -> Option<String> {
        let result = match line {
            Line::Back => return None,
            Line::Size => {
                let now = SIZES.iter().position(|&size| size == self.size);
                self.size = SIZES[now.map_or(1, |i| (i + 1) % SIZES.len())];
                self.write("interface.ron", &Interface { size: self.size })
            }
            Line::Key(control) => {
                self.waiting = Some(control);
                return Some(format!("Press a key for {}. Esc cancels.", control.name()));
            }
            Line::Reset => {
                *bindings = self.shipped.clone();
                self.write_keys(bindings)
            }
        };
        Some(result.err().unwrap_or_default())
    }

    /// The key that a player pressed after choosing a control. Gives the message to show.
    pub(super) fn press(&mut self, key: KeyCode, bindings: &mut Bindings) -> String {
        let Some(control) = self.waiting.take() else {
            return String::new();
        };
        if key == KeyCode::Escape {
            return String::new();
        }
        bindings
            .assign(control, key)
            .and_then(|()| self.write_keys(bindings))
            .err()
            .unwrap_or_default()
    }

    pub(super) fn label(&self, line: Line, bindings: &Bindings, shown: f32) -> String {
        match line {
            Line::Size => {
                let shown = (shown * 100.).round() as u32;
                let limit = if shown == self.size {
                    String::new()
                } else {
                    format!("  ({shown} % here)")
                };
                format!("Interface size:  {} %{limit}", self.size)
            }
            Line::Key(control) if self.waiting == Some(control) => {
                format!("{}:  ...", control.name())
            }
            Line::Key(control) => {
                format!("{}:  {}", control.name(), keys_name(bindings.keys(control)))
            }
            Line::Reset => "Reset keys".into(),
            Line::Back => "Back".into(),
        }
    }
}

/// Both keys of a pair go by their common name.
fn keys_name(keys: &[KeyCode]) -> String {
    let names: Vec<_> = keys.iter().map(|&key| key_name(key)).collect();
    if let [left, right] = &names[..]
        && let Some(name) = left.strip_prefix("Left ")
        && right.strip_prefix("Right ") == Some(name)
    {
        return name.to_owned();
    }
    names.join(" or ")
}

/// A large interface still has to fit into a small window.
fn fitting(size: u32, window: Vec2) -> f32 {
    let most = (window / SPACE).min_element().max(1.);
    (size as f32 / 100.).min(most)
}

pub(super) fn resize(
    settings: Res<Settings>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
) {
    if let Ok(window) = windows.single() {
        let size = fitting(settings.size, window.size());
        if scale.0 != size {
            scale.0 = size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn keys_and_size_survive_a_restart_and_reset_brings_the_shipped_ones_back() {
        let dir = folder("keys");
        let mut keys = Bindings::default();
        let mut settings = Settings::open(Some(&dir), &mut keys);
        assert!(!dir.exists(), "nothing is written before a change");
        let ride = Line::Key(Control::Ride);
        assert!(settings.choose(ride, &mut keys).unwrap().contains("Press"));
        assert_eq!(settings.press(KeyCode::KeyT, &mut keys), "");
        settings.choose(Line::Size, &mut keys);
        assert_eq!(settings.size, 125);
        assert!(settings.label(ride, &keys, 1.25).ends_with(" T"));

        let mut again = Bindings::default();
        let mut settings = Settings::open(Some(&dir), &mut again);
        assert_eq!(settings.size, 125);
        assert_eq!(again.keys(Control::Ride), [KeyCode::KeyT]);
        assert_eq!(again.keys(Control::Sprint).len(), 2);
        // Only the change is stored.
        let text = fs::read_to_string(dir.join("controls.ron")).unwrap();
        assert!(text.contains("Ride") && !text.contains("Forward"), "{text}");

        // Esc and a refused key change nothing.
        for key in [KeyCode::Escape, KeyCode::KeyM, KeyCode::F1] {
            settings.choose(ride, &mut again);
            let message = settings.press(key, &mut again);
            assert_eq!(message.is_empty(), key == KeyCode::Escape, "{message}");
            assert!(settings.waiting.is_none());
            assert_eq!(again.keys(Control::Ride), [KeyCode::KeyT]);
        }
        settings.choose(Line::Reset, &mut again);
        let mut last = Bindings::default();
        Settings::open(Some(&dir), &mut last);
        assert_eq!(last.keys(Control::Ride), [KeyCode::KeyE]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn damaged_or_impossible_preferences_are_kept_aside() {
        for (name, text) in [
            ("controls.ron", "{Ride: [KeyW]}"),
            ("controls.ron", "{Ride: []}"),
            ("controls.ron", "{Ride: [KeyI]}"),
            ("controls.ron", "{Fly: [KeyT]}"),
            ("interface.ron", "(size: 9000)"),
            ("interface.ron", "("),
        ] {
            let dir = folder("bad");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(name), text).unwrap();
            let mut keys = Bindings::default();
            let settings = Settings::open(Some(&dir), &mut keys);
            assert_eq!(settings.size, 100);
            assert_eq!(keys.keys(Control::Ride), [KeyCode::KeyE], "{text}");
            let aside = dir.join(format!("{name}.old"));
            assert_eq!(fs::read_to_string(aside).unwrap(), text);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn a_large_interface_fits_into_a_small_window() {
        assert_eq!(fitting(150, Vec2::new(3440., 1440.)), 1.5);
        assert_eq!(fitting(150, Vec2::new(1280., 720.)), 1.125);
        // Small windows keep the size they always had.
        assert_eq!(fitting(125, Vec2::new(800., 500.)), 1.);
        assert_eq!(fitting(80, Vec2::new(800., 500.)), 0.8);
    }

    #[test]
    fn a_pair_of_keys_has_one_name() {
        use KeyCode::*;
        assert_eq!(keys_name(&[ShiftLeft, ShiftRight]), "Shift");
        assert_eq!(keys_name(&[ShiftLeft, KeyT]), "Left Shift or T");
        assert_eq!(keys_name(&[ShiftLeft]), "Left Shift");
    }

    #[test]
    fn every_line_has_one_place() {
        let lines: Vec<_> = (0..Line::COUNT).map(Line::at).collect();
        assert_eq!(
            (lines[0], lines[1]),
            (Line::Size, Line::Key(Control::ALL[0]))
        );
        assert_eq!(lines[Line::COUNT - 2..], [Line::Reset, Line::Back]);
        for control in Control::ALL {
            let found = lines.iter().filter(|line| **line == Line::Key(control));
            assert_eq!(found.count(), 1);
        }
    }
}
