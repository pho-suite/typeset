//! VUX-0b2a toolbar-only evidence, before the adaptive toolbar changes.
//! All inputs, documents, PDF and output are synthetic and private. No native
//! shell, external compiler, provider, golden update or privileged action.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarState {
    LatexNarrowMore,
    LatexWideHeading,
    LatexWideMore,
    TypstNarrowMore,
    TypstWideMore,
    VisualMore,
}

impl ToolbarState {
    const RASTER: [Self; 6] =
        [Self::LatexNarrowMore, Self::LatexWideHeading, Self::LatexWideMore, Self::TypstNarrowMore, Self::TypstWideMore, Self::VisualMore];

    fn name(self) -> &'static str {
        match self {
            Self::LatexNarrowMore => "latex-narrow-more",
            Self::LatexWideHeading => "latex-wide-heading",
            Self::LatexWideMore => "latex-wide-more",
            Self::TypstNarrowMore => "typst-narrow-more",
            Self::TypstWideMore => "typst-wide-more",
            Self::VisualMore => "latex-visual-more",
        }
    }

    fn typst(self) -> bool {
        matches!(self, Self::TypstNarrowMore | Self::TypstWideMore)
    }

    fn visual(self) -> bool {
        self == Self::VisualMore
    }

    fn wide(self) -> bool {
        matches!(self, Self::LatexWideHeading | Self::LatexWideMore | Self::TypstWideMore)
    }

    fn popup(self) -> PopupKind {
        if self == Self::LatexWideHeading { PopupKind::Heading } else { PopupKind::More }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PopupKind {
    More,
    Heading,
}

impl PopupKind {
    fn trigger(self) -> &'static str {
        match self {
            Self::More => i18n::t("More editor toolbar items"),
            Self::Heading => "H",
        }
    }

    fn tail(self) -> (egui::Role, &'static str) {
        match self {
            Self::More => (egui::Role::Button, i18n::t("Numbered list")),
            Self::Heading => (egui::Role::MenuItem, i18n::t("Subparagraph")),
        }
    }
}

fn toolbar_name(state: ToolbarState, case: Case) -> String {
    format!("{}-{}", state.name(), case.name())
}

fn toolbar_metadata(state: ToolbarState, case: Case) -> Value {
    let mut value = case.metadata();
    value["case"] = json!(toolbar_name(state, case));
    value["state"] = json!(state.name());
    value
}

fn typst_fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("synthetic-workspace");
    fs::create_dir(&project).unwrap();
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/typst");
    let mut before = Vec::new();
    for filename in ["main.typ", "introduction.typ"] {
        let bytes = fs::read(checkout.join(filename)).unwrap();
        fs::write(project.join(filename), &bytes).unwrap();
        before.push((filename.into(), bytes));
    }
    let pdf = super::super::super::synthetic_text_preview_pdf("PHOTypesetSample");
    fs::write(project.join("main.pdf"), &pdf).unwrap();
    before.push(("main.pdf".into(), pdf));
    Fixture { project, root, before }
}

fn toolbar_fixture(state: ToolbarState) -> Fixture {
    if state.typst() {
        typst_fixture()
    } else if state.visual() {
        fixture(State::VisualOnly)
    } else {
        Fixture::new()
    }
}

fn prepare_toolbar(harness: &mut Harness<'_, PhoTypesetApp>, state: ToolbarState, case: Case) -> BufferSample {
    let sample = if state.visual() {
        prepare(harness, State::VisualOnly, case)
    } else {
        settled(harness, case);
        BufferSample::new(harness.state())
    };
    let app = harness.state();
    assert!(app.line_editor.is_some());
    assert_eq!(app.is_typst(), state.typst());
    assert_eq!(app.editor_mode.is_visual(), state.visual());
    assert_eq!(app.pane_layout, if state.visual() { PaneLayout::EditorOnly } else { PaneLayout::Split });
    assert_eq!(app.session.active_document().unwrap().relative, if state.typst() { "main.typ" } else { "main.tex" });
    sample
}

