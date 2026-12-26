//! FP4c actual synthetic controls and trusted-preview hold (no real TeX runs).
use super::*;
use egui::accesskit::{Action, ActionRequest, NodeId, TreeId, TreeUpdate};
use pho_typeset_engine::table_boundary::{FormulaEditStamp, VisualFormulaScope, visual_formula_scopes};

const SOURCE: &str = "Tiếng Việt\r\n  \\[ x + y \\] % first\r\n  \\[ x + y \\] % second\r\nHết\r\n";

fn fixture(text: &str, suffix: &str) -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp) {
    let root = tempfile::tempdir().unwrap_or_else(|e| panic!("synthetic project: {e}"));
    let private = tempfile::tempdir().unwrap_or_else(|e| panic!("synthetic recovery: {e}"));
    std::fs::write(root.path().join(format!("main.{suffix}")), text).unwrap_or_else(|e| panic!("main: {e}"));
    std::fs::write(root.path().join("other.tex"), text).unwrap_or_else(|e| panic!("other: {e}"));
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(private.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), Some(PathBuf::from(format!("main.{suffix}"))), false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    (root, private, app)
}

fn action(id: NodeId, action: Action) -> Vec<egui::Event> {
    vec![egui::Event::AccessKitActionRequest(ActionRequest { action, target_node: id, target_tree: TreeId::ROOT, data: None })]
}

fn node(tree: &TreeUpdate, role: egui::Role, label: &str) -> NodeId {
    tree.nodes.iter().find(|(_, n)| n.role() == role && n.label() == Some(label)).unwrap_or_else(|| panic!("missing {label:?}")).0
}

fn buttons(tree: &TreeUpdate) -> Vec<(NodeId, egui::Rect)> {
    let mut found: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::Role::Button && n.label() == Some(i18n::t("Edit equation")))
        .map(|(id, n)| {
            let b = n.bounds().unwrap_or_else(|| panic!("visible equation button"));
            (*id, egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)))
        })
        .collect();
    found.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    found
}

fn step(frames: &mut Frames, app: &mut PhoTypesetApp) -> TreeUpdate {
    frames.step(app, vec![]);
    frames.step(app, vec![])
}

fn pointer(frames: &mut Frames, app: &mut PhoTypesetApp, pos: egui::Pos2) {
    let click = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frames.step(app, vec![egui::Event::PointerMoved(pos)]);
    frames.step(app, vec![click(true)]);
    frames.step(app, vec![click(false)]);
}

fn key(key: egui::Key, pressed: bool) -> Vec<egui::Event> {
    vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }]
}

