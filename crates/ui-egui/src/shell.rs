//! The window frame around the panes: top bar, rail, side panel, status bar, palette and toasts.

use super::*;
use crate::tree::TreeAction;

/// Whether the user resized a panel this frame by pointer or by the AccessKit handle.
pub(crate) fn splitter_moved(ui: &Ui, salt: &str) -> bool {
    let handle = ui.scope_id().with_salt(egui::IdSalt::new(salt)).with("__resize");
    ui.ctx().read_response(handle).is_some_and(|response| response.drag_stopped())
        || ui.input(|input| {
            [egui::accesskit::Action::Increment, egui::accesskit::Action::Decrement, egui::accesskit::Action::SetValue]
                .iter()
                .any(|action| input.has_accesskit_action_request(handle, *action))
        })
}

impl PhoTypesetApp {
    /// Project tabs appear below the menu bar when more than one project is open; single-project
    /// windows keep the compact layout.
    pub(crate) fn show_project_tabs(&mut self, ui: &mut Ui) {
        if self.open_projects.len() < 2 {
            return;
        }
        let active_root = self.session.project().map(|project| project.root().to_path_buf());
        let active_dirty = self.any_dirty();
        let projects = self.open_projects.clone();
        let labels: Vec<String> = projects.iter().map(|project| self.project_tab_label(&project.root)).collect();
        let mut switch = None;
        let mut close = None;
        egui::Panel::top("pho-typeset-projects").exact_size(theme::size::TAB_BAR).show_separator_line(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(theme::size::PAD);
                let full_width = ui.available_width();
                ui.allocate_ui_with_layout(vec2(full_width, theme::size::TAB_BAR), Layout::left_to_right(Align::Center), |ui| {
                    ScrollArea::horizontal().id_salt("project-tabs").max_height(theme::size::TAB_BAR).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (index, project) in projects.iter().enumerate() {
                                let selected = active_root.as_ref() == Some(&project.root);
                                let close_label = i18n::tf("Close project {project}", &[("project", &labels[index])]);
                                let response = widgets::editor_tab(ui, &labels[index], selected && active_dirty, selected, &close_label);
                                if response.tab.clicked() {
                                    switch = Some(index);
                                }
                                if response.close.clicked() {
                                    close = Some(index);
                                }
                            }
                        });
                    });
                });
            });
        });
        if let Some(index) = switch
            && let Some(project) = projects.get(index)
        {
            self.request_release(ui.ctx(), Release::Open { root: project.root.clone(), main: Some(project.main.clone()) });
        }
        if let Some(index) = close {
            self.close_project_tab(ui.ctx(), index);
        }
    }

    pub(crate) fn show_top_bar(&mut self, ui: &mut Ui) {
        // No rule under the bar: a hairline the width of the window read as a stripe across the
        // background; the bar's colour already sets it apart from the panes below.
        egui::Panel::top("pho-typeset-top").exact_size(theme::size::TOP_BAR).show_separator_line(false).show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                components::brand_mark(ui);
                ui.add_space(theme::spacing::XS);
                components::grouped_root_menu(
                    ui,
                    i18n::t("File"),
                    "editor-file",
                    &[
                        ("Restore unsaved changes…", None),
                        ("New file in project root…", None),
                        ("New project", None),
                        ("Open", None),
                        ("Import", None),
                        ("Export", None),
                        ("Save", Some("S")),
                        ("Save all", Some("Shift+S")),
                        ("File on disk", None),
                        ("Project tools", None),
                        ("Word count", None),
                        #[cfg(not(windows))]
                        ("Compile with retex (experimental)", None),
                        ("Dashboard", None),
                        ("Quit", None),
                    ],
                    |ui| {
                        if components::menu_item(ui, i18n::t("Restore unsaved changes…"), self.session.pending_recovery_count() > 0).clicked() {
                            self.confirm(ui.ctx(), Confirmation::RecoverDrafts);
                            ui.close();
                        }
                        if components::menu_item(ui, i18n::t("New file in project root…"), self.session.project().is_some()).clicked() {
                            self.apply_tree_action(ui.ctx(), TreeAction::NewFileIn(String::new()));
                            ui.close();
                        }
                        components::grouped_submenu(
                            ui,
                            "new-project",
                            i18n::t("New project"),
                            &[("New LaTeX project…", None), ("New Typst project…", None), ("New from template…", None)],
                            false,
                            |ui| {
                                if components::menu_item(ui, i18n::t("New LaTeX project…"), true).clicked() {
                                    self.show_new_project_dialog(ui.ctx(), TemplateKind::Article);
                                    ui.close();
                                }
                                if components::menu_item(ui, i18n::t("New Typst project…"), true).clicked() {
                                    self.show_new_project_dialog(ui.ctx(), TemplateKind::TypstNote);
                                    ui.close();
                                }
                                self.command_menu_item(ui, palette::Command::NewFromTemplate);
                            },
                        );
                        components::grouped_submenu(
                            ui,
                            "open",
                            i18n::t("Open"),
                            &[("Open project…", Some("O")), ("Open file…", None), ("Open sample", None)],
                            false,
                            |ui| {
                                self.command_menu_item(ui, palette::Command::OpenProject);
                                if components::menu_item(ui, i18n::t("Open file…"), true).clicked() {
                                    self.show_file_dialog(ui.ctx());
                                    ui.close();
                                }
                                if components::menu_item(ui, i18n::t("Open sample"), true).clicked() {
                                    self.show_sample(ui.ctx());
                                    ui.close();
                                }
                            },
                        );
                        components::grouped_submenu(
                            ui,
                            "import",
                            i18n::t("Import"),
                            &[("Import project from ZIP…", None), ("Import file…", None)],
                            false,
                            |ui| {
                                if components::menu_item(ui, i18n::t("Import project from ZIP…"), true).clicked() {
                                    self.import_zip_project(ui.ctx());
                                    ui.close();
                                }
                                if components::menu_item(ui, i18n::t("Import file…"), self.session.project().is_some()).clicked() {
                                    self.show_import_dialog(ui.ctx());
                                    ui.close();
                                }
                            },
                        );
                        components::grouped_submenu(
                            ui,
                            "export",
                            i18n::t("Export"),
                            &[("Export PDF…", None), ("Download source (.zip)…", None)],
                            false,
                            |ui| {
                                self.command_menu_item(ui, palette::Command::ExportPdf);
                                self.command_menu_item(ui, palette::Command::DownloadSource);
                            },
                        );
                        components::menu_separator(ui);
                        self.command_menu_item(ui, palette::Command::Save);
                        self.command_menu_item(ui, palette::Command::SaveAll);
                        components::grouped_submenu(
                            ui,
                            "file-on-disk",
                            i18n::t("File on disk"),
                            &[("Compare file with disk", None), ("Reload clean file from disk", None)],
                            false,
                            |ui| {
                                if components::menu_item(ui, i18n::t("Compare file with disk"), self.session.active_document().is_some()).clicked() {
                                    self.compare_active_file_with_disk();
                                    ui.close();
                                }
                                if components::menu_item(ui, i18n::t("Reload clean file from disk"), self.can_reload_active_file()).clicked() {
                                    self.reload_clean_file(ui.ctx());
                                    ui.close();
                                }
                            },
                        );
                        components::grouped_submenu(
                            ui,
                            "project-tools",
                            i18n::t("Project tools"),
                            &[("History…", None), ("Version control…", None), ("Check for submission…", None), ("Make a copy…", None)],
                            false,
                            |ui| {
                                if components::menu_item(ui, i18n::t("History…"), self.session.project().is_some()).clicked() {
                                    self.open_history();
                                    ui.close();
                                }
                                if components::menu_item(ui, i18n::t("Version control…"), self.session.project().is_some()).clicked() {
                                    self.open_git();
                                    ui.close();
                                }
                                if components::menu_item(ui, i18n::t("Check for submission…"), self.session.project().is_some()).clicked() {
                                    self.open_preflight();
                                    ui.close();
                                }
                                #[cfg(target_os = "linux")]
                                let can_copy = self.session.can_copy_project() && self.copy_job.is_none();
                                #[cfg(not(target_os = "linux"))]
                                let can_copy = false;
                                if components::menu_item(ui, i18n::t("Make a copy…"), can_copy).clicked() {
                                    #[cfg(target_os = "linux")]
                                    self.open_project_copy();
                                    ui.close();
                                }
                            },
                        );
                        self.command_menu_item(ui, palette::Command::WordCount);
                        // Opt-in per build; the external toolchain stays the default and there is no fallback.
                        #[cfg(not(windows))]
                        if components::checkbox(ui, i18n::t("Compile with retex (experimental)"), &mut self.build_retex)
                            && ui.input(|input| input.pointer.any_click())
                        {
                            // Preserve the old pointer-item close, but keep the scrollbar itself interactive.
                            ui.close();
                        }
                        components::menu_separator(ui);
                        if components::menu_item(ui, i18n::t("Dashboard"), true).clicked() {
                            self.request_release(ui.ctx(), Release::Dashboard);
                            ui.close();
                        }
                        if components::menu_item(ui, i18n::t("Quit"), true).clicked() {
                            self.request_release(ui.ctx(), Release::Quit);
                            ui.close();
                        }
                    },
                );

                components::grouped_root_menu(
                    ui,
                    i18n::t("Edit"),
                    "editor-edit",
                    &[
                        ("Undo", Some("Z")),
                        ("Redo", Some("Shift+Z")),
                        ("Select all", Some("A")),
                        ("Toggle comment", None),
                        ("Find…", Some("F")),
                        ("Search", None),
                        ("Check spelling…", None),
                        ("Local reference library…", None),
                        ("AI multi-file edit…", None),
                        ("Preferences", None),
                    ],
                    |ui| {
                        let enabled = self.session.active_document().is_some();
                        if components::menu_item_key(ui, i18n::t("Undo"), &components::chord("Z"), enabled).clicked() {
                            self.undo_redo(ui.ctx(), false);
                            ui.close();
                        }
                        if components::menu_item_key(ui, i18n::t("Redo"), &components::chord("Shift+Z"), enabled).clicked() {
                            self.undo_redo(ui.ctx(), true);
                            ui.close();
                        }
                        if components::menu_item_key(ui, i18n::t("Select all"), &components::chord("A"), enabled).clicked() {
                            self.select_all(ui.ctx());
                            ui.close();
                        }
                        if components::menu_item(ui, i18n::t("Toggle comment"), enabled).clicked() {
                            self.apply_format(format::FormatAction::ToggleComment);
                            ui.close();
                        }
                        components::menu_separator(ui);
                        self.command_menu_item(ui, palette::Command::Find);
                        components::grouped_submenu(
                            ui,
                            "search",
                            i18n::t("Search"),
                            &[
                                ("Find and replace…", Some("Shift+F")),
                                ("Replace in open files…", None),
                                ("Find in project…", Some("Shift+G")),
                                ("Find in PDF…", None),
                            ],
                            false,
                            |ui| {
                                self.command_menu_item(ui, palette::Command::FindReplace);
                                if components::menu_item(ui, i18n::t("Replace in open files…"), enabled).clicked() {
                                    self.dialogs.open(dialogs::AppDialog::ReplaceInProject {
                                        query: String::new(),
                                        replacement: String::new(),
                                        regex: false,
                                        focus: true,
                                    });
                                    ui.close();
                                }
                                self.command_menu_item(ui, palette::Command::FindInProject);
                                if components::menu_item(ui, i18n::t("Find in PDF…"), self.loaded_pdf.is_some()).clicked() {
                                    self.run_command(ui.ctx(), palette::Command::ShowPdf);
                                    self.pdf.open_search();
                                    ui.close();
                                }
                            },
                        );
                        if components::menu_item(ui, i18n::t("Check spelling…"), enabled).clicked() {
                            self.check_spelling();
                            ui.close();
                        }
                        components::menu_separator(ui);
                        if components::menu_item(ui, i18n::t("Local reference library…"), true).clicked() {
                            self.open_local_references();
                            ui.close();
                        }
                        if components::menu_item(ui, i18n::t("AI multi-file edit…"), self.session.project().is_some()).clicked() {
                            self.open_ai_agent();
                            ui.close();
                        }
                        components::grouped_submenu(
                            ui,
                            "preferences",
                            i18n::t("Preferences"),
                            &[("Autosave", None), ("Settings…", None), ("AI settings…", None)],
                            true,
                            |ui| {
                                components::menu_check(ui, &mut self.autosave, i18n::t("Autosave"));
                                self.command_menu_item(ui, palette::Command::Settings);
                                if components::menu_item(ui, i18n::t("AI settings…"), true).clicked() {
                                    self.open_settings(ui.ctx(), dialogs::SettingsTab::Ai);
                                    ui.close();
                                }
                            },
                        );
                    },
                );

                let typst = self.is_typst();
                let insert_rows: &[(&str, Option<&str>)] = if typst {
                    &[
                        ("Math", None),
                        ("Link", None),
                        ("Cross reference", None),
                        ("Figure", None),
                        ("Table", None),
                        ("Equation", None),
                        ("Snippets…", None),
                        ("References", None),
                    ]
                } else {
                    &[
                        ("Citation…", None),
                        ("Link", None),
                        ("Cross reference", None),
                        ("Snippets…", None),
                        ("Symbol…", None),
                        ("References", None),
                        ("Math", None),
                        ("Figure & Table", None),
                    ]
                };
                components::grouped_root_menu(ui, i18n::t("Insert"), "editor-insert", insert_rows, |ui| self.insert_menu(ui));
                components::grouped_root_menu(
                    ui,
                    i18n::t("View"),
                    "editor-view",
                    &[
                        ("Command palette…", Some("K")),
                        ("Vim keys", None),
                        ("Present", None),
                        ("Language", None),
                        ("Theme", None),
                        ("Editor tools", None),
                        ("Review", None),
                        ("Layout", None),
                        ("PDF zoom & navigation", None),
                    ],
                    |ui| self.view_menu(ui),
                );
                let format_rows = [
                    ("Bold", Some("B")),
                    ("Italics", Some("I")),
                    ("Bullet list", None),
                    ("Numbered list", None),
                    ("Increase indentation", None),
                    ("Decrease indentation", None),
                    ("Styles", None),
                    ("Alignment", None),
                ];
                let format_rows = if typst { &format_rows[..7] } else { &format_rows[..] };
                components::grouped_root_menu(ui, i18n::t("Format"), "editor-format", format_rows, |ui| {
                    let enabled = self.session.active_document().is_some();
                    if let Some(action) = format_menu(ui, typst, enabled) {
                        self.apply_format(action);
                    }
                });
                components::grouped_root_menu(
                    ui,
                    i18n::t("Help"),
                    "editor-help",
                    &[("Install compilers…", None), ("MCP server…", None), ("Keyboard shortcuts", None), ("About PHO Typeset", None)],
                    |ui| {
                        if components::menu_item(ui, i18n::t("Install compilers…"), true).clicked() {
                            self.open_setup(None);
                            ui.close();
                        }
                        if components::menu_item(ui, i18n::t("MCP server…"), true).clicked() {
                            self.open_mcp_server();
                            ui.close();
                        }
                        if components::menu_item(ui, i18n::t("Keyboard shortcuts"), true).clicked() {
                            self.shortcuts_open = true;
                            ui.close();
                        }
                        if components::menu_item(ui, i18n::t("About PHO Typeset"), true).clicked() {
                            self.about_open = true;
                            ui.close();
                        }
                    },
                );
                let project_info = self.session.project().map(|project| {
                    let folder = project.root().file_name().and_then(|name| name.to_str()).unwrap_or("Project").to_string();
                    (self.project_title().unwrap_or(folder), project.root().display().to_string())
                });
                if crate::window_chrome::active(ui.ctx()) {
                    let bar = ui.max_rect();
                    let left = ui.cursor().left();
                    let right = self.show_top_end(ui, true);
                    let gap = egui::Rect::from_min_max(egui::pos2(left, bar.top()), egui::pos2(right, bar.bottom()));
                    // Reserve a real drag target; constrain the title to the
                    // actual gap after the two interactive groups have drawn.
                    // At compact width use the project's full-name icon tooltip.
                    if let Some((title, root)) = project_info {
                        let room = gap.width() - theme::spacing::XL;
                        if room >= theme::size::SLIM {
                            let label = crate::window_chrome::fit_title(ui, &title, room);
                            let width = label.as_ref().map_or(theme::size::SLIM, |(_, width)| *width).min(room);
                            let centre = bar.center().x.clamp(gap.left() + width / 2.0, gap.right() - width / 2.0);
                            let slot = egui::Rect::from_center_size(egui::pos2(centre, bar.center().y), vec2(width, bar.height()));
                            let project = ui
                                .scope_builder(egui::UiBuilder::new().max_rect(slot).layout(Layout::left_to_right(Align::Center)), |ui| {
                                    ui.set_clip_rect(ui.clip_rect().intersect(slot));
                                    if let Some((label, _)) = &label {
                                        components::menu_button(ui, label, None)
                                    } else {
                                        icons::icon_button(ui, icons::FOLDER, &title)
                                    }
                                })
                                .inner;
                            self.project_title_menu(&project, title, root);
                            crate::window_chrome::drag_blank(
                                ui,
                                "editor-drag-leading",
                                egui::Rect::from_min_max(gap.min, egui::pos2(slot.left(), gap.bottom())),
                            );
                            crate::window_chrome::drag_blank(
                                ui,
                                "editor-drag-trailing",
                                egui::Rect::from_min_max(egui::pos2(slot.right(), gap.top()), gap.max),
                            );
                        } else {
                            crate::window_chrome::drag_blank(ui, "editor-drag-compact", gap);
                        }
                    } else {
                        crate::window_chrome::drag_blank(ui, "editor-drag-empty", gap);
                    }
                } else {
                    // Keep the native decoration and original focus order:
                    // six menus, project title, right caption group. Reserve
                    // the latter using the same real kit faces' intrinsic sizes
                    // (without painting or sensing a second pair), item spacing
                    // and conservative rounding slack.
                    let bar = ui.max_rect();
                    let left = ui.cursor().left();
                    let right_width = components::ghost_icon_button_width(ui, i18n::t("Layout"), icons::LAYOUT).ceil()
                        + components::ghost_icon_button_width(ui, i18n::t("History"), icons::HISTORY).ceil()
                        + ui.spacing().item_spacing.x * 2.0
                        + 2.0;
                    let right = bar.right() - right_width;
                    let gap = egui::Rect::from_min_max(egui::pos2(left, bar.top()), egui::pos2(right, bar.bottom()));
                    if let Some((title, root)) = project_info
                        && gap.is_positive()
                    {
                        let cap = (bar.width() - 420.0).max(120.0);
                        let project = ui
                            .scope_builder(egui::UiBuilder::new().max_rect(gap).layout(Layout::left_to_right(Align::Center)), |ui| {
                                components::centered_menu_button(ui, &title, gap, bar.center().x, cap)
                            })
                            .inner;
                        if let Some(project) = project {
                            self.project_title_menu(&project, title, root);
                        }
                    }
                    self.show_top_end(ui, false);
                }
            });
        });
    }

    fn project_title_menu(&mut self, project: &pho_ui::buttons::ButtonOutput, title: String, root: String) {
        components::menu_for(project).show(|ui| {
            ui.label(RichText::new(root).small().weak());
            components::menu_separator(ui);
            self.command_menu_item(ui, palette::Command::ExportPdf);
            self.command_menu_item(ui, palette::Command::DownloadSource);
            if components::menu_item(ui, i18n::t("Check for submission…"), true).clicked() {
                self.open_preflight();
                ui.close();
            }
            components::menu_separator(ui);
            if components::menu_item(ui, i18n::t("Main document…"), true).clicked() {
                self.open_main_selector();
                ui.close();
            }
            if components::menu_item(ui, i18n::t("Project history…"), true).clicked() {
                self.open_history();
                ui.close();
            }
            if components::menu_item(ui, i18n::t("Rename project…"), self.store.is_some()).clicked() {
                self.open_rename_project(title.clone());
                ui.close();
            }
        });
    }

    /// Right-aligned real controls. Return the leftmost free boundary for the
    /// title/drag region; the accessible icon-only compact layout preserves
    /// both menus when caption buttons consume the end of the row.
    fn show_top_end(&mut self, ui: &mut Ui, integrated: bool) -> f32 {
        let compact = integrated && (ui.max_rect().width() < 1050.0 || ui.available_width() < 380.0);
        let mut left = ui.max_rect().right();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if integrated && crate::window_chrome::controls(ui) {
                self.request_release(ui.ctx(), Release::Quit);
            }
            let layout = if compact {
                icons::icon_button(ui, icons::LAYOUT, i18n::t("Layout"))
            } else {
                components::button_icon(ui, i18n::t("Layout"), components::Kind::Ghost, icons::LAYOUT)
            };
            // Cancel only the live, top-bar Layout popup. Its opener has registered its
            // Craft focus stop this pass. Do not steal a modal's Escape, reopen on
            // this pass, or schedule a focus transfer after other dismissals.
            let response = &layout.response;
            let popup_id = egui::Popup::default_response_id(response);
            if response.enabled()
                && egui::Popup::is_id_open(ui.ctx(), popup_id)
                && !self.lifecycle_blocked()
                && !self.dialog_open()
                && !self.palette.is_open()
                && widgets::escape_pressed(ui)
            {
                egui::Popup::close_id(ui.ctx(), popup_id);
                pho_ui::runtime::focus::request(ui.ctx(), pho_ui::runtime::focus::FocusTarget::Id(response.id));
            } else {
                components::menu_for(&layout).show(|ui| self.layout_menu(ui));
            }
            let history = if compact {
                icons::icon_button(ui, icons::HISTORY, i18n::t("History"))
            } else {
                components::button_icon(ui, i18n::t("History"), components::Kind::Ghost, icons::HISTORY)
            };
            if history.clicked() {
                self.open_history();
            }
            left = ui.cursor().right();
        });
        left
    }

    pub(crate) fn show_rail(&mut self, ui: &mut Ui) {
        let tokens = theme::tokens(ui);
        // The rail is the start of the file panel's card: rounded on its outer corners and joined
        // to the panel with no gap, or a card of its own while the panel is hidden.
        let round = theme::radius::PANE as u8;
        let joined = self.show_left;
        let corners = egui::CornerRadius { nw: round, sw: round, ne: if joined { 0 } else { round }, se: if joined { 0 } else { round } };
        egui::Panel::left("pho-typeset-rail")
            .exact_size(theme::size::RAIL)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(tokens.rail).corner_radius(corners).outer_margin(pane_margin(true, false)).inner_margin(Margin {
                top: theme::size::PAD as i8,
                bottom: theme::size::PAD as i8,
                ..Margin::ZERO
            }))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::size::UNIT;
                // Buttons centred in the rail's width.
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    if widgets::rail_tab(ui, icons::FILE, i18n::t("File tree"), self.show_left && self.side_tab == SideTab::Files).clicked() {
                        self.select_side_tab(SideTab::Files);
                    }
                    if widgets::rail_tab(ui, icons::SEARCH, i18n::t("Project search"), self.show_left && self.side_tab == SideTab::Search).clicked() {
                        if self.show_left && self.side_tab == SideTab::Search {
                            self.show_left = false;
                        } else {
                            self.open_project_search();
                        }
                    }
                    if !self.is_typst()
                        && widgets::rail_tab(ui, icons::BOOK, i18n::t("Bibliography"), self.show_left && self.side_tab == SideTab::Bibliography)
                            .clicked()
                    {
                        self.select_side_tab(SideTab::Bibliography);
                    }
                    if widgets::rail_tab(ui, icons::REVIEW, i18n::t("Review comments"), self.show_left && self.side_tab == SideTab::Review).clicked()
                    {
                        if self.show_left && self.side_tab == SideTab::Review {
                            self.show_left = false;
                        } else {
                            self.open_review();
                        }
                    }
                    if widgets::rail_tab(ui, icons::AI_AGENT, i18n::t("AI Agent"), self.show_left && self.side_tab == SideTab::AiAgent).clicked() {
                        self.select_side_tab(SideTab::AiAgent);
                    }
                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        if widgets::rail_button(ui, icons::HELP, i18n::t("Help"), false).clicked() {
                            self.about_open = true;
                        }
                        if widgets::rail_button(ui, icons::SETTINGS, i18n::t("Settings"), self.settings_dialog.is_some()).clicked() {
                            self.open_settings(ui.ctx(), dialogs::SettingsTab::Editor);
                        }
                    });
                });
            });
    }

    /// Return only this pass's successful pointer Search target, separately
    /// from the existing editor cursor request that can outlive a hidden pane.
    pub(crate) fn show_left_panel(&mut self, ui: &mut Ui) -> Option<(PathBuf, usize)> {
        let mut pointer_search_target = None;
        let mut tree_action = None;
        let tokens = theme::tokens(ui);
        let mut close = false;
        let was_expanded = self.show_left;
        let mut expanded = was_expanded;
        let reserve = theme::size::MIN_EDITOR + if self.pane_layout == PaneLayout::Split { theme::size::MIN_PDF } else { 0.0 };
        let max = (ui.available_width() - reserve).clamp(192.0, 480.0);
        let panel_id = ui.scope_id().with("pho-typeset-left");
        if expanded && std::mem::take(&mut self.workspace_panels_pending[0]) {
            ui.ctx().data_mut(|data| data.remove::<egui::containers::panel::PanelState>(panel_id));
        }
        let panel = egui::Panel::left("pho-typeset-left")
            // The gap between the cards separates them; a hairline in it would be noise.
            .show_separator_line(false)
            .resizable(true)
            .default_size(self.workspace_panels[0])
            .size_range(192.0..=max)
            .frame(
                Frame::new()
                    .fill(tokens.surface)
                    // The end of the rail's card: square where it joins the rail, rounded at the
                    // other side; the editor's margin makes the gap after it.
                    .corner_radius(egui::CornerRadius { nw: 0, sw: 0, ne: theme::radius::PANE as u8, se: theme::radius::PANE as u8 })
                    .outer_margin(pane_margin(false, false))
                    .inner_margin(Margin::symmetric(theme::size::PAD as i8, 2)),
            )
            .show_collapsible(ui, &mut expanded, |ui| {
                let title = match self.side_tab {
                    SideTab::Files => i18n::t("File tree"),
                    SideTab::Search => i18n::t("Search"),
                    SideTab::Bibliography => i18n::t("Bibliography"),
                    SideTab::Review => i18n::t("Review"),
                    SideTab::AiAgent => i18n::t("AI Agent"),
                };
                // Exactly as tall as the editor's tab row (less the card's 2 px top padding and the
                // item gap before the rule), so the two header rules meet at one height; the title
                // starts where the rows' content does.
                let header = vec2(ui.available_width(), theme::size::TAB_BAR - 2.0 - ui.spacing().item_spacing.y);
                ui.allocate_ui_with_layout(header, Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = theme::spacing::XS;
                    ui.add_space(theme::spacing::SM + theme::spacing::XS);
                    ui.label(crate::fonts::semibold(title).strong().color(tokens.text_secondary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icons::icon_button(ui, icons::CLOSE, i18n::t("Hide panel")).clicked() {
                            close = true;
                        }
                        if self.side_tab == SideTab::AiAgent
                            && icons::icon_button_enabled(ui, icons::TRASH, i18n::t("Clear history"), self.can_clear_ai_history()).clicked()
                        {
                            self.clear_ai_history();
                        }
                        if self.side_tab == SideTab::Files && self.session.project().is_some() {
                            if icons::icon_button(ui, icons::UPLOAD, i18n::t("Import file")).clicked() {
                                self.show_import_dialog(ui.ctx());
                            }
                            if icons::icon_button(ui, icons::PLUS, i18n::t("New file")).clicked() {
                                tree_action = Some(TreeAction::NewFileIn(String::new()));
                            }
                        }
                    });
                });
                // Continue the existing, aligned header rule through horizontal
                // padding without changing the rounded pane or its hit areas.
                theme::rule_outset(ui, theme::size::PAD);
                match self.side_tab {
                    SideTab::Files => {}
                    SideTab::Search => {
                        if let Some(target) = self.project_search.show(ui, &mut self.session) {
                            if target.primary_click {
                                pointer_search_target = Some(target.cursor.clone());
                            }
                            self.editor_cursor = Some(target.cursor);
                        }
                        return;
                    }
                    SideTab::Bibliography => {
                        self.show_bibliography(ui);
                        return;
                    }
                    SideTab::AiAgent => {
                        self.show_ai_chat(ui);
                        return;
                    }
                    SideTab::Review => {
                        if self.review_runtime.has_slot() {
                            ui.label(i18n::t("Close the feedback dialog to return to Review."));
                            return;
                        }
                        let undo_identity = self.review_undo_identity();
                        let versioned_undo = self.versioned_undo_id();
                        match self.review.show(
                            ui,
                            &self.session,
                            crate::recovery_directory().as_deref(),
                            undo_identity.as_ref(),
                            versioned_undo.as_deref(),
                        ) {
                            Some(review_panel::ReviewAction::Manage) => self.open_comments(),
                            Some(review_panel::ReviewAction::Jump(comment)) => {
                                self.jump_to_comment(&comment);
                            }
                            Some(review_panel::ReviewAction::Accept(comment)) => self.accept_review(ui.ctx(), comment),
                            Some(review_panel::ReviewAction::Reject(comment)) => self.reject_review(comment),
                            Some(review_panel::ReviewAction::Undo(comment)) => self.undo_review(ui.ctx(), comment),
                            Some(review_panel::ReviewAction::Versioned(view, command)) => self.run_versioned_command(ui.ctx(), view, command, false),
                            Some(review_panel::ReviewAction::Reconcile(comment, accepted)) => {
                                self.request_review_reconcile(ui.ctx(), comment, accepted)
                            }
                            None => {}
                        }
                        return;
                    }
                }
                let Some(main) = self.session.project().map(|project| project.main().to_path_buf()) else {
                    ui.label(RichText::new(i18n::t("No project is open.")).weak());
                    return;
                };
                let warnings: Vec<String> = self.session.project().map(|project| project.warnings().to_vec()).unwrap_or_default();
                let active_path = self.session.active_document().map(|document| document.path.clone());
                for warning in &warnings {
                    ui.colored_label(theme::warning(ui), warning);
                }
                let outline_id = ui.make_persistent_id("file-outline-open");
                let open = ui.data_mut(|data| *data.get_persisted_mut_or(outline_id, true));
                let height = ui.available_height();
                let tree_max = (height - if open { 96.0 } else { theme::size::ROW + theme::spacing::SM }).max(60.0);
                let root = self.session.project().map(|project| project.root().to_path_buf()).unwrap_or_default();
                // The project owns the ratio, not egui's last pixel height on another screen.
                let tree_id = ui.scope_id().with("tree-height");
                ui.data_mut(|data| data.remove::<egui::containers::panel::PanelState>(tree_id));
                let tree_panel = egui::Panel::top("tree-height").frame(Frame::NONE).resizable(open).show_separator_line(false);
                let tree_panel = if open {
                    tree_panel.default_size(height * self.tree_fraction.unwrap_or(0.55)).size_range(60.0..=tree_max)
                } else {
                    tree_panel.exact_size(tree_max)
                };
                let tree = tree_panel.show(ui, |ui| {
                    ScrollArea::vertical().id_salt("project-tree").auto_shrink([false, false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if let Some(tree) = &self.tree {
                            let places = TreePlaces {
                                root: &root,
                                active: active_path.as_deref(),
                                main: Some(main.as_path()),
                                can_reload_active: self.can_reload_active_file(),
                            };
                            let mut nav = widgets::KeyNav::default();
                            show_tree(ui, tree, "", None, &places, &mut nav, &mut tree_action);
                            nav.finish(ui);
                        }
                    });
                });
                if open && height > 0.0 && splitter_moved(ui, "tree-height") {
                    self.tree_fraction = Some((tree.response.rect.height() / height).clamp(0.0, 1.0));
                }
                theme::rule_outset(ui, theme::size::PAD);
                let mut goto = None;
                let (outline_header, outline_open) = widgets::persisted_disclosure(ui, outline_id, None, i18n::t("File outline"), 0);
                let mut outline_nav = widgets::KeyNav::default();
                outline_nav.add(&outline_header, None, Some((outline_id, outline_open)));
                if outline_open {
                    if self.outline.is_empty() {
                        ui.label(RichText::new(i18n::t("We can't find any sections or subsections in this file.")).small().weak());
                    } else {
                        let current = self.current_outline();
                        ScrollArea::vertical().id_salt("file-outline").auto_shrink([false, false]).show(ui, |ui| {
                            // Indent relative to the top level present, so a document of sections
                            // does not start one level deep.
                            let top = self.outline.iter().map(|entry| entry.level).min().unwrap_or(1);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (index, entry) in self.outline.iter().enumerate() {
                                // As in Overleaf, the section holding the cursor is highlighted.
                                let row = widgets::Row::new(&entry.title)
                                    .selected(current == Some(index))
                                    .depth(1 + usize::from(entry.level.saturating_sub(top)));
                                let response = widgets::row(ui, row).response.on_hover_text(&entry.relative);
                                outline_nav.add(&response, Some(outline_header.id), None);
                                if response.clicked() {
                                    goto = Some((entry.file.clone(), entry.line));
                                }
                            }
                        });
                    }
                }
                outline_nav.finish(ui);
                if let Some((path, line)) = goto {
                    self.open_file_at(&path, line);
                }
            });
        if let Some(action) = tree_action {
            self.apply_tree_action(ui.ctx(), action);
        }
        // Only a user resize is the preferred width; a narrow window clamps the drawn panel.
        if expanded
            && let Some(panel) = panel
            && splitter_moved(ui, "pho-typeset-left")
        {
            self.workspace_panels[0] = panel.response.rect.width().clamp(192.0, max);
        }
        // An edge handle can reopen the panel inside show_collapsible, before its old
        // PanelState has been cleared. Apply the project's preferred size on the next frame.
        self.workspace_panels_pending[0] = !was_expanded || !expanded || self.workspace_panels[0] > max;
        self.show_left = expanded && !close;
        pointer_search_target
    }

    /// Re-reads the outline from the open buffers, at most every 300 ms while editing; the file
    /// panel uses it, and the cached outline stays current whether or not the panel is shown.
    pub(crate) fn refresh_outline(&mut self, ctx: &egui::Context) {
        let revision = self.session.revision();
        if self.session.project().is_some() && self.outline_revision != Some(revision) {
            let due = *self.outline_due.get_or_insert_with(|| Instant::now() + Duration::from_millis(300));
            if Instant::now() >= due {
                if let Ok(value) = self.session.execute("project.outline", &serde_json::json!({})) {
                    self.outline = serde_json::from_value(value["entries"].clone()).unwrap_or_default();
                }
                self.outline_revision = Some(revision);
                self.outline_due = None;
            } else {
                ctx.request_repaint_after(due - Instant::now());
            }
        }
    }

    pub(crate) fn show_status_bar(&mut self, ui: &mut Ui) {
        // Counting words walks the whole file (5 ms on 5,000 lines), so while typing the count
        // waits until the text has rested for a moment; a new file is counted at once.
        const WORD_COUNT_REST: std::time::Duration = std::time::Duration::from_millis(500);
        let revision = self.session.revision();
        if self.word_count_revision != Some(revision) {
            let now = std::time::Instant::now();
            let since = match self.word_count_pending {
                Some((pending, since)) if pending == revision => since,
                _ => {
                    self.word_count_pending = Some((revision, now));
                    now
                }
            };
            let rested = now - since;
            let file = self.session.active_document().map(|document| document.path.clone());
            if self.word_count_revision.is_none() || self.word_count_file != file || rested >= WORD_COUNT_REST {
                self.word_count_file = file;
                if let Ok(stats) = self.session.execute("document.stats", &serde_json::json!({})) {
                    self.word_count = stats["words"].as_u64().unwrap_or(0);
                }
                self.word_count_revision = Some(revision);
                self.word_count_pending = None;
            } else {
                ui.ctx().request_repaint_after(WORD_COUNT_REST - rested);
            }
        }
        // The panel's default frame pads 8 px above and below, which left 15 px of a 24 px bar for
        // the text and clipped it; this frame pads the sides only and centres one row.
        let frame = Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin::symmetric(theme::spacing::SM as i8, 0));
        // No rule above it either: like the top bar's, it crossed the whole window.
        egui::Panel::bottom("pho-typeset-status").exact_size(theme::size::STATUS_BAR).show_separator_line(false).frame(frame).show(ui, |ui| {
            let row = vec2(ui.available_width(), theme::size::STATUS_BAR);
            ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
                let status = self.session.status();
                let color = theme::status(ui, status);
                // A small status dot and the status in the bar's own text size; the open file is
                // already named by its tab.
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, color);
                let seconds = self.session.last_duration().as_secs_f32();
                let name = i18n::t(status.label());
                let label = match (status, self.session.build_progress()) {
                    (BuildStatus::Running, Some(progress)) => format!("{name} · {progress}"),
                    _ if matches!(status, BuildStatus::Succeeded | BuildStatus::Failed) && seconds >= 0.05 => {
                        format!("{name} · {seconds:.1}s")
                    }
                    _ => name.to_owned(),
                };
                ui.label(RichText::new(label).small().color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let engine =
                        if self.is_typst() { i18n::t("Typst") } else { self.engine_choice.map_or("LaTeX", |engine| i18n::t(engine.label())) };
                    ui.label(RichText::new(engine).small().weak());
                    theme::vrule(ui);
                    if let Some(mode) = self.line_editor.as_ref().and_then(|editor| editor.vim_prompt()) {
                        ui.label(RichText::new(mode).small().weak());
                        theme::vrule(ui);
                    }
                    ui.label(RichText::new(i18n::tf("{count} words", &[("count", &self.word_count.to_string())])).small().weak());
                    theme::vrule(ui);
                    ui.label(
                        RichText::new(i18n::tf(
                            "Ln {line}, Col {column}",
                            &[("line", &self.cursor.0.to_string()), ("column", &self.cursor.1.to_string())],
                        ))
                        .small()
                        .weak(),
                    );
                });
            });
        });
    }

    pub(crate) fn show_welcome(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(theme::spacing::XXL * 2.0);
            ui.heading("PHO Typeset");
            ui.label(i18n::t("A local-first authoring environment for LaTeX and Typst."));
            ui.add_space(theme::spacing::SM);
            ui.label(RichText::new(i18n::t("Compiling uses your installed TeX or Typst tools and needs your approval.")).weak());
            ui.add_space(theme::spacing::XL);
            if components::button(ui, i18n::t("New project…"), components::Kind::Primary).clicked() {
                self.show_new_project_dialog(ui.ctx(), TemplateKind::Article);
            }
            if components::button(ui, i18n::t("Open project…"), components::Kind::Secondary).clicked() {
                self.show_project_dialog(ui.ctx());
            }
            if components::button(ui, i18n::t("Open file…"), components::Kind::Secondary).clicked() {
                self.show_file_dialog(ui.ctx());
            }
            if components::button(ui, i18n::t("Open sample"), components::Kind::Ghost).clicked() {
                self.show_sample(ui.ctx());
            }
            ui.add_space(theme::spacing::XL);
            ui.label(RichText::new(i18n::t("Prototype: PDF preview and diagnostics after compiling; SyncTeX for LaTeX only.")).small().weak());
        });
    }

    fn insert_menu(&mut self, ui: &mut Ui) {
        let typst = self.is_typst();
        if typst {
            self.insert_math_item(ui);
        } else {
            let can_cite = self.session.can_insert_latex_citation() && self.session.bibliography().entry_count() > 0;
            if components::menu_item(ui, i18n::t("Citation…"), can_cite).clicked() {
                self.begin_citation_dialog();
                ui.close();
            }
        }
        if components::editor_menu_edit(ui, i18n::t("Link"), None, true) {
            self.apply_format(format::FormatAction::Link);
            ui.close();
        }
        if components::editor_menu_edit(ui, i18n::t("Cross reference"), None, true) {
            self.apply_format(format::FormatAction::CrossReference);
            ui.close();
        }
        if typst {
            self.insert_figure_item(ui);
            self.insert_table_item(ui);
            self.insert_equation_item(ui);
        }
        if components::menu_item(ui, i18n::t("Snippets…"), true).clicked() {
            self.open_snippets();
            ui.close();
        }
        if !typst && components::menu_item(ui, i18n::t("Symbol…"), true).clicked() {
            self.symbol_open = true;
            self.symbol_focus = true;
            ui.close();
        }
        components::menu_separator(ui);
        let references = [
            ("Refresh bibliography", None),
            ("Find references…", None),
            ("Import DOI…", None),
            ("Import from Zotero…", None),
            ("Import bibliography file…", None),
        ];
        let references = if typst { &references[1..] } else { &references[..] };
        components::grouped_submenu(ui, "insert-references", i18n::t("References"), references, false, |ui| {
            if !typst {
                ui.push_id("refresh-bibliography", |ui| {
                    if components::menu_item(ui, i18n::t("Refresh bibliography"), true).clicked() {
                        self.refresh_bibliography();
                        ui.close();
                    }
                });
            }
            ui.push_id("discover-references", |ui| {
                if components::menu_item(ui, i18n::t("Find references…"), self.session.project().is_some()).clicked() {
                    self.open_discover();
                    ui.close();
                }
            });
            ui.push_id("import-doi", |ui| {
                if components::menu_item(ui, i18n::t("Import DOI…"), self.session.project().is_some()).clicked() {
                    self.doi_open = true;
                    self.doi_focus = true;
                    self.doi_preview = None;
                    self.doi_error = None;
                    ui.close();
                }
            });
            ui.push_id("import-zotero", |ui| {
                if components::menu_item(ui, i18n::t("Import from Zotero…"), self.session.project().is_some()).clicked() {
                    self.zotero_open = true;
                    self.zotero_focus = true;
                    self.zotero_items.clear();
                    self.zotero_error = None;
                    ui.close();
                }
            });
            ui.push_id("import-bibliography-file", |ui| {
                if components::menu_item(ui, i18n::t("Import bibliography file…"), self.session.project().is_some()).clicked() {
                    self.import_bib_file();
                    ui.close();
                }
            });
        });
        if !typst {
            components::grouped_submenu(
                ui,
                "insert-math",
                i18n::t("Math"),
                &[("Math", None), ("Equation", None), ("Equation designer…", None)],
                false,
                |ui| {
                    self.insert_math_item(ui);
                    self.insert_equation_item(ui);
                    if components::menu_item(ui, i18n::t("Equation designer…"), true).clicked() {
                        let held = self.agent_active_held() || self.agent_main_held();
                        self.dialogs.open(dialogs::AppDialog::EquationDesigner {
                            state: crate::designers::EquationDesigner::default(),
                            preview: None,
                            preview_enabled: self.build_trusted && !held,
                            preview_held: held,
                            typst: self.is_typst(),
                        });
                        ui.close();
                    }
                },
            );
            components::grouped_submenu(
                ui,
                "insert-figure-table",
                i18n::t("Figure & Table"),
                &[("Figure", None), ("Table", None), ("Figure designer…", None), ("Table designer…", None)],
                false,
                |ui| {
                    self.insert_figure_item(ui);
                    self.insert_table_item(ui);
                    if components::menu_item(ui, i18n::t("Figure designer…"), true).clicked() {
                        match self.session.project().map(|project| project.root().to_path_buf()) {
                            Some(root) => {
                                self.dialogs.open(dialogs::AppDialog::FigureDesigner { state: crate::designers::FigureDesigner::default(), root });
                            }
                            None => self.notify_error(i18n::t("Open a project before inserting a figure")),
                        }
                        ui.close();
                    }
                    if components::menu_item(ui, i18n::t("Table designer…"), true).clicked() {
                        self.dialogs
                            .open(dialogs::AppDialog::TableDesigner { state: crate::designers::TableDesigner::default(), typst: self.is_typst() });
                        ui.close();
                    }
                },
            );
        }
    }

    fn insert_math_item(&mut self, ui: &mut Ui) {
        if components::editor_menu_edit(ui, i18n::t("Math"), None, true) {
            self.apply_format(format::FormatAction::Math);
            ui.close();
        }
    }

    fn insert_figure_item(&mut self, ui: &mut Ui) {
        if components::editor_menu_edit(ui, i18n::t("Figure"), None, true) {
            self.insert_text_at_cursor(if self.is_typst() { TYPST_FIGURE } else { LATEX_FIGURE });
            ui.close();
        }
    }

    fn insert_table_item(&mut self, ui: &mut Ui) {
        if components::editor_menu_edit(ui, i18n::t("Table"), None, true) {
            self.insert_text_at_cursor(if self.is_typst() { TYPST_TABLE } else { LATEX_TABLE });
            ui.close();
        }
    }

    fn insert_equation_item(&mut self, ui: &mut Ui) {
        if components::editor_menu_edit(ui, i18n::t("Equation"), None, true) {
            self.insert_text_at_cursor(if self.is_typst() { TYPST_EQUATION } else { LATEX_EQUATION });
            ui.close();
        }
    }

    pub(crate) fn view_menu(&mut self, ui: &mut Ui) {
        if components::menu_item_key(ui, i18n::t("Command palette…"), &components::chord("K"), true).clicked() {
            self.palette.open();
            ui.close();
        }
        // It is an immediate, transient toggle, not a Settings draft. Keep
        // pointer selection's former dismissal without closing the scrollbar.
        if components::checkbox(ui, i18n::t("Vim keys"), &mut self.vim) && ui.input(|input| input.pointer.any_click()) {
            ui.close();
        }
        let pdf = self.loaded_pdf.is_some();
        if components::menu_item(ui, i18n::t("Present"), pdf && self.pdf.page_count() > 0).clicked() {
            self.start_presenting(ui.ctx());
            ui.close();
        }
        components::menu_separator(ui);
        let languages = i18n::languages();
        let choices: Vec<_> = languages.iter().map(|(_, name)| (name.as_str(), None)).collect();
        components::grouped_submenu_localized(ui, "view-language", i18n::t("Language"), &choices, false, |ui| {
            let current = i18n::language();
            for (code, name) in &languages {
                if components::menu_radio(ui, name, current == code.as_str()).clicked() {
                    i18n::set_language(code);
                    ui.close();
                }
            }
        });
        components::grouped_submenu(
            ui,
            "view-theme",
            i18n::t("Theme"),
            &[("System", None), ("Light", None), ("Dark", None)],
            true,
            components::theme_menu,
        );
        components::menu_separator(ui);
        let project = self.session.project().is_some();
        let document = self.session.active_document().is_some();
        let latex = !self.is_typst();
        let tools = [("Symbol info", None), ("Table cells…", None), ("Headings…", None), ("Go to definition", None), ("Find references", None)];
        let tools = if project { &tools[..] } else { &tools[..3] };
        components::grouped_submenu(ui, "view-editor-tools", i18n::t("Editor tools"), tools, false, |ui| {
            if components::menu_item(ui, i18n::t("Symbol info"), document).clicked() {
                self.open_semantic_info();
                ui.close();
            }
            if components::menu_item(ui, i18n::t("Table cells…"), document && latex).clicked() {
                self.open_table_cells();
                ui.close();
            }
            if components::menu_item(ui, i18n::t("Headings…"), document && latex).clicked() {
                self.open_headings();
                ui.close();
            }
            if project {
                if components::menu_item(ui, i18n::t("Go to definition"), document).clicked() {
                    self.go_to_definition();
                    ui.close();
                }
                if components::menu_item(ui, i18n::t("Find references"), document).clicked() {
                    self.find_references();
                    ui.close();
                }
            }
        });
        components::grouped_submenu(ui, "view-review", i18n::t("Review"), &[("Review comments", None), ("Comments…", None)], false, |ui| {
            if components::menu_item(ui, i18n::t("Review comments"), project).clicked() {
                self.open_review();
                ui.close();
            }
            if components::menu_item(ui, i18n::t("Comments…"), project).clicked() {
                self.open_comments();
                ui.close();
            }
        });
        // Reuse the same complete Layout handler as the top Layout button.
        // Both Focus labels are allowed for sizing without mutating its state.
        components::grouped_submenu(
            ui,
            "view-layout",
            i18n::t("Layout"),
            &[
                ("Split view", None),
                ("Editor only", None),
                ("PDF only", None),
                ("Focus mode", Some("Shift+M")),
                ("Exit focus mode", Some("Shift+M")),
                ("Reset layout", None),
                ("Project and outline", None),
                ("Show equation preview", None),
                ("Use system title bar", None),
            ],
            true,
            |ui| self.layout_menu(ui),
        );
        let navigation = [("Zoom in", Some("=")), ("Zoom out", Some("-")), ("Fit width", Some("0")), ("Jump PDF to cursor", None)];
        let sync = project && latex;
        let navigation = if sync { &navigation[..] } else { &navigation[..3] };
        components::grouped_submenu(ui, "view-pdf-navigation", i18n::t("PDF zoom & navigation"), navigation, false, |ui| {
            // Same catalog and predicates as the old menu and shortcuts.
            self.command_menu_item(ui, palette::Command::ZoomIn);
            self.command_menu_item(ui, palette::Command::ZoomOut);
            self.command_menu_item(ui, palette::Command::FitWidth);
            if sync && components::menu_item(ui, i18n::t("Jump PDF to cursor"), self.pdf_freshness == PdfFreshness::UpToDate).clicked() {
                self.sync_forward();
                ui.close();
            }
        });
    }

    pub(crate) fn layout_menu(&mut self, ui: &mut Ui) {
        theme::outline_controls(ui);
        for layout in PaneLayout::ALL {
            if components::menu_radio(ui, i18n::t(layout.label()), self.pane_layout == layout).clicked() {
                self.focus_mode = false;
                self.pane_layout = layout;
                ui.close();
            }
        }
        components::menu_separator(ui);
        let label = if self.focus_mode { i18n::t("Exit focus mode") } else { i18n::t("Focus mode") };
        if components::menu_item_key(ui, label, &components::chord("Shift+M"), true).clicked() {
            self.focus_mode = !self.focus_mode;
            ui.close();
        }
        if components::menu_item(ui, i18n::t("Reset layout"), true).clicked() {
            self.focus_mode = false;
            self.show_left = true;
            self.pane_layout = PaneLayout::Split;
            self.workspace_panels = workspace::default_panels();
            self.balance_split = true;
            self.tree_fraction = None;
            self.workspace_panels_pending = [true; 2];
            ui.close();
        }
        if components::menu_check(ui, &mut self.show_left, i18n::t("Project and outline")) {
            self.focus_mode = false;
        }
        components::menu_check(ui, &mut self.equation_preview, i18n::t("Show equation preview"));
        crate::window_chrome::menu_preference(ui);
    }

    pub(crate) fn show_toast(&mut self, ctx: &egui::Context) {
        if self.dialog_open() {
            return;
        }
        let Some(toast) = &self.toast else { return };
        // Errors stay long enough to read; confirmations get out of the way.
        let lifetime = Duration::from_secs(if toast.error { 8 } else { 4 });
        let age = toast.at.elapsed();
        if age > lifetime {
            self.toast = None;
            return;
        }
        let tokens = theme::tokens_ctx(ctx);
        let (icon, color) = if toast.error { (icons::ERROR, tokens.error) } else { (icons::CHECK, tokens.success) };
        // Bottom left, above the status bar: over the side panel's end rather than the code or PDF.
        let offset = vec2(theme::size::RAIL + theme::spacing::SM, -(theme::size::STATUS_BAR + theme::spacing::MD));
        egui::Area::new(Id::unique("pho-typeset-toast")).anchor(Align2::LEFT_BOTTOM, offset).order(egui::Order::Middle).show(ctx, |ui| {
            Frame::new()
                .fill(theme::toast_background(ui))
                .stroke(egui::Stroke::new(1.0, tokens.separator))
                .corner_radius(theme::radius::FLOATING)
                .shadow(theme::elevation::floating(ui.visuals().dark_mode))
                .inner_margin(Margin::symmetric(theme::spacing::MD as i8, theme::spacing::SM as i8))
                .show(ui, |ui| {
                    ui.set_min_width(160.0);
                    ui.horizontal(|ui| {
                        // The status shows in the icon; the message stays body text, readable on any toast.
                        let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                        widgets::paint_symbol(ui, icon, rect, color);
                        let response =
                            ui.add(egui::Label::new(RichText::new(&toast.message).color(tokens.text_primary)).wrap_mode(egui::TextWrapMode::Extend));
                        ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                    });
                });
        });
        // One wake-up when the toast expires, not a poll while it shows.
        ctx.request_repaint_after(lifetime.saturating_sub(age));
    }

    pub(crate) fn show_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.is_open() {
            return;
        }
        if self.palette_previous_focus.is_none() {
            self.palette_previous_focus = ctx.memory(|memory| memory.focused());
        }
        let files: Vec<(PathBuf, String)> = self
            .session
            .project()
            .map(|project| project.files().iter().filter(|file| file.kind.is_text()).map(|file| (file.path.clone(), file.relative.clone())).collect())
            .unwrap_or_default();
        let entries = self.palette_entries();
        let pick = self.palette.show(ctx, &entries, &files);
        if pick.is_none() && self.palette.is_open() {
            return;
        }
        if let Some(previous) = self.palette_previous_focus.take() {
            ctx.memory_mut(|memory| memory.request_focus(previous));
        }
        let Some(pick) = pick else { return };
        match pick {
            palette::Pick::File(path) => self.open_file_at(&path, 1),
            palette::Pick::Command(command) => self.run_command(ctx, command),
        }
    }

    /// The one handler for a palette command, shared with menus and shortcuts.
    pub(crate) fn run_command(&mut self, ctx: &egui::Context, command: palette::Command) {
        use palette::Command as C;
        match command {
            C::Compile => self.build(ctx),
            C::CancelBuild => self.cancel_build(),
            C::Save => self.save(ctx, false),
            C::SaveAll => self.save(ctx, true),
            C::Find => self.search.open(false),
            C::FindReplace => self.search.open(true),
            C::FindInProject => self.open_project_search(),
            C::ShowPdf | C::ShowLog => {
                self.focus_mode = false;
                if self.pane_layout == PaneLayout::EditorOnly {
                    self.pane_layout = PaneLayout::Split;
                }
                self.right_tab = if command == C::ShowPdf { RightTab::Preview } else { RightTab::Log };
            }
            C::OpenProject => self.show_project_dialog(ctx),
            C::NewFromTemplate => {
                self.template_open = true;
                self.template_focus = true;
            }
            C::AiAgent => self.open_ai_agent(),
            C::Settings => self.open_settings(ctx, dialogs::SettingsTab::Editor),
            C::History => self.open_history(),
            C::WordCount => self.open_word_count(),
            C::CheckSpelling => self.check_spelling(),
            C::DownloadSource => self.download_source(),
            C::ExportPdf => self.export_pdf(ctx),
            C::ZoomIn => self.pdf.zoom_in(),
            C::ZoomOut => self.pdf.zoom_out(),
            C::FitWidth => self.pdf.fit_width(),
            C::Dashboard => self.request_release(ctx, Release::Dashboard),
        }
    }

    /// Whether the shared catalog lets `command` run now.
    pub(crate) fn command_enabled(&self, command: palette::Command) -> bool {
        self.palette_entries().iter().any(|entry| entry.command == command && entry.enabled)
    }

    /// Runs a command by its stable id or `{"id":"..."}` JSON, through the same enabled gate.
    #[allow(dead_code)]
    pub(crate) fn run_command_json(&mut self, ctx: &egui::Context, text: &str) -> Result<(), String> {
        let command = palette::Command::from_json(text).ok_or_else(|| format!("unknown command `{text}`"))?;
        if !self.command_enabled(command) {
            return Err(format!("command `{}` is not available now", command.id()));
        }
        self.run_command(ctx, command);
        Ok(())
    }

    /// A menu entry drawn from the shared command catalog (label, shortcut and enabled gate).
    pub(crate) fn command_menu_item(&mut self, ui: &mut Ui, command: palette::Command) -> bool {
        let Some(entry) = self.palette_entries().into_iter().find(|entry| entry.command == command) else { return false };
        let label = i18n::t(entry.label);
        let response = match &entry.shortcut {
            Some(shortcut) => components::menu_item_key(ui, label, shortcut, entry.enabled),
            None => components::menu_item(ui, label, entry.enabled),
        };
        let clicked = response.clicked();
        if clicked {
            self.run_command(ui.ctx(), command);
            ui.close();
        }
        clicked
    }

    /// The command palette's rows: every command with the shortcut its menu item shows and
    /// whether it can run now.
    pub(crate) fn palette_entries(&self) -> Vec<palette::Entry> {
        use palette::Command as C;
        let project = self.session.project().is_some();
        let document = self.session.active_document().is_some();
        let dirty = self.session.active_document().is_some_and(|document| document.dirty);
        let any_dirty = self.session.documents().iter().any(|document| document.dirty);
        let running = self.session.status().is_running();
        // `load_pdf` clears this on a read error, so it means a parsed PDF. Pages are not required:
        // Export copies the file, and the pane may be hidden while it loads.
        let pdf = self.loaded_pdf.is_some();
        let key = |keys: &str| Some(components::chord(keys));
        [
            (C::Compile, "Compile", key("Enter"), project && !running),
            (C::CancelBuild, "Stop compiling", None, running),
            (C::Save, "Save", key("S"), dirty),
            (C::SaveAll, "Save all", key("Shift+S"), any_dirty),
            (C::Find, "Find…", key("F"), document),
            (C::FindReplace, "Find and replace…", key("Shift+F"), document),
            (C::FindInProject, "Find in project…", key("Shift+G"), project),
            (C::ShowPdf, "Show PDF", key("Shift+P"), project),
            (C::ShowLog, "Show compile log", key("Shift+L"), project),
            (C::OpenProject, "Open project…", key("O"), true),
            (C::NewFromTemplate, "New from template…", None, true),
            (C::AiAgent, "AI multi-file edit…", None, project),
            (C::Settings, "Settings…", None, true),
            (C::History, "History…", None, project),
            (C::WordCount, "Word count", None, document),
            (C::CheckSpelling, "Check spelling…", None, document),
            (C::DownloadSource, "Download source (.zip)…", None, project),
            (C::ExportPdf, "Export PDF…", None, self.can_export_preview()),
            (C::ZoomIn, "Zoom in", key("="), pdf),
            (C::ZoomOut, "Zoom out", key("-"), pdf),
            (C::FitWidth, "Fit width", key("0"), pdf),
            (C::Dashboard, "Dashboard", None, true),
        ]
        .into_iter()
        .map(|(command, label, shortcut, enabled)| palette::Entry { command, label, shortcut, enabled })
        .collect()
    }

    pub(crate) fn frame(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        pho_ui::shell::embed::before_ui(ui.ctx(), frame);
        self.poll_pdf_load(ui.ctx());
        self.poll_equation_preview(ui.ctx());
        self.poll_git_network(ui.ctx());
        self.poll_git_forge(ui.ctx());
        self.poll_template_render(ui.ctx());
        self.checkpoint_workspace(false);
        // Typing bumps the revision on every key; wait until the burst settles before hashing.
        let now = Instant::now();
        if self.session.revision() != self.pdf_freshness_revision {
            self.pdf_freshness_revision = self.session.revision();
            self.pdf_freshness_due = Some(now + Duration::from_secs(1));
        }
        let changed = self.pdf_freshness_due.is_some_and(|due| now >= due);
        if changed || self.pdf_freshness_checked.is_none_or(|at| at.elapsed() >= Duration::from_secs(5)) {
            self.pdf_freshness_due = None;
            self.pdf_freshness_checked = Some(now);
            self.refresh_pdf_freshness();
        }
        if let Some(due) = self.pdf_freshness_due {
            ui.ctx().request_repaint_after(due - now);
        } else if self.pdf_session_built && self.loaded_pdf.is_some() {
            // External edits must update the banner without waiting for the next mouse move.
            ui.ctx().request_repaint_after(Duration::from_secs(5));
        }
        // Comment anchors follow typing once the burst settles; the quote search keeps a moved
        // comment on its text without transaction marks.
        if self.session.revision() != self.comments_revision {
            self.comments_revision = self.session.revision();
            self.comments_due = Some(now + Duration::from_secs(1));
        }
        if self.comments_due.is_some_and(|due| now >= due) {
            self.comments_due = None;
            let paths: Vec<PathBuf> = self.session.documents().iter().map(|document| document.path.clone()).collect();
            self.relocate_comment_anchors(&paths);
        }
        if let Some(due) = self.comments_due {
            ui.ctx().request_repaint_after(due - now);
        }
        if self.workspace_dir.is_some() && self.session.project().is_some() {
            // One settle frame after the last input reaches the next checkpoint without waking
            // an idle window every two seconds.
            if ui.ctx().input(|input| !input.events.is_empty()) {
                self.workspace_active = Some(Instant::now());
            }
            if self.workspace_active.is_some_and(|at| at.elapsed() < Duration::from_secs(2)) {
                ui.ctx().request_repaint_after(Duration::from_secs(2));
            }
        }
        if self.pdf.page_count() > 0
            && let Some(page) = self.workspace_pdf_pending.take()
        {
            self.pdf.go_to_page(page);
        }
        if self.pending.is_none() && !self.quit_approved {
            self.autosave_tick(ui.ctx());
        }
        if self.screen == Screen::Gallery {
            if crate::window_chrome::standalone(ui, !self.lifecycle_blocked()) {
                self.request_release(ui.ctx(), Release::Quit);
            }
            self.gallery.show(ui);
            self.show_confirmation(ui.ctx());
            return;
        }
        if self.screen == Screen::Dashboard {
            self.show_dashboard_screen(ui);
            self.sync_settings(ui.ctx());
            return;
        }
        if self.history_view.is_some() {
            self.show_history_screen(ui);
            return;
        }
        if self.presenter.is_some() {
            // Preserve the existing page navigation. Root Escape is arbitrated
            // once, after the root controls, by the captured Presenter owner.
            if !self.lifecycle_blocked() {
                self.presenter_page_keys(ui.ctx());
            }
        } else if !self.lifecycle_blocked() && self.dialogs.open_dialogs().is_empty() {
            let command = ui.ctx().input(|input| input.modifiers.command);
            if !self.dialog_open()
                && !self.palette.is_open()
                && !egui::Popup::is_any_open(ui.ctx())
                && ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::M))
            {
                self.focus_mode = !self.focus_mode;
            } else if command && ui.ctx().input(|input| input.modifiers.shift && input.key_pressed(egui::Key::G)) {
                if self.command_enabled(palette::Command::FindInProject) {
                    self.run_command(ui.ctx(), palette::Command::FindInProject);
                }
            } else if command && ui.ctx().input(|input| input.key_pressed(egui::Key::F)) {
                let replace = ui.ctx().input(|input| input.modifiers.shift);
                let target = if replace { palette::Command::FindReplace } else { palette::Command::Find };
                if self.command_enabled(target) {
                    self.run_command(ui.ctx(), target);
                }
            } else if command && ui.ctx().input(|input| input.key_pressed(egui::Key::S)) {
                let all = ui.ctx().input(|input| input.modifiers.shift);
                self.run_command(ui.ctx(), if all { palette::Command::SaveAll } else { palette::Command::Save });
            // As Overleaf: Ctrl/⌘ Enter compiles, Ctrl/⌘ B and I make the selection bold and
            // italic. The keys are consumed so the editor below does not see them too.
            } else if command && ui.ctx().input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
                if self.command_enabled(palette::Command::Compile) {
                    self.run_command(ui.ctx(), palette::Command::Compile);
                }
            } else if command
                && self.session.active_document().is_some()
                && ui.ctx().input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::B))
            {
                self.apply_format(format::FormatAction::Bold);
            } else if command
                && self.session.active_document().is_some()
                && ui.ctx().input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::I))
            {
                self.apply_format(format::FormatAction::Italic);
            } else if command && ui.ctx().input(|input| input.key_pressed(egui::Key::O)) {
                self.run_command(ui.ctx(), palette::Command::OpenProject);
            // Ctrl+W and Ctrl+K are consumed: egui's text editor would otherwise also delete the
            // previous word or the rest of the line in the same frame.
            } else if command && ui.ctx().input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::W)) {
                self.close_active_tab(ui.ctx());
            } else if command && ui.ctx().input(|input| input.key_pressed(egui::Key::Tab)) {
                let backwards = ui.ctx().input(|input| input.modifiers.shift);
                self.select_relative_tab(if backwards { -1 } else { 1 });
            // Zoom shortcuts follow the menu/palette predicate: no PDF, no zoom change.
            } else if command && ui.ctx().input(|input| input.key_pressed(egui::Key::Equals) || input.key_pressed(egui::Key::Plus)) {
                if self.command_enabled(palette::Command::ZoomIn) {
                    self.run_command(ui.ctx(), palette::Command::ZoomIn);
                }
            } else if command && ui.ctx().input(|input| input.key_pressed(egui::Key::Minus)) {
                if self.command_enabled(palette::Command::ZoomOut) {
                    self.run_command(ui.ctx(), palette::Command::ZoomOut);
                }
            } else if command && ui.ctx().input(|input| input.key_pressed(egui::Key::Num0)) {
                if self.command_enabled(palette::Command::FitWidth) {
                    self.run_command(ui.ctx(), palette::Command::FitWidth);
                }
            } else if command && self.select_numbered_tab(ui.ctx()) {
            } else if command && ui.ctx().input(|input| input.modifiers.shift && input.key_pressed(egui::Key::L)) {
                if self.command_enabled(palette::Command::ShowLog) {
                    self.run_command(ui.ctx(), palette::Command::ShowLog);
                }
            } else if command && ui.ctx().input(|input| input.modifiers.shift && input.key_pressed(egui::Key::P)) {
                if self.command_enabled(palette::Command::ShowPdf) {
                    self.run_command(ui.ctx(), palette::Command::ShowPdf);
                }
            } else if command && ui.ctx().input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
                self.palette.open();
            } else if ui.ctx().input(|input| input.key_pressed(egui::Key::F12)) {
                self.go_to_definition();
            }
        }

        // While a confirmation is open the window behind it is disabled, but not the dialog
        // layer itself: disabling the root `Ui` also faded the dialog's own buttons.
        let blocked = self.pending.is_some() || self.quit_approved;
        ui.scope(|ui| {
            if blocked {
                ui.disable();
            }
            ui.painter().rect_filled(ui.max_rect(), 0.0, theme::tokens(ui).frame);
            self.show_top_bar(ui);
            self.refresh_outline(ui.ctx());
            let pointer_search_target = if !self.focus_mode {
                self.show_project_tabs(ui);
                self.show_status_bar(ui);
                self.show_rail(ui);
                self.show_left_panel(ui)
            } else {
                None
            };
            let pdf_only = !self.focus_mode && self.pane_layout == PaneLayout::PdfOnly;
            let pdf_rect = if !self.focus_mode && !pdf_only { self.show_right_panel(ui) } else { None };
            let editor_fill = theme::tokens(ui).surface;
            let center_fill = if pdf_only && self.right_tab == RightTab::Preview { theme::tokens(ui).canvas } else { editor_fill };
            // The editor's card keeps the gap on both sides: after the file panel (or the rail), and
            // before the PDF's card or the window's edge.
            let center = Frame::new().fill(center_fill).corner_radius(theme::radius::PANE).outer_margin(pane_margin(true, true));
            egui::CentralPanel::default().frame(center).show(ui, |ui| {
                if let Some(error) = &self.recovery_error {
                    ui.colored_label(theme::error(ui), error);
                }
                // Recovery belongs to the open session, not the active file. Keep
                // the existing File menu and confirmation, but expose a route
                // even with all editor tabs closed or in the PDF-only layout.
                if self.session.pending_recovery_count() > 0 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(i18n::t("Unsaved drafts are available in this project."));
                        if components::button(ui, i18n::t("Restore unsaved changes…"), components::Kind::Secondary).clicked() {
                            self.confirm(ui.ctx(), Confirmation::RecoverDrafts);
                        }
                    });
                }
                if pdf_only {
                    self.show_pdf_pane(ui);
                } else {
                    self.show_editor(ui, pointer_search_target.as_ref());
                }
            });
            if let Some(rect) = pdf_rect {
                self.show_sync_buttons(ui.ctx(), rect);
            }
        });
        if self.focus_mode
            && !self.dialog_open()
            && !self.palette.is_open()
            && !egui::Popup::is_any_open(ui.ctx())
            && !self.suggestions.visible()
            && !self.vim
            && widgets::escape_pressed(ui)
        {
            self.focus_mode = false;
            ui.ctx().request_repaint();
        }
        self.import_dropped_files(ui.ctx());
        self.show_toast(ui.ctx());
        if self.pending.is_none() && !self.quit_approved {
            self.show_palette(ui.ctx());
            self.show_spelling(ui.ctx());
            self.show_doi_window(ui.ctx());
            self.show_discover_window(ui.ctx());
            self.show_zotero_window(ui.ctx());
            self.show_bib_import_window(ui.ctx());
            self.show_bib_editor(ui.ctx());
            self.show_cite_window(ui.ctx());
            self.show_diagnostic_help(ui.ctx());
            self.show_rewrite(ui.ctx());
            self.poll_ai_agent(ui.ctx());
            self.show_file_action(ui.ctx());
            self.show_setup(ui.ctx());
            // The modal layer also blocks background widgets for one pass after dismissal.
            if let Some(id) = self.restore_focus.take() {
                ui.ctx().memory_mut(|memory| memory.request_focus(id));
                ui.ctx().request_repaint();
            }
        }
        self.show_confirmation(ui.ctx());
        self.show_dialogs(ui);
        self.checkpoint_recovery(ui.ctx());
        self.sync_settings(ui.ctx());
    }
}

/// The outer margin of a pane card: the gap (`size::UNIT`) on the sides asked for and above the
/// status bar, none under the top bar, which the cards meet directly.
pub(crate) fn pane_margin(left: bool, right: bool) -> Margin {
    let gap = theme::size::UNIT as i8;
    Margin { left: if left { gap } else { 0 }, right: if right { gap } else { 0 }, top: 0, bottom: gap }
}
