//! Painted navigation widgets: the rail item, the editor tab and the list row.
//!
//! All three share one state model from [`theme::Tokens`]: transparent at rest, `hover` under
//! the pointer, `pressed` while held, `selected` fill plus an accent bar when chosen, and the
//! focus ring while focused. Each is one focusable widget with an AccessKit role and name, so
//! Tab reaches it and Enter or Space activates it.

use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, TextStyle, Ui, WidgetText, pos2, vec2};
use pho_behavior::IconId;
use pho_ui::primitives::{IconSpec, paint_icon};
use pho_ui::runtime::env::Direction;
use pho_ui::style::DataColor;

use crate::theme::{self, Tokens, radius, size, spacing};

/// Icon size in the rail.
const RAIL_ICON: f32 = 22.0;
/// Reserved icon column in rows; keep the text and hit geometry unchanged.
const ROW_ICON: f32 = 16.0;
/// Actual Fluent glyph side inside the row, compensating the viewBox padding.
const ROW_GLYPH: f32 = 18.0;
/// Close mark size in tabs.
const TAB_CLOSE: f32 = 16.0;
/// Size of the disclosure chevron.
const CHEVRON: f32 = 14.0;
/// Thickness of the accent bar that marks the selected item.
const INDICATOR: f32 = 3.0;
/// Indent per nesting level in rows.
pub(crate) const INDENT: f32 = 16.0;

/// Paints a registered Fluent icon centred in `rect` at the rect's size, in `color`.
pub(crate) fn paint_symbol(ui: &Ui, icon: &'static str, rect: Rect, color: Color32) {
    let env = pho_ui::runtime::env::Env::of(ui);
    let spec = IconSpec::svg(IconId::new(icon)).data_color(DataColor::new(color));
    paint_icon(ui.painter(), &env.tokens, Direction::Ltr, rect, &spec);
}

/// Paints the dialog close action over craft-ui's native title-row close button. The native
/// button keeps the title-row slot, focus trap and AccessKit role; this overlay repaints it
/// with breathing room above the header rule and returns true on a pointer click.
pub(crate) fn dialog_close_overlay(ctx: &egui::Context, key: &'static str, dialog: Rect, top: bool) -> bool {
    if !top {
        return false;
    }
    let tokens = theme::tokens_ctx(ctx);
    let size = size::SLIM;
    let right = dialog.right() - size::DIALOG_HEADER_INSET;
    let pos = pos2(right - size, dialog.top() + size::DIALOG_HEADER_INSET + (size::CONTROL - size) / 2.0);
    let visual = Rect::from_min_size(pos, vec2(size, size));
    let cover =
        Rect::from_min_max(pos2(visual.left(), dialog.top() + size::DIALOG_HEADER_INSET), pos2(right, dialog.top() + size::DIALOG_HEADER - 1.0));
    let mut clicked = false;
    egui::Area::new(egui::Id::unique(("pho-typeset-dialog-close", key))).order(egui::Order::Tooltip).fixed_pos(pos).interactable(true).show(
        ctx,
        |ui| {
            let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::CLICK);
            let hovered = response.hovered();
            let pressed = response.is_pointer_button_down_on();
            if response.clicked() {
                clicked = true;
            }
            if hovered {
                let _ = response.on_hover_text(crate::i18n::t("Close"));
            }
            let painter = ui.painter();
            painter.rect_filled(cover, 0.0, tokens.dialog);
            let fill = if pressed {
                Some(tokens.raised.lerp_to_gamma(tokens.text_primary, 0.18))
            } else if hovered {
                Some(tokens.raised.lerp_to_gamma(tokens.text_primary, 0.10))
            } else {
                None
            };
            if let Some(fill) = fill {
                painter.rect_filled(rect, radius::CONTAINER, fill);
            }
            paint_symbol(ui, crate::icons::CLOSE, Rect::from_center_size(rect.center(), vec2(ROW_GLYPH, ROW_GLYPH)), tokens.text_primary);
            let focused =
                ctx.memory(|memory| memory.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|response| response.rect.intersects(cover));
            if focused {
                painter.rect_stroke(rect, radius::CONTAINER, Stroke::new(2.0, tokens.focus_ring), StrokeKind::Inside);
            }
        },
    );
    clicked
}

/// The background of an item in its current state.
fn state_fill(tokens: &Tokens, response: &Response, selected: bool) -> Color32 {
    state_fill_hovered(tokens, response, selected, response.hovered())
}

/// [`state_fill`] with the hover decided by the caller: a row stays hovered while the pointer is
/// on a button drawn over it.
fn state_fill_hovered(tokens: &Tokens, response: &Response, selected: bool, hovered: bool) -> Color32 {
    if response.is_pointer_button_down_on() {
        tokens.pressed
    } else if selected {
        tokens.selected
    } else {
        // Hover fades in and out; egui stops repainting once the fade is done.
        let shown = response.ctx.animate_bool_with_time(response.id.with("hover"), hovered, theme::motion::FAST);
        tokens.hover.gamma_multiply(shown)
    }
}

