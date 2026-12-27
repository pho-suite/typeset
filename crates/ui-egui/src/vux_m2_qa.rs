//! M2 R0: current command/route reconciliation with private synthetic UI.
//! No enabled build/save/export/picker/Settings/keychain/provider/Git/MCP/
//! install/registry route is ever activated. No production or golden change.
use super::*;
use crate::palette::Command as C;
use egui::{Role, accesskit::Action};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug)]
enum Gate {
    Always,
    Project,
    Document,
    ActiveDirty,
    AnyDirty,
    IdleProject,
    Running,
    Pdf,
    Export,
}
#[derive(Clone, Copy)]
struct Spec {
    command: C,
    id: &'static str,
    en: &'static str,
    vi: &'static str,
    keys: Option<&'static str>,
    gate: Gate,
}
const fn spec(command: C, id: &'static str, en: &'static str, vi: &'static str, keys: Option<&'static str>, gate: Gate) -> Spec {
    Spec { command, id, en, vi, keys, gate }
}
// Independent pinned public contract; do not manufacture expectations from
// Command::ALL, palette_entries(), i18n::t() or the chord helper under test.
const SPECS: [Spec; 22] = [
    spec(C::Compile, "build.run", "Compile", "Biên dịch", Some("Enter"), Gate::IdleProject),
    spec(C::CancelBuild, "build.cancel", "Stop compiling", "Dừng biên dịch", None, Gate::Running),
    spec(C::Save, "file.save", "Save", "Lưu", Some("S"), Gate::ActiveDirty),
    spec(C::SaveAll, "file.save_all", "Save all", "Lưu tất cả", Some("Shift+S"), Gate::AnyDirty),
    spec(C::Find, "editor.find", "Find…", "Tìm…", Some("F"), Gate::Document),
    spec(C::FindReplace, "editor.replace", "Find and replace…", "Tìm và thay thế…", Some("Shift+F"), Gate::Document),
    spec(C::FindInProject, "project.search", "Find in project…", "Tìm trong dự án…", Some("Shift+G"), Gate::Project),
    spec(C::ShowPdf, "ui.show_pdf", "Show PDF", "Hiện PDF", Some("Shift+P"), Gate::Project),
    spec(C::ShowLog, "ui.show_log", "Show compile log", "Hiện log biên dịch", Some("Shift+L"), Gate::Project),
    spec(C::OpenProject, "project.open", "Open project…", "Mở dự án…", Some("O"), Gate::Always),
    spec(C::NewFromTemplate, "ui.new_from_template", "New from template…", "Tạo từ mẫu…", None, Gate::Always),
    spec(C::AiAgent, "ui.ai_agent", "AI multi-file edit…", "Chỉnh sửa nhiều tệp bằng AI…", None, Gate::Project),
    spec(C::Settings, "ui.settings", "Settings…", "Cài đặt…", None, Gate::Always),
    spec(C::History, "ui.history", "History…", "Lịch sử…", None, Gate::Project),
    spec(C::WordCount, "document.stats", "Word count", "Đếm từ", None, Gate::Document),
    spec(C::CheckSpelling, "spell.check", "Check spelling…", "Kiểm tra chính tả…", None, Gate::Document),
    spec(C::DownloadSource, "project.export_zip", "Download source (.zip)…", "Tải mã nguồn (.zip)…", None, Gate::Project),
    spec(C::ExportPdf, "ui.export_pdf", "Export PDF…", "Xuất PDF…", None, Gate::Export),
    spec(C::ZoomIn, "ui.zoom_in", "Zoom in", "Phóng to", Some("="), Gate::Pdf),
    spec(C::ZoomOut, "ui.zoom_out", "Zoom out", "Thu nhỏ", Some("-"), Gate::Pdf),
    spec(C::FitWidth, "ui.fit_width", "Fit width", "Vừa chiều rộng", Some("0"), Gate::Pdf),
    spec(C::Dashboard, "ui.dashboard", "Dashboard", "Bảng điều khiển", None, Gate::Always),
];
impl Spec {
    fn label(self, locale: &str) -> &'static str {
        if locale == "vi" { self.vi } else { self.en }
    }
    fn chord(self) -> Option<String> {
        self.keys.map(|keys| if cfg!(target_os = "macos") { format!("⌘{}", keys.replace("Shift+", "⇧")) } else { format!("Ctrl+{keys}") })
    }
}
fn command_spec(command: C) -> Spec {
    *SPECS.iter().find(|s| s.command == command).unwrap()
}
const SAFE: [C; 10] =
    [C::Find, C::FindReplace, C::FindInProject, C::ShowPdf, C::ShowLog, C::History, C::WordCount, C::ZoomIn, C::ZoomOut, C::FitWidth];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Empty,
    NoPdf,
    Clean,
    DirtyActive,
    DirtyHidden,
    NoActive,
    Typst,
    PendingPdf,
    StalePdf,
}
impl State {
    const ALL: [Self; 9] =
        [Self::Empty, Self::NoPdf, Self::Clean, Self::DirtyActive, Self::DirtyHidden, Self::NoActive, Self::Typst, Self::PendingPdf, Self::StalePdf];
    fn name(self) -> &'static str {
        match self {
            Self::Empty => "no-project",
            Self::NoPdf => "project-no-pdf",
            Self::Clean => "clean-pdf",
            Self::DirtyActive => "dirty-active",
            Self::DirtyHidden => "dirty-hidden",
            Self::NoActive => "no-active",
            Self::Typst => "typst",
            Self::PendingPdf => "actual-pdf-pending",
            Self::StalePdf => "cancelled-stale-pdf",
        }
    }
    fn facts(self) -> Facts {
        Facts {
            project: self != Self::Empty,
            document: !matches!(self, Self::Empty | Self::NoActive),
            dirty: self == Self::DirtyActive,
            any_dirty: matches!(self, Self::DirtyActive | Self::DirtyHidden),
            // No running compiler is fabricated or invoked. Running-only
            // availability is a static code audit, not an executed branch.
            running: false,
            pdf: !matches!(self, Self::Empty | Self::NoPdf),
            // Replaced artifact bytes are not exportable even while the old
            // painted preview survives a cancelled replacement load.
            export: !matches!(self, Self::Empty | Self::NoPdf | Self::PendingPdf | Self::StalePdf),
            current_pdf: !matches!(self, Self::Empty | Self::NoPdf | Self::PendingPdf | Self::StalePdf),
            pending: self == Self::PendingPdf,
        }
    }
}
#[derive(Clone, Copy, Debug)]
struct Facts {
    project: bool,
    document: bool,
    dirty: bool,
    any_dirty: bool,
    running: bool,
    pdf: bool,
    export: bool,
    current_pdf: bool,
    pending: bool,
}
impl Facts {
    fn enabled(self, gate: Gate) -> bool {
        match gate {
            Gate::Always => true,
            Gate::Project => self.project,
            Gate::Document => self.document,
            Gate::ActiveDirty => self.dirty,
            Gate::AnyDirty => self.any_dirty,
            Gate::IdleProject => self.project && !self.running,
            Gate::Running => self.running,
            Gate::Pdf => self.pdf,
            Gate::Export => self.export,
        }
    }
    fn verify(self, app: &PhoTypesetApp) {
        assert_eq!(app.session.project().is_some(), self.project);
        assert_eq!(app.session.active_document().is_some(), self.document);
        assert_eq!(app.session.active_document().is_some_and(|d| d.dirty), self.dirty);
        assert_eq!(app.any_dirty(), self.any_dirty);
        assert_eq!(app.session.status().is_running(), self.running);
        assert_eq!(app.loaded_pdf.is_some(), self.pdf);
        assert_eq!(app.pending_pdf_load.is_some(), self.pending);
        assert_eq!(app.can_export_preview(), self.export);
        assert_eq!(app.current_pdf_key().is_some(), self.current_pdf);
        assert!(!app.session.has_build_worker());
    }
}

