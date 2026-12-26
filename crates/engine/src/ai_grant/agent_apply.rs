//! Checked A5 result, selected-row provenance and one exact in-memory transaction.
//! This module uses only the already-approved request and its selected source pins.
use super::*;
use std::io::{Seek, SeekFrom};
use std::ops::Range;

fn proposal_stale() -> EngineError {
    EngineError::Io("The AI proposal changed or is unavailable. Preview it again.".into())
}

fn dependency() -> EngineError {
    EngineError::Io("The selected AI changes depend on omitted or ambiguous changes. Preview the proposal again.".into())
}

fn undo_stale() -> EngineError {
    EngineError::Io("The AI changes can no longer be undone.".into())
}

fn token() -> Result<String> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| proposal_stale())?;
    Ok(random.iter().map(|byte| format!("{byte:02x}")).collect())
}

// Every source byte is either from the original selected snapshot or a
// particular inserted proposal row. No two surviving bytes have the same
// origin. A later edit can therefore never be retargeted by matching text
// after an earlier, depended-on row has been omitted.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Original,
    Insert(usize),
}

#[derive(Clone, PartialEq, Eq)]
struct OriginSpan {
    origin: Origin,
    range: Range<usize>,
}

struct Working {
    text: String,
    spans: Vec<OriginSpan>,
}

fn push_span(spans: &mut Vec<OriginSpan>, span: OriginSpan) {
    if span.range.is_empty() {
        return;
    }
    if let Some(last) = spans.last_mut()
        && last.origin == span.origin
        && last.range.end == span.range.start
    {
        last.range.end = span.range.end;
    } else {
        spans.push(span);
    }
}

// Unlike str::matches, count overlapping matches as ambiguity, too.
fn unique_range(text: &str, old: &str) -> Result<Range<usize>> {
    if old.is_empty() {
        return Err(dependency());
    }
    let start = text.find(old).ok_or_else(dependency)?;
    let next = start.checked_add(text[start..].chars().next().ok_or_else(dependency)?.len_utf8()).ok_or_else(dependency)?;
    if text.get(next..).is_none_or(|tail| tail.contains(old)) {
        return Err(dependency());
    }
    Ok(start..start.checked_add(old.len()).ok_or_else(dependency)?)
}

impl Working {
    fn new(text: &str) -> Self {
        let spans = if text.is_empty() { Vec::new() } else { vec![OriginSpan { origin: Origin::Original, range: 0..text.len() }] };
        Self { text: text.to_owned(), spans }
    }

    fn covering(&self, range: Range<usize>) -> Result<Vec<OriginSpan>> {
        if range.start > range.end || self.text.get(range.clone()).is_none() {
            return Err(dependency());
        }
        let mut offset = 0usize;
        let mut covered = Vec::new();
        for span in &self.spans {
            let end = offset.checked_add(span.range.len()).ok_or_else(dependency)?;
            let from = range.start.max(offset);
            let to = range.end.min(end);
            if from < to {
                let start = span.range.start.checked_add(from - offset).ok_or_else(dependency)?;
                let finish = span.range.start.checked_add(to - offset).ok_or_else(dependency)?;
                push_span(&mut covered, OriginSpan { origin: span.origin, range: start..finish });
            }
            offset = end;
        }
        if offset != self.text.len() || covered.iter().map(|span| span.range.len()).sum::<usize>() != range.len() {
            return Err(dependency());
        }
        Ok(covered)
    }

    fn locate(&self, target: &[OriginSpan]) -> Result<Range<usize>> {
        let first = target.first().ok_or_else(dependency)?;
        let mut offset = 0usize;
        for span in &self.spans {
            if first.origin == span.origin && span.range.contains(&first.range.start) {
                let start = offset.checked_add(first.range.start - span.range.start).ok_or_else(dependency)?;
                let length = target.iter().try_fold(0usize, |length, span| length.checked_add(span.range.len())).ok_or_else(dependency)?;
                let end = start.checked_add(length).ok_or_else(dependency)?;
                let range = start..end;
                if self.covering(range.clone())? != target {
                    return Err(dependency());
                }
                return Ok(range);
            }
            offset = offset.checked_add(span.range.len()).ok_or_else(dependency)?;
        }
        Err(dependency())
    }

