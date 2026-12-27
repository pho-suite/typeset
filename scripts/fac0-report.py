#!/usr/bin/env python3
"""Validate FAC0_SAMPLE JSONL; report measured cells without inventing percentiles."""
import argparse
import hashlib
import json
import io
import math
import os
import re
import stat
from collections import defaultdict
from pathlib import Path

PREFIX = "FAC0_SAMPLE "
MAX_RUNS = 16
MAX_LOG_BYTES = 32 * 1024 * 1024
MAX_EXIT_BYTES = 16
MAX_TOTAL_BYTES = 64 * 1024 * 1024
MAX_SAMPLE_LINES = 4096
MAX_SAMPLE_BYTES = 64 * 1024
SMOKE_PHASES = {"cold": "initial_saved", "warm": "leaf_paragraph_insert"}
OUTCOMES = {"qualified", "smoke_only", "failed", "cancelled", "stale", "timeout"}
TIMES = (
    "edit_ms", "saved_ms", "running_observed_ms", "build_accepted_ms",
    "pdf_accepted_ms", "texture_ready_ms",
)
GROUP = ("kind", "backend", "engine", "engine_version", "requested_pages", "state", "edit", "machine", "build_sha", "fixture_sha", "observer")
FIELDS = set(GROUP) | {"schema", "attempt", "actual_pages", "outcome", "oracle", "build_inclusive_ms", "timestamps_ms", "source_fingerprint_sha", "pdf_sha", "display_generation"}


def is_number(value):
    return type(value) in (int, float) and math.isfinite(value) and value >= 0


def rank(values, quantile):
    if not values:
        raise ValueError("no values")
    return sorted(values)[math.ceil(quantile * len(values)) - 1]


def hex_digest(value, size):
    return isinstance(value, str) and len(value) == size and all(c in "0123456789abcdef" for c in value)


def validate(row):
    if not isinstance(row, dict) or set(row) != FIELDS or type(row["schema"]) is not int or row["schema"] != 1:
        raise ValueError("unexpected sample schema")
    for key in ("backend", "engine", "engine_version", "machine", "edit"):
        if not isinstance(row[key], str) or not row[key] or len(row[key]) > 200:
            raise ValueError(f"invalid {key}")
    if not hex_digest(row["build_sha"], 40) or not hex_digest(row["fixture_sha"], 64):
        raise ValueError("invalid benchmark identity")
    if row["observer"] != "headless-texture-ready":
        raise ValueError("unknown timing observer")
    if row["kind"] not in ("smoke", "matrix") or row["state"] not in ("cold", "warm"):
        raise ValueError("invalid kind/state")
    if row["kind"] == "smoke" and row["edit"] != SMOKE_PHASES[row["state"]]:
        raise ValueError("unexpected smoke phase")
    if type(row["requested_pages"]) is not int or (row["kind"] == "smoke" and row["requested_pages"] != 3) or (row["kind"] == "matrix" and row["requested_pages"] not in (100, 200, 300)):
        raise ValueError("invalid requested pages")
    if type(row["attempt"]) is not int or not 1 <= row["attempt"] <= (1 if row["kind"] == "smoke" else 20):
        raise ValueError("invalid attempt number")
    if row["actual_pages"] is not None and (type(row["actual_pages"]) is not int or not 1 <= row["actual_pages"] <= 600):
        raise ValueError("invalid actual page count")
    if not isinstance(row["outcome"], str) or row["outcome"] not in OUTCOMES or row["oracle"] not in ("smoke_text", "full_equivalence", "not_verified", "mismatch"):
        raise ValueError("invalid outcome/oracle")
    stamps = row["timestamps_ms"]
    if not isinstance(stamps, dict) or set(stamps) != set(TIMES):
        raise ValueError("invalid timestamps")
    previous = None
    for name in TIMES:
        value = stamps[name]
        if value is not None:
            if not is_number(value) or previous is not None and value < previous:
                raise ValueError(f"nonmonotonic or invalid {name}")
            previous = value
    if row["build_inclusive_ms"] is not None and not is_number(row["build_inclusive_ms"]):
        raise ValueError("invalid build inclusive duration")
    for name in ("source_fingerprint_sha", "pdf_sha"):
        if row[name] is not None and not hex_digest(row[name], 64):
            raise ValueError(f"invalid {name}")
    if row["display_generation"] is not None and (type(row["display_generation"]) is not int or row["display_generation"] <= 0):
        raise ValueError("invalid display generation")
    if row["outcome"] in {"qualified", "smoke_only"}:
        if any(stamps[key] is None for key in TIMES) or any(row[key] is None for key in ("actual_pages", "build_inclusive_ms", "source_fingerprint_sha", "pdf_sha", "display_generation")):
            raise ValueError("incomplete success")
        if row["outcome"] == "qualified" and row["edit"] == "initial_saved" and row["actual_pages"] != row["requested_pages"]:
            raise ValueError("initial baseline page count differs")
        if row["outcome"] == "qualified" and (row["kind"] != "matrix" or row["oracle"] != "full_equivalence"):
            raise ValueError("only full-equivalence matrix attempts qualify")
        if row["outcome"] == "smoke_only" and (row["kind"] != "smoke" or row["oracle"] != "smoke_text" or row["actual_pages"] != 3):
            raise ValueError("smoke claim requires smoke text oracle")
    return row


def no_duplicate_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON key")
        result[key] = value
    return result


