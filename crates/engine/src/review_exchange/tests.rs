use super::*;
use serde_json::{Value, json};

const DESIGN: &str = include_str!("../../../../docs/REVIEW-EXCHANGE.en.md");

fn golden_json() -> &'static str {
    let (_, rest) = DESIGN.split_once("```json\n").unwrap();
    rest.split_once("\n```").unwrap().0
}

fn golden() -> ExchangePacket {
    let DecodedPacket::V2(packet) = decode(golden_json().as_bytes()).unwrap() else { panic!("expected v2") };
    packet
}

fn id(value: u64) -> String {
    format!("{value:032x}")
}

fn seal(packet: &mut ExchangePacket) {
    packet.manifest_sha256 = manifest_digest(&packet.source_versions);
    for thread in &mut packet.threads {
        thread.revision = thread_revision(&packet.series_id, thread);
        for reply in &mut thread.replies {
            reply.revision = reply_revision(&packet.series_id, &thread.thread_id, reply);
        }
    }
    packet.payload_sha256 = payload_digest(packet);
}

fn wire(packet: &ExchangePacket) -> Vec<u8> {
    serde_json::to_vec(packet).unwrap()
}

fn reject_json(value: &Value) {
    assert!(decode(&serde_json::to_vec(value).unwrap()).is_err(), "accepted malformed packet: {value}");
}

fn mutate_golden(mutate: impl FnOnce(&mut Value)) {
    let mut value: Value = serde_json::from_str(golden_json()).unwrap();
    mutate(&mut value);
    reject_json(&value);
}

fn make_anchor(path: &str, text: &str, start: u64, end: u64, quote: &str) -> (Anchor, SourceVersion) {
    let sha256 = source_digest(text.as_bytes());
    (
        Anchor { path: path.into(), source_sha256: Some(sha256.clone()), start_char: start, end_char: end, quote: quote.into() },
        SourceVersion { path: path.into(), byte_len: text.len() as u64, sha256 },
    )
}

#[test]
fn review_exchange_golden_document_vector_and_exact_source_bytes() {
    let packet = golden();
    let source = &packet.source_versions[0];
    let thread = &packet.threads[0];
    let reply = &thread.replies[0];
    assert_eq!(source_digest(b"Intro\nResults\n"), "ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85");
    assert_eq!(manifest_digest(&packet.source_versions), "36b0d59c532de3165c164c3680d348e5cb511ee237ac5107369bc3e823619cee");
    assert_eq!(thread_revision(&packet.series_id, thread), "a769a786ffee1e52bc22108383a3a6cb1abff46a9894b3076042dfd9ff7c21ff");
    assert_eq!(reply_revision(&packet.series_id, &thread.thread_id, reply), "efef46d1747e269ce4ff08eb371b03bcc759021d329d5dbcdee8e4c54375ea4d");
    assert_eq!(payload_digest(&packet), "de0099905e11380d843449b4544a0514801882b84cd3ad6f18d84885f1bddb86");
    assert_eq!(match_anchor(&thread.anchor, Some(source), "Intro\nResults\n"), AnchorMatch::Exact);
    assert_eq!(match_anchor(&thread.anchor, Some(source), "Intro\r\nResults\r\n"), AnchorMatch::ChangedVersion);
    assert_eq!(match_anchor(&thread.anchor, Some(source), "\u{feff}Intro\nResults\n"), AnchorMatch::ChangedVersion);
    assert_eq!(decode(&encode_v2(&packet).unwrap()).unwrap(), DecodedPacket::V2(packet.clone()));
    // serde_json::Value's map ordering differs from the documentation's order; formatting
    // and key order are immaterial to identity after the strict concrete parser runs.
    let reordered: Value = serde_json::from_str(golden_json()).unwrap();
    let padded = format!(" \n{}\n ", serde_json::to_string_pretty(&reordered).unwrap());
    assert_eq!(decode(padded.as_bytes()).unwrap(), DecodedPacket::V2(packet));
}

