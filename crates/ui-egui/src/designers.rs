//! Insert-only LaTeX table and equation designers (ED-02 v1).
//!
//! They build new source in a dialog and insert it at the cursor; existing structures are never
//! rewritten, so comments, macros and unrelated cells cannot be lost.

const MAX: usize = 8;

#[derive(Clone)]
pub(crate) struct TableDesigner {
    pub rows: usize,
    pub cols: usize,
    pub header: bool,
    pub booktabs: bool,
    pub caption: String,
    pub label: String,
    pub cells: Vec<Vec<String>>,
    /// Pasted CSV/TSV waiting to fill the grid.
    pub paste: String,
    pub paste_error: Option<String>,
}

impl Default for TableDesigner {
    fn default() -> Self {
        Self {
            rows: 2,
            cols: 2,
            header: true,
            booktabs: false,
            caption: String::new(),
            label: String::new(),
            cells: vec![vec![String::new(); 2]; 2],
            paste: String::new(),
            paste_error: None,
        }
    }
}

impl TableDesigner {
    /// Grow or shrink the grid, keeping what the user already typed.
    pub fn resize(&mut self, rows: usize, cols: usize) {
        self.rows = rows.clamp(1, MAX);
        self.cols = cols.clamp(1, MAX);
        self.cells.resize(self.rows, Vec::new());
        for row in &mut self.cells {
            row.resize(self.cols, String::new());
        }
    }

    #[cfg(test)]
    pub fn source(&self) -> String {
        self.source_for(false)
    }

    /// LaTeX, or Typst's `#table`/`#figure` with escaped content cells.
    pub fn source_for(&self, typst: bool) -> String {
        if !typst {
            return self.source_latex();
        }
        let cols = self.cols.clamp(1, MAX);
        let rows = self.rows.clamp(1, MAX);
        let cell =
            |row: usize, column: usize| escape_typst(self.cells.get(row).and_then(|row| row.get(column)).map(String::as_str).unwrap_or_default());
        let mut table = String::from("#table(\n");
        table.push_str(&format!("  columns: {cols},\n"));
        let first = usize::from(self.header);
        if self.header {
            table.push_str("  table.header(");
            for column in 0..cols {
                if column > 0 {
                    table.push_str(", ");
                }
                table.push_str(&format!("[{}]", cell(0, column)));
            }
            table.push_str("),\n");
        }
        for row in first..rows {
            for column in 0..cols {
                if column > 0 {
                    table.push_str(", ");
                }
                table.push_str(&format!("[{}]", cell(row, column)));
            }
            table.push_str(",\n");
        }
        table.push_str(")\n");
        let caption = self.caption.trim();
        let label = self.label.trim();
        if caption.is_empty() && label.is_empty() {
            return table;
        }
        let mut out = String::from("#figure(\n  table(\n");
        for line in table.lines().skip(1) {
            out.push_str("    ");
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("  ),\n");
        if !caption.is_empty() {
            out.push_str(&format!("  caption: [{}],\n", escape_typst(caption)));
        }
        out.push(')');
        if !label.is_empty() {
            out.push_str(&format!(" <{label}>"));
        }
        out.push('\n');
        out
    }

    fn source_latex(&self) -> String {
        let cols = self.cols.clamp(1, MAX);
        let rows = self.rows.clamp(1, MAX);
        let spec = "l".repeat(cols);
        let mut out = String::new();
        if self.booktabs {
            out.push_str("% Requires \\usepackage{booktabs}\n");
        }
        out.push_str("\\begin{table}[htbp]\n  \\centering\n");
        if !self.caption.trim().is_empty() {
            out.push_str(&format!("  \\caption{{{}}}\n", escape(self.caption.trim())));
        }
        if !self.label.trim().is_empty() {
            // Labels are LaTeX keys, not prose: `:` and `_` are meaningful, so do not escape.
            out.push_str(&format!("  \\label{{{}}}\n", self.label.trim()));
        }
        out.push_str(&format!("  \\begin{{tabular}}{{{spec}}}\n"));
        let (top, middle, bottom) = if self.booktabs { ("\\toprule", "\\midrule", "\\bottomrule") } else { ("\\hline", "\\hline", "\\hline") };
        out.push_str(&format!("    {top}\n"));
        for index in 0..rows {
            if index == 1 && self.header {
                out.push_str(&format!("    {middle}\n"));
            }
            let row = self.cells.get(index);
            let cells: Vec<String> = (0..cols).map(|col| escape(row.and_then(|row| row.get(col)).map(String::as_str).unwrap_or_default())).collect();
            out.push_str(&format!("    {} \\\\\n", cells.join(" & ")));
        }
        out.push_str(&format!("    {bottom}\n  \\end{{tabular}}\n\\end{{table}}\n"));
        out
    }
}

/// Rows and columns from pasted CSV or TSV: the tab wins when the first line has one, quoted
/// fields may contain separators and newlines, and the grid stays within the designer's limit.
pub(crate) fn parse_table(text: &str) -> Result<Vec<Vec<String>>, String> {
    let text = text.trim_end_matches(['\r', '\n']);
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let delimiter = if text.lines().next().is_some_and(|line| line.contains('\t')) { '\t' } else { ',' };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                _ => field.push(ch),
            }
            continue;
        }
        match ch {
            '"' if field.trim().is_empty() => {
                field.clear();
                quoted = true;
            }
            ch if ch == delimiter => {
                row.push(field.trim().to_owned());
                field.clear();
            }
            '\n' => {
                row.push(field.trim().to_owned());
                field.clear();
                rows.push(std::mem::take(&mut row));
            }
            '\r' => {}
            _ => field.push(ch),
        }
    }
    if quoted {
        return Err("The pasted table has an unclosed quote.".into());
    }
    row.push(field.trim().to_owned());
    rows.push(row);
    rows.retain(|row| !(row.len() == 1 && row[0].is_empty()));
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if rows.len() > MAX || columns > MAX {
        return Err(format!("The pasted table needs at most {MAX} rows and {MAX} columns."));
    }
    for row in &mut rows {
        row.resize(columns, String::new());
    }
    Ok(rows)
}

