//! The native LaTeX cite action is a typed, activation-bound buffer edit.
//! It cannot insert LaTeX syntax into a bibliography/Typst/text buffer.

use crate::{EngineError, Result, Session, history_io::RootIdentity, search, table_boundary::VisualEditActivation};
use pho_typeset_project::{FileKind, MAX_FILE_BYTES};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Arc};

#[derive(Clone)]
pub struct CitationInsertTarget {
    path: PathBuf,
    offset: usize,
    revision: u64,
    activation: VisualEditActivation,
    source_digest: [u8; 32],
    parent_pin: Arc<RootIdentity>,
    file_pin: Arc<RootIdentity>,
}

fn stale() -> EngineError {
    EngineError::CitationInsertStale
}

impl Session {
    /// A read-free affordance only; apply still rechecks all authority and bytes.
    pub fn can_insert_latex_citation(&self) -> bool {
        let Some(document) = self.active_document() else { return false };
        let Some(project) = self.project.as_ref() else { return false };
        self.review_root_pin.is_some()
            && self.local_reference.is_none()
            && self.reference_cleanup_error().is_none()
            && self.pending_recovery_count() == 0
            && project.files().iter().any(|file| file.kind == FileKind::Tex && file.path == document.path)
    }

    /// Capture the actual active source/caret and checked file/parent identity
    /// at the moment the user opens the picker or clicks an immediate Cite.
    pub fn prepare_latex_citation_insert(&self, offset: usize) -> Result<CitationInsertTarget> {
        if !self.can_insert_latex_citation() {
            return Err(EngineError::CitationInsertUnavailable);
        }
        let document = self.active_document().ok_or_else(stale)?;
        if offset > document.text.chars().count() {
            return Err(stale());
        }
        let project = self.project.as_ref().ok_or_else(stale)?;
        let root_pin = self.review_root_pin.as_ref().ok_or_else(stale)?;
        let root = search::pinned_root(project, root_pin).map_err(|_| stale())?;
        let relative = document.path.strip_prefix(project.root()).map_err(|_| stale())?;
        let parent = root.subdirectory(relative.parent().ok_or_else(stale)?).map_err(|_| stale())?;
        let name = relative.file_name().ok_or_else(stale)?;
        let parent_pin = parent.pin_identity().map_err(|_| stale())?;
        let file_pin = parent.pin_regular(name).map_err(|_| stale())?;
        let target = CitationInsertTarget {
            path: document.path.clone(),
            offset,
            revision: self.revision(),
            activation: self.visual_edit_activation(),
            source_digest: Sha256::digest(document.text.as_bytes()).into(),
            parent_pin: Arc::new(parent_pin),
            file_pin: Arc::new(file_pin),
        };
        self.verify_citation_insert_target(&target)?;
        Ok(target)
    }

    fn verify_citation_insert_target(&self, target: &CitationInsertTarget) -> Result<()> {
        let document = self.active_document().ok_or_else(stale)?;
        if !self.can_insert_latex_citation()
            || document.path != target.path
            || self.revision() != target.revision
            || self.visual_edit_activation() != target.activation
            || <[u8; 32]>::from(Sha256::digest(document.text.as_bytes())) != target.source_digest
            || target.offset > document.text.chars().count()
        {
            return Err(stale());
        }
        let project = self.project.as_ref().ok_or_else(stale)?;
        let pin = self.review_root_pin.as_ref().ok_or_else(stale)?;
        let root = search::pinned_root(project, pin).map_err(|_| stale())?;
        let relative = document.path.strip_prefix(project.root()).map_err(|_| stale())?;
        let parent = root.subdirectory(relative.parent().ok_or_else(stale)?).map_err(|_| stale())?;
        parent.verify_identity(&target.parent_pin).map_err(|_| stale())?;
        let file = parent.read_pinned(relative.file_name().ok_or_else(stale)?, MAX_FILE_BYTES, Some(&target.file_pin)).map_err(|_| stale())?;
        if file.bytes != document.original.as_bytes() || (!document.dirty && document.text != document.original) {
            return Err(stale());
        }
        parent.verify_identity(&target.parent_pin).map_err(|_| stale())?;
        root.verify().map_err(|_| stale())?;
        Ok(())
    }

