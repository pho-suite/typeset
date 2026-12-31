//! The source editor pane: its toolbar, the two editors, formatting commands and spelling.

use super::*;

/// Only a complete, consistent typed readable dirty/changed row with
/// explicit false suppresses the prior warning. Legacy/malformed replies
/// retain the existing conservative dirty-change behavior.
fn known_no_dirty_external_conflict(row: &serde_json::Value) -> bool {
    row["dirty"].as_bool() == Some(true)
        && row["changed"].as_bool() == Some(true)
        && row["deleted"].as_bool() == Some(false)
        && row["unreadable"].as_bool() == Some(false)
        && row["dirty_conflict"].as_bool() == Some(false)
}

#[cfg(test)]
#[test]
fn r2_external_warning_requires_typed_false_to_suppress_legacy_warning() {
    use serde_json::json;
    let valid = json!({"index":0,"path":"synthetic.tex","dirty":true,"changed":true,
        "deleted":false,"unreadable":false,"dirty_conflict":false});
    assert!(known_no_dirty_external_conflict(&valid));
    // Missing legacy/readability fields, a missing new field, contradictory
    // flags and non-boolean values never establish a safe suppression.
    for (key, expected) in [("dirty", true), ("changed", true), ("deleted", false), ("unreadable", false), ("dirty_conflict", false)] {
        let mut missing = valid.clone();
        missing.as_object_mut().unwrap().remove(key);
        assert!(!known_no_dirty_external_conflict(&missing), "missing {key}");
        for value in [json!(null), json!("false"), json!("true"), json!(0), json!(1), json!({}), json!([]), json!(!expected)] {
            let mut malformed = valid.clone();
            malformed[key] = value;
            assert!(!known_no_dirty_external_conflict(&malformed), "invalid/contradictory {key}: {malformed}");
        }
    }
}

/// Measurements are logical points from the existing faces. A group either fits whole or
/// falls into More; no measurements register a second input/AccessKit target.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EditorToolbarWidths {
    pub(crate) icon: f32,
    pub(crate) heading: f32,
    pub(crate) switch_min: f32,
    pub(crate) switch_preferred: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct EditorToolbarPlan {
    pub(crate) heading: bool,
    pub(crate) emphasis: bool,
    pub(crate) settings: bool,
    pub(crate) lists: bool,
    pub(crate) math: bool,
    pub(crate) references: bool,
    pub(crate) media: bool,
    pub(crate) two_rows: bool,
}

impl EditorToolbarWidths {
    fn core(self, switch: f32) -> f32 {
        // [Undo Redo More] [Code|Visual Find], with the existing 4-point item gaps.
        // Leave a little logical rounding slack when admitting a whole group.
        4.0 * self.icon + switch + 4.0 * theme::spacing::XS + 2.0
    }

    pub(crate) fn preferred_core(self) -> f32 {
        self.core(self.switch_preferred)
    }

    pub(crate) fn minimum_core(self) -> f32 {
        self.core(self.switch_min)
    }

    pub(crate) fn increments(self, typst: bool) -> [f32; 7] {
        let separator = theme::spacing::SM + 1.0; // theme::vrule's actual allocation.
        let gap = theme::spacing::XS;
        let icons = |count: usize| count as f32 * self.icon + separator + (count + 1) as f32 * gap;
        [
            self.heading + separator + 2.0 * gap,
            icons(2),
            icons(1),
            icons(2),
            icons(toolbar_insert_items(ToolbarInsertGroup::Math, typst).count()),
            icons(toolbar_insert_items(ToolbarInsertGroup::References, typst).count()),
            icons(toolbar_insert_items(ToolbarInsertGroup::Media, typst).count()),
        ]
    }

    pub(crate) fn full_width(self, typst: bool) -> f32 {
        // No More button (and its item gap) is needed once every group fits.
        self.preferred_core() - self.icon - theme::spacing::XS + self.increments(typst).iter().sum::<f32>()
    }
}

impl EditorToolbarPlan {
    fn full() -> Self {
        Self { heading: true, emphasis: true, settings: true, lists: true, math: true, references: true, media: true, two_rows: false }
    }

    pub(crate) fn more(self) -> bool {
        !(self.heading && self.emphasis && self.lists && self.math && self.references && self.media)
    }
}

/// Reserve the mode selector and Find before allocating optional controls. Admission is a
/// monotonic prefix of complete groups in priority order, independent of the previous frame.
pub(crate) fn editor_toolbar_plan(width: f32, widths: EditorToolbarWidths, typst: bool) -> EditorToolbarPlan {
    if width >= widths.full_width(typst) {
        return EditorToolbarPlan::full();
    }
    if width < widths.minimum_core() {
        return EditorToolbarPlan { two_rows: true, ..Default::default() };
    }
    let mut remaining = width - widths.preferred_core();
    let mut plan = EditorToolbarPlan::default();
    for (enabled, cost) in
        [&mut plan.heading, &mut plan.emphasis, &mut plan.settings, &mut plan.lists, &mut plan.math, &mut plan.references, &mut plan.media]
            .into_iter()
            .zip(widths.increments(typst))
    {
        if remaining < cost {
            break;
        }
        *enabled = true;
        remaining -= cost;
    }
    plan
}

#[derive(Clone, Copy)]
enum ToolbarIntent {
    Undo(bool),
    Format(format::FormatAction),
    Insert(&'static str),
    Symbol,
    Citation,
    Command(palette::Command),
    Mode(EditorMode),
}

#[derive(Clone, Copy)]
enum ToolbarInsertGroup {
    Math,
    References,
    Media,
}

impl ToolbarInsertGroup {
    const ALL: [Self; 3] = [Self::Math, Self::References, Self::Media];

    fn index(self) -> usize {
        match self {
            Self::Math => 0,
            Self::References => 1,
            Self::Media => 2,
        }
    }

    fn direct(self, plan: EditorToolbarPlan) -> bool {
        match self {
            Self::Math => plan.math,
            Self::References => plan.references,
            Self::Media => plan.media,
        }
    }
}

#[derive(Clone, Copy)]
struct ToolbarInsertItem {
    key: &'static str,
    overflow_key: &'static str,
    icon: &'static str,
    label: &'static str,
    enabled: bool,
    intent: ToolbarIntent,
}

/// One catalog for the direct controls and their existing More routes.
/// In particular Typst has no Symbol action and Citation remains disabled.
fn toolbar_insert_items(group: ToolbarInsertGroup, typst: bool) -> impl Iterator<Item = ToolbarInsertItem> {
    let item = |key, overflow_key, icon, label, enabled, intent| ToolbarInsertItem { key, overflow_key, icon, label, enabled, intent };
    match group {
        ToolbarInsertGroup::Math => [
            Some(item("math", "more-math", icons::MATH, "Math", true, ToolbarIntent::Format(format::FormatAction::Math))),
            (!typst).then_some(item("symbol", "more-symbol", icons::FONT_SYMBOL, "Symbol", true, ToolbarIntent::Symbol)),
            None,
        ],
        ToolbarInsertGroup::References => [
            Some(item("link", "more-link", icons::LINK, "Link", true, ToolbarIntent::Format(format::FormatAction::Link))),
            Some(item(
                "cross-reference",
                "more-cross-reference",
                icons::CROSS_REFERENCE,
                "Cross reference",
                true,
                ToolbarIntent::Format(format::FormatAction::CrossReference),
            )),
            Some(item("cite", "more-cite", icons::CITE, "Citation", !typst, ToolbarIntent::Citation)),
        ],
        ToolbarInsertGroup::Media => [
            Some(item(
                "figure",
                "more-figure",
                icons::FILE_IMAGE,
                "Figure",
                true,
                ToolbarIntent::Insert(if typst { TYPST_FIGURE } else { LATEX_FIGURE }),
            )),
            Some(item("table", "more-table", icons::TABLE, "Table", true, ToolbarIntent::Insert(if typst { TYPST_TABLE } else { LATEX_TABLE }))),
            None,
        ],
    }
    .into_iter()
    .flatten()
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ToolbarOwner {
    project: Option<PathBuf>,
    document: Option<PathBuf>,
    typst: bool,
}

#[derive(Clone, Copy)]
struct OwnedToolbarPopup {
    id: egui::Id,
    opener: egui::Id,
}

impl OwnedToolbarPopup {
    fn new(response: &egui::Response) -> Self {
        Self { id: egui::Popup::default_response_id(response), opener: response.id }
    }
}

#[derive(Clone)]
struct ToolbarPopups {
    plan: EditorToolbarPlan,
    owner: ToolbarOwner,
    heading: Option<OwnedToolbarPopup>,
    more: Option<OwnedToolbarPopup>,
    popup_generation: u64,
    more_generation: u64,
    direct_generations: [u64; 3],
    generation_exhausted: bool,
}

impl ToolbarPopups {
    fn advance_generations(&mut self, plan: EditorToolbarPlan, owner_changed: bool) {
        // Retire each changed identity without recycling any live target. If a
        // counter runs out, the toolbar stays disabled for this stored state.
        let advance = |generation: &mut u64, exhausted: &mut bool| {
            if *exhausted {
                return;
            }
            if let Some(next) = generation.checked_add(1) {
                *generation = next;
            } else {
                *exhausted = true;
            }
        };
        if owner_changed || self.plan != plan {
            advance(&mut self.popup_generation, &mut self.generation_exhausted);
        }
        if self.plan.more() != plan.more() {
            advance(&mut self.more_generation, &mut self.generation_exhausted);
        }
        for group in ToolbarInsertGroup::ALL {
            if owner_changed || group.direct(self.plan) != group.direct(plan) {
                advance(&mut self.direct_generations[group.index()], &mut self.generation_exhausted);
            }
        }
    }

    fn action_scope(&self, popup: egui::Id) -> egui::Id {
        // A delayed accessibility request for an old popup cannot select an
        // action in a new partition or another project's/active file's popup.
        popup.with(("editor-toolbar-actions", self.plan, &self.owner, self.popup_generation))
    }
}

struct ToolbarFrame {
    intent: Option<ToolbarIntent>,
    popups: ToolbarPopups,
    transitioning_popup: bool,
    return_focus: Option<egui::Id>,
}

impl ToolbarFrame {
    fn restore_popup_focus(&mut self, ui: &Ui, opener: &egui::Response) {
        // Restore only the actual registered opener of the popup explicitly
        // cancelled by Escape, after that component has registered its stop.
        // Craft's public focus request understands its keyboard/AT ownership.
        if self.return_focus == Some(opener.id) && opener.enabled() {
            self.return_focus = None;
            pho_ui::runtime::focus::request(ui.ctx(), pho_ui::runtime::focus::FocusTarget::Id(opener.id));
        }
    }

    fn choose(&mut self, ui: &Ui, intent: ToolbarIntent, focused: bool) -> bool {
        // One editor-toolbar action per frame. In particular, a stale click from a popup
        // whose partition changed while resizing must not edit the newly laid-out editor.
        if self.popups.generation_exhausted || self.transitioning_popup || self.intent.is_some() {
            return false;
        }
        if focused {
            // Only an actually activated focused toolbar control owns its keyboard text
            // companion when a handler returns focus to the editor in this same frame.
            crate::review_panel::consume_activation_text(ui);
        }
        self.intent = Some(intent);
        true
    }

    fn icon(&mut self, ui: &mut Ui, key: &str, icon: &'static str, label: &'static str, enabled: bool, intent: ToolbarIntent) -> bool {
        let id = ui.make_persistent_id(("editor-toolbar", key));
        self.icon_with_id(ui, id, icon, label, enabled, intent)
    }

    fn icon_with_id(&mut self, ui: &mut Ui, id: egui::Id, icon: &'static str, label: &'static str, enabled: bool, intent: ToolbarIntent) -> bool {
        let button = icons::toolbar_icon_button(ui, id, icon, i18n::t(label), enabled);
        button.clicked() && self.choose(ui, intent, button.response.has_focus())
    }
}

#[cfg(test)]
#[test]
fn toolbar_generation_exhaustion_permanently_rejects_actions() {
    for exhausted_index in 0..5 {
        let mut previous = ToolbarPopups {
            plan: EditorToolbarPlan::default(),
            owner: ToolbarOwner { project: None, document: None, typst: false },
            heading: None,
            more: None,
            popup_generation: if exhausted_index == 0 { u64::MAX - 1 } else { 0 },
            more_generation: if exhausted_index == 1 { u64::MAX - 1 } else { 0 },
            direct_generations: std::array::from_fn(|index| if exhausted_index == index + 2 { u64::MAX - 1 } else { 0 }),
            generation_exhausted: false,
        };
        let full = EditorToolbarPlan::full();
        let empty = previous.plan;
        previous.advance_generations(full, false);
        assert!(!previous.generation_exhausted, "the final distinct generation is still valid");
        previous.plan = full;
        previous.advance_generations(empty, false);
        assert!(previous.generation_exhausted, "generation {exhausted_index} must fail closed");
        let frozen = (previous.popup_generation, previous.more_generation, previous.direct_generations);
        previous.plan = empty;
        previous.advance_generations(full, true);
        assert_eq!(frozen, (previous.popup_generation, previous.more_generation, previous.direct_generations));
        assert!(previous.generation_exhausted, "a new owner or partition cannot revive an exhausted target");
        let mut frame = ToolbarFrame { intent: None, popups: previous, transitioning_popup: false, return_focus: None };
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(!frame.choose(ui, ToolbarIntent::Undo(false), false));
            assert!(!frame.choose(ui, ToolbarIntent::Symbol, true));
        });
        assert!(frame.intent.is_none(), "even a stale activation must not dispatch an action");
        // This headless activation assertion does not submit textures to a renderer.
        output.textures_delta.clear();
    }
}

#[derive(Clone, Copy)]
struct EditorPopupWidth {
    inner: f32,
    outer: f32,
}

/// Only these two owned menus need a width fitted to their existing content.
/// The generic menu row still takes its normal available width; the current
/// toolbar's popup rows and icon strip get a local measured room.
fn editor_popup_width(ui: &Ui, plan: EditorToolbarPlan, typst: bool, heading_only: bool) -> EditorPopupWidth {
    let measure = |text: egui::WidgetText, style| text.into_galley(ui, None, f32::INFINITY, style).size().x;
    let gap = theme::spacing::SM;
    // Match components::menu_row: mark column (8 + 14 + 8), label,
    // trailing 8 and a distinct gap before any Small shortcut galley.
    let row = |label: &str, shortcut: Option<&str>| {
        let text = measure(egui::WidgetText::from(label), egui::TextStyle::Body);
        let keys = shortcut.map_or(0.0, |key| gap + measure(egui::RichText::new(key).small().into(), egui::TextStyle::Small));
        text + 3.0 * gap + 14.0 + keys + 2.0
    };
    let mut preferred = 200.0_f32;
    if heading_only || !plan.heading {
        for label in format::HEADING_LABELS {
            preferred = preferred.max(row(i18n::t(label), None));
        }
        if !heading_only {
            let header = measure(egui::RichText::new(i18n::t("Section heading level")).small().into(), egui::TextStyle::Small);
            preferred = preferred.max(header + theme::size::PAD + gap);
        }
    }
    let style = ui.ctx().global_style();
    if !heading_only {
        if !plan.emphasis {
            for (label, key) in [("Bold", "B"), ("Italic", "I")] {
                preferred = preferred.max(row(i18n::t(label), Some(&components::chord(key))));
            }
        }
        let count = ToolbarInsertGroup::ALL
            .into_iter()
            .filter(|group| !group.direct(plan))
            .map(|group| toolbar_insert_items(group, typst).count())
            .sum::<usize>()
            + if plan.lists { 0 } else { 2 };
        let strip = count as f32 * icons::toolbar_icon_width(ui) + count.saturating_sub(1) as f32 * style.spacing.item_spacing.x;
        preferred = preferred.max(strip);
    }
    // Popup::width is the Area's initial outer width. Also set the
    // content width when shown so a cached old wide Area cannot keep
    // stretching rows to 600 points. Keep the wrapper in the viewport;
    // on an exceptionally narrow viewport the existing icon strip wraps.
    let margins = egui::Frame::popup(&style).total_margin().sum().x;
    let available = (ui.ctx().content_rect().width() - margins - 1.0).max(1.0);
    let inner = preferred.ceil().min(available);
    EditorPopupWidth { inner, outer: inner + margins }
}

