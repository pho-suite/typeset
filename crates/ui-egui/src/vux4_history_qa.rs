//! VUX-4 History R0: real History screen, synthetic local saved versions,
//! checked current sample, and read-only UI interactions. No runtime change,
//! source save, restore confirmation approval, compiler, native or user data.
use super::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const FIRST: &str = "First saved heading\nShared context\nOriginal results\n";
const MIDDLE: &str = "Milestone saved heading\nShared context\nReviewed results\n";
const THIRD: &str = "Third saved heading\nShared context\nFinal saved results\n";
const DIRTY_PREFIX: &str = "Unsaved current note\n";
const NEW_PATH: &str = "sections/extra-results.tex";
const NEW_TEXT: &str = "One-sided fixture note\nOnly this version contains this path.\n";
const LABEL: &str = "Milestone – Method and analysis review";

struct HistoryFixture {
    fixture: Fixture,
    versions: [String; 3],
}

impl HistoryFixture {
    fn new() -> (Self, PhoTypesetApp) {
        let mut fixture = Fixture::new();
        let main = fixture.project.join("main.tex");
        fs::write(&main, FIRST).unwrap();
        fixture.before.iter_mut().find(|(name, _)| name == "main.tex").unwrap().1 = FIRST.as_bytes().to_vec();
        let mut app = fixture.app();
        let capture =
            |app: &mut PhoTypesetApp| app.session.execute("history.capture", &json!({})).unwrap()["entry"]["id"].as_str().unwrap().to_owned();
        let oldest = capture(&mut app);
        fs::write(&main, MIDDLE).unwrap();
        let middle = capture(&mut app);
        app.session.execute("history.label", &json!({"id":middle,"label":LABEL})).unwrap();
        fs::write(&main, THIRD).unwrap();
        fs::write(fixture.project.join(NEW_PATH), NEW_TEXT).unwrap();
        let newest = capture(&mut app);
        fixture.before.iter_mut().find(|(name, _)| name == "main.tex").unwrap().1 = THIRD.as_bytes().to_vec();
        fixture.before.push((NEW_PATH.to_owned(), NEW_TEXT.as_bytes().to_vec()));
        let versions = [oldest, middle, newest];
        let entries = app.session.execute("history.list", &json!({})).unwrap();
        let entries = entries["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 3);
        for (entry, id) in entries.iter().zip(versions.iter().rev()) {
            assert_eq!(entry["id"].as_str(), Some(id.as_str()));
        }
        assert_eq!(entries[1]["label"].as_str(), Some(LABEL));
        for (id, source) in versions.iter().zip([FIRST, MIDDLE, THIRD]) {
            let files = app.session.history_snapshot_files(id).unwrap();
            assert!(files.iter().any(|(path, text)| path == Path::new("main.tex") && text == source));
            assert_eq!(files.iter().any(|(path, _)| path == Path::new(NEW_PATH)), id == &versions[2]);
        }
        // Reload only the known clean active source, then edit the buffer.
        // Neither the dirty buffer nor the newly created path is a restore.
        app.session.reload_clean_document(0).unwrap();
        assert_eq!(app.session.active_document().unwrap().text, THIRD);
        app.session.execute("file.insert", &json!({"offset":0,"text":DIRTY_PREFIX})).unwrap();
        app.activate_document();
        let active = app.session.active_document().unwrap();
        assert_eq!(active.text, format!("{DIRTY_PREFIX}{THIRD}"));
        assert!(active.dirty);
        app.editor_cursor = Some((active.path.clone(), 4));
        app.outline_revision = Some(app.session.revision());
        (Self { fixture, versions }, app)
    }
}

type SnapshotContents = Vec<(String, Vec<(PathBuf, String)>)>;

struct HistoryProof {
    revision: u64,
    active: PathBuf,
    text: String,
    caret: usize,
    cursor: (u32, u32),
    selection: Option<(PathBuf, usize, usize)>,
    entries: Value,
    snapshots: SnapshotContents,
    pdf_key: crate::editor::PdfCacheKey,
    pdf_generation: u64,
}

impl HistoryProof {
    fn new(h: &HistoryHarness, f: &HistoryFixture) -> Self {
        let app = h.raw.state();
        let doc = app.session.active_document().unwrap();
        assert!(doc.dirty && app.line_editor.is_some());
        let snapshots = f.versions.iter().map(|id| (id.clone(), app.session.history_snapshot_files(id).unwrap())).collect();
        assert_eq!(app.cursor_char, 4, "real editor caret did not settle");
        Self {
            revision: app.session.revision(),
            active: doc.path.clone(),
            text: doc.text.clone(),
            caret: app.cursor_char,
            cursor: app.cursor,
            selection: app.selection.clone(),
            entries: app.session.history_entries().unwrap(),
            snapshots,
            pdf_key: app.current_pdf_key().unwrap(),
            pdf_generation: app.pdf.display_generation(),
        }
    }

