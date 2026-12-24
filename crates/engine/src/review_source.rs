//! Read and activate only indexed local text files referenced by untrusted review comments.
use std::{
    fs::{self, File},
    io::{self, Read as _, Write as _},
    path::{Component, Path, PathBuf},
};

use pho_typeset_project::{MAX_FILE_BYTES, Project};

use crate::{BufferEdit, Document, EngineError, Result, Session, archive, char_to_byte, search};

fn unavailable() -> EngineError {
    EngineError::Io("review target is not an available indexed regular project file".into())
}

pub(crate) fn indexed_path(project: &Project, relative: &str) -> Result<PathBuf> {
    let relative_path = Path::new(relative);
    if relative_path.as_os_str().is_empty() || !relative_path.components().all(|part| matches!(part, Component::Normal(_))) {
        return Err(unavailable());
    }
    let path = project.root().join(relative_path);
    let mut indexed = project.files().iter().filter(|file| file.relative == relative);
    let file = indexed.next().ok_or_else(unavailable)?;
    if indexed.next().is_some() || file.path != path || !file.kind.is_text() {
        return Err(unavailable());
    }
    Ok(path)
}

/// Compare the actual opened handle with its current name, never accepting a reparse point.
fn same_file(handle: &File, path: &Path) -> io::Result<bool> {
    let opened = handle.metadata()?;
    let named = fs::symlink_metadata(path)?;
    if opened.is_file() != named.is_file() || opened.is_dir() != named.is_dir() || named.file_type().is_symlink() {
        return Ok(false);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(opened.dev() == named.dev() && opened.ino() == named.ino())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        Ok(opened.file_attributes() & 0x0400 == 0
            && named.file_attributes() & 0x0400 == 0
            && same_file::Handle::from_file(handle.try_clone()?)? == same_file::Handle::from_path(path)?)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (opened, named);
        Ok(false)
    }
}

fn same_open_directory(first: &File, second: &File) -> io::Result<bool> {
    let first_meta = first.metadata()?;
    let second_meta = second.metadata()?;
    if !first_meta.is_dir() || !second_meta.is_dir() {
        return Ok(false);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(first_meta.dev() == second_meta.dev() && first_meta.ino() == second_meta.ino())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        Ok(first_meta.file_attributes() & 0x0400 == 0
            && second_meta.file_attributes() & 0x0400 == 0
            && same_file::Handle::from_file(first.try_clone()?)? == same_file::Handle::from_file(second.try_clone()?)?)
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(false)
    }
}

fn invalid_path() -> io::Error {
    io::Error::other("review path is not an unchanged regular file under its checked directory")
}

struct CheckedRoot {
    directory: File,
    // Windows directory handles disallow delete sharing; retaining every ancestor prevents
    // junction/rename substitution between the full-path opens below.
    #[cfg(windows)]
    _ancestors: Vec<File>,
}

/// Unlike opening an absolute path with NOFOLLOW on its leaf, this checks every ancestor.
fn open_absolute_directory(root: &Path) -> io::Result<CheckedRoot> {
    #[cfg(unix)]
    {
        use rustix::fs::{Mode, OFlags, openat};
        let mut parts = root.components();
        if parts.next() != Some(Component::RootDir) {
            return Err(invalid_path());
        }
        let mut directory = archive::open_directory(Path::new("/"))?;
        for part in parts {
            let Component::Normal(name) = part else { return Err(invalid_path()) };
            directory = File::from(openat(&directory, name, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?);
        }
        Ok(CheckedRoot { directory })
    }
    #[cfg(windows)]
    {
        if !root.is_absolute() {
            return Err(invalid_path());
        }
        let mut guards = Vec::new();
        for ancestor in root.ancestors().collect::<Vec<_>>().into_iter().rev().filter(|p| p.is_absolute()) {
            guards.push(archive::open_directory(ancestor)?);
        }
        let directory = guards.pop().ok_or_else(invalid_path)?;
        Ok(CheckedRoot { directory, _ancestors: guards })
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = root;
        Err(io::Error::other("secure review path traversal is unsupported on this platform"))
    }
}

/// Lifetime identity pin without preventing normal root renames on Windows. Per-operation
/// checked root handles still retain ancestors with no delete sharing.
pub(crate) fn pin_project_root(root: &Path) -> io::Result<File> {
    let checked = open_absolute_directory(root)?;
    #[cfg(unix)]
    let pin = checked.directory.try_clone()?;
    #[cfg(windows)]
    let pin = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().read(true).share_mode(1 | 2 | 4).custom_flags(0x0200_0000 | 0x0020_0000).open(root)?
    };
    #[cfg(not(any(unix, windows)))]
    let pin: File = return Err(invalid_path());
    if root.canonicalize().ok().as_deref() != Some(root) || !same_open_directory(&checked.directory, &pin)? || !same_file(&checked.directory, root)? {
        return Err(invalid_path());
    }
    Ok(pin)
}