fn unchanged(harness: &Harness<'_, PhoTypesetApp>, fixture: &Fixture, before: &BufferSample, active: &str) {
    let app = harness.state();
    before.assert_same(app);
    assert_eq!(app.session.active_document().unwrap().relative, active);
    assert!(app.line_editor.is_some());
    assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
    assert!(app.pending.is_none() && !app.quit_approved);
    assert!(app.pending_pdf_load.is_none() && app.current_pdf_key().is_some());
    assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
    if app.pane_layout == PaneLayout::Split {
        assert!(app.pdf.reading_texture_ready_for_test());
    }
    disk_unchanged(fixture);
}

fn disk_unchanged(fixture: &Fixture) {
    for (name, bytes) in &fixture.before {
        assert_eq!(fs::read(fixture.project.join(name)).unwrap(), *bytes, "{name} changed on disk");
    }
}

/// Detect actual complement in the current pane. Do not infer it solely from
/// the window width: VUX-2a may change the space available after resize/clamp.
/// This coupled H/B/I baseline intentionally precedes VUX-2b independent
/// groups, whose revised test must check exact action complement in both places.
fn direct_heading(harness: &Harness<'_, PhoTypesetApp>) -> bool {
    let visible = |label| harness.query_by_role_and_label(egui::Role::Button, label).is_some();
    let direct = visible("H");
    assert_eq!(visible(i18n::t("Bold")), direct, "Bold direct/overflow disagrees with Heading");
    assert_eq!(visible(i18n::t("Italic")), direct, "Italic direct/overflow disagrees with Heading");
    direct
}

fn popup_bound(harness: &Harness<'_, PhoTypesetApp>, case: Case, role: egui::Role, label: &str, enabled: bool) -> egui::Rect {
    let node = harness.query_by_role_and_label(role, label).unwrap_or_else(|| panic!("{}: missing popup {role:?} {label:?}", case.name()));
    assert_eq!(!node.accesskit_node().is_disabled(), enabled, "{}: wrong enablement {label:?}", case.name());
    let rect = node.rect();
    assert!(
        rect.is_finite()
            && rect.width() > 0.0
            && rect.height() > 0.0
            && rect.left() >= -0.5
            && rect.top() >= -0.5
            && rect.right() <= case.width as f32 + 0.5
            && rect.bottom() <= case.height as f32 + 0.5,
        "{}: popup action {label:?} outside logical viewport {rect:?}",
        case.name()
    );
    rect
}

