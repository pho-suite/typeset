//! The component kit (docs/UI-PLAN.vi.md §3): every screen builds from these.
//!
//! Controls come from `craft-ui` (buttons, split button, segmented control, switch, checkbox,
//! fields, badges, progress, spinner, key caps), so they share its states, focus and AccessKit.
//! The few surfaces craft-ui has no component for (card, empty state, skeleton, section title)
//! are drawn here from `theme` tokens. Nothing in a screen sets its own colour, radius or size.

use egui::{Response, Ui};
use pho_behavior::{IconId, Value};
use pho_theme::ControlSize;
use pho_theme::variant::{CustomVariant, RadiusStep, Tone as ThemeTone, VariantLook};
use pho_ui::buttons::ButtonOutput;
use pho_ui::contract::{Bind, Entry, Props as _, Show as _};
use pho_ui::style::Variant;

use crate::{i18n, theme, widgets};

// Buttons return craft-ui's `ButtonOutput`: its `clicked()` follows the framework's click rule, so
// Enter, Space and AccessKit activation count. egui's `Response::clicked()` misses those.

/// What a button does, which sets how loud it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one main action of a region.
    Primary,
    /// A supporting action.
    Secondary,
    /// A quiet action in a toolbar, list or menu-like row.
    Ghost,
    /// An action that deletes or discards work; always confirmed.
    Danger,
}

// The kit provides the same accessible Button and variant state table. Only
// the neutral text-button corners differ from the primary/danger pill.
const OUTLINE: CustomVariant = CustomVariant::new::<pho_ui::buttons::button::ButtonStyleKey>("pho_typeset.outline", outline_look);
const GHOST: CustomVariant = CustomVariant::new::<pho_ui::buttons::button::ButtonStyleKey>("pho_typeset.ghost", ghost_look);

fn outline_look(tokens: &pho_theme::Tokens) -> VariantLook {
    Variant::SECONDARY.resolve(tokens).radius(RadiusStep::Control)
}

fn ghost_look(tokens: &pho_theme::Tokens) -> VariantLook {
    let mut look = Variant::GHOST.resolve(tokens).radius(RadiusStep::Control);
    look.edge = None;
    look
}

impl Kind {
    fn variant(self) -> Variant {
        match self {
            Kind::Primary => Variant::PRIMARY,
            Kind::Secondary => Variant::Custom(OUTLINE),
            Kind::Ghost => Variant::Custom(GHOST),
            Kind::Danger => Variant::DANGER,
        }
    }
}

/// Control height: `Compact` (24) inside dense toolbars, `Regular` (28) everywhere else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    Compact,
    #[default]
    Regular,
}

impl Density {
    fn size(self) -> ControlSize {
        match self {
            Density::Compact => ControlSize::Sm,
            Density::Regular => ControlSize::Md,
        }
    }
}

/// Read-only source snapshot; focus with Tab, scroll with arrows or Page Up/Down.
pub fn source_snapshot(ui: &mut Ui, label: &str, text: &str) {
    section_title(ui, label);
    let id = ui.make_persistent_id(("source-snapshot", label));
    let focused = ui.memory(|memory| memory.has_focus(id));
    if focused {
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, egui::EventFilter { vertical_arrows: true, ..Default::default() }));
    }
    let viewport = egui::ScrollArea::vertical().id_salt(label).max_height(theme::size::TEMPLATE_PREVIEW).show(ui, |ui| {
        if focused {
            let line_height = ui.text_style_height(&egui::TextStyle::Monospace);
            let delta = ui.input_mut(|input| {
                if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    -line_height
                } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    line_height
                } else if input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown) {
                    -theme::size::TEMPLATE_PREVIEW
                } else if input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp) {
                    theme::size::TEMPLATE_PREVIEW
                } else {
                    0.0
                }
            });
            ui.scroll_with_delta(egui::vec2(0.0, delta));
        }
        ui.add(egui::Label::new(egui::RichText::new(text).monospace()).wrap());
    });
    let response = ui.interact(viewport.inner_rect, id, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, label));
    if response.clicked() {
        response.request_focus();
    }
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect, theme::radius::FLOATING, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }
}

/// A text button.
pub fn button(ui: &mut Ui, label: &str, kind: Kind) -> ButtonOutput {
    button_with(ui, label, kind, None, Density::Regular, true)
}

/// The app's mark (`assets/brand/pho-typeset.svg`) in a square of the control height, on the
/// window frame: the top bar.
pub fn brand_mark(ui: &mut Ui) {
    let background = theme::tokens(ui).frame;
    brand_mark_on(ui, background);
}

/// [`brand_mark`] on `background`. Kept for callers that pass a panel's surface; the logo paints
/// in its supplied colours.
pub fn brand_mark_on(ui: &mut Ui, _background: egui::Color32) {
    let side = theme::size::SLIM;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "PHO Typeset"));
    if ui.is_rect_visible(rect) {
        crate::icons::paint_mark(ui.painter(), rect);
    }
}

/// The logo at `side` px beside the name: "PHO" bold, "Typeset" regular, set in the bundled Inter.
pub fn wordmark(ui: &mut Ui, side: f32, _background: egui::Color32) {
    let tokens = theme::tokens(ui);
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "PHO Typeset"));
        crate::icons::paint_mark(ui.painter(), rect);
        ui.spacing_mut().item_spacing.x = 0.0;
        // The heading style is already semibold; "Typeset" takes the regular face at its size.
        let size = egui::TextStyle::Heading.resolve(ui.style()).size;
        ui.label(egui::RichText::new("PHO").text_style(egui::TextStyle::Heading).color(tokens.text_primary));
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Typeset").font(egui::FontId::proportional(size)).color(tokens.text_primary));
    });
}

/// A small choice chip (a completion suggestion): painted here, not by craft-ui, because its
/// caller moves real keyboard focus between chips by their egui id. Shares the item states.
pub fn chip(ui: &mut Ui, label: &str) -> Response {
    let tokens = theme::tokens(ui);
    let galley = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
    let size = egui::vec2(galley.size().x + 2.0 * theme::spacing::SM, theme::size::CONTROL - theme::spacing::XS);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let fill = if response.is_pointer_button_down_on() {
            tokens.pressed
        } else if response.hovered() || response.has_focus() {
            tokens.hover
        } else {
            tokens.surface
        };
        ui.painter().rect(rect, theme::radius::MD, fill, egui::Stroke::new(1.0, tokens.separator), egui::StrokeKind::Inside);
        let at = egui::pos2(rect.left() + theme::spacing::SM, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, tokens.text_primary);
        if response.has_focus() {
            ui.painter().rect_stroke(rect, theme::radius::MD, egui::Stroke::new(2.0, tokens.focus_ring), egui::StrokeKind::Inside);
        }
    }
    response
}

/// A shortcut as this platform writes it: `chord("S")` is `Ctrl+S`, or `⌘S` on macOS.
pub fn chord(keys: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘{}", keys.replace("Shift+", "⇧")) } else { format!("Ctrl+{keys}") }
}

