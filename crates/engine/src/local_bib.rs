//! Explicit local reference-library preview. No network, project edits, or source writes.
use std::{
    ffi::OsStr,
    io::{self, Write as _},
    path::{Component, Path, PathBuf},
};

use pho_typeset_bib::{BibEntry, LOCAL_BIB_MAX_BYTES, parse_local_entries};
use pho_typeset_project::FileKind;
use serde::{Deserialize, Serialize};

use crate::{
    Session,
    history_io::{CheckedFile, Directory, RootIdentity},
};

const MAX_LISTED: usize = 256;
const MAX_VISITED: usize = 4096;
const MAX_PATH: usize = 4096;
const MAX_PREFERENCE: u64 = 16 * 1024;
const PREFERENCE_NAME: &str = "local-reference-library.json";
const MAX_PROJECT_FILES: usize = 128;
const MAX_PROJECT_BYTES: usize = 16 * 1024 * 1024;

fn invalid() -> io::Error {
    io::Error::other("local reference selection is not an available checked directory or regular .bib file")
}

/// Reject Windows stream/device aliases and ambiguous leaf spellings on every platform, so a
/// remembered path is never normalized into a different local file on another machine.
fn safe_component(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with([' ', '.'])
        || name.chars().any(|ch| ch.is_control() || matches!(ch, ':' | '<' | '>' | '"' | '|' | '?' | '*' | '/' | '\\'))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$")
        && !["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|digit| matches!(digit, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
        })
}

fn bib_name(name: &str) -> bool {
    safe_component(name)
        && name.len() <= 1024
        && matches!(Path::new(name).components().next(), Some(Component::Normal(part)) if part == OsStr::new(name))
        && Path::new(name).components().count() == 1
        && Path::new(name).extension().and_then(OsStr::to_str).is_some_and(|ext| ext.eq_ignore_ascii_case("bib"))
}

