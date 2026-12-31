//! Turn TeX, package, BibTeX and Typst logs into structured diagnostics.
//!
//! The parser is deliberately tolerant: a log is user data and may be truncated, interleaved or
//! produced by a different engine. Unknown lines are ignored, never fatal.

#![forbid(unsafe_code)]

use std::{collections::HashSet, path::Path, sync::OnceLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
            Self::Info => "Info",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Latex,
    Package,
    Bibtex,
    Biber,
    Typst,
    Build,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Latex => "LaTeX",
            Self::Package => "Package",
            Self::Bibtex => "BibTeX",
            Self::Biber => "Biber",
            Self::Typst => "Typst",
            Self::Build => "Build",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Path as written in the log, made relative to the project root when possible.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
    pub detail: Option<String>,
    /// The source line TeX printed after `l.<n>`, when the log carried it.
    pub context: Option<String>,
    pub source: Source,
}

impl Diagnostic {
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            file: None,
            line: None,
            column: None,
            message: message.into(),
            detail: None,
            context: None,
            source: Source::Build,
        }
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, ..Self::error(message) }
    }

    /// Resolve a log path against the project root. Absolute paths outside the root stay as-is.
    pub fn absolute_file(&self, root: &Path) -> Option<std::path::PathBuf> {
        let file = self.file.as_deref()?;
        let path = Path::new(file);
        if path.is_absolute() { Some(path.to_path_buf()) } else { Some(root.join(path)) }
    }
}

pub fn parse(log: &str, root: &Path) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let lines: Vec<&str> = log.lines().collect();
    let open_files = open_files(&lines, root);
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index].trim_end();
        if line.is_empty() {
            index += 1;
            continue;
        }

        if let Some(captures) = file_line_regex().and_then(|regex| regex.captures(line)) {
            let file = captures.get(1).map(|m| m.as_str()).unwrap_or_default();
            let line_number = captures.get(2).and_then(|m| m.as_str().parse::<u32>().ok());
            let message = captures.get(3).map(|m| m.as_str().trim()).unwrap_or_default();
            if looks_like_file(file) && !message.is_empty() {
                let severity = if is_error_text(message) { Severity::Error } else { Severity::Warning };
                let context = source_context(&lines, index, line_number);
                push(
                    &mut diagnostics,
                    Diagnostic {
                        severity,
                        file: Some(normalize_file(file, root)),
                        line: line_number,
                        column: None,
                        message: message.to_string(),
                        detail: explain(message).map(str::to_string),
                        context,
                        source: if message.contains("Fatal error") || message.contains("Emergency stop") { Source::Build } else { Source::Latex },
                    },
                );
                index += 1;
                continue;
            }
        }

        if let Some(message) = line.strip_prefix("! ") {
            let message = message.trim();
            let (file, line_number) = nearby_location(&lines, index, root);
            let context = source_context(&lines, index, line_number);
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Error,
                    file,
                    line: line_number,
                    column: None,
                    message: message.to_string(),
                    detail: explain(message).map(str::to_string),
                    context,
                    source: if message.contains("pdfTeX error") { Source::Build } else { Source::Latex },
                },
            );
            index += 1;
            continue;
        }

        if line.contains("Warning:") {
            let source = warning_source(line);
            let message = line.split_once("Warning:").map(|(_, rest)| rest.trim()).unwrap_or(line).to_string();
            let line_number = warning_record_line(&lines, index, line, &message);
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Warning,
                    file: file_at(&lines, &open_files, index, root),
                    line: line_number,
                    column: None,
                    message,
                    detail: explain(line).map(str::to_string),
                    context: None,
                    source,
                },
            );
            index += 1;
            continue;
        }

        if line.starts_with("Overfull ") || line.starts_with("Underfull ") {
            let kind = if line.starts_with("Overfull") { "Overfull" } else { "Underfull" };
            let line_number =
                lines_regex().and_then(|regex| regex.captures(line)).and_then(|c| c.get(1)).and_then(|m| m.as_str().parse::<u32>().ok());
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Warning,
                    file: file_at(&lines, &open_files, index, root),
                    line: line_number,
                    column: None,
                    message: line.to_string(),
                    detail: Some(match kind {
                        "Overfull" => "Content is wider than the text block. Check long formulas, URLs or images.".into(),
                        _ => "Content is looser than the text block. Check line breaking, justification or a narrow column.".into(),
                    }),
                    context: None,
                    source: Source::Latex,
                },
            );
            index += 1;
            continue;
        }

        if line.contains("Fatal error occurred") || line == "No pages of output." || line.starts_with("!pdfTeX error:") {
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Error,
                    file: file_at(&lines, &open_files, index, root),
                    line: nearby_input_line(&lines, index),
                    column: None,
                    message: line.trim_start_matches("==> ").to_string(),
                    detail: Some("TeX did not produce a PDF. Fix the first error above and build again.".into()),
                    context: None,
                    source: Source::Build,
                },
            );
            index += 1;
            continue;
        }

        index += 1;
    }

    sort_and_dedup(diagnostics)
}

