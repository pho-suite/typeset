use std::ops::Range;

use pho_typeset_project::FileKind;

const TEX: &[&str] = &[
    "begin",
    "caption",
    "chapter",
    "cite",
    "documentclass",
    "emph",
    "end",
    "frac",
    "include",
    "includegraphics",
    "input",
    "item",
    "label",
    "left",
    "newcommand",
    "pageref",
    "ref",
    "renewcommand",
    "right",
    "section",
    "sqrt",
    "subsection",
    "subsubsection",
    "textbf",
    "textit",
    "texttt",
    "usepackage",
];
const ENVIRONMENTS: &[&str] = &[
    "align",
    "align*",
    "center",
    "description",
    "document",
    "enumerate",
    "equation",
    "equation*",
    "figure",
    "itemize",
    "matrix",
    "table",
    "tabular",
    "verbatim",
];
const TYPST: &[&str] = &[
    "align",
    "bibliography",
    "block",
    "box",
    "cite",
    "emph",
    "figure",
    "grid",
    "heading",
    "image",
    "include",
    "let",
    "link",
    "list",
    "math",
    "outline",
    "pagebreak",
    "ref",
    "set",
    "show",
    "strong",
    "table",
    "text",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReferenceKind {
    Citation,
    Label,
    TypstAt,
    Input,
    Image,
    Bibliography,
    TypstInclude,
}

pub(crate) struct Reference<'a> {
    /// Byte range of the exact prefix in the current UTF-8 buffer.
    pub byte_range: Range<usize>,
    pub prefix: &'a str,
    pub kind: ReferenceKind,
}

#[derive(Default)]
pub(crate) struct ReferenceCache {
    cached: std::cell::RefCell<Option<CachedReference>>,
}

struct CachedReference {
    text: String,
    cursor: usize,
    kind: FileKind,
    result: Option<(Range<usize>, ReferenceKind)>,
}

impl ReferenceCache {
    pub(crate) fn reference<'a>(&self, text: &'a str, cursor: usize, kind: FileKind) -> Option<Reference<'a>> {
        if kind != FileKind::Tex || text.len() as u64 > pho_typeset_project::MAX_FILE_BYTES {
            return reference(text, cursor, kind);
        }
        let mut cache = self.cached.borrow_mut();
        if !cache.as_ref().is_some_and(|entry| entry.cursor == cursor && entry.kind == kind && entry.text == text) {
            let result = reference(text, cursor, kind).map(|reference| (reference.byte_range, reference.kind));
            *cache = Some(CachedReference { text: text.into(), cursor, kind, result });
        }
        let (byte_range, kind) = cache.as_ref()?.result.clone()?;
        Some(Reference { prefix: text.get(byte_range.clone())?, byte_range, kind })
    }
}

/// The byte offset of char offset `cursor` (the text's length right after the last char), or
/// `None` past the end. The editor asks every frame, so char starts are counted a block at a
/// time: walking `char_indices()` to the cursor of a 5,000-line file cost a tenth of a frame.
pub(crate) fn byte_offset(text: &str, cursor: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let is_start = |byte: u8| (byte as i8) >= -0x40;
    let (mut seen, mut at) = (0, 0);
    for block in bytes.chunks(64) {
        let starts = block.iter().filter(|byte| is_start(**byte)).count();
        if seen + starts > cursor {
            break;
        }
        seen += starts;
        at += block.len();
    }
    for (index, byte) in bytes[at..].iter().enumerate() {
        if is_start(*byte) {
            if seen == cursor {
                return Some(at + index);
            }
            seen += 1;
        }
    }
    (seen == cursor).then_some(bytes.len())
}

