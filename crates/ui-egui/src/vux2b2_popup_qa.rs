//! VUX-2b2: the two owned editor popups only. Reuse the VUX-2b1 real
//! workspace/partition/hit/source assertions, but additionally require
//! measured popup extent and functional focus restoration after Escape.

use super::*;

fn opener_id(h: &Harness<'_, PhoTypesetApp>, kind: PopupKind) -> egui::Id {
    let (node, tree) = h.get_by_role_and_label(egui::Role::Button, kind.trigger()).accesskit_node().locate();
    assert_eq!(tree, TreeId::ROOT);
    h.ctx
        .memory(|memory| memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == node).map(|candidate| candidate.id))
        .expect("owned popup trigger has a live registered focus ID")
}

fn live_focus(h: &Harness<'_, PhoTypesetApp>, role: egui::Role, label: &str) -> bool {
    let node = h.get_by_role_and_label(role, label);
    let (target, tree) = node.accesskit_node().locate();
    assert_eq!(tree, TreeId::ROOT);
    let id =
        h.ctx.memory(|memory| memory.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == target).map(|candidate| candidate.id));
    node.is_focused()
        && id.is_some_and(|id| {
            if role == egui::Role::MenuItem { h.ctx.memory(|memory| memory.has_focus(id)) } else { pho_ui::runtime::focus::is_focused(&h.ctx, id) }
        })
}

fn rect_from_meta(data: &Value) -> egui::Rect {
    let coords = data["widget_bounds"].as_array().or_else(|| data["bounds"].as_array()).expect("actual/control bounds");
    let xy = |index: usize| coords[index].as_f64().unwrap() as f32;
    egui::Rect::from_min_max(pos2(xy(0), xy(1)), pos2(xy(2), xy(3)))
}

fn popup_extent(h: &Harness<'_, PhoTypesetApp>, case: Case, kind: PopupKind, typst: bool, direct: &DirectInventory, opener: egui::Id) -> egui::Rect {
    // Existing exact duplicate-free direct/overflow complement, actual hit
    // clipping, row-major wrapping, disabled Typst Citation and no missing
    // menu actions remain the first test, not only a tiny background rect.
    let record = popup_record(h, case, kind, typst, direct);
    let trigger = h.ctx.read_response(opener).expect("actual opener response");
    let popup = egui::Popup::default_response_id(&trigger);
    assert!(egui::Popup::is_id_open(&h.ctx, popup));
    let area = h.ctx.read_response(popup).expect("actual popup Area response").rect;
    positive_in_viewport(area, case, "owned popup area");
    // Broad upper bounds independent of the implementation's formula:
    // EN/VI heading text fits in 200 content points; all nine existing
    // compact icons + their real gaps fit well below the old ~600.
    let cap = if kind == PopupKind::Heading {
        240.0
    } else if direct.groups.lists {
        270.0
    } else {
        330.0
    };
    assert!((200.0..=cap).contains(&area.width()), "{}: {kind:?} menu width {:?}, cap {cap}", case.name(), area);
    let style = h.ctx.global_style();
    let text_width = |text: &str, style_name: egui::TextStyle| {
        let font = style_name.resolve(&style);
        h.ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER).size().x)
    };
    for (key, row) in record.as_object().unwrap() {
        if key == "trigger" || direct.controls.contains_key(key.as_str()) {
            continue;
        }
        let rect = rect_from_meta(row);
        assert!(area.expand(0.5).contains_rect(rect), "{}: {key} escapes popup {rect:?} vs {area:?}", case.name());
        if row["role"] == "MenuItem" {
            // Existing mark+two insets and separately painted shortcut:
            // check the real row still has room for the translated label
            // and keys, without pretending AccessKit bounds reveal paint.
            let label = row["label"].as_str().unwrap();
            let shortcut = match key.as_str() {
                "overflow_bold" => Some(components::chord("B")),
                "overflow_italic" => Some(components::chord("I")),
                _ => None,
            };
            let body = text_width(label, egui::TextStyle::Body);
            let keys = shortcut.as_deref().map_or(0.0, |key| text_width(key, egui::TextStyle::Small) + theme::spacing::SM);
            let required = body + 14.0 + 3.0 * theme::spacing::SM + keys;
            assert!(rect.width() + 0.5 >= required, "{}: label/shortcut {label:?} width {} < {required}", case.name(), rect.width());
        }
    }
    if kind == PopupKind::More && !direct.groups.heading {
        let header = h.get_by_label(i18n::t("Section heading level")).rect();
        assert!(header.is_positive() && area.expand(0.5).contains_rect(header));
    }
    area
}

fn escape_to_opener(h: &mut Harness<'_, PhoTypesetApp>, case: Case, kind: PopupKind, direct: &DirectInventory, opener: egui::Id) {
    let (role, label) = kind.tail(direct.groups);
    h.get_by_role_and_label(role, label).focus();
    frames(h);
    assert!(live_focus(h, role, label), "{}: actual tail focus {label:?}", case.name());
    assert!(cancel_popup(h, case, kind, direct), "{}: Escape did not return accessible focus to {kind:?}", case.name());
    assert_eq!(opener_id(h, kind), opener);
    assert!(live_focus(h, egui::Role::Button, kind.trigger()), "{}: Escape did not restore live Craft opener focus", case.name());
}

