//! FP3a: explicit saved-source-only project copy. Linux NOREPLACE is required;
//! no archive roundtrip, delete, write to the original, or automatic open/build.
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use sha2::{Digest, Sha256};

use crate::{
    Session,
    history_io::{Directory, RootIdentity},
    review_exchange,
};

const MAX_ENTRIES: usize = 4_000;
const MAX_DEPTH: usize = 12;
const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_BYTES: u64 = 256 * 1024 * 1024;

fn invalid(message: &'static str) -> io::Error {
    io::Error::other(message)
}
fn cancelled(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) { Err(invalid("project copy cancelled")) } else { Ok(()) }
}
fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyFile {
    pub relative: String,
    pub bytes: u64,
    pub sha256: String,
}

type ProtectedRoot = (PathBuf, PathBuf, RootIdentity);

struct Item {
    info: CopyFile,
    pin: RootIdentity,
    hash: [u8; 32],
}
struct Walk {
    files: BTreeMap<String, Item>,
    excluded: BTreeSet<String>,
    total: u64,
    visited: usize,
    directories: BTreeMap<String, (u64, u64, u64)>,
    main_facts: BTreeMap<String, (bool, bool)>,
    config: pho_typeset_project::ProjectConfig,
    spellings: BTreeSet<String>,
    private_identities: BTreeSet<(u64, u64)>,
    stage_owner: Option<u32>,
}

impl Walk {
    fn new() -> Self {
        Self {
            files: BTreeMap::new(),
            excluded: BTreeSet::new(),
            total: 0,
            visited: 0,
            directories: BTreeMap::new(),
            main_facts: BTreeMap::new(),
            config: Default::default(),
            spellings: BTreeSet::new(),
            private_identities: BTreeSet::new(),
            stage_owner: None,
        }
    }
}

// A request captures session identity/state before handing read-only I/O to a
// worker. The confirmation owns a separate immutable plan, not user JSON.
pub struct CopyRequest {
    root: PathBuf,
    root_pin: fs::File,
    main: String,
    revision: u64,
    parent: PathBuf,
    name: String,
    private_roots: Vec<PathBuf>,
    opened: BTreeMap<String, [u8; 32]>,
}

pub struct CopyPlan {
    request: CopyRequest,
    parent_pin: RootIdentity,
    parent_mount: u64,
    owner_uid: u32,
    protected: Vec<ProtectedRoot>,
    files: Walk,
    claimed: AtomicBool,
}

impl CopyPlan {
    pub fn source(&self) -> &Path {
        &self.request.root
    }
    pub fn destination(&self) -> PathBuf {
        self.request.parent.join(&self.request.name)
    }
    pub fn main(&self) -> &str {
        &self.request.main
    }
    pub fn entries(&self) -> impl Iterator<Item = &CopyFile> {
        self.files.files.values().map(|item| &item.info)
    }
    pub fn excluded(&self) -> impl Iterator<Item = &str> {
        self.files.excluded.iter().map(String::as_str)
    }
    pub fn bytes(&self) -> u64 {
        self.files.total
    }
}

fn path_ok(path: &str) -> io::Result<()> {
    review_exchange::validate_path(path).map_err(io::Error::other)
}

fn canonical_local(path: &Path) -> io::Result<PathBuf> {
    if !path.is_absolute() || path.canonicalize()?.as_os_str() != path.as_os_str() {
        return Err(invalid("choose an existing canonical local folder without links"));
    }
    Ok(path.to_owned())
}

// A bind of a subtree can have the same device/inode as an existing
// project or private descendant without a matching named ancestor. Refuse
// sub-root mounts rather than treating a canonical pathname as proof.
fn mount_table_local(text: &str, mount: u64) -> io::Result<()> {
    let mut found = false;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next().and_then(|part| part.parse::<u64>().ok()) == Some(mount) {
            if found || parts.nth(2) != Some("/") {
                return Err(invalid("project copy refuses a mounted subtree alias"));
            }
            let filesystem = line.split_once(" - ").and_then(|(_, tail)| tail.split_whitespace().next());
            if !matches!(
                filesystem,
                Some("ext2" | "ext3" | "ext4" | "xfs" | "btrfs" | "f2fs" | "ntfs" | "ntfs3" | "exfat" | "vfat" | "msdos" | "tmpfs" | "ramfs" | "zfs")
            ) {
                return Err(invalid("project copy requires a supported local filesystem"));
            }
            found = true;
        }
    }
    if found { Ok(()) } else { Err(invalid("project copy cannot verify the selected folder mount")) }
}

