//! Source scanning for the submission preflight: citations, references and figures.
//!
//! This is deliberately a conservative scanner for common LaTeX commands, not a TeX parser.
//! It ignores commented/verbatim/math regions through the shared lexer and cannot see keys built
//! by macros; the dialog reports only what it found and never claims the document is compliant.

/// One unresolved name found in a source line (1-based line number).
#[derive(Debug, PartialEq, Eq)]
pub enum Finding {
    Citation { line: u32, key: String },
    Reference { line: u32, key: String },
    Image { line: u32, path: String },
}

const MAX_LITERAL_ARGUMENT_BYTES: usize = 16 * 1024;
const MAX_LITERAL_GROUP_DEPTH: usize = 32;

#[derive(Clone, Copy)]
enum ReferenceForm {
    Single,
    List,
    Range,
}

fn reference_form(name: &str) -> Option<ReferenceForm> {
    match name {
        "ref" | "eqref" | "autoref" | "autopageref" | "pageref" | "nameref" | "Nameref" | "vref" | "Vref" => Some(ReferenceForm::Single),
        "cref" | "Cref" | "labelcref" | "cpageref" | "Cpageref" | "labelcpageref" => Some(ReferenceForm::List),
        "crefrange" | "Crefrange" | "cpagerefrange" | "Cpagerefrange" => Some(ReferenceForm::Range),
        _ => None,
    }
}

/// Common literal-key commands from LaTeX, natbib and biblatex. Configuration
/// commands (e.g. citestyle), custom commands, and multicite grammars are not inferred.
pub(crate) fn citation_command(name: &str) -> bool {
    matches!(
        name,
        "cite"
            | "Cite"
            | "nocite"
            | "citet"
            | "Citet"
            | "citep"
            | "Citep"
            | "citealt"
            | "Citealt"
            | "citealp"
            | "Citealp"
            | "citeauthor"
            | "Citeauthor"
            | "citeyear"
            | "citeyearpar"
            | "citenum"
            | "citetalias"
            | "citepalias"
            | "citetitle"
            | "citedate"
            | "citeurl"
            | "parencite"
            | "Parencite"
            | "textcite"
            | "Textcite"
            | "autocite"
            | "Autocite"
            | "footcite"
            | "Footcite"
            | "footcitetext"
            | "Footcitetext"
            | "smartcite"
            | "Smartcite"
            | "supercite"
            | "fullcite"
            | "footfullcite"
            | "notecite"
            | "Notecite"
            | "pnotecite"
            | "Pnotecite"
            | "fnotecite"
    )
}

/// Only these ordinary prose wrappers grant a direct nested command a scan.
/// Unknown or definition bodies are not recursively interpreted.
fn prose_wrapper(name: &str) -> bool {
    matches!(
        name,
        "caption"
            | "footnote"
            | "footnotetext"
            | "section"
            | "subsection"
            | "subsubsection"
            | "paragraph"
            | "subparagraph"
            | "emph"
            | "textbf"
            | "textit"
            | "textrm"
            | "textsf"
            | "texttt"
            | "textnormal"
            | "underline"
            | "title"
            | "author"
            | "thanks"
            | "citetext"
    )
}

/// Scan a balanced group without interpreting its contents. An optional
/// bracket group may contain braced text (and delimiters escaped with \).
/// Both work and nesting are bounded at each command.
pub(crate) fn literal_group(bytes: &[u8], start: usize, limit: usize, opening: u8) -> Option<std::ops::Range<usize>> {
    if start >= limit || bytes.get(start) != Some(&opening) {
        return None;
    }
    let mut braces = usize::from(opening == b'{');
    let mut brackets = usize::from(opening == b'[');
    let mut cursor = start + 1;
    while cursor < limit {
        match bytes[cursor] {
            b'\\' => {
                cursor = (cursor + 2).min(limit);
                continue;
            }
            b'{' => braces += 1,
            b'}' if braces > 0 => {
                braces -= 1;
                if braces == 0 && brackets == 0 {
                    return Some(start + 1..cursor);
                }
            }
            b'}' => return None,
            b'[' if braces == 0 => brackets += 1,
            b']' if braces == 0 => {
                brackets -= 1;
                if brackets == 0 {
                    return Some(start + 1..cursor);
                }
            }
            _ => {}
        }
        if braces + brackets > MAX_LITERAL_GROUP_DEPTH {
            return None;
        }
        cursor += 1;
    }
    None
}

/// The supported grammar is an optional star, up to two optional groups,
/// then one or two literal braced arguments. Comments are already masked
/// without changing offsets. Do not walk unbounded whitespace or malformed
/// arguments into the rest of the document.
fn literal_arguments(visible: &str, command_end: usize, required: usize) -> Option<Vec<std::ops::Range<usize>>> {
    let bytes = visible.as_bytes();
    let limit = bytes.len().min(command_end.saturating_add(MAX_LITERAL_ARGUMENT_BYTES));
    let mut cursor = command_end;
    if cursor < limit && bytes[cursor] == b'*' {
        cursor += 1;
    }
    let skip_space = |cursor: &mut usize| {
        while *cursor < limit && bytes[*cursor].is_ascii_whitespace() {
            *cursor += 1;
        }
    };
    for _ in 0..2 {
        skip_space(&mut cursor);
        if cursor >= limit || bytes[cursor] != b'[' {
            break;
        }
        cursor = literal_group(bytes, cursor, limit, b'[')?.end + 1;
    }
    let mut arguments = Vec::with_capacity(required);
    for _ in 0..required {
        skip_space(&mut cursor);
        let range = literal_group(bytes, cursor, limit, b'{')?;
        cursor = range.end + 1;
        arguments.push(range);
    }
    Some(arguments)
}

/// Optional text belonging to an unsupported command is not a body that
/// the scanner can interpret. For standard macro/environment definitions,
/// the first braced name may precede their optional count/default fields.
/// Return only a checked, bounded end; no definition is expanded.
fn unsupported_option_end(visible: &str, name: &str, command_end: usize) -> Option<usize> {
    let bytes = visible.as_bytes();
    let limit = bytes.len().min(command_end.saturating_add(MAX_LITERAL_ARGUMENT_BYTES));
    let mut cursor = command_end;
    if cursor < limit && bytes[cursor] == b'*' {
        cursor += 1;
    }
    let skip_space = |cursor: &mut usize| {
        while *cursor < limit && bytes[*cursor].is_ascii_whitespace() {
            *cursor += 1;
        }
    };
    skip_space(&mut cursor);
    if matches!(name, "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" | "newenvironment" | "renewenvironment")
        && bytes.get(cursor) == Some(&b'{')
    {
        cursor = literal_group(bytes, cursor, limit, b'{')?.end + 1;
    }
    let mut end = None;
    for _ in 0..2 {
        skip_space(&mut cursor);
        if cursor >= limit || bytes[cursor] != b'[' {
            break;
        }
        cursor = literal_group(bytes, cursor, limit, b'[')?.end + 1;
        end = Some(cursor);
    }
    end
}

fn literal_key(key: &str) -> bool {
    !key.is_empty()
        && !key
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '\\' | '{' | '}' | '[' | ']' | '%' | '$' | '#' | '&' | '^' | '~'))
}

/// Findings in `text`; membership against the bibliography/labels/files is the caller's.
pub fn findings(text: &str) -> Vec<Finding> {
    findings_with_citation_coverage(text).0
}

/// Source observations only; custom macros and conditional execution remain unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CitationCoverage {
    pub(crate) wildcard: bool,
    pub(crate) unsupported: bool,
}

impl CitationCoverage {
    pub(crate) fn merge(&mut self, other: Self) {
        self.wildcard |= other.wildcard;
        self.unsupported |= other.unsupported;
    }
}

pub(crate) fn findings_with_citation_coverage(text: &str) -> (Vec<Finding>, CitationCoverage) {
    let (found, coverage) = scan_findings(text);
    (found.into_iter().map(|(_, finding)| finding).collect(), coverage)
}

fn scan_findings(text: &str) -> (Vec<(usize, Finding)>, CitationCoverage) {
    use crate::tex_lexer::TokenKind;
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::visible_text(text, &lexed);
    let line_starts: Vec<usize> =
        std::iter::once(0).chain(text.bytes().enumerate().filter_map(|(i, byte)| (byte == b'\n').then_some(i + 1))).collect();
    let line_of = |offset| line_starts.partition_point(|&start| start <= offset) as u32;
    let opaque: Vec<_> = lexed
        .tokens
        .iter()
        .filter(|token| matches!(token.kind, TokenKind::Verbatim | TokenKind::Math(_)))
        .map(|token| (token.start, token.end))
        .collect();
    let has_opaque = |range: &std::ops::Range<usize>| {
        opaque.get(opaque.partition_point(|&(_, end)| end <= range.start)).is_some_and(|&(start, _)| start < range.end)
    };
    let hidden = lexed.hidden_spans();
    let overlaps_hidden = |range: &std::ops::Range<usize>| {
        hidden.get(hidden.partition_point(|&(_, end)| end <= range.start)).is_some_and(|&(start, _)| start < range.end)
    };
    let mut coverage = CitationCoverage::default();
    let mut found = Vec::new();
    let mut prose_scopes: Vec<(std::ops::Range<usize>, i32)> = Vec::new();
    let mut unsupported_until = 0;
    for token in lexed.tokens.iter().filter(|token| token.kind == TokenKind::Command) {
        if token.start < unsupported_until {
            continue;
        }
        while prose_scopes.last().is_some_and(|(range, _)| token.start >= range.end) {
            prose_scopes.pop();
        }
        if token.depth != 0 && !prose_scopes.last().is_some_and(|(range, depth)| *depth == token.depth && range.contains(&token.start)) {
            continue;
        }
        let name = &text[token.start + 1..token.end];
        if prose_wrapper(name) {
            if let Some(mut arguments) = literal_arguments(&visible, token.end, 1) {
                prose_scopes.push((arguments.remove(0), token.depth + 1));
            }
            continue;
        }
        if name == "includegraphics" {
            let Some(mut arguments) = literal_arguments(&visible, token.end, 1) else { continue };
            let argument = arguments.remove(0);
            unsupported_until = argument.end + 1;
            let raw = &visible[argument.clone()];
            let path = raw.trim();
            let start = argument.start + raw.len() - raw.trim_start().len();
            let path_range = start..start + path.len();
            // Do not infer dynamically formed or masked filenames. Optional
            // graphics settings are not evaluated; this is a literal path advisory.
            if literal_tex_file_path(path) && !overlaps_hidden(&path_range) {
                found.push((start, Finding::Image { line: line_of(start), path: path.to_owned() }));
            }
            continue;
        }
        let citation = citation_command(name);
        let reference = reference_form(name);
        if !citation && reference.is_none() {
            if let Some(end) = unsupported_option_end(&visible, name, token.end) {
                unsupported_until = end;
            }
            continue;
        }
        let required = if matches!(reference, Some(ReferenceForm::Range)) { 2 } else { 1 };
        let Some(arguments) = literal_arguments(&visible, token.end, required) else {
            coverage.unsupported |= citation;
            continue;
        };
        // A masked math/verbatim expression is not evidence for a literal
        // key, even if its remaining visible bytes happen to form one.
        if arguments.iter().any(has_opaque) {
            coverage.unsupported |= citation;
            continue;
        }
        let mut entries = Vec::new();
        let split = citation || matches!(reference, Some(ReferenceForm::List));
        for argument in arguments {
            let raw = &visible[argument.clone()];
            if split {
                if raw.split(',').any(|part| part.trim().is_empty()) {
                    entries.clear();
                    break;
                }
                entries.extend(keys(raw).into_iter().map(|(offset, key)| (argument.start + offset, key)));
            } else {
                let key = raw.trim();
                entries.push((argument.start + raw.len() - raw.trim_start().len(), key));
            }
        }
        // Do not guess any part of a dynamic or malformed argument. A list
        // containing an empty entry is also incomplete evidence, except normal
        // surrounding whitespace handled by `keys`.
        if entries.is_empty() || entries.iter().any(|(_, key)| !literal_key(key)) {
            coverage.unsupported |= citation;
            continue;
        }
        for (offset, key) in entries {
            if name == "nocite" && key == "*" {
                coverage.wildcard = true;
                continue;
            }
            let line = line_of(offset);
            let finding = if citation { Finding::Citation { line, key: key.to_owned() } } else { Finding::Reference { line, key: key.to_owned() } };
            found.push((offset, finding));
        }
    }

    found.sort_by_key(|(position, _)| *position);
    (found, coverage)
}

/// Namespaces for exact supported literal LaTeX navigation keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LiteralNavKind {
    Citation,
    Label,
}

