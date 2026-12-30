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
            crate::build_publication::seal_seeded_test_artifacts(&mut session).unwrap();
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

    // FAC1b2b3 residual direct closed bibliography writes and a directory-only
    // side effect. No archive, conflict-copy, private staging or compiler change.
    mod fac1b2b3 {
        use super::*;
        use std::os::unix::fs::MetadataExt as _;

        const EXISTING: &str = "@misc{existing, title={Old}}";
        // Structured updates preserve the original entry formatting.
        const UPDATED: &str = "@misc{existing, title={Updated}}";
        const ORIGINAL: &str = "@misc{existing, title={Old}}\n@misc{neighbor, title={Keep}}\n";
        const ADDITION: &str = "@misc{added, title={Added}}";

        fn setup() -> (Fixture, Session, PathBuf, (u64, u64)) {
            let (fixture, mut session) = Fixture::new();
            let bib = fixture.plan.cwd.join("references.bib");
            fs::write(&bib, ORIGINAL).unwrap();
            session.refresh_project().unwrap();
            assert_eq!(session.bibliography().find("existing").unwrap().1.title(), Some("Old"));
            assert!(session.documents().iter().all(|document| document.path != bib));
            let main = main_identity(&fixture);
            (fixture, session, bib, main)
        }

        fn main_identity(fixture: &Fixture) -> (u64, u64) {
            let meta = fs::metadata(fixture.plan.cwd.join("main.tex")).unwrap();
            (meta.dev(), meta.ino())
        }

        fn assert_before_poll(fixture: &Fixture, session: &Session, main: (u64, u64), id: u64) {
            fixture.assert_source_unchanged();
            assert_eq!(main_identity(fixture), main);
            assert_eq!(session.project().unwrap().main(), fixture.plan.cwd.join("main.tex"));
            assert_eq!(session.next_id, id + 1, "this operation did not request a build");
            assert!(session.verified_save_event.is_none(), "these operations must not mint a Save event");
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            fixture.assert_previous_state(session);
        }

        fn assert_retired(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.prior, "a later residual source attempt must not publish the older private candidate");
            fixture.assert_previous_state(session);
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert!(session.build_saved_superseded());
            assert!(!session.build_publication_unverified());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
            assert!(session.verified_save_event.is_none());
            assert_eq!(session.build_progress(), None);
        }

        fn assert_candidate(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.candidate);
            assert_eq!(session.status(), BuildStatus::Succeeded);
            assert_eq!(session.last_good_pdf(), Some(fixture.plan.pdf_path.as_path()));
            assert_eq!(session.log_text(), NEW_LOG);
            assert_eq!(session.sync_forward(&fixture.plan.cwd.join("main.tex"), 7).found().unwrap().page, 2);
            assert!(!session.build_publication_unverified() && !session.build_saved_superseded());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        #[test]
        fn fac1b2b3_closed_bibliography_append_retires_completed_worker() {
            let (fixture, mut session, bib, main) = setup();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            let result = session.execute("bib.add_entry", &json!({"entry": ADDITION, "key": "added"})).unwrap();
            assert_eq!(result["relative"], "references.bib");
            assert_eq!(result["key"], "added");
            assert!(result.get("dirty").is_none());
            assert_eq!(fs::read_to_string(&bib).unwrap(), format!("{ORIGINAL}\n{ADDITION}\n"));
            assert_eq!(session.bibliography().find("added").unwrap().1.title(), Some("Added"));
            assert_eq!(session.bibliography().find("neighbor").unwrap().1.title(), Some("Keep"));
            assert!(session.documents().iter().all(|document| document.path != bib));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }

        #[test]
        fn fac1b2b3_closed_bibliography_update_retires_completed_worker() {
            let (fixture, mut session, bib, main) = setup();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            let result = session.execute("bib.update_entry", &json!({"key": "existing", "fields": {"title": "Updated"}})).unwrap();
            assert_eq!(result["key"], "existing");
            assert!(result.get("dirty").is_none());
            assert_eq!(fs::read_to_string(&bib).unwrap(), ORIGINAL.replace(EXISTING, UPDATED));
            assert_eq!(session.bibliography().find("existing").unwrap().1.title(), Some("Updated"));
            assert_eq!(session.bibliography().find("neighbor").unwrap().1.title(), Some("Keep"));
            assert!(session.documents().iter().all(|document| document.path != bib));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }

        #[test]
        fn fac1b2b3_open_bibliography_buffer_only_actions_preserve_owner() {
            let (fixture, mut session, bib, main) = setup();
            session.open_file(&bib).unwrap();
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let epoch = session.saved_source_epoch.clone();
            let added = session.execute("bib.add_entry", &json!({"entry": ADDITION, "key": "added"})).unwrap();
            let updated = session.execute("bib.update_entry", &json!({"key": "existing", "fields": {"title": "Updated"}})).unwrap();
            assert_eq!(added["dirty"], true);
            assert_eq!(updated["dirty"], true);
            let document = session.active_document().unwrap();
            assert_eq!(document.path, bib);
            assert!(document.dirty && document.original == ORIGINAL);
            assert_eq!(document.text, format!("{}\n{ADDITION}\n", ORIGINAL.replace(EXISTING, UPDATED)));
            assert_eq!(fs::read_to_string(&bib).unwrap(), ORIGINAL);
            assert_eq!(session.current_build, Some(a));
            assert!(Arc::ptr_eq(&epoch, &session.saved_source_epoch));
            assert!(!cancel.load(Ordering::Relaxed));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
            assert!(session.active_document().unwrap().dirty);
        }

        #[test]
        fn fac1b2b3_bibliography_preflight_refusals_preserve_owner() {
            let (fixture, mut session, bib, main) = setup();
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let epoch = session.saved_source_epoch.clone();
            assert!(session.execute("bib.add_entry", &json!({"entry": ADDITION, "key": "existing"})).is_err());
            assert!(session.execute("bib.add_entry", &json!({"entry": ADDITION, "key": "invalid key"})).is_err());
            assert!(session.execute("bib.update_entry", &json!({"key": "missing", "fields": {"title": "Updated"}})).is_err());
            assert_eq!(fs::read_to_string(&bib).unwrap(), ORIGINAL);
            assert_eq!(session.current_build, Some(a));
            assert!(Arc::ptr_eq(&epoch, &session.saved_source_epoch));
            assert!(!cancel.load(Ordering::Relaxed));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
        }

        #[test]
        fn fac1b2b3_failed_main_rename_after_parent_creation_retires_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            let main = main_identity(&fixture);
            let folder = fixture.plan.cwd.join("new-folder");
            let target = folder.join("main.txt");
            assert!(!folder.exists());
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            let failure = session.execute("project.file.rename", &json!({"from": "main.tex", "to": "new-folder/main.txt"})).unwrap_err();
            assert!(failure.to_string().contains("the main document must have a TeX or Typst extension"));
            // The current route creates this parent before rejecting the
            // main extension. The canonical main file itself was not moved.
            assert!(folder.is_dir() && !target.exists());
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }
    }

    // FAC1b2b4a: import and conflict-copy are explicit Session operations,
    // not Save receipts. The actual file effects precede polling the worker.
    mod fac1b2b4a {
        use super::*;

        const IMPORTED: &str = "synthetic imported project source\n";
        const COPY: &str = "synthetic unsaved conflict copy\n";

        fn archive_fixture() -> (tempfile::TempDir, PathBuf) {
            let holder = tempfile::tempdir().unwrap_or_else(|error| panic!("fixture archive directory: {error}"));
            let root = holder.path().join("source");
            fs::create_dir(&root).unwrap_or_else(|error| panic!("fixture archive source: {error}"));
            let main = root.join("main.tex");
            fs::write(&main, IMPORTED).unwrap_or_else(|error| panic!("fixture archive source bytes: {error}"));
            let zip = holder.path().join("fixture.zip");
            assert_eq!(
                crate::archive::write_zip(&zip, &root, &[("main.tex".into(), main)]).unwrap_or_else(|error| panic!("fixture ZIP writer: {error}")),
                1
            );
            (holder, zip)
        }

        fn import(session: &mut Session, zip: &Path, dest: &Path) {
            let result = session
                .execute("project.import_zip", &json!({"zip": zip, "dest": dest}))
                .unwrap_or_else(|error| panic!("actual fixture ZIP import: {error}"));
            assert_eq!(result["files"], 1);
            assert_eq!(fs::read_to_string(dest.join("main.tex")).unwrap_or_else(|error| panic!("imported source: {error}")), IMPORTED);
        }

        fn edit(session: &mut Session) {
            let doc = session.active_document().unwrap_or_else(|| panic!("fixture document"));
            let edit = BufferEdit { path: doc.path.clone(), before: doc.text.clone(), after: COPY.into() };
            assert_eq!(session.apply_transaction(vec![edit]).unwrap_or_else(|error| panic!("fixture buffer edit: {error}")), 1);
        }

        fn save_copy(session: &mut Session, fixture: &Fixture) {
            let result = session.execute("file.save_conflict_copy", &json!({})).unwrap_or_else(|error| panic!("actual conflict copy: {error}"));
            let copy = fixture.plan.cwd.join("main.tex.conflict");
            assert_eq!(result["path"].as_str().map(Path::new), Some(copy.as_path()));
            assert_eq!(fs::read_to_string(&copy).unwrap_or_else(|error| panic!("conflict side file: {error}")), COPY);
            let doc = session.active_document().unwrap_or_else(|| panic!("fixture document"));
            assert!(doc.dirty && doc.text == COPY);
            fixture.assert_source_unchanged();
        }

        fn before_poll(fixture: &Fixture, session: &Session, owner: u64) {
            assert_eq!(session.project().unwrap_or_else(|| panic!("old project remains active")).root(), fixture.plan.cwd.as_path());
            assert_eq!(session.next_id, owner + 1, "no subsequent Compile request");
            assert!(session.verified_save_event.is_none(), "not an auto-Compile Save receipt");
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            fixture.assert_source_unchanged();
        }

        fn retired(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.prior, "a later contained file creation must not publish the old private candidate");
            fixture.assert_previous_state(session);
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert!(session.build_saved_superseded());
            assert!(!session.build_publication_unverified());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        fn accepted(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.candidate);
            assert_eq!(session.status(), BuildStatus::Succeeded);
            assert_eq!(session.log_text(), NEW_LOG);
            assert_eq!(session.sync_forward(&fixture.plan.cwd.join("main.tex"), 7).found().unwrap_or_else(|| panic!("new fixture index")).page, 2);
            assert!(!session.build_saved_superseded() && !session.build_publication_unverified());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        #[test]
        fn fac1b2b4a_contained_zip_import_retires_completed_worker_before_open() {
            let (fixture, mut session) = Fixture::new();
            let (_holder, zip) = archive_fixture();
            let dest = fixture.plan.cwd.join("imported");
            let (owner, _) = fixture.complete_before_poll(&mut session);
            let epoch = session.ai_diagnostic_epoch;
            import(&mut session, &zip, &dest);
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, epoch);
        }

        #[test]
        fn fac1b2b4a_outside_zip_import_preserves_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            let (holder, zip) = archive_fixture();
            let dest = holder.path().join("imported");
            let (owner, _) = fixture.complete_before_poll(&mut session);
            import(&mut session, &zip, &dest);
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }

        #[test]
        fn fac1b2b4a_zip_import_without_open_project_remains_supported() {
            let (holder, zip) = archive_fixture();
            let mut session = Session::new();
            import(&mut session, &zip, &holder.path().join("imported"));
            assert!(session.project().is_none() && session.verified_save_event.is_none());
            assert!(!session.has_build_worker());
        }

        #[test]
        fn fac1b2b4a_existing_contained_zip_destination_preserves_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            let (_holder, zip) = archive_fixture();
            let dest = fixture.plan.cwd.join("existing");
            fs::create_dir(&dest).unwrap_or_else(|error| panic!("fixture existing folder: {error}"));
            let (owner, _) = fixture.complete_before_poll(&mut session);
            assert!(session.execute("project.import_zip", &json!({"zip": zip, "dest": dest})).is_err());
            assert!(!dest.join("main.tex").exists());
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }

        #[test]
        fn fac1b2b4a_conflict_copy_creation_retires_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            edit(&mut session);
            let (owner, _) = fixture.complete_before_poll(&mut session);
            let epoch = session.ai_diagnostic_epoch;
            save_copy(&mut session, &fixture);
            assert!(
                pho_typeset_project::scan_root(&fixture.plan.cwd)
                    .unwrap_or_else(|error| panic!("fresh fixture scan: {error}"))
                    .iter()
                    .any(|file| file.relative == "main.tex.conflict")
            );
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, epoch);
        }

        #[test]
        fn fac1b2b4a_duplicate_conflict_copy_preserves_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            edit(&mut session);
            save_copy(&mut session, &fixture);
            let (owner, _) = fixture.complete_before_poll(&mut session);
            assert!(session.execute("file.save_conflict_copy", &json!({})).is_err());
            assert_eq!(fs::read_to_string(fixture.plan.cwd.join("main.tex.conflict")).unwrap_or_else(|error| panic!("existing copy: {error}")), COPY);
            let doc = session.active_document().unwrap_or_else(|| panic!("fixture document"));
            assert!(doc.dirty && doc.text == COPY);
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }
    }

    // FAC1b2b4b: ordinary source ZIP output. Keep real private archive
    // staging distinct from final in-project publication and refusal.
    mod fac1b2b4b {
        use super::*;

        fn previous_archive(dest: &Path) -> Vec<u8> {
            let holder = tempfile::tempdir().unwrap_or_else(|error| panic!("old fixture archive root: {error}"));
            let source = holder.path().join("previous.tex");
            fs::write(&source, "previous synthetic archive").unwrap_or_else(|error| panic!("old fixture source: {error}"));
            assert_eq!(
                crate::archive::write_zip(dest, holder.path(), &[("previous.tex".into(), source)])
                    .unwrap_or_else(|error| panic!("old fixture archive: {error}")),
                1
            );
            fs::read(dest).unwrap_or_else(|error| panic!("old fixture archive bytes: {error}"))
        }

        fn export(session: &mut Session, dest: &Path) {
            let result = session.execute("project.export_zip", &json!({"dest": dest})).unwrap_or_else(|error| panic!("fixture ZIP output: {error}"));
            assert_eq!(result["files"], 1);
            let bytes = fs::read(dest).unwrap_or_else(|error| panic!("fixture ZIP bytes: {error}"));
            let entries = crate::zipread::read(&bytes).unwrap_or_else(|error| panic!("read ordinary fixture archive: {error}"));
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].name, "main.tex");
            assert_eq!(entries[0].data, SOURCE);
        }

        fn before_poll(fixture: &Fixture, session: &Session, owner: u64) {
            assert_eq!(session.next_id, owner + 1, "ZIP export is not a Compile request");
            assert!(session.verified_save_event.is_none(), "ZIP export is not a Save receipt");
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            fixture.assert_source_unchanged();
        }

        fn accepted(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.candidate);
            assert_eq!(session.status(), BuildStatus::Succeeded);
            assert_eq!(session.log_text(), NEW_LOG);
            assert_eq!(session.sync_forward(&fixture.plan.cwd.join("main.tex"), 7).found().unwrap_or_else(|| panic!("new fixture index")).page, 2);
            assert!(!session.build_saved_superseded() && !session.build_publication_unverified());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        #[test]
        fn fac1b2b4b_new_contained_zip_retires_completed_worker_after_publication() {
            let (fixture, mut session) = Fixture::new();
            let dest = fixture.plan.cwd.join("source.zip");
            let (owner, _) = fixture.complete_before_poll(&mut session);
            let epoch = session.ai_diagnostic_epoch;
            export(&mut session, &dest);
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            assert_eq!(fixture.artifact_bytes(), fixture.prior, "a new contained ZIP publication must retire the older private candidate");
            fixture.assert_previous_state(&session);
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert!(session.build_saved_superseded() && !session.build_publication_unverified());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
            assert_eq!(session.ai_diagnostic_epoch, epoch);
        }

        #[test]
        fn fac1b2b4b_existing_contained_zip_refusal_preserves_bytes_and_owner() {
            let (fixture, mut session) = Fixture::new();
            let dest = fixture.plan.cwd.join("existing.zip");
            let previous = previous_archive(&dest);
            session.refresh_project().unwrap_or_else(|error| panic!("index fixture archive: {error}"));
            assert!(session.project().unwrap_or_else(|| panic!("fixture project")).files().iter().any(|file| file.path == dest));
            let (owner, _) = fixture.complete_before_poll(&mut session);
            let result = session.execute("project.export_zip", &json!({"dest": dest}));
            assert!(result.is_err(), "an existing contained ZIP must not be replaced");
            assert_eq!(fs::read(&dest).unwrap_or_else(|error| panic!("preserved fixture archive: {error}")), previous);
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }

        #[test]
        fn fac1b2b4b_existing_contained_source_refusal_preserves_bytes_and_owner() {
            let (fixture, mut session) = Fixture::new();
            let dest = fixture.plan.cwd.join("notes.tex");
            fs::write(&dest, "fixture notes").unwrap_or_else(|error| panic!("fixture notes: {error}"));
            session.refresh_project().unwrap_or_else(|error| panic!("index fixture notes: {error}"));
            let (owner, _) = fixture.complete_before_poll(&mut session);
            let result = session.execute("project.export_zip", &json!({"dest": dest}));
            assert!(result.is_err(), "an existing contained source must not be replaced");
            assert_eq!(fs::read(&dest).unwrap_or_else(|error| panic!("preserved fixture notes: {error}")), b"fixture notes");
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }

        #[test]
        fn fac1b2b4b_new_contained_nonzip_refusal_does_not_rewrite_name() {
            let (fixture, mut session) = Fixture::new();
            let dest = fixture.plan.cwd.join("output");
            let (owner, _) = fixture.complete_before_poll(&mut session);
            let result = session.execute("project.export_zip", &json!({"dest": dest}));
            assert!(result.is_err(), "a new contained ZIP output must have the selected .zip name");
            assert!(!dest.exists() && !dest.with_extension("zip").exists());
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }

        #[test]
        fn fac1b2b4b_new_outside_zip_preserves_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            let holder = tempfile::tempdir().unwrap_or_else(|error| panic!("outside fixture archive root: {error}"));
            let dest = holder.path().join("source.zip");
            let (owner, _) = fixture.complete_before_poll(&mut session);
            export(&mut session, &dest);
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }

        #[test]
        fn fac1b2b4b_existing_outside_zip_replacement_preserves_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            let holder = tempfile::tempdir().unwrap_or_else(|error| panic!("outside fixture archive root: {error}"));
            let dest = holder.path().join("source.zip");
            let previous = previous_archive(&dest);
            let (owner, _) = fixture.complete_before_poll(&mut session);
            export(&mut session, &dest);
            assert_ne!(fs::read(&dest).unwrap_or_else(|error| panic!("updated outside archive: {error}")), previous);
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
        }

        #[test]
        fn fac1b2b4b_private_archive_failure_before_publication_preserves_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            let missing = fixture.plan.cwd.join("zz-missing.tex");
            fs::write(&missing, "synthetic optional source").unwrap_or_else(|error| panic!("fixture indexed source: {error}"));
            session.refresh_project().unwrap_or_else(|error| panic!("index fixture source: {error}"));
            // Establish a stale archive source list before accepting a worker.
            // No subsequent source write occurs during this failing export.
            fs::remove_file(&missing).unwrap_or_else(|error| panic!("remove optional fixture source: {error}"));
            assert!(session.project().unwrap_or_else(|| panic!("fixture project")).files().iter().any(|file| file.path == missing));
            let dest = fixture.plan.cwd.join("source.zip");
            let (owner, _) = fixture.complete_before_poll(&mut session);
            assert!(session.execute("project.export_zip", &json!({"dest": dest})).is_err());
            assert!(!dest.exists());
            before_poll(&fixture, &session, owner);
            assert!(session.poll_build());
            accepted(&fixture, &session);
            assert!(!missing.exists());
        }
    }

    // FAC1b2a: distinguish a known checked source write from an unsaved
    // buffer revision. Reuse the FAC1a real fake-worker staging boundary;
    // neither source events nor worker ownership are manufactured here.
    mod fac1b2a {
        use super::*;

        const EDITED: &str = "\\documentclass{article}\n\\begin{document}Saved later\\end{document}\n";

        fn edit_active(session: &mut Session, after: &str) {
            let document = session.active_document().unwrap_or_else(|| panic!("active fixture document"));
            let edit = BufferEdit { path: document.path.clone(), before: document.text.clone(), after: after.into() };
            assert_ne!(edit.before, edit.after);
            assert_eq!(session.apply_transaction(vec![edit]).unwrap_or_else(|error| panic!("synthetic buffer edit: {error}")), 1);
            assert!(session.active_document().unwrap_or_else(|| panic!("fixture document remains open")).dirty);
        }

        fn second_open(fixture: &Fixture, session: &mut Session) -> PathBuf {
            let other = fixture.plan.cwd.join("other.tex");
            fs::write(&other, "Other original").unwrap_or_else(|error| panic!("synthetic second source: {error}"));
            session.refresh_project().unwrap_or_else(|error| panic!("index synthetic source before request: {error}"));
            session.open_file(&other).unwrap_or_else(|error| panic!("open synthetic second source: {error}"));
            other
        }

        fn assert_prior(fixture: &Fixture, session: &Session) {
            // Assert all four raw canonical artifacts first, then authority.
            assert_eq!(fixture.artifact_bytes(), fixture.prior, "a known later Save must not publish an older private worker candidate");
            fixture.assert_previous_state(session);
            assert!(!session.build_publication_unverified(), "known supersession is not partial/uncertain publication");
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
            assert_eq!(session.build_progress(), None);
        }

        fn assert_candidate(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.candidate);
            assert_eq!(session.status(), BuildStatus::Succeeded);
            assert_eq!(session.last_good_pdf(), Some(fixture.plan.pdf_path.as_path()));
            assert_eq!(session.log_text(), NEW_LOG);
            assert_eq!(session.sync_forward(&fixture.plan.cwd.join("main.tex"), 7).found().unwrap_or_else(|| panic!("new SyncTeX")).page, 2);
            assert!(!session.build_publication_unverified());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        fn receive_current(session: &mut Session, id: u64) {
            let job = session.job.as_mut().unwrap_or_else(|| panic!("actual fake worker started"));
            assert_eq!(job.id, id);
            let completed = job.rx.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|error| {
                job.cancel.store(true, Ordering::Relaxed);
                panic!("fixture worker did not complete: {error}");
            });
            assert_eq!(completed.report.id, id);
            assert!(Arc::ptr_eq(&completed.authority, &job.authority));
            let (tx, rx) = mpsc::channel();
            tx.send(completed).unwrap_or_else(|_| panic!("preserve actual fake completion"));
            job.rx = rx;
        }

        #[test]
        fn fac1b2a_checked_save_without_new_request_revokes_completed_worker() {
            let (fixture, mut session) = Fixture::new();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            edit_active(&mut session, EDITED);
            fixture.assert_source_unchanged();
            let saved = session.save_with_event(false).unwrap();
            assert_eq!(saved.written(), 1);
            assert!(saved.into_event().is_some());
            assert_eq!(fs::read(fixture.plan.cwd.join("main.tex")).unwrap(), EDITED.as_bytes());
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(session.next_id, a + 1, "no subsequent Compile request was accepted");
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_prior(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch, "stale worker must not mint accepted diagnostic authority");
        }

        #[test]
        fn fac1b2a_nonmain_checked_save_revokes_completed_worker_without_main_pin_change() {
            use std::os::unix::fs::MetadataExt as _;

            let (fixture, mut session) = Fixture::new();
            let main = fixture.plan.cwd.join("main.tex");
            let other = second_open(&fixture, &mut session);
            assert!(session.project().unwrap().files().iter().any(|file| file.path == other));
            let main_before = fs::metadata(&main).unwrap();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            edit_active(&mut session, "Other saved later");
            assert_eq!(fs::read(&other).unwrap(), b"Other original");
            let saved = session.save_with_event(false).unwrap();
            assert_eq!(saved.written(), 1);
            assert!(saved.into_event().is_some());
            assert_eq!(fs::read(&other).unwrap(), b"Other saved later");
            assert!(!session.active_document().unwrap().dirty);
            let main_after = fs::metadata(&main).unwrap();
            assert_eq!((main_after.dev(), main_after.ino()), (main_before.dev(), main_before.ino()));
            fixture.assert_source_unchanged();
            assert_eq!(session.next_id, a + 1);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_prior(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }

        #[test]
        fn fac1b2a_same_byte_positive_save_is_distinct_from_noop() {
            let (fixture, mut session) = Fixture::new();
            let (a, _) = fixture.complete_before_poll(&mut session);
            edit_active(&mut session, EDITED);
            edit_active(&mut session, std::str::from_utf8(SOURCE).unwrap());
            fixture.assert_source_unchanged();
            assert!(session.active_document().unwrap().dirty);
            let saved = session.autosave_except_with_event(&[]).unwrap();
            assert_eq!(saved.written(), 1, "actual checked positive write, not a forged dirty flag or zero-write Save");
            assert!(saved.into_event().is_some());
            fixture.assert_source_unchanged();
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(session.next_id, a + 1);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_prior(&fixture, &session);
        }

        #[test]
        fn fac1b2a_partial_save_all_revokes_completed_worker_without_new_event() {
            let (fixture, mut session) = Fixture::new();
            let main = fixture.plan.cwd.join("main.tex");
            let other = second_open(&fixture, &mut session);
            edit_active(&mut session, "Other unsaved");
            session.open_file(&main).unwrap();
            edit_active(&mut session, EDITED);
            fs::write(&other, "Other external conflict").unwrap();
            let (a, _) = fixture.complete_before_poll(&mut session);
            // The conflict is already on disk before A starts. The first
            // actual in-session write commits main; the second refuses.
            let before = session.revision();
            assert!(matches!(session.save_with_event(true), Err(EngineError::SourceChanged(path)) if path == other));
            assert!(session.verified_save_event.is_none());
            assert_eq!(session.revision(), before.wrapping_add(1));
            assert_eq!(fs::read(&main).unwrap(), EDITED.as_bytes());
            assert_eq!(fs::read(&other).unwrap(), b"Other external conflict");
            assert!(!session.active_document().unwrap().dirty);
            let conflicted = session.documents().iter().find(|document| document.path == other).unwrap();
            assert!(conflicted.dirty && conflicted.text == "Other unsaved" && conflicted.original == "Other original");
            assert_eq!(session.next_id, a + 1);
            assert!(session.poll_build());
            assert_prior(&fixture, &session);
        }

        #[test]
        fn fac1b2a_queued_request_before_later_save_never_starts() {
            let (fixture, mut session) = Fixture::new();
            let (a, cancelled_a) = fixture.complete_before_poll(&mut session);
            let b = session.start_build_with_plan(fixture.plan.clone()).unwrap();
            assert_ne!(a, b);
            assert!(cancelled_a.load(Ordering::Relaxed));
            assert!(session.queued_build.as_ref().is_some_and(|(owner, _)| owner.id == b));
            edit_active(&mut session, EDITED);
            assert_eq!(session.save_with_event(false).unwrap().written(), 1);
            assert_eq!(fs::read(fixture.plan.cwd.join("main.tex")).unwrap(), EDITED.as_bytes());
            assert_eq!(session.next_id, b + 1);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            let spawned = session.job.as_ref().map(|job| job.id);
            // Baseline B may wrongly spawn. Always drain any actual worker
            // without granting publication before reporting that regression.
            if let Some(id) = spawned {
                assert!(session.cancel_build());
                receive_current(&mut session, id);
                assert!(session.poll_build());
            }
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert_eq!(spawned, None, "an already superseded queued request must never start a private worker");
            assert_prior(&fixture, &session);
        }

        #[test]
        fn fac1b2a_fresh_request_after_save_can_publish_behind_old_worker() {
            let (fixture, mut session) = Fixture::new();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let b = session.start_build_with_plan(fixture.plan.clone()).unwrap();
            edit_active(&mut session, EDITED);
            assert_eq!(session.save_with_event(false).unwrap().written(), 1);
            let c = session.start_build_with_plan(fixture.plan.clone()).unwrap();
            assert_ne!(a, b);
            assert_ne!(b, c);
            assert_eq!(session.current_build, Some(c));
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            receive_current(&mut session, c);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
            assert_eq!(fs::read(fixture.plan.cwd.join("main.tex")).unwrap(), EDITED.as_bytes());
        }

        #[test]
        fn fac1b2a_unsaved_buffer_edit_does_not_revoke_saved_input_owner() {
            let (fixture, mut session) = Fixture::new();
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let revision = session.revision();
            edit_active(&mut session, EDITED);
            assert_ne!(session.revision(), revision);
            assert_eq!(session.current_build, Some(a));
            assert!(!cancel.load(Ordering::Relaxed));
            fixture.assert_source_unchanged();
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
            fixture.assert_source_unchanged();
            // Saved-input owner success does not make this dirty buffer current.
            assert!(session.active_document().unwrap().dirty);
            assert_eq!(session.active_document().unwrap().text, EDITED);
        }

        #[test]
        fn fac1b2a_zero_write_save_does_not_revoke_saved_input_owner() {
            let (fixture, mut session) = Fixture::new();
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let revision = session.revision();
            let explicit = session.save_with_event(false).unwrap();
            assert_eq!(explicit.written(), 0);
            assert!(explicit.into_event().is_none());
            let automatic = session.autosave_except_with_event(&[]).unwrap();
            assert_eq!(automatic.written(), 0);
            assert!(automatic.into_event().is_none());
            assert_eq!(session.revision(), revision);
            assert_eq!(session.current_build, Some(a));
            assert!(!cancel.load(Ordering::Relaxed));
            fixture.assert_source_unchanged();
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
        }

        #[test]
        fn fac1b2a_preexisting_source_conflict_before_canonical_attempt_is_inert() {
            let (fixture, mut session) = Fixture::new();
            let other = second_open(&fixture, &mut session);
            edit_active(&mut session, "Other unsaved");
            // External bytes predate the request. The subsequent refused Save
            // performs no in-session canonical replacement; this test makes
            // no external-dependency fingerprint/freshness claim.
            fs::write(&other, "Other external conflict").unwrap();
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let revision = session.revision();
            assert!(matches!(session.save_with_event(false), Err(EngineError::SourceChanged(path)) if path == other));
            assert!(session.verified_save_event.is_none());
            assert_eq!(session.revision(), revision);
            assert_eq!(fs::read(&other).unwrap(), b"Other external conflict");
            assert_eq!(session.current_build, Some(a));
            assert!(!cancel.load(Ordering::Relaxed));
            assert!(session.active_document().unwrap().dirty);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
            fixture.assert_source_unchanged();
            assert_eq!(fs::read(&other).unwrap(), b"Other external conflict");
            assert!(session.active_document().unwrap().dirty);
        }
    }

    // FAC1b2b1: staged project-source writes versus private History metadata.
    // A is accepted and actually completed before either pending Reference
    // edits or restore. No test starts a worker through a refused draft route.
    mod fac1b2b1 {
        use super::*;
        use crate::local_bib::{LocalBibKind, LocalBibLibrary, LocalBibPreview, LocalBibSelection};
        use std::os::unix::fs::MetadataExt as _;

        const BIB_OLD: &str = "@misc{original, title = {Project}}\n";
        const BIB_PICKED: &str = "@Article{Picked, title = {Synthetic PHO}, year = 2026}";
        const CHAPTER_OLD: &str = "Original chapter\n";
        const CHAPTER_LATER: &str = "Later saved chapter\n";
        const MAIN_LATER: &str = "\\documentclass{article}\n\\begin{document}Later saved main\\end{document}\n";

        fn staged_session(extra_sources: &[(&str, &str)]) -> (Fixture, tempfile::TempDir, Session) {
            let (fixture, seed) = Fixture::new();
            drop(seed);
            for (name, text) in extra_sources {
                fs::write(fixture.plan.cwd.join(name), text).unwrap_or_else(|error| panic!("synthetic source: {error}"));
            }
            let state = tempfile::tempdir().unwrap_or_else(|error| panic!("synthetic recovery state: {error}"));
            let mut session = Session::with_recovery(state.path().join("recovery"));
            session.open_project(&fixture.plan.cwd).unwrap_or_else(|error| panic!("open actual staged fixture: {error}"));
            // Same previous accepted marker state as the existing FAC1a
            // fixture, now using a real private History/Recovery instance.
            session.last_good_pdf = Some(fixture.plan.pdf_path.clone());
            session.log_text = OLD_LOG.into();
            session.diagnostics = vec![Diagnostic::error("accepted prior diagnostic")];
            session.synctex =
                Some(load_synctex(&fixture.plan.synctex_path, &fixture.plan.cwd).unwrap_or_else(|error| panic!("old fixture index: {error}")));
            crate::build_publication::seal_seeded_test_artifacts(&mut session).unwrap_or_else(|error| panic!("old fixture identity: {error}"));
            session.status = BuildStatus::Succeeded;
            fixture.assert_previous_state(&session);
            (fixture, state, session)
        }

        fn library() -> (tempfile::TempDir, LocalBibLibrary, LocalBibPreview) {
            let holder = tempfile::tempdir().unwrap_or_else(|error| panic!("synthetic reference library: {error}"));
            let root = holder.path().canonicalize().unwrap_or_else(|error| panic!("library root: {error}"));
            fs::write(root.join("library.bib"), format!("{BIB_PICKED}\n")).unwrap_or_else(|error| panic!("fixture library: {error}"));
            let selection = LocalBibSelection::new(LocalBibKind::Folder, root).unwrap_or_else(|error| panic!("fixture library selection: {error}"));
            let library = LocalBibLibrary::open(selection).unwrap_or_else(|error| panic!("fixture library open: {error}"));
            let preview = library.preview("library.bib").unwrap_or_else(|error| panic!("fixture library preview: {error}"));
            assert_eq!(preview.raw_entry("Picked"), Some(BIB_PICKED));
            (holder, library, preview)
        }

        fn add_reference(session: &mut Session, library: &LocalBibLibrary, preview: &LocalBibPreview, target: &Path) {
            let plan = session
                .prepare_local_bib_import(library, preview, "Picked", "refs.bib")
                .unwrap_or_else(|error| panic!("fixture reference plan: {error}"));
            session.apply_local_bib_import(library, preview, plan).unwrap_or_else(|error| panic!("fixture reference Add: {error}"));
            assert_eq!(session.local_reference_pending_path(), Some(target));
            let doc = session.active_document().unwrap_or_else(|| panic!("pending reference document"));
            assert!(doc.dirty && doc.path == target && doc.text == format!("{BIB_OLD}\n{BIB_PICKED}\n"));
            assert_eq!(fs::read(target).unwrap_or_else(|error| panic!("fixture reference disk: {error}")), BIB_OLD.as_bytes());
        }

        fn main_inode(fixture: &Fixture) -> (u64, u64) {
            let meta = fs::metadata(fixture.plan.cwd.join("main.tex")).unwrap_or_else(|error| panic!("fixture main metadata: {error}"));
            (meta.dev(), meta.ino())
        }

        fn assert_reference_retired(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.prior, "a checked later reference write must not publish the old private candidate");
            fixture.assert_previous_state(session);
            assert!(!session.build_publication_unverified());
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert!(session.build_saved_superseded());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        fn assert_history_retired(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.prior, "a known later history restore must not publish the old private candidate");
            // History itself invalidates the accepted PDF/SyncTeX. The
            // revoked report must not restore that authority or change logs.
            assert!(session.last_good_pdf().is_none(), "restore invalidated accepted PDF authority");
            assert!(session.synctex.is_none());
            assert_eq!(session.log_text(), OLD_LOG);
            assert_eq!(session.diagnostics(), &[Diagnostic::error("accepted prior diagnostic")]);
            assert!(!session.build_publication_unverified());
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert!(session.build_saved_superseded());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        fn assert_candidate(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.candidate);
            assert_eq!(session.status(), BuildStatus::Succeeded);
            assert_eq!(session.log_text(), NEW_LOG);
            assert_eq!(session.sync_forward(&fixture.plan.cwd.join("main.tex"), 7).found().unwrap_or_else(|| panic!("new fixture index")).page, 2);
            assert!(!session.build_publication_unverified() && !session.build_saved_superseded());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        fn replace_active(session: &mut Session, after: &str) {
            let doc = session.active_document().unwrap_or_else(|| panic!("fixture active document"));
            let edit = BufferEdit { path: doc.path.clone(), before: doc.text.clone(), after: after.into() };
            assert_ne!(edit.before, edit.after);
            assert_eq!(session.apply_transaction(vec![edit]).unwrap_or_else(|error| panic!("fixture buffer edit: {error}")), 1);
        }

        fn history_snapshot(session: &Session) -> String {
            session.capture_history_now().unwrap_or_else(|error| panic!("fixture snapshot: {error}"))["entry"]["id"]
                .as_str()
                .unwrap_or_else(|| panic!("actual snapshot ID"))
                .to_owned()
        }

        fn assert_backup_text(session: &Session, result: &Value, relative: &str, expected: &str) {
            let id = result["backup_id"].as_str().unwrap_or_else(|| panic!("actual pre-restore backup ID"));
            let files = session.history_snapshot_files(id).unwrap_or_else(|error| panic!("verified pre-restore backup: {error}"));
            assert_eq!(files.iter().find(|(path, _)| path == Path::new(relative)).map(|(_, text)| text.as_str()), Some(expected));
        }

        #[test]
        fn fac1b2b1_reference_checked_positive_save_revokes_completed_worker() {
            let (fixture, _state, mut session) = staged_session(&[("refs.bib", BIB_OLD)]);
            let (lib_root, library, preview) = library();
            let target = fixture.plan.cwd.join("refs.bib");
            let main_before = main_inode(&fixture);
            let (a, _) = fixture.complete_before_poll(&mut session);
            let epoch = session.ai_diagnostic_epoch;
            add_reference(&mut session, &library, &preview, &target);
            let outcome = session.save_with_event(false).unwrap();
            assert_eq!(outcome.written(), 1);
            assert!(outcome.into_event().is_none(), "reference Save is not an auto-Compile receipt");
            assert_eq!(fs::read_to_string(&target).unwrap(), format!("{BIB_OLD}\n{BIB_PICKED}\n"));
            assert_eq!(fs::read_to_string(lib_root.path().join("library.bib")).unwrap(), format!("{BIB_PICKED}\n"));
            assert!(session.local_reference_pending_path().is_none() && !session.has_pending_local_reference());
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(main_inode(&fixture), main_before);
            fixture.assert_source_unchanged();
            assert_eq!(session.next_id, a + 1);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_reference_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, epoch);
        }

        #[test]
        fn fac1b2b1_reference_committed_cleanup_error_revokes_without_auto_receipt() {
            let (fixture, _state, mut session) = staged_session(&[("refs.bib", BIB_OLD)]);
            let (lib_root, library, preview) = library();
            let target = fixture.plan.cwd.join("refs.bib");
            let main_before = main_inode(&fixture);
            let (a, _) = fixture.complete_before_poll(&mut session);
            add_reference(&mut session, &library, &preview, &target);
            session.recovery.as_mut().unwrap().fail_reference_after_publish = true;
            assert!(matches!(session.save_with_event(false), Err(EngineError::LocalReferenceSavePartial { recovery_unverified: true, .. })));
            assert!(session.verified_save_event.is_none());
            assert_eq!(fs::read_to_string(&target).unwrap(), format!("{BIB_OLD}\n{BIB_PICKED}\n"));
            assert_eq!(fs::read_to_string(lib_root.path().join("library.bib")).unwrap(), format!("{BIB_PICKED}\n"));
            assert!(!session.active_document().unwrap().dirty);
            assert!(session.local_reference_pending_path().is_none() && session.has_pending_local_reference());
            assert_eq!(session.reference_cleanup_unverified_path(), Some(target.as_path()));
            assert!(!session.needs_recovery_checkpoint());
            assert!(session.autosave().is_err(), "uncertain cleanup remains manual-only; no retry");
            assert_eq!(main_inode(&fixture), main_before);
            fixture.assert_source_unchanged();
            assert_eq!(session.next_id, a + 1);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_reference_retired(&fixture, &session);
            assert_eq!(session.reference_cleanup_unverified_path(), Some(target.as_path()));
        }

        #[test]
        fn fac1b2b1_reference_return_to_disk_zero_write_preserves_saved_owner() {
            let (fixture, _state, mut session) = staged_session(&[("refs.bib", BIB_OLD)]);
            let (lib_root, library, preview) = library();
            let target = fixture.plan.cwd.join("refs.bib");
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let epoch = session.saved_source_epoch.clone();
            let original = fs::metadata(&target).unwrap();
            add_reference(&mut session, &library, &preview, &target);
            replace_active(&mut session, BIB_OLD);
            assert_eq!(session.local_reference_pending_path(), Some(target.as_path()));
            let outcome = session.save_with_event(false).unwrap();
            assert_eq!(outcome.written(), 0, "the actual checked reference writer made no canonical replacement");
            assert!(outcome.into_event().is_none());
            assert!(session.local_reference_pending_path().is_none() && !session.has_pending_local_reference());
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(fs::read_to_string(&target).unwrap(), BIB_OLD);
            let after = fs::metadata(&target).unwrap();
            assert_eq!((after.dev(), after.ino()), (original.dev(), original.ino()));
            assert_eq!(fs::read_to_string(lib_root.path().join("library.bib")).unwrap(), format!("{BIB_PICKED}\n"));
            assert!(Arc::ptr_eq(&epoch, &session.saved_source_epoch));
            assert_eq!(session.current_build, Some(a));
            assert!(!cancel.load(Ordering::Relaxed));
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
        }

        #[test]
        fn fac1b2b1_reference_precanonical_conflict_does_not_retire_known_saved_owner() {
            let (fixture, _state, mut session) = staged_session(&[("refs.bib", BIB_OLD)]);
            let (lib_root, library, preview) = library();
            let target = fixture.plan.cwd.join("refs.bib");
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let epoch = session.saved_source_epoch.clone();
            add_reference(&mut session, &library, &preview, &target);
            let external = "@misc{external, title = {External fixture change}}\n";
            fs::write(&target, external).unwrap();
            assert!(session.save_with_event(false).is_err());
            assert!(session.verified_save_event.is_none());
            assert_eq!(fs::read_to_string(&target).unwrap(), external);
            assert_eq!(fs::read_to_string(lib_root.path().join("library.bib")).unwrap(), format!("{BIB_PICKED}\n"));
            assert!(session.active_document().unwrap().dirty);
            assert_eq!(session.local_reference_pending_path(), Some(target.as_path()));
            assert!(Arc::ptr_eq(&epoch, &session.saved_source_epoch));
            assert_eq!(session.current_build, Some(a));
            assert!(!cancel.load(Ordering::Relaxed));
            // An external edit is not a verified saved-input proof. Stop
            // manually before polling, rather than claim this A is current.
            assert!(session.cancel_build());
            assert!(session.poll_build());
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            fixture.assert_previous_state(&session);
            assert!(!session.build_saved_superseded());
        }

        #[test]
        fn fac1b2b1_partial_history_restore_retires_completed_worker_without_main_pin_change() {
            let (fixture, _state, mut session) = staged_session(&[("a.tex", CHAPTER_OLD)]);
            let chapter = fixture.plan.cwd.join("a.tex");
            let snapshot = history_snapshot(&session);
            session.open_file(&chapter).unwrap();
            replace_active(&mut session, CHAPTER_LATER);
            session.save_active().unwrap();
            assert_eq!(fs::read_to_string(&chapter).unwrap(), CHAPTER_LATER);
            let main_before = main_inode(&fixture);
            let (a, _) = fixture.complete_before_poll(&mut session);
            let epoch = session.ai_diagnostic_epoch;
            session.history.as_mut().unwrap().fail_restore_at = Some(1);
            let result = session.restore_history(&snapshot).unwrap();
            assert_eq!(result["restored_paths"], json!(["a.tex"]));
            assert_eq!(result["restored"], 1);
            assert_eq!(result["total"], 2);
            assert_eq!(result["uncertain_paths"], json!([]));
            assert_eq!(result["affected"], true);
            assert!(result["partial_warning"].as_str().unwrap().contains("injected"));
            assert_eq!(result["recovery_refreshed"], true);
            assert!(result["recovery_warning"].is_null());
            assert_backup_text(&session, &result, "a.tex", CHAPTER_LATER);
            assert_eq!(fs::read_to_string(&chapter).unwrap(), CHAPTER_OLD);
            assert_eq!(session.active_document().unwrap().text, CHAPTER_OLD);
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(main_inode(&fixture), main_before);
            fixture.assert_source_unchanged();
            assert!(session.last_good_pdf().is_none() && session.synctex.is_none());
            assert_eq!(session.next_id, a + 1);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_history_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, epoch);
        }

        #[test]
        fn fac1b2b1_full_history_restore_does_not_reestablish_revoked_report_authority() {
            let (fixture, _state, mut session) = staged_session(&[("a.tex", CHAPTER_OLD)]);
            let chapter = fixture.plan.cwd.join("a.tex");
            let main = fixture.plan.cwd.join("main.tex");
            let snapshot = history_snapshot(&session);
            replace_active(&mut session, MAIN_LATER);
            session.save_active().unwrap();
            session.open_file(&chapter).unwrap();
            replace_active(&mut session, CHAPTER_LATER);
            session.save_active().unwrap();
            assert_eq!(fs::read_to_string(&main).unwrap(), MAIN_LATER);
            assert_eq!(fs::read_to_string(&chapter).unwrap(), CHAPTER_LATER);
            let main_before = main_inode(&fixture);
            let (a, _) = fixture.complete_before_poll(&mut session);
            let result = session.restore_history(&snapshot).unwrap();
            assert_eq!(result["restored_paths"], json!(["a.tex", "main.tex"]));
            assert_eq!(result["restored"], 2);
            assert_eq!(result["total"], 2);
            assert_eq!(result["uncertain_paths"], json!([]));
            assert_eq!(result["affected"], true);
            assert!(result["partial_warning"].is_null());
            assert_eq!(result["recovery_refreshed"], true);
            assert!(result["recovery_warning"].is_null());
            assert_backup_text(&session, &result, "main.tex", MAIN_LATER);
            assert_backup_text(&session, &result, "a.tex", CHAPTER_LATER);
            assert_eq!(fs::read_to_string(&chapter).unwrap(), CHAPTER_OLD);
            fixture.assert_source_unchanged();
            assert_ne!(main_inode(&fixture), main_before, "full checked restore replaced the main source handle");
            assert!(session.last_good_pdf().is_none() && session.synctex.is_none());
            assert!(session.documents().iter().all(|doc| !doc.dirty));
            assert_eq!(session.next_id, a + 1);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_history_retired(&fixture, &session);
        }

        #[test]
        fn fac1b2b1_history_fail_before_first_replacement_keeps_owner_and_backup_is_private() {
            let (fixture, _state, mut session) = staged_session(&[("a.tex", CHAPTER_OLD)]);
            let chapter = fixture.plan.cwd.join("a.tex");
            let snapshot = history_snapshot(&session);
            session.open_file(&chapter).unwrap();
            replace_active(&mut session, CHAPTER_LATER);
            session.save_active().unwrap();
            let main_before = main_inode(&fixture);
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let epoch = session.saved_source_epoch.clone();
            session.history.as_mut().unwrap().fail_restore_at = Some(0);
            let result = session.restore_history(&snapshot).unwrap();
            assert_eq!(result["restored"], 0);
            assert_eq!(result["uncertain_paths"], json!([]));
            assert_eq!(result["affected"], false);
            assert!(result["partial_warning"].as_str().unwrap().contains("injected"));
            assert_backup_text(&session, &result, "a.tex", CHAPTER_LATER);
            assert_eq!(fs::read_to_string(&chapter).unwrap(), CHAPTER_LATER);
            assert_eq!(main_inode(&fixture), main_before);
            fixture.assert_source_unchanged();
            assert!(Arc::ptr_eq(&epoch, &session.saved_source_epoch));
            assert_eq!(session.current_build, Some(a));
            assert!(!cancel.load(Ordering::Relaxed));
            fixture.assert_previous_state(&session);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
        }

        #[test]
        fn fac1b2b1_existing_private_history_label_replacement_does_not_supersede_source_owner() {
            let (fixture, _state, mut session) = staged_session(&[]);
            let snapshot = history_snapshot(&session);
            let labelled = session.execute("history.label", &json!({"id":snapshot,"label":"First private label"})).unwrap();
            assert_eq!(labelled["entries"][0]["label"], "First private label");
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let epoch = session.saved_source_epoch.clone();
            let labelled = session.execute("history.label", &json!({"id":snapshot,"label":"Later private label"})).unwrap();
            assert_eq!(labelled["entries"][0]["label"], "Later private label");
            assert!(Arc::ptr_eq(&epoch, &session.saved_source_epoch));
            assert_eq!(session.current_build, Some(a));
            assert!(!cancel.load(Ordering::Relaxed));
            fixture.assert_source_unchanged();
            fixture.assert_previous_state(&session);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
        }
    }

    // FAC1b2b2 named-source topology only. The fixture uses existing parent
    // directories; partial directory creation and direct closed bibliography
    // append are deliberately outside this baseline.
    mod fac1b2b2 {
        use super::*;
        use std::os::unix::fs::MetadataExt as _;

        const OTHER: &str = "Original secondary source\n";
        const CREATED: &str = "Created secondary source\n";
        const IMPORTED: &str = "Imported secondary source\n";

        fn setup() -> (Fixture, Session, (u64, u64)) {
            let (fixture, mut session) = Fixture::new();
            fs::write(fixture.plan.cwd.join("other.tex"), OTHER).unwrap_or_else(|error| panic!("secondary fixture: {error}"));
            session.refresh_project().unwrap_or_else(|error| panic!("index secondary fixture: {error}"));
            let main = main_identity(&fixture);
            (fixture, session, main)
        }

        fn main_identity(fixture: &Fixture) -> (u64, u64) {
            let meta = fs::metadata(fixture.plan.cwd.join("main.tex")).unwrap_or_else(|error| panic!("main fixture identity: {error}"));
            (meta.dev(), meta.ino())
        }

        fn assert_main(fixture: &Fixture, session: &Session, main: (u64, u64)) {
            fixture.assert_source_unchanged();
            assert_eq!(main_identity(fixture), main, "non-main operation must preserve the main pin");
            assert_eq!(session.project().unwrap_or_else(|| panic!("fixture project")).main(), fixture.plan.cwd.join("main.tex"));
        }

        fn indexed(session: &Session, path: &Path) -> bool {
            session.project().unwrap_or_else(|| panic!("fixture project")).files().iter().any(|file| file.path == path)
        }

        fn assert_retired(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.prior, "a later named-source operation must not publish the older private candidate");
            fixture.assert_previous_state(session);
            assert!(!session.build_publication_unverified());
            assert_eq!(session.status(), BuildStatus::Cancelled);
            assert!(session.build_saved_superseded());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
            assert!(session.verified_save_event.is_none());
            assert_eq!(session.build_progress(), None);
        }

        fn assert_candidate(fixture: &Fixture, session: &Session) {
            assert_eq!(fixture.artifact_bytes(), fixture.candidate);
            assert_eq!(session.status(), BuildStatus::Succeeded);
            assert_eq!(session.last_good_pdf(), Some(fixture.plan.pdf_path.as_path()));
            assert_eq!(session.log_text(), NEW_LOG);
            assert_eq!(session.sync_forward(&fixture.plan.cwd.join("main.tex"), 7).found().unwrap_or_else(|| panic!("candidate index")).page, 2);
            assert!(!session.build_publication_unverified() && !session.build_saved_superseded());
            assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        }

        fn receive_current(session: &mut Session, id: u64) {
            let job = session.job.as_mut().unwrap_or_else(|| panic!("actual fake worker started"));
            assert_eq!(job.id, id);
            let completed = job.rx.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|error| {
                job.cancel.store(true, Ordering::Relaxed);
                panic!("fixture worker did not complete: {error}");
            });
            assert_eq!(completed.report.id, id);
            assert!(Arc::ptr_eq(&completed.authority, &job.authority));
            let (tx, rx) = mpsc::channel();
            tx.send(completed).unwrap_or_else(|_| panic!("preserve actual fake completion"));
            job.rx = rx;
        }

        fn assert_before_poll(fixture: &Fixture, session: &Session, main: (u64, u64), latest: u64) {
            assert_main(fixture, session, main);
            assert_eq!(session.next_id, latest + 1, "topology action did not request a build");
            assert!(session.verified_save_event.is_none(), "topology action must not mint a Save event");
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            fixture.assert_previous_state(session);
        }

        #[test]
        fn fac1b2b2_create_nonmain_retires_completed_worker() {
            let (fixture, mut session, main) = setup();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            assert!(session.create_file("created.tex", CREATED).unwrap()["warning"].is_null());
            let created = fixture.plan.cwd.join("created.tex");
            assert_eq!(fs::read(&created).unwrap(), CREATED.as_bytes());
            assert!(indexed(&session, &created));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }

        #[test]
        fn fac1b2b2_import_nonmain_retires_completed_worker() {
            let (fixture, mut session, main) = setup();
            let external = tempfile::tempdir().unwrap();
            let input = external.path().join("input.tex");
            fs::write(&input, IMPORTED).unwrap();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            assert!(session.import_file(&input, Some("imported.tex")).unwrap()["warning"].is_null());
            let imported = fixture.plan.cwd.join("imported.tex");
            assert_eq!(fs::read(&imported).unwrap(), IMPORTED.as_bytes());
            assert_eq!(fs::read(&input).unwrap(), IMPORTED.as_bytes());
            assert!(indexed(&session, &imported));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }

        #[test]
        fn fac1b2b2_rename_nonmain_retires_completed_worker_and_preserves_dirty_buffer() {
            let (fixture, mut session, main) = setup();
            let old = fixture.plan.cwd.join("other.tex");
            let moved = fixture.plan.cwd.join("renamed.tex");
            session.open_file(&old).unwrap();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            let before = session.active_document().unwrap().text.clone();
            let dirty = "Unsaved secondary edit\n";
            assert_eq!(session.apply_transaction(vec![BufferEdit { path: old.clone(), before, after: dirty.into() }]).unwrap(), 1);
            assert!(session.rename_file("other.tex", "renamed.tex").unwrap()["warning"].is_null());
            assert!(!old.exists());
            assert_eq!(fs::read(&moved).unwrap(), OTHER.as_bytes());
            assert!(!indexed(&session, &old) && indexed(&session, &moved));
            let document = session.active_document().unwrap();
            assert!(document.path == moved && document.dirty && document.text == dirty && document.original == OTHER);
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }

        #[test]
        fn fac1b2b2_delete_nonmain_retires_completed_worker_and_closes_document() {
            let (fixture, mut session, main) = setup();
            let old = fixture.plan.cwd.join("other.tex");
            session.open_file(&old).unwrap();
            assert!(!session.active_document().unwrap().dirty);
            let (a, _) = fixture.complete_before_poll(&mut session);
            let diagnostic_epoch = session.ai_diagnostic_epoch;
            assert!(session.delete_file("other.tex").unwrap()["warning"].is_null());
            assert!(!old.exists() && !indexed(&session, &old));
            assert!(session.documents().iter().all(|document| document.path != old));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_retired(&fixture, &session);
            assert_eq!(session.ai_diagnostic_epoch, diagnostic_epoch);
        }

        #[test]
        fn fac1b2b2_queued_request_before_later_named_source_create_never_starts() {
            let (fixture, mut session, main) = setup();
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let b = session.start_build_with_plan(fixture.plan.clone()).unwrap();
            assert_ne!(a, b);
            assert!(cancel.load(Ordering::Relaxed));
            assert!(session.queued_build.as_ref().is_some_and(|(owner, _)| owner.id == b));
            assert!(session.create_file("created.tex", CREATED).unwrap()["warning"].is_null());
            assert_eq!(fs::read(fixture.plan.cwd.join("created.tex")).unwrap(), CREATED.as_bytes());
            assert_before_poll(&fixture, &session, main, b);
            assert!(session.poll_build());
            let spawned = session.job.as_ref().map(|job| job.id);
            // On the known-red baseline, drain a wrongly spawned worker
            // without permitting its private candidate to publish.
            if let Some(id) = spawned {
                assert!(session.cancel_build());
                receive_current(&mut session, id);
                assert!(session.poll_build());
            }
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert_eq!(spawned, None, "an already superseded queued request must never start");
            assert_retired(&fixture, &session);
        }

        #[test]
        fn fac1b2b2_fresh_request_after_mutation_can_publish_behind_old_worker() {
            let (fixture, mut session, main) = setup();
            let (a, _) = fixture.complete_before_poll(&mut session);
            let b = session.start_build_with_plan(fixture.plan.clone()).unwrap();
            assert_ne!(a, b);
            assert!(session.create_file("created.tex", CREATED).unwrap()["warning"].is_null());
            assert_eq!(fs::read(fixture.plan.cwd.join("created.tex")).unwrap(), CREATED.as_bytes());
            assert_before_poll(&fixture, &session, main, b);
            let c = session.start_build_with_plan(fixture.plan.clone()).unwrap();
            assert_ne!(b, c);
            assert_eq!(session.current_build, Some(c));
            assert!(session.poll_build());
            receive_current(&mut session, c);
            assert_eq!(fixture.artifact_bytes(), fixture.prior);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
        }

        #[test]
        fn fac1b2b2_blocked_preflight_preserves_current_owner() {
            let (fixture, mut session, main) = setup();
            let external = tempfile::tempdir().unwrap();
            let input = external.path().join("input.tex");
            fs::write(&input, IMPORTED).unwrap();
            let (a, cancel) = fixture.complete_before_poll(&mut session);
            let epoch = session.saved_source_epoch.clone();
            assert!(session.create_file("other.tex", CREATED).is_err());
            assert!(session.import_file(&input, Some("other.tex")).is_err());
            assert!(session.rename_file("other.tex", "main.tex").is_err());
            assert!(session.delete_file("main.tex").is_err());
            assert_eq!(fs::read(fixture.plan.cwd.join("other.tex")).unwrap(), OTHER.as_bytes());
            assert_eq!(fs::read(&input).unwrap(), IMPORTED.as_bytes());
            assert_eq!(session.current_build, Some(a));
            assert!(Arc::ptr_eq(&epoch, &session.saved_source_epoch));
            assert!(!cancel.load(Ordering::Relaxed));
            assert_before_poll(&fixture, &session, main, a);
            assert!(session.poll_build());
            assert_candidate(&fixture, &session);
        }
    }

    #[test]
    fn fac1b2a_runtime_epoch_reason_and_fresh_owner() {
        let (fixture, mut session) = Fixture::new();
        let (a, cancel) = fixture.complete_before_poll(&mut session);
        let epoch_before = session.saved_source_epoch.clone();
        let owner_before = session.job.as_ref().unwrap().authority.clone();
        session.execute("file.insert", &json!({"text":"% actual checked Save\n"})).unwrap();
        assert!(Arc::ptr_eq(&epoch_before, &session.saved_source_epoch));
        assert!(owner_before.matches_saved_source(&session));
        let outcome = session.save_with_event(false).unwrap();
        assert_eq!(outcome.written(), 1);
        let fresh_event = outcome.into_event().unwrap();
        assert!(!Arc::ptr_eq(&epoch_before, &session.saved_source_epoch));
        assert!(!owner_before.matches_saved_source(&session) && !owner_before.belongs(&session));
        assert!(cancel.load(Ordering::Relaxed));
        assert!(session.current_build.is_none() && session.queued_build.is_none());
        assert!(session.job.as_ref().is_some_and(|job| job.id == a));
        assert!(session.build_saved_superseded());
        assert_eq!(session.status(), BuildStatus::Cancelling);
        assert_eq!(session.consume_verified_save_event(&fresh_event), Some(VerifiedSaveOrigin::Explicit));
        assert_eq!(session.consume_verified_save_event(&fresh_event), None);
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Cancelled);
        assert!(session.build_saved_superseded());
        assert_eq!(fixture.artifact_bytes(), fixture.prior);
        fixture.assert_previous_state(&session);
        assert!(!session.build_publication_unverified());

        let (b, _) = fixture.complete_before_poll(&mut session);
        assert_ne!(a, b);
        assert!(!session.build_saved_superseded());
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Succeeded);
        assert_eq!(fixture.artifact_bytes(), fixture.candidate);

        fixture.complete_before_poll(&mut session);
        session.execute("file.insert", &json!({"text":"% later checked source\n"})).unwrap();
        assert_eq!(session.save_with_event(false).unwrap().written(), 1);
        assert!(session.build_saved_superseded());
        assert!(session.cancel_build(), "explicit Stop on the still draining worker has its own reason");
        assert!(!session.build_saved_superseded());
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Cancelled);
        assert_eq!(fixture.artifact_bytes(), fixture.candidate);
        assert_eq!(session.log_text(), NEW_LOG);

        fixture.complete_before_poll(&mut session);
        session.execute("file.insert", &json!({"text":"% Save before reopening\n"})).unwrap();
        assert_eq!(session.save_with_event(false).unwrap().written(), 1);
        assert!(session.build_saved_superseded());
        session.open_project(fixture.root.path()).unwrap();
        assert!(!session.build_saved_superseded());
        session.poll_build();
        assert_eq!(session.status(), BuildStatus::Idle);
        assert!(!session.has_build_worker());
        assert_eq!(fixture.artifact_bytes(), fixture.candidate);
    }

    #[test]
    fn fac1b2a_runtime_real_prior_publication_uncertainty_survives_known_save_stop() {
        let (fixture, mut session) = Fixture::new();
        fixture.complete_before_poll(&mut session);
        fs::write(&fixture.paths[0], b"external replacement of the prior PDF").unwrap();
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Failed);
        assert!(session.build_publication_unverified());
        assert!(session.synctex.is_none());
        let retained = fixture.artifact_bytes();
        let log = session.log_text().to_owned();
        let diagnostics = session.diagnostics().to_vec();
        fixture.complete_before_poll(&mut session);
        session.execute("file.insert", &json!({"text":"% actual Save while next fake worker is ready\n"})).unwrap();
        assert_eq!(session.save_with_event(false).unwrap().written(), 1);
        assert!(session.poll_build());
        assert_eq!(session.status(), BuildStatus::Cancelled);
        assert!(session.build_saved_superseded());
        // Supersession was not a new publication attempt or verification.
        // In particular it cannot clear an independently established taint.
        assert!(session.build_publication_unverified() && session.synctex.is_none());
        assert_eq!(fixture.artifact_bytes(), retained);
        assert_eq!(session.log_text(), log);
        assert_eq!(session.diagnostics(), diagnostics);
    }

    #[test]
    fn fac1b2a_runtime_defensive_saved_epoch_guard_retires_current_queued_owner_before_spawn() {
        let (fixture, mut session) = Fixture::new();
        let (_, cancel) = fixture.complete_before_poll(&mut session);
        let b = session.start_build_with_plan(fixture.plan.clone()).unwrap();
        let queued = session.queued_build.as_ref().unwrap().0.clone();
        assert_eq!(queued.id, b);
        assert!(queued.matches_saved_source(&session));
        // Unit-only defensive guard probe: emulate an epoch mismatch without
        // calling the ordinary write's immediate retirement. The actual Save
        // path is independently exercised by every corresponding baseline.
        session.saved_source_epoch = Arc::new(());
        assert!(!queued.matches_saved_source(&session));
        assert!(cancel.load(Ordering::Relaxed));
        assert!(session.poll_build());
        assert!(session.build_saved_superseded());
        assert_eq!(session.status(), BuildStatus::Cancelled);
        assert!(session.current_build.is_none() && session.queued_build.is_none() && !session.has_build_worker());
        assert_eq!(fixture.artifact_bytes(), fixture.prior);
        fixture.assert_previous_state(&session);
        assert!(!session.build_publication_unverified());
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
    session.job = Some(BuildJob { id, input_evidence: authority.input_sample.clone(), authority, rx, progress, cancel: cancel.clone() });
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
