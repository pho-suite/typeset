//! Semantic icons for the UI: Material Symbols registered as a craft-ui app icon set.
//!
//! The constants are icon names, not font glyphs. Buttons and rows show them through `craft-ui`;
//! there is no icon font to install.

use egui::Ui;
use pho_behavior::IconId;
use pho_ui::buttons::{ButtonOutput, IconButton};
use pho_ui::contract::{Props as _, Show as _};

// Files and documents.
pub const FILE: &str = "ms_description";
pub const FOLDER: &str = "ms_folder";
pub const FOLDER_OPEN: &str = "ms_folder_open";
pub const FILE_TEX: &str = "ms_description";
pub const FILE_TYP: &str = "ms_description";
pub const FILE_BIB: &str = "ms_menu_book";
pub const FILE_IMAGE: &str = "ms_image";
pub const TEMPLATE: &str = "ms_article";

// Actions and navigation.
pub const BUILD: &str = "ms_play_arrow";
/// The build log and its problems: a page of lines, as on Overleaf's logs button.
pub const LOG: &str = "ms_article";
pub const HISTORY: &str = "ms_history";
pub const LAYOUT: &str = "ms_space_dashboard";
pub const EXPORT: &str = "ms_download";
pub const UPLOAD: &str = "ms_upload";
pub const SEARCH: &str = "ms_search";
/// The existing craft-ui note/chat glyph; no new icon assets.
pub const REVIEW: &str = "note";
pub const AI_AGENT: &str = "ms_smart_toy";
pub const AI_PREVIEW: &str = "ms_arrow_upward";
pub const SETTINGS: &str = "ms_settings";
pub const HELP: &str = "ms_help";
pub const PLUS: &str = "ms_add";
/// Zoom out: the horizontal bar of `add`.
pub const MINUS: &str = "ms_remove";
pub const CHEVRON_LEFT: &str = "ms_chevron_left";
pub const CHEVRON_RIGHT: &str = "ms_chevron_right";
pub const CHEVRON_UP: &str = "ms_expand_less";
pub const CHEVRON_DOWN: &str = "ms_expand_more";
pub const CLOSE: &str = "ms_close";
pub const TRASH: &str = "ms_delete";
pub const REFRESH: &str = "ms_refresh";
pub const BOOK: &str = "ms_menu_book";
pub const ARCHIVE: &str = "ms_inventory_2";
pub const TAG: &str = "ms_label";
pub const SYNC_TO_PDF: &str = "ms_arrow_forward";
pub const SYNC_TO_CODE: &str = "ms_arrow_back";

// Editor formatting.
pub const CODE: &str = "ms_code";
pub const BOLD: &str = "ms_format_bold";
pub const ITALIC: &str = "ms_format_italic";
pub const MATH: &str = "ms_functions";
pub const CITE: &str = "ms_menu_book";
pub const LINK: &str = "ms_link";
pub const MORE: &str = "ms_more_horiz";
pub const UNDO: &str = "ms_undo";
pub const REDO: &str = "ms_redo";
pub const CONTRAST: &str = "ms_contrast";
pub const LIST: &str = "ms_format_list_bulleted";
pub const LIST_NUMBERED: &str = "ms_format_list_numbered";
pub const TABLE: &str = "ms_table_chart";
pub const FONT_SYMBOL: &str = "ms_special_character";
pub const CROSS_REFERENCE: &str = "ms_bookmark";
/// Dashboard Favorites: the same bookmark glyph, named for its meaning here.
pub const FAVORITE: &str = "ms_bookmark";

// Status.
pub const CHECK: &str = "ms_check";
pub const ERROR: &str = "ms_error";
pub const INFO: &str = "ms_info";

