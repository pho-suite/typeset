//! Checked explicit v2 export preview and one-shot publication. The explicit
//! UI transfers the actual pinned Manage snapshot. The issued metadata receipt and portable
//! file are separate commits, in that order; no source or recovery mutation.

use std::{
    ffi::{OsStr, OsString},
    io::Write as _,
};

use crate::{
    Session,
    history_io::{Directory, RootIdentity},
};

use super::{adapter, import_preview as samples, state_io::StoreLocation, *};

/// Owned explicit row/variant choice. Unlike the pure D1 input, a caller cannot
/// supply claimed source evidence: only the checked sampling boundary can.
#[derive(Clone, Debug)]
pub enum ExportChoice {
    EnrollLocal,
    Versions { core_revision: String, replies: Vec<ActiveReply> },
}
#[derive(Clone, Debug)]
pub struct ExportRow {
    pub expected: LocalRow,
    pub choice: ExportChoice,
}
#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub series_id: String,
    pub exchange_id: String,
    pub previous_exchange_id: Option<String>,
    pub link_new_series: bool,
    pub rows: Vec<ExportRow>,
}
impl ExportRequest {
    fn plan(&self, before: &LocalState, ids: IdPool, evidence: Option<(&IssuePlan, &samples::SampleBatch)>) -> StoreResult<IssuePlan> {
        require(self.rows.len() <= wire::MAX_THREADS, "too many selected outgoing threads")?;
        let selections: Vec<_> = self
            .rows
            .iter()
            .map(|row| {
                let choice = match &row.choice {
                    ExportChoice::EnrollLocal => OutboundChoice::EnrollLocal,
                    ExportChoice::Versions { core_revision, replies } => OutboundChoice::Versions { core_revision, replies },
                };
                let sample = evidence.and_then(|(initial, checked)| {
                    let thread = initial.threads().iter().find(|thread| thread.local_id == row.expected.local_id)?;
                    let (sample, unsaved) = checked.outbound_proofs.get(&thread.thread_id)?;
                    Some(OutboundSample { sample, unsaved: *unsaved })
                });
                OutboundSelection { expected: &row.expected, choice, sample }
            })
            .collect();
        plan_issue(
            before,
            IssueRequest {
                series_id: &self.series_id,
                exchange_id: &self.exchange_id,
                previous_exchange_id: self.previous_exchange_id.as_deref(),
                link_new_series: self.link_new_series,
                selections: &selections,
            },
            ids,
        )
    }
}

struct Destination {
    path: PathBuf,
    name: OsString,
    parent: RootIdentity,
}

impl Destination {
    /// Never create an export under the open project or the application's
    /// private state parent (including sibling history/settings). The configured
    /// private parent may have a host alias; check its resolved actual path too.
    fn external(session: &Session, location: &StoreLocation, path: &Path) -> StoreResult<()> {
        let private = location.state_dir.parent().ok_or(StoreError::Invalid("private state parent is unavailable"))?;
        let configured = session
            .recovery_dir
            .as_ref()
            .and_then(|path| path.parent())
            .ok_or(StoreError::Invalid("configured private state parent is unavailable"))?
            .canonicalize()?;
        conflict_unless(
            !path.starts_with(&location.root) && !path.starts_with(private) && !path.starts_with(&configured),
            "choose a new export outside the open project and private application state",
        )
    }

    fn open(session: &Session, location: &StoreLocation, path: &Path) -> StoreResult<Self> {
        let path = samples::checked_picker_path(path)?;
        require(path.extension().and_then(OsStr::to_str).is_some_and(|ext| ext.eq_ignore_ascii_case("json")), "choose a new .json export filename")?;
        Self::external(session, location, &path)?;
        let directory = Directory::open(path.parent().ok_or(StoreError::Invalid("export parent is unavailable"))?)?;
        let parent = directory.pin_identity()?;
        let name = path.file_name().ok_or(StoreError::Invalid("export filename is unavailable"))?.to_owned();
        directory.require_absent(&name)?;
        directory.verify_identity(&parent)?;
        Ok(Self { path, name, parent })
    }

