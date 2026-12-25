//! VUX-4 Review R0. Exercise the actual workspace and current Review routes,
//! with only synthetic files, local feedback/decisions and a private test state.
//! Record clipping and elision honestly; no production style or handler change.

use super::*;
use crate::comments_store::{self, Comment, Decision, Reply};
use egui::accesskit::{Action, ActionRequest, NodeId, TreeId};
use pho_typeset_engine::review_exchange_store::LocalDecision;
use std::collections::BTreeMap;

type ReviewHarness = Harness<'static, PhoTypesetApp>;
const MAIN: &str = "\\documentclass{article}\n\\begin{document}\né đề line\n\\end{document}\n";
const METHOD: &str = "é đề line\n";
const REPLACEMENT: &str = "chủ đề";
const EXACT_NOTE: &str = "Unicode note";
const UNSAFE_NOTE: &str = "Unsafe note";
const DUP_NOTE: &str = "Duplicate note";
const DONE_NOTE: &str = "Done note";
const OUTSIDE: &str = "outside fixture must remain untouched\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReviewState {
    Empty,
    LegacyExact,
    LegacyUnsafe,
    VersionedExact,
    VersionedPending,
}

impl ReviewState {
    const RASTER: [Self; 5] = [Self::Empty, Self::LegacyExact, Self::LegacyUnsafe, Self::VersionedExact, Self::VersionedPending];

    fn name(self) -> &'static str {
        match self {
            Self::Empty => "legacy-empty",
            Self::LegacyExact => "legacy-exact",
            Self::LegacyUnsafe => "legacy-unavailable",
            Self::VersionedExact => "versioned-exact",
            Self::VersionedPending => "versioned-pending",
        }
    }

    fn versioned(self) -> bool {
        matches!(self, Self::VersionedExact | Self::VersionedPending)
    }

    fn pending(self) -> bool {
        self == Self::VersionedPending
    }
}

fn note(file: &str, source: &str, quote: &str, text: &str) -> Comment {
    let byte = source.find(quote).unwrap();
    let start = source[..byte].chars().count();
    Comment {
        file: file.into(),
        start,
        end: start + quote.chars().count(),
        quote: quote.into(),
        text: text.into(),
        resolved: false,
        replies: vec![Reply { text: "Keep synthetic reply".into(), parent: None }],
        suggestion: Some(REPLACEMENT.into()),
        decision: None,
    }
}

struct ReviewFixture {
    inner: Fixture,
    store: PathBuf,
    outside: PathBuf,
    notes: Vec<Comment>,
    legacy_raw: Vec<u8>,
    versioned: bool,
}

impl ReviewFixture {
    fn make(state: ReviewState) -> (Self, PhoTypesetApp) {
        let mut inner = Fixture::new();
        fs::write(inner.project.join("main.tex"), MAIN).unwrap();
        inner.before[0].1 = MAIN.as_bytes().to_vec();
        fs::write(inner.project.join("method.tex"), METHOD).unwrap();
        inner.before.push(("method.tex".into(), METHOD.as_bytes().to_vec()));
        let outside = inner.root.path().join("outside.tex");
        fs::write(&outside, OUTSIDE).unwrap();

        // Review's actual sidebar reads from the app's test recovery root;
        // use the same root for the engine's checked recovery as the existing
        // feedback_runtime_fixture. Test-mode recovery and source are private.
        let directory = crate::recovery_directory().unwrap();
        let mut app = PhoTypesetApp::empty();
        app.session = Session::with_recovery(directory.clone());
        app.line_editor = Some(line_editor::LineEditor::default());
        app.autosave = false;
        app.build_on_save = false;
        assert!(app.open_project(inner.project.clone(), None, false));
        app.screen = Screen::Editor;
        app.pane_layout = PaneLayout::Split;
        app.editor_mode = EditorMode::Source;
        app.toast = None;
        app.external_check_due = Some(Instant::now() + Duration::from_secs(60));
        let outline = app.session.execute("project.outline", &json!({})).unwrap();
        app.outline = serde_json::from_value(outline["entries"].clone()).unwrap();
        app.outline_revision = Some(app.session.revision());
        let store = comments_store::path(&directory, app.session.project().unwrap().root());
        let mut notes = Vec::new();
        if state.versioned() {
            notes.push(note("main.tex", MAIN, "đề", EXACT_NOTE));
        } else if state != ReviewState::Empty {
            let exact = note("method.tex", METHOD, "đề", EXACT_NOTE);
            let mut unsafe_note = exact.clone();
            unsafe_note.file = "../outside.tex".into();
            unsafe_note.text = UNSAFE_NOTE.into();
            let duplicate = note("main.tex", MAIN, "đề", DUP_NOTE);
            let mut done = note("main.tex", MAIN, "line", DONE_NOTE);
            done.resolved = true;
            done.suggestion = None;
            notes.extend([exact, unsafe_note, duplicate.clone(), duplicate, done]);
        }
        comments_store::save(&store, &notes).unwrap();
        let legacy_raw = fs::read(&store).unwrap();
        (Self { inner, store, outside, notes, legacy_raw, versioned: state.versioned() }, app)
    }

