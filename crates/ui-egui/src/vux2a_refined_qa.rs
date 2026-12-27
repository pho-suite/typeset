//! VUX-2a refined rule checks: preserve the existing rounded, separated workspace panes.
//! No source save, native window, compiler, network, or golden image update.
use super::*;
use egui::{Pos2, Rect, Vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable as _},
};
use std::time::{Duration, Instant};

struct Fixture {
    project: tempfile::TempDir,
    recovery: tempfile::TempDir,
    before: Vec<(&'static str, Vec<u8>)>,
}

impl Fixture {
    fn new() -> Self {
        let project = super::workspace_qa_fixture(false);
        std::fs::write(project.path().join("main.pdf"), super::synthetic_text_preview_pdf("PHOTypesetSample")).unwrap();
        let before = ["main.tex", "pho-typeset.toml", "sections/method.tex", "main.pdf"]
            .into_iter()
            .map(|name| (name, std::fs::read(project.path().join(name)).unwrap()))
            .collect();
        Self { project, recovery: tempfile::tempdir().unwrap(), before }
    }

    fn app(&self) -> PhoTypesetApp {
        let mut app = PhoTypesetApp::empty();
        app.session = Session::with_recovery(self.recovery.path().into());
        app.line_editor = Some(line_editor::LineEditor::default());
        app.autosave = false;
        app.build_on_save = false;
        assert!(app.open_project(self.project.path().into(), None, false));
        app.screen = Screen::Editor;
        app.pane_layout = PaneLayout::Split;
        app.editor_mode = EditorMode::Source;
        app.toast = None;
        // No wall-clock outline debounce or compiler dependence.
        let outline = app.session.execute("project.outline", &serde_json::json!({})).unwrap();
        app.outline = serde_json::from_value(outline["entries"].clone()).unwrap();
        app.outline_revision = Some(app.session.revision());
        app
    }

    fn unchanged(&self, app: &PhoTypesetApp) {
        assert!(!app.autosave && !app.build_on_save && !app.build_trusted);
        assert!(!app.session.status().is_running());
        for (name, bytes) in &self.before {
            assert_eq!(std::fs::read(self.project.path().join(name)).unwrap(), *bytes, "changed fixture {name}");
        }
    }
}

fn harness(fixture: &Fixture, size: Vec2, scale: f32, appearance: egui::Theme, language: &str) -> Harness<'static, PhoTypesetApp> {
    assert!(i18n::set_language(language));
    let ctx = crate::snapshots::context();
    crate::window_chrome::configure_for_test(&ctx, true, false);
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = Harness::builder()
        .with_context(ctx)
        .with_size(size)
        .with_theme(appearance)
        .with_pixels_per_point(scale)
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, app: &mut PhoTypesetApp| {
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
            },
            fixture.app(),
        );
    let viewport = harness.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
    viewport.native_pixels_per_point = Some(scale);
    viewport.maximized = Some(false);
    viewport.minimized = Some(false);
    viewport.fullscreen = Some(false);
    viewport.focused = Some(true);
    viewport.monitor_size = Some(vec2(2560.0, 1440.0));
    harness
}

fn step(harness: &mut Harness<'_, PhoTypesetApp>) {
    crate::fonts::pho_input(&harness.ctx);
    harness.step();
}

