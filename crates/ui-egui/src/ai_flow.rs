//! The optional AI requests: a selection rewrite and a problem explanation, each shown as an exact
//! preview before anything is sent (docs/AI-PLAN.vi.md).

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

// Non-secret presentation identity, not request authority. Never reuse a
// Send control's scope across previews, including different app instances.
fn allocate_preview_view(next: &AtomicU64) -> Option<NonZeroU64> {
    let mut current = next.load(Ordering::Relaxed);
    loop {
        let view = NonZeroU64::new(current)?;
        let following = current.checked_add(1)?;
        match next.compare_exchange_weak(current, following, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return Some(view),
            Err(actual) => current = actual,
        }
    }
}

pub(crate) fn new_preview_view() -> Option<NonZeroU64> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    allocate_preview_view(&NEXT)
}

#[cfg(test)]
#[test]
fn fp6_preview_view_exhaustion_refuses_without_reuse() {
    let next = AtomicU64::new(u64::MAX - 1);
    assert_eq!(allocate_preview_view(&next).map(NonZeroU64::get), Some(u64::MAX - 1));
    assert!(allocate_preview_view(&next).is_none());
    assert!(allocate_preview_view(&next).is_none());
    assert_eq!(next.load(Ordering::Relaxed), u64::MAX);
}

pub(crate) fn request_error(error: impl ToString) -> String {
    let error = error.to_string();
    match error.as_str() {
        "The AI proposal changed or is unavailable. Preview it again." => {
            i18n::t("The AI proposal changed or is unavailable. Preview it again.").to_owned()
        }
        "The selected AI changes depend on omitted or ambiguous changes. Preview the proposal again." => {
            i18n::t("The selected AI changes depend on omitted or ambiguous changes. Preview the proposal again.").to_owned()
        }
        "The AI changes can no longer be undone." => i18n::t("The AI changes can no longer be undone.").to_owned(),
        "The AI request changed or is unavailable. Preview it again." => {
            i18n::t("The AI request changed or is unavailable. Preview it again.").to_owned()
        }
        "Open AI Connection settings to verify the selected credential, then preview again." => {
            i18n::t("Open AI Connection settings to verify the selected credential, then preview again.").to_owned()
        }
        _ => error,
    }
}

pub(crate) fn credential_label(state: &str) -> &str {
    match state {
        "environment" => i18n::t("Environment credential (verified at Send)"),
        "keychain" => i18n::t("System keychain credential (verified at Send)"),
        "none" => i18n::t("No credential (verified at Send)"),
        _ => i18n::t("Credential not verified; open AI Connection settings before Send"),
    }
}

fn agent_edit_rows(value: &serde_json::Value) -> Option<Vec<AgentEditRow>> {
    value
        .as_array()?
        .iter()
        .enumerate()
        .map(|(id, edit)| {
            if edit["id"].as_u64().and_then(|id| usize::try_from(id).ok()) != Some(id) {
                return None;
            }
            Some(AgentEditRow {
                id,
                file: edit["file"].as_str()?.to_owned(),
                old: edit["old"].as_str()?.to_owned(),
                new: edit["new"].as_str()?.to_owned(),
                reason: edit["reason"].as_str()?.to_owned(),
                diff: edit["diff"].as_str()?.to_owned(),
                selected: true,
            })
        })
        .collect()
}

impl AgentResultGuard {
    pub(crate) fn displayed(session: &AgentSession) -> Option<Self> {
        let AgentStage::Result { summary, edits, proposal: Some(proposal), result_view, apply_view, .. } = &session.stage else { return None };
        Some(Self { proposal: proposal.clone(), summary: summary.clone(), result_view: *result_view, apply_view: *apply_view, rows: edits.clone() })
    }

    fn same_proposal(&self, other: &Self) -> bool {
        self.proposal == other.proposal
            && self.result_view == other.result_view
            && self.summary == other.summary
            && self.rows.len() == other.rows.len()
            && self
                .rows
                .iter()
                .zip(&other.rows)
                .all(|(a, b)| a.id == b.id && a.file == b.file && a.old == b.old && a.new == b.new && a.reason == b.reason && a.diff == b.diff)
    }

