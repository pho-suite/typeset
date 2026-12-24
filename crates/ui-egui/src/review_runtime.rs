//! The runtime mode boundary for local Review. Raw v1 is retained until an
//! explicit confirmed upgrade. A versioned object is never a legacy Vec save.

use std::path::{Path, PathBuf};

use pho_typeset_engine::review_exchange_store::{
    AnchorRequest, CoreEdit, LocalChange, LocalChangePreview, LocalDecision, LocalDraftRequest, LocalRow, Publication, ReviewStoreView,
    StoreContents, UpgradePreview, VersionedReviewView,
};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Legacy,
    Versioned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    epoch: u64,
    root: PathBuf,
    mode: Mode,
}
impl Scope {
    pub(crate) fn mode(&self) -> Mode {
        self.mode
    }
}

#[cfg(all(test, unix))]
thread_local! {
    // Security regression seam: checked import must never fall back to an
    // unpinned mode probe while its actual store identity is held.
    static MODE_PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(all(test, unix))]
pub(crate) fn mode_probe_count() -> usize {
    MODE_PROBES.with(std::cell::Cell::get)
}

/// Inspect ONLY the existing local comment file, using its checked bounded read.
/// Any object must pass the strict versioned adapter, never fall back to raw v1.
pub(crate) fn mode(session: &Session, directory: &Path) -> Result<Mode, String> {
    #[cfg(all(test, unix))]
    MODE_PROBES.with(|count| count.set(count.get() + 1));
    let root = session.project().ok_or_else(|| i18n::t("Open a project to review comments.").to_owned())?.root();
    let path = comments_store::path(directory, root);
    match pho_typeset_engine::read_review_state_file(&path, 512 * 1024) {
        Ok(bytes) => match bytes.iter().copied().find(|byte| !byte.is_ascii_whitespace()) {
            Some(b'[') => Ok(Mode::Legacy),
            Some(b'{') => Ok(Mode::Versioned),
            _ => Err(i18n::t("Stored comments are invalid; reopen Review.").into()),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Mode::Legacy),
        Err(error) => Err(error.to_string()),
    }
}

fn checked_view(session: &Session, directory: &Path) -> Result<ReviewStoreView, String> {
    let root = session.project().ok_or_else(|| i18n::t("Open a project to review comments.").to_owned())?.root();
    let view = ReviewStoreView::load(session).map_err(|error| error.to_string())?;
    let expected = comments_store::path(&directory.canonicalize().map_err(|error| error.to_string())?, root);
    if view.store_path() != expected {
        return Err(i18n::t("Review storage changed; reopen the project.").into());
    }
    Ok(view)
}

pub(crate) fn versioned_view(session: &Session, directory: &Path) -> Result<VersionedReviewView, String> {
    if mode(session, directory)? != Mode::Versioned {
        return Err(i18n::t("Review storage changed; reopen the project.").into());
    }
    checked_view(session, directory)?.into_versioned().map_err(|error| error.to_string())
}

fn directory() -> Result<PathBuf, String> {
    recovery_directory().ok_or_else(|| i18n::t("The user settings folder is unavailable").to_owned())
}

/// Local read-only text preserving explicitly authored new feedback, never a
/// serialization or export of the active private review envelope.
pub(crate) fn suggestion_copy(incoming: &[comments_store::Comment]) -> String {
    incoming
        .iter()
        .map(|draft| {
            format!("{} · {}–{}\n{}\n{}\n{}", draft.file, draft.start, draft.end, draft.quote, draft.text, draft.suggestion.as_deref().unwrap_or(""))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub(crate) fn projection(row: &LocalRow) -> comments_store::Comment {
    projection_fields(&row.projection, row.decision)
}

fn projection_fields(row: &pho_typeset_engine::review_exchange_store::Projection, decision: Option<LocalDecision>) -> comments_store::Comment {
    comments_store::Comment {
        file: row.file.clone(),
        start: row.start as usize,
        end: row.end as usize,
        quote: row.quote.clone(),
        text: row.text.clone(),
        resolved: row.resolved,
        replies: row
            .replies
            .iter()
            .map(|reply| comments_store::Reply { text: reply.text.clone(), parent: reply.parent.map(|id| id as usize) })
            .collect(),
        suggestion: row.suggestion.clone(),
        decision: decision.map(|decision| match decision {
            LocalDecision::Pending => comments_store::Decision::Pending,
            LocalDecision::Accepted => comments_store::Decision::Accepted,
            LocalDecision::Rejected => comments_store::Decision::Rejected,
        }),
    }
}

/// In-memory exchange scope shared by both portable workflows. The actual
/// typed Manage/selection/preview is still the pinned store authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExchangeScope {
    pub(crate) epoch: u64,
    pub(crate) root: PathBuf,
    pub(crate) revision: u64,
}

pub(crate) enum Slot {
    ExportChoose { view: Box<VersionedReviewView>, scope: ExchangeScope },
    ExportOptions { view: Box<VersionedReviewView>, scope: ExchangeScope, series: String, new_series: bool },
    ExportPreview { preview: Box<pho_typeset_engine::review_exchange_store::ExportPreview>, scope: ExchangeScope },
    ExportRetry { receipt: pho_typeset_engine::review_exchange_store::Receipt, scope: ExchangeScope },
    Upgrade(Box<UpgradePreview>),
    ImportSelection { selection: Box<pho_typeset_engine::review_exchange_store::ImportSelection>, series: Option<String>, scope: ExchangeScope },
    ImportPreview { preview: Box<pho_typeset_engine::review_exchange_store::ImportPreview>, scope: ExchangeScope },
    Manage(Box<VersionedReviewView>),
    Change(Box<LocalChangePreview>),
    Reconcile { view: Box<VersionedReviewView>, row: Box<LocalRow>, accepted: bool },
}

#[derive(Default)]
pub(crate) struct Runtime {
    epoch: u64,
    generation: u64,
    slot: Option<(u64, Slot)>,
}

impl Runtime {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }
    pub(crate) fn has_slot(&self) -> bool {
        self.slot.is_some()
    }
    pub(crate) fn put(&mut self, slot: Slot) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.slot = Some((generation, slot));
        generation
    }
    pub(crate) fn take(&mut self, generation: u64) -> Result<Slot, String> {
        if self.slot.as_ref().is_some_and(|(id, _)| *id == generation)
            && let Some((_, slot)) = self.slot.take()
        {
            return Ok(slot);
        }
        Err(i18n::t("Review preview is stale; reopen Review.").into())
    }
    pub(crate) fn cancel_slot(&mut self) {
        self.slot = None;
    }
    pub(crate) fn cancel(&mut self, generation: u64) {
        if self.slot.as_ref().is_some_and(|(id, _)| *id == generation) {
            self.slot = None;
        }
    }
    pub(crate) fn abandon(&mut self) {
        self.slot = None;
        self.epoch = self.epoch.wrapping_add(1);
    }
}

