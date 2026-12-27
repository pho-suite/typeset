use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs,
    io::{self, Write as _},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use pho_typeset_project::{FileKind, MAX_FILE_BYTES, Project};
use serde::{Deserialize, Serialize};

use crate::history_io::{CheckedFile, Directory, RootIdentity, Stage};

const MAX_ENTRIES: usize = 50;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_LABEL_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub created: u64,
    pub files: usize,
    /// A name the user gave this snapshot; labelled snapshots are never pruned.
    #[serde(default)]
    pub label: Option<String>,
}

const LABELS: &str = "labels.json";
const MAX_LABEL: usize = 120;

#[derive(Serialize, Deserialize)]
struct Snapshot {
    root: PathBuf,
    created: u64,
    fingerprint: u64,
    files: Vec<FileText>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct FileText {
    path: PathBuf,
    text: String,
}

pub(crate) struct DirtyText<'a> {
    pub path: &'a Path,
    pub original: &'a str,
    pub text: &'a str,
}

struct Current {
    files: Vec<FileText>,
    disk: BTreeMap<PathBuf, CheckedFile>,
    root: Directory,
}

pub(crate) struct RestoreOutcome {
    pub root_guard: Directory,
    pub backup: Entry,
    pub total: usize,
    pub restored: Vec<(PathBuf, String)>,
    pub uncertain: Vec<PathBuf>,
    pub source_attempted: bool,
    pub warning: Option<String>,
}

pub struct History {
    root: PathBuf,
    root_identity: RootIdentity,
    dir: PathBuf,
    limit: u64,
    #[cfg(test)]
    pub(crate) fail_restore_at: Option<usize>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

fn charge(total: &mut u64, bytes: u64, limit: u64) -> io::Result<()> {
    *total = total.checked_add(bytes).ok_or_else(|| invalid("history snapshot is too large"))?;
    if *total > limit {
        return Err(invalid("history snapshot is too large; no partial snapshot was captured"));
    }
    Ok(())
}

/// Limit encoded JSON as well as the raw text, before publishing a snapshot.
struct BoundedWriter<W> {
    writer: W,
    remaining: u64,
}

impl<W: io::Write> io::Write for BoundedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > self.remaining {
            return Err(invalid("encoded history snapshot exceeds the size limit"));
        }
        let written = self.writer.write(bytes)?;
        self.remaining -= written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

impl History {
    pub fn open(base: &Path, root: &Path) -> io::Result<Self> {
        let root_identity = Directory::open(root)?.pin_identity()?;
        let hash =
            root.as_os_str().as_encoded_bytes().iter().fold(0xcbf29ce484222325_u64, |acc, &byte| (acc ^ u64::from(byte)).wrapping_mul(0x100000001b3));
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(base)?;
        // The history base is a local settings location, not a path from snapshot data.
        let dir = base.canonicalize()?.join(format!("{hash:016x}"));
        builder.create(&dir)?;
        Directory::open(&dir)?;
        Ok(Self {
            root: root.to_path_buf(),
            root_identity,
            dir,
            limit: MAX_BYTES,
            #[cfg(test)]
            fail_restore_at: None,
        })
    }

    fn project_directory(&self) -> io::Result<Directory> {
        let root = Directory::open(&self.root)?;
        root.verify_identity(&self.root_identity)?;
        Ok(root)
    }

    pub fn capture(&self, project: &Project) -> io::Result<Option<Entry>> {
        let current = self.current(project, &[])?;
        // Fingerprints are a hint/ID component, not proof of equality. Compare complete
        // validated paths and content; different snapshots may have the same fingerprint.
        if let Some(latest) = self.entries()?.first().and_then(|entry| self.checked(&entry.id).ok())
            && latest.files == current.files
        {
            return Ok(None);
        }
        self.persist(current.files, true).map(Some)
    }

