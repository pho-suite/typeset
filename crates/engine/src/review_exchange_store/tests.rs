use super::*;
use crate::Session;
use serde_json::{Value, json};
use std::fs;

fn id(value: u64) -> String {
    format!("{value:032x}")
}
fn pool(first: u64, count: usize) -> IdPool {
    IdPool::from_ids((first..first + count as u64).map(id).collect()).unwrap()
}
fn empty() -> LocalState {
    LocalState::empty(Path::new(env!("CARGO_MANIFEST_DIR")).join("synthetic-project"))
}
fn golden() -> wire::ExchangePacket {
    let design = include_str!("../../../../docs/REVIEW-EXCHANGE.en.md");
    let value = design.split_once("```json\n").unwrap().1.split_once("\n```").unwrap().0;
    let wire::DecodedPacket::V2(packet) = wire::decode(value.as_bytes()).unwrap() else { panic!("expected v2") };
    packet
}
fn seal(packet: &mut wire::ExchangePacket) {
    packet.manifest_sha256 = wire::manifest_digest(&packet.source_versions);
    for thread in &mut packet.threads {
        thread.revision = wire::thread_revision(&packet.series_id, thread);
        for reply in &mut thread.replies {
            reply.revision = wire::reply_revision(&packet.series_id, &thread.thread_id, reply);
        }
    }
    packet.payload_sha256 = wire::payload_digest(packet);
}
fn next_exchange(packet: &mut wire::ExchangePacket, number: u64) {
    packet.previous_exchange_id = Some(packet.exchange_id.clone());
    packet.exchange_id = id(number);
}
fn reply(number: u64, parent: Option<String>, order: u64) -> Reply {
    Reply {
        reply_id: id(number),
        parent_reply_id: parent,
        revision: String::new(),
        base_revision: None,
        order_hint: order,
        body: format!("reply {number}"),
    }
}
fn first() -> (LocalState, wire::ExchangePacket) {
    let packet = golden();
    let plan = plan_v2(&empty(), &packet, true, &[], pool(1, 8)).unwrap();
    (plan.after().clone(), packet)
}
fn raw_record() -> Value {
    json!({
        "file":"main.tex", "start":0, "end":1, "quote":"x", "text":"local feedback", "resolved":false,
        "suggestion":"y", "replies":["first", {"text":"child", "parent":0}]
    })
}
fn legacy_records(raw: &[u8], root: &Path) -> Vec<LegacyLocalRecord> {
    let StoreContents::Legacy(records) = decode_local(raw, root).unwrap() else { panic!("expected raw local v1") };
    records
}

#[test]
fn review_exchange_store_raw_legacy_migration_preserves_duplicates_decisions_order_and_ids() {
    let root = empty().root;
    let original = raw_record();
    let mut pending = original.clone();
    pending["decision"] = json!("pending");
    let mut accepted = original.clone();
    accepted["decision"] = json!("accepted");
    accepted["resolved"] = json!(true);
    let mut rejected = accepted.clone();
    rejected["decision"] = json!("rejected");
    let raw = serde_json::to_vec(&json!([original.clone(), original, pending, accepted, rejected])).unwrap();
    let records = legacy_records(&raw, &root);
    assert_eq!(records[0], records[1]);
    let (next, _) = migrate(root.clone(), &records, pool(1, 16)).unwrap();
    assert_eq!(next.rows().len(), 5);
    for (local, original) in next.rows().iter().zip(&records) {
        assert_eq!(local.projection, original.projection);
        assert_eq!(local.decision, original.decision);
        assert_eq!(local.local_reply_ids.len(), 2);
        assert_eq!(local.projection.replies[1].parent, Some(0));
        assert!(local.enrollment.is_none() && local.series_id.is_none());
        assert!(local.local_source.is_none() && !local.local_reopened);
    }
    assert_ne!(next.rows()[0].local_id, next.rows()[1].local_id);
    assert_ne!(next.rows()[0].local_reply_ids, next.rows()[1].local_reply_ids);
    assert_eq!(next.rows()[2].decision, Some(LocalDecision::Pending));
    assert_eq!(next.rows()[3].decision, Some(LocalDecision::Accepted));
    assert_eq!(next.rows()[4].decision, Some(LocalDecision::Rejected));
    let encoded = encode_local(&next).unwrap();
    assert!(serde_json::from_slice::<Vec<Value>>(&encoded).is_err(), "older bare-list readers must refuse the object");
    assert_eq!(decode_local(&encoded, &root).unwrap(), StoreContents::Versioned(Box::new(next)));
    assert!(decode_local(&encoded, &root.join("other")).is_err());
    assert!(migrate(root, &records, pool(1, 2)).is_err(), "ID exhaustion cannot produce a partial upgrade");
}

#[test]
fn review_exchange_store_malformed_raw_and_versioned_objects_fail_closed() {
    let root = empty().root;
    for (field, value) in [
        ("text", json!(" ")),
        ("file", json!("../outside.tex")),
        ("quote", json!("")),
        ("decision", json!("accepted")), // terminal decision but unresolved
        ("decision", json!({"pending": null})),
        ("extra", json!(true)),
    ] {
        let mut record = raw_record();
        record[field] = value;
        assert!(decode_local(&serde_json::to_vec(&json!([record])).unwrap(), &root).is_err());
    }
    let mut record = raw_record();
    record["replies"][1]["parent"] = json!(1);
    assert!(decode_local(&serde_json::to_vec(&json!([record])).unwrap(), &root).is_err());
    let mut record = raw_record();
    record["replies"][1] = json!(["child", 0]);
    assert!(decode_local(&serde_json::to_vec(&json!([record])).unwrap(), &root).is_err());
    let raw = serde_json::to_string(&raw_record()).unwrap().replacen(
        "\"text\":\"local feedback\"",
        "\"text\":\"local feedback\",\"text\":\"local feedback\"",
        1,
    );
    assert!(decode_local(format!("[{raw}]").as_bytes(), &root).is_err());
    assert!(decode_local(b"{\"version\":1,\"comments\":[]}", &root).is_err());
    assert!(decode_local(&vec![b' '; wire::MAX_PACKET_BYTES + 1], &root).is_err());

    let (state, _) = first();
    let original = serde_json::to_value(&state).unwrap();
    for mutate in [
        |v: &mut Value| {
            v["unknown"] = json!(true);
        },
        |v: &mut Value| {
            v["rows"][0].as_object_mut().unwrap().remove("decision");
        },
        |v: &mut Value| {
            v["rows"][0]["projection"]["replies"][0].as_object_mut().unwrap().remove("parent");
        },
        |v: &mut Value| {
            v["rows"][0]["projection"]["text"] = json!("changed without revision");
        },
        |v: &mut Value| {
            v["rows"][0]["local_reply_ids"] = json!([]);
        },
        |v: &mut Value| {
            v["received"][0]["threads"][0]["core_revision"] = json!("0".repeat(64));
        },
        |v: &mut Value| {
            v["cores"][0]["source"]["byte_len"] = json!(99);
        },
        |v: &mut Value| {
            v["rows"][0]["enrollment"] = json!([]);
        },
        |v: &mut Value| {
            v["rows"][0]["projection"]["replies"][0] = json!(["Will review.", null]);
        },
        |v: &mut Value| {
            v["version"] = json!(3);
        },
    ] {
        let mut value = original.clone();
        mutate(&mut value);
        assert!(decode_local(&serde_json::to_vec(&value).unwrap(), state.root()).is_err());
    }
}

#[test]
fn review_exchange_store_replay_idempotence_canonical_and_receipt_conflict() {
    let packet = golden();
    let blank = empty();
    assert!(plan_v2(&blank, &packet, false, &[], pool(1, 8)).is_err());
    assert!(blank.rows().is_empty() && blank.received().is_empty());
    let mut multiple = packet.clone();
    multiple.threads[0].replies.push(reply(13, None, 1));
    seal(&mut multiple);
    let plan = plan_v2(&blank, &multiple, true, &[], pool(1, 8)).unwrap();
    assert_eq!(plan.summary().added_threads, 1);
    assert_eq!(plan.summary().added_replies, 2);
    let state = plan.after().clone();
    let mut reordered = multiple.clone();
    reordered.threads[0].replies.reverse();
    let replay = plan_v2(&state, &reordered, false, &[], pool(20, 0)).unwrap();
    assert!(!replay.changed());
    assert_eq!(replay.summary().replays, 1);
    let mut forgery = multiple.clone();
    forgery.threads[0].body = "different payload".into();
    seal(&mut forgery);
    assert!(plan_v2(&state, &forgery, false, &[], pool(20, 8)).is_err());
    let mut later = multiple.clone();
    next_exchange(&mut later, 98);
    seal(&mut later);
    let next = plan_v2(&state, &later, false, &[], pool(20, 0)).unwrap();
    assert!(next.summary().receipt_added);
    assert_eq!(next.after().rows(), state.rows());
    assert_eq!(next.after().cores(), state.cores());
    assert_eq!(next.after().reply_versions(), state.reply_versions());
    assert_eq!(next.after().received().len(), 2);
    assert_eq!(validate::packet_for_receipt(next.after(), &next.after().received()[1]).unwrap().payload_sha256, later.payload_sha256);
}

#[test]
fn review_exchange_store_direct_base_and_independent_new_replies_preserve_existing_order() {
    let (state, mut packet) = first();
    let original = state.rows()[0].clone();
    next_exchange(&mut packet, 100);
    let thread = &mut packet.threads[0];
    thread.base_revision = Some(thread.revision.clone());
    thread.body = "Reviewed result".into();
    thread.status = Status::Resolved;
    thread.replies[0].base_revision = Some(thread.replies[0].revision.clone());
    thread.replies[0].body = "Updated first reply".into();
    // Child sorts earlier than the new parent, which must still be inserted first.
    thread.replies.push(reply(101, None, 10));
    thread.replies.push(reply(102, Some(id(101)), 0));
    thread.replies.push(reply(100, None, 10));
    seal(&mut packet);
    let plan = plan_v2(&state, &packet, false, &[], pool(20, 8)).unwrap();
    let row = &plan.after().rows()[0];
    assert_eq!(row.local_id, original.local_id);
    assert_eq!(row.local_reply_ids[0], original.local_reply_ids[0]);
    assert_eq!(row.projection.text, "Reviewed result");
    assert!(row.projection.resolved);
    assert_eq!(row.projection.replies[0].text, "Updated first reply");
    assert_eq!(
        row.projection.replies.iter().map(|r| (r.text.as_str(), r.parent)).collect::<Vec<_>>(),
        [("Updated first reply", None), ("reply 100", None), ("reply 101", None), ("reply 102", Some(2))]
    );
    assert_eq!(plan.summary().updated_cores, 1);
    assert_eq!(plan.summary().updated_replies, 1);
    assert_eq!(plan.summary().added_replies, 3);
    assert_eq!(plan.after().cores().len(), 2);
    assert_eq!(plan.after().reply_versions().len(), 5);
    assert_eq!(plan.after().received().len(), 2);
}

