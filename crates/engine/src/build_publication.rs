//! FAC1a: one active Session owns canonical build publication. Workers use
//! the existing runner with redirected product-managed outputs. This is not
//! a filesystem transaction or a sandbox for arbitrary trusted compilers.

use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use pho_typeset_build::ArtifactPaths;

use crate::{
    BuildReport, BuildRun, Session,
    history_io::{Directory, RootIdentity, same_regular_handle},
};

fn invalid() -> io::Error {
    io::Error::other("build publication path, file or project identity changed or could not be verified")
}

fn basename(path: &Path) -> io::Result<&OsStr> {
    path.file_name().ok_or_else(invalid)
}

fn relative_parent<'a>(root: &Path, path: &'a Path) -> io::Result<&'a Path> {
    path.parent().ok_or_else(invalid)?.strip_prefix(root).map_err(|_| invalid())
}

// The publication order protects prior PDF bytes on earlier sidecar errors.
// It does not promise atomicity across four separate artifacts.
fn output_paths(paths: &ArtifactPaths) -> [&Path; 4] {
    [&paths.log_path, &paths.bibliography_log_path, &paths.synctex_path, &paths.pdf_path]
}

#[derive(Debug)]
pub(super) struct Authority {
    pub(super) id: u64,
    pub(super) input_sample: crate::BuildInputEvidence,
    activation: Arc<()>,
    saved_source_epoch: Arc<()>,
    root: PathBuf,
    main: PathBuf,
    root_pin: File,
    paths: ArtifactPaths,
}

impl Authority {
    pub(super) fn new(session: &Session, id: u64) -> io::Result<Arc<Self>> {
        let project = session.project().ok_or_else(invalid)?;
        let root = project.root().to_owned();
        let main = project.main().to_owned();
        let root_pin = session.review_root_pin.as_ref().ok_or_else(invalid)?.try_clone()?;
        Directory::open(&root)?.verify_file_identity(&root_pin)?;
        let paths = pho_typeset_build::artifact_paths(project).map_err(io::Error::other)?;
        Ok(Arc::new(Self {
            id,
            input_sample: crate::BuildInputEvidence::sample(session),
            activation: session.build_activation.clone(),
            saved_source_epoch: session.saved_source_epoch.clone(),
            root,
            main,
            root_pin,
            paths,
        }))
    }

    pub(super) fn matches_saved_source(&self, session: &Session) -> bool {
        Arc::ptr_eq(&self.saved_source_epoch, &session.saved_source_epoch)
    }

    pub(super) fn belongs(&self, session: &Session) -> bool {
        Arc::ptr_eq(&self.activation, &session.build_activation)
            && self.matches_saved_source(session)
            && session.project().is_some_and(|project| project.root() == self.root && project.main() == self.main)
    }

    pub(super) fn verify_session(&self, session: &Session) -> io::Result<()> {
        if !self.belongs(session) {
            return Err(invalid());
        }
        self.root_directory()?.verify_file_identity(session.review_root_pin.as_ref().ok_or_else(invalid)?)
    }

    fn root_directory(&self) -> io::Result<Directory> {
        let root = Directory::open(&self.root)?;
        root.verify_file_identity(&self.root_pin)?;
        Ok(root)
    }

    fn matches_run(&self, run: &BuildRun) -> bool {
        let (root, pdf, log, synctex) = match run {
            BuildRun::External(plan) => (&plan.cwd, &plan.pdf_path, &plan.log_path, &plan.synctex_path),
            BuildRun::Retex(plan) => (&plan.root, &plan.pdf_path, &plan.log_path, &plan.synctex_path),
        };
        root == &self.root
            && pdf == &self.paths.pdf_path
            && log == &self.paths.log_path
            && synctex == &self.paths.synctex_path
            && match run {
                BuildRun::External(_) => true, // immutable plan made from the active Project
                BuildRun::Retex(plan) => self.root.join(&plan.main) == self.main,
            }
    }
}

#[derive(PartialEq, Eq)]
struct Stamp {
    length: u64,
    modified: SystemTime,
    readonly: bool,
    #[cfg(unix)]
    mode: u32,
    #[cfg(unix)]
    changed: (i64, i64),
}

impl Stamp {
    fn read(file: &File) -> io::Result<Self> {
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(invalid());
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt as _;
        #[cfg(unix)]
        if metadata.nlink() != 1 {
            return Err(invalid());
        }
        Ok(Self {
            length: metadata.len(),
            modified: metadata.modified()?,
            readonly: metadata.permissions().readonly(),
            #[cfg(unix)]
            mode: metadata.mode(),
            #[cfg(unix)]
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        })
    }

    fn matches_after_move(&self, now: &Self) -> bool {
        // A successful rename itself may change ctime. The actual file
        // identity is checked separately; length/mtime must still agree.
        #[cfg(unix)]
        if self.mode != now.mode {
            return false;
        }
        self.length == now.length && self.modified == now.modified && self.readonly == now.readonly
    }
}

struct Receipt {
    file: File,
    stamp: Stamp,
}

impl Receipt {
    fn capture(directory: &Directory, name: &OsStr) -> io::Result<Self> {
        let file = directory.open_regular(name)?;
        let stamp = Stamp::read(&file)?;
        let receipt = Self { file, stamp };
        receipt.verify(directory, name)?;
        Ok(receipt)
    }

    fn verify(&self, directory: &Directory, name: &OsStr) -> io::Result<()> {
        directory.verify_regular_handle(name, &self.file)?;
        if Stamp::read(&self.file)? != self.stamp {
            return Err(invalid());
        }
        directory.verify_regular_handle(name, &self.file)
    }

    fn verify_moved(&self, directory: &Directory, name: &OsStr) -> io::Result<Stamp> {
        directory.verify_regular_handle(name, &self.file)?;
        let stamp = Stamp::read(&self.file)?;
        if !self.stamp.matches_after_move(&stamp) {
            return Err(invalid());
        }
        self.verify_at_stamp(directory, name, &stamp)?;
        Ok(stamp)
    }

    fn verify_at_stamp(&self, directory: &Directory, name: &OsStr, stamp: &Stamp) -> io::Result<()> {
        directory.verify_regular_handle(name, &self.file)?;
        if Stamp::read(&self.file)? != *stamp {
            return Err(invalid());
        }
        directory.verify_regular_handle(name, &self.file)
    }
}

/// The accepted canonical identities are transferred from the successful
/// stage, never reconstructed from a later pathname. Source freshness is a
/// separate F01 observation; an ordinary later Save does not relabel old pixels.
pub(super) struct AcceptedArtifacts {
    owner: Arc<Authority>,
    parent_pin: RootIdentity,
    pdf: Receipt,
    sync: Option<Receipt>,
}

impl AcceptedArtifacts {
    fn parent(&self, session: &Session) -> io::Result<Directory> {
        let project = session.project().ok_or_else(invalid)?;
        if session.build_publication_unverified()
            || !Arc::ptr_eq(&self.owner.activation, &session.build_activation)
            || project.root() != self.owner.root
            || project.main() != self.owner.main
            || session.last_good_pdf() != Some(self.owner.paths.pdf_path.as_path())
        {
            return Err(invalid());
        }
        // Compare the configured output directory without opening unrelated
        // sidecars. Losing SyncTeX must not invalidate an unchanged PDF.
        let output = project.config().output_dir.as_deref().map_or_else(|| project.root().to_owned(), |dir| project.root().join(dir));
        if self.owner.paths.pdf_path.parent() != Some(output.as_path()) {
            return Err(invalid());
        }
        let root = self.owner.root_directory()?;
        root.verify_file_identity(session.review_root_pin.as_ref().ok_or_else(invalid)?)?;
        let parent = root.subdirectory(relative_parent(&self.owner.root, &self.owner.paths.pdf_path)?)?;
        parent.verify_identity(&self.parent_pin)?;
        Ok(parent)
    }

