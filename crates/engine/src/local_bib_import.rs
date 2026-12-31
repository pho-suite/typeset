//! Exact local-reference buffer insertion and explicit guarded publication. The chosen
//! external library is never written, and its contents never authorize a build or source path.
use std::{
    collections::{HashMap, HashSet},
    io::{self, Write as _},
    path::{Component, Path, PathBuf},
};

use pho_typeset_bib::{BibIssue, Bibliography, IssueSeverity, LOCAL_BIB_MAX_BYTES, parse_local_entries};
use pho_typeset_project::FileKind;

use crate::{
    BufferEdit, Document, EngineError, Result, Session,
    history_io::{Directory, RootIdentity},
    local_bib::{LocalBibLibrary, LocalBibPreview},
    recovery::Draft,
};

const MAX_FILES: usize = 128;
const MAX_BYTES: usize = 16 * 1024 * 1024;

fn error(message: impl ToString) -> EngineError {
    EngineError::Io(message.to_string())
}

fn io_error(error: io::Error) -> EngineError {
    EngineError::Io(error.to_string())
}

pub(crate) fn pending_error() -> EngineError {
    error("Save, undo, or explicitly discard the pending local-reference draft first")
}

struct SampledBib {
    relative: String,
    path: PathBuf,
    disk: String,
    text: String,
    dirty: bool,
    parent_pin: RootIdentity,
    file_pin: RootIdentity,
}

struct BibSample {
    files: Vec<SampledBib>,
    keys: HashSet<String>,
}

impl BibSample {
    fn find(&self, relative: &str) -> Result<&SampledBib> {
        self.files.iter().find(|file| file.relative == relative).ok_or_else(|| error("choose an existing indexed project bibliography"))
    }

    // All paths are supplied in the buffer map, so the tolerant bibliography projection does
    // not open a path on disk while the manual-reference draft is active.
    fn bibliography(&self, replacement: Option<(&Path, &str)>) -> Bibliography {
        let buffers: HashMap<_, _> = self
            .files
            .iter()
            .map(|file| {
                let text = replacement.filter(|(path, _)| *path == file.path).map_or(file.text.as_str(), |(_, text)| text);
                (file.path.clone(), text.to_owned())
            })
            .collect();
        Bibliography::load_with_buffers(self.files.iter().map(|file| file.path.clone()), &buffers)
    }
}

/// Non-serializable preview for a particular source sample, project, target and buffer revision.
/// Construct only after a separate destination choice; revalidate the complete plan on Add.
pub struct LocalBibImportPlan {
    root: PathBuf,
    source: PathBuf,
    source_pin: RootIdentity,
    destination: PathBuf,
    relative: String,
    key: String,
    raw: String,
    before: String,
    after: String,
    disk: String,
    was_dirty: bool,
    parent_pin: RootIdentity,
    file_pin: RootIdentity,
    revision: u64,
}

impl LocalBibImportPlan {
    pub fn destination(&self) -> &Path {
        &self.destination
    }

    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub fn project_root(&self) -> &Path {
        &self.root
    }

    pub fn key(&self) -> &str {
        &self.key
    }
}

struct UndoReference {
    before: String,
    after: String,
    was_dirty: bool,
    revision: u64,
}

/// One manual-only reference draft per project session. On recovery the flag persists but
/// ephemeral undo/source identity receipts do not; never reopen an external library on restore.
pub(crate) struct LocalReferencePending {
    pub(crate) path: PathBuf,
    relative: String,
    root: PathBuf,
    parent_pin: RootIdentity,
    file_pin: RootIdentity,
    source_pin: Option<RootIdentity>,
    disk: String,
    undo: Option<UndoReference>,
}

