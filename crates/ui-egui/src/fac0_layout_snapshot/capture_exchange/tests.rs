//! Pure private mailbox controls. No app owner/compile/PDF provenance claim.
use super::*;

const A: &[u8] = b"%PDF-1.4\nsynthetic marker A\n";
const B: &[u8] = b"%PDF-1.4\nsynthetic marker B\n";
fn hex(c: char, length: usize) -> String {
    c.to_string().repeat(length)
}
fn admission() -> Value {
    json!({"schema":1,"scope":"private_layout_capture_admission","build_sha":hex('a',40),
        "fixture_sha":hex('b',64),"config_sha":hex('c',64),"toolchain_sha":hex('d',64),
        "expected_source_sha":{"cold":hex('e',64),"warm":hex('f',64)},
        "challenge":{"cold":hex('1',64),"warm":hex('2',64)}})
}
fn private_dir() -> (tempfile::TempDir, FixedDir) {
    let root = tempfile::Builder::new().permissions(fs::Permissions::from_mode(0o700)).tempdir().unwrap();
    let dir = FixedDir::open(&root.path().canonicalize().unwrap()).unwrap();
    dir.verify_private(dir.uid).unwrap();
    (root, dir)
}
fn write_admission(dir: &FixedDir, value: &Value) {
    // Fixed test-only source, not a supervisor provenance claim.
    let bytes = serde_json::to_vec(value).unwrap();
    let mut file = dir.new_file(ADMISSION).unwrap();
    file.write_all(&bytes).unwrap();
    file.sync_all().unwrap();
}
fn setup() -> (tempfile::TempDir, FixedDir, CaptureExchange) {
    let (root, dir) = private_dir();
    write_admission(&dir, &admission());
    let exchange = CaptureExchange::open(&dir, &hex('a', 40)).unwrap();
    (root, dir, exchange)
}
fn ack(phase: Phase, admission_sha: &str, request_sha: &str) -> Value {
    // Literal digest shapes exercise only the Rust mailbox contract, not
    // independent Python observation or actual Poppler provenance.
    json!({"schema":1,"scope":"private_layout_capture_ack","state":phase.label(),
        "challenge":hex(if phase==Phase::Cold {'1'} else {'2'},64),
        "admission_sha":admission_sha,"request_sha":request_sha,"status":"partial_layout_bytes_match",
        "observed_admission_sha":hex('3',64),"capture_manifest_sha":hex('4',64),"result_sha":hex('5',64)})
}
fn fake_receipt(phase: Phase) -> Value {
    // Synthetic mailbox shape only. No Session or accepted owner fixture.
    json!({"fixture_sha":hex('b',64),"config_sha":hex('c',64),"toolchain_sha":hex('d',64),
        "expected_source_sha":hex(if phase==Phase::Cold {'e'} else {'f'},64),"build_sha":hex('a',40),
        "candidate":{"run_id":hex('6',64),"source_sha_before":hex('e',64),"source_sha_after":hex('e',64),
            "pdf_sha_before":source_digest(A),"pdf_sha_after":source_digest(A),"build_id":1,"generation":1,
            "f01":"Complete","app_fingerprint_sha":hex('7',64),"pages":3},
        "clean":{"run_id":hex('8',64),"source_sha_before":hex('e',64),"source_sha_after":hex('e',64),
            "pdf_sha_before":source_digest(B),"pdf_sha_after":source_digest(B),"exit":0}})
}
fn fake_pair(dir: &FixedDir) -> SnapshotRoot {
    let mut copies = SnapshotRoot::new(dir.uid).unwrap();
    copies.write_pair(A, B).unwrap();
    copies
}

#[test]
fn capture_mailbox_admission_pins_expected_identity_and_two_distinct_phases() {
    let (_root, dir, exchange) = setup();
    assert!(exchange.verify_expected(&dir, Phase::Cold, &hex('b', 64), &hex('c', 64), &hex('d', 64), &hex('e', 64)).is_ok());
    assert!(exchange.verify_expected(&dir, Phase::Warm, &hex('b', 64), &hex('c', 64), &hex('d', 64), &hex('f', 64)).is_err());
    assert!(exchange.verify_expected(&dir, Phase::Cold, &hex('b', 64), &hex('c', 64), &hex('d', 64), &hex('f', 64)).is_err());
    // Same bytes at a replaced name cannot be reused as the old admission.
    fs::rename(dir.path.join(ADMISSION), dir.path.join("original-admission.json")).unwrap();
    write_admission(&dir, &admission());
    assert!(exchange.verify_expected(&dir, Phase::Cold, &hex('b', 64), &hex('c', 64), &hex('d', 64), &hex('e', 64)).is_err());
}