    pub(super) fn verify_pdf_handle(&self, session: &Session, file: &File) -> io::Result<()> {
        let parent = self.parent(session)?;
        let name = basename(&self.owner.paths.pdf_path)?;
        self.pdf.verify(&parent, name)?;
        if !same_regular_handle(&self.pdf.file, file)? || Stamp::read(file)? != self.pdf.stamp {
            return Err(invalid());
        }
        parent.verify_regular_handle(name, file)
    }

    pub(super) fn verify_sync(&self, session: &Session) -> io::Result<()> {
        let parent = self.parent(session)?;
        self.pdf.verify(&parent, basename(&self.owner.paths.pdf_path)?)?;
        self.sync.as_ref().ok_or_else(invalid)?.verify(&parent, basename(&self.owner.paths.synctex_path)?)?;
        parent.verify_identity(&self.parent_pin)
    }
}

enum Destination {
    Absent,
    Regular(Receipt),
}

impl Destination {
    fn capture(directory: &Directory, name: &OsStr) -> io::Result<Self> {
        match Receipt::capture(directory, name) {
            Ok(receipt) => Ok(Self::Regular(receipt)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                // A dangling symlink, for example, is not absent.
                directory.require_absent(name)?;
                Ok(Self::Absent)
            }
            Err(error) => Err(error),
        }
    }

    fn verify(&self, directory: &Directory, name: &OsStr) -> io::Result<()> {
        match self {
            Self::Absent => directory.require_absent(name),
            Self::Regular(receipt) => receipt.verify(directory, name),
        }
    }

    fn file(&self) -> Option<&File> {
        match self {
            Self::Absent => None,
            Self::Regular(receipt) => Some(&receipt.file),
        }
    }
}

struct Entry {
    name: OsString,
    destination: Destination,
    prepared: Option<Receipt>,
}

fn distinct(file: &File, other: &File) -> io::Result<()> {
    if same_regular_handle(file, other)? { Err(invalid()) } else { Ok(()) }
}

/// Outer staging owns only product-managed output names, never compiler aux
/// trees. build::run still creates/cleans its separate fresh inner stage. A
/// mismatch or unknown entry preserves this outer directory instead of
/// granting recursive deletion authority.
pub(super) struct Stage {
    owner: Arc<Authority>,
    main_parent_pin: RootIdentity,
    main_file: File,
    parent_relative: PathBuf,
    parent_pin: RootIdentity,
    stage_name: OsString,
    path: PathBuf,
    stage_pin: RootIdentity,
    entries: Vec<Entry>,
    sealed: bool,
    #[cfg(test)]
    fail_before_entry: Option<usize>,
    #[cfg(test)]
    replace_sync_at: Option<usize>,
}

impl Stage {
    /// Called by the active scheduler before spawning a worker. A new output
    /// directory is allowed by the existing trusted Compile flow, but no stale
    /// request may create it after losing ownership.
    pub(super) fn create(owner: Arc<Authority>, run: &BuildRun) -> io::Result<Self> {
        if !owner.matches_run(run) {
            return Err(invalid());
        }
        let root = owner.root_directory()?;
        let main_parent = root.subdirectory(relative_parent(&owner.root, &owner.main)?)?;
        let main_parent_pin = main_parent.pin_identity()?;
        let main_file = main_parent.open_regular(basename(&owner.main)?)?;
        let parent_relative = relative_parent(&owner.root, &owner.paths.pdf_path)?.to_owned();
        let parent_path = owner.root.join(&parent_relative);
        let parent = root.build_output_directory(&parent_relative)?;
        let parent_pin = parent.pin_identity()?;
        let mut entries: Vec<Entry> = Vec::with_capacity(4);
        for path in output_paths(&owner.paths) {
            if path.parent() != Some(parent_path.as_path()) {
                return Err(invalid());
            }
            let name = basename(path)?.to_owned();
            if entries.iter().any(|entry| entry.name == name) {
                return Err(invalid());
            }
            let destination = Destination::capture(&parent, &name)?;
            if let Some(file) = destination.file() {
                distinct(file, &main_file)?;
                for prior in &entries {
                    if let Some(other) = prior.destination.file() {
                        distinct(file, other)?;
                    }
                }
            }
            entries.push(Entry { name, destination, prepared: None });
        }
        root.verify_file_identity(&owner.root_pin)?;
        parent.verify_identity(&parent_pin)?;
        // No automatic recursive cleanup: after creating our unique stage,
        // keep the path and later clean only verified known entries.
        let path = tempfile::Builder::new().prefix(".pho-typeset-build-").tempdir_in(&parent_path)?.keep();
        if path.parent() != Some(parent_path.as_path()) {
            return Err(invalid());
        }
        let stage_name = basename(&path)?.to_owned();
        let stage = parent.subdirectory(Path::new(&stage_name))?;
        let stage_pin = stage.pin_identity()?;
        let owned = Self {
            owner,
            main_parent_pin,
            main_file,
            parent_relative,
            parent_pin,
            stage_name,
            path,
            stage_pin,
            entries,
            sealed: false,
            #[cfg(test)]
            fail_before_entry: None,
            #[cfg(test)]
            replace_sync_at: None,
        };
        owned.verify_before_work()?;
        Ok(owned)
    }

    fn canonical_parent(&self) -> io::Result<Directory> {
        let root = self.owner.root_directory()?;
        let parent = root.subdirectory(&self.parent_relative)?;
        parent.verify_identity(&self.parent_pin)?;
        Ok(parent)
    }

    /// A failed private stage is not itself evidence of changed canonical
    /// output. Conversely, an observed prior PDF/SyncTeX receipt mismatch is
    /// uncertain even if this request has not renamed any canonical file.
    fn verify_prior(&self) -> io::Result<()> {
        let parent = self.canonical_parent()?;
        for entry in &self.entries[2..] {
            entry.destination.verify(&parent, &entry.name)?;
        }
        Ok(())
    }

    fn directories(&self) -> io::Result<(Directory, Directory)> {
        let parent = self.canonical_parent()?;
        let stage = parent.subdirectory(Path::new(&self.stage_name))?;
        stage.verify_identity(&self.stage_pin)?;
        Ok((parent, stage))
    }

    fn verify_main(&self) -> io::Result<()> {
        let root = self.owner.root_directory()?;
        let directory = root.subdirectory(relative_parent(&self.owner.root, &self.owner.main)?)?;
        directory.verify_identity(&self.main_parent_pin)?;
        directory.verify_regular_handle(basename(&self.owner.main)?, &self.main_file)
    }

    fn verify_before_work(&self) -> io::Result<()> {
        let (parent, stage) = self.directories()?;
        self.verify_main()?;
        for entry in &self.entries {
            entry.destination.verify(&parent, &entry.name)?;
            stage.require_absent(&entry.name)?;
        }
        Ok(())
    }

    /// Paths retain the exact original artifact basenames and original cwd,
    /// main, backend options, and staging argument; only managed outputs move.
    pub(super) fn redirected(&self, run: BuildRun) -> io::Result<BuildRun> {
        self.verify_before_work()?;
        if !self.owner.matches_run(&run) {
            return Err(invalid());
        }
        let log = self.path.join(&self.entries[0].name);
        let synctex = self.path.join(&self.entries[2].name);
        let pdf = self.path.join(&self.entries[3].name);
        Ok(match run {
            BuildRun::External(mut plan) => {
                plan.pdf_path = pdf;
                plan.log_path = log;
                plan.synctex_path = synctex;
                BuildRun::External(plan)
            }
            BuildRun::Retex(mut plan) => {
                plan.pdf_path = pdf;
                plan.log_path = log;
                plan.synctex_path = synctex;
                BuildRun::Retex(plan)
            }
        })
    }

