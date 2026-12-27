//! Opt-in FAC-0 synthetic smoke on the real app harness. Never run in normal tests.
//! The measured endpoint is current-generation texture readiness, not native presentation.
use super::*;
use pho_typeset_build::{BuildPlan, Toolchain};
use pho_typeset_engine::review_exchange::source_digest;
use std::{
    collections::BTreeSet,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

const ACK: &str = "approved-synthetic-offline-smoke-v1";
const PILOT_TEXT_ACK: &str = "approved-synthetic-offline-pilot-text-v1";
#[cfg(target_os = "linux")]
const PILOT_LAYOUT_ACK: &str = "approved-synthetic-offline-pilot-layout-snapshot-v1";
#[cfg(target_os = "linux")]
const PILOT_CAPTURE_ACK: &str = "approved-synthetic-offline-pilot-layout-capture-v1";
#[cfg(target_os = "linux")]
#[path = "fac0_layout_snapshot/mod.rs"]
mod layout_snapshot;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PilotMode {
    Smoke,
    Text,
    #[cfg(target_os = "linux")]
    LayoutSnapshot,
    #[cfg(target_os = "linux")]
    LayoutCapture,
}
impl PilotMode {
    fn ack(self) -> &'static str {
        match self {
            Self::Smoke => ACK,
            Self::Text => PILOT_TEXT_ACK,
            #[cfg(target_os = "linux")]
            Self::LayoutSnapshot => PILOT_LAYOUT_ACK,
            #[cfg(target_os = "linux")]
            Self::LayoutCapture => PILOT_CAPTURE_ACK,
        }
    }
}

const POLL: Duration = Duration::from_millis(20);
const LIMIT: Duration = Duration::from_secs(120);
const PAGES: usize = 3;
const CHAPTER: &str = "chapters/ch001.tex";
const EDIT: &str = "FAC-EDIT-ALPHA";

fn required(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("explicit FAC-0 launch requires {name}; see docs/FAC0-BENCHMARK.en.md"))
}

fn is_sha(text: &str, size: usize) -> bool {
    text.len() == size && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

struct Run {
    target: PathBuf,
    #[cfg(target_os = "linux")]
    layout_private: Option<layout_snapshot::FixedDir>,
    #[cfg(target_os = "linux")]
    layout_capture: Option<layout_snapshot::CaptureExchange>,
    checkout: PathBuf,
    sha: String,
    machine: String,
}

fn preflight(ack: &str) -> Run {
    assert_eq!(required("FAC0_RUN"), ack);
    // The benchmark baseline must not include the retired sibling sweep. This
    // test-only source check blocks smoke on the pre-FP3b branch; it grants no
    // trust, and never substitutes for reviewing/running the integrated main.
    assert!(!include_str!("../../build/src/lib.rs").contains("fn sweep_stale_stages("), "FAC-0 execution must wait for FP3b's sibling-sweep removal");
    assert_eq!(std::env::consts::OS, "linux", "first smoke is reviewed for a local Linux isolated runner only");
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let target = checkout.join("target");
    assert!(fs::symlink_metadata(&target).unwrap().is_dir() && target.canonicalize().unwrap() == target);
    let private = PathBuf::from(required("FAC0_PRIVATE_ROOT"));
    assert_eq!(private.canonicalize().unwrap(), private);
    assert_eq!(private.parent(), Some(target.as_path()));
    assert!(private.file_name().unwrap().to_str().unwrap().starts_with("fac0-run-"));
    let mut private_dirs = BTreeSet::new();
    for name in ["HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR", "TMPDIR"] {
        let dir = PathBuf::from(required(name));
        assert_eq!(dir.canonicalize().unwrap(), dir);
        assert!(dir.is_dir() && dir != private && dir.starts_with(&private), "{name} must be in the private FAC-0 runner root");
        assert!(fs::read_dir(&dir).unwrap().next().is_none(), "{name} is not a fresh private directory");
        assert!(private_dirs.insert(dir), "{name} must have a distinct private directory");
    }
    // This is an explicit operator acknowledgement, not a sandbox-detection
    // oracle. Use the separate isolated/no-network launch described in docs.
    assert_eq!(required("FAC0_ISOLATION"), "private-offline");
    let sha = required("FAC0_BUILD_SHA");
    assert!(is_sha(&sha, 40));
    let machine = required("FAC0_MACHINE");
    assert!(!machine.is_empty() && machine.len() <= 200 && !machine.contains(['\n', '\r']));
    #[cfg(target_os = "linux")]
    let layout_private = matches!(ack, PILOT_LAYOUT_ACK | PILOT_CAPTURE_ACK)
        .then(|| layout_snapshot::pin_private_root(&private).unwrap_or_else(|error| panic!("layout private root: {error}")));
    #[cfg(target_os = "linux")]
    let layout_capture = (ack == PILOT_CAPTURE_ACK).then(|| {
        layout_snapshot::CaptureExchange::open(layout_private.as_ref().unwrap(), &sha)
            .unwrap_or_else(|error| panic!("layout capture admission NOT_RUN: {error}"))
    });
    Run {
        target,
        #[cfg(target_os = "linux")]
        layout_private,
        #[cfg(target_os = "linux")]
        layout_capture,
        checkout,
        sha,
        machine,
    }
}

struct Synthetic {
    parent: PathBuf,
    project: PathBuf,
    manifest_sha: String,
}

fn collect_sources(dir: &Path, root: &Path, found: &mut BTreeSet<PathBuf>, depth: usize) {
    assert!(depth <= 3);
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).unwrap();
        assert!(path.canonicalize().unwrap() == path);
        if meta.is_dir() {
            // Only the two synthetic source subdirectories are allowed.
            assert!(["images", "chapters"].iter().any(|name| path == root.join(name)));
            collect_sources(&path, root, found, depth + 1);
        } else {
            assert!(meta.is_file() && meta.len() <= 2 * 1024 * 1024);
            assert!(found.insert(path.strip_prefix(root).unwrap().to_owned()));
            assert!(found.len() <= 6);
        }
    }
}