def parse(lines):
    for line in lines:
        # Allow the ordinary libtest prefix only before a single marker.
        if PREFIX not in line:
            continue
        if len(line) > MAX_SAMPLE_BYTES or line.count(PREFIX) != 1:
            raise ValueError("ambiguous multiple sample markers")
        prefix, body = line.split(PREFIX, 1)
        if prefix and not (prefix.startswith("test ") and prefix.endswith(" ... ")):
            raise ValueError("unexpected sample marker prefix")
        yield validate(json.loads(body, object_pairs_hook=no_duplicate_keys))


def metrics(row):
    t = row["timestamps_ms"]
    return {
        "edit_to_saved": t["saved_ms"] - t["edit_ms"],
        "saved_to_running_observed": t["running_observed_ms"] - t["saved_ms"],
        "build_inclusive": row["build_inclusive_ms"],
        "build_accepted_to_pdf_accepted": t["pdf_accepted_ms"] - t["build_accepted_ms"],
        "pdf_accepted_to_texture": t["texture_ready_ms"] - t["pdf_accepted_ms"],
        "save_to_texture": t["texture_ready_ms"] - t["saved_ms"],
        "edit_to_texture": t["texture_ready_ms"] - t["edit_ms"],
    }


def summarize(rows, timings=True):
    cells = defaultdict(list)
    seen = set()
    for row in rows:
        row = validate(row)
        key = tuple(row[name] for name in GROUP)
        identity = (key, row["attempt"])
        if identity in seen:
            raise ValueError("duplicate attempt")
        seen.add(identity)
        cells[key].append(row)
    if not cells:
        raise ValueError("no samples")
    out = []
    for key, attempts in sorted(cells.items()):
        kind = key[0]
        expected = 1 if kind == "smoke" else 20
        actual = {row["attempt"] for row in attempts}
        missing = sorted(set(range(1, expected + 1)) - actual)
        successes = [r for r in attempts if r["outcome"] == "qualified"]
        smoke = [r for r in attempts if r["outcome"] == "smoke_only"]
        cell = {
            "cell": dict(zip(GROUP, key)),
            "attempted": len(attempts),
            "missing_attempts": missing,
            "qualified": len(successes),
            "smoke_only": len(smoke),
            "outcomes": {o: sum(r["outcome"] == o for r in attempts) for o in sorted(OUTCOMES)},
            "timing_ms": None,
        }
        # No p95 for the first smoke, incomplete cells, or insufficient correct
        # observations. Failed attempts are never silently zeroes or dropped.
        if timings and kind == "matrix" and not missing and len(successes) == 20:
            m = [metrics(row) for row in successes]
            cell["timing_ms"] = {
                k: {"n": 20, "min": min(v := [row[k] for row in m]), "p50": rank(v, 0.50), "p95": rank(v, 0.95), "max": max(v)}
                for k in m[0]
            }
        if timings and smoke:
            cell["smoke_observation_ms"] = metrics(smoke[0])
        out.append(cell)
    return out


def source_identity(meta):
    return (meta.st_dev, meta.st_ino, meta.st_mode, meta.st_size, meta.st_mtime_ns, meta.st_ctime_ns)


def read_bounded(path, limit):
    """Read one stable regular input without opening a FIFO or following a link.

    The pre-check avoids opening special files; the nonblocking, no-follow
    descriptor and identity checks also reject replacements between checks.
    Debit the opened size before reading and check again after the bounded
    read. This is a local evidence reader, not proof of who wrote the log.
    """
    if not all(hasattr(os, flag) for flag in ("O_NOFOLLOW", "O_NONBLOCK", "O_CLOEXEC")):
        raise ValueError("checked log reading requires no-follow/nonblocking file descriptors")
    absolute = Path(os.path.abspath(path))
    if absolute.resolve(strict=True) != absolute:
        raise ValueError("linked log/status path")
    before = os.lstat(absolute)
    if not stat.S_ISREG(before.st_mode) or before.st_size > limit:
        raise ValueError("non-regular or oversized log/status")
    fd = os.open(absolute, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC)
    try:
        opened = os.fstat(fd)
        if not stat.S_ISREG(opened.st_mode) or source_identity(opened) != source_identity(before):
            raise ValueError("log/status changed before open")
        data = bytearray()
        # At most the original size plus one byte, within the caller budget.
        # If size already equals the budget, the post-read metadata check still
        # detects growth; never read beyond the input budget.
        remaining = min(limit, opened.st_size + 1)
        while remaining:
            chunk = os.read(fd, min(remaining, 64 * 1024))
            if not chunk:
                break
            data.extend(chunk)
            remaining -= len(chunk)
        after = os.fstat(fd)
        named = os.lstat(absolute)
        if (
            len(data) != opened.st_size
            or source_identity(after) != source_identity(opened)
            or source_identity(named) != source_identity(opened)
            or absolute.resolve(strict=True) != absolute
        ):
            raise ValueError("log/status changed or grew while reading")
        return bytes(data)
    finally:
        os.close(fd)


def exit_status(data):
    if not re.fullmatch(rb"(0|[1-9][0-9]{0,2})\n?", data):
        raise ValueError("invalid process exit status; expected decimal shell exit code")
    code = int(data)
    if not 0 <= code <= 255:
        raise ValueError("process exit status out of range")
    return code


