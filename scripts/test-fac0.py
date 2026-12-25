#!/usr/bin/env python3
"""Lightweight FAC-0 tests; no compiler, subprocess, or network."""
import importlib.util
import json
import tempfile
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, HERE / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


fixtures = load("fac0-fixtures")
report = load("fac0-report")


def row(attempt=1, kind="matrix", outcome="qualified"):
    stamps = dict(zip(report.TIMES, [0, 1, 2, 3 + attempt, 4 + attempt, 5 + attempt]))
    return {
        "schema": 1, "kind": kind, "backend": "external", "engine": "latexmk",
        "engine_version": "test-version", "machine": "test-machine",
        "build_sha": "a" * 40, "fixture_sha": "b" * 64,
        "observer": "headless-texture-ready",
        "requested_pages": 3 if kind == "smoke" else 100,
        "state": "cold", "edit": "initial", "attempt": attempt,
        "actual_pages": 3 if kind == "smoke" else 100,
        "outcome": outcome, "oracle": "smoke_text" if kind == "smoke" else "full_equivalence",
        "build_inclusive_ms": attempt, "timestamps_ms": stamps,
        "source_fingerprint_sha": "c" * 64, "pdf_sha": "d" * 64,
        "display_generation": 1,
    }


class Fixtures(unittest.TestCase):
    def test_every_template_is_bounded_deterministic_and_marked(self):
        for engine in fixtures.ENGINES:
            for count in fixtures.PAGES:
                first = fixtures.material(engine, count)
                self.assertEqual(first, fixtures.material(engine, count))
                self.assertLessEqual(len(first), fixtures.MAX_FILES)
                self.assertLessEqual(sum(map(len, first.values())), fixtures.MAX_BYTES)
                sources = b"".join(data for name, data in first.items() if name.startswith("chapters/"))
                self.assertEqual(sources.count(b"FAC-PAGE-"), count)
                self.assertIn(f"FAC-PAGE-{count:03d}".encode(), sources)
                self.assertEqual(sources.count(b"FAC-EDIT-ALPHA"), count)
                self.assertEqual(sources.count(b"\\clearpage" if engine == "latex" else b"#pagebreak()"), count - 1)
                self.assertTrue(first["images/grid.png"].startswith(b"\x89PNG\r\n\x1a\n"))
                self.assertEqual(first["refs.bib"].count(b"@book"), 4)

    def test_manifest_matches_bytes_and_refuses_reusing_project(self):
        with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
            one = fixtures.create_fixture(Path(a), "latex", 3)
            two = fixtures.create_fixture(Path(b), "latex", 3)
            self.assertEqual(one, two)
            for item in one["files"]:
                data = (Path(a) / "project" / item["path"]).read_bytes()
                self.assertEqual((item["bytes"], item["sha256"]), (len(data), fixtures.digest(data)))
            with self.assertRaises(FileExistsError):
                fixtures.create_fixture(Path(a), "latex", 3)


class Report(unittest.TestCase):
    def test_nearest_rank_and_complete_matrix(self):
        cells = report.summarize([row(i) for i in range(20, 0, -1)])
        m = cells[0]["timing_ms"]["build_inclusive"]
        self.assertEqual(m, {"n": 20, "min": 1, "p50": 10, "p95": 19, "max": 20})

    def test_smoke_and_missing_or_failed_matrix_never_claim_p95(self):
        smoke = report.summarize([row(kind="smoke", outcome="smoke_only")])[0]
        self.assertIsNone(smoke["timing_ms"])
        self.assertEqual(smoke["smoke_observation_ms"]["build_inclusive"], 1)
        partial = report.summarize([row()])[0]
        self.assertEqual(partial["missing_attempts"], list(range(2, 21)))
        self.assertIsNone(partial["timing_ms"])
        bad = row(20, outcome="cancelled")
        bad["oracle"] = "not_verified"
        bad["timestamps_ms"]["texture_ready_ms"] = None
        complete = report.summarize([row(i) for i in range(1, 20)] + [bad])[0]
        self.assertEqual(complete["outcomes"]["cancelled"], 1)
        self.assertEqual(complete["qualified"], 19)
        self.assertIsNone(complete["timing_ms"])

    def test_rejects_duplicate_wrong_order_and_claims(self):
        with self.assertRaises(ValueError):
            report.summarize([row(), row()])
        bad = row()
        bad["timestamps_ms"]["saved_ms"] = -1
        with self.assertRaises(ValueError):
            report.validate(bad)
        with self.assertRaises(ValueError):
            report.validate(row(kind="smoke"))
        with self.assertRaises(ValueError):
            list(report.parse(['FAC0_SAMPLE {"schema":1,"schema":1}']))
        self.assertEqual(list(report.parse(["ordinary log", "test module::name ... FAC0_SAMPLE " + json.dumps(row())])), [row()])


if __name__ == "__main__":
    unittest.main()
