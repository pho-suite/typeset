use std::collections::{BTreeMap, HashMap, HashSet};

use super::*;

fn projection(record: &Projection, decision: Option<LocalDecision>) -> StoreResult<()> {
    // Validate one logical record at a time: portable duplicate rejection must not
    // erase or reject distinct identical existing local comments during migration.
    wire::validate_legacy(&[record.portable_legacy()])?;
    if let Some(decision) = decision {
        require(
            record.suggestion.is_some() && record.resolved == (decision != LocalDecision::Pending),
            "malformed local review decision; refusing to erase it",
        )?;
    }
    Ok(())
}

pub(super) fn legacy_local(records: &[LegacyLocalRecord]) -> StoreResult<()> {
    require(records.len() <= wire::MAX_THREADS, "legacy store exceeds its row limit")?;
    let mut replies = 0;
    for record in records {
        projection(&record.projection, record.decision)?;
        replies += record.projection.replies.len();
        require(replies <= wire::MAX_REPLIES, "legacy store exceeds its aggregate reply limit")?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Owner<'a> {
    series: &'a str,
    thread: &'a str,
    reply: Option<&'a str>,
}
struct Node<'a> {
    owner: Owner<'a>,
    base: Option<&'a str>,
}

fn revision_graph(nodes: &HashMap<&str, Node<'_>>) -> StoreResult<()> {
    // Unknown ancestry is not proof of succession. Known links must remain on the
    // same entity; follow the bounded retained graph to reject self/cyclic links.
    let mut done = HashSet::new();
    for &start in nodes.keys() {
        let mut visited = HashSet::new();
        let mut current = start;
        while !done.contains(current) {
            require(visited.insert(current), "cyclic retained revision lineage")?;
            let Some(node) = nodes.get(current) else { break };
            let Some(base) = node.base else { break };
            let Some(parent) = nodes.get(base) else { break };
            require(parent.owner == node.owner, "retained base revision belongs to another entity")?;
            current = base;
        }
        done.extend(visited);
    }
    Ok(())
}

pub(super) fn core_record(record: &StoredCore) -> StoreResult<()> {
    let core = &record.core;
    wire::validate_id(&record.series_id)?;
    wire::validate_id(&core.thread_id)?;
    wire::validate_revision(&core.revision, core.base_revision.as_deref())?;
    wire::validate_anchor(&core.anchor)?;
    wire::validate_body(&core.body)?;
    if let Some(proposal) = &core.proposal {
        wire::validate_text(proposal)?;
    }
    require(core.replies.is_empty(), "stored core must not embed reply records")?;
    require(wire::thread_revision(&record.series_id, core) == core.revision, "stored core fingerprint mismatch")?;
    match (core.anchor.source_sha256.as_deref(), &record.source) {
        (None, None) => (),
        (Some(digest), Some(source)) => {
            wire::validate_source(source)?;
            require(
                source.path == core.anchor.path
                    && source.sha256 == digest
                    && core.anchor.start_char.checked_add(core.anchor.quote.len() as u64).is_some_and(|minimum| minimum <= source.byte_len),
                "stored core source tuple does not match its anchor",
            )?;
        }
        _ => return Err(StoreError::Invalid("stored source tuple is missing or unreferenced")),
    }
    Ok(())
}

fn reply_record(record: &StoredReply) -> StoreResult<()> {
    let reply = &record.reply;
    wire::validate_id(&record.series_id)?;
    wire::validate_id(&record.thread_id)?;
    wire::validate_id(&reply.reply_id)?;
    wire::validate_revision(&reply.revision, reply.base_revision.as_deref())?;
    wire::validate_body(&reply.body)?;
    if let Some(parent) = &reply.parent_reply_id {
        wire::validate_id(parent)?;
        require(parent != &reply.reply_id, "stored reply cannot be its own parent")?;
    }
    require(wire::reply_revision(&record.series_id, &record.thread_id, reply) == reply.revision, "stored reply fingerprint mismatch")
}

