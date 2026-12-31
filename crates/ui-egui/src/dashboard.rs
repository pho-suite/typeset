//! The local project dashboard: the start screen and the project library.
//!
//! The dashboard only reads and mutates [`ProjectStore`] metadata. Archive, trash and remove
//! change registry flags or entries; project files on disk are never touched.

use std::{
    collections::{BTreeSet, HashMap},
    io,
    path::{Path, PathBuf},
};

use egui::{Grid, Key, RichText, Ui};
use pho_typeset_project::{ProjectRecord, ProjectStore, RegistryPublication};

use crate::{TemplateKind, components, theme};

/// A request the dashboard sends to the shell (opening projects stays in the app).
pub(crate) enum DashboardAction {
    Quit,
    Open { root: PathBuf },
    NewProject,
    NewFromTemplate,
    NewFromTemplateKind(crate::TemplateKind),
    ImportProject,
    OpenSample,
    Resume,
    About,
    Shortcuts,
    InstallCompilers,
    LocalReferenceLibrary,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Section {
    #[default]
    All,
    Recent,
    Favorites,
    Templates,
    Workspace,
    Archive,
    Trash,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Self::All => "All projects",
            Self::Recent => "Recent projects",
            Self::Favorites => "Favorites",
            Self::Templates => "Templates",
            Self::Workspace => "Workspace",
            Self::Archive => "Archive",
            Self::Trash => "Trash",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::All => crate::icons::FILE,
            Self::Recent => crate::icons::HISTORY,
            Self::Favorites => crate::icons::FAVORITE,
            Self::Templates => crate::icons::TEMPLATE,
            Self::Workspace => crate::icons::FOLDER_OPEN,
            Self::Archive => crate::icons::ARCHIVE,
            Self::Trash => crate::icons::TRASH,
        }
    }

    const ALL: [Self; 7] = [Self::All, Self::Recent, Self::Favorites, Self::Templates, Self::Workspace, Self::Archive, Self::Trash];
}

/// Reserve the actual localized command before capping the search, with
/// room for the placeholder even if a deliberately narrow canvas stacks the row.
fn header_search_width(width: f32, action_width: f32, gap: f32) -> (bool, f32) {
    const MIN_SEARCH: f32 = 160.0;
    const MAX_SEARCH: f32 = 440.0;
    let remaining = width - action_width - gap;
    let inline = remaining >= MIN_SEARCH;
    (inline, if inline { remaining } else { width }.clamp(1.0, MAX_SEARCH))
}

#[cfg(test)]
#[test]
fn dashboard_header_search_width_reserves_localized_action() {
    // Exercise short and long measured-width inputs. Actual localized
    // measurement is checked by the shell matrix; reserve all of it here.
    for action in [102.0, 160.0] {
        let threshold = 160.0 + action + 8.0;
        assert_eq!(header_search_width(threshold, action, 8.0), (true, 160.0));
        assert_eq!(header_search_width(threshold - 1.0, action, 8.0), (false, threshold - 1.0));
        assert_eq!(header_search_width(600.0, action, 8.0), (true, (600.0_f32 - action - 8.0).min(440.0)));
        assert_eq!(header_search_width(1080.0, action, 8.0), (true, 440.0));
        assert_eq!(header_search_width(120.0, action, 8.0), (false, 120.0));
    }
}

struct Status {
    text: String,
    error: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditKind {
    Rename,
    AddTag,
}

struct Edit {
    id: String,
    kind: EditKind,
    text: String,
    focus: bool,
}

enum RowAction {
    Open(PathBuf),
    Rename(String, String),
    AddTag(String),
    RemoveTag(String, String),
    Favorite(String, bool),
    Archive(String, bool),
    Trash(String, bool),
    Remove(Box<ProjectRecord>),
    Locate(String),
}

/// The project table's order; a header click picks the column.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SortBy {
    #[default]
    Date,
    Title,
}

/// Current active session and every open project tab. Trash and removal must
/// not hide or discard the registry identity of a project the editor still holds.
#[derive(Clone, Copy, Default)]
pub(crate) struct OpenRoots<'a> {
    pub(crate) active: Option<&'a Path>,
    pub(crate) tabs: &'a [&'a Path],
}

#[derive(PartialEq, Eq)]
struct RemoveView {
    section: Section,
    tag: Option<String>,
    search: String,
}

/// Confirmation data, not a mutation authority. Every record, visibility and
/// open-session guard is rechecked before one atomic metadata publication.
struct RemovePlan {
    view: RemoveView,
    records: Vec<ProjectRecord>,
    /// Some for bulk; None for the existing individual row action.
    selected: Option<BTreeSet<String>>,
    page: usize,
}

#[derive(Default)]
pub(crate) struct DashboardState {
    search: String,
    template_search: String,
    section: Section,
    tag: Option<String>,
    selected: BTreeSet<String>,
    status: Option<Status>,
    edit: Option<Edit>,
    confirm_remove: Option<RemovePlan>,
    #[cfg(test)]
    simulate_remove_sync_error: bool,
    needs_refresh: bool,
    focus_search: bool,
    sort: SortBy,
    /// Page-1 pictures of the listed projects' PDFs.
    thumbnails: crate::thumbnails::Thumbnails,
}

impl DashboardState {
    #[cfg(test)]
    pub(crate) fn qa_thumbnails_idle(&self, records: &[ProjectRecord]) -> bool {
        records.iter().all(|r| !self.thumbnails.waiting(&r.root))
    }

    /// Called when the dashboard becomes the visible screen; scans the roots once, not per frame.
    pub(crate) fn enter(&mut self) {
        self.needs_refresh = true;
        self.focus_search = true;
        self.status = None;
        // A pending destructive metadata decision never survives leaving and
        // re-entering the dashboard or changing editor sessions.
        self.confirm_remove = None;
    }