    fn inventory(&self, stage: &Directory) -> io::Result<Vec<usize>> {
        stage.verify_identity(&self.stage_pin)?;
        let mut found = Vec::with_capacity(4);
        // Bound even the inspection of an unexpected stage. Never recurse.
        for item in fs::read_dir(&self.path)?.take(5) {
            let name = item?.file_name();
            let index = self.entries.iter().position(|entry| entry.name == name).ok_or_else(invalid)?;
            if found.len() == self.entries.len() || found.contains(&index) {
                return Err(invalid());
            }
            found.push(index);
        }
        stage.verify_identity(&self.stage_pin)?;
        Ok(found)
    }

    fn seal(&mut self) -> io::Result<()> {
        let (_, stage) = self.directories()?;
        let inventory = self.inventory(&stage)?;
        let mut captured: Vec<(usize, Receipt)> = Vec::with_capacity(inventory.len());
        for index in inventory {
            let receipt = Receipt::capture(&stage, &self.entries[index].name)?;
            distinct(&receipt.file, &self.main_file)?;
            for entry in &self.entries {
                if let Some(file) = entry.destination.file() {
                    distinct(&receipt.file, file)?;
                }
            }
            for (_, prior) in &captured {
                distinct(&receipt.file, &prior.file)?;
            }
            captured.push((index, receipt));
        }
        if self.inventory(&stage)?.len() != captured.len() {
            return Err(invalid());
        }
        for (index, receipt) in &captured {
            receipt.verify(&stage, &self.entries[*index].name)?;
        }
        for (index, receipt) in captured {
            self.entries[index].prepared = Some(receipt);
        }
        self.sealed = true;
        self.verify_main()
    }

    /// Parse only from the actual sealed file handle, on the worker. A
    /// malformed index is a warning, as before; a changed receipt is a
    /// publication failure, not permission to use a mismatched index.
    fn sync_index(&self) -> io::Result<std::result::Result<Option<pho_typeset_synctex::SyncIndex>, String>> {
        let Some(receipt) = &self.entries[2].prepared else { return Ok(Ok(None)) };
        let (_, stage) = self.directories()?;
        let name = &self.entries[2].name;
        receipt.verify(&stage, name)?;
        let mut reader = BufReader::new(receipt.file.try_clone()?);
        let gzip = reader.fill_buf()?.starts_with(&[0x1f, 0x8b]);
        let parsed = if gzip {
            pho_typeset_synctex::SyncIndex::parse_reader(BufReader::new(flate2::read::GzDecoder::new(reader)))
        } else {
            pho_typeset_synctex::SyncIndex::parse_reader(reader)
        };
        receipt.verify(&stage, name)?;
        Ok(parsed
            .map(|mut index| {
                index.resolve_inputs(&self.owner.root);
                Some(index)
            })
            .map_err(|error| format!("{}: {error}", self.owner.paths.synctex_path.display())))
    }

    fn verify_all(&self, parent: &Directory, stage: &Directory) -> io::Result<()> {
        if !self.sealed {
            return Err(invalid());
        }
        self.verify_main()?;
        let inventory = self.inventory(stage)?;
        for (index, entry) in self.entries.iter().enumerate() {
            entry.destination.verify(parent, &entry.name)?;
            match &entry.prepared {
                Some(receipt) if inventory.contains(&index) => receipt.verify(stage, &entry.name)?,
                None if !inventory.contains(&index) => stage.require_absent(&entry.name)?,
                _ => return Err(invalid()),
            }
        }
        Ok(())
    }

    fn before_failure(&self, error: io::Error, changed: bool) -> CommitError {
        CommitError { error, uncertain: changed || self.verify_prior().is_err() }
    }

    fn verify_before_move(&self, index: usize, parent: &Directory, stage: &Directory) -> io::Result<()> {
        let entry = &self.entries[index];
        parent.verify_identity(&self.parent_pin)?;
        stage.verify_identity(&self.stage_pin)?;
        entry.destination.verify(parent, &entry.name)?;
        entry.prepared.as_ref().ok_or_else(invalid)?.verify(stage, &entry.name)
    }

    /// Recheck the bounded complete publication, not just the most recent
    /// move. A prior sidecar can change while the later PDF is being moved.
    fn verify_committed(&self, moved: &[Option<Stamp>; 4]) -> io::Result<()> {
        let parent = self.canonical_parent()?;
        for (index, entry) in self.entries.iter().enumerate() {
            if let Some(stamp) = &moved[index] {
                entry.prepared.as_ref().ok_or_else(invalid)?.verify_at_stamp(&parent, &entry.name, stamp)?;
            } else if index >= 2 {
                // Failed builds and successful builds without new SyncTeX
                // retain the corresponding prior canonical file.
                entry.destination.verify(&parent, &entry.name)?;
            }
        }
        parent.verify_identity(&self.parent_pin)
    }

    #[cfg(test)]
    fn replace_sync_for_fixture(&self, step: usize) -> io::Result<()> {
        if self.replace_sync_at == Some(step) {
            let path = &self.owner.paths.synctex_path;
            fs::rename(path, path.with_extension("fixture-sidecar-backup"))?;
            fs::write(path, b"other process SyncTeX fixture")?;
        }
        Ok(())
    }

