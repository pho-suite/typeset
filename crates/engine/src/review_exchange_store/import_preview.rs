//! Checked portable import selection and one-shot metadata preview. The explicit
//! UI transfers its pinned Manage view. Packet paths are data, not filesystem
//! authority. Only explicitly selected, exactly indexed sources may be sampled.

use std::{collections::BTreeMap, path::Component};

use crate::{
    Session,
    history_io::{CheckedFile, Directory, RootIdentity},
    review_source,
};

use super::{adapter, *};

/// Validate the user-picked literal local path before any open/canonical lookup:
/// an absolute nonlinked drive/root path, no traversal, UNC/device/ADS aliases.
/// Extension is not authority; the strict portable codec verifies the content.
pub(super) fn checked_picker_path(path: &Path) -> StoreResult<PathBuf> {
    require(path.is_absolute(), "choose an absolute local review packet path")?;
    require(
        path.to_str().is_some_and(|text| text.len() <= wire::MAX_PATH_BYTES && !text.ends_with(['/', '\\']) && !text.chars().any(char::is_control)),
        "invalid or oversized picked review packet path",
    )?;
    for part in path.components() {
        match part {
            Component::Normal(name) => wire::validate_path(name.to_str().ok_or(StoreError::Invalid("packet path is not UTF-8"))?)?,
            Component::CurDir | Component::ParentDir => return Err(StoreError::Invalid("review packet path contains traversal")),
            _ => (),
        }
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
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_)) => (),
            _ => return Err(StoreError::Invalid("only local drive review packet paths are supported")),
        }
    }
    require(path.file_name().is_some(), "choose a regular packet file, not a directory")?;
    Ok(path.to_owned())
}

/// The actual checked chosen directory/regular-file handles remain live even on
/// Unix unlink/recreate. Do not authorize a same-byte replacement or a different
/// same-named real parent. No automatic discovery of neighbouring files.
struct CheckedPacket {
    path: PathBuf,
    parent_pin: RootIdentity,
    file_pin: RootIdentity,
    file: CheckedFile,
    packet: wire::DecodedPacket,
}
impl CheckedPacket {
    fn open(path: &Path) -> StoreResult<Self> {
        let path = checked_picker_path(path)?;
        let parent = Directory::open(path.parent().ok_or(StoreError::Invalid("packet parent is unavailable"))?)?;
        let parent_pin = parent.pin_identity()?;
        let name = path.file_name().ok_or(StoreError::Invalid("packet filename is unavailable"))?;
        let file_pin = parent.pin_regular(name)?;
        let file = parent.read_pinned(name, wire::MAX_PACKET_BYTES as u64, Some(&file_pin))?;
        parent.verify_identity(&parent_pin)?;
        // Strict portable format, count, text, path/graph/revision/digest checks
        // before a project source path can be considered for sampling.
        let packet = wire::decode(&file.bytes)?;
        Ok(Self { path, parent_pin, file_pin, file, packet })
    }

    fn verify(&self) -> StoreResult<()> {
        let parent = Directory::open(self.path.parent().ok_or(StoreError::Invalid("packet parent is unavailable"))?)?;
        parent.verify_identity(&self.parent_pin)?;
        let name = self.path.file_name().ok_or(StoreError::Invalid("packet filename is unavailable"))?;
        let current = parent.read_pinned(name, wire::MAX_PACKET_BYTES as u64, Some(&self.file_pin))?;
        parent.verify_identity(&self.parent_pin)?;
        conflict_unless(current.matches(&self.file), "selected review packet changed; choose it again")?;
        conflict_unless(wire::decode(&current.bytes)? == self.packet, "review packet no longer decodes to the exact selected data")
    }
}

