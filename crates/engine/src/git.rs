//! Optional local Git: a thin wrapper over the `git` program. No network, no credentials, no
//! destructive commands; a project only becomes a repository when the user asks.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

fn run(root: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("git").args(args).current_dir(root).env("GIT_TERMINAL_PROMPT", "0").output().map_err(|error| format!("could not run git: {error}"))
}

/// Whether the `git` program is available.
pub fn available() -> bool {
    Command::new("git").arg("--version").output().is_ok_and(|output| output.status.success())
}

/// Whether `root` itself is the top of a Git work tree. A project nested inside a larger
/// repository is not treated as one, so commits never reach a parent repository.
pub fn is_repository(root: &Path) -> bool {
    run(root, &["rev-parse", "--show-toplevel"]).is_ok_and(|output| {
        output.status.success() && Path::new(String::from_utf8_lossy(&output.stdout).trim()).canonicalize().ok() == root.canonicalize().ok()
    })
}

/// `git status --short --branch` plus the diff stat; read-only.
pub fn status(root: &Path) -> Result<String, String> {
    let status = run(root, &["status", "--short", "--branch"])?;
    let stat = run(root, &["diff", "--stat"])?;
    if !status.status.success() {
        return Err(String::from_utf8_lossy(&status.stderr).trim().to_owned());
    }
    let mut text = String::from_utf8_lossy(&status.stdout).into_owned();
    if stat.status.success() && !stat.stdout.is_empty() {
        text.push('\n');
        text.push_str(&String::from_utf8_lossy(&stat.stdout));
    }
    Ok(text)
}

/// Unstaged differences as a plain unified diff, bounded so a huge file cannot flood the dialog.
pub fn diff(root: &Path) -> Result<String, String> {
    bounded_diff(root, &["diff", "--no-color", "--no-ext-diff"])
}

/// Staged differences (the index against HEAD), bounded like [`diff`].
pub fn diff_staged(root: &Path) -> Result<String, String> {
    bounded_diff(root, &["diff", "--cached", "--no-color", "--no-ext-diff"])
}

fn bounded_diff(root: &Path, args: &[&str]) -> Result<String, String> {
    const LIMIT: usize = 128 * 1024;
    let output = run(root, args)?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if text.len() > LIMIT {
        let mut cut = LIMIT;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push_str("\n… diff truncated");
    }
    Ok(text)
}

/// Recent commits, newest first; read-only and bounded. A repository with no commits is empty.
pub fn history(root: &Path, limit: usize) -> Result<String, String> {
    let limit = format!("-{limit}");
    let output = run(root, &["log", &limit, "--format=%h %ad %s", "--date=short"])?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("does not have any commits") { Ok(String::new()) } else { Err(stderr.trim().to_owned()) }
    }
}

/// Fetches the configured remotes; the caller has already asked the user, and this can be
/// cancelled or time out while the network waits. No credentials are stored and a prompt is
/// disabled, so an unconfigured credential helper fails with git's error. or time out while the network waits.
pub fn fetch_job(root: &Path, cancel: &std::sync::atomic::AtomicBool, timeout: std::time::Duration) -> Result<String, String> {
    network_job(root, &["fetch"], cancel, timeout)
}

/// Pushes the current branch to its configured upstream; never forces, can be cancelled or time
/// out, and never stores credentials. or time out while the network waits.
pub fn push_job(root: &Path, cancel: &std::sync::atomic::AtomicBool, timeout: std::time::Duration) -> Result<String, String> {
    network_job(root, &["push"], cancel, timeout)
}

/// Deletes a remote branch after confirmation; the caller already asked the user.
pub fn delete_remote_branch_job(
    root: &Path,
    remote: &str,
    branch: &str,
    cancel: &std::sync::atomic::AtomicBool,
    timeout: std::time::Duration,
) -> Result<String, String> {
    for value in [remote, branch] {
        if value.is_empty() || value.starts_with('-') || value.chars().any(char::is_whitespace) {
            return Err("enter a remote and branch name".into());
        }
    }
    network_job(root, &["push", remote, "--delete", branch], cancel, timeout)
}

/// Remote-tracking branch names (`origin/main`) without the symbolic `HEAD` entries.
pub fn remote_branches(root: &Path) -> Result<Vec<String>, String> {
    let output = run(root, &["branch", "--remotes", "--format=%(refname:short)"])?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let mut names: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.ends_with("/HEAD") && !name.contains(" -> "))
        .map(str::to_owned)
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