fn setup(case: Case, state: State) -> (Fixture, MenuHarness) {
    let mut f = fixture(if state == State::Typst { MenuState::Typst } else { MenuState::Latex });
    if state == State::NoPdf {
        fs::remove_file(f.project.join("main.pdf")).unwrap();
        f.before.retain(|(name, _)| name != "main.pdf");
    }
    assert!(i18n::set_language(case.language));
    let ctx = crate::snapshots::context();
    ctx.set_theme(case.theme);
    crate::window_chrome::configure_for_test(&ctx, state != State::Empty, false);
    let mut app = if state == State::Empty {
        let mut a = PhoTypesetApp::empty();
        a.session = Session::with_recovery(f.root.path().join("recovery"));
        a.line_editor = Some(line_editor::LineEditor::default());
        a.autosave = false;
        a.build_on_save = false;
        a.screen = Screen::Editor;
        a
    } else {
        f.app()
    };
    let theme = if case.theme == egui::Theme::Dark { crate::settings::ThemeChoice::Dark } else { crate::settings::ThemeChoice::Light };
    app.saved_settings =
        crate::settings::UiSettings { theme, language: Some(case.language.into()), autosave: false, ..crate::settings::UiSettings::default() };
    let capture = Rc::new(Cell::new(false));
    let ids = Rc::new(RefCell::new(Vec::new()));
    let (want, record) = (capture.clone(), ids.clone());
    let mut frame = eframe::Frame::_new_kittest();
    let mut raw = Harness::builder()
        .with_context(ctx)
        .with_size(vec2(case.width as f32, case.height as f32))
        .with_pixels_per_point(case.scale())
        .with_theme(case.theme)
        .with_step_dt(1. / 60.)
        .with_render_cursor(false)
        .build_ui_state(
            move |ui, app: &mut PhoTypesetApp| {
                let mark = want.get().then(|| ui.ctx().pass_mark());
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
                if let Some(mark) = mark {
                    let mut seen = HashSet::new();
                    *record.borrow_mut() = ui.ctx().pass_records_since(&mark).widgets().iter().map(|w| w.id).filter(|id| seen.insert(*id)).collect();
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
    viewport.monitor_size = Some(vec2(2560., 1440.));
    if state.facts().pdf {
        settled(&mut raw, case);
    }
    let mut h = MenuHarness { raw, capture, ids, audit_outputs: true, audited_steps: 0 };
    match state {
        State::DirtyActive | State::DirtyHidden => {
            if state == State::DirtyHidden {
                h.raw.state_mut().open_file(f.project.join("sections/method.tex"));
            }
            h.raw.state_mut().session.execute("file.insert", &json!({"offset":0,"text":"Synthetic M2 unsaved memory only\n"})).unwrap();
            h.raw.state_mut().activate_document();
            if state == State::DirtyHidden {
                h.raw.state_mut().open_file(f.project.join("main.tex"));
            }
        }
        State::NoActive => {
            assert!(h.raw.state_mut().session.close_document(0));
            h.raw.state_mut().activate_document();
        }
        State::PendingPdf | State::StalePdf => {
            // Existing actual PDF worker pause/cancel test path. This is
            // never a compiler or a fabricated running BuildStatus.
            let previous = (h.raw.state().pdf.page_count(), h.raw.state().loaded_pdf_fingerprint.clone(), h.raw.state().pdf.display_generation());
            assert_eq!(previous.0, 1);
            assert!(previous.1.is_some() && h.raw.state().current_pdf_key().is_some());
            h.raw.state_mut().pdf.pause_load_for_test(true);
            let pdf = super::super::super::synthetic_preview_pdf(2);
            fs::write(f.project.join("main.pdf"), &pdf).unwrap();
            f.before.iter_mut().find(|(n, _)| n == "main.pdf").unwrap().1 = pdf;
            h.raw.state_mut().load_pdf();
            h.frames();
            assert!(h.raw.state().pending_pdf_load.is_some() && h.raw.state().pdf.page_count() == 1);
            if state == State::StalePdf {
                let target = unique(&mut h, Role::Button, "Cancel PDF loading");
                access(&mut h, &target, Action::Click);
                assert!(h.raw.state().pending_pdf_load.is_none());
                h.raw.state_mut().pdf.pause_load_for_test(false);
                h.frames();
                let app = h.raw.state();
                assert_eq!(app.pdf.page_count(), previous.0);
                assert_eq!(app.loaded_pdf_fingerprint, previous.1);
                assert_eq!(app.pdf.display_generation(), previous.2);
                assert!(app.loaded_pdf.is_some() && app.pending_pdf_load.is_none());
                assert!(app.current_pdf_key().is_none() && !app.can_export_preview());
            }
        }
        _ => (),
    }
    h.frames();
    if matches!(state, State::DirtyActive | State::DirtyHidden) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while h.raw.state().session.needs_recovery_checkpoint() {
            assert!(Instant::now() < deadline, "private synthetic dirty recovery setup did not settle");
            h.frames();
            std::thread::sleep(Duration::from_millis(20));
        }
        h.frames();
        assert!(h.raw.state().recovery_error.is_none());
    }
    state.facts().verify(h.raw.state());
    assert_eq!(h.raw.state().is_typst(), state == State::Typst);
    (f, h)
}

type Tree = Option<BTreeMap<PathBuf, Option<Vec<u8>>>>;
fn tree(root: &Path) -> Tree {
    if !root.exists() {
        return None;
    }
    let mut out = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let meta = fs::symlink_metadata(&dir).unwrap();
        assert!(meta.is_dir() && !meta.file_type().is_symlink());
        out.insert(dir.strip_prefix(root).unwrap().to_owned(), None);
        for entry in fs::read_dir(dir).unwrap() {
            let e = entry.unwrap();
            let path = e.path();
            let kind = e.file_type().unwrap();
            assert!(!kind.is_symlink());
            if kind.is_dir() {
                dirs.push(path);
            } else {
                assert!(kind.is_file() && e.metadata().unwrap().len() <= 8 * 1024 * 1024);
                out.insert(path.strip_prefix(root).unwrap().to_owned(), Some(fs::read(path).unwrap()));
            }
        }
    }
    Some(out)
}
fn without_ui_json(t: Tree) -> Tree {
    t.and_then(|mut m| {
        m.remove(Path::new("ui.json"));
        if m.len() == 1 && m.get(Path::new("")) == Some(&None) { None } else { Some(m) }
    })
}
struct Proof {
    source: SourceProof,
    project: Tree,
    recovery: Tree,
    history: Tree,
    private: Tree,
    library: PathBuf,
    settings: crate::settings::UiSettings,
    loaded_fingerprint: Option<String>,
    pending_pdf: bool,
    pages: usize,
}
impl Proof {
    fn new(h: &MenuHarness, f: &Fixture) -> Self {
        let app = h.raw.state();
        let library = crate::library_directory().unwrap();
        assert!(library.starts_with(std::env::temp_dir()));
        Self {
            source: SourceProof::new(app),
            project: tree(&f.project),
            recovery: tree(&f.root.path().join("recovery")),
            history: tree(&f.root.path().join("history")),
            private: tree(&library),
            library,
            settings: app.saved_settings.clone(),
            loaded_fingerprint: app.loaded_pdf_fingerprint.clone(),
            pending_pdf: app.pending_pdf_load.is_some(),
            pages: app.pdf.page_count(),
        }
    }
    fn unchanged(&self, h: &MenuHarness, f: &Fixture, allow_layout: bool) {
        let app = h.raw.state();
        assert_eq!(self.source, SourceProof::new(app), "source or accepted PDF identity changed");
        assert_eq!(self.project, tree(&f.project), "private fixture files changed");
        assert_eq!(self.recovery, tree(&f.root.path().join("recovery")), "private recovery state changed");
        assert_eq!(self.history, tree(&f.root.path().join("history")), "private history state changed");
        assert_eq!(self.loaded_fingerprint, app.loaded_pdf_fingerprint);
        assert_eq!(self.pending_pdf, app.pending_pdf_load.is_some());
        assert_eq!(self.pages, app.pdf.page_count());
        assert!(!app.autosave && !app.build_on_save && !app.build_trusted && !app.session.status().is_running() && !app.session.has_build_worker());
        assert!(app.ai_config.is_none() && app.ai_settings.is_none() && app.store.is_none() && app.pending.is_none() && !app.quit_approved);
        if allow_layout {
            let mut expected = self.settings.clone();
            expected.pane_layout = app.saved_settings.pane_layout;
            expected.show_left = app.saved_settings.show_left;
            assert_eq!(expected, app.saved_settings, "only existing private layout settings can change");
            let after = tree(&self.library);
            assert_eq!(without_ui_json(self.private.clone()), without_ui_json(after.clone()), "private non-UI preference files changed");
            let old_ui = self.private.as_ref().and_then(|t| t.get(Path::new("ui.json"))).cloned().flatten();
            let new_ui = after.and_then(|mut t| t.remove(Path::new("ui.json"))).flatten();
            // This child owns its private library, but different synthetic
            // fixtures start with matching in-memory saved preferences. An
            // unchanged private ui.json may still contain the previous
            // fixture's values. Prove the actual write only if bytes changed.
            if old_ui != new_ui {
                let bytes = new_ui.expect("layout did not remove private preferences");
                let written: crate::settings::UiSettings = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(written, app.saved_settings, "existing test-only layout write matches actual preferences");
            }
        } else {
            assert_eq!(self.settings, app.saved_settings);
            assert_eq!(self.private, tree(&self.library), "unexpected test-only settings/registry write");
        }
    }
}

/// Optional geometry is not a claim that an AT node can be pointer-hit.
#[derive(Clone)]
struct Observed {
    label: String,
    role: Role,
    at: egui::accesskit::NodeId,
    tree: egui::accesskit::TreeId,
    widget: Option<egui::WidgetRect>,
    at_bounds: Option<egui::Rect>,
    disabled: bool,
    focused: bool,
    selected: Option<bool>,
    toggled: Option<egui::accesskit::Toggled>,
    value: Option<String>,
}
impl Observed {
    fn record(&self, h: &MenuHarness) -> Value {
        json!({"label":self.label,"role":format!("{:?}",self.role),"at_node":self.at.0,"at_bounds":self.at_bounds.map(bounds),
            "widget":self.widget.map(|w|bounds(w.rect)),"clip":self.widget.map(|w|bounds(w.interact_rect)),
            "observation":if self.widget.is_some(){"at-and-widget"}else{"at-only"},
            "disabled":self.disabled,"widget_enabled":self.widget.map(|w|w.enabled),"selected":self.selected,"toggled":self.toggled.map(|t|format!("{t:?}")),
            "at_focus":self.focused,"egui_focus":self.widget.map(|w|h.raw.ctx.memory(|m|m.focused())==Some(w.id)),
            "craft_focus":self.widget.map(|w|pho_ui::runtime::focus::is_focused(&h.raw.ctx,w.id)),"value":self.value})
    }
}
fn observed(h: &mut MenuHarness) -> Vec<Observed> {
    h.capture.set(true);
    h.audited_step();
    h.capture.set(false);
    let ids = h.ids.borrow();
    let scale = h.raw.ctx.pixels_per_point();
    let mut nodes = vec![h.raw.kittest_state().root()];
    let mut out = Vec::new();
    while let Some(n) = nodes.pop() {
        nodes.extend(n.children());
        let Some(label) = n.label().or_else(|| if n.role() == Role::Label { n.value() } else { None }) else { continue };
        let (at, tree) = n.locate();
        let widget = ids
            .iter()
            .find(|id| id.accesskit_id() == at)
            .and_then(|id| h.raw.ctx.widget_rect_last_pass(*id))
            .map(|w| h.raw.ctx.layer_transform_to_global(w.layer_id).map_or(w, |t| w.transform(t)));
        let at_bounds = n
            .bounding_box()
            .map(|r| egui::Rect::from_min_max(pos2(r.x0 as f32 / scale, r.y0 as f32 / scale), pos2(r.x1 as f32 / scale, r.y1 as f32 / scale)));
        out.push(Observed {
            label,
            role: n.role(),
            at,
            tree,
            widget,
            at_bounds,
            disabled: n.is_disabled(),
            focused: n.is_focused(),
            selected: n.is_selected(),
            toggled: n.toggled(),
            value: n.value(),
        });
    }
    out
}
fn unique(h: &mut MenuHarness, role: Role, label: &'static str) -> Observed {
    let name = i18n::t(label);
    let mut found = observed(h).into_iter().filter(|r| r.role == role && r.label == name).collect::<Vec<_>>();
    assert_eq!(found.len(), 1, "unique actual UI {role:?} {name:?}");
    let r = found.pop().unwrap();
    assert!(!r.disabled);
    r
}
fn access(h: &mut MenuHarness, t: &Observed, action: Action) {
    assert!(!t.disabled);
    h.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action, target_node: t.at, target_tree: t.tree, data: None }));
}
fn click(h: &mut MenuHarness, t: &Observed) -> Value {
    assert!(!t.disabled);
    let w = t.widget.expect("actual registered pointer control");
    let p = w.rect.center();
    assert!(
        w.enabled
            && w.sense.senses_click()
            && w.interact_rect.expand(0.5).contains_rect(w.rect)
            && h.raw.ctx.content_rect().contains(p)
            && w.interact_rect.contains(p)
    );
    h.event(egui::Event::PointerMoved(p));
    let egui = h.raw.ctx.read_response(w.id).is_some_and(|r| r.hovered());
    let craft = pho_ui::runtime::pointer::hovers(&h.raw.ctx, w.id);
    assert!(egui || craft, "no actual pointer hover for {:?}", t.label);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    json!({"pointer":[p.x,p.y],"egui_hover":egui,"craft_hover":craft})
}
fn shortcut(h: &mut MenuHarness, key: egui::Key, shift: bool) {
    // Only explicit harmless keys. Never send global Open/Save/Compile,
    // even to an apparently disabled UI.
    assert!(matches!(
        key,
        egui::Key::F | egui::Key::G | egui::Key::K | egui::Key::L | egui::Key::P | egui::Key::Equals | egui::Key::Minus | egui::Key::Num0
    ));
    let mods = egui::Modifiers::COMMAND | if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
    h.event(egui::Event::ModifiersChanged(mods));
    for pressed in [true, false] {
        h.event(egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: mods });
    }
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
}
fn text_paint(h: &MenuHarness, region: Option<egui::Rect>, text: &str) -> Value {
    fn scan(shape: &egui::Shape, clip: egui::Rect, region: egui::Rect, text: &str, out: &mut Vec<Value>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                let ink = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                if ink.is_finite() && region.expand(1.).contains(ink.center()) {
                    out.push(
                        json!({"ink":bounds(ink),"clip":bounds(clip),"inside_clip":clip.expand(0.5).contains_rect(ink),"elided":t.galley.elided}),
                    );
                }
            }
            egui::Shape::Vec(s) => {
                for s in s {
                    scan(s, clip, region, text, out)
                }
            }
            _ => (),
        }
    }
    let mut m = Vec::new();
    if let Some(r) = region {
        for shape in &h.raw.output().shapes {
            scan(&shape.shape, shape.clip_rect, r, text, &mut m);
        }
    }
    json!({"region_known":region.is_some(),"matching_paint_observed":region.map(|_|!m.is_empty()),"matches":m})
}
fn observe_alias(h: &mut MenuHarness, popup: Id, label: &'static str, enabled: bool) -> Value {
    let rows = h.menu(popup);
    let found = rows.iter().filter(|r| r.label == i18n::t(label)).collect::<Vec<_>>();
    // Do not turn an absent AT/widget into a successful disabled hit.
    if found.len() != 1 {
        let retained = observed(h)
            .into_iter()
            .filter(|r| {
                r.label == i18n::t(label)
                    && matches!(r.role, Role::Button | Role::MenuItem | Role::MenuItemRadio | Role::MenuItemCheckBox | Role::CheckBox)
            })
            .collect::<Vec<_>>();
        return json!({"label":label,"expected_enabled":enabled,"observation":if found.is_empty(){"absent-from-widget-inventory"}else{"ambiguous"},
            "widget_inventory_matches":found.len(),"retained_at_candidates":retained.iter().map(|r| {
                let mut record=r.record(h);
                record["in_current_popup"]=json!(r.widget.map(|w|w.layer_id.id==popup));
                record
            }).collect::<Vec<_>>()});
    }
    let row = found[0];
    assert_eq!(!row.disabled, enabled, "actual alias predicate {label}");
    json!({"label":label,"expected_enabled":enabled,"in_current_menu_popup":true,"observed":row.record(h.raw.ctx.content_rect())})
}
fn alias_group(h: &mut MenuHarness, r: RootMenu, group: Option<&'static str>, leaves: &[(&'static str, bool)]) -> Value {
    h.dismiss();
    let popup = if let Some(group) = group { open_group(h, r, group, true) } else { h.open(r) };
    let observations = leaves.iter().map(|(label, enabled)| observe_alias(h, popup, label, *enabled)).collect::<Vec<_>>();
    h.dismiss();
    json!({"root":r.label(),"group":group,"leaves":observations})
}
fn catalog_matrix() {
    assert_eq!(C::ALL, SPECS.map(|s| s.command).as_slice());
    let mut ids = HashSet::new();
    for s in SPECS {
        assert!(ids.insert(s.id));
        assert_eq!(s.command.id(), s.id);
        assert_eq!(C::from_id(s.id), Some(s.command));
        assert_eq!(C::from_json(s.id), Some(s.command));
        assert_eq!(C::from_json(&json!(s.id).to_string()), Some(s.command));
        assert_eq!(C::from_json(&json!({"id":s.id}).to_string()), Some(s.command));
        assert_eq!(C::from_json(&s.command.as_json()), Some(s.command));
        assert!(s.id.starts_with("ui.") || pho_typeset_engine::commands().iter().any(|(id, _)| *id == s.id));
    }
    for text in ["no.such.command", "{not json}", "{}", "[]", "null", "{\u{22}id\u{22}:5}"] {
        assert!(C::from_json(text).is_none());
    }
    for state in State::ALL {
        for (locale, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
            let case = Case { width: 900, height: 600, percent: 100, language: locale, theme };
            let (f, mut h) = setup(case, state);
            let proof = Proof::new(&h, &f);
            let facts = state.facts();
            let entries = h.raw.state().palette_entries();
            assert_eq!(entries.len(), 22);
            let mut records = Vec::new();
            for (s, e) in SPECS.iter().zip(entries.iter()) {
                assert_eq!(e.command, s.command);
                assert_eq!(e.label, s.en);
                assert_eq!(i18n::t(e.label), s.label(locale));
                assert_eq!(e.shortcut, s.chord());
                assert_eq!(e.enabled, facts.enabled(s.gate), "predicate {state:?}/{}", s.id);
                assert_eq!(h.raw.state().command_enabled(s.command), e.enabled);
                records.push(json!({"id":s.id,"label":s.label(locale),"chord":s.chord(),"gate":format!("{:?}",s.gate),"enabled":e.enabled}));
            }
            // Safe negative dispatch only: a disabled zoom or an unknown
            // textual ID cannot invoke any write/picker/compiler route.
            if !facts.pdf {
                assert!(!h.raw.state().command_enabled(C::ZoomIn));
                let ctx = h.raw.ctx.clone();
                assert!(h.raw.state_mut().run_command_json(&ctx, "ui.zoom_in").is_err());
                assert!(h.raw.state_mut().run_command_json(&ctx, "no.such.command").is_err());
                h.frames();
            }
            if state == State::StalePdf {
                // The typed JSON route rejects before dispatching Export;
                // unlike stale source with intact bytes, no confirmation or
                // native picker may be reached for this replaced artifact.
                assert!(!h.raw.state().command_enabled(C::ExportPdf));
                assert!(h.raw.state().pending.is_none() && !h.raw.state().dialog_open());
                let before = tree(f.root.path());
                let ctx = h.raw.ctx.clone();
                let refused = h.raw.state_mut().run_command_json(&ctx, &C::ExportPdf.as_json());
                assert_eq!(refused.unwrap_err(), "command `ui.export_pdf` is not available now");
                h.frames();
                assert!(h.raw.state().pending.is_none() && !h.raw.state().dialog_open());
                assert_eq!(tree(f.root.path()), before, "disabled export must not write fixture output bytes");
                assert!(h.raw.state().current_pdf_key().is_none() && !h.raw.state().can_export_preview());
                proof.unchanged(&h, &f, false);
            }
            eprintln!("M2_CATALOG_CHECKED {}", json!({"state":state.name(),"locale":locale,"commands":records.len()}));
            // Compare actual visible legacy alias predicates without
            // activating any leaf. Categories alone are navigation.
            let aliases = vec![
                alias_group(&mut h, RootMenu::File, None, &[("Save", facts.dirty), ("Save all", facts.any_dirty), ("Word count", facts.document)]),
                alias_group(&mut h, RootMenu::File, Some("Export"), &[("Export PDF…", facts.export), ("Download source (.zip)…", facts.project)]),
                alias_group(&mut h, RootMenu::File, Some("Project tools"), &[("History…", facts.project)]),
                alias_group(
                    &mut h,
                    RootMenu::Edit,
                    None,
                    &[("Find…", facts.document), ("Check spelling…", facts.document), ("AI multi-file edit…", facts.project)],
                ),
                alias_group(
                    &mut h,
                    RootMenu::Edit,
                    Some("Search"),
                    &[("Find and replace…", facts.document), ("Find in project…", facts.project), ("Find in PDF…", facts.pdf)],
                ),
                alias_group(
                    &mut h,
                    RootMenu::View,
                    Some("PDF zoom & navigation"),
                    &[("Zoom in", facts.pdf), ("Zoom out", facts.pdf), ("Fit width", facts.pdf)],
                ),
            ];
            let toolbar = observed(&mut h).into_iter().filter(|r| r.role == Role::Button && r.label == i18n::t("Export PDF")).collect::<Vec<_>>();
            if toolbar.len() == 1 {
                assert_eq!(!toolbar[0].disabled, facts.export, "actual PDF toolbar Export guard");
            }
            proof.unchanged(&h, &f, false);
            eprintln!(
                "M2_CATALOG {}",
                json!({"case":case.metadata(),"state":state.name(),"catalog":records,"aliases":aliases,
                    "toolbar_export_observations":toolbar.iter().map(|r|r.record(&h)).collect::<Vec<_>>(),"pdf_file_current":facts.current_pdf,
                    "export_catalog_enabled":facts.export,"pending_pdf":facts.pending,"running_compiler":false,"audited_output_steps":h.audited_steps})
            );
            if state == State::PendingPdf {
                // End only this actual private PDF load after preserving
                // the pending oracle. Do not leave a paused worker alive.
                let t = unique(&mut h, Role::Button, "Cancel PDF loading");
                access(&mut h, &t, Action::Click);
                assert!(h.raw.state().pending_pdf_load.is_none());
                h.raw.state_mut().pdf.pause_load_for_test(false);
            }
        }
    }
    assert!(i18n::set_language("en"));
}