#[test]
fn review_exchange_store_divergent_core_and_reply_variants_held_new_reply_independent() {
    let (state, mut packet) = first();
    let previous = packet.clone();
    next_exchange(&mut packet, 200);
    let thread = &mut packet.threads[0];
    thread.base_revision = Some("a".repeat(64));
    thread.body = "Divergent status".into();
    thread.status = Status::Resolved;
    thread.replies[0].base_revision = Some(thread.replies[0].revision.clone());
    thread.replies[0].order_hint = 99; // immutable order changed despite direct base
    thread.replies[0].body = "conflicting reply".into();
    thread.replies.push(reply(201, Some(thread.replies[0].reply_id.clone()), 1));
    seal(&mut packet);
    let plan = plan_v2(&state, &packet, false, &[], pool(20, 8)).unwrap();
    assert_eq!(plan.summary().held_versions, 2);
    assert_eq!(plan.summary().added_replies, 1);
    let row = &plan.after().rows()[0];
    assert_eq!(row.projection.text, state.rows()[0].projection.text);
    assert!(!row.projection.resolved);
    assert_eq!(row.projection.replies[0], state.rows()[0].projection.replies[0]);
    assert_eq!(row.projection.replies[1].parent, Some(0));
    assert_eq!(plan.after().cores().len(), 2);
    assert_eq!(plan.after().reply_versions().len(), 3);
    let variants = validate::packet_for_receipt(plan.after(), &plan.after().received()[1]).unwrap();
    assert_eq!(variants.threads[0].body, "Divergent status");
    assert!(variants.threads[0].replies.iter().any(|r| r.body == "conflicting reply"));
    let mut old = previous;
    next_exchange(&mut old, 202);
    seal(&mut old);
    let later = plan_v2(plan.after(), &old, false, &[], pool(50, 0)).unwrap();
    assert_eq!(later.after().rows(), plan.after().rows());
    assert!(later.summary().receipt_added);
    let mut known_variant = packet;
    next_exchange(&mut known_variant, 203);
    seal(&mut known_variant);
    let later = plan_v2(later.after(), &known_variant, false, &[], pool(50, 0)).unwrap();
    assert_eq!(later.after().rows(), plan.after().rows(), "known held revision does not automatically activate");
}

#[test]
fn review_exchange_store_deeper_active_parent_holds_child_variant_without_dropping_packet() {
    let mut packet = golden();
    packet.threads[0].replies =
        (0..=wire::MAX_REPLY_DEPTH as u64).map(|depth| reply(800 + depth, if depth == 0 { None } else { Some(id(799 + depth)) }, depth)).collect();
    seal(&mut packet);
    let first = plan_v2(&empty(), &packet, true, &[], pool(1, 32)).unwrap();
    let before = first.after();
    next_exchange(&mut packet, 900);
    let mut parent = packet.threads[0].replies.last().unwrap().clone();
    parent.base_revision = Some(parent.revision.clone());
    parent.parent_reply_id = None; // conflicting parent variant in an otherwise valid wire tree
    packet.threads[0].replies = vec![parent.clone(), reply(901, Some(parent.reply_id.clone()), 1)];
    seal(&mut packet);
    assert!(wire::encode_v2(&packet).is_ok());
    let plan = plan_v2(before, &packet, false, &[], pool(50, 0)).unwrap();
    assert_eq!(plan.after().rows(), before.rows());
    assert_eq!(plan.summary().held_versions, 2);
    assert_eq!(plan.after().received().len(), 2);
    assert_eq!(validate::packet_for_receipt(plan.after(), &plan.after().received()[1]).unwrap().threads[0].replies.len(), 2);
}

#[test]
fn review_exchange_store_proposal_change_requires_exact_sample_and_is_metadata_only() {
    let (state, mut packet) = first();
    next_exchange(&mut packet, 300);
    let thread = &mut packet.threads[0];
    thread.base_revision = Some(thread.revision.clone());
    thread.proposal = Some("Changed proposed replacement".into());
    seal(&mut packet);
    let held = plan_v2(&state, &packet, false, &[], pool(20, 0)).unwrap();
    assert_eq!(held.after().rows(), state.rows());
    assert_eq!(held.summary().held_versions, 1);
    assert!(ExactAnchorSample::from_sample(&packet.series_id, &packet.threads[0], &packet.source_versions[0], "Intro\r\nResults\r\n").is_err());
    let proof = ExactAnchorSample::from_sample(&packet.series_id, &packet.threads[0], &packet.source_versions[0], "Intro\nResults\n").unwrap();
    let updated = plan_v2(&state, &packet, false, std::slice::from_ref(&proof), pool(20, 0)).unwrap();
    assert_eq!(updated.summary().updated_cores, 1);
    assert_eq!(updated.after().rows()[0].projection.suggestion.as_deref(), Some("Changed proposed replacement"));
    assert!(updated.after().rows()[0].decision.is_none());
    assert!(plan_v2(&state, &packet, false, &[proof.clone(), proof], pool(20, 0)).is_err());
}

#[test]
fn review_exchange_store_frozen_decisions_preserve_all_incoming_variants() {
    let (base, mut packet) = first();
    next_exchange(&mut packet, 400);
    let thread = &mut packet.threads[0];
    thread.base_revision = Some(thread.revision.clone());
    thread.body = "Incoming text".into();
    thread.status = Status::Resolved;
    thread.replies[0].base_revision = Some(thread.replies[0].revision.clone());
    thread.replies[0].body = "Incoming reply".into();
    thread.replies.push(reply(401, None, 1));
    seal(&mut packet);
    for decision in [LocalDecision::Pending, LocalDecision::Accepted, LocalDecision::Rejected] {
        let mut state = base.clone();
        state.rows[0].decision = Some(decision);
        state.rows[0].projection.resolved = decision != LocalDecision::Pending;
        let protected = state.rows[0].clone();
        let plan = plan_v2(&state, &packet, false, &[], pool(20, 8)).unwrap();
        assert_eq!(plan.after().rows()[0], protected);
        assert_eq!(plan.summary().protected_threads, 1);
        assert_eq!(plan.summary().held_versions, 3);
        assert_eq!(plan.after().cores().len(), 2);
        assert_eq!(plan.after().reply_versions().len(), 3);
        let variant = validate::packet_for_receipt(plan.after(), &plan.after().received()[1]).unwrap();
        assert_eq!(variant.threads[0].body, "Incoming text");
        assert_eq!(variant.threads[0].replies.len(), 2);
        assert!(plan_remove_thread(plan.after(), &protected).is_err());
        assert!(plan_remove_reply(plan.after(), &protected, &protected.local_reply_ids[0]).is_err());
    }
}

#[test]
fn review_exchange_store_tombstones_do_not_resurrect_thread_or_reply_and_no_implicit_reparent() {
    let (state, packet) = first();
    let row = state.rows()[0].clone();
    let removed = plan_remove_thread(&state, &row).unwrap();
    assert!(removed.after().rows().is_empty());
    assert_eq!(removed.after().removed()[0], row);
    let replay = plan_v2(removed.after(), &packet, false, &[], pool(20, 0)).unwrap();
    assert!(!replay.changed());
    let mut newer = packet.clone();
    next_exchange(&mut newer, 500);
    newer.threads[0].base_revision = Some(newer.threads[0].revision.clone());
    newer.threads[0].body = "Updated after removal".into();
    seal(&mut newer);
    let received = plan_v2(removed.after(), &newer, false, &[], pool(20, 0)).unwrap();
    assert_eq!(received.summary().previously_removed, 1);
    assert!(received.after().rows().is_empty());
    assert_eq!(received.after().removed()[0], row);
    assert_eq!(received.after().received().len(), 2);

    let original_reply_id = packet.threads[0].replies[0].reply_id.clone();
    let removed_reply = plan_remove_reply(&state, &row, &row.local_reply_ids[0]).unwrap();
    assert!(removed_reply.after().rows()[0].projection.replies.is_empty());
    assert_eq!(removed_reply.after().reply_tombstones()[0].reply_id, original_reply_id);
    let mut child = packet.clone();
    next_exchange(&mut child, 501);
    child.threads[0].replies.push(reply(502, Some(original_reply_id.clone()), 1));
    seal(&mut child);
    let held = plan_v2(removed_reply.after(), &child, false, &[], pool(20, 0)).unwrap();
    assert!(held.after().rows()[0].projection.replies.is_empty());
    assert_eq!(held.summary().previously_removed, 1);
    assert_eq!(held.summary().held_versions, 1);
    let active_child = plan_v2(&state, &child, false, &[], pool(20, 4)).unwrap();
    assert!(plan_remove_reply(active_child.after(), &active_child.after().rows()[0], &row.local_reply_ids[0]).is_err());
}

#[test]
fn review_exchange_store_rejects_manifest_length_reuse_foreign_base_and_reply_id_collision() {
    let (state, mut packet) = first();
    let before = encode_local(&state).unwrap();
    next_exchange(&mut packet, 600);
    packet.source_versions[0].byte_len += 1;
    seal(&mut packet);
    assert!(wire::encode_v2(&packet).is_ok(), "wire cannot verify a historical byte length");
    assert!(plan_v2(&state, &packet, false, &[], pool(20, 8)).is_err());
    packet.threads[0].body = "new core with conflicting tuple".into();
    seal(&mut packet);
    assert!(plan_v2(&state, &packet, false, &[], pool(20, 8)).is_err());

    let mut foreign = golden();
    next_exchange(&mut foreign, 601);
    foreign.threads[0].base_revision = Some(foreign.threads[0].replies[0].revision.clone());
    foreign.threads[0].replies.clear();
    seal(&mut foreign);
    assert!(wire::encode_v2(&foreign).is_ok(), "base is unknown inside this packet alone");
    assert!(plan_v2(&state, &foreign, false, &[], pool(20, 8)).is_err(), "retained foreign-entity base");
    let mut collision = golden();
    next_exchange(&mut collision, 602);
    collision.threads[0].thread_id = id(603);
    seal(&mut collision);
    assert!(wire::encode_v2(&collision).is_ok());
    assert!(plan_v2(&state, &collision, false, &[], pool(20, 8)).is_err());
    assert_eq!(encode_local(&state).unwrap(), before);
}

