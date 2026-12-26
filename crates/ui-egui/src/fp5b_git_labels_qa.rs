//! FP5b R1: actual menu/AT navigation into the existing Git dialog, with
//! disposable fixtures and a fake CLI. No real Git, forge or network action.
use super::*;
use std::os::unix::fs::PermissionsExt;

// Only the exact local inspection argv are implemented. Any other call is
// recorded and refused; neither script can execute a real Git or forge CLI.
const GIT: &str = r#"#!/bin/sh
printf 'git\t%s\t%s\n' "$PWD" "$*" >> "$PHO_FP5B_CALLS"
[ "$PHO_FP5B_MODE" != unavailable ] || exit 127
case "$*" in
  '--version') printf '%s\n' 'git version synthetic' ;;
  'rev-parse --show-toplevel') [ "$PHO_FP5B_MODE" = repository ] || exit 1; printf '%s\n' "$PWD" ;;
  'status --short --branch') printf '%s\n' '## main' ;;
  'diff --stat'|'diff --no-color --no-ext-diff'|'diff --cached --no-color --no-ext-diff') ;;
  'log -10 --format=%h %ad %s --date=short') printf '%s\n' 'abc1234 2026-12-25 Synthetic' ;;
  'rev-parse --abbrev-ref HEAD') printf '%s\n' main ;;
  'branch --format=%(refname:short)') printf '%s\n' main topic ;;
  'remote -v') printf 'origin\thttps://github.com/example/pho-fp5b-synthetic.git (fetch)\n' ;;
  'rev-parse --abbrev-ref --symbolic-full-name @{upstream}') printf '%s\n' origin/main ;;
  'rev-list --left-right --count HEAD...@{upstream}') printf '0\t0\n' ;;
  'branch --remotes --format=%(refname:short)') printf '%s\n' origin/main origin/topic ;;
  *) exit 96 ;;
esac
"#;
const GH: &str = r#"#!/bin/sh
printf 'gh\t%s\t%s\n' "$PWD" "$*" >> "$PHO_FP5B_CALLS"
[ "$*" = '--version' ] || exit 96
printf '%s\n' 'gh version synthetic'
"#;

#[test]
fn fp5b_git_labels_isolated_routes() {
    let mut all_ok = true;
    for mode in ["unavailable", "nonrepository", "repository"] {
        let root = tempfile::tempdir().unwrap();
        for dir in ["tmp", "home", "cache", "config", "state", "data", "runtime", "fake-bin"] {
            fs::create_dir(root.path().join(dir)).unwrap();
        }
        let bin = root.path().join("fake-bin");
        for (name, script) in [("git", GIT), ("gh", GH)] {
            let file = bin.join(name);
            fs::write(&file, script).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let log = root.path().join("calls.tsv");
        fs::write(&log, b"").unwrap();
        let child = format!("{}::fp5b_git_labels_child", module_path!().split_once("::").unwrap().1);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .env_clear()
            .current_dir(root.path())
            .args(["--ignored", "--exact", &child, "--test-threads=1", "--nocapture"])
            .env("PATH", &bin)
            .env("TMPDIR", root.path().join("tmp"))
            .env("HOME", root.path().join("home"))
            .env("XDG_CACHE_HOME", root.path().join("cache"))
            .env("XDG_CONFIG_HOME", root.path().join("config"))
            .env("XDG_STATE_HOME", root.path().join("state"))
            .env("XDG_DATA_HOME", root.path().join("data"))
            .env("XDG_RUNTIME_DIR", root.path().join("runtime"))
            .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.path().join("denied-session.sock").display()))
            .env("DBUS_SYSTEM_BUS_ADDRESS", format!("unix:path={}", root.path().join("denied-system.sock").display()))
            .env("LANG", "C.UTF-8")
            .env("PHO_FP5B_ROOT", root.path())
            .env("PHO_FP5B_CALLS", log)
            .env("PHO_FP5B_MODE", mode)
            .output()
            .expect("exact fake-Git child");
        print!("{}", String::from_utf8_lossy(&result.stdout));
        eprint!("{}", String::from_utf8_lossy(&result.stderr));
        all_ok &= result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed");
    }
    assert!(all_ok, "each isolated synthetic Git presentation scenario must pass");
}