/// A key under a source-byte caret, including a literal label declaration.
/// Reuse the evidence scanner rather than broad command-name guesses.
pub(crate) fn latex_literal_navigation_key(text: &str, caret: usize) -> Option<(LiteralNavKind, String)> {
    let contains = |offset: usize, key: &str| (offset..=offset + key.len()).contains(&caret) && text.get(offset..offset + key.len()) == Some(key);
    for (offset, finding) in scan_findings(text).0 {
        let (kind, key) = match finding {
            Finding::Citation { key, .. } => (LiteralNavKind::Citation, key),
            Finding::Reference { key, .. } => (LiteralNavKind::Label, key),
            _ => continue,
        };
        if contains(offset, &key) {
            return Some((kind, key));
        }
    }
    let mut declarations = Vec::new();
    latex_label_offsets(text, 0, true, &mut declarations);
    declarations.into_iter().find(|(offset, key)| contains(*offset, key)).map(|(_, key)| (LiteralNavKind::Label, key))
}

/// Sorted positions of exact, supported literal uses and declarations.
/// The bool marks a label declaration; citation declarations come from BibTeX.
pub(crate) fn latex_literal_navigation_occurrences(text: &str, kind: LiteralNavKind, key: &str) -> Vec<(usize, bool)> {
    let mut found = Vec::new();
    for (offset, finding) in scan_findings(text).0 {
        let matches = match (kind, finding) {
            (LiteralNavKind::Citation, Finding::Citation { key: found, .. }) | (LiteralNavKind::Label, Finding::Reference { key: found, .. }) => {
                found == key
            }
            _ => false,
        };
        if matches && text.get(offset..offset + key.len()) == Some(key) {
            found.push((offset, false));
        }
    }
    if kind == LiteralNavKind::Label {
        let mut declarations = Vec::new();
        latex_label_offsets(text, 0, true, &mut declarations);
        found.extend(
            declarations
                .into_iter()
                .filter_map(|(offset, found)| (found == key && text.get(offset..offset + key.len()) == Some(key)).then_some((offset, true))),
        );
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// Comment/verbatim caret cannot establish a literal invocation or fall
/// through to a stale provider. Math remains available to the provider.
pub(crate) fn latex_hidden_invocation(text: &str, caret: usize) -> bool {
    crate::tex_lexer::lex(text).tokens.iter().any(|token| {
        matches!(token.kind, crate::tex_lexer::TokenKind::Comment | crate::tex_lexer::TokenKind::Verbatim)
            && token.start <= caret
            && caret < token.end
    })
}

/// Select the bounded literal argument at a caret. A sole unfinished final
/// argument at EOF is allowed for completion; earlier groups must balance.
fn completion_argument(visible: &str, command_end: usize, required: usize, caret: usize) -> Option<std::ops::Range<usize>> {
    let bytes = visible.as_bytes();
    let limit = bytes.len().min(command_end.saturating_add(MAX_LITERAL_ARGUMENT_BYTES));
    let mut cursor = command_end;
    if bytes.get(cursor) == Some(&b'*') {
        cursor += 1;
    }
    let skip_space = |cursor: &mut usize| {
        while *cursor < limit && bytes[*cursor].is_ascii_whitespace() {
            *cursor += 1;
        }
    };
    for _ in 0..2 {
        skip_space(&mut cursor);
        if bytes.get(cursor) != Some(&b'[') {
            break;
        }
        cursor = literal_group(bytes, cursor, limit, b'[')?.end + 1;
    }
    for _ in 0..required {
        skip_space(&mut cursor);
        if cursor >= limit || bytes.get(cursor) != Some(&b'{') {
            return None;
        }
        if let Some(range) = literal_group(bytes, cursor, limit, b'{') {
            if (range.start..=range.end).contains(&caret) {
                return Some(range);
            }
            cursor = range.end + 1;
        } else if caret == bytes.len() && caret == limit && caret > cursor {
            return Some(cursor + 1..caret);
        } else {
            return None;
        }
    }
    None
}

/// A raw bounded supported invocation is only a reason to refuse a
/// provider guess when the checked lexer did not establish literal evidence.
/// It never supplies a key, location, or mutation authority.
pub(crate) fn latex_raw_key_invocation(text: &str, caret: usize) -> bool {
    let bytes = text.as_bytes();
    let floor = caret.saturating_sub(MAX_LITERAL_ARGUMENT_BYTES);
    let Some(tail) = bytes.get(floor..caret) else { return false };
    for (relative, _) in tail.iter().enumerate().rev().filter(|(_, byte)| **byte == b'\\') {
        let start = floor + relative + 1;
        let end = bytes[start..caret].iter().take_while(|byte| byte.is_ascii_alphabetic()).count() + start;
        let Some(name) = text.get(start..end) else { continue };
        let reference = reference_form(name);
        if !citation_command(name) && reference.is_none() && name != "label" {
            continue;
        }
        let required = if matches!(reference, Some(ReferenceForm::Range)) { 2 } else { 1 };
        if completion_argument(text, end, required, caret).is_some() {
            return true;
        }
    }
    false
}

/// Supported exact prefix immediately before the caret. Reuse the lexical
/// visibility, wrapper scopes and command grammar used by source findings.
pub(crate) fn latex_literal_completion_prefix(text: &str, caret: usize) -> Option<(LiteralNavKind, std::ops::Range<usize>)> {
    use crate::tex_lexer::TokenKind;
    if text.len() as u64 > pho_typeset_project::MAX_FILE_BYTES {
        return None;
    }
    let after = text.get(caret..)?.chars().next();
    if after.is_some_and(|ch| !matches!(ch, '}' | ',') && !ch.is_whitespace()) {
        return None;
    }
    // Typical prose frames have no open literal argument near the caret.
    // Avoid lexing them before the bounded candidate can possibly match.
    let floor = caret.saturating_sub(MAX_LITERAL_ARGUMENT_BYTES);
    let tail = text.as_bytes().get(floor..caret)?;
    let open = tail.iter().rposition(|byte| *byte == b'{')?;
    if tail[open + 1..].contains(&b'}') || !tail[..open].contains(&b'\\') {
        return None;
    }
    let lexed = crate::tex_lexer::lex(text);
    if lexed
        .tokens
        .iter()
        .any(|token| matches!(token.kind, TokenKind::Comment | TokenKind::Verbatim | TokenKind::Math(_)) && token.start <= caret && caret < token.end)
    {
        return None;
    }
    let visible = crate::tex_lexer::visible_text(text, &lexed);
    let opaque: Vec<_> = lexed
        .tokens
        .iter()
        .filter(|token| matches!(token.kind, TokenKind::Verbatim | TokenKind::Math(_)))
        .map(|token| (token.start, token.end))
        .collect();
    let mut scopes: Vec<(std::ops::Range<usize>, i32)> = Vec::new();
    let mut unsupported_until = 0;
    for token in lexed.tokens.iter().filter(|token| token.kind == TokenKind::Command && token.start < caret) {
        if token.start < unsupported_until {
            continue;
        }
        while scopes.last().is_some_and(|(range, _)| token.start >= range.end) {
            scopes.pop();
        }
        if token.depth != 0 && !scopes.last().is_some_and(|(range, depth)| *depth == token.depth && range.contains(&token.start)) {
            continue;
        }
        let name = &text[token.start + 1..token.end];
        if prose_wrapper(name) {
            if let Some(mut arguments) = literal_arguments(&visible, token.end, 1) {
                scopes.push((arguments.remove(0), token.depth + 1));
            }
            continue;
        }
        let citation = citation_command(name);
        let reference = reference_form(name);
        if !citation && reference.is_none() {
            if let Some(end) = unsupported_option_end(&visible, name, token.end) {
                unsupported_until = end;
            }
            continue;
        }
        if caret.saturating_sub(token.end) > MAX_LITERAL_ARGUMENT_BYTES {
            continue;
        }
        let required = if matches!(reference, Some(ReferenceForm::Range)) { 2 } else { 1 };
        let Some(argument) = completion_argument(&visible, token.end, required, caret) else { continue };
        if opaque.iter().any(|&(start, end)| start < argument.end && end > argument.start) {
            return None;
        }
        let raw = &visible[argument.clone()];
        if raw.split(|ch: char| ch == ',' || ch.is_whitespace()).any(|key| !key.is_empty() && !literal_key(key)) {
            return None;
        }
        let before = &visible[argument.start..caret];
        let cut = before.char_indices().rev().find(|(_, ch)| *ch == ',' || ch.is_whitespace()).map_or(0, |(i, ch)| i + ch.len_utf8());
        let prefix = argument.start + cut..caret;
        if text.get(prefix.clone()) != visible.get(prefix.clone()) {
            return None;
        }
        return Some((if citation { LiteralNavKind::Citation } else { LiteralNavKind::Label }, prefix));
    }
    None
}

/// Source location of one supported literal label definition. Unlike the
/// existing completion index, preflight needs every occurrence and its line.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LabelLocation {
    pub(crate) line: u32,
    pub(crate) key: String,
}

/// Inspect a source region once, and optionally the bodies of its explicitly
/// lexed display/math environments. A label in a genuine equation is useful;
/// a spelling in a comment, verbatim region or unsupported command body is
/// not evidence of a definition. This is not TeX macro/conditional execution.
fn latex_label_offsets(text: &str, base: usize, scan_math: bool, found: &mut Vec<(usize, String)>) {
    use crate::tex_lexer::{MathKind, TokenKind};
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::visible_text(text, &lexed);
    let opaque: Vec<_> = lexed
        .tokens
        .iter()
        .filter(|token| matches!(token.kind, TokenKind::Verbatim | TokenKind::Math(_)))
        .map(|token| (token.start, token.end))
        .collect();
    let mut scopes: Vec<(std::ops::Range<usize>, i32)> = Vec::new();
    let mut unsupported_until = 0;
    for token in lexed.tokens.iter().filter(|token| matches!(token.kind, TokenKind::Command | TokenKind::Math(_))) {
        if token.start < unsupported_until {
            continue;
        }
        while scopes.last().is_some_and(|(range, _)| token.start >= range.end) {
            scopes.pop();
        }
        if token.depth != 0 && !scopes.last().is_some_and(|(range, depth)| *depth == token.depth && range.contains(&token.start)) {
            continue;
        }
        if let TokenKind::Math(kind) = token.kind {
            if scan_math
                && matches!(kind, MathKind::Environment | MathKind::Display | MathKind::Bracket)
                && let Ok(index) = lexed.math.binary_search_by_key(&token.start, |span| span.start)
            {
                let span = &lexed.math[index];
                // Lex only this identified body, once; do not recursively
                // interpret arbitrary nested math or hidden macro constructs.
                latex_label_offsets(&text[span.body_start..span.body_end], base + span.body_start, false, found);
            }
            continue;
        }
        let name = &text[token.start + 1..token.end];
        if prose_wrapper(name) {
            if let Some(mut arguments) = literal_arguments(&visible, token.end, 1) {
                scopes.push((arguments.remove(0), token.depth + 1));
            }
            continue;
        }
        if name != "label" {
            if let Some(end) = unsupported_option_end(&visible, name, token.end) {
                unsupported_until = end;
            }
            continue;
        }
        let Some(mut arguments) = literal_arguments(&visible, token.end, 1) else { continue };
        let argument = arguments.remove(0);
        if opaque.get(opaque.partition_point(|&(_, end)| end <= argument.start)).is_some_and(|&(start, _)| start < argument.end) {
            continue;
        }
        let raw = &visible[argument.clone()];
        let key = raw.trim();
        if literal_key(key) {
            let position = base + argument.start + raw.len() - raw.trim_start().len();
            found.push((position, key.to_owned()));
        }
    }
}

fn label_lines(text: &str, mut offsets: Vec<(usize, String)>) -> Vec<LabelLocation> {
    let starts: Vec<usize> = std::iter::once(0).chain(text.bytes().enumerate().filter_map(|(i, byte)| (byte == b'\n').then_some(i + 1))).collect();
    offsets.sort_by_key(|(offset, _)| *offset);
    offsets.into_iter().map(|(offset, key)| LabelLocation { line: starts.partition_point(|&start| start <= offset) as u32, key }).collect()
}

pub(crate) fn latex_label_locations(text: &str) -> Vec<LabelLocation> {
    let mut found = Vec::new();
    latex_label_offsets(text, 0, true, &mut found);
    label_lines(text, found)
}

/// Up to two exact positions for a particular supported literal label. The
/// second is enough to prove ambiguity. Columns count source characters (not
/// UTF-8 bytes), at the actual key even when an argument spans lines.
pub(crate) fn latex_label_definition_locations(text: &str, key: &str) -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    latex_label_offsets(text, 0, true, &mut found);
    found
        .into_iter()
        .filter(|(_, label)| label == key)
        .take(2)
        .map(|(offset, _)| {
            let before = &text[..offset];
            let line = before.bytes().filter(|&byte| byte == b'\n').count() as u32 + 1;
            let column = before.rsplit('\n').next().unwrap_or_default().chars().count() as u32 + 1;
            (line, column)
        })
        .collect()
}