#[test]
fn capture_mailbox_admission_rejects_unknown_duplicate_invalid_challenge_and_stale_names() {
    for key in ["unknown", "schema", "build_sha", "expected_source_sha", "challenge"] {
        let (_root, dir) = private_dir();
        let mut value = admission();
        value[key] = match key {
            "unknown" => json!(true),
            "schema" => json!(2),
            "build_sha" => json!(hex('0', 40)),
            "expected_source_sha" => json!({"cold":hex('e',64),"warm":hex('e',64)}),
            _ => json!({"cold":hex('1',64),"warm":hex('1',64)}),
        };
        write_admission(&dir, &value);
        assert!(CaptureExchange::open(&dir, &hex('a', 40)).is_err());
    }
    let duplicate = serde_json::to_string(&admission()).unwrap().replace("\"schema\":1", "\"schema\":1,\"schema\":1");
    assert!(decode::<Admission>(duplicate.as_bytes()).is_err());
    for phase in [Phase::Cold, Phase::Warm] {
        let (_root, dir) = private_dir();
        write_admission(&dir, &admission());
        dir.new_file(ack_names(phase).1).unwrap();
        assert!(CaptureExchange::open(&dir, &hex('a', 40)).is_err());
    }
}

#[test]
fn capture_mailbox_ack_binds_exact_request_phase_challenge_and_result_shape() {
    let admission_sha = hex('a', 64);
    let request_sha = source_digest(b"{\"request\":1}\n");
    let good = ack(Phase::Cold, &admission_sha, &request_sha);
    let verify = |v: &Value| decode::<Ack>(&serde_json::to_vec(v).unwrap()).unwrap().verify(Phase::Cold, &hex('1', 64), &admission_sha, &request_sha);
    assert!(verify(&good).is_ok());
    for (key, value) in [
        ("state", json!("warm")),
        ("challenge", json!(hex('2', 64))),
        ("admission_sha", json!(hex('0', 64))),
        ("request_sha", json!(source_digest(b"{\"request\":1}"))),
        ("observed_admission_sha", Value::Null),
        ("capture_manifest_sha", json!("x")),
        ("result_sha", Value::Null),
        ("status", json!("complete")),
    ] {
        let mut invalid = good.clone();
        invalid[key] = value;
        assert!(verify(&invalid).is_err(), "{key}");
    }
    for status in ["failed", "NOT_RUN"] {
        let mut invalid = good.clone();
        invalid["status"] = json!(status);
        invalid["observed_admission_sha"] = Value::Null;
        invalid["capture_manifest_sha"] = Value::Null;
        invalid["result_sha"] = Value::Null;
        assert!(verify(&invalid).is_err());
    }
    let mut malformed = good.clone();
    malformed.as_object_mut().unwrap().remove("result_sha");
    assert!(decode::<Ack>(&serde_json::to_vec(&malformed).unwrap()).is_err());
    malformed = good.clone();
    malformed["extra"] = json!(true);
    assert!(decode::<Ack>(&serde_json::to_vec(&malformed).unwrap()).is_err());
}

#[test]
fn capture_mailbox_rejects_bad_fixed_file_metadata_and_bounds() {
    use std::os::unix::fs::symlink;
    let (_root, dir) = private_dir();
    assert!(dir.verify_private(dir.uid.wrapping_add(1)).is_err());
    let name = ack_names(Phase::Cold).1;
    assert!(absent(&dir, name).unwrap());
    symlink("/does-not-exist", dir.path.join(name)).unwrap();
    assert!(!absent(&dir, name).unwrap());
    assert!(PinnedMessage::open(&dir, name).is_err());
    fs::remove_file(dir.path.join(name)).unwrap();
    rustix::fs::mkfifoat(&dir.file, name, Mode::RUSR).unwrap();
    assert!(PinnedMessage::open(&dir, name).is_err());
    fs::remove_file(dir.path.join(name)).unwrap();
    let mut file = dir.new_file(name).unwrap();
    assert!(PinnedMessage::open(&dir, name).is_err());
    file.write_all(b"{}").unwrap();
    fs::set_permissions(dir.path.join(name), fs::Permissions::from_mode(0o644)).unwrap();
    assert!(PinnedMessage::open(&dir, name).is_err());
    fs::set_permissions(dir.path.join(name), fs::Permissions::from_mode(0o600)).unwrap();
    assert!(PinnedMessage::open(&dir, name).is_ok());
    fs::hard_link(dir.path.join(name), dir.path.join("alias")).unwrap();
    assert!(PinnedMessage::open(&dir, name).is_err());
    fs::remove_file(dir.path.join("alias")).unwrap();
    file.set_len((MAX_RECEIPT + 1) as u64).unwrap();
    assert!(PinnedMessage::open(&dir, name).is_err());
    assert!(decode::<Ack>(&vec![0; MAX_RECEIPT + 1]).is_err());
}