fn popup_record(harness: &Harness<'_, PhoTypesetApp>, case: Case, kind: PopupKind, typst: bool, direct: bool) -> Value {
    assert!(egui::Popup::is_any_open(&harness.ctx), "{}: expected open popup {kind:?}", case.name());
    let mut map = serde_json::Map::new();
    let mut add = |key: &str, role, label: &str, enabled| {
        let rect = popup_bound(harness, case, role, label, enabled);
        map.insert(
            key.into(),
            json!({"label":label,"role":format!("{role:?}"),"enabled":enabled,"bounds":[rect.left(),rect.top(),rect.right(),rect.bottom()]}),
        );
        rect
    };
    let trigger = bound(harness, case, egui::Role::Button, kind.trigger());
    let more = bound(harness, case, egui::Role::Button, i18n::t("More editor toolbar items"));
    let code = bound(harness, case, egui::Role::RadioButton, i18n::t("Code"));
    let visual = bound(harness, case, egui::Role::RadioButton, i18n::t("Visual"));
    add("trigger", egui::Role::Button, kind.trigger(), true);
    let undo = add("undo", egui::Role::Button, i18n::t("Undo"), true);
    let redo = add("redo", egui::Role::Button, i18n::t("Redo"), true);
    let aligned = |left: egui::Rect, right: egui::Rect| {
        assert!(
            left.right() <= right.left() + 0.5 && (left.center().y - right.center().y).abs() <= 2.0,
            "{}: direct toolbar pair overlaps/reverses {left:?} {right:?}",
            case.name()
        );
    };
    aligned(undo, redo);
    add("code", egui::Role::RadioButton, i18n::t("Code"), true);
    add("visual", egui::Role::RadioButton, i18n::t("Visual"), true);
    add("find", egui::Role::Button, i18n::t("Find in file"), true);
    assert!(trigger.width() > 0.0);
    assert!(code.right() <= visual.left() + 0.5 && (code.center().y - visual.center().y).abs() <= 2.0);
    assert!(more.right() <= code.left() + 0.5 || code.right() <= more.left() + 0.5);
    assert!(more.right() <= visual.left() + 0.5 || visual.right() <= more.left() + 0.5);

    if direct {
        let heading = add("direct_heading", egui::Role::Button, "H", true);
        let bold = add("direct_bold", egui::Role::Button, i18n::t("Bold"), true);
        let italic = add("direct_italic", egui::Role::Button, i18n::t("Italic"), true);
        add("editor_settings", egui::Role::Button, i18n::t("Editor settings"), true);
        for (left, right) in [(redo, heading), (heading, bold), (bold, italic), (italic, more)] {
            aligned(left, right);
        }
    } else {
        aligned(redo, more);
        absent(harness, egui::Role::Button, i18n::t("Editor settings"));
    }
    let headings_here = kind == PopupKind::Heading || !direct;
    let mut rows = Vec::new();
    for label in format::HEADING_LABELS {
        if headings_here {
            rows.push(add(label, egui::Role::MenuItem, i18n::t(label), true));
        } else {
            absent(harness, egui::Role::MenuItem, i18n::t(label));
        }
    }
    if kind == PopupKind::More && !direct {
        rows.push(add("overflow_bold", egui::Role::MenuItem, i18n::t("Bold"), true));
        rows.push(add("overflow_italic", egui::Role::MenuItem, i18n::t("Italic"), true));
    } else {
        absent(harness, egui::Role::MenuItem, i18n::t("Bold"));
        absent(harness, egui::Role::MenuItem, i18n::t("Italic"));
    }
    for pair in rows.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{}: popup rows overlap/reverse {pair:?}", case.name());
    }

    let mut buttons = Vec::new();
    for label in ["Math", "Symbol", "Link", "Cross reference", "Citation", "Figure", "Table", "Bullet list", "Numbered list"] {
        if kind == PopupKind::More && (!typst || label != "Symbol") {
            let enabled = !(typst && label == "Citation");
            buttons.push(add(label, egui::Role::Button, i18n::t(label), enabled));
        } else {
            absent(harness, egui::Role::Button, i18n::t(label));
        }
    }
    // The existing advanced More commands form a horizontal row. Preserve
    // the baseline truth (including disabled Citation in Typst) and check
    // the actual tail, not just the popup's first few items. VUX-2b will
    // deliberately replace this horizontal-strip assertion with wrapped or
    // scrolled in-bounds geometry and exact complementary action coverage.
    for pair in buttons.windows(2) {
        assert!(
            pair[0].right() <= pair[1].left() + 0.5 && (pair[0].center().y - pair[1].center().y).abs() <= 2.0,
            "{}: More buttons overlap/reverse {pair:?}",
            case.name()
        );
    }
    if let (Some(row), Some(button)) = (rows.last(), buttons.first()) {
        assert!(row.bottom() <= button.top() + 0.5, "{}: menu row overlaps advanced controls", case.name());
    }
    Value::Object(map)
}

/// Real keyboard focus/Enter or AccessKit activation of the existing trigger;
/// do not toggle internal popup state to fabricate a reachable action.
fn open_popup(harness: &mut Harness<'_, PhoTypesetApp>, kind: PopupKind, keyboard: bool) {
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    if keyboard {
        harness.get_by_role_and_label(egui::Role::Button, kind.trigger()).focus();
        frames(harness);
        assert!(harness.get_by_role_and_label(egui::Role::Button, kind.trigger()).is_focused(), "keyboard subject lacks focus");
        key(harness, egui::Key::Enter);
    } else {
        click(harness, egui::Role::Button, kind.trigger());
    }
    assert!(egui::Popup::is_any_open(&harness.ctx), "real {kind:?} trigger failed (keyboard={keyboard})");
}

fn hover_tail(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, kind: PopupKind) {
    let (role, label) = kind.tail();
    // Bound the exact physical hover target first; a hidden or out-of-window
    // tail is an honest baseline failure, not a warrant to fake a click.
    popup_bound(harness, case, role, label, true);
    harness.get_by_role_and_label(role, label).hover();
    frames(harness);
    assert!(egui::Popup::is_any_open(&harness.ctx), "hovering tail {label:?} closed the popup");
}

