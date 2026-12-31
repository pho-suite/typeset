//! Typeset-local semantic colours resolved with the existing craft-theme kit.
//!
//! Syntax, PDF and editor-only colours stay here; every UI surface reads the same craft-theme
//! tokens as the craft-ui components.

use std::sync::{Arc, LazyLock};

use egui::{Color32, Ui};
use pho_theme::{Appearance, Contrast, Mode, Rgba, SUITE_DEFAULT, Size, Srgba, TextSize, Tokens as ThemeTokens, builtins, resolve};
use pho_typeset_engine::BuildStatus;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Palette {
    pub text: Color32,
    pub command: Color32,
    pub environment: Color32,
    pub comment: Color32,
    pub math: Color32,
    pub punctuation: Color32,
    pub gutter: Color32,
    pub background: Color32,
}

impl Palette {
    pub(crate) fn from_visuals(visuals: &egui::Visuals) -> Self {
        if visuals.dark_mode {
            Self {
                text: Color32::from_rgb(220, 223, 228),
                command: Color32::from_rgb(112, 170, 255),
                environment: Color32::from_rgb(198, 155, 255),
                comment: Color32::from_rgb(128, 160, 128),
                math: Color32::from_rgb(104, 205, 196),
                punctuation: Color32::from_rgb(158, 166, 176),
                gutter: Color32::from_rgb(148, 156, 168),
                background: Tokens::from_visuals(visuals).surface,
            }
        } else {
            Self {
                text: Color32::from_rgb(42, 44, 48),
                command: Color32::from_rgb(23, 82, 176),
                environment: Color32::from_rgb(116, 50, 170),
                comment: Color32::from_rgb(84, 118, 74),
                math: Color32::from_rgb(16, 118, 110),
                punctuation: Color32::from_rgb(105, 110, 118),
                gutter: Color32::from_rgb(105, 110, 118),
                background: Tokens::from_visuals(visuals).surface,
            }
        }
    }
}

pub(crate) fn error(ui: &Ui) -> Color32 {
    tokens(ui).error
}

pub(crate) fn warning(ui: &Ui) -> Color32 {
    tokens(ui).warning
}

pub(crate) fn success(ui: &Ui) -> Color32 {
    tokens(ui).success
}

pub(crate) fn running(ui: &Ui) -> Color32 {
    tokens(ui).warning
}

pub(crate) fn status(ui: &Ui, status: BuildStatus) -> Color32 {
    match status {
        BuildStatus::Succeeded => success(ui),
        BuildStatus::Failed => error(ui),
        BuildStatus::Running | BuildStatus::Cancelling => running(ui),
        _ => ui.visuals().weak_text_color(),
    }
}

pub(crate) fn toast_background(ui: &Ui) -> Color32 {
    tokens(ui).raised
}

/// A drop shadow under pages and cards; `alpha` sets its strength.
pub(crate) fn shadow(alpha: u8) -> Color32 {
    Color32::from_black_alpha(alpha)
}

/// Outlines checkboxes and similar framed controls in `ui` at 3:1 or more; egui's default
/// outline is the border token, which nearly vanishes on light panels.
pub(crate) fn outline_controls(ui: &mut Ui) {
    let tokens = tokens(ui);
    ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1.0, tokens.control_border);
    ui.visuals_mut().widgets.hovered.bg_stroke = egui::Stroke::new(1.0, tokens.text_secondary);
}

pub(crate) fn pdf_page_ctx(ctx: &egui::Context) -> Color32 {
    if ctx.global_style().visuals.dark_mode { Color32::from_rgb(238, 238, 234) } else { Color32::from_rgb(248, 248, 246) }
}

pub(crate) fn pdf_page(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(238, 238, 234) } else { Color32::from_rgb(248, 248, 246) }
}

pub(crate) fn pdf_page_text(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_gray(90) } else { Color32::from_gray(120) }
}

pub(crate) fn pdf_page_number(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_gray(160) } else { Color32::from_gray(100) }
}

pub(crate) fn pdf_page_border(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_gray(100) } else { Color32::from_gray(210) }
}

pub(crate) fn pdf_search(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgba_unmultiplied(255, 214, 0, 85) } else { Color32::from_rgba_unmultiplied(255, 214, 0, 55) }
}

pub(crate) fn pdf_search_current(ui: &Ui) -> Color32 {
    let _ = ui;
    Color32::from_rgba_unmultiplied(255, 170, 0, 120)
}

pub(crate) fn pdf_selection(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgba_unmultiplied(90, 150, 255, 110) } else { Color32::from_rgba_unmultiplied(90, 150, 255, 90) }
}

pub(crate) fn pdf_sync_fill(ui: &Ui) -> Color32 {
    let _ = ui;
    Color32::from_rgba_unmultiplied(255, 196, 0, 120)
}

pub(crate) fn pdf_sync_stroke(ui: &Ui) -> Color32 {
    let _ = ui;
    Color32::from_rgb(230, 160, 0)
}

pub(crate) fn editor_active_line(ui: &Ui) -> Color32 {
    active_line_color(ui.visuals().dark_mode)
}

fn active_line_color(dark: bool) -> Color32 {
    if dark { Color32::from_rgba_unmultiplied(255, 255, 255, 10) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 8) }
}

pub(crate) fn editor_gutter_line(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgba_unmultiplied(255, 255, 255, 28) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 24) }
}

