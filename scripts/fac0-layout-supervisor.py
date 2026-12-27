"""Pure in-lifetime admission contract; no IO runner, compiler or capture call.

Observed bytes/identities must be independently obtained by a future reviewed
supervisor from checked handles, not taken from producer JSON. Fake inputs do
not attest execution. A validated ACK never qualifies a benchmark or full PDF.
"""
import importlib.util
import json
from pathlib import Path
import re
import zlib


def _module(name, filename):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(filename))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


layout = _module("fac0_layout", "fac0-layout-contract.py")
fixtures = _module("fac0_fixtures", "fac0-fixtures.py")
require, digest, valid_sha = layout.require, layout.digest, layout.valid_sha
PHASES = ("cold", "warm")
ROLES = ("candidate", "clean")
JOBS = ("geometry", "positions", "page1", "page2", "page3")
ADMISSION = "layout-capture-admission.json"
REQUESTS = {phase: f"layout-{phase}-request.json" for phase in PHASES}
ACKS = {phase: f"layout-{phase}-ack.json" for phase in PHASES}
MAX_JSON = 64 * 1024
FIXTURE_NAME = re.compile(r"fac0-fixture-[a-z0-9_]{8}\Z")
SNAPSHOT_NAME = re.compile(r"pho-fac0-layout-[A-Za-z0-9]{8,48}\Z")
OUTPUT_NAME = re.compile(r"pho-fac0-capture-(cold|warm)-[A-Za-z0-9]{8,48}\Z")
SOURCE_NAMES = ("chapters/ch001.tex", "images/grid.png", "main.tex", "pho-typeset.toml", "refs.bib", "shared.tex")
CAPTURE_CHECKS = ("page_count_order_boxes", "page_text_positions", "page_rasters")
OUTPUT_NAMES = {"capture-manifest.json", "result.json", *(f"{role}-{job}.{suffix}" for role in ROLES for job in JOBS for suffix in ("stdout", "stderr", "json"))}


def fields(obj, names, message):
    require(type(obj) is dict and set(obj) == set(names), message)


def integer(value, minimum=0):
    return type(value) is int and minimum <= value <= 2**64 - 1


def json_object(data):
    layout.bounded(data, MAX_JSON, "protocol JSON")
    def unique(pairs):
        out = {}
        for key, value in pairs:
            require(key not in out, "duplicate JSON key")
            out[key] = value
        return out
    def invalid(_):
        raise ValueError("non-finite JSON number")
    try:
        result = json.loads(data.decode("utf-8"), object_pairs_hook=unique, parse_constant=invalid)
    except (UnicodeError, RecursionError) as error:
        raise ValueError("invalid protocol JSON") from error
    require(type(result) is dict, "protocol JSON must be an object")
    return result