fn stamp(app: &mut PhoTypesetApp, scope: &VisualFormulaScope) -> FormulaEditStamp {
    let Some(dialogs::AppDialog::VisualFormula { stamp, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("equation modal missing");
    };
    assert_eq!(stamp.scope(), scope);
    stamp.clone()
}

fn draft(app: &mut PhoTypesetApp) -> String {
    let Some(dialogs::AppDialog::VisualFormula { expression, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("equation draft missing")
    };
    expression.clone()
}

#[test]
fn visual_formula_real_pointer_accesskit_keyboard_matrix_manual_hold_and_undo() {
    let scopes = visual_formula_scopes(SOURCE);
    assert_eq!(scopes.len(), 2);
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for dark in [false, true] {
            for size in [vec2(900.0, 700.0), vec2(1366.0, 900.0)] {
                let (root, _private, mut app) = fixture(SOURCE, "tex");
                let main = root.path().join("main.tex");
                let ctx = host_context();
                ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
                let mut frames = Frames::sized(&ctx, size);
                let tree = step(&mut frames, &mut app);
                let targets = buttons(&tree);
                assert_eq!(targets.len(), 2, "{language} dark={dark} size={size:?}");
                assert_ne!(targets[0].0, targets[1].0);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                assert!(targets.iter().all(|(_, rect)| screen.contains_rect(*rect) && rect.is_positive()));
                assert!(!targets[0].1.intersects(targets[1].1));
                let revision = app.session.revision();
                let pdf = app.pdf.interaction_generation();

                pointer(&mut frames, &mut app, targets[1].1.center());
                let tree = step(&mut frames, &mut app);
                stamp(&mut app, &scopes[1]);
                assert_eq!(tree.focus, node(&tree, egui::Role::TextInput, i18n::t("Expression")));
                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Cancel")), Action::Click));
                let tree = step(&mut frames, &mut app);
                assert!(app.dialogs.open_dialogs().is_empty());
                assert_eq!(app.session.revision(), revision);
                assert_eq!(app.session.active_document().unwrap().text, SOURCE);

                frames.step(&mut app, action(buttons(&tree)[0].0, Action::Click));
                step(&mut frames, &mut app);
                stamp(&mut app, &scopes[0]);
                frames.step(&mut app, key(egui::Key::Escape, true));
                frames.step(&mut app, key(egui::Key::Escape, false));
                let tree = step(&mut frames, &mut app);
                assert!(app.dialogs.open_dialogs().is_empty());
                let second = buttons(&tree)[1].0;
                frames.step(&mut app, action(second, Action::Focus));
                let tree = step(&mut frames, &mut app);
                assert_eq!(tree.focus, second);
                frames.step(&mut app, key(egui::Key::Enter, true));
                frames.step(&mut app, key(egui::Key::Enter, false));
                let tree = step(&mut frames, &mut app);
                stamp(&mut app, &scopes[1]);
                assert_eq!(tree.focus, node(&tree, egui::Role::TextInput, i18n::t("Expression")));
                frames.step(&mut app, vec![egui::Event::Text("z".into())]);
                let tree = step(&mut frames, &mut app);
                let old_apply = node(&tree, egui::Role::Button, i18n::t("Apply"));
                frames.step(&mut app, vec![egui::Event::Text("w".into())]);
                step(&mut frames, &mut app);
                // Return from B to A, then old A's action is still retired.
                frames.step(&mut app, key(egui::Key::Backspace, true));
                frames.step(&mut app, key(egui::Key::Backspace, false));
                let tree = step(&mut frames, &mut app);
                assert!(draft(&mut app).contains('z') && !draft(&mut app).contains('w'));
                assert_ne!(node(&tree, egui::Role::Button, i18n::t("Apply")), old_apply);
                frames.step(&mut app, action(old_apply, Action::Click));
                step(&mut frames, &mut app);
                assert_eq!(app.session.revision(), revision);
                frames.step(&mut app, vec![egui::Event::Text("w".into())]);
                let tree = step(&mut frames, &mut app);
                let expression = draft(&mut app);
                assert!(expression.contains("zw") && expression != "x + y");
                assert_ne!(node(&tree, egui::Role::Button, i18n::t("Apply")), old_apply);
                // The old actual AccessKit action cannot act on the new draft.
                frames.step(&mut app, action(old_apply, Action::Click));
                let tree = step(&mut frames, &mut app);
                assert_eq!(app.session.revision(), revision);
                assert_eq!(draft(&mut app), expression);
                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Apply")), Action::Click));
                let tree = step(&mut frames, &mut app);
                let selected = &scopes[1];
                let expected = format!("{}{}{}", &SOURCE[..selected.body.start], expression, &SOURCE[selected.body.end..]);
                assert_eq!(app.session.active_document().unwrap().text, expected);
                assert_eq!(app.session.revision(), revision + 1);
                let next = visual_formula_scopes(&expected);
                assert_eq!(next[0], scopes[0]);
                stamp(&mut app, &next[1]);
                let path = app.session.active_document().unwrap().path.clone();
                assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
                assert!(app.formula_preview_hold.contains(&path));
                assert_eq!(std::fs::read_to_string(&main).unwrap(), SOURCE);
                app.autosave = true;
                app.build_on_save = true;
                assert!(!app.build_trusted); // no real TeX or implicit trust
                app.autosave_revision = app.session.revision();
                app.autosave_deadline = Some(std::time::Instant::now() - Duration::from_secs(1));
                app.autosave_tick(&ctx);
                assert_eq!(std::fs::read_to_string(&main).unwrap(), SOURCE);
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert_eq!(app.session.status(), pho_typeset_engine::BuildStatus::Idle);
                assert!(!app.visual_assets.math_wanted_for_test());

                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Undo equation edit")), Action::Click));
                step(&mut frames, &mut app);
                stamp(&mut app, &scopes[1]);
                assert_eq!(app.session.active_document().unwrap().text, SOURCE);
                assert!(!app.session.active_document().unwrap().dirty && !app.recovery_autosave.contains(&path));
                assert!(app.formula_preview_hold.contains(&path));
                assert!(app.formula_undo.is_none());
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert_eq!(std::fs::read_to_string(main).unwrap(), SOURCE);
            }
        }
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn visual_formula_trusted_first_held_frame_cancels_fake_jobs_no_inputs_or_cached_picture() {
    use std::sync::atomic::Ordering;
    assert!(i18n::set_language("en"));
    let (root, _private, mut app) = fixture(SOURCE, "tex");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    step(&mut frames, &mut app);
    let formula_key = crate::visual::scan_latex(SOURCE)
        .folds
        .into_iter()
        .find_map(|fold| match fold.kind {
            crate::visual::FoldKind::Math { formula } => Some(formula),
            _ => None,
        })
        .unwrap();
    // Genuine headless cached texture and fake channel, never a real compiler.
    app.visual_assets.seed_math_cache_for_test(&ctx, &formula_key);
    step(&mut frames, &mut app);
    assert!(app.visual_editor.math_picture_block_for_test());
    let scopes = visual_formula_scopes(SOURCE);
    app.open_visual_formula_scope(&scopes[1]);
    let stamp_before = stamp(&mut app, &scopes[1]);
    let (visual_cancel, visual_tx) = app.visual_assets.seed_math_job_for_test(&formula_key);
    let (caret_cancel, caret_tx) = app.math_preview.seed_pending_for_test(&formula_key);
    let path = app.session.active_document().unwrap().path.clone();
    let pdf = app.pdf.interaction_generation();
    app.build_trusted = true;
    app.equation_preview = true;
    crate::editor::without_formula_inputs_for_test(|| {
        app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualFormulaApply(stamp_before, "x^2 + y".into())), None);
        assert!(app.formula_preview_hold.contains(&path));
        assert!(visual_cancel.load(Ordering::Relaxed) && caret_cancel.load(Ordering::Relaxed));
        assert!(!app.visual_assets.math_wanted_for_test() && !app.math_preview.is_active());
        let _ = visual_tx.send(Ok(egui::ColorImage::new([4, 4], vec![theme::ink(255); 16])));
        assert!(caret_tx.send(Ok(None)).is_err());
        frames.step(&mut app, vec![]);
        // The unchanged duplicate and its old cache are present, yet must
        // not be painted or re-requested even on the very first held frame.
        assert!(!app.visual_editor.math_picture_block_for_test());
        assert!(!app.visual_assets.math_wanted_for_test() && !app.math_preview.is_active());
        // The old same-key host's replacement Cancel has now been
        // delivered; it must leave the fresh live receipt/grant intact.
        assert!(app.host_has_dialog(dialogs::VISUAL_FORMULA));
        assert!(app.formula_undo.as_ref().is_some_and(|undo| app.session.can_undo_formula_edit(&undo.receipt)));
        let current = visual_formula_scopes(&app.session.active_document().unwrap().text)[1].clone();
        let undo = stamp(&mut app, &current);
        app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoVisualFormula(undo)), None);
        assert_eq!(
            app.session.active_document().unwrap().text,
            SOURCE,
            "Undo result: {:?}",
            app.toast.as_ref().map(|toast| (&toast.message, toast.error))
        );
        assert!(!app.session.active_document().unwrap().dirty && !app.recovery_autosave.contains(&path));
        assert!(app.formula_preview_hold.contains(&path));
        frames.step(&mut app, vec![]);
        assert!(!app.visual_editor.math_picture_block_for_test());
        let cancelled = stamp(&mut app, &scopes[1]);
        let after_undo_revision = app.session.revision();
        frames.step(&mut app, key(egui::Key::Escape, true));
        frames.step(&mut app, key(egui::Key::Escape, false));
        assert!(!app.host_has_dialog(dialogs::VISUAL_FORMULA));
        // Genuine current-host Escape must revoke the new grant, unlike
        // the earlier stale replacement Cancel.
        app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualFormulaApply(cancelled, "x^9+y".into())), None);
        assert_eq!(app.session.revision(), after_undo_revision);
        assert_eq!(app.session.active_document().unwrap().text, SOURCE);
        assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
        app.editor_mode = EditorMode::Source;
        step(&mut frames, &mut app);
        app.pane_layout = PaneLayout::PdfOnly;
        step(&mut frames, &mut app);
        app.pane_layout = PaneLayout::EditorOnly;
        app.editor_mode = EditorMode::Visual;
        step(&mut frames, &mut app);
        assert!(!app.visual_editor.math_picture_block_for_test() && !app.visual_assets.math_wanted_for_test());
        app.save(&ctx, false); // clean no-op is not a verified source write
        assert!(app.formula_preview_hold.contains(&path));
        assert_eq!(app.pdf.interaction_generation(), pdf);
        assert_eq!(app.session.status(), pho_typeset_engine::BuildStatus::Idle);
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
    });
    // An unrelated document keeps its ordinary trusted cache path. We use a
    // warm fake texture (no worker), and leave the original held source held.
    app.build_trusted = false; // never start an actual engine in synthetic QA
    app.session.open_file(root.path().join("other.tex")).unwrap();
    app.visual_assets.seed_math_cache_for_test(&ctx, &formula_key);
    step(&mut frames, &mut app);
    assert!(app.visual_editor.math_picture_block_for_test());
    assert!(app.formula_preview_hold.contains(&path));
}

