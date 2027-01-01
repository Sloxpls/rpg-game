use bevy::{
    audio::{AudioSink, AudioSinkPlayback, Volume},
    prelude::*,
};

use crate::{AudioMixer, update_mixer};

/// Identifies an audio source connected to a mixer channel.
#[derive(Component)]
pub struct AudioSource {
    pub channel: String,
}

/// Marks an audio source as managed by the audio engine.
#[derive(Component)]
pub struct ManagedAudio;

/// A retained one-shot whose sink is observed until it actually drains.
#[derive(Component)]
pub struct TrackedOneShot;

#[derive(Component)]
pub struct PlaybackFinished;

type PendingOneShot = (With<TrackedOneShot>, Without<PlaybackFinished>);

pub fn report_finished(
    mut commands: Commands,
    sources: Query<(Entity, &AudioSink), PendingOneShot>,
) {
    for (entity, sink) in &sources {
        if sink.empty() {
            commands.entity(entity).insert(PlaybackFinished);
        }
    }
}

pub fn play_tracked_once(
    commands: &mut Commands,
    handle: Handle<bevy::audio::AudioSource>,
    volume: f32,
) -> Entity {
    commands
        .spawn((
            AudioPlayer::new(handle),
            PlaybackSettings {
                volume: Volume::Linear(volume.clamp(0.0, 1.0)),
                ..PlaybackSettings::ONCE
            },
            ManagedAudio,
            TrackedOneShot,
        ))
        .id()
}

pub fn play_loop_handle(
    commands: &mut Commands,
    handle: Handle<bevy::audio::AudioSource>,
    channel: impl Into<String>,
) -> Entity {
    commands
        .spawn((
            AudioPlayer::new(handle),
            PlaybackSettings {
                volume: Volume::SILENT,
                ..PlaybackSettings::LOOP
            },
            AudioSource {
                channel: channel.into(),
            },
            ManagedAudio,
        ))
        .id()
}

/// Spawn a looping audio source.
/// Starts silently until the mixer sets its volume.
pub fn play_loop(
    commands: &mut Commands,
    assets: &AssetServer,
    path: impl Into<String>,
    channel: impl Into<String>,
) -> Entity {
    let path: String = path.into();

    play_loop_handle(commands, assets.load(path), channel)
}

/// Play a sound once and despawn it when playback finishes.
pub fn play_once(
    commands: &mut Commands,
    assets: &AssetServer,
    path: impl Into<String>,
    volume: f32,
) -> Entity {
    let path: String = path.into();

    commands
        .spawn((
            AudioPlayer::new(assets.load(path)),
            PlaybackSettings {
                volume: Volume::Linear(volume.clamp(0.0, 1.0)),
                ..PlaybackSettings::DESPAWN
            },
            ManagedAudio,
        ))
        .id()
}

/// Apply channel volume and pitch to active audio sources.
pub fn sync_audio(
    mixer: Res<AudioMixer>,
    mut sources: Query<(&AudioSource, &mut PlaybackSettings, Option<&mut AudioSink>)>,
) {
    for (source, mut settings, sink) in &mut sources {
        let (volume, pitch) = mixer
            .get(&source.channel)
            .map_or((Volume::SILENT, 1.0), |channel| {
                (Volume::Linear(channel.volume), channel.pitch)
            });
        // Initialize queued voices too, before Bevy creates their sinks in PostUpdate.
        settings.volume = volume;
        settings.speed = pitch;
        if let Some(mut sink) = sink {
            sink.set_volume(volume);
            sink.set_speed(pitch);
        }
    }
}

/// Generic audio engine plugin.
pub struct AudioEnginePlugin;

impl Plugin for AudioEnginePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::AudioMixerPlugin)
            .add_systems(Update, report_finished)
            .add_systems(Update, sync_audio.after(update_mixer));
    }
}

#[cfg(test)]
mod tests {
    use bevy::audio::{Decodable, Source};

    #[test]
    fn pcm_backend_repeats_without_padding_or_missing_samples() {
        // A small stereo PCM fixture with non-zero samples at both boundaries.
        let samples: Vec<i16> = (0..4096).map(|i| (i % 997 + 1) as i16).collect();
        let data_len = (samples.len() * 2) as u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&48000u32.to_le_bytes());
        bytes.extend_from_slice(&192000u32.to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let asset = bevy::audio::AudioSource {
            bytes: bytes.into(),
        };
        let decoded: Vec<_> = asset.decoder().collect();
        assert_eq!(decoded.len(), 4096);
        let repeated: Vec<_> = asset
            .decoder()
            .repeat_infinite()
            .take(decoded.len() * 8)
            .collect();
        for cycle in repeated.chunks_exact(decoded.len()) {
            assert_eq!(cycle, decoded);
        }
    }
}