def read_runs(pairs):
    if not 1 <= len(pairs) <= MAX_RUNS:
        raise ValueError("too many or no log/status pairs")
    remaining = MAX_TOTAL_BYTES
    rows = []
    exits = []
    seen_paths = set()
    for log, status_path in pairs:
        for path in (log, status_path):
            absolute = Path(os.path.abspath(path))
            if absolute in seen_paths:
                raise ValueError("duplicate log/status input")
            seen_paths.add(absolute)
        # A status file must be the actual isolated runner's exit code; it is
        # not inferred from the text of a successful-looking Cargo line.
        status_bytes = read_bounded(status_path, min(MAX_EXIT_BYTES, remaining))
        remaining -= len(status_bytes)
        code = exit_status(status_bytes)
        log_bytes = read_bounded(log, min(MAX_LOG_BYTES, remaining))
        remaining -= len(log_bytes)
        for row in parse(io.StringIO(log_bytes.decode("utf-8"))):
            if len(rows) >= MAX_SAMPLE_LINES:
                raise ValueError("too many benchmark samples")
            rows.append(row)
        exits.append(code)
    return rows, exits


def smoke_report(rows, exits):
    if len(exits) != 1:
        raise ValueError("one smoke report requires exactly one isolated runner log/status pair")
    phases = {}
    identity_keys = tuple(key for key in GROUP if key not in ("state", "edit"))
    identity = None
    for row in rows:
        validate(row)
        if row["kind"] != "smoke":
            raise ValueError("non-smoke sample in smoke runner log")
        current = tuple(row[key] for key in identity_keys)
        if identity is None:
            identity = current
        if current != identity:
            raise ValueError("smoke phases have different run identities")
        state = row["state"]
        if state in phases:
            raise ValueError("duplicate smoke phase")
        phases[state] = row
    missing = sorted(set(SMOKE_PHASES) - phases.keys())
    all_smoke_successes = not missing and all(row["outcome"] == "smoke_only" for row in phases.values())
    if all_smoke_successes:
        if list(phases) != ["cold", "warm"]:
            raise ValueError("smoke phases must appear in cold-then-warm order")
        cold, warm = phases["cold"], phases["warm"]
        if (
            warm["display_generation"] <= cold["display_generation"]
            or warm["source_fingerprint_sha"] == cold["source_fingerprint_sha"]
            or warm["pdf_sha"] == cold["pdf_sha"]
        ):
            raise ValueError("warm smoke does not identify a new source/PDF generation")
    complete = exits == [0] and all_smoke_successes
    return {
        "schema": 1,
        "mode": "smoke",
        "complete": complete,
        "exit_statuses": exits,
        "missing_phases": missing,
        "phase_outcomes": {phase: phases[phase]["outcome"] if phase in phases else "missing" for phase in SMOKE_PHASES},
        "cells": summarize(rows, timings=complete) if rows else [],
        "qualification": "two-cell smoke text check only; schema/exit validation is not a full-equivalence oracle",
    }


def matrix_report(rows, exits):
    if any(row["kind"] != "matrix" for row in rows):
        raise ValueError("non-matrix sample in matrix runner log")
    # There is no full expected-cell execution manifest in this R0 slice.
    # Observed cells can be summarized but never prove the whole matrix ran.
    all_exits_ok = bool(exits) and all(code == 0 for code in exits)
    cells = summarize(rows, timings=all_exits_ok) if rows else []
    observed_complete = all_exits_ok and bool(cells) and all(not c["missing_attempts"] and c["qualified"] == 20 for c in cells)
    return {
        "schema": 1,
        "mode": "matrix",
        "complete": False,
        "observed_cells_complete": observed_complete,
        "exit_statuses": exits,
        "cells": cells,
        "qualification": "observed cells only; full expected-cell manifest not implemented; schema/exit validation is not an oracle",
    }



# Pure protocol validator only: the real matrix runner/receipt reader and
# independent correctness oracle are intentionally not implemented here.
PILOT_PAGES = (100, 200, 300)
PILOT_IDENTITY = ("backend", "engine", "engine_version", "machine", "build_sha", "observer")
ORACLE_CHECKS = (
    "page_count_order_boxes", "page_text_positions", "page_rasters",
    "references_numbering_links", "synctex_anchors", "normalized_diagnostics",
)


def planned_cells(manifest):
    """One engine/config, exactly six cells, no omitted/extra sizes or phases."""
    if not isinstance(manifest, dict) or set(manifest) != {"schema", "identity", "fixture_sha_by_pages", "config_sha", "oracle_version"} or type(manifest["schema"]) is not int or manifest["schema"] != 1:
        raise ValueError("invalid planned matrix manifest")
    identity = manifest["identity"]
    fixtures = manifest["fixture_sha_by_pages"]
    if not isinstance(identity, dict) or set(identity) != set(PILOT_IDENTITY):
        raise ValueError("invalid pilot identity")
    if not isinstance(fixtures, dict) or set(fixtures) != set(map(str, PILOT_PAGES)) or not all(hex_digest(v, 64) for v in fixtures.values()) or len(set(fixtures.values())) != len(PILOT_PAGES):
        raise ValueError("invalid pilot fixture identities")
    if not hex_digest(manifest["config_sha"], 64) or not isinstance(manifest["oracle_version"], str) or not 1 <= len(manifest["oracle_version"]) <= 200:
        raise ValueError("invalid configuration/oracle identity")
    cells = {}
    for pages in PILOT_PAGES:
        for state, edit in SMOKE_PHASES.items():
            cell = {**identity, "kind": "matrix", "requested_pages": pages, "fixture_sha": fixtures[str(pages)], "state": state, "edit": edit}
            # Reuse exact sample identity validation without claiming a run.
            validate({**cell, "schema": 1, "attempt": 1, "actual_pages": None, "outcome": "failed", "oracle": "not_verified", "build_inclusive_ms": None, "timestamps_ms": dict.fromkeys(TIMES), "source_fingerprint_sha": None, "pdf_sha": None, "display_generation": None})
            cells[(pages, state)] = cell
    return cells


