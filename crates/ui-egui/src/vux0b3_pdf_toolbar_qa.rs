//! VUX-0b3 PDF toolbar evidence before VUX-2c. Real local checked PDF
//! adoption, synthetic pointer/AT/keyboard and offscreen raster only. No
//! compiler, trust, native clipboard, network, saved annotation or user data.
//! One-page fixtures only. Optional toolbar control presence/enablement is
//! recorded, not a test of multi-page navigation, thumbnails, invert, build
//! operations or the native compositor. VUX-2c2 strengthens this same matrix
//! with actual menu density/paint and Escape ownership, plus a separate
//! focused typed zoom regression; the original R0 manifest stays historical.

use super::*;
use egui::accesskit::{Action, ActionData, ActionRequest, NodeId, TextPosition, TextSelection, TreeId};

const OLD_MARKER: &str = "PHOTypesetSample";
const NEW_MARKER: &str = "NewPreviewText";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PdfState {
    Empty,
    CompactSelectedZoom,
    WideSelectedFit,
    PendingPrevious,
    CancelledPrevious,
    CompactLog,
    WideZoom,
}

impl PdfState {
    const ALL: [Self; 7] = [
        Self::Empty,
        Self::CompactSelectedZoom,
        Self::WideSelectedFit,
        Self::PendingPrevious,
        Self::CancelledPrevious,
        Self::CompactLog,
        Self::WideZoom,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Empty => "no-pdf-split",
            Self::CompactSelectedZoom => "selected-zoom-split",
            Self::WideSelectedFit => "selected-fit-page-pdf-only",
            Self::PendingPrevious => "pending-previous-split",
            Self::CancelledPrevious => "cancelled-retry-split",
            Self::CompactLog => "compile-log-split",
            Self::WideZoom => "zoom-pdf-only",
        }
    }

    fn wide(self) -> bool {
        matches!(self, Self::WideSelectedFit | Self::WideZoom)
    }
}

fn pdf_fixture(empty: bool) -> Fixture {
    let mut fixture = Fixture::new();
    if empty {
        fs::remove_file(fixture.project.join("main.pdf")).unwrap();
        fixture.before.retain(|(name, _)| name != "main.pdf");
    }
    fixture
}

fn pdf_bytes(marker: &str) -> Vec<u8> {
    super::super::super::synthetic_text_preview_pdf(marker)
}

struct PdfProbe<'a> {
    fixture: &'a Fixture,
    before: BufferSample,
    active: String,
    annotations: Vec<crate::pdf_annotations::PdfAnnotation>,
}

impl<'a> PdfProbe<'a> {
    fn new(fixture: &'a Fixture, app: &PhoTypesetApp) -> Self {
        Self {
            fixture,
            before: BufferSample::new(app),
            active: app.session.active_document().unwrap().relative.clone(),
            annotations: app.pdf.annotations().to_vec(),
        }
    }

    fn unchanged(&self, app: &PhoTypesetApp, expected_pdf: Option<&[u8]>) {
        self.before.assert_same(app);
        assert_eq!(app.session.active_document().unwrap().relative, self.active);
        assert!(app.line_editor.is_some() && !app.editor_mode.is_visual());
        assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
        assert!(app.pending.is_none() && !app.quit_approved);
        assert_eq!(app.pdf.annotations(), self.annotations);
        assert!(app.dialogs.open_dialogs().is_empty(), "PDF viewing must not open a save/annotation dialog");
        assert!(!app.pdf_session_built && app.pdf_freshness != PdfFreshness::UpToDate);
        for (name, bytes) in &self.fixture.before {
            if name != "main.pdf" {
                assert_eq!(fs::read(self.fixture.project.join(name)).unwrap(), *bytes, "{name} changed on disk");
            }
        }
        let path = self.fixture.project.join("main.pdf");
        if let Some(bytes) = expected_pdf {
            assert_eq!(fs::read(path).unwrap(), bytes, "preview navigation changed fixture PDF");
        } else {
            assert!(!path.exists(), "empty preview created a PDF");
        }
        // The existing test-only recovery_directory is rooted in the test
        // process's TMPDIR, and every project root is unique. No annotation
        // file may be created just by toggling the toolbar mode.
        let directory = crate::recovery_directory().unwrap();
        let path = crate::pdf_annotations::path(&directory, app.session.project().unwrap().root());
        assert!(!path.exists());
    }
}