/// Parse Typst's `--diagnostic-format short` output. Build failure without a diagnostic is handled by the caller.
pub fn parse_typst(log: &str, root: &Path) -> Vec<Diagnostic> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    // Try a locationless header first, so a location mentioned in its message stays in the message.
    let Some(regex) = RE.get_or_init(|| Regex::new(r"^(?:(.+?):([0-9]+):([0-9]+): )??(error|warning): (.+)$").ok()) else {
        return Vec::new();
    };
    let diagnostics = log
        .lines()
        .filter_map(|line| {
            let captures = regex.captures(line.trim_end())?;
            Some(Diagnostic {
                severity: if &captures[4] == "error" { Severity::Error } else { Severity::Warning },
                file: captures.get(1).map(|file| normalize_log_path(file.as_str(), root)),
                line: captures.get(2).and_then(|line| line.as_str().parse().ok()),
                column: captures.get(3).and_then(|column| column.as_str().parse().ok()),
                message: captures[5].to_string(),
                detail: None,
                context: None,
                source: Source::Typst,
            })
        })
        .collect();
    sort_and_dedup(diagnostics)
}

/// `MESSAGE---line N of file F`, the form BibTeX uses for a real error.
fn bibtex_error(line: &str) -> Option<(&str, u32, &str)> {
    let (message, rest) = line.split_once("---line ")?;
    let (number, file) = rest.split_once(" of file ")?;
    Some((message.trim(), number.trim().parse().ok()?, file.trim()))
}

/// Biber's console format is `LEVEL - message`; its file log normally
/// prefixes that with `[milliseconds] Module.pm:line> `. Recognize only
/// the anchored structure, not a severity spelling within a message.
fn biber_record(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    let record = if let Some(prefixed) = line.strip_prefix('[') {
        let (elapsed, rest) = prefixed.split_once("] ")?;
        if elapsed.is_empty() || !elapsed.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let (location, record) = rest.split_once("> ")?;
        let (module, source_line) = location.rsplit_once(':')?;
        if !module.ends_with(".pm")
            || !module.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'/' | b':' | b'.'))
            || source_line.is_empty()
            || !source_line.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        record
    } else {
        line
    };
    record.split_once(" - ")
}

/// Select the bibliography diagnostic dialect from an actual startup
/// header near the beginning of the log, never a quoted message later.
pub fn bibliography_source(log: &str) -> Source {
    if log.lines().take(32).any(|line| {
        biber_record(line).is_some_and(|(level, message)| {
            level == "INFO"
                && message.strip_prefix("This is Biber ").is_some_and(|version| version.as_bytes().first().is_some_and(u8::is_ascii_digit))
        })
    }) {
        Source::Biber
    } else {
        Source::Bibtex
    }
}

fn parse_biber(log: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in log.lines() {
        let Some((level, message)) = biber_record(line) else { continue };
        let severity = match level {
            "WARN" => Severity::Warning,
            "ERROR" | "FATAL" => Severity::Error,
            _ => continue,
        };
        let message = message.trim();
        if message.is_empty() {
            continue;
        }
        // Biber's own temporary rewritten data inputs are not verified
        // editor source paths. Preserve the actual cause as text, no jump.
        diagnostics.push(Diagnostic {
            severity,
            file: None,
            line: None,
            column: None,
            message: message.to_owned(),
            detail: explain(message).map(str::to_string),
            context: None,
            source: Source::Biber,
        });
    }
    sort_and_dedup(diagnostics)
}

