//! FAC1b1 diagnostic-only baseline for Save-triggered automatic build routes.
//! This deliberately contains an expected-red pending-recovery guard: no
//! production change and no evidence of duplicate event delivery yet. The
//! existing test fake counts entry to build(), not dispatch or worker starts.
//! Untrusted manual cases only exercise the actual confirmation route.
//! All sources and recovery stores are temporary synthetic fixtures.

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
    assert!(!app.build_trusted && !app.session.has_build_worker());
    (root, storage, app)
}

fn edit_active(app: &mut PhoTypesetApp, after: &str) {
    let document = app.session.active_document().unwrap_or_else(|| panic!("active synthetic document"));
    let path = document.path.clone();
    let before = document.text.clone();
    // Actual nonempty edits, never directly mark a clean unchanged buffer dirty.
    assert_ne!(before, after);
    assert_eq!(
        app.session
            .apply_transaction(vec![BufferEdit { path, before, after: after.into() }])
            .unwrap_or_else(|error| panic!("synthetic edit: {error}")),
        1
    );
}

fn expire(app: &mut PhoTypesetApp) {
    // Deterministic timer expiry only after its behavior has been checked.
    app.autosave_deadline = Some(Instant::now());
}

fn automatic(app: &mut PhoTypesetApp) {
    app.autosave = true;
    app.build_on_save = true;
    app.build_trusted = true;
}

#[test]
fn fac1b1_debounce_positive_write_and_clean_noop_have_one_attempted_route() {
    let (root, _storage, mut app) = fixture();
    let main = root.path().join("main.tex");
    let ctx = host_context();
    automatic(&mut app);
    edit_active(&mut app, "Changed");
    let revision = app.session.revision();
    let before = Instant::now();
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0);
    let after = Instant::now();
    let delay = Duration::from_millis(1500);
    let deadline = app.autosave_deadline.expect("actual revision arms debounce");
    assert!(deadline >= before + delay && deadline <= after + delay);
    assert_eq!(app.autosave_revision, revision);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Main");
    assert!(app.session.active_document().unwrap().dirty);

    // A second actual pre-due tick does not save or restart the timer.
    assert!(Instant::now() < deadline, "test must observe the pre-due interval");
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0);
    assert_eq!(app.autosave_deadline, Some(deadline));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Main");
    assert_eq!(app.session.revision(), revision);

    expire(&mut app);
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 1, "one attempted build() entry after verified positive write");
    assert!(app.autosave_deadline.is_none());
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Changed");
    assert_eq!(app.session.revision(), revision + 1);
    let saved_revision = app.session.revision();
    let metadata = std::fs::metadata(&main).unwrap();

    // Its save revision may arm another timer, but the clean expiry and both
    // explicit no-op Save routes do not write or attempt automatic build.
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0);
    assert!(app.autosave_deadline.is_some());
    expire(&mut app);
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0);
    assert_eq!(with_fake_build_for_test(|| app.save(&ctx, false)), 0);
    assert_eq!(with_fake_build_for_test(|| app.save(&ctx, true)), 0);
    assert_eq!(app.session.revision(), saved_revision);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Changed");
    let after = std::fs::metadata(&main).unwrap();
    assert_eq!(metadata.modified().unwrap(), after.modified().unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!((metadata.dev(), metadata.ino()), (after.dev(), after.ino()), "no checked source replacement on clean/no-op routes");
    }
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_distinct_verified_same_bytes_writes_are_not_duplicate_events() {
    let (root, _storage, mut app) = fixture();
    let main = root.path().join("main.tex");
    let ctx = host_context();
    // Two real edits return to the disk bytes while the live buffer remains
    // dirty. The existing typed Save outcome is positive, not a forged event.
    edit_active(&mut app, "First edit");
    edit_active(&mut app, "Main");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Main");
    let revision = app.session.revision();
    assert_eq!(app.session.autosave_except(&[]).unwrap(), 1);
    assert_eq!(app.session.revision(), revision + 1);
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.session.autosave_except(&[]).unwrap(), 0);

    // The independent GUI route sees another checked positive write of exactly
    // the same bytes. Fingerprint equality would not prove event idempotence.
    edit_active(&mut app, "Second edit");
    edit_active(&mut app, "Main");
    let revision = app.session.revision();
    assert!(app.session.active_document().unwrap().dirty);
    automatic(&mut app);
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0);
    assert!(app.autosave_deadline.is_some());
    expire(&mut app);
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 1);
    assert_eq!(app.session.revision(), revision + 1);
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Main");
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_partial_save_all_does_not_attempt_automatic_build() {
    let (root, _storage, mut app) = fixture();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    let ctx = host_context();
    edit_active(&mut app, "Saved main prefix");
    app.session.open_file(&other).unwrap();
    edit_active(&mut app, "Unsaved other edit");
    std::fs::write(&other, "External conflicting other").unwrap();
    app.build_on_save = true;
    app.build_trusted = true;
    let revision = app.session.revision();
    assert_eq!(with_fake_build_for_test(|| app.save(&ctx, true)), 0);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Saved main prefix");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "External conflicting other");
    assert_eq!(app.session.revision(), revision + 1);
    assert!(app.session.documents().iter().any(|doc| doc.relative == "main.tex" && !doc.dirty));
    assert!(app.session.documents().iter().any(|doc| doc.relative == "other.tex" && doc.dirty && doc.text == "Unsaved other edit"));
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
    assert!(!app.session.has_build_worker());
}