    /// Collect every indexed source, including newly scanned files. A previously indexed
    /// source disappearing from the scan is NOT permission to silently drop it (it may have
    /// become a symlink or FIFO). A known dirty source must have the original checked disk
    /// content or already equal the buffer, and must participate in the exact backup.
    fn current(&self, project: &Project, dirty: &[DirtyText<'_>]) -> io::Result<Current> {
        if project.root() != self.root {
            return Err(invalid("history project root does not match the current project"));
        }
        let root = self.project_directory()?;
        let known = indexed(project)?;
        let mut fresh = project.clone();
        fresh.refresh_files().map_err(io::Error::other)?;
        let sources = indexed(&fresh)?;
        if known.iter().any(|path| !sources.contains(path)) {
            return Err(invalid("an indexed history source is missing, a symlink or no longer a regular file"));
        }
        let mut overrides = BTreeMap::new();
        for doc in dirty.iter().filter(|doc| source(FileKind::from_path(doc.path))) {
            let path = doc.path.strip_prefix(&self.root).map_err(|_| invalid("dirty history source outside project"))?;
            if !sources.contains(path) || overrides.insert(path.to_path_buf(), doc).is_some() {
                return Err(invalid("dirty history source is no longer uniquely indexed"));
            }
        }
        let mut files = Vec::new();
        let mut disk = BTreeMap::<PathBuf, CheckedFile>::new();
        let mut total = 0;
        let mut disk_total = 0;
        for relative in &sources {
            root.verify()?;
            let full = self.root.join(relative);
            let parent = Directory::open(full.parent().ok_or_else(|| invalid("invalid history source"))?)?;
            let name = full.file_name().ok_or_else(|| invalid("invalid history source"))?;
            let checked = parent.read(name, MAX_FILE_BYTES)?;
            if disk.values().any(|other| other.same_file(&checked)) {
                return Err(invalid("history contains multiple names for the same source file"));
            }
            charge(&mut disk_total, checked.bytes.len() as u64, self.limit)?;
            let disk_text = std::str::from_utf8(&checked.bytes).map_err(io::Error::other)?;
            let text = if let Some(doc) = overrides.get(relative) {
                if disk_text != doc.original && disk_text != doc.text {
                    return Err(invalid(format!(
                        "{} changed on disk; save or resolve the conflict before comparing or restoring history",
                        relative.display()
                    )));
                }
                doc.text
            } else {
                disk_text
            };
            if text.len() as u64 > MAX_FILE_BYTES {
                return Err(invalid("history source is larger than the file size limit"));
            }
            charge(&mut total, text.len() as u64, self.limit)?;
            files.push(FileText { path: relative.clone(), text: text.to_owned() });
            disk.insert(relative.clone(), checked);
        }
        // A changed source set during capture is not a complete snapshot. This is not a lock
        // over other processes; restore additionally checks each target's exact disk bytes.
        fresh.refresh_files().map_err(io::Error::other)?;
        if indexed(&fresh)? != sources || files.is_empty() {
            return Err(invalid("the indexed project source set changed or is empty; no history snapshot was captured"));
        }
        root.verify()?;
        Ok(Current { files, disk, root })
    }

    fn persist(&self, files: Vec<FileText>, prune: bool) -> io::Result<Entry> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let fingerprint = files.iter().fold(0xcbf29ce484222325_u64, |acc, file| {
            file.path
                .as_os_str()
                .as_encoded_bytes()
                .iter()
                .chain(file.text.as_bytes())
                .fold(acc, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3))
        });
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?;
        let created = now.as_secs();
        let snapshot = Snapshot { root: self.root.clone(), created, fingerprint, files };
        let dir = Directory::open(&self.dir)?;
        // The z prefix sorts after legacy hex-only ids from the same second. publish_new
        // refuses collisions even across processes and timestamps; never replace an old entry.
        let id = loop {
            let id = format!("{created}-z{:09}-{fingerprint:016x}-{:016x}", now.subsec_nanos(), NEXT.fetch_add(1, Ordering::Relaxed));
            let mut stage = dir.stage()?;
            let mut output = BoundedWriter { writer: &mut stage.file, remaining: self.limit };
            serde_json::to_writer(&mut output, &snapshot).map_err(io::Error::other)?;
            output.flush()?;
            match stage.publish_new(OsStr::new(&format!("{id}.json"))) {
                Ok(()) => break id,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        };
        // Use the same bounded, validated reader as History and restore before an entry
        // can be announced or used as the only pre-restore backup.
        let stored = self.checked(&id)?;
        if stored.files != snapshot.files
            || stored.root != snapshot.root
            || stored.created != snapshot.created
            || stored.fingerprint != snapshot.fingerprint
        {
            return Err(invalid("the new history snapshot could not be verified"));
        }
        // A pre-restore backup must not prune the selected snapshot (or another backup).
        // Ordinary capture retains the previous best-effort limit, but never interprets
        // an unreadable/changed label store as permission to discard labelled history.
        if prune
            && let Ok((labels, before)) = self.labels(&dir)
            && let Ok(entries) = self.entries()
        {
            let mut kept = 1;
            for entry in entries.iter().filter(|entry| entry.id != id && !labels.contains_key(&entry.id)) {
                if kept < MAX_ENTRIES {
                    kept += 1;
                } else {
                    let unchanged = self.labels(&dir).is_ok_and(|(_, now)| match (&before, &now) {
                        (None, None) => true,
                        (Some(before), Some(now)) => now.matches(before),
                        _ => false,
                    });
                    if !unchanged || dir.verify().is_err() {
                        break;
                    }
                    let _ = dir.remove(OsStr::new(&format!("{}.json", entry.id)));
                }
            }
        }
        Ok(Entry { id, created, files: snapshot.files.len(), label: None })
    }

