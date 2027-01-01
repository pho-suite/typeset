//! A5 actual hosted dialog input and preview-hold integration with synthetic source.
//! No provider, credentials, real compiler, asset decoder or file import is invoked.
use super::*;
use egui::accesskit::{Action, ActionRequest, NodeId, TreeId, TreeUpdate};

fn view() -> NonZeroU64 {
    crate::ai_flow::new_preview_view().unwrap_or_else(|| panic!("fixture view exhausted"))
}

fn result_fixture(proposal: &str) -> AgentSession {
    AgentSession {
        chat_turn: None,
        feedback_scope: None,
        prompt: "Synthetic".into(),
        files: vec![],
        stage: AgentStage::Result {
            summary: "Review two edits".into(),
            proposal: Some(proposal.into()),
            result_view: view(),
            apply_view: view(),
            error: None,
            edits: vec![
                AgentEditRow {
                    id: 0,
                    file: "main.tex".into(),
                    old: "A".into(),
                    new: "B".into(),
                    reason: "first".into(),
                    diff: "-A\n+B".into(),
                    selected: true,
                },
                AgentEditRow {
                    id: 1,
                    file: "other.tex".into(),
                    old: "C".into(),
                    new: "D".into(),
                    reason: "second".into(),
                    diff: "-C\n+D".into(),
                    selected: true,
                },
            ],
        },
    }
}

fn applied_fixture(token: &str) -> AgentSession {
    let mut session = result_fixture("unused");
    session.stage = AgentStage::Applied { files: vec!["main.tex".into()], count: 1, undo: token.into(), undo_view: view() };
    session
}

fn action(id: NodeId, action: Action) -> Vec<egui::Event> {
    vec![egui::Event::AccessKitActionRequest(ActionRequest { action, target_node: id, target_tree: TreeId::ROOT, data: None })]
}

fn node(tree: &TreeUpdate, role: egui::Role, label: &str) -> (NodeId, egui::Pos2) {
    let (id, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == role && node.label() == Some(label) && !node.is_disabled())
        .unwrap_or_else(|| panic!("missing enabled {label}: {:?}", tree.nodes.iter().filter_map(|(_, node)| node.label()).collect::<Vec<_>>()));
    let b = node.bounds().unwrap_or_else(|| panic!("missing bounds for {label}"));
    (*id, egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
}

#[derive(Debug, PartialEq, Eq)]
enum FakeResult {
    Apply(String, Vec<usize>),
    Undo(String),
}

fn host_frame(ctx: &egui::Context, host: &mut pho_ui::dialog::DialogHost, events: Vec<egui::Event>) -> (TreeUpdate, Vec<FakeResult>) {
    use dialogs::{AgentAction, AppDialogResult};
    crate::fonts::pho_input(ctx);
    // egui computes repeat from its previous real key-down state, overriding
    // the supplied RawInput flag. Craft routes/withdraws held-over events before
    // the host pass; observe the normalized raw receipt and its absence from
    // the mutable events in the same actual pass.
    let expected_repeat = events.iter().any(|event| matches!(event, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: true, .. }));
    let mut observed_repeat = false;
    let mut output = ctx.run_ui(
        egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1200., 800.))), ..Default::default() },
        |ui| {
            if expected_repeat {
                let (raw_repeat, remaining_press) = ui.input(|input| {
                    let raw_repeat = input
                        .raw
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: true, .. }));
                    let remaining_press =
                        input.events.iter().any(|event| matches!(event, egui::Event::Key { key: egui::Key::Enter, pressed: true, .. }));
                    (raw_repeat, remaining_press)
                });
                if raw_repeat {
                    assert!(!remaining_press, "Craft must withdraw the held Enter before the dialog host");
                    observed_repeat = true;
                }
            }
            host.run(ui);
        },
    );
    assert!(!expected_repeat || observed_repeat, "fixture must supply a genuine normalized held Enter");
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update.unwrap_or_else(|| panic!("missing real AT tree"));
    let mut seen = Vec::new();
    while let Some((result, _)) = host.take_keyed::<dialogs::AppDialog>() {
        match result {
            pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Apply { session, ids })) => {
                let guard = AgentResultGuard::displayed(&session).unwrap_or_else(|| panic!("unbound result"));
                assert!(guard.accepts(&session, &ids));
                seen.push(FakeResult::Apply(guard.proposal, ids));
            }
            pho_ui::dialog::DialogResult::Ok(AppDialogResult::AiAgent(AgentAction::Undo(session))) => {
                let AgentStage::Applied { undo, .. } = session.stage else { panic!("unbound Undo") };
                seen.push(FakeResult::Undo(undo));
            }
            pho_ui::dialog::DialogResult::Cancel => (),
            _ => panic!("unexpected fake host action"),
        }
    }
    (tree, seen)
}

