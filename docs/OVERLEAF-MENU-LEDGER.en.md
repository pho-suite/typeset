# PHO Typeset: M0 menu route ledger

[Tiếng Việt](OVERLEAF-MENU-LEDGER.vi.md) · [Feature and menu roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md)

**Decision record, 2026-12-24 — R0 inventory/planning only.** Source inspected at main
`7402403a5b41c4ca3eef1863450077ab0593c5b6` (PR48) and the PR49 roadmap candidate
`e8fe44068d0ab20c87961ac39a29cb4d6a015fb2` (identical UI source). No runtime route is
changed or removed by this document; the rightmost columns are proposed destinations, not
shipped features or verified replacement routes. Reconcile this ledger against the exact
implementation/rebase candidate, particularly F03/F05/F07, before removing any legacy route.
No build, new permission, network action, storage schema or security decision is authorized here.

**Current status:** [Roadmap status index](ROADMAP-STATUS.en.md). M0 #54 is merged as inventory only. Sections 1–7 preserve the historical audit and proposed destinations. The new §8 reconciles the merged runtime through #60 at exact main `9eec75cc07e8f4903336b1c004720ad4d99fb47e`; use its current predicates and handler boundaries, then recheck the actual M1 candidate before any alias or route removal.

**Current paths on main (25 December 2026, PR80 `e30e678`):** scoped M1a #65/#67, palette opening/focus #74, [M1b-1 File/Edit #75](M1B-FILE-EDIT.en.md) and [M1b-2 other roots #76](M1B-OTHER-MENUS.en.md) are merged. Use the one-level paths in those evidence pages rather than the historical flat paths below (e.g. File → File on disk/Project tools, Edit → Search/Preferences, View → Layout/PDF zoom & navigation, Format → Styles). All old leaf guards/handlers and 22 public IDs remain; the Dashboard distinct menu and shared top Layout stay. Sections 7–10 are original plans/audited candidates, not current merge status. Comprehensive M2/native routing QA remains open. Keep the historical proofs unchanged.

## 1. Reading the ledger

All source filenames refer to `crates/ui-egui/src/` at the audited SHA.
**A** = enabled at the editor-root menu when the surrounding UI permits it;
**P** = session has project; **D** = active document; **L** = not a Typst project;
**PDF** = baseline `loaded_pdf.is_some()` flag (not proof of decoded pages, verified identity
or current build). **C** = Ctrl on Linux/Windows, Command on macOS. Gates in the tables are
actual row predicates, not substitutes for handler checks; e.g. a row shown without D may
still report the existing checked "open a source file" error. Never weaken the action boundary.
The six top-level menus already occur in the order File, Edit, Insert, View, Format, Help.

## 2. Complete editor-root menu inventory

### File
`shell.rs:70–150`; 22 rows on non-Windows, 21 on Windows

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Restore unsaved changes… | pending recovery count > 0 | `confirm(RecoverDrafts)` | Prominent recovery banner + named action. Keep File until the banner is reachable in every relevant screen. |
| History… | P | `open_history` | Top History / project-title menu; same history screen. |
| Open project… | A; C+O | `OpenProject → show_project_dialog` | Open ▸ Project; retain Dashboard route. |
| Open file… | A | `show_file_dialog` | Open ▸ File; same picker. |
| Import project from ZIP… | A | `import_zip_project` | Import ▸ Project ZIP; keep existing bounded import and lifecycle. |
| Import file… | P | `show_import_dialog` | Import ▸ File; retain Files header and folder-targeted context. |
| Export PDF… | PDF | `ExportPdf → export_pdf` | Export ▸ PDF; keep toolbar and title route, subject to F07 current-file/stale-export check. |
| Download source (.zip)… | P | `DownloadSource → download_source` | Export ▸ Source ZIP; title menu remains. |
| Version control… | P | `open_git` | Named Git action / palette. No operation when opening group. |
| Check for submission… | P | `open_preflight` | Project title; local check, not remote Submit. |
| Compile with retex (experimental) | non-Windows; check | `build_retex (transient)` | Compiler surface, same existing opt-in. Never persist it or grant confinement/trust by navigation. |
| Word count | D | `WordCount → open_word_count` | File direct, no new counting algorithm. |
| New LaTeX project… | A | `show_new_project_dialog(Article)` | Dashboard / named entry; preserve dedicated template selection. |
| New Typst project… | A | `show_new_project_dialog(TypstNote)` | Dashboard / named entry; preserve dedicated template selection. |
| New from template… | A | `NewFromTemplate → template_open/focus` | File New project…; same template chooser. |
| Open sample | A | `show_sample` | Dashboard / welcome / named action, retain existing route until tested. |
| Dashboard | A | `request_release(Dashboard)` | Named Dashboard action / palette. Do not assign screen directly. |
| Save | dirty D; C+S | `Save → save(false)` | File direct; explicit checked save. |
| Save all | any dirty document; C+Shift+S | `SaveAll → save(true)` | File direct; preserve partial/error semantics. |
| Compare file with disk | D | `file.compare_disk → FileComparison` | Named active-file action in Files; never silently retarget clicked nonactive row. |
| Reload clean file from disk | D clean, no pending draft | `reload_clean_file → file.reload_clean` | Named active-file action in Files; same dirty/draft guard and editor reset. |
| Quit | A | `request_release(Quit)` | Named Quit + native/integrated close; preserve File row until checked path works. |

### Edit
`shell.rs:152–207`; 15 rows

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Undo | D; C+Z | `undo_redo(false)` | Direct; correct editor/history and focus. |
| Redo | D; C+Shift+Z | `undo_redo(true)` | Direct; same editor handler. |
| Select all | D; C+A | `select_all` | Direct; same actual editor selection. |
| Toggle comment | D | `apply_format(ToggleComment)` | Editor/context or Format, plus named action. |
| Find… | D; C+F | `Find → search.open(false)` | Direct, find only. |
| Find and replace… | D; C+Shift+F | `FindReplace → search.open(true)` | Find bar Replace and named command; open UI, not replace immediately. |
| Replace in open files… | D | `ReplaceInProject dialog` | Named action near Project Search; preserve preview/confirmation and D gate. |
| Find in project… | P; C+Shift+G | `FindInProject → open_project_search` | Rail / named palette; exits Focus and focuses search. |
| Find in PDF… | PDF | `ShowPdf → pdf.open_search` | PDF toolbar or named action; reopen preview if hidden, then search. |
| Check spelling… | D | `check_spelling` | Named Spelling action, not just dictionary settings. |
| Autosave | A; check | `autosave` | Editor settings (already exists) / named action; don't change commit timing or policy. |
| Settings… | A | `Settings → open_settings(Editor)` | File Settings and rail. |
| Local reference library… | A | `open_local_references` | Named global action and Settings ReferenceLibrary, including no project and Typst. |
| AI multi-file edit… | P | `open_ai_agent` | Existing named AI/palette; separate request preview and Send. |
| AI settings… | A | `open_settings(Ai)` | Settings AI; no automatic provider send. |

### Insert
`shell.rs:209–309`; 17 rows in LaTeX, 11 in Typst

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Citation… | L, D, bibliography entry_count > 0 | `cite_open; clear query` | Direct, same citation chooser. |
| Refresh bibliography | L | `refresh_bibliography` | References (same local refresh; honor pending reference). |
| Find references… | P | `open_discover` | Named References discovery; not editor semantic Find references. |
| Import DOI… | P | `doi_open/focus; clear preview/error` | References named action; existing explicit network preview. |
| Import from Zotero… | P | `zotero_open/focus; clear items/error` | References named action; existing explicit localhost workflow. |
| Import bibliography file… | P | `import_bib_file` | References named local import. |
| Math | A; handler requires D | `apply_format(Math)` | Math ▸ Inline; existing semantics. |
| Link | A; handler requires D | `apply_format(Link)` | Direct. |
| Cross reference | A; handler requires D | `apply_format(CrossReference)` | Direct. |
| Figure | A; handler requires D | `insert_text_at_cursor(FIGURE)` | Figure ▸ Quick figure, project-language source template. |
| Table | A; handler requires D | `insert_text_at_cursor(TABLE)` | Table ▸ Quick table, project-language template. |
| Equation | A; handler requires D | `insert_text_at_cursor(EQUATION)` | Math ▸ Block equation, current source template. |
| Snippets… | A | `open_snippets` | Direct; existing snippets dialog. |
| Figure designer… | L; handler requires P | `open FigureDesigner(root)` | Figure ▸ Designer; current captured root. |
| Table designer… | L | `open TableDesigner` | Table ▸ Designer; current language gate. |
| Equation designer… | L | `open EquationDesigner(preview_enabled = build_trusted)` | Math ▸ Designer; same trust gate for preview. |
| Symbol… | L | `symbol_open/focus` | Direct; do not invent Typst symbol picker. |