/// Typst v0.15.1's literal label grammar uses Unicode identifier
/// continuation (including combining marks), underscore/hyphen, plus
/// interior colon/dot. The opener requires an identifier-continuation
/// character. Keep keys byte-exact; do not normalize Unicode spellings.
pub(crate) fn typst_identifier_continue(ch: char) -> bool {
    unicode_ident::is_xid_continue(ch) || matches!(ch, '_' | '-')
}

pub(crate) fn typst_label_character(ch: char) -> bool {
    typst_identifier_continue(ch) || matches!(ch, ':' | '.')
}

fn typst_valid_literal_label(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(typst_identifier_continue) && chars.all(typst_label_character)
}

/// Return the end of an opaque Typst lexical span. Shared by the
/// conservative definition and explicit literal-use scans.
fn typst_label_hidden_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    match *bytes.get(index)? {
        b'/' if bytes.get(index + 1) == Some(&b'/') => {
            index += 2;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
        }
        b'/' if bytes.get(index + 1) == Some(&b'*') => {
            index += 2;
            let mut depth = 1usize;
            while index < bytes.len() && depth > 0 {
                if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                    depth += 1;
                    index += 2;
                } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                    depth -= 1;
                    index += 2;
                } else {
                    index += 1;
                }
            }
        }
        b'"' => {
            index += 1;
            while index < bytes.len() {
                match bytes[index] {
                    b'\\' => index = (index + 2).min(bytes.len()),
                    b'"' => {
                        index += 1;
                        break;
                    }
                    _ => index += 1,
                }
            }
        }
        b'`' => {
            let mut ticks = 0usize;
            while index + ticks < bytes.len() && bytes[index + ticks] == b'`' {
                ticks += 1;
            }
            index += ticks;
            while index < bytes.len() {
                if bytes[index] == b'`' {
                    let mut run = 0usize;
                    while index + run < bytes.len() && bytes[index + run] == b'`' {
                        run += 1;
                    }
                    index += run;
                    if run >= ticks {
                        break;
                    }
                } else {
                    index += 1;
                }
            }
        }
        b'\\' => index = (index + 2).min(bytes.len()),
        _ => return None,
    }
    Some(index)
}

fn typst_close(open: u8) -> Option<u8> {
    match open {
        b'(' => Some(b')'),
        b'[' => Some(b']'),
        b'{' => Some(b'}'),
        _ => None,
    }
}

/// Skip a code/content argument conservatively, respecting nested groups
/// and opaque spans. An unmatched or overly deep group has no trustworthy
/// following markup boundary, so the remaining region is not interpreted.
fn typst_code_group_end(bytes: &[u8], start: usize) -> usize {
    if bytes.get(start).and_then(|&byte| typst_close(byte)).is_none() {
        return start + 1;
    }
    typst_checked_group_end(bytes, start).unwrap_or(bytes.len())
}

fn typst_checked_group_end(bytes: &[u8], start: usize) -> Option<usize> {
    let close = bytes.get(start).and_then(|&byte| typst_close(byte))?;
    let mut closes = vec![close];
    let mut index = start + 1;
    while index < bytes.len() {
        if let Some(end) = typst_label_hidden_end(bytes, index) {
            index = end;
            continue;
        }
        let byte = bytes[index];
        // Square-bracket content is markup, where ordinary parentheses
        // and braces can be text. Skip it as content rather than impose
        // code's balanced-parenthesis rules on a figure caption.
        let content = closes.last() == Some(&b']');
        let opening = if content { (byte == b'[').then_some(b']') } else { typst_close(byte) };
        if let Some(close) = opening {
            if closes.len() >= MAX_LITERAL_GROUP_DEPTH {
                return None;
            }
            closes.push(close);
        } else if (content && byte == b']') || (!content && matches!(byte, b')' | b']' | b'}')) {
            if closes.pop() != Some(byte) {
                return None;
            }
            if closes.is_empty() {
                return Some(index + 1);
            }
        }
        index += 1;
    }
    None
}

/// Skip a clear #code expression rather than interpreting label values in
/// e.g. #cite(<key>), #ref(<key>) or #let x = <key> as attached definitions.
/// When a simple call ends, return to markup so #figure(...) <fig> works.
/// Unknown statements, nested content and computed labels are not evaluated.
fn typst_label_code_end(text: &str, hash: usize) -> usize {
    let bytes = text.as_bytes();
    let start = hash + 1;
    if start >= bytes.len() {
        return start;
    }
    if typst_close(bytes[start]).is_some() {
        return typst_code_group_end(bytes, start);
    }
    let mut cursor = start;
    for ch in text[start..].chars() {
        if !(typst_identifier_continue(ch) || ch == '.') {
            break;
        }
        cursor += ch.len_utf8();
    }
    let name = &text[start..cursor];
    let statement =
        matches!(name, "let" | "set" | "show" | "if" | "for" | "while" | "import" | "include" | "context" | "return" | "break" | "continue");
    if statement || (name.is_empty() && bytes.get(cursor) == Some(&b'<')) {
        // A statement's exact semantics need Typst; skip its line and any
        // explicitly grouped multiline bodies rather than guess definitions.
        while cursor < bytes.len() && bytes[cursor] != b'\n' {
            if let Some(end) = typst_label_hidden_end(bytes, cursor) {
                cursor = end;
            } else if typst_close(bytes[cursor]).is_some() {
                cursor = typst_code_group_end(bytes, cursor);
            } else {
                cursor += 1;
            }
        }
        return cursor;
    }
    while cursor < bytes.len() && typst_close(bytes[cursor]).is_some() {
        cursor = typst_code_group_end(bytes, cursor);
    }
    cursor.max(start)
}

/// Literal Typst angle-bracket labels in supported markup, excluding
/// comments, strings, escaped markup, raw spans and explicit code values.
/// Computed label() calls and arbitrary nested code are not interpreted.
pub(crate) fn typst_label_locations(text: &str) -> Vec<LabelLocation> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if let Some(end) = typst_label_hidden_end(bytes, index) {
            index = end;
            continue;
        }
        match bytes[index] {
            b'#' => index = typst_label_code_end(text, index),
            b'<' => {
                let start = index + 1;
                let limit = bytes.len().min(start.saturating_add(MAX_LITERAL_ARGUMENT_BYTES));
                let mut end = start;
                while end < limit && !matches!(bytes[end], b'<' | b'>' | b'\n' | b'\r') {
                    end += 1;
                }
                if end < limit && bytes[end] == b'>' {
                    let label = &text[start..end];
                    if typst_valid_literal_label(label) {
                        found.push((start, label.to_owned()));
                    }
                    index = end + 1;
                } else {
                    // The next opener (if any) is independent; an
                    // unterminated/oversized label earns no definition.
                    index = end.max(start);
                }
            }
            _ => index += 1,
        }
    }
    label_lines(text, found)
}

/// Explicit literal Typst calls have different reference semantics:
/// cite always targets the bibliography; ref's normal form (like @key)
/// can resolve through either the document or bibliography; page refers
/// only to a document label. This is not a Typst evaluator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypstUseKind {
    Cite,
    Reference,
    PageReference,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TypstLiteralUse {
    pub line: u32,
    pub key: String,
    pub kind: TypstUseKind,
}

/// Whitespace and comments are legal between literal call arguments. Do
/// not skip strings/raw text or escaped tokens as though they were trivia.
fn typst_skip_trivia(bytes: &[u8], mut index: usize) -> usize {
    loop {
        while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
            index += 1;
        }
        if bytes.get(index..index.saturating_add(2)).is_some_and(|pair| matches!(pair, b"//" | b"/*")) {
            index = typst_label_hidden_end(bytes, index).unwrap_or(index);
        } else {
            return index;
        }
    }
}

/// Only a literal angle label, not an expression containing one.
fn typst_literal_angle(text: &str, bytes: &[u8], index: usize) -> Option<(usize, usize)> {
    if bytes.get(index) != Some(&b'<') {
        return None;
    }
    let start = index + 1;
    let mut end = start;
    while end < bytes.len() && !matches!(bytes[end], b'<' | b'>' | b'\n' | b'\r') {
        end += 1;
    }
    if bytes.get(end) != Some(&b'>') {
        return None;
    }
    let key = &text[start..end];
    if !typst_valid_literal_label(key) {
        return None;
    }
    Some((start, end))
}

/// Typst documents cite(label("a/b")) for bibliography keys that angle
/// syntax cannot express. Accept only unescaped, plain literal strings;
/// do not interpret computed/escaped values or dynamic label definitions.
fn typst_plain_string(text: &str, bytes: &[u8], index: usize) -> Option<(usize, usize)> {
    if bytes.get(index) != Some(&b'"') {
        return None;
    }
    let start = index + 1;
    let mut end = start;
    while end < bytes.len() && !matches!(bytes[end], b'"' | b'\\' | b'\n' | b'\r') {
        end += 1;
    }
    if bytes.get(end) != Some(&b'"') || start == end || text[start..end].chars().any(char::is_control) {
        return None;
    }
    Some((start, end))
}

/// Recognize the page form only when its top-level named argument is
/// exactly a single literal "page". Unknown/dynamic forms and set/show
/// rules retain conservative normal-reference ambiguity.
fn typst_literal_page_form(text: &str, bytes: &[u8], mut cursor: usize) -> bool {
    let mut page = false;
    let mut form_seen = false;
    while cursor < bytes.len() {
        cursor = typst_skip_trivia(bytes, cursor);
        if cursor == bytes.len() {
            break;
        }
        if bytes[cursor] != b',' {
            return false;
        }
        cursor = typst_skip_trivia(bytes, cursor + 1);
        let start = cursor;
        // The next comma outside nested arguments/content ends this option.
        while cursor < bytes.len() && bytes[cursor] != b',' {
            if let Some(end) = typst_label_hidden_end(bytes, cursor) {
                cursor = end;
            } else if typst_close(bytes[cursor]).is_some() {
                let Some(end) = typst_checked_group_end(bytes, cursor) else { return false };
                cursor = end;
            } else {
                cursor += 1;
            }
        }
        let option = &bytes[..cursor];
        if option.get(start..).is_some_and(|arg| arg.starts_with(b"..")) {
            // A dynamic spread may supply form; do not infer page-only semantics.
            return false;
        }
        if option.get(start..start.saturating_add(4)) == Some(b"form") {
            let colon = typst_skip_trivia(option, start + 4);
            if option.get(colon) == Some(&b':') {
                if form_seen {
                    return false;
                }
                form_seen = true;
                let value = typst_skip_trivia(option, colon + 1);
                page = typst_plain_string(text, option, value)
                    .is_some_and(|(start, end)| &text[start..end] == "page" && typst_skip_trivia(option, end + 1) == option.len());
            }
        }
    }
    page
}

fn typst_explicit_call(text: &str, hash: usize) -> Option<(usize, String, TypstUseKind)> {
    let bytes = text.as_bytes();
    let (open, citation) = if text[hash..].starts_with("#cite(") {
        (hash + 5, true)
    } else if text[hash..].starts_with("#ref(") {
        (hash + 4, false)
    } else {
        return None;
    };
    // Keep argument parsing bounded even in malformed active buffers.
    let limit = bytes.len().min(open.saturating_add(MAX_LITERAL_ARGUMENT_BYTES));
    let end = typst_checked_group_end(&bytes[..limit], open)?;
    let args = &bytes[..end - 1];
    let first = typst_skip_trivia(args, open + 1);
    let (key_start, key_end, after) = if let Some((start, end)) = typst_literal_angle(text, args, first) {
        (start, end, end + 1)
    } else if citation && args.get(first..first.saturating_add(6)) == Some(b"label(") {
        let label_open = first + 5;
        let label_end = typst_checked_group_end(args, label_open)?;
        let label_args = &args[..label_end - 1];
        let start = typst_skip_trivia(label_args, label_open + 1);
        let (key_start, key_end) = typst_plain_string(text, label_args, start)?;
        if typst_skip_trivia(label_args, key_end + 1) != label_args.len() {
            return None;
        }
        (key_start, key_end, label_end)
    } else {
        return None;
    };
    let after = typst_skip_trivia(args, after);
    if after != args.len() && args.get(after) != Some(&b',') {
        // E.g. <name> + a dynamic expression is not a literal argument.
        return None;
    }
    let kind = if citation {
        TypstUseKind::Cite
    } else if typst_literal_page_form(text, args, after) {
        TypstUseKind::PageReference
    } else {
        TypstUseKind::Reference
    };
    Some((key_start, text[key_start..key_end].to_owned(), kind))
}