    fn assert_disk(&self, app: &PhoTypesetApp) {
        fn collect(base: &Path, dir: &Path, entries: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let relative = path.strip_prefix(base).unwrap().to_owned();
                let kind = entry.file_type().unwrap();
                if kind.is_dir() {
                    assert!(entries.insert(relative, None).is_none());
                    collect(base, &path, entries);
                } else {
                    assert!(kind.is_file(), "unexpected synthetic project entry");
                    assert!(entries.insert(relative, Some(fs::read(path).unwrap())).is_none());
                }
            }
        }
        let mut actual = BTreeMap::new();
        collect(&self.inner.project, &self.inner.project, &mut actual);
        let mut expected = BTreeMap::new();
        for (name, bytes) in &self.inner.before {
            let path = PathBuf::from(name);
            for dir in path.ancestors().skip(1).filter(|dir| !dir.as_os_str().is_empty()) {
                expected.insert(dir.to_owned(), None);
            }
            expected.insert(path, Some(bytes.clone()));
        }
        assert_eq!(actual, expected, "synthetic source/PDF tree or bytes changed");
        if self.versioned {
            self.assert_backup();
        }
        assert_eq!(fs::read_to_string(&self.outside).unwrap(), OUTSIDE);
        assert!(app.line_editor.is_some() && !app.editor_mode.is_visual() && app.pane_layout == PaneLayout::Split);
        assert!(!app.autosave && !app.build_on_save && !app.build_trusted && !app.session.status().is_running());
        assert!(app.pending.is_none() && !app.quit_approved);
        assert!(app.pending_pdf_load.is_none() && app.pdf.page_count() == 1 && app.current_pdf_key().is_some());
        assert!(app.pdf.reading_texture_ready_for_test());
    }

    fn raw(&self) -> Vec<u8> {
        fs::read(&self.store).unwrap()
    }

    fn assert_backup(&self) -> Vec<u8> {
        let prefix = format!("{}.legacy-", self.store.file_name().unwrap().to_string_lossy());
        let backups: Vec<_> = fs::read_dir(self.store.parent().unwrap())
            .unwrap()
            .map(Result::unwrap)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .collect();
        assert_eq!(backups.len(), 1, "one original private synthetic legacy backup");
        assert!(backups[0].file_type().unwrap().is_file());
        let bytes = fs::read(backups[0].path()).unwrap();
        assert_eq!(bytes, self.legacy_raw);
        bytes
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Buffers {
    revision: u64,
    docs: BTreeMap<String, (String, bool)>,
}
impl Buffers {
    fn capture(app: &PhoTypesetApp) -> Self {
        Self {
            revision: app.session.revision(),
            docs: app.session.documents().iter().map(|doc| (doc.relative.clone(), (doc.text.clone(), doc.dirty))).collect(),
        }
    }
    fn unchanged(&self, app: &PhoTypesetApp) {
        assert_eq!(*self, Self::capture(app), "review presentation changed the actual buffers/revision");
    }
}

fn frames(h: &mut ReviewHarness) {
    for _ in 0..5 {
        step(h);
    }
}

fn event(h: &mut ReviewHarness, event: egui::Event) {
    h.input_mut().events.push(event);
    frames(h);
}

#[derive(Clone, Copy, Debug)]
struct Probe {
    identity: (NodeId, TreeId),
    at: egui::Rect,
    widget: Option<(egui::Rect, egui::Rect)>,
    widget_id: Option<egui::Id>,
    widget_enabled: bool,
    widget_interactive: bool,
    enabled: bool,
    selected: Option<bool>,
    focused: bool,
}

fn by_label(h: &ReviewHarness, role: egui::Role, label: &str) -> Vec<Probe> {
    let mut out = Vec::new();
    for node in h.query_all_by_role_and_label(role, label) {
        let data = node.accesskit_node();
        let identity = data.locate();
        assert_eq!(identity.1, TreeId::ROOT);
        let at = node.rect();
        assert!(at.is_finite() && at.is_positive(), "invalid AT bounds for {role:?} {label:?}");
        let enabled = !data.is_disabled();
        let id = h
            .ctx
            .data(|data| data.get_temp::<Vec<egui::Id>>(egui::Id::unique("vux4-review-pass-ids")))
            .and_then(|ids| ids.into_iter().find(|id| id.accesskit_id() == identity.0));
        let widget = id.and_then(|id| h.ctx.widget_rect_last_pass(id));
        let widget = widget.map(|w| h.ctx.layer_transform_to_global(w.layer_id).map_or(w, |transform| w.transform(transform)));
        let focused =
            node.is_focused() && id.is_some_and(|id| pho_ui::runtime::focus::is_focused(&h.ctx, id) || h.ctx.memory(|memory| memory.has_focus(id)));
        out.push(Probe {
            identity,
            at,
            widget: widget.map(|w| (w.rect, w.interact_rect)),
            widget_id: widget.map(|w| w.id),
            widget_enabled: widget.is_some_and(|w| w.enabled),
            widget_interactive: widget.is_some_and(|w| w.sense.interactive()),
            enabled,
            selected: data.is_selected(),
            focused,
        });
    }
    out.sort_by(|a, b| a.at.top().total_cmp(&b.at.top()));
    out
}

fn unique(h: &ReviewHarness, role: egui::Role, label: &str) -> Probe {
    let probes = by_label(h, role, label);
    assert_eq!(probes.len(), 1, "expected one {role:?} {label:?}");
    probes[0]
}

fn pointer_center(h: &ReviewHarness, p: Probe) -> Option<egui::Pos2> {
    let (widget, hit) = p.widget?;
    (p.enabled
        && p.widget_enabled
        && p.widget_interactive
        && widget.is_positive()
        && widget.is_finite()
        && hit.contains(widget.center())
        && h.ctx.content_rect().contains(widget.center()))
    .then_some(widget.center())
}

fn access(h: &mut ReviewHarness, p: Probe, action: Action) {
    event(h, egui::Event::AccessKitActionRequest(ActionRequest { action, target_node: p.identity.0, target_tree: p.identity.1, data: None }));
}

fn activate(h: &mut ReviewHarness, p: Probe) -> &'static str {
    assert!(p.enabled);
    if let Some(pos) = pointer_center(h, p) {
        event(h, egui::Event::PointerMoved(pos));
        if p.widget_id.and_then(|id| h.ctx.read_response(id)).is_some_and(|response| response.hovered()) {
            for pressed in [true, false] {
                event(h, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            }
            return "pointer";
        }
        access(h, p, Action::Click);
        return "accesskit-after-unverified-hover";
    }
    // Baseline may expose clipped rows or nonmatching AT-only geometry.
    // Exercise the actual accessible route without calling that a pointer pass.
    access(h, p, Action::Click);
    if p.widget.is_none() { "accesskit-geometry-unknown" } else { "accesskit-clipped-or-noninteractive" }
}

fn click(h: &mut ReviewHarness, role: egui::Role, label: &str) -> &'static str {
    let p = unique(h, role, label);
    activate(h, p)
}