### View
`shell.rs:837–903`; rows depend on project, PDF and supported platform

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Command palette… | A; C+K | `palette.open` | Direct; keep platform chord. |
| Symbol info | D | `open_semantic_info` | Named semantic editor action. |
| Review comments | P | `open_review` | Review rail/named; exits Focus, shows panel, invalidates view. |
| Comments… | P | `open_comments` | Review Manage / named; keep mode-aware store and unsaved draft gate. |
| Table cells… | D, L | `open_table_cells` | Named editor action. |
| Headings… | D, L | `open_headings` | Named editor action. |
| Vim keys | A; check | `vim (transient)` | Editor preference surface / named. Do not add persistence. |
| System / Light / Dark | A; 3 radio rows | `components::theme_menu` | Appearance existing three choices; preserve explicit preference semantics. |
| Language | A; submenu EN/VI | `i18n::languages/set_language` | Appearance existing language chooser. |
| Layout group (all rows below) | A; conditional native row | `layout_menu` | View Layout group or real nested Layout ▸; top Layout remains. |
| Zoom in | PDF; C+Equals or C+Plus in actual key dispatch | `ZoomIn → pdf.zoom_in` | PDF zoom ▸; toolbar/palette. |
| Zoom out | PDF; C+- | `ZoomOut → pdf.zoom_out` | PDF zoom ▸; toolbar/palette. |
| Present | PDF, page count > 0 | `start_presenting` | Direct; current fullscreen presenter only. |
| Fit width | PDF; C+0 | `FitWidth → pdf.fit_width` | PDF zoom ▸; toolbar/palette. |
| Go to definition | P, D; F12 | `go_to_definition` | Named semantic editor action; F12 remains. |
| Find references | P, D | `find_references` | Named semantic editor references; distinct from discovery. |
| Jump PDF to cursor | P, L, UpToDate PDF | `sync_forward` | Named SyncTeX action, preserve checked current accepted generation in F07. |

### Format
`editor.rs:1755–1805`; the top menu gates all rows on D; 15 LaTeX / 12 Typst

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Bold | D; C+B | `apply_format(Bold)` | Direct; same Code/Visual action. |
| Italics | D; C+I | `apply_format(Italic)` | Direct; same Code/Visual action. |
| Bullet list | D | `apply_format(BulletList)` | Direct. |
| Numbered list | D | `apply_format(NumberedList)` | Direct. |
| Increase indentation | D | `apply_format(Indent)` | Direct. |
| Decrease indentation | D | `apply_format(Outdent)` | Direct. |
| Normal | D | `apply_format(Heading(0))` | Paragraph styles; direct wide, Styles ▸ compact. |
| Section | D | `apply_format(Heading(1))` | Same styles group. |
| Subsection | D | `apply_format(Heading(2))` | Same styles group. |
| Subsubsection | D | `apply_format(Heading(3))` | Same styles group. |
| Paragraph | D | `apply_format(Heading(4))` | Same styles group. |
| Subparagraph | D | `apply_format(Heading(5))` | Same styles group. |
| Center | D, L | `apply_format(Center)` | Retain alignment group. |
| Flush left | D, L | `apply_format(FlushLeft)` | Retain alignment group. |
| Flush right | D, L | `apply_format(FlushRight)` | Retain alignment group. |

### Help
`shell.rs:322–339`; 4 rows

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Install compilers… | A | `open_setup(None)` | Named setup entry (Settings or palette, not seventh top menu). Opening cannot download/install. |
| MCP server… | A | `open_mcp_server` | Named setup entry; no automatic process or permission changes. |
| Keyboard shortcuts | A | `shortcuts_open` | Direct; route labels/chords updated from ledger. |
| About PHO Typeset | A | `about_open` | Direct; existing rail Help may still open About. |

**Proposed new entries that reuse existing actions only:**

- File → New file…: use the same checked FileAction flow as Files header
  (`shell.rs:568–574,692–703`) or `TreeAction::NewFileIn` (`tree.rs:90–94,146–154`).
  Enable only with a project, choose explicit project-root default or an explicit current
  folder target; no new file API or implicit Save/Build.
- View → Code / Visual: alias the existing two-value toolbar switch
  (`editor.rs:1119–1123`), not a review permission or third editing mode. Preserve canonical
  source and supported semantic WYSIWYG behavior, not guaranteed PDF pagination; preserve
  current workspace/default behavior and no new saved setting.
- Insert → Comment…: alias the existing mode-aware `open_comments` and its checked anchor
  flow, only when applicable. New comment creation still requires the actual selected
  source anchor, review mode/store validation and explicit Add/Save. Do not infer that
  an unanchored selection is allowed; don't bypass detached/pending/dirty protections.
- Help may expose packaged local documentation only when such a destination exists.
  Setup actions may be linked from Settings or named palette entries, not a seventh top menu.

**Reachability trap:** the Bibliography rail tab is hidden for Typst (`shell.rs:495–500`),
but discovery, DOI, Zotero and bibliography file import currently have P-only menu gates,
and local reference library is A. Do not move these commands solely into the LaTeX-only rail.
Provide globally named access with the same true predicate, including no project where
supported, or retain their existing Insert/Edit row. Do not confuse "Find references…"
(discovery) with "Find references" (semantic usage).

## 3. Layout and project-title routes

### Top Layout — also rendered inside View
`shell.rs:905–936`; `window_chrome.rs:74–81`

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Split view | A; radio | `pane_layout = Split; focus_mode = false` | Keep top Layout; View delegates. |
| Editor only | A; radio | `pane_layout = EditorOnly; focus_mode = false` | Same layouts. |
| PDF only | A; radio | `pane_layout = PdfOnly; focus_mode = false` | Same layouts. |
| Focus mode / Exit focus mode | A; C+Shift+M | `toggle focus_mode` | Keep non-destructive Focus toggle. |
| Reset layout | A | `reset layout/left/panel ratios; clear Focus` | Keep in Layout; not reset unrelated preferences or document. |
| Project and outline | A; check | `show_left; clears Focus on toggle` | Keep in Layout. |
| Show breadcrumbs | A; check | `show_breadcrumbs` | Keep in Layout (View may reference). |
| Show equation preview | A; check | `equation_preview` | Keep in Layout; respect build trust, existing Settings mirror. |
| Use system title bar | eligible desktop only; check | `window_chrome::menu_preference` | Keep native fallback in Layout with eligibility. |

### Project-title menu (root caption is read-only)
`shell.rs:410–463`

| Current label | Baseline predicate / chord | Existing handler | Proposed home |
|---|---|---|---|
| Export PDF… | P, PDF | `ExportPdf → export_pdf` | Retain same File/toolbar duplicate. |
| Download source (.zip)… | P | `DownloadSource → download_source` | Retain same File route. |
| Check for submission… | P | `open_preflight` | Retain as local preflight. |
| Main document… | P | `open_main_selector` | Retain main reset / release flow. |
| Project history… | P | `open_history` | Retain same top History. |
| Rename project… | P, store Some | `open_rename_project(title)` | Retain metadata-only rename. |

