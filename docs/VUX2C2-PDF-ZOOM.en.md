# VUX-2c2 — PDF zoom popup (small R1 refinement)

**Status:** isolated candidate; actual tests and matched captures pending. Read this separately from the historical [VUX-0b3 baseline](VUX0B3-PDF-TOOLBAR.en.md). Its recorded 28 controls / 36 PNGs, source commit and manifest are unchanged.

## Why and scope

The baseline's fully hit-testable zoom rows were 586.0 logical points (585.625 at 125%); 0/28 controls and 0/16 popup captures returned focus to the opener after Escape. The existing palette, rounded separated panes, title/caption, Compile/Stop/log/export, PDF Find row (PR70), direct and overflow actions remain unchanged.

- The zoom popup alone specifies a modest initial width. Measure its actual localized EN/VI menu labels and shortcut galleys, allow the mark column, right padding and a gap, keep a 248-point row minimum and reserve the existing scrollbar. Keep the anchor, vertical height/scroll behavior, row order, field, 25–400% parsing, fit/navigation/presets, Copy and Annotate routes and enablement.
- When its exact popup is open and no modal or palette owns Escape, handle the existing raw/window/routed Escape, close only that popup and request focus on its existing opener. Suppress the separate PDF Find strip's same-pass Escape; the next press retains the existing Find behavior. Outside clicks and choosing an action do not request focus on the opener.
- No changes to generic menus, engine, paths, source/recovery, build trust, worker/generation/freshness logic, PDF export checks, annotations or permissions. The baseline's cancelled previous-preview Export enablement/guard mismatch remains separately scoped.

## Acceptance to run

1. Repeat the original 28 controls, requiring true focus return on Escape and a bounded real popup Area (248–310 logical points), fully hit-testable rows (232–290 points), unelided painted row labels and nonoverlapping shortcut paint; keep actual pointer-wheel reveal and pointer activation of 400%, Copy/Annotate and old/new checked load, Cancel/Retry/stale-selection and source/disk invariants.
2. Add focused compact 900×600 at 150% EN/VI, Light/Dark: actual field focus + text entry, existing valid 125% and 87,5%, invalid 401%, unsubmitted 150% cancelled without changing scale, Escape from popup field and row returning focus without closing the open PDF Find query, second Escape closing Find, outside pointer dismissal without zoom focus return. Check generation/key and all fixture/source guards.
3. Repeat the same 36-case synthetic capture plan in a fresh private directory, require Escape focus on the 16 popup captures; record measured width/geometry/hashes, visually compare labels, density, clipping, toolbar, old preview and unchanged pane shapes. Ordinary existing snapshots without regeneration; no new golden changes unless separately inspected/approved. Keep the original R0 manifest as evidence of the prior state.

This candidate is not evidence of any passing run. It does not claim native keyboard/AT/DPI/compositor QA, compiler activity, multi-page performance, or resolution of unrelated Escape consumers.