/// Opaque per-operation guard for UI decision and explicit Save boundaries. Windows holds
/// no-delete-sharing ancestors for its lifetime; Unix identity is rechecked at operation start,
/// not a lock against another process subsequently renaming a directory.
pub struct ReviewProjectGuard(CheckedRoot);

fn verify(root: &Path, root_handle: &File, path: &Path, file: &File) -> io::Result<()> {
    // A renamed directory, changed path spelling or substituted ancestor must not authorize
    // an untrusted comment to navigate through a link. Reads use the already checked handle.
    if root.canonicalize().ok().as_deref() != Some(root)
        || path.canonicalize().ok().as_deref() != Some(path)
        || !same_file(root_handle, root).unwrap_or(false)
        || !same_file(file, path).unwrap_or(false)
        || !file.metadata().is_ok_and(|meta| meta.is_file())
    {
        return Err(invalid_path());
    }
    Ok(())
}

/// A bounded read of a deliberately selected review-state/JSON file, not a source reference
/// from untrusted comment metadata. The user settings or file picker may intentionally name a
/// symlinked directory (e.g. macOS /var); resolve that authorized parent once, then traverse
/// every component of its canonical path without following links. Never follow the final file.
pub fn read_review_state_file(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let named_parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = named_parent.canonicalize()?;
    let target = parent.join(path.file_name().ok_or_else(invalid_path)?);
    let root = open_absolute_directory(&parent)?;
    let mut file = archive::open_beneath(&root.directory, &parent, &target)?.ok_or_else(invalid_path)?;
    let verify_path = || {
        if named_parent.canonicalize().ok().as_deref() != Some(parent.as_path()) {
            return Err(invalid_path());
        }
        verify(&parent, &root.directory, &target, &file)
    };
    verify_path()?;
    // A byte beyond the limit allows the caller to distinguish an oversized file.
    let mut bytes = Vec::new();
    (&mut file).take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if named_parent.canonicalize().ok().as_deref() != Some(parent.as_path()) {
        return Err(invalid_path());
    }
    verify(&parent, &root.directory, &target, &file)?;
    Ok(bytes)
}