const MAX_JOB_OUTPUT: u64 = 1024 * 1024;

fn network_job(root: &Path, args: &[&str], cancel: &std::sync::atomic::AtomicBool, timeout: std::time::Duration) -> Result<String, String> {
    command_job(root, "git", args, cancel, timeout)
}

fn command_job(
    root: &Path,
    program: &str,
    args: &[&str],
    cancel: &std::sync::atomic::AtomicBool,
    timeout: std::time::Duration,
) -> Result<String, String> {
    use std::{
        io::{Read, Seek, SeekFrom},
        process::Stdio,
        sync::atomic::Ordering,
        time::Instant,
    };
    let stdout = tempfile::tempfile().map_err(|error| error.to_string())?;
    let stderr = tempfile::tempfile().map_err(|error| error.to_string())?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GLAB_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stdout(stdout.try_clone().map_err(|error| error.to_string())?)
        .stderr(stderr.try_clone().map_err(|error| error.to_string())?);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|error| format!("could not run {program}: {error}"))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                pho_typeset_build::stop_child(&mut child);
                return Err(format!("{program}: {error}"));
            }
        }
        if cancel.load(Ordering::Relaxed) {
            pho_typeset_build::stop_child(&mut child);
            return Err(format!("the {program} operation was cancelled"));
        }
        if started.elapsed() >= timeout {
            pho_typeset_build::stop_child(&mut child);
            return Err(format!("the {program} operation timed out after {} seconds", timeout.as_secs()));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let read = |mut file: std::fs::File| -> Result<String, String> {
        file.seek(SeekFrom::Start(0)).map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        file.take(MAX_JOB_OUTPUT + 1).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_JOB_OUTPUT {
            return Err(format!("command output exceeded the {} MiB limit", MAX_JOB_OUTPUT / (1024 * 1024)));
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    let stdout = read(stdout)?;
    let stderr = read(stderr)?;
    if status.success() { Ok(stdout) } else { Err(stderr.trim().to_owned()) }
}

fn remote_host(url: &str) -> Option<&str> {
    if let Some(rest) = url.strip_prefix("git@") {
        return rest.split(':').next();
    }
    if let Some(at) = url.find("://") {
        let authority = url[at + 3..].split('/').next()?;
        return authority.rsplit('@').next()?.split(':').next();
    }
    url.split(':').next()
}

/// Local, read-only description of the supported forge CLI call for this project's remote.
pub fn forge_preview(root: &Path) -> Result<Value, String> {
    let remotes = remotes(root)?;
    let Some(url) = remotes.iter().find(|(name, _)| name == "origin").or_else(|| remotes.first()).map(|(_, url)| url.as_str()) else {
        return Ok(json!({ "supported": false, "message": "No Git remote is configured." }));
    };
    let Some(host) = remote_host(url).filter(|host| !host.is_empty()) else {
        return Ok(json!({ "supported": false, "message": "The Git remote URL has no host." }));
    };
    let (forge, program, args) = match host.to_ascii_lowercase().as_str() {
        "github.com" => ("github", "gh", vec!["pr", "view", "--json", "number,title,url,state,reviewDecision,statusCheckRollup"]),
        "gitlab.com" => ("gitlab", "glab", vec!["mr", "view", "--output", "json"]),
        _ => return Ok(json!({ "supported": false, "host": host, "message": format!("Unsupported forge host: {host}") })),
    };
    let available = Command::new(program)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    Ok(json!({
        "supported": true,
        "forge": forge,
        "host": host,
        "program": program,
        "args": args,
        "command": format!("{program} {}", args.join(" ")),
        "available": available,
    }))
}

/// Runs the forge CLI after the user confirmed the shown command; read-only network query.
pub fn forge_check_job(root: &Path, cancel: &std::sync::atomic::AtomicBool, timeout: std::time::Duration) -> Result<Value, String> {
    let preview = forge_preview(root)?;
    if preview["supported"] != true {
        return Err(preview["message"].as_str().unwrap_or("no supported forge remote is configured").to_string());
    }
    if preview["available"] != true {
        return Err(format!("{} is not installed", preview["program"].as_str().unwrap_or("the forge CLI")));
    }
    let program = preview["program"].as_str().ok_or("missing forge program")?;
    let args: Vec<String> = preview["args"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = command_job(root, program, &args, cancel, timeout)?;
    normalize_forge(preview["forge"].as_str().unwrap_or(""), preview["host"].as_str().unwrap_or(""), &output)
}

fn normalize_forge(forge: &str, host: &str, output: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(output).map_err(|_| "the forge CLI returned invalid JSON".to_string())?;
    let mut checks = Vec::new();
    let (number, title, url, state, review) = if forge == "github" {
        for check in value["statusCheckRollup"].as_array().into_iter().flatten().take(20) {
            let name = check["name"].as_str().or_else(|| check["context"].as_str()).unwrap_or("check");
            let status = check["conclusion"]
                .as_str()
                .filter(|status| !status.is_empty())
                .or_else(|| check["status"].as_str())
                .or_else(|| check["state"].as_str())
                .unwrap_or("unknown");
            checks.push(format!("{name}: {status}"));
        }
        (value["number"].as_u64(), value["title"].as_str(), value["url"].as_str(), value["state"].as_str(), value["reviewDecision"].as_str())
    } else {
        if let Some(pipeline) = value.get("head_pipeline").or_else(|| value.get("pipeline"))
            && let Some(status) = pipeline["status"].as_str()
        {
            checks.push(format!("pipeline: {status}"));
        }
        (
            value["iid"].as_u64(),
            value["title"].as_str(),
            value["web_url"].as_str(),
            value["state"].as_str(),
            value["detailed_merge_status"].as_str().or_else(|| value["merge_status"].as_str()),
        )
    };
    checks.truncate(20);
    Ok(json!({ "forge": forge, "host": host, "number": number, "title": title, "url": url, "state": state, "review": review, "checks": checks }))
}

/// Configured remotes (name and URL) with credentials in the URL redacted; read-only.
pub fn remotes(root: &Path) -> Result<Vec<(String, String)>, String> {
    let output = run(root, &["remote", "-v"])?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let mut remotes: Vec<(String, String)> = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(url)) = (parts.next(), parts.next()) else { continue };
        if remotes.iter().any(|(known, _)| known == name) {
            continue;
        }
        remotes.push((name.to_owned(), redact_url(url)));
    }
    remotes.sort();
    Ok(remotes)
}

/// The URL without any userinfo, which may carry a token.
fn redact_url(url: &str) -> String {
    let (Some(scheme), Some(rest)) = (url.find("://"), url.find("://").map(|at| at + 3)) else { return url.to_owned() };
    let tail = &url[rest..];
    let authority_end = tail.find('/').unwrap_or(tail.len());
    let authority = &tail[..authority_end];
    match authority.find('@') {
        Some(at) => format!("{}://***@{}", &url[..scheme], &tail[at + 1..]),
        None => url.to_owned(),
    }
}

/// The branch's upstream and how far HEAD is ahead/behind it, from local refs only.
pub fn upstream(root: &Path) -> Option<(String, u32, u32)> {
    let name = run(root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]).ok()?;
    if !name.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&name.stdout).trim().to_owned();
    let counts = run(root, &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"]).ok()?;
    if !counts.status.success() {
        return Some((name, 0, 0));
    }
    let text = String::from_utf8_lossy(&counts.stdout);
    let mut parts = text.split_whitespace();
    let ahead = parts.next().and_then(|value| value.parse().ok()).unwrap_or(0);
    let behind = parts.next().and_then(|value| value.parse().ok()).unwrap_or(0);
    Some((name, ahead, behind))
}

