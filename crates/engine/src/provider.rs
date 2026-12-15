//! The retex language server behind a build: its `symbols` record is fed to the I/O-free
//! retex-lsp server, which answers hover and completion for the document that was built.
//!
//! The engine keeps its own index for open buffers; this provider adds what only a real build
//! knows (macros and environments from the packages, the bibliography actually cited). It is
//! rebuilt per project/path/symbols change and receives full-text changes, so it never reads files.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

#[cfg(not(windows))]
use ::retex_lsp::{
    server::{Input, Output, Server},
    uri,
};
use serde_json::Value;
#[cfg(not(windows))]
use serde_json::json;

#[cfg(not(windows))]
pub(crate) struct Provider {
    server: Server,
    uri: String,
    text_hash: u64,
    version: i64,
    next_id: u64,
}

#[cfg(not(windows))]
impl Provider {
    pub(crate) fn new(main: &Path, text: &str, symbols: &Value) -> Self {
        let uri = uri::from_path(&main.to_string_lossy());
        let mut server = Server::new();
        let _ = server.handle(Input::Message(json!({
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": { "capabilities": {}, "rootUri": uri::dir(&uri) },
        })));
        let _ = server.handle(Input::Message(json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} })));
        let _ = server.handle(Input::Message(json!({
            "jsonrpc": "2.0", "method": "textDocument/didOpen",
            "params": { "textDocument": { "uri": uri, "languageId": "latex", "version": 1, "text": text } },
        })));
        let (build, _) = server.start_build(&uri, None);
        let mut record = symbols.clone();
        if let Value::Object(fields) = &mut record {
            fields.insert("type".into(), json!("symbols"));
        }
        let _ = server.handle(Input::Records(build, vec![record]));
        let _ = server.handle(Input::Finished(build));
        Self { server, uri, text_hash: hash(text.as_bytes()), version: 1, next_id: 1 }
    }

    /// Full-text sync; the server never reads the file itself.
    pub(crate) fn update_text(&mut self, text: &str) {
        let hash = hash(text.as_bytes());
        if hash == self.text_hash {
            return;
        }
        self.text_hash = hash;
        self.version += 1;
        let _ = self.server.handle(Input::Message(json!({
            "jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {
                "textDocument": { "uri": self.uri, "version": self.version },
                "contentChanges": [{ "text": text }],
            },
        })));
    }

    pub(crate) fn hover(&mut self, text: &str, offset: usize) -> Option<String> {
        self.update_text(text);
        let result = self.request("textDocument/hover", text, offset);
        result.get("contents").and_then(|contents| contents.get("value")).and_then(Value::as_str).map(str::to_owned)
    }

    pub(crate) fn completions(&mut self, text: &str, offset: usize) -> Vec<String> {
        self.update_text(text);
        let result = self.request("textDocument/completion", text, offset);
        let items = result.get("items").and_then(Value::as_array).or_else(|| result.as_array()).cloned().unwrap_or_default();
        // The editor inserts a bare name after `\`, `\ref{` or `\cite{`; snippet labels and
        // environment templates would arrive mangled, so only plain names pass.
        let mut labels: Vec<String> = items
            .iter()
            .filter_map(|item| item["label"].as_str())
            .map(|label| label.strip_prefix('\\').unwrap_or(label).to_owned())
            .filter(|label| {
                !label.is_empty()
                    && !label.starts_with("begin")
                    && !label.starts_with("end")
                    && label.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '@' | ':' | '-' | '_' | '.'))
            })
            .collect();
        labels.sort();
        labels.dedup();
        labels.truncate(12);
        labels
    }

    pub(crate) fn definition(&mut self, text: &str, offset: usize) -> Vec<Location> {
        self.update_text(text);
        let result = self.request("textDocument/definition", text, offset);
        locations(&result)
    }

    pub(crate) fn references(&mut self, text: &str, offset: usize, include_declaration: bool) -> Vec<Location> {
        self.update_text(text);
        let result =
            self.request_with("textDocument/references", text, offset, Some(json!({ "context": { "includeDeclaration": include_declaration } })));
        locations(&result)
    }

    fn request(&mut self, method: &str, text: &str, offset: usize) -> Value {
        self.request_with(method, text, offset, None)
    }

    fn request_with(&mut self, method: &str, text: &str, offset: usize, extra: Option<Value>) -> Value {
        let (line, character) = position(text, offset);
        self.next_id += 1;
        let id = self.next_id;
        let mut params = json!({
            "textDocument": { "uri": self.uri },
            "position": { "line": line, "character": character },
        });
        if let (Some(extra), Some(fields)) = (extra, params.as_object_mut()) {
            for (key, value) in extra.as_object().into_iter().flatten() {
                fields.insert(key.clone(), value.clone());
            }
        }
        let outputs = self.server.handle(Input::Message(json!({
            "jsonrpc": "2.0", "id": id, "method": method, "params": params,
        })));
        outputs
            .into_iter()
            .find_map(|output| match output {
                Output::Message(message) if message["id"] == id => Some(message["result"].clone()),
                _ => None,
            })
            .unwrap_or(Value::Null)
    }
}

/// On Windows the experimental retex backend is disabled; the provider returns no extra
/// results so the engine's own local index answers semantic queries.
#[cfg(windows)]
pub(crate) struct Provider;

#[cfg(windows)]
impl Provider {
    pub(crate) fn new(_main: &Path, _text: &str, _symbols: &Value) -> Self {
        Self
    }

    pub(crate) fn update_text(&mut self, _text: &str) {}

    pub(crate) fn hover(&mut self, _text: &str, _offset: usize) -> Option<String> {
        None
    }

    pub(crate) fn completions(&mut self, _text: &str, _offset: usize) -> Vec<String> {
        Vec::new()
    }

    pub(crate) fn definition(&mut self, _text: &str, _offset: usize) -> Vec<Location> {
        Vec::new()
    }

    pub(crate) fn references(&mut self, _text: &str, _offset: usize, _include_declaration: bool) -> Vec<Location> {
        Vec::new()
    }
}

/// A definition or reference location: a file and a zero-based line with a UTF-16 column.
pub(crate) struct Location {
    pub path: PathBuf,
    pub line: u32,
    pub character: u32,
}

#[cfg(not(windows))]
fn locations(result: &Value) -> Vec<Location> {
    let items: Vec<&Value> = match result {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![result],
        _ => Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|item| {
            let uri = item.get("uri")?.as_str()?;
            let path = uri::to_path(uri)?;
            let start = item.pointer("/range/start")?;
            Some(Location {
                path: PathBuf::from(path),
                line: start.get("line")?.as_u64()? as u32,
                character: start.get("character")?.as_u64()? as u32,
            })
        })
        .collect()
}

/// LSP positions count UTF-16 code units per line; the engine's offsets count characters.
#[cfg(not(windows))]
fn position(text: &str, offset: usize) -> (u32, u32) {
    let mut line = 0u32;
    let mut character = 0u32;
    for ch in text.chars().take(offset) {
        if ch == '\n' {
            line += 1;
            character = 0;
        } else {
            character += ch.len_utf16() as u32;
        }
    }
    (line, character)
}

pub(crate) fn hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}
