//! FP4b2 exact path grammar and checked prospective byte patch for
//! one *candidate physical line*. It is NOT a document-context scanner.
//! The shared FP4b1 lexical owner must first prove that this exact line
//! is a direct graphic in the document body or a supported simple figure.
//! The checked asset reader separately authorizes the live context and handle.
//! No filesystem access, path resolution, renderer or runtime command here.

use std::ops::Range;

const MAX_SOURCE_BYTES: usize = 256 * 1024;
const MAX_LINE_BYTES: usize = 4096;
const MAX_PATH_BYTES: usize = 1024;
const MAX_COMPONENT_BYTES: usize = 255;
const MAX_PARENT_COMPONENTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spelling {
    Literal,
    Detokenize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Error {
    TooLarge,
    InvalidOffset,
    UnsupportedLine,
    UnsafePath,
    StaleSource,
}

fn horizontal(ch: char) -> bool {
    matches!(ch, ' ' | '\t')
}

fn skip_horizontal(text: &str) -> &str {
    text.trim_start_matches(horizontal)
}

fn reserved_component(part: &str) -> bool {
    // Windows device aliases are reserved even with an extension. Refuse
    // a space before the first dot as an alias for the same reserved stem.
    let stem = part.split('.').next().unwrap_or(part).trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || upper.len() == 4 && (upper.starts_with("COM") || upper.starts_with("LPT")) && upper.as_bytes()[3].is_ascii_digit()
}

/// Only portable, literal, explicit-extension path bytes. Never canonicalize,
/// trim, decode, expand an extension, normalize case or interpret TeX.
fn portable_path(path: &str, spelling: Spelling) -> bool {
    if path.is_empty() || path.len() > MAX_PATH_BYTES || path.split('/').count().saturating_sub(1) > MAX_PARENT_COMPONENTS {
        return false;
    }
    if !path.split('/').all(|part| {
        !part.is_empty()
            && part.len() <= MAX_COMPONENT_BYTES
            && !part.starts_with(['.', ' '])
            && !part.ends_with(['.', ' '])
            && !part.contains("..")
            // TeX can collapse consecutive spaces while tokenizing a
            // detokenize argument; a reviewed double-space filename must
            // never become a different single-space filename.
            && !part.contains("  ")
            && !reserved_component(part)
            && part.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-') || spelling == Spelling::Detokenize && matches!(byte, b' ' | b'_')
            })
    }) {
        return false;
    }
    path.rsplit('/').next().and_then(|name| name.rsplit_once('.')).is_some_and(|(stem, ext)| {
        // Standard graphics-def rules recognize exact lowercase or
        // uppercase extensions. A mixed spelling may otherwise cause
        // TeX's graphics search to append a different extension.
        !stem.is_empty() && matches!(ext, "png" | "jpg" | "jpeg" | "pdf" | "PNG" | "JPG" | "JPEG" | "PDF")
    })
}

// Share precisely the same checked width grammar with the caption owner.
fn simple_width(options: &str) -> bool {
    super::figure_caption::width(options)
}

#[derive(Debug, PartialEq, Eq)]
struct LinePath {
    command_start: usize,
    path: Range<usize>,
    spelling: Spelling,
}

