# M1b — Command palette opening click (R1)

[Tiếng Việt](M1B-PALETTE-OPEN.vi.md) ·
[Root-menu baseline](VUX0B-ROOT-MENU.en.md) · [M0 route ledger](OVERLEAF-MENU-LEDGER.en.md)

The historical VUX-0b2b baseline observed View → Command palette via an
actual pointer click did not leave the palette open in 32/32 cases;
separate actual AccessKit activation and Escape passed 32/32. The
menu handler opens the palette earlier in the same frame than the
palette's own outside-click dismissal. Those historical results and
manifest remain unchanged.

**R1 scope:** the first actual display of a newly opened palette records
the egui cumulative frame number. Suppress only outside-pointer-click
dismissal during that opening frame, including any repeated layout
passes; the next frame has the original outside-click behavior.
Opening again resets the marker. The first focus test also detected that
an Area sizing pass could consume the one-shot field focus request before
there was a live focus stop. Keep that request until the first non-sizing
pass, consume it once there, and leave later focus moves alone. Escape,
chosen row handling, focus restoration, the keyboard shortcut, command
catalog and enabled predicates are otherwise unchanged. No menu regrouping,
new route/command ID, source action, persistence, dependency, permission
or network change.

## Actual local results (25 December 2026)

Exact tested source `50b9e501e31b04aa2275ec4e4df9a4a529ae6ae4`,
tree `e3977341ccd6865a25a546b9c5397527e8481499`, on main
`796d441` (PR72 root-menu baseline). The first run on `00f0af3` compiled
but failed at the actual palette field focus assertion; the sizing-pass
correction above was made before the passing run. The old baseline
manifest and its measured failure are unchanged.

| Test | Actual result |
|---|---|
| Existing six-root matrix | 32/32 parameter cases, 192 real menu inventories; 32/32 View pointer openings leave the named enabled field focused and close on Escape, 32/32 separate AT activations and Escape. File tail hover and New root file/Cancel each remain 32/32. Two Rust tests pass, one explicit raster test ignored, 463 UI filtered, 24.46 s. |
| Focused compact/wide matrix | Four cases (900×600 @125% EN light, @150% VI dark; 1920×1080 @100% EN dark/VI light); actual pointer opens, ordinary `Text` event yields `palette-focus-probe` in the AccessKit field value, Escape closes; reopen, later physical inert outside click closes; Ctrl/⌘ K reopens and Escape restores the saved root focus; separate AT activation. One Rust test passes, 465 UI filtered, 1.70 s. |
| Strict all-target workspace Clippy | Pass (`--locked --offline -j1 -- -D warnings`, 11.32 s). Inventory engine 372, project 37, UI 466 (discovered counts, not full-run counts). |

The focused harness asserts the real named, enabled AccessKit field and
its focus after each opener; functional typing verifies text reached the
palette rather than the source, not just nominal focus metadata. The
later outside point is checked outside the actual palette and all live
interactive rects; the saved egui root focus is checked after shortcut
Escape. The synthetic file set/bytes, open source text/dirty/revision,
accepted Unverified PDF identity/generation, locale/theme and build
trust remain unchanged. No Enter, Compile, picker, command selection,
real project, GPU capture or golden update.

Private run log SHA-256 (exact source above):

- Initial focus failure (`00f0af3`): `cc46701e4ffd816a8e050ead0c56d94e11bd1dd44155fddff4751c6f65fade30`.
- Focused pass: `2ef840daef5c29aadcd0d1a81b714a4a29c88bee4dc66e348ef19352cfdce548`.
- Root matrix: `ea549857c060156a96fbd6950f7921d695b96833c167035dd6754daff943a69c`.
- Clippy: `2c475ea7807585006131f757350053494386b7d9dea656225544f479fc89da52`.
- Inventory: `ae84d7e2f50c09dc21b4f3806e1bd3617cd4bc85cd84e17963fe451c3248e3cb`.

These are headless local results. Full exact gate, CI and native
window-manager/IME/AT acceptance are separate.
