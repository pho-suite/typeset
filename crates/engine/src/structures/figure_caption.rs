//! Conservative byte-range planner for a single plain caption of an existing
//! figure (FP4b1). This is lexical, not a TeX interpreter. No file or asset
//! access, document mutation, or command dispatch occurs here.
//!
//! The prepared plan accepts only the exact source that was reviewed. The
//! eventual session integration must independently authorize the document,
//! project/root identity, open epoch and revision, and consume its UI grant.

use crate::tex_lexer::{self, TokenKind};

const MAX_SOURCE_BYTES: usize = 256 * 1024;
const MAX_MARKER_STARTS: usize = 256;
const MAX_FIGURE_BYTES: usize = 16 * 1024;
const MAX_CAPTION_BYTES: usize = 4 * 1024;
const MAX_CAPTIONS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Error {
    TooLarge,
    AmbiguousSource,
    UnsupportedFigure,
    UnsupportedCaption,
    StaleSource,
}

use crate::table_boundary::VisualCaptionScope as Caption;

/// Inert read-only snapshot. No identity or permission is implied by this
/// structure; the later shared Session scope must supply that authority.
struct ReviewedCaptions {
    source: String,
    captions: Vec<Caption>,
}

struct CaptionPlan {
    before: String,
    after: Option<String>,
}

impl ReviewedCaptions {
    fn new(source: &str) -> Result<Self, Error> {
        let captions = scan(source)?;
        Ok(Self { source: source.to_owned(), captions })
    }

    fn captions(&self) -> &[Caption] {
        &self.captions
    }

    /// The target must be the exact enclosing figure's start from this
    /// snapshot, never a caption string search or a guessed neighboring object.
    fn plan(&self, figure_start: usize, text: &str) -> Result<CaptionPlan, Error> {
        let old = self.captions.iter().find(|caption| caption.figure.start == figure_start).ok_or(Error::UnsupportedFigure)?;
        let replacement = encode(text)?;
        if text == old.text {
            return Ok(CaptionPlan { before: self.source.clone(), after: None });
        }
        let after = format!("{}{}{}", &self.source[..old.body.start], replacement, &self.source[old.body.end..]);
        // Rescan the actual new bytes: the same exact figure and caption must
        // remain recognizable after replacement, with only the expected size
        // change. No unsupported output is offered for Apply.
        let expected_end = old.body.start + replacement.len();
        let expected_figure_end = old.figure.end - old.body.len() + replacement.len();
        let next = scan(&after)?.into_iter().find(|caption| caption.figure.start == figure_start).ok_or(Error::UnsupportedFigure)?;
        // The graphic line may follow the edited caption. Its exact raw
        // byte extent changes by the payload delta only in that case.
        let expected_graphic = if old.body.end <= old.graphic_line.start {
            old.graphic_line.start - old.body.len() + replacement.len()..old.graphic_line.end - old.body.len() + replacement.len()
        } else {
            old.graphic_line.clone()
        };
        if next.body != (old.body.start..expected_end)
            || next.figure != (old.figure.start..expected_figure_end)
            || next.graphic_line != expected_graphic
            || next.detokenized != old.detokenized
            || next.text != text
        {
            return Err(Error::UnsupportedCaption);
        }
        Ok(CaptionPlan { before: self.source.clone(), after: Some(after) })
    }
}

impl CaptionPlan {
    /// Pure exact-before check. A nonempty changed buffer is returned, or
    /// None for a no-op; a real Session transaction is outside this module.
    fn apply(self, current: &str) -> Result<Option<String>, Error> {
        if current != self.before {
            return Err(Error::StaleSource);
        }
        Ok(self.after)
    }
}

fn horizontal(ch: char) -> bool {
    matches!(ch, ' ' | '\t')
}

fn trim_horizontal(text: &str) -> &str {
    text.trim_matches(horizontal)
}

fn invalid_plain(ch: char) -> bool {
    ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')
}

// Exact reversible subset of the existing Figure Designer's plain-prose
// escapes. Raw TeX markup, comments, macros and math are not caption text.
const ESCAPES: [(char, &str); 10] = [
    ('\\', "\\textbackslash{}"),
    ('~', "\\textasciitilde{}"),
    ('^', "\\textasciicircum{}"),
    ('&', "\\&"),
    ('%', "\\%"),
    ('$', "\\$"),
    ('#', "\\#"),
    ('_', "\\_"),
    ('{', "\\{"),
    ('}', "\\}"),
];

fn encode(text: &str) -> Result<String, Error> {
    if text.len() > MAX_CAPTION_BYTES {
        return Err(Error::TooLarge);
    }
    // No trimming or normalization of authored text. Existing source spaces
    // outside the editable payload remain byte-identical; ambiguous new
    // leading/trailing spaces and empty replacements are not this first slice.
    if text.is_empty() || text.trim() != text || text.chars().any(invalid_plain) {
        return Err(Error::UnsupportedCaption);
    }
    let mut encoded = String::with_capacity(text.len());
    for ch in text.chars() {
        if let Some((_, escaped)) = ESCAPES.iter().find(|(literal, _)| *literal == ch) {
            encoded.push_str(escaped);
        } else {
            encoded.push(ch);
        }
        if encoded.len() > MAX_CAPTION_BYTES {
            return Err(Error::TooLarge);
        }
    }
    Ok(encoded)
}

