#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    // The window and taskbar icon, drawn from assets/brand/PHOTypeset-AppIcon.svg.
    let mut viewport = egui::ViewportBuilder::default();
    if let Some(icon) = photypeset_ui_egui::window_icon(256) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_app_id("ai.storyteller.photypeset")
            .with_title("PHO Typeset")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("PHO Typeset", options, Box::new(|cc| Ok(Box::new(photypeset_ui_egui::PhoTypesetApp::new(cc)))))
}
