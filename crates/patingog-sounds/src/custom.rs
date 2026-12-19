//! Validated, portable manifests for user-defined synthesized sound presets.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::str::FromStr;

use anyhow::{Context, Result, ensure};
use patingog_core::SwitchProfile;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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
            .map_err(anyhow::Error::msg)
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

/// Maximum number of licensed audio assets in an archive manifest.
pub const MAX_PACK_ASSETS: usize = 8;
/// Maximum size of one declared audio asset.
pub const MAX_PACK_ASSET_BYTES: u32 = 128 * 1024;
/// Maximum combined size of declared audio assets.
pub const MAX_PACK_TOTAL_BYTES: u32 = 512 * 1024;
/// Maximum duration of one declared audio asset.
pub const MAX_PACK_ASSET_DURATION_MS: u16 = 250;

/// The only audio encoding allowed by the first asset-bearing pack format.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundPackAssetFormat {
    WavPcm16Mono,
}

/// Caller-supplied metadata used to construct one validated audio asset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SoundPackAssetDescriptor {
    pub path: String,
    pub format: SoundPackAssetFormat,
    pub size_bytes: u32,
    pub duration_ms: u16,
    pub sample_rate_hz: u32,
    pub sha256: String,
    pub license: String,
    pub attribution: String,
    pub source: String,
}

/// Validated metadata for one audio asset in an asset-bearing pack.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SoundPackAsset {
    path: String,
    format: SoundPackAssetFormat,
    size_bytes: u32,
    duration_ms: u16,
    sample_rate_hz: u32,
    sha256: String,
    license: String,
    attribution: String,
    source: String,
}

impl SoundPackAsset {
    /// Creates a validated asset declaration from its metadata.
    pub fn new(descriptor: SoundPackAssetDescriptor) -> Result<Self> {
        let asset = Self {
            path: descriptor.path,
            format: descriptor.format,
            size_bytes: descriptor.size_bytes,
            duration_ms: descriptor.duration_ms,
            sample_rate_hz: descriptor.sample_rate_hz,
            sha256: descriptor.sha256,
            license: descriptor.license,
            attribution: descriptor.attribution,
            source: descriptor.source,
        };
        asset.validate()?;
        Ok(asset)
    }

    /// Validates a declared audio asset without opening or decoding its bytes.
    pub fn validate(&self) -> Result<()> {
        let mut components = self.path.split('/');
        let directory = components.next().unwrap_or_default();
        let filename = components.next().unwrap_or_default();
        let stem = filename.strip_suffix(".wav").unwrap_or_default();
        ensure!(
            directory == "assets"
                && !stem.is_empty()
                && components.next().is_none()
                && stem.bytes().all(|byte| {
                    byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || byte == b'-'
                        || byte == b'_'
                })
                && !filename.starts_with('.'),
            "asset path must be assets/<lowercase-name>.wav"
        );
        ensure!(
            self.size_bytes > 0 && self.size_bytes <= MAX_PACK_ASSET_BYTES,
            "asset size must be between 1 byte and 128 KiB"
        );
        ensure!(
            self.duration_ms > 0 && self.duration_ms <= MAX_PACK_ASSET_DURATION_MS,
            "asset duration must be between 1 and 250 ms"
        );
        ensure!(
            (8_000..=192_000).contains(&self.sample_rate_hz),
            "asset sample rate must be between 8 kHz and 192 kHz"
        );
        let minimum_pcm_bytes = self
            .sample_rate_hz
            .checked_mul(u32::from(self.duration_ms))
            .and_then(|samples_ms| samples_ms.checked_mul(2))
            .context("asset duration and sample rate overflowed")?
            / 1_000
            + 44;
        ensure!(
            self.size_bytes >= minimum_pcm_bytes,
            "declared WAV size is too small for its duration and sample rate"
        );
        ensure!(
            self.sha256.len() == 64
                && self
                    .sha256
                    .bytes()
                    .all(|byte| { byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase() }),
            "asset SHA-256 must be 64 lowercase hexadecimal characters"
        );
        ensure!(
            !self.license.trim().is_empty()
                && self.license.len() <= 80
                && self
                    .license
                    .chars()
                    .all(|character| !character.is_control()),
            "asset license must contain 1-80 non-control bytes"
        );
        ensure!(
            !self.attribution.trim().is_empty()
                && self.attribution.len() <= 160
                && self
                    .attribution
                    .chars()
                    .all(|character| !character.is_control()),
            "asset attribution must contain 1-160 non-control bytes"
        );
        ensure!(
            !self.source.trim().is_empty()
                && self.source.len() <= 256
                && self.source.chars().all(|character| !character.is_control()),
            "asset source/provenance must contain 1-256 non-control bytes"
        );
        match self.format {
            SoundPackAssetFormat::WavPcm16Mono => Ok(()),
        }
    }

