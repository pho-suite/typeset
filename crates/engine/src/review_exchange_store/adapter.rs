//! Local Review presentation/preview adapter. Own the actual checked snapshot
//! (including the live file identity) across preview and confirmation. The UI
//! consumes it only for explicit actions; never infer an upgrade or write from a read.

use std::collections::{HashMap, hash_map::Entry};

use crate::Session;

use super::*;

/// A read-only, checked view of a missing/raw/versioned store. Legacy callers
/// are not converted here: only an explicit upgrade preview can prepare v2.
pub struct ReviewStoreView {
    snapshot: StoreSnapshot,
}

impl ReviewStoreView {
    pub fn load(session: &Session) -> StoreResult<Self> {
        Ok(Self { snapshot: StoreSnapshot::load(session)? })
    }

    pub fn contents(&self) -> &StoreContents {
        self.snapshot.contents()
    }

    /// Private local storage location only, so a controller can verify that its
    /// existing legacy comments path is the very same checked store.
    pub fn store_path(&self) -> PathBuf {
        self.snapshot.store_path()
    }

    pub fn into_versioned(self) -> StoreResult<VersionedReviewView> {
        conflict_unless(matches!(self.contents(), StoreContents::Versioned(_)), "review store is not versioned")?;
        Ok(VersionedReviewView { snapshot: self.snapshot })
    }

    /// Prepare the exact migratable records, stable IDs and backup intent, but
    /// write nothing. Controller must pass its actual live acceptance state.
    pub fn prepare_upgrade(self, session: &Session, live_ui_acceptance: bool) -> StoreResult<UpgradePreview> {
        no_live_acceptance(session, live_ui_acceptance)?;
        self.snapshot.verify_current(session)?;
        let records = match self.contents() {
            StoreContents::Missing => &[][..],
            StoreContents::Legacy(records) => records.as_slice(),
            StoreContents::Versioned(_) => return Err(StoreError::Conflict("review store has already been upgraded")),
        };
        let backup_required = matches!(self.contents(), StoreContents::Legacy(_));
        let mut summary = UpgradeSummary { comments: records.len(), backup_required, ..Default::default() };
        for record in records {
            summary.replies += record.projection.replies.len();
            match record.decision {
                Some(LocalDecision::Pending) => summary.pending += 1,
                Some(LocalDecision::Accepted) => summary.accepted += 1,
                Some(LocalDecision::Rejected) => summary.rejected += 1,
                None => (),
            }
        }
        let ids = IdPool::generate(summary.comments + summary.replies + usize::from(backup_required))?;
        let plan = self.snapshot.plan_upgrade(ids)?;
        Ok(UpgradePreview { snapshot: self.snapshot, plan, summary })
    }
}

pub(super) fn no_live_acceptance(session: &Session, live_ui_acceptance: bool) -> StoreResult<()> {
    conflict_unless(!live_ui_acceptance && session.last_review_receipt.is_none(), "finish the live local review acceptance first")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpgradeSummary {
    pub comments: usize,
    pub replies: usize,
    pub pending: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub backup_required: bool,
}

/// Single-use actual snapshot and prepared IDs. Dropping is Cancel; no backup or
/// store write before confirm. No API to replay a consumed or uncertain preview.
pub struct UpgradePreview {
    snapshot: StoreSnapshot,
    plan: UpgradePlan,
    summary: UpgradeSummary,
}

impl UpgradePreview {
    pub fn summary(&self) -> UpgradeSummary {
        self.summary
    }

    pub fn proposed(&self) -> &LocalState {
        self.plan.after()
    }

    pub fn confirm(self, session: &Session, live_ui_acceptance: bool) -> StoreResult<Publication> {
        no_live_acceptance(session, live_ui_acceptance)?;
        self.snapshot.publish_upgrade(session, self.plan)
    }
}

/// Borrowed presentation of exact current local identity, logical projection
/// and distinct shared metadata. The local resolved hint is not export status.
pub struct LocalRowView<'a> {
    state: &'a LocalState,
    row: &'a LocalRow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalReplyView<'a> {
    pub local_id: &'a str,
    pub parent_local_id: Option<&'a str>,
    pub text: &'a str,
}

impl<'a> LocalRowView<'a> {
    pub fn expected(&self) -> &'a LocalRow {
        self.row
    }

    pub fn shared_status(&self) -> Option<Status> {
        self.row.shared_status(self.state)
    }

    /// Historical/asserted binding, not proof that the source is currently exact.
    pub fn asserted_source(&self) -> Option<&'a SourceVersion> {
        self.row.source_version(self.state)
    }

    pub fn replies(&self) -> impl Iterator<Item = LocalReplyView<'a>> + 'a {
        let row = self.row;
        row.projection.replies.iter().zip(&row.local_reply_ids).map(|(reply, id)| LocalReplyView {
            local_id: id,
            parent_local_id: reply.parent.map(|index| row.local_reply_ids[index as usize].as_str()),
            text: &reply.text,
        })
    }
}

