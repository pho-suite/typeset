# VUX-1 — logo palette, controls and matched synthetic evidence

[Tiếng Việt](VUX1-STYLE-EVIDENCE.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) ·
[Evidence manifest](VUX1-STYLE-EVIDENCE.manifest.json) · [VUX-0a before-state](VUX0A-BASELINE.en.md)

**24 December 2026, R1 style only, local verified candidate pending merge.**
Base main `de12f7ddf546d5fbcc088316e034dcddd083598d` (PR62).
Exact exercised source `d48da77d8a39da03cdc78f12a8e67aa210e07270`
(tree `5efbec3d5ff78142c46dfa18e6ac5c15c1c18b43`); the later evidence
commit includes the six reviewed, regenerated golden PNGs. The manifest
records source/fixture/font/lock hashes, before/after PNG hashes and
regenerated golden hashes. Owner confirmed the matched palette comparison:
Overleaf-like hierarchy and geometry, **Typeset logo violet #6D28D9 /
lavender #C4B5FD**, not Overleaf green. Existing logo and shared theme
dependency are unchanged.

## Actual local checks

| Check | Observed result |
|---|---|
| New VUX-1 focused tests | **9/9**: resolved/composited roles and actual primary/outline/ghost/split/selected/disabled/focus faces, menu keyboard focus, accessible chevron action without Compile/main activation, semantic Stop/danger, source-selection and folded Visual paint with original glyph inks, TextEdit fallback and corrected caption |
| Production-default Code/split geometry | **24/24** compact AccessKit cases, same VUX-0a harness, EN/VI, light/dark, 900×600 and 1024×768 logical at 100/125/150% |
| Production-default Code/split raster | **32/32** actual Vulkan/lavapipe PNGs, same VUX-0a state/fixture and logical/physical sizes; 10.09 s Rust test, per-case fixture-to-encoded-PNG sum 9.815 s (230–527 ms), not native latency |
| Existing same-image editor spelling | 1/1 pass |
| Strict Clippy | `--workspace --all-targets --locked --offline -j1 -- -D warnings` passed |
| Ordinary snapshot filter **after reviewed regeneration** | 22/22 tests (11 engine, 11 UI including the eight actual image comparisons), no update flag, both editor backends and all six golden names passed |

Discovered inventory: engine 372, project 37, UI **443** (VUX-0a 432 + nine
new tests + two independent dark/light test splits). 24/32 are parameter
cases of one ordinary and one explicitly run ignored Rust test, not 56
new tests. Full security gate and CI remain separate from these focused
checks; no native QA or release sign-off is claimed.

## What changed in the images

All 32 matched before/after cases were inspected, in eight contact sheets.
The final capture is pixel-equivalent to the initial owner-reviewed VUX-1
capture: **31/32 exact PNG hashes, one pixel at a one-unit channel difference
in the remaining PNG, zero above the snapshot channel threshold**. These
final hashes are authoritative. The fixture PDF hash, source/config bytes,
revision, clean buffer, one-page Unverified state, actual current reading
texture, build trust and autosave invariants remained checked. No user
project, compiler invocation, credential, network, native desktop capture
or private reference image was used. PDF paper stays white in default Dark.
At compact sizes source still wraps substantially, as before; VUX-2 density
and the VUX-0b states remain separate.

In all 32 PNGs, modal solid pixel samples from the actual AccessKit
Recompile/Code rectangles changed blue `#1B77D7` to `#6D28D9` Light
or `#C4B5FD` Dark. Inactive Visual changes gray `#CCCCCC` /
`#6B6B6B` to pale `#E9E0FB` / `#4A3A63`. Brand-tinted neutrals,
selected row markers, readable outline and focus rings, primary pills and
smaller neutral corners are intentional; semantic warning/error/diff,
original syntax inks, PDF paper and PDF selection are not recolored for
branding. The fraction of pixels with a channel difference >40 vs VUX-0a
is 0.91–3.14%; this is a descriptive raster comparison, not a new tolerance.

