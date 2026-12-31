//! Checked, single-use citation rename preview. This is a buffer transaction,
//! not a source-file writer or macro expander.

use crate::{BufferEdit, Document, EngineError, Result, Session, history_io::RootIdentity, preflight, search};
use pho_typeset_bib::{BibFile, Bibliography};
use pho_typeset_project::{FileKind, MAX_FILE_BYTES, Project};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

// Bound retained file handles and pairwise platform-identity checks.
const MAX_SOURCES: usize = 512;

pub(crate) struct RenameGrant {
    token: String,
    from: String,
    to: String,
    revision: u64,
    digest: [u8; 32],
    pins: Vec<RootIdentity>,
}

struct PlannedEdit {
    edit: BufferEdit,
    relative: String,
    count: usize,
}

struct RenamePlan {
    digest: [u8; 32],
    edits: Vec<PlannedEdit>,
    total: usize,
    bib_paths: Vec<PathBuf>,
    bib_buffers: HashMap<PathBuf, String>,
    pins: Vec<RootIdentity>,
}

fn stale() -> EngineError {
    EngineError::CitationRenameStale
}

fn unavailable() -> EngineError {
    EngineError::Io("Could not verify every checked LaTeX and bibliography source for citation rename.".into())
}

fn frame(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn inventory(project: &Project) -> Result<BTreeMap<String, (PathBuf, FileKind)>> {
    let mut files = BTreeMap::new();
    for file in project.files().iter().filter(|file| matches!(file.kind, FileKind::Tex | FileKind::Bib)) {
        // The UI joins relative names to the project root. Reject ambiguous or
        // lossy display paths rather than issue a misleading rename preview.
        if files.len() >= MAX_SOURCES
            || project.root().join(&file.relative) != file.path
            || files.insert(file.relative.clone(), (file.path.clone(), file.kind)).is_some()
        {
            return Err(unavailable());
        }
    }
    Ok(files)
}

fn report(plan: &RenamePlan) -> Value {
    let files = plan.edits.iter().map(|edit| json!({"file":edit.relative,"count":edit.count})).collect::<Vec<_>>();
    json!({"files":files,"total":plan.total})
}

impl Session {
    /// Validate a literal key before enabling the native rename action.
    pub fn citation_rename_key_valid(key: &str) -> bool {
        preflight::rename_key_valid(key)
    }

    /// Cancel a pending native confirmation without granting any write.
    pub fn discard_citation_rename_preview(&mut self) {
        self.citation_rename_grant = None;
    }

    pub(crate) fn preview_citation_rename(&mut self, from: &str, to: &str) -> Result<Value> {
        self.discard_citation_rename_preview();
        let plan = self.citation_rename_plan(from, to)?;
        let mut nonce = [0_u8; 16];
        getrandom::fill(&mut nonce).map_err(|_| EngineError::Io("Could not prepare citation rename preview".into()))?;
        let token: String = nonce.iter().map(|byte| format!("{byte:02x}")).collect();
        let mut result = report(&plan);
        result["token"] = json!(token);
        self.citation_rename_grant =
            Some(RenameGrant { token, from: from.to_owned(), to: to.to_owned(), revision: self.revision, digest: plan.digest, pins: plan.pins });
        Ok(result)
    }

    pub(crate) fn apply_citation_rename(&mut self, from: &str, to: &str, token: &str) -> Result<Value> {
        let grant = self.citation_rename_grant.take().ok_or_else(stale)?;
        if grant.token != token || grant.from != from || grant.to != to || grant.revision != self.revision {
            return Err(stale());
        }
        // Re-sample every checked source and compare exact disk/live byte
        // identity before opening a single tab or mutating a buffer.
        let plan = self.citation_rename_plan(from, to).map_err(|_| stale())?;
        if plan.digest != grant.digest || plan.pins.len() != grant.pins.len() {
            return Err(stale());
        }
        for (old, new) in grant.pins.iter().zip(&plan.pins) {
            if !old.same(new).map_err(|_| stale())? {
                return Err(stale());
            }
        }
        let result = report(&plan);
        let mut unopened = Vec::new();
        let mut edits = Vec::with_capacity(plan.edits.len());
        for planned in plan.edits {
            let edit = planned.edit;
            if let Some(document) = self.documents.iter().find(|document| document.path == edit.path) {
                if document.text != edit.before {
                    return Err(stale());
                }
            } else {
                // The checked descriptor already read these exact bytes.
                // Do not re-open a pathname that could now be redirected.
                unopened.push(Document {
                    path: edit.path.clone(),
                    relative: planned.relative,
                    text: edit.before.clone(),
                    original: edit.before.clone(),
                    dirty: false,
                });
            }
            edits.push(edit);
        }
        // Every bibliography path has checked sampled text. Build its new
        // projection without rereading any pathname after validation.
        let bibliography = Bibliography::load_with_buffers(plan.bib_paths, &plan.bib_buffers);
        self.documents.extend(unopened);
        // Unique exact edits were validated above; no further fallible I/O is
        // needed to apply the in-memory transaction. Labels are unaffected.
        self.commit_validated_transaction(edits, false);
        self.bibliography = bibliography;
        if self.checked_reference_bibliography.is_some() {
            self.checked_reference_bibliography = Some(self.revision);
        }
        Ok(result)
    }

    fn citation_rename_plan(&self, from: &str, to: &str) -> Result<RenamePlan> {
        // Pending unopened recovery text is not the sampled disk source.
        // Resolve it explicitly before preparing any project-wide edits.
        if self.pending_recovery_count() > 0 {
            return Err(EngineError::PendingRecovery);
        }
        if from == to || !preflight::rename_key_valid(from) || !preflight::rename_key_valid(to) {
            return Err(EngineError::Io(
                "Use two different literal citation keys without spaces, commas, TeX command characters or wildcard syntax.".into(),
            ));
        }
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        if project.is_typst() || project.files().iter().any(|file| file.kind == FileKind::Typst) {
            return Err(EngineError::CitationRenameMixed);
        }
        let pin = self.review_root_pin.as_ref().ok_or_else(unavailable)?;
        let root = search::pinned_root(project, pin).map_err(|_| unavailable())?;
        let accepted = inventory(project)?;
        let mut fresh = project.clone();
        fresh.refresh_files().map_err(|_| unavailable())?;
        if fresh.files().iter().any(|file| file.kind == FileKind::Typst) {
            return Err(EngineError::CitationRenameMixed);
        }
        if inventory(&fresh)? != accepted {
            return Err(EngineError::Io("The project source inventory changed. Refresh the project before renaming a citation.".into()));
        }
        let mut hash = Sha256::new();
        frame(&mut hash, project.root().to_string_lossy().as_bytes());
        frame(&mut hash, project.main().to_string_lossy().as_bytes());
        frame(&mut hash, from.as_bytes());
        frame(&mut hash, to.as_bytes());
        let mut remaining = search::MAX_BYTES;
        let mut output_remaining = search::MAX_BYTES;
        let mut edits = Vec::new();
        let mut total = 0usize;
        let mut definitions = 0usize;
        let mut bib_paths = Vec::new();
        let mut bib_buffers = HashMap::new();
        let mut pins: Vec<RootIdentity> = Vec::new();
        for (relative, (path, kind)) in accepted {
            let source_relative = path.strip_prefix(project.root()).map_err(|_| unavailable())?;
            let parent = root.subdirectory(source_relative.parent().ok_or_else(unavailable)?).map_err(|_| unavailable())?;
            let name = source_relative.file_name().ok_or_else(unavailable)?;
            let parent_pin = parent.pin_identity().map_err(|_| unavailable())?;
            let file_pin = parent.pin_regular(name).map_err(|_| unavailable())?;
            for previous in &pins {
                if previous.same(&file_pin).map_err(|_| unavailable())? {
                    return Err(EngineError::Io("Aliased project source files cannot be renamed safely.".into()));
                }
            }
            let checked = parent.read_pinned(name, (remaining as u64).min(MAX_FILE_BYTES), Some(&file_pin)).map_err(|_| unavailable())?;
            parent.verify_identity(&parent_pin).map_err(|_| unavailable())?;
            root.verify().map_err(|_| unavailable())?;
            let disk = String::from_utf8(checked.bytes).map_err(|_| unavailable())?;
            remaining = remaining.checked_sub(disk.len()).ok_or_else(unavailable)?;
            pins.push(file_pin);
            let mut open = self.documents.iter().filter(|document| document.path == path);
            let document = open.next();
            if open.next().is_some() {
                return Err(unavailable());
            }
            let text = if let Some(document) = document {
                if document.original != disk || (!document.dirty && document.text != disk) {
                    return Err(EngineError::SourceChanged(path));
                }
                if document.text != disk {
                    remaining = remaining.checked_sub(document.text.len()).ok_or_else(unavailable)?;
                }
                document.text.as_str()
            } else {
                disk.as_str()
            };
            frame(&mut hash, relative.as_bytes());
            frame(&mut hash, disk.as_bytes());
            frame(&mut hash, text.as_bytes());
            hash.update([u8::from(document.is_some())]);
            let (after, count) = match kind {
                FileKind::Tex => preflight::rename_citations(text, from, to)?,
                FileKind::Bib => {
                    let parsed = BibFile::parse_text(path.clone(), text);
                    if !parsed.errors.is_empty() {
                        return Err(EngineError::Io("A checked bibliography has parse errors. Correct it before renaming citations.".into()));
                    }
                    if parsed.entries.iter().any(|entry| entry.key == to) {
                        return Err(EngineError::Io(format!("citation key {to} already exists")));
                    }
                    let matches: Vec<_> = parsed.entries.iter().filter(|entry| entry.key == from).collect();
                    definitions += matches.len();
                    if definitions > 1 {
                        return Err(EngineError::CitationRenameMissingDefinition);
                    }
                    if let Some(entry) = matches.first() {
                        // Exact parser byte offsets, not the first @ on the
                        // source line (multiple entries can share a line).
                        let start = entry.key_end.checked_sub(entry.key.len()).ok_or_else(unavailable)?;
                        if text.get(start..entry.key_end) != Some(from) {
                            return Err(unavailable());
                        }
                        search::size_check(text, from, to, 1)?;
                        (format!("{}{}{}", &text[..start], to, &text[entry.key_end..]), 1)
                    } else {
                        (String::new(), 0)
                    }
                }
                _ => unreachable!(),
            };
            if count != 0 {
                search::result_size_check(after.len())?;
                output_remaining = output_remaining.checked_sub(after.len()).ok_or_else(unavailable)?;
            }
            if kind == FileKind::Bib {
                bib_paths.push(path.clone());
                bib_buffers.insert(path.clone(), if count == 0 { text.to_owned() } else { after.clone() });
            }
            if count != 0 {
                total += count;
                edits.push(PlannedEdit { edit: BufferEdit { path, before: text.to_owned(), after }, relative, count });
            }
        }
        // Ensure the originally pinned root is still the activated path
        // after reading. Never publish even a partial plan.
        search::pinned_root(project, pin).map_err(|_| unavailable())?;
        if definitions != 1 || edits.is_empty() {
            return Err(EngineError::CitationRenameMissingDefinition);
        }
        Ok(RenamePlan { digest: hash.finalize().into(), edits, total, bib_paths, bib_buffers, pins })
    }
}
