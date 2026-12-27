//! The right pane: the PDF preview, its toolbar, SyncTeX jumps and the build log.

use super::*;
use pho_typeset_synctex::SyncResult;

/// Keep explicit Save As overwrite semantics, but open without truncating
/// first and verify the actual destination handle before any mutation. New
/// Unix files start no more permissive than the pinned source and umask;
/// existing destinations are tightened, never widened, before contents.
fn write_pdf_export(file: &pho_typeset_engine::pdf_preview::PreviewFile, target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::{
        fs,
        io::{self, Write as _},
    };
    let invalid = || io::Error::other(i18n::t("Choose a different regular PDF file."));
    let expected = match fs::symlink_metadata(target) {
        Ok(meta) if meta.is_file() => Some(meta),
        Ok(_) => return Err(invalid()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let source_permissions = file.permissions()?;
    #[cfg(unix)]
    let mut destination = {
        use rustix::fs::{Mode, OFlags, open};
        use std::os::unix::fs::PermissionsExt as _;
        let mut flags = OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        if expected.is_none() {
            flags |= OFlags::CREATE | OFlags::EXCL;
        }
        fs::File::from(open(target, flags, Mode::from_bits_truncate(source_permissions.mode() & 0o777))?)
    };
    #[cfg(windows)]
    let mut destination = {
        use std::os::windows::fs::OpenOptionsExt as _;
        fs::OpenOptions::new().write(true).create_new(expected.is_none()).share_mode(1 | 2).custom_flags(0x0020_0000).open(target)?
    };
    #[cfg(not(any(unix, windows)))]
    let mut destination: fs::File = return Err(invalid());

    let meta = destination.metadata()?;
    if !meta.is_file() || file.is_same_open_file(&destination)? || !pdf_export_name_matches(target, &destination)? {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        if expected.as_ref().is_some_and(|before| before.dev() != meta.dev() || before.ino() != meta.ino()) {
            return Err(invalid());
        }
        // Newly created mode already reflects umask. An existing more private
        // mode need not be widened merely because its source is wider.
        let safe_mode = (meta.permissions().mode() & source_permissions.mode()) & 0o777;
        destination.set_permissions(fs::Permissions::from_mode(safe_mode))?;
    }
    destination.set_len(0)?;
    destination.write_all(bytes)?;
    destination.flush()?;
    #[cfg(windows)]
    if source_permissions.readonly() {
        destination.set_permissions(source_permissions)?;
    }
    if !pdf_export_name_matches(target, &destination).unwrap_or(false) {
        return Err(io::Error::other(i18n::t("The PDF export destination changed; inspect the selected file before retrying.")));
    }
    Ok(())
}

fn pdf_export_name_matches(target: &Path, destination: &std::fs::File) -> std::io::Result<bool> {
    let named = std::fs::symlink_metadata(target)?;
    let opened = destination.metadata()?;
    if !named.is_file() || !opened.is_file() {
        return Ok(false);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        Ok(named.dev() == opened.dev() && named.ino() == opened.ino())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
        if named.file_attributes() & 0x0400 != 0 || opened.file_attributes() & 0x0400 != 0 {
            return Ok(false);
        }
        let current = std::fs::OpenOptions::new().read(true).share_mode(1 | 2).custom_flags(0x0020_0000).open(target)?;
        if !current.metadata()?.is_file() || current.metadata()?.file_attributes() & 0x0400 != 0 {
            return Ok(false);
        }
        Ok(same_file::Handle::from_file(current)? == same_file::Handle::from_file(destination.try_clone()?)?)
    }
    #[cfg(not(any(unix, windows)))]
    Ok(false)
}

/// The explicitly opened auxiliary view, not a new PDF reader or project.
pub(crate) struct PresenterRun {
    viewport: egui::ViewportId,
    /// The pinned project/main and accepted displayed-artifact identity.
    file: Arc<pho_typeset_engine::pdf_preview::PreviewFile>,
    fingerprint: String,
    generation: u64,
    submitted: bool,
    /// Root text widget IDs painted on the preceding pass of this open.
    root_text_candidates: Vec<egui::Id>,
}

pub(crate) fn presenter_viewport_id(serial: u64) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("pho-typeset-presenter", serial))
}

impl PhoTypesetApp {
    pub(crate) fn show_right_panel(&mut self, ui: &mut Ui) -> Option<egui::Rect> {
        let tokens = theme::tokens(ui);
        let was_expanded = self.pane_layout == PaneLayout::Split;
        let mut expanded = was_expanded;
        let max = (ui.available_width() - theme::size::MIN_EDITOR).max(theme::size::MIN_PDF);
        let panel_id = ui.scope_id().with("pho-typeset-pdf");
        if expanded && std::mem::take(&mut self.balance_split) {
            self.workspace_panels[1] = (ui.available_width() * 0.5).round().clamp(theme::size::MIN_PDF, max.min(4096.0));
        }
        if expanded && std::mem::take(&mut self.workspace_panels_pending[1]) {
            ui.ctx().data_mut(|data| data.remove::<egui::containers::panel::PanelState>(panel_id));
        }
        let panel = egui::Panel::right("pho-typeset-pdf")
            .show_separator_line(false)
            .resizable(true)
            .default_size(self.workspace_panels[1])
            .size_range(theme::size::MIN_PDF..=max)
            .frame(
                Frame::new()
                    .fill(if self.right_tab == RightTab::Preview { tokens.canvas } else { tokens.surface })
                    .corner_radius(theme::radius::PANE)
                    // The editor's card keeps the gap before this one.
                    .outer_margin(shell::pane_margin(false, true)),
            )
            .show_collapsible(ui, &mut expanded, |ui| self.show_pdf_pane(ui));
        self.pane_layout = if expanded { PaneLayout::Split } else { PaneLayout::EditorOnly };
        if expanded
            && let Some(panel) = &panel
            && shell::splitter_moved(ui, "pho-typeset-pdf")
        {
            self.workspace_panels[1] = panel.response.rect.width().clamp(theme::size::MIN_PDF, max.min(4096.0));
        }
        // An edge handle can reopen the panel inside show_collapsible, before its old
        // PanelState has been cleared. Apply the project's preferred size on the next frame.
        self.workspace_panels_pending[1] = !was_expanded || !expanded || self.workspace_panels[1] > max;
        panel.filter(|_| expanded).map(|panel| panel.response.rect)
    }

    /// The Compile toolbar, then the log or the PDF: the right pane in Split, the whole centre in PDF only.
    pub(crate) fn show_pdf_pane(&mut self, ui: &mut Ui) {
        // The toolbar strip sits on `surface` with the card's top corners; the pages below fill
        // the card on `canvas`, so no band of another colour frames them.
        let tokens = theme::tokens(ui);
        let round = theme::radius::PANE as u8;
        // No gap between the strip and its rule: a gap shows the canvas (grey in the light theme)
        // as a band above the rule.
        let gap = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        Frame::new()
            .fill(tokens.surface)
            .corner_radius(egui::CornerRadius { nw: round, ne: round, sw: 0, se: 0 })
            .inner_margin(Margin::symmetric(theme::size::PAD as i8, 0))
            .show(ui, |ui| self.show_pdf_toolbar(ui));
        theme::rule(ui);
        ui.spacing_mut().item_spacing.y = gap;
        // Pages and log stay clear of the rounded corners by a few points of the card's own fill.
        let inset = (theme::radius::PANE / 2.0) as i8;
        Frame::new().inner_margin(Margin { left: inset, right: inset, top: 0, bottom: inset }).show(ui, |ui| self.show_pdf_body(ui));
    }

