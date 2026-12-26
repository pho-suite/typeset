//! FP4c: narrow lexical planner for one existing display formula.
//! No Session, authority, IO, compiler or renderer. The shared FP4a Session
//! boundary authorizes the active LaTeX document and reviewed transaction.

use crate::{
    table_boundary::VisualFormulaScope,
    tables::visual_context::{safe_direct_wrapper, safe_literal},
    tex_lexer::{self, MathKind, TokenKind},
};
use std::ops::Range;

const MAX_SOURCE: usize = 256 * 1024;
const MAX_MARKERS: usize = 256;
const MAX_CONTROLS: usize = 2048;
const MAX_OUTER_ARG: usize = 4096;
const MAX_TARGET: usize = 16 * 1024;
const MAX_BODY: usize = 4 * 1024;
const MAX_TARGETS: usize = 128;
const MAX_TOKENS: usize = 1024;
const MAX_DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Error {
    UnsupportedMode,
    TooLarge,
    AmbiguousSource,
    UnsupportedFormula,
    StaleSource,
}
#[derive(Clone, Copy)]
enum InputMode {
    Latex,
    #[cfg(test)]
    Typst,
}
#[derive(Debug, PartialEq, Eq)]
struct Formula {
    whole: Range<usize>,
    body: Range<usize>,
    kind: MathKind,
}
struct Review {
    before: String,
    formulas: Vec<Formula>,
}
struct Plan {
    before: String,
    after: Option<String>,
}

impl Review {
    fn new(mode: InputMode, source: &str) -> Result<Self, Error> {
        if !matches!(mode, InputMode::Latex) {
            return Err(Error::UnsupportedMode);
        }
        Ok(Self { formulas: scan(source)?, before: source.to_owned() })
    }
    fn formulas(&self) -> &[Formula] {
        &self.formulas
    }
    fn plan(&self, start: usize, expression: &str) -> Result<Plan, Error> {
        let old = self.formulas.iter().find(|f| f.whole.start == start).ok_or(Error::UnsupportedFormula)?;
        validate(expression)?;
        if self.before[old.body.clone()] == *expression {
            return Ok(Plan { before: self.before.clone(), after: None });
        }
        let after = format!("{}{}{}", &self.before[..old.body.start], expression, &self.before[old.body.end..]);
        let expected = Formula {
            whole: old.whole.start..old.whole.end - old.body.len() + expression.len(),
            body: old.body.start..old.body.start + expression.len(),
            kind: old.kind,
        };
        if !scan(&after)?.contains(&expected) || &after[expected.body] != expression {
            return Err(Error::UnsupportedFormula);
        }
        Ok(Plan { before: self.before.clone(), after: Some(after) })
    }
}
impl Plan {
    // Full-byte comparison, not document identity or permission.
    fn apply(self, current: &str) -> Result<Option<String>, Error> {
        if current != self.before {
            return Err(Error::StaleSource);
        }
        Ok(self.after)
    }
}

fn scope(source: &str, formula: &Formula) -> VisualFormulaScope {
    VisualFormulaScope {
        physical: line_start(source, formula.whole.start)..line_end(source, formula.whole.end),
        whole: formula.whole.clone(),
        body: formula.body.clone(),
        expression: source[formula.body.clone()].to_owned(),
    }
}

/// Cheap read-free eligibility query for Visual folds. Never mint a target
/// from the lossy folded display or a matched expression string.
pub(crate) fn runtime_formulas(source: &str) -> Vec<VisualFormulaScope> {
    if !source.contains("\\[") && !source.contains("\\begin{equation}") {
        return Vec::new();
    }
    scan(source).map(|formulas| formulas.iter().map(|formula| scope(source, formula)).collect()).unwrap_or_default()
}

pub(crate) fn runtime_plan(source: &str, expected: &VisualFormulaScope, expression: &str) -> Result<Option<(String, VisualFormulaScope)>, Error> {
    let reviewed = Review::new(InputMode::Latex, source)?;
    let old = reviewed.formulas().iter().find(|formula| scope(source, formula) == *expected).ok_or(Error::UnsupportedFormula)?;
    let Some(after) = reviewed.plan(old.whole.start, expression)?.apply(source)? else { return Ok(None) };
    let next = scan(&after)?.into_iter().find(|formula| formula.whole.start == old.whole.start).ok_or(Error::UnsupportedFormula)?;
    let next = scope(&after, &next);
    if next.physical.start != expected.physical.start
        || next.physical.end != expected.physical.end - expected.body.len() + expression.len()
        || next.whole.start != expected.whole.start
        || next.whole.end != expected.whole.end - expected.body.len() + expression.len()
        || next.body != (expected.body.start..expected.body.start + expression.len())
        || next.expression != expression
    {
        return Err(Error::UnsupportedFormula);
    }
    Ok(Some((after, next)))
}

fn horizontal(ch: char) -> bool {
    matches!(ch, ' ' | '\t')
}
fn trim(text: &str) -> &str {
    text.trim_matches(horizontal)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Atom,
    Number(bool), // a single digit can be an unbraced script
    Sign,
    Bin,
    Up,
    Down,
    Brace,
    EndBrace,
    Paren,
    EndParen,
    Frac,
    Sqrt,
}
fn math_word(word: &str) -> Option<Part> {
    Some(match word {
        "alpha" | "beta" | "gamma" | "delta" | "epsilon" | "varepsilon" | "theta" | "lambda" | "mu" | "pi" | "rho" | "sigma" | "tau" | "phi"
        | "varphi" | "omega" | "Gamma" | "Delta" | "Theta" | "Lambda" | "Pi" | "Sigma" | "Phi" | "Omega" | "infty" | "partial" | "sin" | "cos"
        | "tan" | "log" | "ln" | "exp" => Part::Atom,
        "cdot" | "times" | "div" | "le" | "leq" | "ge" | "geq" | "neq" | "approx" | "sim" => Part::Bin,
        "pm" | "mp" => Part::Sign,
        "frac" => Part::Frac,
        "sqrt" => Part::Sqrt,
        _ => return None,
    })
}

