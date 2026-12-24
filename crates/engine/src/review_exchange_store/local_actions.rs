//! Pure, typed local metadata actions. A stable row/reply identity plus its full
//! expected current record is required; a stale index or partial text match is not
//! an instruction to edit. None of these plans reads, saves or edits source.
//! Decision metadata is a separate plan; a future controller must perform the
//! existing explicit source/receipt/recovery checks around its publication.

use super::{merge, *};

/// Evidence about an explicitly supplied exact source sample, not filesystem
/// authority. The future controller must obtain/revalidate this through the
/// pinned indexed source boundary. Local-only comments can use safe indexed text
/// kinds that are not eligible for v2 portable enrollment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalAnchorSample {
    anchor: wire::Anchor,
    source: SourceVersion,
}

impl LocalAnchorSample {
    pub fn from_sample(file: &str, start: u64, end: u64, quote: &str, text: &str) -> StoreResult<Self> {
        wire::validate_path(file)?;
        wire::validate_range(start, end, quote)?;
        conflict_unless(
            wire::match_sample_range(start, end, quote, text) == wire::AnchorMatch::Exact,
            "sample does not establish an exact unique local anchor",
        )?;
        let sha256 = wire::source_digest(text.as_bytes());
        Ok(Self {
            anchor: wire::Anchor {
                path: file.to_owned(),
                source_sha256: Some(sha256.clone()),
                start_char: start,
                end_char: end,
                quote: quote.to_owned(),
            },
            source: SourceVersion { path: file.to_owned(), byte_len: text.len() as u64, sha256 },
        })
    }

    pub fn anchor(&self) -> &wire::Anchor {
        &self.anchor
    }
    pub fn version(&self) -> &SourceVersion {
        &self.source
    }

    fn matches_projection(&self, projection: &Projection) -> bool {
        self.anchor.path == projection.file
            && self.anchor.start_char == projection.start
            && self.anchor.end_char == projection.end
            && self.anchor.quote == projection.quote
    }

    /// A sample only matches an existing binding, never fabricates a fingerprint
    /// for a detached legacy/imported anchor just because its quote still occurs.
    pub fn matches_row(&self, state: &LocalState, row: &LocalRow) -> bool {
        state.rows.iter().any(|current| current == row) && self.matches_projection(&row.projection) && row.source_version(state) == Some(&self.source)
    }

    fn matches_core(&self, core: &StoredCore) -> bool {
        core.core.anchor == self.anchor && core.source.as_ref() == Some(&self.source)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalDraft {
    pub file: String,
    pub start: u64,
    pub end: u64,
    pub quote: String,
    pub text: String,
    pub suggestion: Option<String>,
    // None is explicitly detached. A checked re-anchor is needed before any
    // proposed replacement could be applied; no inferred historical version.
    pub sample: Option<LocalAnchorSample>,
}

/// A batch of explicit new comments/suggestions. Distinct local additions receive
/// distinct opaque IDs even if their text matches; no partial-key dedupe or overwrite.
pub fn plan_add_local(before: &LocalState, drafts: &[LocalDraft], ids: IdPool) -> StoreResult<MergePlan> {
    encode_local(before)?;
    require(drafts.len() <= wire::MAX_THREADS, "too many local comment additions")?;
    let mut after = before.clone();
    let mut allocator = ids.allocator(before);
    for draft in drafts {
        wire::validate_path(&draft.file)?;
        wire::validate_range(draft.start, draft.end, &draft.quote)?;
        wire::validate_body(&draft.text)?;
        if let Some(suggestion) = &draft.suggestion {
            wire::validate_text(suggestion)?;
        }
        let projection = Projection {
            file: draft.file.clone(),
            start: draft.start,
            end: draft.end,
            quote: draft.quote.clone(),
            text: draft.text.clone(),
            resolved: false,
            replies: Vec::new(),
            suggestion: draft.suggestion.clone(),
        };
        let mut row = allocator.row(projection, None, None, None)?;
        if let Some(sample) = &draft.sample {
            conflict_unless(sample.matches_projection(&row.projection), "local sample does not match the proposed comment anchor")?;
            row.local_source = Some(sample.source.clone());
        }
        after.rows.push(row);
    }
    merge::finish(before, after, MergeSummary { added_threads: drafts.len(), ..Default::default() })
}

fn locate(before: &LocalState, expected: &LocalRow) -> StoreResult<usize> {
    encode_local(before)?;
    wire::validate_id(&expected.local_id)?;
    let index = before
        .rows
        .iter()
        .position(|row| row.local_id == expected.local_id)
        .ok_or(StoreError::Conflict("expected local row is absent or removed"))?;
    conflict_unless(before.rows[index] == *expected, "local review row changed; reopen the exact record")?;
    Ok(index)
}

/// Resolve an exact current stable row for a prospective UI read or action.
/// A stale historical row, even with identical text/anchor, is not current.
/// This validates metadata only; it supplies no path or source access authority.
pub fn checked_local_row<'a>(state: &'a LocalState, expected: &LocalRow) -> StoreResult<&'a LocalRow> {
    Ok(&state.rows[locate(state, expected)?])
}