    pub(crate) fn show_pdf_toolbar(&mut self, ui: &mut Ui) {
        let publication_tainted = self.sync_pdf_publication_taint();
        // As tall as the editor's tab row (the strip sits on its rule with no gap), so the rules
        // under the file tree title, the editor tabs and this bar meet at one height.
        let height = theme::size::TAB_BAR;
        let mut zoom_cancelled = false;
        ui.horizontal(|ui| {
            ui.set_min_height(height);
            let narrow = ui.available_width() < 400.0;
            if narrow {
                ui.spacing_mut().item_spacing.x = theme::spacing::XS;
            }
            // Compile, or Cancel build while one runs; the arrow holds the build options and engines.
            let busy = self.session.status().is_running();
            let entries = self.build_entries();
            let (label, icon) = if busy {
                (i18n::t("Stop compiling"), icons::CLOSE)
            } else if self.loaded_pdf.is_some() {
                (i18n::t("Recompile"), icons::BUILD)
            } else {
                (i18n::t("Compile"), icons::BUILD)
            };
            let tokens = theme::tokens(ui);
            let action = if busy { tokens.danger } else { tokens.primary_action() };
            let split = widgets::split_action(ui, "compile", icon, label, i18n::t("Compile options"), &entries, true, action);
            if split.activated {
                let command = if busy { palette::Command::CancelBuild } else { palette::Command::Compile };
                if self.command_enabled(command) {
                    self.run_command(ui.ctx(), command);
                }
            }
            if let Some(pick) = split.chosen {
                self.apply_build_pick(ui.ctx(), pick);
            }
            if busy && !narrow {
                components::spinner(ui);
            }
            let (errors, warnings) =
                self.session.diagnostics().iter().fold((0usize, 0usize), |(errors, warnings), diagnostic| match diagnostic.severity {
                    Severity::Error => (errors + 1, warnings),
                    Severity::Warning => (errors, warnings + 1),
                    _ => (errors, warnings),
                });
            if self.right_tab == RightTab::Log {
                if components::secondary_button(ui, i18n::t("Back to PDF")).clicked() {
                    self.right_tab = RightTab::Preview;
                }
            } else {
                let log_label = match (errors, warnings) {
                    (0, 0) => i18n::t("Compile log").to_owned(),
                    (0, 1) => i18n::t("Compile log, 1 warning").to_owned(),
                    (0, warnings) => i18n::tf("Compile log, {count} warnings", &[("count", &warnings.to_string())]),
                    (1, _) => i18n::t("Compile log, 1 error").to_owned(),
                    (errors, _) => i18n::tf("Compile log, {count} errors", &[("count", &errors.to_string())]),
                };
                // A hairline after Compile, then the log and export, the same size; the log's count
                // sits on its corner, as on Overleaf's logs button.
                if !narrow {
                    theme::vrule(ui);
                }
                let log = icons::icon_button(ui, icons::LOG, &log_label);
                let tokens = theme::tokens(ui);
                if errors > 0 {
                    widgets::count_over(ui, log.response.rect, errors, tokens.error);
                } else if warnings > 0 {
                    widgets::count_over(ui, log.response.rect, warnings, tokens.warning);
                }
                if log.clicked() {
                    self.right_tab = RightTab::Log;
                }
            }
            if self.right_tab == RightTab::Preview {
                if icons::icon_button_enabled(ui, icons::EXPORT, i18n::t("Export PDF"), self.can_export_preview()).clicked() {
                    self.export_pdf(ui.ctx());
                }
                let escape_enabled = !self.dialog_open() && !self.palette.is_open();
                zoom_cancelled = self.pdf.toolbar(ui, escape_enabled, !publication_tainted);
            }
        });
        // Find must not allocate after the right-aligned zoom controls in
        // the Compile row: that clipped all but 8/200 points of the field
        // at both supported compact viewport widths (VUX-0b3b).
        if self.right_tab == RightTab::Preview {
            let search_escape = !zoom_cancelled && !self.dialog_open() && !self.palette.is_open();
            self.pdf.search_toolbar(ui, search_escape);
        }
    }

