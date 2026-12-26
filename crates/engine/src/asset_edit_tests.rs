//! R2b checked source/explicit pin regressions with synthetic Linux assets.
use super::*;
use crate::BufferEdit;
use std::{fs, sync::atomic::AtomicBool};

const PLAIN: &str = "\\begin{document}\n\\includegraphics{figs/old.png}\n\\end{document}\n";
const FIRST: &str = "\\begin{figure}\r\n  \\includegraphics[width=\\linewidth]{\\detokenize{figs/old.png}} % I\r\n  \\caption{Old}\r\n  \\label{fig:one}\r\n\\end{figure}\r\n";
const SECOND: &str = "\\begin{figure}\r\n  \\caption{Old}\r\n  \\includegraphics[width=\\linewidth]{\\detokenize{figs/old.png}} % II\r\n  \\label{fig:two}\r\n\\end{figure}\r\n";

fn fixture(source: &str) -> (tempfile::TempDir, tempfile::TempDir, Session) {
    let root = tempfile::tempdir().unwrap_or_else(|e| panic!("synthetic root: {e}"));
    let private = tempfile::tempdir().unwrap_or_else(|e| panic!("synthetic private root: {e}"));
    fs::create_dir(root.path().join("figs")).unwrap_or_else(|e| panic!("synthetic figures: {e}"));
    for (path, bytes) in [
        ("main.tex", source.as_bytes()),
        ("other.tex", source.as_bytes()),
        ("figs/old.png", b"old bytes".as_slice()),
        ("figs/new.png", b"new bytes"),
        ("figs/another.JPG", b"another bytes"),
        ("figs/new name.PNG", b"new name bytes"),
        ("figs/odd.pNg", b"mixed extension"),
        ("figs/document.pdf", b"synthetic PDF"),
    ] {
        fs::write(root.path().join(path), bytes).unwrap_or_else(|e| panic!("synthetic entry: {e}"));
    }
    fs::create_dir(root.path().join("target")).unwrap_or_else(|e| panic!("synthetic ignored directory: {e}"));
    fs::write(root.path().join("target/ignored.png"), b"ignored").unwrap_or_else(|e| panic!("synthetic ignored asset: {e}"));
    let mut session = Session::with_recovery(private.path().join("recovery"));
    session.open_project(root.path()).unwrap_or_else(|e| panic!("open synthetic project: {e}"));
    assert!(session.exact_graphic_context_enabled());
    (root, private, session)
}

fn scope(session: &Session, index: usize) -> VisualAssetScope {
    let doc = session.active_document().unwrap_or_else(|| panic!("synthetic main unavailable"));
    visual_asset_scopes(&doc.text).remove(index)
}

fn stamp(session: &mut Session, index: usize) -> AssetEditStamp {
    let scope = scope(session, index);
    session.asset_edit_stamp(&scope).unwrap_or_else(|e| panic!("synthetic visual asset stamp: {e}"))
}

#[test]
fn asset_edit_duplicate_crlf_exact_splice_pin_transfer_and_undo_missing_asset() {
    let original = format!("Tiếng Việt\r\n{FIRST}{SECOND}Hết\r\n");
    let (root, _private, mut session) = fixture(&original);
    let active = session.active_document().unwrap().path.clone();
    let dirty_before = format!("% dirty\r\n{original}");
    session.apply_transaction(vec![BufferEdit { path: active.clone(), before: original.clone(), after: dirty_before.clone() }]).unwrap();
    let scopes = visual_asset_scopes(&dirty_before);
    assert_eq!(scopes.len(), 2);
    assert_eq!(scopes[0].path, scopes[1].path);
    let mut view = stamp(&mut session, 1);
    let revision = session.revision();
    let list = session.asset_edit_candidates(&view).unwrap();
    assert!(list.contains(&"figs/new name.PNG".to_owned()));
    assert!(!list.contains(&"figs/odd.pNg".to_owned()) && !list.contains(&"target/ignored.png".to_owned()));
    let chosen = session.select_asset_edit(&mut view, "figs/new name.PNG").unwrap();
    assert_eq!(chosen.path(), "figs/new name.PNG");
    assert_eq!(session.active_document().unwrap().text, dirty_before);
    assert_eq!(session.revision(), revision);
    assert_eq!(fs::read_to_string(&active).unwrap(), original);

    let AssetEditOutcome { receipt, preview } = session.apply_asset_edit(&view, &chosen).unwrap().unwrap();
    let expected = format!("{}{}{}", &dirty_before[..scopes[1].path_range.start], chosen.path(), &dirty_before[scopes[1].path_range.end..]);
    assert_eq!(session.active_document().unwrap().text, expected);
    assert_eq!(session.revision(), revision + 1);
    assert!(session.active_document().unwrap().dirty);
    assert_eq!(visual_asset_scopes(&expected)[0], scopes[0]);
    let (request, pin, bound_root) = preview.into_parts();
    assert_eq!(bound_root, root.path());
    assert_eq!(request.scope, *receipt.after_scope());
    assert!(request.scope.detokenized && pin.is_explicit_selected());
    // The implicit exact renderer remains forbidden for detokenize.
    assert!(session.pin_exact_graphic(&request).is_err());
    assert!(session.verify_exact_graphic(&request, &pin).is_ok());
    assert_eq!(pin.read_bytes(&AtomicBool::new(false)).unwrap(), b"new name bytes");
    assert!(session.undo_last_transaction().is_err());
    assert!(session.can_undo_asset_edit(&receipt));
    fs::remove_file(root.path().join("figs/new name.PNG")).unwrap();
    assert!(session.verify_exact_graphic(&request, &pin).is_err());
    assert!(pin.read_bytes(&AtomicBool::new(false)).is_err());
    let undo = stamp(&mut session, 1);
    session.undo_asset_edit(&undo, &receipt).unwrap();
    assert_eq!(session.active_document().unwrap().text, dirty_before);
    assert!(session.active_document().unwrap().dirty);
    assert_eq!(fs::read_to_string(&active).unwrap(), original);
    assert!(!session.can_undo_asset_edit(&receipt));
}