fn generate(run: &Run) -> Synthetic {
    // Only the in-tree generator, with fixed engine and size, may produce a
    // fixture. No path supplied through the benchmark environment is compiled.
    let output = Command::new("python3")
        .arg("-I")
        .arg(run.checkout.join("scripts/fac0-fixtures.py"))
        .args(["--generate", "--engine", "latex", "--pages", "3"])
        .output()
        .expect("python3 is required for the opt-in fixture");
    assert!(output.status.success(), "synthetic generator failed: {}", String::from_utf8_lossy(&output.stderr));
    let parent = PathBuf::from(std::str::from_utf8(&output.stdout).unwrap().trim());
    assert_eq!(parent.parent(), Some(run.target.as_path()));
    assert_eq!(parent.canonicalize().unwrap(), parent);
    assert!(parent.file_name().unwrap().to_str().unwrap().starts_with("fac0-fixture-"));
    let project = parent.join("project");
    assert_eq!(project.canonicalize().unwrap(), project);
    let manifest_path = parent.join("manifest.json");
    let manifest_meta = fs::symlink_metadata(&manifest_path).unwrap();
    assert!(manifest_meta.is_file() && manifest_meta.len() <= 16 * 1024);
    let bytes = fs::read(manifest_path).unwrap();
    let manifest: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(manifest["generator"], "fac0-v1");
    assert_eq!(manifest["engine"], "latex");
    assert_eq!(manifest["requested_pages"], PAGES);
    let expected: BTreeSet<PathBuf> =
        ["main.tex", "shared.tex", "pho-typeset.toml", "refs.bib", CHAPTER, "images/grid.png"].into_iter().map(PathBuf::from).collect();
    let mut actual = BTreeSet::new();
    collect_sources(&project, &project, &mut actual, 0);
    assert_eq!(actual, expected);
    let mut listed = BTreeSet::new();
    for member in manifest["files"].as_array().unwrap() {
        let name = PathBuf::from(member["path"].as_str().unwrap());
        assert!(expected.contains(&name) && listed.insert(name.clone()));
        let content = fs::read(project.join(name)).unwrap();
        assert_eq!(member["bytes"], content.len());
        assert_eq!(member["sha256"], source_digest(&content));
    }
    assert_eq!(listed, expected);
    assert_eq!(fs::read_to_string(project.join("pho-typeset.toml")).unwrap(), "main = \"main.tex\"\nengine = \"latexmk\"\n");
    Synthetic { parent, project, manifest_sha: source_digest(&bytes) }
}