fn parts(expression: &str) -> Result<Vec<Part>, Error> {
    if expression.len() > MAX_BODY {
        return Err(Error::TooLarge);
    }
    if expression.is_empty() || trim(expression) != expression || !expression.is_ascii() {
        return Err(Error::UnsupportedFormula);
    }
    let mut result = Vec::new();
    let mut rest = expression;
    while let Some(ch) = rest.as_bytes().first().copied() {
        if matches!(ch, b' ' | b'\t') {
            rest = &rest[1..];
            continue;
        }
        let (part, consumed) = match ch {
            b'a'..=b'z' | b'A'..=b'Z' => (Part::Atom, 1),
            b'0'..=b'9' => {
                let mut size = rest.bytes().take_while(u8::is_ascii_digit).count();
                if rest.as_bytes().get(size) == Some(&b'.') {
                    let decimals = rest[size + 1..].bytes().take_while(u8::is_ascii_digit).count();
                    if decimals == 0 {
                        return Err(Error::UnsupportedFormula);
                    }
                    size += decimals + 1;
                }
                (Part::Number(size == 1), size)
            }
            b'+' | b'-' => (Part::Sign, 1),
            b'=' | b'<' | b'>' | b'/' | b'*' => (Part::Bin, 1),
            b'^' => (Part::Up, 1),
            b'_' => (Part::Down, 1),
            b'{' => (Part::Brace, 1),
            b'}' => (Part::EndBrace, 1),
            b'(' => (Part::Paren, 1),
            b')' => (Part::EndParen, 1),
            b'\\' => {
                let size = rest[1..].bytes().take_while(u8::is_ascii_alphabetic).count();
                let word = &rest[1..1 + size];
                if rest.as_bytes().get(size + 1) == Some(&b'@') {
                    return Err(Error::UnsupportedFormula);
                }
                (math_word(word).ok_or(Error::UnsupportedFormula)?, size + 1)
            }
            _ => return Err(Error::UnsupportedFormula),
        };
        if result.len() == MAX_TOKENS {
            return Err(Error::TooLarge);
        }
        result.push(part);
        rest = &rest[consumed..];
    }
    Ok(result)
}

struct Grammar<'a> {
    tokens: &'a [Part],
    next: usize,
}
impl Grammar<'_> {
    fn peek(&self) -> Option<Part> {
        self.tokens.get(self.next).copied()
    }
    fn take(&mut self, part: Part) -> bool {
        if self.peek() != Some(part) {
            return false;
        }
        self.next += 1;
        true
    }
    fn group(&mut self, open: Part, close: Part, depth: usize) -> bool {
        depth < MAX_DEPTH && self.take(open) && self.expression(depth + 1) && self.take(close)
    }
    fn braces(&mut self, depth: usize) -> bool {
        self.group(Part::Brace, Part::EndBrace, depth)
    }
    fn atom(&mut self, depth: usize) -> bool {
        match self.peek() {
            Some(Part::Atom | Part::Number(_)) => self.next += 1,
            Some(Part::Brace) if self.braces(depth) => {}
            Some(Part::Paren) if self.group(Part::Paren, Part::EndParen, depth) => {}
            Some(Part::Frac) => {
                self.next += 1;
                if !self.braces(depth) || !self.braces(depth) {
                    return false;
                }
            }
            Some(Part::Sqrt) => {
                self.next += 1;
                if !self.braces(depth) {
                    return false;
                }
            }
            _ => return false,
        }
        let (mut up, mut down) = (false, false);
        loop {
            let seen = match self.peek() {
                Some(Part::Up) => &mut up,
                Some(Part::Down) => &mut down,
                _ => return true,
            };
            if *seen {
                return false;
            }
            *seen = true;
            self.next += 1;
            match self.peek() {
                Some(Part::Atom | Part::Number(true)) => self.next += 1,
                Some(Part::Brace) if self.braces(depth) => {}
                _ => return false,
            }
        }
    }
    fn signed_atom(&mut self, depth: usize) -> bool {
        self.take(Part::Sign);
        self.atom(depth)
    }
    fn expression(&mut self, depth: usize) -> bool {
        if !self.signed_atom(depth) {
            return false;
        }
        loop {
            match self.peek() {
                None | Some(Part::EndBrace | Part::EndParen) => return true,
                Some(Part::Bin | Part::Sign) => {
                    self.next += 1;
                    if !self.signed_atom(depth) {
                        return false;
                    }
                }
                _ if self.atom(depth) => {} // juxtaposition
                _ => return false,
            }
        }
    }
}
fn validate(expression: &str) -> Result<(), Error> {
    let tokens = parts(expression)?;
    let mut grammar = Grammar { tokens: &tokens, next: 0 };
    if grammar.expression(0) && grammar.next == tokens.len() { Ok(()) } else { Err(Error::UnsupportedFormula) }
}

fn screen(source: &str) -> Result<(), Error> {
    if source.len() > MAX_SOURCE {
        return Err(Error::TooLarge);
    }
    // TeX ^^ preprocessing precedes ordinary lexical/comment analysis.
    if source.contains("^^")
        || source.char_indices().any(|(at, ch)| match ch {
            '\r' => source.as_bytes().get(at + 1) != Some(&b'\n'),
            '\n' | '\t' => false,
            _ => ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'),
        })
    {
        return Err(Error::AmbiguousSource);
    }
    if source.bytes().filter(|ch| *ch == b'\\').take(MAX_CONTROLS + 1).count() > MAX_CONTROLS {
        return Err(Error::TooLarge);
    }
    let mut starts = 0;
    for marker in ["$", "\\(", "\\[", "\\begin{", "\\verb"] {
        for _ in source.match_indices(marker) {
            starts += 1;
            if starts > MAX_MARKERS {
                return Err(Error::TooLarge);
            }
        }
    }
    Ok(())
}

