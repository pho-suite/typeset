"""Private fixed-fixture Poppler capture preparation. No CLI or caller yet.

Source-only: the actual offline runner and F01 artifact handoff must be
reviewed separately. This helper cannot attest compilation or qualify timing.
Only fixed caller-owned PDF copies, never a live document or arbitrary input.
"""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import selectors
import signal
import stat
import subprocess
import time


_spec = importlib.util.spec_from_file_location("_fac0_layout_contract", Path(__file__).with_name("fac0-layout-contract.py"))
_layout = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_layout)

ROLES = ("candidate", "clean")
MAX_TOOL = 32 * 1024 * 1024
MAX_STDERR = 64 * 1024
COMMAND_SECONDS = 15
REAP_SECONDS = 3
TOTAL_SECONDS = 180
ROOT_NAME = re.compile(r"pho-fac0-layout-[A-Za-z0-9]{8,48}\Z")
OUTPUT_NAME = re.compile(r"pho-fac0-capture-(cold|warm)-[A-Za-z0-9]{8,48}\Z")
JOBS = ("geometry", "positions", "page1", "page2", "page3")


def _require(ok, message):
    if not ok:
        raise ValueError(message)


def _identity(meta):
    return (meta.st_dev, meta.st_ino, meta.st_mode, meta.st_uid, meta.st_nlink, meta.st_size, meta.st_mtime_ns, meta.st_ctime_ns)


def _read_regular(fd, meta, cap):
    _require(stat.S_ISREG(meta.st_mode) and 0 < meta.st_size <= cap, "not a bounded regular input")
    data = bytearray()
    while len(data) < meta.st_size:
        chunk = os.pread(fd, min(64 * 1024, meta.st_size - len(data)), len(data))
        _require(chunk, "short input read")
        data.extend(chunk)
    _require(_identity(os.fstat(fd)) == _identity(meta), "input changed while reading")
    return bytes(data)


def _tool_snapshot(name, expected):
    # The separately reviewed runner must mount system tools read-only and
    # independently verify their version. Path/hash checks here are not a
    # replacement for that isolation or version receipt.
    path = _layout.TOOLS[name]
    before = os.lstat(path)
    _require(stat.S_ISREG(before.st_mode) and before.st_uid == 0 and before.st_mode & 0o022 == 0 and before.st_mode & 0o111, "untrusted tool file metadata")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC)
    try:
        opened = os.fstat(fd)
        _require(_identity(opened) == _identity(before), "tool replaced before open")
        data = _read_regular(fd, opened, MAX_TOOL)
        _require(_identity(os.lstat(path)) == _identity(opened), "tool replaced during read")
        _require(hashlib.sha256(data).hexdigest() == expected["sha256"], "tool digest mismatch")
        return _identity(opened)
    finally:
        os.close(fd)


def _pdf_snapshot(root_fd, role, fd):
    name = role + ".pdf"
    before = os.fstat(fd)
    _require(before.st_uid == os.getuid() and before.st_nlink == 1 and before.st_mode & 0o077 == 0, "PDF input is not private and singly owned")
    _require(_identity(os.stat(name, dir_fd=root_fd, follow_symlinks=False)) == _identity(before), "PDF name or identity changed")
    data = _read_regular(fd, before, _layout.MAX_PDF)
    _require(data.startswith(b"%PDF-"), "not a PDF fixture")
    _require(_identity(os.stat(name, dir_fd=root_fd, follow_symlinks=False)) == _identity(before), "PDF changed during snapshot")
    return _identity(before), _layout.digest(data)


def _exclusive_file(dir_fd, name):
    return os.fdopen(os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600, dir_fd=dir_fd), "wb")


def _json_receipt(dir_fd, name, value):
    with _exclusive_file(dir_fd, name) as output:
        output.write(json.dumps(value, sort_keys=True, indent=2).encode("utf-8") + b"\n")
        output.flush()
        os.fsync(output.fileno())


