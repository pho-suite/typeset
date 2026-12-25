//! VUX-5 Settings R0: actual app dialog host and private synthetic drafts.
//! Never use the live open_settings route (it reads environment/keychain state).
//! No Save, AI key action, reference picker, build, provider or settings persistence.

use super::*;
use crate::dialogs::{AppDialog, Preferences, SettingsTab};
use crate::settings::{ThemeChoice, UiSettings};
use egui::{Role, accesskit::Action};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

const TABS: [(SettingsTab, &str); 6] = [
    (SettingsTab::Editor, "Editor"),
    (SettingsTab::Spelling, "Spelling and language"),
    (SettingsTab::Compiler, "Compiler"),
    (SettingsTab::Appearance, "Appearance"),
    (SettingsTab::Ai, "AI"),
    (SettingsTab::ReferenceLibrary, "Local reference library"),
];
const REMOTE: &str = "Synthetic provider";
const COMPATIBLE: &str = "Synthetic compatible";
const MODEL: &str = "fixture-local-model";
const BASE_URL: &str = "http://localhost:9/v1";
const DICTIONARY: &str = "fixture_vi";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    Normal,
    MissingDictionary,
    Typst,
    AiUnavailable,
    LatexNonDraft,
}
impl Variant {
    fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::MissingDictionary => "missing-dictionary",
            Self::Typst => "typst",
            Self::AiUnavailable => "ai-unavailable",
            Self::LatexNonDraft => "latex-non-draft",
        }
    }
}
fn tab_label(tab: SettingsTab) -> &'static str {
    TABS.iter().find(|(t, _)| *t == tab).unwrap().1
}
fn tab_name(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::Editor => "editor",
        SettingsTab::Spelling => "spelling",
        SettingsTab::Compiler => "compiler",
        SettingsTab::Appearance => "appearance",
        SettingsTab::Ai => "ai",
        SettingsTab::ReferenceLibrary => "reference",
    }
}
fn theme(case: Case) -> ThemeChoice {
    if case.theme == egui::Theme::Dark { ThemeChoice::Dark } else { ThemeChoice::Light }
}
fn theme_label(choice: ThemeChoice) -> &'static str {
    i18n::t(match choice {
        ThemeChoice::Dark => "Dark",
        ThemeChoice::Light => "Light",
        ThemeChoice::System => "System",
    })
}
fn prefs(case: Case, variant: Variant, tab: SettingsTab) -> Preferences {
    // The provider IDs, models, endpoints, environment-variable *names* and
    // availability flags are fictional inputs, not read from settings/env or
    // any keyring. No secret value exists in these draft records.
    let ai = (variant != Variant::AiUnavailable).then(|| AiSettings {
        provider: "compatible".into(),
        model: MODEL.into(),
        base_url: BASE_URL.into(),
        providers: vec![
            AiProviderChoice {
                id: "fixture-required".into(),
                label: REMOTE.into(),
                default_model: "fixture-remote-model".into(),
                default_base: "https://example.invalid/v1".into(),
                key_env: Some("PHO_FIXTURE_REQUIRED_KEY".into()),
                key_env_set: false,
                key_stored: false,
                requires_key: true,
            },
            AiProviderChoice {
                id: "compatible".into(),
                label: COMPATIBLE.into(),
                default_model: MODEL.into(),
                default_base: BASE_URL.into(),
                key_env: Some("PHO_FIXTURE_LOCAL_KEY".into()),
                key_env_set: false,
                key_stored: false,
                requires_key: false,
            },
        ],
    });
    let dict = variant != Variant::MissingDictionary;
    Preferences {
        tab,
        autosave: false,
        line_wrap: true,
        equation_preview: true,
        font_size: 13.0,
        auto_compile: false,
        halt_on_error: false,
        draft: false,
        engine: (variant == Variant::LatexNonDraft).then_some(Engine::PdfLatex),
        typst: variant == Variant::Typst,
        spell_language: None,
        spell_languages: if dict { vec!["fixture_en".into(), DICTIONARY.into()] } else { Vec::new() },
        spell_default: dict.then(|| "fixture_en".into()),
        project_engine: if variant == Variant::Typst { Engine::Typst } else { Engine::Latexmk },
        theme: theme(case),
        language: case.language.into(),
        languages: i18n::languages(),
        ai,
    }
}

type Tree = Option<BTreeMap<PathBuf, Option<Vec<u8>>>>;
fn private_tree(root: &Path) -> Tree {
    // Only generated fixture/private test roots; never read a real settings
    // directory or arbitrary paths from the dialog.
    match fs::symlink_metadata(root) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Ok(m) => assert!(m.is_dir() && !m.file_type().is_symlink()),
        Err(e) => panic!("private tree: {e}"),
    }
    let mut tree = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        tree.insert(dir.strip_prefix(root).unwrap().to_path_buf(), None);
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            let path = entry.path();
            assert!(!kind.is_symlink());
            if kind.is_dir() {
                dirs.push(path);
            } else {
                assert!(kind.is_file() && entry.metadata().unwrap().len() <= 8 * 1024 * 1024);
                tree.insert(path.strip_prefix(root).unwrap().to_path_buf(), Some(fs::read(path).unwrap()));
            }
        }
    }
    Some(tree)
}

struct SettingsFixture {
    inner: Fixture,
    variant: Variant,
}
impl SettingsFixture {
    fn new(variant: Variant) -> Self {
        let mut inner = Fixture::new();
        if variant == Variant::Typst {
            // Only the disposable sample copy; actual Typst project identity
            // matches its disabled compiler controls, without a compiler.
            for name in ["main.tex", "sections/method.tex"] {
                fs::remove_file(inner.project.join(name)).unwrap();
                inner.before.retain(|(known, _)| known != name);
            }
            let source = b"= Synthetic settings project\nNo compiler is used.\n";
            let config = b"main = \"main.typ\"\n";
            fs::write(inner.project.join("main.typ"), source).unwrap();
            fs::write(inner.project.join("pho-typeset.toml"), config).unwrap();
            inner.before.push(("main.typ".into(), source.to_vec()));
            inner.before.iter_mut().find(|(name, _)| name == "pho-typeset.toml").unwrap().1 = config.to_vec();
        }
        Self { inner, variant }
    }
    fn app(&self, case: Case, tab: SettingsTab) -> PhoTypesetApp {
        let mut app = self.inner.app();
        assert_eq!(app.is_typst(), self.variant == Variant::Typst);
        // Avoid a spurious sync_settings write from fixture setup. This is
        // a matching in-memory saved copy, not a persistence operation.
        app.saved_settings = UiSettings { theme: theme(case), language: Some(case.language.into()), autosave: false, ..UiSettings::default() };
        app.settings_dialog = Some(prefs(case, self.variant, tab));
        app.settings_focus = true;
        app
    }
}

