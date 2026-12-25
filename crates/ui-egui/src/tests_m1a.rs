//! Actual M1a route regressions, through the workspace UI and its retained AT tree.
use super::*;
use egui::accesskit::{Action, ActionRequest, NodeId, TreeId};
use egui_kittest::Harness;
use std::collections::BTreeMap;

type RouteHarness = Harness<'static, PhoTypesetApp>;

#[derive(Clone, Copy)]
struct RouteNode {
    id: NodeId,
    tree: TreeId,
    rect: egui::Rect,
    disabled: bool,
    focused: bool,
}

fn harness(mut app: PhoTypesetApp) -> RouteHarness {
    app.autosave = false;
    app.build_on_save = false;
    app.pane_layout = PaneLayout::EditorOnly;
    // Do not let the independent periodic reload consume the deliberately
    // stale clean buffer before the explicit route can be tested.
    app.external_check_due = Some(Instant::now() + Duration::from_secs(60));
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = Harness::builder()
        .with_context(host_context())
        .with_size(vec2(1200.0, 850.0))
        .build_ui_state(move |ui, app: &mut PhoTypesetApp| app.ui(ui, &mut frame), app);
    settle(&mut harness);
    harness
}

fn settle(h: &mut RouteHarness) {
    for _ in 0..3 {
        crate::fonts::pho_input(&h.ctx);
        h.step();
    }
}

fn event(h: &mut RouteHarness, event: egui::Event) {
    h.input_mut().events.push(event);
    settle(h);
}

fn find(h: &RouteHarness, roles: &[egui::Role], label: &str) -> Option<RouteNode> {
    let scale = h.ctx.pixels_per_point();
    let mut nodes = vec![h.kittest_state().root()];
    while let Some(node) = nodes.pop() {
        nodes.extend(node.children().collect::<Vec<_>>().into_iter().rev());
        if roles.contains(&node.role())
            && node.label().as_deref() == Some(label)
            && let Some(rect) = node.bounding_box()
        {
            return Some(RouteNode {
                id: node.locate().0,
                tree: node.locate().1,
                rect: egui::Rect::from_min_max(
                    pos2(rect.x0 as f32 / scale, rect.y0 as f32 / scale),
                    pos2(rect.x1 as f32 / scale, rect.y1 as f32 / scale),
                ),
                disabled: node.is_disabled(),
                focused: node.is_focused(),
            });
        }
    }
    None
}

fn named(h: &RouteHarness, role: egui::Role, label: &str) -> RouteNode {
    find(h, &[role], label).unwrap_or_else(|| panic!("missing {role:?} {label:?}"))
}

// Match the retained AT identity to the actual focusable egui widget from
// the last completed pass. Its interaction rect is already intersected
// with the ScrollArea clip; merely being inside the window is not enough.
fn row_bounds_and_hit(h: &RouteHarness, node: RouteNode) -> (egui::Rect, egui::Rect) {
    let id = h
        .ctx
        .memory(|memory| memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == node.id).map(|candidate| candidate.id))
        .expect("menu row is a real focus candidate");
    let widget = h.ctx.widget_rect_last_pass(id).expect("menu row was drawn in the last pass");
    assert!(widget.enabled && widget.sense.interactive());
    (widget.rect, widget.interact_rect)
}

fn assert_row_in_menu_viewport(h: &RouteHarness, node: RouteNode) {
    let (bounds, hit) = row_bounds_and_hit(h, node);
    assert!(
        hit.is_positive() && hit.top() <= bounds.top() + 0.5 && hit.bottom() >= bounds.bottom() - 0.5 && hit.contains(bounds.center()),
        "menu row is clipped by its actual viewport: {bounds:?}, hit {hit:?}"
    );
}

fn action(h: &mut RouteHarness, node: RouteNode, action: Action) {
    event(h, egui::Event::AccessKitActionRequest(ActionRequest { action, target_node: node.id, target_tree: node.tree, data: None }));
}

fn click(h: &mut RouteHarness, role: egui::Role, label: &str) {
    let node = named(h, role, label);
    assert!(!node.disabled, "disabled {label:?}");
    action(h, node, Action::Click);
}

fn key(h: &mut RouteHarness, key: egui::Key) {
    for pressed in [true, false] {
        event(h, egui::Event::Key { key, pressed, physical_key: None, repeat: false, modifiers: egui::Modifiers::NONE });
    }
}

