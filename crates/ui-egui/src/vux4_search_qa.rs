//! VUX-4 Search R0. Production shell, actual literal search and result rows;
//! synthetic files and unsaved buffer only. Record paint/clip observations,
//! not a redesign, native acceptance, regex/replace or a performance test.
use super::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const DISK_MAIN: &str = "Original source text.\n";
// Strict shell fonts lack U+1F980. The supported multibyte Vietnamese
// scalar keeps exactly the same character offsets; existing 🦀 regression
// tests continue to cover the wider-UCS source semantics.
const DIRTY_INSERT: &str = "đ K k kk\n";
const OTHER: &str = "k\n";
const TAIL_COUNT: usize = 64;
const NEEDLE: &str = "tailneedle";
const ABSENT: &str = "absent-synthetic-query";

fn tail_line(n: usize) -> String {
    format!("{NEEDLE} row {n:02} — Long synthetic preview: this deliberately extends the text beyond the panel width.")
}
fn tail_source() -> String {
    (1..=TAIL_COUNT).map(|n| format!("{}\n", tail_line(n))).collect()
}
fn other_path() -> PathBuf {
    Path::new("sections").join("other.tex")
}
fn tail_path() -> PathBuf {
    Path::new("sections").join("long-search-results.tex")
}
fn dirty_main() -> String {
    format!("{DIRTY_INSERT}{DISK_MAIN}")
}
fn hit_label(path: &Path, line: usize, col: usize, preview: &str) -> String {
    format!("{}:{line}:{col}  {}", path.display(), preview.trim())
}
fn header_label(path: &Path, count: usize) -> String {
    i18n::tf("{file}: {count} matches shown", &[("file", &path.display().to_string()), ("count", &count.to_string())])
}
fn status(count: usize, query: &str) -> String {
    i18n::tf("{count} matches for “{query}”", &[("count", &count.to_string()), ("query", query)])
}
fn unicode_hits() -> [String; 3] {
    [
        hit_label(Path::new("main.tex"), 1, 3, DIRTY_INSERT),
        hit_label(Path::new("main.tex"), 1, 5, DIRTY_INSERT),
        hit_label(&other_path(), 1, 1, OTHER),
    ]
}
fn tail_hit(n: usize) -> String {
    hit_label(&tail_path(), n, 1, &tail_line(n))
}

struct SearchFixture {
    root: tempfile::TempDir,
    project: PathBuf,
    files: Vec<(PathBuf, Vec<u8>)>,
}
impl SearchFixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("synthetic-search-workspace");
        fs::create_dir_all(project.join("sections")).unwrap();
        let files = vec![
            (PathBuf::from("main.tex"), DISK_MAIN.as_bytes().to_vec()),
            (other_path(), OTHER.as_bytes().to_vec()),
            (tail_path(), tail_source().into_bytes()),
            (PathBuf::from("pho-typeset.toml"), b"main = \"main.tex\"\n".to_vec()),
            (PathBuf::from("main.pdf"), super::super::synthetic_text_preview_pdf("PHOTypesetSample")),
        ];
        for (path, bytes) in &files {
            fs::write(project.join(path), bytes).unwrap();
        }
        Self { root, project, files }
    }
    fn app(&self, no_project: bool) -> PhoTypesetApp {
        let mut app = PhoTypesetApp::empty();
        app.line_editor = Some(line_editor::LineEditor::default());
        app.session = Session::with_recovery(self.root.path().join("recovery"));
        app.autosave = false;
        app.build_on_save = false;
        if !no_project {
            assert!(app.open_project(self.project.clone(), None, false));
            app.session.execute("file.insert", &json!({"offset":0,"text":DIRTY_INSERT})).unwrap();
            app.load_pdf();
            let outline = app.session.execute("project.outline", &json!({})).unwrap();
            app.outline = serde_json::from_value(outline["entries"].clone()).unwrap();
            app.outline_revision = Some(app.session.revision());
        }
        app.screen = Screen::Editor;
        app.pane_layout = PaneLayout::Split;
        app.editor_mode = EditorMode::Source;
        app.toast = None;
        app
    }
    fn unchanged(&self, app: &PhoTypesetApp, proof: &Proof) {
        assert_eq!(app.line_editor.is_some(), proof.line_editor);
        assert!(!app.editor_mode.is_visual());
        assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
        assert!(app.pending.is_none() && !app.quit_approved && !app.dialog_open() && !app.palette.is_open());
        assert_eq!(app.session.revision(), proof.revision, "search must not edit source");
        assert!(app.external_notified.is_empty(), "R2: this fixture has only local dirty text, never an external disk conflict");
        if proof.no_project {
            assert!(app.session.project().is_none() && app.session.documents().is_empty());
            assert!(app.current_pdf_key().is_none());
        } else {
            assert_eq!(app.session.project().unwrap().root(), self.project.canonicalize().unwrap());
            let docs = app.session.documents();
            let main = docs.iter().find(|d| d.relative == "main.tex").unwrap();
            assert!(main.dirty && main.text == dirty_main());
            // Search navigation may open only the two real target documents;
            // all opened targets other than the intentional dirty main are clean.
            for doc in docs.iter().filter(|d| d.relative != "main.tex") {
                let rel = doc.path.strip_prefix(self.project.canonicalize().unwrap()).unwrap();
                assert!(rel == other_path() || rel == tail_path());
                let bytes = self.files.iter().find(|(p, _)| p == rel).unwrap();
                assert!(!doc.dirty && doc.text.as_bytes() == bytes.1);
            }
            assert!(app.pending_pdf_load.is_none() && app.pdf.reading_texture_ready_for_test());
            assert_eq!(app.current_pdf_key(), proof.pdf_key);
            assert_eq!(app.pdf.display_generation(), proof.generation);
            assert_eq!(app.pdf_freshness, proof.freshness);
        }
        let mut seen = Vec::new();
        let mut pending = vec![self.project.clone()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_dir() {
                    pending.push(entry.path());
                } else {
                    assert!(entry.file_type().unwrap().is_file());
                    seen.push(entry.path());
                }
            }
        }
        let mut expected = self.files.iter().map(|(p, _)| self.project.join(p)).collect::<Vec<_>>();
        expected.sort();
        seen.sort();
        assert_eq!(seen, expected);
        for (path, bytes) in &self.files {
            assert_eq!(fs::read(self.project.join(path)).unwrap(), *bytes);
        }
    }
}

