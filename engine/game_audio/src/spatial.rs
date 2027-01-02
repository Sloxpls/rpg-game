//! Sounds with a place in the world. They come from the left or the right and fade with distance.
use bevy::{
    audio::{AudioSinkPlayback, SpatialAudioSink, SpatialScale, Volume},
    prelude::*,
};

/// Positions are shrunk this much before Bevy's backend sees them. It then only chooses between
/// left and right, and `Emitter::gain` alone decides how loud a distance is.
const SHRINK: f32 = 1e-5;
const EARS: f32 = 0.2;

/// A sound that is heard from where its entity is. Spawn it with an `AudioPlayer` and
/// `Emitter::playback`.
#[derive(Component, Clone, Copy, Debug)]
#[require(Transform)]
pub struct Emitter {
    /// Linear volume up close.
    pub volume: f32,
    /// Full volume up to this many metres.
    pub near: f32,
    /// Silent from this many metres on.
    pub far: f32,
}

impl Emitter {
    /// Turns settings for an ordinary sound into settings for one with a place.
    pub fn playback(settings: PlaybackSettings) -> PlaybackSettings {
        PlaybackSettings {
            spatial: true,
            spatial_scale: Some(SpatialScale::new(SHRINK)),
            volume: Volume::SILENT,
            ..settings
        }
    }

    /// Half as loud at twice the distance, as outdoors, and down to nothing at `far`.
    pub fn gain(&self, distance: f32) -> f32 {
        let near = self.near.max(0.01);
        let fade = (distance - near) / (self.far - near).max(0.01);
        near / distance.max(near) * (1. - fade.clamp(0., 1.))
    }
}

/// Put this on the camera or whoever listens. There can be one.
///
/// The ears are swapped on purpose. The backend plays a sound louder in the ear that is farther
/// away, and only its own fading with distance, which `SHRINK` turns off, hides that.
pub fn ears() -> SpatialListener {
    SpatialListener {
        left_ear_offset: Vec3::X * EARS / 2.,
        right_ear_offset: Vec3::NEG_X * EARS / 2.,
    }
}

fn fade(
    listener: Query<&GlobalTransform, With<SpatialListener>>,
    mut sounds: Query<(&Emitter, &GlobalTransform, &mut SpatialAudioSink)>,
) {
    let Some(ears) = listener.iter().next() else {
        return;
    };
    for (emitter, place, mut sink) in &mut sounds {
        let gain = emitter.gain(ears.translation().distance(place.translation()));
        sink.set_volume(Volume::Linear(emitter.volume.clamp(0., 1.) * gain));
        // Nothing to compute for a sound that nobody hears.
        if gain > 0. {
            sink.play();
        } else {
            sink.pause();
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, fade.after(TransformSystems::Propagate));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::source::{SineWave, Source, Spatial};

    /// Loudness left and right, as the backend plays it.
    fn heard(listener: Transform, sound: Vec3) -> [f32; 2] {
        let ears = ears();
        let place = |at: Vec3| (at * SHRINK).to_array();
        let samples = Spatial::new(
            SineWave::new(440.),
            place(sound),
            place(listener.transform_point(ears.left_ear_offset)),
            place(listener.transform_point(ears.right_ear_offset)),
        );
        assert_eq!(samples.channels().get(), 2);
        let mut peak = [0_f32; 2];
        for (i, sample) in samples.take(8_000).enumerate() {
            peak[i % 2] = peak[i % 2].max(sample.abs());
        }
        peak
    }

    #[test]
    fn a_sound_is_louder_on_its_own_side_at_every_distance() {
        for home in [Vec3::ZERO, Vec3::new(3_000., 50., -2_000.)] {
            for distance in [3., 40., 200.] {
                let listener = Transform::from_translation(home);
                let [left, right] = heard(listener, home + Vec3::X * distance);
                assert!(right > left * 1.5, "{distance}: {left} {right}");
                let [left, right] = heard(listener, home - Vec3::X * distance);
                assert!(left > right * 1.5, "{distance}: {left} {right}");
                let [left, right] = heard(listener, home - Vec3::Z * distance);
                assert!((left - right).abs() < 0.05, "{distance}: {left} {right}");
                // Turned around, right is left.
                let back = listener.with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
                let [left, right] = heard(back, home + Vec3::X * distance);
                assert!(left > right * 1.5, "{distance}: {left} {right}");
            }
        }
    }

    #[test]
    fn sounds_fade_evenly_and_end_at_the_far_distance() {
        let sound = Emitter {
            volume: 1.,
            near: 5.,
            far: 200.,
        };
        assert_eq!((sound.gain(0.), sound.gain(5.)), (1., 1.));
        assert!((0.4..0.5).contains(&sound.gain(10.)));
        assert_eq!((sound.gain(200.), sound.gain(1e6)), (0., 0.));
        let steps: Vec<_> = (0..250).map(|d| sound.gain(d as f32)).collect();
        assert!(steps.windows(2).all(|pair| pair[1] <= pair[0]));
        assert!(steps.windows(2).all(|pair| pair[0] - pair[1] < 0.2));
    }
}