#[test]
fn review_exchange_canonical_arrays_and_independent_reply_revisions() {
    let mut packet = golden();
    let core = packet.threads[0].revision.clone();
    let parent = packet.threads[0].replies[0].reply_id.clone();
    packet.threads[0].replies.push(Reply {
        reply_id: id(2),
        parent_reply_id: Some(parent),
        revision: String::new(),
        base_revision: None,
        order_hint: 4,
        body: "A nested reply.".into(),
    });
    // Multiple checked historical versions of the same relative path are valid.
    let (anchor, version) = make_anchor("chapters/intro.tex", "New Results\n", 4, 11, "Results");
    packet.source_versions.push(version);
    packet.threads.push(Thread {
        thread_id: id(3),
        revision: String::new(),
        base_revision: None,
        anchor,
        body: "Second version.".into(),
        proposal: Some(String::new()), // deleting a quote is a valid proposal
        status: Status::Resolved,
        replies: vec![],
    });
    seal(&mut packet);
    assert_eq!(packet.threads[0].revision, core);
    let canonical = packet.payload_sha256.clone();
    let manifest = packet.manifest_sha256.clone();
    let normal_bytes = encode_v2(&packet).unwrap();
    packet.source_versions.reverse();
    packet.threads[0].replies.reverse(); // parent can occur after its child in a wire array
    packet.threads.reverse();
    assert_eq!(manifest_digest(&packet.source_versions), manifest);
    assert_eq!(payload_digest(&packet), canonical);
    assert_ne!(encode_v2(&packet).unwrap(), normal_bytes);
    assert_eq!(decode(&encode_v2(&packet).unwrap()).unwrap(), DecodedPacket::V2(packet));
}

#[test]
fn review_exchange_rejects_duplicate_unknown_missing_and_wrong_type_json_fields() {
    let text = golden_json();
    for (from, to) in [
        ("\"version\": 2", "\"version\": 2, \"version\": 2"),
        ("\"body\": \"Clarify the result.\"", "\"body\": \"Clarify the result.\", \"body\": \"Clarify the result.\""),
        ("\"parent_reply_id\": null", "\"parent_reply_id\": null, \"parent_reply_id\": null"),
        (
            "\"source_sha256\": \"ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85\"",
            "\"source_sha256\": \"ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85\", \"source_sha256\": \"ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85\"",
        ),
    ] {
        let duplicate = text.replacen(from, to, 1);
        assert_ne!(duplicate, text);
        assert!(decode(duplicate.as_bytes()).is_err(), "accepted duplicate field {from}");
    }
    for mutate in [
        |v: &mut Value| v["network"] = json!("untrusted"),
        |v: &mut Value| v["threads"][0]["decision"] = json!("accepted"),
        |v: &mut Value| v["threads"][0]["anchor"]["root"] = json!("/outside"),
        |v: &mut Value| v["threads"][0]["replies"][0]["author"] = json!("untrusted"),
        |v: &mut Value| v["source_versions"][0]["extra"] = json!(true),
        |v: &mut Value| v["version"] = json!(3),
        |v: &mut Value| v["format"] = json!("another-format"),
        |v: &mut Value| v["threads"][0]["status"] = json!("pending"),
        |v: &mut Value| v["threads"][0]["status"] = json!({"open": null}),
        |v: &mut Value| v["threads"][0]["anchor"]["start_char"] = json!(6.0),
        |v: &mut Value| v["threads"][0]["anchor"]["start_char"] = json!(-1),
        |v: &mut Value| v["threads"][0]["replies"][0]["order_hint"] = json!(0.0),
        |v: &mut Value| v["source_versions"][0]["byte_len"] = json!(14.5),
    ] {
        mutate_golden(mutate);
    }
    // Missing null is not equivalent to explicit null, even when the digest would
    // otherwise match the golden record under serde's usual Option behavior.
    mutate_golden(|v| {
        v.as_object_mut().unwrap().remove("previous_exchange_id");
    });
    mutate_golden(|v| {
        v["threads"][0].as_object_mut().unwrap().remove("base_revision");
    });
    for field in ["parent_reply_id", "base_revision"] {
        mutate_golden(|v| {
            v["threads"][0]["replies"][0].as_object_mut().unwrap().remove(field);
        });
    }
    let mut detached = golden();
    detached.source_versions.clear();
    detached.threads[0].anchor.source_sha256 = None;
    detached.threads[0].proposal = None;
    seal(&mut detached);
    assert!(encode_v2(&detached).is_ok());
    let mut value = serde_json::to_value(&detached).unwrap();
    value["threads"][0]["anchor"].as_object_mut().unwrap().remove("source_sha256");
    reject_json(&value);
    let mut value = serde_json::to_value(&detached).unwrap();
    value["threads"][0].as_object_mut().unwrap().remove("proposal");
    reject_json(&value);
    assert!(decode(b"null").is_err());
    assert!(decode(b"{\"version\":1,\"comments\":[\xff]}").is_err());
    assert!(decode(format!("{text} []").as_bytes()).is_err());
}

