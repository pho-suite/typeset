//! `tabular` bodies with the exact byte range of every cell, so a structured edit can replace
//! one cell and leave comments, rules, escaped ampersands and other cells untouched.
//!
//! Only `tabular`/`tabular*`/`tabularx`/`array` are recognised; nested tables are skipped, and
//! anything ambiguous falls back to no cells (the source stays editable as text).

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
    pub fn columns(&self) -> usize {
        self.cells.iter().map(|cell| cell.column).max().map_or(0, |column| column + 1)
    }

    pub fn rows(&self) -> usize {
        self.cells.iter().map(|cell| cell.row).max().map_or(0, |row| row + 1)
    }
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

/// Removes `row`'s line, including its `\\`; the last row may omit it.
pub fn delete_row(text: &str, table: &Table, row: usize) -> Option<String> {
    if table.rows() < 2 {
        return None;
    }
    let (start, mut end) = row_bounds(text, table, row)?;
    if start != table.body_start && !text[..start].ends_with('\n') {
        return None;
    }
    if !text[..end].ends_with('\n') {
        end += text[end..].find('\n')? + 1;
    }
    Some(format!("{}{}", &text[..start], &text[end..]))
}

/// Adds an empty cell after `column` in every row and one `l` to the spec.
pub fn insert_column(text: &str, table: &Table, column: usize) -> Option<String> {
    let (spec_start, spec_end) = column_spec(text, table)?;
    let columns = spec_columns(&text[spec_start..spec_end])?;
    if table.columns() != columns.len() || column >= columns.len() {
        return None;
    }
    let at = spec_start + columns[column].end;
    let mut edits = vec![(at, at, "l".to_owned())];
    for row in 0..table.rows() {
        let cell = table.cells.iter().find(|cell| cell.row == row && cell.column == column)?;
        edits.push((cell.end, cell.end, " & ".to_owned()));
    }
    apply_edits(text, edits)
}