/// One menu row: a mark column (check or radio dot), the label, and the shortcut at the end.
/// Rows share the item states of lists; a disabled row stays readable. Returns the row's response.
fn menu_row(ui: &mut Ui, label: &str, shortcut: Option<&str>, mark: Option<bool>, radio: bool, enabled: bool, id: Option<egui::Id>) -> Response {
    let tokens = theme::tokens(ui);
    // Explicit IDs are the two editor-toolbar popups. Their local width
    // planner already reserves the 200-point floor where it fits and caps
    // it to the viewport; other menus keep the existing generic floor.
    let width = if id.is_some() { ui.available_width().max(1.0) } else { ui.available_width().max(200.0) };
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let size = egui::vec2(width, theme::size::CONTROL);
    // Toolbar overflow rows can move as the pane is resized. Use their semantic
    // target ID, not the automatic slot which might have represented another action.
    let (rect, response) = if let Some(id) = id {
        let (_, rect) = ui.allocate_space(size);
        let mut response = ui.interact(rect, id, sense);
        response.set_intrinsic_size(size);
        (rect, response)
    } else {
        ui.allocate_exact_size(size, sense)
    };
    let role = match (mark, radio) {
        (Some(_), true) => egui::Role::MenuItemRadio,
        (Some(_), false) => egui::Role::MenuItemCheckBox,
        _ => egui::Role::MenuItem,
    };
    response.widget_info(|| match mark {
        Some(on) => egui::WidgetInfo::selected(role, enabled, on, label),
        None => egui::WidgetInfo::labeled(role, enabled, label),
    });
    if ui.is_rect_visible(rect) {
        let hovered = enabled && (response.hovered() || response.has_focus());
        let fill = if response.is_pointer_button_down_on() {
            tokens.pressed
        } else if hovered {
            tokens.hover
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, theme::radius::SM, fill);
        let color = if enabled { tokens.text_primary } else { tokens.disabled_text };
        let mark_x = rect.left() + theme::spacing::SM;
        if mark == Some(true) {
            let icon = egui::Rect::from_min_size(egui::pos2(mark_x, rect.center().y - 7.0), egui::vec2(14.0, 14.0));
            if radio {
                ui.painter().circle_filled(icon.center(), 3.0, color);
            } else {
                crate::widgets::paint_symbol(ui, crate::icons::CHECK, icon, color);
            }
        }
        let text_x = mark_x + 14.0 + theme::spacing::SM;
        let galley = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.right() - text_x, egui::TextStyle::Body);
        ui.painter().galley(egui::pos2(text_x, rect.center().y - galley.size().y / 2.0), galley, color);
        if let Some(shortcut) = shortcut {
            let keys = egui::WidgetText::from(egui::RichText::new(shortcut).small()).into_galley(ui, None, f32::INFINITY, egui::TextStyle::Small);
            let at = egui::pos2(rect.right() - theme::spacing::SM - keys.size().x, rect.center().y - keys.size().y / 2.0);
            ui.painter().galley(at, keys, tokens.text_secondary);
        }
        // The hover plate is deliberately faint; keyboard focus must be
        // independently visible, and a disabled item must never show it.
        if enabled && response.enabled() && response.has_focus() {
            ui.painter().rect_stroke(rect, theme::radius::SM, egui::Stroke::new(2.0, tokens.focus_ring), egui::StrokeKind::Inside);
        }
    }
    response
}

/// A bounded menu viewport for the File and file-tree popups that have
/// acquired additional routes. Like the PDF zoom menu, scroll the popup, not
/// the document. A newly keyboard/AT-focused offscreen row is brought into
/// view once (without overriding subsequent deliberate wheel scrolling).
pub(crate) fn bounded_file_menu(ui: &mut Ui, salt: &'static str, contents: impl FnOnce(&mut Ui)) {
    let height = (ui.ctx().content_rect().height() - 3.0 * theme::size::TOOLBAR).max(3.0 * theme::size::CONTROL);
    egui::ScrollArea::vertical().id_salt(salt).max_height(height).auto_shrink([true, true]).show(ui, |ui| {
        contents(ui);
        let focused = ui.memory(|memory| memory.focused());
        if let Some(response) = focused.and_then(|id| ui.ctx().read_response(id))
            && response.layer_id == ui.layer_id()
            && response.gained_focus()
            && !ui.clip_rect().contains_rect(response.rect)
        {
            response.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
    });
}

/// Fit an editor root-menu panel without evaluating any action during measurement.
/// The tuples are translated label and existing shortcut chord (if present). Reserve
/// an arrow column as well so a category can never overlap its own label.
fn fit_grouped_menu(ui: &mut Ui, salt: &'static str, rows: &[(&'static str, Option<&'static str>)], contents: impl FnOnce(&mut Ui)) {
    let rows: Vec<_> = rows.iter().map(|&(label, chord)| (i18n::t(label), chord)).collect();
    fit_grouped_menu_localized(ui, salt, &rows, contents);
}

/// Language names are displayed in their own language, not translated keys.
fn fit_grouped_menu_localized(ui: &mut Ui, salt: &'static str, rows: &[(&str, Option<&'static str>)], contents: impl FnOnce(&mut Ui)) {
    let measure = |text: egui::WidgetText, style| text.into_galley(ui, None, f32::INFINITY, style).size().x;
    let gap = theme::spacing::SM;
    let preferred = rows.iter().fold(200.0_f32, |width, (label, chord)| {
        let label = measure(egui::WidgetText::from(*label), egui::TextStyle::Body);
        let keys = chord.map_or(14.0, |key| gap + measure(egui::RichText::new(self::chord(key)).small().into(), egui::TextStyle::Small));
        width.max(label + 3.0 * gap + 14.0 + keys + 2.0)
    });
    let frame = egui::Frame::popup(ui.style()).total_margin().sum().x;
    let max_width = (ui.ctx().content_rect().width() - frame - 2.0 * gap).max(1.0);
    ui.set_width(preferred.ceil().min(max_width));
    bounded_file_menu(ui, salt, contents);
}

/// Editor root menus use the native egui menu stack, including menu-bar hover switching.
/// An explicit Escape in a child goes back to the category; an Escape at the root
/// closes only this root menu and restores its actual opener.
pub(crate) fn grouped_root_menu(
    ui: &mut Ui,
    label: &str,
    salt: &'static str,
    rows: &[(&'static str, Option<&'static str>)],
    contents: impl FnOnce(&mut Ui),
) {
    let mut escaped = false;
    let (opener, _) = egui::menu::MenuButton::new(label)
        .config(egui::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, |ui| {
            if ui.is_enabled() && egui::menu::MenuState::from_ui(ui, |state, _| state.open_item.is_none()) && widgets::escape_pressed(ui) {
                escaped = true;
                ui.close();
            } else {
                fit_grouped_menu(ui, salt, rows, contents);
            }
        });
    if escaped && opener.enabled() {
        opener.request_focus();
    }
}

