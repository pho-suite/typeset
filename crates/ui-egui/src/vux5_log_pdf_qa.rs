//! VUX-5 Log/PDF R0: actual idle app and cancel-only guarded routes on
//! private synthetic inputs. No compiler, session report injection, build
//! approval, export chooser, saves, provider or runtime/golden changes.
use super::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const FRESHNESS: &str = "This PDF was found on disk; compile to verify it matches the sources.";
const NO_DIAGNOSTICS: &str = "No diagnostics. Compile to check the document.";
const DIRTY_TEXT: &str = "Synthetic unsaved buffer only\n";
const DIRTY_MESSAGE: &str = "Some files have unsaved changes. Choose whether to save them before compiling.";
const EXPORT_MESSAGE: &str =
    "The preview did not come from a successful build in this session, or the sources changed after it. Export the file anyway?";

fn app(fixture: &Fixture, dirty: bool) -> PhoTypesetApp {
    let mut app = fixture.app();
    if dirty {
        app.session.execute("file.insert", &json!({"offset":0,"text":DIRTY_TEXT})).unwrap();
        app.activate_document();
        app.outline_revision = Some(app.session.revision());
    }
    let doc = app.session.active_document().unwrap();
    app.editor_cursor = Some((doc.path.clone(), 4));
    assert!(!app.build_trusted && !app.build_on_save && !app.autosave);
    app
}

struct Proof {
    text: String,
    dirty: bool,
    revision: u64,
    caret: usize,
    cursor: (u32, u32),
    selection: Option<(PathBuf, usize, usize)>,
    pdf_key: crate::editor::PdfCacheKey,
    generation: u64,
    engine: Option<Engine>,
    halt_on_error: bool,
    draft_mode: bool,
    build_retex: bool,
}
impl Proof {
    fn new(h: &LogHarness) -> Self {
        let app = h.raw.state();
        let doc = app.session.active_document().unwrap();
        assert_eq!(app.cursor_char, 4, "synthetic editor caret must settle");
        Self {
            text: doc.text.clone(),
            dirty: doc.dirty,
            revision: app.session.revision(),
            caret: app.cursor_char,
            cursor: app.cursor,
            selection: app.selection.clone(),
            pdf_key: app.current_pdf_key().expect("actual checked adopted PDF"),
            generation: app.pdf.display_generation(),
            engine: app.engine_choice,
            halt_on_error: app.halt_on_error,
            draft_mode: app.draft_mode,
            build_retex: app.build_retex,
        }
    }
    fn metadata(&self, fixture: &Fixture) -> Value {
        let digest = |bytes: &[u8]| json!({"sha256":pho_typeset_engine::review_exchange::source_digest(bytes),"bytes":bytes.len()});
        json!({"disk":fixture.before.iter().map(|(name, bytes)|json!({"relative":name,"content":digest(bytes)})).collect::<Vec<_>>(),
            "buffer":digest(self.text.as_bytes()),"dirty":self.dirty,"revision":self.revision,"caret":self.caret,"cursor":self.cursor,
            "pdf_fingerprint":self.pdf_key.fingerprint,"pdf_generation":self.generation,"freshness":"Unverified","runtime_log_bytes":0,"runtime_diagnostics":0,"build_worker_absent":true})
    }
    fn unchanged(&self, h: &LogHarness, fixture: &Fixture) {
        let app = h.raw.state();
        let doc = app.session.active_document().unwrap();
        assert_eq!(doc.relative, "main.tex");
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!((doc.text.as_str(), doc.dirty, app.session.revision()), (self.text.as_str(), self.dirty, self.revision));
        assert_eq!((app.cursor_char, app.cursor, &app.selection), (self.caret, self.cursor, &self.selection));
        assert!(app.line_editor.is_some() && !app.editor_mode.is_visual());
        assert!(!app.build_trusted && !app.build_on_save && !app.autosave && !app.quit_approved);
        assert_eq!(app.engine_choice, self.engine);
        assert_eq!((app.halt_on_error, app.draft_mode, app.build_retex), (self.halt_on_error, self.draft_mode, self.build_retex));
        assert_eq!(app.session.status(), BuildStatus::Idle);
        assert!(!app.session.has_build_worker());
        assert!(app.session.diagnostics().is_empty() && app.session.log_text().is_empty());
        assert!(app.session.build_progress().is_none() && app.session.retex_confinement().is_none() && !app.session.build_timed_out());
        assert!(app.session.synctex().is_none() && !app.pdf_session_built && app.pdf_fingerprint.is_none() && app.pdf_build_fingerprint.is_none());
        assert!(app.pending.is_none() && !app.host_has_dialog(dialogs::CONFIRMATION));
        assert!(app.log_filter == LogFilter::All && app.log_query.is_empty());
        assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
        assert_eq!(app.current_pdf_key().as_ref(), Some(&self.pdf_key));
        assert_eq!(app.pdf.display_generation(), self.generation);
        assert!(
            app.pdf.page_count() == 1 && app.pdf.reading_texture_ready_for_test() && app.pending_pdf_load.is_none() && app.pdf_load_notice.is_none()
        );
        let mut observed = Vec::new();
        let mut dirs = vec![fixture.project.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_dir() {
                    dirs.push(entry.path());
                } else {
                    assert!(entry.file_type().unwrap().is_file());
                    observed.push(entry.path());
                }
            }
        }
        let mut expected: Vec<_> = fixture
            .before
            .iter()
            .map(|(name, bytes)| {
                let path = fixture.project.join(name);
                assert_eq!(&fs::read(&path).unwrap(), bytes, "synthetic disk changed: {name}");
                path
            })
            .collect();
        observed.sort();
        expected.sort();
        assert_eq!(observed, expected, "guarded route created/deleted a project file");
    }
}

