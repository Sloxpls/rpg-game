use bevy::{
    prelude::*,
    text::FontSize,
    ui::{FocusPolicy, RelativeCursorPosition},
};
use game_app::AudioSettings;
use game_world::Phase;
use std::path::PathBuf;

const LOCAL_AUDIO: &str = "preferences/audio.ron";
/// Where older versions kept it, between the saved worlds. Read until there is a new one.
const OLD_AUDIO: &str = "saves/audio.ron";

/// The tracked defaults, unless this computer has its own untracked copy of them.
fn shared_gains(folder: &str) -> String {
    let own = format!("{folder}/audio.ron");
    if std::path::Path::new(&own).exists() {
        own
    } else {
        format!("{folder}/audio.default.ron")
    }
}

pub(super) fn load_settings() -> Result<AudioSettings, String> {
    let mut settings = AudioSettings::load(&shared_gains("config"))?;
    apply_volumes(&mut settings, newest(LOCAL_AUDIO, OLD_AUDIO));
    Ok(settings)
}

fn newest<'a>(path: &'a str, old: &'a str) -> &'a str {
    let missing = |path: &str| !std::path::Path::new(path).exists();
    if missing(path) && !missing(old) {
        old
    } else {
        path
    }
}

fn apply_volumes(settings: &mut AudioSettings, path: &str) {
    match AudioSettings::load_own(path.as_ref()) {
        Ok(Some(own)) => {
            settings.master = own.master;
            settings.music = own.music;
        }
        Ok(None) => {}
        Err(error) => warn!("Ignoring volume settings in {path}: {error}"),
    }
}

pub(super) struct AudioControlsPlugin;
impl Plugin for AudioControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioSettings>()
            .init_resource::<VolumeControl>()
            .init_resource::<MusicDrag>()
            .add_systems(OnEnter(Phase::Menu), open)
            .add_systems(
                Update,
                (adjust, adjust_music).chain().run_if(in_state(Phase::Menu)),
            )
            .add_systems(OnExit(Phase::Menu), (save, reset_music_drag));
    }
}
#[derive(Resource)]
struct VolumeControl {
    dragging: bool,
    dirty: bool,
    error: bool,
    path: PathBuf,
}
impl Default for VolumeControl {
    fn default() -> Self {
        Self {
            dragging: false,
            dirty: false,
            error: false,
            path: LOCAL_AUDIO.into(),
        }
    }
}
#[derive(Component)]
struct VolumeTrack;
#[derive(Component)]
struct VolumeFill;
#[derive(Component)]
struct VolumeLabel;

#[derive(Component)]
struct MusicTrack;

#[derive(Component)]
struct MusicFill;

#[derive(Component)]
struct MusicLabel;