/// Direct literal #cite/#ref calls in supported markup. Opaque spans
/// and unknown code expressions/definitions are not interpreted; the
/// existing @key scanner remains separate and unchanged.
pub(crate) fn typst_explicit_uses(text: &str) -> Vec<TypstLiteralUse> {
    let bytes = text.as_bytes();
    let line_starts: Vec<_> =
        std::iter::once(0).chain(bytes.iter().enumerate().filter_map(|(index, &byte)| (byte == b'\n').then_some(index + 1))).collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if let Some(end) = typst_label_hidden_end(bytes, index) {
            index = end;
        } else if bytes[index] == b'#' {
            if let Some((offset, key, kind)) = typst_explicit_call(text, index) {
                found.push(TypstLiteralUse { line: line_starts.partition_point(|&start| start <= offset) as u32, key, kind });
            }
            index = typst_label_code_end(text, index);
        } else {
            index += 1;
        }
    }
    found
}

/// A literal local dependency in supported Typst source. These are
/// advisory file-inventory checks, not package resolution or evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypstDependencyKind {
    Image,
    Include,
    Import,
    Bibliography,
}

impl TypstDependencyKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Include => "include",
            Self::Import => "import",
            Self::Bibliography => "bibliography",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TypstDependency {
    pub line: u32,
    pub path: String,
    pub kind: TypstDependencyKind,
}

fn typst_argument_boundary(args: &[u8], cursor: usize) -> bool {
    let cursor = typst_skip_trivia(args, cursor);
    cursor == args.len() || args.get(cursor) == Some(&b',')
}

fn typst_first_file_argument(text: &str, args: &[u8], open: usize) -> Option<std::ops::Range<usize>> {
    let first = typst_skip_trivia(args, open + 1);
    let (start, end) = typst_plain_string(text, args, first)?;
    typst_argument_boundary(args, end + 1).then_some(start..end)
}

/// A bibliography may take one file or an array of files. Retain only
/// an entirely literal first argument; a mixed/computed array is not
/// partially interpreted. The enclosing call already has a byte bound.
fn typst_bibliography_paths(text: &str, args: &[u8], open: usize) -> Option<Vec<std::ops::Range<usize>>> {
    if let Some(path) = typst_first_file_argument(text, args, open) {
        return Some(vec![path]);
    }
    let first = typst_skip_trivia(args, open + 1);
    if args.get(first) != Some(&b'(') {
        return None;
    }
    let end = typst_checked_group_end(args, first)?;
    if !typst_argument_boundary(args, end) {
        return None;
    }
    let array = &args[..end - 1];
    let mut cursor = typst_skip_trivia(array, first + 1);
    let mut paths = Vec::new();
    while cursor < array.len() {
        if paths.len() == 64 {
            return None;
        }
        let (start, end) = typst_plain_string(text, array, cursor)?;
        paths.push(start..end);
        cursor = typst_skip_trivia(array, end + 1);
        if cursor == array.len() {
            break;
        }
        if array.get(cursor) != Some(&b',') {
            return None;
        }
        cursor = typst_skip_trivia(array, cursor + 1);
    }
    Some(paths)
}

/// Direct import/include string expressions terminate at a statement
/// boundary; an import may instead specify an alias or item list.
/// Do not interpret concatenation, method calls or arbitrary expressions.
fn typst_file_statement_tail(bytes: &[u8], mut cursor: usize, limit: usize, import: bool) -> bool {
    while cursor < limit {
        match bytes[cursor] {
            b'\n' | b'\r' | b';' | b']' => return true,
            byte if byte.is_ascii_whitespace() => cursor += 1,
            b'/' if bytes.get(cursor + 1) == Some(&b'/') => return true,
            b'/' if bytes.get(cursor + 1) == Some(&b'*') => {
                let end = typst_label_hidden_end(&bytes[..limit], cursor).unwrap_or(cursor);
                if end <= cursor || !bytes[cursor..end].ends_with(b"*/") {
                    return false;
                }
                // A newline inside a block comment does not prove that a
                // following expression is unrelated; inspect the tail.
                cursor = end;
            }
            b':' if import => return true,
            b'a' if import && bytes.get(cursor..cursor + 2) == Some(b"as") => {
                return bytes.get(cursor + 2).is_some_and(u8::is_ascii_whitespace);
            }
            _ => return false,
        }
    }
    cursor == bytes.len()
}

fn typst_dependency_at(text: &str, hash: usize) -> Option<(TypstDependencyKind, Vec<std::ops::Range<usize>>)> {
    let bytes = text.as_bytes();
    let limit = bytes.len().min(hash.saturating_add(MAX_LITERAL_ARGUMENT_BYTES));
    let bounded = &bytes[..limit];
    let rest = &text[hash..];

    for (prefix, kind) in [("#include", TypstDependencyKind::Include), ("#import", TypstDependencyKind::Import)] {
        if rest.starts_with(prefix) {
            let first = typst_skip_trivia(bounded, hash + prefix.len());
            let (start, end) = typst_plain_string(text, bounded, first)?;
            return typst_file_statement_tail(bytes, end + 1, limit, kind == TypstDependencyKind::Import)
                .then(|| (kind, std::iter::once(start..end).collect()));
        }
    }

    for (prefix, kind) in
        [("#image(", TypstDependencyKind::Image), ("#bibliography(", TypstDependencyKind::Bibliography), ("#figure(", TypstDependencyKind::Image)]
    {
        if !rest.starts_with(prefix) {
            continue;
        }
        let open = hash + prefix.len() - 1;
        let end = typst_checked_group_end(bounded, open)?;
        let args = &bytes[..end - 1];
        let paths = if prefix == "#figure(" {
            // Common documented academic figure(image("..."), caption: ...):
            // recognize only a direct image first argument, not arbitrary
            // function bodies or recursively evaluated content.
            let first = typst_skip_trivia(args, open + 1);
            if args.get(first..first.saturating_add(6)) != Some(b"image(") {
                return None;
            }
            let image_open = first + 5;
            let image_end = typst_checked_group_end(args, image_open)?;
            if !typst_argument_boundary(args, image_end) {
                return None;
            }
            vec![typst_first_file_argument(text, &args[..image_end - 1], image_open)?]
        } else if kind == TypstDependencyKind::Bibliography {
            typst_bibliography_paths(text, args, open)?
        } else {
            vec![typst_first_file_argument(text, args, open)?]
        };
        return Some((kind, paths));
    }
    None
}

/// Reuse the existing bounded literal statement grammar for a *known
/// markup-mode* include opener, without changing dependency preflight.
pub(crate) fn typst_literal_include_at(text: &str, hash: usize) -> Option<std::ops::Range<usize>> {
    let (kind, mut ranges) = typst_dependency_at(text, hash)?;
    if kind != TypstDependencyKind::Include || ranges.len() != 1 {
        return None;
    }
    ranges.pop()
}

/// Literal file dependencies in direct supported markup, with the actual
/// string line. As with the other Typst preflight scans, opaque values,
/// custom code, packages and computed arguments are not evaluated.
pub(crate) fn typst_dependencies(text: &str) -> Vec<TypstDependency> {
    let bytes = text.as_bytes();
    let line_starts: Vec<_> =
        std::iter::once(0).chain(bytes.iter().enumerate().filter_map(|(index, &byte)| (byte == b'\n').then_some(index + 1))).collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if let Some(end) = typst_label_hidden_end(bytes, index) {
            index = end;
        } else if bytes[index] == b'#' {
            if let Some((kind, paths)) = typst_dependency_at(text, index) {
                for path in paths {
                    found.push(TypstDependency {
                        line: line_starts.partition_point(|&start| start <= path.start) as u32,
                        path: text[path].to_owned(),
                        kind,
                    });
                }
            }
            index = typst_label_code_end(text, index);
        } else {
            index += 1;
        }
    }
    found
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CheckedProjectPath {
    Local(String),
    OutsideRoot,
    Unsupported,
}

/// Normalize a literal Typst path against the *relative source filename*,
/// not the machine's filesystem. Typst's leading slash denotes its
/// project root (PHO's compiler is invoked with --root .). This routine
/// neither builds nor probes a host path; it grants no read authority.
pub(crate) fn typst_project_path(source: &str, path: &str) -> CheckedProjectPath {
    if source.is_empty()
        || source.contains('\\')
        || source.split('/').any(|part| matches!(part, "" | "." | ".."))
        || !checked_literal_path_supported(path)
    {
        return CheckedProjectPath::Unsupported;
    }
    let parts =
        if path.starts_with('/') { Vec::new() } else { source.rsplit_once('/').map_or_else(Vec::new, |(parent, _)| parent.split('/').collect()) };
    normalize_checked_project_path(parts, path)
}

/// TeX starts in PHO's project root, unlike Typst source-relative
/// paths. An absolute TeX pathname is not a project-relative literal;
/// do not resolve it or interpret TeX/Kpathsea search paths.
pub(crate) fn latex_project_path(path: &str) -> CheckedProjectPath {
    if path.starts_with('/') || !checked_literal_path_supported(path) {
        return CheckedProjectPath::Unsupported;
    }
    normalize_checked_project_path(Vec::new(), path)
}

fn checked_literal_path_supported(path: &str) -> bool {
    !(path.is_empty()
        || path.starts_with('@')
        || path.starts_with("//")
        || path.contains("://")
        || path.contains('\\')
        || path.chars().any(char::is_control)
        || (path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && path.as_bytes().get(1) == Some(&b':')))
}

fn normalize_checked_project_path<'a>(mut parts: Vec<&'a str>, path: &'a str) -> CheckedProjectPath {
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return CheckedProjectPath::OutsideRoot;
                }
            }
            _ => parts.push(part),
        }
    }
    if parts.is_empty() { CheckedProjectPath::Unsupported } else { CheckedProjectPath::Local(parts.join("/")) }
}

/// Direct literal local LaTeX file uses. Unlike compiler resolution,
/// this source check does not infer macros, system packages/classes,
/// input paths, includeonly execution or TeX's search databases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LatexDependencyKind {
    Input,
    Include,
    Bibliography,
    BibResource,
}