    fn publish(
        &mut self,
        report: &BuildReport,
        _prior_artifacts: &mut Option<AcceptedArtifacts>,
    ) -> std::result::Result<Option<AcceptedArtifacts>, CommitError> {
        self.verify_prior().map_err(|error| CommitError { error, uncertain: true })?;
        let (parent, stage) = self.directories().map_err(|error| self.before_failure(error, false))?;
        self.verify_all(&parent, &stage).map_err(|error| self.before_failure(error, false))?;
        if report.success
            && (!self.entries[3].prepared.as_ref().is_some_and(|receipt| receipt.stamp.length != 0)
                || (report.synctex.is_some() && self.entries[2].prepared.is_none()))
        {
            return Err(self.before_failure(invalid(), false));
        }
        // Clone the existing parent identity before any canonical write.
        let accepted_parent =
            if report.success { Some(self.parent_pin.try_clone().map_err(|error| self.before_failure(error, false))?) } else { None };
        let mut changed = false;
        let mut moved: [Option<Stamp>; 4] = std::array::from_fn(|_| None);
        for index in 0..self.entries.len() {
            if index >= 2 && !report.success {
                continue; // current compiler failure may publish diagnostics only
            }
            if self.entries[index].prepared.is_none() {
                continue;
            }
            if index == 3 {
                #[cfg(test)]
                self.replace_sync_for_fixture(index).map_err(|error| self.before_failure(error, changed))?;
                // If an earlier sidecar is already known changed, do not
                // replace the old PDF. Final checks below still cover a
                // change during the PDF move itself.
                self.verify_committed(&moved).map_err(|error| CommitError { error, uncertain: true })?;
            }
            self.verify_before_move(index, &parent, &stage).map_err(|error| self.before_failure(error, changed))?;
            #[cfg(test)]
            if self.fail_before_entry == Some(index) {
                return Err(self.before_failure(io::Error::other("injected fixture publication failure"), changed));
            }
            let replace = matches!(&self.entries[index].destination, Destination::Regular(_));
            // Windows replacement may refuse an open destination even with
            // delete sharing; release only after its final checked comparison.
            #[cfg(windows)]
            if replace {
                // A prior successful publication also retains its own PDF
                // and optional SyncTeX handles. Release those only at this
                // checked replacement boundary, never on an earlier refusal
                // or diagnostics-only publication. Windows move failure is
                // already uncertain; success installs the new exact receipt.
                if index >= 2 {
                    drop(_prior_artifacts.take());
                }
                self.entries[index].destination = Destination::Absent;
            }
            let entry = &self.entries[index];
            if let Err(error) = stage.move_build_artifact(&entry.name, &parent, &entry.name, replace) {
                #[cfg(unix)]
                return Err(self.before_failure(error, changed));
                #[cfg(not(unix))]
                return Err(CommitError { error, uncertain: true });
            }
            changed = true;
            let receipt = entry.prepared.as_ref().ok_or_else(|| CommitError { error: invalid(), uncertain: true })?;
            let stamp = receipt.verify_moved(&parent, &entry.name).map_err(|error| CommitError { error, uncertain: true })?;
            stage
                .require_absent(&entry.name)
                .and_then(|()| parent.verify_identity(&self.parent_pin))
                .and_then(|()| stage.verify_identity(&self.stage_pin))
                .map_err(|error| CommitError { error, uncertain: true })?;
            moved[index] = Some(stamp);
        }
        #[cfg(test)]
        self.replace_sync_for_fixture(4).map_err(|error| self.before_failure(error, changed))?;
        self.verify_committed(&moved).map_err(|error| CommitError { error, uncertain: true })?;
        self.verify_main().map_err(|error| CommitError { error, uncertain: changed })?;
        let Some(parent_pin) = accepted_parent else { return Ok(None) };
        let missing = || CommitError { error: invalid(), uncertain: true };
        let mut pdf = self.entries[3].prepared.take().ok_or_else(missing)?;
        pdf.stamp = moved[3].take().ok_or_else(missing)?;
        // A retained/malformed sidecar is never a current index receipt.
        let sync = if report.synctex.is_some() {
            let mut receipt = self.entries[2].prepared.take().ok_or_else(missing)?;
            receipt.stamp = moved[2].take().ok_or_else(missing)?;
            Some(receipt)
        } else {
            None
        };
        Ok(Some(AcceptedArtifacts { owner: self.owner.clone(), parent_pin, pdf, sync }))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        // Only inspected, exact held regular files in the still-owned stage,
        // followed by removal of an empty directory. Do not sweep siblings or
        // an unexpected nested stage; preserve everything on uncertainty.
        let Ok((parent, stage)) = self.directories() else { return };
        let Ok(inventory) = self.inventory(&stage) else { return };
        if !self.sealed && !inventory.is_empty() {
            return;
        }
        for index in &inventory {
            let entry = &self.entries[*index];
            let Some(receipt) = &entry.prepared else { return };
            if receipt.verify(&stage, &entry.name).is_err() {
                return;
            }
        }
        for index in inventory {
            let entry = &self.entries[index];
            let Some(receipt) = &entry.prepared else { return };
            if stage.verify_identity(&self.stage_pin).is_err()
                || parent.verify_identity(&self.parent_pin).is_err()
                || receipt.verify(&stage, &entry.name).is_err()
                || stage.remove(&entry.name).is_err()
            {
                return;
            }
            // Windows may finish a delete-sharing unlink only after the
            // regular receipt handle closes.
            self.entries[index].prepared = None;
        }
        if stage.verify_identity(&self.stage_pin).is_ok()
            && parent.verify_identity(&self.parent_pin).is_ok()
            && fs::read_dir(&self.path).is_ok_and(|mut entries| entries.next().is_none())
        {
            // Per-operation directory handles guard names on Windows; release
            // the checked child guard before removing its empty name.
            drop(stage);
            let _ = parent.remove_empty_build_directory(&self.stage_name);
        }
    }
}

struct CommitError {
    error: io::Error,
    uncertain: bool,
}

fn fail_report(report: &mut BuildReport, error: io::Error) {
    let message = format!("could not publish build artifacts: {error}");
    report.success = false;
    report.pdf = None;
    report.synctex = None;
    report.symbols = None;
    report.diagnostics.push(pho_typeset_log::Diagnostic::error(message.clone()));
    report.error = Some(message);
}

/// Private handoff carrying provisional result metadata and stage ownership.
/// BuildReport.pdf is canonical only after successful owner publication.
pub(super) struct PreparedJob {
    pub(super) authority: Arc<Authority>,
    pub(super) report: BuildReport,
    stage: Option<Stage>,
    publishable: bool,
}

impl PreparedJob {
    pub(super) fn seal(mut stage: Stage, mut report: BuildReport) -> Self {
        let authority = stage.owner.clone();
        if let Err(error) = stage.seal() {
            fail_report(&mut report, error);
            return Self { authority, report, stage: Some(stage), publishable: false };
        }
        if report.success && !report.timed_out && !report.cancelled {
            let expected = stage.path.join(&stage.entries[3].name);
            if report.pdf.as_ref() != Some(&expected) || !stage.entries[3].prepared.as_ref().is_some_and(|receipt| receipt.stamp.length != 0) {
                fail_report(&mut report, invalid());
                return Self { authority, report, stage: Some(stage), publishable: false };
            }
            match stage.sync_index() {
                Ok(Ok(index)) => report.synctex = index,
                Ok(Err(error)) => {
                    report.synctex = None;
                    report.diagnostics.push(crate::synctex_warning(error));
                }
                Err(error) => {
                    fail_report(&mut report, error);
                    return Self { authority, report, stage: Some(stage), publishable: false };
                }
            }
        }
        Self { authority, report, stage: Some(stage), publishable: true }
    }

    pub(super) fn failed_stage(stage: Stage, report: BuildReport) -> Self {
        let authority = stage.owner.clone();
        Self { authority, report, stage: Some(stage), publishable: false }
    }

    #[cfg(test)]
    pub(super) fn failed(authority: Arc<Authority>, report: BuildReport) -> Self {
        Self { authority, report, stage: None, publishable: false }
    }

    /// Called only for an active owner after an actual session/root identity
    /// rejection; previous canonical authority is no longer established.
    pub(super) fn reject(mut self, error: io::Error) -> (BuildReport, bool, Option<AcceptedArtifacts>) {
        fail_report(&mut self.report, error);
        (self.report, true, None)
    }

    pub(super) fn publish(mut self, prior_artifacts: &mut Option<AcceptedArtifacts>) -> (BuildReport, bool, Option<AcceptedArtifacts>) {
        if self.report.timed_out {
            self.report.success = false;
            self.report.pdf = None;
            self.report.synctex = None;
            self.report.symbols = None;
        }
        if self.report.cancelled {
            self.report.success = false;
            self.report.pdf = None;
            self.report.synctex = None;
            self.report.symbols = None;
            return (self.report, false, None);
        }
        let mut artifacts = None;
        if let Some(stage) = &mut self.stage {
            if let Err(error) = stage.verify_prior() {
                fail_report(&mut self.report, error);
                return (self.report, true, None);
            }
            if self.publishable {
                match stage.publish(&self.report, prior_artifacts) {
                    Ok(accepted) => artifacts = accepted,
                    Err(failure) => {
                        fail_report(&mut self.report, failure.error);
                        return (self.report, failure.uncertain, None);
                    }
                }
            } else if self.report.success {
                fail_report(&mut self.report, invalid());
            }
        } else if self.report.success {
            fail_report(&mut self.report, invalid());
        }
        if self.report.success {
            if artifacts.is_none() {
                fail_report(&mut self.report, invalid());
                return (self.report, true, None);
            }
            self.report.pdf = Some(self.authority.paths.pdf_path.clone());
        }
        (self.report, false, artifacts)
    }
}

