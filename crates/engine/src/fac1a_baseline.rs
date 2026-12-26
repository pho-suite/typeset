//! FAC1a request-owner regression fixtures, deliberately isolated from real tools.
//! These tests exercise actual external-worker handoff and Session ownership;
//! the fake PDF is marker bytes, not a renderable document.

use super::*;

#[cfg(unix)]
mod external {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const SOURCE: &[u8] = b"\\documentclass{article}\n\\begin{document}Fixture\\end{document}\n";
    const OLD_LOG: &str = "accepted prior log";
    const NEW_LOG: &str = "candidate fixture log";
    const OLD_SYNC: &str = "Input:1:./main.tex\nContent:\n{1\nh1,3:1000000,2000000:300000,100000,0\n}1\n";
    const NEW_SYNC: &str = "Input:1:./main.tex\nContent:\n{2\nh1,7:1000000,2000000:300000,100000,0\n}2\n";

    struct Fixture {
        root: tempfile::TempDir,
        _tools: tempfile::TempDir,
        plan: BuildPlan,
        paths: [PathBuf; 4],
        prior: [Vec<u8>; 4],
        candidate: [Vec<u8>; 4],
    }

    impl Fixture {
        fn new() -> (Self, Session) {
            let root = tempfile::tempdir().unwrap();
            let tools = tempfile::tempdir().unwrap();
            let root_path = root.path().canonicalize().unwrap();
            let tool_path = tools.path().canonicalize().unwrap().join("fake-latexmk");
            let prior = [
                b"accepted prior PDF".to_vec(),
                OLD_LOG.as_bytes().to_vec(),
                b"accepted prior bibliography log".to_vec(),
                pho_typeset_tex::gzip(OLD_SYNC.as_bytes()).unwrap(),
            ];
            let candidate = [
                b"candidate fixture PDF".to_vec(),
                NEW_LOG.as_bytes().to_vec(),
                b"candidate fixture bibliography log".to_vec(),
                pho_typeset_tex::gzip(NEW_SYNC.as_bytes()).unwrap(),
            ];

            // No PATH search or real compiler. The tool writes four short marker
            // files to the existing staging directory passed by the real plan.
            fs::write(
                &tool_path,
                r#"#!/bin/sh
set -eu
out=''
for a; do
    case "$a" in -outdir=*) out=${a#-outdir=};; esac
done
[ -n "$out" ] && [ -d "$out" ]
printf '%s' 'candidate fixture PDF' > "$out/main.pdf"
printf '%s' 'candidate fixture log' > "$out/main.log"
printf '%s' 'candidate fixture bibliography log' > "$out/main.blg"
/bin/cp "${0%/*}/candidate.synctex.gz" "$out/main.synctex.gz"
"#,
            )
            .unwrap();
            fs::set_permissions(&tool_path, fs::Permissions::from_mode(0o700)).unwrap();
            fs::write(tool_path.with_file_name("candidate.synctex.gz"), &candidate[3]).unwrap();

            fs::write(root_path.join("main.tex"), SOURCE).unwrap();
            let mut session = Session::new();
            session.open_project(&root_path).unwrap();
            let toolchain =
                Toolchain { latexmk: Some(pho_typeset_build::Tool { path: tool_path, version: "fixture".into() }), ..Toolchain::default() };
            let plan = pho_typeset_build::plan(session.project().unwrap(), &toolchain, None).unwrap();
            let paths = [plan.pdf_path.clone(), plan.log_path.clone(), plan.log_path.with_extension("blg"), plan.synctex_path.clone()];
            fs::create_dir_all(plan.pdf_path.parent().unwrap()).unwrap();
            for (path, bytes) in paths.iter().zip(&prior) {
                fs::write(path, bytes).unwrap();
            }
            // Model a previous accepted run with different SyncTeX and log;
            // publication bugs must not silently replace any of the four files.
            session.last_good_pdf = Some(plan.pdf_path.clone());
            session.log_text = OLD_LOG.into();
            session.diagnostics = vec![Diagnostic::error("accepted prior diagnostic")];
            session.synctex = Some(load_synctex(&plan.synctex_path, &plan.cwd).unwrap());
            session.status = BuildStatus::Succeeded;
            assert_eq!(session.sync_forward(&root_path.join("main.tex"), 3).found().unwrap().page, 1);
            (Self { root, _tools: tools, plan, paths, prior, candidate }, session)
        }

