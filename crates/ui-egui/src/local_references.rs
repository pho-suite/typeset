//! Machine-local reference preview and separately confirmed, manual-save-only buffer insertion.
//! The external library never becomes a project source or an automatic scan.
use super::*;
use pho_typeset_engine::LocalBibImportPlan;
use pho_typeset_engine::local_bib::{LocalBibDuplicate, LocalBibKind, LocalBibLibrary, LocalBibPreferences, LocalBibPreview, LocalBibSelection};

#[derive(Clone)]
pub(crate) enum LocalReferenceAction {
    ChooseFile,
    ChooseFolder,
    OpenRemembered,
    Forget,
    SelectFile(String),
    SelectEntry(String),
    BackToFiles,
    BackToEntries,
    Recheck,
    ChooseDestination,
    PrepareDestination(String),
    CancelDestination,
    ConfirmAdd,
    Undo,
}

#[derive(Clone)]
struct SelectedEntry {
    key: String,
    raw: String,
    duplicate: LocalBibDuplicate,
    project: Option<String>,
}

#[derive(Default)]
pub(crate) struct LocalReferences {
    /// Machine state directory, supplied only by the app host (or an isolated test).
    pub(crate) state_dir: Option<PathBuf>,
    preferences: Option<LocalBibPreferences>,
    initialized: bool,
    library: Option<LocalBibLibrary>,
    preview: Option<LocalBibPreview>,
    selected: Option<SelectedEntry>,
    destinations: Option<Vec<String>>,
    plan: Option<LocalBibImportPlan>,
    excluded_before: Option<(PathBuf, bool)>,
    error: Option<String>,
    preference_warning: Option<String>,
    pub(crate) return_settings: Option<dialogs::Preferences>,
}

#[derive(Clone)]
pub(crate) struct LocalReferenceView {
    active: Option<LocalBibSelection>,
    remembered: Option<LocalBibSelection>,
    names: Vec<String>,
    file: Option<PathBuf>,
    keys: Vec<String>,
    selected: Option<SelectedEntry>,
    destinations: Option<Vec<String>>,
    prepared: Option<String>,
    prepared_project: Option<String>,
    current_project: Option<String>,
    pending: Option<String>,
    can_undo: bool,
    error: Option<String>,
    preference_warning: Option<String>,
    focus: bool,
}

impl LocalReferences {
    fn clear_plan(&mut self) {
        self.destinations = None;
        self.plan = None;
    }

