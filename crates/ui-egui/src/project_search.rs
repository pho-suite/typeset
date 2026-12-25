use std::path::PathBuf;

use egui::{ScrollArea, Ui};
use pho_typeset_engine::{EngineError, PatternError, SearchReport, Session};
use serde_json::json;

/// A validated Search result and whether it was activated by an actual primary
/// pointer click (not Enter/Space or an AccessKit activation).
pub(crate) struct OpenedResult {
    pub cursor: (PathBuf, usize),
    pub primary_click: bool,
}

pub(crate) struct ProjectSearch {
    query: String,
    match_case: bool,
    whole_word: bool,
    regex: bool,
    focus_query: bool,
    running: bool,
    report: Option<SearchReport>,
    submitted: String,
    error: Option<String>,
}

impl Default for ProjectSearch {
    fn default() -> Self {
        Self {
            query: String::new(),
            match_case: true,
            whole_word: false,
            regex: false,
            focus_query: false,
            running: false,
            report: None,
            submitted: String::new(),
            error: None,
        }
    }
}

fn error_text(error: EngineError) -> String {
    match error {
        EngineError::InvalidProjectSearchQuery => crate::i18n::t("Use one nonempty line of up to 4096 UTF-8 bytes.").to_owned(),
        EngineError::ProjectSearchBufferLimit => crate::i18n::t("Unsaved search input exceeds 64 MiB. No search was run.").to_owned(),
        EngineError::StaleSearchResult => crate::i18n::t("Search result changed or is unavailable. Search again.").to_owned(),
        other => other.to_string(),
    }
}

impl ProjectSearch {
    #[cfg(test)]
    pub(crate) fn displayed_generation(&self) -> Option<u64> {
        self.report.as_ref().map(|r| r.generation)
    }

    pub fn focus(&mut self) {
        self.focus_query = true;
    }

