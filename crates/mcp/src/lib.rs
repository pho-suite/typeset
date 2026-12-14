//! A small MCP server over stdio: project information, file listing, literal search and
//! diagnostics, plus opt-in write and build tools. Newline-delimited JSON-RPC, as the stdio
//! transport specifies. Nothing is written or built unless the user opted in on the command
//! line and the call carries its confirmation; no shell or network tool is exposed.

use std::io::{BufRead, Write};

use serde_json::{Value, json};
use photypeset_project::Project;

const PROTOCOL_VERSION: &str = "2025-06-18";
/// Long queries are pointless for a literal search and make a client mistake expensive.
const MAX_QUERY_CHARS: usize = 256;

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
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(Value::as_str).unwrap_or_default();
    // Notifications carry no id and get no response.
    let id = id?;
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": request.pointer("/params/protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "photypeset", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools(options) })),
        "tools/call" => call(project, request.pointer("/params").unwrap_or(&Value::Null), options),
        other => Err((-32601, format!("unknown method {other}"))),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
    })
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

fn call(project: &Project, params: &Value, options: Options) -> Result<Value, (i32, String)> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
    // Audit on stderr: the tool and nothing else, so queries and source never enter the log.
    eprintln!("photypeset-mcp: tool={name}");
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let text = match name {
        "project_info" => Ok(json!({
            "root": project.root(),
            "main": project.main_relative(),
            "engine": project.config().engine().map(|engine| format!("{engine:?}")),
            "files": project.files().len(),
        })),
        "list_files" => Ok(json!(project.files().iter().map(|file| &file.relative).collect::<Vec<_>>())),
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
            let artifacts = photypeset_build::artifact_paths(project).map_err(|error| (-32603, error.to_string()))?;
            let log = std::fs::read_to_string(&artifacts.log_path).unwrap_or_default();
            let bibliography = std::fs::read_to_string(&artifacts.bibliography_log_path).ok();
            let mut diagnostics =
                if project.is_typst() { photypeset_log::parse_typst(&log, project.root()) } else { photypeset_log::parse(&log, project.root()) };
            if let Some(text) = bibliography {
                diagnostics.extend(photypeset_log::parse_bibliography(&text, photypeset_log::Source::Bibtex));
            }
            Ok(json!({ "log": artifacts.log_path, "diagnostics": diagnostics }))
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
            let current = std::fs::read_to_string(&target).unwrap_or_default();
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
                return Ok(content(&json!({ "path": path, "token": token, "created": !target.exists(), "diff": diff }).to_string(), false));
            }
            let expected = arguments.get("token").and_then(Value::as_str).unwrap_or_default();
            if expected != token {
                return Ok(content("the file changed since the preview; preview again", true));
            }
            if let Err(error) = write_atomic(&target, new_text) {
                return Ok(content(&error, true));
            }
            return Ok(content(&json!({ "path": path, "written": true }).to_string(), false));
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
            let mut session = photypeset_engine::Session::new();
            let main = project.main_relative();
            session.open_project_with_main(project.root(), Some(std::path::Path::new(&main))).map_err(|error| (-32603, error.to_string()))?;
            session.execute("build.run", &json!({ "trusted": true })).map_err(|error| (-32603, error.to_string()))?;
            while session.status().is_running() {
                session.poll_build();
                if session.status().is_running() {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
            Ok(json!({
                "ok": session.status() == photypeset_engine::BuildStatus::Succeeded,
                "status": session.status().label(),
                "pdf": session.last_good_pdf().map(|path| path.display().to_string()),
                "diagnostics": session.diagnostics(),
                "error": session.last_error(),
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

fn write_atomic(target: &std::path::Path, content: &str) -> Result<(), String> {
    let parent = target.parent().ok_or_else(|| "the path has no parent folder".to_string())?;
    let mut file = tempfile::Builder::new().prefix(".photypeset-mcp-").tempfile_in(parent).map_err(|error| error.to_string())?;
    std::io::Write::write_all(&mut file, content.as_bytes()).map_err(|error| error.to_string())?;
    file.as_file().sync_all().map_err(|error| error.to_string())?;
    file.persist(target).map_err(|error| error.error.to_string())?;
    Ok(())
}

fn content(text: &str, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

/// Serve newline-delimited JSON-RPC until stdin closes. Only responses go to `out`.
pub fn serve(project: &Project, input: impl BufRead, out: impl Write) -> std::io::Result<()> {
    serve_with(project, input, out, Options::default())
}

pub fn serve_with(project: &Project, input: impl BufRead, mut out: impl Write, options: Options) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => handle_with(project, &request, options),
            Err(_) => Some(json!({ "jsonrpc": "2.0", "id": Value::Null, "error": { "code": -32700, "message": "parse error" } })),
        };
        if let Some(response) = response {
            writeln!(out, "{response}")?;
            out.flush()?;
        }
    }
    Ok(())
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
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "photypeset");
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