/// Do not canonicalize an untrusted picker path into a different directory. Windows normal
/// drive paths need the lexical verbatim prefix used by its canonical-path API. No UNC/device
/// paths; traversal and final directory identity are checked by Directory::open.
fn checked_path(path: &Path) -> io::Result<PathBuf> {
    if !path.is_absolute()
        || !path.to_str().is_some_and(|text| text.len() <= MAX_PATH && !text.chars().any(char::is_control))
        || path.components().any(|part| match part {
            Component::Normal(name) => !name.to_str().is_some_and(safe_component),
            Component::CurDir | Component::ParentDir => true,
            _ => false,
        })
    {
        return Err(invalid());
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        match path.components().next() {
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)) => {
                let mut absolute = std::ffi::OsString::from(r"\\?\");
                absolute.push(path.as_os_str());
                return Ok(PathBuf::from(absolute));
            }
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_)) => {}
            _ => return Err(invalid()),
        }
    }
    Ok(path.to_owned())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalBibKind {
    Folder,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalBibSelection {
    pub kind: LocalBibKind,
    pub path: PathBuf,
}

impl LocalBibSelection {
    pub fn new(kind: LocalBibKind, path: PathBuf) -> io::Result<Self> {
        let choice = Self { kind, path };
        choice.validate()?;
        Ok(choice)
    }

    fn validate(&self) -> io::Result<()> {
        checked_path(&self.path)?;
        if self.kind == LocalBibKind::File && !self.path.file_name().and_then(OsStr::to_str).is_some_and(bib_name) {
            return Err(invalid());
        }
        Ok(())
    }
}

/// One explicit selection in the current app session. Retain the directory identity; even
/// another real directory at the same name requires re-selection. No discovered file is read
/// until the user picks its exact displayed name.
pub struct LocalBibLibrary {
    choice: LocalBibSelection,
    directory: PathBuf,
    pin: RootIdentity,
    file_pin: Option<RootIdentity>,
    names: Vec<String>,
}

impl LocalBibLibrary {
    pub fn open(choice: LocalBibSelection) -> io::Result<Self> {
        choice.validate()?;
        let parent = match choice.kind {
            LocalBibKind::Folder => choice.path.as_path(),
            LocalBibKind::File => choice.path.parent().ok_or_else(invalid)?,
        };
        let directory = checked_path(parent)?;
        let checked = Directory::open(&directory)?;
        let pin = checked.pin_identity()?;
        let (names, file_pin) = match choice.kind {
            LocalBibKind::Folder => (checked.local_bib_names(MAX_VISITED, MAX_LISTED)?, None),
            LocalBibKind::File => {
                let name = choice.path.file_name().and_then(OsStr::to_str).ok_or_else(invalid)?;
                (vec![name.to_owned()], Some(checked.pin_regular(OsStr::new(name))?))
            }
        };
        if names.iter().any(|name| !bib_name(name)) {
            return Err(invalid());
        }
        checked.verify_identity(&pin)?;
        Ok(Self { choice, directory, pin, file_pin, names })
    }

    pub fn choice(&self) -> &LocalBibSelection {
        &self.choice
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn preview(&self, name: &str) -> io::Result<LocalBibPreview> {
        if !bib_name(name) || !self.names.iter().any(|item| item == name) {
            return Err(invalid());
        }
        let dir = Directory::open(&self.directory)?;
        dir.verify_identity(&self.pin)?;
        // A folder listing authorized no file contents. Pin the exact regular file at the
        // user's explicit click, before bytes are sampled. The direct picker already pinned it.
        let sample_pin = match &self.file_pin {
            Some(pin) => pin.try_clone()?,
            None => dir.pin_regular(OsStr::new(name))?,
        };
        let checked = dir.read_pinned(OsStr::new(name), LOCAL_BIB_MAX_BYTES as u64, Some(&sample_pin))?;
        dir.verify_identity(&self.pin)?;
        let text = String::from_utf8(checked.bytes).map_err(|_| io::Error::other("local bibliography must contain valid UTF-8"))?;
        let entries = parse_local_entries(&text).map_err(|issue| io::Error::other(format!("line {}: {}", issue.line, issue.message)))?;
        let path = match self.choice.kind {
            LocalBibKind::Folder => self.choice.path.join(name),
            LocalBibKind::File => self.choice.path.clone(),
        };
        Ok(LocalBibPreview { path, name: name.to_owned(), sample_pin, text, entries })
    }

    /// Before a separate buffer-add confirmation, prove the sampled file is still the exact
    /// picked regular file, under the same directory, with the same complete bounded bytes.
    pub(crate) fn recheck_sample(&self, preview: &LocalBibPreview) -> io::Result<()> {
        let expected = match self.choice.kind {
            LocalBibKind::Folder => self.choice.path.join(&preview.name),
            LocalBibKind::File => self.choice.path.clone(),
        };
        if expected != preview.path || !self.names.iter().any(|name| name == &preview.name) || !bib_name(&preview.name) {
            return Err(invalid());
        }
        if let Some(pin) = &self.file_pin
            && !pin.same(&preview.sample_pin)?
        {
            return Err(invalid());
        }
        let dir = Directory::open(&self.directory)?;
        dir.verify_identity(&self.pin)?;
        let checked = dir.read_pinned(OsStr::new(&preview.name), LOCAL_BIB_MAX_BYTES as u64, Some(&preview.sample_pin))?;
        dir.verify_identity(&self.pin)?;
        if checked.bytes != preview.text.as_bytes() {
            return Err(io::Error::other("the sampled local bibliography changed; preview the file again"));
        }
        Ok(())
    }
}

pub struct LocalBibPreview {
    path: PathBuf,
    name: String,
    pub(crate) sample_pin: RootIdentity,
    text: String,
    entries: Vec<BibEntry>,
}

impl LocalBibPreview {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn entries(&self) -> &[BibEntry] {
        &self.entries
    }

    /// Exact raw source from the checked, bounded sample, never a reconstructed entry.
    pub fn raw_entry(&self, key: &str) -> Option<&str> {
        let entry = self.entries.iter().find(|entry| entry.key == key)?;
        self.text.get(entry.start..entry.end)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalBibDuplicate {
    NoProject,
    NoIndexedBibliography,
    Unknown,
    Found,
    NotFoundInIndexedFiles,
}

impl Session {
    /// A read-only duplicate sample of the current indexed bibliography and its open buffers.
    /// A stale/unsupported/unavailable input cannot establish absence. The result is only a
    /// preview, not a permission to import or a proof of future source identity.
    pub fn local_bib_duplicate(&self, key: &str) -> LocalBibDuplicate {
        let Some(project) = self.project.as_ref() else { return LocalBibDuplicate::NoProject };
        if self.review_project_guard().is_err() {
            return LocalBibDuplicate::Unknown;
        }
        let mut files = project.files().iter().filter(|file| file.kind == FileKind::Bib).peekable();
        if files.peek().is_none() {
            return LocalBibDuplicate::NoIndexedBibliography;
        }
        let mut budget = MAX_PROJECT_BYTES;
        for (index, file) in files.enumerate() {
            if index >= MAX_PROJECT_FILES || budget == 0 {
                return LocalBibDuplicate::Unknown;
            }
            let Ok((path, disk)) = self.review_source_limited(&file.relative, false, budget.min(LOCAL_BIB_MAX_BYTES) as u64) else {
                return LocalBibDuplicate::Unknown;
            };
            budget -= disk.len();
            if self.has_pending_draft(&path) {
                return LocalBibDuplicate::Unknown;
            }
            let text = if let Some(document) = self.documents.iter().find(|document| document.path == path) {
                if document.original != disk || (!document.dirty && document.text != disk) {
                    return LocalBibDuplicate::Unknown;
                }
                if document.text != disk {
                    if document.text.len() > budget.min(LOCAL_BIB_MAX_BYTES) {
                        return LocalBibDuplicate::Unknown;
                    }
                    budget -= document.text.len();
                }
                &document.text
            } else {
                &disk
            };
            let Ok(entries) = parse_local_entries(text) else { return LocalBibDuplicate::Unknown };
            if entries.iter().any(|entry| entry.key.eq_ignore_ascii_case(key)) {
                return LocalBibDuplicate::Found;
            }
        }
        LocalBibDuplicate::NotFoundInIndexedFiles
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreferenceFile {
    version: u32,
    #[serde(deserialize_with = "required_selection")]
    selection: Option<LocalBibSelection>,
}

// Null is an intentional forgotten location; a missing field is malformed metadata.
fn required_selection<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<LocalBibSelection>, D::Error> {
    Option::<LocalBibSelection>::deserialize(deserializer)
}

/// Only the chosen path and kind, in a separate machine-local preference file. Never a source
/// grant: reopening the application loads metadata, not the selected folder or .bib file.
pub struct LocalBibPreferences {
    directory: PathBuf,
    pin: RootIdentity,
    expected_bytes: Option<Vec<u8>>,
    selection: Option<LocalBibSelection>,
}

fn read_preference(dir: &Directory) -> io::Result<Option<CheckedFile>> {
    match dir.read(OsStr::new(PREFERENCE_NAME), MAX_PREFERENCE) {
        Ok(checked) => Ok(Some(checked)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

impl LocalBibPreferences {
    /// The caller supplies the already existing machine state directory, never a project root.
    pub fn open(directory: &Path) -> io::Result<Self> {
        let directory = checked_path(directory)?;
        let dir = Directory::open(&directory)?;
        let pin = dir.pin_identity()?;
        let checked = read_preference(&dir)?;
        let selection = match &checked {
            Some(checked) => {
                let state: PreferenceFile = serde_json::from_slice(&checked.bytes).map_err(io::Error::other)?;
                if state.version != 1 {
                    return Err(io::Error::other("unknown local reference preference version"));
                }
                if let Some(selection) = &state.selection {
                    selection.validate()?;
                }
                state.selection
            }
            None => None,
        };
        dir.verify_identity(&pin)?;
        Ok(Self { directory, pin, expected_bytes: checked.map(|checked| checked.bytes), selection })
    }

    pub fn selection(&self) -> Option<&LocalBibSelection> {
        self.selection.as_ref()
    }

    /// One guarded metadata-only publication. Refuse malformed or externally changed state;
    /// never use the application's older ui.json fallback writer or create arbitrary directories.
    pub fn save(&mut self, choice: Option<LocalBibSelection>) -> io::Result<()> {
        if let Some(choice) = &choice {
            choice.validate()?;
        }
        let dir = Directory::open(&self.directory)?;
        dir.verify_identity(&self.pin)?;
        let before = read_preference(&dir)?;
        let unchanged = match (&self.expected_bytes, &before) {
            (None, None) => true,
            (Some(expected), Some(current)) => expected == &current.bytes,
            _ => false,
        };
        if !unchanged {
            return Err(io::Error::other("local reference preference changed; reopen the application before saving it"));
        }
        if choice == self.selection {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&PreferenceFile { version: 1, selection: choice.clone() }).map_err(io::Error::other)?;
        if bytes.len() as u64 > MAX_PREFERENCE {
            return Err(io::Error::other("local reference preference exceeds the size limit"));
        }
        let mut stage = dir.stage()?;
        stage.file.write_all(&bytes)?;
        if let Some(before) = before {
            stage.file.set_permissions(before.permissions.clone())?;
            let outcome = stage.replace(OsStr::new(PREFERENCE_NAME), before, &bytes, MAX_PREFERENCE)?;
            if !outcome.committed || outcome.warning.is_some() {
                return Err(io::Error::other("local reference preference publication is uncertain; reopen the application before retrying"));
            }
        } else {
            stage.publish_new(OsStr::new(PREFERENCE_NAME)).map_err(|error| {
                io::Error::other(format!("local reference preference publication not verified; reopen the application before retrying: {error}"))
            })?;
        }
        let after = (|| {
            dir.verify_identity(&self.pin)?;
            let after = read_preference(&dir)?.ok_or_else(invalid)?;
            if after.bytes != bytes {
                return Err(invalid());
            }
            Ok::<_, io::Error>(after)
        })()
        .map_err(|error| {
            io::Error::other(format!("local reference preference could not be verified after publication; reopen the application: {error}"))
        })?;
        self.selection = choice;
        self.expected_bytes = Some(after.bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn root() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap();
        (temp, path)
    }

    #[test]
    fn local_bib_picker_lists_only_direct_bib_and_reads_one_exact_raw_record() {
        let (_temp, dir) = root();
        let raw = "@misc{Vi2025, title = {Nội dung {PHO}}, year = 2025,}";
        fs::write(dir.join("library.bib"), format!("% local\n{raw}\n")).unwrap();
        fs::write(dir.join("bad.bib"), b"\xff").unwrap();
        fs::write(dir.join("private.txt"), "not a bibliography").unwrap();
        fs::create_dir(dir.join("child")).unwrap();
        fs::write(dir.join("child/nested.bib"), "not selected").unwrap();
        let library = LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::Folder, dir.clone()).unwrap()).unwrap();
        assert_eq!(library.names(), ["bad.bib", "library.bib"]);
        let preview = library.preview("library.bib").unwrap();
        assert_eq!(preview.raw_entry("Vi2025"), Some(raw));
        assert_eq!(preview.entries().len(), 1);
        for name in ["foo.bib:stream.bib", "CON.bib", "LPT¹.BIB", "a?.bib"] {
            assert!(!bib_name(name));
            assert!(LocalBibSelection::new(LocalBibKind::File, dir.join(name)).is_err());
        }
        assert!(!bib_name("a\\b.bib"));
        assert!(library.preview("../private.txt").is_err());
        assert!(library.preview("child/nested.bib").is_err());
        assert!(library.preview("bad.bib").is_err());
        assert_eq!(fs::read_to_string(dir.join("library.bib")).unwrap(), format!("% local\n{raw}\n"));
        let picked = LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::File, dir.join("library.bib")).unwrap()).unwrap();
        fs::rename(dir.join("library.bib"), dir.join("previous.bib")).unwrap();
        fs::write(dir.join("library.bib"), "@misc{changed,}").unwrap();
        assert!(picked.preview("library.bib").is_err());
        fs::write(dir.join("library.bib"), "@misc{a,} @misc{A,}").unwrap();
        assert!(library.preview("library.bib").is_err());
        fs::File::create(dir.join("library.bib")).unwrap().set_len(LOCAL_BIB_MAX_BYTES as u64 + 1).unwrap();
        assert!(library.preview("library.bib").is_err());
    }

    #[test]
    fn local_bib_pinned_folder_replacement_and_listing_limit_are_rejected() {
        let (_temp, base) = root();
        let dir = base.join("library");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("local.bib"), "@misc{a,}").unwrap();
        let library = LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::Folder, dir.clone()).unwrap()).unwrap();
        fs::rename(&dir, base.join("original")).unwrap();
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("local.bib"), "@misc{different,}").unwrap();
        assert!(library.preview("local.bib").is_err());
        let checked = Directory::open(&dir).unwrap();
        fs::write(dir.join("second.bib"), "@misc{b,}").unwrap();
        assert!(checked.local_bib_names(4096, 1).is_err());
        assert!(checked.local_bib_names(1, 256).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn local_bib_picker_refuses_symlink_parent_final_and_fifo() {
        let (_temp, base) = root();
        let (_outside, outside) = root();
        fs::write(outside.join("dummy.bib"), "@misc{outside,}").unwrap();
        fs::write(base.join("real.bib"), "@misc{inside,}").unwrap();
        std::os::unix::fs::symlink(outside.join("dummy.bib"), base.join("link.bib")).unwrap();
        std::os::unix::fs::symlink(&outside, base.join("alias")).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, base.join("pipe.bib"), rustix::fs::Mode::RUSR).unwrap();
        let library = LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::Folder, base.clone()).unwrap()).unwrap();
        assert_eq!(library.names(), ["real.bib"]);
        assert!(LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::Folder, base.join("alias")).unwrap()).is_err());
        for name in ["link.bib", "pipe.bib"] {
            assert!(LocalBibLibrary::open(LocalBibSelection::new(LocalBibKind::File, base.join(name)).unwrap()).is_err());
        }
        fs::remove_file(base.join("real.bib")).unwrap();
        std::os::unix::fs::symlink(outside.join("dummy.bib"), base.join("real.bib")).unwrap();
        assert!(library.preview("real.bib").is_err());
        assert_eq!(fs::read_to_string(outside.join("dummy.bib")).unwrap(), "@misc{outside,}");
    }

    #[test]
    fn local_bib_preference_roundtrips_metadata_without_opening_source_and_refuses_external_changes() {
        let (_temp, dir) = root();
        let path = dir.join("gone.bib");
        let choice = LocalBibSelection::new(LocalBibKind::File, path.clone()).unwrap();
        let mut prefs = LocalBibPreferences::open(&dir).unwrap();
        assert!(prefs.selection().is_none());
        // Metadata alone may describe a missing path. Loading it never reads or lists that path.
        prefs.save(Some(choice.clone())).unwrap();
        assert!(!path.exists());
        let mut reopened = LocalBibPreferences::open(&dir).unwrap();
        assert_eq!(reopened.selection(), Some(&choice));
        reopened.save(None).unwrap();
        assert!(LocalBibPreferences::open(&dir).unwrap().selection().is_none());
        assert!(prefs.save(None).is_err());
        fs::write(dir.join(PREFERENCE_NAME), r#"{"version":1}"#).unwrap();
        assert!(LocalBibPreferences::open(&dir).is_err());
        assert_eq!(fs::read_to_string(dir.join(PREFERENCE_NAME)).unwrap(), r#"{"version":1}"#);
        fs::write(dir.join(PREFERENCE_NAME), "{malformed").unwrap();
        assert!(LocalBibPreferences::open(&dir).is_err());
        assert_eq!(fs::read_to_string(dir.join(PREFERENCE_NAME)).unwrap(), "{malformed");
    }

    #[test]
    fn local_bib_preference_refuses_same_path_state_root_replacement_after_load() {
        let (_temp, base) = root();
        let state = base.join("state");
        fs::create_dir(&state).unwrap();
        let mut prefs = LocalBibPreferences::open(&state).unwrap();
        let choice = LocalBibSelection::new(LocalBibKind::Folder, base.join("library")).unwrap();
        prefs.save(Some(choice.clone())).unwrap();
        let expected = fs::read(state.join(PREFERENCE_NAME)).unwrap();
        let previous = base.join("previous-state");
        fs::rename(&state, &previous).unwrap();
        fs::create_dir(&state).unwrap();
        fs::write(state.join(PREFERENCE_NAME), &expected).unwrap();
        assert!(prefs.save(None).is_err());
        assert_eq!(prefs.selection(), Some(&choice));
        assert_eq!(fs::read(state.join(PREFERENCE_NAME)).unwrap(), expected);
        assert_eq!(fs::read(previous.join(PREFERENCE_NAME)).unwrap(), expected);
    }

    #[cfg(unix)]
    #[test]
    fn local_bib_preference_refuses_final_symlink_substitution_after_load() {
        let (_temp, dir) = root();
        let (_outside, outside) = root();
        let choice = LocalBibSelection::new(LocalBibKind::Folder, dir.join("library")).unwrap();
        let mut prefs = LocalBibPreferences::open(&dir).unwrap();
        prefs.save(Some(choice.clone())).unwrap();
        let file = dir.join(PREFERENCE_NAME);
        let target = outside.join("dummy.json");
        let expected = fs::read(&file).unwrap();
        fs::write(&target, &expected).unwrap();
        fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();
        assert!(prefs.save(None).is_err());
        assert_eq!(prefs.selection(), Some(&choice));
        assert!(fs::symlink_metadata(&file).unwrap().file_type().is_symlink());
        assert_eq!(fs::read(target).unwrap(), expected);
    }

    #[cfg(unix)]
    #[test]
    fn local_bib_preference_refuses_symlinks_and_fifo_without_writes() {
        let (_temp, dir) = root();
        let (_outside, outside) = root();
        let target = outside.join("dummy.json");
        fs::write(&target, "untouched").unwrap();
        let file = dir.join(PREFERENCE_NAME);
        std::os::unix::fs::symlink(&target, &file).unwrap();
        assert!(LocalBibPreferences::open(&dir).is_err());
        fs::remove_file(&file).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &file, rustix::fs::Mode::RUSR).unwrap();
        assert!(LocalBibPreferences::open(&dir).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "untouched");
        let alias = dir.join("alias");
        std::os::unix::fs::symlink(outside, &alias).unwrap();
        assert!(LocalBibPreferences::open(&alias).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn local_bib_duplicate_rejects_substituted_indexed_bibliography() {
        let (_temp, dir) = root();
        let (_outside, outside) = root();
        fs::write(dir.join("main.tex"), "source").unwrap();
        let bib = dir.join("refs.bib");
        let dummy = outside.join("dummy.bib");
        fs::write(&bib, "@misc{original,}").unwrap();
        fs::write(&dummy, "@misc{private,}").unwrap();
        let mut session = Session::new();
        session.open_project(&dir).unwrap();
        fs::remove_file(&bib).unwrap();
        std::os::unix::fs::symlink(&dummy, &bib).unwrap();
        assert_eq!(session.local_bib_duplicate("private"), LocalBibDuplicate::Unknown);
        fs::remove_file(&bib).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &bib, rustix::fs::Mode::RUSR).unwrap();
        assert_eq!(session.local_bib_duplicate("private"), LocalBibDuplicate::Unknown);
        assert_eq!(fs::read_to_string(dummy).unwrap(), "@misc{private,}");
    }

    #[test]
    fn local_bib_duplicate_does_not_infer_absence_from_pending_recovery() {
        let (_temp, dir) = root();
        let (_storage, storage) = root();
        fs::write(dir.join("main.tex"), "source").unwrap();
        let bib = dir.join("refs.bib");
        let original = "@misc{old,}";
        fs::write(&bib, original).unwrap();
        let mut first = Session::with_recovery(storage.join("recovery"));
        first.open_project(&dir).unwrap();
        first.open_file(&bib).unwrap();
        first.apply_transaction(vec![crate::BufferEdit { path: bib.clone(), before: original.into(), after: "@misc{new,}".into() }]).unwrap();
        first.checkpoint_recovery().unwrap();
        drop(first);
        let mut reopened = Session::with_recovery(storage.join("recovery"));
        reopened.open_project(&dir).unwrap();
        assert!(reopened.has_pending_draft(&bib));
        assert_eq!(reopened.local_bib_duplicate("old"), LocalBibDuplicate::Unknown);
        assert_eq!(reopened.local_bib_duplicate("new"), LocalBibDuplicate::Unknown);
        assert_eq!(fs::read_to_string(&bib).unwrap(), original);
        assert!(reopened.has_pending_draft(&bib));
    }

    #[test]
    fn local_bib_duplicate_uses_checked_live_buffers_and_fails_closed_on_stale_disk() {
        let (_temp, dir) = root();
        fs::write(dir.join("main.tex"), "source").unwrap();
        let bib = dir.join("refs.bib");
        fs::write(&bib, "@misc{Old, title = {Original}}").unwrap();
        let mut session = Session::new();
        session.open_project(&dir).unwrap();
        assert_eq!(session.local_bib_duplicate("old"), LocalBibDuplicate::Found);
        assert_eq!(session.local_bib_duplicate("new"), LocalBibDuplicate::NotFoundInIndexedFiles);
        session.open_file(&bib).unwrap();
        session
            .apply_transaction(vec![crate::BufferEdit {
                path: bib.clone(),
                before: "@misc{Old, title = {Original}}".into(),
                after: "@misc{New, title = {Live}}".into(),
            }])
            .unwrap();
        assert_eq!(session.local_bib_duplicate("new"), LocalBibDuplicate::Found);
        assert_eq!(session.local_bib_duplicate("old"), LocalBibDuplicate::NotFoundInIndexedFiles);
        fs::write(&bib, "@misc{external,}").unwrap();
        assert_eq!(session.local_bib_duplicate("new"), LocalBibDuplicate::Unknown);
        assert_eq!(fs::read_to_string(&bib).unwrap(), "@misc{external,}");
        assert!(session.active_document().unwrap().dirty);
    }
}
