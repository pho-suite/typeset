# Attribution

Every asset in this repository is original work or is used under a licence that permits it. The
provenance is recorded here in the same change that adds the asset.

| Path | What it is | Author / source | Licence |
|---|---|---|---|
| `sample/hello/main.tex`, `sample/hello/sections/method.tex` | Original sample LaTeX document | PHO Typeset contributors | MIT OR Apache-2.0 |
| `sample/bibliography/main.tex`, `sample/bibliography/references.bib` | Original bibliography sample with fictional entries | PHO Typeset contributors | MIT OR Apache-2.0 |
| `sample/typst/main.typ`, `sample/typst/introduction.typ` | A Field Note, a two-file Typst sample | PHO Typeset contributors, written for this prototype without external assets | MIT OR Apache-2.0 |
| `LICENSE-MIT`, `LICENSE-APACHE` | Standard licence texts | SPDX / the respective licence authors | MIT / Apache-2.0 |
| `docs/*.md` | Original project documents | PHO Typeset contributors | MIT OR Apache-2.0 |
| `docs/images/dashboard.png`, `docs/images/editor.png`, `docs/images/visual.png` | Actual packaged-app captures (2026-12-27, `b2f2317`, isolated Linux Xvfb, 1440×900); empty Dashboard and original public sample with offline-built PDF adopted as unverified | PHO Typeset contributors | MIT OR Apache-2.0 |
| `crates/ui-egui/assets/fonts/Inter-Regular.otf`, `Inter-Medium.otf`, `Inter-SemiBold.otf` | Inter interface faces, copied from Debian `fonts-inter` (`/usr/share/fonts/opentype/inter/`) | Rasmus Andersson | SIL Open Font License 1.1 (`Inter-OFL.txt`) |
| `crates/ui-egui/assets/fonts/JetBrainsMono-Regular.ttf`, `JetBrainsMono-Bold.ttf` | Code font for the editor and raw log, unmodified from release v2.304 (`JetBrainsMono-2.304.zip`, SHA-256 `6f6376c6…7bbf`, <https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304>), fetched 2026-11-28 | The JetBrains Mono Project Authors | SIL Open Font License 1.1 (`JetBrainsMono-OFL.txt`) |
| `crates/ui-egui/icons/material/*.svg` | Legacy Material Symbols (no longer registered by the runtime; Outlined, weight 400, 24 px; 9 unused ones removed 2026-11-28); only the `viewBox` is tightened from `0 -960 960 960` to `80 -880 800 800` to drop the built-in 2 px margin. `remove.svg` (zoom out, 2026-11-29) is modified: the horizontal bar of `add.svg`'s path alone | Google, <https://github.com/google/material-design-icons> (`symbols/web/<name>/materialsymbolsoutlined/<name>_24px.svg`), fetched 2026-11-28 (4 more on the same day: `format_list_numbered`, `table_chart`, `special_character`, `bookmark`, `upload`) | Apache-2.0 (`LICENSE-APACHE`) |
| `crates/ui-egui/icons/fluent/*.svg` | 52 unmodified generic Fluent UI System Icons, Regular 24 px; active runtime, semantic map + SHA-256 in `manifest.json` | Microsoft, <https://github.com/microsoft/fluentui-system-icons> (pinned `acc9fdaa5aa29883ff9acf9b5c944c18d2eb7331`) | MIT (`crates/ui-egui/icons/fluent/LICENSE-MIT`; full text below) |
| `crates/ui-egui/tests/snapshots/setup-list-dark.png`, `setup-confirm-light.png` | Snapshot baselines of the Install compilers dialog, rendered by the tests (2026-11-29) | PHO Typeset contributors | MIT OR Apache-2.0 |
| `assets/brand/pho-typeset.svg`, `pho-typeset-animated.svg` | PHO Typeset logo set: the static app icon (window/taskbar and Linux package) and its animated variant (README). Original artwork made for this project (2026-12-21), unmodified from the suite logo set; the app rasterises the static SVG in `crates/ui-egui/src/icons.rs` for the window icon and the in-app mark | PHO Typeset contributors | MIT OR Apache-2.0 |

## Dependencies

Dependencies are resolved by Cargo and keep their own licences. The important ones for the
prototype are:

| Crate | Purpose | Licence | Source |
|---|---|---|---|
| `craft-svg` (`draw`: usvg/resvg 0.48.1) | Rasterising the app icon for the window | MIT OR Apache-2.0 (usvg/resvg: Apache-2.0 OR MIT) | <https://github.com/storytold/craft-libs> |
| `craft-pdf` | PDF opening, interpretation and rasterization | MIT OR Apache-2.0 | <https://github.com/storytold/craft-libs> |
| `craft-ui`, `craft-theme`, `craft-i18n` | UI runtime, tokens, icons, translations | MIT OR Apache-2.0 | <https://github.com/storytold/craft-libs> |
| `hayro` (patched) | PDF reader used by craft-pdf | MIT OR Apache-2.0 | <https://github.com/storytold/craft-libs> |
| `vello_cpu`, `vello_common` | CPU rasterization | MIT OR Apache-2.0 | <https://github.com/storytold/craft-libs> |
| `egui`, `eframe` | Native UI | MIT OR Apache-2.0 | <https://github.com/emilk/egui> |
| `rfd` | Native file dialogs | MIT OR Apache-2.0 | <https://github.com/PolyMeilex/rfd> |
| `regex`, `serde`, `toml`, `flate2` | Parsing, serialization, compression | MIT OR Apache-2.0 | crates.io |
| `sha2` | SHA-256 of downloaded compiler archives | MIT OR Apache-2.0 | <https://github.com/RustCrypto/hashes> |
| `tar` | Reading downloaded `.tar` archives (unpacked entry by entry, never with its own `unpack`) | MIT OR Apache-2.0 | <https://github.com/alexcrichton/tar-rs> |
| `lzma-rust2` (`xz`) | Decompressing downloaded `.tar.xz` archives, in Rust | Apache-2.0 | <https://github.com/hasenbanck/lzma-rust2> |
| `ctrlc` (with `termination`) | Ctrl+C and SIGTERM in the CLI, to stop a build's compiler processes | MIT OR Apache-2.0 | <https://github.com/Detegr/rust-ctrlc> |
| `retex` and its runtime dependencies (Unix only) | Experimental retex build backend and language provider | CC0-1.0 for retex*; per-package licences for runtime dependencies (see `THIRD-PARTY-LICENSES.txt`) | <https://gitlab.com/severin-lemaignan/retex>; generated by `scripts/third-party-licenses.py` |
| `mlua-sys` (through retex, Unix only) | Native Lua bridge for the retex worker | MIT | <https://github.com/mlua-rs/mlua> |

Typst and TinyTeX (with TeX Live's biber and biblatex) are not part of the app or this repository:
`pho-typeset-cli setup` and **Help → Install compilers…** download their official releases into
the user's folders on request, and they keep their own licences (Typst: Apache-2.0; TinyTeX:
GPL-2.0 and the licences of the TeX Live packages it holds). PHO Typeset only runs them as
separate programs.

No template or sample from another product is included. The Typeset-local semantic icon registry uses pinned Microsoft
Fluent UI System Icons under MIT; legacy Material SVGs remain in the repository for provenance. No Microsoft
brand marks or fonts are used. The bundled Inter faces are used
under the SIL Open Font License; the licence text sits beside them. The logo files in
`assets/brand/` are original work made for this project.

## Fluent UI System Icons — full MIT notice

This attribution document is already bundled by Linux, macOS and Windows packages.

MIT License

Copyright (c) 2020 Microsoft Corporation

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