fn settle(ctx: &egui::Context, host: &mut pho_ui::dialog::DialogHost) -> TreeUpdate {
    assert!(host_frame(ctx, host, vec![]).1.is_empty());
    let (tree, seen) = host_frame(ctx, host, vec![]);
    assert!(seen.is_empty());
    tree
}

#[test]
fn a5_actual_stale_result_accesskit_pointer_and_undo_identity() {
    assert!(i18n::set_language("en"));
    for undo in [false, true] {
        for pointer in [false, true] {
            let ctx = host_context();
            let mut host = pho_ui::dialog::DialogHost::new();
            let make = |id| if undo { applied_fixture(id) } else { result_fixture(id) };
            let label = if undo { "Undo changes" } else { "Apply selected changes" };
            host.open(dialogs::AppDialog::AiAgent { session: make("A"), focus: true });
            let (old, pos) = node(&settle(&ctx, &mut host), egui::Role::Button, label);
            let event =
                |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            if pointer {
                assert!(host_frame(&ctx, &mut host, vec![egui::Event::PointerMoved(pos), event(pos, true)]).1.is_empty());
            }
            host.open(dialogs::AppDialog::AiAgent { session: make("B"), focus: true });
            let tree = settle(&ctx, &mut host);
            let (current, now) = node(&tree, egui::Role::Button, label);
            assert_ne!(old, current);
            assert_ne!(tree.focus, current, "dangerous action is not default focused");
            assert!(pos.distance(now) < 1.0, "same visible position");
            let events = if pointer { vec![event(pos, false)] } else { action(old, Action::Click) };
            assert!(host_frame(&ctx, &mut host, events).1.is_empty(), "old result cannot trigger replacement");
            let expected = if undo { FakeResult::Undo("B".into()) } else { FakeResult::Apply("B".into(), vec![0, 1]) };
            let actual = if pointer {
                assert!(host_frame(&ctx, &mut host, vec![egui::Event::PointerMoved(now), event(now, true)]).1.is_empty());
                host_frame(&ctx, &mut host, vec![event(now, false)]).1
            } else {
                host_frame(&ctx, &mut host, action(current, Action::Click)).1
            };
            assert_eq!(actual, [expected]);
            assert!(host_frame(&ctx, &mut host, vec![]).1.is_empty());
        }
    }
}

#[test]
fn a5_actual_selection_aba_retired_apply_and_held_enter() {
    assert!(i18n::set_language("en"));
    let ctx = host_context();
    let mut host = pho_ui::dialog::DialogHost::new();
    host.open(dialogs::AppDialog::AiAgent { session: result_fixture("current"), focus: true });
    // Establish the actual key-down during the safe opening frame, rather than
    // injecting repeat=true for an up key (which egui normalizes to a fresh press).
    let (opening, actions) = host_frame(&ctx, &mut host, fp6_key(egui::Key::Enter, true, false));
    assert!(actions.is_empty());
    assert!(
        !opening
            .nodes
            .iter()
            .any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Apply selected changes") && !node.is_disabled())
    );
    assert!(ctx.input(|input| input.key_down(egui::Key::Enter)));
    let tree = settle(&ctx, &mut host);
    let (initial, pos) = node(&tree, egui::Role::Button, "Apply selected changes");
    let (row, _) = node(&tree, egui::Role::CheckBox, "main.tex — first");
    let pointer = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    assert!(host_frame(&ctx, &mut host, vec![egui::Event::PointerMoved(pos), pointer(true)]).1.is_empty());
    assert!(host_frame(&ctx, &mut host, action(row, Action::Click)).1.is_empty());
    let tree = settle(&ctx, &mut host);
    let (changed, _) = node(&tree, egui::Role::Button, "Apply selected changes");
    assert_ne!(initial, changed);
    assert!(host_frame(&ctx, &mut host, vec![pointer(false)]).1.is_empty());
    assert!(host_frame(&ctx, &mut host, action(initial, Action::Click)).1.is_empty());
    let tree = settle(&ctx, &mut host);
    let (row, _) = node(&tree, egui::Role::CheckBox, "main.tex — first");
    assert!(host_frame(&ctx, &mut host, action(row, Action::Click)).1.is_empty());
    let tree = settle(&ctx, &mut host);
    let (again, _) = node(&tree, egui::Role::Button, "Apply selected changes");
    assert_ne!(initial, again);
    assert_ne!(changed, again);
    assert!(host_frame(&ctx, &mut host, action(initial, Action::Click)).1.is_empty());
    assert!(host_frame(&ctx, &mut host, action(changed, Action::Click)).1.is_empty());
    assert!(host_frame(&ctx, &mut host, action(again, Action::Focus)).1.is_empty());
    assert_eq!(ctx.memory(|memory| memory.focused().map(|id| id.accesskit_id())), Some(again));
    assert!(ctx.input(|input| input.key_down(egui::Key::Enter)), "Enter remained held across the selection ABA");
    assert!(host_frame(&ctx, &mut host, fp6_key(egui::Key::Enter, true, true)).1.is_empty());
    assert!(host_frame(&ctx, &mut host, fp6_key(egui::Key::Enter, false, false)).1.is_empty());
    assert!(!ctx.input(|input| input.key_down(egui::Key::Enter)));
    assert_eq!(host_frame(&ctx, &mut host, action(again, Action::Click)).1, [FakeResult::Apply("current".into(), vec![0, 1])]);
    assert!(host_frame(&ctx, &mut host, vec![]).1.is_empty());
}

