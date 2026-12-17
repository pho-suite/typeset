//! A small MCP server over stdio: project information, file listing, literal search and
//! diagnostics, plus opt-in write and build tools. Newline-delimited JSON-RPC, as the stdio
//! transport specifies. Nothing is written or built unless the user opted in on the command
//! line and the call carries its confirmation; no shell or network tool is exposed.

use std::{
    io::{BufRead, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use pho_typeset_project::Project;
use serde_json::{Value, json};

const PROTOCOL_VERSION: &str = "2025-06-18";
/// Long queries are pointless for a literal search and make a client mistake expensive.
const MAX_QUERY_CHARS: usize = 256;
/// One JSON-RPC line may not exceed this many bytes; it is rejected before parsing.
const MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;
/// Only the tail of a build log is read, and the returned diagnostics are capped.
const MAX_LOG_TAIL_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DIAGNOSTICS: usize = 200;
const MAX_DIAGNOSTIC_BYTES: usize = 256 * 1024;
const MAX_DIAGNOSTIC_FIELD_BYTES: usize = 8 * 1024;
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_LIST_FILES: usize = 5000;
const MAX_TOOL_TIME: Duration = Duration::from_secs(30);
const MAX_BUILD_TIME: Duration = Duration::from_secs(120);

/// What the server may do: reading only unless the user passed `--allow-write` or
/// `--allow-build` (and `--trust-project` for builds).
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub allow_write: bool,
    pub allow_build: bool,
    pub trusted: bool,
}

pub fn handle(project: &Project, request: &Value) -> Option<Value> {
    handle_with(project, request, Options::default())
}

pub fn handle_with(project: &Project, request: &Value, options: Options) -> Option<Value> {
    handle_with_roots(project, request, options, None)
}

/// Handles one request, optionally restricting access to the client-provided roots.
pub fn handle_with_roots(project: &Project, request: &Value, options: Options, roots: Option<&[PathBuf]>) -> Option<Value> {
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(Value::as_str).unwrap_or_default();
    // Notifications carry no id and get no response.
    let id = id?;
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": request.pointer("/params/protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "pho-typeset", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools(options) })),
        "tools/call" => call(project, request.pointer("/params").unwrap_or(&Value::Null), options, roots),
        other => Err((-32601, format!("unknown method {other}"))),
    };
    let response = match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
    };
    if serde_json::to_string(&response).is_ok_and(|text| text.len() > MAX_RESPONSE_BYTES) {
        return Some(
            json!({ "jsonrpc": "2.0", "id": response.get("id").cloned().unwrap_or(Value::Null), "error": { "code": -32603, "message": "response exceeds the size budget" } }),
        );
    }
    Some(response)
}

fn tools(options: Options) -> Vec<Value> {
    let mut tools = vec![
        json!({
            "name": "project_info",
            "description": "Root, main document, engine and file counts for the open project.",
            "inputSchema": { "type": "object", "properties": {} },
        }),
        json!({
            "name": "list_files",
            "description": "Project-relative source and asset paths.",
            "inputSchema": { "type": "object", "properties": {} },
        }),
        json!({
            "name": "search",
            "description": "Literal, read-only search across the project's source files.",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"],
            },
        }),
        json!({
            "name": "diagnostics",
            "description": "Diagnostics from the last build's log; it never starts a build.",
            "inputSchema": { "type": "object", "properties": {} },
        }),
    ];
    if options.allow_write {
        tools.push(json!({
            "name": "preview_write",
            "description": "Diff for replacing a project file's text; returns a token for apply_write and writes nothing.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": { "type": "string" }, "content": { "type": "string" } },
                "required": ["path", "content"],
            },
        }));
        tools.push(json!({
            "name": "apply_write",
            "description": "Writes a project file only when the preview token still matches its current text.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "content": { "type": "string" },
                    "token": { "type": "string" },
                },
                "required": ["path", "content", "token"],
            },
        }));
    }
    if options.allow_build {
        tools.push(json!({
            "name": "build",
            "description": "Run the project's compiler once. Needs --allow-build, --trust-project and confirm=true; never starts a build on its own.",
            "inputSchema": {
                "type": "object",
                "properties": { "confirm": { "type": "boolean" } },
                "required": ["confirm"],
            },
        }));
    }
    tools
}