/// A single-level category inside an existing menu. Never opens a second independent
/// memory popup: `SubMenu` handles the parent stack, edge alignment and arrow keys.
pub(crate) fn grouped_submenu(
    ui: &mut Ui,
    salt: &'static str,
    label: &str,
    rows: &[(&'static str, Option<&'static str>)],
    close_on_pick: bool,
    contents: impl FnOnce(&mut Ui),
) {
    let rows: Vec<_> = rows.iter().map(|&(source, chord)| (i18n::t(source), chord)).collect();
    grouped_submenu_localized(ui, salt, label, &rows, close_on_pick, contents);
}

/// Same native stack and focus behavior for already localized names.
pub(crate) fn grouped_submenu_localized(
    ui: &mut Ui,
    salt: &'static str,
    label: &str,
    rows: &[(&str, Option<&'static str>)],
    close_on_pick: bool,
    contents: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(("editor-menu-group", salt));
    let response = menu_row(ui, label, None, None, false, true, Some(id));
    let child = egui::menu::SubMenu::id_from_widget_id(response.id);
    let opened = egui::menu::MenuState::from_ui(ui, |state, _| state.open_item == Some(child));
    let arrow =
        egui::Rect::from_center_size(egui::pos2(response.rect.right() - theme::spacing::SM - 7.0, response.rect.center().y), egui::vec2(14.0, 14.0));
    if ui.is_rect_visible(arrow) {
        ui.painter().add(egui::menu::SubMenuButton::arrow_shape(arrow, theme::tokens(ui).text_primary));
    }
    let suppressed = response.id.with("keyboard-back-hover-suppression");
    let pointer_changed = ui.input(|input| input.pointer.delta() != egui::Vec2::ZERO || input.pointer.any_click());
    let (open_key, back_key) =
        if ui.style().right_to_left { (egui::Key::ArrowLeft, egui::Key::ArrowRight) } else { (egui::Key::ArrowRight, egui::Key::ArrowLeft) };
    let explicit_open = response.clicked() || (response.has_focus() && ui.input(|input| input.key_pressed(open_key)));
    if pointer_changed || explicit_open {
        ui.data_mut(|data| data.remove::<bool>(suppressed));
    }
    // Native SubMenu handles the arrow towards its parent. Record only a
    // real back-key in this owned child's live focus layer, without
    // consuming the key or closing the native stack ourselves. In a
    // repeated pass the pointer can still be stationary over the opener.
    let child_focused =
        ui.memory(|memory| memory.focused()).and_then(|id| ui.ctx().read_response(id)).is_some_and(|focused| focused.layer_id.id == child);
    if opened && child_focused && !pointer_changed && ui.input(|input| input.key_pressed(back_key)) {
        ui.data_mut(|data| data.insert_temp(suppressed, true));
    }
    let escape = opened && response.enabled() && widgets::escape_pressed(ui);
    let clipped = !response.interact_rect.is_positive() || !response.interact_rect.expand(0.5).contains_rect(response.rect);
    if escape || (opened && clipped) {
        egui::menu::MenuState::from_ui(ui, |state, _| state.open_item = None);
        if escape {
            response.request_focus();
            // Prevent a stationary pointer over the category from reopening the menu on the next pass.
            ui.data_mut(|data| data.insert_temp(suppressed, true));
        }
    } else if !clipped && (opened || !ui.data(|data| data.get_temp::<bool>(suppressed).unwrap_or(false))) {
        // While open, let native SubMenu complete the Left/Right close and
        // focus transfer. The suppression affects only a later hover-open.
        let config = egui::menu::MenuConfig::new().close_behavior(if close_on_pick {
            egui::PopupCloseBehavior::CloseOnClick
        } else {
            egui::PopupCloseBehavior::CloseOnClickOutside
        });
        egui::menu::SubMenu::new().config(config).show(ui, &response, |ui| fit_grouped_menu_localized(ui, salt, rows, contents));
    }
    let expanded = egui::menu::MenuState::from_ui(ui, |state, _| state.open_item == Some(child));
    if opened && !expanded && response.has_focus() && !pointer_changed {
        // The native stack completed a focus-return dismissal; a stationary
        // pointer must not undo it even if the original key was consumed.
        ui.data_mut(|data| data.insert_temp(suppressed, true));
    }
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        node.set_expanded(expanded);
    });
}

/// A menu command.
pub fn menu_item(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    menu_row(ui, label, None, None, false, enabled, None)
}

/// A menu command with its shortcut shown at the end (`chord("S")`).
pub fn menu_item_key(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> Response {
    menu_row(ui, label, Some(shortcut), None, false, enabled, None)
}

/// A source-editing leaf in the editor root menus. Enter/Space belongs
/// to the focused menu row, not to the editor that receives focus once
/// the action has updated its cursor. Match the adaptive toolbar ownership
/// without changing ordinary menus, categories, or global shortcuts.
pub(crate) fn editor_menu_edit(ui: &mut Ui, label: &str, shortcut: Option<&str>, enabled: bool) -> bool {
    let response = menu_row(ui, label, shortcut, None, false, enabled, None);
    if response.clicked() && response.has_focus() {
        crate::review_panel::consume_activation_text(ui);
    }
    response.clicked()
}

/// The existing row face with a stable explicit action ID, for adaptive editor
/// popups only. Other menu controls retain the same ID and input handling.
pub(crate) fn toolbar_menu_item(ui: &mut Ui, id: egui::Id, label: &str, shortcut: Option<&str>) -> Response {
    menu_row(ui, label, shortcut, None, false, true, Some(id))
}

/// A menu toggle with a check mark; flips `on` when picked. Returns whether it changed.
pub fn menu_check(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    let picked = menu_row(ui, label, None, Some(*on), false, true, None).clicked();
    if picked {
        *on = !*on;
    }
    picked
}

/// One choice of a group in a menu, marked with a dot when it is the current one.
pub fn menu_radio(ui: &mut Ui, label: &str, selected: bool) -> Response {
    menu_row(ui, label, None, Some(selected), true, true, None)
}

/// A hairline between groups of a menu.
pub fn menu_separator(ui: &mut Ui) {
    ui.add_space(theme::spacing::XS);
    theme::divider(ui);
    ui.add_space(theme::spacing::XS);
}

/// A small heading over a group of menu rows.
pub fn menu_heading(ui: &mut Ui, text: &str) {
    // Starts where a row's text does, so the heading lines up with what it heads.
    ui.add_space(theme::spacing::XS);
    ui.horizontal(|ui| {
        ui.add_space(theme::size::PAD);
        ui.label(egui::RichText::new(text).small().color(theme::tokens(ui).text_secondary));
    });
}

/// The menu a kit or icon button opens. egui's `Popup::menu` toggles on egui's own click, which
/// misses keyboard and AccessKit activation of craft-ui buttons; this toggles on theirs too.
pub fn menu_for(button: &ButtonOutput) -> egui::Popup<'_> {
    let toggle = (button.clicked() && !button.response.clicked()).then_some(egui::SetOpenCommand::Toggle);
    let popup = egui::Popup::menu(&button.response);
    if toggle.is_some() { popup.open_memory(toggle) } else { popup }
}

