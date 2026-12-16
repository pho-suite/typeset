#!/usr/bin/env python3
"""Collect license texts for the Unix retex backend and its runtime dependencies.

The generated file accompanies Unix release packages so the experimental retex
backend ships with the licence/provenance material the project's release review
requires. Missing license material fails the package build instead of silently
shipping an incomplete bundle.
"""
import glob
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOTS = {"retex", "retex-lsp"}

def host_target():
    output = subprocess.check_output(["rustc", "-vV"], text=True)
    for line in output.splitlines():
        if line.startswith("host: "):
            return line.split()[1]
    raise SystemExit("could not determine the Rust host target")

def license_files(directory):
    files = []
    for pattern in ("LICENSE*", "LICENCE*", "COPYING*", "NOTICE*", "COPYRIGHT*", "AUTHORS*", "PATENTS*"):
        files.extend(glob.glob(os.path.join(directory, pattern)))
    files.extend(glob.glob(os.path.join(directory, "LICENSES", "*")))
    return sorted({
        os.path.abspath(path)
        for path in files
        if os.path.isfile(path) and not path.lower().endswith((".png", ".svg", ".ico"))
    })

def fallback_license(package):
    if package.get("license") == "CC0-1.0":
        return os.path.join(ROOT, "licenses", "CC0-1.0.txt")
    if package["name"] == "mlua-sys":
        return os.path.join(ROOT, "licenses", "mlua-sys-MIT.txt")
    return None

def collect(target):
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
            cwd=ROOT,
            text=True,
        )
    )
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    pending = [package["id"] for package in metadata["packages"] if package["name"] in ROOTS]
    seen = set()
    while pending:
        package_id = pending.pop()
        if package_id in seen:
            continue
        seen.add(package_id)
        node = nodes.get(package_id)
        if not node:
            continue
        for dependency in node["deps"]:
            if any(kind.get("kind") != "dev" for kind in dependency.get("dep_kinds", [])):
                pending.append(dependency["pkg"])
    entries = []
    missing = []
    for package_id in seen:
        package = packages[package_id]
        directory = os.path.dirname(package["manifest_path"])
        files = []
        if package.get("license_file"):
            candidate = os.path.join(directory, package["license_file"])
            if os.path.isfile(candidate):
                files.append(os.path.abspath(candidate))
        files.extend(license_files(directory))
        files = sorted(set(files))
        labelled = []
        for path in files:
            label = os.path.relpath(path, directory) if os.path.commonpath([path, directory]) == directory else os.path.basename(path)
            labelled.append((label, path))
        fallback = None
        if not labelled:
            fallback = fallback_license(package)
            if fallback and os.path.isfile(os.path.join(ROOT, fallback)):
                labelled = [("licenses/" + os.path.basename(fallback), os.path.join(ROOT, fallback))]
            else:
                missing.append(f"{package['name']} {package['version']} ({package.get('license')})")
        entries.append((package["name"], package["version"], package.get("license") or "unknown", package.get("repository") or "", labelled, fallback))
    if missing:
        raise SystemExit("missing license texts for retex dependencies:\n  " + "\n  ".join(sorted(missing)))
    return sorted(entries)

def main():
    if len(sys.argv) not in (2, 3):
        raise SystemExit("usage: third-party-licenses.py OUTPUT [TARGET]")
    output = sys.argv[1]
    os.makedirs(os.path.dirname(os.path.abspath(output)), exist_ok=True)
    target = sys.argv[2] if len(sys.argv) == 3 else host_target()
    entries = collect(target)
    with open(output, "w", encoding="utf-8", newline="\n") as out:
        out.write("PHO Typeset third-party licenses: retex backend and runtime dependencies\n")
        out.write(f"Generated from Cargo.lock for {target} by scripts/third-party-licenses.py.\n")
        out.write("This file supplements NOTICE and ATTRIBUTION.md; project code remains MIT OR Apache-2.0.\n\n")
        for name, version, license_id, repository, files, fallback in entries:
            out.write(f"================================================================================\n")
            out.write(f"{name} {version} — {license_id}\n")
            if repository:
                out.write(f"Source: {repository}\n")
            if fallback:
                out.write("License text supplied from project licenses/ provenance bundle.\n")
            for label, path in files:
                out.write(f"--- {label} ---\n")
                with open(path, encoding="utf-8", errors="replace") as source:
                    out.write(source.read())
                    out.write("\n")
            out.write("\n")
    print(f"Wrote {len(entries)} package license entries to {output}")

if __name__ == "__main__":
    main()