    /// Show the dashboard and return a request for the shell, if any.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        store: &mut Option<ProjectStore>,
        store_error: Option<&str>,
        open_roots: OpenRoots<'_>,
        previews: &HashMap<TemplateKind, egui::TextureHandle>,
    ) -> Option<DashboardAction> {
        self.refresh_if_needed(store);
        if self.thumbnails.cache.is_none() {
            self.thumbnails.cache = crate::recovery_directory().map(|recovery| recovery.with_file_name("thumbnails"));
        }
        self.thumbnails.update(ui.ctx());
        let can_resume = open_roots
            .active
            .is_some_and(|root| store.as_ref().and_then(|store| store.list().iter().find(|record| record.root == root)).is_none_or(can_open));
        let mut action = None;
        egui::Panel::top("pho-typeset-dashboard-top").show(ui, |ui| {
            self.top_bar(ui, open_roots.active.is_none(), &mut action);
        });
        let tokens = theme::tokens(ui);
        egui::Panel::left("pho-typeset-dashboard-nav")
            .resizable(false)
            .default_size(216.0)
            .frame(
                egui::Frame::new()
                    .fill(tokens.surface)
                    .inner_margin(egui::Margin::symmetric(crate::theme::spacing::MD as i8, crate::theme::spacing::LG as i8)),
            )
            .show(ui, |ui| self.sidebar(ui, store.as_ref(), can_resume, &mut action));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let available = ui.available_width().min((ui.ctx().content_rect().right() - ui.cursor().left()).max(0.0));
                let padding = if available < 368.0 { 16.0 } else { 48.0 };
                let width = (available - padding).clamp(0.0, 1080.0);
                let margin = ((available - width) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(margin);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        self.main(ui, store, store_error, open_roots, &mut action, previews);
                    });
                });
            });
        });
        action
    }

    fn refresh_if_needed(&mut self, store: &mut Option<ProjectStore>) {
        if !std::mem::take(&mut self.needs_refresh) {
            return;
        }
        // A new look at the list: PDFs may have been built since.
        self.thumbnails.refresh();
        let Some(store) = store.as_mut() else { return };
        let changed = store.refresh_missing();
        if changed > 0
            && let Err(error) = store.save()
        {
            self.set_error(crate::i18n::tf("Could not save the project library: {error}", &[("error", &error.to_string())]));
        }
    }

    fn top_bar(&mut self, ui: &mut Ui, no_active_project: bool, action: &mut Option<DashboardAction>) {
        // The sidebar already carries the brand mark; the menu bar holds only menus.
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(crate::i18n::t("File"), |ui| {
                if components::menu_item(ui, crate::i18n::t("New project"), true).clicked() {
                    *action = Some(DashboardAction::NewProject);
                    ui.close();
                }
                if components::menu_item(ui, crate::i18n::t("New from template…"), true).clicked() {
                    *action = Some(DashboardAction::NewFromTemplate);
                    ui.close();
                }
                if components::menu_item(ui, crate::i18n::t("Open folder…"), true).clicked() {
                    *action = Some(DashboardAction::ImportProject);
                    ui.close();
                }
                if components::menu_item(ui, crate::i18n::t("Open sample"), true).clicked() {
                    *action = Some(DashboardAction::OpenSample);
                    ui.close();
                }
                if components::menu_item(ui, crate::i18n::t("Quit"), true).clicked() {
                    *action = Some(DashboardAction::Quit);
                    ui.close();
                }
            });
            ui.menu_button(crate::i18n::t("Edit"), |ui| {
                // The Dashboard may retain an active session even if its
                // Resume button is unavailable. Never offer an Add/Undo flow
                // against a hidden project through this machine-local alias.
                let library = components::menu_item(ui, crate::i18n::t("Local reference library…"), no_active_project);
                if !no_active_project {
                    library.clone().on_hover_text(crate::i18n::t("Use the library from the editor while a project is open."));
                }
                if library.clicked() {
                    *action = Some(DashboardAction::LocalReferenceLibrary);
                    ui.close();
                }
                components::menu_separator(ui);
                crate::components::theme_menu(ui);
                crate::window_chrome::menu_preference(ui);
                components::menu_separator(ui);
                ui.menu_button(crate::i18n::t("Language"), |ui| {
                    let current = crate::i18n::language();
                    for (code, name) in crate::i18n::languages() {
                        if components::menu_radio(ui, &name, current == code).clicked() {
                            crate::i18n::set_language(&code);
                            ui.close();
                        }
                    }
                });
            });
            ui.menu_button(crate::i18n::t("Help"), |ui| {
                if components::menu_item(ui, crate::i18n::t("Install compilers…"), true).clicked() {
                    *action = Some(DashboardAction::InstallCompilers);
                    ui.close();
                }
                if components::menu_item(ui, crate::i18n::t("Keyboard shortcuts"), true).clicked() {
                    *action = Some(DashboardAction::Shortcuts);
                    ui.close();
                }
                if components::menu_item(ui, crate::i18n::t("About PHO Typeset"), true).clicked() {
                    *action = Some(DashboardAction::About);
                    ui.close();
                }
            });
            if crate::window_chrome::active(ui.ctx()) {
                let bar = ui.max_rect();
                let left = ui.cursor().left();
                let mut right = bar.right();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::window_chrome::controls(ui) {
                        *action = Some(DashboardAction::Quit);
                    }
                    right = ui.cursor().right();
                });
                crate::window_chrome::drag_blank(
                    ui,
                    "dashboard-drag",
                    egui::Rect::from_min_max(egui::pos2(left, bar.top()), egui::pos2(right, bar.bottom())),
                );
            }
        });
    }

    /// The left navigation: sections, then the user's tags with their project counts.
    fn sidebar(&mut self, ui: &mut Ui, store: Option<&ProjectStore>, can_resume: bool, action: &mut Option<DashboardAction>) {
        let tokens = theme::tokens(ui);
        ui.horizontal(|ui| {
            crate::components::brand_mark_on(ui, tokens.surface);
            ui.label(RichText::new("PHO Typeset").text_style(crate::fonts::title()).color(tokens.text_primary));
        });
        ui.add_space(crate::theme::spacing::LG);
        ui.spacing_mut().item_spacing.y = 2.0;
        for section in Section::ALL {
            let selected = self.section == section && self.tag.is_none();
            if nav_item(ui, section.icon(), crate::i18n::t(section.label()), selected).clicked() {
                if section == Section::Recent && self.section != Section::Recent {
                    self.sort = SortBy::Date;
                }
                self.section = section;
                self.tag = None;
            }
        }

        let mut tags: Vec<(String, usize)> = Vec::new();
        for record in store.map(ProjectStore::list).unwrap_or_default() {
            if record.trashed {
                continue;
            }
            for tag in &record.tags {
                match tags.iter_mut().find(|(existing, _)| existing.eq_ignore_ascii_case(tag)) {
                    Some((_, count)) => *count += 1,
                    None => tags.push((tag.clone(), 1)),
                }
            }
        }
        tags.sort_by_key(|(tag, _)| tag.to_lowercase());
        if !tags.is_empty() {
            ui.add_space(crate::theme::spacing::LG);
            ui.label(RichText::new(crate::i18n::t("YOUR TAGS")).small().strong().color(tokens.text_muted));
            ui.add_space(crate::theme::spacing::XS);
            for (tag, count) in tags {
                let active = self.tag.as_deref().is_some_and(|current| current.eq_ignore_ascii_case(&tag));
                if nav_item(ui, crate::icons::TAG, &format!("{tag} ({count})"), active).clicked() {
                    self.tag = if active { None } else { Some(tag) };
                    if self.section == Section::Templates {
                        self.section = Section::All;
                    }
                }
            }
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            if crate::components::button_icon(ui, crate::i18n::t("Open sample"), crate::components::Kind::Ghost, crate::icons::FILE).clicked() {
                *action = Some(DashboardAction::OpenSample);
            }
            if crate::components::button_icon(ui, crate::i18n::t("Open folder…"), crate::components::Kind::Ghost, crate::icons::FOLDER_OPEN).clicked()
            {
                *action = Some(DashboardAction::ImportProject);
            }
            if can_resume
                && crate::components::button_icon(ui, crate::i18n::t("Back to editor"), crate::components::Kind::Ghost, crate::icons::CHEVRON_LEFT)
                    .clicked()
            {
                *action = Some(DashboardAction::Resume);
            }
        });
    }

    /// The page title, the search field and the primary action, as one header block.
    fn header(&mut self, ui: &mut Ui, action: &mut Option<DashboardAction>) -> bool {
        let tokens = theme::tokens(ui);
        let title = match &self.tag {
            Some(tag) => format!("# {tag}"),
            None => crate::i18n::t(self.section.label()).to_owned(),
        };
        ui.add_space(crate::theme::spacing::XL);
        if self.tag.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&title).text_style(crate::fonts::HEADING).color(tokens.text_primary));
                if components::button_with(ui, crate::i18n::t("Clear tag filter"), components::Kind::Ghost, None, components::Density::Compact, true)
                    .clicked()
                {
                    self.tag = None;
                }
            });
        } else {
            ui.label(RichText::new(&title).text_style(crate::fonts::HEADING).color(tokens.text_primary));
        }
        ui.add_space(crate::theme::spacing::MD);
        // Templates keep their own query; a project search must not hide every template.
        let templates = self.section == Section::Templates;
        let query = if templates { &mut self.template_search } else { &mut self.search };
        let new_label = crate::i18n::t("New project");
        let width = ui.available_width();
        let action_width = components::primary_icon_button_width(ui, new_label, crate::icons::PLUS).ceil() + 2.0;
        let (inline, search_width) = header_search_width(width, action_width, ui.spacing().item_spacing.x);
        let layout = if inline { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::top_down(egui::Align::Min) };
        ui.with_layout(layout, |ui| {
            let field = components::field(
                ui,
                crate::i18n::t(if templates { "Search templates" } else { "Search projects" }),
                query,
                components::FieldOptions {
                    search: true,
                    placeholder: Some(crate::i18n::t(if templates { "Search templates…" } else { "Search in all projects…" })),
                    width: Some(search_width),
                    focus: std::mem::take(&mut self.focus_search),
                    ..Default::default()
                },
            );
            // The primary action stays at the library's right edge, not at the
            // variable-width input's edge. The same two focusable widgets are
            // registered in the same order when the row becomes a stack.
            let remaining = ui.available_width().max(0.0);
            ui.allocate_ui_with_layout(egui::vec2(remaining, theme::size::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if components::button_icon(ui, new_label, components::Kind::Primary, crate::icons::PLUS).clicked() {
                    *action = Some(DashboardAction::NewProject);
                }
            });
            field.submitted
        })
        .inner
    }

    fn main(
        &mut self,
        ui: &mut Ui,
        store: &mut Option<ProjectStore>,
        store_error: Option<&str>,
        open_roots: OpenRoots<'_>,
        action: &mut Option<DashboardAction>,
        previews: &HashMap<TemplateKind, egui::TextureHandle>,
    ) {
        if self.edit.is_none()
            && self.confirm_remove.is_none()
            && ui.memory(|memory| memory.focused().is_none())
            && (ui.input(|input| input.key_pressed(Key::Slash)) || ui.input(|input| input.modifiers.command && input.key_pressed(Key::F)))
        {
            self.focus_search = true;
        }

        let tokens = theme::tokens(ui);
        let enter_search = self.header(ui, action);
        ui.add_space(crate::theme::spacing::LG);

        if self.confirm_remove.as_ref().is_some_and(|plan| plan.view != self.remove_view()) {
            self.confirm_remove = None;
            self.set_error(crate::i18n::t("Removal confirmation changed; nothing was removed. Select the visible projects again."));
        }
        if self.section == Section::Templates {
            // No project rows are visible on the template page. Do not
            // retain hidden project selections when returning to the library.
            self.selected.clear();
            ui.label(RichText::new(crate::i18n::t("START FROM A TEMPLATE")).small().strong().color(tokens.text_muted));
            ui.add_space(crate::theme::spacing::SM);
            let templates: Vec<_> = crate::dialogs::TEMPLATES.into_iter().filter(|kind| template_matches(*kind, &self.template_search)).collect();
            if templates.is_empty() {
                ui.label(RichText::new(crate::i18n::t("No templates match your search.")).color(tokens.text_secondary));
                return;
            }
            // The cards keep a fixed width; narrow windows get fewer columns, not clipping.
            let (card, gap) = (crate::theme::size::TEMPLATE_CARD, crate::theme::size::TEMPLATE_GAP);
            let columns = (((ui.available_width() + gap) / (card + gap)).floor() as usize).clamp(1, 6);
            Grid::new("dashboard-templates").num_columns(columns).spacing([gap, gap]).show(ui, |ui| {
                for (index, kind) in templates.into_iter().enumerate() {
                    if template_card(ui, kind, previews.get(&kind)) {
                        *action = Some(DashboardAction::NewFromTemplateKind(kind));
                    }
                    if (index + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
            return;
        }
        if store.is_none() {
            let message = store_error.unwrap_or(crate::i18n::t("The project library is unavailable."));
            let response = ui.label(RichText::new(message).color(ui.visuals().error_fg_color));
            ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
            ui.label(RichText::new(crate::i18n::t("You can still create or open a project; it will not be remembered here.")).small().weak());
        }
        if let Some(status) = &self.status {
            let color = if status.error { ui.visuals().error_fg_color } else { ui.visuals().weak_text_color() };
            let response = ui.label(RichText::new(&status.text).color(color));
            ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
        }
        if self.confirm_remove.is_none() {
            self.show_edit_bar(ui, store);
        }

        let mut rows: Vec<ProjectRecord> = store.as_ref().map(|store| store.list().to_vec()).unwrap_or_default();
        // Disambiguation is based on the library, not the visible subset, so filtering does
        // not change the accessible identity of a row sharing its title with another record.
        let mut title_paths: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for record in &rows {
            title_paths.entry(record.title.to_lowercase()).or_default().push(record.root.clone());
        }
        let total = rows.iter().filter(|record| record_matches(record, self.section, None, "")).count();
        rows.retain(|record| record_matches(record, self.section, self.tag.as_deref(), &self.search));
        self.selected.retain(|id| rows.iter().any(|record| &record.id == id));
        sort_records(&mut rows, self.section, self.sort);
        if self.confirm_remove.is_some() {
            // Show only the explicit removal card until resolved: no row,
            // tag-edit or bulk action can compete with Confirm in this frame.
            self.show_remove_bar(ui, store, open_roots);
            return;
        }
        if enter_search && rows.len() == 1 && can_open(&rows[0]) {
            *action = Some(DashboardAction::Open { root: rows[0].root.clone() });
        }

        let mut bulk = None;
        let mut requested_remove = None;
        let mut ambiguous_remove = false;
        if !self.selected.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::tf("{count} selected", &[("count", &self.selected.len().to_string())]));
                let density = components::Density::Compact;
                for action in bulk_actions(self.section, &rows, &self.selected) {
                    let (label, kind) = match action {
                        BulkAction::Archive => ("Archive selected", components::Kind::Secondary),
                        BulkAction::Unarchive => ("Unarchive selected", components::Kind::Secondary),
                        BulkAction::Trash => ("Trash selected", components::Kind::Danger),
                        BulkAction::Restore => ("Restore selected", components::Kind::Secondary),
                    };
                    if components::button_with(ui, crate::i18n::t(label), kind, None, density, true).clicked() {
                        bulk = Some(action);
                    }
                }
                if components::button_with(ui, crate::i18n::t("Remove selected from list…"), components::Kind::Danger, None, density, true).clicked()
                {
                    // Capture only the visible selection at the actual click,
                    // not any additional checkbox action later in the frame.
                    requested_remove = Some(RemovePlan {
                        view: self.remove_view(),
                        records: rows.iter().filter(|record| self.selected.contains(&record.id)).cloned().collect(),
                        selected: Some(self.selected.clone()),
                        page: 0,
                    });
                }
                if components::button_with(ui, crate::i18n::t("Clear selection"), components::Kind::Ghost, None, density, true).clicked() {
                    self.selected.clear();
                }
            });
        }

        let mut actions = Vec::new();
        if rows.is_empty() {
            let has_records = store.as_ref().is_some_and(|store| !store.list().is_empty());
            let filtered = !self.search.trim().is_empty() || self.tag.is_some();
            // Each section says what belongs in it; a search or tag with no hits says so instead.
            let (icon, title, body) = match self.section {
                _ if filtered => (crate::icons::SEARCH, "No projects match", "Try another search or tag."),
                Section::Recent => (crate::icons::HISTORY, "No recent projects", "Projects you open appear here."),
                Section::Archive => (crate::icons::ARCHIVE, "No archived projects", "Projects you archive appear here."),
                Section::Favorites => (crate::icons::FAVORITE, "No favorite projects", "Projects you bookmark appear here."),
                Section::Trash => (crate::icons::TRASH, "Trash is empty", "Projects you move to the trash appear here."),
                _ if has_records => (crate::icons::FOLDER, "No projects match", "Create a project, import a folder, or open the sample."),
                _ => (crate::icons::FOLDER, "No projects yet", "Create a project, import a folder, or open the sample."),
            };
            let offers = matches!(self.section, Section::All | Section::Workspace) && !filtered;
            let actions: &[(&str, components::Kind)] = if offers {
                &[(crate::i18n::t("New project"), components::Kind::Primary), (crate::i18n::t("Import project…"), components::Kind::Secondary)]
            } else {
                &[]
            };
            match components::empty_state_with(ui, icon, crate::i18n::t(title), crate::i18n::t(body), actions) {
                Some(0) => *action = Some(DashboardAction::NewProject),
                Some(_) => *action = Some(DashboardAction::ImportProject),
                None => {}
            }
        } else {
            let gap = 12.0;
            let shown = rows.len();
            let semibold = egui::FontFamily::Name(crate::fonts::SEMIBOLD.into());
            let line = egui::Stroke::new(1.0, theme::tokens(ui).separator);
            // Row lines and the hover tint are drawn after the card is laid out, so they span its
            // full width even when the grid is wider than the space it was offered.
            let mut separators: Vec<f32> = Vec::new();
            let mut hovered: Option<egui::Rangef> = None;
            let card_shown = egui::Frame::new()
                .fill(theme::tokens(ui).surface)
                .stroke(line)
                .corner_radius(theme::radius::CONTAINER)
                .inner_margin(egui::Margin { left: 12, right: 12, top: 4, bottom: 4 })
                .show(ui, |ui| {
                    // No Owner column: every project here belongs to the one local user.
                    let table_width = ui.available_width().min((ui.ctx().content_rect().right() - ui.cursor().left() - theme::spacing::MD).max(0.0));
                    // On a compact dashboard put the date below the path, retaining both sort
                    // commands in the heading. Do not sacrifice the row actions or path to a
                    // fixed date column (a wrapped tag list can expand the grid horizontally).
                    let compact = table_width < 440.0;
                    let columns: usize = if compact { 3 } else { 4 };
                    let date_width = if compact {
                        0.0
                    } else if table_width < 520.0 {
                        100.0
                    } else if table_width < 640.0 {
                        148.0
                    } else {
                        190.0
                    };
                    let reserve = 24.0 + date_width + 28.0 + gap * (columns - 1) as f32 + if compact { theme::spacing::MD } else { 0.0 };
                    let title_width = (table_width - reserve).max(96.0);
                    let thumbnail = !compact && title_width >= 200.0;
                    let row_height = if compact { 68.0 } else { 52.0 };
                    let mut sort = self.sort;
                    let visible: Vec<String> = rows.iter().map(|record| record.id.clone()).collect();
                    let date_header = crate::i18n::t(if self.section == Section::Recent { "Last opened" } else { "Last modified" });
                    Grid::new(("projects_table", compact)).num_columns(columns).min_col_width(24.0).spacing([gap, 0.0]).show(ui, |ui| {
                        // Select all: checked when every listed project is; a click selects them
                        // all, or clears them when they already were.
                        ui.allocate_ui_with_layout(egui::vec2(24.0, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let all = !visible.is_empty() && visible.iter().all(|id| self.selected.contains(id));
                            let mut checked = all;
                            if crate::components::check(ui, crate::i18n::t("Select all projects"), &mut checked) {
                                if checked {
                                    self.selected.extend(visible.iter().cloned());
                                } else {
                                    for id in &visible {
                                        self.selected.remove(id);
                                    }
                                }
                            }
                        });
                        // Column headers sort the table; the arrow marks the active column.
                        let mut header_button = |ui: &mut Ui, text: &str, key: SortBy| {
                            let arrow = if sort == key { if key == SortBy::Date { " ↓" } else { " ↑" } } else { "" };
                            let label = RichText::new(format!("{text}{arrow}")).strong().family(semibold.clone()).color(tokens.text_secondary);
                            let button = ui
                                .add(egui::Label::new(label).wrap().sense(egui::Sense::click()))
                                .on_hover_text(crate::i18n::t("Sort by this column"));
                            button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
                            if button.clicked() {
                                sort = key;
                            }
                        };
                        ui.allocate_ui_with_layout(egui::vec2(title_width, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_width(title_width);
                            if compact {
                                ui.horizontal_wrapped(|ui| {
                                    header_button(ui, crate::i18n::t("Title"), SortBy::Title);
                                    header_button(ui, date_header, SortBy::Date);
                                });
                            } else {
                                header_button(ui, crate::i18n::t("Title"), SortBy::Title);
                            }
                        });
                        if !compact {
                            ui.allocate_ui_with_layout(egui::vec2(date_width, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_width(date_width);
                                header_button(ui, date_header, SortBy::Date);
                            });
                        }
                        ui.allocate_ui_with_layout(egui::vec2(28.0, 30.0), egui::Layout::left_to_right(egui::Align::Center), |_ui| {});
                        ui.end_row();
                        let y = ui.cursor().top();
                        separators.push(y);

                        for record in &rows {
                            let peers = &title_paths[&record.title.to_lowercase()];
                            let duplicate = peers.len() > 1;
                            let full_path = record.root.display().to_string();
                            let spoken_title = if duplicate { format!("{} — {full_path}", record.title) } else { record.title.clone() };
                            let display_path = if duplicate { distinct_root_path(&record.root, peers) } else { full_path.clone() };
                            let mut checked = self.selected.contains(&record.id);
                            let mut row_action = None;
                            let row_top = ui.cursor().top();
                            let can_open_row = can_open(record);
                            let row_background = ui.interact(
                                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(table_width, row_height)),
                                ui.make_persistent_id(("dashboard-project-row", &record.id)),
                                if can_open_row { egui::Sense::click() } else { egui::Sense::hover() },
                            );
                            let row_background =
                                if can_open_row { row_background.on_hover_cursor(egui::CursorIcon::PointingHand) } else { row_background };
                            let gy = |ui: &mut Ui, width: f32, add: &mut dyn FnMut(&mut Ui)| {
                                ui.allocate_ui_with_layout(egui::vec2(width, row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.set_min_width(width);
                                    add(ui);
                                });
                            };
                            gy(ui, 24.0, &mut |ui| {
                                crate::components::check(ui, crate::i18n::tf("Select {title}", &[("title", &spoken_title)]).as_str(), &mut checked);
                            });
                            if checked != self.selected.contains(&record.id) {
                                if checked {
                                    self.selected.insert(record.id.clone());
                                } else {
                                    self.selected.remove(&record.id);
                                }
                            }
                            // The PDF's first page, small, before the title (a faint page while
                            // it renders or when there is no PDF yet).
                            ui.allocate_ui_with_layout(egui::vec2(title_width, row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(title_width);
                                if thumbnail {
                                    let (slot, _) = ui.allocate_exact_size(egui::vec2(THUMB.x, THUMB.y), egui::Sense::hover());
                                    match self.thumbnails.get(&record.root) {
                                        Some(texture) => {
                                            let size = texture.size_vec2();
                                            let scale = (THUMB.x / size.x).min(THUMB.y / size.y);
                                            let picture = egui::Rect::from_center_size(slot.center(), size * scale);
                                            ui.painter().image(
                                                texture.id(),
                                                picture,
                                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                                egui::Color32::WHITE,
                                            );
                                            ui.painter().rect_stroke(
                                                picture,
                                                1.0,
                                                egui::Stroke::new(1.0, tokens.separator),
                                                egui::StrokeKind::Outside,
                                            );
                                        }
                                        None => {
                                            let fill =
                                                if self.thumbnails.waiting(&record.root) { tokens.hover } else { tokens.hover.gamma_multiply(0.5) };
                                            ui.painter().rect(slot, 1.0, fill, egui::Stroke::new(1.0, tokens.separator), egui::StrokeKind::Inside);
                                        }
                                    }
                                    ui.add_space(crate::theme::spacing::MD);
                                }
                                let thumb_width = if thumbnail { THUMB.x + crate::theme::spacing::MD + ui.spacing().item_spacing.x } else { 0.0 };
                                let text_width = (title_width - thumb_width).max(80.0);
                                ui.allocate_ui_with_layout(egui::vec2(text_width, row_height), egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.set_min_width(text_width);
                                    ui.set_max_width(text_width);
                                    // Title and path centred in the row: the title line is one text line
                                    // tall (not a 28 px control row), with equal space above and below.
                                    ui.spacing_mut().interact_size.y = 18.0;
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.add_space((row_height - 18.0 - 2.0 - 16.0) / 2.0);
                                    ui.horizontal_wrapped(|ui| {
                                        let title = ui.add_enabled(
                                            can_open(record),
                                            egui::Label::new(
                                                RichText::new(&record.title).strong().family(semibold.clone()).color(tokens.text_primary),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        title.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, can_open(record), &record.title));
                                        ui.ctx().accesskit_node_builder(title.id, |node| {
                                            node.set_label(crate::i18n::tf("Open {title}", &[("title", &spoken_title)]))
                                        });
                                        title.clone().on_hover_text(&full_path);
                                        let enter = title.has_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                                        if can_open(record) && (title.clicked() || enter) {
                                            row_action = Some(RowAction::Open(record.root.clone()));
                                        }
                                        // A compact row needs room for its path and actions even with many tags.
                                        // Show a few colored chips and an accessible remainder; the row menu
                                        // still offers every tag individually.
                                        let visible_tags = if compact { record.tags.len().min(2) } else { record.tags.len() };
                                        for tag in record.tags.iter().take(visible_tags) {
                                            let display_tag = if compact && tag.chars().count() > 12 {
                                                format!("{}…", tag.chars().take(11).collect::<String>())
                                            } else {
                                                tag.clone()
                                            };
                                            let chip = crate::components::badge(ui, &display_tag, tag_tone(tag)).on_hover_text(tag);
                                            ui.ctx().accesskit_node_builder(chip.id, |node| node.set_label(tag.clone()));
                                        }
                                        if visible_tags < record.tags.len() {
                                            let count = record.tags.len() - visible_tags;
                                            let label = crate::i18n::tf("{count} more tags", &[("count", &count.to_string())]);
                                            let badge = crate::components::badge(ui, &format!("+{count}"), crate::components::Tone::Neutral)
                                                .on_hover_text(&label);
                                            ui.ctx().accesskit_node_builder(badge.id, |node| node.set_label(label));
                                        }
                                        if record.archived {
                                            crate::components::badge(ui, crate::i18n::t("Archived"), crate::components::Tone::Neutral);
                                        }
                                        if record.missing {
                                            ui.label(RichText::new(crate::i18n::t("Missing")).small().color(tokens.warning));
                                            if crate::components::button_with(
                                                ui,
                                                crate::i18n::t("Locate…"),
                                                crate::components::Kind::Secondary,
                                                None,
                                                crate::components::Density::Compact,
                                                true,
                                            )
                                            .clicked()
                                            {
                                                row_action = Some(RowAction::Locate(record.id.clone()));
                                            }
                                        }
                                    });
                                    // Explicitly lay out the distinguishing path at the assigned text width.
                                    // Long unbroken components must wrap instead of widening a grid cell.
                                    let label = if duplicate {
                                        let mut job = egui::text::LayoutJob::simple(
                                            display_path.clone(),
                                            egui::TextStyle::Small.resolve(ui.style()),
                                            tokens.text_secondary,
                                            text_width,
                                        );
                                        job.wrap.break_anywhere = true;
                                        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                                        egui::Label::new(galley)
                                    } else {
                                        egui::Label::new(RichText::new(&display_path).small().color(tokens.text_secondary)).truncate()
                                    };
                                    let path = ui.add(label).on_hover_text(&full_path);
                                    ui.ctx().accesskit_node_builder(path.id, |node| node.set_label(full_path.clone()));
                                    if compact {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(date_text(record_date(record, self.section))).small().color(tokens.text_secondary),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                            });
                            if !compact {
                                gy(ui, date_width, &mut |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(date_text(record_date(record, self.section))).color(tokens.text_secondary))
                                            .truncate(),
                                    );
                                });
                            }
                            gy(ui, 28.0, &mut |ui| {
                                let actions_button = crate::icons::icon_button(
                                    ui,
                                    crate::icons::MORE,
                                    &crate::i18n::tf("Actions for {file}", &[("file", &spoken_title)]),
                                );
                                let menu = crate::components::menu_for(&actions_button).show(|ui| {
                                    let mut chosen = None;
                                    if components::menu_item(ui, crate::i18n::t("Open"), can_open(record)).clicked() {
                                        chosen = Some(RowAction::Open(record.root.clone()));
                                        ui.close();
                                    }
                                    if components::menu_item(ui, crate::i18n::t("Rename…"), true).clicked() {
                                        chosen = Some(RowAction::Rename(record.id.clone(), record.title.clone()));
                                        ui.close();
                                    }
                                    if components::menu_item(ui, crate::i18n::t("Add tag…"), true).clicked() {
                                        chosen = Some(RowAction::AddTag(record.id.clone()));
                                        ui.close();
                                    }
                                    let mut remove_tags = |ui: &mut Ui| {
                                        for tag in &record.tags {
                                            if components::menu_item(ui, &crate::i18n::tf("Remove tag {tag}", &[("tag", tag)]), true).clicked() {
                                                chosen = Some(RowAction::RemoveTag(record.id.clone(), tag.clone()));
                                                ui.close();
                                            }
                                        }
                                    };
                                    if record.tags.len() > 5 {
                                        egui::ScrollArea::vertical().max_height(5.0 * theme::size::ROW).show(ui, remove_tags);
                                    } else {
                                        remove_tags(ui);
                                    }
                                    let favorite = if record.favorite { "Remove from favorites" } else { "Add to favorites" };
                                    if components::menu_item(ui, crate::i18n::t(favorite), true).clicked() {
                                        chosen = Some(RowAction::Favorite(record.id.clone(), !record.favorite));
                                        ui.close();
                                    }
                                    if record.archived {
                                        if components::menu_item(ui, crate::i18n::t("Unarchive"), true).clicked() {
                                            chosen = Some(RowAction::Archive(record.id.clone(), false));
                                            ui.close();
                                        }
                                    } else if components::menu_item(ui, crate::i18n::t("Archive"), true).clicked() {
                                        chosen = Some(RowAction::Archive(record.id.clone(), true));
                                        ui.close();
                                    }
                                    if record.trashed {
                                        if components::menu_item(ui, crate::i18n::t("Restore"), true).clicked() {
                                            chosen = Some(RowAction::Trash(record.id.clone(), false));
                                            ui.close();
                                        }
                                    } else if components::menu_item(ui, crate::i18n::t("Trash"), true).clicked() {
                                        chosen = Some(RowAction::Trash(record.id.clone(), true));
                                        ui.close();
                                    }
                                    if record.missing && components::menu_item(ui, crate::i18n::t("Locate…"), true).clicked() {
                                        chosen = Some(RowAction::Locate(record.id.clone()));
                                        ui.close();
                                    }
                                    components::menu_separator(ui);
                                    if components::menu_item(ui, crate::i18n::t("Remove from list…"), true).clicked() {
                                        chosen = Some(RowAction::Remove(Box::new(record.clone())));
                                        ui.close();
                                    }
                                    chosen
                                });
                                if let Some(chosen) = menu.and_then(|response| response.inner) {
                                    row_action = Some(chosen);
                                }
                            });
                            ui.end_row();
                            if row_action.is_none() && can_open_row && row_background.clicked() {
                                row_action = Some(RowAction::Open(record.root.clone()));
                            }
                            let row_rect = egui::Rect::from_min_max(
                                egui::pos2(ui.min_rect().left(), row_top),
                                egui::pos2(ui.min_rect().right(), ui.cursor().top()),
                            );
                            if row_rect.contains(ui.input(|input| input.pointer.hover_pos()).unwrap_or_default()) {
                                hovered = Some(row_rect.y_range());
                            }
                            separators.push(row_rect.bottom());
                            if let Some(chosen) = row_action {
                                actions.push(chosen);
                            }
                        }
                    });
                    self.sort = sort;
                });
            let card = card_shown.response.rect.x_range().shrink(1.0);
            if let Some(rows) = hovered {
                ui.painter().rect_filled(egui::Rect::from_x_y_ranges(card, rows), 0.0, tokens.accent.gamma_multiply(0.06));
            }
            // The last row's line would double the card's own border.
            let bottom = card_shown.response.rect.bottom() - 6.0;
            for y in separators.into_iter().filter(|y| *y < bottom) {
                ui.painter().hline(card, y, line);
            }
            ui.add_space(crate::theme::spacing::MD);
            ui.vertical_centered(|ui| {
                let footer =
                    crate::i18n::tf("Showing {shown} out of {total} projects", &[("shown", &shown.to_string()), ("total", &total.to_string())]);
                ui.label(RichText::new(footer).color(tokens.text_secondary));
            });
        }

        for row_action in actions {
            match row_action {
                RowAction::Open(root) => *action = Some(DashboardAction::Open { root }),
                RowAction::Rename(id, title) => {
                    self.edit = Some(Edit { id, kind: EditKind::Rename, text: title, focus: true });
                }
                RowAction::AddTag(id) => {
                    self.edit = Some(Edit { id, kind: EditKind::AddTag, text: String::new(), focus: true });
                }
                RowAction::RemoveTag(id, tag) => self.remove_tag(store, &id, &tag),
                RowAction::Favorite(id, favorite) => {
                    let saved = crate::i18n::t(if favorite { "Project added to Favorites." } else { "Project removed from Favorites." });
                    self.mutate(store, saved, |store| store.set_favorite(&id, favorite));
                }
                RowAction::Archive(id, archived) => {
                    let saved = crate::i18n::t(if archived {
                        "Project archived. Files were not changed."
                    } else {
                        "Project unarchived. Files were not changed."
                    });
                    self.mutate(store, saved, |store| store.set_archived(&id, archived));
                }
                RowAction::Trash(id, trashed) => {
                    let saved =
                        crate::i18n::t(if trashed { "Project moved to Trash. Files were not deleted." } else { "Project restored from Trash." });
                    self.mutate(store, saved, |store| {
                        guard_open_trash(store, std::iter::once(id.as_str()), trashed, open_roots)?;
                        store.set_trashed(&id, trashed)
                    });
                }
                RowAction::Remove(record) => {
                    if requested_remove.is_some() {
                        ambiguous_remove = true;
                    } else {
                        requested_remove = Some(RemovePlan { view: self.remove_view(), records: vec![*record], selected: None, page: 0 });
                    }
                }
                RowAction::Locate(id) => self.locate(store, &id),
            }
        }

        if let Some(plan) = requested_remove {
            if ambiguous_remove || bulk.is_some() {
                self.set_error(crate::i18n::t("Choose one removal action at a time."));
            } else {
                self.request_remove(store, plan, open_roots);
            }
            return;
        }
        if let Some(bulk) = bulk {
            let applicable: Vec<String> =
                rows.iter().filter(|record| self.selected.contains(&record.id) && bulk.applies(record)).map(|record| record.id.clone()).collect();
            let count = applicable.len();
            let saved = match bulk {
                BulkAction::Archive => {
                    crate::i18n::tf("Archived {count} selected project(s). Files were not changed.", &[("count", &count.to_string())])
                }
                BulkAction::Unarchive => {
                    crate::i18n::tf("Unarchived {count} selected project(s). Files were not changed.", &[("count", &count.to_string())])
                }
                BulkAction::Trash => {
                    crate::i18n::tf("Moved {count} selected project(s) to Trash. Files were not deleted.", &[("count", &count.to_string())])
                }
                BulkAction::Restore => crate::i18n::tf("Restored {count} selected project(s) from Trash.", &[("count", &count.to_string())]),
            };
            self.mutate(store, &saved, move |store| {
                guard_open_trash(store, applicable.iter().map(String::as_str), bulk == BulkAction::Trash, open_roots)?;
                for id in &applicable {
                    match bulk {
                        BulkAction::Archive => store.set_archived(id, true)?,
                        BulkAction::Unarchive => store.set_archived(id, false)?,
                        BulkAction::Trash => store.set_trashed(id, true)?,
                        BulkAction::Restore => store.set_trashed(id, false)?,
                    }
                }
                Ok(())
            });
            self.selected.clear();
        }
    }

    fn show_edit_bar(&mut self, ui: &mut Ui, store: &mut Option<ProjectStore>) {
        let mut submit = None;
        let mut cancel = self.edit.is_some() && crate::widgets::escape_pressed(ui);
        if let Some(edit) = &mut self.edit {
            let (heading, label_text) = match edit.kind {
                EditKind::Rename => (crate::i18n::t("Rename project"), crate::i18n::t("Title")),
                EditKind::AddTag => (crate::i18n::t("Add tag"), crate::i18n::t("Tag")),
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::fonts::semibold(heading).strong());
                ui.label(label_text);
                let field = components::field(
                    ui,
                    label_text,
                    &mut edit.text,
                    components::FieldOptions { width: Some(240.0), focus: std::mem::take(&mut edit.focus), ..Default::default() },
                );
                let entered = field.submitted;
                if components::button(ui, crate::i18n::t("Save"), components::Kind::Primary).clicked() || entered {
                    submit = Some((edit.id.clone(), edit.kind, edit.text.clone()));
                }
                if components::button(ui, crate::i18n::t("Cancel"), components::Kind::Ghost).clicked() {
                    cancel = true;
                }
            });
        }
        if cancel {
            self.edit = None;
        }
        if let Some((id, kind, text)) = submit {
            let message = crate::i18n::t(match kind {
                EditKind::Rename => "Project renamed.",
                EditKind::AddTag => "Tag added.",
            });
            let result = match store.as_mut() {
                Some(store) => {
                    let update = match kind {
                        EditKind::Rename => store.rename_title(&id, text),
                        EditKind::AddTag => store.add_tag(&id, text),
                    };
                    match update {
                        Ok(()) => store.save(),
                        Err(error) => Err(error),
                    }
                }
                None => Err(io::Error::other(crate::i18n::t("the project library is unavailable"))),
            };
            match result {
                Ok(()) => {
                    self.edit = None;
                    self.set_ok(message);
                }
                Err(error) => self.set_error(crate::i18n::tf(
                    match kind {
                        EditKind::Rename => "Could not rename the project: {error}",
                        EditKind::AddTag => "Could not add the tag: {error}",
                    },
                    &[("error", &error.to_string())],
                )),
            }
        }
    }

    fn remove_view(&self) -> RemoveView {
        RemoveView { section: self.section, tag: self.tag.clone(), search: self.search.clone() }
    }

    fn validate_remove_plan(&self, store: &ProjectStore, plan: &RemovePlan, open_roots: OpenRoots<'_>) -> io::Result<()> {
        let stale = || io::Error::other(crate::i18n::t("Removal confirmation changed; nothing was removed. Select the visible projects again."));
        if plan.view != self.remove_view()
            || plan.selected.as_ref().is_some_and(|selected| {
                selected != &self.selected || selected.len() != plan.records.len() || plan.records.iter().any(|record| !selected.contains(&record.id))
            })
            || plan.records.iter().any(|record| !record_matches(record, self.section, self.tag.as_deref(), &self.search))
        {
            return Err(stale());
        }
        store.validate_removal(&plan.records)?;
        guard_open_remove(&plan.records, open_roots)
    }

    fn request_remove(&mut self, store: &Option<ProjectStore>, plan: RemovePlan, open_roots: OpenRoots<'_>) {
        if self.edit.is_some() {
            self.set_error(crate::i18n::t("Save or cancel the project edit before removing records."));
            return;
        }
        let result = store
            .as_ref()
            .ok_or_else(|| io::Error::other(crate::i18n::t("the project library is unavailable")))
            .and_then(|store| self.validate_remove_plan(store, &plan, open_roots));
        match result {
            Ok(()) => {
                self.status = None;
                self.confirm_remove = Some(plan);
            }
            Err(error) => self.set_error(error.to_string()),
        }
    }

    fn show_remove_bar(&mut self, ui: &mut Ui, store: &mut Option<ProjectStore>, open_roots: OpenRoots<'_>) {
        // An explicit filter/selection change cancels an existing confirmation,
        // rather than silently removing only the still-visible subset.
        if self
            .confirm_remove
            .as_ref()
            .is_some_and(|plan| plan.view != self.remove_view() || plan.selected.as_ref().is_some_and(|selected| selected != &self.selected))
        {
            self.confirm_remove = None;
            self.set_error(crate::i18n::t("Removal confirmation changed; nothing was removed. Select the visible projects again."));
            return;
        }
        let mut confirm = false;
        let mut cancel = crate::widgets::escape_pressed(ui);
        if let Some(plan) = &mut self.confirm_remove {
            let count = plan.records.len();
            let bulk = plan.selected.is_some();
            if bulk {
                ui.add(
                    egui::Label::new(crate::i18n::tf(
                        "Remove {count} selected project(s) from the list? Project files and recovery drafts stay on disk.",
                        &[("count", &count.to_string())],
                    ))
                    .wrap(),
                );
            } else if let Some(record) = plan.records.first() {
                ui.add(
                    egui::Label::new(crate::i18n::tf("Remove “{title}” from the list? The project files stay on disk.", &[("title", &record.title)]))
                        .wrap(),
                );
                ui.label(crate::i18n::t("Recovery drafts stay on disk."));
            }
            // Keep exact identities and the confirmation footer separate even
            // for many long names/paths in a compact logical viewport.
            const PER_PAGE: usize = 8;
            let pages = count.div_ceil(PER_PAGE).max(1);
            plan.page = plan.page.min(pages - 1);
            if pages > 1 {
                ui.horizontal_wrapped(|ui| {
                    let density = components::Density::Compact;
                    if components::button_with(ui, crate::i18n::t("Previous"), components::Kind::Secondary, None, density, plan.page > 0).clicked() {
                        plan.page -= 1;
                    }
                    ui.label(crate::i18n::tf("Page {index} of {count}", &[("index", &(plan.page + 1).to_string()), ("count", &pages.to_string())]));
                    if components::button_with(ui, crate::i18n::t("Next"), components::Kind::Secondary, None, density, plan.page + 1 < pages)
                        .clicked()
                    {
                        plan.page += 1;
                    }
                });
            }
            let start = plan.page * PER_PAGE;
            egui::ScrollArea::vertical().id_salt(("dashboard-remove-identities", plan.page)).max_height(5.0 * theme::size::ROW).show(ui, |ui| {
                for record in &plan.records[start..(start + PER_PAGE).min(count)] {
                    ui.add(egui::Label::new(format!("{} — {}", record.title, record.root.display())).wrap().selectable(true));
                    ui.add(egui::Label::new(crate::i18n::tf("Project ID: {id}", &[("id", &record.id)])).wrap().selectable(true));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if components::button(
                    ui,
                    crate::i18n::t(if bulk { "Remove selected from list" } else { "Remove from list" }),
                    components::Kind::Danger,
                )
                .clicked()
                {
                    confirm = true;
                }
                if components::button(ui, crate::i18n::t("Cancel"), components::Kind::Ghost).clicked() {
                    cancel = true;
                }
            });
        }
        if cancel {
            self.confirm_remove = None;
            return;
        }
        if confirm && let Some(plan) = self.confirm_remove.take() {
            let result = (|| {
                let store = store.as_mut().ok_or_else(|| io::Error::other(crate::i18n::t("the project library is unavailable")))?;
                self.validate_remove_plan(store, &plan, open_roots)?;
                store.remove_records_and_save(&plan.records)
            })();
            #[cfg(test)]
            let result = if self.simulate_remove_sync_error {
                result.map(|publication| match publication {
                    RegistryPublication::Published => {
                        RegistryPublication::DurabilityUncertain(io::Error::other("synthetic registry directory sync failure"))
                    }
                    uncertain => uncertain,
                })
            } else {
                result
            };
            match result {
                Ok(publication) => {
                    for record in &plan.records {
                        self.selected.remove(&record.id);
                    }
                    match publication {
                        RegistryPublication::Published => {
                            if plan.selected.is_some() {
                                self.set_ok(crate::i18n::tf("Removed {count} selected project(s) from the list. Files were not deleted.", &[("count", &plan.records.len().to_string())]));
                            } else {
                                self.set_ok(crate::i18n::t("Removed the project from the list. Its files were not deleted."));
                            }
                        }
                        RegistryPublication::DurabilityUncertain(error) => self.set_error(crate::i18n::tf(
                            "Removal published, but registry durability could not be verified: {error}. Reopen the library before relying on persistence; do not repeat the old removal.",
                            &[("error", &error.to_string())],
                        )),
                    }
                }
                Err(error) => self.set_error(crate::i18n::tf("Could not update the project library: {error}", &[("error", &error.to_string())])),
            }
        }
    }

    fn locate(&mut self, store: &mut Option<ProjectStore>, id: &str) {
        let Some(folder) = rfd::FileDialog::new().set_title(crate::i18n::t("Locate the project folder")).pick_folder() else { return };
        let result = match store.as_mut() {
            Some(store) => match store.relocate(id, &folder) {
                Ok(()) => store.save(),
                Err(error) => Err(error),
            },
            None => Err(io::Error::other(crate::i18n::t("the project library is unavailable"))),
        };
        match result {
            Ok(()) => {
                self.selected.remove(id);
                self.set_ok(crate::i18n::t("Project relocated."));
            }
            Err(error) => self.set_error(crate::i18n::tf("Could not relocate the project: {error}", &[("error", &error.to_string())])),
        }
    }

    fn remove_tag(&mut self, store: &mut Option<ProjectStore>, id: &str, tag: &str) {
        let result = store
            .as_mut()
            .ok_or_else(|| io::Error::other(crate::i18n::t("the project library is unavailable")))
            .and_then(|store| remove_tag_and_save(store, id, tag));
        match result {
            Ok(()) => self.set_ok(crate::i18n::t("Tag removed.")),
            Err(error) => self.set_error(crate::i18n::tf("Could not update the project library: {error}", &[("error", &error.to_string())])),
        }
    }

    fn mutate(&mut self, store: &mut Option<ProjectStore>, saved: &str, update: impl FnOnce(&mut ProjectStore) -> io::Result<()>) {
        let result = match store.as_mut() {
            Some(store) => match update(store) {
                Ok(()) => store.save(),
                Err(error) => Err(error),
            },
            None => Err(io::Error::other(crate::i18n::t("the project library is unavailable"))),
        };
        match result {
            Ok(()) => self.set_ok(saved),
            Err(error) => self.set_error(crate::i18n::tf("Could not update the project library: {error}", &[("error", &error.to_string())])),
        }
    }

    fn set_ok(&mut self, text: impl Into<String>) {
        self.status = Some(Status { text: text.into(), error: false });
    }

    fn set_error(&mut self, text: impl Into<String>) {
        self.status = Some(Status { text: text.into(), error: true });
    }
}