/// Exact series/link choice for either format. A v2 packet's series must equal
/// the chosen series, not be silently reassigned. Every new v1 row requires
/// an explicit association/copy choice, with no inferred historical version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportChoice {
    V2 { series_id: String, link_new_series: bool },
    Legacy { series_id: String, link_new_series: bool, choices: Vec<LegacyChoice> },
}
impl ImportChoice {
    fn validate(&self, state: &LocalState, packet: &wire::DecodedPacket) -> StoreResult<()> {
        let (series, link) = match (self, packet) {
            (Self::V2 { series_id, link_new_series }, wire::DecodedPacket::V2(packet)) => {
                conflict_unless(series_id == &packet.series_id, "explicitly link the exact selected v2 series")?;
                (series_id, *link_new_series)
            }
            (Self::Legacy { series_id, link_new_series, .. }, wire::DecodedPacket::Legacy(_)) => (series_id, *link_new_series),
            _ => return Err(StoreError::Conflict("the chosen import format does not match the checked packet")),
        };
        wire::validate_id(series)?;
        conflict_unless(state.linked(series) || link, "series must be explicitly linked to this project")
    }

    fn plan(&self, before: &LocalState, packet: &wire::DecodedPacket, evidence: &[ExactAnchorSample], ids: IdPool) -> StoreResult<MergePlan> {
        self.validate(before, packet)?;
        match (self, packet) {
            (Self::V2 { link_new_series, .. }, wire::DecodedPacket::V2(packet)) => plan_v2(before, packet, *link_new_series, evidence, ids),
            (Self::Legacy { series_id, link_new_series, choices }, wire::DecodedPacket::Legacy(records)) => {
                require(evidence.is_empty(), "legacy imports cannot gain a historical source version")?;
                plan_legacy(before, series_id, records, *link_new_series, choices, ids)
            }
            _ => Err(StoreError::Conflict("the chosen import format does not match the checked packet")),
        }
    }
}