impl LatexDependencyKind {
    fn from_command(name: &str) -> Option<Self> {
        Some(match name {
            "input" => Self::Input,
            "include" => Self::Include,
            "bibliography" => Self::Bibliography,
            "addbibresource" => Self::BibResource,
            _ => return None,
        })
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Include => "include",
            Self::Bibliography => "bibliography",
            Self::BibResource => "addbibresource",
        }
    }

    /// Candidate filenames in the checked root inventory only. Standard
    /// braced input permits an exact name or default .tex for extensionless
    /// files; include uses .tex, classic bibliography uses .bib, and
    /// biblatex addbibresource requires the complete literal filename.
    pub(crate) fn candidates(self, path: &str) -> Vec<String> {
        match self {
            Self::Input => {
                if path.rsplit('/').next().is_some_and(|name| !name.contains('.')) {
                    vec![path.to_owned(), format!("{path}.tex")]
                } else {
                    vec![path.to_owned()]
                }
            }
            Self::Include => vec![if path.ends_with(".tex") { path.to_owned() } else { format!("{path}.tex") }],
            Self::Bibliography => vec![if path.ends_with(".bib") { path.to_owned() } else { format!("{path}.bib") }],
            Self::BibResource => vec![path.to_owned()],
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LatexDependency {
    pub line: u32,
    pub path: String,
    pub kind: LatexDependencyKind,
}

fn literal_tex_file_path(path: &str) -> bool {
    !path.is_empty()
        && !path
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\\' | '{' | '}' | '[' | ']' | '%' | '#' | '$' | '&' | '^' | '~' | '*' | '?' | '|' | '"'))
}

/// Narrow source evidence for one direct literal graphics path declaration
/// in the preamble of a complete standalone LaTeX document. We do not
/// evaluate TeX scope, macros, conditional branches or external search paths.
pub(crate) fn latex_direct_graphics_paths(text: &str) -> Option<Vec<String>> {
    use crate::tex_lexer::TokenKind;
    const MAX_DIRECTORIES: usize = 32;
    const MAX_DIRECTORY_BYTES: usize = 1024;
    if !text.contains("\\graphicspath") {
        return None;
    }
    let lexed = crate::tex_lexer::lex(text);
    let mut documents = lexed.environments.iter().filter(|environment| environment.name == "document");
    let document = documents.next()?;
    if documents.next().is_some()
        || !lexed.tokens.iter().any(|token| token.start == document.start && token.kind == TokenKind::EnvironmentBegin && token.depth == 0)
        || lexed
            .tokens
            .iter()
            .any(|token| token.start < document.start && matches!(token.kind, TokenKind::EnvironmentBegin | TokenKind::EnvironmentEnd))
    {
        return None;
    }
    let mut declaration = None;
    let mut brackets = 0usize;
    for token in &lexed.tokens {
        // The lexer tracks braces rather than optional brackets. A command
        // inside a preamble optional argument is not direct evidence.
        if token.start < document.start && token.kind == TokenKind::Text && token.depth == 0 {
            for byte in text[token.start..token.end].bytes() {
                match byte {
                    b'[' => {
                        brackets += 1;
                        if brackets > MAX_LITERAL_GROUP_DEPTH {
                            return None;
                        }
                    }
                    b']' => brackets = brackets.checked_sub(1)?,
                    _ => {}
                }
            }
        }
        if token.kind != TokenKind::Command {
            continue;
        }
        let name = &text[token.start + 1..token.end];
        if name.starts_with("if")
            || matches!(
                name,
                "else"
                    | "fi"
                    | "unless"
                    | "begingroup"
                    | "endgroup"
                    | "bgroup"
                    | "egroup"
                    | "csname"
                    | "catcode"
                    | "def"
                    | "gdef"
                    | "edef"
                    | "xdef"
                    | "let"
                    | "futurelet"
                    | "newcommand"
                    | "renewcommand"
                    | "providecommand"
                    | "DeclareRobustCommand"
                    | "NewDocumentCommand"
                    | "RenewDocumentCommand"
                    | "ProvideDocumentCommand"
                    | "DeclareDocumentCommand"
                    | "newenvironment"
                    | "renewenvironment"
                    | "AtBeginDocument"
                    | "AtEndDocument"
                    | "input"
                    | "include"
                    | "import"
                    | "subimport"
                    | "includefrom"
                    | "subincludefrom"
                    | "inputfrom"
                    | "subinputfrom"
                    | "subfile"
                    | "subfileinclude"
                    | "includeonly"
                    | "Ginput@path"
                    | "input@path"
                    | "DeclareGraphicsExtensions"
                    | "DeclareGraphicsRule"
            )
        {
            return None;
        }
        if name == "includegraphics" && !(document.begin_end..document.body_end).contains(&token.start) {
            // A preamble or trailing use has no established declaration scope.
            return None;
        }
        if name == "graphicspath" && (token.depth != 0 || brackets != 0 || token.start >= document.start || declaration.replace(token.end).is_some())
        {
            return None;
        }
    }
    if brackets != 0 {
        return None;
    }
    let end = declaration?;
    // Parse the original bytes, not masked text: opaque material between
    // the command and its argument must not turn into accepted whitespace.
    let bytes = text.as_bytes();
    let limit = bytes.len().min(end.saturating_add(MAX_LITERAL_ARGUMENT_BYTES));
    let skip_space = |cursor: &mut usize, limit: usize| {
        while *cursor < limit && bytes[*cursor].is_ascii_whitespace() {
            *cursor += 1;
        }
    };
    let mut cursor = end;
    skip_space(&mut cursor, limit);
    let outer = literal_group(bytes, cursor, limit, b'{')?;
    if outer.end >= document.start {
        return None;
    }
    // No hidden expression inside the list may become a path via masking.
    if lexed.hidden_spans().iter().any(|&(start, end)| start < outer.end && end > outer.start) {
        return None;
    }
    cursor = outer.start;
    let mut directories = Vec::new();
    let mut count = 0;
    loop {
        skip_space(&mut cursor, outer.end);
        if cursor == outer.end {
            break;
        }
        count += 1;
        if count > MAX_DIRECTORIES {
            return None;
        }
        let inner = literal_group(bytes, cursor, outer.end, b'{')?;
        let raw = &text[inner.clone()];
        if raw.len() > MAX_DIRECTORY_BYTES
            || raw.trim() != raw
            || !raw.ends_with('/')
            || !literal_tex_file_path(raw)
            || !checked_literal_path_supported(raw)
            || raw.starts_with('/')
            || raw.split('/').any(|part| part == "..")
        {
            return None;
        }
        if raw != "./" {
            let CheckedProjectPath::Local(directory) = latex_project_path(raw) else { return None };
            directories.push(directory);
        }
        cursor = inner.end + 1;
    }
    (count > 0).then_some(directories)
}

/// Biblatex permits resource options that change local-path semantics.
/// Recognize only plain/default-local options; do not guess remote, glob,
/// non-file or computed options. Other commands take just a braced path.
fn latex_dependency_options(kind: LatexDependencyKind, prefix: &str) -> bool {
    let prefix = prefix.trim();
    if prefix.is_empty() {
        return true;
    }
    if kind != LatexDependencyKind::BibResource {
        return false;
    }
    let Some(options) = prefix.strip_prefix('[').and_then(|value| value.strip_suffix(']')) else { return false };
    if options.trim().is_empty() {
        return true;
    }
    options.split(',').all(|option| {
        let Some((name, value)) = option.split_once('=') else { return false };
        let name = name.trim();
        let value = value.trim();
        match name {
            "location" => value == "local",
            "type" => value == "file",
            "glob" => value == "false",
            "datatype" | "bibencoding" | "label" => {
                !value.is_empty() && value.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.'))
            }
            _ => false,
        }
    })
}

/// A direct source include for the main-project word-count graph.
/// Unsupported direct input/include declarations have only a source line;
/// their dynamic values are never interpreted or traversed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LatexSourceInclude {
    Literal(LatexDependency),
    Unsupported { line: u32 },
}

/// Bounded direct braced dependency declarations with the actual source
/// line of each path. The LaTeX figure and citation/rename
/// scanners remain separate.
pub(crate) fn latex_dependencies(text: &str) -> Vec<LatexDependency> {
    scan_latex_dependencies(text, false, false, usize::MAX)
        .0
        .into_iter()
        .filter_map(|record| match record {
            LatexSourceInclude::Literal(dependency) => Some(dependency),
            LatexSourceInclude::Unsupported { .. } => None,
        })
        .collect()
}

/// The same literal scanner, restricted to input/include with explicit
/// unsupported notices and a caller-provided retained-link budget.
pub(crate) fn latex_source_includes(text: &str, limit: usize) -> (Vec<LatexSourceInclude>, bool) {
    scan_latex_dependencies(text, true, true, limit)
}

/// Direct resource evidence is narrower than the general dependency scan.
/// Do not infer a complete resource set through includes, custom definitions,
/// conditionals, remote/dynamic paths or additional bibliography scopes.
pub(crate) fn latex_direct_bib_resources(text: &str) -> Option<Vec<LatexDependency>> {
    use crate::tex_lexer::TokenKind;
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::visible_text(text, &lexed);
    // Also catches package options selecting automatic bibliography scopes.
    if ["refsection", "refsegment", "refcontext", "datatype", "bibunit", "chapterbib", "multibib", "bibtopic", "thebibliography"]
        .iter()
        .any(|scope| visible.contains(scope))
    {
        return None;
    }
    for token in lexed.tokens.iter().filter(|token| token.kind == TokenKind::Command) {
        let name = &text[token.start + 1..token.end];
        if name.starts_with("if")
            || matches!(
                name,
                "else"
                    | "fi"
                    | "csname"
                    | "catcode"
                    | "def"
                    | "gdef"
                    | "edef"
                    | "xdef"
                    | "let"
                    | "futurelet"
                    | "newcommand"
                    | "renewcommand"
                    | "providecommand"
                    | "DeclareRobustCommand"
                    | "NewDocumentCommand"
                    | "RenewDocumentCommand"
                    | "ProvideDocumentCommand"
                    | "DeclareDocumentCommand"
                    | "newenvironment"
                    | "renewenvironment"
                    | "AtBeginDocument"
                    | "AtEndDocument"
                    | "import"
                    | "subimport"
                    | "includefrom"
                    | "subincludefrom"
                    | "inputfrom"
                    | "subinputfrom"
                    | "subfile"
                    | "subfileinclude"
                    | "includeonly"
                    | "addglobalbib"
                    | "addsectionbib"
                    | "addbibresourceglobal"
                    | "addbibresourcesection"
                    | "newbibliography"
                    | "bibitem"
                    | "DeclareSourcemap"
                    | "DeclareStyleSourcemap"
                    | "DeclareDriverSourcemap"
                    | "bibliographyunit"
                    | "bibliographyunits"
                    | "defaultbibliography"
                    | "bibliographystyleunit"
            )
        {
            return None;
        }
        if LatexDependencyKind::from_command(name).is_some() && token.depth != 0 {
            return None;
        }
    }
    let (records, limited) = scan_latex_dependencies(text, false, true, 512);
    if limited {
        return None;
    }
    let resources = records
        .into_iter()
        .map(|record| match record {
            LatexSourceInclude::Literal(dep) if matches!(dep.kind, LatexDependencyKind::Bibliography | LatexDependencyKind::BibResource) => Some(dep),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    (!resources.is_empty()).then_some(resources)
}

fn scan_latex_dependencies(text: &str, source_only: bool, retain_unsupported: bool, limit: usize) -> (Vec<LatexSourceInclude>, bool) {
    use crate::tex_lexer::TokenKind;
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::visible_text(text, &lexed);
    let hidden = lexed.hidden_spans();
    let overlaps_hidden = |range: &std::ops::Range<usize>| {
        hidden.get(hidden.partition_point(|&(_, end)| end <= range.start)).is_some_and(|&(start, _)| start < range.end)
    };
    let line_starts: Vec<_> =
        std::iter::once(0).chain(text.bytes().enumerate().filter_map(|(index, byte)| (byte == b'\n').then_some(index + 1))).collect();
    let line_of = |offset| line_starts.partition_point(|&start| start <= offset) as u32;
    let mut found = Vec::new();
    let mut limited = false;
    let mut push = |record| {
        if found.len() >= limit {
            limited = true;
            false
        } else {
            found.push(record);
            true
        }
    };
    let mut skipped_until = 0;
    'scan: for token in lexed.tokens.iter().filter(|token| token.kind == TokenKind::Command) {
        let name = &text[token.start + 1..token.end];
        if token.depth != 0 || token.start < skipped_until {
            // Only the new strict resource evidence needs every visible direct
            // dependency inspected. Existing scans intentionally skip opaque arguments.
            if retain_unsupported
                && !source_only
                && LatexDependencyKind::from_command(name).is_some()
                && !push(LatexSourceInclude::Unsupported { line: line_of(token.start) })
            {
                break;
            }
            continue;
        }
        let Some(kind) = LatexDependencyKind::from_command(name) else {
            if let Some(end) = unsupported_option_end(&visible, name, token.end) {
                skipped_until = end;
            }
            continue;
        };
        let source = matches!(kind, LatexDependencyKind::Input | LatexDependencyKind::Include);
        let unsupported = || LatexSourceInclude::Unsupported { line: line_of(token.start) };
        let Some(mut args) = literal_arguments(&visible, token.end, 1) else {
            if let Some(end) = unsupported_option_end(&visible, name, token.end) {
                skipped_until = end;
            }
            if retain_unsupported && (!source_only || source) && !push(unsupported()) {
                break;
            }
            continue;
        };
        let argument = args.remove(0);
        skipped_until = argument.end + 1;
        if source_only && !source {
            continue;
        }
        if overlaps_hidden(&argument) || !latex_dependency_options(kind, &visible[token.end..argument.start - 1]) {
            if retain_unsupported && !push(unsupported()) {
                break;
            }
            continue;
        }
        let raw = &text[argument.clone()];
        let entries = if kind == LatexDependencyKind::Bibliography {
            if raw.split(',').any(|part| part.trim().is_empty()) {
                if retain_unsupported && !push(unsupported()) {
                    break;
                }
                continue;
            }
            keys(raw)
        } else {
            let trimmed = raw.trim();
            vec![(raw.len() - raw.trim_start().len(), trimmed)]
        };
        if entries.is_empty() || entries.iter().any(|(_, path)| !literal_tex_file_path(path)) {
            if retain_unsupported && !push(unsupported()) {
                break;
            }
            continue;
        }
        for (offset, path) in entries {
            let line = line_of(argument.start + offset);
            if !push(LatexSourceInclude::Literal(LatexDependency { line, path: path.to_owned(), kind })) {
                break 'scan;
            }
        }
    }
    (found, limited)
}

/// Local prose checks for the submission preflight: wordy phrases, `alot`, and a space before
/// punctuation. Comments, verbatim, math and command names are removed first; nothing is applied.
pub fn grammar(text: &str) -> Vec<(u32, &'static str, String)> {
    const PHRASES: [(&str, &str); 5] = [
        ("in order to", "to"),
        ("due to the fact that", "because"),
        ("at this point in time", "now"),
        ("a large number of", "many"),
        ("in spite of the fact that", "although"),
    ];
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::prose_text(text, &lexed);
    let mut issues = Vec::new();
    for (index, raw) in visible.lines().enumerate() {
        let line = prose(raw);
        let lower = line.to_lowercase();
        let line_number = index as u32 + 1;
        for (phrase, replacement) in PHRASES {
            if tokens(&lower).windows(phrase.split(' ').count()).any(|window| window.join(" ") == phrase) {
                issues.push((line_number, "wordy", format!("“{phrase}” can be shorter: “{replacement}”")));
            }
        }
        if tokens(&lower).contains(&"alot") {
            issues.push((line_number, "alot", "Write “a lot” as two words.".into()));
        }
        if has_space_before_punctuation(&line) {
            issues.push((line_number, "space-punctuation", "Remove the space before punctuation.".into()));
        }
    }
    issues
}

/// Prose on one line: hidden regions were already masked by the shared lexer, so this only
/// drops braces, `~` and any command names/escapes that remain.
fn prose(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        match chars[index] {
            '\\' => {
                index += 2;
                out.push(' ');
            }
            '{' | '}' => {
                // Grouping braces are not prose; replacing them with spaces invented a space
                // before punctuation after commands such as `\ref{x}.`.
                index += 1;
            }
            '~' => {
                out.push(' ');
                index += 1;
            }
            ch => {
                out.push(ch);
                index += 1;
            }
        }
    }
    out
}

fn tokens(line: &str) -> Vec<&str> {
    line.split(|ch: char| !ch.is_alphanumeric() && ch != '\'').filter(|token| !token.is_empty()).collect()
}

fn has_space_before_punctuation(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    chars.windows(2).any(|pair| pair[0] == ' ' && matches!(pair[1], ',' | ';' | ':' | '!' | '?' | '.'))
}

/// `@key` references in Typst (citations and labels share the syntax), skipping escaped `\@`,
/// line/block comments, strings and raw code blocks.
pub fn typst_citations(text: &str) -> Vec<String> {
    typst_citation_locations(text).into_iter().map(|(_, key)| key).collect()
}

/// Locations of the same references for submission diagnostics (one-based lines).
pub fn typst_citation_locations(text: &str) -> Vec<(u32, String)> {
    let mut line = 1_u32;
    let mut counted_until = 0;
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                index += 2;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                let mut depth = 1usize;
                while index < bytes.len() && depth > 0 {
                    if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                        depth += 1;
                        index += 2;
                    } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                        depth -= 1;
                        index += 2;
                    } else {
                        index += 1;
                    }
                }
            }
            b'"' => {
                index += 1;
                while index < bytes.len() {
                    match bytes[index] {
                        b'\\' => index = (index + 2).min(bytes.len()),
                        b'"' => {
                            index += 1;
                            break;
                        }
                        _ => index += 1,
                    }
                }
            }
            b'`' => {
                let mut ticks = 0usize;
                while index + ticks < bytes.len() && bytes[index + ticks] == b'`' {
                    ticks += 1;
                }
                index += ticks;
                while index < bytes.len() {
                    if bytes[index] == b'`' {
                        let mut run = 0usize;
                        while index + run < bytes.len() && bytes[index + run] == b'`' {
                            run += 1;
                        }
                        index += run;
                        if run >= ticks {
                            break;
                        }
                    } else {
                        index += 1;
                    }
                }
            }
            b'\\' => index = (index + 2).min(bytes.len()),
            b'@' => {
                let start = index + 1;
                if !text[start..].chars().next().is_some_and(typst_identifier_continue) {
                    index += 1;
                    continue;
                }
                let mut end = start;
                for ch in text[start..].chars().take_while(|&ch| typst_label_character(ch)) {
                    end += ch.len_utf8();
                }
                // Typst's ref-marker grammar excludes trailing stop/colon
                // punctuation; interior dots and colons remain key bytes.
                let key = text[start..end].trim_end_matches(['.', ':']);
                if !key.is_empty() && key.len() <= MAX_LITERAL_ARGUMENT_BYTES {
                    line = line.saturating_add(bytes[counted_until..start].iter().filter(|&&byte| byte == b'\n').count() as u32);
                    counted_until = start;
                    found.push((line, key.to_owned()));
                }
                // Advance over the entire literal token, including a too
                // long/malformed key and its trailing punctuation.
                index = end.max(start);
            }
            _ => index += 1,
        }
    }
    found
}