fn call(project: &Project, params: &Value, options: Options, roots: Option<&[PathBuf]>) -> Result<Value, (i32, String)> {
    let deadline = Instant::now() + MAX_TOOL_TIME;
    let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
    // Audit on stderr: the tool and nothing else, so queries and source never enter the log.
    eprintln!("pho-typeset-mcp: tool={name}");
    if !within_roots(project, roots) {
        return Err((-32602, "the project is outside the client-provided roots".into()));
    }
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let text = match name {
        "project_info" => Ok(json!({
            "root": project.root(),
            "main": project.main_relative(),
            "engine": project.config().engine().map(|engine| format!("{engine:?}")),
            "files": project.files().len(),
        })),
        "list_files" => Ok(json!(project.files().iter().take(MAX_LIST_FILES).map(|file| &file.relative).collect::<Vec<_>>())),
        "search" => {
            let query = arguments.get("query").and_then(Value::as_str).unwrap_or_default();
            if query.is_empty() {
                return Ok(content("enter a non-empty query", true));
            }
            if query.chars().count() > MAX_QUERY_CHARS {
                return Ok(content("the query is too long", true));
            }
            let mut hits = Vec::new();
            for file in project.files().iter().filter(|file| file.kind.is_text()) {
                if Instant::now() > deadline {
                    return Err((-32603, "the search exceeded the time budget".into()));
                }
                if hits.len() >= 200 {
                    break;
                }
                let Ok(text) = project.read_text(&file.path) else { continue };
                for (index, line) in text.lines().enumerate() {
                    if line.contains(query) {
                        hits.push(json!({ "file": file.relative, "line": index + 1 }));
                        if hits.len() >= 200 {
                            break;
                        }
                    }
                }
                if hits.len() >= 200 {
                    break;
                }
            }
            Ok(json!(hits))
        }
        "diagnostics" => {
            let artifacts = pho_typeset_build::artifact_paths(project).map_err(|error| (-32603, error.to_string()))?;
            let (log, log_truncated) = read_log_tail(&artifacts.log_path, MAX_LOG_TAIL_BYTES);
            let (bibliography, bibliography_truncated) = read_log_tail(&artifacts.bibliography_log_path, MAX_LOG_TAIL_BYTES);
            let mut diagnostics =
                if project.is_typst() { pho_typeset_log::parse_typst(&log, project.root()) } else { pho_typeset_log::parse(&log, project.root()) };
            if !bibliography.is_empty() {
                diagnostics.extend(pho_typeset_log::parse_bibliography(&bibliography, pho_typeset_log::Source::Bibtex));
            }
            let (diagnostics, diagnostics_truncated) = bound_diagnostics(diagnostics);
            Ok(json!({
                "log": artifacts.log_path,
                "diagnostics": diagnostics,
                "truncated": log_truncated || bibliography_truncated || diagnostics_truncated,
            }))
        }
        "preview_write" | "apply_write" => {
            if !options.allow_write {
                return Err((-32602, "write tools need --allow-write".into()));
            }
            let path = arguments.get("path").and_then(Value::as_str).unwrap_or_default();
            let new_text = arguments.get("content").and_then(Value::as_str).unwrap_or_default();
            if new_text.len() > MAX_WRITE_BYTES {
                return Ok(content("the content is too large to write", true));
            }
            let target = match safe_path(project, path) {
                Ok(target) => target,
                Err(message) => return Ok(content(&message, true)),
            };
            let current = match read_writable_target(&target) {
                Ok(current) => current,
                Err(message) => return Ok(content(&message, true)),
            };
            let token = write_token(path, &current, new_text);
            if name == "preview_write" {
                let mut diff = diffy::create_patch(&current, new_text).to_string();
                if diff.len() > 128 * 1024 {
                    let mut cut = 128 * 1024;
                    while !diff.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    diff.truncate(cut);
                    diff.push_str("\n… diff truncated");
                }
                let created = std::fs::symlink_metadata(&target).is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
                return Ok(content(&json!({ "path": path, "token": token, "created": created, "diff": diff }).to_string(), false));
            }
            let expected = arguments.get("token").and_then(Value::as_str).unwrap_or_default();
            if expected != token {
                return Ok(content("the file changed since the preview; preview again", true));
            }
            match write_atomic_if_unchanged(&target, &current, new_text) {
                Ok(()) => return Ok(content(&json!({ "path": path, "written": true }).to_string(), false)),
                Err(WriteConflict::Changed) => return Ok(content("the file changed while applying the write; preview again", true)),
                Err(WriteConflict::Io(error)) => return Ok(content(&error, true)),
            }
        }
        "build" => {
            if !options.allow_build {
                return Err((-32602, "build needs --allow-build".into()));
            }
            if !options.trusted {
                return Err((-32602, "build needs --trust-project".into()));
            }
            if arguments.get("confirm").and_then(Value::as_bool) != Some(true) {
                return Ok(content("build requires confirm=true; nothing was built", true));
            }
            let mut session = pho_typeset_engine::Session::new();
            let main = project.main_relative();
            session.open_project_with_main(project.root(), Some(std::path::Path::new(&main))).map_err(|error| (-32603, error.to_string()))?;
            session.execute("build.run", &json!({ "trusted": true })).map_err(|error| (-32603, error.to_string()))?;
            let deadline = Instant::now() + MAX_BUILD_TIME;
            let mut timed_out = false;
            while session.status().is_running() {
                session.poll_build();
                if session.status().is_running() {
                    if Instant::now() >= deadline {
                        session.cancel_build();
                        timed_out = true;
                        let stop = Instant::now() + Duration::from_secs(5);
                        while session.status().is_running() && Instant::now() < stop {
                            session.poll_build();
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            let (diagnostics, diagnostics_truncated) = bound_diagnostics(session.diagnostics().to_vec());
            Ok(json!({
                "ok": !timed_out && session.status() == pho_typeset_engine::BuildStatus::Succeeded,
                "status": if timed_out { "timeout" } else { session.status().label() },
                "pdf": session.last_good_pdf().map(|path| path.display().to_string()),
                "diagnostics": diagnostics,
                "truncated": diagnostics_truncated,
                "error": if timed_out { Some("the build exceeded the time budget".to_owned()) } else { session.last_error().map(str::to_owned) },
            }))
        }
        other => Err((-32602, format!("unknown tool {other}"))),
    }?;
    Ok(content(&text.to_string(), false))
}

const MAX_WRITE_BYTES: usize = 1024 * 1024;

fn safe_path(project: &Project, relative: &str) -> Result<std::path::PathBuf, String> {
    if relative.is_empty()
        || relative.starts_with('/')
        || relative.contains('\\')
        || relative.split('/').any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err("the path must stay inside the project".into());
    }
    if relative.split('/').any(|part| part.starts_with('.') && part != ".latexmkrc") {
        return Err("hidden files are not written".into());
    }
    let root = project.root().canonicalize().map_err(|error| error.to_string())?;
    let target = root.join(relative);
    let parent = target.parent().ok_or_else(|| "the path has no parent folder".to_string())?;
    let parent = parent.canonicalize().map_err(|_| "the parent folder does not exist".to_string())?;
    if !parent.starts_with(&root) {
        return Err("the path must stay inside the project".into());
    }
    if std::fs::symlink_metadata(&target).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err("symlinks are not written".into());
    }
    Ok(parent.join(target.file_name().unwrap_or_default()))
}

fn write_token(path: &str, current: &str, content: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hasher);
    current.hash(&mut hasher);
    content.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Reads an existing writable target only if it is a regular UTF-8 text file within the write
/// limit; a missing file is an empty new file. Read errors, binary data and directories are
/// refused instead of being treated as empty content.
fn read_writable_target(target: &std::path::Path) -> Result<String, String> {
    match std::fs::symlink_metadata(target) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err("symlinks are not written".into());
            }
            if !metadata.is_file() {
                return Err("the target is not a regular file".into());
            }
            if metadata.len() > MAX_WRITE_BYTES as u64 {
                return Err("the existing file is too large to rewrite".into());
            }
            let bytes = std::fs::read(target).map_err(|error| format!("could not read the file: {error}"))?;
            String::from_utf8(bytes).map_err(|_| "the file is not valid UTF-8 text".into())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(format!("could not inspect the file: {error}")),
    }
}

