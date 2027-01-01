# PHO Typeset product

**Tiếng Việt:** [PRODUCT.vi.md](PRODUCT.vi.md)

**Updated:** 2026-12-27. **Status:** personal prototype, works, tested. This file says what PHO
Typeset *is*, *what it can do today* and *what it deliberately does not do*. The UI plan is in
[UI-PLAN.vi.md](UI-PLAN.vi.md); architecture is in [ARCHITECTURE.en.md](ARCHITECTURE.en.md).

## 1. Positioning

A **local, single-user** LaTeX and Typst editor with an experience close to Overleaf, except:

- a project is a folder on disk; no account, no upload;
- builds use **already installed** TeX Live / MiKTeX / MacTeX or `typst`, run as external processes;
  if the machine lacks them, **Help → Install compilers…** (or `pho-typeset-cli setup`) downloads
  official Typst or TinyTeX into the user's folder after confirmation
  ([TOOLCHAIN-SETUP.en.md](TOOLCHAIN-SETUP.en.md));
- a native Rust app (egui fork + `craft-ui`) following PHO principles.

**Out of scope (decided):** real-time collaboration, cloud/shared history, automatic tracking of
  every keystroke, bundling or linking the TeX/Typst compilers, TexLab.

**Editor modes (updated 2026-12-24):** **Code | Visual**, with Visual using the semantic rich-text
behavior formerly named WYSIWYG. Visual edits the same source: every supported prose line,
including the caret's, is formatted and maps caret moves, typing,
Paste, IME preedit/commit/delete-surrounding, Backspace/Delete, Enter, Copy/Cut and multi-line
selections on semantic lines through the displayed characters while keeping hidden markup; lines
holding only structural markup stay hidden and caret movement skips them, folded blocks stay
rendered read-only with their source hidden (the preamble bar remains an explicit disclosure to
edit the preamble source), and `\maketitle` is drawn as the generated title/author/date block with
the caret at its end, edits leaving the command intact. No separate document model, no TeX page
typesetting (see UI-PLAN, phase V). In Visual, the Bullet list/Numbered list toolbar actions
create, convert and remove simple list environments/markers semantically; Format menu's
Center/Flush left/Flush right create, convert and remove `center`/`flushleft`/`flushright`
wrappers (LaTeX only) while leaving lists, folds and complex selections untouched. The `\centering`
declaration and unsupported/complex figure/table internals still require Code; checked simple table cells, existing figure captions, image changes and simple equations have explicit Visual actions and Undo. Older saved Visual/WYSIWYG settings and workspace snapshots both open in Visual; Code remains the default.

## 2. Two screens

1. **Dashboard** — project list (search, sort, add/remove colored tags), Recent (last opened),
   Favorites, Templates, Workspace, Archive, Trash; create a LaTeX/Typst project, open a folder, open a sample. Templates offers 8 templates (article, report,
   letter, book, Beamer slides, Typst note/report/letter) with previews. The registry is metadata
   only: archive/trash/removing from the list never deletes files.
2. **Editor** — left rail, side panel (file tree + outline, project search, bibliography, Review, AI Agent), file tabs,
   formatting toolbar, Code or Visual editor, PDF pane, status bar.
   Drag a divider to resize; drag toward the edge or double-click to collapse the sidebar or PDF.
   Pull from the edge or double-click again to reopen. Drag the horizontal divider to resize the tree and outline.
   `Ctrl/⌘+Shift+M` toggles focus mode without replacing the saved layout. Use **Layout → Reset layout**
   to balance the editor and PDF. The zoom menu accepts 25–400%, fit width, fit height and fit page.

## 3. Features that exist

