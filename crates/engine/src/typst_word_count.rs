//! Bounded literal Typst markup statistics, not a compiler or evaluator.
//! Distinguish markup smart quotes from code/math strings, and retain only
//! explicitly supported literal content blocks. Raw characters/lines are
//! still calculated by the existing document.stats contract.

use crate::preflight::{typst_identifier_continue as ident_continue, typst_label_character as label_character};
use crate::word_count::{SectionSourceCounts, SectionSourceReport, SectionTracker};

const MAX_DEPTH: usize = 32;

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct TypstStats {
    pub words: usize,
    pub headers: usize,
    pub math_inline: usize,
    pub math_display: usize,
}

fn next_char(text: &str, i: usize) -> usize {
    i + text[i..].chars().next().map_or(0, char::len_utf8)
}

/// Escaped punctuation (or a Unicode escape) does not start a real markup
/// token. No evaluation of hexadecimal escapes.
fn escape_end(text: &str, i: usize) -> usize {
    if text[i..].starts_with("\\u{") {
        let start = i + 3;
        let count = text[start..].bytes().take(7).take_while(u8::is_ascii_hexdigit).count();
        if count > 0 && count <= 6 && text.as_bytes().get(start + count) == Some(&b'}') {
            return start + count + 1;
        }
    }
    next_char(text, i + 1)
}

/// Shared mode-independent comments/raw spans and code/math strings.
fn opaque_end(text: &str, i: usize, code: bool) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes[i] {
        b'/' if bytes.get(i + 1) == Some(&b'/') => Some(text[i..].find('\n').map_or(text.len(), |offset| i + offset)),
        b'/' if bytes.get(i + 1) == Some(&b'*') => {
            let mut depth = 1usize;
            let mut j = i + 2;
            while j < bytes.len() && depth > 0 {
                if bytes[j..].starts_with(b"/*") {
                    depth += 1;
                    j += 2;
                } else if bytes[j..].starts_with(b"*/") {
                    depth -= 1;
                    j += 2;
                } else {
                    j += 1;
                }
            }
            Some(j)
        }
        b'`' => {
            let ticks = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            let mut j = i + ticks;
            while j < bytes.len() {
                if bytes[j] == b'`' {
                    let count = bytes[j..].iter().take_while(|&&b| b == b'`').count();
                    j += count;
                    if count >= ticks {
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            Some(j)
        }
        b'"' if code => {
            let mut j = i + 1;
            while j < bytes.len() {
                if bytes[j] == b'\\' {
                    j = escape_end(text, j);
                } else if bytes[j] == b'"' {
                    return Some(j + 1);
                } else {
                    j = next_char(text, j);
                }
            }
            Some(j)
        }
        _ => None,
    }
}

fn label_end(text: &str, i: usize) -> Option<usize> {
    let start = i + 1;
    let first = text[start..].chars().next()?;
    if !ident_continue(first) {
        return None;
    }
    let end = text[start..].char_indices().find(|&(_, c)| !label_character(c)).map_or(text.len(), |(j, _)| start + j);
    match text.as_bytes()[i] {
        b'<' if text.as_bytes().get(end) == Some(&b'>') => Some(end + 1),
        b'@' => Some(end),
        _ => None,
    }
}

fn autolink_end(text: &str, i: usize) -> Option<usize> {
    if text[i..].starts_with("https://") || text[i..].starts_with("http://") {
        Some(text[i..].find(|ch: char| ch.is_whitespace() || ch == ']').map_or(text.len(), |j| i + j))
    } else {
        None
    }
}

fn closing(byte: u8) -> Option<u8> {
    match byte {
        b'(' => Some(b')'),
        b'{' => Some(b'}'),
        b'[' => Some(b']'),
        _ => None,
    }
}

fn known_prose_wrapper(name: &str) -> bool {
    matches!(
        name,
        "emph"
            | "strong"
            | "underline"
            | "strike"
            | "highlight"
            | "smallcaps"
            | "lower"
            | "upper"
            | "text"
            | "link"
            | "footnote"
            | "heading"
            | "title"
            | "quote"
            | "sub"
            | "super"
            | "par"
            | "block"
            | "box"
            | "align"
    )
}

fn statement(name: &str) -> bool {
    matches!(name, "let" | "set" | "show" | "if" | "for" | "while" | "import" | "include" | "context" | "return" | "break" | "continue")
}

/// Complete literal code/content groups only. Markup groups have smart
/// quotes and ordinary parentheses/braces; code groups have opaque strings
/// and balanced delimiters. A malformed/deep region is not guessed.
fn group_end(text: &str, start: usize, depth: usize) -> Option<usize> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let bytes = text.as_bytes();
    let close = closing(*bytes.get(start)?)?;
    let code = close != b']';
    let mut i = start + 1;
    while i < bytes.len() {
        if !code && let Some(end) = autolink_end(text, i) {
            i = end;
            continue;
        }
        if let Some(end) = opaque_end(text, i, code) {
            i = end;
            continue;
        }
        if bytes[i] == b'\\' {
            i = escape_end(text, i);
        } else if bytes[i] == b'$' {
            i = math_end(text, i, depth + 1)?;
        } else if !code && bytes[i] == b'#' {
            i = code_span(text, i, depth + 1).end;
        } else if bytes[i] == close {
            return Some(i + 1);
        } else if (code && closing(bytes[i]).is_some()) || (!code && bytes[i] == b'[') {
            i = group_end(text, i, depth + 1)?;
        } else if code && matches!(bytes[i], b')' | b']' | b'}') {
            return None;
        } else {
            i = next_char(text, i);
        }
    }
    None
}

fn math_end(text: &str, start: usize, depth: usize) -> Option<usize> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let bytes = text.as_bytes();
    let mut i = start + 1;
    while i < bytes.len() {
        if let Some(end) = opaque_end(text, i, true) {
            i = end;
        } else if bytes[i] == b'\\' {
            i = escape_end(text, i);
        } else if bytes[i] == b'#' {
            i = code_span(text, i, depth + 1).end;
        } else if bytes[i] == b'$' {
            return Some(i + 1);
        } else {
            i = next_char(text, i);
        }
    }
    None
}

