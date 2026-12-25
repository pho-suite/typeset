//! Dashboard R0: real, integrated-chrome shell on a disposable registry.
//! Captures measure the existing UI, not an approval of clipping or native behaviour.
use super::*;
use egui::Role;
use std::collections::BTreeMap;

type H = Harness<'static, PhoTypesetApp>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Empty,
    Projects,
    NoResults,
    Tag,
    Dirty,
}

const TITLES: [&str; 4] = ["Paper Atlas", "Field Notes", "Archived Study", "Trashed Draft"];
const FILE: &str = "\\documentclass{article}\n\\begin{document}\nLocal fixture\n\\end{document}\n";
const INSERT: &str = "% unsaved fixture\n";

struct LibraryFixture {
    _dir: tempfile::TempDir,
    registry: PathBuf,
    projects: PathBuf,
    before: Vec<pho_typeset_project::ProjectRecord>,
    bytes: Vec<u8>,
    revision: u64,
}

impl LibraryFixture {
    fn make(view: View) -> (Self, PhoTypesetApp) {
        let dir = tempfile::tempdir().unwrap();
        // Registry and Session canonicalize roots internally, including a
        // symlinked temp base and Windows verbatim paths.
        let base = dir.path().canonicalize().unwrap();
        let projects = base.join("projects");
        fs::create_dir(&projects).unwrap();
        let lib = base.join("registry");
        let registry = lib.join("projects.json");
        let mut app = PhoTypesetApp::empty();
        app.autosave = false;
        app.build_on_save = false;
        app.session = Session::with_recovery(base.join("recovery"));
        app.line_editor = Some(line_editor::LineEditor::default());
        let mut store = ProjectStore::open(&lib).unwrap();
        if view != View::Empty {
            for (i, title) in TITLES.iter().enumerate() {
                let root = projects.join(title);
                fs::create_dir(&root).unwrap();
                fs::write(root.join("main.tex"), FILE).unwrap();
                let id = store.upsert(&root, Some((*title).into())).unwrap().id.clone();
                match i {
                    0 => store.add_tag(&id, "Research").unwrap(),
                    1 => store.add_tag(&id, "Draft").unwrap(),
                    2 => store.archive(&id).unwrap(),
                    _ => store.trash(&id).unwrap(),
                }
            }
        }
        if view == View::Dirty {
            assert!(app.open_project(projects.join(TITLES[0]), None, false));
            app.session.execute("file.insert", &json!({"offset":0,"text":INSERT})).unwrap();
        }
        // Fixture dates have a distinct order under both sort keys. The title
        // and the actual local path remain distinct; the live date labels are relative.
        let mut before = store.list().to_vec();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        for (i, r) in before.iter_mut().enumerate() {
            r.modified_at = now - (i as u64 + 1) * 86400 - 1800;
            r.last_opened_at = r.modified_at;
            r.created_at = now - 30 * 86400;
        }
        drop(store);
        let bytes = serde_json::to_vec_pretty(&before).unwrap();
        fs::write(&registry, &bytes).unwrap();
        app.store = Some(ProjectStore::open(&lib).unwrap());
        app.enter_dashboard();
        app.toast = None;
        app.external_check_due = Some(Instant::now() + Duration::from_secs(60));
        let revision = app.session.revision();
        (Self { _dir: dir, registry, projects, before, bytes, revision }, app)
    }
    fn verify(&self, app: &PhoTypesetApp, view: View, resumed: bool) {
        assert!(!app.autosave && !app.build_trusted && !app.build_on_save && !app.session.status().is_running());
        assert!(app.pending.is_none() && !app.quit_approved && app.pending_pdf_load.is_none());
        assert_eq!(app.screen, if resumed { Screen::Editor } else { Screen::Dashboard });
        assert_eq!(app.session.revision(), self.revision);
        assert_eq!(fs::read_dir(&self.projects).unwrap().count(), self.before.len());
        for r in &self.before {
            assert_eq!(fs::read_dir(&r.root).unwrap().count(), 1, "source tree changed");
            assert_eq!(fs::read_to_string(r.root.join("main.tex")).unwrap(), FILE);
        }
        let store = app.store.as_ref().unwrap();
        if resumed {
            // Resume refreshes the active registry record. The existing handler
            // may update only that record's last-opened time and directory mtime.
            let mut after = store.list().to_vec();
            assert_eq!(after.len(), self.before.len());
            let disk: Vec<pho_typeset_project::ProjectRecord> = serde_json::from_slice(&fs::read(&self.registry).unwrap()).unwrap();
            assert_eq!(after, disk);
            assert_eq!(after[0].root, self.before[0].root);
            after[0].last_opened_at = self.before[0].last_opened_at;
            after[0].modified_at = self.before[0].modified_at;
            assert_eq!(after, self.before);
        } else {
            assert_eq!(store.list(), self.before);
            assert_eq!(fs::read(&self.registry).unwrap(), self.bytes);
        }
        if view == View::Dirty {
            let d = app.session.active_document().unwrap();
            assert!(d.dirty && d.relative == "main.tex");
            assert_eq!(d.path, self.before[0].root.join("main.tex"));
            assert_eq!(d.text, format!("{INSERT}{FILE}"));
        } else {
            assert!(app.session.project().is_none() && app.session.active_document().is_none());
        }
    }
}

