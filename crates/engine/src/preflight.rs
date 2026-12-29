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

const REFERENCE_COMMANDS: [&str; 5] = ["ref", "eqref", "autoref", "pageref", "cref"];

/// Findings in `text`; membership against the bibliography/labels/files is the caller's.
pub fn findings(text: &str) -> Vec<Finding> {
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::visible_text(text, &lexed);
    let mut found = Vec::new();
    for (index, line) in visible.lines().enumerate() {
        for command in commands(line) {
            let (name, argument) = (&command.name, &command.argument);
            let line = index as u32 + 1;
            match name.as_str() {
                "includegraphics" => {
                    let path = argument.trim();
                    if !path.is_empty() {
                        found.push(Finding::Image { line, path: path.to_owned() });
                    }
                }
                name if REFERENCE_COMMANDS.contains(&name) => {
                    let key = argument.trim();
                    if !key.is_empty() {
                        found.push(Finding::Reference { line, key: key.to_owned() });
                    }
                }
                name if name.contains("cite") => {
                    for key in argument.split(',').map(str::trim).filter(|key| !key.is_empty()) {
                        found.push(Finding::Citation { line, key: key.to_owned() });
                    }
                }
                _ => {}
            }
        }
    }
    found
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
            b'@' if index == 0 || bytes[index - 1] != b'\\' => {
                let start = index + 1;
                let mut end = start;
                while end < bytes.len() {
                    let ch = bytes[end] as char;
                    if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.') {
                        end += 1;
                    } else {
                        break;
                    }
                }
                if end > start {
                    line = line.saturating_add(bytes[counted_until..start].iter().filter(|&&byte| byte == b'\n').count() as u32);
                    counted_until = start;
                    found.push((line, text[start..end].to_owned()));
                    index = end;
                } else {
                    index += 1;
                }
            }
            _ => index += 1,
        }
    }
    found
}

/// Replace `from` with `to` inside citation commands (any command whose name contains
/// `cite`), leaving comments, verbatim, math and every other occurrence untouched. Returns the
/// new text and the number of keys changed.
pub fn rename_citations(text: &str, from: &str, to: &str) -> (String, usize) {
    let lexed = crate::tex_lexer::lex(text);
    let visible = crate::tex_lexer::visible_text(text, &lexed);
    let mut out = String::with_capacity(text.len());
    let mut changed = 0;
    for (original, masked) in text.split_inclusive('\n').zip(visible.split_inclusive('\n')) {
        let (line, newline) = match original.strip_suffix('\n') {
            Some(line) => (line, true),
            None => (original, false),
        };
        let masked = masked.strip_suffix('\n').unwrap_or(masked);
        let mut edits: Vec<(usize, usize)> = Vec::new();
        for command in commands(masked) {
            if !command.name.contains("cite") {
                continue;
            }
            for (offset, key) in keys(&command.argument) {
                if key == from {
                    let start = command.start + offset;
                    edits.push((start, start + key.len()));
                }
            }
        }
        edits.sort_unstable();
        let mut next = 0;
        for (start, end) in edits {
            out.push_str(&line[next..start]);
            out.push_str(to);
            next = end;
            changed += 1;
        }
        out.push_str(&line[next..]);
        if newline {
            out.push('\n');
        }
    }
    (out, changed)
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

/// One command and where its argument starts in the scanned text.
pub struct Command {
    pub name: String,
    pub argument: String,
    /// Byte offset of the argument's first character in the scanned text.
    pub start: usize,
}

/// `\name` followed by optional `[...]` groups and one `{...}` argument.
pub fn commands(line: &str) -> Vec<Command> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('\\') {
        rest = &rest[start + 1..];
        let name: String = rest.chars().take_while(|ch| ch.is_ascii_alphabetic()).collect();
        if name.is_empty() {
            continue;
        }
        rest = &rest[name.len()..];
        // Starred forms (`\citet*{key}`) keep the star before optional arguments.
        rest = rest.strip_prefix('*').unwrap_or(rest);
        // Optional arguments, e.g. `\includegraphics[width=3cm]{plot}`.
        loop {
            let trimmed = rest.trim_start();
            if let Some(after) = trimmed.strip_prefix('[') {
                match after.find(']') {
                    Some(end) => rest = &after[end + 1..],
                    None => return found,
                }
            } else {
                rest = trimmed;
                break;
            }
        }
        let Some(argument) = rest.strip_prefix('{') else { continue };
        let Some(end) = argument.find('}') else { continue };
        // Offset of the argument inside the original line: everything before `argument`.
        let start = line.len() - rest.len() + 1;
        found.push(Command { name, argument: argument[..end].to_owned(), start });
        rest = &argument[end + 1..];
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn rename_changes_only_citation_keys_and_keeps_other_text() {
        let source = "See \\cite{old, other} and \\citep[see][p.~2]{ old }.\n% \\cite{old} in a comment\n\\ref{old}\n";
        let (renamed, count) = rename_citations(source, "old", "new");
        assert_eq!(count, 2);
        assert_eq!(renamed, "See \\cite{new, other} and \\citep[see][p.~2]{ new }.\n% \\cite{old} in a comment\n\\ref{old}\n");
        assert_eq!(rename_citations(&renamed, "old", "new"), (renamed, 0));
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
    fn typst_citations_skip_escapes_and_stop_at_punctuation() {
        assert_eq!(typst_citations("See @smith2020, @doe:2021 and \\@escaped."), vec!["smith2020", "doe:2021"]);
        assert!(typst_citations("no citations @ alone").is_empty());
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
        assert_eq!(rename_citations(source, "hidden", "new"), (source.to_owned(), 0));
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