/// The size of a project's page-1 thumbnail in the list: a portrait page within the row.
const THUMB: egui::Vec2 = egui::vec2(28.0, 38.0);

/// A full-width navigation row; the selected one carries the accent tint, as in a sidebar.
fn nav_item(ui: &mut Ui, icon: &'static str, text: &str, selected: bool) -> egui::Response {
    crate::widgets::row(ui, crate::widgets::Row::new(text).icon(icon).selected(selected)).response
}

// Reject the entire applicable Trash request before any metadata mutation. A future
// close-and-trash flow must use the close guard, not silently close/save a project.
fn guard_open_trash<'a>(store: &ProjectStore, ids: impl IntoIterator<Item = &'a str>, trashed: bool, open_roots: OpenRoots<'_>) -> io::Result<()> {
    if !trashed {
        return Ok(());
    }
    let uncertain = crate::i18n::t(
        "Could not verify an open or selected project path. Close open projects or reopen the library before moving projects to Trash.",
    );
    // Resolve the actual records the metadata update will target, before changing
    // any flag. A stale/missing ID cannot authorize a partial bulk Trash.
    let roots = ids
        .into_iter()
        .map(|id| store.get(id).map(|record| record.root.as_path()).ok_or_else(|| io::Error::other(uncertain)))
        .collect::<io::Result<Vec<_>>>()?;
    guard_closed_roots(roots.iter().copied(), open_roots, crate::i18n::t("Close any selected open project before moving it to Trash."), uncertain)
}