fn open_palette(h: &mut MenuHarness, how: usize) {
    assert!(!h.raw.state().palette.is_open());
    match how % 3 {
        0 => shortcut(h, egui::Key::K, false),
        1 => {
            let popup = h.open(RootMenu::View);
            assert!(visible_pick(h, popup, "Command palette…"));
        }
        _ => {
            let popup = h.open(RootMenu::View);
            let rows = h.menu(popup);
            h.at(row(&rows, "Command palette…"), Action::Click);
        }
    }
    assert_palette_open(h);
}
fn query_palette(h: &mut MenuHarness, s: Spec, how: usize) -> Vec<Observed> {
    open_palette(h, how);
    h.event(egui::Event::Text(s.id.to_owned()));
    let field = unique(h, Role::TextInput, "Command palette");
    assert!(field.focused && field.value.as_deref() == Some(s.id), "actual typed stable ID in owner field");
    let w = field.widget.expect("actual palette query widget");
    assert!(
        pho_ui::runtime::focus::is_focused(&h.raw.ctx, w.id) || h.raw.ctx.memory(|m| m.focused()) == Some(w.id),
        "live query owner, not just retained AT"
    );
    let rows = observed(h);
    rows.into_iter().filter(|r| r.role == Role::ListItem && r.label == s.label(i18n::language())).collect()
}
fn palette_matrix() {
    let profiles = [
        (900, 600, 100, "en", egui::Theme::Light, State::DirtyActive),
        (900, 600, 125, "vi", egui::Theme::Dark, State::DirtyHidden),
        (900, 600, 150, "en", egui::Theme::Dark, State::Empty),
        (900, 600, 100, "vi", egui::Theme::Light, State::NoPdf),
        (1366, 768, 100, "en", egui::Theme::Light, State::Clean),
        (1366, 768, 125, "vi", egui::Theme::Dark, State::Clean),
        (1366, 768, 150, "en", egui::Theme::Dark, State::NoActive),
        (1366, 768, 100, "vi", egui::Theme::Light, State::Typst),
    ];
    for (i, &(width, height, percent, language, theme, state)) in profiles.iter().enumerate() {
        let case = Case { width, height, percent, language, theme };
        let (f, mut h) = setup(case, state);
        let proof = Proof::new(&h, &f);
        let facts = state.facts();
        for (j, s) in SPECS.into_iter().enumerate() {
            let rows = query_palette(&mut h, s, i + j);
            let expected = facts.enabled(s.gate);
            assert_eq!(rows.len(), usize::from(expected), "actual enabled/absent palette row {} in {}", s.id, state.name());
            let matches = rows
                .iter()
                .map(|r| {
                    assert!(!r.disabled);
                    let region = r.widget.map(|w| w.rect).or(r.at_bounds);
                    let label_paint = text_paint(&h, region, s.label(language));
                    let chord_paint = s.chord().as_deref().map(|chord| text_paint(&h, region, chord));
                    // The initial measured R0 inventory proved full paint
                    // for all 132 enabled cases. Require actual paint when
                    // geometry exists, not a synthetic label/width estimate.
                    assert_eq!(label_paint["matching_paint_observed"], true);
                    for measured in std::iter::once(&label_paint).chain(chord_paint.iter()) {
                        assert_eq!(measured["matching_paint_observed"], true);
                        assert!(measured["matches"].as_array().unwrap().iter().all(|m| m["inside_clip"] == true && m["elided"] == false));
                    }
                    json!({"row":r.record(&h),"label_paint":label_paint,"chord_paint":chord_paint})
                })
                .collect::<Vec<_>>();
            // All queried command rows, including unsafe enabled rows, are
            // observations only: never Enter/click on a catalog query.
            h.key(egui::Key::Escape);
            assert_palette_closed(&h);
            proof.unchanged(&h, &f, false);
            eprintln!(
                "M2_PALETTE {}",
                json!({"case":case.metadata(),"state":state.name(),"id":s.id,"expected_enabled":expected,"open_route":(i+j)%3,"rows":matches,
                "activated":false,"source_unchanged":true,"audited_output_steps":h.audited_steps})
            );
        }
    }
}
fn matrix_1366() {
    let matrix = cases(&[(1366, 768)], &[100, 125, 150]);
    assert_eq!(matrix.len(), 12);
    for case in matrix {
        let (f, mut h) = setup(case, State::Clean);
        let proof = Proof::new(&h, &f);
        for root in RootMenu::ALL {
            let popup = h.open(root);
            let rows = h.menu(popup);
            let mut record = inventory(&h, case, MenuState::Latex, root, popup, &rows);
            if !matches!(root, RootMenu::Help) {
                record["groups"] = grouped_inventory(&mut h, root, MenuState::Latex);
            }
            h.dismiss();
            proof.source.unchanged(&h, &f, case);
            proof.unchanged(&h, &f, false);
            record["audited_output_steps"] = json!(h.audited_steps);
            eprintln!("M2_1366 {}", record);
        }
        // Actual checked/selected values, not inferred from the current
        // state when the AT backend exposes no selected/toggled semantics.
        for (root, group, names) in [
            (RootMenu::Edit, "Preferences", vec!["Autosave"]),
            (
                RootMenu::View,
                "Layout",
                vec!["Split view", "Editor only", "PDF only", "Project and outline", "Show breadcrumbs", "Show equation preview"],
            ),
            (RootMenu::View, "Theme", vec!["System", "Light", "Dark"]),
        ] {
            let child = open_group(&mut h, root, group, true);
            let all = observed(&mut h);
            let mut marks = Vec::new();
            for name in names {
                let found = all.iter().filter(|r| r.label == i18n::t(name) && r.widget.is_some_and(|w| w.layer_id.id == child)).collect::<Vec<_>>();
                assert_eq!(found.len(), 1, "actual checked row {group}/{name}");
                let a = h.raw.state();
                let expected = match name {
                    "Autosave" => a.autosave,
                    "Split view" => a.pane_layout == PaneLayout::Split,
                    "Editor only" => a.pane_layout == PaneLayout::EditorOnly,
                    "PDF only" => a.pane_layout == PaneLayout::PdfOnly,
                    "Project and outline" => a.show_left,
                    "Show breadcrumbs" => a.show_breadcrumbs,
                    "Show equation preview" => a.equation_preview,
                    "System" => h.raw.ctx.options(|o| o.theme_preference) == egui::ThemePreference::System,
                    "Light" => h.raw.ctx.options(|o| o.theme_preference) == egui::ThemePreference::Light,
                    "Dark" => h.raw.ctx.options(|o| o.theme_preference) == egui::ThemePreference::Dark,
                    _ => unreachable!(),
                };
                let n = found[0];
                if let Some(value) = n.selected {
                    assert_eq!(value, expected, "actual selected mark {name}");
                }
                if let Some(value) = n.toggled {
                    assert_eq!(
                        value,
                        if expected { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False },
                        "actual toggled mark {name}"
                    );
                }
                let mut record = n.record(&h);
                record["expected_live_state"] = json!(expected);
                record["semantic_mark_observed"] = json!(n.selected.is_some() || n.toggled.is_some());
                marks.push(record);
            }
            h.dismiss();
            proof.source.unchanged(&h, &f, case);
            proof.unchanged(&h, &f, false);
            eprintln!(
                "M2_MARKS {}",
                json!({"case":case.metadata(),"group":group,"marks":marks,"activated":false,"audited_output_steps":h.audited_steps})
            );
        }
    }
}

