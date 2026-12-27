#!/usr/bin/env python3
"""Pure P1a contract for bounded Poppler bytes; no file I/O or subprocess.

Actual capture belongs to a separately reviewed, pinned, offline ignored pilot.
Calling this with synthetic or supplied output cannot attest its origin.
"""

from decimal import Decimal
import hashlib
import json
import re
import xml.etree.ElementTree as ET

PAGES = 3
DPI = 96
MAX_PDF = 8 * 1024 * 1024
MAX_XML = 1024 * 1024
MAX_INFO = 64 * 1024
MAX_PPM = 4 * 1024 * 1024
MAX_WORDS = 10_000
MAX_GROUPS = 10_000
MAX_WORD_BYTES = 256
BOXES = ("MediaBox", "CropBox", "BleedBox", "TrimBox", "ArtBox")
TOOLS = {name: "/usr/bin/" + name for name in ("pdfinfo", "pdftotext", "pdftoppm")}
UNVERIFIED = ["references_numbering_links", "synctex_anchors", "normalized_diagnostics"]
NUMBER = re.compile(r"[+-]?[0-9]{1,6}(?:\.[0-9]{1,8})?\Z")
HEX = re.compile(r"[0-9a-f]{64}\Z")
DOCTYPE = b'<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">'
NS = "{http://www.w3.org/1999/xhtml}"


def require(ok, what):
    if not ok:
        raise ValueError(what)


def bounded(data, limit, what):
    require(type(data) is bytes and 0 < len(data) <= limit, what + " bytes")
    return data


def digest(data):
    return hashlib.sha256(data).hexdigest()