fn ready_pdf(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, marker: &str) {
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut stable = 0;
    let fingerprint = crate::editor::pdf_content_fingerprint(&pdf_bytes(marker));
    for _ in 0..600 {
        step(harness);
        let app = harness.state();
        assert!(app.pdf_load_notice.is_none(), "{}: load notice {:?}", case.name(), app.pdf_load_notice);
        let ready = app.pending_pdf_load.is_none()
            && app.pdf.page_count() == 1
            && app.loaded_pdf_fingerprint.as_deref() == Some(fingerprint.as_str())
            && app.current_pdf_key().is_some()
            && app.pdf_freshness == PdfFreshness::Unverified
            && app.pdf.reading_texture_ready_for_test();
        stable = if ready { stable + 1 } else { 0 };
        if stable >= 6 {
            return;
        }
        assert!(Instant::now() < deadline, "{}: accepted {marker} texture deadline", case.name());
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{}: accepted {marker} texture not settled", case.name());
}

fn exact_viewport(harness: &Harness<'_, PhoTypesetApp>, case: Case) {
    let rect = harness.ctx.viewport_rect();
    assert!((rect.width() - case.width as f32).abs() < 0.001 && (rect.height() - case.height as f32).abs() < 0.001);
    assert_eq!(i18n::language(), case.language);
    assert!((harness.ctx.pixels_per_point() - case.scale()).abs() < 0.001);
    assert_eq!(harness.ctx.global_style().visuals.dark_mode, case.theme == egui::Theme::Dark);
    assert!(crate::window_chrome::active(&harness.ctx));
}

fn logical_rect(rect: egui::Rect) -> Value {
    json!([rect.left(), rect.top(), rect.right(), rect.bottom()])
}

fn action_bounds(harness: &Harness<'_, PhoTypesetApp>, case: Case, role: egui::Role, label: &str, enabled: bool) -> egui::Rect {
    let node = harness.query_by_role_and_label(role, label).unwrap_or_else(|| panic!("{}: missing {role:?} {label:?}", case.name()));
    assert_eq!(!node.accesskit_node().is_disabled(), enabled, "{}: wrong enablement of {label:?}", case.name());
    let rect = node.rect();
    assert_visible_rect(rect, case, label);
    rect
}

fn assert_visible_rect(rect: egui::Rect, case: Case, label: &str) {
    assert!(
        rect.is_finite()
            && rect.width() > 0.0
            && rect.height() > 0.0
            && rect.left() >= -0.5
            && rect.top() >= -0.5
            && rect.right() <= case.width as f32 + 0.5
            && rect.bottom() <= case.height as f32 + 0.5,
        "{}: {label:?} outside viewport {rect:?}",
        case.name()
    );
}

fn visible(harness: &Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

fn zoom_label(harness: &Harness<'_, PhoTypesetApp>) -> String {
    format!("{:.0}%", harness.state().pdf.workspace_view().1 * 100.0)
}

fn toolbar_geometry(harness: &Harness<'_, PhoTypesetApp>, case: Case) -> Value {
    let app = harness.state();
    let mut controls = Vec::new();
    let mut add = |role, label: &str, enabled| {
        let rect = action_bounds(harness, case, role, label, enabled);
        controls.push(json!({"label":label,"enabled":enabled,"role":format!("{role:?}"),"bounds":logical_rect(rect)}));
        rect
    };
    let compile = add(egui::Role::Button, i18n::t(if app.loaded_pdf.is_some() { "Recompile" } else { "Compile" }), true);
    let options = add(egui::Role::Button, i18n::t("Compile options"), true);
    assert!(compile.right() <= options.left() + 0.5);
    if app.right_tab == RightTab::Log {
        let back = add(egui::Role::Button, i18n::t("Back to PDF"), true);
        assert!(options.right() <= back.left() + 0.5);
        absent(harness, egui::Role::Button, i18n::t("Export PDF"));
    } else {
        assert!(app.session.diagnostics().is_empty());
        let log = add(egui::Role::Button, i18n::t("Compile log"), true);
        let export = add(egui::Role::Button, i18n::t("Export PDF"), app.can_export_preview());
        let zoom = add(egui::Role::Button, &zoom_label(harness), true);
        assert!(options.right() <= log.left() + 0.5 && log.right() <= export.left() + 0.5 && export.right() <= zoom.left() + 0.5);
        let mut direct = vec![export];
        for label in ["Copy text", "Annotate PDF", "Annotating PDF", "Invert PDF preview colors", "Previous page", "Next page", "Zoom out", "Zoom in"]
        {
            let label = i18n::t(label);
            if let Some(node) = harness.query_by_role_and_label(egui::Role::Button, label) {
                direct.push(add(egui::Role::Button, label, !node.accesskit_node().is_disabled()));
            }
        }
        if let Some(node) = harness.query_by_role_and_label(egui::Role::TextInput, i18n::t("Page")) {
            direct.push(add(egui::Role::TextInput, i18n::t("Page"), !node.accesskit_node().is_disabled()));
        }
        direct.push(zoom);
        direct.sort_by(|a, b| a.left().total_cmp(&b.left()));
        for pair in direct.windows(2) {
            assert!(pair[0].right() <= pair[1].left() + 0.5, "{}: PDF toolbar overlap {pair:?}", case.name());
        }
    }
    Value::Array(controls)
}

fn zoom_opener_id(harness: &Harness<'_, PhoTypesetApp>) -> egui::Id {
    let label = zoom_label(harness);
    let zoom = harness.get_by_role_and_label(egui::Role::Button, &label);
    let (node, tree) = zoom.accesskit_node().locate();
    assert_eq!(tree, TreeId::ROOT);
    harness
        .ctx
        .memory(|memory| memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == node).map(|candidate| candidate.id))
        .expect("actual registered zoom opener")
}

/// Require both the accessibility report and the live Craft focus owner.
/// The former alone can outlive the popup that held the preceding focus.
fn assert_zoom_focus(harness: &Harness<'_, PhoTypesetApp>, focused: bool) {
    let label = zoom_label(harness);
    let zoom = harness.get_by_role_and_label(egui::Role::Button, &label);
    assert_eq!(zoom.is_focused(), focused, "zoom opener AccessKit focus");
    assert_eq!(pho_ui::runtime::focus::is_focused(&harness.ctx, zoom_opener_id(harness)), focused, "zoom opener live Craft focus");
}

fn zoom_popup_rect(harness: &Harness<'_, PhoTypesetApp>) -> egui::Rect {
    let popup = zoom_opener_id(harness).with("popup");
    assert!(egui::Popup::is_id_open(&harness.ctx, popup));
    harness.ctx.memory(|memory| memory.area_rect(popup)).expect("actual zoom popup Area")
}

fn open_zoom(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, keyboard: bool) {
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    let label = zoom_label(harness);
    bound(harness, case, egui::Role::Button, &label);
    if keyboard {
        harness.get_by_role_and_label(egui::Role::Button, &label).focus();
        frames(harness);
        assert_zoom_focus(harness, true);
        key(harness, egui::Key::Enter);
    } else {
        click(harness, egui::Role::Button, &label);
    }
    assert!(egui::Popup::is_any_open(&harness.ctx));
    assert_zoom_density(harness, case);
}

fn escape_zoom(harness: &mut Harness<'_, PhoTypesetApp>) -> bool {
    key(harness, egui::Key::Escape);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    absent(harness, egui::Role::MenuItem, i18n::t("Fit page"));
    assert_zoom_focus(harness, true);
    true
}

// Actual current menu order. Optional rows may be absent, notably the
// multi-page rows in our one-page fixtures. The order lets re-opened menus
// with retained scroll positions move toward either end, without assuming
// that the Fit Page row (or the last preset) is already visible.
const POPUP_ROWS: &[(egui::Role, &str)] = &[
    (egui::Role::MenuItem, "Zoom in"),
    (egui::Role::MenuItem, "Zoom out"),
    (egui::Role::MenuItem, "Fit width"),
    (egui::Role::MenuItem, "Fit height"),
    (egui::Role::MenuItem, "Fit page"),
    (egui::Role::MenuItem, "Annotate PDF"),
    (egui::Role::MenuItem, "Annotating PDF"),
    (egui::Role::MenuItem, "Copy text"),
    (egui::Role::MenuItemCheckBox, "Page thumbnails"),
    (egui::Role::MenuItemCheckBox, "Invert PDF preview colors"),
    (egui::Role::MenuItem, "Previous page"),
    (egui::Role::MenuItem, "Next page"),
    (egui::Role::MenuItemRadio, "50%"),
    (egui::Role::MenuItemRadio, "75%"),
    (egui::Role::MenuItemRadio, "100%"),
    (egui::Role::MenuItemRadio, "125%"),
    (egui::Role::MenuItemRadio, "150%"),
    (egui::Role::MenuItemRadio, "200%"),
    (egui::Role::MenuItemRadio, "400%"),
];

/// Match a live enabled AccessKit row to the actual widget from the last
/// completed egui pass. Like the M1a regression, require the *interaction*
/// rectangle (which includes the ScrollArea clip), not only AT bounds that
/// happen to lie within the outer window.
fn popup_row_hit(harness: &Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str) -> Option<(egui::Rect, egui::Rect)> {
    let node = harness.query_by_role_and_label(role, label)?;
    if node.accesskit_node().is_disabled() {
        return None;
    }
    let (node_id, tree) = node.accesskit_node().locate();
    assert_eq!(tree, TreeId::ROOT);
    let id = harness
        .ctx
        .memory(|memory| memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == node_id).map(|candidate| candidate.id))?;
    let widget = harness.ctx.widget_rect_last_pass(id)?;
    assert!(widget.enabled && widget.sense.interactive());
    Some((widget.rect, widget.interact_rect))
}