| Area | What it does | Known limits |
|---|---|---|
| Project | Main-file detection (`pho-typeset.toml` → `--main` → `main.tex`/`main.typ` → single source); create/rename/delete/import files; drag files in; rename project; Make a copy of checked saved sources; download source `.zip` (without build output; new in-project ZIP allowed, existing in-project destination refused); optional `typst-version`/`tex-version` pins in `pho-typeset.toml` checked before building | One app instance (locked registry); up to 16 project tabs per window |
| Editing | LaTeX/Typst syntax colours, line numbers, tabs, project-wide outline, breadcrumbs, go to definition (`F12`), completion for commands/environments/citations/labels/files, equation preview on hover, Insert snippets, math symbol table, formatting toolbar (`Ctrl+B`, `Ctrl+I`), command palette `Ctrl+K`, Vim keys for the Code editor (Normal/Insert/Visual, registers, macros, `/` `?` search; View → Vim keys, `--vim` or `TYPESETCRAFT_VIM`), Visual mode: edit source in place, formatted headings/lists/references, Visual edits the caret's formatted line and semantic-line selections through displayed characters while preserving hidden markup, IME and Copy/Cut use visible text, preamble/equations/tables/figures folded into blocks (equations typeset by TeX after approving compiling; PNG/JPEG/PDF figures); Insert → Figure/Table/Equation designer builds LaTeX/Typst source for a figure, table (booktabs, paste CSV/TSV) and equation (with TeX preview) | 5,000-line file: typing ~3.5 ms/frame (median), p95 ~5 ms, not yet within the 4 ms budget (UI-PLAN P2b) |
| Search | Find/Replace in file (`Ctrl+F`, `Ctrl+Shift+F`), find in project (`Ctrl+Shift+G`) including unsaved buffers, Match case (Aa, on by default), Whole word (off), per-file returned-hit counts and keyboard navigation; replace across the project with preview/confirm (bounded regex Find is also supported) | ≤ 500 results / 64 MiB; pattern compile budget 10 MiB; no accent stripping or Unicode normalization |
| Saving and data safety | Autosave 1.5 s (can be turned off), atomic writes, refuse overwrite when the file on disk changed, crash recovery drafts, complete bounded snapshot history (≤ 50 unlabelled snapshots; labelled snapshots are never pruned) with label filtering, arbitrary snapshot-to-snapshot or checked current-source diff and verified backup before restore; per-file restore reports partial progress | Edits after the last checkpoint cannot be recovered; old snapshots do not prove historical completeness |
| Compile | `Ctrl+Enter`; `latexmk`/pdfLaTeX/XeLaTeX/LuaLaTeX, `typst` ≥ 0.8; background, cancellable; fresh external staging, exact Save event and known source-attempt retirement, accepted request/PDF/SyncTeX identity; keeps the last good PDF; build on save (optional); project trust must be confirmed before the first build; `-shell-escape` off unless the project is trusted and opts in; raw log searchable; draft mode (Compile ▾ → Draft mode (skip images), `\PassOptionsToPackage{draft}{graphicx}` for latexmk); experimental opt-in retex backend on Unix showing sandbox status | Typst may fetch packages over the network; retex is unavailable on Windows; draft mode only affects latexmk |
| Present | View → Present opens a separate fullscreen window for the current PDF (editor stays in the main window); arrows/PageUp/PageDown/Space change pages, Home/End jump to first/last, Esc exits; with Beamer, reads `\note{…}` of the frame through SyncTeX and shows an overlay counter (e.g. 2/4) when a page has several overlays | Needs a compiled PDF; notes/overlays need LaTeX SyncTeX |
| Problems & Submission check | TeX/BibTeX/Typst log into clickable errors/warnings; local explanations, one-line fixes when certain; preflight checks citations/refs/figures, supported literal LaTeX/Typst local dependencies, local grammar and PDF metadata/fonts | Log analysis is heuristic; grammar catches common patterns only |
| PDF | Rendered with `craft-pdf`/hayro, 1:1 pixel crispness; visible-first raster scheduling, same-generation exact-scale texture retention, zoom, fit width, page, thumbnails, invert colours, text search, select text across pages by mouse or keyboard and copy, export a copy; local region annotations with note hover, stored per project; SyncTeX forward/inverse (LaTeX); line-by-line text for screen readers; rule-based PDF/A-2b/2u/3b/1b & PDF/UA-1 check (not certification) | A PDF without a text layer cannot be searched or read |
| Bibliography | Read `.bib`, check duplicates/missing fields, edit title/author/year/venue, insert `\cite`; search OpenAlex/DBLP/arXiv for references; import DOI (Crossref), Zotero (localhost), RIS/CSL-JSON | No Mendeley API |
| Spelling | Through local `aspell` (optional), user dictionary | No advanced grammar (only local preflight patterns); ≤ 1 MiB |
| AI (off by default) | Explain a problem; fix grammar or make a selection concise; multi-file edit of checked source files with per-change diff approval and Undo; exact one-shot preview and explicit Send; reviewed A5 proposal Apply/Undo; AI Agent left-rail LaTeX writing composer with explicitly selected `.tex` context, provider/model metadata and local transcript of accepted requests and validated summaries | Independent requests only; earlier turns not sent; bounded transcript in memory, cleared when project replaced/closed. See [AI-PLAN.en.md](AI-PLAN.en.md) |
| Other | Word count (active file; LaTeX literal prose, headings and math are counted lexically, without macro expansion; source character and non-empty-line fields remain unchanged; Typst counts literal markup, smart quotes, supported adjacent literal content blocks and completed equations, excluding code/metadata/labels/references/raw code and nested comments without code evaluation (32 nested levels, conservative for incomplete input); LaTeX Project sources follows only literal input/include from the selected checked main, counts unique reachable source files once with unsaved buffers winning, and reports per-file totals, repeated/cyclic links, omissions and limits of 256 files/16 MiB/4096 include records/128 detail rows; no system search, macro or conditional evaluation; LaTeX Sections reports flat literal heading ranges in the live active file (heading words included, pre-heading bucket, additive word/header/math totals, up to 512 detailed headings plus aggregate tail, titles capped at 160 characters; no cross-file hierarchy); Typst Sections uses the same flat additive report and bounds from the existing markup scanner, with literal = heading levels and supported explicit heading content (level left unknown without code evaluation), including absolute source ranges through nested literal content; Typst Project sources uses the same bounds/unique-file graph for top-level literal include only (exact .typ inventory paths, source-relative or project-root slash; imports, nested/evaluated code and dynamic/package paths not followed)); nonmodal Review sidebar (this file/project, resolved/unresolved, quote and diff, guarded source jump, local Accept/Reject with explicit Save and transaction-scoped Undo); existing Comments dialog (reply, suggestion, export/import); suggestion mode from a selection or AI result with live diff and Accept/Reject; local Git (status/diff/commit/branch/fetch/push/delete remote branch with confirmation); read-only GitHub/GitLab PR/MR status and checks through installed `gh`/`glab` CLI after showing the command; MCP server over stdio; template library; settings (Editor, Compiler, Appearance, Spelling, AI), light/dark, English + Vietnamese | Some rare secondary strings remain untranslated and show English |
| CLI | `pho-typeset-cli build|retex|diagnose|bib|mcp|setup|version … [--json]` shares the engine; Ctrl+C stops the build and its TeX process tree (code 130), `--timeout SECONDS` (code 124) | retex is experimental, Unix-only |