fn live_signature(app: &PhoTypesetApp, ctx: &egui::Context) -> Value {
    // No engine ai.settings query. Only the existing local app fields and
    // synthetic theme/language context, and safe non-secret settings copy.
    json!({"saved":app.saved_settings,
        "autosave":app.autosave,"auto_compile":app.build_on_save,"line_wrap":app.line_wrap,"equation_preview":app.equation_preview,
        "font_size":app.editor_font_size,"halt":app.halt_on_error,"draft":app.draft_mode,
        "engine":app.engine_choice.map(Engine::id),"preferred":app.preferred_engine.map(Engine::id),"session_engine":app.session.engine().map(Engine::id),
        "theme":format!("{:?}",ctx.options(|o|o.theme_preference)),"dark":ctx.global_style().visuals.dark_mode,
        "language":i18n::language(),"chosen_language":i18n::chosen_language(),
        "spell_language":app.spell_language,"spell_languages":app.spell_languages,"spell_default":app.spell_default,
        "live_ai_config_absent":app.ai_config.is_none(),"live_ai_settings_absent":app.ai_settings.is_none(),
        "build_trusted":app.build_trusted,"build_worker":app.session.has_build_worker(),
        "pane_layout":format!("{:?}",app.pane_layout),"line_editor":app.line_editor.is_some(),"visual":app.editor_mode.is_visual(),
        "local_reference_return_absent":app.local_references.return_settings.is_none()})
}
struct Proof {
    root: PathBuf,
    private: PathBuf,
    project: Tree,
    test_settings: Tree,
    recovery: Tree,
    revision: u64,
    active_path: PathBuf,
    active_text: String,
    settings: UiSettings,
    initial_live: Value,
    pdf_key: Option<crate::editor::PdfCacheKey>,
    pdf_generation: u64,
}
impl Proof {
    fn new(app: &PhoTypesetApp, ctx: &egui::Context, fixture: &SettingsFixture) -> Self {
        let root = fixture.inner.root.path().to_path_buf();
        let private = crate::library_directory().expect("test-private library directory");
        assert!(private.starts_with(std::env::temp_dir()), "only test-private settings state");
        let doc = app.session.active_document().unwrap();
        assert!(!doc.dirty);
        Self {
            project: private_tree(&fixture.inner.project),
            test_settings: private_tree(&private),
            recovery: private_tree(&root.join("recovery")),
            root,
            private,
            revision: app.session.revision(),
            active_path: doc.path.clone(),
            active_text: doc.text.clone(),
            settings: app.saved_settings.clone(),
            initial_live: live_signature(app, ctx),
            pdf_key: None,
            pdf_generation: 0,
        }
    }
    fn accepted_pdf(&mut self, app: &PhoTypesetApp) {
        self.pdf_key = app.current_pdf_key();
        self.pdf_generation = app.pdf.display_generation();
        assert!(self.pdf_key.is_some());
    }
    fn unchanged(&self, h: &H, f: &SettingsFixture) {
        let app = h.raw.state();
        assert_eq!(app.session.revision(), self.revision);
        let doc = app.session.active_document().unwrap();
        assert_eq!((&doc.path, &doc.text, doc.dirty), (&self.active_path, &self.active_text, false));
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!(&app.saved_settings, &self.settings, "must not persist draft preferences");
        assert_eq!(live_signature(app, &h.raw.ctx), self.initial_live, "actual settings changed without Save");
        assert!(!app.build_trusted && !app.session.status().is_running() && !app.session.has_build_worker() && !app.autosave && !app.build_on_save);
        assert!(app.pending.is_none() && !app.quit_approved && !app.palette.is_open() && !app.host_has_dialog(dialogs::LOCAL_REFERENCES));
        assert!(app.ai_config.is_none() && app.ai_settings.is_none());
        assert_eq!(app.pdf.display_generation(), self.pdf_generation);
        assert_eq!(app.current_pdf_key(), self.pdf_key);
        assert!(app.pending_pdf_load.is_none() && app.pdf.reading_texture_ready_for_test());
        assert_eq!(private_tree(&f.inner.project), self.project, "source tree changed");
        assert_eq!(private_tree(&self.private), self.test_settings, "test UI settings/registry bytes changed");
        assert_eq!(private_tree(&self.root.join("recovery")), self.recovery, "private recovery/drafts changed");
    }
}

#[derive(Clone)]
struct Target {
    label: Option<String>,
    value: Option<String>,
    role: Role,
    node: egui::accesskit::NodeId,
    tree: egui::accesskit::TreeId,
    in_settings: bool,
    widget: Option<egui::WidgetRect>,
    at: Option<egui::Rect>,
    disabled: bool,
    selected: Option<bool>,
    toggled: Option<egui::accesskit::Toggled>,
    at_focus: bool,
    egui_focus: Option<bool>,
    craft_focus: Option<bool>,
}
fn rect(r: egui::Rect) -> Value {
    if r.is_finite() { json!([r.left(), r.top(), r.right(), r.bottom()]) } else { Value::Null }
}
impl Target {
    fn full(&self, screen: egui::Rect) -> Option<bool> {
        self.widget.map(|w| {
            w.visible
                && w.rect.is_positive()
                && w.interact_rect.is_positive()
                && screen.expand(0.5).contains_rect(w.rect)
                && w.interact_rect.expand(0.5).contains_rect(w.rect)
        })
    }
    fn hit_bounds(&self, screen: egui::Rect) -> bool {
        self.widget.is_some_and(|w| {
            !self.disabled && w.enabled && w.sense.senses_click() && self.full(screen) == Some(true) && w.interact_rect.contains(w.rect.center())
        })
    }
    fn owner_focus(&self) -> bool {
        self.at_focus && (self.craft_focus == Some(true) || self.egui_focus == Some(true))
    }
    fn record(&self, ctx: &egui::Context) -> Value {
        let screen = ctx.content_rect();
        json!({"label":self.label,"value":self.value,"role":format!("{:?}",self.role),
          "node":self.node.0,"in_settings_subtree":self.in_settings,"root_tree":self.tree==egui::accesskit::TreeId::ROOT,
          "at_bounds":self.at.map(rect),"widget":self.widget.map(|w|rect(w.rect)),"interaction_clip":self.widget.map(|w|rect(w.interact_rect)),
          "observation":if self.widget.is_some(){"at-and-widget"}else{"at-only"}, "full_geometry":self.full(screen),
          "hit_bounds":self.widget.map(|_|self.hit_bounds(screen)),
          "center_layer_matches":self.widget.map(|w|ctx.layer_id_at(w.rect.center())==Some(w.layer_id)),
          "disabled":self.disabled,"widget_enabled":self.widget.map(|w|w.enabled),
          "selected":self.selected,"toggled":self.toggled.map(|t|format!("{t:?}")),
          "focus":{"at":self.at_focus,"egui":self.egui_focus,"craft":self.craft_focus}})
    }
}

