use std::{
    collections::BTreeMap,
    io::Read as _,
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
};

use crate::{EngineError, Result};
use pho_typeset_project::{FileKind, MAX_FILE_BYTES, Project};
use serde::{Deserialize, Serialize};

// ponytail: literal, non-overlapping matches; add a syntax index if project search needs richer queries.
pub(crate) fn find(text: &str, query: &str, cursor: usize, backward: bool) -> Option<Range<usize>> {
    let matches = || text.match_indices(query).map(|(start, _)| start..start + query.len());
    if backward {
        matches().take_while(|range| range.end <= cursor).last().or_else(|| matches().last())
    } else {
        matches().find(|range| range.start >= cursor).or_else(|| matches().next())
    }
}

pub(crate) fn size_check(text: &str, query: &str, replacement: &str, count: usize) -> Result<()> {
    if replacement.len() > query.len() && text.len().saturating_add(count.saturating_mul(replacement.len() - query.len())) as u64 > MAX_FILE_BYTES {
        return Err(EngineError::Io("replacement would make the buffer larger than the editor's file size limit".into()));
    }
    Ok(())
}

/// The limit for a buffer produced by a regex replacement, whose growth `size_check` cannot predict.
pub(crate) fn result_size_check(len: usize) -> Result<()> {
    if len as u64 > MAX_FILE_BYTES {
        return Err(EngineError::Io("replacement would make the buffer larger than the editor's file size limit".into()));
    }
    Ok(())
}

