use std::collections::HashMap;

use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeSummary {
    pub linked_series: bool,
    pub receipt_added: bool,
    pub replays: usize,
    pub added_threads: usize,
    pub updated_cores: usize,
    pub added_replies: usize,
    pub updated_replies: usize,
    pub held_versions: usize,
    pub protected_threads: usize,
    pub previously_removed: usize,
    pub legacy_associated: usize,
    pub removed_threads: usize,
    pub removed_replies: usize,
}

/// A plan has no authority to publish. The checked store requires its exact prior
/// snapshot again, and a future UI must separately reconfirm packet/source evidence.
pub struct MergePlan {
    pub(super) before: LocalState,
    pub(super) after: LocalState,
    summary: MergeSummary,
}
impl MergePlan {
    pub fn before(&self) -> &LocalState {
        &self.before
    }
    pub fn after(&self) -> &LocalState {
        &self.after
    }
    pub fn summary(&self) -> &MergeSummary {
        &self.summary
    }
    pub fn changed(&self) -> bool {
        self.before != self.after
    }
}

fn finish(before: &LocalState, after: LocalState, summary: MergeSummary) -> StoreResult<MergePlan> {
    // This is a second independent invariant, not merely a convention in the
    // planner. Even a changed series association may not rewrite a protected record,
    // active version, reply identity/order or local disposition.
    for row in before.rows.iter().filter(|row| row.protected()) {
        let next = after
            .rows
            .iter()
            .find(|next| next.local_id == row.local_id)
            .ok_or(StoreError::Conflict("protected local review record would be removed"))?;
        conflict_unless(
            next.projection == row.projection
                && next.decision == row.decision
                && next.local_reply_ids == row.local_reply_ids
                && next.enrollment == row.enrollment
                && row.series_id.as_ref().is_none_or(|series| next.series_id.as_ref() == Some(series)),
            "protected local review record would change",
        )?;
    }
    encode_local(&after)?;
    Ok(MergePlan { before: before.clone(), after, summary })
}

fn link_series(state: &mut LocalState, series_id: &str, allow_new_link: bool, summary: &mut MergeSummary) -> StoreResult<()> {
    wire::validate_id(series_id)?;
    if !state.linked(series_id) {
        conflict_unless(allow_new_link, "series must be explicitly linked to this project")?;
        state.series_links.push(series_id.to_owned());
        summary.linked_series = true;
    }
    Ok(())
}

/// Evidence only about a provided sample, not a filesystem permission or a persisted
/// actionable binding. The caller of a future UI must obtain it from a guarded current
/// source sample, and recheck it at confirmation. This planner only changes metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactAnchorSample {
    series_id: String,
    thread_id: String,
    revision: String,
    source: SourceVersion,
}
impl ExactAnchorSample {
    pub fn from_sample(series_id: &str, thread: &Thread, source: &SourceVersion, text: &str) -> StoreResult<Self> {
        wire::validate_id(series_id)?;
        wire::validate_id(&thread.thread_id)?;
        conflict_unless(wire::thread_revision(series_id, thread) == thread.revision, "unverified thread revision")?;
        conflict_unless(
            wire::match_anchor(&thread.anchor, Some(source), text) == wire::AnchorMatch::Exact,
            "sample does not establish the exact unique anchor and source version",
        )?;
        Ok(Self { series_id: series_id.to_owned(), thread_id: thread.thread_id.clone(), revision: thread.revision.clone(), source: source.clone() })
    }
    fn matches(&self, core: &StoredCore) -> bool {
        self.series_id == core.series_id
            && self.thread_id == core.core.thread_id
            && self.revision == core.core.revision
            && core.source.as_ref() == Some(&self.source)
    }
}

