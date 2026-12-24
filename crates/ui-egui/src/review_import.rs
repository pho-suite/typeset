//! Explicit portable feedback import. Only the generation-keyed runtime slot
//! owns checked packet/store/source pins. Dialog copies are display/options,
//! never publication authority. No source reads until the chosen sample step.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use pho_typeset_engine::{
    review_exchange::{self as wire, AnchorMatch, DecodedPacket},
    review_exchange_store::{
        IdPool, ImportAnchorPreview, ImportChoice, ImportPreview, ImportSampleStatus, ImportSelection, LegacyCandidate, LegacyChoice,
        LegacyDisposition, LocalRow, LocalState, MergeSummary, Publication, VersionedReviewView,
    },
};

use crate::{
    PhoTypesetApp, components, dialogs,
    i18n::{t, tf},
    review_runtime::Slot,
    widgets,
};

#[cfg(test)]
thread_local! {
    // Headless tests exercise the actual Manage action and dialog lifecycle,
    // substituting only the platform file chooser's explicit returned path.
    static PICKED_PACKET: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}
#[cfg(test)]
pub(crate) fn pick_next_packet(path: PathBuf) {
    PICKED_PACKET.with(|slot| *slot.borrow_mut() = Some(path));
}
fn pick_packet() -> Option<PathBuf> {
    #[cfg(test)]
    {
        PICKED_PACKET.with(|slot| slot.borrow_mut().take())
    }
    #[cfg(not(test))]
    {
        rfd::FileDialog::new().set_title(t("Choose feedback packet")).add_filter("JSON", &["json"]).pick_file()
    }
}

/// In-memory controller generation only. The typed Manage/selection/preview
/// already proves the store is versioned and holds the actual filesystem pins.
/// Never probe the current path's mode before those pins are revalidated.
#[derive(PartialEq, Eq)]
pub(crate) struct ImportScope {
    epoch: u64,
    root: PathBuf,
    revision: u64,
}

#[derive(Clone)]
pub(crate) enum SeriesChoice {
    Existing(String),
    New,
}

pub(crate) struct OptionsRequest {
    link: bool,
    choices: Vec<LegacyChoice>,
    paths: Vec<String>,
}
pub(crate) enum Action {
    ChooseSeries(SeriesChoice),
    Preview(Box<OptionsRequest>),
    Confirm,
}

#[derive(Clone)]
pub(crate) enum Page {
    Series(Box<SeriesPage>),
    Options(Box<OptionsPage>),
    Preview(Box<PreviewPage>),
}

#[derive(Clone)]
pub(crate) struct SeriesPage {
    generation: u64,
    path: String,
    links: Vec<String>,
    page: usize,
    choice: Option<SeriesChoice>,
}

#[derive(Clone)]
pub(crate) struct OptionsPage {
    generation: u64,
    path: String,
    series: String,
    packet: DecodedPacket,
    state: LocalState,
    link_required: bool,
    link: bool,
    paths: Vec<String>,
    sampled: BTreeSet<String>,
    candidates: Vec<LegacyCandidate>,
    legacy_choices: BTreeMap<String, LegacyDisposition>,
    legacy_digests: Vec<String>,
    legacy_replays: BTreeSet<String>,
    index: usize,
    path_page: usize,
    candidate_page: usize,
}

#[derive(Clone)]
pub(crate) struct PreviewPage {
    generation: u64,
    path: String,
    series: String,
    packet: DecodedPacket,
    before: LocalState,
    after: LocalState,
    anchors: Vec<ImportAnchorPreview>,
    summary: MergeSummary,
    index: usize,
}

impl Page {
    pub(crate) fn title(&self) -> &'static str {
        match self {
            Self::Series(_) => t("Choose feedback series"),
            Self::Options(_) => t("Import feedback options"),
            Self::Preview(_) => t("Confirm feedback import"),
        }
    }
    pub(crate) fn generation(&self) -> u64 {
        match self {
            Self::Series(page) => page.generation,
            Self::Options(page) => page.generation,
            Self::Preview(page) => page.generation,
        }
    }
    pub(crate) fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        ui.set_max_width(crate::theme::size::PDF_PANE.min(ui.available_width()));
        match self {
            Self::Series(page) => page.body(ui),
            Self::Options(page) => page.body(ui),
            Self::Preview(page) => page.body(ui),
        }
    }
}

fn content_height(ui: &egui::Ui) -> f32 {
    // Leave title/close and the explicit action footer reachable even at a
    // compact logical viewport; long packet paths/text must scroll, not expand it.
    (ui.ctx().content_rect().height() - 4.0 * crate::theme::size::DIALOG_HEADER).clamp(80.0, 560.0)
}

fn label(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(text).wrap().selectable(true));
}

