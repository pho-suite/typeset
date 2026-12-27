#!/usr/bin/env python3
"""Pure synthetic handoff tests. No process, filesystem or PDF capture runs."""
import copy
import importlib.util
from pathlib import Path
import sys
import stat
from types import SimpleNamespace
import unittest

sys.dont_write_bytecode = True


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(file))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


s = load("supervisor", "fac0-layout-supervisor.py")
bytes_fixture = load("layout_test_fixture", "test-fac0-layout-contract.py")
capture = load("capture_prep_only", "fac0-layout-capture.py")
UID = 1001
TOOLS = {name: {"path": path, "sha256": str(i + 1) * 64, "version": "synthetic only"} for i, (name, path) in enumerate(s.layout.TOOLS.items())}
EXPECTED = s.admission_expected("a" * 40, "b" * 64, {"cold": "c" * 64, "warm": "d" * 64})
ADMISSION = s.canonical_json(EXPECTED)


def root(name, ino):
    return {"name": name, "dev": 11, "ino": ino, "uid": UID, "mode": 0o700}


def pdf(data, ino):
    return {"dev": 11, "ino": ino, "uid": UID, "mode": 0o600, "nlink": 1, "mtime_ns": 10, "ctime_ns": 11, "bytes": data}


def phase_data(phase):
    warm = phase == "warm"
    n = 100 if warm else 0
    material, manifest = s.expected_fixture()
    obs = {"snapshot_root": root("pho-fac0-layout-" + ("warm0001" if warm else "cold0001"), 10 + n),
           "snapshot_names": ["candidate.pdf", "clean.pdf"], "output_root": root(f"pho-fac0-capture-{phase}-abcdefgh", 11 + n), "output_names": []}
    request = {"schema": 1, "scope": "private_layout_capture_request", "state": phase, "challenge": EXPECTED["challenge"][phase],
               "admission_sha": s.digest(ADMISSION), "expected_source_sha": EXPECTED["expected_source_sha"][phase],
               **{k: EXPECTED[k] for k in ("build_sha", "fixture_sha", "config_sha", "toolchain_sha")}, "snapshot_root": copy.deepcopy(obs["snapshot_root"])}
    for role in s.ROLES:
        is_candidate = role == "candidate"
        # Candidate fixture ownership persists across phases; clean fixture is distinct.
        i = 20 if is_candidate else 30 + n
        name = "fac0-fixture-candidate" if is_candidate else "fac0-fixture-" + ("warm0001" if warm else "cold0001")
        if is_candidate:
            name = "fac0-fixture-cand0001"
        data = f"%PDF-1.4\nsynthetic {role} {phase}\n".encode()
        obs[role] = {"fixture_root": root(name, i), "project_root": root("project", i + 1), "manifest": manifest,
                     "sources": dict(material[phase]), "original": pdf(data, i + 2 + (n if is_candidate else 0)), "copy": pdf(data, i + 3 + (n if is_candidate else 0))}
        side = {"fixture_name": name, "run_id": s.digest(name.encode()), "source_sha_before": request["expected_source_sha"], "source_sha_after": request["expected_source_sha"],
                "pdf_sha_before": s.digest(data), "pdf_sha_after": s.digest(data)}
        if is_candidate:
            side.update({"build_id": 2 + n, "generation": 3 + n, "f01": "Complete", "app_fingerprint_sha": "e" * 64, "pages": 3})
        else:
            side["exit"] = 0
        request[role] = side
    return request, obs