/// Reconstruct the exact canonical packet composition retained by a receipt. This is
/// metadata only; source bytes were never stored or reconstructed.
pub(super) fn packet_for_receipt(state: &LocalState, receipt: &Receipt) -> StoreResult<wire::ExchangePacket> {
    let mut manifest = BTreeMap::<(&str, &str), &SourceVersion>::new();
    let mut threads = Vec::with_capacity(receipt.threads.len());
    let mut total_replies = 0;
    for item in &receipt.threads {
        let record = state.core(&item.core_revision).ok_or(StoreError::Invalid("receipt references an unknown core revision"))?;
        require(record.series_id == receipt.series_id && record.core.thread_id == item.thread_id, "receipt core identity mismatch")?;
        if let Some(source) = &record.source {
            if let Some(known) = manifest.insert((&source.path, &source.sha256), source) {
                require(known.byte_len == source.byte_len, "receipt source tuple length mismatch")?;
            }
        }
        let mut thread = record.core.clone();
        total_replies += item.replies.len();
        require(total_replies <= wire::MAX_REPLIES, "receipt exceeds its aggregate reply limit")?;
        for item_reply in &item.replies {
            let reply = state.reply(&item_reply.revision).ok_or(StoreError::Invalid("receipt references an unknown reply revision"))?;
            require(
                reply.series_id == receipt.series_id && reply.thread_id == item.thread_id && reply.reply.reply_id == item_reply.reply_id,
                "receipt reply identity mismatch",
            )?;
            thread.replies.push(reply.reply.clone());
        }
        threads.push(thread);
    }
    let packet = wire::ExchangePacket {
        format: wire::FORMAT.into(),
        version: wire::VERSION,
        series_id: receipt.series_id.clone(),
        exchange_id: receipt.exchange_id.clone(),
        previous_exchange_id: receipt.previous_exchange_id.clone(),
        manifest_sha256: receipt.manifest_sha256.clone(),
        payload_sha256: receipt.payload_sha256.clone(),
        source_versions: manifest.into_values().cloned().collect(),
        threads,
    };
    wire::encode_v2(&packet)?;
    require(Receipt::from_packet(&packet) == *receipt, "receipt references must be canonical and exact")?;
    Ok(packet)
}

fn active_projection(state: &LocalState, row: &LocalRow) -> StoreResult<()> {
    let Some(enrollment) = &row.enrollment else { return Ok(()) };
    let series = row.series_id.as_deref().ok_or(StoreError::Invalid("enrolled row has no series link"))?;
    let stored = state.core(&enrollment.core_revision).ok_or(StoreError::Invalid("active core revision is missing"))?;
    require(stored.series_id == series && stored.core.thread_id == enrollment.thread_id, "active core identity mismatch")?;
    require(enrollment.replies.len() == row.projection.replies.len(), "active reply projection count mismatch")?;
    let mut projected = Vec::new();
    let mut active_ids = HashMap::new();
    for (index, active) in enrollment.replies.iter().enumerate() {
        let stored_reply = state.reply(&active.revision).ok_or(StoreError::Invalid("active reply revision is missing"))?;
        require(
            stored_reply.series_id == series && stored_reply.thread_id == enrollment.thread_id && stored_reply.reply.reply_id == active.reply_id,
            "active reply identity mismatch",
        )?;
        let parent = match stored_reply.reply.parent_reply_id.as_deref() {
            Some(parent) => Some(*active_ids.get(parent).ok_or(StoreError::Invalid("active reply has missing/forward parent"))? as u64),
            None => None,
        };
        require(active_ids.insert(active.reply_id.as_str(), index).is_none(), "duplicate active reply identity")?;
        projected.push(ProjectedReply { text: stored_reply.reply.body.clone(), parent });
    }
    let mut expected = Projection::from_core(&stored.core, projected);
    if row.protected() {
        // The exact resolved projection belongs to the local decision, independent
        // of the shared feedback status in the immutable portable version.
        expected.resolved = row.projection.resolved;
    }
    require(expected == row.projection, "local row does not exactly project its active versions")
}