fn app_harness(fixture: &Synthetic) -> Harness<'static, PhoTypesetApp> {
    assert!(i18n::set_language("en"));
    let ctx = crate::snapshots::context();
    crate::window_chrome::configure_for_test(&ctx, true, false);
    let mut app = PhoTypesetApp::empty();
    app.line_editor = Some(line_editor::LineEditor::default());
    app.session = Session::with_recovery(fixture.parent.join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    app.build_retex = false;
    assert!(app.open_project(fixture.project.clone(), Some(PathBuf::from("main.tex")), false));
    assert!(!app.build_trusted && !app.session.status().is_running());
    // This trust is for the newly generated fixture only. No persistent
    // settings or existing trust/confirmation path is changed.
    app.build_trusted = true;
    app.pane_layout = PaneLayout::Split;
    let mut frame = eframe::Frame::_new_kittest();
    let mut harness = Harness::builder()
        .with_context(ctx)
        .with_size(vec2(1366., 768.))
        .with_pixels_per_point(1.)
        .with_theme(egui::Theme::Light)
        .with_step_dt(1. / 60.)
        .with_render_cursor(false)
        .build_ui_state(
            move |ui, app: &mut PhoTypesetApp| {
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
            },
            app,
        );
    let viewport = harness.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
    viewport.native_pixels_per_point = Some(1.);
    viewport.maximized = Some(false);
    viewport.fullscreen = Some(false);
    viewport.focused = Some(true);
    viewport.monitor_size = Some(vec2(2560., 1440.));
    step(&mut harness);
    harness
}

#[derive(Default)]
struct Stamps {
    saved: Option<f64>,
    running: Option<f64>,
    built: Option<f64>,
    accepted: Option<f64>,
    texture: Option<f64>,
}

fn ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.
}

/// Observe existing app transitions at a stated 20-ms polling cadence.
/// Exact spawn/process-finish/physical-present timestamps are not exposed.
fn wait_for_preview(harness: &mut Harness<'_, PhoTypesetApp>, start: Instant, old_generation: u64, expected_save: Option<(&Path, &[u8])>) -> Stamps {
    let mut out = Stamps { saved: expected_save.is_none().then_some(0.), ..Default::default() };
    loop {
        let now = ms(start);
        let app = harness.state();
        if out.saved.is_none()
            && expected_save.is_some_and(|(path, bytes)| fs::read(path).is_ok_and(|actual| actual == bytes))
            && app.session.documents().iter().all(|doc| !doc.dirty)
        {
            out.saved = Some(now);
        }
        if out.saved.is_some() && out.running.is_none() && app.session.status() == BuildStatus::Running {
            out.running = Some(now);
        }
        if out.running.is_some() && out.built.is_none() && app.session.status() == BuildStatus::Succeeded {
            out.built = Some(now);
        }
        if out.built.is_some()
            && app.pending_pdf_load.is_none()
            && app.pdf.display_generation() != old_generation
            && app.pdf_freshness == PdfFreshness::UpToDate
            && app.loaded_pdf_is_current_file()
        {
            out.accepted.get_or_insert(now);
            if app.pdf.reading_texture_ready_for_test() {
                assert_eq!(app.pdf.page_count(), PAGES, "no result labeled as a three-page smoke until actual page count agrees");
                assert_eq!(
                    app.pdf_input_evidence.as_ref().map(|(_, inputs)| inputs),
                    Some(&BuildInputEvidence::Complete(app.session.pdf_source_fingerprint().unwrap()))
                );
                out.texture = Some(now);
                return out;
            }
        }
        if start.elapsed() >= LIMIT || (out.running.is_some() && matches!(app.session.status(), BuildStatus::Failed | BuildStatus::Cancelled)) {
            harness.state_mut().cancel_build();
            let stop = Instant::now();
            while harness.state().session.has_build_worker() && stop.elapsed() < Duration::from_secs(5) {
                step(harness);
                std::thread::sleep(POLL);
            }
            panic!("FAC-0 smoke failed or timed out (not a timing sample): {:?}", harness.state().session.status());
        }
        std::thread::sleep(POLL);
        step(harness);
    }
}