    pub(crate) fn accepts(&self, session: &AgentSession, ids: &[usize]) -> bool {
        Self::displayed(session).is_some_and(|other| {
            self.same_proposal(&other)
                && self.apply_view == other.apply_view
                && self.rows == other.rows
                && self.rows.iter().filter(|row| row.selected).map(|row| row.id).eq(ids.iter().copied())
        })
    }

    fn observe(&mut self, other: Self) -> bool {
        if !self.same_proposal(&other) || other.apply_view < self.apply_view || (self.rows != other.rows && self.apply_view == other.apply_view) {
            return false;
        }
        *self = other;
        true
    }
}

impl PhoTypesetApp {
    pub(crate) fn open_ai_agent(&mut self) {
        if self.block_unsaved_feedback() {
            return;
        }
        if self.review_acceptance.is_some() {
            self.notify_error(i18n::t("Resolve the pending review decision first."));
            return;
        }
        let active = self.session.active_document().map(|document| document.relative.clone());
        match self.session.execute("ai.agent.files", &serde_json::json!({})) {
            Ok(value) => {
                let mut files: Vec<AgentFileChoice> = value["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|file| Some(AgentFileChoice { relative: file["relative"].as_str()?.to_owned(), selected: false }))
                    .collect();
                if files.is_empty() {
                    self.notify_error(i18n::t("This project has no LaTeX or Typst source files."));
                    return;
                }
                if let Some(relative) = active.as_deref()
                    && let Some(file) = files.iter_mut().find(|file| file.relative == relative)
                {
                    file.selected = true;
                }
                if !files.iter().any(|file| file.selected) {
                    files[0].selected = true;
                }
                // Re-entry replaces the prior Compose/Preview/Running
                // dialog. Revoke its outstanding receipt/job before opening
                // a fresh Compose so an old cloned Send cannot survive.
                self.ai_chat.cancel_pending();
                let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
                self.agent_result_guard = None;
                self.agent_undo_view = None;
                self.dialogs.open(dialogs::AppDialog::AiAgent {
                    session: AgentSession {
                        chat_turn: None,
                        feedback_scope: self.review_scope().ok(),
                        prompt: String::new(),
                        files,
                        stage: AgentStage::Compose,
                    },
                    focus: true,
                });
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    /// Shared Compose→Preview controller for the legacy modal and sidebar.
    /// This only prepares a checked request; the displayed Send control and
    /// engine grant remain the sole transport authority.
    pub(crate) fn preview_agent_session(&mut self, mut session: AgentSession) {
        if !self.ai_chat.owns(session.chat_turn) {
            self.notify_error(i18n::t("The AI request changed or is unavailable. Preview it again."));
            return;
        }
        self.agent_result_guard = None;
        self.agent_undo_view = None;
        let Some(send_view) = new_preview_view() else {
            let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
            session.stage = AgentStage::Error(i18n::t("The AI request changed or is unavailable. Preview it again.").to_owned());
            self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
            return;
        };
        let files: Vec<String> = session.files.iter().filter(|file| file.selected).map(|file| file.relative.clone()).collect();
        match self.session.execute("ai.agent.preview", &serde_json::json!({ "prompt": session.prompt, "files": files })) {
            Ok(value) => {
                session.stage = AgentStage::Preview {
                    send_view,
                    content: value["preview"].as_str().unwrap_or("").to_string(),
                    grant: value["grant"].as_str().unwrap_or("").to_owned(),
                    credential: value["credential"].as_str().unwrap_or("").to_owned(),
                    provider: value["provider"].as_str().unwrap_or("the configured provider").to_string(),
                    model: value["model"].as_str().unwrap_or("").to_string(),
                };
                self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
            }
            Err(error) => {
                session.stage = AgentStage::Error(request_error(error));
                self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
            }
        }
    }

    pub(crate) fn send_agent_session_with(
        &mut self,
        mut session: AgentSession,
        dispatch: impl FnOnce(&mut Session, &serde_json::Value) -> pho_typeset_engine::Result<serde_json::Value>,
    ) {
        if !self.ai_chat.owns(session.chat_turn) {
            self.notify_error(i18n::t("The AI request changed or is unavailable. Preview it again."));
            return;
        }
        let AgentStage::Preview { grant, .. } = &session.stage else { return };
        let files: Vec<String> = session.files.iter().filter(|file| file.selected).map(|file| file.relative.clone()).collect();
        match dispatch(&mut self.session, &serde_json::json!({ "prompt": session.prompt, "files": files, "grant": grant })) {
            Ok(_) => {
                self.ai_chat.sent(&session);
                session.stage = AgentStage::Running;
                self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
            }
            Err(error) => {
                session.stage = AgentStage::Error(request_error(error));
                self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
            }
        }
    }

    pub(crate) fn poll_ai_agent(&mut self, ctx: &egui::Context) {
        self.poll_ai_agent_with(ctx, |engine| engine.execute("ai.agent.poll", &serde_json::json!({})));
    }

    pub(crate) fn poll_ai_agent_with(
        &mut self,
        ctx: &egui::Context,
        dispatch: impl FnOnce(&mut Session) -> pho_typeset_engine::Result<serde_json::Value>,
    ) {
        let running = matches!(
            self.dialogs.get_mut::<dialogs::AppDialog>(),
            Some(dialogs::AppDialog::AiAgent { session, .. }) if matches!(session.stage, AgentStage::Running) && self.ai_chat.owns(session.chat_turn)
        );
        if !running {
            return;
        }
        let outcome = dispatch(&mut self.session);
        let Some(dialogs::AppDialog::AiAgent { session, .. }) = self.dialogs.get_mut::<dialogs::AppDialog>() else { return };
        match outcome {
            Ok(value) if value["running"] == true => ctx.request_repaint_after(Duration::from_millis(100)),
            Ok(value) if value["error"].is_string() => {
                self.ai_chat.failed(session.chat_turn);
                session.stage = AgentStage::Error(value["error"].as_str().unwrap_or("the AI request failed").to_string());
            }
            Ok(value) => {
                let displayed = (|| {
                    let summary = value["summary"].as_str()?.to_owned();
                    let edits = agent_edit_rows(&value["edits"])?;
                    let proposal = if edits.is_empty() { None } else { Some(value["proposal"].as_str()?.to_owned()) };
                    let result_view = new_preview_view()?;
                    let apply_view = new_preview_view()?;
                    Some(AgentStage::Result { summary, edits, error: None, proposal, result_view, apply_view })
                })();
                if let Some(stage) = displayed {
                    if let AgentStage::Result { summary, edits, .. } = &stage {
                        self.ai_chat.result(session.chat_turn, summary, edits.len());
                    }
                    session.stage = stage;
                    self.agent_result_guard = AgentResultGuard::displayed(session);
                } else {
                    self.ai_chat.failed(session.chat_turn);
                    session.stage = AgentStage::Error(i18n::t("The AI proposal changed or is unavailable. Preview it again.").to_owned());
                    self.agent_result_guard = None;
                    let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
                }
            }
            Err(error) => {
                self.ai_chat.failed(session.chat_turn);
                session.stage = AgentStage::Error(request_error(error));
            }
        }
    }

    pub(crate) fn sync_agent_selection_after_host(&mut self) {
        let Some(dialogs::AppDialog::AiAgent { session, .. }) = self.dialogs.get_mut::<dialogs::AppDialog>() else { return };
        let Some(current) = AgentResultGuard::displayed(session) else {
            if matches!(session.stage, AgentStage::Result { proposal: None, .. }) && self.agent_result_guard.take().is_some() {
                let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
            }
            return;
        };
        let Some(guard) = self.agent_result_guard.as_mut() else { return };
        if !guard.observe(current) {
            self.agent_result_guard = None;
            let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
            self.notify_error(i18n::t("The AI proposal changed or is unavailable. Preview it again."));
        }
    }

    pub(crate) fn apply_agent_result_with(
        &mut self,
        ctx: &egui::Context,
        mut session: AgentSession,
        ids: Vec<usize>,
        dispatch: impl FnOnce(&mut Session, &serde_json::Value) -> pho_typeset_engine::Result<serde_json::Value>,
    ) {
        if self.block_unsaved_feedback() {
            return;
        }
        if self.review_acceptance.is_some() || self.agent_result_guard.as_ref().is_none_or(|guard| !guard.accepts(&session, &ids)) {
            self.notify_error(i18n::t("The AI proposal changed or is unavailable. Preview it again."));
            return;
        }
        let Some(guard) = self.agent_result_guard.take() else { return };
        let Some(undo_view) = new_preview_view() else {
            let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
            self.notify_error(i18n::t("The AI proposal changed or is unavailable. Preview it again."));
            return;
        };
        let Some(root) = self.session.project().map(|project| project.root().to_owned()) else { return };
        let mut possible = Vec::new();
        for row in guard.rows.iter().filter(|row| row.selected) {
            let path = root.join(&row.file);
            if !possible.contains(&path) {
                possible.push(path);
            }
        }
        match dispatch(&mut self.session, &serde_json::json!({"proposal":guard.proposal,"ids":ids})) {
            Ok(value) => {
                // Same-process engine result, strict shape rather than lossy path roundtrip.
                // If a future incompatible adapter has already committed but returns a malformed
                // result, conservatively hold every reviewed affected candidate before any paint.
                let checked = (|| {
                    let count = value["applied"].as_u64().and_then(|n| usize::try_from(n).ok())?;
                    let files: Vec<String> = value["files"].as_array()?.iter().map(|file| file.as_str().map(str::to_owned)).collect::<Option<_>>()?;
                    let paths: Vec<_> = files.iter().map(|file| root.join(file)).collect();
                    if count == 0 && paths.is_empty() && value.get("undo").is_none() {
                        return Some((count, files, paths, String::new()));
                    }
                    if count == 0
                        || paths.is_empty()
                        || count > ids.len()
                        || paths
                            .iter()
                            .any(|path| !possible.contains(path) || !self.session.documents().iter().any(|doc| &doc.path == path && doc.dirty))
                    {
                        return None;
                    }
                    let distinct: std::collections::HashSet<_> = paths.iter().collect();
                    if distinct.len() != paths.len() {
                        return None;
                    }
                    let undo = value["undo"].as_str()?.to_owned();
                    if undo.is_empty() {
                        return None;
                    }
                    Some((count, files, paths, undo))
                })();
                let Some((count, files, paths, undo)) = checked else {
                    self.hold_agent_changes(&possible);
                    for path in possible {
                        self.reset_editor_after_disk_change(ctx, path);
                    }
                    self.review_runtime.abandon();
                    self.review.invalidate();
                    self.notify_error(i18n::t("AI edit result is unavailable. Review the unsaved buffers; automatic Save is paused."));
                    return;
                };
                if count == 0 {
                    self.notify(i18n::t("The selected AI changes leave the source unchanged."));
                    return;
                }
                let prior_excluded = self.hold_agent_changes(&paths);
                for path in paths {
                    self.reset_editor_after_disk_change(ctx, path);
                }
                self.review_runtime.abandon();
                self.review.invalidate();
                self.agent_undo_view = Some(AgentUndoView { token: undo.clone(), view: undo_view, prior_excluded });
                session.stage = AgentStage::Applied { files, count, undo, undo_view };
                self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
            }
            Err(error) => {
                session.stage = AgentStage::Error(request_error(error));
                self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
            }
        }
    }

    pub(crate) fn undo_agent_result_with(
        &mut self,
        ctx: &egui::Context,
        session: AgentSession,
        dispatch: impl FnOnce(&mut Session, &serde_json::Value) -> pho_typeset_engine::Result<serde_json::Value>,
    ) {
        if self.block_unsaved_feedback() {
            return;
        }
        let AgentStage::Applied { undo, undo_view, .. } = &session.stage else { return };
        if self.review_acceptance.is_some()
            || self.agent_undo_view.as_ref().is_none_or(|current| current.token != *undo || current.view != *undo_view)
        {
            self.notify_error(i18n::t("The AI changes can no longer be undone."));
            return;
        }
        let Some(current) = self.agent_undo_view.take() else { return };
        match dispatch(&mut self.session, &serde_json::json!({"agentReceipt":current.token})) {
            Ok(_) => {
                self.restore_agent_exclusions_after_undo(&current.prior_excluded);
                for (path, _) in current.prior_excluded {
                    self.reset_editor_after_disk_change(ctx, path);
                }
                self.review_runtime.abandon();
                self.review.invalidate();
                self.notify(i18n::t("Undid the AI changes."));
            }
            Err(error) => self.notify_error(request_error(error)),
        }
    }

    pub(crate) fn begin_rewrite(&mut self, action: String, path: PathBuf, start: usize, end: usize) {
        if self.session.active_document().map(|document| &document.path) != Some(&path) {
            self.notify_error(i18n::t("The active file changed; select the text again"));
            return;
        }
        let Some(send_view) = new_preview_view() else {
            let _ = self.session.execute("editor.rewrite.cancel", &serde_json::json!({}));
            self.rewrite = None;
            self.notify_error(i18n::t("The AI request changed or is unavailable. Preview it again."));
            return;
        };
        match self.session.execute("editor.rewrite.preview", &serde_json::json!({ "start": start, "end": end, "action": action })) {
            Ok(value) => {
                let original = value["original"].as_str().unwrap_or("").to_string();
                let content = value["preview"].as_str().unwrap_or("").to_string();
                let provider = value["provider"].as_str().unwrap_or("the configured provider").to_string();
                let model = value["model"].as_str().unwrap_or("").to_string();
                self.rewrite = Some(RewriteSession {
                    feedback_scope: self.review_scope().ok(),
                    path,
                    start,
                    end,
                    original,
                    action,
                    provider,
                    model,
                    grant: value["grant"].as_str().unwrap_or("").to_owned(),
                    credential: value["credential"].as_str().unwrap_or("").to_owned(),
                    send_view,
                    stage: RewriteStage::Preview(content),
                });
                self.rewrite_focus = true;
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn poll_rewrite(&mut self) {
        let Some(session) = self.rewrite.clone() else { return };
        if !matches!(session.stage, RewriteStage::Running) {
            return;
        }
        match self.session.execute("editor.rewrite.poll", &serde_json::json!({})) {
            Ok(value) if value["running"] == true => {}
            Ok(value) if value["text"].is_string() => {
                let text = value["text"].as_str().unwrap_or("").to_string();
                match self.session.execute(
                    "editor.rewrite.check",
                    &serde_json::json!({ "start": session.start, "end": session.end, "original": session.original, "replacement": text, "action": session.action }),
                ) {
                    Ok(check) => {
                        let violations = check["violations"].as_array().map(|values| values.iter().filter_map(|value| value.as_str().map(str::to_string)).collect()).unwrap_or_default();
                        if let Some(current) = self.rewrite.as_mut() { current.stage = RewriteStage::Result { text, violations }; }
                    }
                    Err(error) => { if let Some(current) = self.rewrite.as_mut() { current.stage = RewriteStage::Error(request_error(error)); } }
                }
            }
            Ok(value) => {
                if let Some(current) = self.rewrite.as_mut() {
                    current.stage = RewriteStage::Error(value["error"].as_str().unwrap_or("the rewrite request failed").to_string());
                }
            }
            Err(error) => {
                if let Some(current) = self.rewrite.as_mut() {
                    current.stage = RewriteStage::Error(request_error(error));
                }
            }
        }
    }

    pub(crate) fn show_rewrite(&mut self, ctx: &egui::Context) {
        self.poll_rewrite();
        let Some(session) = self.rewrite.clone() else { return };
        if matches!(session.stage, RewriteStage::Running) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(dialogs::AppDialog::Rewrite { session: shown, .. }) = self.dialogs.get_mut::<dialogs::AppDialog>() {
            *shown = session.clone();
        }
        if self.host_has_dialog(dialogs::REWRITE) {
            return;
        }
        self.dialogs.open(dialogs::AppDialog::Rewrite { session, focus: self.rewrite_focus });
    }

    pub(crate) fn explain_diagnostic(&mut self, index: usize) {
        let before = self.session.active_index();
        match self.session.execute("diagnostic.explain", &serde_json::json!({ "index": index })) {
            Ok(value) => {
                // The command can open the problem's file. An explicit Go To line already chosen
                // by the caller must keep its target.
                if self.session.active_index() != before && self.editor_goto.is_none() {
                    self.activate_document();
                }
                match serde_json::from_value::<DiagnosticHelp>(value) {
                    Ok(mut help) => {
                        help.index = index;
                        let _ = self.session.execute("diagnostic.ai.cancel", &serde_json::json!({}));
                        self.diagnostic_help = Some(help);
                        self.diagnostic_focus = true;
                        self.diagnostic_ai = AiState::Idle;
                    }
                    Err(error) => self.notify_error(i18n::tf("Could not read the explanation: {error}", &[("error", &error.to_string())])),
                }
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn show_diagnostic_help(&mut self, ctx: &egui::Context) {
        let Some(help) = self.diagnostic_help.clone() else { return };
        self.poll_diagnostic_ai(ctx);
        if let Some(dialogs::AppDialog::Diagnostic { ai, .. }) = self.dialogs.get_mut::<dialogs::AppDialog>() {
            *ai = self.diagnostic_ai.clone();
        }
        if self.host_has_dialog(dialogs::DIAGNOSTIC) {
            return;
        }
        self.dialogs.open(dialogs::AppDialog::Diagnostic { help, ai: self.diagnostic_ai.clone(), focus: self.diagnostic_focus });
    }

    pub(crate) fn poll_diagnostic_ai(&mut self, ctx: &egui::Context) {
        if !matches!(self.diagnostic_ai, AiState::Running) {
            return;
        }
        match self.session.execute("diagnostic.ai.poll", &serde_json::json!({})) {
            Ok(value) if value["running"] == true => ctx.request_repaint_after(Duration::from_millis(100)),
            Ok(value) if value["text"].is_string() => self.diagnostic_ai = AiState::Result(value["text"].as_str().unwrap_or("").to_string()),
            Ok(value) => self.diagnostic_ai = AiState::Error(value["error"].as_str().unwrap_or("the AI request failed").to_string()),
            Err(error) => self.diagnostic_ai = AiState::Error(request_error(error)),
        }
    }

    pub(crate) fn apply_diagnostic_fix(&mut self, ctx: &egui::Context, help: &DiagnosticHelp) {
        let Some(fix) = &help.suggestion else { return };
        let Some((path, editor)) = self.editor_id.clone() else {
            self.notify_error(i18n::t("Open the source file before applying a suggestion"));
            return;
        };
        if path != help.path {
            self.notify_error(i18n::t("The active file changed; open the problem again"));
            return;
        }
        let Some(document) = self.session.active_document().filter(|document| document.path == path) else {
            self.notify_error(i18n::t("The source file is no longer active"));
            return;
        };
        let mut state = egui::text_edit::TextEditState::load(ctx, editor).unwrap_or_default();
        let selection = state.cursor.char_range().unwrap_or_else(|| egui::text::CCursorRange::one(egui::text::CCursor::new(0)));
        let mut undo = state.undoer();
        undo.add_undo(&(selection, document.text.clone()));
        state.set_undoer(undo);
        match self.session.execute("editor.replace", &serde_json::json!({ "query": fix.before, "start": fix.start, "replacement": fix.after })) {
            Ok(result) => {
                if let Some(cursor) = result["cursor"].as_u64().and_then(|cursor| usize::try_from(cursor).ok()) {
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(cursor))));
                    state.store(ctx, editor);
                }
                ctx.memory_mut(|memory| memory.request_focus(editor));
                self.diagnostic_help = None;
                self.notify(i18n::t("Applied the suggestion. Compile again to confirm."));
                ctx.request_repaint();
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn apply_rewrite(&mut self, ctx: &egui::Context, session: &RewriteSession, text: &str) {
        let Some((path, editor)) = self.editor_id.clone() else {
            self.notify_error(i18n::t("Open the source file before applying a rewrite"));
            return;
        };
        if path != session.path {
            self.notify_error(i18n::t("The active file changed; select the text again"));
            return;
        }
        let Some(document) = self.session.active_document().filter(|document| document.path == path) else {
            self.notify_error(i18n::t("The source file is no longer active"));
            return;
        };
        let mut state = egui::text_edit::TextEditState::load(ctx, editor).unwrap_or_default();
        let selected = egui::text::CCursorRange::two(egui::text::CCursor::new(session.start), egui::text::CCursor::new(session.end));
        let mut undo = state.undoer();
        undo.add_undo(&(selected, document.text.clone()));
        state.set_undoer(undo);
        match self.session.execute(
            "editor.rewrite.apply",
            &serde_json::json!({
                "path": session.path.to_string_lossy(),
                "start": session.start,
                "end": session.end,
                "original": session.original,
                "replacement": text,
            }),
        ) {
            Ok(result) => {
                if let Some(cursor) = result["cursor"].as_u64().and_then(|cursor| usize::try_from(cursor).ok()) {
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(cursor))));
                    state.store(ctx, editor);
                }
                ctx.memory_mut(|memory| memory.request_focus(editor));
                self.rewrite = None;
                self.selection = None;
                self.notify(i18n::t("Applied the rewrite. Compile again to confirm."));
                ctx.request_repaint();
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }
}
