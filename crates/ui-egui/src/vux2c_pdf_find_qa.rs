//! VUX-2c PDF Find: strict end-to-end checks of the observations recorded
//! by VUX-0b3b. All input goes through the existing workspace menu/bar.
//! No compiler, native desktop, source mutation, golden or user data.

use super::*;

fn live_field_focus(h: &Harness<'_, PhoTypesetApp>) -> bool {
    let node = h.get_by_role_and_label(egui::Role::TextInput, i18n::t("Find in PDF"));
    let (node_id, tree) = node.accesskit_node().locate();
    assert_eq!(tree, egui::accesskit::TreeId::ROOT);
    // Craft text fields have a focused text part under their component
    // ID. Compare the registered live focus owner, not the egui root ID
    // alone and not the previously observed AT focus flag alone.
    let id = h.ctx.memory(|mem| mem.focus_candidates().iter().find(|candidate| candidate.id.accesskit_id() == node_id).map(|candidate| candidate.id));
    node.is_focused() && id.is_some_and(|id| pho_ui::runtime::focus::is_focused(&h.ctx, id))
}

fn expect_count(h: &Harness<'_, PhoTypesetApp>, label: &str) -> egui::Rect {
    let observed = count(h, label);
    assert_eq!(observed["inside_viewport"], json!(true), "missing/offscreen count {label}: {observed}");
    h.get_by_label(label).rect()
}

fn expect_hit(h: &Harness<'_, PhoTypesetApp>, role: egui::Role, label: &'static str) -> egui::Rect {
    let observed = control(h, role, label);
    assert!(observed.hit, "clipped Find control {label}: {}", observed.record);
    h.get_by_role_and_label(role, i18n::t(label)).rect()
}

fn enter_query(h: &mut Harness<'_, PhoTypesetApp>) {
    expect_hit(h, egui::Role::TextInput, "Find in PDF");
    assert!(live_field_focus(h), "the actual Edit→Find route must focus the live PDF text field");
    h.event(egui::Event::Text("p".to_owned()));
    frames(h);
    assert_eq!(h.get_by_role_and_label(egui::Role::TextInput, i18n::t("Find in PDF")).accesskit_node().value().as_deref(), Some("p"));
}

fn assert_closed(h: &Harness<'_, PhoTypesetApp>) {
    assert!(h.query_by_role_and_label(egui::Role::TextInput, i18n::t("Find in PDF")).is_none());
    for label in ["Previous search match", "Next search match", "Close PDF search"] {
        assert!(h.query_by_role_and_label(egui::Role::Button, i18n::t(label)).is_none());
    }
}

fn assert_geometry(h: &Harness<'_, PhoTypesetApp>, match_label: &str) {
    let field = expect_hit(h, egui::Role::TextInput, "Find in PDF");
    let count = expect_count(h, match_label);
    let prev = expect_hit(h, egui::Role::Button, "Previous search match");
    let next = expect_hit(h, egui::Role::Button, "Next search match");
    let close = expect_hit(h, egui::Role::Button, "Close PDF search");
    let compile = h.get_by_role_and_label(egui::Role::Button, i18n::t("Recompile")).rect();
    let options = h.get_by_role_and_label(egui::Role::Button, i18n::t("Compile options")).rect();
    assert!(field.top() >= options.bottom() - 0.5 && field.top() >= compile.bottom() - 0.5, "Find is not a separate toolbar row");
    assert!(field.left() >= compile.left() - 0.5, "Find escaped the PDF pane");
    for (a, b) in [(field, count), (count, prev), (prev, next), (next, close)] {
        assert!(a.right() <= b.left() + 0.5 && (a.center().y - b.center().y).abs() <= 3.0, "Find controls overlap/misalign {a:?} {b:?}");
    }
}

fn unchanged(
    h: &mut Harness<'_, PhoTypesetApp>,
    fixture: &Fixture,
    case: Case,
    revision: u64,
    generation: u64,
    accepted: &crate::editor::PdfCacheKey,
) {
    settled(h, case);
    fixture.assert_unchanged(h.state(), revision);
    assert_eq!(h.state().session.documents().len(), 1);
    assert_eq!(h.state().pdf.display_generation(), generation);
    assert_eq!(h.state().current_pdf_key().as_ref(), Some(accepted));
    assert!(h.state().pending.is_none() && h.state().dialogs.open_dialogs().is_empty());
    assert!(h.state().pdf.annotations().is_empty());
}