The top History button (`shell.rs:452–458`) is A: it calls `open_history` unconditionally
when clicked, with the handler reporting an error if no project; unlike File/Palette History
(P). Preserve that distinction in the route tests and use the same handler. The top Layout
button uses the same `layout_menu`. Native/integrated Minimize, Maximize/Restore, Close,
drag/resize and fallback remain in their current chrome; Close goes through
`request_release(Quit)`. No editor action in a window drag/resize hit target. Compact
icon-only controls still require their accessible labels.

## 4. Actual shared palette catalog and shortcuts

`palette.rs:13–93`, `shell.rs:1004–1112`. Preserve all 22 existing stable IDs, their label,
enabled predicates and shared dispatch through the menu, toolbar, shortcut and enabled JSON
catalog. Do not expose sensitive new actions through another programmatic JSON/MCP route as
a side effect of adding searchable UI aliases.

| Stable ID | Current label | Chord | Predicate | Handler | Non-palette home |
|---|---|---|---|---|---|
| `build.run` | Compile | C+Enter | P && !running | `build(ctx)` | Compile split |
| `build.cancel` | Stop compiling | — | running | `cancel_build` | Compile split |
| `file.save` | Save | C+S | dirty D | `save(false)` | File |
| `file.save_all` | Save all | C+Shift+S | any dirty document | `save(true)` | File |
| `editor.find` | Find… | C+F | D | `search.open(false)` | Edit / find toolbar |
| `editor.replace` | Find and replace… | C+Shift+F | D | `search.open(true)` | Find bar / named |
| `project.search` | Find in project… | C+Shift+G | P | `open_project_search` | Search rail |
| `ui.show_pdf` | Show PDF | C+Shift+P | P | `show pane; Preview tab; clear Focus` | PDF / named |
| `ui.show_log` | Show compile log | C+Shift+L | P | `show pane; Log tab; clear Focus` | Compile log / named |
| `project.open` | Open project… | C+O | A | `show_project_dialog` | File Open / Dashboard |
| `ui.new_from_template` | New from template… | — | A | `template_open + focus` | File New project / Dashboard |
| `ui.ai_agent` | AI multi-file edit… | — | P | `open_ai_agent` | AI named action |
| `ui.settings` | Settings… | — | A | `open_settings(Editor)` | File / rail |
| `ui.history` | History… | — | P | `open_history` | History / title |
| `document.stats` | Word count | — | D | `open_word_count` | File |
| `spell.check` | Check spelling… | — | D | `check_spelling` | Spelling named action |
| `project.export_zip` | Download source (.zip)… | — | P | `download_source` | File Export / title |
| `ui.export_pdf` | Export PDF… | — | PDF | `export_pdf` | File Export / title / toolbar |
| `ui.zoom_in` | Zoom in | C+= (also +) | PDF | `pdf.zoom_in` | View PDF zoom / toolbar |
| `ui.zoom_out` | Zoom out | C+- | PDF | `pdf.zoom_out` | View PDF zoom / toolbar |
| `ui.fit_width` | Fit width | C+0 | PDF | `pdf.fit_width` | View PDF zoom / toolbar |
| `ui.dashboard` | Dashboard | — | A | `request_release(Dashboard)` | Dashboard named action |

The existing palette entry point is C+K. `palette.rs:133–257` shows at most 12 rows before
scrolling, caps results at 200, searches localized labels and stable IDs, and includes
text-file lookup only for a nonempty query. It filters disabled commands, so the palette
alone cannot establish discoverability of every unavailable/conditional action. File pick
uses `open_file_at`; dismissal restores earlier focus (`shell.rs:977–1002`).
Add required named aliases and disabled-state explanations before removing legacy rows;
keep the stable IDs of existing commands, not alternate implementations.

Other existing keyboard routes (not additional palette IDs): C+Shift+M toggles Focus;
C+B/I formatting, C+Z/C+Shift+Z/C+A editing; F12 go to definition; C+W closes tab through
release flow; C+Tab/C+Shift+Tab and C+1…9 switch tabs; C+K opens palette.
Tab/Up/Down/Enter choose editor suggestions in context; Esc dismisses the owning
dialog/suggestion; PDF search and selection have their own context. The shortcut sheet
(`dialogs.rs:3830–3852`) currently has 21 rows and omits C+K and some direct menu chords.
Update the sheet to match actual dispatch in M1/M2, not invented Overleaf shortcuts.

## 5. Context and duplicate routes to preserve

These surfaces are existing alternate entry points and context-owned actions.
M1 does not redesign their persistence, modal internals, parser/engine or trust boundaries.
A named route must dispatch the same handler and selected scope, not simulate a click on an
unrelated file, use an unchecked path or bind to stale project state.

| Surface / baseline | Existing controls and routes | Preservation / proposed owner |
|---|---|---|
| Rail (`shell.rs:465–519`) | File tree, Project search, Bibliography (L), Review comments; Help→About; Settings→Editor | Keep show/hide behavior, search focus and review invalidation. References global alias needed as above. |
| Files header, tree, outline (`shell.rs:521–705`, `tree.rs:75–155`) | Hide panel; Import file, New file (P); file-row Rename…, Copy path, Delete… (!main), New file…/Import file… in explicit parent; folder context New file…/Import file…; disclosure, active-file/open and outline jump | Keep target identity, checked mutation dialogs and no-delete-main guard; root file action distinct from folder action. Compare/Reload acts on active file with clean/draft guard, not arbitrary clicked row. |
| Editor tabs and toolbar (`editor.rs:976–1149`) | Tab activation/checked close; Undo, Redo, Heading/Bold/Italic; More carries compact heading options and B/I, Math, Symbol (L), Link, Cross reference, Citation (!Typst), Figure, Table, Bullet and Numbered list; Find in file, Editor settings, Code/Visual, breadcrumbs | Keep 2 modes, actual action/selection predicates, overflow and no data changes when navigating; panel width can hide direct buttons but not commands. |
| Selection actions (`editor.rs:1209–1229`) | Fix grammar, Make concise, Suggest edit… | Existing scope-specific preview, explicit Send and checked apply/Undo. No AI dispatch merely by opening menu. |
| Review panel and Manage (`shell.rs:591–619`, `editor.rs:409–442`, `review_runtime.rs`) | Manage/Comments, Jump, Accept, Reject, Undo, Reconcile, typed versioned actions and import/export | Keep current local decision/anchor/receipt/dirty draft rules and explicit management previews. Do not flatten per-row actions into a generic unguarded command. |
| Bibliography (`bibliography.rs:106–204`) | Search, sort, Refresh bibliography, Local reference library, Find references…, Import .bib; entry Cite/Edit/Copy key/Rename/Open; pending reference explicit Save/Undo | Preserve P-only actions outside LaTeX rail and existing local/no-network defaults. No auto refresh of pending guarded reference projection, auto-read of remembered library or fetch by opening panel. |
| Build and PDF split (`pdf_pane.rs:148–222`, `lib.rs:2280–2327`) | Compile/Recompile or Stop compiling; dropdown Auto compile, Draft mode (latexmk), Stop on first error, Project default and LaTeX engine, Settings; log button/counts and Back to PDF; Export PDF | One shared build/stop action, current trust/dirty/pending reference/retex confinement and no automatic compile on route navigation. Existing profile/engine behavior unchanged. |
| PDF toolbar/overflow (`pdf.rs:718–950`) | Find in PDF, custom zoom 25–400%, zoom ±, Fit width/height/page, presets 50/75/100/125/150/200/400%, annotate and selected Copy text, page thumbnails (>1), invert colors, Previous/Next (>1), page number input when pages exist | Keep all controls reachable at short/narrow widths, scroll popup not document. Reconcile actual F07 accepted/current generation gates on export, SyncTeX, preflight and in-flight annotation. Presenter fullscreen remains. |
| Settings (`dialogs.rs:3536–3733`, `app_dialogs.rs:604–670`) | Editor: Autosave, Line wrapping, Equation preview, font 10–22; Spelling: local language/dictionary; Compiler: project default/engine, Auto compile, Draft, Halt; Appearance: theme/language; AI: existing provider/model/key settings; ReferenceLibrary: explicit Open | Existing Settings is a draft with explicit Save, not the same timing as immediate View/Edit toggles. Keep transient Vim and retex nonpersistent; no new fields or provider/trust/permission changes just for relocation. |
| Welcome, Dashboard, History (`shell.rs:812–834`, `dashboard.rs`, `history_view.rs`) | New project/Latex/Typst/template chooser, Open project, Open file (welcome), sample, Resume, recovery/history routes, setup/help/shortcuts, checked Quit; registry row actions | The six editor menus may be absent on these screens. Preserve all currently appropriate direct routes and prominent recovery; keep F05 exact registry metadata checks. |