def verified_receipt_metadata(receipt, row, manifest):
    """Validate bindings and comparison metadata, not PDF bytes or provenance."""
    fields = {"requested_pages", "state", "attempt", "config_sha", "oracle_version", "source_sha", "candidate_pdf_sha", "candidate_generation", "clean_source_sha", "clean_pdf_sha", "clean_pages", "clean_exit", "receipt_sha", "comparisons"}
    if not isinstance(receipt, dict) or set(receipt) != fields:
        raise ValueError("invalid oracle receipt schema")
    for key in ("requested_pages", "attempt", "candidate_generation", "clean_pages", "clean_exit"):
        if type(receipt[key]) is not int:
            raise ValueError("invalid oracle integer")
    for key in ("requested_pages", "state", "attempt"):
        if receipt[key] != row[key]:
            raise ValueError("oracle receipt attempt mismatch")
    if receipt["config_sha"] != manifest["config_sha"] or receipt["oracle_version"] != manifest["oracle_version"]:
        raise ValueError("oracle configuration mismatch")
    if receipt["candidate_pdf_sha"] != row["pdf_sha"] or receipt["candidate_generation"] != row["display_generation"] or receipt["source_sha"] != row["source_fingerprint_sha"] or receipt["clean_source_sha"] != receipt["source_sha"]:
        raise ValueError("oracle source/result mismatch")
    if not hex_digest(receipt["clean_pdf_sha"], 64) or not hex_digest(receipt["receipt_sha"], 64) or receipt["clean_exit"] != 0 or receipt["clean_pages"] != row["actual_pages"]:
        raise ValueError("clean oracle failed or page count differs")
    comparisons = receipt["comparisons"]
    if not isinstance(comparisons, dict) or set(comparisons) != set(ORACLE_CHECKS):
        raise ValueError("incomplete oracle comparisons")
    for pair in comparisons.values():
        if not isinstance(pair, list) or len(pair) != 2 or not all(hex_digest(v, 64) for v in pair) or pair[0] != pair[1]:
            raise ValueError("oracle comparison mismatch")


def planned_matrix_protocol(rows, exits, manifest, receipts):
    """Synthetic protocol summary; never a real benchmark or oracle attestation.

    A future separately reviewed reader must verify receipt bytes and real oracle
    output, runner identity, process/log associations, and resource evidence.
    Until then even metadata-complete observations never produce timings here.
    """
    cells = planned_cells(manifest)
    if len(rows) > 120 or len(receipts) > 120 or len(exits) > 120 or any(type(code) is not int or not 0 <= code <= 255 for code in exits):
        raise ValueError("invalid protocol evidence bounds")
    by_attempt = {}
    for row in rows:
        validate(row)
        key = (row["requested_pages"], row["state"])
        if key not in cells or any(row[field] != value for field, value in cells[key].items()):
            raise ValueError("unexpected matrix cell")
        attempt = (*key, row["attempt"])
        if attempt in by_attempt:
            raise ValueError("duplicate attempt")
        by_attempt[attempt] = row
    receipt_attempts = set()
    receipt_hashes = set()
    for receipt in receipts:
        if not isinstance(receipt, dict):
            raise ValueError("invalid oracle receipt")
        key = (receipt.get("requested_pages"), receipt.get("state"), receipt.get("attempt"))
        if type(key[0]) is not int or not isinstance(key[1], str) or type(key[2]) is not int or key not in by_attempt or key in receipt_attempts or by_attempt[key]["outcome"] != "qualified":
            raise ValueError("unexpected/duplicate oracle receipt")
        verified_receipt_metadata(receipt, by_attempt[key], manifest)
        if receipt["receipt_sha"] in receipt_hashes:
            raise ValueError("reused oracle receipt identity")
        receipt_hashes.add(receipt["receipt_sha"])
        receipt_attempts.add(key)
    summary = []
    for key, cell in cells.items():
        statuses = {}
        for attempt in range(1, 21):
            row = by_attempt.get((*key, attempt))
            status = "NOT_RUN" if row is None else row["outcome"]
            if status == "qualified" and (*key, attempt) not in receipt_attempts:
                status = "unverified_receipt"
            if status == "qualified" and key[1] == "warm":
                cold_key = (key[0], "cold", attempt)
                cold = by_attempt.get(cold_key)
                if cold_key not in receipt_attempts or cold is None or row["display_generation"] <= cold["display_generation"] or row["source_fingerprint_sha"] == cold["source_fingerprint_sha"] or row["pdf_sha"] == cold["pdf_sha"]:
                    status = "unverified_pair"
            statuses[str(attempt)] = status
        summary.append({"cell": cell, "attempt_statuses": statuses, "metadata_qualified": sum(s == "qualified" for s in statuses.values()), "timing_ms": None})
    return {
        "schema": 1, "mode": "planned_matrix_protocol", "complete": False,
        "metadata_complete": bool(exits) and all(code == 0 for code in exits) and all(c["metadata_qualified"] == 20 for c in summary),
        "exit_statuses": exits, "cells": summary,
        "qualification": "synthetic metadata protocol only; no verified oracle bytes, resources, native display, or timing claims",
    }