#[derive(Debug)]
enum WriteConflict {
    Changed,
    Io(String),
}

impl From<std::io::Error> for WriteConflict {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn exchange_paths(first: &std::path::Path, second: &std::path::Path) -> std::io::Result<()> {
    rustix::fs::renameat_with(rustix::fs::CWD, first, rustix::fs::CWD, second, rustix::fs::RenameFlags::EXCHANGE).map_err(std::io::Error::from)
}

/// Writes `content` only while `target` still holds `expected`. Where the OS supports atomic
/// exchange, the old content is inspected after the swap and swapped back on mismatch; elsewhere
/// the check is repeated immediately before the rename.
fn write_atomic_if_unchanged(target: &std::path::Path, expected: &str, content: &str) -> Result<(), WriteConflict> {
    let parent = target.parent().ok_or_else(|| WriteConflict::Io("the file has no parent folder".into()))?;
    let mut file = tempfile::Builder::new().prefix(".pho-typeset-mcp-").tempfile_in(parent)?;
    std::io::Write::write_all(&mut file, content.as_bytes())?;
    file.as_file().sync_all()?;
    let (existed, permissions) = match std::fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_symlink() => return Err(WriteConflict::Io("symlinks are not written".into())),
        Ok(metadata) if !metadata.is_file() => return Err(WriteConflict::Io("the target is not a regular file".into())),
        Ok(metadata) => (true, Some(metadata.permissions())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (false, None),
        Err(error) => return Err(error.into()),
    };
    if let Some(permissions) = permissions {
        file.as_file().set_permissions(permissions)?;
        file.as_file().sync_all()?;
    }
    if !existed {
        return match file.persist_noclobber(target) {
            Ok(_) => Ok(()),
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => Err(WriteConflict::Changed),
            Err(error) => Err(WriteConflict::Io(error.error.to_string())),
        };
    }
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    match exchange_paths(file.path(), target) {
        Ok(()) => {
            let old = match std::fs::read(file.path()) {
                Ok(bytes) => bytes,
                Err(error) => {
                    let _ = exchange_paths(file.path(), target);
                    return Err(error.into());
                }
            };
            if old == expected.as_bytes() {
                drop(file);
                return Ok(());
            }
            return match exchange_paths(file.path(), target) {
                Ok(()) => Err(WriteConflict::Changed),
                Err(error) => Err(error.into()),
            };
        }
        Err(error) if error.kind() == std::io::ErrorKind::InvalidInput || error.kind() == std::io::ErrorKind::Unsupported => {}
        Err(error) => return Err(error.into()),
    }
    let current = std::fs::read(target)?;
    if current != expected.as_bytes() {
        return Err(WriteConflict::Changed);
    }
    file.persist(target).map_err(|error| WriteConflict::Io(error.error.to_string()))?;
    Ok(())
}

fn content(text: &str, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

/// Reads only the tail of a regular log file, dropping a partial first line when truncated so
/// memory use does not depend on the log size on disk.
fn read_log_tail(path: &Path, limit: u64) -> (String, bool) {
    let Ok(metadata) = std::fs::symlink_metadata(path) else { return (String::new(), false) };
    if !metadata.file_type().is_file() {
        return (String::new(), false);
    }
    let Ok(mut file) = std::fs::File::open(path) else { return (String::new(), false) };
    let Ok(metadata) = file.metadata() else { return (String::new(), false) };
    if !metadata.is_file() {
        return (String::new(), false);
    }
    let length = metadata.len();
    let truncated = length > limit;
    if truncated && file.seek(SeekFrom::Start(length - limit)).is_err() {
        return (String::new(), false);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(length.min(limit)).unwrap_or(0));
    if file.take(limit).read_to_end(&mut bytes).is_err() {
        return (String::new(), false);
    }
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if truncated {
        if let Some(newline) = text.find('\n') {
            text = text[newline + 1..].to_owned();
        } else {
            text.clear();
        }
    }
    (text, truncated)
}

fn truncate_field(value: &mut String, max: usize) -> bool {
    if value.len() <= max {
        return false;
    }
    let mut cut = max;
    while !value.is_char_boundary(cut) {
        cut -= 1;
    }
    value.truncate(cut);
    value.push('…');
    true
}

/// Caps diagnostics count and serialized bytes so a noisy log cannot produce an unbounded MCP
/// response.
fn bound_diagnostics(mut diagnostics: Vec<pho_typeset_log::Diagnostic>) -> (Vec<pho_typeset_log::Diagnostic>, bool) {
    use pho_typeset_log::Diagnostic;
    let mut truncated = diagnostics.len() > MAX_DIAGNOSTICS;
    diagnostics.truncate(MAX_DIAGNOSTICS);
    let mut kept = Vec::new();
    let mut bytes = 0usize;
    for mut diagnostic in diagnostics {
        let Diagnostic { file, message, detail, context, .. } = &mut diagnostic;
        if let Some(file) = file {
            truncated |= truncate_field(file, MAX_DIAGNOSTIC_FIELD_BYTES);
        }
        truncated |= truncate_field(message, MAX_DIAGNOSTIC_FIELD_BYTES);
        if let Some(detail) = detail {
            truncated |= truncate_field(detail, MAX_DIAGNOSTIC_FIELD_BYTES);
        }
        if let Some(context) = context {
            truncated |= truncate_field(context, MAX_DIAGNOSTIC_FIELD_BYTES);
        }
        let size = serde_json::to_string(&diagnostic).map_or(0, |text| text.len());
        if bytes.saturating_add(size) > MAX_DIAGNOSTIC_BYTES {
            truncated = true;
            break;
        }
        bytes += size;
        kept.push(diagnostic);
    }
    (kept, truncated)
}

enum LineRead {
    Line(String),
    TooLong,
    BadUtf8,
}

/// Reads one newline-delimited message without buffering more than `limit` bytes; an oversized
/// line is drained to its newline so the stream stays synchronized for the next request.
fn read_bounded_line(input: &mut impl BufRead, limit: usize) -> std::io::Result<Option<LineRead>> {
    let mut bytes = Vec::new();
    let mut too_long = false;
    let mut saw_any = false;
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            break;
        }
        saw_any = true;
        if let Some(newline) = available.iter().position(|byte| *byte == b'\n') {
            let chunk = &available[..newline];
            if !too_long {
                if bytes.len().saturating_add(chunk.len()) > limit {
                    too_long = true;
                    bytes.clear();
                } else {
                    bytes.extend_from_slice(chunk);
                }
            }
            input.consume(newline + 1);
            break;
        }
        let length = available.len();
        if !too_long {
            if bytes.len().saturating_add(length) > limit {
                too_long = true;
                bytes.clear();
            } else {
                bytes.extend_from_slice(available);
            }
        }
        input.consume(length);
    }
    if !saw_any {
        return Ok(None);
    }
    if too_long {
        return Ok(Some(LineRead::TooLong));
    }
    match String::from_utf8(bytes) {
        Ok(line) => Ok(Some(LineRead::Line(line))),
        Err(_) => Ok(Some(LineRead::BadUtf8)),
    }
}

