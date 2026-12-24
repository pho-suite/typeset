//! Local review comments per project, stored beside the recovery drafts. Nothing is shared.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MAX_BYTES: u64 = 512 * 1024;
const MAX_COMMENTS: usize = 500;

/// Why an existing comments store could not be loaded; a missing file is an empty store.
#[derive(Debug)]
pub(crate) enum LoadError {
    TooLarge(u64),
    TooMany(usize),
    Invalid(String),
    Io(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge(size) => write!(formatter, "the comments file is too large ({size} bytes; limit {MAX_BYTES})"),
            Self::TooMany(count) => write!(formatter, "the comments file has too many comments ({count}; limit {MAX_COMMENTS})"),
            Self::Invalid(message) => write!(formatter, "the comments file is not valid JSON: {message}"),
            Self::Io(message) => write!(formatter, "the comments file could not be read: {message}"),
        }
    }
}

/// One reply in a comment thread; `parent` is the index of the reply it answers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reply {
    pub text: String,
    pub parent: Option<usize>,
}

impl Serialize for Reply {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("Reply", 2)?;
        state.serialize_field("text", &self.text)?;
        state.serialize_field("parent", &self.parent)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for Reply {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Plain(String),
            Threaded {
                text: String,
                #[serde(default)]
                parent: Option<usize>,
            },
        }
        Ok(match Raw::deserialize(deserializer)? {
            Raw::Plain(text) => Reply { text, parent: None },
            Raw::Threaded { text, parent } => Reply { text, parent },
        })
    }
}

/// Local review disposition. The original quote and proposal are retained even after a decision.
/// Pending is a durable no-reapply marker, not proof that the source edit has been saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Decision {
    Pending,
    Accepted,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Comment {
    pub file: String,
    /// Char offsets in the file when the comment was written.
    pub start: usize,
    pub end: usize,
    /// The text the anchor pointed at; a mismatch means the comment moved.
    pub quote: String,
    pub text: String,
    pub resolved: bool,
    /// Short local replies, oldest first.
    #[serde(default)]
    pub replies: Vec<Reply>,
    /// A proposed replacement for the quoted text; applied only when the user chooses.
    #[serde(default)]
    pub suggestion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<Decision>,
}

fn portable(mut comment: Comment) -> Comment {
    // Never carry a local Pending acceptance into a different project/import. Accepted and
    // rejected proposals remain resolved and retain their original text for review.
    if comment.decision.take().is_some_and(|decision| decision != Decision::Pending) {
        comment.resolved = true;
    }
    comment
}

const EXPORT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct ExportFile {
    version: u32,
    comments: Vec<Comment>,
}

/// Writes review comments as a versioned JSON file; returns the number written.
pub(crate) fn export(path: &Path, comments: &[Comment], private_roots: &[&Path]) -> io::Result<usize> {
    let comments: Vec<Comment> = comments.iter().filter(|comment| !comment.text.trim().is_empty()).cloned().map(portable).collect();
    if comments.len() > MAX_COMMENTS {
        return Err(io::Error::other(format!("too many comments to export ({}; limit {MAX_COMMENTS})", comments.len())));
    }
    let staged = serde_json::to_vec(&ExportFile { version: EXPORT_VERSION, comments: comments.clone() }).map_err(io::Error::other)?;
    if staged.len() as u64 > MAX_BYTES {
        return Err(io::Error::other("the comments file is larger than the export limit"));
    }
    pho_typeset_engine::publish_legacy_review_export(path, private_roots, &staged)?;
    Ok(comments.len())
}

/// Reads a review comments export (or a bare comment list), rejecting bad versions and oversized files.
pub(crate) fn import(path: &Path) -> io::Result<Vec<Comment>> {
    let bytes = pho_typeset_engine::read_review_state_file(path, MAX_BYTES)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::other("the comments file is larger than the import limit"));
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    let comments = match value {
        serde_json::Value::Array(_) => serde_json::from_value::<Vec<Comment>>(value).map_err(io::Error::other)?,
        serde_json::Value::Object(ref object) => {
            let version = object.get("version").and_then(serde_json::Value::as_u64).unwrap_or(0);
            if version != u64::from(EXPORT_VERSION) {
                return Err(io::Error::other("unsupported comments file version"));
            }
            serde_json::from_value::<ExportFile>(value).map_err(io::Error::other)?.comments
        }
        _ => return Err(io::Error::other("the file is not a comments export")),
    };
    let comments: Vec<Comment> = comments.into_iter().filter(|comment| !comment.text.trim().is_empty()).map(portable).collect();
    if comments.len() > MAX_COMMENTS {
        return Err(io::Error::other(format!("too many comments to import ({}; limit {MAX_COMMENTS})", comments.len())));
    }
    Ok(comments)
}