fn editable(before: &LocalState, expected: &LocalRow) -> StoreResult<usize> {
    let index = locate(before, expected)?;
    conflict_unless(!expected.protected(), "protected local review record cannot be edited")?;
    Ok(index)
}

fn row_reply(row: &LocalRow, local_reply_id: &str) -> StoreResult<usize> {
    wire::validate_id(local_reply_id)?;
    row.local_reply_ids.iter().position(|id| id == local_reply_id).ok_or(StoreError::Conflict("local reply is absent or belongs to another row"))
}

fn enrolled_core<'a>(state: &'a LocalState, row: &LocalRow) -> StoreResult<&'a StoredCore> {
    let enrollment = row.enrollment.as_ref().ok_or(StoreError::Conflict("row is not enrolled"))?;
    state.core(&enrollment.core_revision).ok_or(StoreError::Invalid("active core version missing"))
}

fn enrolled_reply<'a>(state: &'a LocalState, row: &LocalRow, index: usize) -> StoreResult<&'a StoredReply> {
    let active = row.enrollment.as_ref().and_then(|enrollment| enrollment.replies.get(index)).ok_or(StoreError::Conflict("reply is not enrolled"))?;
    state.reply(&active.revision).ok_or(StoreError::Invalid("active reply version missing"))
}

fn finish_row(before: &LocalState, mut after: LocalState, index: usize, row: LocalRow, summary: MergeSummary) -> StoreResult<MergePlan> {
    let prior = &before.rows[index];
    if row != *prior {
        if row.enrollment != prior.enrollment || row.local_reopened != prior.local_reopened {
            after.retain_active(prior)?;
        }
        after.rows[index] = row;
        merge::finish(before, after, summary)
    } else {
        merge::finish(before, after, MergeSummary::default())
    }
}

/// Explicit core fields only. None = unchanged, Some(None) = clear a proposal.
/// Anchor changes are a separate checked re-anchor action. A status edit is
/// intentional shared status metadata, never an implicit acceptance/rejection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreEdit {
    pub body: Option<String>,
    pub proposal: Option<Option<String>>,
    pub status: Option<Status>,
}

fn new_core_revision(after: &mut LocalState, row: &mut LocalRow, prior: &StoredCore, mut next: StoredCore) -> StoreResult<()> {
    if next == *prior {
        return Ok(());
    }
    next.core.base_revision = Some(prior.core.revision.clone());
    next.core.revision = wire::thread_revision(&next.series_id, &next.core);
    let enrollment = row.enrollment.as_mut().ok_or(StoreError::Invalid("active core enrollment missing"))?;
    enrollment.core_revision.clone_from(&next.core.revision);
    merge::retain_core(after, next)
}