    /// Evidence metadata refers only to synthetic relative paths and
    /// exact local fixture bytes, not temp project roots or user data.
    fn metadata(&self, f: &HistoryFixture) -> Value {
        let digest = |bytes: &[u8]| json!({"sha256":pho_typeset_engine::review_exchange::source_digest(bytes),"bytes":bytes.len()});
        let disk_files = f.fixture.before.iter().map(|(name, bytes)| json!({"relative":name,"content":digest(bytes)})).collect::<Vec<_>>();
        let snapshots = self
            .snapshots
            .iter()
            .map(|(id, files)| {
                json!({
                    "id":id,
                    "files":files.iter().map(|(path,text)| {
                        assert!(!path.is_absolute());
                        json!({"relative":path,"content":digest(text.as_bytes())})
                    }).collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        json!({"versions":f.versions,"entries":self.entries["entries"],"snapshots":snapshots,"disk_files":disk_files,
            "dirty_buffer":digest(self.text.as_bytes()),"revision":self.revision,"caret":self.caret,"cursor":self.cursor,
            "pdf_fingerprint":self.pdf_key.fingerprint,"pdf_generation":self.pdf_generation})
    }

    fn unchanged(&self, h: &HistoryHarness, f: &HistoryFixture) {
        let app = h.raw.state();
        let doc = app.session.active_document().unwrap();
        assert_eq!((app.session.revision(), &doc.path, &doc.text, doc.dirty), (self.revision, &self.active, &self.text, true));
        assert_eq!(app.cursor_char, self.caret);
        assert_eq!(app.cursor, self.cursor);
        assert_eq!(app.selection, self.selection);
        assert_eq!(app.session.history_entries().unwrap(), self.entries);
        for (id, files) in &self.snapshots {
            assert_eq!(&app.session.history_snapshot_files(id).unwrap(), files, "snapshot changed");
        }
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!(app.pdf.display_generation(), self.pdf_generation);
        assert_eq!(app.current_pdf_key().as_ref(), Some(&self.pdf_key));
        assert!(app.pdf.reading_texture_ready_for_test() && app.pending_pdf_load.is_none());
        assert!(app.line_editor.is_some() && !app.editor_mode.is_visual() && !app.autosave && !app.build_on_save && !app.build_trusted);
        assert!(!app.session.status().is_running() && app.pending.is_none() && !app.quit_approved);
        for (name, bytes) in &f.fixture.before {
            assert_eq!(&fs::read(f.fixture.project.join(name)).unwrap(), bytes, "disk changed: {name}");
        }
        let mut actual = Vec::new();
        let mut dirs = vec![f.fixture.project.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_dir() {
                    dirs.push(entry.path());
                } else {
                    assert!(entry.file_type().unwrap().is_file());
                    actual.push(entry.path());
                }
            }
        }
        let mut expected: Vec<_> = f.fixture.before.iter().map(|(path, _)| f.fixture.project.join(path)).collect();
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected, "History navigation created/deleted a project file");
    }
}

#[derive(Clone, Debug)]
struct Item {
    label: String,
    value: Option<String>,
    role: egui::Role,
    node: egui::accesskit::NodeId,
    tree: egui::accesskit::TreeId,
    widget: egui::WidgetRect,
    part: Option<(pho_behavior::PartRef, [bool; 5])>,
    at_bounds: Option<egui::Rect>,
    disabled: bool,
    focused: bool,
}

fn rect_json(rect: egui::Rect) -> Value {
    if rect.is_finite() { json!([rect.left(), rect.top(), rect.right(), rect.bottom()]) } else { Value::Null }
}

impl Item {
    fn rect(&self) -> egui::Rect {
        if self.part.is_some() { self.at_bounds.expect("actual radio part target") } else { self.widget.rect }
    }

    fn full_geometry(&self, viewport: egui::Rect) -> bool {
        let r = self.rect();
        r.is_positive()
            && viewport.expand(0.5).contains_rect(r)
            && self.widget.interact_rect.expand(0.5).contains_rect(r)
            && self.part.is_none_or(|(_, samples)| samples.into_iter().all(|hit| hit))
    }

    fn full_hit(&self, viewport: egui::Rect) -> bool {
        !self.disabled && self.widget.enabled && (self.part.is_some() || self.widget.sense.senses_click()) && self.full_geometry(viewport)
    }
}

/// Record actual text paint and clipping, not a string-width estimate.
/// A negative (e.g. truncated timeline caption) is an R0 observation,
/// not permission to report that the visible label has passed.
fn painted(output: &egui::FullOutput, text: &str, region: egui::Rect) -> Value {
    fn collect(shape: &egui::Shape, text: &str, region: egui::Rect, clip: egui::Rect, records: &mut Vec<Value>) {
        match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                let bounds = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());
                if bounds.intersects(region) {
                    let full = !shape.galley.elided && clip.expand(0.5).contains_rect(bounds) && region.expand(0.5).contains_rect(bounds);
                    records.push(json!({"bounds":rect_json(bounds), "clip":rect_json(clip), "elided":shape.galley.elided, "full_paint":full}));
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, text, region, clip, records);
                }
            }
            _ => {}
        }
    }
    let mut records = Vec::new();
    for shape in &output.shapes {
        collect(&shape.shape, text, region, shape.clip_rect, &mut records);
    }
    json!({"text":text,"matches":records,"full_paint":records.iter().any(|r| r["full_paint"]==true)})
}

struct HistoryHarness {
    raw: Harness<'static, PhoTypesetApp>,
    capture: Rc<Cell<bool>>,
    ids: Rc<RefCell<Vec<Id>>>,
}