/// Accept one standalone, unstarred includegraphics command on a physical
/// line, not arbitrary text containing a matching command. The suffix may
/// only be horizontal whitespace or a comment. Outer lexical ownership is
/// deliberately NOT established by this helper.
fn parse_line(line: &str) -> Result<LinePath, Error> {
    if line.len() > MAX_LINE_BYTES {
        return Err(Error::TooLarge);
    }
    let body = line.strip_suffix("\r\n").or_else(|| line.strip_suffix('\n')).unwrap_or(line);
    if body.contains("^^") || body.chars().any(|ch| ch.is_control() && ch != '\t' || matches!(ch, '\u{2028}' | '\u{2029}')) {
        return Err(Error::UnsupportedLine);
    }
    let direct = skip_horizontal(body);
    let command_start = body.len() - direct.len();
    let mut rest = skip_horizontal(direct.strip_prefix("\\includegraphics").ok_or(Error::UnsupportedLine)?);
    if let Some(options) = rest.strip_prefix('[') {
        let (value, tail) = options.split_once(']').ok_or(Error::UnsupportedLine)?;
        if !simple_width(value) {
            return Err(Error::UnsupportedLine);
        }
        rest = skip_horizontal(tail);
    }
    let inner = rest.strip_prefix('{').ok_or(Error::UnsupportedLine)?;
    let (payload, spelling) =
        if let Some(raw) = inner.strip_prefix("\\detokenize{") { (raw, Spelling::Detokenize) } else { (inner, Spelling::Literal) };
    let (path, tail) = payload.split_once('}').ok_or(Error::UnsupportedLine)?;
    let tail = if spelling == Spelling::Detokenize {
        // The complete wrapper is exact: no second command, suffix text,
        // spaces outside the inner group or nested token interpretation.
        tail.strip_prefix('}').ok_or(Error::UnsupportedLine)?
    } else {
        tail
    };
    let tail = skip_horizontal(tail);
    if !tail.is_empty() && !tail.starts_with('%') {
        return Err(Error::UnsupportedLine);
    }
    if !portable_path(path, spelling) {
        return Err(Error::UnsafePath);
    }
    let start = body.len() - payload.len();
    Ok(LinePath { command_start, path: start..start + path.len(), spelling })
}

/// Runtime candidates are derived only from the shared direct document
/// context, then matched to the original physical line including CR.
pub(crate) fn runtime_scopes(source: &str) -> Vec<crate::asset_boundary::VisualAssetScope> {
    super::figure_caption::runtime_asset_lines(source)
        .into_iter()
        .filter_map(|line| {
            let end = line.end + usize::from(source.as_bytes().get(line.end) == Some(&b'\n'));
            let parsed = parse_line(source.get(line.start..end)?).ok()?;
            let path_range = line.start + parsed.path.start..line.start + parsed.path.end;
            Some(crate::asset_boundary::VisualAssetScope {
                command_start: line.start + parsed.command_start,
                graphic_line: line,
                path: source.get(path_range.clone())?.to_owned(),
                path_range,
                detokenized: parsed.spelling == Spelling::Detokenize,
            })
        })
        .collect()
}

/// Inert candidate, chosen by the exact reviewed command byte offset.
/// Whole-source equality can reject a stale patch but cannot establish
/// document identity, lexical context, asset existence or authority.
struct CandidatePath {
    source: String,
    command_start: usize,
    path: Range<usize>,
    spelling: Spelling,
}

struct PathPatch {
    before: String,
    after: Option<String>,
}

impl CandidatePath {
    fn at(source: &str, command_start: usize) -> Result<Self, Error> {
        if source.len() > MAX_SOURCE_BYTES {
            return Err(Error::TooLarge);
        }
        // Even our local line selection cannot safely reason about source
        // where TeX's raw ^^ preprocessing can change physical boundaries.
        if source.contains("^^")
            || source.as_bytes().iter().enumerate().any(|(at, byte)| *byte == b'\r' && source.as_bytes().get(at + 1) != Some(&b'\n'))
        {
            return Err(Error::UnsupportedLine);
        }
        let preceding = source.get(..command_start).ok_or(Error::InvalidOffset)?;
        let line_start = preceding.rfind('\n').map_or(0, |index| index + 1);
        let line_end = source[command_start..].find('\n').map_or(source.len(), |index| command_start + index + 1);
        let parsed = parse_line(&source[line_start..line_end])?;
        if line_start + parsed.command_start != command_start {
            return Err(Error::InvalidOffset);
        }
        Ok(Self {
            source: source.to_owned(),
            command_start,
            path: (line_start + parsed.path.start)..(line_start + parsed.path.end),
            spelling: parsed.spelling,
        })
    }

    fn path(&self) -> &str {
        &self.source[self.path.clone()]
    }

