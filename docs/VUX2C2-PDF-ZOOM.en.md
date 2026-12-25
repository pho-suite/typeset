# VUX-2c2 — PDF zoom popup (small R1 refinement)

**Status:** focused checks and matched before/after captures passed; integrated gate, independent review, CI and native acceptance remain separate. Read this separately from the historical [VUX-0b3 baseline](VUX0B3-PDF-TOOLBAR.en.md). Its recorded 28 controls / 36 PNGs, source commit and manifest are unchanged.

## Why and scope

The baseline's fully hit-testable zoom rows were 586.0 logical points (585.625 at 125%); 0/28 controls and 0/16 popup captures returned focus to the opener after Escape. The existing palette, rounded separated panes, title/caption, Compile/Stop/log/export, PDF Find row (PR70), direct and overflow actions remain unchanged.

- The zoom popup alone specifies a modest initial width. Measure its actual localized EN/VI menu labels and shortcut galleys, allow the mark column, right padding and a gap, keep a 248-point row minimum and reserve the existing scrollbar. Keep the anchor, vertical height/scroll behavior, row order, field, 25–400% parsing, fit/navigation/presets, Copy and Annotate routes and enablement.
- When its exact popup is open and no modal or palette owns Escape, handle the existing raw/window/routed Escape, close only that popup and request focus on its existing opener. Suppress the separate PDF Find strip's same-pass Escape; the next press retains the existing Find behavior. Outside clicks and choosing an action do not request focus on the opener.
- No changes to generic menus, engine, paths, source/recovery, build trust, worker/generation/freshness logic, PDF export checks, annotations or permissions. The baseline's cancelled previous-preview Export enablement/guard mismatch remains separately scoped.

## Results on the PR71 base

The [evidence manifest](VUX2C2-PDF-ZOOM.manifest.json) identifies the exact before (`bb8eca6`) and after (`3203db0`) trees, logs and per-case records. Both use main `ed282eb`, the same fixture bytes, locale/theme/scale/viewport plan and Vulkan software renderer. The historical VUX-0b3 manifest is unchanged, not substituted as the matched before.

| What was exercised | Result |
|---|---|
| 28 controls: 24 compact and 4 wide | True opener focus after Escape 28/28 after, 0/28 before. All existing Copy/Annotate routes, 400% pointer scroll/activation, checked Cancel/Retry, old selection rejection and source/disk guards passed. |
| 4 compact typed zoom cases (EN/VI, light/dark, 900×600 at 150%) | Real entry of 125% and 87,5%; 401% rejected, unsent 150% discarded. Escape from field and row restores live Craft/AT opener focus, immediate Enter reopens. Find query survives the first Escape; separate Escape closes Find. Outside click dismisses without restoring zoom focus. |
| 36 matched pairs, 7 PDF states | Real row width 585.625–586 → 249.625–250 logical points; outer Area 264 after. All 16 popup pictures changed, with 16/16 Escape focus after vs 0/16 before. Visible enabled rows retained painted labels and shortcut separation. |
| Remaining 20 images | 16 byte-for-byte equal PNGs; four pending-preview pairs changed only the 100% opener focus outline (physical bbox x807–871, y58–77), as this fixture explicitly presses Escape after checking disabled Annotate. No pane restyling. |
| Other checks | PR70 compact Find navigation/retired-target regressions and strict workspace all-target Clippy passed on both trees. Ordinary UI snapshot filter: 11/11 (8 render comparisons, 3 workspace state tests), required renderer, zero regenerated goldens. |

Visually compared all 36 pairs: the compact popup stays with the PDF toolbar rather than covering the Code pane; the prior preview, button order, page and separated rounded panes stay put. Toolbar geometry and PDF generation/key, selection, enablement and fixture invariants match in the two records for every case.

To reproduce, use the private fixture and fixed Vulkan recipe in [VUX-0b3](VUX0B3-PDF-TOOLBAR.en.md) separately on each tree. Run `vux0b3_pdf_toolbar_geometry_and_controls`, `vux2c2_zoom_field_cancel_and_find_ownership` (after only), `vux2c_pdf_find`, and the explicit ignored `vux0b3_pdf_toolbar_pictures` in a **new** private directory. Use `REQUIRE_SNAPSHOTS=1`, leave `UPDATE_SNAPSHOTS` unset, and compare each case ID, not the clock-dependent elapsed field. These are synthetic, offscreen results, not native keyboard/AT/DPI/compositor QA, real compiler activity or multipage performance.
