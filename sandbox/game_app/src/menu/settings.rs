//! The settings screens. Volumes have their own sliders beside the menu.
use super::Screen;
use bevy::{prelude::*, window::PrimaryWindow};
use game_app::{
    controls::{Bindings, Control, key_name},
    preferences,
};
use game_camera::LookSpeed;
use game_core::VerticalFov;
use game_rendering::{Preset, Quality, display};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const SIZES: [u32; 4] = [80, 100, 125, 150];
/// Percent of the shipped mouse speed.
const SPEEDS: [u32; 6] = [50, 75, 100, 125, 150, 200];
/// Vertical field of view in degrees.
const FIELDS: [u32; 5] = [50, 60, 70, 80, 90];
/// The smallest space, in interface pixels, that every screen fits into.
const SPACE: Vec2 = Vec2::new(960., 640.);

/// The choice after this one, and the first after the last.
fn next<T: Copy + PartialEq>(choices: &[T], now: T) -> T {
    let index = choices.iter().position(|&choice| choice == now);
    choices[index.map_or(0, |i| (i + 1) % choices.len())]
}

fn known<T: PartialEq + std::fmt::Debug>(choices: &[T], value: T) -> Result<(), String> {
    match choices.contains(&value) {
        true => Ok(()),
        false => Err(format!("{value:?} is not one of {choices:?}")),
    }
}

/// Only what differs from the shipped keys, so that later changes to those still arrive.
type Keys = BTreeMap<Control, Vec<KeyCode>>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Interface {
    /// In percent.
    size: u32,
}

/// How the picture is made.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Graphics {
    /// None when `config/window.ron` holds values of its own.
    preset: Option<Preset>,
    fullscreen: bool,
    vsync: bool,
}

impl Graphics {
    fn load(folder: &Path) -> Option<Self> {
        let loaded = preferences::load(&folder.join("graphics.ron"), |_| Ok(()));
        loaded.unwrap_or_else(|error| {
            warn!("Ignoring the graphics settings: {error}");
            None
        })
    }