/// Spacing steps for layout rhythm. Values are logical points.
// The whole scale is kept; screens move onto it in docs/UI-PLAN.vi.md P3–P5.
#[allow(dead_code)]
pub(crate) mod spacing {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Fixed sizes of the shell, all on the 4 px grid (`UNIT`); DESIGN-SYSTEM.vi.md §Kích thước gives
/// the reasons. Bars keep these heights whatever they hold, so the window has one rhythm.
pub(crate) mod size {
    /// The grid: every gap and size is a multiple of it.
    pub const UNIT: f32 = 4.0;
    /// Menu bar with the project title, History and Layout.
    pub const TOP_BAR: f32 = 36.0;
    /// The editor's open-file tabs.
    pub const TAB_BAR: f32 = 32.0;
    /// Toolbars: the editor's formatting row and the PDF's Compile row.
    pub const TOOLBAR: f32 = 36.0;
    /// The status bar at the bottom.
    pub const STATUS_BAR: f32 = 24.0;
    /// The icon rail: its width, and the square each button sits in.
    pub const RAIL: f32 = 44.0;
    pub const RAIL_BUTTON: f32 = 36.0;
    /// Rows of the file tree, outline and lists.
    pub const ROW: f32 = 28.0;
    /// Default height of buttons and fields.
    pub const CONTROL: f32 = 28.0;
    /// The slim action bar of a toolbar (Compile), and the controls that line up with it.
    pub const SLIM: f32 = 24.0;
    /// Height of a dialog's title band with the compact craft-ui frame.
    pub const DIALOG_HEADER: f32 = 34.0;
    /// The compact craft-ui dialog frame padding around its title row.
    pub const DIALOG_HEADER_INSET: f32 = 6.0;
    /// The mark beside the name in the About dialog.
    pub const ABOUT_MARK: f32 = 40.0;
    /// A toolbar switch (Code | Reading), two points taller than the bar for its inner padding.
    pub const SWITCH: f32 = 26.0;
    /// The arrow part of a split action.
    pub const SPLIT_ARROW: f32 = 26.0;
    /// Default widths of the side panel and the PDF pane (both resizable).
    pub const SIDE_PANEL: f32 = 272.0;
    pub const MIN_EDITOR: f32 = 332.0;
    pub const MIN_PDF: f32 = 316.0;
    pub const PDF_PANE: f32 = 480.0;
    /// Inner padding of panels and toolbars, horizontally.
    pub const PAD: f32 = 8.0;
    /// Outer width of a template card (136 px content plus its margins).
    pub const TEMPLATE_CARD: f32 = 160.0;
    /// Gap between template cards.
    pub const TEMPLATE_GAP: f32 = 12.0;
    /// Read-only template preview inside the New Project wizard.
    pub const TEMPLATE_PREVIEW: f32 = 120.0;
    /// Scroll height of a long source list in a dialog.
    pub const SOURCE_LIST: f32 = 320.0;
}

/// The type scale (points). Body text, small labels and hints, panel and dialog titles, code.
pub(crate) mod text {
    pub const BODY: f32 = 13.0;
    pub const SMALL: f32 = 12.0;
    pub const TITLE: f32 = 16.0;
    pub const HEADING: f32 = 24.0;
    pub const CODE: f32 = 13.0;
    /// Only for counts inside badges and page numbers under PDF thumbnails.
    pub const MICRO: f32 = 10.0;
}

/// A 1 px rule across the available width, in the hairline colour; replaces egui's separator
/// between shell regions, which also added uneven space around itself.
/// A vertical hairline the full height of the row, between side-by-side panes.
pub(crate) fn vrule_full(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(spacing::SM + 1.0, ui.available_height()), egui::Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), egui::Stroke::new(1.0, tokens(ui).separator));
}

/// A short vertical hairline between toolbar groups.
pub(crate) fn vrule(ui: &mut Ui) {
    let height = size::TOOLBAR / 2.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(spacing::SM + 1.0, height), egui::Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), egui::Stroke::new(1.0, tokens(ui).separator));
}

pub(crate) fn rule(ui: &mut Ui) {
    rule_outset(ui, 0.0);
}

/// Extend only the paint of a rule through existing horizontal panel padding.
/// The allocated size, layout and interaction remain unchanged.
pub(crate) fn rule_outset(ui: &mut Ui, horizontal: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    let line = rect.expand2(egui::vec2(horizontal, 0.0));
    ui.painter().hline(line.x_range(), line.center().y, egui::Stroke::new(1.0, tokens(ui).separator));
}

/// White at `alpha`: a mask pixel, tinted to the text colour when drawn (Visual's formulas).
pub(crate) fn ink(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}

/// A horizontal hairline inside a dialog or popup.
pub(crate) fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.0, tokens(ui).divider));
}

/// A vertical hairline `height` tall inside a dialog or popup.
pub(crate) fn vdivider(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(1.0, height), egui::Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), egui::Stroke::new(1.0, tokens(ui).divider));
}

