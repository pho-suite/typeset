//! Only private synthetic marker files; no compiler or PDF tool.
use super::*;
use pho_typeset_engine::Session;

const A: &[u8] = b"%PDF-1.4\nsynthetic marker A\n";
const B: &[u8] = b"%PDF-1.4\nsynthetic marker B\n";

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().canonicalize().unwrap();
    fs::write(path.join("main.tex"), "synthetic source").unwrap();
    fs::write(path.join("main.pdf"), A).unwrap();
    (root, path)
}

#[test]
fn layout_snapshot_valid_held_copy_and_manual_pin_identity_control() {
    let (_root, path) = fixture();
    let mut session = Session::new();
    session.open_project(&path).unwrap();
    let pin = session.pin_preview_pdf().unwrap().unwrap();
    // Manual fixture checks the same opened handle only, never F01 authority.
    assert!(!pin.session_built());
    let held = HeldPdf::open(&path, PdfName::Main).unwrap();
    assert!(pin.is_same_open_file(&held.file).unwrap());
    assert!(pin.verify_intended(&session).is_ok());
    assert_eq!(held.read().unwrap(), A);
    let mut copies = SnapshotRoot::new().unwrap();
    copies.write_pair(A, B).unwrap();
    assert_eq!(copies.verify_pair(A, B).unwrap(), (source_digest(A), source_digest(B)));
    let copy_path = copies.dir.path.clone();
    drop(copies);
    assert!(!copy_path.exists());
}

#[test]
fn layout_snapshot_refuses_zero_oversize_and_non_pdf_marker() {
    let (_root, path) = fixture();
    let file = path.join("main.pdf");
    fs::write(&file, b"").unwrap();
    assert!(HeldPdf::open(&path, PdfName::Main).is_err());
    let mut exact = vec![0u8; MAX_PDF];
    exact[..5].copy_from_slice(b"%PDF-");
    fs::write(&file, &exact).unwrap();
    assert_eq!(HeldPdf::open(&path, PdfName::Main).unwrap().read().unwrap(), exact);
    fs::File::create(&file).unwrap().set_len(MAX_PDF as u64 + 1).unwrap();
    assert!(HeldPdf::open(&path, PdfName::Main).is_err());
    fs::write(&file, b"not PDF").unwrap();
    assert!(HeldPdf::open(&path, PdfName::Main).unwrap().read().is_err());
}

#[test]
fn layout_snapshot_refuses_same_byte_replacement_and_mutated_stamp() {
    let (_root, path) = fixture();
    let held = HeldPdf::open(&path, PdfName::Main).unwrap();
    fs::rename(path.join("main.pdf"), path.join("old.pdf")).unwrap();
    fs::write(path.join("main.pdf"), A).unwrap();
    assert!(held.read().is_err(), "same bytes do not prove the old opened identity");
    let current = HeldPdf::open(&path, PdfName::Main).unwrap();
    fs::write(path.join("main.pdf"), B).unwrap();
    assert!(current.read().is_err());
}

#[test]
fn layout_snapshot_refuses_symlink_fifo_and_replaced_root() {
    use std::os::unix::fs::symlink;
    let (_root, path) = fixture();
    fs::rename(path.join("main.pdf"), path.join("real.pdf")).unwrap();
    symlink("real.pdf", path.join("main.pdf")).unwrap();
    assert!(HeldPdf::open(&path, PdfName::Main).is_err());
    fs::remove_file(path.join("main.pdf")).unwrap();
    rustix::fs::mkfifoat(rustix::fs::CWD, path.join("main.pdf"), rustix::fs::Mode::RUSR).unwrap();
    assert!(HeldPdf::open(&path, PdfName::Main).is_err());
    fs::remove_file(path.join("main.pdf")).unwrap();
    fs::write(path.join("main.pdf"), A).unwrap();
    let held = HeldPdf::open(&path, PdfName::Main).unwrap();
    let backup = path.join("nested");
    // Substitute a child root, not the temporary holder's own path.
    fs::create_dir(&backup).unwrap();
    fs::write(backup.join("main.pdf"), A).unwrap();
    let nested = HeldPdf::open(&backup, PdfName::Main).unwrap();
    fs::rename(&backup, path.join("old-root")).unwrap();
    fs::create_dir(&backup).unwrap();
    fs::write(backup.join("main.pdf"), A).unwrap();
    assert!(nested.read().is_err());
    assert_eq!(held.read().unwrap(), A);
}

#[test]
fn layout_snapshot_never_overwrites_unexpected_name_or_keeps_partial_pair() {
    let mut copies = SnapshotRoot::new().unwrap();
    let path = copies.dir.path.clone();
    fs::write(path.join("clean.pdf"), B).unwrap();
    assert!(copies.write_pair(A, B).is_err());
    assert_eq!(fs::read(path.join("clean.pdf")).unwrap(), B);
    assert!(!path.join("candidate.pdf").exists());
    drop(copies);
    assert_eq!(fs::read(path.join("clean.pdf")).unwrap(), B, "unknown entry must not be deleted");
    fs::remove_file(path.join("clean.pdf")).unwrap();
    fs::remove_dir(&path).unwrap();
    let mut partial = SnapshotRoot::new().unwrap();
    let path = partial.dir.path.clone();
    partial.write_copy(PdfName::Candidate, A).unwrap();
    assert!(partial.write_copy(PdfName::Clean, b"").is_err());
    assert!(partial.verify_pair(A, B).is_err());
    drop(partial);
    assert!(!path.exists(), "only known owned partial copy removed");
}

#[test]
fn layout_snapshot_refuses_tamper_and_receipt_no_overwrite() {
    let mut copies = SnapshotRoot::new().unwrap();
    copies.write_pair(A, B).unwrap();
    fs::set_permissions(copies.dir.path.join("clean.pdf"), fs::Permissions::from_mode(0o644)).unwrap();
    assert!(copies.verify_pair(A, B).is_err());
    fs::set_permissions(copies.dir.path.join("clean.pdf"), fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(copies.dir.path.join("candidate.pdf"), B).unwrap();
    assert!(copies.verify_pair(A, B).is_err());
    let root = tempfile::tempdir().unwrap();
    let dir = FixedDir::open(&root.path().canonicalize().unwrap()).unwrap();
    let receipt = b"{\"capture_status\":\"NOT_RUN\"}\n";
    write_receipt(&dir, Phase::Cold, receipt).unwrap();
    assert_eq!(fs::read(dir.path.join("layout-cold-snapshot.json")).unwrap(), receipt);
    assert!(write_receipt(&dir, Phase::Cold, b"other").is_err());
    assert_eq!(fs::read(dir.path.join("layout-cold-snapshot.json")).unwrap(), receipt);
    assert!(!dir.path.join(".layout-cold-snapshot.tmp").exists());
    assert!(write_receipt(&dir, Phase::Warm, &vec![0; MAX_RECEIPT + 1]).is_err());
    assert!(!dir.path.join("layout-warm-snapshot.json").exists());
    assert!(!dir.path.join(".layout-warm-snapshot.tmp").exists());
}
