//! VUX6 supplemental, actual synthetic UI evidence only. No runtime changes,
//! external compiler, native window/clipboard, live user state or golden writes.
use super::*;
use egui::{
    Color32, Pos2, Rect, WidgetRect,
    accesskit::{Action, ActionRequest, NodeId, TreeId},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const MATRIX: [(u32, u32); 3] = [(900, 600), (1024, 768), (1366, 768)];
const PAGE_MARKERS: [&str; 4] = ["VUXSIXALPHA", "VUXSIXBRAVO", "VUXSIXCHARLIE", "VUXSIXDELTA"];
const PAGE_SIZES: [(u32, u32); 4] = [(360, 940), (420, 1240), (510, 1060), (380, 1120)];

// The pinned egui_kittest WGPU renderer rounds positive physical extents.
// The original VUX0a cases all had integral extents; 1366 @ 125% does not.
fn physical(c: Case) -> [u32; 2] {
    [(c.width * c.percent + 50) / 100, (c.height * c.percent + 50) / 100]
}
fn case_metadata(c: Case) -> Value {
    let mut v = c.metadata();
    v["physical"] = json!(physical(c));
    v
}
fn rjson(r: Rect) -> Value {
    json!([r.left(), r.top(), r.right(), r.bottom()])
}
fn rgba(c: Color32) -> Value {
    json!(c.to_array())
}
fn near(a: f32, b: f32, limit: f32) -> bool {
    (a - b).abs() <= limit
}
// Pure numerical contrast sampling, not a constructed UI paint value.
// Keep the same premultiplied-alpha composition, byte rounding and sRGB
// luminance formula as the existing theme ratchet.
fn rgb(c: Color32) -> [u8; 3] {
    [c.r(), c.g(), c.b()]
}
fn contrast_rgb(a: [u8; 3], b: [u8; 3]) -> f32 {
    let channel = |n: u8| {
        let n = f32::from(n) / 255.0;
        if n <= 0.04045 { n / 12.92 } else { ((n + 0.055) / 1.055).powf(2.4) }
    };
    let luminance = |[r, g, b]: [u8; 3]| 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
fn contrast(a: Color32, b: Color32) -> f32 {
    contrast_rgb(rgb(a), rgb(b))
}
fn composited_channels(top: Color32, bottom: Color32) -> [u8; 3] {
    let keep = 1.0 - f32::from(top.a()) / 255.0;
    let channel = |a: u8, b: u8| (f32::from(a) + f32::from(b) * keep).round().min(255.0) as u8;
    [channel(top.r(), bottom.r()), channel(top.g(), bottom.g()), channel(top.b(), bottom.b())]
}
fn digest(bytes: &[u8]) -> Value {
    json!({"bytes":bytes.len(),"sha256":pho_typeset_engine::review_exchange::source_digest(bytes)})
}

/// Four distinguishable, nonblank, mixed-sized PDF pages, with content near
/// top, centre and lower reading position. No external executable or font file.
fn multipage() -> Vec<u8> {
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_owned(), "<< /Type /Pages /Count 4 /Kids [5 0 R 7 0 R 9 0 R 11 0 R] >>".to_owned()];
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /SyntheticUCS def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n1 beginbfrange\n<20> <7E> <0020>\nendbfrange\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend";
    let widths = (32..=126).map(|_| "600").collect::<Vec<_>>().join(" ");
    objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 126 /Widths [{widths}] /ToUnicode 4 0 R >>"));
    objects.push(format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len()));
    for (i, ((w, h), marker)) in PAGE_SIZES.into_iter().zip(PAGE_MARKERS).enumerate() {
        let content_id = 6 + i * 2;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
        ));
        let bar = 42 + i * 29;
        let stream = format!(
            "0.45 0.20 0.72 rg 24 {} {bar} 14 re f\n0 0 0 rg BT /F1 16 Tf 24 {} Td ({marker}) Tj ET\nBT /F1 12 Tf 24 {} Td (READINGMARK{}) Tj ET\nBT /F1 12 Tf 24 50 Td (ENDMARK{}) Tj ET",
            h - 32,
            h - 70,
            h / 2,
            i + 1,
            i + 1
        );
        objects.push(format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()));
    }
    let mut bytes = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0];
    for (i, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        writeln!(bytes, "{} 0 obj\n{object}\nendobj", i + 1).unwrap();
    }
    let start = bytes.len();
    writeln!(bytes, "xref\n0 {}\n0000000000 65535 f ", offsets.len()).unwrap();
    for offset in offsets.iter().skip(1) {
        writeln!(bytes, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(bytes, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF", offsets.len()).unwrap();
    let pdf = pho_pdf::open_slice(&bytes, None).expect("generated private PDF");
    assert_eq!(pdf.pages().len(), 4);
    let text = crate::pdf_text::extract(&pdf);
    assert_eq!(text.len(), 4);
    for (i, page) in text.iter().enumerate() {
        let glyphs = page.glyphs.iter().map(|g| g.text.as_str()).collect::<String>();
        assert!(
            glyphs.contains(PAGE_MARKERS[i]) && glyphs.contains(&format!("READINGMARK{}", i + 1)) && glyphs.contains(&format!("ENDMARK{}", i + 1))
        );
        assert!(PAGE_MARKERS.iter().enumerate().all(|(j, m)| i == j || !glyphs.contains(m)));
    }
    bytes
}

fn fixture(multi: bool) -> Fixture {
    let mut f = Fixture::new();
    if multi {
        let bytes = multipage();
        fs::write(f.project.join("main.pdf"), &bytes).unwrap();
        f.before.iter_mut().find(|(n, _)| n == "main.pdf").unwrap().1 = bytes;
    }
    f
}

#[derive(Clone, Debug)]
struct Target {
    label: String,
    role: egui::Role,
    node: NodeId,
    tree: TreeId,
    at: Option<Rect>,
    widget: Option<WidgetRect>,
    part: Option<(pho_behavior::PartRef, [bool; 5])>,
    disabled: bool,
    focused: bool,
    toggled: Option<egui::accesskit::Toggled>,
}
impl Target {
    fn rect(&self) -> Option<Rect> {
        if self.part.is_some() { self.at } else { self.widget.map(|w| w.rect) }
    }
    fn full(&self, viewport: Rect) -> bool {
        self.rect().zip(self.widget).is_some_and(|(r, w)| {
            r.is_finite()
                && r.is_positive()
                && w.visible
                && w.interact_rect.is_finite()
                && w.interact_rect.is_positive()
                && viewport.expand(0.5).contains_rect(r)
                && w.interact_rect.expand(0.5).contains_rect(r)
                && self.part.is_none_or(|(_, hit)| hit.into_iter().all(|v| v))
        })
    }
    fn hit(&self, viewport: Rect) -> bool {
        !self.disabled && self.full(viewport) && self.widget.is_some_and(|w| w.enabled && (w.sense.senses_click() || self.part.is_some()))
    }
    fn record(&self, viewport: Rect) -> Value {
        json!({"role":format!("{:?}",self.role),"label":self.label,"at":self.at.map(rjson),"target":self.rect().map(rjson),
            "clip":self.widget.map(|w|rjson(w.interact_rect)),"part_samples":self.part.map(|(_,h)|h),
            "full_geometry":self.widget.map(|_|self.full(viewport)),"full_hit":self.widget.map(|_|self.hit(viewport)),
            "semantic_disabled":self.disabled,"raw_widget_enabled":self.widget.map(|w|w.enabled),"raw_widget_visible":self.widget.map(|w|w.visible),"at_focus":self.focused,
            "toggled":self.toggled.map(|t|format!("{t:?}"))})
    }
}

struct H {
    raw: Harness<'static, PhoTypesetApp>,
    capture: Rc<Cell<bool>>,
    ids: Rc<RefCell<Vec<egui::Id>>>,
}
impl H {
    fn new(case: Case, f: &Fixture, raster: bool) -> Self {
        Self::build(case, f, raster, None)
    }
    fn build(case: Case, f: &Fixture, raster: bool, top_escape_observer: Option<Rc<Cell<bool>>>) -> Self {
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
                if let Some(observer) = &top_escape_observer {
                    // Separate pass-level guard proof: register the *real* top bar and
                    // observe the unconsumed Escape at the next dispatch position.
                    // Do not measure/render a host modal or assert its dismissal here.
                    crate::window_chrome::sync(ui.ctx());
                    ui.scope(|ui| {
                        if app.lifecycle_blocked() {
                            ui.disable();
                        }
                        app.show_top_bar(ui);
                    });
                    if widgets::escape_pressed(ui) {
                        observer.set(true);
                    }
                } else {
                    app.logic(ui.ctx(), &mut frame);
                    app.ui(ui, &mut frame);
                }
                if let Some(mark) = mark {
                    *record.borrow_mut() = ui.ctx().pass_records_since(&mark).widgets().iter().map(|w| w.id).collect();
                }
            },
            f.app(),
        );
        let viewport = raw.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        viewport.native_pixels_per_point = Some(case.scale());
        viewport.maximized = Some(false);
        viewport.minimized = Some(false);
        viewport.fullscreen = Some(false);
        viewport.focused = Some(true);
        viewport.monitor_size = Some(vec2(2560.0, 1440.0));
        Self { raw, capture, ids }
    }
    fn frame(&mut self) {
        step(&mut self.raw);
        let app = self.raw.state();
        assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.has_build_worker());
        assert_eq!(app.session.status(), BuildStatus::Idle);
        assert!(self.raw.output().platform_output.commands.is_empty(), "synthetic viewing emitted an external/output command");
    }
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame();
        }
    }
    fn event(&mut self, e: egui::Event) {
        self.raw.input_mut().events.push(e);
        self.frames(4);
    }
    fn key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
        }
    }
    fn mouse(&mut self, pos: Pos2, pressed: bool) {
        self.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        assert_eq!(self.raw.ctx.input(|i| i.pointer.primary_down()), pressed);
    }
    fn collect(&mut self) -> Vec<Target> {
        self.capture.set(true);
        self.frame();
        self.capture.set(false);
        let ids = self.ids.borrow();
        let scale = self.raw.ctx.pixels_per_point();
        let mut nodes = vec![self.raw.kittest_state().root()];
        let mut out = Vec::new();
        while let Some(n) = nodes.pop() {
            nodes.extend(n.children().collect::<Vec<_>>().into_iter().rev());
            let Some(label) = n.label().or_else(|| n.value()) else { continue };
            let (at_id, tree) = n.locate();
            let at = n
                .bounding_box()
                .map(|r| Rect::from_min_max(pos2(r.x0 as f32 / scale, r.y0 as f32 / scale), pos2(r.x1 as f32 / scale, r.y1 as f32 / scale)));
            let id = ids
                .iter()
                .copied()
                .find(|id| id.accesskit_id() == at_id)
                .or_else(|| self.raw.ctx.memory(|m| m.focus_candidates().iter().find(|c| c.id.accesskit_id() == at_id).map(|c| c.id)));
            let mut widget = id.and_then(|id| self.raw.ctx.widget_rect_last_pass(id));
            let mut part = None;
            if widget.is_none()
                && let Some(rect) = at.filter(|r| r.is_positive())
                && let Some((owner, p)) = pho_ui::runtime::pointer::shapes_at(&self.raw.ctx, rect.center())
                    .into_iter()
                    .find_map(|(owner, p)| p.filter(|p| pho_ui::runtime::access::sub_node_id(owner, *p).accesskit_id() == at_id).map(|p| (owner, p)))
                && let Some(w) = self.raw.ctx.widget_rect_last_pass(owner)
            {
                let hit = [
                    rect.center(),
                    pos2(rect.left() + 2.0, rect.center().y),
                    pos2(rect.right() - 2.0, rect.center().y),
                    pos2(rect.center().x, rect.top() + 2.0),
                    pos2(rect.center().x, rect.bottom() - 2.0),
                ]
                .map(|v| pho_ui::runtime::pointer::shapes_at(&self.raw.ctx, v).contains(&(owner, Some(p))));
                widget = Some(w);
                part = Some((p, hit));
            }
            let widget = widget.map(|w| self.raw.ctx.layer_transform_to_global(w.layer_id).map_or(w, |t| w.transform(t)));
            out.push(Target {
                label,
                role: n.role(),
                node: at_id,
                tree,
                at,
                widget,
                part,
                disabled: n.is_disabled(),
                focused: n.is_focused(),
                toggled: n.toggled(),
            });
        }
        out
    }
    fn optional(&mut self, role: egui::Role, label: &str) -> Option<Target> {
        let mut found = self.collect().into_iter().filter(|n| n.role == role && n.label == label);
        let first = found.next();
        assert!(found.next().is_none(), "ambiguous {role:?} {label:?}");
        first
    }
    fn target(&mut self, role: egui::Role, label: &str) -> Target {
        self.optional(role, label).unwrap_or_else(|| panic!("missing {role:?} {label:?}"))
    }
    fn at(&mut self, t: &Target, action: Action) {
        self.event(egui::Event::AccessKitActionRequest(ActionRequest { action, target_node: t.node, target_tree: t.tree, data: None }));
    }
    fn hover(&mut self, t: &Target) -> Pos2 {
        assert!(t.hit(self.raw.ctx.content_rect()), "clipped/disabled {t:?}");
        let w = t.widget.unwrap();
        let p = t.rect().unwrap().center();
        self.event(egui::Event::PointerMoved(p));
        assert!(
            self.raw.ctx.read_response(w.id).is_some_and(|r| r.hovered() && r.interact_rect.contains(p))
                || pho_ui::runtime::pointer::hovers(&self.raw.ctx, w.id),
            "real hover {t:?}"
        );
        if let Some((part, _)) = t.part {
            assert_eq!(pho_ui::runtime::pointer::active_part(&self.raw.ctx, w.id), Some(part));
        }
        p
    }
    fn click(&mut self, role: egui::Role, label: &str, pointer: bool) {
        let t = self.target(role, label);
        assert!(t.hit(self.raw.ctx.content_rect()), "not reachable {t:?}");
        if pointer {
            let p = self.hover(&t);
            self.mouse(p, true);
            self.mouse(p, false);
        } else {
            self.at(&t, Action::Click);
        }
    }
    fn button(&mut self, label: &'static str, pointer: bool) {
        self.click(egui::Role::Button, i18n::t(label), pointer);
    }
    fn settle(&mut self, case: Case, pages: usize) {
        let deadline = Instant::now() + Duration::from_secs(12);
        let mut stable = 0;
        for _ in 0..600 {
            self.frame();
            let app = self.raw.state();
            assert!(app.pdf_load_notice.is_none(), "PDF load {:?}", app.pdf_load_notice);
            let ready = app.pdf.page_count() == pages
                && app.pending_pdf_load.is_none()
                && app.current_pdf_key().is_some()
                && app.pdf_freshness == PdfFreshness::Unverified
                && app.pdf.reading_texture_ready_for_test();
            stable = if ready { stable + 1 } else { 0 };
            if stable >= 6 {
                break;
            }
            assert!(Instant::now() < deadline, "reading texture barrier {}", case.name());
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(stable >= 6, "reading texture not settled");
        assert_eq!(self.raw.ctx.viewport_rect().size(), vec2(case.width as f32, case.height as f32));
        assert!(near(self.raw.ctx.pixels_per_point(), case.scale(), 0.001));
        assert_eq!(self.raw.ctx.global_style().visuals.dark_mode, case.theme == egui::Theme::Dark);
        assert_eq!(i18n::language(), case.language);
        assert!(crate::window_chrome::active(&self.raw.ctx));
    }
}

