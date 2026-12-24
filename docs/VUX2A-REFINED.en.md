# VUX-2a refined — keep rounded, separated workspace panes

[Tiếng Việt](VUX2A-REFINED.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[VUX-0b1 matched baseline](VUX0B-EDITOR.en.md)

**24 December 2026, R1 isolated candidate, not yet tested or merged.**
Base main `a1a5123b74ab28926dc8b5f636ac3bec0a587e65` (merged PR64).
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
and golden PNGs from merged main remain byte-identical until actual review.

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

No compile, GPU capture, golden update or full gate has been performed on
this revised candidate yet. Record actual results and hashes separately
before merge; native WM/DPI/IME/AT acceptance is still open.
