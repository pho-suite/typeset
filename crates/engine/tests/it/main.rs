use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use pho_typeset_engine::{BuildStatus, Session};

#[test]
fn sample_project_builds_and_produces_synctex() {
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello");
    if !sample.join("main.tex").is_file() {
        return;
    }

    let copy = tempfile::tempdir().expect("temporary sample directory");
    fs::create_dir(copy.path().join("sections")).unwrap();
    for file in ["main.tex", "pho-typeset.toml", "sections/method.tex"] {
        fs::copy(sample.join(file), copy.path().join(file)).unwrap();
    }
    let mut session = Session::new();
    session.open_project(copy.path()).expect("sample project opens");
    if session.toolchain().choose(None).is_none() {
        // The test machine has no TeX distribution; the parser tests still run.
        return;
    }

    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "diagnostics: {:?}", session.diagnostics());
    assert!(session.last_good_pdf().is_some_and(|pdf| pdf.is_file()));
    assert!(session.synctex().is_some(), "SyncTeX should be available after a successful build");
}

#[test]
fn latex_warning_in_space_containing_input_keeps_exact_project_path() {
    let copy = tempfile::tempdir().expect("temporary space path fixture");
    let root = copy.path();
    fs::create_dir(root.join("sections")).unwrap();
    let source = "\\documentclass{article}\n\\begin{document}\n\\input{\"sections/chapter one.tex\"}\n\\end{document}\n";
    let child = "First sentence.\n\\PackageWarning{dotfixture}{Space path warning}\nText paragraph.\n";
    fs::write(root.join("main.tex"), source).unwrap();
    fs::write(root.join("sections/chapter one.tex"), child).unwrap();
    fs::write(root.join("pho-typeset.toml"), "main = \"main.tex\"\nengine = \"pdflatex\"\n").unwrap();
    let mut session = Session::new();
    session.open_project(root).unwrap();
    if session.toolchain().pdflatex.is_none() {
        eprintln!("Skipped space-path integration: pdflatex not installed");
        return;
    }
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    let warning = session.diagnostics().iter().find(|d| d.message.contains("Space path warning")).unwrap();
    let project_root = session.project().unwrap().root();
    assert_eq!(warning.absolute_file(project_root).as_deref(), Some(project_root.join("sections/chapter one.tex").as_path()));
    assert_eq!(warning.line, Some(2));
    assert!(session.last_good_pdf().is_some_and(|pdf| pdf.is_file()));
    assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), source);
    assert_eq!(fs::read_to_string(root.join("sections/chapter one.tex")).unwrap(), child);
}

#[test]
fn latex_warning_no_line_does_not_borrow_neighbor_and_keeps_messagebreak_line() {
    let copy = tempfile::tempdir().expect("temporary warning fixture");
    let root = copy.path();
    let source = "\\documentclass{article}\n\\begin{document}\n\\PackageWarningNoLine{dotfixture}{First no line}\n\\PackageWarning{dotfixture}{Second with line}\n\\PackageWarning{dotfixture}{Continuation\\MessageBreak Last line}\nText\n\\end{document}\n";
    fs::write(root.join("main.tex"), source).unwrap();
    fs::write(root.join("pho-typeset.toml"), "main = \"main.tex\"\nengine = \"pdflatex\"\n").unwrap();
    let mut session = Session::new();
    session.open_project(root).unwrap();
    if session.toolchain().pdflatex.is_none() {
        eprintln!("Skipped warning integration: pdflatex not installed");
        return;
    }
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    let line = |needle: &str| session.diagnostics().iter().find(|d| d.message.contains(needle)).unwrap().line;
    assert_eq!(line("First no line"), None);
    assert_eq!(line("Second with line"), Some(4));
    assert_eq!(line("Continuation"), Some(5));
    assert!(session.last_good_pdf().is_some_and(|pdf| pdf.is_file()));
    assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), source);
}

