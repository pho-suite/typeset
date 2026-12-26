//! `tabular` bodies with the exact byte range of every cell, so a structured edit can replace
//! one cell and leave comments, rules, escaped ampersands and other cells untouched.
//!
//! Only `tabular`/`tabular*`/`tabularx`/`array` are recognised; nested tables are skipped, and
//! anything ambiguous falls back to no cells (the source stays editable as text).

pub(crate) mod visual_context;

pub struct Cell {
    pub row: usize,
    pub column: usize,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

pub struct Table {
    pub start: usize,
    pub end: usize,
    pub body_start: usize,
    pub body_end: usize,
    pub cells: Vec<Cell>,
    // Raw lexical row spans, indexed by the same zero-based row as each Cell.
    // Trimmed cell ranges alone cannot identify the start of an empty row or
    // distinguish two rows sharing one physical line.
    row_spans: Vec<RowSpan>,
}

struct RowSpan {
    start: usize,
    content_end: usize,
    end: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    Hline,
    Top,
    Mid,
    Bottom,
}

impl Rule {
    fn command(self) -> &'static str {
        match self {
            Self::Hline => "\\hline",
            Self::Top => "\\toprule",
            Self::Mid => "\\midrule",
            Self::Bottom => "\\bottomrule",
        }
    }
}

impl Table {
    /// Tables with merged cells need the source: column counts and cell positions are ambiguous.
    pub fn complex(&self) -> bool {
        self.cells.iter().any(|cell| contains_command(&cell.text, "\\multicolumn") || contains_command(&cell.text, "\\multirow"))
    }

    pub fn columns(&self) -> usize {
        self.cells.iter().map(|cell| cell.column).max().map_or(0, |column| column + 1)
    }

    pub fn rows(&self) -> usize {
        self.cells.iter().map(|cell| cell.row).max().map_or(0, |row| row + 1)
    }
}

fn contains_command(text: &str, command: &str) -> bool {
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(offset) = text[from..].find(command) {
        let at = from + offset;
        let mut backslashes = 0;
        let mut index = at;
        while index > 0 && bytes[index - 1] == b'\\' {
            backslashes += 1;
            index -= 1;
        }
        if backslashes % 2 == 0 {
            return true;
        }
        from = at + 1;
    }
    false
}

/// A new empty row with the table's column count, ready to insert after `row`.
pub fn insert_row(text: &str, table: &Table, row: usize) -> Option<String> {
    let (_, end) = row_bounds(text, table, row)?;
    // The new row starts a line; an inline table would be rewritten, so it stays in the source.
    if end != table.body_start && !text[..end].ends_with('\n') {
        return None;
    }
    let cells = vec![""; table.columns()].join(" & ");
    Some(format!("{}{cells} \\\\\n{}", &text[..end], &text[end..]))
}

/// Removes only a line-formatted row inside the table body, including its own
/// row break and an optional newline; the last row may omit either.
pub fn delete_row(text: &str, table: &Table, row: usize) -> Option<String> {
    // Rules-only pseudo rows are not a second data row.
    if !table.cells.iter().any(|cell| cell.row != row) {
        return None;
    }
    let (start, end) = row_bounds(text, table, row)?;
    apply_edits(text, vec![(start, end, String::new())])
}

/// Adds an empty cell after `column` in every row and one `l` to the spec.
pub fn insert_column(text: &str, table: &Table, column: usize) -> Option<String> {
    checked_row_header(text, table)?;
    if table.complex() {
        return None;
    }
    let (spec_start, spec_end, expanded, columns) = spec_with_columns(text, table)?;
    if table.columns() != columns.len() || column >= columns.len() {
        return None;
    }
    let at = columns[column].unit_end;
    let mut edits = vec![spec_edit(text, spec_start, spec_end, &expanded, at, at, "l")];
    for row in 0..table.rows() {
        let cell = table.cells.iter().find(|cell| cell.row == row && cell.column == column)?;
        edits.push((cell.end, cell.end, " & ".to_owned()));
    }
    apply_edits(text, edits)
}

/// Removes `column` from every row and from the spec, keeping surrounding rules tidy.
pub fn delete_column(text: &str, table: &Table, column: usize) -> Option<String> {
    checked_row_header(text, table)?;
    if table.complex() {
        return None;
    }
    if table.columns() < 2 {
        return None;
    }
    let (spec_start, spec_end, expanded, columns) = spec_with_columns(text, table)?;
    if table.columns() != columns.len() || column >= columns.len() {
        return None;
    }
    let target = &columns[column];
    let mut from = target.unit_start;
    let to = target.unit_end;
    // `l|c|r` removing the middle column should leave `l|r`, not `l||r`.
    if from > 0 && expanded.as_bytes()[from - 1] == b'|' && expanded.as_bytes().get(to) == Some(&b'|') {
        from -= 1;
    }
    let mut edits = vec![spec_edit(text, spec_start, spec_end, &expanded, from, to, "")];
    for row in 0..table.rows() {
        let cell = table.cells.iter().find(|cell| cell.row == row && cell.column == column)?;
        match table.cells.iter().find(|next| next.row == row && next.column == column + 1) {
            // The separator before the next cell goes with the removed cell.
            Some(next) => edits.push((cell.start, next.start, String::new())),
            None => {
                let previous = table.cells.iter().find(|next| next.row == row && next.column + 1 == column)?;
                edits.push((previous.end, cell.end, String::new()));
            }
        }
    }
    apply_edits(text, edits)
}