fn choose(h: &mut ReviewHarness, label: &'static str, value: &'static str) -> [&'static str; 2] {
    let a = click(h, egui::Role::ComboBox, i18n::t(label));
    let b = click(h, egui::Role::ListBoxOption, i18n::t(value));
    [a, b]
}

fn row_label(comment: &Comment) -> String {
    format!("{} · {}: {}", comment.file, i18n::t(if comment.resolved { "Resolved" } else { "Unresolved" }), comment.text)
}

fn versioned_label(h: &ReviewHarness) -> String {
    let view = h.state().load_versioned_review().unwrap();
    let rows = view.state().rows();
    assert_eq!(rows.len(), 1);
    format!(
        "{} · {}: {} · {}",
        rows[0].projection.file,
        i18n::t(if rows[0].projection.resolved { "Resolved" } else { "Unresolved" }),
        rows[0].projection.text,
        rows[0].local_id
    )
}

fn open_review(h: &mut ReviewHarness) -> &'static str {
    let action = click(h, egui::Role::Tab, i18n::t("Review comments"));
    assert!(h.state().show_left && h.state().side_tab == SideTab::Review);
    action
}

fn select_exact(h: &mut ReviewHarness, f: &ReviewFixture, state: ReviewState) -> &'static str {
    let label = if state.versioned() { versioned_label(h) } else { row_label(&f.notes[0]) };
    let route = click(h, egui::Role::ListItem, &label);
    assert_eq!(unique(h, egui::Role::ListItem, &label).selected, Some(true));
    route
}

