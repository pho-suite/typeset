//! Dashboard VUX-3a: the existing empty-state buttons must paint their full
//! localized text, not merely advertise full accessible labels. No import or
//! native picker activation; the New/Cancel and focus paths use the real shell.

use super::*;

fn button_controls(h: &H) -> (Control, Control) {
    let new = controls(h, Role::Button, i18n::t("New project"));
    assert_eq!(new.len(), 2, "header and empty-state New project are distinct");
    (new[1], one(h, Role::Button, i18n::t("Import project…")))
}

fn full_label_paint<S>(h: &Harness<'_, S>, label: &str, w: Control) -> egui::Rect {
    fn record(shape: &egui::Shape, label: &str, control: egui::Rect, clip: egui::Rect, hits: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Text(text) => {
                let bounds = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                if text.galley.text() == label && control.contains(bounds.center()) {
                    assert!(!text.galley.elided, "galley is still elided for {label}");
                    assert!(control.expand(0.5).contains_rect(bounds) && clip.expand(0.5).contains_rect(bounds));
                    hits.push(bounds);
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    record(shape, label, control, clip, hits);
                }
            }
            _ => {}
        }
    }
    assert!(h.ctx.content_rect().contains_rect(w.rect));
    assert!(w.hit.expand(0.5).contains_rect(w.rect));
    let mut hits = Vec::new();
    for shape in &h.output().shapes {
        record(&shape.shape, label, w.rect, shape.clip_rect, &mut hits);
    }
    assert_eq!(hits.len(), 1, "expected full real paint of {label:?} in {:?}", w.rect);
    hits[0]
}

fn node_identity(h: &H, label: &str, control: Control) -> (egui::accesskit::NodeId, egui::accesskit::TreeId) {
    let matching: Vec<_> = h
        .query_all_by_role_and_label(Role::Button, label)
        .filter(|node| node.rect() == control.at)
        .map(|node| node.accesskit_node().locate())
        .collect();
    assert_eq!(matching.len(), 1, "unique actual CTA identity {label:?}");
    matching[0]
}

fn assert_live_focus(h: &H, label: &str, control: Control) {
    let identity = node_identity(h, label, control);
    assert_eq!(identity.1, egui::accesskit::TreeId::ROOT);
    let node = h.query_all_by_role_and_label(Role::Button, label).find(|node| node.accesskit_node().locate() == identity).unwrap();
    assert!(node.is_focused());
    let id = h.ctx.memory(|m| m.focus_candidates().iter().find(|f| f.id.accesskit_id() == identity.0).map(|f| f.id)).unwrap();
    assert!(pho_ui::runtime::focus::is_focused(&h.ctx, id), "actual Craft focus must match AT");
}

fn key(h: &mut H, key: egui::Key, modifiers: egui::Modifiers) {
    event(h, egui::Event::ModifiersChanged(modifiers));
    for pressed in [true, false] {
        event(h, egui::Event::Key { key, pressed, physical_key: None, repeat: false, modifiers });
    }
    event(h, egui::Event::ModifiersChanged(egui::Modifiers::NONE));
}

#[test]
fn vux3a_dashboard_cta_full_label_paint_and_focus() {
    let matrix = cases(&[(900, 600), (1920, 1080)], &[100, 125, 150]);
    assert_eq!(matrix.len(), 24);
    for c in matrix {
        let (f, mut h) = shell(c, View::Empty, false);
        let (new, import) = button_controls(&h);
        let new_text = full_label_paint(&h, i18n::t("New project"), new);
        let import_text = full_label_paint(&h, i18n::t("Import project…"), import);
        assert!(new.rect.right() <= import.rect.left() && (new.rect.center().y - import.rect.center().y).abs() <= 2.0);
        let search = one(&h, Role::TextInput, i18n::t("Search projects"));
        let header_new = controls(&h, Role::Button, i18n::t("New project"))[0];
        full_label_paint(&h, i18n::t("New project"), header_new);
        assert!(search.rect.width() <= 440.5, "desktop search should not grow the full library width");
        assert!(search.rect.width() >= 160.0 && search.rect.right() < header_new.rect.left());
        assert!((search.rect.center().y - header_new.rect.center().y).abs() <= 2.0);
        assert!(h.ctx.content_rect().contains_rect(search.rect) && h.ctx.content_rect().contains_rect(header_new.rect));
        let center = (search.rect.left() + header_new.rect.right()) * 0.5;
        let button_row_center = (new.rect.left() + import.rect.right()) * 0.5;
        assert!((button_row_center - center).abs() <= 3.0, "expected centered CTA row, {button_row_center} vs {center}");

        // Import is focused via the actual AccessKit request only, not
        // activated; no real file chooser is ever opened by the test.
        let (target_node, target_tree) = node_identity(&h, i18n::t("Import project…"), import);
        event(
            &mut h,
            egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Focus,
                target_node,
                target_tree,
                data: None,
            }),
        );
        assert_live_focus(&h, i18n::t("Import project…"), button_controls(&h).1);
        key(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT);
        assert_live_focus(&h, i18n::t("New project"), button_controls(&h).0);
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        assert_live_focus(&h, i18n::t("Import project…"), button_controls(&h).1);
        key(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT);
        assert_live_focus(&h, i18n::t("New project"), button_controls(&h).0);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(h.state().host_has_dialog(dialogs::NEW_PROJECT));
        tap(&mut h, Role::Button, i18n::t("Cancel"));
        assert!(!h.state().host_has_dialog(dialogs::NEW_PROJECT));
        f.verify(h.state(), View::Empty, false);

        eprintln!(
            "dashboard CTA {} new={:?} import={:?} full_new_text={new_text:?} full_import_text={import_text:?}",
            c.name(),
            new.rect,
            import.rect,
        );
    }
    assert!(i18n::set_language("en"));
}

