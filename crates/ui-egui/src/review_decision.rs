//! Local review decision controller. The comment store and recovery draft are separate durable
//! files: retain a Pending marker and the proposal on every uncertain outcome.
use std::path::{Component, Path, PathBuf};

use pho_typeset_engine::{
    ReviewEditToken,
    review_exchange_store::{DecisionAction, LocalDecision, LocalRow, VersionedReviewView, plan_decision},
};

use super::*;

#[derive(Clone, PartialEq)]
enum ReviewMarker {
    Legacy(comments_store::Comment),
    Versioned(Box<LocalRow>),
}

impl ReviewMarker {
    fn comment(&self) -> comments_store::Comment {
        match self {
            Self::Legacy(comment) => comment.clone(),
            Self::Versioned(row) => review_runtime::projection(row),
        }
    }
}

#[derive(Clone)]
pub(crate) struct ReviewAcceptance {
    root: PathBuf,
    pending: ReviewMarker,
    edit: ReviewEditToken,
    was_excluded: bool,
}

impl PhoTypesetApp {
    /// Legacy dialog actions must still match its entire saved list. The common controller
    /// independently checks the selected record again before any mutation.
    pub(crate) fn legacy_review_decision(&mut self, ctx: &egui::Context, list: Vec<comments_store::Comment>, index: usize, reject: bool) {
        let Some(comment) = list.get(index).cloned() else { return };
        if !self.review_record(&comment).is_ok_and(|(_, fresh, _)| fresh == list) {
            self.notify_error(i18n::t("Save and reopen comments before applying a suggestion."));
            self.open_comments_copy(list);
            return;
        }
        if reject {
            self.reject_review(comment);
        } else {
            self.accept_review(ctx, comment);
        }
    }

    fn review_record(&self, expected: &comments_store::Comment) -> Result<(PathBuf, Vec<comments_store::Comment>, usize), String> {
        self.legacy_review_mode()?;
        let _guard = self.session.review_project_guard().map_err(|err| err.to_string())?;
        let root = self.session.project().ok_or_else(|| i18n::t("Open a project to review comments.").to_owned())?.root();
        let directory = recovery_directory().ok_or_else(|| i18n::t("The user settings folder is unavailable").to_owned())?;
        let store = comments_store::path(&directory, root);
        let list = comments_store::load(&store).map_err(|err| err.to_string())?;
        let identity = expected.identity();
        let mut matching = list.iter().enumerate().filter(|(_, comment)| comment.identity() == identity);
        let (index, found) = matching.next().ok_or_else(|| i18n::t("Save and reopen comments before applying a suggestion.").to_owned())?;
        if found != expected || matching.next().is_some() {
            return Err(i18n::t("Save and reopen comments before applying a suggestion.").to_owned());
        }
        Ok((store, list, index))
    }

    fn set_review_decision(
        &mut self,
        expected: &comments_store::Comment,
        decision: Option<comments_store::Decision>,
    ) -> Result<comments_store::Comment, String> {
        let _guard = self.session.review_project_guard().map_err(|err| err.to_string())?;
        let (store, fresh, index) = self.review_record(expected)?;
        if decision == Some(comments_store::Decision::Pending)
            && fresh.iter().any(|comment| comment.decision == Some(comments_store::Decision::Pending))
        {
            return Err(i18n::t("Resolve the pending review decision first.").to_owned());
        }
        let mut next = fresh.clone();
        next[index].decision = decision;
        next[index].resolved = matches!(decision, Some(comments_store::Decision::Accepted | comments_store::Decision::Rejected));
        let updated = next[index].clone();
        let result = comments_store::save_if_unchanged(&store, &fresh, &next).map_err(|err| err.to_string());
        self.review.invalidate();
        result.map(|()| updated)
    }

    pub(crate) fn review_undo_identity(&self) -> Option<comments_store::CommentIdentity> {
        let live = self.review_acceptance.as_ref()?;
        let ReviewMarker::Legacy(comment) = &live.pending else { return None };
        self.session.can_undo_review_edit(&live.edit).then(|| comment.identity())
    }