#[test]
fn latex_input_error_and_cancel_keep_last_good_pdf_and_synctex_then_recover() {
    let copy = tempfile::tempdir().expect("temporary LaTeX fixture");
    let root = copy.path();
    fs::create_dir(root.join("sections")).unwrap();
    fs::write(root.join("main.tex"), "\\documentclass{article}\n\\begin{document}\n\\input{sections/part}\n\\end{document}\n").unwrap();
    let section = root.join("sections/part.tex");
    fs::write(&section, "First synthetic paragraph.\n").unwrap();
    fs::write(root.join("pho-typeset.toml"), "main = \"main.tex\"\nengine = \"pdflatex\"\n").unwrap();
    let mut session = Session::new();
    session.open_project(root).unwrap();
    if session.toolchain().pdflatex.is_none() {
        eprintln!("Skipped LaTeX recovery integration: pdflatex not installed");
        return;
    }
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    let pdf = session.last_good_pdf().unwrap().to_path_buf();
    let original_pdf = fs::read(&pdf).unwrap();
    assert!(original_pdf.starts_with(b"%PDF-"));
    let sync = pdf.with_extension("synctex.gz");
    let original_sync = fs::read(&sync).expect("published SyncTeX");
    assert!(session.synctex().is_some());

    fs::write(&section, "First line.\n\\notARealCommand\n").unwrap();
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Failed, "{:?}", session.diagnostics());
    let project_root = session.project().unwrap().root();
    assert!(
        session.diagnostics().iter().any(|diagnostic| {
            diagnostic.severity == pho_typeset_log::Severity::Error
                && diagnostic.absolute_file(project_root).as_deref() == Some(project_root.join("sections/part.tex").as_path())
                && diagnostic.line == Some(2)
        }),
        "{:?}",
        session.diagnostics()
    );
    assert_eq!(session.last_good_pdf(), Some(pdf.as_path()));
    assert_eq!(fs::read(&pdf).unwrap(), original_pdf);
    assert_eq!(fs::read(&sync).unwrap(), original_sync);
    assert!(session.synctex().is_some());

    fs::write(&section, "Recovered synthetic paragraph, with changed text.\n").unwrap();
    session.start_build(true).unwrap();
    assert!(session.cancel_build());
    assert_eq!(session.status(), BuildStatus::Cancelling);
    let deadline = Instant::now() + Duration::from_secs(90);
    while session.status().is_running() {
        assert!(Instant::now() < deadline, "cancel did not finish");
        session.poll_build();
        thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(session.status(), BuildStatus::Cancelled);
    assert_eq!(fs::read(&pdf).unwrap(), original_pdf);
    assert_eq!(fs::read(&sync).unwrap(), original_sync);
    assert!(session.take_accepted_build_evidence().is_none());

    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    assert_ne!(fs::read(&pdf).unwrap(), original_pdf);
    assert!(session.synctex().is_some());
    assert!(session.take_accepted_build_evidence().is_some());
}

#[test]
fn latex_direct_bibliography_advisory_matches_actual_bibtex_warning() {
    let copy = tempfile::tempdir().unwrap();
    let root = copy.path();
    let source = "\\documentclass{article}\n\\begin{document}\nRead \\cite{declared,orphan}.\n\\bibliographystyle{plain}\n\\bibliography{selected}\n\\end{document}\n";
    let selected = "@book{declared,author={Example Author},title={Selected Book},publisher={Example Press},year={2020}}\n";
    let unrelated = "@book{orphan,author={Example Author},title={Unselected Book},publisher={Example Press},year={2021}}\n";
    for (file, text) in [
        ("main.tex", source),
        ("selected.bib", selected),
        ("unrelated.bib", unrelated),
        ("pho-typeset.toml", "main = \"main.tex\"\nengine = \"pdflatex\"\n"),
    ] {
        fs::write(root.join(file), text).unwrap();
    }
    let mut session = Session::new();
    session.open_project(root).unwrap();
    let preflight = session.execute("project.preflight", &serde_json::json!({})).unwrap();
    assert!(
        preflight["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|issue| issue == &serde_json::json!({"kind":"citation-direct-resource","file":"main.tex","line":3,"key":"orphan"}))
    );
    let chain = session.toolchain();
    if chain.pdflatex.is_none() || chain.bibtex.is_none() {
        eprintln!("Skipped direct bibliography actual-compiler evidence: pdflatex/BibTeX not installed");
        return;
    }
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    assert!(
        session
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message.contains("orphan") && diagnostic.message.contains("undefined") && diagnostic.line == Some(3)),
        "{:?}",
        session.diagnostics()
    );
    assert!(session.last_good_pdf().is_some_and(|pdf| pdf.is_file()));
    for (file, text) in [("main.tex", source), ("selected.bib", selected), ("unrelated.bib", unrelated)] {
        assert_eq!(fs::read_to_string(root.join(file)).unwrap(), text);
    }
}

