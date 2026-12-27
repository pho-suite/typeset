//! VUX-0b2b root-menu baseline. Synthetic workspace only; no real source
//! writes, compiler, picker, provider, native window, or golden update.
use super::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy, Debug)]
enum RootMenu {
    File,
    Edit,
    Insert,
    View,
    Format,
    Help,
}

impl RootMenu {
    const ALL: [Self; 6] = [Self::File, Self::Edit, Self::Insert, Self::View, Self::Format, Self::Help];

    fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::Insert => "Insert",
            Self::View => "View",
            Self::Format => "Format",
            Self::Help => "Help",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuState {
    Latex,
    Typst,
    NoActive,
    NoProject,
}

impl MenuState {
    fn name(self) -> &'static str {
        match self {
            Self::Latex => "latex",
            Self::Typst => "typst",
            Self::NoActive => "no-active-tab",
            Self::NoProject => "no-project",
        }
    }
}

const TYPST_SOURCE: &str = "= Synthetic menu sample\nA local Typst document.\n";

fn fixture(state: MenuState) -> Fixture {
    if state != MenuState::Typst {
        return Fixture::new();
    }
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("synthetic-typst");
    fs::create_dir(&project).unwrap();
    let before = vec![
        ("main.typ".to_owned(), TYPST_SOURCE.as_bytes().to_vec()),
        ("pho-typeset.toml".to_owned(), b"main = \"main.typ\"\n".to_vec()),
        ("main.pdf".to_owned(), super::super::synthetic_text_preview_pdf("PHOTypesetSample")),
    ];
    for (name, bytes) in &before {
        fs::write(project.join(name), bytes).unwrap();
    }
    Fixture { project, root, before }
}

/// Capture only when requested, on the actual UI pass. This gives us safe
/// egui Ids even for disabled rows (not present in focus candidates). Match
/// to retained AT identities, then read the actual *last completed* widget
/// rect, including interact_rect clipped by the real popup/scroll viewport.
struct MenuHarness {
    raw: Harness<'static, PhoTypesetApp>,
    capture: Rc<Cell<bool>>,
    ids: Rc<RefCell<Vec<Id>>>,
    // M2 opts in to inspect every actual route frame for platform output.
    // Historical menu tests retain exactly their previous behavior.
    audit_outputs: bool,
    audited_steps: usize,
}

impl MenuHarness {
    fn new(case: Case, fixture: &Fixture, state: MenuState, raster: bool) -> Self {
        assert!(i18n::set_language(case.language));
        let ctx = crate::snapshots::context();
        crate::window_chrome::configure_for_test(&ctx, state != MenuState::NoProject, false);
        let builder = Harness::builder()
            .with_context(ctx)
            .with_size(vec2(case.width as f32, case.height as f32))
            .with_pixels_per_point(case.scale())
            .with_theme(case.theme)
            .with_step_dt(1.0 / 60.0)
            .with_render_cursor(false);
        let builder = if raster { builder.wgpu() } else { builder };
        let capture = Rc::new(Cell::new(false));
        let ids = Rc::new(RefCell::new(Vec::new()));
        let (want, record) = (capture.clone(), ids.clone());
        let mut frame = eframe::Frame::_new_kittest();
        let mut raw = builder.build_ui_state(
            move |ui, app: &mut PhoTypesetApp| {
                let mark = want.get().then(|| ui.ctx().pass_mark());
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
                if let Some(mark) = mark {
                    *record.borrow_mut() = ui.ctx().pass_records_since(&mark).widgets().iter().map(|w| w.id).collect();
                }
            },
            if state == MenuState::NoProject { PhoTypesetApp::empty() } else { fixture.app() },
        );
        let viewport = raw.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        viewport.native_pixels_per_point = Some(case.scale());
        viewport.maximized = Some(false);
        viewport.minimized = Some(false);
        viewport.fullscreen = Some(false);
        viewport.focused = Some(true);
        viewport.monitor_size = Some(vec2(2560.0, 1440.0));
        if state != MenuState::NoProject {
            settled(&mut raw, case);
        }
        if state == MenuState::NoActive {
            // Synthetic setup only: close the one clean buffer, retaining P
            // and the adopted Unverified PDF. Real old release/no-P guards
            // are exercised by M1a; this samples P without D.
            assert!(raw.state_mut().session.close_document(0));
            raw.state_mut().activate_document();
        }
        assert_eq!(raw.state().session.project().is_none(), state == MenuState::NoProject);
        assert_eq!(raw.state().session.active_document().is_none(), matches!(state, MenuState::NoActive | MenuState::NoProject));
        assert_eq!(raw.state().is_typst(), state == MenuState::Typst);
        let mut h = Self { raw, capture, ids, audit_outputs: false, audited_steps: 0 };
        h.frames();
        h
    }

    fn audited_step(&mut self) {
        step(&mut self.raw);
        if self.audit_outputs {
            assert!(self.raw.output().platform_output.commands.is_empty(), "M2 synthetic route emitted a platform output command");
            self.audited_steps += 1;
        }
    }
    fn frames(&mut self) {
        for _ in 0..4 {
            self.audited_step();
        }
    }

    fn event(&mut self, event: egui::Event) {
        self.raw.input_mut().events.push(event);
        self.frames();
    }

    fn key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
        }
    }

    fn collect(&mut self) -> Vec<Row> {
        self.capture.set(true);
        self.audited_step();
        self.capture.set(false);
        let ids = self.ids.borrow();
        let scale = self.raw.ctx.pixels_per_point();
        let mut nodes = vec![self.raw.kittest_state().root()];
        let mut rows = Vec::new();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children().collect::<Vec<_>>().into_iter().rev());
            let Some(label) = node.label() else { continue };
            let (at, tree) = node.locate();
            let Some(id) = ids.iter().copied().find(|id| id.accesskit_id() == at) else { continue };
            let Some(widget) = self.raw.ctx.widget_rect_last_pass(id) else { continue };
            let widget = self.raw.ctx.layer_transform_to_global(widget.layer_id).map_or(widget, |transform| widget.transform(transform));
            let at_rect = node
                .bounding_box()
                .map(|r| egui::Rect::from_min_max(pos2(r.x0 as f32 / scale, r.y0 as f32 / scale), pos2(r.x1 as f32 / scale, r.y1 as f32 / scale)));
            rows.push(Row { label, role: node.role(), at, tree, widget, at_rect, disabled: node.is_disabled(), focused: node.is_focused() });
        }
        rows
    }

    /// Geometry alone does not prove hit routing. Require the actual runtime
    /// response to report hover before sending a safe pointer click.
    fn hover(&mut self, row: &Row) -> bool {
        if !row.full_hit(self.raw.ctx.content_rect()) {
            return false;
        }
        self.event(egui::Event::PointerMoved(row.widget.rect.center()));
        self.raw.ctx.read_response(row.widget.id).is_some_and(|response| response.hovered())
    }

    fn pointer(&mut self, row: &Row) {
        assert!(self.hover(row), "actual pointer target is not reachable: {row:?}");
        self.click_hovered(row);
    }

    fn click_hovered(&mut self, row: &Row) {
        let pos = row.widget.rect.center();
        for pressed in [true, false] {
            self.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
    }

    fn at(&mut self, row: &Row, action: egui::accesskit::Action) {
        self.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node: row.at,
            target_tree: row.tree,
            data: None,
        }));
    }

    fn dismiss(&mut self) {
        for _ in 0..3 {
            if !egui::Popup::is_any_open(&self.raw.ctx) {
                return;
            }
            self.key(egui::Key::Escape);
        }
        assert!(!egui::Popup::is_any_open(&self.raw.ctx), "owned menu did not close");
    }

    fn roots(&mut self) -> Vec<Row> {
        let rows = self.collect();
        let mut result = Vec::new();
        for root in RootMenu::ALL {
            let label = i18n::t(root.label());
            let found: Vec<_> = rows
                .iter()
                .filter(|row| {
                    row.label == label
                        && matches!(row.role, egui::Role::Button | egui::Role::MenuItem)
                        && row.widget.rect.top() >= 0.0
                        && row.widget.rect.bottom() <= theme::size::TOP_BAR + theme::spacing::LG
                })
                .collect();
            assert_eq!(found.len(), 1, "missing/ambiguous actual root {label}");
            assert!(found[0].full_hit(self.raw.ctx.content_rect()), "clipped root {label}");
            result.push(found[0].clone());
        }
        for pair in result.windows(2) {
            assert!(pair[0].widget.rect.right() <= pair[1].widget.rect.left() + 0.5, "six roots overlap or reorder");
            assert!((pair[0].widget.rect.center().y - pair[1].widget.rect.center().y).abs() <= 2.0);
        }
        result
    }

    fn open(&mut self, root: RootMenu) -> Id {
        assert!(!egui::Popup::is_any_open(&self.raw.ctx));
        let row = self.roots().into_iter().find(|row| row.label == i18n::t(root.label())).unwrap();
        let response = self.raw.ctx.read_response(row.widget.id).unwrap();
        let popup = egui::Popup::default_response_id(&response);
        self.pointer(&row);
        assert!(egui::Popup::is_id_open(&self.raw.ctx, popup), "actual root did not open: {root:?}");
        popup
    }

    fn menu(&mut self, popup: Id) -> Vec<Row> {
        let mut rows: Vec<_> = self
            .collect()
            .into_iter()
            .filter(|row| {
                row.widget.layer_id.id == popup
                    && matches!(
                        row.role,
                        egui::Role::Button
                            | egui::Role::MenuItem
                            | egui::Role::MenuItemRadio
                            | egui::Role::MenuItemCheckBox
                            | egui::Role::RadioButton
                            | egui::Role::CheckBox
                    )
            })
            .collect();
        rows.sort_by(|a, b| a.widget.rect.top().total_cmp(&b.widget.rect.top()).then_with(|| a.widget.rect.left().total_cmp(&b.widget.rect.left())));
        rows
    }
}