fn fully_hit(bounds: egui::Rect, hit: egui::Rect) -> bool {
    bounds.is_finite()
        && bounds.is_positive()
        && hit.is_finite()
        && hit.is_positive()
        && hit.left() <= bounds.left() + 0.5
        && hit.right() >= bounds.right() - 0.5
        && hit.top() <= bounds.top() + 0.5
        && hit.bottom() >= bounds.bottom() - 0.5
        && hit.contains(bounds.center())
}

/// Inspect emitted text shapes, not just the accessible full name, which
/// could hide visual truncation or an overlap with the shortcut column.
fn painted_menu_text(output: &egui::FullOutput, text: &str, row: egui::Rect) -> Option<egui::Rect> {
    fn find(shape: &egui::Shape, text: &str, row: egui::Rect) -> Option<egui::Rect> {
        match shape {
            egui::Shape::Text(shape) if !shape.galley.elided && shape.galley.text() == text => {
                let bounds = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());
                (bounds.is_positive() && row.expand(0.5).contains_rect(bounds)).then_some(bounds)
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, text, row)),
            _ => None,
        }
    }
    output.shapes.iter().find_map(|clipped| {
        let rect = find(&clipped.shape, text, row)?;
        clipped.clip_rect.expand(0.5).contains_rect(rect).then_some(rect)
    })
}

fn assert_zoom_row_paint(harness: &Harness<'_, PhoTypesetApp>, case: Case, label: &str, row: egui::Rect) {
    assert!((232.0..=290.0).contains(&row.width()), "{}: excessive or clipped zoom row {label:?}: {row:?}", case.name());
    let text =
        painted_menu_text(harness.output(), label, row).unwrap_or_else(|| panic!("{}: missing full painted menu label {label:?}", case.name()));
    for (key, chord) in [("Zoom in", "="), ("Zoom out", "-"), ("Fit width", "0")] {
        if label == i18n::t(key) {
            let shortcut = crate::components::chord(chord);
            let keys = painted_menu_text(harness.output(), &shortcut, row)
                .unwrap_or_else(|| panic!("{}: missing full shortcut {shortcut:?} for {label:?}", case.name()));
            assert!(text.right() + 4.0 <= keys.left(), "{}: menu label and shortcut overlap: {text:?}, {keys:?}", case.name());
        }
    }
}

fn assert_zoom_density(harness: &Harness<'_, PhoTypesetApp>, case: Case) -> f32 {
    let rect = zoom_popup_rect(harness);
    assert_visible_rect(rect, case, "zoom popup");
    assert!((248.0..=310.0).contains(&rect.width()), "{}: unexpectedly sized zoom popup {rect:?}", case.name());
    let mut visible = 0;
    for &(role, key) in POPUP_ROWS {
        let label = i18n::t(key);
        if let Some((row, hit)) = popup_row_hit(harness, role, label)
            && fully_hit(row, hit)
        {
            assert_zoom_row_paint(harness, case, label, row);
            visible += 1;
        }
    }
    assert!(visible > 0, "{}: no fully hit-testable zoom rows", case.name());
    rect.width()
}

/// Genuine pointer wheel in a currently drawn, actually interactive popup row.
/// Scroll in either direction as needed, including after closing at 400% and
/// reopening to choose Fit Page. AT nodes that are clipped or retained but
/// offscreen cannot pass just because their nominal bounds are in the window.
fn reveal_popup(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, role: egui::Role, label: &str) -> egui::Rect {
    reveal_popup_action(harness, case, role, label, true)
}