def canonical_json(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def source_sha(material):
    fields(material, SOURCE_NAMES, "wrong fixed source list")
    members = []
    for name in SOURCE_NAMES:
        content = layout.bounded(material[name], fixtures.MAX_FILE_BYTES, "source")
        members.append({"path": name, "bytes": len(content), "sha256": digest(content)})
    # serde_json's sorted object keys in the producer, fixed member order.
    return digest(canonical_json(members))


def expected_fixture():
    cold = fixtures.material("latex", 3)
    require(set(cold) == set(SOURCE_NAMES), "generator source list changed")
    warm = dict(cold)
    chapter = SOURCE_NAMES[0]
    require(b"FAC-EDIT-ALPHA," in cold[chapter], "fixed warm marker absent")
    warm[chapter] = cold[chapter].replace(b"FAC-EDIT-ALPHA,", b"FAC-EDIT-ALPHAZ,", 1)
    manifest = {"schema": fixtures.SCHEMA, "generator": fixtures.GENERATOR, "seed": "fixed-formula-v1", "png_zlib": zlib.ZLIB_VERSION,
                "engine": "latex", "requested_pages": 3, "fixture_kind": "smoke",
                "files": [{"path": name, "bytes": len(cold[name]), "sha256": digest(cold[name])} for name in SOURCE_NAMES]}
    raw = (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode("utf-8")
    return {"cold": cold, "warm": warm}, raw


def admission_expected(build_sha, toolchain_sha, challenge):
    require(type(build_sha) is str and re.fullmatch(r"[0-9a-f]{40}", build_sha), "invalid reviewed build SHA")
    require(valid_sha(toolchain_sha), "missing independent toolchain evidence")
    fields(challenge, PHASES, "challenge phases")
    require(all(valid_sha(challenge[p]) for p in PHASES) and challenge["cold"] != challenge["warm"], "invalid phase challenge")
    material, manifest = expected_fixture()
    return {"schema": 1, "scope": "private_layout_capture_admission", "build_sha": build_sha, "fixture_sha": digest(manifest),
            "config_sha": digest(material["cold"]["pho-typeset.toml"]), "toolchain_sha": toolchain_sha,
            "expected_source_sha": {p: source_sha(material[p]) for p in PHASES}, "challenge": dict(challenge)}


def private_root(root, uid, pattern):
    fields(root, ("name", "dev", "ino", "uid", "mode"), "invalid root identity fields")
    require(type(root["name"]) is str and pattern.fullmatch(root["name"]) is not None, "wrong fixed root basename")
    require(all(integer(root[k], 1) for k in ("dev", "ino", "uid")) and root["uid"] == uid and type(root["mode"]) is int and root["mode"] == 0o700,
            "unowned/invalid private root")
    return (root["dev"], root["ino"])


def pdf_observation(value, uid):
    fields(value, ("dev", "ino", "uid", "mode", "nlink", "mtime_ns", "ctime_ns", "bytes"), "wrong PDF observation fields")
    require(integer(value["dev"], 1) and integer(value["ino"], 1) and integer(value["uid"], 1) and value["uid"] == uid
            and type(value["mode"]) is int and 0 <= value["mode"] <= 0o777 and value["mode"] & 0o077 == 0 and type(value["nlink"]) is int and value["nlink"] == 1
            and integer(value["mtime_ns"]) and integer(value["ctime_ns"]), "unowned PDF observation")
    raw = layout.bounded(value["bytes"], layout.MAX_PDF, "PDF")
    require(raw.startswith(b"%PDF-"), "PDF header absent")
    return (value["dev"], value["ino"]), raw


def _phase_request(admission_raw, expected, request_raw, observed, uid):
    admission = json_object(admission_raw)
    require(admission == expected and type(admission["schema"]) is int, "independent admission mismatch")
    request = json_object(request_raw)
    fields(request, ("schema", "scope", "state", "challenge", "admission_sha", "build_sha", "fixture_sha", "config_sha", "toolchain_sha", "expected_source_sha", *ROLES, "snapshot_root"), "invalid request fields")
    phase = request["state"]
    require(type(request["schema"]) is int and request["schema"] == 1 and request["scope"] == "private_layout_capture_request" and phase in PHASES, "wrong request schema/phase")
    require(request["admission_sha"] == digest(admission_raw) and request["challenge"] == expected["challenge"][phase]
            and request["expected_source_sha"] == expected["expected_source_sha"][phase], "request not admitted")
    for key in ("build_sha", "fixture_sha", "config_sha", "toolchain_sha"):
        require(request[key] == expected[key], "request identity mismatch")
    fields(observed, ("snapshot_root", "snapshot_names", "output_root", "output_names", *ROLES), "missing independent observation")
    require(integer(uid, 1), "actual namespace UID must be nonroot")
    snapshot_id = private_root(observed["snapshot_root"], uid, SNAPSHOT_NAME)
    require(private_root(request["snapshot_root"], uid, SNAPSHOT_NAME) == snapshot_id and request["snapshot_root"] == observed["snapshot_root"], "snapshot root claim differs")
    require(type(observed["snapshot_names"]) is list and sorted(observed["snapshot_names"]) == ["candidate.pdf", "clean.pdf"], "snapshot must contain exactly two files")
    output_id = private_root(observed["output_root"], uid, OUTPUT_NAME)
    require(OUTPUT_NAME.fullmatch(observed["output_root"]["name"]).group(1) == phase and output_id != snapshot_id and observed["output_names"] == [], "output root not separate and empty")
    material, manifest = expected_fixture()
    file_ids, fixture_ids, pdf_sha = set(), set(), {}
    for role in ROLES:
        side, actual = request[role], observed[role]
        common = ("run_id", "fixture_name", "source_sha_before", "source_sha_after", "pdf_sha_before", "pdf_sha_after")
        extra = ("build_id", "generation", "f01", "app_fingerprint_sha", "pages") if role == "candidate" else ("exit",)
        fields(side, (*common, *extra), "wrong request role fields")
        fields(actual, ("fixture_root", "project_root", "manifest", "sources", "original", "copy"), "missing independently observed role")
        fixture_id = private_root(actual["fixture_root"], uid, FIXTURE_NAME)
        project_id = private_root(actual["project_root"], uid, re.compile(r"project\Z"))
        require(fixture_id != project_id and not ({fixture_id, project_id} & fixture_ids) and not ({fixture_id, project_id} & {snapshot_id, output_id}), "shared fixture/project ownership")
        fixture_ids.update((fixture_id, project_id))
        name = actual["fixture_root"]["name"]
        require(side["fixture_name"] == name and side["run_id"] == digest(name.encode("ascii")), "fixture name/run identity mismatch")
        require(actual["manifest"] == manifest and actual["sources"] == material[phase] and source_sha(actual["sources"]) == request["expected_source_sha"]
                and side["source_sha_before"] == side["source_sha_after"] == request["expected_source_sha"], "fixture source or manifest mismatch")
        original_id, original = pdf_observation(actual["original"], uid)
        copy_id, copied = pdf_observation(actual["copy"], uid)
        require(original_id != copy_id and not ({original_id, copy_id} & file_ids) and original == copied, "original/copy ownership or bytes differ")
        file_ids.update((original_id, copy_id))
        require(actual["copy"]["mode"] == 0o600 and digest(original) == side["pdf_sha_before"] == side["pdf_sha_after"], "PDF claim differs from actual bytes")
        pdf_sha[role] = digest(original)
        if role == "candidate":
            require(integer(side["build_id"], 1) and integer(side["generation"], 1) and side["f01"] == "Complete" and valid_sha(side["app_fingerprint_sha"])
                    and type(side["pages"]) is int and side["pages"] == 3, "missing typed producer evidence")
        else:
            require(type(side["exit"]) is int and side["exit"] == 0, "clean build not successful")
    require(request["candidate"]["run_id"] != request["clean"]["run_id"], "shared run IDs")
    return request, {"schema": 1, "state": phase, "admission_sha": digest(admission_raw), "request_sha": digest(request_raw),
                     "root_dev": snapshot_id[0], "root_ino": snapshot_id[1], "output_dev": output_id[0], "output_ino": output_id[1], "pdf_sha": pdf_sha}


def capture_manifest(admission_raw, expected, request_raw, observed, uid, tools):
    """Pure expected manifest from independent observations, never opens paths."""
    _, manifest = _phase_request(admission_raw, expected, request_raw, observed, uid)
    return {**manifest, "tools": layout.tool_identity(tools)}


def _job_expected(job, argv):
    require(type(argv) is list and all(type(x) is str for x in argv), "bad captured argv")
    if job == "geometry":
        tool, args, index, cap = "pdfinfo", ["-f", "1", "-l", "3", "-box"], 6, layout.MAX_INFO
    elif job == "positions":
        tool, args, index, cap = "pdftotext", ["-f", "1", "-l", "3", "-bbox-layout", "-enc", "UTF-8"], 8, layout.MAX_XML
    else:
        page = job[-1]
        tool, args, index, cap = "pdftoppm", ["-f", page, "-l", page, "-r", str(layout.DPI), "-cropbox", "-singlefile"], 9, layout.MAX_PPM
    require(len(argv) == index + (2 if job == "positions" else 1) and argv[:index] == [layout.TOOLS[tool], *args]
            and re.fullmatch(r"/proc/self/fd/[0-9]{1,10}", argv[index]) is not None and (job != "positions" or argv[-1] == "-"), "wrong fixed capture command")
    return tool, cap


def validate_outputs(manifest, outputs):
    """Validate independently read exact output bytes; never use success claim alone."""
    fields(outputs, OUTPUT_NAMES, "missing/extra capture output")
    require(json_object(outputs["capture-manifest.json"]) == manifest, "capture manifest mismatch")
    result = json_object(outputs["result.json"])
    expected = {"scope": "partial_layout_capture_only", "manifest_sha": layout.digest_value(manifest), "complete": False,
                "qualified": 0, "timing_ms": None, "unverified": layout.UNVERIFIED, "capture_status": "partial_layout_bytes_match",
                "check_execution": {**{k: "PARTIAL_CAPTURE_ONLY" for k in CAPTURE_CHECKS}, **{k: "NOT_RUN" for k in layout.UNVERIFIED}}}
    require(result == expected and type(result["qualified"]) is int and result["complete"] is False, "capture is not partial-success result")
    layouts = {}
    for role in ROLES:
        pieces = {}
        for job in JOBS:
            stem = role + "-" + job
            receipt = json_object(outputs[stem + ".json"])
            fields(receipt, ("role", "job", "tool", "argv", "tool_sha", "pdf_sha_before", "pdf_sha_after", "actual_exit", "failure", "stdout_bytes", "stderr_bytes", "stdout_sha", "stderr_sha"), "wrong tool receipt fields")
            tool, cap = _job_expected(job, receipt["argv"])
            data = layout.bounded(outputs[stem + ".stdout"], cap, "captured stdout")
            err = outputs[stem + ".stderr"]
            require(type(err) is bytes and not err and type(receipt["actual_exit"]) is int and receipt["actual_exit"] == 0 and receipt["failure"] is None
                    and receipt["role"] == role and receipt["job"] == job and receipt["tool"] == tool and receipt["tool_sha"] == manifest["tools"][tool]["sha256"]
                    and receipt["pdf_sha_before"] == receipt["pdf_sha_after"] == manifest["pdf_sha"][role]
                    and type(receipt["stdout_bytes"]) is int and receipt["stdout_bytes"] == len(data) and receipt["stdout_sha"] == digest(data)
                    and type(receipt["stderr_bytes"]) is int and receipt["stderr_bytes"] == 0 and receipt["stderr_sha"] == digest(err), "raw tool receipt mismatch/failure")
            pieces[job] = data
        geo = layout.parse_geometry(pieces["geometry"])
        layouts[role] = (geo, layout.parse_positions(pieces["positions"], geo, manifest["state"]), [layout.parse_raster(pieces[f"page{n}"], g) for n, g in enumerate(geo, 1)])
    require(layouts["candidate"] == layouts["clean"], "partial layout bytes differ")
    return {"capture_manifest_sha": digest(outputs["capture-manifest.json"]), "result_sha": digest(outputs["result.json"])}


def observation_receipt(observed, manifest, uid):
    """Canonical, independently observed bytes/identity summary; retain raw separately."""
    roles = {}
    for role in ROLES:
        side = observed[role]
        files = {}
        for name in ("original", "copy"):
            values = side[name]
            raw = values["bytes"]
            files[name] = {**{k: v for k, v in values.items() if k != "bytes"}, "length": len(raw), "sha256": digest(raw)}
        roles[role] = {"fixture_root": side["fixture_root"], "project_root": side["project_root"], "manifest_sha": digest(side["manifest"]),
                       "source_sha": source_sha(side["sources"]), "pdfs": files}
    return {"schema": 1, "scope": "independent_layout_observation", "actual_uid": uid, "phase": manifest["state"],
            "snapshot_root": observed["snapshot_root"], "output_root": observed["output_root"], "admission_sha": manifest["admission_sha"],
            "request_sha": manifest["request_sha"], "tools": manifest["tools"], "roles": roles}


def _observed_dir_ids(observed):
    def pair(root):
        return (root["dev"], root["ino"])
    candidate = tuple(pair(observed["candidate"][key]) for key in ("fixture_root", "project_root"))
    fresh = frozenset((pair(observed["snapshot_root"]), pair(observed["output_root"]),
                       *(pair(observed["clean"][key]) for key in ("fixture_root", "project_root"))))
    require(len(fresh) == 4 and len(set(candidate)) == 2 and not (fresh & set(candidate)), "overlapping directory identities")
    return candidate, fresh


class SupervisorContract:
    """One request/ACK per live phase; caller must supply independent observations.

    This is pure state, not a runner. Failed or interrupted instances are not
    reused. There is no path execution, timeout mechanism or filesystem cleanup.
    Pinned input state is serialized immutable bytes; callers receive detached
    manifest/receipt objects. The independently pinned tool provenance is fixed
    at admission, not accepted from a mutable later request.
    """
    def __init__(self, expected, admission_raw, uid, tools):
        require(integer(uid, 1), "nonroot namespace owner required")
        require(expected == admission_expected(expected["build_sha"], expected["toolchain_sha"], expected["challenge"]) and type(expected["schema"]) is int
                and json_object(admission_raw) == expected and type(json_object(admission_raw)["schema"]) is int, "admission mismatch")
        self._expected = canonical_json(expected)
        self._tools = canonical_json(layout.tool_identity(tools))
        self._admission_raw, self._uid = admission_raw, uid
        self._pending, self._previous, self._failed = None, None, False
        self._candidate_ids, self._fresh_ids = None, frozenset()
        self._count = 0

    def request(self, request_raw, observed, tools):
        try:
            require(not self._failed and self._pending is None and self._count < 2, "request duplicate or after terminal")
            expected, pinned_tools = json_object(self._expected), json_object(self._tools)
            require(canonical_json(layout.tool_identity(tools)) == self._tools, "capture tool provenance changed")
            request, _ = _phase_request(self._admission_raw, expected, request_raw, observed, self._uid)
            require(request["state"] == PHASES[self._count], "request out of sequence")
            candidate_ids, fresh_ids = _observed_dir_ids(observed)
            if self._previous:
                previous = json_object(self._previous)
                require(request["candidate"]["run_id"] == previous["candidate"]["run_id"] and request["clean"]["run_id"] not in (previous["candidate"]["run_id"], previous["clean"]["run_id"])
                        and request["candidate"]["generation"] > previous["candidate"]["generation"] and request["candidate"]["build_id"] != previous["candidate"]["build_id"]
                        and request["expected_source_sha"] != previous["expected_source_sha"] and request["snapshot_root"] != previous["snapshot_root"], "warm ownership/generation not advanced")
                require(candidate_ids == self._candidate_ids and not (fresh_ids & self._fresh_ids), "warm candidate identity changed or phase roots overlap")
            manifest = capture_manifest(self._admission_raw, expected, request_raw, observed, self._uid, pinned_tools)
            receipt = observation_receipt(observed, manifest, self._uid)
            manifest_raw, receipt_raw = canonical_json(manifest), canonical_json(receipt)
            self._pending = (request_raw, manifest_raw, receipt_raw, candidate_ids, fresh_ids)
            return json_object(manifest_raw), json_object(receipt_raw)
        except (ValueError, TypeError, KeyError):
            self._failed = True
            raise

    def acknowledge(self, ack_raw, outputs, observed_admission_raw, observed_after, capture_completed, tools_after):
        try:
            require(not self._failed and self._pending is not None and capture_completed is True, "capture did not finish successfully")
            request_raw, manifest_raw, receipt_raw, candidate_ids, fresh_ids = self._pending
            request, manifest = json_object(request_raw), json_object(manifest_raw)
            require(observed_admission_raw == self._admission_raw and canonical_json(layout.tool_identity(tools_after)) == self._tools, "admission or independently observed tools changed before ACK")
            require(type(observed_after["output_names"]) is list and len(observed_after["output_names"]) == len(OUTPUT_NAMES)
                    and set(observed_after["output_names"]) == OUTPUT_NAMES, "actual output inventory incomplete")
            after = {**observed_after, "output_names": []}
            _, post_manifest = _phase_request(self._admission_raw, json_object(self._expected), request_raw, after, self._uid)
            require({**post_manifest, "tools": json_object(self._tools)} == manifest
                    and _observed_dir_ids(after) == (candidate_ids, fresh_ids)
                    and canonical_json(observation_receipt(after, manifest, self._uid)) == receipt_raw, "observed input/root identity changed before ACK")
            proof = validate_outputs(manifest, outputs)
            ack = json_object(ack_raw)
            expected = {"schema": 1, "scope": "private_layout_capture_ack", "state": request["state"], "challenge": request["challenge"],
                        "admission_sha": manifest["admission_sha"], "request_sha": manifest["request_sha"], "status": "partial_layout_bytes_match",
                        **proof, "observed_admission_sha": digest(receipt_raw)}
            require(len({expected[k] for k in ("observed_admission_sha", "capture_manifest_sha", "result_sha")}) == 3, "aliased success receipt digests")
            require(type(ack["schema"]) is int and ack == expected, "invalid or failed ACK")
            self._previous, self._candidate_ids = request_raw, candidate_ids
            self._fresh_ids = self._fresh_ids | fresh_ids
            self._pending = None
            self._count += 1
        except (ValueError, TypeError, KeyError):
            self._failed = True
            raise

    def abort(self):
        self._failed = True

    def finish(self, producer_exit):
        require(not self._failed and self._pending is None and self._count == 2 and type(producer_exit) is int and producer_exit == 0, "incomplete producer/capture sequence")
        return {"scope": "partial_layout_contract_only", "execution": "NOT_RUN", "complete": False, "qualified": 0, "timing_ms": None,
                "unverified": list(layout.UNVERIFIED)}
