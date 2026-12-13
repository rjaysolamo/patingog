//! Bounded in-memory ZIP codec for validated user sound packs.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};

use anyhow::{Context, Result, ensure};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::{
    MAX_MANIFEST_BYTES, MAX_PACK_ASSET_BYTES, MAX_PACK_ASSETS, SoundPackArchiveManifest,
};

/// Maximum accepted compressed ZIP archive size.
pub const MAX_SOUND_PACK_ARCHIVE_BYTES: usize = 1024 * 1024;
/// Maximum number of files: one manifest and up to eight WAV assets.
pub const MAX_SOUND_PACK_ARCHIVE_ENTRIES: usize = MAX_PACK_ASSETS + 1;

/// One archive-relative asset and its in-memory WAV bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SoundPackArchiveAsset {
    path: String,
    bytes: Vec<u8>,
}

impl SoundPackArchiveAsset {
    /// Creates an in-memory archive asset. The manifest validates its path and bytes.
    #[must_use]
    pub fn new(path: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            path: path.into(),
            bytes,
        }
    }

    /// Returns the archive-relative asset path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the WAV bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// A fully validated archive held in memory without filesystem extraction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedSoundPackArchive {
    manifest: SoundPackArchiveManifest,
    assets: Vec<SoundPackArchiveAsset>,
}

impl ImportedSoundPackArchive {
    /// Returns the validated version 2 manifest.
    #[must_use]
    pub fn manifest(&self) -> &SoundPackArchiveManifest {
        &self.manifest
    }

    /// Returns assets in the same order as the manifest declarations.
    #[must_use]
    pub fn assets(&self) -> &[SoundPackArchiveAsset] {
        &self.assets
    }
}

/// Exports a validated manifest and its WAV assets as an uncompressed ZIP archive.
///
/// The archive contains only `manifest.json` and the exact asset paths declared
/// by the manifest. WAV bytes are checked for PCM structure and SHA-256 before
/// any archive is returned.
pub fn export_archive(
    manifest: &SoundPackArchiveManifest,
    assets: &[SoundPackArchiveAsset],
) -> Result<Vec<u8>> {
    manifest.validate()?;
    ensure!(
        assets.len() == manifest.assets().len(),
        "archive asset count does not match the manifest"
    );

    let mut supplied = HashMap::with_capacity(assets.len());
    for asset in assets {
        ensure!(
            supplied.insert(asset.path(), asset.bytes()).is_none(),
            "archive asset paths must be unique"
        );
    }

    let manifest_bytes =
        serde_json::to_vec(manifest).context("could not serialize sound-pack archive manifest")?;
    ensure!(
        manifest_bytes.len() <= MAX_MANIFEST_BYTES,
        "serialized sound-pack manifest exceeds the 16 KiB limit"
    );

    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o644);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));

    writer
        .start_file("manifest.json", options)
        .context("could not add sound-pack manifest to ZIP archive")?;
    writer
        .write_all(&manifest_bytes)
        .context("could not write sound-pack manifest to ZIP archive")?;

    for declared in manifest.assets() {
        let bytes = supplied
            .get(declared.path())
            .with_context(|| format!("archive is missing declared asset {}", declared.path()))?;
        declared
            .validate_wav_bytes(bytes)
            .with_context(|| format!("invalid WAV asset {}", declared.path()))?;
        writer
            .start_file(declared.path(), options)
            .with_context(|| format!("could not add {} to ZIP archive", declared.path()))?;
        writer
            .write_all(bytes)
            .with_context(|| format!("could not write {} to ZIP archive", declared.path()))?;
    }

    ensure!(
        supplied.len() == manifest.assets().len(),
        "archive contains an undeclared asset"
    );
    let bytes = writer
        .finish()
        .context("could not finalize sound-pack ZIP archive")?
        .into_inner();
    ensure!(
        bytes.len() <= MAX_SOUND_PACK_ARCHIVE_BYTES,
        "sound-pack ZIP archive exceeds the 1 MiB limit"
    );

    Ok(bytes)
}