fn run_clean(plan: &BuildPlan) -> pho_typeset_build::BuildOutcome {
    // Existing build cancellation remains authoritative; this timer is only
    // for the ignored synthetic benchmark.
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = cancel.clone();
    let (done, wait) = mpsc::channel();
    let timer = std::thread::spawn(move || {
        if wait.recv_timeout(LIMIT).is_err() {
            worker_cancel.store(true, Ordering::Relaxed);
        }
    });
    let result = pho_typeset_build::run(plan, cancel);
    let _ = done.send(());
    timer.join().unwrap();
    result.expect("clean synthetic build")
}

fn pdf_text(path: &Path) -> String {
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.is_file() && meta.len() <= 8 * 1024 * 1024);
    let result =
        Command::new("pdftotext").args(["-layout", "-enc", "UTF-8"]).arg(path).arg("-").output().expect("pdftotext required for smoke oracle");
    assert!(result.status.success() && result.stdout.len() <= 1024 * 1024);
    let text = String::from_utf8(result.stdout).unwrap();
    let pages: Vec<_> = text.split('\u{c}').filter(|page| !page.trim().is_empty()).collect();
    assert_eq!(pages.len(), PAGES);
    for (i, page) in pages.iter().enumerate() {
        assert!(page.contains(&format!("FAC-PAGE-{:03}", i + 1)));
        assert!(!page.contains("??"), "unresolved reference in smoke");
    }
    assert!(text.contains("Generated Reference"), "local bibliography missing");
    text
}

// Test-only exact byte identity for the six fixed generated source files.
// This is not a compiler-wide dependency proof or a user-project scanner.
fn pilot_source_sha_with_chapter(fixture: &Synthetic, chapter: Option<&[u8]>) -> String {
    let mut members = Vec::new();
    for name in ["chapters/ch001.tex", "images/grid.png", "main.tex", "pho-typeset.toml", "refs.bib", "shared.tex"] {
        let path = fixture.project.join(name);
        assert_eq!(path.canonicalize().unwrap(), path);
        let meta = fs::symlink_metadata(&path).unwrap();
        assert!(meta.is_file() && meta.len() <= 2 * 1024 * 1024);
        let actual = fs::read(&path).unwrap();
        assert_eq!(actual.len() as u64, meta.len());
        let bytes = if name == CHAPTER { chapter.unwrap_or(&actual) } else { &actual };
        assert!(bytes.len() <= 2 * 1024 * 1024);
        members.push(json!({"path":name,"bytes":bytes.len(),"sha256":source_digest(bytes)}));
    }
    source_digest(&serde_json::to_vec(&members).unwrap())
}

fn pilot_source_sha(fixture: &Synthetic) -> String {
    pilot_source_sha_with_chapter(fixture, None)
}

fn pilot_pdf_sha(path: &Path) -> String {
    assert_eq!(path.canonicalize().unwrap(), path);
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.is_file() && meta.len() <= 8 * 1024 * 1024);
    let bytes = fs::read(path).unwrap();
    assert_eq!(bytes.len() as u64, meta.len());
    source_digest(&bytes)
}

fn pilot_current_pdf(app: &PhoTypesetApp) -> (PathBuf, u64, String, String, u64) {
    assert!(app.pending_pdf_load.is_none() && app.pdf_freshness == PdfFreshness::UpToDate && app.loaded_pdf_is_current_file());
    let path = app.loaded_pdf.as_ref().unwrap();
    let fingerprint = app.session.pdf_source_fingerprint().unwrap();
    // F01 installs this typed receipt only with the accepted raster generation.
    // Do not manufacture freshness from the independent current source scan.
    let (build_id, evidence) = app.pdf_input_evidence.as_ref().unwrap();
    assert!(app.pdf_session_built && *build_id != 0);
    assert_eq!(evidence, &BuildInputEvidence::Complete(fingerprint.clone()));
    (path.clone(), app.pdf.display_generation(), fingerprint, pilot_pdf_sha(path), *build_id)
}

fn pilot_run_id(fixture: &Synthetic) -> String {
    source_digest(fixture.parent.file_name().unwrap().to_str().unwrap().as_bytes())
}