/// A citation key, reference key or Typst `@key` immediately before the character cursor.
/// The returned prefix range uses UTF-8 bytes, like `Completion::byte_range`.
pub(crate) fn reference(text: &str, cursor: usize, kind: FileKind) -> Option<Reference<'_>> {
    let offset = byte_offset(text, cursor)?;
    let before = text.get(..offset)?;
    let line = before.rsplit('\n').next()?;
    let after = text.get(offset..).and_then(|rest| rest.chars().next());
    match kind {
        FileKind::Tex => {
            if let Some((kind, byte_range)) = crate::preflight::latex_literal_completion_prefix(text, offset) {
                let prefix = text.get(byte_range.clone())?;
                let kind = match kind {
                    crate::preflight::LiteralNavKind::Citation => ReferenceKind::Citation,
                    crate::preflight::LiteralNavKind::Label => ReferenceKind::Label,
                };
                return Some(Reference { byte_range, prefix, kind });
            }
            let brace = line.rfind('{')?;
            let between = &line[brace + 1..];
            if between.contains('}') {
                return None;
            }
            let head = line[..brace].trim_end();
            let slash = head.rfind('\\')?;
            let name = &head[slash + 1..];
            let file_kind = match name {
                "input" | "include" | "subfile" => Some(ReferenceKind::Input),
                "includegraphics" => Some(ReferenceKind::Image),
                "bibliography" | "addbibresource" => Some(ReferenceKind::Bibliography),
                _ => None,
            };
            let file_kind = file_kind?;
            let segment = &line[brace + 1..];
            // A single file argument may contain spaces or commas.
            let multiple = name == "bibliography";
            if after.is_some_and(|ch| ch != '}' && !(multiple && ch == ',')) {
                return None;
            }
            let prefix = if multiple { segment.rsplit(',').next()?.trim_start() } else { segment.trim_start() };
            Some(Reference { byte_range: offset - prefix.len()..offset, prefix, kind: file_kind })
        }
        FileKind::Typst => {
            if let Some(quote) = line.rfind('"') {
                let before = &line[..quote];
                if let Some(hash) = before.rfind('#')
                    && matches!(before[hash + 1..].trim(), "include" | "import")
                {
                    let prefix = &line[quote + 1..];
                    if !prefix.chars().all(|ch| !ch.is_whitespace() && ch != '"') || after.is_some_and(|ch| !matches!(ch, '"' | '\n' | '\r')) {
                        return None;
                    }
                    return Some(Reference { byte_range: offset - prefix.len()..offset, prefix, kind: ReferenceKind::TypstInclude });
                }
            }
            let at = line.rfind('@')?;
            if line[..at].chars().next_back().is_some_and(|ch| ch.is_alphanumeric() || ch == '_') {
                return None;
            }
            let prefix = &line[at + 1..];
            let key_char = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.');
            if !prefix.chars().all(key_char) || after.is_some_and(|ch| key_char(ch) || ambiguous_unicode_continuation(ch)) {
                return None;
            }
            Some(Reference { byte_range: offset - prefix.len()..offset, prefix, kind: ReferenceKind::TypstAt })
        }
        _ => None,
    }
}

/// Labels defined in one source buffer.
pub(crate) fn labels(text: &str, kind: FileKind) -> Vec<String> {
    let mut labels = Vec::new();
    match kind {
        FileKind::Typst => {
            let mut rest = text;
            while let Some(open) = rest.find('<') {
                let after = &rest[open + 1..];
                let Some(close) = after.find('>') else { break };
                let label = &after[..close];
                if !label.is_empty() && label.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.')) {
                    labels.push(label.to_string());
                }
                rest = &after[close + 1..];
            }
        }
        _ => {
            let mut rest = text;
            while let Some(open) = rest.find("\\label{") {
                let after = &rest[open + 7..];
                let Some(close) = after.find('}') else { break };
                let label = after[..close].trim();
                if !label.is_empty() {
                    labels.push(label.to_string());
                }
                rest = &after[close + 1..];
            }
        }
    }
    labels.sort();
    labels.dedup();
    labels
}

/// User-defined commands and values: LaTeX `\\newcommand`/`\\def`, Typst `#let`.
///
/// This is a line scan, not a parser; it covers the declaration forms people
/// write in preambles and leaves macros built by packages to the package.
pub(crate) fn definitions(text: &str, kind: FileKind) -> Vec<String> {
    let mut names = Vec::new();
    match kind {
        FileKind::Tex => {
            for line in text.lines() {
                for marker in ["\\newcommand", "\\renewcommand", "\\providecommand"] {
                    let Some(index) = line.find(marker) else { continue };
                    let rest = line[index + marker.len()..].trim_start();
                    let rest = rest.strip_prefix('{').unwrap_or(rest).trim_start();
                    let Some(rest) = rest.strip_prefix('\\') else { continue };
                    push_name(rest, &mut names);
                }
                if let Some(index) = line.find("\\def\\") {
                    push_name(&line[index + 5..], &mut names);
                }
            }
        }
        FileKind::Typst => {
            for line in text.lines() {
                let Some(index) = line.find("#let ") else { continue };
                push_name(&line[index + 5..], &mut names);
            }
        }
        _ => {}
    }
    names.sort();
    names.dedup();
    names
}