def outputs_fixture(manifest):
    pieces = {"geometry": bytes_fixture.geometry(), "positions": bytes_fixture.positions(manifest["state"]),
              **{f"page{n}": bytes_fixture.raster(n) for n in (1, 2, 3)}}
    out = {"capture-manifest.json": s.canonical_json(manifest)}
    for role in s.ROLES:
        for job in s.JOBS:
            if job == "geometry":
                tool, args = "pdfinfo", ["-f", "1", "-l", "3", "-box", "/proc/self/fd/7"]
            elif job == "positions":
                tool, args = "pdftotext", ["-f", "1", "-l", "3", "-bbox-layout", "-enc", "UTF-8", "/proc/self/fd/7", "-"]
            else:
                page = job[-1]
                tool, args = "pdftoppm", ["-f", page, "-l", page, "-r", "96", "-cropbox", "-singlefile", "/proc/self/fd/7"]
            stem = role + "-" + job
            data = pieces[job]
            out[stem + ".stdout"], out[stem + ".stderr"] = data, b""
            out[stem + ".json"] = s.canonical_json({"role": role, "job": job, "tool": tool, "argv": [s.layout.TOOLS[tool], *args],
                "tool_sha": TOOLS[tool]["sha256"], "pdf_sha_before": manifest["pdf_sha"][role], "pdf_sha_after": manifest["pdf_sha"][role],
                "actual_exit": 0, "failure": None, "stdout_bytes": len(data), "stderr_bytes": 0, "stdout_sha": s.digest(data), "stderr_sha": s.digest(b"")})
    out["result.json"] = s.canonical_json({"scope": "partial_layout_capture_only", "manifest_sha": s.layout.digest_value(manifest), "complete": False,
            "qualified": 0, "timing_ms": None, "unverified": s.layout.UNVERIFIED, "capture_status": "partial_layout_bytes_match",
            "check_execution": {**{k: "PARTIAL_CAPTURE_ONLY" for k in s.CAPTURE_CHECKS}, **{k: "NOT_RUN" for k in s.layout.UNVERIFIED}}})
    return out


def prepared(supervisor, phase):
    req, obs = phase_data(phase)
    manifest, receipt = supervisor.request(s.canonical_json(req), obs, TOOLS)
    out = outputs_fixture(manifest)
    after = copy.deepcopy(obs)
    after["output_names"] = sorted(out)
    ack = {"schema": 1, "scope": "private_layout_capture_ack", "state": phase, "challenge": req["challenge"], "admission_sha": manifest["admission_sha"],
           "request_sha": manifest["request_sha"], "status": "partial_layout_bytes_match", "capture_manifest_sha": s.digest(out["capture-manifest.json"]),
           "result_sha": s.digest(out["result.json"]), "observed_admission_sha": s.digest(s.canonical_json(receipt))}
    return ack, out, after