#[test]
fn fac1b1_manual_compile_does_not_wait_for_autosave_debounce() {
    let (root, _storage, mut app) = fixture();
    let ctx = host_context();
    assert!(!app.build_trusted && !app.any_dirty());
    app.autosave = true;
    let deadline = Instant::now() + Duration::from_secs(20);
    app.autosave_deadline = Some(deadline);
    // Actual manual handler: the untrusted project opens its genuine
    // confirmation immediately, without granting trust or starting a worker.
    app.build(&ctx);
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::BuildTrust { save: false })));
    assert_eq!(app.autosave_deadline, Some(deadline));
    assert!(!app.session.has_build_worker());
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert!(app.pending.is_none() && !app.build_trusted && !app.session.has_build_worker());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Main");
}

#[test]
fn fac1b1_active_save_with_other_dirty_preserves_existing_build_dirty_confirmation() {
    let (root, _storage, mut app) = fixture();
    let ctx = host_context();
    let other = root.path().join("other.tex");
    edit_active(&mut app, "Explicit saved main");
    app.session.open_file(&other).unwrap();
    edit_active(&mut app, "Unpublished other edit");
    app.session.set_active(0);
    assert_eq!(app.session.active_document().unwrap().relative, "main.tex");
    app.build_on_save = true;
    assert!(!app.build_trusted);
    // No fake hook here: the existing actual dirty-confirmation path matters.
    // The fixture never chooses Continue/Save or grants compiler trust.
    app.save(&ctx, false);
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::BuildDirty)));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Explicit saved main");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");
    assert!(app.session.documents().iter().any(|doc| doc.relative == "other.tex" && doc.dirty && doc.text == "Unpublished other edit"));
    assert!(!app.session.active_document().unwrap().dirty && !app.session.has_build_worker());
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert!(app.pending.is_none() && !app.build_trusted && !app.session.has_build_worker());
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");
}

#[test]
fn fac1b1_pending_recovery_later_should_block_automatic_route_after_unrelated_save() {
    // Expected red before the proposed narrow guard: this proves, at most,
    // an attempted build() entry with unopened recovery still pending, not
    // a backend dispatch or actual compiler effect.
    let root = tempfile::tempdir().unwrap();
    let storage = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, "Main").unwrap();
    std::fs::write(&other, "Other").unwrap();
    let other = other.canonicalize().unwrap();

    let mut old = Session::with_recovery(storage.path().join("recovery"));
    old.open_project(root.path()).unwrap();
    old.open_file(&other).unwrap();
    old.apply_transaction(vec![BufferEdit { path: other.clone(), before: "Other".into(), after: "Unopened recovery draft".into() }]).unwrap();
    old.checkpoint_recovery().unwrap();
    drop(old);
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");

    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(storage.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    app.editor_mode = EditorMode::Source;
    app.pane_layout = PaneLayout::EditorOnly;
    let ctx = host_context();
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: Some(PathBuf::from("main.tex")) });
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::RecoverDrafts)));
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel); // genuine "Later" path
    assert!(app.pending.is_none());
    assert_eq!(app.session.pending_recovery_count(), 1);
    assert!(app.session.has_pending_draft(&other));
    assert_eq!(app.session.documents().len(), 1);
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");

    automatic(&mut app);
    app.autosave_revision = app.session.revision();
    edit_active(&mut app, "Ordinary edited main");
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0);
    assert!(app.autosave_deadline.is_some());
    expire(&mut app);
    let attempted = with_fake_build_for_test(|| app.autosave_tick(&ctx));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "Ordinary edited main");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");
    assert_eq!(app.session.pending_recovery_count(), 1);
    assert!(app.session.has_pending_draft(&other));
    assert_eq!(app.session.documents().len(), 1);
    assert!(!app.session.has_build_worker());

    // The unchanged pending draft can still be restored deliberately after
    // the observation. This proves preservation, not automatic processing.
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    assert!(app.session.documents().iter().any(|doc| doc.relative == "other.tex" && doc.dirty && doc.text == "Unopened recovery draft"));
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Other");
    assert_eq!(attempted, 0, "pending recovery must not cause an attempted automatic build() route");
}
