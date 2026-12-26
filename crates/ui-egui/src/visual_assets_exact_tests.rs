//! Exact R2a renderer worker/cache tests, synthetic Linux assets only.
use super::*;
use pho_typeset_engine::{asset_boundary::visual_asset_scopes, review_exchange::source_digest};
use std::fs;

const SOURCE: &str = "\\begin{document}\n\\includegraphics{figs/pic.png}\n\\end{document}\n";

fn png(path: &Path) {
    image::RgbaImage::from_pixel(4, 4, image::Rgba([12, 34, 56, 255])).save(path).unwrap_or_else(|error| panic!("synthetic PNG: {error}"));
}

fn fixture(exists: bool) -> (tempfile::TempDir, PathBuf, Session) {
    let root = tempfile::tempdir().unwrap_or_else(|error| panic!("synthetic fixture directory: {error}"));
    let path = root.path().to_path_buf();
    fs::create_dir(path.join("figs")).unwrap_or_else(|error| panic!("synthetic asset directory: {error}"));
    fs::write(path.join("main.tex"), SOURCE).unwrap_or_else(|error| panic!("synthetic main source: {error}"));
    fs::write(path.join("other.tex"), SOURCE).unwrap_or_else(|error| panic!("synthetic alternate source: {error}"));
    image::RgbImage::from_pixel(4, 4, image::Rgb([90, 70, 50]))
        .save(path.join("figs/pic.jpg"))
        .unwrap_or_else(|error| panic!("synthetic JPEG: {error}"));
    if exists {
        png(&path.join("figs/pic.png"));
    }
    let mut session = Session::default();
    session.open_project(&path).unwrap_or_else(|error| panic!("open synthetic project: {error}"));
    (root, path, session)
}

fn request(session: &Session) -> Box<ExactAssetRequest> {
    let doc = session.active_document().unwrap_or_else(|| panic!("synthetic source not active"));
    Box::new(ExactAssetRequest {
        context: ExactAssetContext {
            activation: session.visual_edit_activation(),
            revision: session.revision(),
            source_digest: source_digest(doc.text.as_bytes()),
        },
        scope: visual_asset_scopes(&doc.text).remove(0),
    })
}

fn start(assets: &mut Assets, request: &ExactAssetRequest) -> Asset {
    assets.set_exact_context(Some(request.context.clone()));
    let asset = Asset::ExactGraphic(Box::new(request.clone()));
    assets.request(vec![asset.clone()]);
    asset
}

fn step(assets: &mut Assets, ctx: &egui::Context, root: &Path, session: &mut Session) {
    assets.update(ctx, Some(root), false, session, |_| panic!("exact thumbnail must not invoke TeX"));
}

fn finish(assets: &mut Assets, ctx: &egui::Context, root: &Path, session: &mut Session) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while assets.job.is_some() || !assets.queue.is_empty() {
        assert!(Instant::now() < deadline, "exact worker timeout");
        step(assets, ctx, root, session);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn exact_asset_renderer_missing_file_never_uses_legacy_alternative_or_texture() {
    let (_root, path, mut session) = fixture(false);
    let req = request(&session);
    let ctx = egui::Context::default();
    let mut assets = Assets { root: Some(path.clone()), ..Assets::default() };
    let legacy = Asset::Graphic(req.scope.path.clone());
    // The old lookup really finds the sibling JPEG. Its already-ready texture
    // cannot satisfy the new exact request to the missing PNG.
    let resolved = resolve(&path, &req.scope.path).unwrap();
    assert_eq!(resolved.file_name().unwrap(), "pic.jpg");
    let legacy_image = load_figure(&path, &resolved, 1.0).unwrap();
    assets.cache_image(&ctx, legacy.clone(), legacy_image, MAX_TEXTURE_BYTES);
    let exact = start(&mut assets, &req);
    step(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&legacy).is_some());
    assert!(assets.ready.get(&exact).is_none());
    assert!(assets.exact_pins.is_empty());
    assert!(assets.errors.contains_key(&exact));
    assert!(assets.job.is_none());
    assert_eq!(session.active_document().unwrap().text, SOURCE);
}

#[test]
fn exact_asset_renderer_real_pin_cache_and_offscreen_stale_rejection() {
    let (_root, path, mut session) = fixture(true);
    let req = request(&session);
    let ctx = egui::Context::default();
    let mut assets = Assets::default();
    let exact = start(&mut assets, &req);
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&exact).is_some());
    assert_eq!(assets.exact_pins.len(), 1);
    assert!(assets.errors.is_empty());
    let generation = assets.ready.generation;
    assets.request(vec![]);
    assert!(assets.ready.get(&exact).is_none() && assets.ready.generation > generation);
    assert_eq!(assets.exact_pins.len(), 1);
    let file = path.join("figs/pic.png");
    fs::rename(&file, path.join("figs/old.png")).unwrap();
    png(&file);
    assets.request(vec![exact.clone()]);
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&exact).is_none());
    assert!(assets.errors.contains_key(&exact));
    assert_eq!(assets.exact_pins.len(), 1);
    // Explicit retry still uses the prior pin in the same source generation.
    assets.retry_failed();
    assets.request(vec![exact.clone()]);
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&exact).is_none());
    assert!(assets.errors.contains_key(&exact));
    assert!(!session.active_document().unwrap().dirty);
    assert_eq!(fs::read_to_string(path.join("main.tex")).unwrap(), SOURCE);
}

