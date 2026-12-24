use super::*;
use crate::BufferEdit;
use std::fs;

const MAIN: &str = "Intro\nResults\nprivate suffix";
const LIVE: &str = "Intro\nResults\nunsaved suffix";
fn id(value: u64) -> String {
    format!("{value:032x}")
}
fn pool(first: u64, count: usize) -> IdPool {
    IdPool::from_ids((first..first + count as u64).map(id).collect()).unwrap()
}
fn new_packet() -> wire::ExchangePacket {
    wire::ExchangePacket {
        format: wire::FORMAT.into(),
        version: wire::VERSION,
        series_id: id(100),
        exchange_id: id(101),
        previous_exchange_id: None,
        manifest_sha256: String::new(),
        payload_sha256: String::new(),
        source_versions: Vec::new(),
        threads: Vec::new(),
    }
}
fn thread(packet: &mut wire::ExchangePacket, number: u64, path: &str, source: Option<&str>) {
    let source_sha256 = source.map(|text| {
        let version = SourceVersion { path: path.into(), byte_len: text.len() as u64, sha256: wire::source_digest(text.as_bytes()) };
        if !packet.source_versions.contains(&version) {
            packet.source_versions.push(version.clone());
        }
        version.sha256
    });
    packet.threads.push(Thread {
        thread_id: id(number),
        revision: String::new(),
        base_revision: None,
        anchor: wire::Anchor { path: path.into(), source_sha256, start_char: 6, end_char: 13, quote: "Results".into() },
        body: format!("feedback {number}"),
        proposal: Some("Replacement".into()),
        status: Status::Open,
        replies: Vec::new(),
    });
}
fn seal(packet: &mut wire::ExchangePacket) {
    for thread in &mut packet.threads {
        thread.revision = wire::thread_revision(&packet.series_id, thread);
        for reply in &mut thread.replies {
            reply.revision = wire::reply_revision(&packet.series_id, &thread.thread_id, reply);
        }
    }
    packet.manifest_sha256 = wire::manifest_digest(&packet.source_versions);
    packet.payload_sha256 = wire::payload_digest(packet);
}
fn main_packet(source: Option<&str>) -> wire::ExchangePacket {
    let mut packet = new_packet();
    thread(&mut packet, 200, "main.tex", source);
    seal(&mut packet);
    packet
}
fn v2(link_new_series: bool) -> ImportChoice {
    ImportChoice::V2 { series_id: id(100), link_new_series }
}
fn requested(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    state_dir: PathBuf,
    packet_dir: PathBuf,
    packet_file: PathBuf,
    store_file: PathBuf,
    session: Session,
}
impl Fixture {
    fn new(upgraded: bool) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap().join("project");
        let state_dir = temp.path().canonicalize().unwrap().join("recovery");
        let packet_dir = temp.path().canonicalize().unwrap().join("chosen-packets");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&packet_dir).unwrap();
        fs::create_dir(root.join("sections")).unwrap();
        fs::write(root.join("main.tex"), MAIN).unwrap();
        fs::write(root.join("other.tex"), "Intro\nResults\nother private text").unwrap();
        fs::write(root.join("sections/selected.tex"), MAIN).unwrap();
        let mut session = Session::with_recovery(state_dir.clone());
        session.open_project(&root).unwrap();
        let store_file = state_dir.join(state_io::test_name(&root));
        if upgraded {
            let snapshot = StoreSnapshot::load(&session).unwrap();
            let plan = snapshot.plan_upgrade(pool(1, 0)).unwrap();
            assert!(matches!(snapshot.publish_upgrade(&session, plan).unwrap(), Publication::Published { .. }));
        }
        Self { _temp: temp, root, state_dir, packet_file: packet_dir.join("feedback.json"), packet_dir, store_file, session }
    }
    fn write_packet(&self, packet: &wire::ExchangePacket) {
        fs::write(&self.packet_file, wire::encode_v2(packet).unwrap()).unwrap();
    }
    fn store_bytes(&self) -> Vec<u8> {
        fs::read(&self.store_file).unwrap()
    }
    fn selection(&self) -> ImportSelection {
        ImportSelection::open(&self.session, &self.packet_file, false).unwrap()
    }
    fn preview(&self, choice: ImportChoice, paths: &[&str], ids: IdPool) -> ImportPreview {
        self.selection().prepare(&self.session, choice, &requested(paths), ids, false).unwrap()
    }
    fn dirty(&mut self, text: &str) {
        self.session.apply_transaction(vec![BufferEdit { path: self.root.join("main.tex"), before: MAIN.into(), after: text.into() }]).unwrap();
    }
    fn state(&self) -> LocalState {
        let snapshot = StoreSnapshot::load(&self.session).unwrap();
        let StoreContents::Versioned(state) = snapshot.contents() else { panic!("expected versioned review store") };
        state.as_ref().clone()
    }
    fn draft_file(&self) -> PathBuf {
        let name = state_io::test_name(&self.root);
        self.state_dir.join(name.trim_start_matches("comments-").trim_end_matches(".json")).join("drafts.json")
    }
}

