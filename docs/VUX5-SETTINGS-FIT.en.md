# VUX-5 Settings — R1 compact fit

[Tiếng Việt](VUX5-SETTINGS-FIT.vi.md) · [Measured R0](VUX5-SETTINGS-R0.en.md) · [Historical R0 manifest](VUX5-SETTINGS-R0.manifest.json) · [R1 evidence manifest](VUX5-SETTINGS-FIT.manifest.json)

**25 December 2026 — actual focused, matched geometry and raster evidence complete; integrated gate/CI pending.** Audited R0 parent `fd4ee2d602736083d8bc617d22148da46beea2fb` (actual before harness `77679003874012f9a1307b68119d43576dff97bd`); exact tested R1 `05ceade60750c8072b533a6f829f006a1c2b7948`, tree `7e8e4943dcce64528e08d8bca4de48af835a2f2f`. Historical R0 had 168 clipped right-column control rectangles and 72 clipped Save rectangles at 900×600; in six VI Compiler cases all three switches and Save had zero visible intersection. The R0 document, test evidence and manifest are unchanged.

## Change

Only Settings' existing Dialog overlay ContentCapped width share changes from default 0.8 to a local 0.9 (810pt maximum at 900pt). Height share stays 0.9; natural content fit, style, padding, columns, handlers and all other dialogs keep their existing configuration. This removes clipping without forcing new wrapping/elision or changing the workspace pane layout, theme, engine, preferences, source, keychain or persistence. At 900×600 the actual dialog fits to 737pt in 66/72 normal page observations and 806.625pt in six VI Compiler observations, matching the existing natural wider behavior, instead of the prior 720pt cap.

## Actual checks

| Check | Result |
|---|---|
| Strict interaction geometry | **168/168** six-tab observations across 28 EN/VI light/dark 900×600/1024×768 @100/125/150%, plus 1920×1080 @100%. Every one of 476 page controls, 336 footer and 1008 nav widget rectangles has full interaction geometry under the existing 0.5pt rounding tolerance, compared with R0's 168 clipped controls +72 clipped Save rectangles. All 18 previously entirely inaccessible switches and six entirely invisible Save rectangles in compact VI Compiler now have full geometry; Save is observed, never activated. |
| Actual paint | **0** observed clipped text galleys for required modal content, controls, nav and footer. 60 formerly clipped Save galleys, six VI Compiler values and twelve Reference sentences now fit. Strict assertions identify real switch track/thumb Rect paint, trailing three-point selector Path and field/footer faces separately from AT/widget bounds: 840 face, 336 track, 456 thumb and 168 arrow shapes in the normal matrix, all inside their actual clips. The 16 variant observations add 48 face, 48 track, 50 thumb and eight arrow shapes also inside clip. Existing intentional VI Reference nav caption elision remains, full AT name and widget intact; no new elision. |
| Variant semantics | **16/16** missing-dictionary, unavailable-AI, Typst and pdfLaTeX variants: disabled/enabled semantics intact, all 32 variant page controls and 32 footer rectangles fully fit (including the 16 formerly clipped variant Save bounds). The unrelated Typst background status label is never counted as modal paint. |
| Real draft routes | **8/8** flows. Logged **112/112 physical control clicks with full geometry and actual hover/activation**, zero partial pointer clicks and zero no-hit AT recovery (R0: 68 full, 42 partial, 2 no-pointer recoveries). Both formerly inaccessible compact VI Stop-on-error interactions now use full physical clicks. The 88 AT/keyboard/focus and popup routes, actual draft values, two initial Cancel/two actual Close-child/four first-Escape dismissals, synthetic reopen and actual post-reopen Cancel all pass. No Save activation. Live preferences, source/revision/dirty, private recovery/settings registry trees and accepted PDF/build state remain unchanged. |
| Focused/old checks | Strict isolated normal wrapper **1 passed / 0 failed / 1 ignored** (the invoked exact internal child), 27.65 s. Existing R0 observation wrapper rerun 168/16/8 PASS, 27.28 s; three old safe regressions (layout roundtrip, synthetic key-status merge, VUX1 button faces) PASS and strict workspace all-target Clippy PASS, 23.64 s (UI inventory 499). Two normal wrappers intentionally retain observation and strict roles; the new strict wrapper adds one normal test and one internal ignored child. |

Same synthetic setup as R0: actual app Settings host, LineEditor/PDF/private LaTeX or Typst fixtures and explicit fictional Preferences/AI status only. The exact child owns a fresh private PID-scoped test library, no real home, provider keys or session DBus. **No live Settings entry** (it can read real env/keychain even from non-AI tab), Save, key Remember/Forget, Send, local-reference open/picker, real compiler, real user data/network or settings persistence. Compare and verify after every applicable activity; no weakened path. The 28 actual AI wheel attempts again have zero model displacement; no scroll-to-tail claim.

## Matched comparison

- **96/96 wider observations (1024/wide) exactly equal**, including retained AT/egui/Craft focus, AT/widget rects, paint, actual clip, ownership, disabled/selected state, footer, nav, and after-wheel measurements. Normalize only transient `node`/`id` and new R1-only `control_ink` fields; no focus or geometry exclusion. Both before/after canonical sorted JSON SHA256 `eb0bbc4530f7053cf5698ec6c56dc0140af025e3e3bf23471fba4f82f181d17c`.
- **40/40 actual WGPU/Vulkan lavapipe matched captures**, 14.65 s. Exact same plan IDs/logical/physical sizes and all seven fixture files byte-identical. Both wide AI images are byte- and RGB-pixel-identical. All 38 compact images change as expected (4.81–13.66% of whole-frame RGB pixels); changed pixel bboxes remain within the before/after modal union plus the existing ≤16pt shadow margin. Visual review of all 40 confirms the previously cut select chevrons, switches, Save and Reference description now fit in light/dark EN/VI, including disabled and scaled variants. No change to the purple/light-dark palette, underlying workspace or rounded separated panes; no golden updates.
- The paired manifest records both images and both geometry hashes, actual dimensions/pixel counts/diff bounds, fixture hashes, raw log hashes and the exact tested source patch. Raw synthetic PNG/JSON remain in private ignored target directories, not checked in.

Reproduce in the approved isolated offline environment (private HOME/XDG/TMPDIR, no real provider variables or DBus, one job, lavapipe for raster):

    REQUIRE_SNAPSHOTS=1 cargo test --workspace --lib --locked --offline -j1 vux5_settings_fit_r1_actual_controls_isolated -- --test-threads=1 --nocapture
    mkdir -p target
    export VUX5_SETTINGS_PICTURES="$(mktemp -d "$PWD/target/vux5-settings-XXXXXX")"
    chmod 700 "$VUX5_SETTINGS_PICTURES"
    REQUIRE_SNAPSHOTS=1 cargo test --workspace --lib --locked --offline -j1 vux5_settings_r0_pictures -- --ignored --test-threads=1 --nocapture

Do not set UPDATE_SNAPSHOTS. The same raster entry supplies paired IDs on the tested before/after sources. No actual Save/key/provider/reference behavior, native WM/IME/AT, three-OS or integrated gate/CI acceptance is claimed.