#[derive(Clone, Debug)]
struct Row {
    label: String,
    role: egui::Role,
    at: egui::accesskit::NodeId,
    tree: egui::accesskit::TreeId,
    widget: egui::WidgetRect,
    at_rect: Option<egui::Rect>,
    disabled: bool,
    focused: bool,
}

fn bounds(rect: egui::Rect) -> Value {
    if rect.is_finite() { json!([rect.left(), rect.top(), rect.right(), rect.bottom()]) } else { Value::Null }
}

impl Row {
    fn full_geometry(&self, screen: egui::Rect) -> bool {
        let r = self.widget.rect;
        let hit = self.widget.interact_rect;
        r.is_finite() && r.is_positive() && hit.is_positive() && screen.expand(0.5).contains_rect(r) && hit.expand(0.5).contains_rect(r)
    }

    fn full_hit(&self, screen: egui::Rect) -> bool {
        !self.disabled
            && self.widget.enabled
            && self.widget.sense.senses_click()
            && self.full_geometry(screen)
            && self.widget.interact_rect.contains(self.widget.rect.center())
    }

    fn record(&self, screen: egui::Rect) -> Value {
        json!({
            "label": self.label, "role": format!("{:?}", self.role), "at_id": self.at.0,
            "at_bounds": self.at_rect.map(bounds), "widget_bounds": bounds(self.widget.rect),
            "clipped_interact_rect": bounds(self.widget.interact_rect),
            "at_disabled": self.disabled, "widget_enabled": self.widget.enabled,
            "senses_click": self.widget.sense.senses_click(), "focused": self.focused,
            "fully_inside_clip": self.full_geometry(screen), "full_pointer_geometry": self.full_hit(screen),
        })
    }
}

fn row<'a>(rows: &'a [Row], label: &'static str) -> &'a Row {
    let label = i18n::t(label);
    let mut found = rows.iter().filter(|row| row.label == label);
    let one = found.next().unwrap_or_else(|| panic!("actual row missing: {label:?}"));
    assert!(found.next().is_none(), "duplicate actual row {label:?}");
    one
}

// Source audit of currently rendered labels and predicates, not proposed
// menus. All three scenarios have a real accepted but Unverified PDF, a
// project, no pending recovery and clean buffers; NoActive lacks only D.
fn expected(root: RootMenu, state: MenuState) -> Vec<(&'static str, bool)> {
    let d = !matches!(state, MenuState::NoActive | MenuState::NoProject);
    let latex = state != MenuState::Typst;
    match root {
        RootMenu::File => {
            let mut rows = vec![
                ("Restore unsaved changes…", false),
                ("New file in project root…", true),
                ("New project", true),
                ("Open", true),
                ("Import", true),
                ("Export", true),
                ("Save", false),
                ("Save all", false),
                ("File on disk", true),
                ("Project tools", true),
                ("Word count", d),
            ];
            #[cfg(not(windows))]
            rows.push(("Compile with retex (experimental)", true));
            rows.extend([("Dashboard", true), ("Quit", true)]);
            rows
        }
        RootMenu::Edit => vec![
            ("Undo", d),
            ("Redo", d),
            ("Select all", d),
            ("Toggle comment", d),
            ("Find…", d),
            ("Search", true),
            ("Check spelling…", d),
            ("Local reference library…", true),
            ("AI multi-file edit…", true),
            ("Preferences", true),
        ],
        RootMenu::Insert => {
            let mut rows = Vec::new();
            if latex {
                rows.push(("Citation…", false));
            } else {
                rows.push(("Math", true));
            }
            rows.extend([("Link", true), ("Cross reference", true)]);
            if !latex {
                rows.extend([("Figure", true), ("Table", true), ("Equation", true)]);
            }
            rows.push(("Snippets…", true));
            if latex {
                rows.push(("Symbol…", true));
            }
            rows.push(("References", true));
            if latex {
                rows.extend([("Math", true), ("Figure & Table", true)]);
            }
            rows
        }
        RootMenu::View => vec![
            ("Command palette…", true),
            ("Vim keys", true),
            ("Present", state != MenuState::NoProject),
            ("Language", true),
            ("Theme", true),
            ("Editor tools", true),
            ("Review", true),
            ("Layout", true),
            ("PDF zoom & navigation", true),
        ],
        RootMenu::Format => {
            let mut rows = vec![
                ("Bold", d),
                ("Italics", d),
                ("Bullet list", d),
                ("Numbered list", d),
                ("Increase indentation", d),
                ("Decrease indentation", d),
                ("Styles", true),
            ];
            if latex {
                rows.push(("Alignment", true));
            }
            rows
        }
        RootMenu::Help => vec![("Install compilers…", true), ("MCP server…", true), ("Keyboard shortcuts", true), ("About PHO Typeset", true)],
    }
}

type GroupRows = (&'static str, Vec<(&'static str, bool)>);

