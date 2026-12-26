//! R2b actual synthetic application controls and selected-pin handoff.
use super::*;
use egui::accesskit::{Action, ActionRequest, NodeId, TreeId, TreeUpdate};
use pho_typeset_engine::{
    asset_boundary::{VisualAssetScope, visual_asset_scopes},
    table_boundary::{AssetEditStamp, AssetSelectionToken},
};

const FIRST: &str = "\\begin{figure}[htbp]\r\n  \\includegraphics[width=\\linewidth]{\\detokenize{figs/old.png}} % preserve\r\n  \\caption{Old}\r\n  \\label{fig:one}\r\n\\end{figure}\r\n";
const SECOND: &str = "\\begin{figure}[htbp]\r\n  \\caption{Old}\r\n  \\includegraphics[width=\\linewidth]{\\detokenize{figs/old.png}} % preserve\r\n  \\label{fig:two}\r\n\\end{figure}\r\n";
const CHOSEN: &str = "figs/new name.PNG";
const ANOTHER: &str = "figs/another.png";
const OLD: &str = "figs/old.png";

fn source() -> String {
    format!("Tiếng Việt\r\n{FIRST}{SECOND}After\r\n")
}

fn fixture(text: &str) -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp) {
    let root = tempfile::tempdir().unwrap_or_else(|e| panic!("project fixture: {e}"));
    let private = tempfile::tempdir().unwrap_or_else(|e| panic!("private fixture: {e}"));
    std::fs::create_dir(root.path().join("figs")).unwrap_or_else(|e| panic!("image folder: {e}"));
    std::fs::write(root.path().join("main.tex"), text).unwrap_or_else(|e| panic!("main fixture: {e}"));
    std::fs::write(root.path().join("other.tex"), text).unwrap_or_else(|e| panic!("other fixture: {e}"));
    for (path, color) in [(OLD, [12, 34, 56, 255]), (CHOSEN, [123, 234, 45, 255]), (ANOTHER, [13, 24, 35, 255])] {
        image::RgbaImage::from_pixel(4, 4, image::Rgba(color))
            .save_with_format(root.path().join(path), image::ImageFormat::Png)
            .unwrap_or_else(|e| panic!("synthetic image: {e}"));
    }
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(private.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), Some(PathBuf::from("main.tex")), false));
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
fn buttons(tree: &TreeUpdate, label: &'static str) -> Vec<(NodeId, egui::Rect)> {
    let mut found: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::Role::Button && n.label() == Some(i18n::t(label)))
        .map(|(id, n)| {
            assert!(!n.is_disabled());
            let b = n.bounds().unwrap_or_else(|| panic!("visible {label} button"));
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
fn inspect(app: &mut PhoTypesetApp, scope: &VisualAssetScope) -> (AssetEditStamp, Option<AssetSelectionToken>) {
    let Some(dialogs::AppDialog::VisualAsset { stamp, selected, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("asset modal missing");
    };
    assert_eq!(stamp.scope(), scope);
    (stamp.clone(), selected.clone())
}
fn splice(source: &str, scope: &VisualAssetScope, path: &str) -> String {
    format!("{}{}{}", &source[..scope.path_range.start], path, &source[scope.path_range.end..])
}
fn wait_picture(frames: &mut Frames, app: &mut PhoTypesetApp) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !app.visual_assets.exact_ready_for_test() || !app.visual_editor.exact_picture_block_for_test() {
        assert!(std::time::Instant::now() < deadline, "selected image did not reach actual Visual layout");
        step(frames, app);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn visual_asset_edit_real_pointer_accesskit_keyboard_matrix_manual_hold_and_undo() {
    let original = source();
    let scopes = visual_asset_scopes(&original);
    assert_eq!(scopes.len(), 2);
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        for dark in [false, true] {
            for size in [vec2(900.0, 700.0), vec2(1366.0, 900.0)] {
                let (root, _private, mut app) = fixture(&original);
                let main = root.path().join("main.tex");
                let ctx = host_context();
                ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
                let mut frames = Frames::sized(&ctx, size);
                let tree = step(&mut frames, &mut app);
                let image_buttons = buttons(&tree, "Change image");
                let captions = buttons(&tree, "Edit caption");
                assert_eq!((image_buttons.len(), captions.len()), (2, 2), "{language} dark={dark} size={size:?}");
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let all: Vec<_> = image_buttons.iter().chain(&captions).collect();
                for (i, (id, rect)) in all.iter().enumerate() {
                    assert!(screen.contains_rect(*rect) && rect.is_positive());
                    for (other, bounds) in &all[..i] {
                        assert_ne!(id, other);
                        assert!(!rect.intersects(*bounds));
                    }
                }
                let revision = app.session.revision();
                let pdf = app.pdf.interaction_generation();
                assert!(!app.visual_assets.has_graphic_request());
                pointer(&mut frames, &mut app, image_buttons[1].1.center());
                let tree = step(&mut frames, &mut app);
                assert!(inspect(&mut app, &scopes[1]).1.is_none());
                assert_eq!(tree.focus, node(&tree, egui::Role::TextInput, i18n::t("Filter indexed images")));
                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Cancel")), Action::Click));
                let tree = step(&mut frames, &mut app);
                assert!(app.dialogs.open_dialogs().is_empty());
                assert_eq!(app.session.revision(), revision);

                frames.step(&mut app, action(buttons(&tree, "Change image")[0].0, Action::Click));
                step(&mut frames, &mut app);
                assert!(inspect(&mut app, &scopes[0]).1.is_none());
                frames.step(&mut app, key(egui::Key::Escape, true));
                frames.step(&mut app, key(egui::Key::Escape, false));
                let tree = step(&mut frames, &mut app);
                assert!(app.dialogs.open_dialogs().is_empty());
                let second = buttons(&tree, "Change image")[1].0;
                frames.step(&mut app, action(second, Action::Focus));
                let tree = step(&mut frames, &mut app);
                assert_eq!(tree.focus, second);
                frames.step(&mut app, key(egui::Key::Enter, true));
                frames.step(&mut app, key(egui::Key::Enter, false));
                let tree = step(&mut frames, &mut app);
                assert!(inspect(&mut app, &scopes[1]).1.is_none());
                let old_row = node(&tree, egui::Role::ListItem, OLD);
                frames.step(&mut app, action(old_row, Action::Click));
                let tree = step(&mut frames, &mut app);
                let (view, selected) = inspect(&mut app, &scopes[1]);
                assert_eq!(selected.unwrap().path(), OLD);
                let apply = node(&tree, egui::Role::Button, i18n::t("Apply"));
                assert!(tree.nodes.iter().find(|(id, _)| *id == apply).unwrap().1.is_disabled());
                frames.step(&mut app, action(node(&tree, egui::Role::ListItem, CHOSEN), Action::Click));
                let tree = step(&mut frames, &mut app);
                let (new_view, selected) = inspect(&mut app, &scopes[1]);
                assert_ne!(view.view_identity(), new_view.view_identity());
                assert_eq!(selected.unwrap().path(), CHOSEN);
                assert_ne!(node(&tree, egui::Role::ListItem, OLD), old_row);
                // Stale accessibility event from the prior grant/view is inert.
                frames.step(&mut app, action(old_row, Action::Click));
                let tree = step(&mut frames, &mut app);
                assert_eq!(inspect(&mut app, &scopes[1]).1.unwrap().path(), CHOSEN);
                assert_eq!(app.session.active_document().unwrap().text, original);
                assert_eq!(app.session.revision(), revision);
                assert!(!app.visual_assets.has_graphic_request());

                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Apply")), Action::Click));
                let tree = step(&mut frames, &mut app);
                let expected = splice(&original, &scopes[1], CHOSEN);
                let changed = visual_asset_scopes(&expected);
                assert_eq!(changed[0], scopes[0]);
                assert_eq!(changed[1].path, CHOSEN);
                assert!(inspect(&mut app, &changed[1]).1.is_none());
                assert_eq!(app.session.active_document().unwrap().text, expected);
                assert_eq!(app.session.revision(), revision + 1);
                let path = app.session.active_document().unwrap().path.clone();
                assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
                app.autosave = true;
                app.build_on_save = true;
                app.autosave_revision = app.session.revision();
                app.autosave_deadline = Some(std::time::Instant::now() - Duration::from_secs(1));
                app.autosave_tick(&ctx);
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
                assert_eq!(std::fs::read_to_string(root.path().join("other.tex")).unwrap(), original);
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert_eq!(app.session.status(), pho_typeset_engine::BuildStatus::Idle);
                // Closing the host allows actual Visual renderer work; only
                // the selected second detokenize graphic is now authorized.
                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Cancel")), Action::Click));
                wait_picture(&mut frames, &mut app);
                let requests = app.visual_assets.exact_requests_for_test();
                assert_eq!(requests.len(), 1);
                assert_eq!(requests[0].scope, changed[1]);
                assert!(!app.visual_assets.legacy_graphic_for_test());
                let tree = step(&mut frames, &mut app);
                frames.step(&mut app, action(buttons(&tree, "Change image")[1].0, Action::Click));
                let tree = step(&mut frames, &mut app);
                frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Undo image change")), Action::Click));
                step(&mut frames, &mut app);
                assert!(inspect(&mut app, &scopes[1]).1.is_none());
                assert_eq!(app.session.active_document().unwrap().text, original);
                assert!(!app.session.active_document().unwrap().dirty && !app.recovery_autosave.contains(&path));
                assert!(app.asset_undo.is_none());
                assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
                assert_eq!(app.pdf.interaction_generation(), pdf);
                assert!(!app.visual_assets.has_graphic_request());
            }
        }
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn visual_asset_edit_selected_descriptor_replaced_before_first_frame_and_source_only_undo() {
    assert!(i18n::set_language("en"));
    let original = source();
    let (root, _private, mut app) = fixture(&original);
    let main = root.path().join("main.tex");
    let ctx = host_context();
    let mut frames = Frames::sized(&ctx, vec2(1366.0, 900.0));
    step(&mut frames, &mut app);
    let path = app.session.active_document().unwrap().path.clone();
    // An already-dirty buffer and prior exclusion must survive Undo exactly.
    let dirty_before = format!("% prior dirty\r\n{original}");
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: path.clone(), before: original.clone(), after: dirty_before.clone() }])
        .unwrap();
    let scopes = visual_asset_scopes(&dirty_before);
    app.recovery_autosave.insert(path.clone());
    app.open_visual_asset_scope(&scopes[1]);
    let (stamp, _) = inspect(&mut app, &scopes[1]);
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualAssetSelect(stamp, CHOSEN.into(), String::new())), None);
    let (stamp, token) = inspect(&mut app, &scopes[1]);
    let pdf = app.pdf.interaction_generation();
    app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualAssetApply(stamp, token.unwrap())), None);
    let expected = splice(&dirty_before, &scopes[1], CHOSEN);
    let changed = visual_asset_scopes(&expected);
    assert_eq!(app.session.active_document().unwrap().text, expected);
    let selected = app.visual_assets.selected_request().unwrap().clone();
    assert_eq!(selected.scope, changed[1]);
    // Same bytes, different inode, before a single frame could start worker.
    let file = root.path().join(CHOSEN);
    let bytes = std::fs::read(&file).unwrap();
    std::fs::rename(&file, root.path().join("figs/displaced.png")).unwrap();
    std::fs::write(&file, &bytes).unwrap();
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Cancel")), Action::Click));
    step(&mut frames, &mut app);
    assert_eq!(app.visual_assets.exact_requests_for_test(), vec![selected.clone()]);
    assert!(!app.visual_assets.exact_ready_for_test() && !app.visual_assets.legacy_graphic_for_test());
    assert!(app.visual_assets.errors().next().is_some());
    assert!(!app.visual_editor.exact_picture_block_for_test());
    app.editor_mode = EditorMode::Source;
    step(&mut frames, &mut app);
    app.editor_mode = EditorMode::Visual;
    step(&mut frames, &mut app);
    assert_eq!(app.visual_assets.exact_requests_for_test(), vec![selected]);
    assert!(!app.visual_assets.exact_ready_for_test());
    assert!(app.visual_assets.errors().next().is_some());
    std::fs::remove_file(&file).unwrap();
    // Source-only Undo cannot require the selected asset to remain available.
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(buttons(&tree, "Change image")[1].0, Action::Click));
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Undo image change")), Action::Click));
    step(&mut frames, &mut app);
    assert_eq!(app.session.active_document().unwrap().text, dirty_before);
    assert!(app.session.active_document().unwrap().dirty && app.recovery_autosave.contains(&path));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), original);
    assert_eq!(app.pdf.interaction_generation(), pdf);
    assert!(app.visual_assets.selected_request().is_none());
    assert!(!app.visual_assets.has_graphic_request());
}