fn editor_toolbar_left(ui: &mut Ui, typst: bool, can_cite: bool, frame: &mut ToolbarFrame) {
    let plan = frame.popups.plan;
    frame.icon(ui, "undo", icons::UNDO, "Undo", true, ToolbarIntent::Undo(false));
    frame.icon(ui, "redo", icons::REDO, "Redo", true, ToolbarIntent::Undo(true));
    if plan.heading {
        theme::vrule(ui);
        let id = ui.make_persistent_id(("editor-toolbar", "heading"));
        let heading = components::toolbar_menu_button(ui, id, "H");
        heading.response.clone().on_hover_text(i18n::t("Section heading level"));
        let popup = OwnedToolbarPopup::new(&heading.response);
        frame.popups.heading = Some(popup);
        frame.restore_popup_focus(ui, &heading.response);
        let action_scope = frame.popups.action_scope(popup.id);
        if !frame.transitioning_popup {
            if heading.clicked() && heading.response.has_focus() {
                crate::review_panel::consume_activation_text(ui);
            }
            let width = editor_popup_width(ui, plan, typst, true);
            components::menu_for(&heading).width(width.outer).show(|ui| {
                ui.set_width(width.inner);
                if let Some(action) = heading_menu_inner(ui, Some(action_scope)) {
                    frame.choose(ui, ToolbarIntent::Format(action), false);
                }
            });
        }
    }
    if plan.emphasis {
        theme::vrule(ui);
        frame.icon(ui, "bold", icons::BOLD, "Bold", true, ToolbarIntent::Format(format::FormatAction::Bold));
        frame.icon(ui, "italic", icons::ITALIC, "Italic", true, ToolbarIntent::Format(format::FormatAction::Italic));
    }
    if plan.lists {
        theme::vrule(ui);
        frame.icon(ui, "bullet", icons::LIST, "Bullet list", true, ToolbarIntent::Format(format::FormatAction::BulletList));
        frame.icon(ui, "numbered", icons::LIST_NUMBERED, "Numbered list", true, ToolbarIntent::Format(format::FormatAction::NumberedList));
    }
    for group in ToolbarInsertGroup::ALL {
        if group.direct(plan) {
            theme::vrule(ui);
            for item in toolbar_insert_items(group, typst) {
                let id = ui.make_persistent_id(("editor-toolbar", item.key, frame.popups.direct_generations[group.index()]));
                let enabled = item.enabled && (!matches!(&item.intent, ToolbarIntent::Citation) || can_cite);
                frame.icon_with_id(ui, id, item.icon, item.label, enabled, item.intent);
            }
        }
    }
    if !plan.more() {
        return;
    }
    // Keep the existing opener identity while More remains visible. Once
    // removed, a later More is not the same held pointer or delayed AT target.
    let id = if frame.popups.more_generation == 0 {
        ui.make_persistent_id(("editor-toolbar", "more"))
    } else {
        ui.make_persistent_id(("editor-toolbar", "more", frame.popups.more_generation))
    };
    let more = icons::toolbar_icon_button(ui, id, icons::MORE, i18n::t("More editor toolbar items"), true);
    let popup = OwnedToolbarPopup::new(&more.response);
    frame.popups.more = Some(popup);
    frame.restore_popup_focus(ui, &more.response);
    let action_scope = frame.popups.action_scope(popup.id);
    if frame.transitioning_popup {
        return;
    }
    if more.clicked() && more.response.has_focus() {
        crate::review_panel::consume_activation_text(ui);
    }
    let width = editor_popup_width(ui, plan, typst, false);
    components::menu_for(&more).width(width.outer).show(|ui| {
        ui.set_width(width.inner);
        if !plan.heading {
            // Never nest an independent Heading popup inside More: egui would close More.
            components::menu_heading(ui, i18n::t("Section heading level"));
            if let Some(action) = heading_menu_inner(ui, Some(action_scope)) {
                frame.choose(ui, ToolbarIntent::Format(action), false);
            }
            components::menu_separator(ui);
        }
        if !plan.emphasis {
            for (id, label, action, key) in
                [("bold", "Bold", format::FormatAction::Bold, "B"), ("italic", "Italic", format::FormatAction::Italic, "I")]
            {
                let response = components::toolbar_menu_item(ui, action_scope.with(id), i18n::t(label), Some(&components::chord(key)));
                if response.clicked() && frame.choose(ui, ToolbarIntent::Format(action), response.has_focus()) {
                    ui.close();
                }
            }
            components::menu_separator(ui);
        }
        ui.horizontal_wrapped(|ui| {
            // Only groups that did not fit appear in the overflow. The
            // same catalog supplies every promoted action without duplicates.
            let mut item = |ui: &mut Ui, key, icon, label, enabled, intent| {
                if frame.icon_with_id(ui, action_scope.with(key), icon, label, enabled, intent) {
                    ui.close();
                }
            };
            for group in ToolbarInsertGroup::ALL {
                if !group.direct(plan) {
                    for entry in toolbar_insert_items(group, typst) {
                        let enabled = entry.enabled && (!matches!(&entry.intent, ToolbarIntent::Citation) || can_cite);
                        item(ui, entry.overflow_key, entry.icon, entry.label, enabled, entry.intent);
                    }
                }
            }
            if !plan.lists {
                item(ui, "more-bullet", icons::LIST, "Bullet list", true, ToolbarIntent::Format(format::FormatAction::BulletList));
                item(ui, "more-numbered", icons::LIST_NUMBERED, "Numbered list", true, ToolbarIntent::Format(format::FormatAction::NumberedList));
            }
        });
    });
}