/// A regular button with a leading icon.
pub fn button_icon(ui: &mut Ui, label: &str, kind: Kind, icon: &'static str) -> ButtonOutput {
    button_with(ui, label, kind, Some(icon), Density::Regular, true)
}

/// A button with every option: a leading icon, the density and whether it is enabled.
pub fn button_with(ui: &mut Ui, label: &str, kind: Kind, icon: Option<&'static str>, density: Density, enabled: bool) -> ButtonOutput {
    button_with_identity(ui, label, kind, icon, density, enabled, None)
}

/// A dense composer action: a short or icon-only face with a full accessible label.
pub(crate) fn compact_painted_action(
    ui: &mut Ui,
    label: &str,
    painted: &str,
    tooltip: &str,
    kind: Kind,
    icon: Option<&'static str>,
    enabled: bool,
) -> ButtonOutput {
    let kind = if !enabled && kind == Kind::Primary { Kind::Secondary } else { kind };
    let output = button_face(label, kind, icon, Density::Compact, enabled).painted(painted.to_owned()).tooltip(tooltip.to_owned()).show(ui);
    if enabled && ui.is_enabled() && kind == Kind::Primary {
        theme::solid_action_outline(ui, &output.response, theme::tokens(ui).primary_action());
    }
    output
}

/// The identical regular primary face, with a caller-owned interaction ID.
pub(crate) fn primary_button_with_id(ui: &mut Ui, label: &str, id: egui::Id, enabled: bool) -> ButtonOutput {
    button_with_identity(ui, label, Kind::Primary, None, Density::Regular, enabled, Some(id))
}

/// The identical secondary face, with a caller-owned interaction ID.
pub(crate) fn secondary_button_with_id(ui: &mut Ui, label: &str, id: egui::Id, enabled: bool) -> ButtonOutput {
    button_with_identity(ui, label, Kind::Secondary, None, Density::Regular, enabled, Some(id))
}

fn button_with_identity(
    ui: &mut Ui,
    label: &str,
    kind: Kind,
    icon: Option<&'static str>,
    density: Density,
    enabled: bool,
    id: Option<egui::Id>,
) -> ButtonOutput {
    // A primary or danger action that cannot run yet is drawn as a quiet one: a disabled solid
    // fill read too dark in the dark theme, and an action that cannot be taken should not lead.
    let kind = if !enabled && matches!(kind, Kind::Primary | Kind::Danger) { Kind::Secondary } else { kind };
    let face = button_face(label, kind, icon, density, enabled);
    let face = if let Some(id) = id { face.id(id) } else { face };
    let shown = face.show(ui);
    if enabled && ui.is_enabled() {
        let tokens = theme::tokens(ui);
        match kind {
            Kind::Primary => theme::solid_action_outline(ui, &shown.response, tokens.primary_action()),
            Kind::Danger => theme::solid_action_outline(ui, &shown.response, tokens.danger),
            _ => (),
        }
    }
    shown
}

fn button_face(label: &str, kind: Kind, icon: Option<&'static str>, density: Density, enabled: bool) -> pho_ui::buttons::Button<'static> {
    let mut button = pho_ui::buttons::Button::new(label.to_owned()).variant(kind.variant()).size(density.size()).enabled(enabled);
    if let Some(icon) = icon {
        button = button.icon(IconId::new(icon));
    }
    button
}

/// Compact contextual action in a reserved editor block, with a stable
/// source-bound identity. The same kit face provides paint/focus/AT.
pub(crate) fn contextual_button_at(ui: &mut Ui, id: egui::Id, label: &str, slot: egui::Rect) -> Option<ButtonOutput> {
    let mut face = button_face(label, Kind::Secondary, None, Density::Compact, true).id(id);
    let ideal = face.measure_in(ui, pho_behavior::Proposal::Ideal);
    let min = face.measure_in(ui, pho_behavior::Proposal::Min);
    if slot.width() < min.x || slot.height() < min.y {
        return None;
    }
    let size = egui::vec2(ideal.x.min(slot.width()), ideal.y.min(slot.height()));
    let rect = egui::Rect::from_min_size(egui::pos2(slot.left(), slot.center().y - size.y / 2.0), size);
    Some(face.show_at(ui, rect))
}

/// Non-allocating measurement of the same regular, enabled ghost face used by
/// `button_icon`. The title can reserve the existing right-caption controls
/// without registering them before their original keyboard traversal position.
pub(crate) fn ghost_icon_button_width(ui: &Ui, label: &str, icon: &'static str) -> f32 {
    button_face(label, Kind::Ghost, Some(icon), Density::Regular, true).measure_in(ui, pho_behavior::Proposal::Ideal).x
}

/// A quiet toolbar button that opens a menu: its label, then a chevron icon (the zoom percent, the
/// heading level). `room_for` keeps one width while the label changes ("400%").
pub fn menu_button(ui: &mut Ui, label: &str, room_for: Option<&str>) -> ButtonOutput {
    menu_button_face(label, room_for).show(ui)
}

/// Measure the exact compact menu face without allocating or activating a widget.
pub(crate) fn menu_button_width(ui: &Ui, label: &str) -> f32 {
    menu_button_face(label, None).measure_in(ui, pho_behavior::Proposal::Ideal).x
}

/// The same menu face with a stable toolbar identity when adjacent items move.
pub(crate) fn toolbar_menu_button(ui: &mut Ui, id: egui::Id, label: &str) -> ButtonOutput {
    menu_button_face(label, None).id(id).show(ui)
}

fn menu_button_face(label: &str, room_for: Option<&str>) -> pho_ui::buttons::Button<'static> {
    let mut button = pho_ui::buttons::Button::new(label.to_owned())
        .variant(Kind::Ghost.variant())
        .size(Density::Compact.size())
        .trailing_icon(IconId::new(crate::icons::CHEVRON_DOWN));
    if let Some(room) = room_for {
        button = button.room_for(room.to_owned());
    }
    button
}

/// The native-decoration project title needs an intrinsically measured
/// centered button, not a cached constrained response width. The same craft
/// face measures its label, chevron and metrics without registering a second
/// widget. Center as close to the window center as the actual free gap allows,
/// with raster slack and the original cap. Craft cuts only under real width
/// pressure. If even its readable minimum does not fit, use the same named
/// folder icon as the integrated compact caption, never an overlapping target.
pub(crate) fn centered_menu_button(ui: &mut Ui, label: &str, gap: egui::Rect, center_x: f32, cap: f32) -> Option<ButtonOutput> {
    let room = cap.min(gap.width());
    if room <= 0.0 || gap.height() <= 0.0 {
        return None;
    }
    let place = |size: egui::Vec2| {
        let left = gap.left() + size.x / 2.0;
        // At exactly the gap width, independent floating-point arithmetic
        // can round the two mathematically equal clamp limits differently.
        let right = (gap.right() - size.x / 2.0).max(left);
        let x = center_x.clamp(left, right);
        egui::Rect::from_center_size(egui::pos2(x, gap.center().y), size)
    };
    let mut button = menu_button_face(label, None);
    let natural = button.measure_in(ui, pho_behavior::Proposal::Ideal);
    let wanted = natural.x.ceil() + 2.0;
    if room < wanted && room < button.measure_in(ui, pho_behavior::Proposal::Min).x.ceil() + 2.0 {
        let mut icon = pho_ui::buttons::IconButton::new(IconId::new(crate::icons::FOLDER)).label(label.to_owned()).tooltip(label.to_owned());
        let size = icon.measure_in(ui, pho_behavior::Proposal::Ideal);
        return (size.x > 0.0 && size.y > 0.0 && size.x <= room && size.y <= gap.height()).then(|| icon.show_at(ui, place(size)));
    }
    let size = egui::vec2(wanted.min(room), natural.y.min(gap.height()));
    Some(button.show_at(ui, place(size)))
}