#[derive(Resource, Default)]
struct MusicDrag(bool);
fn open(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(Phase::Menu),
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                right: px(24),
                bottom: px(24),
                width: px(280),
                max_width: percent(90),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                VolumeLabel,
                Text::new("Master volume"),
                TextFont {
                    font_size: FontSize::Px(18.),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
            root.spawn((
                VolumeTrack,
                RelativeCursorPosition::default(),
                Node {
                    width: percent(100),
                    height: px(32),
                    padding: UiRect::all(px(4)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.10, 0.19, 0.29)),
            ))
            .with_children(|track| {
                track.spawn((
                    VolumeFill,
                    FocusPolicy::Pass,
                    Node {
                        width: percent(80),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.55, 0.87, 1.)),
                ));
            });
            root.spawn((
                MusicLabel,
                Text::new("Music volume"),
                TextFont {
                    font_size: FontSize::Px(18.),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));

            root.spawn((
                MusicTrack,
                RelativeCursorPosition::default(),
                Node {
                    width: percent(100),
                    height: px(32),
                    padding: UiRect::all(px(4)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.10, 0.19, 0.29)),
            ))
            .with_children(|track| {
                track.spawn((
                    MusicFill,
                    FocusPolicy::Pass,
                    Node {
                        width: percent(35),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.55, 0.87, 1.)),
                ));
            });

            root.spawn((
                Text::new("Drag, or hover + Left / Right"),
                TextFont {
                    font_size: FontSize::Px(12.),
                    ..default()
                },
                TextColor(Color::srgb(0.55, 0.87, 1.)),
            ));
        });
}
fn persist(control: &mut VolumeControl, settings: &AudioSettings) {
    if control.dirty {
        match settings.save(&control.path) {
            Ok(()) => {
                control.dirty = false;
                control.error = false;
            }
            Err(error) => {
                control.error = true;
                warn!("Could not save audio settings: {error}");
            }
        }
    }
}
fn save(mut control: ResMut<VolumeControl>, settings: Res<AudioSettings>) {
    persist(&mut control, &settings);
    control.dragging = false;
}
#[allow(clippy::too_many_arguments)]
fn adjust(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<AudioSettings>,
    mut control: ResMut<VolumeControl>,
    tracks: Query<&RelativeCursorPosition, With<VolumeTrack>>,
    mut fills: Query<&mut Node, With<VolumeFill>>,
    mut labels: Query<&mut Text, With<VolumeLabel>>,
) {
    for cursor in &tracks {
        if cursor.cursor_over() && mouse.just_pressed(MouseButton::Left) {
            control.dragging = true;
        }
        let mut value = settings.master;
        if control.dragging
            && mouse.pressed(MouseButton::Left)
            && let Some(position) = cursor.normalized
        {
            value = (position.x + 0.5).clamp(0.0, 1.0);
        }
        let keyboard = cursor.cursor_over()
            && (keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowRight));
        if keyboard {
            value = (value
                + if keys.just_pressed(KeyCode::ArrowRight) {
                    0.05
                } else {
                    -0.05
                })
            .clamp(0.0, 1.0);
        }
        if value.is_finite() && value != settings.master {
            settings.master = value;
            control.dirty = true;
        }
        if (control.dragging && !mouse.pressed(MouseButton::Left)) || keyboard {
            control.dragging = false;
            persist(&mut control, &settings);
        }
    }
    for mut fill in &mut fills {
        fill.width = percent(settings.master * 100.);
    }
    for mut label in &mut labels {
        label.0 = format!(
            "Master volume  {:.0}%{}",
            settings.master * 100.,
            if control.error { " - Save failed" } else { "" }
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracked_defaults_load_without_a_private_copy() {
        assert!(AudioSettings::load("../../config/audio.default.ron").is_ok());
        let folder = std::env::temp_dir().join(format!("shared-gains-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let name = folder.to_str().unwrap();
        assert!(shared_gains(name).ends_with("audio.default.ron"));
        std::fs::write(folder.join("audio.ron"), "()").unwrap();
        assert!(shared_gains(name).ends_with("/audio.ron"));
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn local_volume_preserves_shared_engine_gains() {
        let folder = std::env::temp_dir().join(format!("volume-override-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("audio.ron");
        let mut settings = AudioSettings::default();
        let local = AudioSettings {
            master: 0.1,
            music: 0.2,
            idle: 0.9,
            ..default()
        };
        local.save(&path).unwrap();
        apply_volumes(&mut settings, path.to_str().unwrap());
        assert_eq!((settings.master, settings.music), (0.1, 0.2));
        // A damaged copy falls back to the one before it, and then to the shared volumes.
        let newer = AudioSettings {
            master: 0.5,
            ..local.clone()
        };
        newer.save(&path).unwrap();
        for expected in [0.1, 0.8] {
            std::fs::write(&path, "(master: 7.)").unwrap();
            let mut settings = AudioSettings::default();
            apply_volumes(&mut settings, path.to_str().unwrap());
            assert_eq!(settings.master, expected);
            std::fs::write(folder.join("audio.ron.bak"), "(").unwrap();
        }
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(settings.idle, AudioSettings::default().idle);
        assert_eq!(
            VolumeControl::default().path,
            std::path::Path::new(game_app::preferences::FOLDER).join("audio.ron")
        );
    }
    #[test]
    fn volumes_of_older_versions_count_until_the_first_change() {
        let folder = std::env::temp_dir().join(format!("old-volumes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let [new, old] = ["new.ron", "old.ron"].map(|name| folder.join(name));
        let (new, old) = (new.to_str().unwrap(), old.to_str().unwrap());
        assert_eq!(newest(new, old), new);
        AudioSettings::default().save(old.as_ref()).unwrap();
        assert_eq!(newest(new, old), old);
        AudioSettings::default().save(new.as_ref()).unwrap();
        assert_eq!(newest(new, old), new);
        assert!(std::path::Path::new(old).exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn slider_drags_clamps_and_persists_all_gains() {
        let path =
            std::env::temp_dir().join(format!("rpg-audio-slider-{}.ron", std::process::id()));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<AudioSettings>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(VolumeControl {
                path: path.clone(),
                ..default()
            })
            .add_systems(Update, adjust);
        let track = app
            .world_mut()
            .spawn((
                VolumeTrack,
                RelativeCursorPosition {
                    cursor_over: true,
                    normalized: Some(Vec2::new(-0.25, 0.)),
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<AudioSettings>().master, 0.25);
        app.world_mut()
            .get_mut::<RelativeCursorPosition>(track)
            .unwrap()
            .normalized = Some(Vec2::new(0.8, 0.));
        app.update();
        assert_eq!(app.world().resource::<AudioSettings>().master, 1.);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.update();
        let saved = AudioSettings::load(path.to_str().unwrap()).unwrap();
        assert_eq!(saved.master, 1.);
        assert_eq!(saved.idle, AudioSettings::default().idle);
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires desktop GPU"]
fn volume_slider_window() {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = crate::build_app(false).unwrap();
    let path = PathBuf::from("target/volume-slider-test.ron");
    app.world_mut().resource_mut::<VolumeControl>().path = path.clone();
    app.add_systems(
        PreUpdate,
        (|mut frame: Local<u32>,
          mut window: Single<&mut Window>,
          track: Query<&UiGlobalTransform, With<VolumeTrack>>,
          mut mouse: ResMut<ButtonInput<MouseButton>>,
          settings: Res<AudioSettings>,
          mut commands: Commands,
          mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            match *frame {
                30 => {
                    let transform = track.single().unwrap();
                    window
                        .bypass_change_detection()
                        .set_physical_cursor_position(Some(transform.translation.as_dvec2()));
                    mouse.press(MouseButton::Left);
                }
                32 => {
                    mouse.release(MouseButton::Left);
                }
                45 => {
                    assert!((settings.master - 0.5).abs() < 0.01);
                    assert!(
                        (AudioSettings::load("target/volume-slider-test.ron")
                            .unwrap()
                            .master
                            - 0.5)
                            .abs()
                            < 0.01
                    );
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk("target/volume-slider.png"));
                }
                65 => {
                    exit.write(AppExit::Success);
                }
                _ => {}
            }
        })
        .after(bevy::input::InputSystems)
        .before(bevy::ui::UiSystems::Focus),
    );
    app.run();
    std::fs::remove_file(path).unwrap();
}

#[allow(clippy::too_many_arguments)]
fn adjust_music(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<AudioSettings>,
    mut control: ResMut<VolumeControl>,
    mut drag: ResMut<MusicDrag>,
    tracks: Query<&RelativeCursorPosition, With<MusicTrack>>,
    mut fills: Query<&mut Node, With<MusicFill>>,
    mut labels: Query<&mut Text, With<MusicLabel>>,
) {
    for cursor in &tracks {
        if cursor.cursor_over() && mouse.just_pressed(MouseButton::Left) {
            drag.0 = true;
        }

        let mut value = settings.music;

        if drag.0
            && mouse.pressed(MouseButton::Left)
            && let Some(position) = cursor.normalized
        {
            value = (position.x + 0.5).clamp(0.0, 1.0);
        }

        let keyboard = cursor.cursor_over()
            && (keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowRight));

        if keyboard {
            value = (value
                + if keys.just_pressed(KeyCode::ArrowRight) {
                    0.05
                } else {
                    -0.05
                })
            .clamp(0.0, 1.0);
        }

        if value.is_finite() && value != settings.music {
            settings.music = value;
            control.dirty = true;
        }

        if (drag.0 && !mouse.pressed(MouseButton::Left)) || keyboard {
            drag.0 = false;
            persist(&mut control, &settings);
        }
    }

    for mut fill in &mut fills {
        fill.width = percent(settings.music * 100.);
    }

    for mut label in &mut labels {
        label.0 = format!(
            "Music volume  {:.0}%{}",
            settings.music * 100.,
            if control.error { " - Save failed" } else { "" }
        );
    }
}

fn reset_music_drag(mut drag: ResMut<MusicDrag>) {
    drag.0 = false;
}