impl PhoTypesetApp {
    /// The buffer was replaced or kept after an external change: old undo must not restore it.
    pub(crate) fn reset_editor_after_disk_change(&mut self, ctx: &egui::Context, path: PathBuf) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(("external-reload", &path)), true));
        if let Some((editor_path, id)) = &self.editor_id
            && *editor_path == path
        {
            egui::text_edit::TextEditState::default().store(ctx, *id);
        }
        self.visual_editor.forget_document(&path);
        if let Some(editor) = self.line_editor.as_mut() {
            editor.forget_document(&path);
        }
        self.selection = None;
        self.search.invalidate_match();
        self.activate_document();
    }

    pub(crate) fn resolve_conflict(&mut self, ctx: &egui::Context, theirs: &str, action: dialogs::ConflictAction) {
        let Some(path) = self.session.active_document().map(|document| document.path.clone()) else { return };
        if action == dialogs::ConflictAction::Merge {
            match self.session.execute("file.merge_preview", &serde_json::json!({})) {
                Ok(value) => {
                    self.dialogs.open(dialogs::AppDialog::MergePreview {
                        merged: value["merged"].as_str().unwrap_or_default().to_owned(),
                        conflict: value["conflict"] == true,
                        token: value["token"].as_u64().unwrap_or_default(),
                    });
                }
                Err(error) => self.notify_error(error.to_string()),
            }
            return;
        }
        let command = match action {
            dialogs::ConflictAction::TakeDisk => "file.take_disk",
            dialogs::ConflictAction::KeepMine => "file.keep_mine",
            dialogs::ConflictAction::SaveCopy => "file.save_conflict_copy",
            dialogs::ConflictAction::Merge => return,
        };
        match self.session.execute(command, &serde_json::json!({ "theirs": theirs })) {
            Ok(result) => match action {
                dialogs::ConflictAction::TakeDisk if result["changed"] == true => {
                    self.reset_editor_after_disk_change(ctx, path);
                    self.notify(i18n::t("Loaded the disk version."));
                }
                dialogs::ConflictAction::KeepMine if result["changed"] == true => {
                    self.reset_editor_after_disk_change(ctx, path);
                    self.notify(i18n::t("Saved your version over the disk file."));
                }
                dialogs::ConflictAction::SaveCopy => {
                    self.notify(i18n::tf("Saved your version as {path}.", &[("path", result["path"].as_str().unwrap_or_default())]));
                }
                _ => {}
            },
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    /// Bounded background poll: reload clean files, announce a dirty conflict once.
    pub(crate) fn poll_external_changes(&mut self, ctx: &egui::Context) {
        if self.screen != Screen::Editor || self.pending.is_some() || self.quit_approved || !self.dialogs.open_dialogs().is_empty() {
            return;
        }
        let now = Instant::now();
        if self.external_check_due.is_some_and(|due| now < due) {
            return;
        }
        self.external_check_due = Some(now + Duration::from_secs(2));
        ctx.request_repaint_after(Duration::from_secs(2));
        let Ok(status) = self.session.execute("file.external_status", &serde_json::json!({})) else { return };
        let Some(rows) = status["documents"].as_array() else { return };
        let mut still_changed = std::collections::HashSet::new();
        for row in rows {
            let Some(path) = row["path"].as_str().map(PathBuf::from) else { continue };
            let Some(index) = row["index"].as_u64().and_then(|index| usize::try_from(index).ok()) else { continue };
            if row["deleted"] == true && row["dirty"] == true {
                still_changed.insert(path.clone());
                if self.external_notified.insert(path.clone()) {
                    self.notify_error(i18n::tf(
                        "A source file was deleted on disk: {path}. Your unsaved edits are kept.",
                        &[("path", &path.display().to_string())],
                    ));
                }
                continue;
            }
            if row["changed"] != true {
                continue;
            }
            if row["dirty"] == true {
                if known_no_dirty_external_conflict(row) {
                    // Normal in-memory edits are not external divergence.
                    // Leave the path out of still_changed so a real later
                    // conflict can notify; never mark it clean or save it.
                    continue;
                }
                still_changed.insert(path.clone());
                if self.external_notified.insert(path.clone()) {
                    self.notify_error(i18n::tf(
                        "A source file changed on disk: {path}. Use File → File on disk → Compare file with disk.",
                        &[("path", &path.display().to_string())],
                    ));
                }
            } else if self.session.execute("file.reload_clean", &serde_json::json!({ "index": index })).is_ok() {
                if self.session.active_index() == Some(index) {
                    self.reset_editor_after_disk_change(ctx, path.clone());
                } else {
                    self.visual_editor.forget_document(&path);
                    if let Some(editor) = self.line_editor.as_mut() {
                        editor.forget_document(&path);
                    }
                }
            }
        }
        self.external_notified.retain(|path| still_changed.contains(path));
    }

    /// Insert a figure designer result only when its image is a real file inside the project.
    pub(crate) fn insert_figure_snippet(&mut self, path: &str, source: &str) {
        let Some(root) = self.session.project().map(|project| project.root().to_path_buf()) else {
            self.notify_error(i18n::t("Open a project before inserting a figure"));
            return;
        };
        let image = root.join(path);
        let ok = image.canonicalize().ok().is_some_and(|image| image.starts_with(&root) && image.is_file());
        if !ok {
            self.notify_error(i18n::tf("Image not found in the project: {path}", &[("path", path)]));
            return;
        }
        self.insert_text_at_cursor(source);
    }

    /// Semantic details for the citation or reference under the caret.
    pub(crate) fn open_semantic_info(&mut self) {
        match self.semantic_text(self.cursor_char) {
            Ok(Some(text)) => {
                self.dialogs.open(dialogs::AppDialog::SemanticInfo { text });
            }
            Ok(None) => {
                self.dialogs.open(dialogs::AppDialog::SemanticInfo { text: i18n::t("Nothing under the caret.").to_owned() });
            }
            Err(error) => self.notify_error(error),
        }
    }

    /// Citation or label information at char `offset`; `None` when the token is neither.
    pub(crate) fn semantic_text(&mut self, offset: usize) -> Result<Option<String>, String> {
        let result = self.session.execute("semantic.hover", &serde_json::json!({ "offset": offset })).map_err(|error| error.to_string())?;
        let text = match &result["result"] {
            serde_json::Value::Null => return Ok(None),
            value if value["kind"] == "markdown" => value["markdown"].as_str().unwrap_or_default().to_owned(),
            value if value["kind"] == "citation" => format!(
                "{} ({})\n{}\n{}:{}",
                value["title"].as_str().unwrap_or("Untitled"),
                value["year"].as_str().unwrap_or(""),
                value["author"].as_str().unwrap_or(""),
                value["file"].as_str().unwrap_or(""),
                value["line"].as_u64().unwrap_or(0)
            ),
            value => {
                let key = value["key"].as_str().unwrap_or_default();
                if value["defined"].as_bool() == Some(true) {
                    i18n::tf("Label {key} is defined in the project.", &[("key", key)])
                } else {
                    i18n::tf("Label {key} is not defined in the project.", &[("key", key)])
                }
            }
        };
        Ok(Some(text))
    }

    /// Compile one built-in template in a throwaway folder and show its first page.
    pub(crate) fn render_template_preview(&mut self, ctx: &egui::Context, kind: TemplateKind) {
        // The templates are compiled into the binary, so one render per kind is good for the session.
        if let Some(texture) = self.template_previews.get(&kind) {
            self.dialogs.open(dialogs::AppDialog::TemplatePreview { texture: texture.clone() });
            return;
        }
        let cache = template_cache_path(kind);
        if let Some(path) = &cache
            && let Ok(image) = image::open(path)
        {
            let image = image.to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            let color = egui::ColorImage::from_rgba_premultiplied(size, image.as_raw());
            let texture = ctx.load_texture("template-preview", color, egui::TextureOptions::LINEAR);
            self.template_previews.insert(kind, texture.clone());
            self.dialogs.open(dialogs::AppDialog::TemplatePreview { texture });
            return;
        }
        if self.template_render.as_ref().is_some_and(|job| job.kind == kind) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let repaint = ctx.clone();
        let cache_for_worker = cache;
        std::thread::spawn(move || {
            let result = render_template_image(kind, worker_cancel, cache_for_worker);
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.template_render = Some(TemplateRenderJob { kind, cancel, rx });
        self.notify(i18n::t("Rendering template…"));
    }

    /// Collects a background template render and opens the preview dialog when it finishes.
    pub(crate) fn poll_template_render(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.template_render else { return };
        match job.rx.try_recv() {
            Ok(result) => {
                let Some(job) = self.template_render.take() else { return };
                match result {
                    Ok(image) => {
                        let texture = ctx.load_texture("template-preview", image, egui::TextureOptions::LINEAR);
                        self.template_previews.insert(job.kind, texture.clone());
                        self.dialogs.open(dialogs::AppDialog::TemplatePreview { texture });
                    }
                    Err(error) => self.notify_error(i18n::tf("Could not render the template: {error}", &[("error", &error)])),
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.template_render = None,
        }
    }

    /// Import a ZIP as a new project folder, then open it through the normal close guard.
    pub(crate) fn import_zip_project(&mut self, ctx: &egui::Context) {
        let Some(zip) = rfd::FileDialog::new().add_filter(i18n::t("ZIP archive"), &["zip"]).pick_file() else { return };
        let Some(parent) = rfd::FileDialog::new().set_title(i18n::t("Choose where to create the project")).pick_folder() else { return };
        let stem = zip.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_else(|| "project".into());
        let dest = parent.join(stem);
        match self.session.execute("project.import_zip", &serde_json::json!({ "zip": zip, "dest": dest })) {
            Ok(value) => {
                let count = value["files"].as_u64().unwrap_or(0);
                self.notify(i18n::tf("Imported {count} file(s)", &[("count", &count.to_string())]));
                self.request_release(ctx, Release::Open { root: dest, main: None });
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    /// Move stored comment anchors after a transaction that changed these files.
    pub(crate) fn relocate_comment_anchors(&mut self, paths: &[PathBuf]) {
        // Checked AI edits retain their stored anchors even after source Save.
        // Filter before any legacy metadata access, including the typing timer.
        let paths: Vec<_> = paths.iter().filter(|path| !self.agent_review_stale.contains(*path)).cloned().collect();
        if paths.is_empty() {
            self.review.invalidate();
            return;
        }
        // Versioned anchors describe their original source version. Never
        // automatically rebind imported or detached feedback after edits.
        if self.legacy_review_mode().is_err() {
            self.review.invalidate();
            return;
        }
        let (Some(root), Some(directory)) = (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory()) else {
            return;
        };
        let file = crate::comments_store::path(&directory, &root);
        let Ok(mut comments) = crate::comments_store::load(&file) else {
            return;
        };
        if comments.is_empty() {
            return;
        }
        let mut delta_maps: std::collections::HashMap<String, crate::comments_store::EditMap> = std::collections::HashMap::new();
        if let Ok(delta) = self.session.execute("edit.last_delta", &serde_json::json!({})) {
            for edit in delta["edits"].as_array().into_iter().flatten() {
                if let Some(file) = edit["file"].as_str() {
                    delta_maps.insert(
                        file.to_owned(),
                        crate::comments_store::EditMap {
                            prefix_chars: edit["prefix_chars"].as_u64().unwrap_or(0) as usize,
                            suffix_chars: edit["suffix_chars"].as_u64().unwrap_or(0) as usize,
                            before_chars: edit["before_chars"].as_u64().unwrap_or(0) as usize,
                            after_chars: edit["after_chars"].as_u64().unwrap_or(0) as usize,
                        },
                    );
                }
            }
        }
        let mut changed = false;
        for comment in &mut comments {
            if comment.decision.is_some() {
                continue;
            }
            if !paths
                .iter()
                .any(|path| self.session.project().is_some_and(|project| project.contains(path) && project.relative(path) == comment.file))
            {
                continue;
            }
            let Ok((path, text)) = self.session.review_source(&comment.file) else { continue };
            if !paths.contains(&path) {
                continue;
            }
            let moved = crate::comments_store::relocate_with_delta(comment, &text, delta_maps.get(&comment.file));
            if moved != *comment {
                *comment = moved;
                changed = true;
            }
        }
        if changed {
            let _ = crate::comments_store::save(&file, &comments);
            self.review.invalidate();
        }
    }

    /// Shows the local MCP server command and recent tool-name audit entries.
    pub(crate) fn open_mcp_server(&mut self) {
        let root = self.session.project().map(|project| project.root().display().to_string());
        let command = mcp_command(root.as_deref());
        let audit_path = crate::recovery_directory().and_then(|directory| directory.parent().map(|parent| parent.join("mcp-audit.log")));
        let audit_lines = audit_path.as_deref().map(mcp_audit_tail).unwrap_or_default();
        self.dialogs.open(dialogs::AppDialog::McpServer { command, audit_path: audit_path.map(|path| path.display().to_string()), audit_lines });
    }

    pub(crate) fn load_pdf_annotations(&mut self) {
        let (Some(root), Some(directory)) = (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory()) else {
            self.pdf.set_annotations(Vec::new());
            return;
        };
        let path = crate::pdf_annotations::path(&directory, &root);
        match crate::pdf_annotations::load(&path) {
            Ok(annotations) => self.pdf.set_annotations(annotations),
            Err(error) => {
                self.pdf.set_annotations(Vec::new());
                self.notify_error(error);
            }
        }
    }

    pub(crate) fn add_pdf_annotation(&mut self, page: u32, rect: [f32; 4], text: String) -> std::result::Result<(), String> {
        let (Some(root), Some(directory)) = (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory()) else {
            return Err(i18n::t("The user settings folder is unavailable").to_string());
        };
        let path = crate::pdf_annotations::path(&directory, &root);
        let annotation = crate::pdf_annotations::PdfAnnotation {
            page,
            x: rect[0],
            y: rect[1],
            width: rect[2] - rect[0],
            height: rect[3] - rect[1],
            text: text.trim().to_string(),
        };
        if !annotation.valid() {
            return Err("the PDF annotation is empty or has an invalid region".into());
        }
        let mut annotations = self.pdf.annotations().to_vec();
        annotations.push(annotation);
        crate::pdf_annotations::save(&path, &annotations)?;
        self.pdf.set_annotations(annotations);
        Ok(())
    }

    /// Opens the suggestion editor for the selected range of the active source file.
    pub(crate) fn open_suggest_edit(&mut self, path: PathBuf, start: usize, end: usize) {
        let Some(document) = self.session.active_document().filter(|document| document.path == path) else {
            self.notify_error(i18n::t("The active file changed; select the text again"));
            return;
        };
        let chars: Vec<char> = document.text.chars().collect();
        if start >= end || end > chars.len() {
            self.notify_error(i18n::t("Select some text to suggest a change"));
            return;
        }
        let original: String = chars[start..end].iter().collect();
        let scope = self.review_scope().ok();
        self.dialogs.open(dialogs::AppDialog::SuggestEdit {
            scope,
            file: document.relative.clone(),
            start,
            end,
            original: original.clone(),
            replacement: original,
            note: String::new(),
            focus: true,
        });
    }

    /// Adds suggestion comments to the local comments store; returns how many were new.
    pub(crate) fn save_suggestions(
        &mut self,
        incoming: Vec<crate::comments_store::Comment>,
        scope: Option<&crate::review_runtime::Scope>,
    ) -> std::result::Result<usize, String> {
        // This is authored suggestion input, not a copy of the current store.
        // Keep the text available on ANY stale scope/load/publication error.
        let draft_copy = crate::review_runtime::suggestion_copy(&incoming);
        let result = (|| {
            if self.verify_review_scope(scope, false)? == crate::review_runtime::Mode::Versioned {
                return self.save_versioned_suggestions(incoming);
            }
            let (Some(root), Some(directory)) = (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory())
            else {
                return Err(i18n::t("Open a project before adding suggestions").to_string());
            };
            let file = crate::comments_store::path(&directory, &root);
            let mut list =
                crate::comments_store::load(&file).map_err(|error| i18n::tf("Could not load comments: {error}", &[("error", &error.to_string())]))?;
            let added = crate::comments_store::merge(&mut list, incoming);
            if added > 0 {
                crate::comments_store::save(&file, &list)
                    .map_err(|error| i18n::tf("Could not save comments: {error}", &[("error", &error.to_string())]))?;
                self.review.invalidate();
            }
            Ok(added)
        })();
        if result.is_err() && !draft_copy.is_empty() {
            self.dialogs.open(dialogs::AppDialog::FeedbackCopy { text: draft_copy });
        }
        result
    }

    /// Local review comments with quote anchors and visible stale state.
    pub(crate) fn open_comments(&mut self) {
        if self.block_unsaved_feedback() {
            return;
        }
        self.review_runtime.cancel_slot();
        match self.review_scope() {
            Ok(scope) if scope.mode() == crate::review_runtime::Mode::Versioned => {
                self.review.invalidate();
                match self.load_versioned_review() {
                    Ok(view) => self.open_versioned_comments(view, None),
                    Err(error) => self.notify_error(error),
                }
                return;
            }
            Ok(_) => (),
            Err(error) => {
                self.notify_error(error);
                return;
            }
        }
        let (Some(root), Some(directory)) = (self.session.project().map(|project| project.root().to_path_buf()), crate::recovery_directory()) else {
            self.notify_error(i18n::t("Open a project before adding comments"));
            return;
        };
        let path = crate::comments_store::path(&directory, &root);
        let list = match crate::comments_store::load(&path) {
            Ok(list) => list,
            Err(error) => {
                self.notify_error(i18n::tf("Could not load comments: {error}", &[("error", &error.to_string())]));
                return;
            }
        };
        self.open_comments_list(list, false);
    }

    pub(crate) fn open_comments_list(&mut self, list: Vec<crate::comments_store::Comment>, dirty: bool) {
        if let Err(error) = self.legacy_review_mode() {
            self.notify_error(error);
            return;
        }
        let scope = self.review_scope().ok();
        if self.session.project().is_none() || crate::recovery_directory().is_none() {
            self.notify_error(i18n::t("Open a project before adding comments"));
            return;
        }
        let anchor = self.selection.as_ref().and_then(|(path, start, end)| {
            let document = self.session.active_document()?;
            if document.path != *path || end <= start {
                return None;
            }
            let (checked, text) = self.session.review_source(&document.relative).ok()?;
            if checked != *path || *end > text.chars().count() {
                return None;
            }
            Some((document.relative.clone(), *start, *end, text.chars().skip(*start).take(*end - *start).collect()))
        });
        // The legacy modal still shows stale flags. Read a guarded source at most once per file
        // and drop it before moving to the next, rather than trusting paths supplied by comments.
        let mut per_file = std::collections::BTreeMap::<&str, Vec<usize>>::new();
        let mut identities = std::collections::HashMap::new();
        for (index, comment) in list.iter().enumerate() {
            per_file.entry(&comment.file).or_default().push(index);
            *identities.entry(comment.identity()).or_insert(0_usize) += 1;
        }
        let mut stale = vec![true; list.len()];
        for (file, indices) in per_file {
            if let Ok((_, text)) = self.session.review_source(file) {
                for index in indices {
                    stale[index] = identities.get(&list[index].identity()) != Some(&1) || !crate::comments_store::safe_to_apply(&list[index], &text);
                }
            }
        }
        self.dialogs.open(dialogs::AppDialog::Comments {
            scope,
            list,
            stale,
            selected: None,
            text: String::new(),
            reply: String::new(),
            reply_to: None,
            suggestion: String::new(),
            anchor,
            focus: true,
            dirty,
            copy_only: false,
        });
    }

    /// Preserve a refused modal snapshot without any path to saving it over the current store.
    pub(crate) fn open_comments_copy(&mut self, list: Vec<crate::comments_store::Comment>) {
        let stale = vec![false; list.len()];
        self.dialogs.open(dialogs::AppDialog::Comments {
            scope: None,
            list,
            stale,
            selected: None,
            text: String::new(),
            reply: String::new(),
            reply_to: None,
            suggestion: String::new(),
            anchor: None,
            focus: false,
            dirty: false,
            copy_only: true,
        });
    }

    /// Jump only after rechecking the indexed path, UTF-8 character range and quote.
    pub(crate) fn jump_to_comment(&mut self, comment: &crate::comments_store::Comment) -> bool {
        if let Err(error) = self.legacy_review_mode() {
            self.notify_error(error);
            return false;
        }
        let (Some(root), Some(directory)) = (self.session.project().map(|project| project.root()), crate::recovery_directory()) else {
            self.notify_error(i18n::t("Comment source unavailable or unsafe"));
            return false;
        };
        // The sidebar may be displaying a previously loaded store. Do not navigate a removed
        // or newly duplicated identity, even when its old quote still exists.
        let current = crate::comments_store::load(&crate::comments_store::path(&directory, root));
        let identity = comment.identity();
        if !current.is_ok_and(|list| list.iter().filter(|candidate| candidate.identity() == identity).count() == 1) {
            self.notify_error(i18n::t("Comment cannot be located safely; check its anchor."));
            return false;
        }
        let Ok((path, text)) = self.session.review_source(&comment.file) else {
            self.notify_error(i18n::t("Comment source unavailable or unsafe"));
            return false;
        };
        let Some((start, _)) = crate::comments_store::anchor_status(comment, &text).range() else {
            self.notify_error(i18n::t("Comment cannot be located safely; check its anchor."));
            return false;
        };
        match self.session.open_review_source(&comment.file, &text) {
            Ok(index) => {
                self.set_active_document(index);
                self.screen = Screen::Editor;
                self.selection = None;
                self.workspace_scroll_pending = None;
                self.editor_cursor = Some((path, start));
                self.cursor_char = start;
                true
            }
            Err(error) => {
                self.notify_error(error.to_string());
                false
            }
        }
    }

    /// User snippets stored next to the recovery drafts.
    pub(crate) fn open_snippets(&mut self) {
        let Some(path) = crate::recovery_directory().map(|directory| directory.join("snippets.json")) else {
            self.notify_error(i18n::t("The user settings folder is unavailable"));
            return;
        };
        let list = crate::snippets_store::load(&path);
        self.dialogs.open(dialogs::AppDialog::Snippets { list, name: String::new(), body: String::new(), selected: None, focus: true, dirty: false });
    }

    /// Structured table-cell editor: only the chosen cell's bytes change.
    pub(crate) fn open_table_cells(&mut self) {
        self.open_table_cells_scoped(None);
    }

    fn open_visual_edit_request(&mut self, path: &Path, request: line_editor::VisualEditRequest) {
        let current = self.editor_mode.is_visual()
            && self.session.revision() == request.revision
            && self.session.visual_edit_activation() == request.activation
            && self.session.active_document().is_some_and(|doc| {
                doc.path == path
                    && FileKind::from_path(&doc.path) == FileKind::Tex
                    && pho_typeset_engine::review_exchange::source_digest(doc.text.as_bytes()) == request.source_digest
            });
        if !current || !self.dialogs.open_dialogs().is_empty() {
            self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
            return;
        }
        match request.target {
            line_editor::VisualEditTarget::Table(extent) => self.open_table_cells_scoped(Some(extent)),
            line_editor::VisualEditTarget::Caption(scope) => self.open_visual_caption_scope(&scope),
            line_editor::VisualEditTarget::Asset(scope) => self.open_visual_asset_scope(&scope),
            line_editor::VisualEditTarget::Formula(scope) => self.open_visual_formula_scope(&scope),
        }
    }

    pub(crate) fn open_visual_caption_scope(&mut self, scope: &pho_typeset_engine::table_boundary::VisualCaptionScope) {
        if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
            self.session.cancel_caption_edit();
            self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
            return;
        }
        match self.session.caption_edit_stamp(scope) {
            Ok(stamp) => {
                let text = stamp.scope().text.clone();
                let undo_available = self
                    .caption_undo
                    .as_ref()
                    .is_some_and(|undo| undo.receipt.after_scope() == stamp.scope() && self.session.can_undo_caption_edit(&undo.receipt));
                self.dialogs.open(dialogs::AppDialog::VisualCaption { stamp, text, focus: true, undo_available });
            }
            Err(error) => self.notify_error(i18n::tf("Caption edit refused: {error}", &[("error", &error.to_string())])),
        }
    }

    pub(crate) fn hold_formula_preview(&mut self, path: PathBuf) {
        self.formula_preview_hold.insert(path);
        self.visual_assets.suspend_math_view();
        self.math_preview.clear();
    }

    pub(crate) fn agent_main_held(&self) -> bool {
        self.session.project().is_some_and(|project| self.agent_preview_hold.contains(project.main()))
    }

    pub(crate) fn agent_active_held(&self) -> bool {
        self.session.active_document().is_some_and(|document| self.agent_preview_hold.contains(&document.path))
    }

    fn suspend_agent_assets(&mut self) {
        // No IO: retire/cancel current wanted work before its next paint.
        // The existing receiver remains to drain, never publishes canceled work.
        self.visual_assets.set_exact_context(None);
        self.visual_assets.request(Vec::new());
    }

    pub(crate) fn hold_agent_previews(&mut self, paths: &[PathBuf]) {
        self.agent_preview_hold.extend(paths.iter().cloned());
        self.agent_review_stale.extend(paths.iter().cloned());
        if self.agent_active_held() {
            self.suspend_agent_assets();
        }
        if self.agent_active_held() || self.agent_main_held() {
            self.visual_assets.suspend_math_view();
            self.math_preview.clear();
            self.equation_designer_preview.clear();
        }
    }

    pub(crate) fn hold_agent_changes(&mut self, paths: &[PathBuf]) -> Vec<(PathBuf, bool)> {
        let prior = paths.iter().map(|path| (path.clone(), !self.recovery_autosave.insert(path.clone()))).collect();
        self.hold_agent_previews(paths);
        prior
    }

    pub(crate) fn restore_agent_exclusions_after_undo(&mut self, prior: &[(PathBuf, bool)]) {
        let paths: Vec<_> = prior.iter().map(|(path, _)| path.clone()).collect();
        self.hold_agent_previews(&paths);
        for (path, was_excluded) in prior {
            if *was_excluded {
                self.recovery_autosave.insert(path.clone());
            } else {
                self.recovery_autosave.remove(path);
            }
        }
    }

    pub(crate) fn open_visual_formula_scope(&mut self, scope: &pho_typeset_engine::table_boundary::VisualFormulaScope) {
        if !self.editor_mode.is_visual() || self.review_acceptance.is_some() {
            self.session.cancel_formula_edit();
            self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
            return;
        }
        match self.session.formula_edit_stamp(scope) {
            Ok(stamp) => {
                let expression = stamp.scope().expression.clone();
                let undo_available = self
                    .formula_undo
                    .as_ref()
                    .is_some_and(|undo| undo.receipt.after_scope() == stamp.scope() && self.session.can_undo_formula_edit(&undo.receipt));
                self.dialogs.open(dialogs::AppDialog::VisualFormula { stamp, expression, draft_epoch: Some(0), focus: true, undo_available });
            }
            Err(error) => self.notify_error(i18n::tf("Equation edit refused: {error}", &[("error", &error.to_string())])),
        }
    }

    pub(crate) fn open_visual_asset_scope(&mut self, scope: &pho_typeset_engine::asset_boundary::VisualAssetScope) {
        if !self.editor_mode.is_visual() || self.review_acceptance.is_some() || !self.session.exact_graphic_context_enabled() {
            self.session.cancel_asset_edit();
            self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
            return;
        }
        match self.session.asset_edit_stamp(scope) {
            Ok(stamp) => self.show_visual_asset_modal(stamp, None, String::new()),
            Err(error) => self.notify_error(i18n::tf("Image change refused: {error}", &[("error", &error.to_string())])),
        }
    }

    /// Reopen the same current modal view after a metadata selection event;
    /// only successful Apply/Undo creates a fresh source/modal stamp.
    pub(crate) fn show_visual_asset_modal(
        &mut self,
        mut stamp: pho_typeset_engine::table_boundary::AssetEditStamp,
        mut selected: Option<pho_typeset_engine::table_boundary::AssetSelectionToken>,
        filter: String,
    ) {
        match self.session.asset_edit_candidates(&stamp) {
            Ok(candidates) => {
                if let Some(token) = selected.as_ref().filter(|token| !candidates.iter().any(|path| path == token.path())) {
                    if let Err(error) = self.session.clear_asset_selection(&mut stamp, token) {
                        self.notify_error(i18n::tf("Image change refused: {error}", &[("error", &error.to_string())]));
                        return;
                    }
                    selected = None;
                }
                let undo_available = self
                    .asset_undo
                    .as_ref()
                    .is_some_and(|undo| undo.receipt.after_scope() == stamp.scope() && self.session.can_undo_asset_edit(&undo.receipt));
                self.dialogs.open(dialogs::AppDialog::VisualAsset { stamp, candidates, filter, selected, focus: true, undo_available });
            }
            Err(error) => self.notify_error(i18n::tf("Image change refused: {error}", &[("error", &error.to_string())])),
        }
    }

    pub(crate) fn open_table_cells_scoped(&mut self, scope: Option<std::ops::Range<usize>>) {
        if let Some(extent) = scope.as_ref() {
            let current = self.editor_mode.is_visual()
                && self.session.active_document().is_some_and(|doc| {
                    FileKind::from_path(&doc.path) == FileKind::Tex
                        && pho_typeset_engine::table_boundary::visual_table_extents(&doc.text).contains(extent)
                });
            if !current {
                self.notify_error(i18n::t("The visual table changed. Click its table button again."));
                return;
            }
        }
        let stamp = match self.session.table_edit_stamp() {
            Ok(stamp) => stamp,
            Err(error) => {
                self.notify_error(i18n::tf("Table edit refused: {error}", &[("error", &error.to_string())]));
                return;
            }
        };
        let undo_available = self.table_undo.as_ref().is_some_and(|undo| {
            self.session.can_undo_table_edit(&undo.receipt) && (scope.is_none() || scope.as_ref() == undo.visual.as_ref().map(|visual| &visual.after))
        });
        let value = match self.session.execute("tables.cells", &serde_json::json!({})) {
            Ok(value) => value,
            Err(error) => {
                self.notify_error(error.to_string());
                return;
            }
        };
        let file = value["file"].as_str().unwrap_or_default().to_owned();
        let mut cells = Vec::new();
        let mut formats = Vec::new();
        let mut matched = 0;
        for table in value["tables"].as_array().into_iter().flatten() {
            if let Some(extent) = scope.as_ref() {
                if table["start"].as_u64().and_then(|value| usize::try_from(value).ok()) != Some(extent.start)
                    || table["end"].as_u64().and_then(|value| usize::try_from(value).ok()) != Some(extent.end)
                {
                    continue;
                }
                matched += 1;
            }
            let number = table["index"].as_u64().unwrap_or(1) as usize;
            formats.push(dialogs::TableFormatRow {
                table: number,
                columns: table["columns"].as_u64().unwrap_or(0) as usize,
                alignment: table["alignment"].as_str().map(str::to_owned),
                booktabs: table["booktabs"] == true,
                complex: table["complex"] == true,
            });
            for cell in table["cells"].as_array().into_iter().flatten() {
                cells.push(dialogs::TableCellRow {
                    table: number,
                    row: cell["row"].as_u64().unwrap_or(1) as usize,
                    column: cell["column"].as_u64().unwrap_or(1) as usize,
                    text: cell["text"].as_str().unwrap_or_default().to_owned(),
                    start: cell["start"].as_u64().unwrap_or(0) as usize,
                    end: cell["end"].as_u64().unwrap_or(0) as usize,
                });
            }
        }
        if scope.is_some() && matched != 1 {
            self.notify_error(i18n::t("The visual table changed. Click its table button again."));
            return;
        }
        if cells.is_empty() {
            self.notify_error(i18n::t("No editable table cells found"));
            return;
        }
        let selected = scope.as_ref().map(|_| 0);
        let text = selected.map_or_else(String::new, |index| cells[index].text.clone());
        let focus_cell = scope.is_some();
        self.dialogs.open(dialogs::AppDialog::TableCells {
            stamp,
            undo_available,
            file,
            cells,
            formats,
            selected,
            text,
            scope,
            focus_cell,
            paste: String::new(),
            paste_error: None,
        });
    }

    /// Structured section-title editor: only the heading's title bytes change.
    pub(crate) fn open_headings(&mut self) {
        let value = match self.session.execute("headings.list", &serde_json::json!({})) {
            Ok(value) => value,
            Err(error) => {
                self.notify_error(error.to_string());
                return;
            }
        };
        let file = value["file"].as_str().unwrap_or_default().to_owned();
        let headings: Vec<dialogs::HeadingRow> = value["headings"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|heading| dialogs::HeadingRow {
                line: heading["line"].as_u64().unwrap_or(0) as u32,
                level: heading["level"].as_u64().unwrap_or(1) as u8,
                title: heading["title"].as_str().unwrap_or_default().to_owned(),
                start: heading["start"].as_u64().unwrap_or(0) as usize,
                end: heading["end"].as_u64().unwrap_or(0) as usize,
            })
            .collect();
        if headings.is_empty() {
            self.notify_error(i18n::t("No section headings found"));
            return;
        }
        self.dialogs.open(dialogs::AppDialog::Headings { file, headings, selected: None, title: String::new() });
    }

    /// Keeps the Equation designer's live preview in step with the formula typed there; stale
    /// runs are cancelled by [`math_preview::MathPreview`] and never touch the source.
    pub(crate) fn poll_equation_preview(&mut self, ctx: &egui::Context) {
        let dialog = pho_ui::dialog::dialog_id("equation-designer");
        // Compiling is a build action: without the project's approval the dialog keeps its hint.
        let held = self.agent_active_held() || self.agent_main_held();
        let trusted = self.build_trusted && !held;
        let typst = self.is_typst();
        let body = self.dialogs.get_mut_by_id::<dialogs::AppDialog>(dialog).and_then(|dialog| match dialog {
            dialogs::AppDialog::EquationDesigner { state, .. } => state.preview_body(typst),
            _ => None,
        });
        let body = if trusted { body } else { None };
        let PhoTypesetApp { equation_designer_preview, session, .. } = self;
        if trusted {
            if typst {
                equation_designer_preview.update_typst(ctx, body, || Some(typst_inputs(session)));
            } else {
                equation_designer_preview.update(ctx, body, || math_inputs(session));
            }
        } else {
            equation_designer_preview.clear();
        }
        let shown = equation_designer_preview.shown().cloned();
        if let Some(dialogs::AppDialog::EquationDesigner { preview, preview_enabled, preview_held, .. }) =
            self.dialogs.get_mut_by_id::<dialogs::AppDialog>(dialog)
        {
            *preview = shown;
            *preview_enabled = trusted;
            *preview_held = held;
        }
    }

    /// Show local Git status; every action stays local and opt-in.
    pub(crate) fn open_git(&mut self) {
        let value = match self.session.execute("git.status", &serde_json::json!({})) {
            Ok(value) => value,
            Err(error) => {
                self.notify_error(error.to_string());
                return;
            }
        };
        let branch = value["branch"].as_str().unwrap_or_default().to_owned();
        let branches: Vec<String> =
            value["branches"].as_array().into_iter().flatten().filter_map(|branch| branch.as_str().map(str::to_owned)).collect();
        let choice = branches.iter().position(|name| *name == branch).unwrap_or(0);
        let remotes: Vec<(String, String)> = value["remotes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|remote| Some((remote["name"].as_str()?.to_owned(), remote["url"].as_str()?.to_owned())))
            .collect();
        let upstream = value["upstream"].as_object().and_then(|upstream| {
            Some((upstream["name"].as_str()?.to_owned(), upstream["ahead"].as_u64()? as u32, upstream["behind"].as_u64()? as u32))
        });
        let remote_branches: Vec<String> =
            value["remote_branches"].as_array().into_iter().flatten().filter_map(|name| name.as_str().map(str::to_owned)).collect();
        let forge_preview = self.session.execute("git.forge.preview", &serde_json::json!({})).unwrap_or(serde_json::Value::Null);
        self.dialogs.open(dialogs::AppDialog::Git {
            available: value["available"] == true,
            repository: value["repository"] == true,
            status: value["status"].as_str().unwrap_or_default().to_owned(),
            history: value["history"].as_str().unwrap_or_default().to_owned(),
            diff: value["diff"].as_str().unwrap_or_default().to_owned(),
            staged: value["staged"].as_str().unwrap_or_default().to_owned(),
            branch,
            branches,
            choice,
            remote_branches,
            remote_choice: 0,
            remotes,
            upstream,
            network_running: self.git_network_running,
            forge_preview,
            forge_status: self.git_forge_status.clone(),
            forge_error: self.git_forge_error.clone(),
            forge_running: self.git_forge_running,
            dirty: self.any_dirty(),
            message: String::new(),
            new_branch: String::new(),
            focus: true,
        });
    }

    pub(crate) fn sync_git_forge_dialog(&mut self) {
        if let Some(dialogs::AppDialog::Git { forge_status, forge_error, forge_running, .. }) =
            self.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("git"))
        {
            forge_status.clone_from(&self.git_forge_status);
            forge_error.clone_from(&self.git_forge_error);
            *forge_running = self.git_forge_running;
        }
    }

    /// Run the conservative submission scan and open its issue list.
    pub(crate) fn open_preflight(&mut self) {
        self.open_preflight_inner(true);
    }

    pub(crate) fn open_preflight_inner(&mut self, auto_analyze: bool) {
        if self.pending_pdf_load.is_none() && self.loaded_pdf_file.as_ref().is_some_and(|file| file.verify_session(&self.session).is_err()) {
            // The file was replaced outside the app since it was loaded: reload (which also
            // invalidates every analysis/validation result) rather than reuse stale results.
            self.load_pdf();
        }
        self.refresh_pdf_freshness();
        let stale = self.loaded_pdf.is_some() && self.pdf_freshness != PdfFreshness::UpToDate;
        let value = match self.session.execute("project.preflight", &serde_json::json!({ "ignore_grammar": self.ignored_grammar_rules })) {
            Ok(value) => value,
            Err(error) => {
                self.notify_error(error.to_string());
                return;
            }
        };
        let Some(root) = self.session.project().map(|project| project.root().to_path_buf()) else { return };
        let mut issues = Vec::new();
        for issue in value["issues"].as_array().into_iter().flatten() {
            let key = issue["key"].as_str().unwrap_or_default();
            let message = match issue["kind"].as_str() {
                Some("citation") => i18n::tf("Citation {key} is not in the bibliography", &[("key", key)]),
                Some("bibliography-check-incomplete") => i18n::t(
                    "Bibliography check incomplete. Missing and duplicate-key findings are withheld; refresh the project or resolve invalid, conflicting or oversized files or pending drafts.",
                )
                .to_owned(),
                Some("citation-direct-resource") => {
                    i18n::tf("Citation key {key} is not found in directly declared bibliography files (advisory)", &[("key", key)])
                }
                Some("reference") => i18n::tf("Reference {key} has no label", &[("key", key)]),
                Some("typst-reference") => i18n::tf("Reference {key} has no label or bibliography entry", &[("key", key)]),
                Some("typst-dependency") => i18n::tf("Typst dependency {path} is not in the scanned project", &[("path", key)]),
                Some("typst-dependency-outside") => i18n::tf("Typst dependency path {path} leaves the project root", &[("path", key)]),
                Some("latex-dependency") => i18n::tf("LaTeX dependency {path} is not in the scanned project", &[("path", key)]),
                Some("latex-dependency-outside") => i18n::tf("LaTeX dependency path {path} leaves the project root", &[("path", key)]),
                Some("duplicate-label") => i18n::tf("Literal label {key} appears more than once in the scanned sources", &[("key", key)]),
                Some("duplicate-citation-key") => i18n::tf(
                    "Citation key {key} appears more than once in the scanned bibliography ({path})",
                    &[("key", key), ("path", issue["file"].as_str().unwrap_or_default())],
                ),
                Some("writing") => i18n::tf("Repeated word “{key}”", &[("key", key)]),
                Some("grammar") => key.to_owned(),
                Some("typeset") => key.to_owned(),
                Some("image-outside") => i18n::tf("LaTeX image path {path} leaves the project root", &[("path", key)]),
                Some("image") => i18n::tf("LaTeX image {path} is not in the scanned project", &[("path", key)]),
                _ => key.to_owned(),
            };
            let file = issue["file"].as_str().map(|relative| root.join(relative));
            let rule = issue["rule"].as_str().map(str::to_owned);
            let line = issue["line"].as_u64().unwrap_or(0) as u32;
            let line_range = match issue["kind"].as_str() {
                Some("writing" | "grammar") => file.as_ref().and_then(|path| {
                    let text = self
                        .session
                        .documents()
                        .iter()
                        .find(|document| &document.path == path)
                        .map(|document| document.text.clone())
                        .or_else(|| std::fs::read_to_string(path).ok())?;
                    line_char_range(&text, line)
                }),
                _ => None,
            };
            issues.push(dialogs::PreflightIssue { origin: dialogs::PreflightIssueOrigin::Source, message, file, line, rule, line_range });
        }
        if stale {
            issues.push(dialogs::PreflightIssue {
                origin: dialogs::PreflightIssueOrigin::Pdf,
                message: i18n::t("The PDF is not current; compile before submitting.").to_owned(),
                file: None,
                line: 0,
                rule: None,
                line_range: None,
            });
        }
        let mut has_pdf = false;
        let mut pdf_report_value = None;
        let mut pdf_validation_value = None;
        let mut pdf_busy = false;
        let mut pdf_progress = None;
        let profile = if crate::editor::PDF_VALIDATION_PROFILES.iter().any(|(id, _)| *id == self.preflight_profile) {
            self.preflight_profile.clone()
        } else {
            "2b".to_owned()
        };
        if let Some(key) = self.current_pdf_key() {
            has_pdf = true;
            {
                let cached_inspection = self.pdf_inspection.as_ref().filter(|(cached, _)| *cached == key).map(|(_, inspection)| inspection.clone());
                let cached_validation = self
                    .pdf_validation
                    .as_ref()
                    .filter(|(cached, cached_profile, _)| *cached == key && cached_profile == &profile)
                    .map(|(_, _, validation)| validation.clone());
                if let Some(inspection) = &cached_inspection {
                    for message in &inspection.notes {
                        issues.push(dialogs::PreflightIssue {
                            origin: dialogs::PreflightIssueOrigin::Pdf,
                            message: message.clone(),
                            file: None,
                            line: 0,
                            rule: None,
                            line_range: None,
                        });
                    }
                    pdf_report_value = inspection.report.clone();
                }
                pdf_validation_value = cached_validation;
                let worker = self.pdf_worker.as_ref().map(|worker| (worker.key == key, worker.profile.is_some()));
                match worker {
                    Some((true, _)) => {
                        pdf_busy = true;
                        pdf_progress = self.pdf_worker_progress_text();
                    }
                    _ if auto_analyze && cached_inspection.is_none() => {
                        self.start_pdf_worker(key, None);
                        pdf_busy = self.pdf_worker.is_some();
                        pdf_progress = self.pdf_worker_progress_text();
                    }
                    _ => {}
                }
            }
        }
        self.dialogs.open(dialogs::AppDialog::Preflight {
            issues,
            ignored: self.ignored_grammar_rules.clone(),
            pdf: pdf_report_value,
            has_pdf,
            pdf_validation: pdf_validation_value,
            pdf_busy,
            pdf_progress,
            profile,
        });
        // A newly opened check must show the same taint warning immediately.
        if self.pdf_publication_unverified() {
            self.sync_pdf_publication_taint();
        }
    }

    /// Reload the active file from disk when it is clean.
    pub(crate) fn reload_clean_file(&mut self, ctx: &egui::Context) {
        let Some(path) = self.session.active_document().map(|document| document.path.clone()) else { return };
        match self.session.execute("file.reload_clean", &serde_json::json!({})) {
            Ok(result) if result["changed"] == true => self.reset_editor_after_disk_change(ctx, path),
            Ok(_) => {}
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn undo_redo(&mut self, ctx: &egui::Context, redo: bool) {
        let Some(active) = self.session.active_index() else { return };
        let Some((_, editor)) = self.editor_id.clone() else { return };
        let custom = if self.editor_mode.is_visual() { Some(&mut self.visual_editor) } else { self.line_editor.as_mut() };
        if let Some(line_editor) = custom {
            let Some(document) = self.session.document_mut(active) else { return };
            if line_editor.undo_redo(ctx, editor, &mut document.text, redo) {
                self.session.mark_dirty(active);
                self.autosave_revision = self.session.revision();
            }
            ctx.memory_mut(|memory| memory.request_focus(editor));
            return;
        }
        let Some(document) = self.session.document(active) else { return };
        let mut state = egui::text_edit::TextEditState::load(ctx, editor).unwrap_or_default();
        let current =
            (state.cursor.char_range().unwrap_or_else(|| egui::text::CCursorRange::one(egui::text::CCursor::new(0))), document.text.clone());
        let mut undo = state.undoer();
        let next = if redo { undo.redo(&current) } else { undo.undo(&current) }.cloned();
        let Some((range, text)) = next else { return };
        let Some(document) = self.session.document_mut(active) else { return };
        document.text = text;
        self.session.mark_dirty(active);
        self.autosave_revision = self.session.revision();
        state.cursor.set_char_range(Some(range));
        state.set_undoer(undo);
        state.store(ctx, editor);
        ctx.memory_mut(|memory| memory.request_focus(editor));
    }

    /// Applies a Format or Insert command to the selection (or the cursor) of the active file.
    pub(crate) fn apply_format(&mut self, action: format::FormatAction) {
        let Some(document) = self.session.active_document() else {
            self.notify_error(i18n::t("Open a source file before inserting text"));
            return;
        };
        let path = document.path.clone();
        let text = document.text.clone();
        let typst = FileKind::from_path(&path) == FileKind::Typst;
        let (start, end) = match &self.selection {
            Some((selected, start, end)) if *selected == path => (*start, *end),
            _ => (self.cursor_char, self.cursor_char),
        };
        let edit = if self.editor_mode.is_visual() {
            format::apply_wysiwyg(action, &text, start, end, typst)
        } else {
            format::apply(action, &text, start, end, typst)
        };
        let original: String = text.chars().skip(edit.start).take(edit.end - edit.start).collect();
        if original == edit.text {
            return;
        }
        let result = if edit.start == edit.end {
            self.session.execute("file.insert", &serde_json::json!({ "offset": edit.start, "text": edit.text }))
        } else {
            self.session.execute(
                "editor.replace_range",
                &serde_json::json!({ "path": path, "start": edit.start, "end": edit.end, "original": original, "replacement": edit.text }),
            )
        };
        match result {
            Ok(_) => {
                self.selection = None;
                self.editor_cursor = Some((path, edit.cursor));
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn select_all(&mut self, ctx: &egui::Context) {
        let Some((_, editor)) = self.editor_id.clone() else { return };
        let Some(count) = self.session.active_document().map(|document| document.text.chars().count()) else { return };
        let mut state = egui::text_edit::TextEditState::load(ctx, editor).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(count))));
        state.store(ctx, editor);
        ctx.memory_mut(|memory| memory.request_focus(editor));
    }

    pub(crate) fn insert_text_at_cursor(&mut self, text: &str) {
        let Some(document) = self.session.active_document() else {
            self.notify_error(i18n::t("Open a source file before inserting text"));
            return;
        };
        let path = document.path.clone();
        match self.session.execute("file.insert", &serde_json::json!({ "offset": self.cursor_char, "text": text })) {
            Ok(value) => {
                if let Some(offset) = value.get("offset").and_then(serde_json::Value::as_u64) {
                    self.editor_cursor = Some((path, offset as usize));
                }
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    fn notify_citation_insert_error(&mut self, error: pho_typeset_engine::EngineError) {
        let message = match error {
            pho_typeset_engine::EngineError::CitationInsertUnavailable => {
                i18n::t("Open a checked LaTeX source before inserting a citation.").to_owned()
            }
            pho_typeset_engine::EngineError::CitationInsertStale => {
                i18n::t("The citation insertion target changed. Open the citation picker again.").to_owned()
            }
            pho_typeset_engine::EngineError::CitationInsertKey => {
                i18n::t("Choose an exact unique literal citation key from the checked bibliography.").to_owned()
            }
            error => error.to_string(),
        };
        self.notify_error(message);
    }

    fn current_citation_insert_target(&self) -> pho_typeset_engine::Result<pho_typeset_engine::CitationInsertTarget> {
        let document = self.session.active_document().ok_or(pho_typeset_engine::EngineError::CitationInsertUnavailable)?;
        let offset = match &self.editor_cursor {
            Some((path, offset)) if *path == document.path => *offset,
            Some(_) => return Err(pho_typeset_engine::EngineError::CitationInsertStale),
            None => self.cursor_char,
        };
        self.session.prepare_latex_citation_insert(offset)
    }

    pub(crate) fn begin_citation_dialog(&mut self) {
        match self.current_citation_insert_target() {
            Ok(target) => {
                self.cite_target = Some(target);
                self.cite_open = true;
                self.cite_query.clear();
            }
            Err(error) => {
                self.cite_target = None;
                self.cite_open = false;
                self.notify_citation_insert_error(error);
            }
        }
    }

    pub(crate) fn insert_citation(&mut self, key: &str) {
        match self.current_citation_insert_target() {
            Ok(target) => self.insert_citation_at(key, &target),
            Err(error) => self.notify_citation_insert_error(error),
        }
    }

    pub(crate) fn insert_citation_at(&mut self, key: &str, target: &pho_typeset_engine::CitationInsertTarget) {
        match self.session.apply_latex_citation_insert(target, key) {
            Ok(value) => {
                if let Some(offset) = value["offset"].as_u64()
                    && let Some(document) = self.session.active_document()
                {
                    let offset = offset as usize;
                    self.cursor_char = offset;
                    self.cursor = self.text_index.update(&document.text).line_col(offset);
                    self.editor_cursor = Some((document.path.clone(), offset));
                    self.selection = None;
                }
                self.cite_open = false;
                self.cite_target = None;
                self.notify(i18n::tf("Inserted citation {key}", &[("key", key)]));
            }
            Err(error) => self.notify_citation_insert_error(error),
        }
    }

    fn editor_toolbar_right(&mut self, ui: &mut Ui, labels: &[&str], frame: &mut ToolbarFrame) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if self.command_enabled(palette::Command::Find) {
                frame.icon(ui, "find", icons::SEARCH, "Find in file", true, ToolbarIntent::Command(palette::Command::Find));
            }
            if frame.popups.plan.settings && self.command_enabled(palette::Command::Settings) {
                frame.icon(ui, "settings", icons::SETTINGS, "Editor settings", true, ToolbarIntent::Command(palette::Command::Settings));
                theme::vrule(ui);
            }
            // Preserve the two existing modes and their source-preserving editor switch.
            let selected = usize::from(self.editor_mode.is_visual());
            if let Some(index) = widgets::toolbar_switch(ui, "pho-typeset-editor-view", labels, selected) {
                frame.choose(ui, ToolbarIntent::Mode(if index == 1 { EditorMode::Visual } else { EditorMode::Source }), false);
            }
        });
    }

    fn show_editor_toolbar(&mut self, ui: &mut Ui, changing_document: bool) {
        let typst = self.is_typst();
        let can_cite = self.session.can_insert_latex_citation();
        let owner = ToolbarOwner {
            project: self.session.project().map(|project| project.root().to_owned()),
            document: self.session.active_document().map(|document| document.path.clone()),
            typst,
        };
        let labels = [i18n::t("Code"), i18n::t("Visual")];
        let intent = Frame::new()
            .inner_margin(Margin::symmetric(theme::size::PAD as i8, 0))
            .show(ui, |ui| {
                let (switch_min, switch_preferred) = widgets::toolbar_switch_widths(ui, &labels);
                let widths = EditorToolbarWidths {
                    icon: icons::toolbar_icon_width(ui),
                    heading: components::menu_button_width(ui, "H"),
                    switch_min,
                    switch_preferred,
                };
                let plan = editor_toolbar_plan(ui.available_width(), widths, typst);
                let key = ui.make_persistent_id("editor-toolbar-partition");
                let previous: Option<ToolbarPopups> = ui.data(|data| data.get_temp(key));
                let mut transitioning_popup = false;
                let mut return_focus = None;
                let mut popup_generation = 0_u64;
                let mut more_generation = 0_u64;
                let mut direct_generations = [0_u64; 3];
                let mut generation_exhausted = false;
                if let Some(mut previous) = previous {
                    let owner_changed = changing_document || previous.owner != owner;
                    previous.advance_generations(plan, owner_changed);
                    popup_generation = previous.popup_generation;
                    more_generation = previous.more_generation;
                    direct_generations = previous.direct_generations;
                    generation_exhausted = previous.generation_exhausted;
                    let open = [previous.heading, previous.more]
                        .into_iter()
                        .flatten()
                        .filter(|popup| egui::Popup::is_id_open(ui.ctx(), popup.id))
                        .collect::<Vec<_>>();
                    let changed = generation_exhausted || owner_changed || previous.plan != plan;
                    // Preserve the existing popup-local Cancel ownership.
                    // Resizing/switching documents and outside-click closure
                    // must never steal focus back to a now stale opener.
                    let escape = !open.is_empty() && !changed && widgets::escape_pressed(ui);
                    if !open.is_empty() && (changed || escape) {
                        if escape && open.len() == 1 && ui.is_enabled() && !self.dialog_open() && !self.palette.is_open() {
                            return_focus = Some(open[0].opener);
                        }
                        for popup in open {
                            egui::Popup::close_id(ui.ctx(), popup.id);
                        }
                        transitioning_popup = true;
                    }
                }
                if generation_exhausted {
                    ui.disable();
                }
                let mut frame = ToolbarFrame {
                    intent: None,
                    popups: ToolbarPopups {
                        plan,
                        owner,
                        heading: None,
                        more: None,
                        popup_generation,
                        more_generation,
                        direct_generations,
                        generation_exhausted,
                    },
                    transitioning_popup: transitioning_popup || generation_exhausted,
                    return_focus,
                };
                let row = |ui: &mut Ui| {
                    ui.set_min_height(theme::size::TOOLBAR);
                    ui.spacing_mut().item_spacing.x = theme::spacing::XS;
                };
                ui.horizontal(|ui| {
                    row(ui);
                    editor_toolbar_left(ui, typst, can_cite, &mut frame);
                    if !plan.two_rows {
                        self.editor_toolbar_right(ui, &labels, &mut frame);
                    }
                });
                if plan.two_rows {
                    // Normally the split's editor minimum exceeds the reserved core width. An
                    // exceptionally small viewport gets a second row rather than clipped radio
                    // buttons or a hidden Find/More action. No change to splitter limits.
                    ui.horizontal(|ui| {
                        row(ui);
                        self.editor_toolbar_right(ui, &labels, &mut frame);
                    });
                }
                ui.data_mut(|data| data.insert_temp(key, frame.popups));
                frame.intent
            })
            .inner;
        match intent {
            Some(ToolbarIntent::Undo(redo)) => self.undo_redo(ui.ctx(), redo),
            Some(ToolbarIntent::Format(action)) => self.apply_format(action),
            Some(ToolbarIntent::Insert(text)) => self.insert_text_at_cursor(text),
            Some(ToolbarIntent::Symbol) => {
                self.symbol_open = true;
                self.symbol_focus = true;
            }
            Some(ToolbarIntent::Citation) => self.begin_citation_dialog(),
            Some(ToolbarIntent::Command(command)) => self.run_command(ui.ctx(), command),
            Some(ToolbarIntent::Mode(mode)) => self.editor_mode = mode,
            None => (),
        }
    }

    pub(crate) fn show_editor(&mut self, ui: &mut Ui, pointer_search_target: Option<&(PathBuf, usize)>) {
        let Some(active) = self.session.active_index() else {
            self.show_welcome(ui);
            return;
        };

        let tabs: Vec<(String, bool)> = self.session.documents().iter().map(|document| (document.relative.clone(), document.dirty)).collect();
        let mut switch_to = None;
        let mut close = None;
        let mut tab_ids = Vec::new();
        let actions_height = theme::size::TAB_BAR;
        // New files come from the file panel's +; the tab row holds only tabs.
        ui.horizontal(|ui| {
            ui.add_space(theme::size::PAD);
            let full_width = ui.available_width();
            ui.allocate_ui_with_layout(vec2(full_width, actions_height), Layout::left_to_right(Align::Center), |ui| {
                ScrollArea::horizontal().id_salt("editor-tabs").max_height(actions_height).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (index, (label, dirty)) in tabs.iter().enumerate() {
                            let close_label = i18n::tf("Close {file}", &[("file", label)]);
                            let response = widgets::editor_tab(ui, label, *dirty, active == index, &close_label);
                            tab_ids.push(response.tab.id);
                            if response.tab.clicked() {
                                switch_to = Some(index);
                            }
                            if response.close.clicked() {
                                close = Some(index);
                            }
                        }
                    });
                });
            });
        });
        theme::rule(ui);
        // Tabs are committed below the toolbar. In the frame of an actual
        // tab switch/active close, do not dispatch a formerly owned popup action.
        let changing_document = switch_to.is_some_and(|index| index != active) || close == Some(active);
        self.show_editor_toolbar(ui, changing_document);
        theme::rule(ui);
        if let Some(index) = switch_to {
            self.set_active_document(index);
        }
        if let Some(index) = close {
            self.request_release(ui.ctx(), Release::CloseTab(index));
            if self.pending.is_some() {
                ui.disable();
            }
        }
        let Some(active) = self.session.active_index() else {
            self.show_welcome(ui);
            return;
        };

        let goto = self.editor_goto.clone();
        let mut goto_line = None;
        if let Some((path, line)) = &goto
            && self.session.documents().get(active).is_some_and(|document| &document.path == path)
        {
            goto_line = Some(*line);
            self.editor_goto = None;
        }
        let cursor_target = self.editor_cursor.clone();
        let mut target_char = None;
        if let Some((path, offset)) = &cursor_target
            && self.session.documents().get(active).is_some_and(|document| &document.path == path)
        {
            target_char = Some(*offset);
            self.editor_cursor = None;
        }

        let active_path = self.session.document(active).map(|document| document.path.clone());
        let spell_ranges = self.spell_char_ranges(active_path.as_deref());
        let selected = self.selection.clone().filter(|(path, start, end)| Some(path) == active_path.as_ref() && start < end);
        let mut rewrite_request = None;
        let mut suggest_request = None;
        if self.pending.is_some() {
            ui.disable();
        }

        let palette = highlight::Palette::from_visuals(ui.visuals());
        let font = FontId::monospace(self.editor_font_size);
        let line_height = ui.text_style_height(&TextStyle::Monospace) * self.editor_font_size / 13.0;
        let mut cursor = self.cursor;
        let mut cursor_char = self.cursor_char;
        // egui reports the cursor only while the editor has focus; keep the last selection so a
        // Format menu or toolbar click (which takes focus) still acts on it.
        let mut selection = self.selection.clone();
        let mut dirty = false;
        let mut structured_request = None;
        let pending_draft = self.session.document(active).is_some_and(|document| self.session.has_pending_draft(&document.path));
        // The just-activated result's pointer release would otherwise surrender
        // the source focus when its widget is registered later in this pass.
        // Keep this exception strictly to the actual consumed Search target and
        // an enabled, editable source pane, not generic editor navigation.
        let search_surrender = (pointer_search_target.is_some()
            && pointer_search_target == cursor_target.as_ref()
            && target_char.is_some()
            && ui.is_enabled()
            && !pending_draft)
            .then(|| ui.ctx().options(|options| options.input_options.surrender_focus_on));
        if pending_draft {
            ui.label(i18n::t("This file has an unsaved draft. Use File → Restore Unsaved Changes to continue editing."));
        }

        if let Some(path) = self.session.document(active).map(|document| document.path.clone()) {
            let id = ui.make_persistent_id(("pho-typeset-source", &path));
            if ui.ctx().data_mut(|data| data.remove_temp::<bool>(egui::Id::unique(("external-reload", &path)))).unwrap_or(false) {
                egui::text_edit::TextEditState::default().store(ui.ctx(), id);
            }
            self.editor_id = Some((path.clone(), id));
            let search_target = match self.search.show(ui, id, &mut self.session) {
                Ok(target) => target,
                Err(error) => {
                    self.notify_error(error.to_string());
                    None
                }
            };
            if let Some((path, start, end)) = &selected {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(i18n::t("Rewrite selection")).small().weak());
                    let (kind, density) = (components::Kind::Secondary, components::Density::Compact);
                    if components::button_with(ui, i18n::t("Fix grammar"), kind, None, density, true).clicked() {
                        rewrite_request = Some(("grammar".to_string(), path.clone(), *start, *end));
                    }
                    if components::button_with(ui, i18n::t("Make concise"), kind, None, density, true).clicked() {
                        rewrite_request = Some(("concise".to_string(), path.clone(), *start, *end));
                    }
                    if components::button_with(ui, i18n::t("Suggest edit…"), kind, None, density, true).clicked() {
                        suggest_request = Some((path.clone(), *start, *end));
                    }
                });
            }
            if let Some((action, path, start, end)) = rewrite_request.take() {
                self.begin_rewrite(action, path, start, end);
            }
            if let Some((path, start, end)) = suggest_request.take() {
                self.open_suggest_edit(path, start, end);
            }
            if !pending_draft
                && goto_line.is_none()
                && target_char.is_none()
                && search_target.is_none()
                && let Err(error) = self.suggestions.show(ui, id, &mut self.session)
            {
                let message = match error {
                    pho_typeset_engine::EngineError::CitationCompletionStale => {
                        i18n::t("Citation suggestion changed. Reopen suggestions or refresh the project.").to_owned()
                    }
                    error => error.to_string(),
                };
                self.notify_error(message);
            }
            if self.agent_review_stale.contains(&path) {
                ui.label(i18n::t("AI-edited source: review comment anchors before relying on them."));
            }
            let assets_held = self.agent_preview_hold.contains(&path);
            let math_held = self.formula_preview_hold.contains(&path) || assets_held || self.agent_main_held();
            if assets_held {
                self.suspend_agent_assets();
                ui.label(i18n::t("AI-edited source previews are paused. Save a changed source or reopen the project."));
            }
            if math_held {
                self.visual_assets.suspend_math_view();
                self.math_preview.clear();
            }
            if self.editor_mode.is_visual() && !assets_held {
                self.visual_assets.revalidate_exact_ready(&self.session);
                let errors: Vec<_> = self.visual_assets.errors().map(str::to_owned).collect();
                if !errors.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(i18n::t("Visual preview failed")).on_hover_text(errors.join("\n"));
                        if components::button_with(
                            ui,
                            i18n::t("Retry visual previews"),
                            components::Kind::Secondary,
                            None,
                            components::Density::Compact,
                            true,
                        )
                        .clicked()
                        {
                            self.visual_assets.retry_failed();
                        }
                    });
                }
            }
            let workspace_restoring = self.workspace_restore_pending;
            let structured_revision = self.session.revision();
            let structured_activation = self.session.visual_edit_activation();
            let exact_graphics =
                (!assets_held && self.session.exact_graphic_context_enabled()).then(|| (structured_revision, structured_activation.clone()));
            let Some(document) = self.session.document_mut(active) else { return };
            let is_typst = FileKind::from_path(&path) == FileKind::Typst;
            let index = self.text_index.update(&document.text);
            let char_count = index.char_count();
            let (target_offset, target_line) = if let Some(offset) = target_char {
                let offset = offset.min(char_count);
                (Some(offset), Some(line_col(&document.text, offset).0))
            } else if let Some(line) = goto_line {
                (Some(char_offset_for_line(&document.text, line).min(char_count)), Some(line))
            } else {
                (None, None)
            };
            if let Some(offset) = target_offset {
                let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(offset))));
                state.store(ui.ctx(), id);
                ui.memory_mut(|memory| {
                    memory.request_focus(id);
                    if search_surrender.is_some() {
                        memory.set_focus_surrender(id, egui::SurrenderFocusOn::Never);
                    }
                });
            }
            let saved_scroll = self.workspace_scroll_pending.take_if(|(pending, _)| pending == &path);
            let target_line = search_target
                .map(|offset| line_col(&document.text, offset).0)
                .or_else(|| if saved_scroll.is_some() && goto_line.is_none() { None } else { target_line });
            let scroll_offset = target_line.map(|line| ((line.saturating_sub(1)) as f32 * line_height - ui.available_height() * 0.45).max(0.0));
            // The equation preview runs TeX, so it waits for the same approval as a build.
            let math_enabled = self.equation_preview && self.build_trusted && !is_typst && !math_held;
            let math_hint = self.equation_preview && !self.build_trusted && !is_typst && !math_held;
            let mut math_found: Option<(String, egui::Pos2)> = None;
            let mut visual_wanted: Vec<visual_assets::Asset> = Vec::new();
            let mut visual_exact_context = None;
            let wrap = self.line_wrap;
            let longest_line = index.longest_line();
            let content_width = if wrap { ui.available_width() } else { (64.0 + longest_line as f32 * 8.0).max(ui.available_width()) };
            let mut scroll =
                if wrap { ScrollArea::vertical() } else { ScrollArea::both() }.id_salt(("pho-typeset-editor", &path)).auto_shrink([false, false]);
            if let Some(offset) = scroll_offset {
                scroll = scroll.vertical_scroll_offset(offset);
            } else if let Some((_, offset)) = saved_scroll {
                scroll = scroll.scroll_offset(egui::vec2(offset[0], offset[1]));
            }
            // The code sits straight on the editor's card, whose `surface` fill is the code colour
            // (`palette.background`). A second filled frame here drew its own bottom corners over
            // the card's and left a half-tone square outside the 6 px curve.
            debug_assert_eq!(palette.background, theme::tokens(ui).surface, "the card fill must be the code colour");
            let mut hover_probe: Option<(usize, egui::Pos2)> = None;
            ui.scope(|ui| {
                let output = scroll.show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.add_space(theme::spacing::XS);
                    let highlight_cache = &mut self.highlight_cache;
                    let text_index = &mut self.text_index;
                    // `--line-editor`: the P2b spike in place of `TextEdit`.
                    // Visual always runs on the line editor; Code on it too with `--line-editor`.
                    let visual = self.editor_mode.is_visual();
                    if !visual {
                        self.visual_editor.retire_structured_actions();
                    }
                    let editor = if visual { Some(&mut self.visual_editor) } else { self.line_editor.as_mut() };
                    if let Some(line_editor) = editor {
                        let options = line_editor::Options {
                            visual,
                            wysiwyg: self.editor_mode.is_visual(),
                            structured_revision: (visual && FileKind::from_path(&path) == FileKind::Tex && !pending_draft)
                                .then_some(structured_revision),
                            structured_activation: visual.then(|| structured_activation.clone()),
                            exact_graphics: if visual { exact_graphics.clone() } else { None },
                            selected_asset: if visual && !assets_held { self.visual_assets.selected_request().cloned() } else { None },
                            font: &font,
                            palette: &palette,
                            typst: is_typst,
                            wrap,
                            interactive: !pending_draft,
                            escape: self.suggestions.visible(),
                            spelling: &spell_ranges,
                            spelling_color: theme::error(ui),
                            pictures: (visual && !assets_held).then(|| self.visual_assets.ready()),
                            math_held,
                            assets_held,
                            math_note: Some(if math_held {
                                i18n::t("Equation preview paused. Save a changed source or reopen the project.")
                            } else if self.build_trusted {
                                i18n::t("Typesetting the formula…")
                            } else {
                                i18n::t("Approve compiling to see the typeset formula")
                            }),
                            vim: self.vim && !visual,
                        };
                        let output = line_editor.show(ui, id, &path, &mut document.text, highlight_cache, text_index, &options);
                        visual_wanted = output.wanted.clone();
                        visual_exact_context = output.exact_context;
                        if let Some(request) = output.structured_request {
                            structured_request = Some((path.clone(), request));
                        }
                        let editor_name = i18n::tf("Source of {file}", &[("file", &document.relative)]);
                        ui.ctx().accesskit_node_builder(output.response.id, |node| node.set_label(editor_name));
                        if output.changed {
                            dirty = true;
                        }
                        if let Some((index, secondary)) = output.cursor {
                            selection = (index != secondary).then(|| (path.clone(), index.min(secondary), index.max(secondary)));
                            cursor = text_index.update(&document.text).line_col(index);
                            cursor_char = index;
                        }
                        if let Some((offset, pointer)) = output.hover {
                            hover_probe = Some((offset, pointer));
                        }
                        if (math_enabled || math_hint)
                            && output.response.has_focus()
                            && let Some(caret) = output.caret
                            && let Some(formula) =
                                math_preview::math_at_byte(&document.text, text_index.update(&document.text).char_to_byte(cursor_char))
                        {
                            math_found = Some((formula, caret.left_bottom() + vec2(0.0, 6.0)));
                        }
                        return;
                    }
                    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
                        let text = text.as_str();
                        // While typing there are no spelling marks (they belong to the checked
                        // revision), so the line-by-line layout covers every keystroke.
                        if spell_ranges.is_empty() {
                            return highlight_cache.line_galley(ui.ctx(), text, is_typst, &font, &palette, wrap.then_some(wrap_width));
                        }
                        let underline = theme::error(ui);
                        let wrap_key = if wrap { wrap_width.to_bits() } else { 0 };
                        let extra = {
                            use std::hash::{Hash, Hasher};
                            let mut hasher = std::collections::hash_map::DefaultHasher::new();
                            (wrap_key, &spell_ranges, underline.to_array()).hash(&mut hasher);
                            hasher.finish()
                        };
                        highlight_cache.galley(ui.ctx(), text, is_typst, &font, &palette, extra, |job| {
                            if wrap {
                                job.wrap.max_width = wrap_width;
                            }
                            if !spell_ranges.is_empty() {
                                let ranges: Vec<std::ops::Range<usize>> = spell_ranges
                                    .iter()
                                    .filter_map(|(start, end)| {
                                        let start = char_to_byte(text, *start);
                                        let end = char_to_byte(text, *end);
                                        (start < end).then_some(start..end)
                                    })
                                    .collect();
                                highlight::underline(job, &ranges, underline);
                            }
                        })
                    };
                    let output = TextEdit::multiline(&mut document.text)
                        .id(id)
                        .interactive(!pending_draft)
                        .code_editor()
                        .event_filter(egui::EventFilter {
                            tab: true,
                            vertical_arrows: true,
                            horizontal_arrows: true,
                            escape: self.suggestions.visible(),
                        })
                        // Wrapped text fills the pane (leaving room for the scrollbar); unwrapped text keeps
                        // the gutter allowance so the longest line stays reachable.
                        .desired_width((content_width - if wrap { 14.0 } else { 56.0 }).max(80.0))
                        .frame(Frame::new().inner_margin(Margin { left: 48, right: 8, top: 8, bottom: 8 }))
                        .layouter(&mut layouter)
                        .show(ui);
                    // Screen readers name the editor after its file.
                    let editor_name = i18n::tf("Source of {file}", &[("file", &document.relative)]);
                    ui.ctx().accesskit_node_builder(output.response.id, |node| node.set_label(editor_name));
                    if output.response.changed() {
                        dirty = true;
                    }
                    if let Some(range) = output.cursor_range {
                        let index: usize = range.primary.index.into();
                        let secondary: usize = range.secondary.index.into();
                        selection = (index != secondary).then(|| (path.clone(), index.min(secondary), index.max(secondary)));
                        if cursor_char != index {
                            ui.ctx().request_repaint();
                        }
                        cursor = text_index.update(&document.text).line_col(index);
                        cursor_char = index;
                    }
                    if (math_enabled || math_hint)
                        && output.response.has_focus()
                        && let Some(formula) = math_preview::math_at_byte(&document.text, text_index.update(&document.text).char_to_byte(cursor_char))
                    {
                        let rect = output.galley.pos_from_cursor(egui::text::CCursor::new(cursor_char));
                        math_found = Some((formula, output.galley_pos + rect.left_bottom().to_vec2() + vec2(0.0, 6.0)));
                    }
                    // The token under the mouse; the engine lookup waits until the pointer rests.
                    if !pending_draft
                        && output.response.hovered()
                        && !ui.input(|input| input.pointer.any_down())
                        && let Some(pointer) = ui.input(|input| input.pointer.hover_pos())
                    {
                        let local = pointer - output.galley_pos;
                        if local.x >= 0.0 && local.y >= 0.0 && local.x <= output.galley.size().x && local.y <= output.galley.size().y {
                            let index: usize = output.galley.cursor_from_pos(local).index.into();
                            hover_probe = Some((index, pointer));
                        }
                    }
                    let clip = output.response.rect.expand2(vec2(64.0, 0.0));
                    let painter = ui.painter().with_clip_rect(clip);
                    // With wrapping, one source line spans several galley rows: number only its first row and
                    // highlight all of them for the cursor's line.
                    // Only the rows on screen are painted: numbering every row of a long file was most
                    // of the frame (9 ms of 10 on 5,000 lines).
                    let visible = ui.clip_rect();
                    let mut line_number = 1u32;
                    let mut line_start = true;
                    for row in &output.galley.rows {
                        let y = output.galley_pos.y + row.pos.y;
                        if y > visible.bottom() {
                            break;
                        }
                        if y + row.size.y < visible.top() {
                            line_start = row.ends_with_newline;
                            if line_start {
                                line_number += 1;
                            }
                            continue;
                        }
                        if line_number == cursor.0 {
                            painter.rect_filled(
                                egui::Rect::from_min_size(pos2(output.response.rect.left(), y), vec2(output.response.rect.width(), row.size.y)),
                                0.0,
                                theme::editor_active_line(ui),
                            );
                        }
                        if line_start && y <= output.response.rect.bottom() {
                            let color = if line_number == cursor.0 { palette.text } else { palette.gutter };
                            painter.text(pos2(output.galley_pos.x - 12.0, y), Align2::RIGHT_TOP, line_number.to_string(), font.clone(), color);
                        }
                        line_start = row.ends_with_newline;
                        if line_start {
                            line_number += 1;
                        }
                    }
                    let gutter_x = output.galley_pos.x - 6.0;
                    painter.line_segment(
                        [pos2(gutter_x, output.response.rect.top()), pos2(gutter_x, output.response.rect.bottom())],
                        egui::Stroke::new(1.0, theme::editor_gutter_line(ui)),
                    );
                });
                if !workspace_restoring {
                    let tab = self.workspace_tabs.entry(path.clone()).or_default();
                    tab.scroll = [output.state.clamped_offset().x, output.state.clamped_offset().y];
                    tab.caret = cursor_char;
                }
            });
            // Both LineEditor/Visual and legacy TextEdit have registered their
            // source widget now. Restore the configured normal click-away rule
            // immediately; a later real click must be allowed to leave it.
            if let Some(surrender) = search_surrender {
                ui.memory_mut(|memory| memory.set_focus_surrender(id, surrender));
            }
            match hover_probe {
                Some((offset, pointer)) => {
                    let key = (path.clone(), offset);
                    if self.hover_key.as_ref() != Some(&key) {
                        self.hover_key = Some(key);
                        self.hover_since = Some(Instant::now());
                        self.hover_semantic = None;
                    }
                    if self.hover_semantic.is_none()
                        && let Some(since) = self.hover_since
                    {
                        let wait = Duration::from_millis(120).saturating_sub(since.elapsed());
                        if wait.is_zero() {
                            self.hover_semantic = self.semantic_text(offset).ok().flatten();
                        } else {
                            ui.ctx().request_repaint_after(wait);
                        }
                    }
                    if let Some(text) = &self.hover_semantic {
                        show_semantic_hover(ui.ctx(), pointer, text);
                    }
                }
                None => {
                    self.hover_key = None;
                    self.hover_since = None;
                    self.hover_semantic = None;
                }
            }
            // Visual's pictures: formulas once builds are approved, figures from the main file's folder.
            if self.editor_mode.is_visual() && !is_typst && !assets_held {
                // Formulas are made again when the preamble's macros change.
                let revision = self.session.revision();
                if !math_held && self.visual_math_key.is_none_or(|(seen, _)| seen != revision) {
                    let (_, macros) = math_inputs(&mut self.session);
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    std::hash::Hash::hash(&macros, &mut hasher);
                    self.visual_math_key = Some((revision, std::hash::Hasher::finish(&hasher)));
                }
                if !math_held && let Some((_, key)) = self.visual_math_key {
                    self.visual_assets.set_math_key(key);
                }
                self.visual_assets.set_exact_context(visual_exact_context);
                self.visual_assets.request(visual_wanted);
                let folder = self.session.project().and_then(|project| project.main().parent().map(std::path::Path::to_path_buf));
                self.visual_assets.update(ui.ctx(), folder.as_deref(), self.build_trusted && !math_held, &mut self.session, math_inputs);
            } else {
                self.visual_assets.set_exact_context(None);
            }
            if math_enabled {
                let formula = math_found.as_ref().map(|(formula, _)| formula.clone());
                let session = &mut self.session;
                self.math_preview.update(ui.ctx(), formula, || math_inputs(session));
                if let Some((_, anchor)) = &math_found {
                    self.math_preview.show(ui.ctx(), *anchor);
                }
            } else {
                self.math_preview.clear();
                if let Some((_, anchor)) = math_found {
                    math_preview::show_hint(ui.ctx(), anchor, i18n::t("Approve compiling to see equation previews"));
                }
            }
        }

        if dirty {
            self.session.mark_dirty(active);
            self.suggestions.edited();
            self.search.edited();
            ui.ctx().request_repaint();
        }
        self.cursor = cursor;
        self.cursor_char = cursor_char;
        self.selection = selection;
        if let Some((path, request)) = structured_request {
            if dirty {
                self.notify_error(i18n::t("The visual source changed. Click its edit button again."));
            } else {
                self.open_visual_edit_request(&path, request);
            }
        }
    }

    pub(crate) fn check_spelling(&mut self) {
        if self.spell_languages.is_empty()
            && let Ok(value) = self.session.execute("spell.languages", &serde_json::json!({}))
        {
            self.spell_languages = serde_json::from_value(value["languages"].clone()).unwrap_or_default();
            self.spell_default = value["default"].as_str().map(str::to_owned);
        }
        let params = self.spell_language.as_ref().map_or_else(|| serde_json::json!({}), |language| serde_json::json!({ "language": language }));
        match self.session.execute("spell.check", &params) {
            Ok(value) => {
                self.spell_issues = serde_json::from_value(value["issues"].clone()).unwrap_or_default();
                self.spell_path = self.session.active_document().map(|document| document.path.clone());
                self.spell_revision = Some(self.session.revision());
                self.spell_open = true;
                self.spell_focus = true;
                let count = self.spell_issues.len();
                if count == 0 {
                    self.notify(i18n::t("No possible spelling issues"));
                } else {
                    self.notify(if count == 1 {
                        i18n::t("1 possible spelling issue").to_string()
                    } else {
                        i18n::tf("{count} possible spelling issues", &[("count", &count.to_string())])
                    });
                }
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn spell_char_ranges(&self, path: Option<&Path>) -> Vec<(usize, usize)> {
        if path != self.spell_path.as_deref() || self.spell_revision != Some(self.session.revision()) {
            return Vec::new();
        }
        self.spell_issues.iter().map(|issue| (issue.start, issue.end)).collect()
    }

    pub(crate) fn spelling_is_current(&self, path: &Path) -> bool {
        self.spell_path.as_deref() == Some(path) && self.spell_revision == Some(self.session.revision())
    }

    pub(crate) fn add_to_spelling_dictionary(&mut self, word: &str) {
        match self.session.execute("spell.ignore", &serde_json::json!({ "word": word })) {
            Ok(_) => {
                self.spell_issues.retain(|issue| !issue.word.eq_ignore_ascii_case(word));
                self.notify(i18n::tf("Added {word} to the spelling dictionary", &[("word", word)]));
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn goto_spelling_issue(&mut self, index: usize) {
        let Some(issue) = self.spell_issues.get(index) else { return };
        let Some(path) = self.session.active_document().map(|document| document.path.clone()) else { return };
        if !self.spelling_is_current(&path) {
            self.notify_error(i18n::t("The spelling check belongs to another file or the text changed; recheck spelling."));
            return;
        }
        self.editor_cursor = Some((path.clone(), issue.start));
        self.editor_goto = Some((path, issue.line));
    }

    pub(crate) fn apply_spelling(&mut self, index: usize, suggestion: String) {
        let Some(issue) = self.spell_issues.get(index).cloned() else { return };
        let Some(path) = self.session.active_document().map(|document| document.path.clone()) else { return };
        if !self.spelling_is_current(&path) {
            self.notify_error(i18n::t("The spelling check belongs to another file or the text changed; recheck spelling."));
            return;
        }
        let params = serde_json::json!({
            "path": path,
            "start": issue.start,
            "end": issue.end,
            "original": issue.word,
            "replacement": suggestion,
        });
        match self.session.execute("editor.replace_range", &params) {
            Ok(value) => {
                if let Some(cursor) = value["cursor"].as_u64().and_then(|cursor| usize::try_from(cursor).ok()) {
                    self.editor_cursor = Some((path, cursor));
                }
                self.check_spelling();
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn show_spelling(&mut self, _ctx: &egui::Context) {
        if !self.spell_open || self.host_has_dialog(dialogs::SPELLING) {
            return;
        }
        self.dialogs.open(dialogs::AppDialog::Spelling {
            issues: self.spell_issues.clone(),
            languages: self.spell_languages.clone(),
            language: self.spell_language.clone(),
            path: self.spell_path.as_ref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned()),
            focus: self.spell_focus,
        });
    }

    /// The outline entry of the section holding the cursor in the active file.
    pub(crate) fn current_outline(&self) -> Option<usize> {
        let path = self.session.active_document().map(|document| document.path.clone())?;
        self.outline.iter().enumerate().filter(|(_, entry)| entry.file == path && entry.line <= self.cursor.0).map(|(index, _)| index).next_back()
    }

    pub(crate) fn go_to_definition(&mut self) {
        match self.session.execute("editor.definition", &serde_json::json!({ "cursor": self.cursor_char })) {
            Ok(value) => match value["path"].as_str() {
                Some(path) => {
                    let line = value["line"].as_u64().unwrap_or(1) as u32;
                    let column = value["column"].as_u64().unwrap_or(1) as u32;
                    self.open_definition_location(PathBuf::from(path), line, column);
                }
                None => self.notify_error(i18n::t("No definition found for this key")),
            },
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    /// Opens checked literal references, or the existing provider's results
    /// for a build-defined symbol under the caret.
    pub(crate) fn find_references(&mut self) {
        match self.session.execute("semantic.references", &serde_json::json!({ "offset": self.cursor_char })) {
            Ok(value) => {
                let literal = value["scope"] == "literal";
                let truncated = value["truncated"].as_bool() == Some(true);
                let complete = value["complete"].as_bool() == Some(true);
                let ambiguous = value["ambiguous_declaration"].as_bool() == Some(true);
                let unsupported = value["unsupported_origin"].as_bool() == Some(true);
                let revision = value["revision"].as_u64();
                let locations: Vec<dialogs::ReferenceDialogRow> = value["locations"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|location| {
                        let path = PathBuf::from(location["path"].as_str()?);
                        let line = u32::try_from(location["line"].as_u64()?).ok()?;
                        let column = u32::try_from(location["column"].as_u64()?).ok()?;
                        let label = self.session.project().map(|project| project.relative(&path)).unwrap_or_else(|| path.display().to_string());
                        let checked = if literal { Some((revision?, location["source_digest"].as_str()?.to_owned())) } else { None };
                        Some(dialogs::ReferenceDialogRow { path, line, column, label, checked, declaration: location["kind"] == "declaration" })
                    })
                    .collect();
                let mut notes = Vec::new();
                if unsupported {
                    notes.push(i18n::t("Place the caret on a valid bibliography entry key.").to_owned());
                } else if literal {
                    notes.push(i18n::t("Literal source matches only (not macro expansion).").to_owned());
                    if truncated {
                        notes.push(i18n::t("Showing at most 500 locations; more matches were omitted.").to_owned());
                    } else if !complete && !ambiguous {
                        notes.push(i18n::t("Could not verify all checked sources. Refresh or recover the project and try again.").to_owned());
                    }
                    if value["declarations"].as_u64().is_some_and(|count| count > 1) {
                        notes.push(i18n::t("Multiple literal definitions were found.").to_owned());
                    }
                }
                self.dialogs.open(dialogs::AppDialog::References { locations, notes, show_empty: !literal || complete });
            }
            Err(error) => self.notify_error(error.to_string()),
        }
    }

    pub(crate) fn open_checked_reference_location(&mut self, path: PathBuf, line: u32, column: u32, revision: u64, digest: &str) {
        if self.session.open_checked_literal_reference(&path, revision, digest).is_err() {
            self.notify_error(i18n::t("The reference location changed. Find references again."));
            return;
        }
        self.activate_document();
        self.workspace_scroll_pending = None;
        if let Some(document) = self.session.active_document() {
            let offset = char_offset_for_line(&document.text, line) + column.saturating_sub(1) as usize;
            self.editor_goto = Some((document.path.clone(), line));
            self.editor_cursor = Some((document.path.clone(), offset.min(document.text.chars().count())));
        }
    }

    pub(crate) fn open_definition_location(&mut self, path: PathBuf, line: u32, column: u32) {
        self.open_file_at(&path, line);
        if let Some(document) = self.session.active_document()
            && document.path == path
        {
            let offset = char_offset_for_line(&document.text, line);
            let offset = offset + column.saturating_sub(1) as usize;
            self.editor_cursor = Some((document.path.clone(), offset.min(document.text.chars().count())));
        }
    }
}
/// Heading levels, Normal … Subparagraph, as Overleaf's Format menu lists them.
pub(crate) fn heading_menu(ui: &mut Ui) -> Option<format::FormatAction> {
    heading_menu_inner(ui, None)
}

fn heading_menu_inner(ui: &mut Ui, action_scope: Option<egui::Id>) -> Option<format::FormatAction> {
    let mut chosen = None;
    for (level, label) in format::HEADING_LABELS.iter().enumerate() {
        let response = if let Some(scope) = action_scope {
            components::toolbar_menu_item(ui, scope.with(("heading-level", level)), i18n::t(label), None)
        } else {
            components::menu_item(ui, i18n::t(label), true)
        };
        if response.clicked() && (action_scope.is_none() || chosen.is_none()) {
            if response.has_focus() {
                crate::review_panel::consume_activation_text(ui);
            }
            chosen = Some(format::FormatAction::Heading(level as u8));
            ui.close();
        }
    }
    chosen
}

pub(crate) fn format_menu(ui: &mut Ui, typst: bool, enabled: bool) -> Option<format::FormatAction> {
    let mut chosen = None;
    // Ctrl/⌘ B and I, as Overleaf binds them.
    for (label, action, key) in [("Bold", format::FormatAction::Bold, "B"), ("Italics", format::FormatAction::Italic, "I")] {
        if components::editor_menu_edit(ui, i18n::t(label), Some(&components::chord(key)), enabled) {
            chosen = Some(action);
            ui.close();
        }
    }
    components::menu_separator(ui);
    for (label, action) in [
        ("Bullet list", format::FormatAction::BulletList),
        ("Numbered list", format::FormatAction::NumberedList),
        ("Increase indentation", format::FormatAction::Indent),
        ("Decrease indentation", format::FormatAction::Outdent),
    ] {
        if components::editor_menu_edit(ui, i18n::t(label), None, enabled) {
            chosen = Some(action);
            ui.close();
        }
    }
    components::menu_separator(ui);
    let headings = format::HEADING_LABELS.map(|label| (label, None));
    // Categories are navigation only; even without D their children are
    // visible with the same disabled action predicates as the old flat menu.
    components::grouped_submenu(ui, "format-styles", i18n::t("Styles"), &headings, false, |ui| {
        ui.add_enabled_ui(enabled, |ui| {
            if let Some(action) = heading_menu(ui) {
                chosen = Some(action);
            }
        });
    });
    if !typst {
        components::grouped_submenu(
            ui,
            "format-alignment",
            i18n::t("Alignment"),
            &[("Center", None), ("Flush left", None), ("Flush right", None)],
            false,
            |ui| {
                for (label, action) in [
                    ("Center", format::FormatAction::Center),
                    ("Flush left", format::FormatAction::FlushLeft),
                    ("Flush right", format::FormatAction::FlushRight),
                ] {
                    if components::editor_menu_edit(ui, i18n::t(label), None, enabled) {
                        chosen = Some(action);
                        ui.close();
                    }
                }
            },
        );
    }
    chosen
}

/// Local PDF-only preflight notes: size and page-size consistency. Fonts, metadata and PDF/UA/X
/// need a real validator, so they are not guessed here.
/// Read-only facts from a PDF for the submission check: metadata, embedded font names, page
/// count/size and file size. It never claims PDF/A, PDF/X or PDF/UA compliance.
#[derive(Clone, Default)]
pub(crate) struct PdfReport {
    pub bytes: u64,
    pub pages: usize,
    pub page_size: Option<(u32, u32)>,
    pub title: Option<String>,
    pub author: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    pub fonts: Vec<String>,
}

#[cfg(test)]
pub(crate) fn pdf_report(path: &Path) -> Option<PdfReport> {
    let bytes = std::fs::read(path).ok()?;
    inspect_pdf_bytes(&bytes).0
}

/// Exact-byte content digest used with the actual checked file identity. Reuse
/// the existing SHA-256 implementation, not a pathname/mtime cache key.
pub(crate) fn pdf_content_fingerprint(bytes: &[u8]) -> String {
    format!("{}:{}", bytes.len(), pho_typeset_engine::review_exchange::source_digest(bytes))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PdfCacheKey {
    pub path: PathBuf,
    pub fingerprint: String,
}

#[derive(Clone, Default)]
pub(crate) struct PdfInspection {
    pub notes: Vec<String>,
    pub report: Option<PdfReport>,
}

pub(crate) struct PdfWorkerResult {
    pub inspection: PdfInspection,
    pub validation: Option<PdfValidation>,
}

/// Reads and inspects a PDF once on a worker: notes, metadata/font report and optional profile
/// validation all share the same bytes. Returns `None` when cancelled, unreadable or if the file
/// no longer matches `key` (a stale result is never cached).
pub(crate) fn analyze_pdf(
    file: &pho_typeset_engine::pdf_preview::PreviewFile,
    key: &PdfCacheKey,
    profile: Option<&str>,
    cancel: &std::sync::atomic::AtomicBool,
    stage: &std::sync::atomic::AtomicU8,
) -> Option<PdfWorkerResult> {
    use std::sync::atomic::Ordering;
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    if file.path() != key.path {
        return None;
    }
    stage.store(0, Ordering::Relaxed);
    let bytes = file.read(|| cancel.load(Ordering::Relaxed)).ok()??;
    if pdf_content_fingerprint(&bytes) != key.fingerprint || cancel.load(Ordering::Relaxed) {
        return None;
    }
    stage.store(1, Ordering::Relaxed);
    let (report, notes) = inspect_pdf_bytes(&bytes);
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    let validation = profile.map(|profile| {
        stage.store(2, Ordering::Relaxed);
        validate_pdf_bytes_profile(&bytes, profile)
    });
    if cancel.load(Ordering::Relaxed) || file.verify().is_err() {
        return None;
    }
    Some(PdfWorkerResult { inspection: PdfInspection { notes, report }, validation })
}

/// Parses the PDF once for both the submission notes and the details report.
pub(crate) fn inspect_pdf_bytes(bytes: &[u8]) -> (Option<PdfReport>, Vec<String>) {
    const LARGE: u64 = 50 * 1024 * 1024;
    let length = bytes.len() as u64;
    let mut notes = Vec::new();
    if length > LARGE {
        notes.push(i18n::t("The PDF is larger than 50 MB; check image resolution and embedded fonts.").to_owned());
    }
    if length > 256 * 1024 * 1024 {
        return (None, notes);
    }
    let Ok(document) = pho_pdf::open_slice(bytes, None) else { return (None, notes) };
    let decode = |value: &Option<Vec<u8>>| -> Option<String> {
        let value = value.as_ref()?;
        let decoded = if value.starts_with(&[0xFE, 0xFF]) {
            let (chunks, _) = value[2..].as_chunks::<2>();
            let units: Vec<u16> = chunks.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
            String::from_utf16_lossy(&units)
        } else {
            String::from_utf8_lossy(value).trim_start_matches('\u{feff}').to_owned()
        };
        let trimmed = decoded.trim().trim_matches('\0').trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    };
    let info = document.metadata();
    let title = decode(&info.title);
    let author = decode(&info.author);
    let creator = decode(&info.creator);
    let producer = decode(&info.producer);
    let pages: Vec<_> = document.pages().iter().collect();
    let unit = pho_pdf::raster::Options { scale: [1.0, 1.0], ..Default::default() };
    let sizes: Vec<Option<(u32, u32)>> =
        pages.iter().map(|page| pho_pdf::raster::dimensions(page, &unit).ok().map(|size| (size[0], size[1]))).collect();
    let page_size = sizes.first().copied().flatten();
    if let Some(first) = page_size
        && sizes.iter().flatten().any(|size| *size != first)
    {
        notes.push(i18n::t("The PDF pages do not all have the same size.").to_owned());
    }
    let mut fonts = std::collections::BTreeSet::new();
    for page in &pages {
        let fonts_dict = &page.resources().fonts;
        for key in fonts_dict.keys() {
            if let Some(font) = fonts_dict.get::<pho_pdf::syntax::object::Dict<'_>>(key.as_ref()) {
                let name = font
                    .get::<pho_pdf::syntax::object::Name<'_>>("BaseFont")
                    .map(|name| name.as_str().trim_start_matches('/').to_owned())
                    .or_else(|| font.get::<pho_pdf::syntax::object::Name<'_>>("FontName").map(|name| name.as_str().to_owned()))
                    .unwrap_or_else(|| String::from_utf8_lossy(key.as_ref()).into_owned());
                if !name.is_empty() {
                    fonts.insert(name);
                }
            }
        }
    }
    (Some(PdfReport { bytes: length, pages: pages.len(), page_size, title, author, creator, producer, fonts: fonts.into_iter().collect() }), notes)
}

/// Char offsets of one 1-based line (without its newline) for AI rewrite previews.
pub(crate) fn line_char_range(text: &str, line: u32) -> Option<(usize, usize)> {
    if line == 0 {
        return None;
    }
    let target = line as usize - 1;
    let mut start_chars = 0usize;
    for (line_index, raw) in text.split_inclusive('\n').enumerate() {
        let content = raw.strip_suffix('\n').unwrap_or(raw);
        let chars = content.chars().count();
        if line_index == target {
            return (chars > 0).then_some((start_chars, start_chars + chars));
        }
        start_chars += raw.chars().count();
    }
    None
}

/// Result of an explicit, rule-based PDF/A or PDF/UA check; not a certification.
#[derive(Clone, Default)]
pub(crate) struct PdfValidation {
    pub profile: String,
    pub compliant: bool,
    pub passed: usize,
    pub failed: usize,
    pub total: usize,
    pub failures: Vec<String>,
    pub error: Option<String>,
}

pub(crate) const PDF_VALIDATION_PROFILES: [(&str, &str); 5] =
    [("2b", "PDF/A-2b"), ("2u", "PDF/A-2u"), ("3b", "PDF/A-3b"), ("1b", "PDF/A-1b"), ("ua1", "PDF/UA-1")];

/// Validates PDF bytes against one implemented profile with page_validation's bounded parser.
pub(crate) fn validate_pdf_bytes_profile(bytes: &[u8], profile: &str) -> PdfValidation {
    let parsed: page_validation::ValidationProfile = match profile.parse() {
        Ok(profile) => profile,
        Err(error) => return PdfValidation { error: Some(error.to_string()), ..Default::default() },
    };
    let options = page_validation::ValidationOptions::default().profile(parsed);
    match page_validation::validate_pdf_bytes(bytes, &options) {
        Ok(report) => PdfValidation {
            profile: parsed.to_string(),
            compliant: report.is_compliant,
            passed: report.rules.passed,
            failed: report.rules.failed,
            total: report.rules.total,
            failures: report.failures.iter().take(12).map(|failure| format!("[{0}] {1}", failure.rule_id, failure.message)).collect(),
            error: None,
        },
        Err(error) => PdfValidation { profile: parsed.to_string(), error: Some(error.to_string()), ..Default::default() },
    }
}

/// Validates `path` against one implemented profile; used by tests and standalone checks.
#[cfg(test)]
pub(crate) fn validate_pdf_profile(path: &Path, profile: &str) -> PdfValidation {
    let parsed: page_validation::ValidationProfile = match profile.parse() {
        Ok(profile) => profile,
        Err(error) => return PdfValidation { error: Some(error.to_string()), ..Default::default() },
    };
    let options = page_validation::ValidationOptions::default().profile(parsed);
    match page_validation::validate_pdf(path, &options) {
        Ok(report) => PdfValidation {
            profile: parsed.to_string(),
            compliant: report.is_compliant,
            passed: report.rules.passed,
            failed: report.rules.failed,
            total: report.rules.total,
            failures: report.failures.iter().take(12).map(|failure| format!("[{0}] {1}", failure.rule_id, failure.message)).collect(),
            error: None,
        },
        Err(error) => PdfValidation { profile: parsed.to_string(), error: Some(error.to_string()), ..Default::default() },
    }
}

#[cfg(test)]
pub(crate) fn pdf_preflight_notes(path: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
    inspect_pdf_bytes(&bytes).1
}

/// The command line that starts the MCP server for `root`, quoting a path with spaces.
pub(crate) fn mcp_command(root: Option<&str>) -> String {
    let project = match root {
        Some(root) if root.contains(char::is_whitespace) => format!("\"{}\"", root.replace('"', "\\\"")),
        Some(root) => root.to_owned(),
        None => "<project-folder>".into(),
    };
    format!("pho-typeset-cli mcp {project}")
}

/// The last few audit lines, bounded so a huge log cannot stall the dialog.
pub(crate) fn mcp_audit_tail(path: &std::path::Path) -> Vec<String> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else { return Vec::new() };
    const TAIL_BYTES: u64 = 64 * 1024;
    let len = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
    if len > TAIL_BYTES {
        let _ = file.seek(SeekFrom::Start(len - TAIL_BYTES));
    }
    let mut bytes = Vec::new();
    if file.take(TAIL_BYTES).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text.lines().filter(|line| !line.trim().is_empty()).map(str::to_owned).collect();
    if lines.len() > 50 {
        lines.drain(..lines.len() - 50);
    }
    lines
}

/// Where the rendered first page of `kind` is cached: per-user state, keyed by the template text.
/// A template preview compiling on a worker thread; replacing it cancels the old compile.
pub(crate) struct TemplateRenderJob {
    pub(crate) kind: TemplateKind,
    pub(crate) cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) rx: std::sync::mpsc::Receiver<Result<egui::ColorImage, String>>,
}

impl Drop for TemplateRenderJob {
    fn drop(&mut self) {
        self.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

fn render_template_image(
    kind: TemplateKind,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    cache: Option<PathBuf>,
) -> Result<egui::ColorImage, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |age| age.as_nanos());
    let dir = std::env::temp_dir().join(format!("pho-typeset-template-{}-{stamp}", std::process::id()));
    let result = (|| -> Result<egui::ColorImage, String> {
        std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
        std::fs::write(dir.join(kind.file()), kind.content()).map_err(|error| error.to_string())?;
        for (relative, body) in kind.files() {
            let path = dir.join(relative);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            std::fs::write(path, body).map_err(|error| error.to_string())?;
        }
        let project = pho_typeset_project::Project::open(&dir).map_err(|error| error.to_string())?;
        let toolchain = pho_typeset_build::Toolchain::detect();
        let plan = pho_typeset_build::plan_trusted(&project, &toolchain, None).map_err(|error| error.to_string())?;
        let outcome = pho_typeset_build::run(&plan, cancel).map_err(|error| error.to_string())?;
        if outcome.cancelled {
            return Err("the template render was cancelled".into());
        }
        if !outcome.success || !outcome.pdf_ready {
            return Err("the template did not compile; check the compiler is installed".into());
        }
        let bytes = std::fs::read(&plan.pdf_path).map_err(|error| error.to_string())?;
        let image = crate::math_preview::rasterize_width(&bytes, 480.0)?;
        if let Some(path) = &cache {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = image::save_buffer(path, image.as_raw(), image.size[0] as u32, image.size[1] as u32, image::ExtendedColorType::Rgba8);
        }
        Ok(image)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

pub(crate) fn template_cache_path(kind: TemplateKind) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut hasher);
    kind.content().hash(&mut hasher);
    for (name, body) in kind.files() {
        name.hash(&mut hasher);
        body.hash(&mut hasher);
    }
    let base = crate::recovery_directory()?.parent()?.join("template-previews");
    Some(base.join(format!("{:016x}.png", hasher.finish())))
}

/// A citation or label card beside the mouse, after the pointer rested on a token.
fn show_semantic_hover(ctx: &egui::Context, pointer: egui::Pos2, text: &str) {
    let tokens = crate::theme::tokens_ctx(ctx);
    egui::Area::new(egui::Id::unique("pho-typeset-semantic-hover"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pointer + vec2(12.0, 16.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(tokens.raised)
                .stroke(egui::Stroke::new(1.0, tokens.separator))
                .corner_radius(crate::theme::radius::MD)
                .inner_margin(egui::Margin::same(crate::theme::spacing::SM as i8))
                .show(ui, |ui| {
                    ui.set_max_width(360.0);
                    ui.label(egui::RichText::new(text).small().color(tokens.text_secondary));
                });
        });
}

/// What a formula needs to compile: the toolchain, and the macros the main file's preamble defines.
fn typst_inputs(session: &mut Session) -> (pho_typeset_build::Toolchain, String) {
    #[cfg(test)]
    assert!(!FORBID_FORMULA_INPUTS.get(), "held equation requested Typst inputs");
    let toolchain = session.toolchain().clone();
    let main = session.project().map(|project| project.main().to_path_buf());
    let source = main
        .and_then(|main| {
            session
                .documents()
                .iter()
                .find(|document| document.path == main)
                .map(|document| document.text.clone())
                .or_else(|| std::fs::read_to_string(main).ok())
        })
        .unwrap_or_default();
    (toolchain, math_preview::typst_macros(&source))
}

#[cfg(test)]
thread_local! {
    static FORBID_FORMULA_INPUTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Actual held-frame regression: fail before reading source/macros or
/// starting a real TeX worker, if any old preview route reaches its inputs.
#[cfg(test)]
pub(crate) fn without_formula_inputs_for_test<T>(test: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FORBID_FORMULA_INPUTS.set(false);
        }
    }
    assert!(!FORBID_FORMULA_INPUTS.replace(true));
    let _reset = Reset;
    test()
}

fn math_inputs(session: &mut Session) -> (pho_typeset_build::Toolchain, String) {
    #[cfg(test)]
    assert!(!FORBID_FORMULA_INPUTS.get(), "held equation requested math inputs");
    let toolchain = session.toolchain().clone();
    let main = session.project().map(|project| project.main().to_path_buf());
    let preamble = main
        .and_then(|main| {
            session
                .documents()
                .iter()
                .find(|document| document.path == main)
                .map(|document| document.text.clone())
                .or_else(|| std::fs::read_to_string(main).ok())
        })
        .unwrap_or_default();
    (toolchain, math_preview::macros(&preamble))
}