/// Replaces the cells from `row, column` with `rows` (ragged rows are allowed); refuses when
/// they do not fit or a value would break the table structure.
pub fn fill_cells(text: &str, table: &Table, row: usize, column: usize, rows: &[Vec<String>]) -> Option<String> {
    if table.complex() {
        return None;
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if rows.is_empty() || width == 0 || rows.len() > table.rows().saturating_sub(row) || width > table.columns().saturating_sub(column) {
        return None;
    }
    let mut pending = std::collections::BTreeMap::new();
    for (offset_row, values) in rows.iter().enumerate() {
        for (offset_column, value) in values.iter().enumerate() {
            pending.insert((row + offset_row, column + offset_column), value.as_str());
        }
    }
    let mut replacements = Vec::with_capacity(pending.len());
    for cell in &table.cells {
        if let Some(value) = pending.remove(&(cell.row, cell.column)) {
            replacements.push((cell, value));
        }
    }
    if !pending.is_empty() {
        return None;
    }
    replace_cells(text, table, &replacements)
}

/// Only a unique scanner-issued cell anchor can address a raw structured action.
pub fn unique_cell_start(scanned: &[Table], start: usize) -> Option<(&Table, &Cell)> {
    let mut matches = scanned.iter().flat_map(|table| table.cells.iter().filter(move |cell| cell.start == start).map(move |cell| (table, cell)));
    let chosen = matches.next()?;
    matches.next().is_none().then_some(chosen)
}

/// Splice exactly the selected cell bytes. The shared scanner must recover the
/// same table and all other cells with byte-identical text. Unsupported syntax
/// stays in Code rather than guessing about TeX macro expansion.
pub fn replace_cells(text: &str, table: &Table, replacements: &[(&Cell, &str)]) -> Option<String> {
    checked_row_header(text, table)?;
    if table.complex() || text.len() as u64 > pho_typeset_project::MAX_FILE_BYTES {
        return None;
    }
    let mut edits = Vec::new();
    let mut expected_values = std::collections::BTreeMap::new();
    let mut anchor_counts = std::collections::BTreeMap::new();
    for (cell, value) in replacements {
        if !valid_cell_replacement(value) {
            return None;
        }
        let value = value.trim();
        if expected_values.insert((cell.row, cell.column), value).is_some() {
            return None;
        }
        if value == cell.text {
            continue;
        }
        if !valid_cell_replacement(&cell.text) || text.get(cell.start..cell.end)? != cell.text {
            return None;
        }
        if anchor_counts.insert(cell.start, 0u8).is_some() {
            return None;
        }
        edits.push((cell.start, cell.end, value.to_owned()));
    }
    for other in &table.cells {
        if let Some(count) = anchor_counts.get_mut(&other.start) {
            *count = count.checked_add(1)?;
        }
    }
    if anchor_counts.values().any(|count| *count != 1) {
        return None;
    }
    let output_len =
        edits.iter().try_fold(text.len(), |len, (start, end, value)| len.checked_sub(end.checked_sub(*start)?)?.checked_add(value.len()))?;
    if output_len as u64 > pho_typeset_project::MAX_FILE_BYTES {
        return None;
    }
    let after = apply_edits(text, edits)?;
    if after.len() as u64 > pho_typeset_project::MAX_FILE_BYTES {
        return None;
    }
    if after == text {
        return Some(after);
    }
    let before_tables = scan(text);
    let after_tables = scan(&after);
    if before_tables.len() != after_tables.len() {
        return None;
    }
    let delta = after.len() as isize - text.len() as isize;
    let shifted = |offset: usize| offset.checked_add_signed(delta);
    for (before, current) in before_tables.iter().zip(&after_tables) {
        if before.start == table.start && before.end == table.end {
            if current.start != before.start
                || current.body_start != before.body_start
                || Some(current.end) != shifted(before.end)
                || Some(current.body_end) != shifted(before.body_end)
                || current.complex()
                || current.rows() != before.rows()
                || current.columns() != before.columns()
                || current.cells.len() != before.cells.len()
            {
                return None;
            }
            for (old, new) in before.cells.iter().zip(&current.cells) {
                let expected = expected_values.get(&(old.row, old.column)).copied().unwrap_or(old.text.as_str());
                if (new.row, new.column, new.text.as_str()) != (old.row, old.column, expected) {
                    return None;
                }
            }
        } else {
            let (start, end) = if before.start >= table.end { (shifted(before.start)?, shifted(before.end)?) } else { (before.start, before.end) };
            if current.start != start || current.end != end || text.get(before.start..before.end)? != after.get(start..end)? {
                return None;
            }
        }
    }
    Some(after)
}

fn valid_cell_replacement(text: &str) -> bool {
    if text.len() > 64 * 1024 || text.contains("^^") {
        return false;
    }
    let mut chars = text.chars().peekable();
    let mut depth = 0usize;
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                let Some(next) = chars.next() else { return false };
                if next == '\\' || next.is_control() {
                    return false;
                }
                if next.is_ascii_alphabetic() {
                    let mut command = String::from(next);
                    while chars.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                        let Some(letter) = chars.next() else { return false };
                        command.push(letter);
                    }
                    if matches!(
                        command.as_str(),
                        "begin"
                            | "end"
                            | "hline"
                            | "toprule"
                            | "midrule"
                            | "bottomrule"
                            | "cline"
                            | "multicolumn"
                            | "multirow"
                            | "tabularnewline"
                            | "cr"
                            | "crcr"
                            | "omit"
                            | "span"
                            | "noalign"
                            | "intertext"
                            | "halign"
                            | "bgroup"
                            | "egroup"
                            | "begingroup"
                            | "endgroup"
                            | "endinput"
                            | "catcode"
                            | "verb"
                            | "verbout"
                            | "csname"
                            | "endcsname"
                            | "def"
                            | "gdef"
                            | "let"
                    ) {
                        return false;
                    }
                }
            }
            '{' => depth += 1,
            '}' => {
                let Some(value) = depth.checked_sub(1) else { return false };
                depth = value;
            }
            '&' | '%' => return false,
            c if c.is_control() && c != '\t' => return false,
            _ => {}
        }
    }
    depth == 0
}

/// A cell value that cannot end the row, add a column or unbalance braces.
fn valid_cell(text: &str) -> bool {
    if text.contains('\n') {
        return false;
    }
    let mut depth = 0i32;
    let mut escaped = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => {
                if chars.peek() == Some(&'\\') {
                    return false;
                }
                escaped = true;
            }
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            '&' => return false,
            _ => {}
        }
    }
    depth == 0
}

/// The table's column letters, when every column is a single letter (bars and decorations are
/// ignored, repeated `*{n}{…}` specs are expanded for reading).
pub fn alignment(text: &str, table: &Table) -> Option<String> {
    checked_row_header(text, table)?;
    if table.complex() {
        return None;
    }
    let (_, _, _, columns) = spec_with_columns(text, table)?;
    if columns.len() != table.columns() {
        return None;
    }
    columns.iter().map(|column| column.letter).collect()
}