    fn replace(&mut self, range: Range<usize>, row: usize, replacement: &str) -> Result<()> {
        let old = self.text.get(range.clone()).ok_or_else(dependency)?;
        search::size_check(&self.text, old, replacement, 1)?;
        let mut next = self.covering(0..range.start)?;
        push_span(&mut next, OriginSpan { origin: Origin::Insert(row), range: 0..replacement.len() });
        for span in self.covering(range.end..self.text.len())? {
            push_span(&mut next, span);
        }
        if next.len() > ai::AGENT_MAX_EDITS * 2 + 1 {
            return Err(dependency());
        }
        self.text.replace_range(range, replacement);
        self.spans = next;
        Ok(())
    }
}

struct Row {
    source: usize,
    edit: ai::AgentEdit,
    target: Vec<OriginSpan>,
}

pub(crate) struct AgentProposal {
    token: String,
    scope: Arc<RequestScope>,
    sources: Vec<ai::AgentFile>,
    rows: Vec<Row>,
}

struct PlannedFile {
    source: usize,
    after: String,
    count: usize,
}

impl AgentProposal {
    fn validate(scope: Arc<RequestScope>, sources: Vec<ai::AgentFile>, edits: Vec<ai::AgentEdit>) -> Result<Self> {
        let mut files: Vec<_> = sources.iter().map(|source| Working::new(&source.text)).collect();
        let mut rows = Vec::with_capacity(edits.len());
        for (id, edit) in edits.into_iter().enumerate() {
            let source = sources
                .iter()
                .position(|file| file.relative == edit.file)
                .ok_or_else(|| EngineError::Io(format!("the AI suggested an edit for a file that was not selected: {}", edit.file)))?;
            let file = files.get_mut(source).ok_or_else(proposal_stale)?;
            let range = unique_range(&file.text, &edit.old)?;
            let target = file.covering(range.clone())?;
            file.replace(range, id, &edit.new)?;
            rows.push(Row { source, edit, target });
        }
        Ok(Self { token: token()?, scope, sources, rows })
    }

    fn display_rows(&self) -> Vec<Value> {
        self.rows
            .iter()
            .enumerate()
            .map(|(id, row)| {
                json!({
                    "id": id, "file": row.edit.file, "old": row.edit.old, "new": row.edit.new,
                    "reason": row.edit.reason, "diff": diffy::create_patch(&row.edit.old, &row.edit.new).to_string(),
                })
            })
            .collect()
    }

    fn plan(&self, ids: &[usize]) -> Result<Vec<PlannedFile>> {
        let mut working: Vec<_> = self.sources.iter().map(|source| Working::new(&source.text)).collect();
        let mut counts = vec![0; self.sources.len()];
        for &id in ids {
            let row = self.rows.get(id).ok_or_else(proposal_stale)?;
            let file = working.get_mut(row.source).ok_or_else(proposal_stale)?;
            let range = file.locate(&row.target)?;
            if file.text.get(range.clone()) != Some(row.edit.old.as_str()) || unique_range(&file.text, &row.edit.old)? != range {
                return Err(dependency());
            }
            file.replace(range, id, &row.edit.new)?;
            counts[row.source] += 1;
        }
        Ok(working
            .into_iter()
            .enumerate()
            .filter_map(|(source, file)| {
                (file.text != self.sources[source].text).then_some(PlannedFile { source, after: file.text, count: counts[source] })
            })
            .collect())
    }
}

struct UndoFile {
    source: usize,
    original: String,
    dirty: bool,
    was_open: bool,
}

pub(crate) struct AgentUndo {
    token: String,
    scope: Arc<RequestScope>,
    epoch: Arc<()>,
    revision: u64,
    active: Option<usize>,
    open_order: Vec<PathBuf>,
    files: Vec<UndoFile>,
}

impl Session {
    pub(crate) fn finish_agent_proposal(&mut self, scope: Arc<RequestScope>, sources: Vec<ai::AgentFile>, text: &str) -> Result<Value> {
        let plan = ai::parse_agent_plan(text).map_err(EngineError::Io)?;
        if plan.edits.is_empty() {
            return Ok(json!({"running":false,"summary":plan.summary,"edits":[]}));
        }
        let proposal = AgentProposal::validate(scope, sources, plan.edits)?;
        let result = json!({"running":false,"summary":plan.summary,"proposal":proposal.token,"edits":proposal.display_rows()});
        self.agent_proposal = Some(proposal);
        Ok(result)
    }

