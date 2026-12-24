//! Pure outbound v2 issuance. The packet is an explicit preview, not permission to
//! publish a file. A future controller must confirm the exact checked store/source
//! sample, publish the metadata plan first, reload the exact issued receipt, and
//! only then publish the selected packet to a checked no-clobber destination.

use std::collections::BTreeMap;

use super::*;

/// Choose one core and at most one version of each reply identity. Every outgoing
/// reply is named explicitly, including an active reply; no implicit union, latest
/// revision selection, order change or omitted-parent repair.
#[derive(Clone, Copy, Debug)]
pub enum OutboundChoice<'a> {
    /// Explicitly give an unprotected, unenrolled local row (and its existing
    /// replies) new portable identities in the selected series. Preserve local
    /// IDs, projection, parent indexes, aliases and exact asserted source tuple.
    EnrollLocal,
    Versions {
        core_revision: &'a str,
        replies: &'a [ActiveReply],
    },
}

/// Evidence about a *supplied* exact source sample, not authority to read that path
/// or a persisted proof that it is current. The future checked adapter must obtain
/// and revalidate it and its actual dirty state at confirmation.
#[derive(Clone, Copy, Debug)]
pub struct OutboundSample<'a> {
    pub sample: &'a LocalAnchorSample,
    pub unsaved: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct OutboundSelection<'a> {
    pub expected: &'a LocalRow,
    pub choice: OutboundChoice<'a>,
    pub sample: Option<OutboundSample<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct IssueRequest<'a> {
    pub series_id: &'a str,
    pub exchange_id: &'a str,
    pub previous_exchange_id: Option<&'a str>,
    pub link_new_series: bool,
    pub selections: &'a [OutboundSelection<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutboundSourceStatus {
    Detached,
    HistoricalOrUnavailable,
    MatchesSuppliedSample { unsaved: bool },
}

/// A complete version composition kept locally but not sent in this packet.
/// Reply refs are canonical by ID; no bodies or new identity are synthesized.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OutboundComposition {
    pub core_revision: String,
    pub replies: Vec<ActiveReply>,
}

/// Local-only preview data. The portable JSON is encoded **only** from the
/// ExchangePacket below, never from this provenance/omission list or a LocalRow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutboundThreadPreview {
    pub local_id: String,
    pub thread_id: String,
    pub enrolled_now: bool,
    pub previously_removed: bool,
    /// Only a retry may carry a previously removed portable reply. Show that
    /// fact without changing its immutable original packet.
    pub selected_previously_removed_reply_ids: Vec<String>,
    pub source_status: OutboundSourceStatus,
    pub omitted_core_revisions: Vec<String>,
    pub omitted_reply_versions: Vec<ActiveReply>,
    pub omitted_compositions: Vec<OutboundComposition>,
    // The original v1 association records and local-only removed replies remain
    // local. Their omitted identities are shown, not flattened into wire revisions.
    pub local_legacy_digests: Vec<String>,
    pub local_removed_reply_ids: Vec<String>,
}

/// Opaque exact-prior metadata plan plus the complete portable packet for preview.
/// Processing it never writes a file. A retry is an unchanged metadata plan;
/// even that must be checked against the actual fresh pinned store before use.
pub struct IssuePlan {
    publication: MergePlan,
    packet: wire::ExchangePacket,
    receipt: Receipt,
    threads: Vec<OutboundThreadPreview>,
}
impl IssuePlan {
    pub fn before(&self) -> &LocalState {
        self.publication.before()
    }
    pub fn after(&self) -> &LocalState {
        self.publication.after()
    }
    pub fn changed(&self) -> bool {
        self.publication.changed()
    }
    pub fn packet(&self) -> &wire::ExchangePacket {
        &self.packet
    }
    pub fn receipt(&self) -> &Receipt {
        &self.receipt
    }
    pub fn threads(&self) -> &[OutboundThreadPreview] {
        &self.threads
    }
    pub fn summary(&self) -> &MergeSummary {
        self.publication.summary()
    }
    pub fn encoded_preview(&self) -> StoreResult<Vec<u8>> {
        Ok(wire::encode_v2(&self.packet)?)
    }
    /// Commit the exact prior checked state via the existing store publication
    /// boundary. The caller must subsequently reload and reconstruct from this
    /// receipt, not infer that viewing a preview issued or published its packet.
    pub fn into_publication(self) -> (MergePlan, Receipt) {
        (self.publication, self.receipt)
    }
}