    pub(crate) fn versioned_undo_id(&self) -> Option<String> {
        let live = self.review_acceptance.as_ref()?;
        let ReviewMarker::Versioned(row) = &live.pending else { return None };
        self.session.can_undo_review_edit(&live.edit).then(|| row.local_id.clone())
    }

    fn verify_marker(&self, marker: &ReviewMarker) -> Result<(), String> {
        match marker {
            ReviewMarker::Legacy(comment) => self.review_record(comment).map(|_| ()),
            ReviewMarker::Versioned(row) => {
                self.load_versioned_review()?.checked_row(&self.session, row).map(|_| ()).map_err(|error| error.to_string())
            }
        }
    }

    fn clear_marker_after_verified_rollback(&mut self, marker: &ReviewMarker) -> Result<(), String> {
        match marker {
            ReviewMarker::Legacy(comment) => self.set_review_decision(comment, None).map(|_| ()),
            ReviewMarker::Versioned(row) => {
                let view = self.load_versioned_review()?;
                self.publish_versioned_decision(view, row, DecisionAction::ClearPendingAfterVerifiedRollback)
            }
        }
    }

    fn publish_versioned_decision(&mut self, view: VersionedReviewView, row: &LocalRow, action: DecisionAction<'_>) -> Result<(), String> {
        let plan = plan_decision(view.state(), row, action).map_err(|error| error.to_string())?;
        let result = view.publish_controller_verified_decision(&self.session, plan).map(|_| ()).map_err(|error| error.to_string());
        self.review.invalidate();
        result
    }

    fn show_marker_copy_if_legacy(&mut self, marker: &ReviewMarker) {
        if let ReviewMarker::Legacy(comment) = marker {
            self.open_comments_copy(vec![comment.clone()]);
        }
    }

    pub(crate) fn accept_review(&mut self, ctx: &egui::Context, comment: comments_store::Comment) {
        match self.accept_review_inner(ctx, &comment) {
            Ok(()) => self.notify(i18n::t("Accepted into the editor. Save explicitly to publish, or undo this acceptance.")),
            Err(error) => self.notify_error(error),
        }
    }

    fn accept_review_inner(&mut self, ctx: &egui::Context, comment: &comments_store::Comment) -> Result<(), String> {
        if self.session.has_pending_local_reference() {
            return Err(i18n::t("Save, undo, or discard the pending reference draft before applying review changes.").into());
        }
        let _guard = self.session.review_project_guard().map_err(|err| err.to_string())?;
        let (_, fresh, _) = self.review_record(comment)?;
        let pending = comments_store::Decision::Pending;
        if fresh.iter().any(|comment| comment.decision == Some(pending)) {
            return Err(i18n::t("Resolve the pending review decision first.").to_owned());
        }
        let replacement = comment.suggestion.as_deref().ok_or_else(|| i18n::t("Comment cannot be located safely; check its anchor.").to_owned())?;
        let (path, text) = self.session.review_source(&comment.file).map_err(|err| err.to_string())?;
        if !comments_store::safe_to_apply(comment, &text)
            || replacement == comment.quote
            || replacement.chars().count() > 12_000
            || text.len().saturating_sub(comment.quote.len()).saturating_add(replacement.len()) as u64 > pho_typeset_project::MAX_FILE_BYTES
            || self.session.has_pending_draft(&path)
            || !self.session.review_recovery_available()
        {
            return Err(i18n::t("The review change is unavailable, unchanged, ambiguous, or recovery is not ready.").to_owned());
        }
        // Durable no-reapply marker before any source transaction.
        let marker = ReviewMarker::Legacy(self.set_review_decision(comment, Some(pending))?);
        self.verify_marker(&marker)?;
        self.apply_pending_review(ctx, marker, path, text)
    }

