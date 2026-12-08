//! Bounded pitch and ADSR controls for synthesized sound previews.

use anyhow::{Result, ensure};

use crate::{AudioBuffer, KeyAction, SwitchProfile, render_key_sound};

/// User-adjustable pitch and amplitude-envelope settings.
///
/// Neutral defaults preserve the existing built-in synthesis output.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoundDesign {
    /// Playback pitch as a percentage of the original (50–200).
    pub pitch_percent: u16,
    /// Attack duration in milliseconds (0–100).
    pub attack_ms: u16,
    /// Decay duration in milliseconds (0–100).
    pub decay_ms: u16,
    /// Sustain level as a percentage of peak amplitude (0–100).
    pub sustain_percent: u8,
    /// Release duration in milliseconds (0–100).
    pub release_ms: u16,
}

impl Default for SoundDesign {
    fn default() -> Self {
        Self {
            pitch_percent: 100,
            attack_ms: 0,
            decay_ms: 0,
            sustain_percent: 100,
            release_ms: 0,
        }
    }
}

impl SoundDesign {
    /// Validates all controls before rendering.
    pub fn validate(self) -> Result<()> {
        ensure!(
            (50..=200).contains(&self.pitch_percent),
            "pitch must be between 50% and 200%"
        );
        ensure!(self.attack_ms <= 100, "attack must not exceed 100 ms");
        ensure!(self.decay_ms <= 100, "decay must not exceed 100 ms");
        ensure!(
            self.sustain_percent <= 100,
            "sustain must be between 0% and 100%"
        );
        ensure!(self.release_ms <= 100, "release must not exceed 100 ms");
        Ok(())
    }
}

/// Renders a built-in profile and applies bounded pitch and ADSR controls.
///
/// The original `render_key_sound` API and its output remain unchanged.
pub fn render_key_sound_with_design(
    profile: SwitchProfile,
    action: KeyAction,
    sample_rate: u32,
    design: SoundDesign,
) -> Result<AudioBuffer> {
    design.validate()?;
    let source = render_key_sound(profile, action, sample_rate)?;
    let source_samples = source.samples();
    ensure!(!source_samples.is_empty(), "source audio buffer is empty");

    let pitch = usize::from(design.pitch_percent);
    let output_len = source_samples
        .len()
        .saturating_mul(100)
        .div_ceil(pitch);
    let attack_samples = milliseconds_to_samples(design.attack_ms, sample_rate);
    let decay_samples = milliseconds_to_samples(design.decay_ms, sample_rate);
    let release_samples = milliseconds_to_samples(design.release_ms, sample_rate);
    ensure!(
        attack_samples + decay_samples + release_samples <= output_len,
        "attack, decay, and release must fit inside the rendered sound"
    );

    let sustain = f32::from(design.sustain_percent) / 100.0;
    let pitch_ratio = f32::from(design.pitch_percent) / 100.0;
    let release_start = output_len.saturating_sub(release_samples);
    let mut samples = Vec::with_capacity(output_len);

    for index in 0..output_len {
        let source_position = (index as f32 * pitch_ratio).min((source_samples.len() - 1) as f32);
        let source_index = source_position.floor() as usize;
        let next_index = (source_index + 1).min(source_samples.len() - 1);
        let fraction = source_position - source_index as f32;
        let pitched = source_samples[source_index]
            + (source_samples[next_index] - source_samples[source_index]) * fraction;

        let envelope = if attack_samples > 0 && index < attack_samples {
            index as f32 / attack_samples as f32
        } else if decay_samples > 0 && index < attack_samples + decay_samples {
            let progress = (index - attack_samples) as f32 / decay_samples as f32;
            1.0 + (sustain - 1.0) * progress
        } else {
            sustain
        };
        let release = if release_samples > 0 && index >= release_start {
            (output_len - index) as f32 / release_samples as f32
        } else {
            1.0
        };

        samples.push((pitched * envelope * release).clamp(-1.0, 1.0));
    }

    Ok(AudioBuffer::new(sample_rate, samples))
}

fn milliseconds_to_samples(milliseconds: u16, sample_rate: u32) -> usize {
    usize::try_from(u64::from(milliseconds) * u64::from(sample_rate) / 1_000)
        .unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::{SoundDesign, render_key_sound_with_design};
    use crate::{KeyAction, SwitchProfile, render_key_sound};

    #[test]
    fn neutral_design_preserves_existing_output() -> anyhow::Result<()> {
        for profile in SwitchProfile::ALL {
            for action in [KeyAction::Press, KeyAction::Release] {
                let original = render_key_sound(profile, action, 44_100)?;
                let designed =
                    render_key_sound_with_design(profile, action, 44_100, SoundDesign::default())?;
                assert_eq!(designed, original);
            }
        }
        Ok(())
    }

    #[test]
    fn pitch_changes_duration_without_changing_sample_rate() -> anyhow::Result<()> {
        let original = render_key_sound_with_design(
            SwitchProfile::Clicky,
            KeyAction::Press,
            44_100,
            SoundDesign::default(),
        )?;
        let higher = render_key_sound_with_design(
            SwitchProfile::Clicky,
            KeyAction::Press,
            44_100,
            SoundDesign {
                pitch_percent: 150,
                ..SoundDesign::default()
            },
        )?;
        assert_eq!(higher.sample_rate(), original.sample_rate());
        assert!(higher.len() < original.len());
        Ok(())
    }

    #[test]
    fn rejects_out_of_range_controls() {
        assert!(
            SoundDesign {
                pitch_percent: 201,
                ..SoundDesign::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            SoundDesign {
                sustain_percent: 101,
                ..SoundDesign::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            SoundDesign {
                attack_ms: 101,
                ..SoundDesign::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn rejects_envelopes_longer_than_the_sound() {
        let result = render_key_sound_with_design(
            SwitchProfile::Pop,
            KeyAction::Press,
            44_100,
            SoundDesign {
                attack_ms: 20,
                decay_ms: 20,
                release_ms: 20,
                ..SoundDesign::default()
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn adsr_output_is_finite_and_bounded() -> anyhow::Result<()> {
        let buffer = render_key_sound_with_design(
            SwitchProfile::Thock,
            KeyAction::Press,
            44_100,
            SoundDesign {
                attack_ms: 4,
                decay_ms: 8,
                sustain_percent: 65,
                release_ms: 12,
                ..SoundDesign::default()
            },
        )?;
        assert!(buffer.samples().iter().all(|sample| sample.is_finite()));
        assert!(
            buffer
                .samples()
                .iter()
                .all(|sample| (-1.0..=1.0).contains(sample))
        );
        Ok(())
    }
}