const HELP_KEYS: [&str; 21] = [
    "Ctrl/⌘ S",
    "Ctrl/⌘ Shift S",
    "Ctrl/⌘ Enter",
    "Ctrl/⌘ B",
    "Ctrl/⌘ I",
    "Ctrl/⌘ O",
    "Ctrl/⌘ F",
    "Ctrl/⌘ Shift F",
    "Ctrl/⌘ Shift G",
    "Ctrl/⌘ Shift M",
    "F12",
    "Ctrl/⌘ W",
    "Ctrl/⌘ Tab",
    "Ctrl/⌘ Shift Tab",
    "Ctrl/⌘ 1–9",
    "Ctrl/⌘ + / −",
    "Ctrl/⌘ 0",
    "Tab / ↑ ↓ / Enter",
    "Ctrl/⌘ Shift L",
    "Ctrl/⌘ Shift P",
    "Esc",
];
fn help_inventory() {
    for (locale, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let case = Case { width: 1366, height: 768, percent: 100, language: locale, theme };
        let (f, mut h) = setup(case, State::Clean);
        let proof = Proof::new(&h, &f);
        let popup = h.open(RootMenu::Help);
        assert!(visible_pick(&mut h, popup, "Keyboard shortcuts"));
        assert!(h.raw.state().host_has_dialog(dialogs::SHORTCUTS_ID));
        let all = observed(&mut h);
        let rows = HELP_KEYS
            .into_iter()
            .map(|keys| {
                let found = all.iter().filter(|n| n.role == Role::Label && n.label == keys).map(|n| n.record(&h)).collect::<Vec<_>>();
                json!({"expected_static_help_key":keys,"matches":found})
            })
            .collect::<Vec<_>>();
        let ctrl_k = all.iter().any(|n| n.role == Role::Label && n.label == "Ctrl/⌘ K");
        for (key, shift) in [(egui::Key::F, false), (egui::Key::K, false), (egui::Key::G, true)] {
            shortcut(&mut h, key, shift);
            assert!(h.raw.state().host_has_dialog(dialogs::SHORTCUTS_ID) && !h.raw.state().palette.is_open());
            assert!(h.raw.state().side_tab == SideTab::Files);
            assert!(!observed(&mut h).iter().any(|r| r.role == Role::TextInput && r.label == i18n::t("Find")));
        }
        h.key(egui::Key::Escape);
        assert!(!h.raw.state().host_has_dialog(dialogs::SHORTCUTS_ID));
        proof.unchanged(&h, &f, false);
        eprintln!(
            "M2_HELP {}",
            json!({"case":case.metadata(),"rows":rows,"palette_chord_in_retained_help":ctrl_k,"static_help_uses_21_mixed_rows_not_catalog":true,"healthy_modal_blocks_safe_F_K_G_chords":true,"audited_output_steps":h.audited_steps})
        );
    }
}
#[derive(Clone, Copy, Debug)]
enum Route {
    Json,
    MenuPointer,
    MenuEnter,
    MenuSpace,
    PaletteEnter,
    PalettePointer,
    Shortcut,
    Rail,
    TopHistory,
}
fn menu_path(command: C) -> (RootMenu, Option<&'static str>) {
    match command {
        C::Find => (RootMenu::Edit, None),
        C::FindReplace | C::FindInProject => (RootMenu::Edit, Some("Search")),
        C::History => (RootMenu::File, Some("Project tools")),
        C::WordCount => (RootMenu::File, None),
        C::ZoomIn | C::ZoomOut | C::FitWidth => (RootMenu::View, Some("PDF zoom & navigation")),
        _ => panic!("no safe menu alias {command:?}"),
    }
}
fn activate(h: &mut MenuHarness, command: C, route: Route) -> Value {
    assert!(SAFE.contains(&command) && h.raw.state().command_enabled(command), "strict safe command allowlist");
    let s = command_spec(command);
    match route {
        Route::Json => {
            let ctx = h.raw.ctx.clone();
            h.raw.state_mut().run_command_json(&ctx, &command.as_json()).unwrap();
            h.frames();
        }
        Route::MenuPointer | Route::MenuEnter | Route::MenuSpace => {
            let (r, g) = menu_path(command);
            let id = if let Some(g) = g { open_group(h, r, g, true) } else { h.open(r) };
            let rows = h.menu(id);
            let target = row(&rows, s.en);
            assert!(target.full_hit(h.raw.ctx.content_rect()));
            if matches!(route, Route::MenuPointer) {
                h.pointer(target);
            } else {
                h.at(target, Action::Focus);
                assert!(h.menu(id).iter().any(|r| r.widget.id == target.widget.id && r.focused));
                assert_eq!(h.raw.ctx.memory(|m| m.focused()), Some(target.widget.id));
                h.key(if matches!(route, Route::MenuEnter) { egui::Key::Enter } else { egui::Key::Space });
            }
        }
        Route::PaletteEnter | Route::PalettePointer => {
            let rows = query_palette(h, s, 0);
            assert_eq!(rows.len(), 1);
            assert!(!rows[0].disabled);
            // A safe exact-ID query must have precisely one actual palette
            // choice before sending Enter. A stale/ambiguous row cannot
            // cause us to activate a different command.
            let layer = Id::unique("pho-typeset-palette");
            let palette_rect = h.raw.ctx.memory(|m| m.area_rect(layer)).unwrap();
            let choices = observed(h)
                .into_iter()
                .filter(|r| {
                    r.role == Role::ListItem
                        && r.widget.map_or_else(|| r.at_bounds.is_some_and(|b| palette_rect.contains(b.center())), |w| w.layer_id.id == layer)
                })
                .collect::<Vec<_>>();
            assert_eq!(choices.len(), 1, "not an unambiguous safe palette query {}", s.id);
            assert_eq!(choices[0].label, s.label(i18n::language()));
            if matches!(route, Route::PaletteEnter) {
                assert_eq!(rows[0].selected, Some(true), "real selected safe command, never blind Enter");
                h.key(egui::Key::Enter);
            } else {
                click(h, &rows[0]);
            }
            assert_palette_closed(h);
        }
        Route::Shortcut => {
            let (key, shift) = match command {
                C::Find => (egui::Key::F, false),
                C::FindReplace => (egui::Key::F, true),
                C::FindInProject => (egui::Key::G, true),
                C::ShowPdf => (egui::Key::P, true),
                C::ShowLog => (egui::Key::L, true),
                C::ZoomIn => (egui::Key::Equals, false),
                C::ZoomOut => (egui::Key::Minus, false),
                C::FitWidth => (egui::Key::Num0, false),
                _ => panic!("no safe chord"),
            };
            shortcut(h, key, shift);
        }
        Route::Rail => {
            assert_eq!(command, C::FindInProject);
            let t = unique(h, Role::Tab, "Project search");
            click(h, &t);
        }
        Route::TopHistory => {
            assert_eq!(command, C::History);
            let t = unique(h, Role::Button, "History");
            click(h, &t);
        }
    }
    h.frames();
    json!({"route":format!("{route:?}"),"id":s.id,"actual_input":!matches!(route,Route::Json)})
}
fn prove_query_owner(h: &mut MenuHarness, label: &'static str) {
    let owned = |h: &MenuHarness, n: &Observed| {
        let w = n.widget.expect("live registered query widget");
        let egui = h.raw.ctx.memory(|m| m.focused()) == Some(w.id);
        let craft = pho_ui::runtime::focus::is_focused(&h.raw.ctx, w.id);
        assert!(n.focused && (egui || craft), "actual query input owner {label}");
        (egui, craft)
    };
    let field = unique(h, Role::TextInput, label);
    owned(h, &field);
    h.key(egui::Key::End);
    let field = unique(h, Role::TextInput, label);
    let (egui, craft) = owned(h, &field);
    let before = field.value.unwrap_or_default();
    let marker = "m2-flow-probe";
    h.event(egui::Event::Text(marker.into()));
    let after = unique(h, Role::TextInput, label);
    owned(h, &after);
    assert_eq!(after.value.as_deref(), Some(format!("{before}{marker}").as_str()), "actual query marker reached its live field");
    eprintln!(
        "M2_QUERY_OWNER {}",
        json!({"label":label,"egui_focus":egui,"craft_focus":craft,"before":before,"after":after.value,"typed_in_query":true})
    );
}
fn outcome(h: &mut MenuHarness, c: C) -> Value {
    match c {
        C::Find | C::FindReplace => {
            prove_query_owner(h, "Find");
            let replacement = observed(h).into_iter().filter(|n| n.role == Role::TextInput && n.label == i18n::t("Replace with")).count();
            assert_eq!(replacement, usize::from(c == C::FindReplace));
            json!({"find_open":true,"replacement_open":replacement==1,"query_focus":true,"typed_query_probe":true})
        }
        C::FindInProject => {
            assert!(h.raw.state().show_left && h.raw.state().side_tab == SideTab::Search && !h.raw.state().focus_mode);
            prove_query_owner(h, "Find in project");
            json!({"side":"search","query_focus":true,"typed_query_probe":true,"focus_mode":false})
        }
        C::ShowPdf | C::ShowLog => {
            let expected = if c == C::ShowPdf { RightTab::Preview } else { RightTab::Log };
            assert!(h.raw.state().pane_layout == PaneLayout::Split && !h.raw.state().focus_mode && h.raw.state().right_tab == expected);
            json!({"split":true,"right_tab":if c==C::ShowPdf{"preview"}else{"log"},"focus_mode":false})
        }
        C::ZoomIn | C::ZoomOut | C::FitWidth => {
            let (p, z, fit) = h.raw.state().pdf.workspace_view();
            assert_eq!(p, 1);
            if c == C::FitWidth {
                assert!(fit);
            } else {
                let expected = if c == C::ZoomIn { 1.2 } else { 1. / 1.2 };
                assert!(!fit && (z - expected).abs() < 0.001);
            }
            json!({"page":p,"zoom":z,"fit_width":fit})
        }
        C::History => {
            assert!(h.raw.state().history_view.is_some());
            json!({"history_read_only":true})
        }
        C::WordCount => word_count_outcome(h),
        _ => panic!("unsafe outcome"),
    }
}
fn reset_for_route(h: &mut MenuHarness, c: C) {
    assert!(!h.raw.state().dialog_open() && !h.raw.state().palette.is_open() && h.raw.state().history_view.is_none());
    let a = h.raw.state_mut();
    // Explicit synthetic initial layout, not an asserted user action.
    a.pane_layout = if matches!(c, C::ShowPdf | C::ShowLog) { PaneLayout::EditorOnly } else { PaneLayout::Split };
    a.focus_mode = matches!(c, C::ShowPdf | C::ShowLog);
    a.right_tab = if c == C::ShowPdf { RightTab::Log } else { RightTab::Preview };
    a.side_tab = SideTab::Files;
    a.show_left = true;
    a.pdf.restore_workspace_view((1, 1.0, false));
    h.frames();
}
fn cleanup(h: &mut MenuHarness, c: C) {
    if matches!(c, C::Find | C::FindReplace | C::History | C::WordCount) {
        if c == C::WordCount {
            // The modal owns safe shortcuts. Never probe build/save/open.
            for (key, shift) in [(egui::Key::F, false), (egui::Key::K, false), (egui::Key::G, true)] {
                shortcut(h, key, shift);
                assert!(h.raw.state().host_has_dialog(dialogs::WORD_COUNT) && !h.raw.state().palette.is_open());
                assert!(h.raw.state().side_tab == SideTab::Files);
                assert!(!observed(h).iter().any(|r| r.role == Role::TextInput && r.label == i18n::t("Find")));
            }
        }
        h.key(egui::Key::Escape);
        assert!(!h.raw.state().dialog_open() && h.raw.state().history_view.is_none());
        if matches!(c, C::Find | C::FindReplace) {
            assert!(!observed(h).iter().any(|r| r.role == Role::TextInput && r.label == i18n::t("Find")));
        }
    }
    h.dismiss();
}
fn flow_matrix() {
    let matrix = cases(&[(900, 600), (1366, 768)], &[100]);
    assert_eq!(matrix.len(), 8);
    for (i, case) in matrix.into_iter().enumerate() {
        let (f, mut h) = setup(case, State::Clean);
        let mut records = Vec::new();
        for c in SAFE.into_iter().filter(|c| *c != C::WordCount) {
            // A fresh equal initial synthetic state for each safe JSON and
            // representative actual UI route. Rotate routes across cases,
            // rather than multiply every route by every size.
            let alternatives: &[Route] = match c {
                C::Find => &[Route::MenuEnter, Route::PaletteEnter, Route::Shortcut, Route::MenuPointer],
                C::FindReplace => &[Route::MenuSpace, Route::PalettePointer, Route::Shortcut, Route::MenuPointer],
                C::FindInProject => &[Route::MenuPointer, Route::Rail, Route::Shortcut, Route::PaletteEnter],
                C::ShowPdf | C::ShowLog => &[Route::Shortcut, Route::PaletteEnter, Route::PalettePointer],
                C::History => &[Route::TopHistory, Route::MenuPointer, Route::PaletteEnter],
                C::WordCount => &[Route::MenuEnter, Route::PaletteEnter, Route::MenuSpace, Route::PalettePointer],
                C::ZoomIn | C::ZoomOut | C::FitWidth => &[Route::MenuPointer, Route::Shortcut, Route::PaletteEnter],
                _ => unreachable!(),
            };
            let mut outcomes = Vec::new();
            for route in [Route::Json, alternatives[i % alternatives.len()]] {
                reset_for_route(&mut h, c);
                let proof = Proof::new(&h, &f);
                eprintln!("M2_SAFE_ROUTE_BEGIN {} {} {:?}", case.name(), c.id(), route);
                let route_record = activate(&mut h, c, route);
                let value = outcome(&mut h, c);
                let allow_layout = matches!(c, C::ShowPdf | C::ShowLog | C::FindInProject);
                proof.unchanged(&h, &f, allow_layout);
                cleanup(&mut h, c);
                proof.unchanged(&h, &f, allow_layout);
                eprintln!("M2_SAFE_ROUTE_PASS {} {} {:?}", case.name(), c.id(), route);
                outcomes.push(json!({"route":route_record,"outcome":value,"source_private_guard":true}));
            }
            assert_eq!(outcomes[0]["outcome"], outcomes[1]["outcome"], "safe route equivalence {c:?}");
            records.push(json!({"command":c.id(),"routes":outcomes}));
        }
        // Space while editing the palette query is data for that field,
        // not an activation and never source input. Safe query only.
        reset_for_route(&mut h, C::Find);
        let proof = Proof::new(&h, &f);
        let s = command_spec(C::Find);
        let rows = query_palette(&mut h, s, 0);
        assert_eq!(rows.len(), 1);
        h.key(egui::Key::Space);
        h.event(egui::Event::Text(" ".into()));
        let field = unique(&mut h, Role::TextInput, "Command palette");
        assert!(field.focused && field.value.as_deref() == Some("editor.find "));
        h.key(egui::Key::Escape);
        assert_palette_closed(&h);
        proof.unchanged(&h, &f, false);
        eprintln!(
            "M2_FLOW {}",
            json!({"case":case.metadata(),"safe_equivalence":records,"palette_space_query":true,"healthy_modal_guard_measured_separately":true,"audited_output_steps":h.audited_steps})
        );
    }
}