pub fn plan_edit_core(before: &LocalState, expected: &LocalRow, edit: &CoreEdit) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    if let Some(body) = &edit.body {
        wire::validate_body(body)?;
    }
    if let Some(Some(proposal)) = &edit.proposal {
        wire::validate_text(proposal)?;
    }
    let mut after = before.clone();
    let mut row = expected.clone();
    if let Some(body) = &edit.body {
        row.projection.text.clone_from(body);
    }
    if let Some(proposal) = &edit.proposal {
        row.projection.suggestion.clone_from(proposal);
    }
    if let Some(status) = edit.status {
        row.projection.resolved = status == Status::Resolved;
        row.local_reopened = false;
    }
    if expected.enrollment.is_some() {
        let prior = enrolled_core(before, expected)?;
        let mut next = prior.clone();
        if let Some(body) = &edit.body {
            next.core.body.clone_from(body);
        }
        if let Some(proposal) = &edit.proposal {
            next.core.proposal.clone_from(proposal);
        }
        if let Some(status) = edit.status {
            next.core.status = status;
        }
        new_core_revision(&mut after, &mut row, prior, next)?;
    }
    finish_row(before, after, index, row, MergeSummary { updated_cores: 1, ..Default::default() })
}

/// Explicitly change/bind the exact anchor sample, preserving feedback and any
/// proposed replacement. A future UI must confirm the old and new anchor and
/// provide a current guarded sample, and never auto-relocate imported anchors.
pub fn plan_reanchor(before: &LocalState, expected: &LocalRow, sample: &LocalAnchorSample) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    let mut after = before.clone();
    let mut row = expected.clone();
    row.projection.file.clone_from(&sample.anchor.path);
    row.projection.start = sample.anchor.start_char;
    row.projection.end = sample.anchor.end_char;
    row.projection.quote.clone_from(&sample.anchor.quote);
    if expected.enrollment.is_some() {
        let prior = enrolled_core(before, expected)?;
        let mut next = prior.clone();
        // Portable v2 has a narrower supported source kind than local-only records.
        wire::validate_anchor(&sample.anchor)?;
        next.core.anchor.clone_from(&sample.anchor);
        next.source = Some(sample.source.clone());
        new_core_revision(&mut after, &mut row, prior, next)?;
    } else {
        row.local_source = Some(sample.source.clone());
    }
    finish_row(before, after, index, row, MergeSummary { updated_cores: 1, ..Default::default() })
}

/// A stable parent local ID, not the old reply array index. Existing wire parent
/// and creation-order hint are immutable. New wire IDs come from the approved
/// supplied pool, and a collision with an existing series ID is a hard conflict.
pub fn plan_add_local_reply(
    before: &LocalState,
    expected: &LocalRow,
    parent_local_id: Option<&str>,
    text: &str,
    ids: IdPool,
) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    wire::validate_body(text)?;
    let parent = parent_local_id.map(|id| row_reply(expected, id)).transpose()?;
    let mut allocator = ids.allocator(before);
    let mut after = before.clone();
    let mut row = expected.clone();
    row.local_reply_ids.push(allocator.take()?);
    row.projection.replies.push(ProjectedReply { text: text.to_owned(), parent: parent.map(|index| index as u64) });
    if let Some(enrollment) = &mut row.enrollment {
        let series = row.series_id.clone().ok_or(StoreError::Invalid("enrolled reply has no series"))?;
        let reply_id = allocator.take()?;
        conflict_unless(
            !before.reply_versions.iter().any(|stored| stored.series_id == series && stored.reply.reply_id == reply_id),
            "proposed reply identity already exists in the series",
        )?;
        let order_hint = before
            .reply_versions
            .iter()
            .filter(|stored| stored.series_id == series && stored.thread_id == enrollment.thread_id)
            .map(|stored| stored.reply.order_hint)
            .max()
            .map_or(Some(0), |hint| hint.checked_add(1))
            .ok_or(StoreError::Conflict("reply creation-order hint exhausted"))?;
        let mut reply = Reply {
            reply_id: reply_id.clone(),
            parent_reply_id: parent.map(|index| enrollment.replies[index].reply_id.clone()),
            revision: String::new(),
            base_revision: None,
            order_hint,
            body: text.to_owned(),
        };
        reply.revision = wire::reply_revision(&series, &enrollment.thread_id, &reply);
        enrollment.replies.push(ActiveReply { reply_id, revision: reply.revision.clone() });
        merge::retain_reply(&mut after, StoredReply { series_id: series, thread_id: enrollment.thread_id.clone(), reply })?;
    }
    finish_row(before, after, index, row, MergeSummary { added_replies: 1, ..Default::default() })
}