/// Diagnostics from a `.blg` file (BibTeX) or a Biber log.
pub fn parse_bibliography(log: &str, source: Source) -> Vec<Diagnostic> {
    if source == Source::Biber {
        return parse_biber(log);
    }
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut previous: &str = "";
    for line in log.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((message, line_number, file)) = bibtex_error(line) {
            // A bare marker, or `while executing`, carries the cause on the previous line.
            let context = message.is_empty() || message.eq_ignore_ascii_case("while executing");
            let message = if context && !previous.is_empty() { previous } else { message };
            if message.is_empty() {
                continue;
            }
            if context
                && let Some(existing) =
                    diagnostics.iter_mut().find(|diagnostic| diagnostic.severity == Severity::Error && diagnostic.message == message)
            {
                // Upgrade the cause emitted from the previous line with its location.
                existing.message = format!("{file}:{line_number}: {message}");
                continue;
            }
            // The staged `.aux` and the style `.bst` are never published; keep the location in the
            // text so the card stays informative without a dead click target.
            let unpublished = context || Path::new(file).extension().is_some_and(|extension| extension == "aux" || extension == "bst");
            let (file, line_number, message) = if unpublished {
                (None, None, format!("{file}:{line_number}: {message}"))
            } else {
                (Some(file.to_string()), Some(line_number), message.to_string())
            };
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Error,
                    file,
                    line: line_number,
                    column: None,
                    message: message.clone(),
                    detail: explain(&message).map(str::to_string),
                    context: None,
                    source,
                },
            );
        } else if let Some((message, file)) = line.split_once("---while reading file ") {
            // `I found no \citation commands---while reading file main.aux`; the aux is staged.
            let message = format!("{}: {}", file.trim(), message.trim());
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Error,
                    file: None,
                    line: None,
                    column: None,
                    message: message.clone(),
                    detail: explain(&message).map(str::to_string),
                    context: None,
                    source,
                },
            );
        } else if (line.contains("(There was") || line.contains("(There were")) && line.contains("error message") {
            // The summary above names no cause; keep it only when no specific error was found.
            if diagnostics.iter().any(|diagnostic| diagnostic.severity == Severity::Error) {
                continue;
            }
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Error,
                    file: None,
                    line: None,
                    column: None,
                    message: line.to_string(),
                    detail: explain(line).map(str::to_string),
                    context: None,
                    source,
                },
            );
        } else if let Some(message) = line.strip_prefix("Warning--") {
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Warning,
                    file: None,
                    line: None,
                    column: None,
                    message: message.trim().to_string(),
                    detail: explain(message).map(str::to_string),
                    context: None,
                    source,
                },
            );
        } else if line.contains("I couldn't open database file")
            || line.contains("I couldn't open style file")
            || line.starts_with("ERROR - ")
            || line.contains("error message")
        {
            push(
                &mut diagnostics,
                Diagnostic {
                    severity: Severity::Error,
                    file: None,
                    line: None,
                    column: None,
                    message: line.to_string(),
                    detail: explain(line).map(str::to_string),
                    context: None,
                    source,
                },
            );
        }
        previous = line;
    }
    sort_and_dedup(diagnostics)
}

fn push(diagnostics: &mut Vec<Diagnostic>, diagnostic: Diagnostic) {
    diagnostics.push(diagnostic);
}

fn sort_and_dedup(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut seen = HashSet::new();
    diagnostics.retain(|d| {
        let key = (d.severity, d.file.clone(), d.line, d.column, d.message.clone());
        seen.insert(key)
    });
    diagnostics.sort_by(|a, b| {
        (a.file.is_none(), a.file.as_deref().unwrap_or_default(), a.line, a.column, a.message.as_str()).cmp(&(
            b.file.is_none(),
            b.file.as_deref().unwrap_or_default(),
            b.line,
            b.column,
            b.message.as_str(),
        ))
    });
    diagnostics
}

fn looks_like_file(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return false;
    }
    [".tex", ".sty", ".cls", ".bib", ".aux", ".bbl", ".def", ".clo", ".cfg", ".ltx"].iter().any(|ext| lower.ends_with(ext))
        || text.contains('/')
        || text.contains('\\')
}

fn is_error_text(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("error")
        || lower.contains("undefined control sequence")
        || lower.contains("emergency stop")
        || lower.contains("fatal")
        || lower.contains("missing")
        || lower.contains("not found")
        || lower.contains("runaway")
        || lower.contains("too many")
}

fn normalize_file(file: &str, root: &Path) -> String {
    normalize_log_path(file.trim().trim_start_matches('('), root)
}