    /// Sample the checked current source inventory without creating a snapshot, replacing
    /// a source, refreshing the live project index or publishing recovery.
    pub(crate) fn current_files(&self, project: &Project, dirty: &[DirtyText<'_>]) -> io::Result<crate::HistoryCurrentFiles> {
        let current = self.current(project, dirty)?;
        let dirty_files = dirty.iter().filter(|doc| source(FileKind::from_path(doc.path))).count();
        Ok(crate::HistoryCurrentFiles { files: current.files.into_iter().map(|file| (file.path, file.text)).collect(), dirty_files })
    }

    /// The complete project-relative paths and texts a validated snapshot holds.
    pub fn files(&self, id: &str) -> io::Result<Vec<(PathBuf, String)>> {
        let _root = self.project_directory()?;
        let snapshot = self.checked(id)?;
        Ok(snapshot.files.into_iter().map(|file| (file.path, file.text)).collect())
    }

    pub fn set_label(&self, id: &str, label: &str) -> io::Result<()> {
        let _root = self.project_directory()?;
        self.checked(id)?;
        let label: String = label.trim().chars().filter(|ch| !ch.is_control()).take(MAX_LABEL).collect();
        let dir = Directory::open(&self.dir)?;
        let (mut labels, before) = self.labels(&dir)?;
        if label.is_empty() {
            labels.remove(id);
        } else {
            labels.insert(id.to_owned(), label);
        }
        let text = serde_json::to_vec(&labels).map_err(io::Error::other)?;
        if text.len() as u64 > MAX_LABEL_BYTES {
            return Err(invalid("history labels are too large"));
        }
        let name = OsStr::new(LABELS);
        let mut stage = dir.stage()?;
        stage.file.write_all(&text)?;
        match before {
            Some(before) => {
                stage.file.set_permissions(before.permissions.clone())?;
                let outcome = stage.replace(name, before, &text, MAX_LABEL_BYTES)?;
                if !outcome.committed || outcome.warning.is_some() {
                    return Err(invalid(outcome.warning.unwrap_or_else(|| "history labels changed".into())));
                }
            }
            None => stage.publish_new(name)?,
        }
        Ok(())
    }

    /// Keep the exact checked label bytes used to derive the map, not a later read that
    /// could silently overwrite unrelated edits. Only genuine absence is an empty store.
    fn labels(&self, dir: &Directory) -> io::Result<(BTreeMap<String, String>, Option<CheckedFile>)> {
        match dir.read(OsStr::new(LABELS), MAX_LABEL_BYTES) {
            Ok(file) => {
                let labels = serde_json::from_slice(&file.bytes).map_err(io::Error::other)?;
                Ok((labels, Some(file)))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok((BTreeMap::new(), None)),
            Err(error) => Err(error),
        }
    }

    fn checked(&self, id: &str) -> io::Result<Snapshot> {
        if id.is_empty() || id.len() > 128 || !id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
            return Err(invalid("invalid history id"));
        }
        let file = Directory::open(&self.dir)?.read(OsStr::new(&format!("{id}.json")), self.limit)?;
        let mut snapshot: Snapshot = serde_json::from_slice(&file.bytes).map_err(io::Error::other)?;
        if snapshot.root != self.root {
            return Err(invalid("history entry belongs to another project"));
        }
        let mut total = 0;
        let mut paths = BTreeSet::new();
        for file in &snapshot.files {
            if !valid_relative(&file.path) || !source(FileKind::from_path(&file.path)) || !paths.insert(file.path.clone()) {
                return Err(invalid("history entry has an invalid or duplicate source path"));
            }
            if file.text.len() as u64 > MAX_FILE_BYTES {
                return Err(invalid("history entry source is too large"));
            }
            charge(&mut total, file.text.len() as u64, self.limit)?;
        }
        if snapshot.files.is_empty() {
            return Err(invalid("history entry contains no sources"));
        }
        snapshot.files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(snapshot)
    }

    pub fn entries(&self) -> io::Result<Vec<Entry>> {
        let _root = self.project_directory()?;
        let dir = Directory::open(&self.dir)?;
        let (labels, _) = self.labels(&dir)?;
        let mut entries = Vec::new();
        for item in fs::read_dir(&self.dir)?.flatten() {
            let path = item.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else { continue };
            if path.file_name().and_then(|name| name.to_str()) == Some(LABELS) {
                continue;
            }
            if let Ok(snapshot) = self.checked(id) {
                entries.push(Entry { id: id.to_owned(), created: snapshot.created, files: snapshot.files.len(), label: labels.get(id).cloned() });
            }
        }
        dir.verify()?;
        entries.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
        Ok(entries)
    }

    /// A complete, exact and readable snapshot of the current source state (with checked dirty
    /// buffers in place of their disk text) is required before any overwrite. All existing
    /// targets are checked and staged first. Replacements are atomic per-file, NOT project-wide.
    /// A failure after the backup returns the committed prefix for caller reconciliation.
    pub(crate) fn restore(&self, id: &str, project: &Project, dirty: &[DirtyText<'_>]) -> io::Result<RestoreOutcome> {
        let snapshot = self.checked(id)?;
        let mut current = self.current(project, dirty)?;
        let mut prepared: Vec<(FileText, Stage)> = Vec::with_capacity(snapshot.files.len());
        for file in snapshot.files {
            current.root.verify()?;
            let before = current
                .disk
                .get(&file.path)
                .ok_or_else(|| invalid("history target is missing, a symlink or no longer uniquely indexed; no restore"))?;
            let full = self.root.join(&file.path);
            let parent = Directory::open(full.parent().ok_or_else(|| invalid("invalid history source"))?)?;
            let name = full.file_name().ok_or_else(|| invalid("invalid history source"))?;
            if !parent.read(name, MAX_FILE_BYTES)?.matches(before) {
                return Err(invalid("history target changed during restore preflight"));
            }
            let mut stage = parent.stage()?;
            stage.file.write_all(file.text.as_bytes())?;
            stage.file.set_permissions(before.permissions.clone())?;
            stage.file.sync_all()?;
            prepared.push((file, stage));
        }
        // Always publish a distinct durable backup for restore, even when it duplicates the
        // latest entry (normal capture can dedup). It must be readable before any source write.
        current.root.verify()?;
        let backup = self.persist(current.files.clone(), false)?;
        if self.checked(&backup.id)?.files != current.files {
            return Err(invalid("the complete pre-restore backup could not be verified; no source was replaced"));
        }
        let mut outcome = RestoreOutcome {
            root_guard: current.root,
            backup,
            total: prepared.len(),
            restored: Vec::new(),
            uncertain: Vec::new(),
            source_attempted: false,
            warning: None,
        };
        for (index, (file, stage)) in prepared.into_iter().enumerate() {
            #[cfg(test)]
            if self.fail_restore_at == Some(index) {
                outcome.warning = Some("injected history replacement failure".into());
                break;
            }
            let _ = index;
            if let Err(error) = outcome.root_guard.verify() {
                outcome.warning = Some(error.to_string());
                break;
            }
            let full = self.root.join(&file.path);
            let Some(before) = current.disk.remove(&file.path) else {
                outcome.warning = Some("history target disappeared from preflight".into());
                break;
            };
            let Some(name) = full.file_name() else {
                outcome.warning = Some("invalid history target name".into());
                break;
            };
            match stage.replace_tracked(name, before, file.text.as_bytes(), MAX_FILE_BYTES, &mut outcome.source_attempted) {
                Ok(commit) => {
                    if commit.committed {
                        outcome.restored.push((full, file.text));
                    } else {
                        outcome.uncertain.push(full);
                    }
                    if let Some(warning) = commit.warning {
                        outcome.warning = Some(warning);
                        break;
                    }
                }
                Err(error) => {
                    outcome.warning = Some(format!("{}: {error}", file.path.display()));
                    break;
                }
            }
        }
        Ok(outcome)
    }
}

fn indexed(project: &Project) -> io::Result<BTreeSet<PathBuf>> {
    let mut paths = BTreeSet::new();
    let mut relative_names = BTreeSet::new();
    for file in project.files().iter().filter(|file| source(file.kind)) {
        let relative = file.path.strip_prefix(project.root()).map_err(|_| invalid("indexed history source outside project"))?;
        if !valid_relative(relative)
            || project.relative(&file.path) != file.relative
            || !relative_names.insert(&file.relative)
            || !paths.insert(relative.to_path_buf())
        {
            return Err(invalid("invalid or duplicate indexed history source"));
        }
    }
    Ok(paths)
}

fn source(kind: FileKind) -> bool {
    matches!(kind, FileKind::Tex | FileKind::Typst | FileKind::Bib | FileKind::Class | FileKind::Style)
}

fn valid_relative(path: &Path) -> bool {
    let mut rebuilt = PathBuf::new();
    for part in path.components() {
        let Component::Normal(name) = part else { return false };
        // The index exposes UTF-8 slash-separated names. A literal backslash on Unix
        // or a lossy name would be ambiguous with a different project-relative path.
        if name.to_str().is_none_or(|name| name.contains('\\')) {
            return false;
        }
        rebuilt.push(name);
    }
    !rebuilt.as_os_str().is_empty() && rebuilt.as_os_str() == path.as_os_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, tempfile::TempDir, Project, History) {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("other.tex"), "other").unwrap();
        let project = Project::open(root.path()).unwrap();
        let history = History::open(state.path(), project.root()).unwrap();
        (root, state, project, history)
    }