/// An exact selected literal anchor; source text is never reconstructed from a
/// quote, and the request by itself is no authority to read or edit a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorRequest {
    pub file: String,
    pub start: u64,
    pub end: u64,
    pub quote: String,
}

impl AnchorRequest {
    pub fn from_row(row: &LocalRow) -> Self {
        Self { file: row.projection.file.clone(), start: row.projection.start, end: row.projection.end, quote: row.projection.quote.clone() }
    }

    fn validate(&self) -> StoreResult<()> {
        wire::validate_path(&self.file)?;
        wire::validate_range(self.start, self.end, &self.quote)?;
        Ok(())
    }
}

/// Evidence for an explicit guarded live source sample and its saved-byte
/// baseline. A dirty live buffer is allowed only while original equals the
/// checked disk bytes. Pending recovery or inconsistent clean buffers fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundAnchorEvidence {
    request: AnchorRequest,
    sample: LocalAnchorSample,
    path: PathBuf,
    saved_byte_len: u64,
    saved_sha256: String,
    dirty: bool,
}

impl BoundAnchorEvidence {
    pub fn sample(&self) -> &LocalAnchorSample {
        &self.sample
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }
}

pub(super) const MAX_SAMPLE_BYTES: u64 = 64 * 1024 * 1024;

pub(super) struct CurrentSource {
    pub(super) path: PathBuf,
    pub(super) text: String,
    pub(super) saved_byte_len: u64,
    pub(super) saved_sha256: String,
    pub(super) dirty: bool,
}

fn source_error(error: crate::EngineError) -> StoreError {
    StoreError::Io(io::Error::other(error.to_string()))
}

fn read_current(session: &Session, file: &str, limit: u64) -> StoreResult<CurrentSource> {
    // Validate before any read. Use the existing checked, indexed, bounded,
    // no-follow source reader (saved bytes), never a general path opener.
    wire::validate_path(file)?;
    let _guard = session.review_project_guard().map_err(source_error)?;
    let (path, disk) = session.review_source_limited(file, false, limit).map_err(source_error)?;
    current_from_checked_disk(session, file, path, disk, limit)
}

/// Shared baseline/dirty check after a guarded, bounded indexed saved-file read.
/// The caller must establish the checked file identity before passing its bytes.
/// This function never opens a path or changes the live buffer/recovery state.
pub(super) fn current_from_checked_disk(session: &Session, file: &str, path: PathBuf, disk: String, limit: u64) -> StoreResult<CurrentSource> {
    require(disk.len() as u64 <= limit, "review saved source sample exceeds its byte limit")?;
    conflict_unless(!session.has_pending_draft(&path), "resolve pending recovery before sampling review source")?;
    let saved_byte_len = disk.len() as u64;
    let saved_sha256 = wire::source_digest(disk.as_bytes());
    let (text, dirty) = if let Some(doc) = session.documents().iter().find(|doc| doc.path == path) {
        conflict_unless(
            doc.relative == file && doc.original == disk && (doc.dirty || doc.text == disk),
            "live review buffer does not match its checked saved original",
        )?;
        require(doc.text.len() as u64 <= limit, "review source sample exceeds its byte limit")?;
        (doc.text.clone(), doc.dirty)
    } else {
        (disk, false)
    };
    Ok(CurrentSource { path, text, saved_byte_len, saved_sha256, dirty })
}

/// Read only explicitly chosen paths, once per sampling batch. Charge each
/// anchor check against the work budget as well as bounding unique reads.
#[derive(Default)]
struct Samples {
    files: HashMap<String, CurrentSource>,
    charged: u64,
}