    fn agent_edit_available(&self) -> bool {
        !self.has_pending_local_reference()
            && self.reference_cleanup_unverified.is_none()
            && self.last_review_receipt.is_none()
            && !self.has_build_worker()
    }

    fn verify_agent_named(&self, receipt: &SourceReceipt) -> Result<()> {
        let project = self.project.as_ref().ok_or_else(proposal_stale)?;
        if review_source::indexed_path(project, &receipt.relative).map_err(|_| proposal_stale())? != receipt.path
            || self.has_pending_draft(&receipt.path)
            || Stamp::checked(&receipt.file)? != receipt.stamp
        {
            return Err(proposal_stale());
        }
        let root = history_io::Directory::open(project.root()).map_err(|_| proposal_stale())?;
        let pin = self.review_root_pin.as_ref().ok_or_else(proposal_stale)?;
        root.verify_file_identity(pin).map_err(|_| proposal_stale())?;
        let relative = receipt.path.strip_prefix(project.root()).map_err(|_| proposal_stale())?;
        let parent = root.subdirectory(relative.parent().ok_or_else(proposal_stale)?).map_err(|_| proposal_stale())?;
        parent.verify_regular_handle(relative.file_name().ok_or_else(proposal_stale)?, &receipt.file).map_err(|_| proposal_stale())?;
        root.verify_file_identity(pin).map_err(|_| proposal_stale())?;
        if Stamp::checked(&receipt.file)? != receipt.stamp {
            return Err(proposal_stale());
        }
        Ok(())
    }

    // Read the already-open, verified regular handle, never a reopened path.
    // A dirty source must still agree with its saved original before adding
    // or undoing a checked AI edit, not just have the expected in-memory text.
    fn verify_agent_original(&self, receipt: &SourceReceipt, original: &str) -> Result<()> {
        self.verify_agent_named(receipt)?;
        if receipt.stamp.len > SOURCE_MAX || receipt.stamp.len != original.len() as u64 {
            return Err(proposal_stale());
        }
        let mut file = &receipt.file;
        file.seek(SeekFrom::Start(0)).map_err(|_| proposal_stale())?;
        let mut bytes = Vec::new();
        file.take(receipt.stamp.len + 1).read_to_end(&mut bytes).map_err(|_| proposal_stale())?;
        if bytes != original.as_bytes() {
            return Err(proposal_stale());
        }
        self.verify_agent_named(receipt)
    }

    fn same_agent_pin(before: &SourceReceipt, now: &SourceReceipt) -> Result<()> {
        if before.relative != now.relative
            || before.path != now.path
            || before.stamp != now.stamp
            || !history_io::same_regular_handle(&before.file, &now.file).unwrap_or(false)
        {
            return Err(proposal_stale());
        }
        Ok(())
    }