/// Exercise a deliberately constrained shell below the native minimum as
/// well as the real compact desktop size, using the same live search and
/// header action throughout. No hidden library mutation may result.
#[test]
fn vux3a_dashboard_header_search_resize_keeps_live_route() {
    for c in cases(&[(900, 600)], &[100]) {
        let (f, mut h) = shell(c, View::Empty, false);
        let search_label = i18n::t("Search projects");
        let new_label = i18n::t("New project");
        tap(&mut h, Role::TextInput, search_label);
        event(&mut h, egui::Event::Text("synthetic-query".into()));
        let check = |h: &H, inline: bool| {
            let search = one(h, Role::TextInput, search_label);
            let new = one(h, Role::Button, new_label);
            full_label_paint(h, new_label, new);
            assert_eq!(h.get_by_role_and_label(Role::TextInput, search_label).accesskit_node().value().as_deref(), Some("synthetic-query"));
            assert!(h.ctx.content_rect().contains_rect(search.rect));
            if inline {
                assert!(search.rect.right() < new.rect.left() && (search.rect.center().y - new.rect.center().y).abs() < 2.0);
            } else {
                assert!(search.rect.bottom() <= new.rect.top());
            }
        };
        check(&h, true);
        h.set_size(vec2(480.0, 600.0));
        settle(&mut h);
        check(&h, false);
        h.set_size(vec2(900.0, 600.0));
        settle(&mut h);
        check(&h, true);
        tap(&mut h, Role::Button, new_label);
        assert!(h.state().host_has_dialog(dialogs::NEW_PROJECT));
        tap(&mut h, Role::Button, i18n::t("Cancel"));
        assert!(!h.state().host_has_dialog(dialogs::NEW_PROJECT));
        f.verify(h.state(), View::Empty, false);
    }
    assert!(i18n::set_language("en"));
}

/// A deliberately narrow component canvas, not a native application size.
/// When each action fits by itself but the row cannot, keep both unelided
/// and vertically ordered; resizing back must restore the inline layout.
#[test]
fn vux3a_dashboard_cta_constrained_component_stack_and_return() {
    fn frames(h: &mut Harness<'_, f32>) {
        for _ in 0..5 {
            crate::fonts::pho_input(&h.ctx);
            h.step();
        }
    }
    fn control(h: &Harness<'_, f32>, label: &str) -> Control {
        let node = h.get_by_role_and_label(Role::Button, label);
        let (id, tree) = node.accesskit_node().locate();
        assert_eq!(tree, egui::accesskit::TreeId::ROOT);
        assert!(!node.accesskit_node().is_disabled());
        let widget_id = h.ctx.memory(|m| m.focus_candidates().iter().find(|f| f.id.accesskit_id() == id).map(|f| f.id)).unwrap();
        let w = h.ctx.widget_rect_last_pass(widget_id).unwrap();
        assert!(w.enabled && w.sense.interactive());
        Control { at: node.rect(), rect: w.rect, hit: w.interact_rect }
    }
    for language in ["en", "vi"] {
        assert!(i18n::set_language(language));
        let wide = 420.0;
        let height = 350.0;
        let new_label = i18n::t("New project");
        let import_label = i18n::t("Import project…");
        let mut h =
            Harness::builder().with_context(crate::snapshots::context()).with_size(vec2(wide, height)).with_theme(egui::Theme::Light).build_ui_state(
                move |ui, room: &mut f32| {
                    *room = ui.available_width();
                    let action = crate::components::empty_state_with(
                        ui,
                        crate::icons::FOLDER,
                        "Fixture",
                        "Synthetic",
                        &[(new_label, crate::components::Kind::Primary), (import_label, crate::components::Kind::Secondary)],
                    );
                    assert!(action.is_none(), "resize must never activate a CTA");
                },
                0.0,
            );
        frames(&mut h);
        let check = |h: &Harness<'_, f32>| {
            let first = control(h, new_label);
            let second = control(h, import_label);
            full_label_paint(h, new_label, first);
            full_label_paint(h, import_label, second);
            (first.rect, second.rect)
        };
        let (a, b) = check(&h);
        assert!(a.right() <= b.left() && (a.center().y - b.center().y).abs() <= 2.0);
        let row = b.right() - a.left();
        let individual = a.width().max(b.width());
        let margin = wide - *h.state();
        h.set_size(vec2((row + individual) * 0.5 + margin, height));
        frames(&mut h);
        assert!(*h.state() > individual && *h.state() < row);
        let (a, b) = check(&h);
        assert!(a.bottom() <= b.top() && (a.center().x - b.center().x).abs() <= 2.0);
        h.set_size(vec2(wide, height));
        frames(&mut h);
        let (a, b) = check(&h);
        assert!(a.right() <= b.left() && (a.center().y - b.center().y).abs() <= 2.0);
    }
    assert!(i18n::set_language("en"));
}
