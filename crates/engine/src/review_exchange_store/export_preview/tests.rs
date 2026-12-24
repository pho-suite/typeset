use super::*;
use crate::BufferEdit;
use std::fs;

const MAIN: &str = "Intro\nResults\nprivate saved suffix";
const LIVE: &str = "Intro\nResults\nprivate unsaved suffix";
fn id(value: u64) -> String {
    format!("{value:032x}")
}
fn pool(first: u64, count: usize) -> IdPool {
    IdPool::from_ids((first..first + count as u64).map(id).collect()).unwrap()
}
fn draft(path: &str, body: &str, source: Option<&str>) -> LocalDraft {
    LocalDraft {
        file: path.into(),
        start: 6,
        end: 13,
        quote: "Results".into(),
        text: body.into(),
        suggestion: Some("Replacement".into()),
        sample: source.map(|text| LocalAnchorSample::from_sample(path, 6, 13, "Results", text).unwrap()),
    }
}
fn versions(row: &LocalRow, active: &Enrollment) -> ExportRow {
    ExportRow {
        expected: row.clone(),
        choice: ExportChoice::Versions { core_revision: active.core_revision.clone(), replies: active.replies.clone() },
    }
}
fn request(rows: Vec<ExportRow>, exchange: u64, previous: Option<u64>) -> ExportRequest {
    ExportRequest { series_id: id(100), exchange_id: id(exchange), previous_exchange_id: previous.map(id), link_new_series: previous.is_none(), rows }
}
fn requested(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|s| (*s).into()).collect()
}
struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    private: PathBuf,
    export_dir: PathBuf,
    store: PathBuf,
    session: Session,
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let root = base.join("project");
        let private = base.join("private");
        let export_dir = base.join("chosen");
        let recovery = private.join("recovery");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&private).unwrap();
        fs::create_dir(&export_dir).unwrap();
        fs::write(root.join("main.tex"), MAIN).unwrap();
        fs::write(root.join("other.tex"), MAIN).unwrap();
        let mut session = Session::with_recovery(recovery.clone());
        session.open_project(&root).unwrap();
        let store = recovery.join(state_io::test_name(&root));
        let snapshot = StoreSnapshot::load(&session).unwrap();
        let upgrade = snapshot.plan_upgrade(pool(1, 0)).unwrap();
        snapshot.publish_upgrade(&session, upgrade).unwrap();
        Self { _temp: temp, root, private, export_dir, store, session }
    }
    fn state(&self) -> LocalState {
        let snapshot = StoreSnapshot::load(&self.session).unwrap();
        let StoreContents::Versioned(state) = snapshot.contents() else { panic!("expected versioned") };
        state.as_ref().clone()
    }
    fn bytes(&self) -> Vec<u8> {
        fs::read(&self.store).unwrap()
    }
    fn add(&self, drafts: &[LocalDraft]) {
        let snapshot = StoreSnapshot::load(&self.session).unwrap();
        let StoreContents::Versioned(state) = snapshot.contents() else { panic!("expected versioned") };
        let plan = plan_add_local(state, drafts, pool(1, drafts.len())).unwrap();
        snapshot.publish_merge(&self.session, plan).unwrap();
    }
    fn dirty(&mut self, text: &str) {
        self.session.apply_transaction(vec![BufferEdit { path: self.root.join("main.tex"), before: MAIN.into(), after: text.into() }]).unwrap();
    }
    fn destination(&self, name: &str) -> PathBuf {
        self.export_dir.join(name)
    }
    fn selection(&self, name: &str) -> ExportSelection {
        ExportSelection::open(&self.session, &self.destination(name), false).unwrap()
    }
    fn enrol(&self, index: usize) -> ExportRow {
        ExportRow { expected: self.state().rows()[index].clone(), choice: ExportChoice::EnrollLocal }
    }
    fn preview(&self, name: &str, paths: &[&str]) -> ExportPreview {
        self.selection(name).prepare_new(&self.session, request(vec![self.enrol(0)], 101, None), &requested(paths), pool(200, 10), false).unwrap()
    }
    fn publish(&self, plan: MergePlan) {
        StoreSnapshot::load(&self.session).unwrap().publish_merge(&self.session, plan).unwrap();
    }
    fn draft_file(&self) -> PathBuf {
        let name = state_io::test_name(&self.root);
        self.private.join("recovery").join(name.trim_start_matches("comments-").trim_end_matches(".json")).join("drafts.json")
    }
}

