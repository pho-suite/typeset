# VUX-4 Search — R0 synthetic baseline

[Tiếng Việt](VUX4-SEARCH-R0.vi.md) · [Evidence manifest](VUX4-SEARCH-R0.manifest.json) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) · [Current status](ROADMAP-STATUS.en.md)

**25 December 2026 — actual focused and raster evidence; integrated gate/CI pending.** Test/evidence only. Audited main `bc7ec55fd465d6fea681c3c4f3425e0be4f24b99` (PR81); exact tested harness `122303d58210b67668268728b11373a5112b42fa`, tree `a2c3d7b480f9780ff81addf2ff44ada225719c66`. No runtime, source persistence, dependency or golden changes.

The actual full workspace uses the production-default LineEditor, real Search, generated private text PDF and a private synthetic project. Dirty main contains `đ K k kk`; another source contains `k`; a third contains 64 bounded long-preview hits. The strict shell originally rejected 🦀 U+1F980 (missing monospace glyph); **only** this new fixture substitutes the supported single-scalar multibyte `đ` prefix, keeping character offsets and Kelvin-sign case/word behavior. Original engine and UI 🦀 regressions remain unchanged and passed. No font/fallback override, actual user project or provider. The configured pane tokens remain radius 6 pt and gap 4 pt, and the captures show the existing violet palette and rounded separated panes.

## Actual results

| Check | Observation |
|---|---|
| Populated geometry | **28/28**: 900×600/1024×768, EN/VI, light/dark, 100/125/150%, plus 1920×1080 @100%. 336 unique AT nodes with widget geometry; 168/168 action control and 84/84 result row full hit bounds; 84 passive status/header label geometries. Actual query/toggle/button/row paint and clip recorded. |
| Real input/navigation | **8/8** complete compact/wide @100% EN/VI × light/dark observation cases. Real native and Craft hover, 190 pointer records/380 press-release observations across focused tests. 8/8 live egui row arrow/Enter/Space/Option-Space flows with no source leakage; actual grouped count 3→5→4, criteria invalidation, no-result and Hide/reopen retention, wheel to tail and actual native primary click. **Pointer focus itself fails as detailed below**, not a passing claim. |
| Disabled state | **2/2** no-project compact EN/VI cases @125%: actual query, both options, Search disabled; four no-project raster states show these controls. |
| Render and checks | 32/32 real WGPU/Vulkan lavapipe captures, 43.51 s. Two new Rust tests passed, 0 failed, 1 explicit ignored raster test (73.40 s ordinary focused run). Existing engine search 3/3, UI search 1/1 passed. Strict workspace all-target Clippy passed (10.52 s); UI test inventory 485. |

All 28 opening-query and all 8 reopening-query observations have live Craft and AT focus. The Craft text part owns pointer hover; the root egui hover alone is false, so both real sensing services and typed query were verified. The 4 VI status text measurements at 125% have unelided glyph bounds protruding less than 1 logical point from their label rectangle but completely inside their actual clip; no visual crop inferred. Separate absent/ambiguous AT, AT-only, actual widget/hit and actual matching text-paint records prevent an unavailable widget or truncated label being called visible.

### Measured findings (not corrected in R0)

- **Pointer selection focus/cursor mismatch:** all **8/8 same-file + 8/8 other-file tail** real primary clicks open the correct file and set the exact stored TextEditState caret (4 and 6489). Live egui focus is nevertheless **None**, and app cursor remains 2, the previous keyboard target, while the stored caret is correct. The compact EN/light negative condition is explicit in the baseline. Keyboard selections and source/disk guards passed. Narrow R1 must synchronize focus/cursor on the existing Search route; no Search algorithm or persistence change.
- **Separate dirty external-change false warning:** the real error toast says a source file changed on disk despite the exact fixture file set and bytes being unchanged. Main was deliberately dirty only in memory. Audited `file.external_status` uses disk text vs current dirty `document.text`, not the original snapshot (`crates/engine/src/lib.rs:3028–3049`), and the UI dirty poll raises the error (`crates/ui-egui/src/editor.rs:377–407`). The toast covers the real last-row pointer center (Middle layer) in **8/8** interaction cases; each expiry was observed naturally before re-acquiring the actual tail hit, without clearing test state. Separate R2 semantics review, not part of the narrow Search focus R1. No engine/storage correction in R0.
- **Long previews:** real physical wheel/End reaches the tail, not a test-injected result. In each of 4 compact long-tail Vulkan captures, 64 result AT rows are retained, 9 have full visible geometry, 10 actual text galleys paint and are elided; last row is focused, with full bounds and truncated preview. Do not infer full preview paint from its full AT label. No real pending Cancel was sampled after input in this small fixture: no Cancel activation, injected running state, or cancellation claim.

## Raster evidence and reproduction

All 32 actual images (20 compact state cases, 4 wide populated, 8 compact populated scaled) reviewed in private contact sheets and full-size exemplars. The 24 dirty idle/no-results/populated captures visibly contain the real false-warning toast at the bottom; long-tail 4 show natural expiry and focused tail, no-project 4 show disabled controls. These are observations, not approved design or a cleaned-up mock. No pane/brand change.

[Manifest](VUX4-SEARCH-R0.manifest.json) contains hashes of exact private fixtures, images, metadata/plan and logs, focused controls/paint and route records, per-capture summaries and long-tail records, and prior diagnostic log hashes. The embedded toast text omits only the random private synthetic path prefix; raw hashes attest original files. Raw synthetic images/logs remain private in ignored targets.

Reproduce on the recorded harness or unchanged integration with fresh private `TMPDIR`, strict snapshot policy and no UPDATE:

```sh
cargo test --workspace --lib --locked --offline -j1 vux4_search_r0 -- --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 project_search -- --test-threads=1 --nocapture
cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
# Fresh mode-0700 directory directly under this worktree's ignored target/vux4-search-*:
mkdir -p target
export VUX4_SEARCH_PICTURES="$(mktemp -d "$PWD/target/vux4-search-XXXXXX")"
chmod 700 "$VUX4_SEARCH_PICTURES"
unset UPDATE_SNAPSHOTS
REQUIRE_SNAPSHOTS=1 cargo test --workspace --lib --locked --offline -j1 vux4_search_r0_pictures -- --ignored --test-threads=1 --nocapture
```

This baseline does not claim native WM/IME/accessibility acceptance, compile/save, real source modification, full integrated gate/CI, regex/replace, or broader R2 authorization. The measured R1 focus fix and separate dirty warning review remain distinct.
