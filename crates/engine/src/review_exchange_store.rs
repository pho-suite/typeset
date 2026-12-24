//! Private local Feedback v2 envelope, checked metadata planning and preview.
//! The local Review UI can use this store only after an explicit checked upgrade;
//! the legacy path remains separate. Portable import has an explicit checked UI
//! entry; no CLI/MCP exchange command or outbound runtime is added here.

use std::{
    collections::{HashSet, VecDeque},
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de};

use crate::review_exchange::{self as wire, LegacyComment, LegacyReply, Reply, SourceVersion, Status, Thread};

mod adapter;
mod export_preview;
mod import_preview;
mod issuance;
mod local_actions;
mod merge;
mod state_io;
mod validate;

pub use adapter::{
    AnchorRequest, BoundAnchorEvidence, DecisionPublication, LocalChange, LocalChangePreview, LocalDraftRequest, LocalReplyView, LocalRowView,
    PendingPreview, ReviewStoreView, UpgradePreview, UpgradeSummary, VersionedReviewView,
};
pub use export_preview::{ExportChoice, ExportFileFailure, ExportOutcome, ExportPreview, ExportRequest, ExportRow, ExportSelection};
pub use import_preview::{ImportAnchorPreview, ImportChoice, ImportPreview, ImportRecordId, ImportSampleStatus, ImportSelection};
pub use issuance::{
    IssuePlan, IssueRequest, OutboundChoice, OutboundComposition, OutboundSample, OutboundSelection, OutboundSourceStatus, OutboundThreadPreview,
    plan_issue, plan_retry_issue,
};
pub use local_actions::{
    CoreEdit, DecisionAction, DecisionPlan, LocalAnchorSample, LocalDraft, checked_local_row, plan_add_local, plan_add_local_reply, plan_adopt_core,
    plan_adopt_reply, plan_decision, plan_edit_core, plan_edit_local_reply, plan_reanchor, plan_remove_reply, plan_remove_thread,
};
pub use merge::{
    ExactAnchorSample, LegacyCandidate, LegacyChoice, LegacyDisposition, MergePlan, MergeSummary, legacy_candidates, plan_legacy, plan_v2,
};
pub use state_io::{Publication, StoreContents, StoreSnapshot, UpgradePlan};