#[test]
fn a5_app_guard_rejects_old_typed_rows_selection_and_undo_without_generic_fallback() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("main.tex");
    std::fs::write(&path, "A").unwrap();
    let mut app = PhoTypesetApp::empty();
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    let ctx = host_context();
    let old = result_fixture("A");
    let current = result_fixture("B");
    app.agent_result_guard = AgentResultGuard::displayed(&current);
    app.dialogs.open(dialogs::AppDialog::AiAgent { session: current.clone(), focus: true });
    let revision = app.session.revision();
    let send_apply = |app: &mut PhoTypesetApp, session, ids| {
        app.apply_dialog(
            &ctx,
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(dialogs::AgentAction::Apply { session, ids })),
            None,
        )
    };
    send_apply(&mut app, old, vec![0, 1]);
    let mut forged = current.clone();
    let AgentStage::Result { edits, .. } = &mut forged.stage else { panic!("result") };
    edits[0].new = "forged".into();
    send_apply(&mut app, forged, vec![0, 1]);
    let mut updated = current.clone();
    let AgentStage::Result { edits, apply_view, .. } = &mut updated.stage else { panic!("result") };
    edits[0].selected = false;
    *apply_view = view();
    let Some(dialogs::AppDialog::AiAgent { session, .. }) = app.dialogs.get_mut::<dialogs::AppDialog>() else { panic!("host") };
    *session = updated.clone();
    app.sync_agent_selection_after_host();
    send_apply(&mut app, current, vec![0, 1]);
    assert!(app.agent_result_guard.as_ref().unwrap().accepts(&updated, &[1]));
    assert_eq!(app.session.revision(), revision);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "A");
    // No real engine proposal exists: even a matching current UI result is
    // refused, before any arbitrary text mutation.
    send_apply(&mut app, updated, vec![1]);
    assert!(app.agent_result_guard.is_none());
    assert_eq!(app.session.revision(), revision);
    let path = app.session.active_document().unwrap().path.clone();
    app.session.apply_transaction(vec![pho_typeset_engine::BufferEdit { path, before: "A".into(), after: "Ordinary".into() }]).unwrap();
    let old = applied_fixture("old");
    let current = applied_fixture("current");
    let AgentStage::Applied { undo, undo_view, .. } = &current.stage else { panic!("applied") };
    app.agent_undo_view = Some(AgentUndoView { token: undo.clone(), view: *undo_view, prior_excluded: vec![] });
    let revision = app.session.revision();
    let send_undo = |app: &mut PhoTypesetApp, session| {
        app.apply_dialog(&ctx, pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(dialogs::AgentAction::Undo(session))), None)
    };
    send_undo(&mut app, old);
    assert!(app.agent_undo_view.is_some());
    send_undo(&mut app, current);
    assert!(app.agent_undo_view.is_none());
    assert_eq!(app.session.revision(), revision);
    assert_eq!(app.session.active_document().unwrap().text, "Ordinary");
}

const BASE: &str = "\\[ x + y \\]\n";
const WITH_FIGURE: &str = "\\[ x + y \\]\n\\includegraphics{fixture.png}\n";

fn source_fixture(main: &str, other: &str) -> (tempfile::TempDir, tempfile::TempDir, PhoTypesetApp) {
    let root = tempfile::tempdir().unwrap_or_else(|error| panic!("fixture: {error}"));
    let private = tempfile::tempdir().unwrap_or_else(|error| panic!("private fixture: {error}"));
    std::fs::write(root.path().join("main.tex"), main).unwrap_or_else(|error| panic!("main: {error}"));
    std::fs::write(root.path().join("other.tex"), other).unwrap_or_else(|error| panic!("other: {error}"));
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(private.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().to_path_buf(), Some(PathBuf::from("main.tex")), false));
    app.screen = Screen::Editor;
    app.pane_layout = PaneLayout::EditorOnly;
    app.editor_mode = EditorMode::Visual;
    (root, private, app)
}

