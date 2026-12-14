//! Byte ranges for the formulas and graphics of a LaTeX document, so structured edits touch
//! only the formula body or image path and keep every other byte (delimiters, options, comments).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MathKind {
    Inline,
    Display,
    Paren,
    Bracket,
    Environment,
}

#[derive(Debug)]
pub struct Math {
    /// The whole formula starts here (delimiters included).
    pub start: usize,
    /// The trimmed formula body inside the delimiters.
    pub body_start: usize,
    pub body_end: usize,
    pub kind: MathKind,
}

#[derive(Debug)]
pub struct Graphic {
    /// The whole `\includegraphics` command.
    pub start: usize,
    pub end: usize,
    /// The trimmed path, inside `\detokenize{…}` when used.
    pub path_start: usize,
    pub path_end: usize,
    pub path: String,
}

const ENVIRONMENTS: [&str; 12] =
    ["equation", "equation*", "align", "align*", "gather", "gather*", "multline", "multline*", "displaymath", "eqnarray", "eqnarray*", "math"];

fn trimmed_range(text: &str, start: usize, end: usize) -> Option<(usize, usize)> {
    let raw = &text[start..end];
    let leading = raw.len() - raw.trim_start().len();
    let trailing = raw.trim_end().len();
    if trailing <= leading || raw.trim().is_empty() {
        return None;
    }
    Some((start + leading, start + trailing))
}

fn advance(text: &str, index: usize) -> usize {
    index + text[index..].chars().next().map_or(1, char::len_utf8)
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

/// Inline `$…$`, display `$$…$$`, `\(…\)`, `\[…\]` and math environments in document order.
pub fn math(text: &str) -> Vec<Math> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index < text.len() {
        match bytes[index] {
            b'%' => {
                while index < text.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'\\' => {
                let rest = &text[index..];
                if rest.starts_with("\\begin{")
                    && let Some(close) = rest.find('}')
                {
                    let name = &rest[7..close];
                    if ENVIRONMENTS.contains(&name) {
                        let body_start = index + close + 1;
                        let end_tag = format!("\\end{{{name}}}");
                        if let Some(offset) = find_unescaped(text, body_start, &end_tag)
                            && let Some((trimmed_start, trimmed_end)) = trimmed_range(text, body_start, offset)
                        {
                            found.push(Math { start: index, body_start: trimmed_start, body_end: trimmed_end, kind: MathKind::Environment });
                            index = offset + end_tag.len();
                            continue;
                        }
                    }
                } else if rest.starts_with("\\[") || rest.starts_with("\\(") {
                    let (close, kind) = if rest.starts_with("\\[") { ("\\]", MathKind::Bracket) } else { ("\\)", MathKind::Paren) };
                    let body_start = index + 2;
                    if let Some(offset) = find_unescaped(text, body_start, close)
                        && let Some((trimmed_start, trimmed_end)) = trimmed_range(text, body_start, offset)
                    {
                        found.push(Math { start: index, body_start: trimmed_start, body_end: trimmed_end, kind });
                        index = offset + close.len();
                        continue;
                    }
                }
                index += 1;
                if index < text.len() {
                    index = advance(text, index);
                }
            }
            b'$' => {
                let double = bytes.get(index + 1) == Some(&b'$');
                let open = if double { 2 } else { 1 };
                let body_start = index + open;
                if let Some(offset) = find_dollar_close(text, body_start, double) {
                    let body_end = offset;
                    if let Some((trimmed_start, trimmed_end)) = trimmed_range(text, body_start, body_end) {
                        found.push(Math {
                            start: index,
                            body_start: trimmed_start,
                            body_end: trimmed_end,
                            kind: if double { MathKind::Display } else { MathKind::Inline },
                        });
                    }
                    index = offset + open;
                } else {
                    index = body_start;
                }
            }
            _ => index = advance(text, index),
        }
    }
    found
}

fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open;
    while index < text.len() {
        match text.as_bytes()[index] {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            b'\\' => {
                index += 1;
                if index < text.len() {
                    index = advance(text, index);
                }
                continue;
            }
            _ => {}
        }
        index = advance(text, index);
    }
    None
}

fn matching_bracket(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut brace = 0usize;
    let mut index = open;
    while index < text.len() {
        match text.as_bytes()[index] {
            b'[' if brace == 0 => depth += 1,
            b']' if brace == 0 => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            b'{' => brace += 1,
            b'}' => brace = brace.saturating_sub(1),
            b'\\' => {
                index += 1;
                if index < text.len() {
                    index = advance(text, index);
                }
                continue;
            }
            _ => {}
        }
        index = advance(text, index);
    }
    None
}