/// Publish a deliberately picked legacy exchange file at a new, external name.
/// The chosen *existing* parent is canonicalized, pinned and checked; the
/// private state roots and every destination ancestor are compared by name and
/// checked directory identity (including aliases). No mkdir, no overwrite,
/// and no use of a path supplied by feedback metadata. As for other checked
/// publication, a hostile concurrent directory move is not a global CAS.
pub fn publish_legacy_review_export(path: &Path, private_roots: &[&Path], bytes: &[u8]) -> io::Result<()> {
    use crate::history_io::Directory;

    const LIMIT: u64 = 512 * 1024;
    if bytes.len() as u64 > LIMIT || !path.is_absolute() || private_roots.is_empty() || private_roots.len() > 2 {
        return Err(invalid_path());
    }
    let name = path.file_name().ok_or_else(invalid_path)?;
    crate::review_exchange::validate_path(name.to_str().ok_or_else(invalid_path)?).map_err(io::Error::other)?;
    let named_parent = path.parent().ok_or_else(invalid_path)?;
    let parent = named_parent.canonicalize()?;
    // The app root and the configured recovery root can have different actual
    // canonical locations (e.g. recovery is a deliberate directory alias).
    // Both must be verified; neither missing/unavailable root authorizes export.
    let protected = private_roots
        .iter()
        .map(|named| {
            let canonical = named.canonicalize()?;
            let directory = Directory::open(&canonical)?;
            let pin = directory.pin_identity()?;
            Ok::<_, io::Error>((*named, canonical, directory, pin))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let parent_dir = Directory::open(&parent)?;
    let parent_pin = parent_dir.pin_identity()?;
    let checked = || -> io::Result<()> {
        if named_parent.canonicalize().ok().as_deref() != Some(parent.as_path()) {
            return Err(invalid_path());
        }
        parent_dir.verify_identity(&parent_pin)?;
        let refuse = || io::Error::other("review export must be outside the private application and recovery state directories");
        for (named, canonical, directory, pin) in &protected {
            if named.canonicalize().ok().as_deref() != Some(canonical.as_path()) {
                return Err(invalid_path());
            }
            directory.verify_identity(pin)?;
            if parent.starts_with(canonical) || named_parent.starts_with(named) || named_parent.starts_with(canonical) {
                return Err(refuse());
            }
        }
        for ancestor in parent.ancestors().filter(|ancestor| ancestor.is_absolute()) {
            let directory = Directory::open(ancestor)?;
            for (_, _, _, pin) in &protected {
                if directory.matches_identity(pin)? {
                    return Err(refuse());
                }
            }
        }
        Ok(())
    };
    checked()?;
    let mut stage = parent_dir.stage()?;
    stage.file.write_all(bytes)?;
    checked()?;
    stage
        .publish_new(name)
        .map_err(|error| io::Error::other(format!("review export not verified; inspect the chosen destination before retrying: {error}")))?;
    checked().map_err(|error| io::Error::other(format!("review export published but its location could not be verified: {error}")))?;
    let readback =
        parent_dir.read(name, LIMIT).map_err(|error| io::Error::other(format!("review export publication could not be verified: {error}")))?;
    if readback.bytes != bytes {
        return Err(io::Error::other("review export publication could not be verified; inspect the chosen destination before retrying"));
    }
    Ok(())
}

/// A live, non-serializable undo receipt. Never reconstruct it from comments or a draft.
#[derive(Clone)]
pub struct ReviewEditToken {
    root: PathBuf,
    path: PathBuf,
    relative: String,
    before: String,
    after: String,
    was_dirty: bool,
    revision: u64,
    receipt: u64,
}

impl ReviewEditToken {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn relative(&self) -> &str {
        &self.relative
    }
}

impl Session {
    /// Reject a different real directory occupying the same path as the opened project.
    pub fn review_project_guard(&self) -> Result<ReviewProjectGuard> {
        let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root();
        let pin = self.review_root_pin.as_ref().ok_or_else(unavailable)?;
        let checked = open_absolute_directory(root).map_err(|_| unavailable())?;
        if root.canonicalize().ok().as_deref() != Some(root)
            || !same_open_directory(pin, &checked.directory).unwrap_or(false)
            || !same_file(&checked.directory, root).unwrap_or(false)
        {
            return Err(unavailable());
        }
        Ok(ReviewProjectGuard(checked))
    }

    /// Verify membership and read from the securely opened file, or use its current open buffer.
    /// Even an already-open buffer needs a regular indexed path at the time of navigation.
    pub fn review_source(&self, relative: &str) -> Result<(PathBuf, String)> {
        self.review_source_inner(relative, true)
    }

    fn review_source_inner(&self, relative: &str, live: bool) -> Result<(PathBuf, String)> {
        self.review_source_limited(relative, live, MAX_FILE_BYTES)
    }

    /// Same indexed, pinned and checked source boundary with a smaller caller's read cap.
    pub(crate) fn review_source_limited(&self, relative: &str, live: bool, limit: u64) -> Result<(PathBuf, String)> {
        let limit = limit.min(MAX_FILE_BYTES);
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let path = indexed_path(project, relative)?;
        let root = project.root();
        let ReviewProjectGuard(root_handle) = self.review_project_guard()?;
        let mut file = archive::open_beneath(&root_handle.directory, root, &path).map_err(|_| unavailable())?.ok_or_else(unavailable)?;
        verify(root, &root_handle.directory, &path, &file).map_err(|_| unavailable())?;
        let text = if let Some(document) = live.then(|| self.documents.iter().find(|doc| doc.path == path)).flatten() {
            if document.text.len() as u64 > limit {
                return Err(unavailable());
            }
            document.text.clone()
        } else {
            if file.metadata().map_err(|_| unavailable())?.len() > limit {
                return Err(unavailable());
            }
            let mut bytes = Vec::new();
            (&mut file).take(limit + 1).read_to_end(&mut bytes).map_err(|_| unavailable())?;
            if bytes.len() as u64 > limit {
                return Err(unavailable());
            }
            String::from_utf8(bytes).map_err(|_| unavailable())?
        };
        verify(root, &root_handle.directory, &path, &file).map_err(|_| unavailable())?;
        Ok((path, text))
    }

    /// Activate the reviewed snapshot, after revalidating the indexed path and content.
    /// Do not call the general path-based file opener, which would resolve untrusted links.
    pub fn open_review_source(&mut self, relative: &str, expected: &str) -> Result<usize> {
        let (path, text) = self.review_source(relative)?;
        if text != expected {
            return Err(EngineError::Io("the review target changed; select the comment again".into()));
        }
        let index = if let Some(index) = self.documents.iter().position(|doc| doc.path == path) {
            index
        } else {
            self.documents.push(Document { path, relative: relative.to_owned(), original: text.clone(), text, dirty: false });
            self.documents.len() - 1
        };
        self.active = Some(index);
        Ok(index)
    }

    /// Acceptance needs real recovery storage; a no-op checkpoint is not a backup.
    pub fn review_recovery_available(&self) -> bool {
        self.recovery.is_some()
    }

    /// Apply exactly one checked review replacement to the editor, never the source on disk.
    pub fn apply_review_edit(
        &mut self,
        relative: &str,
        expected: &str,
        range: std::ops::Range<usize>,
        original: &str,
        replacement: &str,
    ) -> Result<ReviewEditToken> {
        if self.local_reference.is_some() {
            return Err(crate::local_bib_import::pending_error());
        }
        if !self.review_recovery_available() {
            return Err(EngineError::Io("review acceptance requires recovery storage".into()));
        }
        let _guard = self.review_project_guard()?;
        let (path, text) = self.review_source(relative)?;
        if text != expected || self.has_pending_draft(&path) {
            return Err(EngineError::SourceChanged(path));
        }
        let invalid = || EngineError::Io("the review selection is stale, ambiguous or too large".into());
        if original.is_empty()
            || original == replacement
            || range.start >= range.end
            || range.end > text.chars().count()
            || replacement.chars().count() > 12_000
        {
            return Err(invalid());
        }
        let begin = char_to_byte(&text, range.start);
        let end = char_to_byte(&text, range.end);
        if text.get(begin..end) != Some(original) || text.find(original) != Some(begin) {
            return Err(invalid());
        }
        let next = begin + text[begin..].chars().next().ok_or_else(invalid)?.len_utf8();
        if text[next..].contains(original) {
            return Err(invalid());
        }
        search::size_check(&text, original, replacement, 1)?;
        let mut after = text.clone();
        after.replace_range(begin..end, replacement);
        let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_owned();
        let index = self.open_review_source(relative, &text)?;
        let was_dirty = self.documents[index].dirty;
        self.apply_transaction_inner(vec![BufferEdit { path: path.clone(), before: text.clone(), after: after.clone() }], false)?;
        static NEXT_RECEIPT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let receipt = NEXT_RECEIPT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.last_review_receipt = Some(receipt);
        Ok(ReviewEditToken { root, path, relative: relative.to_owned(), before: text, after, was_dirty, revision: self.revision, receipt })
    }

    /// A review receipt can only undo its exact, still-live single transaction.
    pub fn can_undo_review_edit(&self, token: &ReviewEditToken) -> bool {
        self.project.as_ref().is_some_and(|project| project.root() == token.root)
            && self.revision == token.revision
            && self.last_review_receipt == Some(token.receipt)
            && self.last_transaction.as_ref().is_some_and(|transaction| {
                transaction.revision == token.revision
                    && transaction.edits.len() == 1
                    && transaction.edits[0].path == token.path
                    && transaction.edits[0].before == token.before
                    && transaction.edits[0].after == token.after
            })
            && self.documents.iter().any(|doc| doc.path == token.path && doc.dirty && doc.text == token.after)
            && !self.has_pending_draft(&token.path)
    }

    pub fn undo_review_edit(&mut self, token: &ReviewEditToken) -> Result<()> {
        if !self.can_undo_review_edit(token) {
            return Err(EngineError::Io("the review transaction is no longer the last unchanged edit".into()));
        }
        let _guard = self.review_project_guard()?;
        let (_, current) = self.review_source(&token.relative)?;
        if current != token.after {
            return Err(EngineError::SourceChanged(token.path.clone()));
        }
        // Only the checked receipt can release the generic transaction guard.
        let receipt = self.last_review_receipt.take();
        if let Err(error) = self.undo_last_transaction_inner(false) {
            self.last_review_receipt = receipt;
            return Err(error);
        }
        if let Some(doc) = self.documents.iter_mut().find(|doc| doc.path == token.path) {
            // Undo restores any pre-existing unsaved source as well as its original dirty state.
            doc.dirty = token.was_dirty || doc.text != doc.original;
        }
        Ok(())
    }

    /// A manual reconciliation may record a review decision only against available, saved source.
    /// A live clean buffer must still match the securely read disk text.
    pub fn review_saved_source(&self, relative: &str) -> Result<()> {
        let (path, disk) = self.review_source_inner(relative, false)?;
        if self.has_pending_draft(&path)
            || self.documents.iter().any(|doc| doc.path == path && (doc.dirty || doc.text != disk || doc.original != disk))
        {
            return Err(EngineError::SourceChanged(path));
        }
        Ok(())
    }

    /// Only a verified, clean, explicitly saved buffer can finalize the live acceptance.
    pub fn review_edit_saved(&self, token: &ReviewEditToken) -> bool {
        self.project.as_ref().is_some_and(|project| project.root() == token.root)
            && !self.has_pending_draft(&token.path)
            && self.documents.iter().any(|doc| doc.path == token.path && !doc.dirty && doc.text == token.after && doc.original == token.after)
            && self.review_source_inner(&token.relative, false).is_ok_and(|(path, text)| path == token.path && text == token.after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_edit_guards_range_uniqueness_recovery_and_size() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        fs::write(&path, "🦀 aaa xyz").unwrap();
        let mut session = Session::with_recovery(storage.path().join("recovery"));
        session.open_project(root.path()).unwrap();
        let before = session.active_document().unwrap().text.clone();
        let revision = session.revision();
        // Even an exact overlapping quote is ambiguous; wrong UTF-8 char range and cap fail too.
        assert!(session.apply_review_edit("main.tex", &before, 2..4, "aa", "x").is_err());
        assert!(session.apply_review_edit("main.tex", &before, 3..6, "xyz", "x").is_err());
        assert!(session.apply_review_edit("main.tex", &before, 6..9, "xyz", &"x".repeat(12_001)).is_err());
        assert_eq!(session.revision(), revision);
        assert_eq!(session.active_document().unwrap().text, before);
        let token = session.apply_review_edit("main.tex", &before, 6..9, "xyz", "đề").unwrap();
        session.checkpoint_recovery().unwrap();
        assert!(session.can_undo_review_edit(&token));
        assert!(session.undo_last_transaction().is_err()); // generic Undo cannot bypass review metadata
        assert_eq!(session.active_document().unwrap().text, "🦀 aaa đề");
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        session.undo_review_edit(&token).unwrap();
        session.checkpoint_recovery().unwrap();
        assert!(!session.can_undo_review_edit(&token));
        assert_eq!(session.active_document().unwrap().text, before);
        assert!(!session.active_document().unwrap().dirty);

        let second = session.apply_review_edit("main.tex", &before, 6..9, "xyz", "đề").unwrap();
        assert!(session.can_undo_review_edit(&second));
        session.execute("file.close", &serde_json::json!({"index": 0, "discard": true})).unwrap();
        session.open_file(&path).unwrap();
        assert!(!session.can_undo_review_edit(&second));
        assert!(session.undo_last_transaction().is_err());
        assert_eq!(session.active_document().unwrap().text, before);
    }

    #[cfg(unix)]
    #[test]
    fn review_edit_defers_unrelated_index_reads_until_explicit_save() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let recovery = tempfile::tempdir().unwrap();
        let sibling = root.path().join("sibling.tex");
        let special = root.path().join("other.tex");
        let dummy = outside.path().join("dummy.tex");
        fs::write(root.path().join("main.tex"), "quote").unwrap();
        fs::write(&sibling, r"\label{indexed}").unwrap();
        fs::write(&special, r"\label{previous}").unwrap();
        fs::write(&dummy, r"\label{outside_dummy}").unwrap();
        let mut session = Session::with_recovery(recovery.path().join("recovery"));
        session.open_project(root.path()).unwrap();
        assert!(session.label_choices().contains(&"indexed".into()));
        fs::remove_file(&sibling).unwrap();
        fs::remove_file(&special).unwrap();
        std::os::unix::fs::symlink(&dummy, &sibling).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(&special).status().unwrap().success());

        let receipt = session.apply_review_edit("main.tex", "quote", 0..5, "quote", r"\label{accepted}").unwrap();
        assert!(session.label_choices().contains(&"accepted".into())); // open buffer, not a disk rescan
        assert!(!session.label_choices().contains(&"outside_dummy".into()));
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "quote");
        session.undo_review_edit(&receipt).unwrap();
        assert!(!session.label_choices().contains(&"accepted".into()));
        assert!(!session.label_choices().contains(&"outside_dummy".into()));
        assert_eq!(fs::read_to_string(&dummy).unwrap(), r"\label{outside_dummy}");
    }

    #[test]
    fn review_edit_bibliography_uses_live_buffer_without_replacing_saved_cache() {
        let root = tempfile::tempdir().unwrap();
        let recovery = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "document").unwrap();
        let source = "@article{oldkey, title={Citation}}";
        let bib = root.path().join("refs.bib");
        fs::write(&bib, source).unwrap();
        let mut session = Session::with_recovery(recovery.path().join("recovery"));
        session.open_project(root.path()).unwrap();
        assert!(session.bibliography().find("oldkey").is_some());
        let start = source.find("oldkey").unwrap();
        let receipt = session.apply_review_edit("refs.bib", source, start..start + "oldkey".len(), "oldkey", "newkey").unwrap();
        assert!(session.bibliography().find("oldkey").is_some()); // saved cache
        assert!(session.live_bibliography().find("newkey").is_some());
        assert!(session.live_bibliography().find("oldkey").is_none());
        session.undo_review_edit(&receipt).unwrap();
        assert!(session.live_bibliography().find("oldkey").is_some());
        assert!(session.live_bibliography().find("newkey").is_none());
        assert_eq!(fs::read_to_string(bib).unwrap(), source);
    }

    #[test]
    fn review_source_requires_exact_indexed_relative_path_and_rechecks_content() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "original").unwrap();
        fs::create_dir(root.path().join("sections")).unwrap();
        fs::write(root.path().join("sections/method.tex"), "🦀 đề").unwrap();
        fs::write(root.path().join("figure.png"), "not source").unwrap();
        fs::write(outside.path().join("outside.tex"), "private").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        fs::write(root.path().join("created-after-index.tex"), "new").unwrap();
        for invalid in ["", "../outside.tex", "./main.tex", "sections/../main.tex", "sections//method.tex", "created-after-index.tex", "figure.png"] {
            assert!(session.review_source(invalid).is_err(), "{invalid}");
            assert!(session.open_review_source(invalid, "private").is_err(), "{invalid}");
        }
        assert!(session.review_source(outside.path().join("outside.tex").to_str().unwrap()).is_err());
        assert_eq!(session.active_document().unwrap().relative, "main.tex");
        assert_eq!(session.documents().len(), 1);
        session.active_document_mut().unwrap().text = "unsaved".into();
        session.mark_dirty(0);
        assert_eq!(session.review_source("main.tex").unwrap().1, "unsaved");
        let (_, text) = session.review_source("sections/method.tex").unwrap();
        assert_eq!(text, "🦀 đề");
        fs::write(root.path().join("sections/method.tex"), "changed").unwrap();
        assert!(session.open_review_source("sections/method.tex", &text).is_err());
        assert_eq!(session.active_document().unwrap().relative, "main.tex");
        assert_eq!(session.documents().len(), 1);
        session.open_review_source("sections/method.tex", "changed").unwrap();
        assert_eq!(session.active_document().unwrap().text, "changed");
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "original");
        fs::remove_file(root.path().join("sections/method.tex")).unwrap();
        assert!(session.review_source("sections/method.tex").is_err());
    }

    #[test]
    fn review_source_refuses_invalid_utf8_and_oversized_disk_or_buffer() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("bad.tex"), [0xff, 0xfe]).unwrap();
        fs::File::create(root.path().join("large.tex")).unwrap().set_len(MAX_FILE_BYTES + 1).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(session.review_source("bad.tex").is_err());
        assert!(session.review_source("large.tex").is_err());
        assert!(session.open_review_source("bad.tex", "anything").is_err());
        session.active_document_mut().unwrap().text = "a".repeat(MAX_FILE_BYTES as usize + 1);
        session.mark_dirty(0);
        assert!(session.review_source("main.tex").is_err());
        assert_eq!(session.documents().len(), 1);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "main");
    }

    #[cfg(unix)]
    #[test]
    fn review_source_rejects_symlinked_ancestor_above_project_root() {
        let sandbox = tempfile::tempdir().unwrap();
        let parent = sandbox.path().join("parent");
        let project = parent.join("project");
        let decoy = sandbox.path().join("decoy");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(decoy.join("project")).unwrap();
        fs::write(project.join("main.tex"), "inside").unwrap();
        fs::write(decoy.join("project/main.tex"), "outside dummy").unwrap();
        let mut session = Session::new();
        session.open_project(&project).unwrap();
        fs::rename(&parent, sandbox.path().join("original-parent")).unwrap();
        std::os::unix::fs::symlink(&decoy, &parent).unwrap();
        assert!(open_absolute_directory(&project).is_err());
        assert!(session.review_source("main.tex").is_err());
        assert!(session.open_review_source("main.tex", "outside dummy").is_err());
        assert_eq!(session.active_document().unwrap().text, "inside");
        assert_eq!(fs::read_to_string(decoy.join("project/main.tex")).unwrap(), "outside dummy");
    }

    #[cfg(unix)]
    #[test]
    fn review_source_rejects_symlink_and_fifo_substitutions_even_for_indexed_files() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::create_dir(root.path().join("sections")).unwrap();
        fs::write(root.path().join("sections/method.tex"), "inside").unwrap();
        fs::write(root.path().join("fifo.tex"), "old").unwrap();
        fs::write(outside.path().join("method.tex"), "outside secret").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let file = root.path().join("sections/method.tex");
        fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(outside.path().join("method.tex"), &file).unwrap();
        assert!(session.review_source("sections/method.tex").is_err());
        fs::remove_file(&file).unwrap();
        fs::rename(root.path().join("sections"), root.path().join("sections-original")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("sections")).unwrap();
        assert!(session.review_source("sections/method.tex").is_err());
        assert!(session.open_review_source("sections/method.tex", "outside secret").is_err());
        let fifo = root.path().join("fifo.tex");
        fs::remove_file(&fifo).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        assert!(session.review_source("fifo.tex").is_err());
        assert_eq!(session.documents().len(), 1);
        assert_eq!(fs::read_to_string(outside.path().join("method.tex")).unwrap(), "outside secret");
    }
}