fn decode(raw: &str) -> Result<String, Error> {
    if raw.len() > MAX_CAPTION_BYTES {
        return Err(Error::TooLarge);
    }
    let mut rest = raw;
    let mut text = String::with_capacity(raw.len());
    while !rest.is_empty() {
        if let Some((literal, escape)) = ESCAPES.iter().find(|(_, escape)| rest.starts_with(*escape)) {
            text.push(*literal);
            rest = &rest[escape.len()..];
        } else {
            let Some(ch) = rest.chars().next() else { break };
            if invalid_plain(ch) || ESCAPES.iter().any(|(literal, _)| *literal == ch) {
                return Err(Error::UnsupportedCaption);
            }
            text.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    // The decoder never normalizes a source spelling or claims arbitrary
    // LaTeX text is reversible plain prose.
    if encode(&text)? != raw {
        return Err(Error::UnsupportedCaption);
    }
    Ok(text)
}

/// Bound potentially expensive lexical scans before constructing their
/// tokens. A degenerate file with thousands of unmatched math/environment
/// openings remains editable in Code; it is not scanned here.
fn screen_source(source: &str) -> Result<(), Error> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(Error::TooLarge);
    }
    // TeX processes ^^ before ordinary lexical analysis, including where
    // a later lexer would see a comment. Never claim ownership of such a
    // source using our byte-preserving lexical view.
    if source.contains("^^") {
        return Err(Error::AmbiguousSource);
    }
    let mut starts = 0usize;
    for marker in ["$", "\\(", "\\[", "\\begin{", "\\verb"] {
        for _ in source.match_indices(marker) {
            starts += 1;
            if starts > MAX_MARKER_STARTS {
                return Err(Error::TooLarge);
            }
        }
    }
    Ok(())
}

fn token_environment<'a>(raw: &'a str, prefix: &str) -> Option<&'a str> {
    let name = raw.strip_prefix(prefix)?.strip_suffix('}')?;
    (!name.is_empty() && name.bytes().all(|ch| ch.is_ascii_alphabetic() || ch == b'*')).then_some(name)
}

/// Fail closed for ambiguous outer lexical contexts. Well-formed ordinary
/// text and commands outside a figure are not interpreted. Known active
/// conditional/definition/catcode primitives could change even apparently
/// standalone commands, so structured captions in those documents fall
/// back to Code. This cannot certify arbitrary package/macro semantics.
fn forbidden_command(raw: &str) -> bool {
    let command = raw.strip_prefix('\\').unwrap_or(raw);
    command.starts_with("if")
        || matches!(
            command,
            "else"
                | "or"
                | "fi"
                | "unless"
                | "catcode"
                | "csname"
                | "endcsname"
                | "def"
                | "gdef"
                | "edef"
                | "xdef"
                | "let"
                | "futurelet"
                | "newcommand"
                | "renewcommand"
                | "providecommand"
                | "newenvironment"
                | "renewenvironment"
                | "newif"
                | "expandafter"
                | "aftergroup"
                | "afterassignment"
                | "scantokens"
                | "global"
                | "long"
                | "outer"
                // Explicit grouping and stream/document terminators are
                // not represented by the lexical environment/brace stack.
                | "begingroup"
                | "endgroup"
                | "bgroup"
                | "egroup"
                | "endinput"
                | "bye"
                | "stop"
                | "begin"
                | "end"
                | "("
                | ")"
                | "["
                | "]"
        )
}

/// The shared lexer intentionally hides a complete math token. That is
/// useful for locating figures but does not prove the math has no active
/// context-changing TeX primitives. Conservatively refuse suspicious raw
/// control words even if they appear inside a comment or literal; do not
/// parse or execute math, and allow ordinary known math environments.
fn suspicious_math(raw: &str) -> bool {
    const INNER_MATH: [&str; 13] =
        ["aligned", "alignedat", "gathered", "split", "array", "subarray", "matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix", "cases"];
    raw.match_indices('\\').any(|(at, _)| {
        let rest = &raw[at + 1..];
        let length = rest.bytes().take_while(|ch| ch.is_ascii_alphabetic() || *ch == b'@').count();
        let command = &rest[..length];
        if command.is_empty() || command == "iff" {
            return false;
        }
        if matches!(command, "begin" | "end") {
            let name = rest[length..].strip_prefix('{').and_then(|tag| tag.split_once('}')).map(|(name, _)| name);
            return !name.is_some_and(|name| tex_lexer::MATH_ENVIRONMENTS.contains(&name) || INNER_MATH.contains(&name));
        }
        forbidden_command(&raw[at..at + 1 + length])
    })
}

fn scan(source: &str) -> Result<Vec<Caption>, Error> {
    scan_with_graphics(source, &mut Vec::new())
}