#[test]
fn visual_asset_edit_standalone_anchor_context_filter_and_cancel() {
    assert!(i18n::set_language("en"));
    let original = "\\begin{document}\n\\includegraphics{\\detokenize{figs/old.png}}\n\\end{document}\n";
    let (root, _private, mut app) = fixture(original);
    let ctx = host_context();
    let mut frames = Frames::sized(&ctx, vec2(900.0, 700.0));
    let tree = step(&mut frames, &mut app);
    assert!(buttons(&tree, "Edit caption").is_empty());
    let image_buttons = buttons(&tree, "Change image");
    assert_eq!(image_buttons.len(), 1);
    assert!(!app.visual_assets.has_graphic_request());
    frames.step(&mut app, action(image_buttons[0].0, Action::Click));
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(node(&tree, egui::Role::ListItem, ANOTHER), Action::Click));
    step(&mut frames, &mut app);
    let scope = &visual_asset_scopes(original)[0];
    assert_eq!(inspect(&mut app, scope).1.unwrap().path(), ANOTHER);
    frames.step(&mut app, vec![egui::Event::Text("missing-name".into())]);
    step(&mut frames, &mut app);
    assert!(inspect(&mut app, scope).1.is_none());
    frames.step(&mut app, key(egui::Key::Escape, true));
    frames.step(&mut app, key(egui::Key::Escape, false));
    let tree = step(&mut frames, &mut app);
    assert_eq!(buttons(&tree, "Change image").len(), 1);
    assert_eq!(app.session.active_document().unwrap().text, original);
    assert!(!app.visual_assets.has_graphic_request());
    app.session.open_file(root.path().join("other.tex")).unwrap();
    let tree = step(&mut frames, &mut app);
    assert!(buttons(&tree, "Change image").is_empty());
    assert!(!app.visual_assets.has_graphic_request());
    app.session.open_file(root.path().join("main.tex")).unwrap();
    let tree = step(&mut frames, &mut app);
    assert_eq!(buttons(&tree, "Change image").len(), 1);
    app.editor_mode = EditorMode::Source;
    let tree = step(&mut frames, &mut app);
    assert!(buttons(&tree, "Change image").is_empty());
    assert!(!app.visual_assets.has_graphic_request());
}

