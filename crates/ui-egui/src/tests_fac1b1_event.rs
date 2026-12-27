//! FAC1b1 verified Save event tests. The six earlier diagnostic baseline
//! tests are retained byte-for-byte. Here the fake is only at the existing
//! build.run command boundary after real UI checks. Request-owned evidence
//! is established by the engine, not fabricated by this dispatch seam.
//! No real tool/provider or network action is invoked.

use super::*;
use pho_typeset_engine::BufferEdit;

fn fixture() -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp) {
    let root = tempfile::tempdir().unwrap_or_else(|error| panic!("synthetic project: {error}"));
    let storage = tempfile::tempdir().unwrap_or_else(|error| panic!("synthetic recovery: {error}"));
    std::fs::write(root.path().join("main.tex"), "Main").unwrap_or_else(|error| panic!("synthetic main: {error}"));
    std::fs::write(root.path().join("other.tex"), "Other").unwrap_or_else(|error| panic!("synthetic other: {error}"));
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(storage.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().into(), Some(PathBuf::from("main.tex")), false));
    app.editor_mode = EditorMode::Source;
    app.pane_layout = PaneLayout::EditorOnly;
    app.autosave_revision = app.session.revision();
    app.build_trusted = true; // synthetic test-only trust, without a real backend
    app.build_on_save = true;
    app.autosave = true;
    (root, storage, app)
}

fn edit(app: &mut PhoTypesetApp, after: &str) {
    let doc = app.session.active_document().unwrap_or_else(|| panic!("active synthetic document"));
    let path = doc.path.clone();
    let before = doc.text.clone();
    assert_ne!(before, after);
    assert_eq!(
        app.session
            .apply_transaction(vec![BufferEdit { path, before, after: after.into() }])
            .unwrap_or_else(|error| panic!("synthetic edit: {error}")),
        1
    );
}

fn expire_autosave(app: &mut PhoTypesetApp, ctx: &egui::Context) {
    // Actual timer arm; only the deadline is advanced deterministically.
    app.autosave_tick(ctx);
    assert!(app.autosave_deadline.is_some());
    app.autosave_deadline = Some(Instant::now());
    app.autosave_tick(ctx);
}