#[test]
fn review_exchange_store_legacy_requires_explicit_association_and_preserves_alias_variants() {
    let root = empty().root;
    let original = raw_record();
    let mut protected = original.clone();
    protected["decision"] = json!("pending");
    let raw = serde_json::to_vec(&json!([original.clone(), original, protected])).unwrap();
    let records = legacy_records(&raw, &root);
    let (state, _) = migrate(root, &records, pool(1, 20)).unwrap();
    let record = state.rows()[0].projection.portable_legacy();
    let digest = wire::legacy_digest(&record);
    let series = id(700);
    let candidates = legacy_candidates(&state, &series, std::slice::from_ref(&record)).unwrap();
    assert_eq!(candidates.len(), 3);
    assert!(candidates.iter().all(|candidate| candidate.exact));
    assert!(plan_legacy(&state, &series, std::slice::from_ref(&record), true, &[], pool(30, 10)).is_err());
    let selected = &state.rows()[2];
    let choice = LegacyChoice { digest: digest.clone(), disposition: LegacyDisposition::Associate { local_id: selected.local_id.clone() } };
    let plan = plan_legacy(&state, &series, std::slice::from_ref(&record), true, &[choice], pool(30, 0)).unwrap();
    assert_eq!(plan.after().rows()[0], state.rows()[0]);
    assert_eq!(plan.after().rows()[1], state.rows()[1]);
    assert_eq!(plan.after().rows()[2].projection, selected.projection);
    assert_eq!(plan.after().rows()[2].decision, selected.decision);
    assert_eq!(plan.after().legacy_aliases()[0].record.portable_legacy(), record);
    let replay = plan_legacy(plan.after(), &series, std::slice::from_ref(&record), false, &[], pool(30, 0)).unwrap();
    assert!(!replay.changed());
    let mut changed = record.clone();
    changed.replies[0].text = "Different reply".into();
    changed.resolved = true;
    let choice =
        LegacyChoice { digest: wire::legacy_digest(&changed), disposition: LegacyDisposition::Associate { local_id: selected.local_id.clone() } };
    let associated = plan_legacy(plan.after(), &series, std::slice::from_ref(&changed), false, &[choice], pool(30, 0)).unwrap();
    assert_eq!(associated.after().rows(), plan.after().rows());
    assert_eq!(associated.after().legacy_aliases().len(), 2);
    assert_eq!(associated.after().legacy_aliases()[1].record.portable_legacy(), changed);
    let new_series = id(701);
    let bad = LegacyChoice { digest: digest.clone(), disposition: LegacyDisposition::Associate { local_id: selected.local_id.clone() } };
    assert!(plan_legacy(associated.after(), &new_series, std::slice::from_ref(&record), true, &[bad], pool(30, 0)).is_err());
    let copy = LegacyChoice { digest, disposition: LegacyDisposition::Copy };
    let copied = plan_legacy(associated.after(), &new_series, std::slice::from_ref(&record), true, &[copy], pool(30, 10)).unwrap();
    let new_row = copied.after().rows().last().unwrap();
    assert!(new_row.decision.is_none());
    assert!(new_row.enrollment.is_none());
    assert_ne!(new_row.local_id, selected.local_id);
    let removed = plan_remove_thread(copied.after(), new_row).unwrap();
    let replay = plan_legacy(removed.after(), &new_series, &[record], false, &[], pool(50, 0)).unwrap();
    assert!(!replay.changed());
    assert_eq!(replay.summary().previously_removed, 1);
}

struct Fixture {
    session: Session,
    _project: tempfile::TempDir,
    _state: tempfile::TempDir,
    root: PathBuf,
    directory: PathBuf,
    file: PathBuf,
    main: PathBuf,
}
fn fixture(raw: Option<&[u8]>) -> Fixture {
    let project = tempfile::tempdir().unwrap();
    let storage = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap().join("project");
    fs::create_dir(&root).unwrap();
    let main = root.join("main.tex");
    fs::write(&main, "source").unwrap();
    let directory = storage.path().canonicalize().unwrap().join("recovery");
    let mut session = Session::with_recovery(directory.clone());
    session.open_project(&root).unwrap();
    let file = directory.join(state_io::test_name(&root));
    if let Some(raw) = raw {
        fs::write(&file, raw).unwrap();
    }
    Fixture { session, _project: project, _state: storage, root, directory, file, main }
}
fn small_raw() -> Vec<u8> {
    serde_json::to_vec_pretty(&json!([raw_record()])).unwrap()
}
fn state_from(snapshot: &StoreSnapshot) -> &LocalState {
    let StoreContents::Versioned(state) = snapshot.contents() else { panic!("expected versioned store") };
    state
}

#[test]
fn review_exchange_store_guarded_exact_backup_upgrade_and_no_source_or_recovery_writes() {
    let raw = small_raw();
    let mut fixture = fixture(Some(&raw));
    fixture
        .session
        .apply_transaction(vec![crate::BufferEdit { path: fixture.main.clone(), before: "source".into(), after: "dirty source".into() }])
        .unwrap();
    fixture.session.checkpoint_recovery().unwrap();
    let revision = fixture.session.revision();
    let old_draft =
        fixture.directory.join(state_io::test_name(&fixture.root).trim_start_matches("comments-").trim_end_matches(".json")).join("drafts.json");
    let draft_bytes = fs::read(&old_draft).unwrap();
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    assert!(matches!(snapshot.contents(), StoreContents::Legacy(_)));
    let plan = snapshot.plan_upgrade(pool(1, 20)).unwrap();
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    let desired = plan.after().clone();
    let Publication::Published { backup: Some(backup) } = snapshot.publish_upgrade(&fixture.session, plan).unwrap() else {
        panic!("expected verified backup")
    };
    assert_eq!(fs::read(backup).unwrap(), raw);
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    assert_eq!(state_from(&snapshot), &desired);
    let plan = plan_v2(state_from(&snapshot), &golden(), true, &[], pool(30, 8)).unwrap();
    assert_eq!(snapshot.publish_merge(&fixture.session, plan).unwrap(), Publication::Published { backup: None });
    assert_eq!(fixture.session.revision(), revision);
    assert!(fixture.session.active_document().unwrap().dirty);
    assert_eq!(fixture.session.active_document().unwrap().text, "dirty source");
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
    assert_eq!(fs::read(&old_draft).unwrap(), draft_bytes);
}

#[test]
fn review_exchange_store_missing_store_and_uncertain_publication_require_fresh_reload() {
    let fixture = fixture(None);
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    assert_eq!(snapshot.contents(), &StoreContents::Missing);
    assert!(!fixture.file.exists());
    let plan = snapshot.plan_upgrade(pool(1, 0)).unwrap();
    assert!(!fixture.file.exists());
    assert_eq!(snapshot.publish_upgrade(&fixture.session, plan).unwrap(), Publication::Published { backup: None });

    let mut pending = StoreSnapshot::load(&fixture.session).unwrap();
    let stale = StoreSnapshot::load(&fixture.session).unwrap();
    let packet = golden();
    let plan = plan_v2(state_from(&pending), &packet, true, &[], pool(10, 10)).unwrap();
    let stale_plan = plan_v2(state_from(&stale), &packet, true, &[], pool(20, 10)).unwrap();
    let expected = plan.after().clone();
    pending.fail_after_publish = true;
    let error = pending.publish_merge(&fixture.session, plan).unwrap_err();
    assert!(
        matches!(&error, StoreError::Uncertain(message) if message.contains("checked reload currently observes proposed state") && message.contains("durability not established"))
    );
    let checked = StoreSnapshot::load(&fixture.session).unwrap();
    assert_eq!(state_from(&checked), &expected);
    let before = fs::read(&fixture.file).unwrap();
    assert!(stale.publish_merge(&fixture.session, stale_plan).is_err());
    let replay = plan_v2(state_from(&checked), &packet, false, &[], pool(30, 0)).unwrap();
    assert!(!replay.changed());
    assert_eq!(checked.publish_merge(&fixture.session, replay).unwrap(), Publication::Unchanged);
    assert_eq!(fs::read(&fixture.file).unwrap(), before);
}

#[test]
fn review_exchange_store_backup_collision_or_failed_readback_never_replaces_legacy() {
    let raw = small_raw();
    let fixture = fixture(Some(&raw));
    // Row + two reply IDs, then the backup ID.
    let name = format!("{}.legacy-{}.bak", state_io::test_name(&fixture.root), id(4));
    let collision = fixture.directory.join(name);
    fs::write(&collision, b"existing backup").unwrap();
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(1, 4)).unwrap();
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(fs::read(&collision).unwrap(), b"existing backup");

    let mut snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    snapshot.fail_backup_readback = true;
    let plan = snapshot.plan_upgrade(pool(11, 4)).unwrap();
    let backup = fixture.directory.join(format!("{}.legacy-{}.bak", state_io::test_name(&fixture.root), id(14)));
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(fs::read(backup).unwrap(), raw);

    let mut snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    snapshot.fail_after_publish = true;
    let plan = snapshot.plan_upgrade(pool(21, 4)).unwrap();
    let expected = plan.after().clone();
    let backup = fixture.directory.join(format!("{}.legacy-{}.bak", state_io::test_name(&fixture.root), id(24)));
    assert!(matches!(snapshot.publish_upgrade(&fixture.session, plan), Err(StoreError::Uncertain(_))));
    assert_eq!(fs::read(backup).unwrap(), raw);
    assert_eq!(state_from(&StoreSnapshot::load(&fixture.session).unwrap()), &expected);
}

#[test]
fn review_exchange_store_stale_bytes_and_oversize_upgrade_leave_original() {
    let raw = small_raw();
    let fixture = fixture(Some(&raw));
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(1, 4)).unwrap();
    let mut changed = raw.clone();
    changed.push(b'\n'); // exact logical same record, different persisted bytes
    fs::write(&fixture.file, &changed).unwrap();
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), changed);

    let mut record = raw_record();
    record["replies"] = json!([]);
    record["text"] = json!("");
    let base = serde_json::to_vec(&vec![record.clone(); wire::MAX_THREADS]).unwrap().len();
    let per_row = (wire::MAX_PACKET_BYTES - base - 1000) / wire::MAX_THREADS;
    record["text"] = json!("x".repeat(per_row));
    let raw = serde_json::to_vec(&vec![record; wire::MAX_THREADS]).unwrap();
    assert!(raw.len() < wire::MAX_PACKET_BYTES);
    fs::write(&fixture.file, &raw).unwrap();
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    assert!(snapshot.plan_upgrade(pool(1, wire::MAX_THREADS + 1)).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(
        fs::read_dir(&fixture.directory).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().ends_with(".bak")).count(),
        0
    );
}

#[cfg(unix)]
#[test]
fn review_exchange_store_same_bytes_regular_file_identity_substitution_refused() {
    let raw = small_raw();
    let fixture = fixture(Some(&raw));
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(1, 4)).unwrap();
    let previous = fixture.file.with_extension("previous");
    fs::rename(&fixture.file, &previous).unwrap();
    fs::write(&fixture.file, &raw).unwrap();
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(fs::read(previous).unwrap(), raw);
    assert_eq!(
        fs::read_dir(&fixture.directory).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().ends_with(".bak")).count(),
        0
    );
}

