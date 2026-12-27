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

/// Compare actual open regular handles using the existing platform identity.
pub(crate) fn same_regular_handle(a: &File, b: &File) -> io::Result<bool> {
    Ok(a.metadata()?.is_file() && b.metadata()?.is_file() && identity(a)? == identity(b)?)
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

#[cfg(target_os = "linux")]
fn copy_mount(file: &File) -> io::Result<u64> {
    use rustix::fs::{AtFlags, StatxFlags, statx};
    let stat = statx(file, "", AtFlags::EMPTY_PATH, StatxFlags::MNT_ID)?;
    if stat.stx_mask & StatxFlags::MNT_ID.bits() == 0 {
        return Err(io::Error::other("project copy cannot verify mount identity"));
    }
    Ok(stat.stx_mnt_id)
}

#[cfg(target_os = "linux")]
impl RootIdentity {
    pub(crate) fn copy_single_link(&self, mount: u64) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        let meta = self.0.metadata()?;
        if !meta.is_file() || meta.nlink() != 1 || copy_mount(&self.0)? != mount {
            return Err(io::Error::other("project copy refuses hardlinks or mounted files"));
        }
        Ok(())
    }

    pub(crate) fn copy_private_file(&self, owner: u32) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        let meta = self.0.metadata()?;
        if !meta.is_file() || meta.uid() != owner || meta.mode() & 0o7777 != 0o600 {
            return Err(io::Error::other("project copy requires a private owned regular file"));
        }
        Ok(())
    }
}

// Exact Visual asset reads reuse the held regular descriptor rather than
// reopening a path after selection. Linux's ctime and mount identity are
// part of the reviewed stamp, alongside the ordinary file metadata.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AssetFileStamp {
    pub(crate) size: u64,
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    mtime: i64,
    mtime_ns: i64,
    ctime: i64,
    ctime_ns: i64,
    mode: u32,
    uid: u32,
    gid: u32,
}

#[cfg(target_os = "linux")]
impl RootIdentity {
    pub(crate) fn asset_stamp(&self, mount: u64, limit: u64) -> io::Result<AssetFileStamp> {
        use std::os::unix::fs::MetadataExt;
        self.copy_single_link(mount)?;
        let meta = self.0.metadata()?;
        if meta.len() > limit || meta.nlink() != 1 || !meta.is_file() {
            return Err(io::Error::other("exact figure exceeds the input limit or is not a single-link regular file"));
        }
        Ok(AssetFileStamp {
            size: meta.len(),
            dev: meta.dev(),
            ino: meta.ino(),
            mtime: meta.mtime(),
            mtime_ns: meta.mtime_nsec(),
            ctime: meta.ctime(),
            ctime_ns: meta.ctime_nsec(),
            mode: meta.mode(),
            uid: meta.uid(),
            gid: meta.gid(),
        })
    }

