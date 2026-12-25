# VUX-6 — supplemental final synthetic UI baseline (R0)

[Tiếng Việt](VUX6-FINAL-SYNTHETIC.vi.md) · [Evidence manifest](VUX6-FINAL-SYNTHETIC.manifest.json) · [Historical VUX-0a](VUX0A-BASELINE.en.md) · [UI roadmap](OVERLEAF-UX-ROADMAP.en.md)

**Status:** focused tests, selected prior regressions, strict workspace all-target Clippy, 48 private rendered plates and visual comparison passed. Base main `16259d346902caeb4318ee161c2f93937a291840` (PR91), exact tested source `f51df9ab42ca1ce6207f02e3f1cce48b54dcd812`. Integrated final review, full security gate and CI remain separate. R0 adds tests/evidence only; no product behavior, dependency, golden, gate or historical evidence changes. Preserve logo violet/lavender, rounded separated panes, Code/Visual and existing actions/guards. M2 owns comprehensive six-menu route/shortcut verification; VUX6 supplements the actual top Layout and More surfaces.

## Actual checks

| Check | Result |
|---|---|
| Workspace | **36/36** EN/VI light/dark, logical 900×600, 1024×768, 1366×768 × 100/125/150%. 288 essential mapped targets fully hit; 120/120 expected painted text metrics full target/clip (compact Layout is a named icon). Actual 6pt rounded shapes, separated fills and 4pt split gaps, complete headers within 2pt alignment; no-op Code↔Visual, hide/reopen file panel, Focus/Escape and restored pane preferences. |
| More and Layout | **36/36 each** exact trigger-owned Area and actual focused marker before Escape; all Areas fit. More: 468/468 owned controls fully hit, menu-row text 156/156 fully within target/clip; Layout: 324/324 controls fully hit, 324/324 row text fully within target/clip. Both close 36/36; More returns live opener focus 36/36, Layout **0/36**. |
| Style states | **12/12** at 1366 across locale/theme/DPR: actual selected Code fill/ink rest, hover, held pointer, real focus ring; enabled contrast minima **7.105 / 8.983 / 6.715:1**. Existing text/focus/edge/layer thresholds unchanged. Empty Raw Copy disabled in AT, actual muted ink and clip, minimum resolved contrast 4.527:1; real pointer/AT attempts produce zero local output commands. No host clipboard, compiler or fake populated runtime log/Stop. |
| Preservation | All 36 shell +12 multipage cases keep source/config/PDF bytes, file set, clean buffer, revision, caret/selection, accepted preview key/generation/freshness. Fixture-private UI preferences only, ordinary empty cooperating recovery lock, no drafts/pending recovery/build worker. All 48 raster cases also retain these proofs/caret; actual reading texture checked in 44 visible-PDF plates, not probed for four Focus-hidden PDF plates. |

### Real mixed-size PDF reading (12/12)

Test-only deterministic four-page generator, independently verified extracted marker glyphs and distinct nonblank mixed MediaBoxes (360×940, 420×1240, 510×1060, 380×1120 PDF points), with visible reading/end text. No compiler, external font or user PDF. Real checked worker accepts page 1; actual Fit width selection is idempotent because already default. Navigate page 2 via direct Next (six EN) or zoom overflow (six VI); natural wheel moves non-centred reading point. Resize to 900/1024 and back to 1366, real splitter pointer drag (72 logical points all 12), new wheel and explicit page intent followed by resize preserve accepted reading texture/page/anchor without private setters. Later explicit Next and Previous each use overflow 12/12. Existing strict anchor regression and <4 PDF-point y tolerance unchanged; actual observations all meet it:

| Anchor transition | Same page and within tolerance | Max y delta |
|---|---:|---:|
| Narrow | 12/12 | 1.082 pt |
| Restore wide | 12/12 | 0.852 pt |
| Real splitter drag | 12/12 | 1.108 pt |
| New wheel intent, resize | 12/12 | 1.501 pt |
| New page intent, resize | 12/12 | 0.877 pt |

All four 150% wide/compact raster pairs differ by 0.609 PDF points vertically; visible `READINGMARK2` remains. This is not real compiler, PDF replacement, stale Export, annotate/save or native drag testing.

## R0 findings, not changed here

- **Top Layout Escape focus loss:** actual live menu-marker focus 36/36, exact popup closes 36/36, but all three opener focus flags (AT, egui, Craft) remain false in **36/36**. More returns focus all 36. A separate genuinely measured focus-handoff issue, not reclassified as pass.
- **Density observation:** Layout Area is precisely 600×324 logical pt in all 36 (two-thirds of 900 width; e.g. x180–780 at 900 VI Dark), despite all nine row labels/controls fully visible and hit-testable. More width 230–294, height 42–360. Possible separate polish, not a clipping/data-loss blocker. No width change here.
- The current real splitter has literal AT name `Resize panel` in VI as well as EN. Localization observation only.