/// Corner radii for controls and surfaces.
pub(crate) mod radius {
    /// Small things: badges, checkboxes, swatches.
    pub const SM: f32 = 4.0;
    /// Fluent-inspired 4 pt control corners: fields, selects, text/icon buttons, tabs and rows.
    /// Toolbar mode switches and status badges keep their pill shape.
    pub const MD: f32 = 4.0;
    /// Containers: cards, tables.
    pub const CONTAINER: f32 = 8.0;
    /// The shell's panes (rail and file panel, editor, PDF): rounded cards `size::UNIT` apart on
    /// the frame, as a code editor's floating panes.
    pub const PANE: f32 = 6.0;
    /// Floating surfaces: menus, popups, tooltips, toasts.
    pub const FLOATING: f32 = 8.0;
    /// Dialogs.
    pub const DIALOG: f32 = 12.0;
    /// Pills (status badges): larger than anything that takes it is tall.
    pub const PILL: f32 = 99.0;
}

/// Durations of state changes, in seconds. egui skips them when its animation time is zero.
pub(crate) mod motion {
    /// Hover, press and selection colour changes.
    pub const FAST: f32 = 0.1;
    /// Opening folders, menus and popups.
    pub const MEDIUM: f32 = 0.12;
    /// Showing and hiding panels.
    #[allow(dead_code)]
    pub const PANEL: f32 = 0.16;
}

/// The two shadows of the design: one for floating surfaces, one for dialogs. Nothing else casts
/// a shadow.
pub(crate) mod elevation {
    use egui::Shadow;

    pub(crate) fn floating(dark: bool) -> Shadow {
        Shadow { offset: [0, 4], blur: 12, spread: 0, color: super::shadow(if dark { 90 } else { 28 }) }
    }

    pub(crate) fn dialog(dark: bool) -> Shadow {
        Shadow { offset: [0, 12], blur: 32, spread: 0, color: super::shadow(if dark { 120 } else { 40 }) }
    }
}

/// Semantic surface, text and state colours for the shell and editor.
///
/// Raw colours live here so components never carry their own palette.
#[derive(Clone, Copy)]
pub(crate) struct Tokens {
    /// Layer 1, the window frame: window background, top bar, rail, status bar and the gaps
    /// between panes.
    pub frame: Color32,
    /// The icon rail's card: halfway between `frame` and `surface`, so it reads as the start of
    /// the file panel's card it joins, one step quieter.
    pub rail: Color32,
    /// Layer 2, where content sits: the side panel, the editor, the PDF pane's toolbar, cards and
    /// the dashboard table.
    pub surface: Color32,
    /// Layer 3, behind documents: the area around PDF pages. Equal to `surface` in dark mode,
    /// where the pages themselves stand out.
    pub canvas: Color32,
    /// Layer 4, floating above everything: menus, dialogs, popups and toasts.
    pub raised: Color32,
    /// Hairlines between regions and around cards; seen on every layer but never loud.
    pub separator: Color32,
    /// Hairlines inside raised layers (dialogs, popups).
    pub divider: Color32,
    /// The edge of a control that must be seen to be used (fields, checkboxes, outlined
    /// segments): 3:1 or more on every layer.
    pub control_border: Color32,
    /// Item states shared by rail items, tabs and rows: under the pointer, held down, chosen.
    /// May be composited over each layer during the hover animation.
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    /// The quiet disabled presentation is never a dimmed primary action.
    pub disabled_fill: Color32,
    pub disabled_text: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    /// The accent fill under the pointer and held down (the Compile bar's parts).
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub on_accent: Color32,
    /// Accent-coloured marks on panels: selected icons, selection bars, links.
    pub accent_text: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub focus_ring: Color32,
    pub danger: ActionColors,
    /// The fill craft-ui's `DialogHost` gives a dialog (the panel surface): what sits
    /// behind content drawn inside one.
    pub dialog: Color32,
}

impl Tokens {
    pub(crate) fn from_visuals(visuals: &egui::Visuals) -> Self {
        let dark = visuals.dark_mode;
        let theme = resolved(dark);
        let frame = rgba(if dark { theme.color.surface.background } else { theme.color.surface.panel });
        let surface = rgba(if dark { theme.color.surface.canvas } else { theme.color.surface.sunken });
        Self {
            frame,
            rail: frame.lerp_to_gamma(surface, 0.5),
            surface,
            canvas: rgba(theme.color.surface.canvas),
            // Light menus are white like the surface; the window stroke and shadow lift them.
            raised: rgba(if dark { theme.color.surface.raised } else { theme.color.surface.sunken }),
            separator: rgba(theme.color.line.border),
            divider: rgba(theme.color.line.divider),
            control_border: rgba(theme.color.line.control_edge),
            // The same item states craft-ui's own controls use; pale selection has an
            // independent contrasting accent/edge/marker, not colour alone.
            hover: rgba(theme.color.state.hover),
            pressed: rgba(theme.color.state.pressed),
            selected: rgba(theme.color.state.selected),
            disabled_fill: rgba(theme.color.state.disabled_fill),
            disabled_text: rgba(theme.color.text.disabled),
            text_primary: rgba(theme.color.text.normal),
            text_secondary: rgba(theme.color.text.muted),
            text_muted: rgba(theme.color.text.faint),
            accent: rgba(theme.color.accent.strong),
            accent_hover: rgba(theme.color.accent.strong_hover),
            accent_pressed: rgba(theme.color.accent.strong_pressed),
            on_accent: rgba(theme.color.text.on_strong),
            accent_text: rgba(theme.color.accent.text),
            success: rgba(theme.color.status.good.fg),
            warning: rgba(theme.color.status.warn.fg),
            error: rgba(theme.color.status.bad.fg),
            focus_ring: rgba(theme.color.line.focus),
            danger: ActionColors {
                rest: rgba(theme.color.status.bad.solid),
                hover: rgba(theme.color.status.bad.solid_hover),
                pressed: rgba(theme.color.status.bad.solid_pressed),
                ink: rgba(theme.color.text.on_status),
                edge: Some(rgba(theme.color.status.bad.fg)),
            },
            dialog: rgba(theme.color.surface.panel),
        }
    }
}