impl HistoryHarness {
    fn new(case: Case, app: PhoTypesetApp, raster: bool) -> Self {
        assert!(i18n::set_language(case.language));
        let ctx = crate::snapshots::context();
        crate::window_chrome::configure_for_test(&ctx, true, false);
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
            app,
        );
        let viewport = raw.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        viewport.native_pixels_per_point = Some(case.scale());
        viewport.maximized = Some(false);
        viewport.minimized = Some(false);
        viewport.fullscreen = Some(false);
        viewport.focused = Some(true);
        viewport.monitor_size = Some(vec2(2560.0, 1440.0));
        settled(&mut raw, case);
        Self { raw, capture, ids }
    }

    fn frames(&mut self) {
        for _ in 0..4 {
            step(&mut self.raw);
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

    fn collect(&mut self) -> Vec<Item> {
        self.capture.set(true);
        step(&mut self.raw);
        self.capture.set(false);
        let ids = self.ids.borrow();
        let scale = self.raw.ctx.pixels_per_point();
        let mut nodes = vec![self.raw.kittest_state().root()];
        let mut items = Vec::new();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children().collect::<Vec<_>>().into_iter().rev());
            let Some(label) = node.label() else { continue };
            let (at, tree) = node.locate();
            let at_bounds = node
                .bounding_box()
                .map(|r| egui::Rect::from_min_max(pos2(r.x0 as f32 / scale, r.y0 as f32 / scale), pos2(r.x1 as f32 / scale, r.y1 as f32 / scale)));
            let id = ids.iter().copied().find(|id| id.accesskit_id() == at).or_else(|| {
                self.raw.ctx.memory(|memory| {
                    memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == at).map(|candidate| candidate.id)
                })
            });
            let (widget, part) = if let Some(widget) = id.and_then(|id| self.raw.ctx.widget_rect_last_pass(id)) {
                (widget, None)
            } else if node.role() == egui::Role::RadioButton {
                // Native Craft Segmented radio parts have no egui widget
                // of their own. Match their actual sensing shape to the
                // retained AT subnode ID rather than inventing a widget.
                // Record owner clip and five actual hit samples separately.
                let Some(rect) = at_bounds.filter(|r| r.is_positive()) else { continue };
                let Some((owner, part)) = pho_ui::runtime::pointer::shapes_at(&self.raw.ctx, rect.center()).into_iter().find_map(|(owner, part)| {
                    part.filter(|p| pho_ui::runtime::access::sub_node_id(owner, *p).accesskit_id() == at).map(|p| (owner, p))
                }) else {
                    continue;
                };
                let Some(widget) = self.raw.ctx.widget_rect_last_pass(owner) else { continue };
                let sample = [
                    rect.center(),
                    pos2(rect.left() + 2.0, rect.center().y),
                    pos2(rect.right() - 2.0, rect.center().y),
                    pos2(rect.center().x, rect.top() + 2.0),
                    pos2(rect.center().x, rect.bottom() - 2.0),
                ]
                .map(|p| pho_ui::runtime::pointer::shapes_at(&self.raw.ctx, p).contains(&(owner, Some(part))));
                (widget, Some((part, sample)))
            } else {
                continue;
            };
            let widget = self.raw.ctx.layer_transform_to_global(widget.layer_id).map_or(widget, |transform| widget.transform(transform));
            items.push(Item {
                label,
                value: node.value(),
                role: node.role(),
                node: at,
                tree,
                widget,
                part,
                at_bounds,
                disabled: node.is_disabled(),
                focused: node.is_focused(),
            });
        }
        items
    }

    fn item(&mut self, role: egui::Role, label: &str) -> Item {
        let mut items = self.collect().into_iter().filter(|r| r.role == role && r.label == label);
        let item = items.next().unwrap_or_else(|| panic!("missing live {role:?} {label:?}; retained tree: {:?}", self.retained_roles()));
        assert!(items.next().is_none(), "ambiguous live {role:?} {label:?}");
        item
    }

    fn matching(&mut self, role: egui::Role, text: &str) -> Item {
        let mut items = self.collect().into_iter().filter(|r| r.role == role && r.label.contains(text));
        let item = items.next().unwrap_or_else(|| panic!("missing actual {role:?} containing {text:?}"));
        assert!(items.next().is_none(), "ambiguous {role:?} containing {text:?}");
        item
    }

    fn retained_roles(&self) -> Vec<(egui::Role, String)> {
        let mut nodes = vec![self.raw.kittest_state().root()];
        let mut roles = Vec::new();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children().collect::<Vec<_>>());
            if let Some(label) = node.label() {
                roles.push((node.role(), label));
            }
        }
        roles
    }

    fn labels_containing(&self, text: &str) -> Vec<String> {
        let mut nodes = vec![self.raw.kittest_state().root()];
        let mut found = Vec::new();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children().collect::<Vec<_>>());
            if let Some(label) = node.label().or_else(|| node.value()).filter(|label| label.contains(text)) {
                found.push(label);
            }
        }
        found
    }

    fn has_label(&self, text: &str) -> bool {
        !self.labels_containing(text).is_empty()
    }

    fn pointer(&mut self, item: &Item) {
        let screen = self.raw.ctx.content_rect();
        assert!(item.full_hit(screen), "actual target clipped: {item:?}");
        let pos = item.rect().center();
        self.event(egui::Event::PointerMoved(pos));
        if let Some((part, _)) = item.part {
            assert_eq!(pho_ui::runtime::pointer::active_part(&self.raw.ctx, item.widget.id), Some(part), "actual Craft radio hover winner");
        } else {
            let response = self.raw.ctx.read_response(item.widget.id).unwrap();
            assert!(response.hovered() && response.interact_rect.contains(pos), "actual hover failed: {item:?}");
        }
        for pressed in [true, false] {
            self.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            if pressed && let Some((part, _)) = item.part {
                assert_eq!(pho_ui::runtime::pointer::pressed_part(&self.raw.ctx, item.widget.id), Some(part), "actual Craft radio press winner");
            }
        }
    }

    fn tooltip_paint(&mut self, item: &Item, expected: &str) -> Value {
        let screen = self.raw.ctx.content_rect();
        assert!(item.part.is_none() && item.full_hit(screen));
        let pos = item.rect().center();
        self.event(egui::Event::PointerMoved(pos));
        assert!(self.raw.ctx.read_response(item.widget.id).is_some_and(|r| r.hovered()));
        let mut record = painted(self.raw.output(), expected, screen);
        // Genuine idle pointer/frames let the native tooltip delay elapse;
        // no fake tooltip or direct state manipulation. Negative paint
        // remains a measurement, not a pass.
        for _ in 0..100 {
            if record["full_paint"] == true {
                break;
            }
            step(&mut self.raw);
            record = painted(self.raw.output(), expected, screen);
        }
        self.event(egui::Event::PointerMoved(screen.center_top() + vec2(0.0, 1.0)));
        record
    }

    fn access(&mut self, item: &Item, action: egui::accesskit::Action) {
        self.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node: item.node,
            target_tree: item.tree,
            data: None,
        }));
    }

    fn pick(&mut self, item: &Item, pointer: bool) {
        assert!(!item.disabled);
        if pointer {
            self.pointer(item);
        } else {
            self.access(item, egui::accesskit::Action::Click);
        }
    }

    fn button(&mut self, source: &'static str, pointer: bool) {
        let item = self.item(egui::Role::Button, i18n::t(source));
        self.pick(&item, pointer);
    }

    fn radio(&mut self, source: &'static str, pointer: bool) {
        let item = self.item(egui::Role::RadioButton, i18n::t(source));
        self.pick(&item, pointer);
    }

    fn version(&mut self, number: usize) -> Item {
        self.matching(egui::Role::ListItem, &version_prefix(number))
    }

    fn open_history(&mut self) {
        self.button("History", true);
        assert!(self.raw.state().history_view.is_some());
        assert!(self.has_label(i18n::t("Compared files")));
    }

    fn enter_timeline(&mut self, item: &Item) {
        self.access(item, egui::accesskit::Action::Focus);
        assert_eq!(self.raw.ctx.memory(|m| m.focused()), Some(item.widget.id));
        let pos = self.raw.ctx.pointer_hover_pos();
        let event =
            |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        self.raw.input_mut().events.extend([event(true), egui::Event::Text("\n".into())]);
        self.frames();
        self.event(event(false));
        assert_eq!(self.raw.ctx.pointer_hover_pos(), pos);
    }

    fn header(&self, from: usize, to: Option<usize>) {
        let from = i18n::tf("From: {version}", &[("version", &version_prefix(from))]);
        let to = to.map_or_else(|| i18n::t("Current source").to_owned(), version_prefix);
        let to = i18n::tf("To: {version}", &[("version", &to)]);
        assert!(self.has_label(&from) && self.has_label(&to), "selected From/To identity not displayed");
    }

    fn restore_item(&mut self) -> Item {
        let prefix = i18n::tf("Restore To snapshot: {version}", &[("version", "")]);
        self.matching(egui::Role::Button, prefix.trim_end())
    }

    fn no_restore(&self) {
        let prefix = i18n::tf("Restore To snapshot: {version}", &[("version", "")]);
        // Check the full retained AT tree, independently of any matching
        // widget IDs or whether a stale/hidden control can be clicked.
        assert!(!self.retained_roles().iter().any(|(role, label)| *role == egui::Role::Button && label.contains(prefix.trim_end())));
    }
}