#[test]
fn asset_edit_rotating_view_latest_selection_cancel_and_noop_preserve_prior_undo() {
    let (_root, _private, mut session) = fixture(PLAIN);
    let mut view = stamp(&mut session, 0);
    let original_view = view.clone();
    let first = session.select_asset_edit(&mut view, "figs/new.png").unwrap();
    let first_view = view.clone();
    let second = session.select_asset_edit(&mut view, "figs/another.JPG").unwrap();
    // Both earlier view event identities fail without dropping the latest
    // metadata pin or re-binding their stale selection to this view.
    assert!(session.select_asset_edit(&mut original_view.clone(), "figs/old.png").is_err());
    assert!(session.select_asset_edit(&mut first_view.clone(), "figs/new.png").is_err());
    assert!(session.clear_asset_selection(&mut view, &first).is_err());
    assert!(session.apply_asset_edit(&view, &first).is_err());
    assert!(session.apply_asset_edit(&first_view, &second).is_err());

    let receipt = session.apply_asset_edit(&view, &second).unwrap().unwrap().receipt;
    assert!(session.active_document().unwrap().text.contains("{figs/another.JPG}"));
    assert!(session.can_undo_asset_edit(&receipt));
    let revision = session.revision();
    let current = session.active_document().unwrap().text.clone();
    // Same-path programmatic submission still validates a current pin but
    // never returns a renderer binding or spends the checked transaction.
    let mut no_op = stamp(&mut session, 0);
    let chosen = session.select_asset_edit(&mut no_op, "figs/another.JPG").unwrap();
    assert!(session.apply_asset_edit(&no_op, &chosen).unwrap().is_none());
    assert_eq!(session.revision(), revision);
    assert_eq!(session.active_document().unwrap().text, current);
    assert!(session.can_undo_asset_edit(&receipt));

    let mut view = stamp(&mut session, 0);
    let choice = session.select_asset_edit(&mut view, "figs/new.png").unwrap();
    session.clear_asset_selection(&mut view, &choice).unwrap();
    assert!(session.apply_asset_edit(&view, &choice).is_err());
    let choice = session.select_asset_edit(&mut view, "figs/new.png").unwrap();
    session.cancel_asset_edit();
    assert!(session.apply_asset_edit(&view, &choice).is_err());
    assert!(session.can_undo_asset_edit(&receipt));
    let undo = stamp(&mut session, 0);
    session.undo_asset_edit(&undo, &receipt).unwrap();
    assert_eq!(session.active_document().unwrap().text, PLAIN);
    assert!(!session.active_document().unwrap().dirty);
}