fn reveal_popup_action(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, role: egui::Role, label: &str, enabled: bool) -> egui::Rect {
    let target = POPUP_ROWS.iter().position(|&(r, key)| r == role && i18n::t(key) == label).expect("known popup action");
    for _ in 0..24 {
        assert!(egui::Popup::is_any_open(&harness.ctx));
        if enabled {
            if let Some((bounds, hit)) = popup_row_hit(harness, role, label)
                && fully_hit(bounds, hit)
            {
                action_bounds(harness, case, role, label, true);
                assert_visible_rect(bounds, case, label);
                assert_zoom_row_paint(harness, case, label, bounds);
                return bounds;
            }
        } else if let Some(node) = harness.query_by_role_and_label(role, label) {
            // Disabled controls have no interactive focus candidate. Verify
            // their actual AT enablement, not a nonexistent hit region.
            assert!(node.accesskit_node().is_disabled());
            let rect = node.rect();
            if rect.is_finite() && rect.is_positive() && harness.ctx.viewport_rect().contains_rect(rect) {
                return action_bounds(harness, case, role, label, false);
            }
        }
        let viewport = harness.ctx.viewport_rect();
        let anchors = POPUP_ROWS
            .iter()
            .enumerate()
            .filter_map(|(index, &(role, key))| {
                let (_, hit) = popup_row_hit(harness, role, i18n::t(key))?;
                let hit = hit.intersect(viewport);
                (index != target && hit.is_finite() && hit.width() > 2.0 && hit.height() > 2.0).then_some((index, hit.center()))
            })
            .collect::<Vec<_>>();
        let (anchor_index, hover) =
            anchors.get(anchors.len() / 2).copied().unwrap_or_else(|| panic!("{}: no actual visible popup hit region for {label:?}", case.name()));
        // Wheel-up reveals preceding rows; wheel-down reveals later rows.
        // Actual target may have no retained focus candidate at this pass.
        let delta = if target < anchor_index { 100.0 } else { -100.0 };
        harness.event(egui::Event::PointerMoved(hover));
        step(harness);
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, delta),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        frames(harness);
    }
    panic!("{}: popup row {label:?} did not become fully hit-testable", case.name());
}

fn pointer_activate(harness: &mut Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str, rect: egui::Rect) {
    let pos = rect.center();
    harness.event(egui::Event::PointerMoved(pos));
    step(harness);
    let (last_bounds, hit) = popup_row_hit(harness, role, label).expect("actual pointer target after hover");
    assert!(fully_hit(last_bounds, hit) && hit.contains(pos) && last_bounds.contains(pos));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        step(harness);
    }
    frames(harness);
}

fn fit_page(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, marker: &str) {
    open_zoom(harness, case, false);
    let label = i18n::t("Fit page");
    reveal_popup(harness, case, egui::Role::MenuItem, label);
    click(harness, egui::Role::MenuItem, label);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    ready_pdf(harness, case, marker);
}

// Use explicit 100% before replacing a PDF. Adding a pending status row
// must not change the old texture's required scale while its worker is paused.
// At this scale the small fixture's real marker is also reachable in the
// retained preview; no fake page geometry or freshness is injected.
fn fixed_100(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, marker: &str) {
    open_zoom(harness, case, false);
    reveal_popup(harness, case, egui::Role::MenuItemRadio, "100%");
    click(harness, egui::Role::MenuItemRadio, "100%");
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    assert!((harness.state().pdf.workspace_view().1 - 1.0).abs() < 0.001);
    ready_pdf(harness, case, marker);
}

fn popup_inventory(harness: &Harness<'_, PhoTypesetApp>, case: Case) -> Value {
    assert!(egui::Popup::is_any_open(&harness.ctx));
    let mut rows = Vec::new();
    for &(role, key) in POPUP_ROWS {
        let label = i18n::t(key);
        if let Some(node) = harness.query_by_role_and_label(role, label) {
            let rect = node.rect();
            let actual_hit = popup_row_hit(harness, role, label);
            // Record both AT bounds and the actual interaction clip, including
            // optional rows that are present but not asserted or activated.
            rows.push(json!({"label":label,"role":format!("{role:?}"),"enabled":!node.accesskit_node().is_disabled(),
                "bounds":logical_rect(rect),"fully_in_viewport":rect.left()>=0.0 && rect.top()>=0.0 && rect.right()<=case.width as f32 && rect.bottom()<=case.height as f32 && rect.is_positive(),
                "widget_bounds":actual_hit.map(|(bounds, _)| logical_rect(bounds)),
                "actual_hit_bounds":actual_hit.map(|(_, hit)| logical_rect(hit)),
                "fully_hit_testable":actual_hit.is_some_and(|(bounds, hit)| fully_hit(bounds,hit)) }));
        }
    }
    Value::Array(rows)
}

fn marker_selection(harness: &Harness<'_, PhoTypesetApp>, case: Case, marker: &str) -> (egui::Event, egui::Rect, NodeId) {
    let label = i18n::tf("Page {page} of {count}", &[("page", "1"), ("count", "1")]);
    let page = harness.get_by_role_and_label(egui::Role::Document, &label);
    let run = page
        .children_recursive()
        .find(|node| {
            let access = node.accesskit_node();
            access.role() == egui::Role::TextRun && access.value().is_some_and(|text| text.replace(' ', "") == marker)
        })
        .expect("real marker TextRun in the actual checked PDF page");
    let rect = run.rect();
    assert_visible_rect(rect, case, marker);
    let compile = bound(harness, case, egui::Role::Button, i18n::t("Recompile"));
    assert!(rect.left() >= compile.left() - 0.5 && rect.top() > compile.bottom());
    let (page_id, page_tree) = page.accesskit_node().locate();
    let (run_id, run_tree) = run.accesskit_node().locate();
    assert_eq!(page_tree, TreeId::ROOT);
    assert_eq!(run_tree, page_tree);
    let length = run.accesskit_node().value().unwrap().chars().count();
    let event = egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::SetTextSelection,
        target_node: page_id,
        target_tree: page_tree,
        data: Some(ActionData::SetTextSelection(TextSelection {
            anchor: TextPosition { node: run_id, character_index: 0 },
            focus: TextPosition { node: run_id, character_index: length },
        })),
    });
    (event, rect, page_id)
}

fn select_marker(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, marker: &str) -> egui::Rect {
    let (event, rect, _) = marker_selection(harness, case, marker);
    harness.event(event);
    frames(harness);
    assert_eq!(harness.state().pdf.selected_text_for_test().expect("actual glyph selection").replace(' ', ""), marker);
    rect
}

