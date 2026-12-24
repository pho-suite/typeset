//! Explicit v2 outgoing feedback from the clean versioned Manage view.
//! Display copies are never publication authority. The runtime owns the actual
//! nonclone store, destination, source and issuance pins until Cancel/Confirm.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use pho_typeset_engine::{
    review_exchange::{self as wire, ExchangePacket},
    review_exchange_store::{
        ActiveReply, ExportChoice, ExportFileFailure, ExportOutcome, ExportPreview, ExportRequest, ExportRow, IdPool, ImportAnchorPreview,
        ImportSampleStatus, LocalRow, LocalState, OutboundSourceStatus, OutboundThreadPreview, Receipt, ReviewStoreView, StoredCore, StoredReply,
        VersionedReviewView,
    },
};

use crate::{
    PhoTypesetApp, components, dialogs,
    i18n::{t, tf},
    review_runtime::{ExchangeScope, Slot},
    widgets,
};

#[cfg(test)]
thread_local! {
    // Exercise the actual dialog action, replacing only the native picker
    // return. No real desktop launch or unrelated path access in tests.
    static PICKED_EXPORT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}
#[cfg(test)]
pub(crate) fn pick_next_export(path: PathBuf) {
    PICKED_EXPORT.with(|slot| *slot.borrow_mut() = Some(path));
}
fn pick_export() -> Option<PathBuf> {
    #[cfg(test)]
    {
        PICKED_EXPORT.with(|slot| slot.borrow_mut().take())
    }
    #[cfg(not(test))]
    {
        rfd::FileDialog::new()
            .set_title(t("Choose a new feedback export file"))
            .set_file_name("feedback.json")
            .add_filter("JSON", &["json"])
            .save_file()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StartChoice {
    Existing(String),
    New,
    Retry(Box<Receipt>),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct SelectedRow {
    core: Option<String>,
    replies: BTreeMap<String, String>,
}
pub(crate) struct NewRequest {
    link: bool,
    previous: Option<String>,
    rows: BTreeMap<String, SelectedRow>,
    paths: Vec<String>,
}
pub(crate) enum Action {
    Choose(StartChoice),
    PickNew(Box<NewRequest>),
    Confirm,
    Retry,
}

#[derive(Clone)]
pub(crate) enum Page {
    Choose(Box<ChoosePage>),
    Options(Box<OptionsPage>),
    Preview(Box<PreviewPage>),
    Failure(Box<FailurePage>),
}
#[derive(Clone)]
pub(crate) struct ChoosePage {
    generation: u64,
    series: Vec<String>,
    receipts: Vec<Receipt>,
    series_page: usize,
    receipt_page: usize,
    choice: Option<StartChoice>,
}
#[derive(Clone)]
pub(crate) struct OptionsPage {
    generation: u64,
    state: LocalState,
    series: String,
    new_series: bool,
    link: bool,
    previous: Option<String>,
    predecessor_ids: Vec<String>,
    eligible: Vec<String>,
    selected: BTreeMap<String, SelectedRow>,
    sampled: BTreeSet<String>,
    index: usize,
    row_page: usize,
    core_page: usize,
    reply_page: usize,
    inspected_reply: Option<String>,
    path_page: usize,
    previous_page: usize,
}
#[derive(Clone)]
pub(crate) struct PreviewPage {
    generation: u64,
    path: PathBuf,
    packet: ExchangePacket,
    raw: String,
    raw_ranges: Vec<std::ops::Range<usize>>,
    raw_page: usize,
    show_raw: bool,
    threads: Vec<OutboundThreadPreview>,
    anchors: Vec<ImportAnchorPreview>,
    retry: bool,
    row: usize,
    omission_page: usize,
}
#[derive(Clone)]
pub(crate) struct FailurePage {
    generation: u64,
    path: PathBuf,
    receipt: Receipt,
    message: String,
    candidate: Option<PathBuf>,
    uncertain: bool,
}

impl Page {
    pub(crate) fn title(&self) -> &'static str {
        match self {
            Self::Choose(_) => t("Choose feedback export"),
            Self::Options(_) => t("Select outgoing feedback"),
            Self::Preview(_) => t("Confirm feedback export"),
            Self::Failure(_) => t("Feedback file not verified"),
        }
    }
    pub(crate) fn generation(&self) -> u64 {
        match self {
            Self::Choose(page) => page.generation,
            Self::Options(page) => page.generation,
            Self::Preview(page) => page.generation,
            Self::Failure(page) => page.generation,
        }
    }
    pub(crate) fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        ui.set_max_width(crate::theme::size::PDF_PANE.min(ui.available_width()));
        match self {
            Self::Choose(page) => page.body(ui),
            Self::Options(page) => page.body(ui),
            Self::Preview(page) => page.body(ui),
            Self::Failure(page) => page.body(ui),
        }
    }
}

fn content_height(ui: &egui::Ui) -> f32 {
    // Keep the explicit footer fully visible at 900×600 even with a long
    // picked path, wrapped labels, raw JSON and dialog measurement chrome.
    (ui.ctx().content_rect().height() - 5.0 * crate::theme::size::DIALOG_HEADER).clamp(80.0, 560.0)
}
fn label(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(text).wrap().selectable(true));
}
fn field(ui: &mut egui::Ui, title: &str, value: &str) {
    ui.label(title);
    label(ui, value);
}
fn button(ui: &mut egui::Ui, title: &str, enabled: bool) -> bool {
    let response = components::button_with(ui, title, components::Kind::Secondary, None, components::Density::Compact, enabled);
    if response.clicked() && response.response.has_focus() {
        crate::review_panel::consume_activation_text(ui);
    }
    response.clicked()
}
fn row(ui: &mut egui::Ui, id: &str, text: &str, selected: bool) -> bool {
    ui.scope_builder(egui::UiBuilder::new().id_salt(id), |ui| widgets::row(ui, widgets::Row::new(text).selected(selected)))
        .inner
        .response
        .on_hover_text(text)
        .clicked()
}
fn footer(ui: &mut egui::Ui, text: &str, enabled: bool) -> (bool, bool) {
    let (cancel, next) = components::dialog_footer(ui, t("Cancel"), text, components::Confirm::Primary, enabled);
    (next.clicked(), cancel.clicked())
}
const PAGE_ROWS: usize = 8;
fn page_range(ui: &mut egui::Ui, page: &mut usize, count: usize, prev: &str, next: &str) -> std::ops::Range<usize> {
    let pages = count.div_ceil(PAGE_ROWS).max(1);
    *page = (*page).min(pages - 1);
    if pages > 1 {
        ui.horizontal_wrapped(|ui| {
            if button(ui, prev, *page > 0) {
                *page -= 1;
            }
            ui.label(tf("Page {index} of {count}", &[("index", &(*page + 1).to_string()), ("count", &pages.to_string())]));
            if button(ui, next, *page + 1 < pages) {
                *page += 1;
            }
        });
    }
    let start = *page * PAGE_ROWS;
    start..(start + PAGE_ROWS).min(count)
}
fn browse(ui: &mut egui::Ui, index: &mut usize, count: usize, prev: &str, next: &str) {
    ui.horizontal_wrapped(|ui| {
        if button(ui, prev, *index > 0) {
            *index -= 1;
        }
        ui.label(tf(
            "Record {index} of {count}",
            &[("index", &(if count == 0 { 0 } else { *index + 1 }).to_string()), ("count", &count.to_string())],
        ));
        if button(ui, next, *index + 1 < count) {
            *index += 1;
        }
    });
}
fn short(text: &str) -> String {
    let mut chars = text.chars();
    let mut result: String = chars.by_ref().take(64).collect();
    if chars.next().is_some() {
        result.push('…');
    }
    result
}