#[test]
fn review_exchange_export_preview_cancel_and_explicit_selection_no_writes() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "selected", Some(MAIN)), draft("other.tex", "not selected", Some(MAIN))]);
    let before = fixture.bytes();
    let revision = fixture.session.revision();
    let selection = fixture.selection("cancel.json");
    assert_eq!(selection.state().rows().len(), 2);
    drop(selection);
    assert_eq!(fixture.bytes(), before);
    let choice = request(vec![fixture.enrol(0)], 101, None);
    let invalid = fixture.selection("cancel.json").prepare_new(&fixture.session, choice.clone(), &requested(&["other.tex"]), pool(200, 2), false);
    assert!(invalid.is_err());
    let duplicate =
        fixture.selection("cancel.json").prepare_new(&fixture.session, choice, &requested(&["main.tex", "main.tex"]), pool(200, 2), false);
    assert!(duplicate.is_err());
    #[cfg(unix)]
    {
        let other = fixture.root.join("other.tex");
        fs::remove_file(&other).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &other, rustix::fs::Mode::RUSR).unwrap();
    }
    let preview = fixture.preview("cancel.json", &["main.tex"]);
    assert_eq!(preview.packet().threads.len(), 1);
    assert_eq!(preview.anchors().len(), 1);
    assert!(matches!(preview.threads()[0].source_status, OutboundSourceStatus::MatchesSuppliedSample { unsaved: false }));
    assert_eq!(preview.proposed().rows().len(), 2);
    assert_eq!(preview.proposed().rows()[1], preview.before().rows()[1]);
    assert!(fixture.state().issued().is_empty());
    drop(preview);
    assert_eq!(fixture.bytes(), before);
    assert_eq!(fixture.session.revision(), revision);
    assert!(!fixture.draft_file().exists());
    assert_eq!(fs::read_dir(&fixture.export_dir).unwrap().count(), 0);
}

