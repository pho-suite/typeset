# PHO Typeset architecture

**Tiếng Việt:** [ARCHITECTURE.vi.md](ARCHITECTURE.vi.md)

**Updated:** 2026-12-17. Crates, data flow, storage, security and architectural decisions.
Product scope is in [PRODUCT.en.md](PRODUCT.en.md); UI rules are in
[DESIGN-SYSTEM.en.md](DESIGN-SYSTEM.en.md); underlying libraries are in
[LIBRARIES.en.md](LIBRARIES.en.md).

## 1. Principles

1. **Local-first:** a project is a folder on disk; no account needed.
2. **External toolchain:** `latexmk`/pdfLaTeX/XeLaTeX/LuaLaTeX and `typst` run as separate
   processes; never bundle or link TeX Live, MiKTeX, MacTeX or Typst.
3. **No `unsafe`:** `unsafe_code = "forbid"` for the whole workspace.
4. **Never delete data by itself:** archive/trash are metadata; deleting a file is always a separate
   confirmed action.
5. **No secrets stored:** API keys are only read from environment variables, never written or
   logged.
6. **No GPL/LGPL/AGPL** in code read or linked; TexLab is not used.

## 2. Crates

```text
apps/
  pho-typeset/        eframe shell; calls pho-typeset-ui-egui
  pho-typeset-cli/    build | retex | diagnose | bib | mcp | setup | version, --json, --trust-project, --timeout; Ctrl+C stops build
crates/
  project/   project folder, main detection, file scan, pho-typeset.toml, ProjectStore (projects.json)
  build/     toolchain detection, BuildPlan, staging → publish, process runner, cancellation
  setup/     download Typst/TinyTeX/biber when the machine lacks them: pinned SHA-256 manifest, curl, safe unpack
  log/       TeX/BibTeX/Typst output → Diagnostic, overlay on open files
  bib/       BibTeX/BibLaTeX parsing, validation
  synctex/   SyncTeX parsing, forward/inverse queries (LaTeX)
  tex/       experimental retex backend (Unix-only): worker process, sandbox (Landlock on Linux),
             no package downloads, maps diagnostics; CLI `retex` and UI File → Compile with retex
  mcp/       MCP over stdio: read-only by default (project_info, list_files, search, diagnostics),
             opt-in preview/apply write and confirmed build, fail-closed roots, tool-name audit
  engine/    Session, document, commands, build scheduler, recovery, history, outline, search,
             completion, spelling, AI, DOI/Zotero/RIS/CSL import, zip packing
  ui-egui/   lib.rs (app state) + shell, editor, line_editor (default Code editor), visual,
             visual_assets, pdf_pane, pdf, pdf_text, app_dialogs, ai_flow, thumbnails, bibliography,
             comments_store, snippets_store, completion, components, dashboard, designers, dialogs,
             diff, fonts, format, gallery, highlight, history_view, i18n, icons, lifecycle,
             math_preview, palette, perf, project_flow, project_search, search, settings,
             setup_view, snapshots, text_index, theme, tree, widgets, workspace, tests
```

In `Cargo.toml`, upstream `craft-*` crates are aliased `pho-*` (`pho-ui = { package = "craft-ui",
... }`, `pho-pdf`, `pho-svg`, ...), so code uses `pho_*`.

One-way dependencies: `ui-egui → engine + {project, build, log, synctex, bib, page_validation,
pho-*}`; `engine → {project, build, setup, log, bib, synctex, tex, diffy}`; `setup → build`;
`mcp → {project, build, engine, log, diffy}`; `pho-typeset-tex → log + retex`; the desktop app
(`apps/pho-typeset`) `→ ui-egui + tex`; the CLI `→ project, build, setup, engine, log, bib, mcp,
tex`. `engine` knows nothing about the UI; the CLI and the desktop app share `engine`.
`pho-typeset-tex` is not called only by the CLI: the engine keeps the retex worker and calls it
during builds, while the desktop app and the CLI only install `worker_entry` at the top of `main`
so the worker process re-runs that same binary.

## 3. Main flows

### 3.1. Opening a project

Dashboard or CLI → `Project::open` (find main, read `pho-typeset.toml`) → `Session::open_project`
→ open the main file, load outline/labels/bibliography → `ProjectStore` updates metadata.

Main-file order: `pho-typeset.toml` → `--main` → `main.tex`/`main.typ` → single source file.
Keys in `pho-typeset.toml`: `main`, `engine`, `output-dir`, `extra-args`, `shell-escape`, `typst-version`, `tex-version`. The optional version pins are checked against the installed compiler before a build; a mismatch fails the build with the required and detected versions.

### 3.2. Editing and saving