#[derive(Clone)]
pub(crate) struct CoreAlternative {
    pub revision: String,
    pub body: String,
    pub quote: String,
    pub path: String,
}
#[derive(Clone)]
pub(crate) struct ReplyAlternative {
    pub local_reply_id: String,
    pub revision: String,
    pub body: String,
}
#[derive(Clone)]
pub(crate) struct ManageState {
    pub generation: u64,
    pub rows: Vec<LocalRow>,
    pub bound_ids: Vec<String>,
    pub shared_status: Vec<(String, pho_typeset_engine::review_exchange::Status)>,
    pub cores: Vec<(String, CoreAlternative)>,
    pub replies: Vec<(String, ReplyAlternative)>,
    pub selected: Option<String>,
    pub selected_reply: Option<String>,
    pub draft: String,
    pub body: String,
    pub proposal: String,
    pub reply: String,
    pub reply_body: String,
    pub anchor: Option<AnchorRequest>,
}

/// Only unsubmitted author text, never a general metadata save. A one-field
/// action consumes its submitted field and keeps the rest tied to the exact
/// selected stable row/reply and original new-comment anchor.
#[derive(Clone, Default)]
pub(crate) struct DraftFields {
    selected: Option<String>,
    selected_reply: Option<String>,
    anchor: Option<AnchorRequest>,
    body: Option<String>,
    proposal: Option<String>,
    reply_body: Option<String>,
    reply: Option<String>,
    draft: Option<String>,
}
impl DraftFields {
    fn dirty(&self) -> bool {
        self.body.is_some() || self.proposal.is_some() || self.reply_body.is_some() || self.reply.is_some() || self.draft.is_some()
    }
    pub(crate) fn copy_text(&self) -> Option<String> {
        let mut parts = Vec::new();
        for (label, field) in [
            (i18n::t("Comment"), &self.body),
            (i18n::t("Suggested replacement"), &self.proposal),
            (i18n::t("Edit reply"), &self.reply_body),
            (i18n::t("Reply"), &self.reply),
            (i18n::t("New comment"), &self.draft),
        ] {
            if let Some(text) = field {
                parts.push(format!("{label}\n{text}"));
            }
        }
        if self.draft.is_some()
            && let Some(anchor) = &self.anchor
        {
            parts.push(format!("{} · {}–{}\n{}", anchor.file, anchor.start, anchor.end, anchor.quote));
        }
        (!parts.is_empty()).then(|| parts.join("\n\n"))
    }
    fn allows(&self, command: &Command) -> bool {
        match command {
            Command::Add(_) | Command::AddReply(..) | Command::EditReply(..) => true,
            Command::Edit(_, edit) if edit.body.is_some() || edit.proposal.is_some() => {
                // Clearing an existing proposal is explicit metadata removal,
                // not permission to discard an unrelated typed replacement.
                !matches!(edit.proposal, Some(None)) || self.proposal.is_none()
            }
            _ => !self.dirty(),
        }
    }
    fn remaining(mut self, command: &Command) -> Self {
        match command {
            Command::Add(_) => self.draft = None,
            Command::AddReply(..) => self.reply = None,
            Command::EditReply(..) => self.reply_body = None,
            Command::Edit(_, edit) => {
                if edit.body.is_some() {
                    self.body = None;
                }
                if edit.proposal.is_some() {
                    self.proposal = None;
                }
            }
            _ => (),
        }
        self
    }
}

pub(crate) enum Command {
    Import,
    Export,
    Add(LocalDraftRequest),
    Edit(Box<LocalRow>, CoreEdit),
    Reanchor(Box<LocalRow>, AnchorRequest),
    AddReply(Box<LocalRow>, Option<String>, String),
    EditReply(Box<LocalRow>, String, String),
    Remove(Box<LocalRow>),
    RemoveReply(Box<LocalRow>, String),
    AdoptCore(Box<LocalRow>, String),
    AdoptReply(Box<LocalRow>, String, String),
    Jump(Box<LocalRow>),
    Accept(Box<LocalRow>),
    Reject(Box<LocalRow>),
    Undo(Box<LocalRow>),
    Reconcile(Box<LocalRow>, bool),
}

