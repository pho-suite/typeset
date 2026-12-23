//! The right pane: the PDF preview, its toolbar, SyncTeX jumps and the build log.

use super::*;
use pho_typeset_synctex::SyncResult;

/// Digest of every file a build can read plus the project config. Small text is hashed by
/// content; large or binary files use size and mtime.
pub(crate) fn pdf_fingerprint(project: &Project) -> String {
    let artifacts = pho_typeset_build::artifact_paths(project).ok();
    let is_artifact = |path: &Path| {
        artifacts.as_ref().is_some_and(|artifacts| {
            path == artifacts.pdf_path || path == artifacts.log_path || path == artifacts.bibliography_log_path || path == artifacts.synctex_path
        })
    };
    // Every scanned input, including `.latexmkrc`/data files of kind Other, except the outputs.
    // A fresh scan sees sources added outside the app; the cached list would miss them.
    let scanned = pho_typeset_project::scan_root(project.root()).unwrap_or_else(|_| project.files().to_vec());
    let mut files: Vec<_> = scanned.iter().filter(|file| !is_artifact(&file.path)).collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let mut values = Vec::new();
    for file in files {
        values.push(digest(&file.path, file.kind.is_text() || file.kind == FileKind::Other));
    }
    values.push(digest(&project.root().join("pho-typeset.toml"), true));
    values.join("|")
}

/// Where the build publishes its PDF (honours `output_dir`), with the old default as fallback.
fn published_pdf(project: &Project) -> PathBuf {
    pho_typeset_build::artifact_paths(project).map(|artifacts| artifacts.pdf_path).unwrap_or_else(|_| project.main().with_extension("pdf"))
}

fn digest(path: &Path, content: bool) -> String {
    let Ok(meta) = std::fs::metadata(path) else { return format!("{}:missing", path.display()) };
    let modified = meta.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |age| age.as_nanos());
    if content
        && meta.len() <= 2 * 1024 * 1024
        && let Ok(bytes) = std::fs::read(path)
    {
        let mut hash = 0xcbf29ce484222325_u64;
        for byte in bytes {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
        return format!("{}:{hash:016x}", path.display());
    }
    format!("{}:{}:{modified}", path.display(), meta.len())
}

/// Read a PDF only when the path is a regular file within `limit`; a FIFO or device would
/// otherwise block the UI thread. A file replaced between the path check and open can still
/// reach the parser; the handle's own metadata bounds what is read.
fn read_regular_pdf(path: &Path, limit: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    if !std::fs::metadata(path)?.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a regular file"));
    }
    let file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a regular file"));
    }
    if metadata.len() > limit {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "file is larger than the preview limit"));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(metadata.len()).unwrap_or(0));
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != metadata.len() {
        return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "file changed while reading"));
    }
    Ok(bytes)
}

pub(crate) fn pdf_file_stamp(path: &Path) -> Option<(u64, u128)> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |age| age.as_nanos());
    Some((metadata.len(), modified))
}

/// Files a PDF preview may load; larger PDFs stay on disk until a bounded/worker load exists.
// ponytail: 256 MiB ceiling; raise only with measured memory/RAM budgets, or move to a worker.
pub(crate) const PDF_PREVIEW_LIMIT: u64 = 256 * 1024 * 1024;