/// A solid action has a single ink that holds contrast on all of its states.
#[derive(Clone, Copy)]
pub(crate) struct ActionColors {
    pub rest: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub ink: Color32,
    /// The preserved status red needs an independent edge on dark surfaces.
    pub edge: Option<Color32>,
}

impl Tokens {
    pub(crate) fn primary_action(&self) -> ActionColors {
        ActionColors { rest: self.accent, hover: self.accent_hover, pressed: self.accent_pressed, ink: self.on_accent, edge: None }
    }
}

/// Craft's neutral focus ring is drawn inside the face. Solid violet/red
/// actions need their own on-fill focus ink (especially in dark mode).
/// This adds paint only, preserving the kit's actual focus/activation.
pub(crate) fn solid_action_outline(ui: &Ui, response: &egui::Response, action: ActionColors) {
    if !response.enabled() || !ui.is_rect_visible(response.rect) {
        return;
    }
    let stroke = if response.has_focus() { Some(egui::Stroke::new(2.0, action.ink)) } else { action.edge.map(|color| egui::Stroke::new(1.0, color)) };
    if let Some(stroke) = stroke {
        ui.painter().rect_stroke(response.rect, radius::MD, stroke, egui::StrokeKind::Inside);
    }
}

/// Log counts are filled by the *status* colour, not the accent. Choose the
/// highest-contrast opaque ink without changing the status fill itself.
pub(crate) fn on_status_count(fill: Color32) -> Color32 {
    let fill = Rgba::rgb(fill.r(), fill.g(), fill.b());
    let ink = if pho_theme::contrast_ratio(Rgba::BLACK, fill) >= pho_theme::contrast_ratio(Rgba::WHITE, fill) { Rgba::BLACK } else { Rgba::WHITE };
    rgba(ink)
}

/// A tone's soft fill and the ink that reads on it (badges), from the Typeset theme.
pub(crate) fn tone_colors(dark: bool, tone: pho_theme::variant::Tone) -> (Color32, Color32) {
    let theme = resolved(dark);
    (rgba(tone.soft_fill(theme)), rgba(tone.on_soft(theme)))
}

fn rgba(value: Rgba) -> Color32 {
    Color32::from(Srgba::from(value))
}