fn guard_open_remove(records: &[ProjectRecord], open_roots: OpenRoots<'_>) -> io::Result<()> {
    guard_closed_roots(
        records.iter().map(|record| record.root.as_path()),
        open_roots,
        crate::i18n::t("Close any selected open project before removing it from the list."),
        crate::i18n::t("Could not verify an open or selected project path. Close open projects or reopen the library before removing records."),
    )
}

/// Shared F05 root guard: exact open-root spelling first, then conservative
/// canonical checks for the current open tabs and affected record paths only.
/// No source scan or mutation, and no claim of filesystem identity CAS.
fn guard_closed_roots<'a>(
    roots: impl Iterator<Item = &'a Path> + Clone,
    open_roots: OpenRoots<'_>,
    blocked: &'static str,
    uncertain: &'static str,
) -> io::Result<()> {
    let opened: BTreeSet<&Path> = open_roots.tabs.iter().copied().chain(open_roots.active).collect();
    if roots.clone().any(|root| opened.contains(root)) {
        return Err(io::Error::other(blocked));
    }
    if opened.is_empty() {
        return Ok(());
    }
    // Session/tab roots were canonical when opened. Resolve only these and
    // the explicitly selected root names; no scans or reads of source files.
    // If any open root has disappeared or changed spelling, fail closed.
    for root in &opened {
        if root.canonicalize().ok().as_deref() != Some(*root) {
            return Err(io::Error::other(uncertain));
        }
    }
    for root in roots {
        match root.canonicalize() {
            Ok(canonical) if opened.contains(canonical.as_path()) => return Err(io::Error::other(blocked)),
            Ok(canonical) if canonical.as_path() != root => return Err(io::Error::other(uncertain)),
            Ok(_) => (),
            // Missing closed records are still metadata-action eligible; exact
            // root equality was already checked before attempting resolution.
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(_) => return Err(io::Error::other(uncertain)),
        }
    }
    Ok(())
}

fn can_open(record: &ProjectRecord) -> bool {
    !record.missing && !record.trashed
}

/// A bulk action the current section offers for the selected records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BulkAction {
    Archive,
    Unarchive,
    Trash,
    Restore,
}

impl BulkAction {
    /// Mixed selections only change the records the action applies to.
    fn applies(self, record: &ProjectRecord) -> bool {
        match self {
            BulkAction::Archive => !record.archived && !record.trashed,
            BulkAction::Unarchive => record.archived,
            BulkAction::Trash => !record.trashed,
            BulkAction::Restore => record.trashed,
        }
    }
}

fn bulk_actions(section: Section, rows: &[ProjectRecord], selected: &BTreeSet<String>) -> Vec<BulkAction> {
    let records: Vec<&ProjectRecord> = rows.iter().filter(|record| selected.contains(&record.id)).collect();
    match section {
        Section::Trash => records.iter().any(|record| record.trashed).then_some(BulkAction::Restore).into_iter().collect(),
        Section::Archive => records.iter().any(|record| record.archived).then_some(BulkAction::Unarchive).into_iter().collect(),
        _ => {
            let mut actions = Vec::new();
            if records.iter().any(|record| BulkAction::Archive.applies(record)) {
                actions.push(BulkAction::Archive);
            }
            if records.iter().any(|record| BulkAction::Unarchive.applies(record)) {
                actions.push(BulkAction::Unarchive);
            }
            if records.iter().any(|record| BulkAction::Trash.applies(record)) {
                actions.push(BulkAction::Trash);
            }
            actions
        }
    }
}

/// Do not leave a rejected tag removal in memory for a later unrelated metadata save. The
/// existing set_tags API normalizes; reject malformed legacy tags rather than changing their
/// spelling/order or dropping other entries during rollback. Other registry actions are unchanged.
fn remove_tag_and_save(store: &mut ProjectStore, id: &str, tag: &str) -> io::Result<()> {
    let mut matching = store.list().iter().filter(|record| record.id == id);
    let Some(record) = matching.next() else { return Err(io::Error::other(crate::i18n::t("The project or tag no longer exists."))) };
    let original = record.tags.clone();
    let mut identities = BTreeSet::new();
    if matching.next().is_some() || original.iter().any(|tag| tag.is_empty() || tag.trim() != tag || !identities.insert(tag.to_ascii_lowercase())) {
        return Err(io::Error::other(crate::i18n::t("Invalid project or tag metadata; the library was left unchanged.")));
    }
    if !original.iter().any(|existing| existing.eq_ignore_ascii_case(tag)) {
        return Err(io::Error::other(crate::i18n::t("The project or tag no longer exists.")));
    }
    store.remove_tag(id, tag)?;
    if let Err(error) = store.save() {
        // save returns errors before publishing the replacement. The preflight ensures
        // set_tags restores exactly the same ordered strings without normalization changes.
        store.set_tags(id, original)?;
        return Err(error);
    }
    Ok(())
}

fn record_date(record: &ProjectRecord, section: Section) -> u64 {
    if section == Section::Recent { record.last_opened_at } else { record.modified_at }
}

fn date_text(timestamp: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(timestamp, |duration| duration.as_secs());
    match now.saturating_sub(timestamp) {
        0..=45 => crate::i18n::t("just now").to_owned(),
        46..=90 => crate::i18n::t("1 min ago").to_owned(),
        elapsed @ 91..=3599 => crate::i18n::tf("{count} min ago", &[("count", &(elapsed / 60).to_string())]),
        3600..=7199 => crate::i18n::t("1 h ago").to_owned(),
        elapsed => crate::i18n::tf("{count} h ago", &[("count", &(elapsed / 3600).to_string())]),
    }
}

fn sort_records(rows: &mut [ProjectRecord], section: Section, sort: SortBy) {
    rows.sort_by(|a, b| {
        let date = || record_date(b, section).cmp(&record_date(a, section));
        let title = || a.title.to_lowercase().cmp(&b.title.to_lowercase());
        match sort {
            SortBy::Date => date().then_with(title),
            SortBy::Title => title().then_with(date),
        }
        .then_with(|| a.root.cmp(&b.root))
    });
}

