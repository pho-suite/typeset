//! Semantic icons for the UI: pinned Fluent Regular SVGs registered as a craft-ui app icon set.
//!
//! The constants are icon names, not font glyphs. Buttons and rows show them through `craft-ui`;
//! there is no icon font to install.

use egui::Ui;
use pho_behavior::IconId;
use pho_ui::buttons::{ButtonOutput, IconButton};
use pho_ui::contract::{Props as _, Show as _};
use pho_ui::style::GlyphRole;

// Files and documents.
pub const FILE: &str = "fluent_document";
pub const FOLDER: &str = "fluent_folder";
pub const FOLDER_OPEN: &str = "fluent_folder_open";
pub const FILE_TEX: &str = "fluent_document_code";
pub const FILE_TYP: &str = "fluent_document_text";
pub const FILE_BIB: &str = "fluent_book_database";
pub const FILE_IMAGE: &str = "fluent_image";
pub const TEMPLATE: &str = "fluent_document_multiple";

// Actions and navigation.
pub const BUILD: &str = "fluent_play";
/// Stop the running compilation, not a window/tab dismissal.
pub const STOP: &str = "fluent_stop";
/// The build log and its problems: a document with a list, distinct from Templates.
pub const LOG: &str = "fluent_document_bullet_list";
pub const HISTORY: &str = "fluent_history";
pub const LAYOUT: &str = "fluent_split_vertical";
pub const EXPORT: &str = "fluent_arrow_download";
pub const UPLOAD: &str = "fluent_arrow_upload";
pub const SEARCH: &str = "fluent_search";
/// Local review comments, distinct from bibliography and search.
pub const REVIEW: &str = "fluent_comment";
pub const SETTINGS: &str = "fluent_settings";
pub const HELP: &str = "fluent_question_circle";
pub const PLUS: &str = "fluent_add";
/// Standard minus sign for zoom out and platform minimize.
pub const MINUS: &str = "fluent_subtract";
pub const CHEVRON_LEFT: &str = "fluent_chevron_left";
pub const CHEVRON_RIGHT: &str = "fluent_chevron_right";
pub const CHEVRON_UP: &str = "fluent_chevron_up";
pub const CHEVRON_DOWN: &str = "fluent_chevron_down";
pub const CLOSE: &str = "fluent_dismiss";
pub const TRASH: &str = "fluent_delete";
pub const REFRESH: &str = "fluent_arrow_clockwise";
pub const BOOK: &str = "fluent_book_open_text";
pub const ARCHIVE: &str = "fluent_archive";
pub const TAG: &str = "fluent_tag";
pub const SYNC_TO_PDF: &str = "fluent_arrow_right";
pub const SYNC_TO_CODE: &str = "fluent_arrow_left";

// Editor formatting.
pub const CODE: &str = "fluent_code";
pub const BOLD: &str = "fluent_text_bold";
pub const ITALIC: &str = "fluent_text_italic";
pub const MATH: &str = "fluent_math_formula";
pub const CITE: &str = "fluent_text_quote";
pub const LINK: &str = "fluent_link";
pub const MORE: &str = "fluent_more_horizontal";
pub const UNDO: &str = "fluent_arrow_undo";
pub const REDO: &str = "fluent_arrow_redo";
pub const CONTRAST: &str = "fluent_circle_half_fill";
pub const LIST: &str = "fluent_text_bullet_list";
pub const LIST_NUMBERED: &str = "fluent_text_number_list_ltr";
pub const TABLE: &str = "fluent_table";
pub const FONT_SYMBOL: &str = "fluent_omega";
pub const CROSS_REFERENCE: &str = "fluent_bookmark";
/// Dashboard Favorites: star, distinct from Cross-reference bookmark.
pub const FAVORITE: &str = "fluent_star";

// Status.
pub const CHECK: &str = "fluent_checkmark";
pub const ERROR: &str = "fluent_error_circle";
pub const INFO: &str = "fluent_info";