fn settle(harness: &mut Harness<'_, PhoTypesetApp>) {
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut ready = 0;
    for _ in 0..600 {
        step(harness);
        let app = harness.state();
        assert!(app.pdf_load_notice.is_none(), "PDF notice {:?}", app.pdf_load_notice);
        if app.pdf.page_count() == 1 && app.pending_pdf_load.is_none() && app.pdf.reading_texture_ready_for_test() {
            ready += 1;
            if ready >= 6 {
                return;
            }
        } else {
            ready = 0;
        }
        assert!(Instant::now() < deadline, "synthetic PDF texture readiness deadline");
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("synthetic PDF did not settle");
}

fn advance(harness: &mut Harness<'_, PhoTypesetApp>) {
    for _ in 0..24 {
        step(harness);
    }
}

fn rect(harness: &Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str) -> Rect {
    let node = harness.get_by_role_and_label(role, label);
    let rect = node.rect();
    let viewport = harness.ctx.viewport_rect();
    assert!(!node.accesskit_node().is_disabled(), "{label}: disabled");
    assert!(rect.is_finite() && rect.is_positive() && viewport.expand(0.5).contains_rect(rect), "{label}: {rect:?}");
    rect
}

// Help also names a top menu; the footer control is the one at the
// bottom of the rail, not a guessed label from another region.
fn footer_rect(harness: &Harness<'_, PhoTypesetApp>, label: &str) -> Rect {
    let viewport = harness.ctx.viewport_rect();
    let mut matches = harness.query_all_by_role_and_label(egui::Role::Button, label).filter(|node| node.rect().center().y > viewport.center().y);
    let node = matches.next().unwrap_or_else(|| panic!("missing rail footer {label}"));
    assert!(matches.next().is_none() && !node.accesskit_node().is_disabled());
    let rect = node.rect();
    assert!(rect.is_positive() && viewport.expand(0.5).contains_rect(rect));
    rect
}

#[derive(Clone, Copy)]
struct Line {
    a: Pos2,
    b: Pos2,
    clip: Rect,
}

fn rules(harness: &Harness<'_, PhoTypesetApp>, color: egui::Color32) -> Vec<Line> {
    fn visit(shape: &egui::Shape, clip: Rect, color: egui::Color32, out: &mut Vec<Line>) {
        match shape {
            egui::Shape::LineSegment { points, stroke } if stroke.color == color && (stroke.width - 1.0).abs() < 0.01 => {
                out.push(Line { a: points[0], b: points[1], clip });
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, clip, color, out);
                }
            }
            _ => {}
        }
    }
    let mut lines = Vec::new();
    for shape in &harness.output().shapes {
        visit(&shape.shape, shape.clip_rect, color, &mut lines);
    }
    lines
}

#[derive(Clone, Copy)]
struct Panes {
    rail: Rect,
    side: Rect,
    editor: Rect,
    pdf: Rect,
}

fn near(a: f32, b: f32, within: f32) -> bool {
    (a - b).abs() <= within
}

fn body(harness: &Harness<'_, PhoTypesetApp>, fill: egui::Color32, anchor: Pos2, corners: egui::CornerRadius) -> Rect {
    let viewport = harness.ctx.viewport_rect();
    let rects = theme::painted_rects(&harness.output().shapes);
    let shape = rects
        .into_iter()
        .filter(|shape| shape.fill == fill && shape.rect.height() > viewport.height() / 2.0 && shape.rect.contains(anchor))
        .max_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
        .unwrap_or_else(|| panic!("no pane fill at {anchor:?}"));
    assert_eq!(shape.corner_radius, corners, "preserve exact existing rounded workspace pane");
    shape.rect
}

fn full_rule(lines: &[Line], pane: Rect, y: f32, budget: f32) -> f32 {
    let matches: Vec<_> = lines
        .iter()
        .filter(|line| {
            near(line.a.y, line.b.y, 0.01)
                && near(line.a.y, y, budget)
                && near(line.a.x.min(line.b.x), pane.left(), 1.0)
                && near(line.a.x.max(line.b.x), pane.right(), 1.0)
        })
        .collect();
    assert_eq!(matches.len(), 1, "one full-width rule near {y} in {pane:?}");
    let line = matches[0];
    assert!(line.clip.expand(0.5).contains(line.a) && line.clip.expand(0.5).contains(line.b), "pane rule clipped");
    line.a.y
}

