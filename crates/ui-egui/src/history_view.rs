//! Full-window History: choose two saved versions, or a checked sample of current source.
//! Comparing never saves, restores or changes the live editor.
use std::{collections::BTreeMap, ops::Range, path::PathBuf};

use egui::{RichText, ScrollArea, Ui};
use pho_typeset_engine::Session;
use pho_ui::contract::Entry;

use crate::diff::{self, Change, HistoryRows};
use crate::i18n::{t, tf};
use crate::{HistoryEntry, icons, theme};

/// A snapshot that does not contain a path is not proof that the path was absent on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileChange {
    FromOnly,
    Edited,
    ToOnly,
}

impl FileChange {
    fn label(self) -> &'static str {
        match self {
            Self::FromOnly => "From only",
            Self::Edited => "Edited",
            Self::ToOnly => "To only",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ToVersion {
    Snapshot(String),
    Current,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PickSide {
    From,
    #[default]
    To,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TimelineFilter {
    #[default]
    All,
    Labels,
}

struct CurrentSample {
    revision: u64,
    dirty_files: usize,
}

/// What the app must do after a frame of the History view.
pub(crate) enum HistoryAction {
    Back,
    Restore(String),
}

pub(crate) struct HistoryView {
    entries: Vec<HistoryEntry>,
    from: Option<String>,
    to: Option<ToVersion>,
    pick: PickSide,
    filter: TimelineFilter,
    timeline_page: usize,
    file_page: usize,
    from_files: BTreeMap<String, String>,
    to_files: BTreeMap<String, String>,
    changed: Vec<(String, FileChange)>,
    file: Option<String>,
    diff: Option<HistoryRows>,
    loaded: bool,
    sample: Option<CurrentSample>,
    label_edit: Option<(String, String)>,
    comparison_error: Option<String>,
    action_error: Option<String>,
}

impl HistoryView {
    pub(crate) fn new(entries: Vec<HistoryEntry>) -> Self {
        let from = entries.get(1).map(|entry| entry.id.clone());
        let to = entries.first().map(|entry| ToVersion::Snapshot(entry.id.clone()));
        Self {
            entries,
            from,
            to,
            pick: PickSide::To,
            filter: TimelineFilter::All,
            timeline_page: 0,
            file_page: 0,
            from_files: BTreeMap::new(),
            to_files: BTreeMap::new(),
            changed: Vec::new(),
            file: None,
            diff: None,
            loaded: false,
            sample: None,
            label_edit: None,
            comparison_error: None,
            action_error: None,
        }
    }

    fn has_pair(&self) -> bool {
        self.from.is_some() && self.to.is_some()
    }

    fn entry(&self, id: &str) -> Option<&HistoryEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    fn selected_snapshot(&self) -> Option<&str> {
        match self.pick {
            PickSide::From => self.from.as_deref(),
            PickSide::To => self.to_snapshot(),
        }
    }

    fn to_snapshot(&self) -> Option<&str> {
        if let Some(ToVersion::Snapshot(id)) = &self.to { Some(id) } else { None }
    }

    /// Timeline positions make two versions with the same timestamp/label distinguishable.
    /// Actual selection and restore always use their stable IDs.
    fn entry_name(&self, id: &str) -> String {
        let Some((index, entry)) = self.entries.iter().enumerate().find(|(_, entry)| entry.id == id) else {
            return t("Unavailable snapshot").to_owned();
        };
        self.entry_name_at(index, entry)
    }

    fn entry_name_at(&self, index: usize, entry: &HistoryEntry) -> String {
        let number = (self.entries.len() - index).to_string();
        let time = crate::relative_time(entry.created);
        let name = tf("Version {number} · {time}", &[("number", &number), ("time", &time)]);
        match &entry.label {
            Some(label) => format!("{name} · {}", display_text(label, LABEL_CHARS)),
            None => name,
        }
    }

    fn selected_from_name(&self) -> String {
        self.from.as_deref().map_or_else(|| t("No snapshot selected").to_owned(), |id| self.entry_name(id))
    }

    fn to_name(&self) -> String {
        match &self.to {
            Some(ToVersion::Snapshot(id)) => self.entry_name(id),
            Some(ToVersion::Current) => t("Current source").to_owned(),
            None => t("No snapshot selected").to_owned(),
        }
    }

    fn visible_entries(&self) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| (self.filter == TimelineFilter::All || entry.label.is_some()).then_some(index))
            .collect()
    }

    fn clear_comparison(&mut self) {
        self.loaded = false;
        self.sample = None;
        self.from_files.clear();
        self.to_files.clear();
        self.changed.clear();
        self.diff = None;
        self.comparison_error = None;
        // Retain the chosen path (if still present) across a new pair.
    }

    fn pick_snapshot(&mut self, id: String) {
        match self.pick {
            PickSide::From => self.from = Some(id),
            PickSide::To => self.to = Some(ToVersion::Snapshot(id)),
        }
        self.label_edit = None;
        self.clear_comparison();
    }

    fn compare_current(&mut self) {
        // A single snapshot becomes the baseline when starting a Current comparison.
        if self.from.is_none() {
            self.from = self.to_snapshot().map(str::to_owned);
        }
        self.to = Some(ToVersion::Current);
        self.pick = PickSide::To;
        self.label_edit = None;
        self.clear_comparison();
    }

    fn as_map(files: Vec<(PathBuf, String)>) -> Result<BTreeMap<String, String>, String> {
        if files.len() > MAX_COMPARE_FILES {
            return Err(t("Too many files to compare safely (limit 4,000).").to_owned());
        }
        let mut mapped = BTreeMap::new();
        for (path, text) in files {
            let path = path.to_str().ok_or_else(|| t("History source paths are unavailable or ambiguous.").to_owned())?;
            if path.len() > MAX_COMPARE_PATH_BYTES {
                return Err(t("A history path is too long to compare safely (limit 32 KiB).").to_owned());
            }
            let key = path.replace('\\', "/");
            if mapped.insert(key, text).is_some() {
                return Err(t("History source paths are unavailable or ambiguous.").to_owned());
            }
        }
        Ok(mapped)
    }

    fn snapshot(&self, session: &Session, id: &str) -> Result<BTreeMap<String, String>, String> {
        if self.entry(id).is_none() {
            return Err(t("A selected snapshot is no longer available. Choose another.").to_owned());
        }
        Self::as_map(session.history_snapshot_files(id).map_err(|error| error.to_string())?)
    }

    fn load_pair(&mut self, session: &Session) -> Result<(), String> {
        let from = match &self.from {
            Some(id) => self.snapshot(session, id)?,
            None => BTreeMap::new(),
        };
        let to = match &self.to {
            Some(ToVersion::Snapshot(id)) => self.snapshot(session, id)?,
            Some(ToVersion::Current) => {
                let current = session.history_current_files().map_err(|error| error.to_string())?;
                let files = Self::as_map(current.files)?;
                self.sample = Some(CurrentSample { revision: session.revision(), dirty_files: current.dirty_files });
                files
            }
            None => BTreeMap::new(),
        };
        // Publish the comparison only after EVERY selected side is available. A failed read
        // is never an empty version or an instruction to show additions/removals.
        self.from_files = from;
        self.to_files = to;
        Ok(())
    }

    fn load(&mut self, session: &Session) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.comparison_error = None;
        self.sample = None;
        if let Err(error) = self.load_pair(session) {
            self.from_files.clear();
            self.to_files.clear();
            self.changed.clear();
            self.file = None;
            self.diff = None;
            self.comparison_error = Some(error);
        } else {
            self.rebuild_changes();
        }
    }

    fn rebuild_changes(&mut self) {
        self.changed = self
            .to_files
            .iter()
            .filter_map(|(path, text)| match self.from_files.get(path) {
                None => Some((path.clone(), FileChange::ToOnly)),
                Some(before) if before != text => Some((path.clone(), FileChange::Edited)),
                Some(_) => None,
            })
            .chain(self.from_files.keys().filter(|path| !self.to_files.contains_key(*path)).map(|path| (path.clone(), FileChange::FromOnly)))
            .collect();
        self.changed.sort_by(|a, b| a.0.cmp(&b.0));
        let keep = self.file.as_ref().filter(|file| self.changed.iter().any(|(path, _)| path == *file)).cloned();
        let file = keep.or_else(|| self.changed.first().map(|(path, _)| path.clone()));
        self.file_page = file.as_ref().and_then(|file| self.changed.iter().position(|(path, _)| path == file)).unwrap_or(0) / PAGE_ROWS;
        self.select_file(file);
    }

    fn select_file(&mut self, file: Option<String>) {
        self.diff = file
            .as_ref()
            .and_then(|path| diff::history_rows(self.from_files.get(path).map(String::as_str), self.to_files.get(path).map(String::as_str)));
        self.file = file;
    }

    /// Label filtering is presentation only; refresh never silently changes either picked ID.
    fn refresh_entries(&mut self, value: &serde_json::Value, refresh_sources: bool) -> Result<(), String> {
        self.entries = serde_json::from_value(value["entries"].clone()).map_err(|error| error.to_string())?;
        if refresh_sources
            || self.from.as_deref().is_some_and(|id| self.entry(id).is_none())
            || self.to_snapshot().is_some_and(|id| self.entry(id).is_none())
        {
            self.clear_comparison();
        }
        Ok(())
    }

    fn refresh(&mut self, session: &mut Session) {
        self.action_error = None;
        let result = session
            .execute("history.list", &serde_json::json!({}))
            .map_err(|error| error.to_string())
            .and_then(|value| self.refresh_entries(&value, true));
        if let Err(error) = result {
            self.clear_comparison();
            self.loaded = true;
            self.comparison_error = Some(error);
        }
    }

    fn capture(&mut self, session: &mut Session) {
        self.action_error = None;
        let result = session
            .execute("history.capture", &serde_json::json!({}))
            .map_err(|error| error.to_string())
            .and_then(|_| session.execute("history.list", &serde_json::json!({})).map_err(|error| error.to_string()))
            .and_then(|value| self.refresh_entries(&value, false));
        if let Err(error) = result {
            self.action_error = Some(error);
        } else if self.to.is_none() {
            self.to = self.entries.first().map(|entry| ToVersion::Snapshot(entry.id.clone()));
            self.clear_comparison();
        }
    }

    fn restore_id(&self) -> Option<&str> {
        if !self.loaded || self.comparison_error.is_some() {
            return None;
        }
        self.to_snapshot().filter(|id| self.entry(id).is_some())
    }

    /// A plain click/keyboard activation is local to this History row. A same-frame raw
    /// Enter/Space and its text companion must not spill into the editor on Back.
    fn row_activated(ui: &Ui, response: &egui::Response) -> bool {
        let keyboard = response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space));
        if keyboard {
            ui.input_mut(|input| {
                input.events.retain(|event| {
                    !matches!(event, egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, .. } | egui::Event::Text(_))
                })
            });
        }
        response.clicked() || keyboard
    }

    fn show_files(&mut self, ui: &mut Ui) {
        ui.add_space(theme::spacing::SM);
        ui.label(RichText::new(t("Compared files")).strong());
        if self.changed.is_empty() {
            ui.label(t(if self.comparison_error.is_some() {
                "Comparison unavailable."
            } else if self.has_pair() {
                "The selected versions contain identical source text."
            } else {
                "Choose a snapshot to view its source files."
            }))
            .on_hover_text(t("Only files present in a version are compared."));
            return;
        }
        let range = page_range(ui, self.changed.len(), &mut self.file_page);
        let mut picked = None;
        ScrollArea::vertical().id_salt("history-files").auto_shrink([false, false]).show(ui, |ui| {
            let mut keys = crate::widgets::KeyNav::default();
            for (path, change) in &self.changed[range] {
                let selected = self.file.as_deref() == Some(path.as_str());
                let shown = path.rsplit_once('/').map_or_else(|| display_path(path), |(_, name)| format!("…/{}", display_path(name)));
                let row = ui
                    .scope_builder(egui::UiBuilder::new().id_salt(path), |ui| {
                        crate::widgets::row(
                            ui,
                            crate::widgets::Row::new(&shown).icon(icons::FILE).selected(selected).trailing(theme::size::ROW * 3.0),
                        )
                    })
                    .inner;
                let label = if self.has_pair() { t(change.label()) } else { t("History file") };
                let full = format!("{} · {label}", display_path(path));
                ui.ctx().accesskit_node_builder(row.response.id, |node| node.set_label(full.clone()));
                let response = row.response.on_hover_text(full);
                keys.add(&response, None, None);
                if Self::row_activated(ui, &response) {
                    picked = Some(path.clone());
                }
                crate::widgets::overlay(ui, row.after_text, |ui| {
                    crate::components::badge(ui, label, crate::components::Tone::Neutral);
                });
            }
            keys.finish(ui);
        });
        if let Some(path) = picked {
            self.select_file(Some(path));
        }
    }

    fn show_label_controls(&mut self, ui: &mut Ui, session: &mut Session, cancelled_label: Option<&str>) {
        let Some(id) = self.selected_snapshot().map(str::to_owned) else { return };
        let Some(entry) = self.entry(&id) else { return };
        if entry.label.as_ref().is_some_and(|label| label.chars().take(LABEL_CHARS + 1).count() > LABEL_CHARS) {
            ui.label(t("Stored label exceeds 120 characters; it is read-only."));
            return;
        }
        let label = entry.label.clone();
        if let Some((editing_id, text)) = self.label_edit.as_mut().filter(|(editing_id, _)| editing_id == &id) {
            let editing_id = editing_id.clone();
            let field = crate::components::field(
                ui,
                t("Label name"),
                text,
                crate::components::FieldOptions { placeholder: Some(t("Label name")), fill: true, ..Default::default() },
            );
            let mut save = field.submitted;
            let mut cancel = false;
            ui.horizontal_wrapped(|ui| {
                save |=
                    crate::components::button_with(ui, t("Save"), crate::components::Kind::Primary, None, crate::components::Density::Compact, true)
                        .clicked();
                cancel =
                    crate::components::button_with(ui, t("Cancel"), crate::components::Kind::Ghost, None, crate::components::Density::Compact, true)
                        .clicked();
            });
            if save && !cancel {
                let label = text.clone();
                self.label_edit = None;
                let result = session
                    .execute("history.label", &serde_json::json!({ "id": editing_id, "label": label }))
                    .map_err(|error| error.to_string())
                    .and_then(|value| self.refresh_entries(&value, false));
                self.action_error = result.err();
            } else if cancel {
                self.label_edit = None;
            }
        } else {
            let button = if label.is_some() { t("Rename label") } else { t("Add label") };
            let opener = crate::components::button_with(ui, button, crate::components::Kind::Ghost, None, crate::components::Density::Compact, true);
            if opener.clicked() {
                self.label_edit = Some((id, label.unwrap_or_default()));
            } else if cancelled_label == Some(id.as_str()) && opener.response.enabled() {
                // The same selected snapshot's actual opener has registered its focus stop.
                // Do not return focus to a retired row or a different snapshot.
                pho_ui::runtime::focus::request(ui.ctx(), pho_ui::runtime::focus::FocusTarget::Id(opener.response.id));
            }
        }
    }

    fn show_timeline(&mut self, ui: &mut Ui, session: &mut Session, action: &mut Option<HistoryAction>, cancelled_label: Option<&str>) {
        ui.add_space(theme::spacing::SM);
        ui.horizontal_wrapped(|ui| {
            let snapshot = crate::components::button_with(
                ui,
                t("Snapshot now"),
                crate::components::Kind::Secondary,
                None,
                crate::components::Density::Compact,
                true,
            );
            let clicked = snapshot.clicked();
            snapshot.response.on_hover_text(t("Snapshot saved files only."));
            if clicked {
                self.capture(session);
                ui.ctx().request_repaint();
            }
            if crate::components::button_with(ui, t("Refresh"), crate::components::Kind::Ghost, None, crate::components::Density::Compact, true)
                .clicked()
            {
                self.refresh(session);
                ui.ctx().request_repaint();
            }
        });
        if crate::components::segmented(
            ui,
            t("History filter"),
            &mut self.filter,
            &[Entry::new(TimelineFilter::All, t("All history")), Entry::new(TimelineFilter::Labels, t("Labels"))],
        ) {
            self.timeline_page = 0;
        }
        ui.label(t("Choose snapshot for"));
        if crate::components::segmented(
            ui,
            t("Choose snapshot for"),
            &mut self.pick,
            &[Entry::new(PickSide::From, t("From")), Entry::new(PickSide::To, t("To"))],
        ) {
            self.label_edit = None;
        }
        if crate::components::button_with(
            ui,
            if self.to == Some(ToVersion::Current) { t("Refresh current source") } else { t("Compare current source") },
            crate::components::Kind::Secondary,
            None,
            crate::components::Density::Compact,
            true,
        )
        .clicked()
        {
            self.compare_current();
            ui.ctx().request_repaint();
        }
        self.show_label_controls(ui, session, cancelled_label);
        if let Some(id) = self.restore_id().map(str::to_owned) {
            let restore = crate::components::button_with(
                ui,
                t("Restore To snapshot"),
                crate::components::Kind::Secondary,
                None,
                crate::components::Density::Compact,
                true,
            );
            let name = self.entry_name(&id);
            ui.ctx().accesskit_node_builder(restore.response.id, |node| node.set_label(tf("Restore To snapshot: {version}", &[("version", &name)])));
            let clicked = restore.clicked();
            restore.response.on_hover_text(name);
            if clicked {
                *action = Some(HistoryAction::Restore(id));
            }
        }
        theme::rule(ui);
        let visible = self.visible_entries();
        if visible.is_empty() {
            ui.label(t(if self.entries.is_empty() {
                "No snapshots yet. A snapshot is taken when a file is saved."
            } else {
                "No labelled snapshots."
            }));
            return;
        }
        let range = page_range(ui, visible.len(), &mut self.timeline_page);
        let mut picked = None;
        ScrollArea::vertical().id_salt("history-timeline").auto_shrink([false, false]).show(ui, |ui| {
            let mut keys = crate::widgets::KeyNav::default();
            for index in &visible[range] {
                let entry = &self.entries[*index];
                let from = self.from.as_deref() == Some(entry.id.as_str());
                let to = self.to_snapshot() == Some(entry.id.as_str());
                let name = self.entry_name_at(*index, entry);
                let display = match (from, to) {
                    (true, true) => format!("{} · {} · {name}", t("From"), t("To")),
                    (true, false) => format!("{} · {name}", t("From")),
                    (false, true) => format!("{} · {name}", t("To")),
                    (false, false) => name,
                };
                let row = ui
                    .scope_builder(egui::UiBuilder::new().id_salt(&entry.id), |ui| {
                        crate::widgets::row(ui, crate::widgets::Row::new(&display).selected(from || to))
                    })
                    .inner
                    .response
                    .on_hover_text(format!("{display}\n{}\n{}", tf("{count} files", &[("count", &entry.files.to_string())]), entry.id));
                keys.add(&row, None, None);
                if Self::row_activated(ui, &row) {
                    picked = Some(entry.id.clone());
                }
            }
            keys.finish(ui);
        });
        if let Some(id) = picked {
            self.pick_snapshot(id);
            ui.ctx().request_repaint();
        }
    }

    fn show_diff(&self, ui: &mut Ui) {
        if let Some(error) = &self.action_error {
            ui.colored_label(theme::error(ui), error);
        }
        if let Some(error) = &self.comparison_error {
            ui.colored_label(theme::error(ui), error);
            ui.label(t("Comparison unavailable. Refresh or select a different version."));
            return;
        }
        let Some(path) = &self.file else {
            ui.label(t("Choose a file to view its comparison."));
            return;
        };
        if !self.loaded {
            return;
        }
        let Some(rows) = &self.diff else {
            ui.label(t("Diff too large to display safely (2 MiB, 32,000 lines or 16 KiB per line)."));
            return;
        };
        let shown_path = display_path(path);
        ui.label(RichText::new(&shown_path).strong());
        if !self.from_files.contains_key(path) && self.has_pair() {
            ui.label(t("Only the To version contains this file. Its absence in From is not proof of creation."));
        } else if !self.to_files.contains_key(path) && self.has_pair() {
            ui.label(t("Only the From version contains this file. Its absence in To is not proof of deletion."));
        } else if rows.approximate {
            ui.label(t("Large rewrite: approximate line matching."));
        } else if rows.endings_only {
            ui.label(t("Line endings or the final newline changed; line text is identical."));
        } else if self.has_pair() {
            let (added, removed) = diff::counts(&rows.lines);
            ui.label(tf(
                "{added} added, {removed} removed in {file}",
                &[("added", &added.to_string()), ("removed", &removed.to_string()), ("file", &shown_path)],
            ));
        }
        if rows.lines.is_empty() {
            ui.label(t("Empty file"));
            return;
        }
        let font = egui::FontId::monospace(theme::text::CODE);
        let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let tokens = theme::tokens(ui);
        ScrollArea::both()
            .id_salt("history-diff")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show_rows(ui, row, rows.lines.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().interact_size.y = row;
                for line in &rows.lines[range] {
                    let (fill, mark) = match line.change {
                        Change::Added => (tokens.success.gamma_multiply(0.18), "+"),
                        Change::Removed => (tokens.error.gamma_multiply(0.18), "−"),
                        Change::Same => (egui::Color32::TRANSPARENT, " "),
                    };
                    egui::Frame::new().fill(fill).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let number = line.number.map_or_else(String::new, |number| number.to_string());
                            ui.add_sized([44.0, row], egui::Label::new(RichText::new(number).font(font.clone()).color(tokens.text_muted)));
                            ui.label(RichText::new(mark).font(font.clone()).color(tokens.text_secondary));
                            let mut text = RichText::new(&line.text).font(font.clone()).color(tokens.text_primary);
                            if line.change == Change::Removed {
                                text = text.strikethrough();
                            }
                            ui.add(egui::Label::new(text).extend());
                        });
                    });
                }
            });
    }

    /// Modal Escape belongs to its dialog; otherwise cancel a label edit before leaving History.
    /// Some(clicked) means integrated chrome already drew Back. Native chrome keeps it inline.
    pub(crate) fn show(&mut self, ui: &mut Ui, session: &mut Session, modal: bool, integrated_back: Option<bool>) -> Option<HistoryAction> {
        self.load(session);
        // A focused Craft text field owns the routed Cancel, so the window helper
        // alone misses Escape while editing a label. Read the existing routed
        // press only for this active History label, never for a modal or Back.
        let escape =
            !modal && (crate::widgets::escape_pressed(ui) || (self.label_edit.is_some() && pho_ui::runtime::keys::escape_mods(ui.ctx()).is_some()));
        let cancelled_label = if escape { self.label_edit.take().map(|(id, _)| id) } else { None };
        let escape_back = escape && cancelled_label.is_none();
        let mut action = (!modal && (escape_back || integrated_back == Some(true))).then_some(HistoryAction::Back);
        egui::Panel::top("pho-typeset-history-top").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if integrated_back.is_none() {
                    if crate::components::button_icon(ui, t("Back to editor"), crate::components::Kind::Ghost, icons::CHEVRON_LEFT).clicked()
                        && !modal
                    {
                        action = Some(HistoryAction::Back);
                    }
                    theme::vrule(ui);
                }
                ui.label(RichText::new(tf("From: {version}", &[("version", &self.selected_from_name())])).strong());
                ui.label(RichText::new(tf("To: {version}", &[("version", &self.to_name())])).strong());
            });
            if let Some(sample) = &self.sample {
                ui.label(tf("Current sample: {count} unsaved source files", &[("count", &sample.dirty_files.to_string())]));
                if sample.revision != session.revision() {
                    ui.label(t("The current sample is older than the editor. Refresh current source to update."));
                }
            }
        });
        if action.is_some() {
            return action;
        }
        egui::Panel::left("pho-typeset-history-files").resizable(true).default_size(220.0).show(ui, |ui| self.show_files(ui));
        egui::Panel::right("pho-typeset-history-timeline")
            .resizable(true)
            .default_size(300.0)
            .show(ui, |ui| self.show_timeline(ui, session, &mut action, cancelled_label.as_deref()));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::tokens(ui).surface).inner_margin(egui::Margin::same(theme::spacing::SM as i8)))
            .show(ui, |ui| self.show_diff(ui));
        action
    }
}

