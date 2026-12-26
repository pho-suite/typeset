//! Checked, buffer-only table dialog actions. This is a lexical source editor,
//! not a TeX evaluator: unsupported syntax remains editable in Code.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use pho_typeset_project::{FileKind, MAX_FILE_BYTES};
use serde_json::json;

use crate::{
    EngineError, Result, Session, StructuredTransactionKind,
    history_io::{Directory, RootIdentity},
    review_exchange::source_digest,
    tables,
};

fn stale() -> EngineError {
    EngineError::Io("The table or its source changed. Reopen Table cells and try again.".into())
}

/// Opaque session, active-document and disk-baseline proof, minted when cells are displayed.
#[derive(Clone)]
pub struct TableEditStamp(Arc<Stamp>);

struct Stamp {
    epoch: Arc<()>,
    root: PathBuf,
    path: PathBuf,
    relative: String,
    revision: u64,
    text_digest: String,
    original_digest: String,
    file_pin: RootIdentity,
}

#[derive(Clone)]
pub struct TableCellTarget {
    pub table: usize,
    pub row: usize,
    pub column: usize,
    pub start: usize,
    pub end: usize,
    pub original: String,
}

#[derive(Clone)]
pub enum TableEditOperation {
    SetCell(String),
    InsertRow,
    DeleteRow,
    InsertColumn,
    DeleteColumn,
    Alignment { column: usize, alignment: String },
    Rules(bool),
    Paste(Vec<Vec<String>>),
}

/// Pure opaque activation identity for the internal Visual action. Holding
/// one retains the old epoch, so A→B→A cannot equal the prior context.
#[doc(hidden)]
#[derive(Clone)]
pub struct VisualEditActivation(Arc<()>);

impl PartialEq for VisualEditActivation {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for VisualEditActivation {}
impl std::hash::Hash for VisualEditActivation {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&Arc::as_ptr(&self.0), state);
    }
}
impl std::fmt::Debug for VisualEditActivation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("VisualEditActivation")
    }
}

/// A single successful checked table transaction has no authority to undo
/// a caption edit (or vice versa).
#[derive(Clone)]
pub struct TableEditReceipt(CheckedEditReceipt);

#[derive(Clone)]
struct CheckedEditReceipt {
    stamp: TableEditStamp,
    after_revision: u64,
    after_digest: String,
    before_dirty: bool,
}

/// Source-only internal application descriptor. Ranges are in the exact raw
/// UTF-8 source, not a projected image path or ordinal. The graphic line
/// excludes LF but retains indentation, trailing comment and a CR if present.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualCaptionScope {
    pub figure: std::ops::Range<usize>,
    pub graphic_line: std::ops::Range<usize>,
    /// Exact accepted detokenize spelling; no decoded asset path is exposed.
    pub detokenized: bool,
    pub body: std::ops::Range<usize>,
    pub text: String,
}

/// Opaque one-use authority for the selected caption in the active document.
/// Its source pin is shared with the checked table boundary.
#[doc(hidden)]
#[derive(Clone)]
pub struct CaptionEditStamp {
    base: TableEditStamp,
    scope: VisualCaptionScope,
    grant: Arc<()>,
}

impl CaptionEditStamp {
    pub fn scope(&self) -> &VisualCaptionScope {
        &self.scope
    }
}

#[doc(hidden)]
#[derive(Clone)]
pub struct CaptionEditReceipt {
    checked: CheckedEditReceipt,
    before: VisualCaptionScope,
    after: VisualCaptionScope,
}

impl CaptionEditReceipt {
    pub fn path(&self) -> &Path {
        &self.checked.stamp.0.path
    }
    pub fn before_scope(&self) -> &VisualCaptionScope {
        &self.before
    }
    pub fn after_scope(&self) -> &VisualCaptionScope {
        &self.after
    }
}

#[doc(hidden)]
pub fn visual_caption_scopes(source: &str) -> Vec<VisualCaptionScope> {
    crate::structures::figure_caption::runtime_captions(source)
}

fn caption_stale() -> EngineError {
    EngineError::Io("The figure caption or its source changed. Reopen the caption and try again.".into())
}

fn caption_unsupported() -> EngineError {
    EngineError::Io("This caption edit is not supported in Visual. Edit the source in Code.".into())
}

/// Internal application adapter: exact directly editable Visual table source
/// extents. No file access or externally routable command is introduced.
#[doc(hidden)]
pub fn visual_table_extents(source: &str) -> Vec<std::ops::Range<usize>> {
    crate::tables::visual_context::extents(source)
}

/// Internal application adapter: prove the prospective existing SetCell
/// splice stays in the same supported table extent before checked Apply.
#[doc(hidden)]
pub fn visual_table_after_cell(
    source: &str,
    extent: &std::ops::Range<usize>,
    target: &TableCellTarget,
    replacement: &str,
) -> Option<std::ops::Range<usize>> {
    crate::tables::visual_context::after_cell(source, extent, target, replacement)
}

impl Session {
    /// Internal, read-free activation identity. This grants no edit authority.
    #[doc(hidden)]
    pub fn visual_edit_activation(&self) -> VisualEditActivation {
        VisualEditActivation(self.structured_epoch.clone())
    }