// Narrow lexical outer context, not certification of class/package semantics.
fn outer_command(raw: &str, tail: &str, nested: bool) -> bool {
    let arity = match raw {
        "\\documentclass" | "\\usepackage" | "\\title" | "\\author" | "\\date" | "\\section" | "\\subsection" | "\\subsubsection" | "\\paragraph"
        | "\\subparagraph" | "\\emph" | "\\textbf" | "\\textit" | "\\texttt" | "\\textsc" | "\\underline" | "\\footnote" | "\\ref" | "\\eqref"
        | "\\autoref" | "\\pageref" | "\\cite" | "\\citep" | "\\citet" | "\\label" | "\\url" | "\\includegraphics" | "\\detokenize" | "\\caption" => {
            1
        }
        "\\href" => 2,
        "\\linewidth" | "\\textwidth" => return nested,
        "\\maketitle" | "\\centering" | "\\item" | "\\noindent" | "\\par" | "\\newline" | "\\newpage" | "\\clearpage" | "\\hfill" | "\\%" | "\\$"
        | "\\#" | "\\&" | "\\_" | "\\{" | "\\}" | "\\ " => return true,
        _ => return false,
    };
    let mut tail = tail.trim_start_matches(horizontal);
    if matches!(raw, "\\section" | "\\subsection" | "\\subsubsection" | "\\paragraph" | "\\subparagraph" | "\\caption" | "\\includegraphics") {
        tail = tail.strip_prefix('*').unwrap_or(tail).trim_start_matches(horizontal);
    }
    // Refuse unbraced arguments: for example, a broken \section followed by
    // a display could consume its delimiter as the missing TeX argument.
    if matches!(
        raw,
        "\\documentclass"
            | "\\usepackage"
            | "\\section"
            | "\\subsection"
            | "\\subsubsection"
            | "\\paragraph"
            | "\\subparagraph"
            | "\\caption"
            | "\\includegraphics"
            | "\\cite"
            | "\\citep"
            | "\\citet"
            | "\\footnote"
    ) {
        for _ in 0..2 {
            if !tail.starts_with('[') {
                break;
            }
            let Some(rest) = argument_tail(tail, '[') else { return false };
            tail = rest.trim_start_matches(horizontal);
        }
    }
    for _ in 0..arity {
        let Some(rest) = argument_tail(tail, '{') else { return false };
        tail = rest.trim_start_matches(horizontal);
    }
    true
}

// Bounded physical-line argument-shape proof only. The main lexer still
// checks actual commands, environment/brace nesting and optional contexts.
fn argument_tail(text: &str, open: char) -> Option<&str> {
    let rest = text.strip_prefix(open)?;
    let mut stack = vec![if open == '{' { '}' } else { ']' }];
    let mut chars = rest.char_indices();
    while let Some((at, ch)) = chars.next() {
        if at >= MAX_OUTER_ARG || matches!(ch, '%' | '\n' | '\r') {
            return None;
        }
        if ch == '\\' {
            let (_, escaped) = chars.next()?;
            if matches!(escaped, '\n' | '\r') {
                return None;
            }
        } else if ch == '{' {
            stack.push('}');
        } else if ch == '[' && stack.last() == Some(&']') {
            stack.push(']');
        } else if stack.last() == Some(&ch) {
            stack.pop();
            if stack.is_empty() {
                return Some(&rest[at + ch.len_utf8()..]);
            }
        } else if ch == '}' {
            return None;
        }
        if stack.len() > MAX_DEPTH {
            return None;
        }
    }
    None
}
fn environment<'a>(raw: &'a str, prefix: &str) -> Option<&'a str> {
    raw.strip_prefix(prefix)?.strip_suffix('}')
}
fn outer_environment(name: &str) -> bool {
    matches!(
        name,
        "document"
            | "itemize"
            | "enumerate"
            | "description"
            | "figure"
            | "figure*"
            | "table"
            | "table*"
            | "tabular"
            | "tabular*"
            | "center"
            | "flushleft"
            | "flushright"
            | "quote"
            | "quotation"
            | "abstract"
            | "minipage"
    )
}

// The bounded physical-line shape check is reused for required environment
// and math arguments. Delimiters, comments and unknown escape semantics can
// never stand in for a missing braced parameter.
fn argument(text: &str, open: char) -> Option<(&str, &str)> {
    let text = text.trim_start_matches(horizontal);
    let tail = argument_tail(text, open)?;
    let consumed = text.len() - tail.len();
    Some((&text[1..consumed - 1], tail.trim_start_matches(horizontal)))
}

fn dimension(text: &str) -> bool {
    let text = trim(text);
    if text.len() > 64 {
        return false;
    }
    let Some((number, unit)) = ["\\linewidth", "\\textwidth", "cm", "mm", "in", "pt", "em", "ex"]
        .iter()
        .find_map(|unit| text.strip_suffix(unit).map(|number| (number, *unit)))
    else {
        return false;
    };
    if number.is_empty() {
        return unit.starts_with('\\');
    }
    let mut dots = 0;
    let mut digits = 0;
    for ch in number.bytes() {
        match ch {
            b'.' => dots += 1,
            b'0'..=b'9' => digits += 1,
            _ => return false,
        }
    }
    digits > 0 && dots <= 1
}

fn colspec(text: &str) -> bool {
    text.len() <= 128
        && text.bytes().any(|b| matches!(b, b'l' | b'c' | b'r'))
        && text.bytes().all(|b| matches!(b, b'l' | b'c' | b'r' | b'|' | b' ' | b'\t'))
}

fn optional_position(tail: &str) -> Option<&str> {
    let tail = tail.trim_start_matches(horizontal);
    if !tail.starts_with('[') {
        return Some(tail);
    }
    let (position, rest) = argument(tail, '[')?;
    matches!(trim(position), "t" | "b" | "c").then_some(rest)
}