fn normalize_log_path(file: &str, root: &Path) -> String {
    let file = file.trim_start_matches("./");
    let path = Path::new(file);
    if let Ok(relative) = path.strip_prefix(root) {
        return relative.to_string_lossy().replace('\\', "/");
    }
    file.replace('\\', "/")
}

fn nearby_location(lines: &[&str], index: usize, root: &Path) -> (Option<String>, Option<u32>) {
    let mut file = None;
    let mut line = None;
    for candidate in lines.iter().skip(index + 1).take(8) {
        if line.is_none() {
            line = line_number_in(candidate).or_else(|| latex_line_number(candidate));
        }
        if file.is_none()
            && let Some(captures) = file_line_regex().and_then(|regex| regex.captures(candidate))
            && let Some(path) = captures.get(1)
            && looks_like_file(path.as_str())
        {
            file = Some(normalize_file(path.as_str(), root));
        }
        if line.is_some() && file.is_some() {
            break;
        }
    }
    (file, line)
}

/// The file a message on line `index` belongs to: a `file:line:` prefix on the line itself, or
/// else the innermost file TeX had open when it wrote the line.
fn file_at(lines: &[&str], open_files: &[Option<String>], index: usize, root: &Path) -> Option<String> {
    if let Some(captures) = file_line_regex().and_then(|regex| regex.captures(lines[index]))
        && let Some(path) = captures.get(1)
        && looks_like_file(path.as_str())
    {
        return Some(normalize_file(path.as_str(), root));
    }
    open_files.get(index).cloned().flatten()
}

/// For each log line, the innermost file open at its start.
///
/// TeX writes `(path` when it opens a file and `)` when it closes it, so a stack over the
/// parentheses of the whole log tracks the current file; a parenthesis that does not open a
/// file (`(see the transcript file)`, `(+20)`) is pushed as a placeholder so the stack stays
/// balanced. Paths end at whitespace or a parenthesis, which is how TeX prints them when
/// `max_print_line` is large, as the build sets it.
fn open_files(lines: &[&str], root: &Path) -> Vec<Option<String>> {
    let mut stack: Vec<Option<String>> = Vec::new();
    let mut at_start = Vec::with_capacity(lines.len());
    for line in lines {
        at_start.push(stack.iter().rev().find_map(Clone::clone));
        let chars: Vec<char> = line.chars().collect();
        let mut index = 0;
        while index < chars.len() {
            match chars[index] {
                '(' => {
                    let token: String = chars[index + 1..].iter().take_while(|ch| !ch.is_whitespace() && **ch != '(' && **ch != ')').collect();
                    // Keep the established simple-token interpretation first.
                    // Actual TeX sometimes writes a complete unquoted path
                    // containing spaces, even for a quoted input command.
                    let token = if looks_like_path(&token) { token } else { space_path_token(&chars[index + 1..]).unwrap_or(token) };
                    let file = (!token.is_empty() && looks_like_path(&token)).then(|| normalize_log_path(&token, root));
                    index += 1 + token.chars().count();
                    stack.push(file);
                }
                ')' => {
                    stack.pop();
                    index += 1;
                }
                _ => index += 1,
            }
        }
    }
    at_start
}

/// A narrow fallback for exact compiler-emitted open-path segments whose
/// first whitespace token is not a path. Never probe the filesystem or
/// join fragments across lines; reject ambiguous second path prefixes.
fn space_path_token(chars: &[char]) -> Option<String> {
    const MAX_PATH_CHARS: usize = 4096;
    let tail: String = chars.iter().take_while(|ch| !matches!(**ch, '(' | ')')).take(MAX_PATH_CHARS + 1).collect();
    if tail.chars().count() > MAX_PATH_CHARS {
        return None;
    }
    let path = tail.trim_end_matches(' ');
    if !path.contains(' ')
        || !(path.starts_with("./") || path.starts_with('/') || Path::new(path).is_absolute())
        || path.chars().any(|ch| ch.is_control() || ch == '"')
        || path.contains(" ./")
        || path.contains(" /")
    {
        return None;
    }
    let extension = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(extension.as_str(), "tex" | "ltx" | "sty" | "cls" | "bib" | "aux" | "bbl" | "def" | "clo" | "cfg" | "fd") {
        return None;
    }
    Some(path.to_owned())
}