pub fn plan_edit_local_reply(before: &LocalState, expected: &LocalRow, local_reply_id: &str, text: &str) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    let reply_index = row_reply(expected, local_reply_id)?;
    wire::validate_body(text)?;
    let mut after = before.clone();
    let mut row = expected.clone();
    if row.projection.replies[reply_index].text != text {
        row.projection.replies[reply_index].text = text.to_owned();
        if let Some(enrollment) = &mut row.enrollment {
            let prior = enrolled_reply(before, expected, reply_index)?;
            let mut next = prior.clone();
            next.reply.body = text.to_owned();
            next.reply.base_revision = Some(prior.reply.revision.clone());
            next.reply.revision = wire::reply_revision(&next.series_id, &next.thread_id, &next.reply);
            enrollment.replies[reply_index].revision.clone_from(&next.reply.revision);
            merge::retain_reply(&mut after, next)?;
        }
    }
    finish_row(before, after, index, row, MergeSummary { updated_replies: 1, ..Default::default() })
}

/// Explicitly adopt a known core alternative of this same thread. The selected
/// variant must have an exact supplied source sample; a detached/mismatched
/// alternative stays read-only. Preserve the displaced complete composition.
pub fn plan_adopt_core(before: &LocalState, expected: &LocalRow, revision: &str, sample: &LocalAnchorSample) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    wire::validate_digest(revision)?;
    let prior = enrolled_core(before, expected)?;
    let selected = before.core(revision).ok_or(StoreError::Conflict("selected core version is missing"))?;
    conflict_unless(
        selected.series_id == prior.series_id && selected.core.thread_id == prior.core.thread_id,
        "selected core belongs to another thread",
    )?;
    conflict_unless(sample.matches_core(selected), "selected core has no exact source sample; re-anchor explicitly")?;
    let mut row = expected.clone();
    if revision != prior.core.revision {
        let enrollment = row.enrollment.as_mut().ok_or(StoreError::Invalid("active core enrollment missing"))?;
        enrollment.core_revision = revision.to_owned();
        row.projection = Projection::from_core(&selected.core, std::mem::take(&mut row.projection.replies));
        row.local_reopened = false;
    }
    finish_row(before, before.clone(), index, row, MergeSummary { updated_cores: 1, ..Default::default() })
}

/// Explicitly adopt a reply body alternative of this same active reply ID.
/// A conflicting parent/order must be copied as a distinct reply later, never
/// rewritten under the old identity.
pub fn plan_adopt_reply(before: &LocalState, expected: &LocalRow, local_reply_id: &str, revision: &str) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    let reply_index = row_reply(expected, local_reply_id)?;
    wire::validate_digest(revision)?;
    let prior = enrolled_reply(before, expected, reply_index)?;
    let selected = before.reply(revision).ok_or(StoreError::Conflict("selected reply revision is missing"))?;
    conflict_unless(
        selected.series_id == prior.series_id && selected.thread_id == prior.thread_id && selected.reply.reply_id == prior.reply.reply_id,
        "selected reply belongs to another entity",
    )?;
    conflict_unless(
        selected.reply.parent_reply_id == prior.reply.parent_reply_id && selected.reply.order_hint == prior.reply.order_hint,
        "alternate reply changed its immutable parent or order; copy under a new identity instead",
    )?;
    let mut row = expected.clone();
    if revision != prior.reply.revision {
        let enrollment = row.enrollment.as_mut().ok_or(StoreError::Invalid("active reply enrollment missing"))?;
        enrollment.replies[reply_index].revision = revision.to_owned();
        row.projection.replies[reply_index].text.clone_from(&selected.reply.body);
    }
    finish_row(before, before.clone(), index, row, MergeSummary { updated_replies: 1, ..Default::default() })
}

