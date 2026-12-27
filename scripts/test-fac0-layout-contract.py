#!/usr/bin/env python3
"""Synthetic pure P1a parser/receipt fixtures; no PDF/tool/compiler execution."""

import copy
import importlib.util
from pathlib import Path
import sys
import unittest

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("layout_contract", Path(__file__).with_name("fac0-layout-contract.py"))
layout = importlib.util.module_from_spec(spec)
spec.loader.exec_module(layout)


def geometry():
    # Exact expected pdfinfo shape, using tiny synthetic dimensions to keep
    # pure fixtures small. This is not captured Poppler output or real PDF data.
    rows = ["Pages: 3"]
    for page in range(1, 4):
        rows.extend([f"Page    {page} size: 72 x 72 pts", f"Page    {page} rot: 0"])
    for page in range(1, 4):
        rows.extend(f"Page    {page} {box}: 0.00 0.00 72.00 72.00" for box in layout.BOXES)
    return ("\n".join(rows) + "\n").encode()


def positions(state="cold"):
    parts = [layout.DOCTYPE, b'<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Fixture</title></head><body><doc>']
    for page in range(1, 4):
        marker = f"FAC-PAGE-{page:03}"
        edit = "FAC-EDIT-ALPHAZ" if state == "warm" and page == 1 else "FAC-EDIT-ALPHA"
        parts.append((f'<page width="72" height="72"><flow><block xMin="1" yMin="1" xMax="70" yMax="20">'
                      f'<line xMin="1" yMin="1" xMax="70" yMax="20"><word xMin="1" yMin="1" xMax="30" yMax="15">{marker}</word>'
                      f'<word xMin="31" yMin="1" xMax="70" yMax="15">{edit}</word></line></block></flow></page>').encode())
    return b"\n".join(parts + [b"</doc></body></html>"])


def raster(page=1):
    # Page 1's last pixel byte is whitespace; the parser must preserve it.
    # Distinct final bytes for each page make ordering testable.
    return b"P6\n96 96\n255\n" + bytes(96 * 96 * 3 - 1) + bytes([9 + page])


def record(data):
    return {"exit": 0, "stdout": data, "stderr": b""}


def fixture(state="cold"):
    tools = {name: {"path": path, "sha256": str(i + 1) * 64, "version": "synthetic version only"} for i, (name, path) in enumerate(layout.TOOLS.items())}
    manifest = {"schema": 1, "state": state, "expected_source_sha": "a" * 64, "candidate_run_id": "b" * 64, "clean_run_id": "c" * 64,
                "tools": tools, "build_sha": "d" * 40, "fixture_sha": "e" * 64, "config_sha": "f" * 64, "toolchain_sha": "1" * 64}
    def side(role, run_id, gen, build_id, f01):
        # Marker bytes only, never parsed as or claimed to be an actual PDF.
        pdf = f"%PDF-1.4\nsynthetic {role}\n%%EOF\n".encode()
        return {"role": role, "run_id": run_id, "source_sha_before": "a" * 64, "source_sha_after": "a" * 64,
                "pdf_sha_before": layout.digest(pdf), "pdf_sha_after": layout.digest(pdf), "pdf_bytes": pdf,
                "generation": gen, "build_id": build_id, "f01": f01, "tools": copy.deepcopy(tools),
                "outputs": {"geometry": record(geometry()), "positions": record(positions(state)), "rasters": [record(raster(page)) for page in range(1, 4)]}}
    return side("candidate", "b" * 64, 4, 2, "Complete"), side("clean", "c" * 64, None, None, None), manifest


