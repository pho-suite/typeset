# VUX-4 Search — R0 synthetic baseline (candidate)

[Tiếng Việt](VUX4-SEARCH-R0.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) · [Current status](ROADMAP-STATUS.en.md)

**R0 test/evidence only, execution pending.** Use the actual project Search panel on main `bc7ec55fd465d6fea681c3c4f3425e0be4f24b99` (PR81), not a painted mock, test-injected report, or alternate editor. Preserve rounded separated panes (6 pt radius, 4 pt gap) and violet/lavender logo palette; no runtime changes. The fixture is a private synthetic project with a generated text PDF, dirty main buffer `🦀 K k kk`, one other source hit, and a bounded 64-row long-list fixture. No user project, provider, compiler, native picker, regex Find/Replace or source write.

## Planned evidence

| Check | Actual entry point and proposed matrix |
|---|---|
| Populated | 28 actual shell cases: 900×600/1024×768 × EN/VI × light/dark × 100/125/150%, plus 1920×1080 @100% EN/VI × light/dark. Literal Unicode case-insensitive whole-word search from the dirty buffer; real grouped counts, AT identities, interaction rectangles/clip and actual text shape/galley observations. |
| Input/navigation | Eight compact/wide @100% EN/VI × light/dark; real pointer rail/search/toggles/result; real AT Focus, arrows, Enter/Space and Option-Space text events without leaking into source; literal query/options invalidate old report; current count checked; hide/reopen query retained; initial tail unavailable/not hittable (actual clip only if measured), physical wheel to the tail then open exact line. Two additional compact no-project disabled cases. |
| Raster | Explicit ignored 32 captures, actual Vulkan renderer; idle, no matches, Unicode dirty/grouped, long scroll tail, no project at 900×600 EN/VI × light/dark @100% (20), populated wide (4), populated 900 at 125/150% (8). Fresh private ignored output with per-image geometry, plan, fixture and logs. No golden updates. |

Distinguish absent or ambiguous AT nodes, AT-only observations (missing widget means unknown hit/clip), actual widget clip, and actual matching text paint. An elided preview is not proof that the full AT name paints. Record opening/reopening AT, live egui and Craft focus separately; keyboard row flow must have actual egui focus. Radius/gap are configured tokens, not measured geometry. Pending is sampled only during post-input polling, not every submission frame; the fixture may complete before Cancel is sampled. No injected running/cancel report or cancellation claim. Retain existing `project_search_controls_counts_and_keyboard_navigation` and underlying Unicode/result safety tests. Full gate, independent review, R1 measured refinement, native WM/IME/AT and broader R2 proposals are separate.