    /// Validates actual WAV bytes against this asset's declared PCM metadata.
    ///
    /// This checks the RIFF structure, PCM16 mono format, sample rate, duration,
    /// and exact byte length, and verifies the declared SHA-256 digest.
    pub fn validate_wav_bytes(&self, bytes: &[u8]) -> Result<()> {
        self.validate()?;
        ensure!(
            bytes.len() == self.size_bytes as usize,
            "WAV byte length does not match the manifest"
        );
        ensure!(
            bytes.len() >= 44 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
            "asset is not a valid RIFF/WAVE file"
        );

        let riff_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        ensure!(
            usize::try_from(riff_size)
                .ok()
                .and_then(|size| size.checked_add(8))
                == Some(bytes.len()),
            "WAV RIFF size does not match the actual file length"
        );

        let mut offset = 12_usize;
        let mut format_chunk = None;
        let mut data_chunk = None;
        while offset < bytes.len() {
            ensure!(
                bytes.len() - offset >= 8,
                "WAV contains a truncated chunk header"
            );
            let chunk_size = u32::from_le_bytes([
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
            ]) as usize;
            let chunk_start = offset + 8;
            let chunk_end = chunk_start
                .checked_add(chunk_size)
                .context("WAV chunk size overflowed")?;
            ensure!(
                chunk_end <= bytes.len(),
                "WAV chunk exceeds the file length"
            );

            match &bytes[offset..offset + 4] {
                b"fmt " => {
                    ensure!(
                        format_chunk.is_none(),
                        "WAV contains duplicate format chunks"
                    );
                    format_chunk = Some(&bytes[chunk_start..chunk_end]);
                }
                b"data" => {
                    ensure!(data_chunk.is_none(), "WAV contains duplicate data chunks");
                    data_chunk = Some(&bytes[chunk_start..chunk_end]);
                }
                _ => {}
            }

            offset = chunk_end
                .checked_add(chunk_size % 2)
                .context("WAV chunk padding overflowed")?;
            ensure!(
                offset <= bytes.len(),
                "WAV chunk padding exceeds the file length"
            );
        }
        ensure!(offset == bytes.len(), "WAV contains trailing bytes");

        let format = format_chunk.context("WAV is missing its format chunk")?;
        ensure!(format.len() == 16, "WAV format chunk must be 16 bytes");
        let audio_format = u16::from_le_bytes([format[0], format[1]]);
        let channels = u16::from_le_bytes([format[2], format[3]]);
        let sample_rate = u32::from_le_bytes([format[4], format[5], format[6], format[7]]);
        let byte_rate = u32::from_le_bytes([format[8], format[9], format[10], format[11]]);
        let block_align = u16::from_le_bytes([format[12], format[13]]);
        let bits_per_sample = u16::from_le_bytes([format[14], format[15]]);
        ensure!(
            audio_format == 1
                && channels == 1
                && sample_rate == self.sample_rate_hz
                && byte_rate == sample_rate.saturating_mul(2)
                && block_align == 2
                && bits_per_sample == 16,
            "WAV must be mono PCM16 at the declared sample rate"
        );

        let data = data_chunk.context("WAV is missing its data chunk")?;
        ensure!(
            !data.is_empty() && data.len() % 2 == 0,
            "WAV PCM16 data must contain a non-empty whole number of samples"
        );
        let sample_count =
            u64::try_from(data.len() / 2).context("WAV sample count is out of range")?;
        let duration_ms = sample_count
            .checked_mul(1_000)
            .and_then(|duration| duration.checked_add(u64::from(sample_rate) / 2))
            .context("WAV duration calculation overflowed")?
            / u64::from(sample_rate);
        ensure!(
            duration_ms.abs_diff(u64::from(self.duration_ms)) <= 1,
            "WAV duration does not match the manifest"
        );

        let digest = format!("{:x}", Sha256::digest(bytes));
        ensure!(
            digest == self.sha256,
            "WAV SHA-256 digest does not match the manifest"
        );
        Ok(())
    }