fn prepare_versioned(h: &mut ReviewHarness, f: &ReviewFixture) {
    // Same existing checked Manage→Upgrade→Re-anchor route as
    // review_versioned_accesskit_upgrade_cancel_exact_backup_...; the
    // setup-only cursor target and actual Shift+Right select the quote in
    // this disposable fixture; the checked modal is still the authority.
    let target = &f.notes[0];
    let path = h.state().session.active_document().unwrap().path.clone();
    h.state_mut().editor_cursor = Some((path.clone(), target.start));
    frames(h);
    assert_eq!(h.state().cursor_char, target.start);
    let shift = egui::Modifiers::SHIFT;
    event(h, egui::Event::ModifiersChanged(shift));
    for _ in target.start..target.end {
        for pressed in [true, false] {
            event(h, egui::Event::Key { key: egui::Key::ArrowRight, pressed, physical_key: None, repeat: false, modifiers: shift });
        }
    }
    event(h, egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    assert_eq!(h.state().selection, Some((path.clone(), target.start, target.end)), "fixture selects the real quote in LineEditor");
    click(h, egui::Role::Button, i18n::t("Manage comments…"));
    let old = f.raw();
    click(h, egui::Role::Button, i18n::t("Upgrade local feedback…"));
    assert_eq!(f.raw(), old);
    click(h, egui::Role::Button, i18n::t("Upgrade"));
    assert_eq!(f.assert_backup(), old);
    let view = h.state().load_versioned_review().unwrap();
    let row = &view.state().rows()[0];
    let row_name = format!("{} · {} · {}", row.projection.file, row.projection.text, row.local_id);
    assert!(row.local_source.is_none());
    click(h, egui::Role::ListItem, &row_name);
    // The existing modal owns the selection it captured on opening.
    click(h, egui::Role::Button, i18n::t("Re-anchor to selection"));
    click(h, egui::Role::Button, i18n::t("Confirm"));
    let view = h.state().load_versioned_review().unwrap();
    assert!(view.state().rows()[0].local_source.is_some());
    assert!(view.checked_anchor(&h.state().session, &view.state().rows()[0]).is_ok());
    // The generic dialog host's close control may use its own locale.
    // Record the actual label, never silently assume Typeset's translation.
    let localized = i18n::t("Close");
    let label = if by_label(h, egui::Role::Button, localized).len() == 1 {
        localized
    } else {
        assert_eq!(by_label(h, egui::Role::Button, "Close").len(), 1, "missing actual versioned dialog close control");
        "Close"
    };
    let route = click(h, egui::Role::Button, label);
    eprintln!("review versioned fixture close {} {}", i18n::language(), json!({"label":label,"expected_localized":localized,"route":route}));
    assert!(h.state().dialogs.open_dialogs().is_empty() && !h.state().review_runtime.has_slot());
    assert!(h.state().show_left && h.state().side_tab == SideTab::Review);
    h.state_mut().toast = None;
    h.state_mut().editor_cursor = Some((path, target.start));
    frames(h);
}

fn harness_for(case: Case, state: ReviewState, raster: bool) -> (ReviewFixture, ReviewHarness) {
    assert!(i18n::set_language(case.language));
    let (f, app) = ReviewFixture::make(state);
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
    let mut frame = eframe::Frame::_new_kittest();
    let mut h = builder.build_ui_state(
        move |ui, app: &mut PhoTypesetApp| {
            let mark = ui.ctx().pass_mark();
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
            let ids = ui.ctx().pass_records_since(&mark).widgets().iter().map(|w| w.id).collect::<Vec<_>>();
            ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique("vux4-review-pass-ids"), ids));
        },
        app,
    );
    let viewport = h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
    viewport.native_pixels_per_point = Some(case.scale());
    viewport.maximized = Some(false);
    viewport.minimized = Some(false);
    viewport.fullscreen = Some(false);
    viewport.focused = Some(true);
    viewport.monitor_size = Some(vec2(2560.0, 1440.0));
    settled(&mut h, case);
    open_review(&mut h);
    if state.versioned() {
        prepare_versioned(&mut h, &f);
    }
    if state == ReviewState::LegacyUnsafe {
        click(&mut h, egui::Role::ListItem, &row_label(&f.notes[1]));
        assert!(!unique(&h, egui::Role::Button, i18n::t("Go to comment")).enabled);
    } else if state != ReviewState::Empty {
        select_exact(&mut h, &f, state);
    }
    if state.pending() {
        click(&mut h, egui::Role::Button, i18n::t("Accept suggestion"));
        assert_pending(&h, &f, true);
        h.state_mut().toast = None;
    }
    event(&mut h, egui::Event::PointerGone);
    f.assert_disk(h.state());
    assert!(h.state().dialogs.open_dialogs().is_empty());
    (f, h)
}

fn bounds(rect: egui::Rect) -> Value {
    json!([rect.left(), rect.top(), rect.right(), rect.bottom()])
}

/// Record actual painted text in the control rectangle (including a
/// truncating galley's text and elided flag), not just the accessible name.
fn paint(h: &ReviewHarness, control: egui::Rect) -> Vec<Value> {
    fn visit(shape: &egui::Shape, clip: egui::Rect, control: egui::Rect, result: &mut Vec<Value>) {
        match shape {
            egui::Shape::Text(text) => {
                let ink = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                if ink.is_positive() && ink.is_finite() && control.contains(ink.center()) {
                    result.push(json!({
                        "text": text.galley.text(), "elided": text.galley.elided,
                        "bounds": bounds(ink), "clip": bounds(clip),
                        "ink_visible": clip.expand(0.5).contains_rect(ink) && control.expand(0.5).contains_rect(ink)
                    }));
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, clip, control, result);
                }
            }
            _ => {}
        }
    }
    let mut result = Vec::new();
    for shape in &h.output().shapes {
        visit(&shape.shape, shape.clip_rect, control, &mut result);
    }
    result
}

