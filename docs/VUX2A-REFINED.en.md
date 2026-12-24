# VUX-2a refined — keep rounded, separated workspace panes

[Tiếng Việt](VUX2A-REFINED.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[VUX-0b1 matched baseline](VUX0B-EDITOR.en.md) · [Evidence manifest](VUX2A-REFINED.manifest.json)

**24 December 2026, R1 isolated candidate, focused and matched visual verification complete; full gate/merge/native QA pending.**
Initial base main `a1a5123b74ab28926dc8b5f636ac3bec0a587e65` (PR64), focused source `8941f4783b4dd8a079dff890ed08417d810c8ae1`. Integrated base `be68925b07f63a3509a45c464208d2134acbc54a` (merged M1a-1 PR65), exact tested source `9cd0a52062324998d6277276699f0e786a4078d2`; range-diff identical patch.
After reviewing the previous synthetic before/after direction, the owner
clarified at 21:47–21:48 local time: small refinements are fine; keep the
rounded, visually separate panes. The previous square/flat workspace
candidate was not delivered; no runtime changes or golden images from it
are part of this revised candidate. The merged PR63 Typeset-logo violet/
lavender palette and original rounded workspace remain the design basis.

## Intentionally small scope

- Existing rail/sidebar, editor and PDF pane corner treatment (`PANE` = 6pt),
  fills and separation remain unchanged. The rail retains its distinct
  blend, original 8pt top/bottom insets and 36pt targets. No new rail/sidebar
  seam or tab track; no new neutral/color role. Maintain 4pt inter-pane
  gaps, existing default/min/max and per-project width/resize/collapse,
  PDF body inset, caption and native fallback.
- Existing tab/editor/PDF/file header lines already meet vertically. Extend
  just the two existing one-point sidebar separator paints (header and
  tree/outline) through their current 8pt horizontal padding. This is
  a subtle clean line, not an additional boundary or geometry change;
  the allocated rect, row height, existing token, hit areas and widget IDs
  are unchanged. Keep the existing spacing, typography, tab fill, active
  markers, file actions, scroll regions and source/build/trust behaviors.
- Production delta limited to `shell.rs` two rule call sites and shared
  local `theme.rs` helper; `editor.rs`, `pdf_pane.rs`, titlebar, handlers,
  preference/storage code, dependencies, gate and snapshot tolerance are
  untouched. VUX-2b action density/overflow and further phases are separate.

## Acceptance on the exact revised candidate

`crates/ui-egui/src/vux2a_refined_qa.rs` tests the real app on private
synthetic source/config/PDF, with production-default LineEditor and a real
accepted current texture. These tests retain the earlier interaction cases
but explicitly verify the **original** corner radii, separate fills and target
positions instead of a flat surface. Existing VUX-0a and VUX-0b1 harnesses
and golden PNGs from merged main remain byte-identical; no regeneration was required.

1. 32-case actual paint/AccessKit geometry matrix: EN/VI, light/dark,
   900×600/1024×768 logical at 100/125/150%, 1366×768/1920×1080 at 100%.
   Check original joined rail/sidebar corner treatment, distinct fills,
   6pt editor/PDF corners including true PDF toolbar top corners, exact
   8pt first-rail inset, lower Settings/Help, named selected rail/file
   tab and non-overlapping targets, 4pt gaps, no new vertical rail seam
   or duplicate resize-edge boundary, existing header rules within 2pt
   with full sidebar horizontal rule paint. Verify project bytes,
   clean buffer/revision, Unverified PDF, no build trust or autosave.
2. EN Light and VI Dark real-pointer left/right splitters, constrained
   width then restore without replacing preferred widths, actual accessible
   hide/reopen and rounded standalone rail, tree/outline disclosure, file
   open, file and More popups, Code↔Visual with source untouched, dirty
   synthetic tab close with actual Cancel retaining the buffer and unchanged
   project disk bytes. Existing lifecycle/navigation semantics retained.
3. Rerun unmodified VUX-0a 24 and VUX-0b1 120 compact parameter cases;
   existing rail/split/dirty/titlebar/PDF fit guards; capture 48 new matched
   VUX-0b1 states using the same private synthetic fixture/recipe. Compare
   against PR64 baseline, including selected geometry (no intended move),
   same source/state hashes and rounded outlines, both themes/locales and
   DPR. Check no lost/clipped controls or unsupported claims about the
   PDF marker/texture or transparent headless gutter. Review new ordinary
   snapshots with updates unset; only explicitly reviewed intentional
   changes, if required, may be regenerated. Do not replace a passing
   golden merely to make a small paint difference byte-identical.

## Actual focused and matched results

| Check | Result |
|---|---|
| Initial focused on PR64 | **24/24** Rust tests (32 geometry cases, two EN Light/VI Dark interaction cases, VUX-0a 24 compact cases, 21 further existing guards); strict workspace all-target Clippy passed |
| Integrated on PR65 | **8/8** Rust tests (32/32 geometry + 2/2 interaction + 24/24 VUX-0a + 120/120 VUX-0b1 parameter cases and 4/4 M1a tests), 62.85 s; engine 372, project 37, UI 451 discovered; strict workspace all-target Clippy passed |
| Unchanged VUX-0b1 matched raster | **1/1** explicitly run ignored Rust test, **48/48** PNGs in 29.23 s, same five synthetic input files and plan byte-for-byte |
| Ordinary snapshots, updates unset | **22/22** (11 engine + 11 UI including eight actual image comparisons), `REQUIRE_SNAPSHOTS=1`, no `.new` output, six golden hashes byte-identical to PR64/PR65. No regeneration. |

An initial integrated compile was interrupted before tests during local RAM
pressure. The same offline one-job graph retried at lower CPU priority and
passed; no code/profile/flag change. Logs and exact 48 before/after hashes
are in the [manifest](VUX2A-REFINED.manifest.json). The 48 captures use the
[same VUX-0b1 recipe and renderer](VUX0B-EDITOR.en.md) (Vulkan/lavapipe,
private synthetic fixture and recovery). No real user project, native
desktop, compiler or network involved.

All 48 paired frames reviewed across 12 contact sheets and enlarged rule
examples: original 6pt corners, separate fills, 4pt gaps, rail, tabs and
captured controls retained. **All selected AccessKit geometry and state
records are exactly equal** before/after except elapsed time. All 16
collapsed-file/Focus PNGs are byte-identical. In the other 32 every pixel
with channel delta >2 lies in the two 8pt end intervals of each of the two
existing horizontal rules: exactly 32 at 1×, and 120/96 at 125%/150% with
antialiasing. Compact Code/split at 1× changes x60–67 and x244–251 at
y84/y345; wide changes x60–67 and x324–331 at y84/y609. Global maximum
channel delta 39; **zero** pixels >40 (unchanged threshold) across all
48. No intended geometry move or observed new clipping/overlap; deliberately
small change, not a pane redesign.

PDF-only 900 still shows the marker at ~170%; 1920 at 400% still has marker
offscreen as in PR64. Texture accepted/Unverified does not prove correct
fit/anchor/content, and transparent headless gutter is not native chrome.
Timing is fixture-to-PNG, not interactive latency. Full security gate,
merge and native WM/DPI/IME/AT remain open. No rejected square-candidate
raw artifact or golden reused.