fn assert_chrome(harness: &Harness<'_, PhoTypesetApp>) -> Panes {
    let tokens = theme::tokens_ctx(&harness.ctx);
    let rail_tab = rect(harness, egui::Role::Tab, i18n::t("File tree"));
    let hide = rect(harness, egui::Role::Button, i18n::t("Hide panel"));
    let tab = rect(harness, egui::Role::Tab, "main.tex");
    let compile = rect(harness, egui::Role::Button, i18n::t("Recompile"));
    let options = rect(harness, egui::Role::Button, i18n::t("Compile options"));
    let code = rect(harness, egui::Role::RadioButton, i18n::t("Code"));
    let visual = rect(harness, egui::Role::RadioButton, i18n::t("Visual"));
    let anchor = if harness.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).is_some() {
        "More editor toolbar items"
    } else {
        "Table"
    };
    let more = rect(harness, egui::Role::Button, i18n::t(anchor));
    let footer_settings = footer_rect(harness, i18n::t("Settings"));
    let footer_help = footer_rect(harness, i18n::t("Help"));
    let outline = rect(harness, egui::Role::TreeItem, i18n::t("File outline"));
    // Preserve the actual preceding visual treatment: neutral rail, distinct
    // file surface, rounded outer corners and the original split gaps.
    assert_eq!(theme::radius::PANE, 6.0);
    let round = theme::radius::PANE as u8;
    let full = egui::CornerRadius::same(round);
    assert_ne!(tokens.rail, tokens.surface, "distinct rail/sidebar fills");
    let panes = Panes {
        rail: body(harness, tokens.rail, rail_tab.center(), egui::CornerRadius { nw: round, sw: round, ne: 0, se: 0 }),
        side: body(harness, tokens.surface, hide.center(), egui::CornerRadius { nw: 0, sw: 0, ne: round, se: round }),
        editor: body(harness, tokens.surface, tab.center(), full),
        pdf: body(harness, tokens.canvas, compile.center(), full),
    };
    for (left, right, gap) in
        [(panes.rail, panes.side, 0.0), (panes.side, panes.editor, theme::size::UNIT), (panes.editor, panes.pdf, theme::size::UNIT)]
    {
        assert!(near(right.left() - left.right(), gap, 1.0), "pane gap {left:?}, {right:?}");
        assert!(near(left.top(), right.top(), 0.5) && near(left.bottom(), right.bottom(), 0.5), "aligned pane extents");
    }
    for item in [rail_tab, footer_settings, footer_help] {
        assert!(near(item.width(), theme::size::RAIL_BUTTON, 0.5) && near(item.height(), theme::size::RAIL_BUTTON, 0.5));
        assert!(panes.rail.expand(0.5).contains_rect(item));
    }
    assert!(near(rail_tab.top() - panes.rail.top(), theme::size::PAD, 0.5), "retain eight-point rail top inset");
    assert!(footer_settings.bottom() <= footer_help.top() + 0.5);
    assert!(rail_tab.bottom() <= footer_settings.top());
    for (left, right) in [(compile, options), (code, visual), (more, code)] {
        assert!(!left.intersect(right).is_positive(), "toolbar controls overlap");
    }
    assert!(harness.get_by_role_and_label(egui::Role::Tab, "main.tex").accesskit_node().is_selected() == Some(true));
    assert!(harness.get_by_role_and_label(egui::Role::Tab, i18n::t("File tree")).accesskit_node().is_selected() == Some(true));

    let lines = rules(harness, tokens.separator);
    let headers = [panes.side, panes.editor, panes.pdf].map(|pane| full_rule(&lines, pane, pane.top() + theme::size::TAB_BAR, 2.0));
    assert!(headers.iter().copied().fold(f32::NEG_INFINITY, f32::max) - headers.iter().copied().fold(f32::INFINITY, f32::min) <= 2.0);
    full_rule(&lines, panes.side, outline.top(), 8.0);
    let seam = lines
        .iter()
        .filter(|line| {
            near(line.a.x, line.b.x, 0.01)
                && near(line.a.x, panes.side.left() + 0.5, 1.0)
                && near(line.a.y.min(line.b.y), panes.side.top(), 1.0)
                && near(line.a.y.max(line.b.y), panes.side.bottom(), 1.0)
        })
        .count();
    assert_eq!(seam, 0, "keep the existing distinct fills, no new rail/sidebar boundary");
    for (left, right) in [(panes.side, panes.editor), (panes.editor, panes.pdf)] {
        assert!(
            !lines.iter().any(|line| near(line.a.x, line.b.x, 0.01)
                && line.a.x > left.right() + 0.1
                && line.a.x < right.left() - 0.1
                && (line.a.y - line.b.y).abs() > left.height() / 2.0),
            "no duplicate full-height boundary in a four-point resize gap"
        );
    }
    let rects = theme::painted_rects(&harness.output().shapes);
    assert!(
        rects.iter().any(|shape| {
            shape.fill == tokens.surface
                && shape.corner_radius == (egui::CornerRadius { nw: round, ne: round, sw: 0, se: 0 })
                && near(shape.rect.top(), panes.pdf.top(), 0.5)
                && near(shape.rect.left(), panes.pdf.left(), 0.5)
                && near(shape.rect.right(), panes.pdf.right(), 0.5)
                && shape.rect.contains_rect(compile)
        }),
        "retain the PDF header's actual rounded top corners"
    );
    panes
}

