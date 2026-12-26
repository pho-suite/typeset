//! FP4a-1 contextual Visual table action: real headless UI events.
use super::*;
use egui::accesskit::{Action, ActionRequest, NodeId, TreeId, TreeUpdate};
use pho_typeset_engine::table_boundary::{TableCellTarget, TableEditOperation};
use std::ops::Range;

const TABLE: &str = "\\begin{tabular}{lc}\nA & B \\\\\nC & D \\\\\n\\end{tabular}";

fn source() -> String {
    format!("Tiếng Việt\n{TABLE}\n{TABLE}\nAfter\n")
}

fn fixture(text: &str, suffix: &str) -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp) {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    let file = root.path().join(format!("main.{suffix}"));
    std::fs::write(&file, text).unwrap();
    std::fs::write(root.path().join("other.tex"), text).unwrap();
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

fn click(id: NodeId) -> Vec<egui::Event> {
    vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Action::Click, target_node: id, target_tree: TreeId::ROOT, data: None })]
}

fn focus(id: NodeId) -> Vec<egui::Event> {
    vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Action::Focus, target_node: id, target_tree: TreeId::ROOT, data: None })]
}

fn node(tree: &TreeUpdate, role: egui::Role, label: &str) -> NodeId {
    tree.nodes.iter().find(|(_, n)| n.role() == role && n.label() == Some(label)).unwrap_or_else(|| panic!("missing {label:?}")).0
}