    pub(crate) fn show_pdf_body(&mut self, ui: &mut Ui) {
        let publication_tainted = self.sync_pdf_publication_taint();
        if self.right_tab == RightTab::Log {
            self.show_log_cards(ui);
            return;
        }
        let loading = self.pending_pdf_load.is_some();
        if loading || self.pdf_load_notice.is_some() {
            ui.horizontal_wrapped(|ui| {
                let status = if loading { i18n::t("Reading PDF…") } else { self.pdf_load_notice.as_deref().unwrap_or_default() };
                let response = ui.label(RichText::new(status).color(theme::warning(ui)));
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                if loading {
                    if components::button(ui, i18n::t("Cancel PDF loading"), components::Kind::Secondary).clicked() {
                        self.cancel_pending_pdf_load();
                    }
                } else if !publication_tainted && components::button(ui, i18n::t("Retry PDF preview"), components::Kind::Secondary).clicked() {
                    self.load_pdf();
                }
            });
            if self.loaded_pdf.is_some() {
                ui.label(i18n::t("Showing the previous PDF preview."));
            } else {
                return;
            }
        }
        // A fatal raster backend result retires only the accepted decoder.
        // Retry is the existing explicit checked PDF load, never an automatic
        // fallback and never available for uncertain artifact publication.
        if !loading
            && !publication_tainted
            && self.pdf_load_notice.is_none()
            && self.pdf.renderer_retired().is_some()
            && components::button(ui, i18n::t("Retry PDF preview"), components::Kind::Secondary).clicked()
        {
            self.load_pdf();
        }
        if self.loaded_pdf.is_none() && self.session.project().is_some() && self.pdf.page_count() == 0 {
            let status = self.session.status();
            let failed = status == BuildStatus::Failed;
            let title = if status == BuildStatus::Idle { i18n::t("PDF preview") } else { i18n::t(status.label()) };
            let body = if failed {
                i18n::t("Open the log to find the first error.")
            } else if status.is_running() {
                i18n::t("The preview will appear when compilation finishes.")
            } else {
                i18n::t("No PDF yet. Compile the project to see the preview.")
            };
            let action = if failed { Some(i18n::t("Show compile log")) } else { None };
            if components::empty_state(ui, if failed { icons::LOG } else { icons::FILE }, title, body, action) {
                self.right_tab = RightTab::Log;
            }
            return;
        }
        match self.pdf_freshness {
            PdfFreshness::Outdated if !loading && self.pdf_load_notice.is_none() => {
                let response =
                    ui.label(RichText::new(i18n::t("The sources changed after this PDF was built. Compile again.")).color(theme::warning(ui)));
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
            }
            PdfFreshness::InputsUnavailable => {
                let response = ui.label(
                    RichText::new(i18n::t("Could not verify all PDF source inputs. Resolve scan or read errors and compile again if needed."))
                        .color(theme::warning(ui)),
                );
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
            }
            PdfFreshness::Unverified => {
                let response = ui.label(
                    RichText::new(i18n::t("This PDF was found on disk; compile to verify it matches the sources."))
                        .small()
                        .color(theme::tokens(ui).text_secondary),
                );
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
            }
            PdfFreshness::Outdated | PdfFreshness::UpToDate | PdfFreshness::Unknown => {}
        }
        let notes_allowed = self.presenter_notes_allowed();
        if notes_allowed && let Some((index, count)) = self.slide_overlay {
            ui.label(
                RichText::new(i18n::tf("Overlay {index}/{count}", &[("index", &index.to_string()), ("count", &count.to_string())])).small().weak(),
            );
        }
        if notes_allowed && let Some(notes) = self.slide_notes.clone() {
            Frame::new().fill(theme::tokens(ui).raised).inner_margin(Margin::symmetric(theme::spacing::SM as i8, theme::spacing::XS as i8)).show(
                ui,
                |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(notes).small().color(theme::tokens(ui).text_secondary)).wrap());
                },
            );
        }
        self.pdf.body(ui, !self.is_typst() && !publication_tainted);
        if let Some((page, rect)) = self.pdf.take_annotation_draft()
            && self.current_pdf_key().is_some()
        {
            self.dialogs.open(dialogs::AppDialog::PdfAnnotation {
                generation: self.pdf.interaction_generation(),
                stale: false,
                page,
                rect,
                text: String::new(),
                focus: true,
            });
        }
        if let Some((page, x, y)) = self.pdf.take_click()
            && self.sync_ready()
        {
            self.open_sync_inverse(page, x, y);
        }
    }

    /// Overleaf's → / ← buttons on the divider: code to PDF, and PDF (the page in view) to code.
    pub(crate) fn show_sync_buttons(&mut self, ctx: &egui::Context, pdf: egui::Rect) {
        // Syncing needs this build's SyncTeX index, not just a PDF found on disk.
        if self.is_typst()
            || self.pdf_publication_unverified()
            || self.loaded_pdf.is_none()
            || self.pdf_freshness != PdfFreshness::UpToDate
            || self.session.synctex().is_none()
            || self.right_tab != RightTab::Preview
        {
            return;
        }
        let tokens = theme::tokens_ctx(ctx);
        egui::Area::new(Id::unique("pho-typeset-sync-buttons"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(pdf.left() - 15.0, pdf.center().y - 30.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(tokens.raised)
                    .stroke(egui::Stroke::new(1.0, tokens.separator))
                    .corner_radius(theme::radius::MD)
                    .inner_margin(Margin::same((theme::spacing::XS / 2.0) as i8))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if icons::icon_button(ui, icons::SYNC_TO_PDF, i18n::t("Go to code location in PDF")).clicked() {
                            self.sync_forward();
                        }
                        if icons::icon_button(ui, icons::SYNC_TO_CODE, i18n::t("Go to PDF location in code")).clicked() {
                            if !self.sync_ready() {
                                return;
                            }
                            if let Some((page, x, y)) = self.pdf.view_anchor() {
                                self.open_sync_inverse(page, x, y);
                            }
                        }
                    });
            });
    }

    /// The compiler's log in the code font. Only the lines in view are laid out, so a long log
    /// scrolls as fast as a short one.
    pub(crate) fn show_raw_log(&mut self, ui: &mut Ui) {
        let tokens = theme::tokens(ui);
        let log = self.session.log_text().to_owned();
        if log.is_empty() {
            components::empty_state(ui, icons::FILE, i18n::t("No log yet"), i18n::t("No diagnostics. Compile to check the document."), None);
            return;
        }
        // Search: only the lines that contain the text (ignoring case), the matches marked.
        ui.add_space(theme::spacing::XS);
        components::field(
            ui,
            i18n::t("Search the log"),
            &mut self.log_query,
            components::FieldOptions { search: true, fill: true, placeholder: Some(i18n::t("Search the log")), ..Default::default() },
        );
        let query = self.log_query.trim().to_lowercase();
        let lines: Vec<&str> = log.lines().filter(|line| query.is_empty() || line.to_lowercase().contains(&query)).collect();
        if !query.is_empty() {
            let count = i18n::tf("{count} matching lines", &[("count", &lines.len().to_string())]);
            let status = ui.label(RichText::new(count).small().color(tokens.text_secondary));
            ui.ctx().accesskit_node_builder(status.id, |node| node.set_live(egui::accesskit::Live::Polite));
        }
        ui.add_space(theme::spacing::XS);
        let row = ui.text_style_height(&fonts::code_small());
        let font = ui.style().text_styles.get(&fonts::code_small()).cloned().unwrap_or_default();
        let mark = theme::pdf_search(ui);
        ScrollArea::both().id_salt("raw-log").auto_shrink([false, false]).show_rows(ui, row, lines.len(), |ui, range| {
            for line in &lines[range] {
                let job = log_line_job(line, &query, &font, tokens.text_secondary, mark);
                ui.add(egui::Label::new(job).extend());
            }
        });
    }

    pub(crate) fn show_log_cards(&mut self, ui: &mut Ui) {
        let diagnostics = self.session.diagnostics().to_vec();
        let count = |severity: Severity| diagnostics.iter().filter(|diagnostic| diagnostic.severity == severity).count();
        ui.add_space(theme::spacing::SM);
        ui.horizontal(|ui| {
            // Problems as cards, or the compiler's own log.
            let views = [Entry::new(false, i18n::t("Problems")), Entry::new(true, i18n::t("Raw log"))];
            components::segmented(ui, i18n::t("Log view"), &mut self.log_raw, &views);
            if self.log_raw {
                copy_log_button(ui, self.session.log_text());
            }
        });
        if self.log_raw {
            self.show_raw_log(ui);
            return;
        }
        if !diagnostics.is_empty() {
            let filters = [
                Entry::new(LogFilter::All, format!("{} {}", i18n::t("All"), diagnostics.len())),
                Entry::new(LogFilter::Errors, format!("{} {}", i18n::t("Errors"), count(Severity::Error))),
                Entry::new(LogFilter::Warnings, format!("{} {}", i18n::t("Warnings"), count(Severity::Warning))),
                Entry::new(LogFilter::Info, format!("{} {}", i18n::t("Info"), count(Severity::Info))),
            ];
            if ui.available_width() >= 384.0 {
                components::segmented(ui, i18n::t("Problem filter"), &mut self.log_filter, &filters);
            } else {
                components::select(ui, i18n::t("Problem filter"), &mut self.log_filter, &filters);
            }
        }
        ui.add_space(theme::spacing::XS);
        let shown: Vec<(usize, &pho_typeset_log::Diagnostic)> =
            diagnostics.iter().enumerate().filter(|(_, diagnostic)| self.log_filter.matches(diagnostic.severity)).collect();
        let mut clicked = None;
        ScrollArea::vertical().id_salt("build-log").auto_shrink([false, false]).show(ui, |ui| {
            if diagnostics.is_empty() {
                components::empty_state(ui, icons::CHECK, i18n::t("No problems"), i18n::t("No diagnostics. Compile to check the document."), None);
            } else if shown.is_empty() {
                components::empty_state(ui, icons::CHECK, i18n::t("Nothing here"), i18n::t("No logs at this level."), None);
            }
            let mut nav = widgets::KeyNav::default();
            for (index, diagnostic) in shown {
                let tone = match diagnostic.severity {
                    Severity::Error => components::Tone::Bad,
                    Severity::Warning => components::Tone::Warn,
                    _ => components::Tone::Neutral,
                };
                let place = diagnostic.file.as_ref().map(|file| format!("{file}:{}", diagnostic.line.unwrap_or(0)));
                // The whole card opens the source and explains the problem.
                let response = components::problem_card(
                    ui,
                    ui.scope_id().with(("problem", index)),
                    i18n::t(diagnostic.severity.label()),
                    tone,
                    place.as_deref(),
                    &diagnostic.message,
                    diagnostic.detail.as_deref(),
                );
                nav.add(&response, None, None);
                if response.clicked()
                    && let (Some(file), Some(line)) = (&diagnostic.file, diagnostic.line)
                {
                    clicked = Some((file.clone(), line, index));
                }
                ui.add_space(theme::spacing::SM);
            }
            nav.finish(ui);
        });
        if let Some((file, line, index)) = clicked
            && let Some(project) = self.session.project()
        {
            let path = Path::new(&file);
            let path = if path.is_absolute() { path.to_path_buf() } else { project.root().join(path) };
            if project.contains(&path) {
                self.open_file_at(&path, line);
                self.explain_diagnostic(index);
            }
        }
    }

    /// The engine is the only production authority for uncertain canonical
    /// artifact publication; the test seam substitutes this boolean only.
    pub(crate) fn pdf_publication_unverified(&self) -> bool {
        #[cfg(test)]
        if let Some(tainted) = crate::TEST_PDF_PUBLICATION_UNVERIFIED.get() {
            return tainted;
        }
        self.session.build_publication_unverified()
    }

    /// Keep accepted old pixels readable, but synchronously retire every
    /// current-PDF authority on partial/uncertain publication. The engine's
    /// sticky state is checked on every relevant route, not just the toast.
    pub(crate) fn sync_pdf_publication_taint(&mut self) -> bool {
        if !self.pdf_publication_unverified() {
            self.pdf_publication_taint_handled = false;
            return false;
        }
        let first = !self.pdf_publication_taint_handled;
        let pending = self.pending_pdf_load.take().is_some();
        if first || pending {
            self.pdf.retire_current_authority();
        }
        self.pdf_publication_taint_handled = true;
        self.cancel_pdf_worker();
        self.pdf_inspection = None;
        self.pdf_validation = None;
        self.pdf_session_built = false;
        self.pdf_input_evidence = None;
        self.clear_slide_notes();
        self.pdf_freshness = if self.loaded_pdf.is_some() { PdfFreshness::Outdated } else { PdfFreshness::Unknown };
        self.pdf_load_notice = Some(i18n::t("PDF publication could not be verified. Compile again.").to_owned());

        // Keyed access also invalidates a dialog behind another host dialog.
        // Do not drop its unrelated source issues, choices or unsaved text.
        if let Some(dialogs::AppDialog::Preflight { issues, pdf, has_pdf, pdf_validation, pdf_busy, pdf_progress, .. }) =
            self.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("preflight"))
        {
            *pdf = None;
            *has_pdf = false;
            *pdf_validation = None;
            *pdf_busy = false;
            *pdf_progress = None;
            // Do not infer provenance from a missing file or translated text.
            // Remove old PDF findings and replace the warning in the current language.
            issues.retain(|issue| issue.origin == dialogs::PreflightIssueOrigin::Source);
            issues.push(dialogs::PreflightIssue {
                origin: dialogs::PreflightIssueOrigin::PublicationWarning,
                message: i18n::t("Previous PDF checks are stale. Compile again and reopen Submission check.").to_owned(),
                file: None,
                line: 0,
                rule: None,
                line_range: None,
            });
        }
        if let Some(dialogs::AppDialog::PdfAnnotation { stale, .. }) =
            self.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id(dialogs::PDF_ANNOTATION))
        {
            *stale = true;
        }
        true
    }

    pub(crate) fn clear_pdf_preview(&mut self) {
        self.invalidate_presenter();
        self.cancel_pdf_worker();
        self.pending_pdf_load = None;
        self.pdf_load_notice = None;
        if !self.pdf_publication_unverified() {
            self.pdf_publication_taint_handled = false;
        }
        self.pdf.clear();
        self.loaded_pdf = None;
        self.loaded_pdf_file = None;
        self.loaded_pdf_fingerprint = None;
        self.pdf_freshness = PdfFreshness::Unknown;
        self.pdf_session_built = false;
        self.pdf_input_evidence = None;
        self.pdf_inspection = None;
        self.pdf_validation = None;
    }

    pub(crate) fn cancel_pending_pdf_load(&mut self) {
        if self.pending_pdf_load.take().is_some() {
            self.pdf.cancel_load();
            self.pdf_load_notice = Some(i18n::t("PDF loading cancelled.").to_owned());
            self.refresh_pdf_freshness();
        }
    }

    pub(crate) fn load_pdf(&mut self) {
        self.request_pdf_load(None, true);
    }

    pub(crate) fn load_built_pdf(&mut self) {
        let evidence = self.session.take_accepted_build_evidence().map(|receipt| receipt.into_parts());
        self.request_pdf_load(evidence, false);
    }

    fn request_pdf_load(&mut self, evidence: Option<(u64, BuildInputEvidence)>, disk_only: bool) {
        if self.sync_pdf_publication_taint() {
            return;
        }
        if self.session.project().is_none() {
            self.clear_pdf_preview();
            return;
        }
        // Only a successful accepted owner provides a receipt. Manual disk reloads
        // and stale/failed candidates never acquire a running request's provenance.
        self.clear_slide_notes();
        self.cancel_pdf_worker();
        self.pdf_inspection = None;
        self.pdf_validation = None;
        self.pending_pdf_load = None;
        self.pdf.cancel_load();
        self.pdf_load_notice = None;
        let candidate = if disk_only { self.session.pin_unverified_disk_preview_pdf() } else { self.session.pin_preview_pdf() };
        match candidate {
            Ok(Some(file)) => {
                let produced_by_build = evidence.is_some() && file.session_built();
                let file = Arc::new(file);
                let generation = self.pdf.load_file(file.clone());
                self.pending_pdf_load =
                    Some(PendingPdfLoad { generation, file, produced_by_build, build_evidence: if produced_by_build { evidence } else { None } });
            }
            Ok(None) if self.loaded_pdf.is_none() => {
                self.clear_pdf_preview();
                return;
            }
            Ok(None) => {
                self.pdf_load_notice = Some(i18n::t("The PDF is no longer available.").to_owned());
            }
            Err(error) => {
                self.pdf_load_notice = Some(i18n::tf("Could not load PDF: {error}", &[("error", &error.to_string())]));
            }
        }
        self.refresh_pdf_freshness();
    }

    /// Poll even when the preview pane is hidden; only the exact pending candidate
    /// can publish the loaded-file authority and accepted raster generation.
    pub(crate) fn poll_pdf_load(&mut self, ctx: &egui::Context) {
        // A successful project switch may have invalidated the auxiliary
        // window without an egui context; request its Close before adopting
        // any new render generation.
        self.flush_presenter_close(ctx);
        if self.sync_pdf_publication_taint() {
            return;
        }
        let result = self.pdf.take_file_result(ctx);
        if let Some(result) = result
            && let Some(pending) = self.pending_pdf_load.take()
        {
            let valid = result.generation == pending.generation && result.file.as_ref().is_some_and(|file| Arc::ptr_eq(file, &pending.file));
            let error = if valid {
                result.error.clone().or_else(|| pending.file.verify_intended(&self.session).err().map(|error| error.to_string()))
            } else {
                Some(i18n::t("The PDF preview changed; load it again.").to_owned())
            };
            if let Some(error) = error {
                self.pdf.cancel_load();
                self.pdf_load_notice = Some(i18n::tf("Could not load PDF: {error}", &[("error", &error)]));
            } else {
                let follow_presenter = self.presenter_matches_accepted();
                // Even a defensive mismatch outside the normal successful
                // release path must revoke the old window before adoption.
                if self.presenter.is_some() && !follow_presenter {
                    self.stop_presenting(ctx);
                }
                let accepted_generation = result.generation;
                self.loaded_pdf = Some(pending.file.path().to_owned());
                self.loaded_pdf_fingerprint = Some(result.fingerprint.clone());
                self.loaded_pdf_file = Some(pending.file);
                self.pdf_session_built = pending.produced_by_build;
                self.pdf_input_evidence = pending.build_evidence;
                self.pdf_load_notice = None;
                self.clear_slide_notes();
                self.pdf.accept_load(result);
                self.follow_presenter_acceptance(follow_presenter, accepted_generation);
                self.pdf_freshness_revision = self.session.revision();
            }
            self.refresh_pdf_freshness();
            ctx.request_repaint();
        }
        if self.pending_pdf_load.is_some() {
            if self.pdf.worker_closed() {
                self.pending_pdf_load = None;
                self.pdf.cancel_load();
                self.pdf_load_notice = Some(i18n::t("The PDF preview worker stopped. Reopen the application.").to_owned());
                self.refresh_pdf_freshness();
            } else {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
        }
    }

    /// The old rendered preview may remain visible during failure or cancellation.
    /// Actions reading bytes must independently check its still-current actual file.
    pub(crate) fn can_export_preview(&self) -> bool {
        !self.pdf_publication_unverified()
            && self.pending_pdf_load.is_none()
            && self.loaded_pdf_file.as_ref().is_some_and(|file| file.verify_session(&self.session).is_ok())
    }

    pub(crate) fn loaded_pdf_is_current_file(&self) -> bool {
        !self.pdf_publication_unverified()
            && self.pending_pdf_load.is_none()
            && self.loaded_pdf_file.as_ref().is_some_and(|file| file.verify_session(&self.session).is_ok())
    }

    pub(crate) fn cancel_pdf_worker(&mut self) {
        if let Some(worker) = self.pdf_worker.take() {
            worker.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub(crate) fn current_pdf_key(&self) -> Option<crate::editor::PdfCacheKey> {
        if !self.loaded_pdf_is_current_file() {
            return None;
        }
        Some(crate::editor::PdfCacheKey { path: self.loaded_pdf.clone()?, fingerprint: self.loaded_pdf_fingerprint.clone()? })
    }

    pub(crate) fn start_pdf_worker(&mut self, key: crate::editor::PdfCacheKey, profile: Option<String>) {
        if self.current_pdf_key().as_ref() != Some(&key) {
            return;
        }
        let Some(file) = self.loaded_pdf_file.clone() else { return };
        self.cancel_pdf_worker();
        self.pdf_worker_seq = self.pdf_worker_seq.wrapping_add(1);
        let id = self.pdf_worker_seq;
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stage = Arc::new(std::sync::atomic::AtomicU8::new(0));
        let (tx, rx) = std::sync::mpsc::channel();
        let worker_key = key.clone();
        let worker_cancel = cancel.clone();
        let worker_stage = stage.clone();
        let worker_profile = profile.clone();
        let spawned = std::thread::Builder::new().name("pdf-analysis".into()).spawn(move || {
            let result = crate::editor::analyze_pdf(&file, &worker_key, worker_profile.as_deref(), &worker_cancel, &worker_stage);
            let _ = tx.send(result);
        });
        if let Err(error) = spawned {
            self.notify_error(i18n::tf("Could not start PDF analysis: {error}", &[("error", &error.to_string())]));
            return;
        }
        self.pdf_worker = Some(PdfWorker { id, key, profile, cancel, stage, rx });
    }

    pub(crate) fn pdf_worker_progress_text(&self) -> Option<String> {
        let worker = self.pdf_worker.as_ref()?;
        let stage = worker.stage.load(std::sync::atomic::Ordering::Relaxed);
        Some(
            match stage {
                0 => i18n::t("Reading PDF…"),
                1 => i18n::t("Inspecting PDF…"),
                _ => i18n::t("Validating PDF…"),
            }
            .to_owned(),
        )
    }

    fn update_preflight_pdf(&mut self, inspection: &crate::editor::PdfInspection, validation: Option<&crate::editor::PdfValidation>) {
        if let Some(dialogs::AppDialog::Preflight { issues, pdf, pdf_validation, pdf_busy, pdf_progress, .. }) =
            self.dialogs.get_mut::<dialogs::AppDialog>()
        {
            *pdf = inspection.report.clone();
            for note in &inspection.notes {
                if !issues.iter().any(|issue| issue.origin == dialogs::PreflightIssueOrigin::Pdf && &issue.message == note) {
                    issues.push(dialogs::PreflightIssue {
                        origin: dialogs::PreflightIssueOrigin::Pdf,
                        message: note.clone(),
                        file: None,
                        line: 0,
                        rule: None,
                        line_range: None,
                    });
                }
            }
            if let Some(validation) = validation {
                *pdf_validation = Some(validation.clone());
            }
            *pdf_busy = false;
            *pdf_progress = None;
        }
    }

    fn clear_preflight_pdf_busy(&mut self) {
        if let Some(dialogs::AppDialog::Preflight { pdf_busy, pdf_progress, .. }) = self.dialogs.get_mut::<dialogs::AppDialog>() {
            *pdf_busy = false;
            *pdf_progress = None;
        }
    }

    pub(crate) fn poll_pdf_analysis(&mut self, ctx: &egui::Context) {
        if self.sync_pdf_publication_taint() {
            return;
        }
        let Some(worker) = self.pdf_worker.as_ref() else { return };
        match worker.rx.try_recv() {
            Ok(result) => {
                let id = worker.id;
                let key = worker.key.clone();
                let profile = worker.profile.clone();
                self.pdf_worker = None;
                if id != self.pdf_worker_seq || self.current_pdf_key().as_ref() != Some(&key) {
                    self.clear_preflight_pdf_busy();
                    return;
                }
                match result {
                    Some(crate::editor::PdfWorkerResult { inspection, validation, .. }) => {
                        self.pdf_inspection = Some((key.clone(), inspection.clone()));
                        if let Some(profile) = profile.as_ref()
                            && let Some(validation) = validation.as_ref()
                        {
                            self.pdf_validation = Some((key, profile.clone(), validation.clone()));
                        }
                        self.update_preflight_pdf(&inspection, validation.as_ref());
                    }
                    None => self.clear_preflight_pdf_busy(),
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                let progress = self.pdf_worker_progress_text();
                if let Some(dialogs::AppDialog::Preflight { pdf_busy: true, pdf_progress, .. }) = self.dialogs.get_mut::<dialogs::AppDialog>() {
                    *pdf_progress = progress;
                }
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pdf_worker = None;
                self.clear_preflight_pdf_busy();
            }
        }
    }

    /// A build this session is current until the sources or config change; an adopted PDF stays
    /// unverified even if its file is newer.
    pub(crate) fn refresh_pdf_freshness(&mut self) {
        if self.sync_pdf_publication_taint() {
            return;
        }
        if self.pending_pdf_load.is_none()
            && self.pdf_load_notice.is_none()
            && self.loaded_pdf_file.as_ref().is_some_and(|file| file.verify_session(&self.session).is_err())
        {
            self.pdf_load_notice = Some(i18n::t("The PDF preview changed; load it again.").to_owned());
        }
        if self.loaded_pdf.is_none() {
            self.pdf_freshness = PdfFreshness::Unknown;
        } else if self.pending_pdf_load.is_some() || self.pdf_load_notice.is_some() {
            self.pdf_freshness = PdfFreshness::Outdated;
        } else if !self.pdf_session_built {
            self.pdf_freshness = PdfFreshness::Unverified;
        } else {
            // Unsaved buffers are inputs too: the PDF no longer matches what the editor shows.
            let dirty = self.session.documents().iter().any(|document| document.dirty);
            self.pdf_freshness = if dirty {
                PdfFreshness::Outdated
            } else {
                // Only compare complete samples. The request/spawn disagreement
                // and unavailable evidence are sticky for this accepted generation.
                match &self.pdf_input_evidence {
                    Some((_, BuildInputEvidence::Changed)) => PdfFreshness::Outdated,
                    Some((_, BuildInputEvidence::Complete(built))) if !built.is_empty() => match self.session.pdf_source_fingerprint() {
                        Ok(current) if current == *built => PdfFreshness::UpToDate,
                        Ok(_) => PdfFreshness::Outdated,
                        Err(_) => PdfFreshness::InputsUnavailable,
                    },
                    _ => PdfFreshness::InputsUnavailable,
                }
            };
        }
        if self.pdf_freshness != PdfFreshness::UpToDate {
            self.clear_slide_notes();
        }
    }

    pub(crate) fn export_pdf(&mut self, ctx: &egui::Context) {
        if self.current_pdf_key().is_none() {
            self.notify_error(i18n::t("The PDF preview changed; load it again."));
            return;
        }
        // The cached value can be up to a second old; decide on current metadata.
        self.refresh_pdf_freshness();
        if self.pdf_freshness != PdfFreshness::UpToDate {
            // An older PDF may still be exported deliberately, but not silently.
            self.confirm(ctx, Confirmation::ExportStalePdf { generation: self.pdf.display_generation() });
            return;
        }
        self.export_pdf_now();
    }

    pub(crate) fn export_pdf_now(&mut self) {
        let Some(key) = self.current_pdf_key() else {
            self.notify_error(i18n::t("The PDF preview changed; load it again."));
            return;
        };
        let source = key.path.clone();
        let Some(file) = self.loaded_pdf_file.clone() else { return };
        let name = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "document.pdf".into());
        let Some(target) =
            rfd::FileDialog::new().set_title(i18n::t("Export PDF")).set_file_name(name).add_filter(i18n::t("PDF"), &["pdf"]).save_file()
        else {
            return;
        };
        if target == source {
            return;
        }
        let copied = (|| -> std::io::Result<()> {
            if self.current_pdf_key().as_ref() != Some(&key) {
                return Err(std::io::Error::other(i18n::t("The PDF preview changed; load it again.")));
            }
            let bytes = file.read(|| false)?.ok_or_else(|| std::io::Error::other("PDF read cancelled"))?;
            if crate::editor::pdf_content_fingerprint(&bytes) != key.fingerprint || self.current_pdf_key().as_ref() != Some(&key) {
                return Err(std::io::Error::other(i18n::t("The PDF preview changed; load it again.")));
            }
            write_pdf_export(&file, &target, &bytes)
        })();
        match copied {
            Ok(_) => self.notify(i18n::tf("Exported PDF to {path}", &[("path", &target.display().to_string())])),
            Err(error) => self.notify_error(i18n::tf("Could not export the PDF: {error}", &[("error", &error.to_string())])),
        }
    }

    /// SyncTeX only maps a PDF built from the sources on disk, with no unsaved edits.
    fn sync_ready(&mut self) -> bool {
        self.refresh_pdf_freshness();
        if self.pdf_freshness == PdfFreshness::UpToDate && self.loaded_pdf_is_current_file() {
            return true;
        }
        self.notify_error(i18n::t("SyncTeX is unavailable for a PDF that is not current"));
        false
    }

    /// An auxiliary view may follow accepted replacement bytes only within
    /// its already authorized project/main. It cannot invent file authority.
    fn presenter_matches_accepted(&self) -> bool {
        self.presenter.as_ref().is_some_and(|run| {
            !self.quit_approved
                && self.screen == Screen::Editor
                && self.history_view.is_none()
                && run.file.verify_project_session(&self.session).is_ok()
                && self.loaded_pdf_file.as_ref().is_some_and(|file| Arc::ptr_eq(file, &run.file))
                && self.loaded_pdf.as_deref() == Some(run.file.path())
                && self.loaded_pdf_fingerprint.as_ref() == Some(&run.fingerprint)
                && self.pdf.display_generation() == run.generation
                && self.pdf.page_count() > 0
        })
    }

    fn follow_presenter_acceptance(&mut self, was_authorized: bool, generation: u64) {
        if self.presenter.is_none() {
            return;
        }
        if was_authorized
            && self.pdf.display_generation() == generation
            && let (Some(file), Some(fingerprint), Some(run)) =
                (self.loaded_pdf_file.as_ref(), self.loaded_pdf_fingerprint.as_ref(), self.presenter.as_mut())
            && file.verify_project_session(&self.session).is_ok()
        {
            run.file = file.clone();
            run.fingerprint.clone_from(fingerprint);
            run.generation = generation;
        } else {
            self.invalidate_presenter();
        }
    }

    /// Opens the existing fullscreen presenter only on an explicit action and
    /// an actually checked accepted PDF. A checked adopted/stale source PDF
    /// remains eligible with its visible freshness warning.
    pub(crate) fn start_presenting(&mut self, ctx: &egui::Context) {
        if self.presenter.is_some() {
            if self.presenter_matches_accepted() {
                return;
            }
            self.stop_presenting(ctx);
        }
        if self.screen != Screen::Editor || self.history_view.is_some() || self.lifecycle_blocked() {
            return;
        }
        if self.pdf.page_count() == 0 || self.loaded_pdf.is_none() {
            self.notify_error(i18n::t("Compile the project before presenting"));
            return;
        }
        // Use the existing freshness check at explicit open, rather than the
        // previous frame's status when deciding the first presented notice.
        self.refresh_pdf_freshness();
        if self.pdf_load_notice.is_some() || self.current_pdf_key().is_none() {
            self.notify_error(i18n::t("The PDF preview changed; load it again."));
            return;
        }
        let (Some(file), Some(fingerprint), Some(serial)) =
            (self.loaded_pdf_file.clone(), self.loaded_pdf_fingerprint.clone(), self.presenter_serial.checked_add(1))
        else {
            return;
        };
        let viewport = presenter_viewport_id(serial);
        if viewport == egui::ViewportId::ROOT {
            return;
        }
        self.presenter_serial = serial;
        self.presenter = Some(PresenterRun {
            viewport,
            file,
            fingerprint,
            generation: self.pdf.display_generation(),
            submitted: false,
            root_text_candidates: Vec::new(),
        });
        self.refresh_slide_notes();
    }

    /// Invalidate authority synchronously, even on transitions that do not
    /// have a UI context. A submitted run was preceded by a flush, so at most
    /// one submitted viewport can ever be waiting for its Close command.
    pub(crate) fn invalidate_presenter(&mut self) {
        if let Some(run) = self.presenter.take()
            && run.submitted
        {
            self.presenter_close_pending = Some(run.viewport);
        }
        self.clear_slide_notes();
    }

    pub(crate) fn flush_presenter_close(&mut self, ctx: &egui::Context) {
        if let Some(viewport) = self.presenter_close_pending.take() {
            ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::Close);
        }
    }

    pub(crate) fn stop_presenting(&mut self, ctx: &egui::Context) {
        self.invalidate_presenter();
        self.flush_presenter_close(ctx);
    }

    /// Close only the captured open, never an unrelated later Presenter.
    pub(crate) fn close_presenter_viewport(&mut self, ctx: &egui::Context, viewport: egui::ViewportId) {
        if self.presenter.as_ref().is_some_and(|run| run.viewport == viewport) {
            self.stop_presenting(ctx);
        }
    }

    /// Old accepted bytes may remain on the display within the same project,
    /// but are never labelled current while a replacement is pending/failed.
    fn presenter_warning(&self) -> Option<&'static str> {
        if self.pdf_publication_unverified() {
            return Some(i18n::t("PDF publication could not be verified. Showing the previous PDF preview; compile again."));
        }
        if self.pending_pdf_load.is_some()
            || self.pdf_load_notice.is_some()
            || self.loaded_pdf_file.as_ref().is_none_or(|file| file.verify_session(&self.session).is_err())
        {
            return Some(i18n::t("Showing the previous PDF preview."));
        }
        match self.pdf_freshness {
            PdfFreshness::Unverified => Some(i18n::t("This PDF was found on disk; compile to verify it matches the sources.")),
            PdfFreshness::InputsUnavailable | PdfFreshness::Unknown => {
                Some(i18n::t("Could not verify all PDF source inputs. Resolve scan or read errors and compile again if needed."))
            }
            PdfFreshness::Outdated => Some(i18n::t("The sources changed after this PDF was built. Compile again.")),
            PdfFreshness::UpToDate
                if self.pdf_freshness_due.is_some()
                    || self.pdf_freshness_revision != self.session.revision()
                    || self.session.documents().iter().any(|document| document.dirty) =>
            {
                Some(i18n::t("The sources changed after this PDF was built. Compile again."))
            }
            PdfFreshness::UpToDate => None,
        }
    }

    /// The separate presenter window: same existing fullscreen renderer and
    /// navigation. Bind each callback to the exact owned open.
    pub(crate) fn show_presenter_window(&mut self, ctx: &egui::Context) {
        self.flush_presenter_close(ctx);
        if self.presenter.is_none() {
            return;
        }
        if !self.presenter_matches_accepted() {
            self.stop_presenting(ctx);
            return;
        }
        let Some(run) = self.presenter.as_mut() else { return };
        run.submitted = true;
        let viewport = run.viewport;
        let builder = egui::ViewportBuilder::default().with_title(i18n::t("Presenter")).with_fullscreen(true);
        ctx.show_viewport_immediate(viewport, builder, |ui, _class| {
            if self.presenter.as_ref().is_none_or(|run| run.viewport != viewport) {
                return;
            }
            // Embedded/headless fallback runs in the root input context:
            // a root native Close or key must not be mistaken for child input.
            let owns_input = ui.ctx().viewport_id() == viewport;
            if owns_input && ui.input(|input| input.viewport().close_requested()) {
                self.close_presenter_viewport(ui.ctx(), viewport);
                return;
            }
            if !self.presenter_matches_accepted() {
                self.close_presenter_viewport(ui.ctx(), viewport);
                return;
            }
            if owns_input {
                self.presenter_child_keys(ui.ctx(), viewport);
            } else {
                self.refresh_slide_notes();
            }
            if self.presenter.as_ref().is_none_or(|run| run.viewport != viewport) {
                return;
            }
            // Keep the notice outside the page painter's own fill. The clean
            // current-PDF path retains the exact existing full-screen layout.
            if let Some(warning) = self.presenter_warning() {
                let response = ui.label(RichText::new(warning).color(theme::warning(ui)));
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                let remaining = ui.available_rect_before_wrap();
                ui.scope_builder(egui::UiBuilder::new().max_rect(remaining), |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(remaining));
                    self.pdf.present(ui, self.slide_notes.as_deref(), self.slide_overlay);
                });
            } else {
                self.pdf.present(ui, self.slide_notes.as_deref(), self.slide_overlay);
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn presenter_open_id(&self) -> Option<egui::ViewportId> {
        self.presenter.as_ref().map(|run| run.viewport)
    }

    #[cfg(test)]
    pub(crate) fn presenter_accepted_generation(&self) -> Option<u64> {
        self.presenter.as_ref().map(|run| run.generation)
    }

    #[cfg(test)]
    pub(crate) fn presenter_status_for_test(&self) -> Option<&'static str> {
        self.presenter_warning()
    }

    /// A root text field or higher-priority control owns its own Escape,
    /// including plain egui TextEdit fields that leave the raw key available.
    fn presenter_root_cancel_blocked(&self, ctx: &egui::Context) -> bool {
        self.lifecycle_blocked()
            || self.dialog_open()
            || self.palette.is_open()
            || egui::Popup::is_any_open(ctx)
            || ctx.text_edit_focused()
            || self.presenter.as_ref().is_some_and(|run| {
                // Egui's begin-pass clears focus on unfiltered Escape before
                // App::ui. had_focus_last_frame identifies the actual widget
                // that owned the input, even if it has already lost focus.
                ctx.memory(|memory| run.root_text_candidates.iter().any(|id| memory.had_focus_last_frame(*id)))
            })
            || pho_ui::runtime::focus::focused_rec(ctx).is_some_and(|rec| {
                rec.stop.text
                    || matches!(
                        rec.stop.keys.owner,
                        pho_behavior::OwnerClass::Text
                            | pho_behavior::OwnerClass::Recorder
                            | pho_behavior::OwnerClass::Popup
                            | pho_behavior::OwnerClass::PassivePopup
                            | pho_behavior::OwnerClass::Menu
                            | pho_behavior::OwnerClass::Dialog
                    )
            })
    }

    /// Capture the root's eligible open before controls run. A Cancel that
    /// dismisses a modal, palette, popup or text field must not spill into
    /// Presenter merely because those controls are gone at the end of the pass.
    pub(crate) fn presenter_root_escape_owner(&self, ctx: &egui::Context) -> Option<egui::ViewportId> {
        if ctx.viewport_id() != egui::ViewportId::ROOT || self.presenter_root_cancel_blocked(ctx) {
            return None;
        }
        self.presenter.as_ref().map(|run| run.viewport)
    }

    /// Consume precisely a fresh modifier-free Escape, whether the toolkit
    /// routed it as Cancel or egui retained the raw event. Drain both forms
    /// without acting twice. Do not consume another widget's key early.
    fn take_presenter_cancel(ctx: &egui::Context) -> bool {
        let raw = ctx.input_mut(|input| {
            let Some(index) = input.events.iter().position(|event| {
                matches!(event, egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat: false, modifiers, .. } if modifiers.is_none())
            }) else { return false };
            input.events.remove(index);
            true
        });
        let intent = pho_ui::runtime::keys::escape_mods(ctx).is_some_and(|mods| mods.is_none())
            && pho_ui::runtime::keys::with_window_intents(ctx, false, |intents| intents.take(pho_behavior::Intent::Cancel));
        raw || intent
    }

    pub(crate) fn finish_presenter_root_escape(&mut self, ctx: &egui::Context, owner: Option<egui::ViewportId>) {
        if let Some(viewport) = owner
            && self.presenter_root_escape_owner(ctx) == Some(viewport)
            && Self::take_presenter_cancel(ctx)
        {
            self.close_presenter_viewport(ctx, viewport);
        }
    }

    /// Record only root-pass text candidate IDs, never text or focus state.
    /// Egui may assign focus during end-pass navigation; retaining the
    /// painted candidate IDs lets the next pass identify that actual owner.
    /// Replace on each root pass and discard with the Presenter open.
    pub(crate) fn remember_presenter_root_text_candidates(&mut self, ctx: &egui::Context) {
        if ctx.viewport_id() == egui::ViewportId::ROOT
            && let Some(run) = &mut self.presenter
        {
            // Code and Visual use the custom LineEditor, whose interactive
            // widget has TextEditState but does not set egui's text flag.
            // Admit only the exact active source ID if painted as a live
            // candidate this pass; a cached or hidden editor cannot own it.
            let source_id =
                self.editor_id.as_ref().and_then(|(path, id)| self.session.active_document().filter(|doc| &doc.path == path).map(|_| *id));
            run.root_text_candidates.clear();
            ctx.memory(|memory| {
                run.root_text_candidates.extend(
                    memory
                        .focus_candidates()
                        .iter()
                        .filter(|candidate| candidate.text || Some(candidate.id) == source_id)
                        .map(|candidate| candidate.id),
                )
            });
        }
    }

    /// A focused owned child has separate input authority. Its explicit
    /// Escape may close only that Presenter even while root is confirming a
    /// dirty release. It cannot answer or cancel the root confirmation.
    pub(crate) fn presenter_child_keys(&mut self, ctx: &egui::Context, viewport: egui::ViewportId) {
        if ctx.viewport_id() != viewport || self.presenter.as_ref().is_none_or(|run| run.viewport != viewport) {
            return;
        }
        if !self.presenter_matches_accepted() || Self::take_presenter_cancel(ctx) {
            self.close_presenter_viewport(ctx, viewport);
            return;
        }
        self.presenter_page_keys(ctx);
    }

    /// Existing page keys: arrows/Page keys/Space move, Home/End jump.
    /// Root Escape is handled exclusively in the post-controls arbiter.
    pub(crate) fn presenter_page_keys(&mut self, ctx: &egui::Context) {
        if !self.presenter_matches_accepted() {
            self.stop_presenting(ctx);
            return;
        }
        if self.lifecycle_blocked() {
            self.refresh_slide_notes();
            return;
        }
        let key = |key: egui::Key| ctx.input(|input| input.key_pressed(key));
        if key(egui::Key::ArrowRight) || key(egui::Key::PageDown) || key(egui::Key::Space) {
            self.pdf.next_page();
        } else if key(egui::Key::ArrowLeft) || key(egui::Key::PageUp) {
            self.pdf.previous_page();
        } else if key(egui::Key::Home) {
            self.pdf.go_to_page(1);
        } else if key(egui::Key::End) {
            self.pdf.go_to_page(self.pdf.page_count());
        }
        self.refresh_slide_notes();
        ctx.request_repaint();
    }

    pub(crate) fn clear_slide_notes(&mut self) {
        self.slide_notes = None;
        self.slide_overlay = None;
    }

    /// Existing freshness checks already rescan the source at the build/idle
    /// boundary. Do not map a previous generation, unverified/adopted file,
    /// pending/failed load, or an edit waiting for that check through the
    /// session's current SyncTeX index.
    fn presenter_notes_allowed(&self) -> bool {
        !self.pdf_publication_unverified()
            && self.presenter_matches_accepted()
            && self.pending_pdf_load.is_none()
            && self.pdf_load_notice.is_none()
            && self.pdf_session_built
            && self.pdf_freshness == PdfFreshness::UpToDate
            && self.pdf_freshness_due.is_none()
            && self.pdf_freshness_revision == self.session.revision()
            && !self.session.documents().iter().any(|document| document.dirty)
            && self.loaded_pdf_file.as_ref().is_some_and(|file| file.session_built() && file.verify_intended(&self.session).is_ok())
    }

    /// Notes for the frame SyncTeX maps to the visible accepted page, if any.
    pub(crate) fn refresh_slide_notes(&mut self) {
        self.clear_slide_notes();
        if !self.presenter_notes_allowed() {
            return;
        }
        let Some((page, x, y)) = self.pdf.presenter_anchor() else { return };
        let Ok(value) = self.session.execute("slides.notes", &serde_json::json!({ "page": page, "x": x, "y": y })) else { return };
        self.slide_notes = value["notes"]
            .as_array()
            .map(|notes| notes.iter().filter_map(|note| note.as_str()).collect::<Vec<_>>().join("\n"))
            .filter(|notes| !notes.is_empty());
        let pages = self.pdf.page_count();
        self.slide_overlay =
            self.session.execute("slides.overlays", &serde_json::json!({ "page": page, "pages": pages, "x": x, "y": y })).ok().and_then(|value| {
                let count = value["count"].as_u64()? as u32;
                let index = value["index"].as_u64()? as u32;
                (count > 1).then_some((index, count))
            });
    }

    fn open_sync_inverse(&mut self, page: u32, x: f32, y: f32) {
        match self.session.sync_inverse(page, x, y) {
            SyncResult::Found(point) => self.open_file_at(&point.file, point.line),
            other => self.notify_error(i18n::t(sync_failure_message(&other))),
        }
    }

    pub(crate) fn sync_forward(&mut self) {
        if !self.sync_ready() {
            return;
        }
        let Some(document) = self.session.active_document() else {
            self.notify_error(i18n::t("No file is open"));
            return;
        };
        let path = document.path.clone();
        let line = self.cursor.0;
        match self.session.sync_forward(&path, line) {
            SyncResult::Found(point) => {
                self.pdf.set_highlight(point.page, point.x, point.y);
                self.notify(i18n::tf("PDF page {page}", &[("page", &point.page.to_string())]));
            }
            other => self.notify_error(i18n::t(sync_failure_message(&other))),
        }
    }
}