pub const LOCAL_FORMAT: &str = "pho-typeset-local-review";
pub const LOCAL_VERSION: u32 = 2;
pub const MAX_VERSIONS: usize = 4_000;
pub const MAX_RECEIPTS: usize = 1_024;
pub const MAX_ALIASES_TOMBSTONES: usize = 2_000;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("invalid local review state: {0}")]
    Invalid(&'static str),
    #[error("review state conflict: {0}")]
    Conflict(&'static str),
    #[error(transparent)]
    Codec(#[from] wire::CodecError),
    #[error("invalid local review JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("local review storage: {0}")]
    Io(#[from] io::Error),
    #[error("local review publication uncertain: {0}; reopen the checked store before retrying")]
    Uncertain(String),
}
pub type StoreResult<T> = Result<T, StoreError>;

fn require(condition: bool, message: &'static str) -> StoreResult<()> {
    if condition { Ok(()) } else { Err(StoreError::Invalid(message)) }
}

fn conflict_unless(condition: bool, message: &'static str) -> StoreResult<()> {
    if condition { Ok(()) } else { Err(StoreError::Conflict(message)) }
}

fn required_object_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: de::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<wire::Object<T>>::deserialize(deserializer).map(|value| value.map(|wire::Object(record)| record))
}

macro_rules! bounded_objects {
    ($($name:ident: $ty:ty, $limit:path);+ $(;)?) => {
        $(fn $name<'de, D: de::Deserializer<'de>>(d: D) -> Result<Vec<$ty>, D::Error> {
            wire::bounded_objects::<D, $ty, { $limit }>(d)
        })+
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LocalDecision {
    Pending,
    Accepted,
    Rejected,
}
impl<'de> Deserialize<'de> for LocalDecision {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match String::deserialize(d)?.as_str() {
            "pending" => Ok(Self::Pending),
            "accepted" => Ok(Self::Accepted),
            "rejected" => Ok(Self::Rejected),
            value => Err(de::Error::unknown_variant(value, &["pending", "accepted", "rejected"])),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectedReply {
    pub text: String,
    #[serde(deserialize_with = "wire::required_optional")]
    pub parent: Option<u64>,
}

/// The unchanged legacy logical fields. Stable reply IDs are kept beside this projection
/// rather than inferred from indices. The local decision is a separate local-only field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub file: String,
    pub start: u64,
    pub end: u64,
    pub quote: String,
    pub text: String,
    pub resolved: bool,
    #[serde(deserialize_with = "projection_replies")]
    pub replies: Vec<ProjectedReply>,
    #[serde(deserialize_with = "wire::required_optional")]
    pub suggestion: Option<String>,
}

impl Projection {
    // Logical legacy projection for local validation/legacy fingerprint candidates.
    // This is not shared export status for an enrolled row with a local decision.
    fn portable_legacy(&self) -> LegacyComment {
        LegacyComment {
            file: self.file.clone(),
            start: self.start,
            end: self.end,
            quote: self.quote.clone(),
            text: self.text.clone(),
            resolved: self.resolved,
            replies: self.replies.iter().map(|reply| LegacyReply { text: reply.text.clone(), parent: reply.parent }).collect(),
            suggestion: self.suggestion.clone(),
        }
    }

    fn from_legacy(record: &LegacyComment) -> Self {
        Self {
            file: record.file.clone(),
            start: record.start,
            end: record.end,
            quote: record.quote.clone(),
            text: record.text.clone(),
            resolved: record.resolved,
            replies: record.replies.iter().map(|reply| ProjectedReply { text: reply.text.clone(), parent: reply.parent }).collect(),
            suggestion: record.suggestion.clone(),
        }
    }

    fn from_core(core: &Thread, replies: Vec<ProjectedReply>) -> Self {
        Self {
            file: core.anchor.path.clone(),
            start: core.anchor.start_char,
            end: core.anchor.end_char,
            quote: core.anchor.quote.clone(),
            text: core.body.clone(),
            resolved: core.status == Status::Resolved,
            replies,
            suggestion: core.proposal.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegacyLocalRecord {
    pub projection: Projection,
    pub decision: Option<LocalDecision>,
}

// Local v1 is a bare list, not a portable packet. Parse exact logical fields, including
// local decisions, without the old load() filtering or the portable decoder's dedupe.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLocalRecord {
    file: String,
    start: u64,
    end: u64,
    quote: String,
    text: String,
    resolved: bool,
    #[serde(default, deserialize_with = "wire::read_legacy_replies")]
    replies: Vec<wire::LegacyWireReply>,
    #[serde(default)]
    suggestion: Option<String>,
    #[serde(default)]
    decision: Option<LocalDecision>,
}

impl From<RawLocalRecord> for LegacyLocalRecord {
    fn from(raw: RawLocalRecord) -> Self {
        let replies = raw.replies.into_iter().map(LegacyReply::from).map(|reply| ProjectedReply { text: reply.text, parent: reply.parent }).collect();
        Self {
            projection: Projection {
                file: raw.file,
                start: raw.start,
                end: raw.end,
                quote: raw.quote,
                text: raw.text,
                resolved: raw.resolved,
                replies,
                suggestion: raw.suggestion,
            },
            decision: raw.decision,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveReply {
    pub reply_id: String,
    pub revision: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enrollment {
    pub thread_id: String,
    pub core_revision: String,
    // Same order as projection.replies and local_reply_ids, never inferred from text.
    #[serde(deserialize_with = "active_replies")]
    pub replies: Vec<ActiveReply>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalRow {
    pub local_id: String,
    #[serde(deserialize_with = "wire::required_optional")]
    pub series_id: Option<String>,
    #[serde(deserialize_with = "required_object_option")]
    pub enrollment: Option<Enrollment>,
    // An unenrolled local comment may be explicitly bound to a supplied exact
    // source sample. Enrolled rows use their active core's source tuple instead.
    #[serde(deserialize_with = "required_object_option")]
    pub local_source: Option<SourceVersion>,
    // Explicitly reopening a local proposal is not publication of shared "open"
    // status. Only needed when an unprotected row's shared core remains resolved.
    pub local_reopened: bool,
    #[serde(deserialize_with = "wire::read_object")]
    pub projection: Projection,
    #[serde(deserialize_with = "local_reply_ids")]
    pub local_reply_ids: Vec<String>,
    #[serde(deserialize_with = "wire::required_optional")]
    pub decision: Option<LocalDecision>,
}
impl LocalRow {
    pub fn protected(&self) -> bool {
        self.decision.is_some()
    }
    fn exchange_identity(&self) -> Option<(&str, &str)> {
        Some((self.series_id.as_deref()?, self.enrollment.as_ref()?.thread_id.as_str()))
    }

    /// Shared feedback status for an enrolled core, independent of the local
    /// resolved projection and the local decision. None for an unenrolled row.
    /// A prospective action must still resolve the exact current row.
    pub fn shared_status(&self, state: &LocalState) -> Option<Status> {
        let enrollment = self.enrollment.as_ref()?;
        Some(state.core(&enrollment.core_revision)?.core.status)
    }

    /// An asserted source version, never permission to access or edit the source.
    pub fn source_version<'a>(&'a self, state: &'a LocalState) -> Option<&'a SourceVersion> {
        match &self.enrollment {
            Some(enrollment) => state.core(&enrollment.core_revision)?.source.as_ref(),
            None => self.local_source.as_ref(),
        }
    }
}

/// Retain a displaced complete enrolled composition, including local provenance,
/// even if none of its versions was issued or received as one packet.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedVariant {
    pub local_id: String,
    pub series_id: String,
    #[serde(deserialize_with = "wire::read_object")]
    pub enrollment: Enrollment,
    pub local_reopened: bool,
}

/// Core/reply versions are independent; a core never embeds a reply array.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredCore {
    pub series_id: String,
    #[serde(deserialize_with = "wire::read_object")]
    pub core: Thread,
    // Preserve the declared byte length as well as path+hash for future exact re-export.
    #[serde(deserialize_with = "required_object_option")]
    pub source: Option<SourceVersion>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredReply {
    pub series_id: String,
    pub thread_id: String,
    #[serde(deserialize_with = "wire::read_object")]
    pub reply: Reply,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptThread {
    pub thread_id: String,
    pub core_revision: String,
    #[serde(deserialize_with = "active_replies")]
    pub replies: Vec<ActiveReply>,
}

/// References retain the original complete packet composition/variant and provenance
/// without storing the full feedback bodies a second time for every exchange replay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub series_id: String,
    pub exchange_id: String,
    #[serde(deserialize_with = "wire::required_optional")]
    pub previous_exchange_id: Option<String>,
    pub manifest_sha256: String,
    pub payload_sha256: String,
    #[serde(deserialize_with = "receipt_threads")]
    pub threads: Vec<ReceiptThread>,
}

impl Receipt {
    fn from_packet(packet: &wire::ExchangePacket) -> Self {
        let mut threads: Vec<_> = packet
            .threads
            .iter()
            .map(|thread| {
                let mut replies: Vec<_> =
                    thread.replies.iter().map(|reply| ActiveReply { reply_id: reply.reply_id.clone(), revision: reply.revision.clone() }).collect();
                replies.sort_unstable_by(|a, b| a.reply_id.cmp(&b.reply_id));
                ReceiptThread { thread_id: thread.thread_id.clone(), core_revision: thread.revision.clone(), replies }
            })
            .collect();
        threads.sort_unstable_by(|a, b| a.thread_id.cmp(&b.thread_id));
        Self {
            series_id: packet.series_id.clone(),
            exchange_id: packet.exchange_id.clone(),
            previous_exchange_id: packet.previous_exchange_id.clone(),
            manifest_sha256: packet.manifest_sha256.clone(),
            payload_sha256: packet.payload_sha256.clone(),
            threads,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegacyAlias {
    pub series_id: String,
    pub digest: String,
    pub local_id: String,
    #[serde(deserialize_with = "wire::read_object")]
    pub record: Projection,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplyTombstone {
    pub series_id: String,
    pub thread_id: String,
    pub reply_id: String,
    pub revision: String,
    pub local_reply_id: String,
}

/// An explicitly removed local-only reply did not have portable identity yet.
/// Retain its own stable ID, parent and exact body; never invent a wire deletion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalReplyTombstone {
    pub local_id: String,
    pub local_reply_id: String,
    #[serde(deserialize_with = "wire::required_optional")]
    pub parent_local_reply_id: Option<String>,
    pub text: String,
}

fn local_reply_ids<'de, D: de::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    wire::bounded_list::<D, String, { wire::MAX_REPLIES_PER_THREAD }>(d)
}
fn series_links<'de, D: de::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    wire::bounded_list::<D, String, { wire::MAX_THREADS }>(d)
}

bounded_objects!(
    projection_replies: ProjectedReply, wire::MAX_REPLIES_PER_THREAD;
    active_replies: ActiveReply, wire::MAX_REPLIES_PER_THREAD;
    receipt_threads: ReceiptThread, wire::MAX_THREADS;
    rows: LocalRow, wire::MAX_THREADS;
    cores: StoredCore, MAX_VERSIONS;
    reply_versions: StoredReply, MAX_VERSIONS;
    retained_variants: RetainedVariant, MAX_VERSIONS;
    receipts: Receipt, MAX_RECEIPTS;
    legacy_aliases: LegacyAlias, MAX_ALIASES_TOMBSTONES;
    reply_tombstones: ReplyTombstone, MAX_ALIASES_TOMBSTONES;
    local_reply_tombstones: LocalReplyTombstone, MAX_ALIASES_TOMBSTONES;
    raw_local_records: RawLocalRecord, wire::MAX_THREADS;
);

/// One bounded local envelope at the existing project comments-store location. Its
/// root is a private path discriminator, never part of portable export. Fields are
/// private: mutations must be planned, validated and checked against the prior state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalState {
    local_format: String,
    version: u32,
    root: PathBuf,
    #[serde(deserialize_with = "rows")]
    rows: Vec<LocalRow>,
    // Whole removed rows are tombstones; preserve their record/identity for inspection.
    #[serde(deserialize_with = "rows")]
    removed: Vec<LocalRow>,
    #[serde(deserialize_with = "series_links")]
    series_links: Vec<String>,
    #[serde(deserialize_with = "cores")]
    cores: Vec<StoredCore>,
    #[serde(deserialize_with = "reply_versions")]
    reply_versions: Vec<StoredReply>,
    #[serde(deserialize_with = "retained_variants")]
    retained_variants: Vec<RetainedVariant>,
    #[serde(deserialize_with = "receipts")]
    received: Vec<Receipt>,
    #[serde(deserialize_with = "receipts")]
    issued: Vec<Receipt>,
    #[serde(deserialize_with = "legacy_aliases")]
    legacy_aliases: Vec<LegacyAlias>,
    #[serde(deserialize_with = "reply_tombstones")]
    reply_tombstones: Vec<ReplyTombstone>,
    #[serde(deserialize_with = "local_reply_tombstones")]
    local_reply_tombstones: Vec<LocalReplyTombstone>,
}
impl LocalState {
    fn empty(root: PathBuf) -> Self {
        Self {
            local_format: LOCAL_FORMAT.into(),
            version: LOCAL_VERSION,
            root,
            rows: Vec::new(),
            removed: Vec::new(),
            series_links: Vec::new(),
            cores: Vec::new(),
            reply_versions: Vec::new(),
            retained_variants: Vec::new(),
            received: Vec::new(),
            issued: Vec::new(),
            legacy_aliases: Vec::new(),
            reply_tombstones: Vec::new(),
            local_reply_tombstones: Vec::new(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn rows(&self) -> &[LocalRow] {
        &self.rows
    }
    pub fn removed(&self) -> &[LocalRow] {
        &self.removed
    }
    pub fn series_links(&self) -> &[String] {
        &self.series_links
    }
    pub fn cores(&self) -> &[StoredCore] {
        &self.cores
    }
    pub fn reply_versions(&self) -> &[StoredReply] {
        &self.reply_versions
    }
    pub fn retained_variants(&self) -> &[RetainedVariant] {
        &self.retained_variants
    }
    pub fn received(&self) -> &[Receipt] {
        &self.received
    }
    pub fn issued(&self) -> &[Receipt] {
        &self.issued
    }
    pub fn legacy_aliases(&self) -> &[LegacyAlias] {
        &self.legacy_aliases
    }
    pub fn reply_tombstones(&self) -> &[ReplyTombstone] {
        &self.reply_tombstones
    }
    pub fn local_reply_tombstones(&self) -> &[LocalReplyTombstone] {
        &self.local_reply_tombstones
    }

    fn retain_active(&mut self, row: &LocalRow) -> StoreResult<()> {
        if let Some(enrollment) = &row.enrollment {
            let series_id = row.series_id.clone().ok_or(StoreError::Invalid("retained enrolled row has no series"))?;
            let variant =
                RetainedVariant { local_id: row.local_id.clone(), series_id, enrollment: enrollment.clone(), local_reopened: row.local_reopened };
            if !self.retained_variants.contains(&variant) {
                self.retained_variants.push(variant);
            }
        }
        Ok(())
    }

    fn all_rows(&self) -> impl Iterator<Item = &LocalRow> {
        self.rows.iter().chain(&self.removed)
    }
    fn linked(&self, series: &str) -> bool {
        self.series_links.iter().any(|known| known == series)
    }
    fn core(&self, revision: &str) -> Option<&StoredCore> {
        self.cores.iter().find(|record| record.core.revision == revision)
    }
    fn reply(&self, revision: &str) -> Option<&StoredReply> {
        self.reply_versions.iter().find(|record| record.reply.revision == revision)
    }
    fn used_ids(&self) -> HashSet<String> {
        self.all_rows()
            .flat_map(|row| std::iter::once(row.local_id.clone()).chain(row.local_reply_ids.iter().cloned()))
            .chain(self.reply_tombstones.iter().map(|tombstone| tombstone.local_reply_id.clone()))
            .chain(self.local_reply_tombstones.iter().map(|tombstone| tombstone.local_reply_id.clone()))
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(transparent)]
struct RawLocalBare(#[serde(deserialize_with = "raw_local_records")] Vec<RawLocalRecord>);

fn decode_local(bytes: &[u8], expected_root: &Path) -> StoreResult<StoreContents> {
    require(bytes.len() <= wire::MAX_PACKET_BYTES, "local store exceeds its encoded byte limit")?;
    let text = std::str::from_utf8(bytes).map_err(|_| StoreError::Invalid("local store is not valid UTF-8"))?;
    if text.trim_start_matches(|ch: char| ch.is_ascii_whitespace()).starts_with('[') {
        let raw: RawLocalBare = serde_json::from_str(text)?;
        let records: Vec<_> = raw.0.into_iter().map(LegacyLocalRecord::from).collect();
        validate::legacy_local(&records)?;
        Ok(StoreContents::Legacy(records))
    } else {
        let wire::Object(state): wire::Object<LocalState> = serde_json::from_str(text)?;
        conflict_unless(state.root.as_os_str() == expected_root.as_os_str(), "local review state belongs to another project root")?;
        validate::state(&state)?;
        Ok(StoreContents::Versioned(Box::new(state)))
    }
}

fn encode_local(state: &LocalState) -> StoreResult<Vec<u8>> {
    // The serialized output is bounded before any caller obtains bytes for publication.
    let bytes = wire::encode_bounded(state)?;
    validate::state(state)?;
    Ok(bytes)
}

/// Deterministic planning consumes caller-supplied IDs; only generate() invokes the
/// separately approved OS entropy source. No fallback, silent reuse or skipped collision.
#[derive(Clone, Debug)]
pub struct IdPool {
    ids: VecDeque<String>,
}
impl IdPool {
    pub fn from_ids(ids: Vec<String>) -> StoreResult<Self> {
        require(ids.len() <= wire::MAX_THREADS + wire::MAX_REPLIES + 1, "too many proposed local identifiers")?;
        let mut distinct = HashSet::new();
        for id in &ids {
            wire::validate_id(id)?;
            require(distinct.insert(id), "duplicate proposed local identifier")?;
        }
        Ok(Self { ids: ids.into() })
    }

    pub fn generate(count: usize) -> StoreResult<Self> {
        require(count <= wire::MAX_THREADS + wire::MAX_REPLIES + 1, "too many proposed local identifiers")?;
        let ids = (0..count).map(|_| wire::new_id()).collect::<Result<Vec<_>, _>>()?;
        Self::from_ids(ids)
    }

    fn allocator(self, state: &LocalState) -> Allocator {
        Allocator { ids: self.ids, used: state.used_ids() }
    }
}

struct Allocator {
    ids: VecDeque<String>,
    used: HashSet<String>,
}
impl Allocator {
    fn take(&mut self) -> StoreResult<String> {
        let id = self.ids.pop_front().ok_or(StoreError::Invalid("not enough proposed local identifiers"))?;
        conflict_unless(self.used.insert(id.clone()), "proposed local identifier collides with existing state")?;
        Ok(id)
    }

    fn row(
        &mut self,
        projection: Projection,
        decision: Option<LocalDecision>,
        series_id: Option<String>,
        enrollment: Option<Enrollment>,
    ) -> StoreResult<LocalRow> {
        let local_id = self.take()?;
        let local_reply_ids = (0..projection.replies.len()).map(|_| self.take()).collect::<StoreResult<Vec<_>>>()?;
        Ok(LocalRow { local_id, series_id, enrollment, local_source: None, local_reopened: false, projection, local_reply_ids, decision })
    }
}

fn migrate(root: PathBuf, records: &[LegacyLocalRecord], ids: IdPool) -> StoreResult<(LocalState, Allocator)> {
    validate::legacy_local(records)?;
    let mut next = LocalState::empty(root);
    let mut allocator = ids.allocator(&next);
    for record in records {
        // Do not collapse even identical local records, relabel a historical source,
        // change a local decision, reorder replies or invent a portable enrollment.
        next.rows.push(allocator.row(record.projection.clone(), record.decision, None, None)?);
    }
    encode_local(&next)?;
    Ok((next, allocator))
}

#[cfg(test)]
mod tests;