#[derive(Clone, Default)]
pub(crate) struct EquationDesigner {
    pub formula: String,
    pub label: String,
    pub numbered: bool,
}

impl EquationDesigner {
    #[cfg(test)]
    pub fn source(&self) -> String {
        self.source_for(false)
    }

    /// Source for the live preview: numbered equations keep their visible number, Typst labels
    /// enable numbering in the standalone preview so the rendered formula shows `(1)`.
    pub fn preview_body(&self, typst: bool) -> Option<String> {
        let formula = self.formula.trim();
        if formula.is_empty() {
            return None;
        }
        let label = self.label.trim();
        if typst {
            let mut out = String::new();
            if !label.is_empty() {
                out.push_str("#set math.equation(numbering: \"(1)\")\n");
            }
            out.push_str(&format!("$ {formula} $"));
            if !label.is_empty() {
                out.push_str(&format!(" <{label}>"));
            }
            return Some(out);
        }
        if !self.numbered {
            return Some(format!("\\[\n{formula}\n\\]"));
        }
        let mut out = format!("\\begin{{equation}}\n{formula}\n");
        if !label.is_empty() {
            out.push_str(&format!("\\label{{{label}}}\n"));
        }
        out.push_str("\\end{equation}\n");
        Some(out)
    }

    /// LaTeX, or Typst's `$ … $` with an optional `<label>`.
    pub fn source_for(&self, typst: bool) -> String {
        let formula = self.formula.trim();
        if typst {
            let mut out = format!("$ {formula} $");
            if !self.label.trim().is_empty() {
                out.push_str(&format!(" <{}>", self.label.trim()));
            }
            out.push('\n');
            return out;
        }
        if !self.numbered {
            return format!("\\[\n  {formula}\n\\]\n");
        }
        let mut out = format!("\\begin{{equation}}\n  {formula}\n");
        if !self.label.trim().is_empty() {
            // Labels are LaTeX keys, not prose: `:` and `_` are meaningful, so do not escape.
            out.push_str(&format!("  \\label{{{}}}\n", self.label.trim()));
        }
        out.push_str("\\end{equation}\n");
        out
    }
}

#[derive(Clone, Default)]
pub(crate) struct FigureDesigner {
    pub path: String,
    pub caption: String,
    pub label: String,
    /// 0 full width, 1 half width, 2 natural size.
    pub width: u8,
}

impl FigureDesigner {
    /// The image path when it is a plain project-relative one; absolute paths and `..` are refused.
    pub fn relative_path(&self) -> Option<&str> {
        let path = self.path.trim();
        (!path.is_empty() && std::path::Path::new(path).components().all(|part| matches!(part, std::path::Component::Normal(_)))).then_some(path)
    }

    pub fn source(&self) -> String {
        let option = match self.width {
            0 => "[width=\\linewidth]",
            1 => "[width=0.5\\linewidth]",
            _ => "",
        };
        // \detokenize keeps names with underscores or spaces readable to graphicx.
        let mut out = format!("\\begin{{figure}}[htbp]\n  \\centering\n  \\includegraphics{option}{{\\detokenize{{{}}}}}\n", self.path.trim());
        if !self.caption.trim().is_empty() {
            out.push_str(&format!("  \\caption{{{}}}\n", escape(self.caption.trim())));
        }
        if !self.label.trim().is_empty() {
            out.push_str(&format!("  \\label{{{}}}\n", self.label.trim()));
        }
        out.push_str("\\end{figure}\n");
        out
    }
}

