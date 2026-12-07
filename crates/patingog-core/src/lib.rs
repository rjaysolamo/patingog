//! Platform-independent mechanical keyboard sound synthesis.

use std::str::FromStr;

use anyhow::{Result, bail, ensure};

/// The action that triggered a sound.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyAction {
    Press,
    Release,
}

/// A sound character inspired by common mechanical switch types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum SwitchProfile {
    Linear,
    Tactile,
    Clicky,
    Creamy,
    Thock,
    Typewriter,
    TakTaTak,
    Silent,
}

impl SwitchProfile {
    pub const ALL: [Self; 8] = [
        Self::Linear,
        Self::Tactile,
        Self::Clicky,
        Self::Creamy,
        Self::Thock,
        Self::Typewriter,
        Self::TakTaTak,
        Self::Silent,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

impl SwitchProfile {
    /// Returns the stable command-line name for this profile.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Tactile => "tactile",
            Self::Clicky => "clicky",
            Self::Creamy => "creamy",
            Self::Thock => "thock",
            Self::Typewriter => "typewriter",
            Self::TakTaTak => "tak-ta-tak",
            Self::Silent => "silent",
        }
    }
}

impl FromStr for SwitchProfile {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "linear" => Ok(Self::Linear),
            "tactile" => Ok(Self::Tactile),
            "clicky" => Ok(Self::Clicky),
            "creamy" => Ok(Self::Creamy),
            "thock" => Ok(Self::Thock),
            "typewriter" => Ok(Self::Typewriter),
            "tak-ta-tak" => Ok(Self::TakTaTak),
            "silent" => Ok(Self::Silent),
            _ => bail!(
                "unknown profile; choose linear, tactile, clicky, creamy, thock, typewriter, tak-ta-tak, or silent"
            ),
        }
    }
}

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

/// Synthesizes one mechanical-style key action without handling typed characters.
pub fn render_key_sound(
    profile: SwitchProfile,
    action: KeyAction,
    sample_rate: u32,
) -> Result<AudioBuffer> {
    ensure!(
        (8_000..=192_000).contains(&sample_rate),
        "sample rate must be between 8000 and 192000 Hz"
    );

    let duration_ms: u64 = match (profile, action) {
        (SwitchProfile::Linear, KeyAction::Press) => 28,
        (SwitchProfile::Linear, KeyAction::Release) => 22,
        (SwitchProfile::Tactile, KeyAction::Press) => 34,
        (SwitchProfile::Tactile, KeyAction::Release) => 25,
        (SwitchProfile::Clicky, KeyAction::Press) => 42,
        (SwitchProfile::Clicky, KeyAction::Release) => 30,
        (SwitchProfile::Creamy, KeyAction::Press) => 52,
        (SwitchProfile::Creamy, KeyAction::Release) => 38,
        (SwitchProfile::Thock, KeyAction::Press) => 64,
        (SwitchProfile::Thock, KeyAction::Release) => 48,
        (SwitchProfile::Typewriter, KeyAction::Press) => 48,
        (SwitchProfile::Typewriter, KeyAction::Release) => 34,
        (SwitchProfile::TakTaTak, KeyAction::Press) => 90,
        (SwitchProfile::TakTaTak, KeyAction::Release) => 30,
        (SwitchProfile::Silent, _) => 20,
    };
    let sample_count = (u64::from(sample_rate) * duration_ms / 1_000) as usize;
    let frequency = match profile {
        SwitchProfile::Linear => 360.0,
        SwitchProfile::Tactile => 520.0,
        SwitchProfile::Clicky => 760.0,
        SwitchProfile::Creamy => 290.0,
        SwitchProfile::Thock => 105.0,
        SwitchProfile::Typewriter => 880.0,
        SwitchProfile::TakTaTak => 620.0,
        SwitchProfile::Silent => 0.0,
    };
    let amplitude = match profile {
        SwitchProfile::Linear => 0.24,
        SwitchProfile::Tactile => 0.32,
        SwitchProfile::Clicky => 0.38,
        SwitchProfile::Creamy => 0.28,
        SwitchProfile::Thock => 0.48,
        SwitchProfile::Typewriter => 0.34,
        SwitchProfile::TakTaTak => 0.72,
        SwitchProfile::Silent => 0.0,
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
        let base_tone = phase.sin();
        let tone = match profile {
            SwitchProfile::Thock => {
                (base_tone * 0.72 + (phase * 0.5).sin() * 0.28) * decay * amplitude
            }
            SwitchProfile::Typewriter => {
                (base_tone.signum() * 0.35 + base_tone * 0.65) * decay * amplitude
            }
            SwitchProfile::TakTaTak => {
                let pulse = if action == KeyAction::Press {
                    let first = (-(position - 0.12).powi(2) / 0.00045).exp();
                    let second = (-(position - 0.46).powi(2) / 0.00045).exp();
                    let third = (-(position - 0.80).powi(2) / 0.00045).exp();
                    first + second + third
                } else {
                    (-(position - 0.35).powi(2) / 0.00045).exp()
                };
                pulse * (0.7 + base_tone.abs() * 0.3) * amplitude
            }
            _ => base_tone * decay * amplitude,
        };
        noise_state ^= noise_state << 13;
        noise_state ^= noise_state >> 17;
        noise_state ^= noise_state << 5;
        let noise = (noise_state as i32 as f32 / i32::MAX as f32) * decay * 0.035;
        let tactile_bump = match profile {
            SwitchProfile::Tactile => (-(position - 0.22).powi(2) / 0.004).exp() * 0.12,
            SwitchProfile::Creamy => (-(position - 0.35).powi(2) / 0.018).exp() * 0.09,
            SwitchProfile::Thock => (-(position - 0.08).powi(2) / 0.003).exp() * 0.18,
            _ => 0.0,
        };
        let click_transient = match profile {
            SwitchProfile::Clicky if position < 0.12 => noise * 2.4,
            SwitchProfile::Typewriter if position < 0.08 => noise * 3.2,
            _ => 0.0,
        };
        let envelope = if profile == SwitchProfile::TakTaTak {
            1.0
        } else {
            (1.0 - position).powi(2)
        };
        let sample = if profile == SwitchProfile::Silent {
            0.0
        } else {
            (tone + noise + tactile_bump + click_transient) * envelope * release_scale
        };
        samples.push(sample.clamp(-1.0, 1.0));
    }

    Ok(AudioBuffer::new(sample_rate, samples))
}

