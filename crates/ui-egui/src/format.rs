//! Format and Insert commands as pure text edits, for LaTeX and Typst.
//!
//! Each command turns the current text and selection (char offsets) into one [`Edit`]: replace
//! `start..end` with `text` and put the cursor at `cursor`. Wrapping commands (bold, italic, math,
//! link) wrap the selection or insert an empty pair; line commands (headings, lists, indent,
//! comment) rewrite the whole lines the selection touches.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormatAction {
    Bold,
    Italic,
    Math,
    Link,
    CrossReference,
    /// 0 is normal text; 1–5 are section … subparagraph (Typst `=` … `=====`).
    Heading(u8),
    BulletList,
    NumberedList,
    Center,
    FlushLeft,
    FlushRight,
    Indent,
    Outdent,
    ToggleComment,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// The cursor after the edit, as a char offset in the whole new text.
    pub cursor: usize,
}

const LATEX_HEADINGS: [&str; 5] = ["section", "subsection", "subsubsection", "paragraph", "subparagraph"];

/// The heading names the Format menu shows, index 0 = normal text.
pub(crate) const HEADING_LABELS: [&str; 6] = ["Normal", "Section", "Subsection", "Subsubsection", "Paragraph", "Subparagraph"];

pub(crate) fn apply(action: FormatAction, text: &str, start: usize, end: usize, typst: bool) -> Edit {
    let (start, end) = (start.min(end), start.max(end));
    match action {
        FormatAction::Bold => wrap(text, start, end, if typst { ("*", "*") } else { ("\\textbf{", "}") }),
        FormatAction::Italic => wrap(text, start, end, if typst { ("_", "_") } else { ("\\textit{", "}") }),
        FormatAction::Math => wrap(text, start, end, ("$", "$")),
        FormatAction::Link => {
            // The cursor goes to the URL, which the selection never fills.
            let selected = slice(text, start, end);
            let (before, after) = if typst { ("#link(\"", format!("\")[{selected}]")) } else { ("\\href{", format!("}}{{{selected}}}")) };
            let replacement = format!("{before}{after}");
            Edit { start, end, cursor: start + before.chars().count(), text: replacement }
        }
        FormatAction::CrossReference => {
            let (before, after) = if typst { ("@", "") } else { ("\\ref{", "}") };
            Edit { start, end: start, text: format!("{before}{after}"), cursor: start + before.chars().count() }
        }
        FormatAction::Heading(level) => lines(text, start, end, |line| heading(line, level, typst)),
        FormatAction::BulletList | FormatAction::NumberedList => list(text, start, end, action == FormatAction::NumberedList, typst),
        FormatAction::Center | FormatAction::FlushLeft | FormatAction::FlushRight => wrapper(text, start, end, action, typst),
        FormatAction::Indent => lines(text, start, end, |line| if line.is_empty() { String::new() } else { format!("  {line}") }),
        FormatAction::Outdent => lines(text, start, end, |line| {
            let trimmed = line.strip_prefix("  ").or_else(|| line.strip_prefix('\t')).or_else(|| line.strip_prefix(' ')).unwrap_or(line);
            trimmed.to_owned()
        }),
        FormatAction::ToggleComment => toggle_comment(text, start, end, if typst { "//" } else { "%" }),
    }
}

/// WYSIWYG applies the list actions semantically over whole lines: creating a list from
/// paragraphs still uses the raw line rewrite, while inside an `itemize`/`enumerate` it converts
/// the enclosing environment to the target kind or removes it when the target kind is already
/// active. Other actions keep their raw formatting path.
pub(crate) fn apply_wysiwyg(action: FormatAction, text: &str, start: usize, end: usize, typst: bool) -> Edit {
    let (start, end) = (start.min(end), start.max(end));
    match action {
        FormatAction::BulletList => list_wysiwyg(text, start, end, false, typst),
        FormatAction::NumberedList => list_wysiwyg(text, start, end, true, typst),
        FormatAction::Center | FormatAction::FlushLeft | FormatAction::FlushRight => wrapper(text, start, end, action, typst),
        _ => apply(action, text, start, end, typst),
    }
}

fn chars_and_lines(text: &str) -> (Vec<char>, Vec<(usize, usize)>) {
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = 0;
    for (at, ch) in chars.iter().enumerate() {
        if *ch == '\n' {
            lines.push((start, at));
            start = at + 1;
        }
    }
    lines.push((start, chars.len()));
    (chars, lines)
}

