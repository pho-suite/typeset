//! Read-only PDF preview boundary: the current session's intended published PDF only.
//! Pin actual directory/file identities at selection, read bounded bytes on the caller's
//! worker, and recheck before accepting evidence. No creation, source traversal or writes.

use std::{
    fs::{File, Metadata},
    io::{self, Read},
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

use crate::{
    Session,
    history_io::{Directory, RootIdentity, same_regular_handle},
};

pub const PDF_PREVIEW_LIMIT: u64 = 256 * 1024 * 1024;

fn invalid() -> io::Error {
    io::Error::other("PDF file or project changed, or is not a checked regular file")
}

#[derive(PartialEq, Eq)]
struct Stamp {
    length: u64,
    modified: SystemTime,
    #[cfg(unix)]
    changed: (i64, i64),
}

impl Stamp {
    fn of(meta: &Metadata) -> io::Result<Self> {
        if !meta.is_file() || meta.len() > PDF_PREVIEW_LIMIT {
            return Err(io::Error::other("PDF must be a regular file no larger than 256 MiB"));
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt as _;
        Ok(Self {
            length: meta.len(),
            modified: meta.modified()?,
            #[cfg(unix)]
            changed: (meta.ctime(), meta.ctime_nsec()),
        })
    }
}

/// Holds actual identities (not just a pathname or a remembered inode). The
/// long-lived pins allow delete sharing on Windows; per-operation directories
/// retain guarded ancestors. The filename must remain the originally pinned
/// regular file. Concurrent in-place writes with undetectable metadata changes
/// are not filesystem snapshots; normal size/time/identity changes are refused.
pub struct PreviewFile {
    root: PathBuf,
    main: PathBuf,
    path: PathBuf,
    root_pin: File,
    parent_pin: RootIdentity,
    file: File,
    stamp: Stamp,
    source_permissions: std::fs::Permissions,
    session_built: bool,
}

impl PreviewFile {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn session_built(&self) -> bool {
        self.session_built
    }

    /// Permissions and alias checks use the actual pinned file descriptor,
    /// never a reopened source pathname at Save As.
    pub fn permissions(&self) -> io::Result<std::fs::Permissions> {
        let mut current = self.file.metadata()?.permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            current.set_mode(current.mode() & self.source_permissions.mode() & 0o777);
        }
        #[cfg(not(unix))]
        current.set_readonly(current.readonly() || self.source_permissions.readonly());
        Ok(current)
    }

    pub fn is_same_open_file(&self, other: &File) -> io::Result<bool> {
        same_regular_handle(&self.file, other)
    }

    fn parent(&self) -> io::Result<Directory> {
        let root = Directory::open(&self.root)?;
        root.verify_file_identity(&self.root_pin)?;
        let relative = self.path.strip_prefix(&self.root).map_err(|_| invalid())?;
        let parent = root.subdirectory(relative.parent().ok_or_else(invalid)?)?;
        parent.verify_identity(&self.parent_pin)?;
        Ok(parent)
    }

    fn checked_handle(&self) -> io::Result<File> {
        let parent = self.parent()?;
        let name = self.path.file_name().ok_or_else(invalid)?;
        parent.verify_regular_handle(name, &self.file)?;
        let current = parent.open_regular(name)?;
        // The returned handle itself, not only a prior checked name, must be the pin.
        if !same_regular_handle(&current, &self.file)? || Stamp::of(&current.metadata()?)? != self.stamp {
            return Err(invalid());
        }
        parent.verify_regular_handle(name, &current)?;
        Ok(current)
    }

    /// No byte reads. Recheck the selected name, actual file and root identity.
    pub fn verify(&self) -> io::Result<()> {
        self.checked_handle().map(|_| ())
    }

    /// Verify the pinned project/main independently of the artifact name.
    /// An already accepted same-project PDF may still be painted as *previous*
    /// while a replacement is loading. This check grants no file-read, export,
    /// SyncTeX, or current-artifact authority.
    pub fn verify_project_session(&self, session: &Session) -> io::Result<()> {
        let project = session.project().ok_or_else(invalid)?;
        if project.root() != self.root || project.main() != self.main {
            return Err(invalid());
        }
        let root = Directory::open(&self.root)?;
        root.verify_file_identity(&self.root_pin)?;
        root.verify_file_identity(session.review_root_pin.as_ref().ok_or_else(invalid)?)
    }

    /// Recheck session provenance as well as the current checked file. A
    /// previously rendered last-good file may be older than the current intended
    /// artifact; it still belongs to this same pinned project/main.
    pub fn verify_session(&self, session: &Session) -> io::Result<()> {
        if session.build_publication_unverified() {
            return Err(invalid());
        }
        self.verify_project_session(session)?;
        self.verify()?;
        if self.session_built {
            session.accepted_artifacts.as_ref().ok_or_else(invalid)?.verify_pdf_handle(session, &self.file)?;
        }
        Ok(())
    }

    /// A candidate must still be the intended artifact of this exact session,
    /// in addition to its pinned file and ancestors remaining current.
    pub fn verify_intended(&self, session: &Session) -> io::Result<()> {
        self.verify_session(session)?;
        let project = session.project().ok_or_else(invalid)?;
        let intended = match session.last_good_pdf() {
            Some(path) if self.session_built => path.to_owned(),
            _ if !self.session_built => pho_typeset_build::artifact_paths(project).map_err(io::Error::other)?.pdf_path,
            _ => return Err(invalid()),
        };
        if intended != self.path {
            return Err(invalid());
        }
        Ok(())
    }

    /// Call on a worker: one capped allocation and 64KiB chunks. Cancellation
    /// between chunks never publishes partial bytes, even if the file grew.
    pub fn read(&self, mut cancelled: impl FnMut() -> bool) -> io::Result<Option<Vec<u8>>> {
        if cancelled() {
            return Ok(None);
        }
        let mut file = self.checked_handle()?;
        let length = usize::try_from(self.stamp.length).map_err(|_| invalid())?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(length).map_err(io::Error::other)?;
        let mut chunk = [0u8; 64 * 1024];
        loop {
            if cancelled() {
                return Ok(None);
            }
            let read = file.read(&mut chunk)?;
            if read == 0 {
                break;
            }
            if read > length.saturating_sub(bytes.len()) {
                return Err(invalid());
            }
            bytes.extend_from_slice(&chunk[..read]);
        }
        if bytes.len() != length || Stamp::of(&file.metadata()?)? != self.stamp {
            return Err(invalid());
        }
        self.verify()?;
        Ok((!cancelled()).then_some(bytes))
    }
}

impl Session {
    /// Only the last-good published artifact or the current project's normal
    /// output path. No arbitrary PDF path, fallback to a different path on an
    /// unsafe output, or source-file scanning.
    pub fn pin_preview_pdf(&self) -> io::Result<Option<PreviewFile>> {
        self.pin_preview_pdf_inner(self.last_good_pdf().is_some())
    }

    /// Explicit disk reload, never a successful-build identity. Only the
    /// normal output of this checked project may be adopted as Unverified.
    pub fn pin_unverified_disk_preview_pdf(&self) -> io::Result<Option<PreviewFile>> {
        self.pin_preview_pdf_inner(false)
    }

    fn pin_preview_pdf_inner(&self, session_built: bool) -> io::Result<Option<PreviewFile>> {
        if self.build_publication_unverified() {
            return Err(invalid());
        }
        let Some(project) = self.project() else { return Ok(None) };
        let path = if session_built {
            self.last_good_pdf().ok_or_else(invalid)?.to_owned()
        } else {
            pho_typeset_build::artifact_paths(project).map_err(io::Error::other)?.pdf_path
        };
        let relative = path.strip_prefix(project.root()).map_err(|_| invalid())?;
        if relative.components().any(|component| !matches!(component, Component::Normal(_))) || path.extension() != Some(std::ffi::OsStr::new("pdf"))
        {
            return Err(invalid());
        }
        let root = Directory::open(project.root())?;
        let root_pin = self.review_root_pin.as_ref().ok_or_else(invalid)?.try_clone()?;
        root.verify_file_identity(&root_pin)?;
        let parent = match root.subdirectory(relative.parent().ok_or_else(invalid)?) {
            Ok(parent) => parent,
            Err(error) if !session_built && error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let file = match parent.open_regular(path.file_name().ok_or_else(invalid)?) {
            Ok(file) => file,
            Err(error) if !session_built && error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let metadata = file.metadata()?;
        let stamp = Stamp::of(&metadata)?;
        let result = PreviewFile {
            root: project.root().to_owned(),
            main: project.main().to_owned(),
            root_pin,
            parent_pin: parent.pin_identity()?,
            session_built,
            file,
            path,
            stamp,
            source_permissions: metadata.permissions(),
        };
        result.verify_session(self)?;
        Ok(Some(result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn project() -> (tempfile::TempDir, Session, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().canonicalize().unwrap();
        fs::write(directory.join("main.tex"), b"source").unwrap();
        let mut session = Session::new();
        session.open_project(&directory).unwrap();
        (root, session, directory.join("main.pdf"))
    }

    #[test]
    fn pdf_preview_missing_bounds_cancel_and_changed_sample() {
        let (_root, session, path) = project();
        assert!(session.pin_preview_pdf().unwrap().is_none());
        fs::create_dir(&path).unwrap();
        assert!(session.pin_preview_pdf().is_err());
        fs::remove_dir(&path).unwrap();
        File::create(&path).unwrap().set_len(PDF_PREVIEW_LIMIT + 1).unwrap();
        assert!(session.pin_preview_pdf().is_err());
        let bytes = vec![b'p'; 130 * 1024];
        fs::write(&path, &bytes).unwrap();
        let pin = session.pin_preview_pdf().unwrap().unwrap();
        assert_eq!(pin.read(|| false).unwrap().unwrap(), bytes);
        let mut calls = 0;
        assert!(
            pin.read(|| {
                calls += 1;
                calls >= 3
            })
            .unwrap()
            .is_none()
        );
        assert_eq!(calls, 3);
        fs::write(&path, b"replacement").unwrap();
        assert!(pin.read(|| false).is_err());
        assert!(pin.verify_intended(&session).is_err());
    }

    #[test]
    fn presenter_project_scope_is_not_current_file_authority() {
        let (root, session, path) = project();
        fs::write(&path, b"accepted A").unwrap();
        let pin = session.pin_preview_pdf().unwrap().unwrap();
        assert!(pin.verify_project_session(&session).is_ok());
        fs::write(&path, b"accepted B replacement").unwrap();
        // Same-project previous pixels are allowed, but this narrower scope
        // check cannot make the replaced file readable or current.
        assert!(pin.verify_project_session(&session).is_ok());
        assert!(pin.verify_session(&session).is_err());
        assert!(pin.read(|| false).is_err());
        assert!(pin.verify_intended(&session).is_err());

        let alternative = root.path().join("different.tex");
        fs::write(&alternative, b"another main").unwrap();
        let mut another_main = Session::new();
        another_main.open_project_with_main(root.path(), Some(&alternative)).unwrap();
        assert!(pin.verify_project_session(&another_main).is_err());

        let (_new_root, new_session, _) = project();
        assert!(pin.verify_project_session(&new_session).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn presenter_project_scope_refuses_same_name_replacement_root() {
        let base = tempfile::tempdir().unwrap();
        let base = base.path().canonicalize().unwrap();
        let root = base.join("project");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("main.tex"), b"source").unwrap();
        fs::write(root.join("main.pdf"), b"accepted").unwrap();
        let mut session = Session::new();
        session.open_project(&root).unwrap();
        let pin = session.pin_preview_pdf().unwrap().unwrap();
        fs::rename(&root, base.join("old-project")).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(root.join("main.tex"), b"source").unwrap();
        fs::write(root.join("main.pdf"), b"accepted").unwrap();
        assert!(pin.verify_project_session(&session).is_err());
        let mut replacement = Session::new();
        replacement.open_project(&root).unwrap();
        assert!(pin.verify_project_session(&replacement).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn pdf_preview_refuses_symlink_fifo_and_same_byte_file_replacement() {
        let (root, session, path) = project();
        let outside = tempfile::tempdir().unwrap();
        let dummy = outside.path().join("outside.pdf");
        fs::write(&dummy, b"dummy").unwrap();
        std::os::unix::fs::symlink(&dummy, &path).unwrap();
        assert!(session.pin_preview_pdf().is_err());
        fs::remove_file(&path).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &path, rustix::fs::Mode::RUSR).unwrap();
        assert!(session.pin_preview_pdf().is_err());
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"same").unwrap();
        let pin = session.pin_preview_pdf().unwrap().unwrap();
        fs::rename(&path, root.path().join("old.pdf")).unwrap();
        fs::write(&path, b"same").unwrap();
        assert!(pin.read(|| false).is_err());
        assert!(pin.verify().is_err());
        assert_eq!(fs::read(root.path().join("old.pdf")).unwrap(), b"same");
        assert_eq!(fs::read(&dummy).unwrap(), b"dummy");
        fs::remove_file(&path).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, &path, rustix::fs::Mode::RUSR).unwrap();
        assert!(pin.read(|| false).is_err(), "replaced named FIFO must not be read");
    }

    #[cfg(unix)]
    #[test]
    fn pdf_preview_rejects_root_and_output_parent_substitution() {
        let base = tempfile::tempdir().unwrap();
        let base = base.path().canonicalize().unwrap();
        let root = base.join("project");
        let parent = root.join("output");
        fs::create_dir_all(&parent).unwrap();
        fs::write(root.join("main.tex"), b"source").unwrap();
        fs::write(root.join("pho-typeset.toml"), "output_dir = \"output\"").unwrap();
        fs::write(parent.join("main.pdf"), b"same").unwrap();
        let mut session = Session::new();
        session.open_project(&root).unwrap();
        let pin = session.pin_preview_pdf().unwrap().unwrap();
        assert_eq!(pin.path(), parent.join("main.pdf"));
        fs::rename(&parent, root.join("old-output")).unwrap();
        fs::create_dir(&parent).unwrap();
        fs::write(parent.join("main.pdf"), b"same").unwrap();
        assert!(pin.read(|| false).is_err());
        let new_pin = session.pin_preview_pdf().unwrap().unwrap();
        fs::rename(&root, base.join("old-project")).unwrap();
        fs::create_dir_all(&parent).unwrap();
        fs::write(root.join("main.tex"), b"source").unwrap();
        fs::write(parent.join("main.pdf"), b"same").unwrap();
        assert!(new_pin.read(|| false).is_err());
        assert!(session.pin_preview_pdf().is_err());
        assert_eq!(fs::read(parent.join("main.pdf")).unwrap(), b"same");
    }
}
