//! VUX-0b3b — observe the current PDF Find strip before any VUX-2c change.
//! Reuses VUX-0a's private real PDF/default LineEditor/full app fixture.
//! Geometry failures are baseline observations, not a passing layout claim:
//! after a fix a separate gate should require all intended controls to be
//! reachable. Only verified targets receive pointer input.

use super::*;

fn frames(h: &mut Harness<'_, PhoTypesetApp>) {
    for _ in 0..4 {
        step(h);
    }
}

fn rect_value(rect: egui::Rect) -> Value {
    json!([rect.left(), rect.top(), rect.right(), rect.bottom()])
}

struct Probe {
    record: Value,
    hit: bool,
    focused: bool,
}

fn control(h: &Harness<'_, PhoTypesetApp>, role: egui::Role, label: &'static str) -> Probe {
    let Some(node) = h.query_by_role_and_label(role, i18n::t(label)) else {
        return Probe { record: json!({"present": false}), hit: false, focused: false };
    };
    let rect = node.rect();
    let (node_id, tree) = node.accesskit_node().locate();
    let id = h.ctx.memory(|memory| memory.focus_candidates().iter().find(|c| c.id.accesskit_id() == node_id).map(|c| c.id));
    let widget = id.and_then(|id| h.ctx.widget_rect_last_pass(id));
    // AT bounds alone can describe an offscreen/clipped control. Require the
    // real last-pass interaction rect and actual window bounds for pointer input.
    let viewport = h.ctx.viewport_rect();
    let hit = tree == egui::accesskit::TreeId::ROOT
        && !node.accesskit_node().is_disabled()
        && widget.as_ref().is_some_and(|w| {
            w.enabled
                && w.sense.interactive()
                && w.rect.is_positive()
                && w.interact_rect.is_positive()
                && w.rect.is_finite()
                && w.interact_rect.is_finite()
                && viewport.contains_rect(w.rect)
                && w.interact_rect.expand(0.5).contains_rect(w.rect)
                && w.interact_rect.contains(rect.center())
                && rect.is_positive()
                && viewport.contains_rect(rect)
        });
    let focused = tree == egui::accesskit::TreeId::ROOT && node.is_focused() && id.is_some_and(|id| h.ctx.memory(|memory| memory.has_focus(id)));
    let record = json!({
        "present": true, "enabled": !node.accesskit_node().is_disabled(), "focus": focused,
        "accesskit_focus": node.is_focused(), "root_tree": tree == egui::accesskit::TreeId::ROOT,
        "bounds": rect_value(rect), "value": node.accesskit_node().value(),
        "widget_bounds": widget.as_ref().map(|w| rect_value(w.rect)),
        "actual_hit_bounds": widget.as_ref().map(|w| rect_value(w.interact_rect)),
        "fully_hit_testable": hit
    });
    Probe { record, hit, focused }
}

fn field(h: &Harness<'_, PhoTypesetApp>) -> Probe {
    control(h, egui::Role::TextInput, "Find in PDF")
}

fn count(h: &Harness<'_, PhoTypesetApp>, label: &str) -> Value {
    // A count is a noninteractive label: record its visible bounds rather
    // than invent a hit region or demand a nonexistent focus candidate.
    h.query_by_label(label).map_or(Value::Null, |node| {
        let rect = node.rect();
        json!({"label": label, "bounds": rect_value(rect),
            "inside_viewport": rect.is_positive() && h.ctx.viewport_rect().contains_rect(rect)})
    })
}

fn open_find(h: &mut Harness<'_, PhoTypesetApp>) {
    let edit = i18n::t("Edit");
    h.query_by_role_and_label(egui::Role::Button, edit)
        .or_else(|| h.query_by_role_and_label(egui::Role::MenuItem, edit))
        .expect("real Edit menu opener")
        .click();
    frames(h);
    assert!(egui::Popup::is_any_open(&h.ctx));
    h.get_by_role_and_label(egui::Role::MenuItem, i18n::t("Search")).click_accesskit();
    frames(h);
    let find = h.get_by_role_and_label(egui::Role::MenuItem, i18n::t("Find in PDF…"));
    assert!(!find.accesskit_node().is_disabled());
    find.click_accesskit();
    frames(h);
    assert!(!egui::Popup::is_any_open(&h.ctx));
    assert!(h.state().right_tab == RightTab::Preview);
}

fn click_if_hit(h: &mut Harness<'_, PhoTypesetApp>, role: egui::Role, label: &'static str) -> bool {
    if !control(h, role, label).hit {
        return false;
    }
    h.get_by_role_and_label(role, i18n::t(label)).click();
    frames(h);
    true
}