fn labels(h: &MenuHarness) -> Vec<String> {
    let mut pending = vec![h.raw.kittest_state().root()];
    let mut result = Vec::new();
    while let Some(node) = pending.pop() {
        pending.extend(node.children());
        // Plain egui labels expose the text as AccessKit value, whereas
        // controls and dialog titles usually expose an accessible name.
        if let Some(label) = node.label().or_else(|| node.value()) {
            result.push(label.to_owned());
        }
    }
    result
}

fn tree_bytes(root: &Path) -> std::collections::BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut directories = vec![root.to_path_buf()];
    let mut result = std::collections::BTreeMap::new();
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            let value = if kind.is_dir() {
                directories.push(path.clone());
                None
            } else {
                assert!(kind.is_file());
                Some(fs::read(&path).unwrap())
            };
            result.insert(path.strip_prefix(root).unwrap().to_path_buf(), value);
        }
    }
    result
}

#[test]
#[ignore = "internal exact fake-Git child; invoked by the isolation wrapper"]
fn fp5b_git_labels_child() {
    let root = PathBuf::from(std::env::var_os("PHO_FP5B_ROOT").expect("isolated child only"));
    let mode = std::env::var("PHO_FP5B_MODE").unwrap();
    let log = root.join("calls.tsv");
    // Fail before launching anything if not run with the wrapper's fake-only PATH.
    assert_eq!(PathBuf::from(std::env::var_os("PATH").unwrap()), root.join("fake-bin"));
    assert_eq!(PathBuf::from(std::env::var_os("PHO_FP5B_CALLS").unwrap()), log);
    assert_eq!(fs::read_to_string(root.join("fake-bin/git")).unwrap(), GIT);
    assert_eq!(fs::read_to_string(root.join("fake-bin/gh")).unwrap(), GH);
    let root = root.canonicalize().unwrap();
    assert_eq!(std::env::current_dir().unwrap().canonicalize().unwrap(), root);
    let expected: Vec<(&str, &str)> = match mode.as_str() {
        "unavailable" => vec![("git", "--version"), ("git", "rev-parse --show-toplevel")],
        "nonrepository" => vec![("git", "--version"), ("git", "rev-parse --show-toplevel"), ("git", "rev-parse --show-toplevel")],
        "repository" => vec![
            ("git", "--version"),
            ("git", "rev-parse --show-toplevel"),
            ("git", "status --short --branch"),
            ("git", "diff --stat"),
            ("git", "log -10 --format=%h %ad %s --date=short"),
            ("git", "diff --no-color --no-ext-diff"),
            ("git", "diff --cached --no-color --no-ext-diff"),
            ("git", "rev-parse --abbrev-ref HEAD"),
            ("git", "branch --format=%(refname:short)"),
            ("git", "remote -v"),
            ("git", "rev-parse --abbrev-ref --symbolic-full-name @{upstream}"),
            ("git", "rev-list --left-right --count HEAD...@{upstream}"),
            ("git", "branch --remotes --format=%(refname:short)"),
            ("git", "rev-parse --show-toplevel"),
            ("git", "remote -v"),
            ("gh", "--version"),
        ],
        _ => panic!("unknown synthetic mode"),
    };
    let mut previous_calls = fs::read_to_string(&log).unwrap();
    assert!(previous_calls.is_empty());
    let private = crate::library_directory().unwrap();
    assert_eq!(std::env::temp_dir().canonicalize().unwrap(), root.join("tmp"));
    assert!(private.starts_with(std::env::temp_dir()));
    for case in cases(&[(1920, 1080)], &[100]) {
        let fixture = Fixture::new();
        let mut h = MenuHarness::new(case, &fixture, MenuState::Latex, false);
        h.audit_outputs = true;
        let before_calls = fs::read_to_string(&log).unwrap();
        assert_eq!(before_calls, previous_calls, "ordinary project opening/presentation must not run Git");
        let proof = SourceProof::new(h.raw.state());
        let before = tree_bytes(fixture.root.path());
        let private_before = private.is_dir().then(|| tree_bytes(&private));
        let settings_before = h.raw.state().saved_settings.clone();
        let child = open_group(&mut h, RootMenu::File, "Project tools", false);
        assert_eq!(fs::read_to_string(&log).unwrap(), before_calls, "opening menus must not run Git");
        let rows = h.menu(child);
        let target = row(&rows, "Version control…");
        assert!(!target.disabled);
        h.at(target, egui::accesskit::Action::Click);
        assert!(h.raw.state().host_has_dialog("git"));
        assert!(!egui::Popup::is_any_open(&h.raw.ctx));
        let after_calls = fs::read_to_string(&log).unwrap();
        let new_calls = after_calls.strip_prefix(&before_calls).unwrap();
        let project = fixture.project.canonicalize().unwrap();
        let observed: Vec<_> = new_calls
            .lines()
            .map(|line| {
                let mut fields = line.splitn(3, '\t');
                let program = fields.next().unwrap();
                let cwd = Path::new(fields.next().unwrap()).canonicalize().unwrap();
                let args = fields.next().unwrap();
                assert_eq!(cwd, if args == "--version" { root.clone() } else { project.clone() });
                (program, args)
            })
            .collect();
        assert_eq!(observed, expected, "only the known inspection argv are permitted");
        let actual = labels(&h);
        let vi = case.language == "vi";
        let title = if vi { "Quản lý phiên bản Git" } else { "Git version control" };
        let initialize = if vi {
            "Dự án này chưa phải kho Git. Tạo kho sẽ khởi tạo dữ liệu .git trên máy."
        } else {
            "This project is not a Git repository. Creating one initializes local .git metadata."
        };
        let note = if vi {
            "Commit ghi lại các thay đổi đã stage. Fetch, Push và xóa nhánh remote là các thao tác mạng cần xác nhận riêng."
        } else {
            "Commit records staged changes. Fetch, Push and remote branch deletion are separate, confirmed network actions."
        };
        let contains = |label: &str| actual.iter().any(|actual| actual.as_str() == label);
        assert!(contains(title), "{mode} {} actual text: {actual:?}", case.language);
        assert_eq!(contains(initialize), mode == "nonrepository", "{mode} {} actual text: {actual:?}", case.language);
        assert_eq!(contains(note), mode != "unavailable", "{mode} {} actual text: {actual:?}", case.language);
        assert!(!contains("Commits stay local; PHO Typeset does not push or store credentials."));
        assert!(!contains("This project is not a Git repository. Creating one is local and changes no files."));
        if mode == "repository" {
            for name in ["Fetch", "Push", "Delete remote branch", "Check pull request"] {
                assert!(!h.raw.get_by_role_and_label(egui::Role::Button, i18n::t(name)).accesskit_node().is_disabled());
            }
            assert!(h.raw.get_by_role_and_label(egui::Role::Button, i18n::t("Commit")).accesskit_node().is_disabled());
        } else if mode == "nonrepository" {
            assert!(!h.raw.get_by_role_and_label(egui::Role::Button, i18n::t("Create repository")).accesskit_node().is_disabled());
        } else {
            assert!(
                contains(if vi {
                    "Chưa cài Git. Hãy cài rồi mở lại hộp thoại này."
                } else {
                    "Git is not installed. Install it and reopen this dialog."
                }),
                "{mode} {} actual text: {actual:?}",
                case.language
            );
        }
        // Real cancellation; never activate any mutation or network button.
        h.key(egui::Key::Escape);
        assert!(!h.raw.state().host_has_dialog("git"));
        assert_eq!(fs::read_to_string(&log).unwrap(), after_calls, "passive modal and Escape must not launch additional CLI calls");
        proof.unchanged(&h, &fixture, case);
        let app = h.raw.state();
        assert!(!app.git_network_running && !app.git_forge_running && app.git_forge_status.is_none());
        assert!(app.pending.is_none() && !app.session.has_build_worker() && !app.session.needs_recovery_checkpoint());
        assert_eq!(app.session.pending_recovery_count(), 0);
        assert_eq!(app.saved_settings, settings_before);
        assert_eq!(tree_bytes(fixture.root.path()), before);
        assert_eq!(private.is_dir().then(|| tree_bytes(&private)), private_before);
        eprintln!(
            "FP5b verified {mode} {} {} {} local inspection calls, actual menu/AT/Escape, source/private unchanged, no write or network argv",
            case.language,
            case.theme_name(),
            observed.len()
        );
        previous_calls = after_calls;
    }
    assert_eq!(fs::read_to_string(&log).unwrap(), previous_calls);
}