#[test]
fn asset_edit_failed_current_choice_revokes_previous_and_literal_filter_is_exact() {
    let (root, _private, mut session) = fixture(PLAIN);
    session.last_good_pdf = Some(root.path().join("figs/document.pdf"));
    let mut view = stamp(&mut session, 0);
    let list = session.asset_edit_candidates(&view).unwrap();
    assert!(list.contains(&"figs/new.png".to_owned()));
    assert!(!list.contains(&"figs/new name.PNG".to_owned()));
    assert!(!list.contains(&"figs/document.pdf".to_owned()));
    assert!(!list.contains(&"figs/odd.pNg".to_owned()));
    assert!(!list.contains(&"target/ignored.png".to_owned()));
    let revision = session.revision();
    let old = session.select_asset_edit(&mut view, "figs/new.png").unwrap();
    assert!(session.select_asset_edit(&mut view, "figs/new name.PNG").is_err());
    assert!(session.apply_asset_edit(&view, &old).is_err());
    assert!(session.select_asset_edit(&mut view, "figs/document.pdf").is_err());
    assert!(session.select_asset_edit(&mut view, "../outside.png").is_err());
    assert!(session.select_asset_edit(&mut view, "figs/odd.pNg").is_err());
    assert_eq!(session.revision(), revision);
    assert_eq!(session.active_document().unwrap().text, PLAIN);
    let chosen = session.select_asset_edit(&mut view, "figs/another.JPG").unwrap();
    assert!(session.apply_asset_edit(&view, &chosen).unwrap().is_some());
    assert!(session.active_document().unwrap().text.contains("{figs/another.JPG}"));
}

#[test]
fn asset_edit_selected_file_source_inode_revision_tab_and_reopen_stale_refuse() {
    for attack in 0..6 {
        let (root, _private, mut session) = fixture(PLAIN);
        let mut view = stamp(&mut session, 0);
        let token = session.select_asset_edit(&mut view, "figs/new.png").unwrap();
        let source = root.path().join("main.tex");
        let selected = root.path().join("figs/new.png");
        match attack {
            0 => {
                fs::rename(&selected, root.path().join("figs/previous.png")).unwrap();
                fs::write(&selected, b"new bytes").unwrap();
            }
            1 => fs::write(&selected, b"changed bytes").unwrap(),
            2 => {
                fs::rename(&source, root.path().join("source-old.tex")).unwrap();
                fs::write(&source, PLAIN).unwrap();
            }
            3 => {
                session.active_document_mut().unwrap().text.push_str("edited without revision");
            }
            4 => {
                session.open_file(root.path().join("other.tex")).unwrap();
                session.open_file(&source).unwrap();
            }
            _ => session.open_project(root.path()).unwrap(),
        }
        let before = session.active_document().unwrap().text.clone();
        let dirty = session.active_document().unwrap().dirty;
        let revision = session.revision();
        assert!(session.apply_asset_edit(&view, &token).is_err(), "attack {attack}");
        assert_eq!(session.active_document().unwrap().text, before);
        assert_eq!(session.active_document().unwrap().dirty, dirty);
        assert_eq!(session.revision(), revision);
        assert_eq!(fs::read_to_string(&source).unwrap(), PLAIN);
    }
}

#[test]
fn asset_edit_after_apply_same_bytes_replacement_no_repin_but_source_only_undo() {
    let (root, _private, mut session) = fixture(PLAIN);
    let mut view = stamp(&mut session, 0);
    let token = session.select_asset_edit(&mut view, "figs/new.png").unwrap();
    let outcome = session.apply_asset_edit(&view, &token).unwrap().unwrap();
    let (request, pin, _) = outcome.preview.into_parts();
    let file = root.path().join("figs/new.png");
    fs::rename(&file, root.path().join("figs/old-new.png")).unwrap();
    fs::write(&file, b"new bytes").unwrap();
    assert!(session.verify_exact_graphic(&request, &pin).is_err());
    assert!(pin.read_bytes(&AtomicBool::new(false)).is_err());
    assert!(session.active_document().unwrap().text.contains("{figs/new.png}"));
    let undo = stamp(&mut session, 0);
    session.undo_asset_edit(&undo, &outcome.receipt).unwrap();
    assert_eq!(session.active_document().unwrap().text, PLAIN);
    assert!(!session.active_document().unwrap().dirty);
}

#[test]
fn asset_edit_explicit_save_retires_receipt_and_recovery_exclusion_is_source_only() {
    let (root, _private, mut session) = fixture(PLAIN);
    let mut view = stamp(&mut session, 0);
    let token = session.select_asset_edit(&mut view, "figs/new.png").unwrap();
    let receipt = session.apply_asset_edit(&view, &token).unwrap().unwrap().receipt;
    let updated = session.active_document().unwrap().text.clone();
    assert!(session.can_undo_asset_edit(&receipt));
    assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), PLAIN);
    session.execute("file.save", &serde_json::json!({})).unwrap();
    assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), updated);
    assert!(!session.can_undo_asset_edit(&receipt));
    let undo = stamp(&mut session, 0);
    assert!(session.undo_asset_edit(&undo, &receipt).is_err());
    assert_eq!(session.active_document().unwrap().text, updated);
}