#[test]
fn latex_bibtex_compile_failure_keeps_pdf_and_rebuilds_after_bibliography_fix() {
    let copy = tempfile::tempdir().expect("temporary LaTeX bibliography fixture");
    let root = copy.path();
    let main = root.join("main.tex");
    fs::write(
        &main,
        "\\documentclass{article}\n\\begin{document}\nRead \\cite{paper}.\n\\bibliographystyle{plain}\n\\bibliography{refs}\n\\end{document}\n",
    )
    .unwrap();
    let bib = root.join("refs.bib");
    let good = "@book{paper,\n author={Synthetic Author},\n title={Original Example},\n publisher={Example Press},\n year={2025}\n}\n";
    fs::write(&bib, good).unwrap();
    fs::write(root.join("pho-typeset.toml"), "main = \"main.tex\"\nengine = \"pdflatex\"\n").unwrap();
    let mut session = Session::new();
    session.open_project(root).unwrap();
    let chain = session.toolchain();
    if chain.pdflatex.is_none() || chain.bibtex.is_none() {
        eprintln!("Skipped LaTeX bibliography integration: pdflatex/BibTeX not installed");
        return;
    }
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    assert!(!session.diagnostics().iter().any(|diagnostic| diagnostic.message.contains("undefined")));
    let pdf = session.last_good_pdf().unwrap().to_path_buf();
    let old_pdf = fs::read(&pdf).unwrap();

    // Missing separator is a real BibTeX parse error, not a synthetic compiler failure.
    fs::write(&bib, good.replace("author={Synthetic Author},", "author={Synthetic Author}")).unwrap();
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Failed, "{:?}", session.diagnostics());
    assert!(
        session
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.source == pho_typeset_log::Source::Bibtex && diagnostic.severity == pho_typeset_log::Severity::Error),
        "{:?}",
        session.diagnostics()
    );
    assert_eq!(fs::read(&pdf).unwrap(), old_pdf);
    fs::write(&bib, good.replace("Original Example", "Revised Bibliography Example")).unwrap();
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    assert!(!session.diagnostics().iter().any(|diagnostic| diagnostic.message.contains("undefined")));
    assert_ne!(fs::read(&pdf).unwrap(), old_pdf);
    assert!(session.synctex().is_some());
}

#[test]
fn latex_biber_reports_real_warning_and_syntax_error_then_recovers_last_good_pdf() {
    let copy = tempfile::tempdir().expect("temporary LaTeX Biber fixture");
    let root = copy.path();
    let main = root.join("main.tex");
    let valid_source = "\\documentclass{article}\n\\usepackage[backend=biber]{biblatex}\n\\addbibresource{refs.bib}\n\\begin{document}\nRead \\cite{paper}.\n\\printbibliography\n\\end{document}\n";
    fs::write(&main, valid_source).unwrap();
    let bib = root.join("refs.bib");
    let good = "@book{paper,\n author={Synthetic Author},\n title={Original Example},\n publisher={Example Press},\n year={2025}\n}\n";
    fs::write(&bib, good).unwrap();
    fs::write(root.join("pho-typeset.toml"), "main = \"main.tex\"\nengine = \"pdflatex\"\n").unwrap();
    let mut session = Session::new();
    session.open_project(root).unwrap();
    let chain = session.toolchain();
    if chain.pdflatex.is_none() || chain.biber.is_none() {
        eprintln!("Skipped Biber integration: pdflatex/Biber not installed");
        return;
    }
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    let pdf = session.last_good_pdf().unwrap().to_path_buf();
    let old_pdf = fs::read(&pdf).unwrap();
    let sync = pdf.with_extension("synctex.gz");
    let old_sync = fs::read(&sync).unwrap();

    fs::write(&bib, good.replace("author={Synthetic Author},", "author={Synthetic Author}")).unwrap();
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Failed, "{:?}", session.diagnostics());
    let diagnostic = session.diagnostics().iter().find(|diagnostic| {
        diagnostic.source == pho_typeset_log::Source::Biber
            && diagnostic.severity == pho_typeset_log::Severity::Error
            && diagnostic.message.contains("syntax error")
    });
    assert!(diagnostic.is_some(), "{:?}", session.diagnostics());
    let diagnostic = diagnostic.unwrap();
    // Biber may report a converted temporary data source rather than our
    // original .bib. Do not turn that path/line into a false source jump.
    assert_eq!(diagnostic.file, None);
    assert_eq!(diagnostic.line, None);
    assert_eq!(fs::read(&pdf).unwrap(), old_pdf);
    assert_eq!(fs::read(&sync).unwrap(), old_sync);

    fs::write(&bib, good.replace("Original Example", "Revised Biber Example")).unwrap();
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    assert_ne!(fs::read(&pdf).unwrap(), old_pdf);
    assert!(session.synctex().is_some());

    // A missing key is a Biber warning, not a BibTeX error.
    fs::write(&main, valid_source.replace("cite{paper}", "cite{paper,missing}")).unwrap();
    session.open_project(root).unwrap();
    build_and_wait(&mut session);
    assert!(
        session.diagnostics().iter().any(|diagnostic| diagnostic.source == pho_typeset_log::Source::Biber
            && diagnostic.severity == pho_typeset_log::Severity::Warning
            && diagnostic.message.contains("missing")),
        "{:?}",
        session.diagnostics()
    );
}