/// Verify actual paint geometry and named nodes; the independently committed
/// VUX-0a fixture/capture test remains unchanged and runs alongside these cases.
#[test]
fn vux2a_refined_preserves_rounded_workspace_and_aligns_rules_matrix() {
    for (width, height) in [(900.0, 600.0), (1024.0, 768.0), (1366.0, 768.0), (1920.0, 1080.0)] {
        let scales: &[f32] = if width <= 1024.0 { &[1.0, 1.25, 1.5] } else { &[1.0] };
        for &scale in scales {
            for language in ["en", "vi"] {
                for appearance in [egui::Theme::Light, egui::Theme::Dark] {
                    let fixture = Fixture::new();
                    let mut harness = harness(&fixture, vec2(width, height), scale, appearance, language);
                    let revision = harness.state().session.revision();
                    settle(&mut harness);
                    assert!(near(harness.ctx.viewport_rect().width(), width, 0.01));
                    assert!(near(harness.ctx.viewport_rect().height(), height, 0.01));
                    assert_eq!(harness.ctx.pixels_per_point(), scale);
                    assert_eq!(harness.ctx.global_style().visuals.dark_mode, appearance == egui::Theme::Dark);
                    assert_eq!(i18n::language(), language);
                    assert!(crate::window_chrome::active(&harness.ctx));
                    let panes = assert_chrome(&harness);
                    if width >= 1366.0 {
                        assert!(near(panes.side.width(), theme::size::SIDE_PANEL, 1.0));
                    }
                    assert_eq!(harness.state().session.revision(), revision);
                    assert!(!harness.state().session.active_document().unwrap().dirty);
                    assert_eq!(harness.state().pdf_freshness, PdfFreshness::Unverified);
                    fixture.unchanged(harness.state());
                    eprintln!("VUX2a refined PASS {width}x{height} {language} {appearance:?} {scale}");
                }
            }
        }
    }
    assert!(i18n::set_language("en"));
}

fn click(harness: &mut Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str) {
    harness.get_by_role_and_label(role, label).click_accesskit();
    advance(harness);
}

fn escape(harness: &mut Harness<'_, PhoTypesetApp>) {
    harness.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    advance(harness);
}

fn drag(harness: &mut Harness<'_, PhoTypesetApp>, start: Pos2, end: Pos2) {
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    harness.event(egui::Event::PointerMoved(start));
    harness.event(button(start, true));
    step(harness);
    harness.event(egui::Event::PointerMoved(end));
    step(harness);
    harness.event(button(end, false));
    advance(harness);
}