#[test]
fn review_exchange_import_preview_cancel_selection_and_preview_no_writes_or_extra_path_reads() {
    let fixture = Fixture::new(true);
    let mut packet = main_packet(Some(MAIN));
    thread(&mut packet, 210, "other.tex", None);
    thread(&mut packet, 220, "main.tex", Some(MAIN));
    seal(&mut packet);
    fixture.write_packet(&packet);
    let before = fixture.store_bytes();
    let revision = fixture.session.revision();
    let selection = fixture.selection();
    assert_eq!(selection.packet(), &wire::DecodedPacket::V2(packet));
    assert!(selection.state().rows().is_empty());
    drop(selection);
    assert_eq!(fixture.store_bytes(), before);
    assert!(fixture.selection().prepare(&fixture.session, v2(true), &requested(&["sections/selected.tex"]), pool(1, 8), false).is_err());
    assert!(fixture.selection().prepare(&fixture.session, v2(true), &requested(&["main.tex", "main.tex"]), pool(1, 8), false).is_err());
    #[cfg(unix)]
    {
        let other = fixture.root.join("other.tex");
        fs::remove_file(&other).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &other, rustix::fs::Mode::RUSR).unwrap();
    }
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 8));
    assert_eq!(preview.samples.paths.len(), 1); // two anchors, one path/sample
    assert_eq!(preview.samples.paths[0].relative, "main.tex");
    assert_eq!(preview.anchors().len(), 3);
    assert!(matches!(preview.anchors()[0].status, ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::Exact, .. }));
    assert_eq!(preview.anchors()[1].status, ImportSampleStatus::NotSampled);
    assert!(matches!(preview.anchors()[2].status, ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::Exact, .. }));
    assert_eq!(preview.samples.proofs.len(), 2);
    assert_eq!(preview.proposed().rows().len(), 3);
    drop(preview);
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(fixture.session.revision(), revision);
    assert_eq!(fixture.session.active_document().unwrap().text, MAIN);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
    assert!(!fixture.draft_file().exists());
}

#[test]
fn review_exchange_import_preview_confirms_metadata_only_with_dirty_live_original_and_exact_replay() {
    let mut fixture = Fixture::new(true);
    fixture.dirty(LIVE);
    fixture.session.checkpoint_recovery().unwrap();
    fixture.write_packet(&main_packet(Some(LIVE)));
    let draft = fs::read(fixture.draft_file()).unwrap();
    let before = fixture.store_bytes();
    let revision = fixture.session.revision();
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 8));
    assert!(matches!(
        preview.anchors()[0].status,
        ImportSampleStatus::Sampled { dirty: true, version_match: wire::AnchorMatch::Exact, literal_range: wire::AnchorMatch::Exact, .. }
    ));
    assert_eq!(preview.samples.proofs.len(), 1);
    let expected = preview.proposed().clone();
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(preview.confirm(&fixture.session, false).unwrap(), Publication::Published { backup: None });
    assert_eq!(fixture.state(), expected);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
    assert_eq!(fixture.session.active_document().unwrap().text, LIVE);
    assert!(fixture.session.active_document().unwrap().dirty);
    assert_eq!(fixture.session.revision(), revision);
    assert_eq!(fs::read(fixture.draft_file()).unwrap(), draft);
    let stored = fixture.store_bytes();
    let replay = fixture.preview(v2(false), &["main.tex"], pool(50, 0));
    assert_eq!(replay.summary().replays, 1);
    assert_eq!(replay.confirm(&fixture.session, false).unwrap(), Publication::Unchanged);
    assert_eq!(fixture.store_bytes(), stored);
}