fn line_at(lines: &[(usize, usize)], position: usize) -> usize {
    lines.partition_point(|(start, _)| *start <= position).saturating_sub(1).min(lines.len().saturating_sub(1))
}

fn line_string(chars: &[char], line: (usize, usize)) -> String {
    chars[line.0..line.1].iter().collect()
}

fn unchanged(text: &str, start: usize, end: usize, cursor: usize) -> Edit {
    Edit { start, end, text: slice(text, start, end), cursor }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ListKind {
    Itemize,
    Enumerate,
    Description,
}

impl ListKind {
    fn name(self) -> &'static str {
        match self {
            Self::Itemize => "itemize",
            Self::Enumerate => "enumerate",
            Self::Description => "description",
        }
    }
}

struct ListSpan {
    kind: ListKind,
    start: usize,
    end: usize,
}

fn list_spans(chars: &[char], lines: &[(usize, usize)]) -> Vec<ListSpan> {
    let mut stack: Vec<(ListKind, usize)> = Vec::new();
    let mut spans = Vec::new();
    for (line, bounds) in lines.iter().enumerate() {
        let text = line_string(chars, *bounds);
        let trimmed = text.trim();
        let begin = match trimmed {
            "\\begin{itemize}" => Some(ListKind::Itemize),
            "\\begin{enumerate}" => Some(ListKind::Enumerate),
            "\\begin{description}" => Some(ListKind::Description),
            _ => None,
        };
        if let Some(kind) = begin {
            stack.push((kind, line));
            continue;
        }
        let finish = match trimmed {
            "\\end{itemize}" => Some(ListKind::Itemize),
            "\\end{enumerate}" => Some(ListKind::Enumerate),
            "\\end{description}" => Some(ListKind::Description),
            _ => None,
        };
        if let Some(kind) = finish
            && let Some(position) = stack.iter().rposition(|(open, _)| *open == kind)
        {
            let (kind, start) = stack[position];
            stack.truncate(position);
            spans.push(ListSpan { kind, start, end: line });
        }
    }
    spans
}

fn list_wysiwyg(text: &str, start: usize, end: usize, numbered: bool, typst: bool) -> Edit {
    let (chars, lines) = chars_and_lines(text);
    let first_line = line_at(&lines, start.min(chars.len()));
    let last_line = if end > start { line_at(&lines, end.saturating_sub(1).min(chars.len().saturating_sub(1))) } else { first_line };
    if typst {
        return typst_list_wysiwyg(&chars, &lines, first_line, last_line, numbered);
    }
    let spans = list_spans(&chars, &lines);
    let containing = spans.iter().filter(|span| span.start <= first_line && last_line <= span.end).min_by_key(|span| span.end - span.start);
    if let Some(span) = containing {
        let target = if numbered { ListKind::Enumerate } else { ListKind::Itemize };
        return list_in_span(&chars, &lines, &spans, span, target, start).unwrap_or_else(|| unchanged(text, start, end, start));
    }
    if spans.iter().any(|span| span.start <= last_line && span.end >= first_line) {
        return unchanged(text, start, end, start);
    }
    apply(if numbered { FormatAction::NumberedList } else { FormatAction::BulletList }, text, start, end, false)
}

fn list_in_span(chars: &[char], lines: &[(usize, usize)], spans: &[ListSpan], span: &ListSpan, target: ListKind, cursor_char: usize) -> Option<Edit> {
    let block_start = lines[span.start].0;
    let block_end = lines[span.end].1;
    if !matches!(span.kind, ListKind::Itemize | ListKind::Enumerate) {
        return None;
    }
    if span.kind == target {
        if spans.iter().any(|inner| inner.start > span.start && inner.end < span.end) {
            return None;
        }
        let mut contents = Vec::new();
        for bounds in &lines[span.start + 1..span.end] {
            let original = line_string(chars, *bounds);
            let trimmed = original.trim();
            if trimmed.is_empty() {
                contents.push(String::new());
                continue;
            }
            let rest = trimmed.strip_prefix("\\item")?;
            if rest.is_empty() {
                contents.push(String::new());
            } else {
                let content = rest.strip_prefix(' ')?;
                if content.starts_with('[') {
                    return None;
                }
                contents.push(content.to_owned());
            }
        }
        let replacement = contents.join("\n");
        let cursor = block_start + replacement.chars().count();
        return Some(Edit { start: block_start, end: block_end, text: replacement, cursor });
    }
    convert_environment(chars, lines, span.start, span.end, span.kind.name(), target.name(), cursor_char)
}