    pub(crate) fn apply_checked_agent(&mut self, params: &Value) -> Result<Value> {
        let supplied = params.get("proposal").and_then(Value::as_str).ok_or_else(proposal_stale)?;
        if self.agent_proposal.as_ref().is_none_or(|proposal| proposal.token != supplied) {
            return Err(proposal_stale());
        }
        // Only the matching receipt is consumed, before validating the
        // selection. An old or forged token cannot retire a newer result.
        let proposal = self.agent_proposal.take().ok_or_else(proposal_stale)?;
        if params.as_object().is_none_or(|object| object.len() != 2 || !object.contains_key("ids"))
            || !self.agent_edit_available()
            || !self.ai_scope_matches(&proposal.scope)
        {
            return Err(proposal_stale());
        }
        let _root_guard = self.review_project_guard().map_err(|_| proposal_stale())?;
        let selected = params.get("ids").and_then(Value::as_array).ok_or_else(proposal_stale)?;
        if selected.is_empty() || selected.len() > proposal.rows.len() {
            return Err(proposal_stale());
        }
        let mut ids = Vec::with_capacity(selected.len());
        for value in selected {
            let id = value.as_u64().and_then(|value| usize::try_from(value).ok()).ok_or_else(proposal_stale)?;
            if id >= proposal.rows.len() || ids.last().is_some_and(|previous| *previous >= id) {
                return Err(proposal_stale());
            }
            ids.push(id);
        }
        let planned = proposal.plan(&ids)?;
        if proposal.scope.sources.len() != proposal.sources.len() {
            return Err(proposal_stale());
        }
        // Read and revalidate every selected source, not just the checked
        // rows. Alias identities cannot serve two independent file plans.
        let mut current: Vec<SourceReceipt> = Vec::with_capacity(proposal.sources.len());
        for (expected, source) in proposal.scope.sources.iter().zip(&proposal.sources) {
            let (receipt, text) = self.capture_ai_source(&expected.relative, expected.limit)?;
            Self::same_agent_pin(expected, &receipt)?;
            if receipt.relative != source.relative || receipt.open != expected.open || receipt.digest != expected.digest || text != source.text {
                return Err(proposal_stale());
            }
            for previous in &current {
                if history_io::same_regular_handle(&previous.file, &receipt.file).map_err(|_| proposal_stale())? {
                    return Err(proposal_stale());
                }
            }
            current.push(receipt);
        }
        let mut opened = Vec::new();
        let mut edits = Vec::new();
        let mut files = Vec::new();
        let mut relatives = Vec::new();
        let mut paths = Vec::new();
        let mut count = 0usize;
        for change in planned {
            let receipt = current.get(change.source).ok_or_else(proposal_stale)?;
            let source = proposal.sources.get(change.source).ok_or_else(proposal_stale)?;
            let existing = self.documents.iter().find(|doc| doc.path == receipt.path);
            let (old_dirty, original) = if let Some(doc) = existing {
                self.verify_agent_original(receipt, &doc.original)?;
                (doc.dirty, doc.original.clone())
            } else {
                // The checked clean capture above yielded the exact saved
                // bytes; stage the tab, but do not add it until all plans pass.
                opened.push(Document {
                    path: receipt.path.clone(),
                    relative: source.relative.clone(),
                    original: source.text.clone(),
                    text: source.text.clone(),
                    dirty: false,
                });
                (false, source.text.clone())
            };
            files.push(UndoFile { source: change.source, original, dirty: old_dirty, was_open: existing.is_some() });
            edits.push(BufferEdit { path: receipt.path.clone(), before: source.text.clone(), after: change.after });
            relatives.push(source.relative.clone());
            paths.push(receipt.path.clone());
            count += change.count;
        }
        for receipt in &current {
            self.verify_agent_named(receipt)?;
        }
        if edits.is_empty() {
            // A valid selection whose net change is zero spends its proposal,
            // not a previous transaction, and does not open any tabs.
            return Ok(json!({"applied":0,"files":[],"paths":[]}));
        }
        let undo_token = token()?;
        let open_order: Vec<_> = self.documents.iter().chain(&opened).map(|doc| doc.path.clone()).collect();
        // All source/selection/token/precondition work is complete. The
        // shared postvalidation transaction commit is in memory and infallible.
        self.ai_scope_changed();
        if !opened.is_empty() {
            self.structured_epoch = Arc::new(());
        }
        self.documents.extend(opened);
        self.commit_validated_transaction(edits, false);
        self.last_structured_transaction = Some(StructuredTransactionKind::CheckedAgent(self.revision));
        self.agent_undo = Some(AgentUndo {
            token: undo_token.clone(),
            scope: proposal.scope,
            epoch: self.structured_epoch.clone(),
            revision: self.revision,
            active: self.active,
            open_order,
            files,
        });
        Ok(
            json!({"applied":count,"files":relatives,"paths":paths.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>(),"undo":undo_token}),
        )
    }