#[test]
fn review_exchange_objects_cannot_be_replaced_by_positional_arrays() {
    // Every positional value below would have the same semantic fields/digests if a
    // serde struct's default sequence representation were accepted. The wire type
    // is nevertheless invalid: all records are exact JSON objects.
    mutate_golden(|v| {
        let item = &v["source_versions"][0];
        v["source_versions"][0] = json!([item["path"], item["byte_len"], item["sha256"]]);
    });
    mutate_golden(|v| {
        let item = &v["threads"][0]["anchor"];
        v["threads"][0]["anchor"] = json!([item["path"], item["source_sha256"], item["start_char"], item["end_char"], item["quote"]]);
    });
    mutate_golden(|v| {
        let item = &v["threads"][0]["replies"][0];
        v["threads"][0]["replies"][0] =
            json!([item["reply_id"], item["parent_reply_id"], item["revision"], item["base_revision"], item["order_hint"], item["body"]]);
    });
    mutate_golden(|v| {
        let item = &v["threads"][0];
        v["threads"][0] = json!([
            item["thread_id"],
            item["revision"],
            item["base_revision"],
            item["anchor"],
            item["body"],
            item["proposal"],
            item["status"],
            item["replies"]
        ]);
    });
    let mut legacy = legacy_value();
    legacy["replies"][1] = json!(["Thanks.", 0]);
    reject_json(&json!([legacy]));
    let legacy = legacy_value();
    reject_json(&json!([[
        legacy["file"],
        legacy["start"],
        legacy["end"],
        legacy["quote"],
        legacy["text"],
        legacy["resolved"],
        legacy["replies"],
        legacy["suggestion"],
        legacy["decision"]
    ]]));
}

#[test]
fn review_exchange_recomputes_all_fingerprints_and_checks_manifest_references() {
    for mutate in [
        |v: &mut Value| v["manifest_sha256"] = json!("0".repeat(64)),
        |v: &mut Value| v["payload_sha256"] = json!("0".repeat(64)),
        |v: &mut Value| v["threads"][0]["revision"] = json!("0".repeat(64)),
        |v: &mut Value| v["threads"][0]["replies"][0]["revision"] = json!("0".repeat(64)),
        |v: &mut Value| v["threads"][0]["body"] = json!("changed"),
        |v: &mut Value| v["threads"][0]["replies"][0]["body"] = json!("changed"),
        |v: &mut Value| v["source_versions"][0]["byte_len"] = json!(15),
        |v: &mut Value| v["threads"][0]["anchor"]["quote"] = json!("Example"),
        |v: &mut Value| v["threads"][0]["proposal"] = Value::Null,
        |v: &mut Value| v["threads"][0]["status"] = json!("resolved"),
        |v: &mut Value| v["exchange_id"] = json!("f".repeat(32)),
        |v: &mut Value| v["series_id"] = json!("A".repeat(32)),
    ] {
        mutate_golden(mutate);
    }
    let mut packet = golden();
    packet.source_versions.push(packet.source_versions[0].clone());
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    let mut packet = golden();
    packet.source_versions[0].byte_len = 1;
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "anchor cannot fit in one byte");
    let mut packet = golden();
    packet.source_versions[0].byte_len = MAX_SOURCE_BYTES + 1;
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    let mut packet = golden();
    packet.source_versions[0].path = "other.tex".into();
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "missing exact path/version tuple");
    let mut packet = golden();
    let mut extra = packet.source_versions[0].clone();
    extra.path = "unreferenced.tex".into();
    packet.source_versions.push(extra);
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    let mut packet = golden();
    packet.threads[0].anchor.source_sha256 = None;
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "detached anchors cannot authorize unrelated manifest tuples");
    packet.source_versions.clear();
    seal(&mut packet);
    assert!(encode_v2(&packet).is_ok());
}