    /// Decodes validated mono PCM16 WAV bytes into normalized floating-point samples.
    ///
    /// Validation and allocation happen before playback; callers must not invoke
    /// this method from the real-time audio callback.
    pub fn decode_pcm16_mono_wav(&self, bytes: &[u8]) -> Result<Vec<f32>> {
        self.validate_wav_bytes(bytes)?;

        let mut offset = 12_usize;
        while offset < bytes.len() {
            let chunk_size = u32::from_le_bytes([
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
            ]) as usize;
            let chunk_start = offset
                .checked_add(8)
                .context("WAV chunk offset overflowed")?;
            let chunk_end = chunk_start
                .checked_add(chunk_size)
                .context("WAV chunk size overflowed")?;

            if &bytes[offset..offset + 4] == b"data" {
                let data = bytes
                    .get(chunk_start..chunk_end)
                    .context("validated WAV data chunk is unavailable")?;
                let mut samples = Vec::with_capacity(data.len() / 2);
                for sample in data.as_chunks::<2>().0 {
                    let value = i16::from_le_bytes([sample[0], sample[1]]);
                    samples.push(f32::from(value) / 32_768.0);
                }
                return Ok(samples);
            }

            offset = chunk_end
                .checked_add(chunk_size % 2)
                .context("WAV chunk padding overflowed")?;
        }

        anyhow::bail!("validated WAV is missing its data chunk")
    }

    /// Returns the archive-relative asset path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the required license identifier or license description.
    #[must_use]
    pub fn license(&self) -> &str {
        &self.license
    }

    /// Returns the asset attribution.
    #[must_use]
    pub fn attribution(&self) -> &str {
        &self.attribution
    }

    /// Returns the declared asset byte length.
    #[must_use]
    pub const fn size_bytes(&self) -> u32 {
        self.size_bytes
    }

    /// Returns the declared duration in milliseconds.
    #[must_use]
    pub const fn duration_ms(&self) -> u16 {
        self.duration_ms
    }

    /// Returns the declared PCM sample rate in hertz.
    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    /// Returns the declared lowercase SHA-256 digest.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// Returns the declared audio encoding.
    #[must_use]
    pub const fn format(&self) -> SoundPackAssetFormat {
        self.format
    }

    /// Returns the source/provenance reference without fetching it.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
}

/// Version 2 manifest for a sound pack containing licensed audio assets.
///
/// This type validates metadata only. Archive extraction and WAV decoding are
/// separate operations and must enforce the same limits on actual file bytes.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SoundPackArchiveManifest {
    version: u32,
    id: String,
    name: String,
    description: String,
    profile: String,
    assets: Vec<SoundPackAsset>,
}