/// Removes `column` from every row and from the spec, keeping surrounding rules tidy.
pub fn delete_column(text: &str, table: &Table, column: usize) -> Option<String> {
    if table.columns() < 2 {
        return None;
    }
    let (spec_start, spec_end) = column_spec(text, table)?;
    let spec = &text[spec_start..spec_end];
    let columns = spec_columns(spec)?;
    if table.columns() != columns.len() || column >= columns.len() {
        return None;
    }
    let target = &columns[column];
    let mut from = spec_start + target.start;
    let to = spec_start + target.end;
    // `l|c` removing one of two neighbouring bars, rather than leaving `||`.
    if target.start > 0 && spec.as_bytes()[target.start - 1] == b'|' && spec.as_bytes().get(target.end) == Some(&b'|') {
        from -= 1;
    }
    let mut edits = vec![(from, to, String::new())];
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
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if rows.is_empty() || width == 0 || row + rows.len() > table.rows() || column + width > table.columns() {
        return None;
    }
    let mut edits = Vec::new();
    for (offset_row, values) in rows.iter().enumerate() {
        for (offset_column, value) in values.iter().enumerate() {
            let cell = table.cells.iter().find(|cell| cell.row == row + offset_row && cell.column == column + offset_column)?;
            let value = value.trim();
            if !valid_cell(value) {
                return None;
            }
            if cell.text != value {
                edits.push((cell.start, cell.end, value.to_owned()));
            }
        }
    }
    apply_edits(text, edits)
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

/// The table's column letters, when every column is a single letter (bars are ignored).
pub fn alignment(text: &str, table: &Table) -> Option<String> {
    let (start, end) = column_spec(text, table)?;
    let columns = spec_columns(&text[start..end])?;
    if columns.len() != table.columns() {
        return None;
    }
    columns.iter().map(|column| column.letter).collect()
}

/// Whether the table uses booktabs rules rather than `\hline`.
pub fn booktabs(text: &str, table: &Table) -> bool {
    rules(text, table).iter().any(|(_, rule)| *rule != Rule::Hline)
}

/// Changes one column's alignment letter (`l`, `c` or `r`) in a simple spec.
pub fn set_alignment(text: &str, table: &Table, column: usize, alignment: char) -> Option<String> {
    if !matches!(alignment, 'l' | 'c' | 'r') {
        return None;
    }
    let (start, end) = column_spec(text, table)?;
    let columns = spec_columns(&text[start..end])?;
    if columns.len() != table.columns() || column >= columns.len() {
        return None;
    }
    let target = &columns[column];
    let current = target.letter?;
    if current == alignment {
        return Some(text.to_owned());
    }
    apply_edits(text, vec![(start + target.start, start + target.end, alignment.to_string())])
}

/// Converts the table's own-line rules between `\hline` and booktabs, adding top and bottom
/// rules when the table has none. Mixed styles and inline tables stay in the source.
pub fn set_rules(text: &str, table: &Table, to_booktabs: bool) -> Option<String> {
    let found = rules(text, table);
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
fn rules(text: &str, table: &Table) -> Vec<(usize, Rule)> {
    let mut found = Vec::new();
    let body = &text[table.body_start..table.body_end];
    let mut offset = table.body_start;
    for line in body.split_inclusive('\n') {
        let trimmed = line.trim();
        let rule = match trimmed {
            "\\hline" => Some(Rule::Hline),
            "\\toprule" => Some(Rule::Top),
            "\\midrule" => Some(Rule::Mid),
            "\\bottomrule" => Some(Rule::Bottom),
            _ => None,
        };
        if let Some(rule) = rule {
            found.push((offset + (line.len() - line.trim_start().len()), rule));
        }
        offset += line.len();
    }
    found
}

/// The bytes of a `{…}` group whose body is a simple alignment spec (`ll`, `Xc`, `l l`).
/// Anything with rules, `@`, `>`, `p{…}`, `*{…}` or other structure is left to the source.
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

struct SpecColumn {
    start: usize,
    end: usize,
    /// The alignment letter, or `None` for `p{…}`/`m{…}`/`b{…}`.
    letter: Option<char>,
}

/// Columns of a spec, ignoring `|` rules and tolerating fixed-width columns. `@`, `>`, `<` and
/// `*` decorations are left to the source.
fn spec_columns(spec: &str) -> Option<Vec<SpecColumn>> {
    let bytes = spec.as_bytes();
    let mut columns = Vec::new();
    let mut index = 0;
    while index < spec.len() {
        let ch = bytes[index] as char;
        if ch.is_whitespace() || ch == '|' {
            index += 1;
            continue;
        }
        if !ch.is_ascii_alphabetic() {
            return None;
        }
        if matches!(ch, 'p' | 'm' | 'b') && bytes.get(index + 1) == Some(&b'{') {
            let close = matching_brace(spec, index + 1)?;
            columns.push(SpecColumn { start: index, end: close + 1, letter: None });
            index = close + 1;
        } else {
            columns.push(SpecColumn { start: index, end: index + 1, letter: Some(ch) });
            index += 1;
        }
    }
    Some(columns)
}

/// Applies disjoint `(start, end, replacement)` edits, refusing overlaps and invalid ranges.
fn apply_edits(text: &str, mut edits: Vec<(usize, usize, String)>) -> Option<String> {
    edits.sort_by_key(|(start, end, _)| (*start, *end));
    let mut out = String::with_capacity(text.len());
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

/// The line holding `row`: from the start of its first cell's line through its terminator
/// (`\\` with optional spacing and the newline), or through the last cell when it has none.
fn row_bounds(text: &str, table: &Table, row: usize) -> Option<(usize, usize)> {
    let first = table.cells.iter().filter(|cell| cell.row == row).min_by_key(|cell| cell.column)?;
    let last = table.cells.iter().filter(|cell| cell.row == row).max_by_key(|cell| cell.column)?;
    let start = text[..first.start].rfind('\n').map_or(table.body_start, |newline| newline + 1);
    let bytes = text.as_bytes();
    let mut index = last.end;
    while matches!(bytes.get(index), Some(b' ' | b'\t')) {
        index += 1;
    }
    if text[index..].starts_with("\\\\") {
        index += 2;
        while matches!(bytes.get(index), Some(b' ' | b'\t')) {
            index += 1;
        }
        if bytes.get(index) == Some(&b'[')
            && let Some(close) = text[index..].find(']')
        {
            index += close + 1;
        }
        while matches!(bytes.get(index), Some(b' ' | b'\t')) {
            index += 1;
        }
        if bytes.get(index) == Some(&b'\n') {
            index += 1;
        }
    } else if bytes.get(index) == Some(&b'\n') {
        index += 1;
    }
    Some((start, index.max(last.end)))
}

const ENVIRONMENTS: [&str; 4] = ["tabular", "tabular*", "tabularx", "array"];

pub fn scan(text: &str) -> Vec<Table> {
    let mut tables = Vec::new();
    let mut cursor = 0;
    while let Some(begin) = text[cursor..].find("\\begin{") {
        let begin = cursor + begin;
        let Some(name) = environment(&text[begin + 7..]) else { break };
        if !ENVIRONMENTS.contains(&name.as_str()) {
            cursor = begin + 7;
            continue;
        }
        let body_start = match text[begin..].find('\n') {
            Some(newline) => begin + newline + 1,
            None => break,
        };
        let end_tag = format!("\\end{{{name}}}");
        let Some(body_end) = text[body_start..].find(&end_tag).map(|index| body_start + index) else { break };
        if text[body_start..body_end].contains("\\begin{") {
            // Nested environments are not rewritten by the cell editor.
            cursor = body_end + end_tag.len();
            continue;
        }
        let cells = cells(text, body_start, body_end);
        if !cells.is_empty() {
            tables.push(Table { start: begin, end: body_end + end_tag.len(), body_start, body_end, cells });
        }
        cursor = body_end + end_tag.len();
    }
    tables
}

fn environment(rest: &str) -> Option<String> {
    let end = rest.find('}')?;
    Some(rest[..end].to_owned())
}

/// Rows split at an unescaped `\\`, cells at an unescaped `&`, both outside braces.
fn cells(text: &str, start: usize, end: usize) -> Vec<Cell> {
    let mut cells = Vec::new();
    let (mut row, mut column) = (0usize, 0usize);
    let mut cell_start = start;
    let mut depth = 0i32;
    let mut escaped = false;
    let mut math = false;
    let bytes = text.as_bytes();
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
    let mut index = start;
    while index < end {
        let byte = bytes[index];
        if escaped {
            escaped = false;
            index += 1;
            continue;
        }
        match byte {
            b'\\' => {
                // A row break is two backslashes; a lone backslash escapes the next byte.
                if bytes.get(index + 1) == Some(&b'\\') && depth == 0 {
                    push(&mut cells, row, column, cell_start, index);
                    row += 1;
                    column = 0;
                    index += 2;
                    // Skip an optional `[2pt]` row spacing.
                    if bytes.get(index) == Some(&b'[')
                        && let Some(close) = text[index..].find(']')
                    {
                        index += close + 1;
                    }
                    cell_start = index;
                    continue;
                }
                escaped = true;
            }
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'$' => math = !math,
            b'&' if depth == 0 && !math => {
                push(&mut cells, row, column, cell_start, index);
                column += 1;
                cell_start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    // Text after the last row break and before `\end{tabular}` is not a cell; an empty segment
    // after an `&`, on the other hand, is a deliberately empty cell.
    if !(row > 0 && column == 0 && text[cell_start..end].trim().is_empty()) {
        push(&mut cells, row, column, cell_start, end);
    }
    // Rules-only pseudo-cells (`\hline`, `\toprule`) are not columns.
    cells.retain(|cell| !is_rule(&cell.text));
    cells
}

fn is_rule(text: &str) -> bool {
    rule_prefix(text.trim()).is_some()
}

/// Length of a leading rule command, including `\cline{...}`'s argument.
fn rule_prefix(text: &str) -> Option<usize> {
    for rule in ["\\hline", "\\toprule", "\\midrule", "\\bottomrule"] {
        if text.starts_with(rule) {
            return Some(rule.len());
        }
    }
    let rest = text.strip_prefix("\\cline")?;
    let open = rest.find('{')?;
    let close = rest.find('}')?;
    (open < close).then_some("\\cline".len() + close + 1)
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

        let decorated = "\\begin{tabular}{@{}l@{}}\nA \\\\\n\\end{tabular}\n";
        let table = &scan(decorated)[0];
        assert!(alignment(decorated, table).is_none());
        assert!(insert_column(decorated, table, 0).is_none());
    }

    #[test]
    fn nested_tables_are_not_rewritten() {
        let text = "\\begin{tabular}{l}\n\\begin{tabular}{l}x\\end{tabular}\n\\end{tabular}\n";
        assert!(scan(text).is_empty());
    }
}