    pub(crate) fn accept_versioned_review(&mut self, ctx: &egui::Context, view: VersionedReviewView, row: LocalRow) {
        let result = (|| {
            if self.session.has_pending_local_reference() {
                return Err(i18n::t("Save, undo, or discard the pending reference draft before applying review changes.").into());
            }
            let preview = view.prepare_pending(&self.session, &row, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
            let confirmed = preview.confirm(&self.session, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
            self.review.invalidate();
            let marker = confirmed.marker;
            // The Pending publication is separate from the actual unsaved edit.
            // Recheck exact current durable row and its guarded live+saved sample.
            let current = self.load_versioned_review()?;
            let (proof, text) = current.checked_anchor_text(&self.session, &marker).map_err(|error| error.to_string())?;
            drop(current);
            self.apply_pending_review(ctx, ReviewMarker::Versioned(Box::new(marker)), proof.path().to_owned(), text)
        })();
        match result {
            Ok(()) => self.notify(i18n::t("Accepted into the editor. Save explicitly to publish, or undo this acceptance.")),
            Err(error) => {
                self.review.invalidate();
                self.notify_error(error);
            }
        }
    }

    fn apply_pending_review(&mut self, ctx: &egui::Context, marker: ReviewMarker, path: PathBuf, text: String) -> Result<(), String> {
        let comment = marker.comment();
        let replacement = comment.suggestion.as_deref().ok_or_else(|| i18n::t("Comment cannot be located safely; check its anchor.").to_owned())?;
        let root = self.session.project().ok_or_else(|| i18n::t("Open a project to review comments.").to_owned())?.root().to_owned();
        let _guard = self.session.review_project_guard().map_err(|error| error.to_string())?;
        let edit = match self.session.apply_review_edit(&comment.file, &text, comment.start..comment.end, &comment.quote, replacement) {
            Ok(edit) => edit,
            Err(error) => {
                return match self.clear_marker_after_verified_rollback(&marker) {
                    Ok(()) => Err(error.to_string()),
                    Err(clear) => Err(i18n::tf("Review decision could not be verified: {error}", &[("error", &format!("{error}; {clear}"))])),
                };
            }
        };
        let was_excluded = !self.recovery_autosave.insert(path.clone());
        self.review_acceptance = Some(ReviewAcceptance { root, pending: marker.clone(), edit, was_excluded });
        self.reset_editor_after_disk_change(ctx, path.clone());
        self.workspace_scroll_pending = None;
        self.editor_cursor = Some((path, comment.start + replacement.chars().count()));
        if let Err(error) = self.session.checkpoint_recovery() {
            let result = self.undo_marker_with_clear(ctx, &marker, |app, marker| app.clear_marker_after_verified_rollback(marker));
            return Err(i18n::tf(
                "Review recovery checkpoint failed: {error}",
                &[(
                    "error",
                    &match result {
                        Ok(()) => error.to_string(),
                        Err(rollback) => format!("{error}; {rollback}"),
                    },
                )],
            ));
        }
        Ok(())
    }

    pub(crate) fn undo_review(&mut self, ctx: &egui::Context, comment: comments_store::Comment) {
        match self.undo_review_inner(ctx, &comment) {
            Ok(()) => self.notify(i18n::t("Undid the review acceptance.")),
            Err(error) => self.notify_error(error),
        }
    }

    fn undo_review_inner(&mut self, ctx: &egui::Context, comment: &comments_store::Comment) -> Result<(), String> {
        self.undo_review_with_clear(ctx, comment, |app, record| app.set_review_decision(record, None).map(|_| ()))
    }

    // The clear callback runs only after a checked rollback and durable recovery checkpoint.
    // It provides a deterministic failure seam for regression tests without real disk failures.
    pub(crate) fn undo_review_with_clear(
        &mut self,
        ctx: &egui::Context,
        comment: &comments_store::Comment,
        clear: impl FnOnce(&mut Self, &comments_store::Comment) -> Result<(), String>,
    ) -> Result<(), String> {
        self.undo_marker_with_clear(ctx, &ReviewMarker::Legacy(comment.clone()), |app, _| clear(app, comment))
    }

    pub(crate) fn undo_versioned_review(&mut self, ctx: &egui::Context, view: VersionedReviewView, row: LocalRow) {
        let result = (|| {
            view.checked_row(&self.session, &row).map_err(|error| error.to_string())?;
            let plan = plan_decision(view.state(), &row, DecisionAction::ClearPendingAfterVerifiedRollback).map_err(|error| error.to_string())?;
            self.undo_marker_with_clear(ctx, &ReviewMarker::Versioned(Box::new(row)), |app, _| {
                view.publish_controller_verified_decision(&app.session, plan).map(|_| ()).map_err(|error| error.to_string())
            })
        })();
        match result {
            Ok(()) => self.notify(i18n::t("Undid the review acceptance.")),
            Err(error) => self.notify_error(error),
        }
    }

    fn undo_marker_with_clear(
        &mut self,
        ctx: &egui::Context,
        marker: &ReviewMarker,
        clear: impl FnOnce(&mut Self, &ReviewMarker) -> Result<(), String>,
    ) -> Result<(), String> {
        let _guard = self.session.review_project_guard().map_err(|err| err.to_string())?;
        let live = self
            .review_acceptance
            .clone()
            .filter(|live| live.pending == *marker)
            .ok_or_else(|| i18n::t("The review edit can no longer be undone as one transaction.").to_owned())?;
        self.verify_marker(marker)?;
        self.session.undo_review_edit(&live.edit).map_err(|err| err.to_string())?;
        self.review_acceptance = None;
        self.review.invalidate();
        if let Some(index) = self.session.documents().iter().position(|doc| doc.path == live.edit.path()) {
            self.set_active_document(index);
        }
        self.reset_editor_after_disk_change(ctx, live.edit.path().to_owned());
        self.workspace_scroll_pending = None;
        self.editor_cursor = Some((live.edit.path().to_owned(), marker.comment().start));
        // The prior buffer was restored. Keep the no-autosave exclusion on uncertain cleanup.
        self.session
            .checkpoint_recovery()
            .map_err(|err| i18n::tf("Review decision could not be verified: {error}", &[("error", &err.to_string())]))?;
        if let Err(err) = clear(self, marker) {
            self.show_marker_copy_if_legacy(marker);
            return Err(i18n::tf("Review decision could not be verified: {error}", &[("error", &err)]));
        }
        if !live.was_excluded {
            self.recovery_autosave.remove(live.edit.path());
        }
        Ok(())
    }

    pub(crate) fn reject_review(&mut self, comment: comments_store::Comment) {
        if comment.decision.is_some() || comment.resolved || comment.suggestion.is_none() {
            self.notify_error(i18n::t("Resolve the pending review decision first."));
            return;
        }
        match self.set_review_decision(&comment, Some(comments_store::Decision::Rejected)) {
            Ok(_) => self.notify(i18n::t("Rejected the suggestion without changing source.")),
            Err(error) => self.notify_error(error),
        }
    }

    pub(crate) fn reject_versioned_review(&mut self, view: VersionedReviewView, row: LocalRow) {
        match self.publish_versioned_decision(view, &row, DecisionAction::RejectProposal) {
            Ok(()) => self.notify(i18n::t("Rejected the suggestion without changing source.")),
            Err(error) => self.notify_error(error),
        }
    }

    /// True when this particular review buffer is among the explicitly requested dirty saves.
    pub(crate) fn review_requested_save(&self, all: bool) -> bool {
        self.review_acceptance.as_ref().is_some_and(|live| {
            self.session.project().is_some_and(|project| project.root() == live.root)
                && if all {
                    self.session.documents().iter().any(|doc| doc.path == live.edit.path() && doc.dirty)
                } else {
                    self.session.active_document().is_some_and(|doc| doc.path == live.edit.path() && doc.dirty)
                }
        })
    }

    /// Save is already committed by the user's explicit action. A failure here must not hide it
    /// or delete the proposal. Pending is deliberately left for explicit reconciliation.
    pub(crate) fn finish_review_save(&mut self) {
        let Some(live) = self.review_acceptance.clone() else { return };
        if !self.session.review_edit_saved(&live.edit) {
            self.notify_error(i18n::t("Source saved; review remains pending. Inspect the saved source to reconcile it."));
            return;
        }
        let result = match &live.pending {
            ReviewMarker::Legacy(comment) => self.set_review_decision(comment, Some(comments_store::Decision::Accepted)).map(|_| ()),
            ReviewMarker::Versioned(row) => self
                .load_versioned_review()
                .and_then(|view| self.publish_versioned_decision(view, row, DecisionAction::FinalizePendingAfterVerifiedSave)),
        };
        match result {
            Ok(()) => {
                self.review_acceptance = None;
                self.notify(i18n::t("Source saved and review acceptance recorded."));
            }
            Err(error) => {
                self.notify_error(i18n::tf("Source saved; review decision could not be verified: {error}", &[("error", &error)]));
                self.show_marker_copy_if_legacy(&live.pending);
            }
        }
    }

    pub(crate) fn request_review_reconcile(&mut self, ctx: &egui::Context, comment: comments_store::Comment, accepted: bool) {
        let Some(root) = self.session.project().map(|project| project.root().to_owned()) else { return };
        self.confirm(ctx, Confirmation::ReviewReconcile { root, comment: Box::new(comment), accepted });
    }

    pub(crate) fn review_closed(&mut self, path: &Path) {
        if self.review_acceptance.as_ref().is_some_and(|live| live.edit.path() == path) {
            self.review_acceptance = None;
            self.review.invalidate();
        }
    }

    /// Explicit metadata-only reconciliation when no exact undo receipt survives. Never infer
    /// an accepted source from quote occurrence, a recovered draft or the Pending marker.
    pub(crate) fn reconcile_review(&mut self, comment: comments_store::Comment, accepted: bool) {
        use comments_store::Decision;
        if comment.decision != Some(Decision::Pending) && (accepted || comment.decision.is_none()) {
            return;
        }
        let Some(project) = self.session.project() else { return };
        let relative = Path::new(&comment.file);
        let dirty = self.session.documents().iter().any(|doc| doc.relative == comment.file && doc.dirty);
        let pending_draft = !relative.as_os_str().is_empty()
            && relative.components().all(|part| matches!(part, Component::Normal(_)))
            && self.session.has_pending_draft(&project.root().join(relative));
        if dirty || pending_draft || (accepted && self.session.review_saved_source(&comment.file).is_err()) {
            self.notify_error(i18n::t("Save or discard the source draft before reconciling this review."));
            return;
        }
        // Mark accepted is an explicit metadata decision after confirmation, not a
        // claim that an edit was recovered. "Reopen proposal" never undoes source.
        match self.set_review_decision(&comment, accepted.then_some(Decision::Accepted)) {
            Ok(_) => {
                if self.review_acceptance.as_ref().is_some_and(|live| live.pending == ReviewMarker::Legacy(comment.clone())) {
                    self.review_acceptance = None;
                }
                self.notify(i18n::t("Review status updated without changing source."));
            }
            Err(error) => self.notify_error(error),
        }
    }

    pub(crate) fn reconcile_versioned_review(&mut self, view: VersionedReviewView, row: LocalRow, accepted: bool) {
        if row.decision != Some(LocalDecision::Pending) && (accepted || row.decision.is_none()) {
            return;
        }
        let comment = review_runtime::projection(&row);
        let Some(project) = self.session.project() else { return };
        let relative = Path::new(&comment.file);
        let dirty = self.session.documents().iter().any(|doc| doc.relative == comment.file && doc.dirty);
        let pending_draft = !relative.as_os_str().is_empty()
            && relative.components().all(|part| matches!(part, Component::Normal(_)))
            && self.session.has_pending_draft(&project.root().join(relative));
        if dirty || pending_draft || (accepted && self.session.review_saved_source(&comment.file).is_err()) {
            self.notify_error(i18n::t("Save or discard the source draft before reconciling this review."));
            return;
        }
        let action = if accepted { DecisionAction::ReconcilePendingAccepted } else { DecisionAction::ReopenRecordedProposal };
        match self.publish_versioned_decision(view, &row, action) {
            Ok(()) => {
                if self.review_acceptance.as_ref().is_some_and(|live| live.pending == ReviewMarker::Versioned(Box::new(row.clone()))) {
                    self.review_acceptance = None;
                }
                self.notify(i18n::t("Review status updated without changing source."));
            }
            Err(error) => self.notify_error(error),
        }
    }
}