fn version_prefix(number: usize) -> String {
    i18n::tf("Version {number} · {time}", &[("number", &number.to_string()), ("time", "")]).trim_end().to_owned()
}

fn newest_pair(h: &mut HistoryHarness) {
    h.radio("From", true);
    let oldest = h.version(1);
    h.pointer(&oldest);
    h.radio("To", true);
    let newest = h.version(3);
    h.pointer(&newest);
    h.header(1, Some(3));
}

fn choose_labelled(h: &mut HistoryHarness) {
    let middle = h.version(2);
    h.radio("Labels", true);
    let filtered = h.version(2);
    assert!(filtered.label.contains(LABEL));
    h.header(1, Some(3));
    // Stored snapshot identity is not a transient AccessKit node ID.
    // The actual R0 can reallocate a row after filtering; record that
    // observation and ensure its now-retired target cannot select data.
    let changed = filtered.node != middle.node;
    if changed {
        h.access(&middle, egui::accesskit::Action::Click);
        h.header(1, Some(3));
    }
    eprintln!("VUX4 HISTORY FILTER identity_changed={changed} retired_target_inert={changed}");
    h.radio("To", true);
    let middle = h.version(2);
    h.pointer(&middle);
    h.header(1, Some(2));
}

fn choose_path(h: &mut HistoryHarness) {
    let label = format!("{} · {}", NEW_PATH, i18n::t("To only"));
    let row = h.item(egui::Role::ListItem, &label);
    h.pointer(&row);
    assert!(h.has_label(i18n::t("Only the To version contains this file. Its absence in From is not proof of creation.")));
    assert!(h.has_label("One-sided fixture note"));
}

