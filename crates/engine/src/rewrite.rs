//! Protected-token analysis and request text for selected-text rewriting (A2).
//!
//! The model may change prose. It must not change numbers, math, citation keys or labels; the app
//! checks that locally before offering an Apply button.

use pho_typeset_project::FileKind;

pub(crate) const MAX_SELECTION: usize = 4000;
const MAX_PROTECTED: usize = 40;

const MATH_ENVIRONMENTS: &[&str] = &["equation", "align", "math", "displaymath", "eqnarray", "gather", "multline", "flalign", "alignat"];
const REF_COMMANDS: &[&str] = &["ref", "eqref", "pageref", "autoref", "cref", "Cref", "label", "input", "include"];

#[derive(Default)]
struct Protected {
    tokens: Vec<String>,
    numbers: Vec<String>,
    // Environment order matters (for example alignment/numbering). Keep the
    // existing multiset policy for inline math, numbers, references and Typst.
    math_environments: Vec<String>,
}

pub(crate) fn preview(kind: FileKind, action: &str, text: &str) -> std::result::Result<String, String> {
    if text.trim().is_empty() {
        return Err("select some text first".into());
    }
    if text.chars().count() > MAX_SELECTION {
        return Err(format!("select at most {MAX_SELECTION} characters"));
    }
    let protected = analyze(text, kind)?;
    let task = match action {
        "grammar" => "Fix grammar, spelling and punctuation without changing the meaning or tone.",
        "concise" => "Make the passage more concise without changing the meaning.",
        _ => return Err("unknown rewrite action".into()),
    };
    let mut tokens = protected.tokens.iter().chain(protected.numbers.iter()).take(MAX_PROTECTED).cloned().collect::<Vec<_>>();
    if tokens.len() == MAX_PROTECTED {
        tokens.push("…".into());
    }
    Ok(format!(
        "Task: {task}\nFormat: {}\n\nPassage:\n<<<\n{text}\n>>>\n\nPreserve every number, math expression, citation key and label exactly. Do not add or remove any of them. Return only the edited passage, without quotes, commentary or Markdown fences.\nProtected tokens: {}",
        match kind {
            FileKind::Typst => "Typst",
            _ => "LaTeX",
        },
        tokens.join(" | "),
    ))
}

pub(crate) fn violations(original: &str, replacement: &str, kind: FileKind) -> std::result::Result<Vec<String>, String> {
    let before = analyze(original, kind)?;
    let after = analyze(replacement, kind)?;
    let mut out = Vec::new();
    compare(&before.tokens, &after.tokens, "protected content", &mut out);
    if out.is_empty() && before.math_environments != after.math_environments {
        out.push("protected math environment order changed".into());
    }
    compare(&before.numbers, &after.numbers, "number", &mut out);
    out.truncate(6);
    Ok(out)
}

pub(crate) fn clean(mut reply: &str) -> String {
    reply = reply.trim();
    if reply.starts_with("```") {
        if let Some(newline) = reply.find('\n') {
            reply = &reply[newline + 1..];
        }
        if let Some(end) = reply.rfind("```") {
            reply = &reply[..end];
        }
    }
    reply.trim().to_string()
}

fn compare(before: &[String], after: &[String], label: &str, out: &mut Vec<String>) {
    let mut before = before.to_vec();
    let mut after = after.to_vec();
    before.sort();
    after.sort();
    let mut i = 0;
    let mut j = 0;
    while i < before.len() || j < after.len() {
        match (before.get(i), after.get(j)) {
            (Some(a), Some(b)) if a == b => {
                i += 1;
                j += 1;
            }
            (Some(a), Some(b)) if a < b => {
                out.push(format!("{label} removed or changed: {}", clip(a)));
                i += 1;
            }
            (_, Some(b)) => {
                out.push(format!("{label} added or changed: {}", clip(b)));
                j += 1;
            }
            (Some(a), None) => {
                out.push(format!("{label} removed or changed: {}", clip(a)));
                i += 1;
            }
            (None, None) => break,
        }
    }
}