// Display limits are in addition to the engine's snapshot/source read limits. Never
// shorten a stored ID or path used for lookup, selection or restore.
const MAX_COMPARE_FILES: usize = 4_000;
const MAX_COMPARE_PATH_BYTES: usize = 32 * 1024;
const LABEL_CHARS: usize = 120;
const PATH_CHARS: usize = 256;

fn visible_char(ch: char) -> char {
    if ch.is_control() { '�' } else { ch }
}

fn display_text(value: &str, limit: usize) -> String {
    let mut chars = value.chars();
    let mut shown: String = chars.by_ref().take(limit).map(visible_char).collect();
    if chars.next().is_some() {
        shown.push('…');
    }
    shown
}

fn display_path(path: &str) -> String {
    if path.chars().take(PATH_CHARS + 1).count() <= PATH_CHARS {
        return display_text(path, PATH_CHARS);
    }
    // Preserve the file name suffix as well as the leading folder, without splitting UTF-8.
    let mut tail: Vec<char> = path.chars().rev().take(PATH_CHARS / 2).map(visible_char).collect();
    tail.reverse();
    let prefix = display_text(path, PATH_CHARS / 2);
    format!("{prefix}{}", tail.into_iter().collect::<String>())
}

// Keep accessible keyboard rows bounded while still allowing every retained labelled
// snapshot or changed file to be reached. KeyNav can move and scroll within each page.
const PAGE_ROWS: usize = 100;

