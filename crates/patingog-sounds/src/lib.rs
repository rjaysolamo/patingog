//! Reusable catalog of built-in and user-defined PATINGOG sound packs.

mod archive;
mod custom;
mod store;

pub use archive::{
    ImportedSoundPackArchive, MAX_SOUND_PACK_ARCHIVE_BYTES, MAX_SOUND_PACK_ARCHIVE_ENTRIES,
    SoundPackArchiveAsset, export_archive, import_archive,
};

pub use custom::{
    CustomSoundPack, MANIFEST_VERSION, MAX_MANIFEST_BYTES, MAX_PACK_ASSET_BYTES,
    MAX_PACK_ASSET_DURATION_MS, MAX_PACK_ASSETS, MAX_PACK_TOTAL_BYTES, SoundPackArchiveManifest,
    SoundPackAsset, SoundPackAssetDescriptor, SoundPackAssetFormat,
};
pub use store::CustomSoundPackStore;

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

impl SoundPack {
    /// All built-in packs in their display order.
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
        Self::NuphyHalo75V2,
        Self::LeobogHi75,
        Self::Uhk60,
        Self::Ps5Buttons,
        Self::SteamDeckButtons,
        Self::ToggleSwitch,
        Self::GadgetButtons,
        Self::ArcadeButtons,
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
            Self::Marble => "Marble",
            Self::Rain => "Rain",
            Self::Pop => "Pop",
            Self::Foam => "Foam",
            Self::Ceramic => "Ceramic",
            Self::Resonant => "Resonant",
            Self::Crisp => "Crisp",
            Self::Bubble => "Bubble",
            Self::Arcade => "Arcade",
            Self::Spacebar => "Spacebar",
            Self::Aurora => "Aurora",
            Self::Voltage => "Voltage",
            Self::NuphyHalo75V2 => "NuPhy Halo75 V2",
            Self::LeobogHi75 => "LEOBOG HI75",
            Self::Uhk60 => "UHK 60",
            Self::Ps5Buttons => "PS5 Controller Buttons",
            Self::SteamDeckButtons => "Steam Deck Buttons",
            Self::ToggleSwitch => "Toggle Switches",
            Self::GadgetButtons => "Gadget Buttons",
            Self::ArcadeButtons => "Arcade Buttons",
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
            Self::Marble => "Rounded, resonant marble-like taps",
            Self::Rain => "Soft, fine-grained pattering",
            Self::Pop => "Short, punchy pop with a warm body",
            Self::Foam => "Quiet, heavily damped keystrokes",
            Self::Ceramic => "Bright, delicate ceramic chime",
            Self::Resonant => "Layered harmonics with a warm ring",
            Self::Crisp => "Fast, bright and sharply defined",
            Self::Bubble => "A playful, rising bubbly tone",
            Self::Arcade => "Retro square-wave inspired clicks",
            Self::Spacebar => "Deep, weighty spacebar thump",
            Self::Aurora => "Airy, shimmering glass-like tones",
            Self::Voltage => "Punchy electronic pulse with a sharp attack",
            Self::NuphyHalo75V2 => "Balanced, cushioned mechanical keystrokes with a bright top-out",
            Self::LeobogHi75 => "Deep, weighty keystrokes with a firm tactile clack",
            Self::Uhk60 => "Compact, crisp mechanical taps with a restrained resonance",
            Self::Ps5Buttons => "Short, clean controller-button chirps",
            Self::SteamDeckButtons => "Firm handheld-controller clicks with a muted return",
            Self::ToggleSwitch => "A deliberate two-stage mechanical toggle clack",
            Self::GadgetButtons => "Compact electronic button ticks with a bright transient",
            Self::ArcadeButtons => "Punchy arcade cabinet button snaps with a firm return",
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
            Self::Marble => SwitchProfile::Marble,
            Self::Rain => SwitchProfile::Rain,
            Self::Pop => SwitchProfile::Pop,
            Self::Foam => SwitchProfile::Foam,
            Self::Ceramic => SwitchProfile::Ceramic,
            Self::Resonant => SwitchProfile::Resonant,
            Self::Crisp => SwitchProfile::Crisp,
            Self::Bubble => SwitchProfile::Bubble,
            Self::Arcade => SwitchProfile::Arcade,
            Self::Spacebar => SwitchProfile::Spacebar,
            Self::Aurora => SwitchProfile::Aurora,
            Self::Voltage => SwitchProfile::Voltage,
            Self::NuphyHalo75V2 => SwitchProfile::NuphyHalo75V2,
            Self::LeobogHi75 => SwitchProfile::LeobogHi75,
            Self::Uhk60 => SwitchProfile::Uhk60,
            Self::Ps5Buttons => SwitchProfile::Ps5Buttons,
            Self::SteamDeckButtons => SwitchProfile::SteamDeckButtons,
            Self::ToggleSwitch => SwitchProfile::ToggleSwitch,
            Self::GadgetButtons => SwitchProfile::GadgetButtons,
            Self::ArcadeButtons => SwitchProfile::ArcadeButtons,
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