    #[test]
    fn history_capture_refuses_raw_and_encoded_overflow_without_a_partial_entry() {
        let (root, _state, project, mut history) = fixture();
        history.limit = 512;
        fs::write(root.path().join("main.tex"), "x".repeat(400)).unwrap();
        fs::write(root.path().join("other.tex"), "y".repeat(200)).unwrap();
        assert!(history.current_files(&project, &[]).is_err());
        assert!(history.capture(&project).is_err());
        assert!(history.entries().unwrap().is_empty());
        // Raw bytes are comfortably below 512; escaping NUL to JSON is six bytes each.
        fs::write(root.path().join("main.tex"), "\0".repeat(100)).unwrap();
        fs::write(root.path().join("other.tex"), "small").unwrap();
        assert!(history.capture(&project).is_err());
        assert!(history.entries().unwrap().is_empty());
    }

    #[test]
    fn history_capture_includes_new_sources_and_refuses_failed_or_omitted_indexed_reads() {
        let (root, _state, project, history) = fixture();
        fs::write(root.path().join("other.tex"), [0xff]).unwrap();
        assert!(history.current_files(&project, &[]).is_err());
        assert!(history.capture(&project).is_err());
        assert!(history.entries().unwrap().is_empty());
        fs::write(root.path().join("other.tex"), "other").unwrap();
        fs::write(root.path().join("new.typ"), "new").unwrap();
        let entry = history.capture(&project).unwrap().unwrap();
        let files = history.files(&entry.id).unwrap();
        assert!(files.contains(&(PathBuf::from("new.typ"), "new".to_owned())));
        assert_eq!(files.len(), 3);
        fs::remove_file(root.path().join("other.tex")).unwrap();
        assert!(history.capture(&project).is_err());
        assert_eq!(history.entries().unwrap().len(), 1);
    }

