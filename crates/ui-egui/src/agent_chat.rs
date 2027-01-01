//! A local writing-assistant transcript and composer for the existing A5
//! agent. The canonical modal owns preview/Send/poll/review/apply/Undo.
//! Nothing in this pane is a transport or source-edit grant.
use super::*;
use std::collections::{BTreeSet, VecDeque};

const MAX_TURNS: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChatResponse {
    Waiting,
    Summary { text: String, edits: usize },
    Failed,
    Canceled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChatTurn {
    id: NonZeroU64,
    prompt: String,
    files: Vec<String>,
    response: ChatResponse,
}

#[derive(Default)]
pub(crate) struct AgentChat {
    pub(crate) prompt: String,
    pub(crate) selected: BTreeSet<String>,
    turns: VecDeque<ChatTurn>,
    pending: Option<NonZeroU64>,
    // TextEdit temporarily stores the IME preedit in the draft. The composer
    // may preview only after the composition has settled.
    composing: bool,
    // Retained only while the canonical chat dialog owns Back/Cancel.
    dialog_owner: Option<NonZeroU64>,
}

impl AgentChat {
    pub(crate) fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn owns(&self, origin: Option<NonZeroU64>) -> bool {
        self.pending == origin && self.dialog_owner == origin
    }

    pub(crate) fn completed(&self, id: NonZeroU64) -> bool {
        self.dialog_owner == Some(id) && self.turns.iter().any(|turn| turn.id == id && turn.response != ChatResponse::Waiting)
    }

    fn begin(&mut self, id: NonZeroU64) -> bool {
        if self.pending.is_some() || self.turns.iter().any(|turn| turn.id == id) {
            return false;
        }
        self.pending = Some(id);
        self.dialog_owner = Some(id);
        true
    }

    /// Called only after the canonical Send command accepted its exact grant.
    pub(crate) fn sent(&mut self, session: &AgentSession) {
        let Some(id) = session.chat_turn.filter(|id| self.pending == Some(*id)) else { return };
        if self.turns.iter().any(|turn| turn.id == id) {
            return;
        }
        let files: Vec<_> = session.files.iter().filter(|file| file.selected).map(|file| file.relative.clone()).collect();
        // The canonical engine bounds/accepts this prompt and these paths.
        self.prompt.clear();
        self.selected = files.iter().cloned().collect();
        if self.turns.len() == MAX_TURNS {
            self.turns.pop_front();
        }
        self.turns.push_back(ChatTurn { id, prompt: session.prompt.trim().to_owned(), files, response: ChatResponse::Waiting });
    }

    /// A validated canonical result is the only source of assistant text.
    pub(crate) fn result(&mut self, origin: Option<NonZeroU64>, summary: &str, edits: usize) {
        self.finish(origin, ChatResponse::Summary { text: summary.chars().take(500).collect(), edits });
    }

    pub(crate) fn failed(&mut self, origin: Option<NonZeroU64>) {
        self.finish(origin, ChatResponse::Failed);
    }

    fn finish(&mut self, origin: Option<NonZeroU64>, response: ChatResponse) {
        let Some(id) = origin.filter(|id| self.pending == Some(*id)) else { return };
        if let Some(turn) = self.turns.iter_mut().find(|turn| turn.id == id && turn.response == ChatResponse::Waiting) {
            turn.response = response;
        }
        self.pending = None;
    }

    /// Closing a real canonical request revokes its receipt/job; a preview
    /// canceled before Send never creates a conversation turn.
    pub(crate) fn cancel_pending(&mut self) -> bool {
        self.dialog_owner = None;
        let Some(id) = self.pending else { return false };
        self.finish(Some(id), ChatResponse::Canceled);
        true
    }
}

impl PhoTypesetApp {
    pub(crate) fn reset_ai_chat(&mut self) {
        let id = pho_ui::dialog::dialog_id(dialogs::AI_AGENT);
        let chat_dialog = matches!(self.dialogs.get_mut_by_id::<dialogs::AppDialog>(id),
            Some(dialogs::AppDialog::AiAgent {session, ..}) if session.chat_turn.is_some());
        if chat_dialog {
            self.dialogs.close_by_id(id);
        }
        if chat_dialog || self.ai_chat.has_pending() {
            let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
            self.agent_result_guard = None;
            self.agent_undo_view = None;
        }
        self.ai_chat = AgentChat::default();
    }

    fn chat_files(&self) -> Vec<String> {
        self.session
            .project()
            .map(|project| project.files().iter().filter(|file| file.kind == FileKind::Tex).map(|file| file.relative.clone()).collect())
            .unwrap_or_default()
    }

    pub(crate) fn begin_ai_chat_preview(&mut self) {
        if self.ai_chat.composing || self.block_unsaved_feedback() || self.ai_chat.has_pending() || self.host_has_dialog(dialogs::AI_AGENT) {
            return;
        }
        if self.review_acceptance.is_some() {
            self.notify_error(i18n::t("Resolve the pending review decision first."));
            return;
        }
        let allowed = self.chat_files();
        let (max_files, max_prompt) = self.session.ai_agent_limits();
        let prompt = self.ai_chat.prompt.trim().to_owned();
        if prompt.is_empty()
            || prompt.chars().count() > max_prompt
            || self.ai_chat.selected.is_empty()
            || self.ai_chat.selected.len() > max_files
            || !self.ai_chat.selected.iter().all(|path| allowed.contains(path))
        {
            self.notify_error(i18n::t("Choose LaTeX context files and enter a valid instruction."));
            return;
        }
        let Some(id) = crate::ai_flow::new_preview_view() else {
            self.notify_error(i18n::t("The AI request changed or is unavailable. Preview it again."));
            return;
        };
        if !self.ai_chat.begin(id) {
            return;
        }
        // Reuse the one existing canonical A5 session/preview. No Send here.
        let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
        self.agent_result_guard = None;
        self.agent_undo_view = None;
        let files = allowed.into_iter().map(|relative| AgentFileChoice { selected: self.ai_chat.selected.contains(&relative), relative }).collect();
        let session = AgentSession { chat_turn: Some(id), feedback_scope: self.review_scope().ok(), prompt, files, stage: AgentStage::Compose };
        self.preview_agent_session(session);
    }

    pub(crate) fn can_clear_ai_history(&self) -> bool {
        !self.ai_chat.has_pending() && !self.ai_chat.turns.is_empty()
    }

    pub(crate) fn clear_ai_history(&mut self) {
        if self.can_clear_ai_history() {
            self.ai_chat.turns.clear();
        }
    }

    pub(crate) fn show_ai_chat(&mut self, ui: &mut egui::Ui) {
        let allowed = self.chat_files();
        self.ai_chat.selected.retain(|path| allowed.contains(path));
        // The composer takes its natural space from the bottom. History scrolls
        // independently in the remaining space, even with a long transcript.
        egui::Panel::bottom("ai-chat-composer")
            .default_size(200.0)
            .show_separator_line(false)
            .frame(components::card_frame(ui))
            .show(ui, |ui| self.show_ai_chat_composer(ui, &allowed));
        self.show_ai_chat_history(ui);
    }

    fn show_ai_chat_history(&self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new(i18n::t("Local chat history only. Each request is independent; earlier turns are not sent.")).small().weak());
        let remaining = ui.available_height().max(0.0);
        egui::ScrollArea::vertical().id_salt("ai-chat-history").max_height(remaining).auto_shrink([false, false]).stick_to_bottom(true).show(
            ui,
            |ui| {
                if self.ai_chat.turns.is_empty() {
                    ui.add_space((remaining - 160.0).max(0.0) * 0.35);
                    components::empty_state(
                        ui,
                        icons::AI_AGENT,
                        i18n::t("AI Agent"),
                        i18n::t("Ask for writing feedback or propose changes to selected LaTeX sources."),
                        None,
                    );
                }
                for turn in &self.ai_chat.turns {
                    components::card(ui, |ui| {
                        ui.label(crate::fonts::semibold(i18n::t("You")).strong());
                        ui.add(egui::Label::new(turn.prompt.as_str()).selectable(true).wrap());
                        ui.label(egui::RichText::new(turn.files.join(", ")).small().weak());
                        theme::rule(ui);
                        ui.label(crate::fonts::semibold(i18n::t("AI Agent")).strong());
                        match &turn.response {
                            ChatResponse::Waiting => {
                                ui.label(i18n::t("Waiting for the provider…"));
                            }
                            ChatResponse::Summary { text, edits } => {
                                ui.add(egui::Label::new(text.as_str()).selectable(true).wrap());
                                if *edits > 0 {
                                    ui.label(
                                        egui::RichText::new(i18n::tf(
                                            "{count} proposed edits; review in the AI dialog.",
                                            &[("count", &edits.to_string())],
                                        ))
                                        .small()
                                        .weak(),
                                    );
                                }
                            }
                            ChatResponse::Failed => {
                                ui.label(i18n::t("Request failed. Preview again to retry."));
                            }
                            ChatResponse::Canceled => {
                                ui.label(i18n::t("Request canceled."));
                            }
                        }
                    });
                }
            },
        );
    }

    fn show_ai_chat_composer(&mut self, ui: &mut egui::Ui, allowed: &[String]) {
        let (max_files, max_prompt) = self.session.ai_agent_limits();
        let pending = self.ai_chat.has_pending();
        let was_composing = self.ai_chat.composing;
        let composing = ui
            .add_enabled_ui(!pending, |ui| {
                // Keep a growing request inside a bounded field; never displace history.
                egui::ScrollArea::vertical()
                    .id_salt("ai-chat-instruction")
                    .max_height(88.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let input = components::prose_multiline_field(
                            ui,
                            i18n::t("Instruction"),
                            &mut self.ai_chat.prompt,
                            i18n::t("Ask for writing feedback or describe a change"),
                            3,
                        );
                        egui::TextEdit::load_state(ui.ctx(), input.id).is_some_and(|state| state.preedit().is_some())
                    })
                    .inner
            })
            .inner;
        self.ai_chat.composing = composing;
        // Also suppress activation in the transition frame: a click might
        // move focus away before TextEdit reports the end of composition.
        if was_composing != composing {
            ui.ctx().request_repaint();
        }
        let chars = self.ai_chat.prompt.trim().chars().count();
        let ready = chars > 0
            && chars <= max_prompt
            && !self.ai_chat.selected.is_empty()
            && !pending
            && !composing
            && !was_composing
            && !self.host_has_dialog(dialogs::AI_AGENT);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(i18n::tf(
                    "{count}/{max} files selected",
                    &[("count", &self.ai_chat.selected.len().to_string()), ("max", &max_files.to_string())],
                ))
                .small()
                .weak(),
            );
            ui.label(
                egui::RichText::new(i18n::tf("{count}/{max} characters", &[("count", &chars.to_string()), ("max", &max_prompt.to_string())]))
                    .small()
                    .weak(),
            );
        });
        ui.label(egui::RichText::new(i18n::t("Nothing is sent or applied until you approve the request and proposed edits.")).small().weak());
        let (provider, model) = self.session.ai_provider_descriptor();
        let configured = i18n::tf("Provider: {provider} ({model})", &[("provider", provider), ("model", model)]);
        let model_chars = ((ui.available_width() - 84.0) / 7.5).floor().clamp(3.0, 16.0) as usize;
        let model_label = model.chars().take(model_chars).collect::<String>();
        let model_label = if model_label.chars().count() < model.chars().count() { format!("{model_label}…") } else { model_label };
        let mut settings = false;
        let mut preview = false;
        let popup_width = ui.available_width().clamp(168.0, 280.0);
        ui.horizontal(|ui| {
            let attachment = icons::icon_button_enabled(ui, icons::PLUS, i18n::t("LaTeX context files"), !pending);
            if !pending {
                components::menu_for(&attachment).width(popup_width).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    self.show_ai_chat_file_picker(ui, allowed, max_files);
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                preview = components::compact_painted_action(
                    ui,
                    i18n::t("Preview request"),
                    "",
                    i18n::t("Preview request"),
                    components::Kind::Primary,
                    Some(icons::AI_PREVIEW),
                    ready,
                )
                .clicked();
                settings = components::compact_painted_action(
                    ui,
                    i18n::t("AI Connection settings"),
                    &model_label,
                    &configured,
                    components::Kind::Ghost,
                    Some(icons::SETTINGS),
                    !pending,
                )
                .clicked();
            });
        });
        if settings {
            self.open_settings(ui.ctx(), dialogs::SettingsTab::Ai);
        }
        if preview {
            self.begin_ai_chat_preview();
        }
    }

    fn show_ai_chat_file_picker(&mut self, ui: &mut egui::Ui, allowed: &[String], max_files: usize) {
        components::section_title(ui, i18n::t("LaTeX context files"));
        if allowed.is_empty() {
            ui.label(i18n::t("No checked LaTeX source files in this project."));
        }
        let active = self.session.active_document().map(|doc| doc.relative.clone()).filter(|path| allowed.contains(path));
        if let Some(path) = active {
            let can_add = !self.ai_chat.selected.contains(&path) && self.ai_chat.selected.len() < max_files;
            if ui.add_enabled_ui(can_add, |ui| components::button(ui, i18n::t("Use active file"), components::Kind::Ghost).clicked()).inner {
                self.ai_chat.selected.insert(path);
            }
        }
        egui::ScrollArea::vertical().id_salt("ai-chat-files").max_height(160.0).show(ui, |ui| {
            for path in allowed {
                let mut selected = self.ai_chat.selected.contains(path);
                let enabled = selected || self.ai_chat.selected.len() < max_files;
                ui.add_enabled_ui(enabled, |ui| components::checkbox(ui, path, &mut selected));
                if selected {
                    self.ai_chat.selected.insert(path.clone());
                } else {
                    self.ai_chat.selected.remove(path);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::App as _;
    use serde_json::json;

    fn fixture() -> (tempfile::TempDir, PhoTypesetApp) {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "Original writing.\n").unwrap();
        std::fs::write(root.path().join("method.tex"), "Selected method.\n").unwrap();
        std::fs::write(root.path().join("notes.typ"), "Typst private fixture.\n").unwrap();
        std::fs::write(root.path().join("refs.bib"), "@misc{private,title={Bib fixture}}\n").unwrap();
        std::fs::write(root.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        let mut app = PhoTypesetApp::empty();
        app.autosave = false;
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        // A synthetic compatible provider, never sent to its endpoint.
        app.session.configure_ai("compatible", "synthetic-model", "http://localhost:11434/v1").unwrap();
        app.toast = None;
        (root, app)
    }

    fn canonical(app: &mut PhoTypesetApp) -> AgentSession {
        let Some(dialogs::AppDialog::AiAgent { session, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else {
            panic!("canonical agent dialog missing")
        };
        session.clone()
    }

    fn choose(app: &mut PhoTypesetApp, prompt: &str, path: &str) {
        app.ai_chat.prompt = prompt.into();
        app.ai_chat.selected = [path.to_owned()].into_iter().collect();
        app.begin_ai_chat_preview();
    }

    #[test]
    fn ai_chat_actual_preview_only_selected_tex_and_stale_send_no_history_or_transport() {
        let (root, mut app) = fixture();
        assert_eq!(app.session.ai_provider_descriptor(), ("OpenAI-compatible endpoint", "synthetic-model"));
        assert_eq!(app.chat_files(), ["main.tex", "method.tex"]);
        assert!(app.ai_chat.selected.is_empty());
        choose(&mut app, "Review writing feedback", "method.tex");
        let preview = canonical(&mut app);
        let AgentStage::Preview { content, .. } = &preview.stage else { panic!("real canonical preview") };
        assert!(content.contains("Selected method.") && content.contains("Review writing feedback"));
        assert!(!content.contains("Original writing.") && !content.contains("Typst private fixture.") && !content.contains("Bib fixture"));
        assert!(app.ai_chat.has_pending() && app.ai_chat.turns.is_empty());
        // Canonical source receipt changes: real Send must fail before any provider call.
        std::fs::write(root.path().join("method.tex"), "Changed before Send.\n").unwrap();
        let ctx = crate::fonts::test_context();
        app.apply_dialog(
            &ctx,
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(dialogs::AgentAction::Send(preview.clone()))),
            None,
        );
        assert!(matches!(canonical(&mut app).stage, AgentStage::Error(_)));
        assert!(app.ai_chat.turns.is_empty());
        let origin = preview.chat_turn;
        app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(dialogs::AgentAction::Cancel(origin))), None);
        assert!(!app.ai_chat.has_pending() && app.ai_chat.turns.is_empty());
        assert_eq!(app.ai_chat.prompt, "Review writing feedback");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Original writing.\n");
        assert_eq!(std::fs::read_to_string(root.path().join("method.tex")).unwrap(), "Changed before Send.\n");
    }

    #[test]
    fn ai_chat_canonical_dispatch_records_actual_summary_and_uses_existing_review_apply_undo() {
        let (root, mut app) = fixture();
        let ctx = crate::fonts::test_context();
        choose(&mut app, "Tighten this sentence", "main.tex");
        let preview = canonical(&mut app);
        let origin = preview.chat_turn.unwrap();
        let grant = match &preview.stage {
            AgentStage::Preview { grant, .. } => grant.clone(),
            _ => panic!("preview"),
        };
        let mut sent = 0;
        app.send_agent_session_with(preview.clone(), |_, params| {
            sent += 1;
            assert_eq!(params, &json!({"prompt":"Tighten this sentence","files":["main.tex"],"grant":grant}));
            Ok(json!({"running":true})) // synthetic accepted boundary, no provider
        });
        assert_eq!(sent, 1);
        assert_eq!(app.ai_chat.turns.len(), 1);
        assert_eq!(app.ai_chat.turns[0].response, ChatResponse::Waiting);
        assert!(app.ai_chat.prompt.is_empty());
        app.show_left = false; // Canonical modal/poll owns the run, not panel visibility.
        app.poll_ai_agent_with(&ctx, |_| Ok(json!({"running":true})));
        assert_eq!(app.ai_chat.turns[0].response, ChatResponse::Waiting);
        let synthetic = json!({"summary":"Synthetic validated writing feedback.","proposal":"synthetic-proposal","edits":[{"id":0,"file":"main.tex","old":"Original writing.\n","new":"Clearer writing.\n","reason":"Concise wording","diff":"-Original writing.\n+Clearer writing.\n"}]});
        app.poll_ai_agent_with(&ctx, |_| Ok(synthetic));
        assert_eq!(app.ai_chat.turns[0].response, ChatResponse::Summary { text: "Synthetic validated writing feedback.".into(), edits: 1 });
        assert!(!app.ai_chat.has_pending());
        assert!(app.agent_result_guard.is_some());
        let result = canonical(&mut app);
        assert!(matches!(result.stage, AgentStage::Result { .. }));
        assert_eq!(app.session.active_document().unwrap().text, "Original writing.\n");
        let path = root.path().join("main.tex");
        let mut applied = 0;
        app.apply_agent_result_with(&ctx, result, vec![0], |engine, params| {
            applied += 1;
            assert_eq!(params, &json!({"proposal":"synthetic-proposal","ids":[0]}));
            engine.apply_transaction(vec![pho_typeset_engine::BufferEdit {
                path: path.clone(),
                before: "Original writing.\n".into(),
                after: "Clearer writing.\n".into(),
            }])?;
            Ok(json!({"applied":1,"files":["main.tex"],"paths":[path],"undo":"synthetic-undo"}))
        });
        assert_eq!(applied, 1);
        assert_eq!(app.session.active_document().unwrap().text, "Clearer writing.\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "Original writing.\n");
        let applied = canonical(&mut app);
        app.undo_agent_result_with(&ctx, applied, |engine, params| {
            assert_eq!(params, &json!({"agentReceipt":"synthetic-undo"}));
            let restored = engine.undo_last_transaction()?;
            engine.active_document_mut().unwrap().dirty = false;
            Ok(json!({"restored":restored}))
        });
        assert_eq!(app.session.active_document().unwrap().text, "Original writing.\n");
        assert_eq!(app.ai_chat.turns.len(), 1);
        assert_eq!(app.ai_chat.turns[0].id, origin);
        // Old cloned Send after completion is disowned even at the UI boundary.
        app.send_agent_session_with(preview, |_, _| panic!("stale chat origin dispatched"));
        assert_eq!(app.ai_chat.turns.len(), 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "Original writing.\n");
    }

    #[test]
    fn ai_chat_cancel_late_result_project_lifecycle_and_bounded_local_history() {
        let (root, mut app) = fixture();
        let ctx = crate::fonts::test_context();
        choose(&mut app, "Synthetic request", "main.tex");
        let preview = canonical(&mut app);
        let origin = preview.chat_turn;
        app.send_agent_session_with(preview.clone(), |_, _| Ok(json!({"running":true})));
        app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(dialogs::AgentAction::Cancel(origin))), None);
        assert_eq!(app.ai_chat.turns[0].response, ChatResponse::Canceled);
        app.poll_ai_agent_with(&ctx, |_| panic!("canceled late job polled"));
        app.ai_chat.result(origin, "Late reply", 0);
        assert_eq!(app.ai_chat.turns[0].response, ChatResponse::Canceled);
        app.enter_dashboard(); // project remains open
        assert_eq!(app.ai_chat.turns.len(), 1);
        app.return_to_editor();
        assert_eq!(app.ai_chat.turns.len(), 1);
        let missing = root.path().join("missing-project");
        assert!(!app.open_project(missing, None, false));
        assert_eq!(app.ai_chat.turns.len(), 1);
        let replacement = tempfile::tempdir().unwrap();
        std::fs::write(replacement.path().join("main.tex"), "New synthetic project.\n").unwrap();
        assert!(app.open_project(replacement.path().into(), None, false));
        assert!(app.ai_chat.turns.is_empty() && app.ai_chat.prompt.is_empty() && app.ai_chat.selected.is_empty());
        app.send_agent_session_with(preview, |_, _| panic!("previous project chat dispatched"));
        assert!(app.ai_chat.turns.is_empty());
        // Local transcript retention is bounded independent of provider.
        let mut state = AgentChat::default();
        for index in 1..=MAX_TURNS + 1 {
            let id = NonZeroU64::new(index as u64).unwrap();
            assert!(state.begin(id));
            let session = AgentSession {
                chat_turn: Some(id),
                feedback_scope: None,
                prompt: format!("Turn {index}"),
                files: vec![AgentFileChoice { relative: "main.tex".into(), selected: true }],
                stage: AgentStage::Compose,
            };
            state.sent(&session);
            state.result(Some(id), "Synthetic fixture", 0);
        }
        assert_eq!(state.turns.len(), MAX_TURNS);
        assert_eq!(state.turns.front().unwrap().id.get(), 2);
    }

    #[test]
    fn ai_chat_independent_next_preview_does_not_send_history_and_last_close_clears() {
        let (_root, mut app) = fixture();
        let ctx = crate::fonts::test_context();
        choose(&mut app, "First independent instruction", "main.tex");
        let first = canonical(&mut app);
        app.send_agent_session_with(first, |_, _| Ok(json!({"running":true})));
        app.poll_ai_agent_with(&ctx, |_| Ok(json!({"summary":"Synthetic previous reply", "edits":[]})));
        assert_eq!(app.ai_chat.turns.len(), 1);
        assert!(app.dialogs.cancel_by_id(&ctx, pho_ui::dialog::dialog_id(dialogs::AI_AGENT)));
        ctx.run_ui(egui::RawInput::default(), |ui| app.show_dialogs(ui)).textures_delta.clear();
        choose(&mut app, "Second independent instruction", "method.tex");
        let next = canonical(&mut app);
        let AgentStage::Preview { content, .. } = &next.stage else { panic!("next preview") };
        assert!(content.contains("Second independent instruction") && content.contains("Selected method."));
        assert!(
            !content.contains("First independent instruction")
                && !content.contains("Synthetic previous reply")
                && !content.contains("Original writing.")
        );
        assert_eq!(app.ai_chat.turns.len(), 1);
        app.close_project_tab(&ctx, 0);
        assert!(app.ai_chat.turns.is_empty() && !app.ai_chat.has_pending() && app.ai_chat.prompt.is_empty() && app.ai_chat.selected.is_empty());
        // Lifecycle close is queued for the next actual dialog host pass.
        ctx.run_ui(egui::RawInput::default(), |ui| app.show_dialogs(ui)).textures_delta.clear();
        assert!(!app.host_has_dialog(dialogs::AI_AGENT));
        app.send_agent_session_with(next, |_, _| panic!("closed project chat dispatched"));
    }

    #[test]
    fn native_ai_chat_rail_composer_enter_and_explicit_preview() {
        let (_root, mut app) = fixture();
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut step = |app: &mut PhoTypesetApp, events| {
            crate::fonts::pho_input(&ctx);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0))),
                    ..Default::default()
                },
                |ui| app.ui(ui, &mut frame),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let node = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
            tree.nodes
                .iter()
                .find_map(|(id, node)| (node.role() == role && node.label() == Some(label)).then_some(*id))
                .unwrap_or_else(|| panic!("missing {label}: {:?}", tree.nodes.iter().filter_map(|(_, node)| node.label()).collect::<Vec<_>>()))
        };
        let act = |id, action| {
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action,
                target_node: id,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        let tree = step(&mut app, vec![]);
        let tab = node(&tree, egui::Role::Tab, i18n::t("AI Agent"));
        step(&mut app, act(tab, egui::accesskit::Action::Click));
        assert!(app.show_left && app.side_tab == SideTab::AiAgent);
        let tree = step(&mut app, vec![]);
        let attachment = node(&tree, egui::Role::Button, i18n::t("LaTeX context files"));
        step(&mut app, act(attachment, egui::accesskit::Action::Click));
        let tree = step(&mut app, vec![]);
        let active = node(&tree, egui::Role::Button, i18n::t("Use active file"));
        step(&mut app, act(active, egui::accesskit::Action::Click));
        assert_eq!(app.ai_chat.selected, ["main.tex".to_owned()].into_iter().collect());
        let tree = step(&mut app, vec![]);
        let attachment = node(&tree, egui::Role::Button, i18n::t("LaTeX context files"));
        step(&mut app, act(attachment, egui::accesskit::Action::Click));
        let tree = step(&mut app, vec![]);
        let input = node(&tree, egui::Role::MultilineTextInput, i18n::t("Instruction"));
        step(&mut app, act(input, egui::accesskit::Action::Focus));
        step(&mut app, vec![egui::Event::Text("Viết rõ hơn".into())]);
        step(
            &mut app,
            vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert_eq!(app.ai_chat.prompt, "Viết rõ hơn\n");
        assert!(!app.host_has_dialog(dialogs::AI_AGENT) && app.ai_chat.turns.is_empty());
        // These are synthetic egui IME events, not an OS IME test. Preedit is
        // visible in the widget but must never become a canonical request.
        let preedit = |text: &str| vec![egui::Event::Ime(egui::ImeEvent::Preedit { text: text.into(), active_range_chars: None })];
        let committed = "Viết rõ hơn\nphương pháp";
        step(&mut app, preedit("phuong phap"));
        assert_eq!(app.ai_chat.prompt, "Viết rõ hơn\nphuong phap");
        step(&mut app, vec![egui::Event::Ime(egui::ImeEvent::Commit("phương pháp".into()))]);
        assert_eq!(app.ai_chat.prompt, committed);
        step(&mut app, preedit(" chữ bị hủy"));
        step(&mut app, preedit(""));
        assert_eq!(app.ai_chat.prompt, committed);
        let tree = step(&mut app, preedit(" chưa xác nhận"));
        let preview = node(&tree, egui::Role::Button, i18n::t("Preview request"));
        step(&mut app, act(preview, egui::accesskit::Action::Click));
        assert!(
            !app.host_has_dialog(dialogs::AI_AGENT) && !app.ai_chat.has_pending() && app.ai_chat.turns.is_empty(),
            "preedit must not open a preview"
        );
        step(&mut app, preedit(""));
        assert_eq!(app.ai_chat.prompt, committed);
        let tree = step(&mut app, vec![]);
        let preview = node(&tree, egui::Role::Button, i18n::t("Preview request"));
        step(&mut app, act(preview, egui::accesskit::Action::Click));
        let session = canonical(&mut app);
        let AgentStage::Preview { content, .. } = &session.stage else { panic!("canonical preview") };
        assert_eq!(session.prompt, committed);
        let wire: serde_json::Value = serde_json::from_str(content).unwrap();
        let displayed = wire["body"]["messages"][1]["content"].as_str().unwrap();
        assert_eq!(displayed.matches(committed).count(), 1);
        assert!(!displayed.contains("chưa xác nhận") && !displayed.contains("chữ bị hủy"));
        assert!(app.ai_chat.has_pending() && app.ai_chat.turns.is_empty());
        assert!(app.dialogs.cancel_by_id(&ctx, pho_ui::dialog::dialog_id(dialogs::AI_AGENT)));
        step(&mut app, vec![]);
        assert_eq!(app.ai_chat.prompt, committed);
        assert!(!app.ai_chat.has_pending() && app.ai_chat.turns.is_empty());
        // An explicit modal Send is the sole transport boundary. Use a mock.
        app.begin_ai_chat_preview();
        let session = canonical(&mut app);
        let AgentStage::Preview { grant, .. } = &session.stage else { panic!("second canonical preview") };
        let grant = grant.clone();
        let mut sent = 0;
        app.send_agent_session_with(session, |_, params| {
            sent += 1;
            assert_eq!(params, &json!({"prompt":committed,"files":["main.tex"],"grant":grant}));
            Ok(json!({"running":true}))
        });
        assert_eq!(sent, 1);
        assert_eq!(app.ai_chat.turns[0].prompt, committed);
    }

    #[test]
    fn native_ai_chat_bottom_composer_remains_reachable_with_long_history_and_picker() {
        use egui_kittest::{Harness, kittest::Queryable as _};
        let step = |harness: &mut Harness<'_, PhoTypesetApp>| {
            for _ in 0..5 {
                crate::fonts::pho_input(&harness.ctx);
                harness.step();
            }
        };
        assert!(i18n::set_language("en"));
        for (width, height) in [(192.0, 480.0), (272.0, 768.0), (480.0, 768.0)] {
            let (_root, mut app) = fixture();
            app.side_tab = SideTab::AiAgent;
            app.show_left = true;
            app.pane_layout = PaneLayout::EditorOnly;
            app.workspace_panels[0] = width;
            app.workspace_panels_pending[0] = true;
            app.ai_chat.selected.insert("main.tex".into());
            app.ai_chat.prompt = "Check this writing".into();
            app.session.configure_ai("compatible", "very-long-synthetic-model-for-compact-layout", "http://localhost:11434/v1").unwrap();
            let mut frame = eframe::Frame::_new_kittest();
            let mut harness = Harness::builder()
                .with_context(crate::fonts::test_context())
                .with_size(egui::vec2(1366.0, height))
                .build_ui_state(move |ui, app: &mut PhoTypesetApp| app.ui(ui, &mut frame), app);
            step(&mut harness);
            let rect = |h: &Harness<'_, PhoTypesetApp>, name, role| h.get_by_role_and_label(role, name).rect();
            let preview = |h: &Harness<'_, PhoTypesetApp>| rect(h, "Preview request", egui::Role::Button);
            let before = preview(&harness);
            assert!(before.bottom() <= height && before.bottom() > height - 145.0, "width {width}: {before:?}");
            for label in ["AI Connection settings", "LaTeX context files"] {
                let bound = rect(&harness, label, egui::Role::Button);
                assert!(
                    bound.is_positive() && bound.right() <= before.left() + 1.0 && bound.bottom() <= height,
                    "{label}: {bound:?}, preview {before:?}"
                );
            }
            for id in 1..=20 {
                harness.state_mut().ai_chat.turns.push_back(ChatTurn {
                    id: NonZeroU64::new(id).unwrap(),
                    prompt: "Long prior message ".repeat(12),
                    files: vec!["main.tex".into()],
                    response: ChatResponse::Summary { text: "Long response ".repeat(20), edits: 0 },
                });
            }
            step(&mut harness);
            assert!((preview(&harness).center().y - before.center().y).abs() < 2.0, "history shifted composer at {width}");
            harness.get_by_role_and_label(egui::Role::Button, "LaTeX context files").click_accesskit();
            step(&mut harness);
            assert!(harness.query_by_label("method.tex").is_some());
            assert!(harness.query_by_label("notes.typ").is_none() && harness.query_by_label("refs.bib").is_none());
            harness.get_by_role_and_label(egui::Role::CheckBox, "method.tex").click_accesskit();
            step(&mut harness);
            assert_eq!(harness.state().ai_chat.selected, ["main.tex".to_owned(), "method.tex".to_owned()].into_iter().collect());
            assert!((preview(&harness).center().y - before.center().y).abs() < 2.0, "picker shifted composer at {width}");
            harness.get_by_role_and_label(egui::Role::Button, "LaTeX context files").click_accesskit();
            step(&mut harness);
            harness.get_by_role_and_label(egui::Role::Button, "AI Connection settings").click_accesskit();
            step(&mut harness);
            assert!(harness.state().settings_dialog.as_ref().is_some_and(|prefs| prefs.tab == dialogs::SettingsTab::Ai));
            assert!(!harness.state().ai_chat.has_pending() && !harness.state().host_has_dialog(dialogs::AI_AGENT));
        }
    }

    #[test]
    fn ai_chat_completed_back_cancel_only_own_the_active_canonical_dialog() {
        let (_root, mut app) = fixture();
        let ctx = crate::fonts::test_context();
        let action = |app: &mut PhoTypesetApp, action| {
            app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(action)), None);
        };
        let complete = |app: &mut PhoTypesetApp, prompt| {
            choose(app, prompt, "main.tex");
            let preview = canonical(app);
            app.send_agent_session_with(preview, |_, _| Ok(json!({"running":true})));
            app.poll_ai_agent_with(&ctx, |_| Ok(json!({"summary": "Synthetic reply", "edits": []})));
            canonical(app)
        };
        let first = complete(&mut app, "First");
        assert!(app.ai_chat.completed(first.chat_turn.unwrap()));
        assert!(app.dialogs.cancel_by_id(&ctx, pho_ui::dialog::dialog_id(dialogs::AI_AGENT)));
        ctx.run_ui(egui::RawInput::default(), |ui| app.show_dialogs(ui)).textures_delta.clear();
        assert!(!app.ai_chat.completed(first.chat_turn.unwrap()));
        let second = complete(&mut app, "Second");
        action(&mut app, dialogs::AgentAction::Back(first.clone()));
        action(&mut app, dialogs::AgentAction::Cancel(first.chat_turn));
        assert_eq!(canonical(&mut app).chat_turn, second.chat_turn);
        assert!(matches!(canonical(&mut app).stage, AgentStage::Result { .. }));
        // A previous legacy action cannot cancel the active completed chat either.
        action(&mut app, dialogs::AgentAction::Cancel(None));
        assert_eq!(canonical(&mut app).chat_turn, second.chat_turn);
        assert!(app.ai_chat.completed(second.chat_turn.unwrap()));
        // The legitimate current Back keeps history but returns to legacy Compose.
        action(&mut app, dialogs::AgentAction::Back(second.clone()));
        assert!(matches!(canonical(&mut app).stage, AgentStage::Compose));
        assert!(canonical(&mut app).chat_turn.is_none());
        action(&mut app, dialogs::AgentAction::Back(second.clone()));
        action(&mut app, dialogs::AgentAction::Cancel(second.chat_turn));
        assert!(matches!(canonical(&mut app).stage, AgentStage::Compose));
        assert!(canonical(&mut app).chat_turn.is_none());
        app.open_ai_agent();
        assert!(matches!(canonical(&mut app).stage, AgentStage::Compose));
        action(&mut app, dialogs::AgentAction::Back(first.clone()));
        action(&mut app, dialogs::AgentAction::Cancel(first.chat_turn));
        assert!(matches!(canonical(&mut app).stage, AgentStage::Compose));
        assert_eq!(app.ai_chat.turns.len(), 2);
    }

    #[test]
    fn native_ai_chat_project_tabs_isolate_same_named_files_and_stale_actions() {
        let (a, mut app) = fixture();
        let b = tempfile::tempdir().unwrap();
        std::fs::write(b.path().join("main.tex"), "Distinct B writing.\n").unwrap();
        assert!(app.open_project(b.path().into(), None, false));
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut step = |app: &mut PhoTypesetApp, events| {
            crate::fonts::pho_input(&ctx);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0))),
                    ..Default::default()
                },
                |ui| app.ui(ui, &mut frame),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let a_root = a.path().canonicalize().unwrap();
        let b_root = b.path().canonicalize().unwrap();
        let a_label = app.project_tab_label(&a_root);
        let b_label = app.project_tab_label(&b_root);
        let tab_click = |tree: egui::accesskit::TreeUpdate, label: &str| {
            let id = tree
                .nodes
                .iter()
                .find_map(|(id, node)| (node.role() == egui::Role::Tab && node.label() == Some(label)).then_some(*id))
                .expect("actual project tab exposed");
            vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_node: id,
                target_tree: egui::accesskit::TreeId::ROOT,
                data: None,
            })]
        };
        let tree = step(&mut app, vec![]);
        step(&mut app, tab_click(tree, &a_label));
        assert_eq!(app.session.project().unwrap().root(), a_root);
        app.session.configure_ai("compatible", "synthetic-model", "http://localhost:11434/v1").unwrap();
        choose(&mut app, "A-only instruction", "main.tex");
        let old_send = canonical(&mut app);
        app.send_agent_session_with(old_send.clone(), |_, _| Ok(json!({"running":true})));
        app.poll_ai_agent_with(&ctx, |_| Ok(json!({
            "summary":"A-only reply","proposal":"a-proposal",
            "edits":[{"id":0,"file":"main.tex","old":"Original writing.\n","new":"A changed.\n","reason":"A edit","diff":"-Original writing.\n+A changed.\n"}]
        })));
        let old_apply = canonical(&mut app);
        assert_eq!(app.ai_chat.turns.len(), 1);
        assert!(app.dialogs.cancel_by_id(&ctx, pho_ui::dialog::dialog_id(dialogs::AI_AGENT)));
        step(&mut app, vec![]);
        app.session.active_document_mut().unwrap().dirty = true;
        let tree = step(&mut app, vec![]);
        step(&mut app, tab_click(tree, &b_label));
        assert!(app.pending.is_some());
        app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Cancel);
        assert_eq!(app.session.project().unwrap().root(), a_root);
        assert_eq!(app.ai_chat.turns.len(), 1);
        let tree = step(&mut app, vec![]);
        step(&mut app, tab_click(tree, &b_label));
        assert!(app.pending.is_some());
        app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
        assert_eq!(app.session.project().unwrap().root(), b_root);
        assert!(app.ai_chat.turns.is_empty() && app.ai_chat.selected.is_empty() && app.ai_chat.prompt.is_empty());
        app.send_agent_session_with(old_send.clone(), |_, _| panic!("stale project Send dispatched"));
        app.apply_agent_result_with(&ctx, old_apply.clone(), vec![0], |_, _| panic!("stale project Apply dispatched"));
        app.session.configure_ai("compatible", "synthetic-model", "http://localhost:11434/v1").unwrap();
        choose(&mut app, "B-only instruction", "main.tex");
        let b_preview = canonical(&mut app);
        let AgentStage::Preview { content, .. } = b_preview.stage else { panic!("B preview") };
        assert!(content.contains("Distinct B writing.") && content.contains("B-only instruction"));
        assert!(!content.contains("Original writing.") && !content.contains("A-only instruction") && !content.contains("A-only reply"));
        assert!(app.dialogs.cancel_by_id(&ctx, pho_ui::dialog::dialog_id(dialogs::AI_AGENT)));
        step(&mut app, vec![]);
        let tree = step(&mut app, vec![]);
        step(&mut app, tab_click(tree, &a_label));
        assert_eq!(app.session.project().unwrap().root(), a_root);
        assert!(app.ai_chat.turns.is_empty() && !app.ai_chat.has_pending());
        app.send_agent_session_with(old_send, |_, _| panic!("returned project stale Send dispatched"));
        app.apply_agent_result_with(&ctx, old_apply, vec![0], |_, _| panic!("returned project stale Apply dispatched"));
        assert_eq!(std::fs::read_to_string(a.path().join("main.tex")).unwrap(), "Original writing.\n");
        assert_eq!(std::fs::read_to_string(b.path().join("main.tex")).unwrap(), "Distinct B writing.\n");
    }

    /// Actual app renderer on a synthetic fixture, not a provider session or
    /// user project. Explicit local review only; never updates goldens.
    #[test]
    #[ignore = "writes native synthetic AI chat evidence to a fresh private ignored directory"]
    fn ai_chat_native_pictures() {
        use egui_kittest::kittest::Queryable as _;
        use std::io::Write as _;
        assert!(std::env::var_os("REQUIRE_SNAPSHOTS").is_some() && std::env::var_os("UPDATE_SNAPSHOTS").is_none());
        let out = PathBuf::from(std::env::var_os("TYPESET_AI_CHAT_PICTURES").expect("fresh private target/ai-chat-* output"));
        let info = std::fs::symlink_metadata(&out).unwrap();
        assert!(info.is_dir());
        let out = out.canonicalize().unwrap();
        let target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target").canonicalize().unwrap();
        assert_eq!(out.parent(), Some(target.as_path()));
        assert!(out.file_name().unwrap().to_string_lossy().starts_with("ai-chat-") && std::fs::read_dir(&out).unwrap().next().is_none());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(info.permissions().mode() & 0o077, 0);
        }
        let _gpu = crate::snapshots::gpu_lock();
        for (scene, lang, theme) in [
            ("compose", "en", egui::Theme::Light),
            ("history", "vi", egui::Theme::Dark),
            ("picker", "en", egui::Theme::Light),
            ("preview", "en", egui::Theme::Light),
        ] {
            assert!(i18n::set_language(lang));
            let (root, mut app) = fixture();
            app.side_tab = SideTab::AiAgent;
            app.show_left = true;
            app.pane_layout = PaneLayout::EditorOnly;
            app.ai_chat.prompt = "Please suggest a clearer methodology paragraph.".into();
            app.ai_chat.selected.insert("method.tex".into());
            if scene == "history" {
                let id = crate::ai_flow::new_preview_view().unwrap();
                assert!(app.ai_chat.begin(id));
                let session = AgentSession {
                    chat_turn: Some(id),
                    feedback_scope: None,
                    prompt: "Synthetic example: improve the writing.".into(),
                    files: vec![AgentFileChoice { relative: "main.tex".into(), selected: true }],
                    stage: AgentStage::Compose,
                };
                app.ai_chat.sent(&session);
                app.ai_chat.result(Some(id), "Synthetic response fixture — no provider contacted.", 0);
                app.ai_chat.prompt = "Ask a new independent question.".into();
            } else if scene == "preview" {
                app.begin_ai_chat_preview();
            }
            app.toast = None;
            let mut frame = eframe::Frame::_new_kittest();
            let mut harness = egui_kittest::Harness::builder()
                .with_context(crate::snapshots::context())
                .with_size(egui::vec2(1366.0, 768.0))
                .with_theme(theme)
                .wgpu()
                .build_ui_state(move |ui, app: &mut PhoTypesetApp| app.ui(ui, &mut frame), app);
            for _ in 0..6 {
                crate::fonts::pho_input(&harness.ctx);
                harness.step();
            }
            if scene == "picker" {
                harness.get_by_role_and_label(egui::Role::Button, i18n::t("LaTeX context files")).click_accesskit();
                for _ in 0..5 {
                    crate::fonts::pho_input(&harness.ctx);
                    harness.step();
                }
                assert!(harness.query_by_label("method.tex").is_some());
            }
            let image = crate::snapshots::render(&mut harness).expect("actual AI chat renderer");
            assert_eq!(image.dimensions(), (1366, 768));
            let name = format!("ai-chat-{scene}-{lang}.png");
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(out.join(name)).unwrap();
            image.write_to(&mut file, image::ImageFormat::Png).unwrap();
            file.flush().unwrap();
            assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Original writing.\n");
            assert_eq!(std::fs::read_to_string(root.path().join("method.tex")).unwrap(), "Selected method.\n");
        }
        assert!(i18n::set_language("en"));
    }
}