fn reserved_ids(state: &LocalState) -> HashSet<String> {
    let mut ids = state.used_ids();
    ids.extend(state.series_links.iter().cloned());
    ids.extend(state.cores.iter().map(|core| core.core.thread_id.clone()));
    ids.extend(state.reply_versions.iter().map(|reply| reply.reply.reply_id.clone()));
    ids.extend(state.received.iter().chain(&state.issued).map(|receipt| receipt.exchange_id.clone()));
    ids
}

fn next_wire_id(allocator: &mut Allocator, reserved: &mut HashSet<String>) -> StoreResult<String> {
    let id = allocator.take()?;
    conflict_unless(reserved.insert(id.clone()), "proposed portable identity already exists")?;
    Ok(id)
}

fn initial_enrollment(
    state: &mut LocalState,
    row_index: usize,
    series: &str,
    allocator: &mut Allocator,
    reserved: &mut HashSet<String>,
) -> StoreResult<Enrollment> {
    let mut row = state.rows[row_index].clone();
    conflict_unless(row.enrollment.is_none() && !row.protected(), "only an unprotected unenrolled local row can be explicitly enrolled")?;
    conflict_unless(row.series_id.as_deref().is_none_or(|known| known == series), "local record belongs to another series")?;
    let thread_id = next_wire_id(allocator, reserved)?;
    // A verified local binding (if any) is copied verbatim into the immutable core;
    // a migrated/unbound quote remains detached. A source sample never creates it
    // implicitly here. Local decisions are deliberately not a shared status input.
    let source = row.local_source.take();
    let mut core = Thread {
        thread_id: thread_id.clone(),
        revision: String::new(),
        base_revision: None,
        anchor: wire::Anchor {
            path: row.projection.file.clone(),
            source_sha256: source.as_ref().map(|version| version.sha256.clone()),
            start_char: row.projection.start,
            end_char: row.projection.end,
            quote: row.projection.quote.clone(),
        },
        body: row.projection.text.clone(),
        proposal: row.projection.suggestion.clone(),
        status: if row.projection.resolved { Status::Resolved } else { Status::Open },
        replies: Vec::new(),
    };
    core.revision = wire::thread_revision(series, &core);
    let mut enrollment = Enrollment { thread_id: thread_id.clone(), core_revision: core.revision.clone(), replies: Vec::new() };
    let record = StoredCore { series_id: series.to_owned(), core, source };
    validate::core_record(&record)?;
    merge::retain_core(state, record)?;
    for (index, projected) in row.projection.replies.iter().enumerate() {
        let reply_id = next_wire_id(allocator, reserved)?;
        // Raw local migration and the local store validator ensure these indexes
        // refer to a preceding reply, so allocate in the exact display order.
        let parent_reply_id = projected.parent.map(|parent| enrollment.replies[parent as usize].reply_id.clone());
        let mut reply = Reply {
            reply_id: reply_id.clone(),
            parent_reply_id,
            revision: String::new(),
            base_revision: None,
            order_hint: index as u64,
            body: projected.text.clone(),
        };
        reply.revision = wire::reply_revision(series, &thread_id, &reply);
        enrollment.replies.push(ActiveReply { reply_id, revision: reply.revision.clone() });
        merge::retain_reply(state, StoredReply { series_id: series.to_owned(), thread_id: thread_id.clone(), reply })?;
    }
    // Enrollment itself records provenance via the original stable local row and
    // reply IDs. No separate copy or replacement of local feedback is performed.
    row.series_id = Some(series.to_owned());
    row.enrollment = Some(enrollment.clone());
    state.rows[row_index] = row;
    Ok(enrollment)
}