struct Proof {
    revision: u64,
    no_project: bool,
    line_editor: bool,
    pdf_key: Option<crate::editor::PdfCacheKey>,
    generation: u64,
    freshness: PdfFreshness,
}
impl Proof {
    fn new(app: &PhoTypesetApp) -> Self {
        Self {
            revision: app.session.revision(),
            no_project: app.session.project().is_none(),
            line_editor: app.line_editor.is_some(),
            pdf_key: app.current_pdf_key(),
            generation: app.pdf.display_generation(),
            freshness: app.pdf_freshness,
        }
    }
}

#[derive(Clone)]
struct Target {
    label: String,
    role: egui::Role,
    id: egui::accesskit::NodeId,
    tree: egui::accesskit::TreeId,
    w: Option<egui::WidgetRect>,
    at_rect: Option<egui::Rect>,
    disabled: bool,
    focused: bool,
    egui_focused: Option<bool>,
    craft_focused: Option<bool>,
    toggled: Option<egui::accesskit::Toggled>,
}
fn rect_value(rect: egui::Rect) -> Value {
    if rect.is_finite() { json!([rect.left(), rect.top(), rect.right(), rect.bottom()]) } else { Value::Null }
}
impl Target {
    fn widget(&self) -> egui::WidgetRect {
        self.w.unwrap_or_else(|| panic!("no registered widget for actual action {:?}", self.label))
    }
    fn full(&self, screen: egui::Rect) -> Option<bool> {
        self.w.map(|w| {
            w.rect.is_positive()
                && w.interact_rect.is_positive()
                && screen.expand(0.5).contains_rect(w.rect)
                && w.interact_rect.expand(0.5).contains_rect(w.rect)
        })
    }
    fn hit(&self, screen: egui::Rect) -> bool {
        self.w.is_some_and(|w| {
            !self.disabled && w.enabled && w.sense.senses_click() && self.full(screen) == Some(true) && w.interact_rect.contains(w.rect.center())
        })
    }
    fn focus(&self) -> Value {
        json!({"accesskit":self.focused,"egui":self.egui_focused,"craft":self.craft_focused})
    }
    fn live_focus(&self) -> bool {
        self.focused && (self.egui_focused == Some(true) || self.craft_focused == Some(true))
    }
    fn live_row_focus(&self) -> bool {
        self.focused && self.egui_focused == Some(true)
    }
    fn record(&self, screen: egui::Rect) -> Value {
        json!({"observation":if self.w.is_some() {"accesskit-and-widget"} else {"accesskit-only"},
            "label":self.label, "role":format!("{:?}",self.role),"at_id":self.id.0,"root_tree":self.tree==egui::accesskit::TreeId::ROOT,
            "at_bounds":self.at_rect.map(rect_value),"widget_bounds":self.w.map(|w|rect_value(w.rect)),"clipped_interact_rect":self.w.map(|w|rect_value(w.interact_rect)),
            "disabled":self.disabled,"widget_enabled":self.w.map(|w|w.enabled),"focus":self.focus(),"toggled":self.toggled.map(|v|format!("{v:?}")),
            "full_geometry":self.full(screen),"full_pointer_hit":self.w.map(|_|self.hit(screen))})
    }
}

struct SearchHarness {
    h: Harness<'static, PhoTypesetApp>,
    capture: Rc<Cell<bool>>,
    ids: Rc<RefCell<Vec<egui::Id>>>,
}
impl SearchHarness {
    fn new(case: Case, fixture: &SearchFixture, no_project: bool, raster: bool) -> Self {
        Self::new_with_backend(case, fixture, no_project, raster, true)
    }