### Dashboard subledger: separate three-menu screen and registry actions

`dashboard.rs:198–264` draws **File, Edit, Help**, not the editor's six menus; preserve this
screen's own routes. Top actions are enabled without a project or saved library (subject to
the surrounding lifecycle/confirmation layer, `lib.rs:1905–1940`). The existing
`DashboardAction` dispatch is the owner, not a second editor command implementation.

| Dashboard surface / label | Existing predicate and handler | Keep / proposed home |
|---|---|---|
| File → New project | Always; `NewProject → show_new_project_dialog(Article)` | Keep direct New project in File and primary header. |
| File → New from template… | Always; `NewFromTemplate` opens/focuses chooser | Keep chooser; Templates cards use `NewFromTemplateKind(kind)`. |
| File → Open folder… | Always; `ImportProject → show_project_dialog` | Keep direct File/sidebar picker (open project, not new cloud import). |
| File → Open sample | Always; `OpenSample → show_sample` | Keep File/sidebar direct. |
| Edit → System / Light / Dark | Three radio choices; `components::theme_menu` | Keep explicit theme access on Dashboard even if editor routes move. |
| Edit → Use system title bar | Only eligible desktop; `window_chrome::menu_preference` | Preserve existing native fallback. |
| Edit → Language (English / Tiếng Việt) | Radio submenu; `i18n::languages/set_language` | Keep EN/VI accessibility on Dashboard, not editor-only. |
| Help → Install compilers… | Always; `InstallCompilers → open_setup(None)` | Opens existing setup; no automatic install. |
| Help → Keyboard shortcuts | Always; `Shortcuts → shortcuts_open` | Keep direct help. |
| Help → About PHO Typeset | Always; `About → about_open` | Keep direct About. |
| Integrated caption | Active chrome only; Minimize, Maximize/Restore (not fullscreen), Close → `Quit` | Preserve drag hitbox and native fallback; Close calls `request_release(Quit)`, not direct exit. |

**Dashboard row ⋯ menu** (`dashboard.rs:759–817,860–892,932–1040,1074–1128`).
A row is a visible registry record, not the active editor document. Pass its actual ID/root
and existing predicates; do not change metadata merely by opening a menu.

| Exact row label | Baseline row predicate / dispatch | Preservation |
|---|---|---|
| Open | !missing && !trashed; `RowAction::Open(root)` | Same as clickable openable row/title or search Enter on a single openable result; `request_release(Open)` with existing main/dirty/resume checks. |
| Rename… | Any row; `Rename(id,title) → Edit(Rename)` | Explicit title Save; metadata only, no folder/source rename. |
| Add tag… | Any row; `AddTag(id) → Edit(AddTag)` | Explicit tag dialog/save for that ID. |
| Remove tag {tag} | One action for each actual tag; `RemoveTag(id,tag) → remove_tag_and_save` | Preserve record ID, selected tag text, existing case-insensitive validation and rollback on failed save; >5 tags scroll. |
| Add to favorites / Remove from favorites | Text follows favorite flag; `Favorite(id,!favorite)` | Existing metadata toggle only. |
| Archive / Unarchive | Text follows archive flag; `Archive(id,true/false)` | Existing metadata toggle only. |
| Trash / Restore | Text follows trash flag; `Trash(id,true/false)` | Existing metadata-only flags; audited baseline active-root guard on setting Trash, superseded by all-open roots in #55; no file/recovery deletion. |
| Locate… | Only missing record; `Locate(id) → locate` | Explicit folder picker and checked relocation; inline Locate duplicates row menu. |
| Remove from list… | Any row; `Remove(id,title) → confirm_remove` | Baseline single-record confirmation bar has Remove from list / Cancel and Esc; only confirmed registry removal, never underlying project deletion. F05 #50 merged with stronger confirmation/publication/open-root protection; re-audit at its current merge descendant. |

Baseline selected-row toolbar (`dashboard.rs:438–472,538–550,895–924,1086–1128`):
Select all projects toggles visible IDs only; individual checks and Clear selection remain;
section/tag/search filter removes hidden selections. Trash offers Restore selected only
when at least one selected record is trashed; Archive offers Unarchive selected when
at least one selected is archived; other sections offer Archive selected
(!archived && !trashed), Unarchive selected (archived), Trash selected (!trashed)
only for visible selected records to which the action applies. Mixed selections update
the applicable subset, with baseline active-root Trash guard, existing registry save
and status; do not convert those flag actions into Remove. F05 bulk **Remove selected from
list…** was not part of this audited baseline and is now merged in #50;
retain its exact all-or-none visible selection confirmation when reconciling routes. The
baseline active-root Trash guard was superseded by the all-open-root guard in #55.
No new bulk action or metadata behavior in M1 navigation.

Dashboard sidebar sections (All, Recent, Favorites, Templates, Workspace, Archive, Trash),
tag filter/count, Clear tag filter, project/template search and sort, Back to editor when
resumable, template cards, title-row tag/path accessibility and compact overflow remain
direct. Search focus via Slash/C+F when no focused widget/edit/remove confirmation
(`dashboard.rs:388–394`); Enter only opens a single applicable project result.
No "shared projects", upload or remote account entry.

## 6. Unsupported or separately scoped

Do not ship blank or simulated controls. New folder (checked directory creation, separate
deferred R2); Make a copy (FP3a R2); regex Find (FP2 R2, replacement is already supported);
clear generated cache then rebuild (FP3b R2); structured Visual table/figure/equation editing
(FP4); non-fullscreen extra PDF viewer (FP7 R3);
cloud Upload/Submit/account/shared editing/history/chat/sync/Premium; AI-labeled
Abstract/Keywords/Title generators or new providers; editor-tab visibility control (not an
existing toggle). Keep current local functionality truthful and exactly Code + Visual.
No R2/R3 approval is inferred from this inventory.
The former FP7b Markdown, HTML and DOCX export proposal was removed from the active
Typeset roadmap on 26 December 2026, not deferred. Existing PDF/source ZIP export
and Presenter routes remain unchanged. See the [feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md).

## 7. M1/M2 implementation and test ledger (historical plan; current results linked above)

**M1a — reachability first.** In an isolated navigation-only PR, add missing named routes
and test mouse, keyboard and AccessKit before deleting rows: recovery even with no document;
Git and setup; compare/reload active file and explicit New file; local library/discovery/import
in applicable mode including outside LaTeX rail; sample, Dashboard/Quit, Comment opener;
semantic info/definition/references/SyncTeX; exact existing preference and two-mode actions.
Use existing shared handler and state predicates. Keep old route when replacement is untested.
No persistent schema or write semantics change in R1. Any persistent setting/source-write
path/trust-boundary change needs separately scoped R2 under [Secure SDLC](SECURE-SDLC.en.md); build permission or
confirmation, dependency, CI/release and security-policy changes are human-only R3.

**M1b — compact menu grouping.** Once route tests pass, arrange the six menus per
[FP1/M0–M2](OVERLEAF-FEATURE-ROADMAP.en.md), common tasks direct, one submenu level,
actual supported modes/styles, named accessible aliases and top Layout/History.
Keep a legacy row when no equivalent tested destination exists; update old route help and
both i18n catalogs. Use VUX-4 for visual treatment, not a second style implementation.
Merge PRs only after independent review, full gate and CI at exact reviewed head; no runtime merge
or acceptance claimed by this M0 record.

**M2 — verification targets:**

