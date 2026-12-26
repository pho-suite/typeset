//! Explicitly run local, synthetic multi-page QA. No compiler, native window,
//! network, user project, or committed PDF/PNG fixture is involved.

use super::*;
use crate::{PaneLayout, PdfFreshness, PhoTypesetApp, Screen};
use eframe::App as _;
use egui_kittest::{Harness, kittest::Queryable as _};
use std::{
    fs,
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const PAGES: usize = 4;
const MAX_FIXTURE_BYTES: u64 = 2 * 1024 * 1024;
const WIDE: Vec2 = vec2(1920.0, 1080.0);
const NARROW: Vec2 = vec2(900.0, 600.0);

struct Fixture {
    project: tempfile::TempDir,
    original: Vec<(String, Vec<u8>)>,
    single_pdf: Vec<u8>,
    out: PathBuf,
}

fn bounded_pdf(path: &Path, pages: usize) -> Vec<u8> {
    let metadata = fs::symlink_metadata(path).expect("synthetic PDF fixture metadata");
    assert!(metadata.is_file() && metadata.len() <= MAX_FIXTURE_BYTES, "expected a bounded regular fixture");
    let mut bytes = Vec::new();
    fs::File::open(path).unwrap().take(MAX_FIXTURE_BYTES + 1).read_to_end(&mut bytes).unwrap();
    assert!(bytes.len() as u64 <= MAX_FIXTURE_BYTES, "synthetic PDF fixture too large");
    let pdf = pho_pdf::open_slice(&bytes, None).expect("valid synthetic fixture");
    assert_eq!(pdf.pages().len(), pages);
    assert!(pdf_text::extract(&pdf).iter().all(|text| text.text.contains("PHO Typeset Sample")), "use only the matching synthetic sample");
    bytes
}

impl Fixture {
    fn new() -> Self {
        assert!(crate::i18n::set_language("en"));
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello");
        let single_pdf = bounded_pdf(&sample.join("main.pdf"), 1);
        let multi_path =
            PathBuf::from(std::env::var_os("WORKSPACE_MULTIPAGE_PDF").expect("provide the four-page synthetic repeat made with pdfunite"));
        let bytes = bounded_pdf(&multi_path, PAGES);
        let out = PathBuf::from(std::env::var_os("WORKSPACE_MULTIPAGE_PICTURES").expect("provide a fresh ignored QA output directory"));
        assert!(out.is_dir());
        let project = tempfile::tempdir().unwrap();
        fs::create_dir(project.path().join("sections")).unwrap();
        let mut original = Vec::new();
        for name in ["main.tex", "pho-typeset.toml", "sections/method.tex"] {
            let bytes = fs::read(sample.join(name)).unwrap();
            fs::write(project.path().join(name), &bytes).unwrap();
            original.push((name.to_owned(), bytes));
        }
        fs::write(project.path().join("main.pdf"), bytes).unwrap();
        Self { project, original, single_pdf, out }
    }

    fn harness(&self) -> Harness<'static, PhoTypesetApp> {
        let mut app = PhoTypesetApp::empty();
        app.autosave = false;
        assert!(app.open_project(self.project.path().into(), None, false));
        app.screen = Screen::Editor;
        app.pane_layout = PaneLayout::Split;
        app.toast = None;
        let mut frame = eframe::Frame::_new_kittest();
        Harness::builder()
            .with_context(crate::snapshots::context())
            .with_size(WIDE)
            .with_pixels_per_point(1.0)
            .with_step_dt(1.0 / 60.0)
            .with_theme(egui::Theme::Light)
            .wgpu()
            .build_ui_state(move |ui, app: &mut PhoTypesetApp| app.ui(ui, &mut frame), app)
    }

    fn assert_unchanged(&self, harness: &Harness<'_, PhoTypesetApp>) {
        let app = harness.state();
        assert!(!app.build_trusted && !app.session.active_document().unwrap().dirty);
        assert!(!app.session.status().is_running());
        assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
        for (name, before) in &self.original {
            assert_eq!(&fs::read(self.project.path().join(name)).unwrap(), before, "synthetic source/config changed: {name}");
        }
    }

    fn capture(&self, harness: &mut Harness<'_, PhoTypesetApp>, name: &str) {
        let image = crate::snapshots::render(harness).expect("multi-page QA requires a renderer");
        // Never clobber an existing QA artifact; use a fresh output directory each run.
        let mut file = fs::OpenOptions::new().create_new(true).write(true).open(self.out.join(format!("{name}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        self.assert_unchanged(harness);
    }
}

fn step(harness: &mut Harness<'_, PhoTypesetApp>) {
    crate::fonts::pho_input(&harness.ctx);
    harness.step();
}

fn ready(app: &PhoTypesetApp, count: usize) -> bool {
    let pdf = &app.pdf;
    pdf.page_count() == count
        && pdf.view_anchor().is_some_and(|(page, ..)| page as usize == pdf.current_page)
        && pdf.textures.contains_key(&(pdf.current_page.saturating_sub(1), pdf.scale_milli))
}

fn wait_for(harness: &mut Harness<'_, PhoTypesetApp>, reason: &str, condition: impl Fn(&PhoTypesetApp) -> bool) {
    let start = Instant::now();
    // Bounded even when the asynchronous PDF worker is unavailable or a page never appears.
    for _ in 0..300 {
        step(harness);
        let pdf = &harness.state().pdf;
        assert!(
            pdf.load_error.is_none() && pdf.renderer_retired().is_none() && !pdf.mailbox.demand().any_failure(),
            "PDF worker/decoder or desired raster failed"
        );
        if condition(harness.state()) {
            return;
        }
        if start.elapsed() > Duration::from_secs(12) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let pdf = &harness.state().pdf;
    panic!("{reason}: pages={} current={} zoom={} textures={:?}", pdf.page_count(), pdf.current_page, pdf.zoom, pdf.textures.keys());
}

fn settle_current(harness: &mut Harness<'_, PhoTypesetApp>, count: usize) {
    // Let scroll/layout animation settle before evaluating the current reading page.
    for _ in 0..24 {
        step(harness);
    }
    wait_for(harness, "current page raster", |app| ready(app, count));
}

fn navigate(harness: &mut Harness<'_, PhoTypesetApp>, page: usize) {
    harness.state_mut().pdf.go_to_page(page);
    settle_current(harness, PAGES);
    assert_eq!(harness.state().pdf.current_page, page, "requested page did not become the reading page");
}

fn timings(label: &str, times: &mut [f64]) {
    times.sort_by(f64::total_cmp);
    let percentile = |p: f64| times[((times.len() as f64 * p).ceil() as usize).saturating_sub(1)];
    println!("{label}: n={} median={:.2} ms p95={:.2} ms max={:.2} ms", times.len(), percentile(0.5), percentile(0.95), times[times.len() - 1]);
}

fn report_frame(harness: &mut Harness<'_, PhoTypesetApp>, ui_ms: &mut Vec<f64>, render_ms: &mut Vec<f64>) {
    let start = Instant::now();
    step(harness);
    ui_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    let start = Instant::now();
    crate::snapshots::render(harness).expect("offscreen GPU render/readback");
    render_ms.push(start.elapsed().as_secs_f64() * 1000.0);
}

#[test]
#[ignore = "requires the explicitly prepared synthetic multi-page PDF and local wgpu renderer"]
fn workspace_multipage_pdf_navigation_raster_and_stale_generation() {
    let fixture = Fixture::new();
    let _gpu = crate::snapshots::gpu_lock();
    let start = Instant::now();
    let mut harness = fixture.harness();
    settle_current(&mut harness, PAGES);
    println!(
        "first fitted page texture ready after {:.2} ms (harness creation and settling included; no presentation)",
        start.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(harness.state().pdf.texts.len(), PAGES);
    fixture.capture(&mut harness, "multipage-open-fit");

    // Apply actual parsed scales, render page 2 at each, and reject invalid input.
    // These calls exercise the same pane actions as the zoom menu, not native IME.
    for (input, expected, file) in [("87,5%", 0.875, "multipage-87-5"), ("125", 1.25, "multipage-125")] {
        let zoom = PdfPane::parse_zoom(input).unwrap();
        assert_eq!(zoom, expected);
        harness.state_mut().pdf.set_zoom(zoom);
        navigate(&mut harness, 2);
        assert_eq!(harness.state().pdf.zoom, expected);
        assert!(!harness.state().pdf.fit_width && !harness.state().pdf.fit_height);
        assert_eq!(harness.state().pdf.scale_milli, (zoom * 1000.0) as u32);
        fixture.capture(&mut harness, file);
    }
    for invalid in ["NaN", "401%"] {
        assert_eq!(PdfPane::parse_zoom(invalid), None);
    }
    harness.state_mut().pdf.set_zoom(1.0);
    // Navigate to every real page at 100% so all textures exist before timing.
    for page in 1..=PAGES {
        navigate(&mut harness, page);
    }
    harness.get_by_role_and_label(egui::Role::Button, "Previous page").click();
    settle_current(&mut harness, PAGES);
    assert_eq!(harness.state().pdf.current_page, PAGES - 1);
    harness.get_by_role_and_label(egui::Role::Button, "Next page").click();
    settle_current(&mut harness, PAGES);
    assert_eq!(harness.state().pdf.current_page, PAGES);
    navigate(&mut harness, 1);
    assert!((0..PAGES).all(|page| harness.state().pdf.textures.contains_key(&(page, 1000))));
    // Real synthetic wheel events through the workspace, measuring the UI step
    // separately from offscreen wgpu render+readback (not native presentation).
    let pointer = harness.state().pdf.last_pages.1[0].center();
    harness.event(egui::Event::PointerMoved(pointer));
    step(&mut harness);
    let mut visited = HashSet::from([1]);
    let (mut ui_ms, mut render_ms) = (Vec::new(), Vec::new());
    for _ in 0..30 {
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -120.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        report_frame(&mut harness, &mut ui_ms, &mut render_ms);
        visited.insert(harness.state().pdf.current_page);
        assert!(ready(harness.state(), PAGES), "warm scroll lost the current real raster");
    }
    println!("warm wheel visited pages {visited:?}");
    timings("warm wheel UI step", &mut ui_ms);
    timings("warm wheel render/readback", &mut render_ms);
    assert!(visited.len() >= 3, "wheel did not traverse three pages");
    fixture.capture(&mut harness, "multipage-warm-scroll");

    // Replace only the temp PDF with the original one-page fixture. An old
    // worker generation must not repopulate the new file's texture cache.
    let previous_generation = harness.state().pdf.display_generation;
    // Queue an old-document page before replacement. The bounded worker can
    // coalesce the new load ahead of it, but it may never become a new-generation texture.
    let ctx = harness.ctx.clone();
    {
        let pdf = &mut harness.state_mut().pdf;
        pdf.begin_render_frame();
        pdf.offer_raster(
            RenderKey { generation: previous_generation, page: PAGES - 1, scale_milli: 777, thumbnail: false },
            4096,
            RenderPriority::Primary,
            0.0,
        );
        pdf.finish_render_frame(&ctx);
    }
    fs::write(fixture.project.path().join("main.pdf"), &fixture.single_pdf).unwrap();
    harness.state_mut().load_pdf();
    // The accepted previous preview stays visible while checking the new file;
    // it is never authority for current export, analysis or SyncTeX.
    assert_eq!(harness.state().pdf.page_count(), PAGES);
    assert!(!harness.state().pdf.textures.is_empty());
    assert!(harness.state().pending_pdf_load.is_some());
    assert_eq!(harness.state().pdf_freshness, PdfFreshness::Outdated);
    assert!(harness.state().current_pdf_key().is_none());
    settle_current(&mut harness, 1);
    let pdf = &harness.state().pdf;
    assert_ne!(pdf.display_generation, previous_generation);
    assert_eq!(pdf.display_generation, pdf.generation);
    assert_eq!(pdf.current_page, 1);
    assert_eq!(harness.state().pdf_freshness, PdfFreshness::Unverified);
    assert!(pdf.textures.keys().all(|(page, scale)| *page == 0 && *scale != 777));
    // Deliberately queue a stale-generation render followed by a real
    // current-generation raster barrier. Worker dispatch/drain must never
    // promote the stale job's texture into the accepted generation.
    let accepted = pdf.display_generation;
    {
        let pdf = &mut harness.state_mut().pdf;
        pdf.begin_render_frame();
        pdf.offer_raster(
            RenderKey { generation: previous_generation, page: 0, scale_milli: 333, thumbnail: false },
            4096,
            RenderPriority::Primary,
            0.0,
        );
        pdf.offer_raster(RenderKey { generation: accepted, page: 0, scale_milli: 444, thumbnail: false }, 4096, RenderPriority::Primary, 0.0);
        pdf.finish_render_frame(&ctx);
        // Hold this explicit test demand until the real current raster reply;
        // a new ordinary app frame would legitimately replace it.
        for _ in 0..4 {
            if pdf.textures.contains_key(&(0, 444)) {
                break;
            }
            let reply = pdf.rx.recv_timeout(Duration::from_secs(10)).expect("current-generation raster barrier");
            super::fac2a_baseline_qa::drain_replies(pdf, &ctx, vec![reply]);
        }
        assert!(pdf.textures.contains_key(&(0, 444)));
    }
    assert!(!harness.state().pdf.textures.contains_key(&(0, 333)), "a stale worker reply became a current texture");
    fixture.capture(&mut harness, "multipage-replaced-one-page");
}

#[test]
#[ignore = "requires the explicitly prepared synthetic multi-page PDF and local wgpu renderer"]
fn workspace_multipage_pdf_fit_resize_and_drag() {
    let fixture = Fixture::new();
    let _gpu = crate::snapshots::gpu_lock();
    let mut harness = fixture.harness();
    settle_current(&mut harness, PAGES);
    let mut observations = Vec::new();
    for (fit_width, fit_height, label) in [(true, false, "width"), (false, true, "height"), (true, true, "page")] {
        harness.set_size(WIDE);
        harness.state_mut().pdf.fit_width = fit_width;
        harness.state_mut().pdf.fit_height = fit_height;
        navigate(&mut harness, 3);
        let before = harness.state().pdf.workspace_view();
        harness.set_size(NARROW);
        settle_current(&mut harness, PAGES);
        let narrow = harness.state().pdf.workspace_view();
        fixture.capture(&mut harness, &format!("multipage-fit-{label}-narrow"));
        harness.set_size(WIDE);
        settle_current(&mut harness, PAGES);
        let wide = harness.state().pdf.workspace_view();
        fixture.capture(&mut harness, &format!("multipage-fit-{label}-wide"));
        println!("fit {label} viewport resize page/zoom: {before:?} -> {narrow:?} -> {wide:?}");
        observations.push((label, narrow.0, wide.0));
    }

    // A real pointer drag of the right-hand vertical splitter in the test
    // workspace (not a native OS drag). During fit-width drag the existing
    // scale texture is reused while the display zoom changes.
    harness.state_mut().pdf.fit_width();
    navigate(&mut harness, 3);
    let start_width = harness.state().workspace_panels[1];
    let start_scale = harness.state().pdf.scale_milli;
    let splitter = harness
        .get_all_by_role_and_label(egui::Role::Splitter, "Resize panel")
        .map(|node| node.rect())
        .filter(|rect| rect.height() > 100.0 && rect.width() < 40.0)
        .max_by(|a, b| a.center().x.total_cmp(&b.center().x))
        .expect("right vertical splitter");
    let start = splitter.center();
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    harness.event(egui::Event::PointerMoved(start));
    step(&mut harness);
    harness.event(button(start, true));
    step(&mut harness);
    let (mut ui_ms, mut render_ms) = (Vec::new(), Vec::new());
    let mut reused = true;
    for index in 1..=12 {
        harness.event(egui::Event::PointerMoved(start + vec2(12.0 * index as f32, 0.0)));
        report_frame(&mut harness, &mut ui_ms, &mut render_ms);
        reused &= harness.state().pdf.scale_milli == start_scale;
    }
    let drag_page = harness.state().pdf.current_page;
    harness.event(button(start + vec2(144.0, 0.0), false));
    settle_current(&mut harness, PAGES);
    let end = harness.state().pdf.workspace_view();
    let end_width = harness.state().workspace_panels[1];
    println!("fit-width splitter drag width {start_width:.1}->{end_width:.1}, page 3->{drag_page}->{}, reused old scale={reused}", end.0);
    timings("splitter drag UI step", &mut ui_ms);
    timings("splitter drag render/readback", &mut render_ms);
    fixture.capture(&mut harness, "multipage-splitter-released");
    assert!((start_width - end_width).abs() > 40.0, "the pointer did not resize the PDF panel");
    assert!(reused, "fit-width drag did not reuse the initial raster scale");
    assert!(
        observations.iter().all(|(_, narrow, wide)| *narrow == 3 && *wide == 3) && drag_page == 3 && end.0 == 3,
        "reading page drift during fit resize/drag: {observations:?}; drag {drag_page}, released {}",
        end.0
    );
}

/// Follow-up R1 regression: preserve a non-centred page-local reading point,
/// not just the page number, through repeated viewport changes. A subsequent
/// deliberate scroll and explicit page jump must supersede the previous anchor.
#[test]
#[ignore = "requires the explicitly prepared synthetic multi-page PDF and local wgpu renderer"]
fn workspace_multipage_pdf_relative_anchor_and_deliberate_navigation() {
    let fixture = Fixture::new();
    let _gpu = crate::snapshots::gpu_lock();
    let mut harness = fixture.harness();
    settle_current(&mut harness, PAGES);
    navigate(&mut harness, 2);
    let wheel = |harness: &mut Harness<'_, PhoTypesetApp>, delta: f32| {
        let pane = &harness.state().pdf;
        let position = pane.last_pages.1[pane.current_page - 1].center();
        harness.event(egui::Event::PointerMoved(position));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, delta),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        settle_current(harness, PAGES);
    };
    wheel(&mut harness, -120.0);
    let initial = harness.state().pdf.view_anchor().unwrap();
    assert_eq!(initial.0, 2);
    assert!((initial.2 - harness.state().pdf.pages[1].y / 2.0).abs() > 20.0, "anchor must not just be the page centre");
    let assert_anchor = |harness: &Harness<'_, PhoTypesetApp>, expected: (u32, f32, f32)| {
        let actual = harness.state().pdf.view_anchor().unwrap();
        assert_eq!(actual.0, expected.0);
        // Pixel rounding in old/new fitted geometry can differ: allow a few
        // PDF points, not a jump to the page centre or a different location.
        assert!((actual.2 - expected.2).abs() < 4.0, "relative reading point drift: {expected:?} -> {actual:?}");
    };
    for size in [NARROW, WIDE, NARROW, WIDE, NARROW] {
        harness.set_size(size);
        settle_current(&mut harness, PAGES);
        assert_anchor(&harness, initial);
    }
    wheel(&mut harness, 80.0);
    let moved = harness.state().pdf.view_anchor().unwrap();
    assert!(moved.0 != initial.0 || (moved.2 - initial.2).abs() > 20.0, "deliberate wheel input did not move the anchor");
    settle_current(&mut harness, PAGES);
    assert_anchor(&harness, moved);
    harness.set_size(WIDE);
    settle_current(&mut harness, PAGES);
    assert_anchor(&harness, moved);

    // The page jump on the same frame as a reflow must win. Beginning/end
    // clamps keep the selected real page visible after the subsequent resize.
    harness.set_size(NARROW);
    navigate(&mut harness, PAGES);
    harness.set_size(WIDE);
    settle_current(&mut harness, PAGES);
    assert_eq!(harness.state().pdf.current_page, PAGES);
    harness.set_size(NARROW);
    navigate(&mut harness, 1);
    harness.set_size(WIDE);
    settle_current(&mut harness, PAGES);
    assert_eq!(harness.state().pdf.current_page, 1);
    fixture.capture(&mut harness, "multipage-relative-anchor-first-page");
}