fn settle(h: &mut H) {
    for _ in 0..5 {
        step(h)
    }
}
fn event(h: &mut H, e: egui::Event) {
    h.input_mut().events.push(e);
    settle(h);
}
fn shell(c: Case, view: View, raster: bool) -> (LibraryFixture, H) {
    assert!(i18n::set_language(c.language));
    let (fixture, app) = LibraryFixture::make(view);
    let ctx = crate::snapshots::context();
    crate::window_chrome::configure_for_test(&ctx, true, false);
    let b = Harness::builder()
        .with_context(ctx)
        .with_theme(c.theme)
        .with_pixels_per_point(c.scale())
        .with_size(vec2(c.width as f32, c.height as f32))
        .with_step_dt(1. / 60.)
        .with_render_cursor(false);
    let b = if raster { b.wgpu() } else { b };
    let mut frame = eframe::Frame::_new_kittest();
    let mut h = b.build_ui_state(
        move |ui, app: &mut PhoTypesetApp| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
        },
        app,
    );
    let v = h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
    v.native_pixels_per_point = Some(c.scale());
    v.focused = Some(true);
    v.maximized = Some(false);
    v.minimized = Some(false);
    v.fullscreen = Some(false);
    v.monitor_size = Some(vec2(2560., 1440.));
    settle(&mut h);
    assert_eq!(h.ctx.viewport_rect().size(), vec2(c.width as f32, c.height as f32));
    assert_eq!(h.ctx.pixels_per_point(), c.scale());
    assert_eq!(h.ctx.global_style().visuals.dark_mode, c.theme == egui::Theme::Dark);
    assert_eq!(i18n::language(), c.language);
    assert!(crate::window_chrome::active(&h.ctx));
    if view == View::NoResults {
        tap(&mut h, Role::TextInput, i18n::t("Search projects"));
        event(&mut h, egui::Event::Text("nonexistent-synthetic-title".into()));
    } else if view == View::Tag {
        tap(&mut h, Role::ListItem, "Research (1)");
    }
    // Park pointer away from buttons after real input, leaving the filtered
    // state intact; do not compare clock-dependent caret or path text pixels.
    event(&mut h, egui::Event::PointerGone);
    let deadline = Instant::now() + Duration::from_secs(8);
    while !h.state().dashboard.qa_thumbnails_idle(&fixture.before) {
        assert!(Instant::now() < deadline, "synthetic thumbnail placeholders did not settle");
        step(&mut h);
        std::thread::sleep(Duration::from_millis(3));
    }
    settle(&mut h);
    fixture.verify(h.state(), view, false);
    (fixture, h)
}