fn page_range(ui: &mut Ui, total: usize, page: &mut usize) -> Range<usize> {
    let last = total.saturating_sub(1) / PAGE_ROWS;
    *page = (*page).min(last);
    if last > 0 {
        ui.horizontal_wrapped(|ui| {
            if crate::components::button_with(
                ui,
                t("Previous page"),
                crate::components::Kind::Ghost,
                None,
                crate::components::Density::Compact,
                *page > 0,
            )
            .clicked()
            {
                *page = page.saturating_sub(1);
            }
            ui.label(tf("Page {page} of {total}", &[("page", &(*page + 1).to_string()), ("total", &(last + 1).to_string())]));
            if crate::components::button_with(
                ui,
                t("Next page"),
                crate::components::Kind::Ghost,
                None,
                crate::components::Density::Compact,
                *page < last,
            )
            .clicked()
            {
                *page = (*page + 1).min(last);
            }
        });
    }
    let start = *page * PAGE_ROWS;
    start..(start + PAGE_ROWS).min(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, label: Option<&str>) -> HistoryEntry {
        HistoryEntry { id: id.to_owned(), created: 0, files: 1, label: label.map(str::to_owned) }
    }

    /// A complete Escape press and release, as the desktop sends them.
    fn escape_frame(
        view: &mut HistoryView,
        session: &mut Session,
        ctx: &egui::Context,
        modal: bool,
        integrated_back: Option<bool>,
    ) -> Option<HistoryAction> {
        let key = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let mut action = None;
        crate::fonts::pho_input(ctx);
        let mut output = ctx.run_ui(egui::RawInput { events: vec![key(true), key(false)], ..Default::default() }, |ui| {
            action = view.show(ui, session, modal, integrated_back);
        });
        output.textures_delta.clear();
        action
    }

    #[test]
    fn history_escape_cancels_label_first_and_respects_modal() {
        let ctx = crate::fonts::test_context();
        crate::fonts::pho_input(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let mut session = Session::new();
        let mut view = HistoryView::new(Vec::new());
        for integrated_back in [None, Some(false)] {
            assert!(escape_frame(&mut view, &mut session, &ctx, true, integrated_back).is_none());
            view.label_edit = Some(("1-abc".into(), "Draft".into()));
            assert!(escape_frame(&mut view, &mut session, &ctx, false, integrated_back).is_none());
            assert!(view.label_edit.is_none());
            assert!(matches!(escape_frame(&mut view, &mut session, &ctx, false, integrated_back), Some(HistoryAction::Back)));
        }
    }

    #[test]
    fn history_compare_pair_filter_and_refresh_use_stable_ids() {
        let mut view = HistoryView::new(vec![entry("new", None), entry("middle", Some("Milestone")), entry("old", None)]);
        assert_eq!(view.from.as_deref(), Some("middle"));
        assert_eq!(view.to_snapshot(), Some("new"));
        view.pick = PickSide::From;
        view.pick_snapshot("old".into());
        view.filter = TimelineFilter::Labels;
        assert_eq!(view.visible_entries(), vec![1]);
        assert_eq!(view.from.as_deref(), Some("old"));
        assert_eq!(view.to_snapshot(), Some("new"));
        view.refresh_entries(
            &serde_json::json!({"entries":[
                {"id":"extra","created":1,"files":1,"label":null},
                {"id":"new","created":0,"files":1,"label":null},
                {"id":"middle","created":0,"files":1,"label":"Updated milestone"},
                {"id":"old","created":0,"files":1,"label":null}
            ]}),
            true,
        )
        .unwrap();
        assert_eq!(view.from.as_deref(), Some("old"));
        assert_eq!(view.to_snapshot(), Some("new"));
        assert_eq!(view.visible_entries(), vec![2]);
        view.compare_current();
        assert_eq!(view.from.as_deref(), Some("old"));
        assert_eq!(view.to, Some(ToVersion::Current));
        assert!(view.restore_id().is_none());
    }

    #[test]
    fn history_comparison_never_treats_absent_path_as_empty_text() {
        let mut view = HistoryView::new(vec![entry("new", None), entry("old", None)]);
        view.to_files = BTreeMap::from([("main.tex".into(), "a\nB".into()), ("new.tex".into(), "x".into())]);
        view.from_files = BTreeMap::from([("main.tex".into(), "a\nb".into()), ("old.tex".into(), "y".into())]);
        view.rebuild_changes();
        assert_eq!(
            view.changed,
            vec![("main.tex".into(), FileChange::Edited), ("new.tex".into(), FileChange::ToOnly), ("old.tex".into(), FileChange::FromOnly)]
        );
        view.select_file(Some("main.tex".into()));
        assert_eq!(diff::counts(&view.diff.as_ref().unwrap().lines), (1, 1));
        view.select_file(Some("new.tex".into()));
        assert_eq!(diff::counts(&view.diff.as_ref().unwrap().lines), (0, 0));
        assert_eq!(view.diff.as_ref().unwrap().lines[0].text, "x");
        view.select_file(Some("old.tex".into()));
        assert_eq!(diff::counts(&view.diff.as_ref().unwrap().lines), (0, 0));
        assert_eq!(view.diff.as_ref().unwrap().lines[0].text, "y");
        // An actual empty file on both sides' inventory is different from an absent path.
        view.from_files.insert("new.tex".into(), String::new());
        view.rebuild_changes();
        view.select_file(Some("new.tex".into()));
        assert_eq!(diff::counts(&view.diff.as_ref().unwrap().lines), (1, 0));
    }

    #[test]
    fn history_unavailable_side_never_shows_false_diff_or_restore_target() {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "source").unwrap();
        let mut session = Session::with_recovery(state.path().join("recovery"));
        session.open_project(root.path()).unwrap();
        let id = session.capture_history_now().unwrap()["entry"]["id"].as_str().unwrap().to_owned();
        let mut view = HistoryView::new(vec![entry(&id, None), entry("missing", None)]);
        view.load(&session);
        assert!(view.comparison_error.is_some());
        assert!(view.changed.is_empty() && view.diff.is_none());
        assert!(view.restore_id().is_none());
        // Refresh must not silently change the selected missing ID.
        view.refresh_entries(&session.history_entries().unwrap(), true).unwrap();
        view.load(&session);
        assert_eq!(view.from.as_deref(), Some("missing"));
        assert!(view.comparison_error.is_some());
    }

    #[test]
    fn history_comparison_bounds_untrusted_paths_and_labels_without_changing_identity() {
        let too_many = (0..=MAX_COMPARE_FILES).map(|index| (PathBuf::from(format!("{index}.tex")), String::new())).collect();
        assert!(HistoryView::as_map(too_many).is_err());
        let too_long = PathBuf::from(format!("{}.tex", "x".repeat(MAX_COMPARE_PATH_BYTES)));
        assert!(HistoryView::as_map(vec![(too_long, String::new())]).is_err());

        let path = format!("{}/{}.tex", "ổ".repeat(900), "đ".repeat(900));
        let label = "ệ".repeat(5_000);
        let mut view = HistoryView::new(vec![entry("exact-long-label-id", Some(&label))]);
        view.to_files = HistoryView::as_map(vec![(PathBuf::from(&path), "source".into())]).unwrap();
        view.loaded = true;
        view.rebuild_changes();
        assert_eq!(view.to_snapshot(), Some("exact-long-label-id"));
        assert_eq!(view.file.as_deref(), Some(path.as_str()));
        assert_eq!(view.entries[0].label.as_deref(), Some(label.as_str()));
        let shown = display_path(&path);
        assert!(shown.chars().count() <= PATH_CHARS + 1 && shown.ends_with(".tex") && shown.contains('…'));

        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let mut session = Session::new();
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            view.show(ui, &mut session, false, None);
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        assert!(tree.nodes.iter().any(|(_, node)| node.label().or(node.value()).is_some_and(|text| text.contains('…'))));
        assert!(tree.nodes.iter().all(|(_, node)| node.label().or(node.value()).is_none_or(|text| text.chars().count() < 600)));
        assert_eq!(view.to_snapshot(), Some("exact-long-label-id"));
        assert_eq!(view.file.as_deref(), Some(path.as_str()));
    }

    #[test]
    fn history_current_sample_is_cached_until_explicit_refresh() {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("main.tex"), "old").unwrap();
        let mut session = Session::with_recovery(state.path().join("recovery"));
        session.open_project(root.path()).unwrap();
        let id = session.capture_history_now().unwrap()["entry"]["id"].as_str().unwrap().to_owned();
        let mut view = HistoryView::new(vec![entry(&id, None)]);
        view.compare_current();
        session.execute("file.insert", &serde_json::json!({"text":"unsaved "})).unwrap();
        view.load(&session);
        assert_eq!(view.to_files["main.tex"], "unsaved old");
        assert_eq!(view.sample.as_ref().unwrap().dirty_files, 1);
        session.execute("file.insert", &serde_json::json!({"text":"new "})).unwrap();
        view.load(&session);
        assert_eq!(view.to_files["main.tex"], "unsaved old");
        assert_ne!(view.sample.as_ref().unwrap().revision, session.revision());
        view.compare_current();
        view.load(&session);
        assert_eq!(view.to_files["main.tex"], "new unsaved old");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "old");
        assert!(session.active_document().unwrap().dirty);
        assert_eq!(session.history_entries().unwrap()["entries"].as_array().unwrap().len(), 1);
    }
}