const MAX_RESULTS: usize = 500;
pub(crate) const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_PATTERN_BYTES: usize = 10 * 1024 * 1024;
// Only regex Find has these additional cooperative and deterministic work limits.
const MAX_REGEX_LINE: usize = 32 * 1024;
const MAX_REGEX_WORK: usize = 64 * 1024 * 1024;
const REGEX_TIME: std::time::Duration = std::time::Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct FindOptions {
    pub query: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// Search input is always literal. The regex engine supplies Unicode simple case folding and
/// word boundaries, returning byte offsets in the original text, not a lowercased copy.
pub(crate) fn literal_pattern(query: &str, match_case: bool, whole_word: bool) -> std::result::Result<regex::Regex, regex::Error> {
    let mut pattern = regex::escape(query);
    if whole_word {
        let word = regex::RegexBuilder::new(r"\A\w\z").size_limit(MAX_PATTERN_BYTES).build()?;
        // A word edge consists of Unicode letters, marks, numbers, connectors, or join controls.
        // Only assert boundaries at word edges of the query: a TeX command such as \section
        // can start next to prose (the literal backslash is already a delimiter).
        let left = query.chars().next().is_some_and(|ch| word.is_match(&query[..ch.len_utf8()]));
        let right = query.char_indices().next_back().is_some_and(|(offset, _)| word.is_match(&query[offset..]));
        if left {
            pattern.insert_str(0, r"\b");
        }
        if right {
            pattern.push_str(r"\b");
        }
    }
    regex::RegexBuilder::new(&pattern).case_insensitive(!match_case).size_limit(MAX_PATTERN_BYTES).build()
}

#[derive(Serialize, Deserialize)]
pub struct SearchHit {
    pub file: PathBuf,
    pub line: u32,
    pub column: usize,
    pub preview: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct SearchReport {
    pub hits: Vec<SearchHit>,
    pub skipped: usize,
    pub limited: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern_error: Option<PatternError>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignored_empty: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub work_limited: bool,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternError {
    Invalid,
    TooLarge,
}

pub(crate) struct SearchJob {
    pub report: Receiver<SearchReport>,
    cancel: Arc<AtomicBool>,
}

impl Drop for SearchJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub(crate) fn is_source(path: &Path) -> bool {
    match FileKind::from_path(path) {
        FileKind::Tex | FileKind::Typst | FileKind::Bib | FileKind::Class | FileKind::Style => true,
        FileKind::Other => path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ["txt", "md", "toml"].iter().any(|supported| ext.eq_ignore_ascii_case(supported))),
        FileKind::Image => false,
    }
}

// One worker per session and one replaceable queued request. Separate reply channels
// bind results/errors to their submitting job, even when completion races cancellation.
struct Request {
    project: Project,
    root_pin: std::fs::File,
    buffers: BTreeMap<PathBuf, String>,
    options: FindOptions,
    cancel: Arc<AtomicBool>,
    tx: mpsc::Sender<SearchReport>,
}

pub(crate) struct SearchWorker {
    pending: Arc<Mutex<Option<Request>>>,
    wake: SyncSender<()>,
}

impl SearchWorker {
    pub fn new() -> std::io::Result<Self> {
        let pending: Arc<Mutex<Option<Request>>> = Arc::default();
        let slot = pending.clone();
        let (wake, wait) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("pho-typeset-search".into()).spawn(move || {
            while wait.recv().is_ok() {
                let request = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some(request) = request {
                    request.run();
                }
            }
        })?;
        Ok(Self { pending, wake })
    }

    pub fn start(
        &self,
        project: Project,
        root_pin: std::fs::File,
        buffers: BTreeMap<PathBuf, String>,
        options: FindOptions,
    ) -> std::io::Result<SearchJob> {
        let (tx, report) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(Request { project, root_pin, buffers, options, cancel: cancel.clone(), tx });
        match self.wake.try_send(()) {
            Ok(()) | Err(TrySendError::Full(())) => Ok(SearchJob { report, cancel }),
            Err(TrySendError::Disconnected(())) => Err(std::io::Error::other("the search worker stopped unexpectedly")),
        }
    }
}

impl Request {
    fn run(self) {
        let Self { mut project, root_pin, buffers, options, cancel, tx } = self;
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let pattern = if options.regex {
            regex::RegexBuilder::new(&options.query)
                .case_insensitive(!options.match_case)
                .size_limit(MAX_PATTERN_BYTES)
                .dfa_size_limit(MAX_PATTERN_BYTES)
                .build()
        } else {
            literal_pattern(&options.query, options.match_case, options.whole_word)
        };
        let report = match pattern {
            Ok(pattern) if !cancel.load(Ordering::Relaxed) => scan(&mut project, &root_pin, buffers, &pattern, options.regex, &cancel),
            Ok(_) => return,
            Err(error) => SearchReport {
                pattern_error: Some(match error {
                    regex::Error::CompiledTooBig(_) => PatternError::TooLarge,
                    _ => PatternError::Invalid,
                }),
                ..Default::default()
            },
        };
        if !cancel.load(Ordering::Relaxed) {
            let _ = tx.send(report);
        }
    }
}

// Read only the selected regular handle, never a re-resolved filename. Debit
// input before decoding so invalid UTF-8 cannot bypass the aggregate ceiling.
fn read_source(root: &crate::history_io::Directory, relative: &Path, remaining: &mut usize) -> std::io::Result<Option<String>> {
    use std::io::{Error, ErrorKind};
    let parent = root.subdirectory(relative.parent().ok_or_else(|| Error::other("no parent"))?)?;
    let name = relative.file_name().ok_or_else(|| Error::other("no source name"))?;
    let file = parent.open_regular(name)?;
    let meta = file.metadata()?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(Error::other("file too large"));
    }
    let len = meta.len() as usize;
    let Some(next) = remaining.checked_sub(len) else { return Ok(None) };
    *remaining = next;
    let mut bytes = Vec::new();
    (&file).take(meta.len()).read_to_end(&mut bytes)?;
    parent.verify_regular_handle(name, &file)?;
    let after = file.metadata()?;
    if bytes.len() != len || after.len() != meta.len() || after.modified().ok() != meta.modified().ok() {
        return Err(Error::other("source changed"));
    }
    String::from_utf8(bytes).map(Some).map_err(|_| Error::from(ErrorKind::InvalidData))
}

fn scan(
    project: &mut Project,
    root_pin: &std::fs::File,
    mut buffers: BTreeMap<PathBuf, String>,
    pattern: &regex::Regex,
    raw: bool,
    cancel: &AtomicBool,
) -> SearchReport {
    let started = std::time::Instant::now();
    let mut work = MAX_REGEX_WORK;
    let mut report = SearchReport::default();
    let Ok(root) = crate::history_io::Directory::open(project.root()).and_then(|dir| {
        dir.verify_file_identity(root_pin)?;
        Ok(dir)
    }) else {
        report.limited = true;
        return report;
    };
    if project.refresh_files().is_err() {
        report.limited = true;
    }
    let candidates: std::collections::BTreeSet<_> =
        project.files().iter().filter(|file| is_source(&file.path)).map(|file| file.path.clone()).chain(buffers.keys().cloned()).collect();
    let mut remaining = MAX_BYTES;
    for path in candidates {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(relative) = path.strip_prefix(project.root()) else { continue };
        if relative.to_str().is_none() {
            report.skipped += 1;
            continue;
        }
        let text = if let Some(text) = buffers.remove(&path) {
            let Some(next) = remaining.checked_sub(text.len()) else {
                report.limited = true;
                break;
            };
            remaining = next;
            text
        } else {
            match read_source(&root, relative, &mut remaining) {
                Ok(Some(text)) => text,
                Ok(None) => {
                    report.limited = true;
                    break;
                }
                Err(_) => {
                    report.skipped += 1;
                    continue;
                }
            }
        };
        for (index, line) in text.lines().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return report;
            }
            // Never split a long line into fake anchors or silently drop its matches.
            if raw && (line.len() > MAX_REGEX_LINE || started.elapsed() > REGEX_TIME) {
                report.limited = true;
                report.work_limited = true;
                return report;
            }
            let (mut previous, mut column) = (0, 1);
            let mut at = 0;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return report;
                }
                if raw {
                    // Charge the entire suffix before asking the engine to inspect it, even
                    // when no match is returned. Empty matches must also consume budget.
                    let Some(left) = work.checked_sub((line.len() - at).max(1)) else {
                        report.limited = true;
                        report.work_limited = true;
                        return report;
                    };
                    if started.elapsed() > REGEX_TIME {
                        report.limited = true;
                        report.work_limited = true;
                        return report;
                    }
                    work = left;
                }
                let Some(found) = pattern.find_at(line, at) else { break };
                let start = found.start();
                at = found.end();
                if found.is_empty() {
                    report.ignored_empty = true;
                    let Some(ch) = line[at..].chars().next() else { break };
                    at += ch.len_utf8();
                    continue;
                }
                if report.hits.len() == MAX_RESULTS {
                    report.limited = true;
                    return report;
                }
                column += line[previous..start].chars().count();
                previous = start;
                let left = line[..start].char_indices().rev().nth(31).map_or(0, |(offset, _)| offset);
                let mut snippet = line[left..].chars();
                let mut preview: String = snippet.by_ref().take(140).collect();
                if left != 0 {
                    preview.insert(0, '…');
                }
                if snippet.next().is_some() {
                    preview.push('…');
                }
                report.hits.push(SearchHit { file: relative.to_path_buf(), line: index as u32 + 1, column, preview });
            }
        }
    }
    report
}