/// Escape Typst content used inside `[…]`, where `[`, `]`, `#`, `$`, `@` and `\` are markup.
fn escape_typst(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' | '[' | ']' | '#' | '$' | '@' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Escape text typed into a designer cell so it cannot change the structure it is inserted in.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(ch);
            }
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_csv_and_tsv_fill_rows_and_columns() {
        assert_eq!(parse_table("a,b\n1,2\n").unwrap(), vec![vec!["a", "b"], vec!["1", "2"]]);
        assert_eq!(parse_table("a\tb\n1\t2").unwrap(), vec![vec!["a", "b"], vec!["1", "2"]]);
        assert_eq!(parse_table("\"a,b\",c\n\"x\ny\",z").unwrap(), vec![vec!["a,b", "c"], vec!["x\ny", "z"]]);
        assert_eq!(parse_table("a,\"b\"\"c\"").unwrap(), vec![vec!["a", "b\"c"]]);
        assert_eq!(parse_table("a,,c").unwrap(), vec![vec!["a", "", "c"]]);
        assert!(parse_table("").unwrap().is_empty());
        assert!(parse_table("\"open").is_err());
        let too_many = (0..9).map(|row| format!("r{row}")).collect::<Vec<_>>().join("\n");
        assert!(parse_table(&too_many).is_err());
    }

    #[test]
    fn typst_table_source_uses_a_header_and_figure() {
        let mut designer = TableDesigner::default();
        designer.cells[0][0] = "A [x]".into();
        designer.cells[0][1] = "B#".into();
        designer.caption = "Cap".into();
        designer.label = "tab:one".into();
        let source = designer.source_for(true);
        assert!(source.starts_with("#figure(\n  table(\n"), "{source}");
        assert!(source.contains("columns: 2,"), "{source}");
        assert!(source.contains("table.header([A \\[x\\]], [B\\#]),"), "{source}");
        assert!(source.contains("caption: [Cap],"), "{source}");
        assert!(source.ends_with(") <tab:one>\n"), "{source}");
        assert!(!source.contains("tabular"));
    }

    #[test]
    fn table_source_escapes_cells_and_keeps_the_chosen_shape() {
        let mut designer = TableDesigner { caption: "A & B_1".into(), label: "tab:x".into(), ..Default::default() };
        designer.resize(2, 3);
        designer.cells[0][0] = "Name".into();
        designer.cells[0][1] = "A & B".into();
        designer.cells[1][2] = "50%".into();
        let source = designer.source();
        assert!(source.contains("\\begin{tabular}{lll}"), "{source}");
        assert!(source.contains("\\caption{A \\& B\\_1}"));
        assert!(source.contains("\\label{tab:x}"));
        assert!(source.contains("Name & A \\& B"));
        assert!(source.contains("50\\%"));
        let clipped = TableDesigner { rows: 20, cols: 20, ..Default::default() };
        assert!(clipped.source().contains("\\begin{tabular}{llllllll}"));
    }

    #[test]
    fn figure_source_uses_relative_detokenized_paths() {
        let mut designer = FigureDesigner { path: "figs/plot_1.png".into(), caption: "A & B".into(), label: "fig:x".into(), width: 0 };
        let source = designer.source();
        assert!(source.contains("\\includegraphics[width=\\linewidth]{\\detokenize{figs/plot_1.png}}"), "{source}");
        assert!(source.contains("\\caption{A \\& B}") && source.contains("\\label{fig:x}"));
        designer.width = 2;
        assert!(!designer.source().contains("width="), "natural size omits the option");
        designer.width = 1;
        assert!(designer.source().contains("width=0.5\\linewidth"));
        for outside in ["../outside.png", "/abs.png", "figs/../up.png"] {
            designer.path = outside.into();
            assert!(designer.relative_path().is_none(), "{outside}");
        }
        designer.path = "figs/two words.png".into();
        assert_eq!(designer.relative_path(), Some("figs/two words.png"));
    }

    #[test]
    fn booktabs_and_equation_sources_are_well_formed() {
        let mut table = TableDesigner { header: true, booktabs: true, ..Default::default() };
        table.resize(2, 2);
        let source = table.source();
        assert!(source.starts_with("% Requires \\usepackage{booktabs}"));
        assert!(source.contains("\\toprule") && source.contains("\\midrule") && source.contains("\\bottomrule"));

        let unnumbered = EquationDesigner { formula: "E = mc^2".into(), ..Default::default() };
        assert_eq!(unnumbered.source(), "\\[\n  E = mc^2\n\\]\n");
        assert_eq!(unnumbered.source_for(true), "$ E = mc^2 $\n");
        let labelled = EquationDesigner { formula: "x + y".into(), label: "eq:sum".into(), ..Default::default() };
        assert_eq!(labelled.source_for(true), "$ x + y $ <eq:sum>\n");
        let numbered = EquationDesigner { formula: "  x + y  ".into(), label: "eq:sum_{1}".into(), numbered: true };
        assert_eq!(numbered.source(), "\\begin{equation}\n  x + y\n  \\label{eq:sum_{1}}\n\\end{equation}\n");
        let preview = numbered.preview_body(false).unwrap();
        assert!(preview.contains("\\begin{equation}") && preview.contains("\\label{eq:sum_{1}}"), "{preview}");
        let typst_preview = labelled.preview_body(true).unwrap();
        assert!(typst_preview.contains("#set math.equation(numbering: \"(1)\")"), "{typst_preview}");
        assert!(typst_preview.contains("$ x + y $ <eq:sum>"), "{typst_preview}");
        assert_eq!(EquationDesigner::default().preview_body(false), None);
    }
}