#[test]
fn visual_formula_unsupported_code_typst_stale_and_verified_dirty_save() {
    assert!(i18n::set_language("en"));
    let ctx = host_context();
    for (text, suffix) in [
        ("\\begin{equation*} x + y \\end{equation*}\n", "tex"),
        ("\\[ \\text{unsupported} \\]\n", "tex"),
        ("\\begin{minted}{tex}\ntext\n\\end{minted}\n\\[ x + y \\]\n", "tex"),
        ("$x+y$\n", "typ"),
    ] {
        let (_root, _private, mut app) = fixture(text, suffix);
        let mut frames = Frames::new(&ctx);
        assert!(buttons(&step(&mut frames, &mut app)).is_empty());
    }
    let (root, _private, mut app) = fixture(SOURCE, "tex");
    let mut frames = Frames::new(&ctx);
    let old_tree = step(&mut frames, &mut app);
    let old_id = buttons(&old_tree)[0].0;
    app.editor_mode = EditorMode::Source;
    assert!(buttons(&step(&mut frames, &mut app)).is_empty());
    app.editor_mode = EditorMode::Visual;
    let tree = step(&mut frames, &mut app);
    assert_ne!(buttons(&tree)[0].0, old_id);
    frames.step(&mut app, action(old_id, Action::Click));
    assert!(app.dialogs.open_dialogs().is_empty());
    let scopes = visual_formula_scopes(SOURCE);
    app.open_visual_formula_scope(&scopes[0]);
    let stale = stamp(&mut app, &scopes[0]);
    app.session.cancel_formula_edit();
    let revision = app.session.revision();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualFormulaApply(stale, "x".into())), None);
    assert_eq!(app.session.revision(), revision);
    assert!(app.formula_preview_hold.is_empty());
    app.open_visual_formula_scope(&scopes[0]);
    let current = stamp(&mut app, &scopes[0]);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualFormulaApply(current, "x^2 + y".into())), None);
    let path = app.session.active_document().unwrap().path.clone();
    assert!(app.formula_preview_hold.contains(&path));
    app.session.open_file(root.path().join("other.tex")).unwrap();
    assert!(app.write_files(false)); // unrelated source cannot retire the hold
    assert!(app.formula_preview_hold.contains(&path));
    app.session.open_file(&path).unwrap();
    assert!(app.write_files(false)); // explicitly requested dirty source succeeds
    assert!(!app.formula_preview_hold.contains(&path) && !app.recovery_autosave.contains(&path));
    assert_eq!(std::fs::read_to_string(path).unwrap(), SOURCE.replacen("x + y", "x^2 + y", 1));
}