// Fixed independent expectations for the synthetic copy of sample/hello/main.tex.
// Resolve duplicate numeric labels (both math counts are zero) by matching each
// label to the value on its right, inside the actual dialog, on the same row.
fn word_count_outcome(h: &mut MenuHarness) -> Value {
    assert!(h.raw.state().host_has_dialog(dialogs::WORD_COUNT));
    let modal = unique(h, Role::Dialog, "Word count");
    let region = |r: &Observed| r.widget.map(|w| w.rect).or(r.at_bounds).expect("registered or accessible row bounds");
    let modal_rect = region(&modal);
    let all = observed(h);
    let mut rows = Vec::new();
    // Some checkouts use CRLF. Only the raw character count includes those CRs.
    let raw_cr = include_str!("../../../sample/hello/main.tex").matches("\r\n").count();
    for (en, vi, value) in [
        ("Total words", "Tổng số từ", 64),
        ("Headers", "Tiêu đề", 3),
        ("Math inline", "Toán trong dòng", 0),
        ("Math display", "Toán khối", 0),
        ("Characters", "Ký tự", 626 + raw_cr),
        ("Characters (no spaces)", "Ký tự (không tính khoảng trắng)", 556),
        ("Non-empty lines", "Dòng có nội dung", 19),
    ] {
        let name = if i18n::language() == "vi" { vi } else { en };
        let cell = |text: &str, adjacent: Option<egui::Rect>| {
            let mut hits = all.iter().filter(|n| {
                if n.role != Role::Label || n.label != text {
                    return false;
                }
                let center = region(n).center();
                modal_rect.contains(center) && adjacent.is_none_or(|r| (center.y - r.center().y).abs() < 3.0 && center.x > r.right())
            });
            let node = hits.next().unwrap_or_else(|| panic!("missing Word Count row {name:?}: {text:?}"));
            assert!(hits.next().is_none(), "ambiguous Word Count row {name:?}: {text:?}");
            let rect = region(node);
            let paint = text_paint(h, Some(rect), text);
            assert!(
                paint["matches"].as_array().unwrap().iter().any(|p| p["inside_clip"] == true && p["elided"] == false),
                "missing/unreadable paint: {text:?}"
            );
            (rect, node.at.0)
        };
        let (rect, label_id) = cell(name, None);
        let (_, value_id) = cell(&value.to_string(), Some(rect));
        rows.push(json!({"label":name,"value":value,"real_label_id":label_id,"real_value_id":value_id,"both_painted":true}));
    }
    json!({"title":modal.label,"rows":rows})
}