/// Whether the table uses booktabs rules rather than `\hline`.
pub fn booktabs(text: &str, table: &Table) -> bool {
    rules(text, table).is_some_and(|rules| rules.iter().any(|(_, rule)| *rule != Rule::Hline))
}

/// Changes one column's alignment letter (`l`, `c` or `r`) in a spec, keeping decorations and
/// rewriting a repeated `*{n}{…}` group only when the changed column is inside it.
pub fn set_alignment(text: &str, table: &Table, column: usize, alignment: char) -> Option<String> {
    checked_row_header(text, table)?;
    if table.complex() {
        return None;
    }
    if !matches!(alignment, 'l' | 'c' | 'r') {
        return None;
    }
    let (spec_start, spec_end, expanded, columns) = spec_with_columns(text, table)?;
    if columns.len() != table.columns() || column >= columns.len() {
        return None;
    }
    let target = &columns[column];
    let current = target.letter?;
    if current == alignment {
        return Some(text.to_owned());
    }
    let edit = spec_edit(text, spec_start, spec_end, &expanded, target.core_start, target.core_end, &alignment.to_string());
    apply_edits(text, vec![edit])
}

/// Converts the table's own-line rules between `\hline` and booktabs, adding top and bottom
/// rules when the table has none. Mixed styles and inline tables stay in the source.
pub fn set_rules(text: &str, table: &Table, to_booktabs: bool) -> Option<String> {
    checked_row_header(text, table)?;
    if table.complex() {
        return None;
    }
    let found = rules(text, table)?;
    let has_hline = found.iter().any(|(_, rule)| *rule == Rule::Hline);
    let has_booktabs = found.iter().any(|(_, rule)| *rule != Rule::Hline);
    if has_hline && has_booktabs {
        return None;
    }
    if to_booktabs {
        if has_booktabs {
            return Some(text.to_owned());
        }
        if !has_hline {
            if !text[..table.body_end].ends_with('\n') {
                return None;
            }
            return apply_edits(
                text,
                vec![(table.body_start, table.body_start, "\\toprule\n".to_owned()), (table.body_end, table.body_end, "\\bottomrule\n".to_owned())],
            );
        }
        let last = found.len() - 1;
        let edits = found
            .iter()
            .enumerate()
            .map(|(index, (at, _))| {
                let new = if index == 0 {
                    "\\toprule"
                } else if index == last {
                    "\\bottomrule"
                } else {
                    "\\midrule"
                };
                (*at, at + "\\hline".len(), new.to_owned())
            })
            .collect();
        apply_edits(text, edits)
    } else {
        if !has_booktabs {
            return Some(text.to_owned());
        }
        let edits =
            found.iter().filter(|(_, rule)| *rule != Rule::Hline).map(|(at, rule)| (*at, at + rule.command().len(), "\\hline".to_owned())).collect();
        apply_edits(text, edits)
    }
}

/// Rule commands that sit on a line of their own, with their byte offset.
fn rules(text: &str, table: &Table) -> Option<Vec<(usize, Rule)>> {
    checked_row_header(text, table)?;
    let body = text.get(table.body_start..table.body_end)?;
    let rule_for = |word: &str| match word {
        "\\hline" => Some(Rule::Hline),
        "\\toprule" => Some(Rule::Top),
        "\\midrule" => Some(Rule::Mid),
        "\\bottomrule" => Some(Rule::Bottom),
        _ => None,
    };
    let lexed = crate::tex_lexer::lex(body);
    let mut commands = std::collections::BTreeMap::new();
    for token in &lexed.tokens {
        if token.kind == crate::tex_lexer::TokenKind::Command
            && let Some(rule) = rule_for(&body[token.start..token.end])
        {
            if token.depth != 0 {
                return None;
            }
            commands.insert(token.start, rule);
        }
    }
    let mut found = Vec::new();
    let mut offset = 0usize;
    for line in body.split_inclusive('\n') {
        if let Some(rule) = rule_for(line.trim()) {
            let at = offset + line.len() - line.trim_start().len();
            // Raw own-line matches inside verbatim/math/comments/nested groups
            // are not outer rule commands. Never convert them or insert new
            // rules on the assumption that they are absent.
            if commands.remove(&at) != Some(rule) {
                return None;
            }
            found.push((table.body_start + at, rule));
        }
        offset += line.len();
    }
    // Inline or otherwise ambiguous outer rules are not a supported style.
    if !commands.is_empty() {
        return None;
    }
    Some(found)
}

/// The bytes of a `{…}` group holding the column spec. Parsing of rules, decorations and repeats
/// happens in [`spec_with_columns`]; anything too complex returns `None` and stays in the source.
fn column_spec(text: &str, table: &Table) -> Option<(usize, usize)> {
    let mut index = table.start;
    index += "\\begin{".len();
    let name_end = text[index..].find('}')? + index;
    let name = &text[index..name_end];
    index = name_end + 1;
    if matches!(name, "tabular*" | "tabularx") {
        index = after_group(text, index)?;
    }
    index = skip_spaces(text, index)?;
    if text[index..].starts_with('[') {
        index += text[index..].find(']')? + 1;
        index = skip_spaces(text, index)?;
    }
    if !text[index..].starts_with('{') {
        return None;
    }
    let close = matching_brace(text, index)?;
    (close < table.body_start).then_some((index + 1, close))
}

fn after_group(text: &str, mut index: usize) -> Option<usize> {
    index = skip_spaces(text, index)?;
    if !text[index..].starts_with('{') {
        return None;
    }
    matching_brace(text, index).map(|close| close + 1)
}

fn skip_spaces(text: &str, mut index: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    while matches!(bytes.get(index), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        index += 1;
    }
    (index <= text.len()).then_some(index)
}

fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, byte) in text.as_bytes()[open..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

#[derive(Clone)]
struct SpecColumn {
    /// The column plus its adjacent `>{…}`/`<{…}` decorations.
    unit_start: usize,
    unit_end: usize,
    /// The alignment letter (or `p{…}`/`m{…}`/`b{…}` group) itself.
    core_start: usize,
    core_end: usize,
    /// The alignment letter, or `None` for `p{…}`/`m{…}`/`b{…}`.
    letter: Option<char>,
}

const MAX_SPEC_EXPANSION: usize = 256;
const MAX_SPEC_BYTES: usize = 8192;

/// Expands `*{n}{spec}` groups for reading or editing. `@`, `>` and `<` decoration groups are
/// copied verbatim so their contents are never expanded. Anything malformed or too large returns
/// `None`, leaving the table to the source.
fn expand_repeats(spec: &str, depth: usize) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let bytes = spec.as_bytes();
    let mut out = String::with_capacity(spec.len());
    let mut index = 0;
    while index < spec.len() {
        let byte = bytes[index];
        match byte {
            b'@' | b'>' | b'<' => {
                let start = index;
                index += 1;
                while matches!(bytes.get(index), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                    index += 1;
                }
                if bytes.get(index) != Some(&b'{') {
                    return None;
                }
                let close = matching_brace(spec, index)?;
                out.push_str(&spec[start..=close]);
                index = close + 1;
            }
            b'*' => {
                index += 1;
                while matches!(bytes.get(index), Some(b' ' | b'\t')) {
                    index += 1;
                }
                if bytes.get(index) != Some(&b'{') {
                    return None;
                }
                let count_close = matching_brace(spec, index)?;
                let count_text = &spec[index + 1..count_close];
                if count_text.is_empty() || !count_text.bytes().all(|byte| byte.is_ascii_digit()) {
                    return None;
                }
                let count: usize = count_text.parse().ok()?;
                if count == 0 || count > MAX_SPEC_EXPANSION {
                    return None;
                }
                index = count_close + 1;
                while matches!(bytes.get(index), Some(b' ' | b'\t')) {
                    index += 1;
                }
                if bytes.get(index) != Some(&b'{') {
                    return None;
                }
                let inner_close = matching_brace(spec, index)?;
                let inner = expand_repeats(&spec[index + 1..inner_close], depth + 1)?;
                if out.len().saturating_add(inner.len().saturating_mul(count)) > MAX_SPEC_BYTES {
                    return None;
                }
                for _ in 0..count {
                    out.push_str(&inner);
                }
                index = inner_close + 1;
            }
            b'{' => {
                let close = matching_brace(spec, index)?;
                out.push_str(&spec[index..=close]);
                index = close + 1;
            }
            _ => {
                let ch = spec[index..].chars().next()?;
                out.push(ch);
                index += ch.len_utf8();
            }
        }
    }
    Some(out)
}

/// Columns of an expanded spec. `|` and spaces are ignored; `@{…}` separators are skipped,
/// `>{…}` prefixes and `<{…}` suffixes stay attached to their column. `None` means the spec is
/// too complex and stays in the source.
fn parse_columns(spec: &str) -> Option<Vec<SpecColumn>> {
    let bytes = spec.as_bytes();
    let mut columns: Vec<SpecColumn> = Vec::new();
    let mut pending_start: Option<usize> = None;
    let mut index = 0;
    while index < spec.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() || byte == b'|' {
            index += 1;
            continue;
        }
        if matches!(byte, b'@' | b'>' | b'<') {
            let start = index;
            index += 1;
            while matches!(bytes.get(index), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                index += 1;
            }
            if bytes.get(index) != Some(&b'{') {
                return None;
            }
            let close = matching_brace(spec, index)?;
            let end = close + 1;
            match byte {
                b'>' => {
                    if pending_start.is_none() {
                        pending_start = Some(start);
                    }
                }
                b'<' => {
                    let previous = columns.last_mut()?;
                    previous.unit_end = end;
                }
                _ => {}
            }
            index = end;
            continue;
        }
        // Repeats were expanded before parsing; `*` here means malformed decoration.
        if byte == b'*' || !byte.is_ascii_alphabetic() {
            return None;
        }
        let start = pending_start.take().unwrap_or(index);
        let (core_end, letter) = if matches!(byte, b'p' | b'm' | b'b') && bytes.get(index + 1) == Some(&b'{') {
            let close = matching_brace(spec, index + 1)?;
            (close + 1, None)
        } else {
            (index + 1, Some(byte as char))
        };
        columns.push(SpecColumn { unit_start: start, unit_end: core_end, core_start: index, core_end, letter });
        index = core_end;
    }
    if pending_start.is_some() {
        return None;
    }
    Some(columns)
}

fn spec_with_columns(text: &str, table: &Table) -> Option<(usize, usize, String, Vec<SpecColumn>)> {
    let (start, end) = column_spec(text, table)?;
    let expanded = expand_repeats(&text[start..end], 0)?;
    let columns = parse_columns(&expanded)?;
    Some((start, end, expanded, columns))
}

/// Builds a document edit for a change inside the expanded spec. When no repeat was expanded the
/// original span is edited in place; otherwise the whole spec is replaced with its expanded form.
fn spec_edit(text: &str, spec_start: usize, spec_end: usize, expanded: &str, from: usize, to: usize, replacement: &str) -> (usize, usize, String) {
    if expanded == &text[spec_start..spec_end] {
        (spec_start + from, spec_start + to, replacement.to_owned())
    } else {
        (spec_start, spec_end, format!("{}{}{}", &expanded[..from], replacement, &expanded[to..]))
    }
}

/// Applies disjoint `(start, end, replacement)` edits, refusing overlaps and invalid ranges.
fn apply_edits(text: &str, mut edits: Vec<(usize, usize, String)>) -> Option<String> {
    edits.sort_by_key(|(start, end, _)| (*start, *end));
    let output_len = edits
        .iter()
        .try_fold(text.len(), |size, (start, end, replacement)| size.checked_sub(end.checked_sub(*start)?)?.checked_add(replacement.len()))?;
    if output_len as u64 > pho_typeset_project::MAX_FILE_BYTES {
        return None;
    }
    let mut out = String::with_capacity(output_len);
    let mut cursor = 0;
    for (start, end, replacement) in edits {
        if start < cursor || end < start || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return None;
        }
        out.push_str(&text[cursor..start]);
        out.push_str(&replacement);
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    Some(out)
}