class Supervisor(unittest.TestCase):
    def new(self):
        return s.SupervisorContract(EXPECTED, ADMISSION, UID, TOOLS)

    def test_two_ordered_live_phases_still_not_run(self):
        controller = self.new()
        for phase in s.PHASES:
            ack, out, after = prepared(controller, phase)
            self.assertEqual(set(out), s.OUTPUT_NAMES)
            self.assertEqual(len(out), 32)
            controller.acknowledge(s.canonical_json(ack), out, ADMISSION, after, True, TOOLS)
        self.assertEqual(controller.finish(0), {"scope": "partial_layout_contract_only", "execution": "NOT_RUN", "complete": False,
            "qualified": 0, "timing_ms": None, "unverified": s.layout.UNVERIFIED})

    def test_independent_admission_and_strict_json(self):
        for raw in (b'{"schema":1,"schema":1}', b'{"schema":true}', ADMISSION.replace(b'"schema":1', b'"schema":true')):
            with self.subTest(raw=raw[:30]), self.assertRaises(ValueError):
                s.SupervisorContract(EXPECTED, raw, UID, TOOLS)
        with self.assertRaises(ValueError):
            s.SupervisorContract(EXPECTED, ADMISSION, 0, TOOLS)
        wrong = copy.deepcopy(EXPECTED)
        wrong["expected_source_sha"]["cold"] = "0" * 64
        with self.assertRaises(ValueError):
            s.SupervisorContract(wrong, s.canonical_json(wrong), UID, TOOLS)

    def test_request_refuses_mismatched_observation_or_generic_fields(self):
        for name in ("path", "source", "pdf", "inode", "extra", "uid", "root", "role", "generation"):
            req, obs = phase_data("cold")
            if name == "path": req["candidate"]["fixture_name"] = "/tmp/unknown"
            if name == "source": obs["clean"]["sources"]["main.tex"] += b"changed"
            if name == "pdf": obs["candidate"]["copy"]["bytes"] += b"changed"
            if name == "inode": obs["candidate"]["copy"]["ino"] = obs["candidate"]["original"]["ino"]
            if name == "extra": obs["snapshot_names"].append("capture")
            if name == "uid": obs["snapshot_root"]["uid"] = 0
            if name == "root": obs["output_root"]["ino"] = obs["snapshot_root"]["ino"]
            if name == "role": req["clean"]["argv"] = ["arbitrary"]
            if name == "generation": req["candidate"]["generation"] = True
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.new().request(s.canonical_json(req), obs, TOOLS)

    def test_reorder_duplicate_and_abort_are_terminal(self):
        c = self.new()
        req, obs = phase_data("warm")
        with self.assertRaises(ValueError): c.request(s.canonical_json(req), obs, TOOLS)
        with self.assertRaises(ValueError): c.finish(0)
        c = self.new()
        req, obs = phase_data("cold")
        c.request(s.canonical_json(req), obs, TOOLS)
        with self.assertRaises(ValueError): c.request(s.canonical_json(req), obs, TOOLS)
        c = self.new()
        c.abort()
        with self.assertRaises(ValueError): c.request(s.canonical_json(req), obs, TOOLS)

    def test_ack_wrong_digest_status_partial_or_post_change(self):
        for name in ("challenge", "status", "result_sha", "observed_admission_sha", "missing", "extra", "tool", "changed", "timeout", "admission"):
            c = self.new(); ack, out, after = prepared(c, "cold")
            complete, admission = True, ADMISSION
            if name in ("challenge", "result_sha", "observed_admission_sha"): ack[name] = "0" * 64
            if name == "status": ack[name] = "NOT_RUN"
            if name == "missing": out.pop("clean-page1.stdout")
            if name == "extra": out["unknown"] = b"extra"
            if name == "tool":
                receipt = s.json_object(out["candidate-geometry.json"]); receipt["actual_exit"] = 1
                out["candidate-geometry.json"] = s.canonical_json(receipt)
            if name == "changed": after["clean"]["copy"]["ino"] += 200
            if name == "timeout": complete = False
            if name == "admission": admission += b"\n"
            with self.subTest(name=name), self.assertRaises(ValueError):
                c.acknowledge(s.canonical_json(ack), out, admission, after, complete, TOOLS)
            with self.assertRaises(ValueError): c.finish(0)

    def test_warm_new_generation_and_exit_required(self):
        c = self.new(); ack, out, after = prepared(c, "cold")
        c.acknowledge(s.canonical_json(ack), out, ADMISSION, after, True, TOOLS)
        with self.assertRaises(ValueError): c.finish(0)
        req, obs = phase_data("warm"); req["candidate"]["generation"] = 3
        with self.assertRaises(ValueError): c.request(s.canonical_json(req), obs, TOOLS)
        c = self.new()
        for phase in s.PHASES:
            ack, out, after = prepared(c, phase)
            c.acknowledge(s.canonical_json(ack), out, ADMISSION, after, True, TOOLS)
        for exit_status in (None, True, 101):
            with self.assertRaises(ValueError): c.finish(exit_status)


    def test_pinned_state_no_mutable_aliases(self):
        expected, tools = copy.deepcopy(EXPECTED), copy.deepcopy(TOOLS)
        c = s.SupervisorContract(expected, ADMISSION, UID, tools)
        expected["challenge"]["cold"] = "0" * 64
        tools["pdfinfo"]["sha256"] = "0" * 64
        req, obs = phase_data("cold")
        manifest, receipt = c.request(s.canonical_json(req), obs, TOOLS)
        out = outputs_fixture(manifest)
        after = copy.deepcopy(obs); after["output_names"] = sorted(out)
        ack = {"schema": 1, "scope": "private_layout_capture_ack", "state": "cold", "challenge": req["challenge"], "admission_sha": manifest["admission_sha"],
               "request_sha": manifest["request_sha"], "status": "partial_layout_bytes_match", "capture_manifest_sha": s.digest(out["capture-manifest.json"]),
               "result_sha": s.digest(out["result.json"]), "observed_admission_sha": s.digest(s.canonical_json(receipt))}
        manifest["tools"]["pdfinfo"]["sha256"] = "0" * 64
        receipt["roles"]["candidate"]["pdfs"]["copy"]["sha256"] = "0" * 64
        obs["snapshot_root"]["ino"] = 999
        c.acknowledge(s.canonical_json(ack), out, ADMISSION, after, True, TOOLS)
        req, obs = phase_data("warm")
        with self.assertRaises(ValueError): c.request(s.canonical_json(req), obs, tools)

    def test_warm_independent_directory_identity_and_cross_overlap(self):
        for mutation in ("candidate", "project", "snapshot", "output", "clean", "cross"):
            c = self.new(); ack, out, after = prepared(c, "cold")
            c.acknowledge(s.canonical_json(ack), out, ADMISSION, after, True, TOOLS)
            req, obs = phase_data("warm")
            if mutation == "candidate": obs["candidate"]["fixture_root"]["ino"] = 900
            if mutation == "project": obs["candidate"]["project_root"]["ino"] = 901
            if mutation == "snapshot": obs["snapshot_root"]["ino"] = req["snapshot_root"]["ino"] = 10
            if mutation == "output": obs["output_root"]["ino"] = 11
            if mutation == "clean": obs["clean"]["project_root"]["ino"] = 31
            if mutation == "cross": obs["output_root"]["ino"] = 10
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                c.request(s.canonical_json(req), obs, TOOLS)

    def test_post_capture_tool_change_and_success_looking_result_refused(self):
        for change in ("tool", "capture_failed", "aliased_acks"):
            c = self.new(); ack, out, after = prepared(c, "cold")
            tools = copy.deepcopy(TOOLS); success = True
            if change == "tool": tools["pdfinfo"]["version"] = "changed"
            if change == "capture_failed": success = False
            if change == "aliased_acks": ack["result_sha"] = ack["capture_manifest_sha"]
            with self.subTest(change=change), self.assertRaises(ValueError):
                c.acknowledge(s.canonical_json(ack), out, ADMISSION, after, success, tools)
            with self.assertRaises(ValueError): c.finish(0)

    def test_pure_root_and_output_pre_post_metadata_validation(self):
        def meta(ino, mode, uid=UID, nlink=1):
            return SimpleNamespace(st_dev=11, st_ino=ino, st_mode=mode, st_uid=uid, st_nlink=nlink)
        first, second = meta(10, stat.S_IFDIR | 0o700), meta(11, stat.S_IFDIR | 0o700)
        manifest = {"root_dev": 11, "root_ino": 10, "output_dev": 11, "output_ino": 11}
        capture._check_root_pair(first, first, second, second, manifest, UID)
        for wrong in (meta(11, stat.S_IFDIR | 0o755), meta(11, stat.S_IFDIR | 0o700, 0), meta(10, stat.S_IFDIR | 0o700)):
            with self.assertRaises(ValueError): capture._check_root_pair(first, first, second, wrong, manifest, UID)
        good = meta(100, stat.S_IFREG | 0o600)
        names = s.OUTPUT_NAMES - {"result.json"}
        rows = [(name, good) for name in names]
        capture._check_output_members(rows, names, UID)
        capture._check_output_members(rows + [("result.json", good)], s.OUTPUT_NAMES, UID)
        for bad in (meta(100, stat.S_IFLNK | 0o600), meta(100, stat.S_IFREG | 0o644), meta(100, stat.S_IFREG | 0o600, 0), meta(100, stat.S_IFREG | 0o600, nlink=2)):
            with self.assertRaises(ValueError): capture._check_output_members(rows + [("result.json", bad)], s.OUTPUT_NAMES, UID)
        with self.assertRaises(ValueError): capture._check_output_members(rows, s.OUTPUT_NAMES, UID)
        with self.assertRaises(ValueError): capture._check_output_members(rows + [("unknown", good)], names, UID)


if __name__ == "__main__":
    unittest.main()