impl Samples {
    fn bind(&mut self, session: &Session, request: &AnchorRequest) -> StoreResult<BoundAnchorEvidence> {
        request.validate()?;
        let available = MAX_SAMPLE_BYTES - self.charged;
        let current = match self.files.entry(request.file.clone()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(read_current(session, &request.file, available.min(wire::MAX_SOURCE_BYTES))?),
        };
        let charge = current.saved_byte_len.max(current.text.len() as u64);
        require(charge <= available, "aggregate review source sample limit exceeded")?;
        self.charged += charge;
        let sample = LocalAnchorSample::from_sample(&request.file, request.start, request.end, &request.quote, &current.text)?;
        Ok(BoundAnchorEvidence {
            request: request.clone(),
            sample,
            path: current.path.clone(),
            saved_byte_len: current.saved_byte_len,
            saved_sha256: current.saved_sha256.clone(),
            dirty: current.dirty,
        })
    }
}

fn recheck_samples(session: &Session, expected: &[BoundAnchorEvidence]) -> StoreResult<()> {
    let mut samples = Samples::default();
    for proof in expected {
        let current = samples.bind(session, &proof.request)?;
        conflict_unless(current == *proof, "review source sample changed; reopen the preview")?;
    }
    Ok(())
}

/// New local feedback either explicitly binds checked current source or stays
/// detached. An unavailable/ambiguous checked binding is an error, not silent
/// conversion to a guessed historical source version.
pub struct LocalDraftRequest {
    pub anchor: AnchorRequest,
    pub text: String,
    pub suggestion: Option<String>,
    pub bind_current: bool,
}

