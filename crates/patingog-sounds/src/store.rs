//! Safe local storage for validated custom sound-pack manifests.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, ensure};

use crate::{
    CustomSoundPack, ImportedSoundPackArchive, MAX_SOUND_PACK_ARCHIVE_BYTES, import_archive,
};

static NEXT_TEMPORARY_FILE: AtomicU64 = AtomicU64::new(0);

/// Manages imported custom packs in one application-owned directory.
pub struct CustomSoundPackStore {
    directory: PathBuf,
}

impl CustomSoundPackStore {
    /// Opens or creates a local directory for custom sound packs.
    pub fn open(directory: impl Into<PathBuf>) -> Result<Self> {
        let directory = directory.into();
        fs::create_dir_all(&directory)
            .with_context(|| format!("could not create {}", directory.display()))?;
        let metadata = fs::symlink_metadata(&directory)
            .with_context(|| format!("could not inspect {}", directory.display()))?;
        ensure!(
            metadata.file_type().is_dir(),
            "custom sound-pack storage must be a regular directory"
        );
        Ok(Self { directory })
    }

    /// Imports a validated manifest without replacing an existing pack ID.
    pub fn import_from(&self, source: &Path) -> Result<CustomSoundPack> {
        let pack = CustomSoundPack::read(source)?;
        pack.write_new(&self.pack_path(pack.id())?)?;
        Ok(pack)
    }

    /// Imports a validated in-memory ZIP archive without replacing an existing pack ID.
    pub fn import_archive_bytes(&self, bytes: &[u8]) -> Result<ImportedSoundPackArchive> {
        let archive = import_archive(bytes)?;
        let id = archive.manifest().id();
        let path = self.archive_path(id)?;
        write_new_atomic(&path, bytes, id)?;
        Ok(archive)
    }

    /// Imports a ZIP archive from a regular file after enforcing its byte limit.
    pub fn import_archive_from(&self, source: &Path) -> Result<ImportedSoundPackArchive> {
        let bytes = read_archive_file(source)?;
        self.import_archive_bytes(&bytes)
    }

    /// Returns all valid installed ZIP archives, sorted by stable pack ID.
    pub fn list_archives(&self) -> Result<Vec<ImportedSoundPackArchive>> {
        let entries = fs::read_dir(&self.directory)
            .with_context(|| format!("could not read {}", self.directory.display()))?;
        let mut archives = Vec::new();

        for entry in entries {
            let entry = entry.context("could not read a sound-pack directory entry")?;
            let file_type = entry
                .file_type()
                .with_context(|| format!("could not inspect {}", entry.path().display()))?;
            if !file_type.is_file()
                || entry
                    .path()
                    .extension()
                    .and_then(|extension| extension.to_str())
                    != Some("zip")
            {
                continue;
            }

            let archive = import_archive(&read_archive_file(&entry.path())?)?;
            ensure!(
                entry.path().file_stem().and_then(|stem| stem.to_str())
                    == Some(archive.manifest().id()),
                "sound-pack archive filename does not match its manifest ID"
            );
            archives.push(archive);
        }

        archives.sort_unstable_by(|left, right| {
            left.manifest().id().cmp(right.manifest().id())
        });
        Ok(archives)
    }

    /// Exports an installed ZIP archive to a new destination without overwriting files.
    pub fn export_archive_to(&self, id: &str, destination: &Path) -> Result<()> {
        let source = self.archive_path(id)?;
        let bytes = read_archive_file(&source)?;
        let archive = import_archive(&bytes)?;
        ensure!(
            archive.manifest().id() == id,
            "sound-pack archive ID does not match its filename"
        );
        write_new_atomic(destination, &bytes, id)
    }

    /// Removes one installed ZIP archive by its validated stable ID.
    pub fn remove_archive(&self, id: &str) -> Result<()> {
        let path = self.archive_path(id)?;
        let bytes = read_archive_file(&path)?;
        let archive = import_archive(&bytes)?;
        ensure!(
            archive.manifest().id() == id,
            "sound-pack archive ID does not match its filename"
        );
        fs::remove_file(&path).with_context(|| format!("could not remove {}", path.display()))
    }

