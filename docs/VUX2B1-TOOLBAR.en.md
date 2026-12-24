# VUX-2b1 — adaptive editor toolbar, matched evidence

[Tiếng Việt](VUX2B1-TOOLBAR.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[Recorded before](VUX0B-TOOLBAR.en.md) · [After manifest](VUX2B1-TOOLBAR.manifest.json)

**24 December 2026, R1 runtime candidate.** Implemented and locally exercised
on main `d654d63ae2ec0cf3b70be6046f30ef28978b071f` (PR68) plus exact
candidate `dc4b4fafb186836629d7317e91986698de7c847c`, tree
`1d0c081aaace145c73375dcd298be349f996c0a1`.
After checking the four ordinary snapshot differences, their exact rendered
outputs were accepted; the six commits were then rebased unchanged onto
PR69 main `cae9c2e0a121725dab7f5e11376c93bd0b1c17b9`.
Post-copy exact tests on `93893758a2760cbe88cf07c6db06a9fb0a4df197`
subsequently passed (below). The seven commits were then rebased unchanged
onto PR70 main `b54085bbc1243ed1fea98fcdf5ee5bc93a7062b8`. Exact final
integrated full gate/CI/independent review remain required. The 32 captures
retain their actual earlier source identity; PR70's separate PDF Find
geometry change concerns the open search strip, not this toolbar.

## Change and actual focused results

Prioritize measured logical widths for existing Undo/Redo, More, the
localized Code|Visual selector and Find. Admit independent, whole Heading,
Bold+Italic, Settings, and Bullet+Numbered groups in that order as space
permits, with the exact displaced formatting complement in More. Settings
retains its existing Edit route if the direct icon is absent. Existing
LaTeX/Typst action gates, visual/source handling, rounded separate panes,
4-point gaps, palette, shortcuts and source/build guards stay. The exceptional
core can use two rows; the advanced icon strip can wrap. Action identity is
scoped to the current toolbar owner/partition and semantic target, not its
reusable position. A changed partition, file/project or Escape closes only
owned popups. Actual commands use the existing guarded handlers and one
deferred intent, not new command IDs or persistence.

| Actual local slice on `dc4b4fa` | Result |
|---|---|
| Four ordinary Rust tests: measured monotone group boundaries, existing action/resize/cancel/Undo with typed text, compact popup tail pointer, retired row targets after resize/tab changes | **4/4**, 1.12 s |
| Adapted matched selected geometry + actual popup cancellation | **80/80** parameter cases, **160/160** actual opens and Esc closes |
| Existing exact formatting and Undo | **20/20** edit/Undo cases, 16 AT + 4 physical Numbered clicks (two direct, two overflow) |
| Actual matched wgpu raster (explicitly executed ignored test) | **32/32** PNGs, no missing; 13.39 s |
| Prior VUX-0a + VUX-0b1 compact regressions | **24/24** (4.01 s) + **120/120** (50.19 s) |
| Strict Clippy, workspace/all targets/offline/locked/-j1/`-D warnings` | PASS, 11.22 s |

The 80/160/20 checks share one ordinary Rust test (38.13 s), not 260
individual Rust tests. Engine **372**, project **37**, UI **459** were
discovered on the exercised source, not all passed in these focused runs;
UI base 455 + 4 new ordinary tests. The PR69-rebased integrated focused run discovered UI 460, including
the separate PDF Find R0 test. The final PR70 rebase must rediscover its
exact inventory. The initial
standalone test's Math AT node was not yet present on one frame immediately
after More activation; the final bounded single-activation assertion found
20/20 real More popups open on pass 1 and actual enabled unique Math on pass
2, without a repeated click or source modification. The main live geometry
checks still require actual enabled widgets, exact complementary routes and
safe clipped hit rectangles rather than assumed positive AT bounds.

Every earlier explicit roundtrip remains: exact existing expected source edit,
one real Undo, unused open buffer/source/config/PDF on disk and trust/build
unchanged. The four Numbered physical press/release tests assert exact one
revision increment for the edit and one for Undo, using the actual direct
or overflow widget according to the measured group. The 16 AT cases check
exact source and one Undo, not an exact revision delta claim. Actual Escape
cancellation never changed source/revision. The new stale-row and typed
Space/Unicode checks preserve source and target ownership/handler guards.

## Actual before/after raster and geometry

The plan bytes, all 32 case IDs, the three generated fixture hashes, renderer
configuration and fonts match the recorded [before manifest](VUX0B-TOOLBAR.manifest.json).
The after manifest preserves actual geometry, clipped hit/widget bounds,
direct groups, PNG and metadata hashes and decoded RGBA pixel comparisons.

- 900 Code/split LaTeX/Typst: all optional groups remain in the existing
  appropriate overflow (Settings via Edit); 14 of 16 narrow PNG pairs are
  pixel-identical, and the other two HiDPI dark pairs differ by only 1 and 2
  pixels with channel deltas below 40. The Normal menu row remains 586 pt,
  about 600 pt with padding; this popup size is not fixed here.
- 1024 Code/split actual geometry: 12 EN cases admit Heading alone; 12 VI
  cases already need full overflow because the measured localized selector
  is wider. On the whole matrix, 36 have no optional direct groups, 12
  Heading alone, 32 all four groups. At wide Code and tested Visual
  editor-only widths, the direct list pair joins Heading/B/I/Settings,
  reducing More to remaining advanced insert items. The More tail is now
  Table, not Numbered; actual Typst gates remain. The 1920 Heading popup
  retains its six rows, width 586 pt. Width/focus polish stays separate.
- Every channel-delta >40 pixel of the 16 wide/Visual changed cases is in
  the toolbar/open-popup area x527–825, y101–164 (100% physical; the wide
  Heading changes only x534–612, y101–112). No larger pane restyle.
- All **12** wide split raw PDF marker crops `[1150,160,1800,500)` are
  decoded-identical before/after (RGBA SHA-256
  `42416a477f0ea6d682e41589c2b2faa3da71b0403147420a80c26f81c68a745f`,
  1589 opaque dark pixels each). Actual checked adopted Unverified PDF
  texture, never compiled; not complete PDF content/anchor evidence.
  VUX-0b1's PDF-only 400% marker-outside-view caveat is a different state.
- **0/160** focused and **0/32** raster Esc cancels returned focus to the
  trigger in the measured frame. Width and focus-return are next toolbar
  refinement targets, not claims of repaired behavior. Outer (4,4) is
  transparent RGBA (0,0,0,0) in all 32 headless raws; this does not prove
  actual window resize/compositor appearance.

## Ordinary snapshot review

The first required ordinary snapshot filter had 11 engine tests green,
UI 5 passed and 6 failed; these are **four** files because TextEdit and
LineEditor compare the same editor goldens. The 1280×720 comparator marks
a pixel changed for an absolute channel delta **>40** and fails if more
than 18 of 921600 pixels differ at that threshold. Actual differences:

| Golden | Changed >40 pixels |
|---|---:|
| editor-dark.png | 170 |
| editor-light.png | 182 |
| setup-list-dark.png | 127 |
| setup-confirm-light.png | 137 |

All >40 pixels are confined to x526–604, y93–104, the adaptive editor
toolbar row. The additional 50 changed pixels per image (split
handles/separator) are below threshold (at most 39). The setup snapshot
function deliberately renders the same EditorOnly app behind its modal
overlay: the tiny changed dimmed toolbar, not the dialog design, changes
both setup screenshots. All four exact old/new pairs were reviewed;
only those four actual generated `.new.png` byte sequences were
hash-checked and copied to their tracked counterparts. No broad regeneration
or `UPDATE_SNAPSHOTS`, no new golden/reference file, no changed Gallery
goldens. The manifest records both hashes, bounding boxes and counts.
**Post-copy integrated run passed** at exact `93893758` on PR69 main:
22/22 ordinary snapshot filter tests (engine 11, UI 11, both editor
backends/setup/Gallery), no remaining `.new.png`, four candidate tests
(1.17 s), 80/160/20 matched cases (38.81 s), prior 24 (3.97 s) and 120
(49.46 s), strict Clippy (10.44 s), 0 failures. These are actual focused
runs, not a full gate. PR70-rebased exact full gate and CI remain pending;
no rerender or golden change after the reviewed copy.

## Reproduce and remaining scope

Use the same private synthetic-only offline working recipe in
[VUX-0b2a](VUX0B-TOOLBAR.en.md), one exclusive GPU/compile job, no native
capture, source save, actual build/compiler trust, network/provider or
`UPDATE_SNAPSHOTS`. Run the four ordinary toolbar tests (filter
`editor_toolbar_`), `vux0b2_toolbar_geometry_and_cancel`,
`vux0b2_toolbar_pictures -- --ignored`, both prior compact tests,
then `snapshot` with `REQUIRE_SNAPSHOTS=1`, strict workspace Clippy,
format/security gate and exact-head CI. Preserve before manifest and
original capture source; raw images/logs remain private ignored output.
The after setup-to-PNG times (sum 12.985 s, 246–869 ms per case) are not
a typing/native latency or regression benchmark.

The six root menus, width/focus-popup polish and remaining toolbar groups
(VUX-2b2), PDF toolbar/Find changes, dashboard and all native/WM/IME/AT
acceptance are separate. No added dependency, feature, backend, permission,
source-write semantics or third editor mode.
