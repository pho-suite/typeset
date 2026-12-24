# VUX-0b3b — compact PDF Find observation

[Tiếng Việt](VUX0B3B-PDF-FIND.vi.md) · [Manifest](VUX0B3B-PDF-FIND.manifest.json) ·
[Visual roadmap](OVERLEAF-UX-ROADMAP.en.md)

**24 December 2026 — R0 evidence, not a layout pass.** The full workspace's
existing Edit → Find in PDF route was exercised on audited main
`af024ab548d6fbae66223ec9f35d991828d7941d` (PR66) with the exact tested
harness `8e5492b07e1a060316ab46ead39978f4828050a0`. The test-only changes
were subsequently rebased unchanged onto PR67 main; the recorded
observations remain from the tested SHA, not a new run on the rebase.

One focused Rust test passed in 2.19 s, 451 UI tests filtered. Twelve
unique logical-view cases (900×600 and 1024×768, EN/VI, light theme,
100/125/150%) used the real synthetic one-page PDF marker, production
Code LineEditor, and actual workspace. No GPU, native screen, compiler,
build trust, network, golden update or user data.

| Logical viewport | Cases | Field bounds and actual clipped hit (x points) | Close bounds and hit |
|---|---:|---|---|
| 900×600 | 6 | 876–1076; hit 876–884 (8/200) | 1080–1104; clip ends at 884, empty hit |
| 1024×768 | 6 | 1000–1200; hit 1000–1008 (8/200) | 1204–1228; clip ends at 1008, empty hit |

**12/12 show a real overflow defect.** AccessKit reports the field present
and focused, but the actual egui focus-candidate/memory cross-check did
not verify keyboard focus. Only 8 of 200 points of the field have a
positive clipped hit rect; Close has none. No search text, next/previous
pointer activation, pointer Close, or Escape was attempted; this is
not evidence that keyboard search fails or matches/navigation succeed.
The test records absent counts/navigation honestly. All 12 retained
the active buffer text, clean flag, revision, source/config/PDF bytes,
Unverified accepted PDF key and display generation; no build or dialog.

The [manifest](VUX0B3B-PDF-FIND.manifest.json) contains all 12 actual
observation records, exact test-source provenance and focused log hash.
The raw log stays private in an ignored target directory. The test
passes its observation/invariance gate, not geometry or native QA. It
does not replace VUX-0b3's main PDF toolbar/log/zoom/guard evidence.

**VUX-2c first target:** retain the current search semantics and exposed
route, move only the existing Find strip to the full PDF toolbar width
below Compile/options, reserve the measured count and navigation/close
targets, and fit the field to the remaining width. Repeat this exact
matrix with strict actual hit, focus, typed query, next/previous, close
and Escape assertions. Preserve accepted PDF and source guards, existing
palette and separate rounded panes. No new command or persistence.

## VUX-2c1 implementation candidate (focused tests passed)

The isolated R1 child moves the existing Find strip beneath the unchanged
Compile row in the PDF pane. It measures the current field's minimum,
the existing icon faces and the widest bounded match-count label (the
same 500-match cap), reserves Previous/Next/Close before the field's
existing preferred 200-point width, and uses a wrapped secondary row
only if the measured single-row minimum cannot fit. The same query,
submit, navigation, close and Escape callbacks and enabled/accepted-PDF
conditions are retained. Transient controls are scoped to the accepted
display generation; no source, build, freshness, palette, pane, native
window, persistence or permission changes.

**Actual early focused evidence:** tested exact
`29bb9346805dae6175e7956d024f176299f9fcbc` on the unmerged R0 candidate
`25c91df96218aa298593e6adc0f3b73f9e4bd307`. The initial incorrect fixture
count assumption was corrected only in the new tests; layout runtime
unchanged. The four-test `pdf_find` filter passed in 9.22 s (454 UI
filtered). All 12 strict compact cases passed real full-hit controls,
live Craft focus, typed `p` (actual **1/3** matches), Enter/Shift+Enter,
pointer Next/Previous/Close, Escape, and unchanged source/PDF state.
The genuine replacement marker has five P/p glyphs: new key/generation
adopted, reopened Find stayed at **1/5** when old raw Next/Close AT
targets were replayed, then current Next reached 2/5.

The separate unchanged R0 observation harness, rerun on the after
candidate, now has fully interactive empty fields and Close in all
12 cases. Before: 8/200 pt of field visible, Close empty hit. After:
900-wide field 142 pt (x576–718), Close x722–746; 1024-wide field
170 pt (x672–842), Close x846–870; all these controls lie in their
actual hit rectangles, on the row y86–110 below Compile. Pointer Close
succeeded 12/12; original R0 harness still did not type or test Escape
because its root-ID memory focus cross-check is conservative. The
separate strict tests above verify actual Craft focus and input.

Related `pdf::` module: 15 passed (3 GPU-required ignored; one Find
test overlaps the four-test filter). Existing accepted-generation
selection/annotation regression: 1 passed. Total 20 executions,
19 distinct passing tests; UI discovered 458. Workspace all-target
Clippy `--locked --offline -j1 -- -D warnings` passed. Exact log SHA-256
(focused / PDF module / generation / Clippy):
- `6457e8a906da8e2bf3a99d64cf367ee0c72f5af058b948543d9925bceaa3babd`
- `8ef474c8ba2177e65b4fbbdf08d7679bf1c2c776b9d5f864ebaa37a5b87c1298`
- `754a5cdc220a676c5a92886583cff463a7c8b34156fe0963d83babc89edc717c`
- `30d24efd81353358fa6f88963027870a4e4f23effdf0a2b3d5d57838cb7dd115`

Raw logs stay private. Full gate/CI, final exact merged-parent run,
independent final review and matched visual evidence remain separate.
No raster, golden, performance or native acceptance claim; historical
R0 observations and manifest above are unaltered.