struct H {
    raw: Harness<'static, PhoTypesetApp>,
    capture: Rc<Cell<bool>>,
    ids: Rc<RefCell<Vec<egui::Id>>>,
    strict_fit: bool,
}
impl H {
    fn new(case: Case, f: &SettingsFixture, tab: SettingsTab, raster: bool, strict_fit: bool) -> (Self, Proof) {
        assert!(i18n::set_language(case.language));
        let ctx = crate::snapshots::context();
        ctx.set_theme(case.theme);
        crate::window_chrome::configure_for_test(&ctx, true, false);
        let app = f.app(case, tab);
        let mut proof = Proof::new(&app, &ctx, f);
        let builder = Harness::builder()
            .with_context(ctx)
            .with_size(vec2(case.width as f32, case.height as f32))
            .with_pixels_per_point(case.scale())
            .with_theme(case.theme)
            .with_step_dt(1. / 60.)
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
                    let mut seen = std::collections::HashSet::new();
                    *record.borrow_mut() = ui.ctx().pass_records_since(&mark).widgets().iter().map(|w| w.id).filter(|id| seen.insert(*id)).collect();
                }
            },
            app,
        );
        let v = raw.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        v.native_pixels_per_point = Some(case.scale());
        v.focused = Some(true);
        v.maximized = Some(false);
        v.fullscreen = Some(false);
        v.minimized = Some(false);
        v.monitor_size = Some(vec2(2560., 1440.));
        settled(&mut raw, case);
        proof.accepted_pdf(raw.state());
        let h = Self { raw, capture, ids, strict_fit };
        assert!(h.is_open() && h.draft().tab == tab);
        proof.unchanged(&h, f);
        (h, proof)
    }
    fn frames(&mut self) {
        for _ in 0..4 {
            step(&mut self.raw);
        }
    }
    fn event(&mut self, e: egui::Event) {
        self.raw.input_mut().events.push(e);
        self.frames();
    }
    fn is_open(&self) -> bool {
        self.raw.state().settings_dialog.is_some() && self.raw.state().host_has_dialog(dialogs::SETTINGS)
    }
    fn draft(&self) -> &Preferences {
        let Some(AppDialog::Settings { prefs, .. }) = self.raw.state().dialogs.get_by_id::<AppDialog>(pho_ui::dialog::dialog_id(dialogs::SETTINGS))
        else {
            panic!("actual Settings dialog host missing")
        };
        prefs
    }
    fn collect(&mut self) -> Vec<Target> {
        self.capture.set(true);
        step(&mut self.raw);
        self.capture.set(false);
        let ids = self.ids.borrow();
        let scale = self.raw.ctx.pixels_per_point();
        let mut nodes = vec![(self.raw.kittest_state().root(), false)];
        let mut out = Vec::new();
        while let Some((node, in_parent)) = nodes.pop() {
            let label = node.label().or_else(|| if node.role() == Role::Label { node.value() } else { None });
            let in_settings = in_parent || (node.role() == Role::Dialog && label.as_deref() == Some(i18n::t("Settings")));
            nodes.extend(node.children().map(|child| (child, in_settings)));
            let (at_id, tree) = node.locate();
            let id = ids.iter().copied().find(|w| w.accesskit_id() == at_id);
            let widget = id
                .and_then(|id| self.raw.ctx.widget_rect_last_pass(id))
                .map(|w| self.raw.ctx.layer_transform_to_global(w.layer_id).map_or(w, |t| w.transform(t)));
            let at = node
                .bounding_box()
                .map(|r| egui::Rect::from_min_max(pos2(r.x0 as f32 / scale, r.y0 as f32 / scale), pos2(r.x1 as f32 / scale, r.y1 as f32 / scale)));
            out.push(Target {
                label,
                value: node.value(),
                role: node.role(),
                node: at_id,
                tree,
                in_settings,
                widget,
                at,
                disabled: node.is_disabled(),
                selected: node.is_selected(),
                toggled: node.toggled(),
                at_focus: node.is_focused(),
                egui_focus: id.map(|id| self.raw.ctx.memory(|m| m.focused() == Some(id))),
                craft_focus: id.map(|id| pho_ui::runtime::focus::is_focused(&self.raw.ctx, id)),
            });
        }
        out
    }
    fn action_target(&mut self, role: Role, label: &str) -> Target {
        assert!(self.is_open());
        let mut nodes = self.collect().into_iter().filter(|t| t.role == role && t.label.as_deref() == Some(label)).collect::<Vec<_>>();
        // Native popup options can be outside the dialog's retained subtree;
        // don't arbitrarily choose between duplicated actual action targets.
        if nodes.iter().filter(|t| t.in_settings).count() == 1 && role != Role::ListBoxOption {
            nodes.retain(|t| t.in_settings);
        }
        assert_eq!(nodes.len(), 1, "expected unique actual Settings {role:?} {label:?}");
        let target = nodes.pop().unwrap();
        assert!(!target.disabled, "actual Settings action disabled: {label:?}");
        assert_eq!(target.tree, egui::accesskit::TreeId::ROOT);
        target
    }
    fn safe_action(t: &Target) {
        let label = t.label.as_deref().unwrap_or("");
        for forbidden in ["Save", "Remember key in system keychain", "Forget stored key", "Open local reference library…", "Compile", "Send"] {
            assert_ne!(label, i18n::t(forbidden), "forbidden live action");
        }
        assert!(
            matches!(t.role, Role::ListItem | Role::Switch | Role::ComboBox | Role::ListBoxOption | Role::TextInput | Role::Button),
            "unsafe action role {:?}",
            t.role
        );
        if t.role == Role::Button {
            assert_eq!(label, i18n::t("Cancel"));
        }
    }
    fn pointer_rect(&mut self, w: egui::WidgetRect, label: &str) -> Value {
        // A compact baseline can clip a control even though some of its
        // live interaction rect is reachable. Click only that actual visible
        // intersection and report the clipping; never call it a full hit.
        let screen = self.raw.ctx.content_rect();
        let visible = w.rect.intersect(w.interact_rect).intersect(screen);
        assert!(w.enabled && w.sense.senses_click() && visible.is_positive());
        let pos = visible.center();
        let full_geometry = screen.expand(0.5).contains_rect(w.rect) && w.interact_rect.expand(0.5).contains_rect(w.rect);
        if self.strict_fit {
            assert!(full_geometry && visible.contains(w.rect.center()), "R1 actual pointer must have full control geometry: {label:?}");
        }
        assert!(visible.contains(pos));
        self.event(egui::Event::PointerMoved(pos));
        let egui_hover = self.raw.ctx.read_response(w.id).is_some_and(|r| r.hovered() && r.interact_rect.contains(pos));
        let craft_hover = pho_ui::runtime::pointer::hovers(&self.raw.ctx, w.id);
        assert!(
            egui_hover || craft_hover,
            "actual pointer owner missing for {label:?}; layer {:?}, expected {:?}",
            self.raw.ctx.layer_id_at(pos),
            w.layer_id
        );
        for pressed in [true, false] {
            self.raw.input_mut().events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            step(&mut self.raw);
        }
        self.frames();
        json!({"route":"pointer","target":label,"pos":[pos.x,pos.y],"egui_hover":egui_hover,"craft_hover":craft_hover,
            "widget":rect(w.rect),"interaction_clip":rect(w.interact_rect),"visible_intersection":rect(visible),
            "full_geometry":full_geometry,"widget_center_hittable":visible.contains(w.rect.center())})
    }
    fn pointer(&mut self, t: &Target) -> Value {
        Self::safe_action(t);
        let unavailable = if let Some(w) = t.widget {
            assert!(w.enabled && w.sense.senses_click(), "unexpected non-action widget: {}", t.record(&self.raw.ctx));
            if !w.visible || !w.rect.intersect(w.interact_rect).intersect(self.raw.ctx.content_rect()).is_positive() {
                Some("no-visible-intersection")
            } else {
                return self.pointer_rect(w, t.label.as_deref().unwrap_or(""));
            }
        } else {
            Some("no-registered-widget")
        };
        assert!(!self.strict_fit, "R1 actual pointer may not use R0 no-hit recovery: {}", t.record(&self.raw.ctx));
        // A measured baseline may have no physical hit (VI Compiler's
        // right-column switch at 900pt, for example). Do not send a click
        // somewhere else or claim pointer activation; preserve the actual
        // negative and use the separate existing, safe AT route.
        assert!(t.in_settings || t.role == Role::ListBoxOption);
        let observed = t.record(&self.raw.ctx);
        let action = if t.role == Role::TextInput { Action::Focus } else { Action::Click };
        let fallback = self.access(t, action);
        json!({"route":"no-pointer-AT-recovery","reason":unavailable,"physical_pointer_sent":false,"observed":observed,"recovery":fallback})
    }
    fn access(&mut self, t: &Target, action: Action) -> Value {
        Self::safe_action(t);
        assert!(matches!(action, Action::Click | Action::Focus));
        if t.role == Role::TextInput {
            assert_eq!(action, Action::Focus);
        }
        self.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node: t.node,
            target_tree: t.tree,
            data: None,
        }));
        json!({"route":format!("accesskit-{action:?}"),"target":t.label})
    }
    fn key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.event(egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: egui::Modifiers::NONE });
        }
    }
    fn select_tab(&mut self, tab: SettingsTab, route: Route) -> Value {
        let label = i18n::t(tab_label(tab));
        let target = self.action_target(Role::ListItem, label);
        let data = match route {
            Route::Pointer => self.pointer(&target),
            Route::At => self.access(&target, Action::Click),
            Route::Keyboard => {
                self.access(&target, Action::Focus);
                let focused = self.action_target(Role::ListItem, label);
                assert!(focused.owner_focus(), "real tab focus must precede Enter");
                self.key(egui::Key::Enter);
                json!({"route":"accesskit-focus+Enter","target":label,"focus":focused.record(&self.raw.ctx)})
            }
        };
        assert_eq!(self.draft().tab, tab);
        data
    }
    fn toggle(&mut self, key: &'static str, route: Route) -> Value {
        let target = self.action_target(Role::Switch, i18n::t(key));
        match route {
            Route::Pointer => self.pointer(&target),
            Route::At => self.access(&target, Action::Click),
            Route::Keyboard => {
                self.access(&target, Action::Focus);
                let focused = self.action_target(Role::Switch, i18n::t(key));
                assert!(focused.owner_focus(), "real switch focus must precede Space");
                self.key(egui::Key::Space);
                json!({"route":"accesskit-focus+Space","target":key,"focus":focused.record(&self.raw.ctx)})
            }
        }
    }
    fn choose(&mut self, key: &'static str, label: &str) -> Value {
        let field = self.action_target(Role::ComboBox, i18n::t(key));
        let opening = self.pointer(&field);
        let option = self.action_target(Role::ListBoxOption, label);
        // This real AT route does not pretend that a clipped popup option
        // was reachable by pointer. Record its actual bounds separately.
        let observed = option.record(&self.raw.ctx);
        let selecting = if option.hit_bounds(self.raw.ctx.content_rect())
            && option.widget.is_some_and(|w| self.raw.ctx.layer_id_at(w.rect.center()) == Some(w.layer_id))
        {
            self.pointer(&option)
        } else {
            self.access(&option, Action::Click)
        };
        json!({"open":opening,"option":observed,"select":selecting})
    }
    fn type_suffix(&mut self, key: &'static str, suffix: &str) -> Value {
        let target = self.action_target(Role::TextInput, i18n::t(key));
        let click = self.pointer(&target);
        let focused = self.action_target(Role::TextInput, i18n::t(key));
        assert!(focused.owner_focus(), "never type without actual draft field focus");
        self.key(egui::Key::End);
        assert!(self.action_target(Role::TextInput, i18n::t(key)).owner_focus());
        self.event(egui::Event::Text(suffix.into()));
        json!({"route":click,"typed":suffix,"focus":focused.record(&self.raw.ctx)})
    }
    fn cancel(&mut self) -> Value {
        let cancel = self.action_target(Role::Button, i18n::t("Cancel"));
        let route = self.pointer(&cancel);
        assert!(!self.is_open() && self.raw.state().settings_dialog.is_none());
        route
    }
    fn close_overlay(&mut self) -> Value {
        assert!(self.is_open());
        let _ = self.collect();
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("pho-typeset-dialog-close", dialogs::SETTINGS)));
        let found = self
            .ids
            .borrow()
            .iter()
            .copied()
            .filter_map(|id| self.raw.ctx.widget_rect_last_pass(id))
            .filter(|w| {
                // The actual egui Area itself registers an interactable
                // background widget (area.rs background_widget_id); the
                // application Close click is the separate child response.
                w.layer_id == layer
                    && w.id != layer.id.with("move")
                    && w.sense.senses_click()
                    && w.enabled
                    && w.rect.is_positive()
                    && w.rect.is_finite()
                    && w.interact_rect.contains(w.rect.center())
            })
            .collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "actual Settings close overlay widget");
        let w = found[0];
        let w = self.raw.ctx.layer_transform_to_global(w.layer_id).map_or(w, |t| w.transform(t));
        assert_eq!(self.raw.ctx.layer_id_at(w.rect.center()), Some(layer));
        let route = self.pointer_rect(w, "Settings close overlay");
        assert!(!self.is_open() && self.raw.state().settings_dialog.is_none());
        route
    }
    fn escape_draft(&mut self) -> Value {
        assert!(self.is_open());
        self.key(egui::Key::Escape);
        let first = !self.is_open();
        if self.strict_fit {
            assert!(first, "R1 preserves first-Escape dismissal from actual focused draft field");
        }
        let second = if first {
            None
        } else {
            self.key(egui::Key::Escape);
            Some(!self.is_open())
        };
        let fallback = if second == Some(false) {
            // R0 may expose text-field Escape handling that does not close
            // the dialog. Preserve actual negative result and safe cancel.
            Some(self.cancel())
        } else {
            None
        };
        assert!(!self.is_open() && self.raw.state().settings_dialog.is_none());
        json!({"first_escape_closed":first,"second_escape_closed":second,"cancel_after_escape_if_needed":fallback})
    }
    fn reopen(&mut self, case: Case, variant: Variant, tab: SettingsTab) {
        assert!(!self.is_open() && !self.raw.state().dialog_open());
        self.raw.state_mut().settings_dialog = Some(prefs(case, variant, tab));
        self.raw.state_mut().settings_focus = true;
        self.frames();
        assert!(self.is_open());
    }
}