#[test]
fn review_exchange_portable_path_grammar_no_normalization_or_repairs() {
    for path in [
        "",
        "/",
        "/main.tex",
        "//server/share/main.tex",
        "C:/main.tex",
        "C:main.tex",
        r"\\server\main.tex",
        r"dir\main.tex",
        "a//main.tex",
        "./main.tex",
        "a/./main.tex",
        "a/../main.tex",
        "a/main.tex/",
        "a/main.tex:stream",
        "a /main.tex",
        "a./main.tex",
        "a/main.tex.",
        "a/main.tex ",
        "a/CON.tex",
        "a/prn.tex",
        "a/AUX",
        "a/nUL.tex",
        "a/COM1.tex",
        "a/com¹.tex",
        "a/LPT².tex",
        "a/LPT9.tex",
        "a/CONIN$.tex",
        "a/CONOUT$.tex",
        "a/CLOCK$.tex",
        "a/CON .tex",
        "a/b<.tex",
        "a/b>.tex",
        "a/b\".tex",
        "a/b|.tex",
        "a/b?.tex",
        "a/b*.tex",
        "a/\0.tex",
        "a/\r.tex",
        "a/\u{85}.tex",
    ] {
        assert!(validate_path(path).is_err(), "accepted {path:?}");
    }
    assert!(validate_path(&format!("{}a.tex", "a/".repeat(MAX_PATH_COMPONENTS))).is_err());
    assert!(validate_path(&format!("{}a.tex", "a/".repeat(MAX_PATH_COMPONENTS - 1))).is_ok());
    assert!(validate_path(&format!("{}/a.tex", "x".repeat(MAX_PATH_BYTES))).is_err());
    for path in ["chapters/Nghiên cứu.tex", "é.tex", "e\u{301}.tex", "a/%2e%2e.tex", "~literal/CHAPTER.TEX", "a/COM0.tex", "a/concept.tex"] {
        assert!(validate_path(path).is_ok(), "rejected literal {path:?}");
    }
    assert!(validate_path(&"x".repeat(MAX_PATH_BYTES)).is_ok());
    let source = golden().source_versions[0].clone();
    let mut other = source.clone();
    other.path = "é.tex".into();
    let composed = manifest_digest(&[other.clone()]);
    other.path = "e\u{301}.tex".into();
    assert_ne!(composed, manifest_digest(&[other]));
    let mut packet = golden();
    packet.source_versions[0].path = "image.png".into();
    packet.threads[0].anchor.path = "image.png".into();
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "initial v2 only supports source kinds");
}

