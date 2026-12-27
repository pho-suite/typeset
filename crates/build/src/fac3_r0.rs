//! FAC3 R0 logical counterexample, not a TeX result or cache implementation.
//! The actual builder receives only a tiny synthetic tool. A separate
//! test-only simulation changes just that tool's initial private aux state.

use super::*;
use std::os::unix::fs::PermissionsExt as _;

const V0: &[u8] = b"% FAC3-V0\n\\documentclass{article}\n\\begin{document}Before\\end{document}\n";
const V1: &[u8] = b"% FAC3-V1\n\\documentclass{article}\n\\begin{document}After\\end{document}\n";
const AUX_A: &[u8] = b"\\newlabel{fac3}{{A}{1}}\n";
const AUX_B: &[u8] = b"\\newlabel{fac3}{{B}{1}}\n";
const MARK_A: &[u8] = b"FAC3 synthetic semantic branch A\n";
const MARK_B: &[u8] = b"FAC3 synthetic semantic branch B\n";
const LOG: &str = "FAC3 synthetic fixed point\n";

/// This exact synthetic executable is used by both the real fresh builder
/// and the isolated simulation. It only reads its owned fixture source and
/// its passed stage, writes short files there, and uses shell builtins.
const FAKE: &str = r#"#!/bin/sh
set -eu
out=''
for arg; do
    case "$arg" in
        -output-directory=*) [ -z "$out" ]; out=${arg#-output-directory=} ;;
    esac
done
root=$(pwd -P)
case "$out" in
    "$root"/.pho-typeset-build-*|"$root"/.fac3-simulation-*) ;;
    *) exit 2 ;;
esac
[ -d "$out" ]
IFS= read -r revision < main.tex
aux_a='\newlabel{fac3}{{A}{1}}'
aux_b='\newlabel{fac3}{{B}{1}}'
aux="$out/main.aux"
input=missing
if [ -e "$aux" ]; then
    [ -f "$aux" ]
    {
        IFS= read -r line
        extra=''
        if IFS= read -r extra || [ -n "$extra" ]; then exit 2; fi
    } < "$aux"
    case "$line" in
        "$aux_a") input=A ;;
        "$aux_b") input=B ;;
        *) exit 2 ;;
    esac
fi
case "$revision:$input" in
    '% FAC3-V0:'*) branch=A ;;
    '% FAC3-V1:missing'|'% FAC3-V1:B') branch=B ;;
    '% FAC3-V1:A') branch=A ;;
    *) exit 2 ;;
esac
pass=0
if [ -f "$out/.fac3-pass" ]; then
    IFS= read -r pass < "$out/.fac3-pass"
fi
case "$pass" in 0|1|2|3|4) ;; *) exit 2 ;; esac
pass=$((pass+1))
printf '%s\n' "$pass" > "$out/.fac3-pass"
if [ "$pass" = 1 ]; then
    printf '%s\n' "$input" > "$out/.fac3-first-input"
fi
IFS= read -r first < "$out/.fac3-first-input"
case "$branch" in
    A) printf '%s\n' "$aux_a" > "$aux" ;;
    B) printf '%s\n' "$aux_b" > "$aux" ;;
esac
printf 'FAC3 synthetic semantic branch %s\n' "$branch" > "$out/main.pdf"
printf 'FAC3 synthetic fixed point\n' > "$out/main.log"
IFS= read -r written < "$aux"
printf 'pass=%s first=%s input=%s branch=%s\naux=%s\nstage=%s\n' "$pass" "$first" "$input" "$branch" "$written" "$out"
"#;

fn receipt(stdout: &str, pass: usize, first: &str, input: &str, branch: &str, aux: &[u8]) -> PathBuf {
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some(format!("pass={pass} first={first} input={input} branch={branch}").as_str()));
    let actual_aux = lines.next().and_then(|line| line.strip_prefix("aux=")).unwrap_or_else(|| panic!("missing synthetic aux receipt"));
    assert_eq!(format!("{actual_aux}\n").as_bytes(), aux);
    let stage = PathBuf::from(lines.next().and_then(|line| line.strip_prefix("stage=")).unwrap_or_else(|| panic!("missing synthetic stage receipt")));
    assert!(lines.next().is_none());
    stage
}