/// Optional row-break spacing belongs to the same physical line, entirely in
/// this table's body. Unclosed/nested options or an ambiguous comment/escape
/// are unsupported; never search a later row or another environment for `]`.
fn row_break_end(text: &str, after_break: usize, body_end: usize) -> Option<usize> {
    let suffix = text.get(after_break..body_end)?;
    let trimmed = suffix.trim_start_matches([' ', '\t']);
    if !trimmed.starts_with('[') {
        return Some(after_break);
    }
    let at = after_break + suffix.len() - trimmed.len();
    // Stop at the first close/newline, not the end of the physical
    // line. Otherwise packed rows with valid options repeatedly scan the
    // entire remaining line and make the synchronous cell scan quadratic.
    let close = trimmed.find([']', '\r', '\n'])?;
    if trimmed.as_bytes().get(close) != Some(&b']') {
        return None;
    }
    let argument = trimmed.get(1..close)?;
    if argument.contains(['[', '%', '&']) || argument.ends_with('\\') || !valid_cell(argument) {
        return None;
    }
    Some(at + close + 1)
}

/// The scanner's body_start is the first newline after \begin, which
/// may fall inside a multiline column/width spec. Before a row mutation,
/// verify a complete, unambiguous header ending before that newline.
fn checked_row_header(text: &str, table: &Table) -> Option<()> {
    let (spec_start, spec_close) = column_spec(text, table)?;
    let header = text.get(table.start..table.body_start)?;
    let open = spec_start.checked_sub(1)?.checked_sub(table.start)?;
    let close = spec_close.checked_sub(table.start)?;
    let through_spec = header.get(..=close)?;
    // column_spec uses raw brace counting: a comment or escaped brace
    // inside the header can make that raw candidate misleading, including
    // in a preceding width/position argument. Fail closed, but still
    // allow a genuine trailing comment after the checked specification.
    if through_spec.contains('%') || through_spec.contains("\\{") || through_spec.contains("\\}") {
        return None;
    }
    let lexed = crate::tex_lexer::lex(header);
    let opening =
        lexed.tokens.iter().position(|token| token.kind == crate::tex_lexer::TokenKind::OpenBrace && token.start == open && token.depth == 0)?;
    let closing = lexed.tokens.get(opening + 1..)?.iter().find(|token| token.kind == crate::tex_lexer::TokenKind::CloseBrace && token.depth == 1)?;
    if closing.start != close {
        return None;
    }
    let header_tail = header.get(close.checked_add(1)?..)?.strip_suffix('\n')?;
    let header_tail = header_tail.strip_suffix('\r').unwrap_or(header_tail).trim_start_matches([' ', '\t']);
    if header_tail.contains(['\r', '\n']) || (!header_tail.is_empty() && !header_tail.starts_with('%')) {
        return None;
    }
    Some(())
}

/// The verified physical line span of this lexical row. A row shared with
/// adjacent data/rules, a trailing inline comment, or malformed metadata is
/// not safely line-formatted. Do not consume a newline beyond the closing
/// delimiter; if body_end immediately follows the row, stop there.
fn row_bounds(text: &str, table: &Table, row: usize) -> Option<(usize, usize)> {
    checked_row_header(text, table)?;
    let span = table.row_spans.get(row)?;
    let first = table.cells.iter().filter(|cell| cell.row == row).min_by_key(|cell| cell.column)?;
    let last = table.cells.iter().filter(|cell| cell.row == row).max_by_key(|cell| cell.column)?;
    if span.start < table.body_start
        || span.start > span.content_end
        || span.content_end > span.end
        || span.end > table.body_end
        || first.column != 0
        || first.start < span.start
        || last.end < first.start
        || last.end > span.content_end
    {
        return None;
    }
    let raw = text.get(span.start..span.content_end)?;
    // An empty first cell records its raw, not trimmed, offset: it can
    // precede the preceding row's newline. Locate this row's own first
    // non-space marker instead (an ampersand or the row break).
    let first_content = if first.text.is_empty() { span.start + raw.len() - raw.trim_start().len() } else { first.start };
    let start = text.get(table.body_start..first_content)?.rfind('\n').map_or(table.body_start, |offset| table.body_start + offset + 1);
    if start < span.start || !text.get(start..first_content)?.bytes().all(|byte| matches!(byte, b' ' | b'\t')) {
        return None;
    }
    // Own-line rules/comments embedded in a raw row without a clear
    // separator are ambiguous: do not remove them along with its data.
    if text.get(start..span.content_end)?.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with('%') || is_rule(trimmed)
    }) {
        return None;
    }
    if !text.get(last.end..span.content_end)?.chars().all(char::is_whitespace) {
        return None;
    }
    let at = if span.end == span.content_end { last.end } else { span.end };
    let tail = text.get(at..table.body_end)?;
    let trimmed = tail.trim_start_matches([' ', '\t']);
    let after_spaces = at + tail.len() - trimmed.len();
    let end = if trimmed.starts_with("\r\n") {
        after_spaces + 2
    } else if trimmed.starts_with('\n') {
        after_spaces + 1
    } else if trimmed.is_empty() {
        after_spaces
    } else {
        return None;
    };
    (start < end && end <= table.body_end).then_some((start, end))
}

const ENVIRONMENTS: [&str; 4] = ["tabular", "tabular*", "tabularx", "array"];

pub fn scan(text: &str) -> Vec<Table> {
    let lexed = crate::tex_lexer::lex(text);
    let mut tables = Vec::new();
    let mut cursor = 0usize;
    for token in &lexed.tokens {
        if token.start < cursor || token.kind != crate::tex_lexer::TokenKind::EnvironmentBegin {
            continue;
        }
        let name = environment(&text[token.start + 7..]).unwrap_or_default();
        if !ENVIRONMENTS.contains(&name.as_str()) {
            continue;
        }
        let Some(env) = lexed.environments.iter().find(|env| env.start == token.start && env.name == name) else {
            cursor = token.end;
            continue;
        };
        cursor = env.end;
        // Nested environments are not rewritten by the cell editor, and neither is anything
        // hidden inside a comment, verbatim region or math span (those never became tokens).
        if lexed.tokens.iter().any(|inner| {
            inner.start > env.begin_end && inner.start < env.body_end && matches!(inner.kind, crate::tex_lexer::TokenKind::EnvironmentBegin)
        }) {
            continue;
        }
        let body_start = match text[token.start..].find('\n') {
            Some(newline) => token.start + newline + 1,
            None => continue,
        };
        if body_start > env.body_end {
            continue;
        }
        let Some((cells, row_spans)) = cells(text, body_start, env.body_end) else {
            continue;
        };
        if !cells.is_empty() {
            tables.push(Table { start: env.start, end: env.end, body_start, body_end: env.body_end, cells, row_spans });
        }
    }
    tables
}

