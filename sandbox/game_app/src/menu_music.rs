use bevy::{
    audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackMode, PlaybackSettings, Volume},
    prelude::*,
};
use game_app::{AudioSettings, Sound};
use game_world::Phase;

const FADE_IN: f32 = 2.0;
const FADE_OUT: f32 = 1.5;

pub struct MenuMusicPlugin;

#[derive(Component)]
struct MenuMusic {
    gain: f32,
}

impl Plugin for MenuMusicPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Phase::Menu), start_music)
            .add_systems(Update, update_music);
    }
}

fn start_music(
    mut commands: Commands,
    assets: Res<AssetServer>,
    existing: Query<Entity, With<MenuMusic>>,
) {
    if !existing.is_empty() {
        return;
    }

    commands.spawn((
        AudioPlayer::new(Sound::MenuTheme.load(&assets)),
        PlaybackSettings {
            mode: PlaybackMode::Loop,
            volume: Volume::Linear(0.0),
            ..default()
        },
        MenuMusic { gain: 0.0 },
    ));
}

fn update_music(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<AudioSettings>,
    phase: Res<State<Phase>>,
    mut players: Query<(Entity, &mut MenuMusic, Option<&mut AudioSink>)>,
) {
    let in_menu = *phase.get() == Phase::Menu;
    let dt = time.delta_secs();

    for (entity, mut music, sink) in &mut players {
        if in_menu {
            if sink.is_some() {
                music.gain = (music.gain + dt / FADE_IN).min(1.0);
            }
        } else {
            music.gain = (music.gain - dt / FADE_OUT).max(0.0);
        }

        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(
                settings.master * settings.music * music.gain,
            ));
        }

        if !in_menu && music.gain <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