/// What a split button reports: the main part ran, or an entry was picked from its menu.
pub struct Split<T> {
    pub activated: bool,
    pub chosen: Option<T>,
}

/// A primary button with a menu of alternatives on its arrow (Compile ▾).
pub fn split_button<T: Value>(ui: &mut Ui, label: &str, entries: &[Entry<T>], enabled: bool) -> Split<T> {
    let output = pho_ui::buttons::SplitButton::new(label.to_owned(), entries).variant(Variant::PRIMARY).enabled(enabled).show(ui);
    if enabled && ui.is_enabled() {
        theme::solid_action_outline(ui, &output.response, theme::tokens(ui).primary_action());
    }
    Split { activated: output.activated, chosen: output.chosen }
}

/// One choice out of two to four, all visible (Code/Reading, severity filters). Returns whether
/// the choice changed.
pub fn segmented<T: Value>(ui: &mut Ui, label: &str, value: &mut T, entries: &[Entry<T>]) -> bool {
    let before = value.clone();
    // A track around the segments, so the choices read as one control.
    let tokens = theme::tokens(ui);
    // In a row, so the track hugs its segments even inside a vertical layout.
    ui.horizontal(|ui| {
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, tokens.separator))
            .corner_radius(theme::radius::MD)
            .inner_margin(egui::Margin::same(2))
            .show(ui, |ui| pho_ui::choice::Segmented::new(label.to_owned(), Bind::bound(value), entries).show(ui));
    });
    *value != before
}

/// An on/off setting that applies at once. Returns whether it changed.
pub fn switch(ui: &mut Ui, label: &str, on: &mut bool) -> bool {
    let before = *on;
    pho_ui::choice::Switch::new(Bind::bound(on)).label(label.to_owned()).show(ui);
    *on != before
}

/// A switch without visible text, for a row whose title names it; `name` is what a screen reader
/// says. Returns whether it changed.
pub fn switch_named(ui: &mut Ui, name: &str, on: &mut bool) -> bool {
    let before = *on;
    let output = pho_ui::choice::Switch::new(Bind::bound(on)).show(ui);
    let name = name.to_owned();
    ui.ctx().accesskit_node_builder(output.response.id, |node| node.set_label(name));
    *on != before
}

/// A choice inside a form or a list that is confirmed later. Returns whether it changed.
pub fn checkbox(ui: &mut Ui, label: &str, on: &mut bool) -> bool {
    let before = *on;
    pho_ui::choice::Checkbox::new(Bind::bound(on)).label(label.to_owned()).show(ui);
    *on != before
}

/// A single-line text field named `label` (its accessible name; the visible label is the row's).
pub fn text_field(ui: &mut Ui, label: &str, value: &mut String) -> Response {
    field(ui, label, value, FieldOptions::default()).response
}

/// How [`field`] looks and behaves. Every field draws the same box in both themes: a visible
/// border at rest, the focus ring when focused.
#[derive(Clone, Copy, Debug, Default)]
pub struct FieldOptions<'a> {
    /// The search form: magnifier, clear button, Escape clears.
    pub search: bool,
    /// Muted text shown while the field is empty.
    pub placeholder: Option<&'a str>,
    /// Take the width the row leaves instead of a field length.
    pub fill: bool,
    /// Exactly this wide, leaving the rest of the row to the controls after it.
    pub width: Option<f32>,
    /// Take the keyboard focus in this pass.
    pub focus: bool,
    /// Width in characters, for a short field (a page number).
    pub chars: Option<u16>,
    /// Monospace text (paths, keys, URLs).
    pub mono: bool,
}

/// What a field reports.
pub struct Field {
    pub response: Response,
    /// Enter was pressed in the field this pass.
    pub submitted: bool,
    /// The text changed this pass.
    pub changed: bool,
}

/// A text field from the kit. Use it for every text input outside the source editor.
pub fn field(ui: &mut Ui, label: &str, value: &mut String, options: FieldOptions) -> Field {
    use pho_ui::contract::Sizing;
    if let Some(width) = options.width {
        let size = egui::vec2(width, theme::size::CONTROL);
        let options = FieldOptions { width: None, fill: true, ..options };
        return ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| field(ui, label, value, options)).inner;
    }
    let before = value.clone();
    let mut field = if options.search {
        pho_ui::text::TextField::search(label.to_owned(), Bind::bound(value))
    } else {
        pho_ui::text::TextField::new(label.to_owned(), Bind::bound(value))
    }
    .submits();
    if let Some(placeholder) = options.placeholder {
        field = field.placeholder(placeholder.to_owned());
    }
    if options.fill {
        field = field.sizing(Sizing::FillWidth);
    }
    if options.focus {
        field = field.request_focus(pho_ui::runtime::focus::FocusRequest::Take);
    }
    if let Some(chars) = options.chars {
        field = field.width_chars(chars);
    }
    if options.mono {
        field = field.mono();
    }
    let output = field.show(ui);
    Field { response: output.response, submitted: output.submitted, changed: *value != before }
}

/// A monospace multiline field from the kit for pasted text blocks. The label is exposed to
/// AccessKit; the caller renders any visible heading/placeholder around it.
pub fn multiline_field(ui: &mut Ui, label: &str, value: &mut String, placeholder: &str, rows: usize) -> Response {
    multiline_field_with_font(ui, label, value, placeholder, rows, egui::TextStyle::Monospace)
}

/// Writing-assistant prompt in the same kit field, with the prose body face.
pub fn prose_multiline_field(ui: &mut Ui, label: &str, value: &mut String, placeholder: &str, rows: usize) -> Response {
    multiline_field_with_font(ui, label, value, placeholder, rows, egui::TextStyle::Body)
}

fn multiline_field_with_font(ui: &mut Ui, label: &str, value: &mut String, placeholder: &str, rows: usize, font: egui::TextStyle) -> Response {
    let response = ui.add(egui::TextEdit::multiline(value).desired_rows(rows).desired_width(f32::INFINITY).font(font).hint_text(placeholder));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label.to_owned()));
    response
}

/// The kit's localized theme choices for the shared Edit menu.
pub fn theme_menu(ui: &mut Ui) {
    use crate::settings::ThemeChoice;
    let current = ThemeChoice::from_preference(ui.ctx().options(|options| options.theme_preference));
    for (choice, label) in [(ThemeChoice::System, "System"), (ThemeChoice::Light, "Light"), (ThemeChoice::Dark, "Dark")] {
        if menu_radio(ui, crate::i18n::t(label), current == choice).clicked() {
            ui.ctx().set_theme(choice.preference());
        }
    }
}