fn environment(rest: &str) -> Option<String> {
    let end = rest.find('}')?;
    Some(rest[..end].to_owned())
}

/// Rows split at an unescaped `\\`, cells at an unescaped `&`, both outside braces, math,
/// comments and verbatim-like regions. The shared lexer already hides those states.
fn cells(text: &str, start: usize, end: usize) -> Option<(Vec<Cell>, Vec<RowSpan>)> {
    let mut cells = Vec::new();
    let mut row_spans = Vec::new();
    let (mut row, mut column) = (0usize, 0usize);
    let mut row_start = start;
    let mut cell_start = start;
    let lexed = crate::tex_lexer::lex(text.get(start..end)?);
    let push = |cells: &mut Vec<Cell>, row: usize, column: usize, from: usize, to: usize| {
        // Rules sit on their own lines inside the body but not between cells: strip any that
        // start this cell rather than dropping the cell text after them.
        let mut from = from;
        let mut stripped_rule = false;
        loop {
            let raw = &text[from..to];
            let trimmed = raw.trim_start();
            let Some(rule) = rule_prefix(trimmed) else { break };
            from += raw.len() - trimmed.len() + rule;
            stripped_rule = true;
        }
        let raw = &text[from..to];
        let leading = raw.len() - raw.trim_start().len();
        let trailing = raw.trim_end().len();
        if trailing <= leading {
            // A rules-only row is not a cell; a genuinely empty cell stays editable.
            if stripped_rule {
                return;
            }
            cells.push(Cell { row, column, text: String::new(), start: from, end: from });
            return;
        }
        cells.push(Cell { row, column, text: raw[leading..trailing].to_owned(), start: from + leading, end: from + trailing });
    };
    let mut skip_until = start;
    for token in &lexed.tokens {
        let token_start = start + token.start;
        let token_end = start + token.end;
        if token_start < skip_until || token.depth != 0 {
            continue;
        }
        match token.kind {
            crate::tex_lexer::TokenKind::RowBreak => {
                push(&mut cells, row, column, cell_start, token_start);
                row += 1;
                column = 0;
                let index = row_break_end(text, token_end, end)?;
                row_spans.push(RowSpan { start: row_start, content_end: token_start, end: index });
                row_start = index;
                skip_until = index;
                cell_start = index;
            }
            crate::tex_lexer::TokenKind::Ampersand => {
                push(&mut cells, row, column, cell_start, token_start);
                column += 1;
                cell_start = token_end;
            }
            _ => {}
        }
    }
    // Text after the last row break and before `\end{tabular}` is not a cell; an empty segment
    // after an `&`, on the other hand, is a deliberately empty cell.
    if !(row > 0 && column == 0 && text.get(cell_start..end)?.trim().is_empty()) {
        push(&mut cells, row, column, cell_start, end);
        row_spans.push(RowSpan { start: row_start, content_end: end, end });
    }
    // Rules-only pseudo-cells (`\hline`, `\toprule`) are not columns.
    cells.retain(|cell| !is_rule(&cell.text));
    Some((cells, row_spans))
}

fn is_rule(text: &str) -> bool {
    rule_prefix(text.trim()).is_some()
}