        // Exercise actual Session::start_build_with_plan + spawn_build, and
        // freeze the completed, real worker report before the owner polls it.
        // Requeue the exact report on the same job, preserving ID, cancellation
        // token and progress. No new test seam, sleep, or timing-based ordering.
        fn complete_before_poll(&self, session: &mut Session) -> (u64, Arc<AtomicBool>) {
            let id = session.start_build_with_plan(self.plan.clone()).unwrap();
            let job = session.job.as_mut().unwrap();
            let completed = job.rx.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|error| {
                job.cancel.store(true, Ordering::Relaxed);
                panic!("fixture worker did not complete: {error}");
            });
            assert_eq!(completed.report.id, id);
            assert!(Arc::ptr_eq(&completed.authority, &job.authority));
            assert!(completed.report.success && !completed.report.cancelled, "{:?}", completed.report);
            let candidate = completed.report.pdf.as_ref().unwrap();
            assert_ne!(candidate, &self.plan.pdf_path, "completed worker PDF must still be private");
            assert_eq!(candidate.file_name(), self.plan.pdf_path.file_name());
            assert_eq!(candidate.parent().and_then(Path::parent), self.plan.pdf_path.parent());
            assert!(completed.report.synctex.is_some(), "fixture must have parsed a real synthetic SyncTeX sample");
            assert_eq!(completed.report.log, NEW_LOG);
            let (tx, rx) = mpsc::channel();
            tx.send(completed).unwrap();
            job.rx = rx;
            assert_eq!(job.id, id);
            assert!(!job.cancel.load(Ordering::Relaxed));
            (id, job.cancel.clone())
        }

        fn artifact_bytes(&self) -> [Vec<u8>; 4] {
            self.paths.each_ref().map(|path| fs::read(path).unwrap())
        }

        fn assert_previous_state(&self, session: &Session) {
            assert_eq!(session.last_good_pdf(), Some(self.plan.pdf_path.as_path()));
            assert_eq!(session.log_text(), OLD_LOG);
            assert_eq!(session.diagnostics(), &[Diagnostic::error("accepted prior diagnostic")]);
            assert_eq!(session.sync_forward(&self.plan.cwd.join("main.tex"), 3).found().unwrap().page, 1);
        }