#[test]
fn review_exchange_scalar_anchor_requires_exact_version_range_and_unique_overlapping_quote() {
    let text = "🦀é\u{301} kết quả\r\n";
    let (mut anchor, version) = make_anchor("main.tex", text, 1, 3, "é\u{301}");
    assert_eq!(match_anchor(&anchor, Some(&version), text), AnchorMatch::Exact);
    assert_eq!(match_anchor(&anchor, Some(&version), "🦀é\u{301} kết quả\n"), AnchorMatch::ChangedVersion);
    anchor.start_char = 0;
    anchor.end_char = 2;
    assert_eq!(match_anchor(&anchor, Some(&version), text), AnchorMatch::Invalid, "never relocate a stale scalar offset");
    anchor.source_sha256 = None;
    assert_eq!(match_anchor(&anchor, None, text), AnchorMatch::Detached);
    let (anchor, version) = make_anchor("main.tex", "aaa", 0, 2, "aa");
    assert_eq!(match_anchor(&anchor, Some(&version), "aaa"), AnchorMatch::Ambiguous);
    let (anchor, version) = make_anchor("main.tex", "aaa", 1, 3, "aa");
    assert_eq!(match_anchor(&anchor, Some(&version), "aaa"), AnchorMatch::Ambiguous);
    let (anchor, mut version) = make_anchor("main.tex", "abc abc", 0, 3, "abc");
    assert_eq!(match_anchor(&anchor, Some(&version), "abc abc"), AnchorMatch::Ambiguous);
    version.path = "other.tex".into();
    assert_eq!(match_anchor(&anchor, Some(&version), "abc abc"), AnchorMatch::Invalid);
    let (anchor, version) = make_anchor("main.tex", "abc", 0, 3, "abc");
    assert_eq!(match_anchor(&anchor, Some(&version), "abcd"), AnchorMatch::ChangedVersion);
    assert_eq!(match_anchor(&anchor, None, "abc"), AnchorMatch::Invalid);
}

fn reply(id_number: u64, parent: Option<u64>) -> Reply {
    Reply {
        reply_id: id(id_number),
        parent_reply_id: parent.map(id),
        revision: String::new(),
        base_revision: None,
        order_hint: id_number,
        body: "Reply".into(),
    }
}

#[test]
fn review_exchange_reply_graph_duplicate_ids_and_known_base_ownership() {
    let mut packet = golden();
    packet.threads[0].replies = (0..=MAX_REPLY_DEPTH as u64).map(|n| reply(n + 1, (n > 0).then_some(n))).collect();
    seal(&mut packet);
    assert!(validate_packet(&packet).is_ok());
    packet.threads[0].replies.push(reply(MAX_REPLY_DEPTH as u64 + 2, Some(MAX_REPLY_DEPTH as u64 + 1)));
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    for invalid in
        [vec![reply(1, Some(2)), reply(2, Some(1))], vec![reply(1, Some(1))], vec![reply(1, Some(2))], vec![reply(1, None), reply(1, None)]]
    {
        let mut packet = golden();
        packet.threads[0].replies = invalid;
        seal(&mut packet);
        assert!(validate_packet(&packet).is_err());
    }
    let mut packet = golden();
    let another = packet.threads[0].clone();
    packet.threads.push(another);
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "duplicate thread ID");
    packet.threads[1].thread_id = id(7);
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "reply IDs are globally unique within a series");
    packet.threads[1].replies = vec![reply(8, None)];
    packet.threads[0].replies[0].parent_reply_id = Some(id(8));
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "foreign parent");
    let mut packet = golden();
    packet.threads[0].base_revision = Some(packet.threads[0].replies[0].revision.clone());
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "base cannot name another entity");
    let mut packet = golden();
    packet.threads[0].replies[0].base_revision = Some(packet.threads[0].revision.clone());
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "reply base cannot name core");
    let mut packet = golden();
    packet.threads[0].base_revision = Some("a".repeat(64));
    packet.threads[0].replies[0].base_revision = Some("b".repeat(64));
    seal(&mut packet);
    assert!(validate_packet(&packet).is_ok(), "unknown bases remain untrusted divergence candidates");
    packet.previous_exchange_id = Some(packet.exchange_id.clone());
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
}