/// Length of a leading rule command, including `\cline{...}`'s argument.
fn rule_prefix(text: &str) -> Option<usize> {
    let command_end = |rest: &str| !rest.as_bytes().first().is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'@');
    for rule in ["\\hline", "\\toprule", "\\midrule", "\\bottomrule"] {
        if text.strip_prefix(rule).is_some_and(command_end) {
            return Some(rule.len());
        }
    }
    let rest = text.strip_prefix("\\cline")?;
    if !command_end(rest) {
        return None;
    }
    let argument = rest.trim_start_matches([' ', '\t']);
    let argument = argument.strip_prefix('{')?;
    let close = argument.find('}')?;
    let (left, right) = argument[..close].split_once('-')?;
    if left.is_empty() || right.is_empty() || !left.bytes().all(|byte| byte.is_ascii_digit()) || !right.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(text.len() - argument.len() + close + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_keep_exact_ranges_and_escaped_ampersands() {
        let text = "\\begin{tabular}{ll}\n\\toprule\nName & A \\& B \\\\\n50\\% & $x & y$ \\\\\n\\bottomrule\n\\end{tabular}\n";
        let tables = scan(text);
        assert_eq!(tables.len(), 1);
        let cells = &tables[0].cells;
        assert_eq!(cells.len(), 4, "{cells:?}", cells = cells.iter().map(|cell| &cell.text).collect::<Vec<_>>());
        assert_eq!((cells[0].row, cells[0].column), (0, 0));
        assert_eq!(cells[1].text, "A \\& B");
        assert_eq!(&text[cells[1].start..cells[1].end], "A \\& B");
        assert_eq!(cells[3].text, "$x & y$");
        assert_eq!(&text[cells[3].start..cells[3].end], "$x & y$");
    }

    #[test]
    fn table_row_delete_boundary_keeps_closer_and_following_source_exactly() {
        for newline in ["\n", "\r\n"] {
            let prefix = format!("Đầu 🦀{newline}\\begin{{tabular}}{{ll}}{newline}A & B \\\\{newline}");
            for row in ["Cuối & đích", "Cuối & đích \\\\", "Cuối & đích \\\\[2pt]", "Cuối & đích \\\\ [2pt]"] {
                for separator in ["", newline] {
                    for suffix in ["\\end{tabular}", "\\end{tabular}\n\\label{keep} AFTER"] {
                        let source = format!("{prefix}{row}{separator}{suffix}");
                        let tables = scan(&source);
                        assert_eq!(tables.len(), 1, "{source:?}");
                        assert_eq!(tables[0].rows(), 2, "{source:?}");
                        assert_eq!(delete_row(&source, &tables[0], 1), Some(format!("{prefix}{suffix}")), "{source:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn table_row_delete_boundary_preserves_rules_empty_rows_and_other_lines() {
        let prefix = "\\begin{tabular}{ll}\r\n\\toprule\r\nA & B \\\\[2pt]\r\n";
        let row = " &  \\\\\r\n";
        let suffix = "C & D \\\\\r\n\\bottomrule\r\n\\end{tabular}\r\nAFTER";
        let source = format!("{prefix}{row}{suffix}");
        let table = &scan(&source)[0];
        assert_eq!(table.rows(), 3);
        assert_eq!(delete_row(&source, table, 1), Some(format!("{prefix}{suffix}")));
        assert_eq!(delete_row(&source, table, 2), Some(format!("{prefix}{row}\\bottomrule\r\n\\end{{tabular}}\r\nAFTER")));
        let single = "\\begin{tabular}{l}\n\\toprule\nOne \\\\\n\\bottomrule\n\\end{tabular}";
        assert!(delete_row(single, &scan(single)[0], 0).is_none());
    }

    #[test]
    fn table_row_delete_boundary_refuses_shared_lines_and_trailing_comment_or_rule() {
        for body in ["A & B \\\\ C & D \\\\\n", "A & B \\\\ % keep me\nC & D \\\\\n", "A & B \\\\\\hline\nC & D \\\\\n"] {
            let source = format!("\\begin{{tabular}}{{ll}}\n{body}\\end{{tabular}}\nAFTER");
            let tables = scan(&source);
            assert_eq!(tables.len(), 1, "{source:?}");
            assert!(delete_row(&source, &tables[0], 0).is_none(), "{source:?}");
            // The second row is also ambiguous when it shares the first's physical line.
            if body.starts_with("A & B \\\\ C") {
                assert!(delete_row(&source, &tables[0], 1).is_none());
            }
        }
        // Without a terminator it is unclear whether these separate lines
        // belong to the final data row. They must not disappear.
        for tail in ["\\bottomrule", "% leave this comment"] {
            let source = format!("\\begin{{tabular}}{{ll}}\nA & B \\\\\nC & D\n{tail}\n\\end{{tabular}}\nAFTER");
            let tables = scan(&source);
            assert_eq!(tables.len(), 1, "{source:?}");
            assert!(delete_row(&source, &tables[0], 1).is_none(), "{source:?}");
        }
    }

    #[test]
    fn table_row_delete_boundary_refuses_unclosed_or_ambiguous_spacing_without_panicking() {
        for spacing in ["[2pt", " [2pt", "[2pt\n]", "[[2pt]]", "[2pt% hidden ]", "[2pt\\]", "[2pt{]", "[A&B]"] {
            let source = format!("\\begin{{tabular}}{{ll}}\nA & B \\\\\nC & D \\\\{spacing}\\end{{tabular}}\n] unrelated source");
            assert!(scan(&source).is_empty(), "{source:?}");
        }
        let missing = "\\begin{tabular}{ll}\nA & B \\\\\nC & D";
        assert!(scan(missing).is_empty());
    }

    #[test]
    fn table_row_delete_boundary_packed_spacing_keeps_each_suffix_local() {
        // One physical line with hundreds of independently closed options.
        // The scanner must inspect each immediate option, not the remaining line.
        let mut prefix = "\\begin{tabular}{ll}\n".to_owned();
        for n in 0..512 {
            prefix.push_str(&format!("A{n} & B{n} \\\\[2pt] "));
        }
        prefix.push('\n');
        let suffix = "\\end{tabular}\nAFTER";
        let source = format!("{prefix}Cuối & đích{suffix}");
        let tables = scan(&source);
        assert_eq!(tables.len(), 1);
        let table = &tables[0];
        assert_eq!(table.rows(), 513);
        assert_eq!(table.row_spans.len(), 513);
        for span in &table.row_spans[..512] {
            assert_eq!(&source[span.content_end..span.end], "\\\\[2pt]");
        }
        assert!(delete_row(&source, table, 0).is_none());
        assert!(delete_row(&source, table, 511).is_none());
        assert_eq!(delete_row(&source, table, 512), Some(format!("{prefix}{suffix}")));
    }

    #[test]
    fn table_row_delete_boundary_rejects_partial_or_inline_headers() {
        for header in [
            "\\begin{tabular}{\nll}\n",
            "\\begin{tabular}{l% }\nl}\n",
            "\\begin{tabular}{l\\}\nl}\n",
            "\\begin{tabular}{ll}Inline & data \\\\\n",
            "\\begin{tabular}\n",
            "\\begin{tabular*}{\\linewidth\n}{ll}\n",
        ] {
            let closer = if header.starts_with("\\begin{tabular*}") { "\\end{tabular*}" } else { "\\end{tabular}" };
            let source = format!("{header}A & B \\\\\nC & D \\\\\n{closer}\nAFTER");
            let tables = scan(&source);
            assert_eq!(tables.len(), 1, "{source:?}");
            for row in 0..tables[0].rows() {
                assert!(delete_row(&source, &tables[0], row).is_none(), "{source:?}");
                assert!(insert_row(&source, &tables[0], row).is_none(), "{source:?}");
            }
        }
        let prefix = "\\begin{tabular}{ll} % keep header comment\r\nA & B \\\\\r\n";
        let suffix = "\\end{tabular}\r\nAFTER";
        let source = format!("{prefix}C & D{suffix}");
        let tables = scan(&source);
        assert_eq!(tables.len(), 1);
        assert_eq!(delete_row(&source, &tables[0], 1), Some(format!("{prefix}{suffix}")));
    }

    #[test]
    fn pasted_cells_fill_from_the_chosen_cell_and_reject_bad_values() {
        let text = "\\begin{tabular}{ll}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n";
        let table = &scan(text)[0];
        let rows = vec![vec!["1".to_owned(), "2".to_owned()], vec!["3".to_owned(), "4".to_owned()]];
        let filled = fill_cells(text, table, 0, 0, &rows).unwrap();
        assert_eq!(filled, "\\begin{tabular}{ll}\n1 & 2 \\\\\n3 & 4 \\\\\n\\end{tabular}\n");
        assert!(fill_cells(text, table, 1, 1, &rows).is_none());
        assert!(fill_cells(text, table, 0, 0, &[vec!["a & b".into()]]).is_none());
        assert!(fill_cells(text, table, 0, 0, &[vec!["{x".into()]]).is_none());
        assert!(fill_cells(text, table, 0, 0, &[vec!["A \\& B".into()]]).is_some());
    }

    #[test]
    fn rules_and_fixed_width_columns_stay_editable() {
        let text = "\\begin{tabular}{|l|c|}\nA & B \\\\\n\\end{tabular}\n";
        let table = &scan(text)[0];
        assert_eq!(alignment(text, table).as_deref(), Some("lc"));
        assert!(set_alignment(text, table, 0, 'r').unwrap().contains("{|r|c|}"));
        assert!(insert_column(text, table, 0).unwrap().contains("{|ll|c|}"));
        assert!(delete_column(text, table, 1).unwrap().contains("{|l|}"));

        let fixed = "\\begin{tabular}{|p{2cm}|l|}\nA & B \\\\\n\\end{tabular}\n";
        let table = &scan(fixed)[0];
        assert!(alignment(fixed, table).is_none());
        assert!(insert_column(fixed, table, 0).unwrap().contains("{|p{2cm}l|l|}"));
        assert!(delete_column(fixed, table, 0).unwrap().contains("{|l|}"));

        let merged = "\\begin{tabular}{lll}\n\\multicolumn{2}{c}{AB} & C \\\\\n1 & 2 & 3 \\\\\n\\end{tabular}\n";
        let table = &scan(merged)[0];
        assert!(table.complex());
        assert!(insert_column(merged, table, 0).is_none());
        let plain = "\\begin{tabular}{ll}\n\\text{not multicolumn} & B \\\\\n\\end{tabular}\n";
        assert!(!scan(plain)[0].complex());
        let escaped = "\\begin{tabular}{ll}\nA \\\\multicolumn & B \\\\\n\\end{tabular}\n";
        assert!(!scan(escaped)[0].complex());

        let decorated = "\\begin{tabular}{@{}l@{}}\nA \\\\\n\\end{tabular}\n";
        let table = &scan(decorated)[0];
        assert_eq!(alignment(decorated, table).as_deref(), Some("l"));
        assert!(insert_column(decorated, table, 0).unwrap().contains("{@{}ll@{}}"));
    }

    #[test]
    fn decorated_and_repeated_specs_are_editable_or_left_to_the_source() {
        let decorated = "\\begin{tabular}{@{}>{\\bfseries}l<{\\hspace{1em}}@{}c@{}}\nA & B \\\\\n\\end{tabular}\n";
        let table = &scan(decorated)[0];
        assert_eq!(alignment(decorated, table).as_deref(), Some("lc"));
        let aligned = set_alignment(decorated, table, 0, 'r').unwrap();
        assert!(aligned.contains(">{\\bfseries}r<{\\hspace{1em}}@{}c"), "{aligned}");
        let inserted = insert_column(decorated, table, 0).unwrap();
        assert!(inserted.contains("l<{\\hspace{1em}}l@{}c"), "{inserted}");

        let repeated = "\\begin{tabular}{*{3}{c}}\nA & B & C \\\\\n\\end{tabular}\n";
        let table = &scan(repeated)[0];
        assert_eq!(alignment(repeated, table).as_deref(), Some("ccc"));
        assert!(set_alignment(repeated, table, 1, 'r').unwrap().contains("{crc}"));
        assert!(insert_column(repeated, table, 1).unwrap().contains("{cclc}"));
        assert!(delete_column(repeated, table, 1).unwrap().contains("{cc}"));

        let malformed = "\\begin{tabular}{*{0}{c}}\nA \\\\\n\\end{tabular}\n";
        let table = &scan(malformed)[0];
        assert!(alignment(malformed, table).is_none());
        assert!(insert_column(malformed, table, 0).is_none());
    }

    #[test]
    fn tables_and_ampersands_inside_comments_verbatim_and_math_are_hidden() {
        let hidden = "% \\begin{tabular}{ll}A & B\\end{tabular}\n\\begin{verbatim}\n\\begin{tabular}{ll}A & B\\end{tabular}\n\\end{verbatim}\n\\begin{lstlisting}\n\\begin{tabular}{ll}A & B\\end{tabular}\n\\end{lstlisting}\n\\begin{minted}{tex}\n\\begin{tabular}{ll}A & B\\end{tabular}\n\\end{minted}\n";
        assert!(scan(hidden).is_empty());
        let text = "\\verb|\\begin{tabular}{ll}A & B\\end{tabular}|\n\\begin{tabular}{ll}\nA \\(x & y\\) & B \\[c & d\\] & C % & still comment\n\\\\\n\\end{tabular}\n";
        let table = &scan(text)[0];
        let cells = &table.cells;
        assert_eq!(cells.len(), 3, "{:?}", cells.iter().map(|cell| &cell.text).collect::<Vec<_>>());
        assert_eq!(cells[0].text, "A \\(x & y\\)");
        assert_eq!(cells[1].text, "B \\[c & d\\]");
        assert_eq!(cells[2].text, "C % & still comment");
        assert_eq!(&text[cells[0].start..cells[0].end], "A \\(x & y\\)");
    }

    #[test]
    fn unicode_cell_ranges_stay_on_char_boundaries() {
        let text = "\\begin{tabular}{ll}\nTiếng Việt & 50\\% \\verb|&| \\\\\n\\end{tabular}\n";
        let table = &scan(text)[0];
        assert_eq!(table.cells.len(), 2);
        assert_eq!(table.cells[0].text, "Tiếng Việt");
        assert_eq!(&text[table.cells[0].start..table.cells[0].end], "Tiếng Việt");
        assert!(text.is_char_boundary(table.cells[0].start) && text.is_char_boundary(table.cells[0].end));
    }

    #[test]
    fn nested_tables_are_not_rewritten() {
        let text = "\\begin{tabular}{l}\n\\begin{tabular}{l}x\\end{tabular}\n\\end{tabular}\n";
        assert!(scan(text).is_empty());
    }
}