fn incoming_core(packet: &wire::ExchangePacket, thread: &Thread) -> StoreResult<StoredCore> {
    let mut core = thread.clone();
    core.replies.clear();
    let source = match &core.anchor.source_sha256 {
        Some(digest) => Some(
            packet
                .source_versions
                .iter()
                .find(|version| version.path == core.anchor.path && &version.sha256 == digest)
                .ok_or(StoreError::Invalid("incoming source tuple missing"))?
                .clone(),
        ),
        None => None,
    };
    Ok(StoredCore { series_id: packet.series_id.clone(), core, source })
}
fn incoming_reply(packet: &wire::ExchangePacket, thread: &Thread, reply: &Reply) -> StoredReply {
    StoredReply { series_id: packet.series_id.clone(), thread_id: thread.thread_id.clone(), reply: reply.clone() }
}

fn retain_core(state: &mut LocalState, record: StoredCore) -> StoreResult<()> {
    if let Some(known) = state.core(&record.core.revision) {
        conflict_unless(*known == record, "known core version has different canonical fields or source tuple")?;
        return Ok(());
    }
    conflict_unless(state.reply(&record.core.revision).is_none(), "revision identity reused by a different entity")?;
    if let Some(source) = &record.source {
        conflict_unless(
            !state
                .cores
                .iter()
                .filter_map(|core| core.source.as_ref())
                .any(|other| other.path == source.path && other.sha256 == source.sha256 && other.byte_len != source.byte_len),
            "same source path/hash was declared with a different byte length",
        )?;
    }
    state.cores.push(record);
    Ok(())
}

fn retain_reply(state: &mut LocalState, record: StoredReply) -> StoreResult<()> {
    if let Some(known) = state.reply(&record.reply.revision) {
        conflict_unless(*known == record, "known reply version has different canonical fields")?;
        return Ok(());
    }
    conflict_unless(state.core(&record.reply.revision).is_none(), "revision identity reused by a different entity")?;
    conflict_unless(
        !state
            .reply_versions
            .iter()
            .any(|known| known.series_id == record.series_id && known.reply.reply_id == record.reply.reply_id && known.thread_id != record.thread_id),
        "reply identity reused across threads in the same series",
    )?;
    state.reply_versions.push(record);
    Ok(())
}

fn canonical_replay(state: &LocalState, packet: &wire::ExchangePacket, receipt: &Receipt) -> StoreResult<bool> {
    let Some(known) =
        state.received.iter().chain(&state.issued).find(|known| known.series_id == receipt.series_id && known.exchange_id == receipt.exchange_id)
    else {
        return Ok(false);
    };
    conflict_unless(known == receipt, "same exchange identifier has a different canonical payload")?;
    // The receipt verifies canonical references (not vector order), and the exact
    // retained content must still agree under every known revision, not a hash alone.
    for thread in &packet.threads {
        let core = incoming_core(packet, thread)?;
        conflict_unless(state.core(&thread.revision) == Some(&core), "replayed core fields or manifest tuple differ")?;
        for reply in &thread.replies {
            let record = incoming_reply(packet, thread, reply);
            conflict_unless(state.reply(&reply.revision) == Some(&record), "replayed reply fields differ")?;
        }
    }
    Ok(true)
}

fn ordered_replies(replies: &[Reply]) -> StoreResult<Vec<&Reply>> {
    let mut pending: Vec<_> = replies.iter().collect();
    pending.sort_unstable_by(|a, b| a.order_hint.cmp(&b.order_hint).then_with(|| a.reply_id.cmp(&b.reply_id)));
    let mut seen = HashSet::new();
    let mut ordered = Vec::new();
    while !pending.is_empty() {
        let next = pending
            .iter()
            .position(|reply| reply.parent_reply_id.as_deref().is_none_or(|parent| seen.contains(parent)))
            .ok_or(StoreError::Invalid("reply graph is unavailable"))?;
        let item = pending.remove(next);
        seen.insert(item.reply_id.as_str());
        ordered.push(item);
    }
    Ok(ordered)
}