fn convert_environment(
    chars: &[char],
    lines: &[(usize, usize)],
    start_line: usize,
    end_line: usize,
    old: &str,
    new: &str,
    cursor_char: usize,
) -> Option<Edit> {
    let block_start = lines[start_line].0;
    let block_end = lines[end_line].1;
    let mut block: Vec<String> = (start_line..=end_line).map(|line| line_string(chars, lines[line])).collect();
    let last = block.len() - 1;
    let old_begin = format!("\\begin{{{old}}}");
    let new_begin = format!("\\begin{{{new}}}");
    let old_end = format!("\\end{{{old}}}");
    let new_end = format!("\\end{{{new}}}");
    let begin_old_len = block[0].chars().count();
    let end_old_len = block[last].chars().count();
    block[0] = block[0].replacen(&old_begin, &new_begin, 1);
    block[last] = block[last].replacen(&old_end, &new_end, 1);
    let begin_delta = block[0].chars().count() as isize - begin_old_len as isize;
    let end_delta = block[last].chars().count() as isize - end_old_len as isize;
    let replacement = block.join("\n");
    let cursor_line = line_at(lines, cursor_char);
    let cursor = if cursor_line <= start_line {
        cursor_char
    } else if cursor_line < end_line {
        (cursor_char as isize + begin_delta).max(0) as usize
    } else {
        (cursor_char as isize + begin_delta + end_delta).max(0) as usize
    };
    Some(Edit { start: block_start, end: block_end, text: replacement, cursor })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WrapperKind {
    Center,
    FlushLeft,
    FlushRight,
}

impl WrapperKind {
    fn name(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::FlushLeft => "flushleft",
            Self::FlushRight => "flushright",
        }
    }

    fn from_action(action: FormatAction) -> Option<Self> {
        match action {
            FormatAction::Center => Some(Self::Center),
            FormatAction::FlushLeft => Some(Self::FlushLeft),
            FormatAction::FlushRight => Some(Self::FlushRight),
            _ => None,
        }
    }
}

struct WrapperSpan {
    kind: WrapperKind,
    start: usize,
    end: usize,
}

fn wrapper_spans(chars: &[char], lines: &[(usize, usize)]) -> Vec<WrapperSpan> {
    let mut stack: Vec<(WrapperKind, usize)> = Vec::new();
    let mut spans = Vec::new();
    for (line, bounds) in lines.iter().enumerate() {
        let text = line_string(chars, *bounds);
        let trimmed = text.trim();
        for kind in [WrapperKind::Center, WrapperKind::FlushLeft, WrapperKind::FlushRight] {
            if trimmed == format!("\\begin{{{}}}", kind.name()) {
                stack.push((kind, line));
                break;
            }
            if trimmed == format!("\\end{{{}}}", kind.name())
                && let Some(position) = stack.iter().rposition(|(open, _)| *open == kind)
            {
                let (kind, start) = stack[position];
                stack.truncate(position);
                spans.push(WrapperSpan { kind, start, end: line });
                break;
            }
        }
    }
    spans
}

fn wrapper_structural_line(trimmed: &str) -> bool {
    trimmed.starts_with("\\begin{")
        || trimmed.starts_with("\\end{")
        || trimmed.starts_with("\\[")
        || trimmed.starts_with("\\]")
        || trimmed.starts_with("\\item")
        || trimmed.starts_with("\\includegraphics")
        || trimmed == "\\centering"
        || trimmed.starts_with("\\maketitle")
        || [
            "\\documentclass",
            "\\usepackage",
            "\\title",
            "\\author",
            "\\date",
            "\\newcommand",
            "\\renewcommand",
            "\\providecommand",
            "\\def",
            "\\bibliography",
            "\\bibliographystyle",
        ]
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
}