# Bounded offline reader for a private synthetic evidence fixture only. The
# manifest digest is supplied independently, not trusted from inside the root.
PLAN_MANIFEST_BYTES = 256 * 1024
PLAN_LOG_BYTES = 256 * 1024
PLAN_RECEIPT_BYTES = 64 * 1024
PLAN_TOTAL_BYTES = 32 * 1024 * 1024


def read_planned_matrix_fixture(root, expected_manifest_sha):
    """Verify actual fixture bytes, but never attest a real oracle or benchmark."""
    if not hex_digest(expected_manifest_sha, 64):
        raise ValueError("invalid expected manifest digest")
    root = Path(os.path.abspath(root))
    if root.resolve(strict=True) != root:
        raise ValueError("linked evidence root")
    root_meta = os.lstat(root)
    if not stat.S_ISDIR(root_meta.st_mode):
        raise ValueError("not an evidence directory")
    remaining = PLAN_TOTAL_BYTES
    seen_inodes = set()

    def checked(name, expected, limit):
        nonlocal remaining
        # Names are fixed or derived from validated integer/state attempt keys;
        # no file path comes from the manifest itself.
        if not hex_digest(expected, 64) or Path(name).name != name:
            raise ValueError("invalid artifact identity")
        path = root / name
        before = os.lstat(path)
        identity = (before.st_dev, before.st_ino)
        if before.st_nlink != 1 or identity in seen_inodes:
            raise ValueError("linked or reused evidence file")
        data = read_bounded(path, min(limit, remaining))
        after = os.lstat(path)
        if source_identity(before) != source_identity(after) or after.st_nlink != 1 or hashlib.sha256(data).hexdigest() != expected:
            raise ValueError("changed evidence or digest mismatch")
        seen_inodes.add(identity)
        remaining -= len(data)
        return data

    def json_file(name, expected, limit):
        return json.loads(checked(name, expected, limit).decode("utf-8"), object_pairs_hook=no_duplicate_keys)

    envelope = json_file("manifest.json", expected_manifest_sha, PLAN_MANIFEST_BYTES)
    if not isinstance(envelope, dict) or set(envelope) != {"schema", "plan", "attempts"} or type(envelope["schema"]) is not int or envelope["schema"] != 1:
        raise ValueError("invalid fixture manifest envelope")
    cells = planned_cells(envelope["plan"])
    entries = envelope["attempts"]
    if not isinstance(entries, list) or len(entries) > 120:
        raise ValueError("invalid fixture attempt count")
    expected_names = {"manifest.json"}
    seen_keys = set()
    rows, exits, receipts, raw_status = [], [], [], []
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {"requested_pages", "state", "attempt", "log_sha", "status_sha", "oracle_sha"}:
            raise ValueError("invalid fixture attempt entry")
        pages, state, attempt = (entry[k] for k in ("requested_pages", "state", "attempt"))
        if type(pages) is not int or not isinstance(state, str) or type(attempt) is not int or (pages, state) not in cells or not 1 <= attempt <= 20:
            raise ValueError("unexpected fixture attempt")
        key = (pages, state, attempt)
        if key in seen_keys:
            raise ValueError("duplicate fixture attempt")
        seen_keys.add(key)
        stem = f"{pages}-{state}-{attempt:02d}"
        names = [stem + suffix for suffix in (".log", ".exit", ".oracle.json")]
        expected_names.update(names[:2])
        log = checked(names[0], entry["log_sha"], PLAN_LOG_BYTES)
        code = exit_status(checked(names[1], entry["status_sha"], MAX_EXIT_BYTES))
        samples = list(parse(io.StringIO(log.decode("utf-8"))))
        if len(samples) > 1 or not samples and code == 0:
            raise ValueError("attempt log lacks a unique sample")
        if samples:
            row = samples[0]
            if row["attempt"] != attempt or any(row[field] != value for field, value in cells[(pages, state)].items()):
                raise ValueError("fixture sample identity mismatch")
        else:
            row = {**cells[(pages, state)], "schema": 1, "attempt": attempt, "actual_pages": None, "outcome": "failed", "oracle": "not_verified", "build_inclusive_ms": None, "timestamps_ms": dict.fromkeys(TIMES), "source_fingerprint_sha": None, "pdf_sha": None, "display_generation": None}
        if code != 0:
            # Preserve the claimed log outcome as raw metadata, but the actual
            # failed process cannot qualify even if a success line preceded it.
            if entry["oracle_sha"] is not None:
                raise ValueError("failed process cannot carry a qualifying receipt")
            raw_status.append({"cell": list(key), "exit": code, "logged_outcome": row["outcome"] if samples else None})
            row = dict(row, outcome="failed", oracle="not_verified")
        else:
            raw_status.append({"cell": list(key), "exit": code, "logged_outcome": row["outcome"]})
        if entry["oracle_sha"] is not None:
            expected_names.add(names[2])
            receipt = json_file(names[2], entry["oracle_sha"], PLAN_RECEIPT_BYTES)
            if not isinstance(receipt, dict) or "receipt_sha" in receipt:
                raise ValueError("unexpected oracle receipt identity field")
            # Bind the receipt identity to its actual bytes, not a purported
            # self hash embedded in those bytes.
            receipts.append({**receipt, "receipt_sha": entry["oracle_sha"]})
        rows.append(row)
        exits.append(code)
    with os.scandir(root) as files:
        for file in files:
            if file.name not in expected_names or not file.is_file(follow_symlinks=False):
                raise ValueError("unexpected evidence artifact")
    if source_identity(os.lstat(root)) != source_identity(root_meta) or root.resolve(strict=True) != root:
        raise ValueError("evidence root changed")
    result = planned_matrix_protocol(rows, exits, envelope["plan"], receipts)
    result["raw_attempt_statuses"] = raw_status
    result["manifest_sha"] = expected_manifest_sha
    return result