impl Command {
    // Preserve user-entered strings on a failed publication as a read-only local
    // copy, not a generic store/export payload or retry.
    fn target_id(&self) -> Option<String> {
        match self {
            Self::Import | Self::Export | Self::Add(_) | Self::Remove(_) => None,
            Self::Edit(row, _)
            | Self::Reanchor(row, _)
            | Self::AddReply(row, _, _)
            | Self::EditReply(row, _, _)
            | Self::RemoveReply(row, _)
            | Self::AdoptCore(row, _)
            | Self::AdoptReply(row, _, _)
            | Self::Jump(row)
            | Self::Accept(row)
            | Self::Reject(row)
            | Self::Undo(row)
            | Self::Reconcile(row, _) => Some(row.local_id.clone()),
        }
    }

    fn draft_copy(&self) -> Option<String> {
        match self {
            Command::Add(draft) => Some(format!("{}\n{}\n{}", draft.anchor.file, draft.anchor.quote, draft.text)),
            Command::Edit(_, edit) => {
                Some(format!("{}\n{}", edit.body.as_deref().unwrap_or(""), edit.proposal.as_ref().and_then(|value| value.as_deref()).unwrap_or("")))
            }
            Command::AddReply(_, _, text) | Command::EditReply(_, _, text) => Some(text.clone()),
            _ => None,
        }
    }
}

impl PhoTypesetApp {
    pub(crate) fn review_scope(&self) -> Result<Scope, String> {
        let root = self.session.project().ok_or_else(|| i18n::t("Open a project to review comments.").to_owned())?.root().to_owned();
        let mode = mode(&self.session, &directory()?)?;
        Ok(Scope { epoch: self.review_runtime.epoch, root, mode })
    }

    pub(crate) fn verify_review_scope(&self, expected: Option<&Scope>, legacy_only: bool) -> Result<Mode, String> {
        let current = self.review_scope()?;
        if expected != Some(&current) || (legacy_only && current.mode != Mode::Legacy) {
            return Err(i18n::t("Review preview is stale; reopen Review.").into());
        }
        Ok(current.mode)
    }

    pub(crate) fn legacy_result_permitted(&mut self, scope: Option<&Scope>) -> bool {
        match self.verify_review_scope(scope, true) {
            Ok(_) => true,
            Err(error) => {
                self.notify_error(error);
                false
            }
        }
    }