fn information(h: &ReviewHarness, p: Probe, label: &str, record_paint: bool) -> Value {
    let rect = p.widget.map_or(p.at, |(rect, _)| rect);
    let paints = if record_paint { paint(h, rect) } else { Vec::new() };
    let fully_visible = p.widget.is_some_and(|(widget, hit)| {
        widget.is_positive() && h.ctx.content_rect().expand(0.5).contains_rect(widget) && hit.expand(0.5).contains_rect(widget)
    });
    json!({
        "label":label,"at":bounds(p.at),"enabled":p.enabled,"selected":p.selected,"focused":p.focused,
        "widget":p.widget.map(|(widget,_)|bounds(widget)),
        "hit":p.widget.map(|(_,hit)|bounds(hit)),
        "geometry_status": if p.widget.is_none() { "unknown" } else if fully_visible { "registered-visible" } else { "registered-clipped" },
        "widget_enabled":p.widget_id.map(|_|p.widget_enabled),
        "widget_interactive":p.widget_id.map(|_|p.widget_interactive),
        "fully_visible":fully_visible,"center_reachable":pointer_center(h,p).is_some(),
        "paint":paints,"full_label_painted":record_paint.then(||paints.iter().any(|x|x["text"]==label && x["elided"]==false && x["ink_visible"]==true))
    })
}

fn observe(h: &ReviewHarness, f: &ReviewFixture, state: ReviewState) -> Value {
    let mut widgets = BTreeMap::new();
    let mut add = |key: &str, role, label: &str, text: bool| {
        let p = unique(h, role, label);
        widgets.insert(key.to_owned(), information(h, p, label, text));
        p
    };
    add("rail", egui::Role::Tab, i18n::t("Review comments"), false);
    add("hide", egui::Role::Button, i18n::t("Hide panel"), false);
    let manage = add("manage", egui::Role::Button, i18n::t("Manage comments…"), true);
    let refresh = add("refresh", egui::Role::Button, i18n::t("Refresh"), false);
    add("scope", egui::Role::ComboBox, i18n::t("Review scope"), false);
    add("status", egui::Role::ComboBox, i18n::t("Review status"), false);
    let gap = refresh.at.left() - manage.at.right();
    if state == ReviewState::Empty {
        assert!(h.query_by_role_and_label(egui::Role::Button, i18n::t("Go to comment")).is_none());
        assert!(h.query_by_label(i18n::t("No comments match this view.")).is_some());
        return json!({"widgets":widgets,"manage_refresh_gap":gap,"visible_rows":0});
    }
    let selected = if state.versioned() { versioned_label(h) } else { row_label(&f.notes[if state == ReviewState::LegacyUnsafe { 1 } else { 0 }]) };
    let row = add("selected_row", egui::Role::ListItem, &selected, true);
    assert_eq!(row.selected, Some(true));
    let jump = add("jump", egui::Role::Button, i18n::t("Go to comment"), true);
    assert_eq!(jump.enabled, !state.pending() && state != ReviewState::LegacyUnsafe);
    if state.pending() {
        assert!(add("undo", egui::Role::Button, i18n::t("Undo acceptance"), true).enabled);
        add("reopen", egui::Role::Button, i18n::t("Reopen proposal"), true);
        add("mark", egui::Role::Button, i18n::t("Mark accepted"), true);
        assert!(h.query_by_role_and_label(egui::Role::Button, i18n::t("Accept suggestion")).is_none());
    } else {
        assert_eq!(add("accept", egui::Role::Button, i18n::t("Accept suggestion"), true).enabled, state != ReviewState::LegacyUnsafe);
        assert!(add("reject", egui::Role::Button, i18n::t("Reject suggestion"), true).enabled);
    }
    let status = if state.pending() {
        "Review pending: save explicitly or reconcile the proposal."
    } else if state == ReviewState::LegacyUnsafe {
        "Comment source unavailable or unsafe"
    } else {
        "Anchor matches"
    };
    assert!(h.query_by_label(i18n::t(status)).is_some(), "expected detail {status}");
    let mut rows = Vec::new();
    if state.versioned() {
        rows.push(information(h, row, &selected, true));
    } else {
        let duplicate = row_label(&f.notes[2]);
        for (idx, note) in f.notes.iter().enumerate() {
            let label = row_label(note);
            let found = by_label(h, egui::Role::ListItem, &label);
            if label == duplicate {
                assert_eq!(found.len(), 2);
                assert_ne!(found[0].identity, found[1].identity);
                rows.push(information(h, found[idx - 2], &label, true));
            } else {
                assert_eq!(found.len(), 1);
                rows.push(information(h, found[0], &label, true));
            }
        }
    }
    let detail = ["Quoted text", "Diff", "Replies"]
        .into_iter()
        .map(|key| {
            let label = i18n::t(key);
            let value = h.query_by_label(label).map(|node| {
                let at = node.rect();
                json!({"label":label,"at":bounds(at),"view_visible":h.ctx.content_rect().contains_rect(at),"paint":paint(h,at)})
            });
            (key, value)
        })
        .collect::<BTreeMap<_, _>>();
    json!({"widgets":widgets,"manage_refresh_gap":gap,"rows":rows,"detail":detail})
}

fn assert_pending(h: &ReviewHarness, f: &ReviewFixture, versioned: bool) {
    let doc = h.state().session.active_document().unwrap();
    let (path, source) = if versioned { ("main.tex", MAIN) } else { ("method.tex", METHOD) };
    assert_eq!(doc.relative, path);
    assert_eq!(doc.text, source.replacen("đề", REPLACEMENT, 1));
    assert!(doc.dirty);
    if versioned {
        let view = h.state().load_versioned_review().unwrap();
        assert_eq!(view.state().rows()[0].decision, Some(LocalDecision::Pending));
    } else {
        let comments = comments_store::load(&f.store).unwrap();
        assert_eq!(comments.iter().find(|c| c.text == EXACT_NOTE).unwrap().decision, Some(Decision::Pending));
    }
    f.assert_disk(h.state());
}

