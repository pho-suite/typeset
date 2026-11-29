#![forbid(unsafe_code)]

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("ai.storyteller.photypeset")
            .with_title("PHO Typeset")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("PHO Typeset", options, Box::new(|cc| Ok(Box::new(photypeset_ui_egui::PhoTypesetApp::new(cc)))))
}