#[cfg(unix)]
#[test]
fn review_exchange_store_unlink_recreate_keeps_original_identity_pinned() {
    use std::os::unix::fs::MetadataExt;
    let raw = small_raw();
    let fixture = fixture(Some(&raw));
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(1, 4)).unwrap();
    let held = snapshot.test_pinned_file_metadata().unwrap();
    let named = fs::metadata(&fixture.file).unwrap();
    assert_eq!((held.dev(), held.ino()), (named.dev(), named.ino()));
    assert_eq!(held.nlink(), 1);
    fs::remove_file(&fixture.file).unwrap();
    // Deterministic lifetime proof: the snapshot can still stat its unlinked
    // original descriptor, so that inode cannot be recycled into a new file.
    let unlinked = snapshot.test_pinned_file_metadata().unwrap();
    assert_eq!((unlinked.dev(), unlinked.ino(), unlinked.nlink()), (held.dev(), held.ino(), 0));
    fs::write(&fixture.file, &raw).unwrap();
    fs::set_permissions(&fixture.file, held.permissions()).unwrap();
    let replacement = fs::metadata(&fixture.file).unwrap();
    assert_eq!(replacement.mode(), held.mode());
    assert_ne!((replacement.dev(), replacement.ino()), (held.dev(), held.ino()));
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(
        fs::read_dir(&fixture.directory).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().ends_with(".bak")).count(),
        0
    );
}

#[test]
fn review_exchange_store_independent_local_count_limits_fail_closed() {
    let (state, _) = first();
    let mut over = state.clone();
    over.cores = vec![state.cores()[0].clone(); MAX_VERSIONS + 1];
    assert!(matches!(validate::state(&over), Err(StoreError::Invalid("local version limit exceeded"))));
    let mut over = state.clone();
    over.received = vec![state.received()[0].clone(); MAX_RECEIPTS + 1];
    assert!(matches!(validate::state(&over), Err(StoreError::Invalid("local receipt limit exceeded"))));
    let mut over = state.clone();
    over.removed = vec![state.rows()[0].clone(); wire::MAX_THREADS];
    assert!(matches!(validate::state(&over), Err(StoreError::Invalid("local row/tombstone limit exceeded"))));
    let mut over = state.clone();
    over.legacy_aliases = vec![
        LegacyAlias {
            series_id: id(1),
            digest: wire::legacy_digest(&state.rows()[0].projection.portable_legacy()),
            local_id: state.rows()[0].local_id.clone(),
            record: state.rows()[0].projection.clone()
        };
        MAX_ALIASES_TOMBSTONES + 1
    ];
    assert!(matches!(validate::state(&over), Err(StoreError::Invalid("local alias/tombstone limit exceeded"))));
}

#[cfg(unix)]
#[test]
fn review_exchange_store_same_path_state_root_and_held_lock_substitution_refused() {
    let raw = small_raw();
    let fixture = fixture(Some(&raw));
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(1, 4)).unwrap();
    let prior = fixture.directory.with_file_name("old-recovery");
    fs::rename(&fixture.directory, &prior).unwrap();
    fs::create_dir(&fixture.directory).unwrap();
    fs::write(&fixture.file, &raw).unwrap();
    let lock_name = state_io::test_name(&fixture.root);
    let lock_folder = fixture.directory.join(lock_name.trim_start_matches("comments-").trim_end_matches(".json"));
    fs::create_dir(&lock_folder).unwrap();
    fs::write(lock_folder.join("lock"), b"").unwrap();
    assert!(StoreSnapshot::load(&fixture.session).is_err(), "a held lock from the replaced directory must not authorize a new store");
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(fs::read(prior.join(state_io::test_name(&fixture.root))).unwrap(), raw);
}

#[cfg(unix)]
#[test]
fn review_exchange_store_root_file_symlink_and_fifo_substitution_refused() {
    let raw = small_raw();
    let fixture = fixture(Some(&raw));
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(1, 4)).unwrap();
    let dummy = fixture.directory.with_file_name("dummy.json");
    fs::write(&dummy, &raw).unwrap();
    fs::remove_file(&fixture.file).unwrap();
    std::os::unix::fs::symlink(&dummy, &fixture.file).unwrap();
    assert!(StoreSnapshot::load(&fixture.session).is_err());
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&dummy).unwrap(), raw);
    fs::remove_file(&fixture.file).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, &fixture.file, rustix::fs::Mode::RUSR).unwrap();
    assert!(StoreSnapshot::load(&fixture.session).is_err());
    fs::remove_file(&fixture.file).unwrap();
    fs::write(&fixture.file, &raw).unwrap();

    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(11, 4)).unwrap();
    let old_root = fixture.root.with_file_name("old-project");
    fs::rename(&fixture.root, &old_root).unwrap();
    fs::create_dir(&fixture.root).unwrap();
    fs::write(&fixture.main, "replacement root").unwrap();
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(fs::read(&fixture.main).unwrap(), b"replacement root");
}