/// A token TeX printed after `(` that names a file: a path (`./x`, `/abs/x`, `dir/x`) with an extension.
fn looks_like_path(token: &str) -> bool {
    let extension = Path::new(token).extension().is_some_and(|extension| !extension.is_empty() && extension.len() <= 12);
    token.contains('/') && extension
}

/// LaTeX's WarningNoLine intentionally has no input line; never borrow
/// from an adjacent warning/error. MessageBreak continuations are emitted
/// with the same package/class marker, or the LaTeX warning indent.
fn warning_record_line(lines: &[&str], index: usize, header: &str, message: &str) -> Option<u32> {
    let suffix_line = |text: &str| {
        let (_, suffix) = text.trim_end().rsplit_once("on input line ")?;
        suffix.strip_suffix('.').unwrap_or(suffix).parse::<u32>().ok()
    };
    if let Some(line) = suffix_line(message) {
        return Some(line);
    }
    let marker = header.strip_prefix("Package ").or_else(|| header.strip_prefix("Class ")).and_then(|rest| {
        let (name, _) = rest.split_once(" Warning:")?;
        (!name.is_empty() && !name.chars().any(|ch| ch.is_whitespace() || matches!(ch, '(' | ')'))).then(|| format!("({name})"))
    });
    let prefix = if let Some(marker) = &marker {
        marker.as_str()
    } else if header.starts_with("LaTeX Warning:") {
        "               "
    } else {
        return None;
    };
    for candidate in lines.iter().skip(index + 1).take(5) {
        let Some(rest) = candidate.strip_prefix(prefix) else { break };
        if rest.trim().is_empty() || (marker.is_some() && !rest.starts_with(' ')) {
            break;
        }
        if let Some(line) = suffix_line(rest) {
            return Some(line);
        }
    }
    None
}

fn nearby_input_line(lines: &[&str], index: usize) -> Option<u32> {
    lines.iter().skip(index + 1).take(5).find_map(|line| line_number_in(line).or_else(|| latex_line_number(line)))
}

fn line_number_in(text: &str) -> Option<u32> {
    input_line_regex().and_then(|regex| regex.captures(text)).and_then(|c| c.get(1)).and_then(|m| m.as_str().parse().ok())
}

fn latex_line_number(text: &str) -> Option<u32> {
    latex_line_regex().and_then(|regex| regex.captures(text)).and_then(|c| c.get(1)).and_then(|m| m.as_str().parse().ok())
}

fn warning_source(line: &str) -> Source {
    if line.starts_with("Package ") || line.starts_with("Class ") { Source::Package } else { Source::Latex }
}

pub fn explain(message: &str) -> Option<&'static str> {
    let lower = message.to_ascii_lowercase();
    if lower.contains("undefined control sequence") {
        Some("The command is not defined. Check its spelling, or load the package that provides it.")
    } else if lower.contains("file") && lower.contains("not found") {
        Some("A file or package is missing from the TeX distribution. Install it or fix the path.")
    } else if lower.contains("missing $ inserted") {
        Some("Math mode was not closed, or a special character was used outside math.")
    } else if lower.contains("runaway argument") {
        Some("A group or argument is not closed. Check braces and the end of the command.")
    } else if lower.contains("undefined references") {
        Some("Run LaTeX again after the labels settle, or check that the referenced label exists.")
    } else if lower.contains("citation") && lower.contains("undefined") {
        Some("The citation key is missing from the bibliography, or BibTeX/Biber has not run.")
    } else if lower.contains("emergency stop") {
        Some("TeX stopped. The first error above is usually the cause; fix it and build again.")
    } else if lower.contains("too many") && lower.contains("error") {
        Some("TeX stopped after too many errors. Fix the earliest error first.")
    } else if lower.contains("couldn't open database file") {
        Some("The bibliography database path is wrong or the file is missing.")
    } else {
        None
    }
}

/// The source line TeX prints after an error, as `l.<n> <text>`.
fn source_context(lines: &[&str], index: usize, line: Option<u32>) -> Option<String> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    let regex = RE.get_or_init(|| Regex::new(r"^l\.(\d+)\s+(.*)$").ok()).as_ref()?;
    lines.iter().skip(index + 1).take(4).find_map(|next| {
        let captures = regex.captures(next.trim_start())?;
        let number = captures.get(1)?.as_str().parse::<u32>().ok()?;
        (line.is_none_or(|line| line == number)).then(|| captures.get(2).map(|text| text.as_str().trim().to_string()).unwrap_or_default())
    })
}