def _job(job, fd):
    # No caller-provided executable, arguments or PDF path. Poppler reads
    # an inherited descriptor of the fixed private input, not its mutable name.
    pdf = f"/proc/self/fd/{fd}"
    if job == "geometry":
        return "pdfinfo", ["-f", "1", "-l", "3", "-box", pdf], _layout.MAX_INFO
    if job == "positions":
        return "pdftotext", ["-f", "1", "-l", "3", "-bbox-layout", "-enc", "UTF-8", pdf, "-"], _layout.MAX_XML
    _require(job in JOBS[2:], "unknown fixed capture job")
    page = job[-1]
    return "pdftoppm", ["-f", page, "-l", page, "-r", str(_layout.DPI), "-cropbox", "-singlefile", pdf], _layout.MAX_PPM


def _kill_reap(child):
    # Child is not yet reaped; the private process group is not reused.
    try:
        os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    return child.wait(timeout=REAP_SECONDS)


def _capture_job(root_fd, output_fd, role, job, pdf_fd, pdf_pin, tools, overall_deadline):
    _require(role in ROLES and job in JOBS, "unknown fixed capture slot")
    _require(_pdf_snapshot(root_fd, role, pdf_fd) == pdf_pin, "PDF changed before capture")
    name, args, stdout_cap = _job(job, pdf_fd)
    tool_pin = _tool_snapshot(name, tools[name])
    argv = [_layout.TOOLS[name], *args]
    stem = role + "-" + job
    data = {"stdout": bytearray(), "stderr": bytearray()}
    limits = {"stdout": stdout_cap, "stderr": MAX_STDERR}
    actual_exit, reason = None, "not_started"
    child = None
    reaped = False
    deadline = min(overall_deadline, time.monotonic() + COMMAND_SECONDS)
    _require(time.monotonic() < deadline, "capture deadline exhausted")
    with _exclusive_file(output_fd, stem + ".stdout") as out, _exclusive_file(output_fd, stem + ".stderr") as err:
        files = {"stdout": out, "stderr": err}
        try:
            os.lseek(pdf_fd, 0, os.SEEK_SET)
            private_dir = f"/proc/self/fd/{root_fd}"
            child = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                     shell=False, close_fds=True, pass_fds=(pdf_fd, root_fd), start_new_session=True,
                                     cwd=private_dir, env={"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "HOME": private_dir, "TMPDIR": private_dir})
            reason = None
            with selectors.DefaultSelector() as selector:
                for stream, pipe in (("stdout", child.stdout), ("stderr", child.stderr)):
                    os.set_blocking(pipe.fileno(), False)
                    selector.register(pipe, selectors.EVENT_READ, stream)
                while selector.get_map() and reason is None:
                    left = deadline - time.monotonic()
                    if left <= 0:
                        reason = "timeout"
                        break
                    for key, _ in selector.select(min(left, 0.25)):
                        stream = key.data
                        room = limits[stream] - len(data[stream])
                        chunk = os.read(key.fileobj.fileno(), min(64 * 1024, room + 1))
                        if not chunk:
                            selector.unregister(key.fileobj)
                            continue
                        accepted = chunk[:room]
                        files[stream].write(accepted)
                        data[stream].extend(accepted)
                        if len(chunk) > room:
                            reason = stream + "_limit"
                            break
            if reason is None:
                try:
                    actual_exit = child.wait(timeout=max(0, deadline - time.monotonic()))
                    reaped = True
                except subprocess.TimeoutExpired:
                    reason = "timeout"
        except OSError:
            reason = "spawn_or_capture_io_failed"
        finally:
            if child is not None:
                if not reaped:
                    try:
                        actual_exit = _kill_reap(child)
                    except (OSError, subprocess.TimeoutExpired):
                        reason = "reap_incomplete"
                child.stdout.close()
                child.stderr.close()
            for output in files.values():
                output.flush()
                os.fsync(output.fileno())
    if reason is None and actual_exit != 0:
        reason = "nonzero_exit"
    if reason is None and data["stderr"]:
        reason = "stderr_nonempty"
    receipt = {"role": role, "job": job, "tool": name, "argv": argv, "tool_sha": tools[name]["sha256"],
               "pdf_sha_before": pdf_pin[1], "actual_exit": actual_exit, "failure": reason,
               "stdout_bytes": len(data["stdout"]), "stderr_bytes": len(data["stderr"]),
               "stdout_sha": _layout.digest(data["stdout"]), "stderr_sha": _layout.digest(data["stderr"])}
    try:
        after = _pdf_snapshot(root_fd, role, pdf_fd)
        receipt["pdf_sha_after"] = after[1]
        _require(after == pdf_pin and _tool_snapshot(name, tools[name]) == tool_pin, "tool or PDF changed during capture")
    except (ValueError, OSError):
        receipt["failure"] = "input_or_tool_changed"
    _json_receipt(output_fd, stem + ".json", receipt)
    _require(receipt["failure"] is None and actual_exit == 0 and not data["stderr"], "capture failed or emitted diagnostics")
    return bytes(data["stdout"])


def capture_private_layout_fixture(root, output_root, manifest, expected_manifest_sha):
    """Private source-only entry for separately approved capture of two copies.

    The caller must independently pin the manifest and run inside a verified
    offline immutable-tool sandbox with an outer process/resource watchdog.
    This function does not accept F01 authority or a source path, and never
    invokes a compiler, builds a project or claims actual PDF equivalence.
    """
    fields = {"schema", "state", "root_dev", "root_ino", "output_dev", "output_ino", "admission_sha", "request_sha", "pdf_sha", "tools"}
    _require(type(manifest) is dict and set(manifest) == fields and type(manifest["schema"]) is int and manifest["schema"] == 1, "invalid capture manifest")
    _require(manifest["state"] in ("cold", "warm") and _layout.valid_sha(expected_manifest_sha) and _layout.digest_value(manifest) == expected_manifest_sha, "unpinned capture manifest")
    _require(type(manifest["pdf_sha"]) is dict and set(manifest["pdf_sha"]) == set(ROLES) and all(_layout.valid_sha(v) for v in manifest["pdf_sha"].values()), "invalid expected PDF digests")
    _require(all(_layout.valid_sha(manifest[k]) for k in ("admission_sha", "request_sha")), "missing request binding")
    tools = _layout.tool_identity(manifest["tools"])
    _require(os.name == "posix" and os.getuid() != 0 and Path("/proc/self/fd").is_dir(), "unsupported capture platform")
    root = Path(root)
    _require(root.parent == Path("/tmp") and ROOT_NAME.fullmatch(root.name) and root.resolve(strict=True) == root, "not a fixed canonical private fixture root")
    output_root = Path(output_root)
    output_match = OUTPUT_NAME.fullmatch(output_root.name)
    _require(output_root.parent == Path("/tmp") and output_match is not None and output_match.group(1) == manifest["state"]
             and output_root.resolve(strict=True) == output_root and output_root != root, "not a fixed separate phase output root")
    root_fd = os.open(root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    pdf_fds = {}
    output_fd = None
    try:
        root_meta = os.fstat(root_fd)
        _require(stat.S_ISDIR(root_meta.st_mode) and root_meta.st_uid == os.getuid() and stat.S_IMODE(root_meta.st_mode) == 0o700, "fixture root is not private")
        _require(all(type(manifest[k]) is int for k in ("root_dev", "root_ino")) and (root_meta.st_dev, root_meta.st_ino) == (manifest["root_dev"], manifest["root_ino"]), "fixture root identity mismatch")
        with os.scandir(root_fd) as entries:
            _require({entry.name for entry in entries} == {role + ".pdf" for role in ROLES}, "fixture root has missing or extra files")
        pins = {}
        for role in ROLES:
            fd = os.open(role + ".pdf", os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=root_fd)
            pdf_fds[role] = fd
            pins[role] = _pdf_snapshot(root_fd, role, fd)
            _require(pins[role][1] == manifest["pdf_sha"][role], "unexpected PDF fixture digest")
        _require(pins[ROLES[0]][0][:2] != pins[ROLES[1]][0][:2], "PDF copies share identity")
        for name in tools:
            _tool_snapshot(name, tools[name])
        output_fd = os.open(output_root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
        output_meta = os.fstat(output_fd)
        _require(stat.S_ISDIR(output_meta.st_mode) and output_meta.st_uid == os.getuid() and stat.S_IMODE(output_meta.st_mode) == 0o700
                 and _identity(os.lstat(output_root)) == _identity(output_meta), "capture directory identity mismatch")
        _require(all(type(manifest[k]) is int for k in ("output_dev", "output_ino"))
                 and (output_meta.st_dev, output_meta.st_ino) == (manifest["output_dev"], manifest["output_ino"])
                 and (output_meta.st_dev, output_meta.st_ino) != (root_meta.st_dev, root_meta.st_ino), "capture root not independently pinned")
        with os.scandir(output_fd) as entries:
            _require(next(entries, None) is None, "capture output root is not empty")
        _json_receipt(output_fd, "capture-manifest.json", manifest)
        layout_checks = ("page_count_order_boxes", "page_text_positions", "page_rasters")
        result = {"scope": "partial_layout_capture_only", "manifest_sha": expected_manifest_sha, "complete": False,
                  "qualified": 0, "timing_ms": None, "unverified": _layout.UNVERIFIED.copy(), "capture_status": "failed",
                  "check_execution": {name: "NOT_RUN" for name in (*layout_checks, *_layout.UNVERIFIED)}}
        deadline = time.monotonic() + TOTAL_SECONDS
        try:
            layouts = {}
            for role in ROLES:
                pieces = {job: _capture_job(root_fd, output_fd, role, job, pdf_fds[role], pins[role], tools, deadline) for job in JOBS}
                geometry = _layout.parse_geometry(pieces["geometry"])
                positions = _layout.parse_positions(pieces["positions"], geometry, manifest["state"])
                rasters = [_layout.parse_raster(pieces[f"page{n}"], geo) for n, geo in enumerate(geometry, 1)]
                layouts[role] = (geometry, positions, rasters)
            _require(layouts["candidate"] == layouts["clean"], "partial layout mismatch")
            for role in ROLES:
                _require(_pdf_snapshot(root_fd, role, pdf_fds[role]) == pins[role], "PDF changed after capture")
            named = os.lstat(root)
            _require((named.st_dev, named.st_ino, named.st_mode) == (root_meta.st_dev, root_meta.st_ino, root_meta.st_mode), "fixture root changed")
            named_output = os.lstat(output_root)
            _require((named_output.st_dev, named_output.st_ino, named_output.st_mode) == (output_meta.st_dev, output_meta.st_ino, output_meta.st_mode), "capture directory replaced")
            with os.scandir(root_fd) as entries:
                _require({entry.name for entry in entries} == {"candidate.pdf", "clean.pdf"}, "fixture root changed during capture")
            expected_names = {"capture-manifest.json", *(f"{role}-{job}.{suffix}" for role in ROLES for job in JOBS for suffix in ("stdout", "stderr", "json"))}
            with os.scandir(output_fd) as entries:
                for entry in entries:
                    _require(entry.name in expected_names and entry.is_file(follow_symlinks=False), "unexpected capture output")
                    expected_names.remove(entry.name)
            _require(not expected_names, "missing capture output")
            result["capture_status"] = "partial_layout_bytes_match"
            for name in layout_checks:
                result["check_execution"][name] = "PARTIAL_CAPTURE_ONLY"
            return result
        finally:
            _json_receipt(output_fd, "result.json", result)
            if result["capture_status"] == "partial_layout_bytes_match":
                expected_names = {"capture-manifest.json", "result.json", *(f"{role}-{job}.{suffix}" for role in ROLES for job in JOBS for suffix in ("stdout", "stderr", "json"))}
                with os.scandir(output_fd) as entries:
                    for entry in entries:
                        _require(entry.name in expected_names and entry.is_file(follow_symlinks=False), "unexpected final capture output")
                        meta = entry.stat(follow_symlinks=False)
                        _require(meta.st_uid == os.getuid() and meta.st_nlink == 1 and stat.S_IMODE(meta.st_mode) == 0o600, "unowned capture output")
                        expected_names.remove(entry.name)
                _require(not expected_names, "missing final capture output")
                _require((os.lstat(output_root).st_dev, os.lstat(output_root).st_ino) == (output_meta.st_dev, output_meta.st_ino), "capture output root changed")
                with os.scandir(root_fd) as entries:
                    _require({entry.name for entry in entries} == {"candidate.pdf", "clean.pdf"}, "snapshot root did not remain exact two")
    finally:
        for fd in pdf_fds.values():
            os.close(fd)
        if output_fd is not None:
            os.close(output_fd)
        os.close(root_fd)