/// Imports and validates a bounded ZIP archive entirely in memory.
///
/// Only stored, unencrypted regular files are accepted. Directories, symlinks,
/// ZIP64 entries, duplicate names, undeclared paths, and extra files are rejected.
/// No archive path is ever written to the filesystem.
pub fn import_archive(bytes: &[u8]) -> Result<ImportedSoundPackArchive> {
    ensure!(
        !bytes.is_empty() && bytes.len() <= MAX_SOUND_PACK_ARCHIVE_BYTES,
        "sound-pack ZIP archive must be between 1 byte and 1 MiB"
    );

    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .context("could not open sound-pack ZIP archive")?;
    ensure!(
        (2..=MAX_SOUND_PACK_ARCHIVE_ENTRIES).contains(&archive.len()),
        "sound-pack ZIP archive must contain one manifest and 1-8 WAV assets"
    );

    let mut names = HashSet::with_capacity(archive.len());
    let mut manifest_bytes = None;
    let mut asset_bytes = HashMap::with_capacity(MAX_PACK_ASSETS);

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .with_context(|| format!("could not read ZIP entry {index}"))?;
        ensure!(
            !entry.encrypted(),
            "encrypted sound-pack ZIP entries are not supported"
        );
        ensure!(
            entry.compression() == CompressionMethod::Stored,
            "sound-pack ZIP entries must use stored compression"
        );
        ensure!(
            entry.is_file() && !entry.is_dir() && !entry.is_symlink(),
            "sound-pack ZIP entries must be regular files"
        );
        ensure!(
            entry.version_needed() < 45,
            "ZIP64 sound-pack entries are not supported"
        );

        let name = entry.name().to_owned();
        ensure!(
            names.insert(name.clone()),
            "sound-pack ZIP entry names must be unique"
        );
        let size_limit = if name == "manifest.json" {
            MAX_MANIFEST_BYTES
        } else {
            ensure!(
                is_safe_asset_entry(&name),
                "sound-pack ZIP contains an unsafe or unexpected path"
            );
            MAX_PACK_ASSET_BYTES as usize
        };
        ensure!(
            entry.size() <= size_limit as u64,
            "sound-pack ZIP entry exceeds its size limit"
        );
        ensure!(
            entry.compressed_size() == entry.size(),
            "stored ZIP entry has inconsistent compressed and uncompressed sizes"
        );

        let declared_size = entry.size();
        let mut contents = Vec::with_capacity(declared_size as usize);
        (&mut entry)
            .take(size_limit as u64 + 1)
            .read_to_end(&mut contents)
            .with_context(|| format!("could not read ZIP entry {name}"))?;
        ensure!(
            contents.len() as u64 == declared_size,
            "ZIP entry length does not match its central directory size"
        );

        if name == "manifest.json" {
            ensure!(manifest_bytes.replace(contents).is_none(), "ZIP contains duplicate manifest files");
        } else {
            ensure!(
                asset_bytes.insert(name, contents).is_none(),
                "sound-pack ZIP asset paths must be unique"
            );
        }
    }

    let manifest_bytes = manifest_bytes.context("sound-pack ZIP is missing manifest.json")?;
    let manifest_json =
        std::str::from_utf8(&manifest_bytes).context("sound-pack manifest must be valid UTF-8")?;
    let manifest = SoundPackArchiveManifest::parse(manifest_json)?;
    ensure!(
        asset_bytes.len() == manifest.assets().len(),
        "sound-pack ZIP assets do not match the manifest asset count"
    );

    let mut assets = Vec::with_capacity(manifest.assets().len());
    for declared in manifest.assets() {
        let contents = asset_bytes
            .remove(declared.path())
            .with_context(|| format!("sound-pack ZIP is missing {}", declared.path()))?;
        declared
            .validate_wav_bytes(&contents)
            .with_context(|| format!("invalid WAV asset {}", declared.path()))?;
        assets.push(SoundPackArchiveAsset::new(
            declared.path().to_owned(),
            contents,
        ));
    }
    ensure!(
        asset_bytes.is_empty(),
        "sound-pack ZIP contains undeclared assets"
    );

    Ok(ImportedSoundPackArchive { manifest, assets })
}

fn is_safe_asset_entry(name: &str) -> bool {
    let Some(filename) = name.strip_prefix("assets/") else {
        return false;
    };

    filename.ends_with(".wav")
        && !filename.is_empty()
        && !filename.contains('/')
        && !filename.contains('\\')
        && filename.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || byte == b'-'
                || byte == b'_'
                || byte == b'.'
        })
}


#[cfg(test)]
mod tests {
    use super::{
        MAX_SOUND_PACK_ARCHIVE_BYTES, SoundPackArchiveAsset, export_archive, import_archive,
    };
    use anyhow::Result;
    use patingog_core::SwitchProfile;
    use sha2::{Digest, Sha256};
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    use crate::{
        SoundPackArchiveManifest, SoundPackAsset, SoundPackAssetDescriptor, SoundPackAssetFormat,
    };