#[test]
fn visual_formula_undo_restores_prior_dirty_exclusion_and_hold_follows_rename() {
    assert!(i18n::set_language("en"));
    let (root, _private, mut app) = fixture(SOURCE, "tex");
    let ctx = host_context();
    let path = app.session.active_document().unwrap().path.clone();
    let dirty_before = format!("% dirty before\r\n{SOURCE}");
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: path.clone(), before: SOURCE.into(), after: dirty_before.clone() }])
        .unwrap();
    app.recovery_autosave.insert(path.clone());
    let scope = visual_formula_scopes(&dirty_before).remove(0);
    app.open_visual_formula_scope(&scope);
    let first = stamp(&mut app, &scope);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualFormulaApply(first, "x^5 + y".into())), None);
    let next = visual_formula_scopes(&app.session.active_document().unwrap().text).remove(0);
    let undo = stamp(&mut app, &next);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoVisualFormula(undo)), None);
    assert_eq!(app.session.active_document().unwrap().text, dirty_before);
    assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
    assert!(app.formula_preview_hold.contains(&path));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), SOURCE);
    // Existing verified explicit Save of dirty source releases both holds.
    assert!(app.write_files(false));
    assert!(!app.formula_preview_hold.contains(&path) && !app.recovery_autosave.contains(&path));
    // Create a clean Undo hold, then verify an ordinary source rename follows it.
    let scope = visual_formula_scopes(&dirty_before).remove(0);
    app.open_visual_formula_scope(&scope);
    let first = stamp(&mut app, &scope);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualFormulaApply(first, "x^6 + y".into())), None);
    let next = visual_formula_scopes(&app.session.active_document().unwrap().text).remove(0);
    let undo = stamp(&mut app, &next);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoVisualFormula(undo)), None);
    assert!(!app.session.active_document().unwrap().dirty && app.formula_preview_hold.contains(&path));
    app.apply_file_action(FileActionState {
        action: FileAction::Rename,
        target: Some("main.tex".into()),
        path: "paper.tex".into(),
        error: None,
        focus: false,
    });
    let renamed = root.path().join("paper.tex").canonicalize().unwrap();
    assert!(!app.formula_preview_hold.contains(&path) && app.formula_preview_hold.contains(&renamed));
    assert_eq!(std::fs::read_to_string(renamed).unwrap(), dirty_before);
}