impl ChoosePage {
    fn new(state: &LocalState) -> Self {
        Self {
            generation: 0,
            series: state.series_links().to_vec(),
            receipts: state.issued().to_vec(),
            series_page: 0,
            receipt_page: 0,
            choice: None,
        }
    }
    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        egui::ScrollArea::vertical().id_salt("export-choose").max_height(content_height(ui)).show(ui, |ui| {
            label(ui, t("Choose a series for a new packet, or explicitly retry an issued packet with its original ID and content."));
            if row(ui, "new-series", t("Create new outgoing series"), self.choice == Some(StartChoice::New)) {
                self.choice = Some(StartChoice::New);
            }
            let range = page_range(ui, &mut self.series_page, self.series.len(), t("Previous series"), t("Next series"));
            egui::ScrollArea::vertical().id_salt(("export-series", self.series_page)).max_height(150.0).show(ui, |ui| {
                for series in &self.series[range] {
                    let choice = StartChoice::Existing(series.clone());
                    if row(ui, series, &tf("New packet in series {id}", &[("id", series)]), self.choice.as_ref() == Some(&choice)) {
                        self.choice = Some(choice);
                    }
                }
            });
            ui.label(t("Issued packets (exact retry)"));
            if self.receipts.is_empty() {
                label(ui, t("No issued packets yet."));
            }
            let range = page_range(ui, &mut self.receipt_page, self.receipts.len(), t("Previous receipts"), t("Next receipts"));
            egui::ScrollArea::vertical().id_salt(("export-receipts", self.receipt_page)).max_height(150.0).show(ui, |ui| {
                for receipt in &self.receipts[range] {
                    let choice = StartChoice::Retry(Box::new(receipt.clone()));
                    if row(
                        ui,
                        &receipt.exchange_id,
                        &tf("Retry issued packet {id}", &[("id", &receipt.exchange_id)]),
                        self.choice.as_ref() == Some(&choice),
                    ) {
                        self.choice = Some(choice);
                    }
                }
            });
            if let Some(StartChoice::Retry(receipt)) = &self.choice {
                field(ui, t("Feedback series ID"), &receipt.series_id);
                field(ui, t("Exchange ID"), &receipt.exchange_id);
                field(ui, t("Payload fingerprint"), &receipt.payload_sha256);
                label(ui, t("Retry never samples current source or changes the original issued packet. Choose a different new external filename."));
            }
        });
        let (next, cancel) = footer(ui, t("Continue"), self.choice.is_some());
        (if next { self.choice.clone().map(Action::Choose) } else { None }, cancel)
    }
}