/// A stable, order-independent palette using the suite's readable soft badge tones. Match
/// the library's case-insensitive ASCII tag identity; text remains the primary identifier.
fn tag_tone(tag: &str) -> components::Tone {
    let hash =
        tag.trim().bytes().fold(0xcbf29ce484222325_u64, |hash, byte| (hash ^ u64::from(byte.to_ascii_lowercase())).wrapping_mul(0x100000001b3));
    const PALETTE: [components::Tone; 5] =
        [components::Tone::Accent, components::Tone::Good, components::Tone::Warn, components::Tone::Bad, components::Tone::Neutral];
    PALETTE[(hash % PALETTE.len() as u64) as usize]
}

/// Show the shortest whole-component suffix distinguishing a shared title. Preserve native
/// path separators; when no suffix is unique (e.g. one root contains another), show the full path.
fn distinct_root_path(root: &Path, peers: &[PathBuf]) -> String {
    let parts: Vec<_> = root.components().collect();
    for start in (0..parts.len()).rev() {
        let suffix: PathBuf = parts[start..].iter().map(|part| part.as_os_str()).collect();
        if peers.iter().filter(|peer| peer.ends_with(&suffix)).count() == 1 {
            return if start == 0 { root.display().to_string() } else { format!("…{}{}", std::path::MAIN_SEPARATOR, suffix.display()) };
        }
    }
    root.display().to_string()
}

fn record_matches(record: &ProjectRecord, section: Section, tag: Option<&str>, query: &str) -> bool {
    let in_section = match section {
        // All is the library minus the trash; Archive is the archived subset of it.
        Section::All => !record.trashed,
        Section::Recent => !record.archived && !record.trashed && record.last_opened_at > 0,
        Section::Favorites => record.favorite && !record.trashed,
        Section::Templates => false,
        Section::Workspace => !record.archived && can_open(record),
        Section::Archive => record.archived && !record.trashed,
        Section::Trash => record.trashed,
    };
    if !in_section {
        return false;
    }
    if let Some(tag) = tag
        && !record.tags.iter().any(|existing| existing.eq_ignore_ascii_case(tag))
    {
        return false;
    }
    let query = query.trim().to_lowercase();
    query.is_empty()
        || record.title.to_lowercase().contains(&query)
        || record.root.to_string_lossy().to_lowercase().contains(&query)
        || record.tags.iter().any(|tag| tag.to_lowercase().contains(&query))
}

fn template_matches(kind: TemplateKind, search: &str) -> bool {
    let query = search.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let engine = if kind.label().starts_with("Typst") { "typst" } else { "latex" };
    kind.label().to_lowercase().contains(query.as_str())
        || crate::i18n::t(kind.label()).to_lowercase().contains(query.as_str())
        || kind.description().to_lowercase().contains(query.as_str())
        // The card shows the translated description, so that text must match too.
        || crate::i18n::t(kind.description()).to_lowercase().contains(query.as_str())
        // The engine word filters a whole engine; a stray letter must not.
        || engine == query
}

fn template_card(ui: &mut Ui, kind: TemplateKind, preview: Option<&egui::TextureHandle>) -> bool {
    let tokens = theme::tokens(ui);
    let frame = egui::Frame::new()
        .fill(tokens.surface)
        .stroke(egui::Stroke::new(1.0, tokens.separator))
        .corner_radius(theme::radius::CONTAINER)
        .inner_margin(egui::Margin::symmetric(crate::theme::spacing::MD as i8, crate::theme::spacing::MD as i8));
    let response = frame.show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(136.0);
            template_thumbnail(ui, kind, preview);
            ui.add_space(crate::theme::spacing::SM);
            ui.label(crate::fonts::semibold(crate::i18n::t(kind.label())).strong().color(tokens.text_primary));
            let tag = if kind.label().starts_with("Typst") { "Typst" } else { "LaTeX" };
            ui.label(RichText::new(tag).small().color(tokens.accent));
            ui.add(egui::Label::new(RichText::new(crate::i18n::t(kind.description())).small().color(tokens.text_secondary)).wrap());
        });
    });
    let response = ui.interact(response.response.rect, ui.make_persistent_id(("dashboard-template", kind.label())), egui::Sense::click());
    let label = format!("{} — {}", crate::i18n::t(kind.label()), crate::i18n::t(kind.description()));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(response.rect, 10.0, egui::Stroke::new(1.0, tokens.accent), egui::StrokeKind::Inside);
    }
    let keyboard = response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space));
    response.clicked() || keyboard
}