const WORD_COUNT_PROFILES: [(u32, u32, &str, egui::Theme, Route); 4] = [
    (900, 600, "en", egui::Theme::Light, Route::Json),
    (900, 600, "vi", egui::Theme::Dark, Route::MenuEnter),
    (1366, 768, "en", egui::Theme::Dark, Route::PaletteEnter),
    (1366, 768, "vi", egui::Theme::Light, Route::MenuPointer),
];

#[test]
#[ignore = "exact isolated child for one strict Word Count profile, invoked by parent"]
fn m2_word_count_route_child() {
    let library = crate::library_directory().unwrap();
    assert!(library.starts_with(std::env::temp_dir()) && !library.exists());
    let i = std::env::var("PHO_TEST_WORD_COUNT_PROFILE").unwrap().parse::<usize>().unwrap();
    let (width, height, language, theme, route) = WORD_COUNT_PROFILES[i];
    let case = Case { width, height, percent: 100, language, theme };
    let (f, mut h) = setup(case, State::Clean);
    assert!(h.raw.ctx.options(|o| o.warn_on_id_clash), "strict widget IDs must stay enabled");
    let proof = Proof::new(&h, &f);
    eprintln!("R1_WORDCOUNT_BEGIN {} {route:?}", case.name());
    let mut first = None;
    for open in 1..=2 {
        reset_for_route(&mut h, C::WordCount);
        let input = activate(&mut h, C::WordCount, route);
        let result = outcome(&mut h, C::WordCount);
        proof.unchanged(&h, &f, false);
        cleanup(&mut h, C::WordCount);
        proof.unchanged(&h, &f, false);
        if let Some(expected) = &first {
            assert_eq!(expected, &result, "real Word Count cells must retain stable identities on reopen");
        } else {
            first = Some(result.clone());
        }
        eprintln!(
            "R1_WORDCOUNT_PASS {}",
            json!({"case":case.metadata(),"open":open,"input":input,"outcome":result,
            "safe_chords_blocked":true,"escape_closed":true,"source_private_unchanged":true,"audited_steps":h.audited_steps})
        );
    }
}