fn contextual_buttons(tree: &TreeUpdate) -> Vec<(NodeId, egui::Rect)> {
    let mut found: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::Role::Button && n.label() == Some(i18n::t("Edit table cells")))
        .map(|(id, n)| {
            assert!(!n.is_disabled());
            let b = n.bounds().expect("visible button bounds");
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

fn inspect_scope(app: &mut PhoTypesetApp, expected: &Range<usize>, table: usize) {
    let Some(dialogs::AppDialog::TableCells { scope, cells, selected, text, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("contextual table modal did not open");
    };
    assert_eq!(scope.as_ref(), Some(expected));
    assert_eq!(cells.len(), 4);
    assert!(cells.iter().all(|cell| cell.table == table));
    assert_eq!(*selected, Some(0));
    assert_eq!(text.as_str(), cells[0].text.as_str());
}

fn pointer(frames: &mut Frames, app: &mut PhoTypesetApp, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frames.step(app, vec![egui::Event::PointerMoved(pos)]);
    frames.step(app, vec![button(true)]);
    frames.step(app, vec![button(false)]);
}

#[test]
fn visual_table_contextual_real_pointer_accesskit_focus_matrix_and_undo() {
    let original = source();
    let first_start = original.find(TABLE).unwrap();
    let second_start = original.rfind(TABLE).unwrap();
    let first = first_start..first_start + TABLE.len();
    let second = second_start..second_start + TABLE.len();
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for dark in [false, true] {
            for size in [vec2(640.0, 720.0), vec2(1366.0, 900.0)] {
                let (root, _private, mut app) = fixture(&original, "tex");
                let main = root.path().join("main.tex");
                let ctx = host_context();
                ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
                let mut frames = Frames::sized(&ctx, size);
                let tree = step(&mut frames, &mut app);
                let buttons = contextual_buttons(&tree);
                assert_eq!(buttons.len(), 2, "{language} dark={dark} size={size:?}");
                assert_ne!(buttons[0].0, buttons[1].0);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                assert!(buttons.iter().all(|(_, rect)| screen.contains_rect(*rect) && rect.is_positive()));
                assert!(!buttons[0].1.intersects(buttons[1].1));
                let revision = app.session.revision();
                let pdf = app.pdf.interaction_generation();

                // Identical rendered tables, different exact source extents:
                // the pointer must open the second, not the first.
                pointer(&mut frames, &mut app, buttons[1].1.center());
                let tree = step(&mut frames, &mut app);
                inspect_scope(&mut app, &second, 2);
                assert_eq!(tree.focus, node(&tree, egui::Role::TextInput, i18n::t("Cell text")));
                assert!(
                    !tree.nodes.iter().any(|(_, n)| n.label() == Some(i18n::t("Insert row below")) || n.label() == Some(i18n::t("Paste into cells")))
                );
                frames.step(&mut app, click(node(&tree, egui::Role::Button, i18n::t("Cancel"))));
                let tree = step(&mut frames, &mut app);
                assert!(app.dialogs.open_dialogs().is_empty());
                assert_eq!(app.session.revision(), revision);
                assert!(!app.session.active_document().unwrap().dirty);
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);

                let buttons = contextual_buttons(&tree);
                assert_eq!(buttons.len(), 2);
                frames.step(&mut app, focus(buttons[0].0));
                let tree = step(&mut frames, &mut app);
                assert_eq!(tree.focus, buttons[0].0);
                frames.step(&mut app, click(buttons[0].0));
                let tree = step(&mut frames, &mut app);
                inspect_scope(&mut app, &first, 1);
                let field = node(&tree, egui::Role::TextInput, i18n::t("Cell text"));
                assert_eq!(tree.focus, field);
                frames.step(&mut app, vec![egui::Event::Text("!".into())]);
                let tree = step(&mut frames, &mut app);
                let draft = match app.dialogs.get_mut::<dialogs::AppDialog>() {
                    Some(dialogs::AppDialog::TableCells { text, .. }) => text.clone(),
                    _ => panic!("scope closed while editing"),
                };
                assert!(draft.contains('!') && draft.contains('A'));
                frames.step(&mut app, click(node(&tree, egui::Role::Button, i18n::t("Apply"))));
                let tree = step(&mut frames, &mut app);
                let changed = original.replacen("A &", &format!("{draft} &"), 1);
                assert_eq!(app.session.active_document().unwrap().text, changed);
                let current = first.start..first.end + draft.len() - 1;
                inspect_scope(&mut app, &current, 1);
                let path = app.session.active_document().unwrap().path.clone();
                assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
                assert_eq!(app.session.revision(), revision + 1);
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
                app.autosave = true;
                app.autosave_revision = app.session.revision();
                app.autosave_deadline = Some(std::time::Instant::now() - Duration::from_secs(1));
                app.autosave_tick(&ctx);
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert!(app.session.status() == pho_typeset_engine::BuildStatus::Idle);
                frames.step(&mut app, click(node(&tree, egui::Role::Button, i18n::t("Undo table edit"))));
                step(&mut frames, &mut app);
                inspect_scope(&mut app, &first, 1);
                assert_eq!(app.session.active_document().unwrap().text, original);
                assert!(!app.session.active_document().unwrap().dirty && !app.recovery_autosave.contains(&path));
                assert!(app.table_undo.is_none());
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert_eq!(std::fs::read_to_string(main).unwrap(), original);
            }
        }
    }
    assert!(i18n::set_language("en"));
}

fn scoped_action(app: &mut PhoTypesetApp, text: &str) -> dialogs::AppDialogResult {
    let Some(dialogs::AppDialog::TableCells { stamp, scope, cells, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("no scoped modal");
    };
    let cell = &cells[0];
    dialogs::AppDialogResult::TableEdit {
        stamp: stamp.clone(),
        target: TableCellTarget {
            table: cell.table,
            row: cell.row,
            column: cell.column,
            start: cell.start,
            end: cell.end,
            original: cell.text.clone(),
        },
        operation: TableEditOperation::SetCell(text.to_owned()),
        scope: scope.clone(),
    }
}

#[test]
fn visual_table_stale_selection_activation_source_and_disk_refuse() {
    assert!(i18n::set_language("en"));
    let original = source();
    let (root, _private, mut app) = fixture(&original, "tex");
    let main = root.path().join("main.tex");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let tree = step(&mut frames, &mut app);
    let old = contextual_buttons(&tree)[0].0;
    let (_, editor_id) = app.editor_id.clone().unwrap();

    // A stale AccessKit ID cannot retarget after selection changes.
    let mut state = egui::text_edit::TextEditState::load(&ctx, editor_id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(1), egui::text::CCursor::new(2))));
    state.store(&ctx, editor_id);
    ctx.memory_mut(|memory| memory.request_focus(editor_id));
    let tree = step(&mut frames, &mut app);
    let changed_selection = contextual_buttons(&tree)[0].0;
    assert_ne!(changed_selection, old);
    frames.step(&mut app, click(old));
    assert!(app.dialogs.open_dialogs().is_empty());

    // Even switching A→B→A before a frame retires the activation identity.
    app.session.open_file(root.path().join("other.tex")).unwrap();
    app.session.open_file(&main).unwrap();
    let tree = step(&mut frames, &mut app);
    let changed_activation = contextual_buttons(&tree)[0].0;
    assert_ne!(changed_activation, changed_selection);
    frames.step(&mut app, click(changed_selection));
    assert!(app.dialogs.open_dialogs().is_empty());

    // Source change before rendering a stale click cannot act on the old range.
    let path = app.session.active_document().unwrap().path.clone();
    let updated = format!("new prefix\n{original}");
    app.session.apply_transaction(vec![pho_typeset_engine::BufferEdit { path, before: original.clone(), after: updated.clone() }]).unwrap();
    frames.step(&mut app, click(changed_activation));
    let tree = step(&mut frames, &mut app);
    assert!(app.dialogs.open_dialogs().is_empty());
    assert_eq!(app.session.active_document().unwrap().text, updated);

    let current = contextual_buttons(&tree)[0].0;
    frames.step(&mut app, click(current));
    step(&mut frames, &mut app);
    let bad = scoped_action(&mut app, "\\unknown{X}");
    let revision = app.session.revision();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(bad), None);
    assert!(app.toast.as_ref().unwrap().error);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, updated);

    // A pinned modal receipt refuses same-byte regular-file replacement.
    let stale = scoped_action(&mut app, "Safe");
    std::fs::rename(&main, root.path().join("old.keep")).unwrap();
    std::fs::write(&main, &original).unwrap();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(stale), None);
    assert!(app.toast.as_ref().unwrap().error);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, updated);
    assert_eq!(std::fs::read_to_string(main).unwrap(), original);
    assert!(app.table_undo.is_none());
}

#[test]
fn visual_table_buttons_exclude_code_typst_and_unsupported_folds() {
    assert!(i18n::set_language("en"));
    let text = format!(
        "{TABLE}\n\\begin{{tabular*}}{{1cm}}{{l}}\nUnsupported \\\\\n\\end{{tabular*}}\n\\begin{{tabular}}{{ll}}\nA \\\\\nB & C \\\\\n\\end{{tabular}}\n"
    );
    let (_root, _private, mut app) = fixture(&text, "tex");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let tree = step(&mut frames, &mut app);
    assert_eq!(contextual_buttons(&tree).len(), 1);
    app.editor_mode = EditorMode::Source;
    let tree = step(&mut frames, &mut app);
    assert!(contextual_buttons(&tree).is_empty());
    let (_root, _private, mut typst) = fixture(TABLE, "typ");
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let tree = step(&mut frames, &mut typst);
    assert!(contextual_buttons(&tree).is_empty());
}