/// `\includegraphics[opts]{path}` (and `\detokenize{path}`) in document order.
pub fn graphics(text: &str) -> Vec<Graphic> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < text.len() {
        match text.as_bytes()[index] {
            b'%' => {
                while index < text.len() && text.as_bytes()[index] != b'\n' {
                    index += 1;
                }
            }
            b'\\' => {
                let rest = &text[index..];
                if rest.starts_with("\\includegraphics") && !rest[16..].starts_with(|ch: char| ch.is_ascii_alphabetic()) {
                    let mut cursor = index + "\\includegraphics".len();
                    if text[cursor..].starts_with('*') {
                        cursor += 1;
                    }
                    loop {
                        while text[cursor..].starts_with(|ch: char| ch.is_whitespace()) {
                            cursor = advance(text, cursor);
                        }
                        if text[cursor..].starts_with('[')
                            && let Some(close) = matching_bracket(text, cursor)
                        {
                            cursor = close + 1;
                        } else {
                            break;
                        }
                    }
                    if text[cursor..].starts_with('{')
                        && let Some(close) = matching_brace(text, cursor)
                    {
                        let inner_start = cursor + 1;
                        let inner = &text[inner_start..close];
                        let (path_start, path_end) = if inner.trim_start().starts_with("\\detokenize{") {
                            let open = inner_start + inner.len() - inner.trim_start().len() + "\\detokenize".len();
                            match matching_brace(text, open) {
                                Some(inner_close) => match trimmed_range(text, open + 1, inner_close) {
                                    Some(range) => range,
                                    None => {
                                        index = close + 1;
                                        continue;
                                    }
                                },
                                None => {
                                    index = close + 1;
                                    continue;
                                }
                            }
                        } else {
                            match trimmed_range(text, inner_start, close) {
                                Some(range) => range,
                                None => {
                                    index = close + 1;
                                    continue;
                                }
                            }
                        };
                        found.push(Graphic { start: index, end: close + 1, path_start, path_end, path: text[path_start..path_end].to_owned() });
                        index = close + 1;
                        continue;
                    }
                }
                index += 1;
                if index < text.len() {
                    index = advance(text, index);
                }
            }
            _ => index = advance(text, index),
        }
    }
    found
}

/// A formula body that cannot close the delimiter or unbalance the surrounding math.
pub fn valid_math_body(formula: &str, kind: MathKind) -> bool {
    if formula.trim().is_empty() {
        return false;
    }
    if matches!(kind, MathKind::Inline | MathKind::Paren | MathKind::Display) && formula.contains('\n') {
        return false;
    }
    if matches!(kind, MathKind::Environment) && formula.contains("\\end{") {
        return false;
    }
    let bytes = formula.as_bytes();
    let mut depth = 0i32;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' | b'$' => return false,
            b'\\' => {
                index += 1;
                if index < bytes.len() {
                    index = advance(formula, index);
                }
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
        index = advance(formula, index);
    }
    depth == 0
}

/// Replaces the formula body identified by its whole-formula start offset.
pub fn update_math(text: &str, start: usize, original: &str, formula: &str) -> Result<String, &'static str> {
    let Some(found) = math(text).into_iter().find(|item| item.start == start) else {
        return Err("the formula is no longer in the document");
    };
    if text[found.body_start..found.body_end] != *original {
        return Err("the formula changed since it was read");
    }
    if !valid_math_body(formula, found.kind) {
        return Err("the formula is empty, has unbalanced braces or would close its delimiter");
    }
    Ok(format!("{}{}{}", &text[..found.body_start], formula.trim(), &text[found.body_end..]))
}

/// Replaces the path of the graphic identified by its command start offset.
pub fn update_graphic(text: &str, start: usize, original: &str, path: &str) -> Result<String, &'static str> {
    let Some(found) = graphics(text).into_iter().find(|item| item.start == start) else {
        return Err("the graphic is no longer in the document");
    };
    if found.path != *original {
        return Err("the graphic path changed since it was read");
    }
    let path = path.trim();
    if path.is_empty() || path.contains(['\n', '\r', '{', '}', '\\']) || path.starts_with('/') {
        return Err("the path must be a project-relative plain path");
    }
    if !std::path::Path::new(path).components().all(|part| matches!(part, std::path::Component::Normal(_))) {
        return Err("the path must stay inside the project");
    }
    Ok(format!("{}{}{}", &text[..found.path_start], path, &text[found.path_end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_math_delimiters_environments_and_comments() {
        let text = "% $ignored$\nInline $x + y$ and $$a^2$$, \\(b\\) and \\[c\\].\n\\begin{align}\n  p &= q \\\\\n  r &= s\n\\end{align}\n";
        let items = math(text);
        let bodies: Vec<&str> = items.iter().map(|item| &text[item.body_start..item.body_end]).collect();
        assert_eq!(bodies, ["x + y", "a^2", "b", "c", "p &= q \\\\\n  r &= s"]);
        assert_eq!(items[0].kind, MathKind::Inline);
        assert_eq!(items[1].kind, MathKind::Display);
        assert_eq!(items[4].kind, MathKind::Environment);
        let start = items[0].start;
        let updated = update_math(text, start, "x + y", "x - y").unwrap();
        assert!(updated.contains("Inline $x - y$ and"));
        assert!(update_math(&updated, start, "x + y", "z").is_err());
        assert!(update_math(text, start, "x + y", "x }").is_err());
        assert!(update_math(text, start, "x + y", "a $ b").is_err());
    }

    #[test]
    fn scans_graphics_with_options_and_detokenize() {
        let text = "% \\includegraphics{skip}\n\\includegraphics[width=0.5\\linewidth]{\\detokenize{figures/a b.png}} and \\includegraphics{figures/c.pdf}\n";
        let items = graphics(text);
        let paths: Vec<&str> = items.iter().map(|item| item.path.as_str()).collect();
        assert_eq!(paths, ["figures/a b.png", "figures/c.pdf"]);
        let updated = update_graphic(text, items[0].start, "figures/a b.png", "figures/new.png").unwrap();
        assert!(updated.contains("{\\detokenize{figures/new.png}}"));
        assert!(update_graphic(text, items[0].start, "figures/a b.png", "../outside.png").is_err());
        assert!(update_graphic(text, items[0].start, "stale", "figures/new.png").is_err());
    }
}