Citation/reference submission checks and citation usage recognize supported literal LaTeX,
natbib/biblatex/cleveref commands, including multiline key lists, simple range endpoints
and direct nesting in known prose wrappers. Diagnostics point to the actual key line;
comments, escaped control symbols, hidden math/verbatim, wildcard `\nocite{*}`, configuration
commands and unsupported macro bodies do not supply literal citation keys. Argument scan is
bounded (16 KiB per command, 32 grouping levels), not macro expansion, a complete TeX parser,
or proof of submission readiness. Direct literal LaTeX includegraphics (starred and multiline supported options/argument)
is an advisory at the filename line using checked project-root-relative filenames and
common extensionless image variants; outside-root paths are reported without host probing.
For a checked standalone LaTeX compile-root source, a single direct preamble
`\graphicspath{{figures/}{plots/}}` also supplies directory candidates for
literal figure uses in that same document body (up to 32 local directories,
1 KiB each and 16 KiB per declaration; checked source snapshot required).
Repeated, nested, dynamic or conditional declarations, traversal, absolute
paths, source includes/imports and custom graphics search rules grant no
extra directory evidence; the ordinary literal advisory remains. No host
search, macro evaluation or compiler resolution is inferred. Citation rename requires a LaTeX-only project (mixed Typst sources and missing/duplicate bibliography definitions are rejected) and uses the same exact supported literal LaTeX key spans (not macro/Typst/.bib metadata text). The checked project source inventory is bounded to 512 checked source paths and 64 MiB of sampled disk/live text and 64 MiB of changed output (per-file editor size limit enforced before expansion); unreadable/conflicting/malformed or ambiguous sources, shared file identities and unresolved recovery drafts fail closed. Preview issues a single-use token bound to all checked bytes and the project; apply requires the token, revalidates pinned file identities and exact bytes before opening any unopened tabs, changes buffers only, and preserves atomic Undo. API/MCP callers must now preview before apply and pass the resulting token.
Bibliography usage counts scan only TeX/Typst sources, never open bibliography metadata.
The existing bibliography panel distinguishes observed LaTeX nocite wildcard and unsupported
literal citation expressions or unreadable source files; literal counts remain evidence only,
not a proof that any particular entry is used or unused by the compiled document.
Native LaTeX citation insertion is available only for an active checked TeX source. Picker
targets retain the exact source/caret, revision and activation/file identity; a stale target
or malformed/missing/duplicate checked bibliography key is rejected (128 checked bibliography paths / 16 MiB aggregate sampled text; standard macros and dependent fields are tolerated without evaluation). Insertion preserves
selected text and moves the caret past the inserted literal citation; no disk write.
For supported explicit LaTeX label references, Go to Definition (F12) visits the unique
actual literal key in the checked TeX inventory, including multiline definitions and unsaved
buffers. Comments, verbatim and hidden macro bodies do not supply definitions; duplicate,
unreadable, over-limit (512 sources / 64 MiB sampled text) or conflicting checked sources,
a changed source inventory or unresolved recovery provide no target. Missing LaTeX citations do not fall through to document labels.
Supported literal LaTeX/BibLaTeX citation and reference completion recognizes starred,
optional-note and multiline forms, preserving adjacent keys and exact UTF-8 source.
F12 uses checked complete literal invocations and does not navigate from comments or
verbatim; unrelated provider, file and Typst routes remain separate. Citation definitions must be
unique checked live BibTeX keys; missing, malformed, conflicting or duplicate sources
produce no destination.
LaTeX label completion uses checked TeX-only literal definitions, with each open buffer
replacing its own cached source entries (not merging stale labels). Comments, verbatim
and hidden macro bodies do not supply choices. Unopened sources update at index refresh;
unchanged editor frames do not reread disk or re-lex open text. An explicitly opened new
TeX file inside the pinned project contributes only while open, after checked original bytes.
Find References for supported literal LaTeX keys works with the external compiler,
without a prior Retex build. It reports exact checked source positions and separates
label/citation namespaces, includes literal definitions on request, identifies duplicate
definitions, and marks unchecked/incomplete or capped (500 rows) results. Literal evidence
is not macro expansion or proof of compiled resolution. Stale row source bytes/revision
are rejected before navigation; no source writes.
The same checked LaTeX citation references can start at the exact key of a unique parsed
entry in a checked `.bib` buffer, including unsaved edits. Field text is not a key origin;
duplicate definitions or incomplete/malformed checked sources withhold navigation rows.
Only LaTeX literal uses are listed (not Typst or metadata); declaration inclusion is optional.
Forward SyncTeX retains the exact selected source line/page and prefers its first actual text
point when present, rather than an outer line-box margin; box-only entries keep their old target.
When TeX emits an explicit complete source path containing spaces, the warning
file stack retains that exact path; ambiguous segments are not guessed or probed.
LaTeX warning line attribution is limited to its own diagnostic record; no-line
warnings cannot borrow a nearby warning line, and supported MessageBreak continuations
retain their actual source line.
Build diagnostics distinguish actual Biber log headers from BibTeX and retain Biber WARN,
ERROR and FATAL causes. Biber's temporary converted source locations are displayed as diagnostic
text rather than misleading editor jump targets.
Submission Check also tracks supported literal label definitions separately for LaTeX and
Typst; comments/verbatim/raw text and Typst code label values do not establish a label,
while supported LaTeX display/environment labels remain eligible. Every repeated literal definition is an
advisory at its source line, not a proven compiler duplicate (alternative documents or
conditional execution may differ). The global completion/hover/write index is unchanged.
Submission Check also reports every parsed occurrence of duplicate citation keys in checked
local bibliography files, including unsaved buffers, at its project-relative path and entry
line. These are source advisories, not proof that alternate bibliographies are loaded together;
duplicate DOI values alone do not trigger this advisory. No source is changed.
For a checked LaTeX compile-root source with directly declared local bibliography files,
Submission Check additionally flags a literal citation whose unique checked entry is only
in another bibliography file. Unsupported dependency paths, includes, bibliography scopes,
malformed or stale checked inputs suppress this advisory. It describes direct source evidence,
not compiler citation resolution. Project-wide citation membership and duplicate-key advisories
now share a fresh, read-only checked bibliography sample (including unsaved edits) each time
Submission Check runs, without replacing the editor's cached bibliography. Stale inventory,
conflicting buffers, unreadable/malformed sources, pending drafts or the checked limits
(512 files, 64 MiB sampled source and 100,000 entries) withhold bibliography-dependent findings
and report an incomplete check instead; other source checks continue. No new paths are adopted.
Supported LaTeX citation completion requests use the same fresh checked evidence for unique,
valid literal keys. An unchanged interactive popup reuses its exact source/caret snapshot rather
than reading disk every frame; accepting a row revalidates it, rejects stale keys, and refreshes
the request without editing the buffer. Other completion routes are unchanged.
Direct Typst literal `#cite(<key>)`, `#cite(label("a/b"))` with a plain unescaped
string, and `#ref(<key>)` are checked at the actual key line. Citations require a
bibliography key; normal refs may target either a bibliography key or a document
label; an explicit literal `form: "page"` requires a document label. Shorthand
`@key` follows the pinned Typst v0.15.1 literal-key grammar: Unicode XID continuation
(including combining marks), underscore/hyphen, interior period/colon, and strips
trailing period/colon from shorthand only. Angle labels keep literal punctuation
and all key bytes are preserved without Unicode normalization. Read-only citation usage includes possible normal
refs/cites but not explicit page-only refs. Computed arguments, unknown code,
nested calls and set/show rule evaluation remain out of scope.
Typst local dependency advisories recognize direct plain-string `#image(...)`,
`#figure(image(...), ...)`, literal `#include`/`#import`, and
`#bibliography` with one literal file or a complete array of literal files.
Paths are normalized lexically relative to their source file, or to the project
root with a leading slash. Findings compare only against the project's existing
checked file inventory, and report missing-in-inventory or a path leaving the
root at the actual string line. The existing project refresh updates inventory.
This does not probe the host filesystem, resolve packages, evaluate dynamic
paths, parse YAML bibliography keys, or prove the file can compile; escaped,
computed, remote/package and unsupported nested paths are excluded.
LaTeX local dependency advisories cover direct braced `\input`, `\include`,
`\bibliography` comma lists and `\addbibresource` with plain local options.
They use the PHO compiler's project working directory (not a child source's
directory), exact name/default `.tex` for extensionless input, `.tex` include,
`.bib` bibliography and the full addbibresource filename. The same checked
inventory comparison applies; no TeX/Kpathsea/system class/package search,
macro/conditional/includeonly evaluation or host path probing. Absolute,
remote, glob and unsupported dynamic paths are excluded. Existing LaTeX
figure checking remains unchanged.

