//! Machine-local reference library selection and read-only individual preview.
//! The external library never becomes a project source or an automatic scan.
use super::*;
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
    error: Option<String>,
    preference_warning: Option<String>,
    focus: bool,
}

impl LocalReferences {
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
        self.selected = self.preview.as_ref().and_then(|preview| {
            Some(SelectedEntry {
                key: key.to_owned(),
                raw: preview.raw_entry(key)?.to_owned(),
                duplicate: session.local_bib_duplicate(key),
                project: session.project().map(|project| project.root().display().to_string()),
            })
        });
    }

    fn view(&self) -> LocalReferenceView {
        LocalReferenceView {
            active: self.library.as_ref().map(|library| library.choice().clone()),
            remembered: self.preferences.as_ref().and_then(|preferences| preferences.selection().cloned()),
            names: self.library.as_ref().map(|library| library.names().to_vec()).unwrap_or_default(),
            file: self.preview.as_ref().map(|preview| preview.path().to_owned()),
            keys: self.preview.as_ref().map(|preview| preview.entries().iter().map(|entry| entry.key.clone()).collect()).unwrap_or_default(),
            selected: self.selected.clone(),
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
        self.show_local_reference_dialog();
    }

    fn show_local_reference_dialog(&mut self) {
        self.dialogs.open(dialogs::AppDialog::LocalReferences { view: self.local_references.view() });
    }

    pub(crate) fn close_local_references(&mut self) {
        if let Some(prefs) = self.local_references.return_settings.take() {
            self.settings_dialog = Some(prefs);
            self.settings_focus = false;
        }
    }

    pub(crate) fn apply_local_reference(&mut self, action: LocalReferenceAction) {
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
                self.local_references.remember(None);
                self.local_references.library = None;
                self.local_references.preview = None;
                self.local_references.selected = None;
                self.local_references.error = None;
            }
            Action::SelectFile(name) => self.local_references.select_file(&name),
            Action::SelectEntry(key) => self.local_references.select_entry(&self.session, &key),
            Action::BackToFiles => {
                self.local_references.preview = None;
                self.local_references.selected = None;
                self.local_references.error = None;
            }
            Action::BackToEntries => self.local_references.selected = None,
            Action::Recheck => {
                if let Some(key) = self.local_references.selected.as_ref().map(|selected| selected.key.clone()) {
                    self.local_references.select_entry(&self.session, &key);
                }
            }
        }
        self.show_local_reference_dialog();
    }
}

fn take_focus(ui: &Ui, focus: &mut bool) -> bool {
    !pho_ui::runtime::measure::active(ui.ctx()) && std::mem::take(focus)
}

pub(crate) fn show(ui: &mut Ui, view: &mut LocalReferenceView) -> (Option<LocalReferenceAction>, bool) {
    use LocalReferenceAction as Action;
    let mut action = None;
    let mut close = false;
    ui.set_width(540.0);
    ScrollArea::vertical().id_salt("local-reference-library").max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.label(i18n::t("Machine-local library, not a project setting. Selecting a folder lists only direct .bib files; choose a file to read it."));
        ui.label(RichText::new(i18n::t("Read-only preview. Nothing is added to or saved in the project or library.")).weak());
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
    if components::button(ui, i18n::t("Close"), components::Kind::Secondary).clicked() {
        close = true;
    }
    (action, close)
}