pub(super) fn state(state: &LocalState) -> StoreResult<()> {
    require(state.local_format == LOCAL_FORMAT && state.version == LOCAL_VERSION, "unsupported local review envelope")?;
    require(state.root.is_absolute() && state.root.to_str().is_some(), "invalid private project root discriminator")?;
    require(state.rows.len() + state.removed.len() <= wire::MAX_THREADS, "local row/tombstone limit exceeded")?;
    require(state.series_links.len() <= wire::MAX_THREADS, "local series link limit exceeded")?;
    require(state.cores.len() + state.reply_versions.len() <= MAX_VERSIONS, "local version limit exceeded")?;
    require(state.received.len() + state.issued.len() <= MAX_RECEIPTS, "local receipt limit exceeded")?;
    require(
        state.legacy_aliases.len() + state.removed.len() + state.reply_tombstones.len() <= MAX_ALIASES_TOMBSTONES,
        "local alias/tombstone limit exceeded",
    )?;

    let mut links = HashSet::new();
    for series in &state.series_links {
        wire::validate_id(series)?;
        require(links.insert(series.as_str()), "duplicate local series link")?;
    }
    let mut local_ids = HashSet::new();
    let mut row_ids = HashMap::new();
    let mut enrolled = HashMap::new();
    let mut total_replies = 0;
    for row in state.all_rows() {
        wire::validate_id(&row.local_id)?;
        require(local_ids.insert(row.local_id.as_str()), "duplicate local thread identifier")?;
        row_ids.insert(row.local_id.as_str(), row);
        projection(&row.projection, row.decision)?;
        require(row.local_reply_ids.len() == row.projection.replies.len(), "local reply identity count mismatch")?;
        total_replies += row.projection.replies.len();
        require(total_replies <= wire::MAX_REPLIES, "local aggregate reply limit exceeded")?;
        for id in &row.local_reply_ids {
            wire::validate_id(id)?;
            require(local_ids.insert(id.as_str()), "duplicate local reply identifier")?;
        }
        if let Some(series) = &row.series_id {
            require(links.contains(series.as_str()), "row refers to an unlinked series")?;
        }
        if let Some(enrollment) = &row.enrollment {
            let series = row.series_id.as_deref().ok_or(StoreError::Invalid("enrolled row has no linked series"))?;
            wire::validate_id(&enrollment.thread_id)?;
            require(enrolled.insert((series, enrollment.thread_id.as_str()), row).is_none(), "duplicate enrolled thread identity")?;
        }
    }
    require(!state.removed.iter().any(LocalRow::protected), "protected review record was removed")?;

    let mut revisions = HashMap::new();
    let mut source_lengths = HashMap::new();
    for record in &state.cores {
        core_record(record)?;
        let owner = Owner { series: &record.series_id, thread: &record.core.thread_id, reply: None };
        require(enrolled.contains_key(&(owner.series, owner.thread)), "stored core belongs to an unknown local thread")?;
        require(
            revisions.insert(record.core.revision.as_str(), Node { owner, base: record.core.base_revision.as_deref() }).is_none(),
            "duplicate retained revision fingerprint",
        )?;
        if let Some(source) = &record.source {
            if let Some(earlier) = source_lengths.insert((source.path.as_str(), source.sha256.as_str()), source.byte_len) {
                require(earlier == source.byte_len, "same source path/hash has conflicting byte lengths")?;
            }
        }
    }
    let mut reply_owners = HashMap::new();
    for record in &state.reply_versions {
        reply_record(record)?;
        let owner = Owner { series: &record.series_id, thread: &record.thread_id, reply: Some(&record.reply.reply_id) };
        require(enrolled.contains_key(&(owner.series, owner.thread)), "stored reply belongs to an unknown local thread")?;
        if let Some(prior) = reply_owners.insert((owner.series, record.reply.reply_id.as_str()), owner.thread) {
            require(prior == owner.thread, "reply identity reused across threads in one series")?;
        }
        require(
            revisions.insert(record.reply.revision.as_str(), Node { owner, base: record.reply.base_revision.as_deref() }).is_none(),
            "duplicate retained revision fingerprint",
        )?;
    }
    for record in &state.reply_versions {
        if let Some(parent) = record.reply.parent_reply_id.as_deref() {
            require(
                reply_owners.get(&(record.series_id.as_str(), parent)) == Some(&record.thread_id.as_str()),
                "stored reply parent is absent or foreign",
            )?;
        }
    }
    revision_graph(&revisions)?;

    let mut referenced = HashSet::new();
    for row in state.all_rows() {
        active_projection(state, row)?;
        if let Some(active) = &row.enrollment {
            referenced.insert(active.core_revision.as_str());
            referenced.extend(active.replies.iter().map(|reply| reply.revision.as_str()));
        }
    }
    let mut removed_replies = HashSet::new();
    for tombstone in &state.reply_tombstones {
        referenced.insert(tombstone.revision.as_str());
        wire::validate_id(&tombstone.local_reply_id)?;
        require(local_ids.insert(&tombstone.local_reply_id), "tombstoned local reply identity reused")?;
        require(removed_replies.insert((tombstone.series_id.as_str(), tombstone.reply_id.as_str())), "duplicate reply tombstone")?;
        let record = state.reply(&tombstone.revision).ok_or(StoreError::Invalid("tombstone references missing reply version"))?;
        require(
            record.series_id == tombstone.series_id && record.thread_id == tombstone.thread_id && record.reply.reply_id == tombstone.reply_id,
            "reply tombstone identity mismatch",
        )?;
        let row = enrolled
            .get(&(tombstone.series_id.as_str(), tombstone.thread_id.as_str()))
            .ok_or(StoreError::Invalid("reply tombstone thread is missing"))?;
        require(
            row.enrollment.as_ref().is_some_and(|active| active.replies.iter().all(|reply| reply.reply_id != tombstone.reply_id)),
            "a tombstoned reply must not be active",
        )?;
    }
    let mut exchanges = HashSet::new();
    for receipt in state.received.iter().chain(&state.issued) {
        require(links.contains(receipt.series_id.as_str()), "receipt refers to an unlinked series")?;
        require(exchanges.insert((receipt.series_id.as_str(), receipt.exchange_id.as_str())), "exchange ID reused in retained receipts")?;
        packet_for_receipt(state, receipt)?;
        for thread in &receipt.threads {
            referenced.insert(thread.core_revision.as_str());
            referenced.extend(thread.replies.iter().map(|reply| reply.revision.as_str()));
        }
    }
    // Retain known historical ancestry of active/receipted versions, but refuse
    // orphan variants with no owning projection, tombstone, receipt or lineage.
    let mut pending: Vec<_> = referenced.iter().copied().collect();
    while let Some(current) = pending.pop() {
        if let Some(base) = revisions.get(current).and_then(|node| node.base)
            && revisions.contains_key(base)
            && referenced.insert(base)
        {
            pending.push(base);
        }
    }
    require(referenced.len() == revisions.len(), "orphan retained review revision")?;
    let mut aliases = HashSet::new();
    for alias in &state.legacy_aliases {
        require(links.contains(alias.series_id.as_str()), "legacy alias refers to an unlinked series")?;
        wire::validate_digest(&alias.digest)?;
        require(aliases.insert((alias.series_id.as_str(), alias.digest.as_str())), "duplicate legacy fingerprint alias")?;
        projection(&alias.record, None)?;
        require(wire::legacy_digest(&alias.record.portable_legacy()) == alias.digest, "legacy alias fingerprint mismatch")?;
        let row = row_ids.get(alias.local_id.as_str()).ok_or(StoreError::Invalid("legacy alias has no retained row"))?;
        require(row.series_id.as_deref() == Some(alias.series_id.as_str()), "legacy alias belongs to another series")?;
    }
    Ok(())
}