    fn name(&self) -> &OsStr {
        &self.name
    }

    fn verify(&self, session: &Session, location: &StoreLocation) -> StoreResult<Directory> {
        Self::external(session, location, &self.path)?;
        let directory = Directory::open(self.path.parent().ok_or(StoreError::Invalid("export parent is unavailable"))?)?;
        directory.verify_identity(&self.parent)?;
        directory.require_absent(self.name())?;
        directory.verify_identity(&self.parent)?;
        Ok(directory)
    }
}

/// One checked actual store and explicitly picked, absent external filename.
/// Read-only selection and cancel do not stage the file or an issued receipt.
pub struct ExportSelection {
    snapshot: StoreSnapshot,
    location: StoreLocation,
    destination: Destination,
    revision: u64,
    main: PathBuf,
}
impl ExportSelection {
    pub fn open(session: &Session, path: &Path, live_ui_acceptance: bool) -> StoreResult<Self> {
        adapter::no_live_acceptance(session, live_ui_acceptance)?;
        let snapshot = StoreSnapshot::load(session)?;
        Self::with_snapshot(session, path, snapshot, live_ui_acceptance)
    }

    /// Transfer the actual checked Manage snapshot. No independently reopened
    /// state file can replace its authority across the explicit destination picker.
    pub(super) fn with_snapshot(session: &Session, path: &Path, snapshot: StoreSnapshot, live_ui_acceptance: bool) -> StoreResult<Self> {
        adapter::no_live_acceptance(session, live_ui_acceptance)?;
        snapshot.verify_current(session)?;
        conflict_unless(matches!(snapshot.contents(), StoreContents::Versioned(_)), "upgrade the review store explicitly before exporting")?;
        let location = snapshot.pin_location()?;
        let destination = Destination::open(session, &location, path)?;
        snapshot.verify_current(session)?;
        let main = session.project().ok_or(StoreError::Conflict("open a project before exporting feedback"))?.main().to_owned();
        Ok(Self { snapshot, location, destination, revision: session.revision(), main })
    }

    pub fn path(&self) -> &Path {
        &self.destination.path
    }
    pub fn state(&self) -> &LocalState {
        let StoreContents::Versioned(state) = self.snapshot.contents() else { unreachable!("checked export has a versioned store") };
        state
    }
    fn verify(&self, session: &Session, live_ui_acceptance: bool) -> StoreResult<()> {
        adapter::no_live_acceptance(session, live_ui_acceptance)?;
        conflict_unless(
            session.revision() == self.revision && session.project().is_some_and(|project| project.main() == self.main),
            "project or editor revision changed; reopen the export preview",
        )?;
        self.snapshot.verify_current(session)?;
        self.destination.verify(session, &self.location)?;
        Ok(())
    }

    pub fn prepare_new(
        self,
        session: &Session,
        request: ExportRequest,
        sample_paths: &[String],
        ids: IdPool,
        live_ui_acceptance: bool,
    ) -> StoreResult<ExportPreview> {
        self.verify(session, live_ui_acceptance)?;
        // First validate the explicit full D1 selection, canonical packet, IDs,
        // bounds, retained variants, and source tuple(s) without source reads.
        let initial = request.plan(self.state(), ids.clone(), None)?;
        conflict_unless(initial.changed(), "choose the existing issued receipt explicitly to retry that packet")?;
        let packet = wire::DecodedPacket::V2(initial.packet().clone());
        let requested = samples::selected_paths(&packet, sample_paths)?;
        let evidence = samples::outbound_samples(session, &packet, &requested, None)?;
        let plan = request.plan(self.state(), ids.clone(), Some((&initial, &evidence)))?;
        conflict_unless(
            plan.packet() == initial.packet() && plan.after() == initial.after(),
            "source disclosure must not alter the outgoing packet or receipt",
        )?;
        self.verify(session, live_ui_acceptance)?;
        ExportPreview::new(self, Mode::New { request, ids, requested, evidence }, plan)
    }