/// Explicit metadata-only removal of an unprotected full expected row. Retain
/// the complete tombstone and all version/alias/receipt history.
pub fn plan_remove_thread(before: &LocalState, expected: &LocalRow) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    let mut after = before.clone();
    after.removed.push(after.rows.remove(index));
    merge::finish(before, after, MergeSummary { removed_threads: 1, ..Default::default() })
}

/// Explicit stable-ID leaf reply removal, enrolled or local-only. Parent removal
/// cannot implicitly reparent/delete children. Preserve the exact identity and
/// projection/provenance without sending a portable deletion.
pub fn plan_remove_reply(before: &LocalState, expected: &LocalRow, local_reply_id: &str) -> StoreResult<MergePlan> {
    let index = editable(before, expected)?;
    let reply_index = row_reply(expected, local_reply_id)?;
    conflict_unless(
        !expected.projection.replies.iter().any(|reply| reply.parent == Some(reply_index as u64)),
        "reply has children; no implicit reparenting or removal",
    )?;
    let mut after = before.clone();
    let mut row = expected.clone();
    let removed_reply = row.projection.replies.remove(reply_index);
    let local_reply_id = row.local_reply_ids.remove(reply_index);
    if let Some(enrollment) = &mut row.enrollment {
        let series_id = row.series_id.clone().ok_or(StoreError::Invalid("enrolled reply has no series"))?;
        let active = enrollment.replies.remove(reply_index);
        after.reply_tombstones.push(ReplyTombstone {
            series_id,
            thread_id: enrollment.thread_id.clone(),
            reply_id: active.reply_id,
            revision: active.revision,
            local_reply_id,
        });
    } else {
        let parent = removed_reply.parent.map(|parent| expected.local_reply_ids[parent as usize].clone());
        after.local_reply_tombstones.push(LocalReplyTombstone {
            local_id: row.local_id.clone(),
            local_reply_id,
            parent_local_reply_id: parent,
            text: removed_reply.text,
        });
    }
    // Rebuild only the positional projection; all stable parent IDs stay exact.
    for reply in &mut row.projection.replies {
        if let Some(parent) = &mut reply.parent
            && *parent > reply_index as u64
        {
            *parent -= 1;
        }
    }
    finish_row(before, after, index, row, MergeSummary { removed_replies: 1, ..Default::default() })
}

/// Named metadata transitions, not interchangeable status assignments. A future
/// decision controller must still prove the actual guarded source, exact live
/// transaction receipt, explicit save/rollback/recovery checkpoint or manual
/// reconciliation conditions before publishing the corresponding plan.
pub enum DecisionAction<'a> {
    /// No-reapply marker only, before a separately checked unsaved source transaction.
    BeginPending(&'a LocalAnchorSample),
    /// Explicit local rejection; no source edit.
    RejectProposal,
    /// The caller verified no edit occurred, or verified exact rollback and checkpoint.
    ClearPendingAfterVerifiedRollback,
    /// The caller verified the live receipt's source was explicitly saved.
    FinalizePendingAfterVerifiedSave,
    /// Explicit confirmed metadata-only acceptance after checking the saved source.
    ReconcilePendingAccepted,
    /// Explicit confirmed metadata-only reopen; never an undo of source.
    ReopenRecordedProposal,
}