# P0 correctness-pilot receipt contract. Fixture bytes, not actual extracted
# PDF data; intentionally no producer, CLI, tool invocation, or timing claim.
PILOT_CHECK_BYTES = 64 * 1024


def pilot_oracle_fixture_contract(manifest, samples, candidate_exit, clean_receipts):
    """Check exact three-page cold/warm ownership and comparison-byte binding.

    Synthetic inputs only. Equal bytes are not proof they came from a PDF or
    that a real extraction/oracle is complete; no benchmark can qualify here.
    """
    fields = {"schema", "identity", "fixture_sha", "candidate_run_id", "clean_run_ids", "config_sha", "toolchain_sha", "oracle_version"}
    if not isinstance(manifest, dict) or set(manifest) != fields or type(manifest["schema"]) is not int or manifest["schema"] != 1:
        raise ValueError("invalid pilot manifest")
    identity, clean_ids = manifest["identity"], manifest["clean_run_ids"]
    if not isinstance(identity, dict) or set(identity) != set(PILOT_IDENTITY) or not isinstance(clean_ids, dict) or set(clean_ids) != set(SMOKE_PHASES):
        raise ValueError("invalid pilot run identity")
    for digest in (manifest["candidate_run_id"], manifest["fixture_sha"], manifest["config_sha"], manifest["toolchain_sha"], *clean_ids.values()):
        if not hex_digest(digest, 64):
            raise ValueError("invalid pilot identity digest")
    if len({manifest["candidate_run_id"], *clean_ids.values()}) != 3 or not isinstance(manifest["oracle_version"], str) or not 1 <= len(manifest["oracle_version"]) <= 200:
        raise ValueError("reused pilot owner or invalid oracle version")
    if type(candidate_exit) is not int or candidate_exit != 0 or not isinstance(samples, (list, tuple)) or not isinstance(clean_receipts, (list, tuple)) or len(samples) != 2 or len(clean_receipts) != 2:
        raise ValueError("incomplete pilot pair")
    phases = {}
    for expected, row in zip(SMOKE_PHASES, samples):
        validate(row)
        if row["kind"] != "smoke" or row["state"] != expected or row["outcome"] != "smoke_only" or row["fixture_sha"] != manifest["fixture_sha"] or any(row[key] != identity[key] for key in PILOT_IDENTITY):
            raise ValueError("unexpected pilot candidate sample")
        phases[expected] = row
    cold, warm = (phases[state] for state in SMOKE_PHASES)
    if warm["display_generation"] <= cold["display_generation"] or warm["source_fingerprint_sha"] == cold["source_fingerprint_sha"] or warm["pdf_sha"] == cold["pdf_sha"]:
        raise ValueError("pilot warm result is not a new generation")
    results = []
    for expected, receipt in zip(SMOKE_PHASES, clean_receipts):
        fields = {"state", "clean_run_id", "clean_exit", "clean_pages", "clean_source_sha", "clean_pdf_sha", "config_sha", "toolchain_sha", "oracle_version", "checks"}
        if not isinstance(receipt, dict) or set(receipt) != fields or receipt["state"] != expected or receipt["clean_run_id"] != clean_ids[expected]:
            raise ValueError("unexpected clean receipt owner")
        row = phases[expected]
        if type(receipt["clean_exit"]) is not int or receipt["clean_exit"] != 0 or type(receipt["clean_pages"]) is not int or receipt["clean_pages"] != 3 or receipt["clean_source_sha"] != row["source_fingerprint_sha"] or not hex_digest(receipt["clean_pdf_sha"], 64):
            raise ValueError("clean result missing or changed")
        if any(receipt[key] != manifest[key] for key in ("config_sha", "toolchain_sha", "oracle_version")):
            raise ValueError("clean configuration mismatch")
        checks = receipt["checks"]
        if not isinstance(checks, dict) or set(checks) != set(ORACLE_CHECKS):
            raise ValueError("unsupported or missing pilot comparison")
        owners = {
            "candidate": {"role": "candidate", "run_id": manifest["candidate_run_id"], "state": expected, "source_sha": row["source_fingerprint_sha"], "pdf_sha": row["pdf_sha"], "generation": row["display_generation"]},
            "clean": {"role": "clean", "run_id": clean_ids[expected], "state": expected, "source_sha": receipt["clean_source_sha"], "pdf_sha": receipt["clean_pdf_sha"], "generation": None},
        }
        digests = {}
        for check, pair in checks.items():
            if not isinstance(pair, dict) or set(pair) != set(owners):
                raise ValueError("invalid pilot comparison pair")
            evidence = {}
            for role, owner in owners.items():
                item = pair[role]
                if not isinstance(item, dict) or set(item) != {"owner", "bytes"} or item["owner"] != owner or (role == "candidate" and type(item["owner"]["generation"]) is not int):
                    raise ValueError("pilot comparison owner mismatch")
                data = item["bytes"]
                if type(data) is not bytes or not 1 <= len(data) <= PILOT_CHECK_BYTES:
                    raise ValueError("pilot comparison bytes missing or oversized")
                evidence[role] = data
            if evidence["candidate"] != evidence["clean"]:
                raise ValueError("pilot comparison mismatch")
            digests[check] = {role: hashlib.sha256(data).hexdigest() for role, data in evidence.items()}
        results.append({"state": expected, "candidate_run_id": manifest["candidate_run_id"], "clean_run_id": clean_ids[expected], "checks": digests})
    return {"schema": 1, "mode": "pilot_oracle_fixture_contract", "metadata_complete": True, "complete": False, "timing_ms": None, "qualification": "synthetic fixture contract only; real PDF correctness and producer NOT_RUN", "phases": results}