def digest_value(value):
    return digest(json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8"))


def scalar(text):
    require(type(text) is str and NUMBER.fullmatch(text) is not None, "invalid finite decimal")
    value = Decimal(text)
    require(value.is_finite() and abs(value) <= 10_000, "coordinate limit")
    return value


def canonical(value):
    if value == 0:
        return "0"
    return format(value.normalize(), "f")


def rectangle(values):
    require(len(values) == 4, "box cardinality")
    coords = [scalar(x) for x in values]
    require(coords[0] < coords[2] and coords[1] < coords[3], "empty/inverted box")
    return coords


def parse_geometry(data):
    """pdfinfo -f 1 -l 3 -box: all five effective boxes plus size/rotation.

    Nonzero rotation is not supported by this fixed unrotated fixture contract.
    All output geometry lines are mandatory; metadata is not geometry evidence.
    """
    text = bounded(data, MAX_INFO, "pdfinfo").decode("utf-8", errors="strict")
    require("\x00" not in text and "\r" not in text, "unexpected pdfinfo control bytes")
    count = None
    pages = [{} for _ in range(PAGES)]
    field_order = {}
    header = re.compile(r"^Page\s+([0-9]+)\s+(size|rot|" + "|".join(BOXES) + r"):\s*(.*?)\s*$")
    for line in text.splitlines():
        if line.startswith("Pages:"):
            value = line.split(":", 1)[1].strip()
            require(count is None and value == str(PAGES), "missing/duplicate/wrong page count")
            count = PAGES
            continue
        if not re.match(r"^Page\s+\d", line):
            continue
        match = header.fullmatch(line)
        require(match is not None, "unknown page geometry record")
        page, field, raw = match.groups()
        require(page in {"1", "2", "3"}, "foreign page")
        one = pages[int(page) - 1]
        require(field not in one, "duplicate page field")
        require(int(page) == field_order.get(field, 0) + 1, "unordered page field")
        field_order[field] = int(page)
        if field == "rot":
            require(raw == "0", "unsupported rotation for fixed fixture")
            one[field] = 0
        elif field == "size":
            size = re.fullmatch(r"([^ ]+)\s+x\s+([^ ]+)\s+pts(?:\s+\([^()\r\n]{1,32}\))?", raw)
            require(size is not None, "invalid page size")
            dimensions = [scalar(v) for v in size.groups()]
            require(all(v > 0 for v in dimensions), "invalid page extent")
            one[field] = [canonical(v) for v in dimensions]
        else:
            one[field] = [canonical(v) for v in rectangle(raw.split())]
    require(count == PAGES, "missing page count")
    for page in pages:
        require(set(page) == {"size", "rot", *BOXES}, "missing page geometry")
        crop = [Decimal(v) for v in page["CropBox"]]
        media = [Decimal(v) for v in page["MediaBox"]]
        require(media[0] <= crop[0] < crop[2] <= media[2] and media[1] <= crop[1] < crop[3] <= media[3], "crop outside media")
        # Two printed decimal precisions may differ; this is only an internal
        # consistency check. Candidate/clean canonical equality is exact.
        require(all(abs(Decimal(s) - c) <= Decimal("0.05") for s, c in zip(page["size"], (crop[2] - crop[0], crop[3] - crop[1]))), "inconsistent page size")
    return pages


def tag(name):
    return NS + name


def text_only_whitespace(element):
    require(not (element.text or "").strip() and not (element.tail or "").strip(), "unexpected container text")


def children(element, child_name):
    text_only_whitespace(element)
    values = list(element)
    require(values and len(values) <= MAX_GROUPS and all(x.tag == tag(child_name) for x in values), "missing/unknown positioned text group")
    return values


def text_box(element, extent):
    fields = ("xMin", "yMin", "xMax", "yMax")
    require(set(element.attrib) == set(fields), "unknown/missing positioned box fields")
    coords = rectangle([element.attrib[k] for k in fields])
    require(0 <= coords[0] < coords[2] <= extent[0] and 0 <= coords[1] < coords[3] <= extent[1], "position outside page")
    return [canonical(v) for v in coords]


def marker_tokens(text, prefix):
    # The fixed fixture uses ASCII marker tokens. Match every occurrence of a
    # reserved prefix, including malformed/foreign suffixes, not just expected
    # substrings. Boundary checks prevent an embedded token from counting.
    hits = []
    for match in re.finditer(re.escape(prefix) + r"[A-Za-z0-9_-]*", text):
        before = text[match.start() - 1] if match.start() else ""
        after = text[match.end()] if match.end() < len(text) else ""
        require(not (before.isalnum() or before in ("_", "-")) and not (after.isalnum() or after in ("_", "-")), "embedded fixture marker")
        hits.append(match.group())
    return hits


def parse_positions(data, geometry, state):
    """pdftotext -bbox-layout XML: ordered hierarchy of exact positioned words.

    Accept only Poppler's fixed external XHTML declaration, strip it before
    parsing, and reject all other declarations/DOCTYPE/entity definitions.
    No external lookup. Unknown layout shapes fail closed.
    """
    raw = bounded(data, MAX_XML, "bbox XHTML")
    require(raw.count(DOCTYPE) <= 1, "duplicate doctype")
    if DOCTYPE in raw:
        before, after = raw.split(DOCTYPE, 1)
        require(before.strip() in (b"", b'<?xml version="1.0" encoding="UTF-8"?>') and after.lstrip().startswith(b"<html"), "misplaced doctype")
        raw = before + after
    # Permit the exact optional XML prolog, not arbitrary processing
    # instructions that ElementTree would otherwise silently discard.
    stripped = raw.lstrip()
    prolog = b'<?xml version="1.0" encoding="UTF-8"?>'
    if stripped.startswith(prolog):
        stripped = stripped[len(prolog):]
    require(b"<!" not in stripped and b"<?" not in stripped and b"\x00" not in stripped, "unsupported markup declaration")
    try:
        root = ET.fromstring(raw.decode("utf-8", errors="strict"))
    except ET.ParseError as exc:
        raise ValueError("invalid bbox XHTML") from exc
    require(root.tag == tag("html") and not root.attrib, "unexpected XHTML root")
    text_only_whitespace(root)
    root_children = list(root)
    require([e.tag for e in root_children] == [tag("head"), tag("body")], "unexpected XHTML shape")
    head, body = root_children
    require(len(head) <= 32 and not head.attrib and len(body) == 1 and not body.attrib and body[0].tag == tag("doc"), "unexpected XHTML body")
    text_only_whitespace(body)
    doc = body[0]
    require(not doc.attrib, "unexpected doc attrs")
    page_elements = children(doc, "page")
    require(len(page_elements) == PAGES, "wrong positioned page count")
    result = []
    for page_no, (page, geo) in enumerate(zip(page_elements, geometry), 1):
        require(set(page.attrib) == {"width", "height"}, "unexpected positioned page attrs")
        extent = [scalar(page.attrib[k]) for k in ("width", "height")]
        require(all(v > 0 for v in extent) and all(abs(a - Decimal(b)) <= Decimal("0.05") for a, b in zip(extent, geo["size"])), "positioned page extent mismatch")
        flows, words = [], []
        for flow in children(page, "flow"):
            require(not flow.attrib, "unexpected flow attrs")
            blocks = []
            for block in children(flow, "block"):
                lines = []
                for line in children(block, "line"):
                    positioned = []
                    for word in children(line, "word"):
                        # A word is text, not markup; never discard order or whitespace.
                        string = word.text or ""
                        require(not list(word) and not (word.tail or "").strip(), "nested word markup")
                        require(string and string.strip() == string and len(string.encode("utf-8")) <= MAX_WORD_BYTES, "empty/oversize word")
                        require(not any(ord(c) < 32 for c in string), "word control byte")
                        words.append(string)
                        require(len(words) <= MAX_WORDS, "word count limit")
                        positioned.append([text_box(word, extent), string])
                    lines.append([text_box(line, extent), positioned])
                blocks.append([text_box(block, extent), lines])
            flows.append(blocks)
        joined = " ".join(words)
        require(marker_tokens(joined, "FAC-PAGE-") == [f"FAC-PAGE-{page_no:03d}"] and "??" not in joined, "missing/duplicate/foreign page marker or unresolved text")
        expected_edit = "FAC-EDIT-ALPHAZ" if state == "warm" and page_no == 1 else "FAC-EDIT-ALPHA"
        require(marker_tokens(joined, "FAC-EDIT-") == [expected_edit], "missing/duplicate/foreign edit marker or wrong phase/page")
        result.append({"size": [canonical(v) for v in extent], "flows": flows})
    return result


def parse_raster(data, geometry):
    """pdftoppm at 96 DPI, one P6 raster per page, no driver metadata equality.

    The fixed pilot accepts only plain 8-bit RGB PPM with a bounded simple
    header. An unfamiliar header/format is unsupported, not a matching page.
    Exactly the pixel bytes after the header are hashed; no strip/rstrip.
    """
    raw = bounded(data, MAX_PPM, "PPM")
    match = re.match(rb"\AP6\n([1-9][0-9]{0,3}) ([1-9][0-9]{0,3})\n255\n", raw)
    require(match is not None, "unsupported PPM header")
    width, height = [int(v) for v in match.groups()]
    require(width <= 2000 and height <= 2000, "raster dimension limit")
    pixels = raw[match.end():]
    require(len(pixels) == width * height * 3, "truncated/extra raster pixels")
    expected = [Decimal(v) * DPI / 72 for v in geometry["size"]]
    require(all(abs(Decimal(a) - b) <= 1 for a, b in zip((width, height), expected)), "raster extent does not match fixed DPI")
    return width, height, pixels


def valid_sha(value):
    return type(value) is str and HEX.fullmatch(value) is not None


def actual_bytes(record, limit, label):
    require(type(record) is dict and set(record) == {"exit", "stdout", "stderr"}, "invalid captured output record")
    require(type(record["exit"]) is int and record["exit"] == 0, "nonzero tool status")
    require(type(record["stderr"]) is bytes and not record["stderr"], "unexpected tool stderr")
    return bounded(record["stdout"], limit, label)


def tool_identity(value):
    require(type(value) is dict and set(value) == set(TOOLS), "missing/unknown tool")
    for name, item in value.items():
        require(type(item) is dict and set(item) == {"path", "sha256", "version"}, "invalid tool identity")
        require(item["path"] == TOOLS[name] and valid_sha(item["sha256"]), "unpinned tool identity")
        version = item["version"]
        require(type(version) is str and 0 < len(version.encode("utf-8")) <= 256 and not any(ord(c) < 32 for c in version), "invalid tool version")
    return value


def side_contract(side, role, expected_source, state):
    fields = {"role", "run_id", "source_sha_before", "source_sha_after", "pdf_sha_before", "pdf_sha_after", "pdf_bytes", "generation", "build_id", "f01", "tools", "outputs"}
    require(type(side) is dict and set(side) == fields and side["role"] == role and valid_sha(side["run_id"]), "invalid side identity")
    require(side["source_sha_before"] == expected_source == side["source_sha_after"], "changed/wrong source identity")
    pdf = bounded(side["pdf_bytes"], MAX_PDF, "PDF")
    require(pdf.startswith(b"%PDF-") and digest(pdf) == side["pdf_sha_before"] == side["pdf_sha_after"], "changed/wrong PDF identity")
    if role == "candidate":
        require(all(type(side[k]) is int and side[k] > 0 for k in ("generation", "build_id")) and side["f01"] == "Complete", "missing accepted candidate identity")
    else:
        require(side["generation"] is None and side["build_id"] is None and side["f01"] is None, "clean is not app publication")
    tools = tool_identity(side["tools"])
    captures = side["outputs"]
    require(type(captures) is dict and set(captures) == {"geometry", "positions", "rasters"}, "invalid captures")
    info = actual_bytes(captures["geometry"], MAX_INFO, "pdfinfo")
    xml = actual_bytes(captures["positions"], MAX_XML, "positions")
    require(type(captures["rasters"]) is list and len(captures["rasters"]) == PAGES, "wrong raster count")
    raster_bytes = [actual_bytes(item, MAX_PPM, "raster") for item in captures["rasters"]]
    geometry = parse_geometry(info)
    positions = parse_positions(xml, geometry, state)
    rasters = [parse_raster(raw, geo) for raw, geo in zip(raster_bytes, geometry)]
    raster_receipts = [{"width": w, "height": h, "rgb_sha": digest(pixels)} for w, h, pixels in rasters]
    checks = {"page_count_order_boxes": digest_value(geometry), "page_text_positions": digest_value(positions), "page_rasters": digest_value(raster_receipts)}
    summary = {
        "run_id": side["run_id"], "source_sha_before": side["source_sha_before"], "source_sha_after": side["source_sha_after"],
        "pdf_sha_before": side["pdf_sha_before"], "pdf_sha_after": side["pdf_sha_after"],
        "generation": side["generation"], "build_id": side["build_id"], "f01": side["f01"], "tools": tools,
        "captures": {"geometry_sha": digest(info), "positions_sha": digest(xml), "raster_sha": [digest(v) for v in raster_bytes],
                     "supplied_exit": {"geometry": captures["geometry"]["exit"], "positions": captures["positions"]["exit"], "rasters": [item["exit"] for item in captures["rasters"]]}},
        "checks": checks,
    }
    return summary, geometry, positions, rasters


def compare_layout_contract(candidate, clean, manifest, expected_manifest_sha):
    """Validate supplied bytes and exact equality, not origin/actual execution.

    Manifest and its expected digest are independently supplied by a future
    approved runner, not derived from the candidate. Before/after identities
    and tool status records here are supplied attestations, not actual reads.
    """
    fields = {"schema", "state", "expected_source_sha", "candidate_run_id", "clean_run_id", "tools", "build_sha", "fixture_sha", "config_sha", "toolchain_sha"}
    require(type(manifest) is dict and set(manifest) == fields and type(manifest["schema"]) is int and manifest["schema"] == 1, "invalid manifest fields")
    require(type(manifest["build_sha"]) is str and re.fullmatch(r"[0-9a-f]{40}", manifest["build_sha"]) is not None, "invalid build sha")
    require(all(valid_sha(manifest[k]) for k in ("expected_source_sha", "candidate_run_id", "clean_run_id", "fixture_sha", "config_sha", "toolchain_sha")), "invalid manifest digests")
    require(manifest["candidate_run_id"] != manifest["clean_run_id"], "reused manifest run id")
    state = manifest["state"]
    require(state in ("cold", "warm"), "invalid phase")
    tools = tool_identity(manifest["tools"])
    require(valid_sha(expected_manifest_sha) and digest_value(manifest) == expected_manifest_sha, "wrong independently supplied manifest digest")
    left, left_geo, left_text, left_rasters = side_contract(candidate, "candidate", manifest["expected_source_sha"], state)
    right, right_geo, right_text, right_rasters = side_contract(clean, "clean", manifest["expected_source_sha"], state)
    require(left["run_id"] == manifest["candidate_run_id"] and right["run_id"] == manifest["clean_run_id"] and left["tools"] == tools == right["tools"], "wrong manifest run/tool binding")
    # Compare normalized structure and actual decoded pixel bytes exactly,
    # not only the digests reported for receipt storage.
    require(left_geo == right_geo and left_text == right_text and left_rasters == right_rasters and left["checks"] == right["checks"], "layout comparison mismatch")
    return {"schema": 1, "scope": "layout_contract_only_not_run", "manifest_sha": expected_manifest_sha, "state": state, "candidate": left, "clean": right, "unverified": UNVERIFIED.copy(), "check_execution": {k: "NOT_RUN" for k in (*left["checks"], *UNVERIFIED)}, "execution": "NOT_RUN", "complete": False, "timing_ms": None}