        fn assert_source_unchanged(&self) {
            assert_eq!(fs::read(self.plan.cwd.join("main.tex")).unwrap(), SOURCE);
        }
    }

    #[test]
    fn fac1b1_receipt_replay_never_affects_actual_fake_owner_and_stop_retires_waiting_event() {
        let (fixture, mut session) = Fixture::new();
        session.execute("file.insert", &json!({"text":"% first checked Save\n"})).unwrap();
        let first = session.save_with_event(false).unwrap().into_event().expect("positive Save");
        assert_eq!(session.consume_verified_save_event(&first), Some(VerifiedSaveOrigin::Explicit));
        let (a, cancel) = fixture.complete_before_poll(&mut session);
        let diagnostic_epoch = session.ai_diagnostic_epoch;
        assert_eq!(session.consume_verified_save_event(&first), None);
        assert_eq!(session.current_build, Some(a));
        assert!(session.queued_build.is_none() && !cancel.load(Ordering::Relaxed));
        assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        assert_eq!(fixture.artifact_bytes(), fixture.prior);

        // A genuinely later Save while the old fake worker is unpolled has a
        // fresh event. Explicit Stop must retire that still-unused event too.
        session.execute("file.insert", &json!({"text":"% second checked Save\n"})).unwrap();
        let waiting = session.save_with_event(false).unwrap().into_event().expect("later Save");
        assert!(session.cancel_build());
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Cancelled);
        assert_eq!(session.consume_verified_save_event(&waiting), None);
        assert_eq!(session.consume_verified_save_event(&first), None);
        assert!(!session.has_build_worker());
        assert_eq!(fixture.artifact_bytes(), fixture.prior);

        // A fresh verified Save can request a fresh genuine fake owner.
        session.execute("file.insert", &json!({"text":"% third checked Save\n"})).unwrap();
        let fresh = session.save_with_event(false).unwrap().into_event().expect("fresh Save");
        assert_eq!(session.consume_verified_save_event(&waiting), None);
        assert_eq!(session.consume_verified_save_event(&fresh), Some(VerifiedSaveOrigin::Explicit));
        let (b, _) = fixture.complete_before_poll(&mut session);
        assert_ne!(a, b);
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Succeeded);
        assert_eq!(session.consume_verified_save_event(&fresh), None);
        assert_eq!(fixture.artifact_bytes(), fixture.candidate);
    }

    #[test]
    fn fac1a_completed_worker_cannot_publish_before_owner_poll() {
        let (fixture, mut session) = Fixture::new();
        fixture.complete_before_poll(&mut session);
        assert_eq!(session.status(), BuildStatus::Running);
        fixture.assert_previous_state(&session);
        fixture.assert_source_unchanged();
        assert_eq!(fixture.artifact_bytes(), fixture.prior, "candidate must remain unpublished while its report is pending");
    }

    #[test]
    fn fac1a_current_owner_poll_commits_candidate_and_late_stop_is_inert() {
        let (fixture, mut session) = Fixture::new();
        fixture.complete_before_poll(&mut session);
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Succeeded);
        assert_eq!(session.log_text(), NEW_LOG);
        assert_eq!(session.last_good_pdf(), Some(fixture.plan.pdf_path.as_path()));
        assert_eq!(session.sync_forward(&fixture.plan.cwd.join("main.tex"), 7).found().unwrap().page, 2);
        assert_ne!(session.diagnostics(), &[Diagnostic::error("accepted prior diagnostic")]);
        assert!(!session.has_build_worker());
        assert!(!session.cancel_build(), "a completed owner commit remains legitimate");
        fixture.assert_source_unchanged();
        assert_eq!(fixture.artifact_bytes(), fixture.candidate);
    }

    #[test]
    fn fac1a_stop_after_worker_completion_retains_prior_accepted_files() {
        let (fixture, mut session) = Fixture::new();
        let (_, cancel) = fixture.complete_before_poll(&mut session);
        assert!(session.cancel_build());
        assert!(cancel.load(Ordering::Relaxed));
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Cancelled);
        assert!(!session.has_build_worker());
        fixture.assert_previous_state(&session);
        fixture.assert_source_unchanged();
        assert_eq!(fixture.artifact_bytes(), fixture.prior, "Stop before owner poll cannot replace prior files");
    }

    #[test]
    fn fac1a_only_latest_waits_behind_completed_worker_and_stop_clears_queue() {
        let (fixture, mut session) = Fixture::new();
        let (a, cancel) = fixture.complete_before_poll(&mut session);
        let b = session.start_build_with_plan(fixture.plan.clone()).unwrap();
        let c = session.start_build_with_plan(fixture.plan.clone()).unwrap();
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert!(cancel.load(Ordering::Relaxed));
        assert!(session.job.as_ref().is_some_and(|job| job.id == a));
        assert!(session.queued_build.as_ref().is_some_and(|(owner, _)| owner.id == c));
        // Stop before polling A, so neither synthetic B nor C starts.
        assert!(session.cancel_build());
        assert!(session.queued_build.is_none());
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Cancelled);
        assert!(!session.has_build_worker());
        fixture.assert_previous_state(&session);
        fixture.assert_source_unchanged();
        assert_eq!(fixture.artifact_bytes(), fixture.prior, "superseded completed A cannot replace prior files");
    }

    #[test]
    fn fac1a_latest_queued_request_alone_can_publish_after_old_worker_finishes() {
        let (fixture, mut session) = Fixture::new();
        let (a, cancel) = fixture.complete_before_poll(&mut session);
        let b = session.start_build_with_plan(fixture.plan.clone()).unwrap();
        let c = session.start_build_with_plan(fixture.plan.clone()).unwrap();
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert!(cancel.load(Ordering::Relaxed));
        assert_eq!(fixture.artifact_bytes(), fixture.prior);
        assert!(session.poll_build());
        let job = session.job.as_mut().unwrap();
        assert_eq!(job.id, c, "only the latest queued fake request starts");
        let completed = job.rx.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|error| {
            job.cancel.store(true, Ordering::Relaxed);
            panic!("latest fixture worker did not complete: {error}");
        });
        assert_eq!(completed.report.id, c);
        assert!(completed.report.success);
        let (tx, rx) = mpsc::channel();
        tx.send(completed).unwrap();
        job.rx = rx;
        assert_eq!(fixture.artifact_bytes(), fixture.prior);
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Succeeded);
        assert_eq!(fixture.artifact_bytes(), fixture.candidate);
        assert!(!session.has_build_worker());
        fixture.assert_source_unchanged();
    }

    #[test]
    fn fac1a_switch_project_before_poll_revokes_old_publication() {
        let (fixture, mut session) = Fixture::new();
        let (other, other_session) = Fixture::new();
        drop(other_session);
        let (_, cancel) = fixture.complete_before_poll(&mut session);
        session.open_project(other.root.path()).unwrap();
        assert!(cancel.load(Ordering::Relaxed));
        session.poll_build();
        assert_eq!(session.status(), BuildStatus::Idle);
        assert!(session.last_good_pdf().is_none() && session.synctex.is_none());
        assert!(session.log_text().is_empty() && session.diagnostics().is_empty());
        assert!(!session.has_build_worker());
        fixture.assert_source_unchanged();
        other.assert_source_unchanged();
        assert_eq!(other.artifact_bytes(), other.prior, "new project artifacts must remain untouched");
        assert_eq!(fixture.artifact_bytes(), fixture.prior, "old project artifacts must also remain untouched");
    }

    #[test]
    fn fac1a_reopen_same_root_before_poll_revokes_old_activation() {
        let (fixture, mut session) = Fixture::new();
        let (_, cancel) = fixture.complete_before_poll(&mut session);
        session.open_project(fixture.root.path()).unwrap();
        assert!(cancel.load(Ordering::Relaxed));
        session.poll_build();
        assert_eq!(session.status(), BuildStatus::Idle);
        assert!(session.last_good_pdf().is_none() && session.synctex.is_none());
        assert!(session.log_text().is_empty() && session.diagnostics().is_empty());
        assert!(!session.has_build_worker());
        fixture.assert_source_unchanged();
        assert_eq!(fixture.artifact_bytes(), fixture.prior, "root pathname equality is not activation authority");
    }

    #[test]
    fn fac1a_drop_before_poll_does_not_publish_completed_candidate() {
        let (fixture, mut session) = Fixture::new();
        let (_, cancel) = fixture.complete_before_poll(&mut session);
        drop(session);
        fixture.assert_source_unchanged();
        assert_eq!(fixture.artifact_bytes(), fixture.prior, "dropping Session revokes unpolled publication");
        assert!(cancel.load(Ordering::Relaxed), "drop must revoke outstanding worker capability");
    }
}

