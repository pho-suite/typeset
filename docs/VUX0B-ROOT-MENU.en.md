# VUX-0b2b — six editor root menus before regrouping

[Tiếng Việt](VUX0B-ROOT-MENU.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[Editor-state evidence](VUX0B-EDITOR.en.md) · [M0 route ledger](OVERLEAF-MENU-LEDGER.en.md)

**R0 test/evidence only.** Draft against main
`d2bfd1ca9da294eda1f84d27c16d8d7f98b88cd8` (M1a2 / PR67).
No new menu, changed predicate, grouping or command ID; no change to
existing M1a guard tests, production code, dependencies or goldens.
Actual execution and image review are pending; the matrix below is
planned coverage, not measured success.

## Planned cases

| Slice | Cases |
|---|---|
| Ordinary controls | LaTeX, 900×600/1024×768 logical × EN/VI × light/dark × 100/125/150% = 24; plus 1920×1080 × EN/VI × light/dark @100% = 4 |
| Targeted controls | 900×600 @125%, EN light and VI dark, each in Typst and LaTeX project without an active document = 4 |
| Explicit ignored real-renderer evidence | Six editor root menus (File, Edit, Insert, View, Format, Help) × 900 EN light, 900 VI dark, 1920 EN dark, 1920 VI light, all @100% = 24 PNGs |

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
| File | Legacy Quit tail scroll and hover, focus root New file back into view, actual New file dialog and Cancel |
| Edit | Find opens its named field, Escape closes it; disabled without an active document |
| Insert | Snippets and, for LaTeX, Symbol open then Escape; never insert a snippet/symbol |
| View | Command palette open/Escape; inspect Language submenu choices, never select a new language |
| Format | Focus Bold only; without an active document send the disabled row's AT click and assert inert |
| Help | Keyboard shortcuts (compact), About (wide), then Escape |

After each control root, verify unchanged document paths/text, dirty
flags, active document, engine revision, accepted PDF identity/generation,
logical DPI/theme/locale, and exact synthetic project files and bytes.
The tests do not open a picker, MCP, provider or compiler; do not
invoke source mutations, preferences or clean Quit. Existing M1a real
dirty-Quit/Cancel, recovery, selected-folder and no-project library
guards remain independent mandatory tests. No real project, OS window,
native IME/AT/keyboard timing or performance claim.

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
and the real renderer. It creates a plan, deterministic PDF fixture
and 24 PNG/JSON pairs without overwriting existing files. The ordinary
test logs preserve the inventories. Raw images, logs and fixtures stay
private under ignored output. Result counts, actual limitations,
inspection and hashes must be added after the real runs; this draft
does not certify native menu clipping, accessibility or release QA.