    pub(crate) fn undo_checked_agent(&mut self, supplied: &str) -> Result<Value> {
        if self.agent_undo.as_ref().is_none_or(|undo| undo.token != supplied) {
            return Err(undo_stale());
        }
        let undo = self.agent_undo.take().ok_or_else(undo_stale)?;
        if !self.agent_edit_available()
            || self.revision != undo.revision
            || self.active != undo.active
            || !Arc::ptr_eq(&self.structured_epoch, &undo.epoch)
            || self.last_structured_transaction != Some(StructuredTransactionKind::CheckedAgent(undo.revision))
            || self.documents.iter().map(|doc| &doc.path).ne(undo.open_order.iter())
            || self.project.as_ref().is_none_or(|project| project.root() != undo.scope.root || project.main() != undo.scope.main)
        {
            return Err(undo_stale());
        }
        let _root_guard = self.review_project_guard().map_err(|_| undo_stale())?;
        let transaction = self
            .last_transaction
            .as_ref()
            .filter(|transaction| transaction.revision == undo.revision && transaction.edits.len() == undo.files.len())
            .ok_or_else(undo_stale)?;
        let mut verified = Vec::new();
        let mut paths = Vec::new();
        let mut closed = Vec::new();
        let mut restore_dirty = Vec::new();
        for (file, edit) in undo.files.iter().zip(&transaction.edits) {
            let expected = undo.scope.sources.get(file.source).ok_or_else(undo_stale)?;
            let doc = self.documents.iter().find(|doc| doc.path == edit.path).ok_or_else(undo_stale)?;
            if edit.path != expected.path || doc.text != edit.after || !doc.dirty || doc.original != file.original {
                return Err(undo_stale());
            }
            let (current, text) = self.capture_ai_source(&expected.relative, SOURCE_MAX)?;
            Self::same_agent_pin(expected, &current)?;
            if !current.open || text != edit.after {
                return Err(undo_stale());
            }
            self.verify_agent_original(&current, &file.original)?;
            paths.push(edit.path.clone());
            restore_dirty.push((edit.path.clone(), file.dirty));
            if !file.was_open {
                closed.push(edit.path.clone());
            }
            verified.push(current);
        }
        for receipt in &verified {
            self.verify_agent_named(receipt)?;
        }
        // Existing generic inner routine validates all buffers before mutation;
        // its exact preconditions were checked above. Never refresh unrelated
        // source indexes and never dispatch a generic Undo from the UI.
        let restored = self.undo_last_transaction_inner(false)?;
        for (path, dirty) in restore_dirty {
            if let Some(doc) = self.documents.iter_mut().find(|doc| doc.path == path) {
                doc.dirty = dirty;
            }
        }
        self.ai_scope_changed();
        if !closed.is_empty() {
            self.documents.retain(|doc| !closed.contains(&doc.path));
            self.structured_epoch = Arc::new(());
        }
        Ok(
            json!({"restored":restored,"paths":paths.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>(),"closed":closed.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>()}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(main: &str, other: &str) -> (tempfile::TempDir, Session) {
        let tmp = tempfile::tempdir().unwrap_or_else(|error| panic!("fixture: {error}"));
        fs::write(tmp.path().join("main.tex"), main).unwrap_or_else(|error| panic!("main fixture: {error}"));
        fs::write(tmp.path().join("other.tex"), other).unwrap_or_else(|error| panic!("other fixture: {error}"));
        let mut session = Session::new();
        session.open_project(tmp.path()).unwrap_or_else(|error| panic!("fixture project: {error}"));
        session.ai_fake = Some(FakeTransport {
            env: Some(("ANTHROPIC_API_KEY", "synthetic-key".into())),
            stored: Ok(None),
            sent: Arc::new(Mutex::new(Vec::new())),
            answer: String::new(),
            keychain_reads: std::cell::Cell::new(0),
            capture_attempts: std::cell::Cell::new(0),
        });
        (tmp, session)
    }

    fn reply(s: &mut Session, files: &[&str], edits: Value) -> Value {
        s.ai_fake.as_mut().unwrap_or_else(|| panic!("missing fake")).answer = json!({"summary":"Synthetic plan","edits":edits}).to_string();
        let preview = s.execute("ai.agent.preview", &json!({"prompt":"Check","files":files})).unwrap_or_else(|error| panic!("preview: {error}"));
        s.execute("ai.agent.run", &json!({"prompt":"Check","files":files,"grant":preview["grant"]}))
            .unwrap_or_else(|error| panic!("fake Send: {error}"));
        s.execute("ai.agent.poll", &json!({})).unwrap_or_else(|error| panic!("fake result: {error}"))
    }

    fn apply(s: &mut Session, p: &Value, ids: &[usize]) -> Result<Value> {
        s.execute("ai.agent.apply", &json!({"proposal":p["proposal"],"ids":ids}))
    }

    fn undo(s: &mut Session, a: &Value) -> Result<Value> {
        s.execute("edit.undo_transaction", &json!({"agentReceipt":a["undo"]}))
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Observation {
        revision: u64,
        active: Option<usize>,
        docs: Vec<(PathBuf, String, String, bool)>,
        transaction: Option<u64>,
        recovery_dirty: bool,
    }

    fn observed(s: &Session) -> Observation {
        Observation {
            revision: s.revision,
            active: s.active,
            docs: s.documents.iter().map(|doc| (doc.path.clone(), doc.text.clone(), doc.original.clone(), doc.dirty)).collect(),
            transaction: s.last_transaction.as_ref().map(|transaction| transaction.revision),
            recovery_dirty: s.recovery_dirty,
        }
    }

    #[test]
    fn a5_exact_checked_apply_and_undo_restore_dirty_order_and_unopened() {
        let (tmp, mut s) = fixture("Alpha saved.\n", "Beta old.\n");
        s.active_document_mut().unwrap().text = "Alpha dirty.\n".into();
        s.mark_dirty(0);
        let before = observed(&s);
        let result = reply(
            &mut s,
            &["main.tex", "other.tex"],
            json!([
                {"file":"main.tex","old":"Alpha dirty","new":"Alpha changed","reason":"first"},
                {"file":"other.tex","old":"Beta old","new":"Beta changed","reason":"second"}
            ]),
        );
        assert!(result["proposal"].is_string());
        assert_eq!(result["edits"][0]["id"], 0);
        assert_eq!(result["edits"][1]["id"], 1);
        let captures = s.ai_fake.as_ref().unwrap().capture_attempts.get();
        let result_applied = apply(&mut s, &result, &[0, 1]).unwrap();
        assert_eq!(s.ai_fake.as_ref().unwrap().capture_attempts.get(), captures + 2);
        assert_eq!(result_applied["applied"], 2);
        assert_eq!(s.revision, before.revision + 1);
        assert_eq!(s.active, before.active);
        assert_eq!(s.documents.len(), 2);
        assert_eq!(s.documents[0].text, "Alpha changed.\n");
        assert_eq!(s.documents[1].text, "Beta changed.\n");
        assert!(s.documents.iter().all(|doc| doc.dirty));
        assert_eq!(fs::read_to_string(tmp.path().join("main.tex")).unwrap(), "Alpha saved.\n");
        assert_eq!(fs::read_to_string(tmp.path().join("other.tex")).unwrap(), "Beta old.\n");
        assert!(apply(&mut s, &result, &[0, 1]).is_err());
        assert!(s.undo_last_transaction().is_err());
        assert!(s.execute("edit.undo_transaction", &json!({})).is_err());
        assert_eq!(undo(&mut s, &result_applied).unwrap()["restored"], 2);
        assert_eq!(observed(&s).docs, before.docs);
        assert_eq!(s.active, before.active);
        assert_eq!(s.revision, before.revision + 2);
        assert!(undo(&mut s, &result_applied).is_err());
        assert_eq!(fs::read_to_string(tmp.path().join("other.tex")).unwrap(), "Beta old.\n");
        assert_eq!(s.ai_fake.as_ref().unwrap().sent.lock().unwrap().len(), 1);
        assert_eq!(s.ai_fake.as_ref().unwrap().keychain_reads.get(), 0);
    }

    #[test]
    fn a5_subset_exact_origin_no_retarget_and_independent_unicode() {
        let (_tmp, mut s) = fixture("A X\r\n独立\r\n", "Other source.\n");
        let rows = json!([
            {"file":"main.tex","old":"A X","new":"X Y"},
            {"file":"main.tex","old":"X","new":"Z"},
            {"file":"main.tex","old":"独立","new":"độc lập"}
        ]);
        let result = reply(&mut s, &["main.tex"], rows.clone());
        let before = observed(&s);
        assert!(apply(&mut s, &result, &[1]).is_err(), "must not change the original X after omitting row 0");
        assert_eq!(observed(&s), before);
        assert!(apply(&mut s, &result, &[0, 1]).is_err(), "matching failed attempt is spent");
        let result = reply(&mut s, &["main.tex"], rows.clone());
        let changed = apply(&mut s, &result, &[2]).unwrap();
        assert_eq!(s.documents[0].text, "A X\r\nđộc lập\r\n");
        undo(&mut s, &changed).unwrap();
        let result = reply(&mut s, &["main.tex"], rows);
        apply(&mut s, &result, &[0, 1, 2]).unwrap();
        assert_eq!(s.documents[0].text, "Z Y\r\nđộc lập\r\n");
    }

    #[test]
    fn a5_overlap_and_deleted_boundary_provenance_refuse_ambiguity() {
        let (_tmp, mut s) = fixture("aaa", "aXb");
        let result = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"aa","new":"b"}]));
        assert!(result["error"].is_string());
        assert!(result.get("proposal").is_none());
        let result = reply(
            &mut s,
            &["other.tex"],
            json!([
                {"file":"other.tex","old":"X","new":""},
                {"file":"other.tex","old":"ab","new":"c"}
            ]),
        );
        let before = observed(&s);
        assert!(apply(&mut s, &result, &[1]).is_err());
        assert_eq!(observed(&s), before);
    }

