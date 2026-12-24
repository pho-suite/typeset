# VUX-0b2a — matched editor toolbar baseline before VUX-2b

[Tiếng Việt](VUX0B-TOOLBAR.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[VUX-0b1 editor states](VUX0B-EDITOR.en.md) · [Evidence manifest](VUX0B-TOOLBAR.manifest.json)

**24 December 2026, R0 test/evidence only.** Audited merged main
`af024ab548d6fbae66223ec9f35d991828d7941d` (PR66, the small rounded-pane
VUX-2a refinement, including PR65 M1a-1). The exact tested harness head is
`bfe1f07b7fa86594057403cef29f169a6c1ba448` and its tree is
`d565d530d8235dc13b0fb6ac803a53f2d4d2002e`. This evidence-only follow-up
commit does not rename the exercised source. These are the editor toolbar
and its existing More/Heading popups, not the six root menus, adaptive
implementation, or all VUX-2b/VUX-2c/native acceptance. The later Dashboard
alias slice M1a-2 is not part of this capture baseline.

## Actual results

| Slice | Coverage | Result |
|---|---|---|
| Selected AccessKit geometry + real popup cancel | LaTeX Code/split, Typst Code/split, LaTeX Visual/editor-only, each at 900×600 and 1024×768 × EN/VI × light/dark × 100/125/150%; plus LaTeX and Typst Code/split at 1920×1080 × EN/VI × light/dark @100% | **80/80** cases, **160/160** actual popup opens and Esc closes |
| Explicit existing formatting + Undo | 900 and 1920 @100% EN light × LaTeX/Typst × Heading, Bold, Italic, Bullet list, Numbered list | **20/20** roundtrips: 16 AT, 4 genuine pointer tail activations |
| Real wgpu raster | Six states × EN/VI × light/dark @100%; additional 900 LaTeX narrow More × EN/VI × light/dark @125/150% | **32/32 PNGs**, no missing cases; 13.02 s, explicitly run ignored test |
| Prior VUX-0b1 focused compact state regression | Existing five states, same 24 compact matrix | **120/120**, 48.26 s |
| Strict workspace Clippy | `--workspace --all-targets --locked --offline -j1 -- -D warnings` | **PASS**, 10.98 s |

The first two slices share **one ordinary Rust test**, 36.26 s. The raster
and prior-regression runs each passed one test, not a full gate. Discovered
inventory: engine **372**, project **37**, UI **453** (merged base 451 +
one ordinary and one ignored test); each focused run filtered 452 UI tests.
Parameter cases are not individual Rust tests. Full security gate/CI/review
and native/WM/IME/AT acceptance remain separate.

| Matched raster state | Actual baseline checked |
|---|---|
| 900 LaTeX Code/split More | H/B/I overflow together, six heading rows, bold/italic rows and advanced icon strip; Settings icon absent at this pane width, existing Settings routes elsewhere unchanged. |
| 1920 LaTeX Code/split Heading | Direct H, B, I; Heading opens six real menu rows Normal through Subparagraph, no advanced items in that popup. |
| 1920 LaTeX Code/split More | Advanced commands stay in a single nine-icon row in More despite generous available editor width; H/B/I direct. |
| 900 Typst Code/split More | Six heading rows and B/I in More; no Symbol control and Citation disabled in the advanced strip; all other existing icons retained. |
| 1920 Typst Code/split More | Same Typst gates, direct H/B/I; eight-icon strip. |
| 900 LaTeX Visual/editor-only More | Current semantic Visual, real Code/Visual switch; larger pane permits direct H/B/I and Settings icon; same advanced controls. Existing heading, bold prose, list, table and opaque raw block remain, not new Visual behavior. |

The compact/wide layout is measured using the actual exposed toolbar, not
inferred solely from window width. Selected controls have finite, positive
logical AccessKit rectangles, expected role/enablement, and the tested row
order/non-overlap. Real keyboard focus + Enter and real AccessKit Click
open existing More/Heading; pointer hover at the tail and Esc close are
exercised with unchanged source and revision. **0/160** focused cancels
and **0/32** raster cancels returned focus to the trigger at the measured
frame. Record this as a baseline keyboard-focus limitation, not an existing
focus-restoration pass or a native AT claim.

The four Numbered list cases activate the actual last advanced More button
with PointerMoved, separate primary press and release frames, not AT click.
Before release, the active and inactive synthetic buffers and all fixture
files are unchanged. The release produces the exact literal LaTeX
`enumerate` or Typst `+ Method` unsaved text, with exactly one revision
increment; one real toolbar Undo restores the original text with exactly
one further increment. The 16 AT cases similarly check exact expected H/B/I/
Bullet text and one Undo, rather than claiming exact revision +1 for those
16. The second open file, source/config/PDF on disk, and build/trust state
stay unchanged; preserve existing dirty semantics after Undo. These tests
do not prove every icon's action, native shortcut binding or every
clipping/keyboard route. Real tail pointer success is stronger than
assuming all positive AT rectangles are wholly hit-testable.

## Observed baseline and next matched comparison

Representative full-size cases were visually reviewed in both themes,
EN/VI, Code/Visual, narrow and wide. In the 900 EN light More and 1920
light direct Heading, the actual Normal row is **586 logical points wide**
(approximately 600 including popup padding). Narrow More spreads over the
Files panel, editor and part of the PDF; a six-short-row Heading dropdown
also occupies unnecessary width. Wide More remains a small row of icons
that could be available directly in the substantial unused toolbar space.
These are pre-adaptive density targets, not clipped-tail or broken-handler
claims: the tested pointer tail and cancellation succeeded. Do not retain
the coupled H/B/I or single horizontal-strip assertions as a style mandate
when VUX-2b deliberately changes grouping. The adapted before/after test
must instead enforce exact complementary action coverage, safe Typst
and Visual gates, independently measured group fit, full appropriate
interaction bounds, reachable scroll/wrap tails, and the exact existing
edit/Undo and no-source-on-cancel invariants. No new action semantics,
permissions or third editor mode.

The already merged logo violet/lavender palette, 4-point pane gaps and
rounded separated panes are retained. The synthetic adopted one-page PDF
is not compiled from the source; checked Unverified freshness and actual
reading texture readiness are verified in visible split states. Although
the dark wide thumbnails initially looked white, the **raw** PNG marker
region `[1150,160,1800,500)` at 100% has identical decoded RGBA SHA-256
`42416a477f0ea6d682e41589c2b2faa3da71b0403147420a80c26f81c68a745f`
in all 12 wide split captures, with 1589 opaque dark pixels in each.
This establishes no missing marker in those raws compared to the visibly
marked light crop; it is not full PDF-content/anchor or native QA. The
older VUX-0b1 PDF-only 400% marker-outside-view observation is a distinct
state and remains recorded. A narrow More popup can occlude part of the
marker without a failed PDF. The outer headless transparent region persists:
in the 900 EN light narrow More sample `(0,0)`, `(4,4)`, `(450,4)` are
RGBA `(0,0,0,0)`, while `(8,8)` is opaque frame `(242,241,246,255)`.
A black viewer matte is not the native resize gutter/compositor appearance.

## Reproduce with private synthetic output

Use an isolated checkout and an exclusive serial GPU slot/offline Cargo
job. Never use a real user document, build trust, system clipboard/native
capture, or `UPDATE_SNAPSHOTS`. Existing goldens remain intact. Create only
fresh private ignored directories under the checkout's `target`.

```sh
mkdir -p target
umask 077
RUN="$(mktemp -d "$PWD/target/vux0b2-toolbar-run-XXXXXX")"
export TMPDIR="$RUN/tmp"
export XDG_CACHE_HOME="$RUN/cache" XDG_RUNTIME_DIR="$RUN/runtime"
export XDG_CONFIG_HOME="$RUN/config" XDG_DATA_HOME="$RUN/data" XDG_STATE_HOME="$RUN/state"
mkdir -p "$TMPDIR" "$XDG_CACHE_HOME" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME"
export VUX0B2_TOOLBAR_PICTURES="$(mktemp -d "$PWD/target/vux0b2-toolbar-pictures-XXXXXX")"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY
cargo test --workspace --lib --locked --offline -j1 \
  vux0b2_toolbar_geometry_and_cancel -- --test-threads=1 --nocapture
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1 \
  vux0b2_toolbar_pictures -- --ignored --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 \
  vux0b_editor_compact_state_matrix -- --test-threads=1 --nocapture
cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
sha256sum "$VUX0B2_TOOLBAR_PICTURES"/*.png "$VUX0B2_TOOLBAR_PICTURES"/fixture-*
```

The [manifest](VUX0B-TOOLBAR.manifest.json) reconciles all 80 geometry and
20 explicit interaction pass lines, 120 prior regression cases, every
planned/actual PNG metadata, dimensions/hashes, raw wide marker region,
source/lock/font/fixture hashes and renderer profile. It records the actual
source head before the evidence-only docs commit. Raw PNGs/PDFs/source
variants/logs remain private ignored files, not committed images. Summed
per-case setup-to-encoded-PNG time is 12.723 s (241–840 ms), not typing or
native latency and not a regression benchmark. No golden update. Menu-root
baseline VUX-0b2b and PDF/log/zoom/worker baseline VUX-0b3 remain separate
R0 work, followed by scoped R1 density changes and independent review/CI.