struct Proof {
    text: String,
    revision: u64,
    dirty: bool,
    caret: usize,
    cursor: (u32, u32),
    selection: Option<(PathBuf, usize, usize)>,
    key: crate::editor::PdfCacheKey,
    generation: u64,
    annotations: Vec<crate::pdf_annotations::PdfAnnotation>,
}
impl Proof {
    fn new(h: &H) -> Self {
        let a = h.raw.state();
        let d = a.session.active_document().unwrap();
        Self {
            text: d.text.clone(),
            revision: a.session.revision(),
            dirty: d.dirty,
            caret: a.cursor_char,
            cursor: a.cursor,
            selection: a.selection.clone(),
            key: a.current_pdf_key().unwrap(),
            generation: a.pdf.display_generation(),
            annotations: a.pdf.annotations().to_vec(),
        }
    }
    fn check(&self, h: &H, f: &Fixture, pages: usize, visible: bool) -> Value {
        let a = h.raw.state();
        let d = a.session.active_document().unwrap();
        assert_eq!(d.relative, "main.tex");
        assert_eq!(a.session.documents().len(), 1);
        assert_eq!((d.text.as_str(), a.session.revision(), d.dirty), (self.text.as_str(), self.revision, self.dirty));
        assert!(!a.session.has_build_worker() && !a.build_trusted && !a.autosave && !a.build_on_save && !a.quit_approved);
        assert!(a.line_editor.is_some() && a.pending.is_none() && a.dialogs.open_dialogs().is_empty());
        assert!(!a.pdf_session_built && a.pdf_input_evidence.is_none() && a.session.synctex().is_none());
        assert!(a.session.log_text().is_empty() && a.session.diagnostics().is_empty());
        assert_eq!(a.pdf_freshness, PdfFreshness::Unverified);
        assert_eq!(a.current_pdf_key().as_ref(), Some(&self.key));
        assert_eq!(a.pdf.display_generation(), self.generation);
        assert_eq!(a.pdf.annotations(), self.annotations);
        assert_eq!(a.pdf.page_count(), pages);
        assert!(a.pending_pdf_load.is_none());
        if visible {
            assert!(a.pdf.reading_texture_ready_for_test());
        }
        let mut files = Vec::new();
        let mut dirs = vec![f.project.clone()];
        while let Some(dir) = dirs.pop() {
            for e in fs::read_dir(dir).unwrap() {
                let e = e.unwrap();
                if e.file_type().unwrap().is_dir() {
                    dirs.push(e.path());
                } else {
                    assert!(e.file_type().unwrap().is_file());
                    files.push(e.path());
                }
            }
        }
        let mut expected: Vec<_> = f
            .before
            .iter()
            .map(|(n, b)| {
                let p = f.project.join(n);
                assert_eq!(&fs::read(&p).unwrap(), b, "changed {n}");
                p
            })
            .collect();
        files.sort();
        expected.sort();
        assert_eq!(files, expected, "fixture file set changed");
        let private = crate::library_directory().expect("test-private library");
        assert!(private.starts_with(std::env::temp_dir()));
        let prefs = fs::read(private.join("ui.json")).expect("actual fixture-only UI preferences");
        let persisted: crate::settings::UiSettings = serde_json::from_slice(&prefs).unwrap();
        assert_eq!(persisted, a.saved_settings);
        assert_eq!((persisted.show_left, persisted.editor_view, persisted.pane_layout), (a.show_left, a.editor_mode, a.pane_layout));
        assert!(!persisted.autosave && !persisted.build_on_save && persisted.ai.is_none());
        assert!(
            fs::read_dir(&private).unwrap().all(|e| {
                let e = e.unwrap();
                e.file_type().unwrap().is_file() && e.file_name() == "ui.json"
            }),
            "only expected private UI settings file may be written"
        );
        // Session::with_recovery creates its cooperating empty regular
        // lock at project open even for clean buffers. Require just that
        // one lock, no drafts, temporaries, links or other state files.
        let recovery = f.root.path().join("recovery");
        let mut entries = fs::read_dir(&recovery).unwrap();
        let folder = entries.next().unwrap().unwrap();
        assert!(folder.file_type().unwrap().is_dir() && entries.next().is_none());
        let mut files = fs::read_dir(folder.path()).unwrap();
        let lock = files.next().unwrap().unwrap();
        assert!(
            lock.file_name() == "lock" && lock.file_type().unwrap().is_file() && lock.metadata().unwrap().len() == 0 && files.next().is_none(),
            "private recovery changed beyond cooperating empty lock"
        );
        assert_eq!(a.session.pending_recovery_count(), 0);
        assert!(!a.session.needs_recovery_checkpoint());
        json!({"source_disk_file_set_revision_dirty_unchanged":true,"disk":f.before.iter().map(|(n,b)|json!({"relative":n,"content":digest(b)})).collect::<Vec<_>>(),
            "buffer":digest(self.text.as_bytes()),"revision":self.revision,"dirty":self.dirty,
            "caret_before":self.caret,"caret_after":a.cursor_char,"cursor_before":self.cursor,"cursor_after":a.cursor,
            "caret_and_selection_unchanged":(self.caret,self.cursor,&self.selection)==(a.cursor_char,a.cursor,&a.selection),
            "pdf_fingerprint":self.key.fingerprint,"pdf_generation":self.generation,"pdf_pages":pages,"pdf_texture_when_visible":visible,
            "runtime_idle_untrusted_no_compiler_no_output":true,"private_ui_preferences":digest(&prefs),"private_pref_mode":persisted.editor_view.is_visual(),"private_pref_panel":persisted.show_left,"private_recovery_draft_absent":true,"private_recovery_regular_empty_lock_only":true})
    }
}