fn fresh_receipt(outcome: &BuildOutcome, plan: &BuildPlan, branch: &str, aux: &[u8], marker: &[u8]) -> PathBuf {
    assert!(outcome.success && outcome.pdf_ready && !outcome.cancelled && !outcome.synctex_ready);
    assert_eq!(outcome.exit_code, Some(0));
    assert_eq!(outcome.log.as_deref(), Some(LOG));
    assert!(outcome.stderr.is_empty());
    assert!(!log_asks_rerun(LOG));
    assert_eq!(fs::read(&plan.pdf_path).unwrap_or_else(|error| panic!("read fresh PDF marker: {error}")), marker);
    assert_eq!(fs::read_to_string(&plan.log_path).unwrap_or_else(|error| panic!("read fresh log: {error}")), LOG);
    // The actual second pass read the exact first-pass aux and wrote it
    // again. The existing direct builder therefore reached its stable state.
    let stage = receipt(&outcome.stdout, 2, "missing", branch, branch, aux);
    assert_eq!(stage.parent(), Some(plan.cwd.as_path()));
    assert!(stage.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(STAGE_PREFIX)));
    assert!(!stage.exists(), "fresh invocation cleaned only its own stage");
    for line in outcome.stdout.lines().take(2) {
        println!("FAC3_R0 actual fresh: {line}");
    }
    stage
}

/// Deliberately hypothetical, isolated seeding experiment; not build::run,
/// not a new runner option. Use the same executable, non-stage arguments,
/// working directory and explicit TeX environment as the actual direct run.
fn simulated_stable(plan: &BuildPlan, stage: &Path, seed: Option<&[u8]>, first: &str, branch: &str, aux: &[u8]) -> Vec<u8> {
    assert!(stage.is_dir() && stage.parent() == Some(plan.cwd.as_path()));
    assert!(fs::read_dir(stage).unwrap_or_else(|error| panic!("read simulation stage: {error}")).next().is_none());
    if let Some(seed) = seed {
        fs::write(stage.join("main.aux"), seed).unwrap_or_else(|error| panic!("write simulated aux seed: {error}"));
    }
    let mut args: Vec<_> = plan.args.iter().map(OsString::from).collect();
    let mut stage_arg = OsString::from("-output-directory=");
    stage_arg.push(stage);
    args[plan.staging_arg] = stage_arg;
    let cancel = AtomicBool::new(false);
    let mut markers = Vec::new();
    for pass in 1..=2 {
        let mut command = Command::new(&plan.program);
        command
            .args(&args)
            .current_dir(&plan.cwd)
            .env("openout_any", "p")
            .env("TEXMFOUTPUT", stage)
            .env("max_print_line", "1000")
            .env("error_line", "254")
            .env("half_error_line", "238");
        if let Some(path) = plan.program.parent().and_then(path_with) {
            command.env("PATH", path);
        }
        let (exit, stdout, stderr) =
            run_captured(&mut command, &plan.program, &cancel).unwrap_or_else(|error| panic!("capture simulation pass: {error}"));
        assert_eq!(exit, Some(0));
        assert!(stderr.is_empty());
        assert_eq!(receipt(&stdout, pass, first, if pass == 1 { first } else { branch }, branch, aux), stage);
        assert_eq!(fs::read(stage.join("main.aux")).unwrap_or_else(|error| panic!("read simulated aux: {error}")), aux);
        assert_eq!(fs::read_to_string(stage.join("main.log")).unwrap_or_else(|error| panic!("read simulated log: {error}")), LOG);
        markers.push(fs::read(stage.join("main.pdf")).unwrap_or_else(|error| panic!("read simulated PDF marker: {error}")));
        for line in stdout.lines().take(2) {
            println!("FAC3_R0 simulation ({first}): {line}");
        }
    }
    assert!(!log_asks_rerun(LOG));
    assert!(!trivial_auxiliary(&auxiliary_files(stage)));
    assert_eq!(markers[0], markers[1], "both isolated simulation passes have identical marker content");
    markers.pop().unwrap_or_else(|| panic!("missing final simulation marker"))
}

