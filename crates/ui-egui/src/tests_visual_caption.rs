//! FP4b1 actual synthetic UI events and exact source-bound caption receipt.
use super::*;
use egui::accesskit::{Action, ActionRequest, NodeId, TreeId, TreeUpdate};
use pho_typeset_engine::table_boundary::{VisualCaptionScope, visual_caption_scopes};

const FIRST: &str = "\\begin{figure}[htbp]\r\n  \\includegraphics[width=\\linewidth]{\\detokenize{figures/plot.png}} % keep graphic\r\n  \\caption{Old}\r\n  \\label{fig:one}\r\n\\end{figure}\r\n";
const SECOND: &str = "\\begin{figure}[htbp]\r\n  \\caption{Old}\r\n  \\includegraphics[width=\\linewidth]{\\detokenize{figures/plot.png}} % keep graphic\r\n  \\label{fig:two}\r\n\\end{figure}\r\n";

fn source() -> String {
    format!("Tiếng Việt\r\n{FIRST}{SECOND}After\r\n")
}

fn fixture(text: &str, suffix: &str, existing_asset: bool) -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp) {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join(format!("main.{suffix}")), text).unwrap();
    std::fs::write(root.path().join("other.tex"), text).unwrap();
    if existing_asset {
        std::fs::create_dir(root.path().join("figures")).unwrap();
        image::RgbaImage::from_pixel(4, 4, image::Rgba([12, 34, 56, 255])).save(root.path().join("figures/plot.png")).unwrap();
    }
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
fn caption_buttons(tree: &TreeUpdate) -> Vec<(NodeId, egui::Rect)> {
    let mut found: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::Role::Button && n.label() == Some(i18n::t("Edit caption")))
        .map(|(id, n)| {
            assert!(!n.is_disabled());
            let b = n.bounds().expect("visible caption button");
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
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frames.step(app, vec![egui::Event::PointerMoved(pos)]);
    frames.step(app, vec![button(true)]);
    frames.step(app, vec![button(false)]);
}
fn key(key: egui::Key, pressed: bool) -> Vec<egui::Event> {
    vec![egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }]
}
fn inspect_scope(app: &mut PhoTypesetApp, scope: &VisualCaptionScope) {
    let Some(dialogs::AppDialog::VisualCaption { stamp, text, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("caption modal missing");
    };
    assert_eq!(stamp.scope(), scope);
    assert_eq!(text.as_str(), scope.text.as_str());
}
fn stamp(app: &mut PhoTypesetApp) -> pho_typeset_engine::table_boundary::CaptionEditStamp {
    let Some(dialogs::AppDialog::VisualCaption { stamp, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("caption modal missing");
    };
    stamp.clone()
}

#[test]
fn visual_caption_real_pointer_accesskit_keyboard_focus_matrix_and_manual_undo() {
    let original = source();
    let scopes = visual_caption_scopes(&original);
    assert_eq!(scopes.len(), 2);
    assert!(scopes.iter().all(|scope| scope.detokenized));
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for dark in [false, true] {
            for size in [vec2(900.0, 700.0), vec2(1366.0, 900.0)] {
                // The actual plain PNG exists in half the profiles, is absent
                // in the others. The text-only detokenize anchor must request
                // neither, regardless of asset existence.
                let (root, _private, mut app) = fixture(&original, "tex", dark);
                let main = root.path().join("main.tex");
                let ctx = host_context();
                ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
                let mut frames = Frames::sized(&ctx, size);
                let tree = step(&mut frames, &mut app);
                let buttons = caption_buttons(&tree);
                assert_eq!(buttons.len(), 2, "{language} dark={dark} size={size:?}");
                assert_ne!(buttons[0].0, buttons[1].0);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                assert!(buttons.iter().all(|(_, rect)| screen.contains_rect(*rect) && rect.is_positive()));
                assert!(!buttons[0].1.intersects(buttons[1].1));
                let revision = app.session.revision();
                let pdf = app.pdf.interaction_generation();
                assert!(!app.visual_assets.has_graphic_request());

                // Pointer resolves the second (same image path/caption);
                // explicitly cancel without spending the grant or transaction.
                pointer(&mut frames, &mut app, buttons[1].1.center());
                let tree = step(&mut frames, &mut app);
                inspect_scope(&mut app, &scopes[1]);
                assert_eq!(tree.focus, node(&tree, egui::Role::TextInput, i18n::t("Caption")));
                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Cancel")), Action::Click));
                let tree = step(&mut frames, &mut app);
                assert!(app.dialogs.open_dialogs().is_empty());
                assert_eq!(app.session.revision(), revision);
                assert_eq!(app.session.active_document().unwrap().text, original);
                assert!(!app.visual_assets.has_graphic_request());

                // The independent first AccessKit node is the first exact
                // figure, not a search of the identical decoded caption.
                let buttons = caption_buttons(&tree);
                frames.step(&mut app, action(buttons[0].0, Action::Click));
                step(&mut frames, &mut app);
                inspect_scope(&mut app, &scopes[0]);
                frames.step(&mut app, key(egui::Key::Escape, true));
                frames.step(&mut app, key(egui::Key::Escape, false));
                let tree = step(&mut frames, &mut app);
                assert!(app.dialogs.open_dialogs().is_empty());
                assert_eq!(app.session.revision(), revision);

                // Keyboard activation of the second explicit focused action.
                let second = caption_buttons(&tree)[1].0;
                frames.step(&mut app, action(second, Action::Focus));
                let tree = step(&mut frames, &mut app);
                assert_eq!(tree.focus, second);
                frames.step(&mut app, key(egui::Key::Enter, true));
                frames.step(&mut app, key(egui::Key::Enter, false));
                let tree = step(&mut frames, &mut app);
                inspect_scope(&mut app, &scopes[1]);
                assert_eq!(tree.focus, node(&tree, egui::Role::TextInput, i18n::t("Caption")));
                frames.step(&mut app, vec![egui::Event::Text("Đo3%&".into())]);
                let tree = step(&mut frames, &mut app);
                let draft = match app.dialogs.get_mut::<dialogs::AppDialog>() {
                    Some(dialogs::AppDialog::VisualCaption { text, .. }) => text.clone(),
                    _ => panic!("caption modal closed"),
                };
                assert!(draft.contains("Đo3%&") && draft != "Old");
                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Apply")), Action::Click));
                let tree = step(&mut frames, &mut app);
                let encoded = draft.replace('%', "\\%").replace('&', "\\&");
                let selected = &scopes[1];
                let expected = format!("{}{}{}", &original[..selected.body.start], encoded, &original[selected.body.end..]);
                assert_eq!(app.session.active_document().unwrap().text, expected);
                assert_eq!(app.session.revision(), revision + 1);
                let changed = visual_caption_scopes(&expected);
                assert_eq!(changed[0], scopes[0]);
                assert_ne!(changed[1].graphic_line.start, scopes[1].graphic_line.start);
                inspect_scope(&mut app, &changed[1]);
                let path = app.session.active_document().unwrap().path.clone();
                assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
                app.autosave = true;
                app.autosave_revision = app.session.revision();
                app.autosave_deadline = Some(std::time::Instant::now() - Duration::from_secs(1));
                app.autosave_tick(&ctx);
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert_eq!(app.session.status(), pho_typeset_engine::BuildStatus::Idle);
                assert!(!app.visual_assets.has_graphic_request());

                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Undo caption edit")), Action::Click));
                step(&mut frames, &mut app);
                inspect_scope(&mut app, &scopes[1]);
                assert_eq!(app.session.active_document().unwrap().text, original);
                assert!(!app.session.active_document().unwrap().dirty && !app.recovery_autosave.contains(&path));
                assert!(app.caption_undo.is_none());
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert_eq!(std::fs::read_to_string(main).unwrap(), original);
                assert!(!app.visual_assets.has_graphic_request());
            }
        }
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn visual_caption_stale_button_modal_cancel_mode_activation_source_and_disk() {
    assert!(i18n::set_language("en"));
    let original = source();
    let (root, _private, mut app) = fixture(&original, "tex", false);
    let main = root.path().join("main.tex");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let tree = step(&mut frames, &mut app);
    let old = caption_buttons(&tree)[0].0;
    let (_, editor_id) = app.editor_id.clone().unwrap();

    let mut state = egui::text_edit::TextEditState::load(&ctx, editor_id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(1), egui::text::CCursor::new(2))));
    state.store(&ctx, editor_id);
    ctx.memory_mut(|memory| memory.request_focus(editor_id));
    let tree = step(&mut frames, &mut app);
    let selected = caption_buttons(&tree)[0].0;
    assert_ne!(selected, old);
    frames.step(&mut app, action(old, Action::Click));
    assert!(app.dialogs.open_dialogs().is_empty());

    app.session.open_file(root.path().join("other.tex")).unwrap();
    app.session.open_file(&main).unwrap();
    let tree = step(&mut frames, &mut app);
    let activated = caption_buttons(&tree)[0].0;
    assert_ne!(activated, selected);
    frames.step(&mut app, action(selected, Action::Click));
    assert!(app.dialogs.open_dialogs().is_empty());

    frames.step(&mut app, action(activated, Action::Click));
    let tree = step(&mut frames, &mut app);
    let cancelled = stamp(&mut app);
    frames.step(&mut app, action(node(&tree, egui::Role::Button, "Cancel"), Action::Click));
    let tree = step(&mut frames, &mut app);
    assert!(app.dialogs.open_dialogs().is_empty());
    let revision = app.session.revision();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualCaptionApply(cancelled, "cancelled".into())), None);
    assert!(app.toast.as_ref().unwrap().error);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, original);

    let button = caption_buttons(&tree)[0].0;
    frames.step(&mut app, action(button, Action::Click));
    step(&mut frames, &mut app);
    let old_mode = stamp(&mut app);
    app.editor_mode = EditorMode::Source;
    step(&mut frames, &mut app);
    app.editor_mode = EditorMode::Visual;
    step(&mut frames, &mut app);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualCaptionApply(old_mode, "mode".into())), None);
    assert!(app.toast.as_ref().unwrap().error);
    assert_eq!(app.session.revision(), revision);
    frames.step(&mut app, key(egui::Key::Escape, true));
    frames.step(&mut app, key(egui::Key::Escape, false));
    step(&mut frames, &mut app);

    let path = app.session.active_document().unwrap().path.clone();
    let updated = format!("new prefix\r\n{original}");
    let previous = caption_buttons(&step(&mut frames, &mut app))[0].0;
    app.session.apply_transaction(vec![pho_typeset_engine::BufferEdit { path, before: original.clone(), after: updated.clone() }]).unwrap();
    frames.step(&mut app, action(previous, Action::Click));
    let tree = step(&mut frames, &mut app);
    assert!(app.dialogs.open_dialogs().is_empty());
    assert_eq!(app.session.active_document().unwrap().text, updated);

    let current = caption_buttons(&tree)[0].0;
    frames.step(&mut app, action(current, Action::Click));
    step(&mut frames, &mut app);
    let stale = stamp(&mut app);
    let revision = app.session.revision();
    std::fs::rename(&main, root.path().join("old.keep")).unwrap();
    std::fs::write(&main, &original).unwrap();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualCaptionApply(stale, "Wrong".into())), None);
    assert!(app.toast.as_ref().unwrap().error);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, updated);
    assert_eq!(std::fs::read_to_string(main).unwrap(), original);
    assert!(app.caption_undo.is_none());
    assert!(!app.visual_assets.has_graphic_request());
}

