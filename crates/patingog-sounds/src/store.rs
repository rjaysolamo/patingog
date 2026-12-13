//! Safe local storage for validated custom sound-pack manifests.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::CustomSoundPack;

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
        Ok(self.directory.join(format!("{id}.json")))
    }
}

#[cfg(test)]
mod tests {
    use super::CustomSoundPackStore;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);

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