fn eligible(row: &LocalRow, series: &str) -> bool {
    row.series_id.as_deref().is_none_or(|known| known == series) && (row.enrollment.is_some() || !row.protected())
}
fn core_records<'a>(state: &'a LocalState, row: &LocalRow, series: &str) -> Vec<&'a StoredCore> {
    let Some(enrollment) = &row.enrollment else { return Vec::new() };
    state.cores().iter().filter(|core| core.series_id == series && core.core.thread_id == enrollment.thread_id).collect()
}
fn reply_records<'a>(state: &'a LocalState, row: &LocalRow, series: &str) -> Vec<&'a StoredReply> {
    let Some(enrollment) = &row.enrollment else { return Vec::new() };
    state
        .reply_versions()
        .iter()
        .filter(|record| {
            record.series_id == series
                && record.thread_id == enrollment.thread_id
                && !state.reply_tombstones().iter().any(|removed| removed.series_id == series && removed.reply_id == record.reply.reply_id)
        })
        .collect()
}
fn local_row<'a>(state: &'a LocalState, id: &str) -> Option<&'a LocalRow> {
    state.rows().iter().find(|row| row.local_id == id)
}
fn checked_choices(state: &LocalState, series: &str, choices: &BTreeMap<String, SelectedRow>) -> Result<Vec<ExportRow>, String> {
    if choices.is_empty() {
        return Err(t("Choose at least one outgoing comment.").into());
    }
    let mut rows = Vec::new();
    for (local_id, chosen) in choices {
        let row =
            local_row(state, local_id).filter(|row| eligible(row, series)).ok_or_else(|| t("Review preview is stale; reopen Review.").to_owned())?;
        let choice = match &row.enrollment {
            None if chosen.core.is_none() && chosen.replies.is_empty() => ExportChoice::EnrollLocal,
            Some(_) => {
                let core = chosen
                    .core
                    .as_ref()
                    .filter(|rev| core_records(state, row, series).iter().any(|record| &record.core.revision == *rev))
                    .ok_or_else(|| t("Choose one core revision for every included enrolled comment.").to_owned())?;
                let records = reply_records(state, row, series);
                let mut replies = Vec::new();
                for (id, revision) in &chosen.replies {
                    let reply = records
                        .iter()
                        .find(|record| record.reply.reply_id == *id && record.reply.revision == *revision)
                        .ok_or_else(|| t("Review preview is stale; reopen Review.").to_owned())?;
                    if reply.reply.parent_reply_id.as_ref().is_some_and(|parent| !chosen.replies.contains_key(parent)) {
                        return Err(t("Include each selected reply's parent explicitly.").into());
                    }
                    replies.push(ActiveReply { reply_id: id.clone(), revision: revision.clone() });
                }
                ExportChoice::Versions { core_revision: core.clone(), replies }
            }
            None => return Err(t("Review preview is stale; reopen Review.").into()),
        };
        rows.push(ExportRow { expected: row.clone(), choice });
    }
    Ok(rows)
}
fn reference_paths(state: &LocalState, series: &str, choices: &BTreeMap<String, SelectedRow>) -> BTreeSet<String> {
    choices
        .iter()
        .filter_map(|(id, selected)| {
            let row = local_row(state, id)?;
            if row.enrollment.is_none() {
                Some(row.projection.file.clone())
            } else {
                let revision = selected.core.as_ref()?;
                core_records(state, row, series).iter().find(|record| &record.core.revision == revision).map(|record| record.core.anchor.path.clone())
            }
        })
        .collect()
}
fn proposal(ui: &mut egui::Ui, value: Option<&str>) {
    if let Some(value) = value {
        field(ui, t("Suggested replacement"), value);
    }
}
fn core_detail(ui: &mut egui::Ui, thread: &wire::Thread) {
    field(ui, t("Thread ID"), &thread.thread_id);
    field(ui, t("Revision"), &thread.revision);
    if let Some(base) = &thread.base_revision {
        field(ui, t("Base revision"), base);
    }
    label(ui, format!("{} · {}–{}", thread.anchor.path, thread.anchor.start_char, thread.anchor.end_char));
    field(ui, t("Quoted text"), &thread.anchor.quote);
    field(ui, t("Comment"), &thread.body);
    proposal(ui, thread.proposal.as_deref());
    label(ui, tf("Shared status: {status}", &[("status", t(if thread.status == wire::Status::Resolved { "Resolved" } else { "Unresolved" }))]));
}
fn reply_detail(ui: &mut egui::Ui, reply: &wire::Reply) {
    field(ui, t("Reply"), &reply.body);
    field(ui, t("Reply ID"), &reply.reply_id);
    field(ui, t("Revision"), &reply.revision);
    if let Some(base) = &reply.base_revision {
        field(ui, t("Base revision"), base);
    }
    if let Some(parent) = &reply.parent_reply_id {
        field(ui, t("Parent reply ID"), parent);
    }
    label(ui, tf("Reply order: {index}", &[("index", &reply.order_hint.to_string())]));
}

