//! Root-window integrated title bar. Start with native decorations; only use
//! client-side controls on supported desktop backends with real viewport facts.
//! OS move/resize commands leave placement, snapping and minimum size to the OS.
//! No title bar interaction has authority to close the app; the shell handles Quit.

use egui::viewport::ResizeDirection;
use egui::{Align, Context, CursorIcon, Id, Layout, PointerButton, Pos2, Rect, Sense, Ui, ViewportCommand, ViewportId, pos2};

use crate::{components, i18n, icons, theme};

#[derive(Clone, Copy, Debug, Default)]
struct Chrome {
    eligible: bool,
    system_title_bar: bool,
    active: bool,
}

fn key() -> Id {
    Id::unique("pho-typeset-root-chrome")
}
fn state(ctx: &Context) -> Option<Chrome> {
    ctx.data(|data| data.get_temp(key()))
}
fn set(ctx: &Context, state: Chrome) {
    ctx.data_mut(|data| data.insert_temp(key(), state));
}

pub(crate) fn configure(ctx: &Context, system_title_bar: bool) {
    // The existing craft-window platform policy conservatively retains native
    // decorations for tiling managers. Native macOS is deliberately untouched.
    let eligible = if cfg!(any(target_os = "linux", target_os = "windows")) {
        use pho_window::policy::{Backend, DesktopKind, Frame, TitleBarPref};
        let decision = pho_window::policy::decide_for(pho_window::Prefix::new("PHO_TYPESET"), Backend::from_env(), TitleBarPref::Integrated);
        matches!(decision.frame, Frame::Integrated(_)) && decision.desktop.kind != DesktopKind::Tiling
    } else {
        false
    };
    set(ctx, Chrome { eligible, system_title_bar, active: false });
}

pub(crate) fn preferred_system(ctx: &Context) -> Option<bool> {
    state(ctx).map(|chrome| chrome.system_title_bar)
}
pub(crate) fn active(ctx: &Context) -> bool {
    ctx.viewport_id() == ViewportId::ROOT && state(ctx).is_some_and(|chrome| chrome.active)
}

/// The default root builder is native. Change it only after the integration
/// reports the actual root's scale and focus/maximized/fullscreen capabilities.
/// Unknown facts or explicit native preference restore decorations.
pub(crate) fn sync(ctx: &Context) {
    if ctx.viewport_id() != ViewportId::ROOT {
        return;
    }
    let Some(mut chrome) = state(ctx) else { return };
    let usable = ctx.input(|i| {
        let v = i.viewport();
        v.native_pixels_per_point.is_some_and(|scale| scale.is_finite() && scale > 0.0)
            && v.maximized.is_some()
            && v.minimized.is_some()
            && v.fullscreen.is_some()
            && v.focused.is_some()
    });
    let desired = chrome.eligible && !chrome.system_title_bar && usable;
    if desired != chrome.active {
        chrome.active = desired;
        set(ctx, chrome);
        ctx.send_viewport_cmd(ViewportCommand::Decorations(!desired));
    }
}

/// Explicit, session-safe native fallback, persisted via the existing ordinary
/// UI preferences (no new state file). Unsupported desktops never offer it.
pub(crate) fn menu_preference(ui: &mut Ui) {
    let Some(mut chrome) = state(ui.ctx()).filter(|chrome| chrome.eligible) else { return };
    components::menu_separator(ui);
    if components::menu_check(ui, &mut chrome.system_title_bar, i18n::t("Use system title bar")) {
        set(ui.ctx(), chrome);
        ui.close();
        ui.ctx().request_repaint();
    }
}

fn can_move(ctx: &Context) -> bool {
    active(ctx) && ctx.input(|i| i.viewport().focused == Some(true) && i.viewport().fullscreen == Some(false))
}
fn maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized == Some(true))
}