#[derive(Clone, Debug)]
struct Target {
    label: String,
    role: egui::Role,
    node: egui::accesskit::NodeId,
    tree: egui::accesskit::TreeId,
    at: Option<egui::Rect>,
    widget: Option<egui::WidgetRect>,
    part: Option<(pho_behavior::PartRef, [bool; 5])>,
    disabled: bool,
    focused: bool,
    toggled: Option<egui::accesskit::Toggled>,
}
fn rect_value(rect: egui::Rect) -> Value {
    if rect.is_finite() { json!([rect.left(), rect.top(), rect.right(), rect.bottom()]) } else { Value::Null }
}
impl Target {
    fn rect(&self) -> Option<egui::Rect> {
        if self.part.is_some() { self.at } else { self.widget.map(|w| w.rect) }
    }
    fn full_geometry(&self, viewport: egui::Rect) -> Option<bool> {
        self.rect().zip(self.widget).map(|(r, w)| {
            r.is_positive()
                && viewport.expand(0.5).contains_rect(r)
                && w.interact_rect.expand(0.5).contains_rect(r)
                && self.part.is_none_or(|(_, sample)| sample.into_iter().all(|hit| hit))
        })
    }
    fn hit(&self, viewport: egui::Rect) -> bool {
        !self.disabled
            && self.widget.is_some_and(|w| w.enabled && (self.part.is_some() || w.sense.senses_click()))
            && self.full_geometry(viewport) == Some(true)
    }
}
fn paint(output: &egui::FullOutput, text: &str, region: egui::Rect) -> Value {
    fn collect(shape: &egui::Shape, text: &str, region: egui::Rect, clip: egui::Rect, records: &mut Vec<Value>) {
        match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                let bounds = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());
                if bounds.intersects(region) {
                    records.push(json!({"bounds":rect_value(bounds),"clip":rect_value(clip),"elided":shape.galley.elided,
                        "full_paint":!shape.galley.elided && region.expand(0.5).contains_rect(bounds) && clip.expand(0.5).contains_rect(bounds)}));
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
    let mut marks = Vec::new();
    for shape in &output.shapes {
        collect(&shape.shape, text, region, shape.clip_rect, &mut marks);
    }
    json!({"painted_text":text,"matches":marks,"full_paint":marks.iter().any(|r|r["full_paint"]==true)})
}
struct LogHarness {
    raw: Harness<'static, PhoTypesetApp>,
    capture: Rc<Cell<bool>>,
    ids: Rc<RefCell<Vec<Id>>>,
}
impl LogHarness {
    fn new(case: Case, fixture: &Fixture, dirty: bool, raster: bool) -> Self {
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
            app(fixture, dirty),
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
    fn event(&mut self, event: egui::Event) -> Vec<String> {
        self.raw.input_mut().events.push(event);
        let mut copied = Vec::new();
        for _ in 0..4 {
            step(&mut self.raw);
            copied.extend(
                self.raw
                    .output()
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|command| if let egui::OutputCommand::CopyText(text) = command { Some(text.clone()) } else { None }),
            );
        }
        copied
    }
    /// Check every local OutputCommand from an actual disabled activation,
    /// not only CopyText. The harness never delivers clipboard commands to
    /// a native host, so the user's existing clipboard is untouched.
    fn no_output_event(&mut self, event: egui::Event) {
        self.raw.input_mut().events.push(event);
        for _ in 0..4 {
            step(&mut self.raw);
            assert!(self.raw.output().platform_output.commands.is_empty(), "disabled Copy log emitted a command");
        }
    }
    fn attempt_disabled_copy(&mut self) -> Value {
        self.assert_idle_log(true);
        let target = self.target(egui::Role::Button, i18n::t("Copy log"));
        let widget = target.widget.expect("actual Copy log control");
        // Craft owns this control's availability and AT state. The egui
        // registration can be an enabled hover/geometry proxy; that flag is
        // not proof of a live Craft action. Require semantic disabled and
        // actual visible geometry, then prove real inert input below.
        assert!(target.disabled && target.full_geometry(self.raw.ctx.content_rect()) == Some(true), "actual disabled target: {target:?}");
        assert!(!target.hit(self.raw.ctx.content_rect()));
        let pos = target.rect().unwrap().center();
        // A disabled widget need not own hover/sensing. Verify the actual
        // current widget/clip and inject real primary press/release at its
        // visible center anyway, not a fabricated click or a cropped target.
        self.no_output_event(egui::Event::PointerMoved(pos));
        assert_eq!(self.raw.ctx.pointer_hover_pos(), Some(pos));
        let response = self.raw.ctx.read_response(widget.id).expect("actual disabled Copy response");
        assert!(response.interact_rect.contains(pos));
        let response_enabled = response.enabled();
        for pressed in [true, false] {
            self.no_output_event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            assert_eq!(self.raw.ctx.input(|input| input.pointer.primary_down()), pressed);
        }
        self.assert_idle_log(true);
        let target = self.target(egui::Role::Button, i18n::t("Copy log"));
        assert!(target.disabled);
        self.no_output_event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: target.node,
            target_tree: target.tree,
            data: None,
        }));
        self.assert_idle_log(true);
        json!({"disabled_at":true,"raw_widget_enabled_flag":widget.enabled,"raw_response_enabled_flag":response_enabled,"full_geometry":true,"actual_primary_pointer_position":[pos.x,pos.y],
            "pointer_press_and_release":true,"pointer_output_commands":0,"at_click_request":true,"at_output_commands":0,"native_clipboard_not_invoked":true})
    }
    fn key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            assert!(self.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }).is_empty());
        }
    }
    fn retained(&self) -> Vec<(egui::Role, String)> {
        let mut nodes = vec![self.raw.kittest_state().root()];
        let mut out = Vec::new();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children().collect::<Vec<_>>());
            if let Some(label) = node.label().or_else(|| node.value()) {
                out.push((node.role(), label));
            }
        }
        out
    }
    fn has(&self, text: &str) -> bool {
        self.retained().iter().any(|(_, label)| label.contains(text))
    }
    fn collect(&mut self) -> Vec<Target> {
        self.capture.set(true);
        step(&mut self.raw);
        self.capture.set(false);
        let ids = self.ids.borrow();
        let scale = self.raw.ctx.pixels_per_point();
        let mut nodes = vec![self.raw.kittest_state().root()];
        let mut out = Vec::new();
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children().collect::<Vec<_>>().into_iter().rev());
            let Some(label) = node.label().or_else(|| node.value()) else { continue };
            let (at_id, tree) = node.locate();
            let at = node
                .bounding_box()
                .map(|r| egui::Rect::from_min_max(pos2(r.x0 as f32 / scale, r.y0 as f32 / scale), pos2(r.x1 as f32 / scale, r.y1 as f32 / scale)));
            let id = ids.iter().copied().find(|id| id.accesskit_id() == at_id).or_else(|| {
                self.raw
                    .ctx
                    .memory(|m| m.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == at_id).map(|candidate| candidate.id))
            });
            let mut widget = id.and_then(|id| self.raw.ctx.widget_rect_last_pass(id));
            let mut part = None;
            if widget.is_none()
                && let Some(rect) = at.filter(|r| r.is_positive())
            {
                // A Craft radio/menu part has no standalone widget rect. Find
                // its actual retained sensing subnode and owner clip, if any.
                if let Some((owner, p)) = pho_ui::runtime::pointer::shapes_at(&self.raw.ctx, rect.center()).into_iter().find_map(|(owner, part)| {
                    part.filter(|p| pho_ui::runtime::access::sub_node_id(owner, *p).accesskit_id() == at_id).map(|p| (owner, p))
                }) && let Some(w) = self.raw.ctx.widget_rect_last_pass(owner)
                {
                    let samples = [
                        rect.center(),
                        pos2(rect.left() + 2.0, rect.center().y),
                        pos2(rect.right() - 2.0, rect.center().y),
                        pos2(rect.center().x, rect.top() + 2.0),
                        pos2(rect.center().x, rect.bottom() - 2.0),
                    ]
                    .map(|v| pho_ui::runtime::pointer::shapes_at(&self.raw.ctx, v).contains(&(owner, Some(p))));
                    widget = Some(w);
                    part = Some((p, samples));
                }
            }
            let widget = widget.map(|w| self.raw.ctx.layer_transform_to_global(w.layer_id).map_or(w, |t| w.transform(t)));
            out.push(Target {
                label,
                role: node.role(),
                node: at_id,
                tree,
                at,
                widget,
                part,
                disabled: node.is_disabled(),
                focused: node.is_focused(),
                toggled: node.toggled(),
            });
        }
        out
    }
    fn target(&mut self, role: egui::Role, label: &str) -> Target {
        let mut list = self.collect().into_iter().filter(|n| n.role == role && n.label == label);
        let target = list.next().unwrap_or_else(|| panic!("missing {role:?} {label:?}: {:?}", self.retained()));
        assert!(list.next().is_none(), "ambiguous {role:?} {label:?}");
        target
    }
    fn access(&mut self, target: &Target, action: egui::accesskit::Action) -> Vec<String> {
        self.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node: target.node,
            target_tree: target.tree,
            data: None,
        }))
    }
    fn pointer(&mut self, target: &Target) -> Vec<String> {
        assert!(target.hit(self.raw.ctx.content_rect()), "actual target clipped or disabled: {target:?}");
        let widget = target.widget.unwrap();
        let pos = target.rect().unwrap().center();
        let mut copied = self.event(egui::Event::PointerMoved(pos));
        if let Some((part, _)) = target.part {
            assert_eq!(pho_ui::runtime::pointer::active_part(&self.raw.ctx, widget.id), Some(part), "actual part hover");
        } else {
            assert!(
                self.raw.ctx.read_response(widget.id).is_some_and(|r| r.hovered() && r.interact_rect.contains(pos))
                    || pho_ui::runtime::pointer::hovers(&self.raw.ctx, widget.id),
                "actual hover: {target:?}"
            );
        }
        for pressed in [true, false] {
            copied.extend(self.event(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }));
            if pressed && let Some((part, _)) = target.part {
                assert_eq!(pho_ui::runtime::pointer::pressed_part(&self.raw.ctx, widget.id), Some(part), "actual part press");
            }
        }
        copied
    }
    fn click(&mut self, role: egui::Role, source: &'static str, pointer: bool) -> Vec<String> {
        let target = self.target(role, i18n::t(source));
        assert!(!target.disabled);
        if pointer { self.pointer(&target) } else { self.access(&target, egui::accesskit::Action::Click) }
    }
    fn button(&mut self, source: &'static str, pointer: bool) {
        assert!(self.click(egui::Role::Button, source, pointer).is_empty());
    }
    fn record(&mut self, role: Option<egui::Role>, label: &str, text: Option<&str>) -> Value {
        let nodes = self.collect();
        let screen = self.raw.ctx.content_rect();
        let matches=nodes.iter().filter(|n|role.is_none_or(|role|role==n.role)&&n.label==label).map(|n|{
            let region=n.rect().or(n.at);
            json!({"at_id":n.node.0,"role":format!("{:?}",n.role),"at_bounds":n.at.map(rect_value),
                "target":n.rect().map(rect_value),"owner":n.widget.map(|w|rect_value(w.rect)),"owner_clip":n.widget.map(|w|rect_value(w.interact_rect)),
                "geometry":if n.part.is_some(){"craft_part"}else if n.widget.is_some(){"widget"}else{"at_only"},"part_samples":n.part.map(|(_,hits)|hits),
                "full_geometry":n.full_geometry(screen),"full_hit":n.widget.map(|_|n.hit(screen)),"disabled":n.disabled,"focus":n.focused,
                "toggled":n.toggled.map(|t|format!("{t:?}")),"paint":text.zip(region).map(|(text,region)|paint(self.raw.output(),text,region))})
        }).collect::<Vec<_>>();
        json!({"label":label,"expected_role":role.map(|r|format!("{r:?}")),"matches":matches})
    }
    fn record_text(&mut self, source: &'static str) -> Value {
        let label = i18n::t(source);
        self.record(None, label, Some(label))
    }
    fn record_button(&mut self, source: &'static str, text: bool) -> Value {
        let label = i18n::t(source);
        self.record(Some(egui::Role::Button), label, text.then_some(label))
    }
    fn record_radio(&mut self, source: &'static str) -> Value {
        let label = i18n::t(source);
        self.record(Some(egui::Role::RadioButton), label, Some(label))
    }
    fn assert_idle_log(&self, raw: bool) {
        let app = self.raw.state();
        assert!(app.right_tab == RightTab::Log && app.log_raw == raw);
        assert!(app.session.log_text().is_empty() && app.session.diagnostics().is_empty());
        assert!(self.has(i18n::t(if raw { "No log yet" } else { "No problems" })) && self.has(i18n::t(NO_DIAGNOSTICS)));
        assert!(!self.has(i18n::t("Problem filter")) && !self.has(i18n::t("Search the log")) && !self.has(i18n::t("Stop compiling")));
    }
    fn open_log(&mut self, pointer: bool) {
        self.button("Compile log", pointer);
        self.assert_idle_log(false);
    }
    fn raw_log(&mut self, pointer: bool) {
        assert!(self.click(egui::Role::RadioButton, "Raw log", pointer).is_empty());
        self.assert_idle_log(true);
    }
    fn back(&mut self, pointer: bool) {
        self.button("Back to PDF", pointer);
        assert!(self.raw.state().right_tab == RightTab::Preview && self.has(i18n::t(FRESHNESS)));
    }
    fn preview_geometry(&mut self) -> Value {
        assert!(self.raw.state().right_tab == RightTab::Preview && self.has(i18n::t(FRESHNESS)));
        assert!(!self.has(i18n::t("Stop compiling")));
        json!({"controls":[self.record_button("Recompile",true),self.record_button("Compile options",false),self.record_button("Compile log",false),self.record_button("Export PDF",false),self.record_text(FRESHNESS)]})
    }
    fn log_geometry(&mut self, raw: bool) -> Value {
        self.assert_idle_log(raw);
        let mut controls = vec![
            self.record_button("Recompile", true),
            self.record_button("Compile options", false),
            self.record_button("Back to PDF", true),
            self.record_radio("Problems"),
            self.record_radio("Raw log"),
            self.record_text(if raw { "No log yet" } else { "No problems" }),
            self.record_text(NO_DIAGNOSTICS),
        ];
        if raw {
            let copy = self.target(egui::Role::Button, i18n::t("Copy log"));
            assert!(
                copy.disabled && copy.widget.is_some() && copy.full_geometry(self.raw.ctx.content_rect()) == Some(true),
                "actual disabled Copy geometry: {copy:?}"
            );
            controls.push(self.record_button("Copy log", true));
        }
        json!({"raw":raw,"controls":controls,"problem_filter_absent":true,"search_log_absent":true,"stop_absent":true})
    }
    fn trust_guard(&mut self, pointer: bool) {
        let app = self.raw.state();
        assert!(!app.session.has_build_worker());
        assert!(!app.any_dirty() && !app.build_trusted && app.session.status() == BuildStatus::Idle && app.pending.is_none());
        self.button("Recompile", pointer);
        assert!(matches!(self.raw.state().pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::BuildTrust { save: false })));
        assert!(
            self.has(i18n::t("Trust this project?"))
                && self.has(i18n::t("Trust and compile"))
                && self.has(i18n::t("LaTeX files and compile settings can run programs with your permissions."))
        );
    }
    fn dirty_guard(&mut self, pointer: bool) {
        let app = self.raw.state();
        assert!(!app.session.has_build_worker());
        assert!(app.any_dirty() && !app.build_trusted && app.session.status() == BuildStatus::Idle && app.pending.is_none());
        self.button("Recompile", pointer);
        assert!(matches!(self.raw.state().pending.as_ref().map(|p| &p.confirmation), Some(Confirmation::BuildDirty)));
        assert!(
            self.has(i18n::t("Compile project"))
                && self.has(i18n::t(DIRTY_MESSAGE))
                && self.has(i18n::t("Save and compile"))
                && self.has(i18n::t("Compile saved files"))
        );
    }
    fn export_guard(&mut self, pointer: bool) {
        let app = self.raw.state();
        assert!(app.session.status() == BuildStatus::Idle && !app.session.has_build_worker());
        assert!(!app.pdf_session_built && app.pdf_fingerprint.is_none() && app.pdf_build_fingerprint.is_none());
        assert!(app.current_pdf_key().is_some() && app.pdf_freshness == PdfFreshness::Unverified && app.pending.is_none());
        let generation = app.pdf.display_generation();
        self.button("Export PDF", pointer);
        assert!(
            matches!(self.raw.state().pending.as_ref().map(|p|&p.confirmation),Some(Confirmation::ExportStalePdf{generation:g}) if *g==generation)
        );
        assert!(self.has(i18n::t("Export a PDF that may be outdated?")) && self.has(i18n::t(EXPORT_MESSAGE)) && self.has(i18n::t("Export anyway")));
    }
    fn cancel_guard(&mut self, pointer: bool) {
        assert!(self.raw.state().pending.is_some());
        if pointer {
            self.button("Cancel", true);
        } else {
            self.key(egui::Key::Escape);
        }
        assert!(self.raw.state().pending.is_none() && !self.raw.state().host_has_dialog(dialogs::CONFIRMATION));
        assert!(
            self.raw.state().session.status() == BuildStatus::Idle && !self.raw.state().build_trusted && !self.raw.state().session.has_build_worker()
        );
    }
    fn menu_inventory(&mut self) -> Value {
        self.button("Compile options", true);
        let mut expected = vec!["Auto compile", "Draft mode (skip images)", "Stop on first error", "LaTeX Engine", "Project default"];
        expected.extend(Engine::ALL.into_iter().filter(|engine| *engine != Engine::Typst).map(|engine| engine.label()));
        expected.push("Settings…");
        let mut controls = Vec::new();
        for source in expected {
            assert!(self.has(i18n::t(source)), "missing Compile options {source}");
            controls.push(self.record_text(source));
        }
        // Inspect only; never activate a choice, including Settings.
        self.key(egui::Key::Escape);
        assert!(!self.retained().iter().any(|(_, label)| label == i18n::t("Project default")));
        assert!(self.raw.state().pending.is_none());
        json!({"controls":controls,"escape_closed":true,"no_entry_activated":true})
    }
    fn modal_geometry(&mut self, title: &'static str, message: Option<&'static str>, choices: &[&'static str]) -> Value {
        let mut controls = vec![self.record_text(title), self.record_button("Cancel", true)];
        if let Some(message) = message {
            controls.push(self.record_text(message));
        }
        for choice in choices {
            controls.push(self.record_button(choice, true));
        }
        json!({"controls":controls,"warning_present_in_retained_at":true,"confirmation_only":true,"warning_body_paint_measured":message.is_some()})
    }
}