fn field(ui: &mut egui::Ui, name: &str, value: &str) {
    ui.label(name);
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

fn browse(ui: &mut egui::Ui, index: &mut usize, count: usize) {
    ui.horizontal_wrapped(|ui| {
        if button(ui, t("Previous"), *index > 0) {
            *index -= 1;
        }
        ui.label(tf(
            "Record {index} of {count}",
            &[("index", &(if count == 0 { 0 } else { *index + 1 }).to_string()), ("count", &count.to_string())],
        ));
        if button(ui, t("Next"), *index + 1 < count) {
            *index += 1;
        }
    });
}

const PAGE_ROWS: usize = 8;
fn page_range(ui: &mut egui::Ui, page: &mut usize, count: usize, previous: &str, next: &str) -> std::ops::Range<usize> {
    let pages = count.div_ceil(PAGE_ROWS).max(1);
    *page = (*page).min(pages - 1);
    if pages > 1 {
        ui.horizontal_wrapped(|ui| {
            if button(ui, previous, *page > 0) {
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

fn exchange_identity(ui: &mut egui::Ui, packet: &DecodedPacket) {
    if let DecodedPacket::V2(packet) = packet {
        field(ui, t("Exchange ID"), &packet.exchange_id);
        if let Some(previous) = &packet.previous_exchange_id {
            field(ui, t("Previous exchange ID"), previous);
        }
    }
}

fn record_count(packet: &DecodedPacket) -> usize {
    match packet {
        DecodedPacket::V2(packet) => packet.threads.len(),
        DecodedPacket::Legacy(records) => records.len(),
    }
}

fn requested_paths(packet: &DecodedPacket) -> Vec<String> {
    let paths: BTreeSet<_> = match packet {
        DecodedPacket::V2(packet) => packet.threads.iter().map(|record| record.anchor.path.clone()).collect(),
        DecodedPacket::Legacy(records) => records.iter().map(|record| record.file.clone()).collect(),
    };
    paths.into_iter().collect()
}
fn proposal(ui: &mut egui::Ui, replacement: Option<&str>) {
    if let Some(replacement) = replacement {
        field(ui, t("Suggested replacement"), replacement);
    }
}
fn status(ui: &mut egui::Ui, resolved: bool) {
    label(ui, tf("Shared status: {status}", &[("status", t(if resolved { "Resolved" } else { "Unresolved" }))]));
}
fn incoming(ui: &mut egui::Ui, packet: &DecodedPacket, index: usize) {
    match packet {
        DecodedPacket::V2(packet) => {
            let Some(record) = packet.threads.get(index) else { return };
            field(ui, t("Thread ID"), &record.thread_id);
            field(ui, t("Revision"), &record.revision);
            label(ui, format!("{} · {}–{}", record.anchor.path, record.anchor.start_char, record.anchor.end_char));
            field(ui, t("Quoted text"), &record.anchor.quote);
            field(ui, t("Comment"), &record.body);
            proposal(ui, record.proposal.as_deref());
            status(ui, record.status == wire::Status::Resolved);
            for reply in &record.replies {
                field(ui, t("Reply"), &reply.body);
                label(ui, &reply.reply_id);
                label(ui, &reply.revision);
                if let Some(parent) = &reply.parent_reply_id {
                    label(ui, tf("Parent reply: {id}", &[("id", parent)]));
                }
            }
        }
        DecodedPacket::Legacy(records) => {
            let Some(record) = records.get(index) else { return };
            field(ui, t("Legacy record fingerprint"), &wire::legacy_digest(record));
            label(ui, format!("{} · {}–{}", record.file, record.start, record.end));
            field(ui, t("Quoted text"), &record.quote);
            field(ui, t("Comment"), &record.text);
            proposal(ui, record.suggestion.as_deref());
            label(ui, t(if record.resolved { "Resolved" } else { "Unresolved" }));
            for (index, reply) in record.replies.iter().enumerate() {
                label(ui, format!("{}: {}", index + 1, reply.text));
                if let Some(parent) = reply.parent {
                    label(ui, tf("Parent reply: {id}", &[("id", &(parent + 1).to_string())]));
                }
            }
        }
    }
}

fn local_row<'a>(state: &'a LocalState, id: &str) -> Option<(&'a LocalRow, bool)> {
    state
        .rows()
        .iter()
        .find(|row| row.local_id == id)
        .map(|row| (row, false))
        .or_else(|| state.removed().iter().find(|row| row.local_id == id).map(|row| (row, true)))
}

fn local_projection(ui: &mut egui::Ui, row: &LocalRow, removed: bool) {
    field(ui, t("Local record ID"), &row.local_id);
    if removed {
        label(ui, t("Previously removed; remains removed."));
    }
    if let Some(decision) = row.decision {
        use pho_typeset_engine::review_exchange_store::LocalDecision;
        label(ui, t("Protected local decision is preserved."));
        field(
            ui,
            t("Local decision"),
            match decision {
                LocalDecision::Pending => t("Pending"),
                LocalDecision::Accepted => t("Accepted"),
                LocalDecision::Rejected => t("Rejected"),
            },
        );
    }
    label(ui, format!("{} · {}–{}", row.projection.file, row.projection.start, row.projection.end));
    field(ui, t("Quoted text"), &row.projection.quote);
    field(ui, t("Comment"), &row.projection.text);
    proposal(ui, row.projection.suggestion.as_deref());
    label(ui, t(if row.projection.resolved { "Resolved" } else { "Unresolved" }));
    if let Some(enrollment) = &row.enrollment {
        field(ui, t("Active core revision"), &enrollment.core_revision);
    }
    for (index, reply) in row.projection.replies.iter().enumerate() {
        field(ui, t("Reply"), &reply.text);
        label(ui, &row.local_reply_ids[index]);
        if let Some(active) = row.enrollment.as_ref().and_then(|enrollment| enrollment.replies.get(index)) {
            label(ui, &active.reply_id);
            label(ui, &active.revision);
        }
        if let Some(parent) = reply.parent.and_then(|index| row.local_reply_ids.get(index as usize)) {
            label(ui, tf("Parent reply: {id}", &[("id", parent)]));
        }
    }
}

impl SeriesPage {
    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        egui::ScrollArea::vertical().id_salt("SeriesPage-content").max_height(content_height(ui)).show(ui, |ui| {
            field(ui, t("Selected packet"), &self.path);
            label(ui, t("Legacy feedback has no series identity. Choose an existing series or create a new one."));
            label(ui, t("Reuse the same series for legacy replay; a new series may create separate copies."));
            let range = page_range(ui, &mut self.page, self.links.len(), t("Previous series"), t("Next series"));
            egui::ScrollArea::vertical().id_salt("feedback-import-series").max_height(200.0).show(ui, |ui| {
                if row(ui, "new-series", t("Create new series"), matches!(self.choice, Some(SeriesChoice::New))) {
                    self.choice = Some(SeriesChoice::New);
                }
                for series in &self.links[range] {
                    if row(ui, series, series, matches!(&self.choice, Some(SeriesChoice::Existing(id)) if id == series)) {
                        self.choice = Some(SeriesChoice::Existing(series.clone()));
                    }
                }
            });
        });
        let (next, cancel) = footer(ui, t("Continue"), self.choice.is_some());
        (if next { self.choice.clone().map(Action::ChooseSeries) } else { None }, cancel)
    }
}

impl OptionsPage {
    fn from_selection(selection: &ImportSelection, series: String, candidates: Vec<LegacyCandidate>) -> Self {
        let link_required = !selection.state().series_links().contains(&series);
        let legacy_digests = match selection.packet() {
            DecodedPacket::Legacy(records) => records.iter().map(wire::legacy_digest).collect(),
            DecodedPacket::V2(_) => Vec::new(),
        };
        let legacy_replays =
            selection.state().legacy_aliases().iter().filter(|alias| alias.series_id == series).map(|alias| alias.digest.clone()).collect();
        Self {
            generation: 0,
            path: selection.path().display().to_string(),
            series,
            packet: selection.packet().clone(),
            state: selection.state().clone(),
            link_required,
            link: false,
            paths: requested_paths(selection.packet()),
            sampled: BTreeSet::new(),
            candidates,
            legacy_choices: BTreeMap::new(),
            legacy_digests,
            legacy_replays,
            index: 0,
            path_page: 0,
            candidate_page: 0,
        }
    }
    fn known_alias(&self, digest: &str) -> bool {
        self.legacy_replays.contains(digest)
    }
    fn ready(&self) -> bool {
        (!self.link_required || self.link)
            && self.legacy_digests.iter().all(|digest| self.known_alias(digest) || self.legacy_choices.contains_key(digest))
    }
    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        egui::ScrollArea::vertical().id_salt("OptionsPage-content").max_height(content_height(ui)).show(ui, |ui| {
            field(ui, t("Selected packet"), &self.path);
            field(ui, t("Feedback series ID"), &self.series);
            exchange_identity(ui, &self.packet);
            if self.link_required {
                components::checkbox(ui, t("Link this series to this project"), &mut self.link);
            } else {
                label(ui, t("This series is already linked to this project."));
            }
            // No source sample is preselected. The path names are untrusted packet
            // metadata until the checked adapter receives this explicit subset.
            label(ui, t("Optional: sample only selected referenced sources. Unselected paths remain metadata only."));
            let range = page_range(ui, &mut self.path_page, self.paths.len(), t("Previous paths"), t("Next paths"));
            egui::ScrollArea::vertical().id_salt(("feedback-import-samples", self.path_page)).max_height(110.0).show(ui, |ui| {
                for index in range {
                    let path = &self.paths[index];
                    let mut checked = self.sampled.contains(path);
                    ui.push_id(path, |ui| {
                        if path.chars().take(49).count() > 48 {
                            // Keep a potentially 4 KiB exact path selectable and
                            // wrapped without forcing a checkbox off the screen.
                            components::checkbox(ui, &tf("Sample path {index}", &[("index", &(index + 1).to_string())]), &mut checked);
                            field(ui, t("Referenced path"), path);
                        } else {
                            let title = tf("Sample source: {path}", &[("path", path)]);
                            components::checkbox(ui, &title, &mut checked);
                        }
                    });
                    if checked {
                        self.sampled.insert(path.clone());
                    } else {
                        self.sampled.remove(path);
                    }
                }
            });
            let prior_index = self.index;
            browse(ui, &mut self.index, record_count(&self.packet));
            if prior_index != self.index {
                self.candidate_page = 0;
            }
            egui::ScrollArea::vertical().id_salt(("feedback-import-options", self.index)).max_height(200.0).show(ui, |ui| {
                if let Some(digest) = self.legacy_digests.get(self.index).cloned() {
                    if self.known_alias(&digest) {
                        label(ui, t("Known legacy fingerprint; replay keeps the existing association."));
                    } else {
                        label(ui, t("Choose copy or associate for this legacy record. Association never replaces the local record."));
                        let selected = self.legacy_choices.get(&digest);
                        if row(ui, "copy", t("Import as separate copy"), selected == Some(&LegacyDisposition::Copy)) {
                            self.legacy_choices.insert(digest.clone(), LegacyDisposition::Copy);
                        }
                        let candidates: Vec<_> = self.candidates.iter().filter(|candidate| candidate.digest == digest).collect();
                        let range = page_range(ui, &mut self.candidate_page, candidates.len(), t("Previous candidates"), t("Next candidates"));
                        for candidate in &candidates[range] {
                            let kind = if candidate.exact { t("Exact candidate") } else { t("Partial candidate") };
                            let mut text = format!("{kind} · {}", candidate.local_id);
                            if candidate.removed {
                                text.push_str(&format!(" · {}", t("Previously removed; remains removed.")));
                            }
                            let disposition = LegacyDisposition::Associate { local_id: candidate.local_id.clone() };
                            if row(ui, &candidate.local_id, &text, self.legacy_choices.get(&digest) == Some(&disposition)) {
                                self.legacy_choices.insert(digest.clone(), disposition);
                            }
                        }
                        if let Some(LegacyDisposition::Associate { local_id }) = self.legacy_choices.get(&digest)
                            && let Some((candidate, removed)) = local_row(&self.state, local_id)
                        {
                            ui.label(t("Selected local candidate"));
                            local_projection(ui, candidate, removed);
                        }
                    }
                }
                ui.label(t("Incoming feedback"));
                incoming(ui, &self.packet, self.index);
            });
            if !self.ready() {
                label(ui, t("Link the series if needed and choose a disposition for every new legacy record."));
            }
        });
        let (next, cancel) = footer(ui, t("Preview import"), self.ready());
        (
            next.then(|| {
                Action::Preview(Box::new(OptionsRequest {
                    link: self.link,
                    choices: self
                        .legacy_choices
                        .iter()
                        .map(|(digest, disposition)| LegacyChoice { digest: digest.clone(), disposition: disposition.clone() })
                        .collect(),
                    paths: self.sampled.iter().cloned().collect(),
                }))
            }),
            cancel,
        )
    }
}

fn match_label(value: AnchorMatch) -> &'static str {
    match value {
        AnchorMatch::Detached => t("Detached (no historical fingerprint)"),
        AnchorMatch::Invalid => t("Invalid range or quote"),
        AnchorMatch::ChangedVersion => t("Historical or changed source version"),
        AnchorMatch::Ambiguous => t("Ambiguous quote"),
        AnchorMatch::Exact => t("Exact unique match in sample"),
    }
}
fn sample_status(ui: &mut egui::Ui, anchor: &ImportAnchorPreview) {
    if let Some(version) = &anchor.declared_version {
        field(ui, t("Declared source fingerprint"), &version.sha256);
        label(ui, tf("Source length: {count} bytes", &[("count", &version.byte_len.to_string())]));
    } else {
        label(ui, t("Detached (no historical fingerprint)"));
    }
    match &anchor.status {
        ImportSampleStatus::NotSampled => label(ui, t("Not sampled; metadata only.")),
        ImportSampleStatus::Unavailable { reason } => {
            field(ui, t("Sample unavailable; metadata only."), reason);
        }
        ImportSampleStatus::Sampled { current, dirty, version_match, literal_range } => {
            field(ui, t("Source fingerprint"), &current.sha256);
            label(ui, tf("Source length: {count} bytes", &[("count", &current.byte_len.to_string())]));
            label(ui, t(if *dirty { "Unsaved source sample" } else { "Saved source sample" }));
            field(ui, t("Source version match"), match_label(*version_match));
            field(ui, t("Literal range match"), match_label(*literal_range));
        }
    }
}

fn packet_row<'a>(state: &'a LocalState, packet: &DecodedPacket, series: &str, index: usize) -> Option<(&'a LocalRow, bool)> {
    match packet {
        DecodedPacket::V2(packet) => {
            let thread = packet.threads.get(index)?;
            for (removed, rows) in [(false, state.rows()), (true, state.removed())] {
                if let Some(row) = rows.iter().find(|row| {
                    row.series_id.as_deref() == Some(series)
                        && row.enrollment.as_ref().is_some_and(|enrollment| enrollment.thread_id == thread.thread_id)
                }) {
                    return Some((row, removed));
                }
            }
            None
        }
        DecodedPacket::Legacy(records) => {
            let digest = wire::legacy_digest(records.get(index)?);
            let alias = state.legacy_aliases().iter().find(|alias| alias.series_id == series && alias.digest == digest)?;
            local_row(state, &alias.local_id)
        }
    }
}

impl PreviewPage {
    fn new(preview: &ImportPreview, series: String) -> Self {
        Self {
            generation: 0,
            path: preview.path().display().to_string(),
            series,
            packet: preview.packet().clone(),
            before: preview.before().clone(),
            after: preview.proposed().clone(),
            anchors: preview.anchors().to_vec(),
            summary: preview.summary().clone(),
            index: 0,
        }
    }
    fn body(&mut self, ui: &mut egui::Ui) -> (Option<Action>, bool) {
        egui::ScrollArea::vertical().id_salt("PreviewPage-content").max_height(content_height(ui)).show(ui, |ui| {
        field(ui, t("Selected packet"), &self.path);
        field(ui, t("Feedback series ID"), &self.series);
        exchange_identity(ui, &self.packet);
        if self.summary.linked_series {
            label(ui, t("This import links a new series."));
        }
        if self.before == self.after {
            label(ui, t("No metadata changes; replay is unchanged."));
        }
        label(
            ui,
            tf(
                "Added: {threads} comments, {replies} replies · Updated: {cores} comments, {reply_updates} replies",
                &[
                    ("threads", &self.summary.added_threads.to_string()),
                    ("replies", &self.summary.added_replies.to_string()),
                    ("cores", &self.summary.updated_cores.to_string()),
                    ("reply_updates", &self.summary.updated_replies.to_string()),
                ],
            ),
        );
        label(
            ui,
            tf(
                "Held versions: {held} · Protected records: {protected} · Previously removed: {removed} · Replays: {replays} · Legacy associations: {associated}",
                &[
                    ("held", &self.summary.held_versions.to_string()),
                    ("protected", &self.summary.protected_threads.to_string()),
                    ("removed", &self.summary.previously_removed.to_string()),
                    ("replays", &self.summary.replays.to_string()),
                    ("associated", &self.summary.legacy_associated.to_string()),
                ],
            ),
        );
        if self.summary.receipt_added {
            label(ui, t("A new exchange receipt will be recorded."));
        }
        if self.summary.held_versions > 0 {
            label(ui, t("Conflicting incoming versions are retained, not silently substituted."));
        }
        browse(ui, &mut self.index, record_count(&self.packet));
        egui::ScrollArea::vertical().id_salt(("feedback-import-preview", self.index)).max_height(250.0).show(ui, |ui| {
            if let Some(anchor) = self.anchors.get(self.index) {
                sample_status(ui, anchor);
            }
            ui.label(t("Incoming feedback"));
            incoming(ui, &self.packet, self.index);
            let after = packet_row(&self.after, &self.packet, &self.series, self.index);
            let before = packet_row(&self.before, &self.packet, &self.series, self.index)
                .or_else(|| after.and_then(|(row, _)| local_row(&self.before, &row.local_id)));
            if let Some((row, removed)) = before
                && before != after
            {
                ui.label(t("Before"));
                local_projection(ui, row, removed);
            }
            if let Some((row, removed)) = after {
                ui.label(t(if before == after { "Local record unchanged" } else { "After" }));
                local_projection(ui, row, removed);
                if let DecodedPacket::V2(packet) = &self.packet
                    && let Some(thread) = packet.threads.get(self.index)
                    && let Some(enrollment) = &row.enrollment
                {
                    if enrollment.core_revision != thread.revision {
                        label(ui, t("Incoming core revision is retained but not active."));
                    }
                    for reply in &thread.replies {
                        if !enrollment.replies.iter().any(|active| active.reply_id == reply.reply_id && active.revision == reply.revision) {
                            label(ui, tf("Incoming reply revision is not active: {id}", &[("id", &reply.revision)]));
                        }
                    }
                }
            }
        });
        label(ui, t("Source samples and fingerprints are consistency checks, not authorization to apply feedback."));
        });
        label(ui, t("Confirm imports feedback metadata only. No source is edited or saved; no automatic anchor relocation."));
        let (confirm, cancel) = footer(ui, t("Import feedback"), true);
        (confirm.then_some(Action::Confirm), cancel)
    }
}

impl PhoTypesetApp {
    fn import_scope(&self) -> Result<ImportScope, String> {
        if self.review_acceptance.is_some() {
            return Err(t("Open versioned Review and finish any live acceptance before importing.").into());
        }
        let project = self.session.project().ok_or_else(|| t("Open a project to review comments.").to_owned())?;
        Ok(ImportScope { epoch: self.review_runtime.epoch(), root: project.root().to_owned(), revision: self.session.revision() })
    }

    fn verify_import_scope(&self, scope: &ImportScope) -> Result<(), String> {
        if &self.import_scope()? != scope {
            return Err(t("Review preview is stale; reopen Review.").into());
        }
        Ok(())
    }

    pub(crate) fn begin_versioned_import(&mut self, view: VersionedReviewView) {
        let result = (|| {
            let scope = self.import_scope()?;
            view.verify_current(&self.session).map_err(|error| error.to_string())?;
            let Some(path) = pick_packet() else { return Ok(None) };
            self.verify_import_scope(&scope)?;
            // Transfer the actual Manage snapshot: even an ABA switch during
            // the picker cannot replace its pinned identity with a new one.
            let selection = view.select_import(&self.session, &path, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
            Ok::<_, String>(Some((selection, scope)))
        })();
        match result {
            Ok(Some((selection, scope))) => {
                if let DecodedPacket::V2(packet) = selection.packet() {
                    let series = packet.series_id.clone();
                    self.show_import_options(selection, series, Vec::new(), scope);
                } else {
                    let mut page = SeriesPage {
                        generation: 0,
                        path: selection.path().display().to_string(),
                        links: selection.state().series_links().to_vec(),
                        page: 0,
                        choice: None,
                    };
                    page.generation = self.review_runtime.put(Slot::ImportSelection { selection: Box::new(selection), series: None, scope });
                    self.dialogs.open(dialogs::AppDialog::ReviewImport { page: Box::new(Page::Series(Box::new(page))) });
                }
            }
            Ok(None) => {
                self.review.invalidate();
            }
            Err(error) => {
                self.review.invalidate();
                self.notify_error(error);
            }
        }
    }

    fn show_import_options(&mut self, selection: ImportSelection, series: String, candidates: Vec<LegacyCandidate>, scope: ImportScope) {
        let mut page = OptionsPage::from_selection(&selection, series.clone(), candidates);
        page.generation = self.review_runtime.put(Slot::ImportSelection { selection: Box::new(selection), series: Some(series), scope });
        self.dialogs.open(dialogs::AppDialog::ReviewImport { page: Box::new(Page::Options(Box::new(page))) });
    }

    pub(crate) fn versioned_import_action(&mut self, generation: u64, action: Action) {
        let result = (|| {
            // Consume the exact one-shot slot even on failure. Neither an old
            // modal result nor an uncertain publication can retry the old plan.
            let slot = self.review_runtime.take(generation)?;
            match (slot, action) {
                (Slot::ImportSelection { selection, series: None, scope }, Action::ChooseSeries(choice)) => {
                    self.verify_import_scope(&scope)?;
                    let series = match choice {
                        SeriesChoice::Existing(id) if selection.state().series_links().contains(&id) => id,
                        SeriesChoice::New => {
                            let id = wire::new_id().map_err(|error| error.to_string())?;
                            if selection.state().series_links().contains(&id) {
                                return Err(t("Review preview is stale; reopen Review.").into());
                            }
                            id
                        }
                        _ => return Err(t("Review preview is stale; reopen Review.").into()),
                    };
                    let candidates =
                        selection.legacy_candidates(&self.session, &series, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
                    self.show_import_options(*selection, series, candidates, scope);
                }
                (Slot::ImportSelection { selection, series: Some(series), scope }, Action::Preview(request)) => {
                    self.verify_import_scope(&scope)?;
                    let (choice, count) = match selection.packet() {
                        DecodedPacket::V2(packet) => (
                            ImportChoice::V2 { series_id: series.clone(), link_new_series: request.link },
                            packet.threads.len() + packet.threads.iter().map(|thread| thread.replies.len()).sum::<usize>(),
                        ),
                        DecodedPacket::Legacy(records) => (
                            ImportChoice::Legacy { series_id: series.clone(), link_new_series: request.link, choices: request.choices },
                            records.len() + records.iter().map(|record| record.replies.len()).sum::<usize>(),
                        ),
                    };
                    let ids = IdPool::generate(count).map_err(|error| error.to_string())?;
                    let preview = selection
                        .prepare(&self.session, choice, &request.paths, ids, self.review_acceptance.is_some())
                        .map_err(|error| error.to_string())?;
                    let mut page = PreviewPage::new(&preview, series);
                    page.generation = self.review_runtime.put(Slot::ImportPreview { preview: Box::new(preview), scope });
                    self.dialogs.open(dialogs::AppDialog::ReviewImport { page: Box::new(Page::Preview(Box::new(page))) });
                }
                (Slot::ImportPreview { preview, scope }, Action::Confirm) => {
                    self.verify_import_scope(&scope)?;
                    let result = preview.confirm(&self.session, self.review_acceptance.is_some()).map_err(|error| error.to_string())?;
                    self.review.invalidate();
                    self.notify(t(match result {
                        Publication::Published { .. } => "Feedback imported.",
                        Publication::Unchanged => "Feedback already imported; no metadata changed.",
                    }));
                }
                _ => return Err(t("Review preview is stale; reopen Review.").into()),
            }
            Ok::<(), String>(())
        })();
        if let Err(error) = result {
            self.review.invalidate();
            self.notify_error(error);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use pho_typeset_engine::{Session, review_exchange_store::ReviewStoreView};
    use std::{
        fs, io,
        path::Path,
        time::{Duration, SystemTime},
    };

    type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

    // A wholly disposable private state root; these tests never rename the
    // UI's shared test recovery directory or inspect any real private state.
    struct Fixture {
        _temp: tempfile::TempDir,
        app: PhoTypesetApp,
        state: PathBuf,
        store: PathBuf,
        packet: PathBuf,
    }
    impl Fixture {
        fn new() -> TestResult<Self> {
            let temp = tempfile::tempdir()?;
            let base = temp.path().canonicalize()?;
            let root = base.join("project");
            let state = base.join("private-recovery");
            let packet = base.join("packet.json");
            fs::create_dir(&root)?;
            fs::write(root.join("main.tex"), b"text")?;
            let mut app = PhoTypesetApp::empty();
            app.session = Session::with_recovery(state.clone());
            app.session.open_project(&root)?;
            let raw = ReviewStoreView::load(&app.session)?;
            let store = raw.store_path();
            assert!(matches!(raw.prepare_upgrade(&app.session, false)?.confirm(&app.session, false)?, Publication::Published { .. }));
            let mut portable = wire::ExchangePacket {
                format: wire::FORMAT.into(),
                version: wire::VERSION,
                series_id: format!("{:032x}", 1),
                exchange_id: format!("{:032x}", 2),
                previous_exchange_id: None,
                manifest_sha256: String::new(),
                payload_sha256: String::new(),
                source_versions: Vec::new(),
                threads: vec![wire::Thread {
                    thread_id: format!("{:032x}", 3),
                    revision: String::new(),
                    base_revision: None,
                    anchor: wire::Anchor { path: "main.tex".into(), source_sha256: None, start_char: 0, end_char: 4, quote: "text".into() },
                    body: "Incoming note".into(),
                    proposal: None,
                    status: wire::Status::Open,
                    replies: Vec::new(),
                }],
            };
            portable.threads[0].revision = wire::thread_revision(&portable.series_id, &portable.threads[0]);
            portable.manifest_sha256 = wire::manifest_digest(&portable.source_versions);
            portable.payload_sha256 = wire::payload_digest(&portable);
            fs::write(&packet, wire::encode_v2(&portable)?)?;
            Ok(Self { _temp: temp, app, state, store, packet })
        }
        fn view(&self) -> pho_typeset_engine::review_exchange_store::StoreResult<VersionedReviewView> {
            ReviewStoreView::load(&self.app.session)?.into_versioned()
        }
        fn replace_store(&self) -> io::Result<PathBuf> {
            let old = self.store.with_extension("old");
            fs::rename(&self.store, &old)?;
            fs::write(&self.store, REPLACEMENT)?;
            Ok(old)
        }
        fn replace_parent(&self) -> io::Result<PathBuf> {
            let old = self.state.with_file_name("old-private-recovery");
            fs::rename(&self.state, &old)?;
            fs::create_dir(&self.state)?;
            fs::write(&self.store, REPLACEMENT)?;
            // A same-name replacement lock is not the actual held lock.
            let name = self
                .store
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.strip_prefix("comments-"))
                .ok_or_else(|| io::Error::other("expected synthetic comments filename"))?;
            let folder = self.state.join(name);
            fs::create_dir(&folder)?;
            fs::write(folder.join("lock"), b"")?;
            Ok(old.join(self.store.file_name().ok_or_else(|| io::Error::other("missing synthetic comments filename"))?))
        }
    }

    const REPLACEMENT: &[u8] = b"synthetic private bytes; not an import or mode marker";

    fn old_atime(path: &Path) -> io::Result<SystemTime> {
        fs::File::open(path)?.set_times(fs::FileTimes::new().set_accessed(SystemTime::UNIX_EPOCH + Duration::from_secs(60)))?;
        fs::metadata(path)?.accessed()
    }

    fn assert_failed_without_probe(app: &PhoTypesetApp, probes: usize, replacement: &Path, accessed: SystemTime) -> io::Result<()> {
        assert!(!app.review_runtime.has_slot(), "stale import must consume its slot");
        assert!(app.toast.as_ref().is_some_and(|toast| toast.error));
        // This assertion catches the vulnerable raw path probe even on a
        // noatime mount. The access timestamp additionally checks the synthetic
        // replacement bytes themselves on normal atime/relatime mounts.
        assert_eq!(crate::review_runtime::mode_probe_count(), probes);
        assert_eq!(fs::metadata(replacement)?.accessed()?, accessed);
        assert_eq!(fs::read(replacement)?, REPLACEMENT);
        Ok(())
    }

    #[test]
    fn review_import_stale_manage_store_refuses_before_private_mode_probe_or_picker() -> TestResult<()> {
        let mut fixture = Fixture::new()?;
        let view = fixture.view()?;
        let original = fs::read(&fixture.store)?;
        let old = fixture.replace_store()?;
        let accessed = old_atime(&fixture.store)?;
        let probes = crate::review_runtime::mode_probe_count();
        pick_next_packet(fixture.packet.clone());
        fixture.app.begin_versioned_import(view);
        assert_failed_without_probe(&fixture.app, probes, &fixture.store, accessed)?;
        // The test's native-picker return is still waiting: the checked
        // Manage store was rejected before the picker could be called.
        assert_eq!(PICKED_PACKET.with(|slot| slot.borrow_mut().take()), Some(fixture.packet.clone()));
        assert_eq!(fs::read(old)?, original);
        Ok(())
    }

    #[test]
    fn review_import_stale_selection_parent_refuses_before_private_mode_probe_or_preview() -> TestResult<()> {
        let mut fixture = Fixture::new()?;
        let view = fixture.view()?;
        let probes = crate::review_runtime::mode_probe_count();
        pick_next_packet(fixture.packet.clone());
        fixture.app.begin_versioned_import(view);
        assert!(fixture.app.review_runtime.has_slot(), "valid typed selection should not need the global mode path");
        assert_eq!(crate::review_runtime::mode_probe_count(), probes);
        let generation = match fixture.app.dialogs.get_mut::<dialogs::AppDialog>() {
            Some(dialogs::AppDialog::ReviewImport { page }) => page.generation(),
            _ => return Err("expected checked import options".into()),
        };
        let original = fs::read(&fixture.store)?;
        let old = fixture.replace_parent()?;
        let accessed = old_atime(&fixture.store)?;
        fixture
            .app
            .versioned_import_action(generation, Action::Preview(Box::new(OptionsRequest { link: true, choices: Vec::new(), paths: Vec::new() })));
        assert_failed_without_probe(&fixture.app, probes, &fixture.store, accessed)?;
        assert_eq!(fs::read(old)?, original);
        Ok(())
    }

    #[test]
    fn review_import_stale_preview_store_refuses_before_private_mode_probe_or_publication() -> TestResult<()> {
        let mut fixture = Fixture::new()?;
        let series = format!("{:032x}", 1);
        let scope = fixture.app.import_scope()?;
        let selection = fixture.view()?.select_import(&fixture.app.session, &fixture.packet, false)?;
        let preview = selection.prepare(
            &fixture.app.session,
            ImportChoice::V2 { series_id: series, link_new_series: true },
            &[],
            IdPool::generate(1)?,
            false,
        )?;
        let generation = fixture.app.review_runtime.put(Slot::ImportPreview { preview: Box::new(preview), scope });
        let original = fs::read(&fixture.store)?;
        let old = fixture.replace_store()?;
        let accessed = old_atime(&fixture.store)?;
        let probes = crate::review_runtime::mode_probe_count();
        fixture.app.versioned_import_action(generation, Action::Confirm);
        assert_failed_without_probe(&fixture.app, probes, &fixture.store, accessed)?;
        assert_eq!(fs::read(old)?, original);
        Ok(())
    }
}
