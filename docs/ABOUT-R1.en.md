# About: strict modal measurement (R1)

[Tiếng Việt](ABOUT-R1.vi.md) · [Evidence manifest](ABOUT-R1.manifest.json) · [Word Count R1](WORD-COUNT-R1.en.md)

The original independent audit on main `5a5575b` (`c149f36`, test only) reproduced a strict/debug synthetic ID clash with About, without a Layout popup. A repeated Craft measuring sweep reused the identity of a native egui label at a different rectangle; egui's diagnostic drawing then failed on a missing fire glyph (U+1F525). Backtraces confirm `Context::check_for_id_clash → AppDialog::body → push_id("measuring") → Craft measurement`. This is not evidence that a release or native application crashes.

R1 extends the existing Word Count measuring-copy ordinal only to About. It remains local to each dialog show. The Word Count salt and all real-body identities, content, theme, fonts and diagnostic policy are unchanged; other dialogs still use the prior path.

## Actual RED / GREEN

Sixteen isolated contexts at 900×600 and 1366×768 @100%, both EN/VI and light/dark, each actual Help pointer and focused Enter route. The expanded test pins all six localized descriptive lines, both wordmark text labels, title and real text paint; it also observes the wordmark image's accessible identity and bounds. No direct app command or synthetic dialog injection substitutes for a menu action.

| Window | Locale | Before (either theme/route) | After |
|---|---|---:|---:|
| 900×600 | EN | 0/4 | 4/4 |
| 900×600 | VI | 4/4 | 4/4 |
| 1366×768 | EN | 4/4 | 4/4 |
| 1366×768 | VI | 4/4 | 4/4 |

On the exact expanded RED test (`171c8be`), all four failed children were the expected strict diagnostic; 12 other children completed two open/dismiss cycles. The original audit is preserved separately. With `e36fb63`, all 16 passed and all 32 open/dismiss cycles completed, including 256 body-label and 32 title paint checks. Ten actual accessible identities (modal, logo, eight body labels) remained stable on reopen across every profile. Of the 24 originally successful opens, all 24 have exactly identical modal/image/body bounds, title, content and real IDs before and after. The image evidence is semantic geometry, not raster comparison.

The modal blocked all 96 safe Find/Palette/Project Search chords, and Escape closed it. Across 2,992 completed audited steps no platform output commands appeared. Private project files, in-memory buffers/revisions/dirty state, accepted PDF, recovery/history/registry/preferences remained unchanged. The failed RED contexts were never re-entered after unwinding and their private data also remained unchanged.

## Reproduction

In the isolated offline environment:

    cargo test --locked --offline --workspace -j1 about_audit_routes_isolated -- --nocapture

The test requires all 16 children to succeed. A panic is propagated, not counted as a pass. Related Word Count, Escape, Layout VUX6 shell and Settings tests passed, alongside the unchanged UI policy/i18n/format checks and strict workspace all-target Clippy. No real project, compiler, picker, keychain, native launch, network or GPU raster was used; native/release/three-OS acceptance remains separate.
