//! Matched VUX-0b2a toolbar evidence after VUX-2b1 adaptive groups.
//! The historical before manifest stays unchanged; reuse the same cases and
//! source/Undo checks, not the former coupled group or single-strip shape.
//! All inputs, documents, PDF and output are synthetic and private. No native
//! shell, external compiler, provider, golden update or privileged action.

use super::*;
use egui::accesskit::{NodeId, TreeId};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarState {
    LatexNarrowMore,
    LatexWideHeading,
    LatexWideMore,
    TypstNarrowMore,
    TypstWideMore,
    VisualToolbar,
}

impl ToolbarState {
    const RASTER: [Self; 6] =
        [Self::LatexNarrowMore, Self::LatexWideHeading, Self::LatexWideMore, Self::TypstNarrowMore, Self::TypstWideMore, Self::VisualToolbar];

    fn name(self) -> &'static str {
        match self {
            Self::LatexNarrowMore => "latex-narrow-more",
            Self::LatexWideHeading => "latex-wide-heading",
            Self::LatexWideMore => "latex-wide-more",
            Self::TypstNarrowMore => "typst-narrow-more",
            Self::TypstWideMore => "typst-wide-more",
            Self::VisualToolbar => "latex-visual-toolbar",
        }
    }

    fn typst(self) -> bool {
        matches!(self, Self::TypstNarrowMore | Self::TypstWideMore)
    }

    fn visual(self) -> bool {
        self == Self::VisualToolbar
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

    fn tail(self, groups: DirectGroups) -> (egui::Role, &'static str) {
        match self {
            Self::More => (egui::Role::Button, i18n::t(if groups.lists { "Table" } else { "Numbered list" })),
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

// Observe actual closed-toolbar controls, before More introduces buttons
// with the same labels and roles. The production planner is independently
// exercised at exact measured thresholds in tests.rs; these live cases
// establish the actual partition, complete groups and duplicate-free routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DirectGroups {
    heading: bool,
    emphasis: bool,
    settings: bool,
    lists: bool,
    math: bool,
    references: bool,
    media: bool,
}

impl DirectGroups {
    fn metadata(self) -> Value {
        json!({"heading":self.heading,"emphasis":self.emphasis,"settings":self.settings,"lists":self.lists,
            "math":self.math,"references":self.references,"media":self.media})
    }

    fn check_reference_width(self, case: Case, split: bool) {
        if case.width == 1920 {
            assert!(self.heading && self.emphasis && self.settings && self.lists, "wide toolbar must admit all four groups: {self:?}");
        } else if split && case.width == 900 {
            assert!(!self.lists, "compact split must retain the list pair in More: {self:?}");
        }
    }
}

const DIRECT_CONTROLS: &[(&str, egui::Role, &str)] = &[
    ("undo", egui::Role::Button, "Undo"),
    ("redo", egui::Role::Button, "Redo"),
    ("direct_heading", egui::Role::Button, "H"),
    ("direct_bold", egui::Role::Button, "Bold"),
    ("direct_italic", egui::Role::Button, "Italic"),
    ("direct_bullet", egui::Role::Button, "Bullet list"),
    ("direct_numbered", egui::Role::Button, "Numbered list"),
    ("direct_math", egui::Role::Button, "Math"),
    ("direct_symbol", egui::Role::Button, "Symbol"),
    ("direct_link", egui::Role::Button, "Link"),
    ("direct_crossref", egui::Role::Button, "Cross reference"),
    ("direct_citation", egui::Role::Button, "Citation"),
    ("direct_figure", egui::Role::Button, "Figure"),
    ("direct_table", egui::Role::Button, "Table"),
    ("more", egui::Role::Button, "More editor toolbar items"),
    ("code", egui::Role::RadioButton, "Code"),
    ("visual", egui::Role::RadioButton, "Visual"),
    ("editor_settings", egui::Role::Button, "Editor settings"),
    ("find", egui::Role::Button, "Find in file"),
];

const ADVANCED: &[&str] = &["Math", "Symbol", "Link", "Cross reference", "Citation", "Figure", "Table"];

#[derive(Clone, Copy, Debug)]
struct ControlGeometry {
    identity: (NodeId, TreeId),
    at: egui::Rect,
    // Real registered egui widget and its ScrollArea/control clip. Disabled
    // controls only have an AT bounds/enablement assertion, not a fake hit.
    widget_hit: Option<(egui::Rect, egui::Rect)>,
}

fn bounds_json(rect: egui::Rect) -> Value {
    json!([rect.left(), rect.top(), rect.right(), rect.bottom()])
}

impl ControlGeometry {
    fn actual(self) -> egui::Rect {
        self.widget_hit.map_or(self.at, |(widget, _)| widget)
    }

    fn metadata(self, role: egui::Role, label: &str, enabled: bool) -> Value {
        json!({"label":label,"role":format!("{role:?}"),"enabled":enabled,"bounds":bounds_json(self.at),
            "widget_bounds":self.widget_hit.map(|(widget,_)|bounds_json(widget)),"actual_hit_bounds":self.widget_hit.map(|(_,hit)|bounds_json(hit))})
    }
}

fn positive_in_viewport(rect: egui::Rect, case: Case, label: &str) {
    assert!(
        rect.is_finite()
            && rect.width() > 0.0
            && rect.height() > 0.0
            && rect.left() >= -0.5
            && rect.top() >= -0.5
            && rect.right() <= case.width as f32 + 0.5
            && rect.bottom() <= case.height as f32 + 0.5,
        "{}: toolbar action {label:?} outside logical viewport {rect:?}",
        case.name()
    );
}

fn control_geometry(
    harness: &Harness<'_, PhoTypesetApp>,
    case: Case,
    role: egui::Role,
    label: &str,
    enabled: bool,
    require_hit: bool,
) -> ControlGeometry {
    let count = harness.query_all_by_role_and_label(role, label).count();
    assert_eq!(count, 1, "{}: expected exactly one {role:?} {label:?}", case.name());
    let node = harness.get_by_role_and_label(role, label);
    assert_eq!(!node.accesskit_node().is_disabled(), enabled, "{}: wrong enablement {label:?}", case.name());
    let at = node.rect();
    positive_in_viewport(at, case, label);
    let identity = node.accesskit_node().locate();
    assert_eq!(identity.1, TreeId::ROOT);
    // Like the M1a scroll regressions, match the actual live widget to its
    // current AccessKit identity; window-contained AT bounds alone can hide
    // a clipped target. For underlying direct controls while a popup is open
    // we validate identity/current AT bounds, not pretend pointer access
    // through the popup overlay. Their real hit geometry was checked closed.
    let widget_hit = if require_hit {
        assert!(enabled);
        let id = harness
            .ctx
            .memory(|memory| {
                memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == identity.0).map(|candidate| candidate.id)
            })
            .unwrap_or_else(|| panic!("{}: enabled {label:?} lacks a live focus candidate", case.name()));
        let widget = harness.ctx.widget_rect_last_pass(id).expect("actual registered widget from last pass");
        let rect = widget.rect;
        let hit = widget.interact_rect;
        assert!(widget.enabled && widget.sense.interactive());
        positive_in_viewport(rect, case, label);
        assert!(
            hit.is_positive()
                && hit.is_finite()
                && hit.left() <= rect.left() + 0.5
                && hit.right() >= rect.right() - 0.5
                && hit.top() <= rect.top() + 0.5
                && hit.bottom() >= rect.bottom() - 0.5
                && hit.contains(rect.center()),
            "{}: {label:?} clipped by actual widget interaction area: {rect:?}, hit {hit:?}",
            case.name()
        );
        Some((rect, hit))
    } else {
        None
    };
    ControlGeometry { identity, at, widget_hit }
}

fn no_overlap(rects: &[egui::Rect], case: Case, context: &str) {
    for (index, a) in rects.iter().enumerate() {
        for b in &rects[..index] {
            assert!(!a.shrink(0.5).intersects(b.shrink(0.5)), "{}: {context} overlaps {a:?} {b:?}", case.name());
        }
    }
}

struct DirectInventory {
    groups: DirectGroups,
    controls: BTreeMap<&'static str, ControlGeometry>,
}

impl DirectInventory {
    fn observe(harness: &Harness<'_, PhoTypesetApp>, case: Case) -> Self {
        assert!(!egui::Popup::is_any_open(&harness.ctx));
        let mut controls = BTreeMap::new();
        let typst = harness.state().is_typst();
        for &(key, role, label) in DIRECT_CONTROLS {
            let enabled = !(typst && label == "Citation");
            let label = i18n::t(label);
            if harness.query_by_role_and_label(role, label).is_some() {
                controls.insert(key, control_geometry(harness, case, role, label, enabled, enabled));
            }
        }
        for key in ["undo", "redo", "code", "visual", "find"] {
            assert!(controls.contains_key(key), "{}: missing required direct control {key}", case.name());
        }
        let has = |key| controls.contains_key(key);
        let groups = DirectGroups {
            heading: has("direct_heading"),
            emphasis: has("direct_bold"),
            settings: has("editor_settings"),
            lists: has("direct_bullet"),
            math: has("direct_math"),
            references: has("direct_link"),
            media: has("direct_figure"),
        };
        assert_eq!(groups.emphasis, has("direct_italic"), "emphasis must move together");
        assert_eq!(groups.lists, has("direct_numbered"), "list pair must move together");
        assert!(!groups.emphasis || groups.heading);
        assert!(!groups.settings || groups.emphasis);
        assert!(!groups.lists || groups.settings);
        assert!(!groups.math || groups.lists);
        assert!(!groups.references || groups.math);
        assert!(!groups.media || groups.references);
        assert_eq!(has("direct_symbol"), groups.math && !typst);
        assert_eq!(has("direct_crossref"), groups.references);
        assert_eq!(has("direct_citation"), groups.references);
        assert_eq!(has("direct_table"), groups.media);
        assert_eq!(has("more"), !(groups.heading && groups.emphasis && groups.lists && groups.math && groups.references && groups.media));
        let left = [
            "undo",
            "redo",
            "direct_heading",
            "direct_bold",
            "direct_italic",
            "direct_bullet",
            "direct_numbered",
            "direct_math",
            "direct_symbol",
            "direct_link",
            "direct_crossref",
            "direct_citation",
            "direct_figure",
            "direct_table",
            "more",
        ]
        .into_iter()
        .filter_map(|key| controls.get(key).map(|geometry| geometry.actual()))
        .collect::<Vec<_>>();
        let right = ["code", "visual", "editor_settings", "find"]
            .into_iter()
            .filter_map(|key| controls.get(key).map(|geometry| geometry.actual()))
            .collect::<Vec<_>>();
        for row in [&left, &right] {
            for pair in row.windows(2) {
                assert!(
                    pair[0].right() <= pair[1].left() + 0.5 && (pair[0].center().y - pair[1].center().y).abs() <= 2.0,
                    "{}: direct toolbar pair overlaps/reverses {pair:?}",
                    case.name()
                );
            }
        }
        // Left and right groups can intentionally occupy separate rows only
        // when the reserved core is too small. Accept real separation in Y,
        // never overlapping hit areas even if the X projections coincide.
        if (left[0].center().y - right[0].center().y).abs() <= 2.0 {
            assert!(left.last().unwrap().right() <= right[0].left() + 0.5);
        } else {
            assert!(left.iter().all(|a| right.iter().all(|b| a.bottom() <= b.top() + 0.5)));
            assert!(!groups.heading && !groups.emphasis && !groups.settings && !groups.lists);
        }
        let all = left.iter().chain(&right).copied().collect::<Vec<_>>();
        no_overlap(&all, case, "direct toolbar");
        for label in format::HEADING_LABELS.into_iter().chain(["Bold", "Italic", "Editor settings"]) {
            absent(harness, egui::Role::MenuItem, i18n::t(label));
        }
        Self { groups, controls }
    }

    fn assert_stable(&self, harness: &Harness<'_, PhoTypesetApp>, case: Case) {
        let after = Self::observe(harness, case);
        assert_eq!(after.groups, self.groups, "popup navigation changed toolbar partition");
        for (key, control) in &self.controls {
            assert_eq!(after.controls.get(key).expect("direct control remains present").identity, control.identity);
        }
    }
}

fn popup_record(harness: &Harness<'_, PhoTypesetApp>, case: Case, kind: PopupKind, typst: bool, direct: &DirectInventory) -> Value {
    assert!(egui::Popup::is_any_open(&harness.ctx), "{}: expected open popup {kind:?}", case.name());
    let groups = direct.groups;
    assert!(kind != PopupKind::Heading || groups.heading);
    let mut map = serde_json::Map::new();
    // Direct controls may be under the open popup; keep them distinct from
    // the genuinely reachable popup rows. Same-role list controls have one
    // ID on the direct toolbar OR one in More, never both.
    for &(key, role, label) in DIRECT_CONTROLS {
        let advanced = ADVANCED.contains(&label);
        let enabled = !(typst && label == "Citation");
        let label = i18n::t(label);
        if let Some(registered) = direct.controls.get(key) {
            let geometry = control_geometry(harness, case, role, label, enabled, false);
            assert_eq!(geometry.identity, registered.identity, "{}: {label:?} duplicated or retargeted in open popup", case.name());
            assert!(
                (geometry.at.left() - registered.at.left()).abs() <= 0.5
                    && (geometry.at.right() - registered.at.right()).abs() <= 0.5
                    && (geometry.at.top() - registered.at.top()).abs() <= 0.5
                    && (geometry.at.bottom() - registered.at.bottom()).abs() <= 0.5,
                "{}: opening popup displaced direct {label:?} from {:?} to {:?}",
                case.name(),
                registered.at,
                geometry.at
            );
            let mut data = registered.metadata(role, label, enabled);
            data["bounds_while_popup_open"] = bounds_json(geometry.at);
            map.insert(key.into(), data);
        } else if !(kind == PopupKind::More && (advanced || (!groups.lists && matches!(key, "direct_bullet" | "direct_numbered")))) {
            absent(harness, role, label);
        }
    }
    let trigger = if kind == PopupKind::Heading { "direct_heading" } else { "more" };
    let trigger_geometry = map[trigger].clone();
    map.insert("trigger".into(), trigger_geometry);
    let mut add = |key: &str, role, label: &str, enabled| {
        let geometry = control_geometry(harness, case, role, label, enabled, enabled);
        assert!(!direct.controls.values().any(|entry| entry.identity == geometry.identity), "popup action {label:?} reuses a direct target");
        map.insert(key.into(), geometry.metadata(role, label, enabled));
        geometry.actual()
    };
    let headings_here = kind == PopupKind::Heading || (kind == PopupKind::More && !groups.heading);
    let mut rows = Vec::new();
    for label in format::HEADING_LABELS {
        if headings_here {
            rows.push(add(label, egui::Role::MenuItem, i18n::t(label), true));
        } else {
            absent(harness, egui::Role::MenuItem, i18n::t(label));
        }
    }
    if kind == PopupKind::More && !groups.emphasis {
        rows.push(add("overflow_bold", egui::Role::MenuItem, i18n::t("Bold"), true));
        rows.push(add("overflow_italic", egui::Role::MenuItem, i18n::t("Italic"), true));
    } else {
        absent(harness, egui::Role::MenuItem, i18n::t("Bold"));
        absent(harness, egui::Role::MenuItem, i18n::t("Italic"));
    }
    // Settings has no duplicate in More. In compact layouts its existing
    // global Edit -> Settings route remains unchanged (not a new alias).
    absent(harness, egui::Role::MenuItem, i18n::t("Editor settings"));
    absent(harness, egui::Role::MenuItem, i18n::t("Settings…"));
    for pair in rows.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{}: popup rows overlap/reverse {pair:?}", case.name());
    }

    let mut buttons = Vec::new();
    for &label in ADVANCED {
        let is_direct = DIRECT_CONTROLS.iter().any(|(key, _, name)| *name == label && direct.controls.contains_key(key));
        if is_direct {
            continue; // already measured above, exactly one live route
        }
        if kind == PopupKind::More && (!typst || label != "Symbol") {
            let enabled = !(typst && label == "Citation");
            buttons.push(add(label, egui::Role::Button, i18n::t(label), enabled));
        } else {
            absent(harness, egui::Role::Button, i18n::t(label));
        }
    }
    if !groups.lists {
        for label in ["Bullet list", "Numbered list"] {
            if kind == PopupKind::More {
                buttons.push(add(label, egui::Role::Button, i18n::t(label), true));
            } else {
                absent(harness, egui::Role::Button, i18n::t(label));
            }
        }
    }
    // Wrapping is allowed; preserve logical row-major command order and
    // disjoint *actual* widget bounds rather than the old single-strip rule.
    for pair in buttons.windows(2) {
        let same_row = (pair[0].center().y - pair[1].center().y).abs() <= 2.0;
        assert!(
            if same_row { pair[0].right() <= pair[1].left() + 0.5 } else { pair[0].bottom() <= pair[1].top() + 0.5 },
            "{}: More controls overlap/reverse {pair:?}",
            case.name()
        );
    }
    if let (Some(row), Some(button)) = (rows.last(), buttons.first()) {
        assert!(row.bottom() <= button.top() + 0.5, "{}: menu row overlaps advanced controls", case.name());
    }
    let all = rows.iter().chain(&buttons).copied().collect::<Vec<_>>();
    no_overlap(&all, case, "popup controls");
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

fn hover_tail(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, kind: PopupKind, groups: DirectGroups) {
    let (role, label) = kind.tail(groups);
    // Bound the exact physical hover target first; a hidden or out-of-window
    // tail is an honest baseline failure, not a warrant to fake a click.
    let geometry = control_geometry(harness, case, role, label, true, true);
    let pos = geometry.actual().center();
    harness.event(egui::Event::PointerMoved(pos));
    frames(harness);
    assert!(egui::Popup::is_any_open(&harness.ctx), "hovering tail {label:?} closed the popup");
    let hovered = control_geometry(harness, case, role, label, true, true);
    assert_eq!(geometry.identity, hovered.identity);
    assert!(hovered.widget_hit.expect("live hovered tail").1.contains(pos));
}

fn cancel_popup(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, kind: PopupKind, direct: &DirectInventory) -> bool {
    key(harness, egui::Key::Escape);
    assert!(!egui::Popup::is_any_open(&harness.ctx), "Escape did not close {kind:?}");
    let (role, label) = kind.tail(direct.groups);
    absent(harness, role, label);
    direct.assert_stable(harness, case);
    // Record the actual focus outcome rather than claiming that headless Esc
    // proves native keyboard focus restoration on every system.
    harness.get_by_role_and_label(egui::Role::Button, kind.trigger()).is_focused()
}

struct PopupProbe<'a> {
    fixture: &'a Fixture,
    case: Case,
    typst: bool,
    direct: &'a DirectInventory,
    before: &'a BufferSample,
    active: &'a str,
}