fn toolbar_log_pdf() {
    for (language, theme) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let case = Case { width: 1366, height: 768, percent: 100, language, theme };
        let (f, mut h) = setup(case, State::Clean);
        let proof = Proof::new(&h, &f);
        assert!(h.raw.state().pane_layout == PaneLayout::Split && h.raw.state().right_tab == RightTab::Preview);
        let log = unique(&mut h, Role::Button, "Compile log");
        let log_click = click(&mut h, &log);
        assert!(h.raw.state().right_tab == RightTab::Log);
        let back = unique(&mut h, Role::Button, "Back to PDF");
        let back_click = click(&mut h, &back);
        assert!(h.raw.state().right_tab == RightTab::Preview);
        proof.unchanged(&h, &f, false);
        eprintln!(
            "M2_TOOLBAR {}",
            json!({"case":case.metadata(),"visible_split_precondition":true,"compile_log_click":log_click,"back_to_pdf_click":back_click,"audited_output_steps":h.audited_steps})
        );
    }
}
#[test]
fn m2_route_verification_isolated() {
    assert!(run_isolated_child("m2_route_verification_child", None));
}

#[test]
fn m2_word_count_routes_isolated() {
    // Each strict case has its own process/fixture/context. Run all four even
    // when one fails, but every child must actually finish for a passing gate.
    let results: Vec<_> =
        (0..WORD_COUNT_PROFILES.len()).map(|i| run_isolated_child("m2_word_count_route_child", Some(("PHO_TEST_WORD_COUNT_PROFILE", i)))).collect();
    assert!(results.iter().all(|passed| *passed), "Word Count strict route results: {results:?}");
}

