use bevy::prelude::*;
use std::collections::HashMap;

/// A single independently controlled audio bus.
#[derive(Clone, Debug)]
pub struct AudioChannel {
    pub volume: f32,
    pub target_volume: f32,
    pub pitch: f32,
    pub target_pitch: f32,
    pub smoothing: f32,
}

impl Default for AudioChannel {
    fn default() -> Self {
        Self {
            volume: 0.0,
            target_volume: 0.0,
            pitch: 1.0,
            target_pitch: 1.0,
            smoothing: 0.15,
        }
    }
}

/// Central mixer controlling named audio channels.
#[derive(Resource, Default)]
pub struct AudioMixer {
    channels: HashMap<String, AudioChannel>,
}

impl AudioMixer {
    pub fn set_immediate(&mut self, name: &str, volume: f32, pitch: f32) {
        self.set(name, volume, pitch);

        if let Some(channel) = self.channels.get_mut(name) {
            channel.volume = channel.target_volume;
            channel.pitch = channel.target_pitch;
        }
    }
    /// Set target volume and pitch for a channel.
    pub fn set(&mut self, name: impl Into<String>, volume: f32, pitch: f32) {
        let channel = self.channels.entry(name.into()).or_default();

        channel.target_volume = volume.clamp(0.0, 1.0);
        channel.target_pitch = pitch.clamp(0.25, 4.0);
    }

    /// Set the smoothing time in seconds.
    pub fn set_smoothing(&mut self, name: &str, seconds: f32) {
        if let Some(channel) = self.channels.get_mut(name) {
            channel.smoothing = seconds.max(0.001);
        }
    }

    /// Read the current channel state.
    pub fn get(&self, name: &str) -> Option<&AudioChannel> {
        self.channels.get(name)
    }

    /// Iterate over all channels.
    pub fn channels(&self) -> impl Iterator<Item = (&str, &AudioChannel)> {
        self.channels
            .iter()
            .map(|(name, channel)| (name.as_str(), channel))
    }
}

/// Smoothly interpolate channel values toward their targets.
pub fn update_mixer(time: Res<Time>, mut mixer: ResMut<AudioMixer>) {
    let dt = time.delta_secs().min(0.1);

    for channel in mixer.channels.values_mut() {
        let blend = 1.0 - (-dt / channel.smoothing).exp();

        channel.volume += (channel.target_volume - channel.volume) * blend;

        channel.pitch += (channel.target_pitch - channel.pitch) * blend;
    }
}

/// Plugin for the generic audio mixer.
pub struct AudioMixerPlugin;

impl Plugin for AudioMixerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioMixer>()
            .add_systems(Update, update_mixer);
    }
}