fn annotate_route(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, on: bool) {
    let label = i18n::t(if on { "Annotate PDF" } else { "Annotating PDF" });
    if visible(harness, egui::Role::Button, label) {
        bound(harness, case, egui::Role::Button, label);
        click(harness, egui::Role::Button, label);
    } else {
        open_zoom(harness, case, false);
        reveal_popup(harness, case, egui::Role::MenuItem, label);
        click(harness, egui::Role::MenuItem, label);
        assert!(!egui::Popup::is_any_open(&harness.ctx));
    }
    let new_label = i18n::t(if on { "Annotating PDF" } else { "Annotate PDF" });
    if visible(harness, egui::Role::Button, new_label) {
        bound(harness, case, egui::Role::Button, new_label);
    } else {
        open_zoom(harness, case, false);
        reveal_popup(harness, case, egui::Role::MenuItem, new_label);
        escape_zoom(harness);
    }
    assert!(harness.state().pdf.annotations().is_empty());
}

fn copy_route(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, marker: &str) -> bool {
    let label = i18n::t("Copy text");
    let direct = visible(harness, egui::Role::Button, label);
    let role = if direct {
        bound(harness, case, egui::Role::Button, label);
        open_zoom(harness, case, false);
        absent(harness, egui::Role::MenuItem, label);
        absent(harness, egui::Role::MenuItem, i18n::t("Annotate PDF"));
        escape_zoom(harness);
        egui::Role::Button
    } else {
        open_zoom(harness, case, false);
        reveal_popup(harness, case, egui::Role::MenuItem, label);
        egui::Role::MenuItem
    };
    harness.get_by_role_and_label(role, label).click_accesskit();
    let mut copied = Vec::new();
    for _ in 0..6 {
        step(harness);
        for command in &harness.output().platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                copied.push(text.replace(' ', ""));
            }
        }
    }
    // Kittest consumes local egui output only; no operating-system clipboard.
    assert_eq!(copied, [marker.to_owned()]);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    direct
}

fn show_log(harness: &mut Harness<'_, PhoTypesetApp>, case: Case) {
    assert!(harness.state().session.diagnostics().is_empty());
    bound(harness, case, egui::Role::Button, i18n::t("Compile log"));
    harness.get_by_role_and_label(egui::Role::Button, i18n::t("Compile log")).focus();
    frames(harness);
    assert!(harness.get_by_role_and_label(egui::Role::Button, i18n::t("Compile log")).is_focused());
    key(harness, egui::Key::Enter);
    assert!(harness.state().right_tab == RightTab::Log);
    harness.get_by_label(i18n::t("No problems"));
    toolbar_geometry(harness, case);
}

fn assert_empty(harness: &Harness<'_, PhoTypesetApp>, case: Case) {
    let app = harness.state();
    assert!(app.loaded_pdf.is_none() && app.pending_pdf_load.is_none() && app.current_pdf_key().is_none());
    assert!(app.pdf_load_notice.is_none() && app.pdf.page_count() == 0 && app.pdf_freshness == PdfFreshness::Unknown);
    harness.get_by_label(i18n::t("No PDF yet. Compile the project to see the preview."));
    action_bounds(harness, case, egui::Role::Button, i18n::t("Export PDF"), false);
    absent(harness, egui::Role::Button, i18n::t("Copy text"));
    if visible(harness, egui::Role::Button, i18n::t("Annotate PDF")) {
        action_bounds(harness, case, egui::Role::Button, i18n::t("Annotate PDF"), false);
    }
}

fn begin_replacement(harness: &mut Harness<'_, PhoTypesetApp>, fixture: &Fixture, case: Case) -> u64 {
    // F07's genuine paused candidate path, not an injected loading bool.
    fixed_100(harness, case, OLD_MARKER);
    let old = harness.state().pdf.display_generation();
    harness.state().pdf.pause_load_for_test(true);
    let replacement = pdf_bytes(NEW_MARKER);
    // A different byte length deterministically invalidates the old pin even
    // when the fixture's filesystem has coarse timestamp resolution.
    let path = fixture.project.join("main.pdf");
    assert_ne!(fs::metadata(&path).unwrap().len(), replacement.len() as u64);
    fs::write(path, replacement).unwrap();
    harness.state_mut().load_pdf();
    frames(harness);
    let app = harness.state();
    assert!(app.pending_pdf_load.is_some());
    assert_eq!(app.pdf.display_generation(), old);
    assert_previous(harness, case, old);
    harness.get_by_label(i18n::t("Reading PDF…"));
    bound(harness, case, egui::Role::Button, i18n::t("Cancel PDF loading"));
    action_bounds(harness, case, egui::Role::Button, i18n::t("Export PDF"), false);
    if visible(harness, egui::Role::Button, i18n::t("Annotate PDF")) {
        action_bounds(harness, case, egui::Role::Button, i18n::t("Annotate PDF"), false);
    } else {
        open_zoom(harness, case, false);
        reveal_popup_action(harness, case, egui::Role::MenuItem, i18n::t("Annotate PDF"), false);
        escape_zoom(harness);
    }
    old
}

fn assert_previous(harness: &Harness<'_, PhoTypesetApp>, case: Case, old: u64) {
    let app = harness.state();
    assert_eq!(app.pdf.display_generation(), old);
    assert_eq!(app.loaded_pdf_fingerprint.as_deref(), Some(crate::editor::pdf_content_fingerprint(&pdf_bytes(OLD_MARKER)).as_str()));
    assert_eq!(app.pdf.page_count(), 1);
    assert!(app.pdf.reading_texture_ready_for_test(), "{}: previous real texture missing", case.name());
    assert!(app.current_pdf_key().is_none() && app.pdf_freshness == PdfFreshness::Outdated);
    harness.get_by_label(i18n::t("Showing the previous PDF preview."));
}

fn cancel_replacement(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, old: u64) {
    click(harness, egui::Role::Button, i18n::t("Cancel PDF loading"));
    assert!(harness.state().pending_pdf_load.is_none());
    assert_previous(harness, case, old);
    harness.get_by_label(i18n::t("PDF loading cancelled."));
    bound(harness, case, egui::Role::Button, i18n::t("Retry PDF preview"));
}

