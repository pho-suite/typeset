# VUX-0b3 — checked PDF toolbar and preview baseline

[Tiếng Việt](VUX0B3-PDF-TOOLBAR.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[VUX-0b1 editor-state evidence](VUX0B-EDITOR.en.md) · [Evidence manifest](VUX0B3-PDF-TOOLBAR.manifest.json)

**24 December 2026, R0 tests/evidence only; actual focused/raster verification complete, full gate/merge/native QA pending.**
Base main `d2bfd1ca9da294eda1f84d27c16d8d7f98b88cd8` (PR67), exact tested
source `348390143516204017d0fd736659dd31b9671a19` (unchanged patch from
`cd347d21bde1c37b63d0dfdbc7dc9d7da8e5c845`). The base includes the owner's
rounded separated pane direction (PR66), original palette and M1a aliases.
This baseline does not implement VUX-2c or any new PDF action.

## Actual results

| Check | Scope | Result |
|---|---|---|
| Geometry and actual controls | 900×600 / 1024×768 logical Split, EN/VI light/dark at 100/125/150%; 1920×1080 wide PDF-only at 100%, both languages/themes | **28/28** parameter cases, 1/1 Rust test, 42.71 s |
| Actual PNG capture | Seven states, four language/theme combinations each; selected compact zoom additionally at 125/150% | **36/36** PNGs, 1/1 explicit ignored Rust test, 16.43 s |
| Strict workspace Clippy | all targets, `--locked --offline -j1 -- -D warnings` | Pass |

Discovered inventory: engine 372, project 37, UI 455; the parameter
cases above are not distinct Rust tests. No source/golden/UI implementation
changes. Each of the six committed golden PNGs is byte-identical to PR67.
No `UPDATE_SNAPSHOTS`, compiler invocation, native picker, external clipboard,
network, saved annotation, build trust or real user project.

## Seven actual raster states and what they verify

| State | Evidence on actual app | Observed current behavior |
|---|---|---|
| No PDF / Split (4) | Adopt no file, state Unknown, zero pages, no accepted texture/key, Export disabled; real zoom popup exposes disabled zoom/fit actions and no 400% preset | Clear localized empty state; Invert is present/enabled, not activated. Compile/options remain visible, no compile invoked. |
| Compact selected / zoom popup (12) | Real selected marker from the PDF's AccessKit TextRun; popup Copy/Annotate rows in current split width; clicked Copy in focused tests, output collected locally | 93% after explicit Fit Page, Unverified; menu covers a large part of editor/PDF, 400% tail initially clipped/offscreen. Real wheel reveals it, then physical pointer activation sets 4.0, not an AT-only clipped click. |
| Wide PDF-only selected / Fit Page (4) | Actual Layout switch, Fit Page command, selected marker visible on accepted texture; direct Copy/Annotate | 300% label and 1/1, marker visible with blue selection; old source remains active behind layout, Unverified notice. Previous/Next/Page disabled on single page. |
| Pending previous / Split (4) | 100% explicit preset; same old accepted generation, different-length fixture PDF replaced locally, genuine checked candidate paused | Real old texture displayed with Reading PDF…, Cancel and previous-preview notice; Outdated, current key absent, Export/Annotate disabled. Old readable text selected and Copy tested in focused cases, not permission to export current artifact. |
| Cancelled previous / Retry (4) | Actual Cancel with retained old generation/texture, no pending candidate; Retry bound | Outdated/current key absent, previous-preview and cancellation notices remain. **Export visually enabled** in captured cancelled cases; actual guarded click in focused tests refuses chooser when checked key absent. Retry resumes checked worker, accepts new fingerprint/generation, rejects old page selection event. |
| Compile log / Split (4) | Focus actual log control, Enter opens, Back to PDF restores accepted texture | No problems/No diagnostics; not successful compilation or fresh output. Export hidden in log toolbar. |
| Wide PDF-only / zoom popup (4) | Explicit Fit Page, actual readable marker and wide zoom popup | 300% and Unverified; wide direct Annotate and page/zoom controls, no compact duplicate Copy/Annotate menu. Presets below visible scroll viewport retain nominal AT bounds, measured hit-testability separately. |

The focused cases exercise the actual second opened source document,
AccessKit text selection and local `OutputCommand::CopyText` (marker
comparison ignores inserted extraction spaces), direct/overflow Annotate
mode on/off without saved annotation, keyboard popup entry/Escape, genuine
pointer wheel/400% activation, Fit Page, log/Back, old generation retained
while pending, Cancel/Retry and stale page-ID rejection. Compact Copy uses
zoom overflow **24/24**, wide direct Copy **4/4**. All 28 complete with the
same intended buffer set, text, dirty flags and revision, active path and
source/config disk bytes. The deliberately substituted two-byte-shorter
synthetic PDF is the only intentional fixture mutation; tests assert exact
PDF expected bytes, checked old/new fingerprints and no annotation file,
chooser or source writes. One page only: no multi-page navigation, typed
zoom, invert, thumbnails or actual build/Stop execution coverage claim.

## Density and focus observations for later VUX-2c

All 36 screenshots reviewed across nine synthetic contact sheets. Original
rounded panes, current palette, Code source and guard text retained; no
obvious lost visible control in the tested states. In all 16 open-zoom
captures, actual fully hit-testable enabled MenuItem row widths **and actual
interaction widths** were 586.0 logical points at 100%/150%, 585.625 at
125% (about 65% of the 900pt compact viewport). This is generous width and
large occlusion relative to short action labels. The captured clipped
nominal AT rows are not automatically clickable; the focused test requires
full interaction clip and actual wheel before targeting the tail.

**Escape closes the popup but focus does not return to its trigger:**
0/28 focused cases and 0/16 captured popup cases. This and the measured
width are observed small future VUX-2c refinement candidates: bounded,
readable narrower popup with real scroll/keyboard/AT and return focus;
preserve all existing options/guards. Cancelled Export visual enablement
is a separate presentational mismatch, not authority to export stale bytes.
No changed runtime, disabled semantics, tolerance or feature route in R0.

Wide Fit Page in this synthetic one-page fixture deliberately gives the
marker at about 300%; the existing [VUX-0b1 wide PDF-only 400%](VUX0B-EDITOR.en.md)
marker-offscreen observation remains distinct and is not resolved by this
baseline. A safe accepted texture/Unverified status is not a build result
nor proof of native rendering/fit correctness.

## Reproduction and evidence boundaries

Use the existing production-default LineEditor harness from VUX-0a/0b1
and fresh private ignored output in the assigned checkout. A normal test
run must not require a GPU for the ordinary controls; raster evidence is
explicitly opted in. For matched later comparison use the same synthetic
inputs and renderer profile; no real project or desktop capture.

```sh
mkdir -p target
umask 077
export TMPDIR="$(mktemp -d "$PWD/target/vux0b3-pdf-test-XXXXXX")"
export VUX0B3_PDF_PICTURES="$(mktemp -d "$PWD/target/vux0b3-pdf-pictures-XXXXXX")"
mkdir -m 700 "$TMPDIR/runtime" "$TMPDIR/cache"
export XDG_RUNTIME_DIR="$TMPDIR/runtime" XDG_CACHE_HOME="$TMPDIR/cache"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY
cargo test --workspace --lib --locked --offline -j1   vux0b3_pdf_toolbar_geometry_and_controls -- --test-threads=1 --nocapture
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1   vux0b3_pdf_toolbar_pictures -- --ignored --test-threads=1 --nocapture
```

Actual old fixture `PHOTypesetSample` 1455 bytes matches PR64 synthetic PDF;
new `NewPreviewText` 1453 bytes has different fingerprint/length. Both hash,
tracked fixture source/config, exact source/harness hashes, plan, all 36
PNG hashes/dimensions, per-case actual worker/disabled/geometry state, popup
AT bounds and live interaction bounds, and log hashes are in the manifest.
Raw captures/selection/contact sheets/temporary project files remain ignored
and private. `elapsed_ms` measured synthetic fixture to PNG and specified
post-capture guard steps (sum 16.086 s, min 96/max 560ms), not performance or
native WM/DPI/IME/AT acceptance. Native QA, richer PDF coverage (multi-page,
typed zoom, thumbnails and real build/Stop), and later VUX-2c work remain open.