impl OptionsPage {
    fn new(state: LocalState, series: String, new_series: bool) -> Self {
        let eligible = state.rows().iter().filter(|row| eligible(row, &series)).map(|row| row.local_id.clone()).collect();
        let predecessor_ids: BTreeSet<_> = state
            .issued()
            .iter()
            .chain(state.received())
            .filter(|receipt| receipt.series_id == series)
            .map(|receipt| receipt.exchange_id.clone())
            .collect();
        Self {
            generation: 0,
            state,
            series,
            new_series,
            link: false,
            previous: None,
            predecessor_ids: predecessor_ids.into_iter().collect(),
            eligible,
            selected: BTreeMap::new(),
            sampled: BTreeSet::new(),
            index: 0,
            row_page: 0,
            core_page: 0,
            reply_page: 0,
            inspected_reply: None,
            path_page: 0,
            previous_page: 0,
        }
    }
    fn ready(&self) -> bool {
        (!self.new_series || self.link) && checked_choices(&self.state, &self.series, &self.selected).is_ok()
    }

    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        egui::ScrollArea::vertical().id_salt("export-options").max_height(content_height(ui)).show(ui, |ui| {
            field(ui, t("Feedback series ID"), &self.series);
            if self.new_series {
                components::checkbox(ui, t("Link this new outgoing series to this project"), &mut self.link);
            }
            if !self.predecessor_ids.is_empty() {
                label(ui, t("Optional previous exchange (known receipt only)."));
                if row(ui, "no-previous", t("No previous exchange"), self.previous.is_none()) { self.previous = None; }
                let range = page_range(ui, &mut self.previous_page, self.predecessor_ids.len(), t("Previous receipts"), t("Next receipts"));
                egui::ScrollArea::vertical().id_salt(("export-predecessor", self.previous_page)).max_height(115.0).show(ui, |ui| {
                    for id in &self.predecessor_ids[range] {
                        if row(ui, id, id, self.previous.as_ref() == Some(id)) { self.previous = Some(id.clone()); }
                    }
                });
            }
            label(ui, tf("Selected {selected} of {count} eligible comments", &[("selected", &self.selected.len().to_string()), ("count", &self.eligible.len().to_string())]));
            label(ui, t("Protected unenrolled comments and comments linked to other series are not eligible. Removed comments and replies are not newly exported."));
            if self.eligible.is_empty() {
                label(ui, t("No eligible comments in this series. Cancel and choose another series or retry a receipt."));
            } else {
                let range = page_range(ui, &mut self.row_page, self.eligible.len(), t("Previous comments"), t("Next comments"));
                let previous_index = self.index;
                egui::ScrollArea::vertical().id_salt(("export-comments", self.row_page)).max_height(140.0).show(ui, |ui| {
                    for index in range {
                        let id = &self.eligible[index];
                        let included = if self.selected.contains_key(id) { t("Included") } else { t("Not included") };
                        let record = local_row(&self.state, id).map_or(String::new(), |row| short(&row.projection.text));
                        let text = format!("{id} · {included} · {record}");
                        if row(ui, id, &text, self.index == index) { self.index = index; }
                    }
                });
                if self.index != previous_index {
                    self.core_page = 0;
                    self.reply_page = 0;
                    self.inspected_reply = None;
                }
                if let Some(id) = self.eligible.get(self.index)
                    && let Some(record) = local_row(&self.state, id).cloned()
                {
                    self.show_row(ui, &record);
                }
            }
            // Sample only paths belonging to the exact chosen outgoing core
            // composition. A changed selection removes any obsolete opt-in.
            let paths: Vec<_> = reference_paths(&self.state, &self.series, &self.selected).into_iter().collect();
            self.sampled.retain(|path| paths.contains(path));
            if !paths.is_empty() {
                label(ui, t("Optional: sample only selected outgoing referenced source paths. No path is preselected."));
                let range = page_range(ui, &mut self.path_page, paths.len(), t("Previous paths"), t("Next paths"));
                egui::ScrollArea::vertical().id_salt(("export-sources", self.path_page)).max_height(115.0).show(ui, |ui| {
                    for index in range {
                        let path = &paths[index];
                        let mut sampled = self.sampled.contains(path);
                        ui.push_id(path, |ui| {
                            if path.chars().take(49).count() > 48 {
                                components::checkbox(ui, &tf("Sample outgoing path {index}", &[("index", &(index + 1).to_string())]), &mut sampled);
                                field(ui, t("Referenced path"), path);
                            } else {
                                components::checkbox(ui, &tf("Sample outgoing source: {path}", &[("path", path)]), &mut sampled);
                            }
                        });
                        if sampled { self.sampled.insert(path.clone()); } else { self.sampled.remove(path); }
                    }
                });
            }
            if let Err(error) = checked_choices(&self.state, &self.series, &self.selected) { label(ui, error); }
            label(ui, t("The next step chooses a new external .json name; no receipt or file is written until Confirm."));
        });
        let (next, cancel) = footer(ui, t("Choose export destination"), self.ready());
        (
            next.then(|| {
                Action::PickNew(Box::new(NewRequest {
                    link: self.link,
                    previous: self.previous.clone(),
                    rows: self.selected.clone(),
                    paths: self.sampled.iter().cloned().collect(),
                }))
            }),
            cancel,
        )
    }

    fn show_row(&mut self, ui: &mut egui::Ui, record: &LocalRow) {
        let id = &record.local_id;
        field(ui, t("Local record ID"), id);
        let mut included = self.selected.contains_key(id);
        if record.enrollment.is_none() {
            label(
                ui,
                t(
                    "Explicit enrollment assigns stable portable IDs and includes all current local replies. It preserves the original local record and detached/historical version.",
                ),
            );
            components::checkbox(ui, t("Enroll and include this comment with all current replies"), &mut included);
        } else {
            components::checkbox(ui, t("Include this enrolled comment"), &mut included);
        }
        if included {
            self.selected.entry(id.clone()).or_default();
        } else {
            self.selected.remove(id);
        }
        let Some(enrollment) = &record.enrollment else {
            label(ui, format!("{} · {}–{}", record.projection.file, record.projection.start, record.projection.end));
            field(ui, t("Quoted text"), &record.projection.quote);
            field(ui, t("Comment"), &record.projection.text);
            proposal(ui, record.projection.suggestion.as_deref());
            if let Some(version) = &record.local_source {
                field(ui, t("Declared source fingerprint"), &version.sha256);
            } else {
                label(ui, t("Detached (no historical fingerprint)"));
            }
            egui::ScrollArea::vertical().id_salt(("export-enroll-replies", id)).max_height(120.0).show(ui, |ui| {
                for reply in &record.projection.replies {
                    field(ui, t("Reply"), &reply.text);
                    if let Some(parent) = reply.parent {
                        label(ui, tf("Parent reply: {id}", &[("id", &(parent + 1).to_string())]));
                    }
                }
            });
            return;
        };
        if record.protected() {
            label(ui, t("Protected local decision is not sent. Only the selected shared version can leave this machine."));
        }
        if !included {
            label(ui, t("Include this comment to explicitly choose its core and reply versions."));
            return;
        }
        let Some(chosen) = self.selected.get_mut(id) else { return };
        let cores = core_records(&self.state, record, &self.series);
        label(ui, t("Choose exactly one retained core revision."));
        let range = page_range(ui, &mut self.core_page, cores.len(), t("Previous core revisions"), t("Next core revisions"));
        egui::ScrollArea::vertical().id_salt(("export-cores", id, self.core_page)).max_height(130.0).show(ui, |ui| {
            for stored in &cores[range] {
                let core = &stored.core;
                let kind = if core.revision == enrollment.core_revision { t("Active core revision") } else { t("Retained core revision") };
                let text = format!("{kind} · {} · {}", core.revision, short(&core.body));
                if row(ui, &core.revision, &text, chosen.core.as_ref() == Some(&core.revision)) {
                    chosen.core = Some(core.revision.clone());
                }
            }
        });
        if let Some(stored) = chosen.core.as_ref().and_then(|revision| cores.iter().find(|stored| &stored.core.revision == revision)) {
            egui::ScrollArea::vertical().id_salt(("export-core-detail", id, &stored.core.revision)).max_height(150.0).show(ui, |ui| {
                core_detail(ui, &stored.core);
                if let Some(version) = &stored.source {
                    field(ui, t("Declared source fingerprint"), &version.sha256);
                } else {
                    label(ui, t("Detached (no historical fingerprint)"));
                }
            });
        }
        let replies = reply_records(&self.state, record, &self.series);
        label(ui, t("Choose reply versions explicitly (none by default). Select again to omit; include any parent. At most one version per reply."));
        let range = page_range(ui, &mut self.reply_page, replies.len(), t("Previous reply versions"), t("Next reply versions"));
        egui::ScrollArea::vertical().id_salt(("export-replies", id, self.reply_page)).max_height(145.0).show(ui, |ui| {
            for stored in &replies[range] {
                let reply = &stored.reply;
                let pick = chosen.replies.get(&reply.reply_id) == Some(&reply.revision);
                let text = format!("{} · {} · {}", reply.reply_id, reply.revision, short(&reply.body));
                if row(ui, &reply.revision, &text, pick) {
                    self.inspected_reply = Some(reply.revision.clone());
                    if pick {
                        chosen.replies.remove(&reply.reply_id);
                    } else {
                        chosen.replies.insert(reply.reply_id.clone(), reply.revision.clone());
                    }
                }
            }
        });
        if let Some(stored) = self.inspected_reply.as_ref().and_then(|revision| replies.iter().find(|stored| &stored.reply.revision == revision)) {
            egui::ScrollArea::vertical()
                .id_salt(("export-reply-detail", id, &stored.reply.revision))
                .max_height(120.0)
                .show(ui, |ui| reply_detail(ui, &stored.reply));
        }
    }
}