#[test]
fn visual_caption_unsupported_detokenize_code_typst_and_legacy_graphics() {
    assert!(i18n::set_language("en"));
    for text in [
        FIRST.replace("figures/plot.png", "../outside.png"),
        FIRST.replace("figures/plot.png", "{nested}"),
        FIRST.replace("\\caption{Old}", "\\caption[Short]{Old}"),
    ] {
        let scan = crate::visual::scan_latex(&text);
        assert!(scan.caption_actions.is_empty());
        assert!(!scan.folds.iter().any(|fold| matches!(fold.kind, crate::visual::FoldKind::CaptionGraphic)));
        let (_root, _private, mut app) = fixture(&text, "tex", false);
        let ctx = host_context();
        let mut frames = Frames::new(&ctx);
        assert!(caption_buttons(&step(&mut frames, &mut app)).is_empty());
        assert!(!app.visual_assets.has_graphic_request());
    }
    let legacy = FIRST.replace("\\detokenize{figures/plot.png}", "figures/plot.png");
    let scan = crate::visual::scan_latex(&legacy);
    assert!(scan.folds.iter().any(|fold| matches!(fold.kind, crate::visual::FoldKind::Graphic { .. })));
    assert!(!scan.folds.iter().any(|fold| matches!(fold.kind, crate::visual::FoldKind::CaptionGraphic)));
    assert_eq!(scan.caption_actions.len(), 1);
    let (_root, _private, mut app) = fixture(FIRST, "tex", false);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    assert_eq!(caption_buttons(&step(&mut frames, &mut app)).len(), 1);
    app.editor_mode = EditorMode::Source;
    assert!(caption_buttons(&step(&mut frames, &mut app)).is_empty());
    let (_root, _private, mut app) = fixture(FIRST, "typ", false);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    assert!(caption_buttons(&step(&mut frames, &mut app)).is_empty());
    assert!(!app.visual_assets.has_graphic_request());
}

#[test]
fn visual_caption_undo_keeps_prior_manual_hold_and_dirty_bytes() {
    assert!(i18n::set_language("en"));
    let original = source();
    let (root, _private, mut app) = fixture(&original, "tex", false);
    let path = app.session.active_document().unwrap().path.clone();
    let dirty = format!("already dirty\r\n{original}");
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: path.clone(), before: original.clone(), after: dirty.clone() }])
        .unwrap();
    app.recovery_autosave.insert(path.clone());
    let scope = visual_caption_scopes(&dirty).remove(0);
    let ctx = host_context();
    app.open_visual_caption_scope(&scope);
    let view = stamp(&mut app);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualCaptionApply(view, "Changed".into())), None);
    let view = stamp(&mut app);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoVisualCaption(view)), None);
    assert_eq!(app.session.active_document().unwrap().text, dirty);
    assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), original);
    assert!(app.caption_undo.is_none());
}