// The same balanced document/figure context owns both checked captions and
// direct graphic lines. A candidate line cannot establish this ownership.
fn scan_with_graphics(source: &str, graphics: &mut Vec<std::ops::Range<usize>>) -> Result<Vec<Caption>, Error> {
    screen_source(source)?;
    let lexed = tex_lexer::lex(source);
    // An explicit document wrapper means source before its begin or after
    // its end is not the document body. Included files with no wrapper may
    // still offer a top-level figure.
    let wrappers = lexed
        .tokens
        .iter()
        .filter(|token| token.kind == TokenKind::EnvironmentBegin && &source[token.start..token.end] == "\\begin{document}")
        .count();
    if wrappers > 1 {
        return Err(Error::AmbiguousSource);
    }
    let mut environments = Vec::new();
    let mut depth = 0usize;
    let mut square_depth = 0usize;
    let mut captions = Vec::new();
    for token in lexed.tokens {
        let raw = &source[token.start..token.end];
        match token.kind {
            TokenKind::OpenBrace => depth += 1,
            TokenKind::CloseBrace => depth = depth.checked_sub(1).ok_or(Error::AmbiguousSource)?,
            TokenKind::Command if forbidden_command(raw) => return Err(Error::AmbiguousSource),
            TokenKind::Command if raw == "\\includegraphics" && depth == 0 && square_depth == 0 => {
                let direct = if wrappers == 0 { environments.is_empty() } else { matches!(environments.as_slice(), [("document", _, 0, 0, _)]) };
                if direct {
                    graphics.push(line_start(source, token.start)..line_end(source, token.end));
                }
            }
            TokenKind::Math(_) if suspicious_math(raw) => return Err(Error::AmbiguousSource),
            // Matched math is a separate token. A raw unmatched dollar or
            // partial delimiter cannot authorize a nested figure.
            TokenKind::Text if raw == "$" || raw == "$$" => return Err(Error::AmbiguousSource),
            // A figure inside a multi-line optional argument is not a
            // direct figure even where brace depth alone happens to be 0.
            TokenKind::Text if depth == 0 => {
                for ch in raw.chars() {
                    match ch {
                        '[' => square_depth += 1,
                        ']' => square_depth = square_depth.checked_sub(1).ok_or(Error::AmbiguousSource)?,
                        _ => (),
                    }
                }
            }
            TokenKind::EnvironmentBegin => {
                let name = token_environment(raw, "\\begin{").ok_or(Error::AmbiguousSource)?;
                if name == "document" && (!environments.is_empty() || depth != 0 || square_depth != 0) {
                    return Err(Error::AmbiguousSource);
                }
                let direct = depth == 0
                    && square_depth == 0
                    && name == "figure"
                    && if wrappers == 0 { environments.is_empty() } else { matches!(environments.as_slice(), [("document", _, 0, 0, _)]) };
                environments.push((name, token.start, depth, square_depth, direct));
            }
            TokenKind::EnvironmentEnd => {
                let name = token_environment(raw, "\\end{").ok_or(Error::AmbiguousSource)?;
                let Some((open, start, opened_depth, opened_square_depth, direct)) = environments.pop() else { return Err(Error::AmbiguousSource) };
                if open != name || opened_depth != depth || opened_square_depth != square_depth {
                    return Err(Error::AmbiguousSource);
                }
                if direct && let Some(caption) = parse_figure(source, start, token.start, token.end) {
                    if captions.len() == MAX_CAPTIONS {
                        return Err(Error::TooLarge);
                    }
                    captions.push(caption);
                }
            }
            _ => (),
        }
    }
    if depth != 0 || square_depth != 0 || !environments.is_empty() {
        return Err(Error::AmbiguousSource);
    }
    Ok(captions)
}

fn line_start(source: &str, at: usize) -> usize {
    source[..at].rfind('\n').map_or(0, |index| index + 1)
}

fn line_end(source: &str, at: usize) -> usize {
    source[at..].find('\n').map_or(source.len(), |index| at + index)
}

fn line_without_cr(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}

fn tail_is_inert(tail: &str) -> bool {
    let tail = trim_horizontal(line_without_cr(tail));
    tail.is_empty() || tail.starts_with('%')
}

fn skip_horizontal(text: &str) -> &str {
    text.trim_start_matches(horizontal)
}

/// A balanced brace group on one physical line; return its interior and
/// the suffix. The payload's own parser still validates every token.
fn group(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('{')?;
    let mut depth = 1usize;
    let mut chars = rest.char_indices();
    while let Some((at, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next()?;
            }
            '%' => return None,
            '{' => {
                depth += 1;
                if depth > 4 {
                    return None;
                }
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&rest[..at], &rest[at + 1..]));
                }
            }
            ch if invalid_plain(ch) && ch != '\t' => return None,
            _ => (),
        }
    }
    None
}

fn bracket(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('[')?;
    let end = rest.find(']')?;
    Some((&rest[..end], &rest[end + 1..]))
}

fn placement(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 5
        && value.bytes().all(|ch| matches!(ch, b'h' | b't' | b'b' | b'p' | b'!'))
        && value.bytes().all(|ch| value.bytes().filter(|candidate| *candidate == ch).count() == 1)
}

fn decimal(value: &str) -> bool {
    let mut parts = value.split('.');
    let first = parts.next().unwrap_or("");
    let second = parts.next();
    (!first.is_empty() || second.is_some_and(|part| !part.is_empty()))
        && first.bytes().all(|ch| ch.is_ascii_digit())
        && second.is_none_or(|part| !part.is_empty() && part.bytes().all(|ch| ch.is_ascii_digit()))
        && parts.next().is_none()
}