#[test]
fn review_exchange_byte_count_and_scalar_limits_are_fail_closed() {
    assert!(matches!(decode(&vec![b' '; MAX_PACKET_BYTES + 1]), Err(CodecError::TooLarge)));
    let mut packet = golden();
    packet.threads[0].body = " ".repeat(10);
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    packet.threads[0].body = "🦀".repeat(MAX_TEXT_CHARS);
    seal(&mut packet);
    assert!(encode_v2(&packet).is_ok());
    packet.threads[0].body.push('🦀');
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    let mut packet = golden();
    packet.threads[0].anchor.end_char = MAX_SOURCE_BYTES + 1;
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    let mut packet = golden();
    packet.threads[0].replies = (0..=MAX_REPLIES_PER_THREAD).map(|n| reply(n as u64 + 1, None)).collect();
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    assert!(decode(&wire(&packet)).is_err());
    let mut packet = golden();
    let template = packet.threads[0].clone();
    packet.threads = (0..=MAX_THREADS).map(|n| Thread { thread_id: id(n as u64 + 1), replies: vec![], ..template.clone() }).collect();
    seal(&mut packet);
    let too_many = wire(&packet);
    assert!(too_many.len() < MAX_PACKET_BYTES);
    assert!(validate_packet(&packet).is_err());
    assert!(decode(&too_many).is_err());
    let mut packet = golden();
    packet.source_versions = vec![packet.source_versions[0].clone(); MAX_SOURCE_VERSIONS + 1];
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err());
    assert!(decode(&wire(&packet)).is_err());
    let mut packet = golden();
    packet.threads = (0..16)
        .map(|n| Thread {
            thread_id: id(n + 1),
            replies: (0..MAX_REPLIES_PER_THREAD).map(|i| reply(n * MAX_REPLIES_PER_THREAD as u64 + i as u64 + 1, None)).collect(),
            ..template.clone()
        })
        .collect();
    seal(&mut packet);
    assert!(validate_packet(&packet).is_err(), "aggregate per-packet limit is separate from per-thread limit");
    let mut packet = golden();
    packet.threads =
        (0..50).map(|n| Thread { thread_id: id(n + 1), body: "x".repeat(MAX_TEXT_CHARS), replies: vec![], ..template.clone() }).collect();
    seal(&mut packet);
    assert!(matches!(encode_v2(&packet), Err(CodecError::TooLarge)));
}

fn legacy_value() -> Value {
    json!({
        "file": "chapters/intro.tex", "start": 6, "end": 13, "quote": "Results", "text": "Clarify the result.",
        "resolved": false, "suggestion": "Findings", "replies": ["Will review.", {"text": "Thanks.", "parent":0}],
        "decision": "accepted"
    })
}

fn decode_legacy_value(value: &Value) -> Vec<LegacyComment> {
    let DecodedPacket::Legacy(comments) = decode(&serde_json::to_vec(value).unwrap()).unwrap() else { panic!("expected legacy packet") };
    comments
}

#[test]
fn review_exchange_legacy_complete_fingerprint_roundtrip_strips_decisions() {
    let record = legacy_value();
    let bare = decode_legacy_value(&json!([record.clone()]));
    let wrapped = decode_legacy_value(&json!({"version": 1, "comments": [record.clone()]}));
    assert_eq!(bare, wrapped);
    assert_eq!(bare[0].replies[0].parent, None);
    assert_eq!(bare[0].replies[1].parent, Some(0));
    assert!(!bare[0].resolved, "even a terminal imported decision is not authority to set shared status");
    // Independently generated from the normative framing, including both replies and status.
    assert_eq!(legacy_digest(&bare[0]), "0cffb98505f10fd22478dd05bbff0e2ea88c3bad817ad4d60c7a597f173cea94");
    let encoded = encode_legacy(&bare).unwrap();
    assert!(!std::str::from_utf8(&encoded).unwrap().contains("decision"));
    assert_eq!(decode(&encoded).unwrap(), DecodedPacket::Legacy(bare.clone()));
    let mut equivalent = record.clone();
    equivalent["decision"] = json!("pending");
    equivalent["replies"][0] = json!({"text": "Will review."});
    assert_eq!(decode_legacy_value(&json!([equivalent.clone()])), bare);
    reject_json(&json!([record.clone(), equivalent])); // ambiguous identical portable multiplicities
    let mut changed = record.clone();
    changed["replies"][1]["text"] = json!("Different reply");
    let distinct = decode_legacy_value(&json!([record.clone(), changed.clone()]));
    assert_ne!(legacy_digest(&distinct[0]), legacy_digest(&distinct[1]));
    changed = record.clone();
    changed["resolved"] = json!(true);
    let distinct = decode_legacy_value(&json!([record, changed]));
    assert_ne!(legacy_digest(&distinct[0]), legacy_digest(&distinct[1]));
    let old = json!([{"file":"main.tex","start":0,"end":1,"quote":"x","text":"old","resolved":false}]);
    let old = decode_legacy_value(&old);
    assert!(old[0].replies.is_empty() && old[0].suggestion.is_none());
}