fn wrapper(text: &str, start: usize, end: usize, action: FormatAction, typst: bool) -> Edit {
    let Some(target) = WrapperKind::from_action(action) else { return apply(action, text, start, end, typst) };
    if typst {
        return unchanged(text, start, end, start);
    }
    let (chars, lines) = chars_and_lines(text);
    let first_line = line_at(&lines, start.min(chars.len()));
    let last_line = if end > start { line_at(&lines, end.saturating_sub(1).min(chars.len().saturating_sub(1))) } else { first_line };
    let wrappers = wrapper_spans(&chars, &lines);
    let containing = wrappers.iter().filter(|span| span.start <= first_line && last_line <= span.end).min_by_key(|span| span.end - span.start);
    if let Some(span) = containing {
        if span.kind == target {
            let block_start = lines[span.start].0;
            let block_end = lines[span.end].1;
            let replacement = (span.start + 1..span.end).map(|line| line_string(&chars, lines[line])).collect::<Vec<_>>().join("\n");
            let cursor = block_start + replacement.chars().count();
            return Edit { start: block_start, end: block_end, text: replacement, cursor };
        }
        if let Some(edit) = convert_environment(&chars, &lines, span.start, span.end, span.kind.name(), target.name(), start) {
            return edit;
        }
        return unchanged(text, start, end, start);
    }
    if wrappers.iter().any(|span| span.start <= last_line && span.end >= first_line) {
        return unchanged(text, start, end, start);
    }
    let lists = list_spans(&chars, &lines);
    if lists.iter().any(|span| span.start <= last_line && span.end >= first_line) {
        return unchanged(text, start, end, start);
    }
    if (first_line..=last_line).any(|line| wrapper_structural_line(line_string(&chars, lines[line]).trim())) {
        return unchanged(text, start, end, start);
    }
    let block_start = lines[first_line].0;
    let block_end = lines[last_line].1;
    let original: Vec<String> = (first_line..=last_line).map(|line| line_string(&chars, lines[line])).collect();
    let environment = target.name();
    let ending = format!("\n\\end{{{environment}}}");
    let replacement = format!("\\begin{{{environment}}}\n{}{ending}", original.join("\n"));
    let cursor = block_start + replacement.chars().count() - ending.chars().count();
    Edit { start: block_start, end: block_end, text: replacement, cursor }
}

fn typst_list_wysiwyg(chars: &[char], lines: &[(usize, usize)], first_line: usize, last_line: usize, numbered: bool) -> Edit {
    let target = if numbered { '+' } else { '-' };
    let marker = format!("{target} ");
    let block_start = lines[first_line].0;
    let block_end = lines[last_line].1;
    let originals: Vec<String> = (first_line..=last_line).map(|line| line_string(chars, lines[line])).collect();
    let nonblank: Vec<&String> = originals.iter().filter(|line| !line.trim().is_empty()).collect();
    if nonblank.is_empty() {
        return Edit { start: block_start, end: block_end, text: originals.join("\n"), cursor: block_start };
    }
    let all_target = nonblank.iter().all(|line| line.trim_start().starts_with(&marker));
    let replacement: Vec<String> = originals
        .iter()
        .map(|line| {
            if line.trim().is_empty() {
                return line.clone();
            }
            let trimmed = line.trim_start();
            if all_target {
                trimmed.strip_prefix(&marker).unwrap_or(trimmed).to_owned()
            } else {
                let rest = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("+ ")).unwrap_or(trimmed);
                format!("{marker}{rest}")
            }
        })
        .collect();
    let replacement = replacement.join("\n");
    let cursor = block_start + replacement.chars().count();
    Edit { start: block_start, end: block_end, text: replacement, cursor }
}

fn slice(text: &str, start: usize, end: usize) -> String {
    text.chars().skip(start).take(end - start).collect()
}

fn wrap(text: &str, start: usize, end: usize, (before, after): (&str, &str)) -> Edit {
    let selected = slice(text, start, end);
    let cursor = start + before.chars().count() + selected.chars().count() + if selected.is_empty() { 0 } else { after.chars().count() };
    Edit { start, end, text: format!("{before}{selected}{after}"), cursor }
}

/// The char range of the whole lines that `start..end` touches (without the final newline).
fn line_span(text: &str, start: usize, end: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let mut first = start.min(chars.len());
    while first > 0 && chars[first - 1] != '\n' {
        first -= 1;
    }
    // A selection that ends right after a newline does not include the next line.
    let mut last = if end > start && end > 0 && chars.get(end - 1) == Some(&'\n') { end - 1 } else { end.min(chars.len()) };
    while last < chars.len() && chars[last] != '\n' {
        last += 1;
    }
    (first, last.max(first))
}