#[test]
fn a5_actual_held_first_frame_no_asset_or_math_input_and_main_other_tab() {
    use std::sync::atomic::Ordering;
    assert!(i18n::set_language("en"));
    let (root, _private, mut app) = source_fixture(BASE, WITH_FIGURE);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let formula = crate::visual::scan_latex(BASE)
        .folds
        .into_iter()
        .find_map(|fold| match fold.kind {
            crate::visual::FoldKind::Math { formula } => Some(formula),
            _ => None,
        })
        .unwrap();
    app.visual_assets.seed_math_cache_for_test(&ctx, &formula);
    app.visual_assets.seed_graphic_cache_for_test(&ctx, "fixture.png");
    frames.step(&mut app, vec![]);
    assert!(app.visual_editor.math_picture_block_for_test());
    let (graphic_cancel, graphic_tx) = app.visual_assets.seed_graphic_job_for_test("retired.png");
    let (caret_cancel, caret_tx) = app.math_preview.seed_pending_for_test(&formula);
    let (designer_cancel, designer_tx) = app.equation_designer_preview.seed_pending_for_test(&formula);
    let main = app.session.active_document().unwrap().path.clone();
    let pdf = app.pdf.interaction_generation();
    app.build_trusted = true;
    app.equation_preview = true;
    app.build_on_save = true;
    app.autosave = true;
    // Synthetic source transaction stands in for engine-tested checked A5
    // mutation, then the exact production hold/exclusion helper is used.
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: main.clone(), before: BASE.into(), after: WITH_FIGURE.into() }])
        .unwrap();
    let prior = app.hold_agent_changes(std::slice::from_ref(&main));
    app.reset_editor_after_disk_change(&ctx, main.clone());
    assert!(graphic_cancel.load(Ordering::Relaxed) && caret_cancel.load(Ordering::Relaxed) && designer_cancel.load(Ordering::Relaxed));
    let _ = graphic_tx.send(Ok(egui::ColorImage::new([4, 4], vec![theme::ink(255); 16])));
    assert!(caret_tx.send(Ok(None)).is_err());
    assert!(designer_tx.send(Ok(None)).is_err());
    without_build_for_test(|| {
        crate::editor::without_formula_inputs_for_test(|| {
            crate::visual_assets::without_agent_asset_inputs_for_test(|| {
                app.autosave_revision = app.session.revision();
                app.autosave_deadline = Some(Instant::now());
                frames.step(&mut app, vec![]);
                assert!(!app.visual_editor.math_picture_block_for_test());
                assert!(!app.visual_editor.graphic_picture_block_for_test());
                assert!(!app.visual_assets.math_wanted_for_test() && !app.visual_assets.graphic_wanted_for_test());
                assert!(app.recovery_autosave.contains(&main));
                assert_eq!(std::fs::read_to_string(&main).unwrap(), BASE);
            })
        })
    });
    // Held main affects formula inputs in another tab, even while ordinary
    // graphics in that tab are still rendered from an existing fake cache.
    app.session.open_file(root.path().join("other.tex")).unwrap();
    app.activate_document();
    without_build_for_test(|| {
        crate::editor::without_formula_inputs_for_test(|| {
            frames.step(&mut app, vec![]);
            assert!(!app.visual_editor.math_picture_block_for_test() && !app.visual_assets.math_wanted_for_test());
            assert!(app.visual_editor.graphic_picture_block_for_test());
            app.dialogs.open(dialogs::AppDialog::EquationDesigner {
                state: crate::designers::EquationDesigner::default(),
                preview: None,
                preview_enabled: true,
                preview_held: false,
                typst: false,
            });
            app.poll_equation_preview(&ctx);
            let Some(dialogs::AppDialog::EquationDesigner { preview_held, preview_enabled, preview, .. }) =
                app.dialogs.get_mut::<dialogs::AppDialog>()
            else {
                panic!("designer")
            };
            assert!(*preview_held && !*preview_enabled && preview.is_none());
        })
    });
    app.dialogs.cancel::<dialogs::AppDialog>(&ctx);
    app.session.set_active(0);
    app.activate_document();
    // Explicit dirty Save of the actually held main releases its scope.
    app.build_on_save = false;
    app.build_trusted = false;
    app.save(&ctx, false);
    assert!(!app.agent_preview_hold.contains(&main));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), WITH_FIGURE);
    assert_eq!(app.pdf.interaction_generation(), pdf);
    assert_eq!(prior, vec![(main, false)]);
}