/// Names `response` for AccessKit with `role`, marking it selected the way tabs and list items
/// are (egui's own `selected` becomes a toggle state, which screen readers announce as a switch).
fn describe(response: &Response, role: egui::Role, label: &str, selected: bool) {
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, label));
    response.ctx.accesskit_node_builder(response.id, |node| node.set_selected(selected));
}

/// Item text: primary while chosen or under the pointer, secondary at rest.
fn text_color(tokens: &Tokens, active: bool) -> Color32 {
    if active { tokens.text_primary } else { tokens.text_secondary }
}

fn focus_ring(ui: &Ui, tokens: &Tokens, response: &Response, rect: Rect, corner: f32) {
    focus_ring_ink(ui, response, rect, corner, tokens.focus_ring);
}

fn focus_ring_ink(ui: &Ui, response: &Response, rect: Rect, corner: f32, ink: Color32) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect, corner, Stroke::new(2.0, ink), StrokeKind::Inside);
    }
}

fn action_fill(action: theme::ActionColors, response: &Response) -> Color32 {
    if response.is_pointer_button_down_on() {
        action.pressed
    } else if response.hovered() {
        action.hover
    } else {
        action.rest
    }
}

/// A rail tab: switches the side panel to the one it names. Selected while that panel shows.
pub(crate) fn rail_tab(ui: &mut Ui, icon: &'static str, label: &str, selected: bool) -> Response {
    rail_item(ui, icon, label, selected, true)
}

/// A rail button that opens something else (a view, a dialog); `active` while it is open.
pub(crate) fn rail_button(ui: &mut Ui, icon: &'static str, label: &str, active: bool) -> Response {
    rail_item(ui, icon, label, active, false)
}

/// A square with a large icon, named in the tooltip.
fn rail_item(ui: &mut Ui, icon: &'static str, label: &str, selected: bool, tab: bool) -> Response {
    let tokens = theme::tokens(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(size::RAIL_BUTTON, size::RAIL_BUTTON), Sense::click());
    if tab {
        describe(&response, egui::Role::Tab, label, selected);
    } else {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    }
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, radius::MD, state_fill(&tokens, &response, selected));
        if selected {
            // The bar sits on the rail's leading edge, outside the button square.
            // In the rail's gutter, left of the button square, so it never cuts the rounded fill.
            let gutter = (size::RAIL - size::RAIL_BUTTON) / 2.0;
            let bar = Rect::from_min_size(pos2(rect.left() - gutter, rect.top() + 8.0), vec2(INDICATOR, rect.height() - 16.0));
            ui.painter().rect_filled(bar, CornerRadius::same(2), tokens.accent_text);
        }
        let color = if selected {
            tokens.accent_text
        } else if response.hovered() {
            tokens.text_primary
        } else {
            tokens.text_secondary
        };
        paint_symbol(ui, icon, Rect::from_center_size(rect.center(), vec2(RAIL_ICON, RAIL_ICON)), color);
        focus_ring(ui, &tokens, &response, rect, radius::MD);
    }
    response.on_hover_text(label)
}

const SWITCH_INSET: f32 = 2.0;

/// Minimum and preferred widths of the actual translated selector, including its track inset.
/// This is text measurement only; no extra radio buttons enter the input/accessibility tree.
pub(crate) fn toolbar_switch_widths(ui: &Ui, labels: &[&str]) -> (f32, f32) {
    let text_width: f32 = toolbar_switch_labels(ui, labels).iter().map(|galley| galley.size().x).sum();
    let base = text_width + SWITCH_INSET * 2.0;
    (base + labels.len() as f32 * spacing::XS, base + labels.len() as f32 * spacing::MD * 2.0)
}

fn toolbar_switch_labels(ui: &Ui, labels: &[&str]) -> Vec<std::sync::Arc<egui::Galley>> {
    let font = ui.style().text_styles.get(&TextStyle::Body).cloned().unwrap_or_default();
    labels.iter().map(|label| ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER)).collect()
}

/// A compact two-to-four-way switch for a toolbar (Code | Reading), as tall as the Compile bar.
/// Sized from its own labels, so it never elides; each segment is a radio button for AccessKit.
/// Returns the segment clicked this frame.
pub(crate) fn toolbar_switch(ui: &mut Ui, id_salt: &str, labels: &[&str], selected: usize) -> Option<usize> {
    let tokens = theme::tokens(ui);
    // Laid out without a colour, so each segment paints its text in its own state's colour.
    let galleys = toolbar_switch_labels(ui, labels);
    let inset = SWITCH_INSET;
    let text_width: f32 = galleys.iter().map(|galley| galley.size().x).sum();
    let padding = ((ui.available_width() - text_width - inset * 2.0) / labels.len() as f32).clamp(spacing::XS, spacing::MD * 2.0);
    let widths: Vec<f32> = galleys.iter().map(|galley| galley.size().x + padding).collect();
    // Overleaf's Code | Visual: a filled pill track, the chosen side an accent pill in it.
    let size = vec2(widths.iter().sum::<f32>() + inset * 2.0, size::SWITCH);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let id = ui.make_persistent_id(id_salt);
    let mut clicked = None;
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, rect.height() / 2.0, tokens.selected);
    }
    let mut x = rect.left() + inset;
    for (index, (galley, width)) in galleys.into_iter().zip(widths).enumerate() {
        let part = Rect::from_min_size(pos2(x, rect.top() + inset), vec2(width, rect.height() - inset * 2.0));
        x += width;
        let response = ui.interact(part, id.with(index), Sense::click());
        let on = index == selected;
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, labels[index]));
        if response.clicked() {
            clicked = Some(index);
        }
        if ui.is_rect_visible(part) {
            let round = part.height() / 2.0;
            let fill = if on { action_fill(tokens.primary_action(), &response) } else { state_fill(&tokens, &response, false) };
            ui.painter().rect_filled(part, round, fill);
            let color = if on { tokens.on_accent } else { tokens.text_primary };
            ui.painter().galley(part.center() - galley.size() / 2.0, galley, color);
            focus_ring_ink(ui, &response, part, round, if on { tokens.on_accent } else { tokens.focus_ring });
        }
    }
    clicked
}