fn selected_core<'a>(state: &'a LocalState, series: &str, thread_id: &str, revision: &str) -> StoreResult<&'a StoredCore> {
    wire::validate_digest(revision)?;
    let core = state.core(revision).ok_or(StoreError::Conflict("selected core revision is not retained"))?;
    conflict_unless(core.series_id == series && core.core.thread_id == thread_id, "selected core belongs to another series or thread")?;
    Ok(core)
}

fn source_status(core: &StoredCore, supplied: Option<OutboundSample<'_>>) -> StoreResult<OutboundSourceStatus> {
    match (core.source.as_ref(), supplied) {
        (None, None) => Ok(OutboundSourceStatus::Detached),
        (Some(_), None) => Ok(OutboundSourceStatus::HistoricalOrUnavailable),
        (Some(version), Some(evidence)) => {
            conflict_unless(
                evidence.sample.anchor() == &core.core.anchor && evidence.sample.version() == version,
                "supplied anchor sample does not match the exact selected source tuple; refresh the preview",
            )?;
            Ok(OutboundSourceStatus::MatchesSuppliedSample { unsaved: evidence.unsaved })
        }
        (None, Some(_)) => Err(StoreError::Conflict("a detached outgoing anchor cannot acquire a source version by issuance")),
    }
}

fn composition(core_revision: &str, replies: &[ActiveReply]) -> OutboundComposition {
    let mut replies = replies.to_vec();
    replies.sort_unstable_by(|a, b| a.reply_id.cmp(&b.reply_id));
    OutboundComposition { core_revision: core_revision.to_owned(), replies }
}

fn omitted_compositions(state: &LocalState, row: &LocalRow, series: &str, thread: &Thread) -> Vec<OutboundComposition> {
    let selected_replies: Vec<_> =
        thread.replies.iter().map(|reply| ActiveReply { reply_id: reply.reply_id.clone(), revision: reply.revision.clone() }).collect();
    let selected = composition(&thread.revision, &selected_replies);
    let mut known = HashSet::new();
    if let Some(active) = &row.enrollment {
        known.insert(composition(&active.core_revision, &active.replies));
    }
    for retained in state.retained_variants.iter().filter(|variant| variant.local_id == row.local_id && variant.series_id == series) {
        known.insert(composition(&retained.enrollment.core_revision, &retained.enrollment.replies));
    }
    for receipt in state.received.iter().chain(&state.issued).filter(|receipt| receipt.series_id == series) {
        for retained in receipt.threads.iter().filter(|item| item.thread_id == thread.thread_id) {
            known.insert(composition(&retained.core_revision, &retained.replies));
        }
    }
    known.remove(&selected);
    let mut omitted: Vec<_> = known.into_iter().collect();
    omitted.sort_unstable_by(|a, b| {
        a.core_revision.cmp(&b.core_revision).then_with(|| {
            a.replies.iter().map(|reply| (&reply.reply_id, &reply.revision)).cmp(b.replies.iter().map(|reply| (&reply.reply_id, &reply.revision)))
        })
    });
    omitted
}

