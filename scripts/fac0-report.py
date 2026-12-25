#!/usr/bin/env python3
"""Validate FAC0_SAMPLE JSONL; report measured cells without inventing percentiles."""
import argparse
import json
import math
from collections import defaultdict
from pathlib import Path

PREFIX = "FAC0_SAMPLE "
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
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def parse(lines):
    for line in lines:
        # Allow the ordinary libtest prefix only before a single marker.
        if PREFIX not in line:
            continue
        if line.count(PREFIX) != 1:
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


def summarize(rows):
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
        if kind == "matrix" and not missing and len(successes) == 20:
            m = [metrics(row) for row in successes]
            cell["timing_ms"] = {
                k: {"n": 20, "min": min(v := [row[k] for row in m]), "p50": rank(v, 0.50), "p95": rank(v, 0.95), "max": max(v)}
                for k in m[0]
            }
        if smoke:
            cell["smoke_observation_ms"] = metrics(smoke[0])
        out.append(cell)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    args = parser.parse_args()
    rows = []
    for path in args.logs:
        if path.stat().st_size > 32 * 1024 * 1024:
            parser.error("benchmark log exceeds 32 MiB")
        with path.open(encoding="utf-8") as log:
            rows.extend(parse(log))
    print(json.dumps(summarize(rows), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