fn raw_ranges(raw: &str) -> Vec<std::ops::Range<usize>> {
    const CHUNK: usize = 8192;
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < raw.len() {
        let mut end = (start + CHUNK).min(raw.len());
        while !raw.is_char_boundary(end) {
            end -= 1;
        }
        ranges.push(start..end);
        start = end;
    }
    ranges
}
impl PreviewPage {
    fn new(preview: &ExportPreview, retry: bool) -> Result<Self, String> {
        let raw = std::str::from_utf8(preview.encoded_preview()).map_err(|error| error.to_string())?.to_owned();
        let ranges = raw_ranges(&raw);
        Ok(Self {
            generation: 0,
            path: preview.path().to_owned(),
            packet: preview.packet().clone(),
            raw,
            raw_ranges: ranges,
            raw_page: 0,
            show_raw: false,
            threads: preview.threads().to_vec(),
            anchors: preview.anchors().to_vec(),
            retry,
            row: 0,
            omission_page: 0,
        })
    }
    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        egui::ScrollArea::vertical().id_salt("export-preview").max_height(content_height(ui)).show(ui, |ui| {
            field(ui, t("Selected export destination"), &self.path.display().to_string());
            field(ui, t("Feedback series ID"), &self.packet.series_id);
            field(ui, t("Exchange ID"), &self.packet.exchange_id);
            if let Some(previous) = &self.packet.previous_exchange_id {
                field(ui, t("Previous exchange ID"), previous);
            }
            field(ui, t("Manifest fingerprint"), &self.packet.manifest_sha256);
            field(ui, t("Payload fingerprint"), &self.packet.payload_sha256);
            label(ui, tf("Exact portable JSON: {count} bytes", &[("count", &self.raw.len().to_string())]));
            label(
                ui,
                t("The packet contains only selected feedback, relative source paths/versions, quotes, proposals and replies. These may be private."),
            );
            if self.retry {
                label(ui, t("Exact issued receipt retry. No current source has been sampled."));
            } else {
                label(ui, t("Confirm records the issued receipt before publishing the selected new file. No automatic retry or overwrite."));
            }
            components::checkbox(ui, t("Show exact portable JSON"), &mut self.show_raw);
            if self.show_raw {
                browse(ui, &mut self.raw_page, self.raw_ranges.len(), t("Previous JSON page"), t("Next JSON page"));
                if let Some(range) = self.raw_ranges.get(self.raw_page) {
                    egui::ScrollArea::vertical().id_salt(("export-json", self.raw_page)).max_height(220.0).show(ui, |ui| {
                        label(ui, &self.raw[range.clone()]);
                    });
                }
            }
            let old = self.row;
            browse(ui, &mut self.row, self.packet.threads.len(), t("Previous outgoing comment"), t("Next outgoing comment"));
            if old != self.row {
                self.omission_page = 0;
            }
            if let Some(thread) = self.packet.threads.get(self.row) {
                egui::ScrollArea::vertical().id_salt(("export-preview-thread", self.row)).max_height(260.0).show(ui, |ui| {
                    if let Some(info) = self.threads.iter().find(|info| info.thread_id == thread.thread_id) {
                        if info.enrolled_now {
                            label(ui, t("This explicit enrollment assigns portable IDs."));
                        }
                        if info.previously_removed {
                            label(ui, t("Previously removed; remains removed."));
                        }
                        match info.source_status {
                            OutboundSourceStatus::Detached => label(ui, t("Detached (no historical fingerprint)")),
                            OutboundSourceStatus::HistoricalOrUnavailable => label(ui, t("Historical or unavailable source version")),
                            OutboundSourceStatus::MatchesSuppliedSample { unsaved } => {
                                label(ui, t(if unsaved { "Exact unsaved source sample" } else { "Exact saved source sample" }))
                            }
                        }
                        if let Some(anchor) = self.anchors.get(self.row) {
                            match &anchor.status {
                                ImportSampleStatus::NotSampled => label(ui, t("Not sampled; metadata only.")),
                                ImportSampleStatus::Unavailable { reason } => field(ui, t("Sample unavailable; metadata only."), reason),
                                ImportSampleStatus::Sampled { current, dirty, version_match, literal_range } => {
                                    field(ui, t("Current sampled fingerprint"), &current.sha256);
                                    label(ui, t(if *dirty { "Unsaved source sample" } else { "Saved source sample" }));
                                    field(ui, t("Source version match"), match_label(*version_match));
                                    field(ui, t("Literal range match"), match_label(*literal_range));
                                }
                            }
                        }
                        show_omissions(ui, self.row, &mut self.omission_page, info);
                    }
                    core_detail(ui, thread);
                    if let Some(version) = self
                        .packet
                        .source_versions
                        .iter()
                        .find(|version| version.path == thread.anchor.path && thread.anchor.source_sha256.as_ref() == Some(&version.sha256))
                    {
                        field(ui, t("Declared source fingerprint"), &version.sha256);
                        label(ui, tf("Source length: {count} bytes", &[("count", &version.byte_len.to_string())]));
                    }
                    for reply in &thread.replies {
                        reply_detail(ui, reply);
                    }
                });
            }
        });
        label(ui, t("No full source file, recovery data or protected local decision is included. You transfer the file yourself."));
        let (confirm, cancel) = footer(ui, t("Publish feedback file"), true);
        (confirm.then_some(Action::Confirm), cancel)
    }
}

