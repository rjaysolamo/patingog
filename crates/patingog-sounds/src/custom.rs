//! Validated, portable manifests for user-defined synthesized sound presets.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::str::FromStr;

use anyhow::{Context, Result, ensure};
use patingog_core::SwitchProfile;
use serde::{Deserialize, Serialize};

/// Current custom sound-pack manifest format version.
pub const MANIFEST_VERSION: u32 = 1;
/// Maximum accepted JSON manifest size.
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024;

/// A user-defined name and description for one built-in synthesis profile.
///
/// This first manifest version intentionally references a built-in synthesis
/// profile instead of loading arbitrary audio files. This keeps playback
/// bounded and avoids untrusted media decoders in the audio path.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CustomSoundPack {
    version: u32,
    id: String,
    name: String,
    description: String,
    profile: String,
}

impl CustomSoundPack {
    /// Creates a validated user-named preset from a built-in synthesis profile.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        description: impl Into<String>,
        profile: SwitchProfile,
    ) -> Result<Self> {
        let pack = Self {
            version: MANIFEST_VERSION,
            id: id.into(),
            name: name.into(),
            description: description.into(),
            profile: profile.as_str().to_string(),
        };
        pack.validate()?;
        Ok(pack)
    }

    /// Parses and validates a JSON sound-pack manifest.
    pub fn parse(json: &str) -> Result<Self> {
        ensure!(
            json.len() <= MAX_MANIFEST_BYTES,
            "sound-pack manifest exceeds the 16 KiB limit"
        );
        let pack: Self =
            serde_json::from_str(json).context("could not parse sound-pack manifest JSON")?;
        pack.validate()?;
        Ok(pack)
    }

    /// Reads a regular manifest file with a bounded size.
    pub fn read(path: &Path) -> Result<Self> {
        let metadata = fs::symlink_metadata(path)
            .with_context(|| format!("could not inspect {}", path.display()))?;
        ensure!(
            metadata.file_type().is_file(),
            "sound-pack manifest must be a regular file"
        );
        ensure!(
            metadata.len() <= MAX_MANIFEST_BYTES as u64,
            "sound-pack manifest exceeds the 16 KiB limit"
        );

        let mut file =
            fs::File::open(path).with_context(|| format!("could not open {}", path.display()))?;
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        (&mut file)
            .take((MAX_MANIFEST_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .with_context(|| format!("could not read {}", path.display()))?;
        ensure!(
            bytes.len() <= MAX_MANIFEST_BYTES,
            "sound-pack manifest exceeds the 16 KiB limit"
        );
        let json = std::str::from_utf8(&bytes).context("manifest must be valid UTF-8")?;
        Self::parse(json)
    }

    /// Writes a manifest to a new file and refuses to overwrite an existing path.
    pub fn write_new(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let json =
            serde_json::to_vec_pretty(self).context("could not serialize sound-pack manifest")?;
        ensure!(
            json.len() <= MAX_MANIFEST_BYTES,
            "serialized sound-pack manifest exceeds the 16 KiB limit"
        );

        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .with_context(|| format!("could not create {}", path.display()))?;
        if let Err(error) = file.write_all(&json).and_then(|()| file.sync_all()) {
            drop(file);
            fs::remove_file(path)
                .with_context(|| format!("could not remove incomplete {}", path.display()))?;
            return Err(error).with_context(|| format!("could not write {}", path.display()));
        }
        Ok(())
    }

    /// Returns the stable, validated pack identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the short description.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns the synthesis profile referenced by this pack.
    pub fn audio_profile(&self) -> Result<SwitchProfile> {
        SwitchProfile::from_str(&self.profile)
            .context("sound-pack profile is not supported by this PATINGOG version")
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.version == MANIFEST_VERSION,
            "unsupported sound-pack manifest version: {}",
            self.version
        );
        ensure!(
            !self.id.is_empty()
                && self.id.len() <= 48
                && self.id.bytes().all(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                })
                && self.id.as_bytes()[0].is_ascii_lowercase()
                && (self.id.as_bytes()[self.id.len() - 1].is_ascii_lowercase()
                    || self.id.as_bytes()[self.id.len() - 1].is_ascii_digit()),
            "pack id must be 1-48 lowercase ASCII letters or digits, with internal hyphens"
        );
        ensure!(
            !self.name.trim().is_empty() && self.name.len() <= 64,
            "pack name must contain 1-64 bytes"
        );
        ensure!(
            self.name.chars().all(|character| !character.is_control()),
            "pack name must not contain control characters"
        );
        ensure!(
            !self.description.trim().is_empty() && self.description.len() <= 160,
            "pack description must contain 1-160 bytes"
        );
        ensure!(
            self.description
                .chars()
                .all(|character| !character.is_control()),
            "pack description must not contain control characters"
        );
        self.audio_profile()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{CustomSoundPack, MANIFEST_VERSION, MAX_MANIFEST_BYTES};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    const VALID: &str = r#"{
        "version": 1,
        "id": "warm-thock",
        "name": "Warm Thock",
        "description": "A user-named thock preset",
        "profile": "thock"
    }"#;

    fn temporary_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        std::env::temp_dir().join(format!("patingog-pack-{nonce}.json"))
    }

    #[test]
    fn parses_valid_manifest_and_resolves_profile() -> anyhow::Result<()> {
        let pack = CustomSoundPack::parse(VALID)?;
        assert_eq!(pack.id(), "warm-thock");
        assert_eq!(pack.name(), "Warm Thock");
        assert_eq!(pack.audio_profile()?.as_str(), "thock");
        Ok(())
    }

    #[test]
    fn creates_a_named_preset_from_a_builtin_profile() -> anyhow::Result<()> {
        let pack = CustomSoundPack::new(
            "soft-linear",
            "Soft Linear",
            "A user-named linear preset",
            patingog_core::SwitchProfile::Linear,
        )?;
        assert_eq!(pack.audio_profile()?.as_str(), "linear");
        Ok(())
    }

    #[test]
    fn rejects_unknown_fields_and_unsupported_versions() {
        let unknown = VALID.replace(
            "\"profile\": \"thock\"",
            "\"profile\": \"thock\", \"asset_path\": \"../../escape.wav\"",
        );
        assert!(CustomSoundPack::parse(&unknown).is_err());
        let unsupported = VALID.replace(
            &format!("\"version\": {MANIFEST_VERSION}"),
            "\"version\": 99",
        );
        assert!(CustomSoundPack::parse(&unsupported).is_err());
    }

    #[test]
    fn rejects_unsafe_ids_and_unknown_profiles() {
        let traversal = VALID.replace("warm-thock", "../outside");
        assert!(CustomSoundPack::parse(&traversal).is_err());
        let unknown_profile = VALID.replace("\"thock\"", "\"unknown\"");
        assert!(CustomSoundPack::parse(&unknown_profile).is_err());
    }

    #[test]
    fn rejects_oversized_manifest() {
        assert!(CustomSoundPack::parse(&" ".repeat(MAX_MANIFEST_BYTES + 1)).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_manifest_files() -> anyhow::Result<()> {
        use std::os::unix::fs::symlink;

        let target = temporary_path();
        let link = temporary_path();
        fs::write(&target, VALID)?;
        symlink(&target, &link)?;

        assert!(CustomSoundPack::read(&link).is_err());

        fs::remove_file(link)?;
        fs::remove_file(target)?;
        Ok(())
    }

    #[test]
    fn writes_new_file_and_refuses_to_overwrite() -> anyhow::Result<()> {
        let path = temporary_path();
        let pack = CustomSoundPack::parse(VALID)?;
        pack.write_new(&path)?;
        assert_eq!(CustomSoundPack::read(&path)?, pack);
        assert!(pack.write_new(&path).is_err());
        fs::remove_file(path)?;
        Ok(())
    }
}