fn new_row(series: &str, thread: &Thread, allocator: &mut Allocator) -> StoreResult<LocalRow> {
    let ordered = ordered_replies(&thread.replies)?;
    let mut active = Vec::new();
    let mut projection = Vec::new();
    let mut by_id = HashMap::new();
    for item in ordered {
        let parent = match item.parent_reply_id.as_deref() {
            Some(parent) => Some(*by_id.get(parent).ok_or(StoreError::Invalid("new reply's parent is absent"))? as u64),
            None => None,
        };
        by_id.insert(item.reply_id.as_str(), projection.len());
        projection.push(ProjectedReply { text: item.body.clone(), parent });
        active.push(ActiveReply { reply_id: item.reply_id.clone(), revision: item.revision.clone() });
    }
    allocator.row(
        Projection::from_core(thread, projection),
        None,
        Some(series.to_owned()),
        Some(Enrollment { thread_id: thread.thread_id.clone(), core_revision: thread.revision.clone(), replies: active }),
    )
}

fn held_new_versions(before: &LocalState, thread: &Thread) -> usize {
    usize::from(before.core(&thread.revision).is_none()) + thread.replies.iter().filter(|reply| before.reply(&reply.revision).is_none()).count()
}

// A valid packet can reference a parent whose *active local* version has a deeper
// ancestry than the received variant. Hold that child (and descendants) instead
// of creating a depth-invalid projection or dropping the entire incoming variant.
fn can_append_child(replies: &[ProjectedReply], parent: usize) -> bool {
    let mut current = Some(parent);
    let mut depth = 0;
    while let Some(index) = current {
        if depth == wire::MAX_REPLY_DEPTH {
            return false;
        }
        let Some(reply) = replies.get(index) else { return false };
        current = reply.parent.map(|parent| parent as usize);
        depth += 1;
    }
    true
}

fn update_existing(
    before: &LocalState,
    row: &mut LocalRow,
    incoming: &StoredCore,
    thread: &Thread,
    evidence: &[ExactAnchorSample],
    allocator: &mut Allocator,
    summary: &mut MergeSummary,
) -> StoreResult<()> {
    if row.protected() {
        summary.protected_threads += 1;
        summary.held_versions += held_new_versions(before, thread);
        return Ok(());
    }
    let enrollment = row.enrollment.as_mut().ok_or(StoreError::Invalid("enrolled row not found"))?;
    let prior_core = before.core(&enrollment.core_revision).ok_or(StoreError::Invalid("active core is missing"))?;
    if thread.revision != enrollment.core_revision && before.core(&thread.revision).is_none() {
        // Body/status-only metadata edits may follow a known direct base. A changed
        // proposal, anchor or version needs an exact supplied sample; otherwise the
        // incoming version stays a separate read-only alternative. No source binding
        // or authorization is persisted here even when the sample matches.
        let stable_anchor = prior_core.core.anchor == thread.anchor && prior_core.core.proposal == thread.proposal;
        if thread.base_revision.as_deref() == Some(enrollment.core_revision.as_str())
            && (stable_anchor || evidence.iter().any(|sample| sample.matches(incoming)))
        {
            let replies = std::mem::take(&mut row.projection.replies);
            row.projection = Projection::from_core(thread, replies);
            enrollment.core_revision = thread.revision.clone();
            summary.updated_cores += 1;
        } else {
            summary.held_versions += 1;
        }
    }

    // Active reply updates must keep the same parent and order, and have a direct
    // base. A known old/held revision never automatically becomes active.
    for reply in &thread.replies {
        if let Some(index) = enrollment.replies.iter().position(|active| active.reply_id == reply.reply_id) {
            let active = &mut enrollment.replies[index];
            if active.revision == reply.revision || before.reply(&reply.revision).is_some() {
                continue;
            }
            let prior = before.reply(&active.revision).ok_or(StoreError::Invalid("active reply version is missing"))?;
            if reply.base_revision.as_deref() == Some(active.revision.as_str())
                && reply.parent_reply_id == prior.reply.parent_reply_id
                && reply.order_hint == prior.reply.order_hint
            {
                active.revision = reply.revision.clone();
                row.projection.replies[index].text = reply.body.clone();
                summary.updated_replies += 1;
            } else {
                summary.held_versions += 1;
            }
        }
    }
    // A distinct, new reply ID can be added independently of the core. Preserve the
    // existing display order; append ready siblings by order hint/ID, parent before
    // child. A held/removed parent cannot silently acquire an active child.
    let mut pending = Vec::new();
    for reply in &thread.replies {
        if enrollment.replies.iter().any(|active| active.reply_id == reply.reply_id) {
            continue;
        }
        let known_identity =
            before.reply_versions.iter().any(|known| known.series_id == incoming.series_id && known.reply.reply_id == reply.reply_id);
        let removed = before.reply_tombstones.iter().any(|known| known.series_id == incoming.series_id && known.reply_id == reply.reply_id);
        if known_identity || removed {
            if removed {
                summary.previously_removed += 1;
            }
            if before.reply(&reply.revision).is_none() {
                summary.held_versions += 1;
            }
        } else {
            pending.push(reply);
        }
    }
    pending.sort_unstable_by(|a, b| a.order_hint.cmp(&b.order_hint).then_with(|| a.reply_id.cmp(&b.reply_id)));
    while let Some(index) = pending.iter().position(|reply| {
        reply.parent_reply_id.as_deref().is_none_or(|parent| {
            enrollment
                .replies
                .iter()
                .position(|active| active.reply_id == parent)
                .is_some_and(|index| can_append_child(&row.projection.replies, index))
        })
    }) {
        let reply = pending.remove(index);
        let parent = reply
            .parent_reply_id
            .as_deref()
            .and_then(|parent| enrollment.replies.iter().position(|active| active.reply_id == parent))
            .map(|index| index as u64);
        row.local_reply_ids.push(allocator.take()?);
        row.projection.replies.push(ProjectedReply { text: reply.body.clone(), parent });
        enrollment.replies.push(ActiveReply { reply_id: reply.reply_id.clone(), revision: reply.revision.clone() });
        summary.added_replies += 1;
    }
    summary.held_versions += pending.len();
    Ok(())
}

