# Underlying libraries in PHO Typeset

**Tiếng Việt:** [LIBRARIES.vi.md](LIBRARIES.vi.md)

**Updated:** 2026-12-17. What is used from `storytold/craft-libs` and the egui fork, what may be
used later, and under what conditions.

## 1. In use (pinned in the workspace `Cargo.toml`)

| Component (alias) | Rev | Used for |
|---|---|---|
| `egui`/`eframe` (storytold fork) | `b977090` | UI foundation; do **not** add egui/eframe from crates.io |
| `winit` (storytold fork) | `a517b38` | Windowing |
| `pho-ui` (package `craft-ui`) | craft-libs `39c7c75` | Runtime, buttons, badges, `IconButton`, `DialogHost`, `paint_icon`, app icon set |
| `pho-theme` (package `craft-theme`) | `39c7c75` | Colour tokens (`theme.rs` reads the suite theme's defaults) |
| `pho-i18n`, `pho-i18n-build` (package `craft-i18n`, `craft-i18n-build`) | `39c7c75` | English/Vietnamese catalogs |
| `pho-behavior`, `pho-host`, `pho-window` (package `craft-*`) | `39c7c75` | `IconId`, host, window |
| `pho-svg` (package `craft-svg`, feature `draw`) | craft-libs `39c7c75` | Renders the window/taskbar icon from SVG |
| `pho-pdf` (package `craft-pdf`) | craft-libs `39c7c75` | PDF rendering and text extraction (hayro); the `hayro`/`vello` patches live in the workspace |

In the workspace `Cargo.toml`, upstream `craft-*` crates are aliased `pho-*`
(`pho-ui = { package = "craft-ui", ... }`) so code uses `pho_*`; the original package names remain in
`Cargo.lock`, `NOTICE` and `ATTRIBUTION.md`.

Other pinned workspace dependencies: `retex` `=2.10.4` (experimental backend), `page_validation`
`=0.14.1` (PDF/A, PDF/UA checks), `diffy` `0.4` (three-way merge), `ropey` `1.6` (engine tests
only), `ctrlc` `3.5` (CLI).

Every craft-libs crate is at the same rev since 2026-11-29 (previously `craft-pdf` was at
`33be356`); verified with the whole test suite, sample builds through the CLI and PDF pane
screenshots. Moving the rev is a separate change.

## 2. Candidates (not yet used)

| Crate | To replace / do | Condition |
|---|---|---|
| `craft-proof` | Local spelling instead of `aspell` | Has dictionaries, i18n integration |
| `craft-ai-core`, `craft-ai` | AI adapter in the app | Can be pinned and has an equivalent consent contract |
| `craft-atomic` | Hand-written atomic writes | No change to save behaviour |
| `craft-keymap`, `craft-menu` | Hand-written shortcuts and menus | Needs the command catalog |
| `craft-settings` | Hand-written `ui.json` | Migration of existing settings |
| `craft-control`, `craft-mcp*` | Automation/MCP | Every UI action is an engine command |
| `craft-browse` | Thumbnails/recent on the dashboard | Can be done in-house first (UI-PLAN P5) |
| `craft-design-lint`, `craft-xtask` | `scripts/ui-check.sh` | Runs with the pinned rev |

## 3. Cloud — not used

`craft-libs` has `craft-cloud` (contract), `craft-cloud-local`, `craft-cloud-ui`,
`craft-suite-account`, `craft-esign`. No crate is pinned. PHO Typeset is local-first, single-user;
using cloud needs a real provider, accounts and a new scope decision. If ever reopened: spike
`craft-cloud` + `craft-cloud-local` on a local folder first, a real provider later.

## 4. Not a fit

Media, CAD, office and other file-format crates of craft-libs are unrelated to editing
LaTeX/Typst. `craft-latex`/`craft-math` do not replace a TeX engine (decision A1 in
[ARCHITECTURE.en.md](ARCHITECTURE.en.md)).