impl Session {
    fn reference_root(&self) -> Result<Directory> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let pin = self.review_root_pin.as_ref().ok_or_else(|| error("the current project root is not checked"))?;
        let root = Directory::open(project.root()).map_err(io_error)?;
        root.verify_file_identity(pin).map_err(io_error)?;
        Ok(root)
    }

    fn fresh_reference_paths(&self, root: &Directory) -> Result<Vec<(String, PathBuf)>> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let pin = self.review_root_pin.as_ref().ok_or_else(|| error("the current project root is not checked"))?;
        root.verify_file_identity(pin).map_err(io_error)?;
        let paths = |project: &pho_typeset_project::Project| -> Result<Vec<(String, PathBuf)>> {
            let mut found = Vec::new();
            let mut seen = HashSet::new();
            for file in project.files().iter().filter(|file| file.kind == FileKind::Bib) {
                let relative = Path::new(&file.relative);
                if found.len() >= MAX_FILES
                    || relative.as_os_str().is_empty()
                    || !relative.components().all(|part| matches!(part, Component::Normal(_)))
                    || project.root().join(relative) != file.path
                    || !seen.insert(file.relative.to_owned())
                {
                    return Err(error("invalid or excessive indexed project bibliography"));
                }
                found.push((file.relative.clone(), file.path.clone()));
            }
            found.sort_unstable();
            Ok(found)
        };
        let existing = paths(project)?;
        let mut fresh = project.clone();
        // Only metadata discovery here, never open the content of unrelated project sources.
        fresh.refresh_files()?;
        root.verify_file_identity(pin).map_err(io_error)?;
        if paths(&fresh)? != existing {
            return Err(error("the project bibliography index changed; reopen the project before adding or saving the reference"));
        }
        Ok(existing)
    }

    pub fn local_reference_destinations(&self) -> Result<Vec<String>> {
        self.can_start_reference()?;
        let root = self.reference_root()?;
        Ok(self.fresh_reference_paths(&root)?.into_iter().map(|(relative, _)| relative).collect())
    }

    fn can_start_reference(&self) -> Result<()> {
        if let Some(error) = self.reference_cleanup_error() {
            return Err(error);
        }
        if self.local_reference.is_some() || self.last_review_receipt.is_some() {
            return Err(pending_error());
        }
        if self.recovery.is_none() || self.pending_recovery_count() > 0 {
            return Err(error("resolve pending recovery and use available recovery storage before adding a reference"));
        }
        Ok(())
    }

    fn sample_project_bib(&self, root: &Directory) -> Result<BibSample> {
        if self.pending_recovery_count() > 0 {
            return Err(EngineError::PendingRecovery);
        }
        let paths = self.fresh_reference_paths(root)?;
        let mut sample = BibSample { files: Vec::new(), keys: HashSet::new() };
        let mut budget = MAX_BYTES;
        for (relative, path) in &paths {
            let relative_path = Path::new(relative);
            let parent = root.subdirectory(relative_path.parent().ok_or_else(|| error("invalid bibliography parent"))?).map_err(io_error)?;
            let name = relative_path.file_name().ok_or_else(|| error("invalid bibliography name"))?;
            let parent_pin = parent.pin_identity().map_err(io_error)?;
            let file_pin = parent.pin_regular(name).map_err(io_error)?;
            for previous in &sample.files {
                if file_pin.same(&previous.file_pin).map_err(io_error)? {
                    return Err(error("aliased project bibliography files cannot be checked safely"));
                }
            }
            let checked = parent.read_pinned(name, budget.min(LOCAL_BIB_MAX_BYTES) as u64, Some(&file_pin)).map_err(io_error)?;
            parent.verify_identity(&parent_pin).map_err(io_error)?;
            root.verify().map_err(io_error)?;
            let disk = String::from_utf8(checked.bytes).map_err(|_| error("project bibliography is not valid UTF-8"))?;
            budget -= disk.len();
            let (text, dirty) = match self.documents.iter().find(|doc| doc.path == *path) {
                Some(document) => {
                    if document.original != disk || (!document.dirty && document.text != disk) {
                        return Err(EngineError::SourceChanged(path.clone()));
                    }
                    if document.text != disk {
                        if document.text.len() > budget.min(LOCAL_BIB_MAX_BYTES) {
                            return Err(error("project bibliography buffers exceed the checked preview limit"));
                        }
                        budget -= document.text.len();
                    }
                    (document.text.clone(), document.dirty)
                }
                None => (disk.clone(), false),
            };
            let entries = parse_local_entries(&text).map_err(|issue| error(format!("{}:{}: {}", relative, issue.line, issue.message)))?;
            for entry in entries {
                if !sample.keys.insert(entry.key.to_ascii_lowercase()) {
                    return Err(error("the checked project bibliography has duplicate citation keys"));
                }
            }
            sample.files.push(SampledBib { relative: relative.clone(), path: path.clone(), disk, text, dirty, parent_pin, file_pin });
        }
        if self.fresh_reference_paths(root)? != paths {
            return Err(error("the bibliography index changed during checking"));
        }
        Ok(sample)
    }

    pub fn prepare_local_bib_import(
        &self,
        library: &LocalBibLibrary,
        preview: &LocalBibPreview,
        key: &str,
        destination: &str,
    ) -> Result<LocalBibImportPlan> {
        self.can_start_reference()?;
        library.recheck_sample(preview).map_err(io_error)?;
        let raw = preview.raw_entry(key).ok_or_else(|| error("select an exact previewed reference"))?;
        let root = self.reference_root()?;
        let sample = self.sample_project_bib(&root)?;
        let target = sample.find(destination)?;
        if target.file_pin.same(&preview.sample_pin).map_err(io_error)? {
            return Err(error("the project bibliography is the original library file or its alias"));
        }
        if sample.keys.contains(&key.to_ascii_lowercase()) {
            return Err(error("this citation key already exists in the checked project bibliography"));
        }
        let mut after = target.text.clone();
        // Preserve every destination byte and the complete selected entry span. Insert only a
        // separator outside the raw entry, choosing the destination's last newline convention.
        let newline = if target.text.rfind('\n').is_some_and(|i| i > 0 && target.text.as_bytes()[i - 1] == b'\r') { "\r\n" } else { "\n" };
        if !after.is_empty() {
            if !after.ends_with('\n') {
                after.push_str(newline);
            }
            after.push_str(newline);
        }
        after.push_str(raw);
        after.push_str(newline);
        parse_local_entries(&after).map_err(|issue| error(format!("the resulting bibliography is unsupported or too large: {}", issue.message)))?;
        Ok(LocalBibImportPlan {
            root: self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_owned(),
            source: preview.path().to_owned(),
            source_pin: preview.sample_pin.try_clone().map_err(io_error)?,
            destination: target.path.clone(),
            relative: target.relative.clone(),
            key: key.into(),
            raw: raw.into(),
            before: target.text.clone(),
            after,
            disk: target.disk.clone(),
            was_dirty: target.dirty,
            parent_pin: target.parent_pin.try_clone().map_err(io_error)?,
            file_pin: target.file_pin.try_clone().map_err(io_error)?,
            revision: self.revision,
        })
    }

    fn validate_reference_plan(&self, library: &LocalBibLibrary, preview: &LocalBibPreview, plan: &LocalBibImportPlan) -> Result<BibSample> {
        self.can_start_reference()?;
        if self.revision != plan.revision
            || self.project.as_ref().is_none_or(|project| project.root() != plan.root)
            || preview.path() != plan.source
            || !preview.sample_pin.same(&plan.source_pin).map_err(io_error)?
            || preview.raw_entry(&plan.key) != Some(plan.raw.as_str())
        {
            return Err(error("the selected reference or project changed; preview again"));
        }
        library.recheck_sample(preview).map_err(io_error)?;
        let root = self.reference_root()?;
        let sample = self.sample_project_bib(&root)?;
        let target = sample.find(&plan.relative)?;
        if target.path != plan.destination
            || target.disk != plan.disk
            || target.text != plan.before
            || target.dirty != plan.was_dirty
            || !target.parent_pin.same(&plan.parent_pin).map_err(io_error)?
            || !target.file_pin.same(&plan.file_pin).map_err(io_error)?
            || target.file_pin.same(&plan.source_pin).map_err(io_error)?
            || sample.keys.contains(&plan.key.to_ascii_lowercase())
        {
            return Err(error("the checked bibliography or citation key changed; preview again"));
        }
        Ok(sample)
    }

    fn enable_reference_recovery(&mut self) -> Result<()> {
        let recovery = self.recovery.as_mut().ok_or_else(|| error("recovery storage is unavailable"))?;
        let root = recovery.root.clone();
        if self.documents.iter().any(|doc| doc.dirty && !doc.path.starts_with(&root)) {
            return Err(error("a dirty document is outside the checked recovery scope"));
        }
        let drafts = self.documents.iter().filter(|doc| doc.dirty).filter_map(|doc| {
            doc.path.strip_prefix(&root).ok().map(|path| Draft {
                path,
                original: doc.original.as_str(),
                text: doc.text.as_str(),
                local_reference: false,
            })
        });
        recovery.enable_reference_checkpoint(drafts).map_err(EngineError::Recovery)
    }

    /// Publish the full recovery candidate first, preserving other dirty documents. This is a
    /// machine-private draft, not a source save. A failed write cannot expose an unbacked edit.
    fn checkpoint_reference_candidate(&mut self, path: &Path, disk: &str, text: &str, dirty: bool, local_reference: bool) -> Result<()> {
        let recovery = self.recovery.as_mut().ok_or_else(|| error("recovery storage is unavailable"))?;
        let root = recovery.root.clone();
        let relative = path.strip_prefix(&root).map_err(|_| error("reference destination is outside recovery scope"))?;
        if self.documents.iter().any(|doc| doc.dirty && !doc.path.starts_with(&root)) {
            return Err(error("a dirty document is outside the checked recovery scope"));
        }
        let drafts = self.documents.iter().filter(|doc| doc.dirty && doc.path != path).filter_map(|doc| {
            doc.path.strip_prefix(&root).ok().map(|path| Draft {
                path,
                original: doc.original.as_str(),
                text: doc.text.as_str(),
                local_reference: false,
            })
        });
        let candidate = dirty.then_some(Draft { path: relative, original: disk, text, local_reference });
        recovery.write(drafts.chain(candidate)).map_err(EngineError::Recovery)
    }

    pub fn apply_local_bib_import(&mut self, library: &LocalBibLibrary, preview: &LocalBibPreview, plan: LocalBibImportPlan) -> Result<usize> {
        self.validate_reference_plan(library, preview, &plan)?;
        self.enable_reference_recovery()?;
        if let Err(error) = self.checkpoint_reference_candidate(&plan.destination, &plan.disk, &plan.after, true, true) {
            return Err(crate::EngineError::Io(format!(
                "reference recovery was not verified; no buffer or source changed. A draft may have been published; reopen the project to inspect recovery: {error}"
            )));
        }
        // External writers can act while the checkpoint is flushed. Check the exact plan again
        // before altering editor state; on failure attempt only guarded draft cleanup.
        let sample = match self.validate_reference_plan(library, preview, &plan) {
            Ok(sample) => sample,
            Err(error) => {
                let cleanup = self.checkpoint_reference_candidate(&plan.destination, &plan.disk, &plan.before, plan.was_dirty, false);
                if cleanup.is_ok()
                    && let Some(recovery) = &mut self.recovery
                {
                    recovery.finish_reference_checkpoint();
                }
                return Err(crate::EngineError::Io(match cleanup {
                    Ok(()) => format!("{error}; no buffer or source changed"),
                    Err(cleanup) => format!("{error}; no buffer or source changed; recovery cleanup uncertain: {cleanup}"),
                }));
            }
        };
        let after_bibliography = sample.bibliography(Some((&plan.destination, &plan.after)));
        // Open only the exact verified destination, never the general filename opener.
        let active_before = self.active;
        let (index, opened) = if let Some(index) = self.documents.iter().position(|doc| doc.path == plan.destination) {
            (index, false)
        } else {
            self.documents.push(Document {
                path: plan.destination.clone(),
                relative: plan.relative.clone(),
                original: plan.disk.clone(),
                text: plan.before.clone(),
                dirty: false,
            });
            (self.documents.len() - 1, true)
        };
        self.set_active_with_epoch(Some(index));
        let edit = BufferEdit { path: plan.destination.clone(), before: plan.before.clone(), after: plan.after.clone() };
        if let Err(error) = self.apply_transaction_inner(vec![edit], false) {
            if opened {
                self.documents.pop();
            }
            self.set_active_with_epoch(active_before);
            let cleanup = self.checkpoint_reference_candidate(&plan.destination, &plan.disk, &plan.before, plan.was_dirty, false);
            if cleanup.is_ok()
                && let Some(recovery) = &mut self.recovery
            {
                recovery.finish_reference_checkpoint();
            }
            return Err(crate::EngineError::Io(format!("no buffer or source changed: {error}; recovery cleanup: {cleanup:?}")));
        }
        self.local_reference = Some(LocalReferencePending {
            path: plan.destination,
            relative: plan.relative,
            root: plan.root,
            parent_pin: plan.parent_pin,
            file_pin: plan.file_pin,
            source_pin: Some(plan.source_pin),
            disk: plan.disk,
            undo: Some(UndoReference { before: plan.before, after: plan.after, was_dirty: plan.was_dirty, revision: self.revision }),
        });
        self.bibliography = after_bibliography;
        // The exact complete candidate was already verified durably.
        self.recovery_dirty = false;
        Ok(index)
    }

    pub fn local_reference_pending_path(&self) -> Option<&Path> {
        self.local_reference.as_ref().map(|pending| pending.path.as_path())
    }

    pub fn has_pending_local_reference(&self) -> bool {
        self.local_reference.is_some()
            || self.reference_cleanup_unverified.is_some()
            || self.recovery.as_ref().is_some_and(|store| store.pending.iter().any(|draft| draft.local_reference))
    }

    pub fn reference_cleanup_unverified_path(&self) -> Option<&Path> {
        self.reference_cleanup_unverified.as_deref()
    }

    pub(crate) fn reference_cleanup_error(&self) -> Option<EngineError> {
        self.reference_cleanup_unverified.as_ref().map(|path| EngineError::LocalReferenceSavePartial {
            path: path.clone(),
            recovery_unverified: true,
            detail: "recovery cleanup was not retried; restart the application to inspect the checked recovery snapshot".into(),
        })
    }

    /// The source publication has already been verified; never present a cleanup error as
    /// an unsaved reference or quietly retry a potentially committed recovery replacement.
    pub(crate) fn reference_save_partial(&mut self, path: PathBuf, recovery: Option<EngineError>, other: Option<EngineError>) -> EngineError {
        let recovery_unverified = recovery.is_some();
        let mut detail = String::new();
        if let Some(error) = recovery {
            self.reference_cleanup_unverified = Some(path.clone());
            detail = format!("recovery cleanup unverified; restart the application to inspect recovery before retrying: {error}");
        }
        if let Some(error) = other {
            if !detail.is_empty() {
                detail.push_str("; ");
            }
            detail.push_str(&format!("another requested file was not fully saved: {error}"));
        }
        EngineError::LocalReferenceSavePartial { path, recovery_unverified, detail }
    }

    pub fn can_undo_local_reference(&self) -> bool {
        let Some(pending) = &self.local_reference else { return false };
        let Some(undo) = &pending.undo else { return false };
        self.revision == undo.revision
            && self.project.as_ref().is_some_and(|project| project.root() == pending.root)
            && self.last_transaction.as_ref().is_some_and(|transaction| {
                transaction.revision == undo.revision
                    && transaction.edits.len() == 1
                    && transaction.edits[0].path == pending.path
                    && transaction.edits[0].before == undo.before
                    && transaction.edits[0].after == undo.after
            })
            && self.documents.iter().any(|doc| doc.path == pending.path && doc.dirty && doc.text == undo.after)
    }

    fn checked_pending_parent(&self, pending: &LocalReferencePending) -> Result<(Directory, Directory)> {
        if self.project.as_ref().is_none_or(|project| project.root() != pending.root) {
            return Err(error("reference destination project changed"));
        }
        let root = self.reference_root()?;
        let relative = Path::new(&pending.relative);
        if pending.root.join(relative) != pending.path {
            return Err(error("reference destination path changed"));
        }
        let parent = root.subdirectory(relative.parent().ok_or_else(|| error("invalid reference destination parent"))?).map_err(io_error)?;
        parent.verify_identity(&pending.parent_pin).map_err(io_error)?;
        Ok((root, parent))
    }

    pub fn undo_local_reference(&mut self) -> Result<usize> {
        if !self.can_undo_local_reference() {
            return Err(error("the reference insertion is no longer the last unchanged buffer edit"));
        }
        let pending = self.local_reference.as_ref().ok_or_else(pending_error)?;
        let undo = pending.undo.as_ref().ok_or_else(pending_error)?;
        let (root, parent) = self.checked_pending_parent(pending)?;
        let name = pending.path.file_name().ok_or_else(|| error("invalid reference destination"))?;
        let disk = parent.read_pinned(name, LOCAL_BIB_MAX_BYTES as u64, Some(&pending.file_pin)).map_err(io_error)?;
        if disk.bytes != pending.disk.as_bytes() {
            return Err(EngineError::SourceChanged(pending.path.clone()));
        }
        root.verify().map_err(io_error)?;
        let path = pending.path.clone();
        let disk = pending.disk.clone();
        let before = undo.before.clone();
        let dirty = undo.was_dirty;
        self.checkpoint_reference_candidate(&path, &disk, &before, dirty, false)?;
        let mut pending = self.local_reference.take().ok_or_else(pending_error)?;
        let undo = pending.undo.take().ok_or_else(pending_error)?;
        // The exact rollback draft is already durable. Generic undo must not reapply the
        // insertion or refresh unrelated disk paths.
        if let Err(error) = self.undo_last_transaction_inner(false) {
            pending.undo = Some(undo);
            self.local_reference = Some(pending);
            return Err(error);
        }
        let index = self.documents.iter().position(|doc| doc.path == path).ok_or_else(|| error("reference destination closed"))?;
        self.documents[index].dirty = dirty || self.documents[index].text != self.documents[index].original;
        self.set_active_with_epoch(Some(index));
        self.refresh_discarded_reference_projection();
        if let Some(recovery) = &mut self.recovery {
            recovery.finish_reference_checkpoint();
        }
        self.recovery_dirty = false;
        Ok(index)
    }

    /// Restore a flagged reference draft only from a checked indexed current project file.
    /// No historical source identity is claimed across restart, and the external library
    /// is not reopened. A disk conflict remains an unsaved conflict, never an overwrite.
    pub(crate) fn recover_local_reference(&self, draft: &Draft) -> Result<Option<(LocalReferencePending, Document, bool)>> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let root = self.reference_root()?;
        let relative = draft.path.to_str().ok_or_else(|| error("invalid reference recovery path"))?;
        let path = project.root().join(&draft.path);
        if !self.fresh_reference_paths(&root)?.iter().any(|(name, indexed)| name == relative && *indexed == path) {
            return Err(error("reference recovery destination is not a checked indexed bibliography"));
        }
        let parent = root.subdirectory(draft.path.parent().ok_or_else(|| error("invalid reference recovery parent"))?).map_err(io_error)?;
        let name = draft.path.file_name().ok_or_else(|| error("invalid reference recovery file"))?;
        let parent_pin = parent.pin_identity().map_err(io_error)?;
        let file_pin = parent.pin_regular(name).map_err(io_error)?;
        let checked = parent.read_pinned(name, LOCAL_BIB_MAX_BYTES as u64, Some(&file_pin)).map_err(io_error)?;
        root.verify().map_err(io_error)?;
        if checked.bytes == draft.text.as_bytes() {
            return Ok(None); // exact verified source was already explicitly saved
        }
        if draft.text.len() > LOCAL_BIB_MAX_BYTES || draft.original.len() > LOCAL_BIB_MAX_BYTES {
            return Err(error("reference recovery draft exceeds the checked bibliography size"));
        }
        let disk = String::from_utf8(checked.bytes).map_err(|_| error("reference recovery disk source is not UTF-8"))?;
        let conflict = disk != draft.original;
        let pending = LocalReferencePending {
            path: path.clone(),
            relative: relative.to_owned(),
            root: project.root().to_owned(),
            parent_pin,
            file_pin,
            source_pin: None,
            disk: draft.original.clone(),
            undo: None,
        };
        let document = Document { path, relative: relative.to_owned(), original: draft.original.clone(), text: draft.text.clone(), dirty: true };
        Ok(Some((pending, document, conflict)))
    }

    pub(crate) fn reference_path_blocked(&self, path: &Path) -> bool {
        self.local_reference_pending_path() == Some(path)
            || self.reference_cleanup_unverified.as_deref() == Some(path)
            || self
                .recovery
                .as_ref()
                .is_some_and(|store| store.pending.iter().any(|draft| draft.local_reference && store.root.join(&draft.path) == path))
    }

    pub(crate) fn checked_local_reference_disk(&self) -> Result<String> {
        let pending = self.local_reference.as_ref().ok_or_else(pending_error)?;
        let (root, parent) = self.checked_pending_parent(pending)?;
        let name = pending.path.file_name().ok_or_else(|| error("invalid reference destination"))?;
        let checked = parent.read_pinned(name, LOCAL_BIB_MAX_BYTES as u64, Some(&pending.file_pin)).map_err(io_error)?;
        root.verify().map_err(io_error)?;
        String::from_utf8(checked.bytes).map_err(|_| error("reference source is not valid UTF-8"))
    }

    pub(crate) fn refresh_checked_reference_sample(&mut self) {
        if let Ok(sample) = self.reference_root().and_then(|root| self.sample_project_bib(&root)) {
            self.bibliography = sample.bibliography(None);
        }
    }

    /// Native citation insertion checks the same fresh pinned path/identity
    /// boundary as local references, but tolerates ordinary project BibTeX
    /// macros, dependent fields and concatenated values. We only need one
    /// exact parsed citation key, not an independent importable entry.
    pub(crate) fn checked_citation_insert_key(&self, key: &str) -> Result<()> {
        let root = self.reference_root()?;
        let paths = self.fresh_reference_paths(&root)?;
        let mut budget = MAX_BYTES;
        let mut pins: Vec<RootIdentity> = Vec::new();
        let mut matches = 0usize;
        for (relative, path) in &paths {
            let relative_path = Path::new(relative);
            let parent = root.subdirectory(relative_path.parent().ok_or_else(|| error("invalid bibliography parent"))?).map_err(io_error)?;
            let name = relative_path.file_name().ok_or_else(|| error("invalid bibliography name"))?;
            let parent_pin = parent.pin_identity().map_err(io_error)?;
            let file_pin = parent.pin_regular(name).map_err(io_error)?;
            for previous in &pins {
                if file_pin.same(previous).map_err(io_error)? {
                    return Err(EngineError::CitationInsertKey);
                }
            }
            let checked = parent.read_pinned(name, budget.min(LOCAL_BIB_MAX_BYTES) as u64, Some(&file_pin)).map_err(io_error)?;
            parent.verify_identity(&parent_pin).map_err(io_error)?;
            root.verify().map_err(io_error)?;
            let disk = String::from_utf8(checked.bytes).map_err(|_| EngineError::CitationInsertKey)?;
            budget -= disk.len();
            let text = if let Some(document) = self.documents.iter().find(|document| document.path == *path) {
                if document.original != disk || (!document.dirty && document.text != disk) {
                    return Err(EngineError::SourceChanged(path.clone()));
                }
                if document.text != disk {
                    if document.text.len() > LOCAL_BIB_MAX_BYTES {
                        return Err(EngineError::CitationInsertKey);
                    }
                    budget = budget.checked_sub(document.text.len()).ok_or(EngineError::CitationInsertKey)?;
                }
                document.text.as_str()
            } else {
                disk.as_str()
            };
            let parsed = pho_typeset_bib::BibFile::parse_text(path.clone(), text);
            if !parsed.errors.is_empty() {
                return Err(EngineError::CitationInsertKey);
            }
            matches += parsed.entries.iter().filter(|entry| entry.key == key).count();
            if matches > 1 {
                return Err(EngineError::CitationInsertKey);
            }
            pins.push(file_pin);
        }
        if self.fresh_reference_paths(&root)? != paths || matches != 1 {
            return Err(EngineError::CitationInsertKey);
        }
        Ok(())
    }

    /// Discard must never leave the inserted key in the frozen cache, even if a checked
    /// sibling read is now unavailable. A visible issue and no keys are safer than a
    /// previous sample or the ordinary unchecked disk fallback.
    pub(crate) fn checked_reference_projection(&self) -> Bibliography {
        match self.reference_root().and_then(|root| self.sample_project_bib(&root)) {
            Ok(sample) => sample.bibliography(None),
            Err(error) => Bibliography {
                files: Vec::new(),
                issues: vec![BibIssue {
                    severity: IssueSeverity::Error,
                    file: self.project.as_ref().map(|project| project.root().to_owned()).unwrap_or_default(),
                    line: 0,
                    message: format!("Checked bibliography unavailable after reference discard: {error}"),
                }],
            },
        }
    }

    pub(crate) fn refresh_discarded_reference_projection(&mut self) {
        self.bibliography = self.checked_reference_projection();
        self.checked_reference_bibliography = Some(self.revision);
    }

    /// Called only by explicit Save / Save All of the pending target. Freshly check the
    /// entire bounded project .bib set, counting each current-buffer key exactly once,
    /// then publish only the chosen existing regular file through the guarded stage.
    pub(crate) fn write_local_reference_document(&mut self, index: usize, expected: Option<&str>) -> Result<bool> {
        if expected.is_some() {
            return Err(pending_error());
        }
        let pending = self.local_reference.as_ref().ok_or_else(pending_error)?;
        let document = self.documents.get(index).ok_or(EngineError::NoProject)?;
        if document.path != pending.path {
            return Err(error("the reference draft is no longer open"));
        }
        let (root, parent) = self.checked_pending_parent(pending)?;
        let sample = self.sample_project_bib(&root)?;
        let current = sample.find(&pending.relative)?;
        if current.path != pending.path
            || current.disk != pending.disk
            || current.text != document.text
            || !current.parent_pin.same(&pending.parent_pin).map_err(io_error)?
            || !current.file_pin.same(&pending.file_pin).map_err(io_error)?
            || pending.source_pin.as_ref().map(|pin| current.file_pin.same(pin)).transpose().map_err(io_error)? == Some(true)
        {
            return Err(EngineError::SourceChanged(pending.path.clone()));
        }
        let desired = document.text.clone();
        let name = pending.path.file_name().ok_or_else(|| error("invalid reference destination"))?;
        let before = parent.read_pinned(name, LOCAL_BIB_MAX_BYTES as u64, Some(&pending.file_pin)).map_err(io_error)?;
        if before.bytes != pending.disk.as_bytes() {
            return Err(EngineError::SourceChanged(pending.path.clone()));
        }
        let written = before.bytes != desired.as_bytes();
        if written {
            let mut attempted = false;
            let result = (|| -> Result<()> {
                let mut stage = parent.stage().map_err(io_error)?;
                stage.file.write_all(desired.as_bytes()).map_err(io_error)?;
                stage.file.set_permissions(before.permissions.clone()).map_err(io_error)?;
                root.verify().map_err(io_error)?;
                parent.verify_identity(&pending.parent_pin).map_err(io_error)?;
                let outcome =
                    stage.replace_tracked(name, before, desired.as_bytes(), LOCAL_BIB_MAX_BYTES as u64, &mut attempted).map_err(io_error)?;
                if !outcome.committed || outcome.warning.is_some() {
                    return Err(error("reference Save not verified; source may have changed, draft remains manual-only"));
                }
                root.verify().map_err(|_| error("reference Save not verified after publication; source may have changed"))?;
                parent
                    .verify_identity(&pending.parent_pin)
                    .map_err(|_| error("reference Save not verified after publication; source may have changed"))?;
                Ok(())
            })();
            if attempted {
                self.note_checked_source_attempt();
            }
            result?;
        }
        let bibliography = sample.bibliography(None);
        let document = &mut self.documents[index];
        document.original = desired;
        document.dirty = false;
        self.local_reference = None;
        self.bibliography = bibliography;
        self.last_transaction = None;
        self.last_structured_transaction = None;
        self.invalidate_structured_modal_grants();
        self.revision = self.revision.wrapping_add(1);
        self.checked_reference_bibliography = Some(self.revision);
        self.recovery_dirty = true;
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_bib::{LocalBibKind, LocalBibSelection};
    use std::fs;

    const ORIGINAL: &str = "@misc{original, title = {Project}}\n";
    const RAW: &str = "@Article{Picked,\r\n  title = {Nghiên cứu {PHO}},\r\n  extra = \"Exact\",\r\n  year = 2026,\r\n}";

    struct Fixture {
        _project: tempfile::TempDir,
        _library: tempfile::TempDir,
        _state: tempfile::TempDir,
        project: PathBuf,
        library: PathBuf,
        recovery: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let project = tempfile::tempdir().unwrap();
            let library = tempfile::tempdir().unwrap();
            let state = tempfile::tempdir().unwrap();
            let project_path = project.path().canonicalize().unwrap();
            let library_path = library.path().canonicalize().unwrap().join("library.bib");
            let recovery = state.path().canonicalize().unwrap().join("recovery");
            fs::write(project_path.join("main.tex"), "\\documentclass{article}\n").unwrap();
            fs::write(project_path.join("refs.bib"), ORIGINAL).unwrap();
            fs::write(project_path.join("other.bib"), "@misc{other,}\n").unwrap();
            fs::write(&library_path, format!("% library\r\n{RAW}\r\n")).unwrap();
            Self { _project: project, _library: library, _state: state, project: project_path, library: library_path, recovery }
        }

        fn session(&self) -> Session {
            let mut session = Session::with_recovery(self.recovery.clone());
            session.open_project(&self.project).unwrap();
            session
        }

        fn preview(&self) -> (LocalBibLibrary, LocalBibPreview) {
            let library =
                LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::Folder, self.library.parent().unwrap().to_owned()).unwrap()).unwrap();
            let preview = library.preview("library.bib").unwrap();
            assert_eq!(preview.raw_entry("Picked"), Some(RAW));
            (library, preview)
        }

        fn destination(&self) -> PathBuf {
            self.project.join("refs.bib")
        }

        fn plan(&self, session: &Session, library: &LocalBibLibrary, preview: &LocalBibPreview) -> LocalBibImportPlan {
            session.prepare_local_bib_import(library, preview, "Picked", "refs.bib").unwrap()
        }

        fn assert_original(&self) {
            assert_eq!(fs::read_to_string(self.destination()).unwrap(), ORIGINAL);
            assert_eq!(fs::read_to_string(&self.library).unwrap(), format!("% library\r\n{RAW}\r\n"));
        }
    }

    #[test]
    fn fac1b1_local_reference_explicit_positive_save_has_no_build_event() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        let outcome = session.save_with_event(false).unwrap();
        assert_eq!(outcome.written(), 1);
        assert!(outcome.into_event().is_none(), "reference Save stays manual-only");
        assert!(!session.active_document().unwrap().dirty);
        assert!(session.local_reference_pending_path().is_none());
        assert_eq!(fs::read_to_string(fixture.destination()).unwrap(), format!("{ORIGINAL}\n{RAW}\n"));
        assert_eq!(fs::read_to_string(&fixture.library).unwrap(), format!("% library\r\n{RAW}\r\n"));
    }

    #[test]
    fn local_reference_add_is_exact_manual_only_then_explicit_save() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        // Unrelated edits retain their ordinary autosave and recovery behavior.
        session.execute("file.insert", &serde_json::json!({"text":"% unrelated\n"})).unwrap();
        session.checkpoint_recovery().unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        fixture.assert_original();
        let destination = fixture.destination();
        let expected = format!("{ORIGINAL}\n{RAW}\n");
        let doc = session.active_document().unwrap();
        assert_eq!(doc.path, destination);
        assert_eq!(doc.text, expected);
        assert!(doc.dirty);
        assert_eq!(session.local_reference_pending_path(), Some(destination.as_path()));
        assert!(session.live_bibliography().find("Picked").is_some());
        assert!(session.can_undo_local_reference());
        assert!(session.undo_last_transaction().is_err());
        assert_eq!(session.autosave().unwrap(), 1);
        assert!(fs::read_to_string(fixture.project.join("main.tex")).unwrap().contains("% unrelated"));
        fixture.assert_original();
        assert!(session.active_document().unwrap().dirty);
        session.save_active().unwrap();
        assert_eq!(fs::read_to_string(destination).unwrap(), expected);
        assert_eq!(fs::read_to_string(&fixture.library).unwrap(), format!("% library\r\n{RAW}\r\n"));
        assert!(session.local_reference_pending_path().is_none());
        assert!(!session.active_document().unwrap().dirty);
        assert!(session.live_bibliography().find("Picked").is_some());
    }

    #[test]
    fn local_reference_undo_restores_exact_previous_dirty_buffer_and_checkpoint() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let destination = fixture.destination();
        let before = format!("{ORIGINAL}\n@misc{{working, title = {{Other unsaved}}}}\n");
        session.open_file(&destination).unwrap();
        session.apply_transaction(vec![BufferEdit { path: destination.clone(), before: ORIGINAL.into(), after: before.clone() }]).unwrap();
        session.checkpoint_recovery().unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        assert!(session.can_undo_local_reference());
        session.undo_local_reference().unwrap();
        assert_eq!(session.active_document().unwrap().text, before);
        assert!(session.active_document().unwrap().dirty);
        assert!(session.local_reference_pending_path().is_none());
        assert!(!session.can_undo_local_reference());
        fixture.assert_original();
        drop(session);
        let mut reopened = fixture.session();
        assert_eq!(reopened.pending_recovery_count(), 1);
        reopened.execute("recovery.restore", &serde_json::json!({})).unwrap();
        assert_eq!(reopened.active_document().unwrap().text, before);
        assert!(reopened.local_reference_pending_path().is_none());
        fixture.assert_original();
    }

    #[test]
    fn local_reference_rejects_stale_library_identity_bytes_and_stale_index() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let revision = session.revision();
        let plan = fixture.plan(&session, &library, &preview);
        fs::write(&fixture.library, format!("{RAW}\r\n% altered")).unwrap();
        assert!(session.apply_local_bib_import(&library, &preview, plan).is_err());
        assert_eq!(session.revision(), revision);
        fs::write(&fixture.library, format!("% library\r\n{RAW}\r\n")).unwrap();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        fs::rename(&fixture.library, fixture.library.with_extension("old")).unwrap();
        fs::write(&fixture.library, format!("% library\r\n{RAW}\r\n")).unwrap();
        assert!(session.apply_local_bib_import(&library, &preview, plan).is_err());
        let (library, preview) = fixture.preview();
        fs::write(fixture.project.join("created-since-index.bib"), "@misc{Picked,}").unwrap();
        assert!(session.prepare_local_bib_import(&library, &preview, "Picked", "refs.bib").is_err());
        assert!(session.local_reference_pending_path().is_none());
        assert_eq!(session.revision(), revision);
        fixture.assert_original();
    }

    #[cfg(unix)]
    #[test]
    fn local_reference_rejects_alias_and_same_bytes_destination_substitution() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let destination = fixture.destination();
        fs::remove_file(&destination).unwrap();
        fs::hard_link(&fixture.library, &destination).unwrap();
        assert!(session.prepare_local_bib_import(&library, &preview, "Picked", "refs.bib").is_err());
        fs::remove_file(&destination).unwrap();
        fs::write(&destination, ORIGINAL).unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        fs::rename(&destination, destination.with_extension("old")).unwrap();
        fs::write(&destination, ORIGINAL).unwrap();
        assert!(session.save_active().is_err());
        assert!(session.local_reference_pending_path().is_some());
        assert_eq!(session.autosave().unwrap(), 0);
        fixture.assert_original();
        fs::remove_file(&destination).unwrap();
        std::os::unix::fs::symlink(&fixture.library, &destination).unwrap();
        assert!(session.save_active().is_err());
        assert_eq!(fs::read_to_string(&fixture.library).unwrap(), format!("% library\r\n{RAW}\r\n"));
    }

    #[test]
    fn local_reference_fresh_duplicate_check_blocks_live_and_later_disk_collision() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let other = fixture.project.join("other.bib");
        session.open_file(&other).unwrap();
        session
            .apply_transaction(vec![BufferEdit { path: other.clone(), before: "@misc{other,}\n".into(), after: "@misc{picked,}\n".into() }])
            .unwrap();
        assert!(session.prepare_local_bib_import(&library, &preview, "Picked", "refs.bib").is_err());
        session.execute("file.close", &serde_json::json!({"index": 1, "discard": true})).unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        fs::write(&other, "@misc{PICKED,}").unwrap();
        assert!(session.save_active().is_err());
        assert!(session.local_reference_pending_path().is_some());
        fixture.assert_original();
        fs::write(other, "@misc{other,}\n").unwrap();
        session.save_active().unwrap();
        assert!(fs::read_to_string(fixture.destination()).unwrap().contains(RAW));
    }

    #[cfg(unix)]
    #[test]
    fn local_reference_save_verified_source_keeps_uncertain_recovery_without_blind_retry() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        let folder = fs::read_dir(&fixture.recovery).unwrap().next().unwrap().unwrap().path();
        let original_snapshot = fs::read(folder.join("drafts.json")).unwrap();
        let moved = folder.with_extension("previous");
        fs::rename(&folder, &moved).unwrap();
        fs::create_dir(&folder).unwrap();
        let error = session.save_active().unwrap_err();
        assert!(matches!(error, EngineError::LocalReferenceSavePartial { recovery_unverified: true, .. }));
        assert!(error.to_string().contains("reference source verified on disk"));
        let expected = format!("{ORIGINAL}\n{RAW}\n");
        assert_eq!(fs::read_to_string(fixture.destination()).unwrap(), expected);
        assert_eq!(session.active_document().unwrap().text, expected);
        assert!(!session.active_document().unwrap().dirty);
        assert!(session.local_reference_pending_path().is_none());
        assert!(session.has_pending_local_reference());
        assert!(!session.needs_recovery_checkpoint());
        assert!(session.autosave().is_err());
        assert!(!folder.join("drafts.json").exists());
        // Even if the pinned directory returns, do not blindly retry the uncertain cleanup.
        fs::remove_dir(&folder).unwrap();
        fs::rename(&moved, &folder).unwrap();
        assert!(session.checkpoint_recovery().is_err());
        assert_eq!(fs::read(folder.join("drafts.json")).unwrap(), original_snapshot);
        assert!(matches!(session.start_build(false), Err(EngineError::LocalReferenceSavePartial { recovery_unverified: true, .. })));
        session.execute("recovery.finish", &serde_json::json!({})).unwrap();
        assert_eq!(fs::read(folder.join("drafts.json")).unwrap(), original_snapshot);
        assert_eq!(fs::read_to_string(&fixture.library).unwrap(), format!("% library\r\n{RAW}\r\n"));
        drop(session);
        let mut reopened = fixture.session();
        assert_eq!(reopened.pending_recovery_count(), 1);
        // The retained older draft matches the verified source and is not inserted twice.
        reopened.execute("recovery.restore", &serde_json::json!({})).unwrap();
        assert!(reopened.local_reference_pending_path().is_none());
        assert!(!reopened.documents().iter().any(|doc| doc.dirty));
        reopened.checkpoint_recovery().unwrap();
        assert_eq!(fs::read_to_string(fixture.destination()).unwrap(), expected);
    }

    #[test]
    fn local_reference_save_all_reports_verified_publications_when_cleanup_is_uncertain() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        session.execute("file.insert", &serde_json::json!({"text":"% unrelated\n"})).unwrap();
        session.checkpoint_recovery().unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        session.recovery.as_mut().unwrap().fail_reference_after_publish = true;
        let error = session.save_all().unwrap_err();
        assert!(matches!(error, EngineError::LocalReferenceSavePartial { recovery_unverified: true, .. }));
        assert_eq!(fs::read_to_string(fixture.destination()).unwrap(), format!("{ORIGINAL}\n{RAW}\n"));
        assert!(fs::read_to_string(fixture.project.join("main.tex")).unwrap().contains("% unrelated"));
        assert!(!session.documents().iter().any(|doc| doc.dirty));
        assert!(session.has_pending_local_reference());
        assert!(!session.needs_recovery_checkpoint());
        // A post-publication fault may already have written an empty snapshot. Do not retry
        // just because the injected fault is gone.
        session.recovery.as_mut().unwrap().fail_reference_after_publish = false;
        assert!(session.checkpoint_recovery().is_err());
        assert!(session.autosave().is_err());
        assert_eq!(fs::read_to_string(&fixture.library).unwrap(), format!("% library\r\n{RAW}\r\n"));
    }

    #[test]
    fn local_reference_save_all_distinguishes_later_unrelated_source_failure() {
        let fixture = Fixture::new();
        let chapter = fixture.project.join("chapter.tex");
        fs::write(&chapter, "chapter").unwrap();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        session.open_file(&chapter).unwrap();
        session.execute("file.insert", &serde_json::json!({"text":"working "})).unwrap();
        fs::write(&chapter, "external").unwrap();
        let failure = session.save_all().unwrap_err();
        assert!(matches!(failure, EngineError::LocalReferenceSavePartial { recovery_unverified: false, .. }));
        assert!(session.local_reference_pending_path().is_none());
        assert!(!session.has_pending_local_reference());
        assert_eq!(fs::read_to_string(fixture.destination()).unwrap(), format!("{ORIGINAL}\n{RAW}\n"));
        assert_eq!(fs::read_to_string(&chapter).unwrap(), "external");
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&fixture.library).unwrap(), format!("% library\r\n{RAW}\r\n"));
    }

    #[test]
    fn local_reference_discard_tab_rebuilds_checked_cache_without_losing_other_dirty_bib() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let other = fixture.project.join("other.bib");
        let other_before = "@misc{other,}\n";
        let other_after = "@misc{working,}\n";
        session.open_file(&other).unwrap();
        session.apply_transaction(vec![BufferEdit { path: other.clone(), before: other_before.into(), after: other_after.into() }]).unwrap();
        session.checkpoint_recovery().unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        assert!(session.bibliography().find("Picked").is_some());
        assert!(session.live_bibliography().find("working").is_some());
        session.execute("file.close", &serde_json::json!({"index":session.active_index().unwrap(), "discard":true})).unwrap();
        assert!(session.local_reference_pending_path().is_none());
        assert!(session.bibliography().find("Picked").is_none());
        assert!(session.live_bibliography().find("Picked").is_none());
        assert!(session.bibliography().find("working").is_some());
        assert!(session.live_bibliography().find("working").is_some());
        assert!(session.documents().iter().any(|doc| doc.path == other && doc.dirty && doc.text == other_after));
        assert_eq!(fs::read_to_string(&other).unwrap(), other_before);
        fixture.assert_original();
        // Closing another dirty .bib without editing must invalidate the checked cache too.
        let sibling = session.documents().iter().position(|doc| doc.path == other).unwrap();
        session.execute("file.close", &serde_json::json!({"index":sibling, "discard":true})).unwrap();
        assert!(session.bibliography().find("working").is_none());
        assert!(session.live_bibliography().find("working").is_none());
        assert!(session.live_bibliography().find("other").is_some());
        assert_eq!(fs::read_to_string(&other).unwrap(), other_before);
    }

    #[test]
    fn local_reference_undo_and_save_keep_checked_projection_when_sibling_is_discarded() {
        for outcome in ["undo-before-close", "close-before-undo", "save-before-close"] {
            let fixture = Fixture::new();
            let mut session = fixture.session();
            let (library, preview) = fixture.preview();
            let other = fixture.project.join("other.bib");
            session.open_file(&other).unwrap();
            session
                .apply_transaction(vec![BufferEdit { path: other.clone(), before: "@misc{other,}\n".into(), after: "@misc{working,}\n".into() }])
                .unwrap();
            session.checkpoint_recovery().unwrap();
            let plan = fixture.plan(&session, &library, &preview);
            session.apply_local_bib_import(&library, &preview, plan).unwrap();
            match outcome {
                "undo-before-close" => {
                    session.undo_local_reference().unwrap();
                }
                "save-before-close" => {
                    session.save_active().unwrap();
                }
                _ => {}
            }
            let sibling = session.documents().iter().position(|doc| doc.path == other).unwrap();
            session.execute("file.close", &serde_json::json!({"index":sibling, "discard":true})).unwrap();
            if outcome == "close-before-undo" {
                session.undo_local_reference().unwrap();
            }
            assert!(session.bibliography().find("working").is_none(), "{outcome}");
            assert!(session.live_bibliography().find("working").is_none(), "{outcome}");
            assert!(session.live_bibliography().find("other").is_some(), "{outcome}");
            assert_eq!(session.live_bibliography().find("Picked").is_some(), outcome == "save-before-close");
            assert_eq!(fs::read_to_string(&other).unwrap(), "@misc{other,}\n");
        }
    }

    #[test]
    fn local_reference_discard_then_close_all_drops_follow_on_bibliography_cache() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let other = fixture.project.join("other.bib");
        session.open_file(&other).unwrap();
        session
            .apply_transaction(vec![BufferEdit { path: other.clone(), before: "@misc{other,}\n".into(), after: "@misc{working,}\n".into() }])
            .unwrap();
        session.checkpoint_recovery().unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        session.execute("file.close", &serde_json::json!({"index":session.active_index().unwrap(), "discard":true})).unwrap();
        assert!(session.live_bibliography().find("working").is_some());
        session.execute("file.close_all", &serde_json::json!({"discard":true})).unwrap();
        assert!(session.documents().is_empty());
        assert!(session.bibliography().find("working").is_none());
        assert!(session.live_bibliography().find("working").is_none());
        assert!(session.live_bibliography().find("other").is_some());
        assert_eq!(fs::read_to_string(&other).unwrap(), "@misc{other,}\n");
        fixture.assert_original();
    }

    #[test]
    fn local_reference_discard_all_rebuilds_disk_projection_and_discards_other_buffers() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let other = fixture.project.join("other.bib");
        session.open_file(&other).unwrap();
        session
            .apply_transaction(vec![BufferEdit { path: other.clone(), before: "@misc{other,}\n".into(), after: "@misc{working,}\n".into() }])
            .unwrap();
        session.checkpoint_recovery().unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        session.execute("file.close_all", &serde_json::json!({"discard":true})).unwrap();
        assert!(session.documents().is_empty());
        assert!(session.local_reference_pending_path().is_none());
        assert!(session.bibliography().find("Picked").is_none());
        assert!(session.live_bibliography().find("working").is_none());
        assert!(session.live_bibliography().find("other").is_some());
        assert_eq!(fs::read_to_string(&other).unwrap(), "@misc{other,}\n");
        fixture.assert_original();
    }

    #[cfg(unix)]
    #[test]
    fn local_reference_discard_with_substituted_sibling_fails_closed_not_stale_or_unchecked() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let other = fixture.project.join("other.bib");
        session.open_file(&other).unwrap();
        session
            .apply_transaction(vec![BufferEdit { path: other.clone(), before: "@misc{other,}\n".into(), after: "@misc{working,}\n".into() }])
            .unwrap();
        session.checkpoint_recovery().unwrap();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        let dummy = fixture.library.with_file_name("dummy.bib");
        fs::write(&dummy, "@misc{outside,}\n").unwrap();
        fs::remove_file(&other).unwrap();
        std::os::unix::fs::symlink(&dummy, &other).unwrap();
        session.execute("file.close", &serde_json::json!({"index":session.active_index().unwrap(), "discard":true})).unwrap();
        assert_eq!(session.bibliography().entry_count(), 0);
        assert!(!session.bibliography().issues.is_empty());
        assert!(session.live_bibliography().find("Picked").is_none());
        assert!(session.live_bibliography().find("outside").is_none());
        // Subsequent ordinary dirty revision must not reactivate an unchecked disk fallback.
        let index = session.documents().iter().position(|doc| doc.path == other).unwrap();
        session.mark_dirty(index);
        assert_eq!(session.live_bibliography().entry_count(), 0);
        assert!(!session.live_bibliography().issues.is_empty());
        assert_eq!(fs::read_to_string(&dummy).unwrap(), "@misc{outside,}\n");
        fixture.assert_original();
    }

    #[test]
    fn local_reference_checked_recovery_stays_active_through_manual_clean_then_dirty_edit() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        // An editor may return the buffer to the original clean text without expressly
        // resolving the manual reference receipt. This must not disable the checked writer.
        let doc = session.active_document_mut().unwrap();
        doc.text = ORIGINAL.into();
        doc.dirty = false;
        session.revision = session.revision.wrapping_add(1);
        session.recovery_dirty = true;
        session.checkpoint_recovery().unwrap();
        assert!(session.local_reference_pending_path().is_some());
        let doc = session.active_document_mut().unwrap();
        doc.text = format!("{ORIGINAL}\n{RAW}\n");
        doc.dirty = true;
        session.revision = session.revision.wrapping_add(1);
        session.recovery_dirty = true;
        session.checkpoint_recovery().unwrap();
        assert_eq!(session.autosave().unwrap(), 0);
        fixture.assert_original();
        drop(session);
        let mut reopened = fixture.session();
        reopened.execute("recovery.restore", &serde_json::json!({})).unwrap();
        assert!(reopened.local_reference_pending_path().is_some());
        assert_eq!(reopened.autosave().unwrap(), 0);
        fixture.assert_original();
    }

    #[test]
    fn local_reference_crash_restores_manual_only_without_reopening_library() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        fixture.assert_original();
        drop(preview);
        drop(library);
        drop(session);
        fs::remove_file(&fixture.library).unwrap();
        let mut reopened = fixture.session();
        assert_eq!(reopened.pending_recovery_count(), 1);
        reopened.execute("recovery.restore", &serde_json::json!({})).unwrap();
        assert_eq!(reopened.local_reference_pending_path(), Some(fixture.destination().as_path()));
        assert!(!reopened.can_undo_local_reference());
        assert_eq!(reopened.autosave().unwrap(), 0);
        assert_eq!(fs::read_to_string(fixture.destination()).unwrap(), ORIGINAL);
        reopened.save_active().unwrap();
        assert!(fs::read_to_string(fixture.destination()).unwrap().contains(RAW));
        assert!(!fixture.library.exists());
        drop(reopened);
        assert_eq!(fixture.session().pending_recovery_count(), 0);
    }

    #[test]
    fn local_reference_blocks_direct_engine_build_before_spawn_live_and_pending_recovery() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        session.apply_local_bib_import(&library, &preview, plan).unwrap();
        // Empty synthetic toolchain: even a broken guard cannot launch a real compiler.
        fn assert_blocked(session: &mut Session) {
            session.toolchain = Some(pho_typeset_build::Toolchain::default());
            let failure = session.execute("build.run", &serde_json::json!({"trusted": true})).unwrap_err();
            assert!(failure.to_string().contains("pending reference draft"));
            assert!(!session.has_build_worker());
            assert_eq!(session.status(), crate::BuildStatus::Idle);
            let failure = session.start_build_with_policy(false, crate::Backend::Retex, None, false).unwrap_err();
            assert!(failure.to_string().contains("pending reference draft"));
            assert!(session.retex.is_none());
        }
        assert_blocked(&mut session);
        drop(session);
        let mut reopened = fixture.session();
        assert!(reopened.local_reference_pending_path().is_none());
        assert!(reopened.has_pending_local_reference());
        assert_blocked(&mut reopened);
        assert!(!fixture.project.join("main.pdf").exists());
        fixture.assert_original();
    }

    #[test]
    fn local_reference_uncertain_recovery_publication_does_not_alter_buffer_or_source() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        let revision = session.revision();
        let documents = session.documents().len();
        session.recovery.as_mut().unwrap().fail_reference_after_publish = true;
        let failure = session.apply_local_bib_import(&library, &preview, plan).unwrap_err();
        assert!(failure.to_string().contains("no buffer or source changed"));
        assert_eq!(session.revision(), revision);
        assert_eq!(session.documents().len(), documents);
        assert!(session.local_reference_pending_path().is_none());
        fixture.assert_original();
        drop(session);
        // The verified-failure path did not assert that the staged recovery draft was absent.
        let mut reopened = fixture.session();
        assert_eq!(reopened.pending_recovery_count(), 1);
        reopened.execute("recovery.restore", &serde_json::json!({})).unwrap();
        assert_eq!(reopened.autosave().unwrap(), 0);
        assert!(reopened.local_reference_pending_path().is_some());
        fixture.assert_original();
    }

    #[cfg(unix)]
    #[test]
    fn local_reference_refuses_substituted_recovery_directory_before_buffer_mutation() {
        let fixture = Fixture::new();
        let mut session = fixture.session();
        let (library, preview) = fixture.preview();
        let plan = fixture.plan(&session, &library, &preview);
        let folder = fs::read_dir(&fixture.recovery).unwrap().next().unwrap().unwrap().path();
        let previous = folder.with_extension("old");
        fs::rename(&folder, &previous).unwrap();
        fs::create_dir(&folder).unwrap();
        let revision = session.revision();
        assert!(session.apply_local_bib_import(&library, &preview, plan).is_err());
        assert!(session.local_reference_pending_path().is_none());
        assert_eq!(session.revision(), revision);
        assert!(!folder.join("drafts.json").exists());
        fixture.assert_original();
    }
}