fn run_isolated_child(test: &str, profile: Option<(&str, usize)>) -> bool {
    let root = tempfile::tempdir().unwrap();
    for dir in ["tmp", "home", "cache", "config", "state", "data", "runtime"] {
        fs::create_dir(root.path().join(dir)).unwrap();
    }
    let child = format!("{}::{test}", module_path!().split_once("::").unwrap().1);
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.env_clear()
        .args(["--ignored", "--exact", &child, "--test-threads=1", "--nocapture"])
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
        .env("LANG", "C.UTF-8");
    if let Some((key, profile)) = profile {
        cmd.env(key, profile.to_string());
        if key == "PHO_TEST_ABOUT_PROFILE" {
            cmd.env("RUST_BACKTRACE", "1");
        }
    }
    #[cfg(windows)]
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", system_root);
    }
    let result = cmd.output().expect("exact isolated M2 child");
    print!("{}", String::from_utf8_lossy(&result.stdout));
    eprint!("{}", String::from_utf8_lossy(&result.stderr));
    result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed")
}
#[test]
#[ignore = "internal exact child for isolated M2 synthetic route matrix, invoked by parent"]
fn m2_route_verification_child() {
    let library = crate::library_directory().unwrap();
    assert!(library.starts_with(std::env::temp_dir()) && !library.exists());
    catalog_matrix();
    palette_matrix();
    matrix_1366();
    help_inventory();
    flow_matrix();
    toolbar_log_pdf();
    assert!(i18n::set_language("en"));
}

// Strict About route regression: no Layout popup or synthetic dialog
// injection. Every attempt is a fresh process, fixture and strict context.
#[test]
fn about_audit_routes_isolated() {
    let profiles = cases(&[(900, 600), (1366, 768)], &[100]);
    let results =
        (0..profiles.len() * 2).map(|i| run_isolated_child("about_audit_route_child", Some(("PHO_TEST_ABOUT_PROFILE", i)))).collect::<Vec<_>>();
    eprintln!("ABOUT_AUDIT_RESULTS {}", json!({"strict_children":results,"passed":results.iter().filter(|ok|**ok).count(),"total":results.len()}));
    assert!(results.iter().all(|ok| *ok), "strict About route diagnostic");
}

#[test]
#[ignore = "internal exact child for isolated About audit, invoked by parent"]
fn about_audit_route_child() {
    let library = crate::library_directory().unwrap();
    assert!(library.starts_with(std::env::temp_dir()) && !library.exists());
    let i = std::env::var("PHO_TEST_ABOUT_PROFILE").unwrap().parse::<usize>().unwrap();
    let case = cases(&[(900, 600), (1366, 768)], &[100])[i / 2];
    let pointer = i % 2 == 0;
    let route = if pointer { "HelpPointer" } else { "HelpEnter" };
    let (f, mut h) = setup(case, State::Clean);
    assert!(h.raw.ctx.options(|o| o.warn_on_id_clash), "strict widget IDs must stay enabled");
    let proof = Proof::new(&h, &f);
    let mut first_ids = None;
    for open in 1..=2 {
        assert!(!h.raw.state().dialog_open() && !h.raw.state().palette.is_open());
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        let popup = h.open(RootMenu::Help);
        let rows = h.menu(popup);
        let target = row(&rows, "About PHO Typeset");
        assert!(target.full_hit(h.raw.ctx.content_rect()));
        if pointer {
            assert!(h.hover(target));
        } else {
            h.at(target, Action::Focus);
            assert!(h.menu(popup).iter().any(|r| r.widget.id == target.widget.id && r.focused));
            assert_eq!(h.raw.ctx.memory(|m| m.focused()), Some(target.widget.id));
        }
        eprintln!(
            "ABOUT_AUDIT_BEGIN {}",
            json!({"case":case.metadata(),"route":route,"open":open,"warn_on_id_clash":true,
            "actual_target":target.record(h.raw.ctx.content_rect()),"completed_steps":h.audited_steps})
        );
        let activation = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if pointer {
                h.click_hovered(target);
            } else {
                h.key(egui::Key::Enter);
            }
            h.frames();
        }));
        if let Err(payload) = activation {
            // Do not step or re-enter the failed UI context. Verify only the
            // private fixture/state after unwinding, then propagate original
            // failure; arbitrary failures never count as a successful test.
            proof.unchanged(&h, &f, false);
            eprintln!(
                "ABOUT_AUDIT_UNWIND {}",
                json!({"case":case.metadata(),"route":route,"open":open,
                "source_private_unchanged":true,"completed_steps":h.audited_steps,"no_reentry":true})
            );
            std::panic::resume_unwind(payload);
        }
        assert!(h.raw.state().host_has_dialog(dialogs::ABOUT));
        let modal = unique(&mut h, Role::Dialog, "About PHO Typeset");
        let title = if case.language == "vi" { "Giới thiệu PHO Typeset" } else { "About PHO Typeset" };
        assert_eq!(modal.label, title);
        let modal_rect = modal.widget.map(|w| w.rect).or(modal.at_bounds).unwrap();
        assert!(h.raw.ctx.content_rect().contains_rect(modal_rect));
        let all = observed(&mut h);
        let region = |r: &Observed| r.widget.map(|w| w.rect).or(r.at_bounds);
        let assert_paint = |rect: egui::Rect, text: &str| {
            let paint = text_paint(&h, Some(rect), text);
            assert!(
                paint["matches"].as_array().unwrap().iter().any(|v| v["inside_clip"] == true && v["elided"] == false),
                "missing or clipped About paint {text:?}"
            );
        };
        assert_paint(modal_rect, title);
        let images = all
            .iter()
            .filter(|r| r.role == Role::Image && r.label == "PHO Typeset" && region(r).is_some_and(|rect| modal_rect.contains(rect.center())))
            .collect::<Vec<_>>();
        assert_eq!(images.len(), 1, "actual About wordmark image");
        let image = images[0];
        let image_rect = region(image).unwrap();
        assert!(modal_rect.contains_rect(image_rect));
        let mut ids = vec![modal.at.0, image.at.0];
        let mut body = Vec::new();
        for (en, vi) in [
            ("PHO", "PHO"),
            ("Typeset", "Typeset"),
            (
                "A local-first LaTeX authoring environment for researchers, students and engineers.",
                "Môi trường soạn thảo LaTeX chạy trên máy, dành cho nhà nghiên cứu, sinh viên và kỹ sư.",
            ),
            ("Status: prototype.", "Trạng thái: bản thử nghiệm."),
            (
                "Compilation uses the TeX distribution installed on this machine. Nothing from TeX Live, MiKTeX or MacTeX is bundled.",
                "Biên dịch dùng bản phân phối TeX đã cài trên máy. Không đóng gói kèm thành phần nào của TeX Live, MiKTeX hay MacTeX.",
            ),
            ("PDF preview uses the shared craft-pdf / hayro stack.", "Xem trước PDF dùng bộ craft-pdf / hayro dùng chung."),
            (
                "Not yet: collaboration, shared cloud history and WASM. The local MCP server is available from Help → MCP server.",
                "Chưa có: cộng tác, lịch sử đám mây dùng chung và WASM. MCP server cục bộ có trong Help → MCP server.",
            ),
            ("License: MIT OR Apache-2.0 (application code).", "Giấy phép: MIT OR Apache-2.0 (mã nguồn ứng dụng)."),
        ] {
            let label = if case.language == "vi" { vi } else { en };
            let cells = all
                .iter()
                .filter(|r| r.role == Role::Label && r.label == label && region(r).is_some_and(|rect| modal_rect.contains(rect.center())))
                .collect::<Vec<_>>();
            assert_eq!(cells.len(), 1, "actual localized About label {label}");
            let rect = region(cells[0]).unwrap();
            assert!(modal_rect.expand(0.5).contains_rect(rect), "About label outside modal {label}");
            assert_paint(rect, label);
            ids.push(cells[0].at.0);
            body.push(json!({"label":label,"at_id":cells[0].at.0,"rect":bounds(rect),"painted":true}));
        }
        if let Some(first) = &first_ids {
            assert_eq!(first, &ids, "actual About IDs remain stable on reopen");
        } else {
            first_ids = Some(ids);
        }
        for (key, shift) in [(egui::Key::F, false), (egui::Key::K, false), (egui::Key::G, true)] {
            shortcut(&mut h, key, shift);
            assert!(h.raw.state().host_has_dialog(dialogs::ABOUT) && !h.raw.state().palette.is_open());
            assert!(h.raw.state().side_tab == SideTab::Files);
            assert!(!observed(&mut h).iter().any(|r| r.role == Role::TextInput && r.label == i18n::t("Find")));
        }
        proof.unchanged(&h, &f, false);
        h.key(egui::Key::Escape);
        assert!(!h.raw.state().dialog_open() && !h.raw.state().about_open);
        h.dismiss();
        proof.unchanged(&h, &f, false);
        eprintln!(
            "ABOUT_AUDIT_PASS {}",
            json!({"case":case.metadata(),"route":route,"open":open,
            "actual_modal_title":title,"actual_modal_id":modal.at.0,"modal_rect":bounds(modal_rect),"wordmark_image_id":image.at.0,"wordmark_image_rect":bounds(image_rect),"body":body,"actual_labels_painted":true,"safe_chords_blocked":true,"escape_closed":true,"source_private_unchanged":true,"completed_steps":h.audited_steps})
        );
    }
}