All 11 named bounds in each of the 24 compact cases are exactly unchanged.
At 1366/1920, each labeled History/Layout button is 16 logical points
narrower; the right-anchored History left edge moves 32 and Layout left
edge 16. At 1920, More moves 12 points left. These changes follow the
existing craft button padding rule (max of normal pad and corner radius
plus gap) when switching neutral buttons from capsule to 4-point control
corners, not changed routes, row heights or toolbar allocation. The other
named bounds are identical; no obvious overlap/clipping in these matched
frames. The renderer's transparent outer pixels still are not proof of an
OS border or its resize gutter.

### Native-decoration title regression caught and corrected

The first actual editor/setup golden comparison unexpectedly showed
`hello` → `he…` in a wide 1280-point native-decoration state. The old
cached constrained response width created a feedback shrink as Ghost
padding changed. The final scoped correction measures the **same actual
kit Button** intrinsically without allocating/sensing a second widget and
shows it in a centered bounded rectangle. It measures the actual same
right-end faces plus spacing/rounding reserve and uses the left-menu
cursor, retaining the prior native focus order, centered preference and
width cap; it does not change the integrated caption path, handler or
window lifecycle. With genuine pressure the full-name accessible title
elides; when only an icon fits, the existing Folder icon has the full
name/tooltip and opens the same menu. No invisible title target is created
when even that icon cannot safely fit. No cache or persistent preference.

Final synthetic actual kittest test checks both themes/languages,
1280/900 and scale transitions 100→150→100%, repeated stable frames
with full `hello` at sufficient room, painted long-title ellipsis and
clipping bounds, nine real named caption button/menu target bounds
pairwise disjoint and in left→title→right tree order, Help→Tab→title→Enter,
and genuine AccessKit activation of long title and a narrowly fitted
full-name Folder icon. Source/config bytes, revision and dirty state stay
unchanged. The pre-correction and final actual golden crops confirm
`hello` restored; editor and setup snapshots now independently assert the
short painted title/clip before rendering. This is testing the
native-decoration **branch in a synthetic harness**, not actual window
manager behavior, native AT, IME or OS DPI.

## Approved golden review

Initially all six unique committed snapshots differed as expected; both
editor backends produce separate comparisons. Eight tests ran with
`REQUIRE_SNAPSHOTS=1` and no update flag, and failed **only** the unchanged
pixel comparison, not the title paint guard. All eight old/new views were
inspected before the explicit update approval. The actual counts above
channel threshold 40 before update:

| Golden | Dimensions | Changed pixels (>40) |
|---|---:|---:|
| editor-dark | 1280×720 | 13,445 (each backend) |
| editor-light | 1280×720 | 14,817 (each backend) |
| gallery-dark | 1280×1000 | 105,719 |
| gallery-light | 1280×1000 | 43,172 |
| setup-list-dark | 1280×720 | 2,861 |
| setup-confirm-light | 1280×720 | 6,692 |

All differences reflect intended colours, button hierarchy and neutral
metrics; setup trust wording, URL/hash/details, status and danger colours
remain visible. The backend pair differs by zero pixels above threshold
in each theme (max channel difference 9 Dark / 8 Light). Splitting the
existing sequential editor and setup checks exposes both themes when one
fails; fixtures/thresholds are unchanged. The approved regeneration changed
exactly these six PNGs, byte-identical to the independently examined
LineEditor Dark/Light and both gallery/setup candidates. Comparison against
the reviewed classic editor PNGs also gives zero pixels above threshold.
Ordinary serial snapshot tests passed again with updates unset; the
manifest gives all old/reviewed/regenerated hashes. No other raster, test
threshold, renderer, build flag or gate was modified.

Reproduce the matched 24/32 cases with the commands in
[VUX-0a baseline](VUX0A-BASELINE.en.md), on the exact exercised source,
one cargo job, fresh empty 0700 `target/vux0a-*` directory, private temporary
state/cache and no concurrent GPU work; use the same local Vulkan ICD
and bundled fonts. The approved regeneration used the existing
`UPDATE_SNAPSHOTS=1` option for this one review, and ordinary checks used
`REQUIRE_SNAPSHOTS=1` without updates. Do not regenerate on an unreviewed
failure. Raw matched PNGs, comparison frames and logs remain private
ignored artifacts (not tracked). VUX-0b other states, actual platform
acceptance, VUX-2 through VUX-6 and M1a/M1b/M2 are distinct; no deployment,
release sign-off, new dependency/permission, persistence or new product
behavior is implied.