impl PopupProbe<'_> {
    fn check_cancel(&self, harness: &mut Harness<'_, PhoTypesetApp>, kind: PopupKind, keyboard: bool) {
        open_popup(harness, kind, keyboard);
        popup_record(harness, self.case, kind, self.typst, self.direct);
        hover_tail(harness, self.case, kind, self.direct.groups);
        unchanged(harness, self.fixture, self.before, self.active);
        let returned_focus = cancel_popup(harness, self.case, kind, self.direct);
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

fn explicit_roundtrip(case: Case, typst: bool, action: EditAction) {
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
    let direct = DirectInventory::observe(&harness, case);
    let groups = direct.groups;
    groups.check_reference_width(case, true);
    let popup = match action {
        EditAction::Heading => Some(if groups.heading { PopupKind::Heading } else { PopupKind::More }),
        EditAction::Bold | EditAction::Italic if !groups.emphasis => Some(PopupKind::More),
        EditAction::Bullet | EditAction::NumberedPointer if !groups.lists => Some(PopupKind::More),
        _ => None,
    };
    if let Some(kind) = popup {
        open_popup(&mut harness, kind, false);
        popup_record(&harness, case, kind, typst, &direct);
        unchanged(&harness, &fixture, &before, main);
    }
    let (role, label) = match action {
        EditAction::Heading => (egui::Role::MenuItem, i18n::t("Subsection")),
        EditAction::Bold => (if groups.emphasis { egui::Role::Button } else { egui::Role::MenuItem }, i18n::t("Bold")),
        EditAction::Italic => (if groups.emphasis { egui::Role::Button } else { egui::Role::MenuItem }, i18n::t("Italic")),
        EditAction::Bullet => (egui::Role::Button, i18n::t("Bullet list")),
        EditAction::NumberedPointer => (egui::Role::Button, i18n::t("Numbered list")),
    };
    if matches!(action, EditAction::NumberedPointer) {
        // Exercise actual pointer hit-testing of Numbered list, whether it is
        // admitted to the direct toolbar or the last More action. Each
        // physical event is delivered on a separate frame.
        let geometry = control_geometry(&harness, case, role, label, true, true);
        let pos = geometry.actual().center();
        let mouse = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        harness.event(egui::Event::PointerMoved(pos));
        frames(&mut harness);
        unchanged(&harness, &fixture, &before, main);
        assert_eq!(egui::Popup::is_any_open(&harness.ctx), popup.is_some());
        let after_hover = control_geometry(&harness, case, role, label, true, true);
        assert_eq!(after_hover.identity, geometry.identity, "Numbered target changed before pointer press");
        assert_eq!(after_hover.actual().center(), pos, "Numbered control moved before pointer press");
        harness.event(mouse(true));
        step(&mut harness);
        unchanged(&harness, &fixture, &before, main);
        harness.event(mouse(false));
        frames(&mut harness);
        assert!(!egui::Popup::is_any_open(&harness.ctx), "actual Numbered pointer click left a popup open");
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
    eprintln!("VUX0b2 explicit PASS typst={typst} groups={groups:?} route={popup:?} action={action:?}");
}

#[test]
fn vux0b2_toolbar_geometry_and_cancel() {
    let mut matrix = Vec::new();
    for state in [ToolbarState::LatexNarrowMore, ToolbarState::TypstNarrowMore, ToolbarState::VisualToolbar] {
        matrix.extend(cases(&COMPACT, &[100, 125, 150]).into_iter().map(|case| (state, case)));
    }
    for state in [ToolbarState::LatexWideMore, ToolbarState::TypstWideMore] {
        matrix.extend(cases(&[(1366, 768)], &[100]).into_iter().map(|case| (state, case)));
    }
    assert_eq!(matrix.len(), 80);
    for (state, case) in matrix {
        let fixture = toolbar_fixture(state);
        let mut harness = harness(case, &fixture, false);
        let before = prepare_toolbar(&mut harness, state, case);
        let active = harness.state().session.active_document().unwrap().relative.clone();
        let direct = DirectInventory::observe(&harness, case);
        direct.groups.check_reference_width(case, !state.visual());
        let probe = PopupProbe { fixture: &fixture, case, typst: state.typst(), direct: &direct, before: &before, active: &active };
        let pointer_kind = if direct.controls.contains_key("more") { PopupKind::More } else { PopupKind::Heading };
        if matches!(state, ToolbarState::LatexWideMore | ToolbarState::TypstWideMore) {
            assert_eq!(pointer_kind, PopupKind::More, "intermediate split must retain real More");
        }
        probe.check_cancel(&mut harness, pointer_kind, false);
        // Test real keyboard opening/escape as well as the AccessKit route.
        let keyboard_kind = if direct.groups.heading { PopupKind::Heading } else { PopupKind::More };
        probe.check_cancel(&mut harness, keyboard_kind, true);
        eprintln!("VUX0b2 geometry PASS {} groups={:?}", toolbar_name(state, case), direct.groups);
    }
    for typst in [false, true] {
        for (width, height) in [(900, 600), (1920, 1080)] {
            let case = Case { width, height, percent: 100, language: "en", theme: egui::Theme::Light };
            for action in EditAction::ALL {
                explicit_roundtrip(case, typst, action);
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
#[ignore = "writes matched actual VUX-2b1 toolbar popups to a fresh private ignored directory"]
fn vux0b2_toolbar_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_toolbar_output();
    let mut matrix = Vec::new();
    for state in ToolbarState::RASTER {
        let size = if state == ToolbarState::LatexWideHeading {
            (1920, 1080)
        } else if state.wide() {
            (1366, 768)
        } else {
            (900, 600)
        };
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
        let direct = DirectInventory::observe(&harness, case);
        let groups = direct.groups;
        groups.check_reference_width(case, !state.visual());
        let kind = if state == ToolbarState::VisualToolbar && !direct.controls.contains_key("more") { PopupKind::Heading } else { state.popup() };
        if kind == PopupKind::Heading {
            assert!(groups.heading, "wide direct Heading capture must not silently become More");
        }
        open_popup(&mut harness, kind, false);
        hover_tail(&mut harness, case, kind, groups);
        let buttons = popup_record(&harness, case, kind, state.typst(), &direct);
        unchanged(&harness, &fixture, &before, &active);
        let image = crate::snapshots::render(&mut harness).expect("VUX-0b2 requires the real renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        let id = toolbar_name(state, case);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{id}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        let focus_returned = cancel_popup(&mut harness, case, kind, &direct);
        unchanged(&harness, &fixture, &before, &active);
        let mut record = toolbar_metadata(state, case);
        record["code_backend"] = json!("LineEditor (production default)");
        record["source_kind"] = json!(if state.typst() { "Typst" } else { "LaTeX" });
        record["visual"] = json!(state.visual());
        record["popup"] = json!(format!("{kind:?}"));
        record["toolbar_phase"] = json!("VUX-2b1 adaptive");
        record["direct_heading"] = json!(groups.heading);
        record["direct_groups"] = groups.metadata();
        record["geometry_logical"] = buttons;
        record["tail_hover"] = json!(kind.tail(groups).1);
        record["esc_focus_returned_to_trigger"] = json!(focus_returned);
        record["active_document"] = json!(active);
        record["source_and_disk_unchanged_on_open_cancel"] = json!(true);
        record["elapsed_ms"] = json!(started.elapsed().as_millis());
        write_json(&out.join(format!("{id}.json")), &record);
        eprintln!("VUX0b2 capture PASS {id} {}×{} {} ms", image.width(), image.height(), record["elapsed_ms"]);
    }
    assert!(i18n::set_language("en"));
}

#[path = "vux2b2_popup_qa.rs"]
mod popup_polish;