fn display_label(item: &Item) -> String {
    let restore = i18n::tf("Restore To snapshot: {version}", &[("version", "")]);
    if item.role == egui::Role::Button && item.label.contains(restore.trim_end()) {
        i18n::t("Restore To snapshot").to_owned()
    } else if item.role == egui::Role::ListItem && item.label.starts_with("main.tex ·") {
        "main.tex".to_owned()
    } else if item.role == egui::Role::ListItem && item.label.starts_with(NEW_PATH) {
        "…/extra-results.tex".to_owned()
    } else if item.role == egui::Role::TextInput {
        item.value.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| item.label.clone())
    } else {
        item.label.clone()
    }
}

fn record_item(h: &HistoryHarness, item: &Item, paint_text: &str) -> Value {
    json!({"label":item.label, "role":format!("{:?}",item.role), "at_id":item.node.0,
      "owner_widget":rect_json(item.widget.rect), "owner_interaction_clip":rect_json(item.widget.interact_rect), "at_bounds":item.at_bounds.map(rect_json),"target_bounds":rect_json(item.rect()),
      "geometry_kind":if item.part.is_some() {"craft-part AT bounds + actual sensing samples inside owner clip"} else {"egui widget"},
      "part_hit_samples":item.part.map(|(_,samples)|samples),
      "full_geometry":item.full_geometry(h.raw.ctx.content_rect()), "full_hit":item.full_hit(h.raw.ctx.content_rect()),
      "disabled":item.disabled, "focused":item.focused, "paint":painted(h.raw.output(),paint_text,item.rect())})
}

fn populated_geometry(h: &mut HistoryHarness, case: Case) -> Value {
    h.header(2, Some(3));
    let items = h.collect();
    let mut records = Vec::new();
    for (role, key) in [
        (egui::Role::Button, "Back to editor"),
        (egui::Role::Button, "Snapshot now"),
        (egui::Role::Button, "Refresh"),
        (egui::Role::RadioButton, "All history"),
        (egui::Role::RadioButton, "Labels"),
        (egui::Role::RadioButton, "From"),
        (egui::Role::RadioButton, "To"),
        (egui::Role::Button, "Compare current source"),
        (egui::Role::Button, "Add label"),
    ] {
        let label = i18n::t(key);
        let found: Vec<_> = items.iter().filter(|r| r.role == role && r.label == label).collect();
        assert_eq!(found.len(), 1, "{} unique required History control {label:?}; retained tree {:?}", case.name(), h.retained_roles());
        records.push(record_item(h, found[0], label));
    }
    let restore_prefix = i18n::tf("Restore To snapshot: {version}", &[("version", "")]);
    let restore = items.iter().find(|r| r.role == egui::Role::Button && r.label.contains(restore_prefix.trim_end())).unwrap();
    records.push(record_item(h, restore, i18n::t("Restore To snapshot")));
    let timeline: Vec<_> = items.iter().filter(|r| r.role == egui::Role::ListItem && (1..=3).any(|n| r.label.contains(&version_prefix(n)))).collect();
    assert_eq!(timeline.len(), 3);
    for r in &timeline {
        records.push(record_item(h, r, &r.label));
    }
    let files: Vec<_> =
        items.iter().filter(|r| r.role == egui::Role::ListItem && (r.label.starts_with("main.tex ·") || r.label.starts_with(NEW_PATH))).collect();
    assert_eq!(files.len(), 2);
    for r in &files {
        let visible = if r.label.starts_with("main.tex") { "main.tex" } else { "…/extra-results.tex" };
        records.push(record_item(h, r, visible));
    }
    let content = h.raw.ctx.content_rect();
    let rows = |r: &[&Item]| r.iter().map(|item| item.widget.rect).reduce(|a, b| a.union(b)).map(rect_json);
    let diff = painted(h.raw.output(), "Shared context", content);
    let from_header = i18n::tf("From: {version}", &[("version", &version_prefix(2))]);
    let to_header = i18n::tf("To: {version}", &[("version", &version_prefix(3))]);
    let header: Vec<_> = [from_header.as_str(), to_header.as_str()]
        .into_iter()
        .map(|prefix| {
            let mut labels = h.labels_containing(prefix);
            let retained_nodes = labels.len();
            assert!(retained_nodes > 0, "actual History header {prefix}");
            labels.sort();
            labels.dedup();
            json!({"retained_at_nodes":retained_nodes,"paint":labels.iter().map(|label|painted(h.raw.output(),label,content)).collect::<Vec<_>>()})
        })
        .collect();
    assert!(h.has_label("Shared context"));
    // The exact content clip of rendered diff text is the actual scroll
    // viewport evidence. Side widths derive from observed row rects; no
    // invented footer exists on this History screen.
    json!({"case":case.metadata(),"content":rect_json(content),"controls":records,"file_rows_extent":rows(&files),
        "timeline_rows_extent":rows(&timeline),"diff_shared_text":diff,"header_paint":header,
        "timeline_last_row_to_content_bottom":content.bottom()-timeline.iter().map(|r|r.widget.rect.bottom()).fold(0.0_f32,f32::max),
        "footer":"no dedicated History footer in current implementation; report measured row/diff clipping only"})
}