/// Pure all-or-nothing plan; no I/O, source edit, recovery, ID generation, or local
/// decision. Link/new receipt and all retained alternatives commit together later.
pub fn plan_v2(
    before: &LocalState,
    packet: &wire::ExchangePacket,
    link_new_series: bool,
    evidence: &[ExactAnchorSample],
    ids: IdPool,
) -> StoreResult<MergePlan> {
    encode_local(before)?;
    wire::encode_v2(packet)?;
    require(evidence.len() <= wire::MAX_THREADS, "too many anchor samples")?;
    let receipt = Receipt::from_packet(packet);
    let mut summary = MergeSummary::default();
    if canonical_replay(before, packet, &receipt)? {
        summary.replays = 1;
        return finish(before, before.clone(), summary);
    }
    let mut after = before.clone();
    link_series(&mut after, &packet.series_id, link_new_series, &mut summary)?;
    let mut allocator = ids.allocator(before);

    // Canonical input order makes allocation and append independent of JSON arrays.
    let mut incoming: Vec<_> = packet.threads.iter().collect();
    incoming.sort_unstable_by(|a, b| a.thread_id.cmp(&b.thread_id));
    let mut evidence_ids = HashSet::new();
    for sample in evidence {
        conflict_unless(evidence_ids.insert(&sample.thread_id), "duplicate sample for incoming thread")?;
        let thread =
            incoming.iter().find(|thread| thread.thread_id == sample.thread_id).ok_or(StoreError::Conflict("sample targets an unknown thread"))?;
        conflict_unless(sample.matches(&incoming_core(packet, thread)?), "sample does not match the exact incoming revision")?;
    }
    for thread in incoming {
        let core = incoming_core(packet, thread)?;
        retain_core(&mut after, core.clone())?;
        let mut replies: Vec<_> = thread.replies.iter().collect();
        replies.sort_unstable_by(|a, b| a.reply_id.cmp(&b.reply_id));
        for reply in replies {
            retain_reply(&mut after, incoming_reply(packet, thread, reply))?;
        }
        let identity = Some((packet.series_id.as_str(), thread.thread_id.as_str()));
        if after.removed.iter().any(|row| row.exchange_identity() == identity) {
            summary.previously_removed += 1;
            summary.held_versions += held_new_versions(before, thread);
        } else if let Some(row) = after.rows.iter_mut().find(|row| row.exchange_identity() == identity) {
            update_existing(before, row, &core, thread, evidence, &mut allocator, &mut summary)?;
        } else {
            after.rows.push(new_row(&packet.series_id, thread, &mut allocator)?);
            summary.added_threads += 1;
            summary.added_replies += thread.replies.len();
        }
    }
    after.received.push(receipt);
    summary.receipt_added = true;
    finish(before, after, summary)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegacyCandidate {
    pub digest: String,
    pub local_id: String,
    pub exact: bool,
    pub removed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegacyDisposition {
    Copy,
    Associate { local_id: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegacyChoice {
    pub digest: String,
    pub disposition: LegacyDisposition,
}

fn candidate(record: &Projection, incoming: &LegacyComment) -> bool {
    record.file == incoming.file
        && ((record.start == incoming.start && record.end == incoming.end && record.quote == incoming.quote)
            || (record.text == incoming.text && record.suggestion == incoming.suggestion))
}

/// Candidate discovery is intentionally not identity. No legacy match can authorize
/// replacement, nor is a changed partial match silently skipped by the old merge key.
pub fn legacy_candidates(before: &LocalState, series: &str, records: &[LegacyComment]) -> StoreResult<Vec<LegacyCandidate>> {
    encode_local(before)?;
    wire::validate_id(series)?;
    wire::encode_legacy(records)?;
    let mut candidates = Vec::new();
    for incoming in records {
        let digest = wire::legacy_digest(incoming);
        if before.legacy_aliases.iter().any(|alias| alias.series_id == series && alias.digest == digest) {
            continue;
        }
        for (removed, rows) in [(false, &before.rows), (true, &before.removed)] {
            for row in rows.iter().filter(|row| row.series_id.as_deref().is_none_or(|known| known == series)) {
                if candidate(&row.projection, incoming) {
                    require(candidates.len() < MAX_ALIASES_TOMBSTONES, "too many ambiguous legacy association candidates; select a smaller packet")?;
                    candidates.push(LegacyCandidate {
                        digest: digest.clone(),
                        local_id: row.local_id.clone(),
                        exact: row.projection.portable_legacy() == *incoming,
                        removed,
                    });
                }
            }
        }
    }
    Ok(candidates)
}

/// Require an explicit association or copy for every new legacy fingerprint. Even an
/// association retains the full incoming variant and never mutates an existing row's
/// comment/replies/local decision. Known exact aliases are replay no-ops.
pub fn plan_legacy(
    before: &LocalState,
    series: &str,
    records: &[LegacyComment],
    link_new_series: bool,
    choices: &[LegacyChoice],
    ids: IdPool,
) -> StoreResult<MergePlan> {
    let candidates = legacy_candidates(before, series, records)?;
    require(choices.len() <= records.len(), "too many legacy association choices")?;
    let mut by_digest = HashMap::new();
    for choice in choices {
        wire::validate_digest(&choice.digest)?;
        require(by_digest.insert(choice.digest.as_str(), &choice.disposition).is_none(), "duplicate legacy association choice")?;
    }
    let mut after = before.clone();
    let mut summary = MergeSummary::default();
    link_series(&mut after, series, link_new_series, &mut summary)?;
    let mut allocator = ids.allocator(before);
    // Stable digest order; old records remain in place.
    let mut incoming: Vec<_> = records.iter().map(|record| (wire::legacy_digest(record), record)).collect();
    incoming.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    for (digest, record) in incoming {
        let projection = Projection::from_legacy(record);
        if let Some(alias) = before.legacy_aliases.iter().find(|alias| alias.series_id == series && alias.digest == digest) {
            conflict_unless(alias.record == projection, "legacy fingerprint reused by a different complete record")?;
            summary.replays += 1;
            if before.removed.iter().any(|row| row.local_id == alias.local_id) {
                summary.previously_removed += 1;
            }
            continue;
        }
        let disposition = by_digest.remove(digest.as_str()).ok_or(StoreError::Conflict("legacy record requires an explicit association or copy"))?;
        let local_id = match disposition {
            LegacyDisposition::Copy => {
                let row = allocator.row(projection.clone(), None, Some(series.to_owned()), None)?;
                let id = row.local_id.clone();
                summary.added_threads += 1;
                summary.added_replies += row.projection.replies.len();
                after.rows.push(row);
                id
            }
            LegacyDisposition::Associate { local_id } => {
                conflict_unless(
                    candidates.iter().any(|candidate| candidate.digest == digest && candidate.local_id == *local_id),
                    "legacy association no longer matches a reviewed candidate",
                )?;
                let removed = after.removed.iter().any(|row| row.local_id == *local_id);
                let row = after
                    .rows
                    .iter_mut()
                    .chain(&mut after.removed)
                    .find(|row| row.local_id == *local_id)
                    .ok_or(StoreError::Conflict("legacy association row is missing"))?;
                conflict_unless(row.series_id.as_deref().is_none_or(|linked| linked == series), "legacy row is linked to another series")?;
                row.series_id = Some(series.to_owned());
                summary.legacy_associated += 1;
                if row.projection != projection {
                    summary.held_versions += 1;
                }
                if row.protected() {
                    summary.protected_threads += 1;
                }
                if removed {
                    summary.previously_removed += 1;
                }
                local_id.clone()
            }
        };
        after.legacy_aliases.push(LegacyAlias { series_id: series.to_owned(), digest, local_id, record: projection });
    }
    conflict_unless(by_digest.is_empty(), "legacy association choice did not match a new record")?;
    finish(before, after, summary)
}

/// Explicit metadata-only removal of an unprotected row; retain the complete
/// tombstone and all version/alias/receipt history. No portable deletion command.
pub fn plan_remove_thread(before: &LocalState, local_id: &str) -> StoreResult<MergePlan> {
    encode_local(before)?;
    let mut after = before.clone();
    let index = after.rows.iter().position(|row| row.local_id == local_id).ok_or(StoreError::Conflict("row is absent or already removed"))?;
    conflict_unless(!after.rows[index].protected(), "protected review record cannot be removed")?;
    after.removed.push(after.rows.remove(index));
    finish(before, after, MergeSummary { removed_threads: 1, ..Default::default() })
}

/// Prepare an explicit removal of an enrolled, unprotected leaf reply. Parent
/// removal cannot implicitly reparent/delete children. There is no UI action yet.
pub fn plan_remove_reply(before: &LocalState, local_id: &str, local_reply_id: &str) -> StoreResult<MergePlan> {
    encode_local(before)?;
    let mut after = before.clone();
    let row = after.rows.iter_mut().find(|row| row.local_id == local_id).ok_or(StoreError::Conflict("row is missing"))?;
    conflict_unless(!row.protected(), "protected review reply cannot be removed")?;
    let series = row.series_id.clone().ok_or(StoreError::Conflict("reply is not enrolled in an exchange series"))?;
    let enrollment = row.enrollment.as_mut().ok_or(StoreError::Conflict("reply is not enrolled"))?;
    let index = row.local_reply_ids.iter().position(|id| id == local_reply_id).ok_or(StoreError::Conflict("local reply is missing"))?;
    conflict_unless(
        !row.projection.replies.iter().any(|reply| reply.parent == Some(index as u64)),
        "reply has children; no implicit reparenting or removal",
    )?;
    let active = enrollment.replies.remove(index);
    let local_reply_id = row.local_reply_ids.remove(index);
    row.projection.replies.remove(index);
    for reply in &mut row.projection.replies {
        if let Some(parent) = &mut reply.parent
            && *parent > index as u64
        {
            *parent -= 1;
        }
    }
    after.reply_tombstones.push(ReplyTombstone {
        series_id: series,
        thread_id: enrollment.thread_id.clone(),
        reply_id: active.reply_id,
        revision: active.revision,
        local_reply_id,
    });
    finish(before, after, MergeSummary { removed_replies: 1, ..Default::default() })
}