/// An explicit local action against the full expected stable record shown to
/// the user. Ordinary metadata changes never alter a protected decision.
pub enum LocalChange<'a> {
    Add(&'a [LocalDraftRequest]),
    EditCore(&'a LocalRow, &'a CoreEdit),
    Reanchor(&'a LocalRow, &'a AnchorRequest),
    AddReply(&'a LocalRow, Option<&'a str>, &'a str),
    EditReply(&'a LocalRow, &'a str, &'a str),
    RemoveThread(&'a LocalRow),
    RemoveReply(&'a LocalRow, &'a str),
    AdoptCore(&'a LocalRow, &'a str),
    AdoptReply(&'a LocalRow, &'a str, &'a str),
}

/// One exact pinned snapshot of the versioned store; projections borrow that
/// snapshot, and a proposed action consumes it. No generic vector save.
pub struct VersionedReviewView {
    snapshot: StoreSnapshot,
}

impl VersionedReviewView {
    pub fn state(&self) -> &LocalState {
        let StoreContents::Versioned(state) = self.snapshot.contents() else { unreachable!("versioned view invariant") };
        state
    }

    pub fn rows(&self) -> impl Iterator<Item = LocalRowView<'_>> {
        let state = self.state();
        state.rows.iter().map(move |row| LocalRowView { state, row })
    }

    /// Recheck the whole pinned store before beginning a separate exchange selection.
    pub fn verify_current(&self, session: &Session) -> StoreResult<()> {
        self.snapshot.verify_current(session)
    }

    /// Transfer this exact Manage snapshot to an explicitly picked portable
    /// packet. No re-open of the private store and no second identity authority.
    pub fn select_import(self, session: &Session, path: &Path, live_ui_acceptance: bool) -> StoreResult<ImportSelection> {
        ImportSelection::with_snapshot(session, path, self.snapshot, live_ui_acceptance)
    }

    /// Transfer this exact Manage snapshot to an explicitly picked new export
    /// path. The actual checked store remains the authority at Confirm.
    pub fn select_export(self, session: &Session, path: &Path, live_ui_acceptance: bool) -> StoreResult<ExportSelection> {
        ExportSelection::with_snapshot(session, path, self.snapshot, live_ui_acceptance)
    }

    /// Resolve an exact stable record from this still-current store.
    pub fn checked_row(&self, session: &Session, expected: &LocalRow) -> StoreResult<&LocalRow> {
        self.snapshot.verify_current(session)?;
        checked_local_row(self.state(), expected)
    }

    /// Explicit read-only source evidence for a still-current bound row. Detached
    /// or changed versions remain non-actionable until a confirmed re-anchor.
    pub fn checked_anchor(&self, session: &Session, expected: &LocalRow) -> StoreResult<BoundAnchorEvidence> {
        self.checked_anchor_text(session, expected).map(|(evidence, _)| evidence)
    }

    /// The exact current guarded text of the selected bound row, for a
    /// prospective editor Jump or unsaved Apply. The controller still rechecks
    /// and applies through the guarded Review transaction, never a path opener.
    pub fn checked_anchor_text(&self, session: &Session, expected: &LocalRow) -> StoreResult<(BoundAnchorEvidence, String)> {
        self.checked_row(session, expected)?;
        conflict_unless(expected.source_version(self.state()).is_some(), "review anchor is detached; explicitly re-anchor it first")?;
        let mut samples = Samples::default();
        let evidence = samples.bind(session, &AnchorRequest::from_row(expected))?;
        conflict_unless(evidence.sample.matches_row(self.state(), expected), "review anchor is detached or its source version changed")?;
        self.snapshot.verify_current(session)?;
        let source = samples.files.remove(&expected.projection.file).ok_or(StoreError::Invalid("selected source sample unavailable"))?;
        Ok((evidence, source.text))
    }

    pub fn prepare_change(self, session: &Session, change: LocalChange<'_>) -> StoreResult<LocalChangePreview> {
        self.snapshot.verify_current(session)?;
        let state = self.state();
        let mut proofs = Vec::new();
        let plan = match change {
            LocalChange::Add(requests) => {
                require(requests.len() <= wire::MAX_THREADS, "too many local comment additions")?;
                // Validate all metadata before any source read.
                for request in requests {
                    request.anchor.validate()?;
                    wire::validate_body(&request.text)?;
                    if let Some(suggestion) = &request.suggestion {
                        wire::validate_text(suggestion)?;
                    }
                }
                let mut samples = Samples::default();
                let mut drafts = Vec::with_capacity(requests.len());
                for request in requests {
                    let sample = if request.bind_current {
                        let proof = samples.bind(session, &request.anchor)?;
                        let sample = proof.sample.clone();
                        proofs.push(proof);
                        Some(sample)
                    } else {
                        None
                    };
                    drafts.push(LocalDraft {
                        file: request.anchor.file.clone(),
                        start: request.anchor.start,
                        end: request.anchor.end,
                        quote: request.anchor.quote.clone(),
                        text: request.text.clone(),
                        suggestion: request.suggestion.clone(),
                        sample,
                    });
                }
                plan_add_local(state, &drafts, IdPool::generate(drafts.len())?)?
            }
            LocalChange::EditCore(row, edit) => plan_edit_core(state, row, edit)?,
            LocalChange::Reanchor(row, request) => {
                checked_local_row(state, row)?;
                conflict_unless(!row.protected(), "protected local review record cannot be edited")?;
                if row.enrollment.is_some() {
                    wire::validate_anchor(&wire::Anchor {
                        path: request.file.clone(),
                        source_sha256: None,
                        start_char: request.start,
                        end_char: request.end,
                        quote: request.quote.clone(),
                    })?;
                }
                let proof = Samples::default().bind(session, request)?;
                let plan = plan_reanchor(state, row, &proof.sample)?;
                proofs.push(proof);
                plan
            }
            LocalChange::AddReply(row, parent, text) => {
                plan_add_local_reply(state, row, parent, text, IdPool::generate(1 + usize::from(row.enrollment.is_some()))?)?
            }
            LocalChange::EditReply(row, reply, text) => plan_edit_local_reply(state, row, reply, text)?,
            LocalChange::RemoveThread(row) => plan_remove_thread(state, row)?,
            LocalChange::RemoveReply(row, reply) => plan_remove_reply(state, row, reply)?,
            LocalChange::AdoptCore(row, revision) => {
                checked_local_row(state, row)?;
                conflict_unless(!row.protected(), "protected local review record cannot be edited")?;
                let core = state.core(revision).ok_or(StoreError::Conflict("selected core version is missing"))?;
                conflict_unless(
                    row.exchange_identity() == Some((core.series_id.as_str(), core.core.thread_id.as_str())),
                    "selected core belongs to another thread",
                )?;
                conflict_unless(core.source.is_some(), "selected core is detached; explicit re-anchor required")?;
                let anchor = &core.core.anchor;
                let request =
                    AnchorRequest { file: anchor.path.clone(), start: anchor.start_char, end: anchor.end_char, quote: anchor.quote.clone() };
                let proof = Samples::default().bind(session, &request)?;
                let plan = plan_adopt_core(state, row, revision, &proof.sample)?;
                proofs.push(proof);
                plan
            }
            LocalChange::AdoptReply(row, reply, revision) => plan_adopt_reply(state, row, reply, revision)?,
        };
        self.snapshot.verify_current(session)?;
        Ok(LocalChangePreview { snapshot: self.snapshot, plan, proofs })
    }

    /// Stage only the durable no-reapply marker, before a separate unsaved source
    /// transaction. Actual Apply/Undo, checkpoint and explicit Save remain in the
    /// future controller. No engine edit receipt is constructed in this adapter.
    pub fn prepare_pending(self, session: &Session, expected: &LocalRow, live_ui_acceptance: bool) -> StoreResult<PendingPreview> {
        no_live_acceptance(session, live_ui_acceptance)?;
        conflict_unless(!session.has_pending_local_reference(), "finish the pending reference draft before review acceptance")?;
        checked_local_row(self.state(), expected)?;
        conflict_unless(
            expected.decision.is_none() && !expected.projection.resolved && expected.projection.suggestion.is_some(),
            "only an unrecorded open proposal can begin acceptance",
        )?;
        conflict_unless(
            !self.state().rows.iter().any(|row| row.decision == Some(LocalDecision::Pending)),
            "resolve the existing pending review decision first",
        )?;
        let proof = self.checked_anchor(session, expected)?;
        let plan = plan_decision(self.state(), expected, DecisionAction::BeginPending(&proof.sample))?;
        Ok(PendingPreview { snapshot: self.snapshot, plan, proof })
    }

    /// Bind a named local decision plan to this actual snapshot. This method is
    /// only for the controller's independently verified Reject/rollback/Save/
    /// reconciliation/reopen transitions; it does not authenticate that proof
    /// or infer source success. BeginPending must use prepare_pending instead.
    /// The controller must preserve its exact live engine receipt and checkpoint.
    pub fn publish_controller_verified_decision(self, session: &Session, plan: DecisionPlan) -> StoreResult<DecisionPublication> {
        conflict_unless(
            !(plan.before_row().decision.is_none() && plan.after_row().decision == Some(LocalDecision::Pending)),
            "prepare the checked Pending preview before acceptance",
        )?;
        let marker = plan.after_row().clone();
        let publication = self.snapshot.publish_merge(session, plan.into_publication())?;
        Ok(DecisionPublication { publication, marker })
    }
}

/// Dropping a preview is Cancel. Confirmation consumes the pinned store and
/// checks every sampled source again; checked publication never silently retries.
pub struct LocalChangePreview {
    snapshot: StoreSnapshot,
    plan: MergePlan,
    proofs: Vec<BoundAnchorEvidence>,
}

impl LocalChangePreview {
    pub fn proposed(&self) -> &LocalState {
        self.plan.after()
    }

    pub fn summary(&self) -> &MergeSummary {
        self.plan.summary()
    }

    pub fn evidence(&self) -> &[BoundAnchorEvidence] {
        &self.proofs
    }

    pub fn confirm(self, session: &Session) -> StoreResult<Publication> {
        self.snapshot.verify_current(session)?;
        recheck_samples(session, &self.proofs)?;
        self.snapshot.publish_merge(session, self.plan)
    }
}

pub struct PendingPreview {
    snapshot: StoreSnapshot,
    plan: DecisionPlan,
    proof: BoundAnchorEvidence,
}

pub struct DecisionPublication {
    pub publication: Publication,
    /// Exact new local marker for a future live controller receipt, not source proof.
    pub marker: LocalRow,
}

impl PendingPreview {
    pub fn marker(&self) -> &LocalRow {
        self.plan.after_row()
    }

    pub fn evidence(&self) -> &BoundAnchorEvidence {
        &self.proof
    }

    pub fn confirm(self, session: &Session, live_ui_acceptance: bool) -> StoreResult<DecisionPublication> {
        no_live_acceptance(session, live_ui_acceptance)?;
        conflict_unless(!session.has_pending_local_reference(), "finish the pending reference draft before review acceptance")?;
        self.snapshot.verify_current(session)?;
        recheck_samples(session, std::slice::from_ref(&self.proof))?;
        let marker = self.plan.after_row().clone();
        let publication = self.snapshot.publish_merge(session, self.plan.into_publication())?;
        Ok(DecisionPublication { publication, marker })
    }
}