#[test]
fn review_exchange_legacy_rejects_invalid_parents_unknown_duplicate_and_oversize() {
    for parent in [json!(-1), json!(1), json!(2), json!(99), json!(0.0)] {
        let mut record = legacy_value();
        record["replies"][1]["parent"] = parent;
        reject_json(&json!([record]));
    }
    let mut record = legacy_value();
    record["replies"] = json!([{"text":"first","parent":1}, {"text":"second","parent":0}]);
    reject_json(&json!([record]));
    let mut record = legacy_value();
    record["replies"] = Value::Array((0..=MAX_REPLY_DEPTH + 1).map(|n| json!({"text":"reply","parent":n.checked_sub(1)})).collect());
    reject_json(&json!([record]));
    let mut record = legacy_value();
    record["replies"] = Value::Array((0..=MAX_REPLIES_PER_THREAD).map(|_| json!("reply")).collect());
    reject_json(&json!([record]));
    for (field, value) in [
        ("decision", json!("unknown")),
        ("decision", json!({"accepted": null})),
        ("file", json!("../outside.tex")),
        ("end", json!(99)),
        ("text", json!(" ")),
        ("quote", json!("")),
        ("suggestion", json!("x".repeat(MAX_TEXT_CHARS + 1))),
        ("extra", json!("not supported")),
    ] {
        let mut record = legacy_value();
        record[field] = value;
        reject_json(&json!([record]));
    }
    let mut record = legacy_value();
    record["replies"][1]["extra"] = json!(true);
    reject_json(&json!([record]));
    let raw = serde_json::to_string(&legacy_value()).unwrap();
    for (field, duplicate) in [
        ("\"text\":\"Clarify the result.\"", "\"text\":\"Clarify the result.\",\"text\":\"Clarify the result.\""),
        ("\"parent\":0", "\"parent\":0,\"parent\":0"),
    ] {
        let invalid = raw.replacen(field, duplicate, 1);
        assert_ne!(invalid, raw);
        assert!(decode(format!("[{invalid}]").as_bytes()).is_err(), "duplicate legacy member {field}");
    }
    reject_json(&json!({"version": 1, "comments": [], "extra": true}));
    reject_json(&json!({"version": 3, "comments": []}));
    let many = Value::Array(
        (0..16)
            .map(|index| {
                let mut record = legacy_value();
                record["text"] = json!(format!("Record {index}"));
                record["replies"] = Value::Array((0..MAX_REPLIES_PER_THREAD).map(|_| json!("reply")).collect());
                record
            })
            .collect(),
    );
    assert!(serde_json::to_vec(&many).unwrap().len() < MAX_PACKET_BYTES);
    reject_json(&many);
}

#[test]
fn review_exchange_opaque_id_format() {
    assert_eq!(hex(&[0, 1, 10, 15, 16, 255]), "00010a0f10ff");
    let value = new_id().unwrap();
    assert!(validate_id(&value).is_ok());
    assert!(validate_id(&value.to_ascii_uppercase()).is_err() || value.bytes().all(|b| b.is_ascii_digit()));
    assert!(validate_id("0000000000000000000000000000000").is_err());
}