PILOT_TEXT_PREFIX = "FAC0_PILOT_TEXT_RECEIPT "
PILOT_TEXT_LOG_BYTES = 2 * 1024 * 1024
PILOT_TEXT_LINE_BYTES = 1024 * 1024
PILOT_TEXT_UNVERIFIED = ["page_boxes", "text_positions", "page_rasters", "link_targets", "synctex_anchors", "diagnostic_equivalence"]


def pilot_text_receipt_report(manifest, log, status):
    """Verify private partial receipt evidence, never qualify a benchmark."""
    fields = {"schema", "build_sha", "fixture_sha", "config_sha", "toolchain_sha", "expected_source_sha", "expected_text_sha", "log_sha", "status_sha"}
    if not isinstance(manifest, dict) or set(manifest) != fields or type(manifest["schema"]) is not int or manifest["schema"] != 1:
        raise ValueError("invalid pilot text manifest")
    if not hex_digest(manifest["build_sha"], 40) or not all(hex_digest(manifest[key], 64) for key in ("fixture_sha", "config_sha", "toolchain_sha", "log_sha", "status_sha")):
        raise ValueError("invalid pilot text manifest identity")
    for name in ("expected_source_sha", "expected_text_sha"):
        values = manifest[name]
        if not isinstance(values, dict) or set(values) != set(SMOKE_PHASES) or not all(hex_digest(value, 64) for value in values.values()) or len(set(values.values())) != 2:
            raise ValueError("invalid cold/warm expected digests")
    if type(log) is not bytes or len(log) > PILOT_TEXT_LOG_BYTES or type(status) is not bytes or len(status) > MAX_EXIT_BYTES:
        raise ValueError("invalid pilot text raw evidence sizes")
    if hashlib.sha256(log).hexdigest() != manifest["log_sha"] or hashlib.sha256(status).hexdigest() != manifest["status_sha"]:
        raise ValueError("pilot text raw evidence digest mismatch")
    code = exit_status(status)
    if code != 0:
        raise ValueError("pilot text outer process failed")
    phases = []
    for line in io.StringIO(log.decode("utf-8")):
        if PREFIX in line:
            raise ValueError("unexpected timing sample in pilot text evidence")
        if PILOT_TEXT_PREFIX not in line:
            continue
        if len(line.encode("utf-8")) > PILOT_TEXT_LINE_BYTES or line.count(PILOT_TEXT_PREFIX) != 1 or len(phases) >= 2:
            raise ValueError("ambiguous or oversized pilot receipt")
        prefix, body = line.split(PILOT_TEXT_PREFIX, 1)
        if prefix and not (prefix.startswith("test ") and prefix.endswith(" ... ")):
            raise ValueError("unexpected pilot receipt marker prefix")
        phases.append(json.loads(body, object_pairs_hook=no_duplicate_keys))
    if len(phases) != 2:
        raise ValueError("missing pilot text phases")
    summary = []
    for expected, receipt in zip(SMOKE_PHASES, phases):
        fields = {"schema", "scope", "state", "build_sha", "fixture_sha", "toolchain_sha", "config_sha", "candidate", "clean", "unverified", "complete", "timing_ms"}
        if not isinstance(receipt, dict) or set(receipt) != fields or type(receipt["schema"]) is not int or receipt["schema"] != 1 or receipt["scope"] != "text_only_not_qualified" or receipt["state"] != expected or receipt["complete"] is not False or receipt["timing_ms"] is not None or receipt["unverified"] != PILOT_TEXT_UNVERIFIED:
            raise ValueError("unexpected pilot text receipt schema or scope")
        if any(receipt[key] != manifest[key] for key in ("build_sha", "fixture_sha", "toolchain_sha", "config_sha")):
            raise ValueError("pilot text receipt identity mismatch")
        candidate, clean = receipt["candidate"], receipt["clean"]
        fields = {"run_id", "source_sha", "pdf_sha", "pages", "text_sha", "text"}
        if not isinstance(candidate, dict) or set(candidate) != fields | {"generation", "app_fingerprint_sha"} or not isinstance(clean, dict) or set(clean) != fields | {"exit"}:
            raise ValueError("invalid pilot candidate/clean receipt")
        if type(candidate["generation"]) is not int or candidate["generation"] <= 0 or not hex_digest(candidate["app_fingerprint_sha"], 64) or type(clean["exit"]) is not int or clean["exit"] != 0:
            raise ValueError("invalid pilot generation or clean process exit")
        for item in (candidate, clean):
            if type(item["pages"]) is not int or item["pages"] != 3 or not all(hex_digest(item[key], 64) for key in ("run_id", "source_sha", "pdf_sha", "text_sha")) or item["source_sha"] != manifest["expected_source_sha"][expected] or not isinstance(item["text"], str):
                raise ValueError("invalid pilot artifact identity")
            data = item["text"].encode("utf-8")
            if not 1 <= len(data) <= PILOT_CHECK_BYTES or hashlib.sha256(data).hexdigest() != item["text_sha"] or item["text_sha"] != manifest["expected_text_sha"][expected]:
                raise ValueError("pilot text bytes or digest mismatch")
        if candidate["text"] != clean["text"]:
            raise ValueError("pilot candidate and clean text differs")
        pages = [page for page in candidate["text"].split("\f") if page.strip()]
        if len(pages) != 3 or any(f"FAC-PAGE-{i:03d}" not in page or "??" in page for i, page in enumerate(pages, 1)) or "Generated Reference" not in candidate["text"] or (("FAC-EDIT-ALPHAZ" in candidate["text"]) != (expected == "warm")):
            raise ValueError("pilot three-page text markers mismatch")
        summary.append({"state": expected, "candidate_run_id": candidate["run_id"], "clean_run_id": clean["run_id"], "source_sha": candidate["source_sha"], "text_sha": candidate["text_sha"], "candidate_pdf_sha": candidate["pdf_sha"], "clean_pdf_sha": clean["pdf_sha"], "generation": candidate["generation"], "app_fingerprint_sha": candidate["app_fingerprint_sha"]})
    cold, warm = summary
    if cold["candidate_run_id"] != warm["candidate_run_id"] or len({cold["candidate_run_id"], cold["clean_run_id"], warm["clean_run_id"]}) != 3 or warm["generation"] <= cold["generation"] or warm["candidate_pdf_sha"] == cold["candidate_pdf_sha"] or warm["app_fingerprint_sha"] == cold["app_fingerprint_sha"]:
        raise ValueError("pilot pair ownership or generation mismatch")
    return {"schema": 1, "mode": "pilot_text_receipts", "receipt_pair_verified": True, "complete": False, "qualified": 0, "timing_ms": None, "exit_status": code, "phases": summary, "qualification": "partial text receipt bytes only; no executable or full oracle attestation, no benchmark claim"}