#[test]
fn fac3_r0_stable_seeded_simulation_is_not_clean_equivalence() {
    let project_dir = tempfile::tempdir().unwrap();
    let root = project_dir.path().canonicalize().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let fake = tools.path().canonicalize().unwrap().join("fac3-fake");
    fs::write(&fake, FAKE).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    let source = root.join("main.tex");
    fs::write(&source, V0).unwrap();
    let project = Project::open(&root).unwrap();
    let toolchain = Toolchain { pdflatex: Some(Tool { path: fake.clone(), version: "synthetic FAC3 fixture".into() }), ..Default::default() };
    let plan = plan(&project, &toolchain, Some(Engine::PdfLatex)).unwrap();
    assert_eq!(plan.engine, Engine::PdfLatex);
    assert_eq!(plan.program, fake);
    assert_eq!(plan.cwd, root);
    assert_eq!(plan.pdf_path.parent(), Some(root.as_path()));
    assert!(plan.args.iter().any(|arg| arg == "-no-shell-escape"));
    assert!(!plan.args.iter().any(|arg| arg == "-shell-escape"));

    let old = run(&plan, Arc::new(AtomicBool::new(false))).unwrap();
    let old_stage = fresh_receipt(&old, &plan, "A", AUX_A, MARK_A);
    assert_eq!(fs::read(&source).unwrap(), V0);
    // Extract precisely the synthetic generated aux read back by that run;
    // the real builder discarded the stage. These are not user inputs.
    let prior_line = old.stdout.lines().nth(1).and_then(|line| line.strip_prefix("aux=")).unwrap();
    let prior_seed = format!("{prior_line}\n").into_bytes();
    assert_eq!(prior_seed, AUX_A);
    fs::write(&source, V1).unwrap();
    let old_aux = root.join("main.aux");
    fs::write(&old_aux, &prior_seed).unwrap();
    let unrelated_sibling = root.join(".pho-typeset-build-unrelated-fixture");
    fs::create_dir(&unrelated_sibling).unwrap();
    let unrelated_marker = unrelated_sibling.join("main.aux");
    fs::write(&unrelated_marker, b"unrelated fixture bytes\n").unwrap();

    // Actual production fresh stage for the changed source. The fake reads
    // only its stage: this proves the builder did not seed that stage,
    // not that real TeX never reads cwd/external files.
    let fresh = run(&plan, Arc::new(AtomicBool::new(false))).unwrap();
    let fresh_stage = fresh_receipt(&fresh, &plan, "B", AUX_B, MARK_B);
    assert_ne!(fresh_stage, old_stage);
    assert_eq!(fs::read(&source).unwrap(), V1);

    let clean = tempfile::Builder::new().prefix(".fac3-simulation-").tempdir_in(&root).unwrap();
    let seeded = tempfile::Builder::new().prefix(".fac3-simulation-").tempdir_in(&root).unwrap();
    assert_ne!(clean.path(), seeded.path());
    let control = simulated_stable(&plan, clean.path(), None, "missing", "B", AUX_B);
    let hypothetical = simulated_stable(&plan, seeded.path(), Some(&prior_seed), "A", "A", AUX_A);
    assert_eq!(control, MARK_B, "positive control matches the actual fresh builder");
    assert_eq!(hypothetical, MARK_A);
    // Both simulations exit zero twice, have identical per-branch aux and
    // marker bytes between passes, and emit no rerun warning. Yet seed A
    // and a fresh B disagree for the same V1. Stability alone is not proof
    // of clean-equivalent compilation; no real TeX semantics are asserted.
    assert_ne!(control, hypothetical, "stable hypothetical seed must not be accepted merely on convergence");
    assert_eq!(fs::read(&plan.pdf_path).unwrap(), MARK_B, "simulation never publishes its marker");
    assert_eq!(fs::read_to_string(&plan.log_path).unwrap(), LOG);
    assert_eq!(fs::read(&old_aux).unwrap(), prior_seed);
    assert_eq!(fs::read(&unrelated_marker).unwrap(), b"unrelated fixture bytes\n");
    assert_eq!(fs::read(&source).unwrap(), V1);
    assert_eq!(fs::read_to_string(fake).unwrap(), FAKE);
    println!("FAC3_R0 SAME_V1_STABLE_MARKERS_DIFFER; ACTUAL_FRESH_MATCHES_CLEAN_CONTROL; NO_CACHE_IMPLEMENTATION");
}