/// Unlike an ordinary edit/import plan, this typed plan may change only the intended
/// local decision projection. The exact resulting row is the future UI receipt
/// marker; no engine undo token is serialized or reconstructed here.
pub struct DecisionPlan {
    plan: MergePlan,
    prior: LocalRow,
    marker: LocalRow,
}
impl DecisionPlan {
    pub fn before_row(&self) -> &LocalRow {
        &self.prior
    }
    pub fn after_row(&self) -> &LocalRow {
        &self.marker
    }
    pub fn after(&self) -> &LocalState {
        self.plan.after()
    }
    pub fn into_publication(self) -> MergePlan {
        self.plan
    }
}

pub fn plan_decision(before: &LocalState, expected: &LocalRow, action: DecisionAction<'_>) -> StoreResult<DecisionPlan> {
    let index = locate(before, expected)?;
    let pending = LocalDecision::Pending;
    let decision = match action {
        DecisionAction::BeginPending(sample) => {
            conflict_unless(expected.decision.is_none() && !expected.projection.resolved, "only an unrecorded open proposal can begin acceptance")?;
            conflict_unless(!before.rows.iter().any(|row| row.decision == Some(pending)), "resolve the existing pending review decision first")?;
            let replacement = expected.projection.suggestion.as_deref().ok_or(StoreError::Conflict("review suggestion is missing"))?;
            conflict_unless(replacement != expected.projection.quote, "review replacement would be unchanged")?;
            conflict_unless(
                sample.matches_row(before, expected),
                "review proposal is detached or source version/range is not exact; re-anchor explicitly",
            )?;
            conflict_unless(
                sample
                    .source
                    .byte_len
                    .checked_sub(expected.projection.quote.len() as u64)
                    .and_then(|length| length.checked_add(replacement.len() as u64))
                    .is_some_and(|length| length <= wire::MAX_SOURCE_BYTES),
                "review replacement would exceed source size limit",
            )?;
            Some(pending)
        }
        DecisionAction::RejectProposal => {
            conflict_unless(
                expected.decision.is_none() && !expected.projection.resolved && expected.projection.suggestion.is_some(),
                "only an unrecorded open proposal can be rejected",
            )?;
            Some(LocalDecision::Rejected)
        }
        DecisionAction::ClearPendingAfterVerifiedRollback => {
            conflict_unless(expected.decision == Some(pending), "only the exact pending marker can be cleared after rollback")?;
            None
        }
        DecisionAction::FinalizePendingAfterVerifiedSave | DecisionAction::ReconcilePendingAccepted => {
            conflict_unless(expected.decision == Some(pending), "only the exact pending marker can be recorded accepted")?;
            Some(LocalDecision::Accepted)
        }
        DecisionAction::ReopenRecordedProposal => {
            conflict_unless(expected.decision.is_some(), "there is no recorded local decision to reopen")?;
            None
        }
    };
    let mut after = before.clone();
    let row = &mut after.rows[index];
    row.decision = decision;
    row.projection.resolved = matches!(decision, Some(LocalDecision::Accepted | LocalDecision::Rejected));
    // Reopening a recorded proposal can make its local projection open even if
    // the existing shared core remains resolved. Do not mint or mutate a shared
    // revision merely to represent a local decision or clear its marker.
    row.local_reopened = decision.is_none()
        && expected
            .enrollment
            .as_ref()
            .and_then(|enrollment| before.core(&enrollment.core_revision))
            .is_some_and(|core| core.core.status == Status::Resolved);
    let marker = row.clone();
    encode_local(&after)?;
    // Unlike merge::finish, authorize exactly the named target transition
    // computed above. No generic mutable row, vector save or decision setter.
    Ok(DecisionPlan {
        plan: MergePlan { before: before.clone(), after, summary: MergeSummary { local_decision_changed: true, ..Default::default() } },
        prior: expected.clone(),
        marker,
    })
}