    #[test]
    fn history_restore_refuses_an_unpublishable_exact_backup_before_any_source_write() {
        let (root, _state, project, mut history) = fixture();
        let old = history.capture(&project).unwrap().unwrap();
        let old_name = history.dir.join(format!("{}.json", old.id));
        let old_bytes = fs::read(old_name).unwrap();
        history.limit = old_bytes.len() as u64 + 64;
        // Fits raw text cap, but escape expansion prevents a readable encoded backup.
        let newer = "\0".repeat(100);
        fs::write(root.path().join("main.tex"), &newer).unwrap();
        fs::write(root.path().join("other.tex"), "keep this").unwrap();
        assert!(history.restore(&old.id, &project, &[]).is_err());
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), newer);
        assert_eq!(fs::read_to_string(root.path().join("other.tex")).unwrap(), "keep this");
        assert_eq!(history.entries().unwrap().len(), 1);
    }

    #[test]
    fn history_dedup_is_exact_and_repeated_content_does_not_clobber_older_ids() {
        let (root, _state, project, history) = fixture();
        let first = history.capture(&project).unwrap().unwrap();
        assert!(history.capture(&project).unwrap().is_none());
        fs::write(root.path().join("main.tex"), "second").unwrap();
        let second = history.capture(&project).unwrap().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        let again = history.capture(&project).unwrap().unwrap();
        assert_ne!(first.id, second.id);
        assert_ne!(first.id, again.id);
        assert_eq!(history.files(&first.id).unwrap(), history.files(&again.id).unwrap());
        assert_eq!(history.entries().unwrap().len(), 3);
        // A valid-looking collision fingerprint is only a hint, never proof of equality.
        let mut forged = history.checked(&again.id).unwrap();
        forged.files[0].text = "different".into();
        fs::write(history.dir.join(format!("{}.json", again.id)), serde_json::to_vec(&forged).unwrap()).unwrap();
        let replacement = history.capture(&project).unwrap().unwrap();
        assert_ne!(replacement.id, again.id);
        assert_eq!(history.entries().unwrap().len(), 4);
    }

    #[test]
    fn history_pruning_does_not_discard_labelled_entries_or_prune_on_restore() {
        let (root, _state, project, history) = fixture();
        let oldest = history.capture(&project).unwrap().unwrap();
        history.set_label(&oldest.id, "keep").unwrap();
        for i in 0..MAX_ENTRIES {
            fs::write(root.path().join("main.tex"), format!("source {i}")).unwrap();
            history.capture(&project).unwrap().unwrap();
        }
        let entries = history.entries().unwrap();
        assert_eq!(entries.len(), MAX_ENTRIES + 1);
        assert_eq!(entries.last().unwrap().label.as_deref(), Some("keep"));
        let before = history.files(&oldest.id).unwrap();
        let selected = entries[entries.len() - 2].id.clone();
        let selected_content = history.files(&selected).unwrap();
        let outcome = history.restore(&selected, &project, &[]).unwrap();
        assert!(outcome.warning.is_none());
        assert_eq!(history.files(&oldest.id).unwrap(), before);
        assert_eq!(history.files(&selected).unwrap(), selected_content);
        assert_eq!(history.entries().unwrap().len(), MAX_ENTRIES + 2);
        assert!(history.files(&outcome.backup.id).is_ok());
        // Corrupt metadata is not empty metadata; neither label changes nor retention
        // may discard previous data because the store could not be read.
        let labels = history.dir.join(LABELS);
        fs::write(&labels, "not valid JSON").unwrap();
        assert!(history.set_label(&oldest.id, "overwrite").is_err());
        assert_eq!(fs::read_to_string(&labels).unwrap(), "not valid JSON");
        let current = history.current(&project, &[]).unwrap();
        history.persist(current.files, true).unwrap();
        for entry in entries {
            assert!(history.files(&entry.id).is_ok());
        }
        assert!(history.files(&outcome.backup.id).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn history_labels_refuse_symlink_or_fifo_without_overwriting_metadata() {
        let (_root, _state, project, history) = fixture();
        let old = history.capture(&project).unwrap().unwrap();
        let dummy = tempfile::tempdir().unwrap();
        let outside = dummy.path().join("outside.json");
        fs::write(&outside, "{\"private\":\"outside dummy\"}").unwrap();
        let labels = history.dir.join(LABELS);
        std::os::unix::fs::symlink(&outside, &labels).unwrap();
        assert!(history.entries().is_err());
        assert!(history.set_label(&old.id, "not allowed").is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "{\"private\":\"outside dummy\"}");
        assert!(fs::symlink_metadata(&labels).unwrap().file_type().is_symlink());
        fs::remove_file(&labels).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(&labels).status().unwrap().success());
        assert!(history.entries().is_err());
        assert!(history.set_label(&old.id, "not allowed").is_err());
        assert!(history.checked(&old.id).is_ok());
    }

    #[test]
    fn history_refuses_a_replaced_project_root_even_with_identical_indexed_names() {
        let parent = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let root = parent.path().join("project");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("main.tex"), "original project").unwrap();
        let project = Project::open(&root).unwrap();
        let history = History::open(state.path(), project.root()).unwrap();
        let old = history.capture(&project).unwrap().unwrap();
        let moved = parent.path().join("moved-project");
        fs::rename(&root, &moved).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(root.join("main.tex"), "unrelated new project").unwrap();
        assert!(history.capture(&project).is_err());
        assert!(history.current_files(&project, &[]).is_err());
        assert!(history.restore(&old.id, &project, &[]).is_err());
        assert!(history.entries().is_err());
        assert!(history.files(&old.id).is_err());
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), "unrelated new project");
        assert_eq!(fs::read_to_string(moved.join("main.tex")).unwrap(), "original project");
        assert_eq!(history.checked(&old.id).unwrap().files[0].text, "original project");
    }

    #[test]
    fn history_rejects_malformed_duplicate_and_missing_restore_targets_without_writes() {
        let (root, _state, mut project, history) = fixture();
        let entry = history.capture(&project).unwrap().unwrap();
        let mut snapshot = history.checked(&entry.id).unwrap();
        snapshot.files.push(snapshot.files[0].clone());
        fs::write(history.dir.join("duplicate.json"), serde_json::to_vec(&snapshot).unwrap()).unwrap();
        assert!(history.files("duplicate").is_err());
        assert!(history.restore("duplicate", &project, &[]).is_err());
        snapshot.files.pop();
        snapshot.files[0].path = PathBuf::from("../escape.tex");
        fs::write(history.dir.join("malformed.json"), serde_json::to_vec(&snapshot).unwrap()).unwrap();
        assert!(history.files("malformed").is_err());
        assert!(history.restore("malformed", &project, &[]).is_err());
        fs::write(root.path().join("main.tex"), "keep newer").unwrap();
        fs::remove_file(root.path().join("other.tex")).unwrap();
        project.refresh_files().unwrap();
        assert!(history.restore(&entry.id, &project, &[]).is_err());
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "keep newer");
        assert!(!root.path().join("other.tex").exists());
        assert_eq!(history.entries().unwrap().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn history_refuses_aliases_and_symlink_or_fifo_substitution() {
        let (root, _state, mut project, history) = fixture();
        fs::hard_link(root.path().join("main.tex"), root.path().join("alias.tex")).unwrap();
        assert!(history.capture(&project).is_err());
        fs::remove_file(root.path().join("alias.tex")).unwrap();
        let entry = history.capture(&project).unwrap().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("dummy.tex"), "outside dummy").unwrap();
        let other = root.path().join("other.tex");
        fs::remove_file(&other).unwrap();
        std::os::unix::fs::symlink(outside.path().join("dummy.tex"), &other).unwrap();
        assert!(history.capture(&project).is_err());
        assert!(history.current_files(&project, &[]).is_err());
        assert!(history.restore(&entry.id, &project, &[]).is_err());
        assert_eq!(fs::read_to_string(outside.path().join("dummy.tex")).unwrap(), "outside dummy");
        fs::remove_file(&other).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(&other).status().unwrap().success());
        assert!(history.capture(&project).is_err());
        assert!(history.current_files(&project, &[]).is_err());
        assert!(history.restore(&entry.id, &project, &[]).is_err());
        project.refresh_files().unwrap();
        // Even a fresh index without that target cannot restore it, recreate it or use a partial backup.
        assert!(history.restore(&entry.id, &project, &[]).is_err());
    }
}