fn preview_thread(
    state: &LocalState,
    row: &LocalRow,
    series: &str,
    thread: &Thread,
    status: OutboundSourceStatus,
    enrolled_now: bool,
) -> OutboundThreadPreview {
    let mut omitted_core_revisions: Vec<_> = state
        .cores
        .iter()
        .filter(|record| record.series_id == series && record.core.thread_id == thread.thread_id && record.core.revision != thread.revision)
        .map(|record| record.core.revision.clone())
        .collect();
    omitted_core_revisions.sort_unstable();
    let selected: HashSet<_> = thread.replies.iter().map(|reply| reply.revision.as_str()).collect();
    let mut omitted_reply_versions: Vec<_> = state
        .reply_versions
        .iter()
        .filter(|record| record.series_id == series && record.thread_id == thread.thread_id && !selected.contains(record.reply.revision.as_str()))
        .map(|record| ActiveReply { reply_id: record.reply.reply_id.clone(), revision: record.reply.revision.clone() })
        .collect();
    omitted_reply_versions.sort_unstable_by(|a, b| a.reply_id.cmp(&b.reply_id).then_with(|| a.revision.cmp(&b.revision)));
    let mut local_legacy_digests: Vec<_> =
        state.legacy_aliases.iter().filter(|alias| alias.local_id == row.local_id).map(|alias| alias.digest.clone()).collect();
    local_legacy_digests.sort_unstable();
    let mut local_removed_reply_ids: Vec<_> = state
        .local_reply_tombstones
        .iter()
        .filter(|tombstone| tombstone.local_id == row.local_id)
        .map(|tombstone| tombstone.local_reply_id.clone())
        .collect();
    local_removed_reply_ids.sort_unstable();
    let selected_previously_removed_reply_ids = thread
        .replies
        .iter()
        .filter(|reply| {
            state
                .reply_tombstones
                .iter()
                .any(|removed| removed.series_id == series && removed.thread_id == thread.thread_id && removed.reply_id == reply.reply_id)
        })
        .map(|reply| reply.reply_id.clone())
        .collect();
    OutboundThreadPreview {
        local_id: row.local_id.clone(),
        thread_id: thread.thread_id.clone(),
        enrolled_now,
        previously_removed: state.removed.iter().any(|removed| removed.local_id == row.local_id),
        selected_previously_removed_reply_ids,
        source_status: status,
        omitted_core_revisions,
        omitted_reply_versions,
        omitted_compositions: omitted_compositions(state, row, series, thread),
        local_legacy_digests,
        local_removed_reply_ids,
    }
}

fn chosen_thread(
    state: &LocalState,
    series: &str,
    enrollment: &Enrollment,
    revision: &str,
    replies: &[ActiveReply],
) -> StoreResult<(Thread, Option<SourceVersion>)> {
    let core = selected_core(state, series, &enrollment.thread_id, revision)?;
    let mut thread = core.core.clone();
    let mut seen = HashSet::new();
    for selected in replies {
        wire::validate_id(&selected.reply_id)?;
        wire::validate_digest(&selected.revision)?;
        conflict_unless(seen.insert(selected.reply_id.as_str()), "choose only one revision of each outgoing reply")?;
        conflict_unless(
            !state.reply_tombstones.iter().any(|removed| removed.series_id == series && removed.reply_id == selected.reply_id),
            "a locally removed reply cannot be selected for new issuance; retry its original receipt explicitly",
        )?;
        let stored = state.reply(&selected.revision).ok_or(StoreError::Conflict("selected reply revision is not retained"))?;
        conflict_unless(
            stored.series_id == series && stored.thread_id == thread.thread_id && stored.reply.reply_id == selected.reply_id,
            "selected reply does not belong to this exact thread and identity",
        )?;
        thread.replies.push(stored.reply.clone());
    }
    thread.replies.sort_unstable_by(|a, b| a.reply_id.cmp(&b.reply_id));
    // The packet codec rejects a missing selected parent, duplicate identity,
    // foreign base, cycles and excessive depth. Never synthesize a reply/parent.
    Ok((thread, core.source.clone()))
}

