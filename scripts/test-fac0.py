#!/usr/bin/env python3
"""Lightweight FAC-0 tests; no compiler, subprocess, or network."""
import importlib.util
import contextlib
import copy
import hashlib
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



class PlannedMatrixProtocol(unittest.TestCase):
    def setUp(self):
        sample = row()
        self.manifest = {
            "schema": 1, "identity": {key: sample[key] for key in report.PILOT_IDENTITY},
            "fixture_sha_by_pages": {str(n): f"{n:064x}" for n in report.PILOT_PAGES},
            "config_sha": "9" * 64, "oracle_version": "synthetic-no-actual-oracle",
        }

    def sample(self, pages, state, attempt):
        return dict(row(attempt, state=state), requested_pages=pages, actual_pages=pages,
                    fixture_sha=self.manifest["fixture_sha_by_pages"][str(pages)])

    def receipt(self, sample):
        identity = (sample["requested_pages"] * 100 + sample["attempt"] * 2 + (sample["state"] == "warm"))
        return {
            "requested_pages": sample["requested_pages"], "state": sample["state"], "attempt": sample["attempt"],
            "config_sha": self.manifest["config_sha"], "oracle_version": self.manifest["oracle_version"],
            "source_sha": sample["source_fingerprint_sha"], "clean_source_sha": sample["source_fingerprint_sha"],
            "candidate_pdf_sha": sample["pdf_sha"], "candidate_generation": sample["display_generation"],
            "clean_pdf_sha": "8" * 64, "clean_pages": sample["actual_pages"], "clean_exit": 0,
            "receipt_sha": f"{identity:064x}",
            "comparisons": {name: ["7" * 64, "7" * 64] for name in report.ORACLE_CHECKS},
        }

    def evaluate(self, samples=(), receipts=(), exits=(0,)):
        return report.planned_matrix_protocol(samples, exits, self.manifest, receipts)

    def test_all_six_expected_cells_explicit_not_run(self):
        result = self.evaluate()
        self.assertFalse(result["complete"])
        self.assertFalse(result["metadata_complete"])
        self.assertEqual(len(result["cells"]), 6)
        self.assertTrue(all(set(cell["attempt_statuses"].values()) == {"NOT_RUN"} for cell in result["cells"]))
        self.assertTrue(all(cell["timing_ms"] is None for cell in result["cells"]))

    def test_missing_receipt_and_raw_failure_never_qualify(self):
        cold = self.sample(100, "cold", 1)
        failure = dict(self.sample(100, "cold", 2), outcome="timeout", oracle="not_verified")
        result = self.evaluate([cold, failure], exits=[124])
        self.assertEqual(result["cells"][0]["attempt_statuses"]["1"], "unverified_receipt")
        self.assertEqual(result["cells"][0]["attempt_statuses"]["2"], "timeout")
        self.assertEqual(result["exit_statuses"], [124])
        self.assertFalse(result["metadata_complete"])

    def test_metadata_complete_still_no_real_timing_claim(self):
        samples = [self.sample(pages, state, attempt) for pages in report.PILOT_PAGES
                   for state in report.SMOKE_PHASES for attempt in range(1, 21)]
        receipts = [self.receipt(sample) for sample in samples]
        result = self.evaluate(samples, receipts)
        self.assertTrue(result["metadata_complete"])
        self.assertFalse(result["complete"])
        self.assertTrue(all(c["metadata_qualified"] == 20 and c["timing_ms"] is None for c in result["cells"]))
        self.assertFalse(self.evaluate(samples, receipts, exits=[1])["metadata_complete"])
        self.assertFalse(self.evaluate(samples[:-1], receipts[:-1])["metadata_complete"])
        self.assertFalse(self.evaluate(samples, receipts[:-1])["metadata_complete"])

    def test_rejects_duplicate_extra_or_mismatched_evidence(self):
        sample = self.sample(100, "cold", 1)
        receipt = self.receipt(sample)
        for samples, receipts in (([sample, sample], []), ([dict(sample, fixture_sha="0" * 64)], []),
                                  ([sample], [receipt, receipt]), ([], [receipt]),
                                  ([sample], [dict(receipt, clean_pages=99)]),
                                  ([sample], [dict(receipt, candidate_pdf_sha="0" * 64)]),
                                  ([sample], [dict(receipt, clean_exit=1)]),
                                  ([sample], [dict(receipt, config_sha="0" * 64)]),
                                  ([sample], [dict(receipt, comparisons={})]),
                                  ([sample], [dict(receipt, comparisons={**receipt["comparisons"], "page_rasters": ["0" * 64, "1" * 64]})])):
            with self.subTest(samples=samples, receipts=receipts), self.assertRaises(ValueError):
                self.evaluate(samples, receipts)
        with self.assertRaises(ValueError):
            report.planned_cells(dict(self.manifest, fixture_sha_by_pages={"100": "a" * 64}))

    def test_rejects_reused_receipt_across_distinct_attempts(self):
        first = self.sample(100, "cold", 1)
        second = self.sample(100, "cold", 2)
        one = self.receipt(first)
        two = dict(self.receipt(second), receipt_sha=one["receipt_sha"])
        with self.assertRaises(ValueError):
            self.evaluate([first, second], [one, two])

    def test_rejects_bool_and_wrong_cell_or_receipt_fields(self):
        sample = self.sample(100, "cold", 1)
        receipt = self.receipt(sample)
        for key in ("requested_pages", "attempt", "candidate_generation", "clean_pages", "clean_exit"):
            with self.subTest(receipt_key=key), self.assertRaises(ValueError):
                self.evaluate([sample], [dict(receipt, **{key: True})])
        for key in ("attempt", "requested_pages", "display_generation"):
            with self.subTest(sample_key=key), self.assertRaises(ValueError):
                self.evaluate([dict(sample, **{key: True})])
        with self.assertRaises(ValueError):
            self.evaluate([sample], [receipt], exits=[False])
        for bad in (dict(sample, requested_pages=200), dict(sample, edit="leaf_paragraph_insert"),
                    dict(sample, state="warm"), dict(sample, requested_pages=400)):
            with self.subTest(bad_cell=bad), self.assertRaises(ValueError):
                self.evaluate([bad])
        for bad in ({k: v for k, v in receipt.items() if k != "clean_exit"}, dict(receipt, unexpected="x"),
                    dict(receipt, comparisons={**receipt["comparisons"], "extra": ["7" * 64] * 2}),
                    dict(receipt, comparisons={k: v for k, v in receipt["comparisons"].items() if k != "synctex_anchors"})):
            with self.subTest(bad_receipt=bad), self.assertRaises(ValueError):
                self.evaluate([sample], [bad])

    def test_warm_requires_new_generation_source_and_pdf(self):
        cold = self.sample(100, "cold", 1)
        warm = self.sample(100, "warm", 1)
        result = self.evaluate([warm], [self.receipt(warm)])
        self.assertEqual(result["cells"][1]["attempt_statuses"]["1"], "unverified_pair")
        for key in ("display_generation", "source_fingerprint_sha", "pdf_sha"):
            bad = dict(warm, **{key: cold[key]})
            result = self.evaluate([cold, bad], [self.receipt(cold), self.receipt(bad)])
            self.assertEqual(result["cells"][1]["attempt_statuses"]["1"], "unverified_pair")



    def write_fixture(self, root, sample=None, code=0, oracle=True):
        entries = []
        if sample is not None:
            stem = f'{sample["requested_pages"]}-{sample["state"]}-{sample["attempt"]:02d}'
            def put(suffix, data):
                (root / (stem + suffix)).write_bytes(data)
                return hashlib.sha256(data).hexdigest()
            entry = {key: sample[key] for key in ("requested_pages", "state", "attempt")}
            entry["log_sha"] = put(".log", (report.PREFIX + json.dumps(sample) + "\n").encode())
            entry["status_sha"] = put(".exit", f"{code}\n".encode())
            entry["oracle_sha"] = None
            if oracle:
                receipt = self.receipt(sample)
                del receipt["receipt_sha"]
                entry["oracle_sha"] = put(".oracle.json", json.dumps(receipt).encode())
            entries.append(entry)
        envelope = {"schema": 1, "plan": self.manifest, "attempts": entries}
        return envelope, self.write_envelope(root, envelope)

    @staticmethod
    def write_envelope(root, envelope):
        data = json.dumps(envelope).encode()
        (root / "manifest.json").write_bytes(data)
        return hashlib.sha256(data).hexdigest()

    @unittest.skipUnless(hasattr(os, "O_NOFOLLOW") and hasattr(os, "O_NONBLOCK"), "bounded fixture reader")
    def test_fixture_reader_actual_bytes_and_raw_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            _, digest = self.write_fixture(root, self.sample(100, "cold", 1))
            result = report.read_planned_matrix_fixture(root, digest)
            self.assertEqual(result["raw_attempt_statuses"], [{"cell": [100, "cold", 1], "exit": 0, "logged_outcome": "qualified"}])
            self.assertEqual(result["cells"][0]["attempt_statuses"]["1"], "qualified")
            self.assertEqual(result["cells"][0]["attempt_statuses"]["2"], "NOT_RUN")
            self.assertFalse(result["complete"])
            self.assertIsNone(result["cells"][0]["timing_ms"])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            _, digest = self.write_fixture(root, self.sample(100, "cold", 1), code=124, oracle=False)
            result = report.read_planned_matrix_fixture(root, digest)
            self.assertEqual(result["raw_attempt_statuses"][0]["exit"], 124)
            self.assertEqual(result["raw_attempt_statuses"][0]["logged_outcome"], "qualified")
            self.assertEqual(result["cells"][0]["attempt_statuses"]["1"], "failed")
            self.assertFalse(result["metadata_complete"])

    @unittest.skipUnless(hasattr(os, "O_NOFOLLOW") and hasattr(os, "O_NONBLOCK"), "bounded fixture reader")
    def test_fixture_reader_missing_bad_digest_duplicate_extra_bounds(self):
        for modification in ("missing", "digest", "manifest_digest", "duplicate", "extra", "oversize", "wrong_sample", "duplicate_json"):
            with self.subTest(modification=modification), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp).resolve()
                envelope, digest = self.write_fixture(root, self.sample(100, "cold", 1))
                log = root / "100-cold-01.log"
                if modification == "missing":
                    log.unlink()
                elif modification == "digest":
                    log.write_bytes(b"changed")
                elif modification == "manifest_digest":
                    digest = "0" * 64
                elif modification == "duplicate":
                    envelope["attempts"].append(envelope["attempts"][0])
                    digest = self.write_envelope(root, envelope)
                elif modification == "extra":
                    (root / "unexpected").write_bytes(b"extra")
                elif modification == "wrong_sample":
                    data = (report.PREFIX + json.dumps(self.sample(100, "cold", 2))).encode()
                    log.write_bytes(data)
                    envelope["attempts"][0]["log_sha"] = hashlib.sha256(data).hexdigest()
                    digest = self.write_envelope(root, envelope)
                elif modification == "duplicate_json":
                    data = b'{"schema":1,"schema":1}'
                    oracle = root / "100-cold-01.oracle.json"
                    oracle.write_bytes(data)
                    envelope["attempts"][0]["oracle_sha"] = hashlib.sha256(data).hexdigest()
                    digest = self.write_envelope(root, envelope)
                with mock.patch.object(report, "PLAN_LOG_BYTES", 1 if modification == "oversize" else report.PLAN_LOG_BYTES):
                    with self.assertRaises((ValueError, OSError)):
                        report.read_planned_matrix_fixture(root, digest)

    @unittest.skipUnless(hasattr(os, "O_NOFOLLOW") and hasattr(os, "O_NONBLOCK"), "bounded fixture reader")
    def test_fixture_reader_refuses_symlink_and_hardlink_outside_root(self):
        for hard in (False, True):
            with self.subTest(hard=hard), tempfile.TemporaryDirectory() as tmp:
                parent = Path(tmp).resolve()
                root = parent / "fixture"
                root.mkdir()
                _, digest = self.write_fixture(root, self.sample(100, "cold", 1))
                log = root / "100-cold-01.log"
                outside = parent / "outside"
                log.rename(outside)
                if hard:
                    os.link(outside, log)
                else:
                    log.symlink_to(outside)
                with self.assertRaises(ValueError):
                    report.read_planned_matrix_fixture(root, digest)



