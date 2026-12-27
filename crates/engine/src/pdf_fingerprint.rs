//! F01 source evidence for PDF freshness, never a cached/partial fingerprint.
//! Retain the existing project scan set, exclusions and 2 MiB content threshold.
//! A successful sample is evidence for comparison, not a filesystem snapshot.

use std::{
    ffi::OsStr,
    fs::Metadata,
    io::{self, Read as _},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use pho_typeset_build::ArtifactPaths;
use pho_typeset_project::{Project, ProjectFile};

use crate::{Session, history_io::Directory};

const CONTENT_LIMIT: u64 = 2 * 1024 * 1024;
const CONFIG: &str = "pho-typeset.toml";

fn changed() -> io::Error {
    io::Error::other("PDF source inputs changed or could not be verified")
}

#[derive(PartialEq, Eq)]
struct Observed {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    changed: (i64, i64),
}

impl Observed {
    fn of(meta: &Metadata) -> io::Result<Self> {
        if !meta.is_file() {
            return Err(changed());
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt as _;
        Ok(Self {
            len: meta.len(),
            modified: meta.modified()?,
            #[cfg(unix)]
            changed: (meta.ctime(), meta.ctime_nsec()),
        })
    }
}

/// Read only the existing small-text input set, through the checked actual
/// regular file. Metadata-only inputs still require a checked readable handle.
/// An unsuccessful content read cannot fall back to the metadata-only policy.
fn fingerprint_file(directory: &Directory, name: &OsStr, content: bool, lookup: Option<&OsStr>) -> io::Result<String> {
    let mut file = directory.open_regular(name)?;
    if let Some(alias) = lookup
        && !directory.matches_regular_spelling(name, alias, &file)?
    {
        return Err(changed());
    }
    let before = Observed::of(&file.metadata()?)?;
    let value = if content && before.len <= CONTENT_LIMIT {
        let mut bytes = Vec::new();
        (&mut file).take(CONTENT_LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != before.len || bytes.len() as u64 > CONTENT_LIMIT {
            return Err(changed());
        }
        // Retain the previous small-text digest; this is freshness evidence,
        // not a cryptographic authentication of source contents.
        let mut hash = 0xcbf29ce484222325_u64;
        for byte in bytes {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
        format!("content:{hash:016x}")
    } else {
        // The existing metadata-only policy for binary or large inputs.
        // A missing/unsupported timestamp is not zero-valued evidence.
        let modified = before.modified.duration_since(UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
        format!("metadata:{}:{modified}", before.len)
    };
    if Observed::of(&file.metadata()?)? != before {
        return Err(changed());
    }
    directory.verify_regular_handle(name, &file)?;
    if let Some(alias) = lookup
        && !directory.matches_regular_spelling(name, alias, &file)?
    {
        return Err(changed());
    }
    Ok(value)
}

fn relative_fingerprint(root: &Directory, path: &Path, content: bool, lookup: Option<&Path>) -> io::Result<String> {
    let parent = path.parent().ok_or_else(changed)?;
    let name = path.file_name().ok_or_else(changed)?;
    let alias = lookup.and_then(Path::file_name).filter(|alias| *alias != name);
    if parent.as_os_str().is_empty() {
        fingerprint_file(root, name, content, alias)
    } else {
        fingerprint_file(&root.subdirectory(parent)?, name, content, alias)
    }
}

/// Case similarity only limits the candidate set; it never establishes a
/// match. Exact scanned spelling wins, otherwise the alternate lookup must
/// identify the same actual checked scan entry, not a new or distinct file.
/// No file-content read through requested/unscanned spellings.
fn scanned_spelling(root: &Directory, project_root: &Path, files: &[ProjectFile], requested: &Path) -> io::Result<Option<PathBuf>> {
    if let Some(file) = files.iter().find(|file| file.path == requested) {
        return Ok(Some(file.path.clone()));
    }
    let relative = requested.strip_prefix(project_root).map_err(io::Error::other)?;
    let wanted = relative.to_str().ok_or_else(changed)?;
    let folded = wanted.to_lowercase();
    let mut matches = None;
    for file in files {
        let actual = file.path.strip_prefix(project_root).map_err(io::Error::other)?;
        if actual
            .to_str()
            .is_some_and(|label| label.eq_ignore_ascii_case(wanted) || ((!label.is_ascii() || !wanted.is_ascii()) && label.to_lowercase() == folded))
            && root.matches_scanned_regular_spelling(actual, relative)?
        {
            if matches.is_some() {
                return Err(changed());
            }
            matches = Some(file.path.clone());
        }
    }
    Ok(matches)
}

/// Called only with a complete fresh scan. Kept separate to test deterministically
/// the disappearance/substitution of an input between scan and checked read.
fn fingerprint_scanned(root: &Directory, project: &Project, artifacts: &ArtifactPaths, mut files: Vec<ProjectFile>) -> io::Result<String> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    if files.windows(2).any(|pair| pair[0].path == pair[1].path) {
        return Err(changed());
    }
    let project_root = project.root();
    let main = scanned_spelling(root, project_root, &files, project.main())?.ok_or_else(changed)?;
    let config = project_root.join(CONFIG);
    let config_entry = scanned_spelling(root, project_root, &files, &config)?;
    let mut excluded = Vec::new();
    for path in [&artifacts.pdf_path, &artifacts.log_path, &artifacts.bibliography_log_path, &artifacts.synctex_path] {
        if let Some(actual) = scanned_spelling(root, project_root, &files, path)? {
            excluded.push((actual, path.as_path()));
        }
    }

    let mut inputs = Vec::new();
    for file in files {
        if excluded.iter().any(|(actual, _)| *actual == file.path) || config_entry.as_ref() == Some(&file.path) {
            continue;
        }
        let relative = file.path.strip_prefix(project_root).map_err(io::Error::other)?;
        let label = relative.to_str().ok_or_else(changed)?;
        let lookup = if file.path == main { Some(project.main().strip_prefix(project_root).map_err(io::Error::other)?) } else { None };
        inputs.push((label.to_owned(), relative_fingerprint(root, relative, file.kind.is_text(), lookup)?));
    }
    let config_value = if let Some(actual) = &config_entry {
        let relative = actual.strip_prefix(project_root).map_err(io::Error::other)?;
        relative_fingerprint(root, relative, true, Some(Path::new(CONFIG)))?
    } else {
        // Unlike required scanned entries, this project config may genuinely
        // not exist. A skipped link/FIFO/directory or unreadable config is not
        // the same as absence, nor is a file that appeared after the scan.
        root.require_absent(OsStr::new(CONFIG))?;
        "absent".into()
    };
    inputs.push((CONFIG.into(), config_value));

    // Recheck any spelling-based selections/exclusions after sampling too.
    // This is a checked observation, not an atomic filesystem snapshot.
    for (actual, requested) in excluded
        .iter()
        .map(|(a, b)| (a.as_path(), *b))
        .chain(std::iter::once((main.as_path(), project.main())).chain(config_entry.as_deref().map(|a| (a, config.as_path()))))
    {
        if actual != requested
            && !root.matches_scanned_regular_spelling(
                actual.strip_prefix(project_root).map_err(io::Error::other)?,
                requested.strip_prefix(project_root).map_err(io::Error::other)?,
            )?
        {
            return Err(changed());
        }
    }
    root.verify()?;
    // Encode exact relative labels, not lossy display strings or ambiguous
    // delimiter concatenation. This fingerprint is only session-local.
    serde_json::to_string(&inputs).map_err(io::Error::other)
}

impl Session {
    /// No cached project-file list on any error. Only a complete sample can
    /// serve as either the build-start or the current PDF freshness evidence.
    pub fn pdf_source_fingerprint(&self) -> io::Result<String> {
        let project = self.project().ok_or_else(changed)?;
        let root = Directory::open(project.root())?;
        let pin = self.review_root_pin.as_ref().ok_or_else(changed)?;
        root.verify_file_identity(pin)?;
        let artifacts = pho_typeset_build::artifact_paths(project).map_err(io::Error::other)?;
        let files = pho_typeset_project::scan_root(project.root()).map_err(io::Error::other)?;
        root.verify_file_identity(pin)?;
        let value = fingerprint_scanned(&root, project, &artifacts, files)?;
        root.verify_file_identity(pin)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture() -> (tempfile::TempDir, Session) {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), b"source").unwrap();
        fs::write(root.path().join("section.tex"), b"section").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        (root, session)
    }

    #[test]
    fn request_input_evidence_queued_mismatch_and_unavailable_are_sticky() {
        use crate::BuildInputEvidence::{self, Changed, Complete, InputsUnavailable};
        let (temp, session) = fixture();
        let initial = BuildInputEvidence::sample(&session);
        assert!(matches!(&initial, Complete(value) if !value.is_empty()));
        assert_eq!(initial.at_queued_spawn(&session), initial);
        let source = temp.path().join("section.tex");
        fs::write(&source, b"later").unwrap();
        let changed = initial.at_queued_spawn(&session);
        assert_eq!(changed, Changed);
        fs::write(&source, b"section").unwrap();
        assert_eq!(BuildInputEvidence::sample(&session), initial);
        assert_eq!(changed.at_queued_spawn(&session), Changed);
        // Failed request or spawn samples cannot become complete later.
        assert_eq!(InputsUnavailable.at_queued_spawn(&session), InputsUnavailable);
        assert_eq!(initial.compare_spawn(InputsUnavailable), InputsUnavailable);
        assert_eq!(Complete(String::new()).compare_spawn(initial), InputsUnavailable);
    }

    #[test]
    fn pdf_fingerprint_scanned_input_disappearance_is_not_complete_evidence() {
        let (temp, session) = fixture();
        let project = session.project().unwrap();
        let before = session.pdf_source_fingerprint().unwrap();
        let directory = Directory::open(project.root()).unwrap();
        let artifacts = pho_typeset_build::artifact_paths(project).unwrap();
        let scanned = pho_typeset_project::scan_root(project.root()).unwrap();
        fs::remove_file(temp.path().join("section.tex")).unwrap();
        assert!(fingerprint_scanned(&directory, project, &artifacts, scanned).is_err());
        // A subsequent complete scan can legitimately report a changed set.
        let after = session.pdf_source_fingerprint().unwrap();
        assert_ne!(before, after);
        fs::write(temp.path().join("section.tex"), b"section").unwrap();
        assert_eq!(session.pdf_source_fingerprint().unwrap(), before);
    }

    #[test]
    fn pdf_fingerprint_optional_config_requires_true_absence_and_main_is_required() {
        let (temp, session) = fixture();
        let config = temp.path().join(CONFIG);
        let before = session.pdf_source_fingerprint().unwrap();
        fs::create_dir(&config).unwrap();
        assert!(session.pdf_source_fingerprint().is_err());
        fs::remove_dir(&config).unwrap();
        fs::write(&config, b"").unwrap();
        assert_ne!(session.pdf_source_fingerprint().unwrap(), before);
        fs::remove_file(&config).unwrap();
        assert_eq!(session.pdf_source_fingerprint().unwrap(), before);
        fs::remove_file(temp.path().join("main.tex")).unwrap();
        assert!(session.pdf_source_fingerprint().is_err(), "required main cannot disappear from evidence");
    }

    #[cfg(unix)]
    #[test]
    fn pdf_fingerprint_rejects_scanned_fifo_symlink_and_unreadable_input() {
        use std::os::unix::fs::PermissionsExt as _;
        let (temp, session) = fixture();
        let project = session.project().unwrap();
        let directory = Directory::open(project.root()).unwrap();
        let artifacts = pho_typeset_build::artifact_paths(project).unwrap();
        let target = temp.path().join("section.tex");
        let before = session.pdf_source_fingerprint().unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o000)).unwrap();
        let denied = fs::File::open(&target).is_err();
        let sample = session.pdf_source_fingerprint();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        if denied {
            assert!(sample.is_err(), "failed content open cannot degrade to a metadata fingerprint");
        } else {
            assert_eq!(sample.unwrap(), before, "privileged test process could read the file");
        }
        let scanned = pho_typeset_project::scan_root(project.root()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let dummy = outside.path().join("outside.tex");
        fs::write(&dummy, b"outside dummy").unwrap();
        fs::remove_file(&target).unwrap();
        std::os::unix::fs::symlink(&dummy, &target).unwrap();
        assert!(fingerprint_scanned(&directory, project, &artifacts, scanned.clone()).is_err());
        fs::remove_file(&target).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &target, rustix::fs::Mode::RUSR).unwrap();
        assert!(fingerprint_scanned(&directory, project, &artifacts, scanned).is_err(), "no blocking FIFO read");
        fs::remove_file(&target).unwrap();
        fs::write(&target, b"section").unwrap();
        assert_eq!(session.pdf_source_fingerprint().unwrap(), before);
        assert_eq!(fs::read(&dummy).unwrap(), b"outside dummy");

        // Config has a separate required-if-present check, so a skipped
        // symlink/dangling link cannot impersonate absent optional config.
        std::os::unix::fs::symlink(&dummy, temp.path().join(CONFIG)).unwrap();
        assert!(session.pdf_source_fingerprint().is_err());
        fs::remove_file(temp.path().join(CONFIG)).unwrap();
        std::os::unix::fs::symlink(outside.path().join("missing"), temp.path().join(CONFIG)).unwrap();
        assert!(session.pdf_source_fingerprint().is_err());
    }

    #[test]
    fn pdf_fingerprint_config_case_variants_require_same_listed_entry() {
        let (temp, session) = fixture();
        let project = session.project().unwrap();
        let directory = Directory::open(project.root()).unwrap();
        let artifacts = pho_typeset_build::artifact_paths(project).unwrap();
        let upper = temp.path().join("PHO-TYPESET.TOML");
        let lower = temp.path().join(CONFIG);
        fs::write(&upper, b"# original config").unwrap();
        let scan = pho_typeset_project::scan_root(project.root()).unwrap();
        let sample = session.pdf_source_fingerprint().unwrap();
        let values: Vec<(String, String)> = serde_json::from_str(&sample).unwrap();
        let actual_alias = fs::symlink_metadata(&lower).is_ok();
        assert_eq!(
            directory.matches_scanned_regular_spelling(Path::new("PHO-TYPESET.TOML"), Path::new(CONFIG)).unwrap(),
            actual_alias,
            "filesystem lookup, not case folding alone, decides config identity"
        );
        if actual_alias {
            // Run the positive alias branch on a case-insensitive volume.
            // The scan's actual spelling is used; only the canonical config
            // role is represented, never a fabricated second input.
            assert!(!values.iter().any(|(label, _)| label == "PHO-TYPESET.TOML"));
            assert!(values.iter().any(|(label, value)| label == CONFIG && value.starts_with("content:")));
            fs::write(&upper, b"# changed config").unwrap();
            assert_ne!(session.pdf_source_fingerprint().unwrap(), sample);
        } else {
            assert!(values.iter().any(|(label, value)| label == "PHO-TYPESET.TOML" && value.starts_with("content:")));
            assert!(values.iter().any(|(label, value)| label == CONFIG && value == "absent"));
            // A new separate lower-case entry after a complete scan cannot
            // be mistaken for the scanned upper spelling, even with equal bytes.
            fs::write(&lower, b"# original config").unwrap();
            assert!(fingerprint_scanned(&directory, project, &artifacts, scan.clone()).is_err());
            let both = session.pdf_source_fingerprint().unwrap();
            let values: Vec<(String, String)> = serde_json::from_str(&both).unwrap();
            assert!(values.iter().any(|(label, value)| label == "PHO-TYPESET.TOML" && value.starts_with("content:")));
            assert!(values.iter().any(|(label, value)| label == CONFIG && value.starts_with("content:")));
            fs::write(&upper, b"# distinct ordinary input").unwrap();
            assert_ne!(session.pdf_source_fingerprint().unwrap(), both);
            fs::remove_file(&lower).unwrap();

            // On a case-sensitive filesystem even equal actual inode/bytes
            // do not authorize a separate unscanned hardlink spelling.
            #[cfg(unix)]
            {
                fs::hard_link(&upper, &lower).unwrap();
                assert!(!directory.matches_scanned_regular_spelling(Path::new("PHO-TYPESET.TOML"), Path::new(CONFIG)).unwrap());
                assert!(fingerprint_scanned(&directory, project, &artifacts, scan.clone()).is_err());
                let values: Vec<(String, String)> = serde_json::from_str(&session.pdf_source_fingerprint().unwrap()).unwrap();
                assert_eq!(
                    values
                        .iter()
                        .filter(|(label, value)| { (label == CONFIG || label == "PHO-TYPESET.TOML") && value.starts_with("content:") })
                        .count(),
                    2
                );
                fs::remove_file(&lower).unwrap();
                std::os::unix::fs::symlink(&upper, &lower).unwrap();
                assert!(fingerprint_scanned(&directory, project, &artifacts, scan).is_err());
                fs::remove_file(&lower).unwrap();
            }
        }
    }

    #[test]
    fn pdf_fingerprint_main_and_artifact_case_variants_follow_actual_filesystem_lookup() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir(temp.path().join("Source")).unwrap();
        fs::create_dir(temp.path().join("Output")).unwrap();
        fs::write(temp.path().join("Source/MAIN.tex"), b"source").unwrap();
        let variant_pdf = temp.path().join("Output/MAIN.PDF");
        fs::write(&variant_pdf, b"old output").unwrap();
        let insensitive = temp.path().join("source/main.tex").is_file();
        let config = if insensitive {
            "main = \"source/main.tex\"\noutput-dir = \"output\"\n"
        } else {
            "main = \"Source/MAIN.tex\"\noutput-dir = \"Output\"\n"
        };
        let config_name = if insensitive { "PHO-TYPESET.TOML" } else { CONFIG };
        fs::write(temp.path().join(config_name), config).unwrap();
        let mut session = Session::new();
        session.open_project(temp.path()).unwrap();
        let project = session.project().unwrap();
        let root = Directory::open(project.root()).unwrap();
        assert_eq!(root.matches_scanned_regular_spelling(Path::new("Source/MAIN.tex"), Path::new("source/main.tex")).unwrap(), insensitive);
        let artifacts = pho_typeset_build::artifact_paths(project).unwrap();
        let before = session.pdf_source_fingerprint().unwrap();
        fs::write(&variant_pdf, b"new artifact bytes and length").unwrap();
        let after = session.pdf_source_fingerprint().unwrap();
        if insensitive {
            // Actual case-preserving case-insensitive filesystem only:
            // output path may differ in parent and basename spelling; it
            // remains the same configured artifact, not a source input.
            assert_eq!(after, before);
            assert!(!serde_json::from_str::<Vec<(String, String)>>(&after).unwrap().iter().any(|(label, _)| label.to_lowercase().ends_with(".pdf")));
        } else {
            // Distinct case-sensitive variant remains a scanned input.
            assert_ne!(after, before);
            fs::write(&artifacts.pdf_path, b"exact output").unwrap();
            assert_eq!(session.pdf_source_fingerprint().unwrap(), after);
            fs::write(&artifacts.pdf_path, b"other exact output bytes").unwrap();
            assert_eq!(session.pdf_source_fingerprint().unwrap(), after);
        }
        fs::write(temp.path().join("Source/MAIN.tex"), b"changed source").unwrap();
        assert_ne!(session.pdf_source_fingerprint().unwrap(), after);
    }

    #[test]
    fn pdf_fingerprint_keeps_existing_small_and_metadata_only_threshold() {
        let (temp, session) = fixture();
        let directory = Directory::open(session.project().unwrap().root()).unwrap();
        let path = temp.path().join("section.tex");
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_len(CONTENT_LIMIT).unwrap();
        assert!(fingerprint_file(&directory, OsStr::new("section.tex"), true, None).unwrap().starts_with("content:"));
        file.set_len(CONTENT_LIMIT + 1).unwrap();
        assert!(fingerprint_file(&directory, OsStr::new("section.tex"), true, None).unwrap().starts_with("metadata:"));
        assert!(fingerprint_file(&directory, OsStr::new("main.tex"), false, None).unwrap().starts_with("metadata:"));
    }
}