fn sync_failure_message<T>(result: &SyncResult<T>) -> &'static str {
    match result {
        SyncResult::IndexMissing => "SyncTeX index is unavailable; compile the project again",
        SyncResult::NoRecordForFile => "This file has no typeset SyncTeX entries",
        SyncResult::NoRecordForPage => "This PDF page has no SyncTeX source entries",
        SyncResult::Found(_) => "SyncTeX lookup failed",
    }
}

/// Never request an empty clipboard write from the idle/empty Raw log.
/// Whitespace-only and all other nonempty logs remain exact, copyable text.
fn copy_log_button(ui: &mut Ui, log: &str) {
    let (kind, density) = (components::Kind::Ghost, components::Density::Compact);
    let available = !log.is_empty();
    let button = components::button_with(ui, i18n::t("Copy log"), kind, None, density, available);
    if available && button.clicked() {
        ui.ctx().copy_text(log.to_owned());
    }
}

/// A log line with every occurrence of `query` (lower case; empty for none) on the search fill.
/// Matching ignores case by comparing lower-cased text where it keeps byte offsets (ASCII and
/// most scripts); a line whose lower case changes length is shown without marks.
fn log_line_job(line: &str, query: &str, font: &egui::FontId, color: egui::Color32, mark: egui::Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let plain = egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    let marked = egui::TextFormat { background: mark, ..plain.clone() };
    let lower = line.to_lowercase();
    if query.is_empty() || lower.len() != line.len() {
        job.append(line, 0.0, plain);
        return job;
    }
    let mut at = 0;
    for (start, found) in lower.match_indices(query) {
        if !line.is_char_boundary(start) || !line.is_char_boundary(start + found.len()) {
            continue;
        }
        job.append(&line[at..start], 0.0, plain.clone());
        job.append(&line[start..start + found.len()], 0.0, marked.clone());
        at = start + found.len();
    }
    job.append(&line[at..], 0.0, plain);
    job
}

