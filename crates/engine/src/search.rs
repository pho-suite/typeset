use std::{
    collections::BTreeMap,
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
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
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_PATTERN_BYTES: usize = 10 * 1024 * 1024;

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

pub(crate) fn start(mut project: Project, buffers: BTreeMap<PathBuf, String>, pattern: regex::Regex) -> std::io::Result<SearchJob> {
    let (tx, report) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    std::thread::Builder::new().name("pho-typeset-search".into()).spawn(move || {
        let output = scan(&mut project, buffers, &pattern, &stop);
        let _ = tx.send(output);
    })?;
    Ok(SearchJob { report, cancel })
}

fn scan(project: &mut Project, mut buffers: BTreeMap<PathBuf, String>, pattern: &regex::Regex, cancel: &AtomicBool) -> SearchReport {
    let mut report = SearchReport::default();
    if project.refresh_files().is_err() {
        report.limited = true;
    }
    let candidates: std::collections::BTreeSet<_> =
        project.files().iter().filter(|file| is_source(&file.path)).map(|file| file.path.clone()).chain(buffers.keys().cloned()).collect();
    let mut bytes = 0_usize;
    for path in candidates {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let text = if let Some(text) = buffers.remove(&path) {
            text
        } else {
            // Recheck containment in case a listed file or directory was replaced with a symlink.
            if path.canonicalize().ok().as_deref() != Some(path.as_path()) {
                report.skipped += 1;
                continue;
            }
            match project.read_text(&path) {
                Ok(text) => text,
                Err(_) => {
                    report.skipped += 1;
                    continue;
                }
            }
        };
        bytes = bytes.saturating_add(text.len());
        if bytes > MAX_BYTES {
            report.limited = true;
            break;
        }
        let Ok(relative) = path.strip_prefix(project.root()) else { continue };
        if relative.to_str().is_none() {
            report.skipped += 1;
            continue;
        }
        for (index, line) in text.lines().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return report;
            }
            let (mut previous, mut column) = (0, 1);
            for found in pattern.find_iter(line) {
                if cancel.load(Ordering::Relaxed) {
                    return report;
                }
                let start = found.start();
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