#[derive(Clone, Copy)]
enum Route {
    Pointer,
    At,
    Keyboard,
}

/// Actual text paint; a missing matching galley is not a clipping claim.
/// Non-text icons/switches are observed as real widget bounds; text title and
/// descriptive labels have separate observations.
fn paint(h: &H, t: &Target, display: &str) -> Value {
    fn visit(shape: &egui::Shape, clip: egui::Rect, region: egui::Rect, display: &str, out: &mut Vec<Value>) {
        match shape {
            egui::Shape::Text(text) => {
                let ink = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                if text.galley.text() == display && ink.is_finite() && region.expand(1.).contains(ink.center()) {
                    out.push(json!({"ink":rect(ink),"clip":rect(clip),"elided":text.galley.elided,
                        "inside_region":region.expand(0.5).contains_rect(ink),"inside_clip":clip.expand(0.5).contains_rect(ink)}));
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, clip, region, display, out);
                }
            }
            _ => (),
        }
    }
    let region = t.widget.map(|w| (w.rect, "widget")).or_else(|| t.at.map(|r| (r, "at")));
    let mut out = Vec::new();
    if let Some((r, _)) = region {
        for s in &h.raw.output().shapes {
            visit(&s.shape, s.clip_rect, r, display, &mut out);
        }
    }
    json!({"display":display,"region_source":region.map(|(_,kind)|kind),"matching_text_paint_observed":region.map(|_|!out.is_empty()),"matches":out})
}
/// Non-text ink for Settings controls whose clipping is visible in R0.
/// The pinned Craft Switch paints separate rounded Rect surfaces for its
/// track and square thumb. SelectFace's disclosure chevron is a three-point
/// Path at the field's trailing edge. Button/field faces are actual Rects.
/// Observe only matching real shapes in the control region, including the
/// actual painter clip, and do not count an unrelated background as a face.
fn control_ink(h: &H, t: &Target) -> Value {
    fn visit(shape: &egui::Shape, clip: egui::Rect, region: egui::Rect, role: Role, out: &mut Vec<Value>) {
        let kind = match shape {
            egui::Shape::Vec(shapes) => {
                for s in shapes {
                    visit(s, clip, region, role, out);
                }
                return;
            }
            egui::Shape::Rect(s) => {
                let r = s.rect;
                if s.fill == egui::Color32::TRANSPARENT && s.stroke.width <= 0. {
                    return;
                }
                if !region.expand(1.0).contains_rect(r) || !r.is_positive() {
                    return;
                }
                let near_y = (r.center().y - region.center().y).abs() <= 1.0;
                if role == Role::Switch
                    && near_y
                    && (r.width() - region.width()).abs() <= 1.0
                    && (r.width() - 2. * r.height()).abs() <= 1.5
                    && (r.center().x - region.center().x).abs() <= 1.0
                {
                    "switch-track"
                } else if role == Role::Switch && near_y && (r.width() - r.height()).abs() <= 1.0 && r.width() > 2. && r.width() < region.width() / 2.
                {
                    "switch-thumb"
                } else if matches!(role, Role::Button | Role::ComboBox | Role::TextInput)
                    && (r.width() - region.width()).abs() <= 1.0
                    && (r.height() - region.height()).abs() <= 1.0
                    && r.center().distance(region.center()) <= 1.0
                {
                    "control-face"
                } else {
                    return;
                }
            }
            egui::Shape::Path(path) if role == Role::ComboBox && path.points.len() == 3 => {
                let r = path.visual_bounding_rect();
                if !r.is_positive()
                    || !region.expand(1.0).contains_rect(r)
                    || r.center().x < region.right() - region.height()
                    || (r.center().y - region.center().y).abs() > region.height() / 4.
                    || r.width() > region.height()
                    || r.height() > region.height()
                {
                    return;
                }
                "select-trailing-arrow"
            }
            _ => return,
        };
        let ink = shape.visual_bounding_rect();
        if ink.is_positive() && ink.is_finite() {
            out.push(json!({"kind":kind,"ink":rect(ink),"clip":rect(clip),"inside_clip":clip.expand(0.5).contains_rect(ink)}));
        }
    }
    let mut observed = Vec::new();
    if let Some(w) = t.widget {
        for s in &h.raw.output().shapes {
            visit(&s.shape, s.clip_rect, w.rect, t.role, &mut observed);
        }
    }
    json!(observed)
}