#[test]
fn vux4_history_populated_geometry_baseline() {
    let mut matrix = cases(&COMPACT, &[100, 125, 150]);
    matrix.extend(cases(&[(1920, 1080)], &[100]));
    assert_eq!(matrix.len(), 28);
    for case in matrix {
        let (f, app) = HistoryFixture::new();
        let mut h = HistoryHarness::new(case, app, false);
        let proof = HistoryProof::new(&h, &f);
        h.open_history();
        let mut record = populated_geometry(&mut h, case);
        record["fixture"] = proof.metadata(&f);
        proof.unchanged(&h, &f);
        h.key(egui::Key::Escape);
        assert!(h.raw.state().history_view.is_none());
        proof.unchanged(&h, &f);
        eprintln!("VUX4 HISTORY GEOMETRY {record}");
    }
    assert!(i18n::set_language("en"));
}

fn cancel_label(h: &mut HistoryHarness, rename: bool, pointer: bool) {
    h.button(if rename { "Rename label" } else { "Add label" }, pointer);
    let field = h.item(egui::Role::TextInput, i18n::t("Label name"));
    h.access(&field, egui::accesskit::Action::Focus);
    h.event(egui::Event::Text(" temporary".into()));
    assert!(
        h.raw
            .get_by_role_and_label(egui::Role::TextInput, i18n::t("Label name"))
            .accesskit_node()
            .value()
            .is_some_and(|text| text.contains(" temporary"))
    );
    if pointer {
        h.button("Cancel", true);
    } else {
        // Keep the real focused-key probe. Some text-field paths claim
        // the first Escape before History sees it; this R0 records that
        // behavior rather than pretending the first key cancelled.
        h.key(egui::Key::Escape);
        assert!(h.raw.state().history_view.is_some(), "focused Escape unexpectedly left History");
        let first_cancel = h.raw.query_by_role_and_label(egui::Role::TextInput, i18n::t("Label name")).is_none();
        let second_cancel = if first_cancel {
            None
        } else {
            h.key(egui::Key::Escape);
            assert!(h.raw.state().history_view.is_some(), "second Escape left History with a live label draft");
            Some(h.raw.query_by_role_and_label(egui::Role::TextInput, i18n::t("Label name")).is_none())
        };
        let pointer_fallback = !first_cancel && second_cancel == Some(false);
        if pointer_fallback {
            h.button("Cancel", true);
        }
        eprintln!("VUX4 HISTORY LABEL_ESCAPE first_cancel={first_cancel} second_cancel={second_cancel:?} pointer_fallback={pointer_fallback}");
    }
    assert!(h.raw.state().history_view.is_some());
    assert!(h.raw.query_by_role_and_label(egui::Role::TextInput, i18n::t("Label name")).is_none());
}

fn cancel_restore(h: &mut HistoryHarness, f: &HistoryFixture) {
    let restore = h.restore_item();
    assert!(restore.label.contains(&version_prefix(2)));
    h.pointer(&restore);
    assert!(matches!(h.raw.state().pending.as_ref().map(|p| &p.confirmation),Some(Confirmation::RestoreHistory(id)) if id==&f.versions[1]));
    assert!(h.has_label(i18n::t("Restore history snapshot?")));
    h.button("Cancel", true);
    assert!(h.raw.state().pending.is_none() && h.raw.state().history_view.is_some());
}