    /// What the window has to change to.
    fn requests(self) -> [[&'static str; 2]; 2] {
        [
            [
                "mode",
                if self.fullscreen {
                    "fullscreen"
                } else {
                    "windowed"
                },
            ],
            ["vsync", if self.vsync { "on" } else { "off" }],
        ]
    }
}

/// Open the window the way the player left it.
pub(crate) fn prefer(folder: &Path, window: &mut display::Settings) {
    if let Some(graphics) = Graphics::load(folder) {
        for request in graphics.requests() {
            window.adjust(&request).expect("fixed words");
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Camera {
    /// In percent.
    speed: u32,
    /// In degrees.
    field: u32,
}

#[derive(Resource)]
pub(crate) struct Settings {
    /// None when nothing may be written, as in most tests.
    folder: Option<PathBuf>,
    shipped: Bindings,
    size: u32,
    graphics: Graphics,
    camera: Camera,
    /// The picture or the camera still has to follow.
    pending: bool,
    /// The control that gets the next key.
    pub(super) waiting: Option<Control>,
}

/// What one line of a screen does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Line {
    Graphics,
    Fullscreen,
    Vsync,
    Size,
    Speed,
    Field,
    Keys,
    Key(Control),
    Reset,
    Back,
}

const LINES: [Line; 8] = [
    Line::Graphics,
    Line::Fullscreen,
    Line::Vsync,
    Line::Size,
    Line::Speed,
    Line::Field,
    Line::Keys,
    Line::Back,
];

impl Line {
    /// The most lines that one screen has.
    pub(super) const COUNT: usize = Control::ALL.len() + 2;

    pub(super) fn count(screen: Screen) -> usize {
        if screen == Screen::Keys {
            Self::COUNT
        } else {
            LINES.len()
        }
    }

    pub(super) fn at(screen: Screen, index: usize) -> Self {
        if screen != Screen::Keys {
            return LINES[index];
        }
        match Control::ALL.get(index) {
            Some(&control) => Self::Key(control),
            None if index == Control::ALL.len() => Self::Reset,
            None => Self::Back,
        }
    }
}

impl Settings {
    /// Take what the game ships with and put this player's own choices on top.
    pub(super) fn open(folder: Option<&Path>, world: &mut World) -> Self {
        let preset = world.get_resource::<Quality>().map(Preset::of);
        let window = world.get_resource::<display::Settings>();
        let field = world.get_resource::<VerticalFov>();
        let mut settings = Self {
            folder: folder.map(Path::to_owned),
            shipped: world.resource::<Bindings>().clone(),
            size: 100,
            graphics: Graphics {
                preset: preset.unwrap_or(Some(Preset::High)),
                fullscreen: window.is_some_and(display::Settings::fullscreen),
                vsync: window.is_none_or(display::Settings::vsync),
            },
            camera: Camera {
                speed: 100,
                field: field.map_or(60, |field| field.0.to_degrees().round() as u32),
            },
            pending: false,
            waiting: None,
        };
        let mut bindings = world.resource_mut::<Bindings>();
        let Some(folder) = folder else {
            return settings;
        };
        if let Some(graphics) = Graphics::load(folder) {
            settings.graphics = graphics;
            settings.pending = true;
        }
        let valid = |camera: &Camera| {
            known(&SPEEDS, camera.speed).and_then(|()| known(&FIELDS, camera.field))
        };
        match preferences::load(&folder.join("camera.ron"), valid) {
            Ok(Some(camera)) => {
                settings.camera = camera;
                settings.pending = true;
            }
            Ok(None) => {}
            Err(error) => warn!("Ignoring the camera settings: {error}"),
        }
        let valid = |interface: &Interface| known(&SIZES, interface.size);
        match preferences::load(&folder.join("interface.ron"), valid) {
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

    fn write_picture(&mut self) -> Result<(), String> {
        self.pending = true;
        self.write("graphics.ron", &self.graphics)
    }

    fn write_camera(&mut self) -> Result<(), String> {
        self.pending = true;
        self.write("camera.ron", &self.camera)
    }

    fn write_keys(&self, bindings: &Bindings) -> Result<(), String> {
        self.write("controls.ron", &bindings.changes(&self.shipped))
    }

    /// Carry out a line. Gives the message to show, or nothing for a line that leaves the screen.
    pub(super) fn choose(&mut self, line: Line, bindings: &mut Bindings) -> Option<String> {
        let result = match line {
            Line::Back | Line::Keys => return None,
            Line::Graphics => {
                let preset = self.graphics.preset;
                self.graphics.preset = Some(preset.map_or(Preset::High, |p| next(&Preset::ALL, p)));
                self.write_picture()
            }
            Line::Fullscreen => {
                self.graphics.fullscreen ^= true;
                self.write_picture()
            }
            Line::Vsync => {
                self.graphics.vsync ^= true;
                self.write_picture()
            }
            Line::Speed => {
                self.camera.speed = next(&SPEEDS, self.camera.speed);
                self.write_camera()
            }
            Line::Field => {
                self.camera.field = next(&FIELDS, self.camera.field);
                self.write_camera()
            }
            Line::Size => {
                self.size = next(&SIZES, self.size);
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
        let switch = |on| if on { "On" } else { "Off" };
        match line {
            Line::Graphics => {
                let name = self.graphics.preset.map_or("Custom", Preset::name);
                format!("Graphics:  {name}")
            }
            Line::Fullscreen => format!("Fullscreen:  {}", switch(self.graphics.fullscreen)),
            Line::Vsync => format!("VSync:  {}", switch(self.graphics.vsync)),
            Line::Speed => format!("Mouse speed:  {} %", self.camera.speed),
            Line::Field => format!("Field of view:  {} degrees", self.camera.field),
            Line::Keys => "Keys".into(),
            Line::Size => {
                let shown = (shown * 100.).round() as u32;
                let limit = if shown == self.size {
                    String::new()
                } else {
                    format!("  ({shown} % here)")
                };
                format!("Interface:  {} %{limit}", self.size)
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

pub(super) fn is_pending(settings: Res<Settings>) -> bool {
    settings.pending
}

/// Bring the picture and the camera up to date. Parts that are missing, as in tests without a
/// window, stay out of it.
pub(super) fn apply(world: &mut World) {
    let mut settings = world.resource_mut::<Settings>();
    settings.pending = false;
    let (graphics, camera) = (settings.graphics, settings.camera);
    if let Some(preset) = graphics.preset
        && let Some(mut quality) = world.get_resource_mut::<Quality>()
        && Preset::of(&quality) != Some(preset)
    {
        preset.apply(&mut quality);
    }
    if let Some(now) = world.get_resource::<display::Settings>() {
        let changed = [
            now.fullscreen() != graphics.fullscreen,
            now.vsync() != graphics.vsync,
        ];
        for (request, _) in graphics.requests().iter().zip(changed).filter(|(_, c)| *c) {
            if let Err(error) = display::Settings::change(world, request) {
                warn!("The window did not change: {error}");
            }
        }
    }
    world.insert_resource(LookSpeed(camera.speed as f32 / 100.));
    world.insert_resource(VerticalFov((camera.field as f32).to_radians()));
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

    fn open(dir: &Path) -> (Settings, World) {
        let mut world = World::new();
        world.init_resource::<Bindings>();
        world.init_resource::<Quality>();
        (Settings::open(Some(dir), &mut world), world)
    }

    #[test]
    fn keys_and_size_survive_a_restart_and_reset_brings_the_shipped_ones_back() {
        let dir = folder("keys");
        let (mut settings, world) = open(&dir);
        let mut keys = world.resource::<Bindings>().clone();
        assert!(!dir.exists(), "nothing is written before a change");
        let ride = Line::Key(Control::Ride);
        assert!(settings.choose(ride, &mut keys).unwrap().contains("Press"));
        assert_eq!(settings.press(KeyCode::KeyT, &mut keys), "");
        settings.choose(Line::Size, &mut keys);
        assert_eq!(settings.size, 125);
        assert!(settings.label(ride, &keys, 1.25).ends_with(" T"));

        let (mut settings, world) = open(&dir);
        let mut again = world.resource::<Bindings>().clone();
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
        let (_, world) = open(&dir);
        assert_eq!(
            world.resource::<Bindings>().keys(Control::Ride),
            [KeyCode::KeyE]
        );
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
            ("camera.ron", "(speed: 100, field: 170)"),
            ("camera.ron", "(speed: 0, field: 60)"),
            (
                "graphics.ron",
                "(preset: Some(Best), fullscreen: false, vsync: true)",
            ),
        ] {
            let dir = folder("bad");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(name), text).unwrap();
            let (settings, world) = open(&dir);
            assert_eq!(settings.size, 100);
            assert!(!settings.pending, "{text}");
            assert_eq!((settings.camera.speed, settings.camera.field), (100, 60));
            assert_eq!(
                world.resource::<Bindings>().keys(Control::Ride),
                [KeyCode::KeyE],
                "{text}"
            );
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
        let lines = |screen| -> Vec<_> {
            (0..Line::count(screen))
                .map(|index| Line::at(screen, index))
                .collect()
        };
        let all = [lines(Screen::Settings), lines(Screen::Keys)].concat();
        for control in Control::ALL {
            let found = all.iter().filter(|line| **line == Line::Key(control));
            assert_eq!(found.count(), 1);
        }
        for screen in [Screen::Settings, Screen::Keys] {
            assert_eq!(lines(screen).last(), Some(&Line::Back));
        }
        assert!(lines(Screen::Keys).contains(&Line::Reset));
    }

    #[test]
    fn graphics_and_camera_reach_the_game_and_survive_a_restart() {
        let dir = folder("picture");
        let (mut settings, mut world) = open(&dir);
        let mut keys = Bindings::default();
        let mut choose = |settings: &mut Settings, line, times| {
            for _ in 0..times {
                assert_eq!(settings.choose(line, &mut keys).as_deref(), Some(""));
            }
        };
        // High, Ultra, Low.
        choose(&mut settings, Line::Graphics, 2);
        choose(&mut settings, Line::Fullscreen, 1);
        choose(&mut settings, Line::Vsync, 1);
        choose(&mut settings, Line::Speed, 2);
        choose(&mut settings, Line::Field, 2);
        for (line, text) in [
            (Line::Graphics, "Graphics:  Low"),
            (Line::Fullscreen, "Fullscreen:  On"),
            (Line::Vsync, "VSync:  Off"),
            (Line::Speed, "Mouse speed:  150 %"),
            (Line::Field, "Field of view:  80 degrees"),
        ] {
            assert_eq!(settings.label(line, &Bindings::default(), 1.), text);
        }
        assert!(settings.pending);
        world.insert_resource(settings);
        apply(&mut world);
        let check = |world: &World| {
            assert!(!world.resource::<Settings>().pending);
            let quality = world.resource::<Quality>();
            assert_eq!(Preset::of(quality), Some(Preset::Low));
            assert_eq!(world.resource::<LookSpeed>().0, 1.5);
            assert_eq!(world.resource::<VerticalFov>().0, 80_f32.to_radians());
        };
        check(&world);

        let (again, mut world) = open(&dir);
        world.insert_resource(again);
        apply(&mut world);
        check(&world);
        // The window opens that way, instead of changing afterwards.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/window.ron");
        let mut window = display::Settings::load(root).unwrap();
        assert!(!window.fullscreen() && window.vsync());
        prefer(&dir, &mut window);
        assert!(window.fullscreen() && !window.vsync());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_shipped_files_offer_what_the_screen_shows() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/window.ron");
        let window = display::Settings::load(root).unwrap();
        let quality = window.graphics.quality().unwrap();
        assert_eq!(Preset::of(&quality), Some(Preset::High));
        let mut app = App::new();
        let camera = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/camera.ron");
        app.add_plugins(game_camera::OrbitPlugin::load(camera).unwrap());
        let field = app.world().resource::<VerticalFov>().0.to_degrees();
        assert!(FIELDS.contains(&(field.round() as u32)));
    }
}