fn template_thumbnail(ui: &mut Ui, kind: TemplateKind, preview: Option<&egui::TextureHandle>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(136.0, 86.0), egui::Sense::hover());
    let painter = ui.painter();
    let tokens = theme::tokens(ui);
    let paper = theme::pdf_page(ui);
    painter.rect_filled(rect, 3.0, paper);
    if let Some(texture) = preview {
        let size = texture.size_vec2();
        let scale = (rect.width() / size.x.max(1.0)).min(rect.height() / size.y.max(1.0));
        let drawn = egui::vec2(size.x * scale, size.y * scale);
        let target = egui::Rect::from_center_size(rect.center(), drawn);
        painter.image(texture.id(), target, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    }
    painter.rect_stroke(rect, 3.0, egui::Stroke::new(1.0, theme::pdf_page_border(ui)), egui::StrokeKind::Inside);
    if preview.is_some() {
        return;
    }
    let ink = theme::pdf_page_text(ui);
    let accent = tokens.accent;
    let left = rect.left() + 12.0;
    let right = rect.right() - 12.0;
    let mut y = rect.top() + 14.0;
    let line = |at: f32, from: f32, to: f32, color: egui::Color32, width: f32| {
        painter.line_segment([egui::pos2(from, at), egui::pos2(to, at)], egui::Stroke::new(width, color));
    };
    match kind {
        TemplateKind::Beamer => {
            painter.rect_stroke(rect.shrink(7.0), 2.0, egui::Stroke::new(1.0, accent), egui::StrokeKind::Inside);
            line(y, left, right - 20.0, accent, 2.5);
            y += 12.0;
            for _ in 0..3 {
                painter.circle_filled(egui::pos2(left + 2.0, y), 1.5, ink);
                line(y, left + 8.0, right - 20.0, ink, 1.2);
                y += 9.0;
            }
        }
        TemplateKind::Letter => {
            line(y, right - 54.0, right, ink, 1.2);
            y += 8.0;
            line(y, right - 44.0, right, ink, 1.2);
            y += 16.0;
            for width in [1.0, 0.92, 0.96, 0.7] {
                line(y, left, left + (right - left) * width, ink, 1.2);
                y += 8.0;
            }
        }
        _ => {
            if kind.label().starts_with("Typst") {
                painter.rect_filled(egui::Rect::from_min_size(egui::pos2(left, y - 4.0), egui::vec2(38.0, 5.0)), 2.0, accent);
                y += 8.0;
            } else {
                line(y, left, left + 58.0, accent, 2.5);
                y += 8.0;
            }
            line(y, left, left + 34.0, ink, 1.6);
            y += 12.0;
            for (width, gap) in [(1.0, 7.0), (0.92, 7.0), (0.98, 7.0), (0.64, 12.0), (0.9, 7.0), (0.76, 7.0)] {
                line(y, left, left + (right - left) * width, ink, 1.2);
                y += gap;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::accesskit;

    fn record(title: &str, tags: &[&str], archived: bool, trashed: bool, missing: bool) -> ProjectRecord {
        ProjectRecord {
            id: title.to_lowercase(),
            root: PathBuf::from("/projects").join(title),
            main: None,
            title: title.into(),
            tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
            favorite: false,
            owner: "You".into(),
            created_at: 0,
            modified_at: 0,
            last_opened_at: 0,
            archived,
            trashed,
            missing,
        }
    }

    #[test]
    fn favorites_follow_the_registry_flag_and_hide_trash() {
        let mut paper = record("Paper", &[], false, false, false);
        let other = record("Other", &[], false, false, false);
        assert!(!record_matches(&paper, Section::Favorites, None, ""));
        paper.favorite = true;
        assert!(record_matches(&paper, Section::Favorites, None, ""));
        assert!(!record_matches(&other, Section::Favorites, None, ""));
        let mut binned = record("Bin", &[], false, true, false);
        binned.favorite = true;
        assert!(!record_matches(&binned, Section::Favorites, None, ""));
    }

    #[test]
    fn bulk_actions_follow_section_and_record_state() {
        let paper = record("Paper", &[], false, false, false);
        let archived = record("Archived", &[], true, false, false);
        let trashed = record("Trashed", &[], false, true, false);
        let rows = vec![paper.clone(), archived.clone()];
        let selected: BTreeSet<String> = rows.iter().map(|record| record.id.clone()).collect();
        assert_eq!(bulk_actions(Section::All, &rows, &selected), vec![BulkAction::Archive, BulkAction::Unarchive, BulkAction::Trash]);
        assert_eq!(bulk_actions(Section::Archive, &rows, &selected), vec![BulkAction::Unarchive]);
        let only_trashed: BTreeSet<String> = [trashed.id.clone()].into_iter().collect();
        assert_eq!(bulk_actions(Section::Trash, std::slice::from_ref(&trashed), &only_trashed), vec![BulkAction::Restore]);
        // Mixed selections skip records the action would not change.
        assert!(!BulkAction::Archive.applies(&archived));
        assert!(!BulkAction::Unarchive.applies(&paper));
        assert!(!BulkAction::Trash.applies(&trashed));
        assert!(!BulkAction::Restore.applies(&paper));
    }

    #[test]
    fn trash_guard_checks_entire_selection_before_metadata_changes() {
        let library = tempfile::tempdir().unwrap();
        let active = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let closed = tempfile::tempdir().unwrap();
        let mut store = ProjectStore::open(library.path()).unwrap();
        let active_record = store.upsert(active.path(), None).unwrap().clone();
        let other_record = store.upsert(other.path(), None).unwrap().clone();
        let closed_record = store.upsert(closed.path(), None).unwrap().clone();
        let tabs = [other_record.root.as_path()];
        let open = OpenRoots { active: Some(&active_record.root), tabs: &tabs };
        let ids = [closed_record.id.as_str(), active_record.id.as_str()];
        assert!(guard_open_trash(&store, ids, true, open).is_err());
        assert!(guard_open_trash(&store, [closed_record.id.as_str(), other_record.id.as_str()], true, open).is_err());
        assert!(guard_open_trash(&store, [closed_record.id.as_str(), "missing-record"], true, open).is_err());
        assert!(store.list().iter().all(|record| !record.trashed));
        assert!(guard_open_trash(&store, [closed_record.id.as_str()], true, open).is_ok());
        assert!(guard_open_trash(&store, ids, false, open).is_ok());
        assert!(guard_open_trash(&store, ids, true, OpenRoots::default()).is_ok());
        store.set_archived(&active_record.id, true).unwrap();
        assert!(can_open(store.get(&active_record.id).unwrap()));
        assert!(guard_open_trash(&store, ids, true, open).is_err());
    }

    #[test]
    fn bulk_trash_rejects_open_project_and_announces_error() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let active = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let source = active.path().join("main.tex");
        std::fs::write(&source, "unchanged source").unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        let active_record = opened.upsert(active.path(), None).unwrap().clone();
        let other_id = opened.upsert(other.path(), None).unwrap().id.clone();
        opened.save().unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        state.selected.extend([other_id.clone(), active_record.id.clone()]);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        let run = |state: &mut DashboardState, store: &mut Option<ProjectStore>, events| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                state.show(ui, store, None, OpenRoots { active: Some(&active_record.root), ..Default::default() }, &HashMap::new());
            });
            output.textures_delta.clear();
            output.platform_output.accesskit_update.expect("accesskit tree")
        };
        run(&mut state, &mut store, vec![]);
        let tree = run(&mut state, &mut store, vec![]);
        let target = tree
            .nodes
            .iter()
            .find_map(|(id, node)| (node.role() == accesskit::Role::Button && node.label() == Some("Trash selected")).then_some(*id))
            .unwrap();
        run(
            &mut state,
            &mut store,
            vec![egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
                action: accesskit::Action::Click,
                target_node: target,
                target_tree: accesskit::TreeId::ROOT,
                data: None,
            })],
        );
        assert!(state.status.as_ref().is_some_and(|status| status.error && status.text.contains("Close any selected open project")));
        let tree = run(&mut state, &mut store, vec![]);
        assert!(
            tree.nodes.iter().any(|(_, node)| node.live() == Some(accesskit::Live::Polite)
                && node.label().or(node.value()).is_some_and(|label| label.contains("Close any selected open project"))),
            "{:#?}",
            tree.nodes
        );
        assert!(!store.as_ref().unwrap().get(&active_record.id).unwrap().trashed);
        assert!(!store.as_ref().unwrap().get(&other_id).unwrap().trashed);
        drop(store.take());
        let persisted = ProjectStore::open(library.path()).unwrap();
        assert!(!persisted.get(&active_record.id).unwrap().trashed);
        assert!(!persisted.get(&other_id).unwrap().trashed);
        store = Some(persisted);
        assert_eq!(std::fs::read_to_string(source).unwrap(), "unchanged source");
        store.as_mut().unwrap().set_trashed(&active_record.id, true).unwrap();
        run(&mut state, &mut store, vec![]);
        let tree = run(&mut state, &mut store, vec![]);
        assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Back to editor")));
    }

    #[test]
    fn dashboard_trash_accesskit_guards_all_open_roots_without_changing_unrelated_records() {
        assert!(crate::i18n::set_language("en"));
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        for title in ["Active", "Other open tab", "Closed", "Second closed"] {
            let root = roots.path().join(title);
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("main.tex"), title).unwrap();
            opened.upsert(&root, Some(title.into())).unwrap();
        }
        opened.save().unwrap();
        let initial = opened.list().to_vec();
        for record in &initial {
            let recovery = library.path().join("recovery").join(&record.id);
            std::fs::create_dir_all(&recovery).unwrap();
            std::fs::write(recovery.join("drafts.json"), &record.title).unwrap();
        }
        let registry = library.path().join("projects.json");
        let before = std::fs::read(&registry).unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        state.thumbnails.cache = Some(library.path().join("thumbnails"));
        let tabs = [initial[1].root.as_path()];
        let open = OpenRoots { active: Some(&initial[0].root), tabs: &tabs };
        let run = |state: &mut DashboardState, store: &mut Option<ProjectStore>, events| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                state.show(ui, store, None, open, &HashMap::new());
            });
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let click = |state: &mut DashboardState, store: &mut Option<ProjectStore>, label: &str| {
            let tree = run(state, store, vec![]);
            run(state, store, vec![dashboard_action(named_node(&tree, label), accesskit::Action::Click)])
        };
        let menu_click = |state: &mut DashboardState, store: &mut Option<ProjectStore>, label: &str| {
            let tree = run(state, store, vec![]);
            // "Trash"/"Archive" are also sidebar labels; target the actual
            // opened row menu, not the navigation widget with the same name.
            let target = tree
                .nodes
                .iter()
                .find_map(|(id, node)| {
                    (node.role() == accesskit::Role::MenuItem && node.label() == Some(label) && !node.is_disabled()).then_some(*id)
                })
                .unwrap_or_else(|| panic!("missing row menu action {label}: {:#?}", tree.nodes));
            run(state, store, vec![dashboard_action(target, accesskit::Action::Click)])
        };
        let row_action = |state: &mut DashboardState, store: &mut Option<ProjectStore>, title: &str, label: &str| {
            click(state, store, &format!("Actions for {title}"));
            menu_click(state, store, label);
        };
        let assert_unchanged = |state: &DashboardState, store: &Option<ProjectStore>, message: &str| {
            assert!(state.status.as_ref().is_some_and(|status| status.error && status.text.contains(message)));
            assert_eq!(store.as_ref().unwrap().list(), initial);
            assert_eq!(std::fs::read(&registry).unwrap(), before);
            for record in &initial {
                assert_eq!(std::fs::read_to_string(library.path().join("recovery").join(&record.id).join("drafts.json")).unwrap(), record.title);
            }
        };
        let blocked = "Close any selected open project before moving it to Trash.";
        let uncertain = "Could not verify an open or selected project path";
        run(&mut state, &mut store, vec![]);

        // Both single-record routes, including the inactive open tab, must
        // report an error and leave every registry byte unchanged.
        for title in ["Active", "Other open tab"] {
            row_action(&mut state, &mut store, title, "Trash");
            assert_unchanged(&state, &store, blocked);
            let tree = run(&mut state, &mut store, vec![]);
            assert!(tree.nodes.iter().any(|(_, node)| {
                node.live() == Some(accesskit::Live::Polite) && node.label().or(node.value()).is_some_and(|text| text.contains(blocked))
            }));
        }
        // Mixed applicable open + closed selection is denied as a whole.
        click(&mut state, &mut store, "Select Closed");
        click(&mut state, &mut store, "Select Other open tab");
        click(&mut state, &mut store, "Trash selected");
        assert_unchanged(&state, &store, blocked);

        #[cfg(unix)]
        {
            let parked = roots.path().join("parked");
            // The previously closed record changes into an alias after its
            // menu is already open, without editing the registry. Recheck at
            // the actual action, not only when the menu was rendered.
            click(&mut state, &mut store, "Actions for Closed");
            std::fs::rename(&initial[2].root, &parked).unwrap();
            std::os::unix::fs::symlink(&initial[1].root, &initial[2].root).unwrap();
            menu_click(&mut state, &mut store, "Trash");
            assert_unchanged(&state, &store, blocked);
            click(&mut state, &mut store, "Select Closed");
            click(&mut state, &mut store, "Select Second closed");
            click(&mut state, &mut store, "Trash selected");
            assert_unchanged(&state, &store, blocked);
            assert_eq!(std::fs::read_to_string(parked.join("main.tex")).unwrap(), "Closed");
            std::fs::remove_file(&initial[2].root).unwrap();
            std::fs::rename(&parked, &initial[2].root).unwrap();

            // An unrelated open tab's path disappears. A spelling-only
            // fallback could miss aliases, so deny either Trash route.
            click(&mut state, &mut store, "Actions for Closed");
            std::fs::rename(&initial[1].root, &parked).unwrap();
            menu_click(&mut state, &mut store, "Trash");
            assert_unchanged(&state, &store, uncertain);
            click(&mut state, &mut store, "Select Closed");
            click(&mut state, &mut store, "Select Second closed");
            click(&mut state, &mut store, "Trash selected");
            assert_unchanged(&state, &store, uncertain);
            assert_eq!(std::fs::read_to_string(parked.join("main.tex")).unwrap(), "Other open tab");
            std::fs::rename(&parked, &initial[1].root).unwrap();
        }

        // Archive/Unarchive still works for an inactive open project.
        row_action(&mut state, &mut store, "Other open tab", "Archive");
        assert!(store.as_ref().unwrap().get(&initial[1].id).unwrap().archived);
        row_action(&mut state, &mut store, "Other open tab", "Unarchive");
        assert_eq!(store.as_ref().unwrap().list(), initial);
        assert_eq!(std::fs::read(&registry).unwrap(), before);

        // A legacy record already marked Trash may be restored even if its
        // project is open. The new guard applies only to setting the flag.
        store.as_mut().unwrap().set_trashed(&initial[1].id, true).unwrap();
        store.as_ref().unwrap().save().unwrap();
        click(&mut state, &mut store, "Trash");
        row_action(&mut state, &mut store, "Other open tab", "Restore");
        assert_eq!(store.as_ref().unwrap().list(), initial);
        assert_eq!(std::fs::read(&registry).unwrap(), before);
        click(&mut state, &mut store, "All projects");

        // With both actual open roots healthy, normal single and bulk Trash
        // of only closed records succeeds without disturbing open projects.
        row_action(&mut state, &mut store, "Closed", "Trash");
        let mut expected = initial.clone();
        expected[2].trashed = true;
        assert_eq!(store.as_ref().unwrap().list(), expected);
        click(&mut state, &mut store, "Select Second closed");
        click(&mut state, &mut store, "Trash selected");
        expected[3].trashed = true;
        assert_eq!(store.as_ref().unwrap().list(), expected);
        drop(store.take());
        assert_eq!(ProjectStore::open(library.path()).unwrap().list(), expected);
        for record in &initial {
            assert_eq!(std::fs::read_to_string(record.root.join("main.tex")).unwrap(), record.title);
            assert_eq!(std::fs::read_to_string(library.path().join("recovery").join(&record.id).join("drafts.json")).unwrap(), record.title);
        }
    }

    #[test]
    fn filtering_clears_hidden_selection() {
        let ctx = crate::fonts::test_context();
        let library = tempfile::tempdir().unwrap();
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let mut store = ProjectStore::open(library.path()).unwrap();
        let a_id = store.upsert(a.path(), Some("Alpha".into())).unwrap().id.clone();
        let b_id = store.upsert(b.path(), Some("Beta".into())).unwrap().id.clone();
        let mut store = Some(store);
        let mut state = DashboardState::default();
        state.selected.extend([a_id.clone(), b_id.clone()]);
        state.search = "Beta".into();
        let mut output = ctx.run_ui(
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))), ..Default::default() },
            |ui| {
                state.show(ui, &mut store, None, OpenRoots::default(), &HashMap::new());
            },
        );
        output.textures_delta.clear();
        assert!(!state.selected.contains(&a_id));
        assert!(state.selected.contains(&b_id));
    }

    #[test]
    fn opening_requires_present_non_trashed_record() {
        assert!(can_open(&record("Available", &[], false, false, false)));
        assert!(can_open(&record("Archived", &[], true, false, false)));
        assert!(!can_open(&record("Missing", &[], false, false, true)));
        assert!(!can_open(&record("Trashed", &[], false, true, false)));
        assert!(!can_open(&record("Both", &[], false, true, true)));
    }

    fn dashboard_frame(
        ctx: &egui::Context,
        state: &mut DashboardState,
        store: &mut Option<ProjectStore>,
        width: f32,
        events: Vec<egui::Event>,
    ) -> (Option<DashboardAction>, accesskit::TreeUpdate) {
        let mut action = None;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0));
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            action = state.show(ui, store, None, OpenRoots::default(), &HashMap::new());
        });
        output.textures_delta.clear();
        (action, output.platform_output.accesskit_update.expect("accesskit tree"))
    }

    fn named_node(tree: &accesskit::TreeUpdate, label: &str) -> accesskit::NodeId {
        tree.nodes
            .iter()
            .find_map(|(id, node)| (node.label() == Some(label)).then_some(*id))
            .unwrap_or_else(|| panic!("missing {label}: {:#?}", tree.nodes))
    }

    fn dashboard_action(id: accesskit::NodeId, action: accesskit::Action) -> egui::Event {
        egui::Event::AccessKitActionRequest(accesskit::ActionRequest { action, target_node: id, target_tree: accesskit::TreeId::ROOT, data: None })
    }

    #[test]
    fn dashboard_recent_uses_persisted_last_opened_not_modified() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        for (name, title) in [("old", "Older"), ("new", "Newer"), ("archive", "Archived"), ("trash", "Trashed"), ("unknown", "Never opened")] {
            let root = roots.path().join(name);
            std::fs::create_dir(&root).unwrap();
            opened.upsert(&root, Some(title.into())).unwrap();
        }
        let mut saved = opened.list().to_vec();
        drop(opened);
        for record in &mut saved {
            match record.title.as_str() {
                "Older" => {
                    record.last_opened_at = 10;
                    record.modified_at = 200;
                }
                "Newer" => {
                    record.last_opened_at = 20;
                    record.modified_at = 100;
                }
                "Archived" => {
                    record.last_opened_at = 30;
                    record.archived = true;
                }
                "Trashed" => {
                    record.last_opened_at = 40;
                    record.trashed = true;
                }
                _ => {
                    record.last_opened_at = 0;
                    record.modified_at = 999;
                }
            }
        }
        std::fs::write(library.path().join("projects.json"), serde_json::to_vec(&saved).unwrap()).unwrap();
        let mut store = Some(ProjectStore::open(library.path()).unwrap());
        let mut state = DashboardState { sort: SortBy::Title, ..Default::default() };
        dashboard_frame(&ctx, &mut state, &mut store, 1000.0, vec![]);
        let (_, tree) = dashboard_frame(&ctx, &mut state, &mut store, 1000.0, vec![]);
        let recent = named_node(&tree, "Recent projects");
        dashboard_frame(&ctx, &mut state, &mut store, 1000.0, vec![dashboard_action(recent, accesskit::Action::Click)]);
        let (_, tree) = dashboard_frame(&ctx, &mut state, &mut store, 1000.0, vec![]);
        assert!(state.section == Section::Recent && state.sort == SortBy::Date);
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == accesskit::Role::Button && node.label() == Some("Last opened")));
        let top = |label| tree.nodes.iter().find_map(|(_, node)| (node.label() == Some(label)).then(|| node.bounds()).flatten()).unwrap().y0;
        assert!(top("Open Newer") < top("Open Older"));
        assert!(!tree.nodes.iter().any(|(_, node)| matches!(node.label(), Some("Open Archived" | "Open Trashed" | "Open Never opened"))));
        assert_eq!(store.as_ref().unwrap().list().iter().find(|r| r.title == "Older").unwrap().last_opened_at, 10);
    }

    #[test]
    fn dashboard_tag_tones_and_duplicate_paths_are_stable() {
        assert_eq!(tag_tone("Research"), tag_tone("research"));
        assert_eq!(tag_tone(" Research "), tag_tone("research"));
        let colors = ["research", "class", "thesis", "draft", "notes"].map(tag_tone);
        assert!(colors.iter().any(|color| *color != colors[0]));
        let alpha = PathBuf::from("alpha/paper");
        let beta = PathBuf::from("beta/paper");
        let peers = vec![alpha.clone(), beta.clone()];
        assert!(distinct_root_path(&alpha, &peers).contains("alpha"));
        assert!(distinct_root_path(&beta, &peers).contains("beta"));
        assert_ne!(distinct_root_path(&alpha, &peers), distinct_root_path(&beta, &peers));
    }

    #[test]
    fn dashboard_duplicate_titles_keyboard_tag_removal_filter_and_archive_are_metadata_only() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let alpha = roots.path().join("alpha/paper");
        let beta = roots.path().join("beta/paper");
        let other = roots.path().join("other");
        let mut opened = ProjectStore::open(library.path()).unwrap();
        for (root, title) in [(&alpha, "Paper"), (&beta, "Paper"), (&other, "Other")] {
            std::fs::create_dir_all(root).unwrap();
            std::fs::write(root.join("main.tex"), format!("unchanged {title}")).unwrap();
            opened.upsert(root, Some(title.into())).unwrap();
        }
        let alpha = alpha.canonicalize().unwrap();
        let beta = beta.canonicalize().unwrap();
        let a_id = opened.list().iter().find(|record| record.root == alpha).unwrap().id.clone();
        let b_id = opened.list().iter().find(|record| record.root == beta).unwrap().id.clone();
        opened.add_tag(&a_id, "Research").unwrap();
        opened.add_tag(&a_id, "Keep").unwrap();
        opened.add_tag(&b_id, "Research").unwrap();
        opened.save().unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        let width = 760.0;
        let a_title = format!("Paper — {}", alpha.display());
        let b_title = format!("Paper — {}", beta.display());
        let frame = |state: &mut DashboardState, store: &mut Option<ProjectStore>, events| dashboard_frame(&ctx, state, store, width, events);
        frame(&mut state, &mut store, vec![]);
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        let a_open = format!("Open {a_title}");
        let b_open = format!("Open {b_title}");
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == accesskit::Role::Link && node.label() == Some(&a_open)));
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == accesskit::Role::Link && node.label() == Some(&b_open)));
        let a_menu = format!("Actions for {a_title}");
        let b_menu = format!("Actions for {b_title}");
        for name in [&a_open, &b_open, &a_menu, &b_menu] {
            let node = &tree.nodes.iter().find(|(_, node)| node.label() == Some(name)).unwrap().1;
            assert!(node.bounds().is_some_and(|rect| rect.x1 <= f64::from(width) + 1.0), "clipped {name}: {node:?}");
        }
        // A real focused Enter on the duplicate's accessible link returns exactly its root.
        frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, &b_open), accesskit::Action::Focus)]);
        let (action, _) = frame(
            &mut state,
            &mut store,
            vec![egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert!(matches!(action, Some(DashboardAction::Open { root }) if root == beta));
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        let (action, _) = frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, &a_menu), accesskit::Action::Click)]);
        assert!(action.is_none());
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        let remove = named_node(&tree, "Remove tag Research");
        let (action, _) = frame(&mut state, &mut store, vec![dashboard_action(remove, accesskit::Action::Click)]);
        assert!(action.is_none());
        assert_eq!(store.as_ref().unwrap().get(&a_id).unwrap().tags, vec!["Keep"]);
        assert_eq!(store.as_ref().unwrap().get(&b_id).unwrap().tags, vec!["Research"]);
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        let select_a = named_node(&tree, &format!("Select {a_title}"));
        frame(&mut state, &mut store, vec![dashboard_action(select_a, accesskit::Action::Click)]);
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        let select_b = named_node(&tree, &format!("Select {b_title}"));
        frame(&mut state, &mut store, vec![dashboard_action(select_b, accesskit::Action::Click)]);
        assert_eq!(state.selected, BTreeSet::from([a_id.clone(), b_id.clone()]));
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, "Research (1)"), accesskit::Action::Click)]);
        assert_eq!(state.tag.as_deref(), Some("Research"));
        assert_eq!(state.selected, BTreeSet::from([b_id.clone()]));
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, "Clear tag filter"), accesskit::Action::Click)]);
        assert!(state.tag.is_none());
        assert_eq!(state.selected, BTreeSet::from([b_id.clone()]));
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, &format!("Select {a_title}")), accesskit::Action::Click)]);
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, "Archive selected"), accesskit::Action::Click)]);
        assert!(state.selected.is_empty());
        drop(store.take());
        let persisted = ProjectStore::open(library.path()).unwrap();
        assert!(persisted.get(&a_id).unwrap().archived && persisted.get(&b_id).unwrap().archived);
        assert_eq!(persisted.get(&a_id).unwrap().tags, vec!["Keep"]);
        for root in [&alpha, &beta] {
            assert_eq!(std::fs::read_to_string(root.join("main.tex")).unwrap(), "unchanged Paper");
        }
        assert_eq!(std::fs::read_to_string(other.join("main.tex")).unwrap(), "unchanged Other");
    }

    #[test]
    fn dashboard_bulk_remove_accesskit_filters_confirms_mixed_flags_and_keeps_files() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        for (name, title, archived, trashed, tag) in [
            ("alpha", "Paper", false, false, "Research"),
            ("beta", "Paper", true, false, "Research"),
            ("hidden", "Hidden", false, false, "Other"),
            ("bin", "Trashed", false, true, "Trash tag"),
            ("both", "Both", true, true, "Trash tag"),
        ] {
            let root = roots.path().join(name);
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("main.tex"), name).unwrap();
            let id = opened.upsert(&root, Some(title.into())).unwrap().id.clone();
            opened.set_archived(&id, archived).unwrap();
            opened.set_trashed(&id, trashed).unwrap();
            opened.add_tag(&id, tag).unwrap();
            // A synthetic draft next to the private registry is deliberately
            // independent of removal; it must survive byte-for-byte.
            let recovery = library.path().join("recovery").join(&id);
            std::fs::create_dir_all(&recovery).unwrap();
            std::fs::write(recovery.join("drafts.json"), name).unwrap();
        }
        opened.save().unwrap();
        let initial = opened.list().to_vec();
        let before = std::fs::read(library.path().join("projects.json")).unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        let frame = |state: &mut DashboardState, store: &mut Option<ProjectStore>, events| dashboard_frame(&ctx, state, store, 900.0, events);
        let click = |state: &mut DashboardState, store: &mut Option<ProjectStore>, name: &str| {
            let (_, tree) = frame(state, store, vec![]);
            frame(state, store, vec![dashboard_action(named_node(&tree, name), accesskit::Action::Click)]);
        };
        frame(&mut state, &mut store, vec![]);
        let select_a = format!("Select Paper — {}", initial[0].root.display());
        let select_b = format!("Select Paper — {}", initial[1].root.display());
        click(&mut state, &mut store, &select_a);
        click(&mut state, &mut store, &select_b);
        click(&mut state, &mut store, "Select Hidden");
        assert_eq!(state.selected.len(), 3);
        click(&mut state, &mut store, "Research (2)");
        let selected = BTreeSet::from([initial[0].id.clone(), initial[1].id.clone()]);
        assert_eq!(state.selected, selected);
        click(&mut state, &mut store, "Remove selected from list…");
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        assert_eq!(state.confirm_remove.as_ref().unwrap().records.len(), 2);
        assert!(tree.nodes.iter().any(|(_, node)| node.label().or(node.value()).is_some_and(|text| text.contains("Remove 2 selected project(s)"))));
        for record in &initial[..2] {
            assert!(tree.nodes.iter().any(|(_, node)| node.label().or(node.value()).is_some_and(|text| text.contains(&record.id))));
        }
        click(&mut state, &mut store, "Cancel");
        assert!(state.confirm_remove.is_none());
        assert_eq!(state.selected, selected);
        assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), before);

        // The template screen has no visible projects and may not preserve
        // a hidden selection for a later bulk action.
        click(&mut state, &mut store, "Templates");
        assert!(state.selected.is_empty());
        click(&mut state, &mut store, "All projects");
        click(&mut state, &mut store, "Research (2)");
        click(&mut state, &mut store, "Select all projects");
        assert_eq!(state.selected, selected);
        // Real text input changing the project search cancels the plan and
        // prunes all targets no longer visible under the tag + search.
        click(&mut state, &mut store, "Remove selected from list…");
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, "Search projects"), accesskit::Action::Focus)]);
        frame(&mut state, &mut store, vec![egui::Event::Text("Hidden".into())]);
        assert_eq!(state.search, "Hidden");
        assert!(state.confirm_remove.is_none() && state.selected.is_empty());
        assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), before);
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        frame(&mut state, &mut store, vec![dashboard_action(named_node(&tree, "Search projects"), accesskit::Action::Focus)]);
        frame(
            &mut state,
            &mut store,
            vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert!(state.search.is_empty());
        click(&mut state, &mut store, "Select all projects");
        assert_eq!(state.selected, selected);
        // Navigation during confirmation must never remove now-hidden rows.
        click(&mut state, &mut store, "Remove selected from list…");
        click(&mut state, &mut store, "Other (1)");
        assert!(state.confirm_remove.is_none());
        assert!(state.selected.is_empty());
        assert_eq!(store.as_ref().unwrap().list(), initial);
        assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), before);
        click(&mut state, &mut store, "Research (2)");
        click(&mut state, &mut store, "Select all projects");
        assert_eq!(state.selected, selected);
        click(&mut state, &mut store, "Remove selected from list…");
        click(&mut state, &mut store, "Remove selected from list");
        assert!(state.selected.is_empty());
        assert_eq!(store.as_ref().unwrap().list(), &initial[2..]);

        // Trash offers metadata removal too, including a row with both flags;
        // the non-trash record cannot be hidden-selected into this operation.
        click(&mut state, &mut store, "Trash");
        click(&mut state, &mut store, "Select all projects");
        assert_eq!(state.selected, BTreeSet::from([initial[3].id.clone(), initial[4].id.clone()]));
        click(&mut state, &mut store, "Remove selected from list…");
        click(&mut state, &mut store, "Remove selected from list");
        assert!(state.selected.is_empty());
        drop(store.take());
        assert_eq!(ProjectStore::open(library.path()).unwrap().list(), &initial[2..3]);
        for record in &initial {
            let name = record.root.file_name().unwrap().to_str().unwrap();
            assert_eq!(std::fs::read_to_string(record.root.join("main.tex")).unwrap(), name);
            assert_eq!(std::fs::read_to_string(library.path().join("recovery").join(&record.id).join("drafts.json")).unwrap(), name);
        }
    }

    #[test]
    fn dashboard_remove_accesskit_guards_open_tabs_and_changed_preview() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        for title in ["Active", "Other open tab", "Closed"] {
            let root = roots.path().join(title);
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("main.tex"), title).unwrap();
            opened.upsert(&root, Some(title.into())).unwrap();
        }
        opened.save().unwrap();
        let initial = opened.list().to_vec();
        let before = std::fs::read(library.path().join("projects.json")).unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        let tabs = [initial[1].root.as_path()];
        let open = OpenRoots { active: Some(&initial[0].root), tabs: &tabs };
        let run = |state: &mut DashboardState, store: &mut Option<ProjectStore>, roots: OpenRoots<'_>, events| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 800.0));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                state.show(ui, store, None, roots, &HashMap::new());
            });
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let click = |state: &mut DashboardState, store: &mut Option<ProjectStore>, roots, name: &str| {
            let tree = run(state, store, roots, vec![]);
            run(state, store, roots, vec![dashboard_action(named_node(&tree, name), accesskit::Action::Click)]);
        };
        run(&mut state, &mut store, open, vec![]);
        click(&mut state, &mut store, open, "Select Closed");
        click(&mut state, &mut store, open, "Select Other open tab");
        click(&mut state, &mut store, open, "Remove selected from list…");
        let tree = run(&mut state, &mut store, open, vec![]);
        assert!(tree.nodes.iter().any(|(_, node)| node.live() == Some(accesskit::Live::Polite)
            && node.label().or(node.value()).is_some_and(|text| text.contains("Close any selected open project"))));
        assert!(state.confirm_remove.is_none());
        assert_eq!(state.selected.len(), 2);
        assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), before);
        click(&mut state, &mut store, open, "Select Other open tab");
        click(&mut state, &mut store, open, "Select Active");
        click(&mut state, &mut store, open, "Remove selected from list…");
        assert!(state.status.as_ref().is_some_and(|status| status.error && status.text.contains("Close any selected open project")));
        assert!(state.confirm_remove.is_none());
        assert_eq!(store.as_ref().unwrap().list(), initial);

        // The existing individual row action uses the same open-tab guard.
        click(&mut state, &mut store, open, "Actions for Other open tab");
        click(&mut state, &mut store, open, "Remove from list…");
        assert!(state.confirm_remove.is_none());
        assert!(state.status.as_ref().is_some_and(|status| status.error && status.text.contains("Close any selected open project")));
        click(&mut state, &mut store, open, "Select Active");
        assert_eq!(state.selected, BTreeSet::from([initial[2].id.clone()]));
        click(&mut state, &mut store, open, "Remove selected from list…");
        assert!(state.confirm_remove.is_some());
        store.as_mut().unwrap().rename_title(&initial[2].id, "Changed title").unwrap();
        store.as_ref().unwrap().save().unwrap();
        let changed = std::fs::read(library.path().join("projects.json")).unwrap();
        click(&mut state, &mut store, open, "Remove selected from list");
        assert!(state.confirm_remove.is_none());
        assert!(state.status.as_ref().is_some_and(|status| status.error));
        assert_eq!(state.selected, BTreeSet::from([initial[2].id.clone()]));
        assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), changed);

        // A target that becomes open after preview is rejected at confirm,
        // independently of the already checked initial open-tab guard.
        click(&mut state, &mut store, open, "Remove selected from list…");
        let newly_open = [initial[1].root.as_path(), initial[2].root.as_path()];
        let current_open = OpenRoots { active: Some(&initial[0].root), tabs: &newly_open };
        click(&mut state, &mut store, current_open, "Remove selected from list");
        assert!(state.confirm_remove.is_none());
        assert!(state.status.as_ref().is_some_and(|status| status.error && status.text.contains("Close any selected open project")));
        assert_eq!(store.as_ref().unwrap().list().len(), 3);
        assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), changed);
        #[cfg(unix)]
        {
            // A previously canonical, explicitly previewed closed root
            // can become an alias of an open root without changing any
            // registry metadata. Confirm must still reject the whole plan.
            let parked = roots.path().join("parked");
            click(&mut state, &mut store, open, "Remove selected from list…");
            assert!(state.confirm_remove.is_some());
            std::fs::rename(&initial[2].root, &parked).unwrap();
            std::os::unix::fs::symlink(&initial[0].root, &initial[2].root).unwrap();
            click(&mut state, &mut store, open, "Remove selected from list");
            assert!(state.confirm_remove.is_none());
            assert!(state.status.as_ref().is_some_and(|status| status.error && status.text.contains("Close any selected open project")));
            assert_eq!(state.selected, BTreeSet::from([initial[2].id.clone()]));
            assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), changed);
            std::fs::remove_file(&initial[2].root).unwrap();
            std::fs::rename(&parked, &initial[2].root).unwrap();

            // An unrelated vanished open root makes alias checking
            // uncertain; it does not authorize fallback to spelling-only.
            click(&mut state, &mut store, open, "Remove selected from list…");
            assert!(state.confirm_remove.is_some());
            std::fs::rename(&initial[0].root, &parked).unwrap();
            click(&mut state, &mut store, open, "Remove selected from list");
            assert!(state.confirm_remove.is_none());
            assert!(
                state.status.as_ref().is_some_and(|status| status.error && status.text.contains("Could not verify an open or selected project path"))
            );
            assert_eq!(state.selected, BTreeSet::from([initial[2].id.clone()]));
            assert_eq!(store.as_ref().unwrap().list().len(), 3);
            assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), changed);
            std::fs::rename(&parked, &initial[0].root).unwrap();
        }
        for record in &initial {
            assert_eq!(std::fs::read_to_string(record.root.join("main.tex")).unwrap(), record.title);
        }
    }

    #[test]
    fn dashboard_remove_accesskit_prepublication_failure_and_uncertain_keeps_exact_selection() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        for title in ["Remove", "Keep"] {
            let root = roots.path().join(title);
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("main.tex"), title).unwrap();
            opened.upsert(&root, Some(title.into())).unwrap();
        }
        opened.save().unwrap();
        let initial = opened.list().to_vec();
        for record in &initial {
            let recovery = library.path().join("recovery").join(&record.id);
            std::fs::create_dir_all(&recovery).unwrap();
            std::fs::write(recovery.join("drafts.json"), &record.title).unwrap();
        }
        let registry = library.path().join("projects.json");
        let bytes = std::fs::read(&registry).unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        let frame = |state: &mut DashboardState, store: &mut Option<ProjectStore>, events| dashboard_frame(&ctx, state, store, 900.0, events);
        let click = |state: &mut DashboardState, store: &mut Option<ProjectStore>, name: &str| {
            let (_, tree) = frame(state, store, vec![]);
            frame(state, store, vec![dashboard_action(named_node(&tree, name), accesskit::Action::Click)]);
        };
        frame(&mut state, &mut store, vec![]);
        click(&mut state, &mut store, "Select all projects");
        click(&mut state, &mut store, "Remove selected from list…");
        let old = library.path().join("old-registry.json");
        std::fs::rename(&registry, &old).unwrap();
        std::fs::create_dir(&registry).unwrap();
        let sentinel = registry.join("keep");
        std::fs::write(&sentinel, b"untouched").unwrap();
        click(&mut state, &mut store, "Remove selected from list");
        assert!(state.confirm_remove.is_none());
        assert!(state.status.as_ref().is_some_and(|status| status.error));
        assert_eq!(state.selected, BTreeSet::from([initial[0].id.clone(), initial[1].id.clone()]));
        assert_eq!(store.as_ref().unwrap().list(), initial);
        assert_eq!(std::fs::read(&old).unwrap(), bytes);
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"untouched");
        std::fs::remove_file(sentinel).unwrap();
        std::fs::remove_dir(&registry).unwrap();
        std::fs::rename(&old, &registry).unwrap();

        // Individual removal with another unrelated selected row. Inject only
        // the UI's returned sync uncertainty *after* real candidate publish;
        // engine tests separately inject both directory open and sync faults.
        click(&mut state, &mut store, "Select Remove");
        assert_eq!(state.selected, BTreeSet::from([initial[1].id.clone()]));
        click(&mut state, &mut store, "Actions for Remove");
        click(&mut state, &mut store, "Remove from list…");
        state.simulate_remove_sync_error = true;
        click(&mut state, &mut store, "Remove from list");
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        assert!(state.status.as_ref().is_some_and(|status| status.error && status.text.contains("do not repeat the old removal")));
        assert!(tree.nodes.iter().any(|(_, node)| node.live() == Some(accesskit::Live::Polite)
            && node.label().or(node.value()).is_some_and(|text| text.contains("registry durability could not be verified"))));
        assert!(state.confirm_remove.is_none());
        assert_eq!(state.selected, BTreeSet::from([initial[1].id.clone()]));
        assert_eq!(store.as_ref().unwrap().list(), &initial[1..]);
        drop(store.take());
        assert_eq!(ProjectStore::open(library.path()).unwrap().list(), &initial[1..]);
        for record in &initial {
            assert_eq!(std::fs::read_to_string(record.root.join("main.tex")).unwrap(), record.title);
            assert_eq!(std::fs::read_to_string(library.path().join("recovery").join(&record.id).join("drafts.json")).unwrap(), record.title);
        }
    }

    #[test]
    fn dashboard_bulk_remove_compact_vi_accesskit_footer_keeps_confirm_cancel_reachable() {
        assert!(crate::i18n::set_language("vi"));
        for scale in [1.25, 1.5] {
            let ctx = crate::fonts::test_context();
            ctx.enable_accesskit();
            let library = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let mut opened = ProjectStore::open(library.path()).unwrap();
            // Enough long titled/path records to exercise a page of exact
            // identities, with the confirmation footer outside that scroller.
            for index in 0..10 {
                let root = roots.path().join(format!("{index}-{}", "thu-muc-dai-".repeat(10)));
                std::fs::create_dir(&root).unwrap();
                std::fs::write(root.join("main.tex"), "unchanged").unwrap();
                opened.upsert(&root, Some(format!("{index} — {}", "Tên dự án dài ".repeat(12)))).unwrap();
            }
            opened.save().unwrap();
            let initial = opened.list().to_vec();
            let bytes = std::fs::read(library.path().join("projects.json")).unwrap();
            let mut store = Some(opened);
            let mut state = DashboardState::default();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
            let frame = |state: &mut DashboardState, store: &mut Option<ProjectStore>, events| {
                let mut input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
                input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(scale);
                let mut output = ctx.run_ui(input, |ui| {
                    state.show(ui, store, None, OpenRoots::default(), &HashMap::new());
                });
                output.textures_delta.clear();
                output.platform_output.accesskit_update.unwrap()
            };
            let click = |tree: &accesskit::TreeUpdate, role, label: &str| {
                let (id, node) = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| node.role() == role && node.label() == Some(label) && !node.is_disabled())
                    .unwrap_or_else(|| panic!("no enabled compact control {label:?} at {scale}"));
                let bounds = node.bounds().unwrap();
                assert!(
                    bounds.x0 >= 0.0
                        && bounds.y0 >= 0.0
                        && bounds.x1 <= 900.0
                        && bounds.y1 <= 600.0
                        && bounds.x1 > bounds.x0
                        && bounds.y1 > bounds.y0,
                    "clipped {label:?} at VI {scale}: {bounds:?}"
                );
                vec![dashboard_action(*id, accesskit::Action::Click)]
            };
            frame(&mut state, &mut store, vec![]);
            let tree = frame(&mut state, &mut store, vec![]);
            assert!((ctx.pixels_per_point() - scale).abs() < 0.001);
            frame(&mut state, &mut store, click(&tree, accesskit::Role::CheckBox, crate::i18n::t("Select all projects")));
            for publish in [false, true] {
                let tree = frame(&mut state, &mut store, vec![]);
                frame(&mut state, &mut store, click(&tree, accesskit::Role::Button, crate::i18n::t("Remove selected from list…")));
                frame(&mut state, &mut store, vec![]);
                let tree = frame(&mut state, &mut store, vec![]);
                assert_eq!(state.confirm_remove.as_ref().unwrap().records.len(), 10);
                let _ = click(&tree, accesskit::Role::Button, crate::i18n::t("Cancel"));
                let _ = click(&tree, accesskit::Role::Button, crate::i18n::t("Remove selected from list"));
                frame(&mut state, &mut store, click(&tree, accesskit::Role::Button, crate::i18n::t("Next")));
                let tree = frame(&mut state, &mut store, vec![]);
                assert_eq!(state.confirm_remove.as_ref().unwrap().page, 1);
                let cancel = click(&tree, accesskit::Role::Button, crate::i18n::t("Cancel"));
                let confirm = click(&tree, accesskit::Role::Button, crate::i18n::t("Remove selected from list"));
                frame(&mut state, &mut store, if publish { confirm } else { cancel });
                assert!(state.confirm_remove.is_none());
                if !publish {
                    assert_eq!(state.selected.len(), 10);
                    assert_eq!(std::fs::read(library.path().join("projects.json")).unwrap(), bytes);
                }
            }
            assert!(state.selected.is_empty());
            drop(store.take());
            assert!(ProjectStore::open(library.path()).unwrap().list().is_empty());
            for record in &initial {
                assert_eq!(std::fs::read_to_string(record.root.join("main.tex")).unwrap(), "unchanged");
            }
        }
        assert!(crate::i18n::set_language("en"));
    }

    #[test]
    fn dashboard_remove_tag_save_failure_rolls_back_and_malformed_metadata_is_not_normalized() {
        let library = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        let id = opened.upsert(root.path(), Some("Paper".into())).unwrap().id.clone();
        let original = vec!["Research".to_owned(), "KEEP".to_owned()];
        opened.set_tags(&id, original.clone()).unwrap();
        opened.save().unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        let registry = library.path().join("projects.json");
        let backup = library.path().join("original.json");
        std::fs::rename(&registry, &backup).unwrap();
        std::fs::create_dir(&registry).unwrap(); // force atomic rename failure, no real user's files
        state.remove_tag(&mut store, &id, "Research");
        assert!(state.status.as_ref().unwrap().error);
        assert_eq!(store.as_ref().unwrap().get(&id).unwrap().tags, original);
        std::fs::remove_dir(&registry).unwrap();
        std::fs::rename(&backup, &registry).unwrap();
        store.as_mut().unwrap().rename_title(&id, "Renamed").unwrap();
        store.as_ref().unwrap().save().unwrap();
        drop(store.take());
        let reopened = ProjectStore::open(library.path()).unwrap();
        assert_eq!(reopened.get(&id).unwrap().tags, original);
        let mut malformed = reopened.list().to_vec();
        drop(reopened);
        malformed[0].tags = vec!["Research".into(), "  Keep ".into(), "keep".into()];
        let bytes = serde_json::to_vec(&malformed).unwrap();
        std::fs::write(&registry, &bytes).unwrap();
        let mut store = Some(ProjectStore::open(library.path()).unwrap());
        state.remove_tag(&mut store, &id, "Research");
        assert!(state.status.as_ref().unwrap().error);
        assert_eq!(store.as_ref().unwrap().get(&id).unwrap().tags, malformed[0].tags);
        assert_eq!(std::fs::read(&registry).unwrap(), bytes);
    }

    #[test]
    fn dashboard_many_tags_menu_scrolls_without_hiding_row_actions() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let library = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let long_a = roots.path().join("a-very-long-distinguishing-parent-title/paper");
        let long_b = roots.path().join("another-very-long-distinguishing-parent-title/paper");
        let mut opened = ProjectStore::open(library.path()).unwrap();
        for root in [&long_a, &long_b] {
            std::fs::create_dir_all(root).unwrap();
            opened.upsert(root, Some("Paper".into())).unwrap();
        }
        let long_a = long_a.canonicalize().unwrap();
        let id = opened.list().iter().find(|record| record.root == long_a).unwrap().id.clone();
        for i in 0..12 {
            opened.add_tag(&id, format!("Topic {i:02}")).unwrap();
        }
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        let width = 640.0;
        let frame = |state: &mut DashboardState, store: &mut Option<ProjectStore>, events| dashboard_frame(&ctx, state, store, width, events);
        frame(&mut state, &mut store, vec![]);
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        let label = format!("Actions for Paper — {}", long_a.display());
        let node = tree.nodes.iter().find(|(_, node)| node.label() == Some(&label)).unwrap();
        assert!(
            node.1.bounds().is_some_and(|rect| rect.x1 <= f64::from(width) + 1.0),
            "actions bounds {:?}, width {width}; viewport {:?}; named nodes {:?}",
            node.1.bounds(),
            ctx.content_rect(),
            tree.nodes.iter().filter_map(|(_, node)| node.label().map(|label| (label, node.bounds()))).collect::<Vec<_>>(),
        );
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("10 more tags")));
        frame(&mut state, &mut store, vec![dashboard_action(node.0, accesskit::Action::Click)]);
        let (_, tree) = frame(&mut state, &mut store, vec![]);
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Archive") && node.role() == accesskit::Role::MenuItem));
        let first = tree.nodes.iter().find(|(_, node)| node.label() == Some("Remove tag Topic 00")).unwrap().1.bounds().unwrap();
        let point = egui::pos2(((first.x0 + first.x1) / 2.0) as f32, ((first.y0 + first.y1) / 2.0) as f32);
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -600.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        };
        let mut visible_last = None;
        let mut last_bounds = None;
        for _ in 0..8 {
            let (_, tree) = frame(&mut state, &mut store, vec![egui::Event::PointerMoved(point), wheel.clone()]);
            if let Some((id, node)) = tree.nodes.iter().find(|(_, node)| node.label() == Some("Remove tag Topic 11")) {
                last_bounds = node.bounds();
                if last_bounds.is_some_and(|rect| {
                    let center = (rect.y0 + rect.y1) / 2.0;
                    rect.y1 > rect.y0 && center >= first.y0 - 2.0 && center <= first.y0 + f64::from(5.0 * theme::size::ROW) + 6.0
                }) {
                    visible_last = Some(*id);
                    break;
                }
            }
        }
        let last = visible_last.unwrap_or_else(|| panic!("last tag remained clipped: {last_bounds:?}, viewport starts at {}", first.y0));
        frame(&mut state, &mut store, vec![dashboard_action(last, accesskit::Action::Click)]);
        assert_eq!(store.as_ref().unwrap().get(&id).unwrap().tags.len(), 11);
        assert!(!store.as_ref().unwrap().get(&id).unwrap().tags.iter().any(|tag| tag == "Topic 11"));
    }

    #[test]
    fn dashboard_missing_project_offers_existing_locate_and_preserves_files() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let parent = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        let old = parent.path().join("old");
        let moved = parent.path().join("moved");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("main.tex"), "source").unwrap();
        let mut opened = ProjectStore::open(library.path()).unwrap();
        let id = opened.upsert(&old, Some("Missing paper".into())).unwrap().id.clone();
        std::fs::rename(&old, &moved).unwrap();
        assert_eq!(opened.refresh_missing(), 1);
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        dashboard_frame(&ctx, &mut state, &mut store, 760.0, vec![]);
        let (_, tree) = dashboard_frame(&ctx, &mut state, &mut store, 760.0, vec![]);
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Locate…") && node.role() == accesskit::Role::Button));
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Open Missing paper") && node.is_disabled()));
        // Native picker itself is not invoked by a headless test. The existing relocate operation
        // only repoints registry metadata to the chosen folder, preserving the source.
        store.as_mut().unwrap().relocate(&id, &moved).unwrap();
        store.as_mut().unwrap().save().unwrap();
        dashboard_frame(&ctx, &mut state, &mut store, 760.0, vec![]);
        let (_, tree) = dashboard_frame(&ctx, &mut state, &mut store, 760.0, vec![]);
        assert!(!tree.nodes.iter().any(|(_, node)| node.label() == Some("Locate…")));
        assert!(tree.nodes.iter().any(|(_, node)| node.label() == Some("Open Missing paper") && !node.is_disabled()));
        assert_eq!(store.as_ref().unwrap().list()[0].root, moved.canonicalize().unwrap());
        assert_eq!(std::fs::read_to_string(moved.join("main.tex")).unwrap(), "source");
    }

    #[test]
    fn template_search_matches_labels_descriptions_and_engine() {
        assert!(template_matches(TemplateKind::TypstNote, "typst"));
        assert!(template_matches(TemplateKind::Article, "LaTeX"));
        assert!(template_matches(TemplateKind::Letter, "signature"));
        assert!(template_matches(TemplateKind::Book, "  "));
        assert!(!template_matches(TemplateKind::TypstLetter, "beamer"));
        // A stray letter is not the engine word ("LaTeX article" itself contains an x).
        assert!(!template_matches(TemplateKind::Article, "q"));
        assert!(!template_matches(TemplateKind::TypstNote, "z"));
    }

    #[test]
    fn sections_tags_and_search_filter_records() {
        let paper = record("Paper", &["Thesis"], false, false, false);
        let old = record("Old", &[], true, false, false);
        let gone = record("Gone", &[], false, false, true);
        let bin = record("Bin", &[], false, true, false);

        assert!(record_matches(&paper, Section::All, None, ""));
        assert!(record_matches(&paper, Section::Workspace, None, ""));
        assert!(record_matches(&old, Section::All, None, ""));
        assert!(record_matches(&old, Section::Archive, None, ""));
        assert!(!record_matches(&old, Section::Workspace, None, ""));
        assert!(!record_matches(&gone, Section::Workspace, None, ""));
        assert!(record_matches(&gone, Section::All, None, ""));
        assert!(record_matches(&bin, Section::Trash, None, ""));
        assert!(!record_matches(&bin, Section::All, None, ""));

        assert!(record_matches(&paper, Section::All, Some("thesis"), ""));
        assert!(!record_matches(&paper, Section::All, Some("draft"), ""));
        assert!(record_matches(&paper, Section::All, None, "thesis"));
        assert!(record_matches(&paper, Section::All, None, "projects/paper"));
        assert!(!record_matches(&paper, Section::All, None, "nothing"));
    }

    #[test]
    fn dashboard_without_a_store_shows_an_error() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        let mut state = DashboardState::default();
        let mut store: Option<ProjectStore> = None;
        let mut run = || {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                state.show(ui, &mut store, None, OpenRoots::default(), &HashMap::new());
            });
            output.textures_delta.clear();
            output.platform_output.accesskit_update
        };
        run();
        let tree = run().expect("accesskit tree");
        let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label().or(node.value())).collect();
        assert!(labels.iter().any(|label| label.contains("project library is unavailable")));
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == accesskit::Role::Button && node.label() == Some("New project")));
    }

    #[test]
    fn table_has_no_owner_column_and_sorts_by_header() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        let library = tempfile::tempdir().unwrap();
        let (zeta, alpha) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut opened = ProjectStore::open(library.path()).unwrap();
        opened.upsert(zeta.path(), Some("Zeta".into())).unwrap();
        opened.upsert(alpha.path(), Some("Alpha".into())).unwrap();
        let mut store = Some(opened);
        let mut state = DashboardState::default();
        let mut run = |state: &mut DashboardState, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
                state.show(ui, &mut store, None, OpenRoots::default(), &HashMap::new());
            });
            output.textures_delta.clear();
            output.platform_output.accesskit_update.expect("accesskit tree")
        };
        run(&mut state, vec![]);
        let tree = run(&mut state, vec![]);
        assert!(!tree.nodes.iter().any(|(_, node)| node.label().or(node.value()) == Some("Owner")));
        let title = tree
            .nodes
            .iter()
            .find_map(|(id, node)| (node.role() == accesskit::Role::Button && node.label() == Some("Title")).then_some(*id))
            .unwrap();
        let click = egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_node: title,
            target_tree: accesskit::TreeId::ROOT,
            data: None,
        });
        run(&mut state, vec![click]);
        assert!(state.sort == SortBy::Title);
    }

    #[test]
    fn empty_state_buttons_sit_under_the_heading_centre() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        let mut state = DashboardState::default();
        let mut store: Option<ProjectStore> = None;
        let mut run = || {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                state.show(ui, &mut store, None, OpenRoots::default(), &HashMap::new());
            });
            output.textures_delta.clear();
            output.platform_output.accesskit_update
        };
        run();
        run();
        let tree = run().expect("accesskit tree");
        let bounds = |label: &str| {
            tree.nodes.iter().filter(|(_, node)| node.label().or(node.value()) == Some(label)).filter_map(|(_, node)| node.bounds()).next_back()
        };
        let heading = bounds("No projects yet").expect("heading");
        let import = bounds("Import project…").expect("import button");
        // The empty-state "New project" is the one on the same row as Import.
        let new = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("New project"))
            .filter_map(|(_, node)| node.bounds())
            .find(|rect| (rect.y0 - import.y0).abs() < 2.0)
            .expect("empty-state new project button");
        let pair = (new.x0 + import.x1) / 2.0;
        let middle = (heading.x0 + heading.x1) / 2.0;
        assert!((pair - middle).abs() < 4.0, "buttons centred at {pair}, heading at {middle}");
    }
}
