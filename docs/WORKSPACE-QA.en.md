# Workspace acceptance evidence (W01–W08)

Status: **partial headless QA, not native acceptance**, 2026-12-24. This R0 test/documentation
slice checks the collapsible writing workspace on base `b5545fa` plus the added test harness.
See [UI-PLAN.en.md §10.3](UI-PLAN.en.md#103-collapsible-writing-workspace-2026-12-24-r1).
Vietnamese: [WORKSPACE-QA.vi.md](WORKSPACE-QA.vi.md).

## Recorded run

- Linux headless, offline locked workspace libraries, development test profile, one Cargo job.
  35 targeted tests passed (32 UI, 2 build, 1 engine), 0 failures. The explicitly run ignored
  `workspace_pictures` test also passed (1 test, eight PNGs). This was not the full release gate.
- The two added/expanded tests use temporary copies of the repository's synthetic
  `sample/hello/{main.tex,pho-typeset.toml,sections/method.tex}`, not a user's edited sample,
  open project or desktop screenshots. The render test requires a matching existing ignored
  `sample/hello/main.pdf` (one page, 612×792 pt for this run); both tests disable autosave, assert
  no build trust or dirty document, and check unchanged main-source bytes. No compiler is invoked
  by the new tests. The existing build regression uses a synthetic no-output executable;
  the compiler installation test stops at review/confirmation UI without downloading.
- The new non-ignored `workspace_synthetic_dpi_keeps_localized_editor_and_compile_controls_reachable`
  test runs the EN and VI interfaces at synthetic 1.25/1.50 pixels per point in a 1024×768
  **logical-point** viewport. It asserts the scale, AccessKit bounds of Code, Visual, Compile
  and main.tex tab inside that viewport, and non-overlapping mode controls. This is not a native
  OS scaling test or evidence of speech output, focus traversal through every menu or IME.

## Render inspection

All eight PNGs were opened and visually checked at 1 pixel per point, English, split layout,
Light and Dark. The PDF page, title and body were actually rendered, not a blank loading
rectangle. The existing on-disk/unverified-PDF warning stayed visible in both themes.

| Viewport (pixels) | Light + Dark observations |
|---|---|
| 900×600 | Sidebar, editor and PDF remain separate; compact More and PDF zoom controls visible, Code/Visual and Recompile unobscured. Warning wraps to two lines; PDF fits at 45%, small but contained. Source below line 20 requires normal scrolling. |
| 1024×768 | Same compact editor, tree and outline visible; status bar intact, long source lines wrap within editor; PDF at 50%, warning wraps. |
| 1366×768 | Separate editor/PDF cards, full source through end of document visible, PDF at 78%, page and zoom controls present, unverified warning fits one line. |
| 1920×1080 | Heading/bold/italic and PDF annotation/page controls visible; source and PDF have ample width, document contents visible at 124%. |

No overlapping cards or cut-off visible top/status controls observed in these eight static
views. This does not prove all popup/menu contents accessible, transitions/clamping during
resize, or native Vietnamese glyph shaping and multi-page performance. PNGs are local QA
artifacts in an ignored `target/dot-workspace-qa-pictures.*` directory, named
`workspace-<width>x<height>-<light|dark>.png`, not golden snapshots or committed binaries.

To reproduce from a developer checkout, provide the matching built **synthetic** sample PDF
first (no compiler trust/download is implied) and a working headless wgpu renderer. Use a fresh
ignored output directory, never an open project directory:

```sh
cargo test --offline --locked -j1 --workspace --lib -- workspace_synthetic_dpi_keeps_localized_editor_and_compile_controls_reachable
mkdir -p "$PWD/target"
out=$(mktemp -d "$PWD/target/dot-workspace-qa-pictures.XXXXXX") || exit 1
WORKSPACE_PICTURES="$out" REQUIRE_SNAPSHOTS=1 cargo test --offline --locked -j1 --workspace --lib -- workspace_pictures --ignored --nocapture
```

## W01–W08 coverage and remaining manual steps

All named automated tests below were in the 35-test successful targeted run.
Unless noted, the tests are in `crates/ui-egui/src/tests.rs` (`pdf.rs`,
`pdf_pane.rs` and `workspace.rs` are in the same crate). They cover discrete invariants;
none of W01–W08 is signed off end to end on a native desktop.

| Case | Headless/automated evidence | Native/manual acceptance still open |
|---|---|---|
| W01 — split and remembered sizes | `dragging_the_sidebar_closed_keeps_its_width_for_reopening` uses pointer drag and 1300→900→1300 viewport; `project_workspace_does_not_replace_global_layout_defaults`, `workspace_reopens_tabs_active_caret_layout_without_restoring_trust_or_source_text`; static renders above. | Start fresh project, drag both dividers, shrink then enlarge window; editor not covered, preferred widths not overwritten by the clamp. |
| W02 — collapse/reopen, preserve tabs | `hidden_splitters_keep_restore_pending_until_each_panel_is_shown`, `collapsed_edge_handles_restore_the_current_projects_preferred_widths` (two panels, AccessKit edge action), `workspace_preserves_closed_main_tab_order_and_per_tab_positions`, `workspace_active_tab_beyond_limit_and_recovery_caret_are_preserved`. | Pull sidebar closed then reopen via rail; double-click PDF divider and collapsed edge, drag out again; both handles usable, no tab/order/text/reading-position change. |
| W03 — tree/outline divider | `workspace.rs::splitter_sizes_roundtrip_and_old_snapshots_use_defaults`, `outline_and_breadcrumbs_follow_the_cursor`; split tree and outline visible in renders. | Drag ratio, hide/reopen outline, switch projects and return; verify independent scroll and Reset layout ≈55% tree. |
| W04 — Focus and Escape priority | `focus_mode_is_temporary_and_show_log_reopens_a_collapsed_preview`, `ctrl_k_opens_the_palette_without_editing_the_focused_editor`, `escape_dismisses_host_dialogs`, `pdf.rs::pdf_find_bar_closes_on_escape_and_resets_search`. | Type in Focus, open Find, Escape twice; repeat with Vim, palette and dialogs. Top overlay must consume Escape first; no unwanted source edit/build. |
| W05 — PDF reading/zoom/resize | `pdf.rs::manual_zoom_validates_percent_and_disables_fitting_even_at_current_scale` (comma decimal/125, NaN/401 rejected), `workspace_pdf_view_waits_for_pages_and_clamps_page_after_load`, `deferred_workspace_page_keeps_zoom_and_fit_changed_before_load` (synthetic page dimensions), `narrow_pdf_zoom_menu_scrolls_to_the_last_preset`; one-page `pdf_zoomed_in_stays_inside_its_card` and `pdf_at_400_percent_respects_the_texture_size_limit`; `unsaved_edits_mark_the_built_pdf_outdated_and_block_sync`, `an_adopted_pdf_is_unverified_and_export_asks_first`, `a_session_pdf_becomes_outdated_when_its_source_changes`. | Actual multi-page PDF, 87.5/125%, invalid values, fit height/page, resize then retain reading page; measure drag/scroll latency and check no stale renders. One-page captures and synthetic page dimensions cannot establish this. |
| W06 — return to log/PDF and build controls | Focus test above, `problems_view_shows_an_empty_state_and_switches_to_the_raw_log`, `pdf_pane.rs::log_search_marks_every_match_ignoring_case`. | Editor-only → Show Log shortcut, open exact diagnostic file/line, return PDF; Stop remains visible/reachable during a live authorized build. |
| W07 — trust/import/compiler failure | `painted_toolbar_controls_answer_accesskit_clicks`, `overleaf_shortcuts_format_and_compile`, `rejected_build_keeps_existing_build_fingerprint`, `install_compilers_lists_then_confirms_with_the_exact_download`, engine `zip_import_writes_a_fresh_project_and_refuses_an_existing_folder`, build `reports_no_engine`, `no_output_cannot_reuse_a_previous_build`. | Fresh untrusted project and ZIP import on desktop, explicit build confirmation, failed compiler/fix and retry; missing engine guidance and last successful PDF retained. No auto-build or download. |
| W08 — resolutions, locale, access | Eight inspected renders; new four-case synthetic scale/locale bounds test; `compact_toolbar_heading_is_accessible_and_formats_source`, `dialogs_raise_no_id_clash_on_their_first_frames`, `pdf.rs::pdf_pages_and_thumbnails_expose_accessible_names`. | All target sizes/themes in EN/VI at native 100/125/150% scaling; mouse, Tab/keyboard, long menus, Vietnamese IME (fcitx5/IBus Telex), real Orca/NVDA/VoiceOver. Confirm typography, popup containment and focus, not merely named AccessKit nodes. |

Separate release blockers still require the clean-machine install smoke and real
crash/reopen/autosave/recovery acceptance in UI Plan §1.2. This record neither closes them
nor authorizes installations, compilation, system setting changes, or access to real user data.

## Supplemental multi-page headless QA (W05)

The initial two explicitly ignored `workspace_multipage_pdf_*` tests in
`crates/ui-egui/src/pdf/multipage_qa.rs` require a working offscreen wgpu renderer, the
matching existing synthetic sample PDF and a four-page repeat of that PDF. This is
an additional test/report, **not native W05 acceptance**. No compiler, download,
real desktop window, new dependency or user project is involved. The four pages
are actual parsed/rasterized pages, but all have the same content and dimensions;
this is not a large or varied PDF corpus. The tests use a temporary project copy,
autosave off, untrusted adopted PDF (must remain Unverified), and unchanged bytes
for all copied source/config files. PNGs are no-clobber local ignored artifacts,
not new baselines.

To reproduce, first provide the existing matching synthetic `sample/hello/main.pdf`
(one page, not an arbitrary user's PDF). With `pdfunite` already available, run:

```sh
mkdir -p "$PWD/target"
out=$(mktemp -d "$PWD/target/dot-multipage-qa.XXXXXX") || exit 1
sample="$PWD/sample/hello/main.pdf"
pdfunite "$sample" "$sample" "$sample" "$sample" "$out/repeated-sample.pdf" || exit 1
WORKSPACE_MULTIPAGE_PDF="$out/repeated-sample.pdf" \
WORKSPACE_MULTIPAGE_PICTURES="$out" REQUIRE_SNAPSHOTS=1 \
  cargo test --offline --locked -j1 --workspace --lib -- workspace_multipage_pdf_ --ignored --nocapture --test-threads=1
```

The opt-in tests assert a real current page raster, 87.5% and 125% scales, valid
page navigation including toolbar clicks, warm 100% wheel traversal through at
least three pages, and replacement by the one-page PDF without reusing a delayed
old-generation worker reply. They also request fit-width/height/page at page 3,
resize the synthetic viewport from 1920×1080 through 900×600 and back, and send an
actual pointer drag to the right splitter, checking raster reuse during the drag
and recording reading-page changes. A failed reading-position assertion is a QA
finding, not a reason to waive the requirement. No production code changes were
part of the initial R0 test slice.

The local timing report gives the median, p95 and maximum of UI harness steps and
separately of offscreen render/readback. Neither includes native compositor
presentation, and a development-profile report is not the release-frame budget
from UI Plan §5. Capture the machine/profile and concrete outcomes with any report;
never treat a passing ignored test or a static image as proof of native scroll
latency, preservation of an arbitrary reading position, OS scaling, IME or AT.

### Recorded initial result (2026-12-24)

On pop-os Linux x86_64 (AMD Ryzen 5 5600H, Rust 1.99.1, optimized development
profile with debug info/incremental disabled), base `e861728` plus the test-only
harness: **1 pass, 1 fail** in 5.67 s (workspace-library filter, no other tests
run). The source/config copy matched the repository's synthetic sample; `pdfunite`
24.02.0 combined the 110,064-byte one-page fixture into a 464,079-byte four-page
PDF, each page 612×792 pt. Neither compiler nor native window ran. Inputs were at
synthetic 60 Hz and 1 pixel/point, Light/EN; kittest disables scroll animations.

- **PASS `workspace_multipage_pdf_navigation_raster_and_stale_generation`:**
  all four pages rendered; 87.5/125% real textures, previous/next toolbar clicks,
  wheel traversal across pages 1–4 at warm 100%; one-page replacement cleared
  prior page/texture state and ignored the intentionally delayed old-generation
  raster before the current-generation worker barrier. The first fitted-page
  texture became ready in 223.72 ms, including harness creation and settling,
  not native presentation. Source/config bytes unchanged; no build trust/dirty
  source and the adopted PDF remained unverified throughout.
- **FAIL `workspace_multipage_pdf_fit_resize_and_drag`:** after choosing page 3,
  fit-width, fit-height and fit-page all moved to page 4 when shrinking from
  1920×1080 to 900×600, then to page 2 on restoring 1920×1080. Dragging the
  right divider (PDF width 794→650 logical points) did reuse the old raster scale
  while held, but the reading page moved 3→4 and stayed on 4 after release. This
  is a reproducible W05 reading-position regression, not a renderer/test setup
  failure. The final assertion intentionally remains strict. The resize changes
  the fitted scale while keeping an absolute vertical scroll offset; that is a
  candidate cause for a separate product fix, not patched in this R0 slice.

| Local headless observation | Samples | Median (ms) | p95 (ms) | Max (ms) |
|---|---:|---:|---:|---:|
| Warm 100% wheel, UI step | 30 | 3.22 | 3.90 | 3.95 |
| Warm 100% wheel, render/readback | 30 | 53.04 | 59.35 | 59.79 |
| Actual splitter drag, UI step | 12 | 3.71 | 4.30 | 4.30 |
| Actual splitter drag, render/readback | 12 | 52.37 | 62.87 | 62.87 |

All 12 PNGs were visually inspected. The sample text is genuinely rasterized;
wide views visibly show page 2/4 after the resize and 4/4 after the drag, while
narrow views show page label 4 and the compact toolbar. The separate editor/PDF
cards and on-disk/unverified warning remain visible. Fit-height at the narrow
width is horizontally clipped inside its own scrollable card (not painted over
the editor). The repeated sample's internal printed page number is always 1;
use the viewer's page box/labels and the test's `current_page`, not that printed
number, for evidence. The one-page replacement displays 1/1. No general
performance budget, native W05, clean-install, IME, or accessibility sign-off is
claimed. The initial `run.log` and `multipage-*.png` (including the failed case)
remain in ignored `target/dot-multipage-qa.*` for inspection. No current package
artifact was smoke-tested: the cached release binary predates this base.

### R1 reading-anchor fix and repeat (same machine/fixture)

The narrow PDF fix retains the last measured page rectangles, drawn scroll offset,
viewport and fitted scale; when fitted geometry changes, it maps the reading point
on the actual paper into the new scale, preserving fixed gaps and the preceding
pages' individual heights. End-of-frame deliberate scrolling is included rather
than undone. The one-frame scroll adjustment is clamped to the valid extent;
explicit page jumps, pending workspace/load offsets and manual zoom keep their
own paths. Steady geometry does not force scroll, and load/clear discard the old
geometry without changing raster-generation checks. For mixed page heights a page
containing the viewport centre wins (in a gap, use the nearest edge).

After the fix, the unchanged first two opt-in tests and a third relative-anchor
regression all **passed (3/3, 6.10 s)** on the same synthetic four-page PDF. For all
three fit modes, the original page 3→4→2 failure is now **3→3→3**, and the actual
794→650-point divider drag is **3→3→3** with raster scale reuse. The third test
checks a non-centred page-local reading point across repeated resizes (within four
PDF points for pixel rounding), real wheel scrolling afterwards without snapping
back, and same-frame explicit jumps plus resize at the first/last page boundaries.
The original stale-generation/nav/zoom test still passes. The additional focused
`cargo test --offline --locked -j1 --workspace --lib -- pdf --test-threads=1`
run passed 39 tests (37 UI including the new mixed-height/scroll-offset/clamp unit
case, and two pre-existing build tests matched by `pdf`; those use installed
pdfLaTeX/bibliography tools only on their own temporary fixtures). The three new
opt-in tests remained ignored in that run. The multi-page test harness itself
still runs no compiler, changes no copied source/config bytes and does not grant
build trust. No network/download or native GUI is involved in either test run.

| Local headless repeat | Samples | Median (ms) | p95 (ms) | Max (ms) |
|---|---:|---:|---:|---:|
| Warm 100% wheel, UI step | 30 | 2.78 | 3.18 | 3.52 |
| Warm 100% wheel, render/readback | 30 | 49.22 | 50.97 | 51.25 |
| Actual splitter drag, UI step | 12 | 3.57 | 4.32 | 4.32 |
| Actual splitter drag, render/readback | 12 | 49.24 | 54.49 | 54.49 |

Fitted texture readiness was 218.52 ms with harness creation/settling. All 13
new PNGs were opened: the wide-fit page box now shows 3/4, narrow captures show
page label 3, and the drag-release image shows 3/4 with the two cards separated;
the one-page replacement still shows 1/1 and first-page boundary 1/4. The
unverified warning remains visible. The original failure artifacts/log are retained
separately; the rerun is in ignored `target/dot-multipage-qa-r1.*`, including
`pdf-regressions.log`, `multipage.log` and PNGs. These are development-profile,
headless measurements, not evidence of universal performance improvement or the
native release-frame budget. End-to-end W05 and the native acceptance matrix
above remain open.