#[test]
fn vux2c_pdf_find_full_shell_compact_hit_focus_and_navigation() {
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
        expect_hit(&h, egui::Role::Button, "Close PDF search");
        enter_query(&mut h);
        assert_geometry(&h, "1/2");
        assert!(live_field_focus(&h));
        h.key_press(egui::Key::Enter);
        frames(&mut h);
        expect_count(&h, "2/2");
        h.key_press_modifiers(egui::Modifiers { shift: true, ..Default::default() }, egui::Key::Enter);
        frames(&mut h);
        expect_count(&h, "1/2");
        assert!(click_if_hit(&mut h, egui::Role::Button, "Next search match"));
        expect_count(&h, "2/2");
        assert!(click_if_hit(&mut h, egui::Role::Button, "Previous search match"));
        expect_count(&h, "1/2");
        assert!(click_if_hit(&mut h, egui::Role::Button, "Close PDF search"));
        assert_closed(&h);
        unchanged(&mut h, &fixture, case, revision, generation, &accepted);

        open_find(&mut h);
        assert_eq!(h.get_by_role_and_label(egui::Role::TextInput, i18n::t("Find in PDF")).accesskit_node().value().as_deref(), Some(""));
        enter_query(&mut h);
        expect_count(&h, "1/2");
        assert!(live_field_focus(&h));
        h.key_press(egui::Key::Escape);
        frames(&mut h);
        assert_closed(&h);
        unchanged(&mut h, &fixture, case, revision, generation, &accepted);
        eprintln!("VUX2c FIND PASS {}", case.name());
    }
    assert!(i18n::set_language("en"));
}

#[test]
fn vux2c_pdf_find_retired_accesskit_targets_do_not_act_on_reopened_new_pdf() {
    let case = Case { width: 900, height: 600, percent: 100, language: "en", theme: egui::Theme::Light };
    let mut fixture = Fixture::new();
    let mut h = harness(case, &fixture, false);
    settled(&mut h, case);
    let revision = h.state().session.revision();
    let old_generation = h.state().pdf.display_generation();
    let old_key = h.state().current_pdf_key().unwrap();
    open_find(&mut h);
    enter_query(&mut h);
    assert_geometry(&h, "1/2");
    let old_next = h.get_by_role_and_label(egui::Role::Button, "Next search match").accesskit_node().locate();
    let old_close = h.get_by_role_and_label(egui::Role::Button, "Close PDF search").accesskit_node().locate();

    // A real new deterministic synthetic PDF (same path, different bytes).
    // Adoption must retire the old search and old accessible targets.
    let replacement = super::super::super::synthetic_text_preview_pdf("NewPreviewPaperTwo");
    let fingerprint = crate::editor::pdf_content_fingerprint(&replacement);
    let saved = fixture.before.iter_mut().find(|(name, _)| name == "main.pdf").unwrap();
    assert_ne!(saved.1.len(), replacement.len());
    fs::write(fixture.project.join("main.pdf"), &replacement).unwrap();
    saved.1 = replacement;
    h.state_mut().load_pdf();
    let deadline = Instant::now() + Duration::from_secs(12);
    for _ in 0..600 {
        step(&mut h);
        let app = h.state();
        if app.pdf.display_generation() != old_generation
            && app.pending_pdf_load.is_none()
            && app.loaded_pdf_fingerprint.as_deref() == Some(fingerprint.as_str())
            && app.pdf.reading_texture_ready_for_test()
        {
            break;
        }
        assert!(Instant::now() < deadline, "new checked PDF did not settle");
        std::thread::sleep(Duration::from_millis(20));
    }
    settled(&mut h, case);
    let generation = h.state().pdf.display_generation();
    let new_key = h.state().current_pdf_key().unwrap();
    assert_ne!(old_generation, generation);
    assert_ne!(old_key, new_key);
    assert_eq!(h.state().loaded_pdf_fingerprint.as_deref(), Some(fingerprint.as_str()));
    assert_closed(&h);

    open_find(&mut h);
    enter_query(&mut h);
    // NewPreviewPaperTwo has three P/p glyphs, so a stale Next would
    // advance the visible counter, and stale Close would hide the new row.
    assert_geometry(&h, "1/3");
    let next = h.get_by_role_and_label(egui::Role::Button, "Next search match").accesskit_node().locate();
    let close = h.get_by_role_and_label(egui::Role::Button, "Close PDF search").accesskit_node().locate();
    for old in [old_next, old_close] {
        assert_ne!(old, next);
        assert_ne!(old, close);
        h.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: old.0,
            target_tree: old.1,
            data: None,
        }));
        frames(&mut h);
        assert_geometry(&h, "1/3");
    }
    assert!(click_if_hit(&mut h, egui::Role::Button, "Next search match"));
    expect_count(&h, "2/3");
    assert!(click_if_hit(&mut h, egui::Role::Button, "Close PDF search"));
    assert_closed(&h);
    unchanged(&mut h, &fixture, case, revision, generation, &new_key);
}