    /// Insert the selected literal key at the captured caret. A selection is
    /// not a deletion grant: only insert, then return the exact new char offset.
    pub fn apply_latex_citation_insert(&mut self, target: &CitationInsertTarget, key: &str) -> Result<Value> {
        self.verify_citation_insert_target(target)?;
        if !Self::citation_rename_key_valid(key) {
            return Err(EngineError::CitationInsertKey);
        }
        self.checked_citation_insert_key(key).map_err(|_| EngineError::CitationInsertKey)?;
        self.verify_citation_insert_target(target)?;
        let document = self.active_document().ok_or_else(stale)?;
        search::result_size_check(document.text.len().saturating_add(key.len()).saturating_add(7))?;
        let text = format!("\\cite{{{key}}}");
        self.execute("file.insert", &json!({"offset":target.offset,"text":text}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn checked_citation_inserts_only_at_exact_unicode_caret_and_rejects_other_sources() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        let notes = root.path().join("notes.txt");
        let typst = root.path().join("notes.typ");
        let source = "Việt Nam";
        let bib_text = "@misc{paper,title={Paper}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&bib, bib_text).unwrap();
        fs::write(&notes, "plain text").unwrap();
        fs::write(&typst, "@paper").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(session.can_insert_latex_citation());
        assert!(session.prepare_latex_citation_insert(100).is_err());
        let target = session.prepare_latex_citation_insert(4).unwrap();
        let result = session.apply_latex_citation_insert(&target, "paper").unwrap();
        assert_eq!(session.active_document().unwrap().text, "Việt\\cite{paper} Nam");
        assert_eq!(result["offset"], 4 + "\\cite{paper}".chars().count());
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert!(session.apply_latex_citation_insert(&target, "paper").is_err());
        for path in [&bib, &notes, &typst] {
            session.open_file(path).unwrap();
            let before = session.active_document().unwrap().text.clone();
            assert!(!session.can_insert_latex_citation());
            assert!(matches!(session.prepare_latex_citation_insert(0), Err(EngineError::CitationInsertUnavailable)));
            assert_eq!(session.active_document().unwrap().text, before);
            assert!(!session.active_document().unwrap().dirty);
        }
        assert_eq!(fs::read_to_string(&bib).unwrap(), bib_text);
    }

    #[test]
    fn checked_citation_rejects_stale_activation_invalid_duplicate_and_missing_keys() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let other = root.path().join("other.tex");
        let bib = root.path().join("refs.bib");
        let source = "Text";
        let bib_text = "@misc{paper,title={Paper}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&other, "Other").unwrap();
        fs::write(&bib, bib_text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let target = session.prepare_latex_citation_insert(2).unwrap();
        session.open_file(&other).unwrap();
        session.open_file(&main).unwrap();
        assert!(matches!(session.apply_latex_citation_insert(&target, "paper"), Err(EngineError::CitationInsertStale)));
        let target = session.prepare_latex_citation_insert(2).unwrap();
        for invalid in ["missing", "\\dynamic", "*", "paper,other"] {
            assert!(matches!(session.apply_latex_citation_insert(&target, invalid), Err(EngineError::CitationInsertKey)));
        }
        fs::write(&bib, format!("{bib_text}@misc{{paper,title={{Duplicate}}}}\n")).unwrap();
        assert!(matches!(session.apply_latex_citation_insert(&target, "paper"), Err(EngineError::CitationInsertKey)));
        assert_eq!(session.active_document().unwrap().text, source);
        assert!(!session.active_document().unwrap().dirty);
        fs::write(&bib, bib_text).unwrap();
        let target = session.prepare_latex_citation_insert(1).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"Changed "})).unwrap();
        assert!(matches!(session.apply_latex_citation_insert(&target, "paper"), Err(EngineError::CitationInsertStale)));
        assert_eq!(session.active_document().unwrap().text, "Changed Text");
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn checked_citation_accepts_standard_bibtex_macros_and_dependent_fields() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        fs::write(&main, "Text").unwrap();
        let bibliography = r#"@string{pub = "Example"}
@proceedings{parent, title={Proceedings}, publisher=pub}
@inproceedings{paper, title={Part} # { Two}, crossref={parent}}"#;
        fs::write(&bib, bibliography).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let target = session.prepare_latex_citation_insert(2).unwrap();
        session.apply_latex_citation_insert(&target, "paper").unwrap();
        assert_eq!(session.active_document().unwrap().text, "Te\\cite{paper}xt");
        assert_eq!(fs::read_to_string(bib).unwrap(), bibliography);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn checked_citation_refuses_replaced_same_byte_source_identity() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "Text").unwrap();
        fs::write(root.path().join("refs.bib"), "@misc{paper,title={Paper}}").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let target = session.prepare_latex_citation_insert(2).unwrap();
        let replacement = root.path().join(".replacement");
        fs::write(&replacement, "Text").unwrap();
        fs::remove_file(&main).unwrap();
        fs::rename(replacement, &main).unwrap();
        assert!(matches!(session.apply_latex_citation_insert(&target, "paper"), Err(EngineError::CitationInsertStale)));
        assert_eq!(session.active_document().unwrap().text, "Text");
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(main).unwrap(), "Text");
    }
}