#[test]
fn pdf_reads_refuse_non_regular_and_oversized_paths() {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("main.pdf");
    std::fs::write(dir.path().join("main.tex"), b"source").unwrap();
    let mut app = PhoTypesetApp::empty();
    app.autosave = false;
    assert!(app.open_project(dir.path().into(), None, false));
    assert!(app.pending_pdf_load.is_none());
    assert!(app.pdf_load_notice.is_none());
    std::fs::File::create(&pdf).unwrap().set_len(pho_typeset_engine::pdf_preview::PDF_PREVIEW_LIMIT + 1).unwrap();
    app.load_pdf();
    assert!(app.pending_pdf_load.is_none() && app.pdf_load_notice.is_some());
    assert!(app.loaded_pdf.is_none());
    std::fs::remove_file(&pdf).unwrap();
    std::fs::create_dir(&pdf).unwrap();
    app.load_pdf();
    assert!(app.pending_pdf_load.is_none() && app.pdf_load_notice.is_some());
    std::fs::remove_dir(&pdf).unwrap();
    #[cfg(unix)]
    {
        rustix::fs::mkfifoat(rustix::fs::CWD, &pdf, rustix::fs::Mode::RUSR).unwrap();
        app.load_pdf();
        assert!(app.pending_pdf_load.is_none() && app.pdf_load_notice.is_some());
        assert!(app.loaded_pdf.is_none());
    }
}