fn escape_if_focused(h: &mut Harness<'_, PhoTypesetApp>) -> Option<bool> {
    if !field(h).focused {
        click_if_hit(h, egui::Role::TextInput, "Find in PDF");
    }
    if !field(h).focused {
        return None;
    }
    h.key_press(egui::Key::Escape);
    frames(h);
    Some(
        h.query_by_role_and_label(egui::Role::TextInput, i18n::t("Find in PDF")).is_none()
            && h.query_by_role_and_label(egui::Role::Button, i18n::t("Close PDF search")).is_none(),
    )
}

#[test]
fn vux0b3b_compact_pdf_find_actual_hit_observations() {
    // One theme suffices for this geometry-only investigation; no raster
    // or native/window-manager conclusion. 2 widths × 2 locales × 3 scales.
    let matrix = cases(&COMPACT, &[100, 125, 150]).into_iter().filter(|case| case.theme == egui::Theme::Light).collect::<Vec<_>>();
    assert_eq!(matrix.len(), 12);
    for case in matrix {
        let fixture = Fixture::new();
        let mut h = harness(case, &fixture, false);
        settled(&mut h, case);
        let revision = h.state().session.revision();
        let generation = h.state().pdf.display_generation();
        let accepted = h.state().current_pdf_key().unwrap();
        open_find(&mut h);
        let initial = field(&h);
        if !initial.focused {
            click_if_hit(&mut h, egui::Role::TextInput, "Find in PDF");
        }
        let focus = field(&h);
        // The genuine one-page marker "PHOTypesetSample" has two P/p glyphs;
        // searching one letter avoids synthetic inter-glyph spacing.
        // Only type into the verified focused PDF search field, never source.
        if focus.focused {
            h.event(egui::Event::Text("p".to_owned()));
            frames(&mut h);
        }
        let queried = field(&h);
        let previous = control(&h, egui::Role::Button, "Previous search match");
        let next = control(&h, egui::Role::Button, "Next search match");
        let close = control(&h, egui::Role::Button, "Close PDF search");
        let first_count = count(&h, "1/2");
        let next_clicked = !first_count.is_null() && click_if_hit(&mut h, egui::Role::Button, "Next search match");
        let next_count = if next_clicked { count(&h, "2/2") } else { Value::Null };
        let previous_clicked = !next_count.is_null() && click_if_hit(&mut h, egui::Role::Button, "Previous search match");
        let previous_count = if previous_clicked { count(&h, "1/2") } else { Value::Null };
        let close_clicked = click_if_hit(&mut h, egui::Role::Button, "Close PDF search");
        let closed_by_pointer = close_clicked.then(|| {
            h.query_by_role_and_label(egui::Role::TextInput, i18n::t("Find in PDF")).is_none()
                && h.query_by_role_and_label(egui::Role::Button, i18n::t("Close PDF search")).is_none()
        });
        if closed_by_pointer == Some(true) {
            open_find(&mut h);
        }
        let escaped = escape_if_focused(&mut h);
        // These invariants, unlike the geometry observations, must hold
        // regardless of whether the current toolbar can fit all controls.
        let app = h.state();
        let doc = app.session.active_document().unwrap();
        assert_eq!(doc.relative, "main.tex");
        assert_eq!(doc.text.as_bytes(), fixture.before[0].1.as_slice());
        assert!(!doc.dirty && app.session.revision() == revision && app.session.documents().len() == 1);
        assert!(app.line_editor.is_some() && !app.editor_mode.is_visual());
        assert!(!app.build_trusted && !app.autosave && !app.build_on_save && !app.session.status().is_running());
        assert!(app.pending.is_none() && app.dialogs.open_dialogs().is_empty());
        assert!(app.pdf_load_notice.is_none() && app.pending_pdf_load.is_none());
        assert_eq!(app.pdf_freshness, PdfFreshness::Unverified);
        assert_eq!(app.pdf.display_generation(), generation);
        assert_eq!(app.pdf.page_count(), 1);
        assert_eq!(app.current_pdf_key(), Some(accepted));
        for (name, bytes) in &fixture.before {
            assert_eq!(fs::read(fixture.project.join(name)).unwrap(), *bytes, "{name} changed");
        }
        let mut result = case.metadata();
        result["initial_field"] = initial.record;
        result["verified_focus_before_text"] = json!(focus.focused);
        result["query_field"] = queried.record;
        result["count_after_query"] = first_count;
        result["previous"] = previous.record;
        result["next"] = next.record;
        result["close"] = close.record;
        result["pointer_next_attempted"] = json!(next_clicked);
        result["count_after_next"] = next_count;
        result["pointer_previous_attempted"] = json!(previous_clicked);
        result["count_after_previous"] = previous_count;
        result["pointer_close_result"] = json!(closed_by_pointer);
        result["escape_result"] = json!(escaped);
        result["same_generation_unchanged_buffer_source_config_pdf"] = json!(true);
        eprintln!("VUX0b3b FIND OBSERVATION {result}");
    }
    assert!(i18n::set_language("en"));
}

#[path = "vux2c_pdf_find_qa.rs"]
mod fixed_find;
