# PHO Typeset: M0 menu route ledger

[Tiếng Việt](OVERLEAF-MENU-LEDGER.vi.md) · [Feature and menu roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md)

**Decision record, 2026-12-24 — R0 inventory/planning only.** Source inspected at main
`7402403a5b41c4ca3eef1863450077ab0593c5b6` (PR48) and the PR49 roadmap candidate
`e8fe44068d0ab20c87961ac39a29cb4d6a015fb2` (identical UI source). No runtime route is
changed or removed by this document; the rightmost columns are proposed destinations, not
shipped features or verified replacement routes. Reconcile this ledger against the exact
implementation/rebase candidate, particularly F03/F05/F07, before removing any legacy route.
No build, new permission, network action, storage schema or security decision is authorized here.

**Current status:** [Roadmap status index](ROADMAP-STATUS.en.md). M0 #54 is merged as inventory only. Since its audited UI baseline, F05 #50 Remove, History titlebar #51, F07 #52 PDF worker, F03 #53 measurement, F04 #55 all-open-project Trash and F01 #59 fail-closed source evidence have merged. The row/caption/PDF predicates below intentionally describe the historical audit SHA; reconcile them with exact current code (including F01 #59 checked source samples) before adding tested aliases or removing any legacy route.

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
(FP4); non-fullscreen extra PDF viewer or rich DOCX/HTML/Markdown export (FP7 R3);
cloud Upload/Submit/account/shared editing/history/chat/sync/Premium; AI-labeled
Abstract/Keywords/Title generators or new providers; editor-tab visibility control (not an
existing toggle). Keep current local functionality truthful and exactly Code + Visual.
No R2/R3 approval is inferred from this inventory.

## 7. M1/M2 implementation and test ledger (future, not run)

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