#[test]
fn review_exchange_export_preview_metadata_first_exact_file_and_unsaved_disclosure_no_source_or_recovery_write() {
    let mut fixture = Fixture::new();
    fixture.dirty(LIVE);
    fixture.session.checkpoint_recovery().unwrap();
    fixture.add(&[draft("main.tex", "feedback", Some(LIVE)), draft("other.tex", "unselected private", None)]);
    let recovery = fs::read(fixture.draft_file()).unwrap();
    let revision = fixture.session.revision();
    let local = fixture.enrol(0).expected.local_id;
    let before = fixture.bytes();
    let preview = fixture.preview("feedback.json", &["main.tex"]);
    assert_eq!(preview.threads()[0].source_status, OutboundSourceStatus::MatchesSuppliedSample { unsaved: true });
    let raw = preview.encoded_preview().to_vec();
    let text = std::str::from_utf8(&raw).unwrap();
    for private in [
        fixture.root.to_str().unwrap(),
        fixture.private.to_str().unwrap(),
        "private saved suffix",
        "private unsaved suffix",
        "unselected private",
        local.as_str(),
        "\"decision\"",
        "\"local_id\"",
        "\"unsaved\"",
        "\"root\"",
    ] {
        assert!(!text.contains(private), "unexpected private portable field: {private}");
    }
    let packet = preview.packet().clone();
    let receipt = preview.receipt().clone();
    let desired = preview.proposed().clone();
    assert_eq!(fixture.bytes(), before);
    let destination = fixture.destination("feedback.json");
    let outcome = preview
        .confirm_inner(&fixture.session, false, |path| {
            assert_eq!(path, destination);
            assert!(!path.exists());
            assert_eq!(fixture.state(), desired);
            assert_eq!(fixture.state().issued(), std::slice::from_ref(&receipt));
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome, ExportOutcome::Published { path: destination.clone(), receipt, metadata: Publication::Published { backup: None } });
    assert_eq!(fs::read(&destination).unwrap(), raw);
    assert_eq!(wire::decode(&raw).unwrap(), wire::DecodedPacket::V2(packet));
    assert_eq!(fixture.session.revision(), revision);
    assert!(fixture.session.active_document().unwrap().dirty);
    assert_eq!(fixture.session.active_document().unwrap().text, LIVE);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
    assert_eq!(fs::read(fixture.draft_file()).unwrap(), recovery);
    assert_eq!(fs::read_dir(&fixture.export_dir).unwrap().count(), 1);
}

#[test]
fn review_exchange_export_preview_stale_source_dirty_baseline_and_editor_revision_fail_before_receipt() {
    let mut fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", Some(LIVE))]);
    fixture.dirty(LIVE);
    let before = fixture.bytes();
    let preview = fixture.preview("feedback.json", &["main.tex"]);
    fs::write(fixture.root.join("main.tex"), "external change").unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    let preview = fixture.preview("feedback.json", &["main.tex"]);
    assert!(matches!(preview.anchors()[0].status, ImportSampleStatus::Unavailable { .. }));
    fs::write(fixture.root.join("main.tex"), MAIN).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    let preview = fixture.preview("feedback.json", &["main.tex"]);
    fixture
        .session
        .apply_transaction(vec![BufferEdit { path: fixture.root.join("main.tex"), before: LIVE.into(), after: "changed buffer".into() }])
        .unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    let preview = fixture.preview("feedback.json", &[]);
    assert!(preview.confirm(&fixture.session, true).is_err());
    assert_eq!(fixture.bytes(), before);
    assert_eq!(fs::read_dir(&fixture.export_dir).unwrap().count(), 0);
}

#[test]
fn review_exchange_export_preview_historical_detached_and_unavailable_never_fabricate_source_version() {
    let fixture = Fixture::new();
    fixture.add(&[
        draft("main.tex", "historical", Some("Intro\nResults\nold")),
        draft("other.tex", "detached", None),
        draft("missing.tex", "unavailable", Some(MAIN)),
    ]);
    let rows = (0..3).map(|index| fixture.enrol(index)).collect();
    let preview = fixture
        .selection("versions.json")
        .prepare_new(&fixture.session, request(rows, 101, None), &requested(&["main.tex", "other.tex", "missing.tex"]), pool(200, 5), false)
        .unwrap();
    let anchors = preview.anchors();
    assert!(anchors.iter().any(|a| matches!(a.status, ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::ChangedVersion, .. })));
    assert!(anchors.iter().any(|a| matches!(a.status, ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::Detached, .. })));
    assert!(anchors.iter().any(|a| matches!(a.status, ImportSampleStatus::Unavailable { .. })));
    assert!(preview.threads().iter().any(|t| t.source_status == OutboundSourceStatus::Detached));
    assert_eq!(preview.threads().iter().filter(|t| t.source_status == OutboundSourceStatus::HistoricalOrUnavailable).count(), 2);
    assert_eq!(preview.packet().source_versions.len(), 2);
    assert_eq!(preview.packet().source_versions.iter().find(|v| v.path == "main.tex").unwrap().sha256, wire::source_digest(b"Intro\nResults\nold"));
    assert!(preview.packet().threads.iter().find(|t| t.anchor.path == "other.tex").unwrap().anchor.source_sha256.is_none());
    assert!(matches!(preview.confirm(&fixture.session, false).unwrap(), ExportOutcome::Published { .. }));
}