/// What the Compile control reports.
pub(crate) struct SplitAction<T> {
    /// The main part ran: a click, Enter or Space on it, or an AccessKit click.
    pub activated: bool,
    /// The entry picked from the arrow's menu.
    pub chosen: Option<T>,
}

/// The toolbar's main action with a menu: a slim Fluent-inspired accent control
/// with the icon and the label, a hairline, then a narrow arrow part that opens `entries`. Each
/// part has its own hover and press, its own focus stop and accessible name.
#[allow(clippy::too_many_arguments)]
pub(crate) fn split_action<T: pho_behavior::Value>(
    ui: &mut Ui,
    id_salt: &str,
    icon: &'static str,
    label: &str,
    menu_label: &str,
    entries: &[pho_ui::contract::Entry<T>],
    enabled: bool,
    action: theme::ActionColors,
) -> SplitAction<T> {
    use pho_ui::contract::Trigger;
    let tokens = theme::tokens(ui);
    let font = ui.style().text_styles.get(&crate::fonts::label()).cloned().unwrap_or_default();
    let text = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    // Keep the 24-point height, existing text allocation and independent 26-point arrow.
    // The outside corners match the other text buttons; the shared edge remains straight.
    let (pad, icon_side, gap) = (spacing::LG, ROW_ICON - 2.0, spacing::XS + 2.0);
    let main_width = pad + icon_side + gap + text.size().x + spacing::MD;
    let size = vec2(main_width + size::SPLIT_ARROW, size::SLIM);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let main_rect = Rect::from_min_size(rect.min, vec2(main_width, size::SLIM));
    let arrow_rect = Rect::from_min_max(egui::pos2(main_rect.right(), rect.top()), rect.max);
    let id = ui.make_persistent_id(id_salt);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let main = ui.interact(main_rect, id.with("main"), sense);
    let arrow = ui.interact(arrow_rect, id.with("arrow"), sense);
    main.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, menu_label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let base = if enabled { action.rest } else { tokens.disabled_fill };
        let ink = if enabled { action.ink } else { tokens.disabled_text };
        let round = radius::MD;
        painter.rect_filled(rect, round, base);
        let r = round as u8;
        if enabled {
            let main_fill = action_fill(action, &main);
            let arrow_fill = action_fill(action, &arrow);
            painter.rect_filled(main_rect, egui::CornerRadius { nw: r, sw: r, ne: 0, se: 0 }, main_fill);
            painter.rect_filled(arrow_rect, egui::CornerRadius { nw: 0, sw: 0, ne: r, se: r }, arrow_fill);
        }
        let edge = if enabled { action.edge } else { Some(tokens.control_border) };
        if let Some(edge) = edge {
            painter.rect_stroke(rect, round, Stroke::new(1.0, edge), StrokeKind::Inside);
        }
        let icon_rect = Rect::from_center_size(egui::pos2(main_rect.left() + pad + icon_side / 2.0, rect.center().y), vec2(icon_side, icon_side));
        paint_symbol(ui, icon, icon_rect.expand(1.0), ink);
        let text_pos = egui::pos2(icon_rect.right() + gap, rect.center().y - text.size().y / 2.0);
        painter.galley(text_pos, text, ink);
        // A legible divider even when either half is held down.
        painter.vline(arrow_rect.left(), rect.y_range(), Stroke::new(1.0, ink));
        paint_symbol(ui, crate::icons::CHEVRON_DOWN, Rect::from_center_size(arrow_rect.center(), vec2(icon_side + 2.0, icon_side + 2.0)), ink);
        if enabled {
            focus_ring_ink(ui, &main, main_rect, round, ink);
            focus_ring_ink(ui, &arrow, arrow_rect, round, ink);
        }
    }
    let chosen = pho_ui::menu::Menu::new(menu_label.to_owned()).opened_by(&arrow, Trigger::Press).pick(ui, entries).picked;
    SplitAction { activated: enabled && main.clicked(), chosen }
}