/// A dropdown choice among `entries`. The box is as wide as its widest entry and at least a field
/// length, so dropdowns in a column line up. Returns whether the choice changed.
pub fn select<T: Value>(ui: &mut Ui, label: &str, value: &mut T, entries: &[Entry<T>]) -> bool {
    select_with(ui, label, value, entries, false)
}

/// [`select`] that fills the width its column offers when `fill` is set (the control column of a
/// settings row), so a column of selects and fields shares both edges.
pub fn select_with<T: Value>(ui: &mut Ui, label: &str, value: &mut T, entries: &[Entry<T>], fill: bool) -> bool {
    let before = value.clone();
    let mut select = pho_ui::pickers::Select::new(label.to_owned(), Bind::bound(value), entries);
    if fill {
        select = select.sizing(pho_ui::contract::Sizing::FillWidth);
    }
    select.show(ui);
    *value != before
}

/// A check box without visible text, for a table row whose content names it; `name` is what a
/// screen reader says. Returns whether it changed.
pub fn check(ui: &mut Ui, name: &str, on: &mut bool) -> bool {
    let before = *on;
    let output = pho_ui::choice::Checkbox::new(Bind::bound(on)).show(ui);
    let name = name.to_owned();
    ui.ctx().accesskit_node_builder(output.response.id, |node| node.set_label(name));
    *on != before
}

/// The meaning of a badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Good,
    Warn,
    Bad,
}

/// A small soft label: a status word, a tag, the `main` mark. A pill, as Overleaf draws its
/// status chips; its colours are the suite's soft tone, with a faint edge in the ink so a neutral
/// one still reads.
pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let tone = match tone {
        Tone::Neutral => ThemeTone::Neutral,
        Tone::Accent => ThemeTone::Accent,
        Tone::Good => ThemeTone::Good,
        Tone::Warn => ThemeTone::Warn,
        Tone::Bad => ThemeTone::Bad,
    };
    let (fill, ink) = theme::tone_colors(ui.visuals().dark_mode, tone);
    let frame = egui::Frame::new()
        .fill(fill)
        // A neutral badge (`main`, counts) keeps only the faint hairline, so it reads as a quiet
        // label and not as an outlined button; tones keep a faint edge in their ink.
        .stroke(egui::Stroke::new(1.0, if tone == ThemeTone::Neutral { theme::tokens(ui).separator } else { ink.gamma_multiply(0.35) }))
        // Rounder than any badge is tall: egui clamps it to a pill.
        .corner_radius(theme::radius::PILL)
        .inner_margin(egui::Margin::symmetric(7, 1));
    let response = frame
        .show(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(text).text_style(egui::TextStyle::Small).color(ink)).selectable(false));
        })
        .response;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    response
}

/// A count (problems, matches); `99+` past 99.
pub fn count_badge(ui: &mut Ui, count: u32) -> Response {
    let text = if count > 99 { "99+".to_owned() } else { count.to_string() };
    badge(ui, &text, Tone::Neutral)
}

/// Progress of a known fraction, or an indeterminate bar with `None`.
pub fn progress(ui: &mut Ui, fraction: Option<f32>) -> Response {
    match fraction {
        Some(fraction) => pho_ui::display::Progress::new(fraction).show(ui),
        None => pho_ui::display::Progress::indeterminate().show(ui),
    }
}

/// A small busy indicator for work without a known end.
pub fn spinner(ui: &mut Ui) -> Response {
    pho_ui::display::Spinner::new().show(ui)
}

/// A key cap for a shortcut, as written for this platform (`Ctrl+S`).
pub fn kbd(ui: &mut Ui, chord: &str) -> Response {
    // A key cap: the frame layer's fill, a control edge and a slightly heavier bottom edge, so it
    // reads as a key and not as a label (craft-ui's Kbd drew plain text).
    let tokens = theme::tokens(ui);
    let galley = egui::WidgetText::from(egui::RichText::new(chord).text_style(egui::TextStyle::Small)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Small,
    );
    let size = egui::vec2(galley.size().x + 2.0 * theme::spacing::SM - 2.0, galley.size().y + theme::spacing::XS);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, chord));
    if ui.is_rect_visible(rect) {
        let edge = tokens.control_border.gamma_multiply(0.6);
        ui.painter().rect(rect, theme::radius::SM, tokens.frame, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        ui.painter().hline(rect.x_range().shrink(theme::radius::SM), rect.bottom() - 0.5, egui::Stroke::new(1.0, tokens.control_border));
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, tokens.text_secondary);
    }
    response
}

/// A panel or dialog section title.
pub fn section_title(ui: &mut Ui, text: &str) -> Response {
    ui.label(egui::RichText::new(text).text_style(crate::fonts::title()).color(theme::tokens(ui).text_primary))
}

/// A container on the `surface` layer: corner `CONTAINER`, a hairline edge, no shadow.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    card_frame(ui).show(ui, add)
}

/// The same card chrome for a panel that owns its own layout.
pub(crate) fn card_frame(ui: &Ui) -> egui::Frame {
    let tokens = theme::tokens(ui);
    egui::Frame::new()
        .fill(tokens.surface)
        .stroke(egui::Stroke::new(1.0, tokens.separator))
        .corner_radius(theme::radius::CONTAINER)
        .inner_margin(egui::Margin::same(theme::spacing::MD as i8))
}

