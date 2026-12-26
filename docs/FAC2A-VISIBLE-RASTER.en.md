# FAC2a — Visible-first raster demand (R2)

[Tiếng Việt](FAC2A-VISIBLE-RASTER.vi.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.en.md) · [Secure SDLC](SECURE-SDLC.en.md)

## Scope

Prioritize rasters of the already accepted complete PDF. One actual root frame collects reading-page geometry and the synchronous Presenter, then replaces the latest bounded render demand. The paper at the reading center and Presenter are primary; other actually visible pages come before the retained near-page fringe and visible thumbnails. Keep at most 32 selected keys (including no more than the existing 24 full-page texture slots); the 160-thumbnail cache and existing two-result channel remain bounded. A stable wanted key keeps its ticket. Removing or replacing a key revokes that ticket; even reintroducing the identical key uses a new ticket. Selected visible cached pages are protected from eviction by lower-priority raster arrivals.

The existing single worker checks pending load/clear/cancel control before picking another eligible ticket. Validate the accepted generation and exact live ticket before and after rasterization and before uploading any result or applying a normal render error. A completed obsolete raster may still occupy the bounded result transport, but cannot upload, retire a newer ticket, or poison the new view. One in-progress renderer call may finish; this is cooperative selection and rejection, not preemption inside the PDF backend. No guarantee that thumbnails finish during endless viewport changes.

Keep the renderer's existing side/area caps and each requesting surface's actual texture cap (minimum for shared keys). Reject invalid geometry before allocating through the renderer; recheck dimensions, checked RGBA byte length and the receiving surface's limit before upload. Ordinary rendering errors are local to the failed wanted key rather than a global blocker. A failed ticket does not rerender every frame; a new demand after deliberate invalidation can retry.

The pinned renderer contract requires discarding the parser after `BackendPanic`. Retire that accepted decoder generation, even if the particular ticket has become obsolete within it; preserve already accepted pixels where still available and show the renderer-retired cue. A stale fatal result must not retire a different generation. Explicit Retry PDF preview uses the existing checked-file load when publication is not tainted and no load is pending. No automatic fallback or reload. A fresh verified acceptance resets renderer retirement. Rendering failure does not itself revoke the independent file/Saved PDF/F01 authority.

## Threat check

1. **Inputs:** checked PDF decoder, current view geometry and GPU limit, queued work, obsolete/invalid raster replies and backend failure.
2. **Boundary:** exact accepted generation and un-reused live ticket, bounded queue and cache entries, renderer and texture geometry/byte checks. Load checks and accepted-file authority remain unchanged.
3. **Loss/leak:** old pixels and current text/link/selection/annotation/SyncTeX/export authority remain separate; invalid raster work cannot promote a file, alter a source, or resurrect revoked demand. No new dependency, provider, backend, permissions, filesystem cache or network.
4. **Proof:** real synthetic multipage geometry and bounded actual worker raster replies, scope-specific barriers for live selection/ABA/obsolete completion, latest control, Presenter/reading/hidden frame collection, fatal retirement and explicit checked recovery, limits and existing FAC1a/Presenter/preview interaction regressions.

## Evidence and limits

Historical test-only diagnostic `5697b7be3407adea1a21124d8b03ce934f1ec669` on actual FAC1a-merged main `8d1eec518a4501d6b49909e2bdb9dbd793c2d76a`: isolated synthetic Linux run completed compilation and executed five tests, raw exit 101, one actual current raster positive, four intended final failures, zero ignored. The observed order put thumbnails and an earlier offscreen fringe ahead of the visible reading page. An actual obsolete same-generation zoom raster uploaded, and a real bounded output-limit error from an obsolete zoom poisoned the new view. No known TeX/Typst compiler invocation was observed in the scoped diagnostic. These are measured baseline defects, not correction or speed validation.

The correction requires exact focused and unchanged full security gates, independent review and official CI. The tests exercise actual synthetic renderer/geometry and not native desktop/DPI hardware, full PDF equivalence or a performance benchmark. Full PDF load and text extraction still happen before acceptance. No cross-generation or changed-page raster reuse, disk cache, compiler or autosave acceleration, partial compilation, backend or dependency change. FAC2b same-generation exact-scale cache retention and any stronger reuse proof, FAC1b/3–5, the 100/200/300-page matrix and native acceptance remain separate.