fn cancel_popup(harness: &mut Harness<'_, PhoTypesetApp>, kind: PopupKind) -> bool {
    key(harness, egui::Key::Escape);
    assert!(!egui::Popup::is_any_open(&harness.ctx), "Escape did not close {kind:?}");
    let (role, label) = kind.tail();
    absent(harness, role, label);
    // Record the actual focus outcome rather than claiming that headless Esc
    // proves native keyboard focus restoration on every system.
    harness.get_by_role_and_label(egui::Role::Button, kind.trigger()).is_focused()
}

struct PopupProbe<'a> {
    fixture: &'a Fixture,
    case: Case,
    typst: bool,
    direct: bool,
    before: &'a BufferSample,
    active: &'a str,
}

impl PopupProbe<'_> {
    fn check_cancel(&self, harness: &mut Harness<'_, PhoTypesetApp>, kind: PopupKind, keyboard: bool) {
        open_popup(harness, kind, keyboard);
        popup_record(harness, self.case, kind, self.typst, self.direct);
        hover_tail(harness, self.case, kind);
        unchanged(harness, self.fixture, self.before, self.active);
        let returned_focus = cancel_popup(harness, kind);
        unchanged(harness, self.fixture, self.before, self.active);
        eprintln!("VUX0b2 popup {:?} keyboard={keyboard} focus_return={returned_focus}", kind);
    }
}

fn action_fixture(typst: bool) -> Fixture {
    let mut fixture = if typst { typst_fixture() } else { Fixture::new() };
    let main = if typst { "main.typ" } else { "main.tex" };
    assert_eq!(fixture.before[0].0, main);
    // Minimal known plain line, not a full document or a user project. Exact
    // expected replacements are literals, independent of the tested handler.
    fs::write(fixture.project.join(main), b"Method").unwrap();
    fixture.before[0].1 = b"Method".to_vec();
    fixture
}

#[derive(Clone, Copy, Debug)]
enum EditAction {
    Heading,
    Bold,
    Italic,
    Bullet,
    NumberedPointer,
}

impl EditAction {
    const ALL: [Self; 5] = [Self::Heading, Self::Bold, Self::Italic, Self::Bullet, Self::NumberedPointer];

    fn expected(self, typst: bool) -> &'static str {
        match (self, typst) {
            (Self::Heading, false) => "\\subsection{Method}",
            (Self::Heading, true) => "== Method",
            (Self::Bold, false) => "\\textbf{}Method",
            (Self::Bold, true) => "**Method",
            (Self::Italic, false) => "\\textit{}Method",
            (Self::Italic, true) => "__Method",
            (Self::Bullet, false) => "\\begin{itemize}\n  \\item Method\n\\end{itemize}",
            (Self::Bullet, true) => "- Method",
            (Self::NumberedPointer, false) => "\\begin{enumerate}\n  \\item Method\n\\end{enumerate}",
            (Self::NumberedPointer, true) => "+ Method",
        }
    }
}