## Private raster evidence

48 plates: 20 Code/split (1366 all DPR, 900@150%, 1024@125%), four each More@900/150%, Layout@1024/125%, Visual/split@1024/125%, Focus Code@900/150%, file panel hidden@1366/150%, and mixed-page before 1366/150% and compact 900/150%. Each selected group has every locale/theme. Pinned renderer rounds 1366×1.25 to **1708×960 physical**; new VUX6 metadata checks actual rounding without rewriting earlier helpers.

Exact software Vulkan/lavapipe recipe: old ICD JSON hash, Mesa driver package, kernel, pinned egui, font/source bytes and Cargo lock validated; both driver variables, `LP_NUM_THREADS=2`, no desktop display, private cache. **12** historical same-state Code/split pairs (1366@100%, 900@150%, 1024@125%) validated against original PNG SHA and identical one-page fixture; broad cumulative changes across merged palette/chrome/toolbar work, not an isolated VUX6 production delta. Decoded pixel changes per pair 276,851–1,027,059 (26.39–83.58%); exact geometry deltas, bounds and hashes in manifest. **36 current-only**, no invented before images. Reviewed all 48 prior-source plates in six contact sheets, all 12 comparisons in three sheets, full-size wide high-DPI VI Dark, More VI Dark, Layout VI Light, Visual EN and EN multipage wide/compact. The final 48 were rerendered and verified byte-identical to those reviewed plates; two new contact sheets spot-reviewed (Layout/Visual and multipage). Retained violet hierarchy, rounded separated panes, selected mode and marker are visible; broad Layout density also visible. No raw PNG/PDF/private source path committed, no golden/tolerance changes.

## Verification and limits

- Workspace focused `vux6_`: **2 passed / 0 failed / 4 ignored** (exact child/raster wrapper), 66.71s (36+12 parameter cases, UI inventory 510). Selected prior ordinary tests **13/13**: VUX1 nine, token layer contrast one, VUX2a geometry and interaction tests (32+2 cases), VUX0a compact test (24 cases). Strict all-target workspace Clippy `-D warnings` passed (3.25s); fmt/i18n/diff passed.
- `vux6_final_synthetic_pictures -- --ignored --test-threads=1 --nocapture`, fresh private ignored 0700 `target/vux6-final-*`, `REQUIRE_SNAPSHOTS=1`, no update flag: wrapper **1/1**, exact child 1/1, 26.14s. Same workspace locked/offline one-job target; masked home/network/user namespace and fresh exact child TMP/HOME/XDG/DBUS/no-execs PATH isolate actual PID-scoped fixture-only `ui.json` writes from unrelated tests.
- Diagnostic attempts retained: compile initially failed on four test-only label lifetimes; first isolated attempt reached final assertions, but rejected normal clean recovery lock; corrected only to require exactly the regular empty lock/no other files/pending draft/checkpoint. Package-only compile briefly stopped before tests on feature divergence, final warmed workspace graph verified. Physical rounding and visible-preview readiness barriers corrected before final raster. No runtime failure rewritten as pass.
- The initial integrated gate correctly rejected a raw Color32 construction in the test-only numerical composite. Final source computes only byte arrays/luminance (same rounding/math) and uses the existing pane radius token/6pt assertion; a closure type annotation was corrected before tests. Unchanged static policy passes. Reran all tests and 48 actual rasters: **36/36 shell, 12/12 multipage, 12/12 actual numerical style records exactly equal** to previous tested source `b74e3c732ee6aaace09a2ffd3dc572fa75694ba6`; **48/48 PNG hashes, decoded RGBA and complete measurement records equal, zero changed pixels**. Prior manifest SHA `4f1b5cabd47a6e9a907b4fb0e1e7e760df07bb55949f5a6b042c35057896c0b1`, prior logs and each raster comparison preserved in the final manifest. No UI paint, threshold, baseline or policy change.
- Synthetic Linux offscreen only, not native IME/AT/window manager/snap/resize/DPI/gutter, performance, install/recovery or Windows/macOS verification. No actual Settings/keychain/provider, user files, compiler/Stop, Export, trust or host clipboard. No production source/dependency/runtime/golden change. Rollback is reverting this test/docs PR; no product-state migration. M2, integrated full gate/CI and native acceptance separate; further polish separately approved.
