# VUX-0b4 — Dashboard baseline

[Tiếng Việt](VUX0B-DASHBOARD.vi.md) · [Manifest](VUX0B-DASHBOARD.manifest.json) ·
[Visual roadmap](OVERLEAF-UX-ROADMAP.en.md)

**25 December 2026 — R0 evidence, not native acceptance.** The Dashboard
was exercised through the real app shell (synthetic integrated chrome)
on PR71 main `ed282ebe8b3b51252edf4578e6d5c5fcfeb5513c` with the exact
test-only harness `ae1166eebfc645854241043a395813f764a3a55b`.
All observations below retain that tested provenance. Later test-only
integration and the separate VUX-3a runtime work are not new R0 captures.

## Actual geometry and interactions

| Case group | Matrix | Passed/observed |
|---|---|---:|
| Populated compact | 900×600, 1024×768 × 100/125/150% × EN/VI × light/dark | 24/24 |
| Populated wide | 1920×1080 × 100% × EN/VI × light/dark | 4/4 |
| Pointer routes | 900×600 and 1920×1080, 100%, EN/VI, light/dark | 8/8 |
| Dirty retained → Resume | 900×600, 100%, EN/VI, light/dark | 4/4 |

All 588 required populated controls (21 per geometry case) had
finite positive current widget rectangles, fully visible and with
reachable centers. The probe matches the live AccessKit identity with
the registered egui widget and its clipped interaction rectangle;
window-contained AT bounds alone would not prove pointer reachability.
The gap from Search to New project was **32.28125–43.125 logical points**,
depending on language. Search width was 438 pts at 900 and 930 pts at
1920 logical width (100%). The table's row actions and the existing
rounded card already fit the measured populated states. No evidence
requires replacing those panes/table or the navigation.

Actual pointer input exercised the existing Title/Last modified sort
order, checkbox false→true→false and Clear selection, selecting the
Research tag, clearing it and re-observing all three rows, typing a
no-result query, New project opening, then Cancel closing it. The four
dirty sessions used the visible Back to editor control and retained
the document text, dirty flag, revision and source bytes. No source or
other project metadata changed; Resume legitimately refreshes only the
active record's last-opened and directory-modification timestamps.
One focused Rust test passed in 3.01 s, 463 UI tests filtered. Strict
package all-target Clippy passed (14.55 s). Full gate and CI are separate.

## Actual raster evidence

32/32 real renderer captures (6.49 s, 463 UI tests filtered), all
physical dimensions verified, under `REQUIRE_SNAPSHOTS=1` and
`UPDATE_SNAPSHOTS` unset. No ordinary golden changed.

| State | Logical viewport and scale | EN/VI × light/dark cases |
|---|---|---:|
| Empty | 900×600 at 100% | 4 |
| Populated | 900×600 at 100/125/150%, 1920×1080 at 100% | 16 |
| Search empty result | 900×600 at 100% | 4 |
| Research tag selected | 900×600 at 100% | 4 |
| Dirty retained session | 900×600 at 100% | 4 |

All 564 probed control rectangles in these images were fully visible
and center-reachable. This is not a test of every control/label's paint:
**in the English empty-state image, the secondary Import project…
button shows “Import proje…”**, despite ample central canvas. Its
bounds/text fit and activation were not explicitly probed in this R0;
the visible truncation is a narrowly scoped VUX-3a target, not a claim
that Import is unreachable. The current empty state's fixed/cached
action-row allocation is a candidate cause. Preserve the existing
title/card/table and violet/lavender style; measure the CTA label width
and space in a separate UI-only change, retaining all routes. A large
header/table redesign is not supported by these observations.

The [manifest](VUX0B-DASHBOARD.manifest.json) includes exact source and
patch hashes, the 28 actual geometry records, all 32 PNG and metadata
hashes and the three run-log hashes. Only synthetic geometry and hashes
are committed; raw PNGs and logs remain private in ignored targets.
The synthetic TempDir's path and relative-clock/caret text differ between
runs, so use matched case names, bounds and visual review rather than
asserting identical PNG bytes.

## Reproduce and limitations

From the exact harness or its unchanged test-only integration checkout,
use a fresh private temporary input base and capture directory:

```sh
umask 077
export TMPDIR="$(mktemp -d)"
export REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS
cargo test -p pho-typeset-ui-egui --lib vux0b4_dashboard_geometry_and_interactions -- --nocapture --test-threads=1
cargo clippy -p pho-typeset-ui-egui --all-targets -- -D warnings
mkdir -p target
export VUX0B4_DASHBOARD_PICTURES="$(mktemp -d "$PWD/target/vux0b4-dashboard-pictures-XXXXXX")"
cargo test -p pho-typeset-ui-egui --lib vux0b4_dashboard_pictures -- --ignored --nocapture --test-threads=1
```

The temporary registry uses three visible source-only synthetic projects
(including one archived) and a hidden Trash record; it has no actual
user library/projects, provider, build trust, compiler, external chooser
or import. The suite checks unchanged source and registry bytes except the
expected Resume timestamp refresh, no release/quit or compile worker,
and unchanged dirty session revision. It does not exercise long localized
titles/tags, every empty/table state, all keyboard routes, Windows/macOS
or actual WM/IME/assistive technology. Native acceptance and later
Dashboard UI changes remain separate.