/// A count drawn over the top-right corner of an icon button (the log's errors), as Overleaf
/// marks its logs button: a pill, like the status badges.
pub(crate) fn count_over(ui: &Ui, rect: Rect, count: usize, color: Color32) {
    let ink = theme::on_status_count(color);
    let text = if count > 99 { "99+".to_owned() } else { count.to_string() };
    let font = egui::FontId::proportional(theme::text::MICRO);
    let galley = ui.painter().layout_no_wrap(text, font, ink);
    let height = galley.size().y + 2.0;
    let width = (galley.size().x + spacing::XS * 2.0).max(height);
    let pill = Rect::from_center_size(egui::pos2(rect.right() - width / 2.0 + 2.0, rect.top() + height / 2.0 - 2.0), vec2(width, height));
    ui.painter().rect_filled(pill, height / 2.0, color);
    ui.painter().galley(pill.center() - galley.size() / 2.0, galley, ink);
}

/// A toolbar toggle (an on/off view option): an icon button that keeps the selected fill while
/// on. AccessKit reports it as a toggled button.
pub(crate) fn toggle_icon(ui: &mut Ui, icon: &'static str, label: &str, on: bool) -> Response {
    let tokens = theme::tokens(ui);
    let side = size::ROW;
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, radius::MD, state_fill(&tokens, &response, on));
        let color = if on { tokens.accent_text } else { tokens.text_primary };
        if on {
            // The toggle's independent edge remains visible on a pale plate.
            ui.painter().rect_stroke(rect, radius::MD, Stroke::new(1.0, tokens.accent_text), StrokeKind::Inside);
        }
        paint_symbol(ui, icon, Rect::from_center_size(rect.center(), vec2(ROW_GLYPH + 2.0, ROW_GLYPH + 2.0)), color);
        focus_ring(ui, &tokens, &response, rect, radius::MD);
    }
    response.on_hover_text(label)
}

/// What an editor tab reports back.
pub(crate) struct TabResponse {
    pub tab: Response,
    pub close: Response,
}

/// An editor tab: the file name, then a close mark that also shows unsaved changes as a dot
/// while the pointer is elsewhere.
pub(crate) fn editor_tab(ui: &mut Ui, label: &str, dirty: bool, selected: bool, close_label: &str) -> TabResponse {
    let tokens = theme::tokens(ui);
    let galley = WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, TextStyle::Body);
    let pad = size::PAD + 2.0;
    let height = size::TAB_BAR - size::UNIT;
    let width = pad + galley.size().x + size::UNIT + size::ROW - 8.0;
    let (rect, tab) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let shown = if dirty { format!("{label} *") } else { label.to_owned() };
    describe(&tab, egui::Role::Tab, &shown, selected);
    let close_rect = Rect::from_center_size(pos2(rect.right() - pad / 2.0 - 8.0, rect.center().y), vec2(20.0, 20.0));
    let close = ui.interact(close_rect, tab.id.with("close"), Sense::click());
    let color = text_color(&tokens, selected || tab.hovered() || close.hovered());
    close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, close_label));
    if ui.is_rect_visible(rect) {
        let corner = CornerRadius { nw: radius::MD as u8, ne: radius::MD as u8, sw: 0, se: 0 };
        ui.painter().rect_filled(rect, corner, state_fill(&tokens, &tab, selected));
        if selected {
            let bar = Rect::from_min_max(pos2(rect.left() + radius::MD, rect.bottom() - INDICATOR), pos2(rect.right() - radius::MD, rect.bottom()));
            ui.painter().rect_filled(bar, CornerRadius::same(1), tokens.accent_text);
        }
        ui.painter().galley(pos2(rect.left() + pad, rect.center().y - galley.size().y / 2.0), galley, color);
        if close.hovered() || close.is_pointer_button_down_on() {
            ui.painter().rect_filled(close_rect, radius::SM, if close.is_pointer_button_down_on() { tokens.pressed } else { tokens.hover });
        }
        let show_close = selected || tab.hovered() || close.hovered() || close.has_focus();
        if dirty && !show_close {
            ui.painter().circle_filled(close_rect.center(), 3.0, color);
        } else if show_close || dirty {
            paint_symbol(ui, crate::icons::CLOSE, Rect::from_center_size(close_rect.center(), vec2(TAB_CLOSE, TAB_CLOSE)), color);
        }
        focus_ring(ui, &tokens, &tab, rect, radius::MD);
        focus_ring(ui, &tokens, &close, close_rect, radius::SM);
    }
    TabResponse { tab: tab.on_hover_text(&shown), close: close.on_hover_text(close_label) }
}

/// A list row's content.
pub(crate) struct Row<'a> {
    pub icon: Option<&'static str>,
    pub text: &'a str,
    pub selected: bool,
    pub depth: usize,
    /// Space kept at the end for trailing controls the caller places in [`RowResponse::trailing`].
    pub trailing_width: f32,
}

impl<'a> Row<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self { icon: None, text, selected: false, depth: 0, trailing_width: 0.0 }
    }

    pub(crate) fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub(crate) fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    pub(crate) fn trailing(mut self, width: f32) -> Self {
        self.trailing_width = width;
        self
    }
}

pub(crate) struct RowResponse {
    pub response: Response,
    /// The free space after the text, for chips and buttons drawn over the row.
    pub after_text: Rect,
}

/// A full-width list row (file tree, outline, navigation): optional icon, truncated text,
/// selection bar on the leading edge.
pub(crate) fn row(ui: &mut Ui, row: Row<'_>) -> RowResponse {
    row_with_role(ui, row, egui::Role::ListItem)
}