fn grouped_leaves(root: RootMenu, state: MenuState) -> Vec<GroupRows> {
    let d = !matches!(state, MenuState::NoActive | MenuState::NoProject);
    match root {
        RootMenu::File => vec![
            ("New project", vec![("New LaTeX project…", true), ("New Typst project…", true), ("New from template…", true)]),
            ("Open", vec![("Open project…", true), ("Open file…", true), ("Open sample", true)]),
            ("Import", vec![("Import project from ZIP…", true), ("Import file…", true)]),
            ("Export", vec![("Export PDF…", true), ("Download source (.zip)…", true)]),
            ("File on disk", vec![("Compare file with disk", d), ("Reload clean file from disk", d)]),
            (
                "Project tools",
                vec![
                    ("History…", true),
                    ("Version control…", true),
                    ("Check for submission…", true),
                    ("Make a copy…", cfg!(target_os = "linux") && state != MenuState::NoProject),
                ],
            ),
        ],
        RootMenu::Edit => vec![
            ("Search", vec![("Find and replace…", d), ("Replace in open files…", d), ("Find in project…", true), ("Find in PDF…", true)]),
            ("Preferences", vec![("Autosave", true), ("Settings…", true), ("AI settings…", true)]),
        ],
        RootMenu::Insert => {
            let latex = state != MenuState::Typst;
            let p = state != MenuState::NoProject;
            let mut references = Vec::new();
            if latex {
                references.push(("Refresh bibliography", true));
            }
            references.extend([("Find references…", p), ("Import DOI…", p), ("Import from Zotero…", p), ("Import bibliography file…", p)]);
            let mut groups = vec![("References", references)];
            if latex {
                groups.extend([
                    ("Math", vec![("Math", true), ("Equation", true), ("Equation designer…", true)]),
                    ("Figure & Table", vec![("Figure", true), ("Table", true), ("Figure designer…", true), ("Table designer…", true)]),
                ]);
            }
            groups
        }
        RootMenu::View => {
            let p = state != MenuState::NoProject;
            let latex = state != MenuState::Typst;
            let mut tools = vec![("Symbol info", d), ("Table cells…", d && latex), ("Headings…", d && latex)];
            if p {
                tools.extend([("Go to definition", d), ("Find references", d)]);
            }
            let mut layout = vec![
                ("Split view", true),
                ("Editor only", true),
                ("PDF only", true),
                ("Focus mode", true),
                ("Reset layout", true),
                ("Project and outline", true),
                ("Show equation preview", true),
            ];
            if p {
                // The synthetic no-project case also models ineligible native chrome.
                layout.push(("Use system title bar", true));
            }
            let mut navigation = vec![("Zoom in", p), ("Zoom out", p), ("Fit width", p)];
            if latex && p {
                navigation.push(("Jump PDF to cursor", false)); // unverified PDF, not current build.
            }
            assert_eq!(i18n::languages(), vec![("en".to_owned(), "English".to_owned()), ("vi".to_owned(), "Tiếng Việt".to_owned())]);
            vec![
                ("Language", vec![("English", true), ("Tiếng Việt", true)]),
                ("Theme", vec![("System", true), ("Light", true), ("Dark", true)]),
                ("Editor tools", tools),
                ("Review", vec![("Review comments", p), ("Comments…", p)]),
                ("Layout", layout),
                ("PDF zoom & navigation", navigation),
            ]
        }
        RootMenu::Format => {
            let mut groups = vec![("Styles", format::HEADING_LABELS.iter().map(|&label| (label, d)).collect())];
            if state != MenuState::Typst {
                groups.push(("Alignment", vec![("Center", d), ("Flush left", d), ("Flush right", d)]));
            }
            groups
        }
        _ => Vec::new(),
    }
}

/// The existing styled menu row paints its label after a mark column,
/// with the shortcut or category arrow at the trailing inset. Independently
/// measure the complete translated text and the painted trailing element
/// against the *actual* widget rect, not just the accessibility name.
fn assert_grouped_label_room(h: &MenuHarness, row: &Row, source: &str, arrow: bool) {
    if row.role == egui::Role::CheckBox {
        // Experimental retex is the unchanged native craft checkbox, not
        // the menu_row face. Its actual hit rect is covered separately.
        return;
    }
    let style = h.raw.ctx.global_style();
    let measure = |text: &str, style_name: egui::TextStyle| {
        let font = style_name.resolve(&style);
        h.raw.ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER).size().x)
    };
    let keys = match source {
        "Save" => Some("S"),
        "Save all" => Some("Shift+S"),
        "Open project…" => Some("O"),
        "Undo" => Some("Z"),
        "Redo" => Some("Shift+Z"),
        "Select all" => Some("A"),
        "Find…" => Some("F"),
        "Find and replace…" => Some("Shift+F"),
        "Find in project…" => Some("Shift+G"),
        "Command palette…" => Some("K"),
        "Bold" => Some("B"),
        "Italics" => Some("I"),
        "Focus mode" | "Exit focus mode" => Some("Shift+M"),
        "Zoom in" => Some("="),
        "Zoom out" => Some("-"),
        "Fit width" => Some("0"),
        _ => None,
    };
    let trailing = if arrow { 14.0 } else { keys.map_or(0.0, |key| measure(&components::chord(key), egui::TextStyle::Small)) };
    let rect = row.widget.rect;
    let label_right = rect.left() + 2.0 * theme::spacing::SM + 14.0 + measure(&row.label, egui::TextStyle::Body);
    let trailing_left = rect.right() - theme::spacing::SM - trailing;
    assert!(label_right <= trailing_left + 0.5, "readable label/shortcut/arrow room {} {label_right} > {trailing_left} ({rect:?})", row.label);
}

/// Real submenu layer, using the actual opener's retained identity and stock
/// hierarchy. Every leaf must be drawn exactly once at the approved path;
/// do not accept a second flat copy or use an AT-only click as proof of geometry.
fn grouped_inventory(h: &mut MenuHarness, root: RootMenu, state: MenuState) -> Value {
    let groups = grouped_leaves(root, state);
    let expected_root = expected(root, state);
    let leaf_count = expected_root.len() - groups.len() + groups.iter().map(|(_, leaves)| leaves.len()).sum::<usize>();
    match root {
        RootMenu::File => assert_eq!(leaf_count, if cfg!(windows) { 23 } else { 24 }),
        RootMenu::Edit => assert_eq!(leaf_count, 15),
        RootMenu::Insert => assert_eq!(leaf_count, if state == MenuState::Typst { 11 } else { 17 }),
        RootMenu::View => assert_eq!(
            leaf_count,
            match state {
                // The toolbar no longer has the obsolete Show breadcrumbs command.
                MenuState::Typst => 26,
                MenuState::NoProject => 23,
                _ => 27,
            }
        ),
        RootMenu::Format => assert_eq!(leaf_count, if state == MenuState::Typst { 12 } else { 15 }),
        RootMenu::Help => return Value::Null,
    }
    let mut records = Vec::new();
    for (group, leaves) in groups {
        h.dismiss();
        let popup = h.open(root);
        let root_rows = h.menu(popup);
        for (label, _) in &expected_root {
            assert_grouped_label_room(h, row(&root_rows, label), label, grouped_leaves(root, state).iter().any(|(group, _)| group == label));
        }
        let opener = row(&root_rows, group);
        h.at(opener, egui::accesskit::Action::Focus);
        let root_rows = h.menu(popup);
        let opener = row(&root_rows, group);
        let child = egui::menu::SubMenu::id_from_widget_id(opener.widget.id);
        assert!(h.hover(opener), "real category hover {group}");
        let items = h.menu(child);
        assert_eq!(items.len(), leaves.len(), "{root:?}/{group}: wrong leaf count");
        let screen = h.raw.ctx.content_rect();
        let rect = h.raw.ctx.memory(|memory| memory.area_rect(child)).expect("actual submenu area");
        assert!(screen.expand(0.5).contains_rect(rect), "child menu outside viewport: {group} {rect:?}");
        assert!(rect.width() <= 380.0, "unnecessarily wide child: {group} {rect:?}");
        for (label, enabled) in leaves {
            let item = row(&items, label);
            assert_eq!(!item.disabled, enabled, "wrong predicate {group}/{label}");
            assert!(item.full_geometry(screen), "clipped child row {group}/{label}");
            assert_grouped_label_room(h, item, label, false);
            // Math is both a category and an existing action. The opener
            // is navigation, not a second copy of its own child action.
            assert!(!root_rows.iter().any(|r| r.label == item.label && r.widget.id != opener.widget.id), "duplicate flat leaf {group}/{label}");
        }
        records.push(json!({"group": group, "bounds": bounds(rect), "rows": items.iter().map(|r| r.record(screen)).collect::<Vec<_>>()}));
        if let Some(last) = items.iter().rev().find(|r| !r.disabled) {
            h.at(last, egui::accesskit::Action::Focus);
            assert!(h.menu(child).iter().any(|r| r.widget.id == last.widget.id && r.focused));
            // The pointer has deliberately remained over the category while
            // AT moved focus into its actual child. Left must return through
            // the native stack without reopening on that stationary pointer.
            let pointer = h.raw.ctx.pointer_hover_pos();
            assert!(pointer.is_some_and(|pos| opener.widget.rect.contains(pos)));
            h.key(egui::Key::ArrowLeft);
            assert_eq!(h.raw.ctx.pointer_hover_pos(), pointer);
            assert!(h.menu(child).is_empty(), "stationary hover reopened child after Left: {group}");
            assert!(row(&h.menu(popup), group).focused, "Left did not return focus: {group}");
            assert_eq!(h.raw.ctx.memory(|memory| memory.focused()), Some(opener.widget.id), "live native category focus after Left {group}");
            h.key(egui::Key::ArrowRight);
            assert_eq!(h.menu(child).len(), items.len(), "Right did not reopen child after Left: {group}");
        }
        h.key(egui::Key::Escape);
        assert!(h.menu(child).is_empty(), "Escape left child open {group}");
        assert!(egui::Popup::is_id_open(&h.raw.ctx, popup), "Escape closed the whole parent instead of {group}");
        assert!(row(&h.menu(popup), group).focused, "Escape did not return focus to category {group}");
        assert_eq!(h.raw.ctx.memory(|memory| memory.focused()), Some(opener.widget.id), "live native category focus after Escape {group}");
        h.key(egui::Key::ArrowRight);
        assert_eq!(h.menu(child).len(), items.len(), "focused Right did not reopen {group}");
        h.key(egui::Key::Escape);
        assert!(h.menu(child).is_empty());
        h.key(egui::Key::Escape);
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        assert!(h.roots().iter().any(|r| r.label == i18n::t(root.label()) && r.focused), "root opener focus {root:?}");
    }
    json!(records)
}