    fn new_with_backend(case: Case, fixture: &SearchFixture, no_project: bool, raster: bool, line_editor: bool) -> Self {
        assert!(i18n::set_language(case.language));
        let ctx = crate::snapshots::context();
        crate::window_chrome::configure_for_test(&ctx, true, false);
        let b = Harness::builder()
            .with_context(ctx)
            .with_size(vec2(case.width as f32, case.height as f32))
            .with_pixels_per_point(case.scale())
            .with_theme(case.theme)
            .with_step_dt(1. / 60.)
            .with_render_cursor(false);
        let b = if raster { b.wgpu() } else { b };
        let capture = Rc::new(Cell::new(false));
        let ids = Rc::new(RefCell::new(Vec::new()));
        let (want, record) = (capture.clone(), ids.clone());
        let mut frame = eframe::Frame::_new_kittest();
        let mut app = fixture.app(no_project);
        if !line_editor {
            app.line_editor = None;
        }
        let mut h = b.build_ui_state(
            move |ui, app: &mut PhoTypesetApp| {
                let mark = want.get().then(|| ui.ctx().pass_mark());
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
                if let Some(mark) = mark {
                    *record.borrow_mut() = ui.ctx().pass_records_since(&mark).widgets().iter().map(|w| w.id).collect();
                }
            },
            app,
        );
        let viewport = h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        viewport.native_pixels_per_point = Some(case.scale());
        viewport.focused = Some(true);
        viewport.maximized = Some(false);
        viewport.minimized = Some(false);
        viewport.fullscreen = Some(false);
        viewport.monitor_size = Some(vec2(2560., 1440.));
        if no_project {
            for _ in 0..6 {
                step(&mut h);
            }
        } else {
            settled(&mut h, case);
        }
        assert_eq!(h.ctx.viewport_rect().size(), vec2(case.width as f32, case.height as f32));
        assert!((h.ctx.pixels_per_point() - case.scale()).abs() < 0.001);
        assert_eq!(h.ctx.global_style().visuals.dark_mode, case.theme == egui::Theme::Dark);
        assert!(crate::window_chrome::active(&h.ctx));
        assert_eq!(h.state().line_editor.is_some(), line_editor);
        Self { h, capture, ids }
    }
    fn frames(&mut self) {
        for _ in 0..4 {
            step(&mut self.h);
        }
    }
    fn event(&mut self, e: egui::Event) {
        self.h.input_mut().events.push(e);
        self.frames();
    }
    fn key(&mut self, key: egui::Key) {
        self.activation(key, egui::Modifiers::NONE, None);
    }
    fn activation(&mut self, key: egui::Key, mods: egui::Modifiers, text: Option<&str>) {
        self.event(egui::Event::ModifiersChanged(mods));
        self.h.input_mut().events.push(egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: mods });
        if let Some(text) = text {
            self.h.input_mut().events.push(egui::Event::Text(text.to_owned()));
        }
        self.frames();
        self.event(egui::Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: mods });
        self.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    }
    fn all(&mut self) -> Vec<Target> {
        self.capture.set(true);
        step(&mut self.h);
        self.capture.set(false);
        let ids = self.ids.borrow();
        let scale = self.h.ctx.pixels_per_point();
        let mut nodes = vec![self.h.kittest_state().root()];
        let mut result = Vec::new();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children().collect::<Vec<_>>().into_iter().rev());
            let Some(label) = node.label().or_else(|| node.value()) else { continue };
            let (id, tree) = node.locate();
            // Do not equate a missing retained widget with clipping. Keep the
            // real AT node, even if this pass has no corresponding widget ID.
            let egui_id = ids.iter().copied().find(|w| w.accesskit_id() == id);
            let w = egui_id
                .and_then(|id| self.h.ctx.widget_rect_last_pass(id))
                .map(|w| self.h.ctx.layer_transform_to_global(w.layer_id).map_or(w, |t| w.transform(t)));
            let at_rect = node
                .bounding_box()
                .map(|r| egui::Rect::from_min_max(pos2(r.x0 as f32 / scale, r.y0 as f32 / scale), pos2(r.x1 as f32 / scale, r.y1 as f32 / scale)));
            result.push(Target {
                label,
                role: node.role(),
                id,
                tree,
                w,
                at_rect,
                disabled: node.is_disabled(),
                focused: node.is_focused(),
                egui_focused: egui_id.map(|id| self.h.ctx.memory(|m| m.focused() == Some(id))),
                craft_focused: egui_id.map(|id| pho_ui::runtime::focus::is_focused(&self.h.ctx, id)),
                toggled: node.toggled(),
            });
        }
        result
    }
    fn observed(&mut self, role: Option<egui::Role>, label: &str) -> Vec<Target> {
        self.all().into_iter().filter(|n| role.is_none_or(|r| n.role == r) && n.label == label).collect()
    }
    fn target(&mut self, role: egui::Role, label: &str) -> Target {
        let mut found = self.observed(Some(role), label);
        assert_eq!(found.len(), 1, "expected unique actual action {role:?} {label:?}");
        let t = found.pop().unwrap();
        assert!(t.w.is_some(), "actual action has no retained widget: {label:?}");
        t
    }
    fn named(&mut self, label: &str) -> Target {
        let mut found = self.observed(None, label);
        assert_eq!(found.len(), 1, "expected unique named AT node {label:?}");
        found.pop().unwrap()
    }
    fn focus_observation(&mut self, role: egui::Role, label: &str) -> Value {
        let found = self.observed(Some(role), label);
        json!({"matches":found.len(),"focus":found.iter().map(Target::focus).collect::<Vec<_>>()})
    }
    fn at(&mut self, target: &Target, action: egui::accesskit::Action) {
        self.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node: target.id,
            target_tree: target.tree,
            data: None,
        }));
    }
    fn pointer(&mut self, target: &Target) -> bool {
        let w = target.widget();
        assert!(target.hit(self.h.ctx.content_rect()), "actual pointer target clipped: {} {:?}", target.label, w.interact_rect);
        let pos = w.rect.center();
        self.event(egui::Event::PointerMoved(pos));
        // Native egui rows own their response; a Craft field may delegate
        // pointer input to its real text part. Check the Craft winner's
        // component owner as well as the legacy egui response, never a
        // geometry-only claim of a hit.
        let egui_hover = self.h.ctx.read_response(w.id).is_some_and(|r| r.hovered() && r.interact_rect.contains(pos));
        let craft_hover = pho_ui::runtime::pointer::hovers(&self.h.ctx, w.id);
        assert!(
            egui_hover || craft_hover,
            "actual pointer hover {}: egui={egui_hover}, craft={craft_hover}, at {:?}, widget {:?}, latest {:?}, pointer {:?}, layer {:?}",
            target.label,
            target.at_rect,
            w,
            self.h.ctx.widget_rect_last_pass(w.id),
            self.h.ctx.pointer_hover_pos(),
            self.h.ctx.layer_id_at(pos)
        );
        eprintln!(
            "VUX4_SEARCH_POINTER {}",
            json!({"label":target.label,"pos":[pos.x,pos.y],"egui_hover":egui_hover,"craft_owner_hover":craft_hover})
        );
        let mut native_click = false;
        for pressed in [true, false] {
            self.h.input_mut().events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            // Inspect the actual press/release frame, before an idle pass
            // clears the native response's click flag. The next frames
            // settle the result's caret and enabled focus owner.
            step(&mut self.h);
            let response = self.h.ctx.read_response(w.id);
            if !pressed {
                native_click = response.as_ref().is_some_and(|r| r.clicked_by(egui::PointerButton::Primary));
            }
            let app = self.h.state();
            let editor_state_caret = app
                .editor_id
                .as_ref()
                .and_then(|(_, id)| egui::text_edit::TextEditState::load(&self.h.ctx, *id))
                .and_then(|state| state.cursor.char_range())
                .map(|range| usize::from(range.primary.index));
            eprintln!(
                "VUX4_SEARCH_POINTER_PHASE {}",
                json!({"label":target.label,"pressed":pressed,
                "clicked_by_primary":response.as_ref().map(|r|r.clicked_by(egui::PointerButton::Primary)),
                "button_down_on":response.as_ref().map(egui::Response::is_pointer_button_down_on),
                "actual_egui_focus":self.h.ctx.memory(|m|m.focused().map(|id|id.accesskit_id().0)),
                "target_at_id":target.id.0,
                "editor_focus_id":app.editor_id.as_ref().map(|(_,id)|id.accesskit_id().0),
                "active":app.session.active_document().map(|doc|doc.relative.as_str()),"cursor_char":app.cursor_char,"editor_state_caret":editor_state_caret})
            );
        }
        self.frames();
        native_click
    }
    fn query(&mut self) -> Target {
        self.target(egui::Role::TextInput, i18n::t("Find in project"))
    }
    fn query_value(&self) -> String {
        self.h.get_by_role_and_label(egui::Role::TextInput, i18n::t("Find in project")).accesskit_node().value().unwrap_or_default().to_string()
    }
    fn open(&mut self) -> Value {
        let rail = self.target(egui::Role::Tab, i18n::t("Project search"));
        self.pointer(&rail);
        assert!(self.h.state().show_left && self.h.state().side_tab == SideTab::Search);
        self.focus_observation(egui::Role::TextInput, i18n::t("Find in project"))
    }
    fn toggle(&mut self, label: &'static str, expected: bool, by_pointer: bool) {
        let control = self.target(egui::Role::CheckBox, i18n::t(label));
        assert_eq!(control.toggled, Some(if expected { egui::accesskit::Toggled::False } else { egui::accesskit::Toggled::True }));
        if by_pointer {
            self.pointer(&control);
        } else {
            self.at(&control, egui::accesskit::Action::Click);
        }
        assert_eq!(
            self.target(egui::Role::CheckBox, i18n::t(label)).toggled,
            Some(if expected { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False })
        );
    }
    fn set_query(&mut self, text: &str) {
        let q = self.query();
        self.pointer(&q);
        assert!(self.query().live_focus(), "query lacks actual keyboard focus after pointer");
        self.key(egui::Key::End);
        let len = self.query_value().chars().count();
        for _ in 0..len {
            self.key(egui::Key::Backspace);
        }
        assert_eq!(self.query_value(), "");
        if !text.is_empty() {
            self.event(egui::Event::Text(text.to_owned()));
        }
        assert_eq!(self.query_value(), text);
    }
    fn has(&self, label: &str) -> bool {
        self.h.query_by_label(label).is_some()
    }
    fn submit(&mut self, keyboard: bool, count: usize, query: &str) -> bool {
        if keyboard {
            let q = self.query();
            if !q.live_focus() {
                self.pointer(&q);
            }
            assert!(self.query().live_focus(), "query must own actual focus before Enter");
            self.key(egui::Key::Enter);
        } else {
            let button = self.target(egui::Role::Button, i18n::t("Search"));
            self.pointer(&button);
        }
        // The initial input helper steps multiple frames; this only samples
        // actual post-input polling, not every submission frame. Fast jobs
        // need not still expose Cancel. Do not inject a pending state.
        let label = status(count, query);
        let mut pending = false;
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            pending |= self.h.query_by_role_and_label(egui::Role::Button, i18n::t("Cancel search")).is_some();
            if self.has(&label) {
                break;
            }
            assert!(Instant::now() < deadline, "literal search did not publish expected {label:?}");
            step(&mut self.h);
            std::thread::sleep(Duration::from_millis(4));
        }
        self.frames();
        assert!(self.has(&label));
        pending
    }
    fn unicode(&mut self) -> bool {
        self.toggle("Match case (Aa)", false, true);
        self.toggle("Whole word", true, false);
        self.set_query("k");
        self.submit(true, 3, "k")
    }
    fn assert_unicode(&mut self) {
        self.named(&header_label(Path::new("main.tex"), 2));
        self.named(&header_label(&other_path(), 1));
        for name in unicode_hits() {
            let r = self.target(egui::Role::ListItem, &name);
            assert!(!r.disabled);
        }
    }
    fn active(&self, path: &Path, offset: usize, dirty: bool) {
        let app = self.h.state();
        let doc = app.session.active_document().unwrap();
        assert!(doc.path.ends_with(path) && doc.dirty == dirty);
        assert_eq!(app.cursor_char, offset);
    }
    fn pointer_result(&mut self, target: &Target, path: &Path, expected_offset: usize, dirty: bool) -> Value {
        // Record actual native activation and stored/live editor identity.
        // The R0 historical manifest retains its measured negative outcome;
        // the R1 regression below additionally requires synchronized focus.
        assert!(self.pointer(target), "result row did not receive an actual primary click");
        let app = self.h.state();
        let doc = app.session.active_document().unwrap();
        assert!(doc.path.ends_with(path) && doc.dirty == dirty);
        let (editor_path, editor_id) = app.editor_id.as_ref().unwrap();
        assert_eq!(editor_path, &doc.path);
        let stored = egui::text_edit::TextEditState::load(&self.h.ctx, *editor_id).unwrap().cursor.char_range().unwrap().primary.index;
        let stored = usize::from(stored);
        assert_eq!(stored, expected_offset, "actual navigation must preserve exact target caret");
        let live = self.h.ctx.memory(|m| m.focused());
        let focused = live == Some(*editor_id);
        json!({"actual_primary_click":true,"path":doc.relative,"expected_offset":expected_offset,"stored_editor_caret":stored,
            "reported_cursor_char":app.cursor_char,"editor_focus":focused,"actual_egui_focus_id":live.map(|id|id.accesskit_id().0),
            "editor_id":editor_id.accesskit_id().0,"cursor_focus_synchronized":focused && app.cursor_char==expected_offset})
    }
    fn assert_pointer_handoff(&mut self, target: &Target, path: &Path, expected_offset: usize, dirty: bool) -> Value {
        let record = self.pointer_result(target, path, expected_offset, dirty);
        assert_eq!(record["cursor_focus_synchronized"], json!(true), "Search pointer handoff: {record}");
        let app = self.h.state();
        let doc = app.session.active_document().unwrap();
        assert_eq!(app.cursor, crate::line_col(&doc.text, expected_offset));
        assert!(app.selection.is_none(), "Search result must leave only the target caret");
        let editor_id = app.editor_id.as_ref().unwrap().1;
        let range = egui::text_edit::TextEditState::load(&self.h.ctx, editor_id).unwrap().cursor.char_range().unwrap();
        assert_eq!(usize::from(range.primary.index), expected_offset);
        assert_eq!(usize::from(range.secondary.index), expected_offset);
        let source_label = i18n::tf("Source of {file}", &[("file", &doc.relative)]);
        let source = self.named(&source_label);
        assert!(matches!(source.role, egui::Role::TextInput | egui::Role::MultilineTextInput));
        assert_eq!(source.id, editor_id.accesskit_id());
        assert!(source.focused && source.egui_focused == Some(true), "actual source AT and egui focus must agree");
        record
    }

    fn passive_click_away(&mut self, status_label: &str) {
        // A later real click on a nonfocusable painted status label must
        // surrender editor focus, not merely be superseded by a new focusable
        // control. This detects leaving the per-widget Never override set.
        assert_eq!(self.h.ctx.options(|options| options.input_options.surrender_focus_on), egui::SurrenderFocusOn::Clicks);
        assert!(self.h.ctx.memory(|memory| memory.focused()).is_some());
        let label = self.target(egui::Role::Label, status_label);
        let w = label.widget();
        assert!(label.full(self.h.ctx.content_rect()) == Some(true) && !w.sense.is_focusable());
        let pos = w.rect.center();
        self.event(egui::Event::PointerMoved(pos));
        assert!(self.h.ctx.read_response(w.id).is_some_and(|r| r.hovered() && r.interact_rect.contains(pos)));
        for pressed in [true, false] {
            self.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        assert!(self.h.ctx.memory(|memory| memory.focused()).is_none(), "normal later click-away must release editor focus");
    }

    fn focus_result(&mut self, label: &str) -> Value {
        let row = self.target(egui::Role::ListItem, label);
        self.at(&row, egui::accesskit::Action::Focus);
        let row = self.target(egui::Role::ListItem, label);
        assert!(row.live_row_focus());
        row.record(self.h.ctx.content_rect())
    }
    fn reach_tail(&mut self, keyboard: bool) -> (Target, Value) {
        let first = tail_hit(1);
        let last = tail_hit(TAIL_COUNT);
        let initial = self.observed(Some(egui::Role::ListItem), &last);
        let screen = self.h.ctx.content_rect();
        // A missing AT node or widget is an initial-access observation, not
        // proof of a clipped rectangle. Keep the real wheel/End path strict.
        let mut initial_record = json!({"matches":initial.len(),"nodes":initial.iter().map(|t|t.record(screen)).collect::<Vec<_>>()});
        assert!(initial.iter().all(|t| !t.hit(screen)), "long fixture unexpectedly starts with a full tail hit");
        if keyboard {
            self.focus_result(&first);
            self.key(egui::Key::End);
        } else {
            let first = self.target(egui::Role::ListItem, &first);
            assert!(first.hit(screen));
            self.event(egui::Event::PointerMoved(first.widget().rect.center()));
            for _ in 0..16 {
                let rows = self.observed(Some(egui::Role::ListItem), &last);
                if rows.len() == 1 && rows[0].hit(screen) {
                    break;
                }
                self.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., -240.),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                });
            }
        }
        // A full last-pass rectangle while the ScrollArea is still moving
        // is not proof of a usable pointer target. Let real wheel/End
        // scrolling and transient tooltip hover settle at the actual tail,
        // then obtain a fresh widget rectangle before moving the pointer.
        self.event(egui::Event::PointerGone);
        for _ in 0..6 {
            self.frames();
        }
        let mut tail = self.target(egui::Role::ListItem, &last);
        assert!(tail.hit(self.h.ctx.content_rect()), "real tail not scroll-reachable after settled scroll");
        // The real bottom-left toast intentionally covers the end of this
        // panel for a wall-clock lifetime. A clipped widget rect does not
        // include another area's z-order occlusion. Record the actual
        // obstruction and let it expire, without altering app toast state.
        let toast_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("pho-typeset-toast"));
        let center = tail.widget().rect.center();
        if self.h.ctx.layer_id_at(center) == Some(toast_layer) {
            let toast = self.h.state().toast.as_ref();
            initial_record["tail_toast_obstruction"] = json!({"layer":"pho-typeset-toast",
                "target":tail.record(self.h.ctx.content_rect()),"center":[center.x,center.y],
                "message":toast.map(|t|t.message.as_str()),"error":toast.map(|t|t.error),
                "age_ms":toast.map(|t|t.at.elapsed().as_millis())});
            let deadline = Instant::now() + Duration::from_secs(9);
            while self.h.ctx.layer_id_at(center) == Some(toast_layer) {
                assert!(Instant::now() < deadline, "actual toast did not expire over tail");
                std::thread::sleep(Duration::from_millis(40));
                step(&mut self.h);
            }
            initial_record["tail_toast_obstruction"]["expired_without_state_override"] = json!(true);
            tail = self.target(egui::Role::ListItem, &last);
            assert!(tail.hit(self.h.ctx.content_rect()), "real tail not scroll-reachable after observed toast expiry");
        } else {
            initial_record["tail_toast_obstruction"] = Value::Null;
        }
        if keyboard {
            assert!(tail.live_row_focus(), "End must focus actual visible tail");
        }
        (tail, initial_record)
    }
}