/// Google Material Symbols (Outlined, weight 400, 24 px; Apache-2.0, see ATTRIBUTION.md), the
/// icon family Overleaf uses, registered beside the craft-ui catalog under an `ms_` prefix so
/// their names never clash with it.
static MATERIAL: pho_ui::primitives::AppIcons = pho_ui::primitives::AppIcons::new(
    "material-symbols",
    None,
    &[
        ("ms_add", include_bytes!("../icons/material/add.svg")),
        ("ms_arrow_back", include_bytes!("../icons/material/arrow_back.svg")),
        ("ms_arrow_forward", include_bytes!("../icons/material/arrow_forward.svg")),
        ("ms_arrow_upward", include_bytes!("../icons/material/arrow_upward.svg")),
        ("ms_article", include_bytes!("../icons/material/article.svg")),
        ("ms_bookmark", include_bytes!("../icons/material/bookmark.svg")),
        ("ms_check", include_bytes!("../icons/material/check.svg")),
        ("ms_chevron_left", include_bytes!("../icons/material/chevron_left.svg")),
        ("ms_chevron_right", include_bytes!("../icons/material/chevron_right.svg")),
        ("ms_close", include_bytes!("../icons/material/close.svg")),
        ("ms_code", include_bytes!("../icons/material/code.svg")),
        ("ms_contrast", include_bytes!("../icons/material/contrast.svg")),
        ("ms_delete", include_bytes!("../icons/material/delete.svg")),
        ("ms_description", include_bytes!("../icons/material/description.svg")),
        ("ms_download", include_bytes!("../icons/material/download.svg")),
        ("ms_error", include_bytes!("../icons/material/error.svg")),
        ("ms_expand_less", include_bytes!("../icons/material/expand_less.svg")),
        ("ms_expand_more", include_bytes!("../icons/material/expand_more.svg")),
        ("ms_folder", include_bytes!("../icons/material/folder.svg")),
        ("ms_folder_open", include_bytes!("../icons/material/folder_open.svg")),
        ("ms_format_bold", include_bytes!("../icons/material/format_bold.svg")),
        ("ms_format_italic", include_bytes!("../icons/material/format_italic.svg")),
        ("ms_format_list_bulleted", include_bytes!("../icons/material/format_list_bulleted.svg")),
        ("ms_format_list_numbered", include_bytes!("../icons/material/format_list_numbered.svg")),
        ("ms_functions", include_bytes!("../icons/material/functions.svg")),
        ("ms_grid_view", include_bytes!("../icons/material/grid_view.svg")),
        ("ms_help", include_bytes!("../icons/material/help.svg")),
        ("ms_history", include_bytes!("../icons/material/history.svg")),
        ("ms_image", include_bytes!("../icons/material/image.svg")),
        ("ms_info", include_bytes!("../icons/material/info.svg")),
        ("ms_inventory_2", include_bytes!("../icons/material/inventory_2.svg")),
        ("ms_label", include_bytes!("../icons/material/label.svg")),
        ("ms_link", include_bytes!("../icons/material/link.svg")),
        ("ms_menu_book", include_bytes!("../icons/material/menu_book.svg")),
        ("ms_more_horiz", include_bytes!("../icons/material/more_horiz.svg")),
        ("ms_play_arrow", include_bytes!("../icons/material/play_arrow.svg")),
        ("ms_redo", include_bytes!("../icons/material/redo.svg")),
        ("ms_refresh", include_bytes!("../icons/material/refresh.svg")),
        ("ms_remove", include_bytes!("../icons/material/remove.svg")),
        ("ms_search", include_bytes!("../icons/material/search.svg")),
        ("ms_settings", include_bytes!("../icons/material/settings.svg")),
        ("ms_smart_toy", include_bytes!("../icons/material/smart_toy.svg")),
        ("ms_space_dashboard", include_bytes!("../icons/material/space_dashboard.svg")),
        ("ms_special_character", include_bytes!("../icons/material/special_character.svg")),
        ("ms_table_chart", include_bytes!("../icons/material/table_chart.svg")),
        ("ms_undo", include_bytes!("../icons/material/undo.svg")),
        ("ms_upload", include_bytes!("../icons/material/upload.svg")),
    ],
);

/// Registers the Material Symbols set; call once at startup, before the first frame.
pub fn install() {
    pho_ui::primitives::register_app_icons(&MATERIAL);
}

/// A 24x24 icon-only button with a tooltip and an AccessKit label.
///
/// `label` is the accessible name and the tooltip text; it must describe the action, not the icon.
pub fn icon_button(ui: &mut Ui, icon: &'static str, label: &str) -> ButtonOutput {
    IconButton::new(IconId::new(icon)).label(label.to_owned()).tooltip(label.to_owned()).show(ui)
}

/// Measure the same icon-only control used by the editor toolbar.
pub(crate) fn toolbar_icon_width(ui: &Ui) -> f32 {
    IconButton::new(IconId::new(MORE)).measure_in(ui, pho_behavior::Proposal::Ideal).x
}

/// An editor-toolbar action retains its own identity when neighbouring actions overflow.
pub(crate) fn toolbar_icon_button(ui: &mut Ui, id: egui::Id, icon: &'static str, label: &str, enabled: bool) -> ButtonOutput {
    IconButton::new(IconId::new(icon)).label(label.to_owned()).tooltip(label.to_owned()).enabled(enabled).id(id).show(ui)
}

/// An icon button that stays lit while `on` (Invert colours): the kit's on look, the same size
/// as every other icon button.
pub fn icon_toggle(ui: &mut Ui, icon: &'static str, label: &str, on: bool) -> ButtonOutput {
    IconButton::new(IconId::new(icon)).label(label.to_owned()).tooltip(label.to_owned()).selected(on).show(ui)
}

/// [`icon_button`] with an enabled state.
pub fn icon_button_enabled(ui: &mut Ui, icon: &'static str, label: &str, enabled: bool) -> ButtonOutput {
    IconButton::new(IconId::new(icon)).label(label.to_owned()).tooltip(label.to_owned()).enabled(enabled).show(ui)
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
        LOG,
        FOLDER,
        FOLDER_OPEN,
        FILE_TEX,
        FILE_TYP,
        FILE_BIB,
        FILE_IMAGE,
        BUILD,
        HISTORY,
        LAYOUT,
        EXPORT,
        SEARCH,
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
        TEMPLATE,
        AI_AGENT,
        AI_PREVIEW,
        SYNC_TO_PDF,
        SYNC_TO_CODE,
        UPLOAD,
        LINK,
        MORE,
        UNDO,
        REDO,
        CONTRAST,
        CODE,
        BOLD,
        ITALIC,
        MATH,
        CITE,
        LIST,
        LIST_NUMBERED,
        TABLE,
        FONT_SYMBOL,
        CROSS_REFERENCE,
        CHECK,
        ERROR,
        INFO,
    ];

    #[test]
    fn every_icon_exists_in_the_pho_ui_set() {
        install();
        for name in ALL {
            assert!(pho_ui::primitives::has_icon(&IconId::new(name)), "{name} is not a craft-ui icon");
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