fn verify_rows(rows: &[Row], root: RootMenu, state: MenuState) {
    let expected = expected(root, state);
    assert_eq!(rows.len(), expected.len(), "{root:?}/{state:?}: actual rows {rows:?}");
    for (label, enabled) in expected {
        let actual = row(rows, label);
        assert_eq!(!actual.disabled, enabled, "{root:?}/{state:?}: wrong enabled state for {label}");
    }
}

fn inventory(h: &MenuHarness, case: Case, state: MenuState, root: RootMenu, popup: Id, rows: &[Row]) -> Value {
    verify_rows(rows, root, state);
    let rect = h.raw.ctx.memory(|memory| memory.area_rect(popup)).expect("actual popup area");
    assert!(rect.is_finite() && rect.is_positive());
    let screen = h.raw.ctx.content_rect();
    {
        assert!(screen.expand(0.5).contains_rect(rect));
        assert!(rect.width() <= 420.0, "editor root menu wider than content: {root:?} {rect:?}");
        if matches!(root, RootMenu::Insert | RootMenu::View | RootMenu::Format | RootMenu::Help) {
            let groups = grouped_leaves(root, state);
            for (label, _) in expected(root, state) {
                let item = row(rows, label);
                assert!(item.full_geometry(screen), "clipped editor root row {root:?}/{label}");
                assert_grouped_label_room(h, item, label, groups.iter().any(|(group, _)| *group == label));
            }
        }
    }
    json!({
        "case": case.metadata(), "state": state.name(), "menu": root.label(),
        "popup_bounds": bounds(rect), "viewport": bounds(screen),
        "popup_fully_in_viewport": screen.expand(0.5).contains_rect(rect),
        "rows": rows.iter().map(|row| row.record(screen)).collect::<Vec<_>>(),
    })
}

#[derive(Debug, PartialEq, Eq)]
struct SourceProof {
    revision: u64,
    docs: Vec<(PathBuf, String, bool)>,
    active: Option<PathBuf>,
    pdf_key: Option<crate::editor::PdfCacheKey>,
    pdf_generation: u64,
}

impl SourceProof {
    fn new(app: &PhoTypesetApp) -> Self {
        Self {
            revision: app.session.revision(),
            docs: app.session.documents().iter().map(|doc| (doc.path.clone(), doc.text.clone(), doc.dirty)).collect(),
            active: app.session.active_document().map(|doc| doc.path.clone()),
            pdf_key: app.current_pdf_key(),
            pdf_generation: app.pdf.display_generation(),
        }
    }

    fn unchanged(&self, h: &MenuHarness, fixture: &Fixture, case: Case) {
        let app = h.raw.state();
        assert_eq!(*self, Self::new(app), "menu navigation changed source state or accepted PDF identity");
        assert!(app.line_editor.is_some() && !app.editor_mode.is_visual());
        assert!(!app.autosave && !app.build_on_save && !app.build_trusted && !app.session.status().is_running());
        assert!(!app.quit_approved && !app.dialog_open() && !app.palette.is_open());
        assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
        assert!(app.pending_pdf_load.is_none() && app.current_pdf_key().is_some() && app.pdf.reading_texture_ready_for_test());
        assert_eq!(app.pdf.page_count(), 1);
        assert_eq!(i18n::language(), case.language);
        assert_eq!(h.raw.ctx.pixels_per_point(), case.scale());
        assert_eq!(h.raw.ctx.global_style().visuals.dark_mode, case.theme == egui::Theme::Dark);
        assert!(app.screen == Screen::Editor && app.pane_layout == PaneLayout::Split && !app.focus_mode);
        // No unexpected file creation (including the cancelled New file).
        let mut expected = fixture.before.iter().map(|(name, _)| fixture.project.join(name)).collect::<Vec<_>>();
        let mut actual = Vec::new();
        let mut directories = vec![fixture.project.clone()];
        while let Some(directory) = directories.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let entry = entry.unwrap();
                let kind = entry.file_type().unwrap();
                if kind.is_dir() {
                    directories.push(entry.path());
                } else {
                    assert!(kind.is_file(), "unexpected synthetic fixture entry kind");
                    actual.push(entry.path());
                }
            }
        }
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected, "unexpected file creation/removal in synthetic project");
        for (name, bytes) in &fixture.before {
            assert_eq!(fs::read(fixture.project.join(name)).unwrap(), *bytes, "changed fixture {name}");
        }
    }
}

/// Known safe actions only. If an old row is clipped, record that fact and
/// do not treat an AT-only click as evidence of pointer reachability.
fn visible_pick(h: &mut MenuHarness, popup: Id, label: &'static str) -> bool {
    let rows = h.menu(popup);
    let target = row(&rows, label);
    if !h.hover(target) {
        return false;
    }
    h.click_hovered(target);
    true
}

