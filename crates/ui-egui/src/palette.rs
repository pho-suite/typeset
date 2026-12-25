//! The command palette (`Ctrl+K`, `⌘K` on macOS): one field that finds a command or a project
//! file. ↑/↓ choose, Enter runs, Escape or a click outside closes. Built from the kit (raised
//! surface, rows, menu headings) until the app adopts craft-ui's command registry.

use std::path::PathBuf;

use egui::{Key, RichText};

use crate::{components, i18n, icons, theme, widgets};

/// What the palette can run. The app maps each to the same method its menu item calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Compile,
    CancelBuild,
    Save,
    SaveAll,
    Find,
    FindReplace,
    FindInProject,
    ShowPdf,
    ShowLog,
    OpenProject,
    NewFromTemplate,
    AiAgent,
    Settings,
    History,
    WordCount,
    CheckSpelling,
    DownloadSource,
    ExportPdf,
    ZoomIn,
    ZoomOut,
    FitWidth,
    Dashboard,
}

#[allow(dead_code)]
impl Command {
    pub(crate) const ALL: &'static [Command] = &[
        Command::Compile,
        Command::CancelBuild,
        Command::Save,
        Command::SaveAll,
        Command::Find,
        Command::FindReplace,
        Command::FindInProject,
        Command::ShowPdf,
        Command::ShowLog,
        Command::OpenProject,
        Command::NewFromTemplate,
        Command::AiAgent,
        Command::Settings,
        Command::History,
        Command::WordCount,
        Command::CheckSpelling,
        Command::DownloadSource,
        Command::ExportPdf,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::FitWidth,
        Command::Dashboard,
    ];

    /// Stable dotted id for shortcuts, menus and UI JSON callers. Engine-backed ids
    /// match `pho_typeset_engine::commands()`; UI-only ids use the `ui.` namespace.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Command::Compile => "build.run",
            Command::CancelBuild => "build.cancel",
            Command::Save => "file.save",
            Command::SaveAll => "file.save_all",
            Command::Find => "editor.find",
            Command::FindReplace => "editor.replace",
            Command::FindInProject => "project.search",
            Command::ShowPdf => "ui.show_pdf",
            Command::ShowLog => "ui.show_log",
            Command::OpenProject => "project.open",
            Command::NewFromTemplate => "ui.new_from_template",
            Command::AiAgent => "ui.ai_agent",
            Command::Settings => "ui.settings",
            Command::History => "ui.history",
            Command::WordCount => "document.stats",
            Command::CheckSpelling => "spell.check",
            Command::DownloadSource => "project.export_zip",
            Command::ExportPdf => "ui.export_pdf",
            Command::ZoomIn => "ui.zoom_in",
            Command::ZoomOut => "ui.zoom_out",
            Command::FitWidth => "ui.fit_width",
            Command::Dashboard => "ui.dashboard",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|command| command.id() == id)
    }

    /// Accepts a bare id or `{"id":"..."}` JSON.
    pub(crate) fn from_json(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Some(command) = Self::from_id(text) {
            return Some(command);
        }
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let id = match &value {
            serde_json::Value::String(id) => Some(id.as_str()),
            serde_json::Value::Object(map) => map.get("id").and_then(serde_json::Value::as_str),
            _ => None,
        }?;
        Self::from_id(id)
    }

    pub(crate) fn as_json(self) -> String {
        serde_json::json!({ "id": self.id() }).to_string()
    }
}

/// One command row: what it runs, its label, its shortcut and whether it can run now.
pub(crate) struct Entry {
    pub command: Command,
    pub label: &'static str,
    pub shortcut: Option<String>,
    pub enabled: bool,
}

/// What the user picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    Command(Command),
    File(PathBuf),
}

/// How many rows the palette shows before its list scrolls.
const SHOWN: usize = 12;
/// How many matches it lists at most (every command, and the best of many files).
const LISTED: usize = 200;

#[derive(Default)]
pub(crate) struct Palette {
    open: bool,
    query: String,
    selected: usize,
    focus: bool,
    opening_frame: Option<u64>,
}

/// Whether every word of `query` appears in `text`, ignoring case; prefix matches rank first.
fn rank(query: &str, text: &str) -> Option<u8> {
    let text = text.to_lowercase();
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if !words.iter().all(|word| text.contains(word.as_str())) {
        return None;
    }
    Some(if words.first().is_none_or(|first| text.starts_with(first.as_str())) { 0 } else { 1 })
}