fn disabled(h: &mut ReviewHarness, label: &'static str) {
    let p = unique(h, egui::Role::Button, i18n::t(label));
    assert!(!p.enabled);
    access(h, p, Action::Click);
}

fn jump_key(h: &mut ReviewHarness) {
    let label = i18n::t("Go to comment");
    let p = unique(h, egui::Role::Button, label);
    access(h, p, Action::Focus);
    assert!(unique(h, egui::Role::Button, label).focused);
    let before = Buffers::capture(h.state());
    let active = h.state().session.active_document().unwrap().relative.clone();
    let caret = h.state().cursor_char;
    let alt = egui::Modifiers::ALT;
    h.input_mut().events.extend([
        egui::Event::ModifiersChanged(alt),
        egui::Event::Key { key: egui::Key::Space, pressed: true, physical_key: Some(egui::Key::Space), repeat: false, modifiers: alt },
        egui::Event::Text("\u{a0}".into()),
    ]);
    frames(h);
    h.input_mut().events.extend([
        egui::Event::Key { key: egui::Key::Space, pressed: false, physical_key: Some(egui::Key::Space), repeat: false, modifiers: alt },
        egui::Event::ModifiersChanged(egui::Modifiers::NONE),
    ]);
    frames(h);
    // The production button intentionally ignores modified Space on this
    // host (see the existing review_sidebar_opens... regression). Its text
    // companion must not edit or navigate. Plain focused Enter is the jump.
    before.unchanged(h.state());
    assert_eq!(h.state().session.active_document().unwrap().relative, active);
    assert_eq!(h.state().cursor_char, caret);
    let p = unique(h, egui::Role::Button, label);
    access(h, p, Action::Focus);
    assert!(unique(h, egui::Role::Button, label).focused);
    for pressed in [true, false] {
        event(h, egui::Event::Key { key: egui::Key::Enter, pressed, physical_key: None, repeat: false, modifiers: egui::Modifiers::NONE });
    }
}

fn detail_scroll(h: &mut ReviewHarness) -> Value {
    fn visible(h: &ReviewHarness, key: &'static str) -> bool {
        let label = i18n::t(key);
        h.query_by_label(label).is_some_and(|node| paint(h, node.rect()).iter().any(|p| p["text"] == label && p["ink_visible"] == true))
    }
    let before = visible(h, "Replies");
    if before {
        return json!({"before":true,"attempted":false,"after":true});
    }
    let accept = unique(h, egui::Role::Button, i18n::t("Accept suggestion"));
    let Some(pos) = pointer_center(h, accept) else {
        return json!({"before":false,"attempted":false,"after":false});
    };
    // The Accept row is inside the review-detail ScrollArea. Wheel only
    // there, never the source editor or outer operating system window.
    event(h, egui::Event::PointerMoved(pos));
    let wheel = |h: &mut ReviewHarness, delta| {
        event(
            h,
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, delta),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        )
    };
    for _ in 0..3 {
        wheel(h, -160.0);
        if visible(h, "Replies") {
            break;
        }
    }
    let after = visible(h, "Replies");
    for _ in 0..3 {
        wheel(h, 160.0);
    }
    let restored = pointer_center(h, unique(h, egui::Role::Button, i18n::t("Accept suggestion"))).is_some();
    json!({"before":false,"attempted":true,"after":after,"accept_restored":restored})
}