    pub(crate) fn read_asset_at(
        &self,
        expected: AssetFileStamp,
        mount: u64,
        limit: u64,
        cancelled: &std::sync::atomic::AtomicBool,
    ) -> io::Result<Vec<u8>> {
        use std::{os::unix::fs::FileExt, sync::atomic::Ordering};
        if self.asset_stamp(mount, limit)? != expected || cancelled.load(Ordering::Relaxed) {
            return Err(invalid());
        }
        let mut bytes = Vec::with_capacity(expected.size as usize);
        let mut chunk = [0u8; 64 * 1024];
        while (bytes.len() as u64) < expected.size {
            if cancelled.load(Ordering::Relaxed) {
                return Err(invalid());
            }
            let count = (expected.size - bytes.len() as u64).min(chunk.len() as u64) as usize;
            let got = match self.0.read_at(&mut chunk[..count], bytes.len() as u64) {
                Ok(got) => got,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            if got == 0 {
                return Err(invalid());
            }
            bytes.extend_from_slice(&chunk[..got]);
        }
        if self.asset_stamp(mount, limit)? != expected || cancelled.load(Ordering::Relaxed) {
            return Err(invalid());
        }
        Ok(bytes)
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

    /// Create only missing, checked output directories beneath this already
    /// pinned root. Reopen each component without following links. A concurrent
    /// name appearing instead of our mkdir is not permission to use it.
    pub(crate) fn build_output_directory(&self, relative: &Path) -> io::Result<Self> {
        self.verify()?;
        let mut directory = self.try_clone()?;
        for component in relative.components() {
            let Component::Normal(name) = component else { return Err(invalid()) };
            let child = Path::new(name);
            match directory.subdirectory(child) {
                Ok(next) => directory = next,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    directory.require_absent(name)?;
                    #[cfg(unix)]
                    rustix::fs::mkdirat(&directory.handle, name, rustix::fs::Mode::from_bits_truncate(0o777))?;
                    #[cfg(windows)]
                    fs::create_dir(directory.checked_name(name)?)?;
                    #[cfg(not(any(unix, windows)))]
                    return Err(invalid());
                    directory.verify()?;
                    directory = directory.subdirectory(child)?;
                }
                Err(error) => return Err(error),
            }
        }
        self.verify()?;
        directory.verify()?;
        Ok(directory)
    }

    /// Move one already-checked staged build artifact between guarded
    /// directories. The caller verifies both actual file receipts before and
    /// after replacement. An existing-target rename is not a filesystem CAS.
    pub(crate) fn move_build_artifact(&self, source: &OsStr, destination: &Self, target: &OsStr, replace: bool) -> io::Result<()> {
        self.verify()?;
        destination.verify()?;
        let from = self.checked_name(source)?;
        let to = destination.checked_name(target)?;
        if !replace {
            destination.require_absent(target)?;
        }
        #[cfg(unix)]
        {
            let _ = (&from, &to);
            if replace {
                rustix::fs::renameat(&self.handle, source, &destination.handle, target)?;
            } else {
                #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
                rustix::fs::renameat_with(&self.handle, source, &destination.handle, target, rustix::fs::RenameFlags::NOREPLACE)?;
                #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
                return Err(io::Error::other("safe exclusive build publication is unsupported on this platform"));
            }
        }
        #[cfg(windows)]
        if replace {
            fs::rename(from, to)?;
        } else {
            renamore::rename_exclusive(&from, &to)?;
        }
        #[cfg(not(any(unix, windows)))]
        return Err(invalid());
        Ok(())
    }

    /// Remove an empty, already-verified owned build stage, never a tree.
    pub(crate) fn remove_empty_build_directory(&self, name: &OsStr) -> io::Result<()> {
        self.verify()?;
        let path = self.checked_name(name)?;
        #[cfg(unix)]
        {
            let _ = path;
            rustix::fs::unlinkat(&self.handle, name, rustix::fs::AtFlags::REMOVEDIR)?;
        }
        #[cfg(windows)]
        fs::remove_dir(path)?;
        #[cfg(not(any(unix, windows)))]
        return Err(invalid());
        Ok(())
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
        if !self.matches_identity(pin)? {
            return Err(io::Error::other("history project root was replaced; reopen the project before using history"));
        }
        Ok(())
    }

    /// Compare checked directory identities without mistaking an I/O failure
    /// for a non-match (used when refusing private-directory export aliases).
    pub(crate) fn matches_identity(&self, pin: &RootIdentity) -> io::Result<bool> {
        self.verify()?;
        Ok(identity(&pin.0)? == identity(&self.handle)?)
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

    pub(crate) fn open_regular(&self, name: &OsStr) -> io::Result<File> {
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

    /// Exact spelling check against the opened directory's actual entry
    /// names, never case-folding or accepting a canonical alias.
    #[cfg(target_os = "linux")]
    pub(crate) fn verify_asset_name(&self, name: &OsStr) -> io::Result<()> {
        use rustix::fs::Dir;
        use std::os::unix::ffi::OsStrExt;
        const MAX_ENTRIES: usize = 8192;
        let _ = self.checked_name(name)?;
        self.verify()?;
        for (index, entry) in Dir::read_from(&self.handle)?.enumerate() {
            if index >= MAX_ENTRIES {
                return Err(io::Error::other("exact figure directory exceeds its entry limit"));
            }
            if entry?.file_name().to_bytes() == name.as_bytes() {
                return self.verify();
            }
        }
        Err(invalid())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn pin_asset_regular(&self, name: &OsStr, limit: u64) -> io::Result<RootIdentity> {
        use rustix::fs::{AtFlags, FileType, statat};
        self.verify_asset_name(name)?;
        // Refuse obvious special entries before opening; open_regular still
        // uses NOFOLLOW/NONBLOCK and independently verifies the actual held
        // descriptor. No promise against a same-UID replacement in between.
        let meta = statat(&self.handle, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if FileType::from_raw_mode(meta.st_mode) != FileType::RegularFile
            || meta.st_nlink != 1
            || u64::try_from(meta.st_size).ok().is_none_or(|size| size > limit)
        {
            return Err(invalid());
        }
        self.pin_regular(name)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn verify_asset_pin(&self, name: &OsStr, pin: &RootIdentity, mount: u64, limit: u64, expected: AssetFileStamp) -> io::Result<()> {
        let named = self.pin_asset_regular(name, limit)?;
        // A bind of the same inode may still have another mount identity.
        // Both held and currently named descriptors must prove the stamp
        // and single-link/same-mount boundary before any read/publication.
        if !named.same(pin)? || named.asset_stamp(mount, limit)? != expected || pin.asset_stamp(mount, limit)? != expected {
            return Err(invalid());
        }
        self.verify()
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

    /// F01 only: a different spelling must resolve to the same actual checked
    /// directory entry, never merely a case-folded string or a different hardlink.
    /// This does not relax the exact-spelling policy of any other checked I/O.
    fn matches_scanned_alias(&self, actual: &OsStr, requested: &OsStr, held: &File, directory: bool) -> io::Result<bool> {
        self.verify()?;
        let actual_path = self.checked_name(actual)?;
        let requested_path = self.checked_name(requested)?;
        let held_identity = identity(held)?;
        let compare = || -> io::Result<bool> {
            if named_identity(&actual_path, directory)? != held_identity {
                return Err(invalid());
            }
            #[cfg(unix)]
            {
                use rustix::fs::{AtFlags, FileType, fstat, statat};
                let _ = &requested_path;
                let pinned = fstat(held)?;
                let actual = statat(&self.handle, actual, AtFlags::SYMLINK_NOFOLLOW)?;
                if actual.st_dev != pinned.st_dev || actual.st_ino != pinned.st_ino {
                    return Err(invalid());
                }
                let requested = match statat(&self.handle, requested, AtFlags::SYMLINK_NOFOLLOW) {
                    Ok(meta) => meta,
                    Err(rustix::io::Errno::NOENT) => return Ok(false),
                    Err(error) => return Err(error.into()),
                };
                let kind = if directory { FileType::Directory } else { FileType::RegularFile };
                if FileType::from_raw_mode(actual.st_mode) != kind || FileType::from_raw_mode(requested.st_mode) != kind {
                    return Err(invalid());
                }
                Ok(actual.st_dev == requested.st_dev && actual.st_ino == requested.st_ino)
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
                // Hold the actual scanned directory/regular handle throughout;
                // the alternate lookup is no-follow and does not read bytes.
                let opened = if directory {
                    open_directory(&requested_path, 1 | 2)
                } else {
                    fs::OpenOptions::new().read(true).custom_flags(0x0020_0000).open(&requested_path)
                };
                let other = match opened {
                    Ok(file) => file,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
                    Err(error) => return Err(error),
                };
                let meta = other.metadata()?;
                if (if directory { !meta.is_dir() } else { !meta.is_file() }) || meta.file_attributes() & 0x0400 != 0 {
                    return Err(invalid());
                }
                Ok(identity(&other)? == held_identity)
            }
            #[cfg(not(any(unix, windows)))]
            Err(invalid())
        };
        if !compare()? {
            return Ok(false);
        }

        // A case-sensitive filesystem can contain separate case-variant
        // hardlink names with the same inode. Likewise an exact requested
        // entry may have appeared after the source scan. Do not conflate
        // either with an alias of the scanned spelling. Only this rare
        // alias path needs a second, bounded, direct name enumeration.
        const MAX_ALIAS_ENTRIES: usize = 4000;
        let mut visited = 0;
        let mut actual_listed = false;
        let mut requested_listed = false;
        let mut observe = |name: &OsStr| -> io::Result<()> {
            if name == OsStr::new(".") || name == OsStr::new("..") {
                return Ok(());
            }
            visited += 1;
            if visited > MAX_ALIAS_ENTRIES {
                return Err(io::Error::other("PDF source spelling verification exceeds its listing limit"));
            }
            actual_listed |= name == actual;
            requested_listed |= name == requested;
            Ok(())
        };
        #[cfg(unix)]
        {
            use rustix::fs::Dir;
            use std::os::unix::ffi::OsStrExt;
            for entry in Dir::read_from(&self.handle)? {
                observe(OsStr::from_bytes(entry?.file_name().to_bytes()))?;
            }
        }
        #[cfg(windows)]
        for entry in fs::read_dir(&self.path)? {
            observe(&entry?.file_name())?;
        }
        #[cfg(not(any(unix, windows)))]
        return Err(invalid());
        if !actual_listed || !compare()? {
            return Err(invalid());
        }
        self.verify()?;
        Ok(!requested_listed)
    }

    /// Verify a case-variant lookup against the same regular file held for
    /// the actual F01 scan/sample. Do not read the alternate path.
    pub(crate) fn matches_regular_spelling(&self, actual: &OsStr, requested: &OsStr, held: &File) -> io::Result<bool> {
        if actual == requested {
            self.verify_regular_handle(actual, held)?;
            return Ok(true);
        }
        self.matches_scanned_alias(actual, requested, held, false)
    }

    /// Compare a requested relative path with an already-scanned spelling,
    /// descending only by checked actual directory entries. Case similarity
    /// is filtered by the caller; filesystem identity is the authority.
    pub(crate) fn matches_scanned_regular_spelling(&self, actual: &Path, requested: &Path) -> io::Result<bool> {
        let mut actual_parts = actual.components().peekable();
        let mut requested_parts = requested.components().peekable();
        let mut dir = self.try_clone()?;
        loop {
            let (Some(Component::Normal(actual)), Some(Component::Normal(requested))) = (actual_parts.next(), requested_parts.next()) else {
                return Err(invalid());
            };
            match (actual_parts.peek().is_none(), requested_parts.peek().is_none()) {
                (true, true) => {
                    let held = dir.open_regular(actual)?;
                    return dir.matches_regular_spelling(actual, requested, &held);
                }
                (false, false) => {
                    let next = dir.subdirectory(Path::new(actual))?;
                    if actual != requested && !dir.matches_scanned_alias(actual, requested, &next.handle, true)? {
                        return Ok(false);
                    }
                    dir = next;
                }
                _ => return Err(invalid()),
            }
        }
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

    // FP3a, Linux only: keep all copy traversal and creation relative to
    // already verified directory descriptors. No delete/overwrite fallback.
    #[cfg(target_os = "linux")]
    pub(crate) fn copy_entries(&self, limit: usize) -> io::Result<Vec<(String, rustix::fs::FileType)>> {
        use rustix::fs::{AtFlags, Dir, FileType, statat};
        use std::os::unix::ffi::OsStrExt;
        self.verify()?;
        let mut entries = Vec::new();
        for entry in Dir::read_from(&self.handle)? {
            let entry = entry?;
            let bytes = entry.file_name().to_bytes();
            if matches!(bytes, b"." | b"..") {
                continue;
            }
            if entries.len() >= limit {
                return Err(io::Error::other("project copy exceeds the entry limit"));
            }
            let name = std::str::from_utf8(bytes).map_err(|_| invalid())?;
            let metadata = statat(&self.handle, OsStr::from_bytes(bytes), AtFlags::SYMLINK_NOFOLLOW)?;
            entries.push((name.to_owned(), FileType::from_raw_mode(metadata.st_mode)));
        }
        self.verify()?;
        entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        Ok(entries)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn copy_directory_identity(&self) -> io::Result<(u64, u64, u64)> {
        self.verify()?;
        let (dev, inode) = identity(&self.handle)?;
        Ok((dev, inode, copy_mount(&self.handle)?))
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn copy_owned_parent(&self, owner: u32) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        self.verify()?;
        let meta = self.handle.metadata()?;
        if meta.uid() != owner || meta.mode() & 0o700 != 0o700 || meta.mode() & 0o022 != 0 {
            return Err(io::Error::other("choose a folder you own without group or world write access"));
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn copy_private_directory(&self, owner: u32) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        self.verify()?;
        let meta = self.handle.metadata()?;
        if meta.uid() != owner || meta.mode() & 0o7777 != 0o700 {
            return Err(io::Error::other("project copy staging directory is not private and owned"));
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn copy_mkdir(&self, name: &OsStr, owner: u32) -> io::Result<Self> {
        use rustix::fs::{Mode, mkdirat};
        self.copy_owned_parent(owner)?;
        self.require_absent(name)?;
        mkdirat(&self.handle, name, Mode::RUSR | Mode::WUSR | Mode::XUSR)?;
        let dir = self.subdirectory(Path::new(name))?;
        dir.copy_private_directory(owner)?;
        if copy_mount(&dir.handle)? != copy_mount(&self.handle)? || !dir.copy_entries(1)?.is_empty() {
            return Err(invalid());
        }
        self.sync()?;
        Ok(dir)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn copy_create_file(&self, name: &OsStr, bytes: &[u8], owner: u32) -> io::Result<()> {
        use rustix::fs::{Mode, OFlags, openat};
        use std::io::Write as _;
        let _ = self.checked_name(name)?;
        self.copy_private_directory(owner)?;
        let mut file = File::from(openat(
            &self.handle,
            name,
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )?);
        let guard = RootIdentity(file.try_clone()?);
        self.verify_regular_handle(name, &file)?;
        guard.copy_single_link(copy_mount(&self.handle)?)?;
        guard.copy_private_file(owner)?;
        self.copy_private_directory(owner)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        self.verify_regular_handle(name, &file)?;
        guard.copy_single_link(copy_mount(&self.handle)?)?;
        guard.copy_private_file(owner)?;
        self.copy_private_directory(owner)?;
        self.sync()
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn copy_publish_directory(&self, stage: &OsStr, target: &OsStr, pin: &RootIdentity, owner: u32) -> io::Result<()> {
        self.copy_publish_directory_inner(stage, target, pin, owner, || Ok(()), || Ok(()))
    }

    #[cfg(target_os = "linux")]
    fn copy_publish_directory_inner(
        &self,
        stage: &OsStr,
        target: &OsStr,
        pin: &RootIdentity,
        owner: u32,
        before_recheck: impl FnOnce() -> io::Result<()>,
        after_recheck: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        use rustix::fs::{RenameFlags, renameat_with};
        self.copy_owned_parent(owner)?;
        let staged = self.subdirectory(Path::new(stage))?;
        staged.verify_identity(pin)?;
        staged.copy_private_directory(owner)?;
        self.require_absent(target)?;
        before_recheck()?;
        self.copy_owned_parent(owner)?;
        self.require_absent(target)?;
        staged.verify_identity(pin)?;
        staged.copy_private_directory(owner)?;
        // NOREPLACE protects the target, not the source name. The retained
        // descriptor is checked immediately before the rename and after it;
        // same-UID final-name substitution can still race the system call.
        after_recheck()?;
        renameat_with(&self.handle, stage, &self.handle, target, RenameFlags::NOREPLACE)?;
        self.sync()?;
        let published = self.subdirectory(Path::new(target))?;
        published.verify_identity(pin)?;
        published.copy_private_directory(owner)?;
        self.copy_owned_parent(owner)
    }

    /// Refuse any existing directory entry without opening its contents.
    /// In particular a dangling symlink is NOT an absent destination.
    pub(crate) fn require_absent(&self, name: &OsStr) -> io::Result<()> {
        self.verify()?;
        let path = self.checked_name(name)?;
        #[cfg(unix)]
        let entry = {
            let _ = path;
            rustix::fs::statat(&self.handle, name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW).map(|_| ()).map_err(io::Error::from)
        };
        #[cfg(windows)]
        let entry = fs::symlink_metadata(path).map(|_| ());
        #[cfg(not(any(unix, windows)))]
        let entry: io::Result<()> = Err(invalid());
        match entry {
            Err(error) if error.kind() == io::ErrorKind::NotFound => self.verify(),
            Ok(()) => Err(io::Error::new(io::ErrorKind::AlreadyExists, "chosen destination already exists")),
            Err(error) => Err(error),
        }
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

    /// External export is explicitly confirmed and its receipt already verified.
    /// A noncooperating process can replace a stage name even in this pinned
    /// directory. Never let Drop unlink that name; report the candidate path
    /// to the caller instead on a failure. Do not change History's staging.
    pub(crate) fn stage_external(&self) -> io::Result<Stage> {
        #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple", windows))]
        {
            let mut stage = self.stage()?;
            stage.cleanup = false;
            Ok(stage)
        }
        #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple", windows)))]
        Err(io::Error::other("safe exclusive export rename is unsupported on this platform"))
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

    pub(crate) fn stage_path(&self) -> PathBuf {
        self.dir.path.join(&self.name)
    }

    /// Explicit new export only: atomically rename with NOREPLACE, never link
    /// followed by a separate removal of the old name. Verify the actual
    /// staged file through a retained pin before and after publication.
    /// An uncertain source-name substitution is not permission to remove a
    /// stage or final name (both may now belong to another process).
    pub(crate) fn publish_new_verified(self, target: &OsStr, desired: &[u8], limit: u64) -> io::Result<()> {
        self.publish_new_verified_inner(target, desired, limit, |_, _| Ok(()), |_, _| Ok(()))
    }

    fn publish_new_verified_inner(
        mut self,
        target: &OsStr,
        desired: &[u8],
        limit: u64,
        before_rename: impl FnOnce(&Path, &Path) -> io::Result<()>,
        after_rename: impl FnOnce(&Path, &Path) -> io::Result<()>,
    ) -> io::Result<()> {
        // Disarm even if a caller passed an ordinary stage. Never unlink a
        // name on a failed or uncertain external publication.
        self.cleanup = false;
        self.file.sync_all()?;
        let pin = RootIdentity(self.file.try_clone()?);
        let directory = self.dir.try_clone()?;
        if directory.read_pinned(&self.name, limit, Some(&pin))?.bytes != desired {
            return Err(invalid());
        }
        let stage_path = self.stage_path();
        let target_path = directory.checked_name(target)?;
        directory.require_absent(target)?;
        // Test seams exercise the two exact name races; production passes no-ops.
        before_rename(&stage_path, &target_path)?;
        #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
        rustix::fs::renameat_with(&directory.handle, &self.name, &directory.handle, target, rustix::fs::RenameFlags::NOREPLACE)?;
        #[cfg(windows)]
        renamore::rename_exclusive(&stage_path, &target_path)?;
        #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple", windows)))]
        return Err(io::Error::other("safe exclusive export rename is unsupported on this platform"));
        // Even if another entry now occupies the OLD name, never remove it.
        after_rename(&stage_path, &target_path)?;
        directory.sync()?;
        directory.verify()?;
        if directory.read_pinned(target, limit, Some(&pin))?.bytes != desired {
            return Err(invalid());
        }
        directory.verify()
    }

    fn staged_at(&self, name: &OsStr, desired: &[u8], permissions: &fs::Permissions, limit: u64) -> io::Result<bool> {
        let current = self.dir.read(name, limit)?;
        Ok(current.identity == identity(&self.file)? && current.bytes == desired && same_permissions(&current.permissions, permissions))
    }

    pub(crate) fn replace(self, target: &OsStr, before: CheckedFile, desired: &[u8], limit: u64) -> io::Result<Commit> {
        self.replace_tracked(target, before, desired, limit, &mut false)
    }

    /// Source writes can retire pending build authority even on a failed or rolled-back
    /// replacement attempt. Prechecks and unsupported paths with no syscall do not mark it.
    pub(crate) fn replace_tracked(
        mut self,
        target: &OsStr,
        before: CheckedFile,
        desired: &[u8],
        limit: u64,
        attempted: &mut bool,
    ) -> io::Result<Commit> {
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
            use rustix::path::Arg as _;
            let stage_name = self.name.as_cow_c_str()?;
            let target_name = target.as_cow_c_str()?;
            *attempted = true;
            match renameat_with(&self.dir.handle, stage_name.as_ref(), &self.dir.handle, target_name.as_ref(), RenameFlags::EXCHANGE) {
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
        {
            use rustix::path::Arg as _;
            let stage_name = self.name.as_cow_c_str()?;
            let target_name = target.as_cow_c_str()?;
            *attempted = true;
            rustix::fs::renameat(&self.dir.handle, stage_name.as_ref(), &self.dir.handle, target_name.as_ref())?;
        }
        #[cfg(windows)]
        {
            let stage = self.dir.checked_name(&self.name)?;
            let target = self.dir.checked_name(target)?;
            *attempted = true;
            fs::rename(stage, target)?;
        }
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

    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    #[test]
    fn review_exchange_export_stage_post_rename_occupant_is_never_unlinked() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap();
        let directory = Directory::open(&path).unwrap();
        let mut stage = directory.stage_external().unwrap();
        let candidate = stage.stage_path();
        stage.file.write_all(b"exact").unwrap();
        let target = path.join("packet.json");
        stage
            .publish_new_verified_inner(
                OsStr::new("packet.json"),
                b"exact",
                32,
                |_, _| Ok(()),
                |old, new| {
                    assert_eq!(old, candidate);
                    assert_eq!(new, target);
                    assert_eq!(fs::read(new)?, b"exact");
                    // Reuse the old stage name after publication. The former
                    // link/unlink sequence could remove this unrelated entry.
                    fs::write(old, b"unrelated")
                },
            )
            .unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"exact");
        assert_eq!(fs::read(&candidate).unwrap(), b"unrelated");
    }

    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    #[test]
    fn review_exchange_export_stage_post_check_substitution_is_uncertain_and_retained() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap();
        let directory = Directory::open(&path).unwrap();
        let mut stage = directory.stage_external().unwrap();
        let held = path.join("moved-stage");
        stage.file.write_all(b"exact").unwrap();
        let target = path.join("packet.json");
        let result = stage.publish_new_verified_inner(
            OsStr::new("packet.json"),
            b"exact",
            32,
            |old, _| {
                fs::rename(old, &held)?;
                fs::write(old, b"replacement")
            },
            |_, _| Ok(()),
        );
        // A noncooperating process can still swap the source name after
        // checking. Pinned readback must refuse success, and never delete the
        // unknown final name or the real original stage elsewhere.
        assert!(result.is_err());
        assert_eq!(fs::read(&held).unwrap(), b"exact");
        assert_eq!(fs::read(&target).unwrap(), b"replacement");
    }

    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    #[test]
    fn review_exchange_export_stage_atomic_noreplace_and_disarmed_drop_keep_existing_names() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap();
        let directory = Directory::open(&path).unwrap();
        let mut stage = directory.stage_external().unwrap();
        let candidate = stage.stage_path();
        stage.file.write_all(b"exact").unwrap();
        let target = path.join("packet.json");
        let result = stage.publish_new_verified_inner(
            OsStr::new("packet.json"),
            b"exact",
            32,
            |_, new| fs::write(new, b"competitor"),
            |_, _| panic!("exclusive rename must not overwrite a new occupant"),
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target).unwrap(), b"competitor");
        assert_eq!(fs::read(&candidate).unwrap(), b"exact");
        // No destructive stage-name cleanup even when abandoned before a
        // publication attempt and the candidate name is reused.
        let stage = directory.stage_external().unwrap();
        let second = stage.stage_path();
        let moved = path.join("another-moved-stage");
        fs::rename(&second, &moved).unwrap();
        fs::write(&second, b"unrelated").unwrap();
        drop(stage);
        assert_eq!(fs::read(&second).unwrap(), b"unrelated");
        assert!(moved.exists());
    }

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

    #[cfg(any(unix, windows))]
    #[test]
    fn history_stage_tracked_attempt_stays_false_before_replacement_and_sticky_after_it() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let path = root.join("main.tex");
        fs::write(&path, "original").unwrap();
        let dir = Directory::open(&root).unwrap();
        let name = OsStr::new("main.tex");
        let mut attempted = false;
        let before = dir.read(name, 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"replacement").unwrap();
        stage.file.set_permissions(before.permissions.clone()).unwrap();
        fs::write(&path, "external edit").unwrap();
        assert!(stage.replace_tracked(name, before, b"replacement", 1024, &mut attempted).is_err());
        assert!(!attempted);
        assert_eq!(fs::read_to_string(&path).unwrap(), "external edit");

        let before = dir.read(name, 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"replacement").unwrap();
        stage.file.set_permissions(before.permissions.clone()).unwrap();
        let commit = stage.replace_tracked(name, before, b"replacement", 1024, &mut attempted).unwrap();
        assert!(attempted && commit.committed && commit.warning.is_none());
        assert_eq!(fs::read_to_string(&path).unwrap(), "replacement");

        // A later precheck failure must not erase an earlier source attempt.
        let before = dir.read(name, 1024).unwrap();
        let mut stage = dir.stage().unwrap();
        stage.file.write_all(b"mismatched").unwrap();
        stage.file.set_permissions(before.permissions.clone()).unwrap();
        assert!(stage.replace_tracked(name, before, b"replacement", 1024, &mut attempted).is_err());
        assert!(attempted);
        assert_eq!(fs::read_to_string(&path).unwrap(), "replacement");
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

#[cfg(all(test, target_os = "linux"))]
mod project_copy_publication_tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    #[test]
    fn project_copy_noreplace_rejects_directory_created_after_final_absence_check() {
        for nonempty in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().canonicalize().unwrap();
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
            let owner = fs::metadata(&root).unwrap().uid();
            let parent = Directory::open(&root).unwrap();
            let stage = parent.copy_mkdir(OsStr::new("stage"), owner).unwrap();
            stage.copy_create_file(OsStr::new("main.tex"), b"verified", owner).unwrap();
            let pin = stage.pin_identity().unwrap();
            let error = parent
                .copy_publish_directory_inner(
                    OsStr::new("stage"),
                    OsStr::new("copy"),
                    &pin,
                    owner,
                    || Ok(()),
                    || {
                        fs::create_dir(root.join("copy"))?;
                        if nonempty {
                            fs::write(root.join("copy/user.txt"), b"keep")?;
                        }
                        Ok(())
                    },
                )
                .unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
            if nonempty {
                assert_eq!(fs::read(root.join("copy/user.txt")).unwrap(), b"keep");
            } else {
                assert_eq!(fs::read_dir(root.join("copy")).unwrap().count(), 0);
            }
            assert_eq!(fs::read(root.join("stage/main.tex")).unwrap(), b"verified");
        }
    }

    #[test]
    fn project_copy_rechecks_stage_identity_and_mode_before_noreplace() {
        for replace in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().canonicalize().unwrap();
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
            let owner = fs::metadata(&root).unwrap().uid();
            let parent = Directory::open(&root).unwrap();
            let stage = parent.copy_mkdir(OsStr::new("stage"), owner).unwrap();
            stage.copy_create_file(OsStr::new("main.tex"), b"verified", owner).unwrap();
            let pin = stage.pin_identity().unwrap();
            let result = parent.copy_publish_directory_inner(
                OsStr::new("stage"),
                OsStr::new("copy"),
                &pin,
                owner,
                || {
                    if replace {
                        fs::rename(root.join("stage"), root.join("original"))?;
                        fs::create_dir(root.join("stage"))?;
                        fs::set_permissions(root.join("stage"), fs::Permissions::from_mode(0o700))?;
                        fs::write(root.join("stage/foreign"), b"keep")?;
                    } else {
                        fs::set_permissions(root.join("stage"), fs::Permissions::from_mode(0o755))?;
                    }
                    Ok(())
                },
                || Ok(()),
            );
            assert!(result.is_err());
            assert!(!root.join("copy").exists());
            if replace {
                assert_eq!(fs::read(root.join("stage/foreign")).unwrap(), b"keep");
                assert_eq!(fs::read(root.join("original/main.tex")).unwrap(), b"verified");
            } else {
                assert_eq!(fs::read(root.join("stage/main.tex")).unwrap(), b"verified");
            }
        }
    }

    #[test]
    fn project_copy_private_writes_refuse_wrong_owner_or_writable_parent() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let owner = fs::metadata(&root).unwrap().uid();
        let parent = Directory::open(&root).unwrap();
        assert!(parent.copy_owned_parent(owner.wrapping_add(1)).is_err());
        fs::set_permissions(&root, fs::Permissions::from_mode(0o770)).unwrap();
        assert!(parent.copy_mkdir(OsStr::new("stage"), owner).is_err());
        assert!(!root.join("stage").exists());
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let stage = parent.copy_mkdir(OsStr::new("stage"), owner).unwrap();
        fs::set_permissions(root.join("stage"), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(stage.copy_create_file(OsStr::new("main.tex"), b"test", owner).is_err());
        assert!(!root.join("stage/main.tex").exists());
    }
}