/// The existing suite base is copied locally; no shared theme, preference or
/// persisted selection changes. One definition feeds both craft-ui and the
/// hand-painted shell, so components cannot drift into different palettes.
/// Brand colours from the unchanged assets/brand/pho-typeset.svg: the violet
/// bowl/pen (#6D28D9) in Light and lavender highlights (#C4B5FD) in Dark.
fn definition() -> &'static Arc<pho_theme::ThemeDef> {
    use pho_theme::ColorToken as C;
    static DEF: LazyLock<Arc<pho_theme::ThemeDef>> = LazyLock::new(|| {
        let mut def = suite_definition().clone();
        for mode in [Mode::Light, Mode::Dark] {
            // Preserve the existing semantic status palette rather than
            // re-deriving warning/error/diff-related colours from the brand accent.
            let baseline = resolve(&def, appearance(mode), None).tokens.color;
            let (pins, colors) = match mode {
                Mode::Light => (
                    &mut def.pins.light,
                    &[
                        (C::SurfaceBackground, 0xF2F1F6),
                        (C::SurfacePanel, 0xF2F1F6),
                        (C::SurfaceChrome, 0xF2F1F6),
                        (C::SurfaceCanvas, 0xF4F3F8),
                        (C::SurfaceRaised, 0xFFFFFF),
                        (C::SurfaceSunken, 0xFFFFFF),
                        (C::SurfaceControl, 0xEEEAF5),
                        (C::SurfaceKnob, 0xFFFFFF),
                        (C::TextNormal, 0x252038),
                        (C::TextMuted, 0x59536C),
                        (C::TextFaint, 0x655C76),
                        (C::TextDisabled, 0x736C83),
                        (C::TextOnAccent, 0xFFFFFF),
                        (C::TextOnStrong, 0xFFFFFF),
                        (C::TextOnSelected, 0x252038),
                        (C::LineBorder, 0xDCD8E7),
                        (C::LineDivider, 0xE6E3ED),
                        (C::LineControlEdge, 0x7A718A),
                        (C::LineOutline, 0x7A718A),
                        (C::LineKnobEdge, 0x615473),
                        (C::LineFocus, 0x49316F),
                        (C::AccentSolid, 0x6D28D9),
                        (C::AccentHover, 0x5B21B6),
                        (C::AccentPressed, 0x4C1D95),
                        (C::AccentStrong, 0x6D28D9),
                        (C::AccentStrongHover, 0x5B21B6),
                        (C::AccentStrongPressed, 0x4C1D95),
                        (C::AccentSoft, 0xE9E0FB),
                        (C::AccentBorder, 0x5B21B6),
                        (C::AccentText, 0x5B21B6),
                        (C::AccentOnSoft, 0x5B21B6),
                        (C::StateHover, 0xEEEAF5),
                        (C::StatePressed, 0xE3D9F5),
                        (C::StateSelected, 0xE9E0FB),
                        (C::StateSelectedHover, 0xE5DAF9),
                        (C::StateDisabledFill, 0xEDEAF2),
                    ][..],
                ),
                Mode::Dark => (
                    &mut def.pins.dark,
                    &[
                        (C::SurfaceBackground, 0x201A2C),
                        (C::SurfacePanel, 0x342C44),
                        (C::SurfaceChrome, 0x201A2C),
                        (C::SurfaceCanvas, 0x2A2438),
                        (C::SurfaceRaised, 0x342C44),
                        (C::SurfaceSunken, 0x201A2C),
                        (C::SurfaceControl, 0x3A2F4C),
                        (C::SurfaceKnob, 0xFFFFFF),
                        (C::TextNormal, 0xF0ECF8),
                        (C::TextMuted, 0xD2CADF),
                        (C::TextFaint, 0xBBAFCF),
                        (C::TextDisabled, 0x9B8EAE),
                        (C::TextOnAccent, 0x251548),
                        (C::TextOnStrong, 0x251548),
                        (C::TextOnSelected, 0xF0ECF8),
                        (C::LineBorder, 0x51445F),
                        (C::LineDivider, 0x51445F),
                        (C::LineControlEdge, 0xBAAACF),
                        (C::LineOutline, 0xBAAACF),
                        (C::LineKnobEdge, 0x251548),
                        (C::LineFocus, 0xD6C6FF),
                        (C::AccentSolid, 0xC4B5FD),
                        (C::AccentHover, 0xD3C6FE),
                        (C::AccentPressed, 0xAD99F0),
                        (C::AccentStrong, 0xC4B5FD),
                        (C::AccentStrongHover, 0xD3C6FE),
                        (C::AccentStrongPressed, 0xAD99F0),
                        (C::AccentSoft, 0x4A3A63),
                        (C::AccentBorder, 0xD5C5FF),
                        (C::AccentText, 0xD5C5FF),
                        (C::AccentOnSoft, 0xD5C5FF),
                        (C::StateHover, 0x3A2F4C),
                        (C::StatePressed, 0x514069),
                        (C::StateSelected, 0x4A3A63),
                        (C::StateSelectedHover, 0x514069),
                        (C::StateDisabledFill, 0x342C44),
                    ][..],
                ),
            };
            for &token in C::ALL.iter().filter(|token| token.path().starts_with("status.")) {
                pins.refs.remove(&token);
                pins.colors.insert(token, baseline.get(token));
            }
            for &(token, rgb) in colors {
                pins.refs.remove(&token);
                pins.colors.insert(token, Rgba::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
            }
            // A different, subtle editor/text selection plate. The source
            // editor preserves its syntax glyph colours, so a strong primary
            // tint would destroy their contrast. Opaque also prevents stacked
            // selection spans/active lines from accumulating the tint. A
            // separate range outline supplies the visible marker.
            let selection = if mode == Mode::Light { Rgba::rgb(0xF6, 0xF0, 0xFF) } else { Rgba::rgb(0x3B, 0x23, 0x56) };
            pins.refs.remove(&C::StateTextSelection);
            pins.colors.insert(C::StateTextSelection, selection);
            // Keep the existing Typeset destructive solid colours and white
            // text. They are intentionally independent of the logo-violet accent.
            for (token, color) in [
                (C::StatusBadSolid, Rgba::rgb(0xC5, 0x36, 0x2C)),
                (C::StatusBadSolidHover, Rgba::rgb(0xAE, 0x2E, 0x25)),
                (C::StatusBadSolidPressed, Rgba::rgb(0x96, 0x27, 0x1F)),
                (C::TextOnStatus, Rgba::WHITE),
            ] {
                pins.refs.remove(&token);
                pins.colors.insert(token, color);
            }
        }
        // Keep the existing 4 pt control radius, and resolve Craft button faces to the same
        // radius (including its gallery SplitButton). This override is Typeset-local.
        let mut shape = def.shape.unwrap_or(pho_theme::ShapeSeed {
            radius: None,
            radius_offset: None,
            button_radius: None,
            edge: None,
            knob: None,
            wells: None,
            grip: None,
            locator: None,
        });
        shape.radius_offset = Some(pho_theme::RadiusOffset { control: radius::MD - 3.0, surface: 0.0, window: 0.0 });
        shape.button_radius = Some(radius::MD);
        def.shape = Some(shape);
        Arc::new(def)
    });
    &DEF
}

fn suite_definition() -> &'static pho_theme::ThemeDef {
    builtins().iter().find(|theme| theme.id.as_str() == SUITE_DEFAULT).unwrap_or(&builtins()[0])
}

fn appearance(mode: Mode) -> Appearance {
    Appearance { mode, contrast: Contrast::Standard, size: Size::Compact, text_size: TextSize::Small, reduced_motion: true }
}

pub(crate) fn root_env(mode: Mode) -> pho_ui::runtime::env::RootEnv {
    pho_ui::runtime::env::RootEnv::default().library_theme(definition().clone()).mode(mode)
}

fn resolved(dark: bool) -> &'static ThemeTokens {
    static DARK: LazyLock<ThemeTokens> = LazyLock::new(|| resolve_theme(Mode::Dark));
    static LIGHT: LazyLock<ThemeTokens> = LazyLock::new(|| resolve_theme(Mode::Light));
    if dark { &DARK } else { &LIGHT }
}