#[test]
fn a5_actual_clean_undo_keeps_preview_hold_until_verified_dirty_save() {
    let (root, _private, mut app) = source_fixture(BASE, BASE);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let main = app.session.active_document().unwrap().path.clone();
    let formula = crate::visual::scan_latex(BASE)
        .folds
        .into_iter()
        .find_map(|fold| match fold.kind {
            crate::visual::FoldKind::Math { formula } => Some(formula),
            _ => None,
        })
        .unwrap();
    app.visual_assets.seed_math_cache_for_test(&ctx, &formula);
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: main.clone(), before: BASE.into(), after: WITH_FIGURE.into() }])
        .unwrap();
    let prior = app.hold_agent_changes(std::slice::from_ref(&main));
    // Separate synthetic exact-current Undo integration. No tab change;
    // engine-owned checked receipts and actual dirty/open restore are tested in engine.
    app.session.undo_last_transaction().unwrap();
    app.session.active_document_mut().unwrap().dirty = false;
    app.restore_agent_exclusions_after_undo(&prior);
    app.reset_editor_after_disk_change(&ctx, main.clone());
    app.build_trusted = true;
    app.build_on_save = true;
    app.equation_preview = true;
    without_build_for_test(|| {
        crate::editor::without_formula_inputs_for_test(|| {
            crate::visual_assets::without_agent_asset_inputs_for_test(|| {
                frames.step(&mut app, vec![]);
                assert!(!app.visual_editor.math_picture_block_for_test() && !app.visual_editor.graphic_picture_block_for_test());
                assert!(app.agent_preview_hold.contains(&main) && !app.recovery_autosave.contains(&main));
                app.save(&ctx, false);
                assert!(app.agent_preview_hold.contains(&main));
                assert_eq!(app.session.status(), pho_typeset_engine::BuildStatus::Idle);
            })
        })
    });
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), BASE);
}

#[test]
fn a5_nonmain_hold_keeps_unrelated_math_cache_and_restores_prior_exclusion() {
    let (root, _private, mut app) = source_fixture(BASE, BASE);
    let ctx = host_context();
    let mut frames = Frames::new(&ctx);
    frames.step(&mut app, vec![]);
    let other = root.path().join("other.tex");
    app.session.open_file(&other).unwrap();
    app.session.set_active(0);
    app.activate_document();
    app.recovery_autosave.insert(other.clone());
    let prior = app.hold_agent_changes(std::slice::from_ref(&other));
    assert_eq!(prior, vec![(other.clone(), true)]);
    let formula = crate::visual::scan_latex(BASE)
        .folds
        .into_iter()
        .find_map(|fold| match fold.kind {
            crate::visual::FoldKind::Math { formula } => Some(formula),
            _ => None,
        })
        .unwrap();
    app.visual_assets.seed_math_cache_for_test(&ctx, &formula);
    frames.step(&mut app, vec![]);
    assert!(app.visual_editor.math_picture_block_for_test(), "unrelated main preview must stay available");
    app.restore_agent_exclusions_after_undo(&prior);
    assert!(app.recovery_autosave.contains(&other));
    assert!(app.agent_preview_hold.contains(&other));
}

// Use the same real host run + app-owned displayed selection synchronization
// as the production frame, with only the existing command dispatch substituted.
fn app_host_frame(ctx: &egui::Context, app: &mut PhoTypesetApp, events: Vec<egui::Event>) -> (TreeUpdate, Vec<dialogs::AgentAction>) {
    crate::fonts::pho_input(ctx);
    let mut output = ctx.run_ui(
        egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1200., 800.))), ..Default::default() },
        |ui| app.dialogs.run(ui),
    );
    output.textures_delta.clear();
    app.sync_agent_selection_after_host();
    let mut actions = Vec::new();
    while let Some((result, _)) = app.dialogs.take_keyed::<dialogs::AppDialog>() {
        match result {
            pho_ui::dialog::DialogResult::Ok(dialogs::AppDialogResult::AiAgent(action)) => actions.push(action),
            pho_ui::dialog::DialogResult::Cancel => (),
            _ => panic!("unexpected actual app-host action"),
        }
    }
    (output.platform_output.accesskit_update.unwrap_or_else(|| panic!("actual host AT tree")), actions)
}
fn app_host_settle(ctx: &egui::Context, app: &mut PhoTypesetApp) -> TreeUpdate {
    assert!(app_host_frame(ctx, app, vec![]).1.is_empty());
    let (tree, actions) = app_host_frame(ctx, app, vec![]);
    assert!(actions.is_empty());
    tree
}