/// Right-to-left layout: visual order is Minimize, Maximize/Restore, Close.
/// The regular app icon buttons have keyboard and AccessKit activation, unlike
/// pointer-only caption decorations. Close is a request for guarded Quit.
pub(crate) fn controls(ui: &mut Ui) -> bool {
    if !active(ui.ctx()) {
        return false;
    }
    let close = ui.push_id("window-close", |ui| icons::icon_button(ui, icons::CLOSE, i18n::t("Close window")).clicked()).inner;
    let max = maximized(ui.ctx());
    let (icon, label) = if max { ("copy", i18n::t("Restore window")) } else { ("square", i18n::t("Maximize window")) };
    let not_fullscreen = ui.input(|i| i.viewport().fullscreen == Some(false));
    if ui.push_id("window-maximize", |ui| icons::icon_button_enabled(ui, icon, label, not_fullscreen).clicked()).inner {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max));
    }
    if ui.push_id("window-minimize", |ui| icons::icon_button(ui, icons::MINUS, i18n::t("Minimize window")).clicked()).inner {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    close
}

/// Conservative measured width for a bounded project menu label plus its
/// trailing icon and padding. The full title remains in the project menu.
pub(crate) fn fit_title(ui: &mut Ui, title: &str, room: f32) -> Option<(String, f32)> {
    let mut text: String = title.chars().take(80).collect();
    let cut = text.len() != title.len();
    let font = egui::FontId::proportional(theme::size::UNIT * 4.0);
    let color = theme::tokens(ui).text_primary;
    let reserve = theme::spacing::XL * 2.0;
    let mut elide = cut;
    loop {
        if text.is_empty() {
            return None;
        }
        let label = if elide { format!("{text}…") } else { text.clone() };
        let measured = ui.fonts_mut(|fonts| fonts.layout_no_wrap(label.clone(), font.clone(), color).size().x) + reserve;
        if measured <= room {
            return Some((label, measured));
        }
        text.pop();
        elide = true;
    }
}

/// Restrict the title bar to actual free space between interactive groups.
/// No full-bar overlay; primary pointer drag/double-click only, not keyboard or
/// AccessKit button activation. The WM decides where dragging/snapping lands.
pub(crate) fn drag_blank(ui: &mut Ui, id: &'static str, rect: Rect) {
    if !can_move(ui.ctx()) || egui::Popup::is_any_open(ui.ctx()) || !rect.is_positive() {
        return;
    }
    let rect = rect.intersect(ui.clip_rect());
    if !rect.is_positive() {
        return;
    }
    let response = ui.interact(rect, ui.make_persistent_id(id), Sense::click_and_drag());
    if response.double_clicked_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized(ui.ctx())));
    } else if response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// A minimal chrome strip for alternate full-window screens (History/gallery)
/// that have no editor or Dashboard top menu. The presenter is a separate
/// fullscreen viewport and is never changed here.
pub(crate) fn standalone(ui: &mut Ui, enabled: bool) -> bool {
    if !active(ui.ctx()) {
        return false;
    }
    egui::Panel::top("pho-typeset-auxiliary-chrome")
        .exact_size(theme::size::TOP_BAR)
        .show_separator_line(false)
        .show(ui, |ui| {
            if !enabled {
                ui.disable();
            }
            let bar = ui.max_rect();
            let mut right = bar.right();
            let close = ui
                .with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = controls(ui);
                    right = ui.cursor().right();
                    close
                })
                .inner;
            if enabled {
                drag_blank(ui, "auxiliary-drag", Rect::from_min_max(bar.min, pos2(right, bar.bottom())));
            }
            close
        })
        .inner
}

/// Keep all editor controls out of the outer eight-point logical resize
/// gutter. No hit zone when maximized/fullscreen; all eight regions partition
/// the reserved frame without overlapping one another or the content.
pub(crate) fn content_rect(ctx: &Context, outer: Rect) -> Rect {
    if active(ctx) && !maximized(ctx) && ctx.input(|i| i.viewport().fullscreen == Some(false)) { outer.shrink(gutter(outer)) } else { outer }
}
fn gutter(outer: Rect) -> f32 {
    theme::spacing::SM.min(outer.width().max(0.0) / 3.0).min(outer.height().max(0.0) / 3.0)
}