fn mouse(h: &mut RouteHarness, node: RouteNode, button: egui::PointerButton) {
    let pos = node.rect.center();
    assert!(h.ctx.content_rect().contains_rect(node.rect) && node.rect.is_positive());
    event(h, egui::Event::PointerMoved(pos));
    for pressed in [true, false] {
        event(h, egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
    }
}

fn open_menu(h: &mut RouteHarness, label: &str) {
    let node = find(h, &[egui::Role::Button, egui::Role::MenuItem], label).expect("named menu");
    assert!(!node.disabled);
    mouse(h, node, egui::PointerButton::Primary);
    assert!(egui::Popup::is_any_open(&h.ctx));
}

fn open_file_menu(h: &mut RouteHarness) {
    open_menu(h, i18n::t("File"));
}

fn open_file_disk_group(h: &mut RouteHarness) {
    let group = named(h, egui::Role::MenuItem, i18n::t("File on disk"));
    action(h, group, Action::Focus);
    assert_row_in_menu_viewport(h, named(h, egui::Role::MenuItem, i18n::t("File on disk")));
    click(h, egui::Role::MenuItem, i18n::t("File on disk"));
    assert!(egui::Popup::is_any_open(&h.ctx));
}

fn row_context(h: &mut RouteHarness, label: &str) {
    let node = named(h, egui::Role::TreeItem, label);
    mouse(h, node, egui::PointerButton::Secondary);
    assert!(egui::Popup::is_any_open(&h.ctx));
}

fn active_menu(h: &mut RouteHarness, file: &str) {
    click(h, egui::Role::Button, &i18n::tf("Actions for {file}", &[("file", file)]));
    assert!(egui::Popup::is_any_open(&h.ctx));
}

fn disabled_pick(h: &mut RouteHarness, label: &str) {
    let disabled = named(h, egui::Role::MenuItem, label);
    assert!(disabled.disabled, "{label}");
    action(h, disabled, Action::Click);
}

fn escape_menu(h: &mut RouteHarness) {
    for _ in 0..2 {
        if egui::Popup::is_any_open(&h.ctx) {
            key(h, egui::Key::Escape);
        }
    }
    assert!(!egui::Popup::is_any_open(&h.ctx));
}

fn file_action_path(h: &mut RouteHarness, expected: &str) {
    let Some(dialogs::AppDialog::FileAction { state }) = h.state_mut().dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("expected actual New file dialog");
    };
    assert!(state.action == FileAction::New);
    assert_eq!(state.path, expected);
    assert!(state.target.is_none());
    click(h, egui::Role::Button, i18n::t("Cancel"));
    assert!(h.state().file_action.is_none() && h.state().dialogs.open_dialogs().is_empty());
}

fn comparison(h: &mut RouteHarness, ours_expected: &str, disk_expected: &str, dirty_expected: bool) {
    let Some(dialogs::AppDialog::FileComparison { ours, theirs, dirty }) = h.state_mut().dialogs.get_mut::<dialogs::AppDialog>() else {
        panic!("expected actual disk comparison");
    };
    assert_eq!(ours, ours_expected);
    assert_eq!(theirs, disk_expected);
    assert_eq!(*dirty, dirty_expected);
}