#[test]
fn a5_actual_host_selection_app_owned_guard_and_successful_apply_undo_dispatch() {
    let (root, _private, mut app) = source_fixture("A", "C");
    let ctx = host_context();
    let session = result_fixture("fake-reviewed-result");
    app.agent_result_guard = AgentResultGuard::displayed(&session);
    app.dialogs.open(dialogs::AppDialog::AiAgent { session, focus: true });
    let tree = app_host_settle(&ctx, &mut app);
    let (old, _) = node(&tree, egui::Role::Button, "Apply selected changes");
    let (other, _) = node(&tree, egui::Role::CheckBox, "other.tex — second");
    assert!(app_host_frame(&ctx, &mut app, action(other, Action::Click)).1.is_empty());
    let tree = app_host_settle(&ctx, &mut app);
    let (current, _) = node(&tree, egui::Role::Button, "Apply selected changes");
    assert_ne!(old, current);
    assert!(app_host_frame(&ctx, &mut app, action(old, Action::Click)).1.is_empty());
    let (_, mut actions) = app_host_frame(&ctx, &mut app, action(current, Action::Click));
    assert_eq!(actions.len(), 1);
    let dialogs::AgentAction::Apply { session, ids } = actions.remove(0) else { panic!("actual Apply") };
    assert_eq!(ids, [0]);
    let root_path = app.session.active_document().unwrap().path.clone();
    let revision = app.session.revision();
    let review_epoch = app.review_runtime.epoch();
    let mut calls = 0;
    // Only the command boundary is fake. The exact real app handler below
    // checks the app-owned guard, dispatches once, installs holds, resets
    // editors and opens the receipt-bound Applied dialog.
    app.apply_agent_result_with(&ctx, session, ids, |engine, params| {
        calls += 1;
        assert_eq!(params, &serde_json::json!({"proposal":"fake-reviewed-result","ids":[0]}));
        engine.apply_transaction(vec![pho_typeset_engine::BufferEdit { path: root_path.clone(), before: "A".into(), after: "B".into() }])?;
        Ok(serde_json::json!({"applied":1,"files":["main.tex"],"paths":[root_path],"undo":"fake-undo"}))
    });
    assert_eq!(calls, 1);
    assert_eq!(app.session.revision(), revision + 1);
    assert_eq!(app.review_runtime.epoch(), review_epoch + 1);
    assert_eq!(app.session.active_document().unwrap().text, "B");
    assert!(app.session.active_document().unwrap().dirty);
    assert!(app.agent_result_guard.is_none());
    assert!(app.agent_undo_view.is_some());
    assert!(app.recovery_autosave.contains(&root_path) && app.agent_preview_hold.contains(&root_path) && app.agent_review_stale.contains(&root_path));
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "A");
    let tree = app_host_settle(&ctx, &mut app);
    let (undo, _) = node(&tree, egui::Role::Button, "Undo changes");
    let (_, mut actions) = app_host_frame(&ctx, &mut app, action(undo, Action::Click));
    assert_eq!(actions.len(), 1);
    let dialogs::AgentAction::Undo(session) = actions.remove(0) else { panic!("actual Undo") };
    app.undo_agent_result_with(&ctx, session, |engine, params| {
        calls += 1;
        assert_eq!(params, &serde_json::json!({"agentReceipt":"fake-undo"}));
        let restored = engine.undo_last_transaction()?;
        engine.active_document_mut().unwrap().dirty = false; // exact fake engine Undo outcome
        Ok(serde_json::json!({"restored":restored}))
    });
    assert_eq!(calls, 2);
    assert_eq!(app.review_runtime.epoch(), review_epoch + 2);
    assert_eq!(app.session.active_document().unwrap().text, "A");
    assert!(!app.session.active_document().unwrap().dirty);
    assert!(!app.recovery_autosave.contains(&root_path));
    assert!(app.agent_preview_hold.contains(&root_path) && app.agent_review_stale.contains(&root_path));
    assert!(app.agent_undo_view.is_none());
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "A");
    assert!(app_host_frame(&ctx, &mut app, vec![]).1.is_empty());
}