/// Serve newline-delimited JSON-RPC until stdin closes. Only responses go to `out`.
pub fn serve(project: &Project, input: impl BufRead, out: impl Write) -> std::io::Result<()> {
    serve_with(project, input, out, Options::default())
}

pub fn serve_with(project: &Project, input: impl BufRead, out: impl Write, options: Options) -> std::io::Result<()> {
    serve_with_audit(project, input, out, options, None)
}

/// Serves over stdio and appends one line per tool call to `audit_log` when given. The log
/// contains the tool name only (plus a timestamp), never queries or source.
pub fn serve_with_audit(
    project: &Project,
    input: impl BufRead,
    mut out: impl Write,
    options: Options,
    audit_log: Option<&Path>,
) -> std::io::Result<()> {
    let mut audit = match audit_log {
        Some(path) => match open_audit(path) {
            Ok(file) => Some(file),
            Err(error) => {
                eprintln!("pho-typeset-mcp: could not open audit log {}: {error}", path.display());
                None
            }
        },
        None => None,
    };
    // `None` means the client did not advertise roots; `Some` is the latest client list.
    let mut roots: Option<Vec<PathBuf>> = None;
    let mut roots_declared = false;
    let mut pending_roots: Option<Value> = None;
    let mut roots_requests = 0u64;
    let mut input = input;
    while let Some(line) = read_bounded_line(&mut input, MAX_MESSAGE_BYTES)? {
        let line = match line {
            LineRead::Line(line) => line,
            LineRead::TooLong => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32600, "message": format!("request exceeds the {MAX_MESSAGE_BYTES} byte message limit") }
                });
                writeln!(out, "{response}")?;
                out.flush()?;
                continue;
            }
            LineRead::BadUtf8 => {
                let response = json!({ "jsonrpc": "2.0", "id": Value::Null, "error": { "code": -32700, "message": "parse error" } });
                writeln!(out, "{response}")?;
                out.flush()?;
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(_) => {
                let response = json!({ "jsonrpc": "2.0", "id": Value::Null, "error": { "code": -32700, "message": "parse error" } });
                writeln!(out, "{response}")?;
                out.flush()?;
                continue;
            }
        };
        let method = request.get("method").and_then(Value::as_str);
        if method.is_none() {
            // A response to our roots/list request; anything else is ignored.
            if let Some(id) = request.get("id")
                && pending_roots.as_ref() == Some(id)
            {
                pending_roots = None;
                roots = Some(parse_roots(&request));
            }
            continue;
        }
        if method == Some("tools/call") {
            let name = request.pointer("/params/name").and_then(Value::as_str).unwrap_or_default();
            write_audit(&mut audit, name);
        }
        let response = handle_with_roots(project, &request, options, roots.as_deref());
        if let Some(response) = response {
            writeln!(out, "{response}")?;
            out.flush()?;
        }
        if method == Some("initialize") && request.pointer("/params/capabilities/roots").is_some_and(|capability| !capability.is_null()) {
            roots_declared = true;
            // Fail closed until the client answers the roots request.
            roots = Some(Vec::new());
        }
        // The spec asks servers not to send requests before the initialized notification.
        let request_roots = method == Some("notifications/initialized") && roots_declared && roots_requests == 0;
        let changed_roots = method == Some("notifications/roots/list_changed") && roots.is_some();
        if changed_roots {
            // Revocation is immediate and fails closed: never authorize against the old roots
            // while the refreshed list is in flight.
            roots = Some(Vec::new());
            pending_roots = None;
        }
        if (request_roots || changed_roots) && pending_roots.is_none() {
            roots_requests += 1;
            let id = Value::String(format!("pho-typeset-roots-{roots_requests}"));
            pending_roots = Some(id.clone());
            writeln!(out, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": "roots/list" }))?;
            out.flush()?;
        }
    }
    Ok(())
}

