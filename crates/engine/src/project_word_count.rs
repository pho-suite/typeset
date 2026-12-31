//! Read-only main-project LaTeX and Typst source estimate. The checked inventory
//! selects eligible literal includes; the existing descriptor-based
//! search reader pins project identity and never re-resolves a source path.

use crate::{
    EngineError, Result, Session,
    preflight::{self, CheckedProjectPath, LatexDependencyKind, LatexSourceInclude},
    typst_word_count::{self, TypstSourceInclude},
};
use pho_typeset_project::{FileKind, ProjectFile};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWordCountLimits {
    pub source_files: usize,
    pub input_bytes: usize,
    pub include_records: usize,
    pub detail_rows: usize,
}

const LIMITS: ProjectWordCountLimits =
    ProjectWordCountLimits { source_files: 256, input_bytes: 16 * 1024 * 1024, include_records: 4096, detail_rows: 128 };

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSourceCounts {
    pub words: u64,
    pub characters: u64,
    pub characters_no_spaces: u64,
    pub paragraphs: u64,
    pub headers: u64,
    pub math_inline: u64,
    pub math_display: u64,
}

impl ProjectSourceCounts {
    fn add(&mut self, other: &Self) {
        self.words = self.words.saturating_add(other.words);
        self.characters = self.characters.saturating_add(other.characters);
        self.characters_no_spaces = self.characters_no_spaces.saturating_add(other.characters_no_spaces);
        self.paragraphs = self.paragraphs.saturating_add(other.paragraphs);
        self.headers = self.headers.saturating_add(other.headers);
        self.math_inline = self.math_inline.saturating_add(other.math_inline);
        self.math_display = self.math_display.saturating_add(other.math_display);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWordCountFile {
    pub file: String,
    pub counts: ProjectSourceCounts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectWordCountReason {
    Repeated,
    Cycle,
    Missing,
    Ambiguous,
    OutsideRoot,
    Unsupported,
    NotSource,
    Unavailable,
    Limit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWordCountNotice {
    pub source: String,
    /// Zero denotes a file-level limit, not an invented source line.
    pub line: u32,
    pub path: Option<String>,
    pub reason: ProjectWordCountReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWordCount {
    pub main: String,
    pub totals: ProjectSourceCounts,
    pub files: Vec<ProjectWordCountFile>,
    pub notices: Vec<ProjectWordCountNotice>,
    pub notices_total: u64,
    pub repeated: u64,
    pub cycles: u64,
    /// Omission notices (a limit can represent further unscanned links).
    pub omitted: u64,
    pub limited: bool,
    pub limits: ProjectWordCountLimits,
}

struct Origin {
    source: String,
    line: u32,
    path: Option<String>,
}

impl ProjectWordCount {
    fn new(main: String, limits: ProjectWordCountLimits) -> Self {
        Self {
            main,
            totals: ProjectSourceCounts::default(),
            files: Vec::new(),
            notices: Vec::new(),
            notices_total: 0,
            repeated: 0,
            cycles: 0,
            omitted: 0,
            limited: false,
            limits,
        }
    }

    fn notice(&mut self, origin: Origin, reason: ProjectWordCountReason) {
        self.notices_total += 1;
        match reason {
            ProjectWordCountReason::Repeated => self.repeated += 1,
            ProjectWordCountReason::Cycle => self.cycles += 1,
            _ => self.omitted += 1,
        }
        self.limited |= reason == ProjectWordCountReason::Limit;
        if self.notices.len() < self.limits.detail_rows {
            self.notices.push(ProjectWordCountNotice { source: origin.source, line: origin.line, path: origin.path, reason });
        }
    }
}

enum Work<'a> {
    Enter { file: &'a ProjectFile, origin: Option<Origin> },
    Exit(&'a Path),
}

#[derive(Clone, Copy)]
enum Attempt {
    Counted,
    Omitted(ProjectWordCountReason),
}

enum IncludeKind {
    Latex(LatexDependencyKind),
    Typst,
}

enum IncludeRecord {
    Literal { line: u32, path: String, kind: IncludeKind },
    Unsupported { line: u32 },
}

fn source_includes(text: &str, kind: FileKind, limit: usize) -> (Vec<IncludeRecord>, bool) {
    if kind == FileKind::Typst {
        let (records, truncated) = typst_word_count::typst_source_includes(text, limit);
        (
            records
                .into_iter()
                .map(|record| match record {
                    TypstSourceInclude::Literal { line, path } => IncludeRecord::Literal { line, path, kind: IncludeKind::Typst },
                    TypstSourceInclude::Unsupported { line } => IncludeRecord::Unsupported { line },
                })
                .collect(),
            truncated,
        )
    } else {
        let (records, truncated) = preflight::latex_source_includes(text, limit);
        (
            records
                .into_iter()
                .map(|record| match record {
                    LatexSourceInclude::Literal(dependency) => {
                        IncludeRecord::Literal { line: dependency.line, path: dependency.path, kind: IncludeKind::Latex(dependency.kind) }
                    }
                    LatexSourceInclude::Unsupported { line } => IncludeRecord::Unsupported { line },
                })
                .collect(),
            truncated,
        )
    }
}

impl Session {
    pub(crate) fn project_word_count(&self) -> Result<ProjectWordCount> {
        self.project_word_count_with_limits(LIMITS)
    }

    fn project_word_count_with_limits(&self, limits: ProjectWordCountLimits) -> Result<ProjectWordCount> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let source_kind = FileKind::from_path(project.main());
        if !matches!(source_kind, FileKind::Tex | FileKind::Typst) {
            return Err(EngineError::Io("Project source count requires a LaTeX or Typst main file".into()));
        }
        let root_error = || EngineError::Io("Could not verify the current project root for source count".into());
        let selected_main_error = || EngineError::Io("Could not count the selected main source within the checked project limits".into());
        let pin = self.review_root_pin.as_ref().ok_or_else(root_error)?;
        let root = crate::search::pinned_root(project, pin).map_err(|_| root_error())?;
        let main = project.files().iter().find(|file| file.path == project.main() && file.kind == source_kind).ok_or_else(selected_main_error)?;
        // Preserve ambiguous relative spellings rather than silently overwrite
        // any two inventory entries with the same displayed relative name.
        let mut inventory: HashMap<&str, Vec<&ProjectFile>> = HashMap::new();
        for file in project.files() {
            inventory.entry(file.relative.as_str()).or_default().push(file);
        }

        let mut report = ProjectWordCount::new(main.relative.clone(), limits);
        let mut stack = vec![Work::Enter { file: main, origin: None }];
        let mut attempted: HashMap<&Path, Attempt> = HashMap::new();
        let mut active: HashSet<&Path> = HashSet::new();
        let mut bytes_left = limits.input_bytes;
        let mut includes_left = limits.include_records;

        while let Some(work) = stack.pop() {
            let (file, origin) = match work {
                Work::Enter { file, origin } => (file, origin),
                Work::Exit(path) => {
                    active.remove(path);
                    continue;
                }
            };
            let path = file.path.as_path();
            if active.contains(path) {
                if let Some(origin) = origin {
                    report.notice(origin, ProjectWordCountReason::Cycle);
                }
                continue;
            }
            if let Some(attempt) = attempted.get(path) {
                if let Some(origin) = origin {
                    report.notice(
                        origin,
                        match attempt {
                            Attempt::Counted => ProjectWordCountReason::Repeated,
                            Attempt::Omitted(reason) => *reason,
                        },
                    );
                }
                continue;
            }
            if attempted.len() >= limits.source_files {
                let Some(origin) = origin else { return Err(selected_main_error()) };
                report.notice(origin, ProjectWordCountReason::Limit);
                continue;
            }

            // Open buffers win, including unsaved text. Disk sources are read
            // only by the existing checked regular descriptor reader, and
            // only via the actual relative path from the accepted inventory.
            let contents: std::result::Result<Cow<'_, str>, ProjectWordCountReason> =
                if let Some(document) = self.documents.iter().find(|document| document.path == file.path) {
                    if let Some(remaining) = bytes_left.checked_sub(document.text.len()) {
                        bytes_left = remaining;
                        Ok(Cow::Borrowed(document.text.as_str()))
                    } else {
                        Err(ProjectWordCountReason::Limit)
                    }
                } else if let Ok(relative) = file.path.strip_prefix(project.root()) {
                    match crate::search::read_source(&root, relative, &mut bytes_left) {
                        Ok(Some(text)) => Ok(Cow::Owned(text)),
                        Ok(None) => Err(ProjectWordCountReason::Limit),
                        Err(_) => Err(ProjectWordCountReason::Unavailable),
                    }
                } else {
                    Err(ProjectWordCountReason::Unavailable)
                };
            let contents = match contents {
                Ok(text) => text,
                Err(reason) => {
                    attempted.insert(path, Attempt::Omitted(reason));
                    let Some(origin) = origin else { return Err(selected_main_error()) };
                    report.notice(origin, reason);
                    continue;
                }
            };

            let counts: ProjectSourceCounts = serde_json::from_value(crate::text_stats(&contents, source_kind))
                .map_err(|_| EngineError::Io("Could not calculate project source counts".into()))?;
            report.totals.add(&counts);
            report.files.push(ProjectWordCountFile { file: file.relative.clone(), counts });
            attempted.insert(path, Attempt::Counted);
            active.insert(path);
            stack.push(Work::Exit(path));

            let (includes, truncated) = source_includes(&contents, source_kind, includes_left);
            includes_left = includes_left.saturating_sub(includes.len());
            if truncated {
                report.notice(Origin { source: file.relative.clone(), line: 0, path: None }, ProjectWordCountReason::Limit);
            }
            let mut children = Vec::new();
            for include in includes {
                let (line, path, kind) = match include {
                    IncludeRecord::Unsupported { line } => {
                        report.notice(Origin { source: file.relative.clone(), line, path: None }, ProjectWordCountReason::Unsupported);
                        continue;
                    }
                    IncludeRecord::Literal { line, path, kind } => (line, path, kind),
                };
                let resolved = match kind {
                    IncludeKind::Latex(_) => preflight::latex_project_path(&path),
                    IncludeKind::Typst => preflight::typst_project_path(&file.relative, &path),
                };
                let mut origin = Origin { source: file.relative.clone(), line, path: Some(path) };
                let normalized = match resolved {
                    CheckedProjectPath::Local(path) => path,
                    CheckedProjectPath::OutsideRoot => {
                        report.notice(origin, ProjectWordCountReason::OutsideRoot);
                        continue;
                    }
                    CheckedProjectPath::Unsupported => {
                        // Do not expose a host-like/unsupported literal
                        // path in an aggregate report; its source line is
                        // sufficient to explain why it was omitted.
                        origin.path = None;
                        report.notice(origin, ProjectWordCountReason::Unsupported);
                        continue;
                    }
                };
                let candidates = match kind {
                    IncludeKind::Latex(kind) => kind.candidates(&normalized),
                    IncludeKind::Typst => vec![normalized],
                };
                let mut matches = candidates.iter().flat_map(|candidate| inventory.get(candidate.as_str()).into_iter().flatten().copied());
                let Some(target) = matches.next() else {
                    report.notice(origin, ProjectWordCountReason::Missing);
                    continue;
                };
                if matches.next().is_some() {
                    report.notice(origin, ProjectWordCountReason::Ambiguous);
                    continue;
                }
                if target.kind != source_kind {
                    report.notice(origin, ProjectWordCountReason::NotSource);
                    continue;
                }
                children.push(Work::Enter { file: target, origin: Some(origin) });
            }
            // DFS in literal source order; distinguish a current-stack cycle
            // from a previously counted file, and always count each once.
            stack.extend(children.into_iter().rev());
        }

        root.verify_file_identity(pin).map_err(|_| root_error())?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn project_stats_counts_unique_main_graph_live_buffers_and_explicit_omissions() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("sections")).unwrap();
        let main = r"\documentclass{article}
\begin{document}
\section{Main title}
One two.
\input{sections/one}
\input{sections/one}
\input{missing}
\input{ambiguous}
\input{raw}
\input{../unavailable}
\input{\dynamic}
\input{/unsupported.tex}
\bibliography{references}
\end{document}
";
        let one = "\\section{Chapter one}\nThree four five.\n\\input{sections/two}\n";
        let two = "Six seven.\n\\input{sections/one}\n";
        let config = "main = \"main.tex\"\n";
        for (path, text) in [
            ("main.tex", main),
            ("sections/one.tex", one),
            ("sections/two.tex", two),
            ("unused.tex", "Alternate source excluded."),
            ("ambiguous.tex", "Excluded source."),
            ("ambiguous", "Excluded raw."),
            ("raw", "Not a TeX source."),
            ("references.bib", "@article{known,title={Known}}"),
            ("pho-typeset.toml", config),
        ] {
            fs::write(root.join(path), text).unwrap();
        }
        let mut session = Session::new();
        session.open_project(root).unwrap();
        session.open_file(root.join("sections/two.tex")).unwrap();
        session.execute("file.insert", &json!({"offset":two.chars().count(),"text":"Eight.\n"})).unwrap();
        let active_before = session.active_document().unwrap().path.clone();
        let file_stats = session.execute("document.stats", &json!({})).unwrap();
        assert_eq!(file_stats["words"], 3);
        let report: ProjectWordCount = serde_json::from_value(session.execute("project.stats", &json!({})).unwrap()).unwrap();
        assert_eq!(report.main, "main.tex");
        assert_eq!(report.totals.words, 12);
        assert_eq!(report.totals.headers, 2);
        assert_eq!(
            report.files.iter().map(|file| (file.file.as_str(), file.counts.words)).collect::<Vec<_>>(),
            [("main.tex", 4), ("sections/one.tex", 5), ("sections/two.tex", 3)]
        );
        assert_eq!((report.repeated, report.cycles, report.omitted, report.notices_total, report.limited), (1, 1, 6, 8, false));
        use ProjectWordCountReason::*;
        let notices =
            report.notices.iter().map(|notice| (notice.source.as_str(), notice.line, notice.path.as_deref(), notice.reason)).collect::<Vec<_>>();
        assert!(notices.contains(&("main.tex", 7, Some("missing"), Missing)));
        assert!(notices.contains(&("main.tex", 8, Some("ambiguous"), Ambiguous)));
        assert!(notices.contains(&("main.tex", 9, Some("raw"), NotSource)));
        assert!(notices.contains(&("main.tex", 10, Some("../unavailable"), OutsideRoot)));
        assert!(notices.contains(&("main.tex", 11, None, Unsupported)));
        assert!(notices.contains(&("main.tex", 12, None, Unsupported)));
        assert!(notices.contains(&("main.tex", 6, Some("sections/one"), Repeated)));
        assert!(notices.contains(&("sections/two.tex", 2, Some("sections/one"), Cycle)));
        assert_eq!(session.active_document().unwrap().path, active_before);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(session.execute("document.stats", &json!({})).unwrap(), file_stats);
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), main);
        assert_eq!(fs::read_to_string(root.join("sections/one.tex")).unwrap(), one);
        assert_eq!(fs::read_to_string(root.join("sections/two.tex")).unwrap(), two);
        assert_eq!(fs::read_to_string(root.join("pho-typeset.toml")).unwrap(), config);
        assert_eq!(fs::read_to_string(root.join("unused.tex")).unwrap(), "Alternate source excluded.");
    }

    #[test]
    fn project_count_limits_report_partial_results_and_checked_read_failures() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let main = "One.\n\\input{a}\n\\input{b}\n\\input{c}\n";
        fs::write(root.join("main.tex"), main).unwrap();
        for file in ["a.tex", "b.tex", "c.tex"] {
            fs::write(root.join(file), "Two.\n").unwrap();
        }
        let mut session = Session::new();
        session.open_project(root).unwrap();

        let limits = ProjectWordCountLimits { source_files: 2, input_bytes: 1024, include_records: 10, detail_rows: 1 };
        let report = session.project_word_count_with_limits(limits).unwrap();
        assert_eq!(
            (report.files.len(), report.totals.words, report.omitted, report.notices.len(), report.notices_total, report.limited),
            (2, 2, 2, 1, 2, true)
        );
        assert_eq!(report.limits, limits);
        assert_eq!(report.notices[0].reason, ProjectWordCountReason::Limit);

        let report = session
            .project_word_count_with_limits(ProjectWordCountLimits { source_files: 10, input_bytes: 1024, include_records: 1, detail_rows: 10 })
            .unwrap();
        assert_eq!((report.files.len(), report.totals.words, report.limited), (2, 2, true));
        assert!(report.notices.iter().any(|notice| notice.reason == ProjectWordCountReason::Limit && notice.line == 0));
        let report = session
            .project_word_count_with_limits(ProjectWordCountLimits {
                source_files: 10,
                input_bytes: main.len() + 5,
                include_records: 10,
                detail_rows: 10,
            })
            .unwrap();
        assert_eq!((report.files.len(), report.totals.words, report.limited), (2, 2, true));
        assert!(
            session
                .project_word_count_with_limits(ProjectWordCountLimits { source_files: 10, input_bytes: 1, include_records: 10, detail_rows: 10 })
                .is_err()
        );

        // A file removed after the checked inventory was captured is not
        // reopened through a source-provided name or treated as zero words.
        fs::remove_file(root.join("b.tex")).unwrap();
        let report = session.project_word_count().unwrap();
        assert_eq!((report.files.len(), report.totals.words, report.omitted), (3, 3, 1));
        assert!(report.notices.iter().any(|notice| notice.path.as_deref() == Some("b") && notice.reason == ProjectWordCountReason::Unavailable));
        assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), main);
        assert_eq!(fs::read_to_string(root.join("a.tex")).unwrap(), "Two.\n");
        assert!(!root.join("b.tex").exists());
    }

    #[test]
    fn typst_project_stats_checks_literal_graph_source_relative_and_root_paths_with_live_buffers() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("sections")).unwrap();
        let main = r#"= Main title
