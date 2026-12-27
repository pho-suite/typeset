//! VUX-0a synthetic workspace evidence. No OS window, external compiler, provider,
//! actual user project, or golden snapshot update is involved.

use super::*;
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable as _},
};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const SOURCES: [&str; 3] = ["main.tex", "pho-typeset.toml", "sections/method.tex"];
const COMPACT: [(u32, u32); 2] = [(900, 600), (1024, 768)];
const SIZES: [(u32, u32); 4] = [(900, 600), (1024, 768), (1366, 768), (1920, 1080)];

#[derive(Clone, Copy)]
struct Case {
    width: u32,
    height: u32,
    percent: u32,
    language: &'static str,
    theme: egui::Theme,
}

impl Case {
    fn scale(self) -> f32 {
        self.percent as f32 / 100.0
    }

    fn theme_name(self) -> &'static str {
        match self.theme {
            egui::Theme::Light => "light",
            egui::Theme::Dark => "dark",
        }
    }

    fn name(self) -> String {
        format!("workspace-{}x{}-{}-{}-{}", self.width, self.height, self.language, self.theme_name(), self.percent)
    }

    fn metadata(self) -> Value {
        json!({
            "case": self.name(),
            "logical": [self.width, self.height],
            "physical": [self.width * self.percent / 100, self.height * self.percent / 100],
            "locale": self.language,
            "theme": self.theme_name(),
            "scale_percent": self.percent,
        })
    }
}

fn cases(sizes: &[(u32, u32)], scales: &[u32]) -> Vec<Case> {
    let mut all = Vec::new();
    for &(width, height) in sizes {
        for &percent in scales {
            for language in ["en", "vi"] {
                for theme in [egui::Theme::Light, egui::Theme::Dark] {
                    all.push(Case { width, height, percent, language, theme });
                }
            }
        }
    }
    all
}

struct Fixture {
    project: PathBuf,
    root: tempfile::TempDir,
    before: Vec<(String, Vec<u8>)>,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("synthetic-workspace");
        fs::create_dir_all(project.join("sections")).unwrap();
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello");
        let mut before = Vec::new();
        for name in SOURCES {
            let bytes = fs::read(checkout.join(name)).unwrap();
            fs::write(project.join(name), &bytes).unwrap();
            before.push((name.to_owned(), bytes));
        }
        // Real locally generated text PDF, no persisted/compiled user artifact.
        let pdf = super::synthetic_text_preview_pdf("PHOTypesetSample");
        fs::write(project.join("main.pdf"), &pdf).unwrap();
        before.push(("main.pdf".into(), pdf));
        Self { project, root, before }
    }

    fn app(&self) -> PhoTypesetApp {
        let mut app = PhoTypesetApp::empty();
        // Match the production constructor: Code uses LineEditor by default,
        // not the optional --text-edit fallback in an empty test app.
        app.line_editor = Some(line_editor::LineEditor::default());
        app.session = Session::with_recovery(self.root.path().join("recovery"));
        app.autosave = false;
        app.build_on_save = false;
        assert!(app.open_project(self.project.clone(), None, false));
        app.screen = Screen::Editor;
        app.pane_layout = PaneLayout::Split;
        app.editor_mode = EditorMode::Source;
        app.toast = None;
        app.load_pdf();
        // Prevent wall-clock-dependent outline debounce from changing the evidence.
        let outline = app.session.execute("project.outline", &json!({})).unwrap();
        app.outline = serde_json::from_value(outline["entries"].clone()).unwrap();
        app.outline_revision = Some(app.session.revision());
        app
    }

    fn assert_unchanged(&self, app: &PhoTypesetApp, revision: u64) {
        assert!(app.line_editor.is_some() && !app.editor_mode.is_visual());
        assert!(!app.build_trusted && !app.autosave && !app.build_on_save);
        assert!(!app.session.status().is_running());
        let document = app.session.active_document().unwrap();
        assert!(!document.dirty);
        assert_eq!(document.relative, "main.tex");
        assert_eq!(document.text.as_bytes(), self.before[0].1.as_slice());
        assert_eq!(app.session.revision(), revision);
        assert!(app.pending_pdf_load.is_none() && app.current_pdf_key().is_some());
        assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
        assert_eq!(app.pdf.page_count(), 1);
        assert!(app.pdf.reading_texture_ready_for_test());
        for (name, bytes) in &self.before {
            assert_eq!(fs::read(self.project.join(name)).unwrap(), *bytes, "{name} changed");
        }
    }
}

fn step(harness: &mut Harness<'_, PhoTypesetApp>) {
    crate::fonts::pho_input(&harness.ctx);
    harness.step();
}

