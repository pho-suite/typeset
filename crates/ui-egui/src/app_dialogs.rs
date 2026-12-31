//! The app's dialogs as a flow: confirmations (unsaved files, trust, release of a project), the
//! dialog host and what each dialog's result does, and the Settings dialog. The release/quit
//! state machine itself lives in `lifecycle`.

use super::*;

impl PhoTypesetApp {
    pub(crate) fn confirm(&mut self, ctx: &egui::Context, confirmation: Confirmation) {
        // A confirmation replaces whatever dialog is open, so keep the wizard's live edits.
        self.preserve_new_project_state();
        if self.pending.as_ref().is_some_and(|pending| matches!(pending.confirmation, Confirmation::RenameCitation { .. }))
            && !matches!(confirmation, Confirmation::RenameCitation { .. })
        {
            self.session.discard_citation_rename_preview();
        }
        if matches!(confirmation, Confirmation::RecoverDrafts) {
            if self.recovery_tabs.is_empty() {
                self.recovery_tabs = self
                    .workspace_tabs
                    .iter()
                    .filter(|(path, _)| self.session.has_pending_draft(path))
                    .map(|(path, tab)| (path.clone(), tab.clone()))
                    .collect();
            }
            if !self.workspace_restore_pending {
                self.workspace_recovery_active = self.session.active_document().map(|doc| doc.path.clone());
            }
        }
        let previous_focus = self.restore_focus.take().or_else(|| ctx.memory(|memory| memory.focused()));
        ctx.memory_mut(|memory| memory.stop_text_input());
        self.pending = Some(Pending { confirmation, previous_focus, focus_cancel: true });
        ctx.request_repaint();
    }

    fn preserve_new_project_state(&mut self) {
        if let Some(dialogs::AppDialog::NewProject { state }) = self.dialogs.get_mut::<dialogs::AppDialog>() {
            // Host cancellation drops the owned dialog before it can return its edited draft.
            let mut draft = state.clone();
            draft.error = None;
            self.new_project_draft = Some(draft);
        }
    }

    pub(crate) fn reopen_new_project_draft(&mut self, error: Option<String>) {
        if let Some(state) = self.new_project_draft.as_mut() {
            state.error = error;
            state.focus = true;
            self.dialogs.open(dialogs::AppDialog::NewProject { state: state.clone() });
        }
    }

    pub(crate) fn show_confirmation(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending else { return };
        if self.host_has_dialog(dialogs::CONFIRMATION) {
            return;
        }
        let _ = ctx;
        let (title, message, save_label, continue_label) = match &pending.confirmation {
            Confirmation::Release(release) => {
                let message = match release {
                    Release::Open { .. } | Release::NewProject(..) => i18n::t("Save your changes before switching projects?").to_string(),
                    Release::Dashboard => i18n::t("Save your changes before going to the Dashboard?").to_string(),
                    Release::Quit if self.session.reference_cleanup_unverified_path().is_some() => i18n::t(
                        "Reference source is already saved, but recovery cleanup is unverified. Save all remaining changes and then quit again, or explicitly discard the unsaved changes. The uncertain recovery snapshot will be retained for restart."
                    ).to_string(),
                    Release::Quit => i18n::t("Save your changes before quitting?").to_string(),
                    Release::CloseTab(index) => {
                        let file = self.session.document(*index).map_or(i18n::t("this file"), |document| document.relative.as_str());
                        i18n::tf("Save changes before closing {file}? Discard affects only that file.", &[("file", file)])
                    }
                };
                (i18n::t("Unsaved changes"), message, Some(i18n::t("Save all")), i18n::t("Discard"))
            }
            Confirmation::RestoreHistory(_) => (
                i18n::t("Restore history snapshot?"),
                i18n::t(
                    "Replace the existing source files in this snapshot? A complete checked backup, including unsaved changes, is kept first. Files are replaced one at a time; an error can stop the restore partway.",
                )
                .to_string(),
                None,
                i18n::t("Restore"),
            ),
            Confirmation::ReviewReconcile { accepted, .. } => (
                i18n::t("Reconcile review decision?"),
                if *accepted {
                    i18n::t("Confirm that you checked the saved source. This records acceptance without changing source.").to_owned()
                } else {
                    i18n::t("Reopen this proposal without undoing source changes? Check whether the proposal has already been applied.").to_owned()
                },
                None,
                if *accepted { i18n::t("Mark accepted") } else { i18n::t("Reopen proposal") },
            ),
            Confirmation::RecoverDrafts => (
                i18n::t("Restore unsaved changes?"),
                i18n::tf(
                    "Found {count} local drafts for this project. Restore opens them as unsaved edits without writing source files. Discard permanently removes the drafts.",
                    &[("count", &self.session.pending_recovery_count().to_string())],
                ),
                Some(i18n::t("Discard drafts")),
                i18n::t("Restore drafts"),
            ),
            Confirmation::BuildDirty => (
                i18n::t("Compile project"),
                i18n::t("Some files have unsaved changes. Choose whether to save them before compiling.").to_string(),
                Some(i18n::t("Save and compile")),
                i18n::t("Compile saved files"),
            ),
            Confirmation::BuildTrust { save } => {
                let root = self.session.project().map(|project| project.root().display().to_string()).unwrap_or_default();
                let risk = if self.session.project().is_some_and(Project::is_typst) {
                    i18n::t("The external Typst compiler can read project files and resolve packages over the network.")
                } else {
                    i18n::t("LaTeX files and compile settings can run programs with your permissions.")
                };
                (
                    i18n::t("Trust this project?"),
                    // The folder on a line of its own, so the path does not crowd the sentence.
                    format!(
                        "{risk}\n\n{root}\n\n{}",
                        i18n::t("Trust this folder only if you trust its contents. Approval lasts until you open another project.")
                    ),
                    None,
                    if *save { i18n::t("Trust, save and compile") } else { i18n::t("Trust and compile") },
                )
            }
            Confirmation::RetexConfinement { confinement, .. } => (
                i18n::t("Compile with reduced sandbox?"),
                if confinement == "none" {
                    i18n::t("The retex worker has no OS sandbox on this machine (confinement: none). A malicious project could read or change files outside its folder. Build anyway only if you trust this project.")
                } else {
                    i18n::t("The retex worker has a reduced sandbox on this machine (confinement: files-only; network isolation is not fully enforced). Build anyway?")
                }
                .to_string(),
                None,
                i18n::t("Build anyway"),
            ),
            Confirmation::RenameCitation { from, to, files, total, .. } => (
                i18n::t("Rename citation key"),
                i18n::tf(
                    "Rename {from} to {to} in {count} place(s)? Open files become unsaved; disk files change only when you save. Files: {files}",
                    &[("from", from), ("to", to), ("count", &total.to_string()), ("files", files)],
                ),
                None,
                i18n::t("Rename"),
            ),
            Confirmation::PreviewTemplate(_) => (
                i18n::t("Preview template"),
                i18n::t("Compile this template once to render its first page? The external compiler runs locally and nothing is installed.")
                    .to_string(),
                None,
                i18n::t("Render"),
            ),
            Confirmation::GitFetch => (
                i18n::t("Fetch from remote?"),
                i18n::t("Run git fetch for the configured remotes? It uses the network and the machine's Git credentials; nothing is stored here.")
                    .to_string(),
                None,
                i18n::t("Fetch"),
            ),
            Confirmation::GitDeleteRemoteBranch { remote, branch } => (
                i18n::t("Delete remote branch?"),
                i18n::tf(
                    "Delete {branch} from {remote}? It uses the network and cannot be undone on the remote.",
                    &[("branch", branch), ("remote", remote)],
                ),
                None,
                i18n::t("Delete remote branch"),
            ),
            Confirmation::GitPush => (
                i18n::t("Push branch?"),
                i18n::tf(
                    "Push {branch} to {upstream}? It uses the network and the machine's Git credentials; nothing is stored here and the push is never forced.",
                    &[
                        (
                            "branch",
                            &self
                                .session
                                .execute("git.status", &serde_json::json!({}))
                                .ok()
                                .and_then(|value| value["branch"].as_str().map(str::to_owned))
                                .unwrap_or_default(),
                        ),
                        (
                            "upstream",
                            &self
                                .session
                                .execute("git.status", &serde_json::json!({}))
                                .ok()
                                .and_then(|value| value["upstream"]["name"].as_str().map(str::to_owned))
                                .unwrap_or_default(),
                        ),
                    ],
                ),
                None,
                i18n::t("Push"),
            ),
            Confirmation::ExportStalePdf { .. } => (
                i18n::t("Export a PDF that may be outdated?"),
                i18n::t("The preview did not come from a successful build in this session, or the sources changed after it. Export the file anyway?")
                    .to_string(),
                None,
                i18n::t("Export anyway"),
            ),
        };
        self.dialogs.open(dialogs::AppDialog::Confirmation {
            confirmation: pending.confirmation.clone(),
            title: title.to_owned(),
            message,
            save_label,
            continue_label,
            focus: pending.focus_cancel,
        });
    }

