# Word Count: strict modal measurement (R1)

[Tiếng Việt](WORD-COUNT-R1.vi.md) · [Evidence and hashes](WORD-COUNT-R1.manifest.json) · [Historical M2 baseline](M2-ROUTE-QA.en.md)

**Change.** Craft may measure the same dialog body at multiple widths in one egui pass. The Word Count grid used the same measurement IDs for different cell rectangles. Strict/debug mode tried to draw an ID-clash warning and could not draw its fire glyph. Only the Word Count measuring copy now receives a fresh ordinal per sweep. The ordinal restarts for each dialog show; the real grid, other dialogs, fonts, ID diagnostics, stats and data paths are unchanged.

**Before/after.** On the same hard-failing test, pre-fix `3985579`: all four children failed (Cargo exit 101). With `2c6cc05`: all four passed; each opens, dismisses with Escape and reopens through the same route. The original M2 failure manifest is historical and unchanged.

| Window (100%) | Language/theme | Route |
|---|---|---|
| 900×600 | EN/light | Gated JSON `document.stats` |
| 900×600 | VI/dark | File menu, focused Enter |
| 1366×768 | EN/dark | Selected palette item, Enter |
| 1366×768 | VI/light | File menu, pointer |

The private copy of the sample independently expects **64 words, 3 headings, 0 inline and 0 display math, 626 characters (LF checkout), 556 non-space characters, 19 non-empty lines**. All 56 row pairs had the correct localized labels and right-hand values, with unclipped, unelided text paint. Real cell IDs were stable on reopen. The modal blocked Find, Palette and Project Search on every open; Escape dismissed it. Across 744 audited steps no platform output commands were emitted. Project bytes, live buffers/revision/dirty, accepted PDF and private recovery/history/settings stayed unchanged.

**Reproduce in the isolated offline test environment.** The first entry now owns the four strict Word Count probes (fresh process, context and fixture each); the second runs the remaining original M2 matrix. Neither catches the Word Count diagnostic as a pass.

```sh
cargo test --locked --offline --workspace -j1 m2_word_count_routes_isolated -- --nocapture
cargo test --locked --offline --workspace -j1 m2_route_verification_isolated
```

The unchanged UI policy checks, formatting, translations, related M2/dialog/Settings/engine tests and strict workspace all-target Clippy passed. No native window, real project, compile action, picker, keychain, network or GPU raster was used. These checks do not establish a native/release crash, native accessibility, or platform acceptance.