#[test]
fn visual_formula_multiline_numbered_raw_comments_label_and_padding_apply_undo() {
    assert!(i18n::set_language("en"));
    const MULTILINE: &str = "\\documentclass{article}\r\n\\begin{document}\r\nTiếng Việt\r\n  \\begin{equation}\r\n  E = mc^2  % body comment\r\n  \\label{eq:energy} % label comment\r\n  \\end{equation} % closing comment\r\n\\end{document}\r\n";
    let (root, _private, mut app) = fixture(MULTILINE, "tex");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let tree = step(&mut frames, &mut app);
    let targets = buttons(&tree);
    assert_eq!(targets.len(), 1);
    let scopes = visual_formula_scopes(MULTILINE);
    assert_eq!(scopes.len(), 1);
    assert_eq!(scopes[0].expression, "E = mc^2");
    assert_eq!(
        &MULTILINE[scopes[0].physical.clone()],
        "  \\begin{equation}\r\n  E = mc^2  % body comment\r\n  \\label{eq:energy} % label comment\r\n  \\end{equation} % closing comment\r"
    );
    let revision = app.session.revision();
    let pdf = app.pdf.interaction_generation();
    pointer(&mut frames, &mut app, targets[0].1.center());
    step(&mut frames, &mut app);
    stamp(&mut app, &scopes[0]);
    frames.step(&mut app, vec![egui::Event::Text("z".into())]);
    let tree = step(&mut frames, &mut app);
    let expression = draft(&mut app);
    assert!(expression.contains('z') && expression != scopes[0].expression);
    frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Apply")), Action::Click));
    let tree = step(&mut frames, &mut app);
    let expected = format!("{}{}{}", &MULTILINE[..scopes[0].body.start], expression, &MULTILINE[scopes[0].body.end..]);
    assert_eq!(app.session.active_document().unwrap().text, expected);
    assert_eq!(app.session.revision(), revision + 1);
    let next = visual_formula_scopes(&expected);
    stamp(&mut app, &next[0]);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), MULTILINE);
    assert_eq!(app.pdf.interaction_generation(), pdf);
    assert!(!app.visual_assets.math_wanted_for_test());
    frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Undo equation edit")), Action::Click));
    step(&mut frames, &mut app);
    stamp(&mut app, &scopes[0]);
    assert_eq!(app.session.active_document().unwrap().text, MULTILINE);
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), MULTILINE);
    assert_eq!(app.pdf.interaction_generation(), pdf);
}