#[test]
fn review_exchange_store_requires_live_lock_and_refuses_live_acceptance_receipt_upgrade() {
    let raw = small_raw();
    let mut fixture = fixture(Some(&raw));
    let mut no_lock = Session::new();
    no_lock.open_project(&fixture.root).unwrap();
    assert!(StoreSnapshot::load(&no_lock).is_err());
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let plan = snapshot.plan_upgrade(pool(1, 4)).unwrap();
    let _token = fixture.session.apply_review_edit("main.tex", "source", 0..6, "source", "after").unwrap();
    assert!(fixture.session.last_review_receipt.is_some());
    assert!(snapshot.publish_upgrade(&fixture.session, plan).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
}

fn local_sample() -> LocalAnchorSample {
    LocalAnchorSample::from_sample("main.tex", 0, 1, "x", "x rest").unwrap()
}
fn local_draft(sample: Option<LocalAnchorSample>) -> LocalDraft {
    LocalDraft { file: "main.tex".into(), start: 0, end: 1, quote: "x".into(), text: "Local proposal".into(), suggestion: Some("y".into()), sample }
}
fn first_local(sample: Option<LocalAnchorSample>) -> LocalState {
    plan_add_local(&empty(), &[local_draft(sample)], pool(1000, 1)).unwrap().after().clone()
}
fn golden_sample() -> LocalAnchorSample {
    LocalAnchorSample::from_sample("chapters/intro.tex", 6, 13, "Results", "Intro\nResults\n").unwrap()
}
fn edit_text(text: &str) -> CoreEdit {
    CoreEdit { body: Some(text.into()), ..Default::default() }
}

#[test]
fn review_exchange_store_local_batch_add_preserves_duplicate_stable_ids_and_requires_exact_record() {
    let before = empty();
    let draft = local_draft(Some(local_sample()));
    let added = plan_add_local(&before, &[draft.clone(), draft.clone()], pool(1000, 2)).unwrap();
    assert_eq!(added.summary().added_threads, 2);
    let state = added.after();
    assert!(before.rows().is_empty());
    let first = state.rows()[0].clone();
    let second = state.rows()[1].clone();
    assert_ne!(first.local_id, second.local_id);
    assert_eq!(first.projection, second.projection);
    assert_eq!(first.local_source, Some(local_sample().version().clone()));
    assert!(first.enrollment.is_none() && first.series_id.is_none());
    assert!(first.shared_status(state).is_none());
    let edited = plan_edit_core(state, &second, &edit_text("Only the second duplicate")).unwrap();
    assert_eq!(edited.after().rows()[0], first);
    assert_eq!(edited.after().rows()[1].projection.text, "Only the second duplicate");
    assert_eq!(edited.after().rows()[1].local_id, second.local_id);
    assert!(edited.after().cores().is_empty(), "unenrolled local fields do not invent portable revisions");
    assert!(plan_edit_core(edited.after(), &second, &edit_text("Stale second row")).is_err());
    assert_eq!(checked_local_row(edited.after(), &first).unwrap(), &first);
    assert!(checked_local_row(edited.after(), &second).is_err());
    let mut wrong_sample = draft.clone();
    wrong_sample.file = "other.tex".into();
    assert!(plan_add_local(state, &[draft.clone(), wrong_sample], pool(2000, 2)).is_err());
    assert!(plan_add_local(state, &[draft.clone(), draft.clone()], pool(2000, 1)).is_err());
    assert!(plan_add_local(state, &[draft], pool(1000, 1)).is_err());
    assert_eq!(state.rows(), &[first, second]);
    assert!(LocalAnchorSample::from_sample("../outside.tex", 0, 1, "x", "x").is_err());
    assert!(LocalAnchorSample::from_sample("main.tex", 0, 2, "aa", "aaa").is_err());
    assert!(LocalAnchorSample::from_sample("main.tex", 1, 2, "x", "x rest").is_err());
}

#[test]
fn review_exchange_store_local_detached_reanchor_exact_unicode_and_changed_version_blocks_pending() {
    let state = first_local(None);
    let original = &state.rows()[0];
    let sample = local_sample();
    assert!(plan_decision(&state, original, DecisionAction::BeginPending(&sample)).is_err());
    let bound = plan_reanchor(&state, original, &sample).unwrap();
    let row = &bound.after().rows()[0];
    assert_eq!(row.projection, original.projection);
    assert_eq!(row.local_id, original.local_id);
    assert_eq!(row.local_source.as_ref(), Some(sample.version()));
    let changed = LocalAnchorSample::from_sample("main.tex", 0, 1, "x", "x changed version").unwrap();
    assert!(plan_decision(bound.after(), row, DecisionAction::BeginPending(&changed)).is_err());
    assert!(plan_decision(bound.after(), row, DecisionAction::BeginPending(&sample)).is_ok());

    let unicode = LocalAnchorSample::from_sample("notes.txt", 1, 3, "é\u{301}", "🦀é\u{301} local\r\n").unwrap();
    let reanchored = plan_reanchor(bound.after(), row, &unicode).unwrap();
    let new_row = &reanchored.after().rows()[0];
    assert_eq!(new_row.projection.file, "notes.txt");
    assert_eq!((new_row.projection.start, new_row.projection.end), (1, 3));
    assert_eq!(new_row.projection.quote, "é\u{301}");
    assert_eq!(new_row.projection.suggestion, original.projection.suggestion);
    assert_eq!(new_row.local_source.as_ref(), Some(unicode.version()));
    assert!(
        plan_decision(reanchored.after(), new_row, DecisionAction::BeginPending(&unicode)).is_ok(),
        "local-only safe text can be checked without v2 enrollment"
    );
    assert!(!plan_reanchor(reanchored.after(), new_row, &unicode).unwrap().changed());
    let (imported, _) = first();
    assert!(plan_reanchor(&imported, &imported.rows()[0], &unicode).is_err(), "unsupported portable source kind must not enroll");
}

#[test]
fn review_exchange_store_local_enrolled_core_direct_base_noop_and_same_projection_stale_revision() {
    let (state, _) = first();
    let original = state.rows()[0].clone();
    let old_core = state.core(&original.enrollment.as_ref().unwrap().core_revision).unwrap().clone();
    let edit = CoreEdit { body: Some("Local author edit".into()), proposal: Some(Some(String::new())), status: None };
    let plan = plan_edit_core(&state, &original, &edit).unwrap();
    let row = &plan.after().rows()[0];
    let core = plan.after().core(&row.enrollment.as_ref().unwrap().core_revision).unwrap();
    assert_eq!(core.core.base_revision.as_deref(), Some(old_core.core.revision.as_str()));
    assert_eq!(core.core.revision, wire::thread_revision(&core.series_id, &core.core));
    assert_eq!(core.core.status, old_core.core.status);
    assert_eq!(core.source, old_core.source);
    assert_eq!(row.projection.suggestion.as_deref(), Some(""));
    assert_eq!(row.local_reply_ids, original.local_reply_ids);
    assert_eq!(row.enrollment.as_ref().unwrap().replies, original.enrollment.as_ref().unwrap().replies);
    assert_eq!(plan.after().retained_variants()[0].enrollment, original.enrollment.clone().unwrap());
    assert_eq!(plan.after().received(), state.received());
    assert!(!plan_edit_core(plan.after(), row, &edit).unwrap().changed());

    let restore = CoreEdit { body: Some(original.projection.text.clone()), proposal: Some(original.projection.suggestion.clone()), status: None };
    let restored = plan_edit_core(plan.after(), row, &restore).unwrap();
    let equivalent = &restored.after().rows()[0];
    assert_eq!(equivalent.projection, original.projection);
    assert_ne!(equivalent.enrollment, original.enrollment);
    assert!(plan_edit_core(restored.after(), &original, &edit_text("stale revision")).is_err(), "equal text is not equal versioned identity");
    assert!(plan_remove_thread(restored.after(), &original).is_err());
    assert!(checked_local_row(restored.after(), &original).is_err());
    assert!(!golden_sample().matches_row(restored.after(), &original));
    assert!(golden_sample().matches_row(restored.after(), equivalent));
    let cleared = plan_edit_core(restored.after(), equivalent, &CoreEdit { proposal: Some(None), ..Default::default() }).unwrap();
    assert!(cleared.after().rows()[0].projection.suggestion.is_none());
    let sample = LocalAnchorSample::from_sample("chapters/intro.tex", 4, 11, "Results", "New Results\n").unwrap();
    let prior_core = cleared.after().rows()[0].enrollment.as_ref().unwrap().core_revision.clone();
    let changed = plan_reanchor(cleared.after(), &cleared.after().rows()[0], &sample).unwrap();
    let changed_row = &changed.after().rows()[0];
    let changed_core = changed.after().core(&changed_row.enrollment.as_ref().unwrap().core_revision).unwrap();
    assert_eq!(changed_core.core.base_revision.as_deref(), Some(prior_core.as_str()));
    assert_eq!(changed_core.source.as_ref(), Some(sample.version()));
    assert_eq!((changed_row.projection.start, changed_row.projection.end), (4, 11));
    assert!(changed_row.local_source.is_none(), "portable enrollment owns its source tuple");
}

#[test]
fn review_exchange_store_local_reply_actions_stable_unenrolled_ids_and_leaf_tombstones() {
    let state = first_local(Some(local_sample()));
    let original = &state.rows()[0];
    let root = plan_add_local_reply(&state, original, None, "first", pool(2000, 1)).unwrap();
    let root_row = &root.after().rows()[0];
    let parent_id = root_row.local_reply_ids[0].clone();
    let child = plan_add_local_reply(root.after(), root_row, Some(&parent_id), "child", pool(2001, 1)).unwrap();
    let child_row = &child.after().rows()[0];
    let child_id = child_row.local_reply_ids[1].clone();
    assert_eq!(child_row.projection.replies[1].parent, Some(0));
    assert!(plan_add_local_reply(child.after(), root_row, Some(&parent_id), "stale", pool(3000, 1)).is_err());
    assert!(plan_add_local_reply(child.after(), child_row, Some(&id(9999)), "foreign", pool(3000, 1)).is_err());
    let edit = plan_edit_local_reply(child.after(), child_row, &child_id, "edited child").unwrap();
    let edited = &edit.after().rows()[0];
    assert_eq!(edited.local_reply_ids, child_row.local_reply_ids);
    assert_eq!(edited.projection.replies[1].parent, Some(0));
    assert_eq!(edited.projection.replies[1].text, "edited child");
    assert!(plan_remove_reply(edit.after(), edited, &parent_id).is_err(), "cannot implicitly delete a reply's children");
    let remove_child = plan_remove_reply(edit.after(), edited, &child_id).unwrap();
    let remaining = &remove_child.after().rows()[0];
    let remove_parent = plan_remove_reply(remove_child.after(), remaining, &parent_id).unwrap();
    let remaining = &remove_parent.after().rows()[0];
    assert!(remaining.projection.replies.is_empty());
    let tombstones = remove_parent.after().local_reply_tombstones();
    assert_eq!(tombstones.len(), 2);
    assert_eq!(tombstones[0].local_reply_id, child_id);
    assert_eq!(tombstones[0].parent_local_reply_id.as_deref(), Some(parent_id.as_str()));
    assert_eq!(tombstones[0].text, "edited child");
    assert!(plan_add_local_reply(remove_parent.after(), remaining, None, "cannot reuse", pool(2001, 1)).is_err());
    let deleted = plan_remove_thread(remove_parent.after(), remaining).unwrap();
    assert!(deleted.after().rows().is_empty());
    assert_eq!(deleted.after().removed()[0], *remaining);
    assert_eq!(deleted.after().local_reply_tombstones(), tombstones);
    assert!(plan_edit_core(deleted.after(), remaining, &edit_text("cannot edit removed")).is_err());
}

#[test]
fn review_exchange_store_local_enrolled_reply_base_and_immutable_parent_order() {
    let (state, _) = first();
    let original = &state.rows()[0];
    let old_reply = state.reply(&original.enrollment.as_ref().unwrap().replies[0].revision).unwrap().clone();
    let parent_id = original.local_reply_ids[0].clone();
    let add = plan_add_local_reply(&state, original, Some(&parent_id), "local nested reply", pool(2000, 2)).unwrap();
    let row = &add.after().rows()[0];
    let new_id = &row.local_reply_ids[1];
    let enrolled = row.enrollment.as_ref().unwrap();
    let stored = add.after().reply(&enrolled.replies[1].revision).unwrap();
    assert_eq!(stored.reply.parent_reply_id.as_deref(), Some(old_reply.reply.reply_id.as_str()));
    assert_eq!(stored.reply.order_hint, old_reply.reply.order_hint + 1);
    assert_ne!(new_id, &stored.reply.reply_id);
    assert!(stored.reply.base_revision.is_none());
    let collision = IdPool::from_ids(vec![id(999), old_reply.reply.reply_id.clone()]).unwrap();
    assert!(plan_add_local_reply(add.after(), row, None, "wire collision", collision).is_err());
    let edited = plan_edit_local_reply(add.after(), row, new_id, "changed local body").unwrap();
    let edited_row = &edited.after().rows()[0];
    let revision = &edited_row.enrollment.as_ref().unwrap().replies[1].revision;
    let edited_reply = edited.after().reply(revision).unwrap();
    assert_eq!(edited_reply.reply.base_revision.as_deref(), Some(stored.reply.revision.as_str()));
    assert_eq!(edited_reply.reply.parent_reply_id, stored.reply.parent_reply_id);
    assert_eq!(edited_reply.reply.order_hint, stored.reply.order_hint);
    assert_eq!(edited_reply.reply.reply_id, stored.reply.reply_id);
    assert_eq!(edited_row.local_reply_ids, row.local_reply_ids);
    assert_eq!(edited_row.enrollment.as_ref().unwrap().core_revision, enrolled.core_revision);
    assert!(plan_edit_local_reply(edited.after(), row, new_id, "stale reply edit").is_err());
    let removed = plan_remove_reply(edited.after(), edited_row, new_id).unwrap();
    assert_eq!(removed.after().reply_tombstones()[0].local_reply_id, *new_id);
    assert_eq!(removed.after().reply_tombstones()[0].revision, *revision);
    assert_eq!(removed.after().rows()[0].projection.replies.len(), 1);
    assert!(removed.after().retained_variants().iter().any(|variant| variant.enrollment == *edited_row.enrollment.as_ref().unwrap()));
}

#[test]
fn review_exchange_store_local_displaced_unissued_branch_retains_complete_provenance_on_adoption() {
    let (state, mut packet) = first();
    let local = plan_edit_core(&state, &state.rows()[0], &edit_text("Unissued local core")).unwrap();
    let local_row = &local.after().rows()[0];
    let local_reply_id = local_row.local_reply_ids[0].clone();
    let edited = plan_edit_local_reply(local.after(), local_row, &local_reply_id, "Unissued local reply").unwrap();
    let unissued = edited.after().rows()[0].clone();
    let previous = unissued.enrollment.clone().unwrap();
    next_exchange(&mut packet, 910);
    packet.threads[0].base_revision = Some(packet.threads[0].revision.clone());
    packet.threads[0].body = "Incoming divergent core".into();
    packet.threads[0].replies[0].base_revision = Some(packet.threads[0].replies[0].revision.clone());
    packet.threads[0].replies[0].body = "Incoming divergent reply".into();
    seal(&mut packet);
    let held = plan_v2(edited.after(), &packet, false, &[], pool(4000, 0)).unwrap();
    assert_eq!(held.after().rows()[0], unissued);
    let incoming = &packet.threads[0];
    let adopted = plan_adopt_core(held.after(), &unissued, &incoming.revision, &golden_sample()).unwrap();
    let row = &adopted.after().rows()[0];
    assert_eq!(row.projection.text, "Incoming divergent core");
    assert_eq!(row.projection.replies[0].text, "Unissued local reply");
    assert!(adopted.after().retained_variants().iter().any(|variant| variant.local_id == row.local_id && variant.enrollment == previous));
    let adopted = plan_adopt_reply(adopted.after(), row, &local_reply_id, &incoming.replies[0].revision).unwrap();
    assert_eq!(adopted.after().rows()[0].projection.replies[0].text, "Incoming divergent reply");
    assert!(adopted.after().core(&previous.core_revision).is_some());
    assert!(adopted.after().reply(&previous.replies[0].revision).is_some());
    assert!(adopted.after().issued().is_empty(), "displaced composition was never issued");
    assert!(adopted.after().retained_variants().iter().any(|variant| variant.enrollment == previous));
    let bytes = encode_local(adopted.after()).unwrap();
    assert_eq!(decode_local(&bytes, adopted.after().root()).unwrap(), StoreContents::Versioned(Box::new(adopted.after().clone())));
    let mut orphan = adopted.after().clone();
    orphan.retained_variants.clear();
    assert!(matches!(validate::state(&orphan), Err(StoreError::Invalid("orphan retained review revision"))));

    let mut conflicting = packet.clone();
    next_exchange(&mut conflicting, 911);
    conflicting.threads[0].replies[0].base_revision = Some(conflicting.threads[0].replies[0].revision.clone());
    conflicting.threads[0].replies[0].order_hint += 1;
    seal(&mut conflicting);
    let held = plan_v2(adopted.after(), &conflicting, false, &[], pool(4000, 0)).unwrap();
    assert!(plan_adopt_reply(held.after(), &held.after().rows()[0], &local_reply_id, &conflicting.threads[0].replies[0].revision).is_err());
    let wrong_version = LocalAnchorSample::from_sample("chapters/intro.tex", 6, 13, "Results", "Intro\nResults\nchanged").unwrap();
    assert!(plan_adopt_core(held.after(), &held.after().rows()[0], &previous.core_revision, &wrong_version).is_err());
}

#[test]
fn review_exchange_store_local_remote_fast_forward_retains_displaced_unissued_combination() {
    let (state, mut packet) = first();
    let core = plan_edit_core(&state, &state.rows()[0], &edit_text("Local draft")).unwrap();
    let local_row = &core.after().rows()[0];
    let reply = plan_edit_local_reply(core.after(), local_row, &local_row.local_reply_ids[0], "Local reply draft").unwrap();
    let prior = reply.after().rows()[0].enrollment.clone().unwrap();
    next_exchange(&mut packet, 920);
    packet.threads[0].base_revision = Some(prior.core_revision.clone());
    packet.threads[0].body = "Incoming direct base".into();
    packet.threads[0].replies[0].base_revision = Some(prior.replies[0].revision.clone());
    packet.threads[0].replies[0].body = "Incoming direct reply".into();
    seal(&mut packet);
    let merged = plan_v2(reply.after(), &packet, false, &[], pool(3000, 0)).unwrap();
    assert_eq!(merged.summary().updated_cores, 1);
    assert_eq!(merged.summary().updated_replies, 1);
    assert!(merged.after().retained_variants().iter().any(|variant| variant.enrollment == prior));
}

#[test]
fn review_exchange_store_local_decision_plan_exact_marker_rollback_and_reconcile() {
    let draft = local_draft(Some(local_sample()));
    let initial = plan_add_local(&empty(), &[draft.clone(), draft], pool(1000, 2)).unwrap();
    let state = initial.after();
    let original = &state.rows()[0];
    let second = &state.rows()[1];
    let sample = local_sample();
    let begin = plan_decision(state, original, DecisionAction::BeginPending(&sample)).unwrap();
    assert_eq!(begin.before_row(), original);
    let marker = begin.after_row().clone();
    assert_eq!(marker.decision, Some(LocalDecision::Pending));
    assert_eq!(marker.projection, original.projection);
    assert_eq!(marker.local_source, original.local_source);
    assert_eq!(begin.after().rows()[1], *second);
    assert!(plan_decision(begin.after(), second, DecisionAction::BeginPending(&sample)).is_err());
    assert!(plan_decision(begin.after(), original, DecisionAction::ClearPendingAfterVerifiedRollback).is_err());
    assert!(plan_edit_core(begin.after(), &marker, &edit_text("protected")).is_err());
    assert!(plan_add_local_reply(begin.after(), &marker, None, "protected", pool(3000, 1)).is_err());
    assert!(plan_remove_thread(begin.after(), &marker).is_err());
    assert!(plan_decision(begin.after(), &marker, DecisionAction::RejectProposal).is_err());
    let rollback = plan_decision(begin.after(), &marker, DecisionAction::ClearPendingAfterVerifiedRollback).unwrap();
    assert_eq!(rollback.after_row(), original);
    assert_eq!(rollback.after(), state);
    let saved = plan_decision(begin.after(), &marker, DecisionAction::FinalizePendingAfterVerifiedSave).unwrap();
    assert_eq!(saved.after_row().decision, Some(LocalDecision::Accepted));
    assert!(saved.after_row().projection.resolved);
    assert_eq!(saved.after_row().projection.suggestion, original.projection.suggestion);
    let reconcile = plan_decision(begin.after(), &marker, DecisionAction::ReconcilePendingAccepted).unwrap();
    assert_eq!(reconcile.after(), saved.after());
    assert!(plan_decision(saved.after(), saved.after_row(), DecisionAction::FinalizePendingAfterVerifiedSave).is_err());
    let reopen = plan_decision(saved.after(), saved.after_row(), DecisionAction::ReopenRecordedProposal).unwrap();
    assert_eq!(reopen.after(), state);
    let rejected = plan_decision(state, second, DecisionAction::RejectProposal).unwrap();
    assert_eq!(rejected.after_row().decision, Some(LocalDecision::Rejected));
    let reopen = plan_decision(rejected.after(), rejected.after_row(), DecisionAction::ReopenRecordedProposal).unwrap();
    assert_eq!(reopen.after(), state);
    let marker_plan = begin.into_publication();
    assert!(marker_plan.summary().local_decision_changed);
}

#[test]
fn review_exchange_store_local_decision_keeps_shared_revision_and_reopened_status_override() {
    let (state, mut packet) = first();
    let row = &state.rows()[0];
    let begin = plan_decision(&state, row, DecisionAction::BeginPending(&golden_sample())).unwrap();
    let saved = plan_decision(begin.after(), begin.after_row(), DecisionAction::FinalizePendingAfterVerifiedSave).unwrap();
    assert_eq!(saved.after().cores(), state.cores());
    assert_eq!(saved.after().reply_versions(), state.reply_versions());
    assert_eq!(saved.after().received(), state.received());
    assert_eq!(saved.after_row().enrollment, row.enrollment);
    assert!(saved.after_row().projection.resolved, "local acceptance resolves its local projection");
    assert_eq!(enrolled_status(saved.after(), saved.after_row()), Status::Open, "no shared status mutation");
    let reopened = plan_decision(saved.after(), saved.after_row(), DecisionAction::ReopenRecordedProposal).unwrap();
    assert_eq!(reopened.after(), &state);

    // Simulate a pre-existing accepted local row enrolled with an independently
    // shared resolved status. Clearing its marker must not publish shared Open.
    let shared_resolved = plan_edit_core(&state, row, &CoreEdit { status: Some(Status::Resolved), ..Default::default() }).unwrap();
    let mut protected = shared_resolved.after().clone();
    protected.rows[0].decision = Some(LocalDecision::Accepted);
    encode_local(&protected).unwrap();
    let prior = protected.rows()[0].clone();
    let reopened = plan_decision(&protected, &prior, DecisionAction::ReopenRecordedProposal).unwrap();
    let row = reopened.after_row();
    assert!(row.local_reopened && row.decision.is_none() && !row.projection.resolved);
    assert_eq!(row.enrollment, prior.enrollment);
    assert_eq!(reopened.after().cores(), protected.cores());
    assert_eq!(enrolled_status(reopened.after(), row), Status::Resolved);
    next_exchange(&mut packet, 930);
    packet.threads[0].base_revision = Some(row.enrollment.as_ref().unwrap().core_revision.clone());
    packet.threads[0].status = Status::Resolved;
    packet.threads[0].body = "Incoming body update only".into();
    seal(&mut packet);
    let merged = plan_v2(reopened.after(), &packet, false, &[], pool(3000, 0)).unwrap();
    assert_eq!(merged.summary().updated_cores, 1);
    let merged_row = &merged.after().rows()[0];
    assert!(merged_row.local_reopened && !merged_row.projection.resolved);
    assert_eq!(merged_row.shared_status(merged.after()), Some(Status::Resolved));
    let begin = plan_decision(reopened.after(), row, DecisionAction::BeginPending(&golden_sample())).unwrap();
    let rollback = plan_decision(begin.after(), begin.after_row(), DecisionAction::ClearPendingAfterVerifiedRollback).unwrap();
    assert_eq!(rollback.after_row(), row);
    let body = plan_edit_core(reopened.after(), row, &edit_text("Local body only")).unwrap();
    let body_row = &body.after().rows()[0];
    assert!(body_row.local_reopened && !body_row.projection.resolved);
    assert_eq!(enrolled_status(body.after(), body_row), Status::Resolved);
    let intentional = plan_edit_core(body.after(), body_row, &CoreEdit { status: Some(Status::Open), ..Default::default() }).unwrap();
    let intentional_row = &intentional.after().rows()[0];
    assert!(!intentional_row.local_reopened && !intentional_row.projection.resolved);
    assert_eq!(enrolled_status(intentional.after(), intentional_row), Status::Open);
}
fn enrolled_status(state: &LocalState, row: &LocalRow) -> Status {
    row.shared_status(state).unwrap()
}

#[test]
fn review_exchange_store_local_imported_detached_and_mismatched_version_require_reanchor() {
    let mut packet = golden();
    packet.source_versions.clear();
    packet.threads[0].anchor.source_sha256 = None;
    seal(&mut packet);
    let imported = plan_v2(&empty(), &packet, true, &[], pool(1000, 10)).unwrap();
    let detached = &imported.after().rows()[0];
    let sample = golden_sample();
    assert!(plan_decision(imported.after(), detached, DecisionAction::BeginPending(&sample)).is_err());
    let bound = plan_reanchor(imported.after(), detached, &sample).unwrap();
    let row = &bound.after().rows()[0];
    assert!(row.local_source.is_none());
    assert_eq!(row.source_version(bound.after()), Some(sample.version()));
    let changed = LocalAnchorSample::from_sample("chapters/intro.tex", 6, 13, "Results", "Intro\nResults\nchanged").unwrap();
    assert!(plan_decision(bound.after(), row, DecisionAction::BeginPending(&changed)).is_err());
    assert!(plan_decision(bound.after(), row, DecisionAction::BeginPending(&sample)).is_ok());
}

#[test]
fn review_exchange_store_local_malformed_binding_override_and_tombstone_fail_closed() {
    let (state, _) = first();
    let mut bad = state.clone();
    bad.rows[0].local_source = Some(golden_sample().version().clone());
    assert!(validate::state(&bad).is_err());
    let mut bad = state.clone();
    bad.rows[0].local_reopened = true;
    assert!(validate::state(&bad).is_err());
    let mut bad = state.clone();
    bad.retained_variants.push(RetainedVariant {
        local_id: id(9999),
        series_id: state.rows()[0].series_id.clone().unwrap(),
        enrollment: state.rows()[0].enrollment.clone().unwrap(),
        local_reopened: false,
    });
    assert!(validate::state(&bad).is_err());
    let mut capped = state.clone();
    let variant = RetainedVariant {
        local_id: state.rows()[0].local_id.clone(),
        series_id: state.rows()[0].series_id.clone().unwrap(),
        enrollment: state.rows()[0].enrollment.clone().unwrap(),
        local_reopened: false,
    };
    capped.retained_variants = vec![variant; MAX_VERSIONS + 1];
    assert!(matches!(validate::state(&capped), Err(StoreError::Invalid("local version limit exceeded"))));
    let mut bad = first_local(None);
    let row = &bad.rows()[0];
    let bad_reply =
        LocalReplyTombstone { local_id: row.local_id.clone(), local_reply_id: id(2000), parent_local_reply_id: Some(id(2000)), text: "cycle".into() };
    bad.local_reply_tombstones.push(bad_reply);
    assert!(validate::state(&bad).is_err());
    let mut bad = first_local(Some(local_sample()));
    bad.rows[0].local_source.as_mut().unwrap().path = "other.tex".into();
    assert!(validate::state(&bad).is_err());
    let mut bad = first_local(Some(local_sample()));
    bad.rows[0].local_source.as_mut().unwrap().byte_len = wire::MAX_SOURCE_BYTES + 1;
    assert!(validate::state(&bad).is_err());
}

fn adapter_view(session: &Session) -> VersionedReviewView {
    ReviewStoreView::load(session).unwrap().into_versioned().unwrap()
}

fn adapter_upgrade(session: &Session) -> Publication {
    ReviewStoreView::load(session).unwrap().prepare_upgrade(session, false).unwrap().confirm(session, false).unwrap()
}

fn adapter_draft(start: u64, end: u64, quote: &str, bind_current: bool) -> LocalDraftRequest {
    LocalDraftRequest {
        anchor: AnchorRequest { file: "main.tex".into(), start, end, quote: quote.into() },
        text: "Synthetic review proposal".into(),
        suggestion: Some("replacement".into()),
        bind_current,
    }
}

fn adapter_add(session: &Session, draft: &LocalDraftRequest) -> LocalRow {
    let preview = adapter_view(session).prepare_change(session, LocalChange::Add(std::slice::from_ref(draft))).unwrap();
    let row = preview.proposed().rows().last().unwrap().clone();
    preview.confirm(session).unwrap();
    row
}

#[test]
fn review_exchange_adapter_upgrade_preview_cancel_exact_backup_and_stable_duplicate_projection() {
    let original = raw_record();
    let mut accepted = original.clone();
    accepted["decision"] = json!("accepted");
    accepted["resolved"] = json!(true);
    let mut pending = original.clone();
    pending["decision"] = json!("pending");
    let raw = serde_json::to_vec_pretty(&json!([original.clone(), original, accepted, pending])).unwrap();
    let fixture = fixture(Some(&raw));
    let view = ReviewStoreView::load(&fixture.session).unwrap();
    assert!(matches!(view.contents(), StoreContents::Legacy(records) if records.len() == 4));
    assert!(ReviewStoreView::load(&fixture.session).unwrap().into_versioned().is_err());
    let preview = view.prepare_upgrade(&fixture.session, false).unwrap();
    assert_eq!(preview.summary(), UpgradeSummary { comments: 4, replies: 8, accepted: 1, pending: 1, backup_required: true, ..Default::default() });
    assert!(preview.proposed().rows().iter().all(|row| row.local_source.is_none()));
    let proposed = preview.proposed().clone();
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    drop(preview);
    assert_eq!(
        fs::read_dir(&fixture.directory).unwrap().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "bak")).count(),
        0
    );
    // A live UI receipt blocks both preview and a subsequently opened confirm.
    assert!(ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, true).is_err());
    let preview = ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).unwrap();
    assert!(preview.confirm(&fixture.session, true).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);

    let preview = ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).unwrap();
    let confirmed = preview.proposed().clone();
    let Publication::Published { backup: Some(backup) } = preview.confirm(&fixture.session, false).unwrap() else { panic!("expected exact backup") };
    assert_eq!(fs::read(backup).unwrap(), raw);
    let view = adapter_view(&fixture.session);
    assert_eq!(view.state(), &confirmed);
    assert_ne!(confirmed.rows()[0].local_id, confirmed.rows()[1].local_id);
    assert_eq!(proposed.rows()[0].projection, confirmed.rows()[0].projection);
    let rows: Vec<_> = view.rows().collect();
    assert_eq!(rows[0].expected().projection, rows[1].expected().projection);
    assert_ne!(rows[0].expected().local_id, rows[1].expected().local_id);
    assert_eq!(rows[2].expected().decision, Some(LocalDecision::Accepted));
    assert_eq!(rows[3].expected().decision, Some(LocalDecision::Pending));
    assert!(rows[0].asserted_source().is_none() && rows[2].shared_status().is_none());
    let replies: Vec<_> = rows[0].replies().collect();
    assert_eq!(replies[1].parent_local_id, Some(replies[0].local_id));
    let duplicate_replies: Vec<_> = rows[1].replies().collect();
    assert_ne!(replies[0].local_id, duplicate_replies[0].local_id);
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
    assert!(ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).is_err());
}