#[test]
fn fac1b1_event_replay_cannot_dispatch_or_replace_fingerprint_and_manual_is_fresh() {
    let (root, _storage, mut app) = fixture();
    let ctx = host_context();
    edit(&mut app, "First intermediate");
    edit(&mut app, "Main");
    let outcome = app.write_files_outcome(false).expect("real positive explicit Save");
    assert_eq!(outcome.written(), 1);
    let first = outcome.into_event().expect("actual first Save notification");
    let sample = app.session.pdf_source_fingerprint().expect("synthetic positive F01 sample");

    let prior = (0, BuildInputEvidence::Complete("accepted prior display".into()));
    app.pdf_input_evidence = Some(prior.clone());
    let count = with_fake_build_dispatch_for_test(true, || {
        app.after_verified_save(&ctx, &first, false);
        assert_eq!(FAKE_TEST_BUILD_DISPATCH.get().map(|(count, _)| count), Some(1));
        assert_eq!(app.pdf_input_evidence.as_ref(), Some(&prior));
        app.after_verified_save(&ctx, &first, false);
        assert_eq!(FAKE_TEST_BUILD_DISPATCH.get().map(|(count, _)| count), Some(1));
        assert_eq!(app.pdf_input_evidence.as_ref(), Some(&prior));

        // Another real independently verified write of the same source bytes
        // is a distinct event, not equivalent just because F01 is equal.
        edit(&mut app, "Second intermediate");
        edit(&mut app, "Main");
        let outcome = app.session.autosave_except_with_event(&[]).unwrap();
        assert_eq!(outcome.written(), 1);
        let second = outcome.into_event().expect("actual distinct autosave notification");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Main");
        assert_eq!(app.session.pdf_source_fingerprint().unwrap(), sample);
        app.after_verified_save(&ctx, &first, false);
        assert_eq!(FAKE_TEST_BUILD_DISPATCH.get().map(|(count, _)| count), Some(1));
        app.after_verified_save(&ctx, &second, false);
        assert_eq!(FAKE_TEST_BUILD_DISPATCH.get().map(|(count, _)| count), Some(2));
        assert_eq!(app.pdf_input_evidence.as_ref(), Some(&prior));
        app.after_verified_save(&ctx, &second, false);

        // A deliberate manual Compile is fresh even for identical inputs.
        let deadline = Instant::now() + Duration::from_secs(20);
        app.autosave_deadline = Some(deadline);
        app.build(&ctx);
        assert_eq!(app.autosave_deadline, Some(deadline));
        assert_eq!(FAKE_TEST_BUILD_DISPATCH.get().map(|(count, _)| count), Some(3));
        assert_eq!(app.pdf_input_evidence.as_ref(), Some(&prior));
        assert!(app.session.take_accepted_build_evidence().is_none());
    });
    assert_eq!(count, 3, "two distinct Save notifications and one manual Compile only");
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_event_real_save_and_autosave_entries_dispatch_only_positive_results() {
    let (root, _storage, mut app) = fixture();
    let ctx = host_context();
    edit(&mut app, "Explicit written");
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.save(&ctx, false)), 1);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Explicit written");
    assert!(app.session.take_accepted_build_evidence().is_none());
    let fingerprint = app.session.pdf_source_fingerprint().unwrap();
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.save(&ctx, false)), 0);
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.save(&ctx, true)), 0);
    assert_eq!(app.session.pdf_source_fingerprint().unwrap(), fingerprint);
    assert!(app.pdf_input_evidence.is_none());

    edit(&mut app, "Autosaved written");
    assert_eq!(with_fake_build_dispatch_for_test(true, || expire_autosave(&mut app, &ctx)), 1);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Autosaved written");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_ne!(app.session.pdf_source_fingerprint().unwrap(), fingerprint);
    assert!(app.session.take_accepted_build_evidence().is_none());
    // A lifecycle/confirmed Compile Save helper writes exactly once but is
    // not itself an automatic Compile or a deferred receipt.
    edit(&mut app, "Lifecycle written");
    assert_eq!(with_fake_build_dispatch_for_test(true, || assert!(app.write_files(false))), 0);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Lifecycle written");
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_event_blocked_or_failed_dispatch_never_retries() {
    let (_root, _storage, mut app) = fixture();
    let ctx = host_context();
    edit(&mut app, "Ordinary first");
    let disabled = app.write_files_outcome(false).unwrap().into_event().unwrap();
    app.build_on_save = false;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete("prior display evidence".into())));
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.after_verified_save(&ctx, &disabled, false)), 0);
    app.build_on_save = true;
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.after_verified_save(&ctx, &disabled, false)), 0);
    assert_eq!(app.pdf_input_evidence.as_ref(), Some(&(0, BuildInputEvidence::Complete("prior display evidence".into()))));

    edit(&mut app, "Ordinary second");
    let blocked = app.write_files_outcome(false).unwrap().into_event().unwrap();
    app.confirm(&ctx, Confirmation::BuildTrust { save: false });
    assert!(app.lifecycle_blocked());
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.after_verified_save(&ctx, &blocked, false)), 0);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert!(!app.lifecycle_blocked());
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.after_verified_save(&ctx, &blocked, false)), 0);
    assert_eq!(app.pdf_input_evidence.as_ref(), Some(&(0, BuildInputEvidence::Complete("prior display evidence".into()))));

    edit(&mut app, "Ordinary third");
    let rejected = app.write_files_outcome(false).unwrap().into_event().unwrap();
    assert_eq!(
        with_fake_build_dispatch_for_test(false, || {
            app.after_verified_save(&ctx, &rejected, false);
            assert!(app.toast.as_ref().is_some_and(|toast| toast.error && toast.message.contains("synthetic build request rejected")));
            app.after_verified_save(&ctx, &rejected, false);
        }),
        1,
    );
    assert_eq!(app.pdf_input_evidence.as_ref(), Some(&(0, BuildInputEvidence::Complete("prior display evidence".into()))));
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.build(&ctx)), 1, "manual retry is genuinely fresh");
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_event_pending_recovery_later_blocks_actual_automatic_route_not_manual_compile() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, "Main").unwrap();
    std::fs::write(&other, "Other").unwrap();
    let other = other.canonicalize().unwrap();
    let mut old = Session::with_recovery(state.path().join("recovery"));
    old.open_project(root.path()).unwrap();
    old.open_file(&other).unwrap();
    old.execute("file.insert", &serde_json::json!({"text":"Pending "})).unwrap();
    old.checkpoint_recovery().unwrap();
    drop(old);

    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(state.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    app.editor_mode = EditorMode::Source;
    app.pane_layout = PaneLayout::EditorOnly;
    let ctx = host_context();
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: Some(PathBuf::from("main.tex")) });
    assert!(matches!(app.pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::RecoverDrafts)));
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert_eq!(app.session.pending_recovery_count(), 1);
    assert!(app.session.has_pending_draft(&other));
    app.autosave = true;
    app.build_on_save = true;
    app.build_trusted = true;
    app.autosave_revision = app.session.revision();
    edit(&mut app, "Ordinary saved");
    assert_eq!(with_fake_build_dispatch_for_test(true, || expire_autosave(&mut app, &ctx)), 0);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Ordinary saved");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");
    assert_eq!(app.session.pending_recovery_count(), 1);
    assert!(app.session.has_pending_draft(&other));
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(app.session.take_accepted_build_evidence().is_none());
    assert_eq!(app.session.documents().len(), 1);

    // Existing deliberately requested manual Compile remains separate.
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.build(&ctx)), 1);
    assert_eq!(app.session.pending_recovery_count(), 1);
    assert!(app.session.has_pending_draft(&other));
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_event_review_metadata_failure_blocks_save_triggered_dispatch() {
    // Use the existing actual private review fixture and decision path.
    let (root, _state, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    app.accept_review(&ctx, comment);
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    let mut external = pending.clone();
    external.replies.push(crate::comments_store::Reply { text: "Newer reply".into(), parent: None });
    crate::comments_store::save_if_unchanged(&store, std::slice::from_ref(&pending), std::slice::from_ref(&external)).unwrap();
    app.build_trusted = true;
    app.build_on_save = true;
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.save(&ctx, false)), 0);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text extra");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![external]);
    assert!(app.review_acceptance.is_some(), "metadata remains pending after the verified source Save");
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
    assert!(app.session.take_accepted_build_evidence().is_none());
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_event_held_ai_write_is_not_automatic_but_verified_explicit_save_is() {
    let (root, _state, mut app) = fixture();
    let ctx = host_context();
    let main = app.session.active_document().unwrap().path.clone();
    edit(&mut app, "AI held main");
    app.hold_agent_changes(std::slice::from_ref(&main));
    app.session.open_file(root.path().join("other.tex")).unwrap();
    edit(&mut app, "Ordinary other");
    assert_eq!(with_fake_build_dispatch_for_test(true, || expire_autosave(&mut app, &ctx)), 0);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Main");
    assert_eq!(std::fs::read_to_string(root.path().join("other.tex")).unwrap(), "Ordinary other");
    assert!(app.recovery_autosave.contains(&main) && app.agent_preview_hold.contains(&main));
    assert!(app.session.documents().iter().any(|doc| doc.path == main && doc.dirty));
    assert!(app.session.take_accepted_build_evidence().is_none());

    app.session.set_active(0);
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.save(&ctx, false)), 1);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "AI held main");
    assert!(!app.recovery_autosave.contains(&main) && !app.agent_preview_hold.contains(&main));
    assert!(!app.session.active_document().unwrap().dirty);

    // A clean nonmain preview hold alone does not suppress an ordinary
    // unrelated positive Save; retained A5 behavior at the real UI boundary.
    let other = app.session.documents()[1].path.clone();
    app.hold_agent_previews(std::slice::from_ref(&other));
    edit(&mut app, "New ordinary main");
    assert_eq!(with_fake_build_dispatch_for_test(true, || expire_autosave(&mut app, &ctx)), 1);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "New ordinary main");
    assert!(app.agent_preview_hold.contains(&other));
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_event_unknown_f01_never_deduplicates_distinct_positive_saves() {
    let (root, _state, mut app) = fixture();
    let ctx = host_context();
    // The source scan cannot verify a project configuration path that is a
    // directory. This fixture tests request identity with an unknown sample,
    // not actual compiler capability on that configuration.
    std::fs::create_dir(root.path().join("pho-typeset.toml")).unwrap();
    assert!(app.session.pdf_source_fingerprint().is_err());
    edit(&mut app, "First unknown");
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.save(&ctx, false)), 1);
    assert!(app.session.take_accepted_build_evidence().is_none());
    edit(&mut app, "Second unknown");
    assert_eq!(with_fake_build_dispatch_for_test(true, || app.save(&ctx, false)), 1);
    assert!(app.session.take_accepted_build_evidence().is_none());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Second unknown");
    assert!(!app.session.has_build_worker());
}