The `TextEdit` buffer belongs to `Session`. Saving on `Ctrl+S` or autosave (1.5 s after the last
key): write a temporary file in the same folder then rename; then checkpoint recovery and capture
a history snapshot. `Ctrl+S` and Save All always capture (Save All captures once for all files);
autosave only captures after `AUTOSAVE_HISTORY_INTERVAL` (5 minutes) since the previous capture, so
snapshots do not push each other out of history. If the file on disk changed since it was opened,
saving is refused (`SourceChanged`).

### 3.3. Build

`Session::build` → `BuildPlan` → (trust confirmation) → external process writes into the
`.pho-typeset-build-*` staging folder → publish good PDF/log/SyncTeX → parse the log into
diagnostics.

- Runs in the background; a new build cancels the running one. A failed PDF does not replace the
  last good one.
- Each external build creates a fresh private staging directory. The current invocation cleans
  its own TempDir normally, including cancellation. Never sweep older sibling directories:
  a name, marker, or timestamp cannot prove ownership. Crash leftovers are preserved; there is
  no verified persistent external-build cache to clear. See [FP3b](FP3B-FRESH-COMPILE.en.md).
- `-shell-escape` only when the project is trusted and opts in in `pho-typeset.toml`.
- **retex (experimental, Unix-only; Linux first):** `pho-typeset-cli retex` spawns a worker process
  from the binary itself (calls `worker_entry` at the top of `main`), sandboxes the project,
  `Downloads::Never`, shell escape off, timeout/cancel through BuildHandle. The engine keeps the
  worker in `Session` so the preamble snapshot survives between builds; switching project drops the
  worker because the sandbox is tied to the old root. PDF/.synctex.gz are written only when there
  is no Error diagnostic; the log is always written. The UI enables it with File → “Compile with
  retex (experimental)”; the external toolchain stays the default and there is no silent fallback.

### 3.4. PDF

Best PDF bytes → `craft-pdf` worker (render + text extraction via hayro) → page textures (cap 24),
thumbnails (cap 160) → canvas, search, text selection, SyncTeX highlight.

### 3.5. Commands

The UI and CLI call `Session::execute(id, params)` for project/file/build/bib/history/AI actions.
Current ids by group: `project.*` (open, info, file, outline, search, preflight,
replace_preview/apply, export_zip, import_zip), `file.*` (open, save, save_all, close, close_all,
insert, autosave, autosave_except, compare_disk, external_status, take_disk, keep_mine,
save_conflict_copy, merge_preview/apply, reload_clean), `project.file.*` (create, import, rename,
delete), `editor.*` (find, replace, replace_all, replace_range, complete, completions, definition,
rewrite.{preview,explain,poll,cancel,check,apply}), `edit.*` (undo_transaction, last_delta),
`build.*` (run, cancel), `diagnostic.*` (explain, ai.*), `bib.*`, `git.*` (status, init, commit,
branch, fetch/push/delete_remote_branch, network.poll/cancel), `history.*`, `recovery.*`,
`spell.*`, `tables.*`, `slides.*` (notes, overlays), `headings.*` (list, rename), `math.update`,
`graphics.*` (list, update), `semantic.*` (hover, definition, references), `toolchain.setup.*`,
`view.sync_forward|sync_inverse`, `document.stats`, `ai.*`. Typing into the buffer does not go
through commands.

## 4. Storage

| Data | Location | Notes |
|---|---|---|
| Sources | project folder | never deleted automatically |
| Project config | `pho-typeset.toml` | see §3.1 |
| Dashboard registry | `<state>/pho-typeset/projects.json` | 0600, locked, ≤ 2 MiB |
| Recovery drafts | `<state>/pho-typeset/recovery/<hash>/` | 0700, ≤ 64 MiB per draft |
| History | `<state>/pho-typeset/history/<hash>/` | ≤ 50 unlabelled snapshots (labelled snapshots are never pruned), ≤ 64 MiB each for raw source and encoded JSON; verified backup before per-file restore |
| Spelling dictionary | `<state>/pho-typeset/spell-ignore.txt` | 0600 |
| UI settings | `<state>/pho-typeset/ui.json` | theme, language, layout, autosave, fonts… |
| AI settings/keys | memory only | keys from env |
| Build output | project folder (or `output-dir`) | skipped during scans |

`<state>` is the operating system's per-user state folder. Data under older ids is not read.

## 5. Security

- Opening a project does not grant build permission; building needs confirmation (desktop) or
  `--trust-project` (CLI). Confirmation is not a sandbox: TeX/Typst can still read/write files and
  Typst may use the network.
- Every file-operation path is checked to stay within the root; importing files blocks directory
  escape and overwrite.