/// Appends comments that are not already present (same file, range, text and suggestion), never
/// replacing existing ones.
pub(crate) fn merge(existing: &mut Vec<Comment>, incoming: Vec<Comment>) -> usize {
    let mut added = 0;
    for comment in incoming {
        if existing.len() >= MAX_COMMENTS {
            break;
        }
        if comment.text.trim().is_empty() {
            continue;
        }
        let duplicate = existing.iter().any(|known| {
            known.file == comment.file
                && known.start == comment.start
                && known.end == comment.end
                && known.text == comment.text
                && known.suggestion == comment.suggestion
        });
        if !duplicate {
            existing.push(comment);
            added += 1;
        }
    }
    added
}

/// Nesting depth of reply `index`, capped so a malformed cycle cannot loop.
pub(crate) fn reply_depth(replies: &[Reply], index: usize) -> usize {
    let mut depth = 0;
    let mut current = index;
    while depth < 8 {
        let Some(reply) = replies.get(current) else { break };
        let Some(parent) = reply.parent else { break };
        if parent == current || parent >= replies.len() {
            break;
        }
        depth += 1;
        current = parent;
    }
    depth
}

pub(crate) fn path(dir: &Path, root: &Path) -> PathBuf {
    let hash =
        root.as_os_str().as_encoded_bytes().iter().fold(0xcbf29ce484222325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3));
    dir.join(format!("comments-{hash:016x}.json"))
}

// A local decision is durable state, even if the rest of its record was corrupted.
fn malformed_decision(comment: &Comment) -> bool {
    comment
        .decision
        .is_some_and(|decision| comment.text.trim().is_empty() || comment.suggestion.is_none() || comment.resolved != (decision != Decision::Pending))
}

pub(crate) fn load(path: &Path) -> Result<Vec<Comment>, LoadError> {
    let bytes = match pho_typeset_engine::read_review_state_file(path, MAX_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(LoadError::Io(error.to_string())),
    };
    if bytes.len() as u64 > MAX_BYTES {
        return Err(LoadError::TooLarge(bytes.len() as u64));
    }
    let comments = serde_json::from_slice::<Vec<Comment>>(&bytes).map_err(|error| LoadError::Invalid(error.to_string()))?;
    if comments.iter().any(malformed_decision) {
        return Err(LoadError::Invalid("malformed local review decision; refusing to erase it".into()));
    }
    let comments: Vec<Comment> = comments.into_iter().filter(|comment| !comment.text.trim().is_empty()).collect();
    if comments.len() > MAX_COMMENTS {
        return Err(LoadError::TooMany(comments.len()));
    }
    Ok(comments)
}

fn ensure_replaceable(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(io::Error::other("refusing to save comments over a symlink"));
            }
            if !metadata.is_file() {
                return Err(io::Error::other("the comments path is not a regular file"));
            }
            if metadata.len() > MAX_BYTES {
                return Err(io::Error::other(format!("the existing comments file is too large ({} bytes; limit {MAX_BYTES})", metadata.len())));
            }
            let bytes = pho_typeset_engine::read_review_state_file(path, MAX_BYTES)?;
            if bytes.len() as u64 > MAX_BYTES {
                return Err(io::Error::other("the existing comments file is too large"));
            }
            let existing = serde_json::from_slice::<Vec<Comment>>(&bytes)
                .map_err(|error| io::Error::other(format!("refusing to overwrite unreadable comments: {error}")))?;
            if existing.len() > MAX_COMMENTS {
                return Err(io::Error::other(format!("refusing to overwrite {} comments (limit {MAX_COMMENTS})", existing.len())));
            }
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(crate) fn save(path: &Path, comments: &[Comment]) -> io::Result<()> {
    save_inner(path, comments, None)
}

/// The project's recovery lock serializes cooperating writers. Check the exact snapshot
/// immediately before publishing a staged decision; this is not a cross-process atomic CAS.
pub(crate) fn save_if_unchanged(path: &Path, expected: &[Comment], comments: &[Comment]) -> io::Result<()> {
    save_inner(path, comments, Some(expected))
}