fn bytes_in(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            let path = entry.path();
            if kind.is_dir() {
                collect(root, &path, files);
            } else {
                assert!(kind.is_file());
                files.insert(path.strip_prefix(root).unwrap().to_owned(), std::fs::read(path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    collect(dir, dir, &mut files);
    files
}

fn fixture(ext: &str) -> (tempfile::TempDir, PathBuf, PathBuf, PhoTypesetApp) {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("project");
    let registry = tmp.path().join("registry");
    std::fs::create_dir_all(project.join("sections")).unwrap();
    std::fs::create_dir(&registry).unwrap();
    let main = format!("main.{ext}");
    std::fs::write(project.join(&main), "original main").unwrap();
    std::fs::write(project.join(format!("sections/method.{ext}")), "original method").unwrap();
    std::fs::write(project.join("pho-typeset.toml"), format!(r#"main = "{main}""#)).unwrap();
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(tmp.path().join("recovery"));
    app.store = Some(pho_typeset_project::ProjectStore::open(&registry).unwrap());
    assert!(app.open_project(project.clone(), None, false));
    assert!(!app.build_trusted);
    (tmp, project, registry, app)
}

#[test]
fn m1a_new_file_root_folder_and_legacy_header_are_explicit_and_cancelable() {
    assert!(i18n::set_language("en"));
    // No project: neither a new root file nor active-file disk actions run.
    let mut empty = harness(PhoTypesetApp::empty());
    open_file_menu(&mut empty);
    disabled_pick(&mut empty, i18n::t("New file in project root…"));
    assert!(empty.state().file_action.is_none());
    assert!(empty.state().session.project().is_none());
    open_file_disk_group(&mut empty);
    assert!(named(&empty, egui::Role::MenuItem, i18n::t("Compare file with disk")).disabled);
    assert!(named(&empty, egui::Role::MenuItem, i18n::t("Reload clean file from disk")).disabled);
    escape_menu(&mut empty);

    for (language, ext) in [("en", "tex"), ("vi", "typ")] {
        assert!(i18n::set_language(language));
        let (_tmp, project, registry, app) = fixture(ext);
        let disk = bytes_in(&project);
        let metadata = bytes_in(&registry);
        let mut h = harness(app);
        let revision = h.state().session.revision();
        let main = h.state().session.active_document().unwrap().path.clone();

        // Opening the context on a folder does not select/open a file. Its
        // existing New file action uses the clicked folder, not the active tab.
        row_context(&mut h, "sections");
        click(&mut h, egui::Role::MenuItem, i18n::t("New file…"));
        file_action_path(&mut h, &format!("sections/new.{ext}"));
        assert_eq!(h.state().session.active_document().unwrap().path, main);

        // The new root alias never infers a target from the last context menu.
        // Exercise the alias with a real keyboard-focused menu row at compact
        // VI scale too; the existing form is not submitted by that Enter.
        if language == "vi" {
            h.set_size(vec2(900.0, 600.0));
            h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(1.25);
            settle(&mut h);
            assert_eq!(h.ctx.pixels_per_point(), 1.25);
        }
        open_file_menu(&mut h);
        let root = named(&h, egui::Role::MenuItem, i18n::t("New file in project root…"));
        assert!(!root.disabled && h.ctx.content_rect().contains_rect(root.rect));
        assert_row_in_menu_viewport(&h, root);
        action(&mut h, root, Action::Focus);
        let root = named(&h, egui::Role::MenuItem, i18n::t("New file in project root…"));
        assert!(root.focused);
        assert_row_in_menu_viewport(&h, root);
        key(&mut h, egui::Key::Enter);
        file_action_path(&mut h, &format!("new.{ext}"));

        click(&mut h, egui::Role::Button, i18n::t("New file"));
        file_action_path(&mut h, &format!("new.{ext}"));
        assert_eq!(h.state().session.revision(), revision);
        assert_eq!(h.state().session.active_document().unwrap().path, main);
        assert_eq!(bytes_in(&project), disk);
        assert_eq!(bytes_in(&registry), metadata);

        // An open project with no active source still allows the root form.
        assert!(h.state_mut().session.close_document(0));
        h.state_mut().activate_document();
        settle(&mut h);
        open_file_menu(&mut h);
        click(&mut h, egui::Role::MenuItem, i18n::t("New file in project root…"));
        file_action_path(&mut h, &format!("new.{ext}"));
        assert!(h.state().session.active_document().is_none());
        assert_eq!(bytes_in(&project), disk);
        assert_eq!(bytes_in(&registry), metadata);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn m1a_active_disk_aliases_share_existing_compare_and_clean_reload_guards() {
    assert!(i18n::set_language("en"));
    let (_tmp, project, registry, app) = fixture("tex");
    let metadata = bytes_in(&registry);
    let mut h = harness(app);
    let main = h.state().session.active_document().unwrap().path.clone();
    let method = project.join("sections/method.tex");
    std::fs::write(&main, "external main").unwrap();
    let disk = bytes_in(&project);
    let revision = h.state().session.revision();
    active_menu(&mut h, "main.tex");
    click(&mut h, egui::Role::MenuItem, i18n::t("Compare active file with disk"));
    comparison(&mut h, "original main", "external main", false);
    key(&mut h, egui::Key::Escape);
    assert!(h.state().dialogs.open_dialogs().is_empty());
    open_file_menu(&mut h);
    open_file_disk_group(&mut h);
    click(&mut h, egui::Role::MenuItem, i18n::t("Compare file with disk"));
    comparison(&mut h, "original main", "external main", false);
    key(&mut h, egui::Key::Escape);
    assert_eq!(h.state().session.revision(), revision);
    assert_eq!(bytes_in(&project), disk);

    // The inactive row cannot run the active-file command or switch documents.
    row_context(&mut h, "method.tex");
    disabled_pick(&mut h, i18n::t("Compare active file with disk"));
    disabled_pick(&mut h, i18n::t("Reload clean active file"));
    escape_menu(&mut h);
    assert!(h.state().dialogs.open_dialogs().is_empty());
    assert_eq!(h.state().session.active_document().unwrap().path, main);

    // Explicit clean reload through the actual active row changes only its
    // buffer; no source write and no registry change.
    active_menu(&mut h, "main.tex");
    click(&mut h, egui::Role::MenuItem, i18n::t("Reload clean active file"));
    assert_eq!(h.state().session.active_document().unwrap().text, "external main");
    assert!(!h.state().session.active_document().unwrap().dirty);
    assert_eq!(bytes_in(&project), disk);
    assert_eq!(bytes_in(&registry), metadata);

    // Dirty buffer + newly changed disk: reload remains disabled in both
    // places; comparison still exposes the existing explicit conflict flow.
    h.state_mut().session.execute("file.insert", &serde_json::json!({"offset":0,"text":"mine "})).unwrap();
    std::fs::write(&main, "new disk").unwrap();
    let revision = h.state().session.revision();
    active_menu(&mut h, "main.tex");
    disabled_pick(&mut h, i18n::t("Reload clean active file"));
    escape_menu(&mut h);
    open_file_menu(&mut h);
    open_file_disk_group(&mut h);
    disabled_pick(&mut h, i18n::t("Reload clean file from disk"));
    escape_menu(&mut h);
    assert_eq!(h.state().session.revision(), revision);
    active_menu(&mut h, "main.tex");
    click(&mut h, egui::Role::MenuItem, i18n::t("Compare active file with disk"));
    comparison(&mut h, "mine external main", "new disk", true);
    std::fs::write(&main, "newer disk").unwrap();
    let disk = bytes_in(&project);
    click(&mut h, egui::Role::Button, i18n::t("Use disk version"));
    assert!(h.state().toast.as_ref().is_some_and(|toast| toast.error));
    assert_eq!(h.state().session.active_document().unwrap().text, "mine external main");
    assert!(h.state().session.active_document().unwrap().dirty);
    assert_eq!(h.state().session.revision(), revision);
    assert_eq!(bytes_in(&project), disk);
    assert_eq!(bytes_in(&registry), metadata);

    // A queued stale tree action with another active document is inert.
    h.state_mut().open_file(method.clone());
    let revision = h.state().session.revision();
    let ctx = h.ctx.clone();
    h.state_mut().apply_tree_action(&ctx, TreeAction::CompareActive(main.clone()));
    h.state_mut().apply_tree_action(&ctx, TreeAction::ReloadActive(main));
    assert!(h.state().dialogs.open_dialogs().is_empty());
    assert_eq!(h.state().session.active_document().unwrap().path, method.canonicalize().unwrap());
    assert_eq!(h.state().session.active_document().unwrap().text, "original method");
    assert_eq!(h.state().session.revision(), revision);
    assert_eq!(bytes_in(&project), disk);
}

#[test]
fn m1a_recovery_alias_is_session_scoped_even_with_no_active_tab() {
    assert!(i18n::set_language("en"));
    let (tmp, project, registry, mut app) = fixture("tex");
    app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"draft "})).unwrap();
    app.session.checkpoint_recovery().unwrap();
    drop(app);
    let recovery = tmp.path().join("recovery");
    let mut reopened = PhoTypesetApp::empty();
    reopened.session = Session::with_recovery(recovery.clone());
    reopened.store = Some(pho_typeset_project::ProjectStore::open(&registry).unwrap());
    assert!(reopened.open_project(project.clone(), None, false));
    assert_eq!(reopened.session.pending_recovery_count(), 1);
    let disk = bytes_in(&project);
    let metadata = bytes_in(&registry);
    let pending_bytes = bytes_in(&recovery);
    let mut h = harness(reopened);

    // A pending draft is not a dirty buffer, so reload must still be disabled.
    assert!(!h.state().session.active_document().unwrap().dirty);
    active_menu(&mut h, "main.tex");
    disabled_pick(&mut h, i18n::t("Reload clean active file"));
    escape_menu(&mut h);
    open_file_menu(&mut h);
    open_file_disk_group(&mut h);
    assert!(named(&h, egui::Role::MenuItem, i18n::t("Reload clean file from disk")).disabled);
    key(&mut h, egui::Key::Escape);
    assert!(egui::Popup::is_any_open(&h.ctx));
    click(&mut h, egui::Role::MenuItem, i18n::t("Restore unsaved changes…"));
    assert!(matches!(h.state().pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::RecoverDrafts)));
    click(&mut h, egui::Role::Button, i18n::t("Later"));
    assert!(h.state().pending.is_none());
    assert_eq!(bytes_in(&recovery), pending_bytes);
    assert_eq!(h.state().session.pending_recovery_count(), 1);

    // Close the last clean tab without discarding the pending draft; restore
    // stays available outside File, independent of active document.
    let ctx = h.ctx.clone();
    h.state_mut().request_release(&ctx, Release::CloseTab(0));
    settle(&mut h);
    assert!(h.state().session.active_document().is_none());
    assert_eq!(h.state().session.pending_recovery_count(), 1);
    open_file_menu(&mut h);
    open_file_disk_group(&mut h);
    assert!(named(&h, egui::Role::MenuItem, i18n::t("Compare file with disk")).disabled);
    assert!(named(&h, egui::Role::MenuItem, i18n::t("Reload clean file from disk")).disabled);
    escape_menu(&mut h);
    let pending_bytes = bytes_in(&recovery);
    let restore = named(&h, egui::Role::Button, i18n::t("Restore unsaved changes…"));
    assert!(!restore.disabled);
    action(&mut h, restore, Action::Focus);
    assert!(named(&h, egui::Role::Button, i18n::t("Restore unsaved changes…")).focused);
    key(&mut h, egui::Key::Enter);
    assert!(matches!(h.state().pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::RecoverDrafts)));
    click(&mut h, egui::Role::Button, i18n::t("Later"));
    assert!(h.state().session.active_document().is_none() && h.state().pending.is_none());
    assert_eq!(h.state().session.pending_recovery_count(), 1);
    assert_eq!(bytes_in(&recovery), pending_bytes);
    assert_eq!(bytes_in(&project), disk);
    assert_eq!(bytes_in(&registry), metadata);

    // Explicit restore in PDF-only uses the same confirmation; it restores
    // dirty buffer/recovery exclusion but never saves or trusts the source.
    h.state_mut().pane_layout = PaneLayout::PdfOnly;
    settle(&mut h);
    click(&mut h, egui::Role::Button, i18n::t("Restore unsaved changes…"));
    assert!(matches!(h.state().pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::RecoverDrafts)));
    click(&mut h, egui::Role::Button, i18n::t("Restore drafts"));
    let doc = h.state().session.active_document().unwrap();
    assert_eq!(doc.text, "draft original main");
    assert!(doc.dirty && h.state().recovery_autosave.contains(&doc.path));
    assert!(!h.state().build_trusted);
    assert_eq!(h.state().session.pending_recovery_count(), 0);
    assert!(find(&h, &[egui::Role::Button], i18n::t("Restore unsaved changes…")).is_none());
    assert_eq!(bytes_in(&project), disk);
    assert_eq!(bytes_in(&registry), metadata);
}

#[test]
fn m1a_compact_file_and_row_menu_tails_remain_pointer_and_keyboard_reachable() {
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        let (_tmp, project, registry, app) = fixture("tex");
        let disk = bytes_in(&project);
        let metadata = bytes_in(&registry);
        let mut h = harness(app);
        // The compact regrouped root can now fit at 900×600. Exercise a
        // deliberately shorter synthetic viewport so the real scroll/tail
        // regression is still meaningful, not merely a visible Quit click.
        h.set_size(vec2(900.0, 480.0));
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(1.25);
        h.state_mut().session.execute("file.insert", &serde_json::json!({"offset":0,"text":"unsaved "})).unwrap();
        settle(&mut h);
        assert_eq!(h.ctx.pixels_per_point(), 1.25);
        let revision = h.state().session.revision();
        let text = h.state().session.active_document().unwrap().text.clone();

        open_file_menu(&mut h);
        let first = named(&h, egui::Role::MenuItem, i18n::t("New file in project root…"));
        assert!(h.ctx.content_rect().contains_rect(first.rect));
        assert_row_in_menu_viewport(&h, first);
        let before_node = named(&h, egui::Role::MenuItem, i18n::t("Quit"));
        let before = before_node.rect;
        let (bounds, hit) = row_bounds_and_hit(&h, before_node);
        assert!(!hit.is_positive() || hit.height() < bounds.height(), "test must start with the last row clipped");
        // The menu exceeds this viewport. Wheel inside the popup until its
        // actual last row has moved up, then use a real pointer activation.
        event(&mut h, egui::Event::PointerMoved(first.rect.center()));
        for _ in 0..8 {
            event(&mut h, wheel(vec2(0.0, -200.0)));
        }
        let quit = named(&h, egui::Role::MenuItem, i18n::t("Quit"));
        assert!(quit.rect.top() < before.top() && h.ctx.content_rect().contains_rect(quit.rect));
        assert_row_in_menu_viewport(&h, quit);
        mouse(&mut h, quit, egui::PointerButton::Primary);
        assert!(matches!(h.state().pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::Release(Release::Quit))));
        click(&mut h, egui::Role::Button, i18n::t("Cancel"));
        assert!(h.state().pending.is_none() && !h.state().quit_approved);

        // Use the existing menu keyboard wrap from its first enabled entry
        // to Quit, with no wheel input. Focus the (possibly still scrolled
        // out) first row by AT, then the actual arrow navigation moves focus
        // and must bring the target back into the visible popup.
        open_file_menu(&mut h);
        let first = named(&h, egui::Role::MenuItem, i18n::t("New file in project root…"));
        action(&mut h, first, Action::Focus);
        let first = named(&h, egui::Role::MenuItem, i18n::t("New file in project root…"));
        assert!(first.focused && h.ctx.content_rect().contains_rect(first.rect));
        assert_row_in_menu_viewport(&h, first);
        key(&mut h, egui::Key::ArrowUp);
        let quit = named(&h, egui::Role::MenuItem, i18n::t("Quit"));
        assert!(quit.focused && h.ctx.content_rect().contains_rect(quit.rect));
        assert_row_in_menu_viewport(&h, quit);
        key(&mut h, egui::Key::Enter);
        assert!(matches!(h.state().pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::Release(Release::Quit))));
        click(&mut h, egui::Role::Button, i18n::t("Cancel"));

        h.set_size(vec2(900.0, 600.0));
        settle(&mut h);
        // The added disk rows also must not hide the old New/Import tail
        // in a file context. Focus the last Import row without opening the
        // native picker, navigate to New file, and open/cancel its real form.
        active_menu(&mut h, "main.tex");
        let import = named(&h, egui::Role::MenuItem, i18n::t("Import file…"));
        assert!(!import.disabled && h.ctx.content_rect().contains_rect(import.rect));
        assert_row_in_menu_viewport(&h, import);
        action(&mut h, import, Action::Focus);
        key(&mut h, egui::Key::ArrowUp);
        let create = named(&h, egui::Role::MenuItem, i18n::t("New file…"));
        assert!(create.focused && h.ctx.content_rect().contains_rect(create.rect));
        assert_row_in_menu_viewport(&h, create);
        key(&mut h, egui::Key::Enter);
        file_action_path(&mut h, "new.tex");

        // The right-click context on a different row preserves its own
        // folder target, and the same old tail is reachable by pointer.
        row_context(&mut h, "method.tex");
        let import = named(&h, egui::Role::MenuItem, i18n::t("Import file…"));
        assert!(h.ctx.content_rect().contains_rect(import.rect));
        assert_row_in_menu_viewport(&h, import);
        let create = named(&h, egui::Role::MenuItem, i18n::t("New file…"));
        assert_row_in_menu_viewport(&h, create);
        mouse(&mut h, create, egui::PointerButton::Primary);
        file_action_path(&mut h, "sections/new.tex");

        assert!(h.state().pending.is_none() && !h.state().quit_approved);
        assert_eq!(h.state().session.revision(), revision);
        assert_eq!(h.state().session.active_document().unwrap().text, text);
        assert!(h.state().session.active_document().unwrap().dirty);
        assert_eq!(bytes_in(&project), disk);
        assert_eq!(bytes_in(&registry), metadata);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn m1a2_dashboard_quit_uses_existing_dirty_release_and_cancel() {
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        let (_tmp, project, registry, mut app) = fixture("tex");
        app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"unsaved "})).unwrap();
        app.screen = Screen::Dashboard;
        let mut h = harness(app);
        h.set_size(vec2(900.0, 600.0));
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(1.25);
        settle(&mut h);
        assert_eq!(h.ctx.pixels_per_point(), 1.25);
        let source = bytes_in(&project);
        // Snapshot after the existing initial Dashboard refresh, not before it.
        let records = bytes_in(&registry);
        let revision = h.state().session.revision();
        let active = h.state().session.active_document().unwrap().path.clone();
        let text = h.state().session.active_document().unwrap().text.clone();

        open_file_menu(&mut h);
        let quit = named(&h, egui::Role::MenuItem, i18n::t("Quit"));
        assert!(!quit.disabled && h.ctx.content_rect().contains_rect(quit.rect));
        assert_row_in_menu_viewport(&h, quit);
        if language == "en" {
            mouse(&mut h, quit, egui::PointerButton::Primary);
        } else {
            action(&mut h, quit, Action::Focus);
            let focused = named(&h, egui::Role::MenuItem, i18n::t("Quit"));
            assert!(focused.focused);
            assert_row_in_menu_viewport(&h, focused);
            key(&mut h, egui::Key::Enter);
        }
        let pending = h.state().pending.as_ref().expect("dirty Quit must confirm");
        assert!(matches!(&pending.confirmation, Confirmation::Release(Release::Quit)));
        let previous_focus = pending.previous_focus;
        assert!(!h.state().quit_approved);
        // A stale AT activation from the now closed menu cannot bypass the
        // live lifecycle guard, replace the decision or approve quit.
        action(&mut h, quit, Action::Click);
        let pending = h.state().pending.as_ref().expect("existing decision remains");
        assert!(matches!(&pending.confirmation, Confirmation::Release(Release::Quit)));
        assert_eq!(pending.previous_focus, previous_focus);
        assert!(!h.state().quit_approved);

        let cancel = named(&h, egui::Role::Button, i18n::t("Cancel"));
        assert!(!cancel.disabled && h.ctx.content_rect().contains_rect(cancel.rect));
        if language == "en" {
            action(&mut h, cancel, Action::Click);
        } else {
            key(&mut h, egui::Key::Escape);
        }
        assert!(h.state().screen == Screen::Dashboard);
        assert!(h.state().pending.is_none() && !h.state().quit_approved);
        assert_eq!(h.state().session.active_document().unwrap().path, active);
        assert_eq!(h.state().session.active_document().unwrap().text, text);
        assert!(h.state().session.active_document().unwrap().dirty);
        assert!(!h.state().build_trusted);
        assert_eq!(h.state().session.revision(), revision);
        assert_eq!(bytes_in(&project), source);
        assert_eq!(bytes_in(&registry), records);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn m1a2_dashboard_reference_library_opens_only_without_retained_project() {
    use pho_typeset_engine::local_bib::LocalBibKind;
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        let tmp = tempfile::tempdir().unwrap();
        let registry = tmp.path().join("registry");
        let state = tmp.path().join("reference-state");
        let bib = tmp.path().join("standalone.bib");
        std::fs::create_dir_all(&registry).unwrap();
        std::fs::create_dir_all(&state).unwrap();
        let raw = "@misc{fresh, title = {Nghiên cứu PHO}}";
        std::fs::write(&bib, raw).unwrap();
        // A previous explicit picker selection in a synthetic machine state.
        // The fresh Dashboard alias must show the remembered location without
        // automatically opening/sampling that bibliography again.
        let mut prior = crate::local_references::LocalReferences::default();
        prior.state_dir = Some(state.clone());
        prior.choose(LocalBibKind::File, bib.clone());
        drop(prior);
        let preferences = bytes_in(&state);
        let mut app = PhoTypesetApp::empty();
        app.screen = Screen::Dashboard;
        app.session = Session::with_recovery(tmp.path().join("recovery"));
        app.store = Some(pho_typeset_project::ProjectStore::open(&registry).unwrap());
        app.local_references.state_dir = Some(state.clone());
        let mut h = harness(app);
        h.set_size(vec2(900.0, 600.0));
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(1.25);
        settle(&mut h);
        assert_eq!(h.ctx.pixels_per_point(), 1.25);
        let records = bytes_in(&registry);
        let revision = h.state().session.revision();
        assert!(h.state().session.project().is_none() && h.state().session.active_document().is_none());

        open_menu(&mut h, i18n::t("Edit"));
        let library = named(&h, egui::Role::MenuItem, i18n::t("Local reference library…"));
        assert!(!library.disabled && h.ctx.content_rect().contains_rect(library.rect));
        assert_row_in_menu_viewport(&h, library);
        if language == "en" {
            action(&mut h, library, Action::Click);
        } else {
            action(&mut h, library, Action::Focus);
            let focused = named(&h, egui::Role::MenuItem, i18n::t("Local reference library…"));
            assert!(focused.focused);
            assert_row_in_menu_viewport(&h, focused);
            key(&mut h, egui::Key::Enter);
        }
        assert!(h.state().host_has_dialog(dialogs::LOCAL_REFERENCES));
        assert!(h.state().screen == Screen::Dashboard);
        let entry = i18n::tf("Preview entry {key}", &[("key", "fresh")]);
        assert!(find(&h, &[egui::Role::Button], &entry).is_none(), "opening the alias must not sample the remembered file");
        click(&mut h, egui::Role::Button, i18n::t("Open remembered location"));
        click(&mut h, egui::Role::Button, &entry);
        let destination = named(&h, egui::Role::Button, i18n::t("Choose project bibliography…"));
        assert!(destination.disabled && h.ctx.content_rect().contains_rect(destination.rect));
        action(&mut h, destination, Action::Click);
        // The actual sampled entry has no usable project destination.
        assert!(h.state().host_has_dialog(dialogs::LOCAL_REFERENCES));
        assert!(named(&h, egui::Role::Button, i18n::t("Choose project bibliography…")).disabled);
        assert!(find(&h, &[egui::Role::Button], i18n::t("Undo reference insertion")).is_none());
        if language == "en" {
            click(&mut h, egui::Role::Button, i18n::t("Close"));
        } else {
            key(&mut h, egui::Key::Escape);
        }
        assert!(!h.state().host_has_dialog(dialogs::LOCAL_REFERENCES));
        assert!(h.state().screen == Screen::Dashboard);
        assert!(h.state().session.project().is_none() && h.state().session.active_document().is_none());
        assert_eq!(h.state().session.revision(), revision);
        assert_eq!(bytes_in(&registry), records);
        assert_eq!(bytes_in(&state), preferences);
        assert_eq!(std::fs::read_to_string(&bib).unwrap(), raw);

        // Fixture setup: a retained project with no active document and a
        // stale unavailable registry record. The no-Resume predicate must
        // not be confused with a genuinely project-free session.
        let project = tmp.path().join("project");
        std::fs::create_dir(&project).unwrap();
        std::fs::write(project.join("main.tex"), "saved source").unwrap();
        std::fs::write(project.join("refs.bib"), "@misc{existing, title = {Original}}").unwrap();
        assert!(h.state_mut().open_project(project.clone(), None, false));
        assert!(h.state_mut().session.close_document(0));
        h.state_mut().activate_document();
        h.state_mut().screen = Screen::Dashboard;
        let id = h.state().store.as_ref().unwrap().list()[0].id.clone();
        {
            let store = h.state_mut().store.as_mut().unwrap();
            store.set_trashed(&id, true).unwrap();
            store.save().unwrap();
        }
        settle(&mut h);
        let records = bytes_in(&registry);
        let source = bytes_in(&project);
        let revision = h.state().session.revision();
        assert!(h.state().session.project().is_some() && h.state().session.active_document().is_none());
        assert!(find(&h, &[egui::Role::Button], i18n::t("Back to editor")).is_none());
        open_menu(&mut h, i18n::t("Edit"));
        let blocked = named(&h, egui::Role::MenuItem, i18n::t("Local reference library…"));
        assert!(blocked.disabled);
        // Try both the earlier enabled AT identity and the current disabled
        // one. Neither can reopen a hidden-session insertion flow.
        action(&mut h, library, Action::Click);
        action(&mut h, blocked, Action::Click);
        assert!(!h.state().host_has_dialog(dialogs::LOCAL_REFERENCES));
        escape_menu(&mut h);
        assert!(h.state().screen == Screen::Dashboard);
        assert!(h.state().session.project().is_some() && h.state().session.active_document().is_none());
        assert_eq!(h.state().session.revision(), revision);
        assert_eq!(bytes_in(&project), source);
        assert_eq!(bytes_in(&registry), records);
        assert_eq!(bytes_in(&state), preferences);
        assert_eq!(std::fs::read_to_string(&bib).unwrap(), raw);

        // In this synthetic fixture restore the artificial record state,
        // then use the existing Resume and Editor Edit entry unchanged.
        {
            let store = h.state_mut().store.as_mut().unwrap();
            store.set_trashed(&id, false).unwrap();
            store.save().unwrap();
        }
        settle(&mut h);
        click(&mut h, egui::Role::Button, i18n::t("Back to editor"));
        assert!(h.state().screen == Screen::Editor && h.state().session.active_document().is_some());
        let records = bytes_in(&registry);
        let revision = h.state().session.revision();
        open_menu(&mut h, i18n::t("Edit"));
        click(&mut h, egui::Role::MenuItem, i18n::t("Local reference library…"));
        assert!(h.state().host_has_dialog(dialogs::LOCAL_REFERENCES));
        click(&mut h, egui::Role::Button, i18n::t("Close"));
        assert!(!h.state().host_has_dialog(dialogs::LOCAL_REFERENCES));
        assert_eq!(h.state().session.revision(), revision);
        assert_eq!(bytes_in(&project), source);
        assert_eq!(bytes_in(&registry), records);
        assert_eq!(bytes_in(&state), preferences);
    }
    assert!(i18n::set_language("en"));
}