/// Replace only exact supported literal LaTeX citation-key spans from the
/// same bounded scanner used by preflight. Unsupported, macro-generated,
/// commented, opaque and wildcard arguments are not edited.
pub fn rename_citations(text: &str, from: &str, to: &str) -> crate::Result<(String, usize)> {
    let (findings, _) = scan_findings(text);
    let mut edits = Vec::new();
    for (offset, finding) in findings {
        if let Finding::Citation { key, .. } = finding
            && key == from
            && text.get(offset..offset + key.len()) == Some(from)
        {
            edits.push(offset);
        }
    }
    edits.sort_unstable();
    edits.dedup();
    // Reject expansion before building a large replacement string.
    crate::search::size_check(text, from, to, edits.len())?;
    let mut out = String::with_capacity(text.len());
    let mut next = 0;
    for &offset in &edits {
        out.push_str(&text[next..offset]);
        out.push_str(to);
        next = offset + from.len();
    }
    out.push_str(&text[next..]);
    Ok((out, edits.len()))
}

/// A literal citation key accepted by our scanner, excluding list and nocite
/// wildcard syntax. Use the same validation for the native rename dialog.
pub(crate) fn rename_key_valid(key: &str) -> bool {
    literal_key(key) && !key.contains(',') && key != "*"
}

/// Comma-separated citation keys with the byte offset of each trimmed key.
fn keys(argument: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut start = 0;
    for part in argument.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            found.push((start + part.len() - part.trim_start().len(), trimmed));
        }
        start += part.len() + 1;
    }
    found
}