/// One problem from a build: a severity badge, where it is, the message and the compiler's detail.
/// The whole card is one focusable button whose name reads all of it. `id` must be stable.
pub fn problem_card(ui: &mut Ui, id: egui::Id, severity: &str, tone: Tone, place: Option<&str>, message: &str, detail: Option<&str>) -> Response {
    let tokens = theme::tokens(ui);
    let card = card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            badge(ui, severity, tone);
            if let Some(place) = place {
                ui.add(egui::Label::new(egui::RichText::new(place).small().color(tokens.text_secondary)).truncate());
            }
        });
        ui.label(egui::RichText::new(message).color(tokens.text_primary));
        if let Some(detail) = detail {
            ui.label(egui::RichText::new(detail).text_style(crate::fonts::code_small()).color(tokens.text_secondary));
        }
    });
    let rect = card.response.rect;
    let response = ui.interact(rect, id, egui::Sense::click());
    let name = match place {
        Some(place) => format!("{severity}: {message} ({place})"),
        None => format!("{severity}: {message}"),
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    if response.has_focus() {
        ui.painter().rect_stroke(rect, theme::radius::CONTAINER, egui::Stroke::new(2.0, tokens.focus_ring), egui::StrokeKind::Inside);
    } else if response.hovered() {
        // A quiet cue that the card is clickable; focus keeps the strong ring.
        ui.painter().rect_stroke(
            rect,
            theme::radius::CONTAINER,
            egui::Stroke::new(1.0, tokens.control_border.gamma_multiply(0.5)),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// What to show where a list or view has nothing yet: an icon, one sentence, and optionally the
/// action that fills it. Returns whether the action was pressed.
pub fn empty_state(ui: &mut Ui, icon: &'static str, title: &str, body: &str, action: Option<&str>) -> bool {
    let actions: Vec<(&str, Kind)> = action.map(|label| (label, Kind::Primary)).into_iter().collect();
    empty_state_with(ui, icon, title, body, &actions).is_some()
}

/// [`empty_state`] with several actions in one centred row; returns the index of the one pressed.
pub fn empty_state_with(ui: &mut Ui, icon: &'static str, title: &str, body: &str, actions: &[(&str, Kind)]) -> Option<usize> {
    let tokens = theme::tokens(ui);
    let mut pressed = None;
    ui.vertical_centered(|ui| {
        ui.add_space(theme::spacing::XL);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(theme::spacing::XXL, theme::spacing::XXL), egui::Sense::hover());
        crate::widgets::paint_symbol(ui, icon, rect, tokens.text_muted);
        ui.add_space(theme::spacing::SM);
        ui.label(egui::RichText::new(title).text_style(crate::fonts::title()).color(tokens.text_primary));
        ui.label(egui::RichText::new(body).color(tokens.text_secondary));
        if !actions.is_empty() {
            ui.add_space(theme::spacing::MD);
            if actions.len() > 1 {
                // The Dashboard's two localized actions must reserve both
                // complete labels before the first widget consumes the row.
                // A cached, already constrained response width permanently
                // elides the second label even when the canvas has room.
                let width = (actions
                    .iter()
                    .map(|(label, kind)| button_face(label, *kind, None, Density::Regular, true).measure_in(ui, pho_behavior::Proposal::Ideal).x)
                    .sum::<f32>()
                    + ui.spacing().item_spacing.x * (actions.len() - 1) as f32)
                    .ceil()
                    + 2.0; // raster rounding slack, matching the caption measurement
                let mut show_actions = |ui: &mut Ui| {
                    for (index, (label, kind)) in actions.iter().enumerate() {
                        if button(ui, label, *kind).clicked() {
                            pressed = Some(index);
                        }
                    }
                };
                if width <= ui.available_width() {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, theme::size::CONTROL),
                        egui::Layout::left_to_right(egui::Align::Center),
                        show_actions,
                    );
                } else {
                    // Under genuinely tight width, use the existing centered
                    // vertical layout. Keep both actions and their order.
                    show_actions(ui);
                }
                ui.add_space(theme::spacing::XL);
                return;
            }
            // Existing single-action consumers keep their current layout.
            // `vertical_centered` centres a child of known width: the row keeps last frame's width.
            let width_id = ui.scope_id().with("empty-state-actions");
            let width = ui.data(|data| data.get_temp::<f32>(width_id)).unwrap_or(200.0);
            let row = ui.allocate_ui_with_layout(egui::vec2(width, theme::size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                for (index, (label, kind)) in actions.iter().enumerate() {
                    if button(ui, label, *kind).clicked() {
                        pressed = Some(index);
                    }
                }
            });
            let used = row.response.rect.width();
            if (used - width).abs() > 0.5 {
                ui.data_mut(|data| data.insert_temp(width_id, used));
                ui.ctx().request_repaint();
            }
        }
        ui.add_space(theme::spacing::XL);
    });
    pressed
}

/// A placeholder block where content is still loading (a PDF page, a thumbnail).
pub fn skeleton(ui: &mut Ui, size: egui::Vec2) -> Response {
    let tokens = theme::tokens(ui);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, theme::radius::SM, tokens.hover);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, crate::i18n::t("Loading")));
    response
}

/// The main call to action.
pub fn primary_button(ui: &mut Ui, text: &str) -> ButtonOutput {
    button(ui, text, Kind::Primary)
}

/// How a dialog's confirming action is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    Primary,
    /// For actions that delete or discard work.
    Danger,
}

/// A dialog footer: the dismissing action on the left, the confirming one on the right, as the
/// design system's button order asks. Returns the (cancel, confirm) responses.
pub fn dialog_footer(ui: &mut Ui, cancel: &str, confirm: &str, emphasis: Confirm, enabled: bool) -> (ButtonOutput, ButtonOutput) {
    ui.horizontal(|ui| {
        let cancel = secondary_button(ui, cancel);
        let confirm = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let kind = if emphasis == Confirm::Danger { Kind::Danger } else { Kind::Primary };
                button_with(ui, confirm, kind, None, Density::Regular, enabled)
            })
            .inner;
        (cancel, confirm)
    })
    .inner
}

/// An action that deletes or discards work.
pub fn danger_button(ui: &mut Ui, text: &str) -> ButtonOutput {
    button(ui, text, Kind::Danger)
}