fn push_name(rest: &str, names: &mut Vec<String>) {
    let name: String = rest.chars().take_while(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '@' | '*')).collect();
    if !name.is_empty() {
        names.push(name);
    }
}

pub(crate) fn tex_names() -> &'static [&'static str] {
    TEX
}

pub(crate) fn typst_names() -> &'static [&'static str] {
    TYPST
}

pub(crate) struct Completion<'a> {
    /// Byte range of the exact prefix in the current UTF-8 buffer.
    pub byte_range: Range<usize>,
    pub prefix: &'a str,
    choices: &'static [&'static str],
}

impl Completion<'_> {
    pub fn suggestions(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.choices.iter().copied().filter(|name| name.starts_with(self.prefix) && *name != self.prefix).take(6)
    }
}

// ponytail: standard inline spellings and line comments only; use syntax indexes when adding user definitions or full raw/code context.
pub(crate) fn at(text: &str, cursor: usize, kind: FileKind) -> Option<Completion<'_>> {
    let offset = byte_offset(text, cursor)?;
    let before = text.get(..offset)?;
    let line = before.rsplit('\n').next()?;
    let word = |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '*');
    let prefix = line.rsplit(|ch| !word(ch)).next()?;
    let context = &line[..line.len() - prefix.len()];
    let choices = match kind {
        FileKind::Tex => {
            if line.as_bytes().iter().enumerate().any(|(index, &byte)| byte == b'%' && !escaped(&line[..index])) {
                return None;
            }
            if let Some(head) = context.strip_suffix('{') {
                let head = head.trim_end_matches([' ', '\t']);
                let slash = head.rfind('\\')?;
                if escaped(&head[..slash]) || !matches!(&head[slash + 1..], "begin" | "end") {
                    return None;
                }
                ENVIRONMENTS
            } else {
                let head = context.strip_suffix('\\')?;
                if escaped(head) {
                    return None;
                }
                TEX
            }
        }
        FileKind::Typst if !line.contains("//") => {
            if escaped(context.strip_suffix('#')?) {
                return None;
            }
            TYPST
        }
        _ => return None,
    };
    // Replace a partial word only at its end; never append into the middle of another command.
    if text[offset..].chars().next().is_some_and(|ch| word(ch) || ambiguous_unicode_continuation(ch)) {
        return None;
    }
    Some(Completion { byte_range: offset - prefix.len()..offset, prefix, choices })
}

// The lightweight command/key grammars are intentionally unchanged. A
// non-ASCII non-whitespace suffix (including a combining mark) may still
// belong to the existing token, so do not edit its partial prefix.
fn ambiguous_unicode_continuation(ch: char) -> bool {
    !ch.is_ascii() && !ch.is_whitespace()
}

fn escaped(head: &str) -> bool {
    !(head.len() - head.trim_end_matches('\\').len()).is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn byte_offset_matches_walking_the_chars() {
        let text = "ạ\\section{Tựa}\n".repeat(20) + "end";
        let count = text.chars().count();
        for cursor in 0..=count + 2 {
            let expected = if cursor == 0 { Some(0) } else { text.char_indices().nth(cursor - 1).map(|(index, ch)| index + ch.len_utf8()) };
            assert_eq!(super::byte_offset(&text, cursor), expected, "cursor {cursor}");
        }
    }

    use super::*;

    #[test]
    fn reference_prefix_after_a_multibyte_separator_does_not_panic() {
        let text = "\\cite{smith\u{a0}jo";
        let found = reference(text, text.chars().count(), FileKind::Tex).unwrap();
        assert_eq!(found.prefix, "jo");
        assert_eq!(found.byte_range, 13..15);
        assert_eq!(text.get(found.byte_range), Some(found.prefix));
    }

    #[test]
    fn finds_user_definitions_without_matching_prose() {
        let tex = "\\newcommand{\\vect}[1]{\\mathbf{#1}}\n\\def\\R{\\mathbb{R}}\n\\newcommand\\pair[2]{(#1,#2)}\n";
        assert_eq!(definitions(tex, FileKind::Tex), ["R", "pair", "vect"]);
        let typst = "#let note(body) = body\n#let accent = blue\nplain #let text\n";
        assert_eq!(definitions(typst, FileKind::Typst), ["accent", "note", "text"]);
    }
}
