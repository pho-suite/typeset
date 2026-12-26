//! Actual application Visual routing, synthetic assets only (R2a/Linux).
use super::*;

const SOURCE: &str = "\\begin{document}\n\\includegraphics{figs/pic.png}\n\\end{document}\n";

fn fixture(text: &str, exists: bool) -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp) {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("figs")).unwrap();
    std::fs::write(root.path().join("main.tex"), text).unwrap();
    std::fs::write(root.path().join("other.tex"), text).unwrap();
    image::RgbImage::from_pixel(4, 4, image::Rgb([90, 70, 50])).save(root.path().join("figs/pic.jpg")).unwrap();
    if exists {
        image::RgbaImage::from_pixel(4, 4, image::Rgba([12, 34, 56, 255])).save(root.path().join("figs/pic.png")).unwrap();
    }
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(private.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), Some(PathBuf::from("main.tex")), false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    (root, private, app)
}

fn step(frames: &mut Frames, app: &mut PhoTypesetApp) {
    frames.step(app, vec![]);
    frames.step(app, vec![]);
}

fn wait_picture(frames: &mut Frames, app: &mut PhoTypesetApp) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !app.visual_assets.exact_ready_for_test() || !app.visual_editor.exact_picture_block_for_test() {
        assert!(std::time::Instant::now() < deadline, "exact asset did not reach actual Visual layout");
        step(frames, app);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn exact_asset_actual_visual_root_main_and_activation_routes() {
    assert!(i18n::set_language("en"));
    let (root, _private, mut app) = fixture(SOURCE, true);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    let revision = app.session.revision();
    let pdf = app.pdf.interaction_generation();
    wait_picture(&mut frames, &mut app);
    let initial = app.visual_assets.exact_requests_for_test();
    assert_eq!(initial.len(), 1);
    assert!(!app.visual_assets.legacy_graphic_for_test());
    assert!(!app.session.active_document().unwrap().dirty);
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.pdf.interaction_generation(), pdf);

    app.session.open_file(root.path().join("other.tex")).unwrap();
    step(&mut frames, &mut app);
    assert!(app.visual_assets.exact_requests_for_test().is_empty());
    assert!(!app.visual_assets.exact_ready_for_test());
    assert!(app.visual_assets.legacy_graphic_for_test());

    app.session.open_file(root.path().join("main.tex")).unwrap();
    wait_picture(&mut frames, &mut app);
    let current = app.visual_assets.exact_requests_for_test();
    assert_eq!(current.len(), 1);
    assert_ne!(initial[0].context.activation, current[0].context.activation);
    assert!(!app.visual_assets.legacy_graphic_for_test());
    app.editor_mode = EditorMode::Source;
    step(&mut frames, &mut app);
    assert!(app.visual_assets.exact_requests_for_test().is_empty());
    assert!(!app.visual_assets.exact_ready_for_test());
    let file = root.path().join("figs/pic.png");
    std::fs::rename(&file, root.path().join("figs/old.png")).unwrap();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([12, 34, 56, 255])).save(&file).unwrap();
    app.editor_mode = EditorMode::Visual;
    step(&mut frames, &mut app);
    let after_code = app.visual_assets.exact_requests_for_test();
    assert_eq!(after_code, current); // No source/session-generation change.
    assert!(!app.visual_assets.exact_ready_for_test());
    assert!(!app.visual_editor.exact_picture_block_for_test());
    assert!(app.visual_assets.errors().next().is_some());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
}

#[test]
fn exact_asset_actual_visual_missing_sibling_no_picture_and_detokenize_inert() {
    assert!(i18n::set_language("en"));
    let (_root, _private, mut app) = fixture(SOURCE, false);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    step(&mut frames, &mut app);
    assert_eq!(app.visual_assets.exact_requests_for_test().len(), 1);
    assert!(!app.visual_assets.legacy_graphic_for_test());
    assert!(!app.visual_assets.exact_ready_for_test());
    assert!(!app.visual_editor.exact_picture_block_for_test());
    assert!(app.visual_assets.errors().next().is_some());
    let text = SOURCE.replace("figs/pic.png", "\\detokenize{figs/pic.png}");
    let (_root, _private, mut app) = fixture(&text, true);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    step(&mut frames, &mut app);
    assert!(!app.visual_assets.has_graphic_request());
    assert!(!app.visual_assets.exact_ready_for_test());

    // The preexisting extensionless renderer is outside the new strict scope.
    let text = SOURCE.replace("figs/pic.png", "figs/pic");
    let (_root, _private, mut app) = fixture(&text, true);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    step(&mut frames, &mut app);
    assert!(app.visual_assets.exact_requests_for_test().is_empty());
    assert!(app.visual_assets.legacy_graphic_for_test());
}