#[test]
fn review_exchange_import_preview_detached_historical_ambiguous_and_unavailable_are_not_source_evidence() {
    let fixture = Fixture::new(true);
    let mut packet = main_packet(Some("Intro\nResults\nold suffix"));
    thread(&mut packet, 210, "main.tex", None);
    thread(&mut packet, 220, "missing.tex", Some(MAIN));
    thread(&mut packet, 230, "other.tex", Some("Intro\nResults\nResults"));
    fs::write(fixture.root.join("other.tex"), "Intro\nResults\nResults").unwrap();
    seal(&mut packet);
    fixture.write_packet(&packet);
    let preview = fixture.preview(v2(true), &["main.tex", "other.tex", "missing.tex"], pool(1, 8));
    assert!(preview.samples.proofs.is_empty());
    assert!(matches!(
        preview.anchors()[0].status,
        ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::ChangedVersion, literal_range: wire::AnchorMatch::Exact, .. }
    ));
    assert!(matches!(
        preview.anchors()[1].status,
        ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::Detached, literal_range: wire::AnchorMatch::Exact, .. }
    ));
    assert!(matches!(preview.anchors()[2].status, ImportSampleStatus::Unavailable { .. }));
    assert!(matches!(
        preview.anchors()[3].status,
        ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::Ambiguous, literal_range: wire::AnchorMatch::Ambiguous, .. }
    ));
    let expected = preview.proposed().clone();
    assert_eq!(preview.confirm(&fixture.session, false).unwrap(), Publication::Published { backup: None });
    let state = fixture.state();
    assert_eq!(state, expected);
    assert!(state.rows()[1].source_version(&state).is_none()); // no automatic reanchor of detached record
    assert_eq!(state.rows()[0].source_version(&state).unwrap().sha256, wire::source_digest(b"Intro\nResults\nold suffix"));
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
    assert_eq!(fs::read(fixture.root.join("other.tex")).unwrap(), b"Intro\nResults\nResults");
}

#[test]
fn review_exchange_import_preview_stale_dirty_disk_original_editor_revision_and_receipt_fail_closed() {
    let mut fixture = Fixture::new(true);
    fixture.dirty(LIVE);
    fixture.write_packet(&main_packet(Some(LIVE)));
    let before = fixture.store_bytes();
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    fs::write(fixture.root.join("main.tex"), "external disk edit").unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), b"external disk edit");
    assert_eq!(fixture.session.active_document().unwrap().text, LIVE);
    // If initially conflicting, preview is visibly unavailable and cannot
    // silently become exact on confirmation even if the disk is repaired.
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    assert!(matches!(preview.anchors()[0].status, ImportSampleStatus::Unavailable { .. }));
    fs::write(fixture.root.join("main.tex"), MAIN).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    fixture
        .session
        .apply_transaction(vec![BufferEdit { path: fixture.root.join("main.tex"), before: LIVE.into(), after: "editor changed".into() }])
        .unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    let preview = fixture.preview(v2(true), &[], pool(1, 4));
    assert!(preview.confirm(&fixture.session, true).is_err()); // actual controller live receipt flag
    assert_eq!(fixture.store_bytes(), before);
    assert!(ImportSelection::open(&fixture.session, &fixture.packet_file, true).is_err());
}

