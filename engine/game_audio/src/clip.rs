//! Short sounds that a game describes in code instead of a file.
use bevy::audio::AudioSource;

const RATE: u32 = 48_000;

/// A mono sound of this length. `wave` gives the level from -1 to 1 at a time in seconds. For a
/// loop without a click, let it end where it starts.
pub fn clip(seconds: f32, wave: impl Fn(f32) -> f32) -> AudioSource {
    let count = (seconds * RATE as f32).round() as u32;
    let size = count * 2;
    let mut wav = Vec::with_capacity(44 + size as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    // Uncompressed, one channel.
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    // Two bytes per sample, 16 bits.
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    for i in 0..count {
        let level = wave(i as f32 / RATE as f32).clamp(-1., 1.);
        wav.extend(((level * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    AudioSource { bytes: wav.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::{Decodable, Source};

    #[test]
    fn a_clip_plays_back_the_wave_it_was_made_from() {
        let sound = clip(0.5, |t| if t < 0.25 { 0.5 } else { -3. });
        let decoder = sound.decoder();
        assert_eq!(decoder.channels().get(), 1);
        assert_eq!(decoder.sample_rate().get(), RATE);
        let heard: Vec<_> = decoder.collect();
        assert_eq!(heard.len(), 24_000);
        assert!((heard[100] - 0.5).abs() < 0.001);
        // Too loud is cut off, not wrapped around.
        assert!((heard[20_000] + 1.).abs() < 0.001);
    }
}
