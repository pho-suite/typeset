//! VUX-0b editor-state evidence for VUX-2a. Shares the VUX-0a real
//! synthetic fixture, production-default editor and offscreen harness.
//! No real project, compiler, saved source edit, network or native window.

use super::*;

const DRAFT: &str = "draft-note.tex";
const LONG: &str = "results-experimental-analysis.tex";
const DRAFT_TEXT: &str = "Synthetic draft note.\n";
const DRAFT_INSERT: &str = "% unsaved synthetic draft\n";
const LONG_TEXT: &str = "\\section{Synthetic results}\nOnly local evidence.\n";
const VISUAL_SOURCE: &str = r"\documentclass{article}
\begin{document}
\section{Layout sample}
This is ordinary \textbf{semantic prose} with a short list.

\begin{itemize}
\item First item
\item Second item
\end{itemize}

\begin{tabular}{ll}
Item & Count \\
Paper & 3 \\
\end{tabular}

\begin{twocolentry}{2025}
Opaque source stays intact.
\end{twocolentry}
\end{document}
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    ExpandedTabs,
    CollapsedFiles,
    VisualOnly,
    PdfOnly,
    FocusCode,
}

impl State {
    const ALL: [Self; 5] = [Self::ExpandedTabs, Self::CollapsedFiles, Self::VisualOnly, Self::PdfOnly, Self::FocusCode];

    fn name(self) -> &'static str {
        match self {
            Self::ExpandedTabs => "tabs-expanded-code-split",
            Self::CollapsedFiles => "files-collapsed-code-split",
            Self::VisualOnly => "visual-editor-only",
            Self::PdfOnly => "pdf-only",
            Self::FocusCode => "focus-code",
        }
    }

    fn pdf_visible(self) -> bool {
        matches!(self, Self::ExpandedTabs | Self::CollapsedFiles | Self::PdfOnly)
    }

    fn editor_visible(self) -> bool {
        self != Self::PdfOnly
    }

    fn rail_visible(self) -> bool {
        self != Self::FocusCode
    }

    fn files_visible(self) -> bool {
        self.rail_visible() && self != Self::CollapsedFiles
    }
}

fn name(state: State, case: Case) -> String {
    format!("{}-{}", state.name(), case.name())
}

fn metadata(state: State, case: Case) -> Value {
    let mut result = case.metadata();
    result["case"] = json!(name(state, case));
    result["state"] = json!(state.name());
    result
}

fn fixture(state: State) -> Fixture {
    let mut fixture = Fixture::new();
    if state == State::ExpandedTabs {
        for (name, text) in [(DRAFT, DRAFT_TEXT), (LONG, LONG_TEXT)] {
            let bytes = text.as_bytes().to_vec();
            fs::write(fixture.project.join(name), &bytes).unwrap();
            fixture.before.push((name.into(), bytes));
        }
    }
    if state == State::VisualOnly {
        let bytes = VISUAL_SOURCE.as_bytes().to_vec();
        fs::write(fixture.project.join("main.tex"), &bytes).unwrap();
        assert_eq!(fixture.before[0].0, "main.tex");
        fixture.before[0].1 = bytes;
    }
    fixture
}

#[derive(Debug, PartialEq, Eq)]
struct DocumentSample {
    relative: String,
    text: String,
    dirty: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct BufferSample {
    revision: u64,
    docs: Vec<DocumentSample>,
}

impl BufferSample {
    fn new(app: &PhoTypesetApp) -> Self {
        Self {
            revision: app.session.revision(),
            docs: app
                .session
                .documents()
                .iter()
                .map(|doc| DocumentSample { relative: doc.relative.clone(), text: doc.text.clone(), dirty: doc.dirty })
                .collect(),
        }
    }