/// The checked-out branch and the local branch names; a repository without commits has no branch.
pub fn branches(root: &Path) -> Result<(String, Vec<String>), String> {
    let current = run(root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let current = if current.status.success() { String::from_utf8_lossy(&current.stdout).trim().to_owned() } else { String::new() };
    let list = run(root, &["branch", "--format=%(refname:short)"])?;
    if !list.status.success() {
        return Err(String::from_utf8_lossy(&list.stderr).trim().to_owned());
    }
    let mut names: Vec<String> =
        String::from_utf8_lossy(&list.stdout).lines().map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned).collect();
    names.sort();
    Ok((current, names))
}

/// Switches to a local branch; only the checked-out files change, never the working tree's
/// unsaved state (the engine refuses dirty buffers before calling this).
pub fn switch_branch(root: &Path, name: &str) -> Result<String, String> {
    if name.is_empty() || name.starts_with('-') {
        return Err("choose a local branch".into());
    }
    let (_, branches) = branches(root)?;
    if !branches.iter().any(|branch| branch == name) {
        return Err(format!("there is no local branch {name}"));
    }
    let output = run(root, &["switch", name])?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Creates a local branch at HEAD without checking it out; no network.
pub fn create_branch(root: &Path, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('-') {
        return Err("enter a branch name".into());
    }
    let check = run(root, &["check-ref-format", "--branch", name])?;
    if !check.status.success() {
        return Err("the branch name is not valid".into());
    }
    let output = run(root, &["branch", name])?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Deletes a local branch that is not checked out, only when Git reports it merged (`-d`).
pub fn delete_branch(root: &Path, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('-') {
        return Err("choose a local branch".into());
    }
    let (current, branches) = branches(root)?;
    if !branches.iter().any(|branch| branch == name) {
        return Err(format!("there is no local branch {name}"));
    }
    if current == name {
        return Err("cannot delete the checked-out branch".into());
    }
    let output = run(root, &["branch", "-d", name])?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Adds the common TeX build artifacts to `.gitignore`; returns the rules it added.
pub fn ignore_build_artifacts(root: &Path) -> Result<Vec<String>, String> {
    const PATTERNS: [&str; 10] = ["*.aux", "*.log", "*.out", "*.toc", "*.fls", "*.fdb_latexmk", "*.synctex.gz", "*.nav", "*.snm", ".retex/"];
    let path = root.join(".gitignore");
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    if let Some(metadata) = &metadata {
        if metadata.file_type().is_symlink() {
            return Err(format!("{} is a symlink; refusing to update it", path.display()));
        }
        if !metadata.is_file() {
            return Err(format!("{} is not a regular file", path.display()));
        }
    }
    let existing = match &metadata {
        Some(_) => {
            let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            String::from_utf8(bytes).map_err(|_| format!("{} is not valid UTF-8; refusing to overwrite it", path.display()))?
        }
        None => String::new(),
    };
    let has = |pattern: &str| existing.lines().any(|line| line.trim() == pattern);
    let added: Vec<String> = PATTERNS.iter().filter(|pattern| !has(pattern)).map(|pattern| (*pattern).to_owned()).collect();
    if added.is_empty() {
        return Ok(added);
    }
    let mut text = existing;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str("\n# PHO Typeset build artifacts\n");
    for pattern in &added {
        text.push_str(pattern);
        text.push('\n');
    }
    let mut temp = tempfile::Builder::new().prefix(".gitignore-").tempfile_in(root).map_err(|error| format!("{}: {error}", path.display()))?;
    std::io::Write::write_all(&mut temp, text.as_bytes()).map_err(|error| format!("{}: {error}", path.display()))?;
    if let Some(metadata) = &metadata {
        temp.as_file().set_permissions(metadata.permissions()).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    temp.as_file().sync_all().map_err(|error| format!("{}: {error}", path.display()))?;
    temp.persist(&path).map_err(|error| format!("{}: {}", path.display(), error.error))?;
    Ok(added)
}

/// Create a repository at `root`; the caller has already asked the user.
pub fn init(root: &Path) -> Result<String, String> {
    if is_repository(root) {
        return Ok("already a repository".into());
    }
    let output = run(root, &["init"])?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Commit everything the user staged or edited; no push, and nothing is added automatically.
pub fn commit(root: &Path, message: &str) -> Result<String, String> {
    if !is_repository(root) {
        return Err("this project is not a Git repository".into());
    }
    let message = message.trim();
    if message.is_empty() {
        return Err("enter a commit message".into());
    }
    let output = run(root, &["commit", "-m", message])?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_inside_a_parent_repository_is_not_treated_as_its_own() {
        if !available() {
            return;
        }
        let parent = tempfile::tempdir().unwrap();
        init(parent.path()).unwrap();
        let project = parent.path().join("project");
        std::fs::create_dir(&project).unwrap();
        assert!(is_repository(parent.path()));
        assert!(!is_repository(&project), "a parent repository must not own the project's commits");
    }

    #[test]
    fn status_init_and_commit_work_in_a_temporary_repository() {
        if !available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("main.tex"), "source").unwrap();
        assert!(!is_repository(dir.path()));
        init(dir.path()).unwrap();
        assert!(is_repository(dir.path()));
        for (key, value) in [("user.name", "PHO Typeset test"), ("user.email", "test@example.invalid")] {
            let config = Command::new("git").args(["config", key, value]).current_dir(dir.path()).output().unwrap();
            assert!(config.status.success());
        }
        let status = status(dir.path()).unwrap();
        assert!(status.contains("main.tex"), "{status}");
        // Nothing is staged automatically: commit refuses until the user stages.
        assert!(commit(dir.path(), "first").is_err());
        let add = Command::new("git").args(["add", "main.tex"]).current_dir(dir.path()).output().unwrap();
        assert!(add.status.success());
        assert!(commit(dir.path(), "first").is_ok());
        assert!(history(dir.path(), 10).unwrap().contains("first"));
        std::fs::write(dir.path().join(".gitignore"), "custom\n").unwrap();
        let switched = run(dir.path(), &["switch", "-c", "side"]).unwrap();
        assert!(switched.status.success());
        assert_eq!(branches(dir.path()).unwrap().0, "side");
        switch_branch(dir.path(), "master").or_else(|_| switch_branch(dir.path(), "main")).unwrap();
        assert!(switch_branch(dir.path(), "missing").is_err());
        create_branch(dir.path(), "feature").unwrap();
        assert!(branches(dir.path()).unwrap().1.contains(&"feature".to_owned()));
        assert!(create_branch(dir.path(), "..bad").is_err());
        let active = branches(dir.path()).unwrap().0;
        assert!(delete_branch(dir.path(), &active).is_err());
        delete_branch(dir.path(), "feature").unwrap();
        assert!(!branches(dir.path()).unwrap().1.contains(&"feature".to_owned()));
        let bare = tempfile::tempdir().unwrap();
        let bare_repo = bare.path().join("remote.git");
        let init = Command::new("git").args(["init", "--bare"]).arg(&bare_repo).output().unwrap();
        assert!(init.status.success());
        let add_remote = Command::new("git").args(["remote", "add", "origin"]).arg(&bare_repo).current_dir(dir.path()).output().unwrap();
        assert!(add_remote.status.success());
        let upstream_push = Command::new("git").args(["push", "-u", "origin", "HEAD"]).current_dir(dir.path()).output().unwrap();
        assert!(upstream_push.status.success());
        let cancel = std::sync::atomic::AtomicBool::new(false);
        assert!(fetch_job(dir.path(), &cancel, std::time::Duration::from_secs(10)).is_ok());
        assert!(push_job(dir.path(), &cancel, std::time::Duration::from_secs(10)).is_ok());
        create_branch(dir.path(), "remote-delete").unwrap();
        let push_branch = Command::new("git").args(["push", "origin", "remote-delete"]).current_dir(dir.path()).output().unwrap();
        assert!(push_branch.status.success());
        assert!(remote_branches(dir.path()).unwrap().iter().any(|name| name == "origin/remote-delete"));
        delete_remote_branch_job(dir.path(), "origin", "remote-delete", &cancel, std::time::Duration::from_secs(10)).unwrap();
        assert!(!remote_branches(dir.path()).unwrap().iter().any(|name| name == "origin/remote-delete"));
        assert!(delete_remote_branch_job(dir.path(), "-bad", "x", &cancel, std::time::Duration::from_secs(10)).is_err());
        let added = ignore_build_artifacts(dir.path()).unwrap();
        assert!(added.contains(&"*.aux".to_owned()));
        assert!(ignore_build_artifacts(dir.path()).unwrap().is_empty());
        let ignore = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert!(ignore.starts_with("custom\n") && ignore.contains("*.aux") && ignore.matches("*.aux").count() == 1, "{ignore}");
        std::fs::write(dir.path().join("main.tex"), "changed").unwrap();
        let changes = diff(dir.path()).unwrap();
        assert!(changes.contains("-source"), "{changes}");
        let remote = Command::new("git")
            .args(["remote", "set-url", "origin", "https://user:secret@example.invalid/paper.git"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(remote.status.success());
        assert_eq!(remotes(dir.path()).unwrap(), vec![("origin".to_owned(), "https://***@example.invalid/paper.git".to_owned())]);
        assert!(upstream(dir.path()).is_some());
        let staged = Command::new("git").args(["add", "main.tex"]).current_dir(dir.path()).output().unwrap();
        assert!(staged.status.success());
        assert!(diff(dir.path()).unwrap().is_empty());
        let changes = diff_staged(dir.path()).unwrap();
        assert!(changes.contains("-source") && changes.contains("+changed"), "{changes}");
        assert!(commit(dir.path(), "  ").is_err());
    }

    #[test]
    fn gitignore_updates_preserve_unreadable_invalid_and_symlink_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".gitignore");
        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert!(ignore_build_artifacts(dir.path()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), [0xff, 0xfe, 0x00]);

        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(ignore_build_artifacts(dir.path()).is_err());
        assert!(path.is_dir());
        std::fs::remove_dir(&path).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let outside = tempfile::tempdir().unwrap();
            let target = outside.path().join("outside");
            std::fs::write(&target, "keep\n").unwrap();
            std::os::unix::fs::symlink(&target, &path).unwrap();
            assert!(ignore_build_artifacts(dir.path()).is_err());
            assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep\n");
            assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
            std::fs::remove_file(&path).unwrap();

            std::fs::write(&path, "custom\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
            assert!(ignore_build_artifacts(dir.path()).is_err());
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "custom\n");

            let read_only = tempfile::tempdir().unwrap();
            let gitignore = read_only.path().join(".gitignore");
            std::fs::write(&gitignore, "custom\n").unwrap();
            std::fs::set_permissions(read_only.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
            assert!(ignore_build_artifacts(read_only.path()).is_err());
            std::fs::set_permissions(read_only.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(std::fs::read_to_string(&gitignore).unwrap(), "custom\n");
        }
    }

    #[test]
    fn parses_forge_hosts_from_common_remote_urls() {
        assert_eq!(remote_host("https://github.com/owner/repo.git"), Some("github.com"));
        assert_eq!(remote_host("https://***@github.com/owner/repo.git"), Some("github.com"));
        assert_eq!(remote_host("git@gitlab.com:owner/repo.git"), Some("gitlab.com"));
        assert_eq!(remote_host("ssh://git@github.com:22/owner/repo.git"), Some("github.com"));
        assert_eq!(remote_host("local/path"), Some("local/path"));
    }

    #[test]
    fn normalizes_github_and_gitlab_status_without_leaking_raw_fields() {
        let github = r#"{"number":12,"title":"Fix things","url":"https://github.com/o/r/pull/12","state":"OPEN","reviewDecision":"APPROVED","statusCheckRollup":[{"name":"test","conclusion":"SUCCESS"},{"name":"lint","status":"IN_PROGRESS"}]}"#;
        let value = normalize_forge("github", "github.com", github).unwrap();
        assert_eq!(value["number"], 12);
        assert_eq!(value["title"], "Fix things");
        assert_eq!(value["state"], "OPEN");
        assert_eq!(value["review"], "APPROVED");
        assert_eq!(value["checks"][0], "test: SUCCESS");
        assert_eq!(value["checks"][1], "lint: IN_PROGRESS");

        let gitlab = r#"{"iid":7,"title":"MR","web_url":"https://gitlab.com/o/r/-/merge_requests/7","state":"opened","detailed_merge_status":"mergeable","pipeline":{"status":"success"}}"#;
        let value = normalize_forge("gitlab", "gitlab.com", gitlab).unwrap();
        assert_eq!(value["number"], 7);
        assert_eq!(value["review"], "mergeable");
        assert_eq!(value["checks"][0], "pipeline: success");
        assert!(normalize_forge("github", "github.com", "not json").is_err());
    }

    #[test]
    fn forge_preview_reports_no_remote_without_running_the_cli() {
        let dir = tempfile::tempdir().unwrap();
        Command::new("git").args(["init", "-q"]).current_dir(dir.path()).status().unwrap();
        let preview = forge_preview(dir.path()).unwrap();
        assert_eq!(preview["supported"], false);
        assert!(preview["message"].as_str().unwrap().contains("No Git remote"));
    }

    #[test]
    fn forge_normalization_caps_checks_at_twenty() {
        let checks: Vec<_> = (0..25).map(|index| serde_json::json!({"name": format!("check-{index}"), "status": "SUCCESS"})).collect();
        let output = serde_json::json!({"number": 1, "title": "Many checks", "statusCheckRollup": checks}).to_string();
        let value = normalize_forge("github", "github.com", &output).unwrap();
        assert_eq!(value["checks"].as_array().unwrap().len(), 20);
    }

    #[cfg(unix)]
    #[test]
    fn command_job_bounds_large_output() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let error = command_job(dir.path(), "sh", &["-c", "head -c 2000000 /dev/zero"], &cancel, std::time::Duration::from_secs(5)).unwrap_err();
        assert!(error.contains("output exceeded"), "{error}");
    }
}