#[test]
fn exact_asset_renderer_worker_publication_checks_stale_inode_and_latest_context() {
    let (_root, path, mut session) = fixture(true);
    let req = request(&session);
    let ctx = egui::Context::default();
    let mut assets = Assets::default();
    let exact = start(&mut assets, &req);
    // Start the actual worker, then replace the named file before collecting
    // its result. Whether read has completed yet or not, publication refuses.
    step(&mut assets, &ctx, &path, &mut session);
    assert_eq!(assets.job.as_ref().map(|job| &job.asset), Some(&exact));
    let file = path.join("figs/pic.png");
    fs::rename(&file, path.join("figs/old.png")).unwrap();
    png(&file);
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&exact).is_none());
    assert!(assets.errors.contains_key(&exact));

    // A real A->B->A activation retires the stale source generation, and
    // obtains a fresh pin to the exact indexed spelling, not an alias.
    session.open_file(path.join("other.tex")).unwrap();
    session.open_file(path.join("main.tex")).unwrap();
    let latest = request(&session);
    assert_ne!(latest.context, req.context);
    let current = start(&mut assets, &latest);
    assert!(assets.ready.get(&exact).is_none());
    assert!(assets.exact_pins.is_empty());
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&current).is_some());
    assert_eq!(assets.exact_pins.len(), 1);
    assert!(assets.ready.get(&exact).is_none());

    // Hiding the editor evicts the texture but is not a new accepted
    // source/session generation: keep the exact pin. A subsequent inode
    // replacement during the hidden view cannot silently repin on return.
    assets.begin_exact_frame();
    assets.finish_exact_frame(&session);
    assert_eq!(assets.exact_pins.len(), 1);
    assert!(assets.ready.get(&current).is_none());
    assert_eq!(assets.exact_context.as_ref(), Some(&latest.context));
    fs::rename(&file, path.join("figs/hidden-old.png")).unwrap();
    png(&file);
    let returned = start(&mut assets, &latest);
    assert_eq!(returned, current);
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&returned).is_none());
    assert!(assets.errors.contains_key(&returned));
    assert_eq!(assets.exact_pins.len(), 1);
}

#[test]
fn exact_asset_renderer_explicit_decoder_and_periodic_stale_texture_guard() {
    let (_root, path, mut session) = fixture(true);
    let ctx = egui::Context::default();
    let req = request(&session);
    let mut assets = Assets::default();
    let exact = start(&mut assets, &req);
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&exact).is_some());
    let generation = assets.ready.generation;
    // The new bytes are a valid JPEG but the exact source says PNG.
    fs::copy(path.join("figs/pic.jpg"), path.join("figs/pic.png")).unwrap();
    assets.exact_looked = None;
    assets.revalidate_exact_ready(&session);
    assert!(assets.ready.get(&exact).is_none() && assets.ready.generation > generation);
    assert!(assets.errors.contains_key(&exact));

    session.open_file(path.join("other.tex")).unwrap();
    session.open_file(path.join("main.tex")).unwrap();
    let current = start(&mut assets, &request(&session));
    finish(&mut assets, &ctx, &path, &mut session);
    assert!(assets.ready.get(&current).is_none());
    assert!(assets.errors.contains_key(&current));
    assert!(assets.exact_pins.contains_key(&current));
}

#[test]
fn exact_asset_renderer_root_switch_drains_cancelled_worker_before_latest() {
    let (_first_root, first, first_session) = fixture(true);
    let (_second_root, second, mut second_session) = fixture(true);
    let (_third_root, third, mut third_session) = fixture(true);
    let ctx = egui::Context::default();
    let first_request = request(&first_session);
    let mut assets = Assets { root: Some(first.clone()), ..Assets::default() };
    let old = start(&mut assets, &first_request);
    let pin = first_session.pin_exact_graphic(&first_request).unwrap();
    assets.exact_pins.insert(old.clone(), pin.clone());
    assets.known.insert(old.clone());
    assets.queue.clear();
    // A controlled receiver models an already-reading/decoding exact worker
    // whose completion cannot be preempted, with a real selected pin.
    let (tx, rx) = channel();
    let cancel = Arc::new(AtomicBool::new(false));
    assets.job = Some(Job { asset: old.clone(), cancel: cancel.clone(), rx });

    let middle = start(&mut assets, &request(&second_session));
    step(&mut assets, &ctx, &second, &mut second_session);
    assert!(cancel.load(Ordering::Relaxed));
    assert!(assets.job.as_ref().is_some_and(|job| job.asset == old));
    assert!(!assets.exact_pins.contains_key(&middle));
    let latest = start(&mut assets, &request(&third_session));
    step(&mut assets, &ctx, &third, &mut third_session);
    assert!(assets.job.as_ref().is_some_and(|job| job.asset == old));
    assert!(!assets.exact_pins.contains_key(&latest));
    assert!(!assets.ready.pictures.contains_key(&old));

    // As in the real worker, release the worker-held descriptor before
    // delivering completion. The stale image is discarded; only the latest
    // real exact worker is allowed to run.
    drop(pin);
    tx.send(Ok(ColorImage::new([1, 1], vec![crate::theme::ink(255)]))).unwrap();
    step(&mut assets, &ctx, &third, &mut third_session);
    assert!(assets.job.as_ref().is_some_and(|job| job.asset == latest));
    finish(&mut assets, &ctx, &third, &mut third_session);
    assert!(assets.ready.get(&latest).is_some());
    assert!(assets.ready.get(&old).is_none() && assets.ready.get(&middle).is_none());
    assert_eq!(assets.exact_pins.len(), 1);
}