    // The checked table boundary only needs the active buffer. Refreshing
    // the project-wide saved indexes here would read unrelated disk paths.
    pub(crate) fn apply_table_transaction(&mut self, path: PathBuf, before: String, after: String) -> Result<()> {
        self.apply_structured_buffer(path, before, after, StructuredTransactionKind::RawTable)
    }

    fn apply_structured_buffer(&mut self, path: PathBuf, before: String, after: String, kind: fn(u64) -> StructuredTransactionKind) -> Result<()> {
        if after.len() as u64 > MAX_FILE_BYTES {
            return Err(EngineError::Io("The structured edit exceeds the source size limit.".into()));
        }
        self.apply_transaction_inner(vec![crate::BufferEdit { path, before, after }], false)?;
        self.last_structured_transaction = Some(kind(self.revision));
        Ok(())
    }

    fn table_source(&self) -> Result<(Directory, &std::ffi::OsStr)> {
        let project = self.project.as_ref().ok_or_else(stale)?;
        let doc = self.active_document().ok_or_else(stale)?;
        if FileKind::from_path(&doc.path) != FileKind::Tex
            || !project.files().iter().any(|file| file.path == doc.path && file.relative == doc.relative)
            || doc.text.len() as u64 > MAX_FILE_BYTES
            || self.has_pending_draft(&doc.path)
            || self.has_pending_local_reference()
            || self.reference_cleanup_unverified.is_some()
            || self.last_review_receipt.is_some()
            || self.has_build_worker()
        {
            return Err(stale());
        }
        let relative = doc.path.strip_prefix(project.root()).map_err(|_| stale())?;
        let parent = relative.parent().ok_or_else(stale)?;
        let name = relative.file_name().ok_or_else(stale)?;
        let pin = self.review_root_pin.as_ref().ok_or_else(stale)?;
        let root = Directory::open(project.root()).map_err(|_| stale())?;
        root.verify_file_identity(pin).map_err(|_| stale())?;
        let directory = root.subdirectory(parent).map_err(|_| stale())?;
        Ok((directory, name))
    }

    pub fn table_edit_stamp(&self) -> Result<TableEditStamp> {
        let (directory, name) = self.table_source()?;
        let doc = self.active_document().ok_or_else(stale)?;
        let file_pin = directory.pin_regular(name).map_err(|_| stale())?;
        let saved = directory.read_pinned(name, MAX_FILE_BYTES, Some(&file_pin)).map_err(|_| stale())?;
        if saved.bytes != doc.original.as_bytes() {
            return Err(stale());
        }
        Ok(TableEditStamp(Arc::new(Stamp {
            epoch: self.structured_epoch.clone(),
            root: self.project.as_ref().ok_or_else(stale)?.root().to_owned(),
            path: doc.path.clone(),
            relative: doc.relative.clone(),
            revision: self.revision,
            text_digest: source_digest(doc.text.as_bytes()),
            original_digest: source_digest(doc.original.as_bytes()),
            file_pin,
        })))
    }

    fn verify_table_context(&self, stamp: &Stamp, revision: u64, digest: &str) -> Result<()> {
        let doc = self.active_document().ok_or_else(stale)?;
        if !Arc::ptr_eq(&self.structured_epoch, &stamp.epoch)
            || self.project.as_ref().is_none_or(|project| project.root() != stamp.root)
            || doc.path != stamp.path
            || doc.relative != stamp.relative
            || self.revision != revision
            || source_digest(doc.text.as_bytes()) != digest
            || source_digest(doc.original.as_bytes()) != stamp.original_digest
        {
            return Err(stale());
        }
        let (directory, name) = self.table_source()?;
        let saved = directory.read_pinned(name, MAX_FILE_BYTES, Some(&stamp.file_pin)).map_err(|_| stale())?;
        if saved.bytes != doc.original.as_bytes() {
            return Err(stale());
        }
        Ok(())
    }

    pub fn apply_table_edit(
        &mut self,
        stamp: &TableEditStamp,
        target: &TableCellTarget,
        operation: TableEditOperation,
    ) -> Result<Option<TableEditReceipt>> {
        let stamp = &stamp.0;
        self.verify_table_context(stamp, stamp.revision, &stamp.text_digest)?;
        let doc = self.active_document().ok_or_else(stale)?;
        let before_dirty = doc.dirty;
        let scanned = tables::scan(&doc.text);
        let (table, cell) = tables::unique_cell_start(&scanned, target.start).ok_or_else(stale)?;
        if table.complex()
            || !target.table.checked_sub(1).and_then(|index| scanned.get(index)).is_some_and(|candidate| std::ptr::eq(candidate, table))
            || (cell.row + 1, cell.column + 1, cell.end, cell.text.as_str()) != (target.row, target.column, target.end, target.original.as_str())
        {
            return Err(stale());
        }
        let start = cell.start;
        let (command, params) = match operation {
            TableEditOperation::SetCell(text) => ("tables.set_cell", json!({"start": start, "end": cell.end, "original": cell.text, "text": text})),
            TableEditOperation::InsertRow => ("tables.insert_row", json!({"start":start})),
            TableEditOperation::DeleteRow => ("tables.delete_row", json!({"start":start})),
            TableEditOperation::InsertColumn => ("tables.insert_column", json!({"start":start})),
            TableEditOperation::DeleteColumn => ("tables.delete_column", json!({"start":start})),
            TableEditOperation::Alignment { column, alignment } => {
                ("tables.set_alignment", json!({"start":start, "column":column, "alignment":alignment}))
            }
            TableEditOperation::Rules(booktabs) => ("tables.set_rules", json!({"start":start, "booktabs":booktabs})),
            TableEditOperation::Paste(rows) => ("tables.paste_cells", json!({"start":start, "rows":rows})),
        };
        self.execute(command, &params)?;
        if self.revision == stamp.revision {
            return Ok(None);
        }
        self.last_structured_transaction = Some(StructuredTransactionKind::CheckedTable(self.revision));
        Ok(Some(TableEditReceipt(CheckedEditReceipt {
            stamp: TableEditStamp(stamp.clone()),
            after_revision: self.revision,
            after_digest: source_digest(self.active_document().ok_or_else(stale)?.text.as_bytes()),
            before_dirty,
        })))
    }