/// A literal source inspection is local metadata about a sample, never a
/// persisted source binding or permission to jump/accept/reanchor. A historical
/// or detached record can still be imported as non-actionable metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportSampleStatus {
    NotSampled,
    Unavailable { reason: String },
    Sampled { current: SourceVersion, dirty: bool, version_match: wire::AnchorMatch, literal_range: wire::AnchorMatch },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportRecordId {
    V2 { thread_id: String, core_revision: String },
    Legacy { digest: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportAnchorPreview {
    pub record: ImportRecordId,
    pub path: String,
    pub declared_version: Option<SourceVersion>,
    pub status: ImportSampleStatus,
}

struct SourcePins {
    parent: RootIdentity,
    file: RootIdentity,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct SourceObservation {
    path: PathBuf,
    saved_byte_len: u64,
    saved_sha256: String,
    current: SourceVersion,
    dirty: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Observation {
    Available(SourceObservation),
    Unavailable(String),
}
struct PathEvidence {
    relative: String,
    observation: Observation,
    pins: Option<SourcePins>,
}
struct CachedSample {
    evidence: PathEvidence,
    text: Option<String>,
    charge: u64,
}

fn source_error(error: crate::EngineError) -> StoreError {
    StoreError::Io(io::Error::other(error.to_string()))
}

/// Use the same *literal exact indexed* source policy and checked root as Review,
/// then descriptor-relative parent/file identities. Read the saved source once
/// through the retained pin (including on a same-byte replacement at Confirm).
/// The factored B1 baseline check is shared, never a second disk/source read.
fn sample_source(session: &Session, relative: &str, limit: u64, expected: Option<&SourcePins>) -> StoreResult<(SourcePins, adapter::CurrentSource)> {
    wire::validate_path(relative)?;
    let _guard = session.review_project_guard().map_err(source_error)?;
    let project = session.project().ok_or(StoreError::Conflict("open a project before sampling review source"))?;
    let path = review_source::indexed_path(project, relative).map_err(source_error)?;
    conflict_unless(!session.has_pending_draft(&path), "resolve pending recovery before sampling review source")?;
    let root_pin = session.review_root_pin.as_ref().ok_or(StoreError::Conflict("checked review project root is unavailable"))?;
    let directory = Directory::open(project.root())?;
    directory.verify_file_identity(root_pin)?;
    let relative = Path::new(relative);
    let parent = directory.subdirectory(relative.parent().ok_or(StoreError::Invalid("review source parent is unavailable"))?)?;
    let name = relative.file_name().ok_or(StoreError::Invalid("review source filename is unavailable"))?;
    let pins = if let Some(expected) = expected {
        parent.verify_identity(&expected.parent)?;
        SourcePins { parent: expected.parent.try_clone()?, file: expected.file.try_clone()? }
    } else {
        SourcePins { parent: parent.pin_identity()?, file: parent.pin_regular(name)? }
    };
    let checked = parent.read_pinned(name, limit.min(wire::MAX_SOURCE_BYTES), Some(&pins.file))?;
    parent.verify_identity(&pins.parent)?;
    directory.verify_file_identity(root_pin)?;
    let disk = String::from_utf8(checked.bytes).map_err(|_| StoreError::Invalid("selected review source is not UTF-8"))?;
    let text =
        adapter::current_from_checked_disk(session, relative.to_str().ok_or(StoreError::Invalid("invalid review source path"))?, path, disk, limit)?;
    Ok((pins, text))
}

pub(super) struct SampleBatch {
    paths: Vec<PathEvidence>,
    pub(super) anchors: Vec<ImportAnchorPreview>,
    proofs: Vec<ExactAnchorSample>,
    pub(super) outbound_proofs: BTreeMap<String, (LocalAnchorSample, bool)>,
}
impl SampleBatch {
    pub(super) fn same_observations(&self, current: &Self) -> bool {
        self.paths.len() == current.paths.len()
            && self.paths.iter().zip(&current.paths).all(|(a, b)| a.relative == b.relative && a.observation == b.observation)
            && self.anchors == current.anchors
            && self.proofs == current.proofs
            && self.outbound_proofs == current.outbound_proofs
    }
}

pub(super) fn selected_paths(packet: &wire::DecodedPacket, requested: &[String]) -> StoreResult<Vec<String>> {
    require(requested.len() <= wire::MAX_THREADS, "too many selected review source paths")?;
    let referenced: HashSet<&str> = match packet {
        wire::DecodedPacket::V2(packet) => packet.threads.iter().map(|thread| thread.anchor.path.as_str()).collect(),
        wire::DecodedPacket::Legacy(records) => records.iter().map(|record| record.file.as_str()).collect(),
    };
    let mut seen = HashSet::new();
    for path in requested {
        wire::validate_path(path)?;
        conflict_unless(referenced.contains(path.as_str()), "selected sample path is not referenced in this review packet")?;
        require(seen.insert(path.as_str()), "duplicate selected review source path")?;
    }
    let mut sorted = requested.to_vec();
    sorted.sort_unstable();
    Ok(sorted)
}

fn charge(remaining: &mut u64, bytes: u64) -> StoreResult<()> {
    require(bytes <= *remaining, "aggregate review source sample limit exceeded")?;
    *remaining -= bytes;
    Ok(())
}

fn samples_for(session: &Session, packet: &wire::DecodedPacket, requested: &[String], expected: Option<&SampleBatch>) -> StoreResult<SampleBatch> {
    samples_with_budget(session, packet, requested, expected, adapter::MAX_SAMPLE_BYTES)
}

/// Share the same guarded reads, lifetime pins, availability and charged
/// literal checks. Outbound uses the equivalent local exact-anchor proof rather
/// than the import-specific immutable revision proof; never create both passes.
pub(super) fn outbound_samples(
    session: &Session,
    packet: &wire::DecodedPacket,
    requested: &[String],
    expected: Option<&SampleBatch>,
) -> StoreResult<SampleBatch> {
    sample_batch(session, packet, requested, expected, adapter::MAX_SAMPLE_BYTES, true)
}

fn samples_with_budget(
    session: &Session,
    packet: &wire::DecodedPacket,
    requested: &[String],
    expected: Option<&SampleBatch>,
    remaining: u64,
) -> StoreResult<SampleBatch> {
    sample_batch(session, packet, requested, expected, remaining, false)
}

fn sample_batch(
    session: &Session,
    packet: &wire::DecodedPacket,
    requested: &[String],
    expected: Option<&SampleBatch>,
    mut remaining: u64,
    outbound: bool,
) -> StoreResult<SampleBatch> {
    let mut cache = BTreeMap::new();
    // Every chosen path is inspected once, no paths discovered or opened from
    // the local store or the packet other than the explicitly requested subset.
    for path in requested {
        require(remaining > 0, "aggregate review source sample limit exceeded")?;
        let limit = remaining.min(wire::MAX_SOURCE_BYTES);
        let pins = expected.and_then(|batch| batch.paths.iter().find(|evidence| evidence.relative == *path)).and_then(|prior| prior.pins.as_ref());
        let sample = match sample_source(session, path, limit, pins) {
            Ok((pins, source)) => {
                let size = source.saved_byte_len.max(source.text.len() as u64).max(1);
                charge(&mut remaining, size)?;
                let current =
                    SourceVersion { path: path.clone(), byte_len: source.text.len() as u64, sha256: wire::source_digest(source.text.as_bytes()) };
                let observation = SourceObservation {
                    path: source.path,
                    saved_byte_len: source.saved_byte_len,
                    saved_sha256: source.saved_sha256,
                    current,
                    dirty: source.dirty,
                };
                CachedSample {
                    evidence: PathEvidence { relative: path.clone(), observation: Observation::Available(observation), pins: Some(pins) },
                    text: Some(source.text),
                    charge: size,
                }
            }
            Err(error) => {
                // A failed read may already have consumed its requested byte
                // limit (invalid UTF-8, a changed original, etc). Charge that
                // entire allowance, not zero, and never retry in this sample.
                charge(&mut remaining, limit)?;
                CachedSample {
                    evidence: PathEvidence { relative: path.clone(), observation: Observation::Unavailable(error.to_string()), pins: None },
                    text: None,
                    charge: 0,
                }
            }
        };
        cache.insert(path.as_str(), sample);
    }
    let mut anchors = Vec::new();
    let mut proofs = Vec::new();
    let mut outbound_proofs = BTreeMap::new();
    let mut inspect = |remaining: &mut u64,
                       record: ImportRecordId,
                       path: &str,
                       start: u64,
                       end: u64,
                       quote: &str,
                       declared: Option<&SourceVersion>|
     -> StoreResult<ImportSampleStatus> {
        let status = match cache.get(path) {
            None => ImportSampleStatus::NotSampled,
            Some(cached) => match &cached.evidence.observation {
                Observation::Unavailable(reason) => ImportSampleStatus::Unavailable { reason: reason.clone() },
                Observation::Available(observation) => {
                    // Every repeated anchor check is also charged against the
                    // sampled-work budget; never scan an 8 MiB text 500 times.
                    charge(remaining, cached.charge)?;
                    let text = cached.text.as_deref().ok_or(StoreError::Invalid("missing checked sampled source"))?;
                    let literal_range = wire::match_sample_range(start, end, quote, text);
                    let version_match = match declared {
                        None => wire::AnchorMatch::Detached,
                        Some(version) if version == &observation.current => literal_range,
                        Some(_) => wire::AnchorMatch::ChangedVersion,
                    };
                    ImportSampleStatus::Sampled { current: observation.current.clone(), dirty: observation.dirty, version_match, literal_range }
                }
            },
        };
        anchors.push(ImportAnchorPreview { record, path: path.to_owned(), declared_version: declared.cloned(), status: status.clone() });
        Ok(status)
    };
    match packet {
        wire::DecodedPacket::V2(packet) => {
            for thread in &packet.threads {
                let anchor = &thread.anchor;
                let declared = anchor
                    .source_sha256
                    .as_ref()
                    .and_then(|digest| packet.source_versions.iter().find(|version| version.path == anchor.path && version.sha256 == *digest));
                let status = inspect(
                    &mut remaining,
                    ImportRecordId::V2 { thread_id: thread.thread_id.clone(), core_revision: thread.revision.clone() },
                    &anchor.path,
                    anchor.start_char,
                    anchor.end_char,
                    &anchor.quote,
                    declared,
                )?;
                if matches!(status, ImportSampleStatus::Sampled { version_match: wire::AnchorMatch::Exact, .. }) {
                    let source = declared.ok_or(StoreError::Invalid("exact v2 sample missing declared source"))?;
                    let cached = cache.get(anchor.path.as_str()).ok_or(StoreError::Invalid("exact v2 sample missing cached source"))?;
                    // ExactAnchorSample verifies canonical revision/source and
                    // unique range again. Charge its second bounded pass BEFORE
                    // doing the work, not merely after accumulating all proofs.
                    charge(&mut remaining, cached.charge)?;
                    let text = cached.text.as_deref().ok_or(StoreError::Invalid("exact v2 sample missing text"))?;
                    if outbound {
                        let sample = LocalAnchorSample::from_sample(&anchor.path, anchor.start_char, anchor.end_char, &anchor.quote, text)?;
                        conflict_unless(
                            sample.version() == source && sample.anchor() == anchor,
                            "outbound exact sample differs from selected tuple",
                        )?;
                        let ImportSampleStatus::Sampled { dirty, .. } = status else { unreachable!("exact sample") };
                        outbound_proofs.insert(thread.thread_id.clone(), (sample, dirty));
                    } else {
                        proofs.push(ExactAnchorSample::from_sample(&packet.series_id, thread, source, text)?);
                    }
                }
            }
        }
        wire::DecodedPacket::Legacy(records) => {
            for record in records {
                inspect(
                    &mut remaining,
                    ImportRecordId::Legacy { digest: wire::legacy_digest(record) },
                    &record.file,
                    record.start,
                    record.end,
                    &record.quote,
                    None,
                )?;
            }
        }
    }
    Ok(SampleBatch { paths: cache.into_values().map(|sample| sample.evidence).collect(), anchors, proofs, outbound_proofs })
}

/// Explicit packet selection plus the actual pinned versioned local store. A read
/// only selection never upgrades a raw/missing store or samples source implicitly.
pub struct ImportSelection {
    snapshot: StoreSnapshot,
    packet: CheckedPacket,
    revision: u64,
    main: PathBuf,
}
impl ImportSelection {
    pub fn open(session: &Session, path: &Path, live_ui_acceptance: bool) -> StoreResult<Self> {
        adapter::no_live_acceptance(session, live_ui_acceptance)?;
        let packet = CheckedPacket::open(path)?;
        let snapshot = StoreSnapshot::load(session)?;
        Self::from_checked(session, snapshot, packet)
    }

    /// The actual runtime transfers its pre-picker checked Manage snapshot.
    /// The same file/parent identity stays pinned until Confirm or cancellation.
    pub(super) fn with_snapshot(session: &Session, path: &Path, snapshot: StoreSnapshot, live_ui_acceptance: bool) -> StoreResult<Self> {
        adapter::no_live_acceptance(session, live_ui_acceptance)?;
        snapshot.verify_current(session)?;
        let packet = CheckedPacket::open(path)?;
        snapshot.verify_current(session)?;
        Self::from_checked(session, snapshot, packet)
    }

    fn from_checked(session: &Session, snapshot: StoreSnapshot, packet: CheckedPacket) -> StoreResult<Self> {
        conflict_unless(matches!(snapshot.contents(), StoreContents::Versioned(_)), "upgrade the review store explicitly before importing")?;
        let main = session.project().ok_or(StoreError::Conflict("open a project before importing feedback"))?.main().to_owned();
        Ok(Self { snapshot, packet, revision: session.revision(), main })
    }

    pub fn path(&self) -> &Path {
        &self.packet.path
    }
    pub fn packet(&self) -> &wire::DecodedPacket {
        &self.packet.packet
    }
    pub fn state(&self) -> &LocalState {
        let StoreContents::Versioned(state) = self.snapshot.contents() else { unreachable!("checked import has a versioned local store") };
        state
    }
    fn verify(&self, session: &Session, live_ui_acceptance: bool) -> StoreResult<()> {
        adapter::no_live_acceptance(session, live_ui_acceptance)?;
        conflict_unless(
            session.revision() == self.revision && session.project().is_some_and(|project| project.main() == self.main),
            "project or editor revision changed; reopen the import preview",
        )?;
        self.packet.verify()?;
        self.snapshot.verify_current(session)
    }

    pub fn legacy_candidates(&self, session: &Session, series: &str, live_ui_acceptance: bool) -> StoreResult<Vec<LegacyCandidate>> {
        self.verify(session, live_ui_acceptance)?;
        let wire::DecodedPacket::Legacy(records) = self.packet() else { return Err(StoreError::Conflict("the checked packet is not legacy")) };
        legacy_candidates(self.state(), series, records)
    }

    pub fn prepare(
        self,
        session: &Session,
        choice: ImportChoice,
        sample_paths: &[String],
        ids: IdPool,
        live_ui_acceptance: bool,
    ) -> StoreResult<ImportPreview> {
        self.verify(session, live_ui_acceptance)?;
        choice.validate(self.state(), self.packet())?;
        let requested = selected_paths(self.packet(), sample_paths)?;
        // The legacy plan is independent of samples: fail on an invalid/missing
        // per-row choice before doing any source reads at all.
        let legacy = if matches!(self.packet(), wire::DecodedPacket::Legacy(_)) {
            Some(choice.plan(self.state(), self.packet(), &[], ids.clone())?)
        } else {
            None
        };
        let samples = samples_for(session, self.packet(), &requested, None)?;
        let plan = match legacy {
            Some(plan) => plan,
            None => choice.plan(self.state(), self.packet(), &samples.proofs, ids.clone())?,
        };
        self.verify(session, live_ui_acceptance)?;
        Ok(ImportPreview { selection: self, choice, requested, ids, samples, plan })
    }
}

/// Consumes the actual selection and all sampled source/file pins. Dropping is
/// Cancel. Confirm consumes the preview even on stale/uncertain error; never
/// retry the old plan, and never treat a sample as an Accept authorization.
pub struct ImportPreview {
    selection: ImportSelection,
    choice: ImportChoice,
    requested: Vec<String>,
    ids: IdPool,
    samples: SampleBatch,
    plan: MergePlan,
}
impl ImportPreview {
    pub fn path(&self) -> &Path {
        self.selection.path()
    }
    pub fn packet(&self) -> &wire::DecodedPacket {
        self.selection.packet()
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
    pub fn anchors(&self) -> &[ImportAnchorPreview] {
        &self.samples.anchors
    }
    pub fn confirm(self, session: &Session, live_ui_acceptance: bool) -> StoreResult<Publication> {
        self.selection.verify(session, live_ui_acceptance)?;
        let current = samples_for(session, self.selection.packet(), &self.requested, Some(&self.samples))?;
        conflict_unless(self.samples.same_observations(&current), "selected review source sample changed; reopen the import preview")?;
        let fresh = self.choice.plan(self.selection.state(), self.selection.packet(), &current.proofs, self.ids)?;
        conflict_unless(
            fresh.before() == self.plan.before() && fresh.after() == self.plan.after() && fresh.summary() == self.plan.summary(),
            "deterministic review merge plan changed; reopen the import preview",
        )?;
        self.selection.verify(session, live_ui_acceptance)?;
        // The existing checked publisher repeats exact root/state/file/lock/bytes
        // checks and consumes the same metadata-only plan. A post-publication
        // uncertain result is not retried by this adapter.
        self.selection.snapshot.publish_merge(session, self.plan)
    }
}

#[cfg(test)]
mod tests;