#[test]
fn review_exchange_adapter_stale_upgrade_changed_bytes_and_live_engine_receipt_are_refused() {
    let raw = small_raw();
    let mut fixture = fixture(Some(&raw));
    let preview = ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).unwrap();
    let mut changed = raw.clone();
    changed.push(b'\n');
    fs::write(&fixture.file, &changed).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), changed);
    let preview = ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).unwrap();
    let _token = fixture.session.apply_review_edit("main.tex", "source", 0..6, "source", "after").unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert!(ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), changed);
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
}

#[cfg(unix)]
#[test]
fn review_exchange_adapter_same_bytes_replacement_invalidates_upgrade_and_action_preview() {
    let raw = small_raw();
    let fixture = fixture(Some(&raw));
    let preview = ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).unwrap();
    let old = fixture.directory.join("old-legacy");
    fs::rename(&fixture.file, &old).unwrap();
    fs::write(&fixture.file, &raw).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fs::read(&old).unwrap(), raw);
    assert_eq!(fs::read(&fixture.file).unwrap(), raw);
    adapter_upgrade(&fixture.session);
    let view = adapter_view(&fixture.session);
    let row = view.state().rows()[0].clone();
    let preview = view.prepare_change(&fixture.session, LocalChange::EditCore(&row, &edit_text("New body"))).unwrap();
    let bytes = fs::read(&fixture.file).unwrap();
    // Unlink/recreate exact identical bytes; the preview holds the original live descriptor.
    fs::remove_file(&fixture.file).unwrap();
    fs::write(&fixture.file, &bytes).unwrap();
    assert!(preview.confirm(&fixture.session).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), bytes);
    assert_eq!(adapter_view(&fixture.session).state().rows()[0], row);
}