#[test]
fn visual_asset_edit_selected_detokenize_picture_leaves_first_new_revision_frame() {
    assert!(i18n::set_language("en"));
    let original = "\\begin{document}\n\\includegraphics{\\detokenize{figs/old.png}}\n\\end{document}\n";
    let (root, _private, mut app) = fixture(original);
    let ctx = host_context();
    let mut frames = Frames::sized(&ctx, vec2(900.0, 700.0));
    let scope = &visual_asset_scopes(original)[0];
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(buttons(&tree, "Change image")[0].0, Action::Click));
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(node(&tree, egui::Role::ListItem, CHOSEN), Action::Click));
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Apply")), Action::Click));
    let tree = step(&mut frames, &mut app);
    frames.step(&mut app, action(node(&tree, egui::Role::Button, i18n::t("Cancel")), Action::Click));
    wait_picture(&mut frames, &mut app);
    assert!(app.visual_editor.exact_picture_block_for_test());
    assert!(app.visual_assets.selected_request().is_some());
    let text = splice(original, scope, CHOSEN);
    let revision = app.session.revision();
    assert_eq!(app.session.active_document().unwrap().text, text);
    // Identical bytes, genuinely new Session revision. Suppress the normal
    // periodic check via a recent-poll marker so only first-frame cache
    // retirement (not a later asynchronous check) can satisfy this proof.
    app.visual_assets.mark_exact_poll_recent_for_test();
    app.session.mark_dirty(app.session.active_index().unwrap());
    assert_ne!(app.session.revision(), revision);
    frames.step(&mut app, vec![]);
    assert_eq!(app.session.active_document().unwrap().text, text);
    assert!(!app.visual_editor.exact_picture_block_for_test());
    assert!(!app.visual_assets.exact_ready_for_test());
    assert!(app.visual_assets.selected_request().is_none());
    assert!(!app.visual_assets.has_graphic_request());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), original);
}