fn environment_arguments(name: &str, tail: &str) -> bool {
    match name {
        "minipage" => optional_position(tail).and_then(|tail| argument(tail, '{')).is_some_and(|(width, _)| dimension(width)),
        "tabular" | "array" => optional_position(tail).and_then(|tail| argument(tail, '{')).is_some_and(|(columns, _)| colspec(columns)),
        "tabular*" => argument(tail, '{').is_some_and(|(width, rest)| {
            dimension(width) && optional_position(rest).and_then(|tail| argument(tail, '{')).is_some_and(|(columns, _)| colspec(columns))
        }),
        "subarray" => argument(tail, '{').is_some_and(|(columns, _)| matches!(trim(columns), "l" | "c")),
        "alignedat" => argument(tail, '{').is_some_and(|(count, _)| {
            let count = trim(count);
            !count.is_empty() && count.len() <= 3 && count.bytes().all(|b| b.is_ascii_digit()) && count.bytes().any(|b| b != b'0')
        }),
        _ => true,
    }
}

fn required_groups(mut tail: &str, count: usize) -> bool {
    for _ in 0..count {
        let Some((_, rest)) = argument(tail, '{') else { return false };
        tail = rest;
    }
    true
}

fn command_word(raw: &str) -> (&str, &str) {
    let length = raw.bytes().take_while(|ch| ch.is_ascii_alphabetic() || *ch == b'@').count();
    raw.split_at(length)
}

fn script_tail(tail: &str) -> Option<&str> {
    let tail = tail.trim_start_matches(horizontal);
    let ch = tail.chars().next()?;
    if ch == '{' {
        argument(tail, '{').map(|(_, rest)| rest)
    } else if ch == '\\' {
        let (word, rest) = command_word(&tail[1..]);
        (math_word(word) == Some(Part::Atom)).then_some(rest)
    } else {
        ch.is_ascii_alphanumeric().then_some(&tail[ch.len_utf8()..])
    }
}

fn scripts(first: char, tail: &str) -> bool {
    let Some(rest) = script_tail(tail) else { return false };
    let rest = rest.trim_start_matches(horizontal);
    let Some(next) = rest.chars().next().filter(|ch| matches!(ch, '^' | '_')) else { return true };
    next != first && script_tail(&rest[1..]).is_some_and(|rest| !rest.trim_start_matches(horizontal).starts_with(['^', '_']))
}

fn delimiter(tail: &str) -> Option<&str> {
    let tail = tail.trim_start_matches(horizontal);
    let ch = tail.chars().next()?;
    if matches!(ch, '(' | ')' | '[' | ']' | '|' | '.' | '<' | '>' | '/') {
        return Some(&tail[ch.len_utf8()..]);
    }
    let tail = tail.strip_prefix('\\')?;
    if tail.starts_with(['{', '}', '|']) {
        return Some(&tail[1..]);
    }
    let (word, rest) = command_word(tail);
    matches!(word, "langle" | "rangle" | "lvert" | "rvert" | "vert" | "Vert" | "lfloor" | "rfloor" | "lceil" | "rceil").then_some(rest)
}

// Strip the *exact* complete token wrapper first. In particular, a missing
// \frac, script, \label or \left argument must not consume the closing
// delimiter as though it were an ordinary token in the skipped math body.
fn math_interior(raw: &str, kind: MathKind) -> Option<&str> {
    let (open, close) = match kind {
        MathKind::Inline => ("$", "$"),
        MathKind::Display => ("$$", "$$"),
        MathKind::Paren => ("\\(", "\\)"),
        MathKind::Bracket => ("\\[", "\\]"),
        MathKind::Environment => {
            let (name, body) = raw.strip_prefix("\\begin{")?.split_once('}')?;
            if !tex_lexer::MATH_ENVIRONMENTS.contains(&name) {
                return None;
            }
            return body.strip_suffix(&format!("\\end{{{name}}}"));
        }
    };
    raw.strip_prefix(open)?.strip_suffix(close)
}

// The shared lexer hides a complete math token. Validate the argument shape
// and context of that body even when it is not an editable target. The wider
// *inspection* allowlist does not grant editing of those complex expressions.
fn inspect_math(raw: &str, kind: MathKind) -> bool {
    const INNER: [&str; 13] =
        ["aligned", "alignedat", "gathered", "split", "array", "subarray", "matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix", "cases"];
    let Some(mut remaining) = math_interior(raw, kind) else { return false };
    let mut depth = 0usize;
    let mut environments = Vec::new();
    let mut lefts = Vec::new();
    while let Some(ch) = remaining.chars().next() {
        remaining = &remaining[ch.len_utf8()..];
        match ch {
            '{' => depth += 1,
            '}' => {
                // Paired delimiters cannot cross the enclosing brace group.
                if lefts.last() == Some(&(depth, environments.len())) {
                    return false;
                }
                let Some(next) = depth.checked_sub(1) else { return false };
                depth = next;
            }
            '#' | '$' => return false,
            '^' | '_' if !scripts(ch, remaining) => return false,
            '%' => {
                // Raw ^^ was refused globally; comments cannot close an
                // actual open group or environment.
                remaining = remaining.find('\n').map_or("", |at| &remaining[at + 1..]);
            }
            '\\' => {
                let (word, tail) = command_word(remaining);
                if word.is_empty() {
                    let Some(symbol) = remaining.chars().next() else { return false };
                    if !matches!(symbol, '\\' | ',' | ';' | '!' | ':' | ' ' | '{' | '}' | '%' | '$' | '#' | '&' | '_') {
                        return false;
                    }
                    remaining = &remaining[symbol.len_utf8()..];
                    if symbol == '\\' {
                        let options = remaining.strip_prefix('*').unwrap_or(remaining).trim_start_matches(horizontal);
                        if options.starts_with('[') && argument(options, '[').is_none() {
                            return false;
                        }
                    }
                    continue;
                }
                remaining = tail;
                match word {
                    "begin" | "end" => {
                        let Some((name, tail)) = remaining.strip_prefix('{').and_then(|r| r.split_once('}')) else { return false };
                        // The outer wrapper is already stripped. Only known
                        // inner math environments can appear here.
                        if !INNER.contains(&name) {
                            return false;
                        }
                        if word == "begin" {
                            if !environment_arguments(name, tail) {
                                return false;
                            }
                            environments.push((name, depth, lefts.len()));
                        } else if environments.pop() != Some((name, depth, lefts.len())) {
                            return false;
                        }
                        remaining = tail;
                    }
                    "left" | "right" => {
                        let Some(tail) = delimiter(remaining) else { return false };
                        let owner = (depth, environments.len());
                        if word == "left" {
                            lefts.push(owner);
                        } else if lefts.pop() != Some(owner) {
                            return false;
                        }
                        remaining = tail;
                    }
                    "frac" if !required_groups(remaining, 2) => return false,
                    "sqrt" => {
                        let tail = remaining.trim_start_matches(horizontal);
                        let args = if tail.starts_with('[') {
                            let Some((_, rest)) = argument(tail, '[') else { return false };
                            rest
                        } else {
                            tail
                        };
                        if !required_groups(args, 1) {
                            return false;
                        }
                    }
                    "label" | "text" | "mathrm" | "mathbf" | "mathit" | "mathbb" | "mathcal" | "overline" | "underbrace" | "overbrace" => {
                        if !required_groups(remaining, 1) {
                            return false;
                        }
                    }
                    "tag" => {
                        let tail = remaining.strip_prefix('*').unwrap_or(remaining);
                        if !required_groups(tail, 1) {
                            return false;
                        }
                    }
                    "iff" | "sum" | "prod" | "int" | "lim" | "quad" | "qquad" | "ldots" | "cdots" | "notag" | "nonumber" | "displaystyle" => {}
                    _ if math_word(word).is_some() => {}
                    _ => return false,
                }
            }
            _ => {}
        }
    }
    depth == 0 && environments.is_empty() && lefts.is_empty()
}