## 4. Not there yet (possible later)

- Long-document 100/200/300-page full correctness and timing matrix, actual new FAC0 capture and native display measurement **NOT_RUN**. Existing fresh external compilation remains; no verified production incremental cache, new persistent backend or current-page-only preview.
- Markdown/HTML/DOCX export is removed from the active Typeset roadmap, not deferred. PDF, ZIP and fullscreen Presenter remain. Optional secondary native PDF viewer and A3/A4 AI proposals require separate decisions.
- Current acceptance and merged evidence: [roadmap status](ROADMAP-STATUS.en.md).

- **Native acceptance of integrated title bar (R1 roadmap):** implemented and covered by
  focused headless tests, including Linux/Windows caption buttons to the right of Layout
  (Dashboard top row too), blank-region drag/double-click, resize commands and guarded Quit.
  Native macOS traffic lights stay left; unsupported desktop capability or the user's
  Use system title bar preference retains native decorations. Actual native window-manager
  drag/resize/snap, keyboard/accessibility and monitor/DPI QA still required
  ([UI-PLAN.en.md, §10.14](UI-PLAN.en.md)).

- A larger template gallery.
- Spelling with `craft-proof` instead of `aspell`; AI through the shared AI layer (`craft-ai-core`).
- Advanced printing.

## 5. Quality criteria

- No data loss: every write is atomic; no UI action deletes user files without confirmation.
- Every control is keyboard usable and has an AccessKit name; both themes meet contrast (tested).
- Nothing is sent over the network unless the user reviews it and presses send.
- Synthetic/CI checks are not native release acceptance or measured compiler speed.
- Performance follows the budgets in [UI-PLAN.vi.md](UI-PLAN.vi.md) §5.
