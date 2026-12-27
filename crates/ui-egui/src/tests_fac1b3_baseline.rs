//! FAC1b3 baseline: real queued UI builds, fake compiler only.
//! The child owns environment and fixtures; no runtime test seam or real tool.
use super::*;
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

const PROBES: [&str; 7] = ["latexmk", "pdflatex", "xelatex", "lualatex", "bibtex", "biber", "typst"];
const VERSION_ONLY: &str = r#"#!/bin/sh
case "$*" in
  '--version') printf '%s\n' 'PHO FAC1b3 synthetic tool' ;;
  *) exit 96 ;;
esac
"#;
const LATEXMK: &str = r#"#!/bin/sh
set -eu
case "$*" in
  '-norc -v') printf '%s\n' 'PHO FAC1b3 synthetic latexmk'; exit 0 ;;
esac
[ "$PWD" = "$PHO_FAC1B3_ROOT/project" ]
out=''
for arg; do
  case "$arg" in -outdir=*) out=${arg#-outdir=} ;; esac
done
[ -n "$out" ] && [ -d "$out" ]
case "$out" in "$PWD"/*) ;; *) exit 97 ;; esac
IFS= read -r source < other.tex
case "$source" in X|Y) ;; *) exit 98 ;; esac
if [ -e "$PHO_FAC1B3_ROOT/A.read" ]; then
  [ ! -e "$PHO_FAC1B3_ROOT/B.read" ]
  run=B
else
  run=A
fi
# Read acknowledgement precedes output and records exactly what this process
# read. No time-based ordering: the owner stops polling until B is observed.
printf '%s\n' "$source" > "$PHO_FAC1B3_ROOT/$run.read"
/bin/cp "$PHO_FAC1B3_ROOT/$source.pdf" "$out/main.pdf"
printf 'Fixture %s observed %s\n' "$run" "$source" > "$out/main.log"
printf 'Fixture %s bibliography\n' "$run" > "$out/main.blg"
/bin/cp "$PHO_FAC1B3_ROOT/$source.synctex" "$out/main.synctex.gz"
"#;

fn isolated(mode: &str) {
    let root = tempfile::tempdir().expect("private FAC1b3 fixture");
    let root = root.path().canonicalize().unwrap();
    for dir in ["tmp", "home", "cache", "config", "state", "data", "runtime", "fake-bin", "project"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    let bin = root.join("fake-bin");
    for name in PROBES {
        let path = bin.join(name);
        fs::write(&path, if name == "latexmk" { LATEXMK } else { VERSION_ONLY }).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    // Optional inspection tools must not find the real CLI in this child.
    for name in ["git", "gh"] {
        let path = bin.join(name);
        fs::write(&path, "#!/bin/sh\nexit 96\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fs::write(root.join("X.pdf"), synthetic_preview_pdf(1)).unwrap();
    fs::write(root.join("Y.pdf"), synthetic_preview_pdf(2)).unwrap();
    for (source, page) in [("X", 1), ("Y", 2)] {
        fs::write(
            root.join(format!("{source}.synctex")),
            format!("Input:1:./main.tex\nContent:\n{{{page}\nh1,7:1000000,2000000:300000,100000,0\n}}{page}\n"),
        )
        .unwrap();
    }
    let child = format!("{}::fac1b3_child", module_path!().split_once("::").unwrap().1);
    let mut process = Command::new(std::env::current_exe().unwrap())
        .env_clear()
        .current_dir(&root)
        .args(["--ignored", "--exact", &child, "--test-threads=1", "--nocapture"])
        .env("PATH", &bin)
        .env("TMPDIR", root.join("tmp"))
        .env("HOME", root.join("home"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("denied-session.sock").display()))
        .env("DBUS_SYSTEM_BUS_ADDRESS", format!("unix:path={}", root.join("denied-system.sock").display()))
        .env("LANG", "C.UTF-8")
        .env("PHO_FAC1B3_ROOT", &root)
        .env("PHO_FAC1B3_MODE", mode)
        .spawn()
        .expect("exact fake-compiler child");
    let deadline = Instant::now() + Duration::from_secs(100);
    let status = loop {
        if let Some(status) = process.try_wait().expect("wait for isolated child") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = process.kill();
            let _ = process.wait();
            panic!("isolated fake-compiler child timed out");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "isolated {mode} child failed");
    assert_eq!(fs::read_to_string(root.join("passed")).unwrap(), mode, "exact child completed assertions");
}

#[test]
fn fac1b3_queued_stable_input_control() {
    isolated("stable");
}

#[test]
fn fac1b3_queued_changed_input_restored_before_poll_is_not_current() {
    isolated("changed");
}

/// Poll only a fixture acknowledgement, never the Session scheduler.
fn await_read(root: &Path, name: &str, expected: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    let path = root.join(name);
    loop {
        if fs::read_to_string(&path).is_ok_and(|value| value == format!("{expected}\n")) {
            return;
        }
        assert!(Instant::now() < deadline, "fixture did not acknowledge {name}={expected}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "re-exec only with private fake-compiler environment"]
fn fac1b3_child() {
    let root = PathBuf::from(std::env::var_os("PHO_FAC1B3_ROOT").expect("isolated parent required"));
    let mode = std::env::var("PHO_FAC1B3_MODE").unwrap();
    assert!(matches!(mode.as_str(), "stable" | "changed"));
    let bin = root.join("fake-bin");
    assert_eq!(std::env::var_os("PATH").unwrap(), bin.as_os_str());
    for name in PROBES {
        let path = bin.join(name);
        let info = fs::symlink_metadata(&path).unwrap();
        assert!(info.is_file() && info.permissions().mode() & 0o100 != 0);
        assert_eq!(fs::read_to_string(path).unwrap(), if name == "latexmk" { LATEXMK } else { VERSION_ONLY });
    }
    assert!(i18n::set_language("en"));
    let project = root.join("project");
    let main = project.join("main.tex");
    let other = project.join("other.tex");
    fs::write(&main, "\\documentclass{article}\n\\begin{document}\n\\input{other}\n\\end{document}\n").unwrap();
    fs::write(&other, "X\n").unwrap();
    let ctx = host_context();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(project, Some("main.tex".into()), false));
    app.build_trusted = true;
    app.build_retex = false;
    app.session.set_engine(Some(Engine::Latexmk));
    // Verify every resolved executable before starting any real BuildRun.
    let tools = app.session.toolchain();
    for (name, tool) in
        PROBES.into_iter().zip([&tools.latexmk, &tools.pdflatex, &tools.xelatex, &tools.lualatex, &tools.bibtex, &tools.biber, &tools.typst])
    {
        assert_eq!(tool.as_ref().unwrap().path, bin.join(name));
    }
    let artifacts = pho_typeset_build::artifact_paths(app.session.project().unwrap()).unwrap();
    let initial = app.session.pdf_source_fingerprint().unwrap();
    assert!(!artifacts.pdf_path.exists());

    // A exists and has read X. The owner has not polled its worker.
    app.run_build(false);
    assert_eq!(app.session.status(), BuildStatus::Running);
    await_read(&root, "A.read", "X");
    assert!(!artifacts.pdf_path.exists());
    // B is accepted while A is still owned, and queues behind A.
    app.run_build(false);
    assert_eq!(app.session.status(), BuildStatus::Cancelling);
    assert_eq!(app.session.pdf_source_fingerprint().unwrap(), initial);
    assert!(!root.join("B.read").exists());
    let observed = if mode == "changed" { "Y" } else { "X" };
    fs::write(&other, format!("{observed}\n")).unwrap();
    assert_eq!(app.session.pdf_source_fingerprint().unwrap() == initial, mode == "stable");

    // Drain only A until the queued B really starts. No B owner poll is
    // allowed before its read acknowledgement and the restoration to X.
    let deadline = Instant::now() + Duration::from_secs(20);
    while app.session.status() == BuildStatus::Cancelling && Instant::now() < deadline {
        app.poll_build(&ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(app.session.status(), BuildStatus::Running);
    await_read(&root, "B.read", observed);
    assert!(!artifacts.pdf_path.exists(), "neither A nor unpolled B published");
    fs::write(&other, "X\n").unwrap();
    assert_eq!(app.session.pdf_source_fingerprint().unwrap(), initial);

    let deadline = Instant::now() + Duration::from_secs(20);
    while app.session.has_build_worker() && Instant::now() < deadline {
        app.poll_build(&ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!app.session.has_build_worker());
    assert_eq!(app.session.status(), BuildStatus::Succeeded, "{}", app.session.log_text());
    wait_pdf_preview(&mut app);
    let expected_pdf = fs::read(root.join(format!("{observed}.pdf"))).unwrap();
    let page = if mode == "changed" { 2 } else { 1 };
    assert_eq!(fs::read(&artifacts.pdf_path).unwrap(), expected_pdf);
    assert_eq!(app.pdf.page_count(), page as usize);
    assert_eq!(app.session.last_good_pdf(), Some(artifacts.pdf_path.as_path()));
    assert!(app.session.log_text().contains(&format!("Fixture B observed {observed}")));
    assert_eq!(fs::read_to_string(&artifacts.bibliography_log_path).unwrap(), "Fixture B bibliography\n");
    assert_eq!(fs::read(&artifacts.synctex_path).unwrap(), fs::read(root.join(format!("{observed}.synctex"))).unwrap());
    assert_eq!(app.session.sync_forward(&main, 7).found().unwrap().page, page);
    assert!(app.current_pdf_key().is_some());
    assert!(!app.session.build_publication_unverified());
    assert!(!app.any_dirty());
    app.refresh_pdf_freshness();
    if mode == "changed" {
        // On the known-red baseline do not invoke native Save dialog.
        // The fixed stale path may be exercised and cancelled safely.
        if app.pdf_freshness != PdfFreshness::UpToDate {
            app.sync_forward();
            assert!(app.toast.as_ref().is_some_and(|toast| toast.error && toast.message.contains("not current")));
            assert!(app.can_export_preview(), "stale source with intact accepted PDF bytes remains deliberately exportable");
            app.export_pdf(&ctx);
            assert!(matches!(app.pending.as_ref().map(|pending| &pending.confirmation), Some(Confirmation::ExportStalePdf { .. })));
            app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
        }
        assert_eq!(app.pdf_freshness, PdfFreshness::Outdated, "B read Y, but the restored request sample X must not mark its PDF Current");
    } else {
        assert_eq!(app.pdf_freshness, PdfFreshness::UpToDate);
        app.load_pdf();
        wait_pdf_preview(&mut app);
        assert_eq!(app.pdf_freshness, PdfFreshness::Unverified, "manual disk reload is still not a build receipt");
    }
    fs::write(root.join("passed"), mode).unwrap();
}