    fn assert_same(&self, app: &PhoTypesetApp) {
        assert_eq!(*self, Self::new(app), "navigation changed the synthetic buffer set, text, dirty flags or revision");
    }
}

fn frames(harness: &mut Harness<'_, PhoTypesetApp>) {
    for _ in 0..6 {
        step(harness);
    }
}

/// Use real AccessKit Click, not a state-field assignment or a direct handler call.
fn click(harness: &mut Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str) {
    let node = harness.query_by_role_and_label(role, label).unwrap_or_else(|| panic!("missing {role:?} {label:?}"));
    assert!(!node.accesskit_node().is_disabled(), "disabled {label:?}");
    node.click_accesskit();
    frames(harness);
}

fn key(harness: &mut Harness<'_, PhoTypesetApp>, key: egui::Key) {
    for pressed in [true, false] {
        harness.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
    }
    frames(harness);
}

fn layout(harness: &mut Harness<'_, PhoTypesetApp>, target: PaneLayout) {
    click(harness, egui::Role::Button, i18n::t("Layout"));
    click(harness, egui::Role::MenuItemRadio, i18n::t(target.label()));
    assert_eq!(harness.state().pane_layout, target);
    assert!(!harness.state().focus_mode);
}

fn focus(harness: &mut Harness<'_, PhoTypesetApp>) {
    click(harness, egui::Role::Button, i18n::t("Layout"));
    click(harness, egui::Role::MenuItem, i18n::t("Focus mode"));
    assert!(harness.state().focus_mode);
}

fn bound(harness: &Harness<'_, PhoTypesetApp>, case: Case, role: egui::Role, label: &str) -> egui::Rect {
    let node = harness.query_by_role_and_label(role, label).unwrap_or_else(|| panic!("{}: missing {role:?} {label:?}", case.name()));
    assert!(!node.accesskit_node().is_disabled(), "{}: {label:?} disabled", case.name());
    let rect = node.rect();
    assert!(
        rect.is_finite()
            && rect.width() > 0.0
            && rect.height() > 0.0
            && rect.left() >= -0.5
            && rect.top() >= -0.5
            && rect.right() <= case.width as f32 + 0.5
            && rect.bottom() <= case.height as f32 + 0.5,
        "{}: {label:?} outside logical viewport {rect:?}",
        case.name()
    );
    rect
}

fn absent(harness: &Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str) {
    assert!(harness.query_by_role_and_label(role, label).is_none(), "{role:?} {label:?} unexpectedly present");
}

fn disclosure_roundtrip(harness: &mut Harness<'_, PhoTypesetApp>) {
    let before = BufferSample::new(harness.state());
    // File tree folder and outline are distinct disclosure controls.
    click(harness, egui::Role::TreeItem, "sections");
    absent(harness, egui::Role::TreeItem, "method.tex");
    click(harness, egui::Role::TreeItem, "sections");
    assert!(harness.query_by_role_and_label(egui::Role::TreeItem, "method.tex").is_some());
    click(harness, egui::Role::TreeItem, i18n::t("File outline"));
    absent(harness, egui::Role::ListItem, "Welcome");
    click(harness, egui::Role::TreeItem, i18n::t("File outline"));
    assert!(harness.query_by_role_and_label(egui::Role::ListItem, "Welcome").is_some());
    before.assert_same(harness.state());
}

fn tab_limits(harness: &Harness<'_, PhoTypesetApp>, case: Case) -> (f32, f32) {
    // The visible tab strip is in between the sidebar and PDF toolbar. Use
    // actual neighboring controls, not a guessed split from the window width.
    let sidebar = bound(harness, case, egui::Role::TreeItem, i18n::t("File outline"));
    let pdf = bound(harness, case, egui::Role::Button, i18n::t("Recompile"));
    (sidebar.right(), pdf.left())
}

fn tab_inside(harness: &Harness<'_, PhoTypesetApp>, case: Case, label: &str) -> bool {
    let (left, right) = tab_limits(harness, case);
    harness.query_by_role_and_label(egui::Role::Tab, label).is_some_and(|node| {
        let rect = node.rect();
        rect.width() > 0.0 && rect.height() > 0.0 && rect.left() >= left - 0.5 && rect.right() <= right + 0.5
    })
}

/// A long tab need not all fit beside its siblings. Exercise an actual
/// horizontal scroll to reach it if needed, then require its full hit bounds.
fn reveal_tab(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, label: &str) {
    if tab_inside(harness, case, label) {
        return;
    }
    if let Some(node) = harness.query_by_role_and_label(egui::Role::Tab, label) {
        node.scroll_to_me();
    }
    frames(harness);
    if tab_inside(harness, case, label) {
        return;
    }
    let anchor = if harness.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).is_some() {
        "More editor toolbar items"
    } else {
        "Table"
    };
    let more = bound(harness, case, egui::Role::Button, i18n::t(anchor));
    let (left, right) = tab_limits(harness, case);
    // The tab row is immediately above the formatting row. Pointer wheel
    // acts only inside that horizontal tab scroll area, not the source.
    let point = pos2((left + right) * 0.5, more.center().y - theme::size::TAB_BAR);
    harness.event(egui::Event::PointerMoved(point));
    for _ in 0..6 {
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(-160.0, 0.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        frames(harness);
        if tab_inside(harness, case, label) {
            return;
        }
    }
    panic!("{}: requested tab {label:?} not fully reachable by horizontal scrolling", case.name());
}

fn prepare_tabs(harness: &mut Harness<'_, PhoTypesetApp>, case: Case) -> BufferSample {
    disclosure_roundtrip(harness);
    click(harness, egui::Role::TreeItem, DRAFT);
    assert_eq!(harness.state().session.active_document().unwrap().relative, DRAFT);
    // Deterministic unsaved fixture setup through the existing engine API.
    // The actual tab close, modal and cancellation beneath are UI actions.
    harness.state_mut().session.execute("file.insert", &json!({"text": DRAFT_INSERT, "offset":0})).unwrap();
    frames(harness);
    let draft = harness.state().session.active_document().unwrap();
    assert!(draft.dirty);
    assert_eq!(draft.text, format!("{DRAFT_INSERT}{DRAFT_TEXT}"));
    let before = BufferSample::new(harness.state());
    let dirty_label = format!("{DRAFT} *");
    reveal_tab(harness, case, &dirty_label);
    let close_label = i18n::tf("Close {file}", &[("file", DRAFT)]);
    bound(harness, case, egui::Role::Button, &close_label);
    click(harness, egui::Role::Button, &close_label);
    let app = harness.state();
    assert!(matches!(
        app.pending.as_ref().map(|pending| &pending.confirmation),
        Some(Confirmation::Release(Release::CloseTab(index))) if app.session.document(*index).is_some_and(|doc| doc.relative == DRAFT && doc.dirty)
    ));
    assert!(harness.query_by_role_and_label(egui::Role::Dialog, i18n::t("Unsaved changes")).is_some());
    click(harness, egui::Role::Button, i18n::t("Cancel"));
    assert!(harness.state().pending.is_none());
    before.assert_same(harness.state());

    click(harness, egui::Role::TreeItem, LONG);
    assert_eq!(harness.state().session.active_document().unwrap().relative, LONG);
    assert_eq!(harness.state().session.documents().len(), 3);
    let after = BufferSample::new(harness.state());
    assert!(after.docs.iter().any(|doc| doc.relative == DRAFT && doc.dirty && doc.text == format!("{DRAFT_INSERT}{DRAFT_TEXT}")));
    reveal_tab(harness, case, LONG);
    click(harness, egui::Role::Tab, LONG);
    assert_eq!(harness.state().session.active_document().unwrap().relative, LONG);
    // Remove synthetic pointer hover before screenshot; no state mutation.
    harness.event(egui::Event::PointerGone);
    frames(harness);
    after.assert_same(harness.state());
    after
}

fn prepare(harness: &mut Harness<'_, PhoTypesetApp>, state: State, case: Case) -> BufferSample {
    settled(harness, case);
    if state == State::ExpandedTabs {
        let after = prepare_tabs(harness, case);
        settled(harness, case);
        after.assert_same(harness.state());
        return after;
    }
    let before = BufferSample::new(harness.state());
    match state {
        State::ExpandedTabs => unreachable!(),
        State::CollapsedFiles => {
            disclosure_roundtrip(harness);
            click(harness, egui::Role::Button, i18n::t("Hide panel"));
            assert!(!harness.state().show_left);
            // Reopen from the real rail and close again, not a fabricated state.
            click(harness, egui::Role::Tab, i18n::t("File tree"));
            assert!(harness.state().show_left);
            click(harness, egui::Role::Button, i18n::t("Hide panel"));
            assert!(!harness.state().show_left);
        }
        State::VisualOnly => {
            // Jump to the known heading using the actual outline row, then switch modes.
            click(harness, egui::Role::ListItem, "Layout sample");
            layout(harness, PaneLayout::EditorOnly);
            click(harness, egui::Role::RadioButton, i18n::t("Visual"));
            assert!(harness.state().editor_mode.is_visual());
            click(harness, egui::Role::RadioButton, i18n::t("Code"));
            assert!(!harness.state().editor_mode.is_visual());
            before.assert_same(harness.state());
            click(harness, egui::Role::RadioButton, i18n::t("Visual"));
            assert!(harness.state().editor_mode.is_visual());
        }
        State::PdfOnly => layout(harness, PaneLayout::PdfOnly),
        State::FocusCode => {
            let preferred = harness.state().workspace_panels;
            let pane = harness.state().pane_layout;
            let left = harness.state().show_left;
            focus(harness);
            key(harness, egui::Key::Escape);
            assert!(!harness.state().focus_mode);
            assert_eq!(harness.state().pane_layout, pane);
            assert_eq!(harness.state().show_left, left);
            assert_eq!(harness.state().workspace_panels, preferred);
            focus(harness);
        }
    }
    frames(harness);
    if state.pdf_visible() {
        settled(harness, case);
    }
    before.assert_same(harness.state());
    before
}

fn invariants(harness: &Harness<'_, PhoTypesetApp>, fixture: &Fixture, state: State, case: Case, before: &BufferSample) {
    let app = harness.state();
    before.assert_same(app);
    assert!(app.line_editor.is_some());
    assert_eq!(app.editor_mode.is_visual(), state == State::VisualOnly);
    assert_eq!(app.focus_mode, state == State::FocusCode);
    assert_eq!(app.show_left, state != State::CollapsedFiles);
    assert_eq!(
        app.pane_layout,
        match state {
            State::VisualOnly => PaneLayout::EditorOnly,
            State::PdfOnly => PaneLayout::PdfOnly,
            _ => PaneLayout::Split,
        }
    );
    assert_eq!(app.screen, Screen::Editor);
    assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
    assert!(app.pending.is_none() && !app.quit_approved);
    assert!(app.pending_pdf_load.is_none() && app.current_pdf_key().is_some());
    assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
    assert_eq!(app.pdf.page_count(), 1);
    if state.pdf_visible() {
        assert!(app.pdf.reading_texture_ready_for_test());
        assert!(harness.query_by_label(i18n::t("This PDF was found on disk; compile to verify it matches the sources.")).is_some());
    }
    let viewport = harness.ctx.viewport_rect();
    assert_eq!(viewport.size(), vec2(case.width as f32, case.height as f32));
    assert_eq!(i18n::language(), case.language);
    assert!((harness.ctx.pixels_per_point() - case.scale()).abs() < 0.001);
    assert_eq!(harness.ctx.global_style().visuals.dark_mode, case.theme == egui::Theme::Dark);
    assert!(crate::window_chrome::active(&harness.ctx));
    for (name, bytes) in &fixture.before {
        assert_eq!(fs::read(fixture.project.join(name)).unwrap(), *bytes, "{name} changed");
    }
}

fn geometry(harness: &Harness<'_, PhoTypesetApp>, state: State, case: Case) -> Value {
    let mut map = serde_json::Map::new();
    let mut record = |key: &str, role: egui::Role, label: &str| {
        let rect = bound(harness, case, role, label);
        map.insert(key.into(), json!({"label":label,"bounds":[rect.left(),rect.top(),rect.right(),rect.bottom()]}));
        rect
    };
    let history = record("history", egui::Role::Button, i18n::t("History"));
    let layout = record("layout", egui::Role::Button, i18n::t("Layout"));
    let minimize = record("minimize", egui::Role::Button, i18n::t("Minimize window"));
    let maximize = record("maximize", egui::Role::Button, i18n::t("Maximize window"));
    let close = record("close", egui::Role::Button, i18n::t("Close window"));
    let aligned = |left: egui::Rect, right: egui::Rect| {
        assert!(
            left.right() <= right.left() + 0.5 && (left.center().y - right.center().y).abs() <= 2.0,
            "{}: {state:?} selected row controls overlap or misalign {left:?} {right:?}",
            case.name()
        );
    };
    for (left, right) in [(history, layout), (layout, minimize), (minimize, maximize), (maximize, close)] {
        aligned(left, right);
    }
    if state.rail_visible() {
        record("file_rail", egui::Role::Tab, i18n::t("File tree"));
    } else {
        absent(harness, egui::Role::Tab, i18n::t("File tree"));
    }
    if state.files_visible() {
        record("hide_files", egui::Role::Button, i18n::t("Hide panel"));
        record("outline", egui::Role::TreeItem, i18n::t("File outline"));
    } else {
        absent(harness, egui::Role::Button, i18n::t("Hide panel"));
        absent(harness, egui::Role::TreeItem, i18n::t("File outline"));
    }
    if state.editor_visible() {
        let code = record("code", egui::Role::RadioButton, i18n::t("Code"));
        let visual = record("visual", egui::Role::RadioButton, i18n::t("Visual"));
        let more = if harness.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).is_some() {
            record("more", egui::Role::Button, i18n::t("More editor toolbar items"))
        } else {
            record("direct_table", egui::Role::Button, i18n::t("Table"))
        };
        aligned(code, visual);
        assert_toolbar_mode_placement(more, code, visual, case);
        let active = if state == State::ExpandedTabs { LONG } else { "main.tex" };
        let tab = record("active_tab", egui::Role::Tab, active);
        let tab_close = record("active_tab_close", egui::Role::Button, &i18n::tf("Close {file}", &[("file", active)]));
        assert!(tab.contains_rect(tab_close), "close not in its own tab {tab:?} {tab_close:?}");
        if state == State::ExpandedTabs {
            assert!(tab_inside(harness, case, LONG));
            // At wide width, all three real tabs fit. At compact width the
            // dirty close was checked in its revealed state, not fake fit.
            if case.width == 1920 {
                let main = record("main_tab", egui::Role::Tab, "main.tex");
                let dirty = record("dirty_tab", egui::Role::Tab, &format!("{DRAFT} *"));
                aligned(main, dirty);
                aligned(dirty, tab);
            }
        }
    } else {
        absent(harness, egui::Role::RadioButton, i18n::t("Code"));
        absent(harness, egui::Role::RadioButton, i18n::t("Visual"));
        absent(harness, egui::Role::Tab, "main.tex");
    }
    if state.pdf_visible() {
        let primary = record("recompile", egui::Role::Button, i18n::t("Recompile"));
        let options = record("compile_options", egui::Role::Button, i18n::t("Compile options"));
        aligned(primary, options);
    } else {
        absent(harness, egui::Role::Button, i18n::t("Recompile"));
        absent(harness, egui::Role::Button, i18n::t("Compile options"));
    }
    Value::Object(map)
}