fn pilot_toolchain_sha(toolchain: &Toolchain) -> String {
    let tools: Vec<_> = [&toolchain.latexmk, &toolchain.pdflatex, &toolchain.bibtex]
        .into_iter()
        .map(|tool| {
            let tool = tool.as_ref().expect("pilot tools must already be installed");
            assert!(!tool.version.is_empty());
            json!({"path":tool.path,"version":tool.version})
        })
        .collect();
    source_digest(&serde_json::to_vec(&tools).unwrap())
}

fn oracle(run: &Run, fixture: &Synthetic, toolchain: &Toolchain, edit: Option<&str>, app: &PhoTypesetApp, expected_source: Option<&str>) {
    let pilot = expected_source.is_some();
    let candidate_before = pilot.then(|| {
        assert_eq!(pilot_source_sha(fixture), expected_source.unwrap());
        pilot_current_pdf(app)
    });
    let clean = generate(run);
    assert_eq!(fixture.manifest_sha, clean.manifest_sha);
    if let Some(text) = edit {
        fs::write(clean.project.join(CHAPTER), text).unwrap();
    }
    let project = pho_typeset_project::Project::open(&clean.project).unwrap();
    let plan = pho_typeset_build::plan_trusted(&project, toolchain, Some(pho_typeset_project::Engine::Latexmk)).unwrap();
    let before = pilot.then(|| {
        let source = pilot_source_sha(&clean);
        assert_eq!(source, expected_source.unwrap());
        source
    });
    let result = run_clean(&plan);
    assert!(result.success && result.pdf_ready && !result.cancelled);
    let candidate = app.loaded_pdf.as_ref().unwrap();
    let clean_pdf_before = pilot.then(|| pilot_pdf_sha(&plan.pdf_path));
    let expected = pdf_text(&plan.pdf_path);
    let actual = pdf_text(candidate);
    assert_eq!(actual, expected, "clean same-engine per-page text differs");
    if edit.is_some() {
        assert!(expected.contains("FAC-EDIT-ALPHAZ"), "accepted page must contain the warm edit");
    }
    let diagnostics =
        pho_typeset_engine::build_diagnostics(false, project.root(), result.log.as_deref().unwrap_or(""), result.bibliography_log.as_deref());
    assert!(diagnostics.iter().all(|d| d.severity != pho_typeset_log::Severity::Error));
    assert!(app.session.diagnostics().iter().all(|d| d.severity != pho_typeset_log::Severity::Error));
    // This smoke is intentionally not full page/link/SyncTeX/diagnostic
    // equivalence, so it never supplies a correctness-qualified matrix row.
    if pilot {
        // Keep candidate and clean identities separate. Actual source-byte
        // digests cover this fixed fixture only; app freshness is distinct.
        let source = pilot_source_sha(fixture);
        assert_eq!(source, expected_source.unwrap());
        assert_eq!(before.as_ref(), Some(&source));
        assert_eq!(pilot_source_sha(&clean), source);
        let current = pilot_current_pdf(app);
        assert_eq!(candidate_before.as_ref(), Some(&current));
        let clean_pdf = pilot_pdf_sha(&plan.pdf_path);
        assert_eq!(clean_pdf_before.as_ref(), Some(&clean_pdf));
        assert_eq!(result.exit_code, Some(0));
        assert!(actual.len() <= 64 * 1024 && expected.len() <= 64 * 1024);
        let state = if edit.is_some() { "warm" } else { "cold" };
        let candidate_id = pilot_run_id(fixture);
        let clean_id = pilot_run_id(&clean);
        assert_ne!(candidate_id, clean_id);
        println!(
            "FAC0_PILOT_TEXT_RECEIPT {}",
            json!({
                "schema":1,"scope":"text_only_not_qualified","state":state,
                "build_sha":run.sha,"fixture_sha":fixture.manifest_sha,"toolchain_sha":pilot_toolchain_sha(toolchain),
                "config_sha":source_digest(&fs::read(fixture.project.join("pho-typeset.toml")).unwrap()),
                "candidate":{"run_id":candidate_id,"source_sha":source,"pdf_sha":current.3,
                    "generation":current.1,"app_fingerprint_sha":source_digest(current.2.as_bytes()),
                    "pages":app.pdf.page_count(),"text_sha":source_digest(actual.as_bytes()),"text":actual},
                "clean":{"run_id":clean_id,"source_sha":pilot_source_sha(&clean),"pdf_sha":clean_pdf,
                    "exit":result.exit_code,"pages":PAGES,"text_sha":source_digest(expected.as_bytes()),"text":expected},
                "unverified":["page_boxes","text_positions","page_rasters","link_targets","synctex_anchors","diagnostic_equivalence"],
                "complete":false,"timing_ms":null
            })
        );
    }
}