impl Palette {
    pub(crate) fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus = true;
        self.opening_frame = None;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// The rows matching the query: enabled commands first, then files, each in rank order.
    fn matches(&self, commands: &[Entry], files: &[(PathBuf, String)]) -> Vec<(Pick, String, Option<String>)> {
        let mut found: Vec<(u8, usize, Pick, String, Option<String>)> = Vec::new();
        for entry in commands.iter().filter(|entry| entry.enabled) {
            let label = i18n::t(entry.label);
            if let Some(rank) = rank(&self.query, label).or_else(|| rank(&self.query, entry.command.id())) {
                found.push((rank, 0, Pick::Command(entry.command), label.to_owned(), entry.shortcut.clone()));
            }
        }
        // Files only once something is typed, so an empty palette reads as the command list.
        if !self.query.trim().is_empty() {
            for (path, relative) in files {
                if let Some(rank) = rank(&self.query, relative) {
                    found.push((rank, 1, Pick::File(path.clone()), relative.clone(), None));
                }
            }
        }
        found.sort_by_key(|(rank, group, ..)| (*group, *rank));
        found.into_iter().take(LISTED).map(|(_, _, pick, label, shortcut)| (pick, label, shortcut)).collect()
    }

    /// Shows the palette when open; returns what was picked this frame.
    pub(crate) fn show(&mut self, ctx: &egui::Context, commands: &[Entry], files: &[(PathBuf, String)]) -> Option<Pick> {
        if !self.open {
            return None;
        }
        // The View menu opens us before this layer is drawn. Its opening
        // pointer click is outside the palette itself, but must not dismiss
        // it. Keep this exception for the entire opening frame, including
        // egui's repeated layout passes, never for a later click.
        let frame = ctx.cumulative_frame_nr();
        let opening = *self.opening_frame.get_or_insert(frame) == frame;
        let rows = self.matches(commands, files);
        self.selected = self.selected.min(rows.len().saturating_sub(1));
        let mut picked = None;
        let mut close = false;
        let tokens = theme::tokens_ctx(ctx);
        let area = egui::Area::new(egui::Id::unique("pho-typeset-palette"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, theme::size::TOP_BAR + theme::spacing::XXL))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(tokens.raised)
                    .stroke(egui::Stroke::new(1.0, tokens.separator))
                    .corner_radius(theme::radius::DIALOG)
                    .shadow(theme::elevation::dialog(ui.visuals().dark_mode))
                    .inner_margin(egui::Margin::same(theme::spacing::SM as i8))
                    .show(ui, |ui| {
                        ui.set_width(560.0);
                        // List keys work while the field keeps the focus.
                        let (down, up, enter) = ui.input_mut(|input| {
                            (
                                input.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                                input.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                                input.consume_key(egui::Modifiers::NONE, Key::Enter),
                            )
                        });
                        // craft-ui keeps a focused text field's Escape from the window, so the palette
                        // also asks whether an Escape was pressed at all this pass; it is the top layer.
                        if widgets::escape_pressed(ui) || pho_ui::runtime::keys::escape_mods(ui.ctx()).is_some() {
                            close = true;
                        }
                        if down {
                            self.selected = (self.selected + 1).min(rows.len().saturating_sub(1));
                        }
                        if up {
                            self.selected = self.selected.saturating_sub(1);
                        }
                        // An egui Area's first sizing pass is not a live
                        // focus stop. Keep the one-shot request for the first
                        // actual pass instead of silently consuming it there.
                        // Do not keep stealing focus after that initial pass.
                        let request_focus = !ui.is_sizing_pass() && std::mem::take(&mut self.focus);
                        let field = components::field(
                            ui,
                            i18n::t("Command palette"),
                            &mut self.query,
                            components::FieldOptions {
                                search: true,
                                placeholder: Some(i18n::t("Type a command or a file name")),
                                fill: true,
                                focus: request_focus,
                                ..Default::default()
                            },
                        );
                        if field.changed {
                            self.selected = 0;
                        }
                        if enter && let Some((pick, ..)) = rows.get(self.selected) {
                            picked = Some(pick.clone());
                        }
                        ui.add_space(theme::spacing::XS);
                        if rows.is_empty() {
                            ui.label(RichText::new(i18n::t("No command or file matches.")).color(tokens.text_secondary));
                        }
                        ui.spacing_mut().item_spacing.y = 0.0;
                        // Every match is listed; past twelve rows the list scrolls, and the row
                        // chosen with the arrow keys stays in view.
                        let row_height = theme::size::CONTROL;
                        let moved = up || down;
                        egui::ScrollArea::vertical().id_salt("palette-rows").max_height(row_height * SHOWN as f32 + 2.0 * row_height).show(
                            ui,
                            |ui| {
                                let mut group = None;
                                for (index, (pick, label, shortcut)) in rows.iter().enumerate() {
                                    let is_file = matches!(pick, Pick::File(_));
                                    if group != Some(is_file) {
                                        group = Some(is_file);
                                        components::menu_heading(ui, if is_file { i18n::t("Files") } else { i18n::t("Commands") });
                                    }
                                    // Files carry the file icon; commands are plain rows, their shortcut at the end.
                                    let mut row = widgets::Row::new(label).selected(index == self.selected).trailing(96.0);
                                    if is_file {
                                        row = row.icon(icons::FILE);
                                    }
                                    let shown = widgets::row(ui, row);
                                    if let Some(shortcut) = shortcut {
                                        widgets::overlay(ui, shown.after_text, |ui| {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(RichText::new(shortcut).small().color(tokens.text_secondary));
                                            });
                                        });
                                    }
                                    if moved && index == self.selected {
                                        shown.response.scroll_to_me(None);
                                    }
                                    if shown.response.clicked() {
                                        picked = Some(pick.clone());
                                    }
                                }
                            },
                        );
                    });
            });
        // A subsequent click outside the palette closes it.
        if !opening && ctx.input(|input| input.pointer.any_click()) && !area.response.contains_pointer() && picked.is_none() {
            close = true;
        }
        if picked.is_some() || close {
            self.open = false;
        }
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(command: Command, label: &'static str) -> Entry {
        Entry { command, label, shortcut: None, enabled: true }
    }

    #[test]
    fn ranks_commands_before_files_and_prefix_matches_first() {
        let mut palette = Palette::default();
        palette.open();
        let commands = [entry(Command::Save, "Save"), entry(Command::SaveAll, "Save all"), entry(Command::WordCount, "Word count")];
        let files = vec![(PathBuf::from("/p/save.tex"), "save.tex".to_owned()), (PathBuf::from("/p/main.tex"), "main.tex".to_owned())];
        // Empty: every enabled command, no files.
        assert_eq!(palette.matches(&commands, &files).len(), 3);
        palette.query = "save".into();
        let found: Vec<Pick> = palette.matches(&commands, &files).into_iter().map(|(pick, ..)| pick).collect();
        assert_eq!(found, [Pick::Command(Command::Save), Pick::Command(Command::SaveAll), Pick::File(PathBuf::from("/p/save.tex"))]);
        // Every word must match, in any order.
        palette.query = "count word".into();
        assert_eq!(palette.matches(&commands, &files).len(), 1);
        // A disabled command is not offered.
        let disabled = [Entry { enabled: false, ..entry(Command::Save, "Save") }];
        palette.query.clear();
        assert!(palette.matches(&disabled, &files).is_empty());
    }

    #[test]
    fn keys_choose_and_run_a_row_and_escape_closes() {
        crate::icons::install();
        let ctx = crate::fonts::test_context();
        let mut palette = Palette::default();
        let commands = [entry(Command::Save, "Save"), entry(Command::WordCount, "Word count")];
        let key = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        let frame = |palette: &mut Palette, events: Vec<egui::Event>| {
            crate::fonts::pho_input(&ctx);
            let mut picked = None;
            let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| picked = palette.show(ui.ctx(), &commands, &[]));
            output.textures_delta.clear();
            picked
        };
        frame(&mut palette, vec![]);
        palette.open();
        frame(&mut palette, vec![]);
        frame(&mut palette, vec![key(Key::ArrowDown, true), key(Key::ArrowDown, false)]);
        let picked = frame(&mut palette, vec![key(Key::Enter, true), key(Key::Enter, false)]);
        assert_eq!(picked, Some(Pick::Command(Command::WordCount)));
        assert!(!palette.is_open());
        palette.open();
        frame(&mut palette, vec![]);
        frame(&mut palette, vec![key(Key::Escape, true), key(Key::Escape, false)]);
        assert!(!palette.is_open());
        // Opening puts the keyboard in the field: typing goes straight to the query.
        palette.open();
        frame(&mut palette, vec![]);
        frame(&mut palette, vec![egui::Event::Text("word".into())]);
        assert_eq!(palette.query, "word");
    }

    #[test]
    fn command_ids_are_unique_and_json_roundtrips() {
        let mut ids: Vec<&str> = Command::ALL.iter().map(|command| command.id()).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count);
        for command in Command::ALL {
            assert_eq!(Command::from_id(command.id()), Some(*command));
            assert_eq!(Command::from_json(&command.as_json()), Some(*command));
        }
        assert_eq!(Command::from_json("  file.save  "), Some(Command::Save));
        assert_eq!(Command::from_json("{\"id\":\"ui.zoom_in\"}"), Some(Command::ZoomIn));
        assert_eq!(Command::from_json("unknown"), None);
        assert_eq!(Command::from_json("{not json"), None);
    }

    #[test]
    fn engine_backed_palette_ids_exist_in_the_engine_catalog() {
        let engine: Vec<&str> = pho_typeset_engine::commands().iter().map(|(id, _)| *id).collect();
        for command in Command::ALL {
            let id = command.id();
            assert!(id.starts_with("ui.") || engine.contains(&id), "palette id `{id}` is neither UI-namespaced nor an engine command");
        }
    }
}