/// Plan a new issuance from exact selected records/variants, or reject reuse of
/// an issued ID with different canonical content. Existing local records and all
/// retained alternatives are preserved. No implicit series transfer is allowed.
pub fn plan_issue(before: &LocalState, request: IssueRequest<'_>, ids: IdPool) -> StoreResult<IssuePlan> {
    encode_local(before)?;
    wire::validate_id(request.series_id)?;
    wire::validate_id(request.exchange_id)?;
    require(!request.selections.is_empty() && request.selections.len() <= wire::MAX_THREADS, "choose a bounded nonempty set of outgoing threads")?;
    let known_issued = before.issued.iter().find(|known| known.series_id == request.series_id && known.exchange_id == request.exchange_id);
    conflict_unless(
        !before.received.iter().any(|known| known.series_id == request.series_id && known.exchange_id == request.exchange_id),
        "a received exchange ID cannot be used for issuance",
    )?;
    if let Some(previous) = request.previous_exchange_id {
        wire::validate_id(previous)?;
        conflict_unless(previous != request.exchange_id, "an exchange cannot follow itself")?;
        conflict_unless(
            before.issued.iter().chain(&before.received).any(|known| known.series_id == request.series_id && known.exchange_id == previous),
            "outbound predecessor must be a known receipt in the selected series",
        )?;
    }
    let mut reserved = reserved_ids(before);
    let mut after = before.clone();
    let mut summary = MergeSummary::default();
    if !before.linked(request.series_id) {
        conflict_unless(request.link_new_series, "explicitly link a series before issuing feedback")?;
        conflict_unless(reserved.insert(request.series_id.to_owned()), "proposed new series identity already exists")?;
        after.series_links.push(request.series_id.to_owned());
        summary.linked_series = true;
    }
    if known_issued.is_none() {
        require(before.issued.len() + before.received.len() < MAX_RECEIPTS, "local receipt limit exceeded")?;
        conflict_unless(reserved.insert(request.exchange_id.to_owned()), "proposed new exchange identity already exists")?;
    }
    // Validate exact snapshots, count before cloning/minting any new versions,
    // and allocate in canonical local-ID order (not in UI list order).
    let mut selections = Vec::new();
    let mut chosen_rows = HashSet::new();
    let mut reply_count = 0;
    let mut new_versions = 0;
    for selection in request.selections {
        let row = selection.expected;
        wire::validate_id(&row.local_id)?;
        conflict_unless(chosen_rows.insert(row.local_id.as_str()), "choose each outgoing local row once")?;
        let index = before
            .rows
            .iter()
            .position(|current| current.local_id == row.local_id)
            .ok_or(StoreError::Conflict("selected local row is absent or removed"))?;
        conflict_unless(before.rows[index] == *row, "selected local row changed; refresh the exact outgoing preview")?;
        conflict_unless(row.series_id.as_deref().is_none_or(|known| known == request.series_id), "selected row belongs to another series")?;
        let count = match selection.choice {
            OutboundChoice::EnrollLocal => {
                conflict_unless(row.enrollment.is_none() && !row.protected(), "explicit enrollment requires an unprotected unenrolled local row")?;
                new_versions += 1 + row.projection.replies.len();
                row.projection.replies.len()
            }
            OutboundChoice::Versions { replies, .. } => {
                conflict_unless(row.enrollment.is_some(), "explicitly enroll the local row before choosing portable revisions")?;
                replies.len()
            }
        };
        require(count <= wire::MAX_REPLIES_PER_THREAD, "outgoing thread exceeds its reply limit")?;
        reply_count += count;
        require(reply_count <= wire::MAX_REPLIES, "outgoing packet exceeds its aggregate reply limit")?;
        selections.push((index, selection));
    }
    require(before.cores.len() + before.reply_versions.len() + new_versions <= MAX_VERSIONS, "local version limit exceeded")?;
    selections.sort_unstable_by(|a, b| a.1.expected.local_id.cmp(&b.1.expected.local_id));
    let mut allocator = ids.allocator(before);
    let mut threads = Vec::new();
    let mut previews = Vec::new();
    let mut manifest = BTreeMap::<(String, String), SourceVersion>::new();
    for (index, selection) in selections {
        let enrolled_now = matches!(selection.choice, OutboundChoice::EnrollLocal);
        let enrollment = if enrolled_now {
            initial_enrollment(&mut after, index, request.series_id, &mut allocator, &mut reserved)?
        } else {
            after.rows[index].enrollment.clone().ok_or(StoreError::Invalid("selected portable enrollment is missing"))?
        };
        let (revision, replies) = match selection.choice {
            OutboundChoice::EnrollLocal => (enrollment.core_revision.as_str(), enrollment.replies.as_slice()),
            OutboundChoice::Versions { core_revision, replies } => (core_revision, replies),
        };
        let (thread, source) = chosen_thread(&after, request.series_id, &enrollment, revision, replies)?;
        let core = selected_core(&after, request.series_id, &enrollment.thread_id, revision)?;
        let status = source_status(core, selection.sample)?;
        if let Some(version) = source {
            let key = (version.path.clone(), version.sha256.clone());
            if let Some(known) = manifest.insert(key, version.clone()) {
                conflict_unless(known == version, "outgoing source tuple conflict")?;
            }
        }
        previews.push(preview_thread(&after, &after.rows[index], request.series_id, &thread, status, enrolled_now));
        threads.push(thread);
    }
    threads.sort_unstable_by(|a, b| a.thread_id.cmp(&b.thread_id));
    previews.sort_unstable_by(|a, b| a.thread_id.cmp(&b.thread_id));
    let mut packet = wire::ExchangePacket {
        format: wire::FORMAT.into(),
        version: wire::VERSION,
        series_id: request.series_id.to_owned(),
        exchange_id: request.exchange_id.to_owned(),
        previous_exchange_id: request.previous_exchange_id.map(str::to_owned),
        manifest_sha256: String::new(),
        payload_sha256: String::new(),
        source_versions: manifest.into_values().collect(),
        threads,
    };
    packet.manifest_sha256 = wire::manifest_digest(&packet.source_versions);
    packet.payload_sha256 = wire::payload_digest(&packet);
    wire::encode_v2(&packet)?;
    let receipt = Receipt::from_packet(&packet);
    // A new receipt must be enough to reconstruct byte-identical canonical wire
    // content. No separate payload file or source bytes live in local state.
    conflict_unless(validate::packet_for_receipt(&after, &receipt)? == packet, "outgoing receipt does not exactly reconstruct its packet")?;
    if let Some(known) = known_issued {
        conflict_unless(
            after == *before && *known == receipt && validate::packet_for_receipt(before, known)? == packet,
            "same issued exchange ID has different content; use a new ID after explicit confirmation",
        )?;
        summary.replays = 1;
    } else {
        after.issued.push(receipt.clone());
        summary.receipt_added = true;
    }
    let publication = merge::finish(before, after, summary)?;
    Ok(IssuePlan { publication, packet, receipt, threads: previews })
}

