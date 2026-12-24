use super::*;

fn id(value: u64) -> String {
    format!("{value:032x}")
}
fn pool(first: u64, count: usize) -> IdPool {
    IdPool::from_ids((first..first + count as u64).map(id).collect()).unwrap()
}
fn empty() -> LocalState {
    LocalState::empty(Path::new(env!("CARGO_MANIFEST_DIR")).join("synthetic-issuance-private-root"))
}
fn draft(body: &str, sample: Option<LocalAnchorSample>) -> LocalDraft {
    LocalDraft {
        file: "main.tex".into(),
        start: 6,
        end: 13,
        quote: "Results".into(),
        text: body.into(),
        suggestion: Some("Replacement".into()),
        sample,
    }
}
fn sample() -> LocalAnchorSample {
    LocalAnchorSample::from_sample("main.tex", 6, 13, "Results", "Intro\nResults\nprivate suffix").unwrap()
}
fn enrol<'a>(row: &'a LocalRow, sample: Option<OutboundSample<'a>>) -> OutboundSelection<'a> {
    OutboundSelection { expected: row, choice: OutboundChoice::EnrollLocal, sample }
}
fn versions(row: &LocalRow) -> OutboundSelection<'_> {
    let active = row.enrollment.as_ref().unwrap();
    OutboundSelection {
        expected: row,
        choice: OutboundChoice::Versions { core_revision: &active.core_revision, replies: &active.replies },
        sample: None,
    }
}
fn issue(
    before: &LocalState,
    series: u64,
    exchange: u64,
    previous: Option<u64>,
    selections: &[OutboundSelection<'_>],
    ids: IdPool,
) -> StoreResult<IssuePlan> {
    plan_issue(
        before,
        IssueRequest {
            series_id: &id(series),
            exchange_id: &id(exchange),
            previous_exchange_id: previous.map(id).as_deref(),
            link_new_series: true,
            selections,
        },
        ids,
    )
}
fn with_nested_replies() -> LocalState {
    let before = plan_add_local(&empty(), &[draft("local feedback", Some(sample()))], pool(1, 1)).unwrap();
    let first = plan_add_local_reply(before.after(), &before.after().rows()[0], None, "root reply", pool(2, 1)).unwrap();
    let row = &first.after().rows()[0];
    plan_add_local_reply(first.after(), row, Some(&row.local_reply_ids[0]), "child reply", pool(3, 1)).unwrap().after().clone()
}
fn issued_nested() -> (LocalState, Receipt, wire::ExchangePacket, Vec<u8>) {
    let before = with_nested_replies();
    let plan = issue(&before, 100, 101, None, &[enrol(&before.rows()[0], None)], pool(200, 3)).unwrap();
    (plan.after().clone(), plan.receipt().clone(), plan.packet().clone(), plan.encoded_preview().unwrap())
}

#[test]
fn review_exchange_issuance_enrolls_explicit_local_row_with_exact_nested_identity_and_privacy() {
    let before = with_nested_replies();
    let original = before.rows()[0].clone();
    let old_bytes = encode_local(&before).unwrap();
    let source = sample();
    let chosen = enrol(&original, Some(OutboundSample { sample: &source, unsaved: true }));
    let plan = issue(&before, 100, 101, None, &[chosen], pool(200, 3)).unwrap();
    assert!(plan.changed() && plan.summary().linked_series && plan.summary().receipt_added);
    assert_eq!(plan.before(), &before);
    assert_eq!(encode_local(&before).unwrap(), old_bytes);
    let after = plan.after();
    let row = &after.rows()[0];
    assert_eq!(
        (row.local_id.as_str(), &row.local_reply_ids, &row.projection, row.decision),
        (original.local_id.as_str(), &original.local_reply_ids, &original.projection, None)
    );
    assert_eq!(row.source_version(after), original.local_source.as_ref());
    assert!(row.local_source.is_none()); // exact tuple transferred, not fabricated
    let active = row.enrollment.as_ref().unwrap();
    assert_eq!(active.thread_id, id(200));
    assert_eq!(active.replies[0].reply_id, id(201));
    assert_eq!(active.replies[1].reply_id, id(202));
    assert_eq!(after.issued(), std::slice::from_ref(plan.receipt()));
    assert!(after.received().is_empty());
    assert_eq!(validate::packet_for_receipt(after, plan.receipt()).unwrap(), *plan.packet());
    let packet = plan.packet();
    let thread = &packet.threads[0];
    assert_eq!(thread.anchor, *source.anchor());
    assert_eq!(packet.source_versions, vec![source.version().clone()]);
    assert_eq!(thread.replies[0].parent_reply_id, None);
    assert_eq!(thread.replies[1].parent_reply_id.as_deref(), Some(id(201).as_str()));
    assert_eq!((thread.replies[0].order_hint, thread.replies[1].order_hint), (0, 1));
    assert_eq!(thread.status, Status::Open);
    assert!(plan.threads()[0].enrolled_now);
    assert_eq!(plan.threads()[0].source_status, OutboundSourceStatus::MatchesSuppliedSample { unsaved: true });
    assert!(plan.threads()[0].omitted_compositions.is_empty());
    let bytes = plan.encoded_preview().unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    for private in [
        "synthetic-issuance-private-root",
        "private suffix",
        "\"decision\"",
        "\"local_id\"",
        "\"local_source\"",
        "\"local_reopened\"",
        "\"unsaved\"",
        "\"root\"",
    ] {
        assert!(!text.contains(private), "unselected private metadata in portable packet: {private}");
    }
    assert!(!text.contains(&original.local_id));
    assert!(original.local_reply_ids.iter().all(|id| !text.contains(id)));
    assert_eq!(wire::decode(&bytes).unwrap(), wire::DecodedPacket::V2(packet.clone()));
    let (publication, receipt) = plan.into_publication();
    assert_eq!(publication.before(), &before);
    let persisted = encode_local(publication.after()).unwrap();
    let StoreContents::Versioned(reopened) = decode_local(&persisted, publication.after().root()).unwrap() else {
        panic!("expected exact issued state")
    };
    assert_eq!(plan_retry_issue(&reopened, &receipt).unwrap().encoded_preview().unwrap(), bytes);
}

#[test]
fn review_exchange_issuance_detached_and_historical_samples_never_fabricate_versions() {
    let supplied = sample();
    let before = plan_add_local(&empty(), &[draft("detached", None), draft("bound", Some(supplied.clone()))], pool(1, 2)).unwrap().after().clone();
    let mismatch = LocalAnchorSample::from_sample("main.tex", 6, 13, "Results", "Intro\nResults\nchanged").unwrap();
    assert!(
        issue(&before, 100, 101, None, &[enrol(&before.rows()[0], Some(OutboundSample { sample: &supplied, unsaved: false }))], pool(200, 1))
            .is_err()
    );
    assert!(
        issue(&before, 100, 101, None, &[enrol(&before.rows()[1], Some(OutboundSample { sample: &mismatch, unsaved: true }))], pool(200, 1)).is_err()
    );
    let plan = issue(&before, 100, 101, None, &[enrol(&before.rows()[1], None), enrol(&before.rows()[0], None)], pool(200, 2)).unwrap();
    assert_eq!(plan.packet().source_versions, vec![supplied.version().clone()]);
    assert_eq!(plan.packet().threads[0].anchor.source_sha256, None);
    assert_eq!(plan.packet().threads[1].anchor.source_sha256.as_deref(), Some(supplied.version().sha256.as_str()));
    assert_eq!(plan.threads()[0].source_status, OutboundSourceStatus::Detached);
    assert_eq!(plan.threads()[1].source_status, OutboundSourceStatus::HistoricalOrUnavailable);
    // UI row order is not wire or ID allocation order.
    let reordered = issue(&before, 100, 101, None, &[enrol(&before.rows()[0], None), enrol(&before.rows()[1], None)], pool(200, 2)).unwrap();
    assert_eq!(reordered.after(), plan.after());
    assert_eq!(reordered.encoded_preview().unwrap(), plan.encoded_preview().unwrap());
    let identical = plan_add_local(&empty(), &[draft("identical", None), draft("identical", None)], pool(10, 2)).unwrap();
    let unprotected = identical.after();
    let resolved = plan_edit_core(unprotected, &unprotected.rows()[0], &CoreEdit { status: Some(Status::Resolved), ..Default::default() }).unwrap();
    let state = resolved.after();
    let two = issue(state, 100, 101, None, &[enrol(&state.rows()[0], None), enrol(&state.rows()[1], None)], pool(200, 2)).unwrap();
    assert_eq!(two.packet().threads.len(), 2);
    assert_eq!(two.packet().threads[0].body, two.packet().threads[1].body);
    assert_ne!(two.packet().threads[0].thread_id, two.packet().threads[1].thread_id);
    assert_eq!(two.packet().threads[0].status, Status::Resolved); // intentional shared status, no local decision
    assert_eq!(two.packet().threads[1].status, Status::Open);
    assert!(two.after().rows().iter().all(|row| row.decision.is_none()));
    // v2 is limited to supported project source kinds, not every local review file.
    let mut unsupported = draft("markdown feedback", None);
    unsupported.file = "notes.md".into();
    let state = plan_add_local(&empty(), &[unsupported], pool(1, 1)).unwrap();
    assert!(issue(state.after(), 100, 101, None, &[enrol(&state.after().rows()[0], None)], pool(200, 1)).is_err());
}

#[test]
fn review_exchange_issuance_explicit_series_and_stale_selection_id_collision_guards() {
    let before = with_nested_replies();
    let row = &before.rows()[0];
    let selected = [enrol(row, None)];
    assert!(
        plan_issue(
            &before,
            IssueRequest { series_id: &id(100), exchange_id: &id(101), previous_exchange_id: None, link_new_series: false, selections: &selected },
            pool(200, 3)
        )
        .is_err()
    );
    assert!(issue(&before, 100, 101, None, &[], pool(200, 3)).is_err());
    assert!(issue(&before, 100, 101, None, &[selected[0], selected[0]], pool(200, 3)).is_err());
    assert!(issue(&before, 100, 100, None, &selected, pool(200, 3)).is_err());
    assert!(issue(&before, 1, 101, None, &selected, pool(200, 3)).is_err()); // private local ID as new series
    assert!(issue(&before, 100, 1, None, &selected, pool(200, 3)).is_err()); // private local ID as new exchange
    assert!(issue(&before, 100, 101, Some(999), &selected, pool(200, 3)).is_err());
    assert!(issue(&before, 100, 101, None, &selected, pool(1, 3)).is_err());
    assert!(issue(&before, 100, 101, None, &selected, pool(200, 2)).is_err());
    let changed = plan_edit_core(&before, row, &CoreEdit { body: Some("changed local feedback".into()), ..Default::default() }).unwrap();
    assert!(issue(changed.after(), 100, 101, None, &selected, pool(200, 3)).is_err());
    let enrolled = issue(&before, 100, 101, None, &selected, pool(200, 3)).unwrap();
    assert!(issue(enrolled.after(), 999, 102, None, &[versions(&enrolled.after().rows()[0])], pool(300, 0)).is_err());
    assert!(issue(enrolled.after(), 100, 102, None, &[enrol(&enrolled.after().rows()[0], None)], pool(300, 3)).is_err());
    let another = plan_add_local(enrolled.after(), &[draft("another", None)], pool(300, 1)).unwrap();
    assert!(issue(another.after(), 100, 102, None, &[enrol(&another.after().rows()[1], None)], pool(200, 1)).is_err()); // existing portable thread ID
    assert!(issue(another.after(), 100, 102, None, &[enrol(&another.after().rows()[1], None)], pool(201, 1)).is_err()); // existing portable reply ID
    assert!(before.issued().is_empty() && before.series_links().is_empty());
}

#[test]
fn review_exchange_issuance_checked_variant_selection_previews_all_omissions_without_mutating_lineage() {
    let (issued, _, first_packet, _) = issued_nested();
    let old_enrollment = issued.rows()[0].enrollment.clone().unwrap();
    let edit = plan_edit_core(&issued, &issued.rows()[0], &CoreEdit { body: Some("new core".into()), ..Default::default() }).unwrap();
    let edited_row = &edit.after().rows()[0];
    let reply_edit = plan_edit_local_reply(edit.after(), edited_row, &edited_row.local_reply_ids[0], "new root reply").unwrap();
    let row = &reply_edit.after().rows()[0];
    let new_reply = plan_add_local_reply(reply_edit.after(), row, None, "new sibling", pool(300, 2)).unwrap();
    let state = new_reply.after();
    let original = state.clone();
    let active = state.rows()[0].enrollment.as_ref().unwrap();
    let selected = OutboundSelection {
        expected: &state.rows()[0],
        choice: OutboundChoice::Versions { core_revision: &old_enrollment.core_revision, replies: &old_enrollment.replies },
        sample: None,
    };
    let plan = issue(state, 100, 102, Some(101), &[selected], pool(400, 0)).unwrap();
    assert_eq!(plan.packet().threads, first_packet.threads);
    assert_eq!(plan.packet().source_versions, first_packet.source_versions);
    assert_eq!(plan.threads()[0].omitted_core_revisions, vec![active.core_revision.clone()]);
    assert!(plan.threads()[0].omitted_reply_versions.contains(&active.replies[0]));
    assert!(plan.threads()[0].omitted_reply_versions.contains(&active.replies[2]));
    assert!(plan.threads()[0].omitted_compositions.contains(&composition(&active.core_revision, &active.replies)));
    assert!(!plan.threads()[0].omitted_compositions.contains(&composition(&old_enrollment.core_revision, &old_enrollment.replies)));
    let mut expected = original.clone();
    expected.issued.push(plan.receipt().clone());
    assert_eq!(*plan.after(), expected);
    assert_eq!(*state, original);

    // One explicit parent-only variant is legal and the omitted child is listed;
    // choosing the child alone is invalid rather than silently fabricating parent.
    let subset =
        OutboundSelection { choice: OutboundChoice::Versions { core_revision: &active.core_revision, replies: &active.replies[..1] }, ..selected };
    let subset_plan = issue(state, 100, 103, Some(101), &[subset], pool(400, 0)).unwrap();
    assert_eq!(subset_plan.packet().threads[0].replies.len(), 1);
    assert!(subset_plan.threads()[0].omitted_reply_versions.contains(&active.replies[1]));
    let missing_parent =
        OutboundSelection { choice: OutboundChoice::Versions { core_revision: &active.core_revision, replies: &active.replies[1..2] }, ..selected };
    assert!(issue(state, 100, 103, Some(101), &[missing_parent], pool(400, 0)).is_err());
    let duplicate = [active.replies[0].clone(), old_enrollment.replies[0].clone()];
    let duplicated = OutboundSelection { choice: OutboundChoice::Versions { core_revision: &active.core_revision, replies: &duplicate }, ..selected };
    assert!(issue(state, 100, 103, Some(101), &[duplicated], pool(400, 0)).is_err());
}

#[test]
fn review_exchange_issuance_received_and_local_protected_decisions_never_affect_shared_packet() {
    let (_, _, packet, _) = issued_nested();
    let received = plan_v2(&empty(), &packet, true, &[], pool(1, 12)).unwrap();
    let state = received.after();
    assert!(issue(state, 100, 101, None, &[versions(&state.rows()[0])], pool(400, 0)).is_err());
    assert!(plan_retry_issue(state, &state.received()[0]).is_err());
    for decision in [LocalDecision::Pending, LocalDecision::Accepted, LocalDecision::Rejected] {
        let mut protected = state.clone();
        protected.rows[0].decision = Some(decision);
        protected.rows[0].projection.resolved = decision != LocalDecision::Pending;
        let old = protected.clone();
        let plan = issue(&protected, 100, 102, Some(101), &[versions(&protected.rows()[0])], pool(400, 0)).unwrap();
        assert_eq!(plan.packet().threads, packet.threads);
        assert_eq!(plan.packet().threads[0].status, Status::Open);
        assert_eq!(plan.after().rows(), old.rows());
        assert_eq!(plan.after().cores(), old.cores());
        assert_eq!(plan.after().reply_versions(), old.reply_versions());
        let mut expected = old;
        expected.issued.push(plan.receipt().clone());
        assert_eq!(*plan.after(), expected);
        let json = String::from_utf8(plan.encoded_preview().unwrap()).unwrap();
        assert!(!json.contains("\"decision\""));
    }
    let local = with_nested_replies();
    let marker = plan_decision(&local, &local.rows()[0], DecisionAction::RejectProposal).unwrap();
    assert!(issue(marker.after(), 100, 102, None, &[enrol(&marker.after().rows()[0], None)], pool(200, 3)).is_err());
    assert_eq!(marker.after_row().decision, Some(LocalDecision::Rejected));
    // Reopening a previously shared resolved feedback is a local projection only.
    let mut resolved = packet;
    resolved.exchange_id = id(103);
    resolved.threads[0].status = Status::Resolved;
    resolved.threads[0].revision = wire::thread_revision(&resolved.series_id, &resolved.threads[0]);
    resolved.payload_sha256 = wire::payload_digest(&resolved);
    let received = plan_v2(&empty(), &resolved, true, &[], pool(1, 12)).unwrap();
    let mut reopened = received.after().clone();
    reopened.rows[0].local_reopened = true;
    reopened.rows[0].projection.resolved = false;
    let plan = issue(&reopened, 100, 104, Some(103), &[versions(&reopened.rows()[0])], pool(400, 0)).unwrap();
    assert_eq!(plan.packet().threads[0].status, Status::Resolved);
    assert_eq!(plan.after().rows(), reopened.rows());
}

#[test]
fn review_exchange_issuance_receipt_replay_collision_and_retry_after_removal() {
    let (state, receipt, packet, bytes) = issued_nested();
    let row = &state.rows()[0];
    let active = row.enrollment.as_ref().unwrap();
    let mut reversed = active.replies.clone();
    reversed.reverse();
    let selection = OutboundSelection {
        expected: row,
        choice: OutboundChoice::Versions { core_revision: &active.core_revision, replies: &reversed },
        sample: None,
    };
    let same = issue(&state, 100, 101, None, &[selection], pool(400, 0)).unwrap();
    assert!(!same.changed() && same.summary().replays == 1 && !same.summary().receipt_added);
    assert_eq!(same.encoded_preview().unwrap(), bytes);
    assert_eq!(same.after(), &state);
    let different =
        OutboundSelection { choice: OutboundChoice::Versions { core_revision: &active.core_revision, replies: &reversed[1..] }, ..selection };
    assert!(issue(&state, 100, 101, None, &[different], pool(400, 0)).is_err());
    let newer = issue(&state, 100, 102, Some(101), &[selection], pool(400, 0)).unwrap();
    assert!(newer.changed() && newer.summary().receipt_added);
    assert_eq!(newer.packet().threads, packet.threads);
    assert_eq!(newer.packet().previous_exchange_id.as_deref(), Some(id(101).as_str()));
    assert_ne!(newer.packet().payload_sha256, packet.payload_sha256);
    assert_eq!(plan_retry_issue(newer.after(), newer.receipt()).unwrap().encoded_preview().unwrap(), newer.encoded_preview().unwrap());
    let mut altered = receipt.clone();
    altered.payload_sha256 = "f".repeat(64);
    assert!(plan_retry_issue(&state, &altered).is_err());
    let removed_reply = plan_remove_reply(&state, row, &row.local_reply_ids[1]).unwrap();
    let removed_row = &removed_reply.after().rows()[0];
    let removed_selection = OutboundSelection { expected: removed_row, ..selection };
    assert!(issue(removed_reply.after(), 100, 103, Some(101), &[removed_selection], pool(400, 0)).is_err());
    let retry = plan_retry_issue(removed_reply.after(), &receipt).unwrap();
    assert!(!retry.changed());
    assert_eq!(retry.encoded_preview().unwrap(), bytes);
    assert_eq!(retry.after().reply_tombstones(), removed_reply.after().reply_tombstones());
    assert_eq!(retry.threads()[0].selected_previously_removed_reply_ids, vec![id(202)]);
    let removed = plan_remove_thread(removed_reply.after(), removed_row).unwrap();
    let retry = plan_retry_issue(removed.after(), &receipt).unwrap();
    assert!(retry.threads()[0].previously_removed);
    assert!(retry.after().rows().is_empty());
    assert_eq!(retry.encoded_preview().unwrap(), bytes);
    assert_eq!(retry.after(), removed.after());
}

#[test]
fn review_exchange_issuance_foreign_thread_revision_and_local_legacy_alias_are_not_flattened() {
    let before = with_nested_replies();
    let record = before.rows()[0].projection.portable_legacy();
    let digest = wire::legacy_digest(&record);
    let alias = plan_legacy(
        &before,
        &id(100),
        &[record],
        true,
        &[LegacyChoice { digest: digest.clone(), disposition: LegacyDisposition::Associate { local_id: before.rows()[0].local_id.clone() } }],
        pool(250, 0),
    )
    .unwrap();
    let original = alias.after();
    let added = plan_add_local(original, &[draft("second", None)], pool(300, 1)).unwrap();
    let state = added.after();
    let plan = issue(state, 100, 101, None, &[enrol(&state.rows()[0], None), enrol(&state.rows()[1], None)], pool(400, 4)).unwrap();
    assert_eq!(plan.after().legacy_aliases(), original.legacy_aliases());
    assert_eq!(plan.threads()[0].local_legacy_digests, vec![digest]);
    let packet = plan.packet();
    assert_eq!(packet.threads.len(), 2);
    let state = plan.after();
    let row0 = &state.rows()[0];
    let row1 = &state.rows()[1];
    let active0 = row0.enrollment.as_ref().unwrap();
    let active1 = row1.enrollment.as_ref().unwrap();
    let bad_core =
        OutboundSelection { expected: row0, choice: OutboundChoice::Versions { core_revision: &active1.core_revision, replies: &[] }, sample: None };
    let bad_reply = OutboundSelection {
        expected: row1,
        choice: OutboundChoice::Versions { core_revision: &active1.core_revision, replies: &active0.replies },
        sample: None,
    };
    assert!(issue(state, 100, 102, Some(101), &[bad_core], pool(500, 0)).is_err());
    assert!(issue(state, 100, 102, Some(101), &[bad_reply], pool(500, 0)).is_err());
}

#[test]
fn review_exchange_issuance_capped_receipts_and_encoded_envelope_fail_whole_plan() {
    let (mut state, _, _, _) = issued_nested();
    for number in 0..MAX_RECEIPTS - 1 {
        let mut packet = wire::ExchangePacket {
            format: wire::FORMAT.into(),
            version: wire::VERSION,
            series_id: id(100),
            exchange_id: id(10_000 + number as u64),
            previous_exchange_id: None,
            manifest_sha256: wire::manifest_digest(&[]),
            payload_sha256: String::new(),
            source_versions: Vec::new(),
            threads: Vec::new(),
        };
        packet.payload_sha256 = wire::payload_digest(&packet);
        state.received.push(Receipt::from_packet(&packet));
    }
    let exact = encode_local(&state).unwrap();
    assert!(matches!(
        issue(&state, 100, 102, Some(101), &[versions(&state.rows()[0])], pool(400, 0)),
        Err(StoreError::Invalid("local receipt limit exceeded"))
    ));
    assert_eq!(encode_local(&state).unwrap(), exact);
    // Exact retry at capacity still works, because no second receipt is added.
    assert!(!plan_retry_issue(&state, &state.issued()[0]).unwrap().changed());
    let long = "x".repeat(11_900);
    let drafts: Vec<_> = (0..40).map(|_| draft(&long, None)).collect();
    let before = plan_add_local(&empty(), &drafts, pool(1, 40)).unwrap().after().clone();
    let exact = encode_local(&before).unwrap();
    let chosen: Vec<_> = before.rows().iter().map(|row| enrol(row, None)).collect();
    // 40x11.9k body fits the wire packet, but adding enrolled versions and receipt
    // to the existing local projections exceeds the encoded envelope cap.
    assert!(issue(&before, 100, 101, None, &chosen, pool(200, 40)).is_err());
    assert_eq!(encode_local(&before).unwrap(), exact);
    assert!(before.issued().is_empty());
    assert!(before.rows().iter().all(|row| row.enrollment.is_none()));
}

#[test]
fn review_exchange_issuance_retains_historical_source_version_after_reanchor_and_local_reply_tombstone() {
    let before = with_nested_replies();
    let original_child = before.rows()[0].local_reply_ids[1].clone();
    let local_removed = plan_remove_reply(&before, &before.rows()[0], &original_child).unwrap();
    let state = local_removed.after();
    let plan = issue(state, 100, 101, None, &[enrol(&state.rows()[0], None)], pool(200, 2)).unwrap();
    assert_eq!(plan.after().local_reply_tombstones(), state.local_reply_tombstones());
    assert_eq!(plan.threads()[0].local_removed_reply_ids, vec![original_child]);
    let old_thread = plan.packet().threads[0].clone();
    assert_eq!(old_thread.replies.len(), 1);
    let later_sample = LocalAnchorSample::from_sample("main.tex", 6, 13, "Results", "Intro\nResults\nchanged length").unwrap();
    let reanchored = plan_reanchor(plan.after(), &plan.after().rows()[0], &later_sample).unwrap();
    let state = reanchored.after();
    let active = state.rows()[0].enrollment.as_ref().unwrap();
    let historical = OutboundSelection {
        expected: &state.rows()[0],
        choice: OutboundChoice::Versions { core_revision: &old_thread.revision, replies: &active.replies },
        sample: None,
    };
    let old = issue(state, 100, 102, Some(101), &[historical], pool(400, 0)).unwrap();
    assert_eq!(old.packet().source_versions, plan.packet().source_versions);
    assert_eq!(old.threads()[0].source_status, OutboundSourceStatus::HistoricalOrUnavailable);
    let wrong = OutboundSelection { sample: Some(OutboundSample { sample: &later_sample, unsaved: false }), ..historical };
    assert!(issue(state, 100, 102, Some(101), &[wrong], pool(400, 0)).is_err());
    let current = OutboundSelection { sample: Some(OutboundSample { sample: &later_sample, unsaved: true }), ..versions(&state.rows()[0]) };
    let current = issue(state, 100, 103, Some(101), &[current], pool(400, 0)).unwrap();
    assert_eq!(current.packet().source_versions, vec![later_sample.version().clone()]);
    assert_eq!(current.threads()[0].source_status, OutboundSourceStatus::MatchesSuppliedSample { unsaved: true });
    assert!(current.threads()[0].omitted_core_revisions.contains(&old_thread.revision));
    assert!(current.after().local_reply_tombstones().iter().all(|tomb| state.local_reply_tombstones().contains(tomb)));
    assert_eq!(plan_retry_issue(current.after(), plan.receipt()).unwrap().packet(), plan.packet());
}