/// Official pinned Microsoft Fluent UI System Icons (Regular 24, MIT; see manifest and attribution).
static FLUENT: pho_ui::primitives::AppIcons = pho_ui::primitives::AppIcons::new(
    "fluent-regular",
    None,
    &[
        (FILE, include_bytes!("../icons/fluent/ic_fluent_document_24_regular.svg")),
        (FILE_TEX, include_bytes!("../icons/fluent/ic_fluent_document_code_24_regular.svg")),
        (FILE_TYP, include_bytes!("../icons/fluent/ic_fluent_document_text_24_regular.svg")),
        (FILE_BIB, include_bytes!("../icons/fluent/ic_fluent_book_database_24_regular.svg")),
        (FILE_IMAGE, include_bytes!("../icons/fluent/ic_fluent_image_24_regular.svg")),
        (FOLDER, include_bytes!("../icons/fluent/ic_fluent_folder_24_regular.svg")),
        (FOLDER_OPEN, include_bytes!("../icons/fluent/ic_fluent_folder_open_24_regular.svg")),
        (TEMPLATE, include_bytes!("../icons/fluent/ic_fluent_document_multiple_24_regular.svg")),
        (BUILD, include_bytes!("../icons/fluent/ic_fluent_play_24_regular.svg")),
        (STOP, include_bytes!("../icons/fluent/ic_fluent_stop_24_regular.svg")),
        (LOG, include_bytes!("../icons/fluent/ic_fluent_document_bullet_list_24_regular.svg")),
        (HISTORY, include_bytes!("../icons/fluent/ic_fluent_history_24_regular.svg")),
        (LAYOUT, include_bytes!("../icons/fluent/ic_fluent_split_vertical_24_regular.svg")),
        (EXPORT, include_bytes!("../icons/fluent/ic_fluent_arrow_download_24_regular.svg")),
        (UPLOAD, include_bytes!("../icons/fluent/ic_fluent_arrow_upload_24_regular.svg")),
        (SEARCH, include_bytes!("../icons/fluent/ic_fluent_search_24_regular.svg")),
        (REVIEW, include_bytes!("../icons/fluent/ic_fluent_comment_24_regular.svg")),
        (SETTINGS, include_bytes!("../icons/fluent/ic_fluent_settings_24_regular.svg")),
        (HELP, include_bytes!("../icons/fluent/ic_fluent_question_circle_24_regular.svg")),
        (PLUS, include_bytes!("../icons/fluent/ic_fluent_add_24_regular.svg")),
        (MINUS, include_bytes!("../icons/fluent/ic_fluent_subtract_24_regular.svg")),
        (CHEVRON_LEFT, include_bytes!("../icons/fluent/ic_fluent_chevron_left_24_regular.svg")),
        (CHEVRON_RIGHT, include_bytes!("../icons/fluent/ic_fluent_chevron_right_24_regular.svg")),
        (CHEVRON_UP, include_bytes!("../icons/fluent/ic_fluent_chevron_up_24_regular.svg")),
        (CHEVRON_DOWN, include_bytes!("../icons/fluent/ic_fluent_chevron_down_24_regular.svg")),
        (CLOSE, include_bytes!("../icons/fluent/ic_fluent_dismiss_24_regular.svg")),
        (TRASH, include_bytes!("../icons/fluent/ic_fluent_delete_24_regular.svg")),
        (REFRESH, include_bytes!("../icons/fluent/ic_fluent_arrow_clockwise_24_regular.svg")),
        (BOOK, include_bytes!("../icons/fluent/ic_fluent_book_open_text_24_regular.svg")),
        (ARCHIVE, include_bytes!("../icons/fluent/ic_fluent_archive_24_regular.svg")),
        (TAG, include_bytes!("../icons/fluent/ic_fluent_tag_24_regular.svg")),
        (SYNC_TO_PDF, include_bytes!("../icons/fluent/ic_fluent_arrow_right_24_regular.svg")),
        (SYNC_TO_CODE, include_bytes!("../icons/fluent/ic_fluent_arrow_left_24_regular.svg")),
        (CODE, include_bytes!("../icons/fluent/ic_fluent_code_24_regular.svg")),
        (BOLD, include_bytes!("../icons/fluent/ic_fluent_text_bold_24_regular.svg")),
        (ITALIC, include_bytes!("../icons/fluent/ic_fluent_text_italic_24_regular.svg")),
        (MATH, include_bytes!("../icons/fluent/ic_fluent_math_formula_24_regular.svg")),
        (CITE, include_bytes!("../icons/fluent/ic_fluent_text_quote_24_regular.svg")),
        (LINK, include_bytes!("../icons/fluent/ic_fluent_link_24_regular.svg")),
        (MORE, include_bytes!("../icons/fluent/ic_fluent_more_horizontal_24_regular.svg")),
        (UNDO, include_bytes!("../icons/fluent/ic_fluent_arrow_undo_24_regular.svg")),
        (REDO, include_bytes!("../icons/fluent/ic_fluent_arrow_redo_24_regular.svg")),
        (CONTRAST, include_bytes!("../icons/fluent/ic_fluent_circle_half_fill_24_regular.svg")),
        (LIST, include_bytes!("../icons/fluent/ic_fluent_text_bullet_list_24_regular.svg")),
        (LIST_NUMBERED, include_bytes!("../icons/fluent/ic_fluent_text_number_list_ltr_24_regular.svg")),
        (TABLE, include_bytes!("../icons/fluent/ic_fluent_table_24_regular.svg")),
        (FONT_SYMBOL, include_bytes!("../icons/fluent/ic_fluent_omega_24_regular.svg")),
        (CROSS_REFERENCE, include_bytes!("../icons/fluent/ic_fluent_bookmark_24_regular.svg")),
        (FAVORITE, include_bytes!("../icons/fluent/ic_fluent_star_24_regular.svg")),
        (CHECK, include_bytes!("../icons/fluent/ic_fluent_checkmark_24_regular.svg")),
        (ERROR, include_bytes!("../icons/fluent/ic_fluent_error_circle_24_regular.svg")),
        (INFO, include_bytes!("../icons/fluent/ic_fluent_info_24_regular.svg")),
    ],
);