/// Explicit retry of a verified immutable issued receipt. Even if its originating
/// row or reply has since been edited/removed, reconstruct the identical packet,
/// not the current projection. Replays do not resurrect records or mint an ID.
pub fn plan_retry_issue(before: &LocalState, expected: &Receipt) -> StoreResult<IssuePlan> {
    encode_local(before)?;
    let receipt = before
        .issued
        .iter()
        .find(|known| known.series_id == expected.series_id && known.exchange_id == expected.exchange_id)
        .ok_or(StoreError::Conflict("the selected receipt is not a known issued packet"))?;
    conflict_unless(receipt == expected, "issued receipt changed; reopen the exact checked receipt")?;
    let packet = validate::packet_for_receipt(before, receipt)?;
    let mut previews = Vec::new();
    for thread in &packet.threads {
        let row = before
            .all_rows()
            .find(|row| row.exchange_identity() == Some((packet.series_id.as_str(), thread.thread_id.as_str())))
            .ok_or(StoreError::Invalid("issued thread has no retained local provenance"))?;
        let core = selected_core(before, &packet.series_id, &thread.thread_id, &thread.revision)?;
        previews.push(preview_thread(before, row, &packet.series_id, thread, source_status(core, None)?, false));
    }
    let publication = merge::finish(before, before.clone(), MergeSummary { replays: 1, ..Default::default() })?;
    Ok(IssuePlan { publication, packet, receipt: receipt.clone(), threads: previews })
}

#[cfg(test)]
mod tests;