#[test]
fn real_latex_synctex_distinguishes_nested_same_basename_sources_and_pages() {
    let copy = tempfile::tempdir().expect("temporary LaTeX SyncTeX fixture");
    let root = copy.path();
    for directory in ["one", "two"] {
        fs::create_dir(root.join(directory)).unwrap();
    }
    let main = root.join("main.tex");
    fs::write(&main, "\\documentclass{article}\n\\begin{document}\n\\input{one/chapter}\n\\newpage\n\\input{two/chapter}\n\\end{document}\n")
        .unwrap();
    let first = root.join("one/chapter.tex");
    let second = root.join("two/chapter.tex");
    fs::write(&first, "\\section*{First}\n\\noindent First synthetic paragraph.\\par\n").unwrap();
    fs::write(&second, "\\section*{Second}\n\\noindent Second synthetic paragraph.\\par\n").unwrap();
    fs::write(root.join("pho-typeset.toml"), "main = \"main.tex\"\nengine = \"pdflatex\"\n").unwrap();
    let mut session = Session::new();
    session.open_project(root).unwrap();
    if session.toolchain().pdflatex.is_none() {
        eprintln!("Skipped real SyncTeX integration: pdflatex not installed");
        return;
    }
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    for (source, expected_page) in [(&first, 1), (&second, 2)] {
        let forward = session.execute("view.sync_forward", &serde_json::json!({"file":source,"line":2})).unwrap();
        assert_eq!(forward["page"], expected_page, "{source:?}: {forward}");
        let inverse = session.execute("view.sync_inverse", &serde_json::json!({"page":expected_page,"x":forward["x"],"y":forward["y"]})).unwrap();
        assert_eq!(PathBuf::from(inverse["file"].as_str().unwrap()), source.canonicalize().unwrap(), "{forward}, {inverse}");
        assert_eq!(inverse["line"], 2, "{forward}, {inverse}");
    }
    assert_eq!(session.sync_forward(&root.join("absent/chapter.tex"), 2).reason(), Some("no_record_for_file"));
    assert_eq!(session.sync_inverse(3, 0.0, 0.0).reason(), Some("no_record_for_page"));
}