    fn valid_wav() -> Vec<u8> {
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

    fn digest(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn manifest_for(bytes: &[u8], hash: String) -> Result<SoundPackArchiveManifest> {
        let asset = SoundPackAsset::new(SoundPackAssetDescriptor {
            path: "assets/thock-press.wav".to_owned(),
            format: SoundPackAssetFormat::WavPcm16Mono,
            size_bytes: u32::try_from(bytes.len())?,
            duration_ms: 120,
            sample_rate_hz: 8_000,
            sha256: hash,
            license: "CC0-1.0".to_owned(),
            attribution: "Recorded by PATINGOG contributor".to_owned(),
            source: "https://example.invalid/recording".to_owned(),
        })?;
        SoundPackArchiveManifest::new(
            "sample-pack",
            "Sample Pack",
            "A validated test sound pack",
            SwitchProfile::Thock,
            vec![asset],
        )
    }

    fn raw_archive(
        manifest: &SoundPackArchiveManifest,
        entries: &[(&str, &[u8])],
    ) -> Result<Vec<u8>> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o644);
        writer.start_file("manifest.json", options)?;
        writer.write_all(&serde_json::to_vec(manifest)?)?;
        for (path, bytes) in entries {
            writer.start_file(*path, options)?;
            writer.write_all(bytes)?;
        }
        Ok(writer.finish()?.into_inner())
    }

    #[test]
    fn decodes_validated_pcm16_samples_outside_the_audio_callback() -> Result<()> {
        let mut wav = valid_wav();
        wav[44..46].copy_from_slice(&i16::MIN.to_le_bytes());
        wav[46..48].copy_from_slice(&0_i16.to_le_bytes());
        wav[48..50].copy_from_slice(&i16::MAX.to_le_bytes());

        let manifest = manifest_for(&wav, digest(&wav))?;
        let samples = manifest.assets()[0].decode_pcm16_mono_wav(&wav)?;

        assert_eq!(samples.len(), 960);
        assert_eq!(samples[0], -1.0);
        assert_eq!(samples[1], 0.0);
        assert!((samples[2] - (32_767.0 / 32_768.0)).abs() < f32::EPSILON);
        Ok(())
    }

    #[test]
    fn rejects_pcm16_decode_when_the_asset_digest_is_invalid() -> Result<()> {
        let wav = valid_wav();
        let manifest = manifest_for(&wav, "a".repeat(64))?;

        assert!(manifest.assets()[0].decode_pcm16_mono_wav(&wav).is_err());
        Ok(())
    }

    #[test]
    fn exports_and_imports_a_valid_archive() -> Result<()> {
        let wav = valid_wav();
        let manifest = manifest_for(&wav, digest(&wav))?;
        let asset = SoundPackArchiveAsset::new("assets/thock-press.wav", wav.clone());

        let archive = export_archive(&manifest, &[asset])?;
        let imported = import_archive(&archive)?;

        assert_eq!(imported.manifest(), &manifest);
        assert_eq!(imported.assets().len(), 1);
        assert_eq!(imported.assets()[0].path(), "assets/thock-press.wav");
        assert_eq!(imported.assets()[0].bytes(), wav);
        Ok(())
    }

    #[test]
    fn rejects_wav_digest_mismatch_during_export_and_import() -> Result<()> {
        let wav = valid_wav();
        let wrong_hash = "a".repeat(64);
        let manifest = manifest_for(&wav, wrong_hash)?;
        let asset = SoundPackArchiveAsset::new("assets/thock-press.wav", wav.clone());

        assert!(export_archive(&manifest, &[asset]).is_err());

        let raw = raw_archive(&manifest, &[("assets/thock-press.wav", &wav)])?;
        assert!(import_archive(&raw).is_err());
        Ok(())
    }

    #[test]
    fn rejects_undeclared_archive_entries() -> Result<()> {
        let wav = valid_wav();
        let manifest = manifest_for(&wav, digest(&wav))?;
        let raw = raw_archive(
            &manifest,
            &[
                ("assets/thock-press.wav", &wav),
                ("extra.txt", b"not declared by the manifest"),
            ],
        )?;

        assert!(import_archive(&raw).is_err());
        Ok(())
    }

    #[test]
    fn rejects_archive_path_traversal() -> Result<()> {
        let wav = valid_wav();
        let manifest = manifest_for(&wav, digest(&wav))?;
        let raw = raw_archive(&manifest, &[("assets/../escape.wav", &wav)])?;

        assert!(import_archive(&raw).is_err());
        Ok(())
    }

    #[test]
    fn rejects_oversized_archive_before_zip_parsing() {
        let bytes = vec![0; MAX_SOUND_PACK_ARCHIVE_BYTES + 1];
        assert!(import_archive(&bytes).is_err());
    }
}