fn emit(run: &Run, fixture: &Synthetic, app: &PhoTypesetApp, version: &str, state: &str, stamp: Stamps) {
    let pdf = app.loaded_pdf.as_ref().unwrap();
    println!(
        "FAC0_SAMPLE {}",
        json!({
            "schema":1,"kind":"smoke","backend":"external","engine":"latexmk","engine_version":version,
            "machine":run.machine,"build_sha":run.sha,"fixture_sha":fixture.manifest_sha,
            "observer":"headless-texture-ready","requested_pages":PAGES,"actual_pages":app.pdf.page_count(),
            "state":state,"edit":if state=="cold" {"initial_saved"} else {"leaf_paragraph_insert"},
            "attempt":1,"outcome":"smoke_only","oracle":"smoke_text",
            "source_fingerprint_sha":source_digest(app.session.pdf_source_fingerprint().unwrap().as_bytes()),
            "pdf_sha":source_digest(&fs::read(pdf).unwrap()),"display_generation":app.pdf.display_generation(),
            "build_inclusive_ms":app.session.last_duration().as_secs_f64()*1000.,
            "timestamps_ms":{"edit_ms":0.,"saved_ms":stamp.saved,"running_observed_ms":stamp.running,
                "build_accepted_ms":stamp.built,"pdf_accepted_ms":stamp.accepted,"texture_ready_ms":stamp.texture}
        })
    );
}

