//! Platform-independent mechanical keyboard sound synthesis.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// The action that triggered a sound.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyAction {
    Press,
    Release,
}

/// A sound character inspired by common mechanical switch types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SwitchProfile {
    Linear,
    Tactile,
    Clicky,
}

impl SwitchProfile {
    /// Returns the stable command-line name for this profile.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Tactile => "tactile",
            Self::Clicky => "clicky",
        }
    }
}

impl FromStr for SwitchProfile {
    type Err = ProfileParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "linear" => Ok(Self::Linear),
            "tactile" => Ok(Self::Tactile),
            "clicky" => Ok(Self::Clicky),
            _ => Err(ProfileParseError),
        }
    }
}

/// Returned when a switch profile name is not recognized.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProfileParseError;

impl fmt::Display for ProfileParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("unknown profile; choose linear, tactile, or clicky")
    }
}

impl Error for ProfileParseError {}

/// A mono floating-point audio buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioBuffer {
    sample_rate: u32,
    samples: Vec<f32>,
}

impl AudioBuffer {
    /// Creates a buffer from synthesized samples.
    #[must_use]
    pub const fn new(sample_rate: u32, samples: Vec<f32>) -> Self {
        Self {
            sample_rate,
            samples,
        }
    }

    /// Returns the sample rate in samples per second.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns the mono samples.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Returns the number of samples in this buffer.
    #[must_use]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Returns whether this buffer contains no samples.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// Errors returned when synthesizing audio.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenderError {
    InvalidSampleRate,
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                formatter.write_str("sample rate must be between 8000 and 192000 Hz")
            }
        }
    }
}

impl Error for RenderError {}

/// Synthesizes one mechanical-style key action without handling typed characters.
pub fn render_key_sound(
    profile: SwitchProfile,
    action: KeyAction,
    sample_rate: u32,
) -> Result<AudioBuffer, RenderError> {
    if !(8_000..=192_000).contains(&sample_rate) {
        return Err(RenderError::InvalidSampleRate);
    }

    let duration_ms: u64 = match (profile, action) {
        (SwitchProfile::Linear, KeyAction::Press) => 28,
        (SwitchProfile::Linear, KeyAction::Release) => 22,
        (SwitchProfile::Tactile, KeyAction::Press) => 34,
        (SwitchProfile::Tactile, KeyAction::Release) => 25,
        (SwitchProfile::Clicky, KeyAction::Press) => 42,
        (SwitchProfile::Clicky, KeyAction::Release) => 30,
    };
    let sample_count = (u64::from(sample_rate) * duration_ms / 1_000) as usize;
    let frequency = match profile {
        SwitchProfile::Linear => 360.0,
        SwitchProfile::Tactile => 520.0,
        SwitchProfile::Clicky => 760.0,
    };
    let amplitude = match profile {
        SwitchProfile::Linear => 0.24,
        SwitchProfile::Tactile => 0.32,
        SwitchProfile::Clicky => 0.38,
    };
    let release_scale = if action == KeyAction::Release {
        0.72
    } else {
        1.0
    };
    let mut noise_state = 0x9E37_79B9_u32;
    let mut samples = Vec::with_capacity(sample_count);

    for index in 0..sample_count {
        let position = index as f32 / sample_count.max(1) as f32;
        let decay = (-position * 13.0).exp();
        let phase = std::f32::consts::TAU * frequency * index as f32 / sample_rate as f32;
        let tone = phase.sin() * decay * amplitude;
        noise_state ^= noise_state << 13;
        noise_state ^= noise_state >> 17;
        noise_state ^= noise_state << 5;
        let noise = (noise_state as i32 as f32 / i32::MAX as f32) * decay * 0.035;
        let tactile_bump = if profile == SwitchProfile::Tactile {
            (-(position - 0.22).powi(2) / 0.004).exp() * 0.12
        } else {
            0.0
        };
        let click_transient = if profile == SwitchProfile::Clicky && position < 0.12 {
            noise * 2.4
        } else {
            0.0
        };
        let envelope = (1.0 - position).powi(2);
        let sample = (tone + noise + tactile_bump + click_transient) * envelope * release_scale;
        samples.push(sample.clamp(-1.0, 1.0));
    }

    Ok(AudioBuffer::new(sample_rate, samples))
}

#[cfg(test)]
mod tests {
    use super::{KeyAction, SwitchProfile, render_key_sound};
    use std::str::FromStr;

    #[test]
    fn renders_non_empty_audio_for_every_profile_and_action() {
        for profile in [
            SwitchProfile::Linear,
            SwitchProfile::Tactile,
            SwitchProfile::Clicky,
        ] {
            for action in [KeyAction::Press, KeyAction::Release] {
                let audio = render_key_sound(profile, action, 44_100);
                assert!(audio.is_ok());
                if let Ok(buffer) = audio {
                    assert!(!buffer.is_empty());
                    assert!(buffer.samples().iter().all(|sample| sample.is_finite()));
                    assert!(
                        buffer
                            .samples()
                            .iter()
                            .all(|sample| (-1.0..=1.0).contains(sample))
                    );
                }
            }
        }
    }

    #[test]
    fn rejects_unsupported_sample_rates() {
        assert!(render_key_sound(SwitchProfile::Clicky, KeyAction::Press, 7_999).is_err());
        assert!(render_key_sound(SwitchProfile::Clicky, KeyAction::Press, 192_001).is_err());
    }

    #[test]
    fn parses_only_supported_profile_names() {
        assert_eq!(SwitchProfile::from_str("linear"), Ok(SwitchProfile::Linear));
        assert_eq!(
            SwitchProfile::from_str("tactile"),
            Ok(SwitchProfile::Tactile)
        );
        assert_eq!(SwitchProfile::from_str("clicky"), Ok(SwitchProfile::Clicky));
        assert!(SwitchProfile::from_str("silent").is_err());
    }
}