fn legacy_flow(case: Case) -> Value {
    let (f, mut h) = harness_for(case, ReviewState::LegacyExact, false);
    let mut routes = BTreeMap::new();
    let before = Buffers::capture(h.state());
    let raw = f.raw();
    routes.insert("detail_scroll", detail_scroll(&mut h));
    before.unchanged(h.state());
    assert_eq!(f.raw(), raw);
    routes.insert("this_file", json!(choose(&mut h, "Review scope", "This file")));
    assert!(by_label(&h, egui::Role::ListItem, &row_label(&f.notes[0])).is_empty());
    assert_eq!(by_label(&h, egui::Role::ListItem, &row_label(&f.notes[4])).len(), 1);
    routes.insert("unresolved", json!(choose(&mut h, "Review status", "Unresolved")));
    assert!(by_label(&h, egui::Role::ListItem, &row_label(&f.notes[4])).is_empty());
    let dup = by_label(&h, egui::Role::ListItem, &row_label(&f.notes[2]));
    assert_eq!(dup.len(), 2);
    assert_ne!(dup[0].identity, dup[1].identity);
    routes.insert("duplicate", json!(activate(&mut h, dup[0])));
    assert!(h.query_by_label(i18n::t("Ambiguous comment or quote")).is_some());
    disabled(&mut h, "Go to comment");
    assert!(h.query_by_role_and_label(egui::Role::Button, i18n::t("Accept suggestion")).is_none());
    routes.insert("resolved", json!(choose(&mut h, "Review status", "Resolved")));
    assert_eq!(by_label(&h, egui::Role::ListItem, &row_label(&f.notes[4])).len(), 1);
    assert!(by_label(&h, egui::Role::ListItem, &row_label(&f.notes[2])).is_empty());
    routes.insert("whole_project", json!(choose(&mut h, "Review scope", "Whole project")));
    routes.insert("all", json!(choose(&mut h, "Review status", "All")));
    routes.insert("unsafe", json!(click(&mut h, egui::Role::ListItem, &row_label(&f.notes[1]))));
    disabled(&mut h, "Go to comment");
    disabled(&mut h, "Accept suggestion");
    before.unchanged(h.state());
    assert_eq!(f.raw(), raw);
    f.assert_disk(h.state());

    routes.insert("select_exact", json!(select_exact(&mut h, &f, ReviewState::LegacyExact)));
    let mut reversed = f.notes.clone();
    reversed.reverse();
    comments_store::save(&f.store, &reversed).unwrap();
    routes.insert("refresh", json!(click(&mut h, egui::Role::Button, i18n::t("Refresh"))));
    assert_eq!(unique(&h, egui::Role::ListItem, &row_label(&f.notes[0])).selected, Some(true));
    before.unchanged(h.state());
    comments_store::save(&f.store, &f.notes).unwrap();
    click(&mut h, egui::Role::Button, i18n::t("Refresh"));
    assert_eq!(f.raw(), raw);

    jump_key(&mut h);
    let doc = h.state().session.active_document().unwrap();
    assert_eq!((doc.relative.as_str(), doc.text.as_str(), doc.dirty, h.state().cursor_char), ("method.tex", METHOD, false, 2));
    assert_eq!(h.state().session.revision(), before.revision);
    assert_eq!(f.raw(), raw);
    routes.insert("jump", json!("accesskit-focus + Option-Space/text inert + focused Enter"));
    routes.insert("accept", json!(click(&mut h, egui::Role::Button, i18n::t("Accept suggestion"))));
    assert_pending(&h, &f, false);
    routes.insert("undo", json!(click(&mut h, egui::Role::Button, i18n::t("Undo acceptance"))));
    let doc = h.state().session.active_document().unwrap();
    assert_eq!((doc.relative.as_str(), doc.text.as_str(), doc.dirty), ("method.tex", METHOD, false));
    assert_eq!(comments_store::load(&f.store).unwrap(), f.notes);
    let before_reject = Buffers::capture(h.state());
    routes.insert("reject", json!(click(&mut h, egui::Role::Button, i18n::t("Reject suggestion"))));
    before_reject.unchanged(h.state());
    let mut expected = f.notes.clone();
    expected[0].decision = Some(Decision::Rejected);
    expected[0].resolved = true;
    assert_eq!(comments_store::load(&f.store).unwrap(), expected);
    f.assert_disk(h.state());
    assert!(routes.values().any(|route| route == "pointer"), "legacy flow had no verified physical click");
    json!(routes)
}

fn versioned_flow(case: Case) -> Value {
    let (f, mut h) = harness_for(case, ReviewState::VersionedExact, false);
    let mut routes = BTreeMap::new();
    let before = Buffers::capture(h.state());
    let view = h.state().load_versioned_review().unwrap();
    let rows = view.state().rows().to_vec();
    let raw = f.raw();
    routes.insert("this_file", json!(choose(&mut h, "Review scope", "This file")));
    routes.insert("unresolved", json!(choose(&mut h, "Review status", "Unresolved")));
    assert_eq!(unique(&h, egui::Role::ListItem, &versioned_label(&h)).selected, Some(true));
    routes.insert("resolved", json!(choose(&mut h, "Review status", "Resolved")));
    assert!(h.query_by_label(i18n::t("No comments match this view.")).is_some());
    routes.insert("all", json!(choose(&mut h, "Review status", "All")));
    routes.insert("whole_project", json!(choose(&mut h, "Review scope", "Whole project")));
    routes.insert("select_exact", json!(select_exact(&mut h, &f, ReviewState::VersionedExact)));
    before.unchanged(h.state());
    assert_eq!(f.raw(), raw);
    routes.insert("jump", json!(click(&mut h, egui::Role::Button, i18n::t("Go to comment"))));
    let doc = h.state().session.active_document().unwrap();
    assert_eq!((doc.relative.as_str(), doc.text.as_str(), doc.dirty), ("main.tex", MAIN, false));
    assert_eq!(h.state().cursor_char, f.notes[0].start);
    assert_eq!(h.state().session.revision(), before.revision);
    routes.insert("accept", json!(click(&mut h, egui::Role::Button, i18n::t("Accept suggestion"))));
    assert_pending(&h, &f, true);
    routes.insert("undo", json!(click(&mut h, egui::Role::Button, i18n::t("Undo acceptance"))));
    assert_eq!(h.state().load_versioned_review().unwrap().state().rows(), rows);
    let doc = h.state().session.active_document().unwrap();
    assert_eq!((doc.text.as_str(), doc.dirty), (MAIN, false));
    let before_reject = Buffers::capture(h.state());
    routes.insert("reject", json!(click(&mut h, egui::Role::Button, i18n::t("Reject suggestion"))));
    before_reject.unchanged(h.state());
    let view = h.state().load_versioned_review().unwrap();
    let row = &view.state().rows()[0];
    let mut expected = rows[0].clone();
    expected.decision = Some(LocalDecision::Rejected);
    expected.projection.resolved = true;
    assert_eq!(row, &expected, "Reject changed unrelated versioned metadata");
    f.assert_disk(h.state());
    assert!(routes.values().any(|route| route == "pointer"), "versioned flow had no verified physical click");
    json!(routes)
}