struct CodeSpan {
    end: usize,
    /// Only one explicitly supported adjacent content body is retained.
    prose: Option<(usize, usize)>,
    heading: bool,
}

fn code_span(text: &str, hash: usize, depth: usize) -> CodeSpan {
    let bytes = text.as_bytes();
    let hidden = |end| CodeSpan { end, prose: None, heading: false };
    if depth >= MAX_DEPTH {
        return hidden(text.len());
    }
    let start = hash + 1;
    if start >= bytes.len() {
        return hidden(start);
    }
    if let Some(end) = opaque_end(text, start, true) {
        return hidden(end);
    }
    if bytes[start] == b'[' {
        let Some(end) = group_end(text, start, depth + 1) else { return hidden(text.len()) };
        return CodeSpan { end, prose: Some((start + 1, end - 1)), heading: false };
    }
    if closing(bytes[start]).is_some() {
        return hidden(group_end(text, start, depth + 1).unwrap_or(text.len()));
    }
    if bytes[start] == b'<' {
        return hidden(label_end(text, start).unwrap_or(start));
    }
    let mut i = start;
    for ch in text[start..].chars() {
        if !ident_continue(ch) && ch != '.' {
            break;
        }
        i += ch.len_utf8();
    }
    let name = &text[start..i];
    if statement(name) {
        // Statements can end at a newline or explicit semicolon, unless
        // a literal grouped expression/string crosses that boundary.
        while i < bytes.len() && !matches!(bytes[i], b'\n' | b';' | b']') {
            if let Some(end) = opaque_end(text, i, true) {
                i = end;
            } else if closing(bytes[i]).is_some() {
                i = group_end(text, i, depth + 1).unwrap_or(text.len());
            } else if bytes[i] == b'$' {
                i = math_end(text, i, depth + 1).unwrap_or(text.len());
            } else {
                i = next_char(text, i);
            }
        }
        return hidden(i + usize::from(bytes.get(i) == Some(&b';')));
    }
    let mut prose = None;
    let mut groups = 0;
    while bytes.get(i).and_then(|&b| closing(b)).is_some() {
        let Some(end) = group_end(text, i, depth + 1) else { return hidden(text.len()) };
        // Literal trailing content for known functions, not arbitrary code
        // arguments (even if those contain strings or content).
        if bytes[i] == b'[' && prose.is_none() && known_prose_wrapper(name) && groups <= 1 {
            prose = Some((i + 1, end - 1));
        }
        i = end;
        groups += 1;
    }
    // A numeric or identifier expression and all adjacent arguments are
    // metadata. A dangling/invalid hash advances without eating markup.
    CodeSpan { end: i.max(start), prose, heading: name == "heading" && prose.is_some() }
}