One two.
#include "sections/one.typ"
#include "sections/one.typ"
#include "missing.typ"
#include "sections/one"
#include dynamic
#include "../outside.typ"
#include "@preview/example:1.0.0"
#include "other.tex"
#import "imported.typ": *
#let nested = [#include "unused.typ"]
"#;
        let one = "= Chapter one\nThree four five.\n#include \"two.typ\"\n";
        let two = "Six seven.\n#include \"/sections/one.typ\"\n";
        let config = "main = \"main.typ\"\n";
        let sources = [
            ("main.typ", main),
            ("sections/one.typ", one),
            ("sections/two.typ", two),
            ("unused.typ", "Excluded unused source."),
            ("imported.typ", "Excluded imported source."),
            ("other.tex", "Wrong engine source."),
            ("pho-typeset.toml", config),
        ];
        for (path, text) in sources {
            fs::write(root.join(path), text).unwrap();
        }
        let mut session = Session::new();
        session.open_project(root).unwrap();
        session.open_file(root.join("sections/two.typ")).unwrap();
        session.execute("file.insert", &json!({"offset":two.chars().count(),"text":"Eight.\n"})).unwrap();
        let active_before = session.active_document().unwrap().path.clone();
        let file_stats = session.execute("document.stats", &json!({})).unwrap();
        assert_eq!(file_stats["words"], 3);
        let report: ProjectWordCount = serde_json::from_value(session.execute("project.stats", &json!({})).unwrap()).unwrap();
        assert_eq!((report.main.as_str(), report.totals.words, report.totals.headers), ("main.typ", 12, 2));
        assert_eq!(
            report.files.iter().map(|file| (file.file.as_str(), file.counts.words)).collect::<Vec<_>>(),
            [("main.typ", 4), ("sections/one.typ", 5), ("sections/two.typ", 3)]
        );
        assert_eq!((report.repeated, report.cycles, report.omitted, report.notices_total, report.limited), (1, 1, 6, 8, false));
        use ProjectWordCountReason::*;
        for (line, path, reason) in [
            (5, Some("missing.typ"), Missing),
            (6, Some("sections/one"), Missing),
            (7, None, Unsupported),
            (8, Some("../outside.typ"), OutsideRoot),
            (9, None, Unsupported),
            (10, Some("other.tex"), NotSource),
        ] {
            assert!(
                report.notices.iter().any(|notice| {
                    notice.source == "main.typ" && notice.line == line && notice.path.as_deref() == path && notice.reason == reason
                }),
                "missing {line}: {reason:?}"
            );
        }
        assert!(report.notices.iter().any(|notice| notice.reason == Cycle && notice.source == "sections/two.typ" && notice.line == 2));
        assert!(report.notices.iter().any(|notice| notice.reason == Repeated && notice.source == "main.typ" && notice.line == 4));
        assert_eq!(session.active_document().unwrap().path, active_before);
        assert_eq!(session.execute("document.stats", &json!({})).unwrap(), file_stats);
        let bounded = session
            .project_word_count_with_limits(ProjectWordCountLimits {
                source_files: 2,
                input_bytes: 16 * 1024 * 1024,
                include_records: 4096,
                detail_rows: 2,
            })
            .unwrap();
        assert_eq!((bounded.files.len(), bounded.totals.words, bounded.limited, bounded.notices.len()), (2, 9, true, 2));
        assert!(bounded.notices_total > bounded.notices.len() as u64);
        for (path, text) in sources {
            assert_eq!(fs::read_to_string(root.join(path)).unwrap(), text);
        }
    }

    #[test]
    fn project_count_requires_checked_root_and_counts_checked_typst_main() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("main.tex"), "Known.").unwrap();
        let mut session = Session::new();
        session.open_project(tmp.path()).unwrap();
        session.review_root_pin = None;
        assert!(session.execute("project.stats", &json!({})).is_err());
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("main.typ"), "= Heading").unwrap();
        session.open_project(tmp.path()).unwrap();
        let report: ProjectWordCount = serde_json::from_value(session.execute("project.stats", &json!({})).unwrap()).unwrap();
        assert_eq!((report.main.as_str(), report.files.len(), report.totals.words, report.totals.headers), ("main.typ", 1, 1, 1));
    }
}