pub(crate) fn width(value: &str) -> bool {
    let Some(value) = value.strip_prefix("width=") else { return false };
    if value.len() > 32 {
        return false;
    }
    ["\\linewidth", "\\textwidth"].iter().any(|unit| value.strip_suffix(unit).is_some_and(|number| number.is_empty() || decimal(number)))
        || ["cm", "mm", "in", "pt"].iter().any(|unit| value.strip_suffix(unit).is_some_and(decimal))
}

/// Lexical identification only, not file authority. Caption editing does
/// not resolve/read the asset, and leaves this spelling exactly as written.
fn literal_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && path.split('/').all(|part| {
            !part.is_empty()
                && trim_horizontal(part) == part
                && part != "."
                && part != ".."
                && part.bytes().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b' ' | b'.' | b'_' | b'-'))
        })
}

fn graphic_kind(line: &str) -> Option<bool> {
    let rest = line.strip_prefix("\\includegraphics")?;
    let mut rest = skip_horizontal(rest);
    if rest.starts_with('[') {
        let (options, tail) = bracket(rest)?;
        if !width(options) {
            return None;
        }
        rest = skip_horizontal(tail);
    }
    let (path, tail) = group(rest)?;
    let (path, detokenized) = if let Some(inner) = path.strip_prefix("\\detokenize") {
        let (value, "") = group(inner)? else { return None };
        (value, true)
    } else {
        (path, false)
    };
    (literal_path(path) && tail_is_inert(tail)).then_some(detokenized)
}

fn graphic_line(line: &str) -> bool {
    graphic_kind(line).is_some()
}

fn label_line(line: &str) -> bool {
    line.strip_prefix("\\label").and_then(|rest| group(skip_horizontal(rest))).is_some_and(|(key, tail)| {
        !key.is_empty()
            && key.len() <= 256
            && key.bytes().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b':' | b'.' | b'_' | b'-'))
            && tail_is_inert(tail)
    })
}

fn parse_figure(source: &str, begin: usize, end_start: usize, end: usize) -> Option<Caption> {
    if end - begin > MAX_FIGURE_BYTES || !trim_horizontal(&source[line_start(source, begin)..begin]).is_empty() {
        return None;
    }
    let first_end = line_end(source, begin);
    let last_start = line_start(source, end_start);
    if first_end >= last_start || !trim_horizontal(&source[last_start..end_start]).is_empty() || !tail_is_inert(&source[end..line_end(source, end)]) {
        return None;
    }
    let mut after_begin = skip_horizontal(source[begin..first_end].strip_prefix("\\begin{figure}")?);
    if after_begin.starts_with('[') {
        let (position, tail) = bracket(after_begin)?;
        if !placement(position) {
            return None;
        }
        after_begin = tail;
    }
    if !tail_is_inert(after_begin) {
        return None;
    }

    let mut offset = first_end + 1;
    let mut graphic = None;
    let mut centering = false;
    let mut label = false;
    let mut caption = None;
    for raw in source[offset..last_start].split_inclusive('\n') {
        let physical = raw.strip_suffix('\n').unwrap_or(raw);
        let graphic_line_extent = offset..offset + physical.len();
        let line = line_without_cr(physical);
        let content = skip_horizontal(line);
        let content_offset = offset + line.len() - content.len();
        offset += raw.len();
        if tail_is_inert(content) {
            continue;
        }
        if let Some(tail) = content.strip_prefix("\\centering") {
            if centering || !tail_is_inert(tail) {
                return None;
            }
            centering = true;
        } else if content.starts_with("\\includegraphics") {
            if graphic.is_some() {
                return None;
            }
            graphic = Some((graphic_line_extent, graphic_kind(content)?));
        } else if content.starts_with("\\label") {
            if label || !label_line(content) {
                return None;
            }
            label = true;
        } else {
            let rest = content.strip_prefix("\\caption")?;
            if caption.is_some() {
                return None;
            }
            let group_text = skip_horizontal(rest);
            let (payload, tail) = group(group_text)?;
            if payload.len() > MAX_CAPTION_BYTES || !tail_is_inert(tail) {
                return None;
            }
            // Preserve existing horizontal padding outside the edited value.
            let trimmed = trim_horizontal(payload);
            let leading = payload.len() - payload.trim_start_matches(horizontal).len();
            let body_start = content_offset + content.len() - group_text.len() + 1 + leading;
            let text = decode(trimmed).ok()?;
            caption = Some((body_start..body_start + trimmed.len(), text));
        }
    }
    let (body, text) = caption?;
    let (graphic_line, detokenized) = graphic?;
    Some(Caption { figure: begin..end, graphic_line, detokenized, body, text })
}