pub(crate) fn row_with_role(ui: &mut Ui, row: Row<'_>, role: egui::Role) -> RowResponse {
    let tokens = theme::tokens(ui);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::ROW), Sense::click());
    describe(&response, role, row.text, row.selected);
    let mut x = rect.left() + size::PAD + INDENT * row.depth as f32;
    let color = text_color(&tokens, row.selected || response.hovered());
    let mut after_text = Rect::from_min_max(pos2(x, rect.top()), rect.right_bottom());
    if ui.is_rect_visible(rect) {
        // Hover holds while the pointer is on a button drawn over the row (its ⋯ menu).
        let hovered = response.hovered() || ui.rect_contains_pointer(rect);
        ui.painter().rect_filled(rect, radius::MD, state_fill_hovered(&tokens, &response, row.selected, hovered));
        if row.selected {
            // Inset past the rounded corners so the bar never cuts them.
            let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + radius::MD), vec2(INDICATOR, rect.height() - 2.0 * radius::MD));
            ui.painter().rect_filled(bar, CornerRadius::same(2), tokens.accent_text);
        }
        if let Some(icon) = row.icon {
            let icon_rect = Rect::from_center_size(pos2(x + ROW_ICON / 2.0, rect.center().y), vec2(ROW_GLYPH, ROW_GLYPH));
            paint_symbol(ui, icon, icon_rect, if row.selected { tokens.accent_text } else { tokens.text_secondary });
            x += ROW_ICON + size::UNIT * 1.5;
        }
        let max_text = (rect.right() - size::PAD - row.trailing_width - x).max(0.0);
        let galley = WidgetText::from(row.text).into_galley(ui, Some(egui::TextWrapMode::Truncate), max_text, TextStyle::Body);
        let text_pos = pos2(x, rect.center().y - galley.size().y / 2.0);
        after_text = Rect::from_min_max(pos2(x + galley.size().x + size::UNIT * 1.5, rect.top()), pos2(rect.right() - size::UNIT, rect.bottom()));
        ui.painter().galley(text_pos, galley, color);
        focus_ring(ui, &tokens, &response, rect, radius::SM);
    }
    RowResponse { response, after_text }
}

/// A disclosure row for a folder or section: a chevron, then the row.
pub(crate) fn disclosure_row(ui: &mut Ui, icon: Option<&'static str>, text: &str, depth: usize, open: &mut bool) -> Response {
    let tokens = theme::tokens(ui);
    let mut row = Row::new(text).depth(depth);
    row.icon = icon;
    // The chevron takes the first indent step, so children line up under the folder icon.
    let RowResponse { response, .. } = row_with_role(ui, Row { depth: depth + 1, ..row }, egui::Role::TreeItem);
    let x = response.rect.left() + size::PAD + INDENT * depth as f32;
    let chevron = if *open { crate::icons::CHEVRON_DOWN } else { crate::icons::CHEVRON_RIGHT };
    paint_symbol(
        ui,
        chevron,
        // 14 pt glyph inside its existing 16 pt disclosure column.
        Rect::from_center_size(pos2(x + ROW_ICON / 2.0, response.rect.center().y), vec2(CHEVRON, CHEVRON)),
        tokens.text_secondary,
    );
    response.ctx.accesskit_node_builder(response.id, |node| node.set_expanded(*open));
    if response.clicked() {
        *open = !*open;
    }
    response
}

/// A [`disclosure_row`] whose open flag lives in `ui.data` under `key` (open by default).
/// Returns the row and whether it is open after this frame's click.
pub(crate) fn persisted_disclosure(ui: &mut Ui, key: egui::Id, icon: Option<&'static str>, text: &str, depth: usize) -> (Response, bool) {
    let mut open = ui.data_mut(|data| *data.get_persisted_mut_or(key, true));
    let response = disclosure_row(ui, icon, text, depth, &mut open);
    ui.data_mut(|data| data.insert_persisted(key, open));
    (response, open)
}

/// Whether Escape was pressed for the window this pass, consuming it. With craft-ui's runtime
/// hosting the app, an Escape that no control used arrives as the window's `Cancel` intent, not
/// as an egui key press (nothing focused, or a craft-ui control focused); an egui text field that
/// has the focus still sees the key itself.
pub(crate) fn escape_pressed(ui: &Ui) -> bool {
    let key = ui.input_mut(|input| input.modifiers.is_none() && input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let intent = pho_ui::runtime::keys::with_window_intents(ui.ctx(), false, |intents| intents.take(pho_behavior::Intent::Cancel));
    key || intent
}

/// Lays out `add` inside `rect` from the left, on top of a row.
pub(crate) fn overlay<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)), add).inner
}

/// Keyboard movement through one list or tree of rows, as screen readers and file managers
/// expect: Up/Down step, Home/End jump, Right opens a folder or enters it, Left closes it or goes
/// to its parent. Register every row in display order with [`KeyNav::add`], then call
/// [`KeyNav::finish`] once after the last row.
#[derive(Default)]
pub(crate) struct KeyNav {
    items: Vec<NavItem>,
}