fn text_paint(h: &H, t: &Target) -> Value {
    fn visit(s: &egui::Shape, clip: Rect, label: &str, region: Rect, out: &mut Vec<Value>) {
        match s {
            egui::Shape::Text(s) if s.galley.text() == label => {
                let r = s.galley.mesh_bounds.translate(s.pos.to_vec2());
                if r.intersects(region) {
                    out.push(json!({"bounds":rjson(r),"clip":rjson(clip),"elided":s.galley.elided,"fallback_ink":rgba(s.fallback_color),
                    "override_ink":s.override_text_color.map(rgba),"effective_section_inks":s.galley.job.sections.iter().map(|section|rgba(s.override_text_color.unwrap_or_else(||if section.format.color==Color32::PLACEHOLDER {s.fallback_color}else{section.format.color}))).collect::<Vec<_>>(),"opacity":s.opacity_factor,
                    "full_in_clip":!s.galley.elided && clip.expand(0.5).contains_rect(r),
                    "full_in_target":region.expand(0.5).contains_rect(r)}));
                }
            }
            egui::Shape::Vec(s) => {
                for s in s {
                    visit(s, clip, label, region, out)
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Some(r) = t.rect() {
        for s in &h.raw.output().shapes {
            visit(&s.shape, s.clip_rect, &t.label, r, &mut out);
        }
    }
    json!(out)
}
fn geometry(h: &mut H, role: egui::Role, label: &str, paint: bool) -> Value {
    let t = h.target(role, label);
    assert!(t.hit(h.raw.ctx.content_rect()), "required action geometry {t:?}");
    let mut record = t.record(h.raw.ctx.content_rect());
    if paint {
        let p = text_paint(h, &t);
        assert!(p.as_array().unwrap().iter().any(|a| a["full_in_clip"] == true), "no fully painted {label:?}: {p}");
        record["text_paint"] = p;
    }
    record
}
fn clipped_rects(h: &H) -> Vec<(&egui::epaint::RectShape, Rect)> {
    // Use a recursive borrow rather than stripping the actual paint clip.
    fn refs<'a>(s: &'a egui::Shape, clip: Rect, out: &mut Vec<(&'a egui::epaint::RectShape, Rect)>) {
        match s {
            egui::Shape::Rect(r) => out.push((r, clip)),
            egui::Shape::Vec(v) => {
                for s in v {
                    refs(s, clip, out)
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.raw.output().shapes {
        refs(&s.shape, s.clip_rect, &mut out);
    }
    out
}
fn pane(h: &H, fill: Color32, anchor: Pos2, corners: egui::CornerRadius) -> Rect {
    let (shape, clip) = clipped_rects(h)
        .into_iter()
        .filter(|(s, _)| s.fill == fill && s.rect.height() > h.raw.ctx.viewport_rect().height() / 2.0 && s.rect.contains(anchor))
        .max_by(|(a, _), (b, _)| a.rect.area().total_cmp(&b.rect.area()))
        .expect("actual painted pane");
    assert_eq!(shape.corner_radius, corners);
    assert!(clip.expand(0.5).contains_rect(shape.rect), "actual painted pane clip {clip:?} vs {:?}", shape.rect);
    shape.rect
}
fn split_panes(h: &mut H) -> Value {
    let t = theme::tokens_ctx(&h.raw.ctx);
    let round = 6;
    assert_eq!(theme::radius::PANE, 6.0);
    assert_ne!(t.rail, t.surface);
    let rail = h.target(egui::Role::Tab, i18n::t("File tree")).rect().unwrap().center();
    let left = h.target(egui::Role::Button, i18n::t("Hide panel")).rect().unwrap().center();
    let ed = h.target(egui::Role::Tab, "main.tex").rect().unwrap().center();
    let pdf = h.target(egui::Role::Button, i18n::t("Recompile")).rect().unwrap().center();
    let panes = [
        pane(h, t.rail, rail, egui::CornerRadius { nw: round, sw: round, ne: 0, se: 0 }),
        pane(h, t.surface, left, egui::CornerRadius { nw: 0, sw: 0, ne: round, se: round }),
        pane(h, t.surface, ed, egui::CornerRadius::same(round)),
        pane(h, t.canvas, pdf, egui::CornerRadius::same(round)),
    ];
    let gaps = [panes[1].left() - panes[0].right(), panes[2].left() - panes[1].right(), panes[3].left() - panes[2].right()];
    assert!(near(gaps[0], 0.0, 1.0) && near(gaps[1], 4.0, 1.0) && near(gaps[2], 4.0, 1.0));
    assert!(panes.iter().all(|p| near(p.top(), panes[0].top(), 0.5) && near(p.bottom(), panes[0].bottom(), 0.5)));
    fn visit(s: &egui::Shape, clip: Rect, c: Color32, pane: Rect, ys: &mut Vec<f32>) {
        match s {
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == c
                    && near(stroke.width, 1.0, 0.01)
                    && near(points[0].y, points[1].y, 0.01)
                    && near(points[0].x.min(points[1].x), pane.left(), 1.0)
                    && near(points[0].x.max(points[1].x), pane.right(), 1.0)
                    && near(points[0].y, pane.top() + theme::size::TAB_BAR, 2.0) =>
            {
                assert!(clip.expand(0.5).contains(points[0]) && clip.expand(0.5).contains(points[1]));
                ys.push(points[0].y);
            }
            egui::Shape::Vec(s) => {
                for s in s {
                    visit(s, clip, c, pane, ys)
                }
            }
            _ => {}
        }
    }
    let headers = panes[1..]
        .iter()
        .map(|p| {
            let mut ys = Vec::new();
            for s in &h.raw.output().shapes {
                visit(&s.shape, s.clip_rect, t.separator, *p, &mut ys);
            }
            assert_eq!(ys.len(), 1, "full header line");
            ys[0]
        })
        .collect::<Vec<_>>();
    assert!(headers.iter().copied().fold(f32::NEG_INFINITY, f32::max) - headers.iter().copied().fold(f32::INFINITY, f32::min) <= 2.0);
    json!({"rounded_pane_radius":6,"rects":panes.map(rjson),"split_gaps":gaps,"header_y":headers,"rail_fill":rgba(t.rail),"surface_fill":rgba(t.surface),"canvas_fill":rgba(t.canvas)})
}
fn essential(h: &mut H, case: Case) -> Value {
    let old = super::geometry(&h.raw, case);
    let actions = [
        (egui::Role::Button, "Layout", case.width >= 1050),
        (
            egui::Role::Button,
            if h.raw.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).is_some() {
                "More editor toolbar items"
            } else {
                "Table"
            },
            false,
        ),
        (egui::Role::RadioButton, "Code", true),
        (egui::Role::RadioButton, "Visual", true),
        (egui::Role::Button, "Recompile", true),
        (egui::Role::Button, "Compile options", false),
        (egui::Role::Button, "Hide panel", false),
        (egui::Role::Tab, "File tree", false),
    ];
    let targets = actions.into_iter().map(|(r, l, p)| geometry(h, r, i18n::t(l), p)).collect::<Vec<_>>();
    json!({"historical_named_bounds":old,"actual_targets":targets,"painted_panes":split_panes(h)})
}
/// Popup identity is bound to its exact live trigger and Area, not an
/// arbitrary retained MenuItem elsewhere in the tree.
fn popup_id(h: &H, trigger: &Target) -> egui::Id {
    let w = trigger.widget.expect("actual popup trigger");
    let response = h.raw.ctx.read_response(w.id).expect("live response");
    egui::Popup::default_response_id(&response)
}
fn popup_area(h: &H, id: egui::Id) -> Rect {
    assert!(egui::Popup::is_id_open(&h.raw.ctx, id), "exact trigger popup not open");
    let area = h.raw.ctx.memory(|m| m.area_rect(id)).expect("actual popup Area");
    assert!(area.is_finite() && area.is_positive());
    area
}
fn open_popup(h: &mut H, opener: &str) -> (Target, egui::Id) {
    assert!(!egui::Popup::is_any_open(&h.raw.ctx), "prior popup still open");
    let t = h.target(egui::Role::Button, opener);
    let id = popup_id(h, &t);
    let p = h.hover(&t);
    h.mouse(p, true);
    h.mouse(p, false);
    popup_area(h, id);
    (t, id)
}
fn popup(h: &mut H, opener: &'static str, marker_role: egui::Role, marker: &'static str) -> (Value, egui::Id) {
    let (_, id) = open_popup(h, i18n::t(opener));
    let area = popup_area(h, id);
    let nodes = h.collect();
    let owned = nodes.iter().filter(|n| n.widget.is_some_and(|w| w.layer_id.id == id)).collect::<Vec<_>>();
    let expected = owned.iter().find(|n| n.role == marker_role && n.label == i18n::t(marker)).expect("actual expected popup marker");
    assert!(expected.hit(h.raw.ctx.content_rect()) && area.expand(0.5).contains_rect(expected.rect().unwrap()));
    let records = owned
        .iter()
        .filter(|n| matches!(n.role, egui::Role::Button | egui::Role::MenuItem | egui::Role::MenuItemRadio | egui::Role::MenuItemCheckBox))
        .map(|n| {
            let mut v = n.record(h.raw.ctx.content_rect());
            v["text_paint"] = text_paint(h, n);
            v
        })
        .collect::<Vec<_>>();
    assert!(!records.is_empty());
    (
        json!({"owner_rect":rjson(area),"owner_open":true,"area_full_in_viewport":h.raw.ctx.content_rect().expand(0.5).contains_rect(area),"expected_marker":expected.record(h.raw.ctx.content_rect()),"owned_controls":records}),
        id,
    )
}
fn close_popup(h: &mut H, id: egui::Id, opener: &'static str, role: egui::Role, marker: &'static str) -> Value {
    let row = h.target(role, i18n::t(marker));
    assert!(row.widget.is_some_and(|w| w.layer_id.id == id));
    h.at(&row, Action::Focus);
    let row = h.target(role, i18n::t(marker));
    let row_widget = row.widget.unwrap();
    let row_focus =
        row.focused && (h.raw.ctx.memory(|m| m.has_focus(row_widget.id)) || pho_ui::runtime::focus::is_focused(&h.raw.ctx, row_widget.id));
    assert!(row_focus, "actual marker must own focus before Escape");
    h.key(egui::Key::Escape);
    assert!(!egui::Popup::is_id_open(&h.raw.ctx, id) && !egui::Popup::is_any_open(&h.raw.ctx), "Escape did not close current popup");
    let trigger = h.target(egui::Role::Button, i18n::t(opener));
    let w = trigger.widget.unwrap();
    assert_eq!(popup_id(h, &trigger), id);
    let egui_focus = h.raw.ctx.memory(|m| m.has_focus(w.id));
    let craft = pho_ui::runtime::focus::is_focused(&h.raw.ctx, w.id);
    json!({"closed":true,"marker_live_focus_before_escape":row_focus,"at_opener_focus":trigger.focused,"egui_opener_focus":egui_focus,"craft_opener_focus":craft,"live_return":trigger.focused&&(egui_focus||craft)})
}
fn all_focus_returned(result: &Value) -> bool {
    ["closed", "at_opener_focus", "egui_opener_focus", "craft_opener_focus"].iter().all(|key| result[*key] == true)
}

fn no_layout_focus(h: &mut H) {
    let opener = h.target(egui::Role::Button, i18n::t("Layout"));
    let id = opener.widget.unwrap().id;
    assert!(!opener.focused && !h.raw.ctx.memory(|m| m.has_focus(id)) && !pho_ui::runtime::focus::is_focused(&h.raw.ctx, id));
}

// Representative compact/wide cases in the same private shell/fixture proof.
fn layout_other_dismissals(h: &mut H, case: Case) {
    let open = |h: &mut H| open_popup(h, i18n::t("Layout")).1;

    let id = open(h);
    let row = h.target(egui::Role::MenuItem, i18n::t("Focus mode"));
    h.at(&row, Action::Focus);
    let p = egui::pos2(100.0, case.height as f32 - 45.0);
    assert!(!popup_area(h, id).contains(p));
    h.mouse(p, true);
    h.mouse(p, false);
    assert!(!egui::Popup::is_id_open(&h.raw.ctx, id));
    no_layout_focus(h);

    let id = open(h);
    let row = h.target(egui::Role::MenuItemRadio, i18n::t("Editor only"));
    h.at(&row, Action::Focus);
    h.at(&row, Action::Click);
    assert_eq!(h.raw.state().pane_layout, PaneLayout::EditorOnly);
    assert!(!egui::Popup::is_id_open(&h.raw.ctx, id));
    no_layout_focus(h);
    open(h);
    h.click(egui::Role::MenuItemRadio, i18n::t("Split view"), false);
    assert_eq!(h.raw.state().pane_layout, PaneLayout::Split);

    let id = open(h);
    h.button("Layout", false);
    assert!(!egui::Popup::is_id_open(&h.raw.ctx, id), "opener toggle closes");
    let code = h.target(egui::Role::RadioButton, i18n::t("Code"));
    h.at(&code, Action::Focus);
    h.frames(4);
    no_layout_focus(h);

    let old = open(h);
    let row = h.target(egui::Role::MenuItem, i18n::t("Focus mode"));
    h.at(&row, Action::Focus);
    let swapped = if case.width == 900 { (1366.0, 768.0) } else { (900.0, 600.0) };
    h.raw.set_size(vec2(swapped.0, swapped.1));
    h.frames(8);
    no_layout_focus(h); // a resize alone must not schedule a return
    let current = h.target(egui::Role::Button, i18n::t("Layout"));
    let current_id = popup_id(h, &current);
    if current_id != old && !egui::Popup::is_id_open(&h.raw.ctx, current_id) {
        h.key(egui::Key::Escape);
        no_layout_focus(h); // no focus transfer to the replacement opener
    }
    if egui::Popup::is_any_open(&h.raw.ctx) {
        let outside = egui::pos2(100.0, swapped.1 - 45.0);
        h.mouse(outside, true);
        h.mouse(outside, false);
    }
    h.raw.set_size(vec2(case.width as f32, case.height as f32));
    h.frames(8);

    open(h);
    let row = h.target(egui::Role::MenuItem, i18n::t("Focus mode"));
    h.at(&row, Action::Focus);
    h.raw.state_mut().palette.open();
    h.frames(4);
    assert!(h.raw.state().palette.is_open());
    h.key(egui::Key::Escape);
    assert!(!h.raw.state().palette.is_open(), "palette owns Escape");
    no_layout_focus(h);
    if egui::Popup::is_any_open(&h.raw.ctx) {
        h.mouse(p, true);
        h.mouse(p, false);
    }
    // Exercise the other real top-bar route without opening a native window.
    if case.width == 1366 {
        crate::window_chrome::configure_for_test(&h.raw.ctx, true, true);
        h.frames(6);
        assert!(!crate::window_chrome::active(&h.raw.ctx));
        let id = open(h);
        let esc = close_popup(h, id, "Layout", egui::Role::MenuItem, "Focus mode");
        assert!(all_focus_returned(&esc));
        crate::window_chrome::configure_for_test(&h.raw.ctx, true, false);
        h.frames(6);
        assert!(crate::window_chrome::active(&h.raw.ctx));
    }
}

// A modal or lifecycle owner must still be able to consume its own Escape.
fn layout_guard_probes(case: Case) {
    for lifecycle in [false, true] {
        let f = fixture(false);
        let remaining = Rc::new(Cell::new(false));
        let mut h = H::build(case, &f, false, Some(remaining.clone()));
        h.frames(8);
        let (_, id) = open_popup(&mut h, i18n::t("Layout"));
        let marker = h.target(egui::Role::MenuItem, i18n::t("Focus mode"));
        assert_eq!(marker.widget.unwrap().layer_id.id, id);
        h.at(&marker, Action::Focus);
        if lifecycle {
            let ctx = h.raw.ctx.clone();
            h.raw.state_mut().confirm(&ctx, Confirmation::RecoverDrafts);
            assert!(h.raw.state().lifecycle_blocked());
        } else {
            h.raw.state_mut().dialogs.open(dialogs::AppDialog::About);
            assert!(h.raw.state().dialog_open() && !h.raw.state().lifecycle_blocked());
        }
        assert!(egui::Popup::is_id_open(&h.raw.ctx, id));
        assert!(!remaining.get());
        h.key(egui::Key::Escape);
        assert!(remaining.get(), "top Layout consumed the overlay's Escape");
        no_layout_focus(&mut h);
        assert!(h.raw.state().dialog_open());
        let active = h.raw.state().session.active_document().unwrap();
        assert!(!active.dirty && active.text.as_bytes() == f.before[0].1);
        for (name, bytes) in &f.before {
            assert_eq!(&fs::read(f.project.join(name)).unwrap(), bytes);
        }
    }
}

fn selected(h: &mut H, label: &'static str) -> Target {
    let t = h.target(egui::Role::RadioButton, i18n::t(label));
    assert_eq!(t.toggled, Some(egui::accesskit::Toggled::True));
    assert!(t.hit(h.raw.ctx.content_rect()));
    t
}
fn face(h: &H, target: &Target, color: Color32, ink: Color32) -> Value {
    let r = target.rect().unwrap();
    let (shape, clip) =
        clipped_rects(h).into_iter().find(|(s, _)| theme::matching_face(s.rect, r) && s.fill == color).expect("actual selected/hover/pressed pill");
    assert!(clip.expand(0.5).contains_rect(shape.rect));
    let p = text_paint(h, target);
    assert!(
        p.as_array().unwrap().iter().any(|p| p["full_in_clip"] == true
            && p["full_in_target"] == true
            && p["effective_section_inks"].as_array().unwrap().iter().all(|x| x == &rgba(ink))
            && p["opacity"] == 1.0),
        "actual ink {p}"
    );
    let ratio = contrast(ink, color);
    assert!(ratio >= 4.5);
    json!({"fill":rgba(shape.fill),"ink":rgba(ink),"contrast":ratio,"paint":p,"rect":rjson(r),"face_clip":rjson(clip)})
}
fn style(h: &mut H) -> Value {
    // Use the real, selected Code segment: safe idempotent activation, never
    // press Compile, Trust, Settings, a source mutation or external action.
    let t = selected(h, "Code");
    let colors = theme::tokens_ctx(&h.raw.ctx);
    let rest = face(h, &t, colors.accent, colors.on_accent);
    let pos = h.hover(&t);
    let hover = face(h, &t, colors.accent_hover, colors.on_accent);
    h.mouse(pos, true);
    let press = face(h, &t, colors.accent_pressed, colors.on_accent);
    h.mouse(pos, false);
    h.event(egui::Event::PointerGone);
    let t = selected(h, "Code");
    h.at(&t, Action::Focus);
    let t = selected(h, "Code");
    let id = t.widget.unwrap().id;
    let native = h.raw.ctx.memory(|m| m.has_focus(id));
    let ring = clipped_rects(h).iter().any(|(s, clip)| {
        clip.expand(0.5).contains_rect(s.rect)
            && theme::matching_face(s.rect, t.rect().unwrap())
            && s.stroke.width >= 2.0
            && s.stroke.color == colors.on_accent
    });
    assert!(t.focused && native && ring, "live Code focus and ring");
    let focus_ratio = contrast(colors.on_accent, colors.accent);
    assert!(focus_ratio >= 3.0);
    let enabled_backgrounds = [colors.surface, colors.canvas, colors.frame, colors.raised];
    let ratios = enabled_backgrounds.map(|b| {
        json!({"primary":contrast(colors.text_primary,b),"secondary":contrast(colors.text_secondary,b),
        "control":contrast(colors.control_border,b),"focus":contrast(colors.focus_ring,b),"separator":contrast(colors.separator,b),
        "hover_text":contrast_rgb(rgb(colors.text_primary),composited_channels(colors.hover,b)),"pressed_text":contrast_rgb(rgb(colors.text_primary),composited_channels(colors.pressed,b))})
    });
    for r in &ratios {
        for k in ["primary", "secondary", "hover_text", "pressed_text"] {
            assert!(r[k].as_f64().unwrap() >= 4.5);
        }
        for k in ["control", "focus"] {
            assert!(r[k].as_f64().unwrap() >= 3.0);
        }
        assert!(r["separator"].as_f64().unwrap() >= 1.15);
    }
    // Actual disabled empty log Copy (already fixed in PR91), now sampled at
    // 1366/scales. This safe route never starts a compiler or invokes clipboard.
    h.button("Compile log", true);
    h.click(egui::Role::RadioButton, i18n::t("Raw log"), true);
    let copy = h.target(egui::Role::Button, i18n::t("Copy log"));
    assert!(copy.disabled && copy.full(h.raw.ctx.content_rect()) && !copy.hit(h.raw.ctx.content_rect()));
    let copy_paint = text_paint(h, &copy);
    assert!(
        copy_paint.as_array().unwrap().iter().any(|p| p["full_in_clip"] == true
            && p["full_in_target"] == true
            && p["effective_section_inks"].as_array().unwrap().iter().all(|ink| ink == &rgba(colors.disabled_text))
            && p["opacity"] == 1.0),
        "actual disabled Copy ink/clip: {copy_paint}"
    );
    let disabled_ratio = contrast(colors.disabled_text, colors.surface).min(contrast(colors.disabled_text, colors.canvas));
    assert!(disabled_ratio >= 3.0);
    let p = copy.rect().unwrap().center();
    h.event(egui::Event::PointerMoved(p));
    h.mouse(p, true);
    h.mouse(p, false);
    let copy = h.target(egui::Role::Button, i18n::t("Copy log"));
    h.at(&copy, Action::Click);
    assert!(h.raw.state().right_tab == RightTab::Log && h.raw.state().session.log_text().is_empty());
    let disabled = copy.record(h.raw.ctx.content_rect());
    h.button("Back to PDF", true);
    json!({"actual_code_rest":rest,"actual_code_hover":hover,"actual_code_held":press,"focus":{"at":t.focused,"egui":native,"ring":ring,"on_fill_contrast":focus_ratio},
        "resolved_layer_ratios":ratios,"disabled":{"target":disabled,"paint":copy_paint,"resolved_min_ink_vs_surface_canvas":disabled_ratio,"real_pointer_at_inert":true,"local_output_commands":0}})
}

#[test]
fn vux6_shell_supplemental_compact_1366_matrix() {
    isolated_child("vux6_shell_child", None);
}
#[test]
#[ignore = "exact isolated child, invoked by VUX6 parent test"]
fn vux6_shell_child() {
    isolated_start("vux6_shell_child");
    let matrix = cases(&MATRIX, &[100, 125, 150]);
    assert_eq!(matrix.len(), 36);
    let mut restored = 0;
    for case in matrix {
        let f = fixture(false);
        let mut h = H::new(case, &f, false);
        h.settle(case, 1);
        let proof = Proof::new(&h);
        let shell = essential(&mut h, case);
        let styled = (case.width == 1366).then(|| style(&mut h));
        let (trigger, role, tail) = if h.raw.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).is_some() {
            ("More editor toolbar items", egui::Role::Button, "Table")
        } else {
            ("H", egui::Role::MenuItem, "Subparagraph")
        };
        let (mut more, id) = popup(&mut h, trigger, role, tail);
        more["escape"] = close_popup(&mut h, id, trigger, role, tail);
        let (mut layout, id) = popup(&mut h, "Layout", egui::Role::MenuItem, "Focus mode");
        layout["escape"] = close_popup(&mut h, id, "Layout", egui::Role::MenuItem, "Focus mode");
        assert!(all_focus_returned(&more["escape"]), "unrelated toolbar popup lost its live opener");
        restored += usize::from(all_focus_returned(&layout["escape"]));
        h.button("Hide panel", true);
        assert!(!h.raw.state().show_left);
        let hidden = geometry(&mut h, egui::Role::Tab, i18n::t("File tree"), false);
        h.click(egui::Role::Tab, i18n::t("File tree"), true);
        assert!(h.raw.state().show_left);
        h.click(egui::Role::RadioButton, i18n::t("Visual"), true);
        assert!(h.raw.state().editor_mode.is_visual());
        let visual = geometry(&mut h, egui::Role::RadioButton, i18n::t("Visual"), true);
        selected(&mut h, "Visual");
        h.click(egui::Role::RadioButton, i18n::t("Code"), true);
        assert!(!h.raw.state().editor_mode.is_visual());
        let panels = h.raw.state().workspace_panels;
        h.button("Layout", true);
        h.click(egui::Role::MenuItem, i18n::t("Focus mode"), false);
        assert!(h.raw.state().focus_mode);
        let focus = geometry(&mut h, egui::Role::RadioButton, i18n::t("Code"), true);
        let opener = h.target(egui::Role::Button, i18n::t("Layout"));
        let id = popup_id(&h, &opener);
        if case.theme == egui::Theme::Light {
            h.at(&opener, Action::Focus);
            h.key(egui::Key::Enter);
        } else {
            h.at(&opener, Action::Click);
        }
        popup_area(&h, id);
        let returned = close_popup(&mut h, id, "Layout", egui::Role::MenuItem, "Exit focus mode");
        assert!(all_focus_returned(&returned) && h.raw.state().focus_mode, "first Escape belongs only to Layout");
        h.key(egui::Key::Escape);
        assert!(!h.raw.state().focus_mode);
        assert_eq!(h.raw.state().workspace_panels, panels);
        h.settle(case, 1);
        assert_eq!(h.raw.state().pane_layout, PaneLayout::Split);
        assert!(h.raw.state().show_left);
        if matches!(
            (case.width, case.percent, case.language, case.theme),
            (900, 100, "en", egui::Theme::Light) | (1366, 125, "vi", egui::Theme::Dark)
        ) {
            layout_guard_probes(case);
            layout_other_dismissals(&mut h, case);
            h.settle(case, 1);
        }
        // M2's known healthy Keyboard shortcuts modal, using the same EN/VI
        // profiles. The fixture only opens this safe explanatory surface.
        if case.width == 1366 && case.percent == 100 && matches!((case.language, case.theme), ("en", egui::Theme::Light) | ("vi", egui::Theme::Dark))
        {
            let (_, id) = open_popup(&mut h, i18n::t("Layout"));
            let marker = h.target(egui::Role::MenuItem, i18n::t("Focus mode"));
            assert_eq!(marker.widget.unwrap().layer_id.id, id);
            h.at(&marker, Action::Focus);
            h.raw.state_mut().shortcuts_open = true;
            h.frames(6);
            assert!(h.raw.state().host_has_dialog(dialogs::SHORTCUTS_ID));
            h.key(egui::Key::Escape);
            assert!(!h.raw.state().dialog_open());
            no_layout_focus(&mut h);
        }
        let proof = proof.check(&h, &f, 1, true);
        assert_eq!(proof["caret_and_selection_unchanged"], true);
        eprintln!(
            "VUX6 SHELL {}",
            json!({"case":case_metadata(case),"shell":shell,"style":styled,"more":more,"layout":layout,"hidden_rail":hidden,"visual":visual,"focus":focus,"proof":proof})
        );
    }
    assert_eq!(restored, 36, "Layout Escape must return AT, egui and Craft focus to its live opener");
    assert!(i18n::set_language("en"));
}

fn zoom_label(h: &H) -> String {
    format!("{:.0}%", h.raw.state().pdf.workspace_view().1 * 100.0)
}
fn zoom_row(h: &mut H, label: &'static str) {
    let zoom = zoom_label(h);
    let (_, id) = open_popup(h, &zoom);
    let l = i18n::t(label);
    for _ in 0..12 {
        let area = popup_area(h, id);
        let viewport = h.raw.ctx.content_rect();
        let nodes = h.collect();
        let owned = nodes.iter().filter(|n| n.widget.is_some_and(|w| w.layer_id.id == id)).collect::<Vec<_>>();
        let target = owned.iter().find(|n| n.role == egui::Role::MenuItem && n.label == l);
        if let Some(t) = target.filter(|t| t.hit(viewport)) {
            h.at(t, Action::Click);
            assert!(!egui::Popup::is_id_open(&h.raw.ctx, id));
            return;
        }
        // Wheel exclusively within a live registered visible menu row's
        // actual owner clip; never use a stale/clipped-out named row center.
        let anchors = owned
            .iter()
            .filter_map(|n| {
                let w = n.widget?;
                let hit = n.rect()?.intersect(w.interact_rect).intersect(area).intersect(viewport);
                (w.visible && hit.is_finite() && hit.width() > 4.0 && hit.height() > 4.0).then_some((*n, hit.center()))
            })
            .collect::<Vec<_>>();
        let (anchor, pos) = anchors.get(anchors.len() / 2).copied().expect("no visible real zoom owner row");
        let before = anchor.rect().unwrap();
        let d = if target.and_then(|t| t.rect()).is_some_and(|r| r.center().y < before.center().y) { 100.0 } else { -100.0 };
        h.event(egui::Event::PointerMoved(pos));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, d),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        let after = h
            .collect()
            .into_iter()
            .find(|n| n.role == anchor.role && n.label == anchor.label && n.widget.is_some_and(|w| w.layer_id.id == id))
            .and_then(|n| n.rect());
        assert!(after.is_none_or(|r| (r.top() - before.top()).abs() > 0.5), "real zoom menu wheel did not move its owner row");
    }
    panic!("zoom row not reachable {l}");
}
fn navigate(h: &mut H, label: &'static str, case: Case, page: usize) -> &'static str {
    let route = if let Some(t) = h.optional(egui::Role::Button, i18n::t(label)).filter(|t| t.hit(h.raw.ctx.content_rect())) {
        let p = h.hover(&t);
        h.mouse(p, true);
        h.mouse(p, false);
        "direct"
    } else {
        zoom_row(h, label);
        "zoom-overflow"
    };
    h.frames(24);
    h.settle(case, 4);
    assert_eq!(h.raw.state().pdf.workspace_view().0, page);
    route
}
fn reading(h: &H) -> (u32, f32, f32) {
    assert!(h.raw.state().pdf.reading_texture_ready_for_test());
    h.raw.state().pdf.view_anchor().unwrap()
}
fn wheel(h: &mut H, case: Case, delta: f32) {
    let t = theme::tokens_ctx(&h.raw.ctx);
    let target = h.target(egui::Role::Button, i18n::t("Recompile"));
    assert_eq!(theme::radius::PANE, 6.0);
    let p = pane(h, t.canvas, target.rect().unwrap().center(), egui::CornerRadius::same(theme::radius::PANE as u8));
    let pos = p.center();
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, delta),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.frames(24);
    h.settle(case, 4);
}
fn compact_case(c: Case) -> Case {
    if c.percent == 125 { Case { width: 1024, height: 768, ..c } } else { Case { width: 900, height: 600, ..c } }
}
fn resize(h: &mut H, c: Case) {
    h.raw.set_size(vec2(c.width as f32, c.height as f32));
    h.frames(24);
    h.settle(c, 4);
}
fn drag_pdf_splitter(h: &mut H, c: Case) -> Value {
    let rect = h
        .raw
        .get_all_by_role_and_label(egui::Role::Splitter, "Resize panel")
        .map(|n| n.rect())
        .filter(|r| r.height() > 100.0 && r.width() < 40.0)
        .max_by(|a, b| a.center().x.total_cmp(&b.center().x))
        .expect("PDF vertical splitter");
    let p = rect.center();
    let before = h.raw.state().workspace_panels[1];
    h.event(egui::Event::PointerMoved(p));
    h.mouse(p, true);
    // Real pointer drag, not assigning preferred width or an anchor.
    for i in 1..=6 {
        h.event(egui::Event::PointerMoved(p + vec2(i as f32 * 12.0, 0.0)));
    }
    h.mouse(p + vec2(72.0, 0.0), false);
    h.frames(24);
    h.settle(c, 4);
    let after = h.raw.state().workspace_panels[1];
    assert!((after - before).abs() > 20.0, "splitter failed to resize {before} -> {after}");
    json!({"before_width":before,"after_width":after,"anchor_after":reading(h)})
}
fn anchor_observation(expected: (u32, f32, f32), actual: (u32, f32, f32)) -> Value {
    // Existing PDF QA tolerance is <4 points vertically. Keep x and actual
    // deltas as evidence, without asserting equal horizontal fit on reflow.
    json!({"expected":expected,"actual":actual,"same_page":expected.0==actual.0,"vertical_delta_pdf_points":(actual.2-expected.2).abs(),
        "horizontal_delta_pdf_points":(actual.1-expected.1).abs(),"within_existing_anchor_budget":expected.0==actual.0&&(actual.2-expected.2).abs()<4.0})
}
fn multi_begin(h: &mut H, c: Case) -> Value {
    h.settle(c, 4);
    assert_eq!(h.raw.state().pdf.workspace_view().0, 1);
    let fit_before = (h.raw.state().pdf.workspace_view().2, h.raw.state().pdf.fit_height);
    zoom_row(h, "Fit width");
    h.frames(24);
    h.settle(c, 4);
    assert!(h.raw.state().pdf.workspace_view().2 && !h.raw.state().pdf.fit_height, "actual Fit width action selected");
    let next = navigate(h, "Next page", c, 2);
    let center = reading(h);
    wheel(h, c, -100.0);
    let anchor = reading(h);
    assert_eq!(anchor.0, 2);
    assert!((anchor.2 - center.2).abs() > 20.0, "wheel did not alter actual non-centred reading point");
    assert!((anchor.2 - PAGE_SIZES[1].1 as f32 / 2.0).abs() > 20.0, "anchor unexpectedly page center");
    json!({"route_next":next,"fit_width_before":fit_before.0,"fit_height_before":fit_before.1,"fit_width_after":true,"fit_height_after":false,"before_wheel":center,"reading_anchor":anchor})
}

#[test]
fn vux6_mixed_size_pdf_reading_matrix() {
    isolated_child("vux6_multipage_child", None);
}
#[test]
#[ignore = "exact isolated child, invoked by VUX6 parent test"]
fn vux6_multipage_child() {
    isolated_start("vux6_multipage_child");
    let matrix = cases(&[(1366, 768)], &[100, 125, 150]);
    assert_eq!(matrix.len(), 12);
    for case in matrix {
        let f = fixture(true);
        let mut h = H::new(case, &f, false);
        h.settle(case, 4);
        let proof = Proof::new(&h);
        let begin = multi_begin(&mut h, case);
        let anchor = reading(&h);
        let compact = compact_case(case);
        resize(&mut h, compact);
        let narrow = anchor_observation(anchor, reading(&h));
        resize(&mut h, case);
        let wide = anchor_observation(anchor, reading(&h));
        let drag = drag_pdf_splitter(&mut h, case);
        let dragged = anchor_observation(anchor, reading(&h));
        let before = reading(&h);
        wheel(&mut h, case, 80.0);
        let moved = reading(&h);
        assert!(moved.0 != before.0 || (moved.2 - before.2).abs() > 20.0, "deliberate wheel did not supersede anchor");
        resize(&mut h, compact);
        let moved_resize = anchor_observation(moved, reading(&h));
        let page = reading(&h).0 as usize;
        let (intent, to) = if page < 4 { ("Next page", page + 1) } else { ("Previous page", page - 1) };
        let next = navigate(&mut h, intent, compact, to);
        let next_anchor = reading(&h);
        resize(&mut h, case);
        let deliberate = anchor_observation(next_anchor, reading(&h));
        let previous = navigate(&mut h, "Previous page", case, (next_anchor.0 as usize).saturating_sub(1).max(1));
        let proof = proof.check(&h, &f, 4, true);
        eprintln!(
            "VUX6 MULTI {}",
            json!({"case":case_metadata(case),"compact":case_metadata(compact),"begin":begin,"narrow":narrow,"wide":wide,
            "splitter":drag,"drag_anchor":dragged,"moved_anchor":moved,"moved_resize":moved_resize,"deliberate_next":deliberate,"navigation_intent":intent,"next_route":next,"previous_route":previous,"proof":proof})
        );
        // R0 baseline deliberately records any actual anchor drift; does not
        // lower the existing separate strict anchor regression or fix runtime.
    }
    assert!(i18n::set_language("en"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Code,
    More,
    Layout,
    Visual,
    Focus,
    Hidden,
    MultiBefore,
    MultiCompact,
}
impl Scene {
    fn name(self) -> &'static str {
        match self {
            Self::Code => "code-split",
            Self::More => "more-popup",
            Self::Layout => "layout-popup",
            Self::Visual => "visual-split",
            Self::Focus => "focus-code",
            Self::Hidden => "file-panel-hidden",
            Self::MultiBefore => "multipage-before",
            Self::MultiCompact => "multipage-compact",
        }
    }
    fn multi(self) -> bool {
        matches!(self, Self::MultiBefore | Self::MultiCompact)
    }
}
fn capture_plan() -> Vec<(Scene, Case)> {
    let mut plan = Vec::new();
    plan.extend(cases(&[(1366, 768)], &[100, 125, 150]).into_iter().map(|c| (Scene::Code, c)));
    plan.extend(cases(&[(900, 600)], &[150]).into_iter().map(|c| (Scene::Code, c)));
    plan.extend(cases(&[(1024, 768)], &[125]).into_iter().map(|c| (Scene::Code, c)));
    for (s, size, scale) in [
        (Scene::More, (900, 600), 150),
        (Scene::Layout, (1024, 768), 125),
        (Scene::Visual, (1024, 768), 125),
        (Scene::Focus, (900, 600), 150),
        (Scene::Hidden, (1366, 768), 150),
        (Scene::MultiBefore, (1366, 768), 150),
        (Scene::MultiCompact, (1366, 768), 150),
    ] {
        plan.extend(cases(&[size], &[scale]).into_iter().map(|c| (s, c)));
    }
    assert_eq!(plan.len(), 48);
    plan
}
fn picture_name(scene: Scene, case: Case) -> String {
    format!("{}-{}", scene.name(), case.name())
}
fn picture_case(scene: Scene, case: Case) -> Case {
    if scene == Scene::MultiCompact { compact_case(case) } else { case }
}
fn picture_metadata(scene: Scene, case: Case) -> Value {
    json!({"name":picture_name(scene,picture_case(scene,case)),"state":scene.name(),"case":case_metadata(picture_case(scene,case)),"source_case":case_metadata(case)})
}
fn private_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX6_FINAL_PICTURES").expect("fresh ignored private target/vux6-final-* directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let info = fs::symlink_metadata(&out).unwrap();
    assert!(info.is_dir());
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux6-final-"));
    assert!(fs::read_dir(&out).unwrap().next().is_none());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(info.permissions().mode() & 0o077, 0);
    }
    out
}
fn write_bytes(path: &Path, bytes: &[u8]) {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
    file.write_all(bytes).unwrap();
    file.flush().unwrap();
}
#[test]
#[ignore = "writes final synthetic UI evidence only to a fresh private ignored directory"]
fn vux6_final_synthetic_pictures() {
    let out = private_output();
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    isolated_child("vux6_raster_child", Some(&out));
}
#[test]
#[ignore = "exact isolated child, invoked by explicit private VUX6 raster wrapper"]
fn vux6_raster_child() {
    isolated_start("vux6_raster_child");
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_output();
    let plan = capture_plan();
    write_json(&out.join("plan.json"), &json!(plan.iter().map(|&(s, c)| picture_metadata(s, c)).collect::<Vec<_>>()));
    let one = super::super::synthetic_text_preview_pdf("PHOTypesetSample");
    let multi = multipage();
    write_bytes(&out.join("fixture-single.pdf"), &one);
    write_bytes(&out.join("fixture-mixed-four.pdf"), &multi);
    let _gpu = crate::snapshots::gpu_lock();
    for (scene, case) in plan {
        let pages = if scene.multi() { 4 } else { 1 };
        let f = fixture(scene.multi());
        let mut h = H::new(case, &f, true);
        h.settle(case, pages);
        let proof = Proof::new(&h);
        let (view, visible) = match scene {
            Scene::Code => (essential(&mut h, case), true),
            Scene::More => (popup(&mut h, "More editor toolbar items", egui::Role::Button, "Math").0, true),
            Scene::Layout => (popup(&mut h, "Layout", egui::Role::MenuItem, "Focus mode").0, true),
            Scene::Visual => {
                h.click(egui::Role::RadioButton, i18n::t("Visual"), false);
                assert!(h.raw.state().editor_mode.is_visual());
                h.settle(case, pages);
                (geometry(&mut h, egui::Role::RadioButton, i18n::t("Visual"), true), true)
            }
            Scene::Focus => {
                h.button("Layout", true);
                h.click(egui::Role::MenuItem, i18n::t("Focus mode"), false);
                assert!(h.raw.state().focus_mode);
                (geometry(&mut h, egui::Role::RadioButton, i18n::t("Code"), true), false)
            }
            Scene::Hidden => {
                h.button("Hide panel", true);
                assert!(!h.raw.state().show_left);
                h.settle(case, pages);
                (geometry(&mut h, egui::Role::Tab, i18n::t("File tree"), false), true)
            }
            Scene::MultiBefore | Scene::MultiCompact => {
                let begin = multi_begin(&mut h, case);
                let anchor = reading(&h);
                if scene == Scene::MultiCompact {
                    resize(&mut h, compact_case(case));
                }
                (json!({"begin":begin,"anchor":anchor_observation(anchor,reading(&h)),"geometry":essential(&mut h,picture_case(scene,case))}), true)
            }
        };
        let image = crate::snapshots::render(&mut h.raw).expect("VUX6 requires real renderer");
        let shown = picture_case(scene, case);
        assert_eq!(image.dimensions(), (physical(shown)[0], physical(shown)[1]));
        let mut r = picture_metadata(scene, case);
        r["geometry"] = view;
        r["proof"] = proof.check(&h, &f, pages, visible);
        let name = picture_name(scene, shown);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        write_json(&out.join(format!("{name}.json")), &r);
        eprintln!("VUX6 PICTURE PASS {name}");
    }
    assert!(i18n::set_language("en"));
}

// cfg(test) settings root is PID-scoped, not test-scoped. The app's actual
// ui.json writes during Code/Visual/panel changes must never race other tests.
// Both runtime matrices and optional pictures run exact children in new roots.
fn isolated_start(name: &str) {
    assert_eq!(std::env::var("VUX6_CHILD").as_deref(), Ok(name));
    let library = crate::library_directory().unwrap();
    assert!(library.starts_with(std::env::temp_dir()) && !library.exists());
}
fn isolated_child(name: &str, out: Option<&Path>) {
    let root = tempfile::tempdir().unwrap();
    for dir in ["tmp", "home", "cache", "config", "state", "data", "runtime", "no-execs"] {
        fs::create_dir(root.path().join(dir)).unwrap();
    }
    let child = format!("{}::{name}", module_path!().split_once("::").unwrap().1);
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.env_clear()
        .args(["--ignored", "--exact", &child, "--test-threads=1", "--nocapture"])
        .env("VUX6_CHILD", name)
        .env("TMPDIR", root.path().join("tmp"))
        .env("TMP", root.path().join("tmp"))
        .env("TEMP", root.path().join("tmp"))
        .env("HOME", root.path().join("home"))
        .env("USERPROFILE", root.path().join("home"))
        .env("LOCALAPPDATA", root.path().join("data"))
        .env("XDG_RUNTIME_DIR", root.path().join("runtime"))
        .env("XDG_CACHE_HOME", root.path().join("cache"))
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("XDG_STATE_HOME", root.path().join("state"))
        .env("XDG_DATA_HOME", root.path().join("data"))
        .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.path().join("denied-session.sock").display()))
        .env("DBUS_SYSTEM_BUS_ADDRESS", format!("unix:path={}", root.path().join("denied-system.sock").display()))
        .env("PATH", root.path().join("no-execs"))
        .env("LANG", "C.UTF-8");
    #[cfg(windows)]
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", system_root);
    }
    if let Some(out) = out {
        cmd.env("VUX6_FINAL_PICTURES", out).env("REQUIRE_SNAPSHOTS", "1");
        // Explicit renderer selection only; do not inherit credentials, user
        // paths/preferences, network/proxy vars or an UPDATE_SNAPSHOTS flag.
        for k in ["VK_ICD_FILENAMES", "VK_DRIVER_FILES", "WGPU_BACKEND", "LP_NUM_THREADS"] {
            if let Some(v) = std::env::var_os(k) {
                cmd.env(k, v);
            }
        }
    }
    let result = cmd.output().expect("exact isolated VUX6 test child");
    print!("{}", String::from_utf8_lossy(&result.stdout));
    eprint!("{}", String::from_utf8_lossy(&result.stderr));
    assert!(result.status.success(), "isolated VUX6 child failed: {}", result.status);
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"), "exact child did not run");
}