#[cfg(test)]
mod tests {
    use super::{KeyAction, SwitchProfile, render_key_sound};
    use std::str::FromStr;

    #[test]
    fn renders_non_empty_audio_for_every_profile_and_action() -> anyhow::Result<()> {
        for profile in [
            SwitchProfile::Linear,
            SwitchProfile::Tactile,
            SwitchProfile::Clicky,
            SwitchProfile::Creamy,
            SwitchProfile::Thock,
            SwitchProfile::Typewriter,
            SwitchProfile::TakTaTak,
            SwitchProfile::Silent,
        ] {
            for action in [KeyAction::Press, KeyAction::Release] {
                let buffer = render_key_sound(profile, action, 44_100)?;
                assert!(!buffer.is_empty());
                assert!(buffer.samples().iter().all(|sample| sample.is_finite()));
                if profile == SwitchProfile::Silent {
                    assert!(buffer.samples().iter().all(|sample| *sample == 0.0));
                }
                assert!(
                    buffer
                        .samples()
                        .iter()
                        .all(|sample| (-1.0..=1.0).contains(sample))
                );
            }
        }

        Ok(())
    }

    #[test]
    fn tak_ta_tak_has_three_distinct_audible_taps() -> anyhow::Result<()> {
        let buffer = render_key_sound(SwitchProfile::TakTaTak, KeyAction::Press, 44_100)?;
        let samples = buffer.samples();
        let peak = |center: f32| {
            let start = (center * samples.len() as f32) as usize;
            let end = ((center + 0.025) * samples.len() as f32) as usize;
            samples[start..end.min(samples.len())]
                .iter()
                .map(|sample| sample.abs())
                .fold(0.0_f32, f32::max)
        };
        assert!(peak(0.10) > 0.3);
        assert!(peak(0.44) > 0.3);
        assert!(peak(0.78) > 0.3);
        assert!(peak(0.27) < 0.15);
        assert!(peak(0.61) < 0.15);
        Ok(())
    }

    #[test]
    fn rejects_unsupported_sample_rates() {
        assert!(render_key_sound(SwitchProfile::Clicky, KeyAction::Press, 7_999).is_err());
        assert!(render_key_sound(SwitchProfile::Clicky, KeyAction::Press, 192_001).is_err());
    }

    #[test]
    fn parses_only_supported_profile_names() {
        assert!(SwitchProfile::from_str("linear").is_ok_and(|p| p == SwitchProfile::Linear));
        assert!(SwitchProfile::from_str("tactile").is_ok_and(|p| p == SwitchProfile::Tactile));
        assert!(SwitchProfile::from_str("clicky").is_ok_and(|p| p == SwitchProfile::Clicky));
        assert!(SwitchProfile::from_str("creamy").is_ok_and(|p| p == SwitchProfile::Creamy));
        assert!(SwitchProfile::from_str("thock").is_ok_and(|p| p == SwitchProfile::Thock));
        assert!(
            SwitchProfile::from_str("typewriter").is_ok_and(|p| p == SwitchProfile::Typewriter)
        );
        assert!(SwitchProfile::from_str("tak-ta-tak").is_ok_and(|p| p == SwitchProfile::TakTaTak));
        assert!(SwitchProfile::from_str("silent").is_ok_and(|p| p == SwitchProfile::Silent));
        assert!(SwitchProfile::from_str("invalid").is_err());
    }
}