- Network only when the user asks: DOI (Crossref), Zotero (localhost), AI, Git fetch/push,
  installing compilers ([TOOLCHAIN-SETUP.en.md](TOOLCHAIN-SETUP.en.md)); the request is always shown
  first. MCP over stdio is read-only by default; write/build need explicit flags, confirmation and
  fail-closed roots.
- Size limits when reading files (8 MiB/file), searching, PDFs and AI responses.

## 6. Testing

- `cargo test --workspace` — unit tests, headless UI tests (AccessKit tree, keys, clicks) and render
  snapshots through wgpu (`crates/ui-egui/tests/snapshots/`; skipped if the machine has no Vulkan).
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`.
- `scripts/ui-check.sh` — blocks raw colours outside `theme.rs`, then fmt/clippy/test (runs in CI).
- Sample builds with local TeX/Typst: see commands in `CLAUDE.md`.

## 7. Decisions

| ID | Decision | Why |
|---|---|---|
| A1 | TeX/Typst are external processes | Maximum compatibility, no bundled engine |
| A2 | `ProjectStore` holds metadata only | Safe archive/trash |
| A9 | Registry lock guard owns only a successfully acquired descriptor and explicitly unlocks it on drop | Retain exclusive ownership during operation; avoid a briefly inherited descriptor holding the old lock after store close, without unlinking or unlocking a replacement name |
| A10 | Single/bulk library removal uses an exact visible-record confirmation and one bounded metadata candidate replacement | No hidden/open-project removal or partial metadata update; distinguish published-but-unsynced from prepublication failure without source/recovery deletion |
| A11 | FP3a saved-source copy (Linux) uses checked bounded inventory, pinned directories, exclusive staging and NOREPLACE | Local preview/confirm only, never overwrite, remove uncertain data, inherit trust or auto-open/build; [scope and limits](FP3A-PROJECT-COPY.en.md) |
| A3 | History is local snapshots | Simple, no git/cloud needed |
| A4 | UI on the egui fork + `craft-ui`; editor and PDF canvas drawn in-house | craft-ui has no LaTeX editor or PDF canvas |
| A5 | PDF through `craft-pdf`/hayro | Same craft-libs set; text extraction needs no external tool |
| A6 | Opt-in AI through `curl`, adapter in the app | Nothing sent by default; move to the shared AI layer (`craft-ai-core`) when it can be pinned |
| A8 | Download official Typst/TinyTeX on request, SHA-256 pinned in code | Machines without a compiler can still build without bundling them |
| A7 | No cloud/realtime; Visual is the semantic rich-text projection of source code, not a separate document model | Scope fixed 2026-11-27, WYSIWYG 2026-12-18, Code/Visual consolidated 2026-12-24 |

## 8. Technical debt

- `ui-egui/src/lib.rs` is still ~2,314 lines (app state, project lifecycle, commands). Already split
  out, without behaviour change: `shell.rs`, `editor.rs`, `pdf_pane.rs`, `bibliography.rs`,
  `tree.rs`, `tests.rs`, `app_dialogs.rs` (confirmation, dialog host, Settings), `ai_flow.rs`
  (selection rewrite, problem explanation), `lifecycle.rs`, `project_flow.rs`, `settings.rs`,
  `workspace.rs`, `designers.rs`, `math_preview.rs`, `gallery.rs`, `perf.rs`, `comments_store.rs`,
  `snippets_store.rs`, `project_search.rs`, `text_index.rs`, `line_editor.rs` and `thumbnails.rs`.
- The editor is an egui `TextEdit` over a galley assembled line by line
  (`highlight::Cache::line_galley`): one key only colours and re-lays out the edited line. Typing
  frame with 5,000 lines: median ~3.5 ms, p95 ~5 ms; the rest is `TextEdit` copying the whole
  buffer per key (UI-PLAN P2b). The `line_editor.rs` spike is the default for Code (typing ~1.5 ms;
  `--text-edit` goes back to TextEdit), and Visual mode always runs on it, with `visual.rs`
  formatting lines outside the caret and folding blocks (preamble, equations, tables, figures);
  `visual_assets.rs` builds equation images (TeX, after allowing builds) and figure images
  (PNG/PDF in the project folder) on a separate thread.
- craft-libs: every crate (UI, host, window, `craft-pdf` and the hayro/vello patches) at one rev
  `39c7c75` since 2026-11-29 (previously `craft-pdf` at `33be356`; same hayro/vello versions, no
  extra download needed).
- Spelling depends on `aspell`; the command catalog lives in `engine::commands()`/the UI palette,
  MCP in `crates/mcp`. The PDF text layer for screen readers is line by line (Paragraph) with
  positions; text selection and keyboard navigation live in `pdf_text.rs`/`pdf.rs`.