// Production eligibility is deliberately stricter than the historical pure
// planner. In particular, a recovery lexer token is not proof of inertness.
// Reuse the tested FP4a1 lexical guards; do not interpret macro semantics.
fn runtime_context(source: &str) -> Result<(), Error> {
    use crate::tables::visual_context::{known_arguments, known_control, safe_direct_wrapper, safe_literal, safe_literal_math};

    screen_source(source)?;
    if source.bytes().filter(|byte| *byte == b'\\').count() > 2048
        || source.chars().any(|ch| ch.is_control() && !matches!(ch, '\r' | '\n' | '\t'))
        || source.match_indices('\r').any(|(at, _)| !source[at..].starts_with("\r\n"))
    {
        return Err(Error::AmbiguousSource);
    }
    let mut depth = 0usize;
    let mut square = 0usize;
    for token in &tex_lexer::lex(source).tokens {
        if usize::try_from(token.depth).ok() != Some(depth) {
            return Err(Error::AmbiguousSource);
        }
        let raw = &source[token.start..token.end];
        match token.kind {
            TokenKind::OpenBrace => depth += 1,
            TokenKind::CloseBrace => depth = depth.checked_sub(1).ok_or(Error::AmbiguousSource)?,
            TokenKind::Text => {
                for ch in raw.chars() {
                    match ch {
                        '[' if depth == 0 => square += 1,
                        ']' if depth == 0 => square = square.checked_sub(1).ok_or(Error::AmbiguousSource)?,
                        '$' | '#' => return Err(Error::AmbiguousSource),
                        _ => (),
                    }
                }
            }
            TokenKind::Verbatim if !safe_literal(source, token) => return Err(Error::AmbiguousSource),
            TokenKind::Math(_) if !safe_literal_math(raw) => return Err(Error::AmbiguousSource),
            TokenKind::Command => {
                let supported = match raw {
                    "\\includegraphics" => {
                        trim_horizontal(&source[line_start(source, token.start)..token.start]).is_empty()
                            && graphic_line(line_without_cr(&source[token.start..line_end(source, token.end)]))
                    }
                    "\\detokenize" => known_arguments(source, token.end, 1, false, false),
                    "\\linewidth" | "\\textwidth" => square > 0,
                    "\\textbackslash" | "\\textasciitilde" | "\\textasciicircum" => source[token.end..].starts_with("{}"),
                    _ => known_control(source, token),
                };
                if !supported || forbidden_command(raw) {
                    return Err(Error::AmbiguousSource);
                }
            }
            TokenKind::EnvironmentBegin | TokenKind::EnvironmentEnd => {
                let open = token.kind == TokenKind::EnvironmentBegin;
                let name = token_environment(raw, if open { "\\begin{" } else { "\\end{" }).ok_or(Error::AmbiguousSource)?;
                if depth != 0 || square != 0 {
                    return Err(Error::AmbiguousSource);
                }
                let line_tail = &source[token.end..line_end(source, token.end)];
                let own_line = trim_horizontal(&source[line_start(source, token.start)..token.start]).is_empty();
                let supported = match name {
                    // A valid figure may carry an ordinary placement and inert
                    // comments on its raw opening/closing lines.
                    "document" => own_line && tail_is_inert(line_tail),
                    "figure" | "figure*" if open => {
                        let tail = skip_horizontal(line_tail);
                        own_line
                            && if tail.starts_with('[') {
                                bracket(tail).is_some_and(|(position, rest)| placement(position) && tail_is_inert(rest))
                            } else {
                                tail_is_inert(tail)
                            }
                    }
                    "figure" | "figure*" => own_line && tail_is_inert(line_tail),
                    "table" | "table*" => safe_direct_wrapper(source, token, name),
                    "tabular" if open => known_arguments(source, token.end, 1, false, false),
                    "tabular" | "center" | "itemize" | "enumerate" | "description" | "quote" | "quotation" => own_line && tail_is_inert(line_tail),
                    _ => false,
                };
                if !supported {
                    return Err(Error::AmbiguousSource);
                }
            }
            _ => (),
        }
    }
    if depth != 0 || square != 0 {
        return Err(Error::AmbiguousSource);
    }
    Ok(())
}

fn runtime_review(source: &str) -> Result<ReviewedCaptions, Error> {
    runtime_context(source)?;
    ReviewedCaptions::new(source)
}

/// Exact source-only candidates for the application. No asset access.
pub(crate) fn runtime_captions(source: &str) -> Vec<Caption> {
    runtime_review(source).map_or_else(|_| Vec::new(), |review| review.captions().to_vec())
}

/// Exact direct source ownership for the FP4b2 prerequisite. Inert document
/// context is checked once; a figure must pass the existing simple captioned
/// figure grammar and a standalone command must be directly in the body.
pub(crate) fn runtime_asset_lines(source: &str) -> Vec<std::ops::Range<usize>> {
    if runtime_context(source).is_err() {
        return Vec::new();
    }
    let mut graphics = Vec::new();
    let Ok(captions) = scan_with_graphics(source, &mut graphics) else { return Vec::new() };
    graphics.extend(captions.into_iter().map(|caption| caption.graphic_line));
    graphics.sort_by_key(|range| (range.start, range.end));
    graphics.dedup();
    if graphics.len() > MAX_CAPTIONS {
        return Vec::new();
    }
    graphics
}