#[test]
fn vux5_log_pdf_r0_geometry() {
    let mut matrix = cases(&COMPACT, &[100, 125, 150]);
    matrix.extend(cases(&[(1920, 1080)], &[100]));
    assert_eq!(matrix.len(), 28);
    for case in matrix {
        let fixture = Fixture::new();
        let mut h = LogHarness::new(case, &fixture, false, false);
        let proof = Proof::new(&h);
        let preview = h.preview_geometry();
        h.open_log(false);
        let problems = h.log_geometry(false);
        h.raw_log(false);
        let raw = h.log_geometry(true);
        h.back(false);
        proof.unchanged(&h, &fixture);
        eprintln!(
            "VUX5 LOG PDF GEOMETRY {}",
            json!({"case":case.metadata(),"preview":preview,"problems":problems,"raw":raw,"fixture":proof.metadata(&fixture),"source_disk_pdf_unchanged":true})
        );
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn vux5_log_pdf_r0_real_cancel_only_routes() {
    let matrix = cases(&[(900, 600), (1920, 1080)], &[100]);
    assert_eq!(matrix.len(), 8);
    for case in matrix {
        let fixture = Fixture::new();
        let mut h = LogHarness::new(case, &fixture, false, false);
        let proof = Proof::new(&h);
        let menu = h.menu_inventory();
        proof.unchanged(&h, &fixture);
        h.open_log(true);
        let radio = h.target(egui::Role::RadioButton, i18n::t("Raw log"));
        assert!(h.access(&radio, egui::accesskit::Action::Focus).is_empty());
        let focused = h.target(egui::Role::RadioButton, i18n::t("Raw log"));
        assert!(focused.focused);
        let widget = focused.widget.expect("actual radio sensing owner");
        let egui_focus = h.raw.ctx.memory(|memory| memory.focused());
        let focus_proof = if let Some((part, _)) = focused.part {
            let live = pho_ui::runtime::focus::focused_rec(&h.raw.ctx).expect("live Craft radio focus stop");
            assert_eq!((live.stop.id, live.stop.part), (widget.id, Some(part)));
            assert_eq!(egui_focus, Some(live.stop.root));
            json!({"at_focused":true,"craft_stop_owner":live.stop.id.accesskit_id().0,"part":format!("{part:?}"),"craft_root":live.stop.root.accesskit_id().0,"egui_root_matched":true})
        } else {
            assert_eq!(egui_focus, Some(widget.id));
            json!({"at_focused":true,"native_widget":widget.id.accesskit_id().0,"native_egui_focus_matched":true})
        };
        h.key(egui::Key::Space);
        h.assert_idle_log(true);
        // The historical R0 observed enabled CopyText empty in all eight;
        // this current R1 regression must now prove a real inert disabled
        // pointer/AT attempt with no local clipboard output at all.
        let copy = h.attempt_disabled_copy();
        proof.unchanged(&h, &fixture);
        h.back(true);
        proof.unchanged(&h, &fixture);
        h.trust_guard(true);
        let trust = h.modal_geometry("Trust this project?", None, &["Trust and compile"]); // path deliberately not logged
        h.cancel_guard(case.width == 900);
        proof.unchanged(&h, &fixture);
        h.export_guard(true);
        let export = h.modal_geometry("Export a PDF that may be outdated?", Some(EXPORT_MESSAGE), &["Export anyway"]);
        h.cancel_guard(case.width != 900);
        proof.unchanged(&h, &fixture);
        let clean_fixture = proof.metadata(&fixture);
        drop(h);
        drop(fixture);
        let fixture = Fixture::new();
        let mut h = LogHarness::new(case, &fixture, true, false);
        let dirty_proof = Proof::new(&h);
        h.dirty_guard(true);
        let dirty = h.modal_geometry("Compile project", Some(DIRTY_MESSAGE), &["Save and compile", "Compile saved files"]);
        h.cancel_guard(case.width == 900);
        dirty_proof.unchanged(&h, &fixture);
        eprintln!(
            "VUX5 LOG PDF FLOW {}",
            json!({"case":case.metadata(),"compile_options":menu,"raw_keyboard_focus_space":true,"actual_live_radio_focus":focus_proof,"empty_copy_inert":copy,"back_pointer":true,
            "trust_confirm_cancel":trust,"export_confirm_cancel":export,"dirty_confirm_cancel":dirty,"clean_fixture":clean_fixture,"dirty_fixture":dirty_proof.metadata(&fixture),"source_disk_pdf_unchanged":true,"runtime_build_idle":true})
        );
    }
    assert!(i18n::set_language("en"));
}

/// Separate parser + standalone kit component probe, never a populated
/// runtime log. The actual Session has no public setter for compiler reports.
/// No compiler, raw-log query injection, source jump or diagnostic provider.
#[test]
fn vux5_log_pdf_r0_nonruntime_parser_component_probe() {
    let fixture = Fixture::new();
    let text = "./main.tex:3: Undefined control sequence.\nLaTeX Warning: Reference `synthetic' undefined on input line 5.\n";
    let diagnostics = pho_typeset_engine::build_diagnostics(false, &fixture.project, text, None);
    let count = |severity: Severity| diagnostics.iter().filter(|d| d.severity == severity).count();
    assert!(count(Severity::Error) > 0 && count(Severity::Warning) > 0);
    assert!(LogFilter::Info.matches(Severity::Info) && !LogFilter::Info.matches(Severity::Warning));
    assert!(diagnostics.iter().all(|d| d.file.as_ref().is_none_or(|path| !Path::new(path).is_absolute())));
    let error = diagnostics.iter().position(|d| d.severity == Severity::Error).unwrap();
    let expected_card = &diagnostics[error];
    for case in cases(&[(320, 420), (460, 420)], &[100]) {
        assert!(i18n::set_language(case.language));
        let ctx = crate::snapshots::context();
        let error_label = format!("{} {}", i18n::t("Errors"), count(Severity::Error));
        let entries = [
            Entry::new(LogFilter::All, format!("{} {}", i18n::t("All"), diagnostics.len())),
            Entry::new(LogFilter::Errors, error_label.clone()),
            Entry::new(LogFilter::Warnings, format!("{} {}", i18n::t("Warnings"), count(Severity::Warning))),
            Entry::new(LogFilter::Info, format!("{} {}", i18n::t("Info"), count(Severity::Info))),
        ];
        let data = diagnostics.clone();
        // This is a standalone control/paint fixture, not PhoTypesetApp or a
        // build worker. The card only records its local activated index.
        let mut h = Harness::builder()
            .with_context(ctx)
            .with_theme(case.theme)
            .with_size(vec2(case.width as f32, case.height as f32))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                move |ui, state: &mut (LogFilter, Option<usize>, f32)| {
                    state.2 = ui.available_width();
                    if state.2 >= 384.0 {
                        components::segmented(ui, i18n::t("Problem filter"), &mut state.0, &entries);
                    } else {
                        components::select(ui, i18n::t("Problem filter"), &mut state.0, &entries);
                    }
                    for (index, d) in data.iter().enumerate().filter(|(_, d)| state.0.matches(d.severity)) {
                        let place = d.file.as_ref().map(|file| format!("{file}:{}", d.line.unwrap_or(0)));
                        let tone = match d.severity {
                            Severity::Error => components::Tone::Bad,
                            Severity::Warning => components::Tone::Warn,
                            _ => components::Tone::Neutral,
                        };
                        if components::problem_card(
                            ui,
                            ui.scope_id().with(("probe", index)),
                            i18n::t(d.severity.label()),
                            tone,
                            place.as_deref(),
                            &d.message,
                            d.detail.as_deref(),
                        )
                        .clicked()
                        {
                            state.1 = Some(index);
                        }
                    }
                },
                (LogFilter::All, None, 0.0),
            );
        let frames = |h: &mut Harness<'_, (LogFilter, Option<usize>, f32)>| {
            for _ in 0..5 {
                crate::fonts::pho_input(&h.ctx);
                h.step();
            }
        };
        frames(&mut h);
        let width = h.state().2;
        assert_eq!(width >= 384.0, case.width == 460);
        if width < 384.0 {
            h.get_by_label(i18n::t("Problem filter")).click_accesskit();
            frames(&mut h);
        }
        h.get_by_label(&error_label).click_accesskit();
        frames(&mut h);
        assert!(h.state().0 == LogFilter::Errors);
        let place = expected_card.file.as_ref().map(|file| format!("{file}:{}", expected_card.line.unwrap_or(0)));
        let name = match place {
            Some(place) => format!("{}: {} ({place})", i18n::t(expected_card.severity.label()), expected_card.message),
            None => format!("{}: {}", i18n::t(expected_card.severity.label()), expected_card.message),
        };
        h.get_by_role_and_label(egui::Role::Button, &name).click_accesskit();
        frames(&mut h);
        assert_eq!(h.state().1, Some(error));
        eprintln!(
            "VUX5 LOG PDF NONRUNTIME COMPONENT {}",
            json!({"case":case.metadata(),"available_width":width,"style":if width>=384.0{"segmented"}else{"select"},"parsed_errors":count(Severity::Error),"parsed_warnings":count(Severity::Warning),"local_filter_errors":true,"local_card_activation":true,"actual_session_not_used":true})
        );
    }
    assert!(i18n::set_language("en"));
}