fn edge_regions(outer: Rect) -> [(ResizeDirection, Rect, CursorIcon); 8] {
    let inner = outer.shrink(gutter(outer));
    let region = |direction, min: Pos2, max: Pos2, cursor| (direction, Rect::from_min_max(min, max), cursor);
    [
        region(ResizeDirection::NorthWest, outer.min, inner.min, CursorIcon::ResizeNwSe),
        region(ResizeDirection::NorthEast, pos2(inner.right(), outer.top()), pos2(outer.right(), inner.top()), CursorIcon::ResizeNeSw),
        region(ResizeDirection::SouthWest, pos2(outer.left(), inner.bottom()), pos2(inner.left(), outer.bottom()), CursorIcon::ResizeNeSw),
        region(ResizeDirection::SouthEast, inner.max, outer.max, CursorIcon::ResizeNwSe),
        region(ResizeDirection::North, pos2(inner.left(), outer.top()), pos2(inner.right(), inner.top()), CursorIcon::ResizeVertical),
        region(ResizeDirection::South, pos2(inner.left(), inner.bottom()), pos2(inner.right(), outer.bottom()), CursorIcon::ResizeVertical),
        region(ResizeDirection::West, pos2(outer.left(), inner.top()), pos2(inner.left(), inner.bottom()), CursorIcon::ResizeHorizontal),
        region(ResizeDirection::East, pos2(inner.right(), inner.top()), pos2(outer.right(), inner.bottom()), CursorIcon::ResizeHorizontal),
    ]
}