#[test]
fn a5_keyed_unsaved_review_refuses_open_apply_and_undo_without_losing_draft() {
    let (_root, _private, mut app) = source_fixture("A", "C");
    let ctx = host_context();
    let managed = crate::review_runtime::ManageState {
        generation: 1,
        rows: vec![],
        bound_ids: vec![],
        shared_status: vec![],
        cores: vec![],
        replies: vec![],
        selected: None,
        selected_reply: None,
        draft: "unsaved feedback".into(),
        body: String::new(),
        proposal: String::new(),
        reply: String::new(),
        reply_body: String::new(),
        anchor: None,
    };
    app.dialogs.open(dialogs::AppDialog::VersionedComments { managed });
    let epoch = app.review_runtime.epoch();
    let revision = app.session.revision();
    app.open_ai_agent();
    let current = result_fixture("fake");
    app.agent_result_guard = AgentResultGuard::displayed(&current);
    app.apply_agent_result_with(&ctx, current, vec![0, 1], |_, _| panic!("unsaved draft must stop Apply before command"));
    let applied = applied_fixture("undo");
    let AgentStage::Applied { undo, undo_view, .. } = &applied.stage else { panic!("applied") };
    app.agent_undo_view = Some(AgentUndoView { token: undo.clone(), view: *undo_view, prior_excluded: vec![] });
    app.undo_agent_result_with(&ctx, applied, |_, _| panic!("unsaved draft must stop Undo before command"));
    assert!(
        matches!(app.dialogs.get_mut_by_id::<dialogs::AppDialog>(pho_ui::dialog::dialog_id("feedback-v2")),Some(dialogs::AppDialog::VersionedComments{managed}) if managed.draft=="unsaved feedback")
    );
    assert_eq!(app.review_runtime.epoch(), epoch);
    assert_eq!(app.session.revision(), revision);
    assert!(app.agent_result_guard.is_some() && app.agent_undo_view.is_some());
}

#[cfg(unix)]
#[test]
fn a5_nonunicode_canonical_root_exact_hold_autosave_unrelated_positive() {
    use std::{
        ffi::OsString,
        os::unix::{ffi::OsStringExt, fs::symlink},
    };
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join(OsString::from_vec(b"project-\xff".to_vec()));
    let alias = tmp.path().join("valid-utf8-alias");
    std::fs::create_dir(&root).unwrap();
    symlink(&root, &alias).unwrap();
    std::fs::write(root.join("main.tex"), "Main").unwrap();
    std::fs::write(root.join("other.tex"), "Other").unwrap();
    let mut app = PhoTypesetApp::empty();
    // The typed existing opener accepts the valid alias and pins the actual
    // non-UTF8 canonical root; isolate GUI autosave from unrelated JSON-open display.
    app.session.open_project(&alias).unwrap();
    assert!(app.session.project().unwrap().root().to_str().is_none());
    let main = app.session.active_document().unwrap().path.clone();
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: main.clone(), before: "Main".into(), after: "AI held".into() }])
        .unwrap();
    app.hold_agent_changes(std::slice::from_ref(&main));
    app.session.open_file(root.join("other.tex")).unwrap();
    app.session.active_document_mut().unwrap().text = "Ordinary saved".into();
    let index = app.session.active_index().unwrap();
    app.session.mark_dirty(index);
    app.autosave = true;
    app.build_trusted = true;
    app.build_on_save = true;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now());
    let ctx = host_context();
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0);
    assert_eq!(std::fs::read_to_string(root.join("main.tex")).unwrap(), "Main");
    assert_eq!(std::fs::read_to_string(root.join("other.tex")).unwrap(), "Ordinary saved");
    assert!(app.recovery_autosave.contains(&main));
    assert!(app.session.documents().iter().any(|doc| doc.path == main && doc.dirty));
}

#[test]
fn a5_recovery_discard_retains_live_ai_hold_and_unrelated_autosave() {
    let root = tempfile::tempdir().unwrap();
    let private = tempfile::tempdir().unwrap();
    for name in ["main.tex", "other.tex", "ordinary.tex"] {
        std::fs::write(root.path().join(name), "disk").unwrap();
    }
    let mut old = Session::with_recovery(private.path().into());
    old.open_project(root.path()).unwrap();
    old.open_file(root.path().join("other.tex")).unwrap();
    old.active_document_mut().unwrap().text = "pending other".into();
    let index = old.active_index().unwrap();
    old.mark_dirty(index);
    old.checkpoint_recovery().unwrap();
    drop(old);
    let mut app = PhoTypesetApp::empty();
    app.session = Session::with_recovery(private.path().into());
    assert!(app.open_project(root.path().to_path_buf(), None, false));
    assert!(app.session.has_pending_draft(&root.path().join("other.tex")));
    let main = app.session.active_document().unwrap().path.clone();
    app.session
        .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: main.clone(), before: "disk".into(), after: "AI held".into() }])
        .unwrap();
    app.hold_agent_changes(std::slice::from_ref(&main));
    let ctx = host_context();
    app.confirm(&ctx, Confirmation::RecoverDrafts);
    app.apply_confirmation(&ctx, dialogs::ConfirmChoice::Save);
    assert!(!app.session.has_pending_draft(&root.path().join("other.tex")));
    assert!(app.recovery_autosave.contains(&main));
    app.session.open_file(root.path().join("ordinary.tex")).unwrap();
    app.session.active_document_mut().unwrap().text = "ordinary edit".into();
    let index = app.session.active_index().unwrap();
    app.session.mark_dirty(index);
    app.autosave = true;
    app.build_on_save = false;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now());
    app.autosave_tick(&ctx);
    assert_eq!(std::fs::read_to_string(&main).unwrap(), "disk");
    assert_eq!(std::fs::read_to_string(root.path().join("other.tex")).unwrap(), "disk");
    assert_eq!(std::fs::read_to_string(root.path().join("ordinary.tex")).unwrap(), "ordinary edit");
    assert!(app.session.documents().iter().any(|doc| doc.path == main && doc.dirty && doc.text == "AI held"));
}