    /// Explicit retry selects a checked existing receipt, not current rows or
    /// current source. Even removed/edited original rows stay removed/edited.
    pub fn prepare_retry(self, session: &Session, expected: Receipt, live_ui_acceptance: bool) -> StoreResult<ExportPreview> {
        self.verify(session, live_ui_acceptance)?;
        let plan = plan_retry_issue(self.state(), &expected)?;
        self.verify(session, live_ui_acceptance)?;
        ExportPreview::new(self, Mode::Retry { expected }, plan)
    }
}

enum Mode {
    New { request: ExportRequest, ids: IdPool, requested: Vec<String>, evidence: samples::SampleBatch },
    Retry { expected: Receipt },
}

/// The metadata receipt was verified at issuance/retry, but the separate file
/// result is different. Never turn these outcomes into an automatic retry.
#[derive(Debug, PartialEq, Eq)]
pub enum ExportFileFailure {
    /// No attempt to publish the final name. A subsequent fresh checked
    /// preview may select the immutable existing receipt and another new path.
    /// A reported candidate stage name may remain, but is not verified to be ours.
    NotPublished { message: String, staged_candidate: Option<PathBuf> },
    /// Exclusive publish/readback may have created the file. Do not infer that
    /// it is absent, overwrite it, or delete it. Inspect separately. The candidate
    /// stage name is diagnostic only: do not assume ownership or remove it.
    PublicationUnverified { message: String, staged_candidate: PathBuf },
}
#[derive(Debug, PartialEq, Eq)]
pub enum ExportOutcome {
    Published { path: PathBuf, receipt: Receipt, metadata: Publication },
    ReceiptVerified { path: PathBuf, receipt: Receipt, metadata: Publication, failure: ExportFileFailure },
}

pub struct ExportPreview {
    selection: ExportSelection,
    mode: Mode,
    plan: IssuePlan,
    bytes: Vec<u8>,
    #[cfg(test)]
    fail_after_stage: bool,
    #[cfg(test)]
    fail_after_file: bool,
}
impl ExportPreview {
    fn new(selection: ExportSelection, mode: Mode, plan: IssuePlan) -> StoreResult<Self> {
        let bytes = plan.encoded_preview()?;
        Ok(Self {
            selection,
            mode,
            plan,
            bytes,
            #[cfg(test)]
            fail_after_stage: false,
            #[cfg(test)]
            fail_after_file: false,
        })
    }
    pub fn path(&self) -> &Path {
        self.selection.path()
    }
    pub fn before(&self) -> &LocalState {
        self.plan.before()
    }
    pub fn proposed(&self) -> &LocalState {
        self.plan.after()
    }
    pub fn summary(&self) -> &MergeSummary {
        self.plan.summary()
    }
    pub fn packet(&self) -> &wire::ExchangePacket {
        self.plan.packet()
    }
    pub fn receipt(&self) -> &Receipt {
        self.plan.receipt()
    }
    pub fn threads(&self) -> &[OutboundThreadPreview] {
        self.plan.threads()
    }
    pub fn encoded_preview(&self) -> &[u8] {
        &self.bytes
    }
    /// Retry deliberately has no current source sample. Source status in its
    /// immutable original payload is historical/unverified, not refreshed.
    pub fn anchors(&self) -> &[ImportAnchorPreview] {
        match &self.mode {
            Mode::New { evidence, .. } => &evidence.anchors,
            Mode::Retry { .. } => &[],
        }
    }

    pub fn confirm(self, session: &Session, live_ui_acceptance: bool) -> StoreResult<ExportOutcome> {
        self.confirm_inner(session, live_ui_acceptance, |_| Ok(()))
    }

