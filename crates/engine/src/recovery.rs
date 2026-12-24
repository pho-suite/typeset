use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::history_io::{CheckedFile, Directory, RootIdentity};

// ponytail: one bounded snapshot per project; use a journal if larger workspaces need incremental writes.
const MAX_SNAPSHOT: u64 = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(crate) struct Draft<P = PathBuf, S = String> {
    pub path: P,
    pub original: S,
    pub text: S,
    /// A local reference insertion must never be published by autosave, including after a crash.
    #[serde(default, skip_serializing_if = "is_false")]
    pub local_reference: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Draft {
    fn borrowed(&self) -> Draft<&Path, &str> {
        Draft { path: &self.path, original: &self.original, text: &self.text, local_reference: self.local_reference }
    }
}

#[derive(Deserialize)]
struct Snapshot {
    root: PathBuf,
    drafts: Vec<Draft>,
}

#[derive(Serialize)]
struct SnapshotRef<'a> {
    root: &'a Path,
    drafts: Vec<Draft<&'a Path, &'a str>>,
}

struct BoundedRecovery(Vec<u8>);

impl Write for BoundedRecovery {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.len().saturating_add(bytes.len()) as u64 > MAX_SNAPSHOT {
            return Err(io::Error::other("recovery snapshot exceeds 64 MiB"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn encoded(root: &Path, drafts: &[Draft<&Path, &str>]) -> io::Result<Vec<u8>> {
    let mut output = BoundedRecovery(Vec::new());
    let drafts = drafts
        .iter()
        .map(|draft| Draft { path: draft.path, original: draft.original, text: draft.text, local_reference: draft.local_reference })
        .collect();
    serde_json::to_writer(&mut output, &SnapshotRef { root, drafts }).map_err(io::Error::other)?;
    Ok(output.0)
}

/// The existing machine-private Recovery directory is pinned at project open. The checked
/// writer is enabled only for a local-reference draft and its explicit cleanup. No generic
/// recovery schema migration or change to ordinary legacy checkpoint publication is needed.
struct ReferenceCheckpoint {
    path: PathBuf,
    named_folder: PathBuf,
    pin: RootIdentity,
    // None = ordinary legacy checkpoint mode; Some(None) = verified absence.
    expected: Option<Option<Vec<u8>>>,
}

impl ReferenceCheckpoint {
    fn open(folder: &Path) -> io::Result<Self> {
        let metadata = fs::symlink_metadata(folder)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(io::Error::other("reference recovery directory is not a regular directory"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x0400 != 0 {
                return Err(io::Error::other("reference recovery directory is a reparse point"));
            }
        }
        let path = folder.canonicalize()?;
        let dir = Directory::open(&path)?;
        let pin = dir.pin_identity()?;
        if folder.canonicalize().ok().as_deref() != Some(path.as_path()) {
            return Err(io::Error::other("reference recovery directory changed"));
        }
        Ok(Self { path, named_folder: folder.to_owned(), pin, expected: None })
    }

    fn directory(&self) -> io::Result<Directory> {
        if self.named_folder.canonicalize().ok().as_deref() != Some(self.path.as_path()) {
            return Err(io::Error::other("reference recovery directory changed; reopen the project"));
        }
        let dir = Directory::open(&self.path)?;
        dir.verify_identity(&self.pin)?;
        Ok(dir)
    }

    fn read(dir: &Directory) -> io::Result<Option<CheckedFile>> {
        match dir.read(OsStr::new("drafts.json"), MAX_SNAPSHOT) {
            Ok(file) => Ok(Some(file)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn verify_name(&self, dir: &Directory) -> io::Result<()> {
        if self.named_folder.canonicalize().ok().as_deref() != Some(self.path.as_path()) {
            return Err(io::Error::other("reference recovery directory changed"));
        }
        dir.verify_identity(&self.pin)
    }
}

pub(crate) struct Recovery {
    pub root: PathBuf,
    pub pending: Vec<Draft>,
    pub warning: Option<PathBuf>,
    path: PathBuf,
    _lock: File,
    exists: bool,
    reference_checkpoint: Option<ReferenceCheckpoint>,
    #[cfg(test)]
    pub(crate) fail_reference_after_publish: bool,
}

impl Drop for Recovery {
    fn drop(&mut self) {
        let _ = self._lock.unlock();
    }
}

impl Recovery {
    /// For a guarded review-state publication, ensure the currently named lock under
    /// the checked canonical state directory is the same file this session holds.
    /// This does not read/write drafts, acquire a different lock, or alter recovery.
    pub(crate) fn verify_review_lock(&self, canonical_base: &Path) -> io::Result<()> {
        let folder = self.path.parent().ok_or_else(|| io::Error::other("missing recovery lock directory"))?;
        let name = folder.file_name().ok_or_else(|| io::Error::other("missing recovery lock directory name"))?;
        let checked = crate::history_io::Directory::open(&canonical_base.join(name))?;
        checked.verify_regular_handle(std::ffi::OsStr::new("lock"), &self._lock)
    }

    pub fn open(base: &Path, root: &Path) -> io::Result<Self> {
        // A stable filename across app versions. The root stored in the snapshot detects collisions.
        let hash =
            root.as_os_str().as_encoded_bytes().iter().fold(0xcbf29ce484222325_u64, |acc, &byte| (acc ^ u64::from(byte)).wrapping_mul(0x100000001b3));
        let folder = base.join(format!("{hash:016x}"));
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&folder)?;
        sync_directory(base)?;
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(folder.join("lock"))?;
        lock.try_lock().map_err(|error| match error {
            fs::TryLockError::WouldBlock => io::Error::other("another window is using this project's recovery files"),
            fs::TryLockError::Error(error) => error,
        })?;
        let path = folder.join("drafts.json");
        let mut reference_checkpoint = ReferenceCheckpoint::open(&folder).ok();
        let load = || -> io::Result<(Vec<Draft>, bool, Option<Vec<u8>>)> {
            Ok(match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_file() && meta.len() <= MAX_SNAPSHOT => {
                    let bytes = if let Some(guard) = &reference_checkpoint {
                        let dir = guard.directory()?;
                        let file = ReferenceCheckpoint::read(&dir)?.ok_or_else(|| io::Error::other("recovery snapshot disappeared"))?;
                        guard.verify_name(&dir)?;
                        file.bytes
                    } else {
                        crate::read_review_state_file(&path, MAX_SNAPSHOT)?
                    };
                    if bytes.len() as u64 > MAX_SNAPSHOT {
                        return Err(io::Error::new(io::ErrorKind::InvalidData, "recovery snapshot is too large"));
                    }
                    let snapshot: Snapshot = serde_json::from_slice(&bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                    let mut paths = std::collections::HashSet::new();
                    if snapshot.root != root
                        || snapshot.drafts.iter().any(|draft| {
                            !relative(&draft.path)
                                || !paths.insert(&draft.path)
                                || (draft.local_reference
                                    && !draft.path.extension().and_then(OsStr::to_str).is_some_and(|ext| ext.eq_ignore_ascii_case("bib")))
                        })
                        || snapshot.drafts.iter().filter(|draft| draft.local_reference).count() > 1
                    {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "recovery snapshot has invalid project, file paths or reference markers",
                        ));
                    }
                    (snapshot.drafts, true, Some(bytes))
                }
                Ok(meta) if meta.is_file() => return Err(io::Error::new(io::ErrorKind::InvalidData, "oversized recovery snapshot")),
                Ok(_) => return Err(io::Error::other("invalid recovery snapshot file type")),
                Err(error) if error.kind() == io::ErrorKind::NotFound => (Vec::new(), false, None),
                Err(error) => return Err(error),
            })
        };
        let (pending, exists, bytes, warning) = match load() {
            Ok((pending, exists, bytes)) => (pending, exists, bytes, None),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                // Preserve every byte under a unique name; never overwrite an older quarantine.
                let quarantine = tempfile::Builder::new().prefix("drafts-invalid-").suffix(".json").tempfile_in(&folder)?.into_temp_path();
                fs::rename(&path, &quarantine)?;
                let saved = quarantine.keep().map_err(|error| error.error)?;
                sync_directory(&folder)?;
                (Vec::new(), false, None, Some(saved))
            }
            Err(error) => return Err(error),
        };
        if pending.iter().any(|draft| draft.local_reference) {
            let guard = reference_checkpoint.as_mut().ok_or_else(|| io::Error::other("checked local-reference recovery is unavailable"))?;
            guard.expected = Some(bytes);
        }
        Ok(Self {
            root: root.to_path_buf(),
            pending,
            warning,
            path,
            _lock: lock,
            exists,
            reference_checkpoint,
            #[cfg(test)]
            fail_reference_after_publish: false,
        })
    }

    /// Enable the checked writer only if the previously published snapshot exactly matches
    /// the current known dirty/pending drafts. Wait for ordinary recovery to settle otherwise;
    /// never overwrite an externally changed or stale snapshot merely to add a reference.
    pub fn enable_reference_checkpoint<'a>(&'a mut self, open: impl Iterator<Item = Draft<&'a Path, &'a str>>) -> io::Result<()> {
        let drafts: Vec<_> = self.pending.iter().map(Draft::borrowed).chain(open).collect();
        let expected = if drafts.is_empty() && !self.exists { None } else { Some(encoded(&self.root, &drafts)?) };
        let guard = self.reference_checkpoint.as_mut().ok_or_else(|| io::Error::other("checked local-reference recovery is unavailable"))?;
        let dir = guard.directory()?;
        let before = ReferenceCheckpoint::read(&dir)?;
        guard.verify_name(&dir)?;
        if before.as_ref().map(|file| &file.bytes) != expected.as_ref() {
            return Err(io::Error::other("recovery checkpoint is stale or changed; wait for recovery or reopen the project"));
        }
        guard.expected = Some(expected);
        Ok(())
    }

    fn write_reference_checked(
        root: &Path,
        exists: &mut bool,
        guard: &mut ReferenceCheckpoint,
        drafts: &[Draft<&Path, &str>],
        fail_after_publish: bool,
    ) -> io::Result<()> {
        let bytes = encoded(root, drafts)?;
        let expected = guard.expected.as_ref().ok_or_else(|| io::Error::other("checked recovery was not initialized"))?;
        let dir = guard.directory()?;
        let before = ReferenceCheckpoint::read(&dir)?;
        guard.verify_name(&dir)?;
        if before.as_ref().map(|file| &file.bytes) != expected.as_ref() {
            return Err(io::Error::other("recovery snapshot changed; reopen the project before retrying"));
        }
        let mut stage = dir.stage()?;
        stage.file.write_all(&bytes)?;
        let name = OsStr::new("drafts.json");
        if let Some(before) = before {
            stage.file.set_permissions(before.permissions.clone())?;
            let outcome = stage.replace(name, before, &bytes, MAX_SNAPSHOT)?;
            if !outcome.committed || outcome.warning.is_some() {
                return Err(io::Error::other("reference recovery publication uncertain; reopen the project to inspect the draft"));
            }
        } else {
            stage.publish_new(name).map_err(|error| io::Error::other(format!("reference recovery publication not verified: {error}")))?;
        }
        if fail_after_publish {
            return Err(io::Error::other("simulated reference recovery verification failure after publication"));
        }
        guard.verify_name(&dir)?;
        let after = ReferenceCheckpoint::read(&dir)?.ok_or_else(|| io::Error::other("reference recovery snapshot not verified after publication"))?;
        if after.bytes != bytes {
            return Err(io::Error::other("reference recovery snapshot not verified after publication"));
        }
        *exists = true;
        // A valid empty snapshot is safer than racing an unchecked unlink. Keep the checked
        // mode through a live manual-only draft even if the user edits it back to clean.
        // Only a verified explicit resolution releases this mode.
        guard.expected = Some(Some(after.bytes));
        Ok(())
    }

    pub fn finish_reference_checkpoint(&mut self) {
        if !self.pending.iter().any(|draft| draft.local_reference)
            && let Some(guard) = &mut self.reference_checkpoint
        {
            guard.expected = None;
        }
    }

    pub fn write<'a>(&'a mut self, drafts: impl Iterator<Item = Draft<&'a Path, &'a str>>) -> io::Result<()> {
        let drafts: Vec<_> = self.pending.iter().map(Draft::borrowed).chain(drafts).collect();
        if let Some(guard) = self.reference_checkpoint.as_mut()
            && guard.expected.is_some()
        {
            #[cfg(test)]
            let fail_after_publish = self.fail_reference_after_publish;
            #[cfg(not(test))]
            let fail_after_publish = false;
            return Self::write_reference_checked(&self.root, &mut self.exists, guard, &drafts, fail_after_publish);
        }
        if drafts.iter().any(|draft| draft.local_reference) {
            return Err(io::Error::other("local-reference recovery requires the checked checkpoint"));
        }
        if drafts.is_empty() {
            if self.exists {
                match fs::remove_file(&self.path) {
                    Ok(()) => (),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                    Err(error) => return Err(error),
                }
                sync_directory(self.path.parent().ok_or_else(|| io::Error::other("missing recovery directory"))?)?;
                self.exists = false;
            }
        } else {
            let parent = self.path.parent().ok_or_else(|| io::Error::other("missing recovery directory"))?;
            let temp = tempfile::NamedTempFile::new_in(parent)?;
            {
                let mut writer = BufWriter::new(temp.as_file());
                serde_json::to_writer(&mut writer, &SnapshotRef { root: &self.root, drafts })?;
                writer.flush()?;
            }
            if temp.as_file().metadata()?.len() > MAX_SNAPSHOT {
                return Err(io::Error::other("recovery snapshot exceeds 64 MiB"));
            }
            temp.as_file().sync_all()?;
            temp.persist(&self.path)?;
            self.exists = true;
            sync_directory(parent)?;
        }
        Ok(())
    }
}

fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn relative(path: &Path) -> bool {
    !path.as_os_str().is_empty() && path.components().all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkpoints_replace_and_delete_snapshots_across_reopen() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("project");
        let mut store = Recovery::open(base.path(), &root).unwrap();
        let path = store.path.clone();
        for text in ["first", "replacement"] {
            store.write(std::iter::once(Draft { path: Path::new("main.tex"), original: "disk", text, local_reference: false })).unwrap();
            assert!(path.is_file());
        }
        drop(store);
        let mut store = Recovery::open(base.path(), &root).unwrap();
        assert_eq!(store.pending[0].text, "replacement");
        store.pending.clear();
        store.write(std::iter::empty()).unwrap();
        assert!(!path.exists());
        drop(store);
        assert!(Recovery::open(base.path(), &root).unwrap().pending.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn directory_sync_propagates_io_errors() {
        let base = tempfile::tempdir().unwrap();
        assert!(sync_directory(base.path()).is_ok());
        assert!(sync_directory(&base.path().join("missing")).is_err());
    }

    #[test]
    fn quarantines_corrupt_snapshots_without_losing_bytes_or_blocking_reopen() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("project");
        fs::create_dir(&root).unwrap();
        let source = root.join("main.tex");
        fs::write(&source, "source on disk").unwrap();
        let store = Recovery::open(base.path(), &root).unwrap();
        let path = store.path.clone();
        drop(store);
        for corrupt in ["{broken JSON", r#"{"root":"wrong-project","drafts":[]}"#] {
            fs::write(&path, corrupt).unwrap();
            let store = Recovery::open(base.path(), &root).unwrap();
            assert!(store.pending.is_empty());
            assert!(store.warning.is_some());
            assert!(!path.exists());
            drop(store);
        }
        let mut preserved = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|entry| entry.file_name().unwrap().to_string_lossy().starts_with("drafts-invalid-"))
            .map(|entry| fs::read_to_string(entry).unwrap())
            .collect::<Vec<_>>();
        preserved.sort();
        assert_eq!(preserved.len(), 2);
        assert!(preserved.contains(&"{broken JSON".into()));
        assert_eq!(fs::read_to_string(source).unwrap(), "source on disk");
        assert!(Recovery::open(base.path(), &root).unwrap().warning.is_none());
    }

    #[test]
    fn quarantines_oversized_snapshot_and_allows_new_drafts() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("project");
        let store = Recovery::open(base.path(), &root).unwrap();
        let path = store.path.clone();
        drop(store);
        File::create(&path).unwrap().set_len(MAX_SNAPSHOT + 1).unwrap();
        let mut store = Recovery::open(base.path(), &root).unwrap();
        assert!(store.warning.is_some());
        store.write(std::iter::once(Draft { path: Path::new("main.tex"), original: "old", text: "draft", local_reference: false })).unwrap();
        drop(store);
        let store = Recovery::open(base.path(), &root).unwrap();
        assert_eq!(store.pending.len(), 1);
        assert_eq!(store.pending[0].text, "draft");
        assert!(store.warning.is_none());
        assert!(fs::read_dir(path.parent().unwrap()).unwrap().any(|entry| {
            let entry = entry.unwrap();
            entry.file_name().to_string_lossy().starts_with("drafts-invalid-") && entry.metadata().unwrap().len() == MAX_SNAPSHOT + 1
        }));
    }
}