// Legacy fixtures seed a previous accepted marker state without a prior
// worker. Only those fixture setups use this explicit test-only seal; the
// production path cannot capture a later canonical file as a build receipt.
#[cfg(test)]
pub(super) fn seal_seeded_test_artifacts(session: &mut Session) -> io::Result<()> {
    let owner = Authority::new(session, 0)?; // fixture-only sentinel, no F01 input receipt
    if session.last_good_pdf() != Some(owner.paths.pdf_path.as_path()) {
        return Err(invalid());
    }
    let root = owner.root_directory()?;
    let parent = root.subdirectory(relative_parent(&owner.root, &owner.paths.pdf_path)?)?;
    let parent_pin = parent.pin_identity()?;
    let pdf = Receipt::capture(&parent, basename(&owner.paths.pdf_path)?)?;
    let sync = if session.synctex.is_some() { Some(Receipt::capture(&parent, basename(&owner.paths.synctex_path)?)?) } else { None };
    session.accepted_artifacts = Some(AcceptedArtifacts { owner, parent_pin, pdf, sync });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BuildJob, BuildStatus, RetexPlan, load_synctex};
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        time::Duration,
    };

    const OLD_SYNC: &str = "Input:1:./main.tex\nContent:\n{1\nh1,3:1000000,2000000:300000,100000,0\n}1\n";
    const NEW_SYNC: &str = "Input:1:./main.tex\nContent:\n{2\nh1,7:1000000,2000000:300000,100000,0\n}2\n";

    struct Rig {
        _root: tempfile::TempDir,
        session: Session,
        paths: ArtifactPaths,
        prior: [Vec<u8>; 4],
    }

    impl Rig {
        fn new(nested: bool, seed: bool) -> Self {
            let root = tempfile::tempdir().unwrap();
            let project = root.path().join("project");
            fs::create_dir(&project).unwrap();
            fs::write(project.join("main.tex"), "synthetic source").unwrap();
            if nested {
                fs::write(project.join("pho-typeset.toml"), "output_dir = \"out/nested\"\n").unwrap();
            }
            let mut session = Session::new();
            session.open_project(&project).unwrap();
            let paths = pho_typeset_build::artifact_paths(session.project().unwrap()).unwrap();
            let prior = [
                b"accepted log".to_vec(),
                b"accepted bibliography".to_vec(),
                pho_typeset_tex::gzip(OLD_SYNC.as_bytes()).unwrap(),
                b"accepted PDF marker".to_vec(),
            ];
            if seed {
                fs::create_dir_all(paths.pdf_path.parent().unwrap()).unwrap();
                for (path, bytes) in output_paths(&paths).into_iter().zip(&prior) {
                    fs::write(path, bytes).unwrap();
                }
                session.last_good_pdf = Some(paths.pdf_path.clone());
                session.synctex = Some(load_synctex(&paths.synctex_path, session.project().unwrap().root()).unwrap());
                seal_seeded_test_artifacts(&mut session).unwrap();
                session.retex_symbols = Some(serde_json::json!({"previous":true}));
                session.status = BuildStatus::Succeeded;
            }
            Self { _root: root, session, paths, prior }
        }

        fn run(&self) -> BuildRun {
            let project = self.session.project().unwrap();
            BuildRun::Retex(RetexPlan {
                root: project.root().to_owned(),
                main: project.main().strip_prefix(project.root()).unwrap().to_string_lossy().into_owned(),
                pdf_path: self.paths.pdf_path.clone(),
                log_path: self.paths.log_path.clone(),
                synctex_path: self.paths.synctex_path.clone(),
                timeout: None,
            })
        }

        // Model the existing retex product-managed writes against the exact
        // redirected RetexPlan. No compiler, provider, process or user source.
        fn prepare(&self, id: u64, success: bool, timed_out: bool, fault: Option<usize>) -> PreparedJob {
            let authority = Authority::new(&self.session, id).unwrap();
            let mut stage = Stage::create(authority, &self.run()).unwrap();
            let BuildRun::Retex(private) = stage.redirected(self.run()).unwrap() else { panic!("private retex fixture") };
            assert_ne!(private.pdf_path, self.paths.pdf_path);
            assert_eq!(private.pdf_path.file_name(), self.paths.pdf_path.file_name());
            assert_eq!(private.root, self.session.project().unwrap().root());
            assert_eq!(private.main, "main.tex");
            pho_typeset_build::publish_bytes(&private.root, &private.log_path, b"candidate log").unwrap();
            if success {
                pho_typeset_build::publish_bytes(&private.root, &private.pdf_path, b"candidate PDF marker").unwrap();
                let gz = pho_typeset_tex::gzip(NEW_SYNC.as_bytes()).unwrap();
                pho_typeset_build::publish_bytes(&private.root, &private.synctex_path, &gz).unwrap();
            }
            stage.fail_before_entry = fault;
            PreparedJob::seal(
                stage,
                BuildReport {
                    id,
                    success,
                    cancelled: false,
                    timed_out,
                    duration: Duration::ZERO,
                    pdf: success.then_some(private.pdf_path),
                    synctex: None,
                    symbols: success.then(|| serde_json::json!({"candidate":true})),
                    diagnostics: Vec::new(),
                    log: "candidate log".into(),
                    command: "synthetic retex candidate".into(),
                    error: (!success).then(|| "synthetic compiler failure".into()),
                },
            )
        }

        fn handoff(&mut self, prepared: PreparedJob) -> Arc<AtomicBool> {
            let authority = prepared.authority.clone();
            let id = authority.id;
            let (tx, rx) = mpsc::channel();
            let cancel = Arc::new(AtomicBool::new(false));
            tx.send(prepared).unwrap();
            self.session.job = Some(BuildJob {
                id,
                input_evidence: authority.input_sample.clone(),
                authority,
                rx,
                progress: mpsc::channel().1,
                cancel: cancel.clone(),
            });
            self.session.current_build = Some(id);
            self.session.status = BuildStatus::Running;
            self.session.next_id = id + 1;
            cancel
        }

        fn bytes(&self) -> [Vec<u8>; 4] {
            output_paths(&self.paths).map(|path| fs::read(path).unwrap())
        }
    }

    #[test]
    fn fac1b3_input_receipt_only_current_success_and_consumed_once() {
        let mut rig = Rig::new(false, true);
        let cancelled = rig.prepare(5, true, false, None);
        rig.handoff(cancelled);
        assert!(rig.session.take_accepted_build_evidence().is_none());
        assert!(rig.session.cancel_build());
        assert!(rig.session.poll_build());
        assert!(rig.session.take_accepted_build_evidence().is_none());
        assert_eq!(rig.bytes(), rig.prior);

        let accepted = rig.prepare(6, true, false, None);
        let input = accepted.authority.input_sample.clone();
        assert!(matches!(&input, crate::BuildInputEvidence::Complete(value) if !value.is_empty()));
        rig.handoff(accepted);
        assert!(rig.session.take_accepted_build_evidence().is_none());
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert_eq!(rig.session.take_accepted_build_evidence().unwrap().into_parts(), (6, input));
        assert!(rig.session.take_accepted_build_evidence().is_none());

        let failed = rig.prepare(7, false, false, None);
        rig.handoff(failed);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.take_accepted_build_evidence().is_none());
    }

    #[test]
    fn fac1b3_accepted_completion_mismatch_stays_changed_after_source_restoration() {
        use crate::BuildInputEvidence::{Changed, Complete, InputsUnavailable};
        let mut rig = Rig::new(false, true);
        let root = rig.session.project().unwrap().root().to_path_buf();
        let source = root.join("section.tex");
        fs::write(&source, b"X").unwrap();
        let accepted_x = rig.prepare(8, true, false, None);
        let expected = accepted_x.authority.input_sample.clone();
        assert!(matches!(&expected, Complete(value) if !value.is_empty()));
        rig.handoff(accepted_x);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.take_accepted_build_evidence().unwrap().into_parts(), (8, expected.clone()));
        assert!(rig.session.take_accepted_build_evidence().is_none());

        // The fake worker prepared its successful candidate while X was the
        // accepted sample. Y is observed only at the actual owner publication.
        let candidate = rig.prepare(9, true, false, None);
        assert_eq!(candidate.authority.input_sample, expected);
        rig.handoff(candidate);
        fs::write(&source, b"Y").unwrap();
        assert_ne!(crate::BuildInputEvidence::sample(&rig.session), expected);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert!(!rig.session.build_publication_unverified());
        assert_eq!(rig.session.last_good_pdf(), Some(rig.paths.pdf_path.as_path()));
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"candidate PDF marker");
        fs::write(&source, b"X").unwrap();
        assert_eq!(crate::BuildInputEvidence::sample(&rig.session), expected);
        assert_eq!(rig.session.take_accepted_build_evidence().unwrap().into_parts(), (9, Changed));
        assert!(rig.session.take_accepted_build_evidence().is_none());

        // A completion sample can also fail without changing publication
        // success/taint; recovering the sample is not a new accepted build.
        let candidate = rig.prepare(10, true, false, None);
        assert_eq!(candidate.authority.input_sample, expected);
        rig.handoff(candidate);
        let config = root.join("pho-typeset.toml");
        fs::create_dir(&config).unwrap();
        assert!(rig.session.pdf_source_fingerprint().is_err());
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert!(!rig.session.build_publication_unverified());
        fs::remove_dir(&config).unwrap();
        assert_eq!(crate::BuildInputEvidence::sample(&rig.session), expected);
        assert_eq!(rig.session.take_accepted_build_evidence().unwrap().into_parts(), (10, InputsUnavailable));
        assert!(rig.session.take_accepted_build_evidence().is_none());
    }

    // FAC1b3 phase2: characterize the identity handoff after actual
    // successful product publication. All artifacts are private fixture
    // markers; no compiler or PDF renderer participates.
    fn fac1b3_artifact_fixture() -> Rig {
        let mut rig = Rig::new(false, false);
        let prepared = rig.prepare(1, true, false, None);
        rig.handoff(prepared);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert!(!rig.session.build_publication_unverified());
        assert_eq!(rig.session.last_good_pdf(), Some(rig.paths.pdf_path.as_path()));
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"candidate PDF marker");
        assert_eq!(rig.session.sync_forward(rig.session.project().unwrap().main(), 7).found().unwrap().page, 2);
        rig
    }

    #[test]
    fn fac1b3_artifact_stable_success_preserves_pin_and_sync() {
        let rig = fac1b3_artifact_fixture();
        let pin = rig.session.pin_preview_pdf().unwrap().unwrap();
        assert!(pin.session_built());
        assert!(pin.verify_intended(&rig.session).is_ok());
        assert_eq!(pin.read(|| false).unwrap().unwrap(), b"candidate PDF marker");
        assert_eq!(rig.session.sync_forward(rig.session.project().unwrap().main(), 7).found().unwrap().page, 2);
        assert!(rig.session.sync_inverse(2, 15.0, 30.0).found().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn fac1b3_artifact_changed_pdf_after_publication_refuses_built_pin() {
        let rig = fac1b3_artifact_fixture();
        let previous = rig.session.pin_preview_pdf().unwrap().unwrap();
        // An ordinary replacement of this test's own output, after the
        // successful stage has been accepted. It is not another build.
        let mut replacement = tempfile::NamedTempFile::new_in(rig.paths.pdf_path.parent().unwrap()).unwrap();
        std::io::Write::write_all(&mut replacement, b"later fixture PDF marker").unwrap();
        replacement.persist(&rig.paths.pdf_path).unwrap();
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"later fixture PDF marker");
        assert!(previous.verify_project_session(&rig.session).is_ok());
        assert!(previous.verify_session(&rig.session).is_err());
        assert!(rig.session.pin_preview_pdf().is_err(), "a changed fixture output must not acquire the accepted build's PDF identity");
    }

    #[test]
    fn fac1b3_artifact_changed_sync_after_publication_refuses_lookup_only() {
        let rig = fac1b3_artifact_fixture();
        let pin = rig.session.pin_preview_pdf().unwrap().unwrap();
        let previous_sync = fs::read(&rig.paths.synctex_path).unwrap();
        let changed_sync = pho_typeset_tex::gzip(OLD_SYNC.as_bytes()).unwrap();
        assert_ne!(previous_sync, changed_sync);
        fs::write(&rig.paths.synctex_path, &changed_sync).unwrap();
        assert_eq!(fs::read(&rig.paths.synctex_path).unwrap(), changed_sync);
        assert!(pin.verify_intended(&rig.session).is_ok(), "the PDF bytes did not change");
        assert_eq!(pin.read(|| false).unwrap().unwrap(), b"candidate PDF marker");
        assert!(
            matches!(rig.session.sync_forward(rig.session.project().unwrap().main(), 7), crate::SyncResult::IndexMissing),
            "changed sidecar has no current accepted SyncTeX identity"
        );
        assert!(matches!(rig.session.sync_inverse(2, 15.0, 30.0), crate::SyncResult::IndexMissing));
    }

    #[test]
    fn fac1b3_artifact_manual_disk_preview_remains_unverified() {
        let mut rig = Rig::new(false, false);
        fs::create_dir_all(rig.paths.pdf_path.parent().unwrap()).unwrap();
        fs::write(&rig.paths.pdf_path, b"manual fixture PDF marker").unwrap();
        let pin = rig.session.pin_preview_pdf().unwrap().unwrap();
        assert!(!pin.session_built());
        assert!(pin.verify_intended(&rig.session).is_ok());
        assert_eq!(pin.read(|| false).unwrap().unwrap(), b"manual fixture PDF marker");
        assert!(rig.session.take_accepted_build_evidence().is_none());
        assert!(matches!(rig.session.sync_forward(rig.session.project().unwrap().main(), 7), crate::SyncResult::IndexMissing));
    }

    #[test]
    fn fac1b3_artifact_absent_sidecar_leaves_pdf_and_explicit_disk_reload_unverified() {
        let rig = fac1b3_artifact_fixture();
        fs::remove_file(&rig.paths.synctex_path).unwrap();
        assert!(rig.session.synctex().is_none());
        assert!(rig.session.pin_preview_pdf().unwrap().unwrap().session_built());
        fs::write(&rig.paths.pdf_path, b"changed fixture PDF marker").unwrap();
        assert!(rig.session.pin_preview_pdf().is_err());
        let disk = rig.session.pin_unverified_disk_preview_pdf().unwrap().unwrap();
        assert!(!disk.session_built());
        assert!(disk.verify_intended(&rig.session).is_ok());
        assert_eq!(disk.read(|| false).unwrap().unwrap(), b"changed fixture PDF marker");
        assert!(rig.session.synctex().is_none());
    }

    #[test]
    fn fac1b3_artifact_successive_publications_without_retained_preview_pin() {
        let mut rig = fac1b3_artifact_fixture();
        assert_eq!(rig.session.accepted_artifacts.as_ref().unwrap().owner.id, 1);
        assert_eq!(rig.session.take_accepted_build_evidence().unwrap().into_parts().0, 1);
        assert!(rig.session.take_accepted_build_evidence().is_none());
        {
            let first = rig.session.pin_preview_pdf().unwrap().unwrap();
            assert!(first.session_built() && first.verify_intended(&rig.session).is_ok());
            assert_eq!(first.read(|| false).unwrap().unwrap(), b"candidate PDF marker");
            assert!(rig.session.sync_inverse(2, 15.0, 30.0).found().is_some());
        } // no UI or caller-owned file handle spans the second publication
        let second = rig.prepare(2, true, false, None);
        rig.handoff(second);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert!(!rig.session.build_publication_unverified());
        assert_eq!(rig.session.accepted_artifacts.as_ref().unwrap().owner.id, 2);
        assert_eq!(rig.session.take_accepted_build_evidence().unwrap().into_parts().0, 2);
        assert!(rig.session.take_accepted_build_evidence().is_none());
        let pin = rig.session.pin_preview_pdf().unwrap().unwrap();
        assert!(pin.session_built() && pin.verify_intended(&rig.session).is_ok());
        assert_eq!(pin.read(|| false).unwrap().unwrap(), b"candidate PDF marker");
        assert_eq!(rig.session.sync_forward(rig.session.project().unwrap().main(), 7).found().unwrap().page, 2);
        assert!(rig.session.sync_inverse(2, 15.0, 30.0).found().is_some());
    }

    #[test]
    fn fac1a_redirected_retex_candidate_current_and_stop() {
        let mut rig = Rig::new(false, true);
        let prepared = rig.prepare(1, true, false, None);
        let stage = prepared.stage.as_ref().unwrap().path.clone();
        assert_eq!(rig.bytes(), rig.prior);
        let cancel = rig.handoff(prepared);
        assert!(rig.session.cancel_build());
        assert!(rig.session.poll_build());
        assert!(cancel.load(Ordering::Relaxed));
        assert_eq!(rig.session.status(), BuildStatus::Cancelled);
        assert_eq!(rig.bytes(), rig.prior);
        assert!(!stage.exists());

        let prepared = rig.prepare(2, true, false, None);
        let stage = prepared.stage.as_ref().unwrap().path.clone();
        rig.handoff(prepared);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert_eq!(rig.session.last_good_pdf(), Some(rig.paths.pdf_path.as_path()));
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"candidate PDF marker");
        assert_eq!(fs::read(&rig.paths.log_path).unwrap(), b"candidate log");
        assert_eq!(fs::read(&rig.paths.bibliography_log_path).unwrap(), rig.prior[1]);
        assert_eq!(rig.session.sync_forward(rig.session.project().unwrap().main(), 7).found().unwrap().page, 2);
        assert!(!stage.exists());
        assert!(!rig.session.build_publication_unverified());
    }

    #[test]
    fn fac1a_current_failed_or_timed_out_candidate_publishes_diagnostics_only() {
        let mut rig = Rig::new(false, true);
        let previous = rig.session.pin_preview_pdf().unwrap().unwrap();
        let failure = rig.prepare(1, false, false, None);
        rig.handoff(failure);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(!rig.session.build_publication_unverified());
        assert!(previous.verify_intended(&rig.session).is_ok());
        assert_eq!(rig.bytes()[1..], rig.prior[1..]);
        assert_eq!(fs::read(&rig.paths.log_path).unwrap(), b"candidate log");

        // Even a malformed backend report claiming ready bytes on timeout
        // must not publish its staged PDF or SyncTeX.
        let timed_out = rig.prepare(2, true, true, None);
        rig.handoff(timed_out);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert_eq!(rig.bytes()[1..], rig.prior[1..]);
        assert!(!rig.session.build_publication_unverified());
    }

    #[test]
    fn fac1a_success_missing_or_malformed_synctex_never_adopts_prior_index() {
        let mut rig = Rig::new(false, true);
        for (id, malformed) in [(1, false), (2, true)] {
            let authority = Authority::new(&rig.session, id).unwrap();
            let stage = Stage::create(authority, &rig.run()).unwrap();
            let BuildRun::Retex(private) = stage.redirected(rig.run()).unwrap() else { panic!("fixture retex") };
            fs::write(&private.pdf_path, b"candidate PDF").unwrap();
            if malformed {
                fs::write(&private.synctex_path, [0x1f, 0x8b, 0, 0]).unwrap();
            }
            let prepared = PreparedJob::seal(
                stage,
                BuildReport {
                    id,
                    success: true,
                    cancelled: false,
                    timed_out: false,
                    duration: Duration::ZERO,
                    pdf: Some(private.pdf_path),
                    synctex: None,
                    symbols: None,
                    diagnostics: Vec::new(),
                    log: String::new(),
                    command: String::new(),
                    error: None,
                },
            );
            assert!(prepared.report.success && prepared.report.synctex.is_none());
            if malformed {
                assert!(prepared.report.diagnostics.iter().any(|diagnostic| diagnostic.severity == pho_typeset_log::Severity::Warning));
            }
            rig.handoff(prepared);
            rig.session.poll_build();
            assert_eq!(rig.session.status(), BuildStatus::Succeeded);
            assert!(rig.session.synctex().is_none());
            assert!(!rig.session.build_publication_unverified());
            if !malformed {
                assert_eq!(fs::read(&rig.paths.synctex_path).unwrap(), rig.prior[2], "missing sidecar preserves existing disk file, not authority");
            }
        }
    }

    #[test]
    fn fac1a_wrong_private_pdf_receipt_cannot_authorize_success() {
        let mut rig = Rig::new(false, true);
        let authority = Authority::new(&rig.session, 1).unwrap();
        let stage = Stage::create(authority, &rig.run()).unwrap();
        let BuildRun::Retex(private) = stage.redirected(rig.run()).unwrap() else { panic!("fixture retex") };
        fs::write(&private.pdf_path, b"candidate PDF").unwrap();
        let mut wrong = crate::failed_report(1, "fixture", "fixture", Duration::ZERO);
        wrong.success = true;
        wrong.pdf = Some(rig.paths.pdf_path.clone());
        let prepared = PreparedJob::seal(stage, wrong);
        assert!(!prepared.report.success);
        rig.handoff(prepared);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert_eq!(rig.bytes(), rig.prior);
        assert!(!rig.session.build_publication_unverified());
    }

    #[test]
    fn fac1a_partial_sidecar_failure_revokes_authority_until_verified_success() {
        let mut rig = Rig::new(false, true);
        let previous = rig.session.pin_preview_pdf().unwrap().unwrap();
        let partial = rig.prepare(1, true, false, Some(3));
        rig.handoff(partial);
        assert!(rig.session.poll_build());
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none() && rig.session.retex_symbols.is_none());
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), rig.prior[3], "PDF is last");
        assert_ne!(fs::read(&rig.paths.synctex_path).unwrap(), rig.prior[2], "a real sidecar already changed");
        assert!(rig.session.pin_preview_pdf().is_err());
        assert!(previous.verify_project_session(&rig.session).is_ok(), "previous pixels may remain visible");
        assert!(previous.verify_session(&rig.session).is_err());
        assert!(previous.verify_intended(&rig.session).is_err());

        let failed = rig.prepare(2, false, false, None);
        rig.handoff(failed);
        rig.session.poll_build();
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.pin_preview_pdf().is_err());

        let successful = rig.prepare(3, true, false, None);
        rig.handoff(successful);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert!(!rig.session.build_publication_unverified());
        assert!(rig.session.pin_preview_pdf().unwrap().is_some());
    }

    #[test]
    fn fac1a_private_stage_preflight_refuses_unknown_entry_and_preserves_it() {
        let mut rig = Rig::new(false, true);
        let prepared = rig.prepare(1, true, false, None);
        let stage = prepared.stage.as_ref().unwrap().path.clone();
        fs::write(stage.join("unknown"), b"preserve").unwrap();
        rig.handoff(prepared);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(!rig.session.build_publication_unverified());
        assert_eq!(rig.bytes(), rig.prior);
        assert_eq!(fs::read(stage.join("unknown")).unwrap(), b"preserve");
    }

    #[test]
    fn fac1a_first_output_directory_is_created_under_checked_root() {
        let mut rig = Rig::new(true, false);
        let parent = rig.paths.pdf_path.parent().unwrap().to_owned();
        assert!(!parent.exists());
        let candidate = rig.prepare(1, true, false, None);
        assert!(parent.is_dir() && !rig.paths.pdf_path.exists());
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Succeeded);
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"candidate PDF marker");
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_destination_replacement_refuses_all_publication() {
        let mut rig = Rig::new(false, true);
        let candidate = rig.prepare(1, true, false, None);
        let old = rig.paths.pdf_path.with_extension("prior");
        fs::rename(&rig.paths.pdf_path, &old).unwrap();
        fs::write(&rig.paths.pdf_path, b"other process PDF").unwrap();
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none());
        assert!(rig.session.pin_preview_pdf().is_err());
        assert_eq!(rig.bytes()[..3], rig.prior[..3]);
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"other process PDF");
        assert_eq!(fs::read(old).unwrap(), rig.prior[3]);
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_missing_destination_that_appeared_is_not_overwritten() {
        let mut rig = Rig::new(false, false);
        let candidate = rig.prepare(1, true, false, None);
        fs::write(&rig.paths.pdf_path, b"other process PDF").unwrap();
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(!rig.paths.log_path.exists());
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"other process PDF");
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_replaced_staged_artifact_never_publishes_or_deletes_unknown_file() {
        let mut rig = Rig::new(false, true);
        let candidate = rig.prepare(1, true, false, None);
        let stage = candidate.stage.as_ref().unwrap().path.clone();
        let file = stage.join(basename(&rig.paths.pdf_path).unwrap());
        let aside = stage.join("moved-original");
        fs::rename(&file, &aside).unwrap();
        fs::write(&file, b"unverified stage replacement").unwrap();
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(!rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_some());
        assert_eq!(rig.bytes(), rig.prior);
        assert_eq!(fs::read(&file).unwrap(), b"unverified stage replacement");
        assert_eq!(fs::read(aside).unwrap(), b"candidate PDF marker");
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_replaced_output_parent_preserves_both_directories() {
        let mut rig = Rig::new(true, true);
        let candidate = rig.prepare(1, true, false, None);
        let stage_name = candidate.stage.as_ref().unwrap().stage_name.clone();
        let parent = rig.paths.pdf_path.parent().unwrap().to_owned();
        let old_parent = parent.with_file_name("moved-parent");
        fs::rename(&parent, &old_parent).unwrap();
        fs::create_dir(&parent).unwrap();
        fs::write(&rig.paths.pdf_path, b"replacement parent PDF").unwrap();
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none());
        assert!(rig.session.pin_preview_pdf().is_err());
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"replacement parent PDF");
        assert_eq!(fs::read(old_parent.join(basename(&rig.paths.pdf_path).unwrap())).unwrap(), rig.prior[3]);
        assert!(old_parent.join(stage_name).is_dir(), "uncertain stage remains preserved");
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_replaced_main_identity_refuses_publication_even_at_same_path() {
        let mut rig = Rig::new(false, true);
        let candidate = rig.prepare(1, true, false, None);
        let main = rig.session.project().unwrap().main().to_owned();
        fs::rename(&main, main.with_extension("previous")).unwrap();
        fs::write(&main, "synthetic source").unwrap();
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert_eq!(rig.bytes(), rig.prior);
        assert!(!rig.session.build_publication_unverified());
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_replaced_root_identity_refuses_publication_to_new_or_old_root() {
        let mut rig = Rig::new(false, true);
        let candidate = rig.prepare(1, true, false, None);
        let root = rig.session.project().unwrap().root().to_owned();
        let moved = root.with_file_name("moved-project");
        fs::rename(&root, &moved).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(root.join("main.tex"), "replacement project source").unwrap();
        fs::write(&rig.paths.pdf_path, b"replacement root PDF").unwrap();
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none());
        assert!(rig.session.pin_preview_pdf().is_err());
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"replacement root PDF");
        assert!(!rig.paths.log_path.exists());
        for (path, bytes) in output_paths(&rig.paths).into_iter().zip(&rig.prior) {
            assert_eq!(fs::read(moved.join(basename(path).unwrap())).unwrap(), *bytes);
        }
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_observed_sync_replacement_taints_even_while_prior_pdf_is_unchanged() {
        let mut rig = Rig::new(false, true);
        let previous = rig.session.pin_preview_pdf().unwrap().unwrap();
        let candidate = rig.prepare(1, true, false, None);
        let aside = rig.paths.synctex_path.with_extension("other");
        fs::rename(&rig.paths.synctex_path, &aside).unwrap();
        fs::write(&rig.paths.synctex_path, b"other process SyncTeX").unwrap();
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none() && rig.session.retex_symbols.is_none());
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), rig.prior[3]);
        assert_eq!(fs::read(&rig.paths.log_path).unwrap(), rig.prior[0]);
        assert_eq!(fs::read(aside).unwrap(), rig.prior[2]);
        assert!(rig.session.pin_preview_pdf().is_err());
        assert!(previous.verify_project_session(&rig.session).is_ok());
        assert!(previous.verify_session(&rig.session).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_failed_seal_retains_prior_receipts_without_granting_publication() {
        let mut rig = Rig::new(false, true);
        let authority = Authority::new(&rig.session, 1).unwrap();
        let stage = Stage::create(authority, &rig.run()).unwrap();
        let unknown = stage.path.join("unexpected");
        fs::write(&unknown, b"preserve unknown stage").unwrap();
        let failed = PreparedJob::seal(stage, crate::failed_report(1, "fixture", "fixture failure", Duration::ZERO));
        assert!(!failed.publishable && failed.stage.is_some());
        // An actual changed canonical receipt must be noticed even though
        // this stage already failed to seal and cannot publish any output.
        fs::rename(&rig.paths.synctex_path, rig.paths.synctex_path.with_extension("other")).unwrap();
        fs::write(&rig.paths.synctex_path, b"other process SyncTeX").unwrap();
        rig.handoff(failed);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none());
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), rig.prior[3]);
        assert_eq!(fs::read(&rig.paths.log_path).unwrap(), rig.prior[0]);
        assert_eq!(fs::read(unknown).unwrap(), b"preserve unknown stage");
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_changed_moved_sync_before_pdf_retains_prior_pdf_and_revokes_authority() {
        let mut rig = Rig::new(false, true);
        let mut candidate = rig.prepare(1, true, false, None);
        candidate.stage.as_mut().unwrap().replace_sync_at = Some(3);
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none());
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), rig.prior[3]);
        assert_eq!(fs::read(&rig.paths.log_path).unwrap(), b"candidate log");
        assert_eq!(fs::read(&rig.paths.synctex_path).unwrap(), b"other process SyncTeX fixture");
        assert!(rig.session.pin_preview_pdf().is_err());
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_final_receipts_after_pdf_move_refuse_changed_sync_authority() {
        let mut rig = Rig::new(false, true);
        let previous = rig.session.pin_preview_pdf().unwrap().unwrap();
        let mut candidate = rig.prepare(1, true, false, None);
        candidate.stage.as_mut().unwrap().replace_sync_at = Some(4);
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(rig.session.build_publication_unverified());
        assert!(rig.session.synctex().is_none());
        // PDF rename already happened: do not claim atomic rollback or new
        // Current bytes when the final bounded receipt check fails.
        assert_eq!(fs::read(&rig.paths.pdf_path).unwrap(), b"candidate PDF marker");
        assert_eq!(fs::read(&rig.paths.synctex_path).unwrap(), b"other process SyncTeX fixture");
        assert!(rig.session.pin_preview_pdf().is_err());
        assert!(previous.verify_project_session(&rig.session).is_ok());
        assert!(previous.verify_session(&rig.session).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn fac1a_hardlink_destination_and_staged_symlink_fail_closed() {
        use std::os::unix::fs::symlink;
        let mut rig = Rig::new(false, false);
        let source = rig.session.project().unwrap().main().to_owned();
        fs::hard_link(&source, &rig.paths.pdf_path).unwrap();
        let authority = Authority::new(&rig.session, 1).unwrap();
        assert!(Stage::create(authority, &rig.run()).is_err());
        assert_eq!(fs::read(&source).unwrap(), b"synthetic source");
        fs::remove_file(&rig.paths.pdf_path).unwrap();
        let authority = Authority::new(&rig.session, 2).unwrap();
        let stage = Stage::create(authority, &rig.run()).unwrap();
        let path = stage.path.join(basename(&rig.paths.pdf_path).unwrap());
        symlink(&source, &path).unwrap();
        let candidate = PreparedJob::seal(stage, crate::failed_report(2, "synthetic retex", "fixture failure", Duration::ZERO));
        rig.handoff(candidate);
        rig.session.poll_build();
        assert_eq!(rig.session.status(), BuildStatus::Failed);
        assert!(path.symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(fs::read(&source).unwrap(), b"synthetic source");
        assert!(!rig.paths.pdf_path.exists());
    }
}