#[test]
fn capture_mailbox_missing_ack_timeout_is_not_success_and_duplicate_request_refused() {
    let (_root, dir, mut exchange) = setup();
    let copies = fake_pair(&dir);
    let candidate = Path::new("fac0-fixture-abc123_x");
    let clean = Path::new("fac0-fixture-def456_y");
    let err = exchange
        .exchange_bounded(&dir, Phase::Cold, &fake_receipt(Phase::Cold), candidate, clean, &copies, Duration::ZERO, || {
            panic!("missing ack must not recheck success")
        })
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    let (_, name) = request_names(Phase::Cold);
    let before = fs::read(dir.path.join(name)).unwrap();
    assert!(exchange.exchange_bounded(&dir, Phase::Cold, &fake_receipt(Phase::Cold), candidate, clean, &copies, Duration::ZERO, || Ok(())).is_err());
    assert_eq!(fs::read(dir.path.join(name)).unwrap(), before);
    assert!(absent(&dir, disposition_names(Phase::Cold).1).unwrap());
}

#[test]
fn capture_mailbox_preexisting_ack_or_mutated_root_refused_without_request() {
    let (_root, dir, mut exchange) = setup();
    let copies = fake_pair(&dir);
    let candidate = Path::new("fac0-fixture-abc123_x");
    let clean = Path::new("fac0-fixture-def456_y");
    let stale = ack_names(Phase::Cold).1;
    let mut file = dir.new_file(stale).unwrap();
    file.write_all(b"stale").unwrap();
    assert!(exchange.exchange_bounded(&dir, Phase::Cold, &fake_receipt(Phase::Cold), candidate, clean, &copies, Duration::ZERO, || Ok(())).is_err());
    assert_eq!(fs::read(dir.path.join(stale)).unwrap(), b"stale");
    assert!(absent(&dir, request_names(Phase::Cold).1).unwrap());
    fs::set_permissions(&dir.path, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(exchange.verify_expected(&dir, Phase::Cold, &hex('b', 64), &hex('c', 64), &hex('d', 64), &hex('e', 64)).is_err());
    fs::set_permissions(&dir.path, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn capture_mailbox_two_phase_exact_bytes_and_live_pair_recheck_control() {
    let (_root, dir, mut exchange) = setup();
    let candidate = Path::new("fac0-fixture-abc123_x");
    for (phase, clean) in [(Phase::Cold, Path::new("fac0-fixture-def456_y")), (Phase::Warm, Path::new("fac0-fixture-ghi789_z"))] {
        let copies = fake_pair(&dir);
        // Fake supervisor emits a bounded schema-shaped ack only after exact
        // request bytes appear. This is not an actual capture or F01 proof.
        let ack_root = dir.path.clone();
        let admission_sha = exchange.admission_sha.clone();
        let supervisor = std::thread::spawn(move || {
            let dir = FixedDir::open(&ack_root).unwrap();
            let start = Instant::now();
            let (_, name) = request_names(phase);
            while absent(&dir, name).unwrap() && start.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(2));
            }
            let request = PinnedMessage::open(&dir, name).unwrap();
            let shape: Value = decode(&request.bytes).unwrap();
            assert_eq!(shape["state"], phase.label());
            assert_eq!(shape["admission_sha"], admission_sha);
            let reply = ack(phase, &admission_sha, &source_digest(&request.bytes));
            let bytes = serde_json::to_vec(&reply).unwrap();
            let (temp, name) = ack_names(phase);
            write_private_message(&dir, temp, name, &bytes).unwrap();
        });
        let mut receipt = fake_receipt(phase);
        if phase == Phase::Warm {
            receipt["candidate"]["source_sha_before"] = json!(hex('f', 64));
            receipt["candidate"]["source_sha_after"] = json!(hex('f', 64));
            receipt["candidate"]["build_id"] = json!(2);
            receipt["candidate"]["generation"] = json!(2);
            receipt["clean"]["source_sha_before"] = json!(hex('f', 64));
            receipt["clean"]["source_sha_after"] = json!(hex('f', 64));
        }
        let result = exchange
            .exchange_bounded(&dir, phase, &receipt, candidate, clean, &copies, Duration::from_secs(3), || copies.verify_pair(A, B).map(drop));
        supervisor.join().unwrap();
        let result = result.unwrap();
        assert_eq!(result["capture_status"], "partial_layout_bytes_match");
        assert_eq!(result["complete"], false);
        assert_eq!(result["qualified"], 0);
        assert!(result["timing_ms"].is_null());
        assert!(copies.verify_pair(A, B).is_ok());
    }
    assert!(exchange.next.is_none());
}

#[test]
fn capture_mailbox_request_basename_is_fixed_and_ack_postcheck_failure_not_success() {
    assert!(basename(Path::new("fac0-fixture-abc123_x"), "fac0-fixture-").is_ok());
    assert!(basename(Path::new("fac0-fixture-abc123-X"), "fac0-fixture-").is_err());
    assert!(basename(Path::new("fac0-fixture-../x"), "fac0-fixture-").is_err());
    let (_root, dir, mut exchange) = setup();
    let copies = fake_pair(&dir);
    let ack_root = dir.path.clone();
    let admission_sha = exchange.admission_sha.clone();
    let worker = std::thread::spawn(move || {
        let dir = FixedDir::open(&ack_root).unwrap();
        let start = Instant::now();
        let (_, name) = request_names(Phase::Cold);
        while absent(&dir, name).unwrap() && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(2));
        }
        let request = PinnedMessage::open(&dir, name).unwrap();
        let reply = ack(Phase::Cold, &admission_sha, &source_digest(&request.bytes));
        let (temp, name) = ack_names(Phase::Cold);
        write_private_message(&dir, temp, name, &serde_json::to_vec(&reply).unwrap()).unwrap();
    });
    let result = exchange.exchange_bounded(
        &dir,
        Phase::Cold,
        &fake_receipt(Phase::Cold),
        Path::new("fac0-fixture-abc123_x"),
        Path::new("fac0-fixture-def456_y"),
        &copies,
        Duration::from_secs(3),
        || {
            fs::write(copies.dir.path.join("candidate.pdf"), B)?;
            copies.verify_pair(A, B).map(drop)
        },
    );
    worker.join().unwrap();
    assert!(result.is_err());
    assert!(exchange.next.is_none());
    assert!(absent(&dir, disposition_names(Phase::Cold).1).unwrap());
}

