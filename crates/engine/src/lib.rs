//! The PHO Typeset session: projects, open documents, builds, diagnostics and SyncTeX.
//!
//! Every user-visible action that is not a plain text edit is exposed as a command with a stable
//! id and JSON parameters. The GUI and the CLI use the same engine.

#![forbid(unsafe_code)]

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

use pho_typeset_bib::Bibliography;
use pho_typeset_build::{BuildError, BuildOutcome, BuildPlan, Toolchain};
use pho_typeset_log::{Diagnostic, Severity};
use pho_typeset_project::{Engine, FileKind, Project, ProjectError};
use pho_typeset_synctex::{ForwardPoint, InversePoint, SyncIndex, SyncResult};
use serde_json::{Value, json};

mod ai;
mod ai_grant;
pub mod archive;
mod assist;
mod bibimport;
mod build_publication;
mod completion;
mod doi;
#[cfg(test)]
mod fac1a_baseline;
mod git;
mod headings;
mod history;
mod history_io;
pub mod local_bib;
mod local_bib_import;
#[cfg(target_os = "linux")]
pub mod project_copy;
pub use local_bib_import::LocalBibImportPlan;
#[doc(hidden)]
pub mod asset_boundary;
mod citation_insert;
pub use citation_insert::CitationInsertTarget;
mod citation_rename;
mod label_completion;
mod latex_navigation;
mod nav;
mod outline;
mod pdf_fingerprint;
pub mod pdf_preview;
mod preflight;
mod project_word_count;
mod provider;
mod recovery;
mod references;
pub mod review_exchange;
pub mod review_exchange_store;
mod review_source;
mod rewrite;
mod save_event;
mod search;
mod setup;
mod slides;
mod spell;
mod structures;
pub mod table_boundary;
mod tables;
mod tex_lexer;
mod typst_word_count;
mod word_count;
pub use project_word_count::{
    ProjectSourceCounts, ProjectWordCount, ProjectWordCountFile, ProjectWordCountLimits, ProjectWordCountNotice, ProjectWordCountReason,
};
pub use word_count::{LatexSectionReport, SectionSourceCounts, SectionSourceKind, SectionSourceReport, SectionSourceRow};
mod zipread;
mod zotero;
use recovery::{Draft, Recovery};
pub use review_source::{ReviewEditToken, ReviewProjectGuard, publish_legacy_review_export, read_review_state_file};
// Typed in-process UI Save route, not a public command/transport.
#[doc(hidden)]
pub use save_event::{VerifiedSaveEvent, VerifiedSaveOrigin, VerifiedSaveOutcome};
pub use search::{PatternError, SearchHit, SearchReport};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("no project is open")]
    NoProject,
    #[error("expected non-empty, single-line search text up to 4096 bytes")]
    InvalidProjectSearchQuery,
    #[error("search result is stale or unavailable; search again")]
    StaleSearchResult,
    #[error("The reference location changed. Find references again.")]
    SemanticReferenceStale,
    #[error("The citation rename preview is no longer current. Preview it again.")]
    CitationRenameStale,
    #[error("Checked citation rename requires a LaTeX-only project; Typst sources are present.")]
    CitationRenameMixed,
    #[error("The source citation key must have one unique bibliography definition.")]
    CitationRenameMissingDefinition,
    #[error("Open a checked LaTeX source before inserting a citation.")]
    CitationInsertUnavailable,
    #[error("The citation insertion target changed. Open the citation picker again.")]
    CitationInsertStale,
    #[error("Choose an exact unique literal citation key from the checked bibliography.")]
    CitationInsertKey,
    #[error("Citation suggestion changed. Reopen suggestions or refresh the project.")]
    CitationCompletionStale,
    #[error("unsaved search input exceeds 64 MiB")]
    ProjectSearchBufferLimit,
    #[error("save or discard your unsaved changes before opening another project")]
    UnsavedChanges,
    #[error("could not update recovery files: {0}")]
    Recovery(#[source] std::io::Error),
    #[error("reference source verified on disk at {path}: {detail}")]
    LocalReferenceSavePartial { path: PathBuf, recovery_unverified: bool, detail: String },
    #[error("{0} changed on disk; the draft was kept. Copy it elsewhere before discarding it.")]
    SourceChanged(PathBuf),
    #[error("restore or discard the saved recovery draft before editing this file")]
    PendingRecovery,
    #[error("build requires explicit confirmation that the project is trusted")]
    UntrustedProject,
    #[error("{0}")]
    Project(#[from] ProjectError),
    #[error("{0}")]
    Build(#[from] BuildError),
    #[error("{0}")]
    Io(String),
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
    #[error("invalid parameters for `{cmd}`: {message}")]
    BadParams { cmd: String, message: String },
}

pub type Result<T> = std::result::Result<T, EngineError>;

const MAX_RANGE_REPLACEMENT_CHARS: usize = 12_000;

#[derive(Debug)]
pub struct Document {
    pub path: PathBuf,
    pub relative: String,
    pub text: String,
    pub dirty: bool,
    original: String,
}

/// One buffer replacement, with the text it replaces, so it can be applied or reverted.
#[derive(Clone)]
pub struct BufferEdit {
    pub path: PathBuf,
    pub before: String,
    pub after: String,
}

/// A set of buffer edits applied atomically at one revision; reverting swaps before/after.
#[derive(Clone)]
pub struct Transaction {
    pub edits: Vec<BufferEdit>,
    pub revision: u64,
}

/// Raw table commands keep their legacy generic Undo. Checked structured
/// edits are kind-sealed and can only undo through their own receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StructuredTransactionKind {
    RawTable(u64),
    CheckedTable(u64),
    CheckedCaption(u64),
    CheckedAsset(u64),
    CheckedFormula(u64),
    CheckedAgent(u64),
}

/// Which compiler a build asks for; `Retex` is opt-in and has no fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    External,
    Retex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildStatus {
    Idle,
    Running,
    Cancelling,
    Succeeded,
    Failed,
    Cancelled,
}

impl BuildStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Ready",
            Self::Running => "Compiling…",
            Self::Cancelling => "Stopping compiling…",
            Self::Succeeded => "Compiled",
            Self::Failed => "Compiling failed",
            Self::Cancelled => "Compiling stopped",
        }
    }

    pub fn is_running(self) -> bool {
        matches!(self, Self::Running | Self::Cancelling)
    }
}

struct AiJob {
    scope: Arc<ai_grant::RequestScope>,
    rx: Receiver<std::result::Result<String, String>>,
    cancel: Arc<AtomicBool>,
}

impl Drop for AiJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

struct GitJob {
    rx: Receiver<std::result::Result<String, String>>,
    cancel: Arc<AtomicBool>,
}

/// Bounded F01 input evidence for one accepted build request. These samples
/// do not prove an immutable compiler snapshot or exclude external ABA edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildInputEvidence {
    Complete(String),
    Changed,
    InputsUnavailable,
}

impl BuildInputEvidence {
    fn sample(session: &Session) -> Self {
        match session.pdf_source_fingerprint() {
            Ok(value) if !value.is_empty() => Self::Complete(value),
            _ => Self::InputsUnavailable,
        }
    }

    fn at_queued_spawn(&self, session: &Session) -> Self {
        self.compare_spawn(Self::sample(session))
    }

    /// The successful current owner receives one more bounded sample only while
    /// its evidence is still complete. A mismatch or unavailable input observed
    /// at either boundary is sticky; this cannot detect transient post-spawn ABA.
    fn at_completion(&self, session: &Session) -> Self {
        if matches!(self, Self::Complete(_)) { self.compare_spawn(Self::sample(session)) } else { self.clone() }
    }

    fn compare_spawn(&self, current: Self) -> Self {
        match (self, current) {
            (Self::Changed, _) => Self::Changed,
            (Self::Complete(accepted), Self::Complete(current)) if !accepted.is_empty() && !current.is_empty() => {
                if accepted == &current {
                    Self::Complete(current)
                } else {
                    Self::Changed
                }
            }
            _ => Self::InputsUnavailable,
        }
    }
}

/// One-shot receipt created only by successful publication of the exact active owner.
pub struct AcceptedBuildEvidence {
    id: u64,
    inputs: BuildInputEvidence,
}

impl AcceptedBuildEvidence {
    pub fn into_parts(self) -> (u64, BuildInputEvidence) {
        (self.id, self.inputs)
    }
}

struct BuildJob {
    id: u64,
    authority: Arc<build_publication::Authority>,
    input_evidence: BuildInputEvidence,
    rx: Receiver<build_publication::PreparedJob>,
    /// Short progress lines from the retex worker; the external build sends none.
    progress: Receiver<String>,
    cancel: Arc<AtomicBool>,
}

impl Drop for BuildJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

type CitationCounts = std::collections::BTreeMap<String, u64>;
/// One unopened file's citation counts, with the mtime/length they were read at.
type BibUsageFile = (Option<std::time::SystemTime>, u64, CitationCounts, preflight::CitationCoverage);

/// A build the scheduler can run: the external toolchain's plan or the retex worker's.
enum BuildRun {
    External(BuildPlan),
    Retex(RetexPlan),
}

struct RetexPlan {
    root: PathBuf,
    main: String,
    pdf_path: PathBuf,
    log_path: PathBuf,
    synctex_path: PathBuf,
    timeout: Option<Duration>,
}

#[derive(Clone, Debug)]
pub struct BuildReport {
    pub id: u64,
    pub success: bool,
    pub cancelled: bool,
    /// The backend's own time limit stopped the build (not a user cancel).
    pub timed_out: bool,
    pub duration: Duration,
    pub pdf: Option<PathBuf>,
    pub synctex: Option<SyncIndex>,
    /// The retex build's language-server record, when the backend provides one.
    pub symbols: Option<Value>,
    pub diagnostics: Vec<Diagnostic>,
    pub log: String,
    pub command: String,
    pub error: Option<String>,
}

/// The shortest time between two history snapshots that autosave takes. Explicit saves always
/// take one.
pub const AUTOSAVE_HISTORY_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// A read-only, bounded sample of current project source, including checked dirty buffers.
pub struct HistoryCurrentFiles {
    pub files: Vec<(PathBuf, String)>,
    pub dirty_files: usize,
}

/// Exact checked bibliography projection for a fresh read-only request.
/// Never replaces the editor's cached bibliography or completion index.
#[derive(Default)]
struct CheckedBibEvidence {
    locations: std::collections::BTreeMap<String, Vec<(Arc<Path>, u32)>>,
    source_digests: std::collections::BTreeMap<PathBuf, String>,
}

/// One exact interactive citation request, not a grant to apply its choices.
/// The repeated UI frame uses this snapshot; explicit completion and apply
/// always re-read the checked bibliography.
struct InteractiveCitationCompletion {
    path: PathBuf,
    text: String,
    cursor: usize,
    revision: u64,
    names: Vec<String>,
}

pub struct Session {
    project: Option<Project>,
    documents: Vec<Document>,
    recovery_dir: Option<PathBuf>,
    recovery: Option<Recovery>,
    recovery_dirty: bool,
    last_transaction: Option<Transaction>,
    last_structured_transaction: Option<StructuredTransactionKind>,
    last_review_receipt: Option<u64>,
    local_reference: Option<local_bib_import::LocalReferencePending>,
    /// A verified source Save must never be retried as a recovery-state write after an
    /// uncertain checkpoint. Restart to inspect the retained checked recovery record.
    reference_cleanup_unverified: Option<PathBuf>,
    /// After discarding a reference draft, keep its projection on the checked read
    /// boundary for this project session, including subsequent live .bib edits.
    checked_reference_bibliography: Option<u64>,
    review_root_pin: Option<fs::File>,
    citation_rename_grant: Option<citation_rename::RenameGrant>,
    structured_epoch: Arc<()>,
    caption_grant: Option<Arc<()>>,
    formula_grant: Option<Arc<()>>,
    asset_modal: Option<table_boundary::AssetModalAuthority>,
    /// Last applied or undone transaction delta, for comment-anchor marks.
    last_delta: Option<Transaction>,
    search_job: Option<search::SearchJob>,
    search_worker: Option<search::SearchWorker>,
    search_generation: u64,
    search_sources: std::collections::BTreeMap<PathBuf, String>,
    ai_job: Option<AiJob>,
    rewrite_job: Option<AiJob>,
    agent_job: Option<AiJob>,
    agent_sources: Vec<ai::AgentFile>,
    agent_proposal: Option<ai_grant::AgentProposal>,
    agent_undo: Option<ai_grant::AgentUndo>,
    setup_job: Option<setup::SetupJob>,
    /// A cancelled install whose worker has not finished cleaning up yet.
    setup_stopping: Option<setup::SetupJob>,
    ai: ai::Config,
    ai_grant: Option<ai_grant::Grant>,
    ai_scope_epoch: u64,
    ai_diagnostic_epoch: u64,
    ai_keychain_receipt: Option<ai_grant::KeychainReceipt>,
    #[cfg(test)]
    ai_fake: Option<ai_grant::FakeTransport>,
    labels: Vec<String>,
    latex_label_completion: label_completion::Index,
    completion_reference_cache: completion::ReferenceCache,
    interactive_citation_completion: std::cell::RefCell<Option<InteractiveCitationCompletion>>,
    tex_definitions: Vec<String>,
    typst_definitions: Vec<String>,
    revision: u64,
    history_base: Option<PathBuf>,
    history: Option<history::History>,
    /// When the last history snapshot was taken, so autosave snapshots at most every
    /// [`AUTOSAVE_HISTORY_INTERVAL`].
    last_history_capture: Option<Instant>,
    active: Option<usize>,
    toolchain: Option<Toolchain>,
    engine: Option<Engine>,
    build_options: pho_typeset_build::BuildOptions,
    job: Option<BuildJob>,
    git_job: Option<GitJob>,
    forge_job: Option<GitJob>,
    queued_build: Option<(Arc<build_publication::Authority>, BuildRun)>,
    /// Distinguishes every successful project activation, including reopen.
    build_activation: Arc<()>,
    /// Known ordinary checked canonical source-write attempts, not buffer edits or F01.
    saved_source_epoch: Arc<()>,
    /// A known later checked write retired the current request, not a publication failure.
    build_saved_superseded: bool,
    /// At most the current completed positive Save notification can be consumed.
    verified_save_event: Option<Arc<save_event::Identity>>,
    /// A partial or unverified canonical publication cannot authorize PDF or SyncTeX.
    build_publication_unverified: bool,
    /// Not a standing claim about disk bytes; consumed by the successful UI load event.
    accepted_build_evidence: Option<AcceptedBuildEvidence>,
    accepted_artifacts: Option<build_publication::AcceptedArtifacts>,
    /// Citation counts per unopened file, kept until its mtime/length changes.
    bib_usage_files: std::collections::HashMap<PathBuf, BibUsageFile>,
    /// The retex worker, kept between builds so its preamble snapshot survives.
    retex: Option<Arc<Mutex<pho_typeset_tex::Compiler>>>,
    /// The last retex build's `symbols` record and the provider made from it.
    retex_symbols: Option<Value>,
    retex_provider: Option<provider::Provider>,
    retex_provider_path: Option<PathBuf>,
    retex_provider_symbols: u64,
    current_build: Option<u64>,
    status: BuildStatus,
    build_progress: Option<String>,
    last_build_timed_out: bool,
    last_duration: Duration,
    diagnostics: Vec<Diagnostic>,
    log_text: String,
    last_good_pdf: Option<PathBuf>,
    synctex: Option<SyncIndex>,
    bibliography: Bibliography,
    last_error: Option<String>,
    next_id: u64,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            project: None,
            documents: Vec::new(),
            recovery_dir: None,
            recovery: None,
            recovery_dirty: false,
            last_transaction: None,
            last_structured_transaction: None,
            last_review_receipt: None,
            local_reference: None,
            reference_cleanup_unverified: None,
            checked_reference_bibliography: None,
            review_root_pin: None,
            citation_rename_grant: None,
            structured_epoch: Arc::new(()),
            caption_grant: None,
            formula_grant: None,
            asset_modal: None,
            last_delta: None,
            search_job: None,
            search_worker: None,
            search_generation: 0,
            search_sources: Default::default(),
            ai_job: None,
            rewrite_job: None,
            agent_job: None,
            agent_sources: Vec::new(),
            agent_proposal: None,
            agent_undo: None,
            setup_job: None,
            setup_stopping: None,
            ai: ai::Config::default(),
            ai_grant: None,
            ai_scope_epoch: 0,
            ai_diagnostic_epoch: 0,
            ai_keychain_receipt: None,
            #[cfg(test)]
            ai_fake: None,
            labels: Vec::new(),
            latex_label_completion: label_completion::Index::default(),
            completion_reference_cache: completion::ReferenceCache::default(),
            interactive_citation_completion: std::cell::RefCell::default(),
            tex_definitions: Vec::new(),
            typst_definitions: Vec::new(),
            revision: 0,
            history_base: None,
            history: None,
            last_history_capture: None,
            active: None,
            toolchain: None,
            engine: None,
            build_options: pho_typeset_build::BuildOptions::default(),
            job: None,
            git_job: None,
            forge_job: None,
            queued_build: None,
            build_activation: Arc::new(()),
            saved_source_epoch: Arc::new(()),
            build_saved_superseded: false,
            verified_save_event: None,
            build_publication_unverified: false,
            accepted_build_evidence: None,
            accepted_artifacts: None,
            bib_usage_files: std::collections::HashMap::new(),
            retex: None,
            retex_symbols: None,
            retex_provider: None,
            retex_provider_path: None,
            retex_provider_symbols: 0,
            last_build_timed_out: false,
            current_build: None,
            status: BuildStatus::Idle,
            build_progress: None,
            last_duration: Duration::ZERO,
            diagnostics: Vec::new(),
            log_text: String::new(),
            last_good_pdf: None,
            synctex: None,
            bibliography: Bibliography::default(),
            last_error: None,
            next_id: 1,
        }
    }
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_recovery(directory: PathBuf) -> Self {
        let history_base = directory.parent().map(|parent| parent.join("history"));
        Self { recovery_dir: Some(directory), history_base, ..Self::default() }
    }

    pub fn pending_recovery_count(&self) -> usize {
        self.recovery.as_ref().map_or(0, |recovery| recovery.pending.len())
    }

    pub fn has_pending_draft(&self, path: &Path) -> bool {
        self.recovery.as_ref().is_some_and(|recovery| {
            path.strip_prefix(&recovery.root).ok().is_some_and(|path| recovery.pending.iter().any(|draft| draft.path == path))
        })
    }

    pub fn needs_recovery_checkpoint(&self) -> bool {
        self.recovery.is_some() && self.recovery_dirty && self.reference_cleanup_unverified.is_none()
    }

    pub fn checkpoint_recovery(&mut self) -> Result<()> {
        if let Some(error) = self.reference_cleanup_error() {
            return Err(error);
        }
        if self.needs_recovery_checkpoint() {
            self.write_recovery(None, true)?;
            self.recovery_dirty = false;
            if self.local_reference.is_none()
                && let Some(recovery) = &mut self.recovery
            {
                recovery.finish_reference_checkpoint();
            }
        }
        Ok(())
    }

    fn write_recovery(&mut self, exclude: Option<usize>, keep_dirty: bool) -> Result<()> {
        if let Some(error) = self.reference_cleanup_error() {
            return Err(error);
        }
        let Some(store) = &mut self.recovery else { return Ok(()) };
        let root = store.root.clone();
        let drafts =
            self.documents.iter().enumerate().filter(|(index, doc)| keep_dirty && doc.dirty && Some(*index) != exclude).filter_map(|(_, doc)| {
                doc.path.strip_prefix(&root).ok().map(|path| Draft {
                    path,
                    original: doc.original.as_str(),
                    text: doc.text.as_str(),
                    local_reference: self.local_reference.as_ref().is_some_and(|pending| pending.path == doc.path),
                })
            });
        store.write(drafts).map_err(EngineError::Recovery)
    }

    fn restore_drafts(&mut self) -> Result<usize> {
        let Some(store) = &self.recovery else { return Ok(0) };
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let mut docs = Vec::new();
        let mut reference = None;
        for draft in &store.pending {
            let path = store.root.join(&draft.path);
            if self.documents.iter().any(|open| open.path == path && open.dirty) {
                return Err(EngineError::PendingRecovery);
            }
            if draft.local_reference {
                if self.local_reference.is_some() {
                    return Err(local_bib_import::pending_error());
                }
                if let Some((pending, document, conflict)) = self.recover_local_reference(draft)? {
                    reference = Some(pending);
                    docs.push((conflict, document));
                }
                continue;
            }
            let current = (path.canonicalize().ok().as_deref() == Some(path.as_path())).then(|| project.read_text(&path).ok()).flatten();
            if current.as_deref() != Some(draft.text.as_str()) {
                docs.push((
                    current.as_deref() != Some(draft.original.as_str()),
                    Document { relative: project.relative(&path), path, original: draft.original.clone(), text: draft.text.clone(), dirty: true },
                ));
            }
        }
        let conflicts = docs.iter().filter(|(conflict, _)| *conflict).count();
        let changed = !docs.is_empty();
        self.recovery.as_mut().ok_or(EngineError::NoProject)?.pending.clear();
        self.verified_save_event = None;
        if reference.is_some() {
            self.local_reference = reference;
        }
        if changed {
            self.ai_scope_changed();
        }
        for (_, doc) in docs {
            if let Some(index) = self.documents.iter().position(|open| open.path == doc.path) {
                self.documents[index] = doc;
                self.set_active_with_epoch(Some(index));
            } else {
                self.documents.push(doc);
                self.set_active_with_epoch(Some(self.documents.len() - 1));
            }
        }
        if changed {
            self.revision += 1;
            // Do not read unrelated source while restoring a manual-only reference draft.
            if self.local_reference.is_some() {
                self.refresh_checked_reference_sample();
            } else {
                // Restored text adds labels, commands and citations the indexes have not seen.
                self.refresh_labels();
                self.refresh_bibliography();
            }
        }
        self.recovery_dirty = true;
        Ok(conflicts)
    }

    pub fn explain_diagnostic(&mut self, index: usize) -> Result<Value> {
        let diagnostic = self
            .diagnostics
            .get(index)
            .cloned()
            .ok_or_else(|| EngineError::BadParams { cmd: "diagnostic.explain".into(), message: "unknown diagnostic".into() })?;
        let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
        let path = diagnostic
            .absolute_file(&root)
            .ok_or_else(|| EngineError::BadParams { cmd: "diagnostic.explain".into(), message: "this problem has no source file".into() })?;
        let path = path.canonicalize().map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        if !self.project.as_ref().is_some_and(|project| project.contains(&path)) {
            return Err(EngineError::Io("the problem points outside this project".into()));
        }
        if !self.documents.iter().any(|document| document.path == path) {
            self.open_file(&path)?;
        }
        let document = self.documents.iter().find(|document| document.path == path).ok_or(EngineError::NoProject)?;
        let mut value = assist::explain(&diagnostic, &document.text);
        value["file"] = json!(document.relative);
        value["path"] = json!(document.path);
        Ok(value)
    }

    fn rewrite_source(&self, start: usize, end: usize) -> Result<(PathBuf, FileKind, String)> {
        let document = self.active_document().ok_or(EngineError::NoProject)?;
        if self.has_pending_draft(&document.path) {
            return Err(EngineError::PendingRecovery);
        }
        let total = document.text.chars().count();
        if start >= end || end > total {
            return Err(EngineError::BadParams { cmd: "editor.rewrite".into(), message: "select a non-empty range in the active file".into() });
        }
        let text: String = document.text.chars().skip(start).take(end - start).collect();
        if text.chars().count() > rewrite::MAX_SELECTION {
            return Err(EngineError::BadParams {
                cmd: "editor.rewrite".into(),
                message: format!("select at most {} characters", rewrite::MAX_SELECTION),
            });
        }
        Ok((document.path.clone(), FileKind::from_path(&document.path), text))
    }

    fn rewrite_range(params: &Value, cmd: &str) -> Result<(usize, usize)> {
        let number = |name: &str| {
            params
                .get(name)
                .and_then(Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), message: format!("missing or invalid `{name}`") })
        };
        Ok((number("start")?, number("end")?))
    }

    fn rewrite_params(params: &Value, cmd: &str) -> Result<(usize, usize, String)> {
        let (start, end) = Self::rewrite_range(params, cmd)?;
        Ok((start, end, string_param(params, "action")?))
    }

    pub fn rewrite_check(&self, start: usize, end: usize, original: &str, replacement: &str) -> Result<Value> {
        let (_, kind, text) = self.rewrite_source(start, end)?;
        if text != original {
            return Err(EngineError::BadParams { cmd: "editor.rewrite.check".into(), message: "the selection changed; select it again".into() });
        }
        // Reuse the existing Apply replacement ceiling before the local Check
        // analyzer, including calls made directly through the engine API.
        if replacement.chars().take(MAX_RANGE_REPLACEMENT_CHARS + 1).count() > MAX_RANGE_REPLACEMENT_CHARS {
            return Err(EngineError::BadParams { cmd: "editor.rewrite.check".into(), message: "the replacement is too large".into() });
        }
        let violations = rewrite::violations(original, replacement, kind)
            .map_err(|message| EngineError::BadParams { cmd: "editor.rewrite.check".into(), message })?;
        Ok(json!({ "violations": violations }))
    }

    pub fn rewrite_apply(&mut self, path: &str, start: usize, end: usize, original: &str, replacement: &str) -> Result<Value> {
        let check = self.rewrite_check(start, end, original, replacement)?;
        if check["violations"].as_array().is_some_and(|violations| !violations.is_empty()) {
            return Err(EngineError::BadParams { cmd: "editor.rewrite.apply".into(), message: "the rewrite changed protected content".into() });
        }
        self.replace_range(path, start, end, original, replacement)
    }

    fn replace_range(&mut self, path: &str, start: usize, end: usize, original: &str, replacement: &str) -> Result<Value> {
        let canonical = Path::new(path).canonicalize().map_err(|error| EngineError::Io(format!("{path}: {error}")))?;
        let document = self.active_document().ok_or(EngineError::NoProject)?;
        if document.path != canonical {
            return Err(EngineError::Io("the active file changed; select the text again".into()));
        }
        if self.has_pending_draft(&document.path) {
            return Err(EngineError::PendingRecovery);
        }
        let total = document.text.chars().count();
        if start >= end || end > total {
            return Err(EngineError::BadParams { cmd: "editor.replace_range".into(), message: "invalid selection range".into() });
        }
        let current: String = document.text.chars().skip(start).take(end - start).collect();
        if current != original {
            return Err(EngineError::BadParams { cmd: "editor.replace_range".into(), message: "the selection changed; select it again".into() });
        }
        if replacement.chars().count() > MAX_RANGE_REPLACEMENT_CHARS {
            return Err(EngineError::BadParams { cmd: "editor.replace_range".into(), message: "the replacement is too large".into() });
        }
        search::size_check(&document.text, original, replacement, 1)?;
        let path = {
            let document = self.active_document_mut().ok_or(EngineError::NoProject)?;
            let (begin, finish) = (char_to_byte(&document.text, start), char_to_byte(&document.text, end));
            document.text.replace_range(begin..finish, replacement);
            document.dirty = true;
            document.path.clone()
        };
        self.recovery_dirty = true;
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        Ok(json!({ "cursor": start + replacement.chars().count(), "path": path }))
    }

    pub fn ai_settings(&mut self) -> Value {
        let mut providers = Vec::new();
        let mut selected_env = false;
        let mut selected_stored = false;
        for provider in ai::Provider::ALL {
            let env_set = self.ai_read_env(provider).is_some();
            let stored = self.ai_read_stored(provider);
            let stored_set = stored.as_ref().ok().and_then(Option::as_ref).is_some();
            if provider == self.ai.provider {
                selected_env = env_set;
                selected_stored = stored_set;
                self.ai_refresh_credential_receipt(&stored);
            }
            providers.push(json!({
                "id": provider.id(),
                "label": provider.label(),
                "defaultModel": provider.default_model(),
                "defaultBase": provider.default_base(),
                "keyEnv": provider.key_envs().first(),
                "keyEnvSet": env_set,
                "keyStored": stored_set,
                "keySet": env_set || stored_set,
                "requiresKey": provider.requires_key(),
            }));
        }
        json!({
            "provider": self.ai.provider.id(),
            "model": self.ai.model,
            "baseUrl": self.ai.base_url,
            "keySet": selected_env || selected_stored,
            "keyEnvSet": selected_env,
            "keyStored": selected_stored,
            "keyHint": self.ai.key_hint(),
            "providers": providers,
        })
    }

    /// Copies one provider's environment key into the OS keychain after explicit opt-in.
    pub fn remember_ai_key(&mut self, provider: &str) -> Result<Value> {
        let provider = ai::Provider::parse(provider)
            .ok_or_else(|| EngineError::BadParams { cmd: "ai.key.remember".into(), message: "unknown provider".into() })?;
        let key = provider.env_key().ok_or_else(|| {
            EngineError::Io(format!("set {} in the environment first, then store it in the system keychain", provider.key_envs().join(" or ")))
        })?;
        self.ai_scope_changed();
        self.ai_keychain_receipt = None;
        ai::store_key(provider, &key).map_err(EngineError::Io)?;
        Ok(self.ai_settings())
    }

    pub fn forget_ai_key(&mut self, provider: &str) -> Result<Value> {
        let provider = ai::Provider::parse(provider)
            .ok_or_else(|| EngineError::BadParams { cmd: "ai.key.forget".into(), message: "unknown provider".into() })?;
        self.ai_scope_changed();
        self.ai_keychain_receipt = None;
        ai::delete_key(provider).map_err(EngineError::Io)?;
        Ok(self.ai_settings())
    }

    pub fn configure_ai(&mut self, provider: &str, model: &str, base_url: &str) -> Result<Value> {
        let provider =
            ai::Provider::parse(provider).ok_or_else(|| EngineError::BadParams { cmd: "ai.configure".into(), message: "unknown provider".into() })?;
        let model = if model.trim().is_empty() { provider.default_model().to_string() } else { model.trim().to_string() };
        let base_url = if provider == ai::Provider::Compatible && base_url.trim().is_empty() {
            provider.default_base().to_string()
        } else if provider == ai::Provider::Compatible {
            base_url.trim().to_string()
        } else {
            String::new()
        };
        let config = ai::Config { provider, model, base_url };
        config.validate().map_err(|message| EngineError::BadParams { cmd: "ai.configure".into(), message })?;
        self.ai_scope_changed();
        self.ai_keychain_receipt = None;
        self.ai = config;
        Ok(self.ai_settings())
    }

    /// Display-only AI provider/model metadata. No keyring, environment
    /// credential, endpoint or transport access is needed to paint a pane.
    pub fn ai_provider_descriptor(&self) -> (&'static str, &str) {
        (self.ai.provider.label(), self.ai.model.as_str())
    }

    /// Read-free UI affordance; the canonical preview still enforces limits.
    pub fn ai_agent_limits(&self) -> (usize, usize) {
        (ai::AGENT_MAX_FILES, ai::AGENT_MAX_PROMPT_CHARS)
    }

    /// Source files the multi-file AI agent may be offered.
    pub fn ai_agent_files(&self) -> Result<Value> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let files: Vec<Value> = project
            .files()
            .iter()
            .filter(|file| matches!(file.kind, FileKind::Tex | FileKind::Typst))
            .map(|file| json!({ "relative": file.relative, "kind": if file.kind == FileKind::Typst { "typst" } else { "latex" } }))
            .collect();
        Ok(json!({ "files": files }))
    }

    fn agent_prompt(prompt: &str, cmd: &str) -> Result<String> {
        let prompt = prompt.trim();
        if prompt.is_empty() {
            return Err(EngineError::BadParams { cmd: cmd.into(), message: "enter an instruction for the AI".into() });
        }
        if prompt.chars().count() > ai::AGENT_MAX_PROMPT_CHARS {
            return Err(EngineError::BadParams {
                cmd: cmd.into(),
                message: format!("the instruction is longer than {} characters", ai::AGENT_MAX_PROMPT_CHARS),
            });
        }
        Ok(prompt.to_string())
    }

    pub fn poll_ai_agent(&mut self) -> Result<Value> {
        let Some(job) = self.agent_job.take() else { return Ok(json!({ "running": false })) };
        if !self.ai_job_in_scope(&job) {
            self.agent_sources.clear();
            return Ok(json!({"running":false,"error":"The AI request changed or is unavailable. Preview it again."}));
        }
        match job.rx.try_recv() {
            Ok(Ok(text)) => {
                if let Err(error) = self.accept_ai_reply(&job) {
                    self.agent_sources.clear();
                    return Ok(json!({"running":false,"error":error.to_string()}));
                }
                let sources = std::mem::take(&mut self.agent_sources);
                match self.finish_agent_proposal(job.scope.clone(), sources, &text) {
                    Ok(result) => Ok(result),
                    Err(error) => Ok(json!({ "running": false, "error": error.to_string() })),
                }
            }
            Ok(Err(error)) => {
                self.agent_sources.clear();
                Ok(json!({ "running": false, "error": error }))
            }
            Err(TryRecvError::Empty) => {
                self.agent_job = Some(job);
                Ok(json!({ "running": true }))
            }
            Err(TryRecvError::Disconnected) => {
                self.agent_sources.clear();
                Ok(json!({ "running": false, "error": "the AI request stopped unexpectedly" }))
            }
        }
    }

    pub fn cancel_ai_agent(&mut self) {
        self.ai_grant = None;
        self.agent_job = None;
        self.agent_sources.clear();
        self.agent_proposal = None;
    }

    pub fn project_outline(&mut self) -> Result<Value> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let mut entries = Vec::new();
        for file in project.files() {
            if !matches!(file.kind, FileKind::Tex | FileKind::Typst) {
                continue;
            }
            // Open buffers win over the file on disk, so the outline follows unsaved edits.
            let open = self.documents.iter().find(|document| document.path == file.path).map(|document| document.text.clone());
            let Some(text) = open.or_else(|| project.read_text(&file.path).ok()) else { continue };
            for heading in outline::scan(&text, file.kind) {
                entries.push(json!({
                    "file": file.path,
                    "relative": file.relative,
                    "line": heading.line,
                    "level": heading.level,
                    "title": heading.title,
                }));
                if entries.len() >= 500 {
                    break;
                }
            }
            if entries.len() >= 500 {
                break;
            }
        }
        Ok(json!({ "entries": entries }))
    }

    pub fn definition(&mut self, cursor: usize) -> Result<Value> {
        let document = self.active_document().ok_or(EngineError::NoProject)?;
        if FileKind::from_path(&document.path) == FileKind::Tex {
            if let Some(caret) = completion::byte_offset(&document.text, cursor) {
                if preflight::latex_hidden_invocation(&document.text, caret) {
                    return Ok(json!({ "path": null }));
                }
                if let Some((kind, key)) = preflight::latex_literal_navigation_key(&document.text, caret) {
                    return Ok(match kind {
                        preflight::LiteralNavKind::Label => self.checked_latex_label_definition(&key).unwrap_or_else(|| json!({ "path": null })),
                        preflight::LiteralNavKind::Citation => {
                            self.checked_latex_citation_definition(&key).unwrap_or_else(|| json!({ "path": null }))
                        }
                    });
                }
            }
            // Raw same-line guesses must never resolve supported keys that
            // the shared lexer did not accept. The provider still handles
            // unrelated macro symbols; file navigation is untouched.
            if completion::byte_offset(&document.text, cursor).is_some_and(|caret| preflight::latex_raw_key_invocation(&document.text, caret))
                || nav::target(&document.text, cursor, FileKind::Tex)
                    .is_some_and(|target| matches!(target.kind, nav::TargetKind::Label | nav::TargetKind::Citation))
            {
                return Ok(json!({ "path": null }));
            }
        }
        let local = self.local_definition(cursor)?;
        if !local["path"].is_null() {
            return Ok(local);
        }
        match self.provider_definition(cursor) {
            Some(location) => Ok(location),
            None => Ok(local),
        }
    }

    fn local_definition(&mut self, cursor: usize) -> Result<Value> {
        let document = self.active_document().ok_or(EngineError::NoProject)?;
        let kind = FileKind::from_path(&document.path);
        let Some(target) = nav::target(&document.text, cursor, kind) else {
            return Ok(json!({ "path": null }));
        };
        if kind == FileKind::Tex && target.kind == nav::TargetKind::Label {
            return Ok(self.checked_latex_label_definition(&target.key).unwrap_or_else(|| json!({ "path": null })));
        }
        let citation = matches!(target.kind, nav::TargetKind::Citation | nav::TargetKind::CitationOrLabel);
        if citation && let Some((file, entry)) = self.bibliography.find(&target.key) {
            return Ok(json!({ "path": file.path, "line": entry.start_line, "column": 1, "key": target.key, "kind": "citation" }));
        }
        if kind == FileKind::Tex && target.kind == nav::TargetKind::Citation {
            return Ok(json!({ "path": null }));
        }
        if target.kind == nav::TargetKind::File {
            let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
            let base = document.path.parent().unwrap_or(project.root()).to_path_buf();
            let mut candidates = vec![target.key.clone()];
            if Path::new(&target.key).extension().is_none() {
                candidates.push(format!("{}.tex", target.key));
                candidates.push(format!("{}.typ", target.key));
            }
            for key in candidates {
                let path = if Path::new(&key).is_absolute() { PathBuf::from(&key) } else { base.join(&key) };
                if let Ok(path) = path.canonicalize()
                    && project.contains(&path)
                    && path.is_file()
                {
                    return Ok(json!({ "path": path, "line": 1, "column": 1, "key": target.key, "kind": "file" }));
                }
            }
            return Ok(json!({ "path": null }));
        }
        let Some(project) = self.project.as_ref() else { return Ok(json!({ "path": null })) };
        let needle = if kind == FileKind::Typst { format!("<{}>", target.key) } else { format!("\\label{{{}}}", target.key) };
        for file in project.files() {
            if !matches!(file.kind, FileKind::Tex | FileKind::Typst) {
                continue;
            }
            let Ok(text) = project.read_text(&file.path) else { continue };
            if let Some(offset) = text.find(&needle) {
                let line = text[..offset].matches('\n').count() as u32 + 1;
                let column = text[..offset].rsplit('\n').next().map_or(1, |line| line.chars().count() as u32 + 1);
                return Ok(json!({ "path": file.path, "line": line, "column": column, "key": target.key, "kind": "label" }));
            }
        }
        Ok(json!({ "path": null }))
    }

    fn checked_latex_label_definition(&self, key: &str) -> Option<Value> {
        let mut location = None;
        self.checked_latex_navigation_sources(false, |path, _, text| {
            for (line, column) in preflight::latex_label_definition_locations(text, key) {
                if location.is_some() {
                    return None;
                }
                location = Some(json!({ "path": path, "line": line, "column": column, "key": key, "kind": "label" }));
            }
            Some(())
        })?;
        location
    }

    /// Read the checked TeX (and optionally bibliography) inventory through
    /// the pinned root. Open buffers win only when their original still
    /// matches disk. No partial result is authorized on a stale inventory.
    fn checked_latex_navigation_sources(&self, include_bib: bool, visit: impl FnMut(&Path, FileKind, &str) -> Option<()>) -> Option<()> {
        self.checked_project_sources(|kind| kind == FileKind::Tex || (include_bib && kind == FileKind::Bib), true, visit)
    }

    fn checked_project_sources(
        &self,
        included: impl Fn(FileKind) -> bool,
        require_active: bool,
        mut visit: impl FnMut(&Path, FileKind, &str) -> Option<()>,
    ) -> Option<()> {
        const MAX_SOURCES: usize = 512;
        if self.pending_recovery_count() > 0 {
            return None;
        }
        let project = self.project.as_ref()?;
        let root_pin = self.review_root_pin.as_ref()?;
        let root = search::pinned_root(project, root_pin).ok()?;
        let inventory = |project: &Project| -> Option<Vec<PathBuf>> {
            let mut paths = Vec::new();
            for file in project.files().iter().filter(|file| included(file.kind)) {
                let relative = Path::new(&file.relative);
                if paths.len() >= MAX_SOURCES
                    || relative.as_os_str().is_empty()
                    || !relative.components().all(|part| matches!(part, std::path::Component::Normal(_)))
                    || project.root().join(relative) != file.path
                {
                    return None;
                }
                paths.push(file.path.clone());
            }
            paths.sort_unstable();
            (!paths.windows(2).any(|pair| pair[0] == pair[1])).then_some(paths)
        };
        let accepted = inventory(project)?;
        if require_active && !accepted.contains(&self.active_document()?.path) {
            return None;
        }
        // Refresh only a clone's bounded metadata inventory; never silently
        // adopt an added/removed path or claim uniqueness from a stale index.
        let mut fresh = project.clone();
        fresh.refresh_files().ok()?;
        root.verify_file_identity(root_pin).ok()?;
        if inventory(&fresh)? != accepted {
            return None;
        }
        let mut remaining = search::MAX_BYTES;
        for path in &accepted {
            let relative = path.strip_prefix(project.root()).ok()?;
            let disk = search::read_source(&root, relative, &mut remaining).ok()??;
            let mut documents = self.documents.iter().filter(|document| document.path == *path);
            let document = documents.next();
            if documents.next().is_some() {
                return None;
            }
            let text = if let Some(document) = document {
                if document.original != disk
                    || (!document.dirty && document.text != document.original)
                    || document.text.len() as u64 > pho_typeset_project::MAX_FILE_BYTES
                {
                    return None;
                }
                remaining = remaining.checked_sub(document.text.len())?;
                document.text.as_str()
            } else {
                disk.as_str()
            };
            visit(path, FileKind::from_path(path), text)?;
        }
        fresh.refresh_files().ok()?;
        root.verify_file_identity(root_pin).ok()?;
        if inventory(&fresh)? != accepted {
            return None;
        }
        Some(())
    }

    fn project_file(&self, relative: &str, new: bool) -> Result<PathBuf> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let relative = Path::new(relative);
        if relative.as_os_str().is_empty()
            || relative.is_absolute()
            || !relative.components().all(|component| matches!(component, std::path::Component::Normal(_)))
        {
            return Err(EngineError::BadParams { cmd: "project.file".into(), message: "expected a project-relative file path".into() });
        }
        let path = project.root().join(relative);
        if new {
            let parent = path.parent().ok_or_else(|| EngineError::Io("the file has no parent folder".into()))?;
            let mut existing = parent;
            while !existing.exists() {
                existing = existing.parent().ok_or_else(|| EngineError::Io("the file would be outside the project".into()))?;
            }
            let canonical = existing.canonicalize().map_err(|error| EngineError::Io(format!("{}: {error}", existing.display())))?;
            if !project.contains(&canonical) {
                return Err(EngineError::Io("the file would be outside the project".into()));
            }
            let suffix = parent.strip_prefix(existing).map_err(|error| EngineError::Io(error.to_string()))?;
            let destination_parent = canonical.join(suffix);
            let depth = destination_parent
                .strip_prefix(project.root())
                .map_err(|_| EngineError::Io("the file would be outside the project".into()))?
                .components()
                .count();
            if depth > 12 {
                return Err(EngineError::Io("the file would exceed the project scan depth limit".into()));
            }
            let path = destination_parent.join(relative.file_name().ok_or(EngineError::NoProject)?);
            if path.exists() {
                return Err(EngineError::Io(format!("{} already exists", path.display())));
            }
            Ok(path)
        } else {
            let path = path.canonicalize().map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
            if !project.contains(&path) || !path.is_file() {
                return Err(EngineError::Io("the file is outside the project or is not a regular file".into()));
            }
            Ok(path)
        }
    }

    // A guarded named-source parent mkdir can leave a new directory prefix
    // even on Err. A known present parent needs no additional epoch note.
    fn create_guarded_parent(&mut self, parent: &Path) -> Result<()> {
        let known_present = parent.try_exists().unwrap_or(false);
        let result = fs::create_dir_all(parent);
        if !known_present {
            self.note_checked_source_attempt();
        }
        result.map_err(|error| EngineError::Io(error.to_string()))
    }

    // Classify only the possibility of changing the active source view.
    // This does not authorize paths or replace the import's existing checks.
    fn zip_import_may_touch_active_project(&self, destination: &Path) -> bool {
        let Some(project) = self.project.as_ref() else { return false };
        let root = project.root();
        if root.canonicalize().ok().as_deref() != Some(root) {
            return true;
        }
        let absolute = if destination.is_absolute() {
            destination.to_path_buf()
        } else {
            let Ok(cwd) = std::env::current_dir() else { return true };
            cwd.join(destination)
        };
        let mut ancestor = absolute.as_path();
        loop {
            match ancestor.canonicalize() {
                Ok(canonical) => {
                    let Ok(suffix) = absolute.strip_prefix(ancestor) else { return true };
                    if suffix.components().any(|component| !matches!(component, std::path::Component::Normal(_))) {
                        return true;
                    }
                    let resolved = canonical.join(suffix);
                    return resolved.starts_with(root) || root.starts_with(&resolved);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    // An existing but unresolved entry is not a known-missing
                    // suffix; only ascend an actually absent path component.
                    if !matches!(fs::symlink_metadata(ancestor), Err(error) if error.kind() == std::io::ErrorKind::NotFound) {
                        return true;
                    }
                    let Some(parent) = ancestor.parent() else { return true };
                    ancestor = parent;
                }
                Err(_) => return true,
            }
        }
    }

    pub fn create_file(&mut self, relative: &str, text: &str) -> Result<Value> {
        if self.project.as_ref().is_some_and(|project| project.files().len() >= 4000) {
            return Err(EngineError::Io("the project scan file limit has been reached".into()));
        }
        let path = self.project_file(relative, true)?;
        if let Some(parent) = path.parent() {
            self.create_guarded_parent(parent)?;
        }
        let mut file =
            tempfile::NamedTempFile::new_in(path.parent().ok_or(EngineError::NoProject)?).map_err(|error| EngineError::Io(error.to_string()))?;
        file.write_all(text.as_bytes()).map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        let result = file.persist_noclobber(&path).map_err(|error| EngineError::Io(error.error.to_string()));
        // Even an error from a canonical publication attempt can leave the source
        // view uncertain. Private staging and blocked preflight never reach here.
        self.note_checked_source_attempt();
        result?;
        let warning = self.finish_file_mutation(None, Some(&path));
        let relative = self.project.as_ref().map(|project| project.relative(&path)).unwrap_or_default();
        Ok(json!({ "path": path, "relative": relative, "warning": warning }))
    }

    pub fn import_file(&mut self, source: &Path, relative: Option<&str>) -> Result<Value> {
        let source = source.canonicalize().map_err(|error| EngineError::Io(format!("{}: {error}", source.display())))?;
        if !source.is_file() {
            return Err(EngineError::Io("the import source is not a regular file".into()));
        }
        let metadata = fs::metadata(&source).map_err(|error| EngineError::Io(format!("{}: {error}", source.display())))?;
        if metadata.len() > 64 * 1024 * 1024 {
            return Err(EngineError::Io("the import source is larger than 64 MiB".into()));
        }
        let relative = match relative {
            Some(relative) => relative.to_string(),
            None => source
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .ok_or_else(|| EngineError::Io("the import source has no file name".into()))?,
        };
        if self.project.as_ref().is_some_and(|project| project.files().len() >= 4000) {
            return Err(EngineError::Io("the project scan file limit has been reached".into()));
        }
        let target = self.project_file(&relative, true)?;
        if let Some(parent) = target.parent() {
            self.create_guarded_parent(parent)?;
        }
        let mut input = fs::File::open(&source).map_err(|error| EngineError::Io(format!("{}: {error}", source.display())))?;
        let mut output =
            tempfile::NamedTempFile::new_in(target.parent().ok_or(EngineError::NoProject)?).map_err(|error| EngineError::Io(error.to_string()))?;
        let bytes = std::io::copy(&mut std::io::Read::take(&mut input, 64 * 1024 * 1024 + 1), &mut output)
            .map_err(|error| EngineError::Io(error.to_string()))?;
        if bytes > 64 * 1024 * 1024 {
            return Err(EngineError::Io("the import source grew beyond 64 MiB".into()));
        }
        let result = output.persist_noclobber(&target).map_err(|error| EngineError::Io(error.error.to_string()));
        self.note_checked_source_attempt();
        result?;
        let warning = self.finish_file_mutation(None, Some(&target));
        let relative = self.project.as_ref().map(|project| project.relative(&target)).unwrap_or_default();
        Ok(json!({ "path": target, "relative": relative, "bytes": bytes, "warning": warning }))
    }

    pub fn rename_file(&mut self, from: &str, to: &str) -> Result<Value> {
        let mut preflight = self.project.as_ref().ok_or(EngineError::NoProject)?.clone();
        preflight.refresh_files()?;
        let from_path = self.project_file(from, false)?;
        let to_path = self.project_file(to, true)?;
        if self.reference_path_blocked(&from_path) || self.reference_path_blocked(&to_path) {
            return Err(local_bib_import::pending_error());
        }
        if self
            .recovery
            .as_ref()
            .is_some_and(|store| store.pending.iter().any(|draft| rename_paths_conflict(&store.root.join(&draft.path), &to_path)))
        {
            return Err(EngineError::Io("restore or discard the destination recovery draft before renaming".into()));
        }
        if self.documents.iter().any(|document| rename_paths_conflict(&document.path, &to_path) && document.path != from_path) {
            return Err(EngineError::Io("close or save the destination document before renaming".into()));
        }
        if configured_main_matches(preflight.root(), &from_path)? {
            return Err(EngineError::Io("update the configured main in pho-typeset.toml before renaming this document".into()));
        }
        if let Some(parent) = to_path.parent() {
            self.create_guarded_parent(parent)?;
        }
        if preflight.main() == from_path && !matches!(FileKind::from_path(&to_path), FileKind::Tex | FileKind::Typst) {
            return Err(EngineError::Io("the main document must have a TeX or Typst extension".into()));
        }
        #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
        {
            use rustix::path::Arg as _;
            let from_native = from_path.as_cow_c_str().map_err(|error| EngineError::Io(error.to_string()))?;
            let to_native = to_path.as_cow_c_str().map_err(|error| EngineError::Io(error.to_string()))?;
            let result = rustix::fs::renameat_with(
                rustix::fs::CWD,
                from_native.as_ref(),
                rustix::fs::CWD,
                to_native.as_ref(),
                rustix::fs::RenameFlags::NOREPLACE,
            )
            .map_err(|error| EngineError::Io(error.to_string()));
            self.note_checked_source_attempt();
            result?;
        }
        #[cfg(windows)]
        {
            let mut attempted = false;
            let result = rename_noclobber_windows_tracked(&from_path, &to_path, &mut attempted).map_err(|error| EngineError::Io(error.to_string()));
            if attempted {
                self.note_checked_source_attempt();
            }
            result?;
        }
        #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple", windows)))]
        return Err(EngineError::Io("safe no-replace rename is unsupported on this platform".into()));
        let relative = self.project.as_ref().map(|project| project.relative(&to_path)).unwrap_or_default();
        for document in &mut self.documents {
            if document.path == from_path {
                document.path = to_path.clone();
                document.relative = relative.clone();
            }
        }
        if let Some(store) = self.recovery.as_mut() {
            for draft in &mut store.pending {
                if store.root.join(&draft.path) == from_path {
                    draft.path = to_path.strip_prefix(&store.root).map_err(|error| EngineError::Io(error.to_string()))?.to_path_buf();
                }
            }
        }
        self.recovery_dirty = true;
        let mut warning = self.finish_file_mutation(Some(&from_path), Some(&to_path));
        if let Err(error) = self.checkpoint_recovery() {
            warning = Some(match warning {
                Some(scan) => format!("{scan}; {error}"),
                None => error.to_string(),
            });
            self.last_error = warning.clone();
        }
        Ok(json!({ "path": to_path, "relative": relative, "warning": warning }))
    }

    pub fn delete_file(&mut self, relative: &str) -> Result<Value> {
        let mut preflight = self.project.as_ref().ok_or(EngineError::NoProject)?.clone();
        preflight.refresh_files()?;
        let path = self.project_file(relative, false)?;
        if self.reference_path_blocked(&path) {
            return Err(local_bib_import::pending_error());
        }
        if self.project.as_ref().is_some_and(|project| project.main() == path) || configured_main_matches(preflight.root(), &path)? {
            return Err(EngineError::Io("choose another main file and update pho-typeset.toml before deleting this one".into()));
        }
        let result = fs::remove_file(&path).map_err(|error| EngineError::Io(format!("{}: {error}", path.display())));
        self.note_checked_source_attempt();
        result?;
        if let Some(index) = self.documents.iter().position(|document| document.path == path) {
            self.close_document_with_discard(index, true);
        }
        if let Some(store) = self.recovery.as_mut() {
            store.pending.retain(|draft| store.root.join(&draft.path) != path);
        }
        self.recovery_dirty = true;
        let mut warning = self.finish_file_mutation(Some(&path), None);
        if let Err(error) = self.checkpoint_recovery() {
            warning = Some(match warning {
                Some(scan) => format!("{scan}; {error}"),
                None => error.to_string(),
            });
            self.last_error = warning.clone();
        }
        Ok(json!({ "path": path, "warning": warning }))
    }

    fn finish_file_mutation(&mut self, old: Option<&Path>, new: Option<&Path>) -> Option<String> {
        let warning = self.project.as_mut().and_then(|project| {
            let renamed_main = new.is_some() && old.is_some_and(|old| project.main() == old);
            project.apply_file_mutation(old, new);
            let mut errors = Vec::new();
            if renamed_main && let Err(error) = project.reload_config() {
                errors.push(error.to_string());
            }
            if let Err(error) = project.refresh_files() {
                errors.push(error.to_string());
            }
            (!errors.is_empty()).then(|| errors.join("; "))
        });
        self.last_error = warning.clone();
        self.refresh_labels();
        if old.into_iter().chain(new).any(|path| FileKind::from_path(path) == FileKind::Bib) {
            self.refresh_bibliography();
        }
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        warning
    }

    fn refresh_labels(&mut self) {
        let mut labels = std::collections::BTreeSet::new();
        let mut tex_definitions = Vec::new();
        let mut typst_definitions = Vec::new();
        if let Some(project) = &self.project {
            for file in project.files() {
                if !matches!(file.kind, FileKind::Tex | FileKind::Typst) {
                    continue;
                }
                // An open buffer wins: a restored draft's labels are not on disk yet.
                let text = self
                    .documents
                    .iter()
                    .find(|document| document.path == file.path)
                    .map(|document| document.text.clone())
                    .or_else(|| project.read_text(&file.path).ok());
                if let Some(text) = text {
                    labels.extend(completion::labels(&text, file.kind));
                    match file.kind {
                        FileKind::Tex => tex_definitions.extend(completion::definitions(&text, file.kind)),
                        FileKind::Typst => typst_definitions.extend(completion::definitions(&text, file.kind)),
                        _ => {}
                    }
                }
            }
        }
        self.labels = labels.into_iter().collect();
        self.refresh_latex_label_completion();
        tex_definitions.sort();
        tex_definitions.dedup();
        typst_definitions.sort();
        typst_definitions.dedup();
        self.tex_definitions = tex_definitions;
        self.typst_definitions = typst_definitions;
    }

    fn definition_choices(&self, kind: FileKind) -> Vec<String> {
        let mut definitions = std::collections::BTreeSet::new();
        match kind {
            FileKind::Tex => definitions.extend(self.tex_definitions.iter().cloned()),
            FileKind::Typst => definitions.extend(self.typst_definitions.iter().cloned()),
            _ => return Vec::new(),
        }
        for document in &self.documents {
            let document_kind = FileKind::from_path(&document.path);
            if document_kind == kind {
                definitions.extend(completion::definitions(&document.text, kind));
            }
        }
        definitions.into_iter().collect()
    }

    fn file_choices(&self, keep: impl Fn(&pho_typeset_project::ProjectFile) -> bool) -> Vec<String> {
        let Some(project) = self.project.as_ref() else { return Vec::new() };
        project.files().iter().filter(|file| keep(file)).map(|file| file.relative.clone()).collect()
    }

    fn label_choices(&self) -> Vec<String> {
        let mut labels: std::collections::BTreeSet<String> = self.labels.iter().cloned().collect();
        for document in &self.documents {
            labels.extend(completion::labels(&document.text, FileKind::from_path(&document.path)));
        }
        labels.into_iter().collect()
    }

    fn spell_dictionary_path(&self) -> Option<PathBuf> {
        self.recovery_dir.as_ref().and_then(|directory| directory.parent()).map(|base| base.join("spell-ignore.txt"))
    }

    fn ignored_words(&self) -> std::collections::BTreeSet<String> {
        self.spell_dictionary_path()
            .and_then(|path| fs::read_to_string(path).ok())
            .into_iter()
            .flat_map(|text| text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_lowercase).collect::<Vec<_>>())
            .collect()
    }

    pub fn update_bib_entry(&mut self, key: &str, updates: &serde_json::Map<String, Value>) -> Result<Value> {
        if self.local_reference.is_some() {
            return Err(local_bib_import::pending_error());
        }
        self.refresh_bibliography();
        let (path, start) = {
            let (file, entry) = self.bibliography.find(key).ok_or_else(|| EngineError::Io(format!("citation key {key} was not found")))?;
            (file.path.clone(), entry.start)
        };
        // Open buffers win. Reparse the actual source, then patch only changed value spans;
        // reconstructing an entry from its display values destroys BibTeX macros and # expressions.
        let open = self.documents.iter().position(|document| document.path == path);
        let before = match open {
            Some(index) => self.documents[index].text.clone(),
            None => fs::read_to_string(&path).map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?,
        };
        let entry = pho_typeset_bib::parse(&before)
            .entries
            .into_iter()
            .find(|entry| entry.start == start && entry.key == key)
            .ok_or_else(|| EngineError::Io("the bibliography entry changed; refresh the bibliography and try again".into()))?;
        let mut changed = Vec::new();
        let mut resolved = std::collections::BTreeMap::new();
        let mut added = String::new();
        for (name, value) in updates {
            let Some(value) = value.as_str() else { continue };
            let name = match name.as_str() {
                "venue" => entry
                    .fields
                    .iter()
                    .find(|field| matches!(field.name.as_str(), "journal" | "journaltitle" | "booktitle" | "publisher" | "school" | "institution"))
                    .map(|field| field.name.clone())
                    .unwrap_or_else(|| if entry.entry_type == "article" { "journal".into() } else { "booktitle".into() }),
                other => other.to_ascii_lowercase(),
            };
            resolved.insert(name, value);
        }
        for (name, value) in resolved {
            let normalized = value.replace('\n', " ");
            if let Some(field) = entry.fields.iter().find(|field| field.name == name) {
                if field.value != value {
                    changed.push((field.value_start, field.value_end, format!("{{{}}}", normalized.trim())));
                }
            } else if !normalized.trim().is_empty() {
                added.push_str(&format!(",\n  {name} = {{{}}}", normalized.trim()));
            }
        }
        if !added.is_empty() {
            let insert = entry.fields.last().map_or(entry.key_end, |field| field.value_end);
            changed.push((insert, insert, added));
        }
        if changed.is_empty() {
            return Ok(json!({ "path": path, "key": key, "dirty": open.is_some_and(|i| self.documents[i].dirty) }));
        }
        changed.sort_by_key(|(from, _, _)| std::cmp::Reverse(*from));
        let mut after = before.clone();
        for (from, to, replacement) in changed {
            after.replace_range(from..to, &replacement);
        }
        let new_end = after.len() - (before.len() - entry.end);
        let parsed = pho_typeset_bib::parse(&after[entry.start..new_end]);
        if !parsed.errors.is_empty()
            || !matches!(parsed.entries.as_slice(), [updated] if updated.key == key && updated.start == 0 && updated.end == new_end - entry.start)
        {
            return Err(EngineError::Io("the edited fields would produce an invalid bibliography entry".into()));
        }
        if open.is_some() {
            self.apply_transaction(vec![BufferEdit { path: path.clone(), before, after }])?;
            return Ok(json!({ "path": path, "key": key, "dirty": true }));
        }
        let document = Document { path: path.clone(), relative: String::new(), text: after, dirty: true, original: before.clone() };
        let mut attempted = false;
        let result = write_document_checked(&document, &before, &mut attempted).map_err(|failure| match failure {
            WriteFailure::Changed => EngineError::SourceChanged(path.clone()),
            WriteFailure::Io(error) => EngineError::Io(format!("{}: {error}", path.display())),
        });
        if attempted {
            self.note_checked_source_attempt();
        }
        result?;
        self.refresh_bibliography();
        Ok(json!({ "path": path, "key": key }))
    }

    pub fn import_bib_file(&self, path: &str) -> Result<Value> {
        let existing: Vec<String> = self.bibliography.citation_keys().into_iter().map(str::to_string).collect();
        let entries = bibimport::import_file(Path::new(path), &existing).map_err(EngineError::Io)?;
        Ok(json!({ "items": entries }))
    }

    pub fn doi_preview(&self, doi: &str) -> Result<Value> {
        let doi = doi::normalize(doi).map_err(EngineError::Io)?;
        Ok(json!({ "doi": doi, "url": doi::url(&doi) }))
    }

    pub fn doi_fetch(&self, doi: &str) -> Result<Value> {
        self.doi_fetch_job(doi)()
    }

    /// The Crossref lookup of [`Session::doi_fetch`] as a job for a worker thread, since the
    /// request can take seconds. The project's citation keys are read now, so the job owns all it
    /// needs.
    pub fn doi_fetch_job(&self, doi: &str) -> impl FnOnce() -> Result<Value> + Send + 'static {
        let doi = doi.to_string();
        let existing: Vec<String> = self.bibliography.citation_keys().into_iter().map(str::to_string).collect();
        let duplicate_dois: Vec<(String, String)> = self
            .live_bibliography()
            .entries()
            .filter_map(|(_, entry)| Some((pho_typeset_bib::normalize_doi(entry.field("doi")?)?, entry.key.clone())))
            .collect();
        move || {
            let entry = doi::fetch(&doi).map_err(EngineError::Io)?;
            let duplicate_of = pho_typeset_bib::normalize_doi(&entry.doi)
                .and_then(|normalized| duplicate_dois.iter().find(|(known, _)| *known == normalized).map(|(_, key)| key.clone()));
            let entry = doi::entry_with_unique_key(entry, &existing);
            let mut value = serde_json::to_value(entry).map_err(|error| EngineError::Io(error.to_string()))?;
            if let Some(duplicate) = duplicate_of {
                value["duplicate_of"] = Value::String(duplicate);
            }
            Ok(value)
        }
    }

    pub fn discover_preview(&self, source: &str, query: &str) -> Result<Value> {
        let source = references::validate_source(source).map_err(EngineError::Io)?;
        let query = references::validate_query(query).map_err(EngineError::Io)?;
        let url = references::url(source, &query).map_err(EngineError::Io)?;
        Ok(json!({ "source": source, "query": query, "url": url }))
    }

    pub fn discover_fetch(&self, source: &str, query: &str) -> Result<Value> {
        self.discover_fetch_job(source, query)()
    }

    /// A reference-discovery search as a job for a worker thread; the project's keys and DOIs are
    /// captured now so duplicate detection stays local.
    pub fn discover_fetch_job(&self, source: &str, query: &str) -> impl FnOnce() -> Result<Value> + Send + 'static {
        let source = source.to_string();
        let query = query.to_string();
        let bibliography = self.live_bibliography();
        let existing: Vec<String> = bibliography.citation_keys().into_iter().map(str::to_string).collect();
        let duplicate_dois: Vec<(String, String)> =
            bibliography.entries().filter_map(|(_, entry)| Some((pho_typeset_bib::normalize_doi(entry.field("doi")?)?, entry.key.clone()))).collect();
        move || {
            let (url, items) = references::search(&source, &query, &existing, &duplicate_dois).map_err(EngineError::Io)?;
            Ok(json!({ "source": source, "query": query, "url": url, "items": items }))
        }
    }

    /// The Zotero listing of `bib.zotero.list` as a job for a worker thread.
    pub fn zotero_fetch_job(&self) -> impl FnOnce() -> Result<Value> + Send + 'static {
        let existing: Vec<String> = self.bibliography.citation_keys().into_iter().map(str::to_string).collect();
        move || {
            let items = zotero::fetch(&existing).map_err(EngineError::Io)?;
            Ok(json!({ "items": items }))
        }
    }

    pub fn add_bib_entry(&mut self, entry: &str, key: &str) -> Result<Value> {
        if self.local_reference.is_some() {
            return Err(local_bib_import::pending_error());
        }
        if key.is_empty() || !key.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | ':')) {
            return Err(EngineError::BadParams { cmd: "bib.add_entry".into(), message: "invalid citation key".into() });
        }
        if self.bibliography.citation_keys().contains(&key) {
            return Err(EngineError::Io(format!("citation key {key} already exists")));
        }
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let relative =
            project.files().iter().find(|file| file.kind == FileKind::Bib).map_or_else(|| "references.bib".to_string(), |file| file.relative.clone());
        if !project.files().iter().any(|file| file.relative == relative) {
            self.create_file(&relative, "")?;
        }
        let path = self.project_file(&relative, false)?;
        let addition = format!("\n{}\n", entry.trim_end());
        if let Some(index) = self.documents.iter().position(|document| document.path == path) {
            let before = self.documents[index].text.clone();
            let after = format!("{before}{addition}");
            self.apply_transaction(vec![BufferEdit { path: path.clone(), before, after }])?;
            return Ok(json!({ "path": path, "relative": relative, "key": key, "dirty": true }));
        }
        use std::io::Write as _;
        let mut file = fs::OpenOptions::new().append(true).open(&path).map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        let result = file.write_all(addition.as_bytes());
        self.note_checked_source_attempt();
        result.map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        self.refresh_bibliography();
        Ok(json!({ "path": path, "relative": relative, "key": key }))
    }

    pub fn spell_check(&self, language: Option<&str>) -> Result<Value> {
        let document = self.active_document().ok_or(EngineError::NoProject)?;
        if self.has_pending_draft(&document.path) {
            return Err(EngineError::PendingRecovery);
        }
        let ignored = self.ignored_words();
        let issues: Vec<spell::Issue> = spell::check(&document.text, FileKind::from_path(&document.path), language)
            .map_err(EngineError::Io)?
            .into_iter()
            .filter(|issue| !ignored.contains(&issue.word.to_lowercase()))
            .collect();
        Ok(json!({ "issues": issues, "count": issues.len() }))
    }

    pub fn spell_ignore(&self, word: &str) -> Result<Value> {
        let word = word.trim();
        if word.is_empty() || word.len() > 64 || word.chars().any(char::is_whitespace) {
            return Err(EngineError::BadParams { cmd: "spell.ignore".into(), message: "expected a single word".into() });
        }
        let path = self.spell_dictionary_path().ok_or_else(|| EngineError::Io("the spelling dictionary needs a user state directory".into()))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| EngineError::Io(format!("{}: {error}", parent.display())))?;
        }
        let mut options = fs::OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path).map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        writeln!(file, "{}", word.to_lowercase()).map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        Ok(json!({ "word": word, "saved": true }))
    }

    /// The retex provider for the active document, rebuilt when the path or the build's symbols
    /// change and synced with the current buffer text.
    fn ensure_retex_provider(&mut self) -> Option<&mut provider::Provider> {
        let (path, text) = {
            let document = self.active_document()?;
            (document.path.clone(), document.text.clone())
        };
        let symbols = self.retex_symbols.clone()?;
        let hash = provider::hash(serde_json::to_string(&symbols).ok()?.as_bytes());
        if self.retex_provider.is_none() || self.retex_provider_path.as_ref() != Some(&path) || self.retex_provider_symbols != hash {
            self.retex_provider = Some(provider::Provider::new(&path, &text, &symbols));
            self.retex_provider_path = Some(path);
            self.retex_provider_symbols = hash;
        }
        let provider = self.retex_provider.as_mut()?;
        provider.update_text(&text);
        Some(provider)
    }

    /// Hover from the last retex build, for what the local index does not know.
    fn provider_hover(&mut self, offset: usize) -> Option<String> {
        let text = self.active_document()?.text.clone();
        self.ensure_retex_provider()?.hover(&text, offset)
    }

    fn provider_completions(&mut self, offset: usize) -> Vec<String> {
        let Some(text) = self.active_document().map(|document| document.text.clone()) else { return Vec::new() };
        self.ensure_retex_provider().map(|provider| provider.completions(&text, offset)).unwrap_or_default()
    }

    /// Definition or references from the retex provider, as `path`/`line`/`column` objects.
    fn provider_definition(&mut self, offset: usize) -> Option<Value> {
        let text = self.active_document()?.text.clone();
        let locations = self.ensure_retex_provider()?.definition(&text, offset);
        let location = locations.into_iter().next()?;
        let column = self.location_column(&location);
        Some(json!({ "path": location.path, "line": location.line + 1, "column": column, "kind": "provider" }))
    }

    fn provider_references(&mut self, offset: usize, include_declaration: bool) -> Vec<Value> {
        let Some(text) = self.active_document().map(|document| document.text.clone()) else { return Vec::new() };
        let locations = self.ensure_retex_provider().map(|provider| provider.references(&text, offset, include_declaration)).unwrap_or_default();
        locations
            .into_iter()
            .map(|location| {
                let column = self.location_column(&location);
                json!({ "path": location.path, "line": location.line + 1, "column": column })
            })
            .collect()
    }

    /// Converts a provider location's UTF-16 column to a 1-based character column.
    fn location_column(&self, location: &provider::Location) -> u32 {
        let text = self
            .documents
            .iter()
            .find(|document| document.path == location.path)
            .map(|document| document.text.clone())
            .or_else(|| self.project.as_ref().and_then(|project| project.read_text(&location.path).ok()));
        let Some(line) = text.as_ref().and_then(|text| text.split('\n').nth(location.line as usize)) else { return location.character + 1 };
        let mut units = 0u32;
        let mut chars = 0u32;
        for ch in line.chars() {
            if units >= location.character {
                break;
            }
            units += ch.len_utf16() as u32;
            chars += 1;
        }
        chars + 1
    }

    fn is_latex_citation_completion(&self, cursor: usize) -> bool {
        self.active_document().is_some_and(|doc| {
            FileKind::from_path(&doc.path) == FileKind::Tex
                && self
                    .completion_reference_cache
                    .reference(&doc.text, cursor, FileKind::Tex)
                    .is_some_and(|reference| reference.kind == completion::ReferenceKind::Citation)
        })
    }

    /// Start a new displayed citation request on editor/focus/context/refresh
    /// changes. Kept separate from explicit requests to avoid disk reads on
    /// unchanged UI frames. Applying a cached row never trusts this cache.
    pub fn invalidate_interactive_citation_completion(&self) {
        self.interactive_citation_completion.borrow_mut().take();
    }

    pub fn interactive_completions(&self, cursor: usize) -> Vec<String> {
        let Some(doc) = self.active_document() else {
            self.invalidate_interactive_citation_completion();
            return Vec::new();
        };
        if self.has_pending_draft(&doc.path) {
            self.invalidate_interactive_citation_completion();
            return Vec::new();
        }
        if !self.is_latex_citation_completion(cursor) {
            self.invalidate_interactive_citation_completion();
            return self.completions(cursor);
        }
        if doc.text.len() as u64 > pho_typeset_project::MAX_FILE_BYTES
            || self.pending_recovery_count() > 0
            || self.local_reference.is_some()
            || self.reference_cleanup_unverified.is_some()
        {
            self.invalidate_interactive_citation_completion();
            return Vec::new();
        }
        let mut cache = self.interactive_citation_completion.borrow_mut();
        if let Some(entry) = cache
            .as_ref()
            .filter(|entry| entry.path == doc.path && entry.text == doc.text && entry.cursor == cursor && entry.revision == self.revision())
        {
            return entry.names.clone();
        }
        let names = self.completions(cursor);
        *cache = Some(InteractiveCitationCompletion {
            path: doc.path.clone(),
            text: doc.text.clone(),
            cursor,
            revision: self.revision(),
            names: names.clone(),
        });
        names
    }

    pub fn completions(&self, cursor: usize) -> Vec<String> {
        let Some(doc) = self.active_document() else { return Vec::new() };
        if self.has_pending_draft(&doc.path) {
            return Vec::new();
        }
        let kind = FileKind::from_path(&doc.path);
        if let Some(reference) = self.completion_reference_cache.reference(&doc.text, cursor, kind) {
            let mut values = match reference.kind {
                completion::ReferenceKind::Citation => {
                    if doc.text.len() as u64 > pho_typeset_project::MAX_FILE_BYTES {
                        return Vec::new();
                    }
                    self.checked_bibliography_evidence().map_or_else(Vec::new, |evidence| {
                        evidence
                            .locations
                            .into_iter()
                            .filter_map(|(key, locations)| {
                                (locations.len() == 1
                                    && key.starts_with(reference.prefix)
                                    && key != reference.prefix
                                    && Self::citation_rename_key_valid(&key))
                                .then_some(key)
                            })
                            .take(6)
                            .collect()
                    })
                }
                completion::ReferenceKind::Label => self.latex_label_completion.choices(&doc.path, &self.documents),
                completion::ReferenceKind::TypstAt => {
                    let bibliography = self.live_bibliography();
                    let mut values: Vec<String> = bibliography.citation_keys().into_iter().map(str::to_string).collect();
                    values.extend(self.label_choices());
                    values
                }
                completion::ReferenceKind::Input => self.file_choices(|file| matches!(file.kind, FileKind::Tex)),
                completion::ReferenceKind::Image => self.file_choices(|file| matches!(file.kind, FileKind::Image)),
                completion::ReferenceKind::Bibliography => self.file_choices(|file| matches!(file.kind, FileKind::Bib)),
                completion::ReferenceKind::TypstInclude => self.file_choices(|file| matches!(file.kind, FileKind::Typst)),
            };
            values.sort();
            values.dedup();
            values.retain(|value| value.starts_with(reference.prefix) && value != reference.prefix);
            values.truncate(6);
            return values;
        }
        completion::at(&doc.text, cursor, kind).map_or_else(Vec::new, |token| {
            let mut names: Vec<String> = token.suggestions().map(str::to_string).collect();
            for name in self.definition_choices(kind) {
                if name.starts_with(token.prefix) && name != token.prefix && !names.contains(&name) {
                    names.push(name);
                }
            }
            names.truncate(6);
            names
        })
    }

    fn complete(&mut self, cursor: usize, name: &str) -> Result<usize> {
        self.invalidate_interactive_citation_completion();
        let doc = self.active_document().ok_or(EngineError::NoProject)?;
        if self.has_pending_draft(&doc.path) {
            return Err(EngineError::PendingRecovery);
        }
        let invalid = || EngineError::BadParams { cmd: "editor.complete".into(), message: "suggestion no longer matches the cursor".into() };
        let citation = self.is_latex_citation_completion(cursor);
        if !self.completions(cursor).iter().any(|suggestion| suggestion == name) {
            return Err(if citation { EngineError::CitationCompletionStale } else { invalid() });
        }
        let kind = FileKind::from_path(&doc.path);
        let (byte_range, prefix) = if let Some(reference) = self.completion_reference_cache.reference(&doc.text, cursor, kind) {
            (reference.byte_range, reference.prefix)
        } else if let Some(token) = completion::at(&doc.text, cursor, kind) {
            (token.byte_range, token.prefix)
        } else {
            return Err(invalid());
        };
        // The UI/JSON cursor is a character offset. String::replace_range
        // requires byte offsets. Recheck the exact current UTF-8 suffix
        // before changing the buffer, even if a parser later returns a bad range.
        if completion::byte_offset(&doc.text, cursor) != Some(byte_range.end)
            || doc.text.get(byte_range.clone()) != Some(prefix)
            || !name.starts_with(prefix)
            || name == prefix
        {
            return Err(invalid());
        }
        if citation {
            search::result_size_check(doc.text.len().saturating_sub(byte_range.len()).saturating_add(name.len()))?;
        }
        let new_cursor = cursor.checked_sub(prefix.chars().count()).and_then(|start| start.checked_add(name.chars().count())).ok_or_else(invalid)?;
        let doc = self.active_document_mut().ok_or(EngineError::NoProject)?;
        doc.text.replace_range(byte_range, name);
        doc.dirty = true;
        self.recovery_dirty = true;
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        Ok(new_cursor)
    }

    /// Re-scan the project's files while keeping open buffers, after outside changes.
    pub fn refresh_project(&mut self) -> Result<()> {
        self.invalidate_interactive_citation_completion();
        let Some(project) = self.project.as_mut() else { return Err(EngineError::NoProject) };
        project.refresh_files()?;
        project.reload_config()?;
        self.refresh_labels();
        self.refresh_bibliography();
        Ok(())
    }

    pub fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    pub fn documents(&self) -> &[Document] {
        &self.documents
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active
    }

    pub fn document(&self, index: usize) -> Option<&Document> {
        self.documents.get(index)
    }

    pub fn document_mut(&mut self, index: usize) -> Option<&mut Document> {
        self.documents.get_mut(index)
    }

    pub fn active_document(&self) -> Option<&Document> {
        self.active.and_then(|index| self.documents.get(index))
    }

    pub fn active_document_mut(&mut self) -> Option<&mut Document> {
        self.active.and_then(|index| self.documents.get_mut(index))
    }

    fn set_active_with_epoch(&mut self, active: Option<usize>) {
        if self.active != active {
            self.ai_scope_changed();
            self.structured_epoch = Arc::new(());
            self.invalidate_structured_modal_grants();
        }
        self.active = active;
    }

    pub fn set_active(&mut self, index: usize) -> bool {
        if index < self.documents.len() {
            self.set_active_with_epoch(Some(index));
            true
        } else {
            false
        }
    }

    pub fn close_document(&mut self, index: usize) -> bool {
        // A reference close must go through the explicit command that checkpoints/discards
        // its manual-only recovery record first, even if the user edited it back to clean.
        if self.documents.get(index).is_some_and(|doc| self.local_reference_pending_path() == Some(doc.path.as_path())) {
            return false;
        }
        self.close_document_with_discard(index, false)
    }

    fn close_document_with_discard(&mut self, index: usize, discard: bool) -> bool {
        let Some(document) = self.documents.get(index) else { return false };
        if document.dirty && !discard {
            return false;
        }
        if self.last_review_receipt.is_some()
            && self.last_transaction.as_ref().is_some_and(|transaction| transaction.edits.iter().any(|edit| edit.path == document.path))
        {
            self.last_review_receipt = None;
            self.last_transaction = None;
            self.last_structured_transaction = None;
            self.caption_grant = None;
            self.formula_grant = None;
            self.asset_modal = None;
        }
        let removed_reference = self.local_reference_pending_path() == Some(document.path.as_path());
        let refresh_checked_bib = removed_reference
            || (FileKind::from_path(&document.path) == FileKind::Bib
                && (self.checked_reference_bibliography.is_some() || self.local_reference.is_some()));
        if removed_reference {
            self.local_reference = None;
            self.last_transaction = None;
            self.last_structured_transaction = None;
            self.invalidate_structured_modal_grants();
            if let Some(recovery) = &mut self.recovery {
                recovery.finish_reference_checkpoint();
            }
        }
        self.structured_epoch = Arc::new(());
        self.invalidate_structured_modal_grants();
        self.ai_scope_changed();
        self.latex_label_completion.forget_open(&self.documents[index].path);
        self.documents.remove(index);
        self.active = match self.active {
            Some(active) if active == index => {
                if self.documents.is_empty() {
                    None
                } else {
                    Some(active.min(self.documents.len() - 1))
                }
            }
            Some(active) if active > index => Some(active - 1),
            other => other,
        };
        if refresh_checked_bib {
            self.refresh_discarded_reference_projection();
        }
        true
    }

    pub fn open_project(&mut self, root: impl AsRef<Path>) -> Result<()> {
        self.open_project_inner(root.as_ref(), None, false)
    }

    pub fn open_project_with_main(&mut self, root: &Path, main: Option<&Path>) -> Result<()> {
        self.open_project_inner(root, main, false)
    }

    fn open_project_inner(&mut self, root: &Path, main: Option<&Path>, discard: bool) -> Result<()> {
        if let Some(error) = self.reference_cleanup_error() {
            return Err(error);
        }
        if !discard && self.documents.iter().any(|document| document.dirty) {
            return Err(EngineError::UnsavedChanges);
        }
        let project = Project::open_with_main(root, main)?;
        // Review is unavailable if we cannot pin the opened project directory. Ordinary
        // project opening remains available on platforms without checked review traversal.
        let review_root_pin = review_source::pin_project_root(project.root()).ok();
        let path = project.main().to_path_buf();
        let text = project.read_text(&path)?;
        let relative = project.relative(&path);
        let same_root = self.recovery.as_ref().is_some_and(|store| store.root == project.root());
        let recovery = if same_root {
            None
        } else {
            self.recovery_dir.as_deref().map(|base| Recovery::open(base, project.root())).transpose().map_err(EngineError::Recovery)?
        };
        self.write_recovery(None, false)?;
        if !same_root {
            self.recovery = recovery;
        }
        self.recovery_dirty = false;
        self.search_job = None;
        self.search_sources.clear();
        self.ai_scope_changed();
        self.ai_diagnostic_epoch = self.ai_diagnostic_epoch.wrapping_add(1);
        self.cancel_build();
        if let Some(job) = self.git_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(job) = self.forge_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.current_build = None;
        self.build_activation = Arc::new(());
        self.saved_source_epoch = Arc::new(());
        self.build_saved_superseded = false;
        self.verified_save_event = None;
        self.build_publication_unverified = false;
        self.accepted_build_evidence = None;
        self.build_progress = None;
        self.history = self.history_base.as_deref().and_then(|base| history::History::open(base, project.root()).ok());
        // A new project's first autosave takes a snapshot, whatever the last project did.
        self.last_history_capture = None;
        self.review_root_pin = review_root_pin;
        self.project = Some(project);
        self.completion_reference_cache = completion::ReferenceCache::default();
        self.invalidate_interactive_citation_completion();
        self.documents = vec![Document { path, relative, original: text.clone(), text, dirty: false }];
        self.structured_epoch = Arc::new(());
        self.invalidate_structured_modal_grants();
        self.active = Some(0);
        self.toolchain = None;
        self.engine = None;
        self.bib_usage_files.clear();
        // The worker's sandbox names the old project, so it cannot build the new one.
        self.retex = None;
        self.retex_symbols = None;
        self.retex_provider = None;
        self.retex_provider_path = None;
        self.status = BuildStatus::Idle;
        self.last_duration = Duration::ZERO;
        self.diagnostics.clear();
        self.log_text.clear();
        self.last_good_pdf = None;
        self.accepted_artifacts = None;
        self.synctex = None;
        self.bibliography = Bibliography::default();
        self.last_error = None;
        self.last_delta = None;
        self.last_transaction = None;
        self.last_structured_transaction = None;
        self.invalidate_structured_modal_grants();
        self.last_review_receipt = None;
        self.local_reference = None;
        self.checked_reference_bibliography = None;
        self.refresh_bibliography();
        self.refresh_labels();
        // Do not adopt an existing PDF on open: it may be stale or from a failed build. The
        // preview starts empty and is filled by a successful build in this session.
        Ok(())
    }

    pub fn open_file(&mut self, path: impl AsRef<Path>) -> Result<usize> {
        let path = path.as_ref();
        let canonical = path.canonicalize().map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        if let Some(index) = self.documents.iter().position(|document| document.path == canonical) {
            self.set_active_with_epoch(Some(index));
            return Ok(index);
        }
        let Some(project) = self.project.as_ref() else { return Err(EngineError::NoProject) };
        if self.recovery.is_some() && !project.contains(&canonical) {
            return Err(EngineError::Io("open the file's project before editing a source outside the current project".into()));
        }
        let text = project.read_text(&canonical)?;
        let relative = project.relative(&canonical);
        self.documents.push(Document { path: canonical, relative, original: text.clone(), text, dirty: false });
        let index = self.documents.len() - 1;
        self.authorize_open_latex_completion(index);
        self.set_active_with_epoch(Some(index));
        Ok(index)
    }

    /// Apply whole-buffer replacements atomically: every `before` must still match. The set is
    /// kept as the last transaction so [`Session::undo_last_transaction`] can revert it.
    pub fn apply_transaction(&mut self, edits: Vec<BufferEdit>) -> Result<usize> {
        self.apply_transaction_inner(edits, true)
    }

    // Review uses the same atomic buffer transaction without refreshing unrelated disk
    // paths. Completion already sees open buffers; saved indexes refresh on explicit Save.
    fn apply_transaction_inner(&mut self, mut edits: Vec<BufferEdit>, refresh_indexes: bool) -> Result<usize> {
        if edits.is_empty() {
            return Err(EngineError::Io("the transaction is empty".into()));
        }
        // `open_file` stores canonical paths; callers may pass an equivalent non-canonical path
        // (a different spelling, short name, or symlinked parent). Resolve each edit to the open
        // document's canonical path before comparing and storing it for undo.
        for edit in &mut edits {
            let canonical = edit.path.canonicalize().ok();
            let resolved = self
                .documents
                .iter()
                .find(|document| document.path == edit.path || canonical.as_ref().is_some_and(|canonical| document.path == *canonical))
                .map(|document| document.path.clone())
                .ok_or_else(|| EngineError::Io(format!("{} is not open", edit.path.display())))?;
            edit.path = resolved;
        }
        for edit in &edits {
            let current = self
                .documents
                .iter()
                .find(|document| document.path == edit.path)
                .ok_or_else(|| EngineError::Io(format!("{} is not open", edit.path.display())))?;
            if current.text != edit.before {
                return Err(EngineError::SourceChanged(edit.path.clone()));
            }
        }
        Ok(self.commit_validated_transaction(edits, refresh_indexes))
    }

    /// In-memory commit, only after all exact source/buffer preconditions have passed.
    fn commit_validated_transaction(&mut self, edits: Vec<BufferEdit>, refresh_indexes: bool) -> usize {
        for edit in &edits {
            if let Some(document) = self.documents.iter_mut().find(|document| document.path == edit.path) {
                document.text.clone_from(&edit.after);
                document.dirty = true;
            }
        }
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        self.recovery_dirty = true;
        let count = edits.len();
        self.last_delta = Some(Transaction { edits: edits.clone(), revision: self.revision });
        self.last_transaction = Some(Transaction { edits, revision: self.revision });
        self.last_structured_transaction = None;
        self.invalidate_structured_modal_grants();
        self.last_review_receipt = None;
        if refresh_indexes {
            self.refresh_labels();
            self.refresh_bibliography();
        }
        count
    }

    /// Revert the last generic transaction when no later edit has happened; buffers stay dirty.
    /// Checked table/caption/asset/formula/agent edits require kind-specific receipts, even after context/revision change.
    pub fn undo_last_transaction(&mut self) -> Result<usize> {
        if matches!(self.last_structured_transaction, Some(StructuredTransactionKind::CheckedTable(revision))
            if self.last_transaction.as_ref().is_some_and(|transaction| transaction.revision == revision))
        {
            return Err(EngineError::Io("use Undo table edit for the checked table transaction".into()));
        }
        if matches!(self.last_structured_transaction, Some(StructuredTransactionKind::CheckedCaption(revision))
            if self.last_transaction.as_ref().is_some_and(|transaction| transaction.revision == revision))
        {
            return Err(EngineError::Io("use Undo caption edit for the checked caption transaction".into()));
        }
        if matches!(self.last_structured_transaction, Some(StructuredTransactionKind::CheckedAsset(revision))
            if self.last_transaction.as_ref().is_some_and(|transaction| transaction.revision == revision))
        {
            return Err(EngineError::Io("use Undo image change for the checked asset transaction".into()));
        }
        if matches!(self.last_structured_transaction, Some(StructuredTransactionKind::CheckedFormula(revision))
            if self.last_transaction.as_ref().is_some_and(|transaction| transaction.revision == revision))
        {
            return Err(EngineError::Io("use Undo equation edit for the checked formula transaction".into()));
        }
        if matches!(self.last_structured_transaction, Some(StructuredTransactionKind::CheckedAgent(revision))
            if self.last_transaction.as_ref().is_some_and(|transaction| transaction.revision == revision))
        {
            return Err(EngineError::Io("use Undo AI changes for the checked proposal transaction".into()));
        }
        self.undo_last_transaction_inner(self.last_structured_transaction != Some(StructuredTransactionKind::RawTable(self.revision)))
    }

    fn undo_last_transaction_inner(&mut self, refresh_indexes: bool) -> Result<usize> {
        if self.last_review_receipt.is_some() {
            return Err(EngineError::Io("use Undo acceptance for the active review transaction".into()));
        }
        if self.can_undo_local_reference() {
            return Err(EngineError::Io("use Undo reference insertion for the active reference transaction".into()));
        }
        {
            let Some(transaction) = &self.last_transaction else { return Err(EngineError::Io("no transaction to undo".into())) };
            if transaction.revision != self.revision {
                return Err(EngineError::Io("the buffer changed after this transaction".into()));
            }
            for edit in &transaction.edits {
                let Some(document) = self.documents.iter().find(|document| document.path == edit.path) else {
                    return Err(EngineError::Io(format!("{} is no longer open", edit.path.display())));
                };
                if document.text != edit.after {
                    return Err(EngineError::SourceChanged(edit.path.clone()));
                }
            }
        }
        let Some(transaction) = self.last_transaction.take() else { return Err(EngineError::Io("no transaction to undo".into())) };
        self.last_structured_transaction = None;
        self.invalidate_structured_modal_grants();
        self.last_review_receipt = None;
        for edit in &transaction.edits {
            if let Some(document) = self.documents.iter_mut().find(|document| document.path == edit.path) {
                document.text.clone_from(&edit.before);
                document.dirty = true;
            }
        }
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        self.recovery_dirty = true;
        let count = transaction.edits.len();
        let inverse: Vec<BufferEdit> = transaction
            .edits
            .iter()
            .map(|edit| BufferEdit { path: edit.path.clone(), before: edit.after.clone(), after: edit.before.clone() })
            .collect();
        self.last_delta = Some(Transaction { edits: inverse, revision: self.revision });
        if refresh_indexes {
            self.refresh_labels();
            self.refresh_bibliography();
        }
        Ok(count)
    }

    /// Reload a clean document after an external edit. Dirty buffers are never discarded.
    /// Returns whether content changed; deletion/read failure preserves the existing buffer.
    pub fn reload_clean_document(&mut self, index: usize) -> Result<bool> {
        let document = self.documents.get(index).ok_or(EngineError::NoProject)?;
        if document.dirty {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        if document.path.canonicalize().ok().as_deref() != Some(document.path.as_path()) {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        let text = self.project.as_ref().ok_or(EngineError::NoProject)?.read_text(&document.path)?;
        if text == document.text {
            return Ok(false);
        }
        let document = &mut self.documents[index];
        document.original.clone_from(&text);
        document.text = text;
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        self.refresh_labels();
        self.refresh_bibliography();
        Ok(true)
    }

    /// Dirty conflict, take theirs: replace the buffer with disk content the user saw.
    /// `theirs` is the snapshot from `file.compare_disk`; a newer disk edit invalidates it.
    pub fn take_disk(&mut self, index: usize, theirs: &str) -> Result<bool> {
        if self.documents.get(index).is_some_and(|doc| self.local_reference_pending_path() == Some(doc.path.as_path())) {
            return Err(local_bib_import::pending_error());
        }
        let document = self.documents.get(index).ok_or(EngineError::NoProject)?;
        if !document.dirty {
            return Ok(false);
        }
        if document.path.canonicalize().ok().as_deref() != Some(document.path.as_path()) {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        let disk = self.project.as_ref().ok_or(EngineError::NoProject)?.read_text(&document.path)?;
        if disk != theirs {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        let document = &mut self.documents[index];
        document.original.clone_from(&disk);
        document.text = disk;
        document.dirty = false;
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        self.recovery_dirty = true;
        self.refresh_labels();
        self.refresh_bibliography();
        Ok(true)
    }

    /// Dirty conflict, keep mine: write the buffer over the disk only after the user chose it,
    /// and only while disk still matches the snapshot they chose against.
    pub fn keep_mine(&mut self, index: usize, theirs: &str) -> Result<bool> {
        if self.documents.get(index).is_some_and(|doc| self.local_reference_pending_path() == Some(doc.path.as_path())) {
            return Err(local_bib_import::pending_error());
        }
        let document = self.documents.get(index).ok_or(EngineError::NoProject)?;
        if !document.dirty {
            return Ok(false);
        }
        if document.path.canonicalize().ok().as_deref() != Some(document.path.as_path()) {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        let disk = self.project.as_ref().ok_or(EngineError::NoProject)?.read_text(&document.path)?;
        if disk != theirs {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        self.verified_save_event = None;
        self.write_dirty_document(index, Some(theirs))?;
        self.capture_history();
        Ok(true)
    }

    /// Dirty conflict, save copy: write the buffer beside the file without touching either side.
    /// The sibling copy may be visible to project scans, but neither original nor buffer is changed.
    pub fn save_conflict_copy(&mut self, index: usize) -> Result<PathBuf> {
        if self.documents.get(index).is_some_and(|doc| self.local_reference_pending_path() == Some(doc.path.as_path())) {
            return Err(local_bib_import::pending_error());
        }
        use std::io::Write as _;
        let document = self.documents.get(index).ok_or(EngineError::NoProject)?;
        let name = document.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let path = document.path.with_file_name(format!("{name}.conflict"));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        // create_new succeeded: even a subsequent write failure can leave a
        // scan-visible sibling. A refused duplicate never reaches this note.
        self.note_checked_source_attempt();
        let document = self.documents.get(index).ok_or(EngineError::NoProject)?;
        file.write_all(document.text.as_bytes()).map_err(|error| EngineError::Io(format!("{}: {error}", path.display())))?;
        Ok(path)
    }

    pub fn save_active(&mut self) -> Result<()> {
        self.verified_save_event = None;
        let index = self.active.ok_or(EngineError::NoProject)?;
        self.save_document(index)
    }

    /// Saves one document and takes a history snapshot (an explicit save, as Ctrl+S).
    pub fn save_document(&mut self, index: usize) -> Result<()> {
        self.verified_save_event = None;
        self.save_document_written(index).map(|_| ())
    }

    // Preserve the actual positive checked-write result through the existing
    // recovery checkpoint. Neither estimating from dirty/revision nor running
    // a second save establishes a verified Save notification.
    fn save_document_written(&mut self, index: usize) -> Result<bool> {
        let reference =
            self.local_reference_pending_path().filter(|path| self.documents.get(index).is_some_and(|doc| doc.path == *path)).map(Path::to_path_buf);
        let written = self.write_dirty_document(index, None)?;
        if written {
            self.capture_history();
        }
        match (reference, self.checkpoint_recovery()) {
            (Some(path), Err(error)) if self.local_reference.is_none() => Err(self.reference_save_partial(path, Some(error), None)),
            (_, result) => result.map(|()| written),
        }
    }

    /// Writes document `index` if it has unsaved changes. Returns whether it did; the history
    /// snapshot is the caller's. `expected` accepts a disk snapshot the caller already verified
    /// (conflict resolution), even when it differs from both the buffer and its original.
    fn write_dirty_document(&mut self, index: usize, expected: Option<&str>) -> Result<bool> {
        if self.documents.get(index).is_some_and(|doc| self.local_reference_pending_path() == Some(doc.path.as_path())) {
            return self.write_local_reference_document(index, expected);
        }
        let refresh_bib =
            self.documents.get(index).is_some_and(|document| document.path.extension().and_then(|extension| extension.to_str()) == Some("bib"));
        let document = self.documents.get_mut(index).ok_or(EngineError::NoProject)?;
        if !document.dirty {
            return Ok(false);
        }
        if document.path.canonicalize().ok().as_deref() != Some(document.path.as_path()) {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        let current = self.project.as_ref().ok_or(EngineError::NoProject)?.read_text(&document.path)?;
        if current != document.original && current != document.text && expected != Some(current.as_str()) {
            return Err(EngineError::SourceChanged(document.path.clone()));
        }
        let mut attempted = false;
        let result = write_document_checked(document, &current, &mut attempted).map_err(|failure| match failure {
            WriteFailure::Changed => EngineError::SourceChanged(document.path.clone()),
            WriteFailure::Io(error) => EngineError::Io(format!("{}: {error}", document.path.display())),
        });
        if result.is_ok() {
            document.dirty = false;
            document.original.clone_from(&document.text);
        }
        // This synchronous checked write (including a possible rollback) may
        // have changed the source that a pending worker used, even on Err.
        // Retire it before propagating an error or checkpointing recovery.
        if attempted {
            self.note_checked_source_attempt();
        }
        result?;
        self.recovery_dirty = true;
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_structured_modal_grants();
        if refresh_bib {
            self.refresh_bibliography();
        } else {
            self.refresh_labels();
        }
        Ok(true)
    }

    fn capture_history(&mut self) {
        let (Some(history), Some(project)) = (self.history.as_ref(), self.project.as_ref()) else { return };
        self.last_history_capture = Some(Instant::now());
        if let Err(error) = history.capture(project) {
            self.last_error = Some(format!("history: {error}"));
        }
    }

    /// Conservative submission scan: unresolved citations/references and missing figures.
    /// Open buffers win over disk; commented text is skipped. This is not a compliance check.
    pub fn preflight(&mut self, ignore_grammar: &[String]) -> Result<Value> {
        self.refresh_labels();
        let Some(project) = &self.project else { return Err(EngineError::NoProject) };
        let mut sources: Vec<(String, String)> = self
            .documents
            .iter()
            .filter(|document| matches!(FileKind::from_path(&document.path), FileKind::Tex | FileKind::Typst))
            .map(|document| (document.relative.clone(), document.text.clone()))
            .collect();
        for file in project.files().iter().filter(|file| matches!(file.kind, FileKind::Tex | FileKind::Typst)) {
            if !self.documents.iter().any(|document| document.path == file.path)
                && let Ok(text) = project.read_text(&file.path)
            {
                sources.push((file.relative.clone(), text));
            }
        }
        let bibliography = self.checked_bibliography_evidence();
        let bibliography_missing = |key: &str| bibliography.as_ref().is_some_and(|evidence| !evidence.locations.contains_key(key));
        // This is the project's existing checked inventory, not a host
        // path lookup. Do not probe a path supplied by a Typst document.
        let checked_paths: std::collections::HashSet<&str> = project.files().iter().map(|file| file.relative.as_str()).collect();
        // The ordinary checked root-relative image advisory remains intact.
        // Add alternate directory evidence only for the exact same source
        // as the checked compile root, without reading any candidate image.
        let main_relative = project.main_relative();
        let main_graphics_dirs = sources.iter().find(|(relative, _)| relative == &main_relative).and_then(|(_, text)| {
            if FileKind::from_path(project.main()) != FileKind::Tex {
                return None;
            }
            let dirs = preflight::latex_direct_graphics_paths(text)?;
            let mut checked_main = false;
            self.checked_project_sources(
                |kind| kind == FileKind::Tex,
                false,
                |path, _, checked| {
                    if path == project.main() {
                        if checked != text {
                            return None;
                        }
                        checked_main = true;
                    }
                    Some(())
                },
            )?;
            checked_main.then_some(dirs)
        });
        // Preflight is a source-level check, not the existing deduplicated
        // completion/write index. Retain locations and separate the engines:
        // a label in an unrelated Typst source cannot satisfy a LaTeX ref.
        let mut tex_labels: std::collections::BTreeMap<String, Vec<(&str, u32)>> = std::collections::BTreeMap::new();
        let mut typst_labels: std::collections::BTreeMap<String, Vec<(&str, u32)>> = std::collections::BTreeMap::new();
        for (relative, text) in &sources {
            let (labels, definitions) = if FileKind::from_path(Path::new(relative)) == FileKind::Typst {
                (&mut typst_labels, preflight::typst_label_locations(text))
            } else {
                (&mut tex_labels, preflight::latex_label_locations(text))
            };
            for definition in definitions {
                labels.entry(definition.key).or_default().push((relative, definition.line));
            }
        }
        let mut issues = Vec::new();
        for (relative, text) in &sources {
            if FileKind::from_path(Path::new(relative)) == FileKind::Typst {
                for (line, key) in preflight::typst_citation_locations(text) {
                    // @key can be a bibliography citation or a document label in Typst.
                    if bibliography_missing(&key) && !typst_labels.contains_key(&key) {
                        issues.push(json!({ "kind": "reference", "file": relative, "line": line, "key": key }));
                    }
                }
                for usage in preflight::typst_explicit_uses(text) {
                    let key = usage.key;
                    let kind = match usage.kind {
                        preflight::TypstUseKind::Cite if bibliography_missing(&key) => "citation",
                        preflight::TypstUseKind::PageReference if !typst_labels.contains_key(&key) => "reference",
                        preflight::TypstUseKind::Reference if bibliography_missing(&key) && !typst_labels.contains_key(&key) => "typst-reference",
                        _ => continue,
                    };
                    issues.push(json!({"kind":kind,"file":relative,"line":usage.line,"key":key}));
                }
                for dependency in preflight::typst_dependencies(text) {
                    let kind = match preflight::typst_project_path(relative, &dependency.path) {
                        preflight::CheckedProjectPath::OutsideRoot => "typst-dependency-outside",
                        preflight::CheckedProjectPath::Local(path) if !checked_paths.contains(path.as_str()) => "typst-dependency",
                        _ => continue,
                    };
                    issues
                        .push(json!({"kind":kind,"file":relative,"line":dependency.line,"key":dependency.path,"dependency":dependency.kind.name()}));
                }
            } else {
                for finding in preflight::findings(text) {
                    match finding {
                        preflight::Finding::Citation { line, key } if bibliography_missing(&key) => {
                            issues.push(json!({ "kind": "citation", "file": relative, "line": line, "key": key }));
                        }
                        preflight::Finding::Reference { line, key } if !tex_labels.contains_key(&key) => {
                            issues.push(json!({ "kind": "reference", "file": relative, "line": line, "key": key }));
                        }
                        preflight::Finding::Image { line, path } => {
                            let kind = match preflight::latex_project_path(&path) {
                                preflight::CheckedProjectPath::OutsideRoot => "image-outside",
                                preflight::CheckedProjectPath::Local(path)
                                    if !latex_checked_image_exists(&checked_paths, &path)
                                        && !(relative == &main_relative
                                            && main_graphics_dirs.as_ref().is_some_and(|dirs| {
                                                dirs.iter().any(|dir| latex_checked_image_exists(&checked_paths, &format!("{dir}/{path}")))
                                            })) =>
                                {
                                    "image"
                                }
                                _ => continue,
                            };
                            issues.push(json!({ "kind": kind, "file": relative, "line": line, "key": path }));
                        }
                        _ => {}
                    }
                }
                for dependency in preflight::latex_dependencies(text) {
                    let kind = match preflight::latex_project_path(&dependency.path) {
                        preflight::CheckedProjectPath::OutsideRoot => "latex-dependency-outside",
                        preflight::CheckedProjectPath::Local(path)
                            if !dependency.kind.candidates(&path).iter().any(|candidate| checked_paths.contains(candidate.as_str())) =>
                        {
                            "latex-dependency"
                        }
                        _ => continue,
                    };
                    issues
                        .push(json!({"kind":kind,"file":relative,"line":dependency.line,"key":dependency.path,"dependency":dependency.kind.name()}));
                }
            }
            for (line, word) in preflight::doubled_words(text) {
                issues.push(json!({ "kind": "writing", "file": relative, "line": line, "key": word }));
            }
            for (line, rule, message) in preflight::grammar(text) {
                if ignore_grammar.iter().any(|ignored| ignored == rule) {
                    continue;
                }
                issues.push(json!({ "kind": "grammar", "file": relative, "line": line, "key": message, "rule": rule }));
            }
        }
        if let Some(evidence) = &bibliography {
            issues.extend(self.latex_direct_bibliography_advisories(evidence).unwrap_or_default());
        } else {
            issues.push(json!({"kind":"bibliography-check-incomplete"}));
        }
        // Every location of a repeated literal definition is advisory
        // evidence. Alternate documents or macro branches may not execute
        // together, so never claim a proven compiler duplicate or delete it.
        for labels in [&mut tex_labels, &mut typst_labels] {
            for (key, locations) in labels.iter_mut().filter(|(_, locations)| locations.len() > 1) {
                locations.sort_unstable();
                for &(file, line) in locations.iter() {
                    issues.push(json!({ "kind": "duplicate-label", "file": file, "line": line, "key": key }));
                }
            }
        }
        // The same fresh, checked sample establishes every duplicate
        // occurrence (including the first) and project-wide key membership.
        if let Some(evidence) = &bibliography {
            for (key, locations) in evidence.locations.iter().filter(|(_, locations)| locations.len() > 1) {
                let mut locations = locations.iter().map(|(path, line)| (project.relative(path.as_ref()), *line)).collect::<Vec<_>>();
                locations.sort_unstable();
                for (file, line) in locations {
                    issues.push(json!({ "kind": "duplicate-citation-key", "file": file, "line": line, "key": key }));
                }
            }
        }
        // Typesetting warnings from the last build already carry a file and line; they are the
        // only overfull/underfull evidence the project has without a real validator.
        for diagnostic in self.diagnostics() {
            if diagnostic.severity == Severity::Warning
                && (diagnostic.message.starts_with("Overfull ") || diagnostic.message.starts_with("Underfull "))
            {
                issues.push(json!({
                    "kind": "typeset",
                    "file": diagnostic.file,
                    "line": diagnostic.line.unwrap_or(0),
                    "key": diagnostic.message,
                }));
            }
        }
        Ok(json!({ "issues": issues, "bibliography_complete": bibliography.is_some() }))
    }

    fn checked_bibliography_evidence(&self) -> Option<CheckedBibEvidence> {
        // A pending local-reference transaction is not an ordinary checked
        // source sample. Never refresh or adopt its uncommitted paths here.
        if self.local_reference.is_some() || self.reference_cleanup_unverified.is_some() {
            return None;
        }
        const MAX_PREFLIGHT_BIB_ENTRIES: usize = 100_000;
        let mut remaining_entries = MAX_PREFLIGHT_BIB_ENTRIES;
        let mut evidence = CheckedBibEvidence::default();
        self.checked_project_sources(
            |kind| kind == FileKind::Bib,
            false,
            |path, _, text| {
                let parsed = pho_typeset_bib::BibFile::parse_text(path.to_path_buf(), text);
                if !parsed.errors.is_empty() {
                    return None;
                }
                remaining_entries = remaining_entries.checked_sub(parsed.entries.len())?;
                evidence.source_digests.insert(path.to_path_buf(), review_exchange::source_digest(text.as_bytes()));
                let shared_path: Arc<Path> = Arc::from(path);
                for entry in parsed.entries {
                    evidence.locations.entry(entry.key).or_default().push((shared_path.clone(), entry.start_line));
                }
                Some(())
            },
        )?;
        Some(evidence)
    }

    /// Read-only source advisory for the checked compile-root source only.
    /// This is not compiler resolution, and never overrides ordinary citation checks.
    fn latex_direct_bibliography_advisories(&self, evidence: &CheckedBibEvidence) -> Option<Vec<Value>> {
        let project = self.project.as_ref()?;
        if FileKind::from_path(project.main()) != FileKind::Tex {
            return None;
        }
        let mut main_findings = None;
        let mut declared = None;
        self.checked_latex_navigation_sources(true, |path, kind, text| {
            if path == project.main() {
                let resources = preflight::latex_direct_bib_resources(text)?;
                let mut paths = std::collections::HashSet::new();
                for resource in resources {
                    let preflight::CheckedProjectPath::Local(local) = preflight::latex_project_path(&resource.path) else { return None };
                    let candidates = resource.kind.candidates(&local);
                    let mut checked = candidates
                        .iter()
                        .filter_map(|candidate| project.files().iter().find(|file| file.kind == FileKind::Bib && file.relative == *candidate));
                    let path = checked.next()?.path.as_path();
                    if checked.next().is_some() {
                        return None;
                    }
                    paths.insert(path.to_path_buf());
                }
                main_findings = Some(preflight::findings(text));
                declared = Some(paths);
            // Reuse exactly the ordinary fresh projection. If a source
            // changed between samples, no direct-resource claim is made.
            } else if kind == FileKind::Bib && evidence.source_digests.get(path) != Some(&review_exchange::source_digest(text.as_bytes())) {
                return None;
            }
            Some(())
        })?;
        let declared = declared?;
        if !declared.iter().all(|path| evidence.source_digests.contains_key(path)) {
            return None;
        }
        let mut issues = Vec::new();
        for finding in main_findings? {
            if let preflight::Finding::Citation { line, key } = finding
                && evidence.locations.get(&key).is_some_and(|locations| locations.len() == 1 && !declared.contains(locations[0].0.as_ref()))
            {
                issues.push(json!({ "kind": "citation-direct-resource", "file": project.main_relative(), "line": line, "key": key }));
            }
        }
        Some(issues)
    }

    /// Writes the project's source files (not build artifacts) to a ZIP at `dest`.
    pub fn export_zip(&mut self, dest: &Path) -> Result<Value> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let root = project.root().to_owned();
        let io_error = |error: std::io::Error| EngineError::Io(format!("{}: {error}", dest.display()));
        let uncertain = || EngineError::Io("Could not verify the ZIP output destination; choose a known folder".into());
        // Unlike the conservative import epoch classification, an unknown
        // output location cannot authorize the outside replacement policy.
        if root.canonicalize().ok().as_deref() != Some(root.as_path()) {
            return Err(uncertain());
        }
        let parent = dest.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let canonical_parent = parent.canonicalize().map_err(io_error)?;
        let dest_canonical = canonical_parent.join(dest.file_name().ok_or_else(uncertain)?);
        let contained = dest_canonical.starts_with(&root) || root.starts_with(&dest_canonical);
        if contained {
            if !dest.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| extension.eq_ignore_ascii_case("zip")) {
                return Err(EngineError::Io("Choose a new .zip filename inside the project".into()));
            }
            match fs::symlink_metadata(&dest_canonical) {
                Ok(_) => return Err(EngineError::Io("The ZIP output already exists inside the project; choose a new filename".into())),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(io_error(error)),
            }
        }
        let stem = project.main().file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let files: Vec<(String, PathBuf)> = project
            .files()
            .iter()
            .filter(|file| !archive::is_build_artifact(&file.relative, &stem))
            // Never archive the archive itself when it is saved inside the project.
            .filter(|file| dest_canonical != file.path)
            .map(|file| (file.relative.clone(), file.path.clone()))
            .collect();
        let chosen = if contained { dest_canonical.as_path() } else { dest };
        let prepared = archive::prepare_zip(chosen, &root, &files).map_err(io_error)?;
        // Private compression/sync has finished. Recheck the classification,
        // without claiming a cross-process lock or a race-free path transaction.
        if parent.canonicalize().ok().as_deref() != Some(canonical_parent.as_path()) || root.canonicalize().ok().as_deref() != Some(root.as_path()) {
            return Err(uncertain());
        }
        let mode = if contained {
            // A final in-project publication attempt may affect the source
            // view. No-clobber enforces the policy even if the name appeared
            // after preflight; this is not an auto-Compile Save event.
            self.note_checked_source_attempt();
            archive::ZipPublish::CreateNew
        } else {
            // Keep existing outside output replacement semantics.
            archive::ZipPublish::Replace
        };
        let count = prepared.publish(mode).map_err(io_error)?;
        Ok(json!({ "path": dest, "files": count }))
    }

    pub fn history_entries(&self) -> Result<Value> {
        let history = self.history.as_ref().ok_or_else(|| EngineError::Io("history is unavailable for this project".into()))?;
        let entries = history.entries().map_err(|error| EngineError::Io(error.to_string()))?;
        Ok(json!({ "entries": entries }))
    }

    pub fn capture_history_now(&self) -> Result<Value> {
        let (history, project) = match (self.history.as_ref(), self.project.as_ref()) {
            (Some(history), Some(project)) => (history, project),
            _ => return Err(EngineError::Io("history is unavailable for this project".into())),
        };
        let entry = history.capture(project).map_err(|error| EngineError::Io(error.to_string()))?;
        Ok(json!({ "entry": entry }))
    }

    /// Read a verified saved snapshot without allocating an additional JSON representation.
    pub fn history_snapshot_files(&self, id: &str) -> Result<Vec<(PathBuf, String)>> {
        let history = self.history.as_ref().ok_or_else(|| EngineError::Io("history is unavailable for this project".into()))?;
        history.files(id).map_err(|error| EngineError::Io(error.to_string()))
    }

    /// Sample current source for comparison, not for autosave or restore. Pending recovery
    /// is not silently omitted and dirty conflicts use the same checked source boundary.
    pub fn history_current_files(&self) -> Result<HistoryCurrentFiles> {
        if self.pending_recovery_count() > 0 {
            return Err(EngineError::PendingRecovery);
        }
        let (history, project) = match (self.history.as_ref(), self.project.as_ref()) {
            (Some(history), Some(project)) => (history, project),
            _ => return Err(EngineError::Io("history is unavailable for this project".into())),
        };
        let dirty: Vec<history::DirtyText<'_>> = self
            .documents
            .iter()
            .filter(|doc| doc.dirty)
            .map(|doc| history::DirtyText { path: &doc.path, original: &doc.original, text: &doc.text })
            .collect();
        history.current_files(project, &dirty).map_err(|error| EngineError::Io(error.to_string()))
    }

    pub fn restore_history(&mut self, id: &str) -> Result<Value> {
        if let Some(error) = self.reference_cleanup_error() {
            return Err(error);
        }
        if self.local_reference.is_some() {
            return Err(local_bib_import::pending_error());
        }
        if self.pending_recovery_count() > 0 {
            return Err(EngineError::PendingRecovery);
        }
        let (history, project) = match (self.history.as_ref(), self.project.as_ref()) {
            (Some(history), Some(project)) => (history, project),
            _ => return Err(EngineError::Io("history is unavailable for this project".into())),
        };
        let root = project.root().to_path_buf();
        let unsaved: Vec<history::DirtyText<'_>> = self
            .documents
            .iter()
            .filter(|doc| doc.dirty)
            .map(|doc| history::DirtyText { path: &doc.path, original: &doc.original, text: &doc.text })
            .collect();
        let outcome = history.restore(id, project, &unsaved).map_err(|error| EngineError::Io(error.to_string()))?;
        // A rolled-back or failed canonical attempt can still retire a pending worker,
        // independently of which files are safe to reconcile below.
        if outcome.source_attempted {
            self.note_checked_source_attempt();
        }
        self.last_history_capture = Some(Instant::now());
        // A failure after an earlier replacement must reconcile that committed prefix. A
        // target whose post-commit bytes cannot be verified must NOT replace an open buffer.
        let affected = !outcome.restored.is_empty() || !outcome.uncertain.is_empty();
        let mut recovery_warning = None;
        let mut recovery_refreshed = false;
        let mut index_warning = None;
        if affected {
            self.last_good_pdf = None;
            self.accepted_build_evidence = None;
            self.accepted_artifacts = None;
            self.synctex = None;
            self.last_transaction = None;
            self.last_structured_transaction = None;
            self.invalidate_structured_modal_grants();
            self.last_review_receipt = None;
            self.last_delta = None;
            self.bib_usage_files.clear();
            for (path, text) in &outcome.restored {
                if let Some(document) = self.documents.iter_mut().find(|document| document.path == *path) {
                    document.text.clone_from(text);
                    document.original.clone_from(text);
                    document.dirty = false;
                }
            }
            self.revision = self.revision.wrapping_add(1);
            self.invalidate_structured_modal_grants();
            self.recovery_dirty = true;
            recovery_warning = self.checkpoint_recovery().err().map(|error| error.to_string());
            recovery_refreshed = self.recovery.is_some() && recovery_warning.is_none();
            index_warning = self.refresh_history_indexes(&outcome.root_guard);
        }
        let paths: Vec<&Path> = outcome.restored.iter().filter_map(|(path, _)| path.strip_prefix(&root).ok()).collect();
        let uncertain: Vec<&Path> = outcome.uncertain.iter().filter_map(|path| path.strip_prefix(&root).ok()).collect();
        Ok(json!({
            "restored": outcome.restored.len(),
            "restored_paths": paths,
            "uncertain_paths": uncertain,
            "total": outcome.total,
            "backup_id": outcome.backup.id,
            "partial_warning": outcome.warning,
            "affected": affected,
            "recovery_warning": recovery_warning,
            "recovery_refreshed": recovery_refreshed,
            "index_warning": index_warning,
        }))
    }

    /// A restore may have failed because a target was replaced by a link/FIFO. Refresh the
    /// project index, then derive labels and bibliography only from checked regular sources,
    /// rather than reopening an unverified path as part of partial-failure reconciliation.
    fn refresh_history_indexes(&mut self, root: &history_io::Directory) -> Option<String> {
        self.labels.clear();
        self.latex_label_completion = label_completion::Index::default();
        self.tex_definitions.clear();
        self.typst_definitions.clear();
        self.bibliography = Bibliography::default();
        let project = self.project.as_mut()?;
        if let Err(error) = root.verify() {
            return Some(error.to_string());
        }
        let mut fresh = project.clone();
        if let Err(error) = fresh.refresh_files() {
            return Some(error.to_string());
        }
        if let Err(error) = root.verify() {
            return Some(error.to_string());
        }
        *project = fresh;
        let mut labels = std::collections::BTreeSet::new();
        let mut bib_paths = Vec::new();
        let mut bib_buffers = std::collections::HashMap::new();
        let mut remaining = 64 * 1024 * 1024_u64;
        let mut incomplete = false;
        for file in project.files().iter().filter(|file| matches!(file.kind, FileKind::Tex | FileKind::Typst | FileKind::Bib)) {
            if root.verify().is_err() {
                incomplete = true;
                break;
            }
            let checked = file.path.parent().zip(file.path.file_name()).and_then(|(parent, name)| {
                history_io::Directory::open(parent).ok()?.read(name, pho_typeset_project::MAX_FILE_BYTES.min(remaining)).ok()
            });
            let Some(checked) = checked else {
                incomplete = true;
                continue;
            };
            let text = if let Some(document) = self.documents.iter().find(|document| document.path == file.path) {
                document.text.clone()
            } else {
                let Ok(text) = String::from_utf8(checked.bytes) else {
                    incomplete = true;
                    continue;
                };
                text
            };
            if text.len() as u64 > remaining {
                incomplete = true;
                continue;
            }
            remaining -= text.len() as u64;
            match file.kind {
                FileKind::Tex => {
                    labels.extend(completion::labels(&text, file.kind));
                    self.tex_definitions.extend(completion::definitions(&text, file.kind));
                }
                FileKind::Typst => {
                    labels.extend(completion::labels(&text, file.kind));
                    self.typst_definitions.extend(completion::definitions(&text, file.kind));
                }
                FileKind::Bib => {
                    bib_paths.push(file.path.clone());
                    bib_buffers.insert(file.path.clone(), text);
                }
                _ => {}
            }
        }
        self.labels = labels.into_iter().collect();
        self.refresh_latex_label_completion();
        self.tex_definitions.sort();
        self.tex_definitions.dedup();
        self.typst_definitions.sort();
        self.typst_definitions.dedup();
        self.bibliography = Bibliography::load_with_buffers(bib_paths, &bib_buffers);
        incomplete.then(|| "some source indexes could not be refreshed safely".into())
    }

    /// Saves every edited document and takes one history snapshot for them all.
    pub fn save_all(&mut self) -> Result<usize> {
        self.verified_save_event = None;
        let (saved, result) = self.write_all_dirty();
        if saved > 0 {
            self.capture_history();
        }
        result.map(|()| saved)
    }

    /// Writes every edited document, stopping at the first that fails, and checkpoints recovery.
    /// Returns how many were written even when one failed, so the caller still snapshots those
    /// before it reports the error.
    fn write_all_dirty(&mut self) -> (usize, Result<()>) {
        self.write_dirty_except(&[], false)
    }

    fn write_dirty_except(&mut self, excluded: &[PathBuf], autosave: bool) -> (usize, Result<()>) {
        let mut saved = 0;
        let mut result = Ok(());
        let reference = self.local_reference_pending_path().map(Path::to_path_buf);
        for index in 0..self.documents.len() {
            if excluded.contains(&self.documents[index].path)
                || (autosave && self.local_reference_pending_path() == Some(self.documents[index].path.as_path()))
            {
                continue;
            }
            match self.write_dirty_document(index, None) {
                Ok(written) => saved += usize::from(written),
                Err(error) => {
                    result = Err(error);
                    break;
                }
            }
        }
        let verified_reference = reference.filter(|_| self.local_reference.is_none());
        let checkpoint = if saved > 0 || verified_reference.is_some() { self.checkpoint_recovery() } else { Ok(()) };
        // Save All can commit the reference and still fail on a later document or on recovery
        // cleanup. Report both outcomes rather than suggesting the reference was not saved.
        if let Some(path) = verified_reference {
            let recovery = checkpoint.err();
            let other = result.err();
            result = if recovery.is_some() || other.is_some() { Err(self.reference_save_partial(path, recovery, other)) } else { Ok(()) };
        } else if let Err(error) = checkpoint
            && result.is_ok()
        {
            result = Err(error);
        }
        (saved, result)
    }

    pub fn mark_dirty(&mut self, index: usize) {
        if let Some(document) = self.documents.get_mut(index) {
            document.dirty = true;
            self.recovery_dirty = true;
            self.revision = self.revision.wrapping_add(1);
            self.invalidate_structured_modal_grants();
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Saves every edited document, as [`Session::save_all`], but snapshots the history only when
    /// [`AUTOSAVE_HISTORY_INTERVAL`] has passed since the last snapshot. Autosave runs after every
    /// pause in typing; a snapshot each time read the whole project and wrote it out on the UI
    /// thread, and pushed the older snapshots out of the history within minutes.
    pub fn autosave(&mut self) -> Result<usize> {
        self.autosave_except(&[])
    }

    /// Autosave ordinary edits without publishing recovered buffers before explicit Save.
    pub fn autosave_except(&mut self, excluded: &[PathBuf]) -> Result<usize> {
        self.verified_save_event = None;
        if let Some(error) = self.reference_cleanup_error() {
            return Err(error);
        }
        let (saved, result) = self.write_dirty_except(excluded, true);
        let due = self.last_history_capture.is_none_or(|last| last.elapsed() >= AUTOSAVE_HISTORY_INTERVAL);
        if saved > 0 && due {
            self.capture_history();
        }
        result.map(|()| saved)
    }

    /// Re-read every `.bib` file in the project.
    pub fn refresh_bibliography(&mut self) {
        self.invalidate_interactive_citation_completion();
        if self.local_reference.is_some() {
            return;
        }
        if self.checked_reference_bibliography.is_some() {
            self.refresh_discarded_reference_projection();
            return;
        }
        let paths: Vec<PathBuf> = self
            .project
            .as_ref()
            .map(|project| project.files().iter().filter(|file| file.kind == FileKind::Bib).map(|file| file.path.clone()).collect())
            .unwrap_or_default();
        // Open `.bib` buffers (including unsaved and restored drafts) win over disk.
        let buffers: std::collections::HashMap<PathBuf, String> = self
            .documents
            .iter()
            .filter(|document| document.path.extension().and_then(|extension| extension.to_str()) == Some("bib"))
            .map(|document| (document.path.clone(), document.text.clone()))
            .collect();
        self.bibliography = Bibliography::load_with_buffers(paths, &buffers);
    }

    pub fn bibliography(&self) -> &Bibliography {
        &self.bibliography
    }

    /// The cached bibliography, or a fresh one when an open `.bib` buffer has unsaved edits.
    /// Cached bibliography, or disk plus open `.bib` buffers when one has unsaved edits.
    pub fn live_bibliography(&self) -> std::borrow::Cow<'_, Bibliography> {
        if self.local_reference.is_some() {
            return std::borrow::Cow::Borrowed(&self.bibliography);
        }
        if let Some(revision) = self.checked_reference_bibliography {
            return if revision == self.revision {
                std::borrow::Cow::Borrowed(&self.bibliography)
            } else {
                std::borrow::Cow::Owned(self.checked_reference_projection())
            };
        }
        let dirty: Vec<(PathBuf, String)> = self
            .documents
            .iter()
            .filter(|document| document.dirty && document.path.extension().and_then(|extension| extension.to_str()) == Some("bib"))
            .map(|document| (document.path.clone(), document.text.clone()))
            .collect();
        if dirty.is_empty() {
            return std::borrow::Cow::Borrowed(&self.bibliography);
        }
        let paths: Vec<PathBuf> = self
            .project
            .as_ref()
            .map(|project| project.files().iter().filter(|file| file.kind == FileKind::Bib).map(|file| file.path.clone()).collect())
            .unwrap_or_default();
        let buffers: std::collections::HashMap<PathBuf, String> = dirty.into_iter().collect();
        std::borrow::Cow::Owned(Bibliography::load_with_buffers(paths, &buffers))
    }

    pub fn toolchain(&mut self) -> &Toolchain {
        self.toolchain.get_or_insert_with(Toolchain::detect)
    }

    pub fn toolchain_summary(&mut self) -> String {
        self.toolchain().summary()
    }

    pub fn engine(&self) -> Option<Engine> {
        self.engine.or_else(|| self.project.as_ref().and_then(|project| project.config().engine()))
    }

    /// The user's per-build options (stop on first error, draft mode) for later builds.
    pub fn set_build_options(&mut self, options: pho_typeset_build::BuildOptions) {
        self.build_options = options;
    }

    pub fn set_engine(&mut self, engine: Option<Engine>) {
        self.engine = engine;
    }

    pub fn last_duration(&self) -> Duration {
        self.last_duration
    }

    pub fn build_timed_out(&self) -> bool {
        self.last_build_timed_out
    }

    /// The last progress line of the running build, when the backend reports any.
    pub fn build_progress(&self) -> Option<&str> {
        self.build_progress.as_deref()
    }

    /// The retex worker's confinement, once it has started.
    pub fn retex_confinement(&self) -> Option<&'static str> {
        self.retex.as_ref()?.lock().ok().map(|worker| worker.confinement())
    }

    /// Starts the retex worker if needed and returns its actual sandbox confinement
    /// (`full`, `files-only` or `none`) so the UI can gate and explain the build.
    pub fn retex_confinement_status(&mut self) -> Result<String> {
        let root = {
            let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
            if project.is_typst() {
                return Err(EngineError::Io("the retex backend compiles LaTeX only".into()));
            }
            project.root().to_path_buf()
        };
        if self.retex.is_none() {
            let compiler = pho_typeset_tex::Compiler::spawn(&root).map_err(EngineError::Io)?;
            self.retex = Some(Arc::new(Mutex::new(compiler)));
        }
        Ok(self.retex_confinement().unwrap_or("unknown").to_owned())
    }

    pub fn status(&self) -> BuildStatus {
        self.status
    }

    pub fn has_build_worker(&self) -> bool {
        self.job.is_some()
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub fn log_text(&self) -> &str {
        &self.log_text
    }

    /// Sticky until verified publication or a successful project activation.
    /// A prior rendered PDF may remain visible as previous, not current.
    pub fn build_publication_unverified(&self) -> bool {
        self.build_publication_unverified
    }

    /// Consume the exact successful publication's input evidence, never an in-flight
    /// request or a manual preview adoption. A newer accepted request clears it.
    pub fn take_accepted_build_evidence(&mut self) -> Option<AcceptedBuildEvidence> {
        let receipt = self.accepted_build_evidence.take();
        if self.status == BuildStatus::Succeeded && !self.build_publication_unverified && self.last_good_pdf.is_some() { receipt } else { None }
    }

    /// The last pending build was stopped because a later ordinary checked
    /// source write could have superseded its input. Not a PDF taint or F01 proof.
    #[doc(hidden)]
    pub fn build_saved_superseded(&self) -> bool {
        self.build_saved_superseded
    }

    pub fn last_good_pdf(&self) -> Option<&Path> {
        self.last_good_pdf.as_deref()
    }

    pub fn synctex(&self) -> Option<&SyncIndex> {
        self.synctex.as_ref().filter(|_| self.accepted_artifacts.as_ref().is_some_and(|receipt| receipt.verify_sync(self).is_ok()))
    }

    pub fn recovery_warning_path(&self) -> Option<&Path> {
        self.recovery.as_ref()?.warning.as_deref()
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn build_command(&self) -> Option<String> {
        self.project.as_ref().map(|project| {
            let toolchain = self.toolchain.as_ref();
            let engine = self.engine.or_else(|| project.config().engine());
            let chosen =
                if project.is_typst() { Engine::Typst } else { toolchain.and_then(|t| t.choose(engine)).or(engine).unwrap_or(Engine::Latexmk) };
            format!("{} {}", chosen.id(), project.main_relative())
        })
    }

    pub fn start_build(&mut self, trusted: bool) -> Result<u64> {
        self.start_build_with(trusted, Backend::External)
    }

    /// Starts a build with the chosen backend. `Retex` starts its worker here, so a machine
    /// without the sandbox or TeX Live fails instead of silently using the external toolchain.
    pub fn start_build_with(&mut self, trusted: bool, backend: Backend) -> Result<u64> {
        self.start_build_with_timeout(trusted, backend, None)
    }

    /// `timeout` is the retex backend's own time limit; the external toolchain keeps the CLI's
    /// process-level timeout.
    pub fn start_build_with_timeout(&mut self, trusted: bool, backend: Backend, timeout: Option<Duration>) -> Result<u64> {
        self.start_build_with_policy(trusted, backend, timeout, false)
    }

    /// Like [`Session::start_build_with_timeout`], plus `allow_unconfined` for an explicit,
    /// confirmed build on a machine where the retex worker has no OS sandbox (`none`).
    pub fn start_build_with_policy(&mut self, trusted: bool, backend: Backend, timeout: Option<Duration>, allow_unconfined: bool) -> Result<u64> {
        if let Some(error) = self.reference_cleanup_error() {
            return Err(error);
        }
        if self.has_pending_local_reference() {
            return Err(EngineError::Io("save, undo, or discard the pending reference draft before compiling".into()));
        }
        if !self.setup_stopped() {
            return Err(EngineError::Io("wait until the cancelled compiler install finishes stopping".into()));
        }
        if self.project.is_none() {
            return Err(EngineError::NoProject);
        }
        if !trusted {
            return Err(EngineError::UntrustedProject);
        }
        if self.setup_job.is_some() {
            return Err(EngineError::Io("wait until the compiler install finishes, or cancel it".into()));
        }
        match backend {
            Backend::External => {
                let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
                let toolchain = self.toolchain.get_or_insert_with(Toolchain::detect);
                let plan = pho_typeset_build::plan_trusted_with(project, toolchain, self.engine, self.build_options)?;
                self.start_build_run(BuildRun::External(plan))
            }
            Backend::Retex => {
                let (root, main, artifacts) = {
                    let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
                    if project.is_typst() {
                        return Err(EngineError::Io("the retex backend compiles LaTeX only".into()));
                    }
                    let root = project.root().to_path_buf();
                    let main = project.main().strip_prefix(&root).unwrap_or(project.main()).to_string_lossy().into_owned();
                    let artifacts = pho_typeset_build::artifact_paths(project).map_err(|error| EngineError::Io(error.to_string()))?;
                    (root, main, artifacts)
                };
                if self.retex.is_none() {
                    let compiler = pho_typeset_tex::Compiler::spawn(&root).map_err(EngineError::Io)?;
                    self.retex = Some(Arc::new(Mutex::new(compiler)));
                }
                let confinement = self.retex_confinement().unwrap_or("unknown");
                retex_confinement_gate(confinement, allow_unconfined)?;
                self.start_build_run(BuildRun::Retex(RetexPlan {
                    root,
                    main,
                    pdf_path: artifacts.pdf_path,
                    log_path: artifacts.log_path,
                    synctex_path: artifacts.synctex_path,
                    timeout,
                }))
            }
        }
    }

    #[cfg(test)]
    fn start_build_with_plan(&mut self, plan: BuildPlan) -> Result<u64> {
        self.start_build_run(BuildRun::External(plan))
    }

    fn start_build_run(&mut self, run: BuildRun) -> Result<u64> {
        // A fresh explicit request is not a replay of a Save notification.
        self.verified_save_event = None;
        let id = self.next_id;
        let next = id.checked_add(1).ok_or_else(|| EngineError::Io("build request identity exhausted".into()))?;
        let authority = build_publication::Authority::new(self, id).map_err(|error| EngineError::Io(error.to_string()))?;
        self.next_id = next;
        self.ai_diagnostic_epoch = self.ai_diagnostic_epoch.wrapping_add(1);
        self.build_progress = None;
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
            self.queued_build = Some((authority, run));
            self.status = BuildStatus::Cancelling;
        } else {
            self.spawn_build(authority, run, false)?;
        }
        self.accepted_build_evidence = None;
        self.current_build = Some(id);
        self.build_saved_superseded = false;
        self.last_error = None;
        Ok(id)
    }

    // Ordinary checked Save is synchronous on the Session owner. A later
    // possible canonical source replacement invalidates both pending owners
    // and an unused notification, before any next request or owner poll.
    fn note_checked_source_attempt(&mut self) {
        self.saved_source_epoch = Arc::new(());
        self.verified_save_event = None;
        self.accepted_build_evidence = None;
        self.retire_saved_build();
    }

    fn retire_saved_build(&mut self) -> bool {
        if self.current_build.is_some() && self.cancel_build() {
            self.build_saved_superseded = true;
            true
        } else {
            false
        }
    }

    fn spawn_build(&mut self, authority: Arc<build_publication::Authority>, run: BuildRun, queued: bool) -> Result<()> {
        authority.verify_session(self).map_err(|error| EngineError::Io(error.to_string()))?;
        // A synchronous immediate request already sampled at acceptance. Only
        // a queued request crosses another owner turn before its worker starts.
        let input_evidence = if queued { authority.input_sample.at_queued_spawn(self) } else { authority.input_sample.clone() };
        let stage = build_publication::Stage::create(authority.clone(), &run).map_err(|error| EngineError::Io(error.to_string()))?;
        let id = authority.id;
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (progress, progress_rx) = mpsc::channel();
        let worker_cancel = cancel.clone();
        let retex = self.retex.clone();
        std::thread::Builder::new()
            .name("pho-typeset-build".into())
            .spawn(move || {
                let result = if worker_cancel.load(Ordering::Relaxed) {
                    let mut report = failed_report(id, "build", "the build was stopped before starting", Duration::ZERO);
                    report.cancelled = true;
                    build_publication::PreparedJob::seal(stage, report)
                } else {
                    match stage.redirected(run) {
                        Ok(private_run) => {
                            let report = run_build(id, private_run, worker_cancel, retex, progress);
                            build_publication::PreparedJob::seal(stage, report)
                        }
                        Err(error) => {
                            build_publication::PreparedJob::failed_stage(stage, failed_report(id, "build", &error.to_string(), Duration::ZERO))
                        }
                    }
                };
                let _ = tx.send(result);
            })
            .map_err(|error| EngineError::Io(error.to_string()))?;
        self.job = Some(BuildJob { id, authority, input_evidence, rx, progress: progress_rx, cancel });
        self.status = BuildStatus::Running;
        Ok(())
    }

    /// Drain worker results. Only the active owner can publish, in this
    /// synchronous Session mutation; completed but unpolled workers cannot
    /// write canonical artifacts after Stop, replacement, project switch or
    /// a known later checked source-write attempt.
    pub fn poll_build(&mut self) -> bool {
        // A known saved-source mismatch is supersession, not an uncertain
        // canonical publication. Check both current owner positions before
        // accepting any stale progress, report or queued worker spawn.
        let saved_stale = self.job.as_ref().is_some_and(|job| self.current_build == Some(job.id) && !job.authority.matches_saved_source(self))
            || self.queued_build.as_ref().is_some_and(|(owner, _)| self.current_build == Some(owner.id) && !owner.matches_saved_source(self));
        let mut changed = saved_stale && self.retire_saved_build();
        let Some(job) = self.job.take() else { return changed };
        // Main selection can also change within an existing Session.
        if self.current_build == Some(job.id) && !job.authority.belongs(self) {
            job.cancel.store(true, Ordering::Relaxed);
            self.current_build = None;
            self.build_progress = None;
            self.status = BuildStatus::Cancelling;
            changed = true;
        }
        let active = self.current_build == Some(job.id) && job.authority.belongs(self) && !job.cancel.load(Ordering::Relaxed);
        while let Ok(line) = job.progress.try_recv() {
            if active {
                self.build_progress = Some(line);
                changed = true;
            }
        }
        let result = match job.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                self.job = Some(job);
                return changed;
            }
            result => result,
        };
        if let Some((authority, plan)) = self.queued_build.take() {
            // Destroy the revoked candidate and its private stage before
            // granting the one latest queued request authority to run.
            drop(result);
            drop(job);
            let id = authority.id;
            let spawn = if self.current_build == Some(id) {
                self.spawn_build(authority, plan, true)
            } else {
                Err(EngineError::Io("queued build request is no longer current".into()))
            };
            if let Err(error) = spawn {
                self.current_build = None;
                self.status = BuildStatus::Failed;
                self.last_error = Some(error.to_string());
            }
            return true;
        }
        if !active {
            if self.current_build == Some(job.id) {
                self.current_build = None;
            }
            if self.status == BuildStatus::Cancelling {
                self.status = BuildStatus::Cancelled;
                return true;
            }
            return changed;
        }
        match result {
            Ok(prepared) => {
                if prepared.report.id != job.id || !Arc::ptr_eq(&prepared.authority, &job.authority) {
                    self.status = BuildStatus::Failed;
                    self.last_error = Some("build publication request mismatch".into());
                } else if prepared.report.cancelled || job.cancel.load(Ordering::Relaxed) {
                    self.status = BuildStatus::Cancelled;
                } else {
                    let (report, uncertain, artifacts) = match job.authority.verify_session(self) {
                        Ok(()) => prepared.publish(&mut self.accepted_artifacts),
                        Err(error) => prepared.reject(error),
                    };
                    if uncertain {
                        self.build_publication_unverified = true;
                        self.accepted_build_evidence = None;
                        self.accepted_artifacts = None;
                        self.synctex = None;
                        self.retex_symbols = None;
                        self.retex_provider = None;
                        self.retex_provider_path = None;
                    } else if report.success {
                        self.build_publication_unverified = false;
                        self.accepted_artifacts = artifacts;
                        if report.pdf.is_some() && self.accepted_artifacts.is_some() {
                            let inputs = job.input_evidence.at_completion(self);
                            self.accepted_build_evidence = Some(AcceptedBuildEvidence { id: job.id, inputs });
                        }
                    }
                    self.apply_report(report);
                }
            }
            Err(_) => {
                self.status = BuildStatus::Failed;
                self.last_error = Some("the build worker stopped unexpectedly".into());
            }
        }
        self.current_build = None;
        true
    }

    pub fn cancel_build(&mut self) -> bool {
        if let Some(job) = &self.job {
            self.verified_save_event = None;
            self.build_saved_superseded = false;
            job.cancel.store(true, Ordering::Relaxed);
            self.queued_build = None;
            self.current_build = None;
            self.build_progress = None;
            self.status = BuildStatus::Cancelling;
            true
        } else {
            false
        }
    }

    fn apply_report(&mut self, report: BuildReport) {
        self.ai_diagnostic_epoch = self.ai_diagnostic_epoch.wrapping_add(1);
        self.last_duration = report.duration;
        self.last_build_timed_out = report.timed_out;
        self.log_text = report.log;
        self.diagnostics = report.diagnostics;
        self.last_error = report.error;
        if report.cancelled {
            self.status = BuildStatus::Cancelled;
            return;
        }
        if report.success {
            self.last_good_pdf = report.pdf;
            self.status = BuildStatus::Succeeded;
            self.synctex = report.synctex;
            if let Some(symbols) = report.symbols {
                self.retex_symbols = Some(symbols);
                self.retex_provider = None;
            }
        } else {
            self.status = BuildStatus::Failed;
        }
    }

    pub fn sync_forward(&self, file: &Path, line: u32) -> SyncResult<ForwardPoint> {
        match self.synctex() {
            Some(index) => index.forward(file, line),
            None => SyncResult::IndexMissing,
        }
    }

    pub fn sync_inverse(&self, page: u32, x: f32, y: f32) -> SyncResult<InversePoint> {
        match self.synctex() {
            Some(index) => index.inverse(page, x, y),
            None => SyncResult::IndexMissing,
        }
    }

    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value> {
        if self.local_reference.is_some() && matches!(id, "bib.rename.preview" | "bib.rename.apply" | "bib.usage" | "bib.refresh") {
            return Err(local_bib_import::pending_error());
        }
        match id {
            "project.open" => {
                let path = string_param(params, "path")?;
                let main = params.get("main").map(|_| string_param(params, "main")).transpose()?;
                let discard = params.get("discard").and_then(Value::as_bool) == Some(true);
                self.open_project_inner(Path::new(&path), main.as_deref().map(Path::new), discard)?;
                let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
                Ok(json!({
                    "root": project.root(),
                    "main": project.main_relative(),
                    "files": project.files().len(),
                    "warnings": project.warnings(),
                }))
            }
            "project.info" => {
                let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
                Ok(json!({
                    "root": project.root(),
                    "main": project.main_relative(),
                    "files": project.files().len(),
                    "warnings": project.warnings(),
                    "tools": self.toolchain.as_ref().map(Toolchain::summary),
                }))
            }
            "file.open" => {
                let path = string_param(params, "path")?;
                let index = self.open_file(path)?;
                let document = self.documents.get(index).ok_or(EngineError::NoProject)?;
                Ok(json!({ "path": document.path, "relative": document.relative }))
            }
            // Views are clean right after a project opens; clearing them in one step avoids one
            // recovery-snapshot rewrite per tab. Drafts already on disk are left untouched.
            "file.close_all" => {
                let discard = params.get("discard").and_then(Value::as_bool) == Some(true);
                if !discard && self.documents.iter().any(|document| document.dirty) {
                    return Err(EngineError::UnsavedChanges);
                }
                // Like `file.close`: keep dirty buffers as drafts unless the caller discards them.
                self.write_recovery(None, !discard)?;
                self.ai_scope_changed();
                self.documents.clear();
                self.set_active_with_epoch(None);
                let removed_reference = self.local_reference.take().is_some();
                if removed_reference {
                    self.last_transaction = None;
                    self.last_structured_transaction = None;
                    self.invalidate_structured_modal_grants();
                    if let Some(recovery) = &mut self.recovery {
                        recovery.finish_reference_checkpoint();
                    }
                }
                if removed_reference || self.checked_reference_bibliography.is_some() {
                    self.refresh_discarded_reference_projection();
                }
                Ok(json!({ "closed": true }))
            }
            "file.close" => {
                let index = params
                    .get("index")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid tab index".into() })?;
                let discard = params.get("discard").and_then(Value::as_bool) == Some(true);
                if !discard && self.document(index).is_some_and(|document| document.dirty) {
                    return Err(EngineError::UnsavedChanges);
                }
                self.write_recovery(Some(index), true)?;
                Ok(json!({ "closed": self.close_document_with_discard(index, discard) }))
            }
            "file.compare_disk" => {
                let document = self.active_document().ok_or(EngineError::NoProject)?;
                if document.path.canonicalize().ok().as_deref() != Some(document.path.as_path()) {
                    return Err(EngineError::SourceChanged(document.path.clone()));
                }
                let disk = if self.local_reference_pending_path() == Some(document.path.as_path()) {
                    self.checked_local_reference_disk()?
                } else {
                    self.project.as_ref().ok_or(EngineError::NoProject)?.read_text(&document.path)?
                };
                Ok(json!({
                    "path": document.path, "revision": self.revision,
                    "base": document.original, "ours": document.text, "theirs": disk,
                    "dirty": document.dirty,
                }))
            }
            "file.take_disk" | "file.keep_mine" => {
                let theirs = string_param(params, "theirs")?;
                let index = self.active.ok_or(EngineError::NoProject)?;
                let changed = if id == "file.take_disk" { self.take_disk(index, &theirs)? } else { self.keep_mine(index, &theirs)? };
                Ok(json!({ "changed": changed, "revision": self.revision }))
            }
            "file.save_conflict_copy" => {
                let index = self.active.ok_or(EngineError::NoProject)?;
                Ok(json!({ "path": self.save_conflict_copy(index)? }))
            }
            "file.merge_preview" | "file.merge_apply" => {
                if self.active_document().is_some_and(|doc| self.local_reference_pending_path() == Some(doc.path.as_path())) {
                    return Err(local_bib_import::pending_error());
                }
                let (path, base, ours) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.original.clone(), document.text.clone())
                };
                let disk = self.project.as_ref().ok_or(EngineError::NoProject)?.read_text(&path)?;
                let token = merge_token(&base, &ours, &disk);
                let merged = diffy::merge(&base, &ours, &disk);
                if id == "file.merge_preview" {
                    return Ok(json!({
                        "base": base, "ours": ours, "theirs": disk,
                        "merged": merged.as_ref().unwrap_or_else(|conflict| conflict),
                        "conflict": merged.is_err(), "token": token, "revision": self.revision,
                    }));
                }
                let expected = params
                    .get("token")
                    .and_then(Value::as_u64)
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing merge token".into() })?;
                if expected != token {
                    return Err(EngineError::Io("the file or buffer changed since the merge preview".into()));
                }
                let Ok(after) = merged else {
                    return Err(EngineError::Io("the merge has conflicts; resolve them by hand or keep one version".into()));
                };
                if after == ours {
                    return Ok(json!({ "changed": false, "revision": self.revision }));
                }
                let was_dirty = self.active_document().is_some_and(|document| document.dirty);
                self.apply_transaction(vec![BufferEdit { path: path.clone(), before: ours, after }])?;
                // Re-read after the transaction: if the disk changed while applying, roll the
                // merge back so a stale "theirs" is never presented as applied.
                let unchanged = self.project.as_ref().ok_or(EngineError::NoProject)?.read_text(&path).is_ok_and(|text| text == disk);
                if !unchanged {
                    let _ = self.undo_last_transaction();
                    if let Some(document) = self.documents.iter_mut().find(|document| document.path == path) {
                        document.dirty = was_dirty;
                    }
                    return Err(EngineError::Io("the file changed while applying the merge; preview again".into()));
                }
                // The merged buffer is now based on the disk snapshot the user saw, so a save
                // writes it and a later merge preview uses it as the common ancestor.
                if let Some(document) = self.documents.iter_mut().find(|document| document.path == path) {
                    document.original.clone_from(&disk);
                }
                Ok(json!({ "changed": true, "revision": self.revision }))
            }
            "file.external_status" => {
                let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
                let documents: Vec<Value> = self
                    .documents
                    .iter()
                    .enumerate()
                    .map(|(index, document)| {
                        let exists = document.path.is_file();
                        let disk = (exists && document.path.canonicalize().ok().as_deref() == Some(document.path.as_path()))
                            .then(|| project.read_text(&document.path).ok())
                            .flatten();
                        // Keep "changed" as the existing buffer/disk comparison.
                        // A dirty conflict instead requires a readable sample
                        // divergent from both the saved base and the buffer,
                        // exactly the original-vs-current rule used by Save.
                        let changed = disk.as_deref().is_some_and(|text| text != document.text);
                        let dirty_conflict = document.dirty && changed && disk.as_deref().is_some_and(|text| text != document.original);
                        json!({
                            "index": index,
                            "path": document.path,
                            "dirty": document.dirty,
                            "deleted": !exists,
                            "unreadable": exists && disk.is_none(),
                            "changed": changed,
                            "dirty_conflict": dirty_conflict,
                        })
                    })
                    .collect();
                Ok(json!({ "documents": documents }))
            }
            "file.reload_clean" => {
                let index = params
                    .get("index")
                    .and_then(Value::as_u64)
                    .and_then(|index| usize::try_from(index).ok())
                    .or(self.active)
                    .ok_or(EngineError::NoProject)?;
                let changed = self.reload_clean_document(index)?;
                Ok(json!({ "changed": changed, "revision": self.revision }))
            }
            "file.save" => {
                self.save_active()?;
                Ok(json!({ "ok": true }))
            }
            "file.save_all" => {
                let saved = self.save_all()?;
                Ok(json!({ "saved": saved }))
            }
            "file.autosave" => Ok(json!({ "saved": self.autosave()? })),
            "file.autosave_except" => {
                let excluded: Vec<PathBuf> = params
                    .get("paths")
                    .and_then(Value::as_array)
                    .map(|paths| paths.iter().filter_map(Value::as_str).map(PathBuf::from).collect())
                    .unwrap_or_default();
                Ok(json!({ "saved": self.autosave_except(&excluded)? }))
            }
            "project.file.import" => {
                let source = string_param(params, "source")?;
                let relative = params.get("path").and_then(Value::as_str);
                self.import_file(Path::new(&source), relative)
            }
            "project.file.create" => {
                let path = string_param(params, "path")?;
                let text = params.get("text").and_then(Value::as_str).unwrap_or("");
                self.create_file(&path, text)
            }
            "project.file.rename" => {
                let from = string_param(params, "from")?;
                let to = string_param(params, "to")?;
                self.rename_file(&from, &to)
            }
            "project.file.delete" => {
                let path = string_param(params, "path")?;
                self.delete_file(&path)
            }
            "editor.replace_range" => {
                let path = string_param(params, "path")?;
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid start offset".into() })?;
                let end = params
                    .get("end")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid end offset".into() })?;
                let original = string_param(params, "original")?;
                let replacement = string_param(params, "replacement")?;
                self.replace_range(&path, start, end, &original, &replacement)
            }
            "bib.doi.preview" => {
                let doi = string_param(params, "doi")?;
                self.doi_preview(&doi)
            }
            "bib.doi.fetch" => {
                let doi = string_param(params, "doi")?;
                self.doi_fetch(&doi)
            }
            "bib.discover.preview" => {
                let source = string_param(params, "source")?;
                let query = string_param(params, "query")?;
                self.discover_preview(&source, &query)
            }
            "bib.discover.fetch" => {
                let source = string_param(params, "source")?;
                let query = string_param(params, "query")?;
                self.discover_fetch(&source, &query)
            }
            "bib.update_entry" => {
                let key = string_param(params, "key")?;
                let fields = params
                    .get("fields")
                    .and_then(Value::as_object)
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing fields".into() })?;
                self.update_bib_entry(&key, fields)
            }
            "bib.import.file" => {
                let path = string_param(params, "path")?;
                self.import_bib_file(&path)
            }
            "bib.zotero.list" => self.zotero_fetch_job()(),
            "bib.add_entry" => {
                let entry = string_param(params, "entry")?;
                let key = string_param(params, "key")?;
                self.add_bib_entry(&entry, &key)
            }
            "spell.check" => {
                let language = params.get("language").and_then(Value::as_str);
                self.spell_check(language)
            }
            "spell.ignore" => {
                let word = string_param(params, "word")?;
                self.spell_ignore(&word)
            }
            "spell.languages" => {
                let languages = spell::languages().map_err(EngineError::Io)?;
                Ok(json!({ "languages": languages, "default": spell::default_language() }))
            }
            "history.list" => self.history_entries(),
            "history.capture" => self.capture_history_now(),
            "history.files" => {
                let id = string_param(params, "id")?;
                let files = self.history_snapshot_files(&id)?;
                let files: Vec<Value> = files.into_iter().map(|(path, text)| json!({ "path": path, "text": text })).collect();
                Ok(json!({ "files": files }))
            }
            "history.label" => {
                let id = string_param(params, "id")?;
                let label = params.get("label").and_then(Value::as_str).unwrap_or("");
                let history = self.history.as_ref().ok_or_else(|| EngineError::Io("history is unavailable for this project".into()))?;
                history.set_label(&id, label).map_err(|error| EngineError::Io(error.to_string()))?;
                self.history_entries()
            }
            "history.restore" => {
                let id = string_param(params, "id")?;
                self.restore_history(&id)
            }
            "project.outline" => self.project_outline(),
            "project.import_zip" => {
                let zip = string_param(params, "zip")?;
                let dest = string_param(params, "dest")?;
                let zip = PathBuf::from(zip);
                let dest = PathBuf::from(dest);
                if dest.exists() {
                    return Err(EngineError::Io(format!("{} already exists; choose a new folder", dest.display())));
                }
                let metadata = std::fs::metadata(&zip).map_err(|error| EngineError::Io(format!("{}: {error}", zip.display())))?;
                if !metadata.is_file() || metadata.len() > 256 * 1024 * 1024 {
                    return Err(EngineError::Io("the archive must be a file no larger than 256 MiB".into()));
                }
                let entries = zipread::read(&std::fs::read(&zip).map_err(|error| EngineError::Io(format!("{}: {error}", zip.display())))?)
                    .map_err(EngineError::Io)?;
                if entries.is_empty() {
                    return Err(EngineError::Io("the archive has no files".into()));
                }
                let mut seen = std::collections::HashSet::new();
                let mut plan = Vec::new();
                for entry in entries {
                    let relative =
                        zipread::relative_path(&entry.name).ok_or_else(|| EngineError::Io(format!("unsafe archive path: {}", entry.name)))?;
                    if !seen.insert(relative.clone()) {
                        return Err(EngineError::Io(format!("duplicate archive path: {}", entry.name)));
                    }
                    plan.push((relative, entry.data));
                }
                // A contained import, including partial materialization and
                // cleanup on error, can change this active project's sources.
                // Known outside destinations and rejected preflight are inert.
                if self.zip_import_may_touch_active_project(&dest) {
                    self.note_checked_source_attempt();
                }
                let create = (|| -> std::io::Result<()> {
                    std::fs::create_dir_all(&dest)?;
                    for (relative, data) in &plan {
                        let target = dest.join(relative);
                        if let Some(parent) = target.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        std::fs::write(&target, data)?;
                    }
                    Ok(())
                })();
                if let Err(error) = create {
                    let _ = std::fs::remove_dir_all(&dest);
                    return Err(EngineError::Io(format!("{}: {error}", dest.display())));
                }
                Ok(json!({ "files": plan.len(), "dest": dest }))
            }
            "tables.cells" => {
                let document = self.active_document().ok_or(EngineError::NoProject)?;
                let tables: Vec<Value> = tables::scan(&document.text)
                    .into_iter()
                    .enumerate()
                    .map(|(index, table)| {
                        let columns = table.columns();
                        let alignment = tables::alignment(&document.text, &table);
                        let booktabs = tables::booktabs(&document.text, &table);
                        let complex = table.complex();
                        let cells: Vec<Value> = table
                            .cells
                            .into_iter()
                            .map(|cell| json!({ "row": cell.row + 1, "column": cell.column + 1, "text": cell.text, "start": cell.start, "end": cell.end }))
                            .collect();
                        json!({
                            "index": index + 1,
                            "start": table.start,
                            "end": table.end,
                            "columns": columns,
                            "alignment": alignment,
                            "booktabs": booktabs,
                            "complex": complex,
                            "cells": cells,
                        })
                    })
                    .collect();
                Ok(json!({ "tables": tables, "file": document.relative }))
            }
            "tables.set_cell" => {
                let _guard = self.table_edit_stamp()?;
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing cell range".into() })?;
                let end = params
                    .get("end")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing cell range".into() })?;
                let original = string_param(params, "original")?;
                let text = string_param(params, "text")?;
                let (path, before) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.text.clone())
                };
                let scanned = tables::scan(&before);
                let (table, cell) = tables::unique_cell_start(&scanned, start)
                    .filter(|(_, cell)| cell.end == end && cell.text == original)
                    .ok_or_else(|| EngineError::SourceChanged(path.clone()))?;
                let after = tables::replace_cells(&before, table, &[(cell, &text)]).ok_or(EngineError::BadParams {
                    cmd: id.into(),
                    message: "unsupported or structurally unsafe cell text; edit the source".into(),
                })?;
                if before != after {
                    self.apply_table_transaction(path, before, after)?;
                }
                Ok(json!({ "text": text.trim() }))
            }
            "tables.insert_row" | "tables.delete_row" | "tables.insert_column" | "tables.delete_column" => {
                let _guard = self.table_edit_stamp()?;
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing cell offset".into() })?;
                let (path, before) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.text.clone())
                };
                let scanned = tables::scan(&before);
                let (table, cell) = tables::unique_cell_start(&scanned, start)
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "the cell is no longer in a table".into() })?;
                if table.complex() {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "this table has merged cells; edit the source".into() });
                }
                let after = match id {
                    "tables.insert_row" => tables::insert_row(&before, table, cell.row),
                    "tables.delete_row" => tables::delete_row(&before, table, cell.row),
                    "tables.insert_column" => tables::insert_column(&before, table, cell.column),
                    _ => tables::delete_column(&before, table, cell.column),
                }
                .ok_or(EngineError::BadParams {
                    cmd: id.into(),
                    message: "the table is not line-formatted, has only one row or column, or its column spec is too complex".into(),
                })?;
                let changed = before != after;
                if changed {
                    self.apply_table_transaction(path, before, after)?;
                }
                Ok(json!({ "row": cell.row + 1, "column": cell.column + 1 }))
            }
            "tables.set_alignment" | "tables.set_rules" => {
                let _guard = self.table_edit_stamp()?;
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing cell offset".into() })?;
                let (path, before) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.text.clone())
                };
                let scanned = tables::scan(&before);
                let (table, _) = tables::unique_cell_start(&scanned, start)
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "the cell is no longer in a table".into() })?;
                if table.complex() {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "this table has merged cells; edit the source".into() });
                }
                let after = if id == "tables.set_alignment" {
                    let column = params
                        .get("column")
                        .and_then(Value::as_u64)
                        .and_then(|value| usize::try_from(value).ok())
                        .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing column".into() })?;
                    let alignment = string_param(params, "alignment")?;
                    let mut chars = alignment.chars();
                    let (Some(alignment), None) = (chars.next(), chars.next()) else {
                        return Err(EngineError::BadParams { cmd: id.into(), message: "alignment must be l, c or r".into() });
                    };
                    tables::set_alignment(&before, table, column, alignment)
                } else {
                    let booktabs = params
                        .get("booktabs")
                        .and_then(Value::as_bool)
                        .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing rules style".into() })?;
                    tables::set_rules(&before, table, booktabs)
                }
                .ok_or(EngineError::BadParams {
                    cmd: id.into(),
                    message: "this table's column spec or rules cannot be edited here; use the source".into(),
                })?;
                let changed = before != after;
                if changed {
                    self.apply_table_transaction(path, before, after)?;
                }
                Ok(json!({ "changed": changed }))
            }
            "tables.paste_cells" => {
                let _guard = self.table_edit_stamp()?;
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing cell offset".into() })?;
                let rows: Vec<Vec<String>> = serde_json::from_value(params.get("rows").cloned().unwrap_or(Value::Null))
                    .map_err(|_| EngineError::BadParams { cmd: id.into(), message: "expected lists of cell strings".into() })?;
                if rows.is_empty() {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "paste at least one row".into() });
                }
                let (path, before) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.text.clone())
                };
                let scanned = tables::scan(&before);
                let (table, cell) = tables::unique_cell_start(&scanned, start)
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "the cell is no longer in a table".into() })?;
                if table.complex() {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "this table has merged cells; edit the source".into() });
                }
                let after = tables::fill_cells(&before, table, cell.row, cell.column, &rows).ok_or(EngineError::BadParams {
                    cmd: id.into(),
                    message: "the pasted cells do not fit the table or contain unescaped &, \\\\, newlines or unbalanced braces".into(),
                })?;
                let changed = before != after;
                if changed {
                    self.apply_table_transaction(path, before, after)?;
                }
                Ok(json!({ "changed": changed }))
            }
            "slides.notes" => {
                let page = params.get("page").and_then(Value::as_u64).and_then(|value| u32::try_from(value).ok()).unwrap_or(1);
                let x = params.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let y = params.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let SyncResult::Found(point) = self.sync_inverse(page, x, y) else {
                    return Ok(json!({ "line": Value::Null, "notes": [] }));
                };
                let text = self
                    .documents
                    .iter()
                    .find(|document| document.path == point.file)
                    .map(|document| document.text.clone())
                    .or_else(|| self.project.as_ref().and_then(|project| project.read_text(&point.file).ok()));
                let notes = text.map(|text| slides::notes_in_frame(&text, point.line)).unwrap_or_default();
                let relative = self.project.as_ref().map(|project| project.relative(&point.file));
                Ok(json!({ "file": relative, "line": point.line, "notes": notes }))
            }
            "slides.overlays" => {
                let page = params.get("page").and_then(Value::as_u64).and_then(|value| u32::try_from(value).ok()).unwrap_or(1);
                let pages = params.get("pages").and_then(Value::as_u64).and_then(|value| u32::try_from(value).ok()).unwrap_or(page);
                let x = params.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let y = params.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let mut texts: std::collections::HashMap<PathBuf, Option<String>> = std::collections::HashMap::new();
                let mut frame_of = |session: &Session, page: u32| -> Option<(PathBuf, u32)> {
                    let SyncResult::Found(point) = session.sync_inverse(page, x, y) else { return None };
                    let text = texts
                        .entry(point.file.clone())
                        .or_insert_with(|| {
                            session
                                .documents
                                .iter()
                                .find(|document| document.path == point.file)
                                .map(|document| document.text.clone())
                                .or_else(|| session.project.as_ref().and_then(|project| project.read_text(&point.file).ok()))
                        })
                        .clone()?;
                    let start = slides::frame_range(&text, point.line)?.0;
                    Some((point.file, start))
                };
                let Some((file, frame_start)) = frame_of(self, page) else {
                    return Ok(json!({ "page": page, "start": page, "end": page, "index": 1, "count": 1 }));
                };
                let mut start = page;
                while start > 1 && frame_of(self, start - 1).is_some_and(|(other_file, other_start)| other_file == file && other_start == frame_start)
                {
                    start -= 1;
                }
                let mut end = page;
                while end < pages && frame_of(self, end + 1).is_some_and(|(other_file, other_start)| other_file == file && other_start == frame_start)
                {
                    end += 1;
                }
                let relative = self.project.as_ref().map(|project| project.relative(&file));
                Ok(json!({
                    "page": page, "start": start, "end": end,
                    "index": page - start + 1, "count": end - start + 1,
                    "file": relative, "line": frame_start,
                }))
            }
            "semantic.hover" | "semantic.definition" => {
                let offset = params
                    .get("offset")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing caret offset".into() })?;
                let result = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    match nav::target(&document.text, offset, FileKind::from_path(&document.path)) {
                        Some(target) => match target.kind {
                            nav::TargetKind::Citation => self
                                .live_bibliography()
                                .find(&target.key)
                                .map(|(file, entry)| {
                                    json!({
                                        "kind": "citation",
                                        "key": target.key,
                                        "title": entry.title(),
                                        "author": entry.author(),
                                        "year": entry.year(),
                                        "file": file.path,
                                        "line": entry.start_line,
                                    })
                                })
                                .unwrap_or(Value::Null),
                            nav::TargetKind::Label => {
                                json!({ "kind": "reference", "key": target.key, "defined": self.label_choices().contains(&target.key) })
                            }
                            _ => Value::Null,
                        },
                        None => Value::Null,
                    }
                };
                // The build's macros and packages are only known to the retex provider.
                let result = if result.is_null() && id == "semantic.hover" {
                    self.provider_hover(offset).map(|markdown| json!({ "kind": "markdown", "markdown": markdown })).unwrap_or(Value::Null)
                } else {
                    result
                };
                Ok(json!({ "revision": self.revision, "result": result }))
            }
            "semantic.references" => {
                let offset = params
                    .get("offset")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing caret offset".into() })?;
                let include_declaration = params.get("include_declaration").and_then(Value::as_bool).unwrap_or(true);
                if self.active_document().is_some_and(|doc| {
                    FileKind::from_path(&doc.path) == FileKind::Tex
                        && completion::byte_offset(&doc.text, offset).is_some_and(|caret| preflight::latex_hidden_invocation(&doc.text, caret))
                }) {
                    return Ok(json!({ "revision":self.revision,"locations":[] }));
                }
                if let Some(report) = self.literal_reference_report(offset, include_declaration) {
                    return Ok(report);
                }
                // Only exact parsed Bib entry keys are citation origins. A
                // field, comment or unsupported Bib caret has no provider route.
                if self.active_document().is_some_and(|doc| FileKind::from_path(&doc.path) == FileKind::Bib) {
                    return Ok(json!({ "revision":self.revision, "scope":"literal", "namespace":"citation",
                        "complete":false, "unsupported_origin":true, "truncated":false, "declarations":Value::Null, "locations":[] }));
                }
                if self.active_document().is_some_and(|doc| {
                    FileKind::from_path(&doc.path) == FileKind::Tex
                        && completion::byte_offset(&doc.text, offset).is_some_and(|caret| preflight::latex_raw_key_invocation(&doc.text, caret))
                }) {
                    return Ok(json!({ "revision":self.revision,"locations":[] }));
                }
                let locations = self.provider_references(offset, include_declaration);
                Ok(json!({ "revision": self.revision, "locations": locations }))
            }
            "headings.list" => {
                let document = self.active_document().ok_or(EngineError::NoProject)?;
                let entries: Vec<Value> = headings::scan(&document.text)
                    .into_iter()
                    .map(|heading| json!({ "line": heading.line, "level": heading.level, "title": heading.title, "start": heading.start, "end": heading.end }))
                    .collect();
                Ok(json!({ "headings": entries, "file": document.relative }))
            }
            "math.update" => {
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing formula offset".into() })?;
                let original = string_param(params, "original")?;
                let formula = string_param(params, "formula")?;
                let (path, before) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.text.clone())
                };
                let after = structures::update_math(&before, start, &original, &formula).map_err(|message| {
                    if message.contains("changed") {
                        EngineError::SourceChanged(path.clone())
                    } else {
                        EngineError::BadParams { cmd: id.into(), message: message.into() }
                    }
                })?;
                self.apply_transaction(vec![BufferEdit { path, before, after }])?;
                Ok(json!({ "formula": formula.trim() }))
            }
            "graphics.list" => {
                let document = self.active_document().ok_or(EngineError::NoProject)?;
                let graphics: Vec<Value> = structures::graphics(&document.text)
                    .into_iter()
                    .map(|graphic| json!({ "start": graphic.start, "end": graphic.end, "path": graphic.path }))
                    .collect();
                Ok(json!({ "graphics": graphics, "file": document.relative }))
            }
            "graphics.update" => {
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing graphic offset".into() })?;
                let original = string_param(params, "original")?;
                let path_text = string_param(params, "path")?;
                let (path, before) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.text.clone())
                };
                let after = structures::update_graphic(&before, start, &original, &path_text).map_err(|message| {
                    if message.contains("changed") {
                        EngineError::SourceChanged(path.clone())
                    } else {
                        EngineError::BadParams { cmd: id.into(), message: message.into() }
                    }
                })?;
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                let candidate = root.join(path_text.trim());
                let canonical = candidate.canonicalize().map_err(|_| EngineError::Io("the image file does not exist in the project".into()))?;
                let root = root.canonicalize().map_err(|error| EngineError::Io(error.to_string()))?;
                if !canonical.starts_with(&root) || !canonical.is_file() {
                    return Err(EngineError::Io("the image file does not exist in the project".into()));
                }
                self.apply_transaction(vec![BufferEdit { path, before, after }])?;
                Ok(json!({ "path": path_text.trim() }))
            }
            "headings.rename" => {
                let start = params
                    .get("start")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing heading range".into() })?;
                let end = params
                    .get("end")
                    .and_then(Value::as_u64)
                    .and_then(|value| usize::try_from(value).ok())
                    .ok_or(EngineError::BadParams { cmd: id.into(), message: "missing heading range".into() })?;
                let original = string_param(params, "original")?;
                let title = string_param(params, "title")?;
                let mut depth = 0i32;
                for ch in title.chars() {
                    match ch {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        '\n' | '\r' => {
                            return Err(EngineError::BadParams { cmd: id.into(), message: "a heading title is one line".into() });
                        }
                        _ => {}
                    }
                    if depth < 0 {
                        break;
                    }
                }
                if depth != 0 || title.trim().is_empty() {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "the heading title has unbalanced braces or is empty".into() });
                }
                let (path, before) = {
                    let document = self.active_document().ok_or(EngineError::NoProject)?;
                    (document.path.clone(), document.text.clone())
                };
                if before.get(start..end) != Some(original.as_str()) {
                    return Err(EngineError::SourceChanged(path));
                }
                let after = format!("{}{}{}", &before[..start], title, &before[end..]);
                self.apply_transaction(vec![BufferEdit { path, before, after }])?;
                Ok(json!({ "title": title }))
            }
            "project.replace_preview" | "project.replace_apply" => {
                let query = string_param(params, "query")?;
                let replacement = params.get("replacement").and_then(Value::as_str).unwrap_or("");
                let use_regex = params.get("regex").and_then(Value::as_bool).unwrap_or(false);
                if query.is_empty() {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "enter text to replace".into() });
                }
                // ponytail: fixed 10 MiB regex compile budget; expose a setting if patterns need more.
                let pattern = use_regex
                    .then(|| {
                        regex::RegexBuilder::new(&query)
                            .size_limit(10 * 1024 * 1024)
                            .build()
                            .map_err(|error| EngineError::BadParams { cmd: id.into(), message: format!("invalid regular expression: {error}") })
                    })
                    .transpose()?;
                let selected: Option<std::collections::HashSet<u64>> = match params.get("selected") {
                    Some(value) => {
                        let ids = value
                            .as_array()
                            .ok_or(EngineError::BadParams { cmd: id.into(), message: "selected must be a list of match ids".into() })?;
                        let mut set = std::collections::HashSet::new();
                        for value in ids {
                            let match_id =
                                value.as_u64().ok_or(EngineError::BadParams { cmd: id.into(), message: "match ids must be numbers".into() })?;
                            set.insert(match_id);
                        }
                        if set.is_empty() {
                            return Err(EngineError::BadParams { cmd: id.into(), message: "select at least one match".into() });
                        }
                        Some(set)
                    }
                    None => None,
                };
                // Collect every match in open-document order so ids stay stable across preview/apply.
                struct ReplaceMatch {
                    start: usize,
                    end: usize,
                    text: String,
                    replacement: String,
                }
                let mut per_document: Vec<(usize, Vec<ReplaceMatch>)> = Vec::new();
                for (index, document) in self.documents.iter().enumerate() {
                    let matches: Vec<ReplaceMatch> = match &pattern {
                        Some(pattern) => pattern
                            .captures_iter(&document.text)
                            .filter_map(|captures| {
                                let matched = captures.get(0)?;
                                let mut expanded = String::new();
                                captures.expand(replacement, &mut expanded);
                                Some(ReplaceMatch {
                                    start: matched.start(),
                                    end: matched.end(),
                                    text: matched.as_str().to_owned(),
                                    replacement: expanded,
                                })
                            })
                            .collect(),
                        None => document
                            .text
                            .match_indices(query.as_str())
                            .map(|(start, text)| ReplaceMatch {
                                start,
                                end: start + text.len(),
                                text: text.to_owned(),
                                replacement: replacement.to_owned(),
                            })
                            .collect(),
                    };
                    if !matches.is_empty() {
                        per_document.push((index, matches));
                    }
                }
                if per_document.is_empty() {
                    return Err(EngineError::Io(format!("{query} was not found in an open file")));
                }
                let total_matches: u64 = per_document.iter().map(|(_, matches)| matches.len() as u64).sum();
                if let Some(selected) = &selected
                    && selected.iter().any(|id| *id >= total_matches)
                {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "unknown match id".into() });
                }
                let token = replace_token(&query, replacement, use_regex, &self.documents);
                if id == "project.replace_apply"
                    && let Some(expected) = params.get("token").and_then(Value::as_u64)
                    && expected != token
                {
                    return Err(EngineError::Io("the query or open files changed since the replace preview".into()));
                }
                let mut planned: Vec<(usize, String, usize)> = Vec::new();
                let mut preview_matches: Vec<Value> = Vec::new();
                let mut next_id = 0u64;
                for (index, matches) in &per_document {
                    let document = &self.documents[*index];
                    let mut text = String::with_capacity(document.text.len());
                    let mut last = 0usize;
                    let mut count = 0usize;
                    let mut has_selected = false;
                    for matched in matches {
                        let match_id = next_id;
                        next_id += 1;
                        let (line, column) = line_column(&document.text, matched.start);
                        if id == "project.replace_preview" {
                            preview_matches.push(json!({
                                "id": match_id, "file": document.relative, "line": line, "column": column,
                                "text": bounded_match_text(&matched.text), "replacement": bounded_match_text(&matched.replacement),
                            }));
                        }
                        if selected.as_ref().is_none_or(|selected| selected.contains(&match_id)) {
                            has_selected = true;
                            text.push_str(&document.text[last..matched.start]);
                            text.push_str(&matched.replacement);
                            last = matched.end;
                            count += 1;
                        }
                    }
                    if !has_selected {
                        continue;
                    }
                    text.push_str(&document.text[last..]);
                    if pattern.is_none() {
                        search::size_check(&document.text, query.as_str(), replacement, count)?;
                    }
                    search::result_size_check(text.len())?;
                    planned.push((*index, text, count));
                }
                if planned.is_empty() {
                    return Err(EngineError::Io(format!("{query} was not found in an open file")));
                }
                let total: usize = planned.iter().map(|(_, _, count)| count).sum();
                let files: Vec<Value> =
                    planned.iter().map(|(index, _, count)| json!({ "file": self.documents[*index].relative, "count": count })).collect();
                if id == "project.replace_apply" {
                    let edits: Vec<BufferEdit> = planned
                        .iter()
                        .map(|(index, text, _)| BufferEdit {
                            path: self.documents[*index].path.clone(),
                            before: self.documents[*index].text.clone(),
                            after: text.clone(),
                        })
                        .collect();
                    self.apply_transaction(edits)?;
                }
                Ok(json!({ "files": files, "total": total, "matches": preview_matches, "token": token }))
            }
            "edit.undo_transaction" => {
                if let Some(receipt) = params.get("agentReceipt") {
                    if params.as_object().is_none_or(|object| object.len() != 1) {
                        return Err(EngineError::Io("The AI changes can no longer be undone.".into()));
                    }
                    let receipt = receipt.as_str().ok_or_else(|| EngineError::Io("The AI changes can no longer be undone.".into()))?;
                    self.undo_checked_agent(receipt)
                } else {
                    Ok(json!({ "restored": self.undo_last_transaction()? }))
                }
            }
            "edit.last_delta" => {
                let edits: Vec<Value> = self
                    .last_delta
                    .as_ref()
                    .filter(|delta| delta.revision == self.revision)
                    .map(|delta| {
                        delta
                            .edits
                            .iter()
                            .map(|edit| {
                                let (prefix_chars, suffix_chars, before_chars, after_chars) = char_edit_summary(&edit.before, &edit.after);
                                let relative = self
                                    .project
                                    .as_ref()
                                    .map(|project| project.relative(&edit.path))
                                    .unwrap_or_else(|| edit.path.display().to_string());
                                json!({
                                    "file": relative, "prefix_chars": prefix_chars, "suffix_chars": suffix_chars,
                                    "before_chars": before_chars, "after_chars": after_chars,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Ok(json!({ "revision": self.revision, "edits": edits }))
            }
            "bib.rename.preview" => {
                let from = string_param(params, "from")?;
                let to = string_param(params, "to")?;
                self.preview_citation_rename(&from, &to)
            }
            "bib.rename.apply" => {
                let from = string_param(params, "from")?;
                let to = string_param(params, "to")?;
                let token = string_param(params, "token")?;
                self.apply_citation_rename(&from, &to, &token)
            }
            "git.status" => {
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                let available = git::available();
                let repository = available && git::is_repository(&root);
                let status = if repository { git::status(&root).unwrap_or_else(|error| error) } else { String::new() };
                let history = if repository { git::history(&root, 10).unwrap_or_default() } else { String::new() };
                let diff = if repository { git::diff(&root).unwrap_or_else(|error| error) } else { String::new() };
                let staged = if repository { git::diff_staged(&root).unwrap_or_else(|error| error) } else { String::new() };
                let (branch, branches) = if repository { git::branches(&root).unwrap_or_default() } else { Default::default() };
                let remotes: Vec<Value> = if repository {
                    git::remotes(&root).unwrap_or_default().into_iter().map(|(name, url)| json!({ "name": name, "url": url })).collect()
                } else {
                    Vec::new()
                };
                let upstream = if repository {
                    git::upstream(&root).map(|(name, ahead, behind)| json!({ "name": name, "ahead": ahead, "behind": behind }))
                } else {
                    None
                };
                let remote_branches = if repository { git::remote_branches(&root).unwrap_or_default() } else { Vec::new() };
                Ok(json!({
                    "available": available, "repository": repository, "status": status,
                    "history": history, "diff": diff, "staged": staged, "branch": branch, "branches": branches,
                    "remotes": remotes, "upstream": upstream, "remote_branches": remote_branches,
                }))
            }
            "git.switch_branch" => {
                let name = string_param(params, "name")?;
                if self.documents.iter().any(|document| document.dirty) {
                    return Err(EngineError::Io("save or discard unsaved changes before switching branches".into()));
                }
                if self.status.is_running() {
                    return Err(EngineError::Io("wait for the build to finish before switching branches".into()));
                }
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                git::switch_branch(&root, &name).map_err(EngineError::Io)?;
                self.verified_save_event = None;
                for index in 0..self.documents.len() {
                    let _ = self.reload_clean_document(index);
                }
                self.refresh_bibliography();
                self.refresh_labels();
                Ok(json!({ "branch": name, "revision": self.revision }))
            }
            "git.create_branch" => {
                let name = string_param(params, "name")?;
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                git::create_branch(&root, &name).map_err(EngineError::Io)?;
                Ok(json!({ "name": name }))
            }
            "git.delete_branch" => {
                let name = string_param(params, "name")?;
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                git::delete_branch(&root, &name).map_err(EngineError::Io)?;
                Ok(json!({ "name": name }))
            }
            "git.ignore_artifacts" => {
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                let added = git::ignore_build_artifacts(&root).map_err(EngineError::Io)?;
                Ok(json!({ "added": added }))
            }
            "git.fetch" | "git.push" | "git.delete_remote_branch" => {
                if params.get("confirmed").and_then(Value::as_bool) != Some(true) {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "a network Git operation needs explicit confirmation".into() });
                }
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                if self.git_job.is_some() {
                    return Err(EngineError::Io("a Git network operation is already running".into()));
                }
                let remote = if id == "git.delete_remote_branch" { Some(string_param(params, "remote")?) } else { None };
                let branch = if id == "git.delete_remote_branch" { Some(string_param(params, "branch")?) } else { None };
                let command = id.to_owned();
                let (tx, rx) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                let worker_cancel = cancel.clone();
                std::thread::spawn(move || {
                    let timeout = Duration::from_secs(60);
                    let result = match (command.as_str(), remote, branch) {
                        ("git.fetch", ..) => git::fetch_job(&root, &worker_cancel, timeout),
                        ("git.push", ..) => git::push_job(&root, &worker_cancel, timeout),
                        (_, Some(remote), Some(branch)) => git::delete_remote_branch_job(&root, &remote, &branch, &worker_cancel, timeout),
                        _ => Err("missing remote branch".into()),
                    };
                    let _ = tx.send(result);
                });
                self.git_job = Some(GitJob { rx, cancel });
                Ok(json!({ "started": true }))
            }
            "git.network.poll" => {
                let Some(job) = self.git_job.take() else { return Ok(json!({ "running": false, "done": false })) };
                match job.rx.try_recv() {
                    Ok(result) => match result {
                        Ok(output) => Ok(json!({ "running": false, "done": true, "ok": true, "output": output })),
                        Err(error) => Ok(json!({ "running": false, "done": true, "ok": false, "error": error })),
                    },
                    Err(TryRecvError::Empty) => {
                        self.git_job = Some(job);
                        Ok(json!({ "running": true, "done": false }))
                    }
                    Err(TryRecvError::Disconnected) => {
                        Ok(json!({ "running": false, "done": true, "ok": false, "error": "the Git worker stopped unexpectedly" }))
                    }
                }
            }
            "git.network.cancel" => {
                if let Some(job) = &self.git_job {
                    job.cancel.store(true, Ordering::Relaxed);
                    Ok(json!({ "cancelling": true }))
                } else {
                    Ok(json!({ "cancelling": false }))
                }
            }
            "git.forge.preview" => {
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                git::forge_preview(&root).map_err(EngineError::Io)
            }
            "git.forge.check" => {
                if params.get("confirmed").and_then(Value::as_bool) != Some(true) {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "a forge request needs explicit confirmation".into() });
                }
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                if self.forge_job.is_some() {
                    return Err(EngineError::Io("a forge request is already running".into()));
                }
                let (tx, rx) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                let worker_cancel = cancel.clone();
                std::thread::spawn(move || {
                    let result = git::forge_check_job(&root, &worker_cancel, Duration::from_secs(20))
                        .and_then(|value| serde_json::to_string(&value).map_err(|error| error.to_string()));
                    let _ = tx.send(result);
                });
                self.forge_job = Some(GitJob { rx, cancel });
                Ok(json!({ "started": true }))
            }
            "git.forge.poll" => {
                let Some(job) = self.forge_job.take() else { return Ok(json!({ "running": false, "done": false })) };
                match job.rx.try_recv() {
                    Ok(Ok(output)) => match serde_json::from_str::<Value>(&output) {
                        Ok(status) => Ok(json!({ "running": false, "done": true, "ok": true, "status": status })),
                        Err(_) => Ok(json!({ "running": false, "done": true, "ok": false, "error": "the forge response was not valid JSON" })),
                    },
                    Ok(Err(error)) => Ok(json!({ "running": false, "done": true, "ok": false, "error": error })),
                    Err(TryRecvError::Empty) => {
                        self.forge_job = Some(job);
                        Ok(json!({ "running": true, "done": false }))
                    }
                    Err(TryRecvError::Disconnected) => {
                        Ok(json!({ "running": false, "done": true, "ok": false, "error": "the forge worker stopped unexpectedly" }))
                    }
                }
            }
            "git.forge.cancel" => {
                if let Some(job) = &self.forge_job {
                    job.cancel.store(true, Ordering::Relaxed);
                    Ok(json!({ "cancelling": true }))
                } else {
                    Ok(json!({ "cancelling": false }))
                }
            }
            "git.init" => {
                if params.get("confirmed").and_then(Value::as_bool) != Some(true) {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "creating a repository needs explicit confirmation".into() });
                }
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                Ok(json!({ "message": git::init(&root).map_err(EngineError::Io)? }))
            }
            "git.commit" => {
                let message = string_param(params, "message")?;
                let root = self.project.as_ref().ok_or(EngineError::NoProject)?.root().to_path_buf();
                if !git::is_repository(&root) {
                    return Err(EngineError::Io("this project is not a Git repository".into()));
                }
                Ok(json!({ "message": git::commit(&root, &message).map_err(EngineError::Io)? }))
            }
            "project.preflight" => {
                let ignore: Vec<String> = params
                    .get("ignore_grammar")
                    .and_then(Value::as_array)
                    .map(|rules| rules.iter().filter_map(|rule| rule.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                self.preflight(&ignore)
            }
            "project.export_zip" => {
                let dest = string_param(params, "dest")?;
                self.export_zip(Path::new(&dest))
            }
            "document.stats" => {
                let document = self.active_document().ok_or(EngineError::NoProject)?;
                Ok(text_stats(&document.text, FileKind::from_path(&document.path)))
            }
            "document.sections" => {
                let document = self.active_document().ok_or(EngineError::NoProject)?;
                let report = match FileKind::from_path(&document.path) {
                    FileKind::Tex => word_count::latex_section_report(&document.text, document.relative.clone()),
                    FileKind::Typst => typst_word_count::typst_section_report(&document.text, document.relative.clone()),
                    _ => return Err(EngineError::Io("Section source count requires a LaTeX or Typst active file".into())),
                };
                serde_json::to_value(report).map_err(|_| EngineError::Io("Could not serialize section source count".into()))
            }
            "project.stats" => {
                serde_json::to_value(self.project_word_count()?).map_err(|_| EngineError::Io("Could not serialize project source count".into()))
            }
            "build.run" => {
                let trusted = params.get("trusted").and_then(Value::as_bool) == Some(true);
                let backend = match params.get("backend").and_then(Value::as_str) {
                    Some("retex") => Backend::Retex,
                    _ => Backend::External,
                };
                let allow_unconfined = params.get("allow_unconfined").and_then(Value::as_bool) == Some(true);
                let id = self.start_build_with_policy(trusted, backend, None, allow_unconfined)?;
                Ok(json!({ "build": id }))
            }
            "build.cancel" => Ok(json!({ "cancelling": self.cancel_build() })),
            "bib.refresh" => {
                self.refresh_bibliography();
                let bibliography = self.bibliography();
                Ok(json!({
                    "files": bibliography.files.len(),
                    "entries": bibliography.entry_count(),
                    "errors": bibliography.error_count(),
                }))
            }
            "bib.entries" => {
                let entries: Vec<Value> = self
                    .bibliography()
                    .entries()
                    .map(|(file, entry)| {
                        json!({
                            "key": entry.key,
                            "type": entry.entry_type,
                            "title": entry.title(),
                            "author": entry.author(),
                            "year": entry.year(),
                            "file": file.path,
                            "line": entry.start_line,
                        })
                    })
                    .collect();
                Ok(json!({ "entries": entries }))
            }
            "bib.usage" => {
                let mut counts: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
                let mut counted: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
                let mut latex_coverage = preflight::CitationCoverage::default();
                let mut unreadable_sources = 0usize;
                for document in &self.documents {
                    let kind = FileKind::from_path(&document.path);
                    if !matches!(kind, FileKind::Tex | FileKind::Typst) {
                        continue;
                    }
                    counted.insert(document.path.clone());
                    latex_coverage.merge(add_citations(&mut counts, &document.text, kind));
                }
                let files: Vec<(PathBuf, FileKind)> = self
                    .project
                    .as_ref()
                    .map(|project| {
                        project
                            .files()
                            .iter()
                            .filter(|file| matches!(file.kind, FileKind::Tex | FileKind::Typst) && !counted.contains(&file.path))
                            .map(|file| (file.path.clone(), file.kind))
                            .collect()
                    })
                    .unwrap_or_default();
                for (path, kind) in files {
                    let metadata = fs::metadata(&path).ok();
                    let key = (metadata.as_ref().and_then(|metadata| metadata.modified().ok()), metadata.as_ref().map_or(0, fs::Metadata::len));
                    if let Some((mtime, len, cached, coverage)) = self.bib_usage_files.get(&path)
                        && (*mtime, *len) == key
                    {
                        for (citation, count) in cached {
                            *counts.entry(citation.clone()).or_default() += count;
                        }
                        latex_coverage.merge(*coverage);
                        continue;
                    }
                    let Some(text) = self.project.as_ref().and_then(|project| project.read_text(&path).ok()) else {
                        unreadable_sources += 1;
                        continue;
                    };
                    let mut file_counts = std::collections::BTreeMap::new();
                    let coverage = add_citations(&mut file_counts, &text, kind);
                    latex_coverage.merge(coverage);
                    for (citation, count) in &file_counts {
                        *counts.entry(citation.clone()).or_default() += count;
                    }
                    self.bib_usage_files.insert(path, (key.0, key.1, file_counts, coverage));
                }
                Ok(json!({ "counts": counts, "latex_wildcard": latex_coverage.wildcard,
                    "latex_unsupported": latex_coverage.unsupported, "unreadable_sources": unreadable_sources }))
            }
            "recovery.status" => Ok(json!({ "pending": self.pending_recovery_count() })),
            "recovery.restore" => {
                let before: Vec<PathBuf> = self.documents.iter().filter(|document| document.dirty).map(|document| document.path.clone()).collect();
                let conflicts = self.restore_drafts()?;
                let restored: Vec<String> = self
                    .documents
                    .iter()
                    .filter(|document| document.dirty && !before.contains(&document.path))
                    .map(|document| document.path.to_string_lossy().into_owned())
                    .collect();
                Ok(json!({ "conflicts": conflicts, "restored": restored }))
            }
            "recovery.discard" => {
                let store = self.recovery.as_mut().ok_or(EngineError::NoProject)?;
                let pending = std::mem::take(&mut store.pending);
                if let Err(error) = self.write_recovery(None, true) {
                    if let Some(store) = &mut self.recovery {
                        store.pending = pending;
                    }
                    return Err(error);
                }
                if self.local_reference.is_none()
                    && let Some(recovery) = &mut self.recovery
                {
                    recovery.finish_reference_checkpoint();
                }
                self.verified_save_event = None;
                Ok(json!({ "discarded": pending.len() }))
            }
            "recovery.checkpoint" => {
                self.checkpoint_recovery()?;
                Ok(json!({}))
            }
            "recovery.finish" => {
                if params.get("discard").and_then(Value::as_bool) != Some(true) && self.documents.iter().any(|doc| doc.dirty) {
                    return Err(EngineError::UnsavedChanges);
                }
                if self.reference_cleanup_unverified.is_some() {
                    // Allow a clean/explicitly discarded quit so the application can restart,
                    // preserving the uncertain snapshot exactly as it stands.
                    return Ok(json!({ "reference_recovery_unverified": true }));
                }
                self.write_recovery(None, false)?;
                self.recovery_dirty = false;
                Ok(json!({}))
            }
            "project.search" => {
                self.search_job = None; // Invalidate even if the new request fails validation.
                self.search_sources.clear();
                self.search_generation = self.search_generation.wrapping_add(1).max(1);
                let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
                let query = params.get("query").and_then(Value::as_str).unwrap_or("");
                if query.is_empty() || query.contains(['\n', '\r']) || query.len() > 4096 {
                    return Err(EngineError::InvalidProjectSearchQuery);
                }
                let option = |name: &str, default| {
                    params.get(name).map_or(Ok(default), |value| {
                        value.as_bool().ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: format!("{name} must be a boolean") })
                    })
                };
                let options = search::FindOptions {
                    query: query.to_owned(),
                    regex: option("regex", false)?,
                    match_case: option("match_case", true)?,
                    whole_word: option("whole_word", false)?,
                };
                if options.regex && options.whole_word {
                    return Err(EngineError::BadParams { cmd: id.into(), message: "whole word is a literal search option".into() });
                }
                let dirty = self.documents.iter().filter(|doc| doc.dirty && project.contains(&doc.path) && search::is_source(&doc.path));
                // Bound snapshots before cloning: never search stale disk text as a substitute.
                if dirty.clone().map(|doc| doc.text.len()).try_fold(0_usize, usize::checked_add).is_none_or(|n| n > search::MAX_BYTES) {
                    return Err(EngineError::ProjectSearchBufferLimit);
                }
                let buffers = dirty.map(|doc| (doc.path.clone(), doc.text.clone())).collect();
                let worker = match &mut self.search_worker {
                    Some(worker) => worker,
                    slot @ None => slot.insert(search::SearchWorker::new().map_err(|error| EngineError::Io(error.to_string()))?),
                };
                let root_pin = self
                    .review_root_pin
                    .as_ref()
                    .ok_or_else(|| EngineError::Io("project root is unavailable".into()))?
                    .try_clone()
                    .map_err(|error| EngineError::Io(error.to_string()))?;
                self.search_job =
                    Some(worker.start(project.clone(), root_pin, buffers, options).map_err(|error| EngineError::Io(error.to_string()))?);
                Ok(json!({ "running": true }))
            }
            "project.search.poll" => {
                let Some(job) = &self.search_job else { return Ok(json!({ "running": false })) };
                match job.report.try_recv() {
                    Ok(mut report) => {
                        self.search_job = None;
                        if !self.search_root_current() {
                            self.search_sources.clear();
                            return Err(EngineError::StaleSearchResult);
                        }
                        report.generation = self.search_generation;
                        self.search_sources = std::mem::take(&mut report.sources);
                        Ok(json!({ "running": false, "report": report }))
                    }
                    Err(TryRecvError::Empty) => Ok(json!({ "running": true })),
                    Err(TryRecvError::Disconnected) => {
                        self.search_job = None;
                        Err(EngineError::Io("the search worker stopped unexpectedly".into()))
                    }
                }
            }
            "project.search.cancel" => {
                self.search_job = None;
                self.search_sources.clear();
                Ok(json!({ "running": false }))
            }
            "project.search.open" => {
                let relative = PathBuf::from(string_param(params, "file")?);
                let location = |key| params.get(key).and_then(Value::as_u64).and_then(|value| u32::try_from(value).ok()).filter(|value| *value > 0);
                let invalid =
                    || EngineError::BadParams { cmd: id.into(), message: "expected a project-relative source file, line, and column".into() };
                let (line, column) = (location("line").ok_or_else(invalid)?, location("column").ok_or_else(invalid)?);
                if relative.as_os_str().is_empty()
                    || !relative.components().all(|part| matches!(part, std::path::Component::Normal(_)))
                    || !search::is_source(&relative)
                {
                    return Err(invalid());
                }
                let generation = params.get("generation").map(|n| n.as_u64().ok_or_else(invalid)).transpose()?;
                let index = self.open_search_source(&relative, generation)?;
                let doc = self.document(index).ok_or(EngineError::NoProject)?;
                let path = &doc.path;
                let mut lines = doc.text.split_inclusive('\n');
                let start = lines.by_ref().take(line as usize - 1).map(|line| line.chars().count()).sum::<usize>();
                let offset = start + lines.next().map_or(0, |line| line.trim_end_matches(['\r', '\n']).chars().take(column as usize - 1).count());
                Ok(json!({ "path": path, "offset": offset }))
            }
            "editor.find" | "editor.replace" | "editor.replace_all" => {
                let invalid = |message: &str| EngineError::BadParams { cmd: id.into(), message: message.into() };
                let query = params
                    .get("query")
                    .and_then(Value::as_str)
                    .filter(|query| !query.is_empty())
                    .ok_or_else(|| invalid("find text cannot be empty"))?;
                let document = self.active_document().ok_or(EngineError::NoProject)?;
                let text = &document.text;
                if id == "editor.find" {
                    let cursor = match params.get("cursor") {
                        None => 0,
                        Some(value) => {
                            value.as_u64().and_then(|value| usize::try_from(value).ok()).ok_or_else(|| invalid("invalid character offset"))?
                        }
                    };
                    let backward = params.get("backward").and_then(Value::as_bool) == Some(true);
                    let range = search::find(text, query, char_to_byte(text, cursor), backward).map(|range| {
                        let start = text[..range.start].chars().count();
                        [start, start + query.chars().count()]
                    });
                    return Ok(json!({"range": range, "count": text.matches(query).count()}));
                }
                if self.has_pending_draft(&document.path) {
                    return Err(EngineError::PendingRecovery);
                }
                let replacement = params.get("replacement").and_then(Value::as_str).ok_or_else(|| invalid("missing replacement text"))?;
                let range = if id == "editor.replace" {
                    let start = params
                        .get("start")
                        .and_then(Value::as_u64)
                        .and_then(|value| usize::try_from(value).ok())
                        .ok_or_else(|| invalid("missing or invalid match offset"))?;
                    let byte = char_to_byte(text, start);
                    if !text[byte..].starts_with(query) || !text.match_indices(query).any(|(offset, _)| offset == byte) {
                        return Err(invalid("the selected match has changed"));
                    }
                    Some((start, byte..byte + query.len()))
                } else {
                    None
                };
                let count = if range.is_some() { 1 } else { text.matches(query).count() };
                search::size_check(text, query, replacement, count)?;
                if count > 0 && query != replacement {
                    let document = self.active_document_mut().ok_or(EngineError::NoProject)?;
                    if let Some((_, range)) = &range {
                        document.text.replace_range(range.clone(), replacement);
                    } else {
                        document.text = document.text.replace(query, replacement);
                    }
                    document.dirty = true;
                    self.recovery_dirty = true;
                    self.revision = self.revision.wrapping_add(1);
                    self.invalidate_structured_modal_grants();
                }
                Ok(json!({ "count": count, "cursor": range.map(|(start, _)| start + replacement.chars().count()) }))
            }
            "ai.settings" => Ok(self.ai_settings()),
            "ai.configure" => {
                let provider = string_param(params, "provider")?;
                let model = params.get("model").and_then(Value::as_str).unwrap_or("");
                let base_url = params.get("baseUrl").and_then(Value::as_str).unwrap_or("");
                self.configure_ai(&provider, model, base_url)
            }
            "ai.key.remember" => {
                let provider = string_param(params, "provider")?;
                self.remember_ai_key(&provider)
            }
            "ai.key.forget" => {
                let provider = string_param(params, "provider")?;
                self.forget_ai_key(&provider)
            }
            "diagnostic.ai.preview" => {
                self.begin_ai_preview();
                let index = params
                    .get("index")
                    .and_then(Value::as_u64)
                    .and_then(|index| usize::try_from(index).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid problem index".into() })?;
                self.preview_ai_explain(index)
            }
            "diagnostic.ai.explain" => {
                let grant = self.take_ai_grant(params)?;
                let index = params
                    .get("index")
                    .and_then(Value::as_u64)
                    .and_then(|index| usize::try_from(index).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid problem index".into() })?;
                self.send_granted_ai(grant, ai_grant::Action::Explain(index))?;
                Ok(json!({ "running": true }))
            }
            "diagnostic.ai.poll" => {
                let Some(job) = self.ai_job.take() else { return Ok(json!({ "running": false })) };
                if !self.ai_job_in_scope(&job) {
                    return Ok(json!({"running":false,"error":"The AI request changed or is unavailable. Preview it again."}));
                }
                match job.rx.try_recv() {
                    Ok(Ok(text)) => {
                        self.accept_ai_reply(&job)?;
                        Ok(json!({ "running": false, "text": text }))
                    }
                    Ok(Err(error)) => Ok(json!({ "running": false, "error": error })),
                    Err(TryRecvError::Empty) => {
                        self.ai_job = Some(job);
                        Ok(json!({ "running": true }))
                    }
                    Err(TryRecvError::Disconnected) => Ok(json!({ "running": false, "error": "the AI request stopped unexpectedly" })),
                }
            }
            "toolchain.setup.status" => Ok(setup::status_json()),
            "toolchain.setup.install" => self.start_setup(params),
            "toolchain.setup.poll" => Ok(self.poll_setup()),
            "toolchain.setup.cancel" => Ok(self.cancel_setup()),
            "diagnostic.ai.cancel" => {
                self.ai_grant = None;
                self.ai_job = None;
                Ok(json!({ "running": false }))
            }
            "editor.rewrite.preview" => {
                self.begin_ai_preview();
                let (start, end, action) = Self::rewrite_params(params, id)?;
                self.preview_ai_rewrite(start, end, &action)
            }
            "editor.rewrite.explain" => {
                let grant = self.take_ai_grant(params)?;
                let (start, end, action) = Self::rewrite_params(params, id)?;
                self.send_granted_ai(grant, ai_grant::Action::Rewrite { start, end, action })?;
                Ok(json!({ "running": true }))
            }
            "editor.rewrite.poll" => {
                let Some(job) = self.rewrite_job.take() else { return Ok(json!({ "running": false })) };
                if !self.ai_job_in_scope(&job) {
                    return Ok(json!({"running":false,"error":"The AI request changed or is unavailable. Preview it again."}));
                }
                match job.rx.try_recv() {
                    Ok(Ok(text)) => {
                        self.accept_ai_reply(&job)?;
                        Ok(json!({ "running": false, "text": rewrite::clean(&text) }))
                    }
                    Ok(Err(error)) => Ok(json!({ "running": false, "error": error })),
                    Err(TryRecvError::Empty) => {
                        self.rewrite_job = Some(job);
                        Ok(json!({ "running": true }))
                    }
                    Err(TryRecvError::Disconnected) => Ok(json!({ "running": false, "error": "the rewrite request stopped unexpectedly" })),
                }
            }
            "editor.rewrite.cancel" => {
                self.ai_grant = None;
                self.rewrite_job = None;
                Ok(json!({ "running": false }))
            }
            "editor.rewrite.check" => {
                let (start, end) = Self::rewrite_range(params, id)?;
                let original = string_param(params, "original")?;
                let replacement = string_param(params, "replacement")?;
                self.rewrite_check(start, end, &original, &replacement)
            }
            "editor.rewrite.apply" => {
                let path = string_param(params, "path")?;
                let (start, end) = Self::rewrite_range(params, id)?;
                let original = string_param(params, "original")?;
                let replacement = string_param(params, "replacement")?;
                self.rewrite_apply(&path, start, end, &original, &replacement)
            }
            "ai.agent.files" => self.ai_agent_files(),
            "ai.agent.preview" => {
                self.begin_ai_preview();
                let prompt = string_param(params, "prompt")?;
                let files = string_array(params, "files", id)?;
                self.preview_ai_agent(&prompt, &files)
            }
            "ai.agent.run" => {
                let grant = self.take_ai_grant(params)?;
                let prompt = string_param(params, "prompt")?;
                let files = string_array(params, "files", id)?;
                let prompt = Self::agent_prompt(&prompt, id)?;
                self.send_granted_ai(grant, ai_grant::Action::Agent { prompt, files })?;
                Ok(json!({ "running": true }))
            }
            "ai.agent.poll" => self.poll_ai_agent(),
            "ai.agent.cancel" => {
                self.cancel_ai_agent();
                Ok(json!({ "running": false }))
            }
            "ai.agent.apply" => self.apply_checked_agent(params),
            "editor.definition" => {
                let cursor = params
                    .get("cursor")
                    .and_then(Value::as_u64)
                    .and_then(|cursor| usize::try_from(cursor).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid character offset".into() })?;
                self.definition(cursor)
            }
            "diagnostic.explain" => {
                let index = params
                    .get("index")
                    .and_then(Value::as_u64)
                    .and_then(|index| usize::try_from(index).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid problem index".into() })?;
                self.explain_diagnostic(index)
            }
            "editor.completions" | "editor.complete" => {
                let cursor = params
                    .get("cursor")
                    .and_then(Value::as_u64)
                    .and_then(|cursor| usize::try_from(cursor).ok())
                    .ok_or_else(|| EngineError::BadParams { cmd: id.into(), message: "missing or invalid character offset".into() })?;
                if id == "editor.completions" {
                    let mut suggestions = self.completions(cursor);
                    // Literal LaTeX citation requests use only the checked
                    // bibliography; other provider routes remain unchanged.
                    if !self.is_latex_citation_completion(cursor) {
                        for label in self.provider_completions(cursor) {
                            if !suggestions.contains(&label) {
                                suggestions.push(label);
                            }
                        }
                    }
                    suggestions.truncate(12);
                    Ok(json!({ "suggestions": suggestions }))
                } else {
                    let name = string_param(params, "name")?;
                    Ok(json!({ "cursor": self.complete(cursor, &name)? }))
                }
            }
            "file.insert" => {
                let offset = params.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let text = string_param(params, "text")?;
                if self.active_document().is_some_and(|document| self.has_pending_draft(&document.path)) {
                    return Err(EngineError::PendingRecovery);
                }
                let (new_offset, path) = {
                    let document = self.active_document_mut().ok_or(EngineError::NoProject)?;
                    let char_count = document.text.chars().count();
                    let offset = offset.min(char_count);
                    let byte = char_to_byte(&document.text, offset);
                    document.text.insert_str(byte, &text);
                    document.dirty = true;
                    (offset + text.chars().count(), document.path.clone())
                };
                self.revision = self.revision.wrapping_add(1);
                self.invalidate_structured_modal_grants();
                self.recovery_dirty = true;
                Ok(json!({ "offset": new_offset, "path": path }))
            }
            "view.sync_forward" => {
                let file = string_param(params, "file")?;
                let line = params.get("line").and_then(Value::as_u64).unwrap_or(1) as u32;
                let result = self.sync_forward(Path::new(&file), line);
                Ok(match &result {
                    SyncResult::Found(point) => json!({ "page": point.page, "x": point.x, "y": point.y }),
                    _ => json!({ "page": null, "reason": result.reason() }),
                })
            }
            "view.sync_inverse" => {
                let page = params.get("page").and_then(Value::as_u64).unwrap_or(1) as u32;
                let x = params.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let y = params.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let result = self.sync_inverse(page, x, y);
                Ok(match &result {
                    SyncResult::Found(point) => json!({ "file": point.file, "line": point.line }),
                    _ => json!({ "file": null, "reason": result.reason() }),
                })
            }
            other => Err(EngineError::UnknownCommand(other.to_string())),
        }
    }
}

fn configured_main_matches(root: &Path, path: &Path) -> Result<bool> {
    let config = pho_typeset_project::ProjectConfig::load(root)?;
    Ok(config.main.is_some_and(|main| root.join(main).canonicalize().is_ok_and(|configured| configured == path)))
}

fn rename_paths_conflict(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        return macos_paths_conflict(a, b).unwrap_or(true);
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        fn resolved_spelling(path: &Path) -> Option<PathBuf> {
            let mut existing = path;
            let mut suffix = Vec::new();
            loop {
                if let Ok(mut canonical) = existing.canonicalize() {
                    for part in suffix.iter().rev() {
                        canonical.push(part);
                    }
                    return Some(canonical);
                }
                suffix.push(existing.file_name()?.to_os_string());
                existing = existing.parent()?;
            }
        }
        // ponytail: conservatively ignore case even in case-sensitive Windows directories;
        // add directory case-mode lookup if that distinction is needed.
        if let (Some(a), Some(b)) = (resolved_spelling(a), resolved_spelling(b)) {
            let a: Vec<_> = a.as_os_str().encode_wide().collect();
            let b: Vec<_> = b.as_os_str().encode_wide().collect();
            return win_text_sys::compare_string_ordinal(&a, &b, win_text_sys::Case::Insensitive)
                .map_or(true, |order| order == std::cmp::Ordering::Equal);
        }
    }
    #[cfg(not(target_os = "macos"))]
    false
}

#[cfg(target_os = "macos")]
fn macos_paths_conflict(a: &Path, b: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    fn resolve_parent(path: &Path) -> std::io::Result<(PathBuf, PathBuf)> {
        let mut existing = path.parent().ok_or_else(|| std::io::Error::other("missing parent"))?;
        let mut suffix = Vec::new();
        while !existing.is_dir() {
            suffix.push(existing.file_name().ok_or_else(|| std::io::Error::other("missing ancestor"))?.to_os_string());
            existing = existing.parent().ok_or_else(|| std::io::Error::other("missing ancestor"))?;
        }
        let anchor = existing.canonicalize()?;
        let mut resolved = anchor.clone();
        for component in suffix.iter().rev() {
            resolved.push(component);
        }
        resolved.push(path.file_name().ok_or_else(|| std::io::Error::other("missing filename"))?);
        Ok((resolved, anchor))
    }
    let (a, a_anchor) = resolve_parent(a)?;
    let (b, b_anchor) = resolve_parent(b)?;
    if a == b {
        return Ok(true);
    }
    if fs::metadata(&a_anchor)?.dev() != fs::metadata(&b_anchor)?.dev() {
        return Ok(false);
    }
    // Ask the destination volume about missing suffixes, after resolving existing aliases.
    // A writable destination directory is enough; the common ancestor need not be writable.
    let mut ancestor = a.parent().ok_or_else(|| std::io::Error::other("missing parent"))?;
    while !b.starts_with(ancestor) {
        ancestor = ancestor.parent().ok_or_else(|| std::io::Error::other("no common ancestor"))?;
    }
    let first = a.strip_prefix(ancestor).map_err(std::io::Error::other)?;
    let second = b.strip_prefix(ancestor).map_err(std::io::Error::other)?;
    if first.components().chain(second.components()).any(|part| !matches!(part, std::path::Component::Normal(_))) {
        return Err(std::io::Error::other("invalid reservation path"));
    }
    macos_probe_names(&b_anchor, first, second).or_else(|_| macos_probe_names(&a_anchor, first, second))
}

#[cfg(target_os = "macos")]
fn macos_probe_names(anchor: &Path, first: &Path, second: &Path) -> std::io::Result<bool> {
    use rustix::fs::{AtFlags, Mode, OFlags, mkdirat, open, openat, statat, unlinkat};
    use std::{
        ffi::OsString,
        os::fd::OwnedFd,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Probe {
        // Handles keep every cleanup relative to its original parent, even after a rename.
        created: Vec<(OwnedFd, OsString, AtFlags)>,
    }
    impl Drop for Probe {
        fn drop(&mut self) {
            for (parent, name, flags) in self.created.iter().rev() {
                let _ = unlinkat(parent, name, *flags);
            }
        }
    }
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let anchor = open(anchor, flags, Mode::empty())?;
    let name = loop {
        let name = OsString::from(format!(".tcp-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        match mkdirat(&anchor, &name, Mode::RWXU) {
            Ok(()) => break name,
            Err(rustix::io::Errno::EXIST) => continue,
            Err(error) => return Err(error.into()),
        }
    };
    let mut probe = Probe { created: vec![(anchor.try_clone()?, name.clone(), AtFlags::REMOVEDIR)] };
    let root = openat(&anchor, &name, flags, Mode::empty())?;
    let parts: Vec<_> = first.components().collect();
    let mut dir = root.try_clone()?;
    for component in &parts[..parts.len() - 1] {
        let name = component.as_os_str();
        mkdirat(&dir, name, Mode::RWXU)?;
        probe.created.push((dir.try_clone()?, name.to_os_string(), AtFlags::REMOVEDIR));
        dir = openat(&dir, name, flags, Mode::empty())?;
    }
    let leaf = parts.last().ok_or_else(|| std::io::Error::other("missing probe name"))?.as_os_str();
    let file = openat(&dir, leaf, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC, Mode::RUSR | Mode::WUSR)?;
    probe.created.push((dir.try_clone()?, leaf.to_os_string(), AtFlags::empty()));
    let expected = rustix::fs::fstat(&file)?;
    let parts: Vec<_> = second.components().collect();
    let mut dir = root;
    for component in &parts[..parts.len() - 1] {
        match openat(&dir, component.as_os_str(), flags, Mode::empty()) {
            Ok(next) => dir = next,
            Err(rustix::io::Errno::NOENT) => return Ok(false),
            Err(error) => return Err(error.into()),
        }
    }
    let leaf = parts.last().ok_or_else(|| std::io::Error::other("missing comparison name"))?.as_os_str();
    match statat(&dir, leaf, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(actual) => Ok(expected.st_dev == actual.st_dev && expected.st_ino == actual.st_ino),
        Err(rustix::io::Errno::NOENT) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[cfg(all(windows, test))]
fn rename_noclobber_windows(from: &Path, to: &Path) -> std::io::Result<()> {
    rename_noclobber_windows_tracked(from, to, &mut false)
}

#[cfg(windows)]
fn rename_noclobber_windows_tracked(from: &Path, to: &Path, attempted: &mut bool) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    if [from, to].iter().any(|path| path.as_os_str().encode_wide().any(|unit| unit == 0)) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "path contains NUL"));
    }
    // Native UTF-16 paths, no lossy conversion, attribute changes, or replacement fallback.
    *attempted = true;
    renamore::rename_exclusive(from, to)
}

#[derive(Debug)]
enum WriteFailure {
    Changed,
    Io(std::io::Error),
}

impl From<std::io::Error> for WriteFailure {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn exchange_paths(first: &Path, second: &Path) -> std::io::Result<()> {
    rustix::fs::renameat_with(rustix::fs::CWD, first, rustix::fs::CWD, second, rustix::fs::RenameFlags::EXCHANGE).map_err(std::io::Error::from)
}

/// Writes `document.text` only if the file still holds `expected`. Where the OS can exchange
/// two paths atomically, the old content is inspected after the swap and put back on a
/// mismatch; elsewhere the check is repeated immediately before the rename. A writer that
/// changes the file during the post-swap check can still race the restore, but the earlier
/// read-to-write window is gone.
// `attempted` is conservative from the first possible canonical replacement
// syscall. A verified restore, unsupported exchange followed by fallback or
// an error after that boundary is not proof that no worker saw a change.
fn write_document_checked(document: &Document, expected: &str, attempted: &mut bool) -> std::result::Result<(), WriteFailure> {
    let metadata = fs::symlink_metadata(&document.path)?;
    if !metadata.is_file() {
        return Err(WriteFailure::Io(std::io::Error::other("the source path is no longer a regular file")));
    }
    let parent = document.path.parent().ok_or_else(|| WriteFailure::Io(std::io::Error::other("the source file has no parent directory")))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(document.text.as_bytes())?;
    temp.as_file().set_permissions(metadata.permissions())?;
    temp.as_file().sync_all()?;
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    {
        *attempted = true;
        match exchange_paths(temp.path(), &document.path) {
            Ok(()) => {
                let old = match fs::read(temp.path()) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        let _ = exchange_paths(temp.path(), &document.path);
                        return Err(WriteFailure::Io(error));
                    }
                };
                if old == expected.as_bytes() {
                    drop(temp);
                    return Ok(());
                }
                return match exchange_paths(temp.path(), &document.path) {
                    Ok(()) => Err(WriteFailure::Changed),
                    Err(error) => Err(WriteFailure::Io(error)),
                };
            }
            Err(error) if error.kind() == std::io::ErrorKind::InvalidInput || error.kind() == std::io::ErrorKind::Unsupported => {}
            Err(error) => return Err(WriteFailure::Io(error)),
        }
    }
    let current = fs::read(&document.path)?;
    if current != expected.as_bytes() {
        return Err(WriteFailure::Changed);
    }
    *attempted = true;
    temp.persist(&document.path).map_err(|error| WriteFailure::Io(error.error))?;
    Ok(())
}

fn text_stats(text: &str, kind: FileKind) -> Value {
    let mut words = 0usize;
    let mut characters = 0usize;
    let mut lines = 0usize;
    for line in text.lines() {
        let mut line = line;
        if kind == FileKind::Typst {
            if let Some(comment) = line.find("//") {
                line = &line[..comment];
            }
        } else if let Some(comment) = line.find('%') {
            line = &line[..comment];
        }
        characters += line.chars().filter(|ch| !ch.is_whitespace()).count();
        if !line.trim().is_empty() {
            lines += 1;
        }
        if !matches!(kind, FileKind::Tex | FileKind::Typst) {
            words += line
                .split_whitespace()
                .filter(|word| {
                    let word = word.trim_matches(|ch: char| !ch.is_alphanumeric());
                    !word.is_empty() && !word.starts_with('\\') && !word.starts_with('#')
                })
                .count();
        }
    }
    let (headers, math_inline, math_display) = if kind == FileKind::Tex {
        let stats = word_count::latex_stats(text);
        words = stats.words;
        (stats.headers, stats.math_inline, stats.math_display)
    } else if kind == FileKind::Typst {
        let stats = typst_word_count::typst_stats(text);
        words = stats.words;
        (stats.headers, stats.math_inline, stats.math_display)
    } else {
        structure_counts(text)
    };
    json!({
        "words": words,
        "characters": text.chars().count(),
        "charactersNoSpaces": characters,
        "paragraphs": lines,
        "headers": headers,
        "mathInline": math_inline,
        "mathDisplay": math_display,
    })
}

/// Headings, inline math and display math in `text`, ignoring comments; Overleaf's word count
/// lists the same three.
fn structure_counts(text: &str) -> (usize, usize, usize) {
    let (mut headers, mut inline, mut display) = (0, 0, 0);
    for line in text.lines() {
        let line = strip_tex_comment(line);
        let trimmed = line.trim_start();
        for name in ["\\section", "\\subsection", "\\subsubsection", "\\chapter", "\\paragraph", "\\subparagraph"] {
            if trimmed.starts_with(&format!("{name}{{")) || trimmed.starts_with(&format!("{name}*{{")) {
                headers += 1;
            }
        }
        display += line.matches("\\[").count() + line.matches("\\begin{equation").count() + line.matches("\\begin{align").count();
        let mut dollars = 0;
        let mut escaped = false;
        for ch in line.chars() {
            if ch == '$' && !escaped {
                dollars += 1;
            }
            escaped = ch == '\\' && !escaped;
        }
        inline += dollars / 2;
    }
    (headers, inline, display)
}

fn strip_tex_comment(line: &str) -> &str {
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if ch == '%' && !escaped {
            return &line[..index];
        }
        escaped = ch == '\\' && !escaped;
    }
    line
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices().nth(char_index).map(|(byte, _)| byte).unwrap_or(text.len())
}

fn string_param(params: &Value, name: &str) -> Result<String> {
    params
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| EngineError::BadParams { cmd: "command".into(), message: format!("missing string parameter `{name}`") })
}

fn string_array(params: &Value, name: &str, cmd: &str) -> Result<Vec<String>> {
    params
        .get(name)
        .and_then(Value::as_array)
        .and_then(|values| values.iter().map(Value::as_str).map(|value| value.map(str::to_string)).collect::<Option<Vec<_>>>())
        .ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), message: format!("missing string list `{name}`") })
}

// Check only normalized, compile-root relative names in the existing
// checked inventory, not host filesystem paths or TeX's search database.
fn latex_checked_image_exists(checked: &std::collections::HashSet<&str>, path: &str) -> bool {
    checked.contains(path)
        || (Path::new(path).extension().is_none()
            && ["pdf", "png", "jpg", "jpeg", "eps", "mps", "svg", "bmp"]
                .iter()
                .any(|extension| checked.contains(format!("{path}.{extension}").as_str())))
}

fn add_citations(counts: &mut std::collections::BTreeMap<String, u64>, text: &str, kind: FileKind) -> preflight::CitationCoverage {
    if matches!(kind, FileKind::Typst) {
        for key in preflight::typst_citations(text) {
            *counts.entry(key).or_default() += 1;
        }
        for usage in preflight::typst_explicit_uses(text) {
            // Normal ref and @ can resolve against the bibliography; page
            // references cannot. Counts remain possible literal uses.
            if usage.kind != preflight::TypstUseKind::PageReference {
                *counts.entry(usage.key).or_default() += 1;
            }
        }
        return preflight::CitationCoverage::default();
    }
    if kind != FileKind::Tex {
        return preflight::CitationCoverage::default();
    }
    let (findings, coverage) = preflight::findings_with_citation_coverage(text);
    for finding in findings {
        if let preflight::Finding::Citation { key, .. } = finding {
            *counts.entry(key).or_default() += 1;
        }
    }
    coverage
}

/// Stable identity for a replace preview: query, options and every open buffer's text.
fn replace_token(query: &str, replacement: &str, regex: bool, documents: &[Document]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    query.hash(&mut hasher);
    replacement.hash(&mut hasher);
    regex.hash(&mut hasher);
    for document in documents {
        document.relative.hash(&mut hasher);
        document.text.hash(&mut hasher);
    }
    hasher.finish()
}

fn line_column(text: &str, offset: usize) -> (u32, usize) {
    let before = &text[..offset];
    let line = before.matches('\n').count() as u32 + 1;
    let column = before.rsplit('\n').next().map_or(1, |line| line.chars().count() + 1);
    (line, column)
}

/// Keeps preview rows small even when a match spans a long line.
fn bounded_match_text(text: &str) -> String {
    const LIMIT: usize = 80;
    if text.chars().count() <= LIMIT {
        return text.to_owned();
    }
    let mut bounded: String = text.chars().take(LIMIT).collect();
    bounded.push('…');
    bounded
}

/// Refuses a retex build when the worker has no OS sandbox unless the caller explicitly
/// confirmed that reduced confinement; full and files-only remain gated by project trust.
pub fn retex_confinement_gate(confinement: &str, allow_unconfined: bool) -> std::result::Result<(), EngineError> {
    if confinement == "none" && !allow_unconfined {
        return Err(EngineError::Io(
            "the retex worker has no OS sandbox on this machine (confinement: none); confirm explicitly to build anyway".into(),
        ));
    }
    Ok(())
}

/// Character prefix/suffix lengths between two versions, for moving comment anchors.
fn char_edit_summary(before: &str, after: &str) -> (usize, usize, usize, usize) {
    let before_chars: Vec<char> = before.chars().collect();
    let after_chars: Vec<char> = after.chars().collect();
    let prefix = before_chars.iter().zip(&after_chars).take_while(|(a, b)| a == b).count();
    let max_suffix = (before_chars.len() - prefix).min(after_chars.len() - prefix);
    let suffix = before_chars.iter().rev().zip(after_chars.iter().rev()).take(max_suffix).take_while(|(a, b)| a == b).count();
    (prefix, suffix, before_chars.len(), after_chars.len())
}

/// Identifies the three texts a merge preview was made from, so apply refuses stale input.
fn merge_token(base: &str, ours: &str, theirs: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    base.hash(&mut hasher);
    ours.hash(&mut hasher);
    theirs.hash(&mut hasher);
    hasher.finish()
}

fn run_build(
    id: u64,
    run: BuildRun,
    cancel: Arc<AtomicBool>,
    retex: Option<Arc<Mutex<pho_typeset_tex::Compiler>>>,
    progress: mpsc::Sender<String>,
) -> BuildReport {
    match run {
        BuildRun::External(plan) => {
            let command = plan.command_line();
            let started = Instant::now();
            let outcome = pho_typeset_build::run(&plan, cancel);
            let duration = started.elapsed();
            match outcome {
                Ok(outcome) => report_from_outcome(id, plan, outcome, command, duration),
                Err(error) => BuildReport {
                    id,
                    success: false,
                    cancelled: false,
                    timed_out: false,
                    duration,
                    pdf: None,
                    synctex: None,
                    symbols: None,
                    diagnostics: vec![Diagnostic::error(error.to_string())],
                    log: String::new(),
                    command,
                    error: Some(error.to_string()),
                },
            }
        }
        BuildRun::Retex(plan) => match retex {
            Some(compiler) => run_retex_build(id, plan, cancel, compiler, progress),
            None => failed_report(id, "retex", "the retex worker was not started", Duration::ZERO),
        },
    }
}

fn failed_report(id: u64, command: &str, message: &str, duration: Duration) -> BuildReport {
    BuildReport {
        id,
        success: false,
        cancelled: false,
        timed_out: false,
        duration,
        pdf: None,
        synctex: None,
        symbols: None,
        diagnostics: vec![Diagnostic::error(message)],
        log: String::new(),
        command: command.to_owned(),
        error: Some(message.to_owned()),
    }
}

fn run_retex_build(
    id: u64,
    plan: RetexPlan,
    cancel: Arc<AtomicBool>,
    compiler: Arc<Mutex<pho_typeset_tex::Compiler>>,
    progress: mpsc::Sender<String>,
) -> BuildReport {
    let command = format!("retex {}", plan.main);
    let started = Instant::now();
    let pending = {
        let worker = match compiler.lock() {
            Ok(worker) => worker,
            Err(_) => return failed_report(id, &command, "the retex worker was left locked", started.elapsed()),
        };
        let mut request = pho_typeset_tex::Request::new(&plan.root, plan.main.clone());
        request.synctex = true;
        request.symbols = true;
        request.timeout = plan.timeout;
        worker.start(request)
    };
    let pending = match pending {
        Ok(pending) => pending,
        Err(error) => return failed_report(id, &command, &error, started.elapsed()),
    };
    let canceller = pending.canceller();
    let finished = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (cancel, finished) = (cancel.clone(), finished.clone());
        std::thread::spawn(move || {
            while !finished.load(Ordering::SeqCst) {
                if cancel.load(Ordering::SeqCst) {
                    canceller.cancel();
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        })
    };
    let outcome = pending.wait_with_progress(|line| {
        let _ = progress.send(line);
    });
    finished.store(true, Ordering::SeqCst);
    let _ = watcher.join();
    let duration = started.elapsed();

    let mut diagnostics = outcome.diagnostics;
    let mut write_failed = false;
    if let Err(error) = pho_typeset_build::prepare_output_dir(&plan.root, &plan.pdf_path) {
        diagnostics.push(Diagnostic::error(error.to_string()));
        write_failed = true;
    } else if !outcome.log.is_empty()
        && let Err(error) = pho_typeset_build::publish_bytes(&plan.root, &plan.log_path, outcome.log.as_bytes())
    {
        diagnostics.push(Diagnostic::error(error.to_string()));
        write_failed = true;
    }
    let cancelled = outcome.cancelled || cancel.load(Ordering::Relaxed);
    let mut success = !write_failed
        && !cancelled
        && !outcome.timed_out
        && outcome.pdf.is_some()
        && diagnostics.iter().all(|diagnostic| diagnostic.severity != Severity::Error);
    if success && let Some(pdf) = &outcome.pdf {
        if let Err(error) = pho_typeset_build::publish_bytes(&plan.root, &plan.pdf_path, pdf) {
            diagnostics.push(Diagnostic::error(error.to_string()));
            success = false;
        } else if let Some(bytes) = &outcome.synctex {
            match pho_typeset_tex::gzip(bytes) {
                Ok(gz) => match pho_typeset_build::publish_bytes(&plan.root, &plan.synctex_path, &gz) {
                    Ok(()) => {}
                    Err(error) => {
                        diagnostics.push(Diagnostic::error(error.to_string()));
                        success = false;
                    }
                },
                Err(error) => {
                    diagnostics.push(Diagnostic::error(error.to_string()));
                    success = false;
                }
            }
        }
    }
    BuildReport {
        id,
        success,
        cancelled,
        timed_out: outcome.timed_out,
        duration,
        pdf: success.then_some(plan.pdf_path),
        synctex: None, // parsed from the sealed private receipt before handoff
        symbols: outcome.symbols,
        diagnostics,
        log: outcome.log,
        command,
        error: (!success && !cancelled).then(|| "the retex build failed; see the log for details".to_string()),
    }
}

fn report_from_outcome(id: u64, plan: BuildPlan, outcome: BuildOutcome, command: String, duration: Duration) -> BuildReport {
    let success = outcome.success && outcome.pdf_ready;
    let log = outcome.log.unwrap_or_else(|| format!("{}\n{}", outcome.stdout, outcome.stderr));
    let mut diagnostics = build_diagnostics(plan.engine == Engine::Typst, &plan.cwd, &log, outcome.bibliography_log.as_deref());
    let error = if success || outcome.cancelled {
        None
    } else if outcome.success {
        Some("the compiler exited successfully but did not produce a PDF".to_string())
    } else {
        Some("the build failed; see the log for details".to_string())
    };
    if let Some(error) = &error
        && diagnostics.iter().all(|diagnostic| diagnostic.severity != Severity::Error)
    {
        diagnostics.push(Diagnostic::error(error));
    }
    BuildReport {
        id,
        success,
        cancelled: outcome.cancelled,
        timed_out: false,
        duration,
        pdf: success.then_some(plan.pdf_path),
        synctex: None, // parsed from the sealed private receipt before handoff
        symbols: None,
        diagnostics,
        log,
        command,
        error,
    }
}

pub fn build_diagnostics(typst: bool, root: &Path, log: &str, bibliography_log: Option<&str>) -> Vec<Diagnostic> {
    if typst {
        return pho_typeset_log::parse_typst(log, root);
    }
    let mut diagnostics = pho_typeset_log::parse(log, root);
    if let Some(text) = bibliography_log {
        diagnostics.extend(pho_typeset_log::parse_bibliography(text, pho_typeset_log::bibliography_source(text)));
    }
    diagnostics.sort_by(|a, b| {
        (a.file.is_none(), a.file.as_deref().unwrap_or_default(), a.line.unwrap_or(0)).cmp(&(
            b.file.is_none(),
            b.file.as_deref().unwrap_or_default(),
            b.line.unwrap_or(0),
        ))
    });
    diagnostics
}

#[cfg(test)]
fn load_synctex(path: &Path, build_dir: &Path) -> std::result::Result<SyncIndex, String> {
    let mut index = SyncIndex::parse_file(path).map_err(|error| format!("{}: {error}", path.display()))?;
    index.resolve_inputs(build_dir);
    Ok(index)
}

fn synctex_warning(error: String) -> Diagnostic {
    Diagnostic { severity: Severity::Warning, ..Diagnostic::error(format!("SyncTeX index unavailable: {error}")) }
}

/// Command metadata for menus, the command palette and documentation.
pub fn commands() -> &'static [(&'static str, &'static str)] {
    &[
        ("project.open", "Open Project"),
        ("project.info", "Project Info"),
        ("file.open", "Open File"),
        ("file.close", "Close File"),
        ("file.close_all", "Close All Files"),
        ("file.compare_disk", "Compare File with Disk"),
        ("file.external_status", "Check Files Changed Outside the App"),
        ("file.take_disk", "Take Disk Version"),
        ("file.keep_mine", "Keep My Version"),
        ("file.save_conflict_copy", "Save Conflict Copy"),
        ("file.merge_preview", "Preview Three-Way Merge"),
        ("file.merge_apply", "Apply Three-Way Merge"),
        ("file.reload_clean", "Reload Clean File"),
        ("file.save", "Save"),
        ("file.save_all", "Save All"),
        ("file.autosave", "Autosave"),
        ("file.autosave_except", "Autosave Except"),
        ("project.file.create", "Create File"),
        ("project.file.import", "Import File"),
        ("project.file.rename", "Rename File"),
        ("project.file.delete", "Delete File"),
        ("history.list", "Project History"),
        ("history.capture", "Save a History Snapshot"),
        ("history.files", "Read a History Snapshot"),
        ("project.import_zip", "Import Project from ZIP"),
        ("tables.cells", "List Table Cells"),
        ("tables.set_cell", "Set Table Cell"),
        ("tables.insert_row", "Insert Table Row"),
        ("tables.delete_row", "Delete Table Row"),
        ("tables.insert_column", "Insert Table Column"),
        ("tables.delete_column", "Delete Table Column"),
        ("tables.set_alignment", "Set Column Alignment"),
        ("tables.set_rules", "Set Table Rules"),
        ("tables.paste_cells", "Paste Table Cells"),
        ("slides.notes", "Presenter Notes for Page"),
        ("slides.overlays", "Group Slide Overlays"),
        ("semantic.hover", "Semantic Hover"),
        ("semantic.definition", "Semantic Definition"),
        ("semantic.references", "Find References"),
        ("headings.list", "List Section Headings"),
        ("headings.rename", "Rename Section Heading"),
        ("math.update", "Update Equation"),
        ("graphics.list", "List Graphics"),
        ("graphics.update", "Update Figure Path"),
        ("project.replace_preview", "Preview Replace in Open Files"),
        ("project.replace_apply", "Replace in Open Files"),
        ("edit.undo_transaction", "Undo Last Transaction"),
        ("edit.last_delta", "Last Edit Delta"),
        ("bib.rename.preview", "Preview Citation Key Rename"),
        ("bib.rename.apply", "Apply Previewed LaTeX Citation Rename"),
        ("git.status", "Git Status"),
        ("git.forge.preview", "Preview Forge Pull Request Request"),
        ("git.forge.check", "Check Forge Pull Request"),
        ("git.forge.poll", "Read Forge Pull Request"),
        ("git.forge.cancel", "Cancel Forge Pull Request Check"),
        ("git.ignore_artifacts", "Ignore Build Artifacts"),
        ("git.fetch", "Fetch Git Remote"),
        ("git.push", "Push Git Branch"),
        ("git.delete_remote_branch", "Delete Remote Branch"),
        ("git.network.poll", "Read Git Network Result"),
        ("git.network.cancel", "Cancel Git Network Operation"),
        ("git.switch_branch", "Switch Git Branch"),
        ("git.create_branch", "Create Git Branch"),
        ("git.delete_branch", "Delete Git Branch"),
        ("git.init", "Initialise Git Repository"),
        ("git.commit", "Git Commit"),
        ("project.preflight", "Submission Preflight"),
        ("project.export_zip", "Download Source (.zip)"),
        ("history.label", "Label a History Snapshot"),
        ("history.restore", "Restore History Snapshot"),
        ("document.stats", "Word Count"),
        ("document.sections", "Section Source Word Count"),
        ("project.stats", "Project Source Word Count"),
        ("project.outline", "Project Outline"),
        ("editor.definition", "Go to Definition"),
        ("editor.replace_range", "Replace Range"),
        ("spell.check", "Check Spelling"),
        ("spell.languages", "Spell Check Languages"),
        ("spell.ignore", "Add a Word to the Spelling Dictionary"),
        ("build.run", "Compile"),
        ("build.cancel", "Cancel Build"),
        ("toolchain.setup.status", "Compiler Status"),
        ("toolchain.setup.install", "Install a Compiler"),
        ("toolchain.setup.poll", "Read Compiler Install Progress"),
        ("toolchain.setup.cancel", "Cancel Compiler Install"),
        ("bib.refresh", "Refresh Bibliography"),
        ("bib.entries", "Bibliography Entries"),
        ("bib.usage", "Citation Usage"),
        ("bib.doi.preview", "Preview DOI Import"),
        ("bib.doi.fetch", "Fetch DOI Metadata"),
        ("bib.discover.preview", "Preview Reference Search Request"),
        ("bib.discover.fetch", "Search References"),
        ("bib.add_entry", "Add Bibliography Entry"),
        ("bib.zotero.list", "Import from Zotero"),
        ("bib.import.file", "Import a RIS or CSL-JSON Bibliography"),
        ("bib.update_entry", "Edit Bibliography Entry"),
        ("file.insert", "Insert Text"),
        ("diagnostic.explain", "Explain Problem"),
        ("ai.settings", "AI Connection Settings"),
        ("ai.configure", "Configure AI Connection"),
        ("ai.key.remember", "Remember AI Key in System Keychain"),
        ("ai.key.forget", "Forget Stored AI Key"),
        ("editor.rewrite.preview", "Preview AI Rewrite Request"),
        ("editor.rewrite.explain", "Rewrite Selected Text"),
        ("editor.rewrite.poll", "Read AI Rewrite"),
        ("editor.rewrite.cancel", "Cancel AI Rewrite"),
        ("editor.rewrite.check", "Check Rewritten Text"),
        ("editor.rewrite.apply", "Apply Checked Rewrite"),
        ("diagnostic.ai.preview", "Preview AI Explanation Request"),
        ("diagnostic.ai.explain", "Ask AI to Explain a Problem"),
        ("diagnostic.ai.poll", "Read AI Explanation"),
        ("diagnostic.ai.cancel", "Cancel AI Explanation"),
        ("ai.agent.files", "List Files for AI Multi-file Edit"),
        ("ai.agent.preview", "Preview AI Multi-file Request"),
        ("ai.agent.run", "Ask AI to Edit Selected Files"),
        ("ai.agent.poll", "Read AI Multi-file Plan"),
        ("ai.agent.cancel", "Cancel AI Multi-file Edit"),
        ("ai.agent.apply", "Apply Approved AI Edits"),
        ("editor.completions", "Suggest Commands"),
        ("editor.complete", "Insert Suggested Command"),
        ("editor.find", "Find in Current File"),
        ("project.search", "Find in Project"),
        ("project.search.poll", "Read Project Search Results"),
        ("project.search.cancel", "Cancel Project Search"),
        ("project.search.open", "Open Project Search Result"),
        ("editor.replace", "Replace Match"),
        ("editor.replace_all", "Replace All Matches in Current File"),
        ("recovery.status", "Check for Recovery Drafts"),
        ("recovery.restore", "Restore Unsaved Changes"),
        ("recovery.discard", "Discard Recovery Drafts"),
        ("recovery.checkpoint", "Back Up Unsaved Changes"),
        ("recovery.finish", "Finish Recovery Session"),
        ("view.sync_forward", "Jump PDF to Cursor"),
        ("view.sync_inverse", "Jump to Source"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_switch_requires_discard_and_keeps_the_buffer_if_the_new_file_cannot_open() {
        let old = tempfile::tempdir().unwrap();
        let new = tempfile::tempdir().unwrap();
        fs::write(old.path().join("main.tex"), "original").unwrap();
        fs::write(new.path().join("main.tex"), [0xff]).unwrap();
        let mut session = Session::new();
        session.open_project(old.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "unsaved " })).unwrap();
        assert!(matches!(session.open_project(new.path()), Err(EngineError::UnsavedChanges)));
        assert!(session.execute("project.open", &json!({ "path": new.path(), "discard": true })).is_err());
        assert!(session.active_document().is_some_and(|document| document.dirty && document.text == "unsaved original"));
    }

    #[test]
    fn replacements_advance_revision_only_when_content_changes() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "old old").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        for command in ["editor.replace", "editor.replace_all"] {
            let revision = session.revision();
            session.execute(command, &json!({"query":"old", "replacement":"new", "start":0})).unwrap();
            assert_ne!(session.revision(), revision);
        }
        assert_eq!(session.active_document().unwrap().text, "new new");
        let revision = session.revision();
        session.execute("editor.replace_all", &json!({"query":"new", "replacement":"new"})).unwrap();
        assert_eq!(session.revision(), revision);
    }

    #[test]
    fn conflict_resolution_rejects_stale_snapshots_and_preserves_both_sides() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "original").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({"text":"unsaved "})).unwrap();
        fs::write(&main, "external").unwrap();
        // A newer external edit invalidates the snapshot the user saw.
        fs::write(&main, "newer external").unwrap();
        assert!(matches!(session.execute("file.take_disk", &json!({"theirs":"external"})), Err(EngineError::SourceChanged(_))));
        assert!(matches!(session.execute("file.keep_mine", &json!({"theirs":"external"})), Err(EngineError::SourceChanged(_))));
        assert_eq!(fs::read_to_string(&main).unwrap(), "newer external");
        assert_eq!(session.active_document().unwrap().text, "unsaved original");
        assert!(session.active_document().unwrap().dirty);
        fs::write(&main, "external").unwrap();
        assert_eq!(session.execute("file.take_disk", &json!({"theirs":"external"})).unwrap()["changed"], true);
        assert_eq!(session.active_document().unwrap().text, "external");
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), "external");
        session.execute("file.insert", &json!({"text":"mine "})).unwrap();
        assert_eq!(session.execute("file.keep_mine", &json!({"theirs":"external"})).unwrap()["changed"], true);
        assert_eq!(fs::read_to_string(&main).unwrap(), "mine external");
        assert!(!session.active_document().unwrap().dirty);
        session.execute("file.insert", &json!({"text":"copy "})).unwrap();
        let copy = session.execute("file.save_conflict_copy", &json!({})).unwrap()["path"].as_str().unwrap().to_owned();
        assert_eq!(fs::read_to_string(&copy).unwrap(), "copy mine external");
        assert_eq!(fs::read_to_string(&main).unwrap(), "mine external");
        assert!(session.execute("file.save_conflict_copy", &json!({})).is_err());
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn keep_mine_writes_over_an_external_change_that_differs_from_the_original() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "original").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({"text":"mine "})).unwrap();
        fs::write(&main, "external").unwrap();
        assert_eq!(session.execute("file.keep_mine", &json!({"theirs":"external"})).unwrap()["changed"], true);
        assert_eq!(fs::read_to_string(&main).unwrap(), "mine original");
        assert!(!session.active_document().unwrap().dirty);
    }

    #[test]
    fn a_merged_buffer_saves_over_the_disk_snapshot_the_user_merged_against() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "1\n2\n3\n4\n5\n6\n7\n8\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.active_document_mut().unwrap().text = "1\nTWO\n3\n4\n5\n6\n7\n8\n".into();
        session.active_document_mut().unwrap().dirty = true;
        fs::write(&main, "1\n2\n3\n4\n5\n6\nSEVEN\n8\n").unwrap();
        let token = session.execute("file.merge_preview", &json!({})).unwrap()["token"].as_u64().unwrap();
        assert_eq!(session.execute("file.merge_apply", &json!({ "token": token })).unwrap()["changed"], true);
        session.save_active().unwrap();
        assert_eq!(fs::read_to_string(&main).unwrap(), "1\nTWO\n3\n4\n5\n6\nSEVEN\n8\n");
        assert!(!session.active_document().unwrap().dirty);
    }

    #[test]
    fn git_branch_switch_requires_a_clean_session() {
        if !git::available() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "one\n").unwrap();
        git::init(root.path()).unwrap();
        for (key, value) in [("user.name", "PHO Typeset test"), ("user.email", "test@example.invalid")] {
            assert!(std::process::Command::new("git").args(["config", key, value]).current_dir(root.path()).output().unwrap().status.success());
        }
        assert!(std::process::Command::new("git").args(["add", "main.tex"]).current_dir(root.path()).output().unwrap().status.success());
        assert!(std::process::Command::new("git").args(["commit", "-m", "first"]).current_dir(root.path()).output().unwrap().status.success());
        assert!(std::process::Command::new("git").args(["switch", "-c", "side"]).current_dir(root.path()).output().unwrap().status.success());
        assert!(
            std::process::Command::new("git").args(["switch", "master"]).current_dir(root.path()).output().unwrap().status.success()
                || std::process::Command::new("git").args(["switch", "main"]).current_dir(root.path()).output().unwrap().status.success()
        );
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "dirty " })).unwrap();
        assert!(session.execute("git.switch_branch", &json!({ "name": "side" })).is_err());
        session.execute("git.create_branch", &json!({ "name": "draft" })).unwrap();
        let status = session.execute("git.status", &json!({})).unwrap();
        assert!(status["branches"].as_array().unwrap().iter().any(|name| name == "draft"));
        assert!(session.execute("git.delete_branch", &json!({ "name": status["branch"] })).is_err());
        session.execute("git.delete_branch", &json!({ "name": "draft" })).unwrap();
        session.execute("file.save", &json!({})).unwrap();
        session.execute("git.switch_branch", &json!({ "name": "side" })).unwrap();
        assert_eq!(session.execute("git.status", &json!({})).unwrap()["branch"], "side");
    }

    #[test]
    fn deleting_a_remote_branch_needs_confirmation_and_runs_in_the_background() {
        if !git::available() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "one\n").unwrap();
        git::init(root.path()).unwrap();
        for (key, value) in [("user.name", "PHO Typeset test"), ("user.email", "test@example.invalid")] {
            assert!(std::process::Command::new("git").args(["config", key, value]).current_dir(root.path()).output().unwrap().status.success());
        }
        assert!(std::process::Command::new("git").args(["add", "main.tex"]).current_dir(root.path()).output().unwrap().status.success());
        assert!(std::process::Command::new("git").args(["commit", "-m", "first"]).current_dir(root.path()).output().unwrap().status.success());
        let bare = tempfile::tempdir().unwrap();
        let bare_repo = bare.path().join("remote.git");
        assert!(std::process::Command::new("git").args(["init", "--bare"]).arg(&bare_repo).output().unwrap().status.success());
        assert!(
            std::process::Command::new("git")
                .args(["remote", "add", "origin"])
                .arg(&bare_repo)
                .current_dir(root.path())
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(std::process::Command::new("git").args(["push", "origin", "HEAD"]).current_dir(root.path()).output().unwrap().status.success());
        git::create_branch(root.path(), "gone").unwrap();
        assert!(std::process::Command::new("git").args(["push", "origin", "gone"]).current_dir(root.path()).output().unwrap().status.success());
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let status = session.execute("git.status", &json!({})).unwrap();
        assert!(status["remote_branches"].as_array().unwrap().iter().any(|name| name == "origin/gone"), "{status}");
        assert!(session.execute("git.delete_remote_branch", &json!({ "remote": "origin", "branch": "gone" })).is_err());
        session.execute("git.delete_remote_branch", &json!({ "remote": "origin", "branch": "gone", "confirmed": true })).unwrap();
        let mut poll = json!({});
        for _ in 0..500 {
            poll = session.execute("git.network.poll", &json!({})).unwrap();
            if poll["done"] == true {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(poll["ok"], true, "{poll}");
        assert!(!git::remote_branches(root.path()).unwrap().iter().any(|name| name == "origin/gone"));
    }

    #[test]
    fn git_commit_refuses_a_parent_repository() {
        if !git::available() {
            return;
        }
        let parent = tempfile::tempdir().unwrap();
        git::init(parent.path()).unwrap();
        for (key, value) in [("user.name", "PHO Typeset test"), ("user.email", "test@example.invalid")] {
            assert!(std::process::Command::new("git").args(["config", key, value]).current_dir(parent.path()).status().unwrap().success());
        }
        std::fs::write(parent.path().join("parent.txt"), "staged\n").unwrap();
        assert!(std::process::Command::new("git").args(["add", "parent.txt"]).current_dir(parent.path()).status().unwrap().success());
        let project = parent.path().join("project");
        std::fs::create_dir(&project).unwrap();
        std::fs::write(project.join("main.tex"), "\\documentclass{article}\n").unwrap();
        let mut session = Session::new();
        session.open_project(&project).unwrap();
        let error = session.execute("git.commit", &json!({ "message": "must not commit parent" })).unwrap_err();
        assert!(error.to_string().contains("not a Git repository"), "{error}");
        let status = std::process::Command::new("git").args(["status", "--short"]).current_dir(parent.path()).output().unwrap();
        assert!(String::from_utf8_lossy(&status.stdout).contains("A  parent.txt"));
    }

    #[test]
    fn git_fetch_and_push_run_in_the_background() {
        if !git::available() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "one\n").unwrap();
        git::init(root.path()).unwrap();
        for (key, value) in [("user.name", "PHO Typeset test"), ("user.email", "test@example.invalid")] {
            assert!(std::process::Command::new("git").args(["config", key, value]).current_dir(root.path()).output().unwrap().status.success());
        }
        assert!(std::process::Command::new("git").args(["add", "main.tex"]).current_dir(root.path()).output().unwrap().status.success());
        assert!(std::process::Command::new("git").args(["commit", "-m", "first"]).current_dir(root.path()).output().unwrap().status.success());
        let bare = tempfile::tempdir().unwrap();
        let remote = bare.path().join("remote.git");
        assert!(std::process::Command::new("git").args(["init", "--bare"]).arg(&remote).output().unwrap().status.success());
        assert!(
            std::process::Command::new("git")
                .args(["remote", "add", "origin"])
                .arg(&remote)
                .current_dir(root.path())
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(std::process::Command::new("git").args(["push", "-u", "origin", "HEAD"]).current_dir(root.path()).output().unwrap().status.success());
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(session.execute("git.fetch", &json!({})).is_err());
        for command in ["git.fetch", "git.push"] {
            assert_eq!(session.execute(command, &json!({ "confirmed": true })).unwrap()["started"], true);
            let mut done = false;
            for _ in 0..200 {
                let poll = session.execute("git.network.poll", &json!({})).unwrap();
                if poll["done"] == true {
                    assert_eq!(poll["ok"], true, "{poll}");
                    done = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(done, "{command} did not finish");
        }
    }

    #[test]
    fn three_way_merge_applies_clean_changes_and_refuses_conflicts_or_stale_tokens() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "1\n2\n3\n4\n5\n6\n7\n8\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.active_document_mut().unwrap().text = "1\nTWO\n3\n4\n5\n6\n7\n8\n".into();
        fs::write(&main, "1\n2\n3\n4\n5\n6\nSEVEN\n8\n").unwrap();
        let preview = session.execute("file.merge_preview", &json!({})).unwrap();
        assert_eq!(preview["conflict"], false);
        assert_eq!(preview["merged"], "1\nTWO\n3\n4\n5\n6\nSEVEN\n8\n");
        let token = preview["token"].as_u64().unwrap();
        session.active_document_mut().unwrap().text = "1\nTWO!\n3\n4\n5\n6\n7\n8\n".into();
        assert!(session.execute("file.merge_apply", &json!({ "token": token })).is_err());
        session.active_document_mut().unwrap().text = "1\nTWO\n3\n4\n5\n6\n7\n8\n".into();
        let token = session.execute("file.merge_preview", &json!({})).unwrap()["token"].as_u64().unwrap();
        assert_eq!(session.execute("file.merge_apply", &json!({ "token": token })).unwrap()["changed"], true);
        assert_eq!(session.active_document().unwrap().text, "1\nTWO\n3\n4\n5\n6\nSEVEN\n8\n");
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), "1\n2\n3\n4\n5\n6\nSEVEN\n8\n");

        session.active_document_mut().unwrap().text = "1\n2\n3\nMINE\n5\n6\n7\n8\n".into();
        fs::write(&main, "1\n2\n3\nTHEIRS\n5\n6\n7\n8\n").unwrap();
        let preview = session.execute("file.merge_preview", &json!({})).unwrap();
        assert_eq!(preview["conflict"], true);
        assert!(preview["merged"].as_str().unwrap().contains("<<<<<<<"));
        let token = preview["token"].as_u64().unwrap();
        assert!(session.execute("file.merge_apply", &json!({ "token": token })).is_err());
        assert_eq!(session.active_document().unwrap().text, "1\n2\n3\nMINE\n5\n6\n7\n8\n");
    }

    #[test]
    fn clean_reload_tracks_external_content_without_discarding_dirty_or_deleted_buffers() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "original").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert_eq!(session.execute("file.reload_clean", &json!({})).unwrap()["changed"], false);
        let revision = session.revision();
        fs::write(&main, "external tiếng Việt").unwrap();
        assert!(session.reload_clean_document(0).unwrap());
        assert_eq!(session.active_document().unwrap().text, "external tiếng Việt");
        assert!(!session.active_document().unwrap().dirty);
        assert_ne!(session.revision(), revision);
        assert!(!session.reload_clean_document(0).unwrap());
        fs::remove_file(&main).unwrap();
        assert!(session.reload_clean_document(0).is_err());
        assert_eq!(session.active_document().unwrap().text, "external tiếng Việt");
        fs::write(&main, "external tiếng Việt").unwrap();
        session.execute("file.insert", &json!({"text":"unsaved "})).unwrap();
        fs::write(&main, "another external edit").unwrap();
        assert!(matches!(session.reload_clean_document(0), Err(EngineError::SourceChanged(_))));
        assert_eq!(session.active_document().unwrap().text, "unsaved external tiếng Việt");
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(main).unwrap(), "another external edit");
    }

    /// The pre-existing "changed" contract is disk vs current buffer; a
    /// dirty conflict is a separate fact from the same checked disk sample.
    #[test]
    fn r2_external_warning_distinguishes_local_edit_conflict_convergence_and_save() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let other = root.path().join("other.tex");
        let base = "đề gốc\n";
        let ours = "mine đề gốc\n";
        fs::write(&main, base).unwrap();
        fs::write(&other, "other\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&other).unwrap();
        session.open_file(&main).unwrap();
        let status = |session: &mut Session| session.execute("file.external_status", &json!({})).unwrap();
        let initial = status(&mut session);
        assert_eq!(initial["documents"].as_array().unwrap().len(), 2);
        assert_eq!(initial["documents"][0]["changed"], false);
        assert_eq!(initial["documents"][1]["changed"], false);
        let main_path = session.active_document().unwrap().path.clone();
        assert_eq!(initial["documents"][0]["path"], json!(main_path));

        session.execute("file.insert", &json!({"text":"mine "})).unwrap();
        let revision = session.revision();
        let assert_dirty = |session: &Session, disk: &str| {
            let doc = session.active_document().unwrap();
            assert_eq!((&doc.path, doc.text.as_str(), doc.original.as_str(), doc.dirty), (&main_path, ours, base, true));
            assert_eq!(session.revision(), revision);
            assert_eq!(fs::read_to_string(&main).unwrap(), disk);
            assert_eq!(fs::read_to_string(&other).unwrap(), "other\n");
            assert_eq!(session.documents().len(), 2);
        };
        let row = status(&mut session)["documents"][0].clone();
        assert_eq!(row["changed"], true, "legacy buffer-difference field must remain true");
        assert_eq!(row["dirty_conflict"], false, "memory-only edit must not be a dirty external conflict: {row}");
        assert_eq!(row["dirty"], true);
        assert_eq!(row["deleted"], false);
        assert_eq!(row["unreadable"], false);
        assert_eq!(row["index"], 0);
        assert_eq!(row["path"], json!(main_path));
        assert_dirty(&session, base);

        fs::write(&main, "external\n").unwrap();
        let row = status(&mut session)["documents"][0].clone();
        assert_eq!(row["changed"], true);
        assert_eq!(row["dirty_conflict"], true);
        assert_dirty(&session, "external\n");
        assert!(matches!(session.save_active(), Err(EngineError::SourceChanged(_))));
        assert_dirty(&session, "external\n");

        fs::write(&main, base).unwrap();
        let row = status(&mut session)["documents"][0].clone();
        assert_eq!(row["changed"], true);
        assert_eq!(row["dirty_conflict"], false);
        assert_dirty(&session, base);

        fs::write(&main, ours).unwrap();
        let row = status(&mut session)["documents"][0].clone();
        assert_eq!(row["changed"], false);
        assert_eq!(row["dirty_conflict"], false);
        assert_eq!(row["dirty"], true, "poll may not mark converged source saved");
        assert_dirty(&session, ours);
        // Explicit save remains the only operation that acknowledges this
        // content and updates original/dirty/revision.
        session.save_active().unwrap();
        let doc = session.active_document().unwrap();
        assert_eq!((doc.text.as_str(), doc.original.as_str(), doc.dirty), (ours, ours, false));
        assert_ne!(session.revision(), revision);
        assert_eq!(fs::read_to_string(&main).unwrap(), ours);

        fs::write(&main, "clean external\n").unwrap();
        let row = status(&mut session)["documents"][0].clone();
        assert_eq!(row["changed"], true);
        assert_eq!(row["dirty_conflict"], false);
        assert!(!session.active_document().unwrap().dirty);
        assert!(session.reload_clean_document(0).unwrap());
        assert_eq!(session.active_document().unwrap().original, "clean external\n");
        let row = status(&mut session)["documents"][0].clone();
        assert_eq!(row["changed"], false);
        assert_eq!(row["dirty_conflict"], false);
        session.execute("file.insert", &json!({"text":"next "})).unwrap();
        let row = status(&mut session)["documents"][0].clone();
        assert_eq!(row["changed"], true);
        assert_eq!(row["dirty_conflict"], false);
        assert_eq!(session.active_document().unwrap().text, "next clean external\n");
        assert_eq!(fs::read_to_string(&main).unwrap(), "clean external\n");
    }

    #[test]
    fn r2_external_warning_preserves_unreadable_deleted_and_symlink_guards() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("project");
        fs::create_dir(&project).unwrap();
        let main = project.join("main.tex");
        fs::write(&main, "original\n").unwrap();
        let mut session = Session::new();
        session.open_project(&project).unwrap();
        session.execute("file.insert", &json!({"text":"mine "})).unwrap();
        let revision = session.revision();
        let dirty = |session: &Session| {
            let doc = session.active_document().unwrap();
            assert_eq!((doc.text.as_str(), doc.original.as_str(), doc.dirty), ("mine original\n", "original\n", true));
            assert_eq!(session.revision(), revision);
        };
        let row = |session: &mut Session| session.execute("file.external_status", &json!({})).unwrap()["documents"][0].clone();

        fs::write(&main, [0xff, 0xfe]).unwrap();
        let invalid = row(&mut session);
        assert_eq!(invalid["deleted"], false);
        assert_eq!(invalid["unreadable"], true);
        assert_eq!(invalid["changed"], false);
        assert_eq!(invalid["dirty_conflict"], false);
        assert!(session.save_active().is_err());
        assert_eq!(fs::read(&main).unwrap(), [0xff, 0xfe]);
        dirty(&session);

        let oversized_bytes = pho_typeset_project::MAX_FILE_BYTES + 1;
        fs::File::create(&main).unwrap().set_len(oversized_bytes).unwrap();
        let oversized = row(&mut session);
        assert_eq!(oversized["deleted"], false);
        assert_eq!(oversized["unreadable"], true);
        assert_eq!(oversized["changed"], false);
        assert_eq!(oversized["dirty_conflict"], false);
        assert!(session.save_active().is_err());
        assert_eq!(fs::metadata(&main).unwrap().len(), oversized_bytes);
        dirty(&session);

        fs::remove_file(&main).unwrap();
        let absent = row(&mut session);
        assert_eq!(absent["deleted"], true);
        assert_eq!(absent["unreadable"], false);
        assert_eq!(absent["changed"], false);
        assert_eq!(absent["dirty_conflict"], false);
        assert!(session.save_active().is_err());
        assert!(!main.exists());
        dirty(&session);

        // Non-regular paths keep the existing !is_file/"deleted" status.
        fs::create_dir(&main).unwrap();
        let directory = row(&mut session);
        assert_eq!(directory["deleted"], true);
        assert_eq!(directory["unreadable"], false);
        assert_eq!(directory["changed"], false);
        assert_eq!(directory["dirty_conflict"], false);
        assert!(session.save_active().is_err());
        assert!(main.is_dir());
        dirty(&session);
        fs::remove_dir(&main).unwrap();

        #[cfg(unix)]
        {
            // rustix exposes mkfifoat on Linux, not on macOS.
            #[cfg(target_os = "linux")]
            {
                rustix::fs::mkfifoat(rustix::fs::CWD, &main, rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR).unwrap();
                let fifo = row(&mut session);
                assert_eq!(fifo["deleted"], true);
                assert_eq!(fifo["unreadable"], false);
                assert_eq!(fifo["changed"], false);
                assert_eq!(fifo["dirty_conflict"], false);
                dirty(&session);
                fs::remove_file(&main).unwrap();
            }

            let unresolved = root.path().join("absent.tex");
            std::os::unix::fs::symlink(&unresolved, &main).unwrap();
            let dangling = row(&mut session);
            assert_eq!(dangling["deleted"], true);
            assert_eq!(dangling["unreadable"], false);
            assert_eq!(dangling["changed"], false);
            assert_eq!(dangling["dirty_conflict"], false);
            assert!(session.save_active().is_err());
            assert!(!unresolved.exists());
            assert!(fs::symlink_metadata(&main).unwrap().file_type().is_symlink());
            dirty(&session);
            fs::remove_file(&main).unwrap();

            let outside = root.path().join("outside.tex");
            fs::write(&outside, "outside sentinel\n").unwrap();
            std::os::unix::fs::symlink(&outside, &main).unwrap();
            let linked = row(&mut session);
            assert_eq!(linked["deleted"], false);
            assert_eq!(linked["unreadable"], true);
            assert_eq!(linked["changed"], false);
            assert_eq!(linked["dirty_conflict"], false);
            assert!(matches!(session.save_active(), Err(EngineError::SourceChanged(_))));
            assert!(fs::symlink_metadata(&main).unwrap().file_type().is_symlink());
            assert_eq!(fs::read_to_string(&outside).unwrap(), "outside sentinel\n");
            dirty(&session);
        }
    }

    #[test]
    fn r2_external_warning_uses_restored_and_merged_original_baselines() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let base = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let ours = "mine 1\n2\n3\n4\n5\n6\n7\n8\n";
        let theirs = "1\n2\n3\n4\n5\n6\nSEVEN\n8\n";
        let merged = "mine 1\n2\n3\n4\n5\n6\nSEVEN\n8\n";
        fs::write(&main, base).unwrap();
        let mut first = Session::with_recovery(storage.path().into());
        first.open_project(root.path()).unwrap();
        first.execute("file.insert", &json!({"text":"mine "})).unwrap();
        first.execute("recovery.checkpoint", &json!({})).unwrap();
        drop(first);
        let mut session = Session::with_recovery(storage.path().into());
        session.open_project(root.path()).unwrap();
        assert_eq!(session.execute("recovery.restore", &json!({})).unwrap()["conflicts"], 0);
        let row = |session: &mut Session| session.execute("file.external_status", &json!({})).unwrap()["documents"][0].clone();
        let recovered_revision = session.revision();
        assert_eq!(row(&mut session)["changed"], true);
        assert_eq!(row(&mut session)["dirty_conflict"], false);
        let doc = session.active_document().unwrap();
        assert_eq!((doc.text.as_str(), doc.original.as_str(), doc.dirty), (ours, base, true));
        assert_eq!(session.revision(), recovered_revision);
        assert_eq!(fs::read_to_string(&main).unwrap(), base);

        fs::write(&main, theirs).unwrap();
        assert_eq!(row(&mut session)["dirty_conflict"], true);
        assert!(matches!(session.save_active(), Err(EngineError::SourceChanged(_))));
        assert_eq!(session.revision(), recovered_revision);
        assert_eq!(fs::read_to_string(&main).unwrap(), theirs);
        let preview = session.execute("file.merge_preview", &json!({})).unwrap();
        assert_eq!(preview["conflict"], false);
        assert_eq!(preview["merged"], merged);
        let token = preview["token"].as_u64().unwrap();
        assert_eq!(session.execute("file.merge_apply", &json!({"token":token})).unwrap()["changed"], true);
        let merged_revision = session.revision();
        let doc = session.active_document().unwrap();
        assert_eq!((doc.text.as_str(), doc.original.as_str(), doc.dirty), (merged, theirs, true));
        assert_eq!(fs::read_to_string(&main).unwrap(), theirs);
        assert_eq!(row(&mut session)["changed"], true);
        assert_eq!(row(&mut session)["dirty_conflict"], false);
        assert_eq!(session.revision(), merged_revision);

        fs::write(&main, "later external\n").unwrap();
        assert_eq!(row(&mut session)["dirty_conflict"], true);
        assert!(matches!(session.save_active(), Err(EngineError::SourceChanged(_))));
        assert_eq!(session.active_document().unwrap().text, merged);
        assert_eq!(session.active_document().unwrap().original, theirs);
        assert_eq!(session.revision(), merged_revision);
        assert_eq!(fs::read_to_string(&main).unwrap(), "later external\n");
        fs::write(&main, theirs).unwrap();
        assert_eq!(row(&mut session)["dirty_conflict"], false);
        session.save_active().unwrap();
        assert_eq!(fs::read_to_string(&main).unwrap(), merged);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(session.active_document().unwrap().original, merged);
    }

    #[test]
    fn external_changes_and_deletion_never_overwrite_dirty_source_on_save() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "original").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({"text":"unsaved "})).unwrap();
        let revision = session.revision();
        fs::write(&main, "external").unwrap();
        let comparison = session.execute("file.compare_disk", &json!({})).unwrap();
        assert_eq!(comparison["base"], "original");
        assert_eq!(comparison["ours"], "unsaved original");
        assert_eq!(comparison["theirs"], "external");
        assert_eq!(session.revision(), revision);
        assert!(matches!(session.save_active(), Err(EngineError::SourceChanged(_))));
        assert_eq!(fs::read_to_string(&main).unwrap(), "external");
        assert_eq!(session.active_document().unwrap().text, "unsaved original");
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(session.revision(), revision);
        fs::remove_file(&main).unwrap();
        assert!(session.save_all().is_err());
        assert!(!main.exists());
        assert_eq!(session.active_document().unwrap().text, "unsaved original");
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn save_swap_restores_the_file_when_the_expected_content_is_stale() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "original").unwrap();
        let document =
            Document { path: main.clone(), relative: "main.tex".into(), text: "new buffer".into(), original: "original".into(), dirty: true };
        let mut attempted = false;
        assert!(matches!(write_document_checked(&document, "stale expectation", &mut attempted), Err(WriteFailure::Changed)));
        assert_eq!(fs::read_to_string(&main).unwrap(), "original");
        // On exchange platforms the old source was potentially swapped then
        // restored (or the exchange attempt was refused); fallback elsewhere
        // compares before any possible canonical replacement.
        assert_eq!(attempted, cfg!(any(target_os = "linux", target_os = "android", target_vendor = "apple")));
        let mut attempted = false;
        write_document_checked(&document, "original", &mut attempted).unwrap();
        assert!(attempted);
        assert_eq!(fs::read_to_string(&main).unwrap(), "new buffer");
    }

    #[test]
    fn fac1b2a_checked_write_early_validation_failure_has_no_attempt() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::create_dir(&main).unwrap();
        let document =
            Document { path: main.clone(), relative: "main.tex".into(), text: "new buffer".into(), original: "original".into(), dirty: true };
        let mut attempted = false;
        assert!(matches!(write_document_checked(&document, "original", &mut attempted), Err(WriteFailure::Io(_))));
        assert!(!attempted);
        assert!(main.is_dir());
        assert_eq!(fs::read_dir(&main).unwrap().count(), 0);
        assert!(document.dirty);
    }

    #[test]
    fn save_failure_keeps_the_unsaved_buffer() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "original").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "edited " })).unwrap();
        let backup = main.with_extension("bak");
        fs::rename(&main, &backup).unwrap();
        fs::create_dir(&main).unwrap();
        assert!(session.save_active().is_err());
        assert!(session.active_document().is_some_and(|document| document.dirty && document.text == "edited original"));
        assert_eq!(fs::read_to_string(backup).unwrap(), "original");
    }

    #[test]
    fn switching_projects_invalidates_a_completed_report_from_the_old_session() {
        let old = tempfile::tempdir().unwrap();
        let new = tempfile::tempdir().unwrap();
        for root in [old.path(), new.path()] {
            fs::write(root.join("main.tex"), "document").unwrap();
        }
        let mut session = Session::new();
        session.open_project(old.path()).unwrap();
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let authority = build_publication::Authority::new(&session, 1).unwrap();
        session.job = Some(BuildJob {
            id: 1,
            input_evidence: authority.input_sample.clone(),
            authority: authority.clone(),
            rx,
            progress: mpsc::channel().1,
            cancel: cancel.clone(),
        });
        session.current_build = Some(1);
        session.open_project(new.path()).unwrap();
        assert!(cancel.load(Ordering::Relaxed));
        tx.send(build_publication::PreparedJob::failed(
            authority,
            BuildReport {
                id: 1,
                success: true,
                cancelled: false,
                timed_out: false,
                duration: Duration::ZERO,
                pdf: Some(old.path().join("main.pdf")),
                synctex: None,
                symbols: None,
                diagnostics: Vec::new(),
                log: "old project log".into(),
                command: String::new(),
                error: None,
            },
        ))
        .unwrap();
        assert!(!session.poll_build());
        assert!(!session.has_build_worker());
        assert_eq!(session.status(), BuildStatus::Idle);
        assert!(session.last_good_pdf().is_none());
        assert!(session.log_text().is_empty());
    }

    #[test]
    fn build_replacements_wait_and_only_the_latest_is_queued() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "document").unwrap();
        let project = Project::open(root.path()).unwrap();
        let toolchain =
            Toolchain { latexmk: Some(pho_typeset_build::Tool { path: "unused".into(), version: String::new() }), ..Toolchain::default() };
        let plan = pho_typeset_build::plan(&project, &toolchain, None).unwrap();
        let (_tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let authority = build_publication::Authority::new(&session, 0).unwrap();
        session.job = Some(BuildJob {
            id: 0,
            input_evidence: authority.input_sample.clone(),
            authority,
            rx,
            progress: mpsc::channel().1,
            cancel: cancel.clone(),
        });
        session.current_build = Some(0);
        session.status = BuildStatus::Running;
        let first = session.start_build_with_plan(plan.clone()).unwrap();
        let latest = session.start_build_with_plan(plan).unwrap();
        assert_ne!(first, latest);
        assert!(cancel.load(Ordering::Relaxed));
        assert!(!session.poll_build());
        assert!(session.job.as_ref().is_some_and(|job| job.id == 0));
        assert!(session.queued_build.as_ref().is_some_and(|(owner, _)| owner.id == latest));
        session.cancel_build();
        assert!(session.queued_build.is_none());
    }

    #[test]
    fn crash_drafts_survive_reopen_and_do_not_overwrite_external_changes() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let file = root.path().join("main.typ");
        let other = root.path().join("chapter.typ");
        fs::write(&file, "original").unwrap();
        fs::write(&other, "chapter").unwrap();
        let mut first = Session::with_recovery(storage.path().into());
        first.open_project(root.path()).unwrap();
        first.execute("file.insert", &json!({ "text": "unsaved " })).unwrap();
        first.open_file(&other).unwrap();
        first.execute("file.insert", &json!({ "text": "unsaved " })).unwrap();
        first.execute("recovery.checkpoint", &json!({})).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "original");
        assert!(Session::with_recovery(storage.path().into()).open_project(root.path()).is_err());
        drop(first); // No clean exit or checkpoint hook runs on drop.

        fs::write(&file, "external change").unwrap();
        let mut next = Session::with_recovery(storage.path().into());
        next.open_project(root.path()).unwrap();
        assert_eq!(next.pending_recovery_count(), 2);
        assert_eq!(next.active_document().unwrap().text, "external change");
        assert!(next.execute("file.insert", &json!({ "text": "do not replace pending text" })).is_err());
        next.execute("recovery.finish", &json!({})).unwrap(); // Later keeps drafts even on a normal quit.
        drop(next);
        let mut next = Session::with_recovery(storage.path().into());
        next.open_project(root.path()).unwrap();
        assert_eq!(next.execute("recovery.restore", &json!({})).unwrap()["conflicts"], 1);
        assert!(next.documents().iter().any(|doc| doc.dirty && doc.text == "unsaved original"));
        let main = next.open_file(&file).unwrap();
        assert!(matches!(next.save_active(), Err(EngineError::SourceChanged(_))));
        assert_eq!(fs::read_to_string(&file).unwrap(), "external change");
        next.execute("file.close", &json!({ "index": main, "discard": true })).unwrap();
        next.save_all().unwrap();
        assert_eq!(fs::read_to_string(&other).unwrap(), "unsaved chapter");
        drop(next);
        let mut reopened = Session::with_recovery(storage.path().into());
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 0);
    }

    #[test]
    fn completion_replaces_only_the_current_prefix_and_rejects_stale_choices() {
        let project = tempfile::tempdir().unwrap();
        let tex = project.path().join("main.tex");
        let typ = project.path().join("main.typ");
        fs::write(&tex, "Tiếng Việt \\begin{ite} % \\sec\n\\\\tex\n\\textbf").unwrap();
        fs::write(&typ, "Tiếng Việt #hea\n// #hea").unwrap();
        let mut session = Session::new();
        session.open_project_inner(project.path(), Some(&tex), false).unwrap();
        let cursor = "Tiếng Việt \\begin{ite".chars().count();
        assert_eq!(session.execute("editor.completions", &json!({ "cursor": cursor })).unwrap()["suggestions"], json!(["itemize"]));
        assert!(session.execute("editor.complete", &json!({ "cursor": cursor, "name": "item" })).is_err());
        let accepted = session.execute("editor.complete", &json!({ "cursor": cursor, "name": "itemize" })).unwrap();
        assert_eq!(accepted["cursor"], cursor + 4);
        let doc = session.active_document().unwrap();
        assert!(doc.dirty);
        assert_eq!(doc.text, "Tiếng Việt \\begin{itemize} % \\sec\n\\\\tex\n\\textbf");
        for (line, text) in doc.text.lines().enumerate() {
            let end = doc.text.lines().take(line).map(|line| line.chars().count() + 1).sum::<usize>() + text.chars().count();
            assert!(session.completions(end).is_empty());
        }
        session.open_file(typ).unwrap();
        let cursor = "Tiếng Việt #hea".chars().count();
        assert!(session.completions(cursor).iter().any(|suggestion| suggestion == "heading"));
        assert!(session.completions(cursor - 1).is_empty());
        assert!(session.completions(usize::MAX).is_empty());
        assert!(session.completions(session.active_document().unwrap().text.chars().count()).is_empty());
    }

    #[test]
    fn unicode_reference_completion_replaces_exact_prefix_in_both_languages() {
        // The caller's cursor is a Unicode scalar index, even when the
        // prefix and the bytes *before* it have different lengths.
        let cases = [
            ("main.tex", "ế \\cite{smith\u{a0}", "jo", "john2026", "}", "refs.bib", "@article{john2026, title={Paper}}\n"),
            ("main.tex", "Việt 😀 \\ref{", "đ", "đề:one", "}", "sections/other.tex", "\\label{đề:one}\n"),
            ("main.tex", "Tiếng Việt\n\\input{", "sections/đ", "sections/đề.tex", "}", "sections/đề.tex", "% content\n"),
            ("main.tex", "Tiếng Việt\n\\input{", "sections/đề c", "sections/đề cương.tex", "}", "sections/đề cương.tex", "% content\n"),
            ("main.tex", "Tiếng Việt\n\\includegraphics{", "figures/đề,", "figures/đề,ảnh.png", "}", "figures/đề,ảnh.png", "sample"),
            ("main.tex", "Tiếng Việt\n\\addbibresource{", "refs/đề c", "refs/đề cương.bib", "}", "refs/đề cương.bib", "@book{x, title={X}}\n"),
            (
                "main.tex",
                "Tiếng Việt\n\\bibliography{old.bib, ",
                "refs/đề c",
                "refs/đề cương.bib",
                ",next.bib}",
                "refs/đề cương.bib",
                "@book{x, title={X}}\n",
            ),
            ("main.tex", "ế \\cite{smith,\u{a0}", "jo", "john2026", ",next}", "refs.bib", "@article{john2026, title={Paper}}\n"),
            ("main.typ", "Việt 😀 @", "đ", "đề:one", " ", "other.typ", "= One <đề:one>\n"),
            ("main.typ", "Việt 😀 @", "de", "de\u{301}:one", ",", "refs.bib", "@book{de\u{301}:one, title={X}}\n"),
            ("main.typ", "Tiếng Việt\n#include \"", "chapters/đ", "chapters/đề.typ", "\"", "chapters/đề.typ", "= One\n"),
        ];
        for (main_name, before, prefix, name, delimiter, other_name, other_source) in cases {
            let root = tempfile::tempdir().unwrap();
            let main = root.path().join(main_name);
            let other = root.path().join(other_name);
            fs::create_dir_all(other.parent().unwrap()).unwrap();
            let suffix = format!("{delimiter}\nTiếp theo e\u{301} 😀\n");
            let source = format!("{before}{prefix}{suffix}");
            fs::write(&main, &source).unwrap();
            fs::write(&other, other_source).unwrap();

            let mut session = Session::new();
            session.open_project_inner(root.path(), Some(&main), false).unwrap();
            let cursor = before.chars().count() + prefix.chars().count();
            assert!(session.completions(cursor).iter().any(|candidate| candidate == name), "{source:?}");
            let revision = session.revision();

            for (invalid_cursor, invalid_name) in [(cursor, "not-a-current-suggestion"), (usize::MAX, name)] {
                assert!(session.execute("editor.complete", &json!({ "cursor": invalid_cursor, "name": invalid_name })).is_err());
                let doc = session.active_document().unwrap();
                assert_eq!(doc.text, source);
                assert_eq!(doc.original, source);
                assert!(!doc.dirty);
                assert_eq!(session.revision(), revision);
            }
            let accepted = session.execute("editor.complete", &json!({ "cursor": cursor, "name": name })).unwrap();
            assert_eq!(accepted["cursor"], before.chars().count() + name.chars().count());
            let doc = session.active_document().unwrap();
            assert_eq!(doc.text, format!("{before}{name}{suffix}"), "{source:?}");
            assert_eq!(doc.original, source);
            assert!(doc.dirty);
            assert_eq!(session.revision(), revision + 1);
            assert_eq!(fs::read_to_string(main).unwrap(), source);
            assert_eq!(fs::read_to_string(other).unwrap(), other_source);
        }
    }

    #[test]
    fn unicode_completion_rejects_a_cursor_inside_the_current_token() {
        let cases = [
            ("main.tex", "ế \\ref{", "đ", "ề:one}", "đề:one", "other.tex", "\\label{đề:one}\n"),
            ("main.tex", "ế \\input{", "sections", "/đề.tex}", "sections/đề.tex", "sections/đề.tex", "% sample\n"),
            ("main.tex", "ế \\input{", "sections/đề", " cương.tex}", "sections/đề cương.tex", "sections/đề cương.tex", "% sample\n"),
            ("main.tex", "ế \\includegraphics{", "figures/đề", ",ảnh.png}", "figures/đề,ảnh.png", "figures/đề,ảnh.png", "sample"),
            ("main.tex", "ế \\addbibresource{", "refs/đề", " cương.bib}", "refs/đề cương.bib", "refs/đề cương.bib", "@book{x, title={X}}\n"),
            ("main.tex", "ế \\addbibresource{", "refs/đề", ",cương.bib}", "refs/đề,cương.bib", "refs/đề,cương.bib", "@book{x, title={X}}\n"),
            (
                "main.tex",
                "ế \\bibliography{old.bib, ",
                "refs/đề",
                " cương.bib,next.bib}",
                "refs/đề cương.bib",
                "refs/đề cương.bib",
                "@book{x, title={X}}\n",
            ),
            ("main.typ", "ế @", "đ", "ề:one", "đề:one", "other.typ", "= One <đề:one>\n"),
            ("main.typ", "ế @", "de", "\u{301}:one", "de\u{301}:one", "refs.bib", "@book{de\u{301}:one, title={X}}\n"),
            ("main.tex", "ế \\", "sec", "ế{Title}", "section", "other.tex", "% sample\n"),
            ("main.tex", "ế \\", "sec", "\u{301}{Title}", "section", "other.tex", "% sample\n"),
            ("main.typ", "ế #", "hea", "đ[Title]", "heading", "other.typ", "= One\n"),
            ("main.typ", "ế #", "hea", "\u{301}[Title]", "heading", "other.typ", "= One\n"),
            ("main.typ", "ế #include \"", "chapters", "/đề.typ\"", "chapters/đề.typ", "chapters/đề.typ", "= One\n"),
        ];
        for (main_name, before, prefix, tail, name, other_name, other_source) in cases {
            let root = tempfile::tempdir().unwrap();
            let main = root.path().join(main_name);
            let other = root.path().join(other_name);
            fs::create_dir_all(other.parent().unwrap()).unwrap();
            let source = format!("{before}{prefix}{tail}\nKeep this line.\n");
            fs::write(&main, &source).unwrap();
            fs::write(&other, other_source).unwrap();
            let mut session = Session::new();
            session.open_project_inner(root.path(), Some(&main), false).unwrap();
            let revision = session.revision();
            let cursor = before.chars().count() + prefix.chars().count();
            assert!(session.completions(cursor).is_empty(), "{source:?}");
            assert!(session.execute("editor.complete", &json!({ "cursor": cursor, "name": name })).is_err());
            let doc = session.active_document().unwrap();
            assert_eq!(doc.text, source);
            assert_eq!(doc.original, source);
            assert!(!doc.dirty);
            assert_eq!(session.revision(), revision);
            assert_eq!(fs::read_to_string(main).unwrap(), source);
            assert_eq!(fs::read_to_string(other).unwrap(), other_source);
        }
    }

    #[test]
    fn file_paths_complete_for_input_images_bibliography_and_typst_include() {
        let project = tempfile::tempdir().unwrap();
        let main = project.path().join("main.tex");
        fs::write(&main, "\\input{sec").unwrap();
        fs::create_dir(project.path().join("sections")).unwrap();
        fs::write(project.path().join("sections/intro.tex"), "intro\n").unwrap();
        fs::write(project.path().join("figure.png"), [0x89, b'P', b'N', b'G']).unwrap();
        fs::write(project.path().join("references.bib"), "@book{x, title={X}}\n").unwrap();
        fs::write(project.path().join("main.typ"), "#include \"ch").unwrap();
        fs::create_dir(project.path().join("chapters")).unwrap();
        fs::write(project.path().join("chapters/ch1.typ"), "= One\n").unwrap();
        let mut session = Session::new();
        session.open_project_inner(project.path(), Some(&main), false).unwrap();
        let cursor = "\\input{sec".chars().count();
        assert!(session.completions(cursor).iter().any(|name| name == "sections/intro.tex"));
        session.execute("editor.complete", &json!({ "cursor": cursor, "name": "sections/intro.tex" })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "\\input{sections/intro.tex");

        session.active_document_mut().unwrap().text = "\\includegraphics{fi".into();
        let cursor = session.active_document().unwrap().text.chars().count();
        assert!(session.completions(cursor).iter().any(|name| name == "figure.png"));
        session.active_document_mut().unwrap().text = "\\addbibresource{re".into();
        let cursor = session.active_document().unwrap().text.chars().count();
        assert!(session.completions(cursor).iter().any(|name| name == "references.bib"));

        let typ = project.path().join("main.typ");
        session.open_file(&typ).unwrap();
        let cursor = "#include \"ch".chars().count();
        assert!(session.completions(cursor).iter().any(|name| name == "chapters/ch1.typ"));
    }

    #[test]
    fn project_defined_commands_complete_in_latex_and_typst() {
        let project = tempfile::tempdir().unwrap();
        let main = project.path().join("main.tex");
        fs::write(&main, "\\my").unwrap();
        fs::write(project.path().join("macros.tex"), "\\newcommand{\\myvec}[1]{\\mathbf{#1}}\n").unwrap();
        fs::write(project.path().join("main.typ"), "#no").unwrap();
        fs::write(project.path().join("macros.typ"), "#let note(body) = body\n").unwrap();
        let mut session = Session::new();
        session.open_project_inner(project.path(), Some(&main), false).unwrap();
        let suggestions = session.completions(3);
        assert!(suggestions.iter().any(|name| name == "myvec"), "{suggestions:?}");
        session.execute("editor.complete", &json!({ "cursor": 3, "name": "myvec" })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "\\myvec");

        let typ = project.path().join("main.typ");
        session.open_file(&typ).unwrap();
        session.active_document_mut().unwrap().text = "#no".into();
        let suggestions = session.completions(3);
        assert!(suggestions.iter().any(|name| name == "note"), "{suggestions:?}");
    }

    #[test]
    fn spell_dictionary_persists_an_ignored_word() {
        if std::process::Command::new("aspell").arg("--version").output().is_err() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let recovery = storage.path().join("state/recovery");
        fs::write(root.path().join("main.tex"), "Hello wrld.\n").unwrap();
        let mut session = Session::with_recovery(recovery.clone());
        session.open_project(root.path()).unwrap();
        assert_eq!(session.execute("spell.check", &json!({})).unwrap()["count"], 1);
        session.execute("spell.ignore", &json!({ "word": "wrld" })).unwrap();
        assert!(fs::read_to_string(storage.path().join("state/spell-ignore.txt")).unwrap().contains("wrld"));
        assert_eq!(session.execute("spell.check", &json!({})).unwrap()["count"], 0);
        drop(session);
        let mut reopened = Session::with_recovery(recovery);
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.execute("spell.check", &json!({})).unwrap()["count"], 0);
    }

    #[test]
    fn structured_bibliography_edit_updates_the_entry_in_place() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
        fs::write(
            root.path().join("references.bib"),
            "@article{smith2024,\n  author = {Smith, Ada},\n  title = {Old title},\n  year = {2024},\n  journal = {Old journal}\n}\n",
        )
        .unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let fields = json!({ "title": "New title", "year": "2025", "venue": "New journal" });
        session.execute("bib.update_entry", &json!({ "key": "smith2024", "fields": fields })).unwrap();
        let text = fs::read_to_string(root.path().join("references.bib")).unwrap();
        assert!(text.contains("title = {New title}"));
        assert!(text.contains("journal = {New journal}"));
        assert_eq!(session.bibliography().find("smith2024").unwrap().1.title(), Some("New title"));
    }

    #[test]
    fn bibliography_edit_preserves_unmodified_macro_expressions_and_comments() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "Hello").unwrap();
        let bib = root.path().join("references.bib");
        let original = "@string{jn = {Journal of Science}}\n@article{paper, title={Old}, journal=jn # { Series}, month=jan % keep me\n}\n";
        fs::write(&bib, original).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("bib.update_entry", &json!({ "key": "paper", "fields": { "title": "New", "venue": "jn Series", "year": "2026" } })).unwrap();
        let edited = fs::read_to_string(&bib).unwrap();
        assert!(edited.contains("title={New}"), "{edited}");
        assert!(edited.contains("journal=jn # { Series}"), "{edited}");
        assert!(edited.contains("month=jan,\n  year = {2026} % keep me"), "{edited}");
        assert!(pho_typeset_bib::parse(&edited).errors.is_empty(), "{edited}");
        assert!(session.execute("bib.update_entry", &json!({ "key": "paper", "fields": { "title": "Unbalanced {" } })).is_err());
        assert_eq!(fs::read_to_string(&bib).unwrap(), edited);
    }

    #[test]
    fn bibliography_edit_keeps_same_line_neighbors_and_dirty_open_buffers() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
        let bib_path = root.path().join("references.bib");
        fs::write(&bib_path, "@misc{a, title={A}} @misc{b, title={B}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("bib.update_entry", &json!({ "key": "a", "fields": { "title": "A2" } })).unwrap();
        let text = fs::read_to_string(&bib_path).unwrap();
        assert!(text.contains("@misc{a,") && text.contains("@misc{b, title={B}}"), "{text}");
        assert_eq!(session.bibliography().find("b").unwrap().1.title(), Some("B"));

        session.open_file(&bib_path).unwrap();
        let original = session.active_document().unwrap().text.clone();
        let before = format!("{original}% local note\n");
        session.apply_transaction(vec![BufferEdit { path: bib_path.clone(), before: original, after: before.clone() }]).unwrap();
        session.execute("bib.update_entry", &json!({ "key": "b", "fields": { "title": "B2" } })).unwrap();
        let dirty = session.active_document().unwrap().text.clone();
        assert!(dirty.contains("@misc{a,") && dirty.contains("@misc{b,") && dirty.contains("title={B2}"), "{dirty}");
        assert!(dirty.ends_with("% local note\n"));
        assert_eq!(fs::read_to_string(&bib_path).unwrap(), text, "the disk stays untouched until save");
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn transaction_resolves_a_noncanonical_equivalent_path_to_the_open_document() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
        let sub = root.path().join("sub");
        fs::create_dir(&sub).unwrap();
        let bib_path = root.path().join("references.bib");
        fs::write(&bib_path, "@misc{a, title={A}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&bib_path).unwrap();
        let canonical = bib_path.canonicalize().unwrap();
        // A different spelling that canonicalizes to the same open file, with a `..` component
        // that Rust's `Path` equality does not normalize away.
        let alias = sub.join("..").join("references.bib");
        assert_ne!(alias.as_os_str(), canonical.as_os_str());
        let original = session.active_document().unwrap().text.clone();
        let after = format!("{original}% alias edit\n");
        assert_eq!(session.apply_transaction(vec![BufferEdit { path: alias, before: original.clone(), after: after.clone() }]).unwrap(), 1);
        assert_eq!(session.active_document().unwrap().text, after);
        assert!(session.active_document().unwrap().dirty);
        session.undo_last_transaction().unwrap();
        assert_eq!(session.active_document().unwrap().text, original);

        let missing = sub.join("..").join("missing.bib");
        let error = session.apply_transaction(vec![BufferEdit { path: missing, before: String::new(), after: "x".into() }]).unwrap_err();
        assert!(error.to_string().contains("is not open"), "{error}");
    }

    #[test]
    fn adding_a_bibliography_entry_appends_and_refreshes_the_project_bib() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let entry = "@article{smith2024,\n  author = {Smith, Ada},\n  title = {A Test},\n  year = {2024}\n}\n";
        let value = session.execute("bib.add_entry", &json!({ "entry": entry, "key": "smith2024" })).unwrap();
        assert_eq!(value["relative"], "references.bib");
        assert!(fs::read_to_string(root.path().join("references.bib")).unwrap().contains("smith2024"));
        assert!(session.bibliography().citation_keys().contains(&"smith2024"));
        assert!(session.execute("bib.add_entry", &json!({ "entry": entry, "key": "smith2024" })).is_err());
    }

    #[test]
    fn adding_a_bibliography_entry_updates_an_open_buffer_without_touching_disk() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
        let bib = root.path().join("references.bib");
        fs::write(&bib, "@misc{existing, title = {Old}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&bib).unwrap();
        let entry = "@misc{newkey, title = {New}}";
        let value = session.execute("bib.add_entry", &json!({ "entry": entry, "key": "newkey" })).unwrap();
        assert_eq!(value["dirty"], true);
        let document = session.active_document().unwrap();
        assert!(document.dirty && document.text.contains("newkey"));
        assert!(!fs::read_to_string(&bib).unwrap().contains("newkey"));
        assert!(session.bibliography().citation_keys().contains(&"newkey"));
        assert!(session.execute("bib.add_entry", &json!({ "entry": entry, "key": "newkey" })).is_err());
    }

    #[test]
    fn spell_languages_lists_the_installed_dictionaries() {
        if std::process::Command::new("aspell").arg("--version").output().is_err() {
            return;
        }
        let mut session = Session::new();
        let value = session.execute("spell.languages", &json!({})).unwrap();
        assert!(value["languages"].as_array().is_some_and(|languages| !languages.is_empty()));
        assert!(value["default"].is_string() || value["default"].is_null());
    }

    #[test]
    fn spell_check_reports_a_misspelled_word_when_aspell_is_available() {
        if std::process::Command::new("aspell").arg("--version").output().is_err() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "Hello wrld.\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let result = session.execute("spell.check", &json!({})).unwrap();
        let issues = result["issues"].as_array().unwrap();
        let issue = issues.iter().find(|issue| issue["word"] == "wrld" && issue["start"] == 6 && issue["end"] == 10).unwrap().clone();
        let path = session.active_document().unwrap().path.clone();
        session
            .execute(
                "editor.replace_range",
                &json!({
                    "path": path,
                    "start": issue["start"],
                    "end": issue["end"],
                    "original": issue["word"],
                    "replacement": "world",
                }),
            )
            .unwrap();
        assert_eq!(session.active_document().unwrap().text, "Hello world.\n");
    }

    #[test]
    fn find_and_replace_use_literal_unicode_ranges_and_do_not_rescan_replacements() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.typ");
        let source = "🦀 [ế] [Ế] [ế]";
        fs::write(&path, source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let find = |session: &mut Session, cursor, backward| {
            session.execute("editor.find", &json!({"query": "[ế]", "cursor": cursor, "backward": backward})).unwrap()
        };
        assert_eq!(find(&mut session, 0, false), json!({"range": [2, 5], "count": 2}));
        assert_eq!(find(&mut session, 0, true)["range"], json!([10, 13]));
        assert_eq!(find(&mut session, 13, false)["range"], json!([2, 5]));
        assert!(session.execute("editor.replace_all", &json!({"query": "", "replacement": "x"})).is_err());
        assert!(session.execute("editor.replace", &json!({"query": "[ế]", "start": 6, "replacement": "x"})).is_err());
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(session.execute("editor.replace", &json!({"query": "[ế]", "start": 2, "replacement": ""})).unwrap()["cursor"], 2);
        let result = session.execute("editor.replace_all", &json!({"query": "[ế]", "replacement": "[ế][ế]"})).unwrap();
        assert_eq!(result["count"], 1);
        let doc = session.active_document().unwrap();
        assert!(doc.dirty);
        assert_eq!(doc.text, "🦀  [Ế] [ế][ế]");
        assert_eq!(fs::read_to_string(path).unwrap(), source);
    }

    #[test]
    fn project_search_prefers_unsaved_text_and_reports_matches_in_new_source_files() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.typ"), "é match match").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        fs::write(root.path().join("new.typ"), "intro\r\n🦀 match").unwrap();
        fs::write(root.path().join("broken.typ"), [0xff]).unwrap();
        fs::write(root.path().join("build.log"), "match").unwrap();
        session.active_document_mut().unwrap().text = "Việt match".into();
        session.mark_dirty(0);
        session.execute("project.search", &json!({"query": "match"})).unwrap();
        let job = session.search_job.as_ref().unwrap();
        let report = job.report.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(report.hits.len(), 2);
        assert_eq!(report.skipped, 1);
        assert_eq!((&*report.hits[0].file, report.hits[0].column), (Path::new("main.typ"), 6));
        let other = &report.hits[1];
        let result = session.execute("project.search.open", &json!({"file": other.file, "line": other.line, "column": other.column})).unwrap();
        assert_eq!(result["offset"], "intro\r\n🦀 ".chars().count());
        assert_eq!(session.active_document().unwrap().path.file_name().unwrap(), "new.typ");
        assert!(session.execute("project.search.open", &json!({"file": "../outside.typ", "line": 1, "column": 1})).is_err());
        session.execute("project.search", &json!({"query": "match"})).unwrap();
        session.execute("project.open", &json!({"path": root.path(), "discard": true})).unwrap();
        assert_eq!(session.execute("project.search.poll", &json!({})).unwrap(), json!({"running": false}));
    }

    #[test]
    fn project_search_literal_unicode_options_preserve_source_offsets() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        fs::write(&path, "disk only").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let prefix = "đề ĐỀ xđề đề_x đề\u{301} đề\r\n";
        let text = format!("{prefix}🦀 K k\r\ntext\\section{{A}} \\sectional [.*] .*");
        session.active_document_mut().unwrap().text = text;
        session.mark_dirty(0);
        let search = |session: &mut Session, params| {
            session.execute("project.search", &params).unwrap();
            session.search_job.as_ref().unwrap().report.recv_timeout(Duration::from_secs(5)).unwrap()
        };

        // Omitting both options preserves a case-sensitive substring search for existing callers.
        assert_eq!(search(&mut session, json!({"query":"đề"})).hits.len(), 5);
        assert_eq!(search(&mut session, json!({"query":"đề", "whole_word":true})).hits.len(), 2);
        let words = search(&mut session, json!({"query":"đề", "whole_word":true, "match_case":false}));
        assert_eq!(words.hits.len(), 3); // not the prefix, connector, or combining-mark continuations
        assert!(words.hits.iter().all(|hit| hit.line == 1));
        assert!(!words.limited);
        assert_eq!(words.skipped, 0);

        // Unicode simple folding: the Kelvin sign and ASCII k have different byte lengths.
        // The reported columns and the opened offset count chars in the original unsaved CRLF text.
        let folded = search(&mut session, json!({"query":"k", "match_case":false, "whole_word":true}));
        assert_eq!(folded.hits.iter().map(|hit| (hit.line, hit.column)).collect::<Vec<_>>(), [(2, 3), (2, 5)]);
        for hit in folded.hits {
            let opened = session.execute("project.search.open", &json!({"file":hit.file, "line":hit.line, "column":hit.column})).unwrap();
            assert_eq!(opened["offset"], prefix.chars().count() + hit.column - 1);
        }

        // A backslash itself delimits a TeX command even when attached to prose.
        let commands = search(&mut session, json!({"query":r"\section", "whole_word":true}));
        assert_eq!(commands.hits.len(), 1);
        assert_eq!((commands.hits[0].line, commands.hits[0].column), (3, 5));
        assert_eq!(search(&mut session, json!({"query":"[.*]", "match_case":false, "whole_word":true})).hits.len(), 1);
        assert_eq!(fs::read_to_string(&path).unwrap(), "disk only");
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn project_search_options_keep_limits_cancel_and_validate_types() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.typ"), "WORD ".repeat(550)).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        for params in [json!({"query":"word", "match_case":"false"}), json!({"query":"word", "whole_word":null})] {
            assert!(session.execute("project.search", &params).is_err());
        }
        let params = json!({"query":"word", "match_case":false, "whole_word":true});
        session.execute("project.search", &params).unwrap();
        let report = session.search_job.as_ref().unwrap().report.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(report.hits.len(), 500);
        assert!(report.limited);
        session.execute("project.search", &params).unwrap();
        session.execute("project.search.cancel", &json!({})).unwrap();
        assert_eq!(session.execute("project.search.poll", &json!({})).unwrap(), json!({"running":false}));
    }

    fn completed_find(session: &mut Session, params: Value) -> SearchReport {
        session.execute("project.search", &params).unwrap();
        session.search_job.as_ref().unwrap().report.recv_timeout(Duration::from_secs(8)).unwrap()
    }

    #[test]
    fn project_search_fp2_regex_is_read_only_line_scoped_and_opens_original_unicode_offsets() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.typ");
        fs::write(&path, "disk only").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let text = "🦀\r\nđ Kk đề\u{301}\r\nđề\n";
        session.active_document_mut().unwrap().text = text.into();
        session.mark_dirty(0);
        let revision = session.revision();
        let report = completed_find(&mut session, json!({"query":"k+|đề\\p{M}?","regex":true,"match_case":false}));
        assert_eq!(report.hits.iter().map(|h| (h.line, h.column)).collect::<Vec<_>>(), [(2, 3), (2, 6), (3, 1)]);
        for (hit, expected) in report.hits.iter().zip([5, 8, 13]) {
            let opened = session.execute("project.search.open", &json!({"file":hit.file,"line":hit.line,"column":hit.column})).unwrap();
            assert_eq!(opened["offset"], expected);
        }
        assert!(completed_find(&mut session, json!({"query":r"🦀\s+đ","regex":true})).hits.is_empty());
        let empty = completed_find(&mut session, json!({"query":"^|đề","regex":true}));
        assert!(empty.ignored_empty);
        assert_eq!(empty.hits.len(), 1); // leftmost empty alternative wins at the start of line 3.
        let only_empty = completed_find(&mut session, json!({"query":"$","regex":true}));
        assert!(only_empty.ignored_empty && only_empty.hits.is_empty() && !only_empty.limited);
        assert!(completed_find(&mut session, json!({"query":"[k+]"})).hits.is_empty());
        assert_eq!(session.revision(), revision);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(session.active_document().unwrap().text, text);
        assert_eq!(fs::read_to_string(path).unwrap(), "disk only");
    }

    #[test]
    fn project_search_fp2_invalid_expensive_partial_and_replaced_jobs_never_publish_stale_results() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.typ"), format!("first\nsecond\n{}", "x".repeat(32769))).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        for bad in [
            json!({"query":"", "regex":true}),
            json!({"query":"x\ny","regex":true}),
            json!({"query":"x".repeat(4097),"regex":true}),
            json!({"query":"x","regex":"true"}),
            json!({"query":"x","regex":true,"whole_word":true}),
        ] {
            session.execute("project.search", &json!({"query":"first","regex":true})).unwrap();
            assert!(session.execute("project.search", &bad).is_err());
            assert_eq!(session.execute("project.search.poll", &json!({})).unwrap(), json!({"running":false}));
        }
        let invalid = completed_find(&mut session, json!({"query":"[","regex":true}));
        assert_eq!(invalid.pattern_error, Some(PatternError::Invalid));
        let costly = completed_find(&mut session, json!({"query":"[a-z]{99999999}","regex":true}));
        assert_eq!(costly.pattern_error, Some(PatternError::TooLarge));
        for _ in 0..24 {
            session.execute("project.search", &json!({"query":"first","regex":true})).unwrap();
        }
        let new = completed_find(&mut session, json!({"query":"^second$","regex":true}));
        assert!(new.limited && new.work_limited);
        assert_eq!(new.hits.iter().map(|h| (h.line, h.column)).collect::<Vec<_>>(), [(2, 1)]);
        session.execute("project.search", &json!({"query":"first","regex":true})).unwrap();
        session.execute("project.search.cancel", &json!({})).unwrap();
        assert_eq!(session.execute("project.search.poll", &json!({})).unwrap(), json!({"running":false}));
        // Regex work limits do not truncate a long literal line.
        let literal = completed_find(&mut session, json!({"query":"second"}));
        assert!(!literal.limited && !literal.work_limited && literal.hits.len() == 1);
    }

    fn dispatched_result(session: &mut Session, query: &str) -> Value {
        session.execute("project.search", &json!({"query":query,"regex":true})).unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let response = session.execute("project.search.poll", &json!({})).unwrap();
            if response["running"] == false {
                let report = &response["report"];
                assert!(report.get("sources").is_none(), "content receipts never leave the engine");
                let mut hit = report["hits"][0].clone();
                assert!(hit.is_object());
                hit["generation"] = report["generation"].clone();
                return hit;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
    }

    #[test]
    fn project_search_fp2_stale_hit_does_not_activate_or_change_open_buffers() {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main.typ");
        let other = tmp.path().join("other.tex");
        fs::write(&main, b"main").unwrap();
        fs::write(&other, b"old result").unwrap();
        let mut session = Session::new();
        session.open_project_with_main(tmp.path(), Some(Path::new("main.typ"))).unwrap();
        let hit = dispatched_result(&mut session, "^old");
        let revision = session.revision();
        fs::write(&other, b"new bytes!").unwrap();
        assert!(matches!(session.execute("project.search.open", &hit), Err(EngineError::StaleSearchResult)));
        assert_eq!(session.active_document().unwrap().path, main);
        assert_eq!(session.documents().len(), 1);
        assert_eq!(session.revision(), revision);
        let i = session.open_file(&other).unwrap();
        let doc = session.document_mut(i).unwrap();
        doc.text = "draft old".into();
        doc.dirty = true;
        let valid = dispatched_result(&mut session, "draft");
        session.open_file(&main).unwrap();
        session.document_mut(i).unwrap().text = "draft changed".into();
        assert!(matches!(session.execute("project.search.open", &valid), Err(EngineError::StaleSearchResult)));
        assert_eq!(session.active_document().unwrap().path, main);
        assert_eq!(session.document(i).unwrap().text, "draft changed");
        assert!(session.document(i).unwrap().dirty);
        let current = dispatched_result(&mut session, "changed");
        assert!(matches!(session.execute("project.search.open", &valid), Err(EngineError::StaleSearchResult)));
        session.execute("project.search.open", &current).unwrap();
        assert_eq!(session.active_document().unwrap().text, "draft changed");
        assert_eq!(fs::read(&other).unwrap(), b"new bytes!");
        assert_eq!(session.revision(), revision);
    }

    #[cfg(unix)]
    #[test]
    fn project_search_fp2_click_after_root_or_file_substitution_keeps_active_document() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("project");
        fs::create_dir_all(root.join("part")).unwrap();
        fs::write(root.join("main.typ"), "main").unwrap();
        fs::write(root.join("part/other.tex"), "original").unwrap();
        let mut session = Session::new();
        session.open_project_with_main(&root, Some(Path::new("main.typ"))).unwrap();
        let hit = dispatched_result(&mut session, "original");
        let outside = tmp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("other.tex"), "replacement").unwrap();
        fs::rename(root.join("part"), root.join("held")).unwrap();
        symlink(&outside, root.join("part")).unwrap();
        assert!(matches!(session.execute("project.search.open", &hit), Err(EngineError::StaleSearchResult)));
        fs::rename(&root, tmp.path().join("held-project")).unwrap();
        fs::create_dir_all(root.join("part")).unwrap();
        fs::write(root.join("part/other.tex"), "replacement").unwrap();
        assert!(matches!(session.execute("project.search.open", &hit), Err(EngineError::StaleSearchResult)));
        let legacy = json!({"file":"part/other.tex","line":1,"column":1});
        assert!(matches!(session.execute("project.search.open", &legacy), Err(EngineError::StaleSearchResult)));
        assert_eq!(session.documents().len(), 1);
        assert_eq!(session.active_document().unwrap().text, "main");
        assert_eq!(fs::read_to_string(outside.join("other.tex")).unwrap(), "replacement");
    }

    #[test]
    fn project_search_fp2_refuses_aggregate_dirty_input_without_disk_fallback() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.typ");
        fs::write(&main, "original").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        for i in 0..9 {
            let path = root.path().join(format!("part{i}.txt"));
            fs::write(&path, b"disk only").unwrap();
            let index = session.open_file(path).unwrap();
            let doc = session.document_mut(index).unwrap();
            doc.text = "x".repeat(if i < 8 { pho_typeset_project::MAX_FILE_BYTES as usize } else { 1 });
            doc.dirty = true;
        }
        let result = session.execute("project.search", &json!({"query":"disk","regex":true}));
        assert!(matches!(result, Err(EngineError::ProjectSearchBufferLimit)));
        assert!(session.search_worker.is_none() && session.search_job.is_none());
        assert_eq!(session.documents().iter().filter(|doc| doc.dirty).count(), 9);
        assert_eq!(fs::read_to_string(main).unwrap(), "original");
        for i in 0..9 {
            assert_eq!(fs::read(root.path().join(format!("part{i}.txt"))).unwrap(), b"disk only");
        }
    }

    #[test]
    fn project_search_fp2_switching_projects_discards_old_results() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        fs::write(a.path().join("main.typ"), "project A").unwrap();
        fs::write(b.path().join("main.typ"), "project B").unwrap();
        let mut session = Session::new();
        session.open_project(a.path()).unwrap();
        session.execute("project.search", &json!({"query": "A$", "regex": true})).unwrap();
        session.open_project(b.path()).unwrap();
        assert_eq!(session.execute("project.search.poll", &json!({})).unwrap(), json!({"running":false}));
        let report = completed_find(&mut session, json!({"query":"B$","regex":true}));
        assert_eq!(report.hits.len(), 1);
        assert_eq!(report.hits[0].preview, "project B");
    }

    #[test]
    fn project_search_fp2_caps_nonempty_hits_and_charges_empty_match_work() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        fs::write(&path, "x\n".repeat(501)).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let report = completed_find(&mut session, json!({"query":"^[x]","regex":true}));
        assert_eq!(report.hits.len(), 500);
        assert!(report.limited && !report.work_limited);
        fs::write(&path, "a".repeat(32000)).unwrap();
        let report = completed_find(&mut session, json!({"query":"x*","regex":true}));
        assert!(report.ignored_empty && report.hits.is_empty() && report.work_limited && report.limited);
    }

    #[test]
    fn explaining_a_problem_offers_a_bounded_rename_and_uses_the_live_buffer() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\sectoin{Intro}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let mut diagnostic = Diagnostic::error("Undefined control sequence.");
        diagnostic.file = Some("main.tex".into());
        diagnostic.line = Some(1);
        diagnostic.context = Some("\\sectoin{Intro}".into());
        diagnostic.source = pho_typeset_log::Source::Latex;
        session.diagnostics = vec![diagnostic];

        let help = session.execute("diagnostic.explain", &json!({ "index": 0 })).unwrap();
        assert_eq!(help["suggestion"]["before"], "sectoin");
        assert_eq!(help["suggestion"]["after"], "section");
        assert_eq!(help["suggestion"]["start"], 1);
        session.execute("editor.replace", &json!({ "query": "sectoin", "start": 1, "replacement": "section" })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "\\section{Intro}\n");
        assert!(session.active_document().unwrap().dirty);

        let help = session.execute("diagnostic.explain", &json!({ "index": 0 })).unwrap();
        assert!(help["suggestion"].is_null());
    }

    #[test]
    fn ai_preview_shows_the_bounded_request_and_no_absolute_path() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\sectoin{Intro}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let mut diagnostic = Diagnostic::error("Undefined control sequence.");
        diagnostic.file = Some("main.tex".into());
        diagnostic.line = Some(1);
        diagnostic.context = Some("\\sectoin{Intro}".into());
        session.diagnostics = vec![diagnostic];
        let preview = session.execute("diagnostic.ai.preview", &json!({ "index": 0 })).unwrap();
        assert_eq!(preview["model"], "claude-opus-5-5");
        let content = preview["content"].as_str().unwrap();
        assert!(content.contains("File: main.tex"));
        assert!(content.contains("sectoin"));
        assert!(!content.contains(root.path().to_str().unwrap()));
        assert!(!content.contains("settings"));
    }

    #[test]
    fn rewrite_checks_protected_tokens_and_applies_only_an_unchanged_selection() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        let original = "We use 3.5 kg in \\cite{smith}.\n";
        fs::write(&path, original).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let end = original.chars().count();
        let preview = session.execute("editor.rewrite.preview", &json!({ "start": 0, "end": end, "action": "grammar" })).unwrap();
        assert_eq!(preview["original"], original);
        let content = preview["content"].as_str().unwrap();
        assert!(content.contains("3.5"));
        assert!(content.contains("\\cite{smith}"));
        let good = "At 3.5 kg, we cite \\cite{smith}.\n";
        let check = session
            .execute("editor.rewrite.check", &json!({ "start": 0, "end": end, "original": original, "replacement": good, "action": "grammar" }))
            .unwrap();
        assert!(check["violations"].as_array().unwrap().is_empty());
        let bad = "At 3 kg, we cite \\cite{smith}.\n";
        let check = session
            .execute("editor.rewrite.check", &json!({ "start": 0, "end": end, "original": original, "replacement": bad, "action": "grammar" }))
            .unwrap();
        assert!(!check["violations"].as_array().unwrap().is_empty());
        assert!(
            session
                .execute("editor.rewrite.apply", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": bad }))
                .is_err()
        );
        let applied = session
            .execute("editor.rewrite.apply", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": good }))
            .unwrap();
        assert_eq!(session.active_document().unwrap().text, good);
        assert_eq!(applied["cursor"], good.chars().count());
        assert!(session.active_document().unwrap().dirty);
        assert!(
            session
                .execute("editor.replace_range", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": good }))
                .is_err()
        );
    }

    #[test]
    fn rewrite_starred_math_preview_check_and_apply_share_the_deterministic_guard() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        let a = r"\begin{align*} x=y \end{align*}";
        let b = r"\begin{gather*} p=q \end{gather*}";
        let original = format!("Résumé. {a} We explain {b} in \\cite{{ref}}.\n");
        fs::write(&path, &original).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let end = original.chars().count();
        let revision = session.revision();
        let preview = session.execute("editor.rewrite.preview", &json!({ "start": 0, "end": end, "action": "grammar" })).unwrap();
        assert_eq!(preview["original"], original);
        let protected = preview["content"].as_str().unwrap().rsplit_once("Protected tokens: ").unwrap().1;
        assert!(protected.contains(a) && protected.contains(b));
        // Partial selected markers stop before any AI request or application.
        let partial_end = original.find(r"\end{align*}").unwrap();
        assert!(
            session
                .execute("editor.rewrite.preview", &json!({ "start": 0, "end": original[..partial_end].chars().count(), "action": "grammar" }))
                .is_err()
        );
        let partial_start = original.find(r"\end{align*}").unwrap();
        assert!(
            session
                .execute("editor.rewrite.preview", &json!({ "start": original[..partial_start].chars().count(), "end": end, "action": "grammar" }))
                .is_err()
        );
        let bad = [
            original.replace("x=y", "x=z"),
            original.replace(a, ""),
            original.replace("align*", "align"),
            format!("Résumé. {b} We explain {a} in \\cite{{ref}}.\n"),
            original.replace(r"\end{align*}", r"\end{align}"),
            original.replace(r"\end{align*}", ""),
            original.replace(a, &format!(r"\verb|{a}|")),
            original.replace(a, &format!(r"\verb*+{a}+")),
            original.replace(a, &format!("\\begin{{verbatim}}\n{a}\n\\end{{verbatim}}")),
            original.replace(a, &format!("\\begin{{lstlisting}}\n{a}\n\\end{{lstlisting}}")),
            format!("{original}{}", "x".repeat(MAX_RANGE_REPLACEMENT_CHARS + 1)),
        ];
        for replacement in &bad {
            let check = session.execute(
                "editor.rewrite.check",
                &json!({ "start": 0, "end": end, "original": original, "replacement": replacement, "action": "grammar" }),
            );
            assert!(check.is_err() || !check.unwrap()["violations"].as_array().unwrap().is_empty(), "{replacement}");
            assert!(
                session
                    .execute(
                        "editor.rewrite.apply",
                        &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": replacement })
                    )
                    .is_err(),
                "{replacement}"
            );
            assert_eq!(session.active_document().unwrap().text, original);
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(session.revision(), revision);
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
        let at_existing_cap = format!("{original}{}", "x".repeat(MAX_RANGE_REPLACEMENT_CHARS - end));
        let check = session
            .execute("editor.rewrite.check", &json!({ "start": 0, "end": end, "original": original, "replacement": at_existing_cap }))
            .unwrap();
        assert!(check["violations"].as_array().unwrap().is_empty());
        let good = format!("Résumé concis: {a} and {b}. See \\cite{{ref}}.\n");
        let check = session
            .execute("editor.rewrite.check", &json!({ "start": 0, "end": end, "original": original, "replacement": good, "action": "grammar" }))
            .unwrap();
        assert!(check["violations"].as_array().unwrap().is_empty());
        let applied = session
            .execute("editor.rewrite.apply", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": good }))
            .unwrap();
        assert_eq!(applied["cursor"], good.chars().count());
        assert_eq!(session.active_document().unwrap().text, good);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert!(
            session
                .execute("editor.rewrite.apply", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": good }))
                .is_err()
        );
    }

    #[test]
    fn rewrite_hidden_math_environment_markers_cannot_pass_check_or_apply() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        let original = "% $\n\\begin{align*} % $\nx=y\n% $\n\\end{align*}\n% $";
        fs::write(&path, original).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let end = original.chars().count();
        let revision = session.revision();
        assert!(session.execute("editor.rewrite.preview", &json!({ "start": 0, "end": end, "action": "grammar" })).is_err());

        // This is the exact old bypass: both fake dollar tokens are byte-for-byte
        // unchanged, but the real math's x=y is changed in between them.
        let replacement = original.replace("x=y", "x=z");
        assert!(
            session.execute("editor.rewrite.check", &json!({ "start": 0, "end": end, "original": original, "replacement": replacement })).is_err()
        );
        assert!(
            session
                .execute("editor.rewrite.apply", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": replacement }))
                .is_err()
        );
        assert_eq!(session.active_document().unwrap().text, original);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(session.revision(), revision);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn rewrite_inert_bare_marker_examples_remain_ordinary_prose() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        let original = "Use \\verb|\\end| to close an environment with $x$.\n% type \\end here\nProse.\n";
        let good = "Close an environment with \\verb|\\end| and $x$.\n% type \\end here\nConcise prose.\n";
        fs::write(&path, original).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let end = original.chars().count();
        let revision = session.revision();
        let preview = session.execute("editor.rewrite.preview", &json!({ "start": 0, "end": end, "action": "grammar" })).unwrap();
        assert!(preview["content"].as_str().unwrap().rsplit_once("Protected tokens: ").unwrap().1.contains("$x$"));
        // A literal percent inside \verb cannot comment out the active bare
        // marker after the closing delimiter.
        let bad = "Use \\verb|%| \\end with $x$.\n% type \\end here\nProse.\n";
        assert!(session.execute("editor.rewrite.check", &json!({ "start": 0, "end": end, "original": original, "replacement": bad })).is_err());
        assert!(
            session
                .execute("editor.rewrite.apply", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": bad }))
                .is_err()
        );
        assert_eq!(session.active_document().unwrap().text, original);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(session.revision(), revision);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);

        let check = session.execute("editor.rewrite.check", &json!({ "start": 0, "end": end, "original": original, "replacement": good })).unwrap();
        assert!(check["violations"].as_array().unwrap().is_empty());
        session.execute("editor.rewrite.apply", &json!({ "path": path, "start": 0, "end": end, "original": original, "replacement": good })).unwrap();
        assert_eq!(session.active_document().unwrap().text, good);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn reference_discovery_previews_urls_and_validates_input() {
        let mut session = Session::new();
        let preview = session.execute("bib.discover.preview", &json!({ "source": "openalex", "query": "graph neural networks" })).unwrap();
        assert_eq!(preview["url"], "https://api.openalex.org/works?search=graph%20neural%20networks&per-page=5");
        let doi = session.execute("bib.discover.preview", &json!({ "source": "openalex", "query": "10.1000/xyz" })).unwrap();
        assert_eq!(doi["url"], "https://api.openalex.org/works/https://doi.org/10.1000/xyz");
        let arxiv = session.execute("bib.discover.preview", &json!({ "source": "arxiv", "query": "arXiv:2401.12345" })).unwrap();
        assert_eq!(arxiv["url"], "https://export.arxiv.org/api/query?id_list=2401.12345&max_results=5");
        assert!(session.execute("bib.discover.preview", &json!({ "source": "unknown", "query": "x" })).is_err());
        assert!(session.execute("bib.discover.preview", &json!({ "source": "dblp", "query": "  " })).is_err());
    }

    #[test]
    fn ai_agent_previews_only_selected_source_files() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\begin{document}\nAlpha old.\n\\end{document}\n").unwrap();
        fs::create_dir(root.path().join("sections")).unwrap();
        fs::write(root.path().join("sections/method.tex"), "Beta old.\n").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let listed = session.execute("ai.agent.files", &json!({})).unwrap();
        let relatives: Vec<&str> = listed["files"].as_array().unwrap().iter().filter_map(|file| file["relative"].as_str()).collect();
        assert_eq!(relatives, ["main.tex", "sections/method.tex"]);
        let preview = session.execute("ai.agent.preview", &json!({ "prompt": "Replace old", "files": ["sections/method.tex"] })).unwrap();
        let content = preview["content"].as_str().unwrap();
        assert!(content.contains("Replace old"));
        assert!(content.contains("Beta old."));
        assert!(!content.contains("Alpha old."));
        assert!(session.execute("ai.agent.preview", &json!({ "prompt": "x", "files": ["pho-typeset.toml"] })).is_err());
        assert!(session.execute("ai.agent.preview", &json!({ "prompt": "x", "files": [] })).is_err());
        assert!(session.execute("ai.agent.preview", &json!({ "prompt": "  ", "files": ["main.tex"] })).is_err());
    }

    #[test]
    fn ai_agent_polls_validated_edits_and_rejects_unselected_files() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "Alpha old.\n").unwrap();
        fs::write(root.path().join("other.tex"), "Other old.\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let reply = r#"{"summary":"Replace","edits":[{"file":"main.tex","old":"Alpha old","new":"Alpha new","reason":"clearer"}]}"#;
        session.ai_fake = Some(ai_grant::FakeTransport {
            env: Some(("ANTHROPIC_API_KEY", "synthetic-key".into())),
            stored: Ok(None),
            sent: Arc::new(Mutex::new(Vec::new())),
            answer: reply.into(),
            keychain_reads: std::cell::Cell::new(0),
            capture_attempts: std::cell::Cell::new(0),
        });
        let preview = session.execute("ai.agent.preview", &json!({"prompt":"replace","files":["main.tex"]})).unwrap();
        session.execute("ai.agent.run", &json!({"prompt":"replace","files":["main.tex"],"grant":preview["grant"]})).unwrap();
        let polled = session.execute("ai.agent.poll", &json!({})).unwrap();
        assert_eq!(polled["running"], false);
        assert_eq!(polled["summary"], "Replace");
        assert_eq!(polled["edits"][0]["file"], "main.tex");
        assert!(polled["edits"][0]["diff"].as_str().unwrap().contains("Alpha new"));

        let bad = r#"{"summary":"Escape","edits":[{"file":"other.tex","old":"Other old","new":"x"}]}"#;
        session.ai_fake.as_mut().unwrap().answer = bad.into();
        let preview = session.execute("ai.agent.preview", &json!({"prompt":"replace","files":["main.tex"]})).unwrap();
        session.execute("ai.agent.run", &json!({"prompt":"replace","files":["main.tex"],"grant":preview["grant"]})).unwrap();
        let polled = session.execute("ai.agent.poll", &json!({})).unwrap();
        assert!(polled["error"].as_str().unwrap().contains("not selected"));
    }

    #[test]
    fn ai_agent_applies_multiple_files_as_one_undoable_transaction() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let section = root.path().join("section.tex");
        fs::write(&main, "Alpha old.\n").unwrap();
        fs::write(&section, "Beta old.\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let edits = json!([
            { "file": "main.tex", "old": "Alpha old", "new": "Alpha new" },
            { "file": "section.tex", "old": "Beta old", "new": "Beta new" }
        ]);
        assert!(session.execute("ai.agent.apply", &json!({ "edits": edits })).is_err());
        assert_eq!(session.documents().len(), 1);
        session.ai_fake = Some(ai_grant::FakeTransport {
            env: Some(("ANTHROPIC_API_KEY", "synthetic-key".into())),
            stored: Ok(None),
            sent: Arc::new(Mutex::new(Vec::new())),
            answer: json!({"summary":"Two edits","edits":edits}).to_string(),
            keychain_reads: std::cell::Cell::new(0),
            capture_attempts: std::cell::Cell::new(0),
        });
        let preview = session.execute("ai.agent.preview", &json!({"prompt":"replace","files":["main.tex","section.tex"]})).unwrap();
        session.execute("ai.agent.run", &json!({"prompt":"replace","files":["main.tex","section.tex"],"grant":preview["grant"]})).unwrap();
        let proposal = session.execute("ai.agent.poll", &json!({})).unwrap();
        let applied = session.execute("ai.agent.apply", &json!({"proposal":proposal["proposal"],"ids":[0,1]})).unwrap();
        assert_eq!(applied["applied"], 2);
        assert_eq!(session.active_index(), Some(0));
        let texts = |session: &Session| -> Vec<String> { session.documents().iter().map(|document| document.text.clone()).collect() };
        assert_eq!(texts(&session), ["Alpha new.\n", "Beta new.\n"]);
        assert!(session.documents().iter().all(|document| document.dirty));
        assert_eq!(fs::read_to_string(&main).unwrap(), "Alpha old.\n");
        assert_eq!(fs::read_to_string(&section).unwrap(), "Beta old.\n");
        assert!(session.execute("edit.undo_transaction", &json!({})).is_err());
        session.execute("edit.undo_transaction", &json!({"agentReceipt":applied["undo"]})).unwrap();
        assert_eq!(texts(&session), ["Alpha old.\n"]);
        assert!(!session.documents()[0].dirty);
        assert_eq!(fs::read_to_string(&section).unwrap(), "Beta old.\n");
        assert_eq!(fs::read_to_string(&main).unwrap(), "Alpha old.\n");
        assert!(session.execute("ai.agent.apply", &json!({ "edits": [{"file":"main.tex","old":"Missing","new":"x"}] })).is_err());
        assert!(session.execute("ai.agent.apply", &json!({ "edits": [{"file":"pho-typeset.toml","old":"x","new":"y"}] })).is_err());
        assert!(session.execute("ai.agent.apply", &json!({ "edits": [{"file":"../escape.tex","old":"x","new":"y"}] })).is_err());
        assert!(session.execute("ai.agent.apply", &json!({ "edits": [] })).is_err());
    }

    #[test]
    fn ai_settings_switch_providers_and_refuse_insecure_remote_http() {
        let mut session = Session::new();
        session.ai_fake = Some(ai_grant::FakeTransport {
            env: None,
            stored: Ok(None),
            sent: Arc::new(Mutex::new(Vec::new())),
            answer: String::new(),
            keychain_reads: std::cell::Cell::new(0),
            capture_attempts: std::cell::Cell::new(0),
        });
        let settings = session.execute("ai.settings", &json!({})).unwrap();
        assert_eq!(settings["providers"].as_array().unwrap().len(), 4);
        assert_eq!(settings["provider"], "anthropic");
        let local = session
            .execute("ai.configure", &json!({ "provider": "compatible", "model": "llama3.2", "baseUrl": "http://localhost:11434/v1" }))
            .unwrap();
        assert_eq!(local["provider"], "compatible");
        assert_eq!(local["baseUrl"], "http://localhost:11434/v1");
        assert!(
            session.execute("ai.configure", &json!({ "provider": "compatible", "model": "llama3.2", "baseUrl": "http://example.com/v1" })).is_err()
        );
        assert!(session.execute("ai.key.remember", &json!({})).is_err());
        assert!(session.execute("ai.key.remember", &json!({ "provider": "unknown" })).is_err());
        assert!(session.execute("ai.key.forget", &json!({ "provider": "unknown" })).is_err());
        let openai = session.execute("ai.configure", &json!({ "provider": "openai", "model": "", "baseUrl": "" })).unwrap();
        assert_eq!(openai["model"], "gpt-5.2");
    }

    #[test]
    fn scanners_never_return_out_of_bounds_ranges_on_random_documents() {
        const TOKENS: [&str; 16] = [
            "\\section{",
            "\\subsection*{A \\textbf{b}",
            "}",
            "text ",
            "$x & y$ ",
            "% comment\n",
            "\\begin{tabular}{ll}\n",
            "\\end{tabular}\n",
            "a & b \\\\ ",
            "\\toprule ",
            "\\cite{one, two} ",
            "\\ref{fig:x} ",
            "\\includegraphics[width=2cm]{a_b.png} ",
            "the the ",
            "\\begin{equation} ",
            "\\end{equation} ",
        ];
        let mut seed = 0x2545f4914f6cdd1d_u64;
        for _ in 0..200 {
            let mut text = String::new();
            for _ in 0..80 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                text.push_str(TOKENS[(seed as usize) % TOKENS.len()]);
            }
            let len = text.len();
            for heading in headings::scan(&text) {
                assert!(heading.start <= heading.end && heading.end <= len, "{heading:?}");
                assert!(text.is_char_boundary(heading.start) && text.is_char_boundary(heading.end));
            }
            for table in tables::scan(&text) {
                assert!(table.start <= table.end && table.end <= len);
                for cell in table.cells {
                    assert!(cell.start <= cell.end && cell.end <= len);
                    assert!(text.is_char_boundary(cell.start) && text.is_char_boundary(cell.end));
                }
            }
            let _ = preflight::findings(&text);
            let _ = preflight::doubled_words(&text);
        }
    }

    #[test]
    fn structured_edits_keep_scanned_ranges_valid_across_many_titles() {
        let root = tempfile::tempdir().unwrap();
        let mut source = String::from("\\documentclass{article}\n");
        for index in 0..20 {
            source.push_str(&format!("\\section{{Start {index}}}\nText {index}\n"));
        }
        std::fs::write(root.path().join("main.tex"), &source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let mut seed = 0x9e3779b97f4a7c15_u64;
        for round in 0..60 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let headings = session.execute("headings.list", &json!({})).unwrap()["headings"].as_array().unwrap().clone();
            let heading = &headings[(seed as usize) % headings.len()];
            let title = format!("Round {round} \\textbf{{{}}}", seed % 97);
            let (start, end) = (heading["start"].as_u64().unwrap(), heading["end"].as_u64().unwrap());
            let original = heading["title"].as_str().unwrap().to_owned();
            session.execute("headings.rename", &json!({"start":start, "end":end, "original":original, "title":title})).unwrap();
            let text = session.active_document().unwrap().text.clone();
            // Every heading still points at its own title after the edit shifted later bytes.
            for entry in session.execute("headings.list", &json!({})).unwrap()["headings"].as_array().unwrap() {
                let (start, end) = (entry["start"].as_u64().unwrap() as usize, entry["end"].as_u64().unwrap() as usize);
                assert_eq!(text.get(start..end), Some(entry["title"].as_str().unwrap()), "round {round}");
            }
        }
        assert_eq!(session.active_document().unwrap().text.matches("\\section{").count(), 20);
    }

    #[test]
    fn zip_import_writes_a_fresh_project_and_refuses_an_existing_folder() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        std::fs::create_dir_all(source.join("sections")).unwrap();
        std::fs::write(source.join("main.tex"), "main\n").unwrap();
        std::fs::write(source.join("sections/one.tex"), "one\n").unwrap();
        let zip = root.path().join("paper.zip");
        crate::archive::write_zip(
            &zip,
            &source,
            &[("main.tex".into(), source.join("main.tex")), ("sections/one.tex".into(), source.join("sections/one.tex"))],
        )
        .unwrap();
        let dest = root.path().join("imported");
        let mut session = Session::new();
        let value = session.execute("project.import_zip", &json!({"zip": zip, "dest": dest})).unwrap();
        assert_eq!(value["files"], 2);
        assert_eq!(std::fs::read_to_string(dest.join("sections/one.tex")).unwrap(), "one\n");
        assert!(session.execute("project.import_zip", &json!({"zip": zip, "dest": dest})).is_err());
    }

    #[test]
    fn table_cell_edit_changes_only_that_cell() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\begin{tabular}{ll}\n\\toprule\nName & A \\& B \\\\\n$x & y$ & 50\\% \\\\\n\\bottomrule\n\\end{tabular}\n";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let tables = session.execute("tables.cells", &json!({})).unwrap()["tables"].as_array().unwrap().clone();
        let cells = tables[0]["cells"].as_array().unwrap().clone();
        assert_eq!(cells.len(), 4);
        let cell = cells.iter().find(|cell| cell["text"] == "Name").unwrap();
        let (start, end) = (cell["start"].as_u64().unwrap(), cell["end"].as_u64().unwrap());
        session.execute("tables.set_cell", &json!({"start":start, "end":end, "original":"Name", "text":"Title \\textbf{x}"})).unwrap();
        let edited = session.active_document().unwrap().text.clone();
        assert_eq!(edited, source.replacen("Name", "Title \\textbf{x}", 1));
        assert!(edited.contains("A \\& B") && edited.contains("$x & y$"));
        assert!(session.execute("tables.set_cell", &json!({"start":start, "end":end, "original":"Name", "text":"X"})).is_err());
        assert!(session.execute("tables.set_cell", &json!({"start":start, "end":end, "original":"Title \\textbf{x}", "text":"a & b"})).is_err());
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
    }

    #[test]
    fn table_rows_insert_and_delete_with_one_undo() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\begin{tabular}{ll}\n\\toprule\nName & A \\\\\n$x & y$ & 50\\% \\\\\n\\bottomrule\n\\end{tabular}\n";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let start = cells.iter().find(|cell| cell["text"] == "Name").unwrap()["start"].as_u64().unwrap();
        session.execute("tables.insert_row", &json!({ "start": start })).unwrap();
        assert_eq!(session.active_document().unwrap().text, source.replacen("Name & A \\\\\n", "Name & A \\\\\n &  \\\\\n", 1));
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
        session.execute("tables.delete_row", &json!({ "start": start })).unwrap();
        assert_eq!(session.active_document().unwrap().text, source.replacen("Name & A \\\\\n", "", 1));
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
    }

    #[test]
    fn table_row_delete_boundary_engine_transaction_preserves_closer_and_undo() {
        for newline in ["\n", "\r\n"] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("main.tex");
            let prefix = format!("Đầu 🦀{newline}\\begin{{tabular}}{{ll}}{newline}Tên & A \\\\{newline}");
            let suffix = format!("\\end{{tabular}}{newline}\\section{{Keep}}{newline}Unchanged");
            let source = format!("{prefix}Cuối & đích{suffix}");
            fs::write(&path, &source).unwrap();
            let mut session = Session::new();
            session.open_project(root.path()).unwrap();
            let value = session.execute("tables.cells", &json!({})).unwrap();
            let cells = value["tables"][0]["cells"].as_array().unwrap();
            let start = cells.iter().find(|cell| cell["text"] == "Cuối").unwrap()["start"].as_u64().unwrap();
            session.execute("tables.delete_row", &json!({"start":start})).unwrap();
            assert_eq!(session.active_document().unwrap().text, format!("{prefix}{suffix}"));
            assert!(session.active_document().unwrap().dirty);
            assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
            session.execute("edit.undo_transaction", &json!({})).unwrap();
            assert_eq!(session.active_document().unwrap().text, source);
            assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
        }
    }

    #[test]
    fn table_row_delete_boundary_engine_rejection_leaves_buffer_disk_and_revision_untouched() {
        for body in ["A & B \\\\ C & D \\\\\n", "A & B \\\\\nC & D \\\\[2pt"] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("main.tex");
            let source = format!("\\begin{{tabular}}{{ll}}\n{body}\\end{{tabular}}\n] KEEP");
            fs::write(&path, &source).unwrap();
            let mut session = Session::new();
            session.open_project(root.path()).unwrap();
            let start = source.find("C & D").unwrap();
            let revision = session.revision();
            let result = session.execute("tables.delete_row", &json!({"start":start}));
            assert!(matches!(result, Err(EngineError::BadParams { .. })), "{source:?}");
            assert_eq!(session.revision(), revision);
            let document = session.active_document().unwrap();
            assert_eq!(document.text, source);
            assert!(!document.dirty);
            assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
        }
    }

    #[test]
    fn table_row_delete_boundary_engine_rejects_partial_header_without_mutation() {
        for header in [
            "\\begin{tabular}{\nll}\n",
            "\\begin{tabular}{l% }\nl}\n",
            "\\begin{tabular}{l\\}\nl}\n",
            "\\begin{tabular}{ll}Inline & data \\\\\n",
            "\\begin{tabular}\n",
        ] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("main.tex");
            let source = format!("{header}A & B \\\\\nC & D \\\\\n\\end{{tabular}}\nAFTER");
            fs::write(&path, &source).unwrap();
            let mut session = Session::new();
            session.open_project(root.path()).unwrap();
            let listed = session.execute("tables.cells", &json!({})).unwrap();
            let cells = listed["tables"][0]["cells"].as_array().unwrap();
            let first = cells[0]["start"].as_u64().unwrap();
            let c = cells.iter().find(|cell| cell["text"] == "C").unwrap()["start"].as_u64().unwrap();
            let revision = session.revision();
            for start in [first, c] {
                for cmd in ["tables.delete_row", "tables.insert_row"] {
                    assert!(matches!(session.execute(cmd, &json!({"start":start})), Err(EngineError::BadParams { .. })), "{source:?}");
                    assert_eq!(session.revision(), revision);
                    let document = session.active_document().unwrap();
                    assert_eq!(document.text, source);
                    assert!(!document.dirty);
                    assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
                }
            }
        }
    }

    #[test]
    fn table_columns_insert_and_delete_with_one_undo() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\begin{tabular}{ll}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let a = cells.iter().find(|cell| cell["text"] == "A").unwrap()["start"].as_u64().unwrap();
        let b = cells.iter().find(|cell| cell["text"] == "B").unwrap()["start"].as_u64().unwrap();
        session.execute("tables.insert_column", &json!({ "start": a })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "\\begin{tabular}{lll}\nA &  & B \\\\\nC &  & D \\\\\n\\end{tabular}\n");
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
        session.execute("tables.delete_column", &json!({ "start": b })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "\\begin{tabular}{l}\nA \\\\\nC \\\\\n\\end{tabular}\n");
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
    }

    #[test]
    fn table_alignment_and_rules_convert_with_one_undo() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\begin{tabular}{ll}\nA & B \\\\\nC & D \\\\\n\\end{tabular}\n";
        fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let start = cells.iter().find(|cell| cell["text"] == "A").unwrap()["start"].as_u64().unwrap();
        session.execute("tables.set_alignment", &json!({ "start": start, "column": 1, "alignment": "c" })).unwrap();
        assert_eq!(session.active_document().unwrap().text, source.replacen("{ll}", "{lc}", 1));
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);

        session.execute("tables.set_rules", &json!({ "start": start, "booktabs": true })).unwrap();
        let booktabs = "\\begin{tabular}{ll}\n\\toprule\nA & B \\\\\nC & D \\\\\n\\bottomrule\n\\end{tabular}\n";
        assert_eq!(session.active_document().unwrap().text, booktabs);
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let start = cells.iter().find(|cell| cell["text"] == "A").unwrap()["start"].as_u64().unwrap();
        session.execute("tables.set_rules", &json!({ "start": start, "booktabs": false })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "\\begin{tabular}{ll}\n\\hline\nA & B \\\\\nC & D \\\\\n\\hline\n\\end{tabular}\n");
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, booktabs);
    }

    #[test]
    fn table_rules_convert_hline_positions_and_refuse_mixed_styles() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\begin{tabular}{ll}\n\\hline\nA & B \\\\\n\\hline\nC & D \\\\\n\\hline\n\\end{tabular}\n";
        fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let start = cells[0]["start"].as_u64().unwrap();
        session.execute("tables.set_rules", &json!({ "start": start, "booktabs": true })).unwrap();
        assert_eq!(
            session.active_document().unwrap().text,
            "\\begin{tabular}{ll}\n\\toprule\nA & B \\\\\n\\midrule\nC & D \\\\\n\\bottomrule\n\\end{tabular}\n"
        );
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);

        let mixed = "\\begin{tabular}{ll}\n\\hline\nA & B \\\\\n\\midrule\nC & D \\\\\n\\end{tabular}\n";
        fs::write(root.path().join("main.tex"), mixed).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let start = cells[0]["start"].as_u64().unwrap();
        assert!(session.execute("tables.set_rules", &json!({ "start": start, "booktabs": true })).is_err());
        assert_eq!(session.active_document().unwrap().text, mixed);
    }

    #[test]
    fn table_column_edit_handles_decorated_specs_and_refuses_the_last_column() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\begin{tabular}{>{\\bfseries}ll}\nA & B \\\\\n\\end{tabular}\n";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let a = cells.iter().find(|cell| cell["text"] == "A").unwrap()["start"].as_u64().unwrap();
        session.execute("tables.insert_column", &json!({ "start": a })).unwrap();
        assert!(session.active_document().unwrap().text.contains(">{\\bfseries}lll"));
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
        session.execute("tables.delete_column", &json!({ "start": a })).unwrap();
        assert!(session.active_document().unwrap().text.contains("{l}"));
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
        session.save_active().unwrap();

        let single = "\\begin{tabular}{l}\nA \\\\\n\\end{tabular}\n";
        std::fs::write(root.path().join("main.tex"), single).unwrap();
        session.open_project(root.path()).unwrap();
        let cells = session.execute("tables.cells", &json!({})).unwrap()["tables"][0]["cells"].as_array().unwrap().clone();
        let a = cells[0]["start"].as_u64().unwrap();
        assert!(session.execute("tables.delete_column", &json!({ "start": a })).is_err());
    }

    #[test]
    fn structured_math_and_graphic_updates_keep_delimiters_and_one_undo() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("figures")).unwrap();
        std::fs::write(root.path().join("figures/new.png"), [0u8]).unwrap();
        let source = "\\documentclass{article}\n\\begin{document}\nText $x + y$ and \\[ a = b \\]\n\\begin{equation}\n  E = mc^2\n\\end{equation}\n\\includegraphics[width=\\linewidth]{\\detokenize{figures/old.png}}\n\\end{document}\n";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let math_start = source.find("$x + y$").unwrap();
        session.execute("math.update", &json!({ "start": math_start, "original": "x + y", "formula": "x - y" })).unwrap();
        let text = session.active_document().unwrap().text.clone();
        assert!(text.contains("$x - y$ and \\[ a = b \\]"), "{text}");
        assert!(session.execute("math.update", &json!({ "start": math_start, "original": "x + y", "formula": "z" })).is_err());
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);

        let graphics = session.execute("graphics.list", &json!({})).unwrap();
        let first = &graphics["graphics"][0];
        let start = first["start"].as_u64().unwrap();
        assert_eq!(first["path"], "figures/old.png");
        session.execute("graphics.update", &json!({ "start": start, "original": "figures/old.png", "path": "figures/new.png" })).unwrap();
        let text = session.active_document().unwrap().text.clone();
        assert!(text.contains("\\includegraphics[width=\\linewidth]{\\detokenize{figures/new.png}}"), "{text}");
        assert!(session.execute("graphics.update", &json!({ "start": start, "original": "figures/new.png", "path": "../outside.png" })).is_err());
        assert!(
            session.execute("graphics.update", &json!({ "start": start, "original": "figures/new.png", "path": "figures/missing.png" })).is_err()
        );
    }

    #[test]
    fn merged_cell_tables_fall_back_to_the_source() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\begin{tabular}{lll}\n\\multicolumn{2}{c}{AB} & C \\\\\n1 & 2 & 3 \\\\\n\\end{tabular}\n";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let listed = session.execute("tables.cells", &json!({})).unwrap();
        assert_eq!(listed["tables"][0]["complex"], true);
        let cells = listed["tables"][0]["cells"].as_array().unwrap().clone();
        let merged = cells.iter().find(|cell| cell["row"] == 1 && cell["column"] == 1).unwrap();
        let start = merged["start"].as_u64().unwrap();
        let end = merged["end"].as_u64().unwrap();
        let original = merged["text"].as_str().unwrap();
        assert!(session.execute("tables.set_cell", &json!({ "start": start, "end": end, "original": original, "text": "X" })).is_err());
        assert!(session.execute("tables.insert_row", &json!({ "start": start })).is_err());
        assert!(session.execute("tables.delete_column", &json!({ "start": start })).is_err());
        assert!(session.execute("tables.paste_cells", &json!({ "start": start, "rows": [["X"]] })).is_err());
        assert!(session.execute("tables.set_rules", &json!({ "start": start, "booktabs": true })).is_err());
        assert_eq!(session.active_document().unwrap().text, source);
    }

    #[test]
    fn last_edit_delta_tracks_transactions_and_undo() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\section{One}\nText\n";
        fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let start = source.find("One").unwrap() as u64;
        session.execute("headings.rename", &json!({"start": start, "end": start + 3, "original": "One", "title": "Uno!"})).unwrap();
        let delta = session.execute("edit.last_delta", &json!({})).unwrap();
        let edit = &delta["edits"][0];
        assert_eq!(edit["file"], "main.tex");
        assert_eq!(edit["prefix_chars"], start as usize);
        assert_eq!(edit["suffix_chars"], "}\nText\n".chars().count());
        assert_eq!(edit["before_chars"].as_u64().unwrap() + 1, edit["after_chars"].as_u64().unwrap());
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        let undo = session.execute("edit.last_delta", &json!({})).unwrap();
        assert_eq!(undo["edits"][0]["before_chars"].as_u64().unwrap(), edit["after_chars"].as_u64().unwrap());
        assert_eq!(undo["edits"][0]["after_chars"].as_u64().unwrap(), edit["before_chars"].as_u64().unwrap());
        session.execute("file.insert", &json!({"text": "x"})).unwrap();
        assert!(session.execute("edit.last_delta", &json!({})).unwrap()["edits"].as_array().unwrap().is_empty());
    }

    #[test]
    fn heading_rename_changes_only_the_title_bytes() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\documentclass{article}\n\\section{One}\nText % \\section{Hidden}\n\\subsection{Two \\textbf{bold}}\n";
        std::fs::write(root.path().join("main.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let list = session.execute("headings.list", &json!({})).unwrap();
        let headings = list["headings"].as_array().unwrap().clone();
        assert_eq!(headings.len(), 2);
        let (start, end) = (headings[0]["start"].as_u64().unwrap(), headings[0]["end"].as_u64().unwrap());
        session.execute("headings.rename", &json!({"start":start, "end":end, "original":"One", "title":"Uno \\& only"})).unwrap();
        let renamed = session.active_document().unwrap().text.clone();
        assert_eq!(renamed, source.replacen("\\section{One}", "\\section{Uno \\& only}", 1));
        assert!(renamed.contains("\\subsection{Two \\textbf{bold}}"));
        assert!(session.execute("headings.rename", &json!({"start":start, "end":end, "original":"One", "title":"Stale"})).is_err());
        assert!(session.execute("headings.rename", &json!({"start":start, "end":end, "original":"Uno \\& only", "title":"{"})).is_err());
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, source);
    }

    #[test]
    fn project_replace_previews_and_applies_literal_text_in_open_buffers() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "TODO one TODO two\n").unwrap();
        std::fs::write(root.path().join("section.tex"), "TODO three\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(root.path().join("section.tex")).unwrap();
        let preview = session.execute("project.replace_preview", &json!({"query":"TODO","replacement":"DONE"})).unwrap();
        assert_eq!(preview["total"], 3);
        assert_eq!(preview["files"].as_array().unwrap().len(), 2);
        assert!(session.active_document().unwrap().text.contains("TODO three"));
        session.execute("project.replace_apply", &json!({"query":"TODO","replacement":"DONE"})).unwrap();
        assert_eq!(session.active_document().unwrap().text, "DONE three\n");
        assert_eq!(std::fs::read_to_string(root.path().join("section.tex")).unwrap(), "TODO three\n");
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, "TODO three\n");
    }

    #[test]
    fn project_replace_applies_only_selected_matches_and_rejects_a_stale_token() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "TODO one TODO two\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let preview = session.execute("project.replace_preview", &json!({"query":"TODO","replacement":"DONE"})).unwrap();
        assert_eq!(preview["matches"].as_array().unwrap().len(), 2);
        assert_eq!(preview["matches"][0]["line"], 1);
        let token = preview["token"].as_u64().unwrap();
        let applied = session.execute("project.replace_apply", &json!({"query":"TODO","replacement":"DONE","token":token,"selected":[1]})).unwrap();
        assert_eq!(applied["total"], 1);
        assert_eq!(session.active_document().unwrap().text, "TODO one DONE two\n");
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert!(session.execute("project.replace_apply", &json!({"query":"TODO","replacement":"DONE","selected":[]})).is_err());
        session.execute("file.insert", &json!({"text":"x"})).unwrap();
        assert!(session.execute("project.replace_apply", &json!({"query":"TODO","replacement":"DONE","token":token})).is_err());
    }

    #[test]
    fn project_replace_supports_regex_with_captured_groups() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "sec 12 and sec 7\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let preview = session.execute("project.replace_preview", &json!({"query":"sec (\\d+)","replacement":"section $1","regex":true})).unwrap();
        assert_eq!(preview["total"], 2);
        assert!(session.active_document().unwrap().text.contains("sec 12"));
        session.execute("project.replace_apply", &json!({"query":"sec (\\d+)","replacement":"section $1","regex":true})).unwrap();
        assert_eq!(session.active_document().unwrap().text, "section 12 and section 7\n");
        assert!(session.execute("project.replace_preview", &json!({"query":"(","replacement":"x","regex":true})).is_err());
        session.execute("edit.undo_transaction", &json!({})).unwrap();
        assert_eq!(session.active_document().unwrap().text, "sec 12 and sec 7\n");
    }

    #[test]
    fn bib_usage_counts_open_buffers_and_unopened_files() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\n\\cite{a, b} and \\citep[p.~1]{a}\n% \\cite{ignored}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(root.path().join("extra.tex"), "\\cite{a, c}\n").unwrap();
        std::fs::write(root.path().join("notes.typ"), "See @smith and @smith, plus \\@escaped.\n").unwrap();
        std::fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let counts = session.execute("bib.usage", &json!({})).unwrap()["counts"].clone();
        assert_eq!(counts["a"], 3);
        assert_eq!(counts["b"], 1);
        assert_eq!(counts["c"], 1);
        assert_eq!(counts["smith"], 2);
        assert!(counts.get("escaped").is_none());
        assert!(counts.get("ignored").is_none());
        std::fs::write(root.path().join("extra.tex"), "\\cite{dd}\n").unwrap();
        let counts = session.execute("bib.usage", &json!({})).unwrap()["counts"].clone();
        assert_eq!(counts["a"], 2);
        assert_eq!(counts["dd"], 1);
        assert!(counts.get("c").is_none());
    }

    #[test]
    fn bib_usage_reports_latex_coverage_and_never_scans_open_bib_metadata() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let extra = root.path().join("extra.tex");
        let bib = root.path().join("refs.bib");
        fs::write(&main, "\\cite{actual}\n% \\nocite{*}\n\\verb|\\cite{hidden}|\n").unwrap();
        fs::write(&extra, "\\nocite{*}\n\\cite{\\dynamic}\n").unwrap();
        let metadata = "@misc{actual, title={Example \\cite{fake}}}\n";
        fs::write(&bib, metadata).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&bib).unwrap();
        let result = session.execute("bib.usage", &json!({})).unwrap();
        assert_eq!(result["counts"], json!({"actual":1}));
        assert_eq!(result["latex_wildcard"], true);
        assert_eq!(result["latex_unsupported"], true);
        assert_eq!(result["unreadable_sources"], 0);
        // Unopened-file cache must retain the same coverage flags.
        assert_eq!(session.execute("bib.usage", &json!({})).unwrap(), result);
        fs::write(&extra, "% \\nocite{*}\n").unwrap();
        let result = session.execute("bib.usage", &json!({})).unwrap();
        assert_eq!(result["latex_wildcard"], false);
        assert_eq!(result["latex_unsupported"], false);
        assert_eq!(result["counts"], json!({"actual":1}));
        session.open_file(&extra).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"\\nocite{known,*}\n"})).unwrap();
        let result = session.execute("bib.usage", &json!({})).unwrap();
        assert_eq!(result["counts"], json!({"actual":1,"known":1}));
        assert_eq!(result["latex_wildcard"], true);
        assert_eq!(result["latex_unsupported"], false);
        assert_eq!(fs::read_to_string(bib).unwrap(), metadata);
        assert_eq!(fs::read_to_string(extra).unwrap(), "% \\nocite{*}\n");
    }

    #[test]
    fn citation_key_rename_updates_open_citations_and_the_bib_entry() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "\\documentclass{article}\\begin{document}\\cite{old}\\end{document}\n").unwrap();
        std::fs::write(root.path().join("extra.tex"), "\\cite{old}\n").unwrap();
        std::fs::write(root.path().join("refs.bib"), "@article{old,\n title = {Old}\n}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        assert_eq!(preview["total"], 3);
        assert!(preview["files"].as_array().unwrap().iter().any(|file| file["file"] == "main.tex"));
        assert!(preview["files"].as_array().unwrap().iter().any(|file| file["file"] == "extra.tex"));
        assert!(preview["files"].as_array().unwrap().iter().any(|file| file["file"] == "refs.bib"));
        assert!(session.active_document().unwrap().text.contains("\\cite{old}"));
        assert_eq!(session.documents().len(), 1);
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_ok());
        assert!(session.active_document().unwrap().text.contains("\\cite{newkey}"));
        assert!(session.active_document().unwrap().dirty);
        assert!(session.documents().iter().any(|document| document.relative == "refs.bib" && document.text.contains("{newkey,")));
        assert!(session.documents().iter().any(|document| document.relative == "extra.tex" && document.text.contains("\\cite{newkey}")));
        assert!(std::fs::read_to_string(root.path().join("main.tex")).unwrap().contains("\\cite{old}"));
        assert!(std::fs::read_to_string(root.path().join("extra.tex")).unwrap().contains("\\cite{old}"));
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        // One step of undo puts the previous key back; a later edit makes that undo stale.
        assert_eq!(session.execute("edit.undo_transaction", &json!({})).unwrap()["restored"], 3);
        assert!(session.active_document().unwrap().text.contains("\\cite{old}"));
        assert!(session.execute("edit.undo_transaction", &json!({})).is_err());
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_ok());
        session.execute("file.insert", &json!({"text":"later "})).unwrap();
        assert!(session.execute("edit.undo_transaction", &json!({})).is_err());
    }

    #[test]
    fn citation_rename_exact_literal_plan_excludes_metadata_and_has_single_use_token() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let tex = r"\cite{
old,
other}
\caption{A \parencite{old}}
\customcite{old}
\citestyle{old}
% \cite{old}
\verb|\cite{old}|
\cite{\dynamic}
\cite{old-similar}
";
        let extra = root.path().join("extra.tex");
        let extra_tex = "\\nocite{old,*}\n";
        let bib = root.path().join("refs.bib");
        let bib_text = "@misc{other,title={Other}} @misc{old,title={Keep \\cite{old}}}\n";
        let notes = root.path().join("notes.txt");
        let notes_text = "Metadata \\cite{old}\n";
        fs::write(&main, tex).unwrap();
        fs::write(&extra, extra_tex).unwrap();
        fs::write(&bib, bib_text).unwrap();
        fs::write(&notes, notes_text).unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"% Live unsaved heading\n"})).unwrap();
        session.open_file(&bib).unwrap();
        session.open_file(&notes).unwrap();
        let before_tabs = session.documents().len();
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        assert_eq!(preview["files"], json!([{"file":"extra.tex","count":1},{"file":"main.tex","count":2},{"file":"refs.bib","count":1}]));
        assert_eq!(preview["total"], 4);
        assert_eq!(session.documents().len(), before_tabs);
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey"})).is_err());
        session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).unwrap();
        let source = |path: &Path| session.documents().iter().find(|document| document.path == path).unwrap().text.clone();
        assert_eq!(
            source(&main),
            format!("% Live unsaved heading\n{}", tex.replace("old,\nother", "newkey,\nother").replace("\\parencite{old}", "\\parencite{newkey}"))
        );
        assert_eq!(source(&bib), bib_text.replace("@misc{old,", "@misc{newkey,"));
        assert!(session.bibliography().find("newkey").is_some());
        assert!(session.bibliography().find("old").is_none());
        assert_eq!(source(&extra), "\\nocite{newkey,*}\n");
        assert_eq!(source(&notes), notes_text);
        assert_eq!(session.active_document().unwrap().path, notes);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), tex);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bib_text);
        assert_eq!(fs::read_to_string(&extra).unwrap(), extra_tex);
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        assert_eq!(session.execute("edit.undo_transaction", &json!({})).unwrap()["restored"], 3);
        assert!(session.documents().iter().any(|document| document.path == bib && document.text == bib_text));
        assert!(session.bibliography().find("old").is_some());
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
    }

    #[test]
    fn citation_rename_rejects_stale_disk_live_inventory_duplicate_and_invalid_key_before_mutation() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let extra = root.path().join("extra.tex");
        let bib = root.path().join("refs.bib");
        let tex = "\\cite{old}\n";
        let bib_text = "@misc{old,title={Old}}\n";
        fs::write(&main, tex).unwrap();
        fs::write(&extra, "Before unchanged cite count.\n").unwrap();
        fs::write(&bib, bib_text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        fs::write(&extra, "After unchanged cite count.\n").unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        assert_eq!(session.documents().len(), 1);
        assert_eq!(session.active_document().unwrap().text, tex);
        assert!(!session.active_document().unwrap().dirty);
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"% Unsaved edit\n"})).unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        fs::write(root.path().join("new.tex"), "\\cite{old}\n").unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        fs::remove_file(root.path().join("new.tex")).unwrap();
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        fs::write(root.path().join("new.typ"), "@old").unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        fs::remove_file(root.path().join("new.typ")).unwrap();
        fs::write(&bib, "@misc{other,title={Other}}").unwrap();
        assert!(matches!(
            session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})),
            Err(EngineError::CitationRenameMissingDefinition)
        ));
        fs::write(&bib, format!("{bib_text}@misc{{old,title={{Duplicate}}}}\n")).unwrap();
        assert!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).is_err());
        fs::write(&bib, format!("{bib_text}@misc{{newkey,title={{Collision}}}}\n")).unwrap();
        assert!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).is_err());
        fs::write(&bib, "@misc{old,title={broken").unwrap();
        assert!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).is_err());
        fs::write(&bib, bib_text).unwrap();
        for invalid in ["*", "bad,key", "\\command", "two words"] {
            assert!(session.execute("bib.rename.preview", &json!({"from":"old","to":invalid})).is_err());
        }
        assert_eq!(session.documents().len(), 1);
        assert_eq!(session.active_document().unwrap().text, format!("% Unsaved edit\n{tex}"));
        assert_eq!(fs::read_to_string(&main).unwrap(), tex);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bib_text);
    }

    #[test]
    fn citation_rename_refuses_typst_main_without_changing_bibliography() {
        let root = tempfile::tempdir().unwrap();
        let bib = root.path().join("refs.bib");
        let text = "@misc{old,title={Old}}\n";
        fs::write(root.path().join("main.typ"), "@old\n").unwrap();
        fs::write(&bib, text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(matches!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})), Err(EngineError::CitationRenameMixed)));
        assert_eq!(session.documents().len(), 1);
        assert_eq!(fs::read_to_string(&bib).unwrap(), text);
        fs::write(root.path().join("main.tex"), "\\cite{old}\n").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        session.open_project(root.path()).unwrap();
        assert!(matches!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})), Err(EngineError::CitationRenameMixed)));
        assert_eq!(session.documents().len(), 1);
        assert_eq!(fs::read_to_string(bib).unwrap(), text);
        assert_eq!(fs::read_to_string(root.path().join("main.typ")).unwrap(), "@old\n");
    }

    #[cfg(unix)]
    #[test]
    fn citation_rename_rejects_replaced_link_and_ambiguous_inventory_without_touching_targets() {
        use std::os::unix::fs::symlink;
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("project");
        fs::create_dir(&root).unwrap();
        let main = root.join("main.tex");
        let extra = root.join("extra.tex");
        let outer = fixture.path().join("outside.tex");
        let tex = "\\cite{old}\n";
        fs::write(&main, tex).unwrap();
        fs::write(&extra, tex).unwrap();
        fs::write(&outer, tex).unwrap();
        fs::write(root.join("refs.bib"), "@misc{old,title={Old}}").unwrap();
        let mut session = Session::new();
        session.open_project(&root).unwrap();
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        fs::remove_file(&extra).unwrap();
        symlink(&outer, &extra).unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        assert_eq!(session.documents().len(), 1);
        assert_eq!(session.active_document().unwrap().text, tex);
        assert_eq!(fs::read_to_string(&outer).unwrap(), tex);
        fs::remove_file(&extra).unwrap();
        fs::write(&extra, tex).unwrap();
        fs::create_dir(root.join("nested")).unwrap();
        fs::write(root.join("nested/file.tex"), tex).unwrap();
        fs::write(root.join(r"nested\file.tex"), tex).unwrap();
        session.open_project(&root).unwrap();
        assert!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).is_err());
        assert_eq!(session.documents().len(), 1);
        assert_eq!(fs::read_to_string(&main).unwrap(), tex);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn citation_rename_rejects_same_inode_aliases_and_replaced_identical_bytes() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let extra = root.path().join("extra.tex");
        let bib = root.path().join("refs.bib");
        let tex = "\\cite{old}\n";
        let bib_text = "@misc{old,title={Old}}\n";
        fs::write(&main, tex).unwrap();
        fs::write(&extra, tex).unwrap();
        fs::write(&bib, bib_text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        fs::remove_file(&extra).unwrap();
        fs::hard_link(&main, &extra).unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        assert!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).is_err());
        assert_eq!(session.documents().len(), 1);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), tex);
        assert_eq!(fs::read_to_string(&extra).unwrap(), tex);
        fs::remove_file(&extra).unwrap();
        fs::write(&extra, tex).unwrap();
        let preview = session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})).unwrap();
        let replacement = root.path().join(".replacement");
        fs::write(&replacement, tex).unwrap();
        fs::remove_file(&extra).unwrap();
        fs::rename(&replacement, &extra).unwrap();
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":preview["token"]})).is_err());
        assert_eq!(session.documents().len(), 1);
        assert_eq!(session.active_document().unwrap().text, tex);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&extra).unwrap(), tex);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bib_text);
    }

    #[test]
    fn citation_rename_refuses_unresolved_recovery_without_mutating_drafts_or_tabs() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let chapter = root.path().join("chapter.tex");
        let bib = root.path().join("refs.bib");
        let tex = "\\cite{old}\n";
        let bib_text = "@misc{old,title={Old}}\n";
        fs::write(&main, tex).unwrap();
        fs::write(&chapter, tex).unwrap();
        fs::write(&bib, bib_text).unwrap();
        {
            let mut first = Session::with_recovery(storage.path().to_path_buf());
            first.open_project(root.path()).unwrap();
            first.open_file(&chapter).unwrap();
            first.execute("file.insert", &json!({"offset":0,"text":"Unsaved draft.\n"})).unwrap();
            first.checkpoint_recovery().unwrap();
        }
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        assert_eq!(session.pending_recovery_count(), 1);
        assert!(session.has_pending_draft(&chapter));
        assert!(matches!(session.execute("bib.rename.preview", &json!({"from":"old","to":"newkey"})), Err(EngineError::PendingRecovery)));
        assert!(session.execute("bib.rename.apply", &json!({"from":"old","to":"newkey","token":"stale"})).is_err());
        assert_eq!(session.pending_recovery_count(), 1);
        assert!(session.has_pending_draft(&chapter));
        assert_eq!(session.documents().len(), 1);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(session.active_document().unwrap().text, tex);
        assert_eq!(fs::read_to_string(&chapter).unwrap(), tex);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bib_text);
        drop(session);
        let mut reopened = Session::with_recovery(storage.path().to_path_buf());
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 1);
        reopened.execute("recovery.restore", &json!({})).unwrap();
        assert!(reopened.documents().iter().any(|doc| doc.path == chapter && doc.dirty && doc.text == format!("Unsaved draft.\n{tex}")));
    }

    #[test]
    fn duplicate_doi_entries_are_reported_as_bibliography_issues() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "\\cite{a}\\cite{b}\n").unwrap();
        std::fs::write(
            root.path().join("refs.bib"),
            "@article{a,\n title = {A},\n doi = {10.1000/ABC}\n}\n@article{b,\n title = {B},\n doi = {https://doi.org/10.1000/abc}\n}\n",
        )
        .unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let bibliography = session.live_bibliography();
        assert!(bibliography.issues.iter().any(|issue| issue.message.contains("duplicate DOI `10.1000/abc`")), "{:?}", bibliography.issues);
    }

    #[test]
    fn semantic_hover_reads_live_citation_and_label_indexes() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "\\cite{known} \\ref{fig:x} \\ref{fig:missing} text\n").unwrap();
        std::fs::write(root.path().join("refs.bib"), "@article{known,\n  title = {Known paper},\n  author = {Doe, J.},\n  year = {2024}\n}\n")
            .unwrap();
        std::fs::write(root.path().join("other.tex"), "\\label{fig:x}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let text = session.active_document().unwrap().text.clone();
        let cite = text.find("known").unwrap();
        let hover = session.execute("semantic.hover", &json!({"offset": cite})).unwrap();
        assert_eq!(hover["revision"], session.revision());
        assert_eq!(hover["result"]["title"], "Known paper");
        assert_eq!(hover["result"]["author"], "Doe, J.");
        assert_eq!(hover["result"]["year"], "2024");
        let label = text.find("fig:x").unwrap();
        let reference = session.execute("semantic.definition", &json!({"offset": label})).unwrap();
        assert_eq!(reference["result"]["defined"], true);
        let missing = text.find("fig:missing").unwrap();
        let reference = session.execute("semantic.hover", &json!({"offset": missing})).unwrap();
        assert_eq!(reference["result"]["defined"], false);
        assert!(session.execute("semantic.hover", &json!({"offset": text.len()})).unwrap()["result"].is_null());
    }

    #[cfg(not(windows))]
    #[test]
    fn retex_symbols_feed_completion_and_hover_fallbacks() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\zzz\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.retex_symbols = Some(json!({
            "files": [],
            "commands": [{ "name": "zzz", "kind": "macro", "arguments": "m", "meaning": "a build-only macro", "file": null, "line": null }],
            "environments": [], "labels": [], "citations": [], "bibliography": [], "places": [],
        }));
        let suggestions = session.execute("editor.completions", &json!({ "cursor": 3 })).unwrap()["suggestions"].clone();
        assert!(suggestions.as_array().unwrap().iter().any(|value| value == "zzz"), "{suggestions}");
        let hover = session.execute("semantic.hover", &json!({ "offset": 1 })).unwrap();
        assert_eq!(hover["result"]["kind"], "markdown");
        assert!(hover["result"]["markdown"].as_str().unwrap().contains("zzz"), "{hover}");
    }

    #[cfg(not(windows))]
    #[test]
    fn retex_symbols_feed_definition_and_references_fallbacks() {
        let root = tempfile::tempdir().unwrap();
        let text = "\\zzz\n\\label{sec:one}\n\\ref{sec:one}\n";
        fs::write(root.path().join("main.tex"), text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.retex_symbols = Some(json!({
            "files": [{ "name": "defs.tex" }],
            "commands": [{ "name": "zzz", "kind": "macro", "file": 0, "line": 3, "meaning": "a build-only macro" }],
            "environments": [],
            "labels": [{ "name": "sec:one", "number": "1", "page": "1", "title": "One" }],
            "citations": [], "bibliography": [], "places": [],
        }));
        let definition = session.execute("editor.definition", &json!({ "cursor": 1 })).unwrap();
        assert!(definition["path"].as_str().unwrap().ends_with("defs.tex"), "{definition}");
        assert_eq!(definition["line"], 3);
        let offset = text.find("\\ref{").unwrap() + "\\ref{".len();
        let references = session.execute("semantic.references", &json!({ "offset": offset })).unwrap();
        let locations = references["locations"].as_array().unwrap();
        assert_eq!(locations.len(), 2, "{references}");
        assert_eq!(locations[0]["line"], 2);
        assert_eq!(locations[1]["line"], 3);
        let refs_only = session.execute("semantic.references", &json!({ "offset": offset, "include_declaration": false })).unwrap();
        assert_eq!(refs_only["locations"].as_array().unwrap().len(), 1);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_real_retex_symbols_record_drives_hover_definition_and_references() {
        let root = tempfile::tempdir().unwrap();
        let source = "\\documentclass{article}\n\\usepackage{amsmath}\n\\newcommand{\\R}{\\mathbb{R}}\n\\begin{document}\n\\section{One}\\label{sec:one}\nSee \\ref{sec:one}. Value in $\\R$.\n\\end{document}\n";
        fs::write(root.path().join("document.tex"), source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let symbols: Value = serde_json::from_str(include_str!("../tests/fixtures/retex_symbols_real.json")).unwrap();
        session.retex_symbols = Some(symbols);
        let macro_offset = source.find("\\R}").unwrap() + 1;
        let hover = session.execute("semantic.hover", &json!({ "offset": macro_offset })).unwrap();
        assert_eq!(hover["result"]["kind"], "markdown", "{hover}");
        assert!(hover["result"]["markdown"].as_str().unwrap().contains("mathbb"), "{hover}");
        let definition = session.execute("editor.definition", &json!({ "cursor": macro_offset })).unwrap();
        assert!(definition["path"].as_str().unwrap().ends_with("document.tex"), "{definition}");
        assert_eq!(definition["line"], 3);
        let reference_offset = source.find("\\ref{").unwrap() + "\\ref{".len();
        let references = session.execute("semantic.references", &json!({ "offset": reference_offset })).unwrap();
        assert_eq!(references["locations"].as_array().unwrap().len(), 2, "{references}");
    }

    #[test]
    fn sync_results_distinguish_missing_index_file_and_page() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "\\documentclass{article}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert_eq!(session.sync_forward(&main, 1).reason(), Some("index_missing"));
        assert_eq!(session.sync_inverse(1, 0.0, 0.0).reason(), Some("index_missing"));

        let text = "Input:1:./main.tex\nContent:\n{1\nh1,3:1000000,2000000:300000,100000,0\n}1\n";
        let mut index = pho_typeset_synctex::SyncIndex::parse_text(text).unwrap();
        index.resolve_inputs(root.path());
        let paths = pho_typeset_build::artifact_paths(session.project().unwrap()).unwrap();
        fs::write(&paths.pdf_path, b"synthetic accepted PDF marker").unwrap();
        fs::write(&paths.synctex_path, text).unwrap();
        session.last_good_pdf = Some(paths.pdf_path);
        session.synctex = Some(index);
        build_publication::seal_seeded_test_artifacts(&mut session).unwrap();
        assert!(session.sync_forward(&main, 3).is_found());
        assert_eq!(session.sync_forward(Path::new("/outside/other.tex"), 3).reason(), Some("no_record_for_file"));
        assert_eq!(session.sync_inverse(2, 0.0, 0.0).reason(), Some("no_record_for_page"));
        let missing = session.execute("view.sync_inverse", &json!({ "page": 2, "x": 0.0, "y": 0.0 })).unwrap();
        assert_eq!(missing["file"], Value::Null);
        assert_eq!(missing["reason"], "no_record_for_page");
    }

    #[test]
    fn retex_confinement_gate_requires_confirmation_only_when_none() {
        assert!(retex_confinement_gate("full", false).is_ok());
        assert!(retex_confinement_gate("files-only", false).is_ok());
        assert!(matches!(retex_confinement_gate("none", false), Err(EngineError::Io(message)) if message.contains("confinement: none")));
        assert!(retex_confinement_gate("none", true).is_ok());
    }

    #[test]
    fn retex_rejects_typst_projects_instead_of_falling_back() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.typ"), "#set text(size: 11pt)\nHello\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let error = session.start_build_with(true, Backend::Retex).unwrap_err();
        assert!(matches!(&error, EngineError::Io(message) if message.contains("LaTeX only")), "{error}");
    }

    #[test]
    fn preflight_reports_local_grammar_issues() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\begin{document}\nin order to test , alot.\n\\end{document}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let issues = session.execute("project.preflight", &json!({})).unwrap()["issues"].as_array().unwrap().clone();
        let grammar: Vec<(&str, u64)> = issues
            .iter()
            .filter(|issue| issue["kind"] == "grammar")
            .map(|issue| (issue["key"].as_str().unwrap(), issue["line"].as_u64().unwrap()))
            .collect();
        assert_eq!(grammar.len(), 3, "{grammar:?}");
        assert!(grammar.iter().all(|(_, line)| *line == 3));
        let ignored = session.execute("project.preflight", &json!({ "ignore_grammar": ["wordy", "alot", "space-punctuation"] })).unwrap();
        assert!(ignored["issues"].as_array().unwrap().iter().all(|issue| issue["kind"] != "grammar"));
    }

    #[test]
    fn preflight_reports_unresolved_names_and_missing_figures_only_once() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\n\\cite{known,missing}\n\\ref{fig:known}\\ref{fig:missing}\n% \\cite{commented}\n\\includegraphics[width=3cm]{figs/none.png}\nThe the result.\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(root.path().join("refs.bib"), "@article{known,\n title = {Known}\n}\n").unwrap();
        std::fs::write(root.path().join("sections.tex"), "\\label{fig:known}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let issues = session.execute("project.preflight", &json!({})).unwrap()["issues"].as_array().unwrap().clone();
        let kinds: Vec<(&str, &str)> = issues.iter().map(|issue| (issue["kind"].as_str().unwrap(), issue["key"].as_str().unwrap())).collect();
        assert_eq!(kinds, vec![("citation", "missing"), ("reference", "fig:missing"), ("image", "figs/none.png"), ("writing", "the")]);
        assert!(issues.iter().all(|issue| matches!(issue["line"].as_u64(), Some(3 | 4 | 6 | 7))));
    }

    #[test]
    fn submission_preflight_checks_literal_multiline_and_nested_live_keys_without_writes() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let source = "\\documentclass{article}\n\\nocite{*}\n\\citestyle{authoryear}\n\\cref{sec:a,sec:b}\n\\Cref{sec:missing}\n\\citep[see][p.~2]{known,\n missing}\n\\caption{A \\cite{nested-missing}.}\n\\newcommand{\\demo}{\\cite{macro-body}}\n";
        fs::write(&main, source).unwrap();
        fs::write(root.path().join("refs.bib"), "@article{known,title={Known}}\n").unwrap();
        fs::write(root.path().join("sections.tex"), "\\label{sec:a}\\label{sec:b}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({"offset":source.chars().count(),"text":"\\autocite{live-missing}\n"})).unwrap();
        assert!(session.active_document().unwrap().dirty);
        let result = session.execute("project.preflight", &json!({})).unwrap();
        let observed: Vec<_> = result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|issue| matches!(issue["kind"].as_str(), Some("citation" | "reference")))
            .map(|issue| (issue["kind"].as_str().unwrap(), issue["key"].as_str().unwrap(), issue["line"].as_u64().unwrap()))
            .collect();
        assert_eq!(
            observed,
            vec![("reference", "sec:missing", 5), ("citation", "missing", 7), ("citation", "nested-missing", 8), ("citation", "live-missing", 10),]
        );
        let usage = session.execute("bib.usage", &json!({})).unwrap();
        assert_eq!(usage["counts"], json!({"known":1,"missing":1,"nested-missing":1,"live-missing":1}));
        assert_eq!(fs::read_to_string(main).unwrap(), source);
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn latex_direct_bibliography_advisory_checks_only_main_literal_resources() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let selected = root.path().join("selected.bib");
        let unrelated = root.path().join("unrelated.bib");
        let source = "\\documentclass{article}\n\\begin{document}\nRead \\cite{declared,orphan,missing}.\n\\bibliographystyle{plain}\n\\bibliography{selected}\n\\end{document}\n";
        let selected_source = "@book{declared,author={Example Author},title={Selected Book},publisher={Example Press},year={2020}}\n";
        let unrelated_source = "@book{orphan,author={Example Author},title={Unselected Book},publisher={Example Press},year={2021}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&selected, selected_source).unwrap();
        fs::write(&unrelated, unrelated_source).unwrap();
        fs::write(root.path().join("alternate.tex"), "\\cite{orphan}\n").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let observed = |session: &mut Session| {
            session.execute("project.preflight", &json!({})).unwrap()["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|issue| matches!(issue["kind"].as_str(), Some("citation" | "citation-direct-resource")))
                .cloned()
                .collect::<Vec<_>>()
        };
        let issues = observed(&mut session);
        assert!(issues.iter().any(|issue| issue["kind"] == "citation" && issue["key"] == "missing"));
        let advisory = json!({"kind":"citation-direct-resource","file":"main.tex","line":3,"key":"orphan"});
        assert_eq!(issues.iter().filter(|issue| issue["kind"] == "citation-direct-resource").collect::<Vec<_>>(), vec![&advisory]);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&selected).unwrap(), selected_source);
        assert_eq!(fs::read_to_string(&unrelated).unwrap(), unrelated_source);
        let has_advisory = |session: &mut Session| observed(session).iter().any(|issue| issue["kind"] == "citation-direct-resource");
        // Unsaved selected bibliography is authoritative, and source bytes stay unchanged.
        session.open_file(&selected).unwrap();
        session.execute("file.insert", &json!({"offset":selected_source.chars().count(),"text":unrelated_source})).unwrap();
        assert!(!has_advisory(&mut session));
        assert_eq!(fs::read_to_string(&selected).unwrap(), selected_source);
        // Fresh checked inventory changes, conflicting open source, malformed Bib and
        // unsupported/missing resources must not produce a confident advisory.
        for changed in
            ["\\bibliography{missing}", "\\input{alternate}", "\\addbibresource[location=remote]{remote.bib}", "\\begin{refsection}\\end{refsection}"]
        {
            let mut session = Session::new();
            session.open_project(root.path()).unwrap();
            session.execute("file.insert", &json!({"offset":0,"text":format!("{changed}\n")})).unwrap();
            assert!(!has_advisory(&mut session), "{changed}");
            assert_eq!(fs::read_to_string(&main).unwrap(), source);
        }
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(has_advisory(&mut session));
        let extra = root.path().join("extra.bib");
        fs::write(&extra, unrelated_source).unwrap();
        assert!(!has_advisory(&mut session));
        session.refresh_project().unwrap();
        assert!(!has_advisory(&mut session));
        fs::remove_file(&extra).unwrap();
        session.refresh_project().unwrap();
        assert!(has_advisory(&mut session));
        session.open_file(&unrelated).unwrap();
        fs::write(&unrelated, "@book{broken, title={").unwrap();
        assert!(!has_advisory(&mut session));
        fs::write(&unrelated, unrelated_source).unwrap();
        assert!(has_advisory(&mut session));
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&selected).unwrap(), selected_source);

        // The new preflight-only fresh evidence replaces the cached ordinary
        // membership too, so the direct advisory is consistent before refresh.
        fs::write(&unrelated, "@book{other,title={Other}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        fs::write(&unrelated, unrelated_source).unwrap();
        let fresh = observed(&mut session);
        assert!(!fresh.iter().any(|issue| issue["kind"] == "citation" && issue["key"] == "orphan"));
        assert!(fresh.iter().any(|issue| issue == &advisory));
        assert!(session.bibliography().find("orphan").is_none());
        assert_eq!(fs::read_to_string(&unrelated).unwrap(), unrelated_source);
    }

    #[test]
    fn submission_preflight_fresh_bib_is_read_only_and_shared_between_latex_typst() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let typst = root.path().join("notes.typ");
        let refs = root.path().join("refs.bib");
        let tex = "\\cite{old,new}\\ref{missing-label}\\includegraphics{missing.png}\n";
        let typ = "@old @new\n#cite(<old>) #cite(<new>)\n#ref(<old>) #ref(<new>)\n#ref(<missing-page>, form: \"page\")\n";
        let old = "@book{old,title={Old}}\n";
        let new = "@book{new,title={New}}\n";
        fs::write(&main, tex).unwrap();
        fs::write(&typst, typ).unwrap();
        fs::write(&refs, old).unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&typst).unwrap();
        let preflight = |session: &mut Session| session.execute("project.preflight", &json!({})).unwrap();
        let issues_for = |report: &Value, key: &str| report["issues"].as_array().unwrap().iter().filter(|issue| issue["key"] == key).count();
        let initial = preflight(&mut session);
        assert_eq!(initial["bibliography_complete"], true);
        assert_eq!(issues_for(&initial, "new"), 4);
        assert_eq!(issues_for(&initial, "old"), 0);
        fs::write(&refs, new).unwrap();
        let fresh = preflight(&mut session);
        assert_eq!(fresh["bibliography_complete"], true);
        assert_eq!(issues_for(&fresh, "old"), 4);
        assert_eq!(issues_for(&fresh, "new"), 0);
        // Check no global cached bibliography change despite fresh source evidence.
        assert!(session.bibliography().find("old").is_some());
        assert!(session.bibliography().find("new").is_none());
        session.open_file(&refs).unwrap();
        session.execute("file.insert", &json!({"offset":new.chars().count(),"text":old})).unwrap();
        let live = preflight(&mut session);
        assert_eq!(live["bibliography_complete"], true);
        assert_eq!(issues_for(&live, "old"), 0);
        assert_eq!(issues_for(&live, "new"), 0);
        session.execute("file.insert", &json!({"offset":(new.len()+old.len()),"text":old})).unwrap();
        let duplicate = preflight(&mut session);
        let duplicates: Vec<_> =
            duplicate["issues"].as_array().unwrap().iter().filter(|issue| issue["kind"] == "duplicate-citation-key").cloned().collect();
        assert_eq!(
            duplicates,
            [
                json!({"kind":"duplicate-citation-key","file":"refs.bib","line":2,"key":"old"}),
                json!({"kind":"duplicate-citation-key","file":"refs.bib","line":3,"key":"old"})
            ]
        );
        fs::write(&refs, old).unwrap();
        let incomplete = preflight(&mut session);
        assert_eq!(incomplete["bibliography_complete"], false);
        assert_eq!(issues_for(&incomplete, "old"), 0);
        assert_eq!(issues_for(&incomplete, "new"), 0);
        for key in ["missing-label", "missing.png", "missing-page"] {
            assert_eq!(issues_for(&incomplete, key), 1);
        }
        assert_eq!(incomplete["issues"].as_array().unwrap().iter().filter(|issue| issue["kind"] == "bibliography-check-incomplete").count(), 1);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&refs).unwrap(), old);
        assert_eq!(fs::read_to_string(&main).unwrap(), tex);
        assert_eq!(fs::read_to_string(&typst).unwrap(), typ);
    }

    #[test]
    fn submission_preflight_fresh_bib_rejects_unchecked_malformed_and_pending_recovery() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let refs = root.path().join("refs.bib");
        let extra = root.path().join("extra.bib");
        let source = "\\cite{missing}\\ref{label}\n";
        let bib = "@book{known,title={Known}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&refs, bib).unwrap();
        let inspect = |session: &mut Session, complete: bool| {
            let result = session.preflight(&[]).unwrap();
            assert_eq!(result["bibliography_complete"], complete);
            let issues = result["issues"].as_array().unwrap();
            assert_eq!(issues.iter().any(|issue| issue["kind"] == "bibliography-check-incomplete"), !complete);
            assert_eq!(issues.iter().any(|issue| issue["kind"] == "citation"), complete);
            assert!(issues.iter().any(|issue| issue["kind"] == "reference" && issue["key"] == "label"));
        };
        {
            let mut session = Session::with_recovery(storage.path().to_path_buf());
            session.open_project(root.path()).unwrap();
            inspect(&mut session, true);
            fs::write(&refs, "@book{bad,title={").unwrap();
            inspect(&mut session, false);
            fs::write(&refs, bib).unwrap();
            inspect(&mut session, true);
            fs::File::create(&refs).unwrap().set_len(pho_typeset_project::MAX_FILE_BYTES + 1).unwrap();
            inspect(&mut session, false);
            fs::write(&refs, bib).unwrap();
            inspect(&mut session, true);
            fs::write(&extra, "@book{other,title={Other}}\n").unwrap();
            inspect(&mut session, false);
            assert!(!session.project().unwrap().files().iter().any(|file| file.path == extra));
            fs::remove_file(&extra).unwrap();
            inspect(&mut session, true);
            session.open_file(&refs).unwrap();
            session.execute("file.insert", &json!({"offset":0,"text":"@book{missing,title={Draft}}\n"})).unwrap();
            session.checkpoint_recovery().unwrap();
        }
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        assert_eq!(session.pending_recovery_count(), 1);
        inspect(&mut session, false);
        assert_eq!(session.pending_recovery_count(), 1);
        assert!(session.has_pending_draft(&refs));
        assert_eq!(fs::read_to_string(&refs).unwrap(), bib);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn submission_preflight_uses_literal_engine_specific_label_locations_and_advisory_duplicates() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let tex = "\\documentclass{article}\n\\ref{commented}\n% \\label{commented}\n\\label{dup}\n\\label{dup}\n\\begin{equation}\nx=1\\label{eq:real}\n\\end{equation}\n\\ref{eq:real}\n\\verb|\\label{verbatim}|\n\\ref{verbatim}\n\\ref{typ-only}\n\\label{tex-only}\n\\ref{live-label}\n\\label{shared}\n";
        let typst = root.path().join("notes.typ");
        let typ = "= Heading <typ-only>\nSee @tex-only\n// <typ-comment>\nSee @typ-comment\n= Another <typ-dup>\n= Last <typ-dup>\n#cite(<code-value>)\nSee @code-value\n#figure(rect(), caption: [A]) <fig-real>\nSee @fig-real\n= Shared <shared>\n";
        let sections = root.path().join("sections.tex");
        let saved = "% Empty section\n";
        fs::write(&main, tex).unwrap();
        fs::write(&typst, typ).unwrap();
        fs::write(&sections, saved).unwrap();
        let config = root.path().join("pho-typeset.toml");
        let config_text = "main = \"main.tex\"\n";
        fs::write(&config, config_text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&sections).unwrap();
        session.execute("file.insert", &json!({"offset":saved.chars().count(),"text":"\\label{live-label}\n\\label{dup}\n"})).unwrap();
        assert!(session.active_document().unwrap().dirty);
        let result = session.execute("project.preflight", &json!({})).unwrap();
        let mut observed: Vec<_> = result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|issue| matches!(issue["kind"].as_str(), Some("reference" | "duplicate-label")))
            .map(|issue| {
                (issue["kind"].as_str().unwrap(), issue["file"].as_str().unwrap(), issue["key"].as_str().unwrap(), issue["line"].as_u64().unwrap())
            })
            .collect();
        observed.sort_unstable();
        let mut expected = vec![
            ("reference", "main.tex", "commented", 2),
            ("reference", "main.tex", "verbatim", 11),
            ("reference", "main.tex", "typ-only", 12),
            ("reference", "notes.typ", "tex-only", 2),
            ("reference", "notes.typ", "typ-comment", 4),
            ("reference", "notes.typ", "code-value", 8),
            ("duplicate-label", "main.tex", "dup", 4),
            ("duplicate-label", "main.tex", "dup", 5),
            ("duplicate-label", "sections.tex", "dup", 3),
            ("duplicate-label", "notes.typ", "typ-dup", 5),
            ("duplicate-label", "notes.typ", "typ-dup", 6),
        ];
        expected.sort_unstable();
        assert_eq!(observed, expected);
        assert_eq!(fs::read_to_string(main).unwrap(), tex);
        assert_eq!(fs::read_to_string(typst).unwrap(), typ);
        assert_eq!(fs::read_to_string(sections).unwrap(), saved);
        assert_eq!(fs::read_to_string(config).unwrap(), config_text);
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn submission_preflight_reports_every_duplicate_bib_key_with_live_relative_locations() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "\\cite{same}\n").unwrap();
        let one = root.path().join("one");
        let two = root.path().join("two");
        fs::create_dir(&one).unwrap();
        fs::create_dir(&two).unwrap();
        let first = one.join("refs.bib");
        let second = two.join("refs.bib");
        let saved_first = "@misc{same, title={A}}\n@misc{distinct, doi={10.1/test}}\n@misc{same, title={B}}\n";
        let saved_second = "@misc{other, doi={10.1/test}}\n@misc{Same, title={Case}}\n";
        fs::write(&first, saved_first).unwrap();
        fs::write(&second, saved_second).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&second).unwrap();
        session.execute("file.insert", &json!({"offset":saved_second.chars().count(),"text":"@misc{same, title={Live}}\n"})).unwrap();
        let result = session.execute("project.preflight", &json!({})).unwrap();
        let observed: Vec<_> = result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|issue| issue["kind"] == "duplicate-citation-key")
            .map(|issue| (issue["file"].as_str().unwrap(), issue["line"].as_u64().unwrap(), issue["key"].as_str().unwrap()))
            .collect();
        assert_eq!(observed, vec![("one/refs.bib", 1, "same"), ("one/refs.bib", 3, "same"), ("two/refs.bib", 3, "same")]);
        assert!(result["issues"].as_array().unwrap().iter().all(|issue| issue["kind"] != "citation"));
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(first).unwrap(), saved_first);
        assert_eq!(fs::read_to_string(second).unwrap(), saved_second);
    }

    #[test]
    fn preflight_detects_typst_references_and_accepts_extensionless_latex_images() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.typ"), "= Introduction <known>\nSee @known and @paper\n// @commented\nSee @missing\n").unwrap();
        fs::write(root.path().join("refs.bib"), "@misc{paper, title={Known paper}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let result = session.preflight(&[]).unwrap();
        let references = result["issues"].as_array().unwrap().iter().filter(|issue| issue["kind"] == "reference").collect::<Vec<_>>();
        assert_eq!(references.len(), 1, "{result}");
        assert_eq!(references[0]["key"], "missing");
        assert_eq!(references[0]["line"], 4);

        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\includegraphics{figure}\n\\includegraphics{missing}\n").unwrap();
        fs::write(root.path().join("figure.png"), b"fixture").unwrap();
        session.open_project(root.path()).unwrap();
        let result = session.preflight(&[]).unwrap();
        let images = result["issues"].as_array().unwrap().iter().filter(|issue| issue["kind"] == "image").collect::<Vec<_>>();
        assert_eq!(images.len(), 1, "{result}");
        assert_eq!(images[0]["key"], "missing");
    }

    #[test]
    fn latex_image_advisories_check_only_inventory_and_live_literal_paths() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("project");
        fs::create_dir_all(root.join("figures")).unwrap();
        fs::create_dir_all(root.join("sections")).unwrap();
        fs::write(root.join("figures/present.pdf"), b"fixture").unwrap();
        fs::write(root.join(".hidden.png"), b"hidden project file").unwrap();
        fs::write(fixture.path().join("outside.png"), b"outside project").unwrap();
        let main = root.join("main.tex");
        let source = "\\includegraphics{figures/present}\n\\includegraphics*[width=\\linewidth]{\n figures/missing.png\n}\n\\includegraphics{../outside.png}\n\\includegraphics{.hidden.png}\n\\includegraphics{/outside.png}\n\\includegraphics{\\dynamic}\n\\includegraphics{figures/../figures/present.pdf}\n";
        fs::write(&main, source).unwrap();
        let child = root.join("sections/child.tex");
        fs::write(&child, "\\includegraphics{figures/present}\n").unwrap();
        let mut session = Session::new();
        session.open_project(&root).unwrap();
        session.open_file(&child).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"\\includegraphics{live.png}\n"})).unwrap();
        let result = session.execute("project.preflight", &json!({})).unwrap();
        let mut observed: Vec<_> = result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|issue| matches!(issue["kind"].as_str(), Some("image" | "image-outside")))
            .map(|issue| {
                (issue["kind"].as_str().unwrap(), issue["file"].as_str().unwrap(), issue["line"].as_u64().unwrap(), issue["key"].as_str().unwrap())
            })
            .collect();
        observed.sort_unstable();
        let mut expected = vec![
            ("image", "main.tex", 3, "figures/missing.png"),
            ("image-outside", "main.tex", 5, "../outside.png"),
            ("image", "main.tex", 6, ".hidden.png"),
            ("image", "sections/child.tex", 1, "live.png"),
        ];
        expected.sort_unstable();
        assert_eq!(observed, expected);
        assert_eq!(fs::read_to_string(main).unwrap(), source);
        assert_eq!(fs::read_to_string(child).unwrap(), "\\includegraphics{figures/present}\n");
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn latex_graphicspath_direct_root_uses_checked_multiple_directories_and_exact_lines() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("project");
        fs::create_dir_all(root.join("figures")).unwrap();
        fs::create_dir_all(root.join("plots")).unwrap();
        fs::write(root.join("figures/ảnh.pdf"), b"fixture").unwrap();
        fs::write(root.join("plots/other.png"), b"fixture").unwrap();
        fs::write(root.join("root.png"), b"fixture").unwrap();
        fs::write(fixture.path().join("outside.png"), b"outside fixture").unwrap();
        let source = r"\documentclass{article}
\usepackage{graphicx}
\graphicspath{
  {./figures/}
  {plots/}
}
\begin{document}
\includegraphics{ảnh}
\includegraphics*[width=3cm]{other.png}
\includegraphics{root}
\includegraphics{
 missing.png
}
\includegraphics{../outside.png}
\end{document}
";
        let main = root.join("main.tex");
        fs::write(&main, source).unwrap();
        let mut session = Session::new();
        session.open_project(&root).unwrap();
        let result = session.execute("project.preflight", &json!({})).unwrap();
        let images = result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|issue| matches!(issue["kind"].as_str(), Some("image" | "image-outside")))
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(
            images,
            vec![
                json!({"kind":"image","file":"main.tex","line":12,"key":"missing.png"}),
                json!({"kind":"image-outside","file":"main.tex","line":14,"key":"../outside.png"})
            ]
        );
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert!(!session.active_document().unwrap().dirty);
    }

    #[test]
    fn latex_graphicspath_unsupported_scopes_do_not_hide_missing_or_outside_advisories() {
        for preamble in [
            r"\graphicspath{{figures/}{\dynamic/}}",
            r"\graphicspath{{figures/}{../outside/}}",
            r"\graphicspath{{figures/}{/outside/}}",
            r"\graphicspath{{figures/}}\graphicspath{{other/}}",
            r"\iftrue\graphicspath{{figures/}}\fi",
        ] {
            let fixture = tempfile::tempdir().unwrap();
            let root = fixture.path().join("project");
            fs::create_dir_all(root.join("figures")).unwrap();
            fs::write(root.join("figures/present.png"), b"fixture").unwrap();
            fs::write(fixture.path().join("outside.png"), b"outside fixture").unwrap();
            let source =
                format!("{preamble}\n\\begin{{document}}\n\\includegraphics{{present}}\n\\includegraphics{{../outside.png}}\n\\end{{document}}\n");
            let main = root.join("main.tex");
            fs::write(&main, &source).unwrap();
            let mut session = Session::new();
            session.open_project(&root).unwrap();
            let result = session.execute("project.preflight", &json!({})).unwrap();
            let images = result["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|issue| matches!(issue["kind"].as_str(), Some("image" | "image-outside")))
                .cloned()
                .collect::<Vec<_>>();
            assert_eq!(
                images,
                vec![
                    json!({"kind":"image","file":"main.tex","line":3,"key":"present"}),
                    json!({"kind":"image-outside","file":"main.tex","line":4,"key":"../outside.png"})
                ],
                "{preamble}"
            );
            assert_eq!(fs::read_to_string(&main).unwrap(), source);
        }
    }

    #[test]
    fn latex_graphicspath_checked_live_main_only_and_conflict_preserves_old_advisory() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("figures")).unwrap();
        fs::write(root.path().join("figures/present.png"), b"fixture").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let main = root.path().join("main.tex");
        let secondary = root.path().join("secondary.tex");
        let source = "\\documentclass{article}\n\\usepackage{graphicx}\n\\begin{document}\n\\includegraphics{present}\n\\end{document}\n";
        let declaration = "\\graphicspath{{figures/}}\n";
        fs::write(&main, source).unwrap();
        let other_text = format!("{declaration}{source}");
        fs::write(&secondary, &other_text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&main).unwrap();
        session.execute("file.insert", &json!({"offset":source.find("\\begin").unwrap(),"text":declaration})).unwrap();
        let expected_live = source.replacen("\\begin", &format!("{declaration}\\begin"), 1);
        assert_eq!(session.active_document().unwrap().text, expected_live);
        let images = |session: &mut Session| {
            session.execute("project.preflight", &json!({})).unwrap()["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|issue| issue["kind"] == "image")
                .map(|issue| issue["file"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(images(&mut session), ["secondary.tex"]);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        // A conflict in the exact root identity sample must not lend new
        // directory evidence to the ordinary source advisory.
        fs::write(&main, format!("{source}% changed on disk\n")).unwrap();
        let mut observed = images(&mut session);
        observed.sort();
        assert_eq!(observed, ["main.tex", "secondary.tex"]);
        assert_eq!(session.active_document().unwrap().text, expected_live);
        assert_eq!(fs::read_to_string(&secondary).unwrap(), other_text);
    }

    #[test]
    fn typst_literal_cite_ref_and_page_use_correct_sources_and_live_usage() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.typ");
        let source = r##"= Heading <known-label>
#cite(<missing-paper>)
#ref(<missing-label>)
#cite(<known-paper>)
#ref(<known-label>)
#cite(<known-label>)
#ref(<known-paper>)
#ref(<known-paper>, form: "page")
#cite(label("DBLP:books/lib/Key"))
#cite(
  <thiếu>,
  form: "prose",
)
#ref(<known-label>, form: "page")
#ref(<known-paper>, supplement: [form: "page"])
`\cite{not-latex}`
#bibliography("refs.bib")
"##;
        let bib = root.path().join("refs.bib");
        let bibliography = "@article{known-paper,title={Known}}\n@article{DBLP:books/lib/Key,title={Known Key}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&bib, bibliography).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session
            .execute("file.insert", &json!({"offset":source.chars().count(),"text":"#cite(<live-missing>)\n#ref(<live-page>, form: \"page\")\n"}))
            .unwrap();
        let result = session.execute("project.preflight", &json!({})).unwrap();
        let observed: Vec<_> = result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|issue| matches!(issue["kind"].as_str(), Some("citation" | "reference" | "typst-reference")))
            .map(|issue| {
                (issue["kind"].as_str().unwrap(), issue["file"].as_str().unwrap(), issue["key"].as_str().unwrap(), issue["line"].as_u64().unwrap())
            })
            .collect();
        assert_eq!(
            observed,
            vec![
                ("citation", "main.typ", "missing-paper", 2),
                ("typst-reference", "main.typ", "missing-label", 3),
                ("citation", "main.typ", "known-label", 6),
                ("reference", "main.typ", "known-paper", 8),
                ("citation", "main.typ", "thiếu", 11),
                ("citation", "main.typ", "live-missing", 18),
                ("reference", "main.typ", "live-page", 19),
            ]
        );
        let usage = session.execute("bib.usage", &json!({})).unwrap();
        assert_eq!(
            usage["counts"],
            json!({
                "missing-paper":1,"missing-label":1,"known-paper":3,"known-label":2,
                "DBLP:books/lib/Key":1,"thiếu":1,"live-missing":1
            })
        );
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bibliography);
    }

    #[test]
    fn typst_shorthand_preflight_and_usage_preserve_unicode_keys_and_ignore_trailing_punctuation() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.typ");
        let source = "= Vietnamese <mục>\n= Combining <cafe\u{301}>\n= Part <sec:one>\nSee @mục.\nSee @cafe\u{301}:\nSee @known.paper.\nSee @sec:one:\nSee @missing.\n#ref(<cafe\u{301}>)\n#cite(<mục-bib>)\n#bibliography(\"refs.bib\")\n";
        let bib = root.path().join("refs.bib");
        let bibliography = "@article{known.paper,title={Known}}\n@article{mục-bib,title={Vietnamese}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&bib, bibliography).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({"offset":source.chars().count(),"text":"See @thiếu:\n"})).unwrap();
        let issues = session.execute("project.preflight", &json!({})).unwrap();
        let references = issues["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|issue| matches!(issue["kind"].as_str(), Some("reference" | "citation" | "typst-reference" | "duplicate-label")))
            .map(|issue| (issue["kind"].as_str().unwrap(), issue["key"].as_str().unwrap(), issue["line"].as_u64().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(references, vec![("reference", "missing", 8), ("reference", "thiếu", 12)]);
        assert_eq!(
            session.execute("bib.usage", &json!({})).unwrap()["counts"],
            json!({"mục":1,"cafe\u{301}":2,"known.paper":1,"sec:one":1,"missing":1,"mục-bib":1,"thiếu":1})
        );
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bibliography);
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn typst_dependency_preflight_uses_only_checked_inventory_and_live_source() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.typ");
        let child = root.path().join("sections/child.typ");
        let source = r##"#figure(image("missing-diagram.png"), caption: [A diagram])
#include "sections/missing.typ"
#import "missing-module.typ": *
#bibliography(("refs.bib", "more.bib"))
#image("/assets/logo.png")
#image("../unavailable.png")
#include "sections/child.typ"
#import "@preview/example:0.1.0": *
#image(path("dynamic.png"))
#image(".hidden.png")
"##;
        let child_source = "#image(\"../assets/logo.png\")\n#image(\"missing-local.png\")\n";
        fs::create_dir_all(root.path().join("assets")).unwrap();
        fs::create_dir_all(root.path().join("sections")).unwrap();
        fs::write(&main, source).unwrap();
        fs::write(&child, child_source).unwrap();
        let bib = root.path().join("refs.bib");
        let image = root.path().join("assets/logo.png");
        let hidden = root.path().join(".hidden.png");
        fs::write(&bib, "@article{known,title={Known}}\n").unwrap();
        fs::write(&image, b"synthetic image").unwrap();
        fs::write(&hidden, b"not in checked inventory").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&child).unwrap();
        session.execute("file.insert", &json!({"offset":child_source.chars().count(),"text":"#image(\"live-missing.png\")\n"})).unwrap();
        let observed = |session: &mut Session| {
            let result = session.execute("project.preflight", &json!({})).unwrap();
            let mut deps = result["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|issue| matches!(issue["kind"].as_str(), Some("typst-dependency" | "typst-dependency-outside")))
                .map(|issue| {
                    (
                        issue["kind"].as_str().unwrap().to_owned(),
                        issue["file"].as_str().unwrap().to_owned(),
                        issue["line"].as_u64().unwrap(),
                        issue["key"].as_str().unwrap().to_owned(),
                        issue["dependency"].as_str().unwrap().to_owned(),
                    )
                })
                .collect::<Vec<_>>();
            deps.sort();
            deps
        };
        let mut expected = [
            ("typst-dependency", "main.typ", 1, "missing-diagram.png", "image"),
            ("typst-dependency", "main.typ", 2, "sections/missing.typ", "include"),
            ("typst-dependency", "main.typ", 3, "missing-module.typ", "import"),
            ("typst-dependency", "main.typ", 4, "more.bib", "bibliography"),
            ("typst-dependency-outside", "main.typ", 6, "../unavailable.png", "image"),
            ("typst-dependency", "main.typ", 10, ".hidden.png", "image"),
            ("typst-dependency", "sections/child.typ", 2, "missing-local.png", "image"),
            ("typst-dependency", "sections/child.typ", 3, "live-missing.png", "image"),
        ]
        .into_iter()
        .map(|(kind, file, line, path, dep)| (kind.to_owned(), file.to_owned(), line, path.to_owned(), dep.to_owned()))
        .collect::<Vec<_>>();
        expected.sort();
        assert_eq!(observed(&mut session), expected);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&child).unwrap(), child_source);
        assert_eq!(fs::read_to_string(&bib).unwrap(), "@article{known,title={Known}}\n");
        assert_eq!(fs::read(&image).unwrap(), b"synthetic image");
        assert_eq!(fs::read(&hidden).unwrap(), b"not in checked inventory");
        // Actual file arrival is recognized via the existing checked refresh
        // route, with no dependency-directed file probing or source writes.
        fs::write(root.path().join("more.bib"), "@article{new,title={New}}\n").unwrap();
        session.refresh_project().unwrap();
        expected.retain(|(_, _, _, path, _)| path != "more.bib");
        assert_eq!(observed(&mut session), expected);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&child).unwrap(), child_source);
    }

    #[test]
    fn latex_dependency_preflight_uses_checked_compile_root_inventory_and_live_source() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let child = root.path().join("sections/known.tex");
        let alternate = root.path().join("alternate.tex");
        let source = r"\documentclass{article}
\begin{document}
\input{sections/known}
\input{sections/missing}
\input{raw-file}
\include{chapter.tex}
\include{chapters/missing}
\bibliography{refs,more}
\input{.hidden.tex}
\input{/unavailable.tex}
\end{document}
";
        let child_source = "\\input{shared/known}\n\\input{local-missing}\n\\input{../unavailable}\n";
        let alternate_source = "\\documentclass{article}\n\\usepackage{biblatex}\n\\addbibresource[location=local]{missing-modern.bib}\n\\addbibresource{refs.bib}\n\\addbibresource{refs}\n\\addbibresource[location=remote]{remote.bib}\n";
        fs::create_dir_all(root.path().join("sections")).unwrap();
        fs::create_dir_all(root.path().join("shared")).unwrap();
        fs::write(&main, source).unwrap();
        fs::write(&child, child_source).unwrap();
        fs::write(&alternate, alternate_source).unwrap();
        let config = root.path().join("pho-typeset.toml");
        fs::write(&config, "main = \"main.tex\"\n").unwrap();
        let bib = root.path().join("refs.bib");
        let hidden = root.path().join(".hidden.tex");
        fs::write(&bib, "@article{known,title={Known}}\n").unwrap();
        fs::write(&hidden, b"excluded from checked inventory").unwrap();
        fs::write(root.path().join("raw-file"), "Known").unwrap();
        fs::write(root.path().join("chapter.tex"), "Known").unwrap();
        fs::write(root.path().join("shared/known.tex"), "Known").unwrap();
        // This is not the compile-root file referenced by the child.
        fs::write(root.path().join("sections/local-missing.tex"), "Known").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&child).unwrap();
        session.execute("file.insert", &json!({"offset":child_source.chars().count(),"text":"\\input{live-missing}\n"})).unwrap();
        let observed = |session: &mut Session| {
            let result = session.execute("project.preflight", &json!({})).unwrap();
            let mut deps = result["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|issue| matches!(issue["kind"].as_str(), Some("latex-dependency" | "latex-dependency-outside")))
                .map(|issue| {
                    (
                        issue["kind"].as_str().unwrap().to_owned(),
                        issue["file"].as_str().unwrap().to_owned(),
                        issue["line"].as_u64().unwrap(),
                        issue["key"].as_str().unwrap().to_owned(),
                        issue["dependency"].as_str().unwrap().to_owned(),
                    )
                })
                .collect::<Vec<_>>();
            deps.sort();
            deps
        };
        let mut expected = [
            ("latex-dependency", "main.tex", 4, "sections/missing", "input"),
            ("latex-dependency", "main.tex", 7, "chapters/missing", "include"),
            ("latex-dependency", "main.tex", 8, "more", "bibliography"),
            ("latex-dependency", "main.tex", 9, ".hidden.tex", "input"),
            ("latex-dependency", "alternate.tex", 3, "missing-modern.bib", "addbibresource"),
            ("latex-dependency", "alternate.tex", 5, "refs", "addbibresource"),
            ("latex-dependency", "sections/known.tex", 2, "local-missing", "input"),
            ("latex-dependency-outside", "sections/known.tex", 3, "../unavailable", "input"),
            ("latex-dependency", "sections/known.tex", 4, "live-missing", "input"),
        ]
        .into_iter()
        .map(|(kind, file, line, path, dep)| (kind.to_owned(), file.to_owned(), line, path.to_owned(), dep.to_owned()))
        .collect::<Vec<_>>();
        expected.sort();
        assert_eq!(observed(&mut session), expected);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&child).unwrap(), child_source);
        assert_eq!(fs::read_to_string(&alternate).unwrap(), alternate_source);
        assert_eq!(fs::read_to_string(&config).unwrap(), "main = \"main.tex\"\n");
        assert_eq!(fs::read_to_string(&bib).unwrap(), "@article{known,title={Known}}\n");
        assert_eq!(fs::read(&hidden).unwrap(), b"excluded from checked inventory");
        fs::write(root.path().join("local-missing.tex"), "Known").unwrap();
        session.refresh_project().unwrap();
        expected.retain(|(_, _, _, path, _)| path != "local-missing");
        assert_eq!(observed(&mut session), expected);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&child).unwrap(), child_source);
    }

    #[test]
    fn unsaved_bibliography_buffer_feeds_citation_completion() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n\\begin{document}\n\\cite{new}\n\\end{document}\n").unwrap();
        let bib = root.path().join("references.bib");
        fs::write(&bib, "@article{old,\n  title = {Old}\n}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&bib).unwrap();
        session.execute("file.insert", &json!({"text":"@article{newkey,\n  title = {New}\n}\n"})).unwrap();
        assert!(session.active_document().unwrap().dirty);
        assert!(!fs::read_to_string(&bib).unwrap().contains("newkey"));
        session.open_file(root.path().join("main.tex")).unwrap();
        let text = session.active_document().unwrap().text.clone();
        let cursor = text.find("\\cite{new").unwrap() + "\\cite{new".chars().count();
        assert!(session.completions(cursor).iter().any(|value| value == "newkey"));
        assert!(session.live_bibliography().entries().any(|(_, entry)| entry.key == "newkey"));
    }

    #[test]
    fn citation_and_label_completion_use_project_data() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        fs::write(&main, "\\documentclass{article}\n\\begin{document}\n\\cite{smi}\n\\ref{fig}\n\\end{document}\n").unwrap();
        fs::write(root.path().join("references.bib"), "@article{smith2020,\n  title = {A paper},\n  author = {Smith, A.},\n  year = {2020}\n}\n")
            .unwrap();
        fs::create_dir(root.path().join("sections")).unwrap();
        fs::write(root.path().join("sections/other.tex"), "\\section{One}\n\\label{fig:one}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let text = session.active_document().unwrap().text.clone();
        let cite = text.find("\\cite{smi}").unwrap() + "\\cite{smi".chars().count();
        assert!(session.completions(cite).iter().any(|value| value == "smith2020"));
        session.execute("editor.complete", &json!({ "cursor": cite, "name": "smith2020" })).unwrap();
        assert!(session.active_document().unwrap().text.contains("\\cite{smith2020}"));
        let text = session.active_document().unwrap().text.clone();
        let reference = text.find("\\ref{fig").unwrap() + "\\ref{fig".chars().count();
        assert!(session.completions(reference).iter().any(|value| value == "fig:one"));
        session.execute("editor.complete", &json!({ "cursor": reference, "name": "fig:one" })).unwrap();
        assert!(session.active_document().unwrap().text.contains("\\ref{fig:one}"));

        let typst = tempfile::tempdir().unwrap();
        fs::write(typst.path().join("main.typ"), "@smi\n").unwrap();
        fs::write(typst.path().join("references.bib"), "@article{smith2020, title = {A paper}, year = {2020}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(typst.path()).unwrap();
        let cursor = "@smi".chars().count();
        assert!(session.completions(cursor).iter().any(|value| value == "smith2020"));
        session.execute("editor.complete", &json!({ "cursor": cursor, "name": "smith2020" })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "@smith2020\n");
    }

    #[test]
    fn bib_caret_find_references_uses_exact_checked_unicode_declaration_and_uses_only() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let child = root.path().join("child.tex");
        let bib = root.path().join("refs.bib");
        let source = "Việt 😀 \\cite{βeta}\n% \\cite{βeta}\n\\verb|\\cite{βeta}|\n";
        let child_source = "\\parencite[see][42]{βeta,other}\n";
        let bib_source = "@misc{other,title={βeta metadata}} @misc{βeta,title={Synthetic}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&child, child_source).unwrap();
        fs::write(&bib, bib_source).unwrap();
        fs::write(root.path().join("notes.typ"), "@βeta\n").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&bib).unwrap();
        let key_start = bib_source.find("{βeta,title").unwrap() + 1;
        let caret = bib_source[..key_start].chars().count() + 1;
        let report = session.execute("semantic.references", &json!({"offset":caret})).unwrap();
        assert_eq!(report["scope"], "literal");
        assert_eq!(report["namespace"], "citation");
        assert_eq!(report["key"], "βeta");
        assert_eq!(report["complete"], true);
        assert_eq!(report["declarations"], 1);
        assert_eq!(report["ambiguous_declaration"], false);
        let rows = report["locations"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        let expected = [(&child, 21, "reference"), (&main, 14, "reference"), (&bib, 42, "declaration")];
        for (row, (path, column, kind)) in rows.iter().zip(expected) {
            assert_eq!(row["path"], path.to_str().unwrap());
            assert_eq!(row["line"], 1);
            assert_eq!(row["column"], column);
            assert_eq!(row["kind"], kind);
            assert!(row["source_digest"].as_str().is_some());
        }
        let uses = session.execute("semantic.references", &json!({"offset":caret,"include_declaration":false})).unwrap();
        assert_eq!(uses["complete"], true);
        assert_eq!(uses["declarations"], 1);
        assert_eq!(uses["locations"], json!(&rows[..2]));
        let metadata = bib_source[..bib_source.find("βeta metadata").unwrap()].chars().count() + 1;
        let unsupported = session.execute("semantic.references", &json!({"offset":metadata})).unwrap();
        assert_eq!(unsupported["unsupported_origin"], true);
        assert_eq!(unsupported["locations"], json!([]));
        // Live unsaved checked entry positions stay exact after a Unicode prefix edit.
        session.execute("file.insert", &json!({"offset":0,"text":"% Việt 😀\n"})).unwrap();
        let live = session.execute("semantic.references", &json!({"offset":caret+"% Việt 😀\n".chars().count()})).unwrap();
        assert_eq!(live["complete"], true);
        assert_eq!(live["locations"][2]["line"], 2);
        assert_eq!(live["locations"][2]["column"], 42);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bib_source);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&child).unwrap(), child_source);
        assert!(session.active_document().unwrap().dirty);
    }

    #[test]
    fn bib_caret_find_references_rejects_ambiguous_malformed_stale_and_recovery() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        let other = root.path().join("other.bib");
        let extra = root.path().join("extra.bib");
        let source = "\\cite{paper}\n";
        let contents = "@misc{paper,title={Paper}}\n";
        let caret = "@misc{pa".chars().count();
        fs::write(&main, source).unwrap();
        fs::write(&bib, contents).unwrap();
        fs::write(&other, "@misc{unrelated,title={Other}}\n").unwrap();
        let inspect = |session: &mut Session| session.execute("semantic.references", &json!({"offset":caret})).unwrap();
        {
            let mut session = Session::with_recovery(storage.path().to_path_buf());
            session.open_project(root.path()).unwrap();
            session.open_file(&bib).unwrap();
            assert_eq!(inspect(&mut session)["complete"], true);
            fs::write(&other, contents).unwrap();
            for include in [true, false] {
                let ambiguous = session.execute("semantic.references", &json!({"offset":caret,"include_declaration":include})).unwrap();
                assert_eq!(ambiguous["complete"], false);
                assert_eq!(ambiguous["ambiguous_declaration"], true);
                assert_eq!(ambiguous["declarations"], 2);
                assert_eq!(ambiguous["locations"], json!([]));
            }
            fs::write(&other, "@misc{broken,title={").unwrap();
            let malformed = inspect(&mut session);
            assert_eq!(malformed["complete"], false);
            assert_eq!(malformed["ambiguous_declaration"], false);
            assert!(malformed["declarations"].is_null());
            fs::write(&other, "@misc{unrelated,title={Other}}\n").unwrap();
            fs::write(&extra, contents).unwrap();
            assert_eq!(inspect(&mut session)["complete"], false);
            fs::remove_file(&extra).unwrap();
            assert_eq!(inspect(&mut session)["complete"], true);
            fs::write(&bib, format!("{contents}% external\n")).unwrap();
            assert_eq!(inspect(&mut session)["complete"], false);
            fs::write(&bib, contents).unwrap();
            session.execute("file.insert", &json!({"offset":contents.chars().count(),"text":"@misc{broken,title={"})).unwrap();
            let active_bad = inspect(&mut session);
            assert_eq!(active_bad["scope"], "literal");
            assert_eq!(active_bad["complete"], false);
            assert_eq!(active_bad["locations"], json!([]));
            session.checkpoint_recovery().unwrap();
        }
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.open_file(&bib).unwrap();
        assert_eq!(session.pending_recovery_count(), 1);
        let pending = inspect(&mut session);
        assert_eq!(pending["complete"], false);
        assert_eq!(pending["locations"], json!([]));
        assert_eq!(session.pending_recovery_count(), 1);
        assert_eq!(fs::read_to_string(&bib).unwrap(), contents);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn latex_citation_completion_fresh_request_rejects_stale_cached_apply() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        let source = "Việt 😀 \\parencite[see][42]{pa, do2024}";
        let cursor = "Việt 😀 \\parencite[see][42]{pa".chars().count();
        let old = "@misc{paperold,title={Old}}\n@misc{do2024,title={Adjacent}}\n";
        let new = "@misc{papernew,title={New}}\n@misc{do2024,title={Adjacent}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&bib, old).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert_eq!(session.interactive_completions(cursor), ["paperold"]);
        fs::write(&bib, new).unwrap();
        // Repeated unchanged render frames reuse the one request, demonstrably
        // not reading the changed file. Explicit commands re-sample it.
        for _ in 0..5 {
            assert_eq!(session.interactive_completions(cursor), ["paperold"]);
        }
        assert_eq!(session.completions(cursor), ["papernew"]);
        assert_eq!(session.execute("editor.completions", &json!({"cursor":cursor})).unwrap()["suggestions"], json!(["papernew"]));
        let revision = session.revision();
        assert!(matches!(session.execute("editor.complete", &json!({"cursor":cursor,"name":"paperold"})), Err(EngineError::CitationCompletionStale)));
        assert_eq!(session.revision(), revision);
        assert_eq!(session.active_document().unwrap().text, source);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(session.interactive_completions(cursor), ["papernew"]);
        // Current buffer text at the same caret, even before mark_dirty's
        // revision increment, is part of the interactive request identity.
        session.active_document_mut().unwrap().text = source.replacen("{pa,", "{do,", 1);
        assert_eq!(session.interactive_completions(cursor), ["do2024"]);
        session.active_document_mut().unwrap().text = source.into();
        assert_eq!(session.interactive_completions(cursor), ["papernew"]);
        let accepted = session.execute("editor.complete", &json!({"cursor":cursor,"name":"papernew"})).unwrap();
        assert_eq!(accepted["cursor"], cursor + "papernew".chars().count() - 2);
        assert_eq!(session.active_document().unwrap().text, source.replacen("{pa,", "{papernew,", 1));
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&bib).unwrap(), new);
        assert!(session.bibliography().find("paperold").is_some());
        assert!(session.bibliography().find("papernew").is_none());
    }

    #[test]
    fn latex_citation_completion_checked_scope_and_explicit_refresh() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        let extra = root.path().join("extra.bib");
        let source = "\\cite{pa}";
        let cursor = "\\cite{pa".chars().count();
        let old = "@misc{paperold,title={Old}}\n";
        let new = "@misc{papernew,title={New}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&bib, old).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert_eq!(session.interactive_completions(cursor), ["paperold"]);
        fs::write(&bib, new).unwrap();
        session.refresh_project().unwrap();
        assert_eq!(session.interactive_completions(cursor), ["papernew"]);
        fs::write(&bib, format!("{new}{new}")).unwrap();
        assert!(session.completions(cursor).is_empty());
        assert!(matches!(session.execute("editor.complete", &json!({"cursor":cursor,"name":"papernew"})), Err(EngineError::CitationCompletionStale)));
        fs::write(&bib, "@misc{broken,title={").unwrap();
        assert!(session.completions(cursor).is_empty());
        fs::write(&bib, new).unwrap();
        fs::write(&extra, old).unwrap();
        assert!(session.completions(cursor).is_empty());
        fs::remove_file(&extra).unwrap();
        session.open_file(&bib).unwrap();
        session.execute("file.insert", &json!({"offset":new.chars().count(),"text":old})).unwrap();
        session.open_file(&main).unwrap();
        assert_eq!(session.completions(cursor), ["papernew", "paperold"]);
        fs::write(&bib, old).unwrap();
        assert!(session.completions(cursor).is_empty());
        assert_eq!(session.active_document().unwrap().text, source);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn latex_supported_citation_completion_and_invocation_share_literal_evidence() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        let source = "Việt 😀 \\parencite[see][42]{ng, do2024}\n% \\cite{nguyen2024}\n\\begin{verbatim}\n\\cite{nguyen2024}\n\\end{verbatim}\n";
        fs::write(&main, source).unwrap();
        fs::write(&bib, "@misc{nguyen2024,title={A}}\n@misc{do2024,title={B}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cursor = source[..source.find("ng,").unwrap() + 2].chars().count();
        assert_eq!(session.completions(cursor), vec!["nguyen2024"]);
        session.execute("editor.complete", &json!({"cursor":cursor,"name":"nguyen2024"})).unwrap();
        let active = session.active_document().unwrap().text.clone();
        assert_eq!(active, source.replacen("{ng,", "{nguyen2024,", 1));
        let key = active[..active.find("nguyen2024").unwrap()].chars().count() + 1;
        let definition = session.definition(key).unwrap();
        assert_eq!(definition["path"], bib.to_str().unwrap());
        let refs = session.execute("semantic.references", &json!({"offset":key})).unwrap();
        assert_eq!(refs["locations"].as_array().unwrap().len(), 2);
        for (byte, _) in active.match_indices("nguyen2024").skip(1) {
            let cursor = active[..byte].chars().count() + 1;
            assert!(session.definition(cursor).unwrap()["path"].is_null());
            assert!(session.execute("semantic.references", &json!({"offset":cursor})).unwrap()["locations"].as_array().unwrap().is_empty());
        }
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn latex_citation_f12_uses_unique_checked_live_bibliography_key() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        let extra = root.path().join("extra.bib");
        let source = "Việt \\parencite[see][42]{key}\n";
        let definition = "@misc{other,title={Other}} @misc{key,title={Known}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&bib, definition).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let cursor = source[..source.find("key").unwrap()].chars().count() + 1;
        let found = session.definition(cursor).unwrap();
        assert_eq!(found["path"], bib.to_str().unwrap());
        assert_eq!(found["line"], 1);
        assert_eq!(found["column"], definition.find("key").unwrap() + 1);
        fs::write(&extra, "@misc{key,title={Duplicate}}").unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        fs::remove_file(&extra).unwrap();
        fs::write(&bib, format!("{definition}@misc{{key,title={{Duplicate}}}}")).unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        fs::write(&bib, "@misc{key,title={Malformed").unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        fs::write(&bib, "@misc{other,title={Missing}}").unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        fs::write(&bib, definition).unwrap();
        session.open_file(&bib).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"% live\n"})).unwrap();
        session.open_file(&main).unwrap();
        assert_eq!(session.definition(cursor).unwrap()["line"], 2);
        fs::write(&bib, "@misc{key,title={External}}").unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn latex_literal_completion_rejects_hidden_dynamic_and_unrelated_commands() {
        for (source, expected) in [
            ("\\textcite*[see][42]{ng,do2024}", true),
            ("\\autocite[see]{\n  ng,do2024}", true),
            ("\\cite{ng", true),
            ("% \\cite{ng}", false),
            ("\\begin{verbatim}\n\\cite{ng}\n\\end{verbatim}", false),
            ("\\newcommand{\\x}{\\cite{ng}}", false),
            ("\\citestyle{ng}", false),
            ("\\citecustom{ng}", false),
            ("\\cites{ng}{other}", false),
            ("\\cite{\\dynamic,ng}", false),
        ] {
            let cursor = source[..source.find("ng").unwrap() + 2].chars().count();
            let reference = completion::reference(source, cursor, FileKind::Tex);
            assert_eq!(reference.is_some(), expected, "{source}");
            if let Some(reference) = reference {
                assert_eq!(reference.prefix, "ng");
                assert_eq!(reference.kind, completion::ReferenceKind::Citation);
            }
        }
    }

    #[test]
    fn latex_label_completion_uses_per_path_live_literal_namespace() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let chapter = root.path().join("chapter.tex");
        let other = root.path().join("other.tex");
        let source = "Việt \\ref{sec:}\n";
        let chapter_text = "\\label{sec:old}\n\\label{sec:shared}\n% \\label{sec:ghost}\n\\begin{verbatim}\n\\label{sec:verbatim}\n\\end{verbatim}\n";
        fs::write(&main, source).unwrap();
        fs::write(&chapter, chapter_text).unwrap();
        fs::write(&other, "\\label{sec:shared}\n").unwrap();
        fs::write(root.path().join("mixed.typ"), "<sec:typst>\n").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let offset = source[..source.find("sec:").unwrap() + "sec:".len()].chars().count();
        assert_eq!(session.completions(offset), vec!["sec:old", "sec:shared"]);
        session.open_file(&chapter).unwrap();
        session.active_document_mut().unwrap().text = "\\label{\n sec:new}\n".into();
        session.mark_dirty(session.active_index().unwrap());
        session.open_file(&main).unwrap();
        assert_eq!(session.completions(offset), vec!["sec:new", "sec:shared"]);
        // No disk scan on repeated completion: unopened source changes only
        // become visible on explicit project refresh.
        fs::write(&other, "\\label{sec:diskchange}\n").unwrap();
        assert_eq!(session.completions(offset), vec!["sec:new", "sec:shared"]);
        session.refresh_project().unwrap();
        assert_eq!(session.completions(offset), vec!["sec:diskchange", "sec:new"]);
        session.documents.push(Document {
            path: chapter.clone(),
            relative: "chapter.tex".into(),
            text: chapter_text.into(),
            original: chapter_text.into(),
            dirty: false,
        });
        assert!(session.completions(offset).is_empty());
        session.documents.pop();
        session.execute("editor.complete", &json!({"cursor":offset,"name":"sec:new"})).unwrap();
        assert_eq!(session.active_document().unwrap().text, "Việt \\ref{sec:new}\n");
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&chapter).unwrap(), chapter_text);
    }

    #[test]
    fn latex_label_completion_explicit_unindexed_source_is_checked_and_live_only() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let added = root.path().join("new.tex");
        let external = outside.path().join("external.tex");
        let text = "\\ref{sec:}\n";
        fs::write(&main, text).unwrap();
        let mut session = Session::new();
        assert!(session.open_file(&main).is_err());
        session.open_project(root.path()).unwrap();
        fs::write(&added, "\\label{sec:new}\n\\ref{sec:}\n").unwrap();
        let index = session.open_file(&added).unwrap();
        let cursor = "\\label{sec:new}\n\\ref{sec:".chars().count();
        assert_eq!(session.completions(cursor), vec!["sec:new"]);
        session.open_file(&main).unwrap();
        let cursor = "\\ref{sec:".chars().count();
        assert_eq!(session.completions(cursor), vec!["sec:new"]);
        assert!(session.close_document(index));
        assert!(session.completions(cursor).is_empty());
        fs::write(&external, "\\label{sec:external}\n\\ref{sec:}\n").unwrap();
        // Historical no-recovery direct API may permit external file opening;
        // it must not grant checked completion index membership.
        if session.open_file(&external).is_ok() {
            assert!(session.completions("\\label{sec:external}\n\\ref{sec:".chars().count()).is_empty());
        }
        assert_eq!(fs::read_to_string(&main).unwrap(), text);
    }

    #[test]
    fn external_latex_find_references_separates_namespaces_and_includes_live_sources() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let chapter = root.path().join("chapter.tex");
        let bib = root.path().join("refs.bib");
        let source = "Việt \\ref{same}\n\\cite{same}\n% \\ref{same}\n";
        let chapter_text = "\\label{same}\n\\cref{same,other}\n\\citep{same}\n";
        let bib_text = "@misc{same,title={One}} @misc{same,title={Two}}\n";
        fs::write(&main, source).unwrap();
        fs::write(&chapter, chapter_text).unwrap();
        fs::write(&bib, bib_text).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&main).unwrap();
        let label_offset = source[..source.find("same").unwrap()].chars().count() + 1;
        let cite_offset = source[..source.find("\\cite{").unwrap() + "\\cite{".len()].chars().count() + 1;
        let report = session.execute("semantic.references", &json!({"offset":label_offset})).unwrap();
        let positions = report["locations"].as_array().unwrap();
        assert_eq!(positions.len(), 3, "{report}");
        assert!(
            positions
                .iter()
                .any(|row| row["path"] == main.to_str().unwrap() && row["line"] == 1 && row["column"] == "Việt \\ref{".chars().count() + 1)
        );
        assert!(positions.iter().any(|row| row["path"] == chapter.to_str().unwrap() && row["line"] == 1 && row["kind"] == "declaration"));
        let uses_only = session.execute("semantic.references", &json!({"offset":label_offset,"include_declaration":false})).unwrap();
        assert_eq!(uses_only["locations"].as_array().unwrap().len(), 2);
        let citations = session.execute("semantic.references", &json!({"offset":cite_offset})).unwrap();
        assert_eq!(citations["locations"].as_array().unwrap().len(), 4);
        assert_eq!(citations["declarations"], 2);
        assert_eq!(citations["scope"], "literal");
        let rows = citations["locations"].as_array().unwrap();
        assert!(
            rows.iter()
                .filter(|row| row["path"] == bib.to_str().unwrap())
                .map(|row| row["column"].as_u64().unwrap())
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == 2
        );
        session.open_file(&chapter).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"\\ref{same}\n"})).unwrap();
        session.open_file(&main).unwrap();
        let updated = session.execute("semantic.references", &json!({"offset":label_offset})).unwrap();
        assert_eq!(updated["locations"].as_array().unwrap().len(), 4);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&chapter).unwrap(), chapter_text);
        assert_eq!(fs::read_to_string(&bib).unwrap(), bib_text);
    }

    #[test]
    fn external_latex_find_references_reports_limits_stale_inventory_and_bib_errors() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let bib = root.path().join("refs.bib");
        let extra = root.path().join("extra.tex");
        let source = format!("\\label{{key}}\n{}\\parencite[see]{{\n  paper\n}}\n", "\\ref{key}\n".repeat(501));
        fs::write(&main, &source).unwrap();
        fs::write(&bib, "@misc{paper,title={Open").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let key_offset = source.find("key").unwrap() + 1; // declaration under caret
        let report = session.execute("semantic.references", &json!({"offset":key_offset})).unwrap();
        assert_eq!(report["scope"], "literal");
        assert_eq!(report["declarations"], 1);
        assert_eq!(report["complete"], false);
        assert_eq!(report["truncated"], true);
        assert_eq!(report["locations"].as_array().unwrap().len(), 500);
        fs::write(&extra, "\\ref{key}").unwrap();
        let partial = session.execute("semantic.references", &json!({"offset":key_offset})).unwrap();
        assert_eq!(partial["complete"], false);
        assert_eq!(partial["truncated"], false);
        assert!(partial["locations"].as_array().unwrap().is_empty());
        assert!(partial["declarations"].is_null());
        fs::remove_file(&extra).unwrap();
        let citation = source.find("paper").unwrap() + 1;
        let malformed = session.execute("semantic.references", &json!({"offset":citation})).unwrap();
        assert_eq!(malformed["scope"], "literal");
        assert_eq!(malformed["complete"], false);
        assert!(malformed["locations"].as_array().unwrap().is_empty());
        let uses = session.execute("semantic.references", &json!({"offset":citation,"include_declaration":false})).unwrap();
        assert_eq!(uses["complete"], true);
        assert!(uses["declarations"].is_null());
        let rows = uses["locations"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["column"], 3);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn external_latex_find_references_revalidates_row_bytes_and_revision_before_opening() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let chapter = root.path().join("chapter.tex");
        let source = "\\ref{key}\n";
        let definition = "\\label{key}\n";
        fs::write(&main, source).unwrap();
        fs::write(&chapter, definition).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&main).unwrap();
        let report = session.execute("semantic.references", &json!({"offset":source.find("key").unwrap()+1})).unwrap();
        let row = report["locations"].as_array().unwrap().iter().find(|row| row["path"] == chapter.to_str().unwrap()).unwrap();
        let digest = row["source_digest"].as_str().unwrap();
        let revision = report["revision"].as_u64().unwrap();
        fs::write(&chapter, "Changed").unwrap();
        assert!(matches!(session.open_checked_literal_reference(&chapter, revision, digest), Err(EngineError::SemanticReferenceStale)));
        assert_eq!(session.documents().len(), 1);
        assert_eq!(session.active_document().unwrap().path, main);
        fs::write(&chapter, definition).unwrap();
        session.open_checked_literal_reference(&chapter, revision, digest).unwrap();
        assert_eq!(session.active_document().unwrap().text, definition);
        session.execute("file.insert", &json!({"offset":0,"text":"% live\n"})).unwrap();
        assert!(matches!(session.open_checked_literal_reference(&chapter, revision, digest), Err(EngineError::SemanticReferenceStale)));
        assert_eq!(fs::read_to_string(&chapter).unwrap(), definition);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn latex_definition_uses_unique_literal_checked_live_label_location() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let actual = root.path().join("z-actual.tex");
        let commented = root.path().join("a-comment.tex");
        let main_text = "\\ref{sec:real} \\cite{sec:real}\n";
        let actual_text = "\\section{Actual}\n\\label{\n  sec:real}\n";
        fs::write(&main, main_text).unwrap();
        fs::write(&commented, "% \\label{sec:real}\n\\begin{verbatim}\n\\label{sec:real}\n\\end{verbatim}\n").unwrap();
        fs::write(&actual, actual_text).unwrap();
        fs::write(root.path().join("unrelated.typ"), "<sec:real>").unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&main).unwrap();
        let cursor = main_text.find("sec:real").unwrap() + 2;
        let location = session.definition(cursor).unwrap();
        assert_eq!(location["path"], actual.to_str().unwrap());
        assert_eq!(location["line"], 3);
        assert_eq!(location["column"], 3);
        session.open_file(&actual).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"% edited\n"})).unwrap();
        session.open_file(&main).unwrap();
        let location = session.definition(cursor).unwrap();
        assert_eq!(location["path"], actual.to_str().unwrap());
        assert_eq!(location["line"], 4);
        assert_eq!(location["column"], 3);
        let cite_cursor = main_text.rfind("sec:real").unwrap() + 2;
        assert!(session.definition(cite_cursor).unwrap()["path"].is_null());
        session.open_file(&commented).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"\\label{sec:real}\n"})).unwrap();
        session.open_file(&main).unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        assert_eq!(fs::read_to_string(&actual).unwrap(), actual_text);
        assert_eq!(fs::read_to_string(&main).unwrap(), main_text);
    }

    #[test]
    fn latex_definition_refuses_stale_inventory_and_unresolved_recovery() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let actual = root.path().join("actual.tex");
        let chapter = root.path().join("chapter.tex");
        let extra = root.path().join("extra.tex");
        let source = "\\ref{key}\n";
        let definition = "\\label{key}\n";
        fs::write(&main, source).unwrap();
        fs::write(&actual, definition).unwrap();
        fs::write(&chapter, "Other").unwrap();
        let cursor = source.find("key").unwrap() + 1;
        {
            let mut first = Session::with_recovery(storage.path().to_path_buf());
            first.open_project(root.path()).unwrap();
            first.open_file(&main).unwrap();
            assert_eq!(first.definition(cursor).unwrap()["path"], actual.to_str().unwrap());
            fs::write(&extra, definition).unwrap();
            assert!(first.definition(cursor).unwrap()["path"].is_null());
            assert_eq!(first.documents().len(), 1);
            fs::remove_file(&extra).unwrap();
            assert_eq!(first.definition(cursor).unwrap()["path"], actual.to_str().unwrap());
            first.open_file(&chapter).unwrap();
            first.execute("file.insert", &json!({"offset":0,"text":definition})).unwrap();
            first.checkpoint_recovery().unwrap();
        }
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.open_file(&main).unwrap();
        assert_eq!(session.pending_recovery_count(), 1);
        assert!(session.has_pending_draft(&chapter));
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        assert_eq!(session.pending_recovery_count(), 1);
        assert_eq!(session.documents().len(), 1);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&chapter).unwrap(), "Other");
        session.execute("recovery.restore", &json!({})).unwrap();
        assert!(session.documents().iter().any(|doc| doc.path == chapter && doc.dirty && doc.text == format!("{definition}Other")));
        session.open_file(&main).unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(fs::read_to_string(&actual).unwrap(), definition);
    }

    #[cfg(unix)]
    #[test]
    fn latex_definition_refuses_unreadable_checked_inventory_and_conflicting_open_source() {
        let root = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let actual = root.path().join("actual.tex");
        let other = root.path().join("other.tex");
        let source = "\\ref{key}\n";
        let original = "Việt \\label{key}\n";
        fs::write(&main, source).unwrap();
        fs::write(&actual, original).unwrap();
        fs::write(&other, "Other").unwrap();
        let external_source = external.path().join("outside.tex");
        fs::write(&external_source, "\\label{key}").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(&main).unwrap();
        let cursor = source.find("key").unwrap() + 1;
        let position = session.definition(cursor).unwrap();
        assert_eq!(position["path"], actual.to_str().unwrap());
        assert_eq!(position["column"], "Việt \\label{".chars().count() + 1);
        fs::remove_file(&other).unwrap();
        std::os::unix::fs::symlink(&external_source, &other).unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        assert_eq!(session.documents().len(), 1);
        fs::remove_file(&other).unwrap();
        fs::write(&other, "Other").unwrap();
        session.open_file(&actual).unwrap();
        session.execute("file.insert", &json!({"offset":0,"text":"% live\n"})).unwrap();
        fs::write(&actual, "External change").unwrap();
        session.open_file(&main).unwrap();
        assert!(session.definition(cursor).unwrap()["path"].is_null());
        assert_eq!(fs::read_to_string(&actual).unwrap(), "External change");
        assert_eq!(fs::read_to_string(&external_source).unwrap(), "\\label{key}");
    }

    #[test]
    fn definitions_and_stats_work_across_files() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let source =
            "\\documentclass{article}\n\\begin{document}\n\\cite{smith2020}\n\\ref{fig:one}\n\\input{sections/other}\n\\end{document}\nTwo words.\n";
        fs::write(&main, source).unwrap();
        fs::create_dir(root.path().join("sections")).unwrap();
        fs::write(root.path().join("sections/other.tex"), "\\section{One}\n\\label{fig:one}\n").unwrap();
        fs::write(root.path().join("references.bib"), "@article{smith2020, title = {A paper}, year = {2020}}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let text = session.active_document().unwrap().text.clone();
        let cite = text.find("smith2020").unwrap() + 2;
        let found = session.execute("editor.definition", &json!({ "cursor": cite })).unwrap();
        assert!(found["path"].as_str().unwrap().ends_with("references.bib"));
        assert_eq!(found["line"], 1);
        let reference = text.find("fig:one").unwrap() + 1;
        let found = session.execute("editor.definition", &json!({ "cursor": reference })).unwrap();
        assert!(Path::new(found["path"].as_str().unwrap()).ends_with(Path::new("sections").join("other.tex")));
        assert_eq!(found["line"], 2);
        let input = text.find("sections/other").unwrap() + 2;
        let found = session.execute("editor.definition", &json!({ "cursor": input })).unwrap();
        assert!(Path::new(found["path"].as_str().unwrap()).ends_with(Path::new("sections").join("other.tex")));
        let stats = session.execute("document.stats", &json!({})).unwrap();
        assert!(stats["words"].as_u64().unwrap() >= 2);
        assert!(stats["charactersNoSpaces"].as_u64().unwrap() > 0);
    }

    #[test]
    fn autosave_writes_dirty_buffers_and_marks_them_saved() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "start\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "new " })).unwrap();
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(session.autosave().unwrap(), 1);
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "new start\n");
    }

    #[test]
    fn committed_mutations_keep_known_state_when_concurrent_scan_fails() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let revision = session.revision();
        let deep = root.path().join("d/".repeat(13));
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("external.txt"), "").unwrap();
        let path = root.path().canonicalize().unwrap().join("created.tex");
        // Simulate another writer replacing the committed path before refresh.
        fs::write(&path, "replacement owned by another writer").unwrap();
        assert!(session.finish_file_mutation(None, Some(&path)).is_some());
        assert_eq!(fs::read_to_string(&path).unwrap(), "replacement owned by another writer");
        assert!(session.project().unwrap().files().iter().any(|file| file.path == path));
        assert!(session.revision() > revision);
        let renamed = path.with_file_name("renamed.tex");
        fs::rename(&path, &renamed).unwrap();
        assert!(session.finish_file_mutation(Some(&path), Some(&renamed)).is_some());
        assert!(session.project().unwrap().files().iter().any(|file| file.path == renamed));
        fs::remove_file(&renamed).unwrap();
        assert!(session.finish_file_mutation(Some(&renamed), None).is_some());
        assert!(session.project().unwrap().files().iter().all(|file| file.path != renamed));
    }

    #[test]
    fn invalid_main_extension_and_destination_conflict_do_not_move_source() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("existing.tex"), "keep").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(session.rename_file("main.tex", "main.txt").is_err());
        assert!(session.rename_file("main.tex", "existing.tex").is_err());
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "main");
        assert_eq!(fs::read_to_string(root.path().join("existing.tex")).unwrap(), "keep");
        assert!(!root.path().join("main.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn rename_via_internal_alias_keeps_canonical_document_identity() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("section.tex"), "section").unwrap();
        fs::create_dir(root.path().join("real")).unwrap();
        std::os::unix::fs::symlink(root.path().join("real"), root.path().join("alias")).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.open_file(root.path().join("section.tex")).unwrap();
        session.rename_file("section.tex", "alias/section.tex").unwrap();
        session.open_file(root.path().join("real/section.tex")).unwrap();
        assert_eq!(session.documents().len(), 2);
        assert_eq!(session.active_document().unwrap().path, root.path().join("real/section.tex").canonicalize().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn alias_to_depth_limit_cannot_create_or_import_deeper_sources() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        let deep = root.path().join("d/".repeat(12));
        fs::create_dir_all(&deep).unwrap();
        std::os::unix::fs::symlink(&deep, root.path().join("alias")).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(session.create_file("alias/child/new.tex", "new").is_err());
        assert!(session.import_file(&root.path().join("main.tex"), Some("alias/child/import.tex")).is_err());
        assert!(!deep.join("child").exists());
        assert!(Project::open(root.path()).is_ok());
    }

    #[test]
    fn renaming_dirty_document_checkpoints_draft_under_new_path() {
        let root = tempfile::tempdir().unwrap();
        let recovery = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("section.tex"), "disk").unwrap();
        let mut session = Session::with_recovery(recovery.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.open_file(root.path().join("section.tex")).unwrap();
        session.execute("file.insert", &json!({"text": "unsaved"})).unwrap();
        session.checkpoint_recovery().unwrap();
        session.rename_file("section.tex", "renamed.tex").unwrap();
        drop(session);
        let mut reopened = Session::with_recovery(recovery.path().to_path_buf());
        reopened.open_project(root.path()).unwrap();
        assert!(reopened.has_pending_draft(&root.path().join("renamed.tex").canonicalize().unwrap()));
        assert!(!reopened.has_pending_draft(&root.path().join("section.tex")));
    }

    #[test]
    fn bib_file_mutations_refresh_loaded_keys_and_paths() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.create_file("refs.bib", "@misc{fresh, title={New}}\n").unwrap();
        assert_eq!(session.bibliography.entry_count(), 1);
        session.rename_file("refs.bib", "renamed.bib").unwrap();
        assert!(session.bibliography.files.iter().all(|file| file.path.ends_with("renamed.bib")));
        session.delete_file("renamed.bib").unwrap();
        assert_eq!(session.bibliography.entry_count(), 0);
    }

    #[cfg(windows)]
    #[test]
    fn windows_noclobber_rename_preserves_both_files_on_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("from.tex");
        let to = dir.path().join("to.tex");
        fs::write(&from, "source").unwrap();
        fs::write(&to, "destination").unwrap();
        let mut permissions = fs::metadata(&from).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&from, permissions).unwrap();
        use std::os::windows::fs::MetadataExt;
        let attributes = fs::metadata(&from).unwrap().file_attributes();
        assert!(rename_noclobber_windows(&from, &to).is_err());
        assert_eq!(fs::metadata(&from).unwrap().file_attributes(), attributes);
        assert_eq!(fs::read_to_string(&from).unwrap(), "source");
        assert_eq!(fs::read_to_string(&to).unwrap(), "destination");
        fs::remove_file(&to).unwrap();
        rename_noclobber_windows(&from, &to).unwrap();
        assert!(!from.exists());
        assert_eq!(fs::read_to_string(&to).unwrap(), "source");
        assert_eq!(fs::metadata(&to).unwrap().file_attributes(), attributes);
        let mut permissions = fs::metadata(&to).unwrap().permissions();
        permissions.set_readonly(false);
        fs::set_permissions(&to, permissions).unwrap();
    }

    #[test]
    fn pending_destination_draft_blocks_rename_and_delete_clears_checkpoint() {
        let root = tempfile::tempdir().unwrap();
        let recovery = tempfile::tempdir().unwrap();
        for name in ["main.tex", "a.tex", "b.tex"] {
            fs::write(root.path().join(name), "disk").unwrap();
        }
        {
            let mut session = Session::with_recovery(recovery.path().to_path_buf());
            session.open_project(root.path()).unwrap();
            for name in ["a.tex", "b.tex"] {
                session.open_file(root.path().join(name)).unwrap();
                session.execute("file.insert", &json!({"text": "draft"})).unwrap();
            }
            session.checkpoint_recovery().unwrap();
        }
        fs::remove_file(root.path().join("b.tex")).unwrap();
        let mut session = Session::with_recovery(recovery.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        assert_eq!(session.pending_recovery_count(), 2);
        assert!(session.rename_file("a.tex", "b.tex").is_err());
        assert!(root.path().join("a.tex").exists());
        assert!(!root.path().join("b.tex").exists());
        session.delete_file("a.tex").unwrap();
        drop(session);
        let mut reopened = Session::with_recovery(recovery.path().to_path_buf());
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 1);
        assert!(!reopened.has_pending_draft(&root.path().join("a.tex")));
    }

    #[test]
    fn deleting_dirty_document_removes_persisted_recovery_draft() {
        let root = tempfile::tempdir().unwrap();
        let recovery = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("section.tex"), "disk").unwrap();
        let mut session = Session::with_recovery(recovery.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.open_file(root.path().join("section.tex")).unwrap();
        session.execute("file.insert", &json!({"text": "draft"})).unwrap();
        session.checkpoint_recovery().unwrap();
        session.delete_file("section.tex").unwrap();
        drop(session);
        let mut reopened = Session::with_recovery(recovery.path().to_path_buf());
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 0);
    }

    #[test]
    fn rename_rejects_restored_missing_destination_document_before_mutation() {
        let root = tempfile::tempdir().unwrap();
        let recovery = tempfile::tempdir().unwrap();
        for name in ["main.tex", "a.tex", "b.tex"] {
            fs::write(root.path().join(name), "disk").unwrap();
        }
        {
            let mut session = Session::with_recovery(recovery.path().to_path_buf());
            session.open_project(root.path()).unwrap();
            session.open_file(root.path().join("b.tex")).unwrap();
            session.execute("file.insert", &json!({"text": "draft"})).unwrap();
            session.checkpoint_recovery().unwrap();
        }
        fs::remove_file(root.path().join("b.tex")).unwrap();
        let mut session = Session::with_recovery(recovery.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.restore_drafts().unwrap();
        assert_eq!(session.pending_recovery_count(), 0);
        let revision = session.revision();
        assert!(session.rename_file("a.tex", "b.tex").is_err());
        assert!(root.path().join("a.tex").exists());
        assert!(!root.path().join("b.tex").exists());
        assert_eq!(session.revision(), revision);
        assert!(session.documents().iter().any(|doc| doc.path.ends_with("b.tex") && doc.dirty));
    }

    #[test]
    fn configured_main_cannot_be_renamed_without_updating_config() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        let config = "main = 'main.tex'\n";
        fs::write(root.path().join("pho-typeset.toml"), config).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        assert!(session.rename_file("main.tex", "paper.tex").unwrap_err().to_string().contains("pho-typeset.toml"));
        assert_eq!(fs::read_to_string(root.path().join("pho-typeset.toml")).unwrap(), config);
        assert!(root.path().join("main.tex").exists());
        assert!(!root.path().join("paper.tex").exists());
        assert!(Project::open(root.path()).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn windows_rename_accepts_native_unpaired_surrogate_paths() {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};
        let root = tempfile::tempdir().unwrap();
        let native = root.path().join(OsString::from_wide(&[b'd' as u16, 0xD800]));
        fs::create_dir(&native).unwrap();
        let source = native.join("section.tex");
        let target = native.join("renamed.tex");
        assert!(source.to_str().is_none());
        fs::write(&source, "source").unwrap();
        rename_noclobber_windows(&source, &target).unwrap();
        assert!(!source.exists());
        assert_eq!(fs::read_to_string(target).unwrap(), "source");
    }

    #[test]
    fn configured_main_is_protected_when_session_uses_alternate_main() {
        let root = tempfile::tempdir().unwrap();
        for name in ["main.tex", "alternate.tex"] {
            fs::write(root.path().join(name), "source").unwrap();
        }
        let config = "main = 'main.tex'\n";
        fs::write(root.path().join("pho-typeset.toml"), config).unwrap();
        let mut session = Session::new();
        session.open_project_inner(root.path(), Some(Path::new("alternate.tex")), false).unwrap();
        assert_eq!(session.project().unwrap().main_relative(), "alternate.tex");
        let revision = session.revision();
        assert!(session.rename_file("main.tex", "paper.tex").unwrap_err().to_string().contains("pho-typeset.toml"));
        assert!(root.path().join("main.tex").exists());
        assert!(!root.path().join("paper.tex").exists());
        assert_eq!(session.revision(), revision);
        assert_eq!(fs::read_to_string(root.path().join("pho-typeset.toml")).unwrap(), config);
        assert!(Project::open(root.path()).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn windows_missing_recovery_paths_reserve_case_variants() {
        let root = tempfile::tempdir().unwrap();
        let lower = root.path().join("b.tex");
        let upper = root.path().join("B.tex");
        assert!(rename_paths_conflict(&lower, &upper));
        assert!(!rename_paths_conflict(&lower, &root.path().join("different.tex")));
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("a.tex"), "source").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.documents.push(Document { path: lower, relative: "b.tex".into(), original: "".into(), text: "restored".into(), dirty: true });
        assert!(session.rename_file("a.tex", "B.tex").is_err());
        assert_eq!(fs::read_to_string(root.path().join("a.tex")).unwrap(), "source");
        assert!(!upper.exists());
    }

    #[test]
    fn live_config_change_releases_old_path_and_protects_new_main_from_rename_and_delete() {
        let root = tempfile::tempdir().unwrap();
        for name in ["main.tex", "alternate.tex", "session.tex"] {
            fs::write(root.path().join(name), "source").unwrap();
        }
        let config = root.path().join("pho-typeset.toml");
        fs::write(&config, "main = 'main.tex'\n").unwrap();
        let mut session = Session::new();
        session.open_project_inner(root.path(), Some(Path::new("session.tex")), false).unwrap();
        fs::write(&config, "main = 'alternate.tex'\n").unwrap();
        assert!(session.rename_file("alternate.tex", "moved.tex").is_err());
        assert!(session.delete_file("alternate.tex").is_err());
        assert!(root.path().join("alternate.tex").exists());
        session.rename_file("main.tex", "paper.tex").unwrap();
        assert!(root.path().join("paper.tex").exists());
        assert_eq!(Project::open(root.path()).unwrap().main_relative(), "alternate.tex");
    }

    #[test]
    fn configured_main_delete_is_blocked_with_explicit_alternate_session() {
        let root = tempfile::tempdir().unwrap();
        for name in ["main.tex", "alternate.tex"] {
            fs::write(root.path().join(name), "source").unwrap();
        }
        fs::write(root.path().join("pho-typeset.toml"), "main = 'main.tex'\n").unwrap();
        let mut session = Session::new();
        session.open_project_inner(root.path(), Some(Path::new("alternate.tex")), false).unwrap();
        assert!(session.delete_file("main.tex").is_err());
        assert!(root.path().join("main.tex").exists());
        assert!(Project::open(root.path()).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn windows_conflicts_do_not_reserve_unrelated_unicode_or_new_directories() {
        let root = tempfile::tempdir().unwrap();
        assert!(!rename_paths_conflict(&root.path().join("main.tex"), &root.path().join("résumé.tex")));
        assert!(!rename_paths_conflict(&root.path().join("main.tex"), &root.path().join("new/main.tex")));
        assert!(rename_paths_conflict(&root.path().join("résumé.tex"), &root.path().join("RÉSUMÉ.tex")));
        for name in ["main.tex", "section.tex"] {
            fs::write(root.path().join(name), "source").unwrap();
        }
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.rename_file("section.tex", "résumé.tex").unwrap();
        session.rename_file("résumé.tex", "new/main.tex").unwrap();
        assert!(root.path().join("new/main.tex").exists());
        assert!(root.path().join("main.tex").exists());
    }

    #[test]
    fn main_rename_reloads_live_build_configuration_after_commit() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "engine = 'xelatex'\n").unwrap();
        session.rename_file("main.tex", "paper.tex").unwrap();
        let project = session.project().unwrap();
        assert_eq!(project.main_relative(), "paper.tex");
        assert_eq!(project.config().engine(), Some(pho_typeset_project::Engine::XeLatex));
    }

    #[test]
    fn failed_config_reload_keeps_committed_main_path_and_returns_warning() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let old = root.path().canonicalize().unwrap().join("main.tex");
        let new = old.with_file_name("paper.tex");
        fs::rename(&old, &new).unwrap();
        fs::write(root.path().join("pho-typeset.toml"), "[broken").unwrap();
        let revision = session.revision();
        assert!(session.finish_file_mutation(Some(&old), Some(&new)).is_some());
        assert_eq!(session.project().unwrap().main(), new);
        assert!(new.exists());
        assert!(session.revision() > revision);
    }

    #[cfg(windows)]
    #[test]
    fn windows_ordinal_comparison_does_not_expand_sharp_s() {
        let root = tempfile::tempdir().unwrap();
        assert!(!rename_paths_conflict(&root.path().join("straße.tex"), &root.path().join("strasse.tex")));
        assert!(rename_paths_conflict(&root.path().join("résumé.tex"), &root.path().join("RÉSUMÉ.tex")));
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("a.tex"), "source").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.documents.push(Document {
            path: root.path().join("straße.tex"),
            relative: "straße.tex".into(),
            original: "".into(),
            text: "draft".into(),
            dirty: true,
        });
        session.rename_file("a.tex", "strasse.tex").unwrap();
        assert!(root.path().join("strasse.tex").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_missing_reservations_follow_volume_case_rules() {
        let root = tempfile::tempdir().unwrap();
        let lower = root.path().join("b.tex");
        let upper = root.path().join("B.tex");
        fs::write(&lower, "probe").unwrap();
        let case_insensitive = upper.exists();
        fs::remove_file(&lower).unwrap();
        assert_eq!(macos_paths_conflict(&lower, &upper).unwrap(), case_insensitive);
        assert!(!macos_paths_conflict(&lower, &root.path().join("other.tex")).unwrap());
        assert!(!macos_paths_conflict(&lower, &root.path().join("new/b.tex")).unwrap());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        for pending in [true, false] {
            fs::write(root.path().join("main.tex"), "main").unwrap();
            fs::write(root.path().join("a.tex"), "source").unwrap();
            let recovery = tempfile::tempdir().unwrap();
            let mut session = Session::with_recovery(recovery.path().to_path_buf());
            session.open_project(root.path()).unwrap();
            let canonical_root = session.project().unwrap().root().to_path_buf();
            if pending {
                session.recovery.as_mut().unwrap().pending.push(Draft {
                    path: "b.tex".into(),
                    original: "".into(),
                    text: "draft".into(),
                    local_reference: false,
                });
            } else {
                session.documents.push(Document {
                    path: canonical_root.join("b.tex"),
                    relative: "b.tex".into(),
                    original: "".into(),
                    text: "draft".into(),
                    dirty: true,
                });
            }
            let result = session.rename_file("a.tex", "B.tex");
            assert_eq!(result.is_err(), case_insensitive);
            if case_insensitive {
                assert_eq!(fs::read_to_string(root.path().join("a.tex")).unwrap(), "source");
                assert!(!upper.exists());
            } else {
                fs::remove_file(&upper).unwrap();
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_reservation_probe_uses_writable_destination_below_readonly_root() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let chapters = root.path().join("chapters");
        fs::create_dir(&chapters).unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(chapters.join("section.tex"), "section").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let permissions = fs::metadata(root.path()).unwrap().permissions();
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o555)).unwrap();
        let comparison = macos_paths_conflict(&root.path().join("main.tex"), &chapters.join("renamed.tex"));
        let rename = session.rename_file("chapters/section.tex", "chapters/renamed.tex");
        fs::set_permissions(root.path(), permissions).unwrap();
        assert!(!comparison.unwrap());
        rename.unwrap();
        assert!(chapters.join("renamed.tex").is_file());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_pending_draft_parent_alias_reserves_canonical_destination() {
        let root = tempfile::tempdir().unwrap();
        let recovery = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("real")).unwrap();
        fs::write(root.path().join("main.tex"), "main").unwrap();
        fs::write(root.path().join("a.tex"), "source").unwrap();
        std::os::unix::fs::symlink(root.path().join("real"), root.path().join("old")).unwrap();
        assert!(macos_paths_conflict(&root.path().join("old/b.tex"), &root.path().join("real/b.tex")).unwrap());
        let mut session = Session::with_recovery(recovery.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.recovery.as_mut().unwrap().pending.push(Draft {
            path: "old/b.tex".into(),
            original: "".into(),
            text: "draft".into(),
            local_reference: false,
        });
        assert!(session.rename_file("a.tex", "real/b.tex").is_err());
        assert_eq!(fs::read_to_string(root.path().join("a.tex")).unwrap(), "source");
        assert!(!root.path().join("real/b.tex").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_probe_near_path_limit_uses_only_component_relative_operations() {
        use std::os::unix::ffi::OsStrExt;
        let root = tempfile::tempdir().unwrap();
        let mut anchor = root.path().canonicalize().unwrap();
        let mut index = 0;
        while anchor.as_os_str().as_bytes().len() < 840 {
            anchor.push(format!("{index:04}{}", "d".repeat(45)));
            fs::create_dir(&anchor).unwrap();
            index += 1;
        }
        let destination = anchor.join("x".repeat(100));
        fs::create_dir(&destination).unwrap();
        let source = anchor.join("main.tex");
        fs::write(&source, "main").unwrap();
        let target = destination.join("renamed.tex");
        assert!(target.as_os_str().as_bytes().len() < 1024);
        // Replaying the suffix under the probe using absolute paths exceeded PATH_MAX.
        assert!(!macos_paths_conflict(&source, &target).unwrap());
        let lower = destination.join("reserved.tex");
        fs::write(&lower, "case probe").unwrap();
        let upper = destination.join("RESERVED.tex");
        let insensitive = upper.exists();
        fs::remove_file(&lower).unwrap();
        assert_eq!(macos_paths_conflict(&lower, &upper).unwrap(), insensitive);
        assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);
        assert_eq!(fs::read_dir(&anchor).unwrap().count(), 2);
    }

    #[test]
    fn project_file_operations_stay_inside_the_project() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "start\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let created = session.execute("project.file.create", &json!({ "path": "sections/new.tex", "text": "new" })).unwrap();
        let path = PathBuf::from(created["path"].as_str().unwrap());
        assert!(path.is_file());
        assert!(session.project().unwrap().files().iter().any(|file| file.relative == "sections/new.tex"));
        session.open_file(&path).unwrap();
        session.execute("project.file.rename", &json!({ "from": "sections/new.tex", "to": "sections/renamed.tex" })).unwrap();
        assert!(!path.exists());
        assert!(root.path().join("sections/renamed.tex").is_file());
        assert_eq!(session.active_document().unwrap().relative, "sections/renamed.tex");
        session.execute("project.file.delete", &json!({ "path": "sections/renamed.tex" })).unwrap();
        assert!(!root.path().join("sections/renamed.tex").exists());
        assert!(session.documents().iter().all(|document| document.relative != "sections/renamed.tex"));
        assert!(session.execute("project.file.create", &json!({ "path": "../escape.tex", "text": "x" })).is_err());
    }

    #[test]
    fn importing_files_copies_bytes_and_refuses_escapes_and_overwrites() {
        let root = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "start\n").unwrap();
        let source = external.path().join("figure.png");
        fs::write(&source, [0x89, b'P', b'N', b'G']).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let value = session.execute("project.file.import", &json!({ "source": source })).unwrap();
        assert_eq!(value["relative"], "figure.png");
        assert_eq!(fs::read(root.path().join("figure.png")).unwrap(), [0x89, b'P', b'N', b'G']);
        let value = session.execute("project.file.import", &json!({ "source": source, "path": "assets/copied.png" })).unwrap();
        assert_eq!(value["relative"], "assets/copied.png");
        assert!(root.path().join("assets/copied.png").is_file());
        assert!(session.execute("project.file.import", &json!({ "source": source })).is_err());
        assert!(session.execute("project.file.import", &json!({ "source": source, "path": "../escape.png" })).is_err());
        assert!(!root.path().parent().unwrap().join("escape.png").exists());
    }

    #[test]
    fn project_outline_follows_unsaved_edits() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\section{Saved}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "offset": 0, "text": "\\section{Unsaved}\n" })).unwrap();
        let outline = session.execute("project.outline", &json!({})).unwrap();
        let titles: Vec<&str> = outline["entries"].as_array().unwrap().iter().filter_map(|entry| entry["title"].as_str()).collect();
        assert_eq!(titles, ["Unsaved", "Saved"]);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "\\section{Saved}\n");
    }

    #[test]
    fn project_outline_reads_every_source_file() {
        let root = tempfile::tempdir().unwrap();
        fs::write(
            root.path().join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\n\\section{Intro}\n\\input{sections/other}\n\\end{document}\n",
        )
        .unwrap();
        fs::create_dir(root.path().join("sections")).unwrap();
        fs::write(root.path().join("sections/other.tex"), "\\subsection{Details}\n").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let outline = session.execute("project.outline", &json!({})).unwrap();
        let entries = outline["entries"].as_array().unwrap();
        assert!(entries.iter().any(|entry| entry["title"] == "Intro"));
        assert!(entries.iter().any(|entry| entry["title"] == "Details" && entry["relative"] == "sections/other.tex"));
    }

    #[test]
    fn history_snapshots_saved_versions_and_restores_one() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "one\n").unwrap();
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "first " })).unwrap();
        session.save_active().unwrap();
        let entries = session.execute("history.list", &json!({})).unwrap();
        let first = entries["entries"][0]["id"].as_str().unwrap().to_string();
        session.execute("file.insert", &json!({ "text": "second " })).unwrap();
        session.save_active().unwrap();
        assert_eq!(session.execute("history.list", &json!({})).unwrap()["entries"].as_array().unwrap().len(), 2);
        session.execute("history.restore", &json!({ "id": first })).unwrap();
        assert_eq!(session.active_document().unwrap().text, "first one\n");
        assert!(!session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "first one\n");
    }

    #[test]
    fn autosave_snapshots_history_at_most_every_interval_but_explicit_saves_always_do() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "one\n").unwrap();
        fs::write(root.path().join("other.tex"), "two\n").unwrap();
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        let count = |session: &mut Session| session.execute("history.list", &json!({})).unwrap()["entries"].as_array().unwrap().len();
        // The first autosave in a project takes one.
        session.execute("file.insert", &json!({ "text": "a " })).unwrap();
        session.autosave().unwrap();
        assert_eq!(count(&mut session), 1);
        // Pauses in typing within the interval save the file but take no more.
        for text in ["b ", "c ", "d "] {
            session.execute("file.insert", &json!({ "text": text })).unwrap();
            assert_eq!(session.autosave().unwrap(), 1);
        }
        assert_eq!(count(&mut session), 1);
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "d c b a one\n");
        // Once the interval has passed, the next autosave takes one.
        session.last_history_capture = Some(Instant::now() - AUTOSAVE_HISTORY_INTERVAL);
        session.execute("file.insert", &json!({ "text": "e " })).unwrap();
        session.autosave().unwrap();
        assert_eq!(count(&mut session), 2);
        // An explicit save always takes one, even right after.
        session.execute("file.insert", &json!({ "text": "f " })).unwrap();
        session.save_active().unwrap();
        assert_eq!(count(&mut session), 3);
        // Save All with two edited files takes one snapshot, not one per file.
        session.execute("file.insert", &json!({ "text": "g " })).unwrap();
        session.open_file(root.path().join("other.tex")).unwrap();
        session.execute("file.insert", &json!({ "text": "h " })).unwrap();
        assert_eq!(session.save_all().unwrap(), 2);
        assert_eq!(count(&mut session), 4);
    }

    #[test]
    fn save_all_snapshots_the_files_it_saved_before_one_fails() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "one\n").unwrap();
        fs::write(root.path().join("other.tex"), "two\n").unwrap();
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "a " })).unwrap();
        session.open_file(root.path().join("other.tex")).unwrap();
        session.execute("file.insert", &json!({ "text": "b " })).unwrap();
        // The second file changes on disk behind the editor, so saving it is refused.
        fs::write(root.path().join("other.tex"), "changed elsewhere\n").unwrap();
        assert!(matches!(session.save_all(), Err(EngineError::SourceChanged(_))));
        // The first file was saved, and the history has a snapshot with it.
        assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), "a one\n");
        let entries = session.execute("history.list", &json!({})).unwrap();
        let id = entries["entries"][0]["id"].as_str().unwrap().to_string();
        let files = session.execute("history.files", &json!({ "id": id })).unwrap();
        let main = files["files"].as_array().unwrap().iter().find(|file| file["path"] == "main.tex").unwrap();
        assert_eq!(main["text"], "a one\n");
        // The refused file keeps its edit, unsaved.
        assert!(session.documents().iter().any(|document| document.dirty && document.text == "b two\n"));
    }

    #[test]
    fn history_restore_first_keeps_unsaved_edits_as_a_snapshot() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "one\n").unwrap();
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "saved " })).unwrap();
        session.save_active().unwrap();
        let saved = session.execute("history.list", &json!({})).unwrap()["entries"][0]["id"].as_str().unwrap().to_string();
        session.execute("file.insert", &json!({ "text": "unsaved " })).unwrap();
        assert!(session.active_document().unwrap().dirty);
        session.checkpoint_recovery().unwrap();
        let result = session.execute("history.restore", &json!({ "id": saved })).unwrap();
        assert_eq!(result["recovery_refreshed"], true);
        assert!(result["recovery_warning"].is_null());
        assert_eq!(session.active_document().unwrap().text, "saved one\n");
        // The edit that was only in the editor is now the newest snapshot, so it can be restored.
        let newest = session.execute("history.list", &json!({})).unwrap()["entries"][0]["id"].as_str().unwrap().to_string();
        assert_ne!(newest, saved);
        let files = session.execute("history.files", &json!({ "id": newest })).unwrap();
        assert_eq!(files["files"][0]["text"], "unsaved saved one\n");
        drop(session);
        let mut reopened = Session::with_recovery(storage.path().to_path_buf());
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 0);
    }

    #[test]
    fn history_current_comparison_samples_dirty_and_new_sources_without_writing() {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let other = root.path().join("other.tex");
        fs::write(&main, "original").unwrap();
        fs::write(&other, "saved").unwrap();
        let mut session = Session::with_recovery(state.path().join("recovery"));
        session.open_project(root.path()).unwrap();
        let id = session.capture_history_now().unwrap()["entry"]["id"].as_str().unwrap().to_owned();
        session.execute("file.insert", &json!({"text":"dirty "})).unwrap();
        fs::write(&other, "closed source changed").unwrap();
        fs::write(root.path().join("new.tex"), "new source").unwrap();
        let revision = session.revision();
        let current = session.history_current_files().unwrap();
        assert_eq!(current.dirty_files, 1);
        let files: std::collections::BTreeMap<_, _> = current.files.into_iter().collect();
        assert_eq!(files[Path::new("main.tex")], "dirty original");
        assert_eq!(files[Path::new("other.tex")], "closed source changed");
        assert_eq!(files[Path::new("new.tex")], "new source");
        assert_eq!(session.history_snapshot_files(&id).unwrap().len(), 2);
        assert_eq!(session.history_entries().unwrap()["entries"].as_array().unwrap().len(), 1);
        assert_eq!(session.revision(), revision);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(session.documents().len(), 1);
        assert_eq!(fs::read_to_string(&main).unwrap(), "original");
        assert_eq!(fs::read_to_string(&other).unwrap(), "closed source changed");
        assert!(session.needs_recovery_checkpoint()); // comparison did not checkpoint or clear
        fs::write(&main, "external conflict").unwrap();
        assert!(session.history_current_files().is_err());
        assert_eq!(session.revision(), revision);
        assert_eq!(session.active_document().unwrap().text, "dirty original");
    }

    #[test]
    fn history_current_comparison_refuses_unresolved_recovery() {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let recovery = state.path().join("recovery");
        let main = root.path().join("main.tex");
        fs::write(&main, "saved").unwrap();
        let mut session = Session::with_recovery(recovery.clone());
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({"text":"unsaved "})).unwrap();
        session.checkpoint_recovery().unwrap();
        drop(session);
        let mut reopened = Session::with_recovery(recovery);
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 1);
        assert!(matches!(reopened.history_current_files(), Err(EngineError::PendingRecovery)));
        assert_eq!(reopened.pending_recovery_count(), 1);
        assert_eq!(fs::read_to_string(main).unwrap(), "saved");
    }

    #[test]
    fn history_restore_partial_failure_preserves_verified_backup_and_unwritten_dirty_buffer() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let recovery = storage.path().join("recovery");
        let main = root.path().join("main.tex");
        let first = root.path().join("a.tex");
        fs::write(&main, "old main").unwrap();
        fs::write(&first, "old first").unwrap();
        let mut session = Session::with_recovery(recovery.clone());
        session.open_project(root.path()).unwrap();
        let id = session.execute("history.capture", &json!({})).unwrap()["entry"]["id"].as_str().unwrap().to_owned();
        session.apply_transaction(vec![BufferEdit { path: main.clone(), before: "old main".into(), after: "dirty main old main".into() }]).unwrap();
        assert!(session.last_transaction.is_some());
        assert!(session.last_delta.is_some());
        session.open_file(&first).unwrap();
        session.execute("file.insert", &json!({"text":"dirty first "})).unwrap();
        session.checkpoint_recovery().unwrap();
        let revision = session.revision();
        session.last_good_pdf = Some(root.path().join("main.pdf"));
        session.history.as_mut().unwrap().fail_restore_at = Some(1); // staged second replacement fails
        let result = session.execute("history.restore", &json!({"id":id})).unwrap();
        assert_eq!(result["restored"], 1);
        assert_eq!(result["total"], 2);
        assert_eq!(result["restored_paths"], json!(["a.tex"]));
        assert_eq!(result["uncertain_paths"], json!([]));
        assert_eq!(result["affected"], true);
        assert!(result["partial_warning"].as_str().unwrap().contains("injected"));
        assert!(result["recovery_warning"].is_null());
        assert_eq!(result["recovery_refreshed"], true);
        assert_ne!(session.revision(), revision);
        assert!(session.last_good_pdf().is_none());
        assert!(session.last_transaction.is_none());
        assert!(session.last_delta.is_none());
        assert!(session.undo_last_transaction().is_err());
        let backup = result["backup_id"].as_str().unwrap();
        assert_ne!(backup, id);
        let files = session.execute("history.files", &json!({"id":backup})).unwrap();
        let files: std::collections::BTreeMap<_, _> =
            files["files"].as_array().unwrap().iter().map(|file| (file["path"].as_str().unwrap(), file["text"].as_str().unwrap())).collect();
        assert_eq!(files["a.tex"], "dirty first old first");
        assert_eq!(files["main.tex"], "dirty main old main");
        let main_doc = session.documents().iter().find(|doc| doc.relative == "main.tex").unwrap();
        let first_doc = session.documents().iter().find(|doc| doc.relative == "a.tex").unwrap();
        assert!(main_doc.dirty);
        assert_eq!(main_doc.text, "dirty main old main");
        assert!(!first_doc.dirty);
        assert_eq!(first_doc.text, "old first");
        assert_eq!(fs::read_to_string(&main).unwrap(), "old main");
        assert_eq!(fs::read_to_string(&first).unwrap(), "old first");
        drop(session);
        let mut reopened = Session::with_recovery(recovery);
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 1);
        assert!(reopened.has_pending_draft(&main.canonicalize().unwrap()));
        assert!(!reopened.has_pending_draft(&first.canonicalize().unwrap()));
    }

    #[test]
    fn history_restore_invalidates_review_receipt_and_backs_up_unsaved_acceptance() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let path = root.path().join("main.tex");
        fs::write(&path, "original quote").unwrap();
        let mut session = Session::with_recovery(storage.path().join("recovery"));
        session.open_project(root.path()).unwrap();
        let id = session.execute("history.capture", &json!({})).unwrap()["entry"]["id"].as_str().unwrap().to_owned();
        let token = session.apply_review_edit("main.tex", "original quote", 9..14, "quote", "proposal").unwrap();
        session.checkpoint_recovery().unwrap();
        assert!(session.can_undo_review_edit(&token));
        assert_eq!(fs::read_to_string(&path).unwrap(), "original quote");
        let result = session.execute("history.restore", &json!({"id":id})).unwrap();
        assert_eq!(result["restored"], 1);
        assert_eq!(result["affected"], true);
        assert!(session.last_review_receipt.is_none());
        assert!(!session.can_undo_review_edit(&token));
        assert!(session.undo_review_edit(&token).is_err());
        assert_eq!(session.active_document().unwrap().text, "original quote");
        assert!(!session.active_document().unwrap().dirty);
        let backup = result["backup_id"].as_str().unwrap();
        let files = session.execute("history.files", &json!({"id":backup})).unwrap();
        assert_eq!(files["files"][0]["text"], "original proposal");
    }

    #[test]
    fn history_restore_refuses_external_dirty_conflict_and_pending_recovery() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let recovery = storage.path().join("recovery");
        let path = root.path().join("main.tex");
        fs::write(&path, "original").unwrap();
        let mut session = Session::with_recovery(recovery.clone());
        session.open_project(root.path()).unwrap();
        let id = session.execute("history.capture", &json!({})).unwrap()["entry"]["id"].as_str().unwrap().to_owned();
        session.execute("file.insert", &json!({"text":"dirty "})).unwrap();
        let revision = session.revision();
        fs::write(&path, "external").unwrap();
        assert!(session.execute("history.restore", &json!({"id":id})).is_err());
        assert_eq!(session.revision(), revision);
        assert_eq!(session.active_document().unwrap().text, "dirty original");
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&path).unwrap(), "external");
        assert_eq!(session.execute("history.list", &json!({})).unwrap()["entries"].as_array().unwrap().len(), 1);
        // Recoverable pending drafts must be explicitly resolved before a history overwrite.
        fs::write(&path, "original").unwrap();
        session.checkpoint_recovery().unwrap();
        drop(session);
        let mut reopened = Session::with_recovery(recovery);
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 1);
        assert!(matches!(reopened.execute("history.restore", &json!({"id":id})), Err(EngineError::PendingRecovery)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert_eq!(reopened.pending_recovery_count(), 1);
    }

    #[test]
    fn history_restore_reports_checkpoint_failure_without_hiding_committed_restore() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let recovery = storage.path().join("recovery");
        let source = root.path().join("main.tex");
        fs::write(&source, "one\n").unwrap();
        let mut session = Session::with_recovery(recovery.clone());
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "saved " })).unwrap();
        session.save_active().unwrap();
        let saved = session.execute("history.list", &json!({})).unwrap()["entries"][0]["id"].as_str().unwrap().to_string();
        session.execute("file.insert", &json!({ "text": "unsaved " })).unwrap();
        session.checkpoint_recovery().unwrap();
        let draft = fs::read_dir(&recovery).unwrap().next().unwrap().unwrap().path().join("drafts.json");
        let original_draft = draft.with_extension("saved");
        fs::rename(&draft, &original_draft).unwrap();
        fs::create_dir(&draft).unwrap();
        let previous_revision = session.revision();
        let result = session.execute("history.restore", &json!({ "id": saved })).unwrap();
        assert_eq!(result["restored"], 1);
        assert!(result["recovery_warning"].is_string());
        assert_eq!(result["recovery_refreshed"], false);
        assert_eq!(fs::read_to_string(&source).unwrap(), "saved one\n");
        assert_eq!(session.active_document().unwrap().text, "saved one\n");
        assert_ne!(session.revision(), previous_revision);
        assert!(session.needs_recovery_checkpoint());
        fs::remove_dir(&draft).unwrap();
        fs::rename(&original_draft, &draft).unwrap();
        session.checkpoint_recovery().unwrap();
        assert!(!session.needs_recovery_checkpoint());
        drop(session);
        let mut reopened = Session::with_recovery(recovery);
        reopened.open_project(root.path()).unwrap();
        assert_eq!(reopened.pending_recovery_count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn history_restore_does_not_write_through_a_symlinked_folder() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("sections")).unwrap();
        fs::write(root.path().join("main.tex"), "\\input{sections/a}\n").unwrap();
        fs::write(root.path().join("sections/a.tex"), "a\n").unwrap();
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        let id = session.execute("history.capture", &json!({})).unwrap()["entry"]["id"].as_str().unwrap().to_string();
        // The folder is swapped for a symlink to somewhere outside the project.
        fs::remove_dir_all(root.path().join("sections")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("sections")).unwrap();
        let error = session.execute("history.restore", &json!({ "id": id })).unwrap_err();
        assert!(error.to_string().contains("symlink"), "{error}");
        assert!(!outside.path().join("a.tex").exists());
    }

    #[test]
    fn document_stats_latex_uses_live_literal_source_and_retains_existing_fields() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let source = "\\relax\n\\newpage\n% hidden text\n";
        fs::write(&main, source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let stats = session.execute("document.stats", &json!({})).unwrap();
        assert_eq!(
            stats,
            json!({"words":0,"characters":source.chars().count(),"charactersNoSpaces":14,"paragraphs":2,"headers":0,"mathInline":0,"mathDisplay":0})
        );
        session
            .execute("file.insert", &json!({"offset":source.chars().count(),"text":"\\section{Tiếng Việt}\n50\\% off $x$ $$y$$ \\cite{hidden}\n"}))
            .unwrap();
        let stats = session.execute("document.stats", &json!({})).unwrap();
        assert_eq!(
            (stats["words"].as_u64(), stats["headers"].as_u64(), stats["mathInline"].as_u64(), stats["mathDisplay"].as_u64()),
            (Some(4), Some(1), Some(1), Some(1))
        );
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        assert_eq!(
            text_stats("= Title\nText #emph[words] // hidden\n", FileKind::Typst),
            json!({"words":3,"characters":36,"charactersNoSpaces":22,"paragraphs":2,"headers":1,"mathInline":0,"mathDisplay":0})
        );
    }

    #[test]
    fn document_stats_typst_uses_live_literal_markup_and_preserves_raw_fields() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.typ");
        let source = r#"#set page(width: 100pt)
#let url = "https://example.invalid/path" // hidden comment
= Tiếng Việt
Visible "quoted words" and #emph[more words].
$ x + y $
$x$
`not prose`
@citation <label>
/* hidden
fake = title $z$
*/
"#;
        fs::write(&main, source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let stats = session.execute("document.stats", &json!({})).unwrap();
        assert_eq!(stats, json!({"words":8,"characters":217,"charactersNoSpaces":143,"paragraphs":11,"headers":1,"mathInline":1,"mathDisplay":1}));
        session.execute("file.insert", &json!({"offset":source.chars().count(),"text":"More live prose.\n"})).unwrap();
        assert_eq!(session.execute("document.stats", &json!({})).unwrap()["words"], 11);
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn document_sections_uses_live_latex_and_matches_document_totals_without_writes() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.tex");
        let source = r"Intro prose. $x$
\section{First heading}
Alpha beta gamma. $$display$$
\subsection[short]{Nested title}
Delta epsilon. \cite{hidden}
\section*{Final}
Last. \(y\)
";
        fs::write(&main, source).unwrap();
        let mut session = Session::new();
        assert!(session.execute("document.sections", &json!({})).is_err());
        session.open_project(root.path()).unwrap();
        let stats_before = session.execute("document.stats", &json!({})).unwrap();
        let mut report: LatexSectionReport = serde_json::from_value(session.execute("document.sections", &json!({})).unwrap()).unwrap();
        assert_eq!(report.file, "main.tex");
        assert_eq!(report.totals, SectionSourceCounts { words: 13, headers: 3, math_inline: 2, math_display: 1 });
        assert_eq!(report.sections.iter().map(|row| row.counts.words).collect::<Vec<_>>(), [2, 5, 4, 2]);
        assert_eq!(session.execute("document.stats", &json!({})).unwrap(), stats_before);
        session.execute("file.insert", &json!({"offset":source.chars().count(),"text":"More live prose.\n"})).unwrap();
        report = serde_json::from_value(session.execute("document.sections", &json!({})).unwrap()).unwrap();
        assert_eq!(report.totals.words, 16);
        assert_eq!(report.sections.last().unwrap().counts.words, 5);
        assert_eq!(session.execute("document.stats", &json!({})).unwrap()["words"], 16);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("main.tex"), "Main.").unwrap();
        fs::write(other.path().join("references.bib"), "@article{a,title={Title}}").unwrap();
        let mut other_session = Session::new();
        other_session.open_project(other.path()).unwrap();
        other_session.open_file(other.path().join("references.bib")).unwrap();
        assert!(other_session.execute("document.sections", &json!({})).is_err());
    }

    #[test]
    fn document_sections_typst_live_source_matches_existing_document_totals() {
        let root = tempfile::tempdir().unwrap();
        let main = root.path().join("main.typ");
        let source = r"Intro prose. $x$
= First heading
Alpha beta gamma. $ display $
== Nested title
Delta epsilon. @hidden
#heading(level: 1)[Final]
Last. $y$
";
        fs::write(&main, source).unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let stats_before = session.execute("document.stats", &json!({})).unwrap();
        let report: SectionSourceReport = serde_json::from_value(session.execute("document.sections", &json!({})).unwrap()).unwrap();
        assert_eq!(report.file, "main.typ");
        assert_eq!(report.totals, SectionSourceCounts { words: 13, headers: 3, math_inline: 2, math_display: 1 });
        assert_eq!(report.sections.iter().map(|row| row.counts.words).collect::<Vec<_>>(), [2, 5, 4, 2]);
        assert_eq!(report.sections.last().unwrap().level, None);
        assert_eq!(session.execute("document.stats", &json!({})).unwrap(), stats_before);
        session.execute("file.insert", &json!({"offset":source.chars().count(),"text":"More live prose.\n"})).unwrap();
        let report: SectionSourceReport = serde_json::from_value(session.execute("document.sections", &json!({})).unwrap()).unwrap();
        assert_eq!((report.totals.words, report.sections.last().unwrap().counts.words), (16, 5));
        assert_eq!(session.execute("document.stats", &json!({})).unwrap()["words"], 16);
        assert_eq!(fs::read_to_string(&main).unwrap(), source);
    }

    #[test]
    fn stats_count_headers_and_math_like_overleaf() {
        let tex = "\\section{A}\nText $x$ and $y$, 50\\% off. % $z$ ignored\n\\[ e \\]\n\\begin{equation}\nz\n\\end{equation}\n\\subsection*{B}\n";
        let stats = text_stats(tex, FileKind::Tex);
        assert_eq!((stats["headers"].as_u64(), stats["mathInline"].as_u64(), stats["mathDisplay"].as_u64()), (Some(2), Some(2), Some(2)));
        let typst = "= Title\nInline $x$ and display $ x + y $.\n== Part // = not a heading\n";
        let stats = text_stats(typst, FileKind::Typst);
        assert_eq!((stats["headers"].as_u64(), stats["mathInline"].as_u64(), stats["mathDisplay"].as_u64()), (Some(2), Some(1), Some(1)));
    }

    #[test]
    fn source_zip_leaves_out_build_artifacts() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "\\documentclass{article}\n").unwrap();
        fs::write(root.path().join("main.log"), "log").unwrap();
        fs::write(root.path().join("main.pdf"), "%PDF").unwrap();
        fs::write(root.path().join("refs.bib"), "@misc{a,}").unwrap();
        let mut session = Session::new();
        session.open_project(root.path()).unwrap();
        let dest = root.path().join("source.zip");
        let value = session.execute("project.export_zip", &json!({ "dest": dest })).unwrap();
        assert_eq!(value["files"], 2);
        let bytes = fs::read(&dest).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("main.tex") && text.contains("refs.bib"));
        assert!(!text.contains("main.log") && !text.contains("main.pdf"));
    }

    #[test]
    fn history_snapshots_can_be_read_and_labelled() {
        let root = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        fs::write(root.path().join("main.tex"), "one\n").unwrap();
        let mut session = Session::with_recovery(storage.path().to_path_buf());
        session.open_project(root.path()).unwrap();
        session.execute("file.insert", &json!({ "text": "first " })).unwrap();
        session.save_active().unwrap();
        let id = session.execute("history.list", &json!({})).unwrap()["entries"][0]["id"].as_str().unwrap().to_string();
        let files = session.execute("history.files", &json!({ "id": id })).unwrap();
        assert_eq!(files["files"][0]["path"], "main.tex");
        assert_eq!(files["files"][0]["text"], "first one\n");
        let listed = session.execute("history.label", &json!({ "id": id, "label": "  Draft for review\n" })).unwrap();
        assert_eq!(listed["entries"][0]["label"], "Draft for review");
        let cleared = session.execute("history.label", &json!({ "id": id, "label": "" })).unwrap();
        assert!(cleared["entries"][0]["label"].is_null());
        assert!(session.execute("history.files", &json!({ "id": "../escape" })).is_err());
        assert!(session.execute("history.label", &json!({ "id": "1-missing", "label": "x" })).is_err());
    }

    #[test]
    fn commands_are_unique() {
        let mut ids = std::collections::HashSet::new();
        for (id, _) in commands() {
            assert!(ids.insert(*id), "duplicate command id {id}");
        }
    }

    #[test]
    fn string_param_reports_the_name() {
        let error = string_param(&json!({}), "path").unwrap_err();
        assert!(error.to_string().contains("path"));
    }
}