/// A source-title snippet, not a rendered heading: stop at the physical
/// line end or a real trailing markup comment; URLs, raw spans and code
/// strings do not turn // into a markup comment.
fn heading_source_title(text: &str, start: usize) -> &str {
    let line_end = text[start..].find('\n').map_or(text.len(), |offset| start + offset);
    let bytes = text.as_bytes();
    let mut i = start;
    while i < line_end {
        if bytes[i..].starts_with(b"//") {
            return &text[start..i];
        }
        i = if let Some(end) = autolink_end(text, i).or_else(|| opaque_end(text, i, false)) {
            end
        } else {
            match bytes[i] {
                b'\\' => escape_end(text, i),
                b'#' => code_span(text, i, 1).end,
                b'$' => math_end(text, i, 1).unwrap_or(text.len()),
                _ => next_char(text, i),
            }
        };
    }
    &text[start..line_end]
}

struct SectionScan<'a, 'b> {
    original: &'a str,
    base: usize,
    tracker: &'b mut SectionTracker,
}

fn scan_markup(text: &str, stats: &mut TypstStats, depth: usize, mut sections: Option<SectionScan<'_, '_>>) {
    if depth >= MAX_DEPTH {
        return;
    }
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut in_word = false;
    let mut line_start = true;
    while i < bytes.len() {
        if let Some(end) = opaque_end(text, i, false) {
            i = end;
            in_word = false;
            continue;
        }
        let Some(ch) = text[i..].chars().next() else { break };
        if ch == '\n' {
            line_start = true;
            in_word = false;
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            in_word = false;
            i += ch.len_utf8();
            continue;
        }
        if line_start && ch == '=' {
            let end = i + bytes[i..].iter().take_while(|&&b| b == b'=').count();
            if text[end..].chars().next().is_some_and(|ch| ch.is_whitespace() && ch != '\n') {
                stats.headers += 1;
                if let Some(scan) = sections.as_mut() {
                    let level = u8::try_from(end - i).ok();
                    scan.tracker.heading(scan.original, scan.base + i, level, heading_source_title(text, end));
                }
                i = end;
                line_start = false;
                continue;
            }
        }
        if line_start && ch.is_ascii_digit() {
            let end = i + bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
            if bytes.get(end) == Some(&b'.') && text[end + 1..].chars().next().is_some_and(|ch| ch.is_whitespace() && ch != '\n') {
                i = end + 1;
                line_start = false;
                continue;
            }
        }
        line_start = false;
        match ch {
            '\\' => {
                // Escaped punctuation doesn't split an existing word. No
                // codepoint synthesis; skip the literal escape syntax.
                i = escape_end(text, i);
            }
            '#' => {
                let span = code_span(text, i, depth + 1);
                if let Some((start, end)) = span.prose {
                    stats.headers += usize::from(span.heading);
                    if span.heading
                        && let Some(scan) = sections.as_mut()
                    {
                        // Explicit #heading may use evaluated level options;
                        // never guess a computed level in the source report.
                        scan.tracker.heading(scan.original, scan.base + i, None, &text[start..end]);
                    }
                    let child =
                        sections.as_mut().map(|scan| SectionScan { original: scan.original, base: scan.base + start, tracker: &mut *scan.tracker });
                    scan_markup(&text[start..end], stats, depth + 1, child);
                }
                i = span.end;
                in_word = false;
            }
            '$' => {
                let Some(end) = math_end(text, i, depth + 1) else { break };
                let body = &text[i + 1..end - 1];
                if !body.trim().is_empty() {
                    let display = body.starts_with(char::is_whitespace) && body.ends_with(char::is_whitespace);
                    if display {
                        stats.math_display += 1;
                    } else {
                        stats.math_inline += 1;
                    }
                    if let Some(scan) = sections.as_mut() {
                        scan.tracker.math(display);
                    }
                }
                i = end;
                in_word = false;
            }
            '@' | '<' => {
                let Some(end) = label_end(text, i) else {
                    i += 1;
                    continue;
                };
                i = end;
                // A reference's explicit supplement is metadata, not
                // independently rendered literal prose in this estimate.
                if ch == '@' && bytes.get(i) == Some(&b'[') {
                    i = group_end(text, i, depth + 1).unwrap_or(text.len());
                }
                in_word = false;
            }
            'h' if text[i..].starts_with("https://") || text[i..].starts_with("http://") => {
                // Markup autolinks are literal visible tokens, unlike URLs
                // inside code strings. Do not mistake their // for comments.
                let Some(end) = autolink_end(text, i) else { break };
                if !in_word {
                    stats.words += 1;
                    if let Some(scan) = sections.as_mut() {
                        scan.tracker.word();
                    }
                }
                i = end;
                in_word = true;
            }
            '~' | '[' | ']' => {
                in_word = false;
                i += 1;
            }
            _ => {
                if ch.is_alphanumeric() && !in_word {
                    stats.words += 1;
                    if let Some(scan) = sections.as_mut() {
                        scan.tracker.word();
                    }
                    in_word = true;
                }
                i += ch.len_utf8();
            }
        }
    }
}