class Contract(unittest.TestCase):
    def test_matching_cold_warm_is_only_contract_not_run(self):
        for state in ("cold", "warm"):
            candidate, clean, manifest = fixture(state)
            result = layout.compare_layout_contract(candidate, clean, manifest, layout.digest_value(manifest))
            self.assertEqual(result["execution"], "NOT_RUN")
            self.assertEqual(result["scope"], "layout_contract_only_not_run")
            self.assertFalse(result["complete"])
            self.assertIsNone(result["timing_ms"])
            self.assertEqual(result["unverified"], layout.UNVERIFIED)
            self.assertEqual(set(result["check_execution"].values()), {"NOT_RUN"})
            self.assertEqual(len(result["check_execution"]), 6)
            self.assertEqual(result["candidate"]["checks"], result["clean"]["checks"])
            self.assertNotEqual(result["candidate"]["pdf_sha_before"], result["clean"]["pdf_sha_before"])

    def test_geometry_requires_exact_order_fields_and_positive_finite_boxes(self):
        base = geometry()
        bad = [base.replace(b"Pages: 3", b"Pages: 2"), base.replace(b"Page    1 rot: 0", b"Page    1 rot: 90"),
               base.replace(b"Page    1 rot: 0\n", b""), base + b"Page    1 rot: 0\n",
               base.replace(b"Page    1 MediaBox", b"Page    3 MediaBox"), base.replace(b"Page    1 size: 72", b"Page    1 size: NaN"),
               base.replace(b"0.00 0.00 72.00 72.00", b"0.00 0.00 0.00 72.00", 1),
               base.replace(b"Page    1 CropBox: 0.00", b"Page    1 CropBox: -1.00"), b"x" * (layout.MAX_INFO + 1)]
        for value in bad:
            with self.subTest(value=value[:80]), self.assertRaises(ValueError):
                layout.parse_geometry(value)

    def test_positioned_text_rejects_malformed_or_empty_and_wrong_order(self):
        base = positions()
        geo = layout.parse_geometry(geometry())
        bad = [base.replace(b"FAC-PAGE-001", b"FAC-PAGE-002", 1), base.replace(b"FAC-EDIT-ALPHA", b"FAC-EDIT-ALPHAZ", 1),
               base.replace(b'xMin="1"', b'xMin="NaN"', 1), base.replace(b'xMax="70"', b'xMax="900"', 1),
               base.replace(b"</line>", b"", 1), base.replace(b"<flow>", b"<unknown>", 1),
               base.replace(b"<word ", b"<word extra='x' ", 1), base.replace(b"FAC-PAGE-001", b"", 1),
               base.replace(layout.DOCTYPE, b'<!DOCTYPE html [<!ENTITY x "illegal">]>'),
               b"x" * (layout.MAX_XML + 1)]
        for value in bad:
            with self.subTest(value=value[:80]), self.assertRaises(ValueError):
                layout.parse_positions(value, geo, "cold")

    def test_exact_page_and_edit_marker_uniqueness_placement_and_phase(self):
        geo = layout.parse_geometry(geometry())
        cold, warm = positions("cold"), positions("warm")
        bad = [
            ("cold", cold.replace(b"FAC-PAGE-001", b"FAC-PAGE-001 FAC-PAGE-001", 1)),
            ("cold", cold.replace(b"FAC-PAGE-001", b"FAC-PAGE-001 FAC-PAGE-999", 1)),
            ("cold", cold.replace(b"FAC-PAGE-001", b"FAC-PAGE-001X", 1)),
            ("cold", cold.replace(b"FAC-PAGE-001", b"prefixFAC-PAGE-001", 1)),
            ("cold", cold.replace(b"FAC-EDIT-ALPHA", b"removed", 1)),
            ("cold", cold.replace(b"FAC-EDIT-ALPHA", b"FAC-EDIT-ALPHA FAC-EDIT-ALPHA", 1)),
            ("cold", cold.replace(b"FAC-EDIT-ALPHA", b"FAC-EDIT-ALPHAZ", 1)),
            ("cold", cold.replace(b"FAC-EDIT-ALPHA", b"FAC-EDIT-ALPHA FAC-EDIT-OTHER", 1)),
            ("warm", warm.replace(b"FAC-EDIT-ALPHAZ", b"FAC-EDIT-ALPHA", 1)),
            ("warm", warm.replace(b"FAC-EDIT-ALPHAZ", b"FAC-EDIT-ALPHAZ FAC-EDIT-ALPHAZ", 1)),
            ("warm", warm.replace(b"FAC-EDIT-ALPHAZ", b"FAC-EDIT-ALPHAZ FAC-EDIT-ALPHA", 1)),
            ("warm", warm.replace(b"FAC-EDIT-ALPHA</word>", b"FAC-EDIT-ALPHAZ</word>", 1)),
            ("warm", warm.replace(b"FAC-EDIT-ALPHA</word>", b"removed</word>", 1)),
        ]
        for state, value in bad:
            with self.subTest(state=state, value=value[:90]), self.assertRaises(ValueError):
                layout.parse_positions(value, geo, state)
        # The real template places punctuation immediately after the edit token.
        for state, data in (("cold", cold), ("warm", warm)):
            with self.subTest(state=state):
                self.assertEqual(len(layout.parse_positions(data.replace(b"ALPHA</word>", b"ALPHA,</word>").replace(b"ALPHAZ</word>", b"ALPHAZ,</word>"), geo, state)), 3)

    def test_raster_requires_exact_decoded_pixels_no_trailing_or_stripping(self):
        raw = raster()
        geo = layout.parse_geometry(geometry())[0]
        width, height, pixels = layout.parse_raster(raw, geo)
        self.assertEqual((width, height, len(pixels)), (96, 96, 96 * 96 * 3))
        self.assertTrue(pixels.endswith(b"\n"))
        bad = [raw[:-1], raw + b"\n", raw.replace(b"P6", b"P3", 1), raw.replace(b"255\n", b"256\n", 1),
               raw.replace(b"96 96", b"9999 96", 1), b"x" * (layout.MAX_PPM + 1)]
        for value in bad:
            with self.subTest(value=value[:80]), self.assertRaises(ValueError):
                layout.parse_raster(value, geo)

    def test_exact_layout_comparison_rejects_text_position_and_raster_changes(self):
        candidate, clean, manifest = fixture()
        expected = layout.digest_value(manifest)
        for change in ("geometry", "positions", "rasters"):
            modified = copy.deepcopy(clean)
            if change == "geometry":
                modified["outputs"][change]["stdout"] = geometry().replace(b"Page    2 TrimBox: 0.00", b"Page    2 TrimBox: 1.00")
            elif change == "positions":
                modified["outputs"][change]["stdout"] = positions().replace(b'xMin="31"', b'xMin="32"', 1)
            else:
                modified["outputs"][change][1]["stdout"] = raster()[:-1] + b"\x00"
            with self.subTest(change=change), self.assertRaises(ValueError):
                layout.compare_layout_contract(candidate, modified, manifest, expected)
        reordered = copy.deepcopy(clean)
        reordered["outputs"]["rasters"][0], reordered["outputs"]["rasters"][1] = reordered["outputs"]["rasters"][1], reordered["outputs"]["rasters"][0]
        with self.assertRaises(ValueError):
            layout.compare_layout_contract(candidate, reordered, manifest, expected)

    def test_identity_manifest_and_actual_status_require_independent_values(self):
        candidate, clean, manifest = fixture()
        expected = layout.digest_value(manifest)
        cases = {"source_sha_after": "9" * 64, "pdf_sha_before": "9" * 64, "pdf_bytes": b"not a PDF", "run_id": clean["run_id"],
                 "generation": 0, "build_id": True, "f01": "Changed", "tools": {}}
        for key, value in cases.items():
            modified = copy.deepcopy(candidate)
            modified[key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                layout.compare_layout_contract(modified, clean, manifest, expected)
        for record_key, value in (("exit", 1), ("exit", False), ("stderr", b"warning"), ("stdout", b"")):
            modified = copy.deepcopy(candidate)
            modified["outputs"]["geometry"][record_key] = value
            with self.subTest(record_key=record_key, value=value), self.assertRaises(ValueError):
                layout.compare_layout_contract(modified, clean, manifest, expected)
        both = copy.deepcopy(candidate), copy.deepcopy(clean)
        for side in both:
            side["tools"]["pdfinfo"]["version"] = "same but not independently expected"
        with self.assertRaises(ValueError):
            layout.compare_layout_contract(*both, manifest, expected)
        with self.assertRaises(ValueError):
            layout.compare_layout_contract(candidate, clean, manifest, "9" * 64)


if __name__ == "__main__":
    unittest.main()