fn line_start(source: &str, at: usize) -> usize {
    source[..at].rfind('\n').map_or(0, |i| i + 1)
}
fn line_end(source: &str, at: usize) -> usize {
    source[at..].find('\n').map_or(source.len(), |i| at + i)
}
fn no_cr(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}
fn inert_tail(tail: &str) -> bool {
    let tail = trim(no_cr(tail));
    tail.is_empty() || tail.starts_with('%')
}

fn scan(source: &str) -> Result<Vec<Formula>, Error> {
    screen(source)?;
    let lexed = tex_lexer::lex(source);
    let wrappers = lexed.tokens.iter().filter(|t| t.kind == TokenKind::EnvironmentBegin && &source[t.start..t.end] == "\\begin{document}").count();
    if wrappers > 1 {
        return Err(Error::AmbiguousSource);
    }
    let (mut contexts, mut formulas) = (Vec::new(), Vec::new());
    let (mut braces, mut brackets) = (0usize, 0usize);
    for t in lexed.tokens {
        if usize::try_from(t.depth).ok() != Some(braces) {
            return Err(Error::AmbiguousSource);
        }
        let raw = &source[t.start..t.end];
        match t.kind {
            TokenKind::OpenBrace => braces += 1,
            TokenKind::CloseBrace => braces = braces.checked_sub(1).ok_or(Error::AmbiguousSource)?,
            TokenKind::Text => {
                if raw.contains(['$', '#']) {
                    return Err(Error::AmbiguousSource);
                }
                if braces == 0 {
                    for ch in raw.chars() {
                        match ch {
                            '[' => brackets += 1,
                            ']' => brackets = brackets.checked_sub(1).ok_or(Error::AmbiguousSource)?,
                            _ => {}
                        }
                    }
                }
            }
            TokenKind::Command if !outer_command(raw, &source[t.end..line_end(source, t.end)], braces > 0 || brackets > 0) => {
                return Err(Error::AmbiguousSource);
            }
            TokenKind::Verbatim if !safe_literal(source, &t) => return Err(Error::AmbiguousSource),
            TokenKind::EnvironmentBegin => {
                let name = environment(raw, "\\begin{").ok_or(Error::AmbiguousSource)?;
                if !outer_environment(name)
                    || !environment_arguments(name, &source[t.end..line_end(source, t.end)])
                    || (name == "document" && (!contexts.is_empty() || braces != 0 || brackets != 0 || !safe_direct_wrapper(source, &t, name)))
                {
                    return Err(Error::AmbiguousSource);
                }
                contexts.push((name, braces, brackets));
            }
            TokenKind::EnvironmentEnd => {
                let name = environment(raw, "\\end{").ok_or(Error::AmbiguousSource)?;
                if contexts.pop() != Some((name, braces, brackets)) || (name == "document" && !safe_direct_wrapper(source, &t, name)) {
                    return Err(Error::AmbiguousSource);
                }
            }
            TokenKind::Math(kind) => {
                if !inspect_math(raw, kind) {
                    return Err(Error::AmbiguousSource);
                }
                let direct =
                    braces == 0 && brackets == 0 && if wrappers == 0 { contexts.is_empty() } else { contexts.as_slice() == [("document", 0, 0)] };
                if direct && let Some(formula) = target(source, t.start, t.end, kind) {
                    if formulas.len() == MAX_TARGETS {
                        return Err(Error::TooLarge);
                    }
                    formulas.push(formula);
                }
            }
            _ => {}
        }
    }
    if braces != 0 || brackets != 0 || !contexts.is_empty() {
        return Err(Error::AmbiguousSource);
    }
    Ok(formulas)
}

fn label(line: &str) -> bool {
    let Some((key, tail)) =
        line.strip_prefix("\\label").map(|r| r.trim_start_matches(horizontal)).and_then(|r| r.strip_prefix('{')).and_then(|r| r.split_once('}'))
    else {
        return false;
    };
    !key.is_empty()
        && key.len() <= 256
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'.' | b'_' | b'-'))
        && inert_tail(tail)
}