    #[test]
    fn a5_old_or_forged_tokens_do_not_spend_newer_and_ids_are_canonical() {
        let (_tmp, mut s) = fixture("One Two", "Other source.\n");
        let rows = json!([{"file":"main.tex","old":"One","new":"First"},{"file":"main.tex","old":"Two","new":"Second"}]);
        let old = reply(&mut s, &["main.tex"], rows.clone());
        let mut current = reply(&mut s, &["main.tex"], rows.clone());
        assert!(apply(&mut s, &old, &[0]).is_err());
        let before = observed(&s);
        assert!(s.execute("ai.agent.apply", &json!({"edits":[{"file":"main.tex","old":"One","new":"arbitrary"}]})).is_err());
        assert_eq!(observed(&s), before);
        let a = apply(&mut s, &current, &[1]).unwrap();
        assert_eq!(s.documents[0].text, "One Second");
        undo(&mut s, &a).unwrap();
        for ids in [json!([]), json!([0, 0]), json!([1, 0]), json!([2]), json!(["0"])] {
            current = reply(&mut s, &["main.tex"], rows.clone());
            let before = observed(&s);
            assert!(s.execute("ai.agent.apply", &json!({"proposal":current["proposal"],"ids":ids})).is_err());
            assert_eq!(observed(&s), before);
            assert!(apply(&mut s, &current, &[0]).is_err());
        }
        let current = reply(&mut s, &["main.tex"], rows);
        assert!(
            s.execute("ai.agent.apply", &json!({"proposal":current["proposal"],"ids":[0],"edits":[{"file":"main.tex","old":"One","new":"forged"}]}))
                .is_err()
        );
        assert!(apply(&mut s, &current, &[0]).is_err());
        assert_eq!(s.documents[0].text, "One Two");
    }

