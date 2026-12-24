# VUX-0a — synthetic workspace baseline

[Tiếng Việt](VUX0A-BASELINE.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[Evidence manifest](VUX0A-BASELINE.manifest.json)

**24 December 2026, R0 evidence only.** Audited main
`9eec75cc07e8f4903336b1c004720ad4d99fb47e` (PR60);
test-only harness actually exercised at
`f89619b3e3982b56da1690a090e348cdd3d40cb2`. The manifest records both
trees, source/lock/font/fixture hashes and PNG SHA-256s, not the later
documentation commit as the tested SHA. This is a new matched baseline,
not an Overleaf style implementation, native QA, or a full VUX-0 sign-off.

Earlier green/neutral palette proposals in the roadmap and status index are
superseded by the owner's latest logo-aligned violet/lavender direction. The
detailed palette and style belong to the separate VUX-1 PR; VUX-0a does not
deliver them.

## Delivered evidence

| Slice | Actual result |
|---|---|
| Compact AccessKit geometry | **24/24 cases** at 900×600 and 1024×768 logical, EN/VI, light/dark, 100/125/150%; one ordinary Rust test, 4.04 s |
| Real wgpu raster | **32/32 PNGs**, no missing cases. 16 at 900×600, 1024×768, 1366×768, 1920×1080 × EN/VI × light/dark @100%, plus 16 compact cases @125/150%. One explicitly run ignored Rust test, 9.95 s |
| Actual state | Code (production-default LineEditor)/split, file tree/outline/tab, adopted one-page PDF marked **Unverified**, visible localized warning and actual current accepted reading texture; synthetic integrated caption |
| Invariants | Build trust, autosave and build-on-save off; no running build, no dirty source, unchanged revision, source/config/PDF bytes; exact logical viewport, effective scale/theme/locale; no private content, network, native window or compiler |

Required localized, enabled, finite positive AccessKit bounds stay within
the viewport: History, Layout, Minimize, Maximize, Close, Code, Visual,
More, Recompile, Compile options, `main.tex` tab. The current accepted-PDF
primary label is **Recompile**, not Compile (the separate no-PDF test
already covers Compile). The selected pairs in the caption order, Code/Visual and Recompile/options
remain disjoint and vertically aligned; More does not overlap either
mode. Each raster repeats those specific static geometry assertions.
This does not establish non-overlap with every other action, interactive
reachability, all keyboard/AT behavior or real DPI.

The non-raster test has 24 parameter cases, not 24 separately discovered
Rust tests. The second test is ignored in the ordinary gate and was run
explicitly; engine 372, project 37 and UI **432 discovered** on the exact
focused binary (UI baseline 430 + one ordinary + one ignored). Both
focused runs passed 1/1, 431 UI tests filtered. No full-gate or CI result
is claimed in this report; the ordinary security gate and independent
review remain necessary.

## Visual inspection and baseline limits

All 32 PNGs were inspected in eight four-case contact sheets, with
representative full-size captures 900×600 EN light, 1024×768 VI dark
@150% (1536×1152 physical), and 1920×1080 EN light. Both languages/themes
show the required toolbar and caption controls without obvious clipping
in these states. Compact source wraps substantially, making the width
and density work in VUX-2 useful. At wide width more toolbar items
appear; More remains present. The captured current Recompile and active
Code interiors are blue `#1B77D7` in these samples; the inactive Visual
track is `#CCCCCC` light / `#6B6B6B` dark. PDF paper is white in the
default dark state too. These are actual raster samples, not a new
palette or a contrast certification. VUX-1 should compare matched
states against the owner's latest logo-aligned violet/lavender semantic palette
direction (Overleaf-inspired hierarchy, not Overleaf green) and the unchanged
contrast ratchet. No palette change is part of this evidence.

A black-looking border in a viewer of these PNGs is not evidence of a
native black window border: 900×600 EN light raw pixels (0,0), (4,4)
and (450,4) are transparent RGBA (0,0,0,0); (8,8) is opaque frame
(240,240,240,255). The renderer's outer clipped/transparent area and
viewer compositing are a limitation, not a window-manager test. Keep
raw PNGs unchanged. Native gutter/resize/drag/snap/dirty close,
multi-monitor/IME and actual AT remain unverified.

The test harness explicitly initializes and asserts the production-default
Code LineEditor, rather than the optional TextEdit fallback. All results
above are from the fresh default-backend run; the earlier fallback evidence
is not counted. It uses a fresh private copy of the tracked synthetic
`sample/hello/{main.tex,pho-typeset.toml,sections/method.tex}` and the
existing deterministic PDF generator with the ASCII marker
`PHOTypesetSample`. It waits for the accepted page and the actual
current-scale reading texture, with a bounded deadline, not just
page count or a fixed sleep. The PDF text is only a fixture marker:
there is no claim that it was compiled from this source. Size choice
keeps all physical dimensions within the existing offscreen test
renderer range: wide sizes are 1×, compact HiDPI reaches at most 1536×1152.

## Reproduce on an isolated checkout

Use the existing pinned dependencies, prebuilt target if available, no
concurrent GPU snapshot work and **one** cargo job. Create a fresh private
ignored output under the checkout's `target`, separate from the temporary
state and logs. Do not use a real project, reference capture, native
desktop or `UPDATE_SNAPSHOTS`.

```sh
mkdir -p target
export TMPDIR="$(mktemp -d "$PWD/target/vux0a-tmp-XXXXXX")"
export VUX0A_PICTURES="$(mktemp -d "$PWD/target/vux0a-pictures-XXXXXX")"
chmod 700 "$TMPDIR" "$VUX0A_PICTURES"
mkdir -m 700 "$TMPDIR/runtime" "$TMPDIR/cache"
export XDG_RUNTIME_DIR="$TMPDIR/runtime" XDG_CACHE_HOME="$TMPDIR/cache"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY

cargo test --workspace --lib --locked --offline -j1 \
  vux0a_compact_workspace_accesskit_matrix -- --test-threads=1 --nocapture
# Local Linux setup used for the measured capture (installed lavapipe):
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1 \
  vux0a_workspace_pictures -- --ignored --test-threads=1 --nocapture
sha256sum "$VUX0A_PICTURES"/*.png "$VUX0A_PICTURES/fixture-main.pdf"
```

The run writes a planned-case list first, then non-clobber PNG + JSON
for every case and the actual synthetic fixture PDF. The committed
manifest reconciles all 32 filenames/dimensions against PNG IHDR,
case data, hashes and the 24 compact pass lines; missing list is
empty. It records the configured headless Vulkan/lavapipe ICD,
installed Mesa version, rustc/kernel, bundled font hashes, selected
theme/locale, logical/physical geometry and elapsed time per case.
The sum of observed fixture-to-encoded-PNG times was 9.710 s
(range 222–558 ms), **not** paint/typing/resize latency or native
performance data. Different driver/font/source versions may produce
different hashes; these are review artifacts, not new golden snapshot
thresholds. All six existing committed golden snapshots remain
unchanged. Raw PNGs, fixture PDF, logs and contact sheets stay in
private ignored output; only the metadata is checked in.

## Still open

VUX-0b matched states before their relevant style PRs: dashboard
full/empty/tag/search, Visual editor, editor-only/PDF-only/focus, menus
and palette, search results/empty, Review active/empty/guards, History
diff/restore guard, settings tabs, compile/log/error/warning/Stop,
PDF freshness/zoom/export, opt-in AI preview. Do not infer coverage
from the one Code/split state. VUX-1 palette/button implementation,
VUX-2 chrome/density and later phases, M1a/M1b/M2 routing and native
release acceptance remain separate. No new permissions, dependencies,
settings fields, source-write behavior or product features in VUX-0a.
