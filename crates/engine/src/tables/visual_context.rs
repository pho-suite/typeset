//! Bounded, deliberately conservative eligibility for the contextual Visual
//! table action. The shared lexer and table scanner, not rendered cell text,
//! decide whether a folded source extent names one directly editable table.
use super::{Table, replace_cells, scan, unique_cell_start, valid_cell_replacement};
use crate::{
    table_boundary::TableCellTarget,
    tex_lexer::{self, TokenKind},
};
use std::{collections::BTreeSet, ops::Range};

const MAX_SOURCE: usize = 256 * 1024;
const MAX_CONTROLS: usize = 2048;
const MAX_MARKERS: usize = 256;
const MAX_ARGUMENT_LINE: usize = 4096;
const MAX_DIMENSION: usize = 8;

fn horizontal(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\r'])
}

fn own_line_prefix(source: &str, at: usize) -> bool {
    let before = &source[..at];
    horizontal(before.rsplit_once('\n').map_or(before, |(_, tail)| tail)).is_empty()
}

fn own_line_suffix(source: &str, at: usize) -> bool {
    horizontal(source[at..].split('\n').next().unwrap_or_default()).is_empty()
}

// Check a bounded, known control's required arguments using the same lexer.
// Do not let a missing/optional argument consume a later environment token.
fn known_arguments(source: &str, end: usize, groups: usize, star: bool, optional: bool) -> bool {
    let mut line = source[end..].split('\n').next().unwrap_or_default();
    if line.len() > MAX_ARGUMENT_LINE {
        return false;
    }
    line = horizontal(line);
    if star && let Some(tail) = line.strip_prefix('*') {
        line = horizontal(tail);
    }
    if optional && let Some(tail) = line.strip_prefix('[') {
        let Some((argument, rest)) = tail.split_once(']') else { return false };
        if argument.contains(['[', '{', '}', '\\', '%']) {
            return false;
        }
        line = horizontal(rest);
    }
    for _ in 0..groups {
        let lexed = tex_lexer::lex(line);
        if lexed.tokens.first().is_none_or(|token| token.start != 0 || token.kind != TokenKind::OpenBrace) {
            return false;
        }
        let Some(end) = lexed.tokens.iter().find(|token| token.kind == TokenKind::CloseBrace && token.depth == 1).map(|token| token.end) else {
            return false;
        };
        line = horizontal(&line[end..]);
    }
    true
}

fn known_control(source: &str, token: &tex_lexer::Token) -> bool {
    let command = &source[token.start..token.end];
    match command {
        // Known complete single-argument controls, including simple display
        // formatting. Unknown commands, definitions, input, grouping,
        // conditionals, catcodes and terminators fail closed.
        "\\documentclass" | "\\usepackage" | "\\caption" | "\\cite" | "\\includegraphics" => known_arguments(source, token.end, 1, true, true),
        "\\section" | "\\subsection" | "\\subsubsection" | "\\paragraph" | "\\chapter" | "\\part" => {
            known_arguments(source, token.end, 1, true, true)
        }
        "\\title" | "\\author" | "\\date" | "\\label" | "\\ref" | "\\pageref" | "\\textbf" | "\\textit" | "\\emph" | "\\underline" | "\\texttt"
        | "\\textsf" | "\\textrm" | "\\text" | "\\url" | "\\cline" | "\\footnote" => known_arguments(source, token.end, 1, false, false),
        "\\multicolumn" | "\\multirow" => known_arguments(source, token.end, 3, false, false),
        "\\centering" | "\\raggedright" | "\\raggedleft" | "\\maketitle" | "\\tableofcontents" | "\\noindent" | "\\par" | "\\newline"
        | "\\newpage" | "\\clearpage" | "\\hfill" | "\\smallskip" | "\\medskip" | "\\bigskip" | "\\item" | "\\hline" | "\\toprule" | "\\midrule"
        | "\\bottomrule" | "\\&" | "\\%" | "\\#" | "\\_" | "\\{" | "\\}" | "\\$" | "\\ " => true,
        _ => false,
    }
}