    pub fn can_undo_table_edit(&self, receipt: &TableEditReceipt) -> bool {
        self.can_undo_checked_edit(&receipt.0, StructuredTransactionKind::CheckedTable(receipt.0.after_revision))
    }

    fn can_undo_checked_edit(&self, receipt: &CheckedEditReceipt, kind: StructuredTransactionKind) -> bool {
        let stamp = &receipt.stamp.0;
        // UI may call this on modal open; Undo itself repeats checked disk reads.
        Arc::ptr_eq(&self.structured_epoch, &stamp.epoch)
            && self.revision == receipt.after_revision
            && self.last_structured_transaction == Some(kind)
            && self.active_document().is_some_and(|doc| doc.path == stamp.path && source_digest(doc.text.as_bytes()) == receipt.after_digest)
            && self.last_transaction.as_ref().is_some_and(|transaction| {
                transaction.revision == receipt.after_revision
                    && transaction.edits.len() == 1
                    && transaction.edits[0].path == stamp.path
                    && source_digest(transaction.edits[0].before.as_bytes()) == stamp.text_digest
                    && source_digest(transaction.edits[0].after.as_bytes()) == receipt.after_digest
            })
    }

    pub fn undo_table_edit(&mut self, view: &TableEditStamp, receipt: &TableEditReceipt) -> Result<()> {
        self.undo_checked_edit(view, &receipt.0, StructuredTransactionKind::CheckedTable(receipt.0.after_revision))
    }

    fn undo_checked_edit(&mut self, view: &TableEditStamp, receipt: &CheckedEditReceipt, kind: StructuredTransactionKind) -> Result<()> {
        self.verify_table_context(&view.0, view.0.revision, &view.0.text_digest)?;
        self.verify_table_context(&receipt.stamp.0, receipt.after_revision, &receipt.after_digest)?;
        if !self.can_undo_checked_edit(receipt, kind) {
            return Err(stale());
        }
        self.undo_last_transaction_inner(false)?;
        self.active_document_mut().ok_or_else(stale)?.dirty = receipt.before_dirty;
        Ok(())
    }
    /// Open or reopen exactly one current caption, revoking any previous
    /// unconsumed modal grant. Reading the shared stamp is the first disk
    /// access by this feature, and is limited to the checked active TeX file.
    #[doc(hidden)]
    pub fn caption_edit_stamp(&mut self, expected: &VisualCaptionScope) -> Result<CaptionEditStamp> {
        self.caption_grant = None;
        let base = self.table_edit_stamp().map_err(|_| caption_stale())?;
        let doc = self.active_document().ok_or_else(caption_stale)?;
        let scope = visual_caption_scopes(&doc.text).into_iter().find(|scope| scope == expected).ok_or_else(caption_stale)?;
        let grant = Arc::new(());
        self.caption_grant = Some(grant.clone());
        Ok(CaptionEditStamp { base, scope, grant })
    }

    /// Cancel/Escape closes the one outstanding caption modal authority.
    #[doc(hidden)]
    pub fn cancel_caption_edit(&mut self) {
        self.caption_grant = None;
    }

    fn consume_caption_grant(&mut self, stamp: &CaptionEditStamp) -> Result<()> {
        if !self.caption_grant.as_ref().is_some_and(|grant| Arc::ptr_eq(grant, &stamp.grant)) {
            return Err(caption_stale());
        }
        self.caption_grant = None;
        Ok(())
    }

    /// The single allowed production caption mutation. The pure checked
    /// plan supplies the entire prospective buffer; no arbitrary splice or
    /// asset/path update route is exposed.
    #[doc(hidden)]
    pub fn apply_caption_edit(&mut self, stamp: &CaptionEditStamp, text: &str) -> Result<Option<CaptionEditReceipt>> {
        self.consume_caption_grant(stamp)?;
        let pin = &stamp.base.0;
        self.verify_table_context(pin, pin.revision, &pin.text_digest).map_err(|_| caption_stale())?;
        let doc = self.active_document().ok_or_else(caption_stale)?;
        let path = doc.path.clone();
        let before_dirty = doc.dirty;
        let before = doc.text.clone();
        let Some((after, scope)) = crate::structures::figure_caption::runtime_plan(&before, &stamp.scope, text).map_err(|_| caption_unsupported())?
        else {
            return Ok(None);
        };
        self.apply_structured_buffer(path, before, after, StructuredTransactionKind::CheckedCaption)?;
        let checked = CheckedEditReceipt {
            stamp: stamp.base.clone(),
            after_revision: self.revision,
            after_digest: source_digest(self.active_document().ok_or_else(caption_stale)?.text.as_bytes()),
            before_dirty,
        };
        Ok(Some(CaptionEditReceipt { checked, before: stamp.scope.clone(), after: scope }))
    }