    pub(crate) fn block_unsaved_feedback(&mut self) -> bool {
        let dirty = matches!(
            self.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("feedback-v2")),
            Some(dialogs::AppDialog::VersionedComments { managed }) if managed.has_unsaved_fields()
        );
        if dirty {
            self.notify_error(i18n::t("Save or discard unsaved feedback fields before switching or closing."));
        }
        dirty
    }

    pub(crate) fn legacy_review_mode(&self) -> Result<(), String> {
        if self.review_scope()?.mode != Mode::Legacy {
            return Err(i18n::t("Review storage changed; reopen the project.").into());
        }
        Ok(())
    }

    pub(crate) fn load_versioned_review(&self) -> Result<VersionedReviewView, String> {
        versioned_view(&self.session, &directory()?)
    }

    /// Explicit selected range for a new comment/re-anchor; do not automatically
    /// move imported or stale anchors. Adapter revalidates the exact sample.
    fn selected_review_anchor(&self) -> Option<AnchorRequest> {
        let (path, start, end) = self.selection.as_ref()?;
        let doc = self.session.active_document()?;
        if &doc.path != path || end <= start {
            return None;
        }
        let (checked, text) = self.session.review_source(&doc.relative).ok()?;
        if &checked != path || *end > text.chars().count() {
            return None;
        }
        Some(AnchorRequest {
            file: doc.relative.clone(),
            start: *start as u64,
            end: *end as u64,
            quote: text.chars().skip(*start).take(*end - *start).collect(),
        })
    }

    pub(crate) fn prepare_review_upgrade(&mut self, expected: &[comments_store::Comment], scope: Option<&Scope>) {
        let result = (|| {
            self.verify_review_scope(scope, true)?;
            let view = checked_view(&self.session, &directory()?)?;
            let records = match view.contents() {
                StoreContents::Missing => Vec::new(),
                StoreContents::Legacy(rows) => rows.iter().map(|row| projection_fields(&row.projection, row.decision)).collect(),
                StoreContents::Versioned(_) => return Err(i18n::t("Review storage changed; reopen the project.").into()),
            };
            if records != expected {
                return Err(i18n::t("Review preview is stale; reopen Review.").into());
            }
            view.prepare_upgrade(&self.session, self.review_acceptance.is_some()).map_err(|error| error.to_string())
        })();
        match result {
            Ok(preview) => {
                let summary = preview.summary();
                let generation = self.review_runtime.put(Slot::Upgrade(Box::new(preview)));
                self.dialogs.open(dialogs::AppDialog::ReviewUpgrade { generation, summary });
            }
            Err(error) => self.notify_error(error),
        }
    }

    pub(crate) fn confirm_review_upgrade(&mut self, generation: u64) {
        let preview = match self.review_runtime.take(generation) {
            Ok(Slot::Upgrade(preview)) => preview,
            Ok(_) => {
                self.notify_error(i18n::t("Review preview is stale; reopen Review."));
                return;
            }
            Err(error) => {
                self.notify_error(error);
                return;
            }
        };
        let result = self
            .legacy_review_mode()
            .and_then(|()| preview.confirm(&self.session, self.review_acceptance.is_some()).map_err(|error| error.to_string()));
        self.review_runtime.abandon();
        self.review.invalidate();
        match result {
            Ok(Publication::Published { backup }) => {
                if let Some(backup) = backup {
                    self.notify(i18n::tf("Feedback upgraded. Original backup: {path}", &[("path", &backup.display().to_string())]));
                } else {
                    self.notify(i18n::t("Feedback upgraded."));
                }
                self.open_comments();
            }
            Ok(Publication::Unchanged) => self.notify_error(i18n::t("Review preview is stale; reopen Review.")),
            Err(error) => self.notify_error(error),
        }
    }

    pub(crate) fn open_versioned_comments(&mut self, view: VersionedReviewView, select: Option<String>) {
        self.open_versioned_with_drafts(view, select, None);
    }

    fn open_versioned_with_drafts(&mut self, view: VersionedReviewView, select: Option<String>, drafts: Option<DraftFields>) {
        self.review.invalidate();
        let anchor = self.selected_review_anchor();
        let state = view.state();
        let mut cores = Vec::new();
        let mut replies = Vec::new();
        for row in state.rows() {
            let (Some(series), Some(enrollment)) = (&row.series_id, &row.enrollment) else { continue };
            for record in state.cores().iter().filter(|record| {
                &record.series_id == series && record.core.thread_id == enrollment.thread_id && record.core.revision != enrollment.core_revision
            }) {
                cores.push((
                    row.local_id.clone(),
                    CoreAlternative {
                        revision: record.core.revision.clone(),
                        body: record.core.body.clone(),
                        quote: record.core.anchor.quote.clone(),
                        path: record.core.anchor.path.clone(),
                    },
                ));
            }
            for (active, local_reply_id) in enrollment.replies.iter().zip(&row.local_reply_ids) {
                for record in state.reply_versions().iter().filter(|record| {
                    &record.series_id == series
                        && record.thread_id == enrollment.thread_id
                        && record.reply.reply_id == active.reply_id
                        && record.reply.revision != active.revision
                }) {
                    replies.push((
                        row.local_id.clone(),
                        ReplyAlternative {
                            local_reply_id: local_reply_id.clone(),
                            revision: record.reply.revision.clone(),
                            body: record.reply.body.clone(),
                        },
                    ));
                }
            }
        }
        let rows = state.rows().to_vec();
        let bound_ids = state.rows().iter().filter(|row| row.source_version(state).is_some()).map(|row| row.local_id.clone()).collect();
        let shared_status = state.rows().iter().filter_map(|row| row.shared_status(state).map(|status| (row.local_id.clone(), status))).collect();
        let mut managed = ManageState {
            generation: 0,
            rows,
            bound_ids,
            shared_status,
            cores,
            replies,
            selected: None,
            selected_reply: None,
            draft: String::new(),
            body: String::new(),
            proposal: String::new(),
            reply: String::new(),
            reply_body: String::new(),
            anchor,
        };
        if let Some(id) = select {
            managed.select(&id);
        }
        if let Some(drafts) = drafts {
            managed.restore_drafts(drafts);
        }
        managed.generation = self.review_runtime.put(Slot::Manage(Box::new(view)));
        self.dialogs.open(dialogs::AppDialog::VersionedComments { managed });
    }

    fn reopen_versioned(&mut self, selected: Option<String>) {
        match self.load_versioned_review() {
            Ok(view) => self.open_versioned_comments(view, selected),
            Err(error) => self.notify_error(error),
        }
    }

    fn reopen_versioned_with_drafts(&mut self, selected: Option<String>, expected: Option<LocalRow>, drafts: DraftFields) {
        match self.load_versioned_review() {
            Ok(view)
                if !drafts.dirty()
                    || selected
                        .as_ref()
                        .is_none_or(|id| view.state().rows().iter().find(|row| &row.local_id == id) == expected.as_ref() && expected.is_some()) =>
            {
                self.open_versioned_with_drafts(view, selected, Some(drafts))
            }
            _ => {
                self.notify_error(i18n::t("Comments saved; remaining draft could not be restored. Copy it before reopening Review."));
                if let Some(text) = drafts.copy_text() {
                    self.dialogs.open(dialogs::AppDialog::FeedbackCopy { text });
                }
            }
        }
    }

    pub(crate) fn versioned_modal_command(&mut self, ctx: &egui::Context, generation: u64, command: Command, drafts: DraftFields) {
        match self.review_runtime.take(generation) {
            Ok(Slot::Manage(view)) => self.run_versioned_with_drafts(ctx, *view, command, true, Some(drafts)),
            other => {
                let error = other.err().unwrap_or_else(|| i18n::t("Review preview is stale; reopen Review.").into());
                self.notify_error(error);
                if let Some(text) = drafts.copy_text().or_else(|| command.draft_copy()) {
                    self.dialogs.open(dialogs::AppDialog::FeedbackCopy { text });
                }
            }
        }
    }

    pub(crate) fn run_versioned_command(&mut self, ctx: &egui::Context, view: VersionedReviewView, command: Command, modal: bool) {
        self.run_versioned_with_drafts(ctx, view, command, modal, None);
    }

    fn run_versioned_with_drafts(
        &mut self,
        ctx: &egui::Context,
        view: VersionedReviewView,
        command: Command,
        modal: bool,
        drafts: Option<DraftFields>,
    ) {
        let copy = drafts.as_ref().and_then(DraftFields::copy_text).or_else(|| command.draft_copy());
        if drafts.as_ref().is_some_and(|drafts| !drafts.allows(&command)) {
            self.notify_error(i18n::t("Save or discard unsaved feedback fields before switching or closing."));
            if let Some(text) = copy {
                self.dialogs.open(dialogs::AppDialog::FeedbackCopy { text });
            }
            return;
        }
        let remaining = drafts.map(|drafts| drafts.remaining(&command));
        let selected = remaining.as_ref().and_then(|drafts| drafts.selected.clone()).or_else(|| command.target_id());
        let result = match command {
            Command::Import => {
                self.begin_versioned_import(view);
                return;
            }
            Command::Export => {
                self.begin_versioned_export(view);
                return;
            }
            Command::Jump(row) => {
                self.jump_versioned_review(view, &row);
                return;
            }
            Command::Accept(row) => {
                self.accept_versioned_review(ctx, view, *row);
                return;
            }
            Command::Reject(row) => {
                self.reject_versioned_review(view, *row);
                return;
            }
            Command::Undo(row) => {
                self.undo_versioned_review(ctx, view, *row);
                return;
            }
            Command::Reconcile(row, accepted) => {
                self.prepare_versioned_reconcile(view, *row, accepted);
                return;
            }
            Command::Add(draft) => view.prepare_change(&self.session, LocalChange::Add(std::slice::from_ref(&draft))),
            Command::Edit(row, edit) => view.prepare_change(&self.session, LocalChange::EditCore(&row, &edit)),
            Command::AddReply(row, parent, text) => view.prepare_change(&self.session, LocalChange::AddReply(&row, parent.as_deref(), &text)),
            Command::EditReply(row, id, text) => view.prepare_change(&self.session, LocalChange::EditReply(&row, &id, &text)),
            Command::Remove(row) => view.prepare_change(&self.session, LocalChange::RemoveThread(&row)),
            Command::RemoveReply(row, id) => view.prepare_change(&self.session, LocalChange::RemoveReply(&row, &id)),
            Command::Reanchor(row, anchor) => {
                self.preview_versioned_change(view, &row, LocalChange::Reanchor(&row, &anchor));
                return;
            }
            Command::AdoptCore(row, revision) => {
                self.preview_versioned_change(view, &row, LocalChange::AdoptCore(&row, &revision));
                return;
            }
            Command::AdoptReply(row, id, revision) => {
                self.preview_versioned_change(view, &row, LocalChange::AdoptReply(&row, &id, &revision));
                return;
            }
        };
        let result = result.and_then(|preview| {
            let expected = selected.as_ref().and_then(|id| preview.proposed().rows().iter().find(|row| &row.local_id == id)).cloned();
            preview.confirm(&self.session).map(|_| expected)
        });
        match result {
            Ok(expected) => {
                self.review.invalidate();
                self.notify(i18n::t("Comments saved"));
                if modal {
                    if let Some(drafts) = remaining {
                        self.reopen_versioned_with_drafts(selected, expected, drafts);
                    } else {
                        self.reopen_versioned(selected);
                    }
                }
            }
            Err(error) => {
                self.notify_error(error.to_string());
                self.review.invalidate();
                if let Some(text) = copy {
                    self.dialogs.open(dialogs::AppDialog::FeedbackCopy { text });
                }
            }
        }
    }

    fn preview_versioned_change(&mut self, view: VersionedReviewView, row: &LocalRow, action: LocalChange<'_>) {
        match view.prepare_change(&self.session, action) {
            Ok(preview) => {
                let Some(next) = preview.proposed().rows().iter().find(|next| next.local_id == row.local_id) else { return };
                let before = projection(row);
                let after = projection(next);
                let source = preview.evidence().first().map(|proof| (proof.sample().version().sha256.clone(), proof.dirty()));
                let generation = self.review_runtime.put(Slot::Change(Box::new(preview)));
                self.dialogs.open(dialogs::AppDialog::ReviewChange { generation, before: Box::new(before), after: Box::new(after), source });
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn confirm_review_change(&mut self, generation: u64) {
        let result = (|| {
            let Slot::Change(preview) = self.review_runtime.take(generation)? else {
                return Err(i18n::t("Review preview is stale; reopen Review.").into());
            };
            preview.confirm(&self.session).map_err(|error| error.to_string())
        })();
        self.review.invalidate();
        match result {
            Ok(_) => {
                self.notify(i18n::t("Comments saved"));
                self.reopen_versioned(None);
            }
            Err(error) => self.notify_error(error),
        }
    }

    fn prepare_versioned_reconcile(&mut self, view: VersionedReviewView, row: LocalRow, accepted: bool) {
        if let Err(error) = view.checked_row(&self.session, &row) {
            self.notify_error(error.to_string());
            return;
        }
        let record = projection(&row);
        let generation = self.review_runtime.put(Slot::Reconcile { view: Box::new(view), row: Box::new(row), accepted });
        self.dialogs.open(dialogs::AppDialog::ReviewReconcileV2 { generation, accepted, record: Box::new(record) });
    }

    pub(crate) fn confirm_versioned_reconcile(&mut self, generation: u64) {
        match self.review_runtime.take(generation) {
            Ok(Slot::Reconcile { view, row, accepted }) => self.reconcile_versioned_review(*view, *row, accepted),
            Ok(_) => self.notify_error(i18n::t("Review preview is stale; reopen Review.")),
            Err(error) => self.notify_error(error),
        }
    }

    pub(crate) fn save_versioned_suggestions(&mut self, incoming: Vec<comments_store::Comment>) -> Result<usize, String> {
        self.review.invalidate();
        let drafts: Vec<_> = incoming
            .into_iter()
            .map(|comment| LocalDraftRequest {
                anchor: AnchorRequest { file: comment.file, start: comment.start as u64, end: comment.end as u64, quote: comment.quote },
                text: comment.text,
                suggestion: comment.suggestion,
                bind_current: true,
            })
            .collect();
        let result = (|| {
            let view = self.load_versioned_review()?;
            let preview = view.prepare_change(&self.session, LocalChange::Add(&drafts)).map_err(|error| error.to_string())?;
            let added = preview.summary().added_threads;
            preview.confirm(&self.session).map_err(|error| error.to_string())?;
            Ok(added)
        })();
        self.review.invalidate();
        result
    }

    pub(crate) fn jump_versioned_review(&mut self, view: VersionedReviewView, row: &LocalRow) {
        let result = (|| {
            let (proof, text) = view.checked_anchor_text(&self.session, row).map_err(|error| error.to_string())?;
            let index = self.session.open_review_source(&row.projection.file, &text).map_err(|error| error.to_string())?;
            Ok::<_, String>((index, proof.path().to_owned(), row.projection.start as usize))
        })();
        match result {
            Ok((index, path, start)) => {
                self.set_active_document(index);
                self.screen = Screen::Editor;
                self.selection = None;
                self.workspace_scroll_pending = None;
                self.editor_cursor = Some((path, start));
                self.cursor_char = start;
            }
            Err(error) => self.notify_error(error),
        }
    }
}

impl ManageState {
    pub(crate) fn drafts(&self) -> DraftFields {
        let row = self.rows.iter().find(|row| self.selected.as_ref() == Some(&row.local_id));
        let selected_reply = row.and_then(|row| {
            let index = row.local_reply_ids.iter().position(|id| self.selected_reply.as_ref() == Some(id))?;
            row.projection.replies.get(index)
        });
        DraftFields {
            selected: self.selected.clone(),
            selected_reply: self.selected_reply.clone(),
            anchor: self.anchor.clone(),
            body: row.is_some_and(|row| self.body != row.projection.text).then(|| self.body.clone()),
            proposal: row.is_some_and(|row| self.proposal != row.projection.suggestion.as_deref().unwrap_or("")).then(|| self.proposal.clone()),
            reply_body: selected_reply.is_some_and(|reply| self.reply_body != reply.text).then(|| self.reply_body.clone()),
            reply: (!self.reply.is_empty()).then(|| self.reply.clone()),
            draft: (!self.draft.is_empty()).then(|| self.draft.clone()),
        }
    }

    pub(crate) fn has_unsaved_fields(&self) -> bool {
        if !self.draft.is_empty() || !self.reply.is_empty() {
            return true;
        }
        let Some(row) = self.rows.iter().find(|row| self.selected.as_ref() == Some(&row.local_id)) else { return false };
        self.body != row.projection.text
            || self.proposal != row.projection.suggestion.as_deref().unwrap_or("")
            || self
                .selected_reply
                .as_ref()
                .and_then(|id| row.local_reply_ids.iter().position(|reply| reply == id))
                .is_some_and(|index| self.reply_body != row.projection.replies[index].text)
    }

    fn restore_drafts(&mut self, drafts: DraftFields) {
        // A fresh row was already selected and compared against the exact
        // proposed persisted row. Restore only unsubmitted fields.
        if let Some(id) = drafts.selected_reply
            && let Some(text) = self
                .rows
                .iter()
                .find(|row| self.selected.as_ref() == Some(&row.local_id))
                .and_then(|row| row.local_reply_ids.iter().position(|reply| reply == &id).map(|index| row.projection.replies[index].text.clone()))
        {
            self.selected_reply = Some(id);
            self.reply_body = text;
        }
        if let Some(body) = drafts.body {
            self.body = body;
        }
        if let Some(proposal) = drafts.proposal {
            self.proposal = proposal;
        }
        if let Some(reply_body) = drafts.reply_body {
            self.reply_body = reply_body;
        }
        if let Some(reply) = drafts.reply {
            self.reply = reply;
        }
        if let Some(draft) = drafts.draft {
            self.draft = draft;
            self.anchor = drafts.anchor;
        }
    }

    fn discard_unsaved(&mut self) {
        self.draft.clear();
        self.reply.clear();
        if let Some(row) = self.rows.iter().find(|row| self.selected.as_ref() == Some(&row.local_id)) {
            self.body.clone_from(&row.projection.text);
            self.proposal = row.projection.suggestion.clone().unwrap_or_default();
            self.reply_body = self
                .selected_reply
                .as_ref()
                .and_then(|id| row.local_reply_ids.iter().position(|reply| reply == id))
                .map_or_else(String::new, |index| row.projection.replies[index].text.clone());
        }
    }

    pub(crate) fn select(&mut self, id: &str) {
        if self.selected.as_deref() == Some(id) || self.has_unsaved_fields() {
            return;
        }
        if let Some(row) = self.rows.iter().find(|row| row.local_id == id) {
            self.selected = Some(id.to_owned());
            self.selected_reply = None;
            self.body.clone_from(&row.projection.text);
            self.proposal = row.projection.suggestion.clone().unwrap_or_default();
            self.reply.clear();
            self.reply_body.clear();
        }
    }
}

impl ManageState {
    pub(crate) fn body(&mut self, ui: &mut egui::Ui) -> Option<Command> {
        use crate::{components, i18n::t, widgets};
        use pho_typeset_engine::review_exchange::Status;
        ui.add(egui::Label::new(t("Versioned local feedback")).wrap());
        ui.add(egui::Label::new(t("Save each change explicitly. Other unsaved fields are kept until saved or discarded.")).wrap());
        let button = |ui: &mut egui::Ui, label, enabled| {
            let output = components::button_with(ui, t(label), components::Kind::Secondary, None, components::Density::Compact, enabled);
            if output.clicked() && output.response.has_focus() {
                crate::review_panel::consume_activation_text(ui);
            }
            output.clicked()
        };
        let drafts = self.drafts();
        if drafts.dirty() {
            ui.add(egui::Label::new(t("Save or discard unsaved feedback fields before switching or closing.")).wrap());
            ui.horizontal_wrapped(|ui| {
                if button(ui, "Copy unsaved fields", true)
                    && let Some(text) = drafts.copy_text()
                {
                    ui.ctx().copy_text(text);
                }
                if button(ui, "Discard unsaved fields", true) {
                    self.discard_unsaved();
                }
            });
        }
        let mut command = None;
        ui.horizontal_wrapped(|ui| {
            let enabled = !self.has_unsaved_fields();
            if button(ui, "Import feedback…", enabled) {
                command = Some(Command::Import);
            }
            if button(ui, "Export feedback…", enabled) {
                command = Some(Command::Export);
            }
        });
        let mut chosen = None;
        egui::ScrollArea::vertical().id_salt("feedback-v2-rows").max_height(160.0).show(ui, |ui| {
            for row in &self.rows {
                let label = format!("{} · {} · {}", row.projection.file, row.projection.text, row.local_id);
                if ui
                    .scope_builder(egui::UiBuilder::new().id_salt(&row.local_id), |ui| {
                        widgets::row(ui, widgets::Row::new(&label).selected(self.selected.as_ref() == Some(&row.local_id)))
                    })
                    .inner
                    .response
                    .on_hover_text(label)
                    .clicked()
                {
                    chosen = Some(row.local_id.clone());
                }
            }
        });
        if let Some(id) = chosen {
            self.select(&id);
        }
        let valid_text = |text: &str| {
            text.chars().take(pho_typeset_engine::review_exchange::MAX_TEXT_CHARS + 1).count() <= pho_typeset_engine::review_exchange::MAX_TEXT_CHARS
        };
        if [&self.draft, &self.body, &self.proposal, &self.reply, &self.reply_body].iter().any(|text| !valid_text(text)) {
            ui.add(egui::Label::new(t("Feedback text is too long; limit 12,000 characters.")).wrap());
        }

        if let Some(row) = self.rows.iter().find(|row| self.selected.as_ref() == Some(&row.local_id)).cloned() {
            let protected = row.protected();
            egui::ScrollArea::vertical().id_salt("feedback-v2-details").max_height(300.0).show(ui, |ui| {
                ui.label(t("Quoted text"));
                ui.add(egui::Label::new(row.projection.quote.as_str()).selectable(true).wrap());
                let shared = self.shared_status.iter().find(|(id, _)| id == &row.local_id).map(|(_, status)| *status);
                if let Some(status) = shared {
                    ui.label(crate::i18n::tf(
                        "Shared status: {status}",
                        &[("status", t(if status == Status::Open { "Unresolved" } else { "Resolved" }))],
                    ));
                }
                if button(ui, "Go to comment", self.bound_ids.contains(&row.local_id) && !self.has_unsaved_fields()) {
                    command = Some(Command::Jump(Box::new(row.clone())));
                }
                if protected {
                    ui.add(egui::Label::new(t("Manage pending or recorded decisions in the Review sidebar.")).wrap());
                    ui.add(egui::Label::new(row.projection.text.as_str()).wrap());
                } else {
                    components::multiline_field(ui, t("Comment"), &mut self.body, t("Comment"), 3);
                    if button(ui, "Save comment", valid_text(&self.body) && !self.body.trim().is_empty() && self.body != row.projection.text) {
                        command = Some(Command::Edit(Box::new(row.clone()), CoreEdit { body: Some(self.body.clone()), ..Default::default() }));
                    }
                    components::multiline_field(ui, t("Suggestion"), &mut self.proposal, t("Suggested replacement"), 2);
                    ui.horizontal_wrapped(|ui| {
                        if button(
                            ui,
                            "Save suggestion",
                            valid_text(&self.proposal) && row.projection.suggestion.as_deref() != Some(self.proposal.as_str()),
                        ) {
                            command = Some(Command::Edit(
                                Box::new(row.clone()),
                                CoreEdit { proposal: Some(Some(self.proposal.clone())), ..Default::default() },
                            ));
                        }
                        if button(
                            ui,
                            "Clear suggestion",
                            row.projection.suggestion.is_some() && self.proposal == row.projection.suggestion.as_deref().unwrap_or(""),
                        ) {
                            command = Some(Command::Edit(Box::new(row.clone()), CoreEdit { proposal: Some(None), ..Default::default() }));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        let resolved = shared.map_or(row.projection.resolved, |status| status == Status::Resolved);
                        let status_label = match (shared.is_some(), resolved) {
                            (true, true) => "Reopen shared feedback",
                            (true, false) => "Resolve shared feedback",
                            (false, true) => "Reopen",
                            (false, false) => "Resolve",
                        };
                        if button(ui, status_label, !self.has_unsaved_fields()) {
                            command = Some(Command::Edit(
                                Box::new(row.clone()),
                                CoreEdit { status: Some(if resolved { Status::Open } else { Status::Resolved }), ..Default::default() },
                            ));
                        }
                        if button(ui, "Delete comment", !self.has_unsaved_fields()) {
                            command = Some(Command::Remove(Box::new(row.clone())));
                        }
                        if button(ui, "Re-anchor to selection", self.anchor.is_some() && !self.has_unsaved_fields())
                            && let Some(anchor) = self.anchor.clone()
                        {
                            command = Some(Command::Reanchor(Box::new(row.clone()), anchor));
                        }
                    });
                }
                if let Some(replacement) = &row.projection.suggestion {
                    ui.label(t("Diff"));
                    ui.add(egui::Label::new(crate::dialogs::suggestion_diff(&row.projection.quote, replacement)).selectable(true).wrap());
                }
                ui.label(t("Replies"));
                for (index, reply) in row.projection.replies.iter().enumerate() {
                    let id = &row.local_reply_ids[index];
                    let mut label = format!("{} · {}", reply.text, id);
                    if let Some(parent) = reply.parent.and_then(|parent| row.local_reply_ids.get(parent as usize)) {
                        label.push_str(&format!(" · {}", crate::i18n::tf("Parent reply: {id}", &[("id", parent)])));
                    }
                    if ui
                        .scope_builder(egui::UiBuilder::new().id_salt(id), |ui| {
                            widgets::row(ui, widgets::Row::new(&label).selected(self.selected_reply.as_ref() == Some(id)))
                        })
                        .inner
                        .response
                        .on_hover_text(label)
                        .clicked()
                        && !self.has_unsaved_fields()
                        && self.selected_reply.as_ref() != Some(id)
                    {
                        self.selected_reply = Some(id.clone());
                        self.reply_body.clone_from(&reply.text);
                    }
                }
                if !protected {
                    if let Some(id) = self.selected_reply.clone() {
                        components::multiline_field(ui, t("Edit reply"), &mut self.reply_body, t("Reply"), 2);
                        if button(ui, "Save reply", valid_text(&self.reply_body) && !self.reply_body.trim().is_empty()) {
                            command = Some(Command::EditReply(Box::new(row.clone()), id.clone(), self.reply_body.clone()));
                        }
                        let index = row.local_reply_ids.iter().position(|reply_id| reply_id == &id);
                        let leaf = index.is_some_and(|index| !row.projection.replies.iter().any(|reply| reply.parent == Some(index as u64)));
                        if button(ui, "Delete reply", leaf && !self.has_unsaved_fields()) {
                            command = Some(Command::RemoveReply(Box::new(row.clone()), id));
                        }
                        if button(ui, "Cancel reply", !self.has_unsaved_fields()) {
                            self.selected_reply = None;
                            self.reply_body.clear();
                        }
                    }
                    components::field(ui, t("Reply"), &mut self.reply, components::FieldOptions { fill: true, ..Default::default() });
                    if button(ui, "Add reply", valid_text(&self.reply) && !self.reply.trim().is_empty()) {
                        command = Some(Command::AddReply(Box::new(row.clone()), self.selected_reply.clone(), self.reply.clone()));
                    }
                    if row.projection.suggestion.is_some() && !row.projection.resolved {
                        let clean = !self.has_unsaved_fields();
                        let bound = self.bound_ids.contains(&row.local_id);
                        let pending = self.rows.iter().any(|row| row.decision == Some(LocalDecision::Pending));
                        if button(ui, "Accept suggestion", clean && bound && !pending) {
                            command = Some(Command::Accept(Box::new(row.clone())));
                        }
                        if button(ui, "Reject suggestion", clean) {
                            command = Some(Command::Reject(Box::new(row.clone())));
                        }
                        if !clean {
                            ui.add(egui::Label::new(t("Save and reopen comments before applying a suggestion.")).wrap());
                        }
                        if !bound {
                            ui.add(egui::Label::new(t("Versioned anchor needs explicit re-anchor")).wrap());
                        }
                    }
                    let cores = self.cores.iter().filter(|(id, _)| id == &row.local_id);
                    let replies = self.replies.iter().filter(|(id, _)| id == &row.local_id);
                    if cores.clone().count() + replies.clone().count() > 0 {
                        ui.label(t("Retained feedback versions"));
                        for (_, alternative) in cores {
                            ui.add(
                                egui::Label::new(format!(
                                    "{} · {} · {} · {}",
                                    alternative.path, alternative.quote, alternative.body, alternative.revision
                                ))
                                .wrap(),
                            );
                            if ui
                                .scope_builder(egui::UiBuilder::new().id_salt(&alternative.revision), |ui| {
                                    button(ui, "Adopt comment version", !self.has_unsaved_fields())
                                })
                                .inner
                            {
                                command = Some(Command::AdoptCore(Box::new(row.clone()), alternative.revision.clone()));
                            }
                        }
                        for (_, alternative) in replies {
                            ui.add(egui::Label::new(format!("{} · {}", alternative.body, alternative.revision)).wrap());
                            if ui
                                .scope_builder(egui::UiBuilder::new().id_salt(&alternative.revision), |ui| {
                                    button(ui, "Adopt reply version", !self.has_unsaved_fields())
                                })
                                .inner
                            {
                                command = Some(Command::AdoptReply(
                                    Box::new(row.clone()),
                                    alternative.local_reply_id.clone(),
                                    alternative.revision.clone(),
                                ));
                            }
                        }
                    }
                }
            });
        }
        if let Some(anchor) = self.anchor.clone() {
            ui.add(egui::Label::new(crate::i18n::tf("Comment on “{quote}” in {file}", &[("quote", &anchor.quote), ("file", &anchor.file)])).wrap());
            components::multiline_field(ui, t("New comment"), &mut self.draft, t("New comment"), 2);
            if button(ui, "Add comment", valid_text(&self.draft) && !self.draft.trim().is_empty()) {
                command =
                    Some(Command::Add(LocalDraftRequest { anchor: anchor.clone(), text: self.draft.clone(), suggestion: None, bind_current: true }));
            }
            if button(ui, "Add detached comment", valid_text(&self.draft) && !self.draft.trim().is_empty()) {
                command = Some(Command::Add(LocalDraftRequest { anchor, text: self.draft.clone(), suggestion: None, bind_current: false }));
            }
        } else {
            ui.label(t("Select text in the editor to add a comment."));
        }
        // Same-frame field input must not allow a previously clean destructive
        // button to consume an unsubmitted field even if its earlier render did.
        command.filter(|command| self.drafts().allows(command))
    }
}