#[test]
fn vux4_history_real_pointer_keyboard_compare_and_cancel() {
    let matrix = cases(&[(900, 600), (1920, 1080)], &[100]);
    assert_eq!(matrix.len(), 8);
    for case in matrix {
        let (f, app) = HistoryFixture::new();
        let mut h = HistoryHarness::new(case, app, false);
        let proof = HistoryProof::new(&h, &f);
        h.open_history();
        // Measure actual hover content for the abbreviated file and long
        // timeline row (stored ID and count are synthetic fixture facts).
        let timeline = h.version(2);
        let count = h.raw.state().session.history_snapshot_files(&f.versions[1]).unwrap().len().to_string();
        let tip = format!(
            "{}
{}
{}",
            timeline.label,
            i18n::tf("{count} files", &[("count", &count)]),
            f.versions[1]
        );
        let timeline_tip = h.tooltip_paint(&timeline, &tip);
        let file = h.item(egui::Role::ListItem, &format!("{} · {}", NEW_PATH, i18n::t("To only")));
        let file_tip = h.tooltip_paint(&file, &file.label);
        eprintln!("VUX4 HISTORY TOOLTIPS {}", json!({"case":case.metadata(),"timeline":timeline_tip,"file":file_tip}));
        let ids = [h.version(1).node, h.version(2).node, h.version(3).node];
        h.radio("From", true);
        let oldest = h.version(1);
        h.enter_timeline(&oldest);
        h.header(1, Some(3));
        assert!(h.has_label("First saved heading") && h.has_label("Third saved heading"));
        choose_labelled(&mut h);
        let filtered_id = h.version(2).node;
        h.button("Refresh", true);
        h.header(1, Some(2));
        let refreshed_id = h.version(2).node;
        // The exact To snapshot ID is checked in the confirmation below.
        // Do not silently mistake transient widget IDs for stored IDs.
        eprintln!("VUX4 HISTORY REFRESH row_identity_changed={}", refreshed_id != filtered_id);
        assert!(
            !h.collect()
                .iter()
                .any(|r| r.role == egui::Role::ListItem && (r.label.contains(&version_prefix(1)) || r.label.contains(&version_prefix(3))))
        );
        cancel_label(&mut h, true, true);
        proof.unchanged(&h, &f);
        cancel_restore(&mut h, &f);
        proof.unchanged(&h, &f);
        h.radio("All history", true);
        let current_ids = [h.version(1).node, h.version(2).node, h.version(3).node];
        assert!(current_ids[0] != current_ids[1] && current_ids[0] != current_ids[2] && current_ids[1] != current_ids[2]);
        eprintln!("VUX4 HISTORY UNFILTER row_identity_changed={}", current_ids != ids);
        h.radio("To", true);
        let newest = h.version(3);
        h.pointer(&newest);
        h.header(1, Some(3));
        cancel_label(&mut h, false, false);
        proof.unchanged(&h, &f);
        choose_path(&mut h);
        proof.unchanged(&h, &f);
        let main = h.item(egui::Role::ListItem, &format!("main.tex · {}", i18n::t("Edited")));
        h.pointer(&main);
        h.button("Compare current source", true);
        h.header(1, None);
        let sample = i18n::tf("Current sample: {count} unsaved source files", &[("count", "1")]);
        assert!(h.has_label(&sample) && h.has_label("Unsaved current note"));
        h.no_restore();
        h.button("Refresh current source", true);
        h.header(1, None);
        h.no_restore();
        assert!(h.has_label("Unsaved current note"));
        proof.unchanged(&h, &f);
        if case.width == 900 {
            h.button("Back to editor", true);
        } else {
            h.key(egui::Key::Escape);
        }
        assert!(h.raw.state().history_view.is_none());
        proof.unchanged(&h, &f);
        eprintln!("VUX4 HISTORY CONTROL_PROOF {}", json!({"case":case.metadata(),"fixture":proof.metadata(&f),"unchanged":true}));
        eprintln!("VUX4 HISTORY CONTROLS PASS {}", case.name());
    }
    assert!(i18n::set_language("en"));
}

/// R1 regression: use the actual routed Craft field, not a direct setter of
/// History's draft. A label draft is cancelled before any metadata write; the
/// next independent Escape must leave History by its existing Back route.
#[test]
fn vux4_history_focused_label_escape_cancel_then_back() {
    let matrix = cases(&[(900, 600), (1920, 1080)], &[100]);
    assert_eq!(matrix.len(), 8);
    for case in matrix {
        for (rename, modal) in [(false, false), (true, false), (false, true)] {
            let (f, app) = HistoryFixture::new();
            let mut h = HistoryHarness::new(case, app, false);
            let proof = HistoryProof::new(&h, &f);
            h.open_history();
            let (opener_name, from, to) = if rename {
                newest_pair(&mut h);
                choose_labelled(&mut h);
                ("Rename label", 1, 2)
            } else {
                ("Add label", 2, 3)
            };
            h.header(from, Some(to));
            // Exercise both a pointer and an AccessKit action entering the edit.
            h.button(opener_name, !rename);
            let field = h.item(egui::Role::TextInput, i18n::t("Label name"));
            h.access(&field, egui::accesskit::Action::Focus);
            h.event(egui::Event::Text(" temporary draft".into()));
            let draft = h.item(egui::Role::TextInput, i18n::t("Label name")).value.expect("actual label draft");
            assert!(draft.contains(" temporary draft"));
            assert!(h.raw.state().history_view.is_some());
            if modal {
                // The Restore confirmation owns Escape; the background label
                // edit must survive. Never approve Restore or type into it.
                let restore = h.restore_item();
                h.pointer(&restore);
                assert!(
                    matches!(h.raw.state().pending.as_ref().map(|p| &p.confirmation),Some(Confirmation::RestoreHistory(id)) if id==&f.versions[to-1])
                );
                assert!(h.has_label(i18n::t("Restore history snapshot?")));
                h.key(egui::Key::Escape);
                assert!(h.raw.state().pending.is_none() && h.raw.state().history_view.is_some());
                let field = h.item(egui::Role::TextInput, i18n::t("Label name"));
                assert_eq!(field.value.as_deref(), Some(draft.as_str()), "modal Escape changed the History label draft");
                h.access(&field, egui::accesskit::Action::Focus);
            }
            let field = h.item(egui::Role::TextInput, i18n::t("Label name"));
            assert_eq!(field.value.as_deref(), Some(draft.as_str()));
            assert!(field.focused, "the actual label field must own focus before Escape");
            h.key(egui::Key::Escape);
            assert!(h.raw.state().history_view.is_some(), "first label Escape must not leave History");
            assert!(!h.retained_roles().iter().any(|(role, label)| *role == egui::Role::TextInput && label == i18n::t("Label name")));
            h.header(from, Some(to));
            let opener = h.item(egui::Role::Button, i18n::t(opener_name));
            assert!(opener.focused && !opener.disabled, "the actual same-snapshot label opener must regain AT focus");
            assert_eq!(h.raw.ctx.memory(|memory| memory.focused()), Some(opener.widget.id));
            proof.unchanged(&h, &f);
            h.key(egui::Key::Escape);
            assert!(h.raw.state().history_view.is_none(), "second independent Escape must return to editor");
            proof.unchanged(&h, &f);
            eprintln!(
                "VUX4 HISTORY R1 PASS {} rename={rename} modal={modal} first_cancel=true opener_focus=true second_back=true unchanged=true",
                case.name()
            );
        }
    }
    assert!(i18n::set_language("en"));
}