#[test]
fn a5_unrelated_build_after_clean_hold_and_restored_dirty_batch_no_build() {
    let (root, _private, mut app) = source_fixture("A", "C");
    let ctx = host_context();
    let other = root.path().join("other.tex");
    app.session.open_file(&other).unwrap();
    app.hold_agent_previews(std::slice::from_ref(&other)); // clean Undo preview hold
    app.session.set_active(0);
    app.session.active_document_mut().unwrap().text = "ordinary A".into();
    app.session.mark_dirty(0);
    app.autosave = true;
    app.build_trusted = true;
    app.build_on_save = true;
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now());
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 1, "clean nonmain hold must not suppress unrelated configured build");
    assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "ordinary A");
    app.session.set_active(1);
    app.session.active_document_mut().unwrap().text = "prior ordinary dirty".into();
    app.session.mark_dirty(1);
    app.restore_agent_exclusions_after_undo(&[(other.clone(), false)]);
    app.autosave_revision = app.session.revision();
    app.autosave_deadline = Some(Instant::now());
    assert_eq!(with_fake_build_for_test(|| app.autosave_tick(&ctx)), 0, "autosave of restored prior dirty data from held source must not compile");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "prior ordinary dirty");
    assert!(app.agent_preview_hold.contains(&other));
}

#[test]
fn a5_legacy_anchor_timer_keeps_affected_metadata_after_apply_undo_and_save() {
    let ctx = host_context();
    for undo in [false, true] {
        let (root, _private, mut app) = source_fixture("Quote", "Other");
        app.editor_mode = EditorMode::Source;
        let main = root.path().join("main.tex");
        let other = root.path().join("other.tex");
        let stored = crate::comments_store::path(&crate::recovery_directory().unwrap(), app.session.project().unwrap().root());
        let note = |file: &str, quote: &str| crate::comments_store::Comment {
            file: file.into(),
            start: 0,
            end: quote.chars().count(),
            quote: quote.into(),
            text: "synthetic legacy note".into(),
            resolved: false,
            replies: vec![],
            suggestion: None,
            decision: None,
        };
        let main_note = note("main.tex", "Quote");
        let other_note = note("other.tex", "Other");
        crate::comments_store::save(&stored, &[main_note.clone(), other_note.clone()]).unwrap();
        let before = std::fs::read(&stored).unwrap();
        app.session
            .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: main.clone(), before: "Quote".into(), after: "Prefix Quote".into() }])
            .unwrap();
        let prior = app.hold_agent_changes(std::slice::from_ref(&main));
        let mut frames = Frames::new(&ctx);
        app.comments_revision = app.session.revision();
        app.comments_due = Some(Instant::now());
        frames.step(&mut app, vec![]);
        assert_eq!(std::fs::read(&stored).unwrap(), before);
        if undo {
            app.session.undo_last_transaction().unwrap();
            app.session.active_document_mut().unwrap().dirty = false;
            app.restore_agent_exclusions_after_undo(&prior);
        } else {
            app.save(&ctx, false);
            assert!(!app.agent_preview_hold.contains(&main));
        }
        app.comments_revision = app.session.revision();
        app.comments_due = Some(Instant::now());
        frames.step(&mut app, vec![]);
        assert_eq!(std::fs::read(&stored).unwrap(), before);
        assert!(app.agent_review_stale.contains(&main));
        // An unrelated ordinary source still performs the existing legacy relocation.
        app.session.open_file(&other).unwrap();
        app.session
            .apply_transaction(vec![pho_typeset_engine::BufferEdit { path: other, before: "Other".into(), after: "New Other".into() }])
            .unwrap();
        app.comments_revision = app.session.revision();
        app.comments_due = Some(Instant::now());
        frames.step(&mut app, vec![]);
        let notes = crate::comments_store::load(&stored).unwrap();
        assert_eq!(notes[0], main_note);
        assert_eq!(notes[1].quote, other_note.quote);
        assert_eq!(notes[1].start, 4);
        assert_eq!(notes[1].end, 9);
    }
}