/// A supporting action.
pub fn secondary_button(ui: &mut Ui, text: &str) -> ButtonOutput {
    button(ui, text, Kind::Secondary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vux1_actual_kit_button_faces_roles_focus_hover_press_and_disabled() {
        use egui::accesskit::{Action, ActionRequest, TreeId};
        for egui_theme in [egui::Theme::Light, egui::Theme::Dark] {
            let ctx = crate::snapshots::context();
            ctx.set_theme(egui_theme);
            ctx.enable_accesskit();
            let mut time = 0.0;
            let mut frame = |events: Vec<egui::Event>| {
                time += 0.25;
                let mut buttons = Vec::new();
                crate::fonts::pho_input(&ctx);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0));
                let mut output = ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), time: Some(time), ..Default::default() }, |ui| {
                    for (label, kind, enabled) in [
                        ("VUX primary", Kind::Primary, true),
                        ("VUX outline", Kind::Secondary, true),
                        ("VUX ghost", Kind::Ghost, true),
                        ("VUX danger", Kind::Danger, true),
                        ("VUX disabled", Kind::Primary, false),
                    ] {
                        buttons.push(button_with(ui, label, kind, None, Density::Regular, enabled));
                    }
                });
                output.textures_delta.clear();
                (output, buttons)
            };
            let action = |target_node, action| {
                egui::Event::AccessKitActionRequest(ActionRequest { action, target_node, target_tree: TreeId::ROOT, data: None })
            };
            let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
            frame(vec![]);
            let (rest, buttons) = frame(vec![]);
            let tokens = theme::tokens_ctx(&ctx);
            let tree = rest.platform_output.accesskit_update.as_ref().unwrap();
            let node = |label: &str| tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some(label)).unwrap();
            let primary = node("VUX primary").0;
            let outline = node("VUX outline").0;
            let disabled = node("VUX disabled");
            assert!(disabled.1.is_disabled());
            for (label, _, enabled) in [
                ("VUX primary", Kind::Primary, true),
                ("VUX outline", Kind::Secondary, true),
                ("VUX ghost", Kind::Ghost, true),
                ("VUX danger", Kind::Danger, true),
                ("VUX disabled", Kind::Primary, false),
            ] {
                assert_eq!(node(label).1.is_disabled(), !enabled);
                let bounds = node(label).1.bounds().unwrap();
                assert!(bounds.x1 > bounds.x0 && bounds.y1 > bounds.y0);
            }
            let has_fill = |out: &egui::FullOutput, rect, fill| {
                theme::painted_rects(&out.shapes).iter().any(|paint| theme::matching_face(paint.rect, rect) && paint.fill == fill)
            };
            let primary_rect = buttons[0].response.rect;
            let ghost_rect = buttons[2].response.rect;
            assert!(
                theme::painted_rects(&rest.shapes).iter().any(|paint| {
                    theme::matching_face(paint.rect, primary_rect)
                        && paint.fill == tokens.accent
                        && f32::from(paint.corner_radius.nw) >= primary_rect.height() / 2.0 - 1.0
                }),
                "actual primary capsule ({egui_theme:?})"
            );
            assert!(
                theme::painted_rects(&rest.shapes).iter().any(|paint| {
                    theme::matching_face(paint.rect, buttons[1].response.rect)
                        && paint.stroke.color == tokens.control_border
                        && paint.stroke.width > 0.0
                        && paint.corner_radius.nw == theme::radius::MD as u8
                }),
                "actual outline with control corners"
            );
            assert!(has_fill(&rest, buttons[3].response.rect, tokens.danger.rest));
            assert!(!has_fill(&rest, buttons[4].response.rect, tokens.accent));
            assert!(!has_fill(&rest, ghost_rect, tokens.hover), "ghost has no idle plate");

            frame(vec![action(primary, Action::Focus)]);
            let (focused, current) = frame(vec![]);
            assert!(current[0].response.has_focus(), "primary actual keyboard/AT focus");
            assert!(
                theme::painted_rects(&focused.shapes).iter().any(|paint| {
                    theme::matching_face(paint.rect, current[0].response.rect) && paint.stroke.color == tokens.on_accent && paint.stroke.width >= 2.0
                }),
                "visible focus against the solid accent"
            );
            let (_, activated) = frame(vec![key(egui::Key::Enter)]);
            let (_, following) = frame(vec![]);
            assert!(activated[0].clicked() || following[0].clicked(), "focused primary Enter still activates");
            let (_, rejected) = frame(vec![action(disabled.0, Action::Click)]);
            let (_, rejected_next) = frame(vec![]);
            assert!(!rejected[4].clicked() && !rejected_next[4].clicked());
            let (_, selected) = frame(vec![action(outline, Action::Click)]);
            let (_, selected_next) = frame(vec![]);
            assert!(selected[1].clicked() || selected_next[1].clicked(), "custom outline preserves actual AT activation");

            frame(vec![egui::Event::PointerMoved(primary_rect.center())]);
            let (hover, hover_buttons) = frame(vec![]);
            assert!(has_fill(&hover, hover_buttons[0].response.rect, tokens.accent_hover), "actual hover fill");
            let mouse = |pressed| egui::Event::PointerButton {
                pos: primary_rect.center(),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![mouse(true)]);
            let (pressed, pressed_buttons) = frame(vec![]);
            assert!(has_fill(&pressed, pressed_buttons[0].response.rect, tokens.accent_pressed), "actual held press fill");
            frame(vec![mouse(false)]);
            frame(vec![egui::Event::PointerMoved(ghost_rect.center())]);
            let (hover, hover_buttons) = frame(vec![]);
            assert!(has_fill(&hover, hover_buttons[2].response.rect, tokens.hover), "actual ghost hover is a quiet plate");
        }
    }

    #[test]
    fn vux1_keyboard_menu_focus_marker_is_visible_and_disabled_item_stays_disabled() {
        use egui::accesskit::{Action, ActionRequest, TreeId};
        for egui_theme in [egui::Theme::Light, egui::Theme::Dark] {
            let ctx = crate::snapshots::context();
            ctx.set_theme(egui_theme);
            ctx.enable_accesskit();
            let frame = |events| {
                let mut responses = Vec::new();
                crate::fonts::pho_input(&ctx);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(440.0, 320.0));
                let mut output = ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), ..Default::default() }, |ui| {
                    responses.push(menu_item_key(ui, "VUX open", "Ctrl+O", true));
                    responses.push(menu_item(ui, "VUX unavailable", false));
                });
                output.textures_delta.clear();
                (output, responses)
            };
            let action = |target_node, action| {
                egui::Event::AccessKitActionRequest(ActionRequest { action, target_node, target_tree: TreeId::ROOT, data: None })
            };
            frame(vec![]);
            let (initial, _) = frame(vec![]);
            let tree = initial.platform_output.accesskit_update.as_ref().unwrap();
            let menu = |label| tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::MenuItem && node.label() == Some(label)).unwrap();
            let enabled = menu("VUX open").0;
            let unavailable = menu("VUX unavailable");
            assert!(unavailable.1.is_disabled());
            frame(vec![action(enabled, Action::Focus)]);
            let (focused, current) = frame(vec![]);
            assert!(current[0].has_focus());
            let tokens = theme::tokens_ctx(&ctx);
            let ring = |output: &egui::FullOutput, rect| {
                theme::painted_rects(&output.shapes)
                    .iter()
                    .any(|paint| theme::matching_face(paint.rect, rect) && paint.stroke.color == tokens.focus_ring && paint.stroke.width >= 2.0)
            };
            assert!(ring(&focused, current[0].rect), "actual focused MenuItem paint");
            let (_, picked) = frame(vec![action(enabled, Action::Click)]);
            assert!(picked[0].clicked());
            let (_, refused) = frame(vec![action(unavailable.0, Action::Focus), action(unavailable.0, Action::Click)]);
            let (after, current) = frame(vec![]);
            assert!(!refused[1].clicked() && !current[1].clicked());
            assert!(!ring(&after, current[1].rect));
        }
    }

    #[test]
    fn kit_buttons_report_keyboard_and_accesskit_activation() {
        crate::icons::install();
        let ctx = crate::fonts::test_context();
        ctx.enable_accesskit();
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let mut clicks = Vec::new();
        let frame = |events: Vec<egui::Event>, clicks: &mut Vec<&'static str>| {
            crate::fonts::pho_input(&ctx);
            let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                if button(ui, "Save", Kind::Primary).clicked() {
                    clicks.push("button");
                }
                if crate::icons::icon_button(ui, crate::icons::SEARCH, "Search").clicked() {
                    clicks.push("icon");
                }
            });
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        frame(vec![], &mut clicks);
        // Tab to the first button, then Enter.
        frame(vec![key(egui::Key::Tab)], &mut clicks);
        frame(vec![key(egui::Key::Enter)], &mut clicks);
        frame(vec![], &mut clicks);
        assert!(clicks.contains(&"button"), "{clicks:?}");
        // A screen reader's click on the icon button.
        let tree = frame(vec![], &mut clicks);
        let search =
            tree.nodes.iter().find_map(|(id, node)| (node.role() == egui::Role::Button && node.label() == Some("Search")).then_some(*id)).unwrap();
        let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: search,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        });
        frame(vec![click], &mut clicks);
        frame(vec![], &mut clicks);
        assert!(clicks.contains(&"icon"), "{clicks:?}");
    }
}