fn analyze(text: &str, kind: FileKind) -> std::result::Result<Protected, String> {
    let mut protected = Protected::default();
    match kind {
        FileKind::Typst => typst_tokens(text, &mut protected.tokens)?,
        _ => latex_tokens(text, &mut protected.tokens, &mut protected.math_environments)?,
    }
    number_tokens(text, &mut protected.numbers);
    Ok(protected)
}

// Exact literal spellings only: the established base allowlist or one star.
// This is protection of source bytes, not a claim that a TeX class defines
// every starred spelling. Other/dynamically expanded commands are not lexed.
fn is_math_environment(name: &str) -> bool {
    MATH_ENVIRONMENTS.contains(&name.strip_suffix('*').unwrap_or(name))
}

struct EnvironmentTag<'a> {
    begin: bool,
    name: &'a str,
    end: usize,
}

/// Read a literal begin/end control word and its braced environment name.
/// Tex control-word whitespace/comments before the argument are harmless,
/// but malformed or nonliteral names are ambiguous in a selected passage.
fn environment_tag(text: &str, start: usize, allow_inert_bare: bool) -> std::result::Result<Option<EnvironmentTag<'_>>, String> {
    let rest = &text[start..];
    let (begin, mut tail) = if let Some(after) = rest.strip_prefix("\\begin") {
        (true, after)
    } else if let Some(after) = rest.strip_prefix("\\end") {
        (false, after)
    } else {
        return Ok(None);
    };
    if tail.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '@') {
        return Ok(None);
    }
    loop {
        tail = tail.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
        if !tail.starts_with('%') {
            break;
        }
        let Some(newline) = tail.find(['\r', '\n']) else {
            return if allow_inert_bare { Ok(None) } else { Err("the selection has an incomplete environment marker".into()) };
        };
        tail = &tail[newline + 1..];
    }
    let Some(body) = tail.strip_prefix('{') else {
        // A bare command in a proven inert lexical context is an ordinary
        // example, not an environment argument. Never excuse malformed braces
        // or any literal math tag with this exception.
        return if allow_inert_bare { Ok(None) } else { Err("the selection has an incomplete or nonliteral environment marker".into()) };
    };
    let Some(close) = body.find('}') else {
        return Err(if begin { "the selection has an unterminated \\begin{".into() } else { "the selection has an unterminated \\end{".into() });
    };
    let name = &body[..close];
    if name.is_empty() || name.chars().any(|ch| ch.is_whitespace() || matches!(ch, '\\' | '{' | '}' | '%')) {
        return Err("the selection has a malformed or nonliteral environment name".into());
    }
    if !is_math_environment(name) && MATH_ENVIRONMENTS.contains(&name.trim_matches('*')) {
        return Err("the selection has a malformed starred math environment name".into());
    }
    Ok(Some(EnvironmentTag { begin, name, end: text.len() - body.len() + close + 1 }))
}