class PilotOracleFixtureContract(unittest.TestCase):
    def setUp(self):
        self.samples = [row(kind="smoke", outcome="smoke_only", state=state) for state in report.SMOKE_PHASES]
        self.manifest = {
            "schema": 1, "identity": {key: self.samples[0][key] for key in report.PILOT_IDENTITY},
            "fixture_sha": self.samples[0]["fixture_sha"], "candidate_run_id": "1" * 64,
            "clean_run_ids": {"cold": "2" * 64, "warm": "3" * 64},
            "config_sha": "4" * 64, "toolchain_sha": "5" * 64, "oracle_version": "synthetic-fixture-v1",
        }
        self.receipts = []
        for sample in self.samples:
            state = sample["state"]
            clean_pdf = ("6" if state == "cold" else "7") * 64
            source = sample["source_fingerprint_sha"]
            clean_run_id = self.manifest["clean_run_ids"][state]
            owners = {
                "candidate": {"role": "candidate", "run_id": self.manifest["candidate_run_id"], "state": state, "source_sha": source, "pdf_sha": sample["pdf_sha"], "generation": sample["display_generation"]},
                "clean": {"role": "clean", "run_id": clean_run_id, "state": state, "source_sha": source, "pdf_sha": clean_pdf, "generation": None},
            }
            checks = {check: {role: {"owner": dict(owner), "bytes": f"synthetic:{state}:{check}".encode()} for role, owner in owners.items()} for check in report.ORACLE_CHECKS}
            self.receipts.append({"state": state, "clean_run_id": clean_run_id, "clean_exit": 0, "clean_pages": 3, "clean_source_sha": source, "clean_pdf_sha": clean_pdf, "checks": checks, **{key: self.manifest[key] for key in ("config_sha", "toolchain_sha", "oracle_version")}})

    def evaluate(self, manifest=None, samples=None, receipts=None, candidate_exit=0):
        return report.pilot_oracle_fixture_contract(self.manifest if manifest is None else manifest, self.samples if samples is None else samples, candidate_exit, self.receipts if receipts is None else receipts)

    def test_complete_fixture_has_bound_bytes_but_no_real_claim(self):
        result = self.evaluate()
        self.assertTrue(result["metadata_complete"])
        self.assertFalse(result["complete"])
        self.assertIsNone(result["timing_ms"])
        self.assertEqual([p["state"] for p in result["phases"]], ["cold", "warm"])
        for phase in result["phases"]:
            self.assertEqual(set(phase["checks"]), set(report.ORACLE_CHECKS))
            for check, hashes in phase["checks"].items():
                expected = hashlib.sha256(f'synthetic:{phase["state"]}:{check}'.encode()).hexdigest()
                self.assertEqual(hashes, {"candidate": expected, "clean": expected})

    def test_missing_unsupported_mismatched_and_oversized_check(self):
        check = report.ORACLE_CHECKS[0]
        for mode in ("missing", "extra", "missing_role", "empty", "oversized", "different"):
            with self.subTest(mode=mode), self.assertRaises(ValueError):
                receipts = copy.deepcopy(self.receipts)
                checks = receipts[0]["checks"]
                if mode == "missing":
                    del checks[check]
                elif mode == "extra":
                    checks["unknown"] = checks[check]
                elif mode == "missing_role":
                    del checks[check]["clean"]
                else:
                    checks[check]["clean"]["bytes"] = {"empty": b"", "oversized": b"x" * (report.PILOT_CHECK_BYTES + 1), "different": b"different"}[mode]
                self.evaluate(receipts=receipts)

    def test_rejects_stale_cross_phase_and_swapped_comparison_owners(self):
        check = report.ORACLE_CHECKS[0]
        for role, key, value in (("candidate", "generation", 1), ("candidate", "source_sha", "c" * 64), ("candidate", "role", "clean"), ("clean", "run_id", "2" * 64), ("clean", "state", "cold"), ("clean", "pdf_sha", "6" * 64)):
            with self.subTest(role=role, key=key), self.assertRaises(ValueError):
                receipts = copy.deepcopy(self.receipts)
                receipts[1]["checks"][check][role]["owner"][key] = value
                self.evaluate(receipts=receipts)
        receipts = copy.deepcopy(self.receipts)
        receipts[0]["checks"][check]["candidate"]["owner"] = receipts[0]["checks"][check]["clean"]["owner"]
        with self.assertRaises(ValueError):
            self.evaluate(receipts=receipts)

    def test_rejects_incomplete_pair_config_source_or_failed_exit(self):
        for manifest in (dict(self.manifest, clean_run_ids={"cold": "1" * 64, "warm": "3" * 64}), dict(self.manifest, config_sha="0" * 64)):
            with self.assertRaises(ValueError):
                self.evaluate(manifest=manifest)
        for key, value in (("clean_pages", 2), ("clean_exit", 1), ("clean_exit", False), ("clean_source_sha", "0" * 64), ("toolchain_sha", "0" * 64), ("oracle_version", "wrong")):
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.evaluate(receipts=[dict(self.receipts[0], **{key: value}), self.receipts[1]])
        with self.assertRaises(ValueError):
            self.evaluate(candidate_exit=124)
        with self.assertRaises(ValueError):
            self.evaluate(candidate_exit=False)
        with self.assertRaises(ValueError):
            report.pilot_oracle_fixture_contract(self.manifest, None, 0, self.receipts)
        with self.assertRaises(ValueError):
            report.pilot_oracle_fixture_contract(self.manifest, self.samples, 0, {"cold": 1, "warm": 2})
        with self.assertRaises(ValueError):
            self.evaluate(samples=self.samples[:1])
        with self.assertRaises(ValueError):
            self.evaluate(receipts=self.receipts[:1])
        with self.assertRaises(ValueError):
            self.evaluate(samples=list(reversed(self.samples)))
        with self.assertRaises(ValueError):
            self.evaluate(samples=[self.samples[0], dict(self.samples[1], display_generation=1)])