fn direct_starts(source: &str, lexed: &tex_lexer::Lexed) -> Option<BTreeSet<usize>> {
    let name = |token: &tex_lexer::Token| source[token.start..token.end].split_once('{').and_then(|(_, tail)| tail.strip_suffix('}'));
    let document_count = lexed.tokens.iter().filter(|token| token.kind == TokenKind::EnvironmentBegin && name(token) == Some("document")).count();
    if document_count > 1 {
        return None;
    }
    let mut stack = Vec::new();
    let mut braces = 0usize;
    let mut brackets = 0usize;
    let mut direct = BTreeSet::new();
    for token in &lexed.tokens {
        if usize::try_from(token.depth).ok() != Some(braces) {
            return None;
        }
        match token.kind {
            TokenKind::OpenBrace => braces += 1,
            TokenKind::CloseBrace => braces = braces.checked_sub(1)?,
            TokenKind::Text => {
                // An unclosed math/text argument must never make a later
                // visually folded table appear to be direct source.
                for ch in source[token.start..token.end].chars() {
                    match ch {
                        '[' => brackets += 1,
                        ']' => brackets = brackets.checked_sub(1)?,
                        '$' | '#' => return None,
                        _ => (),
                    }
                }
            }
            TokenKind::Command if !known_control(source, token) => return None,
            TokenKind::EnvironmentBegin => {
                let env = name(token)?;
                if braces != 0 || brackets != 0 {
                    return None;
                }
                match env {
                    "document" if stack.is_empty() => (),
                    "document" => return None,
                    // Other known environments can be displayed read-only;
                    // only document/ordinary table float may be direct parents.
                    "table" | "table*" | "tabular" | "tabular*" | "tabularx" | "array" | "figure" | "figure*" | "center" | "itemize"
                    | "enumerate" | "description" | "quote" | "quotation" => (),
                    _ => return None,
                }
                let allowed_parent = match stack.as_slice() {
                    [] => document_count == 0,
                    ["document"] | ["document", "table"] => document_count == 1,
                    ["table"] => document_count == 0,
                    _ => false,
                };
                if env == "tabular" && allowed_parent {
                    direct.insert(token.start);
                }
                stack.push(env);
            }
            TokenKind::EnvironmentEnd => {
                let env = name(token)?;
                if braces != 0 || brackets != 0 || stack.pop() != Some(env) {
                    return None;
                }
            }
            // Literal spans are inert for direct-table identity. alltt is not
            // literal TeX; do not treat it as an inert environment here.
            TokenKind::Verbatim if source[token.start..token.end].starts_with("\\begin{alltt}") => return None,
            // An opaque math span is not a source context authority. Accept
            // ordinary literal math only, not hidden active commands.
            TokenKind::Math(_) if source[token.start..token.end].contains('\\') => return None,
            _ => (),
        }
    }
    (stack.is_empty() && braces == 0 && brackets == 0).then_some(direct)
}

fn simple_extent(source: &str, table: &Table) -> Option<Range<usize>> {
    // Require exact, unstarred, standalone literal header and closer. No
    // optional position, repeated/decorated specs, wrapper on the same line,
    // or comments whose removal could shift the visual/source boundary.
    let header = horizontal(source.get(table.start..table.body_start)?.strip_suffix('\n')?);
    let spec = header.strip_prefix("\\begin{tabular}{")?.strip_suffix('}')?;
    let columns = spec.bytes().filter(|byte| matches!(*byte, b'l' | b'c' | b'r')).count();
    if !spec.bytes().all(|byte| matches!(byte, b'l' | b'c' | b'r' | b'|'))
        || !(1..=MAX_DIMENSION).contains(&columns)
        || table.columns() != columns
        || !(1..=MAX_DIMENSION).contains(&table.rows())
        || table.complex()
        || table.cells.len() != table.rows() * columns
        || !own_line_prefix(source, table.start)
        || !own_line_prefix(source, table.body_end)
        || source.get(table.body_end..table.end)? != "\\end{tabular}"
        || !own_line_suffix(source, table.end)
    {
        return None;
    }
    let mut starts = BTreeSet::new();
    for (index, cell) in table.cells.iter().enumerate() {
        if (cell.row, cell.column) != (index / columns, index % columns)
            || cell.start < table.body_start
            || cell.end > table.body_end
            || !starts.insert(cell.start)
            || source.get(cell.start..cell.end)? != cell.text
            || !valid_cell_replacement(&cell.text)
            || cell.text.contains(['\r', '\n'])
        {
            return None;
        }
    }
    super::rules(source, table)?;
    Some(table.start..table.end)
}

pub(crate) fn extents(source: &str) -> Vec<Range<usize>> {
    if source.len() > MAX_SOURCE
        || source.contains("^^")
        || source.bytes().filter(|byte| *byte == b'\\').count() > MAX_CONTROLS
        || source.match_indices("\\begin").count() + source.match_indices("\\end").count() > MAX_MARKERS
        || source.chars().any(|ch| ch.is_control() && !matches!(ch, '\r' | '\n' | '\t'))
        || source.match_indices('\r').any(|(at, _)| !source[at..].starts_with("\r\n"))
    {
        return Vec::new();
    }
    let lexed = tex_lexer::lex(source);
    let Some(direct) = direct_starts(source, &lexed) else { return Vec::new() };
    scan(source).iter().filter(|table| direct.contains(&table.start)).filter_map(|table| simple_extent(source, table)).collect()
}