fn file_line_regex() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(.+?):(\d+):\s*(.+)$").ok()).as_ref()
}

fn input_line_regex() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"on input line (\d+)").ok()).as_ref()
}

fn latex_line_regex() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^l\.(\d+)").ok()).as_ref()
}

fn lines_regex() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"at lines? (\d+)").ok()).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> &'static Path {
        Path::new("/project")
    }

    #[test]
    fn parses_short_typst_diagnostics() {
        // Original examples with both located and locationless diagnostic headers.
        let absolute = root().join("draft.typ");
        let log = format!(
            "{}:7:3: error: unknown variable: title\n\
             ./draft.typ:7:9: error: unknown variable: title\n\
             C:\\notes\\part one.typ:2:4: warning: unknown font family\n\
             error: could not open input.typ:1:2: warning: not a second diagnostic\n\
             unrelated tool output\n",
            absolute.display(),
        );
        let diagnostics = parse_typst(&log, root());
        assert_eq!(diagnostics.len(), 4);
        let warning = &diagnostics[0];
        assert_eq!(warning.severity, Severity::Warning);
        assert_eq!(warning.file.as_deref(), Some("C:/notes/part one.typ"));
        assert_eq!((warning.line, warning.column), (Some(2), Some(4)));
        for (diagnostic, column) in diagnostics[1..3].iter().zip([3, 9]) {
            assert_eq!(diagnostic.severity, Severity::Error);
            assert_eq!(diagnostic.file.as_deref(), Some("draft.typ"));
            assert_eq!((diagnostic.line, diagnostic.column), (Some(7), Some(column)));
            assert_eq!(diagnostic.message, "unknown variable: title");
        }
        let unlocated = &diagnostics[3];
        assert_eq!(unlocated.severity, Severity::Error);
        assert!(unlocated.file.is_none() && unlocated.line.is_none() && unlocated.column.is_none());
        assert_eq!(unlocated.message, "could not open input.typ:1:2: warning: not a second diagnostic");
    }

    #[test]
    fn parses_file_line_errors() {
        let log = "./main.tex:12: Undefined control sequence.\nl.12 \\foo\n";
        let diagnostics = parse(log, root());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert_eq!(diagnostics[0].file.as_deref(), Some("main.tex"));
        assert_eq!(diagnostics[0].line, Some(12));
        assert!(diagnostics[0].detail.is_some());
        assert_eq!(diagnostics[0].context.as_deref(), Some("\\foo"));
    }

    #[test]
    fn parses_classic_errors_and_finds_the_line() {
        let log = "! LaTeX Error: File `missing.sty' not found.\n\ntype X to quit\n\nl.5 \\usepackage{missing}\n";
        let diagnostics = parse(log, root());
        assert!(diagnostics.iter().any(|d| d.severity == Severity::Error && d.line == Some(5)));
    }

    #[test]
    fn parses_warnings_with_input_lines() {
        let log = "LaTeX Warning: Reference `fig:one' on page 2 undefined on input line 44.\n";
        let diagnostics = parse(log, root());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(diagnostics[0].line, Some(44));
    }

    #[test]
    fn parses_overfull_boxes() {
        let log = "Overfull \\hbox (12.3pt too wide) in paragraph at lines 10--12\n";
        let diagnostics = parse(log, root());
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(diagnostics[0].line, Some(10));
    }

    #[test]
    fn parses_biber_file_and_console_severity_without_guessing_editor_source() {
        let log = "[0] Config.pm:307> INFO - This is Biber 2.19\n[284] Biber.pm:131> WARN - I didn't find a database entry for 'missing' (section 0)\n[192] Utils.pm:399> ERROR - BibTeX subsystem: /tmp/biber_tmp_fixture/data.utf8, line 3, syntax error\n[4] Biber/Input/file/bibtex.pm:40> FATAL - Fatal input\nERROR - Console error\n[192] Biber.pm:136> INFO - ERRORS: 2\n[not-a-number] Biber.pm:1> ERROR - forged prefix\n";
        assert_eq!(bibliography_source(log), Source::Biber);
        assert_eq!(bibliography_source("INFO - This is Biber 2.20\n"), Source::Biber);
        assert_eq!(bibliography_source("Warning--INFO - This is Biber 2.19\n"), Source::Bibtex);
        assert_eq!(bibliography_source("[3] NotAModule:1> INFO - This is Biber 2.19\n"), Source::Bibtex);
        let diagnostics = parse_bibliography(log, bibliography_source(log));
        assert_eq!(diagnostics.len(), 4, "{diagnostics:?}");
        assert!(diagnostics.iter().all(|diagnostic| diagnostic.source == Source::Biber && diagnostic.file.is_none() && diagnostic.line.is_none()));
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.severity == Severity::Warning && diagnostic.message.contains("missing")));
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.severity == Severity::Error && diagnostic.message.contains("syntax error")));
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.severity == Severity::Error && diagnostic.message == "Fatal input"));
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.severity == Severity::Error && diagnostic.message == "Console error"));
    }

    #[test]
    fn parses_bibtex_warnings() {
        let log = "Warning--I didn't find a database entry for \"missing\"\n";
        let diagnostics = parse_bibliography(log, Source::Bibtex);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].source, Source::Bibtex);
    }

    #[test]
    fn parses_the_specific_bibtex_error_instead_of_its_summary() {
        let log =
            "Illegal, another \\bibstyle command---line 213 of file thesis.aux\n : \\bibstyle\n :          {plain}\n(There was 1 error message)\n";
        let diagnostics = parse_bibliography(log, Source::Bibtex);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        // The staged .aux is not published; the location stays in the message, not a dead link.
        assert_eq!(diagnostics[0].file, None);
        assert_eq!(diagnostics[0].line, None);
        assert!(diagnostics[0].message.starts_with("thesis.aux:213: "));
        assert!(diagnostics[0].message.contains("another \\bibstyle command"));
        let summary = parse_bibliography("(There was 1 error message)\n", Source::Bibtex);
        assert_eq!(summary.len(), 1);
        assert_eq!(summary[0].severity, Severity::Error);
        let style =
            parse_bibliography("I couldn't open style file missing.bst\n---line 4 of file main.aux\n(There was 1 error message)\n", Source::Bibtex);
        assert_eq!(style.len(), 1);
        assert!(style[0].message.starts_with("main.aux:4: I couldn't open style file"));
        let reading =
            parse_bibliography("I found no \\citation commands---while reading file main.aux\n(There was 1 error message)\n", Source::Bibtex);
        assert_eq!(reading.len(), 1);
        assert!(reading[0].message.starts_with("main.aux: I found no \\citation commands"));
        let plural =
            parse_bibliography("Bad one---line 1 of file a.bib\nBad two---line 2 of file a.bib\n(There were 2 error messages)\n", Source::Bibtex);
        assert_eq!(plural.len(), 2);
        assert!(plural.iter().all(|diagnostic| diagnostic.file.as_deref() == Some("a.bib") && diagnostic.line.is_some()));
        let executing = parse_bibliography(
            "Too many commas in name 1 of \"Doe, John, Jr.\" for entry x\nwhile executing---line 1049 of file plain.bst\n(There was 1 error message)\n",
            Source::Bibtex,
        );
        assert_eq!(executing.len(), 1);
        assert_eq!(executing[0].file, None);
        assert!(executing[0].message.starts_with("plain.bst:1049: Too many commas"));
    }

    #[test]
    fn warnings_belong_to_the_file_tex_has_open() {
        let log = "(./main.tex\nLaTeX2e <2024-11-01>\n(/usr/share/texlive/texmf-dist/tex/latex/base/article.cls\nDocument Class: article\n(/usr/share/texlive/texmf-dist/tex/latex/base/size11.clo))\n(./sections/method.tex)\n\nLaTeX Warning: Reference `eq:energy' on page 1 undefined on input line 22.\n\n(/usr/share/texmf/tex/latex/lm/t1lmtt.fd\nFile: t1lmtt.fd 2015/05/01 v1.6.1 Font defs for Latin Modern\n)\nLaTeX Warning: Reference `sec:method' on page 1 undefined on input line 26.\n\n(./sections/method.tex\nLaTeX Warning: Reference `x' on page 1 undefined on input line 3.\n)\nOverfull \\hbox (26.7pt too wide) in paragraph at lines 2--27\n[]\\T1/cmr/m/n/10.95 (+20) text\n\nLaTeX Warning: There were undefined references.\n\n )\n";
        let diagnostics = parse(log, root());
        let file_of =
            |needle: &str| diagnostics.iter().find(|diagnostic| diagnostic.message.contains(needle)).and_then(|diagnostic| diagnostic.file.clone());
        // Closed font and section files no longer claim later warnings, and names lose the `)`.
        assert_eq!(file_of("eq:energy").as_deref(), Some("main.tex"));
        assert_eq!(file_of("sec:method").as_deref(), Some("main.tex"));
        assert_eq!(file_of("`x'").as_deref(), Some("sections/method.tex"));
        assert_eq!(file_of("Overfull").as_deref(), Some("main.tex"));
        assert_eq!(file_of("There were undefined references").as_deref(), Some("main.tex"));
    }

    #[test]
    fn warnings_keep_exact_compiler_open_path_with_spaces() {
        // Actual pdfTeX emits the filename without quotes even when the
        // input command quotes it.
        let log = "(./main.tex\n(./sections/chapter one.tex\n\nPackage dotfixture Warning: Space path warning on input line 2.\n\n)\n)";
        let diagnostics = parse(log, root());
        assert_eq!(diagnostics[0].file.as_deref(), Some("sections/chapter one.tex"));
        assert_eq!(diagnostics[0].line, Some(2));
    }

    #[test]
    fn space_path_fallback_refuses_ambiguous_segments_and_preserves_simple_token() {
        for (open, expected) in [
            ("./sections/chapter one.tex", "sections/chapter one.tex"),
            ("/project/dir one/chapter.tex", "dir one/chapter.tex"),
            ("./bad note ./other.tex", "main.tex"),
            ("./bad note.tex trailing", "main.tex"),
            ("dir/chapter one.tex", "main.tex"),
            ("./plain.tex extra words", "plain.tex"),
        ] {
            let log = format!("(./main.tex\n({open}\nPackage dotfixture Warning: Test on input line 2.\n)\n)");
            let diagnostics = parse(&log, Path::new("/project"));
            assert_eq!(diagnostics[0].file.as_deref(), Some(expected), "{open}");
        }
    }

    #[test]
    fn warning_line_belongs_only_to_the_same_record() {
        // Actual pdfTeX 1.40.25 output from the synthetic WarningNoLine,
        // Warning and MessageBreak fixture, including blank separators.
        let log = "(./main.tex\n\nPackage dotfixture Warning: First no line.\n\n\nPackage dotfixture Warning: Second with line on input line 4.\n\n\nPackage dotfixture Warning: Continuation\n(dotfixture)                Last line on input line 5.\n\nClass article Warning: Class first\n(article)              class last on input line 6.\n\nLaTeX Warning: LaTeX first\n               LaTeX last on input line 7.\n\n)";
        let diagnostics = parse(log, root());
        let line = |needle: &str| diagnostics.iter().find(|d| d.message.contains(needle)).unwrap().line;
        assert_eq!(line("First no line"), None);
        assert_eq!(line("Second with line"), Some(4));
        assert_eq!(line("Continuation"), Some(5));
        assert_eq!(line("Class first"), Some(6));
        assert_eq!(line("LaTeX first"), Some(7));
    }

    #[test]
    fn warning_record_stops_at_unrelated_marker_or_next_warning() {
        let log = "Package first Warning: No line.\n(second)               Other line on input line 8.\nPackage second Warning: Neighbor on input line 9.\nLaTeX Warning: Summary.\nPackage second Warning: Later on input line 10.\n";
        let diagnostics = parse(log, root());
        let line = |needle: &str| diagnostics.iter().find(|d| d.message.contains(needle)).unwrap().line;
        assert_eq!(line("No line"), None);
        assert_eq!(line("Neighbor"), Some(9));
        assert_eq!(line("Summary"), None);
        assert_eq!(line("Later"), Some(10));
    }

    #[test]
    fn package_warnings_point_at_the_package_file() {
        let log = "(./main.tex (/usr/share/texlive/texmf-dist/tex/latex/hyperref/hyperref.sty\nPackage hyperref Warning: Token not allowed in a PDF string (Unicode):\n(hyperref)                removing `math shift' on input line 12.\n))\n";
        let diagnostics = parse(log, root());
        assert_eq!(diagnostics[0].file.as_deref(), Some("/usr/share/texlive/texmf-dist/tex/latex/hyperref/hyperref.sty"));
    }

    #[test]
    fn deduplicates_repeated_messages() {
        let log = "LaTeX Warning: There were undefined references.\nLaTeX Warning: There were undefined references.\n";
        assert_eq!(parse(log, root()).len(), 1);
    }
}