#[test]
fn vux2b2_owned_popup_width_and_escape_focus_reopen() {
    let mut matrix = Vec::new();
    for language in ["en", "vi"] {
        for (state, width, height, percent) in [
            (ToolbarState::LatexNarrowMore, 900, 600, 100),
            (ToolbarState::LatexNarrowMore, 900, 600, 150),
            (ToolbarState::TypstNarrowMore, 1024, 768, 125),
            // The full-width toolbar now fits every insertion at 1920.
            // Use the same intermediate split verified by VUX-0b2 so
            // More and Heading both remain genuine owned popup openers.
            (ToolbarState::LatexWideMore, 1366, 768, 100),
        ] {
            matrix.push((state, Case { width, height, percent, language, theme: egui::Theme::Light }));
        }
    }
    assert_eq!(matrix.len(), 8);
    for (state, case) in matrix {
        let fixture = toolbar_fixture(state);
        let mut h = harness(case, &fixture, false);
        let before = prepare_toolbar(&mut h, state, case);
        let active = h.state().session.active_document().unwrap().relative.clone();
        let direct = DirectInventory::observe(&h, case);
        assert!(direct.controls.contains_key("more"), "{}: actual split must overflow into More", case.name());
        if state == ToolbarState::LatexWideMore {
            assert!(direct.groups.heading, "{}: intermediate split must also retain direct Heading", case.name());
        }
        let kinds = if direct.groups.heading { &[PopupKind::More, PopupKind::Heading][..] } else { &[PopupKind::More][..] };
        for &kind in kinds {
            let opener = opener_id(&h, kind);
            // Real AT open, actual tail hover/focus, then Escape returns
            // the same opener. Enter without refocusing must reopen.
            open_popup(&mut h, kind, false);
            let first = popup_extent(&h, case, kind, state.typst(), &direct, opener);
            hover_tail(&mut h, case, kind, direct.groups);
            escape_to_opener(&mut h, case, kind, &direct, opener);
            unchanged(&h, &fixture, &before, &active);
            key(&mut h, egui::Key::Enter);
            assert!(egui::Popup::is_any_open(&h.ctx), "restored opener did not reopen on Enter");
            let second = popup_extent(&h, case, kind, state.typst(), &direct, opener);
            assert!((first.width() - second.width()).abs() <= 1.0, "reopening revived a stale popup width");
            escape_to_opener(&mut h, case, kind, &direct, opener);
            unchanged(&h, &fixture, &before, &active);

            // Real physical opener click, not an AT or internal state toggle.
            control_geometry(&h, case, egui::Role::Button, kind.trigger(), true, true);
            h.get_by_role_and_label(egui::Role::Button, kind.trigger()).click();
            frames(&mut h);
            assert!(egui::Popup::is_any_open(&h.ctx), "pointer opener did not open");
            popup_extent(&h, case, kind, state.typst(), &direct, opener);
            hover_tail(&mut h, case, kind, direct.groups);
            escape_to_opener(&mut h, case, kind, &direct, opener);
            key(&mut h, egui::Key::Enter);
            popup_extent(&h, case, kind, state.typst(), &direct, opener);
            escape_to_opener(&mut h, case, kind, &direct, opener);
            unchanged(&h, &fixture, &before, &active);
            if kind == PopupKind::More && case.language == "en" && case.width == 900 && case.percent == 100 {
                // Closing by an actual pointer click on the current Code
                // mode, outside the popup, is not an Escape cancellation.
                // A selected Code radio is harmless even if it receives the
                // click; focus must not be returned to the old opener.
                open_popup(&mut h, kind, false);
                let area = popup_extent(&h, case, kind, state.typst(), &direct, opener);
                let (role, label) = kind.tail(direct.groups);
                h.get_by_role_and_label(role, label).focus();
                frames(&mut h);
                assert!(live_focus(&h, role, label));
                let code = h.get_by_role_and_label(egui::Role::RadioButton, i18n::t("Code")).rect();
                assert!(!area.contains(code.center()), "pointer target must be outside the actual popup");
                h.get_by_role_and_label(egui::Role::RadioButton, i18n::t("Code")).click();
                frames(&mut h);
                assert!(!egui::Popup::is_any_open(&h.ctx), "outside pointer click did not dismiss More");
                assert_eq!(opener_id(&h, kind), opener);
                assert!(!h.get_by_role_and_label(egui::Role::Button, kind.trigger()).is_focused());
                assert!(!pho_ui::runtime::focus::is_focused(&h.ctx, opener), "outside pointer close stole focus");
                assert!(!h.state().editor_mode.is_visual());
                unchanged(&h, &fixture, &before, &active);
            }
            eprintln!("VUX2b2 POPUP PASS {} {:?} width={}", case.name(), kind, first.width());
        }
    }
    assert!(i18n::set_language("en"));
}