    #[doc(hidden)]
    pub fn can_undo_caption_edit(&self, receipt: &CaptionEditReceipt) -> bool {
        self.can_undo_checked_edit(&receipt.checked, StructuredTransactionKind::CheckedCaption(receipt.checked.after_revision))
    }

    #[doc(hidden)]
    pub fn undo_caption_edit(&mut self, view: &CaptionEditStamp, receipt: &CaptionEditReceipt) -> Result<()> {
        self.consume_caption_grant(view)?;
        if view.scope != receipt.after {
            return Err(caption_stale());
        }
        self.undo_checked_edit(&view.base, &receipt.checked, StructuredTransactionKind::CheckedCaption(receipt.checked.after_revision))
            .map_err(|_| caption_stale())
    }
}

impl TableEditReceipt {
    pub fn path(&self) -> &Path {
        &self.0.stamp.0.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BufferEdit;
    use std::fs;

    const SOURCE: &str = r#"outside A
\begin{tabular}{ll}
A & B \\
C & D \\
\end{tabular}
suffix
"#;

    fn fixture() -> (tempfile::TempDir, Session) {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("main.tex"), SOURCE).unwrap();
        fs::write(temp.path().join("other.tex"), SOURCE).unwrap();
        let mut session = Session::default();
        session.open_project_with_main(temp.path(), Some(&temp.path().join("main.tex"))).unwrap();
        (temp, session)
    }

    fn target(session: &Session) -> TableCellTarget {
        let scanned = tables::scan(&session.active_document().unwrap().text);
        let cell = &scanned[0].cells[0];
        TableCellTarget { table: 1, row: cell.row + 1, column: cell.column + 1, start: cell.start, end: cell.end, original: cell.text.clone() }
    }

    fn unchanged(session: &Session, revision: u64) {
        assert_eq!(session.revision(), revision);
        assert!(session.documents().iter().all(|doc| doc.text == SOURCE && !doc.dirty));
        assert!(session.last_transaction.is_none());
        assert!(!session.recovery_dirty);
    }

    #[test]
    fn table_boundary_rejects_noncell_ranges_structural_payloads_and_bad_paste() {
        let (_root, mut session) = fixture();
        let cell = target(&session);
        let revision = session.revision();
        for (start, end, original) in [(8, 9, "A"), (8, 8, ""), (cell.start, cell.end + 1, "A ")] {
            assert!(session.execute("tables.set_cell", &json!({"start":start,"end":end,"original":original,"text":"X"})).is_err());
        }
        for bad in [
            r"a & b",
            r"a \\ b",
            r"\end{tabular}",
            r"\begin{tabular}",
            "bad%",
            "a\rb",
            "a\nb",
            r"\hline",
            r"\cr",
            r"\multicolumn{2}{l}{X}",
            r"\textbf{X",
            "}",
            "\\",
            r"\catcode",
            r"\bgroup",
            r"\egroup",
            r"\begingroup",
            r"\endgroup",
        ] {
            assert!(session.execute("tables.set_cell", &json!({"start":cell.start,"end":cell.end,"original":"A","text":bad})).is_err(), "{bad:?}");
            assert!(session.execute("tables.paste_cells", &json!({"start":cell.start,"rows":[["X",bad]]})).is_err(), "{bad:?}");
            unchanged(&session, revision);
        }
        assert!(session.execute("tables.paste_cells", &json!({"start":cell.start,"rows":[["X",1]]})).is_err());
        unchanged(&session, revision);
    }