/// Registers the Fluent set; call once at startup, before the first frame.
pub fn install() {
    pho_ui::primitives::register_app_icons(&FLUENT);
}

/// Fluent's SVG viewBox includes its original optical padding. For app tools use Craft's
/// Tool glyph side inside the existing control-height hit target, not a stretched SVG.
pub(crate) fn tool_icon_face(icon: &'static str) -> IconButton<'static> {
    IconButton::new(IconId::new(icon)).glyphs(GlyphRole::Tool)
}

/// Native-style caption marks keep the smaller control glyph size, including built-in
/// Maximize/Restore marks. The accessible command/enablement is unchanged.
pub(crate) fn caption_icon_button(ui: &mut Ui, icon: &'static str, label: &str, enabled: bool) -> ButtonOutput {
    IconButton::new(IconId::new(icon)).label(label.to_owned()).tooltip(label.to_owned()).enabled(enabled).show(ui)
}

/// A 24x24 icon-only button with a tooltip and an AccessKit label.
///
/// `label` is the accessible name and the tooltip text; it must describe the action, not the icon.
pub fn icon_button(ui: &mut Ui, icon: &'static str, label: &str) -> ButtonOutput {
    tool_icon_face(icon).label(label.to_owned()).tooltip(label.to_owned()).show(ui)
}

/// Measure the same icon-only control used by the editor toolbar.
pub(crate) fn toolbar_icon_width(ui: &Ui) -> f32 {
    tool_icon_face(MORE).measure_in(ui, pho_behavior::Proposal::Ideal).x
}

/// An editor-toolbar action retains its own identity when neighbouring actions overflow.
pub(crate) fn toolbar_icon_button(ui: &mut Ui, id: egui::Id, icon: &'static str, label: &str, enabled: bool) -> ButtonOutput {
    tool_icon_face(icon).label(label.to_owned()).tooltip(label.to_owned()).enabled(enabled).id(id).show(ui)
}

/// An icon button that stays lit while `on` (Invert colours): the kit's on look, the same size
/// as every other icon button.
pub fn icon_toggle(ui: &mut Ui, icon: &'static str, label: &str, on: bool) -> ButtonOutput {
    tool_icon_face(icon).label(label.to_owned()).tooltip(label.to_owned()).selected(on).show(ui)
}

/// [`icon_button`] with an enabled state.
pub fn icon_button_enabled(ui: &mut Ui, icon: &'static str, label: &str, enabled: bool) -> ButtonOutput {
    tool_icon_face(icon).label(label.to_owned()).tooltip(label.to_owned()).enabled(enabled).show(ui)
}

/// The PHO Typeset logo as shipped (`assets/brand/pho-typeset.svg`): the app icon for the window
/// and taskbar, and the mark in the title bar, dashboard header and About dialog.
pub const APP_ICON_SVG: &[u8] = include_bytes!("../../../assets/brand/pho-typeset.svg");

/// Rasterises [`APP_ICON_SVG`] at `size` px into straight RGBA. `None` when the SVG cannot be drawn.
fn render_logo(size: u32) -> Option<Vec<u8>> {
    use pho_svg::tree::{self, usvg};
    let options = usvg::Options::default();
    let parsed = tree::parse(APP_ICON_SVG, &tree::Limits::default(), &options).ok()?;
    let scale = size as f32 / parsed.size().width().max(parsed.size().height());
    let budget = u64::from(size) * u64::from(size) * 4 * 8;
    let pixmap = tree::draw::render(&parsed, usvg::Transform::from_scale(scale, scale), size, size, 0, budget).ok()?;
    Some(pixmap.take_demultiplied())
}

/// Paints the logo into a square of side `rect.height()` centred on `rect`. The textured mark is
/// rasterised once per UI context from [`APP_ICON_SVG`], keeping the supplied colours and staying
/// sharp at the control sizes it is shown at.
pub fn paint_mark(painter: &egui::Painter, rect: egui::Rect) {
    use egui::{ColorImage, TextureHandle, TextureOptions, pos2, vec2};
    let side = rect.width().min(rect.height());
    let square = egui::Rect::from_min_size(pos2(rect.left(), rect.center().y - side / 2.0), vec2(side, side));
    let ctx = painter.ctx();
    let key = egui::Id::unique("pho-typeset-brand-mark");
    let handle = match ctx.data(|data| data.get_temp::<TextureHandle>(key)) {
        Some(handle) => handle,
        None => {
            const TEXTURE_SIZE: u32 = 192;
            let Some(rgba) = render_logo(TEXTURE_SIZE) else { return };
            let image = ColorImage::from_rgba_unmultiplied([TEXTURE_SIZE as usize, TEXTURE_SIZE as usize], &rgba);
            let handle = ctx.load_texture("pho-typeset-brand-mark", image, TextureOptions::LINEAR);
            ctx.data_mut(|data| data.insert_temp(key, handle.clone()));
            handle
        }
    };
    painter.image(handle.id(), square, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
}

/// The app icon for the window and taskbar, rasterised from [`APP_ICON_SVG`] at `size` px.
/// `None` when the file cannot be drawn (the window then keeps the platform's default).
pub fn window_icon(size: u32) -> Option<egui::IconData> {
    Some(egui::IconData { rgba: render_logo(size)?, width: size, height: size })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &[&str] = &[
        FILE,
        FILE_TEX,
        FILE_TYP,
        FILE_BIB,
        FILE_IMAGE,
        FOLDER,
        FOLDER_OPEN,
        TEMPLATE,
        BUILD,
        STOP,
        LOG,
        HISTORY,
        LAYOUT,
        EXPORT,
        UPLOAD,
        SEARCH,
        REVIEW,
        SETTINGS,
        HELP,
        PLUS,
        MINUS,
        CHEVRON_LEFT,
        CHEVRON_RIGHT,
        CHEVRON_UP,
        CHEVRON_DOWN,
        CLOSE,
        TRASH,
        REFRESH,
        BOOK,
        ARCHIVE,
        TAG,
        SYNC_TO_PDF,
        SYNC_TO_CODE,
        CODE,
        BOLD,
        ITALIC,
        MATH,
        CITE,
        LINK,
        MORE,
        UNDO,
        REDO,
        CONTRAST,
        LIST,
        LIST_NUMBERED,
        TABLE,
        FONT_SYMBOL,
        CROSS_REFERENCE,
        FAVORITE,
        CHECK,
        ERROR,
        INFO,
    ];

    #[test]
    fn every_icon_exists_in_the_pho_ui_set() {
        use std::collections::HashSet;
        install();
        let names: HashSet<_> = ALL.iter().copied().collect();
        assert_eq!(names.len(), ALL.len(), "different semantic roles may not reuse a glyph name");
        assert_eq!(names.len(), FLUENT.icons.len());
        let bytes: HashSet<_> = FLUENT.icons.iter().map(|(_, svg)| *svg).collect();
        assert_eq!(bytes.len(), names.len(), "different semantic roles may not reuse identical SVG bytes");
        for name in ALL {
            assert!(pho_ui::primitives::has_icon(&IconId::new(name)), "{name} is not a craft-ui icon");
        }
        for (name, _) in FLUENT.icons {
            assert!(names.contains(name));
        }
    }

    #[test]
    fn fluent_tool_glyph_keeps_the_existing_hit_size() {
        for appearance in [egui::Theme::Light, egui::Theme::Dark] {
            let ctx = crate::snapshots::context();
            ctx.set_theme(appearance);
            crate::fonts::pho_input(&ctx);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for icon in [SEARCH, MORE, CLOSE, BOLD, CITE] {
                    let original = IconButton::new(IconId::new(icon)).measure_in(ui, pho_behavior::Proposal::Ideal);
                    let tool = tool_icon_face(icon).measure_in(ui, pho_behavior::Proposal::Ideal);
                    assert_eq!(original, tool, "glyph role may not grow the control: {icon}");
                    assert!(tool.x >= 24.0 && tool.y >= 24.0, "minimum hit target: {icon}");
                }
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn every_fluent_svg_rasterizes_at_actual_control_sizes() {
        use pho_svg::tree::{self, usvg};
        for (name, svg) in FLUENT.icons {
            let options = usvg::Options::default();
            let parsed = tree::parse(svg, &tree::Limits::default(), &options).unwrap_or_else(|_| panic!("invalid icon {name}"));
            assert_eq!((parsed.size().width(), parsed.size().height()), (24.0, 24.0), "{name}");
            for size in [14_u32, 16, 20, 24] {
                let scale = size as f32 / 24.0;
                let budget = u64::from(size) * u64::from(size) * 4 * 8;
                let pixmap = tree::draw::render(&parsed, usvg::Transform::from_scale(scale, scale), size, size, 0, budget)
                    .unwrap_or_else(|_| panic!("cannot rasterize {name} at {size}"));
                let rgba = pixmap.take_demultiplied();
                assert_eq!(rgba.len(), size as usize * size as usize * 4);
                assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0), "empty icon {name} at {size}");
                assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0), "opaque background on {name} at {size}");
            }
        }
    }

    #[test]
    fn window_icon_draws_the_logo() {
        let icon = window_icon(64).expect("the app icon SVG draws");
        assert_eq!((icon.width, icon.height, icon.rgba.len()), (64, 64, 64 * 64 * 4));
        let pixel = |x: usize, y: usize| &icon.rgba[(y * 64 + x) * 4..][..4];
        // The logo has no tile: its corners stay transparent and its bowl/tool cover the centre.
        assert_eq!(pixel(0, 0)[3], 0);
        let opaque = icon.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        assert!(opaque > 600, "logo pixels: {opaque}");
        // The bowl is filled across its middle; the centre between tool and bowl is open.
        assert!(pixel(29, 45)[3] > 0, "the bowl is drawn");
    }

    #[test]
    fn icons_are_non_empty() {
        assert!(ALL.iter().all(|icon| !icon.is_empty()));
    }
}