fn harness(case: Case, fixture: &Fixture, raster: bool) -> Harness<'static, PhoTypesetApp> {
    assert!(i18n::set_language(case.language));
    let ctx = crate::snapshots::context();
    // Explicit synthetic integrated chrome, not a claim about the actual WM.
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
    let mut harness = builder.build_ui_state(
        move |ui, app: &mut PhoTypesetApp| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
        },
        fixture.app(),
    );
    let viewport = harness.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
    viewport.native_pixels_per_point = Some(case.scale());
    viewport.maximized = Some(false);
    viewport.minimized = Some(false);
    viewport.fullscreen = Some(false);
    viewport.focused = Some(true);
    viewport.monitor_size = Some(vec2(2560.0, 1440.0));
    harness
}

fn settled(harness: &mut Harness<'_, PhoTypesetApp>, case: Case) {
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut ready_frames = 0;
    for _ in 0..600 {
        step(harness);
        let app = harness.state();
        assert!(app.pdf_load_notice.is_none(), "{}: PDF load {:?}", case.name(), app.pdf_load_notice);
        // The accepted page, generation and actual current texture must be present,
        // not merely a page count or a sleep that happens to suffice on one machine.
        let ready = app.pdf.page_count() == 1 && app.pending_pdf_load.is_none() && app.pdf.reading_texture_ready_for_test();
        ready_frames = if ready { ready_frames + 1 } else { 0 };
        if ready_frames >= 6 {
            break;
        }
        assert!(Instant::now() < deadline, "{}: PDF texture readiness deadline", case.name());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(ready_frames >= 6, "{}: PDF not settled", case.name());
    let viewport = harness.ctx.viewport_rect();
    assert!(
        (viewport.width() - case.width as f32).abs() < 0.001 && (viewport.height() - case.height as f32).abs() < 0.001,
        "{}: wrong logical viewport {viewport:?}",
        case.name()
    );
    assert_eq!(i18n::language(), case.language);
    assert!((harness.ctx.pixels_per_point() - case.scale()).abs() < 0.001, "{}: wrong scale", case.name());
    assert_eq!(harness.ctx.global_style().visuals.dark_mode, case.theme == egui::Theme::Dark, "{}: wrong theme", case.name());
    assert!(crate::window_chrome::active(&harness.ctx), "{}: synthetic integrated chrome not active", case.name());
}

/// Positive accessible bounds, same-row ordering and no unique required controls
/// lost at compact width. All values are logical points, not physical pixels.
fn geometry(harness: &Harness<'_, PhoTypesetApp>, case: Case) -> Value {
    let mut widgets = serde_json::Map::new();
    let find = |role, label: &str| {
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
            "{}: {label:?} not inside logical viewport: {rect:?}",
            case.name()
        );
        rect
    };
    let mut collect = |key: &str, role, label| {
        let rect = find(role, label);
        widgets.insert(key.into(), json!({"label":label,"bounds":[rect.left(),rect.top(),rect.right(),rect.bottom()]}));
        rect
    };
    let history = collect("history", egui::Role::Button, i18n::t("History"));
    let layout = collect("layout", egui::Role::Button, i18n::t("Layout"));
    let minimize = collect("minimize", egui::Role::Button, i18n::t("Minimize window"));
    let maximize = collect("maximize", egui::Role::Button, i18n::t("Maximize window"));
    let close = collect("close", egui::Role::Button, i18n::t("Close window"));
    let code = collect("code", egui::Role::RadioButton, i18n::t("Code"));
    let visual = collect("visual", egui::Role::RadioButton, i18n::t("Visual"));
    let more = if harness.query_by_role_and_label(egui::Role::Button, i18n::t("More editor toolbar items")).is_some() {
        collect("more", egui::Role::Button, i18n::t("More editor toolbar items"))
    } else {
        collect("direct_table", egui::Role::Button, i18n::t("Table"))
    };
    // With an accepted PDF, the existing primary action is Recompile.
    let compile = collect("recompile", egui::Role::Button, i18n::t("Recompile"));
    let options = collect("compile_options", egui::Role::Button, i18n::t("Compile options"));
    collect("tab", egui::Role::Tab, "main.tex");

    for (left, right) in [(history, layout), (layout, minimize), (minimize, maximize), (maximize, close), (code, visual), (compile, options)] {
        assert!(left.right() <= right.left() + 0.5, "{}: required controls overlap/reversed {left:?} {right:?}", case.name());
        assert!((left.center().y - right.center().y).abs() <= 2.0, "{}: required controls not aligned {left:?} {right:?}", case.name());
    }
    assert_toolbar_mode_placement(more, code, visual, case);
    Value::Object(widgets)
}

/// VUX-2b1 may use two explicit rows when the reserved core will not fit.
/// Keep the original same-row order when aligned, otherwise require actual
/// vertical row separation; never treat horizontally overlapping controls
/// on the same row as valid.
fn assert_toolbar_mode_placement(more: egui::Rect, code: egui::Rect, visual: egui::Rect, case: Case) {
    assert!((code.center().y - visual.center().y).abs() <= 2.0 && code.right() <= visual.left() + 0.5);
    for mode in [code, visual] {
        let same_row = (more.center().y - mode.center().y).abs() <= 2.0;
        assert!(
            if same_row { more.right() <= mode.left() + 0.5 } else { more.bottom() <= mode.top() + 0.5 },
            "{}: More overlaps/reverses mode row {more:?} {mode:?}",
            case.name()
        );
        assert!(!more.shrink(0.5).intersects(mode.shrink(0.5)));
    }
}