fn retry_replacement(harness: &mut Harness<'_, PhoTypesetApp>, case: Case, old: u64) {
    // Legacy toolbar may show Export enabled for a retained previous file
    // after Cancel. Its actual guarded command must not open a chooser when
    // the checked file key is absent (never claim it is visually disabled).
    if harness.state().can_export_preview() {
        click(harness, egui::Role::Button, i18n::t("Export PDF"));
        assert!(harness.state().current_pdf_key().is_none());
        assert!(harness.state().dialogs.open_dialogs().is_empty());
    }
    harness.state().pdf.pause_load_for_test(false);
    click(harness, egui::Role::Button, i18n::t("Retry PDF preview"));
    ready_pdf(harness, case, NEW_MARKER);
    assert_ne!(harness.state().pdf.display_generation(), old);
    assert!(harness.state().pdf.selected_text_for_test().is_none());
}

fn controls(case: Case, wide: bool) {
    let fixture = pdf_fixture(true);
    let mut empty = harness(case, &fixture, false);
    frames(&mut empty);
    exact_viewport(&empty, case);
    let probe = PdfProbe::new(&fixture, empty.state());
    assert_empty(&empty, case);
    toolbar_geometry(&empty, case);
    open_zoom(&mut empty, case, true);
    for label in ["Zoom in", "Zoom out", "Fit width", "Fit height", "Fit page"] {
        reveal_popup_action(&mut empty, case, egui::Role::MenuItem, i18n::t(label), false);
    }
    absent(&empty, egui::Role::MenuItemRadio, "400%");
    escape_zoom(&mut empty);
    probe.unchanged(empty.state(), None);
    drop(empty);

    let fixture = pdf_fixture(false);
    let mut h = harness(case, &fixture, false);
    settled(&mut h, case);
    // Exercise the actual second open document too: nothing in the PDF pane
    // may change the active file, inactive text/dirty flags, or revision.
    click(&mut h, egui::Role::TreeItem, "method.tex");
    click(&mut h, egui::Role::TreeItem, "main.tex");
    assert_eq!(h.state().session.documents().len(), 2);
    let probe = PdfProbe::new(&fixture, h.state());
    if wide {
        layout(&mut h, PaneLayout::PdfOnly);
    }
    fit_page(&mut h, case, OLD_MARKER);
    select_marker(&mut h, case, OLD_MARKER);
    toolbar_geometry(&h, case);
    let direct = copy_route(&mut h, case, OLD_MARKER);
    if wide || case.width == 900 {
        assert_eq!(direct, wide, "{}: expected compact overflow versus wide direct Copy", case.name());
    }
    // At 1024 the actual remaining pane width decides direct versus menu;
    // don't infer that boundary only from the outer window width.
    probe.unchanged(h.state(), Some(&pdf_bytes(OLD_MARKER)));
    annotate_route(&mut h, case, true);
    annotate_route(&mut h, case, false);
    probe.unchanged(h.state(), Some(&pdf_bytes(OLD_MARKER)));
    open_zoom(&mut h, case, true);
    let focus_returned = escape_zoom(&mut h);
    open_zoom(&mut h, case, false);
    let tail = reveal_popup(&mut h, case, egui::Role::MenuItemRadio, "400%");
    pointer_activate(&mut h, egui::Role::MenuItemRadio, "400%", tail);
    assert!(!egui::Popup::is_any_open(&h.ctx));
    assert!((h.state().pdf.workspace_view().1 - 4.0).abs() < 0.001);
    // 400% is a scale check, not a claim that the marker is visible at this
    // zoom; VUX0b1 found the wide 400% fit/anchor marker outside the viewport.
    fit_page(&mut h, case, OLD_MARKER);
    marker_selection(&h, case, OLD_MARKER);
    show_log(&mut h, case);
    click(&mut h, egui::Role::Button, i18n::t("Back to PDF"));
    assert!(h.state().right_tab == RightTab::Preview);
    ready_pdf(&mut h, case, OLD_MARKER);
    probe.unchanged(h.state(), Some(&pdf_bytes(OLD_MARKER)));
    drop(h);

    let fixture = pdf_fixture(false);
    let mut h = harness(case, &fixture, false);
    settled(&mut h, case);
    let probe = PdfProbe::new(&fixture, h.state());
    let old = begin_replacement(&mut h, &fixture, case);
    // Old PDF is still readable while loading. No rebuild/trust or stale
    // current authority; used only to check genuine worker transition.
    let old_marker = marker_selection(&h, case, OLD_MARKER);
    h.event(old_marker.0.clone());
    frames(&mut h);
    assert_eq!(h.state().pdf.selected_text_for_test().unwrap().replace(' ', ""), OLD_MARKER);
    copy_route(&mut h, case, OLD_MARKER);
    assert_previous(&h, case, old);
    probe.unchanged(h.state(), Some(&pdf_bytes(NEW_MARKER)));
    cancel_replacement(&mut h, case, old);
    probe.unchanged(h.state(), Some(&pdf_bytes(NEW_MARKER)));
    retry_replacement(&mut h, case, old);
    fit_page(&mut h, case, NEW_MARKER);
    let (_, _, new_page) = marker_selection(&h, case, NEW_MARKER);
    assert_ne!(old_marker.2, new_page);
    h.event(old_marker.0);
    frames(&mut h);
    assert!(h.state().pdf.selected_text_for_test().is_none());
    probe.unchanged(h.state(), Some(&pdf_bytes(NEW_MARKER)));
    eprintln!("VUX0b3 controls PASS {} wide={wide} compact_copy={} esc_focus_return={focus_returned}", case.name(), !direct);
}

#[test]
fn vux0b3_pdf_toolbar_geometry_and_controls() {
    let compact = cases(&COMPACT, &[100, 125, 150]);
    let wide = cases(&[(1920, 1080)], &[100]);
    assert_eq!(compact.len(), 24);
    assert_eq!(wide.len(), 4);
    for case in compact {
        controls(case, false);
    }
    for case in wide {
        controls(case, true);
    }
    assert!(i18n::set_language("en"));
}

fn edit_zoom_field(h: &mut Harness<'_, PhoTypesetApp>, case: Case, text: &str) {
    let label = i18n::t("Zoom percentage");
    action_bounds(h, case, egui::Role::TextInput, label, true);
    h.get_by_role_and_label(egui::Role::TextInput, label).focus();
    frames(h);
    assert!(h.get_by_role_and_label(egui::Role::TextInput, label).is_focused());
    // Actual platform Select All and text input, then the existing field
    // Submit. Do not write the private zoom_input or zoom scale in the test.
    h.key_press_modifiers(
        if cfg!(target_os = "macos") {
            egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND
        } else {
            egui::Modifiers::CTRL | egui::Modifiers::COMMAND
        },
        egui::Key::A,
    );
    frames(h);
    h.event(egui::Event::Text(text.to_owned()));
    frames(h);
    let field = h.get_by_role_and_label(egui::Role::TextInput, label);
    assert!(field.is_focused());
    assert_eq!(field.accesskit_node().value().as_deref(), Some(text));
}