#[test]
fn log_search_marks_every_match_ignoring_case() {
    let font = egui::FontId::monospace(12.0);
    let job = log_line_job("Error: undefined error here", "error", &font, egui::Color32::GRAY, egui::Color32::YELLOW);
    let marked: Vec<&str> = job
        .sections
        .iter()
        .filter(|section| section.format.background == egui::Color32::YELLOW)
        .map(|section| &job.text[section.byte_range.start.0..section.byte_range.end.0])
        .collect();
    assert_eq!(marked, vec!["Error", "error"]);
    assert_eq!(job.text, "Error: undefined error here");
}

/// Standalone kit component input only: no Session, compiler, fabricated
/// report, native clipboard or provider. The real Copy button must retain
/// the entire nonempty payload, including a whitespace-only log.
#[test]
fn vux5_log_copy_r1_nonempty_component_exact_payload() {
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    assert!(i18n::set_language("en"));
    for payload in ["  Synthetic warning\n  second line: đ\r\n", " \n\t"] {
        for pointer in [true, false] {
            let ctx = crate::snapshots::context();
            let mut h = Harness::builder()
                .with_context(ctx)
                .with_size(vec2(420.0, 200.0))
                .with_step_dt(1.0 / 60.0)
                .build_ui_state(|ui, text: &mut String| copy_log_button(ui, text), payload.to_owned());
            for _ in 0..4 {
                crate::fonts::pho_input(&h.ctx);
                h.step();
                assert!(h.output().platform_output.commands.is_empty());
            }
            let button = h.get_by_role_and_label(egui::Role::Button, i18n::t("Copy log"));
            assert!(!button.accesskit_node().is_disabled());
            if pointer {
                button.click();
            } else {
                button.click_accesskit();
            }
            let mut commands = Vec::new();
            for _ in 0..6 {
                crate::fonts::pho_input(&h.ctx);
                h.step();
                commands.extend(h.output().platform_output.commands.iter().cloned());
            }
            assert_eq!(commands, [egui::OutputCommand::CopyText(payload.to_owned())]);
            assert_eq!(h.state(), payload);
            eprintln!(
                "VUX5 LOG COPY R1 NONRUNTIME payload_bytes={} whitespace_only={} pointer={pointer} exact_local_output=true",
                payload.len(),
                payload.chars().all(char::is_whitespace)
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn pdf_export_verified_source_private_permissions_and_no_source_alias() {
    use std::{fs, os::unix::fs::PermissionsExt as _};
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(root.path().join("main.tex"), b"source").unwrap();
    let source = root.path().join("main.pdf");
    let expected = b"%PDF-1.4\nprivate synthetic bytes\n%%EOF\n";
    fs::write(&source, expected).unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
    let mut session = Session::new();
    session.open_project(root.path()).unwrap();
    let pin = session.pin_preview_pdf().unwrap().unwrap();
    let bytes = pin.read(|| false).unwrap().unwrap();

    let fresh = outside.path().join("new.pdf");
    write_pdf_export(&pin, &fresh, &bytes).unwrap();
    assert_eq!(fs::read(&fresh).unwrap(), expected);
    assert_eq!(fs::metadata(&fresh).unwrap().permissions().mode() & 0o777, 0o600);
    let existing = outside.path().join("existing.pdf");
    fs::write(&existing, b"older").unwrap();
    fs::set_permissions(&existing, fs::Permissions::from_mode(0o644)).unwrap();
    write_pdf_export(&pin, &existing, &bytes).unwrap();
    assert_eq!(fs::read(&existing).unwrap(), expected);
    assert_eq!(fs::metadata(&existing).unwrap().permissions().mode() & 0o777, 0o600);

    let alias = outside.path().join("alias.pdf");
    fs::hard_link(&source, &alias).unwrap();
    assert!(write_pdf_export(&pin, &alias, b"must not overwrite the source").is_err());
    let linked = outside.path().join("linked.pdf");
    std::os::unix::fs::symlink(&existing, &linked).unwrap();
    assert!(write_pdf_export(&pin, &linked, b"must not follow a link").is_err());
    let fifo = outside.path().join("pipe.pdf");
    rustix::fs::mkfifoat(rustix::fs::CWD, &fifo, rustix::fs::Mode::RUSR).unwrap();
    assert!(write_pdf_export(&pin, &fifo, &bytes).is_err());
    assert_eq!(fs::read(&source).unwrap(), expected);
    assert_eq!(fs::metadata(&source).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::read(&existing).unwrap(), expected);
}