fn lines(text: &str, start: usize, end: usize, map: impl Fn(&str) -> String) -> Edit {
    let (first, last) = line_span(text, start, end);
    let original = slice(text, first, last);
    let replacement: Vec<String> = original.split('\n').map(map).collect();
    let replacement = replacement.join("\n");
    let cursor = first + replacement.chars().count();
    Edit { start: first, end: last, text: replacement, cursor }
}

/// The line's text without any heading markup.
fn heading_content(line: &str, typst: bool) -> String {
    let trimmed = line.trim_start();
    if typst {
        let rest = trimmed.trim_start_matches('=');
        if rest.len() != trimmed.len() && (rest.is_empty() || rest.starts_with(' ')) {
            return rest.trim_start().to_owned();
        }
        return line.to_owned();
    }
    for name in LATEX_HEADINGS {
        for star in ["*", ""] {
            let prefix = format!("\\{name}{star}{{");
            if let Some(rest) = trimmed.strip_prefix(&prefix)
                && let Some(inner) = rest.strip_suffix('}')
            {
                return inner.to_owned();
            }
        }
    }
    line.to_owned()
}

fn heading(line: &str, level: u8, typst: bool) -> String {
    let content = heading_content(line, typst);
    match (level, typst) {
        (0, _) => content,
        (level, true) => format!("{} {content}", "=".repeat(usize::from(level.min(5)))),
        (level, false) => format!("\\{}{{{content}}}", LATEX_HEADINGS[usize::from(level.clamp(1, 5) - 1)]),
    }
}

fn list(text: &str, start: usize, end: usize, numbered: bool, typst: bool) -> Edit {
    let (first, last) = line_span(text, start, end);
    let original = slice(text, first, last);
    let replacement = if typst {
        let marker = if numbered { "+ " } else { "- " };
        original
            .split('\n')
            .map(|line| if line.trim().is_empty() { line.to_owned() } else { format!("{marker}{}", line.trim_start()) })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        let environment = if numbered { "enumerate" } else { "itemize" };
        let items: Vec<String> =
            original.split('\n').filter(|line| !line.trim().is_empty()).map(|line| format!("  \\item {}", line.trim())).collect();
        let items = if items.is_empty() { "  \\item ".to_owned() } else { items.join("\n") };
        format!("\\begin{{{environment}}}\n{items}\n\\end{{{environment}}}")
    };
    // Leave the cursor at the end of the last item, ready to type.
    let cursor = if typst {
        first + replacement.chars().count()
    } else {
        first + replacement.chars().count() - format!("\n\\end{{{}}}", if numbered { "enumerate" } else { "itemize" }).chars().count()
    };
    Edit { start: first, end: last, text: replacement, cursor }
}

