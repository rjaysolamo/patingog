//! Reusable catalog of built-in PATINGOG sound packs.

use patingog_core::SwitchProfile;

/// A selectable built-in sound pack.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoundPack {
    Linear,
    Tactile,
    Clicky,
    Creamy,
    Thock,
    Typewriter,
    TakTaTak,
    Silent,
}

impl SoundPack {
    /// All built-in packs in their display order.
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

    /// Human-readable name for the sound pack.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Tactile => "Brown Switch",
            Self::Clicky => "Blue Switch",
            Self::Creamy => "Creamy",
            Self::Thock => "Thock",
            Self::Typewriter => "Typewriter",
            Self::TakTaTak => "Tak-Ta-Tak",
            Self::Silent => "Silent",
        }
    }

    /// Short description for the desktop sound library.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Linear => "Smooth and soft",
            Self::Tactile => "Gentle tactile bump",
            Self::Clicky => "Sharp mechanical click",
            Self::Creamy => "Rounded, smooth keystrokes",
            Self::Thock => "Deep, bass-heavy sound",
            Self::Typewriter => "Retro, crisp typing",
            Self::TakTaTak => "Three rapid, crisp mechanical taps",
            Self::Silent => "No keyboard sound",
        }
    }

    /// Returns the synthesis profile used by the audio engine.
    #[must_use]
    pub const fn audio_profile(self) -> SwitchProfile {
        match self {
            Self::Linear => SwitchProfile::Linear,
            Self::Tactile => SwitchProfile::Tactile,
            Self::Clicky => SwitchProfile::Clicky,
            Self::Creamy => SwitchProfile::Creamy,
            Self::Thock => SwitchProfile::Thock,
            Self::Typewriter => SwitchProfile::Typewriter,
            Self::TakTaTak => SwitchProfile::TakTaTak,
            Self::Silent => SwitchProfile::Silent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SoundPack;

    #[test]
    fn every_pack_has_a_name_description_and_unique_profile() {
        let mut indices = Vec::new();
        for pack in SoundPack::ALL {
            assert!(!pack.name().is_empty());
            assert!(!pack.description().is_empty());
            indices.push(pack.audio_profile().index());
        }
        indices.sort_unstable();
        indices.dedup();
        assert_eq!(indices.len(), SoundPack::ALL.len());
    }
}