fn scroll_key() -> egui::Id {
    egui::Id::unique("pho-typeset-keynav-scroll")
}

fn keynav_filter() -> egui::EventFilter {
    egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }
}

struct NavItem {
    id: egui::Id,
    parent: Option<egui::Id>,
    /// The persisted open flag of a folder row, and whether it is open now.
    folder: Option<(egui::Id, bool)>,
}

impl KeyNav {
    /// Registers a row. `folder` is the `ui.data` key of its open flag and its current value.
    pub(crate) fn add(&mut self, response: &Response, parent: Option<egui::Id>, folder: Option<(egui::Id, bool)>) {
        // The focused row handles arrows itself instead of egui moving focus by geometry.
        response.ctx.memory_mut(|memory| memory.set_focus_lock_filter(response.id, keynav_filter()));
        // A row reached by the keyboard last frame scrolls itself into view, from inside its own
        // scroll area (the list's header may sit outside it).
        if response.ctx.data(|data| data.get_temp::<egui::Id>(scroll_key())) == Some(response.id) {
            response.ctx.data_mut(|data| data.remove::<egui::Id>(scroll_key()));
            response.scroll_to_me(None);
        }
        self.items.push(NavItem { id: response.id, parent, folder });
    }

    /// Moves focus or opens and closes folders for the arrow keys pressed this frame.
    pub(crate) fn finish(self, ui: &Ui) {
        let Some(focused) = ui.memory(|memory| memory.focused()) else { return };
        let Some(at) = self.items.iter().position(|item| item.id == focused) else { return };
        let pressed = |key| {
            let consumed = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
            if consumed {
                // On the first pass after mouse, Tab or AccessKit focus, egui may already have
                // scheduled its own geometric arrow move. Do not move a second time at end-pass.
                ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            }
            consumed
        };
        let item = &self.items[at];
        let last = self.items.len() - 1;
        let target = if pressed(egui::Key::ArrowDown) {
            Some((at + 1).min(last))
        } else if pressed(egui::Key::ArrowUp) {
            Some(at.saturating_sub(1))
        } else if pressed(egui::Key::Home) {
            Some(0)
        } else if pressed(egui::Key::End) {
            Some(last)
        } else if pressed(egui::Key::ArrowRight) {
            match item.folder {
                Some((key, false)) => {
                    ui.data_mut(|data| data.insert_persisted(key, true));
                    ui.ctx().request_repaint();
                    None
                }
                Some((_, true)) => self.items.get(at + 1).filter(|next| next.parent == Some(item.id)).map(|_| at + 1),
                None => None,
            }
        } else if pressed(egui::Key::ArrowLeft) {
            match (item.folder, item.parent) {
                (Some((key, true)), _) => {
                    ui.data_mut(|data| data.insert_persisted(key, false));
                    ui.ctx().request_repaint();
                    None
                }
                (_, Some(parent)) => self.items.iter().position(|other| other.id == parent),
                _ => None,
            }
        } else {
            None
        };
        if let Some(target) = target.filter(|target| *target != at) {
            let target = &self.items[target];
            ui.memory_mut(|memory| memory.request_focus_with_filter(target.id, keynav_filter()));
            ui.data_mut(|data| data.insert_temp(scroll_key(), target.id));
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ctx: &egui::Context, events: Vec<egui::Event>, add: impl FnMut(&mut Ui)) -> egui::accesskit::TreeUpdate {
        let mut add = add;
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 300.0));
        let mut output = ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), ..Default::default() }, |ui| add(ui));
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    }

    fn node<'a>(tree: &'a egui::accesskit::TreeUpdate, label: &str) -> (egui::accesskit::NodeId, &'a egui::accesskit::Node) {
        tree.nodes.iter().find(|(_, node)| node.label() == Some(label)).map(|(id, node)| (*id, node)).unwrap()
    }

    fn click(target: egui::accesskit::NodeId) -> egui::Event {
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: target,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })
    }

    #[test]
    fn vux1_actual_split_segment_and_toggle_selection_paint_and_accesskit() {
        use egui::accesskit::{Action, ActionRequest, Toggled, TreeId};
        for egui_theme in [egui::Theme::Light, egui::Theme::Dark] {
            let ctx = crate::snapshots::context();
            ctx.set_theme(egui_theme);
            ctx.enable_accesskit();
            let mut selected = 0;
            let mut inverted = true;
            let mut activated = 0;
            let mut disabled_activated = false;
            let chosen = std::cell::Cell::new(None);
            let entries = [pho_ui::contract::Entry::new(0_u8, "Engine A"), pho_ui::contract::Entry::new(1, "Engine B")];
            let frame = |events, selected: &mut usize, inverted: &mut bool, activated: &mut usize, disabled_activated: &mut bool| {
                crate::fonts::pho_input(&ctx);
                let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(640.0, 480.0));
                let mut output = ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), ..Default::default() }, |ui| {
                    let tokens = theme::tokens(ui);
                    if let Some(pick) = toolbar_switch(ui, "vux-editor-mode", &["Code", "Visual"], *selected) {
                        *selected = pick;
                    }
                    if toggle_icon(ui, crate::icons::CONTRAST, "Invert preview", *inverted).clicked() {
                        *inverted = !*inverted;
                    }
                    let split =
                        split_action(ui, "vux-compile", crate::icons::BUILD, "Compile", "Compile options", &entries, true, tokens.primary_action());
                    if split.activated {
                        *activated += 1;
                    }
                    if split.chosen.is_some() {
                        chosen.set(split.chosen);
                    }
                    split_action(ui, "vux-stop", crate::icons::STOP, "Stop compiling", "Stop options", &entries, true, tokens.danger);
                    let disabled = split_action(
                        ui,
                        "vux-disabled",
                        crate::icons::BUILD,
                        "Disabled compile",
                        "Disabled options",
                        &entries,
                        false,
                        tokens.primary_action(),
                    );
                    *disabled_activated |= disabled.activated || disabled.chosen.is_some();
                });
                output.textures_delta.clear();
                output
            };
            let action = |target_node, action| {
                egui::Event::AccessKitActionRequest(ActionRequest { action, target_node, target_tree: TreeId::ROOT, data: None })
            };
            let output = frame(vec![], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            let tree = output.platform_output.accesskit_update.as_ref().unwrap();
            let (_, code_node) = node(tree, "Code");
            let (visual, visual_node) = node(tree, "Visual");
            let (toggle, toggle_node) = node(tree, "Invert preview");
            let (main, main_node) = node(tree, "Compile");
            let (arrow, arrow_node) = node(tree, "Compile options");
            let (_, stop_node) = node(tree, "Stop compiling");
            let (disabled, disabled_node) = node(tree, "Disabled compile");
            let (disabled_arrow, disabled_arrow_node) = node(tree, "Disabled options");
            assert_eq!(code_node.role(), egui::Role::RadioButton);
            assert_eq!(code_node.toggled(), Some(Toggled::True));
            assert_eq!(visual_node.toggled(), Some(Toggled::False));
            assert_eq!(toggle_node.role(), egui::Role::Button);
            assert_eq!(toggle_node.toggled(), Some(Toggled::True));
            assert_eq!(main_node.role(), egui::Role::Button);
            assert_eq!(arrow_node.role(), egui::Role::Button);
            assert_ne!(main, arrow);
            assert!(disabled_node.is_disabled() && disabled_arrow_node.is_disabled());
            let rect = |node: &egui::accesskit::Node| {
                let b = node.bounds().unwrap();
                Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32))
            };
            let has_fill = |out: &egui::FullOutput, rect, fill| {
                theme::painted_rects(&out.shapes).iter().any(|paint| theme::matching_face(paint.rect, rect) && paint.fill == fill)
            };
            let tokens = theme::tokens_ctx(&ctx);
            assert!(has_fill(&output, rect(code_node), tokens.accent), "active Code cell is the solid accent pill");
            let corners = radius::MD as u8;
            let left = egui::CornerRadius { nw: corners, sw: corners, ne: 0, se: 0 };
            let right = egui::CornerRadius { nw: 0, sw: 0, ne: corners, se: corners };
            let shaped = |rect, fill, corner_radius| {
                theme::painted_rects(&output.shapes)
                    .iter()
                    .any(|paint| theme::matching_face(paint.rect, rect) && paint.fill == fill && paint.corner_radius == corner_radius)
            };
            assert!(shaped(rect(main_node), tokens.accent, left));
            assert!(shaped(rect(arrow_node), tokens.accent, right));
            assert!(shaped(rect(stop_node), tokens.danger.rest, left), "Stop stays semantic red and rectangular");
            assert!(
                theme::painted_rects(&output.shapes)
                    .iter()
                    .any(|paint| { theme::matching_face(paint.rect, rect(toggle_node)) && paint.stroke.color == tokens.accent_text }),
                "pale toggle has a separate marker"
            );
            let disabled_bounds = rect(disabled_node).union(rect(disabled_arrow_node));
            assert!(shaped(disabled_bounds, tokens.disabled_fill, egui::CornerRadius::same(corners)));
            assert!(rect(main_node).right() <= rect(arrow_node).left() + 0.5, "split controls are separate targets");

            frame(vec![action(visual, Action::Click)], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            let output = frame(vec![], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            assert_eq!(selected, 1);
            let tree = output.platform_output.accesskit_update.as_ref().unwrap();
            let (_, visual_node) = node(tree, "Visual");
            assert_eq!(visual_node.toggled(), Some(Toggled::True));
            assert!(has_fill(&output, rect(visual_node), tokens.accent));
            frame(vec![action(toggle, Action::Click)], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            assert!(!inverted);
            frame(
                vec![action(disabled, Action::Click), action(disabled_arrow, Action::Click)],
                &mut selected,
                &mut inverted,
                &mut activated,
                &mut disabled_activated,
            );
            assert!(!disabled_activated);
            // The enabled chevron is an independent actionable target, not
            // just a second labelled rectangle. Open and choose without
            // firing the main Compile action.
            frame(vec![action(arrow, Action::Click)], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            let menu = frame(vec![], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            let tree = menu.platform_output.accesskit_update.as_ref().unwrap();
            let (option, option_node) = node(tree, "Engine B");
            assert!(!option_node.is_disabled());
            assert_eq!(activated, 0);
            frame(vec![action(option, Action::Click)], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            frame(vec![], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            assert_eq!(chosen.get(), Some(1));
            assert_eq!(activated, 0);
            frame(vec![action(main, Action::Click)], &mut selected, &mut inverted, &mut activated, &mut disabled_activated);
            assert_eq!(activated, 1, "only the main Compile part activates");
        }
    }

    #[test]
    fn widgets_expose_roles_selection_and_clicks() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        crate::icons::install();
        let mut clicked = Vec::new();
        let mut open = true;
        let frame = |events, clicked: &mut Vec<&'static str>, open: &mut bool| {
            run(&ctx, events, |ui| {
                if rail_tab(ui, crate::icons::FILE, "File tree", true).clicked() {
                    clicked.push("rail");
                }
                let tab = editor_tab(ui, "main.tex", true, false, "Close main.tex");
                if tab.tab.clicked() {
                    clicked.push("tab");
                }
                if tab.close.clicked() {
                    clicked.push("close");
                }
                if row(ui, Row::new("method.tex").icon(crate::icons::FILE).selected(true).depth(1)).response.clicked() {
                    clicked.push("row");
                }
                disclosure_row(ui, Some(crate::icons::FOLDER), "sections", 0, open);
            })
        };
        let tree = frame(vec![], &mut clicked, &mut open);
        let (rail, rail_node) = node(&tree, "File tree");
        assert_eq!((rail_node.role(), rail_node.is_selected()), (egui::Role::Tab, Some(true)));
        let (tab, tab_node) = node(&tree, "main.tex *");
        assert_eq!((tab_node.role(), tab_node.is_selected()), (egui::Role::Tab, Some(false)));
        let (close, _) = node(&tree, "Close main.tex");
        let (row_id, row_node) = node(&tree, "method.tex");
        assert_eq!((row_node.role(), row_node.is_selected()), (egui::Role::ListItem, Some(true)));
        let (folder, folder_node) = node(&tree, "sections");
        assert_eq!((folder_node.role(), folder_node.is_expanded()), (egui::Role::TreeItem, Some(true)));
        for target in [rail, tab, close, row_id, folder] {
            frame(vec![click(target)], &mut clicked, &mut open);
        }
        assert_eq!(clicked, ["rail", "tab", "close", "row"]);
        assert!(!open);
        // Tab moves keyboard focus through the widgets one by one.
        let tab_key = egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        frame(vec![tab_key.clone()], &mut clicked, &mut open);
        let first = ctx.memory(|memory| memory.focused());
        frame(vec![tab_key], &mut clicked, &mut open);
        assert!(first.is_some() && ctx.memory(|memory| memory.focused()) != first);
    }

    #[test]
    fn arrow_keys_walk_a_tree_and_open_and_close_folders() {
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        crate::icons::install();
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let folder_key = egui::Id::unique("test-folder");
        // sections/ (a.tex, b.tex), then main.tex.
        let frame = |events| {
            run(&ctx, events, |ui| {
                let mut nav = KeyNav::default();
                let (folder, open) = persisted_disclosure(ui, folder_key, None, "sections", 0);
                nav.add(&folder, None, Some((folder_key, open)));
                if open {
                    for name in ["a.tex", "b.tex"] {
                        let response = row_with_role(ui, Row::new(name).depth(2), egui::Role::TreeItem).response;
                        nav.add(&response, Some(folder.id), None);
                    }
                }
                let main = row_with_role(ui, Row::new("main.tex").depth(1), egui::Role::TreeItem).response;
                nav.add(&main, None, None);
                nav.finish(ui);
            })
        };
        let focused = |tree: &egui::accesskit::TreeUpdate| {
            let id = ctx.memory(|memory| memory.focused()).unwrap();
            tree.nodes.iter().find(|(node, _)| *node == id.accesskit_id()).and_then(|(_, node)| node.label()).unwrap().to_owned()
        };
        frame(vec![]);
        let press = |k| {
            frame(vec![key(k)]);
            // Focus requests land on the next frame.
            focused(&frame(vec![]))
        };
        assert_eq!(press(egui::Key::Tab), "sections");
        assert_eq!(press(egui::Key::ArrowDown), "a.tex");
        assert_eq!(press(egui::Key::ArrowDown), "b.tex");
        assert_eq!(press(egui::Key::End), "main.tex");
        assert_eq!(press(egui::Key::ArrowDown), "main.tex");
        assert_eq!(press(egui::Key::Home), "sections");
        assert_eq!(press(egui::Key::ArrowRight), "a.tex");
        assert_eq!(press(egui::Key::ArrowLeft), "sections");
        // Left on an open folder closes it; Right opens it again without moving.
        assert_eq!(press(egui::Key::ArrowLeft), "sections");
        assert!(!ctx.data_mut(|data| *data.get_persisted_mut_or(folder_key, true)));
        assert_eq!(press(egui::Key::ArrowDown), "main.tex");
        assert_eq!(press(egui::Key::ArrowUp), "sections");
        assert_eq!(press(egui::Key::ArrowRight), "sections");
        assert!(ctx.data_mut(|data| *data.get_persisted_mut_or(folder_key, true)));
    }
}