fn save_inner(path: &Path, comments: &[Comment], expected: Option<&[Comment]>) -> io::Result<()> {
    if comments.iter().any(malformed_decision) {
        return Err(io::Error::other("malformed local review decision; refusing to erase it"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let comments: Vec<&Comment> = comments.iter().filter(|comment| !comment.text.trim().is_empty()).collect();
    if comments.len() > MAX_COMMENTS {
        return Err(io::Error::other(format!("too many comments to save ({}; limit {MAX_COMMENTS})", comments.len())));
    }
    let staged = serde_json::to_vec(&comments).map_err(io::Error::other)?;
    if staged.len() as u64 > MAX_BYTES {
        return Err(io::Error::other(format!("the comments file would be too large ({} bytes; limit {MAX_BYTES})", staged.len())));
    }
    ensure_replaceable(path)?;
    let mut file = tempfile::Builder::new().prefix(".comments-").tempfile_in(path.parent().unwrap_or(Path::new(".")))?;
    io::Write::write_all(&mut file, &staged)?;
    file.as_file().sync_all()?;
    let current = load(path).map_err(|err| io::Error::other(err.to_string()))?;
    if let Some(expected) = expected {
        if current != expected {
            return Err(io::Error::other("stored comments changed; reopen the review"));
        }
    } else {
        // Legacy modal, import and automatic relocation must never overwrite an active or
        // terminal decision. Only the checked decision controller changes those records.
        let old: Vec<_> = current.iter().filter(|comment| comment.decision.is_some()).collect();
        let new: Vec<_> = comments.iter().copied().filter(|comment| comment.decision.is_some()).collect();
        if old != new {
            return Err(io::Error::other("review decisions changed; reopen the review"));
        }
    }
    file.persist(path).map_err(|error| error.error)?;
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}

/// A snapshot-relative identity for selection in the reader. It survives filtering, ordering,
/// resolve/reply updates, and never selects a different row if the anchor itself changes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CommentIdentity {
    file: String,
    start: usize,
    end: usize,
    quote: String,
    text: String,
    suggestion: Option<String>,
}

impl Comment {
    pub(crate) fn identity(&self) -> CommentIdentity {
        CommentIdentity {
            file: self.file.clone(),
            start: self.start,
            end: self.end,
            quote: self.quote.clone(),
            text: self.text.clone(),
            suggestion: self.suggestion.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnchorStatus {
    Exact(usize, usize),
    Moved(usize, usize),
    Invalid,
    Missing,
    Ambiguous,
    Unavailable,
}

impl AnchorStatus {
    pub(crate) fn range(self) -> Option<(usize, usize)> {
        match self {
            Self::Exact(start, end) | Self::Moved(start, end) => Some((start, end)),
            _ => None,
        }
    }
}

fn well_formed(comment: &Comment) -> bool {
    !comment.quote.is_empty() && comment.end.checked_sub(comment.start) == Some(comment.quote.chars().count())
}

fn unique_quote(comment: &Comment, text: &str) -> AnchorStatus {
    let Some(first) = text.find(&comment.quote) else { return AnchorStatus::Missing };
    // Advance by one complete scalar, not the quote length: overlapping repetitions also
    // constitute ambiguity (e.g. "aa" occurs twice in "aaa").
    let next = first + text[first..].chars().next().map_or(1, char::len_utf8);
    if text[next..].contains(&comment.quote) {
        return AnchorStatus::Ambiguous;
    }
    let start = text[..first].chars().count();
    AnchorStatus::Moved(start, start + comment.quote.chars().count())
}

/// Exact character coordinates are stronger than a repeated quote. Only a stale, well-formed
/// address can be relocated, and only when its quote appears exactly once.
pub(crate) fn anchor_status(comment: &Comment, text: &str) -> AnchorStatus {
    if !well_formed(comment) || comment.end > text.chars().count() {
        return AnchorStatus::Invalid;
    }
    if anchored(comment, text) { AnchorStatus::Exact(comment.start, comment.end) } else { unique_quote(comment, text) }
}

/// Editing demands stronger evidence than a read-only jump: the exact quote at the
/// original range must also be its only occurrence in the current buffer.
pub(crate) fn safe_to_apply(comment: &Comment, text: &str) -> bool {
    comment.decision.is_none()
        && !comment.resolved
        && anchored(comment, text)
        && unique_quote(comment, text) == AnchorStatus::Moved(comment.start, comment.end)
}

/// Keep a moved comment on a unique quote; do not turn an ambiguous match into an exact anchor.
pub(crate) fn relocate(comment: &Comment, text: &str) -> Comment {
    match anchor_status(comment, text) {
        AnchorStatus::Moved(start, end) => Comment { start, end, ..comment.clone() },
        _ => comment.clone(),
    }
}

/// Character-level edit summary: common prefix/suffix plus both text lengths.
pub(crate) struct EditMap {
    pub prefix_chars: usize,
    pub suffix_chars: usize,
    pub before_chars: usize,
    pub after_chars: usize,
}

impl EditMap {
    /// Moves the anchor when the edit is entirely before or after it; `None` when it overlaps.
    pub(crate) fn shift(&self, comment: &Comment) -> Option<Comment> {
        if !well_formed(comment) || comment.end > self.before_chars {
            return None;
        }
        if comment.end <= self.prefix_chars {
            return Some(comment.clone());
        }
        let changed_end = self.before_chars.checked_sub(self.suffix_chars)?;
        if comment.start >= changed_end {
            let shift = |offset: usize| {
                if self.after_chars >= self.before_chars {
                    offset.checked_add(self.after_chars - self.before_chars)
                } else {
                    offset.checked_sub(self.before_chars - self.after_chars)
                }
            };
            let (start, end) = (shift(comment.start)?, shift(comment.end)?);
            return (end <= self.after_chars).then(|| Comment { start, end, ..comment.clone() });
        }
        None
    }
}

/// A verified transaction delta can explain old coordinates extending past the new text. It
/// still does not authorize choosing among duplicate quotes.
pub(crate) fn relocate_with_delta(comment: &Comment, text: &str, delta: Option<&EditMap>) -> Comment {
    if comment.decision.is_some() || anchored(comment, text) {
        return comment.clone();
    }
    if let Some(mapped) = delta.and_then(|map| map.shift(comment))
        && anchored(&mapped, text)
        && unique_quote(comment, text) == AnchorStatus::Moved(mapped.start, mapped.end)
    {
        return mapped;
    }
    relocate(comment, text)
}

/// Whether the comment's quote still sits at its char range in `text`.
pub(crate) fn anchored(comment: &Comment, text: &str) -> bool {
    if !well_formed(comment) || comment.end > text.chars().count() {
        return false;
    }
    let start = text.char_indices().nth(comment.start).map_or(text.len(), |(byte, _)| byte);
    let end = text.char_indices().nth(comment.end).map_or(text.len(), |(byte, _)| byte);
    text.get(start..end) == Some(comment.quote.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment() -> Comment {
        Comment {
            file: "main.tex".into(),
            start: 1,
            end: 4,
            quote: "his".into(),
            text: "Check this".into(),
            resolved: false,
            replies: Vec::new(),
            suggestion: None,
            decision: None,
        }
    }

    #[test]
    fn old_comments_load_without_replies_or_a_suggestion() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("comments.json");
        fs::write(&file, r#"[{"file":"main.tex","start":1,"end":4,"quote":"his","text":"Check this","resolved":false}]"#).unwrap();
        let loaded = load(&file).unwrap();
        assert_eq!(loaded.len(), 1);
        assert!(loaded[0].replies.is_empty());
        assert!(loaded[0].suggestion.is_none());
    }

    #[test]
    fn export_import_roundtrip_merges_without_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let export_path = dir.path().join("review.json");
        let original = comment();
        let private_state = dir.path().join("private");
        fs::create_dir(&private_state).unwrap();
        assert_eq!(export(&export_path, std::slice::from_ref(&original), &[private_state.as_path()]).unwrap(), 1);
        let text = fs::read_to_string(&export_path).unwrap();
        assert!(text.contains("\"version\":1"), "{text}");
        let imported = import(&export_path).unwrap();
        assert_eq!(imported, vec![original.clone()]);
        let mut existing = vec![original.clone()];
        let mut incoming = imported;
        let mut other = comment();
        other.text = "Second".into();
        other.start = 5;
        other.end = 8;
        incoming.push(other.clone());
        assert_eq!(merge(&mut existing, incoming), 1);
        assert_eq!(existing.len(), 2);
        assert_eq!(existing[1], other);

        let bad = dir.path().join("bad.json");
        fs::write(&bad, "{\"version\":99,\"comments\":[]}").unwrap();
        assert!(import(&bad).is_err());
        fs::write(&bad, "not json").unwrap();
        assert!(import(&bad).is_err());
    }

    #[test]
    fn merge_keeps_distinct_suggestions_on_the_same_anchor() {
        let base = comment();
        let mut existing = vec![base.clone()];
        let mut other = base.clone();
        other.suggestion = Some("another".into());
        assert_eq!(merge(&mut existing, vec![base.clone(), other.clone()]), 1);
        assert_eq!(existing.len(), 2);
        assert_eq!(existing[1].suggestion.as_deref(), Some("another"));
        assert_eq!(merge(&mut existing, vec![other]), 0);
    }

    #[test]
    fn unreadable_or_oversized_comments_are_preserved_on_save() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("comments.json");
        assert!(load(&file).unwrap().is_empty());
        fs::write(&file, "{not json").unwrap();
        assert!(matches!(load(&file), Err(LoadError::Invalid(_))));
        assert!(save(&file, &[comment()]).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "{not json");

        let big = format!("\"{}\"", "x".repeat(512 * 1024));
        fs::write(&file, &big).unwrap();
        assert!(matches!(load(&file), Err(LoadError::TooLarge(_))));
        assert!(save(&file, &[]).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), big);

        fs::write(&file, "[]").unwrap();
        let mut huge = comment();
        huge.text = "y".repeat(600 * 1024);
        assert!(save(&file, &[huge]).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "[]");
    }

    #[cfg(unix)]
    #[test]
    fn comments_save_refuses_symlinks_and_directories() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside.json");
        fs::write(&outside, "[]").unwrap();
        let link = dir.path().join("comments.json");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(save(&link, &[comment()]).is_err());
        assert!(load(&link).is_err());
        assert!(import(&link).is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "[]");
        let fifo = dir.path().join("fifo.json");
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(load(&fifo).is_err() && import(&fifo).is_err());
        });
        assert!(rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(), "FIFO read must be refused without blocking");
        let folder = dir.path().join("comments-dir.json");
        fs::create_dir(&folder).unwrap();
        assert!(save(&folder, &[comment()]).is_err());
        assert!(folder.is_dir());
    }

    #[test]
    fn too_many_comments_are_rejected_without_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("comments.json");
        let many: Vec<Comment> = (0..501).map(|_| comment()).collect();
        assert!(save(&file, &many).is_err());
        assert!(!file.exists());
        let mut raw = String::from("[");
        for index in 0..501 {
            if index > 0 {
                raw.push(',');
            }
            raw.push_str(r#"{"file":"main.tex","start":0,"end":1,"quote":"T","text":"c","resolved":false}"#);
        }
        raw.push(']');
        fs::write(&file, raw).unwrap();
        assert!(matches!(load(&file), Err(LoadError::TooMany(501))));
        assert!(save(&file, &[comment()]).is_err());
    }

    #[test]
    fn threaded_replies_roundtrip_and_old_string_replies_still_load() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("comments.json");
        fs::write(&file, r#"[{"file":"main.tex","start":1,"end":4,"quote":"his","text":"Check this","resolved":false,"replies":["old reply"]}]"#)
            .unwrap();
        let mut loaded = load(&file).unwrap();
        assert_eq!(loaded[0].replies, vec![Reply { text: "old reply".into(), parent: None }]);
        loaded[0].replies.push(Reply { text: "nested".into(), parent: Some(0) });
        save(&file, &loaded).unwrap();
        let again = load(&file).unwrap();
        assert_eq!(again, loaded);
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"parent\":0"), "{text}");
        assert_eq!(reply_depth(&again[0].replies, 1), 1);
        assert_eq!(reply_depth(&again[0].replies, 0), 0);
    }

    #[test]
    fn edit_map_moves_anchors_before_after_the_change_and_skips_overlaps() {
        let comment = comment();
        let before = "xx his line";
        let after = "yyyy xx his line";
        let map = EditMap {
            prefix_chars: 0,
            suffix_chars: before.chars().count(),
            before_chars: before.chars().count(),
            after_chars: after.chars().count(),
        };
        let shifted = map.shift(&comment).unwrap();
        assert!(!anchored(&shifted, after));
        let inserted_before = EditMap { prefix_chars: 1, suffix_chars: 9, before_chars: 10, after_chars: 14 };
        let shifted = inserted_before.shift(&comment).unwrap();
        assert_eq!((shifted.start, shifted.end), (5, 8));
        let after_edit = EditMap { prefix_chars: 10, suffix_chars: 0, before_chars: 10, after_chars: 12 };
        assert_eq!(after_edit.shift(&comment).unwrap(), comment);
        let overlap = EditMap { prefix_chars: 1, suffix_chars: 3, before_chars: 10, after_chars: 9 };
        assert!(overlap.shift(&comment).is_none());
    }

    #[test]
    fn review_anchor_rejects_malformed_or_overlapping_ambiguous_quotes() {
        let mut c = comment();
        c.quote = "đề".into();
        c.start = 2;
        c.end = 4;
        assert_eq!(anchor_status(&c, "🦀 đề"), AnchorStatus::Exact(2, 4));
        assert_eq!(anchor_status(&c, "some đề"), AnchorStatus::Moved(5, 7));
        assert_eq!(anchor_status(&c, "đề x đề"), AnchorStatus::Ambiguous);
        assert_eq!(relocate(&c, "đề x đề"), c);
        assert_eq!(anchor_status(&c, "gone"), AnchorStatus::Missing);
        c.start = usize::MAX;
        c.end = 1;
        assert_eq!(anchor_status(&c, "đề"), AnchorStatus::Invalid);
        c.start = 0;
        c.end = usize::MAX;
        assert!(!anchored(&c, "đề"));
        c.start = 0;
        c.end = 2;
        c.quote = String::new();
        assert_eq!(anchor_status(&c, "abc"), AnchorStatus::Invalid);
        c.start = 4;
        c.end = 6;
        c.quote = "aa".into();
        assert_eq!(anchor_status(&c, "aaa zz"), AnchorStatus::Ambiguous);
        c.start = 0;
        c.end = 2;
        assert_eq!(anchor_status(&c, "aaa"), AnchorStatus::Exact(0, 2)); // read-only location
        assert!(!safe_to_apply(&c, "aaa")); // but overlapping anchors cannot edit
        assert!(!safe_to_apply(&c, "aa aa"));
        assert!(safe_to_apply(&c, "aa bb"));
    }

    #[test]
    fn review_pending_decisions_are_local_and_legacy_save_cannot_erase_them() {
        let temp = tempfile::tempdir().unwrap();
        let store = temp.path().join("comments.json");
        let mut original = comment();
        original.suggestion = Some("Replacement".into());
        save(&store, std::slice::from_ref(&original)).unwrap();
        let mut pending = original.clone();
        pending.decision = Some(Decision::Pending);
        save_if_unchanged(&store, std::slice::from_ref(&original), std::slice::from_ref(&pending)).unwrap();
        assert!(save(&store, std::slice::from_ref(&original)).is_err());
        assert!(save_if_unchanged(&store, std::slice::from_ref(&original), &[]).is_err());
        assert_eq!(load(&store).unwrap(), vec![pending.clone()]);
        let portable_file = temp.path().join("export.json");
        let private_state = temp.path().join("private");
        fs::create_dir(&private_state).unwrap();
        export(&portable_file, std::slice::from_ref(&pending), &[private_state.as_path()]).unwrap();
        assert_eq!(import(&portable_file).unwrap(), vec![original.clone()]);
        // An incoming bare-list local snapshot is also not authority to apply a pending change.
        fs::write(&portable_file, serde_json::to_vec(&[pending]).unwrap()).unwrap();
        assert_eq!(import(&portable_file).unwrap(), vec![original]);
    }

    #[test]
    fn review_malformed_blank_pending_marker_is_not_silently_filtered_or_overwritten() {
        let temp = tempfile::tempdir().unwrap();
        let store = temp.path().join("comments.json");
        let mut pending = comment();
        pending.decision = Some(Decision::Pending);
        pending.suggestion = Some("Replacement".into());
        pending.text = " ".into();
        let bytes = serde_json::to_vec(&[pending.clone()]).unwrap();
        fs::write(&store, &bytes).unwrap();
        assert!(load(&store).is_err());
        assert!(save(&store, &[comment()]).is_err());
        assert!(save_if_unchanged(&store, &[], &[comment()]).is_err());
        assert_eq!(fs::read(&store).unwrap(), bytes);
        assert!(save(&temp.path().join("new.json"), &[pending]).is_err());
    }

    #[test]
    fn comments_roundtrip_and_anchors_follow_the_quote() {
        let dir = tempfile::tempdir().unwrap();
        let file = path(dir.path(), Path::new("/projects/paper"));
        save(&file, &[comment()]).unwrap();
        assert_eq!(load(&file).unwrap(), vec![comment()]);
        assert!(anchored(&comment(), "This line"));
        assert!(!anchored(&comment(), "That line"));
        assert!(!anchored(&comment(), ""));
        let moved = relocate(&comment(), "xx This line");
        assert_eq!((moved.start, moved.end), (4, 7));
        assert!(anchored(&moved, "xx This line"));
        assert_eq!(relocate(&comment(), "no quote"), comment());
    }
}