fn observation(h: &H, all: &[Target], role: Role, label: &str, display: Option<&str>, expected_disabled: Option<bool>) -> Value {
    let nodes = all.iter().filter(|t| t.role == role && t.label.as_deref() == Some(label)).collect::<Vec<_>>();
    let matches = nodes
        .iter()
        .map(|t| {
            let mut r = t.record(&h.raw.ctx);
            r["paint"] = display.map_or(Value::Null, |display| paint(h, t, display));
            if h.strict_fit && matches!(role, Role::Switch | Role::ComboBox | Role::TextInput | Role::Button) {
                r["control_ink"] = control_ink(h, t);
            }
            r
        })
        .collect::<Vec<_>>();
    let modal_count = nodes.iter().filter(|t| t.in_settings).count();
    json!({"expected_role":format!("{role:?}"),"expected_label":label,"expected_disabled":expected_disabled,
        "modal_at_matches":modal_count,"outside_modal_at_matches":nodes.len()-modal_count,
        "observation":match matches.len(){0=>"at-absent",1=>"unique-at",_=>"ambiguous-at"},"matches":matches})
}
fn geometry(h: &mut H, case: Case, variant: Variant) -> Value {
    let all = h.collect();
    let p = h.draft().clone();
    let mut nav = Vec::new();
    for (tab, label) in TABS {
        let mut record = observation(h, &all, Role::ListItem, i18n::t(label), Some(i18n::t(label)), Some(false));
        record["expected_selected"] = json!(p.tab == tab);
        nav.push(record);
    }
    let dialog = observation(h, &all, Role::Dialog, i18n::t("Settings"), Some(i18n::t("Settings")), None);
    let footer = ["Cancel", "Save"]
        .into_iter()
        .map(|label| observation(h, &all, Role::Button, i18n::t(label), Some(i18n::t(label)), Some(false)))
        .collect::<Vec<_>>();
    let close = all
        .iter()
        .filter(|t| t.role == Role::Button && t.label.as_deref().is_some_and(|s| s == i18n::t("Close") || s == "Close"))
        .map(|t| t.record(&h.raw.ctx))
        .collect::<Vec<_>>();
    let overlay_layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("pho-typeset-dialog-close", dialogs::SETTINGS)));
    let close_overlay=h.ids.borrow().iter().copied().filter_map(|id|h.raw.ctx.widget_rect_last_pass(id)).filter(|w|w.layer_id==overlay_layer&&w.sense.senses_click())
        .map(|w|h.raw.ctx.layer_transform_to_global(w.layer_id).map_or(w,|t|w.transform(t)))
        .map(|w|json!({"id":format!("{:?}",w.id),"role":if w.id==overlay_layer.id.with("move"){"area-background"}else{"close-child"},
            "widget":rect(w.rect),"clip":rect(w.interact_rect),"enabled":w.enabled,"center_layer_matches":h.raw.ctx.layer_id_at(w.rect.center())==Some(w.layer_id)})).collect::<Vec<_>>();
    let mut controls = Vec::new();
    let mut displays = Vec::new();
    // Page descriptions are actual passive Label nodes and actual glyphs,
    // not inferred from the associated action name.
    let mut label = |key: &'static str| displays.push(observation(h, &all, Role::Label, i18n::t(key), Some(i18n::t(key)), None));
    let mut control =
        |role, key: &'static str, display: Option<&str>, disabled| controls.push(observation(h, &all, role, i18n::t(key), display, Some(disabled)));
    label(tab_label(p.tab));
    match p.tab {
        SettingsTab::Editor => {
            for (key, desc) in [
                ("Autosave", "Save edited files after a short pause"),
                ("Line wrapping", "Wrap long source lines to the editor width"),
                ("Equation preview", "Show the formula under the cursor, typeset by your TeX install once you approve compiling"),
            ] {
                label(key);
                label(desc);
                control(Role::Switch, key, None, false);
            }
            label("Editor font size");
            label("Size of the source text, in points");
            control(Role::ComboBox, "Editor font size", Some(&format!("{:.0} pt", p.font_size)), false);
        }
        SettingsTab::Spelling => {
            label("Spellcheck language");
            label("Dictionary used by Check Spelling; it comes from the local aspell");
            if p.spell_languages.is_empty() {
                label("No aspell dictionaries were found on this computer.");
            }
            let lang = p.spell_language.clone().unwrap_or_else(|| {
                p.spell_default.as_ref().map_or_else(|| i18n::t("Default").to_owned(), |l| i18n::tf("Default ({language})", &[("language", l)]))
            });
            control(Role::ComboBox, "Spellcheck language", Some(&lang), false);
        }
        SettingsTab::Compiler => {
            label("Compiler");
            if p.typst {
                label("Typst projects always compile with the typst command");
                label("Typst");
            } else {
                label("LaTeX engine for this window; Project default follows pho-typeset.toml");
                let engine = p.engine.map_or_else(
                    || i18n::tf("Project default ({engine})", &[("engine", i18n::t(p.project_engine.label()).trim_end_matches(" (recommended)"))]),
                    |e| i18n::t(e.label()).to_owned(),
                );
                control(Role::ComboBox, "Compiler", Some(&engine), false);
            }
            for (key, desc, disabled) in [
                ("Auto compile", "Compile after each save, including autosave", false),
                (
                    "Draft mode (skip images)",
                    "Draw frames instead of images to compile faster; latexmk only",
                    p.typst || p.engine.is_some_and(|e| e != Engine::Latexmk),
                ),
                ("Stop on first error", "Stop TeX at the first error instead of trying to finish the PDF", p.typst),
            ] {
                label(key);
                label(desc);
                control(Role::Switch, key, None, disabled);
            }
            label("External compiles start fresh. Leftover staging is kept; there is no verified reusable cache to clear.");
        }
        SettingsTab::Appearance => {
            label("Theme");
            label("Light, dark, or follow the system");
            control(Role::ComboBox, "Theme", Some(theme_label(p.theme)), false);
            label("Interface language");
            label("Menus and messages; missing translations show in English");
            let name = &p.languages.iter().find(|(code, _)| code == &p.language).unwrap().1;
            control(Role::ComboBox, "Interface language", Some(name), false);
        }
        SettingsTab::ReferenceLibrary => {
            label("Choose a machine-local .bib library separately from project bibliography settings.");
            label("Remembered locations are not opened automatically.");
            control(Role::Button, "Open local reference library…", Some(i18n::t("Open local reference library…")), false);
        }
        SettingsTab::Ai => {
            if let Some(ai) = &p.ai {
                label("Provider");
                label("Requests go only to this provider, after a preview and your Send");
                let provider = ai.providers.iter().find(|r| r.id == ai.provider).unwrap();
                assert!(!provider.key_env_set && !provider.key_stored);
                control(Role::ComboBox, "Provider", Some(&provider.label), false);
                label("Model");
                label("The model name the provider expects");
                control(Role::TextInput, "Model", Some(&ai.model), false);
                if ai.provider == "compatible" {
                    label("Base URL");
                    label("Ends in /v1, for example http://localhost:11434/v1; plain http only for localhost");
                    control(Role::TextInput, "Base URL", Some(&ai.base_url), false);
                }
                label("API key");
                label("Read from the environment or the system keychain; never logged");
                let status = i18n::tf(
                    if provider.requires_key {
                        "No key found. Set {env} in the environment before sending a request."
                    } else {
                        "No key required. Set {env} if this endpoint needs one."
                    },
                    &[("env", provider.key_env.as_deref().unwrap())],
                );
                displays.push(observation(h, &all, Role::Label, &status, Some(&status), None));
                control(Role::Button, "Remember key in system keychain", Some(i18n::t("Remember key in system keychain")), true);
                control(Role::Button, "Forget stored key", Some(i18n::t("Forget stored key")), true);
            } else {
                label("AI settings are unavailable.");
            }
        }
    }
    let scroll = all
        .iter()
        .filter(|t| t.in_settings && matches!(t.role, Role::ScrollView | Role::ScrollBar))
        .map(|t| t.record(&h.raw.ctx))
        .collect::<Vec<_>>();
    json!({"case":case.metadata(),"variant":variant.name(),"page":tab_name(p.tab),
        "viewport":rect(h.raw.ctx.content_rect()),"dialog":dialog,"navigation":nav,"footer":footer,"close_at":close,"close_overlay":close_overlay,
        "page_controls":controls,"page_display":displays,"scroll_at":scroll,
        "configured_pane_radius_token":theme::radius::PANE,"configured_pane_gap_token":theme::size::UNIT})
}
fn require_full_fit(record: &Value) {
    let context = || format!("{}/{}", record["case"]["case"], record["page"]);
    for category in ["navigation", "footer", "page_controls"] {
        for observation in record[category].as_array().unwrap() {
            let label = &observation["expected_label"];
            assert_eq!(observation["modal_at_matches"], 1, "{} {label}: unique actual modal AT", context());
            assert_eq!(observation["outside_modal_at_matches"], 0, "{} {label}: not a background match", context());
            let matches = observation["matches"].as_array().unwrap();
            assert_eq!(matches.len(), 1);
            let m = &matches[0];
            assert_eq!(m["full_geometry"], true, "{} {label}: full interaction geometry required: {m}", context());
            assert_eq!(m["center_layer_matches"], true, "{} {label}: actual control layer", context());
            assert_eq!(m["disabled"], observation["expected_disabled"], "{} {label}: unchanged disabled meaning", context());
            assert_eq!(m["hit_bounds"], !m["disabled"].as_bool().unwrap(), "{} {label}: actual enabled/disabled hit bounds", context());
            if category == "navigation" {
                assert_eq!(m["selected"], observation["expected_selected"], "{} {label}: actual selected tab", context());
            }
            // Require measured, actually painted switch surfaces and select
            // arrows, not merely a retained AT label or a full WidgetRect.
            let kinds: &[&str] = match observation["expected_role"].as_str().unwrap() {
                "Switch" => &["switch-track", "switch-thumb"],
                "ComboBox" => &["control-face", "select-trailing-arrow"],
                "TextInput" => &["control-face"],
                "Button" if category == "footer" => &["control-face"],
                _ => &[],
            };
            for kind in kinds {
                let ink = m["control_ink"].as_array().unwrap().iter().filter(|r| r["kind"] == *kind).collect::<Vec<_>>();
                assert!(!ink.is_empty(), "{} {label}: no actual {kind} paint in {:?}", context(), m["control_ink"]);
                assert!(ink.iter().all(|r| r["inside_clip"] == true), "{} {label}: actual {kind} ink clipped {ink:?}", context());
            }
        }
    }
    let dialog = record["dialog"]["matches"].as_array().unwrap();
    assert_eq!(dialog.len(), 1);
    assert_eq!(dialog[0]["full_geometry"], true, "{}: modal fits viewport", context());
    let close = record["close_at"].as_array().unwrap();
    assert_eq!(close.len(), 1);
    assert_eq!(close[0]["in_settings_subtree"], true);
    let overlay = record["close_overlay"].as_array().unwrap().iter().filter(|e| e["role"] == "close-child").collect::<Vec<_>>();
    assert_eq!(overlay.len(), 1);
    assert_eq!(overlay[0]["center_layer_matches"], true);
    assert_eq!(overlay[0]["widget"], overlay[0]["clip"], "{} actual Close child fully visible", context());

    for category in ["page_display", "page_controls", "navigation", "footer", "dialog"] {
        let one;
        let observations = if category == "dialog" {
            one = vec![record["dialog"].clone()];
            &one
        } else {
            record[category].as_array().unwrap()
        };
        for observation in observations {
            let label = &observation["expected_label"];
            let matches = observation["matches"].as_array().unwrap();
            assert!(!matches.is_empty(), "{} {label}: expected actual retained text/control", context());
            // The Typst fixture also has an unrelated background status-bar
            // "Typst" label. Retain/report that match, but never count its
            // paint as the real modal's paint. Other matches must be modal.
            let modal = matches.iter().filter(|m| m["in_settings_subtree"] == true).collect::<Vec<_>>();
            assert!(!modal.is_empty(), "{} {label}: actual modal text", context());
            if modal.len() != matches.len() {
                assert!(
                    category == "page_display" && record["variant"] == "typst" && label.as_str() == Some(i18n::t("Typst")),
                    "{} {label}: unexpected background match",
                    context()
                );
            }
            for m in modal {
                if m["paint"].is_null() {
                    // A switch's visible name is measured as a separate
                    // passive label; its track/thumb are asserted above.
                    assert_eq!(observation["expected_role"], "Switch");
                    continue;
                }
                let paint = &m["paint"];
                assert_eq!(paint["matching_text_paint_observed"], true, "{} {label}: real text paint required", context());
                let text = paint["matches"].as_array().unwrap();
                assert!(!text.is_empty());
                for g in text {
                    assert_eq!(g["inside_clip"], true, "{} {label}: actual text paint clipped: {g}", context());
                    // The existing VI Reference nav caption intentionally
                    // elides within its 200pt rail. No new elision allowed.
                    let allowed =
                        category == "navigation" && record["case"]["locale"] == "vi" && label.as_str() == Some(i18n::t("Local reference library"));
                    assert!(!g["elided"].as_bool().unwrap() || allowed, "{} {label}: unexpected text elision", context());
                }
            }
        }
    }
}

