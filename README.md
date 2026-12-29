<h1>
  <img alt="PHO Typeset" src="assets/brand/pho-typeset-animated.svg" width="220">
</h1>

> **Independent prototype.** PHO Typeset is a personal project. It is not an official app.

A local-first LaTeX and Typst editor: projects are folders on your disk, builds use the TeX
distribution or `typst` you already have, and the PDF preview, SyncTeX, bibliography tools and
version history all run on your machine. Native Rust, built on the storytold egui fork and
`craft-ui`.

![PHO Typeset Code editor with file tree and PDF preview in dark theme](docs/images/editor.png)

Actual packaged app on a private Linux virtual display, with the public sample PDF adopted from
disk (shown as unverified). [Dashboard](docs/images/dashboard.png) ·
[Visual editor](docs/images/visual.png) · [Screenshot provenance](docs/README.md#screenshots).

## Features

- **Dashboard:** projects with search, tags, archive and trash (metadata only; files are never
  deleted), new LaTeX/Typst projects, open folder, sample.
- **Multi-project workspace:** open up to 16 projects as tabs in one window; switching restores each
  project's tabs, caret, layout and PDF view through its local workspace snapshot, prompting before
  unsaved changes.
- **Editor:** tabs, file tree and outline, syntax colours, completion for commands, environments,
  citations, labels and files, go to definition (`F12`), equation preview, find/replace, project
  search (bounded literal or regex Find), formatting toolbar (`Ctrl+B`, `Ctrl+I`), word count, command palette (`Ctrl+K`).
- **Code / Visual editor:** Code shows the LaTeX/Typst source. Visual edits that same source in place
  with rich text, including the active line; headings, lists, references and the title draw formatted,
  while display formulas (typeset by your TeX after approving compilation), tables and figures
  are folded blocks. Visual edits through displayed characters (typing, Paste, IME
  preedit/commit/delete-surrounding, Backspace/Delete, arrows, Enter, Copy/Cut and single- or
  multi-line selections keep hidden headings, formatting commands, list markers and reference
  keys in the source; lines holding only structural markup stay hidden and are skipped by caret
  navigation, while folded blocks stay rendered read-only with their source hidden—the preamble
  bar remains an explicit disclosure that opens the preamble source—and `\maketitle` stays the
  generated title/author/date block with the caret at its end, edits leaving the command intact).
  In Visual the Bullet list/Numbered list toolbar actions create lists from plain lines, convert
  `itemize`/`enumerate` (or Typst `-`/`+` markers), and repeat the active kind to remove a simple
  list without exposing raw environment markers; the Format menu's Center/Flush left/Flush right
  actions similarly create, convert or remove `center`/`flushleft`/`flushright` wrappers (LaTeX),
  leaving lists/folds/complex selections unchanged. The `\centering` declaration and
  unsupported or complex figure/table internals still need Code. Checked supported simple table
  cells, existing figure captions, image changes and simple equations have explicit Visual actions
  and Undo. No general editable TeX tree. Code remains the default; older saved Visual and
  WYSIWYG modes both reopen as Visual.
- **Compile** (`Ctrl+Enter`): `latexmk`, pdfLaTeX, XeLaTeX, LuaLaTeX or `typst` as external
  processes, in the background, cancellable; optional `typst-version`/`tex-version` pins in
  `pho-typeset.toml` are checked before building; the last good PDF is kept; problems are clickable
  and explained locally; the raw log is searchable. An experimental in-process retex backend is
  available opt-in on Unix, with sandbox status shown before building. External builds retain fresh
  staging; verified new Save/source-attempt ownership and accepted PDF/SyncTeX identity guard current
  output. Visible-first raster scheduling and same-generation exact-scale texture reuse improve
  preview handling, but no measured long-document compiler speedup is claimed.
- **PDF:** zoom, thumbnails, colour inversion, text search and selection (mouse or keyboard),
  local region annotations with notes, SyncTeX both ways (LaTeX), text exposed line by line to
  screen readers. Fullscreen Presenter is available for the accepted PDF; PDF export and source ZIP
  remain supported. Make a copy uses checked saved project sources; a new in-project ZIP is allowed,
  but an existing in-project destination is refused.
- **Safety:** autosave, atomic writes, crash-draft recovery, local snapshots with diff and restore,
  explicit approval before a project's first build, `-shell-escape` off by default.
- **Bibliography:** read and check `.bib` files, edit individual fields while preserving untouched BibTeX expressions, search OpenAlex, DBLP or arXiv and
  insert references, import a DOI (Crossref), from a running Zotero, or from RIS/CSL-JSON files.
- **Review & submission tools:** anchored review comments with threaded replies, suggestion-mode
  edits with live diff and Accept/Reject, and export/import; Submission check for common LaTeX references/figures and Typst `@key` references, with local grammar
  findings, PDF metadata/fonts and an opt-in rule-based PDF/A-2b/2u/3b/1b and PDF/UA-1 validator.
- **Git (local):** status, history, diff/staged views, commit, branch switching/creation/deletion,
  ignore build artifacts, explicitly confirmed fetch/push/remote-branch deletion, and read-only
  PR/MR status/checks via the installed `gh`/`glab` CLI after showing the exact command; no stored
  credentials. **MCP server:** read-only over stdio by default, with opt-in preview/apply write and
  confirmed build tools.
- **Optional AI** (off by default): explain a problem, check grammar or rewrite a selection, or
  propose edits across checked source files with per-change diff approval and Undo, always after
  showing the exact request and explicit one-shot Send consent. Reviewed multi-file proposals have
  checked Apply/Undo. Keys come from environment variables or, after explicit opt-in, the
  system keychain; they are never written to project files or logs.
- English and Vietnamese UI, light and dark themes, keyboard access and screen-reader names for the controls.

Not included: real-time collaboration, cloud sync, automatic tracking of every keystroke, and
TeX-level page layout editing. Markdown/HTML/DOCX export was removed from the Typeset
roadmap. No verified incremental compiler cache, long-lived new backend or current-page-only
compile is shipped. The 100/200/300-page full benchmark and native acceptance are not established.
Details and limits: [docs/PRODUCT.en.md](docs/PRODUCT.en.md). Current merged work and outstanding
acceptance: [roadmap status (EN)](docs/ROADMAP-STATUS.en.md) / [roadmap (VI)](docs/ROADMAP-STATUS.vi.md).

## Run it

Rust 1.98 or newer (including Windows dependencies for native filename comparison). The desktop app needs the usual Linux windowing libraries for `eframe`.
Building needs a local TeX distribution and/or `typst` 0.8+; tests do not.

```sh
cargo run -p pho-typeset                      # dashboard
cargo run -p pho-typeset -- --sample          # open the bundled sample
cargo run -p pho-typeset -- path/to/project   # or a folder / main file

cargo run -p pho-typeset-cli -- build sample/hello --trust-project [--timeout SECONDS] [--json]
cargo run -p pho-typeset-cli -- diagnose sample/hello
cargo run -p pho-typeset-cli -- bib sample/bibliography
```

Only build projects you trust: approval is not a sandbox, and TeX or Typst can read and write files
(Typst may also fetch packages).

## Linux package

On Debian/Ubuntu, build a native `.deb` with `./scripts/package-linux.sh`. It requires the Rust
build dependencies above plus `dpkg-dev`, `desktop-file-utils` and `binutils`. Packages and SHA-256
checksums are written to `target/packages/`. The package contains the desktop app, CLI, launcher
and icon, but no TeX/Typst distribution; install missing compilers through **Help → Install
compilers…** after opening the app.

Install the generated package with `sudo apt install ./target/packages/pho-typeset_0.1.0_amd64.deb`.
Runtime library dependencies are computed with `dpkg-shlibdeps`. A package built on Ubuntu 24.04
is not guaranteed to run on older distributions; build on the oldest distribution you support.
The installed app's Sample shortcut writes a per-user embedded copy; the source checkout is not
required.

## Windows package

Run `./scripts/package-windows.ps1` in PowerShell 7 on Windows with the Rust MSVC toolchain and
Visual Studio C++ build tools installed. The portable x64 ZIP and checksum are written to
`target/packages/`. Extract the whole ZIP, then launch `pho-typeset.exe`; the CLI is
`pho-typeset-cli.exe`. Install Microsoft's Visual C++ 2015–2022 x64 runtime if needed.
The preview is unsigned and may trigger SmartScreen. Windows process cancellation uses
`taskkill /T` for compiler and Git jobs to stop their child processes too.

The **Release preview** workflow builds Linux, macOS and Windows on native runners and publishes a
GitHub prerelease only after all package jobs succeed. Push a new `vX.Y.Z-preview.N` tag or run
it manually with a new preview tag. The packages include runtime notes and licenses; TeX and Typst
are never bundled. The latest published prerelease can lag behind `main`; check the GitHub release
page and its build run for the tag you download, or build from `main` when verifying recent fixes.

## Develop

```sh
./scripts/ui-check.sh     # colour/i18n guards, UI ratchet, fmt, clippy -D warnings, tests
./scripts/security-check.sh  # the above plus MSRV check and cargo deny (licences, advisories, sources)
```

CI runs the same checks; the process and agent rules are in
[docs/SECURE-SDLC.en.md](docs/SECURE-SDLC.en.md) and the threat model in
[docs/SECURITY.en.md](docs/SECURITY.en.md). Report vulnerabilities per [SECURITY.md](SECURITY.md). Start with [docs/README.md](docs/README.md); project rules for agents are
in [CLAUDE.md](CLAUDE.md).

## License

MIT or Apache-2.0, at your option. Third-party assets are listed in
[ATTRIBUTION.md](ATTRIBUTION.md). Third-party names and logos (including Craft and ArtCraft)
belong to their owners.