// A matching literal closing tag must end the complete span, not a substring
// in a line comment, escaped command or nested environment. Balanced inner
// structures (e.g. matrix/aligned) belong to the protected outer bytes.
// Reject ambiguous/malformed nesting and verbatim-like content, not a partial
// protected token. This is deliberately not TeX macro evaluation.
fn math_environment_end(text: &str, mut i: usize, name: &str) -> std::result::Result<usize, String> {
    let mut stack = vec![name];
    while i < text.len() {
        let rest = &text[i..];
        if rest.starts_with('%') {
            i += rest.find(['\r', '\n']).unwrap_or(rest.len());
        } else if rest.starts_with('\\') {
            if let Some(tag) = environment_tag(text, i, false)? {
                if tag.begin {
                    if is_math_environment(tag.name) || crate::tex_lexer::VERBATIM_ENVIRONMENTS.contains(&tag.name) {
                        return Err("the selection has ambiguous nested math or verbatim content".into());
                    }
                    stack.push(tag.name);
                } else {
                    if stack.pop() != Some(tag.name) {
                        return Err(format!("the selection has a mismatched end in the {name} environment"));
                    }
                    if stack.is_empty() {
                        return Ok(tag.end);
                    }
                }
                i = tag.end;
            } else {
                if is_inline_verbatim_command(rest) {
                    return Err("the selection has ambiguous verbatim content in a math environment".into());
                }
                // Consume the escaped character (including an escaped '%' or
                // the second slash of '\\'), so it cannot own a closing tag.
                i += 1;
                if i < text.len() {
                    i += text[i..].chars().next().map_or(1, char::len_utf8);
                }
            }
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    Err(format!("the selection has an unclosed {name} environment"))
}

fn is_escaped(text: &str, index: usize) -> bool {
    let head = &text[..index];
    !(head.len() - head.trim_end_matches('\\').len()).is_multiple_of(2)
}

fn is_inline_verbatim_command(rest: &str) -> bool {
    rest.strip_prefix("\\verb").is_some_and(|after| !after.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '@'))
}

// Only accept unmistakable, closed, same-line inline verbatim delimiters for an
// inert-bare-marker exception. This recognises the lexical bounds, not package
// semantics. Return None for ambiguous forms rather than guessing.
fn checked_inline_verbatim_end(text: &str, start: usize) -> Option<usize> {
    let rest = text[start..].strip_prefix("\\verb")?;
    let rest = rest.strip_prefix('*').unwrap_or(rest);
    let delimiter = rest.chars().next()?;
    if !delimiter.is_ascii_punctuation() || matches!(delimiter, '\\' | '{' | '}') {
        return None;
    }
    let body = &rest[delimiter.len_utf8()..];
    let line_end = body.find(['\r', '\n']).unwrap_or(body.len());
    let close = body[..line_end].find(delimiter)?;
    Some(text.len() - body.len() + close + delimiter.len_utf8())
}

// Find literal environment ownership independently of the legacy inline math
// and citation scan. That scan may jump over bytes (notably dollar signs inside
// comments). A supported marker must not disappear just because another token
// consumes its start, and malformed markers must not evade analysis that way.
fn math_environment_spans(text: &str) -> std::result::Result<Vec<(usize, usize)>, String> {
    let mut spans = Vec::new();
    let mut i = 0;
    let mut comment_end = 0;
    let mut inline_literal_end = 0;
    let mut has_literal_verbatim = false;
    let mut ambiguous_literal_context = false;
    while i < text.len() {
        let rest = &text[i..];
        let in_inline_literal = i < inline_literal_end;
        if !in_inline_literal && i >= comment_end && rest.starts_with('%') && !is_escaped(text, i) {
            comment_end = i + rest.find(['\r', '\n']).unwrap_or(rest.len());
        }
        if rest.starts_with('\\') {
            // A bare \end example in a real comment or exact same-line \verb
            // is unrelated to math. Inspect even these bytes for braced tags;
            // never let ambiguous block/unterminated verbatim context establish
            // an inert exception, or a literal % comment out subsequent code.
            let allow_inert_bare = in_inline_literal || (i < comment_end && !ambiguous_literal_context);
            if let Some(tag) = environment_tag(text, i, allow_inert_bare)? {
                let active = !in_inline_literal && i >= comment_end && !is_escaped(text, i);
                if is_math_environment(tag.name) {
                    if !active {
                        return Err("the selection has an ambiguous commented, escaped or verbatim math environment marker".into());
                    }
                    if !tag.begin {
                        return Err(format!("the selection has an unmatched end of the {} environment", tag.name));
                    }
                    let end = math_environment_end(text, tag.end, tag.name)?;
                    spans.push((i, end));
                    // Comments and escaped/fake markers inside this span are
                    // already kept byte-for-byte by the complete outer token.
                    i = end;
                    continue;
                }
                if active && crate::tex_lexer::VERBATIM_ENVIRONMENTS.contains(&tag.name) {
                    has_literal_verbatim = true;
                    // Block terminators are package-specific. Do not trust any
                    // later comment/inline inference for the bare exception.
                    ambiguous_literal_context = true;
                }
            } else if !in_inline_literal && is_inline_verbatim_command(rest) && i >= comment_end && !is_escaped(text, i) {
                has_literal_verbatim = true;
                if !ambiguous_literal_context {
                    if let Some(end) = checked_inline_verbatim_end(text, i) {
                        inline_literal_end = end;
                    } else {
                        ambiguous_literal_context = true;
                    }
                }
            }
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    // Literal verbatim-like constructs have package-specific delimiter/end
    // rules. Do not guess whether a selected math marker is active in such a
    // mixed passage: fail closed even when the two appear separate. This
    // prevents moving identical math bytes into \verb or a listing. Passages
    // without recognized math environments keep the previous token comparison
    // policy, subject to the narrow malformed/partial marker refusal.
    if has_literal_verbatim && !spans.is_empty() {
        return Err("the selection mixes math environments with literal verbatim content".into());
    }
    Ok(spans)
}

fn latex_tokens(text: &str, out: &mut Vec<String>, math_environments: &mut Vec<String>) -> std::result::Result<(), String> {
    let mut spans = math_environment_spans(text)?.into_iter().peekable();
    let mut i = 0;
    while i < text.len() {
        if let Some(&(start, end)) = spans.peek() {
            if i > start {
                return Err("another protected token overlaps a math environment marker".into());
            }
            if i == start {
                let token = text[start..end].to_string();
                math_environments.push(token.clone());
                out.push(token);
                let _ = spans.next();
                i = end;
                continue;
            }
        }
        let rest = &text[i..];
        if let Some(after) = rest.strip_prefix("$$") {
            let Some(end) = after.find("$$") else { return Err("the selection has an unclosed $$ math block".into()) };
            let end = i + 2 + end + 2;
            out.push(text[i..end].to_string());
            i = end;
        } else if let Some(after) = rest.strip_prefix('$') {
            let Some(end) = after.find('$') else { return Err("the selection has an unclosed $ math block".into()) };
            let end = i + 1 + end + 1;
            out.push(text[i..end].to_string());
            i = end;
        } else if let Some(after) = rest.strip_prefix("\\(") {
            let Some(end) = after.find("\\)") else { return Err("the selection has an unclosed \\( \\) math block".into()) };
            let end = i + 2 + end + 2;
            out.push(text[i..end].to_string());
            i = end;
        } else if let Some(after) = rest.strip_prefix("\\[") {
            let Some(end) = after.find("\\]") else { return Err("the selection has an unclosed \\[ \\] math block".into()) };
            let end = i + 2 + end + 2;
            out.push(text[i..end].to_string());
            i = end;
        } else if rest.starts_with('\\') {
            if let Some((token, end)) = command_token(text, i) {
                out.push(token);
                i = end;
            } else {
                i += 1;
            }
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    // A legacy token may consume the rest of the selected passage, so verify
    // that every independently validated environment span had an owner.
    if spans.next().is_some() {
        return Err("another protected token overlaps a math environment marker".into());
    }
    Ok(())
}

fn typst_tokens(text: &str, out: &mut Vec<String>) -> std::result::Result<(), String> {
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if let Some(after) = rest.strip_prefix('$') {
            let Some(end) = after.find('$') else { return Err("the selection has an unclosed $ math block".into()) };
            let end = i + 1 + end + 1;
            out.push(text[i..end].to_string());
            i = end;
        } else if rest.starts_with('@') {
            let end = rest
                .char_indices()
                .skip(1)
                .find(|(_, c)| !(c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')))
                .map_or(text.len(), |(offset, _)| i + offset);
            out.push(text[i..end].to_string());
            i = end;
        } else if rest.starts_with('<') {
            let Some(end) = rest.find('>') else {
                i += 1;
                continue;
            };
            out.push(text[i..i + end + 1].to_string());
            i += end + 1;
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    Ok(())
}

fn command_token(text: &str, start: usize) -> Option<(String, usize)> {
    let rest = &text[start + 1..];
    let name_end = rest.char_indices().take_while(|(_, c)| c.is_ascii_alphabetic() || *c == '@').map(|(offset, c)| offset + c.len_utf8()).last()?;
    let name = &rest[..name_end];
    if !name.starts_with("cite") && !REF_COMMANDS.contains(&name) {
        return None;
    }
    let brace = text[start + 1 + name_end..].find('{')? + start + 1 + name_end;
    let close = text[brace..].find('}')? + brace;
    Some((text[start..=close].to_string(), close + 1))
}

fn number_tokens(text: &str, out: &mut Vec<String>) {
    let mut i = 0;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap_or(' ');
        if ch.is_ascii_digit() {
            let mut end = i + 1;
            while end < text.len() {
                let next = text[end..].chars().next().unwrap_or(' ');
                if next.is_ascii_digit() {
                    end += 1;
                } else if matches!(next, '.' | ',') && text[end + 1..].chars().next().is_some_and(|c| c.is_ascii_digit()) {
                    end += 2;
                } else {
                    break;
                }
            }
            out.push(text[i..end].to_string());
            i = end;
        } else {
            i += ch.len_utf8();
        }
    }
}

fn clip(text: &str) -> String {
    text.chars().take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_can_change_but_numbers_math_citations_and_labels_cannot() {
        let original = "We use 3.5 kg at $x^2$ in \\cite{smith2020}, see \\label{fig:one}.";
        let good = "At 3.5 kg and $x^2$, we cite \\cite{smith2020}; see \\label{fig:one}.";
        assert!(violations(original, good, FileKind::Tex).unwrap().is_empty());
        let number = "We use 3 kg at $x^2$ in \\cite{smith2020}, see \\label{fig:one}.";
        assert!(violations(original, number, FileKind::Tex).unwrap().iter().any(|v| v.contains("number")));
        let math = "We use 3.5 kg at $x$ in \\cite{smith2020}, see \\label{fig:one}.";
        assert!(violations(original, math, FileKind::Tex).unwrap().iter().any(|v| v.contains("protected")));
        let cite = "We use 3.5 kg at $x^2$ in \\cite{jones2021}, see \\label{fig:one}.";
        assert!(violations(original, cite, FileKind::Tex).unwrap().iter().any(|v| v.contains("protected")));
    }

    #[test]
    fn starred_math_environments_are_exact_protected_spans() {
        for &base in MATH_ENVIRONMENTS {
            let name = format!("{base}*");
            let span = format!("\\begin{{{name}}} x=y \\end{{{name}}}");
            let original = format!("Prose before. {span} Prose after.");
            let good = format!("Concise prose. {span}");
            let preview = preview(FileKind::Tex, "grammar", &original).unwrap();
            assert!(preview.rsplit_once("Protected tokens: ").unwrap().1.contains(span.as_str()), "{name}");
            assert!(violations(&original, &good, FileKind::Tex).unwrap().is_empty(), "{name}");
            for bad in [original.replace("x=y", "x=z"), original.replace(span.as_str(), ""), original.replace(name.as_str(), base)] {
                assert!(!violations(&original, &bad, FileKind::Tex).unwrap().is_empty(), "changed or missing {name}: {bad}");
            }
        }
    }

    #[test]
    fn math_environment_sequence_is_preserved_with_other_protected_tokens_unchanged() {
        let a = r"\begin{align*} x=y \end{align*}";
        let b = r"\begin{equation} p=q \end{equation}";
        let original = format!("Old prose $z$ and \\cite{{ref}}. {a} middle {b}");
        let good = format!("\\cite{{ref}} explains $z$. {a} {b}");
        assert!(violations(&original, &good, FileKind::Tex).unwrap().is_empty());
        let swapped = format!("Old prose $z$ and \\cite{{ref}}. {b} {a}");
        assert!(!violations(&original, &swapped, FileKind::Tex).unwrap().is_empty());
    }

    #[test]
    fn incomplete_mismatched_or_ambiguous_math_environment_markers_fail_closed() {
        for malformed in [
            r"\begin",
            r"\end",
            r"\begin{align*}",
            r"\begin{align*",
            r"\begin{align*} x % \end{align*}",
            r"\begin{align*} x \\end{align*}",
            r"\end{align*}",
            r"\end{align*",
            r"\begin{align*} x \end{align}",
            r"\begin{align} x \end{align*}",
            r"\begin{align*} x \end{gather*} \end{align*}",
            r"\begin{align*} \begin{matrix} x \end{align*}",
            r"\begin{align*} \begin{align*} x \end{align*}",
            r"\begin{align**} x \end{align**}",
            r"\begin{align *} x \end{align *}",
            r"\begin{align*} \verb|\end{align*}|",
            r"% \begin{align*} x \end{align*}",
            r"\\begin{align*} x \\end{align*}",
        ] {
            assert!(preview(FileKind::Tex, "grammar", malformed).is_err(), "{malformed}");
            assert!(violations(malformed, malformed, FileKind::Tex).is_err(), "{malformed}");
            assert!(violations("Ordinary prose.", malformed, FileKind::Tex).is_err(), "{malformed}");
        }
        // A non-math literal environment is not newly protected or required
        // to be contained within a selected passage.
        assert!(preview(FileKind::Tex, "grammar", r"\begin{itemize} Prose.").is_ok());
        assert!(preview(FileKind::Tex, "grammar", r"Prose. \end{itemize}").is_ok());
    }

    #[test]
    fn math_environment_scanning_ignores_fake_ends_and_keeps_exact_nested_bytes() {
        let span = "\\begin % marker comment\n {align*}\n  x=y % \\end{align*}\n  \\\\end{align*}\n  \\begin{matrix} a & b \\\\ c & d \\end{matrix}\n\\end \t{align*}";
        let original = format!("Résumé. {span} Details.");
        let good = format!("Résumé and details: {span}");
        assert!(violations(&original, &good, FileKind::Tex).unwrap().is_empty());
        let changed = original.replace("a & b", "a & c");
        assert!(!violations(&original, &changed, FileKind::Tex).unwrap().is_empty());
        let commented = format!("% {span}");
        assert!(violations(&original, &commented, FileKind::Tex).is_err());
    }

    #[test]
    fn math_environment_markers_cannot_be_hidden_by_other_protected_tokens() {
        // The legacy dollar scan would consume each pair of comment dollars
        // (including one environment marker) and leave x=y as unprotected prose.
        let hidden = "% $\n\\begin{align*} % $\nx=y\n% $\n\\end{align*}\n% $";
        assert!(preview(FileKind::Tex, "grammar", hidden).is_err());
        assert!(violations(hidden, &hidden.replace("x=y", "x=z"), FileKind::Tex).is_err());
        for ambiguous in [
            r"\cite \begin{align*} x=y \end{align*}",
            r"\(\begin{align*} x=y \end{align*}\)",
            r"\[\begin{align*} x=y \end{align*}\]",
            r"$\begin{align*$",
            r"$\end{align*$",
            r"$\\begin{align*} x=y \end{align*}$",
            r"$% \begin{align*} x=y \end{align*}$",
            r"$\end{align*}$",
        ] {
            assert!(preview(FileKind::Tex, "grammar", ambiguous).is_err(), "{ambiguous}");
            assert!(violations(ambiguous, ambiguous, FileKind::Tex).is_err(), "{ambiguous}");
        }
        let span = r"\begin{align*} x=y \end{align*}";
        let original = format!("Prose $z$ before. {span} after.");
        let good = format!("Concise prose. {span} and $z$.");
        assert!(violations(&original, &good, FileKind::Tex).unwrap().is_empty());
    }

    #[test]
    fn math_environment_ownership_with_literal_verbatim_context_fails_closed() {
        let span = r"\begin{align*} x=y \end{align*}";
        let original = format!("Old prose. {span}");
        for wrapper in [format!(r"\verb|{span}|"), format!(r"\verb*+{span}+"), format!(r"\verb|literal| {span}")] {
            let ambiguous = format!("Old prose. {wrapper}");
            assert!(preview(FileKind::Tex, "grammar", &ambiguous).is_err(), "{wrapper}");
            assert!(violations(&original, &ambiguous, FileKind::Tex).is_err(), "{wrapper}");
        }
        for name in crate::tex_lexer::VERBATIM_ENVIRONMENTS {
            let ambiguous = format!("Old prose. \\begin{{{name}}}\n{span}\n\\end{{{name}}}");
            assert!(preview(FileKind::Tex, "grammar", &ambiguous).is_err(), "{name}");
            assert!(violations(&original, &ambiguous, FileKind::Tex).is_err(), "{name}");
        }
        // No supported environment marker: retain the previous inline/citation/
        // number multiset semantics even in a passage containing literal verbatim.
        let original = r"Old prose \verb|literal| contains $x$ and \cite{ref} at 3 kg.";
        let good = r"Concise prose at 3 kg with \cite{ref} and $x$: \verb|literal|.";
        assert!(violations(original, good, FileKind::Tex).unwrap().is_empty());
        // Comments that merely mention \verb do not make an otherwise supported
        // environment inert; literal active ownership is still verified.
        let good = format!("% mention \\verb\nNew prose. {span}");
        assert!(violations(&format!("Old prose. {span}"), &good, FileKind::Tex).unwrap().is_empty());
    }

    #[test]
    fn inert_bare_markers_keep_the_old_no_math_environment_token_policy() {
        for (original, good) in [
            (r"Use \verb|\end| to close an environment.", r"Close an environment with \verb|\end|."),
            (r"Use \verb*+\begin+ before the content.", r"Start with \verb*+\begin+."),
            ("% type \\end here\nProse.", "% type \\end here\nConcise prose."),
            ("% type \\begin", "% mention \\begin"),
            (r"Use \verb|% \end| here with $x$.", r"With $x$, use \verb|% \end| here."),
        ] {
            assert!(preview(FileKind::Tex, "grammar", original).is_ok(), "{original}");
            assert!(violations(original, good, FileKind::Tex).unwrap().is_empty(), "{good}");
        }
        // Only an inert *bare* marker may be ignored. Do not hide even a
        // malformed braced marker in a comment or an exact inline literal.
        for ambiguous in [
            r"\verb|\end{align*}|",
            r"\verb|\begin{align*|",
            r"\verb*+\end{align*+",
            "% type \\end{align*\nProse.",
            "% \\begin\n{align*}",
            r"\verb|%| \end",
            r"\verb|% \end| \begin",
            r"\verb|% \end| \end{align*}",
            r"\verb \end",
            r"\begin{verbatim} % \end{verbatim} \end",
        ] {
            assert!(preview(FileKind::Tex, "grammar", ambiguous).is_err(), "{ambiguous}");
            assert!(violations(ambiguous, ambiguous, FileKind::Tex).is_err(), "{ambiguous}");
        }
    }

    #[test]
    fn typst_citations_labels_and_unclosed_math_are_checked() {
        let original = "See @smith2020 and <fig:one> with $x$.";
        let good = "With $x$, see @smith2020 and <fig:one>.";
        assert!(violations(original, good, FileKind::Typst).unwrap().is_empty());
        let changed = "See @smith2021 and <fig:one> with $x$.";
        assert!(!violations(original, changed, FileKind::Typst).unwrap().is_empty());
        assert!(preview(FileKind::Typst, "grammar", "unclosed $x").is_err());
    }

    #[test]
    fn preview_is_bounded_and_cleans_code_fences() {
        assert!(preview(FileKind::Tex, "grammar", &"x".repeat(MAX_SELECTION + 1)).is_err());
        assert_eq!(clean("```latex\nHello.\n```"), "Hello.");
    }

    #[test]
    fn an_unterminated_begin_fails_the_analysis_instead_of_stopping_early() {
        assert!(preview(FileKind::Tex, "grammar", "\\begin{equation}").is_err());
        assert!(violations("\\begin{", "\\begin{", FileKind::Tex).is_err());
    }
}