#[test]
fn capture_mailbox_partial_ack_requires_distinct_proof_digests() {
    let admission_sha = hex('a', 64);
    let request_sha = source_digest(b"synthetic request");
    let good = ack(Phase::Cold, &admission_sha, &request_sha);
    let verify =
        |value: &Value| decode::<Ack>(&serde_json::to_vec(value).unwrap()).unwrap().verify(Phase::Cold, &hex('1', 64), &admission_sha, &request_sha);
    assert!(verify(&good).is_ok());
    for (target, source) in
        [("observed_admission_sha", "capture_manifest_sha"), ("observed_admission_sha", "result_sha"), ("capture_manifest_sha", "result_sha")]
    {
        let mut duplicate = good.clone();
        duplicate[target] = good[source].clone();
        assert!(verify(&duplicate).is_err(), "{target} aliases {source}");
    }
}

#[test]
fn capture_mailbox_early_invalid_exchange_consumes_phase_without_request() {
    for bad_phase in [false, true] {
        let (_root, dir, mut exchange) = setup();
        let copies = fake_pair(&dir);
        let candidate = Path::new("fac0-fixture-abc123_x");
        let clean = Path::new("fac0-fixture-def456_y");
        let phase = if bad_phase { Phase::Warm } else { Phase::Cold };
        let mut receipt = fake_receipt(phase);
        if !bad_phase {
            receipt["fixture_sha"] = json!(hex('0', 64));
        }
        assert!(
            exchange
                .exchange_bounded(&dir, phase, &receipt, candidate, clean, &copies, Duration::ZERO, || panic!(
                    "early invalid exchange must not recheck"
                ))
                .is_err()
        );
        assert!(exchange.next.is_none());
        assert!(absent(&dir, request_names(Phase::Cold).1).unwrap());
        assert!(absent(&dir, request_names(Phase::Warm).1).unwrap());
        // A valid subsequent request on the original cold phase is blocked,
        // rather than reaching the zero-time ACK wait or creating a request.
        let retry = exchange
            .exchange_bounded(&dir, Phase::Cold, &fake_receipt(Phase::Cold), candidate, clean, &copies, Duration::ZERO, || Ok(()))
            .unwrap_err();
        assert_ne!(retry.kind(), io::ErrorKind::TimedOut);
        assert!(absent(&dir, request_names(Phase::Cold).1).unwrap());
    }
}