#[test]
fn vux2c2_zoom_field_cancel_and_find_ownership() {
    let matrix = cases(&[(900, 600)], &[150]);
    assert_eq!(matrix.len(), 4);
    for case in matrix {
        let fixture = pdf_fixture(false);
        let mut h = harness(case, &fixture, false);
        settled(&mut h, case);
        let probe = PdfProbe::new(&fixture, h.state());
        let generation = h.state().pdf.display_generation();
        let key_before = h.state().current_pdf_key().unwrap();
        // Open Find through the actual Edit menu. Its separate row must
        // survive precisely the Escape consumed by the zoom popup.
        let edit = i18n::t("Edit");
        h.query_by_role_and_label(egui::Role::Button, edit)
            .or_else(|| h.query_by_role_and_label(egui::Role::MenuItem, edit))
            .expect("Edit menu")
            .click();
        frames(&mut h);
        assert!(egui::Popup::is_any_open(&h.ctx));
        // M1b-1 moved the existing Find route into the real Search child.
        // Use its actual AccessKit identities, as the PR70 Find regression
        // does; never open the search strip by mutating the app directly.
        h.get_by_role_and_label(egui::Role::MenuItem, i18n::t("Search")).click_accesskit();
        frames(&mut h);
        let find_item = h.get_by_role_and_label(egui::Role::MenuItem, i18n::t("Find in PDF…"));
        assert!(!find_item.accesskit_node().is_disabled());
        find_item.click_accesskit();
        frames(&mut h);
        assert!(!egui::Popup::is_any_open(&h.ctx));
        let find = i18n::t("Find in PDF");
        assert!(h.get_by_role_and_label(egui::Role::TextInput, find).is_focused());
        h.event(egui::Event::Text("p".to_owned()));
        frames(&mut h);
        assert_eq!(h.get_by_role_and_label(egui::Role::TextInput, find).accesskit_node().value().as_deref(), Some("p"));

        for (text, scale) in [("125%", 1.25), ("87,5 %", 0.875)] {
            let before = h.state().pdf.workspace_view().1;
            open_zoom(&mut h, case, true);
            edit_zoom_field(&mut h, case, text);
            assert!((h.state().pdf.workspace_view().1 - before).abs() < 0.001);
            key(&mut h, egui::Key::Enter);
            assert!(!egui::Popup::is_any_open(&h.ctx));
            assert!((h.state().pdf.workspace_view().1 - scale).abs() < 0.001);
        }

        open_zoom(&mut h, case, false);
        edit_zoom_field(&mut h, case, "401%");
        key(&mut h, egui::Key::Enter);
        assert!(egui::Popup::is_any_open(&h.ctx));
        h.get_by_label(i18n::t("Enter 25–400%."));
        assert!((h.state().pdf.workspace_view().1 - 0.875).abs() < 0.001);
        edit_zoom_field(&mut h, case, "150%");
        escape_zoom(&mut h);
        assert!((h.state().pdf.workspace_view().1 - 0.875).abs() < 0.001);
        assert_eq!(h.get_by_role_and_label(egui::Role::TextInput, find).accesskit_node().value().as_deref(), Some("p"));

        // The restored opener must actually work. Press Enter immediately,
        // without a second focus request, and require the same popup to open.
        // Escape from its menu row is owned just like Escape from the field.
        // Only the next, separate press closes the existing Find strip.
        key(&mut h, egui::Key::Enter);
        assert!(egui::Popup::is_any_open(&h.ctx));
        assert_zoom_density(&h, case);
        let row = i18n::t("Fit page");
        reveal_popup(&mut h, case, egui::Role::MenuItem, row);
        h.get_by_role_and_label(egui::Role::MenuItem, row).focus();
        frames(&mut h);
        assert!(h.get_by_role_and_label(egui::Role::MenuItem, row).is_focused());
        escape_zoom(&mut h);
        assert_eq!(h.get_by_role_and_label(egui::Role::TextInput, find).accesskit_node().value().as_deref(), Some("p"));
        key(&mut h, egui::Key::Escape);
        absent(&h, egui::Role::TextInput, find);
        absent(&h, egui::Role::Button, i18n::t("Close PDF search"));

        // Clicking outside is not Escape, and must not steal the click or
        // restore focus to the zoom button. The active tab is unchanged.
        open_zoom(&mut h, case, true);
        let area = zoom_popup_rect(&h);
        let tab = h.get_by_role_and_label(egui::Role::Tab, "main.tex");
        assert!(!area.contains(tab.rect().center()), "outside-click target must lie outside the actual popup Area");
        tab.click();
        frames(&mut h);
        assert!(!egui::Popup::is_any_open(&h.ctx));
        assert_zoom_focus(&h, false);
        ready_pdf(&mut h, case, OLD_MARKER);
        assert_eq!(h.state().pdf.display_generation(), generation);
        assert_eq!(h.state().current_pdf_key(), Some(key_before));
        probe.unchanged(h.state(), Some(&pdf_bytes(OLD_MARKER)));
        eprintln!("VUX2c2 actual typed zoom / cancellation PASS {}", case.name());
    }
    assert!(i18n::set_language("en"));
}

fn picture_case(state: PdfState, case: Case) -> String {
    format!("{}-{}", state.name(), case.name())
}

fn metadata(state: PdfState, case: Case) -> Value {
    let mut data = case.metadata();
    data["case"] = json!(picture_case(state, case));
    data["state"] = json!(state.name());
    data
}

fn private_pdf_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX0B3_PDF_PICTURES").expect("fresh private ignored target/vux0b3-pdf-* directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let info = fs::symlink_metadata(&out).unwrap();
    assert!(info.is_dir(), "output directory must not be a symlink");
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux0b3-pdf-"));
    assert!(fs::read_dir(&out).unwrap().next().is_none());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(info.permissions().mode() & 0o077, 0);
    }
    out
}