    #[test]
    fn table_boundary_stamps_reject_wrong_context_and_noop_does_not_dirty() {
        let (root, mut session) = fixture();
        let stamp = session.table_edit_stamp().unwrap();
        let cell = target(&session);
        let revision = session.revision();
        assert!(session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("A".into())).unwrap().is_none());
        let mut forged = cell.clone();
        forged.row = 2;
        assert!(session.apply_table_edit(&stamp, &forged, TableEditOperation::DeleteRow).is_err());
        unchanged(&session, revision);
        session.open_file(root.path().join("other.tex")).unwrap();
        assert!(session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("wrong".into())).is_err());
        session.open_file(root.path().join("main.tex")).unwrap();
        assert!(session.apply_table_edit(&stamp, &cell, TableEditOperation::InsertRow).is_err());
        unchanged(&session, revision);
        let stamp = session.table_edit_stamp().unwrap();
        let mut second = Session::default();
        second.open_project_with_main(root.path(), Some(&root.path().join("main.tex"))).unwrap();
        assert!(second.apply_table_edit(&stamp, &cell, TableEditOperation::DeleteColumn).is_err());
        fs::write(root.path().join("main.tex"), "external edit").unwrap();
        assert!(session.apply_table_edit(&stamp, &cell, TableEditOperation::Paste(vec![vec!["X".into()]])).is_err());
        unchanged(&session, revision);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "external edit");
    }

    #[test]
    fn table_boundary_checked_undo_preserves_prior_dirty_and_refuses_later_edits() {
        let (root, mut session) = fixture();
        let cell = target(&session);
        let stamp = session.table_edit_stamp().unwrap();
        let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell(r"\textbf{Tiếng Việt} \& \%".into())).unwrap().unwrap();
        let expected = format!("{}{}{}", &SOURCE[..cell.start], r"\textbf{Tiếng Việt} \& \%", &SOURCE[cell.end..]);
        assert_eq!(session.active_document().unwrap().text, expected);
        assert!(session.active_document().unwrap().dirty && session.recovery_dirty);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
        let view = session.table_edit_stamp().unwrap();
        session.undo_table_edit(&view, &receipt).unwrap();
        assert_eq!(session.active_document().unwrap().text, SOURCE);
        assert!(!session.active_document().unwrap().dirty);
        let path = session.active_document().unwrap().path.clone();
        let dirty = SOURCE.replace("suffix", "unsaved suffix");
        session.apply_transaction(vec![BufferEdit { path: path.clone(), before: SOURCE.into(), after: dirty.clone() }]).unwrap();
        let stamp = session.table_edit_stamp().unwrap();
        let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::Paste(vec![vec!["X".into(), "Y".into()]])).unwrap().unwrap();
        let view = session.table_edit_stamp().unwrap();
        session.undo_table_edit(&view, &receipt).unwrap();
        assert_eq!(session.active_document().unwrap().text, dirty);
        assert!(session.active_document().unwrap().dirty);
        let stamp = session.table_edit_stamp().unwrap();
        let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("Z".into())).unwrap().unwrap();
        let before = session.active_document().unwrap().text.clone();
        session.apply_transaction(vec![BufferEdit { path, before: before.clone(), after: format!("{before}later") }]).unwrap();
        let view = session.table_edit_stamp().unwrap();
        let current = session.active_document().unwrap().text.clone();
        assert!(session.undo_table_edit(&view, &receipt).is_err());
        assert_eq!(session.active_document().unwrap().text, current);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
    }

    // Generic Undo is callable independently of the GUI. Refusing it must
    // preserve all transaction/dirty/recovery state, not merely the active text.
    fn assert_generic_table_undo_refused(session: &mut Session) {
        let transaction = |value: Option<&crate::Transaction>| {
            value.map(|transaction| {
                (
                    transaction.revision,
                    transaction.edits.iter().map(|edit| (edit.path.clone(), edit.before.clone(), edit.after.clone())).collect::<Vec<_>>(),
                )
            })
        };
        let state = |session: &Session| {
            (
                session.revision(),
                session.documents().iter().map(|doc| (doc.path.clone(), doc.text.clone(), doc.original.clone(), doc.dirty)).collect::<Vec<_>>(),
                transaction(session.last_transaction.as_ref()),
                transaction(session.last_delta.as_ref()),
                session.last_structured_transaction,
                session.recovery_dirty,
                session.pending_recovery_count(),
            )
        };
        let before = state(session);
        assert!(session.undo_last_transaction().unwrap_err().to_string().contains("Undo table edit"));
        assert_eq!(state(session), before);
        assert!(session.execute("edit.undo_transaction", &json!({})).unwrap_err().to_string().contains("Undo table edit"));
        assert_eq!(state(session), before);
    }

    #[test]
    fn table_boundary_generic_undo_requires_checked_receipt_even_after_noop() {
        let (root, mut session) = fixture();
        let cell = target(&session);
        let stamp = session.table_edit_stamp().unwrap();
        let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("changed".into())).unwrap().unwrap();
        let revision = session.revision();
        assert_generic_table_undo_refused(&mut session);

        let cell = target(&session);
        let stamp = session.table_edit_stamp().unwrap();
        assert!(session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell(cell.original.clone())).unwrap().is_none());
        session.execute("tables.set_cell", &json!({"start": cell.start, "end": cell.end, "original": cell.original, "text": cell.original})).unwrap();
        assert_eq!(session.revision(), revision);
        assert!(session.can_undo_table_edit(&receipt));
        assert_generic_table_undo_refused(&mut session);

        let view = session.table_edit_stamp().unwrap();
        session.undo_table_edit(&view, &receipt).unwrap();
        assert_eq!(session.active_document().unwrap().text, SOURCE);
        assert!(!session.active_document().unwrap().dirty);
        assert!(session.last_transaction.is_none() && session.last_structured_transaction.is_none());
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
    }

    #[test]
    fn table_boundary_generic_and_checked_undo_refuse_stale_receipt() {
        for scenario in ["switch", "replace", "save"] {
            let (root, mut session) = fixture();
            let main = root.path().join("main.tex");
            let cell = target(&session);
            let stamp = session.table_edit_stamp().unwrap();
            let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("changed".into())).unwrap().unwrap();
            let edited = session.active_document().unwrap().text.clone();
            match scenario {
                "switch" => {
                    session.open_file(root.path().join("other.tex")).unwrap();
                    assert_generic_table_undo_refused(&mut session);
                    session.open_file(&main).unwrap();
                }
                "replace" => {
                    // Same saved bytes, different regular-file identity; keep the old file
                    // so the test cannot pass merely because an inode number was reused.
                    fs::rename(&main, root.path().join("original.keep")).unwrap();
                    fs::write(&main, SOURCE).unwrap();
                }
                "save" => session.save_active().unwrap(),
                _ => unreachable!(),
            }
            let revision = session.revision();
            let view = session.table_edit_stamp().unwrap();
            assert!(session.undo_table_edit(&view, &receipt).is_err(), "{scenario}");
            assert_generic_table_undo_refused(&mut session);
            assert_eq!(session.revision(), revision, "{scenario}");
            assert_eq!(session.active_document().unwrap().text, edited, "{scenario}");
            assert_eq!(session.active_document().unwrap().dirty, scenario != "save", "{scenario}");
            assert_eq!(fs::read_to_string(&main).unwrap(), if scenario == "save" { edited.as_str() } else { SOURCE }, "{scenario}");
            assert_eq!(fs::read_to_string(root.path().join("other.tex")).unwrap(), SOURCE);
        }
    }

    #[test]
    fn table_boundary_raw_undo_and_later_transactions_are_unchanged() {
        let (root, mut session) = fixture();
        let cell = target(&session);
        session.execute("tables.set_cell", &json!({"start":cell.start,"end":cell.end,"original":cell.original,"text":"raw"})).unwrap();
        assert_eq!(session.execute("edit.undo_transaction", &json!({})).unwrap()["restored"], 1);
        assert_eq!(session.active_document().unwrap().text, SOURCE);

        let cell = target(&session);
        let stamp = session.table_edit_stamp().unwrap();
        let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("checked".into())).unwrap().unwrap();
        let checked = session.active_document().unwrap().text.clone();
        let cell = target(&session);
        session.execute("tables.set_cell", &json!({"start":cell.start,"end":cell.end,"original":cell.original,"text":"later raw"})).unwrap();
        session.undo_last_transaction().unwrap();
        assert_eq!(session.active_document().unwrap().text, checked);
        assert!(!session.can_undo_table_edit(&receipt));

        let cell = target(&session);
        let stamp = session.table_edit_stamp().unwrap();
        let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("another checked".into())).unwrap().unwrap();
        let checked = session.active_document().unwrap().text.clone();
        let path = session.active_document().unwrap().path.clone();
        session.apply_transaction(vec![BufferEdit { path, before: checked.clone(), after: format!("{checked}later") }]).unwrap();
        session.undo_last_transaction().unwrap();
        assert_eq!(session.active_document().unwrap().text, checked);
        assert!(!session.can_undo_table_edit(&receipt));
        assert!(session.last_structured_transaction.is_none());
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
    }

    #[test]
    fn table_boundary_recovery_roundtrip_never_publishes_source() {
        let root = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, SOURCE).unwrap();
        let recovery = private.path().join("recovery");
        let mut session = Session::with_recovery(recovery.clone());
        session.open_project(root.path()).unwrap();
        let cell = target(&session);
        let view = session.table_edit_stamp().unwrap();
        session.apply_table_edit(&view, &cell, TableEditOperation::SetCell("changed".into())).unwrap().unwrap();
        let expected = session.active_document().unwrap().text.clone();
        session.checkpoint_recovery().unwrap();
        assert_eq!(fs::read_to_string(&main).unwrap(), SOURCE);
        drop(session);
        let mut reopened = Session::with_recovery(recovery);
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 1);
        assert!(reopened.table_edit_stamp().is_err());
        reopened.execute("recovery.restore", &json!({})).unwrap();
        assert_eq!(reopened.active_document().unwrap().text, expected);
        assert!(reopened.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(main).unwrap(), SOURCE);
    }

    #[test]
    fn table_boundary_preserves_wrapper_comments_and_unselected_table_bytes() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let source = r#"\begin{table}