impl SoundPackArchiveManifest {
    /// Creates a validated version 2 manifest for licensed audio assets.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        description: impl Into<String>,
        profile: SwitchProfile,
        assets: Vec<SoundPackAsset>,
    ) -> Result<Self> {
        let manifest = Self {
            version: 2,
            id: id.into(),
            name: name.into(),
            description: description.into(),
            profile: profile.as_str().to_string(),
            assets,
        };
        manifest.validate()?;
        Ok(manifest)
    }

    /// Parses and validates a version 2 asset-bearing manifest.
    pub fn parse(json: &str) -> Result<Self> {
        ensure!(
            json.len() <= MAX_MANIFEST_BYTES,
            "sound-pack manifest exceeds the 16 KiB limit"
        );
        let manifest: Self = serde_json::from_str(json)
            .context("could not parse sound-pack archive manifest JSON")?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validates all pack metadata and enforces aggregate asset limits.
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == 2,
            "unsupported sound-pack archive manifest version: {}",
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
        SwitchProfile::from_str(&self.profile)
            .context("sound-pack profile is not supported by this PATINGOG version")?;
        ensure!(
            !self.assets.is_empty() && self.assets.len() <= MAX_PACK_ASSETS,
            "pack must contain 1-8 audio assets"
        );

        let mut total_bytes = 0_u32;
        for (index, asset) in self.assets.iter().enumerate() {
            asset
                .validate()
                .with_context(|| format!("invalid sound-pack asset {index}"))?;
            ensure!(
                !self.assets[..index]
                    .iter()
                    .any(|previous| previous.path == asset.path),
                "sound-pack asset paths must be unique"
            );
            total_bytes = total_bytes
                .checked_add(asset.size_bytes)
                .context("sound-pack asset size total overflowed")?;
        }
        ensure!(
            total_bytes <= MAX_PACK_TOTAL_BYTES,
            "combined sound-pack assets exceed 512 KiB"
        );
        Ok(())
    }

    /// Returns the stable pack ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the pack description.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns the validated built-in synthesis profile.
    pub fn audio_profile(&self) -> Result<SwitchProfile> {
        SwitchProfile::from_str(&self.profile)
            .context("sound-pack profile is not supported by this PATINGOG version")
    }

    /// Returns the validated asset metadata.
    #[must_use]
    pub fn assets(&self) -> &[SoundPackAsset] {
        &self.assets
    }

    /// Returns the exact press/release WAV pair for this pack.
    ///
    /// Asset roles are selected by the stable pack ID rather than asset order.
    /// Missing pair members fail closed and never fall back to a guessed path.
    pub fn sample_pair(&self) -> Result<(&SoundPackAsset, &SoundPackAsset)> {
        let down_path = format!("assets/{}-down.wav", self.id);
        let up_path = format!("assets/{}-up.wav", self.id);
        let down = self.assets.iter().find(|asset| asset.path() == down_path);
        let up = self.assets.iter().find(|asset| asset.path() == up_path);
        ensure!(
            self.assets
                .iter()
                .filter(|asset| asset.path() == down_path)
                .count()
                == 1,
            "sound pack must contain exactly one {down_path} press asset"
        );
        ensure!(
            self.assets
                .iter()
                .filter(|asset| asset.path() == up_path)
                .count()
                == 1,
            "sound pack must contain exactly one {up_path} release asset"
        );
        let down = down.context("sound-pack press asset is missing")?;
        let up = up.context("sound-pack release asset is missing")?;
        Ok((down, up))
    }
}

#[cfg(test)]
mod tests {
    use super::{CustomSoundPack, MANIFEST_VERSION, MAX_MANIFEST_BYTES};
    use sha2::{Digest, Sha256};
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