fn wheel_page(h: &mut H) -> Value {
    // The Model field lives inside the actual Settings page ScrollArea. A
    // physical wheel there exercises scrolling without activating anything.
    let nodes = h.collect();
    let field = nodes.iter().find(|t| t.in_settings && t.role == Role::TextInput && t.label.as_deref() == Some(i18n::t("Model"))).unwrap();
    let Some(w) = field.widget else {
        return json!({"wheel":"not-sent","reason":"no registered live model rect"});
    };
    let hit = w.rect.intersect(w.interact_rect).intersect(h.raw.ctx.content_rect());
    if !hit.is_positive() {
        return json!({"wheel":"not-sent","reason":"model clip unavailable"});
    }
    let pos = hit.center();
    h.event(egui::Event::PointerMoved(pos));
    for _ in 0..4 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -160.),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
    }
    for _ in 0..6 {
        h.frames();
    }
    h.event(egui::Event::PointerGone);
    let after = h
        .collect()
        .into_iter()
        .find(|t| t.in_settings && t.role == Role::TextInput && t.label.as_deref() == Some(i18n::t("Model")))
        .and_then(|t| t.widget);
    json!({"wheel":"actual-events","pos":[pos.x,pos.y],"events":4,
        "model_widget_before":rect(w.rect),"model_widget_after":after.map(|a|rect(a.rect)),
        "model_displacement_y":after.map(|a|a.rect.top()-w.rect.top())})
}
fn geometry_matrix(strict_fit: bool) {
    let mut matrix = cases(&COMPACT, &[100, 125, 150]);
    matrix.extend(cases(&[(1920, 1080)], &[100]));
    assert_eq!(matrix.len(), 28);
    for case in matrix {
        let f = SettingsFixture::new(Variant::Normal);
        let (mut h, proof) = H::new(case, &f, SettingsTab::Editor, false, strict_fit);
        for (tab, _) in TABS {
            let action = if h.draft().tab != tab { h.select_tab(tab, Route::At) } else { json!("synthetic setup tab") };
            let mut record = geometry(&mut h, case, f.variant);
            record["selection_route"] = action;
            if tab == SettingsTab::Ai {
                record["scroll_route"] = wheel_page(&mut h);
                record["after_scroll"] = geometry(&mut h, case, f.variant);
            }
            proof.unchanged(&h, &f);
            if strict_fit {
                eprintln!("VUX5_SETTINGS_FIT_GEOMETRY {}", record);
                require_full_fit(&record);
                if tab == SettingsTab::Ai {
                    require_full_fit(&record["after_scroll"]);
                }
            } else {
                eprintln!("VUX5_SETTINGS_GEOMETRY {}", record);
            }
        }
        h.cancel();
        proof.unchanged(&h, &f);
    }
    assert!(i18n::set_language("en"));
}