    fn confirm_inner(
        self,
        session: &Session,
        live_ui_acceptance: bool,
        // Private test seam only, invoked after checked metadata reload but
        // before creating/staging a destination file.
        before_file: impl FnOnce(&Path) -> StoreResult<()>,
    ) -> StoreResult<ExportOutcome> {
        self.selection.verify(session, live_ui_acceptance)?;
        let fresh = match &self.mode {
            Mode::New { request, ids, requested, evidence } => {
                let packet = wire::DecodedPacket::V2(self.plan.packet().clone());
                let current = samples::outbound_samples(session, &packet, requested, Some(evidence))?;
                conflict_unless(evidence.same_observations(&current), "selected outgoing source sample changed; reopen the export preview")?;
                request.plan(self.selection.state(), ids.clone(), Some((&self.plan, &current)))?
            }
            Mode::Retry { expected } => plan_retry_issue(self.selection.state(), expected)?,
        };
        conflict_unless(
            fresh.before() == self.plan.before()
                && fresh.after() == self.plan.after()
                && fresh.summary() == self.plan.summary()
                && fresh.packet() == self.plan.packet()
                && fresh.receipt() == self.plan.receipt()
                && fresh.threads() == self.plan.threads()
                && fresh.encoded_preview()? == self.bytes,
            "deterministic outgoing packet or receipt changed; reopen the preview",
        )?;
        self.selection.verify(session, live_ui_acceptance)?;
        let desired = self.plan.after().clone();
        let (plan, receipt) = self.plan.into_publication();
        let ExportSelection { snapshot, location, destination, .. } = self.selection;
        // Metadata first. Any error (including uncertain commit) returns before
        // a file stage is created. A fresh retry must reload the actual store.
        let metadata = snapshot.publish_merge(session, plan)?;
        let failure = |error| ExportOutcome::ReceiptVerified {
            path: destination.path.clone(),
            receipt: receipt.clone(),
            metadata: metadata.clone(),
            failure: error,
        };
        let reloaded = (|| -> StoreResult<StoreSnapshot> {
            let checked = StoreSnapshot::load(session)?;
            location.verify(&checked)?;
            let StoreContents::Versioned(state) = checked.contents() else {
                return Err(StoreError::Conflict("issued review store could not be reloaded"));
            };
            conflict_unless(state.as_ref() == &desired, "issued review state changed before external publication")?;
            let retry = plan_retry_issue(state, &receipt)?;
            conflict_unless(retry.encoded_preview()? == self.bytes, "reloaded issued receipt differs from the exact preview")?;
            checked.verify_current(session)?;
            Ok(checked)
        })();
        let checked = match reloaded {
            Ok(checked) => checked,
            Err(error) => {
                return Ok(failure(ExportFileFailure::NotPublished {
                    message: format!("verified receipt could not be freshly reloaded: {error}"),
                    staged_candidate: None,
                }));
            }
        };
        // A stale destination after receipt commit does not roll back the
        // verified receipt. Return it as an explicit exact-retry choice.
        let mut staged_candidate = None;
        let staged = (|| -> StoreResult<_> {
            before_file(&destination.path)?;
            let directory = destination.verify(session, &location)?;
            let mut stage = directory.stage_external()?;
            staged_candidate = Some(stage.stage_path());
            stage.file.write_all(&self.bytes)?;
            #[cfg(test)]
            if self.fail_after_stage {
                return Err(StoreError::Io(io::Error::other("injected pre-publication staging failure")));
            }
            checked.verify_current(session)?;
            destination.verify(session, &location)?;
            directory.verify_identity(&destination.parent)?;
            Ok(stage)
        })();
        let stage = match staged {
            Ok(stage) => stage,
            Err(error) => return Ok(failure(ExportFileFailure::NotPublished { message: error.to_string(), staged_candidate })),
        };
        // The checked exclusive helper independently rechecks the stage,
        // absence and actual published file identity/bytes. A publication
        // failure may have installed the final name; do not try to clean it up.
        let staged_candidate = stage.stage_path();
        let published = stage.publish_new_verified(destination.name(), &self.bytes, wire::MAX_PACKET_BYTES as u64);
        if let Err(error) = published {
            return Ok(failure(ExportFileFailure::PublicationUnverified { message: error.to_string(), staged_candidate }));
        }
        #[cfg(test)]
        if self.fail_after_file {
            return Ok(failure(ExportFileFailure::PublicationUnverified {
                message: "injected post-file readback uncertainty".into(),
                staged_candidate,
            }));
        }
        Ok(ExportOutcome::Published { path: destination.path, receipt, metadata })
    }
}

#[cfg(test)]
mod tests;