    #[test]
    fn a5_net_zero_does_not_open_tab_or_spend_prior_undo_transaction() {
        let (_tmp, mut s) = fixture("One", "A");
        let first = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"One","new":"First"}]));
        let applied = apply(&mut s, &first, &[0]).unwrap();
        let no_op = reply(
            &mut s,
            &["other.tex"],
            json!([
                {"file":"other.tex","old":"A","new":"B"},
                {"file":"other.tex","old":"B","new":"A"}
            ]),
        );
        let before = observed(&s);
        let result = apply(&mut s, &no_op, &[0, 1]).unwrap();
        assert_eq!(result["applied"], 0);
        assert!(result.get("undo").is_none());
        assert_eq!(observed(&s), before);
        assert_eq!(s.documents.len(), 1);
        assert!(undo(&mut s, &applied).is_ok());
        assert_eq!(s.documents[0].text, "One");
        assert!(!s.documents[0].dirty);
    }

    #[test]
    fn a5_dirty_disk_conflict_and_selected_context_change_are_atomic() {
        let (tmp, mut s) = fixture("Saved", "Other");
        s.active_document_mut().unwrap().text = "Dirty".into();
        s.mark_dirty(0);
        // The FP6 preview may show a selected unsaved buffer, but Apply
        // additionally refuses an existing conflicting saved original.
        fs::write(tmp.path().join("main.tex"), "External").unwrap();
        let result = reply(
            &mut s,
            &["other.tex", "main.tex"],
            json!([
                {"file":"other.tex","old":"Other","new":"Changed"},
                {"file":"main.tex","old":"Dirty","new":"New"}
            ]),
        );
        let before = observed(&s);
        assert!(apply(&mut s, &result, &[0, 1]).is_err());
        assert_eq!(observed(&s), before);
        assert_eq!(s.documents.len(), 1);
        assert_eq!(fs::read_to_string(tmp.path().join("main.tex")).unwrap(), "External");
        fs::write(tmp.path().join("main.tex"), "Saved").unwrap();
        let result = reply(&mut s, &["main.tex", "other.tex"], json!([{"file":"main.tex","old":"Dirty","new":"New"}]));
        fs::write(tmp.path().join("other.tex"), "Changed externally").unwrap();
        let before = observed(&s);
        assert!(apply(&mut s, &result, &[0]).is_err(), "unchosen selected context is still part of the proposal");
        assert_eq!(observed(&s), before);
    }

    #[cfg(unix)]
    #[test]
    fn a5_same_bytes_inode_replacement_and_selected_alias_are_refused() {
        let (tmp, mut s) = fixture("One", "Other");
        let result = reply(&mut s, &["other.tex"], json!([{"file":"other.tex","old":"Other","new":"Changed"}]));
        fs::rename(tmp.path().join("other.tex"), tmp.path().join("previous.tex")).unwrap();
        fs::write(tmp.path().join("other.tex"), "Other").unwrap();
        let before = observed(&s);
        assert!(apply(&mut s, &result, &[0]).is_err());
        assert_eq!(observed(&s), before);
        fs::remove_file(tmp.path().join("other.tex")).unwrap();
        fs::hard_link(tmp.path().join("main.tex"), tmp.path().join("other.tex")).unwrap();
        let result = reply(&mut s, &["main.tex", "other.tex"], json!([{"file":"other.tex","old":"One","new":"Changed"}]));
        assert!(result["proposal"].is_string());
        let before = observed(&s);
        assert!(apply(&mut s, &result, &[0]).is_err());
        assert_eq!(observed(&s), before);
    }

    #[test]
    fn a5_context_aba_and_stale_undo_never_touch_other_transaction() {
        let (tmp, mut s) = fixture("One", "Other");
        let result = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"One","new":"First"}]));
        s.open_file(tmp.path().join("other.tex")).unwrap();
        s.set_active(0);
        let before = observed(&s);
        assert!(apply(&mut s, &result, &[0]).is_err());
        assert_eq!(observed(&s), before);
        let result = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"One","new":"First"}]));
        let first = apply(&mut s, &result, &[0]).unwrap();
        let result = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"First","new":"Second"}]));
        let second = apply(&mut s, &result, &[0]).unwrap();
        let before = observed(&s);
        assert!(undo(&mut s, &first).is_err());
        assert_eq!(observed(&s), before);
        undo(&mut s, &second).unwrap();
        assert_eq!(s.documents[0].text, "First");
        let result = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"First","new":"Third"}]));
        let applied = apply(&mut s, &result, &[0]).unwrap();
        let path = s.documents[0].path.clone();
        s.apply_transaction(vec![BufferEdit { path, before: "Third".into(), after: "Ordinary".into() }]).unwrap();
        let before = observed(&s);
        assert!(undo(&mut s, &applied).is_err());
        assert_eq!(observed(&s), before);
        s.undo_last_transaction().unwrap();
        assert_eq!(s.documents[0].text, "Third");
    }

    #[test]
    fn a5_explicit_save_and_external_replacement_retire_undo() {
        let (tmp, mut s) = fixture("One", "Other");
        let result = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"One","new":"First"}]));
        let applied = apply(&mut s, &result, &[0]).unwrap();
        s.save_active().unwrap();
        let before = observed(&s);
        assert!(undo(&mut s, &applied).is_err());
        assert!(s.undo_last_transaction().is_err());
        assert_eq!(observed(&s), before);
        assert_eq!(fs::read_to_string(tmp.path().join("main.tex")).unwrap(), "First");
        let result = reply(&mut s, &["main.tex"], json!([{"file":"main.tex","old":"First","new":"Second"}]));
        let applied = apply(&mut s, &result, &[0]).unwrap();
        fs::rename(tmp.path().join("main.tex"), tmp.path().join("before.tex")).unwrap();
        fs::write(tmp.path().join("main.tex"), "First").unwrap();
        let before = observed(&s);
        assert!(undo(&mut s, &applied).is_err());
        assert!(s.undo_last_transaction().is_err());
        assert_eq!(observed(&s), before);
        assert_eq!(fs::read_to_string(tmp.path().join("main.tex")).unwrap(), "First");
    }
}