fn resolve_theme(mode: Mode) -> ThemeTokens {
    resolve(definition(), appearance(mode), None).tokens
}

/// Apply the app-level spacing and focus treatment once after the theme is chosen.
pub(crate) fn install(ctx: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let mut style = (*ctx.style_of(theme)).clone();
        let tokens = Tokens::from_visuals(&style.visuals);
        let dark = style.visuals.dark_mode;
        style.spacing.item_spacing = egui::vec2(spacing::SM, spacing::XS);
        style.spacing.button_padding = egui::vec2(spacing::SM, spacing::XS);
        // Controls are 28 high on the shared rhythm (§2.4 of docs/UI-PLAN.vi.md).
        style.spacing.interact_size.y = size::CONTROL;
        style.animation_time = motion::MEDIUM;
        // A wider hit target than the visible 4 pt gap.
        style.interaction.resize_grab_radius_side = 5.0;
        // Scroll bars stay out of the way: hidden at rest, faint near the pointer.
        style.spacing.scroll.dormant_handle_opacity = 0.0;
        style.spacing.scroll.active_handle_opacity = 0.35;
        style.spacing.scroll.interact_handle_opacity = 0.6;
        // No fade at the scroll edges: egui paints it as a square band of the background colour,
        // which spills past a rounded card's bottom corners (`radius::PANE`) as a half-tone square.
        // The panes follow a code editor's, which do not fade either.
        style.spacing.scroll.fade.strength = 0.0;
        style.visuals.window_corner_radius = egui::CornerRadius::same(radius::DIALOG as u8);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(radius::FLOATING as u8);
        style.visuals.window_shadow = elevation::dialog(dark);
        style.visuals.popup_shadow = elevation::floating(dark);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(radius::MD as u8);
        }
        style.visuals.panel_fill = tokens.frame;
        // egui's default weak text is the body colour at 60% alpha, under 2:1 on our dark panels;
        // hints, paths and status text use the secondary token instead (over 4.5:1 everywhere).
        style.visuals.weak_text_color = Some(tokens.text_secondary);
        // Plain labels read as body text, not egui's dimmed default grey.
        style.visuals.widgets.noninteractive.fg_stroke.color = tokens.text_primary;
        // Menus, popups and dialogs float on the raised layer with a hairline edge.
        style.visuals.window_fill = tokens.raised;
        style.visuals.window_stroke = egui::Stroke::new(1.0, tokens.separator);
        style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, tokens.separator);
        style.visuals.selection.bg_fill = rgba(resolved(dark).color.state.text_selection);
        style.visuals.selection.stroke = egui::Stroke::new(1.0, tokens.focus_ring);
        style.visuals.text_cursor.stroke.color = tokens.focus_ring;
        style.visuals.widgets.active.bg_stroke = egui::Stroke::new(2.0, tokens.focus_ring);
        style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, tokens.control_border);
        ctx.set_style_of(theme, style);
    }
}

pub(crate) fn tokens(ui: &Ui) -> Tokens {
    Tokens::from_visuals(ui.visuals())
}

pub(crate) fn tokens_ctx(ctx: &egui::Context) -> Tokens {
    Tokens::from_visuals(&ctx.global_style().visuals)
}

/// Inspect actual painted faces in headless component regressions, including
/// the craft kit's grouped shape lists. No GPU or snapshot regeneration.
#[cfg(test)]
pub(crate) fn painted_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<&egui::epaint::RectShape> {
    fn visit<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::epaint::RectShape>) {
        match shape {
            egui::Shape::Rect(rect) => out.push(rect),
            egui::Shape::Vec(items) => {
                for item in items {
                    visit(item, out);
                }
            }
            _ => (),
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        visit(&clipped.shape, &mut out);
    }
    out
}