    const VALID_ASSET_MANIFEST: &str = r#"{
        "version": 2,
        "id": "licensed-thock",
        "name": "Licensed Thock",
        "description": "A pack with one licensed sample",
        "profile": "thock",
        "assets": [{
            "path": "assets/thock-press.wav",
            "format": "wav_pcm16_mono",
            "size_bytes": 12000,
            "duration_ms": 120,
            "sample_rate_hz": 48000,
            "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "license": "CC-BY-4.0",
            "attribution": "Recorded by Example Contributor",
            "source": "https://example.invalid/recording"
        }]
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

    #[test]
    fn validates_asset_manifest_with_license_and_provenance() -> anyhow::Result<()> {
        let manifest = super::SoundPackArchiveManifest::parse(VALID_ASSET_MANIFEST)?;
        assert_eq!(manifest.id(), "licensed-thock");
        assert_eq!(manifest.assets().len(), 1);
        assert_eq!(manifest.name(), "Licensed Thock");
        assert_eq!(manifest.description(), "A pack with one licensed sample");
        assert_eq!(manifest.audio_profile()?.as_str(), "thock");
        assert_eq!(manifest.assets()[0].license(), "CC-BY-4.0");
        assert_eq!(
            manifest.assets()[0].attribution(),
            "Recorded by Example Contributor"
        );
        assert_eq!(
            manifest.assets()[0].source(),
            "https://example.invalid/recording"
        );
        assert_eq!(manifest.assets()[0].path(), "assets/thock-press.wav");
        assert_eq!(
            manifest.assets()[0].format(),
            super::SoundPackAssetFormat::WavPcm16Mono
        );
        assert_eq!(manifest.assets()[0].size_bytes(), 12_000);
        assert_eq!(manifest.assets()[0].duration_ms(), 120);
        assert_eq!(manifest.assets()[0].sample_rate_hz(), 48_000);
        assert_eq!(
            manifest.assets()[0].sha256(),
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
        Ok(())
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn sample_asset(path: &str, bytes: &[u8]) -> anyhow::Result<super::SoundPackAsset> {
        super::SoundPackAsset::new(super::SoundPackAssetDescriptor {
            path: path.to_string(),
            format: super::SoundPackAssetFormat::WavPcm16Mono,
            size_bytes: u32::try_from(bytes.len())?,
            duration_ms: 120,
            sample_rate_hz: 8_000,
            sha256: sha256_hex(bytes),
            license: "CC-BY-4.0".to_string(),
            attribution: "Recorded by Example Contributor".to_string(),
            source: "https://example.invalid/recording".to_string(),
        })
    }

    #[test]
    fn resolves_exact_down_up_pair_independent_of_manifest_order() -> anyhow::Result<()> {
        let bytes = valid_pcm16_wav();
        let up = sample_asset("assets/licensed-thock-up.wav", &bytes)?;
        let down = sample_asset("assets/licensed-thock-down.wav", &bytes)?;
        let manifest = super::SoundPackArchiveManifest::new(
            "licensed-thock",
            "Licensed Thock",
            "A pack with one licensed press and release pair",
            patingog_core::SwitchProfile::Thock,
            vec![up, down],
        )?;
        let (press, release) = manifest.sample_pair()?;
        assert_eq!(press.path(), "assets/licensed-thock-down.wav");
        assert_eq!(release.path(), "assets/licensed-thock-up.wav");
        Ok(())
    }

    #[test]
    fn rejects_a_manifest_with_only_one_sample_role() -> anyhow::Result<()> {
        let bytes = valid_pcm16_wav();
        let down = sample_asset("assets/licensed-thock-down.wav", &bytes)?;
        let manifest = super::SoundPackArchiveManifest::new(
            "licensed-thock",
            "Licensed Thock",
            "An incomplete licensed pack",
            patingog_core::SwitchProfile::Thock,
            vec![down],
        )?;
        assert!(manifest.sample_pair().is_err());
        Ok(())
    }

    fn valid_pcm16_wav() -> Vec<u8> {
        const SAMPLE_RATE: u32 = 8_000;
        const SAMPLE_COUNT: u32 = 960;
        const DATA_BYTES: u32 = SAMPLE_COUNT * 2;
        let mut bytes = Vec::with_capacity(44 + DATA_BYTES as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + DATA_BYTES).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        bytes.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&DATA_BYTES.to_le_bytes());
        bytes.resize(44 + DATA_BYTES as usize, 0);
        bytes
    }

    #[test]
    fn validates_actual_pcm16_wav_bytes() -> anyhow::Result<()> {
        let wav = valid_pcm16_wav();
        let json = VALID_ASSET_MANIFEST
            .replace(
                "\"size_bytes\": 12000",
                &format!("\"size_bytes\": {}", wav.len()),
            )
            .replace("\"sample_rate_hz\": 48000", "\"sample_rate_hz\": 8000")
            .replace(
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                &sha256_hex(&wav),
            );
        let manifest = super::SoundPackArchiveManifest::parse(&json)?;
        manifest.assets()[0].validate_wav_bytes(&wav)?;
        Ok(())
    }

    #[test]
    fn rejects_actual_wav_bytes_with_a_mismatched_sha256() -> anyhow::Result<()> {
        let wav = valid_pcm16_wav();
        let json = VALID_ASSET_MANIFEST
            .replace(
                "\"size_bytes\": 12000",
                &format!("\"size_bytes\": {}", wav.len()),
            )
            .replace("\"sample_rate_hz\": 48000", "\"sample_rate_hz\": 8000");
        let manifest = super::SoundPackArchiveManifest::parse(&json)?;
        assert!(manifest.assets()[0].validate_wav_bytes(&wav).is_err());
        Ok(())
    }

    #[test]
    fn rejects_wav_bytes_with_wrong_size_format_or_duration() -> anyhow::Result<()> {
        let wav = valid_pcm16_wav();
        let json = VALID_ASSET_MANIFEST
            .replace(
                "\"size_bytes\": 12000",
                &format!("\"size_bytes\": {}", wav.len()),
            )
            .replace("\"sample_rate_hz\": 48000", "\"sample_rate_hz\": 8000")
            .replace(
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                &sha256_hex(&wav),
            );
        let manifest = super::SoundPackArchiveManifest::parse(&json)?;
        let asset = &manifest.assets()[0];

        assert!(asset.validate_wav_bytes(&wav[..wav.len() - 1]).is_err());

        let mut invalid_format = wav.clone();
        invalid_format[20] = 3;
        assert!(
            asset_for_wav(&invalid_format)?
                .validate_wav_bytes(&invalid_format)
                .is_err()
        );

        let wrong_duration = VALID_ASSET_MANIFEST
            .replace(
                "\"size_bytes\": 12000",
                &format!("\"size_bytes\": {}", wav.len()),
            )
            .replace("\"sample_rate_hz\": 48000", "\"sample_rate_hz\": 8000")
            .replace(
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                &sha256_hex(&wav),
            )
            .replace("\"duration_ms\": 120", "\"duration_ms\": 118");
        let wrong_duration_manifest = super::SoundPackArchiveManifest::parse(&wrong_duration)?;
        assert!(
            wrong_duration_manifest.assets()[0]
                .validate_wav_bytes(&wav)
                .is_err()
        );
        Ok(())
    }

    fn asset_for_wav(wav: &[u8]) -> anyhow::Result<super::SoundPackAsset> {
        let json = VALID_ASSET_MANIFEST
            .replace(
                r#""size_bytes": 12000"#,
                &format!(r#""size_bytes": {}"#, wav.len()),
            )
            .replace(r#""sample_rate_hz": 48000"#, r#""sample_rate_hz": 8000"#)
            .replace(
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                &sha256_hex(wav),
            );
        let manifest = super::SoundPackArchiveManifest::parse(&json)?;
        manifest
            .assets()
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("test manifest must contain an asset"))
    }

    fn update_riff_size(wav: &mut [u8]) -> anyhow::Result<()> {
        let size = u32::try_from(wav.len().saturating_sub(8))?;
        wav[4..8].copy_from_slice(&size.to_le_bytes());
        Ok(())
    }

    #[test]
    fn rejects_malformed_wav_chunk_layouts() -> anyhow::Result<()> {
        let valid = valid_pcm16_wav();

        let mut truncated_header = valid.clone();
        truncated_header.extend_from_slice(b"JUNK");
        update_riff_size(&mut truncated_header)?;
        assert!(
            asset_for_wav(&truncated_header)?
                .validate_wav_bytes(&truncated_header)
                .is_err()
        );

        let mut oversized_chunk = valid.clone();
        oversized_chunk.extend_from_slice(b"JUNK");
        oversized_chunk.extend_from_slice(&16_u32.to_le_bytes());
        oversized_chunk.push(0);
        update_riff_size(&mut oversized_chunk)?;
        assert!(
            asset_for_wav(&oversized_chunk)?
                .validate_wav_bytes(&oversized_chunk)
                .is_err()
        );

        let mut missing_padding = valid.clone();
        missing_padding.extend_from_slice(b"JUNK");
        missing_padding.extend_from_slice(&1_u32.to_le_bytes());
        missing_padding.push(0);
        update_riff_size(&mut missing_padding)?;
        assert!(
            asset_for_wav(&missing_padding)?
                .validate_wav_bytes(&missing_padding)
                .is_err()
        );

        let mut duplicate_format = valid.clone();
        duplicate_format.extend_from_slice(b"fmt ");
        duplicate_format.extend_from_slice(&16_u32.to_le_bytes());
        duplicate_format.extend_from_slice(&valid[20..36]);
        update_riff_size(&mut duplicate_format)?;
        assert!(
            asset_for_wav(&duplicate_format)?
                .validate_wav_bytes(&duplicate_format)
                .is_err()
        );

        let mut duplicate_data = valid.clone();
        duplicate_data.extend_from_slice(b"data");
        duplicate_data.extend_from_slice(&2_u32.to_le_bytes());
        duplicate_data.extend_from_slice(&[0, 0]);
        update_riff_size(&mut duplicate_data)?;
        assert!(
            asset_for_wav(&duplicate_data)?
                .validate_wav_bytes(&duplicate_data)
                .is_err()
        );

        let mut missing_format = valid.clone();
        missing_format[12..16].copy_from_slice(b"JUNK");
        assert!(
            asset_for_wav(&missing_format)?
                .validate_wav_bytes(&missing_format)
                .is_err()
        );

        let mut missing_data = valid;
        missing_data[36..40].copy_from_slice(b"JUNK");
        assert!(
            asset_for_wav(&missing_data)?
                .validate_wav_bytes(&missing_data)
                .is_err()
        );

        Ok(())
    }

    #[test]
    fn rejects_wav_with_inconsistent_riff_and_pcm_headers() -> anyhow::Result<()> {
        let valid = valid_pcm16_wav();

        let mut wrong_riff_size = valid.clone();
        wrong_riff_size[4] ^= 1;
        assert!(
            asset_for_wav(&wrong_riff_size)?
                .validate_wav_bytes(&wrong_riff_size)
                .is_err()
        );

        let mut wrong_byte_rate = valid.clone();
        wrong_byte_rate[28] ^= 1;
        assert!(
            asset_for_wav(&wrong_byte_rate)?
                .validate_wav_bytes(&wrong_byte_rate)
                .is_err()
        );

        let mut wrong_channels = valid.clone();
        wrong_channels[22] = 2;
        assert!(
            asset_for_wav(&wrong_channels)?
                .validate_wav_bytes(&wrong_channels)
                .is_err()
        );

        let mut wrong_bit_depth = valid;
        wrong_bit_depth[34] = 8;
        assert!(
            asset_for_wav(&wrong_bit_depth)?
                .validate_wav_bytes(&wrong_bit_depth)
                .is_err()
        );

        Ok(())
    }

    #[test]
    fn rejects_asset_path_traversal_and_absolute_paths() {
        for unsafe_path in [
            "../escape.wav",
            "assets/../../escape.wav",
            "/assets/press.wav",
            "assets\\\\press.wav",
            "assets/Press.wav",
        ] {
            let json = VALID_ASSET_MANIFEST.replace("assets/thock-press.wav", unsafe_path);
            assert!(super::SoundPackArchiveManifest::parse(&json).is_err());
        }
    }

    #[test]
    fn rejects_missing_license_invalid_digest_and_oversized_assets() {
        let missing_license = VALID_ASSET_MANIFEST.replace("CC-BY-4.0", " ");
        assert!(super::SoundPackArchiveManifest::parse(&missing_license).is_err());

        let invalid_digest = VALID_ASSET_MANIFEST.replace(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        );
        assert!(super::SoundPackArchiveManifest::parse(&invalid_digest).is_err());

        let oversized =
            VALID_ASSET_MANIFEST.replace("\"size_bytes\": 12000", "\"size_bytes\": 131073");
        assert!(super::SoundPackArchiveManifest::parse(&oversized).is_err());
    }

    #[test]
    fn rejects_duplicate_asset_paths_and_unknown_archive_versions() {
        let duplicated = VALID_ASSET_MANIFEST.replace(
            "}]",
            r#"}, {"path":"assets/thock-press.wav","format":"wav_pcm16_mono","size_bytes":12000,"duration_ms":120,"sample_rate_hz":48000,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","license":"CC-BY-4.0","attribution":"Contributor","source":"original"}]"#,
        );
        assert!(super::SoundPackArchiveManifest::parse(&duplicated).is_err());
        let unknown_version = VALID_ASSET_MANIFEST.replace("\"version\": 2", "\"version\": 3");
        assert!(super::SoundPackArchiveManifest::parse(&unknown_version).is_err());
    }

    #[test]
    fn rejects_aggregate_asset_size_above_pack_limit() -> anyhow::Result<()> {
        let mut manifest: serde_json::Value = serde_json::from_str(VALID_ASSET_MANIFEST)?;
        let assets = manifest
            .get_mut("assets")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or_else(|| anyhow::anyhow!("asset manifest must contain an array"))?;
        let template = assets
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("asset manifest must contain an asset"))?;
        assets.clear();

        for index in 0..5 {
            let mut asset = template.clone();
            asset["path"] = serde_json::Value::String(format!("assets/sample-{index}.wav"));
            asset["size_bytes"] = serde_json::Value::from(super::MAX_PACK_ASSET_BYTES);
            assets.push(asset);
        }

        let json = serde_json::to_string(&manifest)?;
        assert!(super::SoundPackArchiveManifest::parse(&json).is_err());
        Ok(())
    }

    #[test]
    fn rejects_invalid_asset_format_duration_rate_and_required_metadata() {
        for (from, to) in [
            ("\"format\": \"wav_pcm16_mono\"", "\"format\": \"mp3\""),
            ("\"duration_ms\": 120", "\"duration_ms\": 0"),
            ("\"sample_rate_hz\": 48000", "\"sample_rate_hz\": 7999"),
            ("\"size_bytes\": 12000", "\"size_bytes\": 0"),
            (
                "\"attribution\": \"Recorded by Example Contributor\"",
                "\"attribution\": \" \"",
            ),
            (
                "\"source\": \"https://example.invalid/recording\"",
                "\"source\": \" \"",
            ),
        ] {
            let json = VALID_ASSET_MANIFEST.replace(from, to);
            assert!(
                super::SoundPackArchiveManifest::parse(&json).is_err(),
                "manifest unexpectedly accepted replacement: {to}"
            );
        }
    }
}