/// Pure prevalidation of the exact prospective existing SetCell splice. No
/// mutation or receipt is minted here. The ordinary checked table transaction
/// still validates the active source, disk identity, target and stamp.
pub(crate) fn after_cell(source: &str, extent: &Range<usize>, target: &TableCellTarget, replacement: &str) -> Option<Range<usize>> {
    if !extents(source).contains(extent) {
        return None;
    }
    let scanned = scan(source);
    let (table, cell) = unique_cell_start(&scanned, target.start)?;
    if (table.start..table.end) != *extent
        || !target.table.checked_sub(1).and_then(|index| scanned.get(index)).is_some_and(|candidate| std::ptr::eq(candidate, table))
        || (cell.row + 1, cell.column + 1, cell.end, cell.text.as_str()) != (target.row, target.column, target.end, target.original.as_str())
    {
        return None;
    }
    let after = replace_cells(source, table, &[(cell, replacement)])?;
    let end = extent.end.checked_add(after.len())?.checked_sub(source.len())?;
    let next = extent.start..end;
    extents(&after).contains(&next).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "\\begin{tabular}{lc}\nA & B \\\\\nC & D \\\\\n\\end{tabular}";

    #[test]
    fn visual_table_exact_spans_and_prospective_cell_edit() {
        let source = format!("\\documentclass{{article}}\n\\begin{{document}}\nTiếng Việt\n{TABLE}\n{TABLE}\n\\end{{document}}\n");
        let spans = extents(&source);
        assert_eq!(spans.len(), 2);
        assert_eq!(&source[spans[0].clone()], TABLE);
        assert_eq!(&source[spans[1].clone()], TABLE);
        let tables = scan(&source);
        let cell = &tables[1].cells[0];
        let target = TableCellTarget { table: 2, row: 1, column: 1, start: cell.start, end: cell.end, original: cell.text.clone() };
        let next = after_cell(&source, &spans[1], &target, "\\textbf{Tiếng Việt}").unwrap();
        assert_eq!(next.start, spans[1].start);
        assert!(next.end > spans[1].end);
        assert!(after_cell(&source, &spans[0], &target, "bad").is_none());
        assert!(after_cell(&source, &spans[1], &target, "\\unknown{bad}").is_none());
        assert!(after_cell(&source, &spans[1], &target, "X & Y").is_none());
    }

    #[test]
    fn visual_table_rectangular_bounds_and_direct_context_fail_closed() {
        for source in [
            TABLE.replace("{lc}", "{l}"),
            TABLE.replace("C & D", "C"),
            TABLE.replace("A & B", "\\multicolumn{2}{c}{A}"),
            TABLE.replace("tabular", "tabular*"),
            format!("\\section{{\n{TABLE}\n}}"),
            format!("\\section[\n{TABLE}\n]{{Title}}"),
            format!("\\unknown\n{TABLE}"),
            format!("\\begin{{equation}}\n{TABLE}\n\\end{{equation}}"),
            format!("\\begin{{verbatim}}\n{TABLE}\n\\end{{verbatim}}"),
            format!("\\begin{{alltt}}\n{TABLE}\n\\end{{alltt}}"),
            format!("\\begin{{tabular}}{{l}}\n{TABLE}\n\\end{{tabular}}"),
            format!("inline {TABLE}"),
            format!("{TABLE} trailing"),
            format!("\\section\n{TABLE}"),
            format!("\\documentclass{{article}}\n{TABLE}\n\\begin{{document}}\n\\end{{document}}"),
            format!("raw ^^ marker\n{TABLE}"),
            format!("\\begin{{document}}\n{TABLE}"),
            format!("\\begin{{unknown}}\n{TABLE}\n\\end{{unknown}}"),
        ] {
            assert!(extents(&source).is_empty(), "{source:?}");
        }
        assert_eq!(extents("\\begin{tabular}{l}\n \\\\\n\\end{tabular}").len(), 1);
        let row = [""; 8].join(" & ");
        let rows = format!("{row} \\\\\n").repeat(8);
        let source = format!("\\begin{{tabular}}{{llllllll}}\n{rows}\\end{{tabular}}\n");
        assert_eq!(extents(&source).len(), 1);
        let too_many = format!("\\begin{{tabular}}{{lllllllll}}\n{} \\\\\n\\end{{tabular}}\n", ["A"; 9].join(" & "));
        assert!(extents(&too_many).is_empty());
        let float =
            format!("\\begin{{document}}\n\\begin{{table}}[ht]\n\\centering\n{TABLE}\n\\caption{{Sample}}\n\\end{{table}}\n\\end{{document}}");
        assert_eq!(extents(&float).len(), 1);
    }
}