#[test]
fn review_exchange_import_preview_unrestored_recovery_cannot_supply_or_silently_change_source_evidence() {
    let mut fixture = Fixture::new(true);
    fixture.write_packet(&main_packet(Some(MAIN)));
    let before = fixture.store_bytes();
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    fixture.dirty(LIVE);
    fixture.session.checkpoint_recovery().unwrap();
    let draft = fs::read(fixture.draft_file()).unwrap();
    let previous = std::mem::replace(&mut fixture.session, Session::new());
    drop(previous);
    fixture.session = Session::with_recovery(fixture.state_dir.clone());
    fixture.session.open_project(&fixture.root).unwrap();
    assert!(fixture.session.has_pending_draft(&fixture.root.join("main.tex")));
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    assert!(matches!(&preview.anchors()[0].status, ImportSampleStatus::Unavailable { reason } if reason.contains("pending recovery")));
    assert!(preview.samples.proofs.is_empty());
    // An unavailable anchor can still be imported as explicitly reviewed metadata.
    assert!(matches!(preview.confirm(&fixture.session, false).unwrap(), Publication::Published { .. }));
    assert!(fixture.session.has_pending_draft(&fixture.root.join("main.tex")));
    assert_eq!(fs::read(fixture.draft_file()).unwrap(), draft);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
}

#[test]
fn review_exchange_import_preview_unsupported_oversize_choice_and_exact_packet_bytes_fail_closed() {
    let fixture = Fixture::new(true);
    let before = fixture.store_bytes();
    fs::write(&fixture.packet_file, b"{\"format\":\"pho-typeset-review-exchange\",\"version\":99}").unwrap();
    assert!(ImportSelection::open(&fixture.session, &fixture.packet_file, false).is_err());
    fs::write(&fixture.packet_file, vec![b' '; wire::MAX_PACKET_BYTES + 1]).unwrap();
    assert!(ImportSelection::open(&fixture.session, &fixture.packet_file, false).is_err());
    let mut invalid = main_packet(Some(MAIN));
    invalid.threads[0].anchor.path = "../outside.tex".into();
    fs::write(&fixture.packet_file, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(ImportSelection::open(&fixture.session, &fixture.packet_file, false).is_err());
    fixture.write_packet(&main_packet(Some(MAIN)));
    assert!(
        fixture
            .selection()
            .prepare(&fixture.session, ImportChoice::V2 { series_id: id(999), link_new_series: true }, &requested(&["main.tex"]), pool(1, 4), false)
            .is_err()
    );
    assert!(fixture.selection().prepare(&fixture.session, v2(false), &requested(&["main.tex"]), pool(1, 4), false).is_err());
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    let mut equivalent = fs::read(&fixture.packet_file).unwrap();
    equivalent.push(b'\n'); // same strict decoded logical packet, different exact bytes
    fs::write(&fixture.packet_file, equivalent).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    let unupgraded = Fixture::new(false);
    unupgraded.write_packet(&main_packet(Some(MAIN)));
    assert!(ImportSelection::open(&unupgraded.session, &unupgraded.packet_file, false).is_err());
    assert!(!unupgraded.store_file.exists());
}

#[cfg(unix)]
#[test]
fn review_exchange_import_preview_same_byte_unlink_recreate_and_parent_root_replacements_refused() {
    use std::os::unix::fs::MetadataExt;
    let fixture = Fixture::new(true);
    fixture.write_packet(&main_packet(Some(MAIN)));
    let before = fixture.store_bytes();
    let packet_bytes = fs::read(&fixture.packet_file).unwrap();
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    let held = preview.selection.packet.file_pin.test_metadata().unwrap();
    fs::remove_file(&fixture.packet_file).unwrap();
    assert_eq!(preview.selection.packet.file_pin.test_metadata().unwrap().nlink(), 0);
    fs::write(&fixture.packet_file, &packet_bytes).unwrap();
    fs::set_permissions(&fixture.packet_file, held.permissions()).unwrap();
    assert_ne!(fs::metadata(&fixture.packet_file).unwrap().ino(), held.ino());
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    let old_parent = fixture.packet_dir.with_file_name("old-packets");
    fs::rename(&fixture.packet_dir, &old_parent).unwrap();
    fs::create_dir(&fixture.packet_dir).unwrap();
    fs::write(&fixture.packet_file, &packet_bytes).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    let old_root = fixture.root.with_file_name("old-project");
    fs::rename(&fixture.root, &old_root).unwrap();
    fs::create_dir(&fixture.root).unwrap();
    fs::write(fixture.root.join("main.tex"), MAIN).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
}

#[cfg(unix)]
#[test]
fn review_exchange_import_preview_packet_and_source_symlink_fifo_and_same_byte_source_substitution_refused() {
    use std::os::unix::fs::MetadataExt;
    let fixture = Fixture::new(true);
    fixture.write_packet(&main_packet(Some(MAIN)));
    let bytes = fs::read(&fixture.packet_file).unwrap();
    let before = fixture.store_bytes();
    let outside = fixture.packet_dir.with_file_name("outside.json");
    fs::write(&outside, &bytes).unwrap();
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    fs::remove_file(&fixture.packet_file).unwrap();
    std::os::unix::fs::symlink(&outside, &fixture.packet_file).unwrap();
    assert!(ImportSelection::open(&fixture.session, &fixture.packet_file, false).is_err());
    assert!(preview.confirm(&fixture.session, false).is_err());
    fs::remove_file(&fixture.packet_file).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, &fixture.packet_file, rustix::fs::Mode::RUSR).unwrap();
    assert!(ImportSelection::open(&fixture.session, &fixture.packet_file, false).is_err());
    fs::remove_file(&fixture.packet_file).unwrap();
    fs::write(&fixture.packet_file, &bytes).unwrap();
    let linked_parent = fixture.packet_dir.with_file_name("linked-packets");
    std::os::unix::fs::symlink(&fixture.packet_dir, &linked_parent).unwrap();
    assert!(ImportSelection::open(&fixture.session, &linked_parent.join("feedback.json"), false).is_err());
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    let pins = preview.samples.paths[0].pins.as_ref().unwrap();
    let held = pins.file.test_metadata().unwrap();
    let main = fixture.root.join("main.tex");
    fs::remove_file(&main).unwrap();
    assert_eq!(pins.file.test_metadata().unwrap().nlink(), 0);
    fs::write(&main, MAIN).unwrap();
    fs::set_permissions(&main, held.permissions()).unwrap();
    assert_ne!(fs::metadata(&main).unwrap().ino(), held.ino());
    assert!(preview.confirm(&fixture.session, false).is_err());
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    let outside_source = fixture.packet_dir.with_file_name("outside.tex");
    fs::write(&outside_source, MAIN).unwrap();
    fs::remove_file(&main).unwrap();
    std::os::unix::fs::symlink(&outside_source, &main).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    let unavailable = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    assert!(matches!(unavailable.anchors()[0].status, ImportSampleStatus::Unavailable { .. }));
    fs::remove_file(&main).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, &main, rustix::fs::Mode::RUSR).unwrap();
    let fifo = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    assert!(matches!(fifo.anchors()[0].status, ImportSampleStatus::Unavailable { .. }));
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(fs::read(outside).unwrap(), bytes);
    assert_eq!(fs::read(outside_source).unwrap(), MAIN.as_bytes());
}