#[cfg(test)]
mod fp2_tests {
    use super::*;
    #[test]
    fn bytes_are_charged_before_decode_and_checked_through_project_handles() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("bad.tex"), [0xff; 4]).unwrap();
        std::fs::write(tmp.path().join("ok.tex"), b"hello").unwrap();
        let root = crate::history_io::Directory::open(&tmp.path().canonicalize().unwrap()).unwrap();
        let mut left = 9;
        assert!(read_source(&root, Path::new("bad.tex"), &mut left).is_err());
        assert_eq!(left, 5);
        assert_eq!(read_source(&root, Path::new("ok.tex"), &mut left).unwrap().as_deref(), Some("hello"));
        assert_eq!(left, 0);
        assert!(read_source(&root, Path::new("ok.tex"), &mut left).unwrap().is_none());
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().unwrap();
            std::fs::write(outside.path().join("private.tex"), b"outside").unwrap();
            std::os::unix::fs::symlink(outside.path(), tmp.path().join("linked")).unwrap();
            std::os::unix::fs::symlink(outside.path().join("private.tex"), tmp.path().join("link.tex")).unwrap();
            for unsafe_name in ["linked/private.tex", "link.tex", "../private.tex"] {
                assert!(read_source(&root, Path::new(unsafe_name), &mut left).is_err());
            }
        }
    }
}