fn show_omissions(ui: &mut egui::Ui, row: usize, page: &mut usize, info: &OutboundThreadPreview) {
    let cores = info.omitted_core_revisions.len();
    let replies = info.omitted_reply_versions.len();
    let count = cores + replies + info.omitted_compositions.len();
    label(ui, tf("Omitted retained alternatives: {count}", &[("count", &count.to_string())]));
    label(ui, t("Omitted alternatives and local-only associations/tombstones remain local."));
    if count > 0 {
        let range = page_range(ui, page, count, t("Previous omitted versions"), t("Next omitted versions"));
        egui::ScrollArea::vertical().id_salt(("export-omissions", row, *page)).max_height(100.0).show(ui, |ui| {
            for index in range {
                if index < cores {
                    field(ui, t("Omitted core revision"), &info.omitted_core_revisions[index]);
                } else if index < cores + replies {
                    let reply = &info.omitted_reply_versions[index - cores];
                    label(ui, format!("{} · {}", reply.reply_id, reply.revision));
                } else {
                    let composition = &info.omitted_compositions[index - cores - replies];
                    field(ui, t("Omitted composition"), &composition.core_revision);
                    for reply in &composition.replies {
                        label(ui, format!("{} · {}", reply.reply_id, reply.revision));
                    }
                }
            }
        });
    }
    if !info.selected_previously_removed_reply_ids.is_empty() {
        label(ui, t("Exact retry includes originally issued replies that were later removed locally."));
    }
}