fn within_roots(project: &Project, roots: Option<&[PathBuf]>) -> bool {
    let Some(roots) = roots else { return true };
    let Ok(project_root) = project.root().canonicalize() else { return false };
    roots.iter().any(|root| root.canonicalize().is_ok_and(|root| project_root.starts_with(root)))
}

fn parse_roots(response: &Value) -> Vec<PathBuf> {
    response
        .pointer("/result/roots")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|root| root.get("uri").and_then(Value::as_str).and_then(file_uri_path))
        .filter(|path| path.is_absolute())
        .collect()
}

fn file_uri_path(uri: &str) -> Option<PathBuf> {
    parse_file_uri(uri, cfg!(windows)).map(PathBuf::from)
}

fn parse_file_uri(uri: &str, windows: bool) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let (authority, path) = if let Some(rest) = rest.strip_prefix("localhost/") {
        ("", format!("/{rest}"))
    } else if rest.starts_with('/') {
        ("", rest.to_owned())
    } else {
        let (authority, path) = rest.split_once('/')?;
        (authority, format!("/{path}"))
    };
    let decoded = percent_decode(&path)?;
    if windows {
        if !authority.is_empty() {
            let share = decoded.trim_start_matches('/').replace('/', "\\");
            return Some(format!("\\\\{authority}\\{share}"));
        }
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
            return Some(decoded[1..].replace('/', "\\"));
        }
        return Some(decoded.replace('/', "\\"));
    }
    if !authority.is_empty() {
        return None;
    }
    Some(decoded)
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = std::str::from_utf8(bytes.get(index + 1..index + 3)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// Rotates the audit log to `<path>.1` once it reaches 1 MiB, keeping one backup.
const MAX_AUDIT_BYTES: u64 = 1024 * 1024;

fn open_audit(path: &Path) -> std::io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::metadata(path).is_ok_and(|metadata| metadata.len() >= MAX_AUDIT_BYTES) {
        let mut backup = path.as_os_str().to_os_string();
        backup.push(".1");
        let backup = PathBuf::from(backup);
        let _ = std::fs::remove_file(&backup);
        // If rotation fails, keep appending to the existing log instead of losing entries.
        let _ = std::fs::rename(path, backup);
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path)
}