#[test]
fn review_exchange_adapter_stable_row_and_full_snapshot_conflict_fail_closed() {
    let fixture = fixture(None);
    assert_eq!(ReviewStoreView::load(&fixture.session).unwrap().contents(), &StoreContents::Missing);
    let upgrade = ReviewStoreView::load(&fixture.session).unwrap().prepare_upgrade(&fixture.session, false).unwrap();
    assert!(!upgrade.summary().backup_required && !fixture.file.exists());
    assert_eq!(upgrade.confirm(&fixture.session, false).unwrap(), Publication::Published { backup: None });
    let drafts = [adapter_draft(0, 6, "source", true), adapter_draft(0, 6, "source", true)];
    let preview = adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(&drafts)).unwrap();
    let rows = preview.proposed().rows().to_vec();
    preview.confirm(&fixture.session).unwrap();
    assert_ne!(rows[0].local_id, rows[1].local_id);
    assert_eq!(rows[0].projection, rows[1].projection);
    let mut forged = rows[0].clone();
    forged.projection.text = "stale".into();
    let view = adapter_view(&fixture.session);
    assert!(view.checked_row(&fixture.session, &forged).is_err());
    assert!(view.prepare_change(&fixture.session, LocalChange::EditCore(&forged, &edit_text("Cannot save"))).is_err());

    let stale = adapter_view(&fixture.session);
    let preview = stale.prepare_change(&fixture.session, LocalChange::EditCore(&rows[0], &edit_text("First"))).unwrap();
    let second = adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::EditCore(&rows[1], &edit_text("Only second"))).unwrap();
    second.confirm(&fixture.session).unwrap();
    let bytes = fs::read(&fixture.file).unwrap();
    assert!(preview.confirm(&fixture.session).is_err(), "even unrelated row changes stale the exact snapshot");
    assert_eq!(fs::read(&fixture.file).unwrap(), bytes);
    let current = adapter_view(&fixture.session);
    assert_eq!(current.state().rows()[0], rows[0]);
    assert_eq!(current.state().rows()[1].projection.text, "Only second");
    assert_eq!(current.state().rows()[1].local_id, rows[1].local_id);
    assert!(current.checked_row(&fixture.session, &rows[1]).is_err());
    let reply = current.prepare_change(&fixture.session, LocalChange::AddReply(&rows[0], None, "parent")).unwrap();
    let row = reply.proposed().rows()[0].clone();
    reply.confirm(&fixture.session).unwrap();
    let child =
        adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::AddReply(&row, Some(&row.local_reply_ids[0]), "child")).unwrap();
    child.confirm(&fixture.session).unwrap();
    let view = adapter_view(&fixture.session);
    let replies: Vec<_> = view.rows().next().unwrap().replies().collect();
    assert_eq!(replies[1].parent_local_id, Some(replies[0].local_id));
    let parent = replies[0].local_id.to_owned();
    let row = view.state().rows()[0].clone();
    assert!(view.prepare_change(&fixture.session, LocalChange::RemoveReply(&row, &parent)).is_err());
}

#[test]
fn review_exchange_adapter_checked_dirty_original_and_source_confirm_no_source_or_recovery_write() {
    let mut fixture = fixture(None);
    adapter_upgrade(&fixture.session);
    fixture
        .session
        .apply_transaction(vec![crate::BufferEdit { path: fixture.main.clone(), before: "source".into(), after: "dirty source".into() }])
        .unwrap();
    let revision = fixture.session.revision();
    let draft = adapter_draft(6, 12, "source", true);
    let preview = adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(std::slice::from_ref(&draft))).unwrap();
    assert!(preview.evidence()[0].dirty());
    assert_eq!(preview.evidence()[0].sample().version().sha256, wire::source_digest(b"dirty source"));
    let row = preview.proposed().rows()[0].clone();
    preview.confirm(&fixture.session).unwrap();
    assert_eq!(fixture.session.revision(), revision);
    assert!(fixture.session.needs_recovery_checkpoint());
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
    assert_eq!(fixture.session.active_document().unwrap().text, "dirty source");
    assert!(adapter_view(&fixture.session).checked_anchor(&fixture.session, &row).unwrap().dirty());
    let detached = adapter_add(&fixture.session, &adapter_draft(6, 12, "source", false));
    assert!(adapter_view(&fixture.session).checked_anchor(&fixture.session, &detached).is_err());
    assert!(adapter_view(&fixture.session).prepare_pending(&fixture.session, &detached, false).is_err());
    let request = AnchorRequest::from_row(&detached);
    let preview = adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Reanchor(&detached, &request)).unwrap();
    fixture
        .session
        .apply_transaction(vec![crate::BufferEdit { path: fixture.main.clone(), before: "dirty source".into(), after: "dirty source extra".into() }])
        .unwrap();
    let bytes = fs::read(&fixture.file).unwrap();
    assert!(preview.confirm(&fixture.session).is_err(), "exact quote with changed live version is stale");
    assert_eq!(fs::read(&fixture.file).unwrap(), bytes);
    fixture
        .session
        .apply_transaction(vec![crate::BufferEdit { path: fixture.main.clone(), before: "dirty source extra".into(), after: "dirty source".into() }])
        .unwrap();
    let preview = adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Reanchor(&detached, &request)).unwrap();
    // Same current buffer/range, but a replaced saved baseline is not the checked sample.
    fs::write(&fixture.main, "outside changes").unwrap();
    let bytes = fs::read(&fixture.file).unwrap();
    assert!(preview.confirm(&fixture.session).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), bytes);
    assert!(adapter_view(&fixture.session).checked_anchor(&fixture.session, &row).is_err());
    assert_eq!(fixture.session.active_document().unwrap().text, "dirty source");
}