fn match_label(value: wire::AnchorMatch) -> &'static str {
    match value {
        wire::AnchorMatch::Detached => t("Detached (no historical fingerprint)"),
        wire::AnchorMatch::Invalid => t("Invalid range or quote"),
        wire::AnchorMatch::ChangedVersion => t("Historical or changed source version"),
        wire::AnchorMatch::Ambiguous => t("Ambiguous quote"),
        wire::AnchorMatch::Exact => t("Exact unique match in sample"),
    }
}
impl FailurePage {
    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        egui::ScrollArea::vertical().id_salt("export-failure").max_height(content_height(ui)).show(ui, |ui| {
            label(ui, t(if self.uncertain { "File publication is unverified. Do not overwrite or delete the chosen name." }
                else { "The final file was not published." }));
            label(ui, t("The issued receipt was verified. Reopen its checked state before an explicit retry with the same packet ID and a different new filename."));
            field(ui, t("Feedback series ID"), &self.receipt.series_id);
            field(ui, t("Exchange ID"), &self.receipt.exchange_id);
            field(ui, t("Selected export destination"), &self.path.display().to_string());
            field(ui, t("Error"), &self.message);
            if let Some(candidate) = &self.candidate {
                field(ui, t("Diagnostic candidate stage path (ownership not verified)"), &candidate.display().to_string());
                label(ui, t("This candidate may remain or belong to another process. Do not automatically remove it."));
            }
        });
        let (retry, cancel) = footer(ui, t("Retry same issued packet"), true);
        (retry.then_some(Action::Retry), cancel)
    }
}

