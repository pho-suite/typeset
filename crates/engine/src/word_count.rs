//! Conservative LaTeX source statistics. We count literal prose, not TeX
//! expansion or a rendered document. Keep this separate from the legacy
//! character/line fields and from Typst's existing statistics.

use crate::preflight::literal_group;
use crate::tex_lexer::{MathKind, TokenKind, lex, mask_spans, visible_text};
use serde::{Deserialize, Serialize};
use std::ops::Range;

const MAX_ARGUMENT_BYTES: usize = 16 * 1024;
const MAX_SKIPPED_GROUPS: usize = 8;

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct LatexStats {
    pub words: usize,
    pub headers: usize,
    pub math_inline: usize,
    pub math_display: usize,
}

const SECTION_DETAIL_LIMIT: usize = 512;
const SECTION_TITLE_LIMIT: usize = 160;

/// Additive lexical metrics for one flat source section, not a rendered
/// section or a recursive hierarchy.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionSourceCounts {
    pub words: u64,
    pub headers: u64,
    pub math_inline: u64,
    pub math_display: u64,
}

impl From<&LatexStats> for SectionSourceCounts {
    fn from(stats: &LatexStats) -> Self {
        Self {
            words: stats.words as u64,
            headers: stats.headers as u64,
            math_inline: stats.math_inline as u64,
            math_display: stats.math_display as u64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SectionSourceKind {
    BeforeFirstHeading,
    Heading,
    RemainingHeadings,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionSourceRow {
    pub kind: SectionSourceKind,
    pub title: Option<String>,
    pub title_truncated: bool,
    pub level: Option<u8>,
    /// Half-open original UTF-8 source byte range; lines are inclusive.
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: usize,
    pub end_line: usize,
    pub counts: SectionSourceCounts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionSourceReport {
    pub file: String,
    pub totals: SectionSourceCounts,
    pub sections: Vec<SectionSourceRow>,
    /// Extra headings aggregated into the remaining-heading row.
    pub additional_sections: usize,
    pub section_detail_limit: usize,
    pub title_character_limit: usize,
}

/// Keep the earlier public LaTeX report name available; both engines use
/// the same additive source report contract.
pub type LatexSectionReport = SectionSourceReport;

pub(crate) struct SectionTracker {
    rows: Vec<SectionSourceRow>,
    heading_rows: usize,
    additional_sections: usize,
    line_offset: usize,
    line: usize,
}

impl SectionTracker {
    pub(crate) fn new() -> Self {
        Self {
            rows: vec![SectionSourceRow {
                kind: SectionSourceKind::BeforeFirstHeading,
                title: None,
                title_truncated: false,
                level: None,
                start_byte: 0,
                end_byte: 0,
                start_line: 1,
                end_line: 1,
                counts: SectionSourceCounts::default(),
            }],
            heading_rows: 0,
            additional_sections: 0,
            line_offset: 0,
            line: 1,
        }
    }

    fn line_at(&mut self, text: &str, offset: usize) -> usize {
        self.line += text.as_bytes()[self.line_offset..offset].iter().filter(|&&b| b == b'\n').count();
        self.line_offset = offset;
        self.line
    }

    fn close_previous(&mut self, text: &str, offset: usize, line: usize) {
        if let Some(row) = self.rows.last_mut() {
            row.end_byte = offset;
            row.end_line = line.saturating_sub(usize::from(offset > 0 && text.as_bytes()[offset - 1] == b'\n')).max(row.start_line);
        }
    }

    pub(crate) fn heading(&mut self, text: &str, offset: usize, level: Option<u8>, literal_title: &str) {
        let detailed = self.heading_rows < SECTION_DETAIL_LIMIT;
        if detailed || self.additional_sections == 0 {
            let line = self.line_at(text, offset);
            self.close_previous(text, offset, line);
            let (kind, title, title_truncated, level) = if detailed {
                // Stream normalized source-title characters so a very long
                // Typst heading line does not allocate a second full line.
                let mut chars = literal_title
                    .split_whitespace()
                    .enumerate()
                    .flat_map(|(index, word)| std::iter::once(' ').filter(move |_| index > 0).chain(word.chars()));
                let short: String = chars.by_ref().take(SECTION_TITLE_LIMIT).collect();
                self.heading_rows += 1;
                (SectionSourceKind::Heading, Some(short), chars.next().is_some(), level)
            } else {
                (SectionSourceKind::RemainingHeadings, None, false, None)
            };
            self.rows.push(SectionSourceRow {
                kind,
                title,
                title_truncated,
                level,
                start_byte: offset,
                end_byte: offset,
                start_line: line,
                end_line: line,
                counts: SectionSourceCounts::default(),
            });
        }
        if !detailed {
            self.additional_sections += 1;
        }
        if let Some(row) = self.rows.last_mut() {
            row.counts.headers += 1;
        }
    }

    pub(crate) fn math(&mut self, display: bool) {
        if let Some(row) = self.rows.last_mut() {
            if display {
                row.counts.math_display += 1;
            } else {
                row.counts.math_inline += 1;
            }
        }
    }

    pub(crate) fn word(&mut self) {
        if let Some(row) = self.rows.last_mut() {
            row.counts.words += 1;
        }
    }

    pub(crate) fn finish_source(&mut self, text: &str) {
        let line = self.line_at(text, text.len());
        self.close_previous(text, text.len(), line);
    }

    fn finish(&mut self, text: &str, prose: &str) {
        self.finish_source(text);
        let mut offset = 0;
        let mut row = 0;
        // Same source word separator/acceptance as the existing total;
        // the preserved masked byte offsets assign each token exactly once.
        for part in prose.split_inclusive(word_separator) {
            while self.rows.get(row + 1).is_some_and(|next| next.start_byte <= offset) {
                row += 1;
            }
            if part.chars().any(char::is_alphanumeric) {
                self.rows[row].counts.words += 1;
            }
            offset += part.len();
        }
    }

    pub(crate) fn into_report(self, file: String, totals: SectionSourceCounts) -> SectionSourceReport {
        SectionSourceReport {
            file,
            totals,
            sections: self.rows,
            additional_sections: self.additional_sections,
            section_detail_limit: SECTION_DETAIL_LIMIT,
            title_character_limit: SECTION_TITLE_LIMIT,
        }
    }
}

fn word_separator(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '~' | '{' | '}' | '&')
}

pub(crate) fn latex_section_report(text: &str, file: String) -> LatexSectionReport {
    let mut tracker = SectionTracker::new();
    let total = latex_stats_impl(text, Some(&mut tracker));
    tracker.into_report(file, SectionSourceCounts::from(&total))
}

/// A bounded cursor into the lexically visible source. The same balanced
/// group grammar used by preflight handles optional brackets containing
/// braces and comments already masked at their original byte offsets.
struct Arguments<'a> {
    bytes: &'a [u8],
    cursor: usize,
    limit: usize,
}

impl<'a> Arguments<'a> {
    fn new(visible: &'a str, start: usize) -> Self {
        let bytes = visible.as_bytes();
        let cursor = start + usize::from(bytes.get(start) == Some(&b'*'));
        Self { bytes, cursor, limit: bytes.len().min(start.saturating_add(MAX_ARGUMENT_BYTES)) }
    }

    fn next(&mut self, opening: u8) -> Option<Range<usize>> {
        let mut start = self.cursor;
        while start < self.limit && self.bytes[start].is_ascii_whitespace() {
            start += 1;
        }
        let range = literal_group(self.bytes, start, self.limit, opening)?;
        self.cursor = range.end + 1;
        Some(range)
    }

    fn options(&mut self) {
        for _ in 0..MAX_SKIPPED_GROUPS {
            if self.next(b'[').is_none() {
                break;
            }
        }
    }

    fn metadata(&mut self) {
        // Unknown commands are not interpreted; suppress their contiguous
        // literal argument groups rather than counting keys or macro bodies.
        for _ in 0..MAX_SKIPPED_GROUPS {
            if self.next(b'[').is_none() && self.next(b'{').is_none() {
                break;
            }
        }
    }
}

fn heading_level(name: &str) -> Option<u8> {
    match name {
        "part" => Some(1),
        "chapter" => Some(2),
        "section" => Some(3),
        "subsection" => Some(4),
        "subsubsection" => Some(5),
        "paragraph" => Some(6),
        "subparagraph" => Some(7),
        _ => None,
    }
}

/// Known commands whose final mandatory argument is ordinary literal text.
/// Earlier mandatory arguments are metadata (e.g. an href destination).
fn prose_arguments(name: &str) -> Option<usize> {
    if heading_level(name).is_some() {
        return Some(1);
    }
    match name {
        "title" | "author" | "date" | "thanks" | "caption" | "footnote" | "footnotetext" | "emph" | "textbf" | "textit" | "textsl" | "textup"
        | "textsc" | "textrm" | "textsf" | "texttt" | "textnormal" | "textmd" | "underline" | "mbox" | "fbox" | "enquote" => Some(1),
        "href" | "textcolor" | "colorbox" | "foreignlanguage" => Some(2),
        "fcolorbox" => Some(3),
        _ => None,
    }
}

/// Declarations/item markers are not words, but the next braced text can
/// be ordinary directly scoped prose rather than a command argument.
fn declaration(name: &str) -> bool {
    matches!(
        name,
        "relax"
            | "noindent"
            | "indent"
            | "centering"
            | "raggedright"
            | "raggedleft"
            | "normalfont"
            | "bfseries"
            | "mdseries"
            | "itshape"
            | "slshape"
            | "upshape"
            | "scshape"
            | "rmfamily"
            | "sffamily"
            | "ttfamily"
            | "tiny"
            | "scriptsize"
            | "footnotesize"
            | "small"
            | "normalsize"
            | "large"
            | "Large"
            | "LARGE"
            | "huge"
            | "Huge"
            | "newpage"
            | "clearpage"
            | "cleardoublepage"
            | "par"
            | "maketitle"
            | "tableofcontents"
            | "listoffigures"
            | "listoftables"
    )
}

pub(crate) fn latex_stats(text: &str) -> LatexStats {
    latex_stats_impl(text, None)
}

fn latex_stats_impl(text: &str, mut sections: Option<&mut SectionTracker>) -> LatexStats {
    let lexed = lex(text);
    let visible = visible_text(text, &lexed);
    let mut stats = LatexStats::default();
    let mut suppressed = Vec::new();
    let mut skip_until = 0;

    for token in &lexed.tokens {
        if token.start < skip_until {
            continue;
        }
        match token.kind {
            TokenKind::Comment | TokenKind::Verbatim | TokenKind::RowBreak => suppressed.push((token.start, token.end)),
            TokenKind::Math(kind) => {
                let display = match kind {
                    MathKind::Inline | MathKind::Paren => false,
                    MathKind::Environment if text[token.start..token.end].starts_with(r"\begin{math}") => false,
                    _ => true,
                };
                if display {
                    stats.math_display += 1;
                } else {
                    stats.math_inline += 1;
                }
                if let Some(tracker) = sections.as_deref_mut() {
                    tracker.math(display);
                }
                suppressed.push((token.start, token.end));
            }
            TokenKind::Command => {
                let name = &text[token.start + 1..token.end];
                let mut args = Arguments::new(&visible, token.end);
                if let Some(required) = prose_arguments(name) {
                    args.options();
                    let mut body = None;
                    for _ in 0..required {
                        body = args.next(b'{');
                        if body.is_none() {
                            break;
                        }
                    }
                    if let Some(body) = body {
                        // Count nested visible text/math and headings in the
                        // retained body; skip only the command and metadata.
                        skip_until = body.start;
                        if let Some(level) = heading_level(name) {
                            stats.headers += 1;
                            if let Some(tracker) = sections.as_deref_mut() {
                                tracker.heading(text, token.start, Some(level), &visible[body.clone()]);
                            }
                        }
                    } else {
                        // Incomplete editor input: don't swallow unparsed
                        // text beyond the last checked argument.
                        skip_until = args.cursor;
                    }
                } else {
                    if name == "item" {
                        args.options();
                    } else if !declaration(name) && !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphabetic() || byte == b'@') {
                        args.metadata();
                    }
                    skip_until = args.cursor;
                }
                suppressed.push((token.start, skip_until));
            }
            TokenKind::EnvironmentBegin => {
                let name = text[token.start..token.end].strip_prefix(r"\begin{").and_then(|tag| tag.strip_suffix('}')).unwrap_or("");
                let mut args = Arguments::new(&visible, token.end);
                args.options();
                let required = match name {
                    "tabular" | "array" | "minipage" | "multicols" => 1,
                    "tabular*" | "tabularx" | "list" => 2,
                    _ => 0,
                };
                for _ in 0..required {
                    if args.next(b'{').is_none() {
                        break;
                    }
                    // Some table/minipage grammars interleave options with
                    // mandatory metadata (width, alignment, column spec).
                    args.options();
                }
                skip_until = args.cursor;
                suppressed.push((token.start, skip_until));
            }
            TokenKind::EnvironmentEnd => suppressed.push((token.start, token.end)),
            _ => {}
        }
    }

    let prose = mask_spans(text, &suppressed);
    // A source estimate: maintain whitespace-based word semantics, recognize
    // TeX's explicit word separators, and never count punctuation alone.
    // Hyphenated literals and Unicode words remain single source words.
    stats.words = prose.split(word_separator).filter(|word| word.chars().any(char::is_alphanumeric)).count();
    if let Some(tracker) = sections {
        tracker.finish(text, &prose);
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(report: &LatexSectionReport) -> SectionSourceCounts {
        report.sections.iter().fold(SectionSourceCounts::default(), |mut accum, row| {
            accum.words += row.counts.words;
            accum.headers += row.counts.headers;
            accum.math_inline += row.counts.math_inline;
            accum.math_display += row.counts.math_display;
            accum
        })
    }

    #[test]
    fn section_breakdown_partitions_original_ranges_with_exact_additive_counts() {
        let source = r"Intro prose. $x$
% \section{fake header}
\section[short]{Tiếng
  Việt \emph{title}}
Alpha beta $$display$$
\verb|\section{not a header}|
\subsection*{Next} Same line \section{Final} Last. \(y\)
";
        let report = latex_section_report(source, "main.tex".into());
        assert_eq!(report.totals, SectionSourceCounts::from(&latex_stats(source)));
        assert_eq!(sum(&report), report.totals);
        assert_eq!(report.totals, SectionSourceCounts { words: 12, headers: 3, math_inline: 2, math_display: 1 });
        assert_eq!(report.sections.len(), 4);
        let rows = &report.sections;
        assert_eq!((rows[0].kind, rows[0].counts.words, rows[0].counts.math_inline), (SectionSourceKind::BeforeFirstHeading, 2, 1));
        assert_eq!(
            (rows[1].title.as_deref(), rows[1].level, rows[1].start_line, rows[1].counts.words, rows[1].counts.math_display),
            (Some(r"Tiếng Việt \emph{title}"), Some(3), 3, 5, 1)
        );
        assert_eq!((rows[2].title.as_deref(), rows[2].level, rows[2].start_line, rows[2].end_line), (Some("Next"), Some(4), 7, 7));
        assert_eq!((rows[3].title.as_deref(), rows[3].start_line, rows[3].counts.words, rows[3].counts.math_inline), (Some("Final"), 7, 2, 1));
        assert_eq!(rows[0].start_byte, 0);
        assert_eq!(rows.last().unwrap().end_byte, source.len());
        assert!(rows.windows(2).all(|pair| pair[0].end_byte == pair[1].start_byte));
        assert!(rows.iter().all(|row| source.is_char_boundary(row.start_byte) && source.is_char_boundary(row.end_byte)));
    }

    #[test]
    fn section_breakdown_bounds_details_and_titles_without_losing_totals() {
        let mut source = format!("\\section{{{}}}\n", "ț".repeat(SECTION_TITLE_LIMIT + 3));
        for _ in 0..SECTION_DETAIL_LIMIT + 2 {
            source.push_str("\\section{Title} body $x$\n");
        }
        let report = latex_section_report(&source, "main.tex".into());
        assert_eq!(report.sections.len(), SECTION_DETAIL_LIMIT + 2);
        assert_eq!(report.additional_sections, 3);
        assert_eq!(report.sections[0].start_byte, report.sections[0].end_byte);
        assert!(report.sections[1].title_truncated);
        assert_eq!(report.sections[1].title.as_ref().unwrap().chars().count(), SECTION_TITLE_LIMIT);
        let tail = report.sections.last().unwrap();
        assert_eq!(tail.kind, SectionSourceKind::RemainingHeadings);
        assert_eq!((tail.counts.words, tail.counts.headers, tail.counts.math_inline), (6, 3, 3));
        assert_eq!(sum(&report), report.totals);
        assert_eq!(report.totals, SectionSourceCounts::from(&latex_stats(&source)));
        let unsectioned = latex_section_report("Only text.", "main.tex".into());
        assert_eq!(unsectioned.sections.len(), 1);
        assert_eq!(unsectioned.sections[0].counts.words, 2);
        assert_eq!(sum(&unsectioned), unsectioned.totals);
    }

    #[test]
    fn command_only_and_hidden_regions_have_no_literal_words() {
        let text = r"\relax
\newpage
% hidden text
\documentclass[12pt]{article}
\usepackage{graphicx}
\newcommand{\mine}[1]{macro body #1}
\cite[optional text]{nonword,key}
\ref{hidden:label}
\label{hidden:label}
\input{sections/hidden}
\includegraphics[width=2cm]{file name.png}
\verb|literal code \section{hidden} $x$|
\begin{verbatim}
hidden \section{hidden} $$math$$
\end{verbatim}";
        assert_eq!(latex_stats(text), LatexStats::default());
    }

    #[test]
    fn retains_known_literal_prose_and_ignores_metadata() {
        let text = r"\title{Original thesis}
\section*[Short title]{Tiếng Việt \emph{chính xác}}
\textcolor{red}{bold text} \href{https://example.invalid}{real link} \fcolorbox{gray}{white}{boxed words}
\begin{itemize}\item[custom marker] First item \item Second item\end{itemize}
\begin{tabular}{ll}alpha & beta \\ gamma & delta\end{tabular}
\bfseries{literal prose}
show 50\% off % hidden text
multi-line co-author café
\caption[short version]{Actual caption} \footnote{Actual note}";
        let stats = latex_stats(text);
        assert_eq!(stats.words, 32);
        assert_eq!(stats.headers, 1);
    }

    #[test]
    fn math_uses_lexical_delimiters_and_complete_environments_not_dollar_pairs() {
        let text = r"Before $x+y$ after \(a+b\).
$$ display
equation $$ \[another\]
\begin{equation}x=1\end{equation}
\begin{align*} a&=b \\ c&=d \end{align*}
\begin{math}x\end{math}
\section{$a$ and literal} \cite[$hidden$]{key}
Escaped \$100 \% continues. % $$ hidden $$
\verb|$hidden$ \section{not heading}|";
        let stats = latex_stats(text);
        assert_eq!((stats.headers, stats.math_inline, stats.math_display), (1, 4, 4));
        assert_eq!(stats.words, 7);
    }

    #[test]
    fn malformed_arguments_remain_bounded_utf8_safe_and_do_not_hide_remaining_source() {
        let text = format!("\\href{{metadata}}{{unclosed Tiếng Việt\nvisible text\n\\unknown{}\nend", "{".repeat(MAX_ARGUMENT_BYTES + 1));
        let stats = latex_stats(&text);
        assert_eq!(stats.words, 6);
        assert_eq!(stats.headers, 0);
        assert_eq!(latex_stats("\\section{unfinished\n仍然 visible").headers, 0);
    }
}