#[test]
fn review_exchange_adapter_pending_recovery_blocks_sampling_until_explicit_resolution() {
    let mut fixture = fixture(None);
    adapter_upgrade(&fixture.session);
    let row = adapter_add(&fixture.session, &adapter_draft(0, 6, "source", true));
    fixture
        .session
        .apply_transaction(vec![crate::BufferEdit { path: fixture.main.clone(), before: "source".into(), after: "unsaved source".into() }])
        .unwrap();
    fixture.session.checkpoint_recovery().unwrap();
    drop(fixture.session);
    let mut reopened = Session::with_recovery(fixture.directory.clone());
    reopened.open_project(&fixture.root).unwrap();
    assert!(reopened.has_pending_draft(&fixture.main));
    let bytes = fs::read(&fixture.file).unwrap();
    assert!(adapter_view(&reopened).checked_anchor(&reopened, &row).is_err());
    assert!(adapter_view(&reopened).prepare_pending(&reopened, &row, false).is_err());
    assert!(adapter_view(&reopened).prepare_change(&reopened, LocalChange::Reanchor(&row, &AnchorRequest::from_row(&row))).is_err());
    assert!(reopened.has_pending_draft(&fixture.main));
    assert_eq!(fs::read(&fixture.file).unwrap(), bytes);
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
}

#[test]
fn review_exchange_adapter_explicit_pending_marker_then_controller_verified_clear_only() {
    let fixture = fixture(None);
    adapter_upgrade(&fixture.session);
    let row = adapter_add(&fixture.session, &adapter_draft(0, 6, "source", true));
    let view = adapter_view(&fixture.session);
    let proof = view.checked_anchor(&fixture.session, &row).unwrap();
    let direct = plan_decision(view.state(), &row, DecisionAction::BeginPending(proof.sample())).unwrap();
    assert!(view.publish_controller_verified_decision(&fixture.session, direct).is_err());
    let view = adapter_view(&fixture.session);
    let preview = view.prepare_pending(&fixture.session, &row, false).unwrap();
    assert_eq!(preview.marker().decision, Some(LocalDecision::Pending));
    assert_eq!(adapter_view(&fixture.session).state().rows()[0], row);
    let marker = preview.confirm(&fixture.session, false).unwrap().marker;
    assert_eq!(marker.projection, row.projection);
    let view = adapter_view(&fixture.session);
    assert_eq!(view.state().rows()[0], marker);
    assert!(fixture.session.last_review_receipt.is_none());
    assert!(!fixture.session.active_document().unwrap().dirty);
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
    assert!(adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::RemoveThread(&marker)).is_err());
    assert!(adapter_view(&fixture.session).prepare_pending(&fixture.session, &marker, false).is_err());

    // Here no source edit ever occurred. The caller has verified that condition;
    // the adapter binds only the named metadata cleanup to the exact current view.
    let clear = plan_decision(view.state(), &marker, DecisionAction::ClearPendingAfterVerifiedRollback).unwrap();
    let result = view.publish_controller_verified_decision(&fixture.session, clear).unwrap();
    assert_eq!(result.marker, row);
    assert_eq!(adapter_view(&fixture.session).state().rows()[0], row);
    let view = adapter_view(&fixture.session);
    let reject = plan_decision(view.state(), &row, DecisionAction::RejectProposal).unwrap();
    let result = view.publish_controller_verified_decision(&fixture.session, reject).unwrap();
    assert_eq!(result.marker.decision, Some(LocalDecision::Rejected));
    assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
}

#[test]
fn review_exchange_adapter_invalid_path_ambiguous_sample_and_aggregate_work_limit() {
    let mut fixture = fixture(None);
    adapter_upgrade(&fixture.session);
    let before = fs::read(&fixture.file).unwrap();
    let mut unsafe_draft = adapter_draft(0, 6, "source", true);
    unsafe_draft.anchor.file = "../outside.tex".into();
    assert!(adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(&[unsafe_draft])).is_err());
    let mut missing = adapter_draft(0, 6, "source", true);
    missing.anchor.file = "unindexed.tex".into();
    assert!(adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(&[missing])).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), before);
    fs::write(&fixture.main, "source source").unwrap();
    fixture.session.open_project(&fixture.root).unwrap();
    assert!(adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(&[adapter_draft(0, 6, "source", true)])).is_err());
    let mut large = String::with_capacity(wire::MAX_SOURCE_BYTES as usize);
    large.push_str("source");
    large.extend(std::iter::repeat_n('z', wire::MAX_SOURCE_BYTES as usize - large.len()));
    fs::write(&fixture.main, large).unwrap();
    fixture.session.open_project(&fixture.root).unwrap();
    let drafts: Vec<_> = (0..9).map(|_| adapter_draft(0, 6, "source", true)).collect();
    let result = adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(&drafts));
    assert!(matches!(result, Err(StoreError::Invalid("aggregate review source sample limit exceeded"))));
    assert_eq!(fs::read(&fixture.file).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn review_exchange_adapter_indexed_selected_symlink_and_fifo_are_refused() {
    let mut fixture = fixture(None);
    let selected = fixture.root.join("selected.tex");
    fs::write(&selected, "source").unwrap();
    fixture.session.open_project(&fixture.root).unwrap();
    adapter_upgrade(&fixture.session);
    let mut draft = adapter_draft(0, 6, "source", true);
    draft.anchor.file = "selected.tex".into();
    let preview = adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(std::slice::from_ref(&draft))).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let dummy = outside.path().join("synthetic-dummy.tex");
    fs::write(&dummy, "source").unwrap();
    let before = fs::read(&fixture.file).unwrap();
    fs::remove_file(&selected).unwrap();
    std::os::unix::fs::symlink(&dummy, &selected).unwrap();
    assert!(preview.confirm(&fixture.session).is_err());
    assert!(adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(std::slice::from_ref(&draft))).is_err());
    fs::remove_file(&selected).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, &selected, rustix::fs::Mode::RUSR).unwrap();
    assert!(adapter_view(&fixture.session).prepare_change(&fixture.session, LocalChange::Add(&[draft])).is_err());
    assert_eq!(fs::read(&fixture.file).unwrap(), before);
    assert_eq!(fs::read(&dummy).unwrap(), b"source");
    assert_eq!(fixture.session.documents().len(), 1);
}

#[test]
fn review_exchange_adapter_pending_preview_blocks_unrestored_reference_and_uncertain_cleanup_on_other_source() {
    use crate::local_bib::{LocalBibKind, LocalBibLibrary, LocalBibSelection};

    const ORIGINAL: &str = "@misc{original, title = {Project}}\n";
    const RAW: &str = "@Article{Picked, title = {Synthetic reference}, year = 2026,}";
    for cleanup_uncertain in [false, true] {
        let mut fixture = fixture(None);
        let destination = fixture.root.join("refs.bib");
        fs::write(&destination, ORIGINAL).unwrap();
        fixture.session.open_project(&fixture.root).unwrap();
        let library_dir = tempfile::tempdir().unwrap();
        let library_file = library_dir.path().join("library.bib");
        fs::write(&library_file, format!("{RAW}\n")).unwrap();
        let library =
            LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::Folder, library_dir.path().canonicalize().unwrap()).unwrap()).unwrap();
        let sample = library.preview("library.bib").unwrap();
        adapter_upgrade(&fixture.session);
        let row = adapter_add(&fixture.session, &adapter_draft(0, 6, "source", true));
        let before = fs::read(&fixture.file).unwrap();
        let pending = adapter_view(&fixture.session).prepare_pending(&fixture.session, &row, false).unwrap();

        // Create a genuine manual-only References insertion in a DIFFERENT file
        // after preview, then exercise both non-live forms of the blocking state.
        let plan = fixture.session.prepare_local_bib_import(&library, &sample, "Picked", "refs.bib").unwrap();
        fixture.session.apply_local_bib_import(&library, &sample, plan).unwrap();
        assert_eq!(fixture.session.local_reference_pending_path(), Some(destination.as_path()));
        if cleanup_uncertain {
            fixture.session.recovery.as_mut().unwrap().fail_reference_after_publish = true;
            let error = fixture.session.save_active().unwrap_err();
            assert!(matches!(error, crate::EngineError::LocalReferenceSavePartial { recovery_unverified: true, .. }));
            assert_eq!(fixture.session.reference_cleanup_unverified_path(), Some(destination.as_path()));
            assert!(fs::read_to_string(&destination).unwrap().contains(RAW));
            fixture.session.recovery.as_mut().unwrap().fail_reference_after_publish = false;
            assert!(fixture.session.checkpoint_recovery().is_err());
        } else {
            // Simulate restart before resolving the flagged, durable draft.
            drop(std::mem::replace(&mut fixture.session, Session::new()));
            fixture.session = Session::with_recovery(fixture.directory.clone());
            fixture.session.open_project(&fixture.root).unwrap();
            assert_eq!(fixture.session.pending_recovery_count(), 1);
            assert!(fixture.session.has_pending_draft(&destination));
            assert_eq!(fs::read_to_string(&destination).unwrap(), ORIGINAL);
        }
        assert!(fixture.session.local_reference_pending_path().is_none());
        assert!(fixture.session.has_pending_local_reference());
        assert!(!fixture.session.has_pending_draft(&fixture.main));
        // The unrelated selected source itself still has a valid checked anchor.
        assert!(adapter_view(&fixture.session).checked_anchor(&fixture.session, &row).is_ok());
        let blocked = "finish the pending reference draft before review acceptance";
        assert!(matches!(pending.confirm(&fixture.session, false), Err(StoreError::Conflict(message)) if message == blocked));
        assert!(matches!(
            adapter_view(&fixture.session).prepare_pending(&fixture.session, &row, false),
            Err(StoreError::Conflict(message)) if message == blocked
        ));
        assert_eq!(fs::read(&fixture.file).unwrap(), before);
        assert_eq!(adapter_view(&fixture.session).state().rows()[0], row);
        assert!(fixture.session.has_pending_local_reference());
        assert_eq!(fs::read(&fixture.main).unwrap(), b"source");
        assert_eq!(fs::read(&library_file).unwrap(), format!("{RAW}\n").as_bytes());
    }
}