% keep wrapper
\caption{Keep}
\begin{tabular}{ll}
A & B \\
C & D \\
\end{tabular}
\end{table}
\begin{tabular}{ll}
E & F \\
\end{tabular}
"#;
        fs::write(&main, source).unwrap();
        let mut session = Session::default();
        session.open_project(root.path()).unwrap();
        let view = session.table_edit_stamp().unwrap();
        let cell = target(&session);
        let receipt = session.apply_table_edit(&view, &cell, TableEditOperation::SetCell(r"\textit{x}".into())).unwrap().unwrap();
        assert_eq!(session.active_document().unwrap().text, source.replacen("A &", r"\textit{x} &", 1));
        let undo_view = session.table_edit_stamp().unwrap();
        session.undo_table_edit(&undo_view, &receipt).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
        assert_eq!(fs::read_to_string(main).unwrap(), source);
    }
    #[test]
    fn table_boundary_apply_and_undo_do_not_read_unrelated_indexed_sources() {
        let root = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let other = root.path().join("other.tex");
        let bib = root.path().join("refs.bib");
        fs::write(&main, SOURCE).unwrap();
        fs::write(&other, r"\label{before-label}").unwrap();
        fs::write(&bib, "@book{before-key, title={Before}}").unwrap();
        let mut session = Session::default();
        session.open_project_with_main(root.path(), Some(&main)).unwrap();
        let labels = session.labels.clone();
        assert!(labels.iter().any(|label| label == "before-label"));
        let keys = |s: &Session| s.bibliography.entries().map(|(_, entry)| entry.key.clone()).collect::<Vec<_>>();
        let before_keys = keys(&session);
        assert_eq!(before_keys, vec!["before-key"]);
        let outside_tex = private.path().join("other.tex");
        let outside_bib = private.path().join("refs.bib");
        fs::write(&outside_tex, r"\label{unrelated-secret-label}").unwrap();
        fs::write(&outside_bib, "@book{unrelated-secret-key, title={Changed}}").unwrap();
        #[cfg(unix)]
        {
            fs::remove_file(&other).unwrap();
            fs::remove_file(&bib).unwrap();
            std::os::unix::fs::symlink(&outside_tex, &other).unwrap();
            std::os::unix::fs::symlink(&outside_bib, &bib).unwrap();
        }
        #[cfg(not(unix))]
        {
            fs::copy(&outside_tex, &other).unwrap();
            fs::copy(&outside_bib, &bib).unwrap();
        }
        let cell = target(&session);
        let stamp = session.table_edit_stamp().unwrap();
        let receipt = session.apply_table_edit(&stamp, &cell, TableEditOperation::SetCell("X".into())).unwrap().unwrap();
        assert_eq!(session.labels, labels);
        assert_eq!(keys(&session), before_keys);
        let view = session.table_edit_stamp().unwrap();
        session.undo_table_edit(&view, &receipt).unwrap();
        assert_eq!(session.labels, labels);
        assert_eq!(keys(&session), before_keys);
        session.execute("tables.set_cell", &json!({"start":cell.start,"end":cell.end,"original":cell.original,"text":"Y"})).unwrap();
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.labels, labels);
        assert_eq!(keys(&session), before_keys);
        assert_eq!(fs::read_to_string(main).unwrap(), SOURCE);
        assert_eq!(fs::read_to_string(outside_bib).unwrap(), "@book{unrelated-secret-key, title={Changed}}");
    }
    #[test]
    fn table_boundary_refuses_multiline_header_and_literal_rule_lines() {
        for (source, should_refuse_cell) in [
            (
                r#"\begin{tabular}
{ll}
A & B \\
C & D \\
\end{tabular}
"#,
                true,
            ),
            (
                r#"\begin{tabular}{ll}
\textbf{
\hline
literal}
 & B \\
C & D \\
\end{tabular}
"#,
                false,
            ),
            (
                r#"\begin{tabular}{ll}
\begin{verbatim}
\hline
\end{verbatim}
 & B \\
C & D \\
\end{tabular}
"#,
                false,
            ),
        ] {
            let root = tempfile::tempdir().unwrap();
            let main = root.path().join("main.tex");
            fs::write(&main, source).unwrap();
            let mut session = Session::default();
            session.open_project(root.path()).unwrap();
            let stamp = session.table_edit_stamp().unwrap();
            let cell = target(&session);
            let revision = session.revision();
            assert!(session.apply_table_edit(&stamp, &cell, TableEditOperation::Rules(true)).is_err());
            if should_refuse_cell {
                for operation in [
                    TableEditOperation::SetCell("X".into()),
                    TableEditOperation::Paste(vec![vec!["X".into()]]),
                    TableEditOperation::InsertRow,
                    TableEditOperation::DeleteRow,
                    TableEditOperation::InsertColumn,
                    TableEditOperation::DeleteColumn,
                    TableEditOperation::Alignment { column: 0, alignment: "c".into() },
                ] {
                    assert!(session.apply_table_edit(&stamp, &cell, operation).is_err());
                }
            }
            assert_eq!(session.active_document().unwrap().text, source);
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(session.revision(), revision);
            assert_eq!(fs::read_to_string(main).unwrap(), source);
        }
    }

    #[test]
    fn table_boundary_structural_edits_refuse_result_over_source_limit() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let mut source = SOURCE.to_owned();
        source.push_str(&"x".repeat(MAX_FILE_BYTES as usize - source.len()));
        fs::write(&main, &source).unwrap();
        let mut session = Session::default();
        session.open_project(root.path()).unwrap();
        let cell = target(&session);
        let stamp = session.table_edit_stamp().unwrap();
        let revision = session.revision();
        for operation in [TableEditOperation::InsertRow, TableEditOperation::InsertColumn, TableEditOperation::Rules(true)] {
            assert!(session.apply_table_edit(&stamp, &cell, operation).is_err());
            assert_eq!(session.revision(), revision);
            assert!(!session.active_document().unwrap().dirty);
        }
        assert_eq!(session.active_document().unwrap().text, source);
        assert_eq!(fs::read_to_string(main).unwrap(), source);
        assert!(session.last_transaction.is_none());
    }

    const FIGURE: &str = "\\begin{figure}\n  \\includegraphics{missing.png}\n  \\caption{Old}\n  \\label{fig:one}\n\\end{figure}\n";

    fn caption_fixture() -> (tempfile::TempDir, tempfile::TempDir, Session, String) {
        let root = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let source = format!("Tiếng Việt\n{FIGURE}{FIGURE}");
        fs::write(root.path().join("main.tex"), &source).unwrap();
        fs::write(root.path().join("other.tex"), &source).unwrap();
        let mut session = Session::with_recovery(private.path().join("recovery"));
        session.open_project_with_main(root.path(), Some(&root.path().join("main.tex"))).unwrap();
        (root, private, session, source)
    }

    #[test]
    fn caption_shared_stamp_single_use_kind_sealed_undo_and_noop() {
        let (root, _private, mut session, source) = caption_fixture();
        let scopes = visual_caption_scopes(&source);
        assert_eq!(scopes.len(), 2);
        let revision = session.revision();
        let cancelled = session.caption_edit_stamp(&scopes[1]).unwrap();
        session.cancel_caption_edit();
        assert!(session.apply_caption_edit(&cancelled, "cancelled").is_err());
        let previous = session.caption_edit_stamp(&scopes[0]).unwrap();
        let current = session.caption_edit_stamp(&scopes[1]).unwrap();
        // Replaying a retired grant cannot consume the more recent grant.
        assert!(session.apply_caption_edit(&previous, "wrong").is_err());
        assert!(session.apply_caption_edit(&current, "Old").unwrap().is_none());
        assert!(session.apply_caption_edit(&current, "replay").is_err());
        assert_eq!(session.revision(), revision);
        assert!(!session.active_document().unwrap().dirty && session.last_transaction.is_none());

        let stamp = session.caption_edit_stamp(&scopes[1]).unwrap();
        let receipt = session.apply_caption_edit(&stamp, "Mới 3% & nhóm B").unwrap().unwrap();
        let changed = format!("Tiếng Việt\n{FIGURE}{}", FIGURE.replace("Old", "Mới 3\\% \\& nhóm B"));
        assert_eq!(session.active_document().unwrap().text, changed);
        assert_eq!(receipt.before_scope(), &scopes[1]);
        assert_eq!(session.revision(), revision + 1);
        assert!(session.active_document().unwrap().dirty && session.needs_recovery_checkpoint());
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), source);
        assert!(!root.path().join("missing.png").exists());
        assert!(session.undo_last_transaction().unwrap_err().to_string().contains("Undo caption edit"));
        assert!(session.execute("edit.undo_transaction", &json!({})).unwrap_err().to_string().contains("Undo caption edit"));
        assert!(session.apply_caption_edit(&stamp, "replay").is_err());
        assert!(session.can_undo_caption_edit(&receipt));
        let wrong = session.caption_edit_stamp(&scopes[0]).unwrap();
        assert!(session.undo_caption_edit(&wrong, &receipt).is_err());
        let view = session.caption_edit_stamp(receipt.after_scope()).unwrap();
        session.undo_caption_edit(&view, &receipt).unwrap();
        assert!(session.undo_caption_edit(&view, &receipt).is_err());
        assert_eq!(session.active_document().unwrap().text, source);
        assert!(!session.active_document().unwrap().dirty && session.last_structured_transaction.is_none());
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), source);
    }

    #[test]
    fn caption_shared_stamp_stale_disk_activation_save_and_later_transaction() {
        for scenario in ["switch", "disk", "save", "later"] {
            let (root, _private, mut session, source) = caption_fixture();
            let main = root.path().join("main.tex");
            let scope = visual_caption_scopes(&source).remove(0);
            let stamp = session.caption_edit_stamp(&scope).unwrap();
            if scenario == "switch" {
                session.open_file(root.path().join("other.tex")).unwrap();
                session.open_file(&main).unwrap();
                assert!(session.apply_caption_edit(&stamp, "Wrong").is_err());
                assert_eq!(session.active_document().unwrap().text, source);
                continue;
            }
            if scenario == "disk" {
                fs::rename(&main, root.path().join("original.keep")).unwrap();
                fs::write(&main, &source).unwrap();
                assert!(session.apply_caption_edit(&stamp, "Wrong").is_err());
                assert_eq!(session.active_document().unwrap().text, source);
                assert_eq!(fs::read_to_string(main).unwrap(), source);
                continue;
            }
            let receipt = session.apply_caption_edit(&stamp, "changed").unwrap().unwrap();
            let changed = session.active_document().unwrap().text.clone();
            if scenario == "save" {
                session.save_active().unwrap();
                let stale = session.caption_edit_stamp(receipt.after_scope()).unwrap();
                assert!(session.undo_caption_edit(&stale, &receipt).is_err());
                assert!(session.undo_last_transaction().is_err());
                assert!(!session.active_document().unwrap().dirty);
                assert_eq!(fs::read_to_string(main).unwrap(), changed);
            } else {
                let path = session.active_document().unwrap().path.clone();
                session.apply_transaction(vec![BufferEdit { path, before: changed.clone(), after: format!("{changed}later") }]).unwrap();
                assert!(!session.can_undo_caption_edit(&receipt));
                session.undo_last_transaction().unwrap();
                assert_eq!(session.active_document().unwrap().text, changed);
                assert_eq!(fs::read_to_string(main).unwrap(), source);
            }
        }
    }

    #[test]
    fn caption_checked_undo_preserves_existing_dirty_buffer_and_recovery() {
        let (root, _private, mut session, source) = caption_fixture();
        let before = format!("unsaved prefix\n{source}");
        let path = session.active_document().unwrap().path.clone();
        session.apply_transaction(vec![BufferEdit { path, before: source.clone(), after: before.clone() }]).unwrap();
        let scope = visual_caption_scopes(&before).remove(0);
        let stamp = session.caption_edit_stamp(&scope).unwrap();
        let receipt = session.apply_caption_edit(&stamp, "Changed").unwrap().unwrap();
        let view = session.caption_edit_stamp(receipt.after_scope()).unwrap();
        session.undo_caption_edit(&view, &receipt).unwrap();
        assert_eq!(session.active_document().unwrap().text, before);
        assert!(session.active_document().unwrap().dirty && session.needs_recovery_checkpoint());
        session.checkpoint_recovery().unwrap();
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), source);
    }
}