    fn initialize(&mut self) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        if let Some(dir) = &self.state_dir {
            match LocalBibPreferences::open(dir) {
                Ok(preferences) => self.preferences = Some(preferences),
                Err(error) => self.preference_warning = Some(error.to_string()),
            }
        } else {
            self.preference_warning = Some(i18n::t("Machine settings are unavailable; the selection is for this session only.").into());
        }
    }

    fn remember(&mut self, choice: Option<LocalBibSelection>) {
        if let Some(preferences) = &mut self.preferences {
            match preferences.save(choice) {
                Ok(()) => self.preference_warning = None,
                Err(error) => self.preference_warning = Some(error.to_string()),
            }
        }
    }

    pub(crate) fn choose(&mut self, kind: LocalBibKind, path: PathBuf) {
        self.initialize();
        self.clear_plan();
        match LocalBibSelection::new(kind, path) {
            Ok(choice) => self.open_choice(choice, true),
            Err(error) => {
                self.error = Some(error.to_string());
                self.library = None;
                self.preview = None;
                self.selected = None;
            }
        }
    }

    fn open_choice(&mut self, choice: LocalBibSelection, remember: bool) {
        self.clear_plan();
        // A picked file explicitly authorizes that one bounded preview. A picked folder only
        // authorizes its bounded direct listing; file contents wait for a separate action.
        let result = (|| {
            let library = LocalBibLibrary::open(choice.clone())?;
            let preview = if choice.kind == LocalBibKind::File {
                let name = library.names().first().ok_or_else(|| std::io::Error::other("missing selected file name"))?;
                Some(library.preview(name)?)
            } else {
                None
            };
            Ok::<_, std::io::Error>((library, preview))
        })();
        match result {
            Ok((library, preview)) => {
                self.library = Some(library);
                self.preview = preview;
                self.selected = None;
                self.error = None;
                if remember {
                    self.remember(Some(choice));
                }
            }
            Err(error) => {
                self.error = Some(error.to_string());
                self.library = None;
                self.preview = None;
                self.selected = None;
            }
        }
    }

    fn select_file(&mut self, name: &str) {
        self.clear_plan();
        self.preview = None;
        self.selected = None;
        if let Some(library) = &self.library {
            match library.preview(name) {
                Ok(preview) => {
                    self.preview = Some(preview);
                    self.error = None;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
    }

    fn select_entry(&mut self, session: &Session, key: &str) {
        self.clear_plan();
        self.error = None;
        self.selected = self.preview.as_ref().and_then(|preview| {
            Some(SelectedEntry {
                key: key.to_owned(),
                raw: preview.raw_entry(key)?.to_owned(),
                duplicate: session.local_bib_duplicate(key),
                project: session.project().map(|project| project.root().display().to_string()),
            })
        });
    }

    fn view(&self, session: &Session) -> LocalReferenceView {
        LocalReferenceView {
            active: self.library.as_ref().map(|library| library.choice().clone()),
            remembered: self.preferences.as_ref().and_then(|preferences| preferences.selection().cloned()),
            names: self.library.as_ref().map(|library| library.names().to_vec()).unwrap_or_default(),
            file: self.preview.as_ref().map(|preview| preview.path().to_owned()),
            keys: self.preview.as_ref().map(|preview| preview.entries().iter().map(|entry| entry.key.clone()).collect()).unwrap_or_default(),
            selected: self.selected.clone(),
            destinations: self.destinations.clone(),
            prepared: self.plan.as_ref().map(|plan| plan.relative().to_owned()),
            prepared_project: self.plan.as_ref().map(|plan| plan.project_root().display().to_string()),
            current_project: session.project().map(|project| project.root().display().to_string()),
            pending: session.local_reference_pending_path().map(|path| path.display().to_string()),
            can_undo: session.can_undo_local_reference(),
            error: self.error.clone(),
            preference_warning: self.preference_warning.clone(),
            focus: true,
        }
    }
}

impl PhoTypesetApp {
    pub(crate) fn open_local_references(&mut self) {
        self.local_references.initialize();
        // A reopened dialog never presents an old project's duplicate sample as current.
        self.local_references.selected = None;
        self.local_references.clear_plan();
        self.show_local_reference_dialog();
    }

    fn show_local_reference_dialog(&mut self) {
        self.dialogs.open(dialogs::AppDialog::LocalReferences { view: self.local_references.view(&self.session) });
    }

    pub(crate) fn close_local_references(&mut self) {
        self.local_references.clear_plan();
        if let Some(prefs) = self.local_references.return_settings.take() {
            self.settings_dialog = Some(prefs);
            self.settings_focus = false;
        }
    }

    pub(crate) fn undo_reference_insertion(&mut self, ctx: &egui::Context) -> bool {
        let Some(path) = self.session.local_reference_pending_path().map(Path::to_path_buf) else { return false };
        match self.session.undo_local_reference() {
            Ok(index) => {
                let prior = self.local_references.excluded_before.take().is_some_and(|(old, excluded)| old == path && excluded);
                if !prior {
                    self.recovery_autosave.remove(&path);
                }
                self.set_active_document(index);
                self.screen = Screen::Editor;
                self.reset_editor_after_disk_change(ctx, path);
                self.workspace_scroll_pending = None;
                self.notify(i18n::t("Undid reference insertion without saving source."));
                true
            }
            Err(error) => {
                self.notify_error(error.to_string());
                false
            }
        }
    }

    pub(crate) fn apply_local_reference(&mut self, ctx: &egui::Context, action: LocalReferenceAction) {
        use LocalReferenceAction as Action;
        match action {
            Action::ChooseFile => {
                if let Some(path) = rfd::FileDialog::new().set_title(i18n::t("Choose a local .bib file")).add_filter("BibTeX", &["bib"]).pick_file() {
                    self.local_references.choose(LocalBibKind::File, path);
                }
            }
            Action::ChooseFolder => {
                if let Some(path) = rfd::FileDialog::new().set_title(i18n::t("Choose a local bibliography folder")).pick_folder() {
                    self.local_references.choose(LocalBibKind::Folder, path);
                }
            }
            Action::OpenRemembered => {
                if let Some(choice) = self.local_references.preferences.as_ref().and_then(|preferences| preferences.selection().cloned()) {
                    self.local_references.open_choice(choice, false);
                }
            }
            Action::Forget => {
                self.local_references.clear_plan();
                self.local_references.remember(None);
                self.local_references.library = None;
                self.local_references.preview = None;
                self.local_references.selected = None;
                self.local_references.error = None;
            }
            Action::SelectFile(name) => self.local_references.select_file(&name),
            Action::SelectEntry(key) => self.local_references.select_entry(&self.session, &key),
            Action::BackToFiles => {
                self.local_references.clear_plan();
                self.local_references.preview = None;
                self.local_references.selected = None;
                self.local_references.error = None;
            }
            Action::BackToEntries => {
                self.local_references.clear_plan();
                self.local_references.selected = None;
            }
            Action::Recheck => {
                if let Some(key) = self.local_references.selected.as_ref().map(|selected| selected.key.clone()) {
                    self.local_references.select_entry(&self.session, &key);
                }
            }
            Action::ChooseDestination => {
                self.local_references.clear_plan();
                match self.session.local_reference_destinations() {
                    Ok(destinations) => {
                        self.local_references.destinations = Some(destinations);
                        self.local_references.error = None;
                    }
                    Err(error) => self.local_references.error = Some(error.to_string()),
                }
            }
            Action::PrepareDestination(relative) => {
                self.local_references.plan = None;
                if let (Some(library), Some(preview), Some(selected)) =
                    (&self.local_references.library, &self.local_references.preview, &self.local_references.selected)
                {
                    match self.session.prepare_local_bib_import(library, preview, &selected.key, &relative) {
                        Ok(plan) => {
                            self.local_references.plan = Some(plan);
                            self.local_references.error = None;
                        }
                        Err(error) => self.local_references.error = Some(error.to_string()),
                    }
                }
            }
            Action::CancelDestination => self.local_references.clear_plan(),
            Action::ConfirmAdd => {
                if let (Some(library), Some(preview), Some(plan)) =
                    (&self.local_references.library, &self.local_references.preview, self.local_references.plan.take())
                {
                    let path = plan.destination().to_owned();
                    let already_excluded = !self.recovery_autosave.insert(path.clone());
                    match self.session.apply_local_bib_import(library, preview, plan) {
                        Ok(index) => {
                            self.local_references.excluded_before = Some((path.clone(), already_excluded));
                            self.set_active_document(index);
                            self.screen = Screen::Editor;
                            self.reset_editor_after_disk_change(ctx, path.clone());
                            self.workspace_scroll_pending = None;
                            self.editor_cursor = self.session.active_document().map(|doc| (path, doc.text.chars().count()));
                            self.notify(i18n::t("Reference added to the unsaved bibliography buffer. Save explicitly or undo the insertion."));
                            self.close_local_references();
                            return;
                        }
                        Err(error) => {
                            if !already_excluded && self.session.local_reference_pending_path().is_none() {
                                self.recovery_autosave.remove(&path);
                            }
                            self.local_references.error = Some(error.to_string());
                        }
                    }
                }
            }
            Action::Undo => {
                if self.undo_reference_insertion(ctx) {
                    self.close_local_references();
                    return;
                }
            }
        }
        self.show_local_reference_dialog();
    }
}

fn take_focus(ui: &Ui, focus: &mut bool) -> bool {
    !pho_ui::runtime::measure::active(ui.ctx()) && std::mem::take(focus)
}

fn show_destination_stage(ui: &mut Ui, view: &mut LocalReferenceView) -> (Option<LocalReferenceAction>, bool) {
    use LocalReferenceAction as Action;
    let mut action = None;
    ui.set_width(540.0);
    let prepared = view.prepared.is_some();
    if let Some(selected) = &view.selected {
        ui.add(egui::Label::new(RichText::new(&selected.key).strong()).wrap());
    }
    ScrollArea::vertical().id_salt("local-reference-destination").max_height(340.0).auto_shrink([false, true]).show(ui, |ui| {
        if let Some(project) = view.prepared_project.as_ref().or(view.current_project.as_ref()) {
            ui.label(i18n::t("Project"));
            ui.add(egui::Label::new(project).wrap());
        }
        if let Some(error) = &view.error {
            ui.add(egui::Label::new(RichText::new(error).color(theme::tokens(ui).error)).wrap());
        }
        if let Some(relative) = &view.prepared {
            ui.label(RichText::new(i18n::t("Checked destination (existing project bibliography)")).strong());
            ui.add(egui::Label::new(relative).wrap());
            if let Some(file) = &view.file {
                ui.label(i18n::t("Sampled bibliography file"));
                ui.add(egui::Label::new(file.display().to_string()).wrap());
            }
            ui.add(egui::Label::new(i18n::t("Add only to the unsaved buffer. Recovery is checked first, no automatic Save or Compile.")).wrap());
            if let Some(selected) = &view.selected {
                ui.label(RichText::new(i18n::t("Exact entry text (sampled, read-only)")).strong());
                ui.add(egui::Label::new(RichText::new(&selected.raw).monospace()).selectable(true).wrap());
            }
        } else if let Some(destinations) = &view.destinations {
            ui.label(RichText::new(i18n::t("Choose an existing project bibliography")).strong());
            if destinations.is_empty() {
                ui.label(i18n::t("No existing indexed .bib destination; create one separately."));
            }
            for relative in destinations {
                let label = i18n::tf("Use destination {file}", &[("file", relative)]);
                let visible = truncate(&label, 48);
                if visible != label {
                    ui.add(egui::Label::new(relative).wrap());
                }
                let button = components::button_with(ui, &visible, components::Kind::Secondary, None, components::Density::Compact, true);
                if visible != label {
                    button.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                }
                if take_focus(ui, &mut view.focus) {
                    button.request_focus();
                }
                if button.clicked() {
                    action = Some(Action::PrepareDestination(relative.clone()));
                }
            }
        }
    });
    theme::divider(ui);
    // Neither the exact raw text nor a long destination can push confirmation under a scroll.
    ui.horizontal_wrapped(|ui| {
        let cancel = components::button(ui, i18n::t("Cancel destination"), components::Kind::Secondary);
        if take_focus(ui, &mut view.focus) {
            cancel.request_focus();
        }
        if cancel.clicked() {
            action = Some(Action::CancelDestination);
        }
        if prepared && view.pending.is_none() && components::button(ui, i18n::t("Add entry to buffer"), components::Kind::Primary).clicked() {
            action = Some(Action::ConfirmAdd);
        }
    });
    (action, false)
}

pub(crate) fn show(ui: &mut Ui, view: &mut LocalReferenceView) -> (Option<LocalReferenceAction>, bool) {
    use LocalReferenceAction as Action;
    if view.destinations.is_some() || view.prepared.is_some() {
        return show_destination_stage(ui, view);
    }
    let mut action = None;
    let mut close = false;
    ui.set_width(540.0);
    ScrollArea::vertical().id_salt("local-reference-library").max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.label(i18n::t("Machine-local library, not a project setting. Selecting a folder lists only direct .bib files; choose a file to read it."));
        ui.label(RichText::new(i18n::t("Read-only preview. Adding requires a separate confirmation; source and library are not saved.")).weak());
        if let Some(pending) = &view.pending {
            ui.add(
                egui::Label::new(
                    RichText::new(i18n::t("Pending reference draft: explicit Save, Undo, or discard is required.")).color(theme::tokens(ui).warning),
                )
                .wrap(),
            );
            ui.add(egui::Label::new(pending).wrap());
            if components::button_with(
                ui,
                i18n::t("Undo reference insertion"),
                components::Kind::Secondary,
                None,
                components::Density::Regular,
                view.can_undo,
            )
            .clicked()
            {
                action = Some(Action::Undo);
            }
        }
        ui.add_space(theme::spacing::SM);
        ui.horizontal_wrapped(|ui| {
            let file = components::button(ui, i18n::t("Choose .bib file…"), components::Kind::Secondary);
            if (view.active.is_none() || view.names.is_empty()) && take_focus(ui, &mut view.focus) {
                file.request_focus();
            }
            if file.clicked() {
                action = Some(Action::ChooseFile);
            }
            if components::button(ui, i18n::t("Choose folder…"), components::Kind::Secondary).clicked() {
                action = Some(Action::ChooseFolder);
            }
        });
        if let Some(remembered) = &view.remembered {
            ui.label(RichText::new(i18n::t("Remembered on this machine")).strong());
            ui.add(egui::Label::new(remembered.path.display().to_string()).wrap());
            ui.horizontal_wrapped(|ui| {
                if components::button(ui, i18n::t("Open remembered location"), components::Kind::Secondary).clicked() {
                    action = Some(Action::OpenRemembered);
                }
                if components::button(ui, i18n::t("Forget location"), components::Kind::Ghost).clicked() {
                    action = Some(Action::Forget);
                }
            });
        }
        if let Some(warning) = &view.preference_warning {
            ui.add(
                egui::Label::new(
                    RichText::new(i18n::tf("Machine preference unavailable or not verified: {error}", &[("error", warning)]))
                        .color(theme::tokens(ui).warning),
                )
                .wrap(),
            );
        }
        if let Some(error) = &view.error {
            ui.add(egui::Label::new(RichText::new(error).color(theme::tokens(ui).error)).wrap());
        }
        if let Some(active) = &view.active {
            ui.label(RichText::new(i18n::t("Current library selection")).strong());
            ui.add(egui::Label::new(active.path.display().to_string()).wrap());
            theme::divider(ui);
            if let Some(file) = &view.file {
                let back = components::button(ui, i18n::t("Back to library files"), components::Kind::Ghost);
                if view.selected.is_none() && view.keys.is_empty() && take_focus(ui, &mut view.focus) {
                    back.request_focus();
                }
                if back.clicked() {
                    action = Some(Action::BackToFiles);
                }
                ui.label(i18n::t("Sampled bibliography file"));
                ui.add(egui::Label::new(file.display().to_string()).wrap());
                if let Some(selected) = &view.selected {
                    let back = components::button(ui, i18n::t("Back to entries"), components::Kind::Ghost);
                    if take_focus(ui, &mut view.focus) {
                        back.request_focus();
                    }
                    if back.clicked() {
                        action = Some(Action::BackToEntries);
                    }
                    ui.label(RichText::new(&selected.key).strong());
                    let message = match selected.duplicate {
                        LocalBibDuplicate::NoProject => "No open project; duplicate key not checked.",
                        LocalBibDuplicate::NoIndexedBibliography => "No indexed project .bib files; duplicate key not checked.",
                        LocalBibDuplicate::Unknown => "Duplicate key status unknown: checked bibliography unavailable or unsupported.",
                        LocalBibDuplicate::Found => "Matching citation key in the checked project bibliography.",
                        LocalBibDuplicate::NotFoundInIndexedFiles => "No matching key in the checked indexed project bibliography.",
                    };
                    if let Some(project) = &selected.project {
                        ui.label(i18n::t("Project sampled for duplicate check"));
                        ui.add(egui::Label::new(project).wrap());
                    }
                    ui.add(egui::Label::new(i18n::t(message)).wrap());
                    ui.add(
                        egui::Label::new(
                            RichText::new(i18n::t(
                                "This sample checks only currently indexed project .bib files; it is not a guarantee about unindexed files.",
                            ))
                            .weak(),
                        )
                        .wrap(),
                    );
                    if components::button(ui, i18n::t("Recheck citation key"), components::Kind::Secondary).clicked() {
                        action = Some(Action::Recheck);
                    }
                    ui.label(RichText::new(i18n::t("Exact entry text (sampled, read-only)")).strong());
                    ui.add(egui::Label::new(RichText::new(&selected.raw).monospace()).selectable(true).wrap());
                } else if view.keys.is_empty() {
                    ui.label(i18n::t("No standalone entries in this file."));
                } else {
                    for key in &view.keys {
                        let label = i18n::tf("Preview entry {key}", &[("key", key)]);
                        let visible = truncate(&label, 48);
                        if visible != label {
                            ui.add(egui::Label::new(key).wrap());
                        }
                        let button = components::button_with(ui, &visible, components::Kind::Secondary, None, components::Density::Compact, true);
                        if visible != label {
                            button.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                        }
                        if take_focus(ui, &mut view.focus) {
                            button.request_focus();
                        }
                        if button.clicked() {
                            action = Some(Action::SelectEntry(key.clone()));
                        }
                    }
                }
            } else if view.names.is_empty() {
                ui.label(i18n::t("No direct regular .bib files in this folder."));
            } else {
                for name in &view.names {
                    let label = i18n::tf("Preview file {name}", &[("name", name)]);
                    let visible = truncate(&label, 48);
                    if visible != label {
                        ui.add(egui::Label::new(name).wrap());
                    }
                    let button = components::button_with(ui, &visible, components::Kind::Secondary, None, components::Density::Compact, true);
                    if visible != label {
                        button.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                    }
                    if take_focus(ui, &mut view.focus) {
                        button.request_focus();
                    }
                    if button.clicked() {
                        action = Some(Action::SelectFile(name.clone()));
                    }
                }
            }
        }
    });
    theme::divider(ui);
    ui.horizontal_wrapped(|ui| {
        if components::button(ui, i18n::t("Close"), components::Kind::Secondary).clicked() {
            close = true;
        }
        if view.pending.is_none()
            && let Some(selected) = &view.selected
            && components::button_with(
                ui,
                i18n::t("Choose project bibliography…"),
                components::Kind::Secondary,
                None,
                components::Density::Regular,
                selected.duplicate == LocalBibDuplicate::NotFoundInIndexedFiles,
            )
            .clicked()
        {
            action = Some(Action::ChooseDestination);
        }
    });
    (action, close)
}