// These channel-only tests run on every supported platform. They exercise
// progress independently of artifact production (no subprocesses of any kind).
fn project() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("main.tex"), "fixture source").unwrap();
    root
}

fn progress_job(session: &mut Session) -> (mpsc::Sender<build_publication::PreparedJob>, mpsc::Sender<String>, Arc<AtomicBool>) {
    let (tx, rx) = mpsc::channel();
    let (progress_tx, progress) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let id = 41;
    session.next_id = id + 1;
    let authority = build_publication::Authority::new(session, id).unwrap();
    session.job = Some(BuildJob { id, authority, rx, progress, cancel: cancel.clone() });
    session.current_build = Some(id);
    session.status = BuildStatus::Running;
    (tx, progress_tx, cancel)
}

fn completed_old_report(session: &Session) -> build_publication::PreparedJob {
    let authority = session.job.as_ref().unwrap().authority.clone();
    build_publication::PreparedJob::failed(
        authority,
        BuildReport {
            id: 41,
            success: false,
            cancelled: true,
            timed_out: false,
            duration: Duration::ZERO,
            pdf: None,
            synctex: None,
            symbols: None,
            diagnostics: Vec::new(),
            log: "old report log".into(),
            command: String::new(),
            error: None,
        },
    )
}

#[test]
fn fac1a_current_progress_remains_visible() {
    let root = project();
    let mut session = Session::new();
    session.open_project(root.path()).unwrap();
    let (_tx, progress, _cancel) = progress_job(&mut session);
    progress.send("current worker progress".into()).unwrap();
    assert!(session.poll_build());
    assert_eq!(session.build_progress(), Some("current worker progress"));
    assert_eq!(session.status(), BuildStatus::Running);
}

