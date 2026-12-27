//! Linux test-only bounded PDF snapshots from fixed owned synthetic fixture names.
//! No tool dispatch or product API. Not a filesystem snapshot claim.
use super::{
    BuildInputEvidence, PAGES, PdfFreshness, PhoTypesetApp, Run, Synthetic, Toolchain, generate, pilot_run_id, pilot_source_sha, pilot_toolchain_sha,
    run_clean,
};
use pho_typeset_engine::{pdf_preview::PreviewFile, review_exchange::source_digest};
use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, open, openat, renameat_with, statat, unlinkat};
use serde_json::json;
use std::{
    fs::{self, File, Metadata},
    io::{self, Write},
    os::unix::fs::{FileExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
};

mod capture_exchange;
pub(super) use capture_exchange::CaptureExchange;

const MAX_PDF: usize = 8 * 1024 * 1024;
const MAX_RECEIPT: usize = 64 * 1024;
fn invalid() -> io::Error {
    io::Error::other("synthetic layout snapshot identity, bounds, or output contract failed")
}
fn require(ok: bool) -> io::Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}
fn identity(meta: &Metadata) -> (u64, u64) {
    (meta.dev(), meta.ino())
}
fn fixed_name(name: &str) -> bool {
    capture_exchange::mailbox_name(name)
        || matches!(
            name,
            "main.pdf"
                | "candidate.pdf"
                | "clean.pdf"
                | ".layout-cold-snapshot.tmp"
                | "layout-cold-snapshot.json"
                | ".layout-warm-snapshot.tmp"
                | "layout-warm-snapshot.json"
        )
}

#[derive(Debug, PartialEq, Eq)]
struct FileStamp {
    identity: (u64, u64),
    mode: u32,
    uid: u32,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}
impl FileStamp {
    fn read(file: &File, limit: usize) -> io::Result<Self> {
        let m = file.metadata()?;
        require(m.is_file() && m.nlink() == 1 && m.len() > 0 && m.len() <= limit as u64)?;
        Ok(Self {
            identity: identity(&m),
            mode: m.mode(),
            uid: m.uid(),
            size: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        })
    }
}