fn target(source: &str, start: usize, end: usize, kind: MathKind) -> Option<Formula> {
    let (open, close) = match kind {
        MathKind::Environment => ("\\begin{equation}", "\\end{equation}"),
        MathKind::Bracket => ("\\[", "\\]"),
        _ => return None,
    };
    let raw = &source[start..end];
    if end - start > MAX_TARGET || !trim(&source[line_start(source, start)..start]).is_empty() || !inert_tail(&source[end..line_end(source, end)]) {
        return None;
    }
    let inner = raw.strip_prefix(open)?.strip_suffix(close)?;
    let make = |body: Range<usize>| {
        validate(&source[body.clone()]).ok()?;
        Some(Formula { whole: start..end, body, kind })
    };
    // Whole display on a single line, or the Designer's separate delimiter
    // lines. In both shapes only one expression line is editable.
    if !raw.contains('\n') {
        let body = trim(inner);
        let at = start + open.len() + inner.len() - inner.trim_start_matches(horizontal).len();
        return make(at..at + body.len());
    }
    let first_end = line_end(source, start);
    let closing = end - close.len();
    let last_start = line_start(source, closing);
    if first_end >= last_start || !inert_tail(&source[start + open.len()..first_end]) || !trim(&source[last_start..closing]).is_empty() {
        return None;
    }
    let mut offset = first_end + 1;
    let mut body = None;
    let mut labelled = false;
    for raw_line in source[offset..last_start].split_inclusive('\n') {
        let line = no_cr(raw_line.strip_suffix('\n').unwrap_or(raw_line));
        let content = line.trim_start_matches(horizontal);
        let at = offset + line.len() - content.len();
        offset += raw_line.len();
        if inert_tail(content) {
            continue;
        }
        if content.starts_with("\\label") {
            if kind != MathKind::Environment || body.is_none() || labelled || !label(content) {
                return None;
            }
            labelled = true;
        } else {
            if body.is_some() || labelled {
                return None;
            }
            let expression = trim(content.split_once('%').map_or(content, |(expression, _)| expression));
            body = Some(at..at + expression.len());
        }
    }
    make(body?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EQ: &str = "\\begin{equation}\n  E = mc^2  % keep expression comment\n  \\label{eq:energy} % keep label\n\\end{equation}\n";
    const DISPLAY: &str = "\\[\n  x_1 + \\frac{a}{b}\n\\]\n";
    fn one(source: &str) -> Review {
        let r = Review::new(InputMode::Latex, source).unwrap_or_else(|e| panic!("review formula fixture: {e:?}"));
        assert_eq!(r.formulas().len(), 1, "{source:?}");
        r
    }

    #[test]
    fn formula_preserves_utf8_crlf_delimiters_label_comments_and_padding() {
        let source =
            format!("\\documentclass{{article}}\n\\usepackage{{amsmath}}\n\\begin{{document}}\nTiếng Việt 🙂\n{EQ}Kết thúc\n\\end{{document}}\n")
                .replace('\n', "\r\n");
        let r = one(&source);
        let f = &r.formulas()[0];
        assert_eq!(&source[f.body.clone()], "E = mc^2");
        let replacement = r"\sqrt{x_{i}^{2} + 1} = \frac{\alpha}{\beta}";
        let edited = r.plan(f.whole.start, replacement).unwrap().apply(&source).unwrap().unwrap();
        assert_eq!(edited, source.replacen("E = mc^2", replacement, 1));
        assert_eq!(&edited[one(&edited).formulas()[0].body.clone()], replacement);
    }

    #[test]
    fn formula_supports_standalone_bracket_and_one_line_displays() {
        for source in [DISPLAY, "  \\[ x + y \\] % comment\n", "\\begin{equation} x + y \\end{equation}\n"] {
            let r = one(source);
            let f = &r.formulas()[0];
            let old = &source[f.body.clone()];
            let edited = r.plan(f.whole.start, r"x^2 = 0.5\times y").unwrap().apply(source).unwrap().unwrap();
            assert_eq!(edited, source.replacen(old, r"x^2 = 0.5\times y", 1));
        }
    }

    #[test]
    fn formula_exact_start_and_full_snapshot_noop() {
        let source = format!("{DISPLAY}\n{DISPLAY}");
        let r = Review::new(InputMode::Latex, &source).unwrap();
        assert_eq!(r.formulas().len(), 2);
        let right = &r.formulas()[1];
        let old = &source[right.body.clone()];
        let start = right.whole.start;
        assert!(matches!(r.plan(start + 1, "x"), Err(Error::UnsupportedFormula)));
        assert_eq!(r.plan(start, old).unwrap().apply(&source), Ok(None));
        assert_eq!(r.plan(start, old).unwrap().apply(&format!("{source}% different")), Err(Error::StaleSource));
        assert_eq!(r.plan(start, "x + y").unwrap().apply(&format!("% preceding change\n{source}")), Err(Error::StaleSource));
        assert_eq!(r.plan(start, "x + y").unwrap().apply(&source).unwrap().unwrap(), format!("{DISPLAY}\n{}", DISPLAY.replacen(old, "x + y", 1)));
    }

    #[test]
    fn formula_plain_grammar_and_refusals() {
        for good in ["E = mc^2", r"\alpha_{i}^{2} - \frac{1}{\sqrt{x+2}}", r"(x+y)\cdot 12.5", r"x \leq -2", r"\sin(x)", r"x = \pm y"] {
            assert_eq!(validate(good), Ok(()), "{good:?}");
        }
        for bad in [
            "",
            " x",
            "x ",
            "x\ny",
            "x\ry",
            "x\0y",
            "x % comment",
            "$x$",
            "x&y",
            "x#",
            "x@",
            "x^^2",
            "x^",
            "x_",
            "x^12",
            "x^2^3",
            "x_1_2",
            "{}",
            "x +",
            "x = ()",
            "x)",
            "(x}",
            "1.",
            "x[1]",
            "x, y",
            "đ",
            r"\frac{x}",
            r"\sqrt[]",
            r"\sqrt{x",
            r"\alphafoo",
            r"\alpha@bad",
            r"\label{bad}",
            r"\text{x}",
            r"\input{file}",
            r"\def\a{1}",
            r"\end {equation}",
            r"\]",
            r"\catcode",
            r"\csname a\endcsname",
            r"a \\ b",
            r"\includegraphics{file}",
        ] {
            assert!(validate(bad).is_err(), "{bad:?}");
            assert!(one(EQ).plan(0, bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn formula_refuses_complex_wrappers_without_hiding_simple_neighbor() {
        for source in [
            "$x$\n".to_string(),
            "$$x$$\n".into(),
            "\\(x\\)\n".into(),
            "text \\[x\\] text\n".into(),
            EQ.replace("equation", "equation*"),
            EQ.replace("E = mc^2", "a+b\nc+d"),
            EQ.replace("E = mc^2", r"a & b \\"),
            EQ.replace("E = mc^2", r"\text{word}"),
            EQ.replace("E = mc^2", r"\frac{a}{}"),
            EQ.replace("E = mc^2", r"\begin{aligned} x \end{aligned}"),
            EQ.replace("\\label{eq:energy}", "\\label{eq:a}\n\\label{eq:b}"),
            EQ.replace("\\label{eq:energy}", "\\label{not a key}"),
            DISPLAY.replace("\\]", "\\label{eq:bad}\n\\]"),
        ] {
            assert!(scan(&source).unwrap().is_empty(), "{source:?}");
            let together = format!("{source}\n{DISPLAY}");
            assert_eq!(one(&together).formulas()[0].whole.start, source.len() + 1);
        }
        assert!(matches!(Review::new(InputMode::Typst, DISPLAY), Err(Error::UnsupportedMode)));
    }

    #[test]
    fn formula_hidden_nested_and_preamble_contexts_are_not_targets() {
        for source in [
            DISPLAY.lines().map(|line| format!("% {line}\n")).collect(),
            format!("\\begin{{verbatim}}\n{DISPLAY}\\end{{verbatim}}\n"),
            format!("\\begin{{quote}}\n{DISPLAY}\\end{{quote}}\n"),
            "\\section[\\[x\\]]{Title}\n".into(),
            "\\emph{\\[x\\]}\n".into(),
        ] {
            assert!(scan(&source).unwrap().is_empty(), "{source:?}");
        }
        for source in [format!("\\section[\n{DISPLAY}]{{Title}}"), format!("\\emph{{\n{DISPLAY}}}")] {
            assert_eq!(scan(&source), Err(Error::AmbiguousSource), "{source:?}");
        }
        let source = format!("{DISPLAY}\\begin{{document}}\n{EQ}\\end{{document}}\n{DISPLAY}");
        assert_eq!(one(&source).formulas()[0].whole.start, DISPLAY.len() + "\\begin{document}\n".len());
    }

    #[test]
    fn formula_ambiguous_context_refused_even_when_other_target_looks_valid() {
        for prefix in [
            "\\endinput\n",
            "\\begingroup\n",
            "\\bgroup\n",
            "\\iftrue\n",
            "\\newcommand{\\x}{1}\n",
            "\\def\\x{1}\n",
            "\\input{defs}\n",
            "\\catcode\n",
            "\\unknown\n",
            "^^5ciffalse\n",
            "$\\gdef\\x{1}$\n",
            "$\\global\\let\\x\\relax$\n",
            "$\\end{document}$\n",
            "$\\iffalse x \\fi$\n",
            "\\begin{verbatim}\ntext \\end{verbatim}\n",
            "\\verb|missing delimiter\n",
            "$\n",
            "\\[\n",
            "{\n",
            "\\begin{quote}\n",
            "\\begin{alltt}\n\\end{alltt}\n",
            "\\begin{minted}{tex}\ntext\n\\end{minted}\n",
            "\\begin{lstlisting}\ntext\n\\end{lstlisting}\n",
            "\\verbfoofoo\n",
            "plain $unterminated\n",
            "text \\begin{document}\n\\end{document}\n",
            "plain\rnot CRLF\n",
        ] {
            let source = format!("{prefix}{EQ}");
            assert!(matches!(scan(&source), Err(Error::AmbiguousSource)), "{source:?}");
        }
        assert_eq!(scan(&format!("^^5ciffalse\n{EQ}^^5cfi")), Err(Error::AmbiguousSource));
        assert_eq!(scan(&format!("\\begin{{document}}\n{EQ}\\end{{document}}\\begin{{document}}\\end{{document}}")), Err(Error::AmbiguousSource));
        assert_eq!(scan(&format!("\\begin{{quote}}\n{DISPLAY}\\end{{table}}")), Err(Error::AmbiguousSource));
    }

    #[test]
    fn formula_outer_arguments_and_comment_context_are_checked() {
        let commented = EQ.replace("% keep expression comment", r"% } \end{equation} \input{not active}");
        let r = one(&commented);
        assert_eq!(r.plan(0, "x").unwrap().apply(&commented).unwrap().unwrap(), commented.replacen("E = mc^2", "x", 1));
        for prefix in [
            "\\section\n",
            "\\section[Title]\n",
            "\\href{https://example.invalid}\n",
            "\\documentclass\n",
            "$ { x % }\n$\n",
            "$\\begin{aligned} x % \\end{aligned}\n$\n",
            "\\begin{lstlisting}[escapeinside={(@}{@)}]\n\\global\\let\\x\\relax\n\\end{lstlisting}\n",
            "\\begin{minted}[escapeinside=||]{tex}\n\\global\\let\\x\\relax\n\\end{minted}\n",
        ] {
            assert_eq!(scan(&format!("{prefix}{EQ}")), Err(Error::AmbiguousSource), "{prefix:?}");
        }
        let ordinary = format!(
            "\\documentclass[12pt]{{article}}\n\\usepackage{{amsmath}}\n\\begin{{document}}\n\\section*{{Title}}\n\\href{{https://example.invalid}}{{Example}}\n{DISPLAY}\\end{{document}}"
        );
        assert_eq!(one(&ordinary).formulas().len(), 1);
    }

    #[test]
    fn formula_refuses_incomplete_skipped_math_before_supported_display() {
        let malformed = [
            r"$\frac{a}$",
            r"\[\label\]",
            r"$\sqrt[3]$",
            r"$\text$",
            r"$\mathrm$",
            r"$\overbrace$",
            r"$\underbrace$",
            r"$\tag*$",
            r"$\left$",
            r"$\left(x$",
            r"$x\right)$",
            r"$x^$",
            r"$x_$",
            r"$x^}$",
            r"$x#y$",
            r"$\begin{array} x \end{array}$",
            r"$\begin{subarray} x \end{subarray}$",
            r"$\begin{alignedat} x \end{alignedat}$",
        ];
        let accepted: Vec<_> = malformed.into_iter().filter(|prefix| scan(&format!("{prefix}\n{EQ}")) != Err(Error::AmbiguousSource)).collect();
        assert!(accepted.is_empty(), "ambiguous skipped math accepted: {accepted:?}");
    }

    #[test]
    fn formula_refuses_incomplete_outer_environment_arguments() {
        let malformed = [
            "\\begin{tabular}\na&b\n\\end{tabular}",
            "\\begin{tabular*}{3cm}\na&b\n\\end{tabular*}",
            "\\begin{minipage}\ntext\n\\end{minipage}",
            "\\begin{minipage}[t]{}\ntext\n\\end{minipage}",
            "\\begin{tabular}{}\na&b\n\\end{tabular}",
        ];
        let accepted: Vec<_> = malformed.into_iter().filter(|prefix| scan(&format!("{prefix}\n{EQ}")) != Err(Error::AmbiguousSource)).collect();
        assert!(accepted.is_empty(), "ambiguous outer environment accepted: {accepted:?}");
    }

    #[test]
    fn formula_keeps_complete_readonly_math_and_outer_neighbors() {
        for prefix in [
            r"$\frac{a}{} \sqrt[3]{x} \mathrm{m}$",
            r"$\left( x_{i} \right) \text{units}$",
            r"$\begin{array}{ll}a&b\\c&d\end{array}$",
            r"$\begin{subarray}{c}a\\b\end{subarray}$",
            r"$\begin{alignedat}{1}a&=b\end{alignedat}$",
            "\\begin{tabular}{lr}\na&b\n\\end{tabular}",
            "\\begin{tabular*}{0.5\\textwidth}[t]{lr}\na&b\n\\end{tabular*}",
            "\\begin{minipage}[t]{3cm}\ntext\n\\end{minipage}",
        ] {
            let source = format!("{prefix}\n{EQ}");
            let r = one(&source);
            assert_eq!(r.formulas()[0].whole.start, prefix.len() + 1);
            assert_eq!(
                r.plan(prefix.len() + 1, "x + y").unwrap().apply(&source).unwrap().unwrap(),
                format!("{prefix}\n{}", EQ.replacen("E = mc^2", "x + y", 1))
            );
        }
    }

    #[test]
    fn runtime_formula_scope_exact_raw_extent_and_conservative_literal_context() {
        let source = format!("Tiếng Việt\r\n  \\[ x + y \\] % keep\r\n{} suffix\r\n", DISPLAY.replace('\n', "\r\n"));
        let scopes = runtime_formulas(&source);
        assert_eq!(scopes.len(), 2);
        let old = &scopes[0];
        assert_eq!(&source[old.physical.clone()], "  \\[ x + y \\] % keep\r");
        assert_eq!(old.expression, "x + y");
        let (after, next) = runtime_plan(&source, old, "x^2 + y").unwrap().unwrap();
        assert_eq!(after, source.replacen("x + y", "x^2 + y", 1));
        assert_eq!(next.physical.end, old.physical.end + 2);
        assert_eq!(runtime_plan(&source, old, &old.expression), Ok(None));
        let mut forged = old.clone();
        forged.physical.start += 1;
        assert!(runtime_plan(&source, &forged, "x").is_err());
        for prefix in [
            "\\verbfoofoo\n",
            "\\verb|unclosed\n",
            "\\begin{verbatim}\ntext \\end{verbatim}\n",
            "\\begin{minted}{tex}\ntext\n\\end{minted}\n",
            "text $unterminated\n",
            "text #hidden\n",
            "\\begin{document} text\n\\end{document}\n",
        ] {
            assert!(runtime_formulas(&format!("{prefix}{DISPLAY}")).is_empty(), "{prefix:?}");
        }
        let safe = format!("\\verb|literal|\n\\begin{{verbatim}}\nnot math\n\\end{{verbatim}}\n{DISPLAY}");
        assert_eq!(runtime_formulas(&safe).len(), 1);
    }

    #[test]
    fn formula_budget_bounds_and_post_splice_recheck() {
        assert_eq!(validate(&"x".repeat(MAX_BODY + 1)), Err(Error::TooLarge));
        assert_eq!(validate(&"x".repeat(MAX_TOKENS + 1)), Err(Error::TooLarge));
        assert_eq!(validate(&format!("{}x{}", "{".repeat(MAX_DEPTH), "}".repeat(MAX_DEPTH))), Ok(()));
        assert!(validate(&format!("{}x{}", "{".repeat(MAX_DEPTH + 1), "}".repeat(MAX_DEPTH + 1))).is_err());
        assert_eq!(scan(&"x".repeat(MAX_SOURCE + 1)), Err(Error::TooLarge));
        assert_eq!(scan(&"$".repeat(MAX_MARKERS + 1)), Err(Error::TooLarge));
        assert_eq!(scan(&"\\%".repeat(MAX_CONTROLS + 1)), Err(Error::TooLarge));
        assert_eq!(scan(&DISPLAY.repeat(MAX_TARGETS + 1)), Err(Error::TooLarge));
        let oversized = format!("\\[\n% {}\nx\n\\]\n", "x".repeat(MAX_TARGET));
        assert!(scan(&oversized).unwrap().is_empty());
        let source = format!("{DISPLAY}%{}\n", "x".repeat(MAX_SOURCE - DISPLAY.len() - 2));
        assert_eq!(one(&source).plan(0, &"x".repeat(512)).err(), Some(Error::TooLarge));
        assert_eq!(one(DISPLAY).plan(0, "x").unwrap().apply(DISPLAY).unwrap().unwrap(), "\\[\n  x\n\\]\n");
    }
}