    fn preview_patch(&self, original: &str, replacement: &str) -> Result<PathPatch, Error> {
        if original != self.path() {
            return Err(Error::StaleSource);
        }
        // Preserve literal/detokenize spelling. Never insert a wrapper or
        // silently repair an unsafe selected filename.
        if !portable_path(replacement, self.spelling) {
            return Err(Error::UnsafePath);
        }
        if replacement == original {
            return Ok(PathPatch { before: self.source.clone(), after: None });
        }
        if self.source.len() - self.path.len() + replacement.len() > MAX_SOURCE_BYTES {
            return Err(Error::TooLarge);
        }
        let mut after = self.source.clone();
        after.replace_range(self.path.clone(), replacement);
        let reparsed = Self::at(&after, self.command_start)?;
        if reparsed.spelling != self.spelling
            || reparsed.path != (self.path.start..self.path.start + replacement.len())
            || reparsed.path() != replacement
        {
            return Err(Error::UnsupportedLine);
        }
        Ok(PathPatch { before: self.source.clone(), after: Some(after) })
    }
}

impl PathPatch {
    /// Pure equality check returning candidate bytes only. No source edit,
    /// Undo, Save, recovery checkpoint or file action is performed.
    fn finish_exact(self, current: &str) -> Result<Option<String>, Error> {
        if current != self.before {
            return Err(Error::StaleSource);
        }
        Ok(self.after)
    }
}

/// Test and runtime candidate spelling share the same original wrapper.
pub(crate) fn candidate_compatible(scope: &crate::asset_boundary::VisualAssetScope, path: &str) -> bool {
    portable_path(path, if scope.detokenized { Spelling::Detokenize } else { Spelling::Literal })
}