#[test]
fn typst_import_error_keeps_the_last_good_pdf_and_rebuilds_after_a_fix() {
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sample/typst");
    let copy = tempfile::tempdir().expect("temporary sample directory");
    for file in ["main.typ", "introduction.typ"] {
        fs::copy(sample.join(file), copy.path().join(file)).unwrap();
    }
    let mut session = Session::new();
    session.open_project(copy.path()).unwrap();
    if session.toolchain().typst.is_none() {
        eprintln!("Skipped Typst integration: the typst compiler is not installed");
        return;
    }

    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    let pdf = session.last_good_pdf().unwrap().to_path_buf();
    let original_pdf = fs::read(&pdf).unwrap();
    assert!(original_pdf.starts_with(b"%PDF-"));

    let imported = copy.path().join("introduction.typ");
    fs::write(&imported, "// Broken local import\n#let introduction = missing_name\n").unwrap();
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Failed);
    let root = session.project().unwrap().root();
    assert!(
        session.diagnostics().iter().any(|diagnostic| {
            diagnostic.severity == pho_typeset_log::Severity::Error
                && diagnostic.absolute_file(root).as_deref() == Some(root.join("introduction.typ").as_path())
                && diagnostic.line == Some(2)
                && diagnostic.column.is_some()
        }),
        "{:?}",
        session.diagnostics()
    );
    assert_eq!(session.last_good_pdf(), Some(pdf.as_path()));
    assert_eq!(fs::read(&pdf).unwrap(), original_pdf);

    fs::write(&imported, "#let introduction = [Recovered sample text.]\n").unwrap();
    build_and_wait(&mut session);
    assert_eq!(session.status(), BuildStatus::Succeeded, "{:?}", session.diagnostics());
    assert!(session.diagnostics().is_empty());
    assert_ne!(fs::read(&pdf).unwrap(), original_pdf);
}

#[test]
fn create_file_refuses_scan_limit_without_mutating_disk_or_session() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.tex"), "\\documentclass{article}\\begin{document}\\end{document}").unwrap();
    for index in 0..3999 {
        fs::write(dir.path().join(format!("file-{index}.txt")), "").unwrap();
    }
    let mut session = Session::new();
    session.open_project(dir.path()).unwrap();
    assert_eq!(session.project().unwrap().files().len(), 4000);
    let revision = session.revision();
    assert!(session.create_file("extra.txt", "").is_err());
    assert!(!dir.path().join("extra.txt").exists());
    assert_eq!(session.project().unwrap().files().len(), 4000);
    assert_eq!(session.revision(), revision);
    assert!(session.execute("project.open_file", &serde_json::json!({ "path": "extra.txt" })).is_err());
}

#[test]
fn external_scan_overflow_rejects_rename_and_delete_before_mutation() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.tex"), "Main").unwrap();
    fs::write(dir.path().join("section.tex"), "Keep").unwrap();
    let mut session = Session::new();
    session.open_project(dir.path()).unwrap();
    session.open_file(dir.path().join("section.tex")).unwrap();
    let revision = session.revision();
    let deep = dir.path().join("d/".repeat(13));
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("overflow.txt"), "").unwrap();
    assert!(session.rename_file("section.tex", "renamed.tex").is_err());
    assert!(session.delete_file("section.tex").is_err());
    assert_eq!(fs::read_to_string(dir.path().join("section.tex")).unwrap(), "Keep");
    assert!(!dir.path().join("renamed.tex").exists());
    assert_eq!(session.documents().len(), 2);
    assert_eq!(session.revision(), revision);
}

fn build_and_wait(session: &mut Session) {
    if let Err(error) = session.start_build(true) {
        panic!("could not start build: {error}");
    }
    let deadline = Instant::now() + Duration::from_secs(90);
    while session.status().is_running() {
        assert!(Instant::now() < deadline, "build did not finish");
        session.poll_build();
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn bibliography_loads_and_a_citation_can_be_inserted() {
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sample/bibliography");
    if !sample.join("references.bib").is_file() {
        return;
    }
    let mut session = Session::new();
    session.open_project(&sample).expect("bibliography sample opens");
    assert_eq!(session.bibliography().entry_count(), 2);
    assert!(session.bibliography().find("pho-typeset2026").is_some());

    let before = session.active_document().expect("main document").text.clone();
    let result =
        session.execute("file.insert", &serde_json::json!({ "offset": 0, "text": "% inserted by the test\n" })).expect("insert command works");
    let text = &session.active_document().expect("main document").text;
    assert!(text.starts_with("% inserted by the test\n"));
    assert_ne!(text, &before);
    assert!(session.active_document().expect("main document").dirty);
    assert!(result.get("offset").and_then(serde_json::Value::as_u64).unwrap_or(0) > 0);
}