#[test]
fn review_exchange_import_preview_legacy_explicit_choice_and_receipt_replay_protected_variant() {
    let fixture = Fixture::new(true);
    // Portable legacy decoder deliberately discards the incoming non-authoritative
    // decision; the exact literal sample remains detached even when the quote matches.
    fs::write(
        &fixture.packet_file,
        serde_json::to_vec(&serde_json::json!([{
            "file":"main.tex","start":6,"end":13,"quote":"Results","text":"legacy","resolved":true,
            "decision":"accepted","suggestion":"other","replies":["older"]
        }]))
        .unwrap(),
    )
    .unwrap();
    let selection = fixture.selection();
    let wire::DecodedPacket::Legacy(records) = selection.packet() else { panic!("legacy") };
    let digest = wire::legacy_digest(&records[0]);
    let empty = ImportChoice::Legacy { series_id: id(500), link_new_series: true, choices: Vec::new() };
    assert!(selection.prepare(&fixture.session, empty.clone(), &requested(&["main.tex"]), pool(1, 8), false).is_err());
    let before = fixture.store_bytes();
    let selection = fixture.selection();
    assert!(selection.legacy_candidates(&fixture.session, &id(500), false).unwrap().is_empty());
    let choice = ImportChoice::Legacy {
        series_id: id(500),
        link_new_series: true,
        choices: vec![LegacyChoice { digest, disposition: LegacyDisposition::Copy }],
    };
    let preview = selection.prepare(&fixture.session, choice, &requested(&["main.tex"]), pool(1, 8), false).unwrap();
    assert!(matches!(
        preview.anchors()[0].status,
        ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::Detached, literal_range: wire::AnchorMatch::Exact, .. }
    ));
    assert_eq!(preview.proposed().rows()[0].decision, None);
    assert!(preview.proposed().rows()[0].local_source.is_none());
    assert_eq!(fixture.store_bytes(), before);
    preview.confirm(&fixture.session, false).unwrap();
    assert_eq!(fixture.preview(empty, &[], pool(50, 0)).confirm(&fixture.session, false).unwrap(), Publication::Unchanged);

    let mut packet = main_packet(Some(MAIN));
    fixture.write_packet(&packet);
    fixture.preview(v2(true), &["main.tex"], pool(60, 8)).confirm(&fixture.session, false).unwrap();
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let StoreContents::Versioned(state) = snapshot.contents() else { panic!("versioned") };
    let row = &state.rows()[1];
    let protected = plan_decision(state, row, DecisionAction::RejectProposal).unwrap();
    let exact_protected = protected.after_row().clone();
    snapshot.publish_merge(&fixture.session, protected.into_publication()).unwrap();
    packet.exchange_id = id(102);
    packet.threads[0].base_revision = Some(packet.threads[0].revision.clone());
    packet.threads[0].proposal = Some("incoming different proposal".into());
    packet.threads[0].body = "incoming different body".into();
    seal(&mut packet);
    fixture.write_packet(&packet);
    let preview = fixture.preview(v2(false), &["main.tex"], pool(80, 8));
    assert_eq!(preview.summary().protected_threads, 1);
    assert_eq!(preview.proposed().rows()[1], exact_protected);
    assert!(preview.proposed().cores().iter().any(|core| core.core.body == "incoming different body"));
    preview.confirm(&fixture.session, false).unwrap();
    let before = fixture.store_bytes();
    assert_eq!(fixture.preview(v2(false), &[], pool(90, 0)).confirm(&fixture.session, false).unwrap(), Publication::Unchanged);
    packet.threads[0].body = "same exchange ID different body".into();
    seal(&mut packet);
    fixture.write_packet(&packet);
    assert!(fixture.selection().prepare(&fixture.session, v2(false), &[], pool(90, 8), false).is_err());
    assert_eq!(fixture.store_bytes(), before);
}