- Enumerate every row above and 22 stable IDs: old→new surface, handler, exact predicate,
  chord/check/radio, correct selected file/project/fixture and equivalent effects; absence
  of an appropriate project/document/PDF, Typst/LaTeX, clean/dirty source, pending recovery,
  pending reference, unverified/stale/current PDF, Review dirty fields, Focus, editor-only,
  PDF-only, Dashboard/History/welcome and eligible/ineligible native chrome. Test old routes
  retained until equivalence. Tests may use synthetic fixtures only, no user data.
- Menu navigation: real click and keyboard focus, AccessKit role/name/enabled/checked/selected
  and meaningful bounds, Left/Right open/back, Up/Down navigate, Enter/Space single activation,
  Esc nested→root→trigger focus restore. While popups/modal/palette own input, no lower-editor
  Space/Enter/shortcut/IME commit or duplicate execution; don't consume normal source typing
  after dismissal. `shell.rs:1194–1266` processes global shortcuts before drawing menus;
  `components.rs:172–213` paints label/shortcut, including possible overlap when narrow.
  `components::menu_for` (`components.rs:259–265`) supplies keyboard/AT activation. Use correct
  submenu stack: compact More Heading once closed parent when opening a separate popup.
  Preserve tests `shortcuts_share_the_palette_command_catalog`,
  `ctrl_k_opens_the_palette_without_editing_the_focused_editor`,
  `compact_toolbar_heading_is_accessible_and_formats_source`.
- Release/data/trust: `lifecycle.rs:8–64` is release entry; project changes, main reset, Quit,
  unsaved feedback and dirty file confirmation, recovery drafts, metadata/review operations stay
  guarded (same stable IDs/samples/one-shot confirmation). Build uses dirty buffer and
  reference recovery guards, trust and retex confinement (`lib.rs:2085+`); existing AI/network
  preview+Send and explicit picker actions unchanged. Opening/cancelling a menu or choosing
  a navigation category never writes source, invokes build, sends AI/network, mutates registry,
  installs a compiler, starts MCP or commits a draft. Actual explicit action stays protected; verify source and
  draft bytes, revision, selection and requested destination on cancelled/stale commands.
- Compact visuals: EN/VI light/dark, logical 900×600, 1024×768, 1366×768, 1920×1080;
  100/125/150% in compact cases; clamp popup to viewport, scroll it rather than document,
  flip submenu near edge and keep labels/chords disjoint. Include Layout, PDF zoom, title/drag,
  disabled, empty and active states; user review and headless screenshot evidence, native
  Linux/Windows/macOS keyboard, IME, AccessKit/AT/window-manager QA still required.
- Update stale route copy in code + EN/VI i18n and product guidance:
  `editor.rs:97,1193` (File → Compare file with disk / Restore Unsaved Changes);
  `bibliography.rs:197` (existing incorrect DOI-from-File hint);
  `dialogs.rs:3516` (Help → MCP server); Vim route comment and shortcut sheet.
  Preserve meaningful checked behavior and user-facing recovery paths, not literal obsolete
  menu names. Update the implemented-design table only after verification and merge.

Record each PR's base/head, route coverage and diffs, test results, independent reviewer,
full `REQUIRE_SNAPSHOTS=1 ./scripts/security-check.sh`/CI, any remaining native acceptance
and unchanged limitations. This ledger is the inventory, not a claim that M1/M2 or any
of the proposed replacement routes has passed.

## 8. Current-main reconciliation (24 December 2026, R0)