    pub fn show(&mut self, ui: &mut Ui, session: &mut Session) -> Option<OpenedResult> {
        let available = ui.is_enabled() && session.project().is_some();
        // A full-width field (Enter searches) with its button on the next line, so neither is cut
        // short in a narrow panel; results grouped by file.
        ui.add_space(crate::theme::spacing::SM);
        let (start, cancel, changed) = ui
            .vertical(|ui| {
                let button = if self.running { crate::i18n::t("Cancel search") } else { crate::i18n::t("Search") };
                let field = ui
                    .add_enabled_ui(available, |ui| {
                        crate::components::field(
                            ui,
                            crate::i18n::t("Find in project"),
                            &mut self.query,
                            crate::components::FieldOptions {
                                search: true,
                                placeholder: Some(crate::i18n::t("Search project")),
                                fill: true,
                                focus: available && std::mem::take(&mut self.focus_query),
                                ..Default::default()
                            },
                        )
                    })
                    .inner;
                let enter = field.submitted;
                ui.add_space(crate::theme::spacing::XS);
                let options_changed = ui
                    .add_enabled_ui(available, |ui| {
                        let case_changed = crate::components::checkbox(ui, crate::i18n::t("Match case (Aa)"), &mut self.match_case);
                        let word_changed = ui
                            .add_enabled_ui(!self.regex, |ui| crate::components::checkbox(ui, crate::i18n::t("Whole word"), &mut self.whole_word))
                            .inner;
                        let regex_changed = crate::components::checkbox(ui, crate::i18n::t("Regular expression (.*)"), &mut self.regex);
                        if self.regex {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(crate::i18n::t("Regex finds text within each line. Empty matches are skipped.")).small(),
                                )
                                .wrap(),
                            );
                        }
                        case_changed || word_changed || regex_changed
                    })
                    .inner;
                let changed = field.changed || options_changed;
                ui.add_space(crate::theme::spacing::XS);
                if self.running {
                    let cancel = crate::components::button_with(
                        ui,
                        button,
                        crate::components::Kind::Secondary,
                        None,
                        crate::components::Density::Regular,
                        available,
                    )
                    .clicked();
                    (false, cancel, changed)
                } else {
                    let start = crate::components::button_with(
                        ui,
                        button,
                        crate::components::Kind::Primary,
                        None,
                        crate::components::Density::Regular,
                        available && !self.query.is_empty(),
                    )
                    .clicked()
                        || enter;
                    (start && available && !self.query.is_empty(), false, changed)
                }
            })
            .inner;
        ui.add_space(crate::theme::spacing::XS);
        if start || cancel || changed {
            // Old results must not appear to match the newly edited search criteria.
            self.report = None;
            self.error = None;
            // Retire the published receipt as well as the displayed rows, even when idle.
            let result = if start {
                self.submitted.clone_from(&self.query);
                session.execute(
                    "project.search",
                    &json!({
                        "query": self.submitted,
                        "match_case": self.match_case,
                        "whole_word": self.whole_word && !self.regex,
                        "regex": self.regex,
                    }),
                )
            } else {
                session.execute("project.search.cancel", &json!({}))
            };
            self.running = match result {
                Ok(_) => start,
                Err(error) => {
                    self.error = Some(error_text(error));
                    false
                }
            };
        }
        if self.running {
            match session.execute("project.search.poll", &json!({})) {
                Ok(result) if result["running"] == true => ui.ctx().request_repaint_after(std::time::Duration::from_millis(50)),
                Ok(mut result) => {
                    self.running = false;
                    if let Some(report) = result.get_mut("report") {
                        match serde_json::from_value(report.take()) {
                            Ok(report) => self.report = Some(report),
                            Err(error) => self.error = Some(error.to_string()),
                        }
                    }
                }
                Err(error) => {
                    self.running = false;
                    self.error = Some(error_text(error));
                }
            }
        }
        let status = if let Some(error) = &self.error {
            error.clone()
        } else if self.running {
            crate::i18n::t("Searching project…").to_owned()
        } else if let Some(pattern_error) = self.report.as_ref().and_then(|report| report.pattern_error.as_ref()) {
            match pattern_error {
                PatternError::Invalid => crate::i18n::t("Invalid search pattern. Edit it and search again."),
                PatternError::TooLarge => crate::i18n::t("Search pattern exceeds the compile limit. Simplify it and search again."),
            }
            .to_owned()
        } else if let Some(report) = &self.report {
            let query = self.submitted.chars().take(80).collect::<String>();
            let mut text = crate::i18n::tf("{count} matches for “{query}”", &[("count", &report.hits.len().to_string()), ("query", &query)]);
            if report.limited {
                text = crate::i18n::tf("Partial results: {text}", &[("text", &text)]);
            }
            if report.work_limited {
                text.push(' ');
                text.push_str(crate::i18n::t("Regex work limit reached. Narrow the pattern or search literally."));
            }
            if report.ignored_empty {
                text.push(' ');
                text.push_str(crate::i18n::t("Empty matches were skipped."));
            }
            if report.skipped > 0 {
                text.push_str(&crate::i18n::tf("; {count} files skipped", &[("count", &report.skipped.to_string())]));
            }
            text
        } else if session.project().is_none() {
            crate::i18n::t("Open a project to search its source files.").to_owned()
        } else {
            crate::i18n::t("Search source files and unsaved edits in this project.").to_owned()
        };
        let status = ui.add(egui::Label::new(egui::RichText::new(status).small().weak()).wrap());
        ui.ctx().accesskit_node_builder(status.id, |node| node.set_live(egui::accesskit::Live::Polite));

        let report = self.report.as_ref()?;
        if report.hits.is_empty()
            && !report.limited
            && !report.ignored_empty
            && report.pattern_error.is_none()
            && self.error.is_none()
            && !self.running
        {
            crate::components::empty_state(
                ui,
                crate::icons::SEARCH,
                crate::i18n::t("No matches"),
                crate::i18n::t("No matches were returned for these search options."),
                None,
            );
            return None;
        }
        let (selected, primary_click) = ScrollArea::vertical()
            .id_salt("project-search-results")
            .show(ui, |ui| {
                let mut selected = None;
                let tokens = crate::theme::tokens(ui);
                let mut nav = crate::widgets::KeyNav::default();
                // The engine groups its bounded result list by project-relative path. Counts
                // describe returned hits only, so a capped search never claims a complete total.
                for group in report.hits.chunk_by(|left, right| left.file == right.file) {
                    let file = group[0].file.display().to_string();
                    ui.add_space(crate::theme::spacing::SM);
                    let header = ui.label(crate::fonts::semibold(format!("{file} ({})", group.len())).color(tokens.text_primary));
                    ui.ctx().accesskit_node_builder(header.id, |node| {
                        node.set_label(crate::i18n::tf("{file}: {count} matches shown", &[("file", &file), ("count", &group.len().to_string())]));
                    });
                    for hit in group {
                        let text = format!("{}:{}  {}", hit.line, hit.column, hit.preview.trim());
                        let row = crate::widgets::row(ui, crate::widgets::Row::new(&text).depth(1)).response;
                        let label = format!("{}:{}:{}  {}", hit.file.display(), hit.line, hit.column, hit.preview.trim());
                        ui.ctx().accesskit_node_builder(row.id, |node| node.set_label(label.clone()));
                        nav.add(&row, None, None);
                        let row = row.on_hover_text(label);
                        if row.clicked() {
                            if row.has_focus() {
                                // The editor receives focus in this same pass. Do not let the
                                // row's keyboard activation insert a newline or space in source.
                                ui.input_mut(|input| {
                                    let activation = |event: &egui::Event| {
                                        matches!(event, egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, .. })
                                    };
                                    if input.events.iter().any(activation) {
                                        // Text generated by the focused result's activation belongs
                                        // to the result, including Option+Space's nonbreaking space.
                                        input.events.retain(|event| !activation(event) && !matches!(event, egui::Event::Text(_)));
                                    }
                                });
                            }
                            selected = Some((hit, row.clicked_by(egui::PointerButton::Primary)));
                        }
                    }
                }
                nav.finish(ui);
                selected
            })
            .inner?;
        match session.execute(
            "project.search.open",
            &json!({"file": selected.file, "line": selected.line, "column": selected.column, "generation":report.generation}),
        ) {
            Ok(result) => Some(OpenedResult {
                cursor: (PathBuf::from(result["path"].as_str()?), usize::try_from(result["offset"].as_u64()?).ok()?),
                primary_click,
            }),
            Err(error) => {
                if matches!(error, EngineError::StaleSearchResult) {
                    self.report = None;
                }
                self.error = Some(error_text(error));
                None
            }
        }
    }
}
