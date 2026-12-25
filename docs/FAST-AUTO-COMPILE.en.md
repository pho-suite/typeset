# FP3c — Fast Auto Compile

[Tiếng Việt](FAST-AUTO-COMPILE.vi.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [Secure SDLC](SECURE-SDLC.en.md)

**Decision, 25 December 2026:** add Fast Auto Compile to the planned local-first product, after FP3. This is an R0 documentation decision, not approval to implement any new build, cache, permission or backend behavior. FP3b remains a separately scoped, explicit generated-cache cleanup and rebuild; this plan does not broaden its deletion authority.

**Goal:** make editing long LaTeX and Typst documents feel responsive by showing the first correct PDF preview of the latest saved revision sooner. Keep full-document correctness, data safety and predictable resource use. A faster page raster is not a faster compiler; a stale or provisional page is never a newly compiled result.

## 1. Existing pipeline (main `23750955b7d5dc1c480c3b1f2976a9d19c291152`)

| Stage | Source and present behavior |
|---|---|
| Edit → save → trigger | `crates/ui-egui/src/lib.rs::{autosave_tick,save,request_build}`: autosave is separately optional and debounced 1.5 s after revision change. Build-on-save is off by default; successful autosave can start compilation only for a trusted project with no unresolved recovery/reference draft. Dirty manual Compile follows the existing confirmation/save flow. |
| Queue/cancel | `crates/engine/src/lib.rs::{start_build_run,poll_build,cancel_build}`: one running job, at most one replaceable latest queued request; new work cancels the running job, and stale reports are not adopted. Stop clears queued work. Audit publication itself under cancellation/races separately; rejecting a report is not proof that its filesystem writes were harmless. |
| External compiler | `crates/build/src/lib.rs::run`: each invocation gets fresh marked staging, intentionally not latexmk's unverified incremental/no-op state. Direct TeX engines use bounded repeated passes and bibliography handling; Typst uses the external CLI. Logs, PDF and available SyncTeX are published through checked paths. |
| Experimental compiler | `crates/tex/src/lib.rs`, `engine::start_build_with_policy`: existing opt-in LaTeX-only retex worker on supported Unix platforms survives builds, preserving its preamble snapshot; downloads disabled and confinement checked. Not default, not a Typst worker and not available on Windows. |
| Preview | `crates/ui-egui/src/{pdf.rs,pdf_pane.rs}`: bounded asynchronous PDF load, accepted PDF/source identity and generation, separately scheduled visible-page and thumbnail rasters; caches retain up to 24 page textures/160 thumbnails, and new accepted generations clear old textures. Existing last-good PDF and freshness indicators stay separate from current file authority. |

These are source observations, not measured compilation timings or cross-platform acceptance.

### Reference behavior (primary documentation reviewed 25 December 2026)

| Product/tool | Documented behavior and lesson for PHO |
|---|---|
| Overleaf | [Recompiling your project](https://docs.overleaf.com/getting-started/recompiling-your-project): Auto Compile recompiles periodically after edits; Fast (draft) can skip images, so draft is a distinct quality mode, not a correct final-PDF speed claim. [Clearing the project cache](https://docs.overleaf.com/troubleshooting-and-support/clearing-the-project-cache): generated auxiliary cache is per user, and clearing alone does not compile. Public [CLSI README](https://github.com/overleaf/overleaf/blob/main/services/clsi/README.md) describes retained per-project compile state; [editor/compile process](https://github.com/overleaf/overleaf/wiki/Editor-and-Compile-Process) describes incremental file-tree synchronization with full-sync fallback. File synchronization and retained aux state are not evidence of changed-page-only TeX compilation, nor a complete description of hosted production. |
| latexmk / LaTeX Workshop | [latexmk official manual](https://tug.ctan.org/support/latexmk/latexmk.pdf) documents continuous preview (`-pvc`), recorder (`.fls`) dependency discovery and rerunning required tools. [LaTeX Workshop build configuration](https://github.com/James-Yu/LaTeX-Workshop/wiki/Compile) has on-change/on-save recipe triggers and recorded dependencies. These inform debounce/dependency validation, not blanket trust of old .aux or an incremental no-op. |
| Typst / Tinymist | [Typst official README](https://github.com/typst/typst/blob/main/README.md) documents `typst watch` and incremental compilation between edits, faster than repeatedly starting a compiler. [Tinymist editor configuration](https://github.com/Myriad-Dreamin/tinymist/blob/main/editors/neovim/Configuration.md) documents on-type refresh and visible-page preview behavior. Evaluate the benefits of retaining computational state separately from prioritizing preview rendering. This does not establish equivalent TeX behavior. |

Take the workflow lessons only: benchmark first, keep the newest valid build, reuse only proven state, and render the visible page promptly. No copied runtime/source, external service, network access, persistent daemon or new backend is approved by this plan; none of these references supplies a PHO benchmark result.

## 2. FAC-0 — instrument and establish the baseline (R0 evidence)

Use only reproducible, locally generated fixtures, no user projects or source, accounts, downloads or private compiler data. Pin generator/seed, engine, packages, fonts, configuration, OS/hardware, cache policy and source hashes. Prepare both LaTeX and Typst projects at **100, 200 and 300 pages**, with chapters, cross-references/numbering, bibliography/citations, deterministic images and representative macros or imports. Fixtures must use supported installed local tools; missing engines are reported, never installed automatically. Run synthetic builds only in a separately approved trusted isolated benchmark environment.

Measure cold first build (new owned cache/worker, report OS cache conditions) and warm edit cycles; one row per engine/size/edit/backend:

- leaf paragraph edit near start/middle/end and rapid successive saves; page reflow;
- preamble/package/macro or Typst preamble/import/setting change;
- citation or bibliography change; image byte change/rename/delete; cross-reference/label change that affects distant pages;
- no-op/manual Compile, Stop/restart, failed build and project switch.

Execute paired runs against the same fixture, hardware and engine using the current fresh-stage path as the baseline. Record individual durations and at least 20 repetitions per timing cell, nearest-rank p50/p95 with n, cancellation/failure counts, peak CPU/RSS, disk use and cache hit/miss/invalidation. Report both cold and warm rather than pooling them. Separate the following timestamps:

1. last edit / successful save of the target revision (record existing debounce separately);
2. scheduling/coalescing delay, worker start and time waiting for prior cancellation;
3. compiler finish and validated artifact acceptance;
4. PDF load/fingerprint, correct visible-page raster and display.

The primary metric is **last edit to first correct displayed preview** for Auto Compile (save-to-preview for manual Compile), for the latest saved revision at the chosen viewport. Report compiler time separately so cache/raster wins cannot be called compiler wins. A cancelled/superseded/failed run is not a zero-time success. Record p50/p95 of actual correctness-qualified runs plus success rate; set explicit performance and resource budgets after R0. Aim for a material warm-edit p50 and p95 improvement without cold regression beyond measured noise; do not promise absolute seconds or benchmark results yet.

## 3. Separately reviewed delivery slices

| Slice / risk | Proposed implementation or evaluation | Required proof / fallback |
|---|---|---|
| FAC-1, R2 | Improve the existing debounce/latest-only scheduling, avoid redundant identical saved-revision requests, keep manual Compile immediate under current checks. No new background writes, no shorter autosave by implication. One running job and one latest pending request; cancel stale work and clear queue on Stop. | Burst saves, dirty/recovery/reference/trust denial, Stop/cancel, failure, close/switch and overlapping requests. Only the newest valid result becomes Current; outdated/failed/cancelled remain distinct. Compare end-to-end p50/p95 to FAC-0. |
| FAC-2, R2 | Prioritize the visible page of the validated new PDF, defer bounded thumbnail/offscreen work. Explore reusing a page raster only when proof includes exact page/content, dependent PDF resources/fonts/images, boxes/rotation, scale/DPI and renderer identity. Prefer current-generation reraster when proof is absent. | Verify page count/index/selection, actual current text/links/annotations/SyncTeX, image changes and reflow, zoom/DPI, stale worker results. Cache hits cannot promote an old PDF or stale interaction map. Preserve PDF size/texture/resource caps. |
| FAC-3, R2 | Investigate a private, application-owned, versioned build-cache namespace per verified project/backend identity, with one active writer lease and fresh isolated output per invocation. Reuse only allowlisted validated generated state after dependency/command proof (including transitive sources, imports/packages, fonts, bibliography/images/config, toolchain/version/options/environment and prior successful generation). Never blindly accept latexmk no-op or import arbitrary user .aux. | Invalid, unknown, incomplete, poisoned, corrupted or cancelled state is a cache miss: perform a real fresh-stage rebuild using existing trust checks. Validated private cache and candidate artifacts must remain distinct; atomic acceptance/rollback. Prove output equivalence to clean build on all edit types, not only text edits. |
| FAC-4, R3 decision | Evaluate a persistent local Typst worker if existing CLI/engine evidence justifies it; evaluate current opt-in retex preamble snapshots against external LaTeX and clean same-engine builds. Benchmark supported platforms, compiler parity, invalidation, lifecycle/confinement, compatibility and licenses before choosing. | Separate approval for new backend/process architecture, dependency/revision, permissions or confirmation changes. No automatic backend switch or reduced sandbox; preserve external clean-build fallback under existing trust. Reject unsupported languages/platforms explicitly. |

FAC-0 → FAC-1 → FAC-2 → FAC-3 → FAC-4, one PR per approved slice with independent reviewer. FAC-1 and FAC-2 can be evaluated separately after baseline; do not ship caching before correctness. This is full-document compilation (TeX may require multiple passes): chapter, numbering or bibliography changes can affect every page. Only renderer work can be page-prioritized without proof of compiler-level equivalence.

## 4. Correctness, security and acceptance

In the benchmark and regression matrix, for every qualifying cached/incremental result also build identical saved bytes/configuration with a **clean same-engine** invocation in private fresh staging. Compare page count/order/boxes, normalized per-page PDF text and positions, actual changed/representative distant-page images/rasters, references/citations/numbering/link targets, relevant SyncTeX and normalized diagnostics with the clean result (ignore only justified nondeterministic metadata, never substantive differences). Failed/inconsistent comparison blocks reuse; use a fresh result or report failure. A successful subprocess alone is not evidence of a correct document.

- Bind each candidate build/result to verified project/root, saved input fingerprint, build request ID and accepted PDF generation. Check again before publication/acceptance; late cancelled/stale/failed jobs cannot replace the last-good PDF, repopulate new-generation textures, or mark an old file exportable as current. Keep last-good readable with explicit stale/error status; preserve accepted bytes and current source/sync/interaction provenance.
- Do not weaken existing trust, dirty/save/recovery/reference gates, shell-escape/compiler confinement, downloads policy, timeouts, explicit user cancellation or extraction/path guards. Do not automatically compile untrusted projects or unresolved drafts; do not save source merely for optimization.
- Bound queue, CPU, resident memory, disk, wall time, PDF loads, raster/texture sizes and cache lifetime; record per-backend resource measurements. Cache ownership and leases must be independently verified, including after crashes/closing, revocation, concurrent same-project windows and external mutations. Unknown entries, directory swaps, symlinks/junctions/hardlinks, missing lease, lock failure or invalid manifests fail closed. Do not delete, overwrite or follow unverified paths; only a separately approved verified-owned cleanup may evict entries. Source, user artifacts, accepted last-good outputs, history/recovery and secrets are not disposable cache.
- R2 threat-check: untrusted inputs are source/dependencies, compiler outputs and cache manifests/paths; possible escapes include external path substitution, stale publication and worker reuse across projects; loss/leak risks include overwritten user content or cache exposure; prove fail-closed behavior with private malformed manifests, traversal/link/swap, concurrent writers, interrupted/poisoned output, stale/cancelled generation and revoked trust tests. Maintain rollback to existing fresh external build/preview behavior.

Each implementation slice needs explicit scope approval, four threat questions, positive/negative tests, independent review, human CODEOWNERS and the unchanged full security/CI gates. Dependency, backend, process/confinement, build permission/confirmation or release changes are separate human-only R3 PRs. Benchmark results and native validation must be reported with exact base/head and limitations; no synthetic result is a three-OS guarantee.