fn explicit_roundtrip(case: Case, typst: bool, expected_direct: bool, action: EditAction) {
    let fixture = action_fixture(typst);
    let mut harness = harness(case, &fixture, false);
    settled(&mut harness, case);
    let main = if typst { "main.typ" } else { "main.tex" };
    let second = if typst { "introduction.typ" } else { "sections/method.tex" };
    let second_name = Path::new(second).file_name().unwrap().to_str().unwrap();
    // Open a real second tab through the existing tree, then switch back.
    click(&mut harness, egui::Role::TreeItem, second_name);
    assert_eq!(harness.state().session.active_document().unwrap().relative, second);
    click(&mut harness, egui::Role::TreeItem, main);
    assert_eq!(harness.state().session.active_document().unwrap().relative, main);
    assert_eq!(harness.state().session.documents().len(), 2);
    assert_eq!(harness.state().cursor_char, 0);
    assert!(harness.state().selection.as_ref().is_none_or(|(_, start, end)| start == end));
    let before = BufferSample::new(harness.state());
    let direct = direct_heading(&harness);
    assert_eq!(direct, expected_direct, "representative narrow/wide fixture unexpectedly changed route");
    let popup = match action {
        EditAction::Heading => Some(if direct { PopupKind::Heading } else { PopupKind::More }),
        EditAction::Bold | EditAction::Italic if !direct => Some(PopupKind::More),
        EditAction::Bullet | EditAction::NumberedPointer => Some(PopupKind::More),
        _ => None,
    };
    if let Some(kind) = popup {
        open_popup(&mut harness, kind, false);
        popup_record(&harness, case, kind, typst, direct);
        unchanged(&harness, &fixture, &before, main);
    }
    let (role, label) = match action {
        EditAction::Heading => (egui::Role::MenuItem, i18n::t("Subsection")),
        EditAction::Bold => (if direct { egui::Role::Button } else { egui::Role::MenuItem }, i18n::t("Bold")),
        EditAction::Italic => (if direct { egui::Role::Button } else { egui::Role::MenuItem }, i18n::t("Italic")),
        EditAction::Bullet => (egui::Role::Button, i18n::t("Bullet list")),
        EditAction::NumberedPointer => PopupKind::More.tail(),
    };
    if matches!(action, EditAction::NumberedPointer) {
        // Exercise actual pointer hit-testing of the furthest More action,
        // rather than AccessKit's direct activation of a potentially clipped
        // node. Each physical event is delivered on a separate frame.
        let pos = popup_bound(&harness, case, role, label, true).center();
        let mouse = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        harness.event(egui::Event::PointerMoved(pos));
        frames(&mut harness);
        unchanged(&harness, &fixture, &before, main);
        assert!(egui::Popup::is_any_open(&harness.ctx));
        assert_eq!(popup_bound(&harness, case, role, label, true).center(), pos, "tail moved before pointer press");
        harness.event(mouse(true));
        step(&mut harness);
        unchanged(&harness, &fixture, &before, main);
        harness.event(mouse(false));
        frames(&mut harness);
        assert!(!egui::Popup::is_any_open(&harness.ctx), "actual tail pointer click did not close More");
    } else {
        click(&mut harness, role, label);
    }
    let app = harness.state();
    let active = app.session.active_document().unwrap();
    assert_eq!(active.relative, main);
    assert_eq!(active.text, action.expected(typst), "wrong explicit action {action:?}");
    assert!(active.dirty);
    let after = BufferSample::new(app);
    assert_eq!(after.docs[1], before.docs[1], "changed inactive document");
    assert!(after.revision > before.revision);
    if matches!(action, EditAction::NumberedPointer) {
        assert_eq!(after.revision, before.revision + 1, "one actual tail click must be exactly one edit");
    }
    assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
    disk_unchanged(&fixture);
    // One real existing toolbar Undo restores the exact previous text, not
    // a second edit via a different handler; existing dirty semantics remain.
    click(&mut harness, egui::Role::Button, i18n::t("Undo"));
    let app = harness.state();
    assert_eq!(app.session.active_document().unwrap().relative, main);
    assert_eq!(app.session.active_document().unwrap().text, before.docs[0].text);
    let undone = BufferSample::new(app);
    assert_eq!(undone.docs[1], before.docs[1]);
    if matches!(action, EditAction::NumberedPointer) {
        assert_eq!(undone.revision, after.revision + 1, "one Undo must be exactly one revision");
    }
    assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
    disk_unchanged(&fixture);
    eprintln!("VUX0b2 explicit PASS typst={typst} direct={direct} action={action:?}");
}

#[test]
fn vux0b2_toolbar_geometry_and_cancel() {
    let mut matrix = Vec::new();
    for state in [ToolbarState::LatexNarrowMore, ToolbarState::TypstNarrowMore, ToolbarState::VisualMore] {
        matrix.extend(cases(&COMPACT, &[100, 125, 150]).into_iter().map(|case| (state, case)));
    }
    for state in [ToolbarState::LatexWideMore, ToolbarState::TypstWideMore] {
        matrix.extend(cases(&[(1920, 1080)], &[100]).into_iter().map(|case| (state, case)));
    }
    assert_eq!(matrix.len(), 80);
    for (state, case) in matrix {
        let fixture = toolbar_fixture(state);
        let mut harness = harness(case, &fixture, false);
        let before = prepare_toolbar(&mut harness, state, case);
        let active = harness.state().session.active_document().unwrap().relative.clone();
        let direct = direct_heading(&harness);
        let probe = PopupProbe { fixture: &fixture, case, typst: state.typst(), direct, before: &before, active: &active };
        probe.check_cancel(&mut harness, PopupKind::More, false);
        // Test real keyboard opening/escape as well as the AccessKit route.
        let keyboard_kind = if direct { PopupKind::Heading } else { PopupKind::More };
        probe.check_cancel(&mut harness, keyboard_kind, true);
        eprintln!("VUX0b2 geometry PASS {}", toolbar_name(state, case));
    }
    for typst in [false, true] {
        for (width, height, direct) in [(900, 600, false), (1920, 1080, true)] {
            let case = Case { width, height, percent: 100, language: "en", theme: egui::Theme::Light };
            for action in EditAction::ALL {
                explicit_roundtrip(case, typst, direct, action);
            }
        }
    }
    assert!(i18n::set_language("en"));
}