#[test]
fn review_exchange_export_preview_destination_name_existing_private_project_and_missing_parent_refused() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", None)]);
    let before = fixture.bytes();
    let existing = fixture.destination("existing.json");
    fs::write(&existing, "leave alone").unwrap();
    fs::create_dir(fixture.destination("folder.json")).unwrap();
    for path in [
        existing.clone(),
        fixture.destination("folder.json"),
        fixture.destination("absent/feedback.json"),
        fixture.destination("wrong.tex"),
        fixture.destination("bad:stream.json"),
        fixture.destination("CON.json"),
        fixture.root.join("export.json"),
        fixture.private.join("settings.json"),
        fixture.private.join("recovery/export.json"),
        PathBuf::from("relative.json"),
    ] {
        assert!(ExportSelection::open(&fixture.session, &path, false).is_err(), "unsafe destination: {}", path.display());
    }
    assert_eq!(fs::read(&existing).unwrap(), b"leave alone");
    let preview = fixture.preview("race.json", &[]);
    fs::write(fixture.destination("race.json"), b"new occupant").unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert_eq!(fs::read(fixture.destination("race.json")).unwrap(), b"new occupant");
    assert_eq!(fixture.bytes(), before);
}

#[cfg(unix)]
#[test]
fn review_exchange_export_preview_symlink_fifo_hardlink_parent_swap_and_same_byte_source_swap_refused() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", Some(MAIN))]);
    let before = fixture.bytes();
    let external = fixture.destination("dummy.json");
    fs::write(&external, "existing private dummy").unwrap();
    let sym = fixture.destination("symbolic.json");
    std::os::unix::fs::symlink(fixture.destination("missing.json"), &sym).unwrap();
    let fifo = fixture.destination("fifo.json");
    rustix::fs::mkfifoat(rustix::fs::CWD, &fifo, rustix::fs::Mode::RUSR).unwrap();
    let hard = fixture.destination("hard.json");
    fs::hard_link(&external, &hard).unwrap();
    let alias = fixture.export_dir.with_file_name("alias");
    std::os::unix::fs::symlink(&fixture.export_dir, &alias).unwrap();
    for path in [sym, fifo, hard, alias.join("new.json")] {
        assert!(ExportSelection::open(&fixture.session, &path, false).is_err());
    }
    let preview = fixture.preview("race.json", &["main.tex"]);
    fs::remove_file(fixture.root.join("main.tex")).unwrap();
    fs::write(fixture.root.join("main.tex"), MAIN).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    let preview = fixture.preview("race.json", &["main.tex"]);
    let old = fixture.export_dir.with_file_name("old-chosen");
    fs::rename(&fixture.export_dir, &old).unwrap();
    fs::create_dir(&fixture.export_dir).unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert!(fs::read_dir(&fixture.export_dir).unwrap().next().is_none());
    assert_eq!(fixture.bytes(), before);
    assert_eq!(fs::read(old.join("dummy.json")).unwrap(), b"existing private dummy");
}

#[test]
fn review_exchange_export_preview_store_changed_or_live_receipt_refuses_new_issue() {
    let mut fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", Some(MAIN))]);
    let preview = fixture.preview("feedback.json", &["main.tex"]);
    let state = fixture.state();
    let edit = plan_edit_core(&state, &state.rows()[0], &CoreEdit { body: Some("fresh feedback".into()), ..Default::default() }).unwrap();
    fixture.publish(edit);
    let fresh = fixture.bytes();
    assert!(preview.confirm(&fixture.session, false).is_err());
    let preview = fixture.preview("feedback.json", &["main.tex"]);
    let _token = fixture.session.apply_review_edit("main.tex", MAIN, 6..13, "Results", "Reviewed").unwrap();
    assert!(preview.confirm(&fixture.session, false).is_err());
    assert!(ExportSelection::open(&fixture.session, &fixture.destination("feedback.json"), false).is_err());
    assert_eq!(fixture.bytes(), fresh);
    assert_eq!(fs::read(fixture.root.join("main.tex")).unwrap(), MAIN.as_bytes());
    assert_eq!(fs::read_dir(&fixture.export_dir).unwrap().count(), 0);
}