fn disabled_variants(strict_fit: bool) {
    let matrix = cases(&[(900, 600)], &[100]);
    for case in matrix {
        for (variant, tab) in [
            (Variant::MissingDictionary, SettingsTab::Spelling),
            (Variant::Typst, SettingsTab::Compiler),
            (Variant::AiUnavailable, SettingsTab::Ai),
            (Variant::LatexNonDraft, SettingsTab::Compiler),
        ] {
            let f = SettingsFixture::new(variant);
            let (mut h, proof) = H::new(case, &f, tab, false, strict_fit);
            let all = h.collect();
            if matches!(variant, Variant::Typst | Variant::LatexNonDraft) {
                for (key, disabled) in [("Draft mode (skip images)", true), ("Stop on first error", variant == Variant::Typst)] {
                    let nodes = all.iter().filter(|t| t.role == Role::Switch && t.label.as_deref() == Some(i18n::t(key))).collect::<Vec<_>>();
                    assert_eq!(nodes.len(), 1);
                    assert_eq!(nodes[0].disabled, disabled);
                }
            } else {
                let label = if variant == Variant::AiUnavailable {
                    "AI settings are unavailable."
                } else {
                    "No aspell dictionaries were found on this computer."
                };
                assert!(all.iter().any(|t| t.role == Role::Label && t.label.as_deref() == Some(i18n::t(label))));
            }
            let record = geometry(&mut h, case, variant);
            h.cancel();
            proof.unchanged(&h, &f);
            if strict_fit {
                eprintln!("VUX5_SETTINGS_FIT_VARIANT {}", record);
                require_full_fit(&record);
            } else {
                eprintln!("VUX5_SETTINGS_VARIANT {}", record);
            }
        }
    }
    assert!(i18n::set_language("en"));
}

