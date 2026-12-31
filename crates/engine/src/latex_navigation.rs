//! Read-only literal reference discovery for the external LaTeX workflow.
//! No macro evaluation, compiler requirement or mutation of source data.
use crate::{
    Document, EngineError, Result, Session, completion,
    preflight::{self, LiteralNavKind},
    review_exchange, search,
};
use pho_typeset_project::{FileKind, MAX_FILE_BYTES};
use serde_json::{Value, json};
use std::path::Path;

const MAX_LOCATIONS: usize = 500;

/// Exact literal entry key starts in a checked bibliography sample.
fn citation_declaration_offsets(path: &Path, text: &str, key: &str) -> Option<Vec<(usize, bool)>> {
    let parsed = pho_typeset_bib::BibFile::parse_text(path.to_path_buf(), text);
    if !parsed.errors.is_empty() {
        return None;
    }
    let mut entries = Vec::new();
    for entry in parsed.entries.iter().filter(|entry| entry.key == key) {
        let start = entry.key_end.checked_sub(key.len())?;
        if text.get(start..entry.key_end) != Some(key) {
            return None;
        }
        entries.push((start, true));
    }
    entries.sort_unstable();
    entries.dedup();
    Some(entries)
}

impl Session {
    /// F12 resolves precisely one checked literal bibliography definition.
    /// The same inventory and parser as Find References are authoritative;
    /// stale/duplicate/malformed/incomplete sources yield no location.
    pub(crate) fn checked_latex_citation_definition(&self, key: &str) -> Option<Value> {
        let mut location = None;
        self.checked_latex_navigation_sources(true, |path, kind, text| {
            if kind != FileKind::Bib {
                return Some(());
            }
            for (offset, _) in citation_declaration_offsets(path, text, key)? {
                if location.is_some() {
                    return None;
                }
                let before = text.get(..offset)?;
                let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
                let column = before.rsplit('\n').next()?.chars().count() + 1;
                location = Some(json!({ "path":path,"line":line,"column":column,"key":key,"kind":"citation" }));
            }
            Some(())
        })?;
        location
    }

    /// None means this is not a supported literal key; retain the provider
    /// route for build-defined macros and other document types.
    pub(crate) fn literal_reference_report(&self, cursor: usize, include_declaration: bool) -> Option<Value> {
        let active = self.active_document()?;
        if FileKind::from_path(&active.path) != FileKind::Tex || active.text.len() as u64 > MAX_FILE_BYTES {
            return None;
        }
        let caret = completion::byte_offset(&active.text, cursor)?;
        let (kind, key) = preflight::latex_literal_navigation_key(&active.text, caret)?;
        let namespace = match kind {
            LiteralNavKind::Citation => "citation",
            LiteralNavKind::Label => "label",
        };
        let include_bib = kind == LiteralNavKind::Citation && include_declaration;
        let mut locations = Vec::new();
        let mut declarations = 0usize;
        let mut truncated = false;
        let checked = self
            .checked_latex_navigation_sources(include_bib, |path, file_kind, text| {
                let occurrences = if file_kind == FileKind::Bib {
                    citation_declaration_offsets(path, text, &key)?
                } else {
                    preflight::latex_literal_navigation_occurrences(text, kind, &key)
                };
                let mut line = 1u32;
                let mut column = 1u32;
                let mut before = 0usize;
                let mut digest = None;
                for (offset, declaration) in occurrences {
                    declarations += usize::from(declaration);
                    if declaration && !include_declaration {
                        continue;
                    }
                    if locations.len() >= MAX_LOCATIONS {
                        truncated = true;
                        continue;
                    }
                    // Sorted offsets: count each intervening source character
                    // once, including long UTF-8 lines.
                    for ch in text.get(before..offset)?.chars() {
                        if ch == '\n' {
                            line += 1;
                            column = 1;
                        } else {
                            column += 1;
                        }
                    }
                    before = offset;
                    let digest = digest.get_or_insert_with(|| review_exchange::source_digest(text.as_bytes()));
                    locations.push(json!({
                        "path": path, "line": line, "column": column,
                        "kind": if declaration { "declaration" } else { "reference" },
                        "source_digest": digest,
                    }));
                }
                Some(())
            })
            .is_some();
        if !checked {
            locations.clear();
            truncated = false;
        }
        // "complete" means all checked literal rows could be returned, not
        // that arbitrary macro expansion or compiled resolution was known.
        Some(json!({
            "revision": self.revision(), "scope": "literal", "namespace": namespace, "key": key,
            "complete": checked && !truncated, "truncated": truncated,
            "declarations": if checked && (kind == LiteralNavKind::Label || include_bib) { json!(declarations) } else { Value::Null },
            "locations": locations,
        }))
    }

    /// A dialog row is only a source version fingerprint, not path authority.
    /// Revalidate the exact checked path, live/disk bytes and revision before
    /// activating a tab; unopened tabs use the already-read bytes.
    pub fn open_checked_literal_reference(&mut self, path: &Path, revision: u64, digest: &str) -> Result<usize> {
        let stale = || EngineError::SemanticReferenceStale;
        if revision != self.revision() || self.pending_recovery_count() > 0 {
            return Err(stale());
        }
        let project = self.project.as_ref().ok_or_else(stale)?;
        let pin = self.review_root_pin.as_ref().ok_or_else(stale)?;
        let root = search::pinned_root(project, pin).map_err(|_| stale())?;
        let file = project.files().iter().find(|file| file.path == path && matches!(file.kind, FileKind::Tex | FileKind::Bib)).ok_or_else(stale)?;
        let relative = path.strip_prefix(project.root()).map_err(|_| stale())?;
        if project.root().join(&file.relative) != path {
            return Err(stale());
        }
        let disk = search::read_source(&root, relative, &mut (MAX_FILE_BYTES as usize)).map_err(|_| stale())?.ok_or_else(stale)?;
        let mut open = self.documents.iter().enumerate().filter(|(_, doc)| doc.path == path);
        let index = open.next();
        if open.next().is_some() {
            return Err(stale());
        }
        let text = if let Some((_, document)) = index {
            if document.original != disk || (!document.dirty && document.text != document.original) || document.text.len() as u64 > MAX_FILE_BYTES {
                return Err(stale());
            }
            document.text.as_str()
        } else {
            disk.as_str()
        };
        if review_exchange::source_digest(text.as_bytes()) != digest {
            return Err(stale());
        }
        root.verify_file_identity(pin).map_err(|_| stale())?;
        let index = if let Some((index, _)) = index {
            index
        } else {
            self.documents.push(Document {
                path: path.to_path_buf(),
                relative: file.relative.clone(),
                original: disk.clone(),
                text: disk,
                dirty: false,
            });
            self.documents.len() - 1
        };
        self.set_active_with_epoch(Some(index));
        Ok(index)
    }
}