#[test]
fn review_exchange_export_preview_metadata_uncertain_never_stages_file_and_fresh_retry_exact_receipt() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", Some(MAIN))]);
    let mut preview = fixture.preview("feedback.json", &["main.tex"]);
    let bytes = preview.encoded_preview().to_vec();
    let receipt = preview.receipt().clone();
    preview.selection.snapshot.fail_after_publish = true;
    let outcome = preview.confirm_inner(&fixture.session, false, |_| panic!("file step after uncertain metadata"));
    assert!(matches!(outcome, Err(StoreError::Uncertain(_))));
    assert_eq!(fs::read_dir(&fixture.export_dir).unwrap().count(), 0);
    // The injected publication error occurred after actual metadata commit.
    // Explicit newly loaded receipt (not stale preview) is required.
    assert_eq!(fixture.state().issued(), std::slice::from_ref(&receipt));
    let unchanged = fixture.bytes();
    let retry = fixture.selection("retry.json").prepare_retry(&fixture.session, receipt.clone(), false).unwrap();
    assert_eq!(retry.encoded_preview(), bytes);
    assert!(retry.anchors().is_empty());
    assert_eq!(
        retry.confirm(&fixture.session, false).unwrap(),
        ExportOutcome::Published { path: fixture.destination("retry.json"), receipt, metadata: Publication::Unchanged }
    );
    assert_eq!(fixture.bytes(), unchanged);
    assert_eq!(fs::read(fixture.destination("retry.json")).unwrap(), bytes);
}

#[test]
fn review_exchange_export_preview_new_occupant_after_verified_receipt_kept_retry_after_removal_no_source_reads() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", Some(MAIN))]);
    let preview = fixture.preview("feedback.json", &["main.tex"]);
    let receipt = preview.receipt().clone();
    let bytes = preview.encoded_preview().to_vec();
    let result = preview
        .confirm_inner(&fixture.session, false, |path| {
            assert_eq!(fixture.state().issued(), std::slice::from_ref(&receipt));
            fs::write(path, "competitor").unwrap();
            Ok(())
        })
        .unwrap();
    assert!(
        matches!(result, ExportOutcome::ReceiptVerified { receipt: ref issued, failure: ExportFileFailure::NotPublished { staged_candidate: None, .. }, metadata: Publication::Published { .. }, .. } if issued == &receipt)
    );
    assert_eq!(fs::read(fixture.destination("feedback.json")).unwrap(), b"competitor");
    let state = fixture.state();
    fixture.publish(plan_remove_thread(&state, &state.rows()[0]).unwrap());
    assert!(fixture.state().rows().is_empty());
    #[cfg(unix)]
    {
        let main = fixture.root.join("main.tex");
        fs::remove_file(&main).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &main, rustix::fs::Mode::RUSR).unwrap();
    }
    let retained = fixture.bytes();
    let retry = fixture.selection("retry.json").prepare_retry(&fixture.session, receipt.clone(), false).unwrap();
    assert_eq!(retry.encoded_preview(), bytes);
    assert!(retry.threads()[0].previously_removed);
    assert!(retry.anchors().is_empty());
    assert_eq!(
        retry.confirm(&fixture.session, false).unwrap(),
        ExportOutcome::Published { path: fixture.destination("retry.json"), receipt, metadata: Publication::Unchanged }
    );
    assert_eq!(fixture.bytes(), retained);
    assert_eq!(fs::read(fixture.destination("retry.json")).unwrap(), bytes);
    assert!(fixture.state().rows().is_empty());
}