fn run_external_latex(mode: PilotMode) {
    #[cfg(target_os = "linux")]
    let mut run = preflight(mode.ack());
    #[cfg(not(target_os = "linux"))]
    let run = preflight(mode.ack());
    let pilot = mode != PilotMode::Smoke;
    if matches!(mode, PilotMode::Smoke | PilotMode::Text) {
        assert!(Command::new("pdftotext").arg("-v").output().is_ok_and(|output| output.status.success()), "pdftotext must already be installed");
    }
    let fixture = generate(&run);
    let cold_source = pilot.then(|| pilot_source_sha(&fixture));
    let mut harness = app_harness(&fixture);
    let toolchain = harness.state_mut().session.toolchain().clone();
    let version = toolchain.latexmk.as_ref().expect("latexmk is not installed; do not install automatically").version.clone();
    assert!(!version.is_empty(), "record the actual latexmk version");
    assert!(toolchain.pdflatex.is_some() && toolchain.bibtex.is_some(), "pdfLaTeX and BibTeX must already be present");
    #[cfg(target_os = "linux")]
    if let Some(exchange) = run.layout_capture.as_ref() {
        exchange
            .verify_expected(
                run.layout_private.as_ref().unwrap(),
                layout_snapshot::Phase::Cold,
                &fixture.manifest_sha,
                &source_digest(&fs::read(fixture.project.join("pho-typeset.toml")).unwrap()),
                &pilot_toolchain_sha(&toolchain),
                cold_source.as_deref().unwrap(),
            )
            .unwrap_or_else(|error| panic!("layout capture cold admission NOT_RUN: {error}"));
    }
    let ctx = harness.ctx.clone();
    assert!(harness.state().command_enabled(palette::Command::Compile));
    let old = harness.state().pdf.display_generation();
    if let Some(expected) = cold_source.as_ref() {
        assert_eq!(&pilot_source_sha(&fixture), expected);
    }
    let start = Instant::now();
    harness.state_mut().run_command(&ctx, palette::Command::Compile);
    let cold = wait_for_preview(&mut harness, start, old, None);
    match mode {
        PilotMode::Smoke | PilotMode::Text => oracle(&run, &fixture, &toolchain, None, harness.state(), cold_source.as_deref()),
        #[cfg(target_os = "linux")]
        PilotMode::LayoutSnapshot | PilotMode::LayoutCapture => {
            layout_snapshot::oracle(&mut run, &fixture, &toolchain, None, harness.state(), cold_source.as_deref().unwrap())
                .unwrap_or_else(|error| panic!("layout snapshot cold NOT_RUN: {error}"))
        }
    }
    let cold_build_id = pilot.then(|| harness.state().pdf_input_evidence.as_ref().unwrap().0);
    if !pilot {
        emit(&run, &fixture, harness.state(), &version, "cold", cold);
    }

    let path = fixture.project.join(CHAPTER);
    let mut edited = fs::read_to_string(&path).unwrap();
    let byte = edited.find(EDIT).unwrap() + EDIT.len();
    let offset = edited[..byte].chars().count();
    edited.insert(byte, 'Z');
    let warm_source = cold_source.as_ref().map(|expected| {
        assert_eq!(&pilot_source_sha(&fixture), expected);
        pilot_source_sha_with_chapter(&fixture, Some(edited.as_bytes()))
    });
    #[cfg(target_os = "linux")]
    if let Some(exchange) = run.layout_capture.as_ref() {
        exchange
            .verify_expected(
                run.layout_private.as_ref().unwrap(),
                layout_snapshot::Phase::Warm,
                &fixture.manifest_sha,
                &source_digest(&fs::read(fixture.project.join("pho-typeset.toml")).unwrap()),
                &pilot_toolchain_sha(&toolchain),
                warm_source.as_deref().unwrap(),
            )
            .unwrap_or_else(|error| panic!("layout capture warm admission NOT_RUN: {error}"));
    }
    harness.state_mut().session.open_file(&path).unwrap();
    step(&mut harness);
    let old = harness.state().pdf.display_generation();
    harness.state_mut().autosave = true;
    harness.state_mut().build_on_save = true;
    if let Some(expected) = cold_source.as_ref() {
        assert_eq!(&pilot_source_sha(&fixture), expected);
    }
    let start = Instant::now();
    harness.state_mut().session.execute("file.insert", &json!({"offset":offset,"text":"Z"})).unwrap();
    let warm = wait_for_preview(&mut harness, start, old, Some((&path, edited.as_bytes())));
    assert_eq!(fs::read(&path).unwrap(), edited.as_bytes());
    if let Some(cold_id) = cold_build_id {
        assert_ne!(harness.state().pdf_input_evidence.as_ref().unwrap().0, cold_id, "warm text receipt must belong to a new accepted build");
    }
    match mode {
        PilotMode::Smoke | PilotMode::Text => oracle(&run, &fixture, &toolchain, Some(&edited), harness.state(), warm_source.as_deref()),
        #[cfg(target_os = "linux")]
        PilotMode::LayoutSnapshot | PilotMode::LayoutCapture => {
            layout_snapshot::oracle(&mut run, &fixture, &toolchain, Some(&edited), harness.state(), warm_source.as_deref().unwrap())
                .unwrap_or_else(|error| panic!("layout snapshot warm NOT_RUN: {error}"))
        }
    }
    if !pilot {
        emit(&run, &fixture, harness.state(), &version, "warm", warm);
    }
}

#[test]
#[ignore = "explicit approved offline synthetic FAC-0 smoke; launches real compilers, not a normal or CI test"]
fn fac0_external_latex_smoke() {
    run_external_latex(PilotMode::Smoke);
}

#[test]
#[ignore = "separately approved offline FAC-0 pilot text receipts; launches real compilers, not a normal or CI test"]
fn fac0_external_latex_pilot_text_receipts() {
    run_external_latex(PilotMode::Text);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "separately approved offline FAC-0 layout snapshot only; launches real compilers, no Poppler/capture/benchmark"]
fn fac0_external_latex_pilot_layout_snapshots() {
    run_external_latex(PilotMode::LayoutSnapshot);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "separately approved offline FAC-0 in-lifetime layout capture; requires independent supervisor, never ordinary or CI"]
fn fac0_external_latex_pilot_layout_capture() {
    run_external_latex(PilotMode::LayoutCapture);
}