#[test]
fn review_exchange_import_preview_budget_charges_repeat_checks_and_unavailable_reads() {
    let fixture = Fixture::new(true);
    let mut packet = main_packet(Some(MAIN));
    thread(&mut packet, 210, "main.tex", Some(MAIN));
    seal(&mut packet);
    let decoded = wire::DecodedPacket::V2(packet);
    // One read and two literal + two exact proof passes of the same source.
    let size = MAIN.len() as u64;
    assert!(samples_with_budget(&fixture.session, &decoded, &requested(&["main.tex"]), None, 5 * size - 1).is_err());
    let exact = samples_with_budget(&fixture.session, &decoded, &requested(&["main.tex"]), None, 5 * size).unwrap();
    assert_eq!(exact.paths.len(), 1);
    assert_eq!(exact.proofs.len(), 2);
    let mut packet = main_packet(Some(MAIN));
    thread(&mut packet, 220, "absent.tex", None);
    thread(&mut packet, 230, "missing.tex", None);
    seal(&mut packet);
    let decoded = wire::DecodedPacket::V2(packet);
    // An unsuccessful read reserves its available allowance. Never attempt
    // another missing source as if the failed open/read cost zero bytes.
    assert!(samples_with_budget(&fixture.session, &decoded, &requested(&["absent.tex", "missing.tex"]), None, 100).is_err());
    assert_eq!(samples_with_budget(&fixture.session, &decoded, &requested(&["absent.tex"]), None, 100).unwrap().paths.len(), 1);
}