pub(crate) fn typst_stats(text: &str) -> TypstStats {
    let mut stats = TypstStats::default();
    scan_markup(text, &mut stats, 0, None);
    stats
}

pub(crate) fn typst_section_report(text: &str, file: String) -> SectionSourceReport {
    let mut tracker = SectionTracker::new();
    let mut stats = TypstStats::default();
    scan_markup(text, &mut stats, 0, Some(SectionScan { original: text, base: 0, tracker: &mut tracker }));
    tracker.finish_source(text);
    tracker.into_report(
        file,
        SectionSourceCounts {
            words: stats.words as u64,
            headers: stats.headers as u64,
            math_inline: stats.math_inline as u64,
            math_display: stats.math_display as u64,
        },
    )
}

/// Direct literal top-level markup includes for a project source estimate;
/// imports, nested/evaluated code, comments, raw and math are not rendered
/// source-graph edges. This is separate from submission preflight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TypstSourceInclude {
    Literal { line: u32, path: String },
    Unsupported { line: u32 },
}

pub(crate) fn typst_source_includes(text: &str, limit: usize) -> (Vec<TypstSourceInclude>, bool) {
    let mut records = Vec::new();
    let mut line = 1u32;
    let mut i = 0;
    let bytes = text.as_bytes();
    let newlines = |start, end| bytes[start..end].iter().filter(|&&b| b == b'\n').count() as u32;
    while i < bytes.len() {
        let next = if let Some(end) = autolink_end(text, i).or_else(|| opaque_end(text, i, false)) {
            end
        } else {
            match bytes[i] {
                b'\\' => escape_end(text, i),
                b'$' => math_end(text, i, 1).unwrap_or(text.len()),
                b'@' => {
                    let end = label_end(text, i).unwrap_or(i + 1);
                    if bytes.get(end) == Some(&b'[') { group_end(text, end, 1).unwrap_or(text.len()) } else { end }
                }
                b'#' => {
                    let include =
                        text[i..].strip_prefix("#include").is_some_and(|rest| !rest.chars().next().is_some_and(|ch| ident_continue(ch) || ch == '.'));
                    if include {
                        if records.len() >= limit {
                            return (records, true);
                        }
                        let record = match crate::preflight::typst_literal_include_at(text, i) {
                            Some(path) => TypstSourceInclude::Literal { line: line + newlines(i, path.start), path: text[path].to_owned() },
                            None => TypstSourceInclude::Unsupported { line },
                        };
                        records.push(record);
                    }
                    // Do not follow includes inside known content wrappers,
                    // unknown calls, arbitrary code or a literal code string.
                    code_span(text, i, 1).end
                }
                _ => next_char(text, i),
            }
        };
        line += newlines(i, next);
        i = next;
    }
    (records, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum_sections(report: &SectionSourceReport) -> SectionSourceCounts {
        report.sections.iter().fold(SectionSourceCounts::default(), |mut total, row| {
            total.words += row.counts.words;
            total.headers += row.counts.headers;
            total.math_inline += row.counts.math_inline;
            total.math_display += row.counts.math_display;
            total
        })
    }

    #[test]
    fn typst_sections_preserve_flat_literal_ranges_and_existing_markup_stats() {
        use crate::word_count::SectionSourceKind;
        let source = r#"Intro prose. $x$
/* = fake heading $hidden$ */
= First heading // ignored
Alpha beta gamma. $ display $
== Nested title
Delta epsilon. @hidden
#heading(level: computed)[Final]
Last. $y$
"#;
        let report = typst_section_report(source, "main.typ".into());
        let stats = typst_stats(source);
        assert_eq!(
            report.totals,
            SectionSourceCounts {
                words: stats.words as u64,
                headers: stats.headers as u64,
                math_inline: stats.math_inline as u64,
                math_display: stats.math_display as u64,
            }
        );
        assert_eq!(sum_sections(&report), report.totals);
        assert_eq!(report.totals, SectionSourceCounts { words: 13, headers: 3, math_inline: 2, math_display: 1 });
        let rows = &report.sections;
        assert_eq!(rows.len(), 4);
        assert_eq!((rows[0].kind, rows[0].counts.words), (SectionSourceKind::BeforeFirstHeading, 2));
        assert_eq!(
            (rows[1].title.as_deref(), rows[1].level, rows[1].start_line, rows[1].end_line, rows[1].counts.words),
            (Some("First heading"), Some(1), 3, 4, 5)
        );
        assert_eq!((rows[2].title.as_deref(), rows[2].level, rows[2].counts.words), (Some("Nested title"), Some(2), 4));
        assert_eq!((rows[3].title.as_deref(), rows[3].level, rows[3].counts.words, rows[3].counts.math_inline), (Some("Final"), None, 2, 1));
        assert!(rows.windows(2).all(|pair| pair[0].end_byte == pair[1].start_byte));
        assert_eq!(rows[0].start_byte, 0);
        assert_eq!(rows.last().unwrap().end_byte, source.len());
        // Recursive supported source content retains absolute offsets, while
        // unknown code and comments do not create phantom headings.
        let nested = r#"Before
#emph[
= Tiếng Việt
Words here
#heading(level: unknown)[Nested]
End.
]
#let x = [= Hidden]
"#;
        let report = typst_section_report(nested, "nested.typ".into());
        assert_eq!(report.totals, SectionSourceCounts { words: 7, headers: 2, math_inline: 0, math_display: 0 });
        assert_eq!(sum_sections(&report), report.totals);
        assert_eq!(report.sections[1].start_byte, nested.find("= Tiếng").unwrap());
        assert_eq!(report.sections[2].start_byte, nested.find("#heading").unwrap());
        assert!(report.sections.iter().all(|row| nested.is_char_boundary(row.start_byte) && nested.is_char_boundary(row.end_byte)));
    }

    #[test]
    fn typst_sections_share_detail_and_title_bounds_without_dropping_counts() {
        use crate::word_count::SectionSourceKind;
        let source = format!("= {}\n{}", "ț".repeat(170), "= Title\nbody $x$\n".repeat(514));
        let report = typst_section_report(&source, "main.typ".into());
        assert_eq!(report.section_detail_limit, 512);
        assert_eq!(report.title_character_limit, 160);
        assert_eq!(report.sections.len(), 514);
        assert_eq!(report.additional_sections, 3);
        assert_eq!(report.sections[0].start_byte, report.sections[0].end_byte);
        assert!(report.sections[1].title_truncated);
        assert_eq!(report.sections[1].title.as_ref().unwrap().chars().count(), 160);
        let tail = report.sections.last().unwrap();
        assert_eq!(tail.kind, SectionSourceKind::RemainingHeadings);
        assert_eq!((tail.counts.words, tail.counts.headers, tail.counts.math_inline), (6, 3, 3));
        assert_eq!(sum_sections(&report), report.totals);
        let stats = typst_stats(&source);
        assert_eq!(
            (report.totals.words, report.totals.headers, report.totals.math_inline),
            (stats.words as u64, stats.headers as u64, stats.math_inline as u64)
        );
    }

    #[test]
    fn direct_include_graph_collection_is_mode_aware_exact_and_bounded() {
        let source = r#"#import "ignored.typ": *
#let nested = [#include "hidden.typ"]
#unknown("literal #include ignored")[#include "nested.typ"]
#emph[#include "also-nested.typ"]
`#include "raw.typ"`
/* #include "comment.typ" /* nested */ */
$#text("hidden #include")$
\#include "escaped.typ"
#include_more "not-include.typ"
"smart quote #include "visible.typ"; after"
#include /* trivia */ "one.typ"
#include dynamic
#include "a.typ" + "b.typ"
#include "@preview/example:1.0.0"
"#;
        let records = [
            TypstSourceInclude::Literal { line: 10, path: "visible.typ".into() },
            TypstSourceInclude::Literal { line: 11, path: "one.typ".into() },
            TypstSourceInclude::Unsupported { line: 12 },
            TypstSourceInclude::Unsupported { line: 13 },
            TypstSourceInclude::Literal { line: 14, path: "@preview/example:1.0.0".into() },
        ];
        assert_eq!(typst_source_includes(source, 5), (records.to_vec(), false));
        assert_eq!(typst_source_includes(source, 2), (records[..2].to_vec(), true));
        assert_eq!(typst_source_includes(source, 0), (vec![], true));
        assert_eq!(typst_source_includes("#import \"nothing.typ\": *", 0), (vec![], false));
    }

    #[test]
    fn command_metadata_nested_comments_raw_and_references_are_not_prose() {
        let source = r#"#set page(width: 100pt)
#let url = "https://example.invalid/path" // hidden comment
#let body = [hidden words]
#import "library.typ": stuff
#cite(<citation>)
#ref(<label>)
#figure(image("asset.png"), caption: [hidden text])
#unknown("opaque string")[opaque unknown words]
`raw text`
```python
= fake heading
$fake$
```
@citation <label>
/* hidden
/* nested */
= fake title $z$
*/
"#;
        assert_eq!(typst_stats(source), TypstStats::default());
    }

    #[test]
    fn counts_literal_markup_smart_quotes_known_content_and_multiline_math() {
        let source = r#"#set page(width: 100pt)
#let url = "https://example.invalid/path" // hidden comment
= Tiếng Việt
Visible "quoted words" and #emph[more words].
$ x + y $
$x$
`not prose`
@citation <label>
/* hidden
fake = title $z$
*/
"#;
        assert_eq!(typst_stats(source), TypstStats { words: 8, headers: 1, math_inline: 1, math_display: 1 });
        let source = r#"= First title
#heading(level: 2)[Nested heading]
#text(fill: red)[A #strong["quoted phrase"]]
#link("https://example.invalid")[click here]
#[direct content]
#let example = [hidden]; Actual sentence.
#emph[https://example.invalid/path next]
1. First entry
2. Second entry
Escaped \#ad \$100 \@key \u{1f600}
$ x
+ y $
$a "price $ hidden" + b$
$ x$
/* nested /* hidden */ $z$ */
"#;
        assert_eq!(typst_stats(source), TypstStats { words: 23, headers: 2, math_inline: 2, math_display: 1 });
    }

    #[test]
    fn malformed_deep_and_unicode_input_remains_bounded_and_conservative() {
        assert_eq!(typst_stats("Tiếng Việt co-author cafe\u{301}.").words, 4);
        assert_eq!(typst_stats("before #let a = \"unterminated").words, 1);
        assert_eq!(typst_stats("before $unterminated").words, 1);
        assert_eq!(typst_stats("before #emph[unterminated").words, 1);
        assert_eq!(typst_stats(&format!("before {}hidden{}", "#emph[".repeat(MAX_DEPTH + 2), "]".repeat(MAX_DEPTH + 2))).words, 1);
        assert_eq!(typst_stats("visible \\").words, 1);
    }
}