impl PhoTypesetApp {
    fn export_scope(&self) -> Result<ExchangeScope, String> {
        if self.review_acceptance.is_some() || self.lifecycle_blocked() {
            return Err(t("Finish any live acceptance or lifecycle confirmation before exporting.").into());
        }
        let root = self.session.project().ok_or_else(|| t("Open a project to review comments.").to_owned())?.root().to_owned();
        Ok(ExchangeScope { epoch: self.review_runtime.epoch(), root, revision: self.session.revision() })
    }
    fn verify_export_scope(&self, expected: &ExchangeScope) -> Result<(), String> {
        if &self.export_scope()? != expected {
            return Err(t("Review preview is stale; reopen Review.").into());
        }
        Ok(())
    }
    pub(crate) fn begin_versioned_export(&mut self, view: VersionedReviewView) {
        let result = (|| {
            let scope = self.export_scope()?;
            view.verify_current(&self.session).map_err(|error| error.to_string())?;
            let mut page = ChoosePage::new(view.state());
            page.generation = self.review_runtime.put(Slot::ExportChoose { view: Box::new(view), scope });
            self.dialogs.open(dialogs::AppDialog::ReviewExport { page: Box::new(Page::Choose(Box::new(page))) });
            Ok::<_, String>(())
        })();
        if let Err(error) = result {
            self.notify_error(error);
        }
    }
    fn show_export_options(&mut self, view: VersionedReviewView, scope: ExchangeScope, series: String, new_series: bool) {
        let mut page = OptionsPage::new(view.state().clone(), series.clone(), new_series);
        page.generation = self.review_runtime.put(Slot::ExportOptions { view: Box::new(view), scope, series, new_series });
        self.dialogs.open(dialogs::AppDialog::ReviewExport { page: Box::new(Page::Options(Box::new(page))) });
    }
    fn show_export_preview(&mut self, preview: ExportPreview, scope: ExchangeScope, retry: bool) -> Result<(), String> {
        let mut page = PreviewPage::new(&preview, retry)?;
        page.generation = self.review_runtime.put(Slot::ExportPreview { preview: Box::new(preview), scope });
        self.dialogs.open(dialogs::AppDialog::ReviewExport { page: Box::new(Page::Preview(Box::new(page))) });
        Ok(())
    }
    fn pick_retry(&mut self, view: VersionedReviewView, scope: ExchangeScope, receipt: Receipt) -> Result<(), String> {
        self.verify_export_scope(&scope)?;
        view.verify_current(&self.session).map_err(|error| error.to_string())?;
        if !view.state().issued().contains(&receipt) {
            return Err(t("Review preview is stale; reopen Review.").into());
        }
        let Some(path) = pick_export() else { return Ok(()) };
        self.verify_export_scope(&scope)?;
        let selection = view.select_export(&self.session, &path, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
        let preview = selection.prepare_retry(&self.session, receipt, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
        self.show_export_preview(preview, scope, true)
    }
    fn pick_new(
        &mut self,
        view: VersionedReviewView,
        scope: ExchangeScope,
        series: String,
        new_series: bool,
        choice: NewRequest,
    ) -> Result<(), String> {
        self.verify_export_scope(&scope)?;
        view.verify_current(&self.session).map_err(|error| error.to_string())?;
        if new_series && !choice.link {
            return Err(t("Link this new outgoing series to this project").into());
        }
        let rows = checked_choices(view.state(), &series, &choice.rows)?;
        let paths = reference_paths(view.state(), &series, &choice.rows);
        if choice.paths.iter().any(|path| !paths.contains(path)) {
            return Err(t("Review preview is stale; reopen Review.").into());
        }
        let exchange = wire::new_id().map_err(|error| error.to_string())?;
        let count =
            rows.iter().filter(|row| matches!(row.choice, ExportChoice::EnrollLocal)).map(|row| 1 + row.expected.projection.replies.len()).sum();
        let ids = IdPool::generate(count).map_err(|error| error.to_string())?;
        let request =
            ExportRequest { series_id: series, exchange_id: exchange, previous_exchange_id: choice.previous, link_new_series: choice.link, rows };
        let Some(path) = pick_export() else { return Ok(()) };
        self.verify_export_scope(&scope)?;
        let selection = view.select_export(&self.session, &path, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
        let preview =
            selection.prepare_new(&self.session, request, &choice.paths, ids, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
        self.show_export_preview(preview, scope, false)
    }
    pub(crate) fn versioned_export_action(&mut self, generation: u64, action: Action) {
        let result = (|| {
            let slot = self.review_runtime.take(generation)?;
            match (slot, action) {
                (Slot::ExportChoose { view, scope }, Action::Choose(choice)) => {
                    self.verify_export_scope(&scope)?;
                    view.verify_current(&self.session).map_err(|error| error.to_string())?;
                    match choice {
                        StartChoice::Retry(receipt) => self.pick_retry(*view, scope, *receipt)?,
                        StartChoice::Existing(series) if view.state().series_links().contains(&series) => {
                            self.show_export_options(*view, scope, series, false)
                        }
                        StartChoice::New => {
                            let series = wire::new_id().map_err(|error| error.to_string())?;
                            if view.state().series_links().contains(&series) {
                                return Err(t("Review preview is stale; reopen Review.").into());
                            }
                            self.show_export_options(*view, scope, series, true);
                        }
                        _ => return Err(t("Review preview is stale; reopen Review.").into()),
                    }
                }
                (Slot::ExportOptions { view, scope, series, new_series }, Action::PickNew(choice)) => {
                    self.pick_new(*view, scope, series, new_series, *choice)?;
                }
                (Slot::ExportPreview { preview, scope }, Action::Confirm) => {
                    self.verify_export_scope(&scope)?;
                    let outcome = preview.confirm(&self.session, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
                    self.review.invalidate();
                    match outcome {
                        ExportOutcome::Published { path, .. } => {
                            self.notify(tf("Feedback exported to {path}", &[("path", &path.display().to_string())]))
                        }
                        ExportOutcome::ReceiptVerified { path, receipt, failure, .. } => {
                            let (message, candidate, uncertain) = match failure {
                                ExportFileFailure::NotPublished { message, staged_candidate } => (message, staged_candidate, false),
                                ExportFileFailure::PublicationUnverified { message, staged_candidate } => (message, Some(staged_candidate), true),
                            };
                            let mut page = FailurePage { generation: 0, path, receipt: receipt.clone(), message, candidate, uncertain };
                            page.generation = self.review_runtime.put(Slot::ExportRetry { receipt, scope });
                            self.dialogs.open(dialogs::AppDialog::ReviewExport { page: Box::new(Page::Failure(Box::new(page))) });
                        }
                    }
                }
                (Slot::ExportRetry { receipt, scope }, Action::Retry) => {
                    // Explicit fresh checked reload only; no unchecked worktree
                    // or unpinned mode probe, no automatic retry or reissue.
                    self.verify_export_scope(&scope)?;
                    let view = ReviewStoreView::load(&self.session).and_then(ReviewStoreView::into_versioned).map_err(|error| error.to_string())?;
                    self.pick_retry(view, scope, receipt)?;
                }
                _ => return Err(t("Review preview is stale; reopen Review.").into()),
            }
            Ok::<_, String>(())
        })();
        if let Err(error) = result {
            self.review.invalidate();
            self.notify_error(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_versioned_export_json_pages_reassemble_exact_utf8() {
        let text = "𝄞λé".repeat(6000);
        let ranges = raw_ranges(&text);
        assert!(ranges.len() > 1);
        assert!(ranges.iter().all(|range| range.len() <= 8192 && text.is_char_boundary(range.start) && text.is_char_boundary(range.end)));
        assert_eq!(ranges.iter().map(|range| &text[range.clone()]).collect::<String>(), text);
    }
}