pub(crate) fn presenter_viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("pho-typeset-presenter")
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
        // As tall as the editor's tab row (the strip sits on its rule with no gap), so the rules
        // under the file tree title, the editor tabs and this bar meet at one height.
        let height = theme::size::TAB_BAR;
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
            let split = widgets::split_action(ui, "compile", icon, label, i18n::t("Compile options"), &entries, true);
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
                if icons::icon_button_enabled(ui, icons::EXPORT, i18n::t("Export PDF"), self.loaded_pdf.is_some()).clicked() {
                    self.export_pdf(ui.ctx());
                }
                let search_escape = !self.dialog_open() && !self.palette.is_open();
                self.pdf.toolbar(ui, search_escape);
            }
        });
    }

    pub(crate) fn show_pdf_body(&mut self, ui: &mut Ui) {
        if self.right_tab == RightTab::Log {
            self.show_log_cards(ui);
            return;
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
            PdfFreshness::Outdated => {
                let response =
                    ui.label(RichText::new(i18n::t("The sources changed after this PDF was built. Compile again.")).color(theme::warning(ui)));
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
            PdfFreshness::UpToDate | PdfFreshness::Unknown => {}
        }
        if self.presenting
            && let Some((index, count)) = self.slide_overlay
        {
            ui.label(
                RichText::new(i18n::tf("Overlay {index}/{count}", &[("index", &index.to_string()), ("count", &count.to_string())])).small().weak(),
            );
        }
        if self.presenting
            && let Some(notes) = self.slide_notes.clone()
        {
            Frame::new().fill(theme::tokens(ui).raised).inner_margin(Margin::symmetric(theme::spacing::SM as i8, theme::spacing::XS as i8)).show(
                ui,
                |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(notes).small().color(theme::tokens(ui).text_secondary)).wrap());
                },
            );
        }
        self.pdf.body(ui, !self.is_typst());
        if let Some((page, rect)) = self.pdf.take_annotation_draft() {
            self.dialogs.open(dialogs::AppDialog::PdfAnnotation { page, rect, text: String::new(), focus: true });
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
                let (kind, density) = (components::Kind::Ghost, components::Density::Compact);
                if components::button_with(ui, i18n::t("Copy log"), kind, None, density, true).clicked() {
                    ui.ctx().copy_text(self.session.log_text().to_owned());
                }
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

    pub(crate) fn load_pdf(&mut self) {
        // Reloading/replacing the PDF invalidates every result tied to the previous file bytes.
        self.cancel_pdf_worker();
        self.pdf_inspection = None;
        self.pdf_validation = None;
        self.loaded_pdf_fingerprint = None;
        self.loaded_pdf_stamp = None;
        let built = self.session.last_good_pdf().map(Path::to_path_buf);
        let existing = self.session.project().map(published_pdf).filter(|path| path.is_file());
        let Some(path) = built.or(existing) else {
            self.pdf.clear();
            self.loaded_pdf = None;
            self.pdf_freshness = PdfFreshness::Unknown;
            self.pdf_session_built = false;
            self.pdf_fingerprint = None;
            return;
        };
        let session_built = self.session.last_good_pdf().is_some();
        let current = self.session.project().map(pdf_fingerprint);
        // Only a session build consumes the build-start fingerprint; a history restore must not.
        let fingerprint = if session_built { self.pdf_build_fingerprint.take() } else { None };
        match read_regular_pdf(&path, PDF_PREVIEW_LIMIT) {
            Ok(bytes) => {
                let content_fingerprint = crate::editor::pdf_content_fingerprint(&bytes);
                self.pdf.load(bytes);
                self.loaded_pdf = Some(path.clone());
                self.loaded_pdf_fingerprint = Some(content_fingerprint);
                self.loaded_pdf_stamp = pdf_file_stamp(&path);
                self.pdf_session_built = session_built;
                self.pdf_fingerprint = fingerprint.clone();
                // A PDF adopted from disk has no provenance: never claim it is current.
                self.pdf_freshness = if !session_built {
                    PdfFreshness::Unverified
                } else if fingerprint.is_some() && fingerprint == current {
                    PdfFreshness::UpToDate
                } else {
                    PdfFreshness::Outdated
                };
                self.pdf_freshness_revision = self.session.revision();
            }
            Err(error) => {
                self.pdf.clear();
                self.loaded_pdf = None;
                self.pdf_freshness = PdfFreshness::Unknown;
                self.pdf_session_built = false;
                self.pdf_fingerprint = None;
                self.notify_error(i18n::tf("Could not read {path}: {error}", &[("path", &path.display().to_string()), ("error", &error.to_string())]))
            }
        }
    }

    pub(crate) fn cancel_pdf_worker(&mut self) {
        if let Some(worker) = self.pdf_worker.take() {
            worker.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub(crate) fn current_pdf_key(&mut self) -> Option<crate::editor::PdfCacheKey> {
        let path = self.loaded_pdf.clone()?;
        let fingerprint = match &self.loaded_pdf_fingerprint {
            Some(fingerprint) => fingerprint.clone(),
            None => {
                let bytes = std::fs::read(&path).ok()?;
                let fingerprint = crate::editor::pdf_content_fingerprint(&bytes);
                self.loaded_pdf_fingerprint = Some(fingerprint.clone());
                fingerprint
            }
        };
        Some(crate::editor::PdfCacheKey { path, fingerprint })
    }

    pub(crate) fn start_pdf_worker(&mut self, key: crate::editor::PdfCacheKey, profile: Option<String>) {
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
            let result = crate::editor::analyze_pdf(&worker_key, worker_profile.as_deref(), &worker_cancel, &worker_stage);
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
                if !issues.iter().any(|issue| issue.file.is_none() && &issue.message == note) {
                    issues.push(dialogs::PreflightIssue { message: note.clone(), file: None, line: 0, rule: None, line_range: None });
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
        let Some(worker) = self.pdf_worker.as_ref() else { return };
        match worker.rx.try_recv() {
            Ok(result) => {
                let id = worker.id;
                let key = worker.key.clone();
                let profile = worker.profile.clone();
                self.pdf_worker = None;
                if id != self.pdf_worker_seq
                    || self.loaded_pdf.as_ref() != Some(&key.path)
                    || self.loaded_pdf_fingerprint.as_ref() != Some(&key.fingerprint)
                {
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
        if self.loaded_pdf.is_none() {
            self.pdf_freshness = PdfFreshness::Unknown;
        } else if !self.pdf_session_built {
            self.pdf_freshness = PdfFreshness::Unverified;
        } else {
            // Unsaved buffers are inputs too: the PDF no longer matches what the editor shows.
            let dirty = self.session.documents().iter().any(|document| document.dirty);
            let current = self.session.project().map(pdf_fingerprint);
            self.pdf_freshness = if !dirty && current == self.pdf_fingerprint { PdfFreshness::UpToDate } else { PdfFreshness::Outdated };
        }
    }

    pub(crate) fn export_pdf(&mut self, ctx: &egui::Context) {
        // The cached value can be up to a second old; decide on current metadata.
        self.refresh_pdf_freshness();
        if self.pdf_freshness != PdfFreshness::UpToDate {
            // An older PDF may still be exported deliberately, but not silently.
            self.confirm(ctx, Confirmation::ExportStalePdf);
            return;
        }
        self.export_pdf_now();
    }

    pub(crate) fn export_pdf_now(&mut self) {
        let Some(source) = self.loaded_pdf.clone() else {
            self.notify_error(i18n::t("Compile the project before exporting a PDF"));
            return;
        };
        let name = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "document.pdf".into());
        let Some(target) =
            rfd::FileDialog::new().set_title(i18n::t("Export PDF")).set_file_name(name).add_filter(i18n::t("PDF"), &["pdf"]).save_file()
        else {
            return;
        };
        if target == source {
            return;
        }
        match std::fs::copy(&source, &target) {
            Ok(_) => self.notify(i18n::tf("Exported PDF to {path}", &[("path", &target.display().to_string())])),
            Err(error) => self.notify_error(i18n::tf("Could not export the PDF: {error}", &[("error", &error.to_string())])),
        }
    }

    /// SyncTeX only maps a PDF built from the sources on disk, with no unsaved edits.
    fn sync_ready(&mut self) -> bool {
        self.refresh_pdf_freshness();
        if self.pdf_freshness == PdfFreshness::UpToDate {
            return true;
        }
        self.notify_error(i18n::t("SyncTeX is unavailable for a PDF that is not current"));
        false
    }

    /// Opens a separate fullscreen presenter window for the current PDF; the editor stays in
    /// the main window. Escape or closing the presenter window stops presenting.
    pub(crate) fn start_presenting(&mut self, _ctx: &egui::Context) {
        if self.loaded_pdf.is_none() || self.pdf.page_count() == 0 {
            self.notify_error(i18n::t("Compile the project before presenting"));
            return;
        }
        if self.presenting {
            return;
        }
        self.presenting = true;
        self.refresh_slide_notes();
    }

    pub(crate) fn stop_presenting(&mut self, ctx: &egui::Context) {
        if !self.presenting {
            return;
        }
        self.presenting = false;
        self.slide_notes = None;
        self.slide_overlay = None;
        ctx.send_viewport_cmd_to(presenter_viewport_id(), egui::ViewportCommand::Close);
    }

    /// The separate presenter window: fullscreen slide, optional notes strip and overlay count.
    pub(crate) fn show_presenter_window(&mut self, ctx: &egui::Context) {
        if !self.presenting {
            return;
        }
        let notes = self.slide_notes.clone();
        let overlay = self.slide_overlay;
        let builder = egui::ViewportBuilder::default().with_title(i18n::t("Presenter")).with_fullscreen(true);
        ctx.show_viewport_immediate(presenter_viewport_id(), builder, |ui, _class| {
            if ui.input(|input| input.viewport().close_requested()) {
                self.stop_presenting(ui.ctx());
                return;
            }
            self.presenter_keys(ui.ctx());
            self.pdf.present(ui, notes.as_deref(), overlay);
        });
    }

    /// Slide keys while presenting: arrows/Page keys/Space move, Home/End jump, Escape exits.
    pub(crate) fn presenter_keys(&mut self, ctx: &egui::Context) {
        let key = |key: egui::Key| ctx.input(|input| input.key_pressed(key));
        if key(egui::Key::Escape) {
            self.stop_presenting(ctx);
        } else if key(egui::Key::ArrowRight) || key(egui::Key::PageDown) || key(egui::Key::Space) {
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

    /// Notes for the frame SyncTeX maps to the visible page, if any.
    fn refresh_slide_notes(&mut self) {
        let Some((page, x, y)) = self.pdf.view_anchor() else {
            self.slide_notes = None;
            self.slide_overlay = None;
            return;
        };
        let Ok(value) = self.session.execute("slides.notes", &serde_json::json!({ "page": page, "x": x, "y": y })) else {
            self.slide_notes = None;
            self.slide_overlay = None;
            return;
        };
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
    std::fs::write(&pdf, b"%PDF-1.7").unwrap();
    assert_eq!(read_regular_pdf(&pdf, 16).unwrap(), b"%PDF-1.7");
    std::fs::write(&pdf, b"too large").unwrap();
    assert!(read_regular_pdf(&pdf, 4).is_err());
    assert!(read_regular_pdf(&dir.path().join("missing.pdf"), 16).is_err());
    #[cfg(unix)]
    {
        let fifo = dir.path().join("blocked.pdf");
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        // Metadata identifies the FIFO before open, so the UI thread never waits for a writer.
        assert!(read_regular_pdf(&fifo, 16).is_err());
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