#[test]
fn vux4_review_r0_geometry_and_routes() {
    let mut matrix = cases(&COMPACT, &[100, 125, 150]);
    matrix.extend(cases(&[(1920, 1080)], &[100]));
    assert_eq!(matrix.len(), 28);
    let mut routes = 0;
    for case in matrix {
        let (f, h) = harness_for(case, ReviewState::LegacyExact, false);
        let before = Buffers::capture(h.state());
        let raw = f.raw();
        let geometry = observe(&h, &f, ReviewState::LegacyExact);
        before.unchanged(h.state());
        assert_eq!(f.raw(), raw);
        f.assert_disk(h.state());
        eprintln!("review geometry {} {geometry}", case.name());
        drop(h);
        drop(f);
        if case.percent == 100 && case.width != 1024 {
            let legacy = legacy_flow(case);
            let versioned = versioned_flow(case);
            eprintln!("review routes {} {}", case.name(), json!({"legacy":legacy,"versioned":versioned}));
            routes += 1;
        }
    }
    assert_eq!(routes, 8);
    assert!(i18n::set_language("en"));
}

fn private_review_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX4_REVIEW_PICTURES").expect("fresh ignored target/vux4-review-* directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let meta = fs::symlink_metadata(&out).unwrap();
    assert!(meta.is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(meta.permissions().mode() & 0o077, 0);
    }
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux4-review-") && fs::read_dir(&out).unwrap().next().is_none());
    out
}

#[test]
#[ignore = "writes real Review R0 synthetic capture evidence to a fresh private target directory"]
fn vux4_review_r0_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some() && std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_review_output();
    let mut matrix = Vec::new();
    for state in ReviewState::RASTER {
        matrix.extend(cases(&[(900, 600)], &[100]).into_iter().map(|case| (state, case)));
    }
    matrix.extend(cases(&[(1920, 1080)], &[100]).into_iter().map(|case| (ReviewState::LegacyExact, case)));
    matrix.extend(cases(&[(900, 600)], &[125, 150]).into_iter().map(|case| (ReviewState::LegacyExact, case)));
    assert_eq!(matrix.len(), 32);
    let _gpu = crate::snapshots::gpu_lock();
    let common = out.join("fixture-common");
    fs::create_dir(&common).unwrap();
    for (index, (state, case)) in matrix.into_iter().enumerate() {
        let (f, mut h) = harness_for(case, state, true);
        let before = Buffers::capture(h.state());
        let raw = f.raw();
        if index == 0 {
            for (name, bytes) in &f.inner.before {
                let target = common.join(name);
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::OpenOptions::new().create_new(true).write(true).open(target).unwrap().write_all(bytes).unwrap();
            }
            fs::OpenOptions::new().create_new(true).write(true).open(common.join("outside.tex")).unwrap().write_all(OUTSIDE.as_bytes()).unwrap();
        } else {
            for (name, bytes) in &f.inner.before {
                assert_eq!(&fs::read(common.join(name)).unwrap(), bytes);
            }
        }
        let geometry = observe(&h, &f, state);
        let image = crate::snapshots::render(&mut h).expect("Review R0 requires actual renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        before.unchanged(h.state());
        assert_eq!(f.raw(), raw);
        f.assert_disk(h.state());
        let name = format!("review-{}-{}", state.name(), case.name());
        let mut file = fs::OpenOptions::new().create_new(true).write(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        let store_name = format!("{name}.feedback.json.raw");
        fs::OpenOptions::new().create_new(true).write(true).open(out.join(&store_name)).unwrap().write_all(&raw).unwrap();
        let backup_name = if state.versioned() {
            let name = format!("{name}.legacy-backup.json.raw");
            fs::OpenOptions::new().create_new(true).write(true).open(out.join(&name)).unwrap().write_all(&f.assert_backup()).unwrap();
            Some(name)
        } else {
            None
        };
        let mut data = case.metadata();
        data["feedback_fixture"] = json!(store_name);
        data["legacy_backup_fixture"] = json!(backup_name);
        data["case"] = json!(name);
        data["state"] = json!(state.name());
        data["geometry"] = geometry;
        write_json(&out.join(format!("{name}.json")), &data);
        eprintln!("review capture {name} {}x{}", image.width(), image.height());
    }
    assert!(i18n::set_language("en"));
}