fn run_root(h: &mut MenuHarness, case: Case, state: MenuState, root: RootMenu, popup: Id) -> Value {
    let mut results = serde_json::Map::new();
    match root {
        RootMenu::File => {
            // The new bounded menu is already a mandatory M1a regression.
            // Verify the full physical tail in every case without activating
            // clean Quit (the existing dirty Quit/Cancel tests remain).
            let mut rows = h.menu(popup);
            let first = row(&rows, "New file in project root…");
            assert!(first.full_hit(h.raw.ctx.content_rect()));
            h.event(egui::Event::PointerMoved(first.widget.rect.center()));
            for _ in 0..8 {
                if row(&rows, "Quit").full_hit(h.raw.ctx.content_rect()) {
                    break;
                }
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, -200.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                });
                rows = h.menu(popup);
            }
            assert!(h.hover(row(&rows, "Quit")), "M1a File tail not reachable through actual hover");
            results.insert("quit_full_geometry_and_hover_after_scroll".into(), json!(true));
            h.at(row(&rows, "New file in project root…"), egui::accesskit::Action::Focus);
            assert!(visible_pick(h, popup, "New file in project root…"));
            assert!(h.raw.state().host_has_dialog(dialogs::FILE_ACTION));
            let rows = h.collect();
            let cancel =
                rows.iter().find(|r| r.role == egui::Role::Button && r.label == i18n::t("Cancel")).expect("actual Cancel button in New file dialog");
            h.pointer(cancel);
            assert!(h.raw.state().file_action.is_none() && !h.raw.state().host_has_dialog(dialogs::FILE_ACTION));
            results.insert("new_root_file_open_cancel".into(), json!(true));
        }
        RootMenu::Edit => {
            if state != MenuState::NoActive && visible_pick(h, popup, "Find…") {
                assert!(h.raw.query_by_role_and_label(egui::Role::TextInput, i18n::t("Find")).is_some());
                h.key(egui::Key::Escape);
                assert!(h.raw.query_by_role_and_label(egui::Role::TextInput, i18n::t("Find")).is_none());
                results.insert("find_open_escape".into(), json!("pointer"));
            } else {
                results.insert("find_open_escape".into(), json!("disabled_clipped_or_unreachable"));
            }
        }
        RootMenu::Insert => {
            assert!(visible_pick(h, popup, "Snippets…"));
            assert!(h.raw.state().host_has_dialog("snippets"));
            h.key(egui::Key::Escape);
            assert!(!h.raw.state().host_has_dialog("snippets"));
            results.insert("snippets_open_escape".into(), json!("pointer"));
            h.dismiss();
            if state != MenuState::Typst {
                let popup = h.open(root);
                assert!(visible_pick(h, popup, "Symbol…"));
                assert!(h.raw.state().host_has_dialog(dialogs::SYMBOL));
                h.key(egui::Key::Escape);
                assert!(!h.raw.state().symbol_open && !h.raw.state().host_has_dialog(dialogs::SYMBOL));
                results.insert("symbol_open_escape".into(), json!("pointer"));
            }
        }
        RootMenu::View => {
            // The R0 manifest records the pre-fix pointer failure; now
            // guard the fixed pointer route independently of AT activation.
            assert!(visible_pick(h, popup, "Command palette…"));
            assert_palette_open(h);
            h.key(egui::Key::Escape);
            assert_palette_closed(h);
            results.insert("palette_pointer_open_escape".into(), json!(true));
            h.dismiss();
            // Separately exercise the same menu handler through an actual AT
            // click (not Enter, which might select the first palette command).
            let popup = h.open(root);
            let rows = h.menu(popup);
            h.at(row(&rows, "Command palette…"), egui::accesskit::Action::Click);
            assert_palette_open(h);
            h.key(egui::Key::Escape);
            assert_palette_closed(h);
            results.insert("palette_at_open_escape".into(), json!(true));
            h.dismiss();
            let popup = h.open(root);
            let rows = h.menu(popup);
            let language = row(&rows, "Language");
            if h.hover(language) {
                let submenu = egui::menu::SubMenu::id_from_widget_id(language.widget.id);
                let choices = h.menu(submenu);
                let screen = h.raw.ctx.content_rect();
                // Inspect only, never select a language/preferences option.
                assert_eq!(choices.len(), i18n::languages().len());
                for (_, name) in i18n::languages() {
                    assert!(choices.iter().any(|r| r.label == name && !r.disabled));
                }
                results.insert("language_submenu".into(), json!(choices.iter().map(|r| r.record(screen)).collect::<Vec<_>>()));
            } else {
                results.insert("language_submenu".into(), json!("clipped_or_unreachable"));
            }
            assert_eq!(i18n::language(), case.language);
        }
        RootMenu::Format => {
            let rows = h.menu(popup);
            let bold = row(&rows, "Bold");
            if state == MenuState::NoActive {
                assert!(bold.disabled);
                h.at(bold, egui::accesskit::Action::Click);
                assert!(h.raw.state().session.active_document().is_none());
                results.insert("disabled_bold_click_inert".into(), json!(true));
            } else {
                assert!(bold.full_hit(h.raw.ctx.content_rect()));
                h.at(bold, egui::accesskit::Action::Focus);
                let rows = h.menu(popup);
                assert!(row(&rows, "Bold").focused);
                results.insert("bold_focus_only".into(), json!(true));
            }
        }
        RootMenu::Help => {
            let (label, key) = if case.width == 1920 { ("About PHO Typeset", dialogs::ABOUT) } else { ("Keyboard shortcuts", dialogs::SHORTCUTS_ID) };
            assert!(visible_pick(h, popup, label));
            assert!(h.raw.state().host_has_dialog(key));
            h.key(egui::Key::Escape);
            assert!(!h.raw.state().host_has_dialog(key));
            results.insert("help_open_escape".into(), json!(label));
        }
    }
    h.dismiss();
    Value::Object(results)
}

fn control_case(case: Case, state: MenuState) {
    let fixture = fixture(state);
    let mut h = MenuHarness::new(case, &fixture, state, false);
    let proof = SourceProof::new(h.raw.state());
    let roots = h.roots();
    let roots = roots.iter().map(|row| row.record(h.raw.ctx.content_rect())).collect::<Vec<_>>();
    for root in RootMenu::ALL {
        let popup = h.open(root);
        let rows = h.menu(popup);
        let mut record = inventory(&h, case, state, root, popup, &rows);
        record["roots"] = json!(roots);
        let popup = if !matches!(root, RootMenu::Help) {
            record["groups"] = grouped_inventory(&mut h, root, state);
            h.open(root)
        } else {
            popup
        };
        record["safe_route"] = run_root(&mut h, case, state, root, popup);
        proof.unchanged(&h, &fixture, case);
        eprintln!("VUX0b2b INVENTORY {}", serde_json::to_string(&record).unwrap());
    }
    eprintln!("VUX0b2b controls PASS {} {}", case.name(), state.name());
}

