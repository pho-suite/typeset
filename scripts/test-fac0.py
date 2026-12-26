#!/usr/bin/env python3
"""Lightweight FAC-0 tests; no compiler, subprocess, or network."""
import importlib.util
import contextlib
import io
import json
import os
import tempfile
import sys
import unittest
from unittest import mock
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


def row(attempt=1, kind="matrix", outcome="qualified", state="cold"):
    stamps = dict(zip(report.TIMES, [0, 1, 2, 3 + attempt, 4 + attempt, 5 + attempt]))
    return {
        "schema": 1, "kind": kind, "backend": "external", "engine": "latexmk",
        "engine_version": "test-version", "machine": "test-machine",
        "build_sha": "a" * 40, "fixture_sha": "b" * 64,
        "observer": "headless-texture-ready",
        "requested_pages": 3 if kind == "smoke" else 100,
        "state": state, "edit": "initial_saved" if state == "cold" else "leaf_paragraph_insert", "attempt": attempt,
        "actual_pages": 3 if kind == "smoke" else 100,
        "outcome": outcome, "oracle": "smoke_text" if kind == "smoke" else "full_equivalence",
        "build_inclusive_ms": attempt, "timestamps_ms": stamps,
        "source_fingerprint_sha": ("c" if state == "cold" else "e") * 64,
        "pdf_sha": ("d" if state == "cold" else "f") * 64,
        "display_generation": 1 if state == "cold" else 2,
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


class SmokeCompletion(unittest.TestCase):
    def test_cold_only_and_zero_samples_are_incomplete_even_on_exit_zero(self):
        cold = row(kind="smoke", outcome="smoke_only")
        result = report.smoke_report([cold], [0])
        self.assertFalse(result["complete"])
        self.assertEqual(result["missing_phases"], ["warm"])
        self.assertEqual(result["phase_outcomes"], {"cold": "smoke_only", "warm": "missing"})
        self.assertNotIn("smoke_observation_ms", result["cells"][0])
        failed = report.smoke_report([], [124])
        self.assertFalse(failed["complete"])
        self.assertEqual(failed["missing_phases"], ["cold", "warm"])
        self.assertEqual(failed["exit_statuses"], [124])

    def test_complete_pair_requires_success_exit_and_two_new_generations(self):
        cold = row(kind="smoke", outcome="smoke_only")
        warm = row(kind="smoke", outcome="smoke_only", state="warm")
        success = report.smoke_report([cold, warm], [0])
        self.assertTrue(success["complete"])
        self.assertEqual(success["missing_phases"], [])
        self.assertTrue(all(c["timing_ms"] is None for c in success["cells"]))
        self.assertTrue(all("smoke_observation_ms" in c for c in success["cells"]))
        failed = report.smoke_report([cold, warm], [1])
        self.assertFalse(failed["complete"])
        self.assertTrue(all("smoke_observation_ms" not in c for c in failed["cells"]))
        failed_warm = dict(warm, outcome="failed", oracle="not_verified")
        mixed = report.smoke_report([cold, failed_warm], [0])
        self.assertFalse(mixed["complete"])
        self.assertEqual(mixed["missing_phases"], [])
        self.assertEqual(mixed["phase_outcomes"]["warm"], "failed")
        with self.assertRaises(ValueError):
            report.smoke_report([cold, cold], [0])
        with self.assertRaises(ValueError):
            report.smoke_report([warm, cold], [0])
        with self.assertRaises(ValueError):
            report.smoke_report([cold, dict(warm, fixture_sha="0" * 64)], [0])
        with self.assertRaises(ValueError):
            report.smoke_report([cold, dict(warm, display_generation=1)], [0])
        with self.assertRaises(ValueError):
            report.smoke_report([cold, warm], [0, 0])

    def test_matrix_process_exit_and_unimplemented_expected_cells(self):
        rows = [row(i) for i in range(1, 21)]
        observed = report.matrix_report(rows, [0])
        self.assertFalse(observed["complete"], "observed cells are not the planned full matrix")
        self.assertTrue(observed["observed_cells_complete"])
        self.assertEqual(observed["cells"][0]["timing_ms"]["build_inclusive"]["p95"], 19)
        failure = report.matrix_report(rows, [1])
        self.assertFalse(failure["observed_cells_complete"])
        self.assertIsNone(failure["cells"][0]["timing_ms"])


class CheckedEvidence(unittest.TestCase):
    @unittest.skipUnless(hasattr(os, "O_NOFOLLOW") and hasattr(os, "O_NONBLOCK"), "checked local reader")
    def test_regular_bounded_read_and_status(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            log, status = root / "log", root / "exit"
            cold = row(kind="smoke", outcome="smoke_only")
            log.write_text("FAC0_SAMPLE " + json.dumps(cold) + "\n", encoding="utf-8")
            status.write_bytes(b"0\n")
            self.assertEqual(report.read_runs([(log, status)]), ([cold], [0]))
            self.assertEqual(report.read_bounded(log, log.stat().st_size), log.read_bytes())
            with self.assertRaises(ValueError):
                report.read_bounded(log, log.stat().st_size - 1)
            for invalid in (b"", b" 0", b"0\n1", b"256", b"-1", b"00", b"0\r\n"):
                with self.assertRaises(ValueError):
                    report.exit_status(invalid)
            self.assertEqual(report.exit_status(b"143\n"), 143)
            status.write_bytes(b"not an exit code")
            with self.assertRaises(ValueError):
                report.read_runs([(log, status)])
            status.write_bytes(b"0\n")
            with mock.patch.object(report, "MAX_TOTAL_BYTES", len(log.read_bytes())):
                with self.assertRaises(ValueError):
                    report.read_runs([(log, status)])
            with mock.patch.object(report, "MAX_RUNS", 1):
                with self.assertRaises(ValueError):
                    report.read_runs([(log, status), (log, status)])
            with self.assertRaises(ValueError):
                report.read_runs([(log, status), (log, status)])
            log.write_bytes(b"FAC0_SAMPLE invalid JSON\n")
            with self.assertRaises(ValueError):
                report.read_runs([(log, status)])
            log.write_bytes(b"\xff")
            with self.assertRaises(ValueError):
                report.read_runs([(log, status)])

    @unittest.skipUnless(hasattr(os, "O_NOFOLLOW"), "checked local reader")
    def test_cli_status_and_warm_completion_are_both_required(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            log, status = root / "sample.log", root / "sample.exit"
            args = ["fac0-report.py", "--mode", "smoke", "--run", str(log), str(status)]
            cold = row(kind="smoke", outcome="smoke_only")
            warm = row(kind="smoke", outcome="smoke_only", state="warm")
            def invoke():
                output = io.StringIO()
                with mock.patch.object(sys, "argv", args), contextlib.redirect_stdout(output):
                    code = report.main()
                return code, json.loads(output.getvalue())

            log.write_text("FAC0_SAMPLE " + json.dumps(cold) + "\n", encoding="utf-8")
            status.write_bytes(b"0\n")
            code, result = invoke()
            self.assertEqual(code, 1)
            self.assertEqual(result["missing_phases"], ["warm"])
            with log.open("a", encoding="utf-8") as output:
                output.write("FAC0_SAMPLE " + json.dumps(warm) + "\n")
            code, result = invoke()
            self.assertEqual(code, 0)
            self.assertTrue(result["complete"])
            status.write_bytes(b"124\n")
            code, result = invoke()
            self.assertEqual(code, 1)
            self.assertFalse(result["complete"])
            self.assertEqual(result["exit_statuses"], [124])
            status.write_bytes(b"invalid")
            code, result = invoke()
            self.assertEqual(code, 1)
            self.assertFalse(result["complete"])
            self.assertIn("validation_error", result)

    @unittest.skipUnless(hasattr(os, "mkfifo") and hasattr(os, "O_NOFOLLOW"), "Unix special-file checks")
    def test_link_fifo_and_directory_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            log = root / "log"
            log.write_bytes(b"test")
            link = root / "link"
            link.symlink_to(log)
            parent_link = root / "parent_link"
            parent_link.symlink_to(root, target_is_directory=True)
            fifo = root / "fifo"
            os.mkfifo(fifo)
            for path in (link, parent_link / "log", fifo, root):
                with self.assertRaises((ValueError, OSError)):
                    report.read_bounded(path, 100)

    @unittest.skipUnless(hasattr(os, "O_NOFOLLOW"), "checked local reader")
    def test_growth_and_replacement_during_read_are_rejected_deterministically(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            log = root / "log"
            log.write_bytes(b"cold")
            real_read = os.read
            invoked = False

            def grow(fd, count):
                nonlocal invoked
                data = real_read(fd, count)
                if not invoked:
                    invoked = True
                    with log.open("ab") as output:
                        output.write(b"warm")
                return data

            with mock.patch.object(report.os, "read", side_effect=grow):
                with self.assertRaises(ValueError):
                    report.read_bounded(log, 100)
            self.assertTrue(invoked)

            log.write_bytes(b"cold")
            invoked = False

            def replace(fd, count):
                nonlocal invoked
                data = real_read(fd, count)
                if not invoked:
                    invoked = True
                    log.rename(root / "old")
                    log.write_bytes(b"cold")
                return data

            with mock.patch.object(report.os, "read", side_effect=replace):
                with self.assertRaises(ValueError):
                    report.read_bounded(log, 100)
            self.assertTrue(invoked)


if __name__ == "__main__":
    unittest.main()