fn private_toolbar_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX0B2_TOOLBAR_PICTURES").expect("provide fresh ignored target/vux0b2-toolbar-* directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let info = fs::symlink_metadata(&out).unwrap();
    assert!(info.is_dir(), "output directory must not be a symlink");
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux0b2-toolbar-"));
    assert!(fs::read_dir(&out).unwrap().next().is_none(), "use a new empty output directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(info.permissions().mode() & 0o077, 0, "output must be private (0700)");
    }
    out
}

#[test]
#[ignore = "writes VUX-0b2a actual toolbar popups to a fresh private ignored directory"]
fn vux0b2_toolbar_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_toolbar_output();
    let mut matrix = Vec::new();
    for state in ToolbarState::RASTER {
        let size = if state.wide() { (1920, 1080) } else { (900, 600) };
        matrix.extend(cases(&[size], &[100]).into_iter().map(|case| (state, case)));
    }
    matrix.extend(cases(&[(900, 600)], &[125, 150]).into_iter().map(|case| (ToolbarState::LatexNarrowMore, case)));
    assert_eq!(matrix.len(), 32);
    write_json(&out.join("plan.json"), &json!(matrix.iter().map(|&(state, case)| toolbar_metadata(state, case)).collect::<Vec<_>>()));
    let pdf = super::super::super::synthetic_text_preview_pdf("PHOTypesetSample");
    write_bytes(&out.join("fixture-main.pdf"), &pdf);
    write_bytes(&out.join("fixture-visual-main.tex"), VISUAL_SOURCE.as_bytes());
    write_bytes(&out.join("fixture-action-source.txt"), b"Method");
    let _gpu = crate::snapshots::gpu_lock();
    for (state, case) in matrix {
        let started = Instant::now();
        let fixture = toolbar_fixture(state);
        assert_eq!(fixture.before.iter().find(|(name, _)| name == "main.pdf").unwrap().1, pdf);
        let mut harness = harness(case, &fixture, true);
        let before = prepare_toolbar(&mut harness, state, case);
        let active = harness.state().session.active_document().unwrap().relative.clone();
        let direct = direct_heading(&harness);
        let kind = state.popup();
        assert_eq!(direct, state.wide() || state.visual(), "matched narrow/wide raster state changed its direct Heading route");
        if kind == PopupKind::Heading {
            assert!(direct, "wide direct Heading capture must not silently become More");
        }
        open_popup(&mut harness, kind, false);
        hover_tail(&mut harness, case, kind);
        let buttons = popup_record(&harness, case, kind, state.typst(), direct);
        unchanged(&harness, &fixture, &before, &active);
        let image = crate::snapshots::render(&mut harness).expect("VUX-0b2 requires the real renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        let id = toolbar_name(state, case);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{id}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        let focus_returned = cancel_popup(&mut harness, kind);
        unchanged(&harness, &fixture, &before, &active);
        let mut record = toolbar_metadata(state, case);
        record["code_backend"] = json!("LineEditor (production default)");
        record["source_kind"] = json!(if state.typst() { "Typst" } else { "LaTeX" });
        record["visual"] = json!(state.visual());
        record["popup"] = json!(format!("{kind:?}"));
        record["direct_heading"] = json!(direct);
        record["geometry_logical"] = buttons;
        record["tail_hover"] = json!(kind.tail().1);
        record["esc_focus_returned_to_trigger"] = json!(focus_returned);
        record["active_document"] = json!(active);
        record["source_and_disk_unchanged_on_open_cancel"] = json!(true);
        record["elapsed_ms"] = json!(started.elapsed().as_millis());
        write_json(&out.join(format!("{id}.json")), &record);
        eprintln!("VUX0b2 capture PASS {id} {}×{} {} ms", image.width(), image.height(), record["elapsed_ms"]);
    }
    assert!(i18n::set_language("en"));
}