#[derive(Clone, Copy)]
enum Picture {
    Preview,
    Problems,
    Raw,
    Trust,
    Dirty,
    Export,
}
impl Picture {
    const ALL: [Self; 6] = [Self::Preview, Self::Problems, Self::Raw, Self::Trust, Self::Dirty, Self::Export];
    fn name(self) -> &'static str {
        match self {
            Self::Preview => "adopted-preview",
            Self::Problems => "empty-problems",
            Self::Raw => "empty-raw-log",
            Self::Trust => "compile-trust-confirm-only",
            Self::Dirty => "compile-dirty-confirm-only",
            Self::Export => "stale-export-confirm-only",
        }
    }
    fn prepare(self, h: &mut LogHarness) -> Value {
        match self {
            Self::Preview => h.preview_geometry(),
            Self::Problems => {
                h.open_log(false);
                h.log_geometry(false)
            }
            Self::Raw => {
                h.open_log(false);
                h.raw_log(false);
                h.log_geometry(true)
            }
            Self::Trust => {
                h.trust_guard(false);
                h.modal_geometry("Trust this project?", None, &["Trust and compile"])
            }
            Self::Dirty => {
                h.dirty_guard(false);
                h.modal_geometry("Compile project", Some(DIRTY_MESSAGE), &["Save and compile", "Compile saved files"])
            }
            Self::Export => {
                h.export_guard(false);
                h.modal_geometry("Export a PDF that may be outdated?", Some(EXPORT_MESSAGE), &["Export anyway"])
            }
        }
    }
    fn dismiss(self, h: &mut LogHarness) {
        match self {
            Self::Trust | Self::Dirty | Self::Export => h.cancel_guard(true),
            Self::Problems | Self::Raw => h.back(false),
            Self::Preview => {}
        }
    }
}
fn private_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX5_LOG_PDF_PICTURES").expect("fresh private target/vux5-log-pdf-* output"));
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&parent).unwrap().is_dir());
    let parent = parent.canonicalize().unwrap();
    let metadata = fs::symlink_metadata(&out).unwrap();
    assert!(metadata.is_dir());
    let canonical = out.canonicalize().unwrap();
    assert_eq!(canonical.parent(), Some(parent.as_path()));
    assert!(canonical.file_name().unwrap().to_string_lossy().starts_with("vux5-log-pdf-") && fs::read_dir(&canonical).unwrap().next().is_none());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(metadata.permissions().mode() & 0o077, 0);
    }
    canonical
}
#[test]
#[ignore = "writes actual VUX5 synthetic Log/PDF plates only to fresh private output"]
fn vux5_log_pdf_r0_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some() && std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_output();
    let mut matrix = Vec::new();
    for picture in Picture::ALL {
        matrix.extend(cases(&[(900, 600)], &[100]).into_iter().map(|case| (picture, case)));
    }
    matrix.extend(cases(&[(1920, 1080)], &[100]).into_iter().map(|case| (Picture::Raw, case)));
    matrix.extend(cases(&[(900, 600)], &[150]).into_iter().map(|case| (Picture::Raw, case)));
    assert_eq!(matrix.len(), 32);
    let name = |p: Picture, c: Case| format!("log-pdf-{}-{}", p.name(), c.name());
    write_json(
        &out.join("plan.json"),
        &json!(matrix.iter().map(|&(p, c)| json!({"case":c.metadata(),"state":p.name(),"name":name(p,c)})).collect::<Vec<_>>()),
    );
    let fixture = Fixture::new();
    for (path, bytes) in &fixture.before {
        let mut file =
            fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("fixture-{}", path.replace(['/', '\\'], "-")))).unwrap();
        file.write_all(bytes).unwrap();
    }
    drop(fixture);
    let _gpu = crate::snapshots::gpu_lock();
    for (picture, case) in matrix {
        let fixture = Fixture::new();
        let mut h = LogHarness::new(case, &fixture, matches!(picture, Picture::Dirty), true);
        let proof = Proof::new(&h);
        let geometry = picture.prepare(&mut h);
        let image = crate::snapshots::render(&mut h.raw).expect("actual Log/PDF renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        let name = name(picture, case);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        picture.dismiss(&mut h);
        proof.unchanged(&h, &fixture);
        write_json(
            &out.join(format!("{name}.json")),
            &json!({"case":case.metadata(),"name":name,"state":picture.name(),"geometry":geometry,"fixture":proof.metadata(&fixture),"source_disk_pdf_unchanged":true,"build_idle":true}),
        );
        eprintln!("VUX5 LOG PDF PICTURE PASS {name}");
    }
    assert!(i18n::set_language("en"));
}
