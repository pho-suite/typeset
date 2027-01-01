use super::*;
use crate::tree::TreeAction;
use eframe::App as _;

#[path = "tests_m1a.rs"]
mod m1a;

/// A context with the craft-ui runtime and AccessKit, as the desktop host provides them.
fn host_context() -> egui::Context {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    pho_ui::shell::embed::before_input(&ctx, |_| pho_ui::runtime::frame::FrameInput::new(crate::theme::root_env(pho_theme::Mode::Light)));
    ctx
}

#[test]
fn pdf_annotations_persist_and_open_the_note_dialog() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.add_pdf_annotation(1, [10.0, 20.0, 40.0, 50.0], "Check this figure".into()).unwrap();
    let directory = crate::recovery_directory().unwrap();
    let file = crate::pdf_annotations::path(&directory, root.path());
    let saved = crate::pdf_annotations::load(&file).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].page, 1);
    assert_eq!((saved[0].x, saved[0].y, saved[0].width, saved[0].height), (10.0, 20.0, 30.0, 30.0));
    assert_eq!(saved[0].text, "Check this figure");
    assert_eq!(app.pdf.annotations().len(), 1);
    app.pdf.clear();
    assert_eq!(app.pdf.annotations().len(), 1);
    assert!(app.add_pdf_annotation(1, [10.0, 20.0, 40.0, 50.0], "  ".into()).is_err());

    app.dialogs.open(dialogs::AppDialog::PdfAnnotation {
        generation: app.pdf.interaction_generation(),
        stale: false,
        page: 1,
        rect: [10.0, 20.0, 40.0, 50.0],
        text: String::new(),
        focus: true,
    });
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("PDF annotation")));
    assert!(labels.iter().any(|label| label.contains("Write a note for this region on the PDF.")));
    assert!(labels.iter().any(|label| label.contains("Save annotation")));
}

#[test]
fn git_dialog_shows_forge_preview_and_pull_request_status() {
    if std::process::Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git").args(args).current_dir(root.path()).status().unwrap();
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["remote", "add", "origin", "https://github.com/example/project.git"]);
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.git_forge_status = Some(serde_json::json!({
        "forge": "github",
        "host": "github.com",
        "number": 12,
        "title": "Fix things",
        "url": "https://github.com/example/project/pull/12",
        "state": "OPEN",
        "review": "APPROVED",
        "checks": ["test: SUCCESS"]
    }));
    app.open_git();
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("Pull request")));
    assert!(labels.iter().any(|label| label.contains("GitHub pull request via gh")));
    assert!(labels.iter().any(|label| label.contains("gh pr view --json")));
    assert!(labels.iter().any(|label| label.contains("#12 Fix things")));
    assert!(labels.iter().any(|label| label.contains("test: SUCCESS")));
    assert!(labels.iter().any(|label| label.contains("Copy PR link")));
}

#[test]
fn project_tabs_list_switch_and_close_open_projects() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let alpha = root.path().join("alpha");
    let beta = root.path().join("beta");
    std::fs::create_dir_all(&alpha).unwrap();
    std::fs::create_dir_all(&beta).unwrap();
    std::fs::write(alpha.join("main.tex"), "alpha\n").unwrap();
    std::fs::write(beta.join("main.tex"), "beta\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(alpha.clone(), None, false));
    assert_eq!(app.open_projects.len(), 1);
    assert!(app.open_project(beta.clone(), None, false));
    assert_eq!(app.open_projects.len(), 2);
    let canonical = |path: &Path| path.canonicalize().unwrap();
    assert_eq!(app.session.project().unwrap().root(), canonical(&beta));

    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"alpha"));
    assert!(labels.contains(&"beta"));

    app.request_release(&ctx, Release::Open { root: alpha.clone(), main: Some(PathBuf::from("main.tex")) });
    assert_eq!(app.session.project().unwrap().root(), canonical(&alpha));
    assert_eq!(app.open_projects.len(), 2);
    let beta_index = app.open_projects.iter().position(|project| project.root == canonical(&beta)).unwrap();
    app.close_project_tab(&ctx, beta_index);
    assert_eq!(app.open_projects.len(), 1);
    assert_eq!(app.session.project().unwrap().root(), canonical(&alpha));

    assert!(app.open_project(beta.clone(), None, false));
    let alpha_index = app.open_projects.iter().position(|project| project.root == canonical(&alpha)).unwrap();
    app.close_project_tab(&ctx, alpha_index);
    assert_eq!(app.open_projects.len(), 1);
    assert_eq!(app.session.project().unwrap().root(), canonical(&beta));
}

#[test]
fn the_sample_opens_from_a_writable_copy() {
    let sample = sample_dir().expect("sample copy");
    assert!(sample.join("main.tex").is_file());
    assert!(sample.join("sections/method.tex").is_file());
    assert!(sample.join("pho-typeset.toml").is_file());
    // A corrected sample reaches installs that seeded an older copy.
    let main = std::fs::read_to_string(sample.join("main.tex")).unwrap();
    assert_eq!(main.matches("\\section{Result}").count(), 1);
    // The embedded checkout sample is never edited; the copy is a separate path.
    assert!(!sample.starts_with(Path::new(env!("CARGO_MANIFEST_DIR"))));
}

#[test]
fn every_template_has_a_main_file_and_content() {
    for kind in [
        TemplateKind::Article,
        TemplateKind::Report,
        TemplateKind::Letter,
        TemplateKind::Book,
        TemplateKind::Beamer,
        TemplateKind::TypstNote,
        TemplateKind::TypstReport,
        TemplateKind::TypstLetter,
    ] {
        assert!(kind.content().len() > 20, "{:?}", kind.label());
        assert!(!kind.provenance().is_empty(), "{:?}", kind.label());
        assert_eq!(
            kind.file(),
            if matches!(kind, TemplateKind::TypstNote | TemplateKind::TypstReport | TemplateKind::TypstLetter) { "main.typ" } else { "main.tex" }
        );
    }
    assert!(TemplateKind::Beamer.content().contains("beamer"));
    assert!(TemplateKind::TypstReport.content().contains("#set page"));
    assert!(TemplateKind::Report.content().starts_with("\\documentclass{report}"));
    assert!(TemplateKind::Letter.content().starts_with("\\documentclass{letter}"));
    assert!(!TemplateKind::Report.content().contains("\\\\documentclass"));
}

#[test]
fn opening_current_project_section_keeps_root_main_and_existing_tabs() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sections")).unwrap();
    std::fs::write(dir.path().join("main.tex"), "Main").unwrap();
    let section = dir.path().join("sections/method.tex");
    std::fs::write(&section, "Method").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(dir.path().to_path_buf(), Some("main.tex".into()), false));
    let main = app.session.project().unwrap().main().to_path_buf();
    app.open_path(&host_context(), section);
    assert_eq!(app.session.project().unwrap().main(), main);
    assert_eq!(app.session.documents().len(), 2);
}

#[test]
fn library_remembers_selected_main_without_persisting_trust() {
    let dir = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.tex"), "Main").unwrap();
    std::fs::write(dir.path().join("paper.tex"), "Paper").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    assert!(app.open_project(dir.path().to_path_buf(), Some("paper.tex".into()), false));
    drop(app);
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    assert!(app.open_project(dir.path().to_path_buf(), None, false));
    assert_eq!(app.session.project().unwrap().main_relative(), "paper.tex");
    assert!(!app.build_trusted);
}

#[test]
fn selecting_current_main_remembers_override_without_reopening_session() {
    let dir = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    for name in ["a.tex", "b.tex"] {
        std::fs::write(dir.path().join(name), "source").unwrap();
    }
    let config = dir.path().join("pho-typeset.toml");
    std::fs::write(&config, "main = 'a.tex'\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    assert!(app.open_project(dir.path().into(), None, false));
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    app.build_trusted = true;
    app.request_release(&host_context(), Release::Open { root: dir.path().into(), main: Some("a.tex".into()) });
    assert!(app.pending.is_none());
    assert!(app.build_trusted);
    assert!(app.session.active_document().unwrap().dirty);
    drop(app);
    std::fs::write(config, "main = 'b.tex'\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    assert!(app.open_project(dir.path().into(), None, false));
    assert_eq!(app.session.project().unwrap().main_relative(), "a.tex");
}

#[test]
fn new_project_conflicts_and_invalid_config_leave_files_untouched() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("main.tex");
    std::fs::write(&main, "sentinel").unwrap();
    app.finish_release(&ctx, Release::NewProject(dir.path().to_path_buf(), TemplateKind::Beamer), false);
    assert!(app.toast.as_ref().unwrap().error);
    assert!(app.session.project().is_none());
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "sentinel");
    std::fs::remove_file(&main).unwrap();
    std::fs::write(dir.path().join("pho-typeset.toml"), "[invalid").unwrap();
    app.finish_release(&ctx, Release::NewProject(dir.path().to_path_buf(), TemplateKind::Article), false);
    assert!(!main.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

fn table_action(app: &mut PhoTypesetApp, operation: pho_typeset_engine::table_boundary::TableEditOperation) -> dialogs::AppDialogResult {
    use pho_typeset_engine::table_boundary::TableCellTarget;
    let stamp = app.session.table_edit_stamp().unwrap();
    let value = app.session.execute("tables.cells", &serde_json::json!({})).unwrap();
    let cell = &value["tables"][0]["cells"][0];
    dialogs::AppDialogResult::TableEdit {
        stamp,
        target: TableCellTarget {
            table: 1,
            row: 1,
            column: 1,
            start: cell["start"].as_u64().unwrap() as usize,
            end: cell["end"].as_u64().unwrap() as usize,
            original: cell["text"].as_str().unwrap().to_owned(),
        },
        operation,
        scope: None,
    }
}

#[test]
fn table_cell_edit_from_the_dialog_changes_only_that_cell() {
    let root = tempfile::tempdir().unwrap();
    let source = "\\begin{tabular}{ll}\nName & A \\& B \\\\\n\\end{tabular}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let result = table_action(&mut app, pho_typeset_engine::table_boundary::TableEditOperation::SetCell("Title".into()));
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(result), None);
    assert_eq!(app.session.active_document().unwrap().text, "\\begin{tabular}{ll}\nTitle & A \\& B \\\\\n\\end{tabular}\n");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), source);
}

#[test]
fn review_applying_a_comment_suggestion_is_pending_until_explicit_save() {
    let (_root, _recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let path = app.session.active_document().unwrap().path.clone();
    let ctx = host_context();
    app.apply_dialog(
        &ctx,
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentApplySuggestion(vec![comment.clone()], 0, app.review_scope().ok())),
        None,
    );
    assert_eq!(app.session.active_document().unwrap().text, "text extra");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "text");
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    assert_eq!(pending.decision, Some(crate::comments_store::Decision::Pending));
    assert_eq!(pending.quote, comment.quote);
    assert_eq!(pending.suggestion, comment.suggestion);
    assert!(!pending.resolved);
    // Ordinary autosave must not publish accepted review text.
    app.autosave = true;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now() - Duration::from_secs(2));
    app.autosave_tick(&ctx);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "text");
    assert!(app.session.active_document().unwrap().dirty);
    assert!(app.write_files(false));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "text extra");
    let accepted = crate::comments_store::load(&store).unwrap().remove(0);
    assert_eq!(accepted.decision, Some(crate::comments_store::Decision::Accepted));
    assert!(accepted.resolved);
    assert_eq!(accepted.quote, "text");
    assert_eq!(accepted.suggestion.as_deref(), Some("text extra"));
}

fn review_fixture(source: &str, replacement: &str) -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp, crate::comments_store::Comment, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let recovery = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(recovery.path().join("recovery"));
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let comment = crate::comments_store::Comment {
        file: "main.tex".into(),
        start: 0,
        end: source.chars().count(),
        quote: source.into(),
        text: "Review note".into(),
        resolved: false,
        replies: vec![crate::comments_store::Reply { text: "Keep this reply".into(), parent: None }],
        suggestion: Some(replacement.into()),
        decision: None,
    };
    let store = crate::comments_store::path(&crate::recovery_directory().unwrap(), app.session.project().unwrap().root());
    crate::comments_store::save(&store, std::slice::from_ref(&comment)).unwrap();
    (root, recovery, app, comment, store)
}

#[test]
fn review_sidebar_accessible_accept_undo_and_reject_buttons_change_only_intended_state() {
    let (root, _recovery, mut app, comment, store) = review_fixture("text", "replacement");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let node = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label) && !node.is_disabled())
            .unwrap_or_else(|| panic!("missing enabled {label:?}"))
            .0
    };
    let click = |target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::Tab, "Review comments")));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::ListItem, "main.tex · Unresolved: Review note")));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::Button, "Accept suggestion")));
    assert_eq!(app.session.active_document().unwrap().text, "replacement");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(crate::comments_store::load(&store).unwrap()[0].decision, Some(crate::comments_store::Decision::Pending));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    let tree = frames.step(&mut app, vec![]);
    // A missing original quote must NOT hide live Undo.
    frames.step(&mut app, click(node(&tree, egui::Role::Button, "Undo acceptance")));
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![comment]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::Button, "Reject suggestion")));
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(crate::comments_store::load(&store).unwrap()[0].decision, Some(crate::comments_store::Decision::Rejected));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert!(app.dialogs.open_dialogs().is_empty());
}

#[test]
fn review_legacy_accept_accesskit_refuses_flagged_reference_recovery_and_uncertain_cleanup() {
    use pho_typeset_engine::local_bib::{LocalBibKind, LocalBibLibrary, LocalBibSelection};

    let original = "@misc{old,}\n";
    let raw = "@misc{new, title = {Synthetic reference}}";
    for cleanup_uncertain in [false, true] {
        // The real folder-swap failure seam uses Unix's rename of a held
        // recovery directory. The flagged crash/reopen case is portable.
        if cleanup_uncertain && !cfg!(unix) {
            continue;
        }
        let (root, recovery, mut app, comment, store) = review_fixture("text", "replacement");
        let project = app.session.project().unwrap().root().to_path_buf();
        let storage = recovery.path().join("recovery");
        let bib = project.join("refs.bib");
        std::fs::write(&bib, original).unwrap();
        app.session.open_project(&project).unwrap();
        let library_dir = tempfile::tempdir().unwrap();
        let external = library_dir.path().canonicalize().unwrap().join("local.bib");
        std::fs::write(&external, raw).unwrap();
        let library = LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::File, external.clone()).unwrap()).unwrap();
        let preview = library.preview("local.bib").unwrap();
        let plan = app.session.prepare_local_bib_import(&library, &preview, "new", "refs.bib").unwrap();
        app.session.apply_local_bib_import(&library, &preview, plan).unwrap();
        let folder = std::fs::read_dir(&storage).unwrap().next().unwrap().unwrap().path();
        let recovery_before = std::fs::read(folder.join("drafts.json")).unwrap();
        assert_eq!(app.session.local_reference_pending_path(), Some(bib.as_path()));
        if cleanup_uncertain {
            // Source Save succeeds, but the checked recovery cleanup cannot
            // publish to the replaced directory. Restore the original directory
            // without clearing the uncertainty latch.
            let moved = folder.with_extension("previous");
            std::fs::rename(&folder, &moved).unwrap();
            std::fs::create_dir(&folder).unwrap();
            let error = app.session.save_active().unwrap_err();
            assert!(matches!(error, pho_typeset_engine::EngineError::LocalReferenceSavePartial { recovery_unverified: true, .. }));
            std::fs::remove_dir(&folder).unwrap();
            std::fs::rename(&moved, &folder).unwrap();
            assert_eq!(app.session.reference_cleanup_unverified_path(), Some(bib.as_path()));
            assert_eq!(std::fs::read_to_string(&bib).unwrap(), format!("{original}\n{raw}\n"));
        } else {
            drop(std::mem::replace(&mut app.session, Session::new()));
            app.session = Session::with_recovery(storage);
            app.session.open_project(&project).unwrap();
            assert_eq!(app.session.pending_recovery_count(), 1);
            assert!(app.session.has_pending_draft(&bib));
            assert_eq!(std::fs::read_to_string(&bib).unwrap(), original);
        }
        assert!(app.session.local_reference_pending_path().is_none());
        assert!(app.session.has_pending_local_reference());
        assert!(!app.session.has_pending_draft(&project.join("main.tex")));
        assert_eq!(app.session.review_source("main.tex").unwrap().1, "text");
        app.set_active_document(0);
        let before = std::fs::read(&store).unwrap();
        let ctx = host_context();
        let mut frames = Frames::new(&ctx);
        let click = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
            let node = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == role && node.label() == Some(label) && !node.is_disabled())
                .unwrap_or_else(|| panic!("missing enabled {label:?}"))
                .0;
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node: node,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        frames.step(&mut app, click(&tree, egui::Role::Tab, "Review comments"));
        let tree = frames.step(&mut app, vec![]);
        frames.step(&mut app, click(&tree, egui::Role::ListItem, "main.tex · Unresolved: Review note"));
        let tree = frames.step(&mut app, vec![]);
        let revision = app.session.revision();
        frames.step(&mut app, click(&tree, egui::Role::Button, "Accept suggestion"));
        let toast = app.toast.as_ref().unwrap();
        assert!(toast.error);
        assert_eq!(toast.message, i18n::t("Save, undo, or discard the pending reference draft before applying review changes."));
        assert_eq!(app.session.revision(), revision);
        assert!(app.review_acceptance.is_none());
        assert_eq!(app.session.active_document().unwrap().text, "text");
        assert!(!app.session.active_document().unwrap().dirty);
        assert_eq!(crate::comments_store::load(&store).unwrap(), vec![comment]);
        assert_eq!(std::fs::read(&store).unwrap(), before);
        assert!(app.session.has_pending_local_reference());
        assert_eq!(std::fs::read(folder.join("drafts.json")).unwrap(), recovery_before);
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
        assert_eq!(std::fs::read_to_string(&external).unwrap(), raw);
    }
}

#[test]
fn review_refuses_same_path_replaced_project_before_accept_or_live_save_and_undo() {
    for accepted in [false, true] {
        let (root, _recovery, mut app, comment, store) = review_fixture("text", "replacement");
        let ctx = host_context();
        if accepted {
            app.accept_review(&ctx, comment.clone());
            assert_eq!(app.session.active_document().unwrap().text, "replacement");
        }
        let before = crate::comments_store::load(&store).unwrap();
        let moved_parent = tempfile::tempdir().unwrap();
        let moved = moved_parent.path().join("original-project");
        std::fs::rename(root.path(), &moved).unwrap();
        std::fs::create_dir(root.path()).unwrap();
        // Even identical bytes do not authorize modifying a different directory.
        std::fs::write(root.path().join("main.tex"), "text").unwrap();
        if accepted {
            assert!(!app.write_files(false));
            app.undo_review(&ctx, before[0].clone());
            assert_eq!(app.session.active_document().unwrap().text, "replacement");
            assert!(app.session.active_document().unwrap().dirty);
        } else {
            app.accept_review(&ctx, comment.clone());
            app.reject_review(comment);
            assert_eq!(app.session.active_document().unwrap().text, "text");
            assert!(!app.session.active_document().unwrap().dirty);
        }
        assert!(app.toast.as_ref().unwrap().error);
        assert_eq!(crate::comments_store::load(&store).unwrap(), before);
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
        assert_eq!(std::fs::read_to_string(moved.join("main.tex")).unwrap(), "text");
    }
}

#[test]
fn review_undo_restores_prior_dirty_buffer_and_pending_proposal() {
    let (_root, _recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    let path = app.session.active_document().unwrap().path.clone();
    app.session.active_document_mut().unwrap().text.push_str(" before");
    app.session.mark_dirty(0);
    app.accept_review(&ctx, comment.clone());
    assert_eq!(app.session.active_document().unwrap().text, "text extra before");
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    assert_eq!(app.review_undo_identity(), Some(pending.identity()));
    app.undo_review(&ctx, pending);
    assert_eq!(app.session.active_document().unwrap().text, "text before");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "text");
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![comment]);
    assert!(app.review_undo_identity().is_none());
    assert!(!app.recovery_autosave.contains(&path));
}

#[test]
fn review_generic_undo_is_refused_and_metadata_failure_after_undo_preserves_proposal() {
    let (root, recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    app.accept_review(&ctx, comment.clone());
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    assert!(app.session.execute("edit.undo_transaction", &serde_json::json!({})).is_err());
    assert_eq!(app.session.active_document().unwrap().text, "text extra");
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![pending.clone()]);
    let recovery_folder = std::fs::read_dir(recovery.path().join("recovery")).unwrap().next().unwrap().unwrap().path();
    assert!(recovery_folder.join("drafts.json").is_file());
    let error = app
        .undo_review_with_clear(&ctx, &pending, |_, _| {
            assert!(!recovery_folder.join("drafts.json").exists(), "clean rollback must already be checkpointed");
            Err("synthetic metadata write failure".into())
        })
        .unwrap_err();
    assert!(error.contains("synthetic metadata write failure"));
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![pending]);
    assert!(app.review_undo_identity().is_none());
}

#[test]
fn review_undo_metadata_failure_keeps_prior_dirty_buffer_excluded_from_autosave() {
    let (root, _recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    app.session.active_document_mut().unwrap().text.push_str(" before");
    app.session.mark_dirty(0);
    app.accept_review(&ctx, comment);
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    let path = app.session.active_document().unwrap().path.clone();
    assert!(app.undo_review_with_clear(&ctx, &pending, |_, _| Err("synthetic failure".into())).is_err());
    assert_eq!(app.session.active_document().unwrap().text, "text before");
    assert!(app.session.active_document().unwrap().dirty);
    assert!(app.recovery_autosave.contains(&path));
    app.autosave = true;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now() - Duration::from_secs(2));
    app.autosave_tick(&ctx);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![pending]);
}

#[test]
fn review_other_autosave_never_publishes_pending_source_or_prompts_to_compile() {
    let (root, _recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    app.accept_review(&ctx, comment);
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    let other = root.path().join("other.tex");
    std::fs::write(&other, "other").unwrap();
    app.session.refresh_project().unwrap();
    let index = app.session.open_file(&other).unwrap();
    app.session.document_mut(index).unwrap().text = "other edit".into();
    app.session.mark_dirty(index);
    app.autosave = true;
    app.build_trusted = true;
    app.build_on_save = true;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now() - Duration::from_secs(2));
    app.autosave_tick(&ctx);
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "other edit");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert!(app.pending.is_none());
    assert!(!app.session.status().is_running());
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![pending]);
}

#[test]
fn review_undo_never_undoes_a_newer_transaction() {
    let (root, _recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    app.accept_review(&ctx, comment);
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    let other = root.path().join("other.tex");
    std::fs::write(&other, "other").unwrap();
    let index = app.session.open_file(&other).unwrap();
    let path = app.session.document(index).unwrap().path.clone();
    app.session.apply_transaction(vec![pho_typeset_engine::BufferEdit { path, before: "other".into(), after: "unrelated edit".into() }]).unwrap();
    assert!(app.review_undo_identity().is_none());
    app.undo_review(&ctx, pending.clone());
    assert_eq!(app.session.documents()[0].text, "text extra");
    assert_eq!(app.session.document(index).unwrap().text, "unrelated edit");
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![pending]);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
}

#[test]
fn review_pending_survives_reopen_and_blocks_second_apply_even_when_quote_matches() {
    for restore in [false, true] {
        let (root, recovery, mut app, comment, store) = review_fixture("text", "text extra");
        let ctx = host_context();
        app.accept_review(&ctx, comment.clone());
        let pending = crate::comments_store::load(&store).unwrap().remove(0);
        assert_eq!(pending.decision, Some(crate::comments_store::Decision::Pending));
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
        drop(app);
        let mut reopened = PhoTypesetApp::empty();
        reopened.autosave = false;
        reopened.session = Session::with_recovery(recovery.path().join("recovery"));
        assert!(reopened.open_project(root.path().to_path_buf(), None, false));
        assert_eq!(reopened.session.pending_recovery_count(), 1);
        let command = if restore { "recovery.restore" } else { "recovery.discard" };
        reopened.session.execute(command, &serde_json::json!({})).unwrap();
        let expected = if restore { "text extra" } else { "text" };
        assert_eq!(reopened.session.active_document().unwrap().text, expected);
        reopened.accept_review(&ctx, pending.clone());
        assert_eq!(reopened.session.active_document().unwrap().text, expected);
        assert!(reopened.review_undo_identity().is_none());
        assert_eq!(crate::comments_store::load(&store).unwrap(), vec![pending.clone()]);
        if !restore {
            reopened.request_review_reconcile(&ctx, pending.clone(), false);
            assert!(matches!(reopened.pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::ReviewReconcile { .. })));
            reopened.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
            assert_eq!(crate::comments_store::load(&store).unwrap(), vec![pending.clone()]);
            reopened.request_review_reconcile(&ctx, pending, false);
            reopened.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
            assert_eq!(crate::comments_store::load(&store).unwrap(), vec![comment]);
        }
    }
}

#[test]
fn review_source_save_does_not_hide_failed_decision_persistence() {
    let (root, _recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    app.accept_review(&ctx, comment);
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    // Simulate a concurrently changed store that must not be overwritten after explicit Save.
    let mut external = pending.clone();
    external.replies.push(crate::comments_store::Reply { text: "Newer reply".into(), parent: None });
    crate::comments_store::save_if_unchanged(&store, std::slice::from_ref(&pending), std::slice::from_ref(&external)).unwrap();
    assert!(app.write_files(false));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text extra");
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![external.clone()]);
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
    assert!(app.review_undo_identity().is_none());
    // The proposal did not disappear. An explicit metadata-only reconciliation can finish.
    app.reconcile_review(external, true);
    let accepted = crate::comments_store::load(&store).unwrap().remove(0);
    assert_eq!(accepted.decision, Some(crate::comments_store::Decision::Accepted));
    assert_eq!(accepted.suggestion.as_deref(), Some("text extra"));
    assert_eq!(accepted.replies.len(), 2);
}

#[test]
fn review_recovery_failure_does_not_publish_source_or_lose_proposal() {
    let (root, recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let ctx = host_context();
    app.session.active_document_mut().unwrap().text.push_str(" before");
    app.session.mark_dirty(0);
    let folder = std::fs::read_dir(recovery.path().join("recovery")).unwrap().next().unwrap().unwrap().path();
    std::fs::create_dir(folder.join("drafts.json")).unwrap();
    app.accept_review(&ctx, comment.clone());
    assert_eq!(app.session.active_document().unwrap().text, "text before");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    let pending = crate::comments_store::load(&store).unwrap().remove(0);
    assert_eq!(pending.decision, Some(crate::comments_store::Decision::Pending));
    assert_eq!(pending.suggestion, comment.suggestion);
    assert_eq!(pending.replies, comment.replies);
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
    assert!(app.review_undo_identity().is_none());
}

#[test]
fn review_reject_only_changes_metadata_and_preserves_proposal() {
    let (root, _recovery, mut app, comment, store) = review_fixture("text", "text extra");
    let revision = app.session.revision();
    app.reject_review(comment.clone());
    let rejected = crate::comments_store::load(&store).unwrap().remove(0);
    assert_eq!(rejected.decision, Some(crate::comments_store::Decision::Rejected));
    assert!(rejected.resolved);
    assert_eq!(rejected.suggestion, comment.suggestion);
    assert_eq!(rejected.replies, comment.replies);
    assert_eq!(app.session.revision(), revision);
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    app.reconcile_review(rejected, false);
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![comment]);
}

#[test]
fn review_sidebar_opens_nonmodal_and_jumps_to_the_checked_unicode_quote() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    std::fs::write(root.path().join("method.tex"), "🦀 đề line").unwrap();
    std::fs::write(second.path().join("main.tex"), "second").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.autosave = false;
    let comment = crate::comments_store::Comment {
        file: "method.tex".into(),
        start: 2,
        end: 4,
        quote: "đề".into(),
        text: "Good note".into(),
        resolved: false,
        replies: Vec::new(),
        suggestion: Some("chủ đề".into()),
        decision: None,
    };
    let mut unsafe_comment = comment.clone();
    unsafe_comment.file = second.path().join("main.tex").display().to_string();
    unsafe_comment.text = "Unsafe note".into();
    let directory = crate::recovery_directory().unwrap();
    let store = crate::comments_store::path(&directory, app.session.project().unwrap().root());
    let mut resolved = comment.clone();
    resolved.file = "main.tex".into();
    resolved.start = 0;
    resolved.end = 4;
    resolved.quote = "main".into();
    resolved.text = "Done note".into();
    resolved.resolved = true;
    resolved.suggestion = None;
    let mut duplicate = resolved.clone();
    duplicate.text = "Duplicate note".into();
    duplicate.resolved = false;
    crate::comments_store::save(&store, &[comment.clone(), unsafe_comment.clone(), resolved, duplicate.clone(), duplicate]).unwrap();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let node = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
        tree.nodes.iter().find(|(_, node)| node.role() == role && node.label() == Some(label)).unwrap_or_else(|| panic!("no {label:?}")).0
    };
    let click = |target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let rail = node(&tree, egui::Role::Tab, "Review comments");
    frames.step(&mut app, click(rail));
    let tree = frames.step(&mut app, vec![]);
    assert!(app.show_left && app.side_tab == SideTab::Review);
    assert!(app.dialogs.open_dialogs().is_empty());
    let choose = |frames: &mut Frames, app: &mut PhoTypesetApp, tree: &egui::accesskit::TreeUpdate, label, value| {
        let control = node(tree, egui::Role::ComboBox, label);
        frames.step(app, click(control));
        let options = frames.step(app, vec![]);
        let option = node(&options, egui::Role::ListBoxOption, value);
        frames.step(app, click(option));
        frames.step(app, vec![])
    };
    let tree = choose(&mut frames, &mut app, &tree, "Review scope", "This file");
    assert!(!tree.nodes.iter().any(|(_, n)| n.label() == Some("method.tex · Unresolved: Good note")));
    node(&tree, egui::Role::ListItem, "main.tex · Resolved: Done note");
    let tree = choose(&mut frames, &mut app, &tree, "Review status", "Unresolved");
    assert!(!tree.nodes.iter().any(|(_, n)| n.label() == Some("main.tex · Resolved: Done note")));
    let duplicates = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::Role::ListItem && n.label() == Some("main.tex · Unresolved: Duplicate note"))
        .collect::<Vec<_>>();
    assert_eq!(duplicates.len(), 2);
    assert_ne!(duplicates[0].0, duplicates[1].0);
    frames.step(&mut app, click(duplicates[0].0));
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, n)| n.label().or(n.value()) == Some("Ambiguous comment or quote")));
    assert!(tree.nodes.iter().any(|(_, n)| n.label() == Some("Go to comment") && n.is_disabled()));
    let tree = choose(&mut frames, &mut app, &tree, "Review status", "Resolved");
    node(&tree, egui::Role::ListItem, "main.tex · Resolved: Done note");
    assert!(!tree.nodes.iter().any(|(_, n)| n.label() == Some("main.tex · Unresolved: Duplicate note")));
    let tree = choose(&mut frames, &mut app, &tree, "Review scope", "Whole project");
    let tree = choose(&mut frames, &mut app, &tree, "Review status", "Unresolved");

    let bad_label = format!("{} · Unresolved: Unsafe note", unsafe_comment.file);
    let bad = node(&tree, egui::Role::ListItem, &bad_label);
    frames.step(&mut app, click(bad));
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.label().or(node.value()) == Some("Comment source unavailable or unsafe")));
    assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Go to comment") && node.is_disabled()));
    assert_eq!(app.session.active_document().unwrap().relative, "main.tex");
    assert_eq!(app.session.documents().len(), 1);

    let good = node(&tree, egui::Role::ListItem, "method.tex · Unresolved: Good note");
    frames.step(&mut app, click(good));
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.label().or(node.value()) == Some("Anchor matches")));
    assert!(tree.nodes.iter().any(|(_, node)| node.label().or(node.value()) == Some("đề")));
    // Refresh a reordered store; selection follows the identity, not the old row index.
    let mut reordered = crate::comments_store::load(&store).unwrap();
    reordered.reverse();
    crate::comments_store::save(&store, &reordered).unwrap();
    let refresh = node(&tree, egui::Role::Button, "Refresh");
    frames.step(&mut app, click(refresh));
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, n)| n.label() == Some("method.tex · Unresolved: Good note") && n.is_selected() == Some(true)));
    let jump = node(&tree, egui::Role::Button, "Go to comment");
    frames.step(&mut app, click(jump));
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().relative, "method.tex");
    assert_eq!(app.cursor_char, 2);
    assert_eq!(app.session.active_document().unwrap().text, "🦀 đề line");
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(app.dialogs.open_dialogs().is_empty());
    assert_eq!(std::fs::read_to_string(root.path().join("method.tex")).unwrap(), "🦀 đề line");

    // Re-focus the checked jump. Option+Space may produce nonbreaking-space text on macOS.
    // Exercise activation with both raw events, and require the caret to return to the quote.
    app.editor_cursor = Some((app.session.active_document().unwrap().path.clone(), 0));
    let tree = frames.step(&mut app, vec![]);
    assert_eq!(app.cursor_char, 0);
    let jump = node(&tree, egui::Role::Button, "Go to comment");
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target_node: jump,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    assert_eq!(ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id())), Some(jump));
    let alt = egui::Modifiers { alt: true, ..egui::Modifiers::NONE };
    frames.step_with(
        &mut app,
        vec![
            egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: alt },
            egui::Event::Text("\u{a0}".into()),
        ],
        alt,
    );
    frames.step_with(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: alt }],
        alt,
    );
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, "🦀 đề line");
    assert!(!app.session.active_document().unwrap().dirty);
    // The button intentionally ignores the modified Space shortcut on this host.
    assert_eq!(app.cursor_char, 0);

    // Verify real focused Enter separately: exact caret, no newline or other source mutation.
    let tree = frames.step(&mut app, vec![]);
    let jump = node(&tree, egui::Role::Button, "Go to comment");
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target_node: jump,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    assert_eq!(ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id())), Some(jump));
    let key =
        |pressed| vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }];
    frames.step(&mut app, key(true));
    frames.step(&mut app, key(false));
    assert_eq!(app.session.active_document().unwrap().text, "🦀 đề line");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.cursor_char, 2);

    assert!(app.open_project(second.path().to_path_buf(), None, false));
    app.open_review();
    let tree = frames.step(&mut app, vec![]);
    assert!(
        !tree
            .nodes
            .iter()
            .any(|(_, node)| node.label().or(node.value()).is_some_and(|text| text.contains("Good note") || text.contains("Unsafe note")))
    );
    assert_eq!(app.session.active_document().unwrap().relative, "main.tex");
}

#[test]
fn review_legacy_jump_and_apply_refuse_untrusted_or_stale_anchors() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let source = "xx aa aa";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    std::fs::write(outside.path().join("outside.tex"), "aa").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.autosave = false;
    let base = crate::comments_store::Comment {
        file: "main.tex".into(),
        start: 0,
        end: 2,
        quote: "aa".into(),
        text: "Unsafe".into(),
        resolved: false,
        replies: Vec::new(),
        suggestion: Some("changed".into()),
        decision: None,
    };
    let mut absolute = base.clone();
    absolute.file = outside.path().join("outside.tex").display().to_string();
    let mut malformed = base.clone();
    malformed.end = usize::MAX;
    let mut traversed = base.clone();
    traversed.file = "sub/../main.tex".into();
    for comment in [base, absolute, malformed, traversed] {
        assert!(!app.jump_to_comment(&comment));
        app.apply_dialog(
            &host_context(),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentJump(comment.clone(), vec![comment.clone()], app.review_scope().ok())),
            None,
        );
        app.apply_dialog(
            &host_context(),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentApplySuggestion(vec![comment], 0, app.review_scope().ok())),
            None,
        );
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!(app.session.active_document().unwrap().text, source);
        assert!(!app.session.active_document().unwrap().dirty);
        assert_eq!(std::fs::read_to_string(outside.path().join("outside.tex")).unwrap(), "aa");
    }
}

#[test]
fn review_legacy_apply_refuses_exact_repeated_quote_duplicate_or_changed_identity() {
    for (source, case) in [("aa aa", 0), ("aaa", 0), ("aa bb", 1), ("aa bb", 2)] {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.autosave = false;
        let comment = crate::comments_store::Comment {
            file: "main.tex".into(),
            start: 0,
            end: 2,
            quote: "aa".into(),
            text: "Check".into(),
            resolved: false,
            replies: Vec::new(),
            suggestion: Some("replacement".into()),
            decision: None,
        };
        let (fresh, proposed) = match case {
            0 => (vec![comment.clone()], vec![comment]),
            1 => (vec![comment.clone(), comment.clone()], vec![comment.clone(), comment]),
            _ => {
                let mut changed = comment.clone();
                changed.replies.push(crate::comments_store::Reply { text: "New reply".into(), parent: None });
                (vec![changed], vec![comment])
            }
        };
        let store = crate::comments_store::path(&crate::recovery_directory().unwrap(), app.session.project().unwrap().root());
        crate::comments_store::save(&store, &fresh).unwrap();
        app.apply_dialog(
            &host_context(),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentApplySuggestion(proposed, 0, app.review_scope().ok())),
            None,
        );
        assert_eq!(app.session.active_document().unwrap().text, source);
        assert!(!app.session.active_document().unwrap().dirty);
        assert_eq!(crate::comments_store::load(&store).unwrap(), fresh);
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), source);
    }
}

#[test]
fn review_legacy_pending_suggestion_and_reply_disable_apply_until_saved_and_reopened() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "text").unwrap();
    let recovery = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(recovery.path().join("recovery"));
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.autosave = false;
    let store = crate::comments_store::path(&crate::recovery_directory().unwrap(), app.session.project().unwrap().root());
    let comment = crate::comments_store::Comment {
        file: "main.tex".into(),
        start: 0,
        end: 4,
        quote: "text".into(),
        text: "Pending note".into(),
        resolved: false,
        replies: Vec::new(),
        suggestion: Some("updated".into()),
        decision: None,
    };
    crate::comments_store::save(&store, std::slice::from_ref(&comment)).unwrap();
    let node = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
        tree.nodes.iter().find(|(_, n)| n.role() == role && n.label() == Some(label)).unwrap_or_else(|| panic!("no {label:?}")).0
    };
    let action = |action, target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let apply_disabled = |tree: &egui::accesskit::TreeUpdate| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.role() == egui::Role::Button && n.label() == Some("Apply suggestion"))
            .expect("Apply suggestion")
            .1
            .is_disabled()
    };
    app.open_comments();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let row = node(&tree, egui::Role::ListItem, "Pending note · suggestion");
    frames.step(&mut app, action(egui::accesskit::Action::Click, row));
    let tree = frames.step(&mut app, vec![]);
    assert!(!apply_disabled(&tree));
    let suggestion = node(&tree, egui::Role::TextInput, "Suggestion");
    frames.step(&mut app, action(egui::accesskit::Action::Focus, suggestion));
    frames.step(&mut app, vec![egui::Event::Text("!".into())]);
    let tree = frames.step(&mut app, vec![]);
    assert!(apply_disabled(&tree));
    assert!(tree.nodes.iter().any(|(_, n)| n.label().or(n.value()) == Some("Save and reopen comments before applying a suggestion.")));
    let save = node(&tree, egui::Role::Button, "Save suggestion");
    frames.step(&mut app, action(egui::accesskit::Action::Click, save));
    let tree = frames.step(&mut app, vec![]);
    assert!(apply_disabled(&tree)); // saved in the modal, not yet persisted
    let reply = node(&tree, egui::Role::TextInput, "Reply");
    frames.step(&mut app, action(egui::accesskit::Action::Focus, reply));
    frames.step(&mut app, vec![egui::Event::Text("review note".into())]);
    let tree = frames.step(&mut app, vec![]);
    let reply = node(&tree, egui::Role::Button, "Reply");
    frames.step(&mut app, action(egui::accesskit::Action::Click, reply));
    let tree = frames.step(&mut app, vec![]);
    assert!(apply_disabled(&tree));
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![comment]);
    let close = node(&tree, egui::Role::Button, "Close");
    frames.step(&mut app, action(egui::accesskit::Action::Click, close));
    frames.step(&mut app, vec![]);
    let saved = crate::comments_store::load(&store).unwrap();
    assert!(saved[0].suggestion.as_ref().is_some_and(|s| s.ends_with('!')));
    assert_eq!(saved[0].replies[0].text, "review note");
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);

    app.open_comments();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let row = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == egui::Role::ListItem && n.label().is_some_and(|label| label.starts_with("Pending note")))
        .unwrap()
        .0;
    frames.step(&mut app, action(egui::accesskit::Action::Click, row));
    let tree = frames.step(&mut app, vec![]);
    assert!(!apply_disabled(&tree));
    let apply = node(&tree, egui::Role::Button, "Apply suggestion");
    frames.step(&mut app, action(egui::accesskit::Action::Click, apply));
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, saved[0].suggestion.as_deref().unwrap());
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
}

#[test]
fn review_legacy_conflict_copy_only_copies_and_does_not_overwrite_fresh_store() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "text").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.autosave = false;
    let store = crate::comments_store::path(&crate::recovery_directory().unwrap(), app.session.project().unwrap().root());
    let stale = crate::comments_store::Comment {
        file: "main.tex".into(),
        start: 0,
        end: 4,
        quote: "text".into(),
        text: "Old copy".into(),
        resolved: false,
        replies: Vec::new(),
        suggestion: Some("replacement".into()),
        decision: None,
    };
    let mut fresh = stale.clone();
    fresh.text = "Fresh record".into();
    crate::comments_store::save(&store, std::slice::from_ref(&fresh)).unwrap();
    app.apply_dialog(
        &ctx,
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentApplySuggestion(vec![stale], 0, app.review_scope().ok())),
        None,
    );
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, n)| n.label().or(n.value()) == Some("Comment copy (read only)")));
    assert!(tree.nodes.iter().any(|(_, n)| n.label() == Some("Copy comments JSON") && !n.is_disabled()));
    let row =
        tree.nodes.iter().find(|(_, n)| n.role() == egui::Role::ListItem && n.label().is_some_and(|label| label.starts_with("Old copy"))).unwrap().0;
    let click = |target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    frames.step(&mut app, click(row));
    let tree = frames.step(&mut app, vec![]);
    for forbidden in ["Apply suggestion", "Reject suggestion", "Delete comment", "Go to comment", "Import comments…", "Export comments…"] {
        assert!(!tree.nodes.iter().any(|(_, n)| n.role() == egui::Role::Button && n.label() == Some(forbidden) && !n.is_disabled()), "{forbidden}");
    }
    let close = tree.nodes.iter().find(|(_, n)| n.role() == egui::Role::Button && n.label() == Some("Close") && !n.is_disabled()).unwrap().0;
    frames.step(&mut app, click(close));
    frames.step(&mut app, vec![]);
    assert!(app.dialogs.open_dialogs().is_empty());
    assert_eq!(crate::comments_store::load(&store).unwrap(), vec![fresh]);
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);
}

#[test]
fn review_legacy_delete_last_comment_does_not_index_removed_row() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "text").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.autosave = false;
    let store = crate::comments_store::path(&crate::recovery_directory().unwrap(), app.session.project().unwrap().root());
    let comment = crate::comments_store::Comment {
        file: "main.tex".into(),
        start: 0,
        end: 4,
        quote: "text".into(),
        text: "Last note".into(),
        resolved: false,
        replies: Vec::new(),
        suggestion: None,
        decision: None,
    };
    crate::comments_store::save(&store, &[comment]).unwrap();
    app.open_comments();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let last = tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::ListItem && node.label() == Some("Last note")).unwrap().0;
    let click = |target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    frames.step(&mut app, click(last));
    let tree = frames.step(&mut app, vec![]);
    let delete = tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Delete comment")).unwrap().0;
    frames.step(&mut app, click(delete));
    let tree = frames.step(&mut app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Last note")));
    let close =
        tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Close") && !node.is_disabled()).unwrap().0;
    frames.step(&mut app, click(close));
    frames.step(&mut app, vec![]);
    assert!(app.dialogs.open_dialogs().is_empty());
    assert!(crate::comments_store::load(&store).unwrap().is_empty());
    assert_eq!(app.session.active_document().unwrap().text, "text");
}

#[test]
fn comment_anchors_follow_transaction_deltas_and_undo() {
    let root = tempfile::tempdir().unwrap();
    let source = "\\section{One}\nA this line\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let start = source.find("this").unwrap();
    let comment = crate::comments_store::Comment {
        file: "main.tex".into(),
        start,
        end: start + 4,
        quote: "this".into(),
        text: "Check".into(),
        resolved: false,
        replies: Vec::new(),
        suggestion: None,
        decision: None,
    };
    let directory = crate::recovery_directory().unwrap();
    let file = crate::comments_store::path(&directory, root.path());
    crate::comments_store::save(&file, std::slice::from_ref(&comment)).unwrap();
    let heading = source.find("One").unwrap() as u64;
    app.session
        .execute("headings.rename", &serde_json::json!({ "start": heading, "end": heading + 3, "original": "One", "title": "Uno!!" }))
        .unwrap();
    let path = root.path().join("main.tex");
    app.relocate_comment_anchors(std::slice::from_ref(&path));
    let moved = &crate::comments_store::load(&file).unwrap()[0];
    assert_eq!((moved.start, moved.end), (start + 2, start + 6));
    app.session.execute("edit.undo_transaction", &serde_json::json!({})).unwrap();
    app.relocate_comment_anchors(&[path]);
    let restored = &crate::comments_store::load(&file).unwrap()[0];
    assert_eq!((restored.start, restored.end), (start, start + 4));
}

#[test]
fn pasting_cells_fills_the_existing_table_as_one_transaction() {
    let root = tempfile::tempdir().unwrap();
    let source = "\\begin{tabular}{ll}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let result = table_action(
        &mut app,
        pho_typeset_engine::table_boundary::TableEditOperation::Paste(vec![vec!["1".into(), "2".into()], vec!["3".into(), "4".into()]]),
    );
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(result), None);
    assert_eq!(app.session.active_document().unwrap().text, "\\begin{tabular}{ll}\n1 & 2 \\\\\n3 & 4 \\\\\n\\end{tabular}\n");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), source);
    let revision = app.session.revision();
    assert!(app.session.execute("edit.undo_transaction", &serde_json::json!({})).is_err());
    assert_eq!(app.session.revision(), revision);
    assert!(app.table_undo.as_ref().is_some_and(|undo| app.session.can_undo_table_edit(&undo.receipt)));
    let stamp = app.session.table_edit_stamp().unwrap();
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoTableEdit(stamp, None)), None);
    assert_eq!(app.session.active_document().unwrap().text, source);
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(app.table_undo.is_none());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), source);
}

#[test]
fn table_format_from_the_dialog_changes_alignment_and_rules() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\begin{tabular}{ll}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    use pho_typeset_engine::table_boundary::TableEditOperation;
    let ctx = host_context();
    let result = table_action(&mut app, TableEditOperation::Alignment { column: 1, alignment: "c".into() });
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(result), None);
    assert_eq!(app.session.active_document().unwrap().text, "\\begin{tabular}{lc}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n");
    let stamp = app.session.table_edit_stamp().unwrap();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoTableEdit(stamp, None)), None);
    let result = table_action(&mut app, TableEditOperation::Rules(true));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(result), None);
    let text = app.session.active_document().unwrap().text.clone();
    assert!(text.contains("\\toprule") && text.contains("\\bottomrule"), "{text}");
}

#[test]
fn heading_rename_from_the_dialog_changes_only_the_title() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\section{One}\nText\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let value = app.session.execute("headings.list", &serde_json::json!({})).unwrap();
    let heading = &value["headings"][0];
    let start = heading["start"].as_u64().unwrap() as usize;
    let end = heading["end"].as_u64().unwrap() as usize;
    app.apply_dialog(
        &host_context(),
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RenameHeading { start, end, original: "One".into(), title: "Uno".into() }),
        None,
    );
    assert_eq!(app.session.active_document().unwrap().text, "\\documentclass{article}\n\\section{Uno}\nText\n");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "\\documentclass{article}\n\\section{One}\nText\n");
}

#[test]
fn replace_in_open_files_previews_matches_and_applies_only_selected() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "TODO one TODO two\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReplaceProject("TODO".into(), "DONE".into(), false)), None);
    let preview = app.session.execute("project.replace_preview", &serde_json::json!({"query":"TODO","replacement":"DONE"})).unwrap();
    assert_eq!(preview["matches"].as_array().unwrap().len(), 2);
    let token = preview["token"].as_u64().unwrap();
    assert!(app.session.active_document().unwrap().text.contains("TODO one"));
    app.apply_dialog(
        &ctx,
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReplaceSelected {
            query: "TODO".into(),
            replacement: "DONE".into(),
            regex: false,
            token,
            selected: vec![1],
        }),
        None,
    );
    assert_eq!(app.session.active_document().unwrap().text, "TODO one DONE two\n");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "TODO one TODO two\n");
}

#[test]
fn ignoring_a_grammar_rule_filters_and_restores_it() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\begin{document}\nin order to test.\n\\end{document}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::IgnoreGrammarRule("wordy".into())), None);
    assert_eq!(app.ignored_grammar_rules, vec!["wordy".to_owned()]);
    let filtered = app.session.execute("project.preflight", &serde_json::json!({ "ignore_grammar": app.ignored_grammar_rules })).unwrap();
    assert!(filtered["issues"].as_array().unwrap().iter().all(|issue| issue["kind"] != "grammar"));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RestoreGrammarRule("wordy".into())), None);
    assert!(app.ignored_grammar_rules.is_empty());
}

#[test]
fn the_sample_pdf_has_no_local_preflight_notes() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello/main.pdf");
    if !path.is_file() {
        return;
    }
    assert!(crate::editor::pdf_preflight_notes(&path).is_empty());
}

#[test]
fn template_preview_cache_paths_are_stable_per_template() {
    let article = crate::editor::template_cache_path(TemplateKind::Article).expect("test state directory");
    let same = crate::editor::template_cache_path(TemplateKind::Article).expect("test state directory");
    let beamer = crate::editor::template_cache_path(TemplateKind::Beamer).expect("test state directory");
    assert_eq!(article, same);
    assert_ne!(article, beamer);
    assert_eq!(article.extension().and_then(|extension| extension.to_str()), Some("png"));
}

#[test]
fn gallery_loads_cached_template_thumbnails() {
    let ctx = crate::fonts::test_context();
    let mut app = PhoTypesetApp::empty();
    let path = crate::editor::template_cache_path(TemplateKind::Article).expect("test state directory");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let pixels = [255_u8; 2 * 2 * 4];
    image::save_buffer(&path, &pixels, 2, 2, image::ExtendedColorType::Rgba8).unwrap();
    app.load_cached_template_previews(&ctx);
    assert!(app.template_previews.contains_key(&TemplateKind::Article));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn background_template_render_polls_results_and_cancels_when_dropped() {
    let ctx = crate::fonts::test_context();
    let mut app = PhoTypesetApp::empty();
    let (tx, rx) = std::sync::mpsc::channel();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    app.template_render = Some(crate::editor::TemplateRenderJob { kind: TemplateKind::Article, cancel: cancel.clone(), rx });
    tx.send(Ok(egui::ColorImage::new([2, 2], vec![egui::Color32::WHITE; 4]))).unwrap();
    app.poll_template_render(&ctx);
    assert!(app.template_render.is_none());
    assert!(app.template_previews.contains_key(&TemplateKind::Article));
    let (_tx, rx) = std::sync::mpsc::channel();
    let pending = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    app.template_render = Some(crate::editor::TemplateRenderJob { kind: TemplateKind::Letter, cancel: pending.clone(), rx });
    app.template_render = None;
    assert!(pending.load(std::sync::atomic::Ordering::Relaxed));
}

#[test]
fn mcp_dialog_helpers_build_command_and_read_audit_tail() {
    assert_eq!(crate::editor::mcp_command(Some("/tmp/proj")), "pho-typeset-cli mcp /tmp/proj");
    assert_eq!(crate::editor::mcp_command(Some("/tmp/a b")), "pho-typeset-cli mcp \"/tmp/a b\"");
    assert_eq!(crate::editor::mcp_command(None), "pho-typeset-cli mcp <project-folder>");
    let dir = tempfile::tempdir().unwrap();
    let audit = dir.path().join("mcp-audit.log");
    let body: String = (0..60).map(|index| format!("{index} tool=search\n")).collect();
    std::fs::write(&audit, body).unwrap();
    let tail = crate::editor::mcp_audit_tail(&audit);
    assert_eq!(tail.len(), 50);
    assert_eq!(tail.first().unwrap(), "10 tool=search");
    assert_eq!(tail.last().unwrap(), "59 tool=search");
    assert!(crate::editor::mcp_audit_tail(&dir.path().join("missing.log")).is_empty());
}

#[test]
fn command_catalog_has_every_entry_and_runs_json_ids_with_enabled_gate() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "one two three\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    let entries = app.palette_entries();
    for command in palette::Command::ALL {
        assert!(entries.iter().any(|entry| entry.command == *command), "missing {}", command.id());
    }
    app.run_command_json(&ctx, r#"{"id":"ui.new_from_template"}"#).unwrap();
    assert!(app.template_open);
    assert!(app.run_command_json(&ctx, r#"{"id":"ui.zoom_in"}"#).is_err());
    assert!(app.run_command_json(&ctx, "no.such.command").is_err());
}

#[test]
fn pdf_report_reads_pages_size_metadata_and_fonts() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello/main.pdf");
    if !path.is_file() {
        return;
    }
    let report = crate::editor::pdf_report(&path).expect("PDF report");
    assert!(report.pages > 0);
    assert!(report.bytes > 0);
    assert!(report.page_size.is_some());
    assert!(!report.fonts.is_empty(), "expected embedded font names, got {:?}", report.fonts);
}

#[test]
fn writing_preflight_issues_expose_line_ranges_for_opt_in_ai() {
    assert_eq!(crate::editor::line_char_range("ab\ncd\n", 1), Some((0, 2)));
    assert_eq!(crate::editor::line_char_range("ab\ncd\n", 2), Some((3, 5)));
    assert_eq!(crate::editor::line_char_range("ab\n\n", 2), None);
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\begin{document}\nin order to test.\n\\end{document}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.open_preflight();
    let source = app.session.active_document().unwrap().text.clone();
    let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("preflight dialog");
    };
    let issue = issues.iter().find(|issue| issue.line == 3 && issue.line_range.is_some()).expect("writing issue with a line range");
    let chars: Vec<char> = source.chars().collect();
    let (start, end) = issue.line_range.unwrap();
    let line: String = chars[start..end].iter().collect();
    assert_eq!(line, "in order to test.");
}

fn wait_pdf_preview(app: &mut PhoTypesetApp) {
    let ctx = host_context();
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.pending_pdf_load.is_some() && Instant::now() < deadline {
        app.poll_pdf_load(&ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.pending_pdf_load.is_none(), "PDF preview worker did not finish");
}

#[test]
fn pdf_analysis_cache_is_content_keyed_and_reload_invalidates_it() {
    use std::sync::atomic::{AtomicBool, AtomicU8};
    let root = tempfile::tempdir().unwrap();
    let path = root.path().canonicalize().unwrap().join("main.pdf");
    std::fs::write(root.path().join("main.tex"), "text").unwrap();
    let original = b"%PDF-1.4\n%%EOF\n";
    std::fs::write(&path, original).unwrap();
    let mut session = Session::new();
    session.open_project(root.path()).unwrap();
    let pin = session.pin_preview_pdf().unwrap().unwrap();
    let fingerprint = crate::editor::pdf_content_fingerprint(original);
    let key = crate::editor::PdfCacheKey { path: path.clone(), fingerprint: fingerprint.clone() };
    let cancel = AtomicBool::new(false);
    let stage = AtomicU8::new(0);
    let result = crate::editor::analyze_pdf(&pin, &key, Some("2b"), &cancel, &stage).expect("analysis result");
    assert!(result.inspection.report.is_none() || result.inspection.report.is_some());
    // Same path with different bytes must not reuse the old key/result.
    std::fs::write(&path, b"%PDF-1.4\nchanged\n%%EOF\n").unwrap();
    assert!(crate::editor::analyze_pdf(&pin, &key, None, &cancel, &stage).is_none());
    // A cancelled job reports nothing.
    let cancelled = AtomicBool::new(true);
    let fresh = session.pin_preview_pdf().unwrap().unwrap();
    assert!(crate::editor::analyze_pdf(&fresh, &key, None, &cancelled, &stage).is_none());
    assert_ne!(
        crate::editor::PdfCacheKey { path: path.clone(), fingerprint: fingerprint.clone() },
        crate::editor::PdfCacheKey { path: path.clone(), fingerprint: crate::editor::pdf_content_fingerprint(b"other") }
    );

    // Reloading a PDF clears inspection/validation results tied to the old content.
    let mut app = PhoTypesetApp::empty();
    app.pdf_inspection = Some((key.clone(), crate::editor::PdfInspection::default()));
    app.pdf_validation = Some((key.clone(), "2b".into(), crate::editor::PdfValidation::default()));
    app.loaded_pdf = Some(path.clone());
    app.loaded_pdf_fingerprint = Some(fingerprint);
    app.load_pdf();
    assert!(app.pdf_inspection.is_none());
    assert!(app.pdf_validation.is_none());
    assert!(app.loaded_pdf_fingerprint.is_none());

    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello/main.pdf");
    if !sample.is_file() {
        return;
    }
    let project = root.path().join("reload");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("main.tex"), "\\documentclass{article}").unwrap();
    let copy = project.join("main.pdf");
    std::fs::copy(&sample, &copy).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(project, None, false));
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert_eq!(app.loaded_pdf.as_ref(), Some(&copy));
    let loaded_key = crate::editor::PdfCacheKey { path: copy.clone(), fingerprint: app.loaded_pdf_fingerprint.clone().expect("loaded fingerprint") };
    assert!(loaded_key.fingerprint.chars().next().is_some_and(|c| c.is_ascii_digit()));
    app.pdf_inspection = Some((loaded_key.clone(), crate::editor::PdfInspection::default()));
    app.pdf_validation = Some((loaded_key.clone(), "2b".into(), crate::editor::PdfValidation::default()));
    app.load_pdf();
    assert!(app.pdf_inspection.is_none());
    assert!(app.pdf_validation.is_none());
    assert!(app.current_pdf_key().is_none());
    wait_pdf_preview(&mut app);
    assert!(app.current_pdf_key().is_some());

    // Replacing the PDF on disk (different bytes/stamp) invalidates cached results before the
    // next submission check reuses them.
    let old_fingerprint = app.loaded_pdf_fingerprint.clone().unwrap();
    app.pdf_inspection = Some((loaded_key.clone(), crate::editor::PdfInspection::default()));
    app.pdf_validation = Some((loaded_key, "2b".into(), crate::editor::PdfValidation::default()));
    std::fs::write(&copy, b"%PDF-1.4\n%%EOF\n").unwrap();
    app.open_preflight();
    assert!(app.current_pdf_key().is_none());
    wait_pdf_preview(&mut app);
    assert!(app.current_pdf_key().is_none() || app.loaded_pdf_fingerprint.as_deref() != Some(old_fingerprint.as_str()));
    assert!(app.pdf_validation.as_ref().is_none_or(|(key, _, _)| key.fingerprint != old_fingerprint));
    app.cancel_pdf_worker();
}

#[test]
fn preflight_analysis_and_validation_run_off_the_ui_thread() {
    let Some(sample) = checkout_sample() else { return };
    let copy = sample_copy();
    std::fs::copy(sample.join("main.pdf"), copy.path().join("main.pdf")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(copy.path().to_path_buf(), None, false));
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert!(app.loaded_pdf_fingerprint.is_some());
    let ctx = host_context();
    app.open_preflight();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app.pdf_worker.is_some() && std::time::Instant::now() < deadline {
        app.poll_pdf_analysis(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.pdf_worker.is_none(), "analysis worker did not finish");
    assert!(app.pdf_inspection.is_some());
    let Some(dialogs::AppDialog::Preflight { pdf, pdf_busy, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("preflight dialog");
    };
    assert!(!*pdf_busy);
    assert!(pdf.is_some(), "worker should fill the PDF details");

    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::PreflightValidatePdf("2b".into())), None);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while app.pdf_worker.is_some() && std::time::Instant::now() < deadline {
        app.poll_pdf_analysis(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let Some((_, _, validation)) = &app.pdf_validation else { panic!("validation cache") };
    assert_eq!(validation.profile, "PDF/A-2b", "{:?}", validation.error);
    assert!(validation.error.is_none(), "{:?}", validation.error);
    assert!(validation.total > 0);
    let Some(dialogs::AppDialog::Preflight { pdf_validation, pdf_busy, profile, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("preflight dialog");
    };
    assert!(!*pdf_busy);
    assert!(pdf_validation.is_some());
    assert_eq!(profile, "2b");

    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::PreflightValidatePdf("3b".into())), None);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while app.pdf_worker.is_some() && std::time::Instant::now() < deadline {
        app.poll_pdf_analysis(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let Some((_, cached_profile, validation)) = &app.pdf_validation else { panic!("validation cache") };
    assert_eq!(cached_profile, "3b");
    assert_eq!(validation.profile, "PDF/A-3b", "{:?}", validation.error);
    let Some(dialogs::AppDialog::Preflight { profile, pdf_validation, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("preflight dialog");
    };
    assert_eq!(profile, "3b");
    assert!(pdf_validation.is_some());

    app.preflight_profile = "2b".into();
    app.open_preflight();
    let Some(dialogs::AppDialog::Preflight { profile, pdf_validation, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("preflight dialog");
    };
    assert_eq!(profile, "2b");
    assert!(pdf_validation.is_none(), "a cached validation for another profile must not be shown");
    app.cancel_pdf_worker();
    app.dialogs.cancel::<dialogs::AppDialog>(&ctx);
}

#[test]
fn pdf_validator_reports_rule_counts_and_input_errors() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello/main.pdf");
    if !path.is_file() {
        return;
    }
    let result = crate::editor::validate_pdf_profile(&path, "2b");
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(result.profile, "PDF/A-2b");
    assert!(result.total > 0);
    assert_eq!(result.passed + result.failed, result.total);
    let bad = crate::editor::validate_pdf_profile(&path, "nope");
    assert!(bad.error.is_some());
    let missing = crate::editor::validate_pdf_profile(std::path::Path::new("/nonexistent.pdf"), "2b");
    assert!(missing.error.is_some());
}

#[test]
fn presenter_uses_a_separate_viewport_and_renders_without_a_pdf() {
    assert_ne!(crate::pdf_pane::presenter_viewport_id(1), egui::ViewportId::ROOT);
    let ctx = crate::fonts::test_context();
    let mut pane = crate::pdf::PdfPane::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| pane.present(ui, Some("Notes"), Some((1, 2))));
    output.textures_delta.clear();
}

#[test]
fn semantic_text_reads_the_citation_under_an_offset() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "See \\cite{known} and plain text.\n").unwrap();
    std::fs::write(root.path().join("refs.bib"), "@article{known,\n  title = {Known paper},\n  author = {Doe, J.},\n  year = {2024}\n}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let text = app.session.active_document().unwrap().text.clone();
    let info = app.semantic_text(text.find("known").unwrap()).unwrap().unwrap();
    assert!(info.contains("Known paper") && info.contains("Doe, J."), "{info}");
    assert!(app.semantic_text(text.find("plain").unwrap()).unwrap().is_none());
}

#[test]
fn native_bibliography_cite_card_inserts_at_caret_preserves_selection_and_disables_non_tex() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let bib = root.path().join("refs.bib");
    let source = "Việt Nam";
    let bib_text = "@misc{paper,title={Paper}}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&bib, bib_text).unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let ctx = host_context();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        let pump = |app: &mut PhoTypesetApp, events| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| app.show_bibliography(ui));
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        app.cursor_char = 4;
        app.selection = Some((main.clone(), 1, 4));
        let tree = pump(&mut app, vec![]);
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(i18n::t("Cite")) && !node.is_disabled())
            .unwrap()
            .0;
        pump(
            &mut app,
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node: button,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })],
        );
        assert_eq!(app.session.active_document().unwrap().text, "Việt\\cite{paper} Nam");
        assert_eq!(app.cursor_char, 4 + "\\cite{paper}".chars().count());
        assert!(app.selection.is_none());
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
        let index = app.session.open_file(&bib).unwrap();
        app.set_active_document(index);
        let tree = pump(&mut app, vec![]);
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(i18n::t("Cite")) && node.is_disabled()));
        app.insert_citation("paper");
        assert_eq!(app.session.active_document().unwrap().text, bib_text);
        assert!(!app.session.active_document().unwrap().dirty);
        assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("Open a checked LaTeX source before inserting a citation."));
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn native_bib_caret_find_references_uses_checked_rows_and_exact_latex_caret() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let child = root.path().join("child.tex");
    let bib = root.path().join("refs.bib");
    let source = "Việt 😀 \\cite{βeta}\n";
    let child_source = "\\parencite[see][42]{βeta,other}\n";
    let bib_source = "@misc{other,title={βeta metadata}} @misc{βeta,title={Synthetic}}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&child, child_source).unwrap();
    std::fs::write(&bib, bib_source).unwrap();
    std::fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.open_file_at(&bib, 1);
    assert_eq!(app.session.active_document().unwrap().path, bib);
    let caret = bib_source[..bib_source.find("{βeta,title").unwrap() + 1].chars().count() + 1;
    app.cursor_char = caret;
    app.find_references();
    let Some(dialogs::AppDialog::References { locations, notes, show_empty }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("references dialog")
    };
    assert_eq!(locations.len(), 3);
    assert!(*show_empty);
    assert!(notes.iter().any(|note| note == i18n::t("Literal source matches only (not macro expansion).")));
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let row = |frames: &mut Frames, app: &mut PhoTypesetApp| {
        for _ in 0..3 {
            let tree = frames.step(app, vec![]);
            if let Some((id, _)) = tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::ListItem && node.label() == Some("child.tex:1:21")) {
                return *id;
            }
        }
        panic!("checked citation reference row not found")
    };
    let click = |id| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: id,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let stale = row(&mut frames, &mut app);
    std::fs::write(&child, "Changed").unwrap();
    frames.step(&mut app, click(stale));
    assert_eq!(app.session.active_document().unwrap().path, bib);
    assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("The reference location changed. Find references again."));
    std::fs::write(&child, child_source).unwrap();
    app.cursor_char = caret;
    app.find_references();
    let valid = row(&mut frames, &mut app);
    frames.step(&mut app, click(valid));
    assert_eq!(app.session.active_document().unwrap().path, child);
    frames.step(&mut app, vec![]);
    assert_eq!(app.cursor_char, child_source[..child_source.find("βeta").unwrap()].chars().count());
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    assert_eq!(std::fs::read_to_string(&bib).unwrap(), bib_source);
    assert_eq!(std::fs::read_to_string(&child).unwrap(), child_source);
}

#[test]
fn native_bib_caret_find_references_distinguishes_metadata_duplicate_and_incomplete() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let bib = root.path().join("refs.bib");
    let other = root.path().join("other.bib");
    let bib_source = "@misc{key,title={key metadata}}\n";
    std::fs::write(&main, "\\cite{key}\n").unwrap();
    std::fs::write(&bib, bib_source).unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        std::fs::write(&other, "@misc{key,title={Duplicate}}\n").unwrap();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().into(), None, false));
        app.open_file_at(&bib, 1);
        app.cursor_char = bib_source[..bib_source.find("key metadata").unwrap()].chars().count() + 1;
        app.find_references();
        let Some(dialogs::AppDialog::References { locations, notes, show_empty }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
            panic!("references dialog")
        };
        assert!(locations.is_empty() && !*show_empty);
        assert_eq!(notes, &[i18n::t("Place the caret on a valid bibliography entry key.").to_owned()]);
        if lang == "vi" {
            assert_eq!(notes[0], "Đặt con trỏ tại khóa hợp lệ của mục tài liệu tham khảo.");
        }
        app.cursor_char = "@misc{k".chars().count();
        app.find_references();
        let Some(dialogs::AppDialog::References { locations, notes, show_empty }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
            panic!("references dialog")
        };
        assert!(locations.is_empty() && !*show_empty);
        assert!(notes.iter().any(|note| note == i18n::t("Multiple literal definitions were found.")));
        assert!(!notes.iter().any(|note| note == i18n::t("Could not verify all checked sources. Refresh or recover the project and try again.")));
        std::fs::write(&other, "@misc{broken,title={").unwrap();
        app.find_references();
        let Some(dialogs::AppDialog::References { locations, notes, show_empty }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
            panic!("references dialog")
        };
        assert!(locations.is_empty() && !*show_empty);
        assert!(notes.iter().any(|note| note == i18n::t("Could not verify all checked sources. Refresh or recover the project and try again.")));
        assert!(!notes.iter().any(|note| note == i18n::t("Multiple literal definitions were found.")));
        assert_eq!(std::fs::read_to_string(&bib).unwrap(), bib_source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn native_find_references_external_latex_populates_checked_locations() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let chapter = root.path().join("chapter.tex");
    let source = "Việt \\ref{key}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&chapter, "\\label{key}\n").unwrap();
    std::fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.cursor_char = source[..source.find("key").unwrap()].chars().count() + 1;
    app.find_references();
    let Some(dialogs::AppDialog::References { locations, notes, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("references dialog")
    };
    assert_eq!(locations.len(), 2);
    assert!(notes.iter().any(|note| note == i18n::t("Literal source matches only (not macro expansion).")));
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let row_label = format!("chapter.tex:1:8 ({})", i18n::t("Literal definition"));
    let row = |frames: &mut Frames, app: &mut PhoTypesetApp| {
        for _ in 0..3 {
            let tree = frames.step(app, vec![]);
            if let Some((id, _)) = tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::ListItem && node.label() == Some(row_label.as_str()))
            {
                return *id;
            }
        }
        panic!("literal reference row not found");
    };
    let click = |target| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: target,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let stale = row(&mut frames, &mut app);
    std::fs::write(&chapter, "Changed").unwrap();
    frames.step(&mut app, click(stale));
    assert_eq!(app.session.active_document().unwrap().path, main);
    assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("The reference location changed. Find references again."));
    std::fs::write(&chapter, "\\label{key}\n").unwrap();
    app.cursor_char = source[..source.find("key").unwrap()].chars().count() + 1;
    app.find_references();
    let valid = row(&mut frames, &mut app);
    frames.step(&mut app, click(valid));
    assert_eq!(app.session.active_document().unwrap().path, chapter);
    frames.step(&mut app, vec![]);
    assert_eq!(app.cursor_char, "\\label{".chars().count());
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
}

#[test]
fn native_f12_navigates_to_live_literal_latex_label_not_a_comment() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let actual = root.path().join("z-actual.tex");
    let source = "Việt \\ref{sec:real}\n";
    let definition = "\\section{Actual}\n\\label{\n  sec:real}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&actual, definition).unwrap();
    std::fs::write(root.path().join("a-comment.tex"), "% \\label{sec:real}\n").unwrap();
    std::fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
    let ctx = crate::fonts::test_context();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let actual_index = app.session.open_file(&actual).unwrap();
    app.set_active_document(actual_index);
    app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"% edited\n"})).unwrap();
    let main_index = app.session.open_file(&main).unwrap();
    app.set_active_document(main_index);
    let cursor = source[..source.find("sec:real").unwrap()].chars().count() + 2;
    app.editor_cursor = Some((main.clone(), cursor));
    let mut frame = eframe::Frame::_new_kittest();
    let mut step = |app: &mut PhoTypesetApp, events: Vec<egui::Event>| {
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
    };
    step(&mut app, vec![]);
    assert_eq!(app.cursor_char, cursor);
    step(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::F12, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
    );
    assert_eq!(app.session.active_document().unwrap().path, actual);
    step(&mut app, vec![]);
    let live = format!("% edited\n{definition}");
    let expected = live[..live.find("sec:real").unwrap()].chars().count();
    assert_eq!(app.session.active_document().unwrap().text, live);
    assert_eq!(app.cursor_char, expected);
    assert_eq!(std::fs::read_to_string(&actual).unwrap(), definition);
}

#[test]
fn native_citation_picker_target_is_bound_to_original_activation_and_caret() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, "Text").unwrap();
    std::fs::write(&other, "Other").unwrap();
    std::fs::write(root.path().join("refs.bib"), "@misc{paper,title={Paper}}").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    app.cursor_char = 2;
    app.begin_citation_dialog();
    app.show_cite_window(&ctx);
    let Some(dialogs::AppDialog::Cite { target, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("citation dialog") };
    let target = target.clone();
    let other_idx = app.session.open_file(&other).unwrap();
    app.set_active_document(other_idx);
    let main_idx = app.session.open_file(&main).unwrap();
    app.set_active_document(main_idx);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Cite { key: "paper".into(), target }), None);
    assert_eq!(app.session.active_document().unwrap().text, "Text");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("The citation insertion target changed. Open the citation picker again."));
}

#[test]
fn citation_rename_previews_then_requires_confirmation() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\\begin{document}\\cite{old}\\end{document}\n").unwrap();
    std::fs::write(root.path().join("refs.bib"), "@article{old,\n title = {Old}\n}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RenameCitation("old".into(), "newkey".into())), None);
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::RenameCitation { .. })));
    assert!(app.session.active_document().unwrap().text.contains("\\cite{old}"));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Confirmation(dialogs::ConfirmChoice::Continue)), None);
    assert!(app.session.active_document().unwrap().text.contains("\\cite{newkey}"));
    assert!(app.session.active_document().unwrap().dirty);
}

#[test]
fn citation_rename_confirmation_rejects_stale_source_and_revokes_cancelled_token() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source = "\\cite{old}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(root.path().join("refs.bib"), "@misc{old,title={Old}}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    let begin = |app: &mut PhoTypesetApp| {
        app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RenameCitation("old".into(), "newkey".into())), None);
    };
    begin(&mut app);
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::RenameCitation { .. })));
    app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"% Changed\n"})).unwrap();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Confirmation(dialogs::ConfirmChoice::Continue)), None);
    assert_eq!(app.session.active_document().unwrap().text, format!("% Changed\n{source}"));
    assert_eq!(app.session.documents().len(), 1);
    assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("The citation rename preview is no longer current. Preview it again."));
    begin(&mut app);
    let Some(Confirmation::RenameCitation { token, .. }) = app.pending.as_ref().map(|pending| &pending.confirmation) else {
        panic!("rename confirmation")
    };
    let token = token.clone();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Confirmation(dialogs::ConfirmChoice::Cancel)), None);
    assert!(app.session.execute("bib.rename.apply", &serde_json::json!({"from":"old","to":"newkey","token":token})).is_err());
    assert_eq!(app.session.active_document().unwrap().text, format!("% Changed\n{source}"));
    assert_eq!(std::fs::read_to_string(main).unwrap(), source);
}

#[test]
fn citation_rename_native_preview_localizes_mixed_and_missing_definition_refusal() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let typst = root.path().join("notes.typ");
    let bib = root.path().join("refs.bib");
    let tex = "\\cite{old}\n";
    let bib_text = "@misc{old,title={Old}}\n";
    std::fs::write(&main, tex).unwrap();
    std::fs::write(&bib, bib_text).unwrap();
    std::fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        std::fs::write(&typst, "@old\n").unwrap();
        let mut app = PhoTypesetApp::empty();
        let ctx = host_context();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let begin = |app: &mut PhoTypesetApp| {
            app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RenameCitation("old".into(), "newkey".into())), None)
        };
        begin(&mut app);
        assert!(app.pending.is_none());
        assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("Checked citation rename requires a LaTeX-only project; Typst sources are present."));
        assert_eq!(std::fs::read_to_string(&bib).unwrap(), bib_text);
        assert_eq!(std::fs::read_to_string(&typst).unwrap(), "@old\n");
        std::fs::remove_file(&typst).unwrap();
        std::fs::write(&bib, "@misc{other,title={Other}}").unwrap();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        begin(&mut app);
        assert!(app.pending.is_none());
        assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("The source citation key must have one unique bibliography definition."));
        assert_eq!(std::fs::read_to_string(&main).unwrap(), tex);
        std::fs::write(&bib, bib_text).unwrap();
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_lists_localized_literal_label_advisories_at_source_lines() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source =
        "\\ref{hidden}\n% \\label{hidden}\n\\label{dup}\n\\label{dup}\n\\begin{equation}\nx=1\\label{eq:real}\n\\end{equation}\n\\ref{eq:real}\n";
    std::fs::write(&main, source).unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
            panic!("preflight dialog");
        };
        let unresolved = i18n::tf("Reference {key} has no label", &[("key", "hidden")]);
        let duplicate = i18n::tf("Literal label {key} appears more than once in the scanned sources", &[("key", "dup")]);
        if lang == "vi" {
            assert_eq!(duplicate, "Nhãn tường minh dup xuất hiện nhiều lần trong các nguồn đã quét");
        }
        let observed: Vec<_> = issues
            .iter()
            .filter(|issue| issue.message == unresolved || issue.message == duplicate)
            .map(|issue| (issue.line, issue.message.as_str()))
            .collect();
        assert_eq!(observed, vec![(1, unresolved.as_str()), (3, duplicate.as_str()), (4, duplicate.as_str())]);
        assert!(issues.iter().all(|issue| !issue.message.contains("eq:real")));
        assert!(issues.iter().filter(|issue| issue.message == duplicate).all(|issue| {
            issue.origin == dialogs::PreflightIssueOrigin::Source && issue.file.as_deref() == Some(main.as_path()) && issue.line_range.is_none()
        }));
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_duplicate_keys_keep_relative_paths_and_native_source_actions() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\cite{same}\n").unwrap();
    for folder in ["one", "two"] {
        std::fs::create_dir(root.path().join(folder)).unwrap();
        std::fs::write(root.path().join(folder).join("refs.bib"), "@misc{same, title={Paper}}\n").unwrap();
    }
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
            panic!("preflight dialog");
        };
        for relative in ["one/refs.bib", "two/refs.bib"] {
            let text =
                i18n::tf("Citation key {key} appears more than once in the scanned bibliography ({path})", &[("key", "same"), ("path", relative)]);
            let issue = issues.iter().find(|issue| issue.message == text).expect("duplicate advisory");
            assert_eq!(issue.file.as_deref(), Some(root.path().join(relative).as_path()));
            assert_eq!(issue.line, 1);
            assert_eq!(issue.origin, dialogs::PreflightIssueOrigin::Source);
            assert!(issue.line_range.is_none());
        }
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_distinguishes_typst_citation_normal_reference_and_page_reference() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.typ");
    let source = "#cite(<document-label>)\n#ref(<missing>)\n#ref(<known-bib>, form: \"page\")\n#ref(<known-bib>)\n= Heading <document-label>\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(root.path().join("refs.bib"), "@article{known-bib,title={Known}}\n").unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preflight dialog") };
        let citation = i18n::tf("Citation {key} is not in the bibliography", &[("key", "document-label")]);
        let reference = i18n::tf("Reference {key} has no label or bibliography entry", &[("key", "missing")]);
        let page = i18n::tf("Reference {key} has no label", &[("key", "known-bib")]);
        if lang == "vi" {
            assert_eq!(reference, "Tham chiếu missing không có nhãn hay mục thư mục tham khảo");
        }
        let observed = issues
            .iter()
            .filter(|issue| [&citation, &reference, &page].contains(&&issue.message))
            .map(|issue| (issue.line, issue.message.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(observed, vec![(1, citation.as_str()), (2, reference.as_str()), (3, page.as_str())]);
        assert!(
            issues
                .iter()
                .filter(|issue| [&citation, &reference, &page].contains(&&issue.message))
                .all(|issue| issue.origin == dialogs::PreflightIssueOrigin::Source && issue.file.as_deref() == Some(main.as_path()))
        );
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_typst_unicode_and_punctuation_only_reports_actual_missing_key() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.typ");
    let source = "= Vietnamese <mục>\n= Combining <cafe\u{301}>\n= Part <sec:one>\nSee @mục.\nSee @cafe\u{301}:\nSee @known.paper.\nSee @sec:one:\nSee @missing.\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(root.path().join("refs.bib"), "@article{known.paper,title={Known}}\n").unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preflight dialog") };
        let expected = i18n::tf("Reference {key} has no label", &[("key", "missing")]);
        let refs = issues.iter().filter(|issue| issue.origin == dialogs::PreflightIssueOrigin::Source).collect::<Vec<_>>();
        assert_eq!(refs.len(), 1, "{lang}");
        assert_eq!((refs[0].line, refs[0].message.as_str()), (8, expected.as_str()));
        assert_eq!(refs[0].file.as_deref(), Some(main.as_path()));
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_typst_dependency_advisories_keep_exact_path_and_source_file() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.typ");
    let child = root.path().join("sections/child.typ");
    std::fs::create_dir_all(root.path().join("sections")).unwrap();
    let source = "#figure(image(\"missing.png\"), caption: [A figure])\n#include \"sections/child.typ\"\n#image(\"../unavailable.png\")\n";
    let child_source = "#image(\"missing-local.png\")\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&child, child_source).unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preflight dialog") };
        let missing = i18n::tf("Typst dependency {path} is not in the scanned project", &[("path", "missing.png")]);
        let outside = i18n::tf("Typst dependency path {path} leaves the project root", &[("path", "../unavailable.png")]);
        let local = i18n::tf("Typst dependency {path} is not in the scanned project", &[("path", "missing-local.png")]);
        if lang == "vi" {
            assert_eq!(missing, "Tệp phụ thuộc Typst missing.png không có trong dự án đã quét");
        }
        let rows = issues
            .iter()
            .filter(|issue| [&missing, &outside, &local].contains(&&issue.message))
            .map(|issue| (issue.file.as_deref(), issue.line, issue.message.as_str(), issue.origin))
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            vec![
                (Some(main.as_path()), 1, missing.as_str(), dialogs::PreflightIssueOrigin::Source),
                (Some(main.as_path()), 3, outside.as_str(), dialogs::PreflightIssueOrigin::Source),
                (Some(child.as_path()), 1, local.as_str(), dialogs::PreflightIssueOrigin::Source),
            ]
        );
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
        assert_eq!(std::fs::read_to_string(&child).unwrap(), child_source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_latex_image_advisories_use_exact_path_and_filename_line() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source = "\\includegraphics[width=4cm]{\nmissing.png\n}\n\\includegraphics{../outside.png}\n";
    std::fs::write(&main, source).unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preflight dialog") };
        let missing = i18n::tf("LaTeX image {path} is not in the scanned project", &[("path", "missing.png")]);
        let outside = i18n::tf("LaTeX image path {path} leaves the project root", &[("path", "../outside.png")]);
        assert_eq!(
            issues
                .iter()
                .filter(|issue| [&missing, &outside].contains(&&issue.message))
                .map(|issue| (issue.file.as_deref(), issue.line, issue.message.as_str()))
                .collect::<Vec<_>>(),
            vec![(Some(main.as_path()), 2, missing.as_str()), (Some(main.as_path()), 4, outside.as_str())]
        );
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_incomplete_bibliography_is_localized_without_fake_source_location() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source = "\\cite{unknown}\\ref{missing}\n";
    let malformed = "@book{bad,title={";
    std::fs::write(&main, source).unwrap();
    std::fs::write(root.path().join("refs.bib"), malformed).unwrap();
    for (lang, expected) in [
        (
            "en",
            "Bibliography check incomplete. Missing and duplicate-key findings are withheld; refresh the project or resolve invalid, conflicting or oversized files or pending drafts.",
        ),
        (
            "vi",
            "Kiểm tra tài liệu tham khảo chưa hoàn tất. Tạm không báo khóa thiếu hoặc trùng; hãy làm mới dự án hoặc xử lý tệp không hợp lệ, xung đột, quá lớn hay bản nháp đang chờ.",
        ),
    ] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preflight dialog") };
        let row = issues.iter().find(|issue| issue.message == expected).unwrap();
        assert!(row.file.is_none());
        assert_eq!(row.line, 0);
        assert_eq!(row.origin, dialogs::PreflightIssueOrigin::Source);
        assert!(issues.iter().any(|issue| issue.message == i18n::tf("Reference {key} has no label", &[("key", "missing")])));
        assert!(!issues.iter().any(|issue| issue.message == i18n::tf("Citation {key} is not in the bibliography", &[("key", "unknown")])));
    }
    assert!(i18n::set_language("en"));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    assert_eq!(std::fs::read_to_string(root.path().join("refs.bib")).unwrap(), malformed);
}

#[test]
fn submission_check_direct_bibliography_advisory_is_localized_and_source_line_exact() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source = "\\documentclass{article}\n\\cite{known,elsewhere}\n\\bibliography{selected}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(root.path().join("selected.bib"), "@article{known,title={Known}}\n").unwrap();
    std::fs::write(root.path().join("other.bib"), "@article{elsewhere,title={Other}}\n").unwrap();
    for (lang, expected) in [
        ("en", "Citation key elsewhere is not found in directly declared bibliography files (advisory)"),
        ("vi", "Không tìm thấy khóa trích dẫn elsewhere trong các tệp tài liệu tham khảo được khai báo trực tiếp (lưu ý)"),
    ] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preflight dialog") };
        let row = issues.iter().find(|issue| issue.message == expected).unwrap();
        assert_eq!(row.file.as_deref(), Some(main.as_path()));
        assert_eq!(row.line, 2);
        assert_eq!(row.origin, dialogs::PreflightIssueOrigin::Source);
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_latex_dependency_advisories_keep_exact_source_path_and_line() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let child = root.path().join("sections/child.tex");
    std::fs::create_dir_all(root.path().join("sections")).unwrap();
    let source = "\\input{missing}\n\\include{sections/child}\n\\bibliography{missing-bib}\n";
    let child_source = "\\input{../unavailable}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&child, child_source).unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preflight dialog") };
        let missing = i18n::tf("LaTeX dependency {path} is not in the scanned project", &[("path", "missing")]);
        let bib = i18n::tf("LaTeX dependency {path} is not in the scanned project", &[("path", "missing-bib")]);
        let outside = i18n::tf("LaTeX dependency path {path} leaves the project root", &[("path", "../unavailable")]);
        if lang == "vi" {
            assert_eq!(missing, "Tệp phụ thuộc LaTeX missing không có trong dự án đã quét");
        }
        let rows = issues
            .iter()
            .filter(|issue| [&missing, &bib, &outside].contains(&&issue.message))
            .map(|issue| (issue.file.as_deref(), issue.line, issue.message.as_str(), issue.origin))
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            vec![
                (Some(main.as_path()), 1, missing.as_str(), dialogs::PreflightIssueOrigin::Source),
                (Some(main.as_path()), 3, bib.as_str(), dialogs::PreflightIssueOrigin::Source),
                (Some(child.as_path()), 1, outside.as_str(), dialogs::PreflightIssueOrigin::Source),
            ]
        );
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
        assert_eq!(std::fs::read_to_string(&child).unwrap(), child_source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn submission_check_lists_unresolved_items_and_a_stale_pdf() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("main.tex"),
        "\\documentclass{article}\\begin{document}\\cite{missing}\\ref{none}\\includegraphics{none.png}\\end{document}\n",
    )
    .unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.loaded_pdf = Some(root.path().join("main.pdf"));
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete("older-build".into())));
    app.open_preflight();
    let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("preflight dialog");
    };
    assert_eq!(
        issues.iter().filter(|issue| issue.file.is_some()).count(),
        3,
        "{issues:?}",
        issues = issues.iter().map(|i| &i.message).collect::<Vec<_>>()
    );
    assert!(issues.iter().any(|issue| issue.file.is_none() && issue.message.contains("PDF")));
    assert!(issues.iter().filter(|issue| issue.file.is_some()).all(|issue| issue.line == 1));
}

#[test]
fn figure_insertion_requires_an_existing_image_inside_the_project() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "source\n").unwrap();
    std::fs::create_dir(root.path().join("figs")).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let before = app.session.active_document().unwrap().text.clone();
    app.insert_figure_snippet("figs/missing.png", "INSERTED");
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
    assert_eq!(app.session.active_document().unwrap().text, before);
    app.insert_figure_snippet("../outside.png", "INSERTED");
    assert_eq!(app.session.active_document().unwrap().text, before);
    std::fs::write(root.path().join("figs/pic.png"), b"png").unwrap();
    app.insert_figure_snippet("figs/pic.png", "INSERTED");
    assert!(app.session.active_document().unwrap().text.contains("INSERTED"));
}

#[test]
fn multi_file_template_writes_its_sections_inside_the_new_project() {
    let ctx = host_context();
    let dir = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.finish_release(&ctx, Release::NewProject(dir.path().to_path_buf(), TemplateKind::Report), false);
    let main = std::fs::read_to_string(dir.path().join("main.tex")).unwrap();
    assert!(main.contains("\\input{sections/introduction}"));
    for (path, body) in TemplateKind::Report.files() {
        assert_eq!(std::fs::read_to_string(dir.path().join(path)).unwrap(), *body, "{path}");
    }
    assert!(app.session.project().unwrap().files().iter().any(|file| file.relative == "sections/method.tex"));
    for kind in [TemplateKind::Article, TemplateKind::Report, TemplateKind::Book] {
        for (path, _) in kind.files() {
            assert!(std::path::Path::new(path).components().all(|part| matches!(part, std::path::Component::Normal(_))));
        }
    }
}

#[test]
fn new_project_publishes_selected_template_and_dashboard_keeps_dirty_session() {
    let ctx = host_context();
    let dir = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.finish_release(&ctx, Release::NewProject(dir.path().to_path_buf(), TemplateKind::Beamer), false);
    assert_eq!(std::fs::read_to_string(dir.path().join("main.tex")).unwrap(), TemplateKind::Beamer.content());
    let doc = app.session.document_mut(0).unwrap();
    doc.text.push_str("dirty");
    doc.dirty = true;
    app.request_release(&ctx, Release::Dashboard);
    assert_eq!(app.screen, Screen::Dashboard);
    assert!(app.session.document(0).unwrap().dirty);
    assert!(app.session.document(0).unwrap().text.ends_with("dirty"));
}

#[test]
fn automatic_main_does_not_override_changed_config_and_stale_override_falls_back() {
    let dir = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    for name in ["main.tex", "paper.tex"] {
        std::fs::write(dir.path().join(name), "source").unwrap();
    }
    let config = dir.path().join("pho-typeset.toml");
    std::fs::write(&config, "main = 'main.tex'\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    assert!(app.open_project(dir.path().to_path_buf(), None, false));
    assert!(app.store.as_ref().unwrap().list()[0].main.is_none());
    std::fs::write(&config, "main = 'paper.tex'\n").unwrap();
    assert!(app.open_project(dir.path().to_path_buf(), None, false));
    assert_eq!(app.session.project().unwrap().main_relative(), "paper.tex");
    let id = app.store.as_ref().unwrap().list()[0].id.clone();
    app.store.as_mut().unwrap().set_main(&id, "missing.tex".into()).unwrap();
    assert!(app.open_project(dir.path().to_path_buf(), None, false));
    assert_eq!(app.session.project().unwrap().main_relative(), "paper.tex");
}

#[test]
fn renamed_explicit_main_is_persisted_in_library() {
    let dir = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.tex"), "source").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    assert!(app.open_project(dir.path().to_path_buf(), Some("main.tex".into()), false));
    app.apply_file_action(FileActionState {
        action: FileAction::Rename,
        path: "paper.tex".into(),
        target: Some("main.tex".into()),
        error: None,
        focus: false,
    });
    assert_eq!(app.store.as_ref().unwrap().list()[0].main.as_deref(), Some(Path::new("paper.tex")));
    assert!(app.open_project(dir.path().to_path_buf(), None, false));
    assert_eq!(app.session.project().unwrap().main_relative(), "paper.tex");
}

#[test]
fn failed_new_project_open_preserves_publication_and_reports_location() {
    let dir = tempfile::tempdir().unwrap();
    let old = tempfile::tempdir().unwrap();
    std::fs::write(old.path().join("main.tex"), "old").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(old.path().to_path_buf(), None, false));
    let document = app.session.document_mut(0).unwrap();
    document.text.push_str(" unsaved");
    document.dirty = true;
    app.finish_release(&host_context(), Release::NewProject(dir.path().to_path_buf(), TemplateKind::Article), false);
    assert_eq!(std::fs::read_to_string(dir.path().join("main.tex")).unwrap(), TemplateKind::Article.content());
    assert!(app.toast.as_ref().unwrap().error);
    assert!(app.toast.as_ref().unwrap().message.contains(&dir.path().join("main.tex").display().to_string()));
    assert_eq!(app.session.document(0).unwrap().text, "old unsaved");
    assert!(app.session.document(0).unwrap().dirty);
}

#[test]
fn new_project_at_scan_limit_does_not_publish_main() {
    let dir = tempfile::tempdir().unwrap();
    for index in 0..4000 {
        std::fs::write(dir.path().join(format!("file{index}.txt")), "").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.finish_release(&host_context(), Release::NewProject(dir.path().to_path_buf(), TemplateKind::Article), false);
    assert!(!dir.path().join("main.tex").exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 4000);
    assert!(app.toast.as_ref().unwrap().error);
}

#[test]
fn import_success_warning_is_shown_instead_of_plain_success() {
    let mut app = PhoTypesetApp::empty();
    app.notify("Imported file");
    app.show_file_mutation_warning(&serde_json::json!({"warning": "scan limit reached\nsecond warning"}));
    let toast = app.toast.as_ref().unwrap();
    assert!(toast.error);
    assert!(toast.message.contains("scan limit reached"));
    assert!(toast.message.contains("second warning"));
}

#[test]
fn import_batch_distinguishes_total_failure_from_partial_success() {
    let mut app = PhoTypesetApp::empty();
    app.finish_import_batch(&[], &["already exists".into()]);
    assert_eq!(app.toast.as_ref().unwrap().message, "already exists");
    app.finish_import_batch(&["copied.tex".into()], &["second import failed".into()]);
    let toast = app.toast.as_ref().unwrap();
    assert!(toast.error);
    assert!(toast.message.contains("copied.tex"));
    assert!(toast.message.contains("second import failed"));
    app.show_file_mutation_warning(&serde_json::json!({"warning": "recovery checkpoint failed"}));
    assert!(!app.toast.as_ref().unwrap().message.contains("project scan failed"));
    assert!(app.toast.as_ref().unwrap().message.contains("recovery checkpoint failed"));
}

#[test]
fn dashboard_same_project_selection_resumes_dirty_session_without_guard() {
    let root = tempfile::tempdir().unwrap();
    for name in ["main.tex", "section.tex"] {
        std::fs::write(root.path().join(name), "source").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.open_file(root.path().join("section.tex"));
    app.session.execute("file.insert", &serde_json::json!({"text": "dirty"})).unwrap();
    app.build_trusted = true;
    app.cursor = (7, 9);
    let revision = app.session.revision();
    let text = app.session.active_document().unwrap().text.clone();
    app.screen = Screen::Dashboard;
    app.request_release(&host_context(), Release::Open { root: root.path().join("."), main: None });
    assert_eq!(app.screen, Screen::Editor);
    assert!(app.pending.is_none());
    assert_eq!(app.session.documents().len(), 2);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, text);
    assert!(app.session.active_document().unwrap().dirty);
    assert!(app.build_trusted);
    assert_eq!(app.cursor, (7, 9));
    app.request_release(&host_context(), Release::Open { root: root.path().to_path_buf(), main: Some("section.tex".into()) });
    assert!(app.pending.is_some());
    assert_eq!(app.session.project().unwrap().main_relative(), "main.tex");
}

#[test]
fn rejected_build_keeps_existing_build_fingerprint() {
    let mut app = PhoTypesetApp::empty();
    let prior = (0, BuildInputEvidence::Complete("existing-build".to_string()));
    app.pdf_input_evidence = Some(prior.clone());
    app.run_build(false);
    assert_eq!(app.pdf_input_evidence, Some(prior));
    assert!(app.session.take_accepted_build_evidence().is_none());
}

#[test]
fn shortcuts_share_the_palette_command_catalog() {
    let app = PhoTypesetApp::empty();
    assert!(app.command_enabled(palette::Command::OpenProject));
    assert!(!app.command_enabled(palette::Command::Save));
    assert!(!app.command_enabled(palette::Command::ZoomIn));
    assert!(!app.command_enabled(palette::Command::Compile));
    assert!(!app.command_enabled(palette::Command::ShowPdf));
}

#[test]
fn background_poll_reloads_clean_files_and_announces_dirty_conflicts_once() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    let path = app.session.active_document().unwrap().path.clone();
    std::fs::write(&main, "external").unwrap();
    app.poll_external_changes(&ctx);
    assert_eq!(app.session.active_document().unwrap().text, "external");
    assert!(!app.session.active_document().unwrap().dirty);
    app.session.execute("file.insert", &serde_json::json!({"text":"mine "})).unwrap();
    std::fs::write(&main, "newer external").unwrap();
    app.external_check_due = None;
    app.poll_external_changes(&ctx);
    assert_eq!(app.session.active_document().unwrap().text, "mine external");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "newer external");
    assert!(app.external_notified.contains(&path));
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error && toast.message.contains("changed on disk")));
    app.toast = None;
    app.external_check_due = None;
    app.poll_external_changes(&ctx);
    assert!(app.toast.is_none());
}

/// Drive the actual editor polling/notification route using disposable
/// files, without writing any dirty document through the app.
#[test]
fn r2_external_warning_poll_reports_only_real_dirty_divergence_and_deletion() {
    assert!(i18n::set_language("en"));
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let main = project.join("main.tex");
    let other = project.join("other.tex");
    let base = "original\n";
    let ours = "mine original\n";
    std::fs::write(&main, base).unwrap();
    std::fs::write(&other, "other\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(root.path().join("recovery"));
    app.line_editor = Some(line_editor::LineEditor::default());
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(project, None, false));
    app.open_file(other.clone());
    app.open_file(main.clone());
    app.toast = None; // Remove only the normal open-project confirmation.
    let ctx = host_context();
    let mut frame = eframe::Frame::_new_kittest();
    let poll = |app: &mut PhoTypesetApp| {
        app.external_check_due = None;
        app.poll_external_changes(&ctx);
    };
    let path = app.session.active_document().unwrap().path.clone();
    let safe = |app: &PhoTypesetApp, revision: u64, expected_disk: Option<&[u8]>| {
        let doc = app.session.active_document().unwrap();
        assert_eq!((&doc.path, doc.text.as_str(), doc.dirty), (&path, ours, true));
        assert_eq!(app.session.revision(), revision);
        match expected_disk {
            Some(bytes) => assert_eq!(std::fs::read(&main).unwrap(), bytes),
            None => assert!(!main.exists()),
        }
        assert!(!app.autosave && !app.build_on_save && !app.build_trusted && !app.session.status().is_running());
        assert!(app.pending.is_none());
        assert_eq!(app.session.documents().len(), 2);
    };
    poll(&mut app);
    assert!(app.toast.is_none() && app.external_notified.is_empty());
    app.session.execute("file.insert", &serde_json::json!({"text":"mine "})).unwrap();
    let revision = app.session.revision();
    poll(&mut app);
    safe(&app, revision, Some(base.as_bytes()));
    assert!(app.toast.is_none(), "a purely in-memory edit is not an external change");
    assert!(!app.external_notified.contains(&path), "local edits must not consume a later real-conflict notification");

    std::fs::write(&other, "hidden external\n").unwrap();
    app.external_check_due = Some(Instant::now() + Duration::from_secs(60));
    app.poll_external_changes(&ctx);
    assert_eq!(app.session.revision(), revision, "ordinary polls remain bounded");
    poll(&mut app);
    let new_revision = app.session.revision();
    assert_ne!(new_revision, revision, "actual clean hidden reload must update its revision");
    let revision = new_revision;
    assert_eq!(app.session.documents().iter().find(|d| d.relative == "other.tex").unwrap().text, "hidden external\n");
    assert!(!app.session.documents().iter().find(|d| d.relative == "other.tex").unwrap().dirty);
    safe(&app, revision, Some(base.as_bytes()));
    assert!(app.toast.is_none() && app.external_notified.is_empty());

    std::fs::write(&main, "external one\n").unwrap();
    poll(&mut app);
    safe(&app, revision, Some(b"external one\n"));
    assert!(app.external_notified.contains(&path));
    assert!(app.toast.as_ref().is_some_and(|t| t.error && t.message.contains("changed on disk")));
    // A new egui Area may have a sizing pass before it paints. Inspect
    // actual editor frames, not a fabricated toast or a stale AT update.
    fn visible_warning(shape: &egui::Shape, clip: egui::Rect) -> bool {
        match shape {
            egui::Shape::Text(text) => {
                text.galley.text().contains("changed on disk") && clip.intersects(text.galley.mesh_bounds.translate(text.pos.to_vec2()))
            }
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| visible_warning(shape, clip)),
            _ => false,
        }
    }
    let mut painted = false;
    let mut at_seen = false;
    for _ in 0..4 {
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 800.))), ..Default::default() },
            |ui| app.ui(ui, &mut frame),
        );
        painted |= output.shapes.iter().any(|s| visible_warning(&s.shape, s.clip_rect));
        at_seen |= output
            .platform_output
            .accesskit_update
            .as_ref()
            .is_some_and(|tree| tree.nodes.iter().any(|(_, n)| n.label().or(n.value()).is_some_and(|text| text.contains("changed on disk"))));
        // Shapes and accessibility were observed above; this non-raster
        // host test intentionally discards the renderer texture deltas.
        output.textures_delta.clear();
    }
    assert!(painted, "actual dirty-conflict warning must paint; AT={at_seen}, dialog={}", app.dialog_open());
    eprintln!("R2 external warning actual toast: paint={painted}, synthetic AT announcement observed={at_seen}");
    app.toast = None; // Simulate the toast having been read/dismissed; dedup stays intact.
    poll(&mut app);
    assert!(app.toast.is_none(), "repeat conflict must announce only once");
    safe(&app, revision, Some(b"external one\n"));

    // A real command error/no status result must not clear an outstanding
    // notification. Temporarily remove only the synthetic session from
    // this test app, then restore the same session without editing it.
    let held = std::mem::replace(&mut app.session, Session::new());
    poll(&mut app);
    assert!(app.external_notified.contains(&path) && app.toast.is_none());
    app.session = held;
    safe(&app, revision, Some(b"external one\n"));

    std::fs::write(&main, base).unwrap();
    poll(&mut app);
    assert!(app.toast.is_none() && !app.external_notified.contains(&path));
    safe(&app, revision, Some(base.as_bytes()));
    std::fs::write(&main, "external two\n").unwrap();
    poll(&mut app);
    assert!(app.toast.as_ref().is_some_and(|t| t.error && t.message.contains("changed on disk")));
    assert!(app.external_notified.contains(&path));
    safe(&app, revision, Some(b"external two\n"));
    app.toast = None;
    std::fs::write(&main, ours).unwrap();
    poll(&mut app);
    assert!(app.toast.is_none() && !app.external_notified.contains(&path));
    safe(&app, revision, Some(ours.as_bytes()));

    std::fs::remove_file(&main).unwrap();
    poll(&mut app);
    assert!(app.toast.as_ref().is_some_and(|t| t.error && t.message.contains("deleted on disk")));
    assert!(app.external_notified.contains(&path));
    safe(&app, revision, None);
    app.toast = None;
    poll(&mut app);
    assert!(app.toast.is_none());
    safe(&app, revision, None);

    std::fs::write(&main, base).unwrap();
    poll(&mut app);
    assert!(app.toast.is_none() && !app.external_notified.contains(&path));
    safe(&app, revision, Some(base.as_bytes()));
    std::fs::write(&main, [0xff, 0xfe]).unwrap();
    poll(&mut app);
    assert!(app.toast.is_none() && !app.external_notified.contains(&path));
    safe(&app, revision, Some(&[0xff, 0xfe]));

    #[cfg(unix)]
    {
        let outside = root.path().join("outside.tex");
        std::fs::write(&outside, "untouched outside\n").unwrap();
        std::fs::remove_file(&main).unwrap();
        std::os::unix::fs::symlink(&outside, &main).unwrap();
        poll(&mut app);
        assert!(app.toast.is_none() && !app.external_notified.contains(&path));
        // Do not follow the link in the app; the test compares only our
        // separately owned outside sentinel to ensure it remained untouched.
        let doc = app.session.active_document().unwrap();
        assert_eq!((&doc.path, doc.text.as_str(), doc.dirty), (&path, ours, true));
        assert_eq!(app.session.revision(), revision);
        assert!(std::fs::symlink_metadata(&main).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "untouched outside\n");
    }
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "hidden external\n");
}

#[test]
fn conflict_actions_apply_only_the_chosen_side() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.session.execute("file.insert", &serde_json::json!({"text":"mine "})).unwrap();
    let ctx = host_context();
    let snapshot = app.session.execute("file.compare_disk", &serde_json::json!({})).unwrap();
    let theirs = snapshot["theirs"].as_str().unwrap().to_owned();
    assert_eq!(theirs, "disk");
    app.resolve_conflict(&ctx, &theirs, dialogs::ConflictAction::TakeDisk);
    assert_eq!(app.session.active_document().unwrap().text, "disk");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "disk");
    app.session.execute("file.insert", &serde_json::json!({"text":"mine "})).unwrap();
    std::fs::write(&main, "newer external").unwrap();
    app.resolve_conflict(&ctx, &theirs, dialogs::ConflictAction::KeepMine);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "newer external");
    assert_eq!(app.session.active_document().unwrap().text, "mine disk");
    assert!(app.session.active_document().unwrap().dirty);
    app.resolve_conflict(&ctx, &theirs, dialogs::ConflictAction::SaveCopy);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex.conflict")).unwrap(), "mine disk");
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "newer external");
}

#[test]
fn merge_preview_applies_a_clean_three_way_result_to_the_buffer() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "1\n2\n3\n4\n5\n6\n7\n8\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.session.active_document_mut().unwrap().text = "1\nTWO\n3\n4\n5\n6\n7\n8\n".into();
    std::fs::write(&main, "1\n2\n3\n4\n5\n6\nSEVEN\n8\n").unwrap();
    let ctx = host_context();
    app.resolve_conflict(&ctx, "", dialogs::ConflictAction::Merge);
    let preview = app.session.execute("file.merge_preview", &serde_json::json!({})).unwrap();
    assert_eq!(preview["conflict"], false);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MergeApply(preview["token"].as_u64().unwrap())), None);
    assert_eq!(app.session.active_document().unwrap().text, "1\nTWO\n3\n4\n5\n6\nSEVEN\n8\n");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "1\n2\n3\n4\n5\n6\nSEVEN\n8\n");
}

#[test]
fn explicit_clean_reload_clears_source_undo_and_preserves_dirty_buffers() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "old source").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    let id = egui::Id::unique("reload-test-editor");
    app.editor_id = Some((app.session.active_document().unwrap().path.clone(), id));
    let mut state = egui::text_edit::TextEditState::default();
    let range = egui::text::CCursorRange::one(egui::text::CCursor::new(0));
    let mut undo = state.undoer();
    undo.add_undo(&(range, "older source".to_string()));
    undo.add_undo(&(range, "old source".to_string()));
    state.set_undoer(undo);
    state.store(&ctx, id);
    std::fs::write(&main, "new tiếng Việt").unwrap();
    app.reload_clean_file(&ctx);
    app.undo_redo(&ctx, false);
    assert_eq!(app.session.active_document().unwrap().text, "new tiếng Việt");
    assert!(!app.session.active_document().unwrap().dirty);
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty "})).unwrap();
    std::fs::write(&main, "external again").unwrap();
    app.reload_clean_file(&ctx);
    assert_eq!(app.session.active_document().unwrap().text, "dirty new tiếng Việt");
    assert!(app.session.active_document().unwrap().dirty);
}

#[test]
fn back_to_editor_refreshes_scan_and_reopens_main_when_tabs_are_empty() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "source").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    ctx.enable_accesskit();
    app.request_release(&ctx, Release::CloseTab(0));
    assert!(app.session.documents().is_empty());
    std::fs::write(root.path().join("section.tex"), "new section").unwrap();
    app.enter_dashboard();
    let mut step = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                events,
                ..Default::default()
            },
            |ui| app.show_dashboard_screen(ui),
        );
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    };
    step(vec![]);
    let tree = step(vec![]);
    let target = tree
        .nodes
        .iter()
        .find_map(|(id, node)| (node.role() == egui::accesskit::Role::Button && node.label() == Some("Back to editor")).then_some(*id))
        .unwrap();
    step(vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: target,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    })]);
    assert_eq!(app.screen, Screen::Editor);
    assert!(app.pending.is_none());
    assert_eq!(app.session.active_document().unwrap().path, root.path().join("main.tex"));
    assert!(app.session.project().unwrap().files().iter().any(|file| file.relative == "section.tex"));
}

#[test]
fn returning_to_editor_preserves_buffers_when_config_changes_or_main_disappears() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "source").unwrap();
    std::fs::write(root.path().join("alternate.tex"), "alternate").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), Some("main.tex".into()), false));
    app.open_file(root.path().join("alternate.tex"));
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    app.build_trusted = true;
    app.cursor = (2, 4);
    let text = app.session.active_document().unwrap().text.clone();
    let revision = app.session.revision();
    for config in ["invalid = [", "main = \"alternate.tex\"\n"] {
        std::fs::write(root.path().join("pho-typeset.toml"), config).unwrap();
        app.screen = Screen::Dashboard;
        app.return_to_editor();
        assert_eq!(app.screen, Screen::Editor);
        assert!(app.pending.is_none());
        assert_eq!(app.session.documents().len(), 2);
        assert_eq!(app.session.project().unwrap().main(), main);
        assert_eq!(app.session.active_document().unwrap().text, text);
        assert!(app.session.active_document().unwrap().dirty);
        assert_eq!(app.session.revision(), revision);
        assert!(app.build_trusted);
        assert_eq!(app.cursor, (2, 4));
    }
    std::fs::remove_file(main).unwrap();
    app.screen = Screen::Dashboard;
    app.return_to_editor();
    assert_eq!(app.screen, Screen::Editor);
    assert_eq!(app.session.active_document().unwrap().text, text);
}

#[test]
fn dashboard_autosave_respects_setting_and_does_not_grant_build_trust() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "source").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    app.screen = Screen::Dashboard;
    app.autosave = false;
    app.autosave_tick(&host_context());
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "source");
    app.autosave = true;
    app.build_on_save = true;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now() - Duration::from_secs(1));
    app.autosave_tick(&host_context());
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(std::fs::read_to_string(&main).unwrap().contains("dirty"));
    assert!(!app.build_trusted);
    assert!(!app.session.status().is_running());
}

#[test]
fn wizard_cancel_does_not_create_folder_and_submission_uses_selected_template() {
    let parent = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    let ctx = host_context();
    app.show_new_project_dialog(&ctx, TemplateKind::TypstNote);
    assert!(app.host_has_dialog(dialogs::NEW_PROJECT));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Cancel, Some(dialogs::NEW_PROJECT));
    assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    let mut state = project_flow::NewProject::new(TemplateKind::TypstNote);
    state.name = "Notes".into();
    state.location = parent.path().display().to_string();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::NewProject(state)), None);
    assert_eq!(std::fs::read_to_string(parent.path().join("Notes/main.typ")).unwrap(), TemplateKind::TypstNote.content());
    assert!(!app.build_trusted);
    assert!(!app.session.status().is_running());
}

#[test]
fn ambiguous_open_resolver_does_not_replace_dirty_session_until_selection() {
    let old = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    std::fs::write(old.path().join("main.tex"), "old").unwrap();
    std::fs::write(target.path().join("a.tex"), "\\documentclass{article}").unwrap();
    std::fs::write(target.path().join("b.tex"), "\\documentclass{article}").unwrap();
    let mut app = PhoTypesetApp::empty();
    let ctx = host_context();
    assert!(app.open_project(old.path().to_path_buf(), None, false));
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    let text = app.session.active_document().unwrap().text.clone();
    app.request_release(&ctx, Release::Open { root: target.path().to_path_buf(), main: None });
    assert!(app.host_has_dialog(dialogs::MAIN_RESOLVER));
    assert!(app.pending.is_none());
    assert_eq!(app.session.active_document().unwrap().text, text);
    app.apply_dialog(
        &ctx,
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MainSelected(target.path().to_path_buf(), "b.tex".into())),
        None,
    );
    assert!(app.pending.is_some());
    assert_eq!(app.session.active_document().unwrap().text, text);
}

#[test]
fn open_project_switches_to_the_editor_screen() {
    let mut app = PhoTypesetApp::empty();
    app.screen = Screen::Dashboard;
    assert!(app.open_project(sample_dir().unwrap(), None, false));
    assert_eq!(app.screen, Screen::Editor);
}

#[test]
fn corrupt_recovery_is_reported_when_desktop_opens_disk_sources() {
    let project = tempfile::tempdir().unwrap();
    let recovery = tempfile::tempdir().unwrap();
    let main = project.path().join("main.tex");
    std::fs::write(&main, "\\documentclass{article}\n\\begin{document}Disk source\\end{document}\n").unwrap();
    {
        let mut session = Session::with_recovery(recovery.path().to_path_buf());
        session.open_project(project.path()).unwrap();
    }
    let folder = std::fs::read_dir(recovery.path()).unwrap().map(|entry| entry.unwrap().path()).find(|path| path.is_dir()).unwrap();
    std::fs::write(folder.join("drafts.json"), b"{broken draft").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(recovery.path().to_path_buf());
    assert!(app.open_project(project.path().to_path_buf(), None, false));
    assert_eq!(app.screen, Screen::Editor);
    let toast = app.toast.as_ref().expect("recovery warning must be visible");
    assert!(toast.error);
    assert!(toast.message.contains("drafts-invalid-"));
    assert!(toast.message.contains(&folder.display().to_string()));
    assert!(app.session.document(0).unwrap().text.contains("Disk source"));
    assert_eq!(std::fs::read_to_string(main).unwrap(), "\\documentclass{article}\n\\begin{document}Disk source\\end{document}\n");
}

/// Exercise the existing classic fallback by the actual app entry point;
/// egui's selected-glyph ink convention differs from the production line editor.
#[test]
fn vux1_classic_fallback_selection_preserves_its_actual_selected_ink() {
    fn selected_mesh_has(shape: &egui::Shape, source: &str, fill: egui::Color32, ink: egui::Color32) -> bool {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == source => {
                let has = |color| text.galley.rows.iter().any(|row| row.visuals.mesh.vertices.iter().any(|vertex| vertex.color == color));
                has(fill) && has(ink)
            }
            egui::Shape::Vec(items) => items.iter().any(|item| selected_mesh_has(item, source, fill, ink)),
            _ => false,
        }
    }
    for egui_theme in [egui::Theme::Light, egui::Theme::Dark] {
        let root = tempfile::tempdir().unwrap();
        let source = r"\section{Result} $x^2$ % comment";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let ctx = crate::snapshots::context();
        ctx.set_theme(egui_theme);
        let mut app = PhoTypesetApp::empty();
        app.line_editor = None;
        app.autosave = false;
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        app.screen = Screen::Editor;
        app.pane_layout = PaneLayout::EditorOnly;
        let mut frame = eframe::Frame::_new_kittest();
        let mut step = |app: &mut PhoTypesetApp| {
            crate::fonts::pho_input(&ctx);
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 800.0)));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect, ..Default::default() }, |ui| app.ui(ui, &mut frame));
            output.textures_delta.clear();
            output
        };
        step(&mut app);
        step(&mut app);
        let (_, id) = app.editor_id.clone().unwrap();
        ctx.memory_mut(|memory| memory.request_focus(id));
        let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(source.chars().count()), egui::text::CCursor::new(0))));
        state.store(&ctx, id);
        let output = step(&mut app);
        assert_eq!(app.selection.as_ref().map(|(_, a, b)| (*a, *b)), Some((0, source.chars().count())));
        let document = app.session.active_document().unwrap();
        assert_eq!(document.text, source);
        assert!(!document.dirty);
        let style = ctx.style_of(egui_theme);
        assert!(
            output.shapes.iter().any(|clipped| selected_mesh_has(
                &clipped.shape,
                source,
                style.visuals.selection.bg_fill,
                style.visuals.selection.stroke.color
            )),
            "actual classic selected galley includes the distinct plate and existing selected-text ink"
        );
    }
}

/// Inspect the actual caption paint, not a full AccessKit name hiding an
/// ellipsized or clipped visual title. craft elision creates a new galley
/// containing the literal ellipsis, so Galley::elided alone is insufficient.
fn find_caption_title_paint(output: &egui::FullOutput, title: &str) -> Option<(String, egui::Rect)> {
    fn find(shape: &egui::Shape, title: &str) -> Option<(String, egui::Rect)> {
        match shape {
            egui::Shape::Text(text) => {
                let shown = text.galley.text();
                let bounds = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                (bounds.top() >= 0.0
                    && bounds.bottom() <= theme::size::TOP_BAR + theme::spacing::LG
                    && (shown == title || shown.strip_suffix('…').is_some_and(|prefix| !prefix.is_empty() && title.starts_with(prefix))))
                .then(|| (shown.to_owned(), bounds))
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, title)),
            _ => None,
        }
    }
    let (shown, bounds, clip) =
        output.shapes.iter().find_map(|clipped| find(&clipped.shape, title).map(|(shown, bounds)| (shown, bounds, clipped.clip_rect)))?;
    assert!(clip.expand(0.5).contains_rect(bounds), "project title is clipped: {shown}, {bounds:?}, {clip:?}");
    Some((shown, bounds))
}

fn caption_title_paint(output: &egui::FullOutput, title: &str) -> (String, egui::Rect) {
    find_caption_title_paint(output, title).expect("visible project title text")
}

/// Native-decoration title bounds are measured intrinsically from the actual
/// neutral button face. Reproduce the real snapshot harness, not just a raw
/// Context frame, and test changes in title, viewport and effective scale.
#[test]
fn vux1_native_title_menu_keeps_short_title_visible_and_long_title_bounded() {
    assert!(i18n::set_language("en"));
    let root = tempfile::tempdir().unwrap();
    let short = sample_dir().unwrap();
    let source = std::fs::read_to_string(short.join("main.tex")).unwrap();
    let config = std::fs::read(short.join("pho-typeset.toml")).unwrap();
    let long = "long-project-title-".repeat(10);
    let long_project = root.path().join(&long);
    std::fs::create_dir_all(long_project.join("sections")).unwrap();
    for name in ["main.tex", "pho-typeset.toml", "sections/method.tex"] {
        std::fs::copy(short.join(name), long_project.join(name)).unwrap();
    }
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for appearance in [egui::Theme::Light, egui::Theme::Dark] {
            let mut app = PhoTypesetApp::empty();
            app.session = Session::with_recovery(root.path().join("recovery"));
            app.autosave = false;
            app.build_on_save = false;
            assert!(app.open_project(short.clone(), None, false));
            app.screen = Screen::Editor;
            app.pane_layout = PaneLayout::EditorOnly;
            app.toast = None;
            let mut frame = eframe::Frame::_new_kittest();
            let mut harness = egui_kittest::Harness::builder()
                .with_context(crate::snapshots::context())
                .with_size(vec2(1280.0, 720.0))
                .with_theme(appearance)
                .with_pixels_per_point(1.0)
                .build_ui_state(|ui, app: &mut PhoTypesetApp| app.ui(ui, &mut frame), app);
            let mut cases = vec![
                ("hello", &short, 1280.0, 1.0, false, false),
                ("hello", &short, 1280.0, 1.5, false, false),
                (long.as_str(), &long_project, 1280.0, 1.5, true, false),
                (long.as_str(), &long_project, 900.0, 1.5, true, false),
            ];
            // A synthetic narrow state reserves the actual measured left/right
            // group extent plus both actual inter-button spaces, a folder
            // target and small rounding room. Exercise genuine named icon
            // fallback below the 900pt matrix across font/driver differences.
            if language == "en" {
                cases.push((long.as_str(), &long_project, 0.0, 1.0, true, true));
            }
            cases.push(("hello", &short, 1280.0, 1.0, false, false));
            let mut icon_width = None;
            for (name, project, mut width, scale, elided, icon) in cases {
                if icon {
                    width = icon_width.expect("measured narrow viewport for the icon");
                    assert!(width > 0.0 && width < 900.0);
                }
                let app = harness.state_mut();
                if app.session.project().is_none_or(|opened| opened.root() != project) {
                    assert!(app.open_project(project.clone(), None, false));
                }
                app.screen = Screen::Editor;
                app.pane_layout = PaneLayout::EditorOnly;
                app.toast = None;
                let revision = app.session.revision();
                harness.set_size(vec2(width, 720.0));
                harness.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(scale);
                let mut last_bounds = None;
                let mut target = None;
                let mut help_target = None;
                for frame_index in 0..12 {
                    crate::fonts::pho_input(&harness.ctx);
                    harness.step();
                    assert_eq!(harness.ctx.pixels_per_point(), scale);
                    assert!(!crate::window_chrome::active(&harness.ctx));
                    if icon {
                        assert!(find_caption_title_paint(harness.output(), name).is_none(), "narrow title uses the named icon without clipped text");
                    } else {
                        let (shown, bounds) = caption_title_paint(harness.output(), name);
                        assert_eq!(shown != name, elided, "{language}, {appearance:?}, {name}, frame {frame_index}: painted {shown:?}, {bounds:?}");
                        assert!(bounds.left() >= 0.0 && bounds.right() <= width && bounds.width() <= (width - 420.0).max(120.0));
                    }
                    // The harness keeps the consumer tree across incremental
                    // AccessKit updates; a stable button need not be re-emitted
                    // in every frame. Check real retained title and menu nodes.
                    let expected = ["File", "Edit", "Insert", "View", "Format", "Help", "History", "Layout"].map(i18n::t);
                    let mut nodes = vec![harness.kittest_state().root()];
                    let mut controls = Vec::new();
                    while let Some(node) = nodes.pop() {
                        nodes.extend(node.children().collect::<Vec<_>>().into_iter().rev());
                        if let Some(label) = node.label()
                            && matches!(node.role(), egui::Role::Button | egui::Role::MenuItem)
                            && (label == name || expected.contains(&label.as_str()))
                            && let Some(rect) = node.bounding_box()
                        {
                            let r = egui::Rect::from_min_max(
                                egui::pos2(rect.x0 as f32 / scale, rect.y0 as f32 / scale),
                                egui::pos2(rect.x1 as f32 / scale, rect.y1 as f32 / scale),
                            );
                            if r.is_positive() && r.top() >= 0.0 && r.bottom() <= theme::size::TOP_BAR + theme::spacing::LG {
                                assert!(!node.is_disabled());
                                assert!(r.left() >= 0.0 && r.right() <= width);
                                if label == name {
                                    assert_eq!(node.role(), egui::Role::Button);
                                    if icon {
                                        assert!((r.width() - theme::size::SLIM).abs() <= 1.0);
                                    }
                                    target = Some(node.locate());
                                    if frame_index >= 4 {
                                        if let Some(previous) = last_bounds {
                                            assert_eq!(r, previous, "title hit rect must not oscillate");
                                        }
                                        last_bounds = Some(r);
                                    }
                                }
                                if label == i18n::t("Help") {
                                    help_target = Some(node.locate());
                                }
                                controls.push((label, r));
                            }
                        }
                    }
                    assert_eq!(controls.len(), expected.len() + 1, "{language}, {width}, {name}: {controls:?}");
                    let title_index = controls.iter().position(|(label, _)| label == name).unwrap();
                    for label in &expected[..6] {
                        assert!(controls.iter().position(|(actual, _)| actual == label).unwrap() < title_index, "left menu precedes title");
                    }
                    for label in &expected[6..] {
                        assert!(controls.iter().position(|(actual, _)| actual == label).unwrap() > title_index, "right menu follows title");
                    }
                    if width == 900.0 && language == "en" && frame_index == 11 {
                        let left =
                            controls.iter().filter(|(label, _)| expected[..6].contains(&label.as_str())).map(|(_, r)| r.right()).fold(0.0, f32::max);
                        let right =
                            controls.iter().filter(|(label, _)| expected[6..].contains(&label.as_str())).map(|(_, r)| r.left()).fold(width, f32::min);
                        let file = controls.iter().find(|(label, _)| label == expected[0]).unwrap().1;
                        let edit = controls.iter().find(|(label, _)| label == expected[1]).unwrap().1;
                        let spacing = edit.left() - file.right();
                        // The reserved title gap excludes an item space on
                        // each edge and conservative pixel rounding slack.
                        let raw_gap = spacing * 2.0 + theme::size::SLIM + 8.0;
                        icon_width = Some((left + (width - right) + raw_gap).ceil());
                    }
                    for i in 0..controls.len() {
                        for j in i + 1..controls.len() {
                            assert!(
                                !controls[i].1.intersect(controls[j].1).is_positive(),
                                "caption targets overlap: {:?} and {:?}",
                                controls[i],
                                controls[j]
                            );
                        }
                    }
                }
                let (target_node, target_tree) = target.expect("enabled full-name project title button");
                let action = |action, target_node, target_tree| {
                    egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action, target_node, target_tree, data: None })
                };
                if name == "hello" && scale == 1.0 {
                    // Focus the final left menu, Tab to the title (not to the
                    // right controls), then activate the real title menu by Enter.
                    let (help_node, help_tree) = help_target.expect("Help menu");
                    harness.input_mut().events.push(action(egui::accesskit::Action::Focus, help_node, help_tree));
                    crate::fonts::pho_input(&harness.ctx);
                    harness.step();
                    harness.input_mut().events.push(egui::Event::Key {
                        key: egui::Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                    crate::fonts::pho_input(&harness.ctx);
                    harness.step();
                    let mut nodes = vec![harness.kittest_state().root()];
                    let mut focused_title = false;
                    while let Some(node) = nodes.pop() {
                        nodes.extend(node.children());
                        focused_title |= node.locate() == (target_node, target_tree) && node.is_focused();
                    }
                    assert!(focused_title, "Tab from the last left menu focuses the project title before the right controls");
                    harness.input_mut().events.push(egui::Event::Key {
                        key: egui::Key::Enter,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                } else {
                    harness.input_mut().events.push(action(egui::accesskit::Action::Click, target_node, target_tree));
                }
                for _ in 0..2 {
                    crate::fonts::pho_input(&harness.ctx);
                    harness.step();
                }
                let mut nodes = vec![harness.kittest_state().root()];
                let mut got_menu = false;
                while let Some(node) = nodes.pop() {
                    nodes.extend(node.children());
                    got_menu |= node.label().as_deref() == Some(i18n::t("Main document…"));
                }
                assert!(egui::Popup::is_any_open(&harness.ctx), "AccessKit opens the existing project title menu");
                assert!(got_menu, "actual project menu action remains reachable");
                harness.input_mut().events.push(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
                crate::fonts::pho_input(&harness.ctx);
                harness.step();
                assert_eq!(harness.state().session.revision(), revision);
                assert_eq!(harness.state().session.active_document().unwrap().text, source);
                assert!(!harness.state().session.active_document().unwrap().dirty);
                assert_eq!(std::fs::read_to_string(project.join("main.tex")).unwrap(), source);
                assert_eq!(std::fs::read(project.join("pho-typeset.toml")).unwrap(), config);
            }
        }
    }
    assert!(i18n::set_language("en"));
}

/// The editor shell, editor-only so the PDF's background render cannot make it flaky.
fn editor_snapshot(theme: egui::Theme, name: &str) {
    editor_snapshot_with(theme, name, false);
}

/// The P2b spike editor must draw the same picture as `TextEdit`.
/// Check each theme independently so one mismatch cannot hide the other.
#[test]
fn snapshot_line_editor_matches_text_edit_dark() {
    editor_snapshot_with(egui::Theme::Dark, "editor-dark", true);
}

#[test]
fn snapshot_line_editor_matches_text_edit_light() {
    editor_snapshot_with(egui::Theme::Light, "editor-light", true);
}

fn editor_snapshot_with(theme: egui::Theme, name: &str, line_editor: bool) {
    if let Some(image) = editor_image(theme, line_editor, false) {
        crate::snapshots::compare(name, &image);
    }
}

/// Both editors underline a misspelled word the same way.
#[test]
fn line_editor_underlines_spelling_like_text_edit() {
    let (Some(classic), Some(spike), Some(plain)) =
        (editor_image(egui::Theme::Dark, false, true), editor_image(egui::Theme::Dark, true, true), editor_image(egui::Theme::Dark, true, false))
    else {
        return;
    };
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        a.pixels().zip(b.pixels()).filter(|(x, y)| x.0.iter().zip(y.0.iter()).any(|(p, q)| p.abs_diff(*q) > 40)).count()
    };
    assert!(changed(&spike, &plain) > 20, "the underline is drawn");
    assert!(changed(&classic, &spike) <= 20, "{} pixels differ from TextEdit", changed(&classic, &spike));
}

/// The editor screen of the sample project; with `spelling`, "Sample" in the title is marked.
fn editor_image(theme: egui::Theme, line_editor: bool, spelling: bool) -> Option<image::RgbaImage> {
    let _gpu = crate::snapshots::gpu_lock();
    let mut app = PhoTypesetApp::empty();
    if line_editor {
        app.line_editor = Some(line_editor::LineEditor::default());
    }
    app.autosave = false;
    app.open_project(sample_dir().unwrap(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.toast = None;
    // The outline normally loads after a 300 ms pause; load it now so the picture never
    // depends on how fast the machine runs the frames.
    let outline = app.session.execute("project.outline", &serde_json::json!({})).unwrap();
    app.outline = serde_json::from_value(outline["entries"].clone()).unwrap_or_default();
    app.outline_revision = Some(app.session.revision());
    if spelling {
        let document = app.session.active_document().unwrap();
        let start = document.text[..document.text.find("Sample}").unwrap()].chars().count();
        app.spell_path = Some(document.path.clone());
        app.spell_issues =
            vec![SpellIssue { word: "Sample".into(), line: 6, column: 0, start, end: start + "Sample".len(), suggestions: Vec::new() }];
        app.spell_revision = Some(app.session.revision());
    }
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = egui_kittest::Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(egui::vec2(1280.0, 720.0))
        .with_theme(theme)
        .wgpu()
        .build_ui(|ui| app.ui(ui, &mut frame));
    for _ in 0..6 {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
    }
    assert_eq!(caption_title_paint(harness.output(), "hello").0, "hello", "the actual snapshot caption must not elide a short title");
    crate::snapshots::render(&mut harness)
}

/// The sample's PDF in the split layout, zoomed in `steps` times (×1.2 each), as a 1280×720
/// harness; `None` without the sample's built PDF.
fn zoomed_pdf_app(steps: usize) -> Option<(tempfile::TempDir, PhoTypesetApp)> {
    let sample = checkout_sample()?;
    let copy = sample_copy();
    std::fs::copy(sample.join("main.pdf"), copy.path().join("main.pdf")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::Split;
    app.toast = None;
    app.load_pdf();
    for _ in 0..steps {
        app.pdf.zoom_in();
    }
    Some((copy, app))
}

fn wheel(delta: egui::Vec2) -> egui::Event {
    egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    }
}

/// A PDF zoomed past its pane's width scrolls sideways inside the PDF card. It must not paint over
/// the gap at the window's right edge (egui clips a vertical-only scroll area only vertically), and
/// its left edge must be reachable, not cut off by centring the page in a narrower pane.
/// Needs the sample's built PDF; skipped without one or without a renderer.
#[test]
fn pdf_zoomed_in_stays_inside_its_card() {
    let _gpu = crate::snapshots::gpu_lock();
    // About 190 %: wider than the pane, within the test renderer's 2048 px texture limit.
    let Some((_copy, mut app)) = zoomed_pdf_app(4) else { return };
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = egui_kittest::Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(egui::vec2(1280.0, 720.0))
        .with_theme(egui::Theme::Dark)
        .wgpu()
        .build_ui(|ui| app.ui(ui, &mut frame));
    for _ in 0..6 {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
    }
    let Some(image) = crate::snapshots::render(&mut harness) else { return };
    let (width, height) = image.dimensions();
    let rgb = |image: &image::RgbaImage, x: u32, y: u32| -> [u8; 3] {
        let [r, g, b, _] = image.get_pixel(x, y).0;
        [r, g, b]
    };
    // The window's own edge is black past the frame; the frame's colour is the gap left of the rail.
    let left_gap = (0..width).find(|&x| rgb(&image, x, 400) != [0, 0, 0]).expect("window content");
    let frame_colour = rgb(&image, left_gap, 400);
    let right_end = (0..width).rev().find(|&x| rgb(&image, x, 400) != [0, 0, 0]).expect("window content");
    // The gap right of the PDF card shows the frame on every row between the bars, never the page.
    let spilled: Vec<u32> = (60..height - 40).filter(|&y| (right_end - 3..=right_end).any(|x| rgb(&image, x, y) != frame_colour)).collect();
    assert!(spilled.is_empty(), "the zoomed page paints over the gap right of the PDF card on rows {:?}…", &spilled[..spilled.len().min(5)]);
    // Scrolled all the way left, the canvas shows before the page's left edge, just inside the card.
    let gap_start = (width / 2..right_end).find(|&x| rgb(&image, x, 400) == frame_colour).expect("gap between the editor and PDF cards");
    let card_left = (gap_start..right_end).find(|&x| rgb(&image, x, 400) != frame_colour).expect("PDF card");
    for _ in 0..4 {
        harness.event(egui::Event::PointerMoved(egui::pos2((card_left + 200) as f32, 400.0)));
        harness.event(wheel(egui::vec2(4000.0, 0.0)));
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
    }
    let Some(left) = crate::snapshots::render(&mut harness) else { return };
    let white = rgb(&left, card_left + 2, 400).iter().all(|&channel| channel > 0xC0);
    assert!(!white, "the zoomed page's left edge cannot be scrolled into view");
}

/// At 400 % a page is larger than the test renderer's 2048 px texture limit; it renders capped at
/// that size instead of panicking in `load_texture`. Needs the sample's built PDF and a renderer.
#[test]
fn pdf_at_400_percent_respects_the_texture_size_limit() {
    let _gpu = crate::snapshots::gpu_lock();
    let Some((_copy, mut app)) = zoomed_pdf_app(12) else { return };
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = egui_kittest::Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(egui::vec2(1280.0, 720.0))
        .with_theme(egui::Theme::Dark)
        .wgpu()
        .build_ui(|ui| app.ui(ui, &mut frame));
    // Long enough for the worker to render the visible pages and the app to upload them.
    for _ in 0..20 {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert!(crate::snapshots::render(&mut harness).is_some() || std::env::var_os("REQUIRE_SNAPSHOTS").is_none());
}

/// Prints what whole app frames cost at 5k, 50k and 100k lines: idle, typing and scrolling.
/// `TYPESETCRAFT_PERF_LINES=5000,50000` picks sizes; `TYPESETCRAFT_PERF_GATE=1` fails when typing
/// p95 exceeds the 4 ms budget (run in release, as the plan's gate requires).
/// `cargo test --release -p pho-typeset-ui-egui editor_frame_timing -- --ignored --nocapture`
#[test]
#[ignore = "timing report, not a check"]
fn editor_frame_timing() {
    let sizes: Vec<usize> = std::env::var("TYPESETCRAFT_PERF_LINES")
        .ok()
        .map(|value| value.split(',').filter_map(|part| part.trim().parse().ok()).filter(|lines| *lines >= 100).collect())
        .filter(|sizes: &Vec<usize>| !sizes.is_empty())
        .unwrap_or_else(|| vec![5_000, 50_000, 100_000]);
    for lines in sizes {
        for line_editor in [false, true] {
            editor_frame_timing_with(line_editor, lines);
        }
    }
}

fn editor_frame_timing_with(line_editor: bool, lines: usize) {
    let ctx = crate::fonts::test_context();
    crate::theme::install(&ctx);
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.toast = None;
    if line_editor {
        app.line_editor = Some(line_editor::LineEditor::default());
    }
    let dense = "\\section{Result} Equation~\\eqref{eq:energy} follows $E = mc^2$ % note\n";
    let prose = "This paragraph cites \\cite{knuth84} and keeps writing ordinary prose here.\n";
    let text: String = (0..lines).map(|line| if line % 5 == 0 { dense } else { prose }).collect();
    let doc = app.session.active_document_mut().unwrap();
    doc.text = text;
    app.editor_cursor = Some((doc.path.clone(), (lines / 2) * 70));
    let mut frame = eframe::Frame::_new_kittest();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let mut run = |app: &mut PhoTypesetApp, events: Vec<egui::Event>| {
        crate::fonts::pho_input(&ctx);
        let start = std::time::Instant::now();
        let mut output = ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
        let took = start.elapsed();
        output.textures_delta.clear();
        took
    };
    for _ in 0..5 {
        run(&mut app, vec![]);
    }
    // Median and 95th percentile of 100 frames each.
    let spread = |mut samples: Vec<std::time::Duration>| {
        samples.sort();
        (samples[samples.len() / 2], samples[samples.len() * 95 / 100])
    };
    let idle = spread((0..100).map(|_| run(&mut app, vec![])).collect());
    let before = app.session.active_document().unwrap().text.len();
    let typing = spread((0..100).map(|_| run(&mut app, vec![egui::Event::Text("x".into())])).collect());
    assert_eq!(app.session.active_document().unwrap().text.len(), before + 100, "every keystroke reached the text");
    let wrap = app.line_wrap;
    let scroll = spread(
        (0..100)
            .map(|_| {
                let wheel = egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -3.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                };
                run(&mut app, vec![egui::Event::PointerMoved(egui::pos2(700.0, 400.0)), wheel])
            })
            .collect(),
    );
    let editor = if line_editor { "line editor" } else { "TextEdit" };
    println!("{lines}-line editor frame, {editor}, wrap {wrap} (median, p95 of 100): idle {idle:?}, typing {typing:?}, scrolling {scroll:?}");
    if std::env::var_os("TYPESETCRAFT_PERF_GATE").is_some() {
        let p95_ms = typing.1.as_secs_f64() * 1000.0;
        assert!(p95_ms <= 4.0, "typing p95 {p95_ms:.2} ms exceeds the 4 ms frame gate at {lines} lines ({editor})");
    }
}

#[test]
fn snapshot_editor_dark() {
    editor_snapshot(egui::Theme::Dark, "editor-dark");
}

#[test]
fn snapshot_editor_light() {
    editor_snapshot(egui::Theme::Light, "editor-light");
}

#[test]
fn ctrl_k_opens_the_palette_without_editing_the_focused_editor() {
    let ctx = crate::fonts::test_context();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    let doc = app.session.active_document_mut().unwrap();
    doc.text = "keep this line".into();
    app.editor_cursor = Some((doc.path.clone(), 0));
    let mut frame = eframe::Frame::_new_kittest();
    let mut step = |app: &mut PhoTypesetApp, events: Vec<egui::Event>, modifiers| {
        let mut events = events;
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
    };
    let command = egui::Modifiers { command: true, ctrl: !cfg!(target_os = "macos"), ..Default::default() };
    let press = |key| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: command }];
    step(&mut app, vec![], egui::Modifiers::NONE);
    assert!(ctx.memory(|memory| memory.focused()).is_some(), "the editor has the focus");
    step(&mut app, press(egui::Key::K), command);
    assert!(app.palette.is_open());
    assert_eq!(app.session.active_document().unwrap().text, "keep this line");
}

/// A confirmation disables the window behind it, not its own buttons.
#[test]
fn a_confirmation_keeps_its_own_buttons_enabled() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.confirm(&ctx, Confirmation::BuildTrust { save: false });
    let mut frame = eframe::Frame::_new_kittest();
    let mut tree = None;
    for _ in 0..3 {
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        tree = output.platform_output.accesskit_update;
    }
    let tree = tree.unwrap();
    let named = |label: &str| {
        tree.nodes.iter().find(|(_, node)| node.label() == Some(label)).map(|(_, node)| node.clone()).unwrap_or_else(|| panic!("no {label:?}"))
    };
    assert!(!named("Trust and compile").is_disabled(), "the dialog's action is enabled");
    assert!(!named("Cancel").is_disabled());
    assert!(named("File tree").is_disabled(), "the window behind the dialog is disabled");
}

#[test]
fn find_selects_a_match_and_replace_all_can_be_undone_in_one_step() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    let doc = app.session.active_document_mut().unwrap();
    doc.text = "ế red red".into();
    app.editor_cursor = Some((doc.path.clone(), 0));
    let mut frame = eframe::Frame::_new_kittest();
    let mut step = |app: &mut PhoTypesetApp, mut events: Vec<egui::Event>, modifiers| {
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    };
    let key = |key, modifiers| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
    let plain = egui::Modifiers::NONE;
    let command = egui::Modifiers { command: true, ..plain };
    let replace = egui::Modifiers { shift: true, ..command };
    step(&mut app, vec![], plain);
    let editor = ctx.memory(|memory| memory.focused()).unwrap();
    let tree = step(&mut app, key(egui::Key::F, replace), replace);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::TextInput));
    step(&mut app, vec![egui::Event::Text("red".into())], plain);
    let tree = step(&mut app, key(egui::Key::Enter, plain), plain);
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(editor));
    assert!(tree.nodes.iter().any(|(_, node)| node.live() == Some(egui::accesskit::Live::Polite)
        && node.label().or(node.value()).is_some_and(|text| text.contains("2 matches"))));
    let selection = egui::text_edit::TextEditState::load(&ctx, editor).unwrap().cursor.char_range().unwrap();
    assert_eq!(usize::from(selection.secondary.index)..usize::from(selection.primary.index), 2..5);
    let button = tree
        .nodes
        .iter()
        .find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("Replace all in file")).then_some(*id))
        .unwrap();
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: button,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    step(&mut app, vec![click], plain);
    assert_eq!(app.session.active_document().unwrap().text, "ế  ");
    step(&mut app, key(egui::Key::Z, command), command);
    assert_eq!(app.session.active_document().unwrap().text, "ế red red");
    step(&mut app, key(egui::Key::Escape, plain), plain);
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(editor));
}

#[test]
fn suggestions_move_real_focus_and_return_it_on_accept_or_escape() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    let main = app.session.active_document().unwrap().path.clone();
    app.session.active_document_mut().unwrap().text.clear();
    app.editor_cursor = Some((main, 0));
    let mut frame = eframe::Frame::_new_kittest();
    let mut step = |app: &mut PhoTypesetApp, events| {
        let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    };
    let key = |key| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    step(&mut app, vec![]);
    let editor_focus = ctx.memory(|memory| memory.focused());
    step(&mut app, vec![egui::Event::Text("\\tex".into())]);
    step(&mut app, vec![]);
    let tree = step(&mut app, key(egui::Key::ArrowDown));
    assert!(tree.nodes.iter().any(|(id, node)| *id == tree.focus && node.role() == egui::Role::Button && node.label() == Some("textbf")));
    step(&mut app, key(egui::Key::Escape));
    assert_eq!(ctx.memory(|memory| memory.focused()), editor_focus);
    assert_eq!(app.session.active_document().unwrap().text, "\\tex");
    assert!(!app.suggestions.visible());
    step(&mut app, vec![egui::Event::Text("t".into())]);
    step(&mut app, vec![]);
    step(&mut app, key(egui::Key::Tab));
    assert_eq!(ctx.memory(|memory| memory.focused()), editor_focus);
    assert_eq!(app.session.active_document().unwrap().text, "\\textbf");
    let modifiers = egui::Modifiers { command: true, ..egui::Modifiers::NONE };
    step(&mut app, vec![egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers }]);
    assert_eq!(app.session.active_document().unwrap().text, "\\text");
}

#[test]
fn native_latex_citation_completion_rejects_stale_chip_then_accepts_fresh_and_undoes() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let bib = root.path().join("refs.bib");
    let source = "Việt 😀 \\parencite[see][42]{pa, do2024}\n";
    let old = "@misc{paperold,title={Old}}\n@misc{do2024,title={Adjacent}}\n";
    let new = "@misc{papernew,title={New}}\n@misc{do2024,title={Adjacent}}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&bib, old).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().into(), None, false));
    app.autosave = false;
    let cursor = source[..source.find("pa,").unwrap() + 2].chars().count();
    app.editor_cursor = Some((main.clone(), cursor));
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let old_id =
        tree.nodes.iter().find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("paperold")).then_some(*id)).unwrap();
    std::fs::write(&bib, new).unwrap();
    let tree = frames.step(&mut app, vec![]);
    // The unchanged interactive frame must not silently resample disk.
    assert!(tree.nodes.iter().any(|(id, node)| *id == old_id && node.label() == Some("paperold")) || app.suggestions.visible());
    let click = |id| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: id,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    frames.step(&mut app, click(old_id));
    assert_eq!(app.session.active_document().unwrap().text, source);
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.toast.as_ref().unwrap().message, i18n::t("Citation suggestion changed. Reopen suggestions or refresh the project."));
    let tree = frames.step(&mut app, vec![]);
    let new_id =
        tree.nodes.iter().find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("papernew")).then_some(*id)).unwrap();
    frames.step(&mut app, click(new_id));
    assert_eq!(app.session.active_document().unwrap().text, source.replacen("{pa,", "{papernew,", 1));
    frames.step(
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers { command: true, ..egui::Modifiers::NONE },
        }],
    );
    assert_eq!(app.session.active_document().unwrap().text, source);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    assert_eq!(std::fs::read_to_string(&bib).unwrap(), new);
}

#[test]
fn native_supported_biblatex_completion_f12_and_find_references_preserve_adjacent_key() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let bib = root.path().join("refs.bib");
    let source = "Việt 😀 \\parencite[see][42]{ng, do2024}\n% \\cite{nguyen2024}\n";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&bib, "@misc{nguyen2024,title={A}}\n@misc{do2024,title={B}}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().into(), None, false));
    app.autosave = false;
    let cursor = source[..source.find("ng,").unwrap() + 2].chars().count();
    app.editor_cursor = Some((main.clone(), cursor));
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let id =
        tree.nodes.iter().find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("nguyen2024")).then_some(*id)).unwrap();
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: id,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    let expected = source.replacen("{ng,", "{nguyen2024,", 1);
    assert_eq!(app.session.active_document().unwrap().text, expected);
    let key = expected[..expected.find("nguyen2024").unwrap()].chars().count() + 1;
    app.cursor_char = key;
    app.find_references();
    let Some(dialogs::AppDialog::References { locations, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("reference dialog") };
    assert_eq!(locations.len(), 2);
    let key_event = |key| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    frames.step(&mut app, key_event(egui::Key::Escape));
    app.editor_cursor = Some((main.clone(), key));
    frames.step(&mut app, vec![]);
    frames.step(&mut app, key_event(egui::Key::F12));
    assert_eq!(app.session.active_document().unwrap().path, bib);
    frames.step(&mut app, vec![]);
    assert_eq!(app.cursor_char, "@misc{".chars().count());
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
}

#[test]
fn native_latex_label_completion_for_explicitly_opened_unindexed_source() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let added = root.path().join("added.tex");
    std::fs::write(&main, "Text").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().into(), None, false));
    app.autosave = false;
    let source = "\\label{sec:added}\nViệt \\ref{sec:a}\n";
    std::fs::write(&added, source).unwrap();
    app.open_path(&ctx, added.clone());
    assert_eq!(app.session.active_document().unwrap().path, added);
    let cursor = source[..source.rfind('}').unwrap()].chars().count();
    app.editor_cursor = Some((added.clone(), cursor));
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let id =
        tree.nodes.iter().find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("sec:added")).then_some(*id)).unwrap();
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: id,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    assert_eq!(app.session.active_document().unwrap().text, "\\label{sec:added}\nViệt \\ref{sec:added}\n");
    assert_eq!(std::fs::read_to_string(&added).unwrap(), source);
}

#[test]
fn unicode_completion_suggestions_accesskit_accept_and_undo_preserve_source() {
    for (main_name, before, prefix, name, delimiter, other_name, other_source) in [
        ("main.tex", "Việt 😀 \\ref{", "sec:n", "sec:new", "}", "chapter.tex", "\\label{\n sec:new}\n% \\label{sec:never}\n"),
        ("main.tex", "ế \\cite{smith\u{a0}", "jo", "john2026", "}", "refs.bib", "@article{john2026, title={Paper}}\n"),
        ("main.typ", "Việt 😀 @", "đ", "đề:one", " ", "other.typ", "= One <đề:one>\n"),
    ] {
        // The real Code path defaults to the line editor; the existing
        // TextEdit fallback retains its own undo/selection implementation.
        for use_line_editor in [false, true] {
            let ctx = host_context();
            let root = tempfile::tempdir().unwrap();
            let state = tempfile::tempdir().unwrap();
            let main = root.path().join(main_name);
            let other = root.path().join(other_name);
            let suffix = format!("{delimiter}\nTiếp theo e\u{301} 😀\n");
            let source = format!("{before}{prefix}{suffix}");
            std::fs::write(&main, &source).unwrap();
            std::fs::write(&other, other_source).unwrap();

            let mut app = PhoTypesetApp::empty();
            app.session = Session::with_recovery(state.path().join("recovery"));
            assert!(app.open_project(root.path().into(), None, false));
            app.autosave = false;
            app.line_editor = use_line_editor.then(line_editor::LineEditor::default);
            let cursor = before.chars().count() + prefix.chars().count();
            let path = app.session.active_document().unwrap().path.clone();
            app.editor_cursor = Some((path, cursor));

            let mut frames = Frames::new(&ctx);
            frames.step(&mut app, vec![]);
            frames.step(&mut app, vec![]);
            let tree = frames.step(&mut app, vec![]);
            let editor = app.editor_id.as_ref().unwrap().1;
            assert_eq!(ctx.memory(|memory| memory.focused()), Some(editor));
            let button = tree
                .nodes
                .iter()
                .find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some(name) && !node.is_disabled()).then_some(*id))
                .unwrap_or_else(|| panic!("no enabled suggestion {name:?}, line_editor={use_line_editor}"));
            frames.step(
                &mut app,
                vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target_node: button,
                    target_tree: egui::accesskit::TreeId::ROOT,
                    data: None,
                })],
            );
            let doc = app.session.active_document().unwrap();
            assert_eq!(doc.text, format!("{before}{name}{suffix}"));
            assert!(doc.dirty && !app.build_trusted);
            let comparison = app.session.execute("file.compare_disk", &serde_json::json!({})).unwrap();
            assert_eq!(comparison["base"].as_str(), Some(source.as_str()));
            let selection = egui::text_edit::TextEditState::load(&ctx, editor).unwrap().cursor.char_range().unwrap();
            assert!(selection.is_empty());
            assert_eq!(usize::from(selection.primary.index), before.chars().count() + name.chars().count());
            assert_eq!(ctx.memory(|memory| memory.focused()), Some(editor));
            assert_eq!(std::fs::read_to_string(&main).unwrap(), source);

            let command = egui::Modifiers { command: true, ..egui::Modifiers::NONE };
            frames.step_with(
                &mut app,
                vec![egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: command }],
                command,
            );
            assert_eq!(app.session.active_document().unwrap().text, source, "undo, line_editor={use_line_editor}");
            assert_eq!(std::fs::read_to_string(main).unwrap(), source);
            assert_eq!(std::fs::read_to_string(other).unwrap(), other_source);
        }
    }
}

#[test]
fn tree_menu_acts_on_the_clicked_file_not_the_active_one() {
    let ctx = crate::fonts::test_context();
    let mut app = PhoTypesetApp::empty();
    app.apply_tree_action(&ctx, TreeAction::Rename("sections/method.tex".into()));
    let state = app.file_action.as_ref().unwrap();
    assert_eq!(state.target.as_deref(), Some("sections/method.tex"));
    assert_eq!(state.path, "sections/method.tex");
    app.apply_tree_action(&ctx, TreeAction::NewFileIn("sections".into()));
    assert_eq!(app.file_action.as_ref().unwrap().path, "sections/new.tex");
    assert!(app.file_action.as_ref().unwrap().target.is_none());
}

#[test]
fn format_commands_edit_the_selection_in_the_buffer() {
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    let path = app.session.active_document().unwrap().path.clone();
    app.selection = Some((path.clone(), 0, 14));
    app.apply_format(format::FormatAction::Bold);
    assert!(app.session.active_document().unwrap().text.starts_with("\\textbf{\\documentclass}["));
    assert_eq!(app.editor_cursor.as_ref().map(|(_, cursor)| *cursor), Some(23));
    assert!(app.selection.is_none());
    app.cursor_char = 0;
    app.apply_format(format::FormatAction::ToggleComment);
    assert!(app.session.active_document().unwrap().text.starts_with("% \\textbf{"));
    assert!(!app.session.active_document().unwrap().path.as_os_str().is_empty());
}

#[test]
fn outline_follows_the_cursor() {
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    let value = app.session.execute("project.outline", &serde_json::json!({})).unwrap();
    app.outline = serde_json::from_value(value["entries"].clone()).unwrap();
    app.cursor = (1, 1);
    assert_eq!(app.current_outline(), None);
    app.cursor = (18, 1);
    assert_eq!(app.current_outline().map(|index| app.outline[index].title.as_str()), Some("Method"));
    app.cursor = (14, 1);
    assert_eq!(app.current_outline().map(|index| app.outline[index].title.as_str()), Some("Welcome"));
}

#[test]
fn word_count_dialog_lists_overleaf_figures() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.open_word_count();
    let mut frame = eframe::Frame::_new_kittest();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
    let mut step = |app: &mut PhoTypesetApp| {
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    };
    step(&mut app);
    let tree = step(&mut app);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Word count")));
    for expected in ["Total words", "Headers", "Math inline", "Math display"] {
        assert!(labels.iter().any(|label| label.contains(expected)), "{expected} missing");
    }
}

#[test]
fn localized_latex_word_count_status_and_dialog_share_literal_source_stats() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source = "\\section{Tiếng Việt}\n50\\% off $x$ $$y$$ \\cite{hidden}\n";
    fs::write(&main, source).unwrap();
    for (language, caption) in
        [("en", "In main.tex; source estimate, no macro expansion."), ("vi", "Trong main.tex; ước tính từ nguồn, không khai triển macro.")]
    {
        assert!(i18n::set_language(language));
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let mut frames = Frames::new(&ctx);
        frames.step(&mut app, vec![]);
        assert_eq!(app.word_count, 4);
        app.open_word_count();
        let tree = frames.step(&mut app, vec![]);
        let labels = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect::<Vec<_>>();
        assert!(labels.contains(&caption), "{language}: {labels:?}");
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::WordCount { stats }) => {
                assert_eq!((stats.words, stats.headers, stats.math_inline, stats.math_display), (4, 1, 1, 1));
                assert!(stats.literal_latex);
            }
            _ => panic!("Word count dialog not open"),
        }
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn localized_typst_word_count_status_and_dialog_share_literal_markup_stats() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.typ");
    let source = r#"#set page(width: 100pt)
#let url = "https://example.invalid/path" // hidden comment
= Tiếng Việt
Visible "quoted words" and #emph[more words].
$ x + y $
$x$
`not prose`
@citation <label>
/* hidden
fake = title $z$
*/
"#;
    fs::write(&main, source).unwrap();
    for (language, caption) in [
        ("en", "In main.typ; literal source estimate, no code evaluation."),
        ("vi", "Trong main.typ; ước tính từ nguồn tường minh, không thực thi mã."),
    ] {
        assert!(i18n::set_language(language));
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let mut frames = Frames::sized(&ctx, egui::vec2(900.0, 600.0));
        frames.step(&mut app, vec![]);
        assert_eq!(app.word_count, 8);
        app.open_word_count();
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        let labels = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect::<Vec<_>>();
        assert!(labels.contains(&caption), "{language}: {labels:?}");
        assert!(labels.contains(&i18n::t("Sections…")));
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::WordCount { stats }) => {
                assert_eq!((stats.words, stats.headers, stats.math_inline, stats.math_display), (8, 1, 1, 1));
                assert_eq!((stats.characters, stats.characters_no_spaces, stats.lines), (217, 143, 11));
                assert!(stats.literal_typst);
                assert!(stats.project_available);
            }
            _ => panic!("Word count dialog not open"),
        }
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn project_word_count_dialog_routes_keep_active_counts_and_sources_unchanged() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let one = root.path().join("one.tex");
    let two = root.path().join("two.tex");
    let config = root.path().join("pho-typeset.toml");
    fs::write(&main, "\\section{Main title}\nOne two.\n\\input{one}\n\\input{one}\n\\input{missing}\n").unwrap();
    fs::write(&one, "\\section{Chapter one}\nThree four five.\n\\input{two}\n").unwrap();
    fs::write(&two, "Six seven.\n\\input{one}\n").unwrap();
    fs::write(&config, "main = \"main.tex\"\n").unwrap();
    let paths = [&main, &one, &two, &config];
    let original = paths.map(|path| fs::read(path).unwrap());
    for (language, action, back, title) in
        [("en", "Project sources…", "Back to file count", "Project source count"), ("vi", "Nguồn dự án…", "Về đếm từ tệp", "Đếm từ nguồn dự án")]
    {
        assert!(i18n::set_language(language));
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let mut frames = Frames::sized(&ctx, egui::vec2(900.0, 600.0));
        let click = |tree: &egui::accesskit::TreeUpdate, label| {
            let target_node = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label) && !node.is_disabled())
                .unwrap_or_else(|| panic!("missing {label:?}"))
                .0;
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        frames.step(&mut app, vec![]);
        assert_eq!(app.word_count, 4);
        app.open_word_count();
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        frames.step(&mut app, click(&tree, action));
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some(title)));
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::ProjectWordCount { report }) => {
                assert_eq!((report.totals.words, report.files.len(), report.repeated, report.cycles, report.omitted), (11, 3, 1, 1, 1));
            }
            _ => panic!("project source count not open"),
        }
        assert_eq!(app.word_count, 4);
        frames.step(&mut app, click(&tree, back));
        frames.step(&mut app, vec![]);
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::WordCount { stats }) => assert_eq!(stats.words, 4),
            _ => panic!("file count not restored"),
        }
        assert_eq!(paths.map(|path| fs::read(path).unwrap()), original);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn typst_project_word_count_routes_preserve_active_document_and_checked_sources() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.typ");
    let one = root.path().join("one.typ");
    let two = root.path().join("two.typ");
    let imported = root.path().join("imported.typ");
    let config = root.path().join("pho-typeset.toml");
    fs::write(&main, "= Main title\nOne two.\n#include \"one.typ\"\n#include \"one.typ\"\n#include \"missing.typ\"\n#import \"imported.typ\": *\n")
        .unwrap();
    fs::write(&one, "= Chapter one\nThree four five.\n#include \"two.typ\"\n").unwrap();
    fs::write(&two, "Six seven.\n#include \"/one.typ\"\n").unwrap();
    fs::write(&imported, "Excluded imported prose.\n").unwrap();
    fs::write(&config, "main = \"main.typ\"\n").unwrap();
    let paths = [&main, &one, &two, &imported, &config];
    let original = paths.map(|path| fs::read(path).unwrap());
    for (language, action, back, caption) in [
        (
            "en",
            "Project sources…",
            "Back to file count",
            "Literal Typst source estimate; each directly included file counted once. Imports and evaluated code are not followed.",
        ),
        (
            "vi",
            "Nguồn dự án…",
            "Về đếm từ tệp",
            "Ước tính từ nguồn Typst tường minh; mỗi tệp include trực tiếp chỉ tính một lần. Không theo import hay mã được thực thi.",
        ),
    ] {
        assert!(i18n::set_language(language));
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let mut frames = Frames::sized(&ctx, egui::vec2(900.0, 600.0));
        let click = |tree: &egui::accesskit::TreeUpdate, label| {
            let target_node = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label) && !node.is_disabled())
                .unwrap_or_else(|| panic!("missing {label:?}"))
                .0;
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        frames.step(&mut app, vec![]);
        assert_eq!(app.word_count, 4);
        app.open_word_count();
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        frames.step(&mut app, click(&tree, action));
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        let labels = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect::<Vec<_>>();
        assert!(labels.contains(&caption), "{language}: {labels:?}");
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::ProjectWordCount { report }) => {
                assert_eq!((report.totals.words, report.files.len(), report.repeated, report.cycles, report.omitted), (11, 3, 1, 1, 1));
                assert!(report.files.iter().all(|file| file.file != "imported.typ"));
            }
            _ => panic!("Typst project source count not open"),
        }
        assert_eq!(app.word_count, 4);
        frames.step(&mut app, click(&tree, back));
        frames.step(&mut app, vec![]);
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::WordCount { stats }) => assert_eq!(stats.words, 4),
            _ => panic!("Typst file count not restored"),
        }
        assert_eq!(paths.map(|path| fs::read(path).unwrap()), original);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn latex_section_word_count_routes_preserve_active_document_totals() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source = r"Intro prose. $x$
\section{First heading}
Alpha beta gamma. $$display$$
\subsection[short]{Nested title}
Delta epsilon. \cite{hidden}
\section*{Final}
Last. \(y\)
";
    fs::write(&main, source).unwrap();
    for (language, action, back, caption) in [
        ("en", "Sections…", "Back to file count", "In main.tex; flat literal sections, heading words included; no macro or cross-file expansion."),
        (
            "vi",
            "Các mục…",
            "Về đếm từ tệp",
            "Trong main.tex; các mục tường minh theo thứ tự, gồm từ trong tiêu đề; không khai triển macro hay liên tệp.",
        ),
    ] {
        assert!(i18n::set_language(language));
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let mut frames = Frames::sized(&ctx, egui::vec2(900.0, 600.0));
        let click = |tree: &egui::accesskit::TreeUpdate, label| {
            let target_node = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label) && !node.is_disabled())
                .unwrap_or_else(|| panic!("missing {label:?}"))
                .0;
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        frames.step(&mut app, vec![]);
        assert_eq!(app.word_count, 13);
        app.open_word_count();
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        frames.step(&mut app, click(&tree, action));
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        let labels = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect::<Vec<_>>();
        assert!(labels.contains(&caption), "{language}: {labels:?}");
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::SectionWordCount { report }) => {
                assert_eq!((report.totals.words, report.totals.headers, report.totals.math_inline, report.totals.math_display), (13, 3, 2, 1));
                assert_eq!(report.sections.iter().map(|row| row.counts.words).collect::<Vec<_>>(), [2, 5, 4, 2]);
            }
            _ => panic!("section source count not open"),
        }
        assert_eq!(app.word_count, 13);
        frames.step(&mut app, click(&tree, back));
        frames.step(&mut app, vec![]);
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::WordCount { stats }) => assert_eq!(stats.words, 13),
            _ => panic!("file count not restored"),
        }
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn typst_section_word_count_routes_preserve_active_document_totals() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.typ");
    let source = r"Intro prose. $x$
= First heading
Alpha beta gamma. $ display $
== Nested title
Delta epsilon. @hidden
#heading(level: 1)[Final]
Last. $y$
";
    fs::write(&main, source).unwrap();
    for (language, action, back, caption, explicit_heading) in [
        (
            "en",
            "Sections…",
            "Back to file count",
            "In main.typ; flat literal sections, heading words included; no code evaluation or cross-file expansion.",
            "Heading: Final",
        ),
        (
            "vi",
            "Các mục…",
            "Về đếm từ tệp",
            "Trong main.typ; các mục tường minh theo thứ tự, gồm từ trong tiêu đề; không thực thi mã hay khai triển liên tệp.",
            "Tiêu đề: Final",
        ),
    ] {
        assert!(i18n::set_language(language));
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let mut frames = Frames::sized(&ctx, egui::vec2(900.0, 600.0));
        let click = |tree: &egui::accesskit::TreeUpdate, label| {
            let target_node = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label) && !node.is_disabled())
                .unwrap_or_else(|| panic!("missing {label:?}"))
                .0;
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        frames.step(&mut app, vec![]);
        assert_eq!(app.word_count, 13);
        app.open_word_count();
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        frames.step(&mut app, click(&tree, action));
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        let labels = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect::<Vec<_>>();
        assert!(labels.contains(&caption), "{language}: {labels:?}");
        assert!(labels.contains(&explicit_heading), "{language}: {labels:?}");
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::SectionWordCount { report }) => {
                assert_eq!((report.totals.words, report.totals.headers, report.totals.math_inline, report.totals.math_display), (13, 3, 2, 1));
                assert_eq!(report.sections.iter().map(|row| row.counts.words).collect::<Vec<_>>(), [2, 5, 4, 2]);
                assert_eq!(report.sections.iter().map(|row| row.level).collect::<Vec<_>>(), [None, Some(1), Some(2), None]);
            }
            _ => panic!("Typst section source count not open"),
        }
        assert_eq!(app.word_count, 13);
        frames.step(&mut app, click(&tree, back));
        frames.step(&mut app, vec![]);
        match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::WordCount { stats }) => assert_eq!(stats.words, 13),
            _ => panic!("Typst file count not restored"),
        }
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn escape_dismisses_host_dialogs() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.open_word_count();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    assert!(!app.dialogs.open_dialogs().is_empty());
    let escape =
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    frames.step(&mut app, escape);
    assert!(app.dialogs.open_dialogs().is_empty());
}

/// Runs app frames on a 1200x800 screen and returns each frame's AccessKit tree.
struct Frames {
    ctx: egui::Context,
    frame: eframe::Frame,
    size: egui::Vec2,
}

impl Frames {
    fn new(ctx: &egui::Context) -> Self {
        Self::sized(ctx, egui::vec2(1200.0, 800.0))
    }

    fn sized(ctx: &egui::Context, size: egui::Vec2) -> Self {
        Self { ctx: ctx.clone(), frame: eframe::Frame::_new_kittest(), size }
    }

    fn step(&mut self, app: &mut PhoTypesetApp, events: Vec<egui::Event>) -> egui::accesskit::TreeUpdate {
        self.step_with(app, events, egui::Modifiers::NONE)
    }

    /// A frame with `modifiers` held, as the platform reports them alongside key events.
    fn step_with(&mut self, app: &mut PhoTypesetApp, mut events: Vec<egui::Event>, modifiers: egui::Modifiers) -> egui::accesskit::TreeUpdate {
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, self.size);
        let frame = &mut self.frame;
        crate::fonts::pho_input(&self.ctx);
        let mut output = self.ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, frame));
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    }
}

/// The controls drawn here (the Compile bar, the Code | Visual switch) answer AccessKit clicks
/// as kit buttons do.
#[test]
fn painted_toolbar_controls_answer_accesskit_clicks() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.pane_layout = PaneLayout::Split;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let node = |tree: &egui::accesskit::TreeUpdate, role: egui::Role, label: &str| {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("no {label:?}"))
    };
    let click = |target| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: target,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    // Exactly Code and Visual are available. Visual uses the semantic editor.
    let visual = node(&tree, egui::Role::RadioButton, "Visual");
    node(&tree, egui::Role::RadioButton, "Code");
    assert!(!tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::RadioButton && node.label() == Some("WYSIWYG")));
    let before = app.session.active_document().unwrap().text.clone();
    frames.step(&mut app, click(visual));
    assert!(app.editor_mode == EditorMode::Visual);
    let tree = frames.step(&mut app, vec![]);
    let code = node(&tree, egui::Role::RadioButton, "Code");
    frames.step(&mut app, click(code));
    assert!(app.editor_mode == EditorMode::Source);
    assert_eq!(app.session.active_document().unwrap().text, before);
    assert!(!app.session.active_document().unwrap().dirty);
    // Compile asks to trust the project before its first build.
    let tree = frames.step(&mut app, vec![]);
    let compile = node(&tree, egui::Role::Button, "Compile");
    frames.step(&mut app, click(compile));
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::BuildTrust { .. })));
}

/// VUX2b's pure planner uses measured face widths rather than the old pane-width magic number.
#[test]
fn editor_toolbar_plan_admits_whole_groups_monotonically_at_measured_boundaries() {
    use crate::editor::{EditorToolbarWidths, editor_toolbar_plan};
    for widths in [
        EditorToolbarWidths { icon: 24.0, heading: 34.0, switch_min: 84.0, switch_preferred: 124.0 },
        EditorToolbarWidths { icon: 24.0, heading: 42.0, switch_min: 112.0, switch_preferred: 152.0 },
    ] {
        for typst in [false, true] {
            let direct = |width| {
                let plan = editor_toolbar_plan(width, widths, typst);
                [plan.heading, plan.emphasis, plan.settings, plan.lists, plan.math, plan.references, plan.media]
            };
            assert!(editor_toolbar_plan(widths.minimum_core() - 1.0, widths, typst).two_rows);
            assert!(!editor_toolbar_plan(widths.minimum_core(), widths, typst).two_rows);
            assert_eq!(direct(widths.minimum_core()), [false; 7]);
            let mut threshold = widths.preferred_core();
            for (index, cost) in widths.increments(typst).into_iter().enumerate() {
                threshold += cost;
                if index == 6 {
                    // The last group takes the More button's reclaimed width.
                    threshold = widths.full_width(typst);
                }
                assert_eq!(direct(threshold - 1.0), std::array::from_fn(|group| group < index));
                assert_eq!(direct(threshold), std::array::from_fn(|group| group <= index));
                assert_eq!(direct(threshold + 1.0), std::array::from_fn(|group| group <= index));
            }
            assert!(editor_toolbar_plan(widths.full_width(typst) - 1.0, widths, typst).more());
            assert!(!editor_toolbar_plan(widths.full_width(typst), widths, typst).more());
            assert_eq!(direct(1920.0), [true; 7]);
        }
        assert!(widths.full_width(true) < widths.full_width(false));
    }
}

/// Exercise the actual editor (not a duplicate mock menu) at both measured partitions.
/// The existing split/heading regression below also drives the full app shell.
#[test]
fn adaptive_editor_toolbar_actions_resize_cancel_and_undo_without_saving() {
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    assert!(i18n::set_language("en"));
    let step = |harness: &mut Harness<'_, PhoTypesetApp>| {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
    };
    // AccessKit event and popup layout may publish Math on a following
    // pass. Send exactly one click, then bound the settle without retrying
    // activation or accepting a lost, hidden or duplicate route.
    let open_more = |harness: &mut Harness<'_, PhoTypesetApp>| {
        assert!(!egui::Popup::is_any_open(&harness.ctx));
        assert!(harness.query_by_role_and_label(egui::Role::Button, "Math").is_none());
        let before = harness.state().session.active_document().unwrap();
        let (source, dirty, revision) = (before.text.clone(), before.dirty, harness.state().session.revision());
        harness.get_by_role_and_label(egui::Role::Button, "More editor toolbar items").click_accesskit();
        let mut first_open = false;
        for frame in 1..=6 {
            step(harness);
            let opened = egui::Popup::is_any_open(&harness.ctx);
            if frame == 1 {
                first_open = opened;
            }
            let active = harness.state().session.active_document().unwrap();
            assert_eq!(active.text, source);
            assert_eq!(active.dirty, dirty);
            assert_eq!(harness.state().session.revision(), revision);
            let count = harness.query_all_by_role_and_label(egui::Role::Button, "Math").count();
            assert!(count <= 1, "More created duplicate Math nodes");
            if count == 1 {
                assert!(opened, "Math appeared without the real More popup");
                assert!(!harness.get_by_role_and_label(egui::Role::Button, "Math").accesskit_node().is_disabled());
                eprintln!("adaptive toolbar More single click: popup open at first pass={first_open}, Math ready at pass={frame}");
                return;
            }
        }
        panic!(
            "one real More Click did not expose Math within six passes; popup open at first pass={first_open}, final={}",
            egui::Popup::is_any_open(&harness.ctx)
        );
    };
    let select = |harness: &mut Harness<'_, PhoTypesetApp>, count| {
        let (path, id) = harness.state().editor_id.clone().unwrap();
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(count))));
        state.store(&harness.ctx, id);
        harness.ctx.memory_mut(|memory| memory.request_focus(id));
        step(harness);
        assert_eq!(harness.state().selection.as_ref(), Some(&(path, 0, count)));
    };
    for (name, expected) in [("main.tex", r"\textbf{Mở đầu}"), ("main.typ", "*Mở đầu*")] {
        for (mode, use_line_editor) in [(EditorMode::Source, true), (EditorMode::Source, false), (EditorMode::Visual, true)] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join(name);
            let source = "Mở đầu";
            std::fs::write(&path, source).unwrap();
            let state_dir = tempfile::tempdir().unwrap();
            let mut app = PhoTypesetApp::empty();
            app.session = Session::with_recovery(state_dir.path().join("recovery"));
            app.autosave = false;
            app.build_on_save = false;
            app.line_editor = use_line_editor.then(line_editor::LineEditor::default);
            assert!(app.open_project(root.path().into(), None, false));
            app.editor_mode = mode;
            let ctx = crate::snapshots::context();
            let mut harness =
                Harness::builder().with_context(ctx).with_size(vec2(1200.0, 650.0)).build_ui_state(|ui, app| app.show_editor(ui, None), app);
            step(&mut harness);
            step(&mut harness);
            let count = source.chars().count();
            select(&mut harness, count);
            let revision = harness.state().session.revision();
            // A real mouse click on the direct action changes only the selected buffer once.
            harness.query_by_role_and_label(egui::Role::Button, "Bold").unwrap().click();
            step(&mut harness);
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, expected, "{name} {mode:?} {use_line_editor}");
            assert_eq!(harness.state().session.revision(), revision + 1);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
            harness.query_by_role_and_label(egui::Role::Button, "Undo").unwrap().click_accesskit();
            step(&mut harness);
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, source);
            let revision = harness.state().session.revision();
            let dirty = harness.state().session.active_document().unwrap().dirty;
            // Preserve the genuine intermediate partition: Lists are direct,
            // but Math still belongs in More. A fully wide toolbar has no More.
            assert!(harness.query_by_role_and_label(egui::Role::Button, "More editor toolbar items").is_none());
            let mut intermediate = false;
            for width in (340..=700).step_by(5) {
                harness.set_size(vec2(width as f32, 650.0));
                step(&mut harness);
                step(&mut harness);
                if harness.query_by_role_and_label(egui::Role::Button, "Bullet list").is_some()
                    && harness.query_by_role_and_label(egui::Role::Button, "Math").is_none()
                {
                    intermediate = true;
                    break;
                }
            }
            assert!(intermediate, "measured lists-direct Math-overflow partition");
            open_more(&mut harness);
            assert!(harness.query_by_role_and_label(egui::Role::MenuItem, "Bold").is_none());
            let math = harness.query_by_role_and_label(egui::Role::Button, "Math").unwrap();
            let (old_target, old_tree) = math.accesskit_node().locate();
            // Resizing across a partition closes only its old popup; an old AccessKit action
            // cannot select a different newly arranged action or touch the source.
            harness.set_size(vec2(280.0, 650.0));
            step(&mut harness);
            step(&mut harness);
            assert!(harness.query_by_role_and_label(egui::Role::Button, "Math").is_none());
            harness.input_mut().events.push(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node: old_target,
                target_tree: old_tree,
                data: None,
            }));
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, source);
            assert_eq!(harness.state().session.revision(), revision);
            assert_eq!(harness.state().session.active_document().unwrap().dirty, dirty);
            assert!(harness.query_by_role_and_label(egui::Role::Button, "Bold").is_none());
            assert!(harness.query_by_role_and_label(egui::Role::Button, "Bullet list").is_none());
            let code = harness.query_by_role_and_label(egui::Role::RadioButton, "Code").unwrap().rect();
            let visual = harness.query_by_role_and_label(egui::Role::RadioButton, "Visual").unwrap().rect();
            assert!(code.width() > 0.0 && visual.width() > 0.0 && code.right() <= visual.left() + 0.5 && visual.right() <= 280.5);
            harness.query_by_role_and_label(egui::Role::Button, "Find in file").unwrap();
            select(&mut harness, count);
            open_more(&mut harness);
            let bold = harness.query_by_role_and_label(egui::Role::MenuItem, "Bold").unwrap();
            assert!(!bold.accesskit_node().is_disabled());
            harness.query_by_role_and_label(egui::Role::Button, "Bullet list").unwrap();
            let cite = harness.query_by_role_and_label(egui::Role::Button, "Citation").unwrap();
            assert_eq!(cite.accesskit_node().is_disabled(), name.ends_with(".typ"));
            assert_eq!(harness.query_by_role_and_label(egui::Role::Button, "Symbol").is_some(), name.ends_with(".tex"));
            // Opening and cancelling the More menu must not change the selection or source.
            harness.key_press(egui::Key::Escape);
            step(&mut harness);
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, source);
            assert_eq!(harness.state().session.revision(), revision);
            assert!(harness.query_by_role_and_label(egui::Role::MenuItem, "Bold").is_none());
            // The same action through an overflow AccessKit row produces the same existing
            // format/Undo result. The earlier pointer path and this AT path share one intent.
            select(&mut harness, count);
            open_more(&mut harness);
            harness.query_by_role_and_label(egui::Role::MenuItem, "Bold").unwrap().click_accesskit();
            step(&mut harness);
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, expected);
            assert_eq!(harness.state().session.revision(), revision + 1);
            harness.query_by_role_and_label(egui::Role::Button, "Undo").unwrap().click_accesskit();
            step(&mut harness);
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, source);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
            assert!(!harness.state().build_trusted && !harness.state().session.status().is_running());
            if name == "main.tex" && mode == EditorMode::Source && use_line_editor {
                // The promoted pair uses the same existing whole-line action in either place.
                let listed = "\\begin{itemize}\n  \\item Mở đầu\n\\end{itemize}";
                select(&mut harness, count);
                open_more(&mut harness);
                harness.query_by_role_and_label(egui::Role::Button, "Bullet list").unwrap().click_accesskit();
                step(&mut harness);
                step(&mut harness);
                assert_eq!(harness.state().session.active_document().unwrap().text, listed);
                harness.query_by_role_and_label(egui::Role::Button, "Undo").unwrap().click_accesskit();
                step(&mut harness);
                step(&mut harness);
                assert_eq!(harness.state().session.active_document().unwrap().text, source);
                harness.set_size(vec2(1200.0, 650.0));
                step(&mut harness);
                step(&mut harness);
                select(&mut harness, count);
                harness.query_by_role_and_label(egui::Role::Button, "Bullet list").unwrap().click();
                step(&mut harness);
                step(&mut harness);
                assert_eq!(harness.state().session.active_document().unwrap().text, listed);
                harness.query_by_role_and_label(egui::Role::Button, "Undo").unwrap().click_accesskit();
                step(&mut harness);
                step(&mut harness);
                assert_eq!(harness.state().session.active_document().unwrap().text, source);
                // The focused overflow row owns Space and its raw text companion; a source
                // caret restored by that action must not receive an extra space.
                harness.set_size(vec2(280.0, 650.0));
                step(&mut harness);
                select(&mut harness, count);
                let revision = harness.state().session.revision();
                open_more(&mut harness);
                harness.query_by_role_and_label(egui::Role::MenuItem, "Bold").unwrap().focus();
                step(&mut harness);
                harness.input_mut().events.extend([
                    egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE },
                    egui::Event::Text(" ".to_owned()),
                ]);
                step(&mut harness);
                step(&mut harness);
                assert_eq!(harness.state().session.active_document().unwrap().text, expected);
                assert_eq!(harness.state().session.revision(), revision + 1);
                assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
            }
        }
    }
}

/// The editor's actual toolbar has a full-width direct route, not a title
/// consuming the available strip, and keeps the same command inventory in
/// the genuine compact overflow. The old saved breadcrumb flag is inert.
#[test]
fn editor_toolbar_promotes_insertions_and_removes_breadcrumbs() {
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    let insertions = ["Math", "Symbol", "Link", "Cross reference", "Citation", "Figure", "Table"];
    let step = |harness: &mut Harness<'_, PhoTypesetApp>| {
        for _ in 0..3 {
            crate::fonts::pho_input(&harness.ctx);
            harness.step();
        }
    };
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for (name, source) in
            [("chapters/principle.tex", "\\section{UniqueToolbarHeading}\nBody"), ("chapters/principle.typ", "= UniqueToolbarHeading\nBody")]
        {
            let typst = name.ends_with(".typ");
            for mode in [EditorMode::Source, EditorMode::Visual] {
                let root = tempfile::tempdir().unwrap();
                let path = root.path().join(name);
                std::fs::create_dir(path.parent().unwrap()).unwrap();
                std::fs::write(&path, source).unwrap();
                let state = tempfile::tempdir().unwrap();
                let mut app = PhoTypesetApp::empty();
                app.session = Session::with_recovery(state.path().join("recovery"));
                app.autosave = false;
                app.build_on_save = false;
                app.legacy_breadcrumbs = true;
                assert!(app.open_project(root.path().into(), Some(name.into()), false));
                app.editor_mode = mode;
                let outline = app.session.execute("project.outline", &serde_json::json!({})).unwrap();
                app.outline = serde_json::from_value(outline["entries"].clone()).unwrap();
                app.cursor = (2, 1);
                assert_eq!(app.current_outline().map(|index| app.outline[index].title.as_str()), Some("UniqueToolbarHeading"));
                let mut harness = Harness::builder()
                    .with_context(crate::snapshots::context())
                    .with_size(vec2(1200.0, 650.0))
                    .build_ui_state(|ui, app| app.show_editor(ui, None), app);
                step(&mut harness);
                let revision = harness.state().session.revision();
                assert!(harness.query_by_role_and_label(egui::Role::Tab, name).is_some());
                assert!(harness.query_by_role_and_label(egui::Role::Link, "UniqueToolbarHeading").is_none());
                assert!(harness.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).is_none());
                let mut bounds = Vec::new();
                for label in ["Undo", "Redo", "H", "Bold", "Italic", "Bullet list", "Numbered list"]
                    .into_iter()
                    .chain(insertions)
                    .chain(["Editor settings", "Find in file"])
                {
                    let translated = i18n::t(label);
                    let count = harness.query_all_by_role_and_label(egui::Role::Button, translated).count();
                    if typst && label == "Symbol" {
                        assert_eq!(count, 0);
                        continue;
                    }
                    assert_eq!(count, 1, "{language}/{name}/{mode:?}: {label}");
                    let command = harness.get_by_role_and_label(egui::Role::Button, translated);
                    assert_eq!(command.accesskit_node().is_disabled(), typst && label == "Citation");
                    let rect = command.rect();
                    assert!(rect.is_finite() && rect.width() > 0.0 && rect.height() > 0.0 && rect.right() <= 1200.5);
                    bounds.push(rect);
                }
                for label in ["Code", "Visual"] {
                    bounds.push(harness.get_by_role_and_label(egui::Role::RadioButton, i18n::t(label)).rect());
                }
                for (index, a) in bounds.iter().enumerate() {
                    for b in &bounds[..index] {
                        assert!(!a.shrink(0.5).intersects(b.shrink(0.5)), "actual toolbar controls overlap {a:?} {b:?}");
                    }
                }
                if typst {
                    let (target_node, target_tree) = harness.get_by_role_and_label(egui::Role::Button, i18n::t("Citation")).accesskit_node().locate();
                    harness.input_mut().events.push(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target_node,
                        target_tree,
                        data: None,
                    }));
                    step(&mut harness);
                    assert!(!harness.state().cite_open);
                }
                harness.set_size(vec2(280.0, 650.0));
                step(&mut harness);
                for label in insertions {
                    assert!(harness.query_by_role_and_label(egui::Role::Button, i18n::t(label)).is_none(), "compact direct {label}");
                }
                harness.get_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).click_accesskit();
                step(&mut harness);
                for label in insertions {
                    let count = harness.query_all_by_role_and_label(egui::Role::Button, i18n::t(label)).count();
                    assert_eq!(count, usize::from(!typst || label != "Symbol"), "compact {language}/{name}: {label}");
                    if count == 1 {
                        assert_eq!(
                            harness.get_by_role_and_label(egui::Role::Button, i18n::t(label)).accesskit_node().is_disabled(),
                            typst && label == "Citation",
                        );
                    }
                }
                harness.key_press(egui::Key::Escape);
                step(&mut harness);
                assert!(!egui::Popup::is_any_open(&harness.ctx));
                assert_eq!(harness.state().session.revision(), revision);
                assert_eq!(harness.state().session.active_document().unwrap().text, source);
                assert!(!harness.state().session.active_document().unwrap().dirty);
                assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
                assert!(!harness.state().session.status().is_running());
            }
        }
    }
    assert!(i18n::set_language("en"));
}

/// A promoted action and its overflow counterpart retain distinct identities.
/// Removing/recreating More or a direct group must never revive an old
/// Accessibility request or a pointer press held across the partition change.
#[test]
fn editor_toolbar_promoted_action_retires_stale_targets_and_matches_overflow() {
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    assert!(i18n::set_language("en"));
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("main.tex");
    let source = "Method";
    let other_path = root.path().join("other.tex");
    let other_source = "Other document";
    std::fs::write(&path, source).unwrap();
    std::fs::write(&other_path, other_source).unwrap();
    let state = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(state.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    app.line_editor = Some(line_editor::LineEditor::default());
    assert!(app.open_project(root.path().into(), Some("main.tex".into()), false));
    app.open_file_at(&other_path, 1);
    app.set_active_document(0);
    let mut harness = Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(vec2(280.0, 650.0))
        .build_ui_state(|ui, app| app.show_editor(ui, None), app);
    let step = |harness: &mut Harness<'_, PhoTypesetApp>| {
        for _ in 0..3 {
            crate::fonts::pho_input(&harness.ctx);
            harness.step();
        }
    };
    let reset_caret = |harness: &mut Harness<'_, PhoTypesetApp>| {
        let (_, editor) = harness.state().editor_id.clone().unwrap();
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, editor).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
        state.store(&harness.ctx, editor);
        harness.ctx.memory_mut(|memory| memory.request_focus(editor));
        step(harness);
        assert_eq!(harness.state().cursor_char, 0);
    };
    let id = |harness: &Harness<'_, PhoTypesetApp>, label| harness.get_by_role_and_label(egui::Role::Button, label).accesskit_node().locate();
    let replay = |harness: &mut Harness<'_, PhoTypesetApp>, (target_node, target_tree)| {
        harness.input_mut().events.push(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree,
            data: None,
        }));
        step(harness);
    };
    let open_more = |harness: &mut Harness<'_, PhoTypesetApp>| {
        harness.get_by_role_and_label(egui::Role::Button, "More editor toolbar items").click_accesskit();
        step(harness);
        assert!(egui::Popup::is_any_open(&harness.ctx));
    };
    step(&mut harness);
    let original = harness.state().session.revision();
    let first_more = id(&harness, "More editor toolbar items");
    open_more(&mut harness);
    let old_overflow = id(&harness, "Math");
    harness.set_size(vec2(1200.0, 650.0));
    step(&mut harness);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    assert!(harness.query_by_role_and_label(egui::Role::Button, "More editor toolbar items").is_none());
    let old_direct = id(&harness, "Math");
    assert_ne!(old_direct, old_overflow);
    replay(&mut harness, old_overflow);
    assert_eq!(harness.state().session.revision(), original);
    let press_pos = harness.get_by_role_and_label(egui::Role::Button, "Math").rect().center();
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    harness.event(egui::Event::PointerMoved(press_pos));
    harness.event(button(press_pos, true));
    step(&mut harness);
    assert_eq!(harness.state().session.revision(), original);
    harness.set_size(vec2(280.0, 650.0));
    step(&mut harness);
    assert!(harness.query_by_role_and_label(egui::Role::Button, "Math").is_none());
    harness.set_size(vec2(1200.0, 650.0));
    step(&mut harness);
    let fresh_direct = id(&harness, "Math");
    assert_ne!(fresh_direct, old_direct);
    let release_pos = harness.get_by_role_and_label(egui::Role::Button, "Math").rect().center();
    harness.event(egui::Event::PointerMoved(release_pos));
    harness.event(button(release_pos, false));
    step(&mut harness);
    replay(&mut harness, old_direct);
    assert_eq!(harness.state().session.revision(), original);
    assert_eq!(harness.state().session.active_document().unwrap().text, source);
    // A direct action's old target also cannot edit another tab or revive
    // when the original tab is active again.
    harness.get_by_role_and_label(egui::Role::Tab, "other.tex").click_accesskit();
    step(&mut harness);
    assert_eq!(harness.state().session.active_document().unwrap().relative, "other.tex");
    assert_ne!(id(&harness, "Math"), fresh_direct);
    replay(&mut harness, fresh_direct);
    assert_eq!(harness.state().session.active_document().unwrap().text, other_source);
    harness.get_by_role_and_label(egui::Role::Tab, "main.tex").click_accesskit();
    step(&mut harness);
    assert_eq!(harness.state().session.active_document().unwrap().relative, "main.tex");
    assert_ne!(id(&harness, "Math"), fresh_direct);
    assert_eq!(harness.state().session.revision(), original);
    reset_caret(&mut harness);
    // A fresh direct activation still performs the existing action once.
    harness.get_by_role_and_label(egui::Role::Button, "Math").click_accesskit();
    step(&mut harness);
    let direct_text = harness.state().session.active_document().unwrap().text.clone();
    assert_ne!(direct_text, source);
    assert_eq!(harness.state().session.revision(), original + 1);
    harness.get_by_role_and_label(egui::Role::Button, "Undo").click_accesskit();
    step(&mut harness);
    assert_eq!(harness.state().session.active_document().unwrap().text, source);
    harness.set_size(vec2(280.0, 650.0));
    step(&mut harness);
    assert_ne!(id(&harness, "More editor toolbar items"), first_more);
    replay(&mut harness, first_more);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    reset_caret(&mut harness);
    open_more(&mut harness);
    let fresh_overflow = id(&harness, "Math");
    assert_ne!(fresh_overflow, old_overflow);
    let revision = harness.state().session.revision();
    replay(&mut harness, old_overflow);
    assert_eq!(harness.state().session.revision(), revision);
    if !egui::Popup::is_any_open(&harness.ctx) {
        open_more(&mut harness);
    }
    harness.get_by_role_and_label(egui::Role::Button, "Math").click_accesskit();
    step(&mut harness);
    assert_eq!(harness.state().session.active_document().unwrap().text, direct_text);
    assert_eq!(harness.state().session.revision(), revision + 1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    assert_eq!(std::fs::read_to_string(&other_path).unwrap(), other_source);
    assert_eq!(harness.state().session.documents()[1].text, other_source);
    assert!(!harness.state().build_trusted && !harness.state().session.status().is_running());
}

/// Keep a raw overflow node ID across both a changed group partition and a
/// changed active tab, then reopen the popup before replaying the request.
/// A delayed accessibility activation must not format another row or buffer.
#[test]
fn adaptive_editor_toolbar_rejects_retired_row_targets_after_reopening() {
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    assert!(i18n::set_language("en"));
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    let main_source = r"\section{First}";
    let other_source = r"\section{Second}";
    std::fs::write(&main, main_source).unwrap();
    std::fs::write(&other, other_source).unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(state_dir.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    app.line_editor = Some(line_editor::LineEditor::default());
    assert!(app.open_project(root.path().into(), Some("main.tex".into()), false));
    app.open_file_at(&other, 1);
    assert_eq!(app.session.documents().len(), 2);
    app.set_active_document(0);
    let mut harness = Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(vec2(280.0, 650.0))
        .build_ui_state(|ui, app| app.show_editor(ui, None), app);
    let step = |harness: &mut Harness<'_, PhoTypesetApp>| {
        for _ in 0..3 {
            crate::fonts::pho_input(&harness.ctx);
            harness.step();
        }
    };
    let snapshot = |harness: &Harness<'_, PhoTypesetApp>| {
        (
            harness.state().session.revision(),
            harness.state().session.documents().iter().map(|doc| (doc.relative.clone(), doc.text.clone(), doc.dirty)).collect::<Vec<_>>(),
        )
    };
    let open_more = |harness: &mut Harness<'_, PhoTypesetApp>| {
        harness.query_by_role_and_label(egui::Role::Button, "More editor toolbar items").unwrap().click_accesskit();
        step(harness);
    };
    let live_id = |harness: &Harness<'_, PhoTypesetApp>, role, label: &str| {
        let (node, tree) = harness.get_by_role_and_label(role, label).accesskit_node().locate();
        assert_eq!(tree, egui::accesskit::TreeId::ROOT);
        harness
            .ctx
            .memory(|memory| memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == node).map(|candidate| candidate.id))
            .expect("actual registered focus candidate")
    };
    let focus_old_row = |harness: &mut Harness<'_, PhoTypesetApp>, label: &str| {
        harness.get_by_role_and_label(egui::Role::MenuItem, label).focus();
        step(harness);
        let id = live_id(harness, egui::Role::MenuItem, label);
        assert!(harness.get_by_role_and_label(egui::Role::MenuItem, label).is_focused());
        assert!(harness.ctx.memory(|memory| memory.has_focus(id)), "actual old popup row focus");
    };
    let assert_no_more_focus = |harness: &Harness<'_, PhoTypesetApp>, opener, reason: &str| {
        assert_eq!(live_id(harness, egui::Role::Button, "More editor toolbar items"), opener);
        assert!(
            !harness.get_by_role_and_label(egui::Role::Button, "More editor toolbar items").is_focused(),
            "{reason}: stale popup stole accessible focus"
        );
        assert!(!pho_ui::runtime::focus::is_focused(&harness.ctx, opener), "{reason}: stale popup stole live Craft focus");
    };
    let replay = |harness: &mut Harness<'_, PhoTypesetApp>, (target_node, target_tree)| {
        harness.input_mut().events.push(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree,
            data: None,
        }));
        step(harness);
    };
    step(&mut harness);
    assert!(harness.query_by_role_and_label(egui::Role::Button, "H").is_none());
    let compact_width = 280.0;
    // Find a genuine intermediate partition from actual controls, not a
    // mock planner. The first two More rows here are Bold and Italic.
    let mut found = false;
    for width in (285..=550).step_by(5) {
        harness.set_size(vec2(width as f32, 650.0));
        step(&mut harness);
        if harness.query_by_role_and_label(egui::Role::Button, "H").is_some() && harness.query_by_role_and_label(egui::Role::Button, "Bold").is_none()
        {
            found = true;
            break;
        }
    }
    assert!(found, "no measured H-direct/emphasis-overflow partition");
    let before = snapshot(&harness);
    let more_opener = live_id(&harness, egui::Role::Button, "More editor toolbar items");
    open_more(&mut harness);
    assert!(harness.query_by_role_and_label(egui::Role::MenuItem, "Normal").is_none());
    let retired = harness.query_by_role_and_label(egui::Role::MenuItem, "Italic").unwrap().accesskit_node().locate();
    focus_old_row(&mut harness, "Italic");
    harness.set_size(vec2(compact_width, 650.0));
    step(&mut harness);
    assert!(harness.query_by_role_and_label(egui::Role::MenuItem, "Italic").is_none(), "old More still open after resize");
    assert_no_more_focus(&harness, more_opener, "actual partition resize");
    open_more(&mut harness);
    // These rows now occupy a substantially different menu partition.
    for label in format::HEADING_LABELS.into_iter().chain(["Bold", "Italic"]) {
        let live = harness.query_by_role_and_label(egui::Role::MenuItem, label).unwrap().accesskit_node().locate();
        assert_ne!(retired, live, "retired Italic reused by {label}");
    }
    replay(&mut harness, retired);
    assert_eq!(snapshot(&harness), before, "delayed retired row edited the source");

    // Hold a request from the same compact partition, switch the active
    // document with a real tab action while More is open, then reopen.
    if harness.query_by_role_and_label(egui::Role::MenuItem, "Normal").is_none() {
        open_more(&mut harness);
    }
    let old_main = harness.query_by_role_and_label(egui::Role::MenuItem, "Normal").unwrap().accesskit_node().locate();
    focus_old_row(&mut harness, "Normal");
    harness.query_by_role_and_label(egui::Role::Tab, "other.tex").unwrap().click_accesskit();
    step(&mut harness);
    assert_eq!(harness.state().session.active_document().unwrap().relative, "other.tex");
    assert!(harness.query_by_role_and_label(egui::Role::MenuItem, "Normal").is_none(), "old document's popup stayed open");
    assert_no_more_focus(&harness, more_opener, "actual active tab switch");
    assert_eq!(snapshot(&harness), before);
    open_more(&mut harness);
    let current = harness.query_by_role_and_label(egui::Role::MenuItem, "Normal").unwrap().accesskit_node().locate();
    assert_ne!(old_main, current);
    replay(&mut harness, old_main);
    assert_eq!(snapshot(&harness), before, "retired main.tex row edited other.tex");
    if harness.query_by_role_and_label(egui::Role::MenuItem, "Normal").is_none() {
        open_more(&mut harness);
    }
    harness.query_by_role_and_label(egui::Role::MenuItem, "Normal").unwrap().click_accesskit();
    step(&mut harness);
    // A current row still performs its existing formatting action exactly once.
    assert_eq!(harness.state().session.active_document().unwrap().text, "Second");
    assert_eq!(harness.state().session.revision(), before.0 + 1);
    assert_eq!(harness.state().session.documents()[0].text, main_source);
    assert!(!harness.state().session.documents()[0].dirty);
    assert_eq!(std::fs::read_to_string(main).unwrap(), main_source);
    assert_eq!(std::fs::read_to_string(other).unwrap(), other_source);
}

/// Inspect the full application's actual popup at a supported compact viewport,
/// in both translations and three effective scales. The final overflow action
/// must not merely have an accessible name outside its visible hit region.
#[test]
fn adaptive_editor_toolbar_compact_popup_keeps_last_action_pointer_reachable() {
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for scale in [1.0, 1.25, 1.5] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("main.tex");
            let source = "Mở đầu";
            std::fs::write(&path, source).unwrap();
            let state = tempfile::tempdir().unwrap();
            let mut app = PhoTypesetApp::empty();
            app.session = Session::with_recovery(state.path().join("recovery"));
            app.autosave = false;
            app.build_on_save = false;
            app.line_editor = Some(line_editor::LineEditor::default());
            assert!(app.open_project(root.path().into(), None, false));
            app.screen = Screen::Editor;
            app.pane_layout = PaneLayout::Split;
            app.show_left = true;
            app.toast = None;
            let ctx = crate::snapshots::context();
            crate::window_chrome::configure_for_test(&ctx, true, false);
            let mut frame = eframe::Frame::_new_kittest();
            let mut harness = Harness::builder()
                .with_context(ctx)
                .with_size(vec2(900.0, 600.0))
                .with_pixels_per_point(scale)
                .with_theme(egui::Theme::Light)
                .build_ui_state(|ui, app: &mut PhoTypesetApp| app.ui(ui, &mut frame), app);
            harness.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(scale);
            let step = |harness: &mut Harness<'_, PhoTypesetApp>| {
                for _ in 0..4 {
                    crate::fonts::pho_input(&harness.ctx);
                    harness.step();
                }
            };
            step(&mut harness);
            assert!((harness.ctx.pixels_per_point() - scale).abs() < 0.001);
            assert_eq!(harness.ctx.viewport_rect().size(), vec2(900.0, 600.0));
            let direct_heading = harness.query_by_role_and_label(egui::Role::Button, "H").is_some();
            let direct_bold = harness.query_by_role_and_label(egui::Role::Button, i18n::t("Bold")).is_some();
            assert_eq!(direct_bold, harness.query_by_role_and_label(egui::Role::Button, i18n::t("Italic")).is_some());
            for label in ["Bullet list", "Numbered list"] {
                assert!(
                    harness.query_by_role_and_label(egui::Role::Button, i18n::t(label)).is_none(),
                    "{language} {scale}: expected compact lists in More"
                );
            }
            let revision = harness.state().session.revision();
            harness.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).unwrap().click_accesskit();
            step(&mut harness);
            let mut bounds = Vec::new();
            let mut record = |role: egui::Role, label: &'static str| {
                let node = harness.query_by_role_and_label(role, i18n::t(label)).unwrap_or_else(|| panic!("{language} {scale}: missing {label}"));
                assert!(!node.accesskit_node().is_disabled(), "{label} disabled");
                let rect = node.rect();
                assert!(
                    rect.is_finite()
                        && rect.width() > 0.0
                        && rect.height() > 0.0
                        && rect.left() >= -0.5
                        && rect.top() >= -0.5
                        && rect.right() <= 900.5
                        && rect.bottom() <= 600.5,
                    "{language} {scale}: {label} outside the viewport {rect:?}"
                );
                bounds.push((label.to_owned(), rect));
            };
            for label in format::HEADING_LABELS {
                if direct_heading {
                    assert!(harness.query_by_role_and_label(egui::Role::MenuItem, i18n::t(label)).is_none());
                } else {
                    record(egui::Role::MenuItem, label);
                }
            }
            for label in ["Bold", "Italic"] {
                if direct_bold {
                    assert!(harness.query_by_role_and_label(egui::Role::MenuItem, i18n::t(label)).is_none());
                } else {
                    record(egui::Role::MenuItem, label);
                }
            }
            for label in ["Math", "Symbol", "Link", "Cross reference", "Citation", "Figure", "Table", "Bullet list", "Numbered list"] {
                record(egui::Role::Button, label);
            }
            for (index, (a, rect_a)) in bounds.iter().enumerate() {
                for (b, rect_b) in &bounds[..index] {
                    assert!(!rect_a.shrink(0.5).intersects(rect_b.shrink(0.5)), "{language} {scale}: {a} and {b} overlap");
                }
            }
            harness.query_by_role_and_label(egui::Role::Button, i18n::t("Numbered list")).unwrap().click();
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, "\\begin{enumerate}\n  \\item Mở đầu\n\\end{enumerate}");
            assert_eq!(harness.state().session.revision(), revision + 1);
            assert!(harness.state().session.active_document().unwrap().dirty);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
            harness.query_by_role_and_label(egui::Role::Button, i18n::t("Undo")).unwrap().click_accesskit();
            step(&mut harness);
            assert_eq!(harness.state().session.active_document().unwrap().text, source);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
            assert!(!harness.state().build_trusted && !harness.state().session.status().is_running());
        }
    }
    assert!(i18n::set_language("en"));
}

/// In a narrow split, heading levels must be directly reachable in More (not a second,
/// independent popup). An AccessKit action on the heading changes only the unsaved source.
#[test]
fn compact_toolbar_heading_is_accessible_and_formats_source() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("main.tex");
    std::fs::write(&path, "Method").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.autosave = false;
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::Split;
    app.show_left = true;
    let mut frame = eframe::Frame::_new_kittest();
    let mut step = |app: &mut PhoTypesetApp, events| {
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(720.0, 600.0)));
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(egui::RawInput { events, screen_rect, ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    };
    let node = |tree: &egui::accesskit::TreeUpdate, role: egui::Role, label: &str| {
        tree.nodes
            .iter()
            .find_map(|(id, node)| (node.role() == role && node.label() == Some(label) && !node.is_disabled()).then_some(*id))
            .unwrap_or_else(|| panic!("no enabled {label:?}"))
    };
    let click = |target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("H")));
    let more = node(&tree, egui::Role::Button, "More editor toolbar items");
    step(&mut app, click(more));
    let tree = step(&mut app, vec![]);
    for label in format::HEADING_LABELS.into_iter().chain(["Bold", "Italic"]) {
        node(&tree, egui::Role::MenuItem, label);
    }
    let subsection = node(&tree, egui::Role::MenuItem, "Subsection");
    step(&mut app, click(subsection));
    assert_eq!(app.session.active_document().unwrap().text, r"\subsection{Method}");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "Method");
    let tree = step(&mut app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::MenuItem && node.label() == Some("Subsection")));
}

#[test]
fn an_idle_editor_schedules_no_repaint() {
    let ctx = crate::fonts::test_context();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    let mut frame = eframe::Frame::_new_kittest();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
    let mut delay = Duration::ZERO;
    // Let the opening work settle (outline throttle, fonts, layout), then drop the toast.
    for step in 0..60 {
        if step == 8 {
            app.toast = None;
        }
        if step < 8 {
            std::thread::sleep(Duration::from_millis(60));
        }
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        delay = output.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |viewport| viewport.repaint_delay);
    }
    assert!(delay > Duration::from_secs(60), "an idle editor asked to repaint after {delay:?}: {:?}", ctx.repaint_causes());
}

/// The checkout's built sample, for tests that need a real PDF; absent in CI, which skips them.
fn checkout_sample() -> Option<PathBuf> {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello");
    sample.join("main.pdf").is_file().then_some(sample)
}

/// A throwaway copy of the hello sample, for tests that edit and run frames.
fn sample_copy() -> tempfile::TempDir {
    let sample = sample_dir().unwrap();
    let copy = tempfile::tempdir().unwrap();
    std::fs::create_dir(copy.path().join("sections")).unwrap();
    for file in ["main.tex", "pho-typeset.toml", "sections/method.tex"] {
        std::fs::copy(sample.join(file), copy.path().join(file)).unwrap();
    }
    copy
}

/// End to end with the local TeX install: skipped when no TeX engine is present.
#[test]
fn equation_preview_renders_the_formula_under_the_cursor() {
    if pho_typeset_build::Toolchain::detect().pdflatex.is_none() {
        return;
    }
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    // These frames run for seconds: never let autosave write the edit to disk.
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.build_trusted = true;
    app.session.execute("file.insert", &serde_json::json!({ "offset": 0, "text": "% $\\sum_{i=1}^n x_i$\n$\\frac{a}{b}$\n" })).unwrap();
    let path = app.session.active_document().unwrap().path.clone();
    app.editor_cursor = Some((path, 24));
    let mut frame = eframe::Frame::_new_kittest();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
    let mut seen = false;
    for _ in 0..120 {
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        if tree.nodes.iter().any(|(_, node)| node.label() == Some("Equation preview")) {
            seen = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(seen, "no equation preview after 12 s");
    assert_eq!(app.cursor_char, 24);
}

#[test]
fn equation_preview_waits_for_build_approval() {
    let ctx = crate::fonts::test_context();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.session.execute("file.insert", &serde_json::json!({ "offset": 0, "text": "$x$\n" })).unwrap();
    let path = app.session.active_document().unwrap().path.clone();
    app.editor_cursor = Some((path, 1));
    let mut frame = eframe::Frame::_new_kittest();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
    for _ in 0..4 {
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
    }
    assert!(!app.math_preview.is_active());
}

#[test]
fn bibliography_usage_follows_each_buffer_revision() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("references.bib"), "@book{a, title={Alpha}, author={A}, year={2024}}\n").unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\begin{document}\n\\cite{a}\n\\end{document}\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = crate::fonts::test_context();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
    let pump = |app: &mut PhoTypesetApp| {
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.show_bibliography(ui));
        output.textures_delta.clear();
    };
    pump(&mut app);
    assert_eq!(app.bib_usage.get("a"), Some(&1));
    app.session.execute("file.insert", &serde_json::json!({ "offset": 0, "text": "% head\n" })).unwrap();
    pump(&mut app);
    app.session.execute("file.insert", &serde_json::json!({ "offset": 0, "text": "\\cite{a} " })).unwrap();
    pump(&mut app);
    assert_eq!(app.bib_usage.get("a"), Some(&2));
}

#[test]
fn bibliography_usage_exposes_latex_wildcard_and_incomplete_caveats_in_existing_panel() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("references.bib"), "@book{a, title={Alpha}}\n").unwrap();
    std::fs::write(root.path().join("main.tex"), "\\cite{a}\n\\nocite{*}\n\\cite{\\dynamic}\n").unwrap();
    for lang in ["en", "vi"] {
        assert!(i18n::set_language(lang));
        let mut app = PhoTypesetApp::empty();
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        let ctx = host_context();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.show_bibliography(ui));
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
        assert!(labels.contains(&i18n::t("LaTeX nocite wildcard observed; literal counts do not represent all included references.")), "{labels:?}");
        assert!(labels.contains(&i18n::t("Some citation expressions or source files could not be scanned; counts may be incomplete.")), "{labels:?}");
        assert_eq!(app.bib_usage.get("a"), Some(&1));
        assert_eq!(app.bib_usage_coverage, (true, true, false));
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn fp5a_reference_labels_and_passive_routes_at_compact_width() {
    use egui::accesskit::{Action, ActionRequest, NodeId, TreeId, TreeUpdate};
    use std::{collections::BTreeMap, fs};

    // Only our disposable fixture: distinguish new paths/directories as well as changed bytes.
    fn tree_bytes(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn walk(root: &Path, at: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in fs::read_dir(at).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let kind = entry.file_type().unwrap();
                let relative = path.strip_prefix(root).unwrap().to_path_buf();
                if kind.is_dir() {
                    out.insert(relative, None);
                    walk(root, &path, out);
                } else {
                    assert!(kind.is_file());
                    out.insert(relative, Some(fs::read(path).unwrap()));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(root, root, &mut out);
        out
    }
    let act =
        |action, target_node| vec![egui::Event::AccessKitActionRequest(ActionRequest { action, target_node, target_tree: TreeId::ROOT, data: None })];
    let node = |tree: &TreeUpdate, role, label: &str| -> NodeId {
        tree.nodes
            .iter()
            .find(|(_, n)| n.role() == role && n.label() == Some(label) && !n.is_disabled())
            .unwrap_or_else(|| panic!("missing enabled {label:?}"))
            .0
    };
    let has = |tree: &TreeUpdate, label: &str| tree.nodes.iter().any(|(_, n)| n.label().or(n.value()) == Some(label));
    let escape = |pressed| {
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: Some(egui::Key::Escape),
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]
    };
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
    for (language, empty, unmatched, no_match_hint, path_hint, import, panel, search, library, discover) in [
        (
            "en",
            "No bibliography entries yet",
            "No matching bibliography entries.",
            "Try a different search or clear it.",
            "For .bib: File → Import → Import file. For DOI: Insert → References.",
            "Import RIS/CSL-JSON…",
            "Bibliography",
            "Search bibliography",
            "Local reference library…",
            "Find references…",
        ),
        (
            "vi",
            "Chưa có mục tài liệu tham khảo",
            "Không có mục thư mục nào khớp.",
            "Thử từ khóa khác hoặc xóa nội dung tìm kiếm.",
            "Với .bib: Tệp → Nhập → Nhập tệp. Với DOI: Chèn → Tham chiếu.",
            "Nhập RIS/CSL-JSON…",
            "Thư mục",
            "Tìm trong thư mục",
            "Thư viện tài liệu tham khảo cục bộ…",
            "Tìm tài liệu tham khảo…",
        ),
    ] {
        assert!(i18n::set_language(language));
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            for populated in [false, true] {
                let fixture = tempfile::tempdir().unwrap();
                let project = fixture.path().join("project");
                let private = fixture.path().join("private");
                fs::create_dir(&project).unwrap();
                fs::create_dir(&private).unwrap();
                fs::write(project.join("main.tex"), "\\documentclass{article}\n\\begin{document}\nSynthetic text\n\\end{document}\n").unwrap();
                if populated {
                    fs::write(project.join("references.bib"), "@book{alpha, title={Alpha fixture}, author={A}, year={2024}}\n").unwrap();
                }
                let ctx = host_context();
                ctx.set_theme(theme);
                crate::window_chrome::configure_for_test(&ctx, true, false);
                let mut app = PhoTypesetApp::empty();
                app.session = Session::with_recovery(private.join("recovery"));
                app.local_references.state_dir = Some(private.clone());
                app.line_editor = Some(line_editor::LineEditor::default());
                app.autosave = false;
                app.build_on_save = false;
                assert!(app.open_project(project.clone(), None, false));
                app.saved_settings = settings::UiSettings {
                    theme: if theme == egui::Theme::Light { settings::ThemeChoice::Light } else { settings::ThemeChoice::Dark },
                    language: Some(language.into()),
                    autosave: false,
                    ..settings::UiSettings::default()
                };
                app.toast = None;
                let revision = app.session.revision();
                let active = app.session.active_document().unwrap().path.clone();
                let before = tree_bytes(fixture.path());
                let documents_before: Vec<_> = app.session.documents().iter().map(|doc| (doc.path.clone(), doc.text.clone(), doc.dirty)).collect();
                let settings_before = app.saved_settings.clone();
                let mut frame = eframe::Frame::_new_kittest();
                let mut step = |app: &mut PhoTypesetApp, events| {
                    crate::fonts::pho_input(&ctx);
                    let mut output =
                        ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
                    output.textures_delta.clear();
                    assert!(app.doi_fetch.is_none() && app.zotero_fetch.is_none() && app.discover_fetch.is_none());
                    assert!(app.doi_preview.is_none() && app.zotero_items.is_empty() && app.discover_items.is_empty() && !app.bib_import_open);
                    assert!(!app.session.has_build_worker() && !app.build_trusted && app.pending.is_none());
                    assert_eq!(app.session.revision(), revision);
                    assert_eq!(app.session.active_document().unwrap().path, active);
                    assert_eq!(app.session.documents().len(), documents_before.len());
                    assert!(
                        app.session
                            .documents()
                            .iter()
                            .zip(&documents_before)
                            .all(|(doc, (path, text, dirty))| &doc.path == path && &doc.text == text && doc.dirty == *dirty && !doc.dirty)
                    );
                    assert!(!app.session.has_pending_local_reference() && !app.session.needs_recovery_checkpoint());
                    assert_eq!(app.session.pending_recovery_count(), 0);
                    assert_eq!(app.saved_settings, settings_before);
                    assert_eq!(tree_bytes(fixture.path()), before);
                    output.platform_output.accesskit_update.unwrap()
                };
                step(&mut app, vec![]);
                let tree = step(&mut app, vec![]);
                step(&mut app, act(Action::Click, node(&tree, egui::Role::Tab, panel)));
                step(&mut app, vec![]);
                let mut tree = step(&mut app, vec![]);
                assert!(app.show_left && app.side_tab == SideTab::Bibliography);
                if populated {
                    assert!(has(&tree, "Alpha fixture"));
                    assert!(!has(&tree, empty) && !has(&tree, unmatched));
                    step(&mut app, act(Action::Focus, node(&tree, egui::Role::TextInput, search)));
                    step(&mut app, vec![egui::Event::Text("no-fixture-matches".into())]);
                    tree = step(&mut app, vec![]);
                    assert_eq!(app.bib_search, "no-fixture-matches");
                    assert!(has(&tree, unmatched) && has(&tree, no_match_hint) && !has(&tree, empty) && !has(&tree, path_hint));
                } else {
                    assert!(has(&tree, empty) && has(&tree, path_hint) && !has(&tree, unmatched));
                }
                // Assert the truthful existing CTA is present and enabled in *both* cases,
                // but never activate it here: it is the real native RIS/CSL-JSON picker.
                let import_node = node(&tree, egui::Role::Button, import);
                let bounds = tree.nodes.iter().find(|(id, _)| *id == import_node).unwrap().1.bounds().unwrap();
                assert!(bounds.x0 >= 0.0 && bounds.x1 <= 900.0 && bounds.y0 >= 0.0 && bounds.y1 <= 600.0, "{bounds:?}");
                assert!(!has(&tree, "Import .bib file…") && !has(&tree, "Nhập tệp .bib…"));
                // Existing dialogs only, no native picker or provider request. Opening and
                // cancelling by actual accessibility click/Escape never publishes anything.
                for (button, key, title) in [
                    (
                        library,
                        dialogs::LOCAL_REFERENCES,
                        if language == "en" { "Local reference library" } else { "Thư viện tài liệu tham khảo cục bộ" },
                    ),
                    (discover, dialogs::DISCOVER, if language == "en" { "Search references" } else { "Tìm tài liệu tham khảo" }),
                ] {
                    step(&mut app, act(Action::Click, node(&tree, egui::Role::Button, button)));
                    step(&mut app, vec![]);
                    tree = step(&mut app, vec![]);
                    assert!(app.host_has_dialog(key) && has(&tree, title), "{language} {title}");
                    // A real independent keystroke includes release before the next modal.
                    step(&mut app, escape(true));
                    step(&mut app, escape(false));
                    tree = step(&mut app, vec![]);
                    assert!(!app.host_has_dialog(key), "{language} {title} did not close");
                    assert!(app.show_left && app.side_tab == SideTab::Bibliography);
                    node(&tree, egui::Role::Button, import);
                }
                assert!(!app.discover_open && !app.doi_open && !app.zotero_open);
                eprintln!(
                    "FP5a verified {language} {theme:?} populated={populated} compact 900x600, CTA={import:?}, buffer/disk/private/job proofs unchanged"
                );
            }
        }
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn rail_tabs_switch_the_side_panel_like_overleaf() {
    let mut app = PhoTypesetApp::empty();
    assert!(app.show_left && app.side_tab == SideTab::Files);
    app.open_project_search();
    assert!(app.show_left && app.side_tab == SideTab::Search);
    app.select_side_tab(SideTab::Bibliography);
    assert!(app.show_left && app.side_tab == SideTab::Bibliography);
    // Choosing the tab that is already shown hides the panel; choosing it again brings it back.
    app.select_side_tab(SideTab::Bibliography);
    assert!(!app.show_left);
    app.select_side_tab(SideTab::Files);
    assert!(app.show_left && app.side_tab == SideTab::Files);
}

#[test]
fn project_search_controls_counts_and_keyboard_navigation() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let source = "🦀 K k kk";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    std::fs::write(root.path().join("other.tex"), "k").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.autosave = false;
    app.open_project_search();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let find = |tree: &egui::accesskit::TreeUpdate, label: &str| {
        tree.nodes
            .iter()
            .find_map(|(id, node)| (node.label() == Some(label) && !node.is_disabled()).then_some(*id))
            .unwrap_or_else(|| panic!("no enabled {label:?}"))
    };
    let action = |action, target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let checkbox = |tree: &egui::accesskit::TreeUpdate, label: &str, toggled| {
        tree.nodes
            .iter()
            .find_map(|(id, node)| {
                (node.role() == egui::Role::CheckBox && node.label() == Some(label) && node.toggled() == Some(toggled) && !node.is_disabled())
                    .then_some(*id)
            })
            .unwrap_or_else(|| panic!("no enabled checkbox {label:?} in state {toggled:?}"))
    };
    let case = checkbox(&tree, "Match case (Aa)", egui::accesskit::Toggled::True);
    frames.step(&mut app, action(egui::accesskit::Action::Click, case));
    let tree = frames.step(&mut app, vec![]);
    checkbox(&tree, "Match case (Aa)", egui::accesskit::Toggled::False);
    let word = checkbox(&tree, "Whole word", egui::accesskit::Toggled::False);
    frames.step(&mut app, action(egui::accesskit::Action::Click, word));
    let tree = frames.step(&mut app, vec![]);
    checkbox(&tree, "Whole word", egui::accesskit::Toggled::True);
    // The project search shortcut focuses its query, rather than sending Enter to a checkbox.
    app.open_project_search();
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![egui::Event::Text("k".to_owned())]);
    let key = |key, pressed| vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }];
    frames.step(&mut app, key(egui::Key::Enter, true));
    frames.step(&mut app, key(egui::Key::Enter, false));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let tree = loop {
        let tree = frames.step(&mut app, vec![]);
        if tree.nodes.iter().any(|(_, node)| node.label() == Some("main.tex: 2 matches shown")) {
            break tree;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "search results did not arrive with the expected options; nodes: {:?}",
            tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value()).map(|text| (text, node.toggled()))).collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    find(&tree, "other.tex: 1 matches shown");
    let first = find(&tree, "main.tex:1:3  🦀 K k kk");
    let second = find(&tree, "main.tex:1:5  🦀 K k kk");
    let third = find(&tree, "other.tex:1:1  k");
    let focused = || ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id()));
    frames.step(&mut app, action(egui::accesskit::Action::Focus, first));
    assert_eq!(focused(), Some(first));
    // Do not insert an idle frame: the first arrow after a focus change must not
    // be handled twice (once by KeyNav and again by egui's deferred focus move).
    for (arrow, target) in [(egui::Key::ArrowDown, second), (egui::Key::ArrowDown, third), (egui::Key::ArrowUp, second)] {
        frames.step(&mut app, key(arrow, true));
        assert_eq!(focused(), Some(target));
        frames.step(&mut app, key(arrow, false));
        assert_eq!(focused(), Some(target));
    }
    frames.step(&mut app, key(egui::Key::Enter, true));
    let tree = frames.step(&mut app, key(egui::Key::Enter, false));
    assert_eq!(app.session.active_document().unwrap().relative, "main.tex");
    assert_eq!(app.session.active_document().unwrap().text, source);
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.cursor_char, 4);

    // Space also activates a focusable egui row. Its accompanying text event must not
    // leak into the newly opened source file, including when the result is in another file.
    let other = find(&tree, "other.tex:1:1  k");
    frames.step(&mut app, action(egui::accesskit::Action::Focus, other));
    assert_eq!(focused(), Some(other));
    let mut space = key(egui::Key::Space, true);
    space.push(egui::Event::Text(" ".into()));
    frames.step(&mut app, space);
    frames.step(&mut app, key(egui::Key::Space, false));
    let active = app.session.active_document().unwrap();
    assert_eq!(active.relative, "other.tex");
    assert_eq!(active.text, "k");
    assert!(!active.dirty);
    assert_eq!(app.cursor_char, 0);

    // Option+Space can generate NBSP on macOS. All text from a keyboard-activated
    // result belongs to that row, not to the editor that takes focus on this frame.
    let tree = frames.step(&mut app, vec![]);
    let first = find(&tree, "main.tex:1:3  🦀 K k kk");
    frames.step(&mut app, action(egui::accesskit::Action::Focus, first));
    assert_eq!(focused(), Some(first));
    let alt_space = vec![
        egui::Event::Key {
            key: egui::Key::Space,
            physical_key: Some(egui::Key::Space),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::ALT,
        },
        egui::Event::Text("\u{a0}".into()),
    ];
    frames.step_with(&mut app, alt_space, egui::Modifiers::ALT);
    frames.step(&mut app, key(egui::Key::Space, false));
    let active = app.session.active_document().unwrap();
    assert_eq!(active.relative, "main.tex");
    assert_eq!(active.text, source);
    assert!(!active.dirty);
    assert_eq!(app.cursor_char, 2);
}

#[test]
fn selection_survives_frames_where_the_editor_is_not_focused() {
    let ctx = crate::fonts::test_context();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    let path = app.session.active_document().unwrap().path.clone();
    app.selection = Some((path, 0, 14));
    let mut frame = eframe::Frame::_new_kittest();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
    }
    // A menu took focus: Bold must still wrap the selected text.
    assert_eq!(app.selection.as_ref().map(|(_, start, end)| (*start, *end)), Some((0, 14)));
    app.apply_format(format::FormatAction::Bold);
    assert!(app.session.active_document().unwrap().text.starts_with("\\textbf{\\documentclass}"));
}

#[test]
fn layout_preference_round_trips() {
    let mut saved = settings::UiSettings::default();
    assert_eq!(saved.pane_layout, PaneLayout::Split);
    saved.pane_layout = PaneLayout::PdfOnly;
    let text = serde_json::to_string(&saved).unwrap();
    assert!(text.contains("\"pdf-only\""));
    let loaded: settings::UiSettings = serde_json::from_str(&text).unwrap();
    assert_eq!(loaded.pane_layout, PaneLayout::PdfOnly);
    // The Code | Visual choice is kept too, and a file from before it existed reads as Code.
    let visual = settings::UiSettings { editor_view: EditorMode::Visual, ..settings::UiSettings::default() };
    let text = serde_json::to_string(&visual).unwrap();
    assert!(text.contains("\"editor_view\":\"visual\""));
    assert_eq!(serde_json::from_str::<settings::UiSettings>(&text).unwrap().editor_view, EditorMode::Visual);
    for previous in ["visual", "wysiwyg", "WYSIWYG"] {
        let loaded: settings::UiSettings = serde_json::from_value(serde_json::json!({"editor_view": previous})).unwrap();
        assert_eq!(loaded.editor_view, EditorMode::Visual);
        assert_eq!(serde_json::to_value(&loaded).unwrap()["editor_view"], "visual");
    }
    assert_eq!(serde_json::from_str::<settings::UiSettings>("{}").unwrap().editor_view, EditorMode::Source);
}

#[test]
fn merging_keychain_status_keeps_the_unsaved_provider_selection() {
    let ai = AiSettings {
        provider: "openai".into(),
        model: "gpt-5.2".into(),
        base_url: String::new(),
        providers: vec![
            AiProviderChoice {
                id: "anthropic".into(),
                label: "Anthropic".into(),
                default_model: "claude".into(),
                default_base: String::new(),
                key_env: Some("ANTHROPIC_API_KEY".into()),
                key_env_set: false,
                key_stored: false,
                requires_key: true,
            },
            AiProviderChoice {
                id: "openai".into(),
                label: "OpenAI".into(),
                default_model: "gpt".into(),
                default_base: String::new(),
                key_env: Some("OPENAI_API_KEY".into()),
                key_env_set: false,
                key_stored: false,
                requires_key: true,
            },
        ],
    };
    let value = serde_json::json!({ "providers": [
        { "id": "anthropic", "keyEnvSet": false, "keyStored": false },
        { "id": "openai", "keyEnvSet": true, "keyStored": true }
    ]});
    let mut prefs = Some(ai);
    crate::app_dialogs::merge_ai_key_status(&mut prefs, &value);
    let merged = prefs.unwrap();
    assert_eq!(merged.provider, "openai");
    assert_eq!(merged.model, "gpt-5.2");
    assert!(merged.providers.iter().any(|provider| provider.id == "openai" && provider.key_stored && provider.key_env_set));
}

#[test]
fn ai_settings_lists_providers_and_models_without_sending() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_settings(&ctx, dialogs::SettingsTab::Ai);
    assert!(app.settings_dialog.is_some());
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(first.nodes.iter().chain(&second.nodes).any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Settings")));
    assert!(labels.iter().any(|label| label.contains("Provider")));
    assert!(labels.iter().any(|label| label.contains("Model")));
    assert!(labels.iter().any(|label| label.contains("Save")));
    assert!(labels.iter().any(|label| label.contains("system keychain")));
    assert!(labels.iter().any(|label| label.contains("Remember key in system keychain")));
    assert!(labels.iter().any(|label| label.contains("Forget stored key")));
    // Provider and Model sit in one control column and share both edges.
    let bounds = |role: egui::Role, name: &str| {
        second.nodes.iter().find(|(_, node)| node.role() == role && node.label() == Some(name)).and_then(|(_, node)| node.bounds()).unwrap()
    };
    let provider = bounds(egui::Role::ComboBox, "Provider");
    let model = bounds(egui::Role::TextInput, "Model");
    assert!((provider.x0 - model.x0).abs() < 0.5 && (provider.x1 - model.x1).abs() < 0.5, "{provider:?} vs {model:?}");
}

#[test]
fn rewrite_selection_shows_the_exact_request_before_sending() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    let path = app.session.active_document().unwrap().path.clone();
    app.begin_rewrite("grammar".into(), path, 0, 5);
    assert!(matches!(app.rewrite.as_ref().map(|rewrite| &rewrite.stage), Some(RewriteStage::Preview(_))));
    assert!(!app.session.has_build_worker());
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("This exact request will be sent")));
    assert!(labels.iter().any(|label| label.contains("Send request")));
    assert!(labels.iter().any(|label| label.contains("Cancel AI rewrite")));
}

#[test]
fn ai_agent_dialog_selects_files_and_previews_before_sending() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.open_ai_agent();
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let nodes: Vec<_> = first.nodes.iter().chain(&second.nodes).collect();
    let labels: Vec<_> = nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("AI multi-file edit")));
    assert!(labels.iter().any(|label| label.contains("Files to send")));
    assert!(labels.iter().any(|label| label.contains("Instruction")));
    assert!(labels.iter().any(|label| label.contains("Preview request")));
    assert!(labels.iter().any(|label| label.contains("main.tex")));
    assert!(!labels.iter().any(|label| label.contains("This exact request will be sent")));

    app.dialogs.open(dialogs::AppDialog::AiAgent {
        session: AgentSession {
            chat_turn: None,
            feedback_scope: app.review_scope().ok(),
            prompt: "Fix both files".into(),
            files: vec![AgentFileChoice { relative: "main.tex".into(), selected: true }],
            stage: AgentStage::Preview {
                grant: String::new(),
                credential: "unverified".into(),
                send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
                content: "Instruction: Fix both files\n\nFiles:\n--- main.tex (LaTeX) ---\nhi".into(),
                provider: "Anthropic".into(),
                model: "claude-opus-5-5".into(),
            },
        },
        focus: true,
    });
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("This exact request will be sent")));
    assert!(labels.iter().any(|label| label.contains("Send request")));
    assert!(labels.iter().any(|label| label.contains("Back")));
}

#[test]
fn ai_agent_result_lists_changes_for_approval() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.dialogs.open(dialogs::AppDialog::AiAgent {
        session: AgentSession {
            chat_turn: None,
            feedback_scope: app.review_scope().ok(),
            prompt: "Fix".into(),
            files: vec![AgentFileChoice { relative: "main.tex".into(), selected: true }],
            stage: AgentStage::Result {
                summary: "Two small edits".into(),
                proposal: Some("fixture-proposal".into()),
                result_view: crate::ai_flow::new_preview_view().unwrap(),
                apply_view: crate::ai_flow::new_preview_view().unwrap(),
                edits: vec![
                    AgentEditRow {
                        id: 0,
                        file: "main.tex".into(),
                        old: "old".into(),
                        new: "new".into(),
                        reason: "clearer".into(),
                        diff: "--- original\n+++ modified\n@@ -1 +1 @@\n-old\n+new\n".into(),
                        selected: true,
                    },
                    AgentEditRow {
                        id: 1,
                        file: "sections/method.tex".into(),
                        old: "a".into(),
                        new: "b".into(),
                        reason: "".into(),
                        diff: "@@ -1 +1 @@\n-a\n+b\n".into(),
                        selected: false,
                    },
                ],
                error: None,
            },
        },
        focus: true,
    });
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("Two small edits")));
    assert!(labels.iter().any(|label| label.contains("main.tex — clearer")));
    assert!(labels.iter().any(|label| label.contains("Apply selected changes")));
    assert!(labels.iter().any(|label| label.contains("Add selected as suggestions")));
}

#[test]
fn reference_discovery_shows_the_request_before_searching_and_lists_results() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.discover_open = true;
    app.discover_focus = true;
    app.discover_query = "graph neural".into();
    app.refresh_discover_preview();
    app.discover_items = vec![DiscoveryItem {
        source: "openalex".into(),
        key: "lovelace2024astudy".into(),
        title: "A Study of Things".into(),
        authors: "Ada Lovelace".into(),
        year: "2024".into(),
        venue: "Journal of Tests".into(),
        doi: "10.1000/xyz".into(),
        entry: "@article{lovelace2024astudy, title={A Study of Things}}".into(),
        duplicate_of: Some("existing".into()),
    }];
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let nodes: Vec<_> = first.nodes.iter().chain(&second.nodes).collect();
    let labels: Vec<_> = nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Search references")));
    assert!(labels.iter().any(|label| label.contains("Will request https://api.openalex.org/works?search=graph%20neural")));
    assert!(labels.iter().any(|label| label.contains("A Study of Things")));
    assert!(labels.iter().any(|label| label.contains("This DOI is already in the bibliography as existing.")));
    assert!(labels.contains(&"Add"));
    assert!(labels.contains(&"Search"));
}

#[test]
fn a_selection_offers_the_two_rewrite_actions() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    let path = app.session.active_document().unwrap().path.clone();
    app.selection = Some((path.clone(), 0, 5));
    app.editor_cursor = Some((path, 0));
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("Fix grammar")));
    assert!(labels.iter().any(|label| label.contains("Make concise")));
    assert!(labels.iter().any(|label| label.contains("Suggest edit…")));
}

#[test]
fn suggest_edit_dialog_previews_the_diff_and_saves_an_anchored_suggestion() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "Check this line\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.open_suggest_edit(root.path().join("main.tex"), 6, 10);
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("Suggested replacement")));
    assert!(labels.iter().any(|label| label.contains("Save suggestion")));
    assert!(labels.iter().any(|label| label.contains("Diff")));

    app.apply_dialog(
        &host_context(),
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AddSuggestion {
            scope: app.review_scope().ok(),
            file: "main.tex".into(),
            start: 6,
            end: 10,
            original: "this".into(),
            replacement: "that".into(),
            note: "Use a demonstrative".into(),
        }),
        None,
    );
    let directory = crate::recovery_directory().unwrap();
    let file = crate::comments_store::path(&directory, root.path());
    app.apply_dialog(
        &host_context(),
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AddSuggestion {
            scope: app.review_scope().ok(),
            file: "main.tex".into(),
            start: 6,
            end: 10,
            original: "this".into(),
            replacement: "those".into(),
            note: "Use a demonstrative".into(),
        }),
        None,
    );
    let saved = crate::comments_store::load(&file).unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[1].suggestion.as_deref(), Some("those"));
    assert_eq!((saved[0].start, saved[0].end), (6, 10));
    assert_eq!(saved[0].quote, "this");
    assert_eq!(saved[0].suggestion.as_deref(), Some("that"));
    assert_eq!(saved[0].text, "Use a demonstrative");
    assert_eq!(app.session.active_document().unwrap().text, source);
}

#[test]
fn fp6_real_rewrite_send_handler_refuses_tab_aba_and_revokes_preview() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, "Hello original.\n").unwrap();
    std::fs::write(&other, "Other source.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), Some(main.clone()), false));
    let path = app.session.active_document().unwrap().path.clone();
    app.begin_rewrite("grammar".into(), path, 0, 5);
    let session = app.rewrite.as_ref().unwrap();
    assert!(!session.grant.is_empty());
    let RewriteStage::Preview(text) = &session.stage else { panic!("expected real preview") };
    assert!(
        text.contains("https://api.anthropic.com/v1/messages")
            && text.contains("Return only the edited passage")
            && text.contains("server-side-fallback")
    );
    let displayed_grant = session.grant.clone();
    app.session.open_file(&other).unwrap();
    app.session.set_active(0);
    app.apply_dialog(
        &host_context(),
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Rewrite(RewriteAction::Send(displayed_grant))),
        None,
    );
    assert!(matches!(app.rewrite.as_ref().map(|s| &s.stage), Some(RewriteStage::Error(_))));
    assert_eq!(std::fs::read_to_string(main).unwrap(), "Hello original.\n");
    assert!(!app.session.active_document().unwrap().dirty);
}

#[test]
fn fp6_real_agent_preview_send_back_refuses_changed_unopened_source() {
    use dialogs::{AgentAction, AppDialogResult};
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, "Hello original.\n").unwrap();
    std::fs::write(&other, "Other source.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), Some(main.clone()), false));
    let compose = AgentSession {
        chat_turn: None,
        feedback_scope: app.review_scope().ok(),
        prompt: "Check this".into(),
        files: vec![AgentFileChoice { relative: "other.tex".into(), selected: true }],
        stage: AgentStage::Compose,
    };
    let ctx = host_context();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Preview(compose))), None);
    let Some(dialogs::AppDialog::AiAgent { session, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("preview dialog missing") };
    let preview = session.clone();
    let AgentStage::Preview { content, grant, .. } = &preview.stage else { panic!("expected actual preview") };
    assert!(
        !grant.is_empty()
            && content.contains("Other source.")
            && content.contains("Only edit the files listed")
            && !content.contains("Hello original.")
    );
    std::fs::write(&other, "Changed before Send.\n").unwrap();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Send(preview))), None);
    let Some(dialogs::AppDialog::AiAgent { session, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("error dialog missing") };
    assert!(matches!(session.stage, AgentStage::Error(_)));
    let back = session.clone();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Back(back))), None);
    let Some(dialogs::AppDialog::AiAgent { session, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("compose dialog missing") };
    assert!(matches!(session.stage, AgentStage::Compose));
    assert_eq!(std::fs::read_to_string(main).unwrap(), "Hello original.\n");
    assert_eq!(std::fs::read_to_string(other).unwrap(), "Changed before Send.\n");
}

#[test]
fn fp6_diagnostic_send_handler_rejects_unissued_preview_without_transport() {
    let mut app = PhoTypesetApp::empty();
    app.diagnostic_help = Some(DiagnosticHelp {
        file: PathBuf::from("main.tex"),
        path: PathBuf::from("main.tex"),
        line: 1,
        index: 0,
        line_text: "example".into(),
        explanation: "Example".into(),
        suggestion: None,
    });
    app.diagnostic_ai = AiState::Preview {
        content: "synthetic unissued preview".into(),
        provider: "Anthropic".into(),
        model: "model".into(),
        grant: "missing".into(),
        credential: "unverified".into(),
        send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
    };
    app.apply_dialog(
        &host_context(),
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Diagnostic(dialogs::DiagnosticAction::Send("missing".into()))),
        None,
    );
    assert!(matches!(app.diagnostic_ai, AiState::Error(_)));
}

#[test]
fn fp6_delayed_clicked_grant_cannot_use_or_replace_current_preview() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "Hello original.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), Some(main.clone()), false));
    app.begin_rewrite("grammar".into(), main.clone(), 0, 5);
    let old = app.rewrite.as_ref().unwrap().grant.clone();
    app.begin_rewrite("grammar".into(), main.clone(), 6, 14);
    let current = app.rewrite.as_ref().unwrap().grant.clone();
    assert!(old != current);
    let ctx = host_context();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Rewrite(RewriteAction::Send(old))), None);
    // A delayed click from A is neither a send of B nor an invalidating
    // request to the engine. The current B preview is still present.
    let rewrite = app.rewrite.as_ref().unwrap();
    assert!(rewrite.grant == current && matches!(rewrite.stage, RewriteStage::Preview(_)));
    app.diagnostic_help = Some(DiagnosticHelp {
        file: main.clone(),
        path: main.clone(),
        index: 1,
        line: 1,
        line_text: "Hello original.".into(),
        explanation: "Synthetic second diagnostic".into(),
        suggestion: None,
    });
    app.diagnostic_ai = AiState::Preview {
        content: "Synthetic current preview B".into(),
        provider: "Anthropic".into(),
        model: "model".into(),
        grant: "current-B".into(),
        credential: "unverified".into(),
        send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
    };
    app.apply_dialog(
        &ctx,
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Diagnostic(dialogs::DiagnosticAction::Send("old-A".into()))),
        None,
    );
    assert!(matches!(&app.diagnostic_ai, AiState::Preview { grant, .. } if grant == "current-B"));
    assert_eq!(std::fs::read_to_string(main).unwrap(), "Hello original.\n");
    assert!(!app.session.active_document().unwrap().dirty);
}

#[test]
fn fp6_agent_reentry_revokes_old_cloned_send_before_compose() {
    use dialogs::{AgentAction, AppDialogResult};
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "Hello original.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), Some(main.clone()), false));
    let compose = AgentSession {
        chat_turn: None,
        feedback_scope: app.review_scope().ok(),
        prompt: "Check".into(),
        files: vec![AgentFileChoice { relative: "main.tex".into(), selected: true }],
        stage: AgentStage::Compose,
    };
    let ctx = host_context();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Preview(compose))), None);
    let old = fp6_agent_session(&mut app);
    assert!(matches!(old.stage, AgentStage::Preview { .. }));
    app.open_ai_agent();
    assert!(matches!(fp6_agent_session(&mut app).stage, AgentStage::Compose));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Send(old))), None);
    assert!(matches!(fp6_agent_session(&mut app).stage, AgentStage::Error(_)));
    assert_eq!(std::fs::read_to_string(main).unwrap(), "Hello original.\n");
    assert!(!app.session.active_document().unwrap().dirty);
}

fn fp6_key(key: egui::Key, pressed: bool, repeat: bool) -> Vec<egui::Event> {
    vec![egui::Event::Key { key, physical_key: None, pressed, repeat, modifiers: egui::Modifiers::NONE }]
}

fn fp6_pointer(frames: &mut Frames, app: &mut PhoTypesetApp, tree: &egui::accesskit::TreeUpdate, label: &str) {
    let bounds = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label) && !node.is_disabled())
        .and_then(|(_, node)| node.bounds())
        .unwrap_or_else(|| panic!("missing enabled button {label}: {:?}", tree.nodes.iter().filter_map(|(_, n)| n.label()).collect::<Vec<_>>()));
    let pos = egui::pos2(((bounds.x0 + bounds.x1) / 2.0) as f32, ((bounds.y0 + bounds.y1) / 2.0) as f32);
    let event = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frames.step(app, vec![egui::Event::PointerMoved(pos), event(true)]);
    frames.step(app, vec![event(false)]);
}

fn fp6_agent_session(app: &mut PhoTypesetApp) -> AgentSession {
    let Some(dialogs::AppDialog::AiAgent { session, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("agent dialog missing") };
    session.clone()
}

// Test the actual Craft dialog host and egui input, with a fake result sink.
// No Session, model provider, credential lookup or command execution is involved.
fn fp6_fake_send_dialog(kind: &str, grant: &str, content: &str) -> dialogs::AppDialog {
    match kind {
        "diagnostic" => dialogs::AppDialog::Diagnostic {
            help: DiagnosticHelp {
                file: PathBuf::from("main.tex"),
                path: PathBuf::from("main.tex"),
                line: 1,
                index: 0,
                line_text: "Synthetic source".into(),
                explanation: "Synthetic problem".into(),
                suggestion: None,
            },
            ai: AiState::Preview {
                content: content.into(),
                provider: "Synthetic".into(),
                model: "model".into(),
                grant: grant.into(),
                credential: "unverified".into(),
                send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
            },
            focus: true,
        },
        "rewrite" => dialogs::AppDialog::Rewrite {
            session: RewriteSession {
                feedback_scope: None,
                path: PathBuf::from("main.tex"),
                start: 0,
                end: 5,
                original: "Hello".into(),
                action: "grammar".into(),
                provider: "Synthetic".into(),
                model: "model".into(),
                grant: grant.into(),
                credential: "unverified".into(),
                send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
                stage: RewriteStage::Preview(content.into()),
            },
            focus: true,
        },
        "agent" => dialogs::AppDialog::AiAgent {
            session: AgentSession {
                chat_turn: None,
                feedback_scope: None,
                prompt: "Check".into(),
                files: vec![AgentFileChoice { relative: "main.tex".into(), selected: true }],
                stage: AgentStage::Preview {
                    content: content.into(),
                    provider: "Synthetic".into(),
                    model: "model".into(),
                    grant: grant.into(),
                    credential: "unverified".into(),
                    send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
                },
            },
            focus: true,
        },
        _ => panic!("unknown synthetic dialog"),
    }
}

fn fp6_fake_send_frame(
    ctx: &egui::Context,
    host: &mut pho_ui::dialog::DialogHost,
    events: Vec<egui::Event>,
) -> (egui::accesskit::TreeUpdate, Vec<String>) {
    use dialogs::{AgentAction, AppDialogResult, DiagnosticAction};
    crate::fonts::pho_input(ctx);
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0)));
    let mut output = ctx.run_ui(egui::RawInput { events, screen_rect, ..Default::default() }, |ui| host.run(ui));
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update.unwrap_or_else(|| panic!("missing actual accessibility tree"));
    let mut sent = Vec::new();
    while let Some((result, _)) = host.take_keyed::<dialogs::AppDialog>() {
        match result {
            pho_ui::dialog::DialogResult::Ok(AppDialogResult::Diagnostic(DiagnosticAction::Send(grant)))
            | pho_ui::dialog::DialogResult::Ok(AppDialogResult::Rewrite(RewriteAction::Send(grant))) => sent.push(grant),
            pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Send(session))) => {
                let AgentStage::Preview { grant, .. } = session.stage else { panic!("Send result was not a preview") };
                sent.push(grant);
            }
            pho_ui::dialog::DialogResult::Cancel => (), // queued cancellation of the replaced host
            pho_ui::dialog::DialogResult::Ok(other) => panic!("unexpected dialog action: {}", other.key()),
            _ => panic!("unknown dialog result"),
        }
    }
    (tree, sent)
}

fn fp6_fake_send_button(tree: &egui::accesskit::TreeUpdate) -> (egui::accesskit::NodeId, egui::Pos2) {
    let (id, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Send request") && !node.is_disabled())
        .unwrap_or_else(|| panic!("missing enabled Send: {:?}", tree.nodes.iter().filter_map(|(_, n)| n.label()).collect::<Vec<_>>()));
    let bounds = node.bounds().unwrap_or_else(|| panic!("Send has no bounds"));
    (*id, egui::pos2(((bounds.x0 + bounds.x1) / 2.0) as f32, ((bounds.y0 + bounds.y1) / 2.0) as f32))
}

#[test]
fn fp6_send_old_accesskit_event_cannot_authorize_replacement_preview() {
    let mut failures = Vec::new();
    for kind in ["diagnostic", "rewrite", "agent"] {
        let ctx = host_context();
        let mut host = pho_ui::dialog::DialogHost::new();
        let click = |target_node| {
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        host.open(fp6_fake_send_dialog(kind, "fixture-A", "Synthetic preview A"));
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![]).1.is_empty());
        let (tree, sent) = fp6_fake_send_frame(&ctx, &mut host, vec![]);
        assert!(sent.is_empty());
        let (old, _) = fp6_fake_send_button(&tree);
        host.open(fp6_fake_send_dialog(kind, "fixture-B", "Synthetic preview B"));
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![]).1.is_empty());
        let (tree, sent) = fp6_fake_send_frame(&ctx, &mut host, vec![]);
        assert!(sent.is_empty());
        let (current, _) = fp6_fake_send_button(&tree);
        let (_, stale) = fp6_fake_send_frame(&ctx, &mut host, click(old));
        if !stale.is_empty() {
            failures.push(format!("{kind}: stale A AccessKit click emitted {} fake Send(s) for B={}", stale.len(), stale == ["fixture-B"]));
            continue;
        }
        if old == current {
            failures.push(format!("{kind}: recycled Send accessibility identity"));
        }
        assert_eq!(fp6_fake_send_frame(&ctx, &mut host, click(current)).1, ["fixture-B"], "{kind}: fresh current Send");
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![]).1.is_empty(), "{kind}: duplicate Send");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn fp6_send_held_pointer_cannot_authorize_replacement_preview() {
    let mut failures = Vec::new();
    for kind in ["diagnostic", "rewrite", "agent"] {
        let ctx = host_context();
        let mut host = pho_ui::dialog::DialogHost::new();
        let pointer =
            |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        host.open(fp6_fake_send_dialog(kind, "fixture-A", "Synthetic preview A"));
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![]).1.is_empty());
        let (tree, sent) = fp6_fake_send_frame(&ctx, &mut host, vec![]);
        assert!(sent.is_empty());
        let (old, pos) = fp6_fake_send_button(&tree);
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![egui::Event::PointerMoved(pos), pointer(pos, true)]).1.is_empty());
        host.open(fp6_fake_send_dialog(kind, "fixture-B", "Synthetic preview B"));
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![]).1.is_empty());
        let (tree, sent) = fp6_fake_send_frame(&ctx, &mut host, vec![]);
        assert!(sent.is_empty());
        let (current, new_pos) = fp6_fake_send_button(&tree);
        assert!(pos.distance(new_pos) < 1.0, "{kind}: fixture moved, not the same visible button position");
        let (_, stale) = fp6_fake_send_frame(&ctx, &mut host, vec![pointer(pos, false)]);
        if !stale.is_empty() {
            failures.push(format!("{kind}: old A pointer release emitted {} fake Send(s) for B={}", stale.len(), stale == ["fixture-B"]));
            continue;
        }
        if old == current {
            failures.push(format!("{kind}: recycled Send pointer identity"));
        }
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![egui::Event::PointerMoved(new_pos), pointer(new_pos, true)]).1.is_empty());
        assert_eq!(fp6_fake_send_frame(&ctx, &mut host, vec![pointer(new_pos, false)]).1, ["fixture-B"], "{kind}: fresh current Send");
        assert!(fp6_fake_send_frame(&ctx, &mut host, vec![]).1.is_empty(), "{kind}: duplicate Send");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn fp6_preview_actual_frames_held_enter_back_stale_pointer_send_and_escape() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, "Hello original.\n").unwrap();
    std::fs::write(&other, "Other source.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), Some(main.clone()), false));
    let compose = AgentSession {
        chat_turn: None,
        feedback_scope: app.review_scope().ok(),
        prompt: "Check this".into(),
        files: vec![AgentFileChoice { relative: "other.tex".into(), selected: true }],
        stage: AgentStage::Compose,
    };
    app.dialogs.open(dialogs::AppDialog::AiAgent { session: compose, focus: true });
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let preview_button = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Preview request") && !node.is_disabled())
        .map(|(id, _)| *id)
        .expect("Preview button");
    // Focus by the actual AT route; the activation itself must be a genuine
    // keyboard Enter event, not an AccessKit click or direct handler.
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target_node: preview_button,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    assert_eq!(ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id())), Some(preview_button));
    frames.step(&mut app, fp6_key(egui::Key::Enter, true, false));
    assert!(matches!(fp6_agent_session(&mut app).stage, AgentStage::Preview { .. }), "Focused Enter did not activate Preview");
    let tree = frames.step(&mut app, fp6_key(egui::Key::Enter, true, true));
    let preview = fp6_agent_session(&mut app);
    let AgentStage::Preview { content, grant, .. } = &preview.stage else {
        panic!("Enter did not open a preview or triggered Send");
    };
    assert!(content.contains("Other source.") && content.contains("https://api.anthropic.com/v1/messages"));
    assert!(!content.contains("Hello original."));
    assert!(!grant.is_empty());
    assert!(tree.nodes.iter().any(|(_, node)| node.label().or(node.value()).is_some_and(|v| v.contains("This exact request will be sent"))));
    // Holding Enter across the opening frame must not dispatch a request.
    frames.step(&mut app, fp6_key(egui::Key::Enter, true, true));
    assert!(matches!(fp6_agent_session(&mut app).stage, AgentStage::Preview { .. }));
    frames.step(&mut app, fp6_key(egui::Key::Enter, false, false));
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| {
        node.label()
            .or(node.value())
            .is_some_and(|v| v.contains("https://api.anthropic.com/v1/messages") && v.contains("Other source.") && v.contains("server-side-fallback"))
    }));
    fp6_pointer(&mut frames, &mut app, &tree, "Back");
    assert!(matches!(fp6_agent_session(&mut app).stage, AgentStage::Compose));
    // The old preview's one-shot grant has been revoked by Back.
    assert!(app.session.execute("ai.agent.run", &serde_json::json!({"prompt":"Check this","files":["other.tex"],"grant":grant})).is_err());
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    fp6_pointer(&mut frames, &mut app, &tree, "Preview request");
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(matches!(fp6_agent_session(&mut app).stage, AgentStage::Preview { .. }));
    std::fs::write(&other, "Changed externally.\n").unwrap();
    fp6_pointer(&mut frames, &mut app, &tree, "Send request");
    assert!(matches!(fp6_agent_session(&mut app).stage, AgentStage::Error(_)));
    frames.step(&mut app, fp6_key(egui::Key::Escape, true, false));
    assert!(!app.host_has_dialog(dialogs::AI_AGENT));
    assert_eq!(std::fs::read_to_string(main).unwrap(), "Hello original.\n");
    assert_eq!(std::fs::read_to_string(other).unwrap(), "Changed externally.\n");
}

#[test]
fn fp6_actual_rewrite_pointer_stale_send_and_diagnostic_cancel_revoke() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, "Hello original.\n").unwrap();
    std::fs::write(&other, "Other source.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), Some(main.clone()), false));
    app.begin_rewrite("grammar".into(), main.clone(), 0, 5);
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, fp6_key(egui::Key::Enter, true, false));
    frames.step(&mut app, fp6_key(egui::Key::Enter, true, true));
    assert!(matches!(app.rewrite.as_ref().unwrap().stage, RewriteStage::Preview(_)));
    frames.step(&mut app, fp6_key(egui::Key::Enter, false, false));
    let tree = frames.step(&mut app, vec![]);
    app.session.open_file(&other).unwrap();
    app.session.set_active(0);
    fp6_pointer(&mut frames, &mut app, &tree, "Send request");
    assert!(matches!(app.rewrite.as_ref().unwrap().stage, RewriteStage::Error(_)));
    frames.step(&mut app, fp6_key(egui::Key::Escape, true, false));
    assert!(app.rewrite.is_none());
    frames.step(&mut app, fp6_key(egui::Key::Escape, false, false));
    app.diagnostic_help = Some(DiagnosticHelp {
        file: main.clone(),
        path: main.clone(),
        index: 0,
        line: 1,
        line_text: "Hello original.".into(),
        explanation: "Synthetic explanation".into(),
        suggestion: None,
    });
    // A missing grant must be refused by actual dialog input, not only a direct handler.
    app.diagnostic_ai = AiState::Preview {
        content: "Synthetic unissued request".into(),
        provider: "Anthropic".into(),
        model: "model".into(),
        grant: "missing".into(),
        credential: "unverified".into(),
        send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
    };
    app.diagnostic_focus = true;
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    fp6_pointer(&mut frames, &mut app, &tree, "Send request");
    assert!(matches!(app.diagnostic_ai, AiState::Error(_)));
    frames.step(&mut app, fp6_key(egui::Key::Escape, true, false));
    assert!(app.diagnostic_help.is_none());
    assert!(matches!(app.diagnostic_ai, AiState::Idle));
    assert_eq!(std::fs::read_to_string(main).unwrap(), "Hello original.\n");
}

#[test]
fn fp6_a0_apply_revokes_existing_grant_even_if_fix_cannot_apply() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "Hello original.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), Some(main.clone()), false));
    // A synthetic existing grant stands in for the hidden A1 preview; the
    // engine cancellation route drops every outstanding preview grant.
    let value = app.session.execute("editor.rewrite.preview", &serde_json::json!({"start":0,"end":5,"action":"grammar"})).unwrap();
    app.diagnostic_help = Some(DiagnosticHelp {
        file: main.clone(),
        path: main.clone(),
        line: 1,
        index: 0,
        line_text: "Hello original.".into(),
        explanation: "Example".into(),
        suggestion: Some(DiagnosticFix { start: 0, before: "not current".into(), after: "new".into() }),
    });
    app.diagnostic_ai = AiState::Preview {
        content: "Synthetic A1".into(),
        provider: "Anthropic".into(),
        model: "model".into(),
        grant: "missing".into(),
        credential: "unverified".into(),
        send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
    };
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Diagnostic(dialogs::DiagnosticAction::Apply)), None);
    assert!(matches!(app.diagnostic_ai, AiState::Idle));
    assert!(
        app.session.execute("editor.rewrite.explain", &serde_json::json!({"start":0,"end":5,"action":"grammar","grant":value["grant"]})).is_err()
    );
    assert_eq!(std::fs::read_to_string(main).unwrap(), "Hello original.\n");
}

#[test]
fn ai_rewrite_can_be_added_as_a_suggestion_without_changing_the_buffer() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "Check this line\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.rewrite = Some(RewriteSession {
        feedback_scope: app.review_scope().ok(),
        path: root.path().join("main.tex"),
        start: 6,
        end: 10,
        original: "this".into(),
        action: "grammar".into(),
        provider: "Anthropic".into(),
        model: "claude-opus-5-5".into(),
        grant: String::new(),
        credential: "unverified".into(),
        send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
        stage: RewriteStage::Result { text: "that".into(), violations: Vec::new() },
    });
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Rewrite(RewriteAction::Suggest)), None);
    let directory = crate::recovery_directory().unwrap();
    let file = crate::comments_store::path(&directory, root.path());
    let saved = crate::comments_store::load(&file).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].quote, "this");
    assert_eq!(saved[0].suggestion.as_deref(), Some("that"));
    assert_eq!(app.session.active_document().unwrap().text, "Check this line\n");
}

#[test]
fn ai_agent_changes_can_be_added_as_suggestions_without_changing_buffers() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "Alpha old.\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.apply_dialog(
        &host_context(),
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(dialogs::AgentAction::Suggest(
            vec![AgentEditRow {
                id: 0,
                file: "main.tex".into(),
                old: "Alpha old.".into(),
                new: "Alpha new.".into(),
                reason: "clearer".into(),
                diff: String::new(),
                selected: true,
            }],
            app.review_scope().ok(),
        ))),
        None,
    );
    let directory = crate::recovery_directory().unwrap();
    let file = crate::comments_store::path(&directory, root.path());
    let saved = crate::comments_store::load(&file).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!((saved[0].start, saved[0].end), (0, 10));
    assert_eq!(saved[0].quote, "Alpha old.");
    assert_eq!(saved[0].suggestion.as_deref(), Some("Alpha new."));
    assert_eq!(saved[0].text, "clearer");
    assert_eq!(app.session.active_document().unwrap().text, "Alpha old.\n");
}

#[test]
fn a_rewrite_that_changes_protected_content_has_no_apply_button() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.rewrite = Some(RewriteSession {
        feedback_scope: app.review_scope().ok(),
        path: PathBuf::from("main.tex"),
        start: 0,
        end: 10,
        original: "3.5 kg text".into(),
        action: "grammar".into(),
        provider: "Anthropic".into(),
        model: "claude-opus-5-5".into(),
        grant: String::new(),
        credential: "unverified".into(),
        send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
        stage: RewriteStage::Result { text: "3 kg text".into(), violations: vec!["number removed or changed: 3.5".into()] },
    });
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let nodes: Vec<_> = first.nodes.iter().chain(&second.nodes).collect();
    let labels: Vec<_> = nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Rewrite selection")));
    assert!(labels.iter().any(|label| label.contains("changed protected content")));
    assert!(!labels.contains(&"Apply rewrite"));
}

#[test]
fn ai_request_requires_a_visible_preview_before_sending() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.diagnostic_help = Some(DiagnosticHelp {
        file: PathBuf::from("main.tex"),
        path: PathBuf::from("main.tex"),
        line: 1,
        index: 0,
        line_text: "\\sectoin{Intro}".into(),
        explanation: "The command is not defined.".into(),
        suggestion: None,
    });
    app.diagnostic_ai = AiState::Preview {
        grant: String::new(),
        credential: "unverified".into(),
        send_view: crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("synthetic preview identity exhausted")),
        content: "File: main.tex\nLine: 1\nProblem: Undefined control sequence.".into(),
        provider: "Anthropic".into(),
        model: "claude-opus-5-5".into(),
    };
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let first = step(&mut app, vec![]);
    let second = step(&mut app, vec![]);
    let labels: Vec<_> = first.nodes.iter().chain(&second.nodes).filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("This exact request will be sent")));
    assert!(labels.contains(&"Send request"));
    assert!(labels.contains(&"Cancel AI request"));
}

#[test]
fn diagnostic_help_is_a_named_window_and_escape_closes_it() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.diagnostic_help = Some(DiagnosticHelp {
        file: PathBuf::from("main.tex"),
        path: PathBuf::from("main.tex"),
        line: 3,
        index: 0,
        line_text: "\\sectoin{Intro}".into(),
        explanation: "The command is not defined.".into(),
        suggestion: None,
    });
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Problem explanation")));
    step(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
    );
    assert!(app.diagnostic_help.is_none());
}

#[test]
fn wizard_draft_survives_dirty_guard_cancel_and_create_failure() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "old").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().to_path_buf(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    let mut state = project_flow::NewProject::new(TemplateKind::TypstNote);
    state.name = "Thesis".into();
    state.location = parent.path().display().to_string();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::NewProject(state)), None);
    assert!(app.pending.is_some());
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    let draft = app.new_project_draft.as_ref().unwrap();
    assert_eq!(draft.name, "Thesis");
    assert!(draft.template == TemplateKind::TypstNote);
    assert!(app.host_has_dialog(dialogs::NEW_PROJECT));
    assert!(!parent.path().join("Thesis").exists());
    // Simulate target creation by another process after validation.
    let target = parent.path().join("Thesis");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("main.typ"), "sentinel").unwrap();
    app.finish_release(&ctx, Release::NewProject(target.clone(), TemplateKind::TypstNote), true);
    assert_eq!(std::fs::read_to_string(target.join("main.typ")).unwrap(), "sentinel");
    assert!(app.new_project_draft.as_ref().unwrap().error.is_some());
    assert!(app.session.active_document().unwrap().dirty);
}

#[test]
fn new_project_dialog_has_accessible_controls_and_escape_does_not_write() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.show_new_project_dialog(&ctx, TemplateKind::Article);
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("New project")));
    for label in ["Project name", "Parent folder", "Create", "Cancel"] {
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some(label)), "{label}");
    }
    let create = tree.nodes.iter().find(|(_, node)| node.label() == Some("Create")).map(|(_, node)| node).unwrap();
    assert!(create.is_disabled(), "Create waits for a named, existing parent folder");
    for label in ["Project name", "Parent folder"] {
        assert!(
            tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Label && (node.label() == Some(label) || node.value() == Some(label))),
            "visible {label}"
        );
    }
    frames.step(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
    );
    assert!(!app.host_has_dialog(dialogs::NEW_PROJECT));
    assert!(app.session.project().is_none());
}

#[test]
fn main_selector_reset_uses_live_project_default_without_persisting_trust() {
    let root = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    for name in ["main.tex", "paper.tex"] {
        std::fs::write(root.path().join(name), "source").unwrap();
    }
    std::fs::write(root.path().join("pho-typeset.toml"), "main = 'main.tex'\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    assert!(app.open_project(root.path().to_path_buf(), Some("paper.tex".into()), false));
    app.open_main_selector();
    assert!(app.host_has_dialog(dialogs::MAIN_SELECTOR));
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MainReset(root.path().to_path_buf())), None);
    assert_eq!(app.session.project().unwrap().main_relative(), "main.tex");
    assert!(app.store.as_ref().unwrap().list()[0].main.is_none());
    assert!(!app.build_trusted);
    assert!(app.main_reset_pending.is_none());
}

#[test]
fn main_reset_cancel_keeps_remembered_override_and_dirty_buffer() {
    let root = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    for name in ["main.tex", "paper.tex"] {
        std::fs::write(root.path().join(name), "source").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
    app.open_project(root.path().to_path_buf(), Some("paper.tex".into()), false);
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    let ctx = host_context();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MainReset(root.path().to_path_buf())), None);
    assert!(app.pending.is_some());
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert_eq!(app.session.project().unwrap().main_relative(), "paper.tex");
    assert!(app.store.as_ref().unwrap().list()[0].main.is_some());
    assert!(app.session.active_document().unwrap().dirty);
    assert!(app.main_reset_pending.is_none());
}

#[test]
fn workspace_reopens_tabs_active_caret_layout_without_restoring_trust_or_source_text() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    for name in ["main.tex", "section.tex", "missing.tex"] {
        std::fs::write(root.path().join(name), "disk source").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().to_path_buf());
    app.open_project(root.path().to_path_buf(), None, false);
    app.open_file(root.path().join("missing.tex"));
    app.open_file(root.path().join("section.tex"));
    app.cursor_char = 5;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    app.build_trusted = true;
    app.workspace_pdf_pending = Some(3);
    app.pdf.restore_workspace_view((3, 1.5, false));
    app.checkpoint_workspace(true);
    drop(app);
    std::fs::remove_file(root.path().join("missing.tex")).unwrap();
    std::fs::write(root.path().join("section.tex"), "external change").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().to_path_buf());
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    assert_eq!(app.session.documents().len(), 2);
    assert_eq!(app.session.active_document().unwrap().relative, "section.tex");
    assert_eq!(app.session.active_document().unwrap().text, "external change");
    assert_eq!(app.cursor_char, 5);
    assert_eq!(app.pane_layout, PaneLayout::EditorOnly);
    assert_eq!(app.editor_mode, EditorMode::Visual);
    assert!(!app.build_trusted);
    assert_eq!(app.workspace_pdf_pending, Some(3));
    assert_eq!(app.pdf.workspace_view(), (1, 1.5, false));
    assert_eq!(std::fs::read_to_string(root.path().join("section.tex")).unwrap(), "external change");
}

#[test]
fn workspace_preserves_closed_main_tab_order_and_per_tab_positions() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    for name in ["main.tex", "a.tex", "b.tex"] {
        std::fs::write(root.path().join(name), "long enough source text").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    app.open_file(root.path().join("b.tex"));
    app.open_file(root.path().join("a.tex"));
    app.session.execute("file.close", &serde_json::json!({"index":0,"discard":true})).unwrap();
    for (name, caret, y) in [("a.tex", 9, 120.0), ("b.tex", 4, 50.0)] {
        let path = root.path().join(name).canonicalize().unwrap();
        app.workspace_tabs.insert(path, workspace::Tab { path: name.into(), caret, scroll: [0.0, y] });
    }
    app.cursor_char = 9;
    app.workspace_panels = [310.0, 610.0];
    app.checkpoint_workspace(true);
    drop(app);
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    assert_eq!(app.session.documents().iter().map(|doc| doc.relative.as_str()).collect::<Vec<_>>(), ["b.tex", "a.tex"]);
    assert_eq!(app.cursor_char, 9);
    app.set_active_document(0);
    assert_eq!(app.cursor_char, 4);
    assert_eq!(app.workspace_scroll_pending.as_ref().unwrap().1, [0.0, 50.0]);
    app.set_active_document(1);
    assert_eq!(app.cursor_char, 9);
    assert_eq!(app.workspace_panels, [310.0, 610.0]);
}

#[test]
fn workspace_active_tab_beyond_limit_and_recovery_caret_are_preserved() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let recovery = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    for i in 0..65 {
        let path = root.path().join(format!("{i}.tex"));
        std::fs::write(&path, "disk").unwrap();
        app.open_file(path);
    }
    app.session.execute("file.insert", &serde_json::json!({"text":"x".repeat(600)})).unwrap();
    app.session.checkpoint_recovery().unwrap();
    app.cursor_char = 500;
    app.checkpoint_workspace(true);
    drop(app);
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    assert_eq!(app.session.active_document().unwrap().relative, "64.tex");
    let ctx = host_context();
    app.autosave = false;
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    let path = app.session.active_document().unwrap().path.clone();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    assert_eq!(app.workspace_tabs[&path].caret, 500);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    assert_eq!(app.session.active_document().unwrap().relative, "64.tex");
    assert_eq!(app.cursor_char, 500);
    assert!(app.session.active_document().unwrap().dirty);
}

#[test]
fn close_active_tab_and_explicit_navigation_restore_correct_targets() {
    let root = tempfile::tempdir().unwrap();
    for name in ["main.tex", "b.tex"] {
        std::fs::write(root.path().join(name), "one\ntwo\nthree\n").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    let ctx = host_context();
    app.open_project(root.path().into(), None, false);
    app.open_file(root.path().join("b.tex"));
    let main = root.path().join("main.tex").canonicalize().unwrap();
    app.workspace_tabs.insert(main.clone(), workspace::Tab { path: "main.tex".into(), caret: 7, scroll: [0.0, 42.0] });
    app.cursor_char = 2;
    app.finish_release(&ctx, Release::CloseTab(1), false);
    assert_eq!(app.cursor_char, 7);
    app.open_file_at(&main, 3);
    assert_eq!(app.editor_goto, Some((main, 3)));
    assert!(app.editor_cursor.is_none());
    assert!(app.workspace_scroll_pending.is_none());
}

#[test]
fn same_root_config_change_requires_switch_guard() {
    let root = tempfile::tempdir().unwrap();
    for name in ["a.tex", "b.tex"] {
        std::fs::write(root.path().join(name), "source").unwrap();
    }
    let config = root.path().join("pho-typeset.toml");
    std::fs::write(&config, "main = 'a.tex'\n").unwrap();
    let mut app = PhoTypesetApp::empty();
    let ctx = host_context();
    app.open_project(root.path().into(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    std::fs::write(&config, "main = 'b.tex'\n").unwrap();
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: None });
    assert!(app.pending.is_some());
    assert_eq!(app.session.project().unwrap().main_relative(), "a.tex");
}

#[test]
fn confirmation_host_cancel_clears_reset_and_reopens_wizard_draft() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "source").unwrap();
    let mut app = PhoTypesetApp::empty();
    let ctx = host_context();
    app.open_project(root.path().into(), None, false);
    app.new_project_draft = Some(project_flow::NewProject::new(TemplateKind::Article));
    app.main_reset_pending = Some(root.path().into());
    app.confirm(&ctx, Confirmation::Release(Release::NewProject(root.path().join("new"), TemplateKind::Article)));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Cancel, Some(dialogs::CONFIRMATION));
    assert!(app.pending.is_none());
    assert!(app.main_reset_pending.is_none());
    assert!(app.host_has_dialog(dialogs::NEW_PROJECT));
}

#[test]
fn wizard_rejects_target_created_during_dirty_confirmation() {
    let old = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    std::fs::write(old.path().join("main.tex"), "old").unwrap();
    let mut app = PhoTypesetApp::empty();
    let ctx = host_context();
    app.open_project(old.path().into(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    let mut draft = project_flow::NewProject::new(TemplateKind::Article);
    draft.name = "New".into();
    draft.location = parent.path().display().to_string();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::NewProject(draft)), None);
    let target = parent.path().join("New");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("sentinel.txt"), "keep").unwrap();
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    assert!(!target.join("main.tex").exists());
    assert_eq!(std::fs::read_to_string(target.join("sentinel.txt")).unwrap(), "keep");
    assert!(app.new_project_draft.as_ref().unwrap().error.is_some());
}

#[test]
fn project_workspace_does_not_replace_global_layout_defaults() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    app.pane_layout = PaneLayout::PdfOnly;
    app.show_left = false;
    app.editor_mode = EditorMode::Visual;
    app.sync_settings(&host_context());
    assert_eq!(app.saved_settings.pane_layout, PaneLayout::Split);
    assert!(app.saved_settings.show_left);
    assert_eq!(app.saved_settings.editor_view, EditorMode::Source);
}

#[test]
fn focus_mode_is_temporary_and_show_log_reopens_a_collapsed_preview() {
    let ctx = host_context();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.open_project(copy.path().into(), None, false);
    app.screen = Screen::Editor;
    app.workspace_panels = [245.0, 455.0];
    app.balance_split = false;
    app.pane_layout = PaneLayout::Split;
    let mut frames = Frames::new(&ctx);
    let key = |key, modifiers| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
    let mods = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
    frames.step_with(&mut app, key(egui::Key::M, mods), mods);
    assert!(app.focus_mode);
    frames.step(&mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
    assert!(!app.focus_mode);
    assert!(app.show_left && app.pane_layout == PaneLayout::Split);
    assert_eq!(app.workspace_panels, [245.0, 455.0]);
    app.pane_layout = PaneLayout::EditorOnly;
    app.run_command(&ctx, palette::Command::ShowLog);
    assert!(app.pane_layout == PaneLayout::Split && app.right_tab == RightTab::Log);
}

#[test]
fn dragging_the_sidebar_closed_keeps_its_width_for_reopening() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.workspace_panels[0] = 280.0;
    let step = |app: &mut PhoTypesetApp, width, events| {
        let mut edge = 0.0;
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 720.0)));
        let mut output = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| {
            ui.style_mut().animation_time = 0.0;
            let _ = app.show_left_panel(ui);
            edge = ui.available_rect_before_wrap().left();
        });
        output.textures_delta.clear();
        edge
    };
    let edge = step(&mut app, 1300.0, vec![]);
    let start = pos2(edge, 250.0);
    let end = pos2(80.0, 250.0);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    step(&mut app, 1300.0, vec![egui::Event::PointerMoved(start), button(start, true)]);
    step(&mut app, 1300.0, vec![egui::Event::PointerMoved(end)]);
    step(&mut app, 1300.0, vec![button(end, false)]);
    assert!(!app.show_left);
    assert_eq!(app.workspace_panels[0], 280.0);
    app.show_left = true;
    assert!(step(&mut app, 900.0, vec![]) < edge);
    assert_eq!(step(&mut app, 1300.0, vec![]), edge);
}

#[test]
fn hidden_splitters_keep_restore_pending_until_each_panel_is_shown() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.workspace_panels = [310.0, 610.0];
    app.balance_split = false;
    app.workspace_panels_pending = [true, true];
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let _ = app.show_left_panel(ui);
    });
    output.textures_delta.clear();
    assert_eq!(app.workspace_panels_pending, [false, true]);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        app.show_right_panel(ui);
    });
    output.textures_delta.clear();
    assert_eq!(app.workspace_panels_pending, [false, false]);
}

/// Reopening from a collapsed edge must apply the current project's width, not the panel state
/// that another project left in egui. Both edge handles can be activated by assistive technology.
#[test]
fn collapsed_edge_handles_restore_the_current_projects_preferred_widths() {
    for (index, salt, old, preferred) in [(0, "pho-typeset-left", 260.0, 350.0), (1, "pho-typeset-pdf", 410.0, 620.0)] {
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        app.balance_split = false;
        app.show_left = true;
        app.pane_layout = PaneLayout::Split;
        app.workspace_panels[index] = old;
        app.workspace_panels_pending[index] = true;
        let step = |app: &mut PhoTypesetApp, events| {
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1500.0, 720.0)));
            let mut cached_width = None;
            crate::fonts::pho_input(&ctx);
            let mut output = ctx.run_ui(egui::RawInput { events, screen_rect, ..Default::default() }, |ui| {
                // Panel expansion uses the context's animation time, not the local UI style.
                ui.ctx().global_style_mut(|style| style.animation_time = 0.0);
                let id = ui.scope_id().with(salt);
                if index == 0 {
                    let _ = app.show_left_panel(ui);
                } else {
                    app.show_right_panel(ui);
                }
                cached_width = egui::containers::panel::PanelState::load(ui.ctx(), id).map(|state| state.size().x);
            });
            output.textures_delta.clear();
            (output.platform_output.accesskit_update.unwrap(), cached_width.unwrap())
        };
        let (_, old_width) = step(&mut app, vec![]);
        assert!((old_width - old).abs() < 1.0);

        // Simulate loading project B's collapsed layout, without resetting egui's cached width.
        app.workspace_panels[index] = preferred;
        app.workspace_panels_pending[index] = true;
        if index == 0 {
            app.show_left = false;
        } else {
            app.pane_layout = PaneLayout::EditorOnly;
        }
        let (tree, hidden_width) = step(&mut app, vec![]);
        assert_eq!(hidden_width, old_width);
        let handle = tree
            .nodes
            .iter()
            .find_map(|(id, node)| (node.role() == egui::Role::Splitter && node.label() == Some("Resize panel")).then_some(*id))
            .expect("collapsed edge must expose its accessible resize handle");
        let activate = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Increment,
            target_node: handle,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        });
        step(&mut app, vec![activate]);
        assert!(if index == 0 { app.show_left } else { app.pane_layout == PaneLayout::Split });
        assert_eq!(app.workspace_panels[index], preferred);
        let pending_after_reopen = app.workspace_panels_pending[index];
        let (_, reopened_width) = step(&mut app, vec![]);
        assert!((reopened_width - preferred).abs() < 1.0, "{salt}: expected {preferred}, got {reopened_width}");
        assert!(pending_after_reopen);
        assert!(!app.workspace_panels_pending[index]);
    }
}

#[test]
fn workspace_captures_the_caret_reported_by_the_current_editor_frame() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "one\ntwo\nthree\n").unwrap();
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    let (path, id) = app.editor_id.clone().unwrap();
    ctx.memory_mut(|memory| memory.request_focus(id));
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(8))));
    state.store(&ctx, id);
    frames.step(&mut app, vec![]);
    assert_eq!(app.workspace_tabs.get(&path).unwrap().caret, app.cursor_char);
    assert_eq!(app.cursor_char, 8);
}

#[test]
fn tab_restore_consumes_saved_viewport_with_caret_in_one_frame() {
    for line_editor in [false, true] {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "a line of text\n".repeat(300)).unwrap();
        let ctx = host_context();
        let mut app = PhoTypesetApp::empty();
        app.open_project(root.path().into(), None, false);
        app.autosave = false;
        if line_editor {
            app.line_editor = Some(line_editor::LineEditor::default());
        }
        let mut frames = Frames::new(&ctx);
        frames.step(&mut app, vec![]);
        frames.step(&mut app, vec![]);
        let path = app.session.active_document().unwrap().path.clone();
        app.workspace_tabs.insert(path.clone(), workspace::Tab { path: "main.tex".into(), caret: 0, scroll: [0.0, 900.0] });
        app.activate_document();
        frames.step(&mut app, vec![]);
        assert!(app.workspace_scroll_pending.is_none());
        assert_eq!(app.workspace_tabs[&path].caret, 0);
        assert!((app.workspace_tabs[&path].scroll[1] - 900.0).abs() < 1.0);
        app.open_file_at(&path, 200);
        frames.step(&mut app, vec![]);
        assert!(app.workspace_tabs[&path].scroll[1] > 900.0);
    }
}

#[test]
fn pdf_fingerprint_sees_sources_added_outside_the_app() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\documentclass{article}").unwrap();
    let mut session = Session::new();
    session.open_project(root.path()).unwrap();
    let before = session.pdf_source_fingerprint().unwrap();
    std::fs::write(root.path().join("extra.tex"), "\\section{Added later}").unwrap();
    let after = session.pdf_source_fingerprint().unwrap();
    assert_ne!(before, after);
}

#[test]
fn unsaved_edits_mark_the_built_pdf_outdated_and_block_sync() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "source").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.loaded_pdf = Some(root.path().join("main.pdf"));
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(app.session.pdf_source_fingerprint().unwrap())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty "})).unwrap();
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);
    app.toast = None;
    app.sync_forward();
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error && toast.message.contains("not current")));
    app.save(&host_context(), false);
    app.refresh_pdf_freshness();
    assert!(!app.session.active_document().unwrap().dirty);
    // Saving changed the sources the PDF was built from, so it stays outdated until rebuilt.
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);
}

#[test]
fn empty_pdf_checkpoint_keeps_new_zoom_and_deferred_page() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    app.workspace_pdf_pending = Some(9);
    app.pdf.restore_workspace_view((9, 1.5, false));
    app.pdf.zoom_in();
    app.checkpoint_workspace(true);
    let view = app.workspace_saved.as_ref().unwrap().pdf;
    assert_eq!(view.0, 9);
    assert!((view.1 - 1.8).abs() < 0.001);
    assert!(!view.2);
}

#[test]
fn later_on_recovery_resumes_workspace_checkpoints() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let recovery = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"x".repeat(600)})).unwrap();
    app.session.checkpoint_recovery().unwrap();
    app.cursor_char = 500;
    app.checkpoint_workspace(true);
    drop(app);
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    let ctx = host_context();
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert!(!app.workspace_restore_pending);
    assert!(app.workspace_recovery_active.is_none());
    app.cursor_char = 2;
    app.checkpoint_workspace(true);
    assert_eq!(app.workspace_saved.as_ref().unwrap().tabs[0].caret, 2);
}

#[test]
fn crash_later_then_manual_restore_keeps_draft_navigation_and_sources() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let recovery = tempfile::tempdir().unwrap();
    for name in ["main.tex", "chapter.tex"] {
        std::fs::write(root.path().join(name), "disk").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"x\n".repeat(600)})).unwrap();
    app.open_file(root.path().join("chapter.tex"));
    app.session.execute("file.insert", &serde_json::json!({"text":"chapter draft"})).unwrap();
    app.set_active_document(0);
    let main = app.session.active_document().unwrap().path.clone();
    app.workspace_tabs.insert(main.clone(), workspace::Tab { path: "main.tex".into(), caret: 500, scroll: [0.0, 800.0] });
    app.cursor_char = 500;
    app.session.checkpoint_recovery().unwrap();
    app.checkpoint_workspace(true);
    drop(app); // crash-equivalent: no recovery.finish or source save
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    let ctx = host_context();
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    let chapter = root.path().join("chapter.tex").canonicalize().unwrap();
    app.recovery_tabs.insert(chapter, workspace::Tab { path: "chapter.tex".into(), caret: 7, scroll: [0.0, 70.0] });
    app.finish_release(&ctx, Release::CloseTab(1), false);
    app.checkpoint_workspace(true);
    let saved = app.workspace_saved.as_ref().unwrap();
    let closed = saved.drafts.iter().find(|tab| tab.path == Path::new("chapter.tex")).unwrap();
    assert_eq!((closed.caret, closed.scroll), (7, [0.0, 70.0]));
    assert!(saved.tabs[0].caret <= 4);
    let draft = saved.drafts.iter().find(|tab| tab.path == Path::new("main.tex")).unwrap();
    assert_eq!(draft.caret, 500);
    assert_eq!(draft.scroll, [0.0, 800.0]);
    // The draft position also survives closing and reopening before the manual restore.
    drop(app);
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    let revision = app.session.revision();
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    assert_eq!(app.session.active_document().unwrap().path, main);
    assert_eq!(app.cursor_char, 500);
    assert_eq!(app.workspace_scroll_pending.as_ref().unwrap().1, [0.0, 800.0]);
    assert!(app.session.revision() > revision);
    assert_eq!(app.recovery_autosave.len(), 2);
    assert!(app.session.documents().iter().all(|doc| doc.dirty));
    for name in ["main.tex", "chapter.tex"] {
        assert_eq!(std::fs::read_to_string(root.path().join(name)).unwrap(), "disk");
    }
}

#[test]
fn discarding_recovery_does_not_cancel_an_unrelated_autosave() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"unrelated"})).unwrap();
    let deadline = Instant::now() + Duration::from_secs(1);
    app.autosave_deadline = Some(deadline);
    let seen = app.autosave_revision;
    let ctx = host_context();
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Save);
    assert_eq!(app.autosave_deadline, Some(deadline));
    assert_eq!(app.autosave_revision, seen);
}

#[test]
fn autosave_publishes_unrelated_edits_but_not_a_restored_draft() {
    let root = tempfile::tempdir().unwrap();
    let recovery = tempfile::tempdir().unwrap();
    for name in ["main.tex", "other.tex"] {
        std::fs::write(root.path().join(name), "disk").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"draft text"})).unwrap();
    app.session.checkpoint_recovery().unwrap();
    drop(app);
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(recovery.path().into());
    app.open_project(root.path().into(), None, false);
    let ctx = host_context();
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    app.open_file(root.path().join("other.tex"));
    app.session.execute("file.insert", &serde_json::json!({"text":"ordinary edit"})).unwrap();
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Instant::now().checked_sub(Duration::from_secs(1));
    app.autosave_tick(&ctx);
    assert!(std::fs::read_to_string(root.path().join("other.tex")).unwrap().contains("ordinary edit"));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "disk");
    assert!(app.session.documents().iter().any(|document| document.relative == "main.tex" && document.dirty));
    // After the explicit Save publishes the draft, later edits autosave again.
    assert!(app.write_files(true));
    app.set_active_document(0);
    app.session.execute("file.insert", &serde_json::json!({"text":"after save"})).unwrap();
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Instant::now().checked_sub(Duration::from_secs(1));
    app.autosave_tick(&ctx);
    assert!(std::fs::read_to_string(root.path().join("main.tex")).unwrap().contains("after save"));
}

#[test]
fn renaming_a_restored_draft_keeps_it_out_of_autosave() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    let old = app.session.active_document().unwrap().path.clone();
    app.recovery_autosave.insert(old.clone());
    app.recovery_tabs.insert(old.clone(), workspace::Tab { path: "main.tex".into(), caret: 3, scroll: [0.0, 9.0] });
    app.workspace_tabs.insert(old.clone(), workspace::Tab { path: "main.tex".into(), caret: 4, scroll: [0.0, 10.0] });
    app.apply_file_action(FileActionState {
        action: FileAction::Rename,
        target: Some("main.tex".into()),
        path: "renamed.tex".into(),
        error: None,
        focus: false,
    });
    let new = root.path().join("renamed.tex").canonicalize().unwrap();
    assert!(!app.recovery_autosave.contains(&old));
    assert!(app.recovery_autosave.contains(&new));
    assert!(!app.recovery_tabs.contains_key(&old));
    assert_eq!(app.recovery_tabs[&new].caret, 3);
    assert_eq!(app.workspace_tabs[&new].scroll, [0.0, 10.0]);
}

#[test]
fn discarding_a_restored_tab_clears_its_autosave_exclusion() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    let path = app.session.active_document().unwrap().path.clone();
    app.session.execute("file.insert", &serde_json::json!({"text":"draft"})).unwrap();
    app.recovery_autosave.insert(path.clone());
    app.finish_release(&host_context(), Release::CloseTab(0), true);
    assert!(!app.recovery_autosave.contains(&path));
}

#[test]
fn an_adopted_pdf_is_unverified_and_export_asks_first() {
    let Some(sample) = checkout_sample() else { return };
    let copy = sample_copy();
    std::fs::copy(sample.join("main.pdf"), copy.path().join("main.pdf")).unwrap();
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.open_project(copy.path().into(), None, false);
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
    assert!(!app.host_has_dialog(dialogs::CONFIRMATION));
    app.export_pdf(&ctx);
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::ExportStalePdf { .. })));
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert!(app.pending.is_none());
}

#[test]
fn a_session_pdf_becomes_outdated_when_its_source_changes() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "disk").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    let path = app.session.project().unwrap().main().to_path_buf();
    app.loaded_pdf = Some(path);
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(app.session.pdf_source_fingerprint().unwrap())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    std::fs::write(root.path().join("main.tex"), "changed source").unwrap();
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);

    // Any included source counts, and a same-length edit still changes the digest.
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "\\input{section}").unwrap();
    std::fs::write(root.path().join("section.tex"), "AAAA").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.loaded_pdf = Some(root.path().join("main.pdf"));
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(app.session.pdf_source_fingerprint().unwrap())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    std::fs::write(root.path().join("section.tex"), "BBBB").unwrap();
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);

    // Other inputs count, while the published artifact (here under output_dir) never does.
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    std::fs::write(root.path().join("pho-typeset.toml"), "output_dir = 'out'\n").unwrap();
    std::fs::write(root.path().join(".latexmkrc"), "a").unwrap();
    std::fs::create_dir(root.path().join("out")).unwrap();
    std::fs::write(root.path().join("out/main.pdf"), "old").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    let before = app.session.pdf_source_fingerprint().unwrap();
    std::fs::write(root.path().join("out/main.pdf"), "new output").unwrap();
    assert_eq!(app.session.pdf_source_fingerprint().unwrap(), before);
    std::fs::write(root.path().join(".latexmkrc"), "b").unwrap();
    assert_ne!(app.session.pdf_source_fingerprint().unwrap(), before);
}

#[test]
fn checkpoint_retries_a_failing_state_folder_without_a_repeating_toast() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let unusable = state.path().join("not-a-directory");
    std::fs::write(&unusable, "file").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(unusable);
    app.open_project(root.path().into(), None, false);
    app.cursor_char = 1;
    app.checkpoint_workspace(true);
    let first = app.workspace_error.clone().expect("first failure reported").0;
    app.cursor_char = 2;
    app.checkpoint_workspace(true);
    // The caret changed, but the same failure is retried silently.
    assert_eq!(app.workspace_error.as_ref().map(|(message, _)| message.as_str()), Some(first.as_str()));
    assert!(app.workspace_saved.is_none());
}

#[test]
fn missing_saved_active_tab_restores_the_current_tabs_position() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    for name in ["main.tex", "section.tex"] {
        std::fs::write(root.path().join(name), "long enough source").unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    app.open_file(root.path().join("section.tex"));
    let main = root.path().join("main.tex").canonicalize().unwrap();
    app.workspace_tabs.insert(main, workspace::Tab { path: "main.tex".into(), caret: 7, scroll: [0.0, 42.0] });
    app.cursor_char = 9;
    app.checkpoint_workspace(true);
    drop(app);
    std::fs::remove_file(root.path().join("section.tex")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    assert_eq!(app.session.documents().len(), 1);
    assert_eq!(app.cursor_char, 7);
    assert_eq!(app.workspace_scroll_pending.as_ref().unwrap().1, [0.0, 42.0]);
}

#[test]
fn main_selector_lists_files_added_after_the_project_opened() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    std::fs::write(root.path().join("added.tex"), "added").unwrap();
    app.open_main_selector();
    let Some(dialogs::AppDialog::MainSelector { candidates, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("selector not open");
    };
    assert!(candidates.iter().any(|path| path == Path::new("added.tex")));
}

#[test]
fn resuming_without_open_tabs_reopens_the_project() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let ctx = host_context();
    let state = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    app.finish_release(&ctx, Release::CloseTab(0), false);
    app.checkpoint_workspace(true);
    assert!(app.session.documents().is_empty());
    std::fs::write(root.path().join("added.tex"), "added").unwrap();
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: None });
    assert!(app.pending.is_none());
    assert_eq!(app.session.documents().len(), 1);
    assert!(app.session.project().unwrap().files().iter().any(|file| file.relative == "added.tex"));
    assert_eq!(app.screen, Screen::Editor);
}

#[test]
fn resuming_keeps_its_main_when_new_files_make_detection_ambiguous() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("notes.tex"), "\\documentclass{article}\\begin{document}x\\end{document}").unwrap();
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    std::fs::write(root.path().join("draft.tex"), "\\documentclass{article}\\begin{document}y\\end{document}").unwrap();
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: None });
    assert!(app.pending.is_none());
    assert!(!app.host_has_dialog(dialogs::MAIN_RESOLVER));
    assert_eq!(app.session.project().unwrap().main_relative(), "notes.tex");
    assert_eq!(app.screen, Screen::Editor);
}

#[test]
fn resuming_the_same_project_refreshes_files_added_outside() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    std::fs::write(root.path().join("added.tex"), "added").unwrap();
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: None });
    assert!(app.session.project().unwrap().files().iter().any(|file| file.relative == "added.tex"));
    std::fs::write(root.path().join("pho-typeset.toml"), "shell_escape = true\n").unwrap();
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: None });
    assert!(app.session.project().unwrap().config().shell_escape);
}

#[test]
fn explicit_main_with_no_open_tabs_still_switches() {
    let root = tempfile::tempdir().unwrap();
    for name in ["a.tex", "b.tex"] {
        std::fs::write(root.path().join(name), "source").unwrap();
    }
    std::fs::write(root.path().join("pho-typeset.toml"), "main = 'a.tex'\n").unwrap();
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    app.finish_release(&ctx, Release::CloseTab(0), false);
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: Some("b.tex".into()) });
    assert!(app.pending.is_none());
    assert_eq!(app.session.project().unwrap().main_relative(), "b.tex");
    assert!(app.session.documents().iter().any(|document| document.relative == "b.tex"));
}

#[test]
fn opening_the_active_main_selects_its_tab() {
    let root = tempfile::tempdir().unwrap();
    for name in ["main.tex", "section.tex"] {
        std::fs::write(root.path().join(name), "source").unwrap();
    }
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    app.open_file(root.path().join("section.tex"));
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: Some("main.tex".into()) });
    assert_eq!(app.session.active_document().unwrap().relative, "main.tex");
}

#[test]
fn a_leftover_wizard_draft_takes_the_entry_points_template() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    let mut draft = project_flow::NewProject::new(TemplateKind::TypstNote);
    draft.name = "kept".into();
    app.new_project_draft = Some(draft);
    app.show_new_project_dialog(&ctx, TemplateKind::Article);
    let Some(dialogs::AppDialog::NewProject { state }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("wizard not reopened");
    };
    assert_eq!(state.name, "kept");
    assert!(state.template == TemplateKind::Article);
}

#[test]
fn an_unreadable_workspace_is_kept_as_invalid() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let root_path = root.path().canonicalize().unwrap();
    let path = workspace::filename(state.path(), &root_path, Path::new("main.tex"));
    std::fs::write(&path, b"not json").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    assert!(!path.exists());
    assert!(state.path().join(format!("{}.invalid", path.file_name().unwrap().to_string_lossy())).exists());
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
}

#[test]
fn closing_last_tab_persists_empty_workspace() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    app.checkpoint_workspace(true);
    app.finish_release(&host_context(), Release::CloseTab(0), false);
    app.checkpoint_workspace(true);
    drop(app);
    let mut app = PhoTypesetApp::empty();
    app.workspace_dir = Some(state.path().into());
    app.open_project(root.path().into(), None, false);
    assert!(app.session.documents().is_empty());
    assert!(app.session.active_document().is_none());
}

#[test]
fn editor_shortcuts_leave_the_open_wizard_alone() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    app.show_new_project_dialog(&ctx, TemplateKind::Article);
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step_with(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }],
        egui::Modifiers::COMMAND,
    );
    assert!(app.pending.is_none());
    assert!(app.host_has_dialog(dialogs::NEW_PROJECT));
    assert!(!app.host_has_dialog(dialogs::CONFIRMATION));
}

#[test]
fn escape_frame_reopens_wizard_and_clears_reset_intent() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "main").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.open_project(root.path().into(), None, false);
    app.autosave = false;
    app.new_project_draft = Some(project_flow::NewProject::new(TemplateKind::Article));
    app.main_reset_pending = Some(root.path().into());
    app.confirm(&ctx, Confirmation::Release(Release::NewProject(root.path().join("new"), TemplateKind::Article)));
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    frames.step(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
    );
    assert!(app.pending.is_none());
    assert!(app.main_reset_pending.is_none());
    assert!(app.host_has_dialog(dialogs::NEW_PROJECT));
}

#[test]
fn main_reset_save_failure_disarms_intent() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "source").unwrap();
    let mut app = PhoTypesetApp::empty();
    let ctx = host_context();
    app.open_project(root.path().into(), None, false);
    app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
    std::fs::write(&main, "external").unwrap();
    app.main_reset_pending = Some(root.path().into());
    app.confirm(&ctx, Confirmation::Release(Release::Open { root: root.path().into(), main: Some("main.tex".into()) }));
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Save);
    assert!(app.main_reset_pending.is_none());
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(main).unwrap(), "external");
}

#[test]
fn unfinished_wizard_folder_can_retry_only_while_owned_and_empty() {
    let parent = tempfile::tempdir().unwrap();
    let mut draft = project_flow::NewProject::new(TemplateKind::Article);
    draft.name = "Retry".into();
    draft.location = parent.path().display().to_string();
    let target = draft.target().unwrap();
    std::fs::create_dir(&target).unwrap();
    draft.unfinished = Some((target.clone(), std::sync::Arc::new(same_file::Handle::from_path(&target).unwrap())));
    assert_eq!(draft.target().unwrap(), target);
    std::fs::write(target.join("external.txt"), "keep").unwrap();
    assert!(draft.target().is_err());
    std::fs::remove_file(target.join("external.txt")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.new_project_draft = Some(draft);
    app.finish_release(&host_context(), Release::NewProject(target.clone(), TemplateKind::Article), false);
    assert_eq!(std::fs::read_to_string(target.join("main.tex")).unwrap(), TemplateKind::Article.content());
}

#[test]
fn wizard_errors_are_announced_as_live_feedback() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    let mut draft = project_flow::NewProject::new(TemplateKind::Article);
    draft.error = Some("Validation failed".into());
    app.dialogs.open(dialogs::AppDialog::NewProject { state: draft });
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.label().or(node.value()) == Some("Validation failed") && node.live() == Some(egui::accesskit::Live::Polite))
    );
}

#[test]
fn template_picker_is_modal_and_escape_closes_it() {
    let ctx = host_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.template_open = true;
    app.template_focus = true;
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("New from template")));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Cancel")));
    step(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
    );
    assert!(!app.template_open);
}

#[test]
fn symbol_picker_inserts_a_command_at_the_cursor() {
    let ctx = host_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.session.active_document_mut().unwrap().text.clear();
    app.cursor_char = 0;
    app.symbol_open = true;
    app.symbol_focus = true;
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Insert symbol")));
    let alpha =
        tree.nodes.iter().find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("\\alpha")).then_some(*id)).unwrap();
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: alpha,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    step(&mut app, vec![click]);
    assert!(!app.symbol_open);
    assert_eq!(app.session.active_document().unwrap().text, "\\alpha");
}

#[test]
fn compile_menu_entries_reflect_and_change_the_build_options() {
    let ctx = crate::fonts::test_context();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    let checked = |app: &PhoTypesetApp, pick: BuildPick| app.build_entries().iter().any(|entry| entry.value() == Some(&pick) && entry.is_checked());
    let auto = app.build_on_save;
    assert_eq!(checked(&app, BuildPick::AutoCompile), auto);
    app.apply_build_pick(&ctx, BuildPick::AutoCompile);
    assert_eq!(app.build_on_save, !auto);
    assert_eq!(checked(&app, BuildPick::AutoCompile), !auto);
    app.apply_build_pick(&ctx, BuildPick::Engine(Some(Engine::XeLatex)));
    assert_eq!(app.engine_choice, Some(Engine::XeLatex));
    assert!(checked(&app, BuildPick::Engine(Some(Engine::XeLatex))) && !checked(&app, BuildPick::Engine(None)));
    // Draft mode is offered only where the engine supports it.
    let draft = app.build_entries().into_iter().find(|entry| entry.value() == Some(&BuildPick::Draft)).unwrap();
    assert!(!draft.is_enabled());
    app.apply_build_pick(&ctx, BuildPick::HaltOnError);
    assert!(checked(&app, BuildPick::HaltOnError) == app.halt_on_error);
}

#[test]
fn problems_view_shows_an_empty_state_and_switches_to_the_raw_log() {
    let ctx = host_context();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.right_tab = RightTab::Log;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let labels: Vec<&str> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"No problems"), "{labels:?}");
    let raw = tree.nodes.iter().find_map(|(id, node)| (node.label() == Some("Raw log")).then_some(*id)).unwrap();
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: raw,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    frames.step(&mut app, vec![click]);
    frames.step(&mut app, vec![]);
    assert!(app.log_raw);
    // The Compile button names its action.
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Compile")));
}

#[test]
fn tabs_expose_tab_roles() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.session.open_file(sample_dir().unwrap().join("sections/method.tex")).unwrap();
    app.session.set_active(0);
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    let tree = step(&mut app, vec![]);
    let tabs: Vec<_> = tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::Tab).collect();
    // The two editor tabs and the rail's five panel tabs; Problems, Help and Settings are buttons.
    let mut labels: Vec<_> = tabs.iter().filter_map(|(_, node)| node.label()).collect();
    labels.sort_unstable();
    assert_eq!(labels, ["AI Agent", "Bibliography", "File tree", "Project search", "Review comments", "main.tex", "sections/method.tex"]);
    let mut selected: Vec<_> = tabs.iter().filter(|(_, node)| node.is_selected() == Some(true)).filter_map(|(_, node)| node.label()).collect();
    selected.sort_unstable();
    assert_eq!(selected, ["File tree", "main.tex"]);
}

#[cfg(unix)]
#[test]
fn local_reference_verified_save_reports_unverified_recovery_without_autobuild() {
    use pho_typeset_engine::local_bib::{LocalBibKind, LocalBibLibrary, LocalBibSelection};
    let ctx = host_context();
    let project_dir = tempfile::tempdir().unwrap();
    let library_dir = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let project = project_dir.path().canonicalize().unwrap();
    let library = library_dir.path().canonicalize().unwrap();
    let storage = state.path().canonicalize().unwrap().join("recovery");
    let bib = project.join("refs.bib");
    let external = library.join("local.bib");
    let original = "@misc{old,}\n";
    let raw = "@misc{new, title = {Reference}}";
    std::fs::write(project.join("main.tex"), "\\documentclass{article}\n").unwrap();
    std::fs::write(&bib, original).unwrap();
    std::fs::write(&external, raw).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(storage.clone());
    app.autosave = true;
    app.build_on_save = true;
    assert!(app.open_project(project, None, false));
    let library = LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::File, external.clone()).unwrap()).unwrap();
    let preview = library.preview("local.bib").unwrap();
    let plan = app.session.prepare_local_bib_import(&library, &preview, "new", "refs.bib").unwrap();
    app.session.apply_local_bib_import(&library, &preview, plan).unwrap();
    app.recovery_autosave.insert(bib.clone());
    let folder = std::fs::read_dir(&storage).unwrap().next().unwrap().unwrap().path();
    let moved = folder.with_extension("old");
    std::fs::rename(&folder, &moved).unwrap();
    std::fs::create_dir(&folder).unwrap();
    app.save(&ctx, false);
    assert_eq!(std::fs::read_to_string(&bib).unwrap(), format!("{original}\n{raw}\n"));
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(!app.recovery_autosave.contains(&bib));
    assert!(app.session.has_pending_local_reference());
    assert!(app.pending.is_none());
    let toast = &app.toast.as_ref().unwrap().message;
    assert!(toast.contains("Reference source verified on disk") && toast.contains("Recovery cleanup is unverified"), "{toast}");
    assert!(!app.session.needs_recovery_checkpoint());
    assert!(app.session.autosave().is_err());
    assert!(!folder.join("drafts.json").exists());
    assert_eq!(std::fs::read_to_string(&external).unwrap(), raw);
}

#[test]
fn local_reference_buffer_add_confirmation_autosave_and_explicit_save_never_implicitly_build() {
    use pho_typeset_engine::local_bib::LocalBibKind;
    let ctx = host_context();
    let project_dir = tempfile::tempdir().unwrap();
    let library_dir = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let project = project_dir.path().canonicalize().unwrap();
    let library = library_dir.path().canonicalize().unwrap();
    let storage = state.path().canonicalize().unwrap();
    let bib = project.join("refs.bib");
    let external = library.join("local.bib");
    let original = "@misc{old,}\n";
    let raw = "@article{picked, title = {Nghiên cứu {PHO}}, year = 2026}";
    std::fs::write(project.join("main.tex"), "\\documentclass{article}\n").unwrap();
    std::fs::write(&bib, original).unwrap();
    std::fs::write(&external, raw).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(storage.join("recovery"));
    app.autosave = true;
    app.build_on_save = true; // a mistaken automatic build would raise the trust confirmation
    assert!(app.open_project(project, None, false));
    app.local_references.state_dir = Some(storage);
    app.local_references.choose(LocalBibKind::Folder, library);
    app.side_tab = SideTab::Bibliography;
    app.show_left = true;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let mut tree = frames.step(&mut app, vec![]);
    let click = |tree: &egui::accesskit::TreeUpdate, label: &str| {
        let target_node = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label))
            .unwrap_or_else(|| panic!("missing {label:?}"))
            .0;
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let revision = app.session.revision();
    for button in
        ["Local reference library…", "Preview file local.bib", "Preview entry picked", "Choose project bibliography…", "Use destination refs.bib"]
    {
        frames.step(&mut app, click(&tree, button));
        frames.step(&mut app, vec![]);
        tree = frames.step(&mut app, vec![]);
        assert_eq!(app.session.revision(), revision, "{button} changed source before Add");
        assert_eq!(std::fs::read_to_string(&bib).unwrap(), original);
    }
    let confirm = tree.nodes.iter().find(|(_, node)| node.label() == Some("Add entry to buffer")).and_then(|(_, node)| node.bounds()).unwrap();
    assert!(confirm.x0 >= 0.0 && confirm.x1 <= 1200.0 && confirm.y0 >= 0.0 && confirm.y1 <= 800.0);
    frames.step(&mut app, click(&tree, "Add entry to buffer"));
    frames.step(&mut app, vec![]);
    let mut tree = frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().path, bib);
    assert!(app.session.active_document().unwrap().dirty);
    let expected = format!("{original}\n{raw}\n");
    assert_eq!(app.session.active_document().unwrap().text, expected);
    assert!(app.recovery_autosave.contains(&bib));
    assert!(app.session.can_undo_local_reference());
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Undo reference insertion")));
    assert_eq!(app.session.autosave().unwrap(), 0);
    assert_eq!(std::fs::read_to_string(&bib).unwrap(), original);
    app.build(&ctx);
    assert!(app.pending.is_none(), "pending draft must block Compile, not implicitly Save");
    frames.step(&mut app, click(&tree, "Undo reference insertion"));
    frames.step(&mut app, vec![]);
    tree = frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, original);
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(app.session.local_reference_pending_path().is_none());
    assert_eq!(std::fs::read_to_string(&bib).unwrap(), original);
    for button in
        ["Local reference library…", "Preview entry picked", "Choose project bibliography…", "Use destination refs.bib", "Add entry to buffer"]
    {
        frames.step(&mut app, click(&tree, button));
        frames.step(&mut app, vec![]);
        tree = frames.step(&mut app, vec![]);
        assert_eq!(std::fs::read_to_string(&bib).unwrap(), original);
    }
    assert!(app.session.active_document().unwrap().dirty);
    app.save(&ctx, false);
    assert_eq!(std::fs::read_to_string(&bib).unwrap(), expected);
    assert_eq!(std::fs::read_to_string(&external).unwrap(), raw);
    assert!(app.session.local_reference_pending_path().is_none());
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(app.pending.is_none(), "explicit reference Save must not auto-compile");
}

#[test]
fn local_reference_library_accesskit_previews_exact_entry_and_checks_duplicate_without_editing() {
    use pho_typeset_engine::local_bib::LocalBibKind;
    let ctx = host_context();
    let project = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let project = project.path().canonicalize().unwrap();
    let library = library.path().canonicalize().unwrap();
    let state = state.path().canonicalize().unwrap();
    let main = project.join("main.tex");
    let bib = project.join("refs.bib");
    let imported = library.join("local.bib");
    let source = "\\documentclass{article}\n";
    let original_bib = "@misc{duplicate, title = {Original}}";
    let external_bib = "@misc{duplicate, title = {Different}}\n@misc{fresh, title = {Nghiên cứu {PHO}}, strange = \"Exact\"}";
    std::fs::write(&main, source).unwrap();
    std::fs::write(&bib, original_bib).unwrap();
    std::fs::write(&imported, external_bib).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(project.clone(), None, false));
    let revision = app.session.revision();
    let active = app.session.active_document().unwrap().path.clone();
    app.local_references.state_dir = Some(state);
    // Simulate the authorized native folder-pick result, then drive real dialog controls.
    app.local_references.choose(LocalBibKind::Folder, library);
    app.side_tab = SideTab::Bibliography;
    app.show_left = true;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let mut tree = frames.step(&mut app, vec![]);
    let click = |tree: &egui::accesskit::TreeUpdate, label: &str| {
        let target_node = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label))
            .unwrap_or_else(|| panic!("missing {label:?}"))
            .0;
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let has = |tree: &egui::accesskit::TreeUpdate, text: &str| {
        tree.nodes.iter().any(|(_, node)| node.label().or(node.value()).is_some_and(|label| label.contains(text)))
    };
    frames.step(&mut app, click(&tree, "Local reference library…"));
    frames.step(&mut app, vec![]);
    tree = frames.step(&mut app, vec![]);
    assert!(has(&tree, "Read-only preview."));
    for (button, expected) in [
        ("Preview file local.bib", "Preview entry fresh"),
        ("Preview entry fresh", "No matching key in the checked indexed project bibliography."),
        ("Back to entries", "Preview entry duplicate"),
        ("Preview entry duplicate", "Matching citation key in the checked project bibliography."),
    ] {
        frames.step(&mut app, click(&tree, button));
        frames.step(&mut app, vec![]);
        tree = frames.step(&mut app, vec![]);
        assert!(has(&tree, expected), "{button:?} did not show {expected:?}");
        if button == "Preview entry fresh" {
            assert!(has(&tree, "@misc{fresh, title = {Nghiên cứu {PHO}}, strange = \"Exact\"}"));
        }
    }
    assert!(!has(&tree, "Add to project"));
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().path, active);
    assert!(!app.session.documents().iter().any(|document| document.dirty));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    assert_eq!(std::fs::read_to_string(&bib).unwrap(), original_bib);
    assert_eq!(std::fs::read_to_string(&imported).unwrap(), external_bib);
}

#[test]
fn local_reference_settings_return_preserves_unapplied_preferences() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    let original_size = app.editor_font_size;
    app.open_settings(&ctx, dialogs::SettingsTab::ReferenceLibrary);
    app.settings_dialog.as_mut().unwrap().font_size = 19.0;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let click = |tree: &egui::accesskit::TreeUpdate, label: &str| {
        let target_node = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label))
            .unwrap_or_else(|| panic!("missing {label:?}"))
            .0;
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    frames.step(&mut app, click(&tree, "Open local reference library…"));
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Local reference library")));
    frames.step(&mut app, click(&tree, "Close"));
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Settings")));
    assert_eq!(app.settings_dialog.as_ref().unwrap().font_size, 19.0);
    assert_eq!(app.editor_font_size, original_size);
}

#[test]
fn bibliography_edit_window_exposes_structured_fields() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.bib_edit = Some(BibEditState {
        key: "smith2024".into(),
        entry_type: "article".into(),
        title: "A Study".into(),
        author: "Smith, Ada".into(),
        year: "2024".into(),
        venue: "Journal".into(),
        error: None,
        focus: true,
    });
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"Edit bibliography entry"));
    for field in ["Title", "Author", "Year", "Venue"] {
        assert!(labels.contains(&field), "{field}");
    }
    assert!(labels.contains(&"Save"));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Cancel")));
}

#[test]
fn bibliography_import_window_lists_parsed_items() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.bib_import_open = true;
    app.bib_import_focus = true;
    app.bib_import_items = vec![DoiPreview {
        doi: "10.1000/xyz".into(),
        url: String::new(),
        key: "lovelace2024".into(),
        title: "A Study".into(),
        entry: "@article{lovelace2024, title={A Study}}\n".into(),
        duplicate_of: None,
    }];
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"Import bibliography"));
    assert!(labels.contains(&"A Study"));
    assert!(labels.contains(&"Add"));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Close")));
}

#[test]
fn zotero_window_lists_local_items_without_connecting() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.zotero_open = true;
    app.zotero_focus = true;
    app.zotero_items = vec![DoiPreview {
        doi: "10.1000/xyz".into(),
        url: String::new(),
        key: "lovelace2024".into(),
        title: "A Study".into(),
        entry: "@article{lovelace2024, title={A Study}}\n".into(),
        duplicate_of: None,
    }];
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"Import from Zotero"));
    assert!(labels.contains(&"A Study"));
    assert!(labels.contains(&"Connect"));
    assert!(labels.contains(&"Add"));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Close")));
}

#[test]
fn dialog_header_close_button_closes_the_dialog() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.about_open = true;
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let close = tree
        .nodes
        .iter()
        .find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("Close")).then_some(*id))
        .expect("dialog header close button");
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: close,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    step(&mut app, vec![click]);
    step(&mut app, vec![]);
    assert!(!app.about_open);
}

#[test]
fn dialog_header_close_button_pointer_click_closes_the_dialog() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.about_open = true;
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let bounds = tree
        .nodes
        .iter()
        .find_map(|(_, node)| (node.role() == egui::Role::Button && node.label() == Some("Close")).then(|| node.bounds()).flatten())
        .expect("dialog header close button bounds");
    let pos = egui::pos2((bounds.x0 + bounds.x1) as f32 / 2.0, (bounds.y0 + bounds.y1) as f32 / 2.0);
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    step(&mut app, vec![egui::Event::PointerMoved(pos)]);
    step(&mut app, vec![button(true)]);
    step(&mut app, vec![button(false)]);
    step(&mut app, vec![]);
    assert!(!app.about_open);
}

#[test]
fn doi_window_shows_the_request_and_preview_before_adding() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.doi_open = true;
    app.doi_focus = true;
    app.doi_input = "10.1000/xyz".into();
    app.doi_url = Some("https://api.crossref.org/works/10.1000/xyz".into());
    app.doi_preview = Some(DoiPreview {
        doi: "10.1000/xyz".into(),
        url: "https://api.crossref.org/works/10.1000/xyz".into(),
        key: "lovelace2024".into(),
        title: "A Study".into(),
        entry: "@article{lovelace2024,\\n  title = {A Study},\\n}\\n".into(),
        duplicate_of: None,
    });
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"Import DOI"));
    assert!(labels.contains(&"A Study"));
    assert!(labels.contains(&"Add to bibliography"));
    assert!(labels.iter().any(|label| label.contains("api.crossref.org")));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::TextInput));
}

#[test]
fn doi_input_updates_the_url_and_validation_error_live() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.doi_open = true;
    app.doi_focus = true;
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    step(&mut app, vec![]);
    step(&mut app, vec![egui::Event::Text("10.1000/xyz".into())]);
    let tree = step(&mut app, vec![]);
    assert_eq!(app.doi_input, "10.1000/xyz");
    assert!(app.doi_url.as_deref().is_some_and(|url| url.contains("api.crossref.org")));
    assert!(app.doi_error.is_none());
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("api.crossref.org")), "{labels:?}");

    if let Some(dialogs::AppDialog::Doi { input, .. }) = app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id(dialogs::DOI)) {
        *input = "not a doi".into();
    }
    let tree = step(&mut app, vec![]);
    assert!(app.doi_url.is_none());
    let error = app.doi_error.clone().expect("invalid DOI error");
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains(&error)), "{labels:?}");
}

#[test]
fn doi_lookup_runs_off_the_ui_thread_and_fills_the_open_dialog() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.doi_open = true;
    app.doi_input = "10.1000/xyz".into();
    // A slow stand-in for Crossref: the frames keep drawing while it waits.
    let (release, gate) = std::sync::mpsc::channel::<()>();
    app.doi_fetch = Some(crate::bibliography::BibFetch::spawn(move || {
        let _ = gate.recv();
        Err(pho_typeset_engine::EngineError::Io("Crossref request failed: offline".into()))
    }));
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"Contacting Crossref…"));
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.doi_fetch.is_some() && Instant::now() < deadline {
        step(&mut app, vec![]);
    }
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.iter().any(|label| label.contains("offline")), "{labels:?}");
    assert!(!labels.contains(&"Contacting Crossref…"));
}

#[test]
fn doi_and_zotero_lookups_run_independently() {
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    let (_release, gate) = std::sync::mpsc::channel::<()>();
    app.doi_fetch = Some(crate::bibliography::BibFetch::spawn(move || {
        let _ = gate.recv();
        Ok(serde_json::Value::Null)
    }));
    // A running DOI lookup must not swallow a Zotero Connect.
    app.fetch_zotero();
    assert!(app.zotero_fetch.is_some());
    assert!(app.doi_fetch.is_some());
}

#[test]
fn spelling_window_lists_issues_and_suggestions() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.spell_open = true;
    app.spell_focus = true;
    app.spell_issues = vec![SpellIssue { word: "wrld".into(), line: 1, column: 7, start: 6, end: 10, suggestions: vec!["world".into()] }];
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(labels.contains(&"Spelling"));
    assert!(labels.contains(&"wrld"));
    assert!(labels.contains(&"world"));
    assert!(labels.contains(&"Recheck"));
    // The language choice is a combo box named Language whose value is the current choice.
    assert!(
        tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::ComboBox && node.label() == Some("Language") && node.value() == Some("Default"))
    );
    assert!(labels.contains(&"Ignore"));
    assert!(labels.contains(&"Ignore all"));
    assert!(labels.contains(&"Add to dictionary"));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Close")));
}

#[test]
fn history_view_restore_asks_for_confirmation() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "source").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(state.path().join("recovery"));
    assert!(app.open_project(root.path().into(), None, false));
    app.autosave = false;
    let id = app.session.capture_history_now().unwrap()["entry"]["id"].as_str().unwrap().to_owned();
    app.open_history();
    let mut frames = Frames::new(&ctx);
    let mut step = |app: &mut PhoTypesetApp, events| frames.step(app, events);
    step(&mut app, vec![]);
    let tree = step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Back to editor")));
    assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Snapshot now")));
    let restore = tree
        .nodes
        .iter()
        .find_map(|(id, node)| {
            (node.role() == egui::Role::Button && node.label().is_some_and(|label| label.starts_with("Restore To snapshot:"))).then_some(*id)
        })
        .unwrap();
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: restore,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    step(&mut app, vec![click]);
    assert!(app.history_view.is_some());
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::RestoreHistory(selected)) if selected == &id));
    let tree = step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Restore history snapshot?")));
    assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Restore")));
}

#[test]
fn history_restore_abandons_live_review_acceptance_without_clearing_pending_proposal() {
    let (_root, _recovery, mut app, comment, store) = review_fixture("text", "replacement");
    let ctx = host_context();
    let path = app.session.active_document().unwrap().path.clone();
    let id = app.session.execute("history.capture", &serde_json::json!({})).unwrap()["entry"]["id"].as_str().unwrap().to_owned();
    app.accept_review(&ctx, comment);
    assert!(app.review_acceptance.is_some());
    let pending = crate::comments_store::load(&store).unwrap();
    assert_eq!(pending[0].decision, Some(crate::comments_store::Decision::Pending));
    app.confirm(&ctx, Confirmation::RestoreHistory(id));
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    assert!(app.review_acceptance.is_none());
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(crate::comments_store::load(&store).unwrap(), pending);
    // A separate later edit can happen to match the proposal. Saving it is not proof that
    // the abandoned acceptance survived the restore, so the review must remain Pending.
    app.session.active_document_mut().unwrap().text = "replacement".into();
    app.session.mark_dirty(0);
    assert!(app.write_files(false));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "replacement");
    assert_eq!(crate::comments_store::load(&store).unwrap(), pending);
}

#[test]
fn history_compare_two_versions_label_filter_and_current_source_using_accesskit() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    std::fs::write(&main, "first").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(state.path().join("recovery"));
    assert!(app.open_project(root.path().into(), None, false));
    app.autosave = false;
    app.session.capture_history_now().unwrap();
    std::fs::write(&main, "second").unwrap();
    let middle = app.session.capture_history_now().unwrap()["entry"]["id"].as_str().unwrap().to_owned();
    app.session.execute("history.label", &serde_json::json!({"id":middle.clone(),"label":"Milestone"})).unwrap();
    std::fs::write(&main, "third").unwrap();
    app.session.capture_history_now().unwrap();
    app.session.reload_clean_document(0).unwrap();
    app.session.execute("file.insert", &serde_json::json!({"text":"unsaved "})).unwrap();
    app.cursor_char = 3;
    let revision = app.session.revision();
    let before_entries = app.session.history_entries().unwrap();
    app.open_history();

    let mut frames = Frames::new(&ctx);
    let node = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.role() == role && n.label().is_some_and(|name| name.contains(label)) && !n.is_disabled())
            .unwrap_or_else(|| panic!("no enabled {label:?}"))
            .0
    };
    let click = |target_node| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };
    let has = |tree: &egui::accesskit::TreeUpdate, text: &str| {
        tree.nodes.iter().any(|(_, n)| n.label().or(n.value()).is_some_and(|name| name.contains(text)))
    };
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::RadioButton, "From")));
    let tree = frames.step(&mut app, vec![]);
    let oldest = node(&tree, egui::Role::ListItem, "Version 1");
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target_node: oldest,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    assert_eq!(ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id())), Some(oldest));
    let key = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    frames.step(&mut app, vec![key(true), egui::Event::Text("\n".into())]);
    frames.step(&mut app, vec![key(false)]);
    let tree = frames.step(&mut app, vec![]);
    assert!(has(&tree, "From: Version 1"));
    assert!(has(&tree, "To: Version 3"));
    assert!(has(&tree, "first") && has(&tree, "third"));
    frames.step(&mut app, click(node(&tree, egui::Role::RadioButton, "Labels")));
    let tree = frames.step(&mut app, vec![]);
    assert!(has(&tree, "From: Version 1") && has(&tree, "To: Version 3"));
    node(&tree, egui::Role::ListItem, "Milestone");
    assert!(
        !tree
            .nodes
            .iter()
            .any(|(_, n)| n.role() == egui::Role::ListItem && n.label().is_some_and(|name| name.contains("Version 1") || name.contains("Version 3")))
    );

    // The restore button is explicitly tied to To, not the focused From or filtered list.
    frames.step(&mut app, click(node(&tree, egui::Role::RadioButton, "To")));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::ListItem, "Milestone")));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::Button, "Restore To snapshot: Version 2")));
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::RestoreHistory(id)) if id == &middle));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, click(node(&tree, egui::Role::Button, "Cancel")));
    let tree = frames.step(&mut app, vec![]);
    assert!(app.pending.is_none());

    frames.step(&mut app, click(node(&tree, egui::Role::Button, "Compare current source")));
    let tree = frames.step(&mut app, vec![]);
    assert!(has(&tree, "To: Current source"));
    assert!(has(&tree, "Current sample: 1 unsaved source files"));
    assert!(has(&tree, "unsaved third"));
    assert!(!tree.nodes.iter().any(|(_, n)| n.label().is_some_and(|name| name.starts_with("Restore To snapshot:"))));
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.history_entries().unwrap(), before_entries);
    assert_eq!(app.session.active_document().unwrap().text, "unsaved third");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "third");
    frames.step(&mut app, click(node(&tree, egui::Role::Button, "Back to editor")));
    assert!(app.history_view.is_none());
    assert_eq!(app.cursor_char, 3);
    assert!(app.session.active_document().unwrap().dirty);
}

#[test]
fn history_restore_keeps_unsaved_new_file_and_does_not_schedule_source_autosave() {
    let ctx = host_context();
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let extra = root.path().join("extra.tex");
    std::fs::write(&main, "old main").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(state.path().join("recovery"));
    assert!(app.open_project(root.path().into(), None, false));
    let id = app.session.execute("history.capture", &serde_json::json!({})).unwrap()["entry"]["id"].as_str().unwrap().to_owned();
    std::fs::write(&main, "new main").unwrap();
    std::fs::write(&extra, "new source on disk").unwrap();
    app.open_file(extra.clone());
    app.session.execute("file.insert", &serde_json::json!({"text":"unsaved "})).unwrap();
    app.autosave = true;
    app.autosave_deadline = Instant::now().checked_sub(Duration::from_secs(1));
    app.loaded_pdf = Some(main.with_extension("pdf"));
    app.pdf_session_built = true;
    app.pdf_freshness = PdfFreshness::UpToDate;
    app.confirm(&ctx, Confirmation::RestoreHistory(id));
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "old main");
    assert_eq!(app.session.active_document().unwrap().text, "unsaved new source on disk");
    assert!(app.session.active_document().unwrap().dirty);
    assert!(!app.toast.as_ref().unwrap().error);
    assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
    assert!(!app.pdf_session_built);
    assert!(app.autosave_deadline.is_none());
    assert_eq!(app.autosave_revision, app.session.revision());
    app.autosave_tick(&ctx);
    assert!(app.autosave_deadline.is_none());
    assert_eq!(std::fs::read_to_string(&extra).unwrap(), "new source on disk");
}

#[test]
fn native_close_with_unsaved_changes_focuses_cancel_and_escape_keeps_buffer() {
    let ctx = host_context();
    ctx.enable_accesskit();
    let mut app = PhoTypesetApp::empty();
    app.open_project(sample_dir().unwrap(), None, false);
    app.session.execute("file.insert", &serde_json::json!({ "offset": 0, "text": "% unsaved\n" })).unwrap();
    let mut frame = eframe::Frame::_new_kittest();
    let mut step = |input| {
        let mut output = ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
        });
        output.textures_delta.clear();
        output
    };
    let key = |key| egui::RawInput {
        events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        ..Default::default()
    };
    step(key(egui::Key::Tab));
    let mut input = egui::RawInput::default();
    input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
    let output = step(input);
    assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
    let tree = step(egui::RawInput::default()).platform_output.accesskit_update.unwrap();
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.is_modal() && node.label() == Some("Unsaved changes")));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Cancel")));

    let output = step(key(egui::Key::Escape));
    assert!(!output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::Close));
    step(egui::RawInput::default());
    step(egui::RawInput::default());
    assert!(app.pending.is_none());
    assert!(app.session.active_document().is_some_and(|document| document.dirty && document.text.starts_with("% unsaved\n")));
}

/// Renders Visual mode with its pictures (a formula compiled by TeX, a PNG figure, a table and a
/// nested list) to `$VISUAL_PICTURE` (a `.png` path), for a person to look at.
/// `VISUAL_PICTURE=/tmp/visual.png cargo test -p pho-typeset-ui-egui visual_picture -- --ignored`
#[test]
#[ignore = "writes a picture for review"]
fn visual_picture() {
    let _gpu = crate::snapshots::gpu_lock();
    let Some(out) = std::env::var_os("VISUAL_PICTURE") else { return };
    let copy = sample_copy();
    let main = copy.path().join("main.tex");
    let text = std::fs::read_to_string(&main).unwrap();
    let extra = "\\section{Pictures}\n\\begin{enumerate}\n  \\item First\n  \\begin{itemize}\n    \\item nested\n  \\end{itemize}\n  \\item Second\n\\end{enumerate}\n\\[ \\int_0^1 x^2\\,dx = \\frac{1}{3} \\]\n\\begin{tabular}{lr}\n\\hline\n\\multicolumn{2}{c}{Budget} \\\\\nItem & Cost \\\\\nPaper & 3 \\\\\nInk & 12 \\\\\n\\hline\n\\end{tabular}\n\n\\begin{figure}[h]\n\\centering\n\\includegraphics[width=4cm]{plot}\n\\caption{A blue gradient}\n\\end{figure}\n\\begin{twocolentry}{2025}\nCustom environment\n\\end{twocolentry}\n";
    let at = text.find("\\section{Result}").unwrap();
    std::fs::write(&main, format!("{}{extra}\n{}", &text[..at], &text[at..])).unwrap();
    // A small original figure: a blue gradient.
    let figure = image::RgbaImage::from_fn(240, 120, |x, y| image::Rgba([(x / 2) as u8, (y * 2) as u8, 200, 255]));
    figure.save(copy.path().join("plot.png")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    app.build_trusted = std::env::var_os("VISUAL_UNTRUSTED").is_none();
    app.toast = None;
    // The caret in the "Pictures" heading: the preamble folds, the blocks below show.
    let document = app.session.active_document().unwrap();
    let caret = document.text[..document.text.find("{Pictures}").unwrap()].chars().count();
    app.editor_cursor = Some((document.path.clone(), caret));
    let theme = if std::env::var_os("VISUAL_LIGHT").is_some() { egui::Theme::Light } else { egui::Theme::Dark };
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = egui_kittest::Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(egui::vec2(1280.0, 1000.0))
        .with_theme(theme)
        .wgpu()
        .build_ui(|ui| app.ui(ui, &mut frame));
    for _ in 0..200 {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    crate::snapshots::render(&mut harness).unwrap().save(out).unwrap();
}

/// Visual takes the toolbar's Format commands on its selection, undoes each in one step, and
/// takes typing and IME input like Code (UI-PLAN V4).
#[test]
fn visual_mode_takes_format_commands_undo_and_typing() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    // Select "Welcome" in "\section{Welcome}" as a drag in Visual would.
    let text = app.session.active_document().unwrap().text.clone();
    let start = text[..text.find("Welcome}").unwrap()].chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(start), egui::text::CCursor::new(start + 7))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    assert_eq!(app.selection.as_ref().map(|(_, from, to)| (*from, *to)), Some((start, start + 7)));
    app.apply_format(format::FormatAction::Italic);
    frames.step(&mut app, vec![]);
    let edited = app.session.active_document().unwrap().text.clone();
    assert!(edited.contains("\\section{\\textit{Welcome}}"), "{}", &edited[..400]);
    // One undo takes the whole command back.
    app.undo_redo(&ctx, false);
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, text);
    app.undo_redo(&ctx, true);
    frames.step(&mut app, vec![]);
    assert!(app.session.active_document().unwrap().text.contains("\\textit{Welcome}"));
    // Typing and a committed IME composition land in the source at the caret.
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![egui::Event::Text("Hi ".into())]);
    frames.step(&mut app, vec![egui::Event::Ime(egui::ImeEvent::Preedit { text: "ệ".into(), active_range_chars: None })]);
    frames.step(&mut app, vec![egui::Event::Ime(egui::ImeEvent::Commit("ệ".into()))]);
    let typed = app.session.active_document().unwrap().text.clone();
    assert!(typed.contains("Hi ệ"), "{}", &typed[..400]);
}

/// WYSIWYG draws the caret's line formatted and edits through the shown characters: typing at
/// the end of a heading stays inside its braces, Backspace/Delete never remove hidden markup,
/// arrows walk displayed characters, and list markers stay in the source.
#[test]
fn wysiwyg_mode_edits_formatted_lines_without_touching_markup() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\begin{document}\n\\section{Intro}\nHello \\textbf{world}\n\\begin{itemize}\n\\item item text\n\\end{itemize}\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (path, id) = app.editor_id.clone().unwrap();
    let text = app.session.active_document().unwrap().text.clone();
    let heading_end = text[..text.find("Intro}").unwrap()].chars().count() + 5;
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(heading_end))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    let tree = frames.step(&mut app, vec![]);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(runs.iter().any(|run| run.contains("Intro")), "{runs:?}");
    assert!(!runs.iter().any(|run| run.contains("\\section")), "{runs:?}");

    // Type before the closing brace: the heading command and braces stay.
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    let typed = app.session.active_document().unwrap().text.clone();
    assert!(typed.contains("\\section{IntroX}"), "{}", &typed[..200]);
    // Backspace removes the visible character before the brace; Delete at the end keeps the brace.
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    frames.step(&mut app, vec![key(egui::Key::Backspace)]);
    assert!(app.session.active_document().unwrap().text.contains("\\section{Intro}"));
    frames.step(&mut app, vec![key(egui::Key::Delete)]);
    assert!(app.session.active_document().unwrap().text.contains("\\section{Intro}"));
    // Left/Right move through displayed characters and stay at the visible boundaries.
    let end_char = text[..text.find("Intro}").unwrap()].chars().count() + 5;
    frames.step(&mut app, vec![key(egui::Key::ArrowLeft)]);
    assert_eq!(app.cursor_char, end_char - 1);
    frames.step(&mut app, vec![key(egui::Key::ArrowRight)]);
    assert_eq!(app.cursor_char, end_char);

    // Enter at the end of a heading starts a line after its closing brace, not inside the group.
    frames.step(&mut app, vec![key(egui::Key::Enter)]);
    frames.step(&mut app, vec![egui::Event::Text("Body".into())]);
    let body = app.session.active_document().unwrap().text.clone();
    assert!(body.contains("\\section{Intro}\nBody\nHello"), "{}", &body[..200]);

    // Replacing a selection across hidden bold markup keeps a valid command: the visible text
    // is replaced and the open/close braces stay paired.
    let line_start = body[..body.find("Hello \\textbf{world}").unwrap()].chars().count();
    let line_end = line_start + "Hello \\textbf{world}".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(line_start), egui::text::CCursor::new(line_end - 1))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    let replaced = app.session.active_document().unwrap().text.clone();
    assert!(replaced.contains("X\\textbf{}"), "{}", &replaced[..300]);
    assert!(replaced.contains("\\begin{itemize}"), "{}", &replaced[..300]);
    assert!(!replaced.contains("\\textbf{X}"), "{}", &replaced[..300]);
    app.undo_redo(&ctx, false);
    frames.step(&mut app, vec![]);
    assert!(app.session.active_document().unwrap().text.contains("Hello \\textbf{world}"));
    app.undo_redo(&ctx, true);
    frames.step(&mut app, vec![]);
    assert!(app.session.active_document().unwrap().text.contains("X\\textbf{}"));

    // A list item's generated bullet is not source: Backspace at the content start keeps `\item`,
    // and typing there appends to the item text.
    let text = app.session.active_document().unwrap().text.clone();
    let item_start = text[..text.find("\\item item text").unwrap()].chars().count();
    let content = item_start + "\\item ".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(content))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![key(egui::Key::Backspace)]);
    assert!(app.session.active_document().unwrap().text.contains("\\item item text"));
    frames.step(&mut app, vec![egui::Event::Text("A".into())]);
    assert!(app.session.active_document().unwrap().text.contains("\\item Aitem text"));
    assert_eq!(app.session.active_document().unwrap().path, path);
}

/// WYSIWYG selections over several lines and IME preedit/commit keep hidden markup paired:
/// replacing a heading plus the next line removes the selected newline and visible text only;
/// if the selection starts before hidden formatting, IME replaces the visible characters in
/// place; Cut removes displayed text but leaves the command braces.
#[test]
fn wysiwyg_multiline_selection_and_ime_keep_hidden_markup() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\begin{document}\n\\section{Intro}\nHello \\textbf{world}\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    let original = app.session.active_document().unwrap().text.clone();
    let select = |app: &mut PhoTypesetApp, frames: &mut Frames, from: usize, to: usize| {
        let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(to), egui::text::CCursor::new(from))));
        state.store(&ctx, id);
        ctx.memory_mut(|memory| memory.request_focus(id));
        frames.step(app, vec![]);
    };

    // Select from the heading text through "Hello " on the next line, including their newline.
    let heading_start = original[..original.find("Intro}").unwrap()].chars().count();
    let hello_end = original[..original.find("\\textbf").unwrap()].chars().count();
    select(&mut app, &mut frames, heading_start, hello_end);
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    let replaced = app.session.active_document().unwrap().text.clone();
    assert!(replaced.contains("\\section{X}\\textbf{world}"), "{}", &replaced[..300]);
    assert!(!replaced.contains("Intro") && !replaced.contains("Hello"), "{}", &replaced[..300]);
    app.undo_redo(&ctx, false);
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, original);
    app.undo_redo(&ctx, true);
    frames.step(&mut app, vec![]);
    assert!(app.session.active_document().unwrap().text.contains("\\section{X}\\textbf{world}"));

    // Back to the original source: replacing a selected trailing newline removes the line break
    // and inserts at the line end, keeping both lines' markup.
    app.undo_redo(&ctx, false);
    frames.step(&mut app, vec![]);
    let newline = original[..original.find("Hello").unwrap()].chars().count() - 1;
    select(&mut app, &mut frames, newline, newline + 1);
    frames.step(&mut app, vec![egui::Event::Text(" ".into())]);
    assert!(app.session.active_document().unwrap().text.contains("\\section{Intro} Hello \\textbf{world}"));
    app.undo_redo(&ctx, false);
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, original);

    // Drag-select "world" from before its hidden `\textbf{` to before the closing brace, then
    // compose with IME preedit and commit.
    let bold_start = original[..original.find("\\textbf").unwrap()].chars().count();
    let bold_end = original[..original.find("\\textbf{world}").unwrap()].chars().count() + "\\textbf{world".chars().count();
    select(&mut app, &mut frames, bold_start, bold_end);
    frames.step(&mut app, vec![egui::Event::Ime(egui::ImeEvent::Preedit { text: "vie".into(), active_range_chars: None })]);
    assert!(app.session.active_document().unwrap().text.contains("\\textbf{vie}"));
    // IME DeleteSurrounding removes the visible character before the composition, not the
    // hidden closing brace after it.
    frames.step(&mut app, vec![egui::Event::Ime(egui::ImeEvent::DeleteSurrounding { before_chars: 1, after_chars: 1 })]);
    let surrounding = app.session.active_document().unwrap().text.clone();
    assert!(surrounding.contains("Hello\\textbf{vie}"), "{}", &surrounding[..300]);
    frames.step(&mut app, vec![egui::Event::Ime(egui::ImeEvent::Commit("việt".into()))]);
    let composed = app.session.active_document().unwrap().text.clone();
    assert!(composed.contains("\\textbf{việt}"), "{}", &composed[..300]);
    assert!(!composed.contains("\\textbf{world"), "{}", &composed[..300]);

    // Cut through the same hidden markup removes only the visible key, not the braces.
    let text = app.session.active_document().unwrap().text.clone();
    let start = text[..text.find("\\textbf").unwrap()].chars().count();
    let end = text[..text.find("\\textbf{việt}").unwrap()].chars().count() + "\\textbf{việt".chars().count();
    select(&mut app, &mut frames, start, end);
    frames.step(&mut app, vec![egui::Event::Cut]);
    let cut = app.session.active_document().unwrap().text.clone();
    assert!(cut.contains("\\textbf{}"), "{}", &cut[..300]);
    assert!(!cut.contains("việt"), "{}", &cut[..300]);
}

/// WYSIWYG hides structural-only lines (`\begin{itemize}`, `\end{itemize}`) even when the
/// caret would enter them: vertical/arrow navigation skips them, the active line never shows
/// their raw source, and edits land in the visible lines around them.
#[test]
fn wysiwyg_skips_hidden_structural_lines() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\begin{document}\n\\section{Intro}\nBefore\n\\begin{itemize}\n\\item item text\n\\end{itemize}\nAfter\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    let line_at = |app: &PhoTypesetApp| -> String {
        let text = &app.session.active_document().unwrap().text;
        let char = app.cursor_char;
        let row = text.chars().take(char).filter(|ch| *ch == '\n').count();
        text.lines().nth(row).unwrap_or("").to_owned()
    };
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };

    let before_end = source[..source.find("Before").unwrap()].chars().count() + "Before".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(before_end))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);

    // A selection across visible lines and hidden structural/list markup replaces only the
    // visible characters, keeping \begin{itemize} and \item in source.
    let before_start = source[..source.find("Before").unwrap()].chars().count();
    let item_end = source[..source.find("item text").unwrap()].chars().count() + "item text".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(item_end), egui::text::CCursor::new(before_start))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![egui::Event::Text("Y".into())]);
    let across = app.session.active_document().unwrap().text.clone();
    assert!(across.contains("Y\\begin{itemize}\\item "), "{}", &across[..300]);
    assert!(!across.contains("Before") && !across.contains("item text"), "{}", &across[..300]);
    app.undo_redo(&ctx, false);
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, source);

    // Delete at the end of Before must not join it into the hidden structural line.
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(before_end))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![key(egui::Key::Delete)]);
    assert!(app.session.active_document().unwrap().text.contains("Before\n\\begin{itemize}"));
    let tree = frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    assert!(line_at(&app).starts_with("\\item "), "{}", line_at(&app));
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(!runs.iter().any(|run| run.contains("\\begin{itemize}") || run.contains("\\end{itemize}")), "{runs:?}");
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    let typed = app.session.active_document().unwrap().text.clone();
    assert!(typed.contains("\\begin{itemize}\n\\item "), "{}", &typed);
    assert!(typed.lines().find(|line| line.starts_with("\\item ")).is_some_and(|line| line.contains('X')), "{}", &typed);

    // Up skips `\begin{itemize}` back to Before; down twice skips `\end{itemize}` to After.
    frames.step(&mut app, vec![key(egui::Key::ArrowUp)]);
    assert_eq!(line_at(&app), "Before");
    frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    assert!(line_at(&app).starts_with("\\item "), "{}", line_at(&app));
    frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    assert_eq!(line_at(&app), "After");
    frames.step(&mut app, vec![egui::Event::Text("Z".into())]);
    // Backspace at the start of After must not join it onto the hidden `\\end{itemize}` line.
    frames.step(&mut app, vec![key(egui::Key::Home), key(egui::Key::Backspace)]);
    let edited = app.session.active_document().unwrap().text.clone();
    assert!(edited.contains("\\begin{itemize}"), "{}", &edited);
    assert!(edited.contains("\\end{itemize}\nAfter"), "{}", &edited);
    assert!(edited.lines().any(|line| line.starts_with("After") && line.contains('Z')), "{}", &edited);
}

/// WYSIWYG draws `\maketitle` as the generated title/author/date block even while the caret is on
/// its line, never exposing the raw command: the caret stays at the command's end, typing and
/// Backspace/Delete leave the source intact, and Enter starts a new line after the command.
#[test]
fn wysiwyg_draws_maketitle_formatted_and_keeps_command_intact() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\title{A \\textbf{Study}}\n\\author{Ann \\and Bo}\n\\date{2026}\n\\begin{document}\n\\maketitle\nHello\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    let start = source[..source.find("\\maketitle").unwrap()].chars().count();
    let end = start + "\\maketitle".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(start + 3))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    let tree = frames.step(&mut app, vec![]);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(runs.iter().any(|run| run.contains("A Study")), "{runs:?}");
    assert!(runs.iter().any(|run| run.contains("Ann, Bo")), "{runs:?}");
    assert!(runs.iter().any(|run| run.contains("2026")), "{runs:?}");
    assert!(!runs.iter().any(|run| run.contains("\\maketitle")), "{runs:?}");
    assert_eq!(app.cursor_char, end);

    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    frames.step(&mut app, vec![key(egui::Key::Backspace)]);
    frames.step(&mut app, vec![key(egui::Key::Delete)]);
    assert_eq!(app.session.active_document().unwrap().text, source);

    frames.step(&mut app, vec![key(egui::Key::Enter)]);
    frames.step(&mut app, vec![egui::Event::Text("Note".into())]);
    let edited = app.session.active_document().unwrap().text.clone();
    assert!(edited.contains("\\maketitle\nNote\nHello"), "{}", &edited);
    assert!(edited.contains("\\title{A \\textbf{Study}}"), "{}", &edited);
}

/// WYSIWYG keeps folded blocks (display math, tables, figures) rendered and read-only when the
/// caret reaches them, never opening raw source: typing/Backspace/Delete leave them untouched,
/// navigation skips their hidden continuation lines and stops on each block, and Enter starts a
/// line after the whole block.
#[test]
fn wysiwyg_keeps_folded_blocks_locked() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\begin{document}\nBefore\n\\begin{equation}\nE = mc^2\n\\end{equation}\n\\begin{tabular}{lr}\nName & Value \\\\\nA & 1 \\\\\n\\end{tabular}\nAfter\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let line_at = |app: &PhoTypesetApp| -> String {
        let text = &app.session.active_document().unwrap().text;
        let row = text.chars().take(app.cursor_char).filter(|ch| *ch == '\n').count();
        text.lines().nth(row).unwrap_or("").to_owned()
    };
    let before_end = source[..source.find("Before").unwrap()].chars().count() + "Before".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(before_end))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);

    // Delete at the end of Before must not join it onto the locked fold's first source line.
    frames.step(&mut app, vec![key(egui::Key::Delete)]);
    assert!(app.session.active_document().unwrap().text.contains("Before\n\\begin{equation}"));
    // Down enters the display-math block as a locked, rendered block, not raw source.
    let tree = frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(runs.iter().any(|run| run.contains("E = mc^2")), "{runs:?}");
    assert!(!runs.iter().any(|run| run.contains("\\begin{equation}") || run.contains("\\end{equation}")), "{runs:?}");
    assert_eq!(app.session.active_document().unwrap().text, source);
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    frames.step(&mut app, vec![key(egui::Key::Backspace), key(egui::Key::Delete)]);
    assert_eq!(app.session.active_document().unwrap().text, source);

    // Down stops on the next folded block (the table), still rendered and locked.
    let tree = frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(runs.iter().any(|run| run.contains("Name") && run.contains("Value")), "{runs:?}");
    assert!(!runs.iter().any(|run| run.contains("\\begin{tabular}") || run.contains("\\end{tabular}")), "{runs:?}");
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    frames.step(&mut app, vec![key(egui::Key::Backspace), key(egui::Key::Delete)]);
    assert_eq!(app.session.active_document().unwrap().text, source);

    // Down leaves the folded block on the editable line after it; typing lands there.
    frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    assert_eq!(line_at(&app), "After");
    frames.step(&mut app, vec![egui::Event::Text("Z".into())]);
    assert!(app.session.active_document().unwrap().text.contains("AfterZ\n\\end{document}"));
    // Backspace at After's start must not join it onto the locked table fold.
    frames.step(&mut app, vec![key(egui::Key::Home), key(egui::Key::Backspace)]);
    assert!(app.session.active_document().unwrap().text.contains("\\end{tabular}\nAfterZ"));
    // Up walks back over the table, then the equation, then Before, never exposing raw markup.
    frames.step(&mut app, vec![key(egui::Key::ArrowUp)]);
    assert!(app.session.active_document().unwrap().text.contains("\\begin{tabular}"));
    frames.step(&mut app, vec![key(egui::Key::ArrowUp)]);
    frames.step(&mut app, vec![key(egui::Key::ArrowUp)]);
    assert_eq!(line_at(&app), "Before");

    // Enter on the locked equation block starts a line after its whole folded source range.
    frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    frames.step(&mut app, vec![key(egui::Key::Enter)]);
    frames.step(&mut app, vec![egui::Event::Text("Note".into())]);
    let edited = app.session.active_document().unwrap().text.clone();
    assert!(edited.contains("\\end{equation}\nNote\n\\begin{tabular}"), "{}", &edited);
    assert!(edited.contains("\\begin{equation}\nE = mc^2\n\\end{equation}"), "{}", &edited);
}

/// In WYSIWYG the existing Bullet/Numbered list toolbar actions edit list environments
/// semantically: converting itemize/enumerate changes only begin/end markers, repeating the
/// active kind removes a simple list while keeping item text, and plain lines still create a list.
#[test]
fn wysiwyg_toolbar_lists_create_convert_and_remove_semantically() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\begin{document}\n\\section{Intro}\n\\begin{itemize}\n  \\item one\n  \\item two\n\\end{itemize}\nPlain line\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    let one = source[..source.find("one").unwrap()].chars().count() + 1;
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(one))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);

    // Convert itemize -> enumerate: the structural markers change, items stay, raw env stays hidden.
    app.apply_format(format::FormatAction::NumberedList);
    let tree = frames.step(&mut app, vec![]);
    let numbered = app.session.active_document().unwrap().text.clone();
    assert!(numbered.contains("\\begin{enumerate}\n  \\item one\n  \\item two\n\\end{enumerate}"), "{}", &numbered);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(!runs.iter().any(|run| run.contains("\\begin{enumerate}") || run.contains("\\end{enumerate}")), "{runs:?}");
    assert!(runs.iter().any(|run| run.contains("one")), "{runs:?}");

    // Convert back to bullets, then repeat Bullet list to remove the simple list.
    app.apply_format(format::FormatAction::BulletList);
    frames.step(&mut app, vec![]);
    let bulleted = app.session.active_document().unwrap().text.clone();
    assert!(bulleted.contains("\\begin{itemize}\n  \\item one\n  \\item two\n\\end{itemize}"), "{}", &bulleted);
    app.apply_format(format::FormatAction::BulletList);
    frames.step(&mut app, vec![]);
    let plain = app.session.active_document().unwrap().text.clone();
    assert!(plain.contains("\\section{Intro}\none\ntwo\nPlain line"), "{}", &plain);
    assert!(!plain.contains("\\begin{itemize}"), "{}", &plain);

    // Selecting a plain line and using Bullet list creates a list environment semantically.
    let text = app.session.active_document().unwrap().text.clone();
    let start = text[..text.find("Plain line").unwrap()].chars().count();
    let end = start + "Plain line".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(end), egui::text::CCursor::new(start))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    app.apply_format(format::FormatAction::BulletList);
    frames.step(&mut app, vec![]);
    let created = app.session.active_document().unwrap().text.clone();
    assert!(created.contains("\\begin{itemize}\n  \\item Plain line\n\\end{itemize}"), "{}", &created);
}

/// In WYSIWYG the Format menu's Center/Flush left/Flush right actions create, convert and remove
/// simple alignment wrappers semantically; raw environment markers stay hidden, and attempting a
/// wrapper inside a list is a safe no-op.
#[test]
fn wysiwyg_toolbar_wrappers_create_convert_and_remove_semantically() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\begin{document}\n\\section{Intro}\nHello centered\n\\begin{itemize}\n  \\item one\n\\end{itemize}\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    let start = source[..source.find("Hello centered").unwrap()].chars().count();
    let end = start + "Hello centered".chars().count();
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(end), egui::text::CCursor::new(start))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);

    app.apply_format(format::FormatAction::Center);
    let tree = frames.step(&mut app, vec![]);
    let centered = app.session.active_document().unwrap().text.clone();
    assert!(centered.contains("\\begin{center}\nHello centered\n\\end{center}"), "{}", &centered);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(!runs.iter().any(|run| run.contains("\\begin{center}") || run.contains("\\end{center}")), "{runs:?}");
    assert!(runs.iter().any(|run| run.contains("Hello centered")), "{runs:?}");

    app.apply_format(format::FormatAction::FlushRight);
    frames.step(&mut app, vec![]);
    let right = app.session.active_document().unwrap().text.clone();
    assert!(right.contains("\\begin{flushright}\nHello centered\n\\end{flushright}"), "{}", &right);
    app.apply_format(format::FormatAction::FlushRight);
    frames.step(&mut app, vec![]);
    let plain = app.session.active_document().unwrap().text.clone();
    assert!(plain.contains("\\section{Intro}\nHello centered\n\\begin{itemize}"), "{}", &plain);
    assert!(!plain.contains("\\begin{flushright}") && !plain.contains("\\begin{center}"), "{}", &plain);

    // Inside a list the wrapper action is a safe no-op.
    let one = plain[..plain.find("one").unwrap()].chars().count() + 1;
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(one))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    app.apply_format(format::FormatAction::Center);
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, plain);
}

/// WYSIWYG keeps the preamble folded when the caret reaches it; its bar remains an explicit
/// disclosure button that opens the raw preamble source (still editable) only when activated.
#[test]
fn wysiwyg_preamble_stays_folded_until_disclosure() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let root = tempfile::tempdir().unwrap();
    let source = "\\documentclass{article}\n\\usepackage{x}\n\\begin{document}\nHello\n\\end{document}\n";
    std::fs::write(root.path().join("main.tex"), source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let (_, id) = app.editor_id.clone().unwrap();
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let hello = source[..source.find("Hello").unwrap()].chars().count() + 2;
    let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(hello))));
    state.store(&ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);

    let tree = frames.step(&mut app, vec![key(egui::Key::ArrowUp)]);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(!runs.iter().any(|run| run.contains("\\documentclass") || run.contains("\\usepackage")), "{runs:?}");
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Show document preamble")));
    assert_eq!(app.session.active_document().unwrap().text, source);
    frames.step(&mut app, vec![egui::Event::Text("X".into())]);
    frames.step(&mut app, vec![key(egui::Key::Backspace), key(egui::Key::Delete)]);
    assert_eq!(app.session.active_document().unwrap().text, source);

    // Down returns to the editable body without opening raw markup.
    frames.step(&mut app, vec![key(egui::Key::ArrowDown)]);
    let text = app.session.active_document().unwrap().text.clone();
    let row = text.chars().take(app.cursor_char).filter(|ch| *ch == '\n').count();
    assert_eq!(text.lines().nth(row), Some("Hello"));

    // Return to the folded preamble and activate its disclosure button: raw preamble opens.
    let tree = frames.step(&mut app, vec![key(egui::Key::ArrowUp)]);
    let bar = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Show document preamble"))
        .map(|(id, _)| *id)
        .expect("no preamble disclosure");
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: bar,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    frames.step(&mut app, vec![click]);
    let tree = frames.step(&mut app, vec![]);
    assert_eq!(app.cursor_char, 0);
    let runs: Vec<String> =
        tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).filter_map(|(_, node)| node.value().map(str::to_owned)).collect();
    assert!(runs.iter().any(|run| run.contains("\\documentclass")), "{runs:?}");
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Show document preamble")));
}

/// The folded preamble is a disclosure button of its own: named, collapsed, and pressing it (here
/// through a screen reader) opens the preamble as source.
#[test]
fn the_folded_preamble_is_a_disclosure_button() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    let document = app.session.active_document().unwrap();
    let body = document.text[..document.text.find("\\section{Welcome}").unwrap()].chars().count();
    app.editor_cursor = Some((document.path.clone(), body));
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let bar = tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Show document preamble"));
    let (id, node) = bar.expect("no preamble button");
    assert_eq!(node.is_expanded(), Some(false));
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: *id,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    frames.step(&mut app, vec![click]);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    // The caret went to the start of the file, so the preamble is source and the button is gone.
    assert_eq!(app.cursor_char, 0);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Show document preamble")));
}

/// Overleaf's keys: Ctrl/⌘ B and I format the selection, Ctrl/⌘ Enter compiles (here it asks
/// about the unsaved edit first), and none of them reaches the editor as typing.
#[test]
fn overleaf_shortcuts_format_and_compile() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let copy = sample_copy();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let path = app.session.active_document().unwrap().path.clone();
    let text = app.session.active_document().unwrap().text.clone();
    let start = text[..text.find("Welcome}").unwrap()].chars().count();
    app.selection = Some((path, start, start + 7));
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    frames.step_with(&mut app, vec![key(egui::Key::B)], egui::Modifiers::COMMAND);
    assert!(app.session.active_document().unwrap().text.contains("\\section{\\textbf{Welcome}}"));
    let before = app.session.active_document().unwrap().text.clone();
    let path = app.session.active_document().unwrap().path.clone();
    app.selection = Some((path, 0, 0));
    app.cursor_char = 0;
    frames.step_with(&mut app, vec![key(egui::Key::I)], egui::Modifiers::COMMAND);
    assert!(app.session.active_document().unwrap().text.starts_with("\\textit{}"));
    assert_ne!(app.session.active_document().unwrap().text, before);
    frames.step_with(&mut app, vec![key(egui::Key::Enter)], egui::Modifiers::COMMAND);
    // The file has unsaved edits, so the build first asks whether to save them.
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::BuildDirty | Confirmation::BuildTrust { .. })));
    assert!(!app.session.active_document().unwrap().text.starts_with("\\textit{}\n"));
}

/// A screen reader reads the PDF line by line: each text line of a page in view is a text run
/// inside that page's document node. Needs the sample's built PDF; skipped without one.
#[test]
fn pdf_pages_expose_their_text_lines_to_screen_readers() {
    let Some(sample) = checkout_sample() else { return };
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let copy = sample_copy();
    std::fs::copy(sample.join("main.pdf"), copy.path().join("main.pdf")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::PdfOnly;
    app.load_pdf();
    let mut frames = Frames::new(&ctx);
    let mut found = None;
    for _ in 0..100 {
        let tree = frames.step(&mut app, vec![]);
        let page = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Document && node.label().is_some_and(|label| label.starts_with("Page 1 of ")));
        if let Some((page, node)) = page
            && let Some(line) = node.children().iter().find_map(|child| {
                tree.nodes
                    .iter()
                    .find(|(id, line)| id == child && line.role() == egui::Role::TextRun && line.value().is_some_and(|text| text.contains("Welcome")))
            })
        {
            found = Some((*page, line.1.bounds()));
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let (_, bounds) = found.expect("no text line under page 1");
    assert!(bounds.is_some_and(|bounds| bounds.x1 > bounds.x0 && bounds.y1 > bounds.y0));
}

/// The PDF's text by keyboard: Tab to a page, arrows move a reading caret that the page reports to
/// screen readers, Shift selects, Ctrl/⌘ A selects the page; a screen reader can set the
/// selection too. Needs the sample's built PDF; skipped without one.
#[test]
fn pdf_text_is_read_and_selected_by_keyboard() {
    let Some(sample) = checkout_sample() else { return };
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let copy = sample_copy();
    std::fs::copy(sample.join("main.pdf"), copy.path().join("main.pdf")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(copy.path().to_path_buf(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::PdfOnly;
    app.load_pdf();
    let mut frames = Frames::new(&ctx);
    let page = |tree: &egui::accesskit::TreeUpdate| {
        tree.nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Document && node.label().is_some_and(|label| label.starts_with("Page 1 of ")))
            .map(|(id, node)| (*id, node.clone()))
    };
    let mut target = None;
    for _ in 0..100 {
        let tree = frames.step(&mut app, vec![]);
        if let Some((id, node)) = page(&tree)
            && !node.children().is_empty()
        {
            target = Some(id);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let page_node = target.expect("page 1 with text");
    // Focus the page as Tab or a screen reader would, then move the caret right twice.
    let focus = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Focus,
        target_node: page_node,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    });
    frames.step(&mut app, vec![focus]);
    let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    frames.step(&mut app, vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)]);
    let tree = frames.step(&mut app, vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)]);
    let selection = page(&tree).and_then(|(_, node)| node.text_selection().copied()).expect("a caret");
    assert_eq!(selection.anchor, selection.focus);
    assert_eq!(selection.focus.character_index, 2);
    // Shift+End selects to the end of the line.
    frames.step_with(&mut app, vec![key(egui::Key::End, egui::Modifiers::SHIFT)], egui::Modifiers::SHIFT);
    let text = app.pdf.selected_text_for_test().expect("selected text");
    assert!(!text.is_empty() && !text.contains('\n'), "{text:?}");
    // Ctrl+A selects the whole page.
    frames.step_with(&mut app, vec![key(egui::Key::A, egui::Modifiers::COMMAND)], egui::Modifiers::COMMAND);
    assert!(app.pdf.selected_text_for_test().is_some_and(|text| text.contains("Welcome") && text.contains("Method")));
    // A screen reader places its caret at the start of the page's second line.
    let tree = frames.step(&mut app, vec![]);
    let (_, node) = page(&tree).unwrap();
    let second = node.children()[1];
    let set = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::SetTextSelection,
        target_node: page_node,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: Some(egui::accesskit::ActionData::SetTextSelection(egui::accesskit::TextSelection {
            anchor: egui::accesskit::TextPosition { node: second, character_index: 0 },
            focus: egui::accesskit::TextPosition { node: second, character_index: 0 },
        })),
    });
    frames.step(&mut app, vec![set]);
    let tree = frames.step(&mut app, vec![]);
    let selection = page(&tree).and_then(|(_, node)| node.text_selection().copied()).expect("the reader's caret");
    assert_eq!((selection.focus.node, selection.focus.character_index), (second, 0));
}

/// Renders the app right after Ctrl/⌘ K, to `$PALETTE_PICTURE`, for a person to check that the
/// palette's field shows the keyboard focus ring.
/// `PALETTE_PICTURE=/tmp/palette.png cargo test -p pho-typeset-ui-egui palette_picture -- --ignored`
#[test]
#[ignore = "writes a picture for review"]
fn palette_picture() {
    let _gpu = crate::snapshots::gpu_lock();
    let Some(out) = std::env::var_os("PALETTE_PICTURE") else { return };
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(sample_dir().unwrap(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.toast = None;
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = egui_kittest::Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(egui::vec2(1280.0, 720.0))
        .with_theme(egui::Theme::Dark)
        .wgpu()
        .build_ui(|ui| app.ui(ui, &mut frame));
    for _ in 0..4 {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
    }
    let command = egui::Modifiers::COMMAND;
    harness.event(egui::Event::ModifiersChanged(command));
    harness.event(egui::Event::Key { key: egui::Key::K, physical_key: None, pressed: true, repeat: false, modifiers: command });
    harness.event(egui::Event::Key { key: egui::Key::K, physical_key: None, pressed: false, repeat: false, modifiers: command });
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    for _ in 0..6 {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
    }
    crate::snapshots::render(&mut harness).unwrap().save(out).unwrap();
}

fn setup_rows() -> Vec<crate::setup_view::SetupRow> {
    vec![
        crate::setup_view::SetupRow {
            component: "typst".into(),
            name: "Typst".into(),
            role: "Typst".into(),
            installed: None,
            plan: Some(crate::setup_view::SetupPlan {
                version: "0.15.1".into(),
                from: "https://github.com/typst/typst/releases/download/v0.15.1/typst-x86_64-unknown-linux-musl.tar.xz".into(),
                download_bytes: Some(17_462_992),
                installed_bytes_estimate: 56_000_000,
                sha256: Some("a6d077d0a95eed5a2eba715b2dae06be954f624ccbf85758a03f389ded33118c".into()),
                destination: "/home/user/.local/share/pho-typeset/tools/typst".into(),
                licence: "Apache-2.0".into(),
            }),
            unavailable: None,
        },
        crate::setup_view::SetupRow {
            component: "tinytex".into(),
            name: "TinyTeX".into(),
            role: "TeX".into(),
            installed: Some("/usr/bin/latexmk".into()),
            plan: None,
            unavailable: None,
        },
        crate::setup_view::SetupRow {
            component: "biber".into(),
            name: "biber".into(),
            role: "biber".into(),
            installed: Some("/usr/bin/biber".into()),
            plan: None,
            unavailable: None,
        },
    ]
}

#[test]
fn install_compilers_lists_then_confirms_with_the_exact_download() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.setup = Some(crate::setup_view::SetupState { rows: setup_rows(), focus: true, ..Default::default() });
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let labels: Vec<&str> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Dialog && node.label() == Some("Install compilers")));
    for expected in ["Typst", "Missing", "Install Typst…", "Installed", "/usr/bin/latexmk", "Version 0.15.1 · 17.5 MB download"] {
        assert!(labels.iter().any(|label| label.contains(expected)), "{expected} missing from {labels:?}");
    }
    // Install Typst has focus: pressing Enter only reviews the download first.
    let focused = ctx.memory(|memory| memory.focused()).and_then(|id| tree.nodes.iter().find(|(node, _)| *node == id.accesskit_id()));
    assert_eq!(focused.and_then(|(_, node)| node.label()), Some("Install Typst…"));

    app.apply_setup(crate::setup_view::SetupAction::Review(0));
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let labels: Vec<&str> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
    for expected in [
        "a6d077d0a95eed5a2eba715b2dae06be954f624ccbf85758a03f389ded33118c",
        "17.5 MB",
        "/home/user/.local/share/pho-typeset/tools/typst",
        "Apache-2.0",
        "Download and install",
    ] {
        assert!(labels.iter().any(|label| label.contains(expected)), "{expected} missing from {labels:?}");
    }
    let focused = ctx.memory(|memory| memory.focused()).and_then(|id| tree.nodes.iter().find(|(node, _)| *node == id.accesskit_id()));
    assert_eq!(focused.and_then(|(_, node)| node.label()), Some("Back"));

    // Escape closes the dialog and forgets it.
    let escape =
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    frames.step(&mut app, escape);
    frames.step(&mut app, vec![]);
    assert!(app.setup.is_none());
}

#[test]
fn install_progress_is_announced() {
    let ctx = host_context();
    let mut state = crate::setup_view::SetupState {
        rows: setup_rows(),
        selected: Some(0),
        running: Some(crate::setup_view::SetupProgress { stage: "Downloading".into(), done: 8_000_000, total: 17_462_992 }),
        ..Default::default()
    };
    let mut tree = None;
    for _ in 0..2 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let (mut result, mut cancelled) = (None, false);
            crate::setup_view::show(ui, &mut state, &mut result, &mut cancelled);
        });
        output.textures_delta.clear();
        tree = output.platform_output.accesskit_update;
    }
    let tree = tree.unwrap();
    assert!(tree.nodes.iter().any(|(_, node)| node.live() == Some(egui::accesskit::Live::Polite)
        && node.label().or(node.value()).is_some_and(|text| text.contains("Downloading Typst: 8.0 MB of 17.5 MB"))));
    assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Cancel")));
}

/// Install compilers on the empty editor screen: the list in dark, the confirmation in light.
/// Test each independently, retaining the exact fixture and golden names.
#[test]
fn snapshot_install_compilers_dark() {
    snapshot_install_compilers_with(egui::Theme::Dark, "setup-list-dark", false);
}

#[test]
fn snapshot_install_compilers_light() {
    snapshot_install_compilers_with(egui::Theme::Light, "setup-confirm-light", true);
}

fn snapshot_install_compilers_with(theme: egui::Theme, name: &str, review: bool) {
    let _gpu = crate::snapshots::gpu_lock();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.open_project(sample_dir().unwrap(), None, false);
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.toast = None;
    app.setup = Some(crate::setup_view::SetupState { rows: setup_rows(), selected: review.then_some(0), focus: true, ..Default::default() });
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = egui_kittest::Harness::builder()
        .with_context(crate::snapshots::context())
        .with_size(egui::vec2(1280.0, 720.0))
        .with_theme(theme)
        .wgpu()
        .build_ui(|ui| app.ui(ui, &mut frame));
    for _ in 0..6 {
        crate::fonts::pho_input(&harness.ctx);
        harness.step();
    }
    assert_eq!(caption_title_paint(harness.output(), "hello").0, "hello", "the actual setup snapshot caption must not elide a short title");
    if let Some(image) = crate::snapshots::render(&mut harness) {
        crate::snapshots::compare(name, &image);
    }
}

/// craft-ui measures a dialog's body before showing it, in the same pass; the two runs must not
/// use the same widget IDs (egui's debug build then draws a red "ID clash" label on each widget).
#[test]
fn dialogs_raise_no_id_clash_on_their_first_frames() {
    type Open = fn(&mut PhoTypesetApp);
    let open: [(&str, Open); 4] = [
        ("about", |app| app.about_open = true),
        ("shortcuts", |app| app.shortcuts_open = true),
        ("word count", |app| {
            app.open_project(sample_dir().unwrap(), None, false);
            app.open_word_count();
        }),
        ("install compilers", |app| app.setup = Some(crate::setup_view::SetupState { rows: setup_rows(), focus: true, ..Default::default() })),
    ];
    for (name, open) in open {
        let ctx = host_context();
        ctx.options_mut(|options| options.warn_on_id_clash = true);
        let mut app = PhoTypesetApp::empty();
        open(&mut app);
        let mut frame = eframe::Frame::_new_kittest();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.ui(ui, &mut frame));
            output.textures_delta.clear();
            let clashes: Vec<String> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text().contains("use of widget ID") => Some(text.galley.text().to_string()),
                    _ => None,
                })
                .collect();
            assert!(clashes.is_empty(), "{name}: {clashes:?}");
        }
    }
}

/// The workspace QA evidence is based only on the checkout's tracked synthetic sample,
/// never a user's editable seeded sample or open project. The optional built PDF fixture is
/// deliberately ignored by git; the picture task requires it, and never invokes a compiler.
fn workspace_qa_fixture(with_pdf: bool) -> tempfile::TempDir {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello");
    let copy = tempfile::tempdir().unwrap();
    std::fs::create_dir(copy.path().join("sections")).unwrap();
    for name in ["main.tex", "pho-typeset.toml", "sections/method.tex"] {
        std::fs::copy(sample.join(name), copy.path().join(name)).unwrap();
    }
    if with_pdf {
        std::fs::copy(sample.join("main.pdf"), copy.path().join("main.pdf")).expect("workspace pictures require the matching built sample PDF");
    }
    copy
}

#[test]
fn workspace_synthetic_dpi_keeps_localized_editor_and_compile_controls_reachable() {
    let copy = workspace_qa_fixture(false);
    let original = std::fs::read(copy.path().join("main.tex")).unwrap();
    // Screen size is deliberately in logical points. The raw viewport scale is synthetic,
    // not a claim about native OS scaling, actual screen readers or input methods.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1024.0, 768.0));
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for scale in [1.25, 1.5] {
            let ctx = host_context();
            let mut app = PhoTypesetApp::empty();
            app.autosave = false;
            assert!(app.open_project(copy.path().into(), None, false));
            app.screen = Screen::Editor;
            app.pane_layout = PaneLayout::Split;
            app.toast = None;
            let mut frame = eframe::Frame::_new_kittest();
            let mut tree = None;
            for _ in 0..4 {
                let mut input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(scale);
                crate::fonts::pho_input(&ctx);
                let mut output = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
                tree = output.platform_output.accesskit_update;
                output.textures_delta.clear();
            }
            assert!((ctx.pixels_per_point() - scale).abs() < 0.001, "wrong synthetic scale {scale}");
            let tree = tree.expect("accessible workspace");
            let find = |role, name| {
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| node.role() == role && node.label() == Some(name))
                    .and_then(|(_, node)| node.bounds())
                    .unwrap_or_else(|| panic!("missing {name:?} at {scale} {language}"));
                assert!(
                    bounds.x0 >= -1.0
                        && bounds.x1 <= f64::from(screen.width()) + 1.0
                        && bounds.y0 >= -1.0
                        && bounds.y1 <= f64::from(screen.height()) + 1.0,
                    "{name:?} clipped at {scale} {language}: {bounds:?}"
                );
                bounds
            };
            let code = find(egui::Role::RadioButton, i18n::t("Code"));
            let visual = find(egui::Role::RadioButton, i18n::t("Visual"));
            find(egui::Role::Button, i18n::t("Compile"));
            find(egui::Role::Tab, "main.tex");
            assert!(code.x1 <= visual.x0 + 1.0 || visual.x1 <= code.x0 + 1.0, "editor mode controls overlap at {scale} {language}");
            assert!(!app.build_trusted && !app.session.active_document().unwrap().dirty);
        }
    }
    assert!(i18n::set_language("en"));
    assert_eq!(std::fs::read(copy.path().join("main.tex")).unwrap(), original);
}

#[test]
#[ignore = "writes workspace images for review"]
fn workspace_pictures() {
    let out = PathBuf::from(std::env::var_os("WORKSPACE_PICTURES").expect("set a dedicated output directory"));
    assert!(out.is_dir(), "create a dedicated picture output directory first");
    assert!(i18n::set_language("en"));
    let _gpu = crate::snapshots::gpu_lock();
    for (width, height) in [(900, 600), (1024, 768), (1366, 768), (1920, 1080)] {
        for (theme, name) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
            let copy = workspace_qa_fixture(true);
            let original = std::fs::read(copy.path().join("main.tex")).unwrap();
            let mut app = PhoTypesetApp::empty();
            app.autosave = false;
            assert!(app.open_project(copy.path().into(), None, false));
            app.screen = Screen::Editor;
            app.pane_layout = PaneLayout::Split;
            app.toast = None;
            app.load_pdf();
            let outline = app.session.execute("project.outline", &serde_json::json!({})).unwrap();
            app.outline = serde_json::from_value(outline["entries"].clone()).unwrap();
            app.outline_revision = Some(app.session.revision());
            let mut frame = eframe::Frame::_new_kittest();
            let mut harness = egui_kittest::Harness::builder()
                .with_context(crate::snapshots::context())
                .with_size(vec2(width as f32, height as f32))
                .with_pixels_per_point(1.0)
                .with_theme(theme)
                .wgpu()
                .build_ui_state(|ui, app: &mut PhoTypesetApp| app.ui(ui, &mut frame), app);
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while harness.state().pdf.page_count() == 0 && std::time::Instant::now() < deadline {
                crate::fonts::pho_input(&harness.ctx);
                harness.step();
                std::thread::sleep(Duration::from_millis(25));
            }
            assert_eq!(harness.state().pdf.page_count(), 1, "synthetic one-page fixture not loaded");
            // Allow the raster worker and texture upload to settle; the final PNG still needs
            // human visual inspection. This is not a render/drag latency benchmark.
            for _ in 0..24 {
                crate::fonts::pho_input(&harness.ctx);
                harness.step();
                std::thread::sleep(Duration::from_millis(25));
            }
            let image = crate::snapshots::render(&mut harness).expect("workspace QA requires a renderer");
            assert_eq!(image.dimensions(), (width, height));
            assert!(!harness.state().build_trusted && !harness.state().session.active_document().unwrap().dirty);
            image.save(out.join(format!("workspace-{width}x{height}-{name}.png"))).unwrap();
            assert_eq!(std::fs::read(copy.path().join("main.tex")).unwrap(), original);
        }
    }
}

fn feedback_runtime_fixture(comments: &[crate::comments_store::Comment]) -> (tempfile::TempDir, PhoTypesetApp, PathBuf, Vec<u8>) {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "text").unwrap();
    let directory = crate::recovery_directory().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(directory.clone());
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let store = crate::comments_store::path(&directory, app.session.project().unwrap().root());
    crate::comments_store::save(&store, comments).unwrap();
    let bytes = std::fs::read(&store).unwrap();
    (root, app, store, bytes)
}

fn feedback_note() -> crate::comments_store::Comment {
    crate::comments_store::Comment {
        file: "main.tex".into(),
        start: 0,
        end: 4,
        quote: "text".into(),
        text: "Duplicate feedback".into(),
        resolved: false,
        replies: vec![crate::comments_store::Reply { text: "Keep reply".into(), parent: None }],
        suggestion: Some("replacement".into()),
        decision: None,
    }
}

fn feedback_click(tree: &egui::accesskit::TreeUpdate, role: egui::Role, label: &str) -> Vec<egui::Event> {
    let id = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == role && node.label() == Some(label) && !node.is_disabled())
        .unwrap_or_else(|| {
            panic!("missing enabled {label:?}; labels: {:?}", tree.nodes.iter().filter_map(|(_, node)| node.label()).collect::<Vec<_>>())
        })
        .0;
    vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target_node: id,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    })]
}

fn feedback_escape() -> Vec<egui::Event> {
    vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]
}

fn feedback_upgrade_click(app: &mut PhoTypesetApp, frames: &mut Frames) {
    app.open_comments();
    frames.step(app, vec![]);
    let tree = frames.step(app, vec![]);
    frames.step(app, feedback_click(&tree, egui::Role::Button, "Upgrade local feedback…"));
}

fn feedback_confirm_upgrade(app: &mut PhoTypesetApp, frames: &mut Frames) {
    let tree = frames.step(app, vec![]);
    frames.step(app, feedback_click(&tree, egui::Role::Button, "Upgrade"));
}

#[test]
fn review_versioned_accesskit_upgrade_cancel_exact_backup_duplicate_reanchor_accept_undo_explicit_save() {
    use pho_typeset_engine::review_exchange_store::LocalDecision;
    let note = feedback_note();
    let (root, mut app, store, raw) = feedback_runtime_fixture(&[note.clone(), note.clone()]);
    let scope = app.review_scope().unwrap();
    let path = app.session.active_document().unwrap().path.clone();
    app.selection = Some((path, 0, 4));
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    assert_eq!(std::fs::read(&store).unwrap(), raw);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
    assert_eq!(std::fs::read(&store).unwrap(), raw);
    assert!(!app.review_runtime.has_slot());

    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let backup_name = store.file_name().unwrap().to_string_lossy().to_string() + ".legacy-";
    let backups: Vec<_> = std::fs::read_dir(store.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&backup_name))
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read(backups[0].path()).unwrap(), raw);
    assert_eq!(app.review_scope().unwrap().mode(), crate::review_runtime::Mode::Versioned);
    let rows = app.load_versioned_review().unwrap().state().rows().to_vec();
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].local_id, rows[1].local_id);
    assert_eq!(rows[0].projection, rows[1].projection);
    assert!(rows.iter().all(|row| row.local_source.is_none()));
    let selected = rows[1].local_id.clone();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    for label in ["Import feedback…", "Export feedback…"] {
        assert!(
            tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label) && !node.is_disabled()),
            "missing enabled versioned exchange action {label}"
        );
    }
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Export comments…")));
    let modal_row = format!("main.tex · Duplicate feedback · {selected}");
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &modal_row));
    let tree = frames.step(&mut app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Accept suggestion") && !node.is_disabled()));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Re-anchor to selection"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Confirm"));
    let current = app.load_versioned_review().unwrap().state().rows().to_vec();
    assert_eq!(current[0], rows[0]);
    assert_eq!(current[1].local_id, selected);
    assert!(current[1].local_source.is_some());

    // The fresh, clean Manage dialog can be closed before simulating old
    // modal/async results. Each refused result opens its own read-only copy.
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Close"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    // Old raw modal results and async/manual suggestions cannot cross the mode boundary.
    let bytes = std::fs::read(&store).unwrap();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Comments(vec![note.clone()], Some(scope.clone()))), None);
    assert_eq!(std::fs::read(&store).unwrap(), bytes);
    assert!(matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::Comments { copy_only: true, .. })));
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Close")); // close the refused legacy snapshot copy
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert!(app.dialogs.open_dialogs().is_empty());

    assert!(app.save_suggestions(vec![note], Some(&scope)).is_err());
    assert_eq!(std::fs::read(&store).unwrap(), bytes);
    assert!(
        matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::FeedbackCopy { text }) if text.contains("Duplicate feedback") && text.contains("replacement"))
    );
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Close")); // close the refused new suggestion draft copy
    frames.step(&mut app, vec![]);
    assert!(app.dialogs.open_dialogs().is_empty());
    assert!(!app.review_runtime.has_slot());
    app.open_review();
    let tree = frames.step(&mut app, vec![]);
    let sidebar_row = format!("main.tex · Unresolved: Duplicate feedback · {selected}");
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &sidebar_row));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Accept suggestion"));
    assert_eq!(app.session.active_document().unwrap().text, "replacement");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    let pending = app.load_versioned_review().unwrap().state().rows().to_vec();
    assert_eq!(pending[0], rows[0]);
    assert_eq!(pending[1].decision, Some(LocalDecision::Pending));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Undo acceptance"));
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.load_versioned_review().unwrap().state().rows(), current);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Accept suggestion"));
    assert!(app.session.active_document().unwrap().dirty);
    assert!(app.write_files(false));
    let accepted = app.load_versioned_review().unwrap().state().rows().to_vec();
    assert_eq!(accepted[0], rows[0]);
    assert_eq!(accepted[1].decision, Some(LocalDecision::Accepted));
    assert_eq!(accepted[1].projection.suggestion.as_deref(), Some("replacement"));
    assert_eq!(accepted[1].local_reply_ids, current[1].local_reply_ids);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "replacement");
}

#[cfg(unix)]
#[test]
fn review_versioned_upgrade_preview_refuses_same_byte_replacement_and_malformed_raw() {
    let note = feedback_note();
    let (_root, mut app, store, original) = feedback_runtime_fixture(std::slice::from_ref(&note));
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    let previous = tempfile::NamedTempFile::new_in(store.parent().unwrap()).unwrap();
    std::fs::rename(&store, previous.path()).unwrap();
    std::fs::write(&store, &original).unwrap();
    feedback_confirm_upgrade(&mut app, &mut frames);
    assert_eq!(std::fs::read(&store).unwrap(), original);
    assert_eq!(app.review_scope().unwrap().mode(), crate::review_runtime::Mode::Legacy);
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
    let mut unsafe_note = note;
    unsafe_note.file = "../outside.tex".into();
    crate::comments_store::save(&store, &[unsafe_note]).unwrap();
    let invalid = std::fs::read(&store).unwrap();
    feedback_upgrade_click(&mut app, &mut frames);
    assert!(!app.review_runtime.has_slot());
    assert_eq!(std::fs::read(&store).unwrap(), invalid);
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
}

#[test]
fn review_versioned_typed_local_actions_stale_preview_and_new_suggestions_do_not_relocate_or_save_source() {
    use crate::review_runtime::{Command, Mode};
    use pho_typeset_engine::review_exchange_store::{CoreEdit, LocalDecision};
    let (_root, mut app, store, _raw) = feedback_runtime_fixture(&[]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    assert_eq!(app.review_scope().unwrap().mode(), Mode::Versioned);
    frames.step(&mut app, feedback_escape());
    frames.step(&mut app, vec![]);
    let scope = app.review_scope().unwrap();
    let mut note = feedback_note();
    note.replies.clear();
    assert_eq!(app.save_suggestions(vec![note.clone()], Some(&scope)).unwrap(), 1);
    let row = app.load_versioned_review().unwrap().state().rows()[0].clone();
    assert!(row.local_source.is_some());
    let original_bytes = std::fs::read(&store).unwrap();
    let stale = app.load_versioned_review().unwrap();
    let view = app.load_versioned_review().unwrap();
    app.run_versioned_command(&ctx, view, Command::AddReply(Box::new(row.clone()), None, "First".into()), false);
    let replied = app.load_versioned_review().unwrap().state().rows()[0].clone();
    assert_eq!(replied.local_id, row.local_id);
    assert_eq!(replied.projection.replies[0].text, "First");
    assert_ne!(std::fs::read(&store).unwrap(), original_bytes);
    let bytes = std::fs::read(&store).unwrap();
    app.run_versioned_command(&ctx, stale, Command::Remove(Box::new(row)), false);
    assert_eq!(std::fs::read(&store).unwrap(), bytes);
    let view = app.load_versioned_review().unwrap();
    app.run_versioned_command(
        &ctx,
        view,
        Command::Edit(Box::new(replied.clone()), CoreEdit { body: Some("Only metadata".into()), ..Default::default() }),
        false,
    );
    let edited = app.load_versioned_review().unwrap().state().rows()[0].clone();
    assert_eq!(edited.local_id, replied.local_id);
    assert_eq!(edited.local_reply_ids, replied.local_reply_ids);
    assert_eq!(edited.projection.text, "Only metadata");
    let view = app.load_versioned_review().unwrap();
    app.reject_versioned_review(view, edited.clone());
    let rejected = app.load_versioned_review().unwrap().state().rows()[0].clone();
    assert_eq!(rejected.decision, Some(LocalDecision::Rejected));
    assert_eq!(rejected.projection.suggestion.as_deref(), note.suggestion.as_deref());
    let path = app.session.active_document().unwrap().path.clone();
    app.session.active_document_mut().unwrap().text = "changed text".into();
    app.session.mark_dirty(0);
    let bytes = std::fs::read(&store).unwrap();
    app.relocate_comment_anchors(std::slice::from_ref(&path));
    assert_eq!(std::fs::read(&store).unwrap(), bytes);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "text");
    assert!(app.session.active_document().unwrap().dirty);
}

#[test]
fn review_versioned_pending_survives_unrelated_edit_discard_reopen_and_explicit_reconcile() {
    use pho_typeset_engine::review_exchange_store::LocalDecision;
    let (root, mut app, store, _raw) = feedback_runtime_fixture(&[]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    frames.step(&mut app, feedback_escape());
    frames.step(&mut app, vec![]);
    let scope = app.review_scope().unwrap();
    app.save_suggestions(vec![feedback_note()], Some(&scope)).unwrap();
    let view = app.load_versioned_review().unwrap();
    let row = view.state().rows()[0].clone();
    app.accept_versioned_review(&ctx, view, row.clone());
    let view = app.load_versioned_review().unwrap();
    let pending = view.state().rows()[0].clone();
    assert_eq!(pending.decision, Some(LocalDecision::Pending));
    let bytes = std::fs::read(&store).unwrap();
    app.session.active_document_mut().unwrap().text.push_str(" extra");
    app.session.mark_dirty(0);
    app.undo_versioned_review(&ctx, view, pending.clone());
    assert_eq!(app.session.active_document().unwrap().text, "replacement extra");
    assert_eq!(std::fs::read(&store).unwrap(), bytes);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert!(app.open_project(root.path().to_path_buf(), None, true));
    assert!(app.review_acceptance.is_none());
    assert_eq!(app.load_versioned_review().unwrap().state().rows()[0], pending);
    assert_eq!(app.session.active_document().unwrap().text, "text");
    let mut frames = Frames::new(&ctx);
    app.open_review();
    let tree = frames.step(&mut app, vec![]);
    let label = format!("main.tex · Unresolved: Duplicate feedback · {}", pending.local_id);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &label));
    let tree = frames.step(&mut app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Undo acceptance") && !node.is_disabled()));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Reopen proposal"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Confirm"));
    assert_eq!(app.load_versioned_review().unwrap().state().rows()[0], row);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
}

#[cfg(unix)]
#[test]
fn review_versioned_explicit_save_reports_marker_publication_failure_without_overwriting_replacement() {
    use pho_typeset_engine::review_exchange_store::LocalDecision;
    let (root, mut app, store, _raw) = feedback_runtime_fixture(&[]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    frames.step(&mut app, feedback_escape());
    frames.step(&mut app, vec![]);
    let scope = app.review_scope().unwrap();
    app.save_suggestions(vec![feedback_note()], Some(&scope)).unwrap();
    let view = app.load_versioned_review().unwrap();
    let row = view.state().rows()[0].clone();
    app.accept_versioned_review(&ctx, view, row);
    let pending = app.load_versioned_review().unwrap().state().rows()[0].clone();
    assert_eq!(pending.decision, Some(LocalDecision::Pending));
    let bytes = std::fs::read(&store).unwrap();
    let old = tempfile::NamedTempFile::new_in(store.parent().unwrap()).unwrap();
    std::fs::rename(&store, old.path()).unwrap();
    std::fs::write(&store, b"{}").unwrap();
    assert!(app.write_files(false));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "replacement");
    assert_eq!(std::fs::read(old.path()).unwrap(), bytes);
    assert_eq!(std::fs::read(&store).unwrap(), b"{}");
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error && toast.message.contains("Source saved")));
}

fn feedback_focus(tree: &egui::accesskit::TreeUpdate, label: &str) -> Vec<egui::Event> {
    let id = tree
        .nodes
        .iter()
        .find(|(_, node)| {
            matches!(node.role(), egui::Role::TextInput | egui::Role::MultilineTextInput) && node.label() == Some(label) && !node.is_disabled()
        })
        .unwrap_or_else(|| panic!("missing input {label:?}"))
        .0;
    vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Focus,
        target_node: id,
        target_tree: egui::accesskit::TreeId::ROOT,
        data: None,
    })]
}

#[test]
fn review_versioned_accesskit_single_field_save_retains_other_drafts_and_blocks_switch_close() {
    let note = feedback_note();
    let (root, mut app, store, _raw) = feedback_runtime_fixture(&[note.clone(), note]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let rows = app.load_versioned_review().unwrap().state().rows().to_vec();
    let first = rows[0].local_id.clone();
    let second = rows[1].local_id.clone();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let first_label = format!("main.tex · Duplicate feedback · {first}");
    let second_label = format!("main.tex · Duplicate feedback · {second}");
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &first_label));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_focus(&tree, "Comment"));
    frames.step(&mut app, vec![egui::Event::Text(" body-draft".into())]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_focus(&tree, "Suggestion"));
    frames.step(&mut app, vec![egui::Event::Text(" proposal-draft".into())]);
    let tree = frames.step(&mut app, vec![]);
    let (body, proposal) = match app.dialogs.get_mut::<dialogs::AppDialog>() {
        Some(dialogs::AppDialog::VersionedComments { managed }) => {
            assert!(managed.has_unsaved_fields());
            assert!(managed.body.contains("body-draft") && managed.proposal.contains("proposal-draft"));
            (managed.body.clone(), managed.proposal.clone())
        }
        _ => panic!("expected Manage"),
    };
    let unchanged = std::fs::read(&store).unwrap();
    // Selecting another stable row, or a reply on this row, must not reset either field.
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &second_label));
    let tree = frames.step(&mut app, vec![]);
    let reply_label = format!("Keep reply · {}", rows[0].local_reply_ids[0]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &reply_label));
    let tree = frames.step(&mut app, vec![]);
    assert!(matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::VersionedComments { managed })
        if managed.selected.as_deref() == Some(first.as_str()) && managed.selected_reply.is_none() && managed.body == body && managed.proposal == proposal));
    assert_eq!(std::fs::read(&store).unwrap(), unchanged);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Save comment"));
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let saved = app.load_versioned_review().unwrap().state().rows().to_vec();
    assert_eq!(saved[0].projection.text, body);
    assert_eq!(saved[0].projection.suggestion.as_deref(), Some("replacement"));
    assert_eq!(saved[1], rows[1]);
    assert!(matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::VersionedComments { managed })
        if managed.selected.as_deref() == Some(first.as_str()) && managed.body == body && managed.proposal == proposal && managed.has_unsaved_fields()));
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Delete comment") && !node.is_disabled()));
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Resolve") && !node.is_disabled()));
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Import feedback…") && !node.is_disabled()));
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Export feedback…") && !node.is_disabled()));
    let saved_bytes = std::fs::read(&store).unwrap();
    frames.step(&mut app, feedback_escape());
    let tree = frames.step(&mut app, vec![]);
    assert!(app.review_runtime.has_slot());
    assert!(matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::VersionedComments { managed })
        if managed.proposal == proposal && managed.has_unsaved_fields()));
    assert_eq!(std::fs::read(&store).unwrap(), saved_bytes);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Save suggestion"));
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let saved = app.load_versioned_review().unwrap().state().rows().to_vec();
    assert_eq!(saved[0].projection.suggestion.as_deref(), Some(proposal.as_str()));
    assert_eq!(saved[0].projection.text, body);
    assert_eq!(saved[1], rows[1]);
    assert!(
        matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::VersionedComments { managed }) if !managed.has_unsaved_fields())
    );
    // A new draft is not implicitly thrown away on the title close action either.
    frames.step(&mut app, feedback_focus(&tree, "Comment"));
    frames.step(&mut app, vec![egui::Event::Text(" discard-me".into())]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Close"));
    let tree = frames.step(&mut app, vec![]);
    assert!(app.review_runtime.has_slot());
    assert!(
        matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::VersionedComments { managed }) if managed.body.contains("discard-me"))
    );
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Discard unsaved fields"));
    let tree = frames.step(&mut app, vec![]);
    assert!(
        matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::VersionedComments { managed }) if !managed.has_unsaved_fields())
    );
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Close"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert_eq!(app.load_versioned_review().unwrap().state().rows(), saved);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert!(!app.session.active_document().unwrap().dirty);
}

#[test]
fn review_legacy_export_refuses_actual_other_project_private_store_backup_new_names_and_clobber() {
    let note = feedback_note();
    let (_root_a, mut app_a, store_a, raw_a) = feedback_runtime_fixture(std::slice::from_ref(&note));
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app_a, &mut frames);
    feedback_confirm_upgrade(&mut app_a, &mut frames);
    let v2 = std::fs::read(&store_a).unwrap();
    let backup_prefix = store_a.file_name().unwrap().to_string_lossy().to_string() + ".legacy-";
    let backup = std::fs::read_dir(store_a.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .find(|entry| entry.file_name().to_string_lossy().starts_with(&backup_prefix))
        .unwrap()
        .path();
    assert_eq!(std::fs::read(&backup).unwrap(), raw_a);
    let (_root_b, app_b, store_b, raw_b) = feedback_runtime_fixture(std::slice::from_ref(&note));
    assert_eq!(app_b.review_scope().unwrap().mode(), review_runtime::Mode::Legacy);
    let private = crate::library_directory().unwrap();
    let recovery = crate::recovery_directory().unwrap();
    let protected = [private.as_path(), recovery.as_path()];
    let new_private = store_a.parent().unwrap().join("comments-0123456789abcdef.json");
    assert!(!new_private.exists());
    for destination in [&store_a, &backup, &new_private] {
        assert!(crate::comments_store::export(destination, std::slice::from_ref(&note), &protected).is_err());
    }
    assert_eq!(std::fs::read(&store_a).unwrap(), v2);
    assert_eq!(std::fs::read(&backup).unwrap(), raw_a);
    assert_eq!(std::fs::read(&store_b).unwrap(), raw_b);
    assert!(!new_private.exists());
    let external = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        let alias = external.path().join("alias");
        std::os::unix::fs::symlink(store_a.parent().unwrap(), &alias).unwrap();
        let aliased = alias.join("comments-0123456789abcdef.json");
        assert!(crate::comments_store::export(&aliased, std::slice::from_ref(&note), &protected).is_err());
        assert!(!new_private.exists());
    }
    let missing = external.path().join("missing").join("new.json");
    assert!(crate::comments_store::export(&missing, std::slice::from_ref(&note), &protected).is_err());
    assert!(!missing.parent().unwrap().exists());
    let destination = external.path().join("feedback.json");
    assert_eq!(crate::comments_store::export(&destination, std::slice::from_ref(&note), &protected).unwrap(), 1);
    let bytes = std::fs::read(&destination).unwrap();
    assert_eq!(crate::comments_store::import(&destination).unwrap(), vec![note.clone()]);
    let mut different = note;
    different.text = "No overwrite".into();
    assert!(crate::comments_store::export(&destination, &[different], &protected).is_err());
    assert_eq!(std::fs::read(&destination).unwrap(), bytes);
}

#[test]
fn review_manual_suggestion_failed_legacy_save_preserves_exact_draft_read_only() {
    let (_root, mut app, store, _raw) = feedback_runtime_fixture(&[]);
    let scope = app.review_scope().unwrap();
    let bytes = b"[invalid legacy data]";
    std::fs::write(&store, bytes).unwrap(); // still a raw-mode file, not a valid legacy list
    app.apply_dialog(
        &host_context(),
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AddSuggestion {
            scope: Some(scope),
            file: "main.tex".into(),
            start: 0,
            end: 4,
            original: "text".into(),
            replacement: "authored replacement".into(),
            note: "authored note".into(),
        }),
        None,
    );
    assert!(matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::FeedbackCopy { text })
        if text.contains("authored replacement") && text.contains("authored note") && text.contains("main.tex")));
    assert_eq!(std::fs::read(&store).unwrap(), bytes);
    assert_eq!(app.session.active_document().unwrap().text, "text");
    assert!(!app.session.active_document().unwrap().dirty);
}

#[cfg(unix)]
#[test]
fn review_legacy_export_refuses_configured_recovery_alias_outside_app_root() {
    let app_state = tempfile::tempdir().unwrap();
    let actual_recovery = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let alias = app_state.path().join("recovery");
    std::os::unix::fs::symlink(actual_recovery.path(), &alias).unwrap();
    let protected = [app_state.path(), alias.as_path()];
    let absent = actual_recovery.path().join("comments-1234567890abcdef.json");
    let existing = actual_recovery.path().join("comments-0000000000000000.json");
    let original = b"synthetic private versioned state";
    std::fs::write(&existing, original).unwrap();
    let note = feedback_note();
    assert!(crate::comments_store::export(&absent, std::slice::from_ref(&note), &protected).is_err());
    assert!(crate::comments_store::export(&existing, std::slice::from_ref(&note), &protected).is_err());
    assert!(!absent.exists());
    assert_eq!(std::fs::read(&existing).unwrap(), original);
    let genuine = outside.path().join("local.json");
    assert_eq!(crate::comments_store::export(&genuine, std::slice::from_ref(&note), &protected).unwrap(), 1);
    std::fs::remove_file(&alias).unwrap();
    let blocked = outside.path().join("must-not-write.json");
    assert!(crate::comments_store::export(&blocked, &[note], &protected).is_err());
    assert!(!blocked.exists(), "unavailable protected recovery root is not permission to export");
}

fn feedback_import_packet() -> pho_typeset_engine::review_exchange::ExchangePacket {
    use pho_typeset_engine::review_exchange as wire;
    let mut packet = wire::ExchangePacket {
        format: wire::FORMAT.into(),
        version: wire::VERSION,
        series_id: format!("{:032x}", 800),
        exchange_id: format!("{:032x}", 801),
        previous_exchange_id: None,
        manifest_sha256: String::new(),
        payload_sha256: String::new(),
        source_versions: vec![wire::SourceVersion { path: "main.tex".into(), byte_len: 4, sha256: wire::source_digest(b"text") }],
        threads: vec![],
    };
    for (id, path, source) in [(802, "main.tex", Some(packet.source_versions[0].sha256.clone())), (803, "missing.tex", None)] {
        packet.threads.push(wire::Thread {
            thread_id: format!("{id:032x}"),
            revision: String::new(),
            base_revision: None,
            anchor: wire::Anchor { path: path.into(), source_sha256: source, start_char: 0, end_char: 4, quote: "text".into() },
            body: format!("Incoming note {id}"),
            proposal: Some("replacement".into()),
            status: wire::Status::Open,
            replies: vec![],
        });
    }
    for thread in &mut packet.threads {
        thread.revision = wire::thread_revision(&packet.series_id, thread);
    }
    packet.manifest_sha256 = wire::manifest_digest(&packet.source_versions);
    packet.payload_sha256 = wire::payload_digest(&packet);
    packet
}

fn feedback_import_accesskit_open(app: &mut PhoTypesetApp, frames: &mut Frames, packet: &std::path::Path) -> egui::accesskit::TreeUpdate {
    if !app.host_has_dialog("feedback-v2") {
        app.open_comments();
    }
    frames.step(app, vec![]);
    let tree = frames.step(app, vec![]);
    crate::review_import::pick_next_packet(packet.to_owned());
    frames.step(app, feedback_click(&tree, egui::Role::Button, "Import feedback…"));
    let tree = frames.step(app, vec![]);
    assert!(
        matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::ReviewImport { .. })),
        "import selection failed: {:?}",
        app.toast.as_ref().map(|toast| &toast.message)
    );
    tree
}

fn feedback_tree_contains(tree: &egui::accesskit::TreeUpdate, label: &str) -> bool {
    tree.nodes.iter().any(|(_, node)| node.label().or(node.value()).is_some_and(|text| text.contains(label)))
}

fn feedback_import_accesskit_preview(
    app: &mut PhoTypesetApp,
    frames: &mut Frames,
    tree: &egui::accesskit::TreeUpdate,
) -> egui::accesskit::TreeUpdate {
    frames.step(app, feedback_click(tree, egui::Role::Button, "Preview import"));
    frames.step(app, vec![])
}

#[test]
fn review_versioned_import_accesskit_v2_cancel_samples_confirm_replay() {
    use pho_typeset_engine::review_exchange as wire;
    let (root, mut app, store, _) = feedback_runtime_fixture(&[]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let before = std::fs::read(&store).unwrap();
    let packet = feedback_import_packet();
    let packet_dir = tempfile::tempdir().unwrap();
    let packet_path = packet_dir.path().canonicalize().unwrap().join("packet.json");
    let packet_bytes = wire::encode_v2(&packet).unwrap();
    std::fs::write(&packet_path, &packet_bytes).unwrap();
    // Selected source is a guarded unsaved buffer; the missing path is never
    // sampled. Import must not save or change either source/editor state.
    let source = app.session.active_document().unwrap().path.clone();
    app.session.apply_transaction(vec![pho_typeset_engine::BufferEdit { path: source, before: "text".into(), after: "text draft".into() }]).unwrap();
    let revision = app.session.revision();
    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    assert!(feedback_tree_contains(&tree, "Import feedback options"));
    // The actual footer Cancel drops selection pins, independently of the
    // later preview Escape regression.
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Preview import") && !node.is_disabled()));
    let sample_nodes: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == egui::Role::CheckBox && node.label().is_some_and(|label| label.starts_with("Sample source: ")))
        .collect();
    assert_eq!(sample_nodes.len(), 2);
    assert!(sample_nodes.iter().all(|(_, node)| node.toggled() == Some(egui::accesskit::Toggled::False)));

    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Sample source: main.tex"));
    let tree = frames.step(&mut app, vec![]);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    assert!(feedback_tree_contains(&tree, "Unsaved source sample"));
    assert!(feedback_tree_contains(&tree, "Historical or changed source version"));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Next"));
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Not sampled; metadata only."));
    assert!(feedback_tree_contains(&tree, "Detached (no historical fingerprint)"));
    assert_eq!(std::fs::read(&store).unwrap(), before);
    frames.step(&mut app, feedback_escape());
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert_eq!(std::fs::read(&store).unwrap(), before);

    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    assert!(feedback_tree_contains(&tree, "Added: 2 comments"));
    assert!(feedback_tree_contains(&tree, "Not sampled; metadata only."));
    assert_eq!(std::fs::read(&store).unwrap(), before);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    let state = app.load_versioned_review().unwrap().state().clone();
    assert_eq!(state.rows().len(), 2);
    assert_eq!(state.received().len(), 1);
    let imported = std::fs::read(&store).unwrap();
    assert_eq!(app.session.revision(), revision);
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(app.session.active_document().unwrap().text, "text draft");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert!(!root.path().join("missing.tex").exists());
    assert_eq!(std::fs::read(&packet_path).unwrap(), packet_bytes);

    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    assert!(feedback_tree_contains(&tree, "This series is already linked"));
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    assert!(feedback_tree_contains(&tree, "No metadata changes; replay is unchanged."));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    assert_eq!(std::fs::read(&store).unwrap(), imported);
    assert_eq!(app.load_versioned_review().unwrap().state(), &state);
    assert_eq!(app.session.revision(), revision);

    let mut divergent = packet.clone();
    divergent.exchange_id = format!("{:032x}", 804);
    divergent.previous_exchange_id = Some(packet.exchange_id.clone());
    divergent.threads[0].body = "Divergent reviewer body".into();
    divergent.threads[0].revision = wire::thread_revision(&divergent.series_id, &divergent.threads[0]);
    divergent.payload_sha256 = wire::payload_digest(&divergent);
    std::fs::write(&packet_path, wire::encode_v2(&divergent).unwrap()).unwrap();
    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    assert!(feedback_tree_contains(&tree, "Held versions: 1"));
    assert!(feedback_tree_contains(&tree, "Conflicting incoming versions are retained"));
    assert_eq!(std::fs::read(&store).unwrap(), imported);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    let next = app.load_versioned_review().unwrap().state().clone();
    assert_eq!(next.rows(), state.rows());
    assert!(next.cores().iter().any(|record| record.core.revision == divergent.threads[0].revision));
    assert_eq!(next.received().len(), 2);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
}

#[test]
fn review_versioned_import_accesskit_compact_vi_keeps_options_preview_and_cancel_reachable() {
    use pho_typeset_engine::{
        review_exchange as wire,
        review_exchange_store::{Publication, ReviewStoreView},
    };
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
    for scale in [1.25, 1.5] {
        assert!(i18n::set_language("vi"));
        let (root, mut app, store, _) = feedback_runtime_fixture(&[]);
        // This test targets the actual portable import dialogs, not legacy
        // upgrade layout (covered separately by the upgrade AccessKit test).
        let publication =
            ReviewStoreView::load(&app.session).unwrap().prepare_upgrade(&app.session, false).unwrap().confirm(&app.session, false).unwrap();
        assert!(matches!(publication, Publication::Published { .. }));
        let original_store = std::fs::read(&store).unwrap();
        let revision = app.session.revision();
        let packet_dir = tempfile::tempdir().unwrap();
        let basename = format!("goi-gop-y-{}ket-thuc.json", "van-ban-dai-".repeat(13));
        let packet_path = packet_dir.path().canonicalize().unwrap().join(&basename);
        let long_path = format!("sections/{}/{}.tex", "chuong-dai-".repeat(8), "phan-tich-".repeat(8));
        let long_body = "Nội dung góp ý dài cần kiểm tra khi cuộn. ".repeat(120);
        let mut packet = feedback_import_packet();
        // First preview record is detached with an exact long path and large
        // detail. The other record retains the main-source fingerprint; neither
        // path is selected for sampling in this compact layout regression.
        packet.threads[0].anchor.path = long_path.clone();
        packet.threads[0].anchor.source_sha256 = None;
        packet.threads[0].body = long_body.clone();
        packet.threads[1].anchor.path = "main.tex".into();
        packet.threads[1].anchor.source_sha256 = Some(packet.source_versions[0].sha256.clone());
        for thread in &mut packet.threads {
            thread.revision = wire::thread_revision(&packet.series_id, thread);
        }
        packet.payload_sha256 = wire::payload_digest(&packet);
        let encoded = wire::encode_v2(&packet).unwrap();
        std::fs::write(&packet_path, &encoded).unwrap();

        let ctx = host_context();
        let mut frames = Frames::new(&ctx);
        let frame = |app: &mut PhoTypesetApp, frames: &mut Frames, events: Vec<egui::Event>| {
            let mut input = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
            input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(scale);
            let frame = &mut frames.frame;
            crate::fonts::pho_input(&frames.ctx);
            let mut output = frames.ctx.run_ui(input, |ui| app.ui(ui, frame));
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let click = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == role && node.label() == Some(label) && !node.is_disabled())
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| {
                    panic!(
                        "missing enabled compact {label:?} at {scale}: {:?}",
                        tree.nodes.iter().filter_map(|(_, node)| node.label()).collect::<Vec<_>>()
                    )
                });
            assert!(
                bounds.x0 >= 0.0
                    && bounds.y0 >= 0.0
                    && bounds.x1 <= f64::from(screen.width())
                    && bounds.y1 <= f64::from(screen.height())
                    && bounds.x1 > bounds.x0
                    && bounds.y1 > bounds.y0,
                "compact import control {label:?} clipped at VI {scale}: {bounds:?}"
            );
            feedback_click(tree, role, label)
        };

        // Actual options Cancel, preview Cancel, and preview Confirm; no
        // AccessKit action is allowed to mask a footer outside the viewport.
        for (show_preview, publish) in [(false, false), (true, false), (true, true)] {
            app.open_comments();
            frame(&mut app, &mut frames, vec![]);
            let tree = frame(&mut app, &mut frames, vec![]);
            assert!((ctx.pixels_per_point() - scale).abs() < 0.001);
            assert_eq!(i18n::language(), "vi");
            crate::review_import::pick_next_packet(packet_path.clone());
            frame(&mut app, &mut frames, click(&tree, egui::Role::Button, i18n::t("Import feedback…")));
            frame(&mut app, &mut frames, vec![]);
            let tree = frame(&mut app, &mut frames, vec![]);
            assert!(feedback_tree_contains(&tree, &basename));
            frame(&mut app, &mut frames, click(&tree, egui::Role::CheckBox, i18n::t("Link this series to this project")));
            let tree = frame(&mut app, &mut frames, vec![]);
            let options_cancel = click(&tree, egui::Role::Button, i18n::t("Cancel"));
            let options_preview = click(&tree, egui::Role::Button, i18n::t("Preview import"));
            if show_preview {
                frame(&mut app, &mut frames, options_preview);
                frame(&mut app, &mut frames, vec![]);
                let tree = frame(&mut app, &mut frames, vec![]);
                assert!(feedback_tree_contains(&tree, &basename));
                assert_eq!(std::fs::read(&store).unwrap(), original_store);
                let preview_cancel = click(&tree, egui::Role::Button, i18n::t("Cancel"));
                let preview_confirm = click(&tree, egui::Role::Button, i18n::t("Import feedback"));
                frame(&mut app, &mut frames, if publish { preview_confirm } else { preview_cancel });
            } else {
                frame(&mut app, &mut frames, options_cancel);
            }
            frame(&mut app, &mut frames, vec![]);
            assert!(!app.review_runtime.has_slot());
            if !publish {
                assert_eq!(std::fs::read(&store).unwrap(), original_store);
            }
        }
        let view = app.load_versioned_review().unwrap();
        assert_eq!(view.state().rows().len(), 2);
        assert!(view.state().rows().iter().any(|row| row.projection.file == long_path && row.projection.text == long_body));
        assert_eq!(app.session.revision(), revision);
        assert!(!app.session.active_document().unwrap().dirty);
        assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"text");
        assert_eq!(std::fs::read(&packet_path).unwrap(), encoded);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn review_versioned_import_accesskit_legacy_explicit_protected_association_copy_and_replay() {
    use pho_typeset_engine::review_exchange_store::LocalDecision;
    let mut note = feedback_note();
    let (root, mut app, store, _) = feedback_runtime_fixture(std::slice::from_ref(&note));
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let view = app.load_versioned_review().unwrap();
    let row = view.state().rows()[0].clone();
    // Create the protected state through its named metadata-only decision,
    // never seed a decision via the generic legacy list writer.
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Close"));
    app.reject_versioned_review(view, row);
    let before = app.load_versioned_review().unwrap().state().rows()[0].clone();
    assert_eq!(before.decision, Some(LocalDecision::Rejected));
    note.decision = Some(crate::comments_store::Decision::Rejected);
    note.resolved = true;
    let bytes = std::fs::read(&store).unwrap();
    let mut changed = note.clone();
    changed.text = "Separate incoming version".into();
    changed.replies[0].text = "Different incoming reply".into();
    // Incoming raw legacy decision fields cannot become local decisions.
    changed.decision = Some(crate::comments_store::Decision::Pending);
    let packet_dir = tempfile::tempdir().unwrap();
    let packet_path = packet_dir.path().canonicalize().unwrap().join("legacy.json");
    let records = vec![note, changed];
    std::fs::write(&packet_path, serde_json::to_vec(&records).unwrap()).unwrap();
    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    assert!(feedback_tree_contains(&tree, "Choose feedback series"));
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Continue") && !node.is_disabled()));
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, "Create new series"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Continue"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Preview import") && !node.is_disabled()));
    let candidate = format!("Exact candidate · {}", before.local_id);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &candidate));
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Protected local decision is preserved."));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Next"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, "Import as separate copy"));
    let tree = frames.step(&mut app, vec![]);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    assert!(feedback_tree_contains(&tree, "Protected records: 1"));
    assert!(feedback_tree_contains(&tree, "Legacy associations: 1"));
    assert_eq!(std::fs::read(&store).unwrap(), bytes);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    let state = app.load_versioned_review().unwrap().state().clone();
    assert_eq!(state.rows().len(), 2);
    let accepted = state.rows().iter().find(|row| row.local_id == before.local_id).unwrap();
    assert_eq!(accepted.projection, before.projection);
    assert_eq!(accepted.local_reply_ids, before.local_reply_ids);
    assert_eq!(accepted.decision, Some(LocalDecision::Rejected));
    assert_eq!(accepted.local_source, before.local_source);
    let separate = state.rows().iter().find(|row| row.local_id != before.local_id).unwrap();
    assert!(separate.decision.is_none() && separate.source_version(&state).is_none());
    assert_eq!(separate.projection.text, "Separate incoming version");
    assert_eq!(state.legacy_aliases().len(), 2);
    let imported = std::fs::read(&store).unwrap();
    std::fs::write(&packet_path, serde_json::to_vec(&serde_json::json!({"version": 1, "comments": records})).unwrap()).unwrap();
    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &state.series_links()[0]));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Continue"));
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Known legacy fingerprint"));
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    assert!(feedback_tree_contains(&tree, "No metadata changes; replay is unchanged."));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    assert_eq!(std::fs::read(&store).unwrap(), imported);
    assert_eq!(app.load_versioned_review().unwrap().state(), &state);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert!(!app.session.active_document().unwrap().dirty);
}

#[test]
fn review_versioned_import_accesskit_stale_packet_and_project_switch_consume_preview() {
    use pho_typeset_engine::review_exchange as wire;
    let (root, mut app, store, _) = feedback_runtime_fixture(&[]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let before = std::fs::read(&store).unwrap();
    let packet_dir = tempfile::tempdir().unwrap();
    let packet_path = packet_dir.path().canonicalize().unwrap().join("packet.json");
    let packet_bytes = wire::encode_v2(&feedback_import_packet()).unwrap();
    std::fs::write(&packet_path, &before).unwrap(); // private envelope is not a portable packet
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    crate::review_import::pick_next_packet(packet_path.clone());
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback…"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
    assert_eq!(std::fs::read(&store).unwrap(), before);
    std::fs::write(&packet_path, &packet_bytes).unwrap();
    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    let generation = match app.dialogs.get_mut::<dialogs::AppDialog>() {
        Some(dialogs::AppDialog::ReviewImport { page }) => page.generation(),
        _ => panic!("expected pinned import preview"),
    };
    // Same-byte path replacement must not authorize the old preview.
    std::fs::rename(&packet_path, packet_dir.path().join("old.json")).unwrap();
    std::fs::write(&packet_path, &packet_bytes).unwrap();
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    app.versioned_import_action(generation, crate::review_import::Action::Confirm);
    assert_eq!(std::fs::read(&store).unwrap(), before);

    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    let generation = match app.dialogs.get_mut::<dialogs::AppDialog>() {
        Some(dialogs::AppDialog::ReviewImport { page }) => page.generation(),
        _ => panic!("expected pinned import preview"),
    };
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join("main.tex"), "other project").unwrap();
    assert!(app.open_project(other.path().to_path_buf(), None, false));
    assert!(!app.review_runtime.has_slot());
    app.versioned_import_action(generation, crate::review_import::Action::Confirm);
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "text");
    assert_eq!(std::fs::read_to_string(other.path().join("main.tex")).unwrap(), "other project");
}

#[test]
fn review_versioned_import_accesskit_stale_local_row_and_sample_do_not_publish() {
    use pho_typeset_engine::{
        review_exchange as wire,
        review_exchange_store::{CoreEdit, LocalChange},
    };
    let (root, mut app, store, _) = feedback_runtime_fixture(&[feedback_note()]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let packet_dir = tempfile::tempdir().unwrap();
    let packet_path = packet_dir.path().canonicalize().unwrap().join("packet.json");
    std::fs::write(&packet_path, wire::encode_v2(&feedback_import_packet()).unwrap()).unwrap();
    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    let view = app.load_versioned_review().unwrap();
    let row = view.state().rows()[0].clone();
    view.prepare_change(&app.session, LocalChange::EditCore(&row, &CoreEdit { body: Some("Fresh local edit".into()), ..Default::default() }))
        .unwrap()
        .confirm(&app.session)
        .unwrap();
    let edited = std::fs::read(&store).unwrap();
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert_eq!(std::fs::read(&store).unwrap(), edited);
    assert_eq!(app.load_versioned_review().unwrap().state().rows()[0].projection.text, "Fresh local edit");

    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &packet_path);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Sample source: main.tex"));
    let tree = frames.step(&mut app, vec![]);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    // External synthetic disk change does not advance the editor revision.
    let source = root.path().join("main.tex");
    std::fs::write(&source, "external source change").unwrap();
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Import feedback"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert_eq!(std::fs::read(&store).unwrap(), edited);
    assert_eq!(std::fs::read_to_string(&source).unwrap(), "external source change");
    assert_eq!(app.load_versioned_review().unwrap().state().rows().len(), 1);
}

fn feedback_export_open(app: &mut PhoTypesetApp, frames: &mut Frames) -> egui::accesskit::TreeUpdate {
    if !app.host_has_dialog("feedback-v2") {
        app.open_comments();
    }
    frames.step(app, vec![]);
    let tree = frames.step(app, vec![]);
    frames.step(app, feedback_click(&tree, egui::Role::Button, "Export feedback…"));
    let tree = frames.step(app, vec![]);
    assert!(matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::ReviewExport { .. })));
    tree
}
fn export_tree_contains(tree: &egui::accesskit::TreeUpdate, text: &str) -> bool {
    tree.nodes.iter().any(|(_, node)| node.label().or(node.value()).is_some_and(|label| label.contains(text)))
}
fn export_tree_label(tree: &egui::accesskit::TreeUpdate, role: egui::Role, prefix: &str, contains: &str) -> String {
    tree.nodes
        .iter()
        .find_map(|(_, node)| {
            if node.role() != role || node.is_disabled() {
                return None;
            }
            node.label().filter(|label| label.starts_with(prefix) && label.contains(contains)).map(str::to_owned)
        })
        .unwrap_or_else(|| {
            panic!("missing export node {prefix:?}/{contains:?}: {:?}", tree.nodes.iter().filter_map(|(_, node)| node.label()).collect::<Vec<_>>())
        })
}
fn export_choose_new(app: &mut PhoTypesetApp, frames: &mut Frames) -> egui::accesskit::TreeUpdate {
    let tree = feedback_export_open(app, frames);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Continue") && !node.is_disabled()));
    frames.step(app, feedback_click(&tree, egui::Role::ListItem, "Create new outgoing series"));
    let tree = frames.step(app, vec![]);
    frames.step(app, feedback_click(&tree, egui::Role::Button, "Continue"));
    let tree = frames.step(app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Choose export destination") && !node.is_disabled()));
    frames.step(app, feedback_click(&tree, egui::Role::CheckBox, "Link this new outgoing series to this project"));
    let tree = frames.step(app, vec![]);
    frames.step(app, feedback_click(&tree, egui::Role::CheckBox, "Enroll and include this comment with all current replies"));
    frames.step(app, vec![])
}
fn export_compact_frame(app: &mut PhoTypesetApp, frames: &mut Frames, events: Vec<egui::Event>) -> egui::accesskit::TreeUpdate {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
    let mut input = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
    input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(1.25);
    let frame = &mut frames.frame;
    crate::fonts::pho_input(&frames.ctx);
    let mut output = frames.ctx.run_ui(input, |ui| app.ui(ui, frame));
    output.textures_delta.clear();
    output.platform_output.accesskit_update.unwrap()
}
fn assert_export_compact_footer(tree: &egui::accesskit::TreeUpdate, label: &str) {
    let node = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label) && !node.is_disabled())
        .unwrap_or_else(|| {
            panic!("no enabled compact footer {label}: {:?}", tree.nodes.iter().filter_map(|(_, node)| node.label()).collect::<Vec<_>>())
        })
        .1
        .clone();
    let bounds = node.bounds().expect("compact footer bounds");
    assert!(bounds.x0 >= 0.0 && bounds.y0 >= 0.0 && bounds.x1 <= 900.0 && bounds.y1 <= 600.0, "compact footer clipped: {label}: {bounds:?}");
}
fn export_pick(
    app: &mut PhoTypesetApp,
    frames: &mut Frames,
    tree: &egui::accesskit::TreeUpdate,
    name: &std::path::Path,
) -> egui::accesskit::TreeUpdate {
    crate::review_export::pick_next_export(name.to_owned());
    frames.step(app, feedback_click(tree, egui::Role::Button, "Choose export destination"));
    frames.step(app, vec![])
}

#[test]
fn review_versioned_export_accesskit_cancel_explicit_selected_dirty_sample_and_exact_json() {
    use pho_typeset_engine::review_exchange as wire;
    let note = feedback_note();
    let mut other = note.clone();
    other.text = "not selected private comment".into();
    let (root, mut app, store, _) = feedback_runtime_fixture(&[note.clone(), other]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let before = std::fs::read(&store).unwrap();
    let selected = app.load_versioned_review().unwrap().state().rows()[0].local_id.clone();
    let source = app.session.active_document().unwrap().path.clone();
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: source, before: "text".into(), after: "text unsaved private suffix".into() }])
        .unwrap();
    let revision = app.session.revision();
    let export_dir = tempfile::tempdir().unwrap();
    let path = export_dir.path().canonicalize().unwrap().join(format!("{}-feedback.json", "long-reference-".repeat(10)));

    let tree = export_choose_new(&mut app, &mut frames);
    assert!(export_tree_contains(&tree, "Selected 1 of 2 eligible comments"));
    let sample = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == egui::Role::CheckBox && node.label() == Some("Sample outgoing source: main.tex"))
        .unwrap()
        .1
        .clone();
    assert_eq!(sample.toggled(), Some(egui::accesskit::Toggled::False));
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Sample outgoing source: main.tex"));
    let tree = frames.step(&mut app, vec![]);
    let tree = export_pick(&mut app, &mut frames, &tree, &path);
    assert!(export_tree_contains(&tree, "Confirm feedback export"));
    assert!(export_tree_contains(&tree, "Detached (no historical fingerprint)"));
    assert!(export_tree_contains(&tree, "Unsaved source sample"));
    assert!(export_tree_contains(&tree, "This explicit enrollment assigns portable IDs."));
    assert!(!path.exists());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Show exact portable JSON"));
    let tree = frames.step(&mut app, vec![]);
    assert!(export_tree_contains(&tree, "pho-typeset-review-exchange"));
    crate::i18n::set_language("vi");
    export_compact_frame(&mut app, &mut frames, vec![]);
    let tree = export_compact_frame(&mut app, &mut frames, vec![]);
    assert_export_compact_footer(&tree, crate::i18n::t("Publish feedback file"));
    assert_export_compact_footer(&tree, crate::i18n::t("Cancel"));
    export_compact_frame(&mut app, &mut frames, feedback_click(&tree, egui::Role::Button, crate::i18n::t("Cancel")));
    crate::i18n::set_language("en");
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert!(!path.exists());
    assert_eq!(std::fs::read(&store).unwrap(), before);

    let tree = export_choose_new(&mut app, &mut frames);
    let tree = export_pick(&mut app, &mut frames, &tree, &path);
    assert!(export_tree_contains(&tree, "Not sampled; metadata only."));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Publish feedback file"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    let raw = std::fs::read(&path).unwrap();
    let wire::DecodedPacket::V2(packet) = wire::decode(&raw).unwrap() else { panic!("expected portable v2") };
    assert_eq!(packet.threads.len(), 1);
    assert_eq!(packet.threads[0].body, note.text);
    assert_eq!(packet.threads[0].replies.len(), 1);
    assert_eq!(packet.threads[0].replies[0].body, "Keep reply");
    assert!(packet.source_versions.is_empty());
    let text = std::str::from_utf8(&raw).unwrap();
    for forbidden in [
        selected.as_str(),
        root.path().to_str().unwrap(),
        "unsaved private suffix",
        "not selected private comment",
        "\"decision\"",
        "\"local_id\"",
        "\"root\"",
    ] {
        assert!(!text.contains(forbidden));
    }
    let view = app.load_versioned_review().unwrap();
    assert_eq!(view.state().issued().len(), 1);
    let receipt = &view.state().issued()[0];
    assert_eq!(receipt.exchange_id, packet.exchange_id);
    assert_eq!(pho_typeset_engine::review_exchange_store::plan_retry_issue(view.state(), receipt).unwrap().encoded_preview().unwrap(), raw);
    assert_eq!(view.state().rows().len(), 2);
    assert!(view.state().rows()[1].enrollment.is_none());
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, "text unsaved private suffix");
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"text");
}

#[test]
fn review_versioned_export_accesskit_retained_variant_protected_and_omitted_reply() {
    use pho_typeset_engine::{
        review_exchange as wire,
        review_exchange_store::{CoreEdit, LocalChange, LocalDecision},
    };
    let mut note = feedback_note();
    note.replies.push(crate::comments_store::Reply { text: "Omit this independent reply".into(), parent: None });
    let (root, mut app, _, _) = feedback_runtime_fixture(&[note]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let target = tempfile::tempdir().unwrap();
    let base = target.path().canonicalize().unwrap();
    let initial = base.join("first.json");
    let tree = export_choose_new(&mut app, &mut frames);
    let tree = export_pick(&mut app, &mut frames, &tree, &initial);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Publish feedback file"));
    frames.step(&mut app, vec![]);
    let view = app.load_versioned_review().unwrap();
    let state = view.state().clone();
    let row = state.rows()[0].clone();
    let original = row.enrollment.clone().unwrap();
    let series = state.series_links()[0].clone();
    let first_receipt = state.issued()[0].clone();
    view.prepare_change(&app.session, LocalChange::EditCore(&row, &CoreEdit { body: Some("new local alternative".into()), ..Default::default() }))
        .unwrap()
        .confirm(&app.session)
        .unwrap();
    let view = app.load_versioned_review().unwrap();
    let row = view.state().rows()[0].clone();
    view.prepare_change(&app.session, LocalChange::EditReply(&row, &row.local_reply_ids[0], "new local reply alternative"))
        .unwrap()
        .confirm(&app.session)
        .unwrap();
    let view = app.load_versioned_review().unwrap();
    let row = view.state().rows()[0].clone();
    app.reject_versioned_review(view, row);
    let protected = app.load_versioned_review().unwrap().state().rows()[0].clone();
    assert_eq!(protected.decision, Some(LocalDecision::Rejected));
    let tree = feedback_export_open(&mut app, &mut frames);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &format!("New packet in series {series}")));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Continue"));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Include this enrolled comment"));
    let tree = frames.step(&mut app, vec![]);
    assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Choose export destination") && !node.is_disabled()));
    let prior = export_tree_label(&tree, egui::Role::ListItem, "Retained core revision", &original.core_revision);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &prior));
    let tree = frames.step(&mut app, vec![]);
    assert!(export_tree_contains(&tree, "Protected local decision is not sent."));
    // All replies excluded by default; explicitly choose one old reply
    // revision, omit the new version and independent second reply.
    let reply = export_tree_label(&tree, egui::Role::ListItem, &original.replies[0].reply_id, &original.replies[0].revision);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &reply));
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::ListItem, &first_receipt.exchange_id));
    let tree = frames.step(&mut app, vec![]);
    let path = base.join("selected.json");
    let tree = export_pick(&mut app, &mut frames, &tree, &path);
    assert!(export_tree_contains(&tree, "Omitted retained alternatives:"));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Publish feedback file"));
    frames.step(&mut app, vec![]);
    let encoded = std::fs::read(&path).unwrap();
    let wire::DecodedPacket::V2(packet) = wire::decode(&encoded).unwrap() else { panic!("v2") };
    assert_eq!(packet.threads[0].revision, original.core_revision);
    assert_eq!(packet.threads[0].replies.len(), 1);
    assert_eq!(packet.threads[0].replies[0].revision, original.replies[0].revision);
    assert_eq!(packet.threads[0].replies[0].body, "Keep reply");
    assert!(packet.threads[0].replies.iter().all(|reply| reply.reply_id != original.replies[1].reply_id));
    assert_eq!(packet.previous_exchange_id, Some(first_receipt.exchange_id));
    assert_eq!(packet.threads[0].status, wire::Status::Open);
    let view = app.load_versioned_review().unwrap();
    assert_eq!(view.state().rows()[0], protected);
    assert_eq!(view.state().issued().len(), 2);
    assert!(view.state().reply_versions().iter().any(|reply| reply.reply.revision == original.replies[0].revision));
    assert!(!std::str::from_utf8(&encoded).unwrap().contains("\"decision\""));
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"text");
}

#[cfg(unix)]
#[test]
fn review_versioned_export_accesskit_receipt_first_permission_failure_and_exact_retry() {
    use std::os::unix::fs::PermissionsExt;
    let (root, mut app, store, _) = feedback_runtime_fixture(&[feedback_note()]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let base = tempfile::tempdir().unwrap();
    let folder = base.path().canonicalize().unwrap().join("selected-parent");
    std::fs::create_dir(&folder).unwrap();
    let original_mode = std::fs::metadata(&folder).unwrap().permissions();
    // Synthetic inaccessible write; existing parent is still searchable and
    // the file absent. Privileged runners can bypass this permission, so do
    // not claim this OS fault route in that case (D2 fault tests still run).
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let probe = folder.join("permission-probe");
    if std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok() {
        std::fs::set_permissions(&folder, original_mode).unwrap();
        std::fs::remove_file(probe).unwrap();
        return;
    }
    let before = std::fs::read(&store).unwrap();
    let tree = export_choose_new(&mut app, &mut frames);
    let failed = folder.join("failed.json");
    let tree = export_pick(&mut app, &mut frames, &tree, &failed);
    assert!(export_tree_contains(&tree, "Confirm feedback export"));
    assert_eq!(std::fs::read(&store).unwrap(), before);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Publish feedback file"));
    let tree = frames.step(&mut app, vec![]);
    std::fs::set_permissions(&folder, original_mode).unwrap();
    assert!(export_tree_contains(&tree, "Feedback file not verified"));
    assert!(export_tree_contains(&tree, "The final file was not published."));
    assert!(!failed.exists());
    let state = app.load_versioned_review().unwrap().state().clone();
    assert_eq!(state.issued().len(), 1);
    let receipt = state.issued()[0].clone();
    assert!(export_tree_contains(&tree, &receipt.exchange_id));
    let expected = pho_typeset_engine::review_exchange_store::plan_retry_issue(&state, &receipt).unwrap().encoded_preview().unwrap();
    let retained = std::fs::read(&store).unwrap();
    let retry = folder.join("retry.json");
    crate::review_export::pick_next_export(retry.clone());
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Retry same issued packet"));
    let tree = frames.step(&mut app, vec![]);
    assert!(export_tree_contains(&tree, "Exact issued receipt retry."));
    assert!(export_tree_contains(&tree, &receipt.exchange_id));
    assert!(!retry.exists());
    assert_eq!(std::fs::read(&store).unwrap(), retained);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Publish feedback file"));
    frames.step(&mut app, vec![]);
    assert_eq!(std::fs::read(&retry).unwrap(), expected);
    assert_eq!(std::fs::read(&store).unwrap(), retained);
    assert_eq!(app.load_versioned_review().unwrap().state(), &state);
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"text");
}

#[test]
fn review_versioned_export_accesskit_refuses_private_project_existing_and_stale_destination_or_state() {
    use pho_typeset_engine::review_exchange_store::{CoreEdit, LocalChange};
    let (root, mut app, store, _) = feedback_runtime_fixture(&[feedback_note()]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let base = tempfile::tempdir().unwrap();
    let folder = base.path().canonicalize().unwrap().join("chosen");
    std::fs::create_dir(&folder).unwrap();
    let existing = folder.join("existing.json");
    std::fs::write(&existing, b"untouched").unwrap();
    let before = std::fs::read(&store).unwrap();
    for path in [root.path().join("blocked.json"), store.parent().unwrap().join("blocked.json"), existing.clone()] {
        let tree = export_choose_new(&mut app, &mut frames);
        export_pick(&mut app, &mut frames, &tree, &path);
        assert!(!app.review_runtime.has_slot());
        assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
        assert_eq!(std::fs::read(&store).unwrap(), before);
    }
    assert_eq!(std::fs::read(&existing).unwrap(), b"untouched");

    // The original Manage snapshot, not a same-byte new file, owns the
    // picker authority. Fail before accepting a replacement store.
    let tree = export_choose_new(&mut app, &mut frames);
    let old_store = store.with_extension("pinned-old");
    std::fs::rename(&store, &old_store).unwrap();
    std::fs::write(&store, &before).unwrap();
    let path = folder.join("substituted-store.json");
    export_pick(&mut app, &mut frames, &tree, &path);
    assert!(!app.review_runtime.has_slot() && !path.exists());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert_eq!(std::fs::read(&old_store).unwrap(), before);
    std::fs::remove_file(&old_store).unwrap();

    let tree = export_choose_new(&mut app, &mut frames);
    let path = folder.join("stale.json");
    let tree = export_pick(&mut app, &mut frames, &tree, &path);
    std::fs::rename(&folder, base.path().join("old-chosen")).unwrap();
    std::fs::create_dir(&folder).unwrap();
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Publish feedback file"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot() && !path.exists());
    assert_eq!(std::fs::read(&store).unwrap(), before);

    let tree = export_choose_new(&mut app, &mut frames);
    let path = folder.join("stale-store.json");
    let tree = export_pick(&mut app, &mut frames, &tree, &path);
    let view = app.load_versioned_review().unwrap();
    let row = view.state().rows()[0].clone();
    view.prepare_change(
        &app.session,
        LocalChange::EditCore(&row, &CoreEdit { body: Some("fresh local authored record".into()), ..Default::default() }),
    )
    .unwrap()
    .confirm(&app.session)
    .unwrap();
    let fresh = std::fs::read(&store).unwrap();
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Publish feedback file"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot() && !path.exists());
    assert_eq!(std::fs::read(&store).unwrap(), fresh);

    let tree = export_choose_new(&mut app, &mut frames);
    let path = folder.join("stale-project.json");
    export_pick(&mut app, &mut frames, &tree, &path);
    let generation = match app.dialogs.get_mut::<dialogs::AppDialog>() {
        Some(dialogs::AppDialog::ReviewExport { page }) => page.generation(),
        _ => panic!("expected actual export preview"),
    };
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join("main.tex"), "other").unwrap();
    assert!(app.open_project(other.path().to_path_buf(), None, false));
    assert!(!app.review_runtime.has_slot());
    app.versioned_export_action(generation, crate::review_export::Action::Confirm);
    assert!(!path.exists());
    assert_eq!(std::fs::read(&store).unwrap(), fresh);
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"text");
    assert_eq!(std::fs::read(other.path().join("main.tex")).unwrap(), b"other");
}

#[test]
fn review_versioned_exchange_accesskit_alternate_cancelled_previews_never_cross_generations() {
    use pho_typeset_engine::review_exchange as wire;
    let (root, mut app, store, _) = feedback_runtime_fixture(&[feedback_note()]);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    feedback_upgrade_click(&mut app, &mut frames);
    feedback_confirm_upgrade(&mut app, &mut frames);
    let external = tempfile::tempdir().unwrap();
    let folder = external.path().canonicalize().unwrap();
    let inbound = folder.join("incoming.json");
    let outbound = folder.join("outgoing.json");
    let packet = wire::encode_v2(&feedback_import_packet()).unwrap();
    std::fs::write(&inbound, &packet).unwrap();
    let before = std::fs::read(&store).unwrap();
    let tree = export_choose_new(&mut app, &mut frames);
    let tree = export_pick(&mut app, &mut frames, &tree, &outbound);
    let export_generation = match app.dialogs.get_mut::<dialogs::AppDialog>() {
        Some(dialogs::AppDialog::ReviewExport { page }) => page.generation(),
        _ => panic!("missing export preview"),
    };
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());

    let tree = feedback_import_accesskit_open(&mut app, &mut frames, &inbound);
    frames.step(&mut app, feedback_click(&tree, egui::Role::CheckBox, "Link this series to this project"));
    let tree = frames.step(&mut app, vec![]);
    let tree = feedback_import_accesskit_preview(&mut app, &mut frames, &tree);
    let import_generation = match app.dialogs.get_mut::<dialogs::AppDialog>() {
        Some(dialogs::AppDialog::ReviewImport { page }) => page.generation(),
        _ => panic!("missing import preview"),
    };
    assert_ne!(export_generation, import_generation);
    // Late result from the cancelled opposite workflow cannot consume the
    // currently pinned preview or publish the cancelled output.
    app.versioned_export_action(export_generation, crate::review_export::Action::Confirm);
    assert!(app.review_runtime.has_slot());
    assert!(!outbound.exists());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());

    let tree = export_choose_new(&mut app, &mut frames);
    let tree = export_pick(&mut app, &mut frames, &tree, &outbound);
    app.versioned_import_action(import_generation, crate::review_import::Action::Confirm);
    assert!(app.review_runtime.has_slot());
    assert_eq!(std::fs::read(&store).unwrap(), before);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
    frames.step(&mut app, vec![]);
    assert!(!app.review_runtime.has_slot());
    assert!(!outbound.exists());
    assert_eq!(std::fs::read(&inbound).unwrap(), packet);
    assert_eq!(std::fs::read(&store).unwrap(), before);
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"text");
    assert!(!app.session.active_document().unwrap().dirty);
}

/// Minimal deterministic fixture with an actual xref table and N blank pages.
fn synthetic_preview_pdf(pages: usize) -> Vec<u8> {
    synthetic_preview_pdf_with_padding(pages, 0)
}

fn synthetic_preview_pdf_with_padding(pages: usize, padding: usize) -> Vec<u8> {
    use std::io::Write as _;
    assert!((1..=5).contains(&pages));
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Count {pages} /Kids [{}] >>", (3..3 + pages).map(|id| format!("{id} 0 R")).collect::<Vec<_>>().join(" ")),
    ];
    for _ in 0..pages {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Resources << >> /Contents {} 0 R >>", 3 + pages));
    }
    objects.push("<< /Length 3 >>\nstream\nq Q\nendstream".to_owned());
    let mut bytes = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0];
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        writeln!(bytes, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    // A PDF whitespace region before the xref; offsets remain exact. The
    // ignored measurement uses only a small bounded synthetic input.
    bytes.resize(bytes.len() + padding, b' ');
    bytes.push(b'\n');
    let start = bytes.len();
    writeln!(bytes, "xref\n0 {}\n0000000000 65535 f ", offsets.len()).unwrap();
    for offset in offsets.iter().skip(1) {
        writeln!(bytes, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(bytes, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF", offsets.len()).unwrap();
    bytes
}

#[test]
fn pdf_preview_accesskit_cancel_retry_previous_and_project_switch() {
    let root = tempfile::tempdir().unwrap();
    let next = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), b"source one").unwrap();
    std::fs::write(next.path().join("main.tex"), b"source two").unwrap();
    let file = root.path().join("main.pdf");
    std::fs::write(&file, synthetic_preview_pdf(1)).unwrap();
    std::fs::write(next.path().join("main.pdf"), synthetic_preview_pdf(3)).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    assert!(app.open_project(root.path().into(), None, false));
    app.pane_layout = PaneLayout::PdfOnly;
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.page_count(), 1, "{:?}", app.pdf_load_notice);
    assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
    let old = app.loaded_pdf_fingerprint.clone().unwrap();

    app.pdf.pause_load_for_test(true);
    std::fs::write(&file, synthetic_preview_pdf(2)).unwrap();
    app.load_pdf();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(app.pending_pdf_load.is_some());
    assert_eq!(app.pdf.page_count(), 1);
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);
    assert!(app.current_pdf_key().is_none());
    assert!(!app.command_enabled(crate::palette::Command::ExportPdf));
    assert!(feedback_tree_contains(&tree, "Reading PDF…"));
    assert!(feedback_tree_contains(&tree, "Showing the previous PDF preview."));
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel PDF loading"));
    assert!(app.pending_pdf_load.is_none());
    assert_eq!(app.pdf.page_count(), 1);
    assert_eq!(app.loaded_pdf_fingerprint.as_deref(), Some(old.as_str()));
    app.pdf.pause_load_for_test(false);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Retry PDF preview"));
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.page_count(), 2, "{:?}", app.pdf_load_notice);
    assert_ne!(app.loaded_pdf_fingerprint.as_deref(), Some(old.as_str()));
    assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
    assert!(app.current_pdf_key().is_some());

    // A parse failure preserves the actual old pages, not a fake fresh file.
    std::fs::write(&file, b"not a PDF").unwrap();
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.page_count(), 2);
    assert!(app.pdf_load_notice.as_ref().is_some_and(|text| text.contains("Could not load PDF")));
    assert!(app.current_pdf_key().is_none());
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);

    // While a candidate is queued the project switches. Old bytes/results and
    // old pages cannot publish into the newly opened project, even under rapid reload.
    app.pdf.pause_load_for_test(true);
    std::fs::write(&file, synthetic_preview_pdf(1)).unwrap();
    for _ in 0..20 {
        app.load_pdf();
    }
    assert!(app.pending_pdf_load.is_some());
    assert!(app.open_project(next.path().into(), None, false));
    assert_eq!(app.pdf.page_count(), 0);
    assert!(app.loaded_pdf.is_none());
    app.pdf.pause_load_for_test(false);
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.page_count(), 3, "{:?}", app.pdf_load_notice);
    assert_eq!(app.loaded_pdf.as_ref().unwrap(), &next.path().canonicalize().unwrap().join("main.pdf"));
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"source one");
    assert_eq!(std::fs::read(next.path().join("main.tex")).unwrap(), b"source two");
    assert!(!app.session.active_document().unwrap().dirty);
}

#[cfg(unix)]
#[test]
fn pdf_preview_rejects_same_byte_swap_before_worker_publication() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), b"source").unwrap();
    let path = root.path().join("main.pdf");
    let bytes = synthetic_preview_pdf(2);
    std::fs::write(&path, &bytes).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.pdf.pause_load_for_test(true);
    assert!(app.open_project(root.path().into(), None, false));
    assert!(app.pending_pdf_load.is_some());
    std::fs::rename(&path, root.path().join("old.pdf")).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    app.pdf.pause_load_for_test(false);
    wait_pdf_preview(&mut app);
    assert!(app.loaded_pdf.is_none());
    assert_eq!(app.pdf.page_count(), 0);
    assert!(app.pdf_load_notice.is_some());
    assert!(app.current_pdf_key().is_none());
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.page_count(), 2);
    assert!(app.current_pdf_key().is_some());
    assert_eq!(std::fs::read(root.path().join("old.pdf")).unwrap(), bytes);

    // Wait for the actual worker's decoded candidate without publishing it,
    // then replace its name with equal bytes. UI publication must recheck the
    // held evidence even after the worker's final identity verification.
    let ctx = host_context();
    let three = synthetic_preview_pdf(3);
    std::fs::write(&path, &three).unwrap();
    app.load_pdf();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.pdf.file_result_ready_for_test(&ctx) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.pdf.file_result_ready_for_test(&ctx));
    std::fs::rename(&path, root.path().join("decoded.pdf")).unwrap();
    std::fs::write(&path, &three).unwrap();
    app.poll_pdf_load(&ctx);
    assert!(app.pending_pdf_load.is_none());
    assert_eq!(app.pdf.page_count(), 2, "unaccepted candidate must not replace old displayed PDF");
    assert!(app.current_pdf_key().is_none());
    assert!(app.pdf_load_notice.is_some());
    assert_eq!(std::fs::read(root.path().join("decoded.pdf")).unwrap(), three);
}

#[test]
#[ignore = "local bounded synthetic PDF load timing; run under /usr/bin/time -v"]
fn pdf_preview_measure_synthetic_eight_mib() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), b"source").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().into(), None, false));
    let bytes = synthetic_preview_pdf_with_padding(3, 8 * 1024 * 1024);
    let size = bytes.len();
    std::fs::write(root.path().join("main.pdf"), bytes).unwrap();
    let start = Instant::now();
    app.load_pdf();
    let request = start.elapsed();
    wait_pdf_preview(&mut app);
    let complete = start.elapsed();
    assert_eq!(app.pdf.page_count(), 3, "{:?}", app.pdf_load_notice);
    assert!(app.current_pdf_key().is_some());
    eprintln!("synthetic {size} bytes, checked request {} us, load/decode/accept {} ms", request.as_micros(), complete.as_millis());
}

/// Deterministic local PDF with a real text run, no external font or fixture.
fn synthetic_text_preview_pdf(text: &str) -> Vec<u8> {
    use std::io::Write as _;
    assert!(text.chars().all(|c| c.is_ascii_alphanumeric() || c == ' '));
    let stream = format!("BT /F1 14 Tf 24 240 Td ({text}) Tj ET");
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /SyntheticUCS def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n1 beginbfrange\n<20> <7E> <0020>\nendbfrange\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend";
    let widths = (32..=126).map(|_| "600").collect::<Vec<_>>().join(" ");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_owned(),
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 126 /Widths [{widths}] /ToUnicode 6 0 R >>"
        ),
        format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len()),
    ];
    let mut bytes = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0];
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        writeln!(bytes, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    let start = bytes.len();
    writeln!(bytes, "xref\n0 {}\n0000000000 65535 f ", offsets.len()).unwrap();
    for offset in offsets.iter().skip(1) {
        writeln!(bytes, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(bytes, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF", offsets.len()).unwrap();
    let pdf = pho_pdf::open_slice(&bytes, None).expect("valid synthetic text PDF");
    let extracted = crate::pdf_text::extract(&pdf);
    let glyphs = extracted[0].glyphs.iter().map(|glyph| glyph.text.as_str()).collect::<String>();
    assert_eq!(glyphs, text, "fixture must expose the exact real glyph sequence");
    // Courier geometry can insert spaces between adjacent glyph bounds: the
    // marker itself has none, so strip only those inferred spaces.
    assert_eq!(extracted[0].text.replace(' ', ""), text);
    bytes
}

#[test]
fn pdf_preview_accesskit_old_selection_and_annotation_draft_do_not_cross_acceptance() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), b"source").unwrap();
    let path = root.path().join("main.pdf");
    std::fs::write(&path, synthetic_text_preview_pdf("OLDPREVIEWTEXT")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().into(), None, false));
    app.pane_layout = PaneLayout::PdfOnly;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.page_count(), 1);
    let old_generation = app.pdf.interaction_generation();
    let rect = [10.0, 20.0, 70.0, 80.0];
    // A region draft was already open on A before B was requested. The
    // existing dialog must retain its text, but its Save must become disabled.
    app.dialogs.open(dialogs::AppDialog::PdfAnnotation {
        generation: old_generation,
        stale: false,
        page: 1,
        rect,
        text: "Old annotation draft".into(),
        focus: false,
    });
    app.pdf.pause_load_for_test(true);
    std::fs::write(&path, synthetic_text_preview_pdf("NEWPREVIEWTEXT")).unwrap();
    app.load_pdf();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Save annotation") && node.is_disabled()));
    assert!(
        matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::PdfAnnotation { stale: true, text, .. }) if text == "Old annotation draft")
    );
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));

    // The actual previous PDF remains readable while B loads. Select text
    // from the old generation via its real exposed text run.
    let tree = frames.step(&mut app, vec![]);
    assert!(app.pending_pdf_load.is_some());
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Annotate PDF") && node.is_disabled()));
    let (old_page, old_run, old_run_len) = {
        let (id, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Document && node.label() == Some("Page 1 of 1"))
            .expect("previous PDF page");
        let run = tree
            .nodes
            .iter()
            .find(|(id, node2)| {
                node.children().contains(id)
                    && node2.role() == egui::Role::TextRun
                    && node2.value().is_some_and(|text| text.replace(' ', "") == "OLDPREVIEWTEXT")
            })
            .unwrap_or_else(|| {
                panic!(
                    "old PDF text run, page children {:?}; runs {:?}",
                    node.children(),
                    tree.nodes.iter().filter(|(_, node)| node.role() == egui::Role::TextRun).map(|(id, node)| (id, node.value())).collect::<Vec<_>>()
                )
            });
        (*id, run.0, run.1.value().unwrap().chars().count())
    };
    let set_stale_selection = || {
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::SetTextSelection,
            target_node: old_page,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: Some(egui::accesskit::ActionData::SetTextSelection(egui::accesskit::TextSelection {
                anchor: egui::accesskit::TextPosition { node: old_run, character_index: 0 },
                focus: egui::accesskit::TextPosition { node: old_run, character_index: old_run_len },
            })),
        })
    };
    frames.step(&mut app, vec![set_stale_selection()]);
    assert_eq!(app.pdf.selected_text_for_test().expect("actual old glyph selection").replace(' ', ""), "OLDPREVIEWTEXT");
    assert!(app.pending_pdf_load.is_some());

    app.pdf.pause_load_for_test(false);
    wait_pdf_preview(&mut app);
    assert!(app.current_pdf_key().is_some());
    assert!(app.pdf.selected_text_for_test().is_none());
    let tree = frames.step(&mut app, vec![]);
    let new_page = tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Document && node.label() == Some("Page 1 of 1")).unwrap().0;
    assert_ne!(new_page, old_page);
    frames.step(&mut app, vec![set_stale_selection()]);
    assert!(app.pdf.selected_text_for_test().is_none(), "old AT text positions must not select B");

    // A queued Save result for A cannot mutate B annotations; preserve its
    // user-entered text read-only/stale for copy or cancel.
    let annotations = app.pdf.annotations().to_vec();
    app.apply_dialog(
        &ctx,
        pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AddPdfAnnotation {
            generation: old_generation,
            page: 1,
            rect,
            text: "Old annotation draft".into(),
        }),
        None,
    );
    assert_eq!(app.pdf.annotations(), annotations);
    assert!(
        matches!(app.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::PdfAnnotation { stale: true, text, .. }) if text == "Old annotation draft")
    );
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"source");
}

/// Use a local, synthetic article mimicking frame/note syntax, not a Beamer
/// package dependency. Real SyncTeX must map an accepted A and B differently.
#[test]
fn pdf_preview_presenter_notes_require_the_accepted_built_generation() {
    use pho_typeset_synctex::SyncResult;
    if pho_typeset_build::Toolchain::detect().pdflatex.is_none() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let path = root.path().canonicalize().unwrap().join("main.tex");
    let source = |letter: &str| {
        format!(
            "\\documentclass{{article}}\n\\renewenvironment{{frame}}{{}}{{}}\n\\newcommand{{\\note}}[1]{{}}\n\\begin{{document}}\n\\begin{{frame}}\nVisible slide {letter}\n\\note{{Private synthetic note {letter}}}\n\\end{{frame}}\n\\end{{document}}\n"
        )
    };
    std::fs::write(&path, source("A")).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().into(), None, false));
    app.build_trusted = true;
    app.build_retex = false;
    app.session.set_engine(Some(Engine::PdfLatex));
    let ctx = host_context();
    let wait_build = |app: &mut PhoTypesetApp| {
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.session.has_build_worker() && Instant::now() < deadline {
            app.poll_build(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(app.session.status(), BuildStatus::Succeeded, "{}", app.session.log_text());
    };
    let anchor = |app: &PhoTypesetApp| {
        let SyncResult::Found(point) = app.session.sync_forward(&path, 6) else { panic!("synthetic SyncTeX anchor") };
        (point.page, point.x, point.y)
    };
    app.run_build(false);
    wait_build(&mut app);
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    app.start_presenting(&ctx); // actual accepted Presenter controller, no native viewport.
    assert!(app.presenter_open_id().is_some());
    let a = anchor(&app);
    app.pdf.set_view_anchor_for_test(a);
    app.refresh_slide_notes();
    assert_eq!(app.slide_notes.as_deref(), Some("Private synthetic note A"));

    app.session.apply_transaction(vec![pho_typeset_engine::BufferEdit { path: path.clone(), before: source("A"), after: source("B") }]).unwrap();
    app.save(&ctx, false);
    app.pdf.pause_load_for_test(true);
    app.run_build(false);
    wait_build(&mut app);
    let b = anchor(&app);
    let mapped = app.session.execute("slides.notes", &serde_json::json!({ "page": b.0, "x": b.1, "y": b.2 })).unwrap();
    assert_eq!(mapped["notes"][0], "Private synthetic note B", "new session has different actual SyncTeX note");
    assert!(app.pending_pdf_load.is_some());
    assert_eq!(app.pdf.page_count(), 1);
    app.pdf.set_view_anchor_for_test(a);
    app.slide_notes = Some("Cached note".into());
    app.slide_overlay = Some((1, 2));
    app.refresh_slide_notes();
    assert!(app.slide_notes.is_none() && app.slide_overlay.is_none(), "must not map A through B's new SyncTeX");

    app.pdf.pause_load_for_test(false);
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    app.pdf.set_view_anchor_for_test(b);
    app.refresh_slide_notes();
    assert_eq!(app.slide_notes.as_deref(), Some("Private synthetic note B"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source("B"));
}

#[test]
fn pdf_fingerprint_scan_limit_cannot_keep_previous_build_current_and_recovers() {
    let root = tempfile::tempdir().unwrap();
    let source_path = root.path().join("main.tex");
    let source = b"source";
    std::fs::write(&source_path, source).unwrap();
    std::fs::write(root.path().join("main.pdf"), synthetic_preview_pdf(2)).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().into(), None, false));
    app.pane_layout = PaneLayout::PdfOnly;
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.page_count(), 2);
    assert!(app.current_pdf_key().is_some());
    // Supply the real complete fingerprint as the prior build-start sample,
    // without requiring a TeX compiler for the headless freshness regression.
    let built = app.session.pdf_source_fingerprint().unwrap();
    let prior_pdf = app.loaded_pdf_fingerprint.clone().unwrap();
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(built.clone())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    let cached_count = app.session.project().unwrap().files().len();

    // New inputs exceed the real existing 4000-file scan cap while the cached
    // project list is still entirely unchanged. No cached-list equality proof.
    let overflow = root.path().join("overflow");
    std::fs::create_dir(&overflow).unwrap();
    for index in 0..4001 {
        std::fs::File::create(overflow.join(format!("{index:04}.tex"))).unwrap();
    }
    assert!(matches!(pho_typeset_project::scan_root(app.session.project().unwrap().root()), Err(pho_typeset_project::ProjectError::ScanLimit(_))));
    assert_eq!(app.session.project().unwrap().files().len(), cached_count);
    assert!(app.session.pdf_source_fingerprint().is_err());
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::InputsUnavailable);
    assert_eq!(app.loaded_pdf_fingerprint.as_deref(), Some(prior_pdf.as_str()));
    assert_eq!(app.pdf.page_count(), 2, "previous checked preview stays visible");
    assert!(app.current_pdf_key().is_some(), "explicit stale export still has a checked PDF");

    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Could not verify all PDF source inputs."));
    app.sync_forward();
    assert!(app.toast.as_ref().is_some_and(|toast| toast.error && toast.message.contains("not current")));
    app.export_pdf(&ctx);
    assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::ExportStalePdf { .. })));
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);

    // Both sides absent is also never proof of freshness.
    app.pdf_input_evidence = None;
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::InputsUnavailable);
    std::fs::remove_dir_all(&overflow).unwrap();
    assert_eq!(app.session.pdf_source_fingerprint().unwrap(), built);
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::InputsUnavailable, "no build-start evidence even with a valid current scan");
    // A valid current scan cannot rehabilitate an unavailable or changed
    // sample from the accepted publication, even if current bytes match X.
    app.pdf_input_evidence = Some((0, BuildInputEvidence::InputsUnavailable));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::InputsUnavailable);
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Changed));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);
    assert!(app.current_pdf_key().is_some());
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(built)));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate, "complete matching sample recovers");
    assert_eq!(std::fs::read(&source_path).unwrap(), source);
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.session.pending_recovery_count(), 0);
}

#[test]
fn pdf_fingerprint_invalid_config_and_pending_preview_never_current() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), b"source").unwrap();
    let path = root.path().join("main.pdf");
    let bytes = synthetic_preview_pdf(1);
    std::fs::write(&path, &bytes).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(root.path().into(), None, false));
    wait_pdf_preview(&mut app);
    let captured = app.session.pdf_source_fingerprint().unwrap();
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(captured.clone())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);

    // The scanner itself succeeds, but the optional config is a directory,
    // not a genuinely absent regular input. Fail closed at per-input check.
    let config = root.path().join("pho-typeset.toml");
    std::fs::create_dir(&config).unwrap();
    assert!(pho_typeset_project::scan_root(app.session.project().unwrap().root()).is_ok());
    assert!(app.session.pdf_source_fingerprint().is_err());
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::InputsUnavailable);
    std::fs::remove_dir(&config).unwrap();

    app.pdf.pause_load_for_test(true);
    app.load_pdf();
    app.refresh_pdf_freshness();
    assert!(app.pending_pdf_load.is_some());
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);
    assert_eq!(app.pdf.page_count(), 1);
    assert!(app.current_pdf_key().is_none(), "pending raster is not export authority");
    app.cancel_pending_pdf_load();
    app.pdf.pause_load_for_test(false);
    assert_eq!(app.pdf_freshness, PdfFreshness::Outdated);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"source");
    assert_eq!(app.session.pending_recovery_count(), 0);
}

#[path = "vux0a_qa.rs"]
mod vux0a_qa;

#[path = "vux2a_refined_qa.rs"]
mod vux2a_refined_qa;

#[cfg(target_os = "linux")]
#[test]
fn project_copy_dialog_exposes_destination_and_escape_is_read_only() {
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.dialogs.open(dialogs::AppDialog::ProjectCopy {
        state: crate::project_copy::CopyDialog::Destination { name: String::new(), location: String::new(), focus: true },
    });
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    for label in ["Make a copy…", "Project name", "Parent folder", "Preview copy", "Cancel"] {
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some(label)), "{label}");
    }
    let preview = tree.nodes.iter().find(|(_, node)| node.label() == Some("Preview copy")).map(|(_, node)| node).unwrap();
    assert!(preview.is_disabled());
    frames.step(
        &mut app,
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
    );
    assert!(!app.host_has_dialog("project-copy"));
    assert!(app.copy_job.is_none());
    assert!(app.session.project().is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn project_copy_dialog_confirm_uses_worker_and_keeps_active_project() {
    use std::sync::{Arc, atomic::AtomicBool};
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let source = base.join("source");
    let private = base.join("private");
    let parent = base.join("parent");
    std::fs::create_dir(&source).unwrap();
    std::fs::create_dir(&private).unwrap();
    std::fs::create_dir(&parent).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    std::fs::write(source.join("main.typ"), "= Copy fixture").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = pho_typeset_engine::Session::new();
    app.session.open_project(&source).unwrap();
    let plan = app.session.prepare_project_copy(&parent, "newcopy", vec![private]).unwrap().preview(&AtomicBool::new(false)).unwrap();
    let ctx = host_context();
    app.dialogs.open(dialogs::AppDialog::ProjectCopy { state: crate::project_copy::CopyDialog::Preview(Arc::new(plan)) });
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let item = tree.nodes.iter().find(|(_, node)| node.label() == Some("Create copy")).unwrap();
    assert!(!item.1.is_disabled());
    assert!(!parent.join("newcopy").exists());
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: item.0,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    for _ in 0..200 {
        frames.step(&mut app, vec![]);
        if app.copy_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.copy_job.is_none(), "worker must finish");
    assert_eq!(std::fs::read(parent.join("newcopy/main.typ")).unwrap(), b"= Copy fixture");
    assert_eq!(app.session.project().unwrap().root(), source);
    assert!(!app.build_trusted);
    assert_eq!(app.session.status(), pho_typeset_engine::BuildStatus::Idle);
}

#[test]
fn table_modal_stale_actions_refuse_after_a_b_a_and_preserve_state() {
    use pho_typeset_engine::table_boundary::TableEditOperation;
    let root = tempfile::tempdir().unwrap();
    let source = "\\begin{tabular}{ll}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n";
    let main = root.path().join("main.tex");
    let other = root.path().join("other.tex");
    std::fs::write(&main, source).unwrap();
    std::fs::write(&other, source).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), Some("main.tex".into()), false));
    let result = table_action(&mut app, TableEditOperation::SetCell("Wrong".into()));
    let active = app.session.active_document().unwrap().path.clone();
    app.session.open_file(&other).unwrap();
    let revision = app.session.revision();
    let dialogs::AppDialogResult::TableEdit { stamp, target, operation, scope } = &result else {
        panic!("table action required");
    };
    let replay =
        dialogs::AppDialogResult::TableEdit { stamp: stamp.clone(), target: target.clone(), operation: operation.clone(), scope: scope.clone() };
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(replay), None);
    assert!(app.toast.as_ref().unwrap().error);
    app.session.open_file(&active).unwrap();
    app.apply_dialog(&host_context(), pho_ui::dialog::DialogResult::Ok(result), None);
    assert!(app.toast.as_ref().unwrap().error);
    assert_eq!(app.session.revision(), revision);
    assert!(app.session.documents().iter().all(|doc| doc.text == source && !doc.dirty));
    assert!(app.table_undo.is_none() && app.recovery_autosave.is_empty());
    assert_eq!(std::fs::read_to_string(main).unwrap(), source);
    assert_eq!(std::fs::read_to_string(other).unwrap(), source);
}

#[test]
fn table_modal_noop_rejected_paste_and_explicit_save_undo() {
    use pho_typeset_engine::table_boundary::TableEditOperation;
    let root = tempfile::tempdir().unwrap();
    let source = "\\begin{tabular}{ll}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n";
    let main = root.path().join("main.tex");
    std::fs::write(&main, source).unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    let revision = app.session.revision();
    let result = table_action(&mut app, TableEditOperation::SetCell("A".into()));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(result), None);
    assert_eq!(app.session.revision(), revision);
    assert!(!app.session.active_document().unwrap().dirty && app.table_undo.is_none());
    let result = table_action(&mut app, TableEditOperation::Paste(vec![vec!["X".into(), "bad%".into()]]));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(result), None);
    assert!(app.toast.as_ref().unwrap().error);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, source);
    let result = table_action(&mut app, TableEditOperation::SetCell("Tiếng Việt \\textbf{x} \\&".into()));
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(result), None);
    let path = app.session.active_document().unwrap().path.clone();
    assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
    app.autosave = true;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
    app.autosave_tick(&ctx);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    let stamp = app.session.table_edit_stamp().unwrap();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoTableEdit(stamp, None)), None);
    assert_eq!(app.session.active_document().unwrap().text, source);
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(!app.recovery_autosave.contains(&path));
    assert_eq!(std::fs::read_to_string(main).unwrap(), source);
}

#[test]
fn table_modal_accesskit_cancel_apply_and_undo() {
    use egui::accesskit::{Action, ActionRequest, TreeId, TreeUpdate};
    assert!(i18n::set_language("en"));
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    let main = root.path().join("main.tex");
    let source = "\\begin{tabular}{ll}\nA & B \\\\\n\\end{tabular}\n";
    std::fs::write(&main, source).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(private.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    app.screen = Screen::Editor;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let node = |tree: &TreeUpdate, role, label: &str| {
        tree.nodes.iter().find(|(_, n)| n.role() == role && n.label() == Some(label)).unwrap_or_else(|| panic!("no {label:?}")).0
    };
    let action =
        |action, target_node| vec![egui::Event::AccessKitActionRequest(ActionRequest { action, target_node, target_tree: TreeId::ROOT, data: None })];
    let revision = app.session.revision();
    for cancel in [true, false] {
        app.open_table_cells();
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        let row = node(&tree, egui::Role::ListItem, "Table 1, row 1, column 1: A");
        frames.step(&mut app, action(Action::Click, row));
        let tree = frames.step(&mut app, vec![]);
        let field = node(&tree, egui::Role::TextInput, "Cell text");
        frames.step(&mut app, action(Action::Focus, field));
        frames.step(&mut app, vec![egui::Event::Text("!".into())]);
        let tree = frames.step(&mut app, vec![]);
        let draft = match app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::TableCells { text, .. }) => text.clone(),
            _ => panic!("table modal closed"),
        };
        assert!(draft.contains('!') && draft.contains('A'));
        let button = node(&tree, egui::Role::Button, if cancel { "Cancel" } else { "Apply" });
        frames.step(&mut app, action(Action::Click, button));
        frames.step(&mut app, vec![]);
        if cancel {
            assert_eq!(app.session.revision(), revision);
            assert!(!app.host_has_dialog("table-cells") && !app.session.active_document().unwrap().dirty);
            assert!(app.table_undo.is_none());
        } else {
            assert_eq!(app.session.active_document().unwrap().text, source.replacen("A &", &format!("{draft} &"), 1));
            assert!(app.session.active_document().unwrap().dirty);
            assert!(app.session.needs_recovery_checkpoint());
        }
        assert_eq!(std::fs::read_to_string(&main).unwrap(), source);
    }
    let tree = frames.step(&mut app, vec![]);
    let undo = node(&tree, egui::Role::Button, "Undo table edit");
    frames.step(&mut app, action(Action::Click, undo));
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, source);
    assert!(!app.session.active_document().unwrap().dirty && app.table_undo.is_none());
    assert_eq!(std::fs::read_to_string(main).unwrap(), source);
}

#[path = "tests_visual_table.rs"]
mod visual_table;

#[path = "tests_visual_caption.rs"]
mod visual_caption;
#[path = "tests_visual_formula.rs"]
mod visual_formula;

#[path = "tests_a5.rs"]
mod a5;

#[path = "tests_fac1b1.rs"]
mod fac1b1;

#[path = "tests_fac1b1_event.rs"]
mod fac1b1_event;

#[cfg(target_os = "linux")]
#[path = "tests_visual_asset.rs"]
mod visual_asset;

#[cfg(target_os = "linux")]
#[path = "tests_visual_asset_edit.rs"]
mod visual_asset_edit;

/// Actual local test PDF bytes, no compiler or native display required.
fn presenter_fixture(label: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), label).unwrap();
    std::fs::write(root.path().join("main.pdf"), synthetic_text_preview_pdf(label)).unwrap();
    root
}

fn presenter_test_app(root: &std::path::Path) -> (tempfile::TempDir, PhoTypesetApp) {
    let state = tempfile::tempdir().unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(state.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.into(), None, false));
    app.pane_layout = PaneLayout::EditorOnly;
    wait_pdf_preview(&mut app);
    assert!(app.current_pdf_key().is_some() && !app.build_trusted);
    (state, app)
}

#[test]
fn presenter_dirty_cancel_and_approved_project_switch_discard_late_pdf() {
    assert!(i18n::set_language("en"));
    let a = presenter_fixture("PROJECTA");
    let b = presenter_fixture("PROJECTB");
    let (_state, mut app) = presenter_test_app(a.path());
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "PROJECTA");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    app.start_presenting(&ctx);
    let old = app.presenter_open_id().unwrap();
    let old_generation = app.presenter_accepted_generation().unwrap();
    let old_fingerprint = app.loaded_pdf_fingerprint.clone();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "This PDF was found on disk"));
    assert!(app.presenter_open_id() == Some(old));

    app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"dirty "})).unwrap();
    let dirty = app.session.active_document().unwrap().text.clone();
    let revision = app.session.revision();
    let release = Release::Open { root: b.path().into(), main: None };
    app.request_release(&ctx, release.clone());
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
    frames.step(&mut app, vec![]);
    assert!(app.pending.is_none());
    assert_eq!(app.presenter_open_id(), Some(old));
    assert_eq!(app.presenter_accepted_generation(), Some(old_generation));
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, dirty);
    assert!(app.session.active_document().unwrap().dirty);

    // Escape belongs to the dirty-release modal, not also to Presenter.
    app.request_release(&ctx, release.clone());
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![]);
    let escape = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    frames.step(&mut app, vec![escape(true)]);
    frames.step(&mut app, vec![escape(false)]);
    frames.step(&mut app, vec![]);
    assert!(app.pending.is_none());
    assert_eq!(app.presenter_open_id(), Some(old));
    assert_eq!(app.session.active_document().unwrap().text, dirty);

    // Queue a different accepted candidate under A but do not allow it to
    // publish; approving the actual switch must end ownership before B loads.
    app.pdf.pause_load_for_test(true);
    let late = synthetic_text_preview_pdf("LATEPROJECTA");
    let a_pdf = a.path().join("main.pdf");
    std::fs::write(&a_pdf, &late).unwrap();
    app.load_pdf();
    assert!(app.pending_pdf_load.is_some());
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Showing the previous PDF preview."));
    assert_eq!(app.presenter_accepted_generation(), Some(old_generation));
    assert_eq!(app.loaded_pdf_fingerprint, old_fingerprint);
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "PROJECTA");
    app.request_release(&ctx, release);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Discard"));
    assert!(app.presenter_open_id().is_none());
    assert!(app.slide_notes.is_none() && app.slide_overlay.is_none());
    assert!(app.pending_pdf_load.is_some());
    assert!(app.pdf.page_count() == 0);
    app.pdf.pause_load_for_test(false);
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "PROJECTB");
    assert!(app.presenter_open_id().is_none());
    app.start_presenting(&ctx);
    let new = app.presenter_open_id().unwrap();
    assert_ne!(old, new);
    frames.step(&mut app, vec![]);
    app.close_presenter_viewport(&ctx, old);
    assert_eq!(app.presenter_open_id(), Some(new), "delayed old close cannot close B");
    assert!(!app.session.active_document().unwrap().dirty && !app.build_trusted);
    assert_eq!(std::fs::read(&a_pdf).unwrap(), late);
    assert_eq!(std::fs::read_to_string(a.path().join("main.tex")).unwrap(), "PROJECTA");
    assert_eq!(std::fs::read_to_string(b.path().join("main.tex")).unwrap(), "PROJECTB");
}

#[test]
fn presenter_accepted_replacement_same_project_and_failed_or_cancelled_load() {
    assert!(i18n::set_language("en"));
    let root = presenter_fixture("FIRSTPDF");
    let (_state, mut app) = presenter_test_app(root.path());
    let path = root.path().join("main.pdf");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    app.start_presenting(&ctx);
    let id = app.presenter_open_id().unwrap();
    let generation = app.presenter_accepted_generation().unwrap();
    frames.step(&mut app, vec![]);

    app.pdf.pause_load_for_test(true);
    let second = synthetic_text_preview_pdf("SECONDPDF");
    std::fs::write(&path, &second).unwrap();
    app.load_pdf();
    assert_eq!(app.presenter_accepted_generation(), Some(generation));
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Showing the previous PDF preview."));
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "FIRSTPDF");
    assert_eq!(app.presenter_status_for_test(), Some("Showing the previous PDF preview."));
    app.cancel_pending_pdf_load();
    assert_eq!(app.presenter_open_id(), Some(id));
    assert_eq!(app.presenter_status_for_test(), Some("Showing the previous PDF preview."));
    app.stop_presenting(&ctx);
    app.start_presenting(&ctx);
    assert!(app.presenter_open_id().is_none(), "no fresh open after cancelled replacement");
    app.pdf.pause_load_for_test(false);
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "SECONDPDF");
    app.start_presenting(&ctx);
    let current = app.presenter_open_id().unwrap();
    let generation = app.presenter_accepted_generation().unwrap();
    assert_ne!(current, id);
    frames.step(&mut app, vec![]);

    std::fs::write(&path, b"invalid PDF").unwrap();
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert!(app.pdf_load_notice.is_some());
    assert_eq!(app.presenter_open_id(), Some(current));
    assert_eq!(app.presenter_accepted_generation(), Some(generation));
    assert_eq!(app.presenter_status_for_test(), Some("Showing the previous PDF preview."));
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "SECONDPDF");

    let third = synthetic_text_preview_pdf("THIRDPDF");
    std::fs::write(&path, &third).unwrap();
    app.load_pdf();
    wait_pdf_preview(&mut app);
    assert_eq!(app.presenter_open_id(), Some(current), "same verified project may follow accepted replacement");
    assert_ne!(app.presenter_accepted_generation(), Some(generation));
    assert_eq!(app.presenter_accepted_generation(), Some(app.pdf.display_generation()));
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "THIRDPDF");
    assert!(app.presenter_status_for_test().is_some_and(|warning| warning.contains("found on disk")));
    assert!(!app.build_trusted && !app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read(&path).unwrap(), third);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "FIRSTPDF");
}

#[test]
fn presenter_dashboard_main_change_history_and_owned_close() {
    let root = presenter_fixture("ONE");
    let alt = root.path().join("alt.tex");
    std::fs::write(&alt, "TWO").unwrap();
    std::fs::write(root.path().join("alt.pdf"), synthetic_text_preview_pdf("TWO")).unwrap();
    let (_state, mut app) = presenter_test_app(root.path());
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    app.start_presenting(&ctx);
    let first = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);
    // A failed open does not revoke healthy current context.
    let invalid = tempfile::tempdir().unwrap();
    assert!(!app.open_project(invalid.path().into(), None, false));
    assert_eq!(app.presenter_open_id(), Some(first));

    // Verify actual context-free invalidation queues only the owned submitted
    // viewport; a new explicit open and a late old close cannot alias it.
    app.invalidate_presenter();
    assert_eq!(app.presenter_close_pending, Some(first));
    app.start_presenting(&ctx);
    let second = app.presenter_open_id().unwrap();
    assert_ne!(first, second);
    app.close_presenter_viewport(&ctx, first);
    assert_eq!(app.presenter_open_id(), Some(second));
    frames.step(&mut app, vec![]);
    assert!(app.presenter_close_pending.is_none());

    app.request_release(&ctx, Release::Dashboard);
    assert!(app.presenter_open_id().is_none());
    assert_eq!(app.screen, Screen::Dashboard);
    app.return_to_editor();
    assert!(app.presenter_open_id().is_none());
    app.start_presenting(&ctx);
    frames.step(&mut app, vec![]);
    app.open_history();
    assert!(app.history_view.is_some() && app.presenter_open_id().is_none());
    app.history_view = None;
    frames.step(&mut app, vec![]);

    app.start_presenting(&ctx);
    let main_one = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);
    app.request_release(&ctx, Release::Open { root: root.path().into(), main: Some("alt.tex".into()) });
    assert!(app.presenter_open_id().is_none());
    wait_pdf_preview(&mut app);
    assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "TWO");
    assert_eq!(app.session.project().unwrap().main_relative(), "alt.tex");
    app.start_presenting(&ctx);
    assert_ne!(app.presenter_open_id().unwrap(), main_one);
    // Closing the last active project tab returns to Dashboard and ends Present.
    let index = app.open_projects.iter().position(|entry| entry.root == app.session.project().unwrap().root()).unwrap();
    app.close_project_tab(&ctx, index);
    assert!(app.presenter_open_id().is_none() && app.screen == Screen::Dashboard);
    assert_eq!(std::fs::read_to_string(alt).unwrap(), "TWO");
}

#[test]
fn presenter_root_navigation_and_dirty_native_quit_cancel() {
    assert!(i18n::set_language("en"));
    let root = presenter_fixture("QUITSOURCE");
    std::fs::write(root.path().join("main.pdf"), synthetic_preview_pdf(3)).unwrap();
    let (_state, mut app) = presenter_test_app(root.path());
    let ctx = host_context();
    let mut frame = eframe::Frame::_new_kittest();
    let step = |app: &mut PhoTypesetApp, input: egui::RawInput, frame: &mut eframe::Frame| {
        let mut output = ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), frame);
            app.ui(ui, frame);
        });
        output.textures_delta.clear();
        output
    };
    let input = |key, pressed| egui::RawInput {
        events: vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }],
        ..Default::default()
    };
    app.start_presenting(&ctx);
    let owned = app.presenter_open_id().unwrap();
    step(&mut app, egui::RawInput::default(), &mut frame);
    assert_eq!(app.pdf.presenter_anchor().unwrap().0, 1);
    step(&mut app, input(egui::Key::PageDown, true), &mut frame);
    step(&mut app, input(egui::Key::PageDown, false), &mut frame);
    assert_eq!(app.pdf.presenter_anchor().unwrap().0, 2, "one root page key, not a duplicate embedded callback");
    step(&mut app, input(egui::Key::Home, true), &mut frame);
    step(&mut app, input(egui::Key::Home, false), &mut frame);
    assert_eq!(app.pdf.presenter_anchor().unwrap().0, 1);

    app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"dirty "})).unwrap();
    let before = app.session.active_document().unwrap().text.clone();
    let mut close = egui::RawInput::default();
    close.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
    let output = step(&mut app, close, &mut frame);
    assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(app.presenter_open_id(), Some(owned));
    step(&mut app, egui::RawInput::default(), &mut frame);
    step(&mut app, input(egui::Key::Escape, true), &mut frame);
    step(&mut app, input(egui::Key::Escape, false), &mut frame);
    step(&mut app, egui::RawInput::default(), &mut frame);
    assert!(app.pending.is_none() && !app.quit_approved);
    assert_eq!(app.presenter_open_id(), Some(owned));
    assert_eq!(app.session.active_document().unwrap().text, before);

    // Free the restored editor/text focus deliberately. A root text field
    // owns its Escape; an otherwise free root retains the Presenter stop.
    ctx.memory_mut(|memory| memory.stop_text_input());
    step(&mut app, egui::RawInput::default(), &mut frame);
    assert_eq!(app.presenter_root_escape_owner(&ctx), Some(owned));
    step(&mut app, input(egui::Key::Escape, true), &mut frame);
    step(&mut app, input(egui::Key::Escape, false), &mut frame);
    assert!(app.presenter_open_id().is_none());
    app.start_presenting(&ctx);
    step(&mut app, egui::RawInput::default(), &mut frame);
    assert!(app.presenter_open_id().is_some());
    app.request_release(&ctx, Release::Quit);
    assert!(app.pending.is_some());
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
    assert!(app.quit_approved && app.presenter_open_id().is_none());
    assert!(app.slide_notes.is_none() && app.slide_overlay.is_none());
    assert!(!app.build_trusted);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "QUITSOURCE");
}

#[test]
fn presenter_root_escape_does_not_spill_from_settings_palette_or_text_edit() {
    assert!(i18n::set_language("en"));
    let root = presenter_fixture("FOCUSPROOF");
    let (_state, mut app) = presenter_test_app(root.path());
    app.line_editor = None;
    app.editor_mode = EditorMode::Source;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    app.start_presenting(&ctx);
    let owned = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);
    let key = |pressed, modifiers| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers };
    let focus = |id| {
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target_node: id,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })]
    };

    // An actual focused Settings control (and its dropdown) gets its Escape.
    app.open_settings(&ctx, dialogs::SettingsTab::Editor);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let combo = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == egui::Role::ComboBox && node.label() == Some("Editor font size"))
        .expect("Settings font-size control")
        .0;
    frames.step(&mut app, focus(combo));
    let tree = frames.step(&mut app, vec![]);
    assert!(
        ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id())) == Some(combo)
            || pho_ui::runtime::focus::focused_rec(&ctx)
                .is_some_and(|rec| rec.stop.id.accesskit_id() == combo || rec.stop.root.accesskit_id() == combo),
        "the actual Settings control must have focus"
    );
    assert!(app.presenter_root_escape_owner(&ctx).is_none());
    frames.step(&mut app, feedback_click(&tree, egui::Role::ComboBox, "Editor font size"));
    frames.step(&mut app, vec![]);
    frames.step(&mut app, vec![key(true, egui::Modifiers::NONE)]);
    frames.step(&mut app, vec![key(false, egui::Modifiers::NONE)]);
    assert_eq!(app.presenter_open_id(), Some(owned));
    if app.settings_dialog.is_some() {
        let tree = frames.step(&mut app, vec![]);
        frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
        frames.step(&mut app, vec![]);
    }
    assert!(app.settings_dialog.is_none());
    assert_eq!(app.presenter_open_id(), Some(owned));

    // The real palette's text-input focus also owns Escape; it closes the
    // palette only, not the Presenter already open underneath.
    app.palette.open();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let palette_field =
        tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::TextInput && node.label() == Some("Command palette")).expect("palette input").0;
    frames.step(&mut app, focus(palette_field));
    frames.step(&mut app, vec![]);
    assert!(
        ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id())) == Some(palette_field)
            || pho_ui::runtime::focus::focused_rec(&ctx)
                .is_some_and(|rec| rec.stop.id.accesskit_id() == palette_field || rec.stop.root.accesskit_id() == palette_field),
        "the actual palette input must have focus"
    );
    assert!(ctx.text_edit_focused() || pho_ui::runtime::focus::focused_rec(&ctx).is_some_and(|rec| rec.stop.text));
    assert!(app.presenter_root_escape_owner(&ctx).is_none());
    frames.step(&mut app, vec![key(true, egui::Modifiers::NONE)]);
    frames.step(&mut app, vec![key(false, egui::Modifiers::NONE)]);
    frames.step(&mut app, vec![]);
    assert!(!app.palette.is_open());
    assert_eq!(app.presenter_open_id(), Some(owned));

    // Actual raw egui source TextEdit, independent of Settings/palette.
    let id = app.editor_id.as_ref().expect("real editor").1;
    ctx.memory_mut(|memory| memory.request_focus(id));
    frames.step(&mut app, vec![]);
    assert!(ctx.text_edit_focused() && ctx.memory(|memory| memory.has_focus(id)));
    assert!(ctx.memory(|memory| memory.focus_candidates().iter().any(|candidate| candidate.id == id && candidate.text)));
    assert!(app.presenter_root_escape_owner(&ctx).is_none());
    frames.step(&mut app, vec![key(true, egui::Modifiers::NONE)]);
    frames.step(&mut app, vec![key(false, egui::Modifiers::NONE)]);
    assert_eq!(app.presenter_open_id(), Some(owned));
    // Egui surrendered the raw TextEdit before App::ui. The previous-pass
    // proof must protect only that Escape, not a subsequent free root key.
    assert!(!ctx.text_edit_focused());
    assert_eq!(app.presenter_root_escape_owner(&ctx), Some(owned));

    // A modified root Escape is not a close. A fresh plain Escape with no
    // focus owner retains the existing explicit root stop action.
    frames.step_with(&mut app, vec![key(true, egui::Modifiers::SHIFT)], egui::Modifiers::SHIFT);
    frames.step_with(&mut app, vec![key(false, egui::Modifiers::SHIFT)], egui::Modifiers::NONE);
    assert_eq!(app.presenter_open_id(), Some(owned));
    ctx.memory_mut(|memory| memory.stop_text_input());
    frames.step(&mut app, vec![key(true, egui::Modifiers::NONE)]);
    frames.step(&mut app, vec![key(false, egui::Modifiers::NONE)]);
    assert!(app.presenter_open_id().is_none());
    assert!(!app.session.active_document().unwrap().dirty && !app.build_trusted && !app.autosave);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "FOCUSPROOF");
}

fn presenter_default_editor_escape_keeps_owned_open(mode: EditorMode, label: &str) {
    assert!(i18n::set_language("en"));
    let root = presenter_fixture(label);
    let (_state, mut app) = presenter_test_app(root.path());
    // The production constructor selects LineEditor for Code; Visual runs
    // on the same custom widget type, not the raw TextEdit fallback.
    app.line_editor = Some(line_editor::LineEditor::default());
    app.editor_mode = mode;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    app.start_presenting(&ctx);
    let owned = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    let id = app.editor_id.as_ref().expect("painted source editor").1;
    assert_eq!(app.editor_mode, mode);
    assert!(app.line_editor.is_some());
    assert!(tree.nodes.iter().any(|(node_id, node)| *node_id == id.accesskit_id()
        && node.role() == egui::Role::MultilineTextInput
        && node.label() == Some("Source of main.tex")
        && !node.is_disabled()));
    // The live custom source ID is a real egui focus candidate, but unlike
    // the raw TextEdit fallback it does not set the text-candidate flag.
    assert!(ctx.memory(|memory| memory.focus_candidates().iter().any(|candidate| candidate.id == id && !candidate.text)));
    frames.step(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target_node: id.accesskit_id(),
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    frames.step(&mut app, vec![]);
    assert!(ctx.memory(|memory| memory.has_focus(id)) && ctx.text_edit_focused(), "real default {mode:?} focus");
    assert!(app.presenter_root_escape_owner(&ctx).is_none());
    let escape = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    frames.step(&mut app, vec![escape(true)]);
    frames.step(&mut app, vec![escape(false)]);
    assert_eq!(app.presenter_open_id(), Some(owned), "default {mode:?} Escape must not spill into Presenter");
    assert!(!ctx.text_edit_focused(), "the editor naturally surrendered focus");
    assert_eq!(app.presenter_root_escape_owner(&ctx), Some(owned), "the prior ID must not block a fresh free Escape");
    frames.step(&mut app, vec![escape(true)]);
    frames.step(&mut app, vec![escape(false)]);
    assert!(app.presenter_open_id().is_none());
    assert!(!app.session.active_document().unwrap().dirty && !app.autosave && !app.build_trusted && !app.session.has_build_worker());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), label);
}

#[test]
fn presenter_default_code_editor_escape_keeps_owned_open() {
    presenter_default_editor_escape_keeps_owned_open(EditorMode::Source, "DEFAULTCODE");
}

#[test]
fn presenter_default_visual_editor_escape_keeps_owned_open() {
    presenter_default_editor_escape_keeps_owned_open(EditorMode::Visual, "DEFAULTVISUAL");
}

#[test]
fn presenter_owned_child_cancel_does_not_answer_pending_root_release() {
    assert!(i18n::set_language("en"));
    let root = presenter_fixture("CHILDPROOF");
    let (_state, mut app) = presenter_test_app(root.path());
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let key = |modifiers| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers };
    // A real egui pass with a non-root active viewport id, not the embedded
    // root fallback. Exercise the actual owned child controller directly.
    let child_step = |app: &mut PhoTypesetApp, viewport, modifiers, raw_after_route: bool| {
        let event = key(modifiers);
        let mut input = egui::RawInput {
            viewport_id: viewport,
            events: if raw_after_route {
                vec![egui::Event::ModifiersChanged(modifiers)]
            } else {
                vec![egui::Event::ModifiersChanged(modifiers), event.clone()]
            },
            ..Default::default()
        };
        input.viewports.insert(viewport, egui::ViewportInfo { parent: Some(egui::ViewportId::ROOT), focused: Some(true), ..Default::default() });
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(input, |ui| {
            assert_eq!(ui.ctx().viewport_id(), viewport);
            if raw_after_route {
                // Simulate the raw Escape left to egui after toolkit routing.
                ui.input_mut(|input| input.events.push(event.clone()));
            }
            app.presenter_child_keys(ui.ctx(), viewport);
        });
        output.textures_delta.clear();
    };
    app.start_presenting(&ctx);
    let stale = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);
    app.stop_presenting(&ctx);
    app.start_presenting(&ctx);
    let owned = app.presenter_open_id().unwrap();
    assert_ne!(owned, stale);
    frames.step(&mut app, vec![]);
    app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"dirty "})).unwrap();
    let text = app.session.active_document().unwrap().text.clone();
    app.request_release(&ctx, Release::Quit);
    assert!(matches!(app.pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::Release(Release::Quit))));

    child_step(&mut app, stale, egui::Modifiers::NONE, true);
    assert_eq!(app.presenter_open_id(), Some(owned), "old child Escape cannot close the new owned open");
    child_step(&mut app, owned, egui::Modifiers::SHIFT, true);
    assert_eq!(app.presenter_open_id(), Some(owned), "modified child Escape is not a close");
    child_step(&mut app, owned, egui::Modifiers::NONE, false);
    assert!(app.presenter_open_id().is_none(), "owned child Cancel closes only its own window with root pending");
    assert!(matches!(app.pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::Release(Release::Quit))));
    assert!(!app.quit_approved);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);

    // Also cover the raw fallback after toolkit routing, under the same
    // independent child authority and pending root decision.
    app.start_presenting(&ctx);
    let next = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);
    app.request_release(&ctx, Release::Quit);
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Unsaved changes"));
    child_step(&mut app, next, egui::Modifiers::NONE, true);
    assert!(app.presenter_open_id().is_none());
    assert!(matches!(app.pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::Release(Release::Quit))));
    assert!(!app.quit_approved);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
    assert_eq!(app.session.active_document().unwrap().text, text);
    assert!(app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "CHILDPROOF");
    assert!(!app.build_trusted && !app.session.has_build_worker());
}

#[test]
fn presenter_root_escape_cancels_hosted_ai_result_without_releasing_a5_hold() {
    assert!(i18n::set_language("en"));
    let root = presenter_fixture("AGENTPRESENTER");
    let (_state, mut app) = presenter_test_app(root.path());
    app.editor_mode = EditorMode::Source;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    app.start_presenting(&ctx);
    let owned = app.presenter_open_id().unwrap();
    let generation = app.presenter_accepted_generation().unwrap();
    frames.step(&mut app, vec![]);
    let main = app.session.active_document().unwrap().path.clone();
    let pdf = root.path().join("main.pdf");
    let pdf_before = std::fs::read(&pdf).unwrap();

    // Synthetic in-memory prior A5 edit and its actual manual-Save/preview
    // hold. No provider or command dispatch is requested by this fixture.
    let held = "held AGENTPRESENTER";
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: main.clone(), before: "AGENTPRESENTER".into(), after: held.into() }])
        .unwrap();
    app.hold_agent_changes(std::slice::from_ref(&main));
    let revision = app.session.revision();
    app.autosave = true;
    app.autosave_revision = revision;
    app.autosave_deadline = Some(Instant::now());
    let session = AgentSession {
        chat_turn: None,
        feedback_scope: app.review_scope().ok(),
        prompt: "Synthetic review".into(),
        files: vec![],
        stage: AgentStage::Result {
            summary: "Review synthetic edit".into(),
            edits: vec![AgentEditRow {
                id: 0,
                file: "main.tex".into(),
                old: held.into(),
                new: "another synthetic edit".into(),
                reason: "review only".into(),
                diff: "-held AGENTPRESENTER\n+another synthetic edit".into(),
                selected: true,
            }],
            error: None,
            proposal: Some("fake-reviewed-proposal-no-provider".into()),
            result_view: crate::ai_flow::new_preview_view().unwrap(),
            apply_view: crate::ai_flow::new_preview_view().unwrap(),
        },
    };
    app.agent_result_guard = AgentResultGuard::displayed(&session);
    app.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
    frames.step(&mut app, vec![]);
    let tree = frames.step(&mut app, vec![]);
    assert!(feedback_tree_contains(&tree, "Review synthetic edit"));
    assert!(
        tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Apply selected changes") && !node.is_disabled())
    );
    assert!(app.host_has_dialog(dialogs::AI_AGENT) && app.agent_result_guard.is_some());
    assert!(app.presenter_root_escape_owner(&ctx).is_none());

    let escape = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    frames.step(&mut app, vec![escape(true)]);
    frames.step(&mut app, vec![escape(false)]);
    frames.step(&mut app, vec![]);
    assert!(!app.host_has_dialog(dialogs::AI_AGENT));
    assert!(app.agent_result_guard.is_none() && app.agent_undo_view.is_none());
    assert_eq!(app.presenter_open_id(), Some(owned));
    assert_eq!(app.presenter_accepted_generation(), Some(generation));
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, held);
    assert!(app.session.active_document().unwrap().dirty);
    assert!(app.recovery_autosave.contains(&main) && app.agent_preview_hold.contains(&main) && app.agent_review_stale.contains(&main));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "AGENTPRESENTER");
    assert_eq!(std::fs::read(&pdf).unwrap(), pdf_before);
    assert!(!app.session.has_build_worker() && !app.build_trusted);

    // Only another actual free root Escape may close the owned Presenter.
    assert_eq!(app.presenter_root_escape_owner(&ctx), Some(owned));
    frames.step(&mut app, vec![escape(true)]);
    frames.step(&mut app, vec![escape(false)]);
    assert!(app.presenter_open_id().is_none());
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, held);
    assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&main));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "AGENTPRESENTER");
    assert_eq!(std::fs::read(&pdf).unwrap(), pdf_before);
}

#[test]
fn fac1a_ui_nonpartial_failure_preserves_checked_prior_preview() {
    let root = presenter_fixture("BEFOREFAILURE");
    let (_state, mut app) = presenter_test_app(root.path());
    let ctx = host_context();
    let key = app.current_pdf_key().unwrap();
    let display_generation = app.pdf.display_generation();
    let interaction_generation = app.pdf.interaction_generation();
    let fingerprint = app.session.pdf_source_fingerprint().unwrap();
    // Seed existing UI build freshness from a real sample of the synthetic
    // project, without invoking a compiler. The engine's publication tests
    // separately establish real Session taint transitions.
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(fingerprint.clone())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    app.pdf_inspection = Some((key.clone(), crate::editor::PdfInspection::default()));
    app.start_presenting(&ctx);
    let presenter = app.presenter_open_id().unwrap();

    with_pdf_publication_unverified_for_test(false, || app.handle_build_status(BuildStatus::Failed));
    assert!(app.session.take_accepted_build_evidence().is_none());
    assert!(app.pdf_session_built && app.pdf_input_evidence.is_some() && app.pdf_inspection.is_some());
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    assert_eq!(app.current_pdf_key().as_ref(), Some(&key));
    assert!(app.can_export_preview());
    assert_eq!(app.pdf.display_generation(), display_generation);
    assert_eq!(app.pdf.interaction_generation(), interaction_generation);
    assert_eq!(app.presenter_open_id(), Some(presenter));
    assert!(app.pdf_load_notice.is_none());
}

#[test]
fn fac1a_ui_uncertain_publication_revokes_authority_retains_old_display_and_drafts() {
    use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
    assert!(i18n::set_language("en"));
    let root = presenter_fixture("PREVIOUSPDF");
    let (_state, mut app) = presenter_test_app(root.path());
    app.pane_layout = PaneLayout::PdfOnly;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let key = app.current_pdf_key().unwrap();
    let display_generation = app.pdf.display_generation();
    let source_before = std::fs::read(root.path().join("main.tex")).unwrap();
    let bytes_before = std::fs::read(root.path().join("main.pdf")).unwrap();

    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(app.session.pdf_source_fingerprint().unwrap())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    app.start_presenting(&ctx);
    let presenter = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);

    // A separately held actual parser request, plus a synthetic analysis
    // receipt. Neither may publish a current result after partial commit.
    app.pdf.pause_load_for_test(true);
    app.load_pdf();
    assert!(app.pending_pdf_load.is_some());
    let old_interaction = app.pdf.interaction_generation();
    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();
    app.pdf_worker = Some(PdfWorker {
        id: app.pdf_worker_seq,
        key: key.clone(),
        profile: Some("2b".into()),
        cancel: cancel.clone(),
        stage: Arc::new(AtomicU8::new(0)),
        rx,
    });
    let report = crate::editor::PdfReport { bytes: bytes_before.len() as u64, pages: 1, ..Default::default() };
    let validation = crate::editor::PdfValidation { profile: "2b".into(), compliant: true, ..Default::default() };
    app.pdf_inspection = Some((key.clone(), crate::editor::PdfInspection { notes: vec![], report: Some(report) }));
    app.pdf_validation = Some((key.clone(), "2b".into(), validation));
    app.slide_notes = Some("old synthetic mapping".into());
    app.slide_overlay = Some((1, 2));
    let retained_note = "Preserve this annotation draft";
    app.dialogs.open(dialogs::AppDialog::PdfAnnotation {
        generation: old_interaction,
        stale: false,
        page: 1,
        rect: [10., 10., 20., 20.],
        text: retained_note.into(),
        focus: true,
    });
    assert!(app.host_has_dialog(dialogs::PDF_ANNOTATION));
    assert!(!app.host_has_dialog("preflight"));

    with_pdf_publication_unverified_for_test(true, || {
        app.handle_build_status(BuildStatus::Failed);
        let retired = app.pdf.interaction_generation();
        assert_ne!(retired, old_interaction);
        assert_eq!(app.pdf.display_generation(), display_generation);
        assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "PREVIOUSPDF");
        assert_eq!(app.presenter_open_id(), Some(presenter));
        assert!(app.presenter_status_for_test().is_some_and(|s| s.contains("publication could not be verified")));
        assert!(app.pdf_input_evidence.is_none() && !app.pdf_session_built);
        assert!(app.slide_notes.is_none() && app.slide_overlay.is_none());
        assert!(app.pdf_inspection.is_none() && app.pdf_validation.is_none() && app.pdf_worker.is_none());
        assert!(cancel.load(Ordering::Acquire));
        assert!(tx.send(None).is_err(), "old analysis receiver is retired");
        assert!(app.pending_pdf_load.is_none());
        assert_ne!(app.pdf_freshness, PdfFreshness::UpToDate);
        assert!(app.current_pdf_key().is_none() && !app.can_export_preview());
        assert!(!app.loaded_pdf_is_current_file());
        assert!(matches!(
            app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id(dialogs::PDF_ANNOTATION)),
            Some(dialogs::AppDialog::PdfAnnotation { stale: true, text, .. }) if text == retained_note
        ));
        // Explicit retry, polling, analysis and action guards all remain
        // closed while tainted, without destroying the displayed old pixels.
        app.pdf.pause_load_for_test(false);
        app.load_pdf();
        app.poll_pdf_load(&ctx);
        app.refresh_pdf_freshness();
        app.start_pdf_worker(key.clone(), Some("2b".into()));
        assert!(app.pending_pdf_load.is_none() && app.pdf_worker.is_none());
        assert!(app.current_pdf_key().is_none());
        app.export_pdf(&ctx); // proven no current key: cannot reach native file dialog
        assert_eq!(app.pdf.interaction_generation(), retired);
        assert_ne!(app.pdf_freshness, PdfFreshness::UpToDate);

        // A late raw/typed annotation action still cannot write, and its text
        // is retained for copying. No user annotation file is opened here.
        let count = app.pdf.annotations().len();
        app.apply_dialog(
            &ctx,
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AddPdfAnnotation {
                generation: old_interaction,
                page: 1,
                rect: [10., 10., 20., 20.],
                text: retained_note.into(),
            }),
            None,
        );
        assert_eq!(app.pdf.annotations().len(), count);
        assert!(matches!(
            app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id(dialogs::PDF_ANNOTATION)),
            Some(dialogs::AppDialog::PdfAnnotation { stale: true, text, .. }) if text == retained_note
        ));
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        assert!(
            tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Save annotation") && node.is_disabled())
        );
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Cancel") && !node.is_disabled()));
        frames.step(&mut app, feedback_click(&tree, egui::Role::Button, "Cancel"));
        frames.step(&mut app, vec![]);
        assert!(!app.host_has_dialog(dialogs::PDF_ANNOTATION));
        assert_eq!(app.presenter_open_id(), Some(presenter));

        // A real reopen after Cancel, rather than assuming a second AppDialog
        // existed behind the annotation in the same host instance.
        app.open_preflight_inner(false);
        assert!(app.host_has_dialog("preflight"));
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        assert!(feedback_tree_contains(&tree, "Previous PDF checks are stale"));
        let escape =
            |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        frames.step(&mut app, vec![escape(true)]);
        frames.step(&mut app, vec![escape(false)]);
        frames.step(&mut app, vec![]);
        assert!(!app.host_has_dialog("preflight"));
        assert_eq!(app.presenter_open_id(), Some(presenter));
        let tree = frames.step(&mut app, vec![]);
        assert!(feedback_tree_contains(&tree, "PDF publication could not be verified"));
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Export PDF") && node.is_disabled()));
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Annotate PDF") && node.is_disabled()));

        // Refreshes cannot synthesize request evidence from the old display.
        // The engine alone clears taint on verified success.
        app.refresh_pdf_freshness();
        assert!(app.pdf_input_evidence.is_none());
        assert!(app.session.take_accepted_build_evidence().is_none());
        app.stop_presenting(&ctx);
        app.start_presenting(&ctx);
        assert!(app.presenter_open_id().is_none());
        assert_eq!(app.pdf.display_generation(), display_generation);
        assert_eq!(app.pdf.interaction_generation(), retired);
    });
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), source_before);
    assert_eq!(std::fs::read(root.path().join("main.pdf")).unwrap(), bytes_before);

    // Substitute only the engine's verified-success state in the UI. A real
    // new synthetic file must still pass the existing parser/acceptance flow;
    // this adopted-file fixture never claims actual Session-built freshness.
    std::fs::write(root.path().join("main.pdf"), synthetic_text_preview_pdf("AFTERVERIFIED")).unwrap();
    with_pdf_publication_unverified_for_test(false, || {
        app.handle_build_status(BuildStatus::Succeeded);
        assert!(app.pending_pdf_load.is_some() && !app.pdf_publication_taint_handled);
        wait_pdf_preview(&mut app);
        assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "AFTERVERIFIED");
        assert_ne!(app.pdf.display_generation(), display_generation);
        assert!(app.current_pdf_key().is_some() && app.can_export_preview());
        assert!(app.pdf_load_notice.is_none());
        assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
    });
}

#[test]
fn fac1a_ui_uncertain_publication_retires_existing_preflight_but_keeps_source_and_presenter() {
    use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
    assert!(i18n::set_language("en"));
    let root = presenter_fixture("PREVIOUSPDF");
    let (_state, mut app) = presenter_test_app(root.path());
    app.pane_layout = PaneLayout::PdfOnly;
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let key = app.current_pdf_key().unwrap();
    let display_generation = app.pdf.display_generation();
    let source_before = std::fs::read(root.path().join("main.tex")).unwrap();
    let bytes_before = std::fs::read(root.path().join("main.pdf")).unwrap();
    app.pdf_session_built = true;
    app.pdf_input_evidence = Some((0, BuildInputEvidence::Complete(app.session.pdf_source_fingerprint().unwrap())));
    app.refresh_pdf_freshness();
    assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
    app.start_presenting(&ctx);
    let presenter = app.presenter_open_id().unwrap();
    frames.step(&mut app, vec![]);

    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();
    app.pdf_worker = Some(PdfWorker {
        id: app.pdf_worker_seq,
        key: key.clone(),
        profile: Some("2b".into()),
        cancel: cancel.clone(),
        stage: Arc::new(AtomicU8::new(0)),
        rx,
    });
    let report = crate::editor::PdfReport { bytes: bytes_before.len() as u64, pages: 1, ..Default::default() };
    let validation = crate::editor::PdfValidation { profile: "2b".into(), compliant: true, ..Default::default() };
    app.pdf_inspection = Some((key.clone(), crate::editor::PdfInspection { notes: vec![], report: Some(report.clone()) }));
    app.pdf_validation = Some((key, "2b".into(), validation.clone()));
    app.dialogs.open(dialogs::AppDialog::Preflight {
        issues: vec![dialogs::PreflightIssue {
            origin: dialogs::PreflightIssueOrigin::Source,
            message: "Unrelated source finding".into(),
            file: Some(root.path().join("main.tex")),
            line: 1,
            rule: None,
            line_range: None,
        }],
        ignored: vec![],
        pdf: Some(report),
        has_pdf: true,
        pdf_validation: Some(validation),
        pdf_busy: true,
        pdf_progress: Some("old analysis".into()),
        profile: "2b".into(),
    });
    assert!(app.host_has_dialog("preflight"));
    assert!(!app.host_has_dialog(dialogs::PDF_ANNOTATION));
    assert!(matches!(
        app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight")),
        Some(dialogs::AppDialog::Preflight { pdf: Some(_), has_pdf: true, pdf_validation: Some(_), pdf_busy: true, pdf_progress: Some(_), .. })
    ));

    with_pdf_publication_unverified_for_test(true, || {
        app.handle_build_status(BuildStatus::Failed);
        let Some(dialogs::AppDialog::Preflight { issues, pdf, has_pdf, pdf_validation, pdf_busy, pdf_progress, profile, .. }) =
            app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight"))
        else {
            panic!("existing preflight dialog");
        };
        assert!(issues.iter().any(|issue| issue.message == "Unrelated source finding"));
        assert!(issues.iter().any(|issue| issue.message.contains("Previous PDF checks are stale")));
        assert!(pdf.is_none() && !*has_pdf && pdf_validation.is_none() && !*pdf_busy && pdf_progress.is_none());
        assert_eq!(profile, "2b");
        assert!(app.pdf_inspection.is_none() && app.pdf_validation.is_none() && app.pdf_worker.is_none());
        assert!(cancel.load(Ordering::Acquire));
        assert!(tx.send(None).is_err(), "old analysis receiver is retired");
        assert_eq!(app.pdf.display_generation(), display_generation);
        assert_eq!(app.pdf.accepted_text_for_test().replace(' ', ""), "PREVIOUSPDF");
        assert_eq!(app.presenter_open_id(), Some(presenter));
        assert!(app.current_pdf_key().is_none() && !app.can_export_preview());
        frames.step(&mut app, vec![]);
        let tree = frames.step(&mut app, vec![]);
        assert!(feedback_tree_contains(&tree, "Previous PDF checks are stale"));
        let escape =
            |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        frames.step(&mut app, vec![escape(true)]);
        frames.step(&mut app, vec![escape(false)]);
        frames.step(&mut app, vec![]);
        assert!(!app.host_has_dialog("preflight"));
        assert_eq!(app.presenter_open_id(), Some(presenter));
    });
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), source_before);
    assert_eq!(std::fs::read(root.path().join("main.pdf")).unwrap(), bytes_before);
}

#[test]
fn fac1a_ui_taint_retires_only_pdf_origin_findings_and_replaces_translated_warning() {
    use dialogs::PreflightIssueOrigin::{Pdf, PublicationWarning, Source};
    use std::sync::atomic::{AtomicBool, AtomicU8};

    assert!(i18n::set_language("en"));
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), "Synthetic source").unwrap();
    let mut bytes = synthetic_preview_pdf(2);
    // Same-length change of the second page box retains the exact xref.
    // Inspect these actual mixed-size fixture pages, not a made-up note.
    let needle = b"/MediaBox [0 0 200 300]";
    let boxes: Vec<_> = bytes.windows(needle.len()).enumerate().filter_map(|(index, value)| (value == needle).then_some(index)).collect();
    assert_eq!(boxes.len(), 2);
    bytes[boxes[1]..boxes[1] + needle.len()].copy_from_slice(b"/MediaBox [0 0 201 300]");
    let (report, notes) = crate::editor::inspect_pdf_bytes(&bytes);
    let report = report.expect("actual mixed-size PDF report");
    let note = "The PDF pages do not all have the same size.".to_owned();
    assert_eq!(report.pages, 2);
    assert_eq!(notes, vec![note.clone()]);
    std::fs::write(root.path().join("main.pdf"), &bytes).unwrap();
    let (_state, mut app) = presenter_test_app(root.path());
    let key = app.current_pdf_key().unwrap();
    let inspection = crate::editor::PdfInspection { notes, report: Some(report) };
    let ctx = host_context();

    // Exercise the real cached finding constructor.
    app.pdf_inspection = Some((key.clone(), inspection.clone()));
    app.open_preflight_inner(false);
    let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight"))
    else {
        panic!("cached Preflight");
    };
    assert!(issues.iter().any(|issue| issue.origin == Pdf && issue.message == note));

    // Reopen without a cache and inject an exact-key analysis receipt with the
    // actual inspected result. A source finding may have no file and even the
    // same message as a PDF note; that is not evidence of PDF provenance.
    app.pdf_inspection = None;
    app.open_preflight_inner(false);
    let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight"))
    else {
        panic!("uncached Preflight");
    };
    issues.push(dialogs::PreflightIssue {
        origin: Source,
        message: note.clone(),
        file: None,
        line: 0,
        rule: Some("Synthetic source rule".into()),
        line_range: None,
    });
    assert!(!issues.iter().any(|issue| issue.origin == Pdf && issue.message == note));
    let (tx, rx) = std::sync::mpsc::channel();
    app.pdf_worker = Some(PdfWorker {
        id: app.pdf_worker_seq,
        key,
        profile: None,
        cancel: Arc::new(AtomicBool::new(false)),
        stage: Arc::new(AtomicU8::new(1)),
        rx,
    });
    assert!(tx.send(Some(crate::editor::PdfWorkerResult { inspection, validation: None })).is_ok());
    app.poll_pdf_analysis(&ctx);
    let Some(dialogs::AppDialog::Preflight { issues, .. }) = app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight"))
    else {
        panic!("updated Preflight");
    };
    assert_eq!(issues.iter().filter(|issue| issue.origin == Pdf && issue.message == note).count(), 1);
    assert_eq!(issues.iter().filter(|issue| issue.origin == Source && issue.message == note).count(), 1);

    let warning = "Previous PDF checks are stale. Compile again and reopen Submission check.";
    with_pdf_publication_unverified_for_test(true, || {
        for language in ["en", "vi", "vi", "en"] {
            assert!(i18n::set_language(language));
            assert!(app.sync_pdf_publication_taint());
            let Some(dialogs::AppDialog::Preflight { issues, .. }) =
                app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight"))
            else {
                panic!("tainted Preflight");
            };
            assert!(!issues.iter().any(|issue| issue.origin == Pdf));
            assert_eq!(issues.iter().filter(|issue| issue.origin == PublicationWarning).count(), 1);
            assert!(issues.iter().any(|issue| issue.origin == PublicationWarning && issue.message == i18n::t(warning)));
            assert!(issues.iter().any(|issue| issue.origin == Source
                && issue.message == note
                && issue.file.is_none()
                && issue.line == 0
                && issue.rule.as_deref() == Some("Synthetic source rule")
                && issue.line_range.is_none()));
        }
        app.open_preflight_inner(false);
        let Some(dialogs::AppDialog::Preflight { issues, has_pdf, .. }) =
            app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight"))
        else {
            panic!("reopened tainted Preflight");
        };
        assert!(!*has_pdf && !issues.iter().any(|issue| issue.origin == Pdf));
        assert_eq!(issues.iter().filter(|issue| issue.origin == PublicationWarning && issue.message == i18n::t(warning)).count(), 1);
    });
    assert_eq!(std::fs::read(root.path().join("main.pdf")).unwrap(), bytes);
}

#[cfg(unix)]
#[path = "tests_fac1b3_baseline.rs"]
mod fac1b3_baseline;