#[cfg(test)]
pub(crate) fn matching_face(a: egui::Rect, b: egui::Rect) -> bool {
    a.min.distance(b.min) <= 2.0 && a.max.distance(b.max) <= 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(value: u8) -> f32 {
        let value = f32::from(value) / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    }

    fn luminance(color: Color32) -> f32 {
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    /// `top` (premultiplied) composited over the opaque `bottom`.
    fn over(top: Color32, bottom: Color32) -> Color32 {
        let keep = 1.0 - f32::from(top.a()) / 255.0;
        let channel = |t: u8, b: u8| (f32::from(t) + f32::from(b) * keep).round().min(255.0) as u8;
        Color32::from_rgb(channel(top.r(), bottom.r()), channel(top.g(), bottom.g()), channel(top.b(), bottom.b()))
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn syntax_colours_meet_contrast_on_their_background() {
        for dark in [true, false] {
            let visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            let palette = Palette::from_visuals(&visuals);
            for (name, color) in [
                ("text", palette.text),
                ("command", palette.command),
                ("environment", palette.environment),
                ("comment", palette.comment),
                ("math", palette.math),
                ("gutter", palette.gutter),
            ] {
                assert!(
                    contrast(color, palette.background) >= 4.5,
                    "{name} on {} background: {:.2}",
                    if dark { "dark" } else { "light" },
                    contrast(color, palette.background)
                );
            }
        }
    }

    #[test]
    fn dashboard_tag_palette_text_is_readable_in_both_themes() {
        use pho_theme::variant::Tone;
        for dark in [true, false] {
            let visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            let surface = Tokens::from_visuals(&visuals).surface;
            for tone in [Tone::Neutral, Tone::Accent, Tone::Good, Tone::Warn, Tone::Bad] {
                let (fill, ink) = tone_colors(dark, tone);
                let background = over(fill, surface);
                let ratio = contrast(over(ink, background), background);
                assert!(ratio >= 4.5, "{} ({dark}): {ratio}", tone.name());
            }
        }
    }

    #[test]
    fn vux1_root_kit_palette_matches_painted_palette_and_keeps_status_colors() {
        use pho_theme::ColorToken as C;
        for (mode, egui_theme) in [(Mode::Light, egui::Theme::Light), (Mode::Dark, egui::Theme::Dark)] {
            let ctx = crate::fonts::test_context();
            ctx.set_theme(egui_theme);
            super::install(&ctx);
            crate::fonts::pho_input(&ctx);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let root = pho_ui::runtime::env::Env::of(ui);
                let local = resolved(mode == Mode::Dark);
                let tokens = super::tokens(ui);
                // Actual craft-ui frame and local painter read one definition,
                // including controls, selected states, and status badges.
                assert_eq!(root.tokens.color, local.color);
                assert_eq!(rgba(root.tokens.color.accent.strong), tokens.accent);
                assert_eq!(rgba(root.tokens.color.line.control_edge), tokens.control_border);
                assert_eq!(rgba(root.tokens.color.state.selected), tokens.selected);
                let baseline = resolve(suite_definition(), appearance(mode), None).tokens.color;
                for &token in C::ALL.iter().filter(|token| token.path().starts_with("status.")) {
                    if !matches!(token, C::StatusBadSolid | C::StatusBadSolidHover | C::StatusBadSolidPressed) {
                        assert_eq!(local.color.get(token), baseline.get(token), "unchanged status {}", token.path());
                    }
                }
                assert_eq!(local.color.status.bad.solid, Rgba::rgb(0xC5, 0x36, 0x2C));
                assert_eq!(local.color.text.on_status, Rgba::WHITE);
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn vux1_effective_action_selection_and_focus_contrast() {
        use pho_theme::variant::{Emphasis, Tone, VariantLook};
        for dark in [false, true] {
            let visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            let t = Tokens::from_visuals(&visuals);
            let local = resolved(dark);
            let c = &local.color;
            let check = |name: &str, ink, fill, min| {
                let ratio = contrast(ink, fill);
                assert!(ratio >= min, "{name} dark={dark}: {ratio:.2} (<{min})");
            };
            let layers = [t.frame, t.rail, t.surface, t.canvas, t.raised, t.dialog];
            for background in layers {
                check("neutral focus", t.focus_ring, background, 3.0);
                check("disabled ink", t.disabled_text, background, 3.0);
                check("outline edge", rgba(c.line.outline), background, 3.0);
                for state in [t.hover, t.pressed, t.selected, rgba(c.state.selected_hover)] {
                    let fill = over(state, background);
                    check("state primary text", t.text_primary, fill, 4.5);
                    check("state secondary text", t.text_secondary, fill, 4.5);
                    check("neutral focused state", t.focus_ring, fill, 3.0);
                }
                let selected = over(t.selected, background);
                check("independent selected marker", t.accent_text, selected, 3.0);
                check("selected outline", t.control_border, selected, 3.0);
                let soft = over(rgba(c.accent.soft), background);
                check("kit selected icon/text", rgba(c.accent.on_soft), soft, 4.5);
                check("kit selected edge", rgba(c.accent.border), soft, 3.0);
                check("kit selected edge against layer", rgba(c.accent.border), background, 3.0);
                for action in [t.primary_action(), t.danger] {
                    for fill in [action.rest, action.hover, action.pressed] {
                        check("solid action label, separate divider/focus", action.ink, fill, 4.5);
                        // The original red gets a separate contrasting outer edge.
                        check("solid action boundary", action.edge.unwrap_or(fill), background, 3.0);
                    }
                }
                for fill in [c.accent.solid, c.accent.pressed] {
                    check("on choice boundary", rgba(fill), background, 3.0);
                    check("choice check/radio mark", rgba(c.text.on_accent), rgba(fill), 4.5);
                    let knob = contrast(rgba(c.surface.knob), rgba(fill)).max(contrast(rgba(c.line.knob_edge), rgba(fill)));
                    assert!(knob >= 3.0, "switch thumb/edge on chosen track dark={dark}: {knob:.2}");
                }
                check("off choice outline", rgba(c.text.faint), rgba(c.surface.sunken), 3.0);
                check("off knob outline or fill", rgba(c.line.knob_edge), rgba(c.surface.knob), 3.0);
                for variant in [VariantLook::of(Emphasis::Outline, Tone::Neutral, local), VariantLook::of(Emphasis::Ghost, Tone::Neutral, local)] {
                    for (fill, ink) in [
                        (variant.fill.rest, variant.text.rest),
                        (variant.fill.hover, variant.text.hover),
                        (variant.fill.pressed, variant.text.pressed),
                    ] {
                        let fill = over(rgba(fill), background);
                        check("actual kit neutral variant text", rgba(ink), fill, 4.5);
                    }
                }
            }
            for fill in [t.accent, t.accent_hover, t.accent_pressed] {
                check("selected mode pill against track", fill, t.selected, 3.0);
            }
            check("disabled split label", t.disabled_text, t.disabled_fill, 3.0);
            for fill in [t.warning, t.error] {
                check("status count ink", on_status_count(fill), fill, 4.5);
            }
        }
    }

    #[test]
    fn vux1_source_selection_and_active_line_preserve_every_syntax_ink() {
        for (dark, mode) in [(false, egui::Theme::Light), (true, egui::Theme::Dark)] {
            let ctx = crate::fonts::test_context();
            ctx.set_theme(mode);
            install(&ctx);
            let style = ctx.style_of(mode);
            let visuals = &style.visuals;
            let p = Palette::from_visuals(visuals);
            let selection = visuals.selection.bg_fill;
            let marker = visuals.selection.stroke.color;
            let active = active_line_color(dark);
            let active_bg = over(active, p.background);
            let selected = over(selection, p.background);
            let selected_active = over(selection, active_bg);
            assert_ne!(selection, rgba(resolved(dark).color.accent.strong));
            assert_eq!(selected, selected_active, "opaque subtle selection prevents accumulated active-line tint");
            for (name, ink) in [
                ("text", p.text),
                ("command", p.command),
                ("environment", p.environment),
                ("comment", p.comment),
                ("math", p.math),
                ("punctuation", p.punctuation),
                ("gutter", p.gutter),
            ] {
                for (state, bg) in [("normal", p.background), ("active", active_bg), ("selection", selected), ("selected active", selected_active)] {
                    let ratio = contrast(ink, bg);
                    assert!(ratio >= 4.5, "{name} {state} dark={dark}: {ratio:.2}");
                }
                // The classic TextEdit paints the active-line wash after its
                // galley. Its existing selected-text convention uses
                // selection.stroke.color, while unselected syntax stays the same.
                let ratio = contrast(over(active, ink), active_bg);
                assert!(ratio >= 4.5, "{name} fallback active dark={dark}: {ratio:.2}");
            }
            for background in [p.background, active_bg, selected, selected_active] {
                assert!(contrast(marker, background) >= 3.0, "selection range marker dark={dark}");
                assert!(contrast(visuals.text_cursor.stroke.color, background) >= 3.0, "caret dark={dark}");
            }
            assert!(contrast(marker, selected) >= 4.5, "classic selection text");
            assert!(contrast(over(active, marker), over(active, selected)) >= 4.5, "classic selected active text");
        }
    }

    #[test]
    fn tokens_meet_contrast_on_every_layer() {
        for dark in [true, false] {
            let visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            let tokens = Tokens::from_visuals(&visuals);
            let mode = if dark { "dark" } else { "light" };
            for (name, background) in
                [("frame", tokens.frame), ("rail", tokens.rail), ("surface", tokens.surface), ("canvas", tokens.canvas), ("raised", tokens.raised)]
            {
                let primary = contrast(tokens.text_primary, background);
                assert!(primary >= 4.5, "primary text on {name} ({mode}): {primary:.2}");
                // Secondary text also serves as egui's weak text (small hints, status), so it needs the
                // full 4.5:1 for small text.
                let secondary = contrast(tokens.text_secondary, background);
                assert!(secondary >= 4.5, "secondary text on {name} ({mode}): {secondary:.2}");
                let control = contrast(tokens.control_border, background);
                assert!(control >= 3.0, "control border on {name} ({mode}): {control:.2}");
            }
            // Separators are decorative but must still show where two regions meet.
            for (name, background) in [("frame", tokens.frame), ("surface", tokens.surface)] {
                let separator = contrast(tokens.separator, background);
                assert!(separator >= 1.15, "separator on {name} ({mode}): {separator:.2}");
            }
            // Each layer is a visible step from the frame it sits in.
            for (name, layer) in [("surface", tokens.surface), ("raised", tokens.raised)] {
                let step = contrast(layer, tokens.frame);
                assert!(step >= 1.1, "{name} against frame ({mode}): {step:.2}");
            }
            // Toasts and popups put status text on the raised layer.
            for (name, color) in [("success", tokens.success), ("warning", tokens.warning), ("error", tokens.error)] {
                let ratio = contrast(color, tokens.raised);
                assert!(ratio >= 4.5, "{name} on raised ({mode}): {ratio:.2}");
            }
            // What the item widgets draw on each state: a selected item uses primary text and the
            // accent bar/icon.
            for (name, background) in [("frame", tokens.frame), ("surface", tokens.surface)] {
                let selected = over(tokens.selected, background);
                let text = contrast(tokens.text_primary, selected);
                assert!(text >= 4.5, "text on selected {name} ({mode}): {text:.2}");
                let accent = contrast(tokens.accent_text, selected);
                assert!(accent >= 3.0, "accent icon and bar on selected {name} ({mode}): {accent:.2}");
                // Text remains readable during hover and press.
                for (state, fill, minimum) in [("hover", tokens.hover, 4.5), ("pressed", tokens.pressed, 4.5)] {
                    let text = contrast(tokens.text_primary, over(fill, background));
                    assert!(text >= minimum, "text on {state} {name} ({mode}): {text:.2}");
                }
                let step = contrast(over(tokens.selected, background), background);
                assert!(step >= 1.1, "selected fill on {name} ({mode}): {step:.2}");
            }
            let on_accent = contrast(tokens.on_accent, tokens.accent);
            assert!(on_accent >= 4.5, "on-accent on accent ({mode}): {on_accent:.2}");
        }
    }
}
