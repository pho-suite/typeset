//! Test-only fixed private producer mailbox. No process/tool dispatch.
use super::*;
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};

const ADMISSION: &str = "layout-capture-admission.json";
const WAIT: Duration = Duration::from_secs(210);
const POLL: Duration = Duration::from_millis(20);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhaseValues {
    cold: String,
    warm: String,
}
impl PhaseValues {
    fn get(&self, phase: Phase) -> &str {
        match phase {
            Phase::Cold => &self.cold,
            Phase::Warm => &self.warm,
        }
    }
    fn verify(&self) -> io::Result<()> {
        require(digest(&self.cold) && digest(&self.warm) && self.cold != self.warm)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Admission {
    schema: u8,
    scope: String,
    build_sha: String,
    fixture_sha: String,
    config_sha: String,
    toolchain_sha: String,
    expected_source_sha: PhaseValues,
    challenge: PhaseValues,
}
impl Admission {
    fn verify(&self, build_sha: &str) -> io::Result<()> {
        require(
            self.schema == 1
                && self.scope == "private_layout_capture_admission"
                && super::super::is_sha(&self.build_sha, 40)
                && self.build_sha == build_sha
                && digest(&self.fixture_sha)
                && digest(&self.config_sha)
                && digest(&self.toolchain_sha),
        )?;
        self.expected_source_sha.verify()?;
        self.challenge.verify()
    }
}

fn digest(value: &str) -> bool {
    super::super::is_sha(value, 64)
}
fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> io::Result<T> {
    require(!bytes.is_empty() && bytes.len() <= MAX_RECEIPT)?;
    serde_json::from_slice(bytes).map_err(io::Error::other)
}
fn basename(path: &Path, prefix: &str) -> io::Result<String> {
    let name = path.file_name().and_then(|name| name.to_str()).ok_or_else(invalid)?;
    require(name.strip_prefix(prefix).is_some_and(|s| {
        if prefix == "fac0-fixture-" {
            s.len() == 8 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        } else {
            (8..=48).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
        }
    }))?;
    Ok(name.to_owned())
}

fn request_names(phase: Phase) -> (&'static str, &'static str) {
    match phase {
        Phase::Cold => (".layout-cold-request.tmp", "layout-cold-request.json"),
        Phase::Warm => (".layout-warm-request.tmp", "layout-warm-request.json"),
    }
}
fn ack_names(phase: Phase) -> (&'static str, &'static str) {
    match phase {
        Phase::Cold => (".layout-cold-ack.tmp", "layout-cold-ack.json"),
        Phase::Warm => (".layout-warm-ack.tmp", "layout-warm-ack.json"),
    }
}
pub(super) fn disposition_names(phase: Phase) -> (&'static str, &'static str) {
    match phase {
        Phase::Cold => (".layout-cold-capture.tmp", "layout-cold-capture.json"),
        Phase::Warm => (".layout-warm-capture.tmp", "layout-warm-capture.json"),
    }
}
pub(super) fn mailbox_name(name: &str) -> bool {
    name == ADMISSION
        || [Phase::Cold, Phase::Warm].iter().any(|phase| {
            [request_names(*phase), ack_names(*phase), disposition_names(*phase)]
                .iter()
                .any(|(temp, final_name)| name == *temp || name == *final_name)
        })
}
fn absent(dir: &FixedDir, name: &str) -> io::Result<bool> {
    dir.verify_private(dir.uid)?;
    require(mailbox_name(name))?;
    match statat(&dir.file, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(false),
        Err(rustix::io::Errno::NOENT) => {
            // Only actual missing fixed entry permits waiting, not root loss.
            dir.verify_private(dir.uid)?;
            Ok(true)
        }
        Err(error) => Err(error.into()),
    }
}
struct PinnedMessage {
    file: File,
    stamp: FileStamp,
    bytes: Vec<u8>,
}
impl PinnedMessage {
    fn pin(dir: &FixedDir, name: &str, file: File) -> io::Result<Self> {
        require(mailbox_name(name))?;
        let stamp = FileStamp::read(&file, MAX_RECEIPT)?;
        require(stamp.uid == dir.uid && stamp.mode & 0o7777 == 0o600)?;
        let bytes = read_exact_bounded(&file, &stamp, MAX_RECEIPT)?;
        let message = Self { file, stamp, bytes };
        message.verify(dir, name)?;
        Ok(message)
    }
    fn open(dir: &FixedDir, name: &str) -> io::Result<Self> {
        Self::pin(dir, name, dir.open_file(name)?)
    }
    fn verify(&self, dir: &FixedDir, name: &str) -> io::Result<()> {
        dir.verify_private(dir.uid)?;
        dir.verify_file(name, &self.file)?;
        require(read_exact_bounded(&self.file, &self.stamp, MAX_RECEIPT)? == self.bytes)?;
        dir.verify_file(name, &self.file)?;
        dir.verify_private(dir.uid)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ack {
    schema: u8,
    scope: String,
    state: String,
    challenge: String,
    admission_sha: String,
    request_sha: String,
    status: String,
    // The three fields must be present, even if null on failed/NOT_RUN.
    observed_admission_sha: Value,
    capture_manifest_sha: Value,
    result_sha: Value,
}
impl Ack {
    fn verify(&self, phase: Phase, challenge: &str, admission_sha: &str, request_sha: &str) -> io::Result<()> {
        require(
            self.schema == 1
                && self.scope == "private_layout_capture_ack"
                && self.state == phase.label()
                && self.challenge == challenge
                && self.admission_sha == admission_sha
                && self.request_sha == request_sha,
        )?;
        let hashes = [&self.observed_admission_sha, &self.capture_manifest_sha, &self.result_sha];
        let valid = |value: &Value| value.as_str().is_some_and(digest);
        match self.status.as_str() {
            "partial_layout_bytes_match" => {
                require(hashes.into_iter().all(valid) && hashes[0] != hashes[1] && hashes[0] != hashes[2] && hashes[1] != hashes[2])
            }
            "NOT_RUN" | "failed" => {
                require(hashes.into_iter().all(|value| value.is_null() || valid(value)))?;
                Err(io::Error::other(format!("synthetic layout capture supervisor {}", self.status)))
            }
            _ => Err(invalid()),
        }
    }
}

// No executable or path accepted by the mailbox. A request is a producer
// attestation only; supervisor independently derives its observed manifest.
pub(in super::super) struct CaptureExchange {
    admission: Admission,
    pinned: PinnedMessage,
    admission_sha: String,
    next: Option<Phase>,
}
impl CaptureExchange {
    pub(in super::super) fn open(dir: &FixedDir, build_sha: &str) -> io::Result<Self> {
        let pinned = PinnedMessage::open(dir, ADMISSION)?;
        let admission: Admission = decode(&pinned.bytes)?;
        admission.verify(build_sha)?;
        for phase in [Phase::Cold, Phase::Warm] {
            for (temp, name) in [request_names(phase), ack_names(phase), disposition_names(phase)] {
                require(absent(dir, temp)? && absent(dir, name)?)?;
            }
        }
        let admission_sha = source_digest(&pinned.bytes);
        Ok(Self { admission, pinned, admission_sha, next: Some(Phase::Cold) })
    }

    pub(in super::super) fn verify_expected(
        &self,
        dir: &FixedDir,
        phase: Phase,
        fixture_sha: &str,
        config_sha: &str,
        toolchain_sha: &str,
        source_sha: &str,
    ) -> io::Result<()> {
        require(self.next == Some(phase))?;
        self.verify_admitted_identity(dir, phase, fixture_sha, config_sha, toolchain_sha, source_sha)
    }

    fn verify_admitted_identity(
        &self,
        dir: &FixedDir,
        phase: Phase,
        fixture_sha: &str,
        config_sha: &str,
        toolchain_sha: &str,
        source_sha: &str,
    ) -> io::Result<()> {
        self.pinned.verify(dir, ADMISSION)?;
        require(
            self.admission.fixture_sha == fixture_sha
                && self.admission.config_sha == config_sha
                && self.admission.toolchain_sha == toolchain_sha
                && self.admission.expected_source_sha.get(phase) == source_sha,
        )
    }

    // Receipt is assembled only from the reviewed existing held producer
    // path. Request adds fixed fixture basenames and live snapshot identity.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn exchange(
        &mut self,
        dir: &FixedDir,
        phase: Phase,
        receipt: &Value,
        candidate_parent: &Path,
        clean_parent: &Path,
        copies: &SnapshotRoot,
        recheck: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<Value> {
        self.exchange_bounded(dir, phase, receipt, candidate_parent, clean_parent, copies, WAIT, recheck)
    }

    #[allow(clippy::too_many_arguments)]
    fn exchange_bounded(
        &mut self,
        dir: &FixedDir,
        phase: Phase,
        receipt: &Value,
        candidate_parent: &Path,
        clean_parent: &Path,
        copies: &SnapshotRoot,
        timeout: Duration,
        recheck: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<Value> {
        // Entering an exchange consumes the phase even if the first
        // validation fails. Only a fully verified cold response advances.
        require(self.next.take() == Some(phase))?;
        require(timeout <= WAIT)?;
        let str_field = |key: &str| receipt[key].as_str().ok_or_else(invalid);
        self.verify_admitted_identity(
            dir,
            phase,
            str_field("fixture_sha")?,
            str_field("config_sha")?,
            str_field("toolchain_sha")?,
            str_field("expected_source_sha")?,
        )?;
        require(self.admission.build_sha == str_field("build_sha")?)?;
        let mut candidate = receipt["candidate"].clone();
        let mut clean = receipt["clean"].clone();
        let candidate_name = basename(candidate_parent, "fac0-fixture-")?;
        let clean_name = basename(clean_parent, "fac0-fixture-")?;
        require(candidate_name != clean_name)?;
        candidate["fixture_name"] = Value::String(candidate_name);
        clean["fixture_name"] = Value::String(clean_name);
        copies.verify_private()?;
        let request = json!({
            "schema":1,"scope":"private_layout_capture_request","state":phase.label(),
            "challenge":self.admission.challenge.get(phase),"admission_sha":self.admission_sha,
            "build_sha":self.admission.build_sha,"fixture_sha":self.admission.fixture_sha,
            "config_sha":self.admission.config_sha,"toolchain_sha":self.admission.toolchain_sha,
            "expected_source_sha":self.admission.expected_source_sha.get(phase),
            "candidate":candidate,"clean":clean,
            "snapshot_root":{"name":basename(&copies.dir.path,"pho-fac0-layout-")?,
                "dev":copies.dir.identity.0,"ino":copies.dir.identity.1,"uid":copies.dir.uid,"mode":copies.dir.mode & 0o7777}
        });
        let bytes = serde_json::to_vec(&request).map_err(io::Error::other)?;
        let request_sha = source_digest(&bytes);
        let (temp, name) = request_names(phase);
        let (ack_temp, ack_name) = ack_names(phase);
        let (out_temp, out_name) = disposition_names(phase);
        require(absent(dir, temp)? && absent(dir, name)? && absent(dir, ack_temp)? && absent(dir, ack_name)?)?;
        require(absent(dir, out_temp)? && absent(dir, out_name)?)?;
        let request_file = write_private_message(dir, temp, name, &bytes)?;
        let pinned_request = PinnedMessage::pin(dir, name, request_file)?;
        require(pinned_request.bytes == bytes)?;
        let ack_message = self.wait_ack(dir, phase, &pinned_request, timeout)?;
        let ack: Ack = decode(&ack_message.bytes)?;
        ack.verify(phase, self.admission.challenge.get(phase), &self.admission_sha, &request_sha)?;
        // All held engine/source/PDF identities still required after the
        // supervisor's partial evidence. ACK never grants app freshness.
        recheck()?;
        self.pinned.verify(dir, ADMISSION)?;
        pinned_request.verify(dir, name)?;
        ack_message.verify(dir, ack_name)?;
        require(absent(dir, ack_temp)?)?;
        let disposition = json!({
            "schema":1,"scope":"private_layout_capture_disposition","state":phase.label(),
            "request_sha":request_sha,"admission_sha":self.admission_sha,
            "ack_sha":source_digest(&ack_message.bytes),"observed_admission_sha":ack.observed_admission_sha,
            "capture_manifest_sha":ack.capture_manifest_sha,"result_sha":ack.result_sha,
            "capture_status":"partial_layout_bytes_match","complete":false,"qualified":0,"timing_ms":null,
            "unverified":["references_numbering_links","synctex_anchors","normalized_diagnostics"]
        });
        self.next = match phase {
            Phase::Cold => Some(Phase::Warm),
            Phase::Warm => None,
        };
        Ok(disposition)
    }

    fn wait_ack(&self, dir: &FixedDir, phase: Phase, request: &PinnedMessage, timeout: Duration) -> io::Result<PinnedMessage> {
        let start = Instant::now();
        let (_, request_name) = request_names(phase);
        let (_, ack_name) = ack_names(phase);
        loop {
            self.pinned.verify(dir, ADMISSION)?;
            request.verify(dir, request_name)?;
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "synthetic layout capture acknowledgement NOT_RUN"));
            }
            if !absent(dir, ack_name)? {
                // A named invalid/replaced ack is failure, never retried.
                let ack = PinnedMessage::open(dir, ack_name)?;
                require(start.elapsed() < timeout)?;
                return Ok(ack);
            }
            std::thread::sleep(POLL.min(left));
        }
    }
}

#[cfg(test)]
mod tests;