#[test]
#[ignore = "writes matched real PDF toolbar rasters only to fresh private ignored output"]
fn vux0b3_pdf_toolbar_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_pdf_output();
    let mut matrix = Vec::new();
    for state in PdfState::ALL {
        let size = if state.wide() { (1920, 1080) } else { (900, 600) };
        matrix.extend(cases(&[size], &[100]).into_iter().map(|case| (state, case)));
    }
    matrix.extend(cases(&[(900, 600)], &[125, 150]).into_iter().map(|case| (PdfState::CompactSelectedZoom, case)));
    assert_eq!(matrix.len(), 36);
    write_json(&out.join("plan.json"), &json!(matrix.iter().map(|&(state, case)| metadata(state, case)).collect::<Vec<_>>()));
    let old_pdf = pdf_bytes(OLD_MARKER);
    let new_pdf = pdf_bytes(NEW_MARKER);
    write_bytes(&out.join("fixture-old.pdf"), &old_pdf);
    write_bytes(&out.join("fixture-new.pdf"), &new_pdf);
    let _gpu = crate::snapshots::gpu_lock();
    for (state, case) in matrix {
        let started = Instant::now();
        let fixture = pdf_fixture(state == PdfState::Empty);
        let mut h = harness(case, &fixture, true);
        let probe = PdfProbe::new(&fixture, h.state());
        if state == PdfState::Empty {
            frames(&mut h);
            assert_empty(&h, case);
        } else {
            settled(&mut h, case);
        }
        exact_viewport(&h, case);
        if state.wide() {
            layout(&mut h, PaneLayout::PdfOnly);
        }
        let mut marker = None;
        let mut old_generation = None;
        let mut popup = false;
        match state {
            PdfState::Empty => {}
            PdfState::CompactSelectedZoom | PdfState::WideSelectedFit | PdfState::WideZoom => {
                fit_page(&mut h, case, OLD_MARKER);
                let rect =
                    if state == PdfState::WideZoom { marker_selection(&h, case, OLD_MARKER).1 } else { select_marker(&mut h, case, OLD_MARKER) };
                marker = Some(logical_rect(rect));
                if state == PdfState::CompactSelectedZoom {
                    absent(&h, egui::Role::Button, i18n::t("Copy text"));
                    open_zoom(&mut h, case, false);
                    reveal_popup(&mut h, case, egui::Role::MenuItem, i18n::t("Copy text"));
                    popup = true;
                } else if state == PdfState::WideZoom {
                    open_zoom(&mut h, case, false);
                    popup = true;
                } else {
                    bound(&h, case, egui::Role::Button, i18n::t("Copy text"));
                    bound(&h, case, egui::Role::Button, i18n::t("Annotate PDF"));
                }
            }
            PdfState::PendingPrevious | PdfState::CancelledPrevious => {
                let old = begin_replacement(&mut h, &fixture, case);
                old_generation = Some(old);
                if state == PdfState::CancelledPrevious {
                    cancel_replacement(&mut h, case, old);
                }
            }
            PdfState::CompactLog => show_log(&mut h, case),
        }
        let expected_pdf = match state {
            PdfState::Empty => None,
            PdfState::PendingPrevious | PdfState::CancelledPrevious => Some(new_pdf.as_slice()),
            _ => Some(old_pdf.as_slice()),
        };
        probe.unchanged(h.state(), expected_pdf);
        let geometry = toolbar_geometry(&h, case);
        let image = crate::snapshots::render(&mut h).expect("VUX-0b3 requires actual renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        let id = picture_case(state, case);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{id}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        let app = h.state();
        let view = app.pdf.workspace_view();
        let mut record = metadata(state, case);
        record["code_backend"] = json!("LineEditor (production default)");
        record["layout"] = json!(if state.wide() { "PDF only" } else { "Split" });
        record["active_document"] = json!(probe.active);
        record["toolbar_geometry_logical"] = geometry;
        record["marker_bounds_before_popup_logical"] = json!(marker);
        record["selected_text"] = json!(app.pdf.selected_text_for_test());
        record["pdf_freshness"] = json!(format!("{:?}", app.pdf_freshness));
        record["page_count"] = json!(app.pdf.page_count());
        record["page"] = json!(view.0);
        record["zoom"] = json!(view.1);
        record["fit_width_flag"] = json!(view.2);
        record["accepted_fingerprint"] = json!(app.loaded_pdf_fingerprint);
        record["display_generation"] = json!(app.pdf.display_generation());
        record["old_generation"] = json!(old_generation);
        record["pending_candidate"] = json!(app.pending_pdf_load.is_some());
        record["current_key"] = json!(app.current_pdf_key().is_some());
        record["accepted_texture_ready"] = json!(app.pdf.reading_texture_ready_for_test());
        record["notice"] = json!(app.pdf_load_notice);
        record["export_button_enabled"] = json!(app.can_export_preview());
        record["zoom_popup_open"] = json!(popup);
        if popup {
            record["zoom_popup_width_logical"] = json!(assert_zoom_density(&h, case));
            record["zoom_popup_rows"] = popup_inventory(&h, case);
            record["esc_focus_returned_to_trigger"] = json!(escape_zoom(&mut h));
        }
        if state == PdfState::CompactLog {
            click(&mut h, egui::Role::Button, i18n::t("Back to PDF"));
            ready_pdf(&mut h, case, OLD_MARKER);
        }
        if let Some(old) = old_generation {
            if state == PdfState::PendingPrevious {
                cancel_replacement(&mut h, case, old);
            }
            retry_replacement(&mut h, case, old);
        }
        probe.unchanged(h.state(), expected_pdf);
        record["source_and_disk_invariants"] = json!(true);
        record["elapsed_ms"] = json!(started.elapsed().as_millis());
        write_json(&out.join(format!("{id}.json")), &record);
        eprintln!("VUX0b3 capture PASS {id} {}×{} {} ms", image.width(), image.height(), record["elapsed_ms"]);
    }
    assert!(i18n::set_language("en"));
}