pub(super) struct FixedDir {
    path: PathBuf,
    file: File,
    identity: (u64, u64),
    uid: u32,
    mode: u32,
}
impl FixedDir {
    fn open(path: &Path) -> io::Result<Self> {
        require(path.canonicalize()? == path)?;
        let file = File::from(open(path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?);
        let meta = file.metadata()?;
        require(meta.is_dir())?;
        let result = Self { path: path.to_owned(), identity: identity(&meta), uid: meta.uid(), mode: meta.mode(), file };
        result.verify()?;
        Ok(result)
    }
    fn verify(&self) -> io::Result<()> {
        let held = self.file.metadata()?;
        let named = fs::symlink_metadata(&self.path)?;
        require(
            held.is_dir()
                && named.is_dir()
                && identity(&held) == self.identity
                && identity(&named) == self.identity
                && held.uid() == self.uid
                && named.uid() == self.uid
                && held.mode() == self.mode
                && named.mode() == self.mode
                && self.path.canonicalize()? == self.path,
        )
    }
    fn open_owned(path: &Path, owner: u32) -> io::Result<Self> {
        let dir = Self::open(path)?;
        require(dir.uid == owner)?;
        Ok(dir)
    }
    fn verify_private(&self, owner: u32) -> io::Result<()> {
        self.verify()?;
        require(self.uid == owner && self.mode & 0o7777 == 0o700)
    }
    fn open_file(&self, name: &str) -> io::Result<File> {
        self.verify()?;
        require(fixed_name(name))?;
        let before = statat(&self.file, name, AtFlags::SYMLINK_NOFOLLOW)?;
        require(FileType::from_raw_mode(before.st_mode) == FileType::RegularFile && before.st_uid == self.uid && before.st_nlink == 1)?;
        let file = File::from(openat(&self.file, name, OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?);
        let actual = file.metadata()?;
        require(
            actual.is_file() && actual.dev() == before.st_dev && actual.ino() == before.st_ino && actual.uid() == self.uid && actual.nlink() == 1,
        )?;
        self.verify()?;
        Ok(file)
    }
    fn new_file(&self, name: &str) -> io::Result<File> {
        self.verify()?;
        require(fixed_name(name))?;
        Ok(File::from(openat(
            &self.file,
            name,
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )?))
    }
    fn verify_file(&self, name: &str, file: &File) -> io::Result<()> {
        let named = self.open_file(name)?;
        require(identity(&named.metadata()?) == identity(&file.metadata()?))?;
        self.verify()
    }
    fn names(&self) -> io::Result<Vec<String>> {
        self.verify()?;
        let mut names = Vec::new();
        for entry in Dir::read_from(&self.file)? {
            let entry = entry?;
            let name = entry.file_name().to_str().map_err(|_| invalid())?;
            if matches!(name, "." | "..") {
                continue;
            }
            names.push(name.to_owned());
            require(names.len() <= 2)?;
        }
        names.sort_unstable();
        self.verify()?;
        Ok(names)
    }
    /// Cleanup only a name still bound to this held, caller-owned descriptor.
    fn remove_owned(&self, name: &str, file: &File) -> io::Result<()> {
        self.verify_file(name, file)?;
        unlinkat(&self.file, name, AtFlags::empty())?;
        self.verify()
    }
}

// Pin the existing runner root at Layout preflight, across both phases.
// Smoke/Text do not call this extra test-only boundary.
pub(super) fn pin_private_root(path: &Path) -> io::Result<FixedDir> {
    let private = FixedDir::open(path)?;
    // The reviewed runner creates this private directory. Its held owner
    // is the trusted reference (not a claim about process UID).
    require(private.uid != 0)?;
    private.verify_private(private.uid)?;
    Ok(private)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PdfName {
    Main,
    Candidate,
    Clean,
}
impl PdfName {
    fn path(self) -> &'static str {
        match self {
            Self::Main => "main.pdf",
            Self::Candidate => "candidate.pdf",
            Self::Clean => "clean.pdf",
        }
    }
}

// A held checked file, with a limit independent of PreviewFile's 256 MiB cap.
struct HeldPdf {
    dir: FixedDir,
    name: PdfName,
    file: File,
    stamp: FileStamp,
}
impl HeldPdf {
    fn open(path: &Path, name: PdfName, owner: u32) -> io::Result<Self> {
        let dir = FixedDir::open_owned(path, owner)?;
        let file = dir.open_file(name.path())?;
        let stamp = FileStamp::read(&file, MAX_PDF)?;
        require(stamp.uid == owner)?;
        let result = Self { dir, name, file, stamp };
        result.verify()?;
        Ok(result)
    }
    fn verify(&self) -> io::Result<()> {
        self.dir.verify_file(self.name.path(), &self.file)?;
        require(FileStamp::read(&self.file, MAX_PDF)? == self.stamp)?;
        self.dir.verify_file(self.name.path(), &self.file)
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        self.verify()?;
        let bytes = read_exact_bounded(&self.file, &self.stamp, MAX_PDF)?;
        self.verify()?;
        require(bytes.starts_with(b"%PDF-"))?;
        Ok(bytes)
    }
}
fn read_exact_bounded(file: &File, stamp: &FileStamp, limit: usize) -> io::Result<Vec<u8>> {
    require(FileStamp::read(file, limit)? == *stamp)?;
    let length = usize::try_from(stamp.size).map_err(|_| invalid())?;
    let mut bytes = vec![0; length];
    let mut filled = 0;
    while filled < length {
        let end = (filled + 64 * 1024).min(length);
        let n = file.read_at(&mut bytes[filled..end], filled as u64)?;
        require(n > 0)?;
        filled += n;
    }
    let mut extra = [0];
    require(file.read_at(&mut extra, stamp.size)? == 0 && FileStamp::read(file, limit)? == *stamp)?;
    Ok(bytes)
}

struct SnapshotRoot {
    parent: FixedDir,
    dir: FixedDir,
    owner: u32,
    created: Vec<(PdfName, File, Option<FileStamp>)>,
}
impl SnapshotRoot {
    fn new(owner: u32) -> io::Result<Self> {
        // /tmp is the isolated mount of the future reviewed runner. The
        // capture helper accepts this fixed name pattern, not FAC0_PRIVATE_ROOT.
        let parent = FixedDir::open(Path::new("/tmp"))?;
        let tmp = tempfile::Builder::new()
            .prefix("pho-fac0-layout-")
            .rand_bytes(12)
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in(&parent.path)?;
        // If the new root cannot be identified, preserve the uncertain
        // name instead of recursively deleting whatever now occupies it.
        let dir = match FixedDir::open(tmp.path()) {
            Ok(dir) => dir,
            Err(error) => {
                let _ = tmp.keep();
                return Err(error);
            }
        };
        // Install the guarded, nonrecursive cleanup immediately when taking
        // ownership, before any fallible validation of the fresh root.
        let _ = tmp.keep();
        let result = Self { parent, dir, owner, created: Vec::new() };
        result.verify_private()?;
        require(result.dir.path.parent() == Some(result.parent.path.as_path()) && result.dir.names()?.is_empty())?;
        require(
            result
                .dir
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix("pho-fac0-layout-"))
                .is_some_and(|suffix| (8..=48).contains(&suffix.len()) && suffix.bytes().all(|b| b.is_ascii_alphanumeric())),
        )?;
        Ok(result)
    }
    fn verify_private(&self) -> io::Result<()> {
        self.parent.verify()?;
        self.dir.verify_private(self.owner)
    }
    fn write_copy(&mut self, name: PdfName, bytes: &[u8]) -> io::Result<()> {
        self.verify_private()?;
        require(name != PdfName::Main && !self.created.iter().any(|(n, _, _)| *n == name) && bytes.starts_with(b"%PDF-") && bytes.len() <= MAX_PDF)?;
        let file = self.dir.new_file(name.path())?;
        // Record the actual new descriptor before any fallible write.
        self.created.push((name, file, None));
        let (_, file, saved_stamp) = self.created.last_mut().ok_or_else(invalid)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        self.dir.verify_file(name.path(), file)?;
        let stamp = FileStamp::read(file, MAX_PDF)?;
        require(stamp.mode & 0o7777 == 0o600 && stamp.uid == self.owner && read_exact_bounded(file, &stamp, MAX_PDF)? == bytes)?;
        self.dir.verify_file(name.path(), file)?;
        *saved_stamp = Some(stamp);
        self.verify_private()
    }
    fn write_pair(&mut self, candidate: &[u8], clean: &[u8]) -> io::Result<()> {
        self.verify_private()?;
        require(self.dir.names()?.is_empty())?;
        self.write_copy(PdfName::Candidate, candidate)?;
        self.write_copy(PdfName::Clean, clean)?;
        Ok(())
    }
    fn verify_pair(&self, candidate: &[u8], clean: &[u8]) -> io::Result<(String, String)> {
        self.verify_private()?;
        require(self.dir.names()? == ["candidate.pdf", "clean.pdf"] && self.created.len() == 2)?;
        let mut digests = Vec::new();
        let mut ids = Vec::new();
        for (name, expected) in [(PdfName::Candidate, candidate), (PdfName::Clean, clean)] {
            let (_, created, saved_stamp) = self.created.iter().find(|(n, _, _)| *n == name).ok_or_else(invalid)?;
            let held = HeldPdf::open(&self.dir.path, name, self.owner)?;
            require(
                held.dir.identity == self.dir.identity
                    && held.dir.uid == self.owner
                    && held.dir.mode == self.dir.mode
                    && saved_stamp.as_ref() == Some(&held.stamp)
                    && held.stamp.identity == identity(&created.metadata()?)
                    && held.stamp.mode & 0o7777 == 0o600
                    && held.stamp.uid == self.owner,
            )?;
            let actual = held.read()?;
            require(actual == expected)?;
            ids.push(held.stamp.identity);
            digests.push(source_digest(&actual));
        }
        require(ids[0] != ids[1] && self.dir.names()? == ["candidate.pdf", "clean.pdf"])?;
        self.verify_private()?;
        Ok((digests.remove(0), digests.remove(0)))
    }
}
impl Drop for SnapshotRoot {
    fn drop(&mut self) {
        // Do not recursively clean a path or delete unknown entries. A
        // mismatched name/root is preserved rather than risking cleanup.
        if self.dir.uid != self.owner
            || self.dir.path.parent() != Some(self.parent.path.as_path())
            || self.dir.verify().is_err()
            || self.parent.verify().is_err()
        {
            return;
        }
        for (name, file, _) in &self.created {
            let _ = self.dir.remove_owned(name.path(), file);
        }
        if self.parent.verify().is_ok()
            && self.dir.names().is_ok_and(|names| names.is_empty())
            && let Some(name) = self.dir.path.file_name()
        {
            let _ = unlinkat(&self.parent.file, name, AtFlags::REMOVEDIR);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Cold,
    Warm,
}
impl Phase {
    fn label(self) -> &'static str {
        match self {
            Self::Cold => "cold",
            Self::Warm => "warm",
        }
    }
    fn receipt(self) -> (&'static str, &'static str) {
        match self {
            Self::Cold => (".layout-cold-snapshot.tmp", "layout-cold-snapshot.json"),
            Self::Warm => (".layout-warm-snapshot.tmp", "layout-warm-snapshot.json"),
        }
    }
}
fn write_receipt(dir: &FixedDir, phase: Phase, bytes: &[u8]) -> io::Result<()> {
    let (temp, final_name) = phase.receipt();
    write_private_message(dir, temp, final_name, bytes).map(drop)
}
// Fixed callers only. Return actual held descriptor for mailbox identity checks.
fn write_private_message(dir: &FixedDir, temp: &str, final_name: &str, bytes: &[u8]) -> io::Result<File> {
    dir.verify_private(dir.uid)?;
    require(!bytes.is_empty() && bytes.len() <= MAX_RECEIPT)?;
    let mut file = dir.new_file(temp)?;
    let mut renamed = false;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        let stamp = FileStamp::read(&file, MAX_RECEIPT)?;
        require(stamp.mode & 0o7777 == 0o600 && stamp.uid == dir.uid && read_exact_bounded(&file, &stamp, MAX_RECEIPT)? == bytes)?;
        dir.verify_file(temp, &file)?;
        renameat_with(&dir.file, temp, &dir.file, final_name, RenameFlags::NOREPLACE)?;
        renamed = true;
        dir.verify_file(final_name, &file)?;
        // Rename changes ctime; verify the retained descriptor and actual bytes.
        let after = FileStamp::read(&file, MAX_RECEIPT)?;
        require(
            after.identity == stamp.identity
                && after.mode == stamp.mode
                && after.uid == stamp.uid
                && after.modified == stamp.modified
                && after.size == stamp.size
                && read_exact_bounded(&file, &after, MAX_RECEIPT)? == bytes,
        )?;
        dir.verify_file(final_name, &file)?;
        dir.file.sync_all()?;
        dir.verify_file(final_name, &file)?;
        dir.verify_private(dir.uid)
    })();
    if result.is_err() {
        let _ = dir.remove_owned(if renamed { final_name } else { temp }, &file);
    }
    result.map(|()| file)
}

