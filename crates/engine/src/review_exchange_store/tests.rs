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
        assert!(plan_remove_thread(plan.after(), &protected.local_id).is_err());
        assert!(plan_remove_reply(plan.after(), &protected.local_id, &protected.local_reply_ids[0]).is_err());
    }
}

#[test]
fn review_exchange_store_tombstones_do_not_resurrect_thread_or_reply_and_no_implicit_reparent() {
    let (state, packet) = first();
    let row = state.rows()[0].clone();
    let removed = plan_remove_thread(&state, &row.local_id).unwrap();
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
    let removed_reply = plan_remove_reply(&state, &row.local_id, &row.local_reply_ids[0]).unwrap();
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
    assert!(plan_remove_reply(active_child.after(), &row.local_id, &row.local_reply_ids[0]).is_err());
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
    let removed = plan_remove_thread(copied.after(), &new_row.local_id).unwrap();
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