#[test]
fn vux0a_compact_workspace_accesskit_matrix() {
    let matrix = cases(&COMPACT, &[100, 125, 150]);
    assert_eq!(matrix.len(), 24);
    for case in matrix {
        let fixture = Fixture::new();
        let mut harness = harness(case, &fixture, false);
        let revision = harness.state().session.revision();
        settled(&mut harness, case);
        geometry(&harness, case);
        fixture.assert_unchanged(harness.state(), revision);
        eprintln!("compact AccessKit PASS {}", case.name());
    }
    assert!(i18n::set_language("en"));
}

fn write_json(path: &Path, value: &Value) {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
    serde_json::to_writer_pretty(&mut file, value).unwrap();
    file.write_all(b"\n").unwrap();
    file.flush().unwrap();
}

fn private_output() -> PathBuf {
    let out = PathBuf::from(std::env::var_os("VUX0A_PICTURES").expect("provide fresh ignored target/vux0a-* directory"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let metadata = fs::symlink_metadata(&out).unwrap();
    assert!(metadata.is_dir(), "output directory must not be a symlink");
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux0a-"));
    assert!(fs::read_dir(&out).unwrap().next().is_none(), "use a new empty output directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(metadata.permissions().mode() & 0o077, 0, "output must be private (0700)");
    }
    out
}

/// Explicit review-only PNGs; the ordinary gate never rewrites or compares them.
#[test]
#[ignore = "writes VUX-0a synthetic evidence to a fresh private ignored directory"]
fn vux0a_workspace_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some());
    assert!(std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = private_output();
    let mut matrix = cases(&SIZES, &[100]);
    matrix.extend(cases(&COMPACT, &[125, 150]));
    assert_eq!(matrix.len(), 32);
    write_json(&out.join("plan.json"), &json!(matrix.iter().map(|case| case.metadata()).collect::<Vec<_>>()));
    // Preserve the exact generated fixture in the private output for the manifest hash.
    let fixture_pdf = super::synthetic_text_preview_pdf("PHOTypesetSample");
    let mut fixture_file = fs::OpenOptions::new().write(true).create_new(true).open(out.join("fixture-main.pdf")).unwrap();
    fixture_file.write_all(&fixture_pdf).unwrap();
    fixture_file.flush().unwrap();
    drop(fixture_file);
    let _gpu = crate::snapshots::gpu_lock();
    for case in matrix {
        let start = Instant::now();
        let fixture = Fixture::new();
        assert_eq!(fixture.before.last().unwrap().1, fixture_pdf);
        let mut harness = harness(case, &fixture, true);
        let revision = harness.state().session.revision();
        settled(&mut harness, case);
        let widgets = geometry(&harness, case);
        let image = crate::snapshots::render(&mut harness).expect("VUX-0a requires the real renderer");
        assert_eq!(image.dimensions(), (case.width * case.percent / 100, case.height * case.percent / 100));
        fixture.assert_unchanged(harness.state(), revision);
        let name = case.name();
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        let mut record = case.metadata();
        record["state"] = json!("Code / split / accepted Unverified PDF / synthetic integrated chrome");
        record["code_backend"] = json!("LineEditor (production default)");
        record["geometry_logical"] = widgets;
        record["pdf_display_generation"] = json!(harness.state().pdf.display_generation());
        record["current_texture_ready"] = json!(harness.state().pdf.reading_texture_ready_for_test());
        record["elapsed_ms"] = json!(start.elapsed().as_millis());
        write_json(&out.join(format!("{name}.json")), &record);
        eprintln!("capture PASS {name} {}×{} {} ms", image.width(), image.height(), record["elapsed_ms"]);
    }
    assert!(i18n::set_language("en"));
}

#[path = "vux0b_editor_qa.rs"]
mod editor_states;

#[path = "vux0b3b_pdf_find_qa.rs"]
mod pdf_find;

#[path = "vux0b_root_menu_qa.rs"]
mod root_menu;

#[path = "vux0b4_dashboard_qa.rs"]
mod dashboard_states;

#[path = "vux4_review_qa.rs"]
mod review_states;

#[path = "vux4_history_qa.rs"]
mod history_r0;

#[path = "vux4_search_qa.rs"]
mod search_states;

#[path = "vux5_settings_qa.rs"]
mod settings_r0;

#[path = "vux5_log_pdf_qa.rs"]
mod log_pdf_r0;

#[path = "vux6_final_qa.rs"]
mod final_vux6;

#[path = "fac0_qa.rs"]
mod fac0;