    /// Returns all valid installed packs, sorted by stable ID.
    pub fn list(&self) -> Result<Vec<CustomSoundPack>> {
        let entries = fs::read_dir(&self.directory)
            .with_context(|| format!("could not read {}", self.directory.display()))?;
        let mut packs = Vec::new();

        for entry in entries {
            let entry = entry.context("could not read a custom sound-pack directory entry")?;
            let file_type = entry
                .file_type()
                .with_context(|| format!("could not inspect {}", entry.path().display()))?;
            if !file_type.is_file()
                || entry
                    .path()
                    .extension()
                    .and_then(|extension| extension.to_str())
                    != Some("json")
            {
                continue;
            }

            let pack = CustomSoundPack::read(&entry.path())?;
            ensure!(
                entry.path().file_stem().and_then(|stem| stem.to_str()) == Some(pack.id()),
                "custom sound-pack filename does not match its manifest ID"
            );
            packs.push(pack);
        }

        packs.sort_unstable_by(|left, right| left.id().cmp(right.id()));
        Ok(packs)
    }

    /// Exports an installed pack to a new destination without overwriting files.
    pub fn export_to(&self, id: &str, destination: &Path) -> Result<()> {
        self.read_pack(id)?.write_new(destination)
    }

    /// Removes one installed pack by its validated stable ID.
    pub fn remove(&self, id: &str) -> Result<()> {
        let path = self.pack_path(id)?;
        let metadata = fs::symlink_metadata(&path)
            .with_context(|| format!("could not inspect {}", path.display()))?;
        ensure!(
            metadata.file_type().is_file(),
            "custom sound-pack entry must be a regular file"
        );
        let pack = CustomSoundPack::read(&path)?;
        ensure!(
            pack.id() == id,
            "custom sound-pack ID does not match its filename"
        );
        fs::remove_file(&path).with_context(|| format!("could not remove {}", path.display()))
    }

    fn read_pack(&self, id: &str) -> Result<CustomSoundPack> {
        let path = self.pack_path(id)?;
        let pack = CustomSoundPack::read(&path)?;
        ensure!(
            pack.id() == id,
            "custom sound-pack ID does not match its filename"
        );
        Ok(pack)
    }

    fn pack_path(&self, id: &str) -> Result<PathBuf> {
        validate_pack_id(id)?;
        Ok(self.directory.join(format!("{id}.json")))
    }

    fn archive_path(&self, id: &str) -> Result<PathBuf> {
        validate_pack_id(id)?;
        Ok(self.directory.join(format!("{id}.zip")))
    }
}

fn validate_pack_id(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty()
            && id.len() <= 48
            && id.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
            })
            && id.as_bytes()[0].is_ascii_lowercase()
            && (id.as_bytes()[id.len() - 1].is_ascii_lowercase()
                || id.as_bytes()[id.len() - 1].is_ascii_digit()),
        "invalid custom sound-pack ID"
    );
    Ok(())
}

fn read_archive_file(path: &Path) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("could not inspect {}", path.display()))?;
    ensure!(
        metadata.file_type().is_file(),
        "sound-pack archive source must be a regular file"
    );
    ensure!(
        metadata.len() <= MAX_SOUND_PACK_ARCHIVE_BYTES as u64,
        "sound-pack archive exceeds the 1 MiB limit"
    );
    let bytes = fs::read(path).with_context(|| format!("could not read {}", path.display()))?;
    ensure!(
        bytes.len() <= MAX_SOUND_PACK_ARCHIVE_BYTES,
        "sound-pack archive exceeds the 1 MiB limit"
    );
    Ok(bytes)
}