/// Recheck complete original and prospective direct lexical ownership and
/// exact physical path span. No file selection or source mutation here.
pub(crate) fn runtime_plan(
    source: &str,
    expected: &crate::asset_boundary::VisualAssetScope,
    replacement: &str,
) -> Result<Option<(String, crate::asset_boundary::VisualAssetScope)>, Error> {
    if !runtime_scopes(source).contains(expected) {
        return Err(Error::StaleSource);
    }
    let candidate = CandidatePath::at(source, expected.command_start)?;
    if candidate.path != expected.path_range
        || (candidate.spelling == Spelling::Detokenize) != expected.detokenized
        || candidate.path() != expected.path
    {
        return Err(Error::StaleSource);
    }
    let Some(after) = candidate.preview_patch(&expected.path, replacement)?.finish_exact(source)? else { return Ok(None) };
    let next = runtime_scopes(&after).into_iter().find(|scope| scope.command_start == expected.command_start).ok_or(Error::UnsupportedLine)?;
    if next.graphic_line != (expected.graphic_line.start..expected.graphic_line.end - expected.path_range.len() + replacement.len())
        || next.path_range != (expected.path_range.start..expected.path_range.start + replacement.len())
        || next.detokenized != expected.detokenized
        || next.path != replacement
    {
        return Err(Error::UnsupportedLine);
    }
    Ok(Some((after, next)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_edit_runtime_plan_preserves_scope_and_refuses_ambiguous_context() {
        let line = "  \\includegraphics[width=3cm]{\\detokenize{figs/old.png}} % giữ nguyên\r\n";
        let source = format!("Tiếng Việt\r\n{line}{line}");
        let scopes = runtime_scopes(&source);
        assert_eq!(scopes.len(), 2);
        let old = &scopes[1];
        let replacement = "figs/new name.PNG";
        let (after, scope) = runtime_plan(&source, old, replacement).unwrap().unwrap();
        assert_eq!(after, format!("{}{}{}", &source[..old.path_range.start], replacement, &source[old.path_range.end..]));
        assert_eq!(scope.graphic_line.end, old.graphic_line.end - old.path_range.len() + replacement.len());
        assert_eq!(scope.path_range.start, old.path_range.start);
        assert_eq!(runtime_scopes(&after)[0], scopes[0]);
        assert!(runtime_plan(&source, old, &old.path).unwrap().is_none());
        assert!(runtime_plan(&source, &scope, replacement).is_err());
        assert!(runtime_plan(&source, old, "../outside.png").is_err());
        let wrapped = format!("\\begin{{center}}\r\n{line}\\end{{center}}\r\n");
        assert!(runtime_scopes(&wrapped).is_empty());
    }

    #[test]
    fn accepted_explicit_extensions_and_exact_path_spelling() {
        for path in [
            "figure.png",
            "figure.PNG",
            "figs/plot-1.jpg",
            "figs/plot-1.JPG",
            "A/B/photo.jpeg",
            "A/B/photo.JPEG",
            "data.v1/plot.pdf",
            "data.v1/PLOT.PDF",
        ] {
            assert!(portable_path(path, Spelling::Literal), "{path}");
            assert!(portable_path(path, Spelling::Detokenize), "{path}");
        }
        for path in ["figures/plot_1.png", "figures with spaces/plot 2.pdf", "under_score/a b.jpeg"] {
            assert!(portable_path(path, Spelling::Detokenize), "{path}");
            assert!(!portable_path(path, Spelling::Literal), "{path}");
        }
    }

    #[test]
    fn rejects_traversal_aliases_specials_and_nonportable_names() {
        for path in [
            "",
            "/",
            "/image.png",
            "../image.png",
            "fig/../image.png",
            "./image.png",
            "a//image.png",
            "a/image.png/",
            "C:/image.png",
            "C:image.png",
            "a/image.png:other",
            "\\\\host\\share\\image.png",
            "a\\image.png",
            ".hidden/image.png",
            "image..png",
            "a./image.png",
            "a /image.png",
            " a/image.png",
            "image.png ",
            "CON.png",
            "prn/a.jpg",
            "aux.pdf",
            "Nul.jpeg",
            "CoM1.png",
            "LPT9/plot.png",
            "COM0/a.png",
            "CON .png",
            "file",
            "file.svg",
            "file.eps",
            "file.pNg",
            "file.PnG",
            "file.jPg",
            "file.Jpeg",
            "file.pDf",
            "file.png.exe",
            "file.PNG#x",
            "a%b.png",
            "a&b.png",
            "a$b.png",
            "a^b.png",
            "a^^5cb.png",
            "a~b.png",
            "a{b.png",
            "a}b.png",
            "a.png}\\input{evil}",
            "a\tb.png",
            "a\nb.png",
            "a\rb.png",
            "a\0b.png",
            "ảnh.png",
            "a\u{a0}b.png",
            "a%2fb.png",
            "a?b.png",
            "figures/a  b.png",
        ] {
            assert!(!portable_path(path, Spelling::Literal), "accepted {path:?}");
            assert!(!portable_path(path, Spelling::Detokenize), "accepted {path:?}");
        }
        let component = "x".repeat(MAX_COMPONENT_BYTES + 1);
        assert!(!portable_path(&format!("{component}/a.png"), Spelling::Detokenize));
        let path = format!("{}/a.png", "x".repeat(250).repeat(4));
        assert!(!portable_path(&path, Spelling::Detokenize));
        let path = format!("{}/a.png", vec!["x".repeat(250); 5].join("/"));
        assert!(!portable_path(&path, Spelling::Detokenize));
        let exact_component = format!("{}.png", "x".repeat(MAX_COMPONENT_BYTES - 4));
        assert!(portable_path(&exact_component, Spelling::Literal));
        let prefix = vec!["x".repeat(250); 4].join("/");
        let exact_path = format!("{prefix}/{}.png", "x".repeat(16));
        assert_eq!(exact_path.len(), MAX_PATH_BYTES);
        assert!(portable_path(&exact_path, Spelling::Literal));
        let too_long_path = format!("{prefix}/{}.png", "x".repeat(17));
        assert!(!portable_path(&too_long_path, Spelling::Literal));
        let exact_depth = format!("{}/a.png", ["dir"; MAX_PARENT_COMPONENTS].join("/"));
        let too_deep = format!("{}/a.png", ["dir"; MAX_PARENT_COMPONENTS + 1].join("/"));
        assert!(portable_path(&exact_depth, Spelling::Literal));
        assert!(!portable_path(&too_deep, Spelling::Literal));
    }

    #[test]
    fn exact_literal_patch_preserves_entire_utf8_crlf_and_neighbor() {
        let source = "Tiếng Việt: 🦀\r\n  \\includegraphics[width=3.25cm] {figs/plot.png} % cũ\r\n\r\n  \\includegraphics[width=3.25cm] {figs/plot.png} % mới\r\nSau: đề\r\n";
        let start = source.rfind("\\includegraphics").unwrap();
        let candidate = CandidatePath::at(source, start).unwrap();
        assert_eq!(candidate.path(), "figs/plot.png");
        let after = candidate.preview_patch("figs/plot.png", "figs/new.JPG").unwrap().finish_exact(source).unwrap().unwrap();
        let expected = format!("{}{}{}", &source[..candidate.path.start], "figs/new.JPG", &source[candidate.path.end..]);
        assert_eq!(after, expected);
        assert_eq!(after.matches("figs/plot.png").count(), 1);
        assert_eq!(after.matches("\r\n").count(), source.matches("\r\n").count());
    }

    #[test]
    fn exact_detokenize_patch_preserves_width_wrappers_caption_label_and_comments() {
        let source = "\\begin{document}\r\n\\begin{figure}[htbp]\r\n  \\centering\r\n  \\includegraphics [width=0.5\\linewidth]{\\detokenize{figs/plot 1_a.pdf}} % hình\r\n  \\caption{Tiếng Việt}\r\n  \\label{fig:old}\r\n\\end{figure}\r\n\\end{document}\r\n";
        // This selects a line inside a synthetic known figure. It does not
        // certify its context; that is the later shared lexical guard.
        let candidate = CandidatePath::at(source, source.find("\\includegraphics").unwrap()).unwrap();
        assert_eq!(candidate.spelling, Spelling::Detokenize);
        let old = "figs/plot 1_a.pdf";
        let new = "figs/new 2_b.jpeg";
        let after = candidate.preview_patch(old, new).unwrap().finish_exact(source).unwrap().unwrap();
        assert_eq!(after, source.replacen(old, new, 1));
        assert!(after.contains("\\detokenize{figs/new 2_b.jpeg}"));
        assert!(after.contains("\\caption{Tiếng Việt}\r\n  \\label{fig:old}"));
    }

    #[test]
    fn physical_line_rejects_inline_hidden_multiline_macro_and_malformed_groups() {
        for line in [
            "% \\includegraphics{a.png}",
            "Text \\includegraphics{a.png}",
            "\\centering\\includegraphics{a.png}",
            "$\\includegraphics{a.png}$",
            "\\verb|\\includegraphics{a.png}|",
            "\\foo{\\includegraphics{a.png}}",
            "\\includegraphics*{a.png}",
            "\\includegraphicsx{a.png}",
            "\\includegraphics {a.png} more",
            "\\includegraphics{a.png}\\caption{caption}",
            "\\includegraphics{a.png}\\includegraphics{b.png}",
            "\\includegraphics{a.png",
            "\\includegraphics{a.png}}",
            "\\includegraphics{a.png\n}",
            "\\includegraphics\n{a.png}",
            "\\includegraphics{\\detokenize{a.png} extra}",
            "\\includegraphics{\\detokenize{a.png} }",
            "\\includegraphics{ \\detokenize{a.png}}",
            "\\includegraphics{\\detokenize{{a.png}}}",
            "\\includegraphics{\\detokenize{a.png}} ^^5cend",
            "\\includegraphics{a.png}% ^^5cinput",
            "\\includegraphics{a.png}\r",
        ] {
            assert!(parse_line(line).is_err(), "accepted {line:?}");
        }
    }

    #[test]
    fn only_simple_literal_width_and_identical_wrapper_style() {
        for line in [
            "\\includegraphics{a.png}",
            " \\includegraphics[width=3cm]{a.png}   % comment",
            "\\includegraphics[width=\\linewidth]{a.png}",
            "\\includegraphics[width=.5\\textwidth]{a.png}",
            "\\includegraphics[width=1.25in]{\\detokenize{a_b.pdf}}\r\n",
        ] {
            assert!(parse_line(line).is_ok(), "{line:?}");
        }
        for options in [
            "",
            "height=3cm",
            "width=3cm,height=2cm",
            "width=3cm][width=2cm",
            "width=\\foo",
            "width=1e3cm",
            "width=-3cm",
            "width=3.cm",
            "width=3.2.1cm",
            "width= 3cm",
            "width=3cm%comment",
            "width=3cm\\input",
            "width=3",
            "width=\\dimexpr1cm\\relax",
            "width=0.5\\linewidth+1cm",
        ] {
            assert!(parse_line(&format!("\\includegraphics[{options}]{{a.png}}")).is_err(), "{options:?}");
        }
        let source = "\\includegraphics{a.png}";
        let candidate = CandidatePath::at(source, 0).unwrap();
        assert!(candidate.preview_patch("a.png", "a b.png").is_err());
        assert!(candidate.preview_patch("a.png", "a_b.png").is_err());
        assert!(matches!(candidate.preview_patch("a.png", "b.pNg"), Err(Error::UnsafePath)));
        assert!(matches!(CandidatePath::at("\\includegraphics{b.pNg}", 0), Err(Error::UnsafePath)));
        assert!(matches!(CandidatePath::at("\\includegraphics{\\detokenize{b.Jpeg}}", 0), Err(Error::UnsafePath)));
        assert!(candidate.preview_patch("a.png", "a.png}\\input{x}").is_err());
        assert_eq!(candidate.preview_patch("a.png", "b.png").unwrap().finish_exact(source).unwrap(), Some("\\includegraphics{b.png}".into()));
    }

    #[test]
    fn stale_whole_source_noop_offset_and_caps_fail_closed() {
        let source = "🦀 before\r\n\\includegraphics{a.png}\r\n";
        let start = source.find("\\includegraphics").unwrap();
        assert!(matches!(CandidatePath::at(source, 1), Err(Error::InvalidOffset)));
        assert!(matches!(CandidatePath::at(source, start + 1), Err(Error::InvalidOffset)));
        assert!(CandidatePath::at(source, usize::MAX).is_err());
        let candidate = CandidatePath::at(source, start).unwrap();
        assert!(matches!(candidate.preview_patch("old.png", "b.png"), Err(Error::StaleSource)));
        let changed = source.replace("before", "AFTER!");
        assert!(matches!(candidate.preview_patch("a.png", "b.png").unwrap().finish_exact(&changed), Err(Error::StaleSource)));
        assert!(matches!(candidate.preview_patch("a.png", "a.png").unwrap().finish_exact(&changed), Err(Error::StaleSource)));
        assert_eq!(candidate.preview_patch("a.png", "a.png").unwrap().finish_exact(source).unwrap(), None);
        assert!(CandidatePath::at(&format!("% ^^5ciffalse\n{source}"), 0).is_err());
        let ambiguous_lines = format!("raw CR\rhidden\n{source}");
        assert!(CandidatePath::at(&ambiguous_lines, ambiguous_lines.find("\\includegraphics").unwrap()).is_err());
        assert!(matches!(CandidatePath::at(&"x".repeat(MAX_SOURCE_BYTES + 1), 0), Err(Error::TooLarge)));
        assert!(matches!(parse_line(&format!("\\includegraphics{{a.png}} % {}", "x".repeat(MAX_LINE_BYTES))), Err(Error::TooLarge)));
        let source = format!("{}\n\\includegraphics{{a.png}}", "x".repeat(MAX_SOURCE_BYTES - "\n\\includegraphics{a.png}".len()));
        let candidate = CandidatePath::at(&source, source.find("\\includegraphics").unwrap()).unwrap();
        assert!(matches!(candidate.preview_patch("a.png", "longer.png"), Err(Error::TooLarge)));
        let head = "\\includegraphics{a.png} %";
        let source = format!("{head}{}", "c".repeat(MAX_LINE_BYTES - head.len()));
        let candidate = CandidatePath::at(&source, 0).unwrap();
        assert!(matches!(candidate.preview_patch("a.png", "longer.png"), Err(Error::TooLarge)));
    }
}
