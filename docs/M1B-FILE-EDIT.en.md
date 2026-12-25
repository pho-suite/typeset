# M1b-1 — Compact File and Edit menus (R1, candidate)

[Tiếng Việt](M1B-FILE-EDIT.vi.md) · [Before evidence](VUX0B-ROOT-MENU.en.md) · [Command ledger](OVERLEAF-MENU-LEDGER.en.md)

The six editor menu roots stay in their original order. Only File and Edit are regrouped here; Dashboard, View, Insert, Format, Help, title/Layout, editor toolbar and PDF controls are unchanged. The original 23 File leaves (22 on Windows) and 15 Edit leaves remain, with common tasks directly available and exactly one submenu level. No new palette command ID or shortcut. All existing leaf labels, predicates, dispatch/confirmation/picker paths, and immediate preference timing are retained.

| Root | Direct entries | One-level submenus and leaves |
| --- | --- | --- |
| File | Restore unsaved changes, New file in project root, Save, Save all, Word count, experimental retex (non-Windows), Dashboard, Quit | **New project:** LaTeX, Typst, from template. **Open:** project, file, sample. **Import:** project ZIP, file. **Export:** PDF, source ZIP. **File on disk:** compare active file, reload clean file. **Project tools:** History, version control, submission check. |
| Edit | Undo, Redo, Select all, Toggle comment, Find, Check spelling, Local reference library, AI multi-file edit | **Search:** Find and replace, Replace in open files, Find in project, Find in PDF. **Preferences:** Autosave, Settings, AI settings. |

The grouped panels measure translated label/shortcut room locally, use the existing menu row face and bounded vertical scroll, and the existing egui parent/submenu stack (rather than independent popups). Navigation must not dispatch any action. No change to source/disk/recovery/registry/build/picker/network permissions; the explicit action remains subject to its old guards. In particular the file-on-disk routes still use the active document and clean-reload predicate, release still requires its original confirmation, the compiler choice stays transient, and an accepted/stale PDF still uses the original export guard.

## Verification (execution pending)

Preserve the historical 24 December baseline manifest unchanged. Re-run the six-root EN/VI light/dark 900/1024/1920 compact/wide matrix: exact leaf inventories and enabled predicates across all eight new groups, actual pointer hover, child viewport/hit bounds and complete label/shortcut/arrow paint room including 900×480, with direct paths not duplicated, Left and Escape to live category with a stationary pointer, Right reopen, Escape back to live root, and unchanged source/fixture/PDF bytes. Keep existing File root-New/Cancel and Quit tail pointer/keyboard tests, forcing a shorter synthetic viewport to retain genuine scroll proof where necessary. Re-run M1a compare/reload active-file and draft/dirty guards through the moved path, and the actual PDF Find route through Edit → Search. Add actual safe New LaTeX project pointer/cancel and Replace in open files AccessKit/cancel. Check 22 stable public IDs/shortcuts, all earlier guards, and the full exact gate/CI. Capture matched synthetic before/after images without golden updates; native window manager/IME/AT acceptance remains separate.