    /// Inserts or deletes the row holding `start`, then reopens the cell list on the new text.
    /// Starts a confirmed network Git operation; [`Self::poll_git_network`] reports its end.
    fn run_git_network(&mut self, _ctx: &egui::Context, command: &str, mut params: serde_json::Value) {
        if let Some(object) = params.as_object_mut() {
            object.insert("confirmed".into(), serde_json::Value::Bool(true));
        }
        match self.session.execute(command, &params) {
            Ok(_) => {
                self.git_network_running = true;
                self.notify(i18n::t("Starting the Git operation…"));
                self.open_git();
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    /// Polls the background fetch/push; announces the result and refreshes the Git dialog.
    pub(crate) fn poll_git_network(&mut self, ctx: &egui::Context) {
        if !self.git_network_running {
            return;
        }
        let Ok(value) = self.session.execute("git.network.poll", &serde_json::json!({})) else {
            self.git_network_running = false;
            return;
        };
        if value["done"] != true {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.git_network_running = false;
        if value["ok"] == true {
            let output = value["output"].as_str().unwrap_or_default().trim();
            if output.is_empty() {
                self.notify(i18n::t("Git operation finished."));
            } else {
                let summary = output.lines().last().unwrap_or(output);
                self.notify(i18n::tf("Git: {output}", &[("output", summary)]));
            }
        } else {
            self.notify_error(value["error"].as_str().unwrap_or("the Git operation failed").to_owned());
        }
        self.open_git();
    }

    pub(crate) fn poll_git_forge(&mut self, ctx: &egui::Context) {
        if !self.git_forge_running {
            return;
        }
        match self.session.execute("git.forge.poll", &serde_json::json!({})) {
            Ok(value) if value["running"] == true => ctx.request_repaint_after(Duration::from_millis(100)),
            Ok(value) => {
                self.git_forge_running = false;
                if value["ok"] == true {
                    self.git_forge_status = Some(value["status"].clone());
                    self.git_forge_error = None;
                } else {
                    self.git_forge_error = Some(value["error"].as_str().unwrap_or("the forge request failed").to_string());
                }
                self.sync_git_forge_dialog();
            }
            Err(error) => {
                self.git_forge_running = false;
                self.git_forge_error = Some(error.to_string());
                self.sync_git_forge_dialog();
            }
        }
    }

    fn preview_replace_in_project(&mut self, _ctx: &egui::Context, query: &str, replacement: &str, regex: bool) {
        match self.session.execute("project.replace_preview", &serde_json::json!({ "query": query, "replacement": replacement, "regex": regex })) {
            Ok(value) => {
                let matches: Vec<dialogs::ReplaceMatchRow> = value["matches"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|matched| {
                        Some(dialogs::ReplaceMatchRow {
                            id: matched["id"].as_u64()?,
                            file: matched["file"].as_str()?.to_owned(),
                            line: matched["line"].as_u64()? as u32,
                            text: matched["text"].as_str().unwrap_or_default().to_owned(),
                            replacement: matched["replacement"].as_str().unwrap_or_default().to_owned(),
                            selected: true,
                        })
                    })
                    .collect();
                let token = value["token"].as_u64().unwrap_or(0);
                self.dialogs.open(dialogs::AppDialog::ReplaceMatches {
                    query: query.to_owned(),
                    replacement: replacement.to_owned(),
                    regex,
                    token,
                    matches,
                });
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    fn notify_citation_rename_error(&mut self, error: pho_typeset_engine::EngineError) {
        let message = match error {
            pho_typeset_engine::EngineError::CitationRenameStale => {
                i18n::t("The citation rename preview is no longer current. Preview it again.").to_owned()
            }
            pho_typeset_engine::EngineError::CitationRenameMixed => {
                i18n::t("Checked citation rename requires a LaTeX-only project; Typst sources are present.").to_owned()
            }
            pho_typeset_engine::EngineError::CitationRenameMissingDefinition => {
                i18n::t("The source citation key must have one unique bibliography definition.").to_owned()
            }
            error => error.to_string(),
        };
        self.notify_error(message);
    }

    fn preview_rename_citation(&mut self, ctx: &egui::Context, from: &str, to: &str) {
        match self.session.execute("bib.rename.preview", &serde_json::json!({ "from": from, "to": to })) {
            Ok(value) => {
                let files = value["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|file| Some(format!("{} ({})", file["file"].as_str()?, file["count"].as_u64()?)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let total = value["total"].as_u64().unwrap_or(0) as usize;
                let Some(token) = value["token"].as_str() else {
                    self.notify_error(i18n::t("The citation rename preview is no longer current. Preview it again."));
                    return;
                };
                self.confirm(ctx, Confirmation::RenameCitation { from: from.to_owned(), to: to.to_owned(), files, total, token: token.to_owned() });
            }
            Err(error) => self.notify_citation_rename_error(error),
        }
    }

    pub(crate) fn apply_confirmation(&mut self, ctx: &egui::Context, choice: dialogs::ConfirmChoice) {
        let Some(pending) = self.pending.take() else { return };
        self.restore_focus = pending.previous_focus;
        ctx.request_repaint();
        if choice == dialogs::ConfirmChoice::Cancel {
            self.main_reset_pending = None;
            self.pending_project_close = None;
            if matches!(pending.confirmation, Confirmation::RenameCitation { .. }) {
                self.session.discard_citation_rename_preview();
            }
            if matches!(pending.confirmation, Confirmation::RecoverDrafts) {
                // "Later": disk text stays, so the saved workspace caret now applies to it.
                self.workspace_restore_pending = false;
                self.workspace_recovery_active = None;
            }
            if matches!(pending.confirmation, Confirmation::Release(Release::NewProject(..))) {
                self.reopen_new_project_draft(None);
            }
            return;
        }
        match pending.confirmation {
            Confirmation::Release(release) => {
                if choice == dialogs::ConfirmChoice::Continue || self.write_files(true) {
                    self.finish_release(ctx, release, choice == dialogs::ConfirmChoice::Continue);
                } else {
                    self.main_reset_pending = None;
                    if matches!(release, Release::NewProject(..)) {
                        let error = self.toast.as_ref().map(|toast| toast.message.clone());
                        self.reopen_new_project_draft(error);
                    }
                }
            }
            Confirmation::RecoverDrafts => {
                let command = if choice == dialogs::ConfirmChoice::Save { "recovery.discard" } else { "recovery.restore" };
                let revision = self.session.revision();
                let outcome = self.session.execute(command, &serde_json::json!({}));
                let restored: Vec<PathBuf> = outcome
                    .as_ref()
                    .ok()
                    .and_then(|value| value["restored"].as_array())
                    .map(|paths| paths.iter().filter_map(|path| path.as_str()).map(PathBuf::from).collect())
                    .unwrap_or_default();
                match outcome {
                    Ok(_) if choice == dialogs::ConfirmChoice::Save => {
                        self.recovery_tabs.clear();
                        // Discarding pending drafts does not discard live AI
                        // buffer edits. Preserve their exact manual Save exclusions.
                        self.recovery_autosave.retain(|path| {
                            self.agent_preview_hold.contains(path) && self.session.documents().iter().any(|doc| doc.dirty && &doc.path == path)
                        });
                        self.notify(i18n::t("Recovery drafts discarded"));
                    }
                    Ok(result) if result["conflicts"].as_u64().unwrap_or(0) > 0 => {
                        self.notify_error(i18n::t(
                            "Drafts restored. Some source files changed on disk; copy those drafts elsewhere before discarding them.",
                        ));
                    }
                    Ok(_) => self.notify(i18n::t("Drafts restored as unsaved changes")),
                    Err(error) => self.notify_error(error.to_string()),
                }
                // Restoring buffers invalidates outline/count caches, but must not arm autosave.
                if self.session.revision() != revision {
                    // Recovered buffers are dirty but wait for an explicit Save; the exclusion
                    // keeps an autosave already scheduled for other files alive.
                    self.recovery_autosave.extend(restored);
                }
                // The prompt is answered even if the command failed; persistence must resume.
                self.finish_workspace_recovery();
            }
            Confirmation::RenameCitation { from, to, token, .. } => {
                if choice == dialogs::ConfirmChoice::Continue {
                    match self.session.execute("bib.rename.apply", &serde_json::json!({ "from": from, "to": to, "token": token })) {
                        Ok(value) => {
                            // The buffer text changed outside the editor: its old undo must not
                            // bring back the previous key together with later edits.
                            if let Some(root) = self.session.project().map(|project| project.root().to_path_buf())
                                && let Some(files) = value["files"].as_array()
                            {
                                let paths: Vec<PathBuf> = files.iter().filter_map(|file| Some(root.join(file["file"].as_str()?))).collect();
                                for path in &paths {
                                    self.reset_editor_after_disk_change(ctx, path.clone());
                                }
                                self.relocate_comment_anchors(&paths);
                            }
                            self.notify(i18n::tf("Renamed in {count} place(s)", &[("count", &value["total"].to_string())]));
                        }
                        Err(error) => self.notify_citation_rename_error(error),
                    }
                } else {
                    self.session.discard_citation_rename_preview();
                }
            }
            Confirmation::ReviewReconcile { root, comment, accepted } => {
                if choice == dialogs::ConfirmChoice::Continue && self.session.project().is_some_and(|project| project.root() == root) {
                    self.reconcile_review(*comment, accepted);
                }
            }
            Confirmation::RestoreHistory(id) => {
                if choice == dialogs::ConfirmChoice::Continue {
                    match self.session.execute("history.restore", &serde_json::json!({ "id": id })) {
                        Ok(value) => {
                            if value["affected"] == true {
                                // Only committed buffers were replaced. Unwritten dirty files
                                // stay excluded, and an uncertain target must never be shown as
                                // a fresh linked PDF.
                                let dirty: std::collections::HashSet<PathBuf> =
                                    self.session.documents().iter().filter(|document| document.dirty).map(|document| document.path.clone()).collect();
                                self.recovery_autosave.retain(|path| dirty.contains(path));
                                self.recovery_tabs.retain(|path, _| self.session.has_pending_draft(path));
                                self.tree = self.session.project().map(FileTree::build);
                                if let Some(root) = self.session.project().map(|project| project.root().to_path_buf()) {
                                    // A restore supersedes any live review acceptance on an affected
                                    // file. Retain its durable Pending proposal for explicit metadata
                                    // reconciliation, not automatic finalization by a future Save.
                                    if let Some(paths) = value["restored_paths"].as_array() {
                                        for path in paths.iter().filter_map(|path| path.as_str()) {
                                            let path = root.join(path);
                                            self.review_closed(&path);
                                            self.reset_editor_after_disk_change(ctx, path);
                                        }
                                    }
                                    if let Some(paths) = value["uncertain_paths"].as_array() {
                                        for path in paths.iter().filter_map(|path| path.as_str()) {
                                            self.review_closed(&root.join(path));
                                        }
                                    }
                                }
                                // Restore is not a typing event. Do not schedule a new autosave
                                // of the dirty buffers intentionally left alone by partial restore.
                                self.autosave_revision = self.session.revision();
                                self.autosave_deadline = None;
                                self.search.invalidate_match();
                                // A partial failure may involve a substituted path. Invalidate
                                // the preview already in memory rather than reopening disk/PDF
                                // or hashing unverified project inputs in the restore handler.
                                self.cancel_pending_pdf_load();
                                self.clear_slide_notes();
                                self.cancel_pdf_worker();
                                self.pdf_inspection = None;
                                self.pdf_validation = None;
                                self.pdf_session_built = false;
                                self.pdf_input_evidence = None;
                                self.pdf_freshness = if self.loaded_pdf.is_some() { PdfFreshness::Unverified } else { PdfFreshness::Unknown };
                                self.pdf_freshness_revision = self.session.revision();
                                self.history_view = None;
                            }
                            let count = value["restored"].as_u64().unwrap_or(0).to_string();
                            let total = value["total"].as_u64().unwrap_or(0).to_string();
                            let backup = value["backup_id"].as_str().unwrap_or_default();
                            let mut warnings = Vec::new();
                            if let Some(error) = value["partial_warning"].as_str() {
                                warnings.push(i18n::tf(
                                    "Restored {count}/{total} files; backup {backup}. Restore stopped: {error}",
                                    &[("count", &count), ("total", &total), ("backup", backup), ("error", error)],
                                ));
                            }
                            if let Some(error) = value["recovery_warning"].as_str() {
                                let warning = i18n::tf(
                                    "Restored snapshot ({count} files), but recovery refresh failed: {error}",
                                    &[("count", &count), ("error", error)],
                                );
                                self.recovery_error = Some(warning.clone());
                                warnings.push(warning);
                            } else if value["recovery_refreshed"] == true {
                                self.recovery_error = None;
                                self.recovery_deadline = None;
                            }
                            if let Some(error) = value["index_warning"].as_str() {
                                warnings.push(i18n::tf("History source index refresh incomplete: {error}", &[("error", error)]));
                            }
                            if warnings.is_empty() {
                                self.notify(i18n::tf("Restored snapshot ({count} files)", &[("count", &count)]));
                            } else {
                                self.notify_error(warnings.join("\n"));
                            }
                        }
                        Err(error) => self.notify_error(error.to_string()),
                    }
                }
            }
            Confirmation::PreviewTemplate(kind) => {
                if choice == dialogs::ConfirmChoice::Continue {
                    self.render_template_preview(ctx, kind);
                }
            }
            Confirmation::GitFetch => self.run_git_network(ctx, "git.fetch", serde_json::json!({})),
            Confirmation::GitPush => self.run_git_network(ctx, "git.push", serde_json::json!({})),
            Confirmation::GitDeleteRemoteBranch { remote, branch } => {
                self.run_git_network(ctx, "git.delete_remote_branch", serde_json::json!({ "remote": remote, "branch": branch }))
            }
            Confirmation::ExportStalePdf { generation } => {
                if self.pdf.display_generation() == generation {
                    self.export_pdf_now();
                } else {
                    self.notify_error(i18n::t("The PDF preview changed; load it again."));
                }
            }
            Confirmation::BuildDirty => self.request_build(ctx, choice == dialogs::ConfirmChoice::Save),
            Confirmation::BuildTrust { save } => {
                self.build_trusted = true;
                self.request_build(ctx, save);
            }
            Confirmation::RetexConfinement { save, .. } => {
                if choice == dialogs::ConfirmChoice::Continue && (!save || self.write_files(true)) {
                    self.run_build(true);
                }
            }
        }
    }

    pub(crate) fn dialog_open(&self) -> bool {
        // Host dialogs (Word count, Settings, Rename project…) count too.
        self.pending.is_some()
            || !self.dialogs.open_dialogs().is_empty()
            || self.about_open
            || self.settings_dialog.is_some()
            || self.shortcuts_open
            || self.spell_open
            || self.doi_open
            || self.zotero_open
            || self.discover_open
            || self.bib_import_open
            || self.bib_edit.is_some()
            || self.cite_open
            || self.diagnostic_help.is_some()
            || self.rewrite.is_some()
            || self.file_action.is_some()
            || self.template_open
            || self.symbol_open
    }

    pub(crate) fn open_word_count(&mut self) {
        let Some((file, kind)) = self.session.active_document().map(|document| (document.relative.clone(), FileKind::from_path(&document.path)))
        else {
            return;
        };
        match self.session.execute("document.stats", &serde_json::json!({})) {
            Ok(value) => {
                let count = |key: &str| value[key].as_u64().unwrap_or(0);
                let stats = dialogs::WordCount {
                    file,
                    literal_latex: kind == FileKind::Tex,
                    literal_typst: kind == FileKind::Typst,
                    project_available: self
                        .session
                        .project()
                        .is_some_and(|project| matches!(FileKind::from_path(project.main()), FileKind::Tex | FileKind::Typst)),
                    words: count("words"),
                    headers: count("headers"),
                    math_inline: count("mathInline"),
                    math_display: count("mathDisplay"),
                    characters: count("characters"),
                    characters_no_spaces: count("charactersNoSpaces"),
                    lines: count("paragraphs"),
                };
                self.dialogs.open(dialogs::AppDialog::WordCount { stats });
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn open_project_word_count(&mut self) {
        match self.session.execute("project.stats", &serde_json::json!({})) {
            Ok(value) => match serde_json::from_value::<pho_typeset_engine::ProjectWordCount>(value) {
                Ok(report) => {
                    self.dialogs.open(dialogs::AppDialog::ProjectWordCount { report });
                }
                Err(_) => self.notify_error(i18n::t("Could not calculate project source count.")),
            },
            Err(_) => self.notify_error(i18n::t("Could not calculate project source count.")),
        }
    }

    pub(crate) fn open_section_word_count(&mut self) {
        match self.session.execute("document.sections", &serde_json::json!({})) {
            Ok(value) => match serde_json::from_value::<pho_typeset_engine::SectionSourceReport>(value) {
                Ok(report) => {
                    self.dialogs.open(dialogs::AppDialog::SectionWordCount { report });
                }
                Err(_) => self.notify_error(i18n::t("Could not calculate section source count.")),
            },
            Err(_) => self.notify_error(i18n::t("Could not calculate section source count.")),
        }
    }

    pub(crate) fn open_rename_project(&mut self, title: String) {
        let Some(id) = self.project_record_id() else { return };
        self.dialogs.open(dialogs::AppDialog::RenameProject { id, title, focus: true });
    }

    pub(crate) fn rename_project(&mut self, id: &str, title: &str) {
        let Some(store) = self.store.as_mut() else { return };
        match store.rename_title(id, title).and_then(|()| store.save()) {
            Ok(()) => self.notify(i18n::t("Project renamed. Files and folder were not changed.")),
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    /// Opens the Settings dialog at `tab` with a copy of the current preferences.
    pub(crate) fn open_settings(&mut self, ctx: &egui::Context, tab: dialogs::SettingsTab) {
        if self.spell_languages.is_empty()
            && let Ok(value) = self.session.execute("spell.languages", &serde_json::json!({}))
        {
            self.spell_languages = serde_json::from_value(value["languages"].clone()).unwrap_or_default();
            self.spell_default = value["default"].as_str().map(str::to_owned);
        }
        let project_engine = self.session.project().and_then(|project| project.config().engine()).unwrap_or(Engine::Latexmk);
        let ai = self.session.execute("ai.settings", &serde_json::json!({})).ok().and_then(|value| serde_json::from_value::<AiSettings>(value).ok());
        self.settings_dialog = Some(dialogs::Preferences {
            tab,
            autosave: self.autosave,
            line_wrap: self.line_wrap,
            equation_preview: self.equation_preview,
            font_size: self.editor_font_size,
            auto_compile: self.build_on_save,
            halt_on_error: self.halt_on_error,
            draft: self.draft_mode,
            engine: self.engine_choice,
            typst: self.is_typst(),
            spell_language: self.spell_language.clone(),
            spell_languages: self.spell_languages.clone(),
            spell_default: self.spell_default.clone(),
            project_engine,
            theme: settings::ThemeChoice::from_preference(ctx.options(|options| options.theme_preference)),
            language: i18n::language().to_owned(),
            languages: i18n::languages(),
            ai,
        });
        self.settings_focus = true;
    }

    pub(crate) fn apply_settings(&mut self, ctx: &egui::Context, prefs: dialogs::Preferences) {
        self.settings_dialog = None;
        self.autosave = prefs.autosave;
        self.line_wrap = prefs.line_wrap;
        self.equation_preview = prefs.equation_preview;
        self.editor_font_size = prefs.font_size.clamp(10.0, 22.0);
        self.build_on_save = prefs.auto_compile;
        self.halt_on_error = prefs.halt_on_error;
        self.draft_mode = prefs.draft;
        self.session.set_build_options(self.build_options());
        if !prefs.typst && prefs.engine != self.engine_choice {
            self.engine_choice = prefs.engine;
            self.preferred_engine = prefs.engine;
            self.session.set_engine(prefs.engine);
        }
        self.spell_language = prefs.spell_language;
        ctx.set_theme(prefs.theme.preference());
        if prefs.language != i18n::language() {
            i18n::set_language(&prefs.language);
        }
        if let Some(ai) = prefs.ai {
            match self.session.execute("ai.configure", &serde_json::json!({ "provider": ai.provider, "model": ai.model, "baseUrl": ai.base_url })) {
                Ok(value) => {
                    self.ai_config =
                        Some(settings::StoredAi { provider: ai.provider.clone(), model: ai.model.clone(), base_url: ai.base_url.clone() });
                    self.ai_settings = serde_json::from_value::<AiSettings>(value).ok();
                }
                Err(error) => {
                    self.notify_error(error.to_string());
                    return;
                }
            }
        }
        self.notify(i18n::t("Settings saved"));
    }

    pub(crate) fn show_file_action(&mut self, _ctx: &egui::Context) {
        let Some(state) = self.file_action.clone() else { return };
        if self.host_has_dialog(dialogs::FILE_ACTION) {
            return;
        }
        self.dialogs.open(dialogs::AppDialog::FileAction { state });
    }

    pub(crate) fn host_has_dialog(&self, key: &str) -> bool {
        self.dialogs.open_dialogs().iter().any(|dialog| dialog.id == pho_ui::dialog::dialog_id(key))
    }

    pub(crate) fn show_dialogs(&mut self, ui: &mut Ui) {
        #[cfg(target_os = "linux")]
        self.poll_project_copy(ui.ctx());
        // Preserve typed stale annotation text for explicit copying/cancel, not
        // a Save against a new preview generation.
        if let Some(dialogs::AppDialog::PdfAnnotation { generation, stale, .. }) =
            self.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id(dialogs::PDF_ANNOTATION))
        {
            *stale |= *generation != self.pdf.interaction_generation() || self.pending_pdf_load.is_some();
        }
        let any_open = !self.dialogs.open_dialogs().is_empty();
        if any_open && crate::widgets::escape_pressed(ui) {
            if matches!(self.dialogs.get_mut::<dialogs::AppDialog>(), Some(dialogs::AppDialog::VersionedComments { managed }) if managed.has_unsaved_fields())
            {
                self.notify_error(i18n::t("Save or discard unsaved feedback fields before switching or closing."));
            } else {
                self.preserve_new_project_state();
                self.dialogs.cancel::<dialogs::AppDialog>(ui.ctx());
                while let Some((result, key)) = self.dialogs.take_keyed::<dialogs::AppDialog>() {
                    self.apply_dialog(ui.ctx(), result, key.as_deref());
                }
            }
            ui.ctx().request_repaint();
        }
        if self.template_open && !self.host_has_dialog(dialogs::TEMPLATE) {
            self.dialogs.open(dialogs::AppDialog::Template { focus: self.template_focus });
        }
        if self.symbol_open && !self.host_has_dialog(dialogs::SYMBOL) {
            self.dialogs.open(dialogs::AppDialog::Symbol { focus: self.symbol_focus });
        }
        if let Some(prefs) = &self.settings_dialog
            && !self.host_has_dialog(dialogs::SETTINGS)
        {
            self.dialogs.open(dialogs::AppDialog::Settings { prefs: prefs.clone(), focus: self.settings_focus });
            self.settings_focus = false;
        }
        if self.about_open && !self.host_has_dialog(dialogs::ABOUT) {
            self.dialogs.open(dialogs::AppDialog::About);
        }
        if self.shortcuts_open && !self.host_has_dialog(dialogs::SHORTCUTS_ID) {
            self.dialogs.open(dialogs::AppDialog::Shortcuts);
        }
        self.dialogs.run(ui);
        self.sync_agent_selection_after_host();
        while let Some((result, key)) = self.dialogs.take_keyed::<dialogs::AppDialog>() {
            self.apply_dialog(ui.ctx(), result, key.as_deref());
        }
        // A replaced or dismissed caption modal must not retain authority.
        // Apply/Undo reopen a fresh stamped modal before this check.
        if !self.editor_mode.is_visual() || !self.host_has_dialog(dialogs::VISUAL_CAPTION) {
            self.session.cancel_caption_edit();
        }
        if !self.editor_mode.is_visual() || !self.host_has_dialog(dialogs::VISUAL_ASSET) {
            self.session.cancel_asset_edit();
        }
        if !self.editor_mode.is_visual() || !self.host_has_dialog(dialogs::VISUAL_FORMULA) {
            self.session.cancel_formula_edit();
        }
        if !self.host_has_dialog(dialogs::AI_AGENT) {
            if self.agent_result_guard.take().is_some() {
                let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
            }
            self.agent_undo_view = None;
        }
    }

    pub(crate) fn apply_file_action(&mut self, mut state: FileActionState) {
        let delete_old = if state.action == FileAction::Delete {
            let path = state.target.clone().or_else(|| self.session.active_document().map(|document| document.relative.clone())).unwrap_or_default();
            self.session.project().map(|project| project.root().join(&path)).and_then(|path| path.canonicalize().ok())
        } else {
            None
        };
        let rename_old = if state.action == FileAction::Rename {
            let from = state.target.clone().or_else(|| self.session.active_document().map(|document| document.relative.clone())).unwrap_or_default();
            self.session.project().map(|project| project.root().join(&from)).and_then(|path| path.canonicalize().ok())
        } else {
            None
        };
        let result = match state.action {
            FileAction::New => {
                let text = new_file_text(&state.path);
                self.session.execute("project.file.create", &serde_json::json!({ "path": state.path, "text": text }))
            }
            FileAction::Rename => {
                let from =
                    state.target.clone().or_else(|| self.session.active_document().map(|document| document.relative.clone())).unwrap_or_default();
                self.session.execute("project.file.rename", &serde_json::json!({ "from": from, "to": state.path }))
            }
            FileAction::Delete => {
                let path =
                    state.target.clone().or_else(|| self.session.active_document().map(|document| document.relative.clone())).unwrap_or_default();
                self.session.execute("project.file.delete", &serde_json::json!({ "path": path }))
            }
        };
        match result {
            Ok(value) => {
                self.tree = self.session.project().map(FileTree::build);
                self.editor_goto = None;
                self.editor_cursor = None;
                self.cursor = (1, 1);
                self.cursor_char = 0;
                if state.action == FileAction::New
                    && let Some(path) = value["path"].as_str()
                {
                    self.open_file(PathBuf::from(path));
                }
                let mut library_error = None;
                if state.action == FileAction::Rename
                    && let (Some(store), Some(project)) = (self.store.as_mut(), self.session.project())
                {
                    let record =
                        store.list().iter().find(|record| record.root == project.root() && record.main.is_some()).map(|record| record.id.clone());
                    if let Some(id) = record {
                        let result = store.set_main(&id, PathBuf::from(project.main_relative())).and_then(|_| store.save());
                        if let Err(error) = result {
                            // The rename already committed; keep the dialog closed and report it.
                            library_error = Some(error.to_string());
                        }
                    }
                }
                if let Some(old) = delete_old {
                    self.recovery_autosave.remove(&old);
                    self.formula_preview_hold.remove(&old);
                    self.agent_preview_hold.remove(&old);
                    self.agent_review_stale.remove(&old);
                    self.recovery_tabs.remove(&old);
                    self.workspace_tabs.remove(&old);
                }
                if let Some(old) = rename_old
                    && let Some(new) = value["path"].as_str().map(PathBuf::from)
                {
                    // The autosave exclusion and saved position follow the document's new path.
                    if self.recovery_autosave.remove(&old) {
                        self.recovery_autosave.insert(new.clone());
                    }
                    if self.formula_preview_hold.remove(&old) {
                        self.formula_preview_hold.insert(new.clone());
                    }
                    if self.agent_preview_hold.remove(&old) {
                        self.agent_preview_hold.insert(new.clone());
                    }
                    if self.agent_review_stale.remove(&old) {
                        self.agent_review_stale.insert(new.clone());
                    }
                    if let Some(tab) = self.recovery_tabs.remove(&old) {
                        self.recovery_tabs.insert(new.clone(), tab);
                    }
                    if let Some(tab) = self.workspace_tabs.remove(&old) {
                        self.workspace_tabs.insert(new.clone(), tab);
                    }
                    // Only the active editor is keyed by path; a tree rename must not steal focus.
                    if self.session.active_document().is_some_and(|document| document.path == new) {
                        self.activate_document();
                    }
                }
                self.file_action = None;
                self.notify(match state.action {
                    FileAction::New => i18n::t("File created"),
                    FileAction::Rename => i18n::t("File renamed"),
                    FileAction::Delete => i18n::t("File deleted"),
                });
                self.show_file_mutation_warning(&value);
                if let Some(error) = library_error {
                    self.notify_error(error);
                }
            }
            Err(error) => {
                state.error = Some(error.to_string());
                self.file_action = Some(state);
            }
        }
    }

    pub(crate) fn apply_dialog(&mut self, ctx: &egui::Context, result: pho_ui::dialog::DialogResult<dialogs::AppDialogResult>, key: Option<&str>) {
        let key = key.or_else(|| match &result {
            pho_ui::dialog::DialogResult::Ok(value) => Some(value.key()),
            pho_ui::dialog::DialogResult::Cancel => None,
            _ => None,
        });
        match result {
            #[cfg(target_os = "linux")]
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ProjectCopy(action)) => self.apply_project_copy(action),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::NewProject(state)) => {
                self.new_project_draft = Some(state.clone());
                match state.target() {
                    Ok(root) => {
                        // Only confirmation proceeds to filesystem creation.
                        self.request_release(ctx, Release::NewProject(root, state.template));
                    }
                    Err(error) => {
                        let mut state = state;
                        state.error = Some(error);
                        self.dialogs.open(dialogs::AppDialog::NewProject { state });
                    }
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::NewProjectCancelled(mut state)) => {
                // A validation message belongs to the submission that produced it.
                state.error = None;
                self.new_project_draft = Some(state);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MainReset(root)) => match Project::open(&root) {
                Ok(project) => self.request_main_reset(ctx, root, PathBuf::from(project.main_relative())),
                Err(pho_typeset_project::ProjectError::AmbiguousMain(_)) => match pho_typeset_project::main_candidates(&root) {
                    Ok(files) if files.is_empty() => self.notify_error(i18n::t("The main candidates changed; open the project again.")),
                    Ok(files) => {
                        self.dialogs.open(dialogs::AppDialog::MainResolver {
                            root,
                            candidates: files.into_iter().map(|file| PathBuf::from(file.relative)).collect(),
                            reset: true,
                        });
                    }
                    Err(error) => self.notify_error(error.to_string()),
                },
                Err(error) => self.notify_error(error.to_string()),
            },
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MainResetSelected(root, main)) => {
                self.request_main_reset(ctx, root, main);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MainSelected(root, main)) => {
                self.request_release(ctx, Release::Open { root, main: Some(main) });
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Template(template)) => {
                self.template_open = false;
                self.show_new_project_dialog(ctx, template);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Symbol(command)) => {
                self.symbol_open = false;
                self.insert_text_at_cursor(command);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Confirmation(choice)) => {
                self.apply_confirmation(ctx, choice);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Cite { key, target }) => {
                self.cite_open = false;
                self.cite_target = None;
                self.insert_citation_at(&key, &target);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::BibImport(index)) => self.add_bib_import_item(index),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::LocalReference(action)) => self.apply_local_reference(ctx, action),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::OpenReferenceSettings(prefs)) => {
                self.settings_dialog = None;
                self.local_references.return_settings = Some(*prefs);
                self.open_local_references();
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ZoteroFetch) => {
                self.fetch_zotero();
                self.zotero_open = true;
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Zotero(index)) => {
                self.add_zotero_item(index);
                self.zotero_open = true;
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::DoiFetch(input)) => {
                self.doi_input = input;
                self.refresh_doi_preview();
                self.fetch_doi();
                self.doi_open = true;
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::DoiAdd) => {
                self.add_doi();
                self.doi_open = false;
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::DiscoverFetch(source, query)) => {
                self.discover_source = source;
                self.discover_query = query;
                self.refresh_discover_preview();
                self.fetch_discover();
                self.discover_open = true;
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::DiscoverAdd(index)) => {
                self.add_discover_item(index);
                self.discover_open = true;
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::FileSubmit(state)) => self.apply_file_action(state),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::BibSave(state)) => {
                self.bib_edit = Some(state);
                self.save_bib_edit();
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RenameProject(id, title)) => self.rename_project(&id, &title),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Conflict(theirs, action)) => self.resolve_conflict(ctx, &theirs, action),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::MergeApply(token)) => {
                match self.session.execute("file.merge_apply", &serde_json::json!({ "token": token })) {
                    Ok(value) => {
                        if value["changed"] == true
                            && let Some(path) = self.session.active_document().map(|document| document.path.clone())
                        {
                            self.reset_editor_after_disk_change(ctx, path);
                        }
                        self.notify(i18n::t("Merged the disk changes."));
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::TableSnippet(source))
            | pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::EquationSnippet(source)) => {
                self.insert_text_at_cursor(&source);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::FigureSnippet(path, source)) => {
                self.insert_figure_snippet(&path, &source);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::PreflightOpen(path, line)) => self.open_file_at(&path, line),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::PreflightRewrite(path, start, end)) => {
                self.open_file_at(&path, 1);
                self.begin_rewrite("grammar".to_owned(), path, start, end);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::PreflightValidatePdf(profile)) => {
                self.preflight_profile = profile.clone();
                if let Some(key) = self.current_pdf_key() {
                    self.start_pdf_worker(key, Some(profile));
                    self.open_preflight();
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::PreflightCancelPdf) => {
                self.cancel_pdf_worker();
                self.open_preflight_inner(false);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::OpenLocation(path, line, column, checked)) => {
                if let Some((revision, digest)) = checked {
                    self.open_checked_reference_location(path, line, column, revision, &digest);
                } else {
                    self.open_definition_location(path, line, column);
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::IgnoreGrammarRule(rule)) => {
                if !self.ignored_grammar_rules.contains(&rule) {
                    self.ignored_grammar_rules.push(rule);
                }
                self.sync_settings(ctx);
                self.open_preflight();
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RestoreGrammarRule(rule)) => {
                self.ignored_grammar_rules.retain(|ignored| *ignored != rule);
                self.sync_settings(ctx);
                self.open_preflight();
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RenameCitation(from, to)) => self.preview_rename_citation(ctx, &from, &to),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReplaceProject(query, replacement, regex)) => {
                self.preview_replace_in_project(ctx, &query, &replacement, regex)
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReplaceSelected { query, replacement, regex, token, selected }) => {
                match self.session.execute(
                    "project.replace_apply",
                    &serde_json::json!({
                        "query": query, "replacement": replacement, "regex": regex, "token": token, "selected": selected
                    }),
                ) {
                    Ok(value) => {
                        if let Some(root) = self.session.project().map(|project| project.root().to_path_buf())
                            && let Some(files) = value["files"].as_array()
                        {
                            let paths: Vec<PathBuf> = files.iter().filter_map(|file| Some(root.join(file["file"].as_str()?))).collect();
                            for path in &paths {
                                self.reset_editor_after_disk_change(ctx, path.clone());
                            }
                            self.relocate_comment_anchors(&paths);
                        }
                        self.notify(i18n::tf("Replaced {count} occurrence(s)", &[("count", &value["total"].to_string())]));
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::PreviewTemplate(kind)) => {
                self.confirm(ctx, Confirmation::PreviewTemplate(kind));
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentExport(list, scope)) => {
                if !self.legacy_result_permitted(scope.as_ref()) {
                    if scope.as_ref().is_some_and(|scope| scope.mode() == crate::review_runtime::Mode::Legacy) {
                        self.open_comments_copy(list);
                    }
                    return;
                }
                let edited = list.clone();
                if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).set_file_name("comments.json").save_file() {
                    if !self.legacy_result_permitted(scope.as_ref()) {
                        self.open_comments_copy(edited);
                        return;
                    }
                    let (Some(private_state), Some(recovery_state)) = (crate::library_directory(), crate::recovery_directory()) else {
                        self.notify_error(i18n::t("The user settings folder is unavailable"));
                        self.open_comments_copy(edited);
                        return;
                    };
                    match crate::comments_store::export(&path, &list, &[private_state.as_path(), recovery_state.as_path()]) {
                        Ok(count) => self.notify(i18n::tf("Exported {count} comment(s)", &[("count", &count.to_string())])),
                        Err(error) => self.notify_error(i18n::tf("Could not export comments: {error}", &[("error", &error.to_string())])),
                    }
                }
                // Reopen the same in-memory edits; do not reload the older disk copy.
                self.open_comments_list(edited, true);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentImport(mut list, scope)) => {
                if !self.legacy_result_permitted(scope.as_ref()) {
                    if scope.as_ref().is_some_and(|scope| scope.mode() == crate::review_runtime::Mode::Legacy) {
                        self.open_comments_copy(list);
                    }
                    return;
                }
                let mut saved = false;
                if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                    if !self.legacy_result_permitted(scope.as_ref()) {
                        self.open_comments_copy(list);
                        return;
                    }
                    match crate::comments_store::import(&path) {
                        Ok(incoming) => {
                            let added = crate::comments_store::merge(&mut list, incoming);
                            if let (Some(root), Some(directory)) =
                                (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory())
                                && let Err(error) = crate::comments_store::save(&crate::comments_store::path(&directory, &root), &list)
                            {
                                self.notify_error(i18n::tf("Could not save comments: {error}", &[("error", &error.to_string())]));
                            } else {
                                saved = true;
                                self.review.invalidate();
                                if added == 0 {
                                    self.notify(i18n::t("No new comments to import."));
                                } else {
                                    self.notify(i18n::tf("Imported {count} new comment(s)", &[("count", &added.to_string())]));
                                }
                            }
                        }
                        Err(error) => self.notify_error(i18n::tf("Could not import comments: {error}", &[("error", &error.to_string())])),
                    }
                }
                self.open_comments_list(list, !saved);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentJump(comment, list, scope)) => {
                if !self.legacy_result_permitted(scope.as_ref()) {
                    if scope.as_ref().is_some_and(|scope| scope.mode() == crate::review_runtime::Mode::Legacy) {
                        self.open_comments_copy(list);
                    }
                    return;
                }
                if let (Some(root), Some(directory)) =
                    (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory())
                    && let Err(error) = crate::comments_store::save(&crate::comments_store::path(&directory, &root), &list)
                {
                    self.notify_error(i18n::tf("Could not save comments: {error}", &[("error", &error.to_string())]));
                    self.open_comments_copy(list);
                    return;
                }
                self.review.invalidate();
                if list.iter().filter(|candidate| candidate.identity() == comment.identity()).count() == 1 {
                    self.jump_to_comment(&comment);
                } else {
                    self.notify_error(i18n::t("Ambiguous comment or quote"));
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Comments(list, scope)) => {
                if !self.legacy_result_permitted(scope.as_ref()) {
                    if scope.as_ref().is_some_and(|scope| scope.mode() == crate::review_runtime::Mode::Legacy) {
                        self.open_comments_copy(list);
                    }
                    return;
                }
                if let (Some(root), Some(directory)) =
                    (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory())
                {
                    match crate::comments_store::save(&crate::comments_store::path(&directory, &root), &list) {
                        Ok(()) => {
                            self.review.invalidate();
                            self.notify(i18n::t("Comments saved"));
                        }
                        Err(error) => {
                            self.notify_error(i18n::tf("Could not save comments: {error}", &[("error", &error.to_string())]));
                            self.open_comments_copy(list);
                        }
                    }
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentApplySuggestion(list, index, scope)) => {
                if !self.legacy_result_permitted(scope.as_ref()) {
                    if scope.as_ref().is_some_and(|scope| scope.mode() == crate::review_runtime::Mode::Legacy) {
                        self.open_comments_copy(list);
                    }
                    return;
                }
                self.legacy_review_decision(ctx, list, index, false);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentRejectSuggestion(list, index, scope)) => {
                if !self.legacy_result_permitted(scope.as_ref()) {
                    if scope.as_ref().is_some_and(|scope| scope.mode() == crate::review_runtime::Mode::Legacy) {
                        self.open_comments_copy(list);
                    }
                    return;
                }
                self.legacy_review_decision(ctx, list, index, true);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::CommentUpgrade(list, scope)) => {
                self.prepare_review_upgrade(&list, scope.as_ref())
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VersionedCommentCommand(generation, command, drafts)) => {
                self.versioned_modal_command(ctx, generation, command, *drafts)
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReviewImportAction(generation, action)) => {
                self.versioned_import_action(generation, *action)
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReviewExportAction(generation, action)) => {
                self.versioned_export_action(generation, *action)
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReviewUpgradeConfirm(generation)) => self.confirm_review_upgrade(generation),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReviewChangeConfirm(generation)) => self.confirm_review_change(generation),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReviewReconcileConfirm(generation)) => {
                self.confirm_versioned_reconcile(generation)
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReviewRuntimeCancel(generation)) => {
                self.review_runtime.cancel(generation);
                self.review.invalidate();
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::ReviewRuntimeCancelWithDraft(generation, text)) => {
                self.review_runtime.cancel(generation);
                self.review.invalidate();
                self.dialogs.open(dialogs::AppDialog::FeedbackCopy { text });
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Snippets(list, insert)) => {
                if let Some(path) = crate::recovery_directory().map(|directory| directory.join("snippets.json"))
                    && let Err(error) = crate::snippets_store::save(&path, &list)
                {
                    self.notify_error(i18n::tf("Could not save snippets: {error}", &[("error", &error.to_string())]));
                    return;
                }
                if let Some(body) = insert {
                    self.insert_text_at_cursor(&crate::snippets_store::expand(&body));
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::TableEdit { stamp, target, operation, scope }) => {
                if self.review_acceptance.is_some() {
                    self.notify_error(i18n::t("Resolve the pending review decision first."));
                    return;
                }
                // This contextual action is narrower than the global Table
                // cells dialog: exactly one supported table, SetCell only.
                // Validate the actual prospective lexical splice before the
                // ordinary receipt-bound engine Apply; never widen the modal.
                let next_scope = if let Some(extent) = scope.as_ref() {
                    let pho_typeset_engine::table_boundary::TableEditOperation::SetCell(text) = &operation else {
                        self.notify_error(i18n::t("This table edit is not supported in Visual. Edit the source in Code."));
                        return;
                    };
                    let Some(next) = self
                        .session
                        .active_document()
                        .filter(|doc| self.editor_mode.is_visual() && FileKind::from_path(&doc.path) == FileKind::Tex)
                        .and_then(|doc| pho_typeset_engine::table_boundary::visual_table_after_cell(&doc.text, extent, &target, text))
                    else {
                        self.notify_error(i18n::t("This table edit is not supported in Visual. Edit the source in Code."));
                        return;
                    };
                    Some(next)
                } else {
                    None
                };
                match self.session.apply_table_edit(&stamp, &target, operation) {
                    Ok(Some(receipt)) => {
                        let path = receipt.path().to_owned();
                        let was_excluded = !self.recovery_autosave.insert(path.clone());
                        let visual = scope.zip(next_scope.clone()).map(|(before, after)| VisualTableUndoScope { before, after });
                        self.table_undo = Some(TableUndo { receipt, was_excluded, visual });
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_table_cells_scoped(next_scope);
                        self.notify(i18n::t("Table updated. Save explicitly."));
                    }
                    Ok(None) => {
                        self.open_table_cells_scoped(next_scope);
                        self.notify(i18n::t("Table is unchanged."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Table edit refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoTableEdit(stamp, scope)) => {
                let Some(TableUndo { receipt, was_excluded, visual }) = self.table_undo.clone() else {
                    self.notify_error(i18n::t("The table edit can no longer be undone."));
                    return;
                };
                if self.review_acceptance.is_some() {
                    self.notify_error(i18n::t("Resolve the pending review decision first."));
                    return;
                }
                if scope.is_some() && (!self.editor_mode.is_visual() || scope.as_ref() != visual.as_ref().map(|visual| &visual.after)) {
                    self.notify_error(i18n::t("The table edit can no longer be undone."));
                    return;
                }
                let restore_scope = if scope.is_some() { visual.map(|visual| visual.before) } else { None };
                match self.session.undo_table_edit(&stamp, &receipt) {
                    Ok(()) => {
                        let path = receipt.path().to_owned();
                        if !was_excluded || self.session.active_document().is_some_and(|doc| !doc.dirty) {
                            self.recovery_autosave.remove(&path);
                        }
                        self.table_undo = None;
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_table_cells_scoped(restore_scope);
                        self.notify(i18n::t("Undid table edit."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Table edit refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualCaptionApply(stamp, text)) => {
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_caption_edit();
                    self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
                    return;
                }
                match self.session.apply_caption_edit(&stamp, &text) {
                    Ok(Some(receipt)) => {
                        let path = receipt.path().to_owned();
                        let was_excluded = !self.recovery_autosave.insert(path.clone());
                        let scope = receipt.after_scope().clone();
                        self.caption_undo = Some(CaptionUndo { receipt, was_excluded });
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_visual_caption_scope(&scope);
                        self.notify(i18n::t("Caption updated. Save explicitly."));
                    }
                    Ok(None) => {
                        self.open_visual_caption_scope(stamp.scope());
                        self.notify(i18n::t("Caption is unchanged."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Caption edit refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoVisualCaption(stamp)) => {
                let Some(CaptionUndo { receipt, was_excluded }) = self.caption_undo.clone() else {
                    self.session.cancel_caption_edit();
                    self.notify_error(i18n::t("The caption edit can no longer be undone."));
                    return;
                };
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_caption_edit();
                    self.notify_error(i18n::t("The caption edit can no longer be undone."));
                    return;
                }
                match self.session.undo_caption_edit(&stamp, &receipt) {
                    Ok(()) => {
                        let path = receipt.path().to_owned();
                        if !was_excluded || self.session.active_document().is_some_and(|doc| !doc.dirty) {
                            self.recovery_autosave.remove(&path);
                        }
                        let scope = receipt.before_scope().clone();
                        self.caption_undo = None;
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_visual_caption_scope(&scope);
                        self.notify(i18n::t("Undid caption edit."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Caption edit refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualFormulaApply(stamp, expression)) => {
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_formula_edit();
                    self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
                    return;
                }
                match self.session.apply_formula_edit(&stamp, &expression) {
                    Ok(Some(receipt)) => {
                        let path = receipt.path().to_owned();
                        let was_excluded = !self.recovery_autosave.insert(path.clone());
                        let scope = receipt.after_scope().clone();
                        self.formula_undo = Some(FormulaUndo { receipt, was_excluded });
                        self.hold_formula_preview(path.clone());
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_visual_formula_scope(&scope);
                        self.notify(i18n::t("Equation updated. Save explicitly."));
                    }
                    Ok(None) => {
                        self.open_visual_formula_scope(stamp.scope());
                        self.notify(i18n::t("Equation is unchanged."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Equation edit refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoVisualFormula(stamp)) => {
                let Some(FormulaUndo { receipt, was_excluded }) = self.formula_undo.clone() else {
                    self.session.cancel_formula_edit();
                    self.notify_error(i18n::t("The equation edit can no longer be undone."));
                    return;
                };
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_formula_edit();
                    self.notify_error(i18n::t("The equation edit can no longer be undone."));
                    return;
                }
                match self.session.undo_formula_edit(&stamp, &receipt) {
                    Ok(()) => {
                        let path = receipt.path().to_owned();
                        if was_excluded {
                            self.recovery_autosave.insert(path.clone());
                        } else {
                            self.recovery_autosave.remove(&path);
                        }
                        // Even a clean Undo must not create a new preview.
                        self.hold_formula_preview(path.clone());
                        let scope = receipt.before_scope().clone();
                        self.formula_undo = None;
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_visual_formula_scope(&scope);
                        self.notify(i18n::t("Undid equation edit."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Equation edit refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualAssetSelect(mut stamp, path, filter)) => {
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_asset_edit();
                    self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
                    return;
                }
                match self.session.select_asset_edit(&mut stamp, &path) {
                    Ok(token) => self.show_visual_asset_modal(stamp, Some(token), filter),
                    Err(error) => {
                        self.notify_error(i18n::tf("Image change refused: {error}", &[("error", &error.to_string())]));
                        // A matching failed choice rotated the view and
                        // released the previous pin; a stale stamp cannot
                        // reopen or displace a newer dialog.
                        self.show_visual_asset_modal(stamp, None, filter);
                    }
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualAssetClear(mut stamp, token, filter)) => {
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_asset_edit();
                    return;
                }
                match self.session.clear_asset_selection(&mut stamp, &token) {
                    Ok(()) => self.show_visual_asset_modal(stamp, None, filter),
                    Err(error) => self.notify_error(i18n::tf("Image change refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::VisualAssetApply(stamp, token)) => {
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_asset_edit();
                    self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
                    return;
                }
                match self.session.apply_asset_edit(&stamp, &token) {
                    Ok(Some(outcome)) => {
                        let path = outcome.receipt.path().to_owned();
                        let was_excluded = !self.recovery_autosave.insert(path.clone());
                        let scope = outcome.receipt.after_scope().clone();
                        self.asset_undo = Some(AssetUndo { receipt: outcome.receipt, was_excluded });
                        // Install the same sealed selected descriptor before
                        // any re-layout/new exact worker; no post-Apply repin.
                        self.visual_assets.install_selected_pin(outcome.preview);
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_visual_asset_scope(&scope);
                        self.notify(i18n::t("Image path updated. Save explicitly."));
                    }
                    Ok(None) => {
                        self.open_visual_asset_scope(stamp.scope());
                        self.notify(i18n::t("Image path is unchanged."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Image change refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::UndoVisualAsset(stamp)) => {
                let Some(AssetUndo { receipt, was_excluded }) = self.asset_undo.clone() else {
                    self.notify_error(i18n::t("The image change can no longer be undone."));
                    return;
                };
                if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
                    self.session.cancel_asset_edit();
                    self.notify_error(i18n::t("The image change can no longer be undone."));
                    return;
                }
                match self.session.undo_asset_edit(&stamp, &receipt) {
                    Ok(()) => {
                        let path = receipt.path().to_owned();
                        if !was_excluded || self.session.active_document().is_some_and(|doc| !doc.dirty) {
                            self.recovery_autosave.remove(&path);
                        }
                        let scope = receipt.before_scope().clone();
                        self.asset_undo = None;
                        self.reset_editor_after_disk_change(ctx, path.clone());
                        self.relocate_comment_anchors(&[path]);
                        self.open_visual_asset_scope(&scope);
                        self.notify(i18n::t("Undid image change."));
                    }
                    Err(error) => self.notify_error(i18n::tf("Image change refused: {error}", &[("error", &error.to_string())])),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::RenameHeading { start, end, original, title }) => {
                match self
                    .session
                    .execute("headings.rename", &serde_json::json!({ "start": start, "end": end, "original": original, "title": title }))
                {
                    Ok(_) => {
                        if let Some(path) = self.session.active_document().map(|document| document.path.clone()) {
                            self.reset_editor_after_disk_change(ctx, path.clone());
                            self.relocate_comment_anchors(&[path]);
                        }
                        self.notify(i18n::t("Renamed heading"));
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitInit) => {
                match self.session.execute("git.init", &serde_json::json!({ "confirmed": true })) {
                    Ok(_) => {
                        self.notify(i18n::t("Git repository created."));
                        self.open_git();
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitSwitchBranch(name)) => {
                match self.session.execute("git.switch_branch", &serde_json::json!({ "name": name })) {
                    Ok(_) => {
                        let paths: Vec<PathBuf> = self.session.documents().iter().map(|document| document.path.clone()).collect();
                        for path in paths {
                            self.reset_editor_after_disk_change(ctx, path);
                        }
                        self.notify(i18n::tf("Switched to {branch}", &[("branch", &name)]));
                        self.open_git();
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitCreateBranch(name)) => {
                match self.session.execute("git.create_branch", &serde_json::json!({ "name": name })) {
                    Ok(_) => {
                        self.notify(i18n::tf("Created branch {name}", &[("name", &name)]));
                        self.open_git();
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitDeleteBranch(name)) => {
                match self.session.execute("git.delete_branch", &serde_json::json!({ "name": name })) {
                    Ok(_) => {
                        self.notify(i18n::tf("Deleted branch {name}", &[("name", &name)]));
                        self.open_git();
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitFetch) => self.confirm(ctx, Confirmation::GitFetch),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitPush) => self.confirm(ctx, Confirmation::GitPush),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitDeleteRemoteBranch(remote, branch)) => {
                self.confirm(ctx, Confirmation::GitDeleteRemoteBranch { remote, branch });
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitCancelNetwork) => {
                match self.session.execute("git.network.cancel", &serde_json::json!({})) {
                    Ok(value) if value["cancelling"] == true => self.notify(i18n::t("Stopping the Git operation…")),
                    Ok(_) => {}
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitForgeCheck) => {
                match self.session.execute("git.forge.check", &serde_json::json!({ "confirmed": true })) {
                    Ok(_) => {
                        self.git_forge_running = true;
                        self.git_forge_error = None;
                        self.git_forge_status = None;
                        self.open_git();
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitForgeCancel) => {
                match self.session.execute("git.forge.cancel", &serde_json::json!({})) {
                    Ok(value) if value["cancelling"] == true => self.notify(i18n::t("Stopping the forge request…")),
                    Ok(_) => {}
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitIgnoreArtifacts) => {
                match self.session.execute("git.ignore_artifacts", &serde_json::json!({})) {
                    Ok(value) => {
                        let added = value["added"].as_array().into_iter().flatten().filter_map(|rule| rule.as_str()).collect::<Vec<_>>().join(" ");
                        if added.is_empty() {
                            self.notify(i18n::t("Build artifacts are already ignored."));
                        } else {
                            self.notify(i18n::tf("Added .gitignore rules: {rules}", &[("rules", &added)]));
                        }
                        self.open_git();
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::GitCommit(message)) => {
                match self.session.execute("git.commit", &serde_json::json!({ "message": message })) {
                    Ok(_) => {
                        self.notify(i18n::t("Committed locally."));
                        self.open_git();
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Setup(action)) => self.apply_setup(action),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::OpenProjectWordCount) => self.open_project_word_count(),
            pho_ui::dialog::DialogResult::Ok(
                dialogs::AppDialogResult::OpenFileWordCount | dialogs::AppDialogResult::OpenFileWordCountFromSections,
            ) => self.open_word_count(),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::OpenSectionWordCount) => self.open_section_word_count(),
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Settings(prefs)) => {
                self.apply_settings(ctx, *prefs);
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Rewrite(action)) => match action {
                RewriteAction::Send(displayed_grant) => {
                    let Some(session) = self.rewrite.clone() else { return };
                    if !matches!(session.stage, RewriteStage::Preview(_)) {
                        return;
                    }
                    // A delayed result from preview A must never authorize
                    // preview B, nor consume B's live one-shot receipt.
                    if session.grant != displayed_grant {
                        self.notify_error(i18n::t("The AI request changed or is unavailable. Preview it again."));
                        return;
                    }
                    match self.session.execute(
                        "editor.rewrite.explain",
                        &serde_json::json!({ "start": session.start, "end": session.end, "action": session.action, "grant": displayed_grant }),
                    ) {
                        Ok(_) => {
                            if let Some(current) = self.rewrite.as_mut() {
                                current.stage = RewriteStage::Running;
                            }
                        }
                        Err(error) => {
                            if let Some(current) = self.rewrite.as_mut() {
                                current.stage = RewriteStage::Error(crate::ai_flow::request_error(error));
                            }
                        }
                    }
                }
                RewriteAction::Cancel => {
                    let _ = self.session.execute("editor.rewrite.cancel", &serde_json::json!({}));
                    self.rewrite = None;
                }
                RewriteAction::Apply => {
                    if let Some(session) = self.rewrite.clone()
                        && let RewriteStage::Result { text, .. } = &session.stage
                    {
                        self.apply_rewrite(ctx, &session, text);
                    }
                }
                RewriteAction::Suggest => {
                    let Some(session) = self.rewrite.clone() else { return };
                    let RewriteStage::Result { text, .. } = &session.stage else { return };
                    let relative = self.session.project().map(|project| project.relative(&session.path)).unwrap_or_default();
                    let comment = crate::comments_store::Comment {
                        file: relative,
                        start: session.start,
                        end: session.end,
                        quote: session.original.clone(),
                        text: i18n::t("AI rewrite suggestion").to_string(),
                        resolved: false,
                        replies: Vec::new(),
                        suggestion: Some(text.clone()),
                        decision: None,
                    };
                    match self.save_suggestions(vec![comment], session.feedback_scope.as_ref()) {
                        Ok(0) => {
                            self.rewrite = None;
                            self.selection = None;
                            self.notify(i18n::t("That suggestion already exists."));
                            self.open_comments();
                        }
                        Ok(_) => {
                            self.rewrite = None;
                            self.selection = None;
                            self.notify(i18n::t("Suggestion saved. Review it in Comments."));
                            self.open_comments();
                        }
                        Err(error) => self.notify_error(error),
                    }
                }
            },
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(action)) => match action {
                dialogs::AgentAction::Preview(mut session) => {
                    self.agent_result_guard = None;
                    self.agent_undo_view = None;
                    let Some(send_view) = crate::ai_flow::new_preview_view() else {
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
                            session.stage = AgentStage::Error(crate::ai_flow::request_error(error));
                            self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
                        }
                    }
                }
                dialogs::AgentAction::Send(mut session) => {
                    let AgentStage::Preview { grant, .. } = &session.stage else { return };
                    let files: Vec<String> = session.files.iter().filter(|file| file.selected).map(|file| file.relative.clone()).collect();
                    match self.session.execute("ai.agent.run", &serde_json::json!({ "prompt": session.prompt, "files": files, "grant": grant })) {
                        Ok(_) => {
                            session.stage = AgentStage::Running;
                            self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
                        }
                        Err(error) => {
                            session.stage = AgentStage::Error(crate::ai_flow::request_error(error));
                            self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
                        }
                    }
                }
                dialogs::AgentAction::Back(mut session) => {
                    self.agent_result_guard = None;
                    self.agent_undo_view = None;
                    let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
                    session.stage = AgentStage::Compose;
                    self.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
                }
                dialogs::AgentAction::Cancel => {
                    self.agent_result_guard = None;
                    self.agent_undo_view = None;
                    let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
                }
                dialogs::AgentAction::Apply { session, ids } => {
                    self.apply_agent_result_with(ctx, session, ids, |engine, params| engine.execute("ai.agent.apply", params));
                }
                dialogs::AgentAction::Suggest(edits, scope) => {
                    if !self.host_has_dialog(dialogs::AI_AGENT) && self.agent_result_guard.take().is_some() {
                        let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
                    }
                    if let Err(error) = self.verify_review_scope(scope.as_ref(), false) {
                        self.notify_error(error);
                        let text = edits
                            .iter()
                            .map(|edit| format!("{}\n{}\n{}\n{}", edit.file, edit.old, edit.reason, edit.new))
                            .collect::<Vec<_>>()
                            .join("\n\n");
                        if !text.is_empty() {
                            self.dialogs.open(dialogs::AppDialog::FeedbackCopy { text });
                        }
                        return;
                    }
                    let mut comments = Vec::new();
                    for edit in edits {
                        if edit.old == edit.new {
                            continue;
                        }
                        let text = match self.session.review_source(&edit.file) {
                            Ok((_, text)) => text,
                            Err(error) => {
                                self.notify_error(error.to_string());
                                return;
                            }
                        };
                        if text.matches(&edit.old).count() != 1 {
                            self.notify_error(i18n::tf(
                                "The suggested change for {file} no longer matches the file; ask the AI again",
                                &[("file", &edit.file)],
                            ));
                            return;
                        }
                        let Some(byte) = text.find(&edit.old) else { continue };
                        let start = text[..byte].chars().count();
                        let end = start + edit.old.chars().count();
                        let note = if edit.reason.trim().is_empty() { i18n::t("AI suggestion").to_string() } else { edit.reason.clone() };
                        comments.push(crate::comments_store::Comment {
                            file: edit.file,
                            start,
                            end,
                            quote: edit.old,
                            text: note,
                            resolved: false,
                            replies: Vec::new(),
                            suggestion: Some(edit.new),
                            decision: None,
                        });
                    }
                    if comments.is_empty() {
                        self.notify_error(i18n::t("Select at least one change to add as a suggestion"));
                        return;
                    }
                    match self.save_suggestions(comments, scope.as_ref()) {
                        Ok(0) => {
                            self.notify(i18n::t("That suggestion already exists."));
                            self.open_comments();
                        }
                        Ok(added) => {
                            self.notify(i18n::tf("Added {count} suggestion(s).", &[("count", &added.to_string())]));
                            self.open_comments();
                        }
                        Err(error) => self.notify_error(error),
                    }
                }
                dialogs::AgentAction::Undo(session) => {
                    self.undo_agent_result_with(ctx, session, |engine, params| engine.execute("edit.undo_transaction", params));
                }
            },
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AddPdfAnnotation { generation, page, rect, text }) => {
                if generation != self.pdf.interaction_generation()
                    || self.current_pdf_key().is_none()
                    || page == 0
                    || page as usize > self.pdf.page_count()
                {
                    self.notify_error(i18n::t("The PDF preview changed; load it again."));
                    self.dialogs.open(dialogs::AppDialog::PdfAnnotation { generation, stale: true, page, rect, text, focus: false });
                    return;
                }
                match self.add_pdf_annotation(page, rect, text) {
                    Ok(()) => self.notify(i18n::t("PDF annotation added")),
                    Err(error) => self.notify_error(error),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AddSuggestion { scope, file, start, end, original, replacement, note }) => {
                let text = if note.trim().is_empty() { i18n::t("Suggested edit").to_string() } else { note.trim().to_string() };
                let comment = crate::comments_store::Comment {
                    file,
                    start,
                    end,
                    quote: original,
                    text,
                    resolved: false,
                    replies: Vec::new(),
                    suggestion: Some(replacement),
                    decision: None,
                };
                match self.save_suggestions(vec![comment], scope.as_ref()) {
                    Ok(0) => {
                        self.notify(i18n::t("That suggestion already exists."));
                        self.open_comments();
                    }
                    Ok(_) => {
                        self.notify(i18n::t("Suggestion saved. Review it in Comments."));
                        self.open_comments();
                    }
                    Err(error) => self.notify_error(error),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiKey(action)) => {
                let (command, provider, message) = match action {
                    dialogs::AiKeyAction::Remember(provider) => ("ai.key.remember", provider, i18n::t("Key stored in the system keychain.")),
                    dialogs::AiKeyAction::Forget(provider) => {
                        ("ai.key.forget", provider, i18n::t("Removed the stored key from the system keychain."))
                    }
                };
                match self.session.execute(command, &serde_json::json!({ "provider": provider })) {
                    Ok(value) => {
                        self.ai_settings = serde_json::from_value(value.clone()).ok();
                        if let Some(prefs) = self.settings_dialog.as_mut() {
                            merge_ai_key_status(&mut prefs.ai, &value);
                        }
                        self.notify(message);
                    }
                    Err(error) => self.notify_error(error.to_string()),
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Diagnostic(action)) => {
                let Some(help) = self.diagnostic_help.clone() else { return };
                match action {
                    dialogs::DiagnosticAction::Preview => {
                        let Some(send_view) = crate::ai_flow::new_preview_view() else {
                            let _ = self.session.execute("diagnostic.ai.cancel", &serde_json::json!({}));
                            self.diagnostic_ai = AiState::Error(i18n::t("The AI request changed or is unavailable. Preview it again.").to_owned());
                            return;
                        };
                        match self.session.execute("diagnostic.ai.preview", &serde_json::json!({ "index": help.index })) {
                            Ok(value) => {
                                self.diagnostic_focus = true;
                                self.diagnostic_ai = AiState::Preview {
                                    send_view,
                                    content: value["preview"].as_str().unwrap_or("").to_string(),
                                    grant: value["grant"].as_str().unwrap_or("").to_owned(),
                                    credential: value["credential"].as_str().unwrap_or("").to_owned(),
                                    provider: value["provider"].as_str().unwrap_or("the configured provider").to_string(),
                                    model: value["model"].as_str().unwrap_or("").to_string(),
                                };
                            }
                            Err(error) => self.diagnostic_ai = AiState::Error(crate::ai_flow::request_error(error)),
                        }
                    }
                    dialogs::DiagnosticAction::Send(displayed_grant) => {
                        let AiState::Preview { grant, .. } = &self.diagnostic_ai else { return };
                        if grant != &displayed_grant {
                            self.notify_error(i18n::t("The AI request changed or is unavailable. Preview it again."));
                            return;
                        }
                        let before = self.session.active_index();
                        match self.session.execute("diagnostic.ai.explain", &serde_json::json!({ "index": help.index, "grant": displayed_grant })) {
                            Ok(_) => {
                                if self.session.active_index() != before && self.editor_goto.is_none() {
                                    self.activate_document();
                                }
                                self.diagnostic_ai = AiState::Running;
                            }
                            Err(error) => self.diagnostic_ai = AiState::Error(crate::ai_flow::request_error(error)),
                        }
                    }
                    dialogs::DiagnosticAction::CancelAi => {
                        let _ = self.session.execute("diagnostic.ai.cancel", &serde_json::json!({}));
                        self.diagnostic_ai = AiState::Idle;
                    }
                    dialogs::DiagnosticAction::Apply => {
                        let _ = self.session.execute("diagnostic.ai.cancel", &serde_json::json!({}));
                        self.diagnostic_ai = AiState::Idle;
                        self.apply_diagnostic_fix(ctx, &help);
                    }
                }
                if self.diagnostic_help.is_some() {
                    self.diagnostic_help = Some(help);
                }
            }
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::Spelling(action)) => match action {
                dialogs::SpellAction::GoTo(index) => self.goto_spelling_issue(index),
                dialogs::SpellAction::Apply(index, suggestion) => self.apply_spelling(index, suggestion),
                dialogs::SpellAction::Ignore(index, word, all) => {
                    if all {
                        self.spell_issues.retain(|issue| issue.word != word);
                    } else if index < self.spell_issues.len() {
                        self.spell_issues.remove(index);
                    }
                    self.spell_open = true;
                }
                dialogs::SpellAction::AddWord(word) => {
                    self.add_to_spelling_dictionary(&word);
                    self.spell_open = true;
                }
                dialogs::SpellAction::Recheck => self.check_spelling(),
                dialogs::SpellAction::Language(language) => {
                    self.spell_language = language;
                    self.check_spelling();
                }
            },
            pho_ui::dialog::DialogResult::Cancel => match key {
                #[cfg(target_os = "linux")]
                Some("project-copy") => self.apply_project_copy(crate::project_copy::CopyAction::Cancel),
                // The host-level Escape path bypasses the dialog body's
                // generation-bearing cancellation result.
                Some("feedback-v2") => {
                    self.review_runtime.cancel_slot();
                    self.review.invalidate();
                }
                Some(dialogs::VISUAL_CAPTION) => self.session.cancel_caption_edit(),
                Some(dialogs::VISUAL_ASSET) => self.session.cancel_asset_edit(),
                Some(dialogs::VISUAL_FORMULA) => {
                    // Craft queues Cancel for a replaced instance even
                    // while its newer same-key modal is already open.
                    // A stale close must not revoke the newer grant.
                    // Genuine dismissal/mode loss is also covered by the
                    // final host-absence check in show_dialogs.
                    if !self.host_has_dialog(dialogs::VISUAL_FORMULA) {
                        self.session.cancel_formula_edit();
                    }
                }
                Some(dialogs::TEMPLATE) => self.template_open = false,
                Some(dialogs::SYMBOL) => self.symbol_open = false,
                Some(dialogs::ABOUT) => self.about_open = false,
                Some(dialogs::SETTINGS) => self.settings_dialog = None,
                Some(dialogs::SHORTCUTS_ID) => self.shortcuts_open = false,
                Some(dialogs::CONFIRMATION) => self.apply_confirmation(ctx, dialogs::ConfirmChoice::Cancel),
                Some(dialogs::CITE) => {
                    if !self.host_has_dialog(dialogs::CITE) {
                        self.cite_open = false;
                        self.cite_target = None;
                    }
                }
                Some(dialogs::BIB_IMPORT) => self.bib_import_open = false,
                Some(dialogs::LOCAL_REFERENCES) => self.close_local_references(),
                Some(dialogs::ZOTERO) => self.zotero_open = false,
                Some(dialogs::DOI) => self.doi_open = false,
                Some(dialogs::DISCOVER) => self.discover_open = false,
                Some(dialogs::FILE_ACTION) => self.file_action = None,
                Some(dialogs::BIB_EDIT) => self.bib_edit = None,
                Some(dialogs::REWRITE) => {
                    let _ = self.session.execute("editor.rewrite.cancel", &serde_json::json!({}));
                    self.rewrite = None;
                }
                Some(dialogs::AI_AGENT) => {
                    // A replacement queues the old host's Cancel; only a
                    // genuinely absent current host may revoke its proposal.
                    if !self.host_has_dialog(dialogs::AI_AGENT) {
                        self.agent_result_guard = None;
                        self.agent_undo_view = None;
                        let _ = self.session.execute("ai.agent.cancel", &serde_json::json!({}));
                    }
                }
                Some(dialogs::DIAGNOSTIC) => {
                    let _ = self.session.execute("diagnostic.ai.cancel", &serde_json::json!({}));
                    self.diagnostic_ai = AiState::Idle;
                    self.diagnostic_help = None;
                }
                Some(dialogs::SPELLING) => self.spell_open = false,
                Some(dialogs::SETUP) => self.close_setup(),
                _ => {}
            },
            _ => {}
        }
    }
}

pub(crate) fn merge_ai_key_status(prefs: &mut Option<AiSettings>, value: &serde_json::Value) {
    let Some(ai) = prefs.as_mut() else { return };
    let Some(providers) = value["providers"].as_array() else { return };
    for entry in providers {
        let Some(id) = entry["id"].as_str() else { continue };
        if let Some(provider) = ai.providers.iter_mut().find(|provider| provider.id == id) {
            provider.key_env_set = entry["keyEnvSet"].as_bool().unwrap_or(false);
            provider.key_stored = entry["keyStored"].as_bool().unwrap_or(false);
        }
    }
}

#[cfg(test)]
mod review_regressions {
    use super::*;
    use eframe::App;
    use pho_ui::dialog::{DialogResult, dialog_id};

    fn context() -> egui::Context {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        pho_ui::shell::embed::before_input(&ctx, |_| pho_ui::runtime::frame::FrameInput::new(crate::theme::root_env(pho_theme::Mode::Light)));
        ctx
    }

    fn frame(ctx: &egui::Context, app: &mut PhoTypesetApp, events: Vec<egui::Event>) -> egui::accesskit::TreeUpdate {
        crate::fonts::pho_input(ctx);
        let mut host = eframe::Frame::_new_kittest();
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            },
            |ui| app.ui(ui, &mut host),
        );
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    }

    /// Reads the registry from disk, briefly releasing the app's own lock on it.
    fn persisted_main(app: &mut PhoTypesetApp, base: &Path) -> Option<PathBuf> {
        app.store = None;
        let store = pho_typeset_project::ProjectStore::open(base).unwrap();
        let main = store.list()[0].main.clone();
        app.store = Some(store);
        main
    }

    fn escape() -> egui::Event {
        egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
    }

    fn click(tree: &egui::accesskit::TreeUpdate, label: &str) -> egui::Event {
        let target_node = tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label)).unwrap().0;
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })
    }

    #[test]
    fn cancel_button_and_escape_preserve_latest_owned_wizard_edits() {
        for use_escape in [false, true] {
            let ctx = context();
            let parent = tempfile::tempdir().unwrap();
            let mut app = PhoTypesetApp::empty();
            let mut old = project_flow::NewProject::new(TemplateKind::Article);
            old.name = "Old draft".into();
            app.new_project_draft = Some(old);
            app.show_new_project_dialog(&ctx, TemplateKind::Article);
            frame(&ctx, &mut app, vec![]);
            let Some(dialogs::AppDialog::NewProject { state }) = app.dialogs.get_mut_by_id::<dialogs::AppDialog>(dialog_id(dialogs::NEW_PROJECT))
            else {
                panic!("wizard not open");
            };
            state.name = "Edited draft".into();
            state.location = parent.path().display().to_string();
            state.template = TemplateKind::TypstReport;
            let tree = frame(&ctx, &mut app, vec![]);
            frame(&ctx, &mut app, vec![if use_escape { escape() } else { click(&tree, "Cancel") }]);
            assert!(!app.host_has_dialog(dialogs::NEW_PROJECT));
            assert!(app.pending.is_none());
            assert!(app.session.project().is_none());
            assert!(!parent.path().join("Edited draft").exists());
            app.show_new_project_dialog(&ctx, TemplateKind::Article);
            let Some(dialogs::AppDialog::NewProject { state }) = app.dialogs.get_mut_by_id::<dialogs::AppDialog>(dialog_id(dialogs::NEW_PROJECT))
            else {
                panic!("wizard not reopened");
            };
            assert_eq!(state.name, "Edited draft");
            assert_eq!(state.location, parent.path().display().to_string());
            // The reopening entry point names the template; name and location survive.
            assert!(state.template == TemplateKind::Article);
        }
    }

    fn ambiguous_project() -> (PhoTypesetApp, tempfile::TempDir, tempfile::TempDir) {
        let root = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        for name in ["a.tex", "b.tex"] {
            std::fs::write(root.path().join(name), "\\documentclass{article}\\begin{document}source\\end{document}").unwrap();
        }
        assert!(matches!(Project::open(root.path()), Err(pho_typeset_project::ProjectError::AmbiguousMain(_))));
        let mut app = PhoTypesetApp::empty();
        app.store = Some(pho_typeset_project::ProjectStore::open(library.path()).unwrap());
        assert!(app.open_project(root.path().into(), Some("b.tex".into()), false));
        (app, root, library)
    }

    fn reset(ctx: &egui::Context, app: &mut PhoTypesetApp, root: &Path) {
        app.apply_dialog(ctx, DialogResult::Ok(dialogs::AppDialogResult::MainReset(root.into())), None);
        assert!(matches!(
            app.dialogs.get_mut_by_id::<dialogs::AppDialog>(dialog_id(dialogs::MAIN_RESOLVER)),
            Some(dialogs::AppDialog::MainResolver { reset: true, .. })
        ));
        assert!(app.main_reset_pending.is_none());
        assert_eq!(app.store.as_ref().unwrap().list()[0].main.as_deref(), Some(Path::new("b.tex")));
    }

    #[test]
    fn cancelling_the_wizard_drops_its_stale_validation_error() {
        let ctx = context();
        let mut app = PhoTypesetApp::empty();
        let mut state = project_flow::NewProject::new(TemplateKind::Article);
        state.name = "a/b".into();
        state.error = Some("bad name".into());
        app.apply_dialog(&ctx, DialogResult::Ok(dialogs::AppDialogResult::NewProjectCancelled(state)), None);
        assert_eq!(app.new_project_draft.as_ref().unwrap().name, "a/b");
        assert!(app.new_project_draft.as_ref().unwrap().error.is_none());
    }

    #[test]
    fn ambiguous_reset_resolver_cancel_and_escape_keep_override_and_dirty_buffer() {
        for use_escape in [false, true] {
            let ctx = context();
            let (mut app, root, _library) = ambiguous_project();
            app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
            reset(&ctx, &mut app, root.path());
            frame(&ctx, &mut app, vec![]);
            let tree = frame(&ctx, &mut app, vec![]);
            frame(&ctx, &mut app, vec![if use_escape { escape() } else { click(&tree, "Cancel") }]);
            assert!(!app.host_has_dialog(dialogs::MAIN_RESOLVER));
            assert!(app.main_reset_pending.is_none());
            assert!(app.pending.is_none());
            assert!(app.session.active_document().unwrap().dirty);
            assert_eq!(app.session.project().unwrap().main_relative(), "b.tex");
            assert_eq!(app.store.as_ref().unwrap().list()[0].main.as_deref(), Some(Path::new("b.tex")));
        }
    }

    #[test]
    fn ambiguous_reset_carries_intent_through_dirty_confirmation_until_success() {
        for choice in [dialogs::ConfirmChoice::Cancel, dialogs::ConfirmChoice::Continue] {
            let ctx = context();
            let (mut app, root, library) = ambiguous_project();
            app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
            reset(&ctx, &mut app, root.path());
            frame(&ctx, &mut app, vec![]);
            let tree = frame(&ctx, &mut app, vec![]);
            frame(&ctx, &mut app, vec![click(&tree, "a.tex")]);
            assert!(app.pending.is_some());
            assert_eq!(app.main_reset_pending.as_deref(), Some(root.path()));
            assert_eq!(app.store.as_ref().unwrap().list()[0].main.as_deref(), Some(Path::new("b.tex")));
            app.apply_confirmation(&ctx, choice);
            assert!(app.main_reset_pending.is_none());
            let persisted = persisted_main(&mut app, library.path());
            if choice == dialogs::ConfirmChoice::Cancel {
                assert_eq!(app.session.project().unwrap().main_relative(), "b.tex");
                assert!(app.session.active_document().unwrap().dirty);
                assert_eq!(persisted.as_deref(), Some(Path::new("b.tex")));
            } else {
                assert_eq!(app.session.project().unwrap().main_relative(), "a.tex");
                assert!(persisted.is_none());
            }
        }
    }

    #[test]
    fn ambiguous_reset_failed_transition_keeps_registry_override() {
        let ctx = context();
        let (mut app, root, library) = ambiguous_project();
        app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
        reset(&ctx, &mut app, root.path());
        app.apply_dialog(&ctx, DialogResult::Ok(dialogs::AppDialogResult::MainResetSelected(root.path().into(), "a.tex".into())), None);
        assert!(app.pending.is_some());
        std::fs::remove_file(root.path().join("a.tex")).unwrap();
        app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Continue);
        assert!(app.main_reset_pending.is_none());
        assert_eq!(app.session.project().unwrap().main_relative(), "b.tex");
        assert!(app.session.active_document().unwrap().dirty);
        assert_eq!(persisted_main(&mut app, library.path()).as_deref(), Some(Path::new("b.tex")));
    }

    #[test]
    fn ambiguous_reset_to_current_main_resumes_without_losing_edits() {
        let ctx = context();
        let (mut app, root, library) = ambiguous_project();
        app.session.execute("file.insert", &serde_json::json!({"text":"dirty"})).unwrap();
        reset(&ctx, &mut app, root.path());
        app.apply_dialog(&ctx, DialogResult::Ok(dialogs::AppDialogResult::MainResetSelected(root.path().into(), "b.tex".into())), None);
        assert!(app.main_reset_pending.is_none());
        assert!(app.pending.is_none());
        assert!(app.session.active_document().unwrap().dirty);
        assert!(persisted_main(&mut app, library.path()).is_none());
    }
}