pub(crate) fn whole_mount(directory: &Directory) -> io::Result<u64> {
    use std::io::Read as _;
    const MAX_TABLE: u64 = 4 * 1024 * 1024;
    let mount = directory.copy_directory_identity()?.2;
    let mut text = String::new();
    fs::File::open("/proc/self/mountinfo")?.take(MAX_TABLE + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_TABLE {
        return Err(invalid("mount inventory exceeds its limit"));
    }
    mount_table_local(&text, mount)?;
    directory.verify()?;
    Ok(mount)
}

fn process_uid() -> io::Result<u32> {
    use std::io::Read as _;
    const MAX_STATUS: u64 = 64 * 1024;
    let mut status = String::new();
    fs::File::open("/proc/self/status")?.take(MAX_STATUS + 1).read_to_string(&mut status)?;
    if status.len() as u64 > MAX_STATUS {
        return Err(invalid("cannot verify project copy owner"));
    }
    let mut ids =
        status.lines().find_map(|line| line.strip_prefix("Uid:")).ok_or_else(|| invalid("copy owner identity unavailable"))?.split_whitespace();
    let effective = ids.nth(1).and_then(|id| id.parse::<u32>().ok()).ok_or_else(|| invalid("copy owner identity unavailable"))?;
    let filesystem = ids.nth(1).and_then(|id| id.parse::<u32>().ok()).ok_or_else(|| invalid("copy filesystem owner identity unavailable"))?;
    if effective != filesystem {
        return Err(invalid("copy owner identity is ambiguous"));
    }
    Ok(effective)
}

pub(crate) fn identity_in_ancestors(pin: &RootIdentity, path: &Path) -> io::Result<bool> {
    for ancestor in path.ancestors() {
        if Directory::open(ancestor)?.matches_identity(pin)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

fn guard_destination(q: &CopyRequest, parent: &Directory, protected: &[ProtectedRoot], owner: u32) -> io::Result<()> {
    whole_mount(parent)?;
    parent.copy_owned_parent(owner)?;
    let destination = q.parent.join(&q.name);
    if overlap(&q.root, &destination) {
        return Err(invalid("copy destination overlaps the source project"));
    }
    let source = Directory::open(&q.root)?;
    source.verify_file_identity(&q.root_pin)?;
    whole_mount(&source)?;
    let source_pin = source.pin_identity()?;
    for (named, private, pin) in protected {
        if named.canonicalize()?.as_path() != private {
            return Err(invalid("private directory changed"));
        }
        Directory::open(private)?.verify_identity(pin)?;
        if overlap(private, &destination) || overlap(private, &q.root) {
            return Err(invalid("project copy must be outside private application state"));
        }
        if identity_in_ancestors(pin, &q.parent)? || identity_in_ancestors(pin, &q.root)? || identity_in_ancestors(&source_pin, private)? {
            return Err(invalid("project copy overlaps private application state"));
        }
    }
    if identity_in_ancestors(&source_pin, &q.parent)? {
        return Err(invalid("copy destination aliases the source project"));
    }
    parent.require_absent(OsStr::new(&q.name))
}

fn generated(name: &str, main: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let stem = Path::new(main).file_stem().and_then(OsStr::to_str).unwrap_or_default().to_ascii_lowercase();
    // Do not include a PDF sharing the selected main's stem, even in a
    // configured/nested output directory. Preview makes the exclusion visible.
    pho_typeset_project::is_build_artifact(&name) || name == format!("{stem}.pdf")
}

fn ignored(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    (name.starts_with('.') && name != ".latexmkrc")
        || matches!(lower.as_str(), "target" | "node_modules" | "_minted" | "recovery" | "history" | "workspaces")
}

fn permitted(relative: &str, name: &str) -> bool {
    if matches!(relative, "pho-typeset.toml" | ".latexmkrc") {
        return true;
    }
    let ext = Path::new(name).extension().and_then(OsStr::to_str).unwrap_or_default().to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "tex"
            | "ltx"
            | "typ"
            | "bib"
            | "cls"
            | "sty"
            | "def"
            | "clo"
            | "bst"
            | "bbx"
            | "cbx"
            | "png"
            | "jpg"
            | "jpeg"
            | "pdf"
            | "eps"
            | "svg"
            | "gif"
            | "bmp"
            | "tif"
            | "tiff"
            | "csv"
            | "tsv"
            | "txt"
            | "md"
            | "otf"
            | "ttf"
    )
}

fn relative_parent(root: &Directory, name: &str) -> io::Result<Directory> {
    let path = Path::new(name);
    root.subdirectory(path.parent().ok_or_else(|| invalid("invalid copy path"))?)
}

fn leaf(relative: &str) -> io::Result<&OsStr> {
    Path::new(relative).file_name().ok_or_else(|| invalid("invalid copy path"))
}

fn sample(dir: &Directory, name: &OsStr, pin: &RootIdentity, limit: u64) -> io::Result<Vec<u8>> {
    pin.copy_single_link(dir.copy_directory_identity()?.2)?;
    let read = dir.read_pinned(name, limit, Some(pin))?;
    pin.copy_single_link(dir.copy_directory_identity()?.2)?;
    Ok(read.bytes)
}

fn walk(dir: &Directory, prefix: &str, depth: usize, main: &str, root_mount: u64, state: &mut Walk, cancel: &AtomicBool) -> io::Result<()> {
    use rustix::fs::FileType;
    cancelled(cancel)?;
    if depth > MAX_DEPTH {
        return Err(invalid("project copy exceeds the depth limit"));
    }
    if let Some(owner) = state.stage_owner {
        dir.copy_private_directory(owner)?;
    }
    let id = dir.copy_directory_identity()?;
    if state.private_identities.contains(&(id.0, id.1)) || id.2 != root_mount || state.directories.values().any(|existing| *existing == id) {
        return Err(invalid("project copy refuses aliased or mounted subdirectories"));
    }
    state.directories.insert(prefix.to_owned(), id);
    for (name, kind) in dir.copy_entries(MAX_ENTRIES.saturating_sub(state.visited))? {
        cancelled(cancel)?;
        state.visited += 1;
        let relative = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        path_ok(&relative)?;
        if !state.spellings.insert(relative.to_lowercase()) {
            return Err(invalid("ambiguous project copy path spelling"));
        }
        if ignored(&name) || generated(&name, main) {
            state.excluded.insert(relative);
            continue;
        }
        match kind {
            FileType::Directory => {
                if name == ".latexmkrc" || relative == "pho-typeset.toml" {
                    return Err(invalid("invalid project configuration entry"));
                }
                walk(&dir.subdirectory(Path::new(&name))?, &relative, depth + 1, main, root_mount, state, cancel)?;
            }
            FileType::RegularFile if permitted(&relative, &name) => {
                let leaf = OsStr::new(&name);
                let pin = dir.pin_regular(leaf)?;
                if let Some(owner) = state.stage_owner {
                    pin.copy_private_file(owner)?;
                }
                let bytes = sample(dir, leaf, &pin, MAX_FILE.min(MAX_BYTES.saturating_sub(state.total)))?;
                if relative == "pho-typeset.toml" {
                    if bytes.len() as u64 > pho_typeset_project::MAX_FILE_BYTES {
                        return Err(invalid("project config exceeds its size limit"));
                    }
                    state.config =
                        pho_typeset_project::parse_config_text(Path::new("pho-typeset.toml"), std::str::from_utf8(&bytes).map_err(io::Error::other)?)
                            .map_err(io::Error::other)?;
                }
                if matches!(
                    pho_typeset_project::FileKind::from_path(Path::new(&relative)),
                    pho_typeset_project::FileKind::Tex | pho_typeset_project::FileKind::Typst
                ) {
                    state.main_facts.insert(relative.clone(), pho_typeset_project::copy_main_facts(&bytes));
                }
                let hash = digest(&bytes);
                state.total += bytes.len() as u64;
                let info = CopyFile { relative: relative.clone(), bytes: bytes.len() as u64, sha256: review_exchange::source_digest(&bytes) };
                state.files.insert(relative, Item { info, pin, hash });
            }
            FileType::RegularFile => {
                state.excluded.insert(relative);
            }
            _ => return Err(invalid("project copy refuses links or special entries")),
        }
    }
    dir.verify()
}

fn scan(root: &Directory, q: &CopyRequest, protected: &[ProtectedRoot], cancel: &AtomicBool) -> io::Result<Walk> {
    root.verify_file_identity(&q.root_pin)?;
    let mut covered = Walk::new();
    for (named, canonical, pin) in protected {
        if named.canonicalize()?.as_path() != canonical {
            return Err(invalid("private directory changed"));
        }
        let dir = Directory::open(canonical)?;
        dir.verify_identity(pin)?;
        let (dev, inode, _) = dir.copy_directory_identity()?;
        covered.private_identities.insert((dev, inode));
    }
    walk(root, "", 0, &q.main, root.copy_directory_identity()?.2, &mut covered, cancel)?;
    if !covered.files.contains_key(&q.main) {
        return Err(invalid("selected main is not a supported checked source"));
    }
    if pho_typeset_project::copy_main(&covered.config, &covered.main_facts).map_err(io::Error::other)? != q.main {
        return Err(invalid("saved copy would not reopen the same main document"));
    }
    for (relative, hash) in &q.opened {
        if covered.files.get(relative).is_none_or(|file| &file.hash != hash) {
            return Err(invalid("source or open document changed; close excluded tabs and reopen before copying"));
        }
    }
    Ok(covered)
}

fn same_scan(one: &Walk, other: &Walk) -> io::Result<()> {
    if one.excluded != other.excluded || one.directories != other.directories || one.files.keys().ne(other.files.keys()) {
        return Err(invalid("project copy inventory changed; preview again"));
    }
    for (name, original) in &one.files {
        let actual = other.files.get(name).ok_or_else(|| invalid("source disappeared"))?;
        if original.info != actual.info || !original.pin.same(&actual.pin)? {
            return Err(invalid("project copy source changed; preview again"));
        }
    }
    Ok(())
}

impl Session {
    fn copy_guard(&self) -> io::Result<()> {
        if self.project.is_none()
            || self.documents.iter().any(|doc| doc.dirty)
            || self.pending_recovery_count() != 0
            || self.has_pending_local_reference()
            || self.reference_cleanup_unverified_path().is_some()
            || self.recovery_warning_path().is_some()
            || (self.recovery_dir.is_some() && self.recovery.is_none())
            || self.job.is_some()
            || self.queued_build.is_some()
            || self.setup_job.is_some()
            || self.setup_stopping.is_some()
            || self.ai_job.is_some()
            || self.rewrite_job.is_some()
            || self.agent_job.is_some()
            || self.git_job.is_some()
            || self.forge_job.is_some()
        {
            return Err(invalid("finish active work and resolve unsaved changes or drafts before copying"));
        }
        Ok(())
    }

    pub fn can_copy_project(&self) -> bool {
        self.copy_guard().is_ok() && self.review_root_pin.is_some()
    }

    pub fn prepare_project_copy(&self, parent: &Path, name: &str, mut private_roots: Vec<PathBuf>) -> io::Result<CopyRequest> {
        self.copy_guard()?;
        path_ok(name)?;
        if name.contains('/') || name.starts_with('.') || private_roots.is_empty() {
            return Err(invalid("invalid copy destination"));
        }
        if let Some(directory) = &self.recovery_dir
            && !private_roots.contains(directory)
        {
            private_roots.push(directory.clone());
        }
        if let Some(directory) = &self.history_base
            && !private_roots.contains(directory)
        {
            private_roots.push(directory.clone());
        }
        let project = self.project.as_ref().ok_or_else(|| invalid("no project"))?;
        let root_pin = self.review_root_pin.as_ref().ok_or_else(|| invalid("project root identity unavailable"))?.try_clone()?;
        let total = self.documents.iter().fold(0u64, |sum, doc| sum.saturating_add(doc.original.len() as u64));
        if self.documents.len() > MAX_ENTRIES || total > MAX_BYTES {
            return Err(invalid("open documents exceed copy limits"));
        }
        let opened = self.documents.iter().map(|doc| (doc.relative.clone(), digest(doc.original.as_bytes()))).collect();
        Ok(CopyRequest {
            root: project.root().to_owned(),
            root_pin,
            main: project.main_relative(),
            revision: self.revision,
            parent: parent.to_owned(),
            name: name.to_owned(),
            private_roots,
            opened,
        })
    }

    pub fn verify_project_copy_confirmation(&self, plan: &CopyPlan) -> io::Result<()> {
        self.copy_guard()?;
        if plan.claimed.load(Ordering::Relaxed) {
            return Err(invalid("project copy confirmation was already used"));
        }
        let p = self.project.as_ref().ok_or_else(|| invalid("no project"))?;
        if p.root() != plan.source() || p.main_relative() != plan.main() || self.revision != plan.request.revision {
            return Err(invalid("project copy preview is stale"));
        }
        let root = Directory::open(p.root())?;
        root.verify_file_identity(&plan.request.root_pin)?;
        root.verify_file_identity(self.review_root_pin.as_ref().ok_or_else(|| invalid("project root identity unavailable"))?)
    }
}

impl CopyRequest {
    pub fn preview(self, cancel: &AtomicBool) -> io::Result<CopyPlan> {
        cancelled(cancel)?;
        canonical_local(&self.parent)?;
        let root = Directory::open(&self.root)?;
        root.verify_file_identity(&self.root_pin)?;
        let parent = Directory::open(&self.parent)?;
        let parent_pin = parent.pin_identity()?;
        let parent_mount = whole_mount(&parent)?;
        let owner_uid = process_uid()?;
        let protected = self
            .private_roots
            .iter()
            .map(|path| {
                let canonical = path.canonicalize()?;
                let pin = Directory::open(&canonical)?.pin_identity()?;
                Ok((path.clone(), canonical, pin))
            })
            .collect::<io::Result<Vec<_>>>()?;
        guard_destination(&self, &parent, &protected, owner_uid)?;
        let files = scan(&root, &self, &protected, cancel)?;
        guard_destination(&self, &parent, &protected, owner_uid)?;
        Ok(CopyPlan { request: self, parent_pin, parent_mount, owner_uid, protected, files, claimed: AtomicBool::new(false) })
    }
}

impl CopyPlan {
    pub fn publish(&self, cancel: &AtomicBool) -> io::Result<PathBuf> {
        self.publish_inner(cancel, |_| Ok(()))
    }

    fn publish_inner(&self, cancel: &AtomicBool, after_stage: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
        if self.claimed.swap(true, Ordering::AcqRel) {
            return Err(invalid("project copy confirmation was already used; preview again"));
        }
        if process_uid()? != self.owner_uid {
            return Err(invalid("copy owner identity changed"));
        }
        let root = Directory::open(self.source())?;
        let parent = Directory::open(&self.request.parent)?;
        parent.verify_identity(&self.parent_pin)?;
        if whole_mount(&parent)? != self.parent_mount {
            return Err(invalid("copy destination mount changed"));
        }
        guard_destination(&self.request, &parent, &self.protected, self.owner_uid)?;
        same_scan(&self.files, &scan(&root, &self.request, &self.protected, cancel)?)?;
        cancelled(cancel)?;
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(|error| io::Error::other(error.to_string()))?;
        let stage_name = format!(".pho-typeset-copy-{}", nonce.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
        let stage_path = self.request.parent.join(&stage_name);
        // Once a mkdir may have happened, report its candidate even on failure,
        // never recursively remove it or claim ownership after an uncertain race.
        let report = |error: io::Error| {
            io::Error::other(format!(
                "copy was not verified; inspect stage candidate {} and destination {} (ownership not established): {error}",
                stage_path.display(),
                self.destination().display()
            ))
        };
        let stage = parent.copy_mkdir(OsStr::new(&stage_name), self.owner_uid).map_err(report)?;
        let stage_pin = stage.pin_identity().map_err(report)?;
        after_stage(&stage_path).map_err(report)?;
        let work = || -> io::Result<()> {
            let mut made = BTreeMap::<PathBuf, RootIdentity>::new();
            for (relative, entry) in &self.files.files {
                cancelled(cancel)?;
                let original = relative_parent(&root, relative)?;
                let bytes = sample(&original, leaf(relative)?, &entry.pin, MAX_FILE)?;
                if digest(&bytes) != entry.hash {
                    return Err(invalid("source changed after preview"));
                }
                let path = Path::new(relative);
                let mut prefix = PathBuf::new();
                let mut destination = stage.subdirectory(Path::new(""))?;
                for part in path.parent().ok_or_else(|| invalid("invalid relative source"))?.components() {
                    prefix.push(part);
                    destination.copy_private_directory(self.owner_uid)?;
                    destination = if let Some(pin) = made.get(&prefix) {
                        let dir = stage.subdirectory(&prefix)?;
                        dir.verify_identity(pin)?;
                        dir
                    } else {
                        let dir = destination.copy_mkdir(part.as_os_str(), self.owner_uid)?;
                        made.insert(prefix.clone(), dir.pin_identity()?);
                        dir
                    };
                }
                destination.copy_create_file(leaf(relative)?, &bytes, self.owner_uid)?;
            }
            let verify_stage = |dir: &Directory, flag: &AtomicBool| -> io::Result<()> {
                dir.verify_identity(&stage_pin)?;
                dir.copy_private_directory(self.owner_uid)?;
                let mut contents = Walk::new();
                contents.stage_owner = Some(self.owner_uid);
                walk(dir, "", 0, self.main(), dir.copy_directory_identity()?.2, &mut contents, flag)?;
                if pho_typeset_project::copy_main(&contents.config, &contents.main_facts).map_err(io::Error::other)? != self.main()
                    || contents.directories.len() != made.len() + 1
                    || !contents.excluded.is_empty()
                    || self.files.files.keys().ne(contents.files.keys())
                    || self.files.files.iter().any(|(name, file)| contents.files.get(name).is_none_or(|actual| actual.info != file.info))
                {
                    return Err(invalid("copied files do not match the confirmed manifest"));
                }
                for (path, pin) in &made {
                    let nested = dir.subdirectory(path)?;
                    nested.verify_identity(pin)?;
                    nested.copy_private_directory(self.owner_uid)?;
                }
                for item in contents.files.values() {
                    item.pin.copy_private_file(self.owner_uid)?;
                }
                Ok(())
            };
            verify_stage(&stage, cancel)?;
            same_scan(&self.files, &scan(&root, &self.request, &self.protected, cancel)?)?;
            parent.verify_identity(&self.parent_pin)?;
            if whole_mount(&parent)? != self.parent_mount {
                return Err(invalid("copy destination mount changed"));
            }
            guard_destination(&self.request, &parent, &self.protected, self.owner_uid)?;
            verify_stage(&stage, cancel)?;
            cancelled(cancel)?;
            parent.copy_publish_directory(OsStr::new(&stage_name), OsStr::new(&self.request.name), &stage_pin, self.owner_uid)?;
            // Once published, cancellation cannot imply that nothing was written.
            let published = parent.subdirectory(Path::new(&self.request.name))?;
            published.verify_identity(&stage_pin)?;
            verify_stage(&published, &AtomicBool::new(false))?;
            Ok(())
        };
        work().map_err(report)?;
        Ok(self.destination())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Fixture {
        _temp: tempfile::TempDir,
        root: PathBuf,
        parent: PathBuf,
        private: PathBuf,
        session: Session,
    }
    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let base = temp.path().canonicalize().unwrap();
            let root = base.join("source");
            let parent = base.join("copies");
            let private = base.join("private");
            fs::create_dir_all(root.join("sections")).unwrap();
            fs::create_dir(&parent).unwrap();
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).unwrap();
            }
            fs::create_dir(&private).unwrap();
            fs::write(root.join("main.tex"), "\\documentclass{article}\n\\begin{document}\nhello\n\\end{document}\n").unwrap();
            fs::write(root.join("sections/chapter.tex"), "chapter").unwrap();
            fs::write(root.join("pho-typeset.toml"), "main = 'main.tex'\nengine = 'latexmk'\n").unwrap();
            fs::write(root.join("image.pdf"), b"asset").unwrap();
            fs::write(root.join("main.pdf"), b"published").unwrap();
            fs::write(root.join("main.aux"), b"generated").unwrap();
            fs::write(root.join(".env"), b"private").unwrap();
            fs::write(root.join("comments-0001.json"), b"private").unwrap();
            fs::create_dir(root.join(".git")).unwrap();
            fs::write(root.join(".git/config"), b"private").unwrap();
            let mut session = Session::new();
            session.open_project(&root).unwrap();
            Self { _temp: temp, root, parent, private, session }
        }
        fn preview(&self, parent: &Path, name: &str) -> io::Result<CopyPlan> {
            self.session.prepare_project_copy(parent, name, vec![self.private.clone()])?.preview(&AtomicBool::new(false))
        }
    }

    #[test]
    fn project_copy_mount_parser_only_accepts_known_local_whole_mounts() {
        for filesystem in ["ext4", "ntfs3", "tmpfs", "xfs"] {
            assert!(mount_table_local(&format!("17 1 8:1 / /mnt rw - {filesystem} device rw"), 17).is_ok());
        }
        for filesystem in ["nfs", "nfs4", "cifs", "fuse.sshfs", "fuseblk", "9p", "unknown"] {
            assert!(mount_table_local(&format!("17 1 8:1 / /mnt rw - {filesystem} device rw"), 17).is_err());
        }
        assert!(mount_table_local("17 1 8:1 /private /alias rw - ext4 device rw", 17).is_err());
        assert!(mount_table_local("17 1 8:1 / /mnt rw - ext4 device rw", 18).is_err());
    }

    #[test]
    fn project_copy_reverse_identity_ancestry_checks_retained_pin_not_old_name() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let old = root.join("old");
        let new = root.join("alias");
        fs::create_dir_all(old.join("private/child")).unwrap();
        let source_pin = Directory::open(&old).unwrap().pin_identity().unwrap();
        fs::rename(&old, &new).unwrap();
        assert!(!new.join("private").starts_with(&old));
        assert!(identity_in_ancestors(&source_pin, &new.join("private")).unwrap());
        assert!(!identity_in_ancestors(&source_pin, &root).unwrap());
    }

    #[test]
    fn project_copy_refuses_shared_destination_parent_before_preview_writes() {
        use std::os::unix::fs::PermissionsExt;
        let f = Fixture::new();
        fs::set_permissions(&f.parent, fs::Permissions::from_mode(0o775)).unwrap();
        assert!(f.preview(&f.parent, "copy").is_err());
        assert_eq!(fs::read_dir(&f.parent).unwrap().count(), 0);
        fs::set_permissions(&f.parent, fs::Permissions::from_mode(0o755)).unwrap();
        let plan = f.preview(&f.parent, "copy").unwrap();
        fs::set_permissions(&f.parent, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(plan.publish(&AtomicBool::new(false)).is_err());
        assert_eq!(fs::read_dir(&f.parent).unwrap().count(), 0);
    }

    #[test]
    fn project_copy_refuses_pending_recovery_and_live_build() {
        let mut f = Fixture::new();
        let recovery = f.private.join("recovery");
        {
            let mut session = Session::with_recovery(recovery.clone());
            session.open_project(&f.root).unwrap();
            session.execute("file.insert", &serde_json::json!({"text":"unsaved draft"})).unwrap();
            session.checkpoint_recovery().unwrap();
        }
        f.session = Session::with_recovery(recovery);
        f.session.open_project(&f.root).unwrap();
        assert_eq!(f.session.pending_recovery_count(), 1);
        assert!(f.preview(&f.parent, "copy").is_err());
        assert!(!f.parent.join("copy").exists());
        let mut fresh = Session::new();
        fresh.open_project(&f.root).unwrap();
        let (_tx, rx) = std::sync::mpsc::channel();
        let (_progress_tx, progress) = std::sync::mpsc::channel();
        let authority = crate::build_publication::Authority::new(&fresh, 1).unwrap();
        fresh.job = Some(crate::BuildJob {
            id: 1,
            input_evidence: authority.input_sample.clone(),
            authority,
            rx,
            progress,
            cancel: std::sync::Arc::new(AtomicBool::new(false)),
        });
        f.session = fresh;
        assert!(f.preview(&f.parent, "copy").is_err());
        assert!(!f.parent.join("copy").exists());
    }

    #[test]
    fn project_copy_walk_refuses_private_identity_even_under_different_name() {
        let f = Fixture::new();
        let root = Directory::open(&f.root).unwrap();
        let child = root.subdirectory(Path::new("sections")).unwrap();
        let (dev, inode, _) = child.copy_directory_identity().unwrap();
        let mut state = Walk::new();
        state.private_identities.insert((dev, inode));
        assert!(walk(&root, "", 0, "main.tex", root.copy_directory_identity().unwrap().2, &mut state, &AtomicBool::new(false)).is_err());
        assert!(!state.files.contains_key("sections/chapter.tex"));
    }

    #[test]
    fn project_copy_saved_sources_only_no_implicit_session_change() {
        let f = Fixture::new();
        let revision = f.session.revision();
        let plan = f.preview(&f.parent, "My copy").unwrap();
        assert!(!plan.destination().exists());
        assert_eq!(
            plan.entries().map(|entry| entry.relative.as_str()).collect::<Vec<_>>(),
            ["image.pdf", "main.tex", "pho-typeset.toml", "sections/chapter.tex"]
        );
        assert!(plan.excluded().any(|path| path == ".env"));
        assert!(plan.excluded().any(|path| path == "main.pdf"));
        assert!(plan.excluded().any(|path| path == "comments-0001.json"));
        f.session.verify_project_copy_confirmation(&plan).unwrap();
        let result = plan.publish(&AtomicBool::new(false)).unwrap();
        for path in ["main.tex", "pho-typeset.toml", "image.pdf", "sections/chapter.tex"] {
            assert_eq!(fs::read(result.join(path)).unwrap(), fs::read(f.root.join(path)).unwrap());
        }
        assert_eq!(fs::read(f.root.join("main.pdf")).unwrap(), b"published");
        for path in [".env", ".git", "main.pdf", "main.aux", "comments-0001.json"] {
            assert!(!result.join(path).exists());
        }
        assert_eq!(f.session.project().unwrap().root(), f.root);
        assert_eq!(f.session.revision(), revision);
        assert!(plan.publish(&AtomicBool::new(false)).is_err());
    }

    #[test]
    fn project_copy_rejects_unsafe_destination_and_existing_entries() {
        let f = Fixture::new();
        for name in ["", ".", "..", "../escape", "a/b", "CON", "x:", "a.", "a ", ".hidden"] {
            assert!(f.preview(&f.parent, name).is_err(), "{name}");
        }
        assert!(f.preview(&f.root, "inside").is_err());
        assert!(f.preview(&f.private, "inside").is_err());
        fs::create_dir(f.parent.join("exists")).unwrap();
        assert!(f.preview(&f.parent, "exists").is_err());
        symlink(f.parent.join("missing"), f.parent.join("link")).unwrap();
        assert!(f.preview(&f.parent, "link").is_err());
        let alias = f.parent.join("private-alias");
        symlink(&f.private, &alias).unwrap();
        assert!(f.preview(&alias, "copy").is_err());
        assert_eq!(fs::read_dir(&f.private).unwrap().count(), 0);
    }

    #[test]
    fn project_copy_refuses_symlinks_special_names_and_hardlinked_sources() {
        let f = Fixture::new();
        fs::write(f.parent.join("outside.tex"), "secret").unwrap();
        symlink(f.parent.join("outside.tex"), f.root.join("linked.tex")).unwrap();
        assert!(f.preview(&f.parent, "copy").is_err());
        fs::remove_file(f.root.join("linked.tex")).unwrap();
        fs::hard_link(f.parent.join("outside.tex"), f.root.join("linked.tex")).unwrap();
        assert!(f.preview(&f.parent, "copy").is_err());
        fs::remove_file(f.root.join("linked.tex")).unwrap();
        fs::write(f.root.join("MAIN.TEX"), "ambiguous").unwrap();
        assert!(f.preview(&f.parent, "copy").is_err());
        fs::remove_file(f.root.join("MAIN.TEX")).unwrap();
        use rustix::fs::{CWD, FileType, Mode, mknodat};
        mknodat(CWD, f.root.join("device.tex"), FileType::Fifo, Mode::RUSR | Mode::WUSR, 0).unwrap();
        assert!(f.preview(&f.parent, "copy").is_err());
        assert!(!f.parent.join("copy").exists());
    }

    #[test]
    fn project_copy_stale_inputs_and_cancel_never_create_final() {
        let f = Fixture::new();
        let cancel = AtomicBool::new(true);
        let request = f.session.prepare_project_copy(&f.parent, "copy", vec![f.private.clone()]).unwrap();
        assert!(request.preview(&cancel).is_err());
        let plan = f.preview(&f.parent, "copy").unwrap();
        assert!(plan.publish(&cancel).is_err());
        assert_eq!(fs::read_dir(&f.parent).unwrap().count(), 0);
        let plan = f.preview(&f.parent, "copy").unwrap();
        let old = fs::read(f.root.join("sections/chapter.tex")).unwrap();
        // Replace the original file with identical bytes but a new inode.
        fs::rename(f.root.join("sections/chapter.tex"), f.parent.join("old")).unwrap();
        fs::write(f.root.join("sections/chapter.tex"), &old).unwrap();
        assert!(plan.publish(&AtomicBool::new(false)).is_err());
        assert!(!plan.destination().exists());
        let plan = f.preview(&f.parent, "copy").unwrap();
        fs::write(f.root.join("added.tex"), b"added").unwrap();
        assert!(plan.publish(&AtomicBool::new(false)).is_err());
        assert!(!plan.destination().exists());
    }

    #[test]
    fn project_copy_cancel_after_stage_reports_retained_candidate_without_retry() {
        let f = Fixture::new();
        let source_before = fs::read(f.root.join("main.tex")).unwrap();
        let plan = f.preview(&f.parent, "copy").unwrap();
        let cancel = AtomicBool::new(false);
        let mut candidate = None;
        let error = plan
            .publish_inner(&cancel, |stage| {
                candidate = Some(stage.to_owned());
                cancel.store(true, Ordering::Relaxed);
                Ok(())
            })
            .unwrap_err();
        let candidate = candidate.unwrap();
        assert!(candidate.is_dir());
        assert!(error.to_string().contains(candidate.to_str().unwrap()));
        assert!(!plan.destination().exists());
        assert_eq!(fs::read(f.root.join("main.tex")).unwrap(), source_before);
        assert!(plan.publish(&AtomicBool::new(false)).is_err(), "one-shot confirmation");
    }

    #[test]
    fn project_copy_rechecks_destination_parent_and_confirmation() {
        let mut f = Fixture::new();
        let plan = f.preview(&f.parent, "copy").unwrap();
        fs::write(plan.destination(), b"existing").unwrap();
        assert!(plan.publish(&AtomicBool::new(false)).is_err());
        assert_eq!(fs::read(plan.destination()).unwrap(), b"existing");
        fs::remove_file(plan.destination()).unwrap();
        let plan = f.preview(&f.parent, "copy").unwrap();
        fs::rename(&f.parent, f.parent.with_extension("replaced")).unwrap();
        fs::create_dir(&f.parent).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&f.parent, fs::Permissions::from_mode(0o700)).unwrap();
        }
        assert!(plan.publish(&AtomicBool::new(false)).is_err());
        assert!(!plan.destination().exists());
        f.session.documents[0].dirty = true;
        assert!(f.session.verify_project_copy_confirmation(&plan).is_err());
        assert!(f.preview(&f.parent, "copy").is_err());
    }

    #[test]
    fn project_copy_refuses_configured_main_mismatch_and_byte_limits() {
        let f = Fixture::new();
        fs::write(f.root.join("pho-typeset.toml"), "main = 'sections/chapter.tex'").unwrap();
        assert!(f.preview(&f.parent, "copy").is_err());
        fs::write(f.root.join("pho-typeset.toml"), "main = 'main.tex'").unwrap();
        let too_large = fs::File::create(f.root.join("asset.pdf")).unwrap();
        too_large.set_len(MAX_FILE + 1).unwrap();
        assert!(f.preview(&f.parent, "copy").is_err());
        assert!(!f.parent.join("copy").exists());
    }
}
