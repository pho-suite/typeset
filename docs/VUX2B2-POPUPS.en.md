# VUX-2b2: Heading and More popup sizing and Escape

[Tiếng Việt](VUX2B2-POPUPS.vi.md) · [Before](VUX2B1-TOOLBAR.en.md) · [Paired evidence](VUX2B2-POPUPS.manifest.json)

On a 900-point editor workspace, opening **More** used to obscure much of the file tree: its menu rows took roughly 586 points even when the labels were short. The popup now measures its existing translated rows, shortcuts, icon strip and margins. On a wide editor, **Heading** uses 214 points including margins; compact LaTeX **More** uses 294. These are observed extents, not hard-coded targets. The direct toolbar controls, rounded separate panes, command routes and saved documents are unchanged.

Escape after focusing the last menu item returns focus to the same live opener; Enter opens it again. Clicking outside or changing the file/toolbar partition does not redirect focus back to a stale opener.

## Actual local evidence

The runs below exercised source `4e997dc` on PR71's head. After PR71 merged, only the two popup commits were rebased onto `ed282eb`: the complete tree of `90c3af4` equals the exercised tree `838a8eb5c5d7d602572d6111f1c1d10e6cdf1ebf`. The manifest records the original run identities, not fresh post-rebase renders.

| Check | Observed |
| --- | --- |
| Strict popup test, EN/VI | Eight fixtures, eleven popup variants. Outer widths in logical points: Heading 214, compact LaTeX More 294, compact Typst More 262, wide LaTeX More 230. |
| Activation and cancellation | Open by AT action and pointer, focus the actual tail, Escape, then Enter without refocusing; actual viewport bounds, row hits and label/shortcut room checked. One real outside-click case verifies no focus steal. |
| Existing toolbar regression matrix | 80 geometry cases; 160/160 real cancellations returned focus (0/160 in the before evidence); 20/20 exact edits and Undo, including four physical Numbered clicks. Four adaptive toolbar tests also passed, including stale targets. |
| Prior compact checks and static checks | 24 VUX-0a + 120 VUX-0b1 cases; strict workspace Clippy passed. UI inventory was 463 tests, not 463 run in this table. |
| Images and ordinary snapshots | All 32 matched Vulkan cases captured; 32/32 after-metadata records report focus return. All 22 ordinary snapshot-filtered tests passed with updates disabled. No golden files changed. |

The paired manifest verifies plan and synthetic fixtures against the earlier manifest, records each raw image/metadata hash and compares decoded RGBA pixels. Every direct control recorded by the harness has the same bounds and hit area in its pair. Five image pairs were identical; 27 changed. Most noticeably, the narrow menu no longer stretches over the left pane. A wide icon-only LaTeX More had little or no visible change before/after: it was not a 600-point row menu. PNGs and run logs stay private in ignored target directories; the manifest contains hashes and measurements, not user projects.

To repeat the strict user-path test, run `cargo test --locked --offline -p pho-typeset-ui-egui vux2b2_owned_popup_width_and_escape_focus_reopen -- --test-threads=1 --nocapture`. To reproduce the matched geometry and raster matrix with a fresh private output directory, use the commands in the [toolbar baseline](VUX0B-TOOLBAR.en.md). Keep `REQUIRE_SNAPSHOTS=1`, with `UPDATE_SNAPSHOTS` unset.

These are headless evidence and source/disk preservation checks, not native window-manager, IME, screen-reader or performance acceptance. PDF menus, top-level menus and any further toolbar group promotion are separate. The integrated gate, independent review and CI are separate merge requirements.
