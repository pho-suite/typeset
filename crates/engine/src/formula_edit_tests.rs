//! FP4c checked source-only synthetic regressions.
use super::*;
use crate::BufferEdit;
use std::fs;

const SOURCE: &str = "Tiếng Việt\r\n  \\[ x + y \\] % first\r\n  \\[ x + y \\] % second\r\nHết\r\n";

fn fixture() -> (tempfile::TempDir, tempfile::TempDir, Session) {
    let root = tempfile::tempdir().unwrap_or_else(|e| panic!("synthetic project: {e}"));
    let private = tempfile::tempdir().unwrap_or_else(|e| panic!("synthetic recovery: {e}"));
    for path in ["main.tex", "other.tex"] {
        fs::write(root.path().join(path), SOURCE).unwrap_or_else(|e| panic!("synthetic source: {e}"));
    }
    let mut session = Session::with_recovery(private.path().join("recovery"));
    session.open_project_with_main(root.path(), Some(&root.path().join("main.tex"))).unwrap_or_else(|e| panic!("open: {e}"));
    (root, private, session)
}

fn scope(session: &Session, index: usize) -> VisualFormulaScope {
    visual_formula_scopes(&session.active_document().unwrap_or_else(|| panic!("active source")).text).remove(index)
}

fn stamp(session: &mut Session, index: usize) -> FormulaEditStamp {
    let current = scope(session, index);
    session.formula_edit_stamp(&current).unwrap_or_else(|e| panic!("formula stamp: {e}"))
}

#[test]
fn formula_edit_exact_duplicate_crlf_noop_and_undo_restore_dirty() {
    let (root, _private, mut session) = fixture();
    let path = session.active_document().unwrap().path.clone();
    let dirty_before = format!("% dirty\r\n{SOURCE}");
    session.apply_transaction(vec![BufferEdit { path: path.clone(), before: SOURCE.into(), after: dirty_before.clone() }]).unwrap();
    let first = scope(&session, 0);
    let second = scope(&session, 1);
    assert_eq!(first.expression, second.expression);
    let view = stamp(&mut session, 1);
    let revision = session.revision();
    let replacement = r"\frac{x^2}{y} + z";
    let receipt = session.apply_formula_edit(&view, replacement).unwrap().unwrap();
    let expected = format!("{}{}{}", &dirty_before[..second.body.start], replacement, &dirty_before[second.body.end..]);
    assert_eq!(session.active_document().unwrap().text, expected);
    assert_eq!(session.revision(), revision + 1);
    assert_eq!(scope(&session, 0), first);
    assert_eq!(scope(&session, 1), *receipt.after_scope());
    assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
    assert!(session.apply_formula_edit(&view, replacement).is_err());
    assert!(session.undo_last_transaction().is_err());

    let no_op = stamp(&mut session, 1);
    assert_ne!(no_op.view_identity(), view.view_identity());
    assert!(session.apply_formula_edit(&no_op, replacement).unwrap().is_none());
    assert_eq!(session.revision(), revision + 1);
    assert!(session.can_undo_formula_edit(&receipt));
    let undo = stamp(&mut session, 1);
    session.undo_formula_edit(&undo, &receipt).unwrap();
    assert_eq!(session.active_document().unwrap().text, dirty_before);
    assert!(session.active_document().unwrap().dirty);
    assert_eq!(session.revision(), revision + 2);
    assert_eq!(fs::read_to_string(path).unwrap(), SOURCE);
    assert!(!session.can_undo_formula_edit(&receipt));
}

#[test]
fn formula_edit_refuses_forged_stale_replayed_switched_and_disk_replaced_source() {
    let (root, _private, mut session) = fixture();
    let selected = scope(&session, 1);
    let mut forged = selected.clone();
    forged.physical.start += 1;
    assert!(session.formula_edit_stamp(&forged).is_err());
    let view = stamp(&mut session, 1);
    let newer = stamp(&mut session, 1);
    assert!(session.apply_formula_edit(&view, "x").is_err());
    assert!(session.apply_formula_edit(&newer, r"\input{other}").is_err());
    assert!(session.apply_formula_edit(&newer, "x").is_err());
    let view = stamp(&mut session, 1);
    session.cancel_formula_edit();
    assert!(session.apply_formula_edit(&view, "x").is_err());
    let view = stamp(&mut session, 1);
    session.open_file(root.path().join("other.tex")).unwrap();
    assert!(session.apply_formula_edit(&view, "x").is_err());
    session.open_file(root.path().join("main.tex")).unwrap();
    assert!(session.apply_formula_edit(&view, "x").is_err());
    let (_other_root, _other_private, mut other) = fixture();
    assert!(other.apply_formula_edit(&view, "x").is_err());
    let view = stamp(&mut session, 1);
    let path = root.path().join("main.tex");
    fs::rename(&path, root.path().join("old.tex")).unwrap();
    fs::write(&path, SOURCE).unwrap();
    assert!(session.apply_formula_edit(&view, "x").is_err());
    assert_eq!(session.active_document().unwrap().text, SOURCE);
    assert!(!session.active_document().unwrap().dirty);
    assert_eq!(fs::read_to_string(path).unwrap(), SOURCE);
    assert!(session.last_transaction.is_none());
}

#[test]
fn formula_edit_clean_undo_and_verified_save_retire_receipt() {
    let (root, _private, mut session) = fixture();
    let view = stamp(&mut session, 0);
    let receipt = session.apply_formula_edit(&view, "x^3 + y").unwrap().unwrap();
    let undo = stamp(&mut session, 0);
    session.undo_formula_edit(&undo, &receipt).unwrap();
    assert_eq!(session.active_document().unwrap().text, SOURCE);
    assert!(!session.active_document().unwrap().dirty);
    assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE);
    let view = stamp(&mut session, 0);
    let receipt = session.apply_formula_edit(&view, "x^4 + y").unwrap().unwrap();
    let old_undo = stamp(&mut session, 0);
    session.save_active().unwrap();
    assert!(!session.can_undo_formula_edit(&receipt));
    assert!(session.undo_formula_edit(&old_undo, &receipt).is_err());
    assert!(session.undo_last_transaction().is_err());
    assert_eq!(fs::read_to_string(root.path().join("main.tex")).unwrap(), SOURCE.replacen("x + y", "x^4 + y", 1));
}

#[test]
fn formula_edit_even_same_revision_live_buffer_change_refused() {
    let (_root, _private, mut session) = fixture();
    let view = stamp(&mut session, 0);
    let revision = session.revision();
    // Simulate a missed dirty notification: exact live bytes still own authority.
    session.active_document_mut().unwrap().text.push_str("% changed");
    assert_eq!(session.revision(), revision);
    assert!(session.apply_formula_edit(&view, "x").is_err());
    assert_eq!(session.active_document().unwrap().text, format!("{SOURCE}% changed"));
    assert!(session.last_transaction.is_none());
}