#[test]
fn vux0b_editor_compact_state_matrix() {
    let matrix = cases(&COMPACT, &[100, 125, 150]);
    assert_eq!(State::ALL.len() * matrix.len(), 120);
    for state in State::ALL {
        for &case in &matrix {
            let fixture = fixture(state);
            let mut harness = harness(case, &fixture, false);
            let before = prepare(&mut harness, state, case);
            geometry(&harness, state, case);
            invariants(&harness, &fixture, state, case, &before);
            eprintln!("VUX0b compact PASS {}", name(state, case));
        }
    }
    assert!(i18n::set_language("en"));
}

fn private_editor_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX0B_EDITOR_PICTURES").expect("provide fresh ignored target/vux0b-editor-* directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let info = fs::symlink_metadata(&out).unwrap();
    assert!(info.is_dir(), "output directory must not be a symlink");
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux0b-editor-"));
    assert!(fs::read_dir(&out).unwrap().next().is_none(), "use a new empty output directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(info.permissions().mode() & 0o077, 0, "output must be private (0700)");
    }
    out
}

fn write_bytes(path: &Path, bytes: &[u8]) {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
    file.write_all(bytes).unwrap();
    file.flush().unwrap();
}

#[test]
#[ignore = "writes VUX-0b editor-state synthetic evidence to a fresh private ignored directory"]
fn vux0b_editor_state_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_editor_output();
    let mut matrix = Vec::new();
    for state in State::ALL {
        matrix.extend(cases(&[(900, 600), (1920, 1080)], &[100]).into_iter().map(|case| (state, case)));
    }
    matrix.extend(cases(&[(900, 600)], &[125, 150]).into_iter().map(|case| (State::VisualOnly, case)));
    assert_eq!(matrix.len(), 48);
    write_json(&out.join("plan.json"), &json!(matrix.iter().map(|&(state, case)| metadata(state, case)).collect::<Vec<_>>()));
    // Preserve exact synthetic variants and input bytes for an independent manifest.
    let pdf = super::super::synthetic_text_preview_pdf("PHOTypesetSample");
    write_bytes(&out.join("fixture-main.pdf"), &pdf);
    write_bytes(&out.join("fixture-visual-main.tex"), VISUAL_SOURCE.as_bytes());
    write_bytes(&out.join("fixture-draft-note.tex"), DRAFT_TEXT.as_bytes());
    write_bytes(&out.join("fixture-long-name.tex"), LONG_TEXT.as_bytes());
    write_bytes(&out.join("fixture-draft-insert.txt"), DRAFT_INSERT.as_bytes());
    let _gpu = crate::snapshots::gpu_lock();
    for (state, case) in matrix {
        let start = Instant::now();
        let fixture = fixture(state);
        assert_eq!(fixture.before.iter().find(|(name, _)| name == "main.pdf").unwrap().1, pdf);
        let mut harness = harness(case, &fixture, true);
        let before = prepare(&mut harness, state, case);
        let widgets = geometry(&harness, state, case);
        let image = crate::snapshots::render(&mut harness).expect("VUX-0b requires the real renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        invariants(&harness, &fixture, state, case, &before);
        let name = name(state, case);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        let app = harness.state();
        let mut record = metadata(state, case);
        record["code_backend"] = json!("LineEditor (production default)");
        record["visual"] = json!(app.editor_mode.is_visual());
        record["focus"] = json!(app.focus_mode);
        record["pane_layout"] = json!(app.pane_layout);
        record["file_panel"] = json!(app.show_left);
        record["geometry_logical"] = widgets;
        record["active_document"] = json!(app.session.active_document().unwrap().relative);
        record["open_documents"] = json!(before.docs.iter().map(|doc| json!({"relative":doc.relative,"dirty":doc.dirty})).collect::<Vec<_>>());
        record["pdf_freshness"] = json!("Unverified");
        record["pdf_visible"] = json!(state.pdf_visible());
        record["pdf_display_generation"] = json!(app.pdf.display_generation());
        record["current_texture_ready_when_visible"] = json!(state.pdf_visible().then(|| app.pdf.reading_texture_ready_for_test()));
        record["buffer_and_disk_unchanged_after_setup"] = json!(true);
        record["elapsed_ms"] = json!(start.elapsed().as_millis());
        write_json(&out.join(format!("{name}.json")), &record);
        eprintln!("VUX0b capture PASS {name} {}×{} {} ms", image.width(), image.height(), record["elapsed_ms"]);
    }
    assert!(i18n::set_language("en"));
}

#[path = "vux0b2_toolbar_qa.rs"]
mod toolbar;

#[path = "vux0b3_pdf_toolbar_qa.rs"]
mod pdf_toolbar;