struct Candidate {
    fixture_parent: FixedDir,
    held: HeldPdf,
    pin: Arc<PreviewFile>,
    generation: u64,
    build_id: u64,
    fingerprint: String,
    bytes: Vec<u8>,
}
impl Candidate {
    fn capture(fixture: &Synthetic, app: &PhoTypesetApp, expected_source: &str, owner: u32) -> io::Result<Self> {
        let fixture_parent = FixedDir::open_owned(&fixture.parent, owner)?;
        fixture_parent.verify_private(owner)?;
        require(fixture.project == fixture.parent.join("project"))?;
        let (build_id, evidence) = app.pdf_input_evidence.as_ref().ok_or_else(invalid)?;
        let BuildInputEvidence::Complete(fingerprint) = evidence else { return Err(invalid()) };
        require(
            *build_id != 0
                && app.pdf.display_generation() != 0
                && app.pdf.page_count() == PAGES
                && app.pdf_session_built
                && app.pending_pdf_load.is_none()
                && app.pdf_load_notice.is_none()
                && app.pdf_freshness == PdfFreshness::UpToDate
                && app.session.status() == super::BuildStatus::Succeeded
                && app.session.pdf_source_fingerprint().is_ok_and(|current| current == *fingerprint)
                && pilot_source_sha(fixture) == expected_source,
        )?;
        let pin = app.loaded_pdf_file.clone().ok_or_else(invalid)?;
        let held = HeldPdf::open(&fixture.project, PdfName::Main, owner)?;
        pin.verify_intended(&app.session)?;
        require(pin.session_built() && pin.path() == fixture.project.join("main.pdf") && pin.is_same_open_file(&held.file)?)?;
        let bytes = held.read()?;
        let result = Self {
            fixture_parent,
            held,
            pin,
            generation: app.pdf.display_generation(),
            build_id: *build_id,
            fingerprint: fingerprint.clone(),
            bytes,
        };
        result.verify(fixture, app, expected_source)?;
        Ok(result)
    }
    fn verify(&self, fixture: &Synthetic, app: &PhoTypesetApp, expected_source: &str) -> io::Result<()> {
        self.fixture_parent.verify_private(self.held.dir.uid)?;
        let path = fixture.project.join("main.pdf");
        require(fixture.project == self.fixture_parent.path.join("project"))?;
        require(
            pilot_source_sha(fixture) == expected_source
                && self.build_id != 0
                && self.generation != 0
                && app.pdf.display_generation() == self.generation
                && app.pdf.page_count() == PAGES
                && app.pdf_session_built
                && app.pending_pdf_load.is_none()
                && app.pdf_load_notice.is_none()
                && app.pdf_freshness == PdfFreshness::UpToDate
                && app.session.status() == super::BuildStatus::Succeeded
                && app.loaded_pdf.as_ref() == Some(&path)
                && app.session.last_good_pdf() == Some(path.as_path())
                && app.loaded_pdf_file.as_ref().is_some_and(|pin| Arc::ptr_eq(pin, &self.pin))
                && app.pdf_input_evidence.as_ref() == Some(&(self.build_id, BuildInputEvidence::Complete(self.fingerprint.clone())))
                && app.session.pdf_source_fingerprint().is_ok_and(|current| current == self.fingerprint)
                && app
                    .current_pdf_key()
                    .is_some_and(|key| key.path == path && key.fingerprint == crate::editor::pdf_content_fingerprint(&self.bytes))
                && app.loaded_pdf_fingerprint.as_ref() == Some(&crate::editor::pdf_content_fingerprint(&self.bytes)),
        )?;
        self.pin.verify_intended(&app.session)?;
        require(self.pin.is_same_open_file(&self.held.file)? && self.held.read()? == self.bytes)?;
        self.pin.verify_intended(&app.session)?;
        self.fixture_parent.verify_private(self.held.dir.uid)
    }
}