#[derive(Clone, Copy)]
struct Control {
    at: egui::Rect,
    rect: egui::Rect,
    hit: egui::Rect,
}
fn arr(r: egui::Rect) -> Value {
    json!([r.left(), r.top(), r.right(), r.bottom()])
}
fn controls(h: &H, role: Role, label: &str) -> Vec<Control> {
    let mut controls = Vec::new();
    for n in h.query_all_by_role_and_label(role, label) {
        if n.accesskit_node().label().as_deref() != Some(label) {
            continue;
        }
        assert!(!n.accesskit_node().is_disabled(), "{label} disabled");
        let (identity, tree) = n.accesskit_node().locate();
        assert_eq!(tree, egui::accesskit::TreeId::ROOT);
        let id = h.ctx.memory(|m| m.focus_candidates().iter().find(|f| f.id.accesskit_id() == identity).map(|f| f.id));
        let w = id.and_then(|id| h.ctx.widget_rect_last_pass(id)).unwrap_or_else(|| panic!("missing registered widget {role:?} {label:?}"));
        assert!(w.enabled && w.sense.interactive() && w.rect.is_positive() && w.rect.is_finite());
        controls.push(Control { at: n.rect(), rect: w.rect, hit: w.interact_rect });
    }
    controls.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    controls
}
fn one(h: &H, role: Role, label: &str) -> Control {
    let nodes = controls(h, role, label);
    assert_eq!(nodes.len(), 1, "{role:?} {label:?}");
    nodes[0]
}
fn tap(h: &mut H, role: Role, label: &str) {
    let w = one(h, role, label);
    let p = w.rect.center();
    assert!(w.hit.contains(p) && h.ctx.content_rect().contains(p), "unreachable {label}: {:?} {:?}", w.rect, w.hit);
    event(h, egui::Event::PointerMoved(p));
    for pressed in [true, false] {
        event(h, egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
}
fn label(pattern: &'static str, name: &str) -> String {
    i18n::tf(pattern, &[(if pattern.contains("{file}") { "file" } else { "title" }, name)])
}
fn row(h: &H, name: &str) -> Control {
    one(h, Role::Link, &label("Open {title}", name))
}
fn observe(h: &H, view: View) -> Value {
    let viewport = h.ctx.content_rect();
    let mut widgets = BTreeMap::new();
    let mut record = |key: &str, w: Control| {
        let fully_visible = viewport.expand(0.5).contains_rect(w.rect) && w.hit.expand(0.5).contains_rect(w.rect);
        widgets.insert(
            key.to_owned(),
            json!({
                "at": arr(w.at), "widget": arr(w.rect), "hit": w.hit.is_positive().then(|| arr(w.hit)),
                "fully_visible": fully_visible,
                "center_reachable": viewport.contains(w.rect.center()) && w.hit.contains(w.rect.center()),
            }),
        );
    };
    let search = one(h, Role::TextInput, i18n::t("Search projects"));
    record("search", search);
    let new = controls(h, Role::Button, i18n::t("New project"));
    assert_eq!(new.len(), if view == View::Empty { 2 } else { 1 });
    record("header_new", new[0]);
    if new.len() > 1 {
        record("empty_new", new[1]);
    }
    let resume = controls(h, Role::Button, i18n::t("Back to editor"));
    assert_eq!(resume.len(), usize::from(view == View::Dirty));
    if let Some(w) = resume.first() {
        record("resume", *w);
    }
    for s in ["All projects", "Recent projects", "Favorites", "Templates", "Workspace", "Archive", "Trash"] {
        record(s, one(h, Role::ListItem, i18n::t(s)));
    }
    let mut visible = 0;
    for (i, name) in TITLES.iter().enumerate() {
        let expected = match view {
            View::Empty | View::NoResults => false,
            View::Tag => i == 0,
            _ => i < 3,
        };
        let links = controls(h, Role::Link, &label("Open {title}", name));
        assert_eq!(links.len(), usize::from(expected), "wrong All/filter/Trash membership: {name}");
        if expected {
            visible += 1;
            record(&format!("row_{i}_title"), links[0]);
            record(&format!("row_{i}_select"), one(h, Role::CheckBox, &label("Select {title}", name)));
            record(&format!("row_{i}_menu"), one(h, Role::Button, &label("Actions for {file}", name)));
        }
    }
    if visible > 0 {
        for (r, s) in [(Role::Button, "Title"), (Role::Button, "Last modified"), (Role::CheckBox, "Select all projects")] {
            record(s, one(h, r, i18n::t(s)));
        }
    }
    if view == View::NoResults {
        assert_eq!(
            h.get_by_role_and_label(Role::TextInput, i18n::t("Search projects")).accesskit_node().value().as_deref(),
            Some("nonexistent-synthetic-title")
        );
    }
    if view == View::Tag {
        assert_eq!(h.get_by_role_and_label(Role::ListItem, "Research (1)").accesskit_node().is_selected(), Some(true));
        record("clear_tag", one(h, Role::Button, i18n::t("Clear tag filter")));
    }
    json!({"widgets":widgets,"visible_rows":visible,"header_gap":new[0].rect.left()-search.rect.right()})
}

#[test]
fn vux0b4_dashboard_geometry_and_interactions() {
    let mut matrix = cases(&COMPACT, &[100, 125, 150]);
    matrix.extend(cases(&[(1920, 1080)], &[100]));
    assert_eq!(matrix.len(), 28);
    let (mut paths, mut resumes) = (0, 0);
    for c in matrix {
        let (f, mut h) = shell(c, View::Projects, false);
        let m = observe(&h, View::Projects);
        eprintln!("dashboard geometry {} {m}", c.name());
        if c.percent == 100 && c.width != 1024 {
            assert!(row(&h, TITLES[0]).rect.top() < row(&h, TITLES[2]).rect.top());
            tap(&mut h, Role::Button, i18n::t("Title"));
            assert!(row(&h, TITLES[2]).rect.top() < row(&h, TITLES[1]).rect.top() && row(&h, TITLES[1]).rect.top() < row(&h, TITLES[0]).rect.top());
            tap(&mut h, Role::Button, i18n::t("Last modified"));
            assert!(row(&h, TITLES[0]).rect.top() < row(&h, TITLES[2]).rect.top());
            let checkbox = label("Select {title}", TITLES[0]);
            let selection = |h: &H| h.get_by_role_and_label(Role::CheckBox, &checkbox).accesskit_node().toggled();
            assert_eq!(selection(&h), Some(egui::accesskit::Toggled::False));
            tap(&mut h, Role::CheckBox, &checkbox);
            assert_eq!(selection(&h), Some(egui::accesskit::Toggled::True));
            tap(&mut h, Role::Button, i18n::t("Clear selection"));
            assert_eq!(selection(&h), Some(egui::accesskit::Toggled::False));
            assert!(h.query_by_role_and_label(Role::Button, i18n::t("Clear selection")).is_none());
            tap(&mut h, Role::ListItem, "Research (1)");
            observe(&h, View::Tag);
            tap(&mut h, Role::Button, i18n::t("Clear tag filter"));
            assert_eq!(h.get_by_role_and_label(Role::ListItem, "Research (1)").accesskit_node().is_selected(), Some(false));
            observe(&h, View::Projects);
            tap(&mut h, Role::TextInput, i18n::t("Search projects"));
            event(&mut h, egui::Event::Text("nonexistent-synthetic-title".into()));
            observe(&h, View::NoResults);
            tap(&mut h, Role::Button, i18n::t("New project"));
            assert!(h.state().host_has_dialog(dialogs::NEW_PROJECT));
            tap(&mut h, Role::Button, i18n::t("Cancel"));
            assert!(!h.state().host_has_dialog(dialogs::NEW_PROJECT));
            f.verify(h.state(), View::Projects, false);
            paths += 1;
        }
        if c.percent == 100 && c.width == 900 {
            let (f, mut h) = shell(c, View::Dirty, false);
            observe(&h, View::Dirty);
            tap(&mut h, Role::Button, i18n::t("Back to editor"));
            f.verify(h.state(), View::Dirty, true);
            resumes += 1;
        }
    }
    assert_eq!((paths, resumes), (8, 4));
    assert!(i18n::set_language("en"));
}

#[test]
#[ignore = "writes Dashboard R0 synthetic evidence into a fresh private directory"]
fn vux0b4_dashboard_pictures() {
    assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some() && std::env::var_os("UPDATE_SNAPSHOTS").is_none());
    let out = PathBuf::from(std::env::var_os("VUX0B4_DASHBOARD_PICTURES").expect("set private dashboard output"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    assert!(fs::symlink_metadata(&root).unwrap().is_dir());
    let meta = fs::symlink_metadata(&out).unwrap();
    assert!(meta.is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(meta.permissions().mode() & 0o077, 0);
    }
    let out = out.canonicalize().unwrap();
    assert_eq!(out.parent(), Some(root.canonicalize().unwrap().as_path()));
    assert!(out.file_name().unwrap().to_string_lossy().starts_with("vux0b4-dashboard-") && fs::read_dir(&out).unwrap().next().is_none());
    let mut matrix = Vec::new();
    for (view, size) in [
        (View::Empty, (900, 600)),
        (View::Projects, (900, 600)),
        (View::Projects, (1920, 1080)),
        (View::NoResults, (900, 600)),
        (View::Tag, (900, 600)),
        (View::Dirty, (900, 600)),
    ] {
        matrix.extend(cases(&[size], &[100]).into_iter().map(|c| (view, c)));
    }
    matrix.extend(cases(&[(900, 600)], &[125, 150]).into_iter().map(|c| (View::Projects, c)));
    assert_eq!(matrix.len(), 32);
    let _gpu = crate::snapshots::gpu_lock();
    for (view, c) in matrix {
        let (f, mut h) = shell(c, view, true);
        let geometry = observe(&h, view);
        let image = crate::snapshots::render(&mut h).expect("requires real renderer");
        assert_eq!(image.dimensions(), (c.width * c.percent / 100, c.height * c.percent / 100));
        f.verify(h.state(), view, false);
        let id = format!("dashboard-{view:?}-{}", c.name());
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(out.join(format!("{id}.png"))).unwrap();
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        file.flush().unwrap();
        let mut data = c.metadata();
        data["case"] = json!(id);
        data["state"] = json!(format!("{view:?}"));
        data["geometry"] = geometry;
        write_json(&out.join(format!("{id}.json")), &data);
    }
    assert!(i18n::set_language("en"));
}

#[path = "vux3a_dashboard_qa.rs"]
mod polish;
