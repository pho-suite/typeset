//! Checked local History I/O. Source reads and writes never follow path components from a
//! snapshot. Unix staging/renaming stays relative to the opened directory; Windows retains
//! ancestor handles without delete sharing. No history operation creates a source directory.
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Read as _},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(unix)]
type Identity = (u64, u64);
#[cfg(windows)]
type Identity = same_file::Handle;
#[cfg(not(any(unix, windows)))]
type Identity = ();

fn invalid() -> io::Error {
    io::Error::other("history path is changed, a symlink, or not an expected regular file/directory")
}

fn identity(file: &File) -> io::Result<Identity> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata()?;
        Ok((meta.dev(), meta.ino()))
    }
    #[cfg(windows)]
    {
        same_file::Handle::from_file(file.try_clone()?)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        Err(invalid())
    }
}

fn same_permissions(a: &fs::Permissions, b: &fs::Permissions) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        a.mode() == b.mode()
    }
    #[cfg(not(unix))]
    {
        a.readonly() == b.readonly()
    }
}

fn named_identity(path: &Path, directory: bool) -> io::Result<Identity> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || if directory { !meta.is_dir() } else { !meta.is_file() } {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok((meta.dev(), meta.ino()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x0400 != 0 {
            return Err(invalid());
        }
        same_file::Handle::from_path(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err(invalid())
    }
}

#[cfg(windows)]
fn open_directory(path: &Path, share_mode: u32) -> io::Result<File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let file = fs::OpenOptions::new().read(true).share_mode(share_mode).custom_flags(0x0200_0000 | 0x0020_0000).open(path)?;
    let meta = file.metadata()?;
    if !meta.is_dir() || meta.file_attributes() & 0x0400 != 0 {
        return Err(invalid());
    }
    Ok(file)
}

/// Pin project identity for the lifetime of History without locking the directory name.
/// A Unix handle prevents inode reuse; Windows opens a separate share-delete handle.
pub(crate) struct RootIdentity(File);

impl RootIdentity {
    pub(crate) fn try_clone(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }

    pub(crate) fn same(&self, other: &Self) -> io::Result<bool> {
        Ok(identity(&self.0)? == identity(&other.0)?)
    }
}

#[cfg(all(test, unix))]
impl RootIdentity {
    /// Demonstrate that an unlinked synthetic file is still held by the actual
    /// descriptor rather than just a remembered device/inode pair.
    pub(crate) fn test_metadata(&self) -> io::Result<fs::Metadata> {
        self.0.metadata()
    }
}

pub(crate) struct Directory {
    path: PathBuf,
    handle: File,
    #[cfg(windows)]
    ancestors: Vec<File>,
}

impl Directory {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        if path.canonicalize().ok().as_deref() != Some(path) {
            return Err(invalid());
        }
        #[cfg(unix)]
        let directory = {
            use rustix::fs::{Mode, OFlags, open, openat};
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let mut parts = path.components();
            if parts.next() != Some(Component::RootDir) {
                return Err(invalid());
            }
            let mut handle = File::from(open("/", flags, Mode::empty())?);
            for part in parts {
                let Component::Normal(name) = part else { return Err(invalid()) };
                handle = File::from(openat(&handle, name, flags, Mode::empty())?);
            }
            Self { path: path.to_owned(), handle }
        };
        #[cfg(windows)]
        let directory = {
            let mut ancestors = Vec::new();
            for part in path.ancestors().collect::<Vec<_>>().into_iter().rev().filter(|ancestor| ancestor.is_absolute()) {
                ancestors.push(open_directory(part, 1 | 2)?);
            }
            let handle = ancestors.pop().ok_or_else(invalid)?;
            Self { path: path.to_owned(), handle, ancestors }
        };
        #[cfg(not(any(unix, windows)))]
        let directory: Self = return Err(invalid());
        directory.verify()?;
        Ok(directory)
    }

    /// Verify an opened directory against the session's already-pinned root descriptor.
    pub(crate) fn verify_file_identity(&self, pin: &File) -> io::Result<()> {
        self.verify()?;
        if !pin.metadata()?.is_dir() || identity(pin)? != identity(&self.handle)? {
            return Err(invalid());
        }
        Ok(())
    }

    /// Descend from the checked root handle. Unlike opening a parent by its full pathname,
    /// Unix traversal stays beneath the pinned directory even during ancestor substitution.
    pub(crate) fn subdirectory(&self, relative: &Path) -> io::Result<Self> {
        self.verify()?;
        let mut directory = self.try_clone()?;
        for part in relative.components() {
            let Component::Normal(name) = part else { return Err(invalid()) };
            let path = directory.path.join(name);
            #[cfg(unix)]
            {
                use rustix::fs::{Mode, OFlags, openat};
                directory.handle = File::from(openat(
                    &directory.handle,
                    name,
                    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                )?);
            }
            #[cfg(windows)]
            {
                let next = open_directory(&path, 1 | 2)?;
                directory.ancestors.push(directory.handle);
                directory.handle = next;
            }
            #[cfg(not(any(unix, windows)))]
            return Err(invalid());
            directory.path = path;
        }
        self.verify()?;
        directory.verify()?;
        Ok(directory)
    }

    pub(crate) fn pin_identity(&self) -> io::Result<RootIdentity> {
        self.verify()?;
        #[cfg(unix)]
        let pin = RootIdentity(self.handle.try_clone()?);
        #[cfg(windows)]
        let pin = RootIdentity(open_directory(&self.path, 1 | 2 | 4)?);
        #[cfg(not(any(unix, windows)))]
        let pin: RootIdentity = return Err(invalid());
        self.verify_identity(&pin)?;
        Ok(pin)
    }

    pub(crate) fn verify_identity(&self, pin: &RootIdentity) -> io::Result<()> {
        self.verify()?;
        if identity(&pin.0)? != identity(&self.handle)? {
            return Err(io::Error::other("history project root was replaced; reopen the project before using history"));
        }
        Ok(())
    }

    fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            path: self.path.clone(),
            handle: self.handle.try_clone()?,
            #[cfg(windows)]
            ancestors: self.ancestors.iter().map(File::try_clone).collect::<io::Result<_>>()?,
        })
    }

    pub(crate) fn verify(&self) -> io::Result<()> {
        if self.path.canonicalize().ok().as_deref() != Some(self.path.as_path()) || identity(&self.handle)? != named_identity(&self.path, true)? {
            return Err(invalid());
        }
        Ok(())
    }

    fn checked_name(&self, name: &OsStr) -> io::Result<PathBuf> {
        let mut parts = Path::new(name).components();
        if !matches!(parts.next(), Some(Component::Normal(part)) if part == name) || parts.next().is_some() {
            return Err(invalid());
        }
        Ok(self.path.join(name))
    }

    fn open_regular(&self, name: &OsStr) -> io::Result<File> {
        self.verify()?;
        let path = self.checked_name(name)?;
        #[cfg(unix)]
        let file = {
            use rustix::fs::{Mode, OFlags, openat};
            File::from(openat(&self.handle, name, OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?)
        };
        #[cfg(windows)]
        let file = {
            use std::os::windows::fs::OpenOptionsExt;
            fs::OpenOptions::new().read(true).custom_flags(0x0020_0000).open(&path)?
        };
        #[cfg(not(any(unix, windows)))]
        let file: File = return Err(invalid());
        if !file.metadata()?.is_file()
            || path.canonicalize().ok().as_deref() != Some(path.as_path())
            || identity(&file)? != named_identity(&path, false)?
        {
            return Err(invalid());
        }
        self.verify()?;
        Ok(file)
    }

    /// Direct, regular .bib names only. Enumerate the opened directory, not a recursively
    /// resolved pathname. Listing does not open or read any of the candidate files.
    pub(crate) fn local_bib_names(&self, max_visited: usize, max_bib: usize) -> io::Result<Vec<String>> {
        self.verify()?;
        let mut names = Vec::new();
        let mut add = |name: &OsStr, regular: bool| -> io::Result<()> {
            if !regular || !Path::new(name).extension().and_then(OsStr::to_str).is_some_and(|ext| ext.eq_ignore_ascii_case("bib")) {
                return Ok(());
            }
            let name = name.to_str().ok_or_else(invalid)?;
            if name.len() > 1024 || name.chars().any(char::is_control) || names.len() >= max_bib {
                return Err(io::Error::other("local bibliography directory exceeds its name or file limit"));
            }
            let _ = self.checked_name(OsStr::new(name))?;
            names.push(name.to_owned());
            Ok(())
        };
        #[cfg(unix)]
        {
            use rustix::fs::{AtFlags, Dir, FileType, statat};
            use std::os::unix::ffi::OsStrExt;
            for (index, entry) in Dir::read_from(&self.handle)?.enumerate() {
                if index >= max_visited {
                    return Err(io::Error::other("local bibliography directory exceeds its listing limit"));
                }
                let entry = entry?;
                let name = OsStr::from_bytes(entry.file_name().to_bytes());
                if !Path::new(name).extension().and_then(OsStr::to_str).is_some_and(|ext| ext.eq_ignore_ascii_case("bib")) {
                    continue;
                }
                let meta = statat(&self.handle, name, AtFlags::SYMLINK_NOFOLLOW)?;
                add(name, FileType::from_raw_mode(meta.st_mode) == FileType::RegularFile)?;
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            // Directory and ancestor no-delete-sharing guards remain live throughout.
            for (index, entry) in fs::read_dir(&self.path)?.enumerate() {
                if index >= max_visited {
                    return Err(io::Error::other("local bibliography directory exceeds its listing limit"));
                }
                let entry = entry?;
                let name = entry.file_name();
                if !Path::new(&name).extension().and_then(OsStr::to_str).is_some_and(|ext| ext.eq_ignore_ascii_case("bib")) {
                    continue;
                }
                let meta = fs::symlink_metadata(entry.path())?;
                add(&name, meta.is_file() && meta.file_attributes() & 0x0400 == 0)?;
            }
        }
        #[cfg(not(any(unix, windows)))]
        return Err(invalid());
        self.verify()?;
        names.sort_unstable();
        Ok(names)
    }

    pub(crate) fn pin_regular(&self, name: &OsStr) -> io::Result<RootIdentity> {
        Ok(RootIdentity(self.open_regular(name)?))
    }

    /// Compare an already-held regular-file handle with its checked current directory
    /// entry without reading its contents. Used to verify the cooperating recovery lock.
    pub(crate) fn verify_regular_handle(&self, name: &OsStr, expected: &File) -> io::Result<()> {
        let current = self.open_regular(name)?;
        if !expected.metadata()?.is_file() || identity(&current)? != identity(expected)? {
            return Err(invalid());
        }
        self.verify()
    }

    pub(crate) fn read(&self, name: &OsStr, limit: u64) -> io::Result<CheckedFile> {
        self.read_pinned(name, limit, None)
    }

    /// The optional selected-file identity is checked before any bytes are read.
    pub(crate) fn read_pinned(&self, name: &OsStr, limit: u64, pin: Option<&RootIdentity>) -> io::Result<CheckedFile> {
        let mut file = self.open_regular(name)?;
        if let Some(pin) = pin
            && identity(&pin.0)? != identity(&file)?
        {
            return Err(invalid());
        }
        let meta = file.metadata()?;
        if meta.len() > limit {
            return Err(io::Error::other("history file exceeds the size limit"));
        }
        let expected = identity(&file)?;
        let mut bytes = Vec::new();
        (&mut file).take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(io::Error::other("history file exceeds the size limit"));
        }
        self.verify()?;
        let after = file.metadata()?;
        if expected != named_identity(&self.checked_name(name)?, false)?
            || identity(&file)? != expected
            || meta.len() != after.len()
            || meta.modified().ok() != after.modified().ok()
            || !same_permissions(&meta.permissions(), &after.permissions())
            || bytes.len() as u64 != after.len()
        {
            return Err(invalid());
        }
        Ok(CheckedFile { bytes, identity: expected, permissions: meta.permissions() })
    }

    pub(crate) fn stage(&self) -> io::Result<Stage> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        self.verify()?;
        let dir = self.try_clone()?;
        loop {
            let name = OsString::from(format!(".pho-history-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            #[cfg(unix)]
            let opened = {
                use rustix::fs::{Mode, OFlags, openat};
                openat(
                    &self.handle,
                    &name,
                    OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::RUSR | Mode::WUSR,
                )
                .map(File::from)
                .map_err(io::Error::from)
            };
            #[cfg(windows)]
            let opened = fs::OpenOptions::new().read(true).write(true).create_new(true).open(self.path.join(&name));
            #[cfg(not(any(unix, windows)))]
            let opened: io::Result<File> = Err(invalid());
            match opened {
                Ok(file) => return Ok(Stage { dir, name, file, cleanup: true }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
    }

    // The file is flushed before publish. On Unix flush the name in its parent as well.
    fn sync(&self) -> io::Result<()> {
        #[cfg(unix)]
        self.handle.sync_all()?;
        Ok(())
    }

    pub(crate) fn remove(&self, name: &OsStr) -> io::Result<()> {
        #[cfg(unix)]
        return rustix::fs::unlinkat(&self.handle, name, rustix::fs::AtFlags::empty()).map_err(io::Error::from);
        #[cfg(windows)]
        return fs::remove_file(self.checked_name(name)?);
        #[cfg(not(any(unix, windows)))]
        Err(invalid())
    }
}

pub(crate) struct CheckedFile {
    pub bytes: Vec<u8>,
    identity: Identity,
    pub permissions: fs::Permissions,
}

impl CheckedFile {
    pub(crate) fn same_file(&self, other: &Self) -> bool {
        self.identity == other.identity
    }
    pub(crate) fn matches(&self, other: &Self) -> bool {
        self.same_file(other) && self.bytes == other.bytes && same_permissions(&self.permissions, &other.permissions)
    }
}

pub(crate) struct Stage {
    dir: Directory,
    name: OsString,
    pub file: File,
    cleanup: bool,
}

/// A rename that committed but could not verify/sync cleanly is reported, never hidden as a
/// pre-commit error. Uncertain writes are not used to overwrite open buffers.
pub(crate) struct Commit {
    pub committed: bool,
    pub warning: Option<String>,
}

impl Stage {
    fn verify(&self) -> io::Result<()> {
        self.dir.verify()?;
        if identity(&self.file)? != named_identity(&self.dir.checked_name(&self.name)?, false)? {
            return Err(invalid());
        }
        Ok(())
    }

    pub(crate) fn publish_new(mut self, target: &OsStr) -> io::Result<()> {
        self.file.sync_all()?;
        self.verify()?;
        let _ = self.dir.checked_name(target)?;
        #[cfg(unix)]
        {
            use rustix::fs::{AtFlags, linkat};
            linkat(&self.dir.handle, &self.name, &self.dir.handle, target, AtFlags::empty())?;
            self.dir.remove(&self.name)?;
        }
        #[cfg(windows)]
        renamore::rename_exclusive(&self.dir.path.join(&self.name), &self.dir.path.join(target))?;
        #[cfg(not(any(unix, windows)))]
        return Err(invalid());
        self.cleanup = false;
        self.dir.sync()?;
        self.dir.verify()
    }

    fn staged_at(&self, name: &OsStr, desired: &[u8], permissions: &fs::Permissions, limit: u64) -> io::Result<bool> {
        let current = self.dir.read(name, limit)?;
        Ok(current.identity == identity(&self.file)? && current.bytes == desired && same_permissions(&current.permissions, permissions))
    }

    pub(crate) fn replace(mut self, target: &OsStr, before: CheckedFile, desired: &[u8], limit: u64) -> io::Result<Commit> {
        self.file.sync_all()?;
        self.verify()?;
        if !self.staged_at(&self.name, desired, &before.permissions, limit)? {
            return Err(io::Error::other("history temporary source changed before restore"));
        }
        if !self.dir.read(target, limit)?.matches(&before) {
            return Err(io::Error::other("history target changed before restore; no replacement was made"));
        }
        #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
        {
            use rustix::fs::{RenameFlags, renameat_with};
            match renameat_with(&self.dir.handle, &self.name, &self.dir.handle, target, RenameFlags::EXCHANGE) {
                Ok(()) => {
                    // The old source now has the stage name. If it changed during the last
                    // check-to-swap window, put it back only while our stage still owns target.
                    let old = self.dir.read(&self.name, limit);
                    let old_matches = old.as_ref().is_ok_and(|old| old.matches(&before));
                    if old_matches && self.staged_at(target, desired, &before.permissions, limit).unwrap_or(false) {
                        self.cleanup = false;
                        let warning = self.dir.remove(&self.name).and_then(|()| self.dir.sync()).err().map(|error| error.to_string());
                        return Ok(Commit { committed: true, warning });
                    }
                    // Do not exchange a second time with an unknown/symlink/FIFO stage.
                    // Check both names again, and only claim rollback if it verified afterward.
                    if let Ok(old) = old
                        && self.staged_at(target, desired, &before.permissions, limit).unwrap_or(false)
                        && self.dir.read(&self.name, limit).is_ok_and(|again| again.matches(&old))
                        && renameat_with(&self.dir.handle, &self.name, &self.dir.handle, target, RenameFlags::EXCHANGE).is_ok()
                        && self.dir.read(target, limit).is_ok_and(|restored| restored.matches(&old))
                        && self.staged_at(&self.name, desired, &before.permissions, limit).unwrap_or(false)
                    {
                        return Err(io::Error::other("history target changed during replacement; the previous file was put back"));
                    }
                    self.cleanup = false; // The old source might be here; never discard it.
                    return Ok(Commit {
                        committed: self.staged_at(target, desired, &before.permissions, limit).unwrap_or(false),
                        warning: Some(format!(
                            "could not verify rollback; previous file may be retained at {}",
                            self.dir.path.join(&self.name).display()
                        )),
                    });
                }
                Err(error) => {
                    let error = io::Error::from(error);
                    if !matches!(error.kind(), io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput) {
                        return Err(error);
                    }
                }
            }
        }
        // Platforms without exchange: repeat the checked read immediately before replacement.
        self.verify()?;
        if !self.staged_at(&self.name, desired, &before.permissions, limit)? {
            return Err(io::Error::other("history temporary source changed before restore"));
        }
        if !self.dir.read(target, limit)?.matches(&before) {
            return Err(io::Error::other("history target changed before restore; no replacement was made"));
        }
        // Windows' ordinary replacement may refuse an open destination even with delete
        // sharing. Keep its stable identity through the final comparison, then release it
        // immediately before the non-exchange rename. There is no OS-level compare-and-swap.
        let permissions = before.permissions.clone();
        drop(before);
        #[cfg(unix)]
        rustix::fs::renameat(&self.dir.handle, &self.name, &self.dir.handle, target)?;
        #[cfg(windows)]
        fs::rename(self.dir.checked_name(&self.name)?, self.dir.checked_name(target)?)?;
        #[cfg(not(any(unix, windows)))]
        return Err(invalid());
        self.cleanup = false;
        let committed = self.staged_at(target, desired, &permissions, limit).unwrap_or(false);
        let warning = if committed {
            self.dir.sync().err().map(|error| error.to_string())
        } else {
            Some("history target changed immediately after replacement; its current bytes are uncertain".into())
        };
        Ok(Commit { committed, warning })
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if self.cleanup && self.verify().is_ok() {
            #[cfg(windows)]
            if let Ok(meta) = self.file.metadata()
                && meta.permissions().readonly()
            {
                let mut permissions = meta.permissions();
                permissions.set_readonly(false);
                // This is our checked temporary file, never the source.
                let _ = self.file.set_permissions(permissions);
            }
            let _ = self.dir.remove(&self.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    #[test]
    fn history_stage_refuses_changed_target_or_stage_before_replacement() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let path = root.join("main.tex");
        fs::write(&path, "original").unwrap();
        let dir = Directory::open(&root).unwrap();
        let name = OsStr::new("main.tex");
        let before = dir.read(name, 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"replacement").unwrap();
        stage.file.set_permissions(before.permissions.clone()).unwrap();
        fs::write(&path, "external edit").unwrap();
        assert!(stage.replace(name, before, b"replacement", 1024).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "external edit");
        let before = dir.read(name, 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"incorrect").unwrap();
        stage.file.set_permissions(before.permissions.clone()).unwrap();
        assert!(stage.replace(name, before, b"replacement", 1024).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "external edit");
    }

    #[cfg(unix)]
    #[test]
    fn history_stage_refuses_concurrent_permission_changes() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let path = root.join("main.tex");
        fs::write(&path, "original").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let dir = Directory::open(&root).unwrap();
        let name = OsStr::new("main.tex");
        let before = dir.read(name, 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"replacement").unwrap();
        stage.file.set_permissions(before.permissions.clone()).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(stage.replace(name, before, b"replacement", 1024).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        // A changed staging mode is also not permission to replace a restricted source.
        let before = dir.read(name, 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"replacement").unwrap();
        stage.file.set_permissions(fs::Permissions::from_mode(0o644)).unwrap();
        assert!(stage.replace(name, before, b"replacement", 1024).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn history_checked_directory_rejects_a_symlink_above_project_root() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let parent = root.join("parent");
        let project = parent.join("project");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("main.tex"), "project source").unwrap();
        let dir = Directory::open(&project).unwrap();
        let before = dir.read(OsStr::new("main.tex"), 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"restored").unwrap();
        stage.file.set_permissions(before.permissions.clone()).unwrap();
        let outside = root.join("outside");
        fs::create_dir_all(outside.join("project")).unwrap();
        fs::write(outside.join("project/main.tex"), "outside dummy").unwrap();
        fs::rename(&parent, root.join("old-parent")).unwrap();
        std::os::unix::fs::symlink(&outside, &parent).unwrap();
        assert!(Directory::open(&project).is_err());
        assert!(dir.read(OsStr::new("main.tex"), 1024).is_err());
        assert!(stage.replace(OsStr::new("main.tex"), before, b"restored", 1024).is_err());
        assert_eq!(fs::read_to_string(outside.join("project/main.tex")).unwrap(), "outside dummy");
        assert_eq!(fs::read_to_string(root.join("old-parent/project/main.tex")).unwrap(), "project source");
    }

    #[test]
    fn history_publish_never_overwrites_an_existing_entry() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let dir = Directory::open(&root).unwrap();
        fs::write(root.join("old.json"), "original").unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"collision").unwrap();
        assert!(stage.publish_new(OsStr::new("old.json")).is_err());
        assert_eq!(fs::read_to_string(root.join("old.json")).unwrap(), "original");
    }
}
