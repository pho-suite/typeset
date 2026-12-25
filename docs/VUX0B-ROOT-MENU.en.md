# VUX-0b2b — six editor root menus before regrouping

[Tiếng Việt](VUX0B-ROOT-MENU.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[Editor-state evidence](VUX0B-EDITOR.en.md) · [M0 route ledger](OVERLEAF-MENU-LEDGER.en.md) ·
[Evidence manifest](VUX0B-ROOT-MENU.manifest.json)

**24 December 2026, R0 test/evidence only.** Originally drafted on
`d2bfd1ca9da294eda1f84d27c16d8d7f98b88cd8` (M1a2 / PR67);
actual run against main `b54085bbc1243ed1fea98fcdf5ee5bc93a7062b8`
(PR70), exact tested harness `756a02811cab33c855f9db7c3a97330ae7ccd2ce`.
No new menu, changed predicate, grouping or command ID; no change to
existing M1a guard tests, production code, dependencies or goldens.
The following is observed baseline evidence, not menu acceptance.

## Actual results

| Slice | Cases | Result |
|---|---|---|
| Ordinary controls | LaTeX, 900×600/1024×768 logical × EN/VI × light/dark × 100/125/150% = 24; plus 1920×1080 × EN/VI × light/dark @100% = 4 | 28/28 cases |
| Targeted controls | 900×600 @125%, EN light and VI dark, each in Typst and LaTeX project without an active document = 4 | 4/4 cases |
| Explicit ignored real-renderer evidence | Six editor root menus (File, Edit, Insert, View, Format, Help) × 900 EN light, 900 VI dark, 1920 EN dark, 1920 VI light, all @100% | 24/24 PNGs |

Final ordinary run **2 passed, 0 failed, 1 ignored, 458 UI filtered**,
23.42 s; separate ignored renderer **1 passed, 0 failed, 460 UI
filtered**, 8.95 s. Strict all-target workspace Clippy exited 0.
Actual discovered inventory: engine 372, project 37, UI 461
(previous 458 + two ordinary and one ignored). Parameter cases are not
separate Rust tests. Full gate/CI/merge and native QA are separate.
First ordinary run failed both tests at the first View→Command
palette pointer check (LaTeX and Typst). The test-only refinement
records that existing failure separately, and verifies the actual AT
menu route; no production fix or claim of pointer success.

Each control case examines all six roots (32 × 6 = 192 root
inventories). This is not the Dashboard menu set. The fixture is the
existing tracked synthetic LaTeX sample or a small synthetic Typst
source, production-default Code LineEditor, Split, integrated headless
caption and rounded panes; no build trust, autosave or build-on-save.
The deterministic one-page text PDF is accepted with its actual current
texture and **Unverified** freshness, not a compiler result. The
no-active state closes a single clean synthetic tab while retaining
the project and accepted PDF, distinct from Dashboard/no project.

## What is measured

The tests open a real menu with a pointer, enumerate the retained
AccessKit tree, and match actual IDs to widget records collected during
the same UI pass. The last completed pass supplies widget bounds and its
clipped interaction rectangle, transformed to global logical points.
Root labels must be unique, enabled and nonoverlapping in one row;
each menu's actual labeled rows and enabled/disabled states are checked
against current source, including the Typst and no-active exceptions.
The inventory records role, full accessible name, AT ID and bounds,
widget bounds, clipped hit rectangle, enabled state, click sense, focus,
popup bounds and viewport at every initial menu opening. A positive
inside-clip flag or AT-only focus is **not** a claim that the row's full
visible text fits, that it is topmost, or that it can be clicked.
Actual safe pointer routes require a complete hit rectangle and the
real hovered response before click. Old clipped/unreachable rows are
recorded separately, not silently passed as pointer successes. The
bounded File menu's legacy Quit tail remains a mandatory actual
scroll/hover check (never activate clean Quit).

| Root | Safe route exercised when reachable; no new behavior |
|---|---|
| File | 32/32 legacy Quit tail scroll and actual hover, focus root New file back into view, actual New file dialog and Cancel |
| Edit | 30/30 actual pointer Find opens its named field and Escape closes; 2/2 no-active disabled |
| Insert | 32/32 actual pointer Snippets and 30/30 LaTeX Symbol open then Escape; never insert a snippet/symbol |
| View | Pointer → Command palette not open after click in **32/32**; separate actual AT click opens and Escape closes in **32/32**; 32/32 Language submenu inspections (two choices), no selection |
| Format | 30/30 Bold focused only; 2/2 without an active document send the disabled row's AT click and assert inert |
| Help | 28/28 Keyboard shortcuts (compact), 4/4 About (wide), actual pointer and Escape |

After each control root, verify unchanged document paths/text, dirty
flags, active document, engine revision, accepted PDF identity/generation,
logical DPI/theme/locale, and exact synthetic project files and bytes.
The tests do not open a picker, MCP, provider or compiler; do not
invoke source mutations, preferences or clean Quit. Existing M1a real
dirty-Quit/Cancel, recovery, selected-folder and no-project library
guards remain independent mandatory tests. No real project, OS window,
native IME/AT/keyboard timing or performance claim.

## Observed geometry and visual review

All 192 initial inventories have unique, enabled, aligned six-root
controls with positive clipped hit rectangles. The row count and
enablement matched current predicates; for this non-Windows build:

| Menu | LaTeX rows (Typst) | Measured popup height, points | Initially not fully inside clip |
|---|---:|---:|---|
| File | 23 (23) | 400 | 11 in all 32 cases, bounded scroll; initial Word count through Quit tail |
| Edit | 15 (15) | 516 | 0 in all cases |
| Insert | 17 (11) | 580 (362) | 0 in all cases |
| View | 27 (26) | 974 (942) | 11 at 900 LaTeX/no-active, 6 at 1024 LaTeX, 10 at 900 Typst, 0 at 1920 |
| Format | 15 (12) | 529 (420) | 0 in all cases |
| Help | 4 (4) | 138 | 0 in all cases |

All six measured initial popup widths are 599.625–600 logical
points (even Help's four rows). The File tail's actual wheel/hover
reachability passed in all 32 cases, not just AT presence. The older
unbounded View popup extends outside the logical viewport in all
28 compact/targeted cases; at 900 EN light its actual bounds are
(176, 0)–(776, 974) on a 900×600 viewport. At 900 LaTeX the first
incompletely clipped row is Project and outline; its following
breadcrumbs, equation preview, system title bar, zoom/present/fit
and navigation/SyncTeX rows are clipped. At 1024 LaTeX the clipped
tail starts Zoom out. At 900 Typst the same 900 tail excludes the
absent LaTeX-only SyncTeX row. No universal pointer or keyboard
reachability claim from these initial bounds; routes not performed
remain untested, not marked as working.

The first opening pointer click on View→Command palette leaves no
palette open in every case, even with actual menu hover. The current
render order and outside-click check in `palette.rs` are consistent
with immediate dismissal by the same outside click; the separate
AT action does not have that pointer click. No Enter is sent into the
palette (first command can compile). Keep this as a distinct R1
follow-up, not a regrouping or altered command predicate.

All 24 PNGs were inspected via six contact sheets of the actual popup
regions, and representative full compact screenshots. They show the
current rounded/violet style, broad blank row space, the initially
scrolled File viewport, Insert almost full-height at 900, and the
View bottom visibly missing at 900 versus visible at 1920. Accessible
names are not evidence of visual fit or of complete hit coverage.
These are actionable baseline observations for narrower/bounded
menus and the palette click fix in separate changes; no menu rows,
command IDs, grouping, new actions or guards changed here. Preserve
M1a reachability and cancellation tests when making those changes.

## Private repeatable evidence

Use the same exclusive serial offline test/GPU profile as
[VUX-0b1](VUX0B-EDITOR.en.md). The ordinary tests are
`vux0b2b_root_menu_control_matrix` and
`vux0b2b_root_menu_typst_and_no_active`. Run the ignored
`vux0b2b_root_menu_pictures` separately with a fresh private ignored
directory:

```sh
mkdir -p target
export VUX0B_ROOT_MENU_PICTURES="$(mktemp -d "$PWD/target/vux0b-root-menu-XXXXXX")"
chmod 700 "$VUX0B_ROOT_MENU_PICTURES"
export REQUIRE_SNAPSHOTS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
unset UPDATE_SNAPSHOTS
cargo test --workspace --lib --locked --offline -j1 \
  vux0b2b_root_menu_pictures -- --ignored --test-threads=1 --nocapture
```

The ignored test demands an empty private output directory, no UPDATE,
and the real renderer. It produced the plan, deterministic PDF fixture
and 24 PNG/JSON pairs without overwriting existing files. The
[manifest](VUX0B-ROOT-MENU.manifest.json) reconciles all 32 control pass
lines, 192 inventories and 24 PNG headers/dimensions/hashes, grouped
geometry and exact safe-route outcomes. It records both initial failure
and corrected test-only run log hashes, tested source/lock/fixture/font
hashes and the configured headless Vulkan/lavapipe profile (adapter not
separately enumerated). Summed fixture-to-encoded-PNG time 8.537 s is
neither typing/resize performance nor native latency. Raw images, logs,
contact sheets and fixtures stay private under ignored output. No new
goldens or threshold changes, and no native clipping, accessibility or
release QA certification.