/// Validate the exact original descriptor and entire prospective pure plan.
/// Keep the stronger runtime context check on the actual output as well.
pub(crate) fn runtime_plan(source: &str, expected: &Caption, text: &str) -> Result<Option<(String, Caption)>, Error> {
    let review = runtime_review(source)?;
    if !review.captions().contains(expected) {
        return Err(Error::StaleSource);
    }
    let Some(after) = review.plan(expected.figure.start, text)?.apply(source)? else { return Ok(None) };
    let next =
        runtime_review(&after)?.captions.into_iter().find(|caption| caption.figure.start == expected.figure.start).ok_or(Error::UnsupportedFigure)?;
    Ok(Some((after, next)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str = "\\begin{figure}[htbp]\n  \\centering\n  \\includegraphics[width=\\linewidth]{\\detokenize{figures/plot_1.png}}\n  \\caption{Old}\n  \\label{fig:plot_1}\n\\end{figure}\n";

    fn one(source: &str) -> ReviewedCaptions {
        let review = ReviewedCaptions::new(source).unwrap();
        assert_eq!(review.captions().len(), 1, "{source:?}");
        review
    }

    #[test]
    fn caption_preserves_exact_utf8_crlf_and_all_other_bytes() {
        let input = format!(
            "\\documentclass{{article}}\n\\begin{{document}}\nTrước 🙂\n{}Sau\n\\end{{document}}\n",
            SIMPLE.replace("\\caption{Old}", "\\caption {  Đồ thị \\& kết quả  } % keep")
        )
        .replace('\n', "\r\n");
        let review = one(&input);
        let caption = &review.captions()[0];
        assert_eq!(caption.text, "Đồ thị & kết quả");
        assert_eq!(&input[caption.body.clone()], "Đồ thị \\& kết quả");
        let plan = review.plan(caption.figure.start, "Đo 3,5% & nhóm B (#2)").unwrap();
        let actual = plan.apply(&input).unwrap().unwrap();
        let expected = input.replacen("Đồ thị \\& kết quả", "Đo 3,5\\% \\& nhóm B (\\#2)", 1);
        assert_eq!(actual, expected);
        assert_eq!(one(&actual).captions()[0].text, "Đo 3,5% & nhóm B (#2)");
    }

    #[test]
    fn caption_plain_graphic_and_comment_lines_are_preserved() {
        let source = "% source note\n\\begin{figure} % keep placement\n  % image note\n  \\includegraphics[width=4cm]{figs/plot} % implicit extension unchanged\n  \\caption{Caption} % keep this too\n\\end{figure} % after\n";
        let review = one(source);
        let caption = &review.captions()[0];
        let edited = review.plan(caption.figure.start, "Đã sửa").unwrap().apply(source).unwrap().unwrap();
        assert_eq!(edited, source.replacen("Caption", "Đã sửa", 1));
    }

    #[test]
    fn caption_unsupported_neighbor_does_not_become_a_candidate() {
        let unsupported = SIMPLE.replace("Old", "\\emph{not plain}");
        let source = format!("{unsupported}\n{SIMPLE}");
        let review = one(&source);
        let start = unsupported.len() + 1;
        assert_eq!(review.captions()[0].figure.start, start);
        assert!(matches!(review.plan(0, "No"), Err(Error::UnsupportedFigure)));
        assert_eq!(review.plan(start, "Yes").unwrap().apply(&source).unwrap().unwrap(), format!("{unsupported}\n{}", SIMPLE.replace("Old", "Yes")));
    }

    #[test]
    fn caption_canonical_escapes_are_reversible_and_noop_is_inert() {
        let original = r"A \\ & % $ # _ { } ~ ^";
        let escaped = encode(original).unwrap();
        let source = SIMPLE.replace("Old", &escaped);
        let review = one(&source);
        assert_eq!(review.captions()[0].text, original);
        assert_eq!(review.plan(review.captions()[0].figure.start, original).unwrap().apply(&source), Ok(None));
        assert_eq!(decode(&escaped).unwrap(), original);
    }

    #[test]
    fn caption_selects_exact_figure_even_if_payload_is_duplicated() {
        let source = format!("Before\n{SIMPLE}\nMiddle\n{SIMPLE}\nAfter\n");
        let review = ReviewedCaptions::new(&source).unwrap();
        assert_eq!(review.captions().len(), 2);
        let second = review.captions()[1].figure.start;
        let result = review.plan(second, "Second").unwrap().apply(&source).unwrap().unwrap();
        assert_eq!(result, format!("Before\n{SIMPLE}\nMiddle\n{}\nAfter\n", SIMPLE.replace("Old", "Second")));
        assert!(matches!(review.plan(second + 1, "Wrong"), Err(Error::UnsupportedFigure)));
    }

    #[test]
    fn caption_refuses_stale_full_snapshot_even_when_target_bytes_match() {
        let review = one(SIMPLE);
        let start = review.captions()[0].figure.start;
        let changed_elsewhere = format!("{SIMPLE}% external edit\n");
        assert_eq!(review.plan(start, "New").unwrap().apply(&changed_elsewhere), Err(Error::StaleSource));
        assert_eq!(review.plan(start, "Old").unwrap().apply(&changed_elsewhere), Err(Error::StaleSource));
        assert_eq!(review.plan(start, "New").unwrap().apply(&SIMPLE.replace("Old", "Other")), Err(Error::StaleSource));
    }

    #[test]
    fn caption_rejects_inline_multiline_optional_duplicate_and_complex_figures() {
        for source in [
            SIMPLE.replace("\\begin{figure}", "\\begin{figure*}").replace("\\end{figure}", "\\end{figure*}"),
            SIMPLE.replace("\\caption{Old}", "\\caption[Short]{Old}"),
            SIMPLE.replace("\\caption{Old}", "\\caption*{Old}"),
            SIMPLE.replace("Old", "two\nlines"),
            SIMPLE.replace("Old", "nested {text}"),
            SIMPLE.replace("Old", "\\textbf{markup}"),
            SIMPLE.replace("Old", ""),
            SIMPLE.replace("Old", "% comment"),
            SIMPLE.replace("\\caption{Old}", "\\caption{Old} \\label{fig:second}"),
            SIMPLE.replace("\\caption{Old}", "\\caption{Old}\n\\caption{Second}"),
            SIMPLE.replace("\\centering", "\\begin{subfigure}\n\\end{subfigure}"),
            SIMPLE.replace("\\centering", "\\unknown"),
            SIMPLE.replace("\\centering", "\\includegraphics{second.png}"),
            SIMPLE.replace("\\centering", "\\caption{Extra}"),
            SIMPLE.replace("[htbp]", "[H]"),
            SIMPLE.replace("[width=\\linewidth]", "[trim=0 1 2 3]"),
            SIMPLE.replace("\\detokenize{figures/plot_1.png}", "\\detokenize{figures/plot_1.png}suffix"),
            SIMPLE.replace("figures/plot_1.png", "../plot.png"),
            SIMPLE.replace("figures/plot_1.png", "\\asset"),
        ] {
            let result = scan(&source);
            assert!(result.is_err() || result.unwrap().is_empty(), "{source:?}");
        }
    }

    #[test]
    fn caption_ignores_hidden_or_nested_figures_and_bad_outer_context() {
        let valid = SIMPLE.to_owned();
        assert!(scan(&SIMPLE.lines().map(|line| format!("% {line}\n")).collect::<String>()).unwrap().is_empty());
        assert!(scan(&format!("\\begin{{verbatim}}\n{valid}\\end{{verbatim}}\n")).unwrap().is_empty());
        assert!(scan(&format!("\\begin{{minted}}{{tex}}\n{valid}\\end{{minted}}\n")).unwrap().is_empty());
        assert!(scan(&format!("\\begin{{quote}}\n{valid}\\end{{quote}}\n")).unwrap().is_empty());
        assert!(scan(&format!("\\section[\n{valid}]{{Title}}")).unwrap().is_empty());
        for source in [
            format!("\\newcommand{{\\fig}}{{\n{valid}}}"),
            format!("\\iffalse\n{valid}\\fi"),
            format!("\\catcode`\\%=12\n{valid}"),
            format!("$\n{valid}"),
            format!("\\[\n{valid}"),
            format!("{{\n{valid}"),
            format!("\\begin{{quote}}\n{valid}\\end{{document}}"),
            SIMPLE.replace("\\end{figure}", "\\end{table}"),
            SIMPLE.replace("\\end{figure}", ""),
        ] {
            assert!(scan(&source).is_err(), "{source:?}");
        }
    }

    #[test]
    fn caption_refuses_explicit_groups_terminators_and_tex_preprocessing() {
        for source in [
            format!("\\endinput\n{SIMPLE}"),
            format!("\\bye\n{SIMPLE}"),
            format!("\\stop\n{SIMPLE}"),
            format!("\\begingroup\n{SIMPLE}\\endgroup"),
            format!("\\bgroup\n{SIMPLE}\\egroup"),
            format!("^^5ciffalse\n{SIMPLE}\\fi"),
            // Both controls are hidden from the byte-level lexer, not just
            // the opening conditional; no visible fi can trigger its guard.
            format!("^^5ciffalse\n{SIMPLE}^^5cfi"),
            format!("% even a raw ^^ sequence in comments is outside scope\n{SIMPLE}"),
        ] {
            assert_eq!(scan(&source), Err(Error::AmbiguousSource), "{source:?}");
        }
        // Plain carets typed into the caption field are escaped, not raw TeX
        // preprocessing sequences, and remain reversible.
        let review = one(SIMPLE);
        let next = review.plan(0, "Exponent ^^ marks").unwrap().apply(SIMPLE).unwrap().unwrap();
        assert!(!next.contains("^^"));
        assert_eq!(one(&next).captions()[0].text, "Exponent ^^ marks");
    }

    #[test]
    fn caption_refuses_suspicious_raw_math_context_but_allows_ordinary_math() {
        let valid_math = format!("$x \\iff y$\n\\[ \\frac{{a}}{{b}} \\]\n\\begin{{align}} a &= b \\end{{align}}\n{SIMPLE}");
        assert_eq!(one(&valid_math).captions()[0].text, "Old");
        for math in [
            r"$\def\foo{a} x$",
            r"$\gdef\foo{a} x$",
            r"$\begingroup x \endgroup$",
            r"$\bgroup x \egroup$",
            r"$\endinput$",
            r"$\iffalse x \fi$",
            r"$\end{document}$",
            r"$\end {document}$",
            r"$\begin{figure} x \end{figure}$",
        ] {
            let source = format!("{math}\n{SIMPLE}");
            assert_eq!(scan(&source), Err(Error::AmbiguousSource), "{source:?}");
        }
    }

    #[test]
    fn caption_only_document_body_when_wrapper_present() {
        let source = format!("{SIMPLE}\n\\begin{{document}}\n{SIMPLE}\\end{{document}}\n{SIMPLE}");
        let review = one(&source);
        let start = source.find("\\begin{document}").unwrap() + "\\begin{document}\n".len();
        assert_eq!(review.captions()[0].figure.start, start);
        assert!(matches!(review.plan(0, "Outside"), Err(Error::UnsupportedFigure)));
        let after_document = source.rfind("\\begin{figure}").unwrap();
        assert!(matches!(review.plan(after_document, "Outside"), Err(Error::UnsupportedFigure)));
        assert_eq!(scan(&format!("\\begin{{document}}\n\\end{{document}}\n{SIMPLE}")), Ok(vec![]));
        assert_eq!(
            scan(&format!("\\begin{{document}}\n\\end{{document}}\n\\begin{{document}}\n{SIMPLE}\\end{{document}}")),
            Err(Error::AmbiguousSource)
        );
    }

    #[test]
    fn caption_only_allowed_input_and_scan_budgets() {
        let review = one(SIMPLE);
        for bad in ["", " leading", "trailing ", "new\nline", "new\rline", "line\u{2028}break", "bad\0"] {
            assert!(review.plan(0, bad).is_err(), "{bad:?}");
        }
        assert!(review.plan(0, &"a".repeat(MAX_CAPTION_BYTES)).is_ok());
        assert!(matches!(review.plan(0, &"a".repeat(MAX_CAPTION_BYTES + 1)), Err(Error::TooLarge)));
        assert!(matches!(review.plan(0, &"\\%".repeat(MAX_CAPTION_BYTES / 2)), Err(Error::TooLarge)));
        let oversized = SIMPLE.replace("Old", &"z".repeat(MAX_CAPTION_BYTES + 1));
        assert!(scan(&oversized).unwrap().is_empty());
        assert_eq!(scan(&"a".repeat(MAX_SOURCE_BYTES + 1)), Err(Error::TooLarge));
        assert_eq!(scan(&"$".repeat(MAX_MARKER_STARTS + 1)), Err(Error::TooLarge));
    }

    #[test]
    fn visual_caption_runtime_exact_graphic_line_and_prospective_scope() {
        let first = SIMPLE.replace("Old", "Tiếng Việt").replace("\n", "\r\n");
        let second = "\\begin{figure}\r\n  \\caption{Tiếng Việt}\r\n  \\includegraphics{figures/plot_1.png} % untouched\r\n\\end{figure}\r\n";
        let source = format!("Mở đầu\r\n{first}{second}");
        let candidates = runtime_captions(&source);
        assert_eq!(candidates.len(), 2);
        assert!(source[candidates[0].graphic_line.clone()].ends_with('\r'));
        assert!(source[candidates[1].graphic_line.clone()].contains("% untouched"));
        let (after, next) = runtime_plan(&source, &candidates[1], "Đo 3% & #200").unwrap().unwrap();
        let original = &candidates[1];
        // The old payload occupies 14 UTF-8 bytes; the new escaped payload 16.
        // Prove the exact two-byte shift, not merely a changed range.
        let encoded = r"Đo 3\% \& \#200";
        assert_eq!(original.body.len(), 14);
        assert_eq!(encoded.len(), 16);
        assert_eq!(after, format!("{}{}{}", &source[..original.body.start], encoded, &source[original.body.end..]));
        assert_eq!(&after[next.graphic_line.clone()], &source[original.graphic_line.clone()]);
        assert_eq!(next.graphic_line, original.graphic_line.start + 2..original.graphic_line.end + 2);
        assert_eq!(next.text, "Đo 3% & #200");
        assert!(runtime_plan(&source, &next, "stale").is_err());
        assert!(runtime_plan(&source, &candidates[1], "Tiếng Việt").unwrap().is_none());
        assert!(runtime_plan(&source, &candidates[1], " leading").is_err());
    }

    #[test]
    fn visual_caption_runtime_refuses_ambiguous_neighbors_before_control_is_shown() {
        for prefix in [
            "\\verb|unclosed",
            "\\verbatim|prefix|",
            "\\verb*aXa",
            "\\begin{verbatim}\ntext \\end{verbatim}",
            "\\begin{lstlisting}[escapeinside=xx]\ntext\n\\end{lstlisting}",
            "\\begin{verbatim}\ntext",
            "$x{$",
            "$\\gdef\\x{}$",
            "\\documentclass",
            "\\unknown",
            "\\section[",
            "\\begin{document} trailing",
        ] {
            assert!(runtime_captions(&format!("{prefix}\n{SIMPLE}")).is_empty(), "{prefix:?}");
        }
        let inert = format!("\\verb|literal|\n$1+2$\n\\begin{{verbatim}}\ntext\n\\end{{verbatim}}\n{SIMPLE}");
        assert_eq!(runtime_captions(&inert).len(), 1);
        let doc = format!("\\documentclass{{article}}\n\\begin{{document}} % body\n{SIMPLE}\\end{{document}}\n");
        assert_eq!(runtime_captions(&doc).len(), 1);
    }

    #[test]
    fn caption_input_markup_is_literal_escaped_not_executable_tex() {
        let input = r"\end{figure} % \input{x}";
        let review = one(SIMPLE);
        let after = review.plan(0, input).unwrap().apply(SIMPLE).unwrap().unwrap();
        assert_eq!(one(&after).captions()[0].text, input);
        assert_eq!(after.matches("\\end{figure}").count(), 1);
        assert_eq!(after.matches("\\input{x}").count(), 0);
        assert!(after.contains("\\textbackslash{}end\\{figure\\} \\% \\textbackslash{}input\\{x\\}"));
    }
}