pub(crate) fn resize_edges(ui: &mut Ui, outer: Rect) {
    if !can_move(ui.ctx()) || maximized(ui.ctx()) || egui::Popup::is_any_open(ui.ctx()) {
        return;
    }
    for (index, (direction, rect, cursor)) in edge_regions(outer).into_iter().enumerate() {
        // Immediate begin on primary pointer drag, while the button is held;
        // sending BeginResize later on release would fail on Wayland/X11.
        let response = ui.interact(rect, ui.make_persistent_id(("window-resize", index)), Sense::drag()).on_hover_cursor(cursor);
        if response.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

#[cfg(test)]
pub(crate) fn configure_for_test(ctx: &Context, eligible: bool, system_title_bar: bool) {
    set(ctx, Chrome { eligible, system_title_bar, active: false });
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{PhoTypesetApp, Screen};
    use eframe::App as _;

    struct Harness {
        ctx: Context,
        frame: eframe::Frame,
        time: f64,
        size: egui::Vec2,
        scale: f32,
        max: bool,
        facts: bool,
    }
    impl Harness {
        fn new(size: egui::Vec2, scale: f32) -> Self {
            let ctx = crate::fonts::test_context();
            ctx.enable_accesskit();
            ctx.set_theme(egui::ThemePreference::Light);
            crate::theme::install(&ctx);
            crate::i18n::set_language("en");
            configure_for_test(&ctx, true, false);
            Self { ctx, frame: eframe::Frame::_new_kittest(), time: 0.0, size, scale, max: false, facts: true }
        }
        fn step(&mut self, app: &mut PhoTypesetApp, events: Vec<egui::Event>) -> egui::FullOutput {
            self.time += 0.04;
            let rect = Rect::from_min_size(Pos2::ZERO, self.size);
            let mut input = egui::RawInput { screen_rect: Some(rect), time: Some(self.time), events, ..Default::default() };
            if self.facts {
                let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
                viewport.native_pixels_per_point = Some(self.scale);
                viewport.maximized = Some(self.max);
                viewport.minimized = Some(false);
                viewport.fullscreen = Some(false);
                viewport.focused = Some(true);
                viewport.monitor_size = Some(egui::vec2(2560.0, 1440.0));
            }
            crate::fonts::pho_input(&self.ctx);
            let mut output = self.ctx.run_ui(input, |ui| {
                app.logic(ui.ctx(), &mut self.frame);
                app.ui(ui, &mut self.frame);
            });
            output.textures_delta.clear();
            output
        }
        fn settled(&mut self, app: &mut PhoTypesetApp) -> egui::FullOutput {
            self.step(app, vec![]);
            self.step(app, vec![])
        }
    }

    fn project() -> (tempfile::TempDir, PhoTypesetApp) {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("main.tex"),
            r"\documentclass{article}
\begin{document}
Hello
\end{document}
",
        )
        .unwrap();
        let mut app = PhoTypesetApp::empty();
        app.autosave = false;
        assert!(app.open_project(root.path().to_path_buf(), None, false));
        (root, app)
    }
    fn node(output: &egui::FullOutput, label: &str) -> (egui::accesskit::NodeId, Rect) {
        output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find_map(|(id, node)| {
                if node.label() != Some(label) {
                    return None;
                }
                let bounds = node.bounds()?;
                Some((*id, Rect::from_min_max(pos2(bounds.x0 as f32, bounds.y0 as f32), pos2(bounds.x1 as f32, bounds.y1 as f32))))
            })
            .unwrap_or_else(|| panic!("missing AccessKit node with bounds: {label}"))
    }
    fn has_label(output: &egui::FullOutput, label: &str) -> bool {
        output.platform_output.accesskit_update.as_ref().is_some_and(|update| update.nodes.iter().any(|(_, node)| node.label() == Some(label)))
    }
    fn action(target: egui::accesskit::NodeId, action: egui::accesskit::Action) -> egui::Event {
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_node: target,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })
    }
    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
    }
    fn commands(output: &egui::FullOutput) -> &[ViewportCommand] {
        output.viewport_output.get(&ViewportId::ROOT).map_or(&[], |viewport| viewport.commands.as_slice())
    }

    #[test]
    fn titlebar_supported_real_facts_native_preference_and_unknown_fallback() {
        let mut app = PhoTypesetApp::empty();
        let mut h = Harness::new(egui::vec2(900.0, 600.0), 1.0);
        h.facts = false;
        let output = h.settled(&mut app);
        assert!(!active(&h.ctx) && !has_label(&output, "Close window"));
        h.facts = true;
        let output = h.step(&mut app, vec![]);
        assert!(commands(&output).contains(&ViewportCommand::Decorations(false)));
        assert!(active(&h.ctx));
        let output = h.settled(&mut app);
        let layout = node(&output, "Layout").0;
        h.step(&mut app, vec![action(layout, egui::accesskit::Action::Click)]);
        let output = h.step(&mut app, vec![]);
        let fallback = node(&output, "Use system title bar").0;
        h.step(&mut app, vec![action(fallback, egui::accesskit::Action::Click)]);
        let output = h.step(&mut app, vec![]);
        assert!(commands(&output).contains(&ViewportCommand::Decorations(true)));
        assert!(!active(&h.ctx));
        assert_eq!(preferred_system(&h.ctx), Some(true));
        assert!(app.saved_settings.system_title_bar);
        configure_for_test(&h.ctx, false, false);
        let output = h.settled(&mut app);
        assert!(!active(&h.ctx) && !has_label(&output, "Close window"));
        let legacy: crate::settings::UiSettings = serde_json::from_str("{}").unwrap();
        assert!(!legacy.system_title_bar);
    }

    #[test]
    fn titlebar_compact_dpi_themes_caption_bounds_order_and_focus_mode() {
        let (_root, mut app) = project();
        let mut h = Harness::new(egui::vec2(900.0, 600.0), 1.25);
        for (size, scale, theme, lang) in [
            (egui::vec2(900.0, 600.0), 1.25, egui::ThemePreference::Light, "en"),
            (egui::vec2(1024.0, 768.0), 1.5, egui::ThemePreference::Dark, "en"),
            (egui::vec2(900.0, 600.0), 1.5, egui::ThemePreference::Dark, "vi"),
        ] {
            crate::i18n::set_language(lang);
            h.size = size;
            h.scale = scale;
            h.ctx.set_theme(theme);
            crate::theme::install(&h.ctx);
            let output = h.settled(&mut app);
            let layout = node(&output, i18n::t("Layout")).1;
            let history = node(&output, i18n::t("History")).1;
            let minimize = node(&output, i18n::t("Minimize window")).1;
            let maximize = node(&output, i18n::t("Maximize window")).1;
            let close = node(&output, i18n::t("Close window")).1;
            assert!(
                history.right() <= layout.left()
                    && layout.right() <= minimize.left()
                    && minimize.right() <= maximize.left()
                    && maximize.right() <= close.left(),
                "top-bar controls must stay ordered: {history:?} {layout:?} {minimize:?} {maximize:?} {close:?}"
            );
            assert!(
                close.right() <= size.x && close.top() >= 0.0 && close.bottom() < theme::size::TOP_BAR + theme::spacing::SM * 2.0,
                "close bounds {close:?} outside compact viewport {size:?}"
            );
            assert!(node(&output, i18n::t("File")).1.right() < history.left());
        }
        crate::i18n::set_language("en");
        app.focus_mode = true;
        let output = h.settled(&mut app);
        assert!(has_label(&output, "Close window"));
        app.enter_dashboard();
        let output = h.settled(&mut app);
        assert!(has_label(&output, "Close window"));
        app.screen = Screen::Gallery;
        let output = h.settled(&mut app);
        assert!(has_label(&output, "Close window"));
        app.screen = Screen::Editor;
        app.history_view = Some(crate::history_view::HistoryView::new(Vec::new()));
        let output = h.settled(&mut app);
        assert!(has_label(&output, "Close window"));
    }

    #[test]
    fn titlebar_accesskit_window_commands_and_dirty_close_cancel() {
        let (root, mut app) = project();
        let mut h = Harness::new(egui::vec2(900.0, 600.0), 1.0);
        let output = h.settled(&mut app);
        let min = node(&output, "Minimize window").0;
        let max = node(&output, "Maximize window").0;
        let output = h.step(&mut app, vec![action(min, egui::accesskit::Action::Click)]);
        assert!(commands(&output).contains(&ViewportCommand::Minimized(true)));
        // Keyboard Space includes the actual printable text event produced by
        // the integration; activation must not leak it into the source editor.
        let original = app.session.active_document().unwrap().text.clone();
        h.step(&mut app, vec![action(min, egui::accesskit::Action::Focus)]);
        let output = h.step(
            &mut app,
            vec![
                egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE },
                egui::Event::Text(" ".into()),
            ],
        );
        assert!(commands(&output).contains(&ViewportCommand::Minimized(true)), "focused Space minimize must dispatch: {:?}", commands(&output));
        h.step(
            &mut app,
            vec![egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert_eq!(app.session.active_document().unwrap().text, original);
        assert!(!app.session.active_document().unwrap().dirty);
        h.step(&mut app, vec![action(max, egui::accesskit::Action::Focus)]);
        let output = h.step(
            &mut app,
            vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert!(commands(&output).contains(&ViewportCommand::Maximized(true)), "focused keyboard maximize must dispatch: {:?}", commands(&output));
        assert!(!app.session.active_document().unwrap().dirty);
        h.max = true;
        let output = h.settled(&mut app);
        let restore = node(&output, "Restore window").0;
        let output = h.step(&mut app, vec![action(restore, egui::accesskit::Action::Click)]);
        assert!(commands(&output).contains(&ViewportCommand::Maximized(false)));
        h.max = false;
        app.session.execute("file.insert", &serde_json::json!({"offset":0,"text":"% unsaved\n"})).unwrap();
        let before = app.session.active_document().unwrap().text.clone();
        let output = h.settled(&mut app);
        let close = node(&output, "Close window").0;
        let output = h.step(&mut app, vec![action(close, egui::accesskit::Action::Click)]);
        assert!(!commands(&output).contains(&ViewportCommand::Close));
        assert!(app.pending.is_some());
        let output = h.step(&mut app, vec![]);
        let cancel = node(&output, "Cancel").0;
        let output = h.step(&mut app, vec![action(cancel, egui::accesskit::Action::Click)]);
        assert!(!commands(&output).contains(&ViewportCommand::Close));
        h.settled(&mut app);
        assert!(app.pending.is_none() && !app.quit_approved);
        assert_eq!(app.session.active_document().unwrap().text, before);
        assert!(app.session.active_document().unwrap().dirty);
        // Approval is a separate user action; only then may the actual root
        // close command be emitted. The canceled attempt did not approve it.
        let output = h.settled(&mut app);
        let close = node(&output, "Close window").0;
        let output = h.step(&mut app, vec![action(close, egui::accesskit::Action::Click)]);
        assert!(!commands(&output).contains(&ViewportCommand::Close));
        let output = h.step(&mut app, vec![]);
        let discard = node(&output, "Discard").0;
        let output = h.step(&mut app, vec![action(discard, egui::accesskit::Action::Click)]);
        assert!(app.quit_approved);
        assert!(commands(&output).contains(&ViewportCommand::Close));
        assert!(!std::fs::read_to_string(root.path().join("main.tex")).unwrap().starts_with("% unsaved"));
    }

    #[test]
    fn titlebar_actual_resize_edge_corner_and_maximized_guard() {
        let (_root, mut app) = project();
        let mut h = Harness::new(egui::vec2(900.0, 600.0), 1.0);
        h.settled(&mut app);
        let edge = pos2(896.0, 300.0);
        let output = h.step(&mut app, vec![egui::Event::PointerMoved(edge), button(edge, true)]);
        assert!(commands(&output).contains(&ViewportCommand::BeginResize(ResizeDirection::East)), "edge press: {:?}", commands(&output));
        h.step(&mut app, vec![button(edge, false)]);
        let corner = pos2(3.0, 3.0);
        let output = h.step(&mut app, vec![egui::Event::PointerMoved(corner), button(corner, true)]);
        assert!(commands(&output).contains(&ViewportCommand::BeginResize(ResizeDirection::NorthWest)));
        h.step(&mut app, vec![button(corner, false)]);
        h.max = true;
        h.settled(&mut app);
        let output = h.step(&mut app, vec![egui::Event::PointerMoved(edge), button(edge, true)]);
        assert!(!commands(&output).iter().any(|command| matches!(command, ViewportCommand::BeginResize(_))));
        h.step(&mut app, vec![button(edge, false)]);
    }

    #[test]
    fn titlebar_dashboard_blank_double_click_and_drag_not_menu_or_caption() {
        let mut app = PhoTypesetApp::empty();
        app.enter_dashboard();
        let mut h = Harness::new(egui::vec2(900.0, 600.0), 1.0);
        let output = h.settled(&mut app);
        let help = node(&output, "Help").1;
        let minimize = node(&output, "Minimize window").1;
        let blank = pos2((help.right() + minimize.left()) * 0.5, help.center().y);
        assert!(blank.x > help.right() && blank.x < minimize.left());
        h.step(&mut app, vec![egui::Event::PointerMoved(blank), button(blank, true)]);
        h.step(&mut app, vec![button(blank, false)]);
        h.step(&mut app, vec![button(blank, true)]);
        let output = h.step(&mut app, vec![button(blank, false)]);
        assert!(commands(&output).contains(&ViewportCommand::Maximized(true)), "double click blank: {blank:?}, {:?}", commands(&output));
        // Avoid a triple-click; wait beyond the double-click interval.
        h.time += 1.0;
        h.step(&mut app, vec![button(blank, true)]);
        let output = h.step(&mut app, vec![egui::Event::PointerMoved(blank + egui::vec2(24.0, 0.0))]);
        assert!(commands(&output).contains(&ViewportCommand::StartDrag), "blank drag: {:?}", commands(&output));
        h.step(&mut app, vec![button(blank + egui::vec2(24.0, 0.0), false)]);
        let menu = help.center();
        let output = h.step(&mut app, vec![egui::Event::PointerMoved(menu), button(menu, true)]);
        assert!(!commands(&output).contains(&ViewportCommand::StartDrag));
        let output = h.step(&mut app, vec![button(menu, false)]);
        assert!(!commands(&output).iter().any(|command| matches!(command, ViewportCommand::StartDrag | ViewportCommand::Maximized(_))));
    }

    #[test]
    fn titlebar_resize_gutter_regions_disjoint_and_outside_editor() {
        for size in [egui::vec2(900.0, 600.0), egui::vec2(1024.0, 768.0), egui::vec2(1536.0, 864.0)] {
            let outer = Rect::from_min_size(Pos2::ZERO, size);
            let inner = outer.shrink(gutter(outer));
            let edges = edge_regions(outer);
            for (index, (_, region, _)) in edges.iter().enumerate() {
                assert!(region.is_positive() && outer.contains_rect(*region));
                assert!(!region.intersect(inner).is_positive());
                assert!(edges[index + 1..].iter().all(|(_, other, _)| !region.intersect(*other).is_positive()));
            }
            let reserved: f32 = edges.iter().map(|(_, region, _)| region.area()).sum();
            assert!((outer.area() - inner.area() - reserved).abs() < 0.01);
        }
    }
}
