#!/usr/bin/env python3
"""Validate FAC0_SAMPLE JSONL; report measured cells without inventing percentiles."""
import argparse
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
    if len(rows) > 120 or len(receipts) > 120 or len(exits) > MAX_RUNS or any(type(code) is not int or not 0 <= code <= 255 for code in exits):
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