/// Adjacent repeated words in prose lines, ignoring comments, verbatim, math and command names.
/// A repeat only counts when real whitespace separates the two words, so two command
/// arguments (`\ref{none}\includegraphics{none.png}`) are not reported.
pub fn doubled_words(text: &str) -> Vec<(u32, String)> {
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::prose_text(text, &lexed);
    let mut found = Vec::new();
    for (index, line) in visible.lines().enumerate() {
        let mut words: Vec<(String, String)> = Vec::new();
        let mut current = String::new();
        let mut separator = String::new();
        let mut chars = line.chars().peekable();
        let flush = |words: &mut Vec<(String, String)>, current: &mut String, separator: &mut String| {
            if current.chars().count() > 1 {
                words.push((current.to_lowercase(), separator.clone()));
            }
            current.clear();
            separator.clear();
        };
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => {
                    flush(&mut words, &mut current, &mut separator);
                    while chars.peek().is_some_and(|next| next.is_alphabetic() || *next == '@') {
                        chars.next();
                    }
                    separator.push('\u{1}');
                }
                _ if ch.is_alphanumeric() || ch == '\'' => current.push(ch),
                _ => {
                    flush(&mut words, &mut current, &mut separator);
                    separator.push(ch);
                }
            }
        }
        flush(&mut words, &mut current, &mut separator);
        for pair in words.windows(2) {
            if pair[0].0 == pair[1].0 && !pair[1].1.is_empty() && pair[1].1.chars().all(char::is_whitespace) {
                found.push((index as u32 + 1, pair[1].0.clone()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_bibliography_evidence_is_narrow_and_rejects_unsupported_scope() {
        let source = "\\bibliography{refs,more}\n% \\input{ignored}\n\\verb|\\addbibresource{ignored}|\n";
        let paths = latex_direct_bib_resources(source).unwrap().into_iter().map(|dep| dep.path).collect::<Vec<_>>();
        assert_eq!(paths, ["refs", "more"]);
        let modern = "\\addbibresource[location=local,glob=false]{refs.bib}\n";
        assert_eq!(latex_direct_bib_resources(modern).unwrap()[0].path, "refs.bib");
        for unsupported in [
            "\\input{chapter}",
            "\\input chapter",
            "\\include{chapter}",
            "\\bibliography{refs,,missing}",
            "\\bibliography{\\dynamic}",
            "\\addbibresource[location=remote]{remote.bib}",
            "\\addbibresource[glob=true]{refs*.bib}",
            "\\addbibresource[datatype=biblatexml]{remote.bib}",
            "\\begin{refsection}\\end{refsection}",
            "\\usepackage[refsection=chapter]{biblatex}",
            "\\newcommand{\\loadrefs}{\\bibliography{other}}",
            "\\foo[\\bibliography{other}]",
            "\\iftrue\\bibliography{other}\\fi",
            "\\subfile{chapter}",
        ] {
            assert!(latex_direct_bib_resources(&format!("{source}\n{unsupported}")).is_none(), "{unsupported}");
        }
        assert!(latex_direct_bib_resources("% \\bibliography{hidden}\n").is_none());
    }

    #[test]
    fn citations_references_and_figures_are_found_but_comments_are_not() {
        let source = "Text \\cite{a, b} and \\citep[p.~2]{c}.\n% \\cite{hidden}\nSee \\ref{fig:x} and \\eqref{eq:y}.\n\\includegraphics[width=3cm]{figs/a_b.pdf}\n50\\% done \\cite{shown}\n";
        let found = findings(source);
        assert_eq!(
            found,
            vec![
                Finding::Citation { line: 1, key: "a".into() },
                Finding::Citation { line: 1, key: "b".into() },
                Finding::Citation { line: 1, key: "c".into() },
                Finding::Reference { line: 3, key: "fig:x".into() },
                Finding::Reference { line: 3, key: "eq:y".into() },
                Finding::Image { line: 4, path: "figs/a_b.pdf".into() },
                Finding::Citation { line: 5, key: "shown".into() },
            ]
        );
    }

    #[test]
    fn literal_citation_names_wildcard_and_escaped_control_symbol() {
        let source = "\\nocite{*}\n\\citestyle{authoryear}\n\\setcitestyle{numbers}\n\\customcite{unknown}\n\\\\cite{literal}\n\\nocite{known, *}\n\\parencite*{paper}\n\\Citet{author}\n";
        assert_eq!(
            findings(source),
            vec![
                Finding::Citation { line: 6, key: "known".into() },
                Finding::Citation { line: 7, key: "paper".into() },
                Finding::Citation { line: 8, key: "author".into() },
            ],
        );
    }

    #[test]
    fn documented_numeric_alias_and_note_citations_keep_literal_usage() {
        // Natbib alias definition is configuration, not an actual use.
        let source = "\\defcitealias{unused}{Paper I}\n\\citenum{number}\n\\citetalias{alias-a}\n\\citepalias{alias-b}\n\\fnotecite{note}\n";
        assert_eq!(
            findings(source),
            vec![
                Finding::Citation { line: 2, key: "number".into() },
                Finding::Citation { line: 3, key: "alias-a".into() },
                Finding::Citation { line: 4, key: "alias-b".into() },
                Finding::Citation { line: 5, key: "note".into() },
            ],
        );
    }

    #[test]
    fn literal_multiline_lists_ranges_and_unicode_keep_exact_key_lines() {
        let source = "\\citep[see {p. [2]}][chap.~3]{alpha,% comment\r\n βeta}\r\n\\Cref{sec:a,\r\nfig:b}\r\n\\crefrange{sec:a}\r\n{sec:b}\r\n\\nameref{\r\nsec:c}\r\n";
        assert_eq!(
            findings(source),
            vec![
                Finding::Citation { line: 1, key: "alpha".into() },
                Finding::Citation { line: 2, key: "βeta".into() },
                Finding::Reference { line: 3, key: "sec:a".into() },
                Finding::Reference { line: 4, key: "fig:b".into() },
                Finding::Reference { line: 5, key: "sec:a".into() },
                Finding::Reference { line: 6, key: "sec:b".into() },
                Finding::Reference { line: 8, key: "sec:c".into() },
            ],
        );
    }

    #[test]
    fn literal_nested_prose_is_scanned_but_unknown_definition_and_hidden_bodies_are_not() {
        let source = "\\caption[Short]{A \\textbf{nested \\cite{caption-key}} and \\ref{fig:x}.}\n\\footnote{See \\autocite{foot-key}.}\n\\mycommand{\\cite{custom-body}}\n\\newcommand{\\custommacro}{\\caption{\\cite{definition-body}}}\n\\newcommand{\\optional}[1][\\cite{definition-default}]{text}\n\\unknown[\\cite{unknown-option}]{text}\n% \\cite{comment}\n\\verb|\\cite{verbatim}|\n$\\cite{math}$\n";
        assert_eq!(
            findings(source),
            vec![
                Finding::Citation { line: 1, key: "caption-key".into() },
                Finding::Reference { line: 1, key: "fig:x".into() },
                Finding::Citation { line: 2, key: "foot-key".into() },
            ],
        );
    }

    #[test]
    fn literal_malformed_dynamic_and_bounded_arguments_do_not_invent_keys() {
        let source = "\\cite{\\macro}\n\\cite{x,\\macro}\n\\cite{x,$y$}\n\\cite{x $$y$$}\n\\cite{x,,y}\n\\crefrange{a}{\\macro}\n\\cite[one][two][three]{x}\n\\cite{}\n\\cite{ok}\n";
        assert_eq!(findings(source), vec![Finding::Citation { line: 9, key: "ok".into() }]);
        let long = format!("\\cite{{{}}}\n\\cite{{after}}", "a".repeat(MAX_LITERAL_ARGUMENT_BYTES + 1));
        assert_eq!(findings(&long), vec![Finding::Citation { line: 2, key: "after".into() }]);
        let deep = format!("\\cite{{{}x{}}}\n\\ref{{after}}", "{".repeat(MAX_LITERAL_GROUP_DEPTH), "}".repeat(MAX_LITERAL_GROUP_DEPTH));
        assert_eq!(findings(&deep), vec![Finding::Reference { line: 2, key: "after".into() }]);
    }

    #[test]
    fn latex_graphicspath_accepts_only_one_bounded_direct_preamble_list() {
        let doc = |preamble: &str| format!("{preamble}\n\\begin{{document}}\n\\includegraphics{{a}}\n\\end{{document}}\n");
        assert_eq!(
            latex_direct_graphics_paths(&doc("% \\graphicspath{{ignored/}}\n\\graphicspath{\n {./figures/} {plots/ảnh/} {./}\n}")),
            Some(vec!["figures".into(), "plots/ảnh".into()])
        );
        for preamble in [
            r"\graphicspath{{figures}}",
            r"\graphicspath{{figures/}{\dynamic/}}",
            r"\graphicspath{{figures/}{../outside/}}",
            r"\graphicspath{{figures/}{a/../other/}}",
            r"\graphicspath{{figures/}{/absolute/}}",
            r"\graphicspath{{figures/}{C:/absolute/}}",
            r"\graphicspath{{figures/}{https://example.test/}}",
            r"\graphicspath{{figures/}}\graphicspath{{plots/}}",
            r"\iftrue\graphicspath{{figures/}}\fi",
            r"\newcommand{\custom}{\graphicspath{{figures/}}}",
            r"{\graphicspath{{figures/}}}",
            r"\graphicspath{{figures/}}\input{settings}",
            r"\includegraphics{a}\graphicspath{{figures/}}",
            r"\graphicspath{{figures/}}\DeclareGraphicsExtensions{.jpg}",
            r"\usepackage[\graphicspath{{figures/}}]{example}",
            r"\foo[\graphicspath{{figures/}}",
            r"\graphicspath $x$ {{figures/}}",
            r"\graphicspath \verb|x| {{figures/}}",
            "% \\graphicspath{{figures/}}",
            "\\graphicspath{{figures/% uninterpreted\n}}",
        ] {
            assert_eq!(latex_direct_graphics_paths(&doc(preamble)), None, "{preamble}");
        }
        assert_eq!(latex_direct_graphics_paths(r"\begin{document}\graphicspath{{figures/}}\includegraphics{a}\end{document}"), None);
        assert_eq!(latex_direct_graphics_paths(&doc(&format!("\\graphicspath{{{}}}", "{figures/}".repeat(33)))), None);
        assert_eq!(latex_direct_graphics_paths(&doc(&format!("\\graphicspath{{{{{}/}}}}", "x".repeat(1024)))), None);
        assert_eq!(latex_direct_graphics_paths(r"\graphicspath{{figures/}}\begin{document}\includegraphics{a}"), None);
    }

    #[test]
    fn latex_literal_images_keep_multiline_path_line_and_skip_hidden_dynamic_arguments() {
        let source = r"\includegraphics*[
width=\linewidth
]{
figures/ảnh minh họa.png
}
% \includegraphics{comment.png}
\verb|\includegraphics{verbatim.png}|
\newcommand{\macro}[1]{\includegraphics{macro.png}}
\includegraphics{\dynamic}
\includegraphics{a% hidden
b.png}
\includegraphics{visible}
\cite{paper}
";
        assert_eq!(
            findings(source),
            vec![
                Finding::Image { line: 4, path: "figures/ảnh minh họa.png".into() },
                Finding::Image { line: 12, path: "visible".into() },
                Finding::Citation { line: 13, key: "paper".into() },
            ]
        );
    }

    #[test]
    fn existing_figure_order_and_literal_reference_routes_are_unchanged() {
        let source = "\\includegraphics[width=3cm]{plot.pdf} \\cite{paper} \\includegraphics{other}\n\\ref{sec:a} and \\eqref{eq:a}";
        assert_eq!(
            findings(source),
            vec![
                Finding::Image { line: 1, path: "plot.pdf".into() },
                Finding::Citation { line: 1, key: "paper".into() },
                Finding::Image { line: 1, path: "other".into() },
                Finding::Reference { line: 2, key: "sec:a".into() },
                Finding::Reference { line: 2, key: "eq:a".into() },
            ],
        );
    }

    #[test]
    fn latex_label_locations_keep_real_math_and_literal_prose_not_hidden_spellings() {
        let source = "\\label{normal}\n% \\label{comment}\n\\verb|\\label{verbatim}|\n\\begin{lstlisting}\n\\label{listing}\n\\end{lstlisting}\n\\begin{equation}\nx=1\\label{eq:real}\n% \\label{math-comment}\n\\end{equation}\n\\begin{align}\na=b\\label{eq:a}\\\\\nc=d\\label{eq:b}\n\\end{align}\n\\[x\\label{display}\\]\n$\\label{inline}$\n\\caption{A \\label{caption}}\n\\newcommand{\\demo}{\\label{macro}}\n\\\\label{rowbreak}\n\\label{\n chương}\n\\label{normal}\n";
        assert_eq!(
            latex_label_locations(source),
            vec![
                LabelLocation { line: 1, key: "normal".into() },
                LabelLocation { line: 8, key: "eq:real".into() },
                LabelLocation { line: 12, key: "eq:a".into() },
                LabelLocation { line: 13, key: "eq:b".into() },
                LabelLocation { line: 15, key: "display".into() },
                LabelLocation { line: 17, key: "caption".into() },
                LabelLocation { line: 21, key: "chương".into() },
                LabelLocation { line: 22, key: "normal".into() },
            ],
        );
    }

    #[test]
    fn label_locations_reject_dynamic_hidden_and_bounded_keys_without_losing_next_definition() {
        let text = "\\label{\\macro}\n\\label{key $x$}\n\\label{key with gap}\n\\newcommand{\\demo}[1][\\label{default}]{text}\n\\label{kept}\n";
        assert_eq!(latex_label_locations(text), vec![LabelLocation { line: 5, key: "kept".into() }]);
        let oversized = format!("\\label{{{}}}\n\\label{{after}}", "a".repeat(MAX_LITERAL_ARGUMENT_BYTES + 1));
        assert_eq!(latex_label_locations(&oversized), vec![LabelLocation { line: 2, key: "after".into() }]);
    }

    #[test]
    fn typst_literal_label_locations_skip_hidden_and_escaped_markup_and_keep_duplicates() {
        let source = "= Heading <known>\n// <comment>\n/* <block> /* <nested> */ <still> */\n\"<string>\" `<raw>` \\<escaped>\n= Việt <chương-1>\nAgain <known>\n<bad gap> <unfinished\n= After <last>\n";
        assert_eq!(
            typst_label_locations(source),
            vec![
                LabelLocation { line: 1, key: "known".into() },
                LabelLocation { line: 5, key: "chương-1".into() },
                LabelLocation { line: 6, key: "known".into() },
                LabelLocation { line: 8, key: "last".into() },
            ],
        );
    }

    #[test]
    fn typst_label_values_in_code_are_not_attached_definitions() {
        let source = "#cite(<paper>)\n#ref(<reference>)\n#let x = <stored>\n#let y = (\n <stored-multi>\n)\n#figure(image(\"plot.png\"), caption: [A]) <fig:real>\n#emph[Text with a literal )] <emphasis>\n#(<code-value>)\n#foo(<custom-value>)\n= After <valid>\n";
        assert_eq!(
            typst_label_locations(source),
            vec![
                LabelLocation { line: 7, key: "fig:real".into() },
                LabelLocation { line: 8, key: "emphasis".into() },
                LabelLocation { line: 11, key: "valid".into() },
            ],
        );
    }

    #[test]
    fn citation_rename_rejects_large_expansion_before_allocating_replacement() {
        let source = "\\cite{a}\n".repeat(100);
        let target = "b".repeat(300_000);
        assert!(rename_citations(&source, "a", &target).is_err());
    }

    #[test]
    fn rename_changes_only_citation_keys_and_keeps_other_text() {
        let source = "See \\cite{old, other} and \\citep[see][p.~2]{ old }.\n% \\cite{old} in a comment\n\\ref{old}\n";
        let (renamed, count) = rename_citations(source, "old", "new").unwrap();
        assert_eq!(count, 2);
        assert_eq!(renamed, "See \\cite{new, other} and \\citep[see][p.~2]{ new }.\n% \\cite{old} in a comment\n\\ref{old}\n");
        assert_eq!(rename_citations(&renamed, "old", "new").unwrap(), (renamed, 0));
    }

    #[test]
    fn grammar_checks_prose_and_skips_math_comments_and_commands() {
        let text = "This is fine\nin order to test , and alot of $x , y$ text.\n% in order to hidden\n\\cite{x} then.\n";
        let issues = grammar(text);
        assert_eq!(issues.len(), 3, "{issues:?}");
        assert!(issues.iter().all(|(line, _, _)| *line == 2));
        assert!(issues.iter().any(|(_, rule, message)| *rule == "wordy" && message.contains("in order to")));
        assert!(issues.iter().any(|(_, rule, _)| *rule == "alot"));
        assert!(issues.iter().any(|(_, rule, _)| *rule == "space-punctuation"));
    }

    #[test]
    fn typst_explicit_uses_keep_literal_keys_exact_lines_and_documented_forms() {
        use TypstUseKind::{Cite, PageReference, Reference};
        let text = r##"#cite(<paper>)
#ref(<bibliography-or-label>)
#ref(<bib-is-not-page>, supplement: [literal (form: "normal" text, more], form: "page")
#cite(
    /* note */ <thiếu>,
    form: "prose",
)
#cite(label("DBLP:books/lib/Key"))
#ref(<unknown-form>, form: name)
#ref(<not-page>, supplement: [form: "page"], form: "normal")
#ref(<not-strict>, ..options, form: "page")
#ref(<duplicate-form>, form: "page", form: "normal")
#ref(<true-page>, supplement: [x, y], form: /* here */ "page",)
#cite(<a.b:c-d_1>)"##;
        let expected = [
            (1, "paper", Cite),
            (2, "bibliography-or-label", Reference),
            (3, "bib-is-not-page", PageReference),
            (5, "thiếu", Cite),
            (8, "DBLP:books/lib/Key", Cite),
            (9, "unknown-form", Reference),
            (10, "not-page", Reference),
            (11, "not-strict", Reference),
            (12, "duplicate-form", Reference),
            (13, "true-page", PageReference),
            (14, "a.b:c-d_1", Cite),
        ];
        let found = typst_explicit_uses(text);
        assert_eq!(found, expected.into_iter().map(|(line, key, kind)| TypstLiteralUse { line, key: key.into(), kind }).collect::<Vec<_>>());
    }

    #[test]
    fn typst_explicit_uses_ignore_hidden_values_unknown_code_and_dynamic_keys() {
        let text = r##"// #cite(<comment>)
/* outer /* #ref(<nested>) */ #cite(<comment>) */
`#cite(<raw>)`
"#ref(<string>)"
\#cite(<escaped>)
#let source = <value>
#let unused = [#cite(<definition>)]
#emph[#ref(<unsupported-nested>)]
#custom(<other>)
#cite(<dynamic> + key)
#cite(get-key())
#ref(label("computed-definition"))
#cite(label("escaped\\key"))
#cite(label("key") + suffix)
#cite(<bad key>)
#cite(<valid>)
"##;
        assert_eq!(typst_explicit_uses(text), vec![TypstLiteralUse { line: 16, key: "valid".into(), kind: TypstUseKind::Cite }]);
        let huge = format!("#cite(<{}>)\n#ref(<after>)", "x".repeat(MAX_LITERAL_ARGUMENT_BYTES + 1));
        assert_eq!(typst_explicit_uses(&huge), vec![TypstLiteralUse { line: 2, key: "after".into(), kind: TypstUseKind::Reference }]);
        assert!(typst_explicit_uses("#cite(<unclosed>").is_empty());
        assert!(typst_explicit_uses("#ref(<bad>, form: [})").is_empty());
        assert!(typst_explicit_uses(&format!("#cite(<deep>, supplement: {})", "(".repeat(MAX_LITERAL_GROUP_DEPTH + 1))).is_empty());
    }

    #[test]
    fn latex_source_graph_scan_reports_direct_unsupported_and_bounded_links_without_changing_preflight() {
        let text = r"\input{a}
\input{\dynamic}
\bibliography{refs}
\include{b}
\input unbraced
\foo[\input{hidden}]";
        let (includes, limited) = latex_source_includes(text, 10);
        assert!(!limited);
        assert_eq!(
            includes,
            [
                LatexSourceInclude::Literal(LatexDependency { line: 1, path: "a".into(), kind: LatexDependencyKind::Input }),
                LatexSourceInclude::Unsupported { line: 2 },
                LatexSourceInclude::Literal(LatexDependency { line: 4, path: "b".into(), kind: LatexDependencyKind::Include }),
                LatexSourceInclude::Unsupported { line: 5 },
            ]
        );
        let (limited_records, limited) = latex_source_includes(text, 2);
        assert!(limited);
        assert_eq!(limited_records, &includes[..2]);
        assert_eq!(latex_dependencies(text).iter().map(|dep| dep.path.as_str()).collect::<Vec<_>>(), ["a", "refs", "b"]);
    }

    #[test]
    fn latex_dependencies_keep_literal_multiline_paths_and_standard_extensions() {
        use LatexDependencyKind::{BibResource, Bibliography, Include, Input};
        let text = r"\input{sections/a}
\include{chapters/part.tex}
\bibliography{refs,
   more, third.bib}
\addbibresource[location=local,glob=false,label=refs]{bibliography/biểu đồ.bib}
\input% explanatory comment
{raw-file}
\addbibresource{full-name.bib}";
        assert_eq!(
            latex_dependencies(text),
            [
                (1, "sections/a", Input),
                (2, "chapters/part.tex", Include),
                (3, "refs", Bibliography),
                (4, "more", Bibliography),
                (4, "third.bib", Bibliography),
                (5, "bibliography/biểu đồ.bib", BibResource),
                (7, "raw-file", Input),
                (8, "full-name.bib", BibResource),
            ]
            .into_iter()
            .map(|(line, path, kind)| LatexDependency { line, path: path.into(), kind })
            .collect::<Vec<_>>()
        );
        assert_eq!(Input.candidates("sections/a"), ["sections/a", "sections/a.tex"]);
        assert_eq!(Input.candidates("sections/a.ltx"), ["sections/a.ltx"]);
        assert_eq!(Include.candidates("part"), ["part.tex"]);
        assert_eq!(Include.candidates("part.tex"), ["part.tex"]);
        assert_eq!(Include.candidates("part.name"), ["part.name.tex"]);
        assert_eq!(Bibliography.candidates("refs"), ["refs.bib"]);
        assert_eq!(Bibliography.candidates("refs.bib"), ["refs.bib"]);
        assert_eq!(BibResource.candidates("refs"), ["refs"]);
    }

    #[test]
    fn latex_dependencies_exclude_opaque_dynamic_remote_glob_and_system_commands() {
        let text = r"% \input{comment}
\verb|\input{verbatim}|
$\input{math}$
\newcommand{\foo}[1]{\input{macro}}
\foo[\input{unknown-option}]
\input{\dynamic}
\input{a% part
b}
\addbibresource[location=remote]{relative.bib}
\addbibresource[glob=true]{refs*.bib}
\addbibresource[type=other]{non-file.bib}
\input{wild*}
\includeonly{ignored}
\usepackage{system}
\documentclass{article}
\\input{escaped}
\input[unsupported]{ignored}
\bibliography{refs,,other}
\input{valid}";
        assert_eq!(latex_dependencies(text), [LatexDependency { line: 19, path: "valid".into(), kind: LatexDependencyKind::Input }]);
        let huge = format!("\\input{{{}}}\n\\input{{after}}", "x".repeat(MAX_LITERAL_ARGUMENT_BYTES + 1));
        assert_eq!(latex_dependencies(&huge), [LatexDependency { line: 2, path: "after".into(), kind: LatexDependencyKind::Input }]);
        assert!(latex_dependencies("\\input{unclosed").is_empty());
    }

    #[test]
    fn latex_dependency_paths_use_compile_root_without_host_resolution() {
        use CheckedProjectPath::{Local, OutsideRoot, Unsupported};
        assert_eq!(latex_project_path("sections/./child"), Local("sections/child".into()));
        assert_eq!(latex_project_path("sections/../shared/known.tex"), Local("shared/known.tex".into()));
        assert_eq!(latex_project_path("../unavailable"), OutsideRoot);
        for path in
            ["/unavailable.tex", "C:/unavailable.tex", "//host/path", "https://example.invalid/resource.bib", r"dir\file.tex", "@package/file", ""]
        {
            assert_eq!(latex_project_path(path), Unsupported);
        }
        // Typst's existing root-relative and source-relative semantics
        // remain distinct after sharing the pure namespace normalizer.
        assert_eq!(typst_project_path("sections/child.typ", "/assets/logo.png"), Local("assets/logo.png".into()));
        assert_eq!(typst_project_path("sections/child.typ", "logo.png"), Local("sections/logo.png".into()));
    }

    #[test]
    fn typst_dependencies_recognize_literal_forms_and_exact_path_lines() {
        use TypstDependencyKind::{Bibliography, Image, Import, Include};
        let text = r##"#image("assets/logo.png", width: 80%)
#figure(
  image(
    "figures/biểu đồ.png",
    width: 60%),
  caption: [A figure, literal (text)],
)
#include "sections/child.typ"
#import "/utils.typ": *
#import "aliases.typ" as aliases
#bibliography((
  "refs.bib",
  "bibliography/more.yaml",
), style: "ieee")
#bibliography("plain.bib")
"##;
        let expected = [
            (1, "assets/logo.png", Image),
            (4, "figures/biểu đồ.png", Image),
            (8, "sections/child.typ", Include),
            (9, "/utils.typ", Import),
            (10, "aliases.typ", Import),
            (12, "refs.bib", Bibliography),
            (13, "bibliography/more.yaml", Bibliography),
            (15, "plain.bib", Bibliography),
        ];
        assert_eq!(
            typst_dependencies(text),
            expected.into_iter().map(|(line, path, kind)| TypstDependency { line, path: path.into(), kind }).collect::<Vec<_>>()
        );
    }

    #[test]
    fn typst_dependency_scanner_ignores_opaque_dynamic_mixed_and_unbounded_forms() {
        let text = r##"// #image("comment.png")
/* #include "comment.typ" /* nested */ */
`#image("raw.png")`
"#image(\"quoted.png\")"
\#image("escaped.png")
#let data = image("body.png")
#figure(custom("not-image.png"))
#figure(image(path("computed.png")))
#figure(image("plus.png") + generated)
#image("first.png" + suffix)
#image(bytes(file))
#bibliography(("known.bib", dynamic))
#include "part.typ" + suffix
#import "part.typ" /* multiline
  comment */ + suffix
#include path("dynamic.typ")
#import emoji: face
#image("safe.png")
"##;
        assert_eq!(typst_dependencies(text), [TypstDependency { line: 18, path: "safe.png".into(), kind: TypstDependencyKind::Image }]);
        let too_large = format!("#image(\"{}\")\n#image(\"after.png\")", "x".repeat(MAX_LITERAL_ARGUMENT_BYTES + 1));
        assert_eq!(typst_dependencies(&too_large), [TypstDependency { line: 2, path: "after.png".into(), kind: TypstDependencyKind::Image }]);
        let too_many = format!("#bibliography(({}))\n#image(\"after.png\")", "\"a.bib\",".repeat(65));
        assert_eq!(typst_dependencies(&too_many), [TypstDependency { line: 2, path: "after.png".into(), kind: TypstDependencyKind::Image }]);
        assert!(typst_dependencies("#image(\"unclosed.png\"").is_empty());
    }

    #[test]
    fn typst_dependency_paths_normalize_only_within_checked_project_namespace() {
        use CheckedProjectPath::{Local, OutsideRoot, Unsupported};
        assert_eq!(typst_project_path("sections/child.typ", "../assets/logo.png"), Local("assets/logo.png".into()));
        assert_eq!(typst_project_path("sections/child.typ", "/assets/./logo.png"), Local("assets/logo.png".into()));
        assert_eq!(typst_project_path("sections/child.typ", "local.png"), Local("sections/local.png".into()));
        assert_eq!(typst_project_path("main.typ", "assets/sub/../logo.png"), Local("assets/logo.png".into()));
        assert_eq!(typst_project_path("main.typ", "../unavailable.png"), OutsideRoot);
        assert_eq!(typst_project_path("sections/child.typ", "/../unavailable.png"), OutsideRoot);
        for path in ["@preview/example:0.1.0", "https://example.invalid/logo.png", "C:/unavailable.png", "//host/path", "", r"a\b"] {
            assert_eq!(typst_project_path("main.typ", path), Unsupported);
        }
        assert_eq!(typst_project_path("../unverified.typ", "a.png"), Unsupported);
    }

    #[test]
    fn typst_citations_skip_escapes_and_stop_at_punctuation() {
        assert_eq!(typst_citations("See @smith2020, @doe:2021 and \\@escaped."), vec!["smith2020", "doe:2021"]);
        assert!(typst_citations("no citations @ alone").is_empty());
    }

    #[test]
    fn typst_shorthand_preserves_unicode_interior_punctuation_and_literal_key_bytes() {
        let text = "See @known.paper. @sec:one: @mục...\nSee @cafe\u{301}: @a-b_1[7] @-dash. @_: @.invalid @:invalid.\n";
        assert_eq!(
            typst_citation_locations(text),
            [(1, "known.paper"), (1, "sec:one"), (1, "mục"), (2, "cafe\u{301}"), (2, "a-b_1"), (2, "-dash"), (2, "_")]
                .into_iter()
                .map(|(line, key)| (line, key.into()))
                .collect::<Vec<_>>()
        );
        let text = r"\@escaped \\@real. @a::b..";
        assert_eq!(typst_citations(text), vec!["real", "a::b"]);
        assert_eq!(typst_citations(&format!("@{}.\n@after.", "x".repeat(MAX_LITERAL_ARGUMENT_BYTES + 1))), vec!["after"]);
    }

    #[test]
    fn typst_angle_definitions_and_explicit_uses_share_unicode_literal_grammar() {
        let text = "= A <mục>\n= B <cafe\u{301}>\n= C <sec.one:>\n= Bad <:bad> <.bad>\n#label-e\u{301}( <opaque> )\n";
        let labels = typst_label_locations(text);
        assert_eq!(
            labels,
            [
                LabelLocation { line: 1, key: "mục".into() },
                LabelLocation { line: 2, key: "cafe\u{301}".into() },
                LabelLocation { line: 3, key: "sec.one:".into() },
            ]
        );
        let uses = typst_explicit_uses("#ref(<cafe\u{301}>)\n#cite(<mục>)\n#ref(<:bad>)\n#cite(<.bad>)\n");
        assert_eq!(
            uses,
            [
                TypstLiteralUse { line: 1, key: "cafe\u{301}".into(), kind: TypstUseKind::Reference },
                TypstLiteralUse { line: 2, key: "mục".into(), kind: TypstUseKind::Cite },
            ]
        );
        assert_ne!("cafe\u{301}", "café");
    }

    #[test]
    fn typst_citations_skip_comments_strings_and_raw_blocks() {
        let text = "See @real and // @line-comment\n/* @block /* nested @nested */ @still */\n\"@string \\\" @escaped\" `@raw` ```rust @block``` and @after\n";
        assert_eq!(typst_citations(text), vec!["real", "after"]);
    }

    #[test]
    fn verbatim_and_math_regions_hide_scanned_commands_and_tables() {
        let source = "\\verb|\\begin{tabular}{ll}a & b\\end{tabular} \\includegraphics{x}\\cite{hidden}| ok\n\\begin{lstlisting}\n\\begin{tabular}{ll}a & b\\end{tabular}\n\\includegraphics{x} \\cite{hidden}\n\\end{lstlisting}\n\\(\\cite{math} \\includegraphics{x}\\) \\[\\cite{display}\\]\n";
        assert!(findings(source).is_empty(), "{:?}", findings(source));
        assert!(grammar(source).is_empty());
        assert!(doubled_words(source).is_empty());
        assert_eq!(rename_citations(source, "hidden", "new").unwrap(), (source.to_owned(), 0));
    }

    #[test]
    fn doubled_words_ignore_math_comments_and_commands() {
        let text = "The the result.\n% and and comment\n$x x$ in math and \\textbf{word word}\n";
        let found = doubled_words(text);
        assert!(found.contains(&(1, "the".to_string())), "{found:?}");
        assert!(found.iter().any(|(line, word)| *line == 3 && word == "word"));
        assert!(found.iter().all(|(line, _)| *line != 2));
    }

    #[test]
    fn command_arguments_before_punctuation_do_not_invent_a_space() {
        let text = "See Section~\\ref{sec:method}.\\nValue \\eqref{eq:energy}, and \\cite{key}!\\n\\emph{word}.\\n";
        let issues = grammar(text);
        assert!(issues.is_empty(), "{issues:?}");
        assert!(grammar("word , next").iter().any(|(_, rule, _)| *rule == "space-punctuation"));
    }

    #[test]
    fn unknown_commands_and_malformed_arguments_are_skipped() {
        let found = findings("\\cite broken\n\\section{Title}\n\\ref\n\\cite{ok}\n\\citet*{starred}");
        assert_eq!(found, vec![Finding::Citation { line: 4, key: "ok".into() }, Finding::Citation { line: 5, key: "starred".into() }]);
    }
}