#[test]
fn review_exchange_import_preview_state_changed_after_preview_refuses_old_plan_even_when_packet_and_sources_same() {
    let fixture = Fixture::new(true);
    fixture.write_packet(&main_packet(Some(MAIN)));
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    let snapshot = StoreSnapshot::load(&fixture.session).unwrap();
    let StoreContents::Versioned(state) = snapshot.contents() else { panic!("versioned") };
    let changed = plan_add_local(
        state,
        &[LocalDraft {
            file: "main.tex".into(),
            start: 6,
            end: 13,
            quote: "Results".into(),
            text: "other local row".into(),
            suggestion: None,
            sample: None,
        }],
        pool(50, 1),
    )
    .unwrap();
    snapshot.publish_merge(&fixture.session, changed).unwrap();
    let fresh = fixture.store_bytes();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), fresh);
    assert_eq!(fixture.state().rows().len(), 1);
}

#[test]
fn review_exchange_import_preview_unsafe_literal_picker_paths_are_rejected() {
    for name in [
        "relative/packet.json",
        "/tmp/../packet.json",
        "/tmp/packet.json:stream",
        "/tmp/CON.json",
        "/tmp/trailing.",
        "/tmp/bad\n.json",
        "/tmp/folder/",
    ] {
        assert!(checked_picker_path(Path::new(name)).is_err(), "unsafe picked path: {name}");
    }
    #[cfg(windows)]
    for name in
        [r"\\server\share\packet.json", r"\\.\C:\packet.json", r"\\?\UNC\server\share\packet.json", r"C:\foo\CON.json", r"C:\foo\packet.json:stream"]
    {
        assert!(checked_picker_path(Path::new(name)).is_err(), "unsafe picked path: {name}");
    }
}

#[cfg(unix)]
#[test]
fn review_exchange_import_preview_keeps_source_parent_identity_and_same_byte_store_identity() {
    let fixture = Fixture::new(true);
    let mut packet = new_packet();
    thread(&mut packet, 200, "sections/selected.tex", Some(MAIN));
    seal(&mut packet);
    fixture.write_packet(&packet);
    let before = fixture.store_bytes();
    let preview = fixture.preview(v2(true), &["sections/selected.tex"], pool(1, 4));
    let old_parent = fixture.root.join("old-sections");
    let current_parent = fixture.root.join("sections");
    fs::rename(&current_parent, &old_parent).unwrap();
    fs::create_dir(&current_parent).unwrap();
    fs::write(current_parent.join("selected.tex"), MAIN).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(fs::read(old_parent.join("selected.tex")).unwrap(), MAIN.as_bytes());
    let preview = fixture.preview(v2(true), &["sections/selected.tex"], pool(1, 4));
    let old_store = fixture.store_file.with_extension("old");
    fs::rename(&fixture.store_file, &old_store).unwrap();
    fs::write(&fixture.store_file, &before).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(fs::read(old_store).unwrap(), before);
}

#[test]
fn review_exchange_import_preview_live_engine_acceptance_receipt_blocks_metadata_publication() {
    let mut fixture = Fixture::new(true);
    fixture.write_packet(&main_packet(Some(MAIN)));
    let before = fixture.store_bytes();
    let preview = fixture.preview(v2(true), &["main.tex"], pool(1, 4));
    // The existing guarded source action is explicit and only on this synthetic
    // fixture. The import adapter must neither change it nor publish metadata.
    let _token = fixture.session.apply_review_edit("main.tex", MAIN, 6..13, "Results", "Reviewed").unwrap();
    assert!(fixture.session.last_review_receipt.is_some());
    let buffer = fixture.session.active_document().unwrap().text.clone();
    assert!(ImportSelection::open(&fixture.session, &fixture.packet_file, false).is_err());
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fixture.store_bytes(), before);
    assert_eq!(fixture.session.active_document().unwrap().text, buffer);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
    assert!(fixture.session.last_review_receipt.is_some());
}