#[test]
fn review_exchange_export_preview_stage_failure_reports_candidate_without_cleanup_or_final_publication() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", Some(MAIN))]);
    let mut preview = fixture.preview("feedback.json", &[]);
    let receipt = preview.receipt().clone();
    let bytes = preview.encoded_preview().to_vec();
    preview.fail_after_stage = true;
    let result = preview.confirm(&fixture.session, false).unwrap();
    let ExportOutcome::ReceiptVerified {
        path,
        receipt: issued,
        metadata: Publication::Published { .. },
        failure: ExportFileFailure::NotPublished { staged_candidate: Some(candidate), .. },
    } = result
    else {
        panic!("expected verified receipt and retained candidate");
    };
    assert_eq!(issued, receipt);
    assert_eq!(path, fixture.destination("feedback.json"));
    assert!(!path.exists());
    assert_eq!(candidate.parent(), Some(fixture.export_dir.as_path()));
    assert_eq!(fs::read(&candidate).unwrap(), bytes);
    assert_eq!(fixture.state().issued(), std::slice::from_ref(&receipt));
    assert_eq!(fs::read_dir(&fixture.export_dir).unwrap().count(), 1);
}

#[test]
fn review_exchange_export_preview_file_uncertain_preserves_receipt_and_existing_name_never_overwritten() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "feedback", Some(MAIN))]);
    let mut preview = fixture.preview("feedback.json", &[]);
    let receipt = preview.receipt().clone();
    let bytes = preview.encoded_preview().to_vec();
    preview.fail_after_file = true;
    let result = preview.confirm(&fixture.session, false).unwrap();
    assert!(
        matches!(result, ExportOutcome::ReceiptVerified { receipt: ref issued, failure: ExportFileFailure::PublicationUnverified { ref staged_candidate, .. }, .. }
            if issued == &receipt && staged_candidate.parent() == Some(fixture.export_dir.as_path()) && !staged_candidate.exists())
    );
    assert_eq!(fixture.state().issued(), std::slice::from_ref(&receipt));
    assert_eq!(fs::read(fixture.destination("feedback.json")).unwrap(), bytes);
    let before = fixture.bytes();
    assert!(ExportSelection::open(&fixture.session, &fixture.destination("feedback.json"), false).is_err());
    assert_eq!(fixture.bytes(), before);
    assert_eq!(fs::read(fixture.destination("feedback.json")).unwrap(), bytes);
}

#[test]
fn review_exchange_export_preview_explicit_variant_omissions_no_silent_reissue_or_flatten() {
    let fixture = Fixture::new();
    fixture.add(&[draft("main.tex", "first feedback", Some(MAIN))]);
    let preview = fixture.preview("first.json", &["main.tex"]);
    let first = preview.packet().clone();
    preview.confirm(&fixture.session, false).unwrap();
    let state = fixture.state();
    let old = state.rows()[0].enrollment.clone().unwrap();
    fixture
        .publish(plan_edit_core(&state, &state.rows()[0], &CoreEdit { body: Some("new private alternative".into()), ..Default::default() }).unwrap());
    let state = fixture.state();
    let active = state.rows()[0].enrollment.as_ref().unwrap();
    let exact = versions(&state.rows()[0], &old);
    let choice = request(vec![exact.clone()], 102, Some(101));
    let preview = fixture.selection("alternate.json").prepare_new(&fixture.session, choice, &requested(&["main.tex"]), pool(300, 0), false).unwrap();
    assert_eq!(preview.packet().threads, first.threads);
    assert_eq!(preview.threads()[0].omitted_core_revisions, vec![active.core_revision.clone()]);
    assert_eq!(preview.proposed().rows(), state.rows());
    assert_eq!(preview.proposed().cores(), state.cores());
    preview.confirm(&fixture.session, false).unwrap();
    let state = fixture.state();
    let same = request(vec![versions(&state.rows()[0], &old)], 101, None);
    assert!(fixture.selection("implicit-retry.json").prepare_new(&fixture.session, same, &[], pool(300, 0), false).is_err());
    let different = request(vec![versions(&state.rows()[0], state.rows()[0].enrollment.as_ref().unwrap())], 101, None);
    assert!(fixture.selection("collision.json").prepare_new(&fixture.session, different, &[], pool(300, 0), false).is_err());
    assert_eq!(fixture.state(), state);
    assert_eq!(fs::read_dir(&fixture.export_dir).unwrap().count(), 2);
}