fn write_new_atomic(destination: &Path, bytes: &[u8], id: &str) -> Result<()> {
    validate_pack_id(id)?;
    ensure!(
        !bytes.is_empty() && bytes.len() <= MAX_SOUND_PACK_ARCHIVE_BYTES,
        "sound-pack archive must be between 1 byte and 1 MiB"
    );

    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let parent_metadata = fs::symlink_metadata(parent)
        .with_context(|| format!("could not inspect {}", parent.display()))?;
    ensure!(
        parent_metadata.file_type().is_dir(),
        "sound-pack destination parent must be a regular directory"
    );

    let sequence = NEXT_TEMPORARY_FILE.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(
        ".patingog-{id}-{}-{sequence}.tmp",
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .with_context(|| format!("could not create {}", temporary.display()))?;

    if let Err(error) = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .context("could not stage sound-pack archive")
    {
        drop(file);
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    drop(file);

    if let Err(error) = fs::hard_link(&temporary, destination)
        .with_context(|| format!("could not create {}", destination.display()))
    {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }

    // The destination is already atomically installed. A failed cleanup may
    // leave an ignored temporary hard link, but must not roll back or remove a
    // destination that another process could have replaced.
    let _ = fs::remove_file(&temporary);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::CustomSoundPackStore;
    use crate::{
        SoundPackArchiveAsset, SoundPackArchiveManifest, SoundPackAsset, SoundPackAssetDescriptor,
        SoundPackAssetFormat, export_archive,
    };
    use patingog_core::SwitchProfile;
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);


    fn valid_archive_bytes() -> anyhow::Result<Vec<u8>> {
        let sample_rate = 8_000_u32;
        let sample_count = 960_u32;
        let data_bytes = sample_count * 2;
        let mut wav = Vec::with_capacity(44 + data_bytes as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        wav.resize(44 + data_bytes as usize, 0);

        let hash = format!("{:x}", Sha256::digest(&wav));
        let asset = SoundPackAsset::new(SoundPackAssetDescriptor {
            path: "assets/thock-press.wav".to_owned(),
            format: SoundPackAssetFormat::WavPcm16Mono,
            size_bytes: u32::try_from(wav.len())?,
            duration_ms: 120,
            sample_rate_hz: sample_rate,
            sha256: hash,
            license: "CC0-1.0".to_owned(),
            attribution: "Recorded by PATINGOG contributor".to_owned(),
            source: "https://example.invalid/recording".to_owned(),
        })?;
        let manifest = SoundPackArchiveManifest::new(
            "sample-pack",
            "Sample Pack",
            "Validated store test archive",
            SwitchProfile::Thock,
            vec![asset],
        )?;
        export_archive(
            &manifest,
            &[SoundPackArchiveAsset::new(
                "assets/thock-press.wav",
                wav,
            )],
        )
    }

    const VALID: &str = r#"{
        "version": 1,
        "id": "warm-thock",
        "name": "Warm Thock",
        "description": "A user-named thock preset",
        "profile": "thock"
    }"#;

    fn temporary_directory() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let sequence = NEXT_TEMPORARY_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "patingog-pack-store-{}-{nonce}-{sequence}",
            std::process::id()
        ))
    }

    #[test]
    fn imports_lists_exports_and_removes_packs() -> anyhow::Result<()> {
        let root = temporary_directory();
        let source = root.with_extension("source.json");
        fs::write(&source, VALID)?;
        let store = CustomSoundPackStore::open(&root)?;

        let imported = store.import_from(&source)?;
        assert_eq!(imported.id(), "warm-thock");
        assert_eq!(store.list()?.len(), 1);

        let exported = root.with_extension("export.json");
        store.export_to("warm-thock", &exported)?;
        assert_eq!(
            fs::read_to_string(&exported)?,
            fs::read_to_string(root.join("warm-thock.json"))?
        );
        assert!(store.export_to("warm-thock", &exported).is_err());

        store.remove("warm-thock")?;
        assert!(store.list()?.is_empty());

        fs::remove_file(source)?;
        fs::remove_file(exported)?;
        fs::remove_dir(root)?;
        Ok(())
    }

    #[test]
    fn duplicate_ids_are_rejected_without_replacing_existing_packs() -> anyhow::Result<()> {
        let root = temporary_directory();
        let source = root.with_extension("source.json");
        fs::write(&source, VALID)?;
        let store = CustomSoundPackStore::open(&root)?;

        store.import_from(&source)?;
        assert!(store.import_from(&source).is_err());
        assert_eq!(store.list()?.len(), 1);

        fs::remove_file(source)?;
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn invalid_ids_cannot_escape_the_storage_directory() -> anyhow::Result<()> {
        let root = temporary_directory();
        let store = CustomSoundPackStore::open(&root)?;
        assert!(
            store
                .export_to("../outside", &root.join("export.json"))
                .is_err()
        );
        assert!(store.remove("../outside").is_err());
        fs::remove_dir(root)?;
        Ok(())
    }

    #[test]
    fn imports_lists_exports_and_removes_archives_without_overwriting() -> anyhow::Result<()> {
        let root = temporary_directory();
        let store = CustomSoundPackStore::open(&root)?;
        let bytes = valid_archive_bytes()?;

        let imported = store.import_archive_bytes(&bytes)?;
        assert_eq!(imported.manifest().id(), "sample-pack");
        assert_eq!(store.list_archives()?.len(), 1);
        assert!(store.import_archive_bytes(&bytes).is_err());

        let exported = root.with_extension("export.zip");
        store.export_archive_to("sample-pack", &exported)?;
        assert_eq!(fs::read(&exported)?, bytes);
        assert!(store.export_archive_to("sample-pack", &exported).is_err());

        store.remove_archive("sample-pack")?;
        assert!(store.list_archives()?.is_empty());

        fs::remove_file(exported)?;
        fs::remove_dir(root)?;
        Ok(())
    }

    #[test]
    fn invalid_archive_import_does_not_create_a_store_entry() -> anyhow::Result<()> {
        let root = temporary_directory();
        let store = CustomSoundPackStore::open(&root)?;

        assert!(store.import_archive_bytes(b"not a ZIP archive").is_err());
        assert!(store.list_archives()?.is_empty());

        fs::remove_dir(root)?;
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_archive_sources() -> anyhow::Result<()> {
        use std::os::unix::fs::symlink;

        let root = temporary_directory();
        fs::create_dir(&root)?;
        let source = root.with_extension("source.zip");
        let link = root.join("linked.zip");
        fs::write(&source, valid_archive_bytes()?)?;
        symlink(&source, &link)?;

        let store = CustomSoundPackStore::open(root.join("store"))?;
        assert!(store.import_archive_from(&link).is_err());

        fs::remove_file(link)?;
        fs::remove_file(source)?;
        fs::remove_dir(root.join("store"))?;
        fs::remove_dir(root)?;
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_storage_root() -> anyhow::Result<()> {
        use std::os::unix::fs::symlink;

        let target = temporary_directory();
        let link = target.with_extension("link");
        fs::create_dir(&target)?;
        symlink(&target, &link)?;

        assert!(CustomSoundPackStore::open(&link).is_err());

        fs::remove_file(link)?;
        fs::remove_dir(target)?;
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn ignores_symlink_entries_and_rejects_symlink_import_sources() -> anyhow::Result<()> {
        use std::os::unix::fs::symlink;

        let root = temporary_directory();
        let target = root.with_extension("source.json");
        let link = root.join("warm-thock.json");
        fs::create_dir(&root)?;
        fs::write(&target, VALID)?;
        symlink(&target, &link)?;

        let store = CustomSoundPackStore::open(&root)?;
        assert!(store.list()?.is_empty());
        assert!(store.import_from(&link).is_err());

        fs::remove_file(link)?;
        fs::remove_file(target)?;
        fs::remove_dir(root)?;
        Ok(())
    }
}