// Inspect actual text shapes. Elided result preview is an observation, not
// an assurance that the full accessible name paints. Full glyph bounds must
// be checked against both the live row and the actual shape clip.
fn paint(h: &Harness<'_, PhoTypesetApp>, target: &Target, display: &str) -> Value {
    fn visit(shape: &egui::Shape, clip: egui::Rect, target: egui::Rect, display: &str, out: &mut Vec<Value>) {
        match shape {
            egui::Shape::Text(t) => {
                let rect = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                if t.galley.text() == display && target.expand(1.).contains(rect.center()) {
                    out.push(json!({"glyph_bounds":rect_value(rect),"clip":rect_value(clip),"elided":t.galley.elided,
                        "inside_row":target.expand(0.5).contains_rect(rect),"inside_clip":clip.expand(0.5).contains_rect(rect)}));
                }
            }
            egui::Shape::Vec(shapes) => {
                for s in shapes {
                    visit(s, clip, target, display, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let region = target.w.map(|w| (w.rect, "widget")).or_else(|| target.at_rect.map(|r| (r, "accesskit")));
    if let Some((rect, _)) = region {
        for s in &h.output().shapes {
            visit(&s.shape, s.clip_rect, rect, display, &mut out);
        }
    }
    json!({"display":display,"region_source":region.map(|(_,source)|source),"actual_painted_matches":out,
        "matching_text_paint_observed":region.map(|_|!out.is_empty())})
}
fn measured(h: &mut SearchHarness, role: Option<egui::Role>, label: &str, display: Option<&str>, expected_disabled: Option<bool>) -> Value {
    let nodes = h.observed(role, label);
    let screen = h.h.ctx.content_rect();
    let mut matches = Vec::new();
    for t in nodes {
        let mut r = t.record(screen);
        r["paint"] = display.map_or(Value::Null, |text| paint(&h.h, &t, text));
        r["expected_disabled"] = json!(expected_disabled);
        matches.push(r);
    }
    // R0 geometry must not turn an absent/ambiguous AT node into success or
    // a fabricated clip. Actual input paths independently assert real hits.
    json!({"expected_label":label,"expected_role":role.map(|r|format!("{r:?}")),
        "observation":match matches.len(){0=>"accesskit-absent",1=>"unique-accesskit",_=>"ambiguous-accesskit"},
        "matches":matches})
}
fn geometry(h: &mut SearchHarness, case: Case, view: View, opened_focus: Value, pending_seen: bool, initial_tail: Option<Value>) -> Value {
    let screen = h.h.ctx.content_rect();
    let no_project = view == View::NoProject;
    let query = {
        let mut queries = h.h.query_all_by_role_and_label(egui::Role::TextInput, i18n::t("Find in project"));
        let first = queries.next().and_then(|node| node.accesskit_node().value());
        if queries.next().is_none() { first } else { None }
    };
    let mut items = Vec::new();
    let display = query.as_ref().map(|q| if q.is_empty() { i18n::t("Search project") } else { q.as_str() });
    items.push(measured(h, Some(egui::Role::TextInput), i18n::t("Find in project"), display, Some(no_project)));
    for name in ["Match case (Aa)", "Whole word"] {
        items.push(measured(h, Some(egui::Role::CheckBox), i18n::t(name), Some(i18n::t(name)), Some(no_project)));
    }
    let expected_disabled = query.as_ref().map(|query| no_project || query.is_empty());
    items.push(measured(h, Some(egui::Role::Button), i18n::t("Search"), Some(i18n::t("Search")), expected_disabled));
    items.push(measured(h, Some(egui::Role::Button), i18n::t("Hide panel"), None, Some(false)));
    items.push(measured(h, Some(egui::Role::Tab), i18n::t("Project search"), None, Some(false)));
    let stat = match view {
        View::Idle => i18n::t("Search source files and unsaved edits in this project.").to_owned(),
        View::NoProject => i18n::t("Open a project to search its source files.").to_owned(),
        View::NoResults => status(0, ABSENT),
        View::Populated => status(3, "k"),
        View::LongTail => status(TAIL_COUNT, NEEDLE),
    };
    items.push(measured(h, Some(egui::Role::Label), &stat, Some(&stat), None));
    if view == View::NoResults {
        for name in ["No matches", "No matches were returned for these search options."] {
            items.push(measured(h, Some(egui::Role::Label), i18n::t(name), Some(i18n::t(name)), None));
        }
    } else if view == View::Populated {
        for (path, count) in [(PathBuf::from("main.tex"), 2), (other_path(), 1)] {
            let label = header_label(&path, count);
            let display = format!("{} ({count})", path.display());
            items.push(measured(h, Some(egui::Role::Label), &label, Some(&display), None));
        }
        for (label, display) in unicode_hits().into_iter().zip(["1:3  đ K k kk", "1:5  đ K k kk", "1:1  k"]) {
            items.push(measured(h, Some(egui::Role::ListItem), &label, Some(display), Some(false)));
        }
    } else if view == View::LongTail {
        items.push(measured(
            h,
            Some(egui::Role::Label),
            &header_label(&tail_path(), TAIL_COUNT),
            Some(&format!("{} ({TAIL_COUNT})", tail_path().display())),
            None,
        ));
        for n in 1..=TAIL_COUNT {
            items.push(measured(h, Some(egui::Role::ListItem), &tail_hit(n), Some(&format!("{n}:1  {}", tail_line(n))), Some(false)));
        }
    }
    assert!(h.h.state().show_left && h.h.state().side_tab == SideTab::Search);
    json!({"case":case.metadata(),"view":view.name(),"controls":items,"query":query,"opening_query_focus":opened_focus,
        "post_input_pending_poll_seen":pending_seen,"tail_before_scroll":initial_tail,
        "pdf_freshness":format!("{:?}",h.h.state().pdf_freshness),"display_generation":h.h.state().pdf.display_generation(),
        "configured_pane_radius_token":theme::radius::PANE,"configured_pane_gap_token":theme::size::UNIT,"viewport":rect_value(screen),
        "source_and_disk_invariants_checked":true})
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Idle,
    NoResults,
    Populated,
    LongTail,
    NoProject,
}
impl View {
    const COMPACT: [Self; 5] = [Self::Idle, Self::NoResults, Self::Populated, Self::LongTail, Self::NoProject];
    fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::NoResults => "no-results",
            Self::Populated => "unicode-dirty-grouped",
            Self::LongTail => "long-scroll-tail",
            Self::NoProject => "no-project",
        }
    }
}
fn setup(h: &mut SearchHarness, view: View) -> (Value, bool, Option<Value>) {
    let focused = h.open();
    let mut pending = false;
    let mut initial_tail = None;
    match view {
        View::Idle | View::NoProject => {}
        View::NoResults => {
            h.set_query(ABSENT);
            pending = h.submit(false, 0, ABSENT);
        }
        View::Populated => pending = h.unicode(),
        View::LongTail => {
            h.set_query(NEEDLE);
            pending = h.submit(false, TAIL_COUNT, NEEDLE);
            let observation = h.reach_tail(true).1;
            assert!(observation["tail_toast_obstruction"].is_null(), "R2: no false dirty warning may obstruct the unchanged fixture tail");
            initial_tail = Some(observation);
        }
    }
    (focused, pending, initial_tail)
}

#[test]
fn vux4_search_r0_populated_geometry() {
    let mut matrix = cases(&COMPACT, &[100, 125, 150]);
    matrix.extend(cases(&[(1920, 1080)], &[100]));
    assert_eq!(matrix.len(), 28);
    for case in matrix {
        let fixture = SearchFixture::new();
        let mut h = SearchHarness::new(case, &fixture, false, false);
        let proof = Proof::new(h.h.state());
        let (focus, pending, initial_tail) = setup(&mut h, View::Populated);
        fixture.unchanged(h.h.state(), &proof);
        let record = geometry(&mut h, case, View::Populated, focus, pending, initial_tail);
        fixture.unchanged(h.h.state(), &proof);
        eprintln!("VUX4_SEARCH_GEOMETRY {}", serde_json::to_string(&record).unwrap());
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn vux4_search_r0_actual_pointer_keyboard_and_invalidation() {
    let matrix = cases(&[(900, 600), (1920, 1080)], &[100]);
    assert_eq!(matrix.len(), 8);
    for case in matrix {
        let fixture = SearchFixture::new();
        let mut h = SearchHarness::new(case, &fixture, false, false);
        let proof = Proof::new(h.h.state());
        let (focus, mut pending, _) = setup(&mut h, View::Populated);
        h.assert_unicode();
        let [first, second, third] = unicode_hits();
        let mut keyboard_focus = vec![json!({"action":"AT Focus","row":h.focus_result(&first)})];
        for (direction, target) in [(egui::Key::ArrowDown, &second), (egui::Key::ArrowDown, &third), (egui::Key::ArrowUp, &second)] {
            h.key(direction);
            let row = h.target(egui::Role::ListItem, target);
            assert!(row.live_row_focus());
            keyboard_focus.push(json!({"action":format!("{direction:?}"),"row":row.record(h.h.ctx.content_rect())}));
        }
        h.activation(egui::Key::Enter, egui::Modifiers::NONE, Some("\n"));
        h.active(Path::new("main.tex"), 4, true);
        fixture.unchanged(h.h.state(), &proof);
        keyboard_focus.push(json!({"action":"AT Focus before Space","row":h.focus_result(&third)}));
        h.activation(egui::Key::Space, egui::Modifiers::NONE, Some(" "));
        h.active(&other_path(), 0, false);
        fixture.unchanged(h.h.state(), &proof);
        keyboard_focus.push(json!({"action":"AT Focus before Option-Space","row":h.focus_result(&first)}));
        h.activation(egui::Key::Space, egui::Modifiers::ALT, Some("\u{a0}"));
        h.active(Path::new("main.tex"), 2, true);
        fixture.unchanged(h.h.state(), &proof);
        let row = h.target(egui::Role::ListItem, &second);
        // This current regression now requires synchronization on all eight
        // routes; the exact original negative R0 source and manifest are
        // retained on the historical R0 commit, not rewritten as passing.
        let same_file_pointer = h.assert_pointer_handoff(&row, Path::new("main.tex"), 4, true);
        fixture.unchanged(h.h.state(), &proof);
        // Options invalidate the rendered report; explicit search is required.
        h.toggle("Whole word", false, true);
        assert!(!h.has(&status(3, "k")) && !h.has(&header_label(Path::new("main.tex"), 2)));
        pending |= h.submit(false, 5, "k");
        h.named(&header_label(Path::new("main.tex"), 4));
        h.toggle("Match case (Aa)", true, false);
        assert!(!h.has(&status(5, "k")));
        pending |= h.submit(false, 4, "k");
        h.named(&header_label(Path::new("main.tex"), 3));
        h.set_query(ABSENT);
        assert!(!h.has(&status(4, "k")) && !h.has(&header_label(Path::new("main.tex"), 3)));
        pending |= h.submit(true, 0, ABSENT);
        assert!(h.has(i18n::t("No matches")));
        let hide = h.target(egui::Role::Button, i18n::t("Hide panel"));
        h.pointer(&hide);
        assert!(!h.h.state().show_left);
        assert!(h.h.query_by_role_and_label(egui::Role::TextInput, i18n::t("Find in project")).is_none());
        let reopened_focus = h.open();
        assert_eq!(h.query_value(), ABSENT);
        assert!(h.has(&status(0, ABSENT)));
        h.set_query(NEEDLE);
        assert!(!h.has(&status(0, ABSENT)));
        pending |= h.submit(false, TAIL_COUNT, NEEDLE);
        let (tail, initial_tail) = h.reach_tail(false);
        assert!(initial_tail["tail_toast_obstruction"].is_null(), "R2: no false dirty warning may obstruct the unchanged fixture tail");
        let offset = (1..TAIL_COUNT).map(|n| tail_line(n).chars().count() + 1).sum();
        let tail_pointer = h.assert_pointer_handoff(&tail, &tail_path(), offset, false);
        fixture.unchanged(h.h.state(), &proof);
        eprintln!(
            "VUX4_SEARCH_FLOW {}",
            json!({"case":case.metadata(),"open_focus":focus,"reopen_focus":reopened_focus,"post_input_pending_poll_seen":pending,
            "keyboard_focus_path":keyboard_focus,"unicode_arrows_enter_space_alt_space_no_leak":true,"same_file_pointer_result":same_file_pointer,"toggle_query_invalidation":true,"close_reopen_retained_query":true,
            "tail_before_scroll":initial_tail,"physical_wheel_tail_and_open":tail_pointer,"source_and_disk_invariants":true})
        );
    }
    // Actual no-project editor path is independently disabled (no project opened).
    for (language, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let case = Case { width: 900, height: 600, percent: 125, language, theme };
        let fixture = SearchFixture::new();
        let mut h = SearchHarness::new(case, &fixture, true, false);
        let proof = Proof::new(h.h.state());
        let (focus, pending, initial_tail) = setup(&mut h, View::NoProject);
        for (role, label) in [
            (egui::Role::TextInput, "Find in project"),
            (egui::Role::CheckBox, "Match case (Aa)"),
            (egui::Role::CheckBox, "Whole word"),
            (egui::Role::Button, "Search"),
        ] {
            let observed = h.observed(Some(role), i18n::t(label));
            assert_eq!(observed.len(), 1, "no-project disabled route must have a unique AT control");
            assert!(observed[0].disabled, "no-project route must be disabled: {label}");
        }
        assert!(h.has(i18n::t("Open a project to search its source files.")));
        let record = geometry(&mut h, case, View::NoProject, focus, pending, initial_tail);
        fixture.unchanged(h.h.state(), &proof);
        eprintln!("VUX4_SEARCH_DISABLED {}", record);
    }
    assert!(i18n::set_language("en"));
}

// FP2: interact with the real project-search panel; not native screen-reader/IME acceptance.
#[test]
fn fp2_project_regex_keyboard_accesskit_and_literal_restore() {
    for (width, height, language, theme) in [(900, 600, "vi", egui::Theme::Dark), (1366, 768, "en", egui::Theme::Light)] {
        let case = Case { width, height, percent: 100, language, theme };
        let fixture = SearchFixture::new();
        let mut h = SearchHarness::new(case, &fixture, false, false);
        let proof = Proof::new(h.h.state());
        h.open();
        h.toggle("Whole word", true, true);
        let regex = h.target(egui::Role::CheckBox, i18n::t("Regular expression (.*)"));
        assert!(regex.hit(h.h.ctx.content_rect()));
        if width == 900 {
            h.at(&regex, egui::accesskit::Action::Focus);
            h.key(egui::Key::Space);
        } else {
            h.toggle("Regular expression (.*)", true, false);
        }
        assert_eq!(h.target(egui::Role::CheckBox, i18n::t("Regular expression (.*)")).toggled, Some(egui::accesskit::Toggled::True));
        assert!(h.target(egui::Role::CheckBox, i18n::t("Whole word")).disabled);
        assert!(h.has(i18n::t("Regex finds text within each line. Empty matches are skipped.")));
        h.set_query("^đ");
        h.submit(true, 1, "^đ");
        let generation = h.h.state().project_search.displayed_generation().unwrap();
        let first = hit_label(Path::new("main.tex"), 1, 1, DIRTY_INSERT);
        h.focus_result(&first);
        h.activation(egui::Key::Space, egui::Modifiers::ALT, Some("\u{a0}"));
        h.active(Path::new("main.tex"), 0, true);
        fixture.unchanged(h.h.state(), &proof);
        h.set_query("[");
        assert!(!h.has(&first));
        assert!(
            matches!(
                h.h.state_mut().session.execute("project.search.open", &json!({"file":"main.tex","line":1,"column":1,"generation":generation})),
                Err(pho_typeset_engine::EngineError::StaleSearchResult)
            ),
            "idle query edit must also withdraw the engine receipt"
        );
        h.key(egui::Key::Enter);
        let deadline = Instant::now() + Duration::from_secs(8);
        while !h.has(i18n::t("Invalid search pattern. Edit it and search again.")) {
            assert!(Instant::now() < deadline, "no pattern error on the actual project search panel");
            h.frames();
            std::thread::sleep(Duration::from_millis(3));
        }
        assert!(!h.has(i18n::t("No matches")));
        h.toggle("Regular expression (.*)", false, true);
        assert!(!h.has(i18n::t("Invalid search pattern. Edit it and search again.")));
        let word = h.target(egui::Role::CheckBox, i18n::t("Whole word"));
        assert!(!word.disabled);
        assert_eq!(word.toggled, Some(egui::accesskit::Toggled::True));
        h.submit(true, 0, "[");
        fixture.unchanged(h.h.state(), &proof);
        let mut absent = SearchHarness::new(case, &fixture, true, false);
        absent.open();
        assert!(absent.target(egui::Role::CheckBox, i18n::t("Regular expression (.*)")).disabled);
    }
    assert!(i18n::set_language("en"));
}

/// R1: both actual Code backends (default LineEditor and fallback TextEdit),
/// same-file and cross-file primary clicks, then real ordinary click-away.
/// No source input/save, synthetic state injection, or warning workaround.
#[test]
fn vux4_search_r1_pointer_focus_handoff_and_click_away() {
    let matrix = cases(&[(900, 600), (1920, 1080)], &[100]);
    assert_eq!(matrix.len(), 8);
    for case in matrix {
        for line_editor in [true, false] {
            let fixture = SearchFixture::new();
            let mut h = SearchHarness::new_with_backend(case, &fixture, false, false, line_editor);
            let proof = Proof::new(h.h.state());
            let _ = setup(&mut h, View::Populated);
            h.assert_unicode();
            let [first, second, third] = unicode_hits();
            let _ = h.focus_result(&first);
            h.activation(egui::Key::Enter, egui::Modifiers::NONE, Some("\n"));
            h.active(Path::new("main.tex"), 2, true);
            fixture.unchanged(h.h.state(), &proof);
            let row = h.target(egui::Role::ListItem, &second);
            let same = h.assert_pointer_handoff(&row, Path::new("main.tex"), 4, true);
            fixture.unchanged(h.h.state(), &proof);
            h.passive_click_away(&status(3, "k"));
            fixture.unchanged(h.h.state(), &proof);
            let row = h.target(egui::Role::ListItem, &third);
            let cross = h.assert_pointer_handoff(&row, &other_path(), 0, false);
            fixture.unchanged(h.h.state(), &proof);
            h.passive_click_away(&status(3, "k"));
            let query = h.query();
            h.pointer(&query);
            assert!(h.query().live_focus(), "a subsequent real query click must own focus");
            assert_eq!(h.query_value(), "k");
            fixture.unchanged(h.h.state(), &proof);
            eprintln!(
                "VUX4 SEARCH R1 {}",
                json!({"case":case.metadata(),"backend":if line_editor {"LineEditor"} else {"TextEdit"},
                "same_file":same,"cross_file":cross,"later_nonfocusable_click_away":2,"query_focus_restored":true,"source_disk_pdf_invariants":true})
            );
        }
    }
    assert!(i18n::set_language("en"));
}

fn private_search_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX4_SEARCH_PICTURES").expect("provide fresh ignored target/vux4-search-* directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let meta = fs::symlink_metadata(&out).unwrap();
    assert!(meta.is_dir());
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux4-search-"));
    assert!(fs::read_dir(&out).unwrap().next().is_none());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(meta.permissions().mode() & 0o077, 0);
    }
    out
}
#[test]
#[ignore = "writes VUX-4 Search R0 synthetic evidence in fresh private ignored directory"]
fn vux4_search_r0_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_search_output();
    let mut matrix = Vec::new();
    for view in View::COMPACT {
        matrix.extend(cases(&[(900, 600)], &[100]).into_iter().map(|c| (view, c)));
    }
    matrix.extend(cases(&[(1920, 1080)], &[100]).into_iter().map(|c| (View::Populated, c)));
    matrix.extend(cases(&[(900, 600)], &[125, 150]).into_iter().map(|c| (View::Populated, c)));
    assert_eq!(matrix.len(), 32);
    write_json(
        &out.join("plan.json"),
        &json!(
            matrix
                .iter()
                .map(|(view, case)| json!({"case":case.metadata(),"view":view.name(),"name":format!("search-{}-{}",view.name(),case.name())}))
                .collect::<Vec<_>>()
        ),
    );
    let fixture = SearchFixture::new();
    for (path, bytes) in &fixture.files {
        let name = format!("fixture-{}", path.to_string_lossy().replace(['/', '\\'], "-"));
        let mut f = fs::OpenOptions::new().create_new(true).write(true).open(out.join(name)).unwrap();
        f.write_all(bytes).unwrap();
    }
    let mut dirty = fs::OpenOptions::new().create_new(true).write(true).open(out.join("fixture-dirty-main.txt")).unwrap();
    dirty.write_all(dirty_main().as_bytes()).unwrap();
    drop(dirty);
    drop(fixture);
    let _gpu = crate::snapshots::gpu_lock();
    for (view, case) in matrix {
        let start = Instant::now();
        let fixture = SearchFixture::new();
        let mut h = SearchHarness::new(case, &fixture, view == View::NoProject, true);
        let proof = Proof::new(h.h.state());
        let (focus, pending, initial_tail) = setup(&mut h, view);
        h.event(egui::Event::PointerGone);
        fixture.unchanged(h.h.state(), &proof);
        let mut record = geometry(&mut h, case, view, focus, pending, initial_tail);
        let image = crate::snapshots::render(&mut h.h).expect("actual renderer required");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        let name = format!("search-{}-{}", view.name(), case.name());
        let mut f = fs::OpenOptions::new().create_new(true).write(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut f, image::ImageFormat::Png).unwrap();
        f.flush().unwrap();
        fixture.unchanged(h.h.state(), &proof);
        record["elapsed_ms"] = json!(start.elapsed().as_millis());
        write_json(&out.join(format!("{name}.json")), &record);
        eprintln!("VUX4 Search capture PASS {name} {}x{}", image.width(), image.height());
    }
    assert!(i18n::set_language("en"));
}