#[test]
fn vux0b2b_root_menu_control_matrix() {
    let mut matrix = cases(&COMPACT, &[100, 125, 150]);
    assert_eq!(matrix.len(), 24);
    matrix.extend(cases(&[(1920, 1080)], &[100]));
    assert_eq!(matrix.len(), 28);
    for case in matrix {
        control_case(case, MenuState::Latex);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn vux0b2b_root_menu_typst_and_no_active() {
    for state in [MenuState::Typst, MenuState::NoActive] {
        for (language, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
            control_case(Case { width: 900, height: 600, percent: 125, language, theme }, state);
        }
    }
    assert!(i18n::set_language("en"));
}

fn assert_palette_open(h: &MenuHarness) {
    assert!(h.raw.state().palette.is_open(), "palette dismissed on opening");
    let field = h.raw.query_by_role_and_label(egui::Role::TextInput, i18n::t("Command palette")).expect("actual palette text field");
    assert!(field.is_focused() && !field.accesskit_node().is_disabled(), "palette focus was not established");
}

fn assert_palette_closed(h: &MenuHarness) {
    assert!(!h.raw.state().palette.is_open());
    assert!(h.raw.query_by_role_and_label(egui::Role::TextInput, i18n::t("Command palette")).is_none());
}

#[test]
fn m1b_palette_pointer_open_escape_later_outside_click_and_shortcut() {
    let cases = [
        Case { width: 900, height: 600, percent: 125, language: "en", theme: egui::Theme::Light },
        Case { width: 900, height: 600, percent: 150, language: "vi", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "en", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "vi", theme: egui::Theme::Light },
    ];
    for case in cases {
        let fixture = Fixture::new();
        let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, false);
        let proof = SourceProof::new(h.raw.state());

        let popup = h.open(RootMenu::View);
        assert!(visible_pick(&mut h, popup, "Command palette…"));
        assert_palette_open(&h);
        // A real ordinary typing event must reach the focused palette field,
        // not the underlying source. This marker selects no command.
        h.event(egui::Event::Text("palette-focus-probe".to_owned()));
        let field = h.raw.get_by_role_and_label(egui::Role::TextInput, i18n::t("Command palette"));
        assert_eq!(field.accesskit_node().value().as_deref(), Some("palette-focus-probe"));
        h.key(egui::Key::Escape);
        assert_palette_closed(&h);
        proof.unchanged(&h, &fixture, case);

        let popup = h.open(RootMenu::View);
        assert!(visible_pick(&mut h, popup, "Command palette…"));
        assert_palette_open(&h);
        // The opening input has ended and the palette survived several
        // settled frames. Pick a genuinely inert point in the status bar,
        // outside the palette and all actual clickable/drag hit regions.
        let screen = h.raw.ctx.content_rect();
        let palette = h.raw.ctx.memory(|memory| memory.area_rect(Id::unique("pho-typeset-palette"))).unwrap();
        let hits = h.raw.ctx.interactive_rects_last_pass();
        let y = screen.bottom() - theme::size::STATUS_BAR / 2.0 - theme::spacing::XS;
        let outside = [0.5, 0.45, 0.55, 0.4, 0.6, 0.35, 0.65]
            .into_iter()
            .map(|fraction| pos2(screen.left() + fraction * screen.width(), y))
            .find(|pos| !palette.contains(*pos) && hits.iter().all(|rect| !rect.expand(0.5).contains(*pos)))
            .expect("inert status-bar target outside palette");
        h.event(egui::Event::PointerMoved(outside));
        assert!(h.raw.ctx.interactive_rects_last_pass().iter().all(|rect| !rect.expand(0.5).contains(outside)));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: outside, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        assert_palette_closed(&h);
        proof.unchanged(&h, &fixture, case);

        // Reopen by the existing shortcut. Focus a stable, non-editing root
        // first and verify the existing focus restoration after Escape.
        let roots = h.roots();
        let help = row(&roots, "Help");
        h.at(help, egui::accesskit::Action::Focus);
        let focus = help.widget.id;
        assert_eq!(h.raw.ctx.memory(|memory| memory.focused()), Some(focus));
        let command = egui::Modifiers::COMMAND;
        h.event(egui::Event::ModifiersChanged(command));
        for pressed in [true, false] {
            h.event(egui::Event::Key { key: egui::Key::K, physical_key: None, pressed, repeat: false, modifiers: command });
        }
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        assert_palette_open(&h);
        h.key(egui::Key::Escape);
        assert_palette_closed(&h);
        assert_eq!(h.raw.ctx.memory(|memory| memory.focused()), Some(focus));
        proof.unchanged(&h, &fixture, case);

        // Actual AT activation is still separate, not used as substitute
        // for either pointer route or shortcut. Never send Enter/Compile.
        let popup = h.open(RootMenu::View);
        let rows = h.menu(popup);
        h.at(row(&rows, "Command palette…"), egui::accesskit::Action::Click);
        assert_palette_open(&h);
        h.key(egui::Key::Escape);
        assert_palette_closed(&h);
        proof.unchanged(&h, &fixture, case);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn m1b_grouped_short_viewport_paint_and_native_back() {
    for (language, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let case = Case { width: 900, height: 480, percent: 125, language, theme };
        let fixture = Fixture::new();
        let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, false);
        let proof = SourceProof::new(h.raw.state());
        for root in RootMenu::ALL {
            let popup = h.open(root);
            let rows = h.menu(popup);
            inventory(&h, case, MenuState::Latex, root, popup, &rows);
            if matches!(root, RootMenu::Help) {
                h.dismiss();
            } else {
                grouped_inventory(&mut h, root, MenuState::Latex);
            }
            proof.unchanged(&h, &fixture, case);
        }
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn m1b_grouped_file_edit_safe_leaf_pointer_and_accesskit() {
    for (language, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let case = Case { width: 900, height: 600, percent: 125, language, theme };
        let fixture = Fixture::new();
        let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, false);
        let proof = SourceProof::new(h.raw.state());
        let popup = h.open(RootMenu::File);
        let rows = h.menu(popup);
        let opener = row(&rows, "New project");
        let child = egui::menu::SubMenu::id_from_widget_id(opener.widget.id);
        assert!(h.hover(opener));
        let rows = h.menu(child);
        h.pointer(row(&rows, "New LaTeX project…"));
        assert!(h.raw.state().host_has_dialog(dialogs::NEW_PROJECT));
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        let cancel =
            h.collect().into_iter().find(|r| r.role == egui::Role::Button && r.label == i18n::t("Cancel")).expect("actual New project Cancel");
        h.pointer(&cancel);
        assert!(!h.raw.state().host_has_dialog(dialogs::NEW_PROJECT));
        proof.unchanged(&h, &fixture, case);

        let popup = h.open(RootMenu::Edit);
        let rows = h.menu(popup);
        let opener = row(&rows, "Search");
        let child = egui::menu::SubMenu::id_from_widget_id(opener.widget.id);
        h.at(opener, egui::accesskit::Action::Click);
        let rows = h.menu(child);
        h.at(row(&rows, "Replace in open files…"), egui::accesskit::Action::Click);
        assert!(h.raw.state().host_has_dialog("replace-project"));
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        h.key(egui::Key::Escape);
        assert!(!h.raw.state().host_has_dialog("replace-project"));
        proof.unchanged(&h, &fixture, case);
    }
    assert!(i18n::set_language("en"));
}

/// Open a category by actual pointer hover or AT activation. The child
/// must be the native popup layer owned by this exact live opener.
fn open_group(h: &mut MenuHarness, root: RootMenu, group: &'static str, pointer: bool) -> Id {
    let popup = h.open(root);
    let rows = h.menu(popup);
    let opener = row(&rows, group);
    let child = egui::menu::SubMenu::id_from_widget_id(opener.widget.id);
    if pointer {
        assert!(h.hover(opener), "actual category is not reachable {group}");
    } else {
        h.at(opener, egui::accesskit::Action::Click);
    }
    assert!(!h.menu(child).is_empty(), "actual child did not open {group}");
    child
}

#[test]
fn m1b_other_menus_without_project_or_native_chrome() {
    let case = Case { width: 900, height: 600, percent: 125, language: "vi", theme: egui::Theme::Dark };
    let fixture = Fixture::new();
    let mut h = MenuHarness::new(case, &fixture, MenuState::NoProject, false);
    for root in [RootMenu::Insert, RootMenu::View, RootMenu::Format, RootMenu::Help] {
        let popup = h.open(root);
        let rows = h.menu(popup);
        inventory(&h, case, MenuState::NoProject, root, popup, &rows);
        if matches!(root, RootMenu::Help) {
            h.dismiss();
        } else {
            grouped_inventory(&mut h, root, MenuState::NoProject);
        }
    }
    let child = open_group(&mut h, RootMenu::Format, "Styles", true);
    let rows = h.menu(child);
    let leaf = row(&rows, "Subsection");
    assert!(leaf.disabled);
    h.at(leaf, egui::accesskit::Action::Click);
    h.dismiss();
    let app = h.raw.state();
    assert!(app.session.project().is_none() && app.session.active_document().is_none() && app.loaded_pdf.is_none());
    assert!(!app.build_trusted && !app.session.status().is_running() && !app.dialog_open() && !app.palette.is_open());
    assert!(i18n::set_language("en"));
}

#[test]
fn m1b_other_menus_safe_leaf_activation_and_layout_alias() {
    for (language, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let case = Case { width: 900, height: 600, percent: 125, language, theme };
        let fixture = Fixture::new();
        let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, false);
        let proof = SourceProof::new(h.raw.state());
        let child = open_group(&mut h, RootMenu::Insert, "References", true);
        let rows = h.menu(child);
        h.pointer(row(&rows, "Import DOI…"));
        assert!(h.raw.state().host_has_dialog(dialogs::DOI));
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        assert!(h.raw.state().doi_fetch.is_none(), "opening DOI started a provider request");
        h.key(egui::Key::Escape);
        assert!(!h.raw.state().doi_open && !h.raw.state().host_has_dialog(dialogs::DOI));
        proof.unchanged(&h, &fixture, case);

        let child = open_group(&mut h, RootMenu::View, "Layout", false);
        let rows = h.menu(child);
        h.at(row(&rows, "Editor only"), egui::accesskit::Action::Click);
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        assert_eq!(h.raw.state().pane_layout, PaneLayout::EditorOnly);
        // Restore using the separate top Layout button, not another View
        // child. The same implementation still exposes all layout leaves.
        let rows = h.collect();
        let top = rows.iter().find(|r| r.role == egui::Role::Button && r.label == i18n::t("Layout")).expect("existing top Layout button");
        let response = h.raw.ctx.read_response(top.widget.id).unwrap();
        let popup = egui::Popup::default_response_id(&response);
        h.pointer(top);
        assert!(egui::Popup::is_id_open(&h.raw.ctx, popup));
        let rows = h.menu(popup);
        h.pointer(row(&rows, "Split view"));
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        proof.unchanged(&h, &fixture, case);
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn m1b_other_menus_styles_edit_exactly_once_and_undo() {
    for (language, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let case = Case { width: 900, height: 600, percent: 125, language, theme };
        for state in [MenuState::Latex, MenuState::Typst] {
            let mut fixture = fixture(state);
            let main = if state == MenuState::Typst { "main.typ" } else { "main.tex" };
            fs::write(fixture.project.join(main), b"Method").unwrap();
            fixture.before.iter_mut().find(|(name, _)| name == main).unwrap().1 = b"Method".to_vec();
            let mut h = MenuHarness::new(case, &fixture, state, false);
            let before = h.raw.state().session.revision();
            let child = open_group(&mut h, RootMenu::Format, "Styles", language == "en");
            let rows = h.menu(child);
            let subsection = row(&rows, "Subsection");
            assert!(subsection.full_hit(h.raw.ctx.content_rect()));
            if language == "en" {
                h.pointer(subsection);
            } else {
                h.at(subsection, egui::accesskit::Action::Focus);
                assert_eq!(h.raw.ctx.memory(|memory| memory.focused()), Some(subsection.widget.id));
                h.key(egui::Key::Enter);
            }
            assert!(!egui::Popup::is_any_open(&h.raw.ctx));
            let app = h.raw.state();
            let expected = if state == MenuState::Typst { "== Method" } else { r"\subsection{Method}" };
            assert_eq!(app.session.active_document().unwrap().text, expected, "Styles {language}/{state:?}");
            assert!(app.session.active_document().unwrap().dirty);
            assert_eq!(app.session.revision(), before + 1, "exactly one heading edit");
            let popup = h.open(RootMenu::Edit);
            assert!(visible_pick(&mut h, popup, "Undo"));
            let app = h.raw.state();
            assert_eq!(app.session.active_document().unwrap().text, "Method");
            assert_eq!(app.session.revision(), before + 2);
            assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
            for (name, bytes) in &fixture.before {
                assert_eq!(&fs::read(fixture.project.join(name)).unwrap(), bytes);
            }
        }
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn m1b_other_menus_math_keyboard_owns_activation_text() {
    for state in [MenuState::Latex, MenuState::Typst] {
        let case = Case { width: 900, height: 600, percent: 125, language: "en", theme: egui::Theme::Light };
        let mut fixture = fixture(state);
        let main = if state == MenuState::Typst { "main.typ" } else { "main.tex" };
        fs::write(fixture.project.join(main), b"Method").unwrap();
        fixture.before.iter_mut().find(|(name, _)| name == main).unwrap().1 = b"Method".to_vec();
        let mut h = MenuHarness::new(case, &fixture, state, false);
        assert_eq!(h.raw.state().cursor_char, 0);
        assert_eq!(h.raw.state().session.active_document().unwrap().text, "Method");
        let before = h.raw.state().session.revision();
        let popup = if state == MenuState::Typst { h.open(RootMenu::Insert) } else { open_group(&mut h, RootMenu::Insert, "Math", false) };
        let rows = h.menu(popup);
        let math = row(&rows, "Math");
        h.at(math, egui::accesskit::Action::Focus);
        assert_eq!(h.raw.ctx.memory(|memory| memory.focused()), Some(math.widget.id));
        h.key(egui::Key::Enter);
        let app = h.raw.state();
        assert_eq!(app.session.active_document().unwrap().text, "$$Method", "Math {state:?}");
        assert_eq!(app.session.revision(), before + 1);
        assert!(app.session.active_document().unwrap().dirty);
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        let popup = h.open(RootMenu::Edit);
        assert!(visible_pick(&mut h, popup, "Undo"));
        let app = h.raw.state();
        assert_eq!(app.session.active_document().unwrap().text, "Method");
        assert_eq!(app.session.revision(), before + 2);
        assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
        for (name, bytes) in &fixture.before {
            assert_eq!(&fs::read(fixture.project.join(name)).unwrap(), bytes);
        }
    }
}

fn private_root_menu_output() -> PathBuf {
    private_menu_output("VUX0B_ROOT_MENU_PICTURES", "vux0b-root-menu-")
}

fn private_menu_output(variable: &str, prefix: &str) -> PathBuf {
    let out = PathBuf::from(std::env::var_os(variable).expect("provide a fresh private ignored target directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let info = fs::symlink_metadata(&out).unwrap();
    assert!(info.is_dir(), "output directory must not be a symlink");
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with(prefix));
    assert!(fs::read_dir(&out).unwrap().next().is_none(), "use a new empty output directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(info.permissions().mode() & 0o077, 0, "output must be private (0700)");
    }
    out
}

fn picture_name(root: RootMenu, case: Case) -> String {
    format!("root-menu-{}-{}", root.label().to_ascii_lowercase(), case.name())
}

/// Explicit review-only synthetic PNGs. No comparison/UPDATE against goldens.
#[test]
#[ignore = "writes VUX-0b2b synthetic root-menu evidence to a fresh private ignored directory"]
fn vux0b2b_root_menu_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_root_menu_output();
    let cases = [
        Case { width: 900, height: 600, percent: 100, language: "en", theme: egui::Theme::Light },
        Case { width: 900, height: 600, percent: 100, language: "vi", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "en", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "vi", theme: egui::Theme::Light },
    ];
    let matrix: Vec<_> = cases.into_iter().flat_map(|case| RootMenu::ALL.into_iter().map(move |root| (case, root))).collect();
    assert_eq!(matrix.len(), 24);
    write_json(
        &out.join("plan.json"),
        &json!(
            matrix.iter().map(|&(case, root)| json!({"case":case.metadata(),"menu":root.label(),"name":picture_name(root,case)})).collect::<Vec<_>>()
        ),
    );
    let pdf = super::super::synthetic_text_preview_pdf("PHOTypesetSample");
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join("fixture-main.pdf")).unwrap();
    file.write_all(&pdf).unwrap();
    file.flush().unwrap();
    drop(file);
    let _gpu = crate::snapshots::gpu_lock();
    for (case, root) in matrix {
        let start = Instant::now();
        let fixture = Fixture::new();
        assert_eq!(fixture.before.last().unwrap().1, pdf);
        let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, true);
        let proof = SourceProof::new(h.raw.state());
        let roots = h.roots().iter().map(|row| row.record(h.raw.ctx.content_rect())).collect::<Vec<_>>();
        let popup = h.open(root);
        let rows = h.menu(popup);
        let mut record = inventory(&h, case, MenuState::Latex, root, popup, &rows);
        record["roots"] = json!(roots);
        let image = crate::snapshots::render(&mut h.raw).expect("root-menu baseline requires the real renderer");
        assert_eq!(image.dimensions(), (case.width, case.height));
        proof.unchanged(&h, &fixture, case);
        let name = picture_name(root, case);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        record["current_texture_ready"] = json!(h.raw.state().pdf.reading_texture_ready_for_test());
        record["pdf_freshness"] = json!("Unverified");
        record["elapsed_ms"] = json!(start.elapsed().as_millis());
        write_json(&out.join(format!("{name}.json")), &record);
        eprintln!("VUX0b2b capture PASS {name} {}x{}", image.width(), image.height());
    }
    assert!(i18n::set_language("en"));
}

/// Matched root plates and new one-level child plates. The old six-root
/// capture entry and historical R0 manifest remain intact; group plates
/// are current-only, not unmatched old evidence presented as pairs.
#[test]
#[ignore = "writes M1b synthetic File/Edit pictures to a new private ignored directory"]
fn m1b_file_edit_grouped_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_menu_output("M1B_FILE_EDIT_PICTURES", "m1b-file-edit-pictures-");
    let cases = [
        Case { width: 900, height: 600, percent: 100, language: "en", theme: egui::Theme::Light },
        Case { width: 900, height: 600, percent: 100, language: "vi", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "en", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "vi", theme: egui::Theme::Light },
    ];
    let mut matrix = Vec::new();
    for case in cases {
        for root in [RootMenu::File, RootMenu::Edit] {
            matrix.push((case, root, None, picture_name(root, case)));
            for (group, leaves) in grouped_leaves(root, MenuState::Latex) {
                let name =
                    format!("root-menu-{}-{}-{}", root.label().to_ascii_lowercase(), group.to_ascii_lowercase().replace(' ', "-"), case.name());
                matrix.push((case, root, Some((group, leaves)), name));
            }
        }
    }
    assert_eq!(matrix.len(), 40);
    assert_eq!(matrix.iter().filter(|(_, _, group, _)| group.is_none()).count(), 8);
    write_json(
        &out.join("plan.json"),
        &json!(
            matrix
                .iter()
                .map(|(case, root, group, name)| json!({
                    "case": case.metadata(), "menu": root.label(), "group": group.as_ref().map(|(label, _)| label), "name": name,
                }))
                .collect::<Vec<_>>()
        ),
    );
    let pdf = super::super::synthetic_text_preview_pdf("PHOTypesetSample");
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join("fixture-main.pdf")).unwrap();
    file.write_all(&pdf).unwrap();
    file.flush().unwrap();
    let _gpu = crate::snapshots::gpu_lock();
    for (case, root, group, name) in matrix {
        let start = Instant::now();
        let fixture = Fixture::new();
        assert_eq!(fixture.before.last().unwrap().1, pdf);
        let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, true);
        let proof = SourceProof::new(h.raw.state());
        let roots = h.roots().iter().map(|row| row.record(h.raw.ctx.content_rect())).collect::<Vec<_>>();
        let popup = h.open(root);
        let rows = h.menu(popup);
        let mut record = inventory(&h, case, MenuState::Latex, root, popup, &rows);
        record["roots"] = json!(roots);
        for (label, _) in expected(root, MenuState::Latex) {
            assert_grouped_label_room(&h, row(&rows, label), label, grouped_leaves(root, MenuState::Latex).iter().any(|(group, _)| *group == label));
        }
        let child_open = if let Some((group, leaves)) = group {
            h.at(row(&rows, group), egui::accesskit::Action::Focus);
            let rows = h.menu(popup);
            let opener = row(&rows, group);
            let child = egui::menu::SubMenu::id_from_widget_id(opener.widget.id);
            assert!(h.hover(opener));
            let items = h.menu(child);
            assert_eq!(items.len(), leaves.len());
            let screen = h.raw.ctx.content_rect();
            let rect = h.raw.ctx.memory(|memory| memory.area_rect(child)).expect("actual submenu area");
            assert!(screen.expand(0.5).contains_rect(rect) && rect.width() <= 380.0);
            for (label, enabled) in leaves {
                let item = row(&items, label);
                assert_eq!(!item.disabled, enabled);
                assert!(item.full_geometry(screen));
                assert_grouped_label_room(&h, item, label, false);
            }
            let last = items.iter().rev().find(|r| !r.disabled).expect("synthetic active fixture has enabled child");
            h.at(last, egui::accesskit::Action::Focus);
            let items = h.menu(child);
            assert!(items.iter().any(|r| r.widget.id == last.widget.id && r.focused));
            record["group"] = json!(group);
            record["child_bounds"] = json!(bounds(rect));
            record["child_rows"] = json!(items.iter().map(|r| r.record(screen)).collect::<Vec<_>>());
            record["actual_focused_child"] = json!(last.label);
            Some((child, group))
        } else {
            None
        };
        proof.unchanged(&h, &fixture, case);
        let image = crate::snapshots::render(&mut h.raw).expect("M1b requires actual renderer");
        assert_eq!(image.dimensions(), (case.width, case.height));
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        if let Some((child, group)) = child_open {
            let pointer = h.raw.ctx.pointer_hover_pos();
            h.key(egui::Key::ArrowLeft);
            assert_eq!(h.raw.ctx.pointer_hover_pos(), pointer);
            assert!(h.menu(child).is_empty() && row(&h.menu(popup), group).focused);
            record["left_focus_return_stationary_pointer"] = json!(true);
        }
        h.key(egui::Key::Escape);
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        assert!(h.roots().iter().any(|r| r.label == i18n::t(root.label()) && r.focused));
        proof.unchanged(&h, &fixture, case);
        record["root_focus_return"] = json!(true);
        record["source_and_disk_unchanged"] = json!(true);
        record["current_texture_ready"] = json!(h.raw.state().pdf.reading_texture_ready_for_test());
        record["pdf_freshness"] = json!("Unverified");
        record["elapsed_ms"] = json!(start.elapsed().as_millis());
        write_json(&out.join(format!("{name}.json")), &record);
        eprintln!("M1b capture PASS {name} {}x{}", image.width(), image.height());
    }
    assert!(i18n::set_language("en"));
}

#[test]
#[ignore = "writes synthetic M1b-2 child menu evidence to fresh private ignored output"]
fn m1b_other_menu_group_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_root_menu_output();
    let matrix = [
        Case { width: 900, height: 600, percent: 100, language: "en", theme: egui::Theme::Light },
        Case { width: 900, height: 600, percent: 100, language: "vi", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "en", theme: egui::Theme::Dark },
        Case { width: 1920, height: 1080, percent: 100, language: "vi", theme: egui::Theme::Light },
    ];
    let roots = [RootMenu::Insert, RootMenu::View, RootMenu::Format];
    let mut plan = Vec::new();
    for case in matrix {
        for root in roots {
            for (index, (group, _)) in grouped_leaves(root, MenuState::Latex).into_iter().enumerate() {
                plan.push(json!({"case":case.metadata(), "root":root.label(), "group":group,
                    "name":format!("{}-group-{index}", picture_name(root,case))}));
            }
        }
    }
    assert_eq!(plan.len(), 44);
    write_json(&out.join("plan.json"), &json!(plan));
    let _gpu = crate::snapshots::gpu_lock();
    for case in matrix {
        for root in roots {
            let groups = grouped_leaves(root, MenuState::Latex);
            for (index, (group, leaves)) in groups.into_iter().enumerate() {
                let fixture = Fixture::new();
                let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, true);
                let proof = SourceProof::new(h.raw.state());
                let child = open_group(&mut h, root, group, true);
                let items = h.menu(child);
                assert_eq!(items.len(), leaves.len());
                let screen = h.raw.ctx.content_rect();
                let rect = h.raw.ctx.memory(|memory| memory.area_rect(child)).expect("owned submenu area");
                assert!(screen.expand(0.5).contains_rect(rect) && rect.width() <= 380.0);
                for (label, enabled) in leaves {
                    let item = row(&items, label);
                    assert_eq!(!item.disabled, enabled);
                    assert!(item.full_geometry(screen));
                    assert_grouped_label_room(&h, item, label, false);
                }
                let image = crate::snapshots::render(&mut h.raw).expect("actual renderer for child menus");
                assert_eq!(image.dimensions(), (case.width, case.height));
                let name = format!("{}-group-{index}", picture_name(root, case));
                let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
                image.write_to(&mut file, image::ImageFormat::Png).unwrap();
                file.flush().unwrap();
                write_json(
                    &out.join(format!("{name}.json")),
                    &json!({
                        "case":case.metadata(), "root":root.label(), "group":group, "area":bounds(rect),
                        "rows":items.iter().map(|r| r.record(screen)).collect::<Vec<_>>()
                    }),
                );
                h.dismiss();
                proof.unchanged(&h, &fixture, case);
                eprintln!("M1b-2 group capture PASS {name} {group}");
            }
        }
    }
    assert!(i18n::set_language("en"));
}

#[path = "vux_m2_qa.rs"]
mod m2;

#[cfg(unix)]
#[path = "fp5b_git_labels_qa.rs"]
mod fp5b_git_labels;