class PilotTextReceiptReader(unittest.TestCase):
    def setUp(self):
        self.manifest = {"schema": 1, "build_sha": "a" * 40, "fixture_sha": "b" * 64, "toolchain_sha": "c" * 64, "config_sha": "d" * 64,
                         "expected_source_sha": {"cold": "1" * 64, "warm": "2" * 64}, "expected_text_sha": {}}
        self.receipts = []
        for i, state in enumerate(report.SMOKE_PHASES, 1):
            edit = "FAC-EDIT-ALPHA" + ("Z" if state == "warm" else "")
            text = f"FAC-PAGE-001 {edit}\fFAC-PAGE-002\fFAC-PAGE-003 Generated Reference\f"
            sha = hashlib.sha256(text.encode()).hexdigest()
            self.manifest["expected_text_sha"][state] = sha
            artifact = {"source_sha": self.manifest["expected_source_sha"][state], "pages": 3, "text": text, "text_sha": sha}
            self.receipts.append({"schema": 1, "scope": "text_only_not_qualified", "state": state,
                                  **{k: self.manifest[k] for k in ("build_sha", "fixture_sha", "toolchain_sha", "config_sha")},
                                  "candidate": {**artifact, "run_id": "e" * 64, "pdf_sha": f"{i + 10:064x}", "generation": i, "app_fingerprint_sha": f"{i + 20:064x}"},
                                  "clean": {**artifact, "run_id": f"{i + 30:064x}", "pdf_sha": f"{i + 40:064x}", "exit": 0},
                                  "unverified": list(report.PILOT_TEXT_UNVERIFIED), "complete": False, "timing_ms": None})

    def evidence(self, receipts=None, log=None, status=b"0\n"):
        if log is None:
            receipts = self.receipts if receipts is None else receipts
            log = ("test module::pilot ... " + "\n".join(report.PILOT_TEXT_PREFIX + json.dumps(r) for r in receipts) + "\n").encode()
        return dict(self.manifest, log_sha=hashlib.sha256(log).hexdigest(), status_sha=hashlib.sha256(status).hexdigest()), log, status

    def test_valid_receipt_pair_remains_partial(self):
        manifest, log, status = self.evidence()
        result = report.pilot_text_receipt_report(manifest, log, status)
        self.assertTrue(result["receipt_pair_verified"])
        self.assertFalse(result["complete"])
        self.assertEqual(result["qualified"], 0)
        self.assertIsNone(result["timing_ms"])
        self.assertEqual([r["state"] for r in result["phases"]], ["cold", "warm"])
        self.assertEqual(result["phases"][1]["text_sha"], manifest["expected_text_sha"]["warm"])

    def test_missing_extra_duplicate_malformed_failed_or_wrong_hash(self):
        _, valid_log, _ = self.evidence()
        cases = [self.evidence(receipts=self.receipts[:1]), self.evidence(receipts=self.receipts + self.receipts[:1]),
                 self.evidence(receipts=list(reversed(self.receipts))), self.evidence(status=b"124\n"),
                 self.evidence(log=valid_log + b"FAC0_SAMPLE {}\n"),
                 self.evidence(log=valid_log + b'FAC0_PILOT_TEXT_RECEIPT {"schema":1,"schema":1}\n'),
                 self.evidence(log=b"FAC0_PILOT_TEXT_RECEIPT invalid\n")]
        valid = self.evidence()
        cases.extend([(dict(valid[0], log_sha="0" * 64), valid[1], valid[2]),
                      (dict(valid[0], status_sha="0" * 64), valid[1], valid[2])])
        for manifest, log, status in cases:
            with self.subTest(receipt_count=log.count(report.PILOT_TEXT_PREFIX.encode()), status=status), self.assertRaises(ValueError):
                report.pilot_text_receipt_report(manifest, log, status)

    def test_rejects_wrong_owners_generation_scope_source_and_text(self):
        for role, key, value in (("candidate", "run_id", "f" * 64), ("clean", "run_id", self.receipts[0]["clean"]["run_id"]),
                                 ("candidate", "generation", 1), ("candidate", "generation", True),
                                 ("candidate", "app_fingerprint_sha", self.receipts[0]["candidate"]["app_fingerprint_sha"]),
                                 ("candidate", "pdf_sha", self.receipts[0]["candidate"]["pdf_sha"]),
                                 ("clean", "exit", 1), ("clean", "exit", False), ("clean", "source_sha", "0" * 64),
                                 ("clean", "text_sha", "0" * 64), ("clean", "text", "wrong"), ("clean", "text", "x" * (report.PILOT_CHECK_BYTES + 1))):
            receipts = copy.deepcopy(self.receipts)
            receipts[1][role][key] = value
            with self.subTest(role=role, key=key), self.assertRaises(ValueError):
                report.pilot_text_receipt_report(*self.evidence(receipts=receipts))
        for key, value in (("complete", True), ("timing_ms", 0), ("unverified", []), ("config_sha", "0" * 64)):
            receipts = copy.deepcopy(self.receipts)
            receipts[1][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                report.pilot_text_receipt_report(*self.evidence(receipts=receipts))

    @unittest.skipUnless(hasattr(os, "O_NOFOLLOW") and hasattr(os, "O_NONBLOCK"), "bounded pilot reader")
    def test_actual_three_files_manifest_digest_and_flat_root(self):
        for mode in ("valid", "missing", "extra", "bad_manifest", "changed_log", "link", "hardlink"):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as tmp:
                parent = Path(tmp).resolve()
                root = parent / "fixture"
                root.mkdir()
                manifest, log, status = self.evidence()
                data = json.dumps(manifest).encode()
                digest = hashlib.sha256(data).hexdigest()
                (root / "manifest.json").write_bytes(data)
                (root / "pilot.log").write_bytes(log)
                (root / "pilot.exit").write_bytes(status)
                if mode == "valid":
                    result = report.read_pilot_text_fixture(root, digest)
                    self.assertEqual(result["manifest_sha"], digest)
                    self.assertEqual(result["qualified"], 0)
                    continue
                if mode == "missing":
                    (root / "pilot.exit").unlink()
                elif mode == "extra":
                    (root / "extra").write_bytes(b"extra")
                elif mode == "bad_manifest":
                    digest = "0" * 64
                elif mode == "changed_log":
                    (root / "pilot.log").write_bytes(log + b"changed")
                else:
                    outside = parent / "outside"
                    (root / "pilot.log").rename(outside)
                    if mode == "link":
                        (root / "pilot.log").symlink_to(outside)
                    else:
                        os.link(outside, root / "pilot.log")
                with self.assertRaises((ValueError, OSError)):
                    report.read_pilot_text_fixture(root, digest)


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