// The engine's actual fake-worker tests establish the saved-superseded
// reason. Exercise only the GUI's exact cancellation handler here, without
// making the UI test invent an engine build/credential/tool route.
#[test]
fn fac1b2a_cancelled_build_keeps_real_partial_save_error_and_prior_pdf_evidence() {
    let (root, _storage, mut app) = fixture();
    app.build_on_save = false;
    edit(&mut app, "Main saved prefix");
    let other = root.path().join("other.tex");
    app.session.open_file(&other).unwrap();
    edit(&mut app, "Other unsaved");
    std::fs::write(&other, "Other external conflict").unwrap();
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete("accepted prior sample".into())));
    assert!(app.write_files_outcome(true).is_none());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Main saved prefix");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other external conflict");
    assert!(app.session.active_document().unwrap().dirty);
    let error = app.toast.as_ref().unwrap();
    assert!(error.error);
    let message = error.message.clone();
    let at = error.at;
    app.handle_cancelled_build(true);
    assert!(app.session.take_accepted_build_evidence().is_none());
    assert_eq!(app.pdf_input_evidence.as_ref(), Some(&(0, BuildInputEvidence::Complete("accepted prior sample".into()))));
    let retained = app.toast.as_ref().unwrap();
    assert!(retained.error && retained.message == message && retained.at == at);

    app.toast = None;
    app.handle_cancelled_build(true);
    assert!(app.session.take_accepted_build_evidence().is_none());
    let notice = app.toast.as_ref().unwrap();
    assert!(!notice.error && notice.message == i18n::t("A later source write stopped the previous compile"));
    app.handle_cancelled_build(false);
    let notice = app.toast.as_ref().unwrap();
    assert!(!notice.error && notice.message == i18n::t("Compiling stopped"));
}