fn toggle_comment(text: &str, start: usize, end: usize, marker: &str) -> Edit {
    let (first, last) = line_span(text, start, end);
    let original = slice(text, first, last);
    let commented = original.split('\n').filter(|line| !line.trim().is_empty()).all(|line| line.trim_start().starts_with(marker));
    lines(text, start, end, |line| {
        if line.trim().is_empty() {
            line.to_owned()
        } else if commented {
            let indent = line.len() - line.trim_start().len();
            let rest = &line[indent..][marker.len()..];
            format!("{}{}", &line[..indent], rest.strip_prefix(' ').unwrap_or(rest))
        } else {
            format!("{marker} {line}")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(action: FormatAction, text: &str, start: usize, end: usize, typst: bool) -> (String, usize) {
        let edit = apply(action, text, start, end, typst);
        let mut chars: Vec<char> = text.chars().collect();
        chars.splice(edit.start..edit.end, edit.text.chars());
        (chars.into_iter().collect(), edit.cursor)
    }

    #[test]
    fn bold_wraps_the_selection_or_opens_an_empty_pair() {
        assert_eq!(run(FormatAction::Bold, "say hi now", 4, 6, false), ("say \\textbf{hi} now".into(), 15));
        assert_eq!(run(FormatAction::Bold, "ab", 1, 1, false), ("a\\textbf{}b".into(), 9));
        assert_eq!(run(FormatAction::Italic, "tiếng việt", 0, 5, true), ("_tiếng_ việt".into(), 7));
    }

    #[test]
    fn headings_replace_existing_markup_on_the_whole_line() {
        let text = "intro\n\\section{Method}\nend";
        assert_eq!(run(FormatAction::Heading(2), text, 9, 9, false).0, "intro\n\\subsection{Method}\nend");
        assert_eq!(run(FormatAction::Heading(0), text, 9, 9, false).0, "intro\nMethod\nend");
        assert_eq!(run(FormatAction::Heading(1), "= Old\nx", 2, 2, true).0, "= Old\nx");
        assert_eq!(run(FormatAction::Heading(3), "= Old\nx", 2, 2, true).0, "=== Old\nx");
    }

    #[test]
    fn lists_wrap_selected_lines() {
        let (text, cursor) = run(FormatAction::BulletList, "one\ntwo", 0, 7, false);
        assert_eq!(text, "\\begin{itemize}\n  \\item one\n  \\item two\n\\end{itemize}");
        assert_eq!(cursor, text.chars().count() - "\n\\end{itemize}".len());
        assert_eq!(run(FormatAction::NumberedList, "one\ntwo", 0, 7, true).0, "+ one\n+ two");
        assert_eq!(run(FormatAction::BulletList, "", 0, 0, false).0, "\\begin{itemize}\n  \\item \n\\end{itemize}");
    }

    #[test]
    fn indent_comment_and_reference() {
        assert_eq!(run(FormatAction::Indent, "a\nb", 0, 3, false).0, "  a\n  b");
        assert_eq!(run(FormatAction::Outdent, "  a\n b", 0, 6, false).0, "a\nb");
        let commented = run(FormatAction::ToggleComment, "a\n  b", 0, 5, false).0;
        assert_eq!(commented, "% a\n%   b");
        assert_eq!(run(FormatAction::ToggleComment, &commented, 0, 8, false).0, "a\n  b");
        assert_eq!(run(FormatAction::CrossReference, "see ", 4, 4, false), ("see \\ref{}".into(), 9));
        assert_eq!(run(FormatAction::Link, "docs", 0, 4, false), ("\\href{}{docs}".into(), 6));
    }

    #[test]
    fn a_selection_ending_at_a_newline_keeps_the_next_line() {
        assert_eq!(run(FormatAction::Indent, "a\nb", 0, 2, false).0, "  a\nb");
    }

    fn run_wysiwyg(action: FormatAction, text: &str, start: usize, end: usize, typst: bool) -> (String, usize) {
        let edit = apply_wysiwyg(action, text, start, end, typst);
        let mut chars: Vec<char> = text.chars().collect();
        chars.splice(edit.start..edit.end, edit.text.chars());
        (chars.into_iter().collect(), edit.cursor)
    }

    #[test]
    fn wysiwyg_lists_create_convert_and_remove_without_losing_items() {
        let list = "\\begin{itemize}\n  \\item one\n  \\item two\n\\end{itemize}";
        let one = list[..list.find("one").unwrap()].chars().count() + 1;
        let (numbered, cursor) = run_wysiwyg(FormatAction::NumberedList, list, one, one, false);
        assert_eq!(numbered, "\\begin{enumerate}\n  \\item one\n  \\item two\n\\end{enumerate}");
        assert_eq!(cursor, one + 2);
        let one_numbered = numbered[..numbered.find("one").unwrap()].chars().count() + 1;
        assert_eq!(run_wysiwyg(FormatAction::BulletList, &numbered, one_numbered, one_numbered, false).0, list);
        let (plain, cursor) = run_wysiwyg(FormatAction::BulletList, list, one, one, false);
        assert_eq!(plain, "one\ntwo");
        assert_eq!(cursor, plain.chars().count());

        // Outside a list the existing line-wrapping creation path is used.
        let (created, _) = run_wysiwyg(FormatAction::BulletList, "one\ntwo", 0, 7, false);
        assert_eq!(created, "\\begin{itemize}\n  \\item one\n  \\item two\n\\end{itemize}");

        // A nested or continuation list is not unwrapped; conversion only changes the env markers.
        let nested = "\\begin{itemize}\n  \\item one\n  \\begin{enumerate}\n    \\item nested\n  \\end{enumerate}\n\\end{itemize}";
        let cursor = nested[..nested.find("one").unwrap()].chars().count() + 1;
        assert_eq!(run_wysiwyg(FormatAction::BulletList, nested, cursor, cursor, false).0, nested);
        let converted = run_wysiwyg(FormatAction::NumberedList, nested, cursor, cursor, false).0;
        assert!(converted.starts_with("\\begin{enumerate}\n  \\item one\n  \\begin{enumerate}"));
        assert!(converted.ends_with("  \\end{enumerate}\n\\end{enumerate}"));
        let complex = "\\begin{itemize}\n  \\item one\n  continuation\n\\end{itemize}";
        let cursor = complex[..complex.find("one").unwrap()].chars().count() + 1;
        assert_eq!(run_wysiwyg(FormatAction::BulletList, complex, cursor, cursor, false).0, complex);
        let outside = format!("intro\n{list}");
        let selection_end = outside[..outside.find("one").unwrap()].chars().count();
        assert_eq!(run_wysiwyg(FormatAction::BulletList, &outside, 0, selection_end, false).0, outside);
    }

    #[test]
    fn wysiwyg_wrappers_create_convert_and_remove_without_losing_content() {
        let (centered, cursor) = run(FormatAction::Center, "one\ntwo", 0, 7, false);
        assert_eq!(centered, "\\begin{center}\none\ntwo\n\\end{center}");
        assert_eq!(cursor, centered.chars().count() - "\n\\end{center}".chars().count());
        let inside = centered[..centered.find("one").unwrap()].chars().count() + 1;
        let (left, cursor) = run(FormatAction::FlushLeft, &centered, inside, inside, false);
        assert_eq!(left, "\\begin{flushleft}\none\ntwo\n\\end{flushleft}");
        assert_eq!(cursor, inside + 3);
        let inside_left = left[..left.find("one").unwrap()].chars().count() + 1;
        let (right, _) = run(FormatAction::FlushRight, &left, inside_left, inside_left, false);
        assert_eq!(right, "\\begin{flushright}\none\ntwo\n\\end{flushright}");
        let inside_right = right[..right.find("one").unwrap()].chars().count() + 1;
        assert_eq!(run(FormatAction::FlushRight, &right, inside_right, inside_right, false).0, "one\ntwo");

        // Wrapping a complex block is a safe no-op; a nested wrapper/list stays intact on unwrap.
        let list = "\\begin{itemize}\n  \\item one\n\\end{itemize}";
        let cursor = list[..list.find("one").unwrap()].chars().count() + 1;
        assert_eq!(run(FormatAction::Center, list, cursor, cursor, false).0, list);
        let mixed = format!("before\n{centered}\nafter");
        let cursor = mixed[..mixed.find("one").unwrap()].chars().count();
        assert_eq!(run(FormatAction::Center, &mixed, 0, cursor, false).0, mixed);
        let nested = "\\begin{center}\n\\begin{itemize}\n  \\item one\n\\end{itemize}\n\\end{center}";
        let cursor = nested[..nested.find("one").unwrap()].chars().count();
        assert_eq!(run(FormatAction::Center, nested, cursor, cursor, false).0, "\\begin{itemize}\n  \\item one\n\\end{itemize}");
        let figure = "\\begin{figure}[h]\n\\centering\n\\includegraphics{x}\n\\end{figure}";
        let cursor = figure[..figure.find("centering").unwrap()].chars().count();
        assert_eq!(run(FormatAction::Center, figure, cursor, cursor, false).0, figure);
        assert_eq!(run(FormatAction::Center, "hello", 0, 5, true).0, "hello");
    }

    #[test]
    fn wysiwyg_typst_list_markers_toggle() {
        let bullet = "- one\n- two";
        let all = bullet.chars().count();
        let (plain, _) = run_wysiwyg(FormatAction::BulletList, bullet, 0, all, true);
        assert_eq!(plain, "one\ntwo");
        let (numbered, _) = run_wysiwyg(FormatAction::NumberedList, bullet, 0, all, true);
        assert_eq!(numbered, "+ one\n+ two");
        let (bulleted, _) = run_wysiwyg(FormatAction::BulletList, &numbered, 0, numbered.chars().count(), true);
        assert_eq!(bulleted, bullet);
    }
}
