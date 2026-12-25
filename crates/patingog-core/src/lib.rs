//! Platform-independent mechanical keyboard sound synthesis.

mod designer;

pub use designer::{SoundDesign, render_key_sound_with_design};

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
    Marble,
    Rain,
    Pop,
    Foam,
    Ceramic,
    Resonant,
    Crisp,
    Bubble,
    Arcade,
    Spacebar,
    Aurora,
    Voltage,
    Silent,
    NuphyHalo75V2,
    LeobogHi75,
    Uhk60,
    Ps5Buttons,
    SteamDeckButtons,
    ToggleSwitch,
    GadgetButtons,
    ArcadeButtons,
    Silent,
}

impl SwitchProfile {
    pub const ALL: [Self; 20] = [
        Self::Linear,
        Self::Tactile,
        Self::Clicky,
        Self::Creamy,
        Self::Thock,
        Self::Typewriter,
        Self::TakTaTak,
        Self::Marble,
        Self::Rain,
        Self::Pop,
        Self::Foam,
        Self::Ceramic,
        Self::Resonant,
        Self::Crisp,
        Self::Bubble,
        Self::Arcade,
        Self::Spacebar,
        Self::Aurora,
        Self::Voltage,
        Self::Silent,
        Self::NuphyHalo75V2,
        Self::LeobogHi75,
        Self::Uhk60,
        Self::Ps5Buttons,
        Self::SteamDeckButtons,
        Self::ToggleSwitch,
        Self::GadgetButtons,
        Self::ArcadeButtons,
    ];        Self::Silent,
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
            Self::Marble => "marble",
            Self::Rain => "rain",
            Self::Pop => "pop",
            Self::Foam => "foam",
            Self::Ceramic => "ceramic",
            Self::Resonant => "resonant",
            Self::Crisp => "crisp",
            Self::Bubble => "bubble",
            Self::Arcade => "arcade",
            Self::Spacebar => "spacebar",
            Self::Aurora => "aurora",
            Self::Voltage => "voltage",
            Self::NuphyHalo75V2 => "nuphy-halo75-v2",
            Self::LeobogHi75 => "leobog-hi75",
            Self::Uhk60 => "uhk-60",
            Self::Ps5Buttons => "ps5-buttons",
            Self::SteamDeckButtons => "steam-deck-buttons",
            Self::ToggleSwitch => "toggle-switch",
            Self::GadgetButtons => "gadget-buttons",
            Self::ArcadeButtons => "arcade-buttons",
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
            "marble" => Ok(Self::Marble),
            "rain" => Ok(Self::Rain),
            "pop" => Ok(Self::Pop),
            "foam" => Ok(Self::Foam),
            "ceramic" => Ok(Self::Ceramic),
            "resonant" => Ok(Self::Resonant),
            "crisp" => Ok(Self::Crisp),
            "bubble" => Ok(Self::Bubble),
            "arcade" => Ok(Self::Arcade),
            "spacebar" => Ok(Self::Spacebar),
            "aurora" => Ok(Self::Aurora),
            "voltage" => Ok(Self::Voltage),
            "nuphy-halo75-v2" => Ok(Self::NuphyHalo75V2),
            "leobog-hi75" => Ok(Self::LeobogHi75),
            "uhk-60" => Ok(Self::Uhk60),
            "ps5-buttons" => Ok(Self::Ps5Buttons),
            "steam-deck-buttons" => Ok(Self::SteamDeckButtons),
            "toggle-switch" => Ok(Self::ToggleSwitch),
            "gadget-buttons" => Ok(Self::GadgetButtons),
            "arcade-buttons" => Ok(Self::ArcadeButtons),
            "silent" => Ok(Self::Silent),
            _ => bail!(
                concat!(
                    "unknown profile; choose linear, tactile, clicky, creamy, thock, typewriter, ",
                    "tak-ta-tak, marble, rain, pop, foam, ceramic, resonant, crisp, bubble, arcade, ",
                    "spacebar, aurora, voltage, silent, nuphy-halo75-v2, leobog-hi75, uhk-60, ",
                    "ps5-buttons, steam-deck-buttons, toggle-switch, gadget-buttons, or arcade-buttons"
                )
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
        (SwitchProfile::Marble, KeyAction::Press) => 58,
        (SwitchProfile::Marble, KeyAction::Release) => 42,
        (SwitchProfile::Rain, KeyAction::Press) => 44,
        (SwitchProfile::Rain, KeyAction::Release) => 32,
        (SwitchProfile::Pop, KeyAction::Press) => 24,
        (SwitchProfile::Pop, KeyAction::Release) => 18,
        (SwitchProfile::Foam, KeyAction::Press) => 36,
        (SwitchProfile::Foam, KeyAction::Release) => 26,
        (SwitchProfile::Ceramic, KeyAction::Press) => 62,
        (SwitchProfile::Ceramic, KeyAction::Release) => 44,
        (SwitchProfile::Resonant, KeyAction::Press) => 70,
        (SwitchProfile::Resonant, KeyAction::Release) => 52,
        (SwitchProfile::Crisp, KeyAction::Press) => 26,
        (SwitchProfile::Crisp, KeyAction::Release) => 20,
        (SwitchProfile::Bubble, KeyAction::Press) => 48,
        (SwitchProfile::Bubble, KeyAction::Release) => 34,
        (SwitchProfile::Arcade, KeyAction::Press) => 54,
        (SwitchProfile::Arcade, KeyAction::Release) => 38,
        (SwitchProfile::Spacebar, KeyAction::Press) => 76,
        (SwitchProfile::Spacebar, KeyAction::Release) => 58,
        (SwitchProfile::Aurora, KeyAction::Press) => 58,
        (SwitchProfile::Aurora, KeyAction::Release) => 42,
        (SwitchProfile::Voltage, KeyAction::Press) => 32,
        (SwitchProfile::Voltage, KeyAction::Release) => 24,
        (SwitchProfile::NuphyHalo75V2, KeyAction::Press) => 46,
        (SwitchProfile::NuphyHalo75V2, KeyAction::Release) => 32,
        (SwitchProfile::LeobogHi75, KeyAction::Press) => 58,
        (SwitchProfile::LeobogHi75, KeyAction::Release) => 42,
        (SwitchProfile::Uhk60, KeyAction::Press) => 38,
        (SwitchProfile::Uhk60, KeyAction::Release) => 28,
        (SwitchProfile::Ps5Buttons, KeyAction::Press) => 22,
        (SwitchProfile::Ps5Buttons, KeyAction::Release) => 18,
        (SwitchProfile::SteamDeckButtons, KeyAction::Press) => 30,
        (SwitchProfile::SteamDeckButtons, KeyAction::Release) => 22,
        (SwitchProfile::ToggleSwitch, KeyAction::Press) => 72,
        (SwitchProfile::ToggleSwitch, KeyAction::Release) => 54,
        (SwitchProfile::GadgetButtons, KeyAction::Press) => 26,
        (SwitchProfile::GadgetButtons, KeyAction::Release) => 20,
        (SwitchProfile::ArcadeButtons, KeyAction::Press) => 62,
        (SwitchProfile::ArcadeButtons, KeyAction::Release) => 44,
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
        SwitchProfile::Marble => 245.0,
        SwitchProfile::Rain => 1_420.0,
        SwitchProfile::Pop => 185.0,
        SwitchProfile::Foam => 310.0,
        SwitchProfile::Ceramic => 1_040.0,
        SwitchProfile::Resonant => 430.0,
        SwitchProfile::Crisp => 1_760.0,
        SwitchProfile::Bubble => 520.0,
        SwitchProfile::Arcade => 940.0,
        SwitchProfile::Spacebar => 82.0,
        SwitchProfile::Aurora => 1_180.0,
        SwitchProfile::Voltage => 680.0,
        SwitchProfile::NuphyHalo75V2 => 410.0,
        SwitchProfile::LeobogHi75 => 155.0,
        SwitchProfile::Uhk60 => 540.0,
        SwitchProfile::Ps5Buttons => 1_320.0,
        SwitchProfile::SteamDeckButtons => 920.0,
        SwitchProfile::ToggleSwitch => 230.0,
        SwitchProfile::GadgetButtons => 1_580.0,
        SwitchProfile::ArcadeButtons => 760.0,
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
        SwitchProfile::Marble => 0.34,
        SwitchProfile::Rain => 0.18,
        SwitchProfile::Pop => 0.56,
        SwitchProfile::Foam => 0.14,
        SwitchProfile::Ceramic => 0.28,
        SwitchProfile::Resonant => 0.38,
        SwitchProfile::Crisp => 0.42,
        SwitchProfile::Bubble => 0.32,
        SwitchProfile::Arcade => 0.36,
        SwitchProfile::Spacebar => 0.52,
        SwitchProfile::Aurora => 0.22,
        SwitchProfile::Voltage => 0.40,
        SwitchProfile::NuphyHalo75V2 => 0.31,
        SwitchProfile::LeobogHi75 => 0.46,
        SwitchProfile::Uhk60 => 0.26,
        SwitchProfile::Ps5Buttons => 0.25,
        SwitchProfile::SteamDeckButtons => 0.30,
        SwitchProfile::ToggleSwitch => 0.50,
        SwitchProfile::GadgetButtons => 0.22,
        SwitchProfile::ArcadeButtons => 0.44,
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
            SwitchProfile::Marble => {
                (base_tone * 0.65 + (phase * 1.48).sin() * 0.35) * decay * amplitude
            }
            SwitchProfile::Rain => base_tone * decay * amplitude * 0.25,
            SwitchProfile::Pop => {
                let thump = (-(position - 0.08).powi(2) / 0.0012).exp();
                (base_tone * 0.25 + thump) * decay * amplitude
            }
            SwitchProfile::Foam => base_tone * (-position * 22.0).exp() * amplitude,
            SwitchProfile::Ceramic => {
                (base_tone * 0.58 + (phase * 2.76).sin() * 0.42) * decay * amplitude
            }
            SwitchProfile::Resonant => {
                (base_tone * 0.55 + (phase * 2.0).sin() * 0.3 + (phase * 3.0).sin() * 0.15)
                    * decay
                    * amplitude
            }
            SwitchProfile::Crisp => {
                (base_tone.signum() * 0.55 + base_tone * 0.45) * decay * amplitude
            }
            SwitchProfile::Bubble => {
                let sweep = phase * (1.0 + position * 1.7);
                (sweep.sin() * 0.8 + (sweep * 2.0).sin() * 0.2) * decay * amplitude
            }
            SwitchProfile::Arcade => {
                (base_tone.signum() * 0.48 + base_tone * 0.52) * decay * amplitude
            }
            SwitchProfile::Spacebar => {
                (base_tone * 0.7 + (phase * 0.5).sin() * 0.3) * decay * amplitude
            }
            SwitchProfile::Aurora => {
                let shimmer = (phase * (1.0 + position * 2.2)).sin();
                (base_tone * 0.42 + shimmer * 0.38 + (phase * 2.5).sin() * 0.20)
                    * (-position * 8.0).exp()
                    * amplitude
            }
            SwitchProfile::NuphyHalo75V2 => {
                (base_tone * 0.62
                    + (phase * 1.8).sin() * 0.28
                    + (phase * 0.45).sin() * 0.10)
                    * decay
                    * amplitude
            }
            SwitchProfile::LeobogHi75 => {
                (base_tone * 0.55 + (phase * 0.5).sin() * 0.45) * decay * amplitude
            }
            SwitchProfile::Uhk60 => {
                (base_tone * 0.78 + (phase * 2.2).sin() * 0.22) * decay * amplitude
            }
            SwitchProfile::Ps5Buttons => {
                let chirp = (phase * (1.0 + position * 3.0)).sin();
                (base_tone * 0.35 + chirp * 0.65) * (-position * 17.0).exp() * amplitude
            }
            SwitchProfile::SteamDeckButtons => {
                (base_tone.signum() * 0.30 + base_tone * 0.70) * decay * amplitude
            }
            SwitchProfile::ToggleSwitch => {
                let clack = (-(position - 0.12).powi(2) / 0.0008).exp();
                (base_tone * 0.25 + clack) * decay * amplitude
            }
            SwitchProfile::GadgetButtons => {
                let tick = (-(position - 0.04).powi(2) / 0.00025).exp();
                (base_tone * 0.45 + tick * 0.55) * decay * amplitude
            }
            SwitchProfile::ArcadeButtons => {
                let snap = (-(position - 0.06).powi(2) / 0.00055).exp();
                (base_tone.signum() * 0.25 + base_tone * 0.35 + snap * 0.40) * decay * amplitude
            }
            SwitchProfile::Voltage => {
                let pulse = if (phase * 0.5).sin() >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                (pulse * 0.58 + base_tone * 0.42) * decay * amplitude
            }
            _ => base_tone * decay * amplitude,
        };
        noise_state ^= noise_state << 13;
        noise_state ^= noise_state >> 17;
        noise_state ^= noise_state << 5;
        let noise_level = if profile == SwitchProfile::Rain {
            0.42
        } else {
            0.035
        };
        let noise = (noise_state as i32 as f32 / i32::MAX as f32) * decay * noise_level;
        let tactile_bump = match profile {
            SwitchProfile::Tactile => (-(position - 0.22).powi(2) / 0.004).exp() * 0.12,
            SwitchProfile::Creamy => (-(position - 0.35).powi(2) / 0.018).exp() * 0.09,
            SwitchProfile::Thock => (-(position - 0.08).powi(2) / 0.003).exp() * 0.18,
            SwitchProfile::Marble => (-(position - 0.18).powi(2) / 0.006).exp() * 0.12,
            SwitchProfile::Pop => (-(position - 0.08).powi(2) / 0.0012).exp() * 0.24,
            SwitchProfile::Foam => (-(position - 0.25).powi(2) / 0.012).exp() * 0.035,
            SwitchProfile::Ceramic => (-(position - 0.16).powi(2) / 0.004).exp() * 0.1,
            SwitchProfile::Resonant => (-(position - 0.1).powi(2) / 0.008).exp() * 0.14,
            SwitchProfile::Spacebar => (-(position - 0.06).powi(2) / 0.002).exp() * 0.22,
            SwitchProfile::Aurora => (-(position - 0.18).powi(2) / 0.012).exp() * 0.08,
            SwitchProfile::NuphyHalo75V2 => (-(position - 0.16).powi(2) / 0.005).exp() * 0.10,
            SwitchProfile::LeobogHi75 => (-(position - 0.08).powi(2) / 0.002).exp() * 0.20,
            SwitchProfile::Uhk60 => (-(position - 0.20).powi(2) / 0.006).exp() * 0.08,
            SwitchProfile::Ps5Buttons => (-(position - 0.035).powi(2) / 0.0005).exp() * 0.08,
            SwitchProfile::SteamDeckButtons => (-(position - 0.07).powi(2) / 0.001).exp() * 0.12,
            SwitchProfile::ToggleSwitch => (-(position - 0.11).powi(2) / 0.0006).exp() * 0.28,
            SwitchProfile::GadgetButtons => (-(position - 0.035).powi(2) / 0.0003).exp() * 0.06,
            SwitchProfile::ArcadeButtons => (-(position - 0.055).powi(2) / 0.0005).exp() * 0.24,
            SwitchProfile::Voltage => (-(position - 0.035).powi(2) / 0.0007).exp() * 0.16,
            _ => 0.0,
        };
        let click_transient = match profile {
            SwitchProfile::Clicky if position < 0.12 => noise * 2.4,
            SwitchProfile::Typewriter if position < 0.08 => noise * 3.2,
            SwitchProfile::Crisp if position < 0.16 => noise * 4.2,
            SwitchProfile::Arcade if position < 0.1 => noise * 2.8,
            SwitchProfile::NuphyHalo75V2 if position < 0.10 => noise * 2.0,
            SwitchProfile::LeobogHi75 if position < 0.08 => noise * 2.6,
            SwitchProfile::Uhk60 if position < 0.12 => noise * 1.8,
            SwitchProfile::Ps5Buttons if position < 0.05 => noise * 1.4,
            SwitchProfile::SteamDeckButtons if position < 0.08 => noise * 2.0,
            SwitchProfile::ToggleSwitch if position < 0.16 => noise * 3.8,
            SwitchProfile::GadgetButtons if position < 0.04 => noise * 1.5,
            SwitchProfile::ArcadeButtons if position < 0.10 => noise * 3.0,
            SwitchProfile::Voltage if position < 0.09 => noise * 3.4,
            _ => 0.0,
        };
        let envelope = match profile {
            SwitchProfile::TakTaTak => 1.0,
            SwitchProfile::Rain => (1.0 - position).powf(1.4),
            SwitchProfile::Foam => (1.0 - position).powi(4),
            SwitchProfile::Aurora => (1.0 - position).powf(1.5),
            _ => (1.0 - position).powi(2),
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
            SwitchProfile::Marble,
            SwitchProfile::Rain,
            SwitchProfile::Pop,
            SwitchProfile::Foam,
            SwitchProfile::Ceramic,
            SwitchProfile::Resonant,
            SwitchProfile::Crisp,
            SwitchProfile::Bubble,
            SwitchProfile::Arcade,
            SwitchProfile::Spacebar,
            SwitchProfile::Aurora,
            SwitchProfile::Voltage,
            SwitchProfile::Silent,
            SwitchProfile::NuphyHalo75V2,
            SwitchProfile::LeobogHi75,
            SwitchProfile::Uhk60,
            SwitchProfile::Ps5Buttons,
            SwitchProfile::SteamDeckButtons,
            SwitchProfile::ToggleSwitch,
            SwitchProfile::GadgetButtons,
            SwitchProfile::ArcadeButtons,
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
    fn aurora_and_voltage_render_distinct_audible_sounds() -> anyhow::Result<()> {
        let aurora = render_key_sound(SwitchProfile::Aurora, KeyAction::Press, 44_100)?;
        let voltage = render_key_sound(SwitchProfile::Voltage, KeyAction::Press, 44_100)?;

        assert!(aurora.samples().iter().any(|sample| sample.abs() > 0.01));
        assert!(voltage.samples().iter().any(|sample| sample.abs() > 0.01));
        assert_ne!(aurora.samples(), voltage.samples());
        assert_eq!(aurora.sample_rate(), voltage.sample_rate());
        Ok(())
    }

    #[test]
    fn new_hardware_and_controller_profiles_render_distinct_sounds() -> anyhow::Result<()> {
        let profiles = [
            SwitchProfile::NuphyHalo75V2,
            SwitchProfile::LeobogHi75,
            SwitchProfile::Uhk60,
            SwitchProfile::Ps5Buttons,
            SwitchProfile::SteamDeckButtons,
            SwitchProfile::ToggleSwitch,
            SwitchProfile::GadgetButtons,
            SwitchProfile::ArcadeButtons,
        ];
        let buffers = profiles
            .map(|profile| render_key_sound(profile, KeyAction::Press, 44_100))
            .into_iter()
            .collect::<anyhow::Result<Vec<_>>>()?;

        for (index, left) in buffers.iter().enumerate() {
            for right in buffers.iter().skip(index + 1) {
                assert_ne!(left.samples(), right.samples());
            }
        }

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
        assert!(SwitchProfile::from_str("marble").is_ok_and(|p| p == SwitchProfile::Marble));
        assert!(SwitchProfile::from_str("rain").is_ok_and(|p| p == SwitchProfile::Rain));
        assert!(SwitchProfile::from_str("pop").is_ok_and(|p| p == SwitchProfile::Pop));
        assert!(SwitchProfile::from_str("foam").is_ok_and(|p| p == SwitchProfile::Foam));
        assert!(SwitchProfile::from_str("ceramic").is_ok_and(|p| p == SwitchProfile::Ceramic));
        assert!(SwitchProfile::from_str("resonant").is_ok_and(|p| p == SwitchProfile::Resonant));
        assert!(SwitchProfile::from_str("crisp").is_ok_and(|p| p == SwitchProfile::Crisp));
        assert!(SwitchProfile::from_str("bubble").is_ok_and(|p| p == SwitchProfile::Bubble));
        assert!(SwitchProfile::from_str("arcade").is_ok_and(|p| p == SwitchProfile::Arcade));
        assert!(SwitchProfile::from_str("spacebar").is_ok_and(|p| p == SwitchProfile::Spacebar));
        assert!(SwitchProfile::from_str("aurora").is_ok_and(|p| p == SwitchProfile::Aurora));
        assert!(SwitchProfile::from_str("voltage").is_ok_and(|p| p == SwitchProfile::Voltage));
        assert!(
            SwitchProfile::from_str("nuphy-halo75-v2")
                .is_ok_and(|profile| profile == SwitchProfile::NuphyHalo75V2)
        );
        assert!(
            SwitchProfile::from_str("leobog-hi75")
                .is_ok_and(|profile| profile == SwitchProfile::LeobogHi75)
        );
        assert!(
            SwitchProfile::from_str("uhk-60").is_ok_and(|profile| profile == SwitchProfile::Uhk60)
        );
        assert!(
            SwitchProfile::from_str("ps5-buttons")
                .is_ok_and(|profile| profile == SwitchProfile::Ps5Buttons)
        );
        assert!(
            SwitchProfile::from_str("steam-deck-buttons")
                .is_ok_and(|profile| profile == SwitchProfile::SteamDeckButtons)
        );
        assert!(
            SwitchProfile::from_str("toggle-switch")
                .is_ok_and(|profile| profile == SwitchProfile::ToggleSwitch)
        );
        assert!(
            SwitchProfile::from_str("gadget-buttons")
                .is_ok_and(|profile| profile == SwitchProfile::GadgetButtons)
        );
        assert!(
            SwitchProfile::from_str("arcade-buttons")
                .is_ok_and(|profile| profile == SwitchProfile::ArcadeButtons)
        );
        assert!(SwitchProfile::from_str("silent").is_ok_and(|p| p == SwitchProfile::Silent));
        assert!(SwitchProfile::from_str("invalid").is_err());
    }
}
