#!/usr/bin/env python3
"""Fail when a literal UI string passed through i18n::t/tf has no Vietnamese row."""
import glob
import os
import re
import sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
catalogue = os.path.join(root, "crates/ui-egui/i18n/vi/pho-typeset.tsv")
keys = set()
with open(catalogue, encoding="utf-8") as source:
    for line in source:
        fields = line.rstrip("\n").split("\t")
        if len(fields) >= 3:
            keys.add(fields[1])
pattern = re.compile(r'(?:\bi18n::t|\bi18n::tf|\bt|\btf)\(\s*"((?:[^"\\]|\\.)*)"')
missing = set()
for pattern_path in ["crates/*/src/**/*.rs", "apps/*/src/**/*.rs"]:
    for path in glob.glob(os.path.join(root, pattern_path), recursive=True):
        with open(path, encoding="utf-8") as source:
            text = source.read()
        for match in pattern.finditer(text):
            raw = match.group(1)
            decoded = raw.replace('\\n', '\n').replace('\\t', '\t').replace('\\"', '"').replace('\\\\', '\\')
            if raw not in keys and decoded not in keys:
                missing.add(raw)
if missing:
    sys.stderr.write("missing Vietnamese translation rows:\n" + "".join(f"  {key}\n" for key in sorted(missing)))
    raise SystemExit(1)