#[derive(Clone, Copy, Debug)]
enum Picture {
    SavedDiff,
    FilteredLabelEdit,
    Current,
    PathOnly,
    RestoreConfirmation,
}

impl Picture {
    const ALL: [Self; 5] = [Self::SavedDiff, Self::FilteredLabelEdit, Self::Current, Self::PathOnly, Self::RestoreConfirmation];
    fn name(self) -> &'static str {
        match self {
            Self::SavedDiff => "saved-diff",
            Self::FilteredLabelEdit => "labels-edit",
            Self::Current => "dirty-current",
            Self::PathOnly => "path-only",
            Self::RestoreConfirmation => "restore-confirm-only",
        }
    }
    fn prepare(self, h: &mut HistoryHarness, f: &HistoryFixture) {
        match self {
            Self::SavedDiff => {}
            Self::FilteredLabelEdit => {
                newest_pair(h);
                choose_labelled(h);
                h.button("Rename label", true);
            }
            Self::Current => {
                h.button("Compare current source", true);
                h.header(2, None);
                h.no_restore();
                assert!(h.has_label("Unsaved current note"));
            }
            Self::PathOnly => {
                newest_pair(h);
                choose_path(h);
            }
            Self::RestoreConfirmation => {
                newest_pair(h);
                choose_labelled(h);
                let item = h.restore_item();
                h.pointer(&item);
                assert!(
                    matches!(h.raw.state().pending.as_ref().map(|p|&p.confirmation),Some(Confirmation::RestoreHistory(id)) if id==&f.versions[1])
                );
                assert!(h.has_label(i18n::t("Restore history snapshot?")));
            }
        }
    }
    fn dismiss(self, h: &mut HistoryHarness) {
        match self {
            Self::FilteredLabelEdit | Self::RestoreConfirmation => h.button("Cancel", true),
            _ => {}
        }
        assert!(h.raw.state().history_view.is_some() && h.raw.state().pending.is_none());
        h.key(egui::Key::Escape);
        assert!(h.raw.state().history_view.is_none());
    }
}

fn history_picture_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX4_HISTORY_PICTURES").expect("fresh private target/vux4-history-* output"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let info = fs::symlink_metadata(&out).unwrap();
    assert!(info.is_dir());
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux4-history-") && fs::read_dir(&out).unwrap().next().is_none());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(info.permissions().mode() & 0o077, 0);
    }
    out
}

#[test]
#[ignore = "writes actual synthetic History plates only to fresh private ignored output"]
fn vux4_history_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some() && std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = history_picture_output();
    let mut matrix = Vec::new();
    for picture in Picture::ALL {
        matrix.extend(cases(&[(900, 600)], &[100]).into_iter().map(|case| (picture, case)));
    }
    matrix.extend(cases(&[(1920, 1080)], &[100]).into_iter().map(|case| (Picture::SavedDiff, case)));
    matrix.extend(cases(&[(900, 600)], &[125, 150]).into_iter().map(|case| (Picture::SavedDiff, case)));
    assert_eq!(matrix.len(), 32);
    let name = |p: Picture, c: Case| format!("history-{}-{}", p.name(), c.name());
    write_json(
        &out.join("plan.json"),
        &json!(matrix.iter().map(|&(p, c)| json!({"name":name(p,c),"state":p.name(),"case":c.metadata()})).collect::<Vec<_>>()),
    );
    let mut pdf = fs::OpenOptions::new().write(true).create_new(true).open(out.join("fixture-main.pdf")).unwrap();
    pdf.write_all(&super::super::synthetic_text_preview_pdf("PHOTypesetSample")).unwrap();
    pdf.flush().unwrap();
    let _gpu = crate::snapshots::gpu_lock();
    for (picture, case) in matrix {
        let (f, app) = HistoryFixture::new();
        let mut h = HistoryHarness::new(case, app, true);
        let proof = HistoryProof::new(&h, &f);
        h.open_history();
        picture.prepare(&mut h, &f);
        let items = h.collect();
        let controls = items
            .iter()
            .filter(|r| matches!(r.role, egui::Role::Button | egui::Role::RadioButton | egui::Role::ListItem | egui::Role::TextInput))
            .map(|r| record_item(&h, r, &display_label(r)))
            .collect::<Vec<_>>();
        let image = crate::snapshots::render(&mut h.raw).expect("actual History renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        let name = name(picture, case);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        picture.dismiss(&mut h);
        proof.unchanged(&h, &f);
        write_json(
            &out.join(format!("{name}.json")),
            &json!({"name":name,"state":picture.name(),"case":case.metadata(),"controls":controls,"fixture":proof.metadata(&f),"source_disk_snapshots_unchanged":true}),
        );
        eprintln!("VUX4 HISTORY PICTURE PASS {name}");
    }
    assert!(i18n::set_language("en"));
}