#[test]
fn fac1a_switch_rejects_old_progress_even_when_report_channel_is_empty() {
    let old = project();
    let new = project();
    let mut session = Session::new();
    session.open_project(old.path()).unwrap();
    let (tx, progress, cancel) = progress_job(&mut session);
    session.open_project(new.path()).unwrap();
    assert!(cancel.load(Ordering::Relaxed));
    progress.send("revoked old project progress".into()).unwrap();
    let changed = session.poll_build();
    assert!(session.job.is_some(), "still waiting for old worker to stop");
    tx.send(completed_old_report(&session)).unwrap();
    session.poll_build();
    assert!(!session.has_build_worker());
    assert_eq!(session.status(), BuildStatus::Idle);
    assert!(session.log_text().is_empty());
    assert_eq!(session.build_progress(), None);
    assert!(!changed, "stale progress must not trigger visible state changes");
}

#[test]
fn fac1a_switch_rejects_old_progress_and_completed_report_together() {
    let old = project();
    let new = project();
    let mut session = Session::new();
    session.open_project(old.path()).unwrap();
    let (tx, progress, cancel) = progress_job(&mut session);
    session.open_project(new.path()).unwrap();
    assert!(cancel.load(Ordering::Relaxed));
    progress.send("revoked completed progress".into()).unwrap();
    tx.send(completed_old_report(&session)).unwrap();
    let changed = session.poll_build();
    assert!(!session.has_build_worker());
    assert_eq!(session.status(), BuildStatus::Idle);
    assert!(session.log_text().is_empty());
    assert_eq!(session.build_progress(), None);
    assert!(!changed);
}

#[test]
fn fac1a_latest_queued_request_rejects_progress_from_revoked_worker() {
    let root = project();
    let mut session = Session::new();
    session.open_project(root.path()).unwrap();
    let (tx, progress, cancel) = progress_job(&mut session);
    // This plan never starts: B/C queue behind A, then Stop clears them.
    let toolchain = Toolchain {
        latexmk: Some(pho_typeset_build::Tool { path: root.path().join("never-spawn-fixture"), version: "fixture".into() }),
        ..Toolchain::default()
    };
    let plan = pho_typeset_build::plan(session.project().unwrap(), &toolchain, None).unwrap();
    let b = session.start_build_with_plan(plan.clone()).unwrap();
    let c = session.start_build_with_plan(plan).unwrap();
    assert_ne!(b, c);
    assert!(cancel.load(Ordering::Relaxed));
    progress.send("superseded worker progress".into()).unwrap();
    let changed = session.poll_build();
    assert!(session.queued_build.as_ref().is_some_and(|(owner, _)| owner.id == c));
    assert!(session.cancel_build());
    tx.send(completed_old_report(&session)).unwrap();
    session.poll_build();
    assert!(session.queued_build.is_none() && !session.has_build_worker());
    assert_eq!(session.status(), BuildStatus::Cancelled);
    assert_eq!(session.build_progress(), None);
    assert!(!changed);
}