/// Exercise the actual rail, both splitters, tree/outline, tab and modal
/// handlers after the paint-only rule change, with no file save or trust change.
#[test]
fn vux2a_refined_keeps_resize_collapse_and_editor_interactions() {
    for (language, appearance) in [("en", egui::Theme::Light), ("vi", egui::Theme::Dark)] {
        let fixture = Fixture::new();
        let mut harness = harness(&fixture, vec2(1366.0, 768.0), 1.0, appearance, language);
        settle(&mut harness);
        let panes = assert_chrome(&harness);
        let preferred = harness.state().workspace_panels;
        let start = pos2(panes.side.right(), panes.side.top() + panes.side.height() * 0.35);
        drag(&mut harness, start, start + vec2(32.0, 0.0));
        let panes = assert_chrome(&harness);
        assert!(near(harness.state().workspace_panels[0], preferred[0] + 32.0, 2.0));
        let start = pos2(panes.pdf.left(), panes.pdf.top() + panes.pdf.height() * 0.35);
        drag(&mut harness, start, start - vec2(24.0, 0.0));
        assert!(near(harness.state().workspace_panels[1], preferred[1] + 24.0, 2.0));
        let preferred = harness.state().workspace_panels;
        let wide = assert_chrome(&harness);
        // A constrained viewport does not overwrite the saved user widths.
        harness.set_size(vec2(900.0, 600.0));
        advance(&mut harness);
        assert!(assert_chrome(&harness).side.width() < wide.side.width());
        assert_eq!(harness.state().workspace_panels, preferred);
        click(&mut harness, egui::Role::Button, i18n::t("Hide panel"));
        assert!(!harness.state().show_left);
        assert!(harness.query_by_role_and_label(egui::Role::Button, i18n::t("Hide panel")).is_none());
        let rail = rect(&harness, egui::Role::Tab, i18n::t("File tree"));
        let tokens = theme::tokens_ctx(&harness.ctx);
        let rail_pane = body(&harness, tokens.rail, rail.center(), egui::CornerRadius::same(theme::radius::PANE as u8));
        assert!(
            !rules(&harness, tokens.separator).iter().any(|line| {
                near(line.a.x, line.b.x, 0.01)
                    && near(line.a.x, rail_pane.right() + 0.5, 1.0)
                    && (line.a.y - line.b.y).abs() > rail_pane.height() / 2.0
            }),
            "no phantom sidebar seam while hidden"
        );
        footer_rect(&harness, i18n::t("Help"));
        footer_rect(&harness, i18n::t("Settings"));
        click(&mut harness, egui::Role::Tab, i18n::t("File tree"));
        assert!(harness.state().show_left && harness.state().side_tab == SideTab::Files);
        harness.set_size(vec2(1366.0, 768.0));
        advance(&mut harness);
        let restored = assert_chrome(&harness);
        assert_eq!(harness.state().workspace_panels, preferred);
        assert!(near(restored.side.width(), wide.side.width(), 1.0) && near(restored.pdf.width(), wide.pdf.width(), 1.0));

        // The existing tree and outline disclosure IDs and AT roles survive.
        rect(&harness, egui::Role::ListItem, "Welcome");
        click(&mut harness, egui::Role::TreeItem, i18n::t("File outline"));
        assert!(harness.query_by_role_and_label(egui::Role::ListItem, "Welcome").is_none());
        click(&mut harness, egui::Role::TreeItem, i18n::t("File outline"));
        rect(&harness, egui::Role::ListItem, "Welcome");
        click(&mut harness, egui::Role::TreeItem, "sections");
        assert!(harness.query_by_role_and_label(egui::Role::TreeItem, "method.tex").is_none());
        click(&mut harness, egui::Role::TreeItem, "sections");
        click(&mut harness, egui::Role::TreeItem, "method.tex");
        assert_eq!(harness.state().session.active_document().unwrap().relative, "sections/method.tex");
        let doc = harness.state().session.active_document().unwrap();
        let clean = doc.text.clone();
        let revision = harness.state().session.revision();
        let action = i18n::tf("Actions for {file}", &[("file", "method.tex")]);
        click(&mut harness, egui::Role::Button, &action);
        assert!(egui::Popup::is_any_open(&harness.ctx));
        escape(&mut harness);
        assert!(!egui::Popup::is_any_open(&harness.ctx));

        // Mode changes and the actual More popup do not edit the source.
        click(&mut harness, egui::Role::RadioButton, i18n::t("Visual"));
        assert!(harness.state().editor_mode.is_visual());
        click(&mut harness, egui::Role::RadioButton, i18n::t("Code"));
        assert_eq!(harness.state().editor_mode, EditorMode::Source);
        click(&mut harness, egui::Role::Button, i18n::t("More editor toolbar items"));
        assert!(egui::Popup::is_any_open(&harness.ctx));
        escape(&mut harness);
        assert_eq!(harness.state().session.active_document().unwrap().text, clean);
        assert!(!harness.state().session.active_document().unwrap().dirty);
        assert_eq!(harness.state().session.revision(), revision);

        // An intentional unsaved buffer edit makes a dirty tab. Its real
        // close target still opens the guarded modal; Cancel keeps the draft.
        harness.state_mut().session.execute("file.insert", &serde_json::json!({"offset": 0, "text": "% draft\n"})).unwrap();
        advance(&mut harness);
        let dirty = harness.state().session.active_document().unwrap().text.clone();
        let revision = harness.state().session.revision();
        rect(&harness, egui::Role::Tab, "sections/method.tex *");
        let close = i18n::tf("Close {file}", &[("file", "sections/method.tex")]);
        click(&mut harness, egui::Role::Button, &close);
        assert!(matches!(harness.state().pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::Release(Release::CloseTab(_)))));
        click(&mut harness, egui::Role::Button, i18n::t("Cancel"));
        assert!(harness.state().pending.is_none());
        let doc = harness.state().session.active_document().unwrap();
        assert!(doc.dirty && doc.text == dirty);
        assert_eq!(harness.state().session.revision(), revision);
        assert_eq!(harness.state().workspace_panels, preferred);
        fixture.unchanged(harness.state());
    }
    assert!(i18n::set_language("en"));
}