fn write_audit(audit: &mut Option<std::fs::File>, name: &str) {
    use std::io::Write as _;
    use std::time::{SystemTime, UNIX_EPOCH};
    let Some(file) = audit.as_mut() else { return };
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_secs()).unwrap_or(0);
    let _ = writeln!(file, "{seconds} tool={name}");
    let _ = file.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn serves_initialize_tools_and_read_only_calls() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\nneedle here\n").unwrap();
        std::fs::write(root.path().join("main.log"), "! Undefined control sequence.\nl.2 \\foo\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let input = Cursor::new(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\"}}\n\
             {\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n\
             {\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n\
             {\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"search\",\"arguments\":{\"query\":\"needle\"}}}\n\
             {\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"diagnostics\"}}\n\
             not json\n",
        );
        let mut output = Vec::new();
        serve(&project, input, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 5, "{text}");
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "pho-typeset");
        assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 4);
        let hits = lines[2]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(hits.contains("main.tex") && hits.contains("2"), "{hits}");
        let diagnostics = lines[3]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(diagnostics.contains("Undefined control sequence"), "{diagnostics}");
        assert_eq!(lines[4]["error"]["code"], -32700);
    }

    #[test]
    fn write_tools_are_opt_in_and_apply_only_a_fresh_preview() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "one\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let read_only = handle(&project, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).unwrap();
        assert_eq!(read_only["result"]["tools"].as_array().unwrap().len(), 4);

        let options = Options { allow_write: true, ..Default::default() };
        let listed = handle_with(&project, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), options).unwrap();
        assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 6);

        let preview = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
                "name": "preview_write", "arguments": { "path": "main.tex", "content": "two\n" } } }),
            options,
        )
        .unwrap();
        let preview: Value = serde_json::from_str(preview["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(preview["diff"].as_str().unwrap().contains("-one"), "{preview}");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "one\n");

        let token = preview["token"].as_str().unwrap();
        let apply = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
                "name": "apply_write", "arguments": { "path": "main.tex", "content": "two\n", "token": token } } }),
            options,
        )
        .unwrap();
        assert_eq!(apply["result"]["isError"], false, "{apply}");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "two\n");

        std::fs::write(root.path().join("main.tex"), "externally changed\n").unwrap();
        let stale = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {
                "name": "apply_write", "arguments": { "path": "main.tex", "content": "two\n", "token": token } } }),
            options,
        )
        .unwrap();
        assert_eq!(stale["result"]["isError"], true, "{stale}");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "externally changed\n");

        let outside = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {
                "name": "preview_write", "arguments": { "path": "../outside.tex", "content": "x" } } }),
            options,
        )
        .unwrap();
        assert_eq!(outside["result"]["isError"], true, "{outside}");
    }

    #[test]
    fn write_tools_reject_binary_unreadable_and_directory_targets() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "one\n").unwrap();
        std::fs::write(root.path().join("binary.tex"), [0xff, 0xfe, 0x00]).unwrap();
        std::fs::create_dir(root.path().join("folder.tex")).unwrap();
        let project = Project::open(root.path()).unwrap();
        let options = Options { allow_write: true, ..Default::default() };
        let call = |id, path, token| {
            handle_with(
                &project,
                &json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
                    "name": "apply_write", "arguments": { "path": path, "content": "replacement", "token": token } } }),
                options,
            )
            .unwrap()
        };
        for path in ["binary.tex", "folder.tex"] {
            let response = call(1, path, "anything");
            assert_eq!(response["result"]["isError"], true, "{path}: {response}");
        }
        assert_eq!(std::fs::read(root.path().join("binary.tex")).unwrap(), [0xff, 0xfe, 0x00]);
        let preview = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
                "name": "preview_write", "arguments": { "path": "binary.tex", "content": "x" } } }),
            options,
        )
        .unwrap();
        assert_eq!(preview["result"]["isError"], true, "{preview}");
    }

    #[test]
    fn file_uri_parsing_supports_unix_windows_drive_and_unc_roots() {
        assert_eq!(parse_file_uri("file:///tmp/a%20b", false).as_deref(), Some("/tmp/a b"));
        assert_eq!(parse_file_uri("file://localhost/tmp/a", false).as_deref(), Some("/tmp/a"));
        assert_eq!(parse_file_uri("file:///C:/Users/me/project", true).as_deref(), Some("C:\\Users\\me\\project"));
        assert_eq!(parse_file_uri("file:///C%3A/Users/me/project", true).as_deref(), Some("C:\\Users\\me\\project"));
        assert_eq!(parse_file_uri("file://server/share/folder", true).as_deref(), Some("\\\\server\\share\\folder"));
        assert_eq!(parse_file_uri("http://example.test/project", true), None);
    }

    #[test]
    fn write_tools_refuse_hidden_paths() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        std::fs::create_dir_all(root.path().join(".git")).unwrap();
        std::fs::write(root.path().join(".git/config"), "secret\n").unwrap();
        std::fs::write(root.path().join(".env"), "TOKEN=secret\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let options = Options { allow_write: true, ..Default::default() };
        for path in [".git/config", ".env"] {
            let preview = handle_with(
                &project,
                &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                    "name": "preview_write", "arguments": { "path": path, "content": "x" } } }),
                options,
            )
            .unwrap();
            assert_eq!(preview["result"]["isError"], true, "{path}: {preview}");
            let apply = handle_with(
                &project,
                &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
                    "name": "apply_write", "arguments": { "path": path, "content": "x", "token": "t" } } }),
                options,
            )
            .unwrap();
            assert_eq!(apply["result"]["isError"], true, "{path}: {apply}");
        }
        assert_eq!(std::fs::read_to_string(root.path().join(".git/config")).unwrap(), "secret\n");
        assert_eq!(std::fs::read_to_string(root.path().join(".env")).unwrap(), "TOKEN=secret\n");
    }

    #[cfg(unix)]
    #[test]
    fn write_tools_refuse_symlink_targets() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let secret = outside.path().join("secret.tex");
        std::fs::write(&secret, "keep\n").unwrap();
        std::os::unix::fs::symlink(&secret, root.path().join("link.tex")).unwrap();
        let project = Project::open(root.path()).unwrap();
        let options = Options { allow_write: true, ..Default::default() };
        let preview = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                "name": "preview_write", "arguments": { "path": "link.tex", "content": "overwrite" } } }),
            options,
        )
        .unwrap();
        assert_eq!(preview["result"]["isError"], true, "{preview}");
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "keep\n");
    }

    #[test]
    fn write_atomic_checks_expected_content_and_keeps_external_changes() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("file.tex");
        std::fs::write(&target, "original").unwrap();
        assert!(matches!(write_atomic_if_unchanged(&target, "stale", "new"), Err(WriteConflict::Changed)));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "original");
        write_atomic_if_unchanged(&target, "original", "new").unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        let fresh = dir.path().join("fresh.tex");
        write_atomic_if_unchanged(&fresh, "", "created").unwrap();
        assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "created");
        assert!(matches!(write_atomic_if_unchanged(&fresh, "", "again"), Err(WriteConflict::Changed)));
        assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "created");
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_preserves_existing_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("shared.tex");
        std::fs::write(&target, "old").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_atomic_if_unchanged(&target, "old", "new").unwrap();
        assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
    }

    #[test]
    fn build_tool_needs_opt_in_trust_and_confirmation() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let call = |options| {
            handle_with(
                &project,
                &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "build", "arguments": { "confirm": true } } }),
                options,
            )
            .unwrap()
        };
        let disabled = call(Options::default());
        assert_eq!(disabled["error"]["code"], -32602, "{disabled}");
        let listed = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
            Options { allow_build: true, trusted: true, ..Default::default() },
        )
        .unwrap();
        assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 5);

        let untrusted = call(Options { allow_build: true, ..Default::default() });
        assert_eq!(untrusted["error"]["code"], -32602, "{untrusted}");
        let unconfirmed = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "build", "arguments": {} } }),
            Options { allow_build: true, trusted: true, ..Default::default() },
        )
        .unwrap();
        assert_eq!(unconfirmed["result"]["isError"], true, "{unconfirmed}");
        assert!(!root.path().join("main.pdf").exists());
    }

    #[cfg(unix)]
    #[test]
    fn client_roots_bound_tool_access_and_refresh_on_change() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_uri = format!("file://{}", outside.path().display());
        let project_uri = format!("file://{}", root.path().display());
        let input = Cursor::new(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{{\"capabilities\":{{\"roots\":{{}}}}}}}}\n             {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}}\n             {{\"jsonrpc\":\"2.0\",\"id\":\"pho-typeset-roots-1\",\"result\":{{\"roots\":[{{\"uri\":\"{outside_uri}\"}}]}}}}\n             {{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{{\"name\":\"list_files\"}}}}\n             {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/roots/list_changed\"}}\n             {{\"jsonrpc\":\"2.0\",\"id\":\"pho-typeset-roots-2\",\"result\":{{\"roots\":[{{\"uri\":\"{project_uri}\"}}]}}}}\n             {{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{{\"name\":\"list_files\"}}}}\n"
        ));
        let mut output = Vec::new();
        serve(&project, input, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 5, "{text}");
        assert_eq!(lines[1]["method"], "roots/list");
        assert_eq!(lines[2]["error"]["code"], -32602, "{}", lines[2]);
        assert_eq!(lines[3]["method"], "roots/list");
        assert_eq!(lines[4]["result"]["isError"], false, "{}", lines[4]);
        assert!(lines[4]["result"]["content"][0]["text"].as_str().unwrap().contains("main.tex"));
    }

    #[cfg(unix)]
    #[test]
    fn roots_change_revokes_access_before_the_refreshed_list_arrives() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root_uri = format!("file://{}", root.path().display());
        let outside_uri = format!("file://{}", outside.path().display());
        let input = Cursor::new(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{{\"capabilities\":{{\"roots\":{{}}}}}}}}\n\
             {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}}\n\
             {{\"jsonrpc\":\"2.0\",\"id\":\"pho-typeset-roots-1\",\"result\":{{\"roots\":[{{\"uri\":\"{root_uri}\"}}]}}}}\n\
             {{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{{\"name\":\"list_files\"}}}}\n\
             {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/roots/list_changed\"}}\n\
             {{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{{\"name\":\"list_files\"}}}}\n\
             {{\"jsonrpc\":\"2.0\",\"id\":\"pho-typeset-roots-2\",\"result\":{{\"roots\":[{{\"uri\":\"{outside_uri}\"}}]}}}}\n\
             {{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{{\"name\":\"list_files\"}}}}\n"
        ));
        let mut output = Vec::new();
        serve(&project, input, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        let response = |id: i64| lines.iter().find(|line| line["id"] == id).unwrap();
        assert_eq!(response(2)["result"]["isError"], false, "{text}");
        assert_eq!(response(3)["error"]["code"], -32602, "roots must clear before reply: {text}");
        assert_eq!(response(4)["error"]["code"], -32602, "{text}");
    }

    #[test]
    fn audit_file_records_only_tool_names() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let log_dir = tempfile::tempdir().unwrap();
        let audit = log_dir.path().join("state/mcp-audit.log");
        let input = Cursor::new(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"search\",\"arguments\":{\"query\":\"needle\"}}}\n             {\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"preview_write\",\"arguments\":{\"path\":\"main.tex\",\"content\":\"secret content\"}}}\n",
        );
        let mut output = Vec::new();
        serve_with_audit(&project, input, &mut output, Options::default(), Some(&audit)).unwrap();
        let text = std::fs::read_to_string(&audit).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].ends_with(" tool=search"), "{text}");
        assert!(lines[1].ends_with(" tool=preview_write"), "{text}");
        assert!(!text.contains("needle") && !text.contains("secret"), "{text}");
    }

    #[test]
    fn audit_file_rotates_once_it_reaches_the_limit() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let log_dir = tempfile::tempdir().unwrap();
        let audit = log_dir.path().join("mcp-audit.log");
        std::fs::create_dir_all(audit.parent().unwrap()).unwrap();
        std::fs::write(&audit, vec![b'x'; MAX_AUDIT_BYTES as usize + 1]).unwrap();
        let input = Cursor::new("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"list_files\"}}\n");
        let mut output = Vec::new();
        serve_with_audit(&project, input, &mut output, Options::default(), Some(&audit)).unwrap();
        let backup = PathBuf::from(format!("{}.1", audit.display()));
        assert!(backup.exists());
        assert!(std::fs::metadata(&backup).unwrap().len() >= MAX_AUDIT_BYTES);
        let current = std::fs::read_to_string(&audit).unwrap();
        assert!(current.ends_with(" tool=list_files\n"), "{current}");
    }

    #[test]
    fn search_rejects_an_oversized_query() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let response = handle(
            &project,
            &json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": "search", "arguments": { "query": "x".repeat(MAX_QUERY_CHARS + 1) } },
            }),
        )
        .unwrap();
        assert_eq!(response["result"]["isError"], true);
    }

    #[test]
    fn tools_work_in_unicode_and_space_project_paths() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("Dự án thử nghiệm 2026");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("main.tex"), "Nội dung cần tìm\n").unwrap();
        let project = Project::open(&root).unwrap();
        let search = handle(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                "name": "search", "arguments": { "query": "cần tìm" } } }),
        )
        .unwrap();
        let hits = search["result"]["content"][0]["text"].as_str().unwrap();
        assert!(hits.contains("main.tex") && hits.contains("\"line\":1"), "{hits}");
        let options = Options { allow_write: true, ..Default::default() };
        let preview = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
                "name": "preview_write", "arguments": { "path": "chương mới.tex", "content": "Nội dung mới\n" } } }),
            options,
        )
        .unwrap();
        let preview: Value = serde_json::from_str(preview["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        let token = preview["token"].as_str().unwrap();
        let apply = handle_with(
            &project,
            &json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
                "name": "apply_write", "arguments": { "path": "chương mới.tex", "content": "Nội dung mới\n", "token": token } } }),
            options,
        )
        .unwrap();
        assert_eq!(apply["result"]["isError"], false, "{apply}");
        assert_eq!(std::fs::read_to_string(root.join("chương mới.tex")).unwrap(), "Nội dung mới\n");
    }

    #[test]
    fn oversized_message_lines_are_rejected_before_parsing_and_stream_continues() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let huge = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{{\"x\":\"{}\"}}}}\n{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}}\n",
            "a".repeat(MAX_MESSAGE_BYTES + 1)
        );
        let mut output = Vec::new();
        serve(&project, Cursor::new(huge), &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert_eq!(lines[0]["error"]["code"], -32600, "{}", lines[0]);
        assert!(lines[0]["error"]["message"].as_str().unwrap().contains("message limit"), "{}", lines[0]);
        assert_eq!(lines[1]["id"], 2);
        assert_eq!(lines[1]["result"], json!({}));
    }

    #[test]
    fn bounded_line_reader_drains_oversized_lines() {
        let mut input = Cursor::new(b"123456789\nok\n".to_vec());
        assert!(matches!(read_bounded_line(&mut input, 4).unwrap(), Some(LineRead::TooLong)));
        match read_bounded_line(&mut input, 4).unwrap() {
            Some(LineRead::Line(line)) => assert_eq!(line, "ok"),
            _ => panic!("expected the next line"),
        }
        assert!(read_bounded_line(&mut input, 4).unwrap().is_none());
    }

    #[test]
    fn log_tail_is_bounded_and_drops_a_partial_first_line() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("main.log");
        std::fs::write(&path, "line1\nline2\nline3\n").unwrap();
        let (tail, truncated) = read_log_tail(&path, 12);
        assert!(truncated);
        assert!(tail.ends_with("line3\n"), "{tail:?}");
        assert!(!tail.contains("line1"));
        let (whole, truncated) = read_log_tail(&path, 1024);
        assert!(!truncated);
        assert!(whole.contains("line1") && whole.contains("line3"));
    }

    #[test]
    fn diagnostics_cap_count_bytes_and_field_length() {
        let diagnostics: Vec<_> = (0..MAX_DIAGNOSTICS + 50)
            .map(|index| pho_typeset_log::Diagnostic::error(format!("{index} {}", "x".repeat(MAX_DIAGNOSTIC_FIELD_BYTES * 2))))
            .collect();
        let (kept, truncated) = bound_diagnostics(diagnostics);
        assert!(truncated);
        assert!(kept.len() <= MAX_DIAGNOSTICS);
        let serialized = serde_json::to_string(&kept).unwrap();
        assert!(serialized.len() <= MAX_DIAGNOSTIC_BYTES + MAX_DIAGNOSTIC_FIELD_BYTES, "{}", serialized.len());
        assert!(kept[0].message.ends_with('…'));
        assert!(kept[0].message.len() <= MAX_DIAGNOSTIC_FIELD_BYTES + '…'.len_utf8());
    }

    #[test]
    fn diagnostics_tool_reads_the_log_tail_and_reports_truncation() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        let project = Project::open(root.path()).unwrap();
        let mut log = String::from("! Early error.\nl.1 x\n");
        log.push_str(&"x\n".repeat((MAX_LOG_TAIL_BYTES as usize / 2) + 10));
        log.push_str("! Late error.\nl.2 y\n");
        std::fs::write(root.path().join("main.log"), log).unwrap();
        let response = handle(&project, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "diagnostics" } })).unwrap();
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        let body: Value = serde_json::from_str(text).unwrap();
        assert_eq!(body["truncated"], true, "{body}");
        let diagnostics = body["diagnostics"].as_array().unwrap();
        assert!(diagnostics.iter().any(|d| d["message"].as_str().unwrap_or_default().contains("Late")), "{diagnostics:?}");
        assert!(!diagnostics.iter().any(|d| d["message"].as_str().unwrap_or_default().contains("Early")), "{diagnostics:?}");
        assert!(text.len() < MAX_RESPONSE_BYTES);
    }

    #[cfg(unix)]
    #[test]
    fn list_files_never_follows_symlinks_outside_the_root() {
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.tex"), "secret\n").unwrap();
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "text\n").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.tex"), root.path().join("leak.tex")).unwrap();
        let project = Project::open(root.path()).unwrap();
        let response = handle(&project, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "list_files" } })).unwrap();
        let files = response["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!files.contains("leak.tex"), "{files}");
    }
}