/// Shared ignored layout producer. It never dispatches Poppler or helper
/// processes and never emits a timing or correctness-qualified receipt.
pub(super) fn oracle(
    run: &mut Run,
    fixture: &Synthetic,
    toolchain: &Toolchain,
    edit: Option<&str>,
    app: &PhoTypesetApp,
    expected_source: &str,
) -> io::Result<()> {
    let phase = if edit.is_some() { Phase::Warm } else { Phase::Cold };
    let private = run.layout_private.as_ref().ok_or_else(invalid)?;
    private.verify_private(private.uid)?;
    let owner = private.uid;
    let candidate = Candidate::capture(fixture, app, expected_source, owner)?;
    let clean = generate(run);
    require(clean.manifest_sha == fixture.manifest_sha && clean.project != fixture.project && clean.project == clean.parent.join("project"))?;
    let clean_parent = FixedDir::open_owned(&clean.parent, owner)?;
    clean_parent.verify_private(owner)?;
    if let Some(text) = edit {
        fs::write(clean.project.join(super::CHAPTER), text)?;
    }
    require(pilot_source_sha(&clean) == expected_source)?;
    let clean_root = FixedDir::open_owned(&clean.project, owner)?;
    let project = pho_typeset_project::Project::open(&clean.project).map_err(io::Error::other)?;
    let plan = pho_typeset_build::plan_trusted(&project, toolchain, Some(pho_typeset_project::Engine::Latexmk)).map_err(io::Error::other)?;
    require(plan.pdf_path == clean.project.join("main.pdf"))?;
    require(matches!(fs::symlink_metadata(&plan.pdf_path), Err(error) if error.kind() == io::ErrorKind::NotFound))?;
    let outcome = run_clean(&plan);
    require(outcome.success && outcome.pdf_ready && !outcome.cancelled && outcome.exit_code == Some(0))?;
    clean_root.verify()?;
    let clean_held = HeldPdf::open(&clean.project, PdfName::Main, owner)?;
    require(clean_held.dir.identity == clean_root.identity && clean_held.stamp.identity != candidate.held.stamp.identity)?;
    let clean_bytes = clean_held.read()?;
    let mut copies = SnapshotRoot::new(owner)?;
    copies.write_pair(&candidate.bytes, &clean_bytes)?;
    let (candidate_sha, clean_sha) = copies.verify_pair(&candidate.bytes, &clean_bytes)?;
    candidate.verify(fixture, app, expected_source)?;
    require(pilot_source_sha(&clean) == expected_source && clean_held.read()? == clean_bytes)?;
    require(pilot_run_id(fixture) != pilot_run_id(&clean))?;
    private.verify_private(owner)?;
    require(owner != 0)?;
    copies.verify_private()?;
    clean_parent.verify_private(owner)?;
    let candidate_source_after = pilot_source_sha(fixture);
    let clean_source_after = pilot_source_sha(&clean);
    require(candidate_source_after == expected_source && clean_source_after == expected_source)?;
    let config = fs::read(fixture.project.join("pho-typeset.toml"))?;
    require(config == b"main = \"main.tex\"\nengine = \"latexmk\"\n")?;
    // A separate not-run receipt outside the exact two-file capture root.
    // This is producer evidence, not an independently pinned tool manifest.
    let receipt = json!({"schema":1,"scope":"private_layout_snapshot_only","state":phase.label(),"build_sha":run.sha,
        "fixture_sha":fixture.manifest_sha,"expected_source_sha":expected_source,"toolchain_sha":pilot_toolchain_sha(toolchain),
        "config_sha":source_digest(&config),
        "candidate":{"run_id":pilot_run_id(fixture),"source_sha_before":expected_source,"source_sha_after":candidate_source_after,
            "pdf_sha_before":source_digest(&candidate.bytes),"pdf_sha_after":candidate_sha,"build_id":candidate.build_id,"generation":candidate.generation,
            "f01":"Complete","app_fingerprint_sha":source_digest(candidate.fingerprint.as_bytes()),"pages":PAGES},
        "clean":{"run_id":pilot_run_id(&clean),"source_sha_before":expected_source,"source_sha_after":clean_source_after,
            "pdf_sha_before":source_digest(&clean_bytes),"pdf_sha_after":clean_sha,"exit":outcome.exit_code},
        "snapshot_root_dev":copies.dir.identity.0,"snapshot_root_ino":copies.dir.identity.1,
        "trusted_runner_owner_uid":owner,"snapshot_root_uid":copies.dir.uid,"snapshot_root_mode":copies.dir.mode & 0o7777,
        "capture_status":"NOT_RUN","check_execution":{"page_count_order_boxes":"NOT_RUN","page_text_positions":"NOT_RUN","page_rasters":"NOT_RUN", "link_targets":"NOT_RUN","synctex_anchors":"NOT_RUN","diagnostic_equivalence":"NOT_RUN"},
        "complete":false,"qualified":0,"timing_ms":null});
    let bytes = serde_json::to_vec(&receipt).map_err(io::Error::other)?;
    candidate.verify(fixture, app, expected_source)?;
    require(pilot_source_sha(&clean) == expected_source && clean_held.read()? == clean_bytes)?;
    copies.verify_pair(&candidate.bytes, &clean_bytes)?;
    clean_root.verify()?;
    clean_parent.verify_private(owner)?;
    private.verify_private(owner)?;
    if let Some(exchange) = run.layout_capture.as_mut() {
        // Both owned copies, accepted Arc and original/clean held files
        // remain live until the supervisor response and every postcheck.
        let disposition = exchange.exchange(private, phase, &receipt, &fixture.parent, &clean.parent, &copies, || {
            candidate.verify(fixture, app, expected_source)?;
            require(pilot_source_sha(&clean) == expected_source && clean_held.read()? == clean_bytes)?;
            copies.verify_pair(&candidate.bytes, &clean_bytes)?;
            clean_root.verify()?;
            clean_parent.verify_private(owner)?;
            private.verify_private(owner)
        })?;
        let (temp, name) = capture_exchange::disposition_names(phase);
        let disposition = serde_json::to_vec(&disposition).map_err(io::Error::other)?;
        write_private_message(private, temp, name, &disposition)?;
    } else {
        // Existing snapshot-only route remains NOT_RUN and unchanged.
        write_receipt(private, phase, &bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