def read_pilot_text_fixture(root, expected_manifest_sha):
    """Read three fixed files in a reviewed private, flat evidence fixture."""
    if not hex_digest(expected_manifest_sha, 64):
        raise ValueError("invalid pilot manifest digest")
    root = Path(os.path.abspath(root))
    if root.resolve(strict=True) != root:
        raise ValueError("linked pilot evidence root")
    root_meta = os.lstat(root)
    if not stat.S_ISDIR(root_meta.st_mode):
        raise ValueError("not a pilot evidence directory")
    expected_names = {"manifest.json", "pilot.log", "pilot.exit"}
    seen = set()
    with os.scandir(root) as files:
        for file in files:
            if file.name not in expected_names or not file.is_file(follow_symlinks=False):
                raise ValueError("unexpected pilot evidence artifact")
            seen.add(file.name)
    if seen != expected_names:
        raise ValueError("missing pilot evidence artifact")
    inodes = set()

    def checked(name, limit):
        path = root / name
        before = os.lstat(path)
        identity = (before.st_dev, before.st_ino)
        if before.st_nlink != 1 or identity in inodes:
            raise ValueError("linked or reused pilot evidence file")
        data = read_bounded(path, limit)
        after = os.lstat(path)
        if source_identity(before) != source_identity(after) or after.st_nlink != 1:
            raise ValueError("pilot evidence changed")
        inodes.add(identity)
        return data

    manifest_bytes = checked("manifest.json", PLAN_MANIFEST_BYTES)
    if hashlib.sha256(manifest_bytes).hexdigest() != expected_manifest_sha:
        raise ValueError("pilot manifest digest mismatch")
    manifest = json.loads(manifest_bytes.decode("utf-8"), object_pairs_hook=no_duplicate_keys)
    log, status = checked("pilot.log", PILOT_TEXT_LOG_BYTES), checked("pilot.exit", MAX_EXIT_BYTES)
    if source_identity(os.lstat(root)) != source_identity(root_meta) or root.resolve(strict=True) != root:
        raise ValueError("pilot evidence root changed")
    result = pilot_text_receipt_report(manifest, log, status)
    result["manifest_sha"] = expected_manifest_sha
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", required=True, choices=("smoke", "matrix"))
    parser.add_argument("--run", required=True, action="append", nargs=2, type=Path, metavar=("LOG", "EXIT_STATUS"))
    args = parser.parse_args()
    try:
        if args.mode == "smoke" and len(args.run) != 1:
            raise ValueError("smoke requires exactly one log/status pair")
        rows, exits = read_runs(args.run)
        result = smoke_report(rows, exits) if args.mode == "smoke" else matrix_report(rows, exits)
    except (ValueError, OSError, OverflowError, RuntimeError, RecursionError) as error:
        # A malformed, duplicate, missing or unsafe input is not a successful
        # run. Keep the authoritative raw logs/status untouched.
        result = {"schema": 1, "mode": args.mode, "complete": False, "validation_error": str(error)}
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0 if result["complete"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