**Static source audit, not implementation or acceptance:** main
`9eec75cc07e8f4903336b1c004720ad4d99fb47e` (#60). Compared the exact runtime against the
§1–7 baseline `7402403`/#48 and its #54 inventory. F05 #50, History chrome #51,
F07 #52, F03 #53 (measurement only), F04 #55, Tables #56, Unicode completion #57,
A2 #58 and F01 #59 are in this main. All references in §8 use the current SHA;
filenames without a path are under `crates/ui-egui/src/`. No compilation, test rerun,
native QA, network access or runtime change by this refresh. Existing merged tests are
regression targets, not results of new alias tests. Re-audit if the implementation base changes.

### 8.1. Current surfaces and catalog

- The six editor menu roots and row names/counts in §2 are unchanged: File 22 (21 on Windows),
  Edit 15, Insert 17 LaTeX / 11 Typst, Format 15 / 12, Help 4, View conditional with inline Layout
  (`shell.rs:70–339,837–936`; `editor.rs:1763+`). The only changed shared catalog enablement is
  Export PDF (below). File recovery is still `pending_recovery_count() > 0` → `confirm(RecoverDrafts)`,
  independent of D; the editor's pending-draft hint (`editor.rs:1190–1193`) is text pointing back to File,
  not a universally reachable new recovery button. File Compare is D and Reload is clean D without pending
  draft (`shell.rs:126–144`). Direct New file remains Files header (P) or explicit tree folder
  (`shell.rs:568–574,692–704`; `tree.rs:74–155`), not a File menu row. Keep Rename/Copy path/Delete
  (!main), folder Import, selected-file identity and checked mutation; Compare/Reload remains active-file scoped.
- The title menu still requires a project to render; its six rows at `shell.rs:410–433` keep the raw root
  read-only label, Export PDF (new predicate), Source ZIP, local preflight, Main document, Project history and
  metadata Rename (store Some). Top History (`shell.rs:452–459`) remains A → `open_history`; File and palette
  History remain P. Top Layout and View share `layout_menu`. In integrated compact chrome a title may be a
  folder icon or absent if no room; never make it the sole route (`shell.rs:340–463`).
- Rail (`shell.rs:465–519`): Files toggle, Search/Review toggles call `open_project_search`/`open_review`
  (clear Focus, reveal panel, focus search/invalidate Review; `lib.rs:2382–2394`), even when no project;
  corresponding menu/catalog gates P remain distinct. Bibliography rail remains LaTeX-only, while
  Insert discovery/DOI/Zotero/bibliography import remain P, and Edit Local reference library is A
  (`shell.rs:195–243,495–500`; `local_references.rs:196–216`; `bibliography.rs:30,106–204,350+`).
  Local library opener resets the selected sample/plan; no startup auto-read or implicit import. Settings,
  Bibliography entry actions and Review Manage retain their existing context-specific handlers and scope.
- Editor tabs/toolbar still have guarded Close, compact More (heading choices inside the same popup),
  language-specific actions and exactly Code/Visual (`editor.rs:973–1149`). The selection-only
  Fix grammar/Make concise/Suggest edit… routes (`editor.rs:1190–1229`) have no new command IDs.
  Comments…/Manage is P at View and uses `open_comments` with unsaved-feedback guard/mode-aware
  store (`editor.rs:409–442`; `review_runtime.rs:335–379`); it is not auto-add, never aliases Accept/Reject,
  Undo, manual reconcile, import/export or upgrade to a generic command. Existing References pending Save/Undo,
  explicit Review Save/checkpoint, stale import/export/anchor/receipt and unsaved draft ownership remain.
- Format keeps D (alignment D/L), View Table cells keeps D/L and existing commands; #56 only bounds engine row insert/delete to
  verified body/header (`crates/engine/src/tables.rs`). #57 repairs `editor.complete` scalar cursor / verified
  byte prefix, path and ambiguous Unicode suffix checks; #58 protects literal starred math and order in
  `editor.rewrite.preview/check/apply` (`crates/engine/src/completion.rs`, `rewrite.rs`, `lib.rs`;
  `ai_flow.rs:80–139,237+`). These are action guards, not new routes, new AI capability, or broader parser claims.
  Explicit preview/Send/Apply, unchanged on rejection, ordinary unsaved edit/Undo, no implicit Save/Build.
- Welcome (`shell.rs:812–834`) still opens New project / Open project / Open file / Open sample.
  Dashboard remains distinct File/Edit/Help (`dashboard.rs:229–295`); no-project setup/help/theming/language,
  template and Open folder routes, Resume (active session not barred by current record), Quit
  dispatch via `DashboardAction` at `lib.rs:1917–1955`. Read-only Docs/Help destinations in §2 are still proposed.

`palette.rs:13–123` is unchanged (enum, ALL, IDs/JSON conversion), and `shell.rs:1004–1112` still implements
one typed UI dispatch and the enabled JSON helper. Exactly **22** IDs; labels and chords in §4 remain current.
The following is the current enablement cross-check, not a new catalog. A/P/D/L/C retain §1 meanings;
**V** = accepted preview path flag `loaded_pdf.is_some()` (possibly old/zero pages); **E** =
`can_export_preview(): no pending load && loaded_pdf_file.is_some()`. Neither means fresh source evidence.

| Stable ID(s) | Current catalog predicate → same handler | Existing route / chord notes |
|---|---|---|
| `build.run` / `build.cancel` | P && !running / running → build / cancel_build | Compile split (Compile/Recompile/Stop compiling); C+Enter for build, no new cancel chord |
| `file.save` / `file.save_all` | dirty D / any dirty document → save(false/true) | File, C+S / C+Shift+S; action's actual Save checks remain |
| `editor.find` / `editor.replace` | D → search.open(false/true) | Edit/Find bar, C+F / C+Shift+F; open UI, no instant replace |
| `project.search` | P → open_project_search | Edit, C+Shift+G; rail also toggles panel |
| `ui.show_pdf` / `ui.show_log` | P → clear Focus, if EditorOnly switch Split, choose Preview/Log | C+Shift+P/L; Edit Find in PDF calls ShowPdf; toolbar log/Back to PDF switches tab |
| `project.open` | A → show_project_dialog | File, C+O; separate welcome/Dashboard picker dispatch |
| `ui.new_from_template` | A → template_open/focus | File; Dashboard also opens chooser or a specific card |
| `ui.ai_agent` | P → open_ai_agent | Edit; exact existing preview/Send |
| `ui.settings` | A → open_settings(Editor) | Edit, rail and Editor settings |
| `ui.history` | P → open_history | File; title/top History have the distinct gates above |
| `document.stats` / `spell.check` | D → open_word_count / check_spelling | File / Edit |
| `project.export_zip` | P → download_source | File / title; same explicit picker |
| `ui.export_pdf` | **E** → export_pdf | File/title command menu, palette/enabled JSON; PDF Preview toolbar uses E too |
| `ui.zoom_in` / `ui.zoom_out` / `ui.fit_width` | V → pdf.zoom_in / zoom_out / fit_width | View, C+= (also Plus) / C+- / C+0; toolbar uses actual pages separately |
| `ui.dashboard` | A → request_release(Dashboard) | File and palette, not a direct screen assignment |

The C+K palette still filters disabled commands, searches localized labels/IDs and optional text-file matches;
it is not the full menu/disabled-state directory (`palette.rs:133–257`). Preserve focus restore and
`open_file_at` (`shell.rs:977–1002`). Global shortcut dispatch at `shell.rs:1186–1265` runs after alternate
screens return, excludes presenter and lifecycle/live host contexts; Focus toggle has extra dialogue/palette/popup
gates. Save/Open and F12 invoke their handlers directly (Save has its own changed/reference-save checks,
`lib.rs:2031–2095`); other catalog checks are not a universal shortcut/modal fence. In particular, do not claim
all shortcuts are consumed behind every menu. M1 must test input ownership and no duplicate source edits;
keep C+W/K consumption, format chords, C+Tab/numbered tabs and existing per-editor Undo/Redo/Select all.

### 8.2. Dashboard current record/selection boundary (F04/F05)

| Surface, current code | Actual predicate and effect to retain |
|---|---|
| Row/menu (`dashboard.rs:813–878,918–956`) | Open !missing && !trashed; clicking row/title or a single valid search hit opens the actual root via Release::Open. Rename/Add tag/Remove tag/Favorite/Archive/Unarchive/Trash/Restore/Remove from list… remain visible actions with actual record ID (Remove captures full record); Locate… only missing. The Trash/Remove row is not disabled solely because open; action-time guard refuses. Remove tag retains the existing exact rollback path (`1390–1409`). No file deletion. |
| Selection/group (`431–459,476–529,593–610,1345–1385,1461–1483`) | Search/tag/section retain only visible record IDs; Templates clears selection. Select all toggles visible only, Clear selection remains. Trash section offers Restore selected for trashed; Archive offers Unarchive selected for archived; elsewhere Archive (!archived&&!trashed), Unarchive (archived), Trash (!trashed) when an applicable selected row exists. Flag actions operate on the applicable visible subset; never relabel them Remove. The legacy flag path calls mutate/save and clears the selection after the bulk attempt even on error (`967–995,1245–1256`); do not claim its save path has F05 removal's rollback/publication semantics. |
| Trash / Trash selected (#55, `940–946,967–995,1278–1339`) | Actual active root + every open tab from `lib.rs:1917–1930`. Resolve target record IDs then check all applicable roots before any flag change; exact open spelling blocks, then check canonical open/selected paths conservatively, refuse aliases or unverifiable open/selected paths (missing closed record allowed; no-open-set returns after exact check). Whole blocked applicable subset remains untrashed. Restore does not require the closed-root guard. Metadata flags only; path checking is not a filesystem identity CAS. |
| Remove from list… / Remove selected from list… (#50, `515–525,948–965,1062–1214`) | Single full row or nonempty visible selected set, even Archive/Trash; no hidden rows, no partial skip. Explicit plan binds section/tag/search, exact records and bulk selected IDs. Reject live edit or competing/ambiguous request before preview; recheck exact view/selection/records and open roots on request and Confirm. While card active exclude competing row/bulk/edit actions; count + title/root and ID (8 identities per page, scroll; accessible compact footer) before **Remove from list** / **Remove selected from list** or Cancel/Esc. Neither project files nor recovery are removed. |
| Checked registry publication (`crates/project/src/library.rs:308–354,389–440`) | `validate_removal` rejects duplicate library IDs/root paths, malformed/missing/changed records, duplicate request. One checked candidate under the existing store lock, temporary-file sync/rename; no in-memory change on prepublication error. If rename succeeds but durability is uncertain, adopt published candidate, remove only those selections, show reopen / do not retry old plan; no false unchanged/rollback claim. Not a generic atomic replacement of other metadata actions. |

Preserve exact filter identity, full title/path/tag/record-ID accessible names and Recent chronology;
no new registry mutation on opening a category. Synthetic regression targets already present:
`dashboard_trash_accesskit_guards_all_open_roots_without_changing_unrelated_records`,
`dashboard_bulk_remove_accesskit_filters_confirms_mixed_flags_and_keeps_files`,
`dashboard_remove_accesskit_guards_open_tabs_and_changed_preview`,
`dashboard_remove_accesskit_prepublication_failure_and_uncertain_keeps_exact_selection` and the compact VI footer test.

### 8.3. PDF/compile/preflight current distinction (F07/F01)

Current inputs **are not** the accepted PDF bytes: `lib.rs:2098–2160` retains dirty, pending local
reference/cleanup, trust and retex gates; build start takes `session.pdf_source_fingerprint().ok()`.
On successful build only, the captured sample accompanies the pinned candidate. `crates/engine/src/pdf_fingerprint.rs:132–209`
requires a fresh complete scan and checked session root + file paths, required main, verified optional config absence,
scanned name/alias and artifact exclusions; no cached-list fallback. Existing small-content (≤2 MiB text/Other)
versus metadata-only policy remains. Failure cannot be a matching sample. `pdf_pane.rs:731–765` sets, in this exact precedence: Unknown if no accepted PDF; otherwise Outdated if pending load/notice;
otherwise Unverified if not session-built (even if source is dirty); only then, for a session-built
PDF, Outdated if any document is dirty; otherwise compare complete build/current samples:
UpToDate for two successful equal samples, Outdated for unequal successful samples, and
InputsUnavailable for missing build-start or failed current source evidence.
The checked source sample is on the UI path (debounced and periodic at `shell.rs:1117–1140`);
F03 #53 measures scans only, not resume, fingerprint UI latency or cold/slow/network I/O. No atomic snapshot,
complete dynamic input or native case-insensitive FS claim.

| Surface, current code | Actual gate and action boundary |
|---|---|
| Load/Cancel/Retry (`pdf_pane.rs:238–262,493–601`; `pdf.rs:300–406,1894+`) | Single bounded preview worker; current pin and exact pending generation must match result + intended session before acceptance. Reading PDF…/Cancel PDF loading while pending, Retry PDF preview on notice. Old accepted pages may remain visible (Showing the previous PDF preview); never promote unaccepted results. Reset document interactions on load/accept, retain reading preferences. Hidden-pane polling; cancel/release/quit invalidation. Not a promise to interrupt parser/kernel-blocked I/O or cap decoded memory. |
| Edit Find in PDF… (`shell.rs:183–186`), View Zoom/Fit/Present (`879–899`); PDF toolbar (`pdf_pane.rs:228–234`; `pdf.rs:885–1130`) | Edit opener V → ShowPdf + open_search (toolbar displays Find in PDF field when opened, not a second independent opener). Show PDF/log P; menu/shortcut zoom V, toolbar zoom/custom 25–400%, fit/presets/page controls require accepted pages where drawn; invert toggle even without pages, thumbnails/previous/next >1, direct Copy text requires selection and !compact; direct Annotate needs pages, !loading and !compact (compact = available width <384 logical points). In compact mode both actions move to the zoom menu when pages exist, with the same selection / !loading gates respectively. Keep scrollable compact zoom menu. Present V && pages>0 → start_presenting, can show prior pages; no claim of current source mapping merely by presenting. |
| Export PDF… / Export PDF (`shell.rs:92,414,1104`; `pdf_pane.rs:229,603–624,767–812`; `app_dialogs.rs:536–542`) | Catalog/toolbar E is only cheap visible gate; action requires `current_pdf_key()` (no pending, accepted actual file verifies session, path + content fingerprint). Refresh source evidence. Any non-UpToDate incl InputsUnavailable requires explicit stale-export confirmation with exact display generation; recheck generation, current key before picker and after, exact bytes/digest. Save As explicit target, no source-file alias or final link/FIFO/nonregular destination, verify destination handle/name before truncation, permissions guard, detect change (`pdf_pane.rs:10–93`); existing explicit overwrite, not universal cross-process atomic export. No exporting unaccepted bytes or suppressing confirmation in alias. |
| Jump PDF to cursor / divider arrows / inverse click (`shell.rs:898–901`; `pdf_pane.rs:330–373,814–822,933–957`) | Menu visible with P/L and cached UpToDate; divider additionally V, SyncTeX available and Preview tab. Handlers `sync_ready` refresh complete source evidence and verify current file; forward needs active document; inverse opens mapped checked location; no use of stale/failed/unverified or pending generation. Do not use V alone or bypass engine index/no-record errors. |
| Presenter (`pdf_pane.rs:826–931`) | Fullscreen separate viewport only; slide navigation on accepted pages, Esc/close stops. Notes/overlay require presenting, no pending/notice, session-built accepted verified intended file, UpToDate, no dirty or unsettled/new revision; clear on invalidation. No new separate-window feature, no current notes on old preview. |
| Annotation and local preflight (`pdf_pane.rs:318–329,619–650,690–726`; `app_dialogs.rs:692–701,1527–1540`; `dialogs.rs:1742–1767`; `editor.rs:738–846`) | Annotation draft requires current accepted-file key, save rechecks interaction generation/page/current key, stale text remains copy/cancel not saved to a new PDF. Check for submission P runs existing local scan, requests reload if the accepted file no longer verifies and no load is pending, and adds the stale-PDF issue only if `loaded_pdf.is_some() && pdf_freshness != UpToDate` (not merely Unknown without an accepted PDF); analysis uses current key (not proof of source freshness), matching profile/worker result and fingerprint, no analysis of pending invalid file. No remote Submit or certification. |

Existing #52/#59 regressions for Cancel/Retry previous preview, same-byte substitution, stale annotation/selection,
presenter notes and ScanLimit/config/pending load can be referenced (e.g. `tests.rs:8237–8699`);
test these gates again on the actual alias candidate, including adopted, dirty, Outdated, InputsUnavailable,
missing file, accepted old/pending/cancel, successful current and new generation after confirmation.

### 8.4. History Back/caption, native fallback and M1a prerequisites

`lib.rs:2407–2472` opens History via list; integrated `window_chrome.rs:184–226` draws one Back to editor
alongside caption actions. Back is enabled only with no lifecycle block, live host dialog or queued template,
symbol, Settings, About or Shortcuts host; stale spell/DOI editor flags do not trap Back. Captions have their
separate broader `!lifecycle_blocked() && !dialog_open()` gate. Simultaneous Close takes priority and requests
Release::Quit, never direct exit. In native fallback draw only inline Back (`history_view.rs:634–670`); actual
History modal Escape uses lifecycle/live host gate, cancels label edit before leaving; Back only drops the view,
not project or source. The existing Timeline Snapshot now (saved source), Refresh, All history/Labels,
From/To stable IDs, explicit Compare/Refresh current source, label Save/Cancel and Restore To snapshot with exact ID
confirmation remain (`history_view.rs:312–334,396–557`). No Restore Current or implicit source Save.

The one true blank drag region excludes Back and captions. `window_chrome.rs:28–109,136–153,228–275`
retains eligible Linux/Windows non-tiling integration only with usable root viewport facts; native preference,
macOS/unsupported fallback and maximized/fullscreen behavior remain. Paint reserved themed gutter before inner clipping,
keep eight exclusive resize zones; primary drag on the true blank region moves, on reserved edges resizes (no popup;
`lib.rs:2483–2517` also blocks resize for dialog/lifecycle/palette). Native close uses Release::Quit/CancelClose;
Gallery retains standalone chrome. Existing `titlebar_history_*` and `history_escape_cancels_label_first_and_respects_modal`
are relevant, not native OS proof.

**M1a is still unimplemented and requires its own scoped approval.** Use §7 and this refresh as the acceptance
ledger: first expose UI-only named aliases through existing checked handlers, not new permissions or automatic
mutations. Priority: recovery accessible even without active file; explicit New file target (root vs folder),
Compare/Reload active clean/draft state; global local-library/discovery/import for P/A and Typst; Git/setup/MCP
opener, sample and Dashboard/Quit; Comment opener, Code/Visual exact existing switch, semantic definition/references,
SyncTeX and settings/transient toggles. Preserve old rows, File recovery, distinct Dashboard/History and title/rail routes.
No new public/JSON/MCP IDs merely to make aliases searchable; retain existing 22 stable IDs and enabled semantics.
Require actual new-entry click/keyboard/AccessKit equivalence and cancel/error/disabled checks, including the F04/F05,
F07/F01, guarded History/modal and source-edit regressions above, EN/VI compact bounds and shortcut ownership.
M1b grouping and M2 route/native matrix remain later; no deletion of unverified legacy routes. R1 only for equivalent
UI navigation; any persistent/source-write/security change needs separately scoped R2, build permission/confirmation,
dependency/CI/release/security-policy R3 stays human-only. This R0 refresh grants neither.


## 9. M1a-1 — equivalent File destinations (R1 scoped local candidate)

Initial base `2e5142754e5f6fe836318938612001140864e9f0` (#63); actual
focused-test base main `a1a5123b74ab28926dc8b5f636ac3bec0a587e65` (#64),
with VUX-0b1 evidence preserved. §§1–8 remain the historical audits. Owner approved **M1a aliases only**; this slice
does not group/remove old rows (M1b), expand the catalog, or implement
M1a-2. Evidence here describes the candidate, not a merged or native
acceptance claim.

| Existing route (retained) | Additional named route and exact gate | Same action / limits |
|---|---|---|
| File → Restore unsaved changes…; pending-active-file hint | Workspace recovery strip, present iff the open session has `pending_recovery_count() > 0`, independent of active tab, Files rail and PDF-only/Focus layout | Same `confirm(RecoverDrafts)` with Later, Restore drafts as unsaved edits, or explicit Discard drafts. No cross-project scan, no restoration/discard on opening the prompt, no build or implicit source Save. Empty session has no draft strip. |
| Files header + (New file); folder/files tree context → New file… | File → New file in project root… (P, no active tab required) | Same `TreeAction::NewFileIn("")` form as header +, with editable initial project-relative `new.tex` or `new.typ`. Existing folder context already supplies its own path (e.g. `sections/new.tex`), and selected file context supplies that file’s **parent**, not a remembered/focused folder or the active tab’s folder. No new selection state, directory creation or extra alias in the same old menu. Cancel does not create anything; explicit Create still goes through the existing checked action. |
| File → Compare file with disk; Reload clean file from disk | Files tree context/active file ⋮ → Compare active file with disk; Reload clean active file | Compare only when the exact row is the active document (D), including dirty/pending recovery as before; reload only D && !dirty && !pending draft for its path. The chosen row path is carried in the tree action and compared again to the active path; reload rechecks the same predicate. Inactive row commands are disabled, even if a different file is active. No tab switch, automatic reload, generic path command, or new mutation: same compare snapshot/dialog and explicit clean reload handler. Existing conflict choices and stale disk checks stay unchanged. |

The top File menu gains one row (23, 22 on Windows); other top menu root
orders and prior rows remain. Only the affected File and file-row menus
use a viewport-bounded scroll area (the existing PDF zoom pattern): old
rows stay reachable with pointer scrolling or keyboard/AT focus; the
scrollbar does not dismiss the popup. No grouping or route removal.
Existing `palette::Command::ALL` 22 stable
IDs, JSON/MCP dispatch and shortcuts are unchanged. Implementation is in
`shell.rs`, `tree.rs` and the narrowly shared popup helper in `components.rs`; the engine, checked
file creation and recovery confirmation, registry, persistence policy, source-write paths and
permissions are not changed. The longstanding conflict-resolution
security/transaction refinements, project-wide recovery outside the
open session, directory creation and any new selection semantics would
require distinct R2 scope; none is implied here.

Candidate regressions in `tests_m1a.rs` exercise the live workspace UI,
mouse context menu, keyboard/AccessKit focus/Enter/Click and actual
existing prompts: EN/VI root vs folder defaults for LaTeX/Typst, no P/no
D, legacy header +, exact selected-folder vs active-tab distinction,
clean reload vs dirty/pending-disabled, same compare snapshots,
stale disk refusal, stale row dispatch, recovery Later with no active
tab and explicit Restore in PDF-only. Compact EN/VI checks also wheel to
the old Quit tail and cancel its actual dirty-release prompt, keyboard-wrap
from the first enabled command to Quit, and focus/click the previous New
file / Import tail in active and right-click contexts (no native picker). Synthetic project/config/registry
and pending-draft bytes are checked across navigation/cancel and the
existing explicit buffer-only actions. Actual local serial/offline focused tests: **4/4 M1a UI pass**, including
effective 125% scale and complete target y-range in the real clipped
egui interaction rectangle (Quit starts clipped, wheel and keyboard
bring it into view). No weakenings or image-only substitutes. The related
exact filter passed **30/30** (11 engine, 1 MCP, 18 UI, including one
repeated M1a test; 29 distinct existing tests, 33 distinct across both
runs). Strict workspace all-target Clippy with `--locked --offline -j1
-- -D warnings` passed. Discovered inventory engine 372, project 37,
UI 449 (four new tests), not a full-gate count. No GPU/snapshot regeneration
or user data. Full gate/CI pending; no native AT/window-manager, IME,
full route matrix or M2 acceptance claimed.


## 10. M1a-2 — Dashboard entry points only (R1 scoped candidate)

Main `be68925b07f63a3509a45c464208d2134acbc54a` (PR65 merged M1a-1,
including the bounded File/file-row menus). The prior sections record
their respective historical bases. The owner approved this Dashboard
alias slice, not M1b grouping or new behavior.

| New named destination | Gate and existing handler |
|---|---|
| Dashboard File → Quit | Same always-available Dashboard lifecycle request `DashboardAction::Quit` as integrated Close; the app dispatches `request_release(Release::Quit)`, retaining the dirty/unsaved-feedback and pending lifecycle guards. A Cancel does not save, discard, or close the retained project. Editor File → Quit and native/integrated close remain. |
| Dashboard Edit → Local reference library… | Enabled **only with no active project session**, derived from `OpenRoots.active.is_none()`, not from whether the Resume button is available or whether an editor tab is active. Recheck `session.project().is_none() && !lifecycle_blocked()` at dispatch, then use existing `open_local_references`. Preferences and explicit selected file/folder preview keep the checked handlers and machine-local scope. On first open with fresh library state, only the remembered location is shown without sampling its files; a reopen may display the already sampled in-memory selection, without another read. A selected entry without a project has no usable Add destination or reference Undo. If the Dashboard retains a project (even with no tabs or an unavailable registry record), this row is disabled; use the existing Editor entry when available. |

These are internal UI dispatch aliases only. No new public/JSON/MCP ID,
scan, project access, provider, source/registry write or permission.
The short Dashboard menus keep all old rows; no duplicate workflow menu
or regrouping. Existing named routes **do not need a duplicate**:

- Editor Edit → Local reference library… (A), Bibliography panel and
  Settings entry already open the same library. Insert → Find
  references… (discovery), Import DOI…, Import from Zotero… and Import
  bibliography file… are P, not PDF- or active-file-dependent, including
  Typst as before. The last picker accepts RIS/CSL-JSON, **not a .bib
  file**; local .bib preview is the library, and ordinary project file
  import is File. Keep existing separate Send/Connect/preview/Add
  decisions; do not introduce a network or source-write alias. The
  LaTeX Citation/Refresh and Bibliography rail gates stay as they are.
- Editor File → Version control… (P) already opens Git status; compiler
  setup is in both Help menus, Open sample is in both File menus and
  the Dashboard sidebar, Editor Dashboard and Dashboard Resume use
  their existing release/navigation paths. Dashboard MCP is **deferred**:
  Editor Help → MCP server… already opens the command/audit dialog (A);
  the existing audit tail is byte-bounded but opens a path without the
  checked no-follow/special-file handling needed for an R2 hardening
  decision. No new Dashboard route, process, audit scope or permission.
- View → Review comments/Comments… already open Review/Manage (P).
  This is not an immediate Insert comment, Accept/Reject or suggestion;
  preserve the selection and guarded Review decisions. View → Symbol
  info, Go to definition, Find references retain active-file gates.
  Jump PDF to cursor retains LaTeX/current freshness and actual
  `sync_ready` checks; no additional SyncTeX action on an old PDF.
  The actual editor Code | Visual selector, Edit/rail Settings and
  transient layout toggles already have names. Do not introduce a
  hidden-editor mode change or additional persistent setting. Any
  remaining compact reachability problem of a legacy menu is a
  separate viewport test/fix, not a reason to duplicate commands.

Actual local tests (`tests_m1a.rs`): compact EN/VI at actual 125% scaling,
real pointer/AT focus/Enter activation and actual hit bounds; dirty
retained Dashboard Quit → existing confirmation → Cancel/Escape, stale
AT Click during that decision does not replace or approve it. With no
project the machine-local library opens the remembered location and
waits for explicit preview; actual selected entry cannot choose a
project bibliography. No project, source, registry or preference bytes
are modified by navigation/cancel. A retained project with no active tab
and an artificially unavailable synthetic record cannot use the alias
even when Resume is absent; stale and disabled AT actions are inert.
After restoring that fixture record, Resume and the existing Editor
Edit library route work. No native picker, user data, model/network,
compiler or source publication in the new tests. The exact exercised
source `dc08ec72f0991dee9268c35dd362e7233e9c9dd4` passed **6/6 M1a**
(two new Dashboard tests, four existing M1a-1) and **54/54 exact related
regressions** (1 Bib, 29 engine, 24 UI; 60 distinct tests across both
runs), offline and serial. Strict workspace all-target Clippy
`--locked --offline -j1 -- -D warnings` passed. Discovered inventory
engine 372, project 37, UI 451 (two new), not a full-gate pass count.
No GPU or golden update; full gate/CI pending; no native
AT/IME/window-manager or M2 acceptance claim.
