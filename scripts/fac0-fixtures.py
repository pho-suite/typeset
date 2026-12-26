#!/usr/bin/env python3
"""Create an owned, local synthetic FAC-0 fixture. Never invokes a compiler."""
import argparse
import hashlib
import json
import struct
import tempfile
import zlib
from pathlib import Path

SCHEMA = 1
GENERATOR = "fac0-v1"
PAGES = (3, 100, 200, 300)
ENGINES = ("latex", "typst")
MAX_FILES = 80
MAX_FILE_BYTES = 2 * 1024 * 1024
MAX_BYTES = 16 * 1024 * 1024
ROOT = Path(__file__).resolve().parent.parent
TEXT = (
    "This synthetic paragraph contains only generated words, numbered observations, "
    "and a repeatable comparison of results. Each page has a stable marker. "
    "A distant reference links this observation to another numbered section."
)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def image():
    """Small deterministic RGB image, using only the standard library."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = bytearray()
    for y in range(64):
        rows.append(0)
        for x in range(64):
            rows.extend(((x * 3 + y) % 256, (y * 3 + x) % 256, (x ^ y) * 4))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 64, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def bibliography():
    return "".join(
        f"@book{{fac{i},\n  author = {{Synthetic Author {i}}},\n"
        f"  title = {{Generated Reference {i}}},\n  year = {{2020}},\n"
        "  publisher = {Fixture Press}\n}\n"
        for i in range(1, 5)
    )


def latex_page(n, pages):
    # Explicit breaks set a baseline page count; a reflow variant may grow it.
    other = (n + pages // 2 - 1) % pages + 1
    parts = [
        r"\clearpage" if n > 1 else "",
        fr"\section{{FAC-PAGE-{n:03d}}}\label{{facp{n:03d}}}",
        fr"FAC-EDIT-ALPHA, observation {n}. Generated reference \ref{{facp{other:03d}}}"
        fr" on page \pageref{{facp{other:03d}}}. See \cite{{fac{(n - 1) % 4 + 1}}}.",
        TEXT + r"\par",
        TEXT + r"\par",
        r"The shared macro reads \facvalue. A sample equation is $x^2+y^2=z^2$.",
    ]
    if n == 1 or n % 10 == 0:
        parts.append(r"\par\includegraphics[width=28mm]{images/grid.png}\par")
    return "\n".join(parts) + "\n"


def typst_page(n, pages):
    other = (n + pages // 2 - 1) % pages + 1
    parts = [
        "#pagebreak()" if n > 1 else "",
        f"= FAC-PAGE-{n:03d} <facp{n:03d}>",
        f"FAC-EDIT-ALPHA, observation {n}. Generated reference @facp{other:03d}. See @fac{(n - 1) % 4 + 1}.",
        TEXT + "\n",
        TEXT + "\n",
        'The shared function reads #facvalue. A sample equation is $x^2+y^2=z^2$.',
    ]
    if n == 1 or n % 10 == 0:
        parts.append('#image("../images/grid.png", width: 28mm)')
    return "\n".join(parts) + "\n"


def material(engine, pages):
    if engine not in ENGINES or pages not in PAGES:
        raise ValueError("engine/page count not allowed")
    result = {"images/grid.png": image(), "refs.bib": bibliography()}
    ext = "tex" if engine == "latex" else "typ"
    result["pho-typeset.toml"] = (
        f'main = "main.{ext}"\nengine = "' + ("latexmk" if engine == "latex" else "typst") + '"\n'
    )
    chapters = []
    for first in range(1, pages + 1, 10):
        path = f"chapters/ch{first:03d}.{ext}"
        chapters.append(path)
        page = latex_page if engine == "latex" else typst_page
        prefix = '#import "../shared.typ": facvalue\n' if engine == "typst" else ""
        result[path] = prefix + "".join(page(n, pages) for n in range(first, min(first + 10, pages + 1)))
    if engine == "latex":
        result["shared.tex"] = r"\newcommand{\facvalue}{FAC-MACRO-ALPHA}" + "\n"
        result["main.tex"] = (
            r"\documentclass[10pt,a4paper]{article}" + "\n"
            r"\usepackage[margin=22mm]{geometry}" + "\n"
            r"\usepackage{graphicx,hyperref}" + "\n"
            r"\input{shared.tex}" + "\n"
            r"\begin{document}" + "\n"
            + "".join(r"\input{" + path + "}\n" for path in chapters)
            + r"\bibliographystyle{plain}" + "\n" + r"\bibliography{refs}" + "\n"
            r"\end{document}" + "\n"
        )
    else:
        result["shared.typ"] = '#let facvalue = [FAC-MACRO-ALPHA]\n'
        result["main.typ"] = (
            '#set page(paper: "a4", margin: 22mm, numbering: "1")\n'
            '#set text(size: 10pt)\n#set heading(numbering: "1.")\n'
            + "".join(f'#include "{path}"\n' for path in chapters)
            + '#bibliography("refs.bib", style: "ieee")\n'
        )
    result = {name: data.encode("utf-8") if isinstance(data, str) else data for name, data in result.items()}
    if len(result) > MAX_FILES or any(len(data) > MAX_FILE_BYTES for data in result.values()) or sum(map(len, result.values())) > MAX_BYTES:
        raise ValueError("fixture exceeds approved source bounds")
    return result


def create_fixture(parent, engine, pages):
    """parent is a fresh directory owned by the caller (CLI uses mkdtemp)."""
    files = material(engine, pages)
    project = parent / "project"
    project.mkdir()
    manifest = {
        "schema": SCHEMA,
        "generator": GENERATOR,
        "seed": "fixed-formula-v1",
        "png_zlib": zlib.ZLIB_VERSION,
        "engine": engine,
        "requested_pages": pages,
        "fixture_kind": "smoke" if pages == 3 else "matrix",
        "files": [],
    }
    for name, data in sorted(files.items()):
        path = project / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as output:
            output.write(data)
        manifest["files"].append({"path": name, "bytes": len(data), "sha256": digest(data)})
    with (parent / "manifest.json").open("x", encoding="utf-8") as output:
        json.dump(manifest, output, indent=2, sort_keys=True)
        output.write("\n")
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generate", action="store_true", help="explicitly create a fresh fixture; no build")
    parser.add_argument("--engine", choices=ENGINES)
    parser.add_argument("--pages", choices=PAGES, type=int)
    args = parser.parse_args()
    if not args.generate:
        parser.print_help()
        return
    if args.engine is None or args.pages is None:
        parser.error("--generate requires --engine and --pages")
    target = ROOT / "target"
    if target.is_symlink():
        parser.error("target must not be a symlink")
    target.mkdir(exist_ok=True)
    if target.resolve() != target or not target.is_dir():
        parser.error("target must be the checkout's real directory")
    output = Path(tempfile.mkdtemp(prefix="fac0-fixture-", dir=target))
    create_fixture(output, args.engine, args.pages)
    # One machine-readable path line. No output paths inside the manifest.
    print(output)


if __name__ == "__main__":
    main()
