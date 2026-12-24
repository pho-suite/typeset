# VUX-0b1 — matched editor-state evidence before VUX-2a

[Tiếng Việt](VUX0B-EDITOR.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[VUX-0a baseline](VUX0A-BASELINE.en.md) · [Evidence manifest](VUX0B-EDITOR.manifest.json)

**24 December 2026, R0 test/evidence only.** Audited main
`2e5142754e5f6fe836318938612001140864e9f0` (PR63, merged logo-aligned
violet/lavender style). Exact test-only harness exercised at
`fb06a019340c1bccc095f24553b38ce6d25c3bb2`; subsequent docs do not rename
the tested SHA. This is the editor-state subset of VUX-0b before VUX-2a,
not a density implementation, all-menu baseline or native QA sign-off.

## Actual results

| Slice | Coverage | Result |
|---|---|---|
| Compact AccessKit | Five states × 900×600/1024×768 logical × EN/VI × light/dark × 100/125/150% | **120/120**, one ordinary Rust test, 49.97 s |
| Real wgpu raster | Five states × 900×600/1920×1080 logical × EN/VI × light/dark @100%, plus Visual @900×600 and 125/150% × EN/VI × light/dark | **48/48 PNGs**, one explicitly run ignored Rust test, 29.78 s, no missing cases |

Both focused runs passed 1/1 (444 UI tests filtered). Exact discovered
inventory: engine 372, project 37, UI **445** (previous merged 443 + one
ordinary and one ignored test). Parameter cases are not separate Rust
tests. Full security gate/CI and independent review remain separate;
these results are not native input/window-manager/AT or release QA.

| State in the manifest | Real setup/actions checked | Observed baseline |
|---|---|---|
| Expanded tabs, Code/split | Actual tree and outline disclosure close/open; open private draft and long-name files through file tree; one deliberate unsaved draft insertion via existing engine API, real tab-close confirmation and Cancel; reveal long tab via actual horizontal scrolling if necessary and select it by AccessKit | Active long tab and its close target visible; compact strip scrolls and clips preceding labels (dirty dot still visible in 900×600 example), while all three tabs fit at 1920. Long tree row elides visually. No requirement to fit every tab simultaneously. |
| Files collapsed, Code/split | Actual Hide panel, reopen via File tree rail, hide again; underlying disclosure roundtrip independently checked | Rail remains, file/outline controls absent; Code gains width, PDF remains. Compact source wraps less. |
| Visual, editor-only | Click existing outline heading, Layout → Editor only, Visual → Code → Visual via actual radio controls; unchanged source and revision | All 16 Visual captures display folded preamble, rendered heading and bold prose, bullets, a simple two-column table, then the unsupported `twocolentry` environment as raw source. This is semantic editing mode, not page-perfect PDF layout, new table editing, or a generalized parser proof. |
| PDF-only | Actual Layout → PDF only; editor controls absent and accepted PDF current reading texture checked | File rail/tree remain, Unverified warning visible, separate Recompile/options. 900-wide shows the fixture marker at about 170%; 1920-wide shows 400% and a white portion of the page with marker outside the visible region after the existing fit/anchor/zoom transition. Accepted texture is verified; no claim of blank render failure or proof of correct page content/reading anchor. Keep this baseline, add separately matched Fit Page evidence before VUX-2c if useful. |
| Focus Code | Actual Layout → Focus mode, Escape to leave, and reenter; existing pane preference/width restored during exit | Top caption and editor toolbar remain; rail, status bar and PDF controls hidden. Manifest `file_panel` is the retained `show_left` preference, not effective visibility while Focus hides the rail. |

All captures use the production-default Code LineEditor (asserted);
Visual uses the existing semantic editor. All cases initially accept the
real one-page deterministic synthetic PDF and wait for current reading
texture. In visible PDF states the final texture and localized Unverified
warning are checked; hidden PDF states keep the accepted file/generation
without claiming a visible current raster. The PDF marker does not come
from compiling the source. No compiler invocation, build trust, network,
autosave or build-on-save. Test-only dirty insertion is intentional, and
the exact buffer text, dirty flags, revision and source/config/PDF disk
bytes are unchanged after setup and cancelled UI actions.

## Geometry and visual review

The selected controls have enabled finite positive AccessKit bounds
inside the logical viewport; selected caption, Code/Visual and
Recompile/options pairs maintain order/alignment, and More is disjoint
from both modes. The active tab's close bounds are inside its own tab;
the long tab is reachable after actual scrolling, before it is selected.
Additional expected presence/absence of rail, file/outline, editor and
PDF actions is asserted for each state. At 1920 the three tabs' bounds
and order are checked; at compact sizes do not pretend offscreen tabs
simultaneously fit. These are selected static bounds and real specified
actions, not complete hit/non-overlap testing against every control or
every keyboard route.

All 48 PNGs reviewed across 12 contact sheets and representative
full-size expanded-tab 900 EN light, Visual editor-only 900 VI dark @150%,
PDF-only 1920 EN light and Focus 900 VI dark. Current merged purple
controls and neutral/violet layers are visible; no obvious clipping of
the selected critical controls. The compact scrolled tab strip,
unnecessarily long visual labels and substantial toolbar whitespace at
wide pane sizes are useful before/after targets for VUX-2a/2b, not
correctness claims. The outer headless PNG area remains transparent:
the 900 EN light tabs sample at (0,0), (4,4), (450,4) is RGBA (0,0,0,0);
(8,8) is opaque frame (242,241,246,255). A viewer's black matte is not
native gutter/resize appearance.

## Reproducible private evidence

Use the same isolated harness/profile as VUX-0a, with an exclusive
serial GPU slot and one offline cargo job. Create a fresh private ignored
directory in the checkout's `target`; do not update golden snapshots,
use a real project, capture a native desktop or send any data.

```sh
mkdir -p target
export TMPDIR="$(mktemp -d "$PWD/target/vux0b-editor-test-XXXXXX")"
export VUX0B_EDITOR_PICTURES="$(mktemp -d "$PWD/target/vux0b-editor-pictures-XXXXXX")"
chmod 700 "$TMPDIR" "$VUX0B_EDITOR_PICTURES"
mkdir -m 700 "$TMPDIR/runtime" "$TMPDIR/cache"
export XDG_RUNTIME_DIR="$TMPDIR/runtime" XDG_CACHE_HOME="$TMPDIR/cache"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY

cargo test --workspace --lib --locked --offline -j1 \
  vux0b_editor_compact_state_matrix -- --test-threads=1 --nocapture
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1 \
  vux0b_editor_state_pictures -- --ignored --test-threads=1 --nocapture
sha256sum "$VUX0B_EDITOR_PICTURES"/*.png
sha256sum "$VUX0B_EDITOR_PICTURES"/fixture-*
```

The non-clobber output records all planned cases, exact generated fixture
variants (tracked synthetic sample, generated PDF, Visual source,
additional two source files and dirty insertion bytes), each case's
geometry/state/dirty-file names and elapsed time, raw PNG and its actual
hash. The committed [manifest](VUX0B-EDITOR.manifest.json) reconciles the
120 pass lines and 48 PNG headers/dimensions/hashes, confirms no missing
case, and records source/lock/font/fixture hashes and configured
lavapipe/Mesa profile. 29.366 s summed per-case fixture-to-encoded-PNG
time (262–995 ms) is neither typing/resize performance nor native
latency. No new golden comparison/threshold; VUX-0a and VUX-1 golden
images unchanged. Raw PNG/source/PDF/log/contact sheets stay private
under ignored output.

## Remaining work

VUX-0b2 editor/menu/overflow and toolbar-state evidence before VUX-2b,
VUX-0b3 PDF toolbar/log/zoom/guard evidence before VUX-2c; additional
dashboard, search/Review/History, settings, AI preview and native release
QA are separate. R1 density work must preserve the existing 4-point
pane gap, layout preference, native caption/dirty-close and two-mode
meaning; no new persistence or feature/permission. M1a alias-only routes
remain a separate PR. Repeat the matched states before/after VUX-2a,
including any exact wider/compact boundary regression; do not weaken
the assertions to justify style changes.
