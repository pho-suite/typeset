# M1b-1 — Compact File and Edit menus (R1, candidate)

[Tiếng Việt](M1B-FILE-EDIT.vi.md) · [Before evidence](VUX0B-ROOT-MENU.en.md) · [Command ledger](OVERLEAF-MENU-LEDGER.en.md)

The six editor menu roots stay in their original order. Only File and Edit are regrouped here; Dashboard, View, Insert, Format, Help, title/Layout, editor toolbar and PDF controls are unchanged. The original 23 File leaves (22 on Windows) and 15 Edit leaves remain, with common tasks directly available and exactly one submenu level. No new palette command ID or shortcut. All existing leaf labels, predicates, dispatch/confirmation/picker paths, and immediate preference timing are retained.

| Root | Direct entries | One-level submenus and leaves |
| --- | --- | --- |
| File | Restore unsaved changes, New file in project root, Save, Save all, Word count, experimental retex (non-Windows), Dashboard, Quit | **New project:** LaTeX, Typst, from template. **Open:** project, file, sample. **Import:** project ZIP, file. **Export:** PDF, source ZIP. **File on disk:** compare active file, reload clean file. **Project tools:** History, version control, submission check. |
| Edit | Undo, Redo, Select all, Toggle comment, Find, Check spelling, Local reference library, AI multi-file edit | **Search:** Find and replace, Replace in open files, Find in project, Find in PDF. **Preferences:** Autosave, Settings, AI settings. |

The grouped panels measure translated label/shortcut room locally, use the existing menu row face and bounded vertical scroll, and the existing egui parent/submenu stack (rather than independent popups). Navigation must not dispatch any action. No change to source/disk/recovery/registry/build/picker/network permissions; the explicit action remains subject to its old guards. In particular the file-on-disk routes still use the active document and clean-reload predicate, release still requires its original confirmation, the compiler choice stays transient, and an accepted/stale PDF still uses the original export guard.

## Actual local verification (25 December 2026)

[Measured cases and artifact hashes](M1B-FILE-EDIT.manifest.json). Control tests used `d87e70b2dbcefa9dbc96a8838f1da27fec29be0f` on the verified palette candidate `ee43a3b089b9b489e8d53f4dd2b84e5872e3e56d`. The only following source change before the raster test `2a74b6290b44e9ed98e0833aa3d9d29662ce4864` is an opt-in ignored synthetic capture test and its private-output helper. Both exact tested trees, code/fixture/log/artifact hashes are recorded in the manifest. Neither test tree is an integrated main merge.

| Verification | Actual result |
| --- | --- |
| Six-root EN/VI, light/dark, 900/1024/1920, 100/125/150% compact | 32/32 cases, 192 root inventories, **256 child inventories / 704 observed child leaves**. Verified all named leaves and predicates, actual clipped interaction rects, full translated label/chord/arrow room, hover and native Left with stationary pointer, live category focus, Right reopening, Escape to the root and live opener focus. Two child inventories are all-disabled in the no-active fixture. Two Rust tests pass, one ignored old raster; 60.88 s. |
| Explicit short viewport + actual safe activation | Two Rust tests, EN/VI at 900×480 and 900×600: actual child position, label/key/arrow room, native Back/Right/Escape, New LaTeX project pointer and Cancel, Replace in open files AT and Cancel. 3.24 s. |
| Existing checked routes | All four M1a tests pass (1.18 s): real shorter viewport wheel/dirty Quit Cancel, New-root dialog, active-file comparison and clean reload guard, pending recovery/no-active. Both fixed PDF Find tests pass (6.73 s) through Edit → Search, including retired IDs, plus the 12-case observation test rerun (2.82 s). Command catalog and shortcuts (22 public IDs) and existing Ctrl-K test pass. View pointer and AT palette routes remain 32/32 each. |
| Strict workspace all-target Clippy | Pass on both sources. UI inventory listed 468 on control source; one additional explicit ignored raster test was run on the later test-only source (468 others filtered). |

**Measured menu density.** Current File root width 275–277.219 logical points, height 400; Edit 217–290 ×356. File now has 14 root rows including six categories (13 on Windows), with three initially clipped rows in the measured bounded scroll; the old baseline had 23 and 11 clipped. Edit has ten root rows including two categories, no clipped root rows. Measured children are 214–281 points wide; no child row lacked full clipped geometry across the 256 inventories. The File tail is still real-scroll and keyboard reachable, not simply declared so.

## Raster review and limitations

Actual Vulkan renderer produced 40/40 PNGs with the specified logical/physical extent in 16.30 s: eight File/Edit root plates with matching historical IDs, plus 32 current-only submenu plates (eight paths × four EN/VI, theme and width combinations). All captured submenus show focus on their actual enabled last leaf and then validate native Left with stationary pointer; all 40 return focus to the root on Escape, and preserve source/disk/PDF fixture state. The historical eight paired raw PNG/JSON hashes and all current raw PNG/JSON hashes were verified; the synthetic PDF and three tracked source hashes match the baseline. Ten contact sheets for visual review and sampled whole frames show the rounded separate panes, readable menu labels/shortcuts, arrow space and focus ring, without observed overlap. The sampled File root still uses its bounded scroll. No golden updates.

The historical matching IDs are from PR70-era `756a028` (before adaptive PR71); compare menu geometry only, **not all decoded pixel differences as effects of this R1 change**. The new children have no old matching images. Native window manager/IME/AT, wider QA, full integrated gate and CI remain separate. No real user project or new permission.

The separate [M1b-2](M1B-OTHER-MENUS.en.md) candidate covers the other editor roots; File/Edit remain this slice.