fn real_draft_controls_and_cancel_routes(strict_fit: bool) {
    let cases = cases(&[(900, 600), (1920, 1080)], &[100]);
    assert_eq!(cases.len(), 8);
    for case in cases {
        let f = SettingsFixture::new(Variant::Normal);
        let (mut h, proof) = H::new(case, &f, SettingsTab::Editor, false, strict_fit);
        let mut actions = Vec::new();
        actions.push(h.toggle("Autosave", Route::Pointer));
        assert!(h.draft().autosave);
        actions.push(h.toggle("Line wrapping", Route::Keyboard));
        assert!(!h.draft().line_wrap);
        actions.push(h.choose("Editor font size", "17 pt"));
        assert_eq!(h.draft().font_size, 17.);
        proof.unchanged(&h, &f);
        actions.push(h.select_tab(SettingsTab::Spelling, Route::Keyboard));
        actions.push(h.choose("Spellcheck language", DICTIONARY));
        assert_eq!(h.draft().spell_language.as_deref(), Some(DICTIONARY));
        actions.push(h.select_tab(SettingsTab::Compiler, Route::Pointer));
        actions.push(h.choose("Compiler", i18n::t(Engine::PdfLatex.label())));
        assert_eq!(h.draft().engine, Some(Engine::PdfLatex));
        let nodes = h.collect();
        assert!(nodes.iter().any(|t| t.role == Role::Switch && t.label.as_deref() == Some(i18n::t("Draft mode (skip images)")) && t.disabled));
        actions.push(h.toggle("Auto compile", Route::At));
        assert!(h.draft().auto_compile);
        actions.push(h.toggle("Stop on first error", Route::Pointer));
        assert!(h.draft().halt_on_error);
        proof.unchanged(&h, &f);
        actions.push(h.select_tab(SettingsTab::Appearance, Route::At));
        let opposite = if case.theme == egui::Theme::Dark { ThemeChoice::Light } else { ThemeChoice::Dark };
        actions.push(h.choose("Theme", theme_label(opposite)));
        assert_eq!(h.draft().theme, opposite);
        let other = if case.language == "en" { "vi" } else { "en" };
        let other_name = h.draft().languages.iter().find(|(code, _)| code == other).unwrap().1.clone();
        actions.push(h.choose("Interface language", &other_name));
        assert_eq!(h.draft().language, other);
        assert_eq!(i18n::language(), case.language);
        proof.unchanged(&h, &f);
        actions.push(h.select_tab(SettingsTab::ReferenceLibrary, Route::Pointer));
        let ref_action = h.action_target(Role::Button, i18n::t("Open local reference library…"));
        actions.push(json!({"reference_action_observed_not_activated":ref_action.record(&h.raw.ctx)}));
        actions.push(h.select_tab(SettingsTab::Ai, Route::Pointer));
        actions.push(h.choose("Provider", REMOTE));
        assert_eq!(h.draft().ai.as_ref().unwrap().provider, "fixture-required");
        assert_eq!(h.draft().ai.as_ref().unwrap().model, "fixture-remote-model");
        actions.push(h.choose("Provider", COMPATIBLE));
        assert_eq!(h.draft().ai.as_ref().unwrap().provider, "compatible");
        assert_eq!(h.draft().ai.as_ref().unwrap().model, MODEL);
        actions.push(h.type_suffix("Model", "-draft"));
        assert_eq!(h.draft().ai.as_ref().unwrap().model, format!("{MODEL}-draft"));
        actions.push(h.type_suffix("Base URL", "/fixture"));
        assert_eq!(h.draft().ai.as_ref().unwrap().base_url, format!("{BASE_URL}/fixture"));
        assert!(h.draft().ai.as_ref().unwrap().providers.iter().all(|p| !p.key_env_set && !p.key_stored));
        proof.unchanged(&h, &f);
        let dismissal = if case.width == 900 && case.language == "en" {
            h.cancel()
        } else if case.width == 900 {
            h.close_overlay()
        } else {
            h.escape_draft()
        };
        proof.unchanged(&h, &f);
        // Reopen with the same explicitly assembled synthetic copy, not
        // the live settings/keychain path, and verify the edits were drafts.
        h.reopen(case, f.variant, SettingsTab::Editor);
        assert!(!h.draft().autosave && h.draft().line_wrap && h.draft().font_size == 13. && h.draft().engine.is_none());
        assert_eq!(h.draft().theme, theme(case));
        assert_eq!(h.draft().language, case.language);
        assert_eq!(h.draft().ai.as_ref().unwrap().model, MODEL);
        h.cancel();
        proof.unchanged(&h, &f);
        eprintln!(
            "{} {}",
            if strict_fit { "VUX5_SETTINGS_FIT_FLOW" } else { "VUX5_SETTINGS_FLOW" },
            json!({"case":case.metadata(),"actions":actions,"dismissal":dismissal,
            "live_preferences_source_and_private_state_unchanged":true,"synthetic_reopen_discarded_draft":true})
        );
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn fp3b_compiler_settings_note_is_passive_and_visible() {
    isolated_controls("fp3b_compiler_settings_note_child");
}

#[test]
#[ignore = "run through the isolated FP3b parent test"]
fn fp3b_compiler_settings_note_child() {
    for (width, height, language, theme) in [(900, 600, "vi", egui::Theme::Dark), (1366, 768, "en", egui::Theme::Light)] {
        let case = Case { width, height, percent: 100, language, theme };
        for variant in [Variant::Normal, Variant::Typst] {
            let f = SettingsFixture::new(variant);
            let (mut h, proof) = H::new(case, &f, SettingsTab::Compiler, false, true);
            let label = i18n::t("External compiles start fresh. Leftover staging is kept; there is no verified reusable cache to clear.");
            let all = h.collect();
            let matches = all.iter().filter(|t| t.label.as_deref() == Some(label) && t.in_settings).collect::<Vec<_>>();
            assert_eq!(matches.len(), 1, "one factual note in the actual Compiler page");
            let note = matches[0];
            assert_eq!(note.role, Role::Label);
            // Passive labels often have AT bounds rather than a retained WidgetRect.
            // Require actual unelided glyph paint inside those bounds and the clip,
            // not merely a synthetic/retained accessible label.
            assert!(note.widget.is_none_or(|w| !w.sense.senses_click()));
            let painted = paint(&h, note, label);
            let glyphs = painted["matches"].as_array().unwrap();
            assert!(!glyphs.is_empty(), "actual note glyphs expected: {painted}");
            assert!(
                glyphs.iter().all(|g| g["inside_region"] == true && g["inside_clip"] == true && g["elided"] == false),
                "the note must actually be visible and not truncated: {painted}"
            );
            eprintln!("FP3B_NOTE {}", json!({"case":case.metadata(),"typst":variant==Variant::Typst,"node":note.record(&h.raw.ctx),"paint":painted}));
            assert!(!h.raw.state().session.has_build_worker() && !h.raw.state().build_trusted);
            proof.unchanged(&h, &f);
            h.cancel();
            proof.unchanged(&h, &f);
        }
    }
    assert!(i18n::set_language("en"));
}

/// The existing cfg(test) library root is PID-scoped, not test-scoped.
/// Grow no global path hooks and race no unrelated test's private settings
/// writes: run this exact ignored child in its own process and fresh TempDir.
#[test]
fn vux5_settings_r0_actual_controls_isolated() {
    isolated_controls("vux5_settings_r0_control_child");
}
#[test]
fn vux5_settings_fit_r1_actual_controls_isolated() {
    isolated_controls("vux5_settings_fit_r1_control_child");
}
fn isolated_controls(child_name: &str) {
    let root = tempfile::tempdir().unwrap();
    for dir in ["tmp", "home", "cache", "config", "state", "data", "runtime"] {
        fs::create_dir(root.path().join(dir)).unwrap();
    }
    let child = format!("{}::{child_name}", module_path!().split_once("::").unwrap().1);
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
    #[cfg(windows)]
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", system_root);
    }
    let result = cmd.output().expect("exact isolated Settings test child");
    print!("{}", String::from_utf8_lossy(&result.stdout));
    eprint!("{}", String::from_utf8_lossy(&result.stderr));
    assert!(result.status.success(), "isolated Settings child failed: {}", result.status);
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"), "exact child test did not run");
}
#[test]
#[ignore = "internal exact child for isolated Settings control matrix, invoked by parent test"]
fn vux5_settings_r0_control_child() {
    let library = crate::library_directory().unwrap();
    assert!(library.starts_with(std::env::temp_dir()) && !library.exists(), "fresh test-private library root");
    geometry_matrix(false);
    disabled_variants(false);
    real_draft_controls_and_cancel_routes(false);
}
#[test]
#[ignore = "internal exact child for isolated strict Settings R1 fit, invoked by parent test"]
fn vux5_settings_fit_r1_control_child() {
    let library = crate::library_directory().unwrap();
    assert!(library.starts_with(std::env::temp_dir()) && !library.exists(), "fresh test-private library root");
    geometry_matrix(true);
    disabled_variants(true);
    real_draft_controls_and_cancel_routes(true);
}

fn private_settings_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX5_SETTINGS_PICTURES").expect("fresh ignored target/vux5-settings-*"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let meta = fs::symlink_metadata(&out).unwrap();
    assert!(meta.is_dir());
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux5-settings-") && fs::read_dir(&out).unwrap().next().is_none());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(meta.permissions().mode() & 0o077, 0);
    }
    out
}
#[test]
#[ignore = "writes actual VUX5 Settings R0 synthetic raster evidence to fresh private ignored output"]
fn vux5_settings_r0_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some() && std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_settings_output();
    let mut plan = Vec::new();
    for (tab, _) in TABS {
        for case in cases(&[(900, 600)], &[100]) {
            plan.push((case, Variant::Normal, tab, false));
        }
    }
    let compact = cases(&[(900, 600)], &[100]);
    for case in compact.iter().copied() {
        plan.push((case, Variant::Typst, SettingsTab::Compiler, false));
        if (case.language == "en" && case.theme == egui::Theme::Light) || (case.language == "vi" && case.theme == egui::Theme::Dark) {
            plan.push((case, Variant::MissingDictionary, SettingsTab::Spelling, false));
            plan.push((case, Variant::AiUnavailable, SettingsTab::Ai, false));
            plan.push((case, Variant::LatexNonDraft, SettingsTab::Compiler, false));
            plan.push((case, Variant::Normal, SettingsTab::Ai, true));
        }
    }
    for case in cases(&[(1920, 1080)], &[100])
        .into_iter()
        .filter(|c| (c.language == "en" && c.theme == egui::Theme::Light) || (c.language == "vi" && c.theme == egui::Theme::Dark))
    {
        plan.push((case, Variant::Normal, SettingsTab::Ai, false));
    }
    for case in cases(&[(900, 600)], &[125, 150]).into_iter().filter(|c| {
        (c.percent == 125 && c.language == "en" && c.theme == egui::Theme::Dark)
            || (c.percent == 150 && c.language == "vi" && c.theme == egui::Theme::Light)
    }) {
        plan.push((case, Variant::Normal, SettingsTab::Ai, false));
    }
    assert_eq!(plan.len(), 40);
    let name = |case: Case, v: Variant, t: SettingsTab, scrolled: bool| {
        format!("settings-{}-{}-{}-{}", v.name(), tab_name(t), if scrolled { "after-wheel" } else { "top" }, case.name())
    };
    write_json(&out.join("plan.json"),&json!(plan.iter().map(|&(c,v,t,scrolled)|json!({"name":name(c,v,t,scrolled),"case":c.metadata(),"variant":v.name(),"page":tab_name(t),"scrolled":scrolled})).collect::<Vec<_>>()));
    for v in [Variant::Normal, Variant::Typst] {
        let f = SettingsFixture::new(v);
        for (path, bytes) in &f.inner.before {
            let n = format!("fixture-{}-{}", v.name(), path.replace(['/', '\\'], "-"));
            let mut file = fs::OpenOptions::new().create_new(true).write(true).open(out.join(n)).unwrap();
            file.write_all(bytes).unwrap();
        }
    }
    let _gpu = crate::snapshots::gpu_lock();
    for (case, variant, tab, scrolled) in plan {
        let start = Instant::now();
        let f = SettingsFixture::new(variant);
        let (mut h, proof) = H::new(case, &f, tab, true, false);
        let mut scroll = None;
        if scrolled {
            scroll = Some(wheel_page(&mut h));
        }
        h.event(egui::Event::PointerGone);
        let mut record = geometry(&mut h, case, variant);
        record["scroll_route"] = json!(scroll);
        let image = crate::snapshots::render(&mut h.raw).expect("actual Vulkan renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        proof.unchanged(&h, &f);
        let n = name(case, variant, tab, scrolled);
        let mut file = fs::OpenOptions::new().create_new(true).write(true).open(out.join(format!("{n}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        h.cancel();
        proof.unchanged(&h, &f);
        record["source_private_state_unchanged"] = json!(true);
        record["elapsed_ms"] = json!(start.elapsed().as_millis());
        write_json(&out.join(format!("{n}.json")), &record);
        eprintln!("VUX5 Settings capture PASS {n} {}x{}", image.width(), image.height());
    }
    assert!(i18n::set_language("en"));
}
