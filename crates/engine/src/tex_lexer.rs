//! Shared TeX lexical scanner for structural edits and preflight checks.
//!
//! It tracks the states those features need (comments, verbatim/listing, math delimiters,
//! environments and brace depth) and returns byte spans into the original UTF-8 source. This is
//! not a TeX parser: macros and arguments are still interpreted by each consumer.

pub(crate) const MATH_ENVIRONMENTS: [&str; 12] =
    ["equation", "equation*", "align", "align*", "gather", "gather*", "multline", "multline*", "displaymath", "eqnarray", "eqnarray*", "math"];
pub(crate) const VERBATIM_ENVIRONMENTS: [&str; 9] =
    ["verbatim", "verbatim*", "Verbatim", "Verbatim*", "BVerbatim", "LVerbatim", "lstlisting", "minted", "alltt"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MathKind {
    Inline,
    Display,
    Paren,
    Bracket,
    Environment,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TokenKind {
    Text,
    Command,
    Comment,
    Verbatim,
    Math(MathKind),
    EnvironmentBegin,
    EnvironmentEnd,
    RowBreak,
    Ampersand,
    OpenBrace,
    CloseBrace,
}

#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
    /// Brace depth before this token.
    pub depth: i32,
}

#[derive(Clone, Debug)]
pub(crate) struct MathSpan {
    pub start: usize,
    pub body_start: usize,
    pub body_end: usize,
    pub kind: MathKind,
}

#[derive(Clone, Debug)]
pub(crate) struct EnvironmentSpan {
    pub name: String,
    pub start: usize,
    pub begin_end: usize,
    pub body_end: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Lexed {
    pub tokens: Vec<Token>,
    pub math: Vec<MathSpan>,
    pub environments: Vec<EnvironmentSpan>,
}

impl Lexed {
    /// Spans hidden from prose/command scans: comments, verbatim-like regions and math.
    pub(crate) fn hidden_spans(&self) -> Vec<(usize, usize)> {
        self.tokens
            .iter()
            .filter(|token| matches!(token.kind, TokenKind::Comment | TokenKind::Verbatim | TokenKind::Math(_)))
            .map(|token| (token.start, token.end))
            .collect()
    }

    /// Spans hidden from prose checks: hidden regions plus command names (arguments stay).
    pub(crate) fn prose_spans(&self) -> Vec<(usize, usize)> {
        self.tokens
            .iter()
            .filter(|token| matches!(token.kind, TokenKind::Comment | TokenKind::Verbatim | TokenKind::Math(_) | TokenKind::Command))
            .map(|token| (token.start, token.end))
            .collect()
    }
}

/// Replaces spans with spaces while keeping byte length and newlines, so byte offsets and line
/// numbers stay valid on the original source.
pub(crate) fn mask_spans(text: &str, spans: &[(usize, usize)]) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for &(start, end) in spans {
        let start = start.min(bytes.len());
        let end = end.min(bytes.len());
        for byte in &mut bytes[start..end] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub(crate) fn visible_text(text: &str, lexed: &Lexed) -> String {
    mask_spans(text, &lexed.hidden_spans())
}

pub(crate) fn prose_text(text: &str, lexed: &Lexed) -> String {
    mask_spans(text, &lexed.prose_spans())
}

fn advance(text: &str, index: usize) -> usize {
    index + text[index..].chars().next().map_or(1, char::len_utf8)
}

fn trimmed_range(text: &str, start: usize, end: usize) -> Option<(usize, usize)> {
    let raw = &text[start..end];
    let leading = raw.len() - raw.trim_start().len();
    let trailing = raw.trim_end().len();
    if trailing <= leading || raw.trim().is_empty() {
        return None;
    }
    Some((start + leading, start + trailing))
}

/// Finds `needle` outside comments, honouring `\`-escaped characters.
fn find_unescaped(text: &str, from: usize, needle: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = from;
    while index < text.len() {
        match bytes[index] {
            b'%' => {
                while index < text.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'\\' => {
                if text[index..].starts_with(needle) {
                    return Some(index);
                }
                index += 1;
                if index < text.len() {
                    index = advance(text, index);
                }
            }
            _ => index = advance(text, index),
        }
    }
    None
}

fn find_dollar_close(text: &str, from: usize, double: bool) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = from;
    while index < text.len() {
        match bytes[index] {
            b'%' => {
                while index < text.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'\\' => {
                index += 1;
                if index < text.len() {
                    index = advance(text, index);
                }
            }
            b'$' => {
                if double {
                    if bytes.get(index + 1) == Some(&b'$') {
                        return Some(index);
                    }
                    index += 1;
                } else {
                    return Some(index);
                }
            }
            _ => index = advance(text, index),
        }
    }
    None
}

fn environment_tag(text: &str, index: usize, begin: bool) -> Option<(String, usize)> {
    let prefix = if begin { "\\begin{" } else { "\\end{" };
    let rest = text.get(index..)?;
    let rest = rest.strip_prefix(prefix)?;
    let close = rest.find('}')?;
    let name = &rest[..close];
    if name.is_empty() || name.contains(|ch: char| ch.is_whitespace() || matches!(ch, '\\' | '{' | '}')) {
        return None;
    }
    Some((name.to_owned(), index + prefix.len() + close + 1))
}

fn inline_verbatim_end(text: &str, index: usize) -> Option<usize> {
    let rest = text.get(index..)?.strip_prefix("\\verb")?;
    if rest.starts_with(|ch: char| ch.is_ascii_alphabetic()) {
        return None;
    }
    let rest = rest.strip_prefix('*').unwrap_or(rest);
    let delimiter = rest.chars().next()?;
    if matches!(delimiter, '\n' | '\r') {
        return None;
    }
    let content_start = text.len() - rest.len() + delimiter.len_utf8();
    let after = &text[content_start..];
    let line_end = after.find(['\n', '\r']).unwrap_or(after.len());
    let close = after[..line_end].find(delimiter);
    Some(close.map_or(content_start + line_end, |offset| content_start + offset + delimiter.len_utf8()))
}

fn find_math_environment_end(text: &str, from: usize, name: &str) -> Option<(usize, usize)> {
    let begin_tag = format!("\\begin{{{name}}}");
    let end_tag = format!("\\end{{{name}}}");
    let bytes = text.as_bytes();
    let mut index = from;
    let mut depth = 1usize;
    while index < text.len() {
        match bytes[index] {
            b'%' => {
                while index < text.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'\\' => {
                if text[index..].starts_with(&begin_tag) {
                    depth += 1;
                    index += begin_tag.len();
                } else if text[index..].starts_with(&end_tag) {
                    depth -= 1;
                    if depth == 0 {
                        return Some((index, index + end_tag.len()));
                    }
                    index += end_tag.len();
                } else {
                    index += 1;
                    if index < text.len() {
                        index = advance(text, index);
                    }
                }
            }
            _ => index = advance(text, index),
        }
    }
    None
}

pub(crate) fn lex(text: &str) -> Lexed {
    let bytes = text.as_bytes();
    let mut lexed = Lexed::default();
    let mut index = 0usize;
    let mut depth = 0i32;
    let mut stack: Vec<(String, usize, usize)> = Vec::new();
    while index < text.len() {
        match bytes[index] {
            b'%' => {
                let start = index;
                while index < text.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                lexed.tokens.push(Token { kind: TokenKind::Comment, start, end: index, depth });
            }
            b'$' => {
                let double = bytes.get(index + 1) == Some(&b'$');
                let open = if double { 2 } else { 1 };
                let body_start = index + open;
                if let Some(close) = find_dollar_close(text, body_start, double) {
                    let end = close + open;
                    let kind = if double { MathKind::Display } else { MathKind::Inline };
                    lexed.tokens.push(Token { kind: TokenKind::Math(kind), start: index, end, depth });
                    if let Some((trimmed_start, trimmed_end)) = trimmed_range(text, body_start, close) {
                        lexed.math.push(MathSpan { start: index, body_start: trimmed_start, body_end: trimmed_end, kind });
                    }
                    index = end;
                } else {
                    lexed.tokens.push(Token { kind: TokenKind::Text, start: index, end: index + open, depth });
                    index += open;
                }
            }
            b'\\' => {
                if let Some(end) = inline_verbatim_end(text, index) {
                    lexed.tokens.push(Token { kind: TokenKind::Verbatim, start: index, end, depth });
                    index = end;
                    continue;
                }
                if let Some((name, end_tag)) = environment_tag(text, index, true) {
                    if VERBATIM_ENVIRONMENTS.contains(&name.as_str()) {
                        let marker = format!("\\end{{{name}}}");
                        let end = text[end_tag..].find(&marker).map_or(text.len(), |offset| end_tag + offset + marker.len());
                        lexed.tokens.push(Token { kind: TokenKind::Verbatim, start: index, end, depth });
                        index = end;
                        continue;
                    }
                    if MATH_ENVIRONMENTS.contains(&name.as_str()) {
                        if let Some((body_end, end)) = find_math_environment_end(text, end_tag, &name) {
                            lexed.tokens.push(Token { kind: TokenKind::Math(MathKind::Environment), start: index, end, depth });
                            if let Some((trimmed_start, trimmed_end)) = trimmed_range(text, end_tag, body_end) {
                                lexed.math.push(MathSpan {
                                    start: index,
                                    body_start: trimmed_start,
                                    body_end: trimmed_end,
                                    kind: MathKind::Environment,
                                });
                            }
                            index = end;
                            continue;
                        }
                    } else {
                        lexed.tokens.push(Token { kind: TokenKind::EnvironmentBegin, start: index, end: end_tag, depth });
                        stack.push((name, index, end_tag));
                        index = end_tag;
                        continue;
                    }
                }
                if let Some((name, end_tag)) = environment_tag(text, index, false) {
                    lexed.tokens.push(Token { kind: TokenKind::EnvironmentEnd, start: index, end: end_tag, depth });
                    if let Some(position) = stack.iter().rposition(|(open, _, _)| *open == name) {
                        let (_, start, begin_end) = stack.remove(position);
                        stack.truncate(position);
                        lexed.environments.push(EnvironmentSpan { name, start, begin_end, body_end: index, end: end_tag });
                    }
                    index = end_tag;
                    continue;
                }
                if text[index..].starts_with("\\(") || text[index..].starts_with("\\[") {
                    let (close, kind) = if text[index..].starts_with("\\[") { ("\\]", MathKind::Bracket) } else { ("\\)", MathKind::Paren) };
                    let body_start = index + 2;
                    if let Some(offset) = find_unescaped(text, body_start, close) {
                        let end = offset + close.len();
                        lexed.tokens.push(Token { kind: TokenKind::Math(kind), start: index, end, depth });
                        if let Some((trimmed_start, trimmed_end)) = trimmed_range(text, body_start, offset) {
                            lexed.math.push(MathSpan { start: index, body_start: trimmed_start, body_end: trimmed_end, kind });
                        }
                        index = end;
                        continue;
                    }
                }
                if bytes.get(index + 1) == Some(&b'\\') {
                    lexed.tokens.push(Token { kind: TokenKind::RowBreak, start: index, end: index + 2, depth });
                    index += 2;
                    continue;
                }
                let mut end = index + 1;
                while end < text.len() && (bytes[end].is_ascii_alphabetic() || bytes[end] == b'@') {
                    end += 1;
                }
                if end == index + 1 && end < text.len() {
                    end = advance(text, end);
                }
                lexed.tokens.push(Token { kind: TokenKind::Command, start: index, end, depth });
                index = end;
            }
            b'{' => {
                lexed.tokens.push(Token { kind: TokenKind::OpenBrace, start: index, end: index + 1, depth });
                depth += 1;
                index += 1;
            }
            b'}' => {
                lexed.tokens.push(Token { kind: TokenKind::CloseBrace, start: index, end: index + 1, depth });
                depth = (depth - 1).max(0);
                index += 1;
            }
            b'&' => {
                lexed.tokens.push(Token { kind: TokenKind::Ampersand, start: index, end: index + 1, depth });
                index += 1;
            }
            _ => {
                let start = index;
                index += 1;
                while index < text.len() && !matches!(bytes[index], b'%' | b'$' | b'\\' | b'{' | b'}' | b'&') {
                    index += 1;
                }
                lexed.tokens.push(Token { kind: TokenKind::Text, start, end: index, depth });
            }
        }
    }
    lexed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_tracks_comments_verbatim_math_and_nested_environments() {
        let text = "a % c &\n\\verb|\\begin{x} & $| $x & y$ \\(a & b\\) \\[c & d\\]\n\\begin{outer}\\begin{inner}\\end{inner}\\end{outer}\n\\begin{lstlisting}\n\\begin{tabular}{ll}a & b\\end{tabular}\n\\end{lstlisting}\n";
        let lexed = lex(text);
        assert!(lexed.tokens.iter().any(|token| token.kind == TokenKind::Comment));
        assert_eq!(lexed.tokens.iter().filter(|token| token.kind == TokenKind::Verbatim).count(), 2);
        assert_eq!(lexed.math.len(), 3);
        assert_eq!(lexed.environments.len(), 2);
        assert!(lexed.environments.iter().any(|env| env.name == "inner"));
        assert!(lexed.tokens.iter().filter(|token| token.kind == TokenKind::Ampersand).all(|token| token.depth == 0));
        let masked = visible_text(text, &lexed);
        assert_eq!(masked.len(), text.len());
        assert_eq!(masked.matches('\n').count(), text.matches('\n').count());
        assert!(!masked.contains("\\begin{x}") && masked.contains("a"));
    }

    #[test]
    fn escaped_percent_and_unicode_offsets_stay_on_char_boundaries() {
        let text = "Tiếng Việt 50\\% \\verb|%| é & x\n";
        let lexed = lex(text);
        for token in &lexed.tokens {
            assert!(text.is_char_boundary(token.start) && text.is_char_boundary(token.end), "{token:?}");
        }
        let ampersand = lexed.tokens.iter().find(|token| token.kind == TokenKind::Ampersand).unwrap();
        assert_eq!(&text[ampersand.start..ampersand.end], "&");
        assert!(lexed.tokens.iter().any(|token| token.kind == TokenKind::Verbatim));
    }
}
