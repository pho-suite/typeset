# FAC3 R0 — Build cache evaluation and fresh fallback

[Tiếng Việt](FAC3-R0-CACHE-EVALUATION.vi.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.en.md) · [Secure SDLC](SECURE-SDLC.en.md)

## Scope and measured evidence

This is a test-only feasibility result, not a cache implementation. The external builder still creates a fresh owned stage for every invocation; no compiler, dependency, configuration, permission, publication or source-save behavior is changed. Do not promote a prior PDF or import user auxiliary files as a cache benefit.

Historical exact source `4518dae8fcc559f4bea78df467ef0b6cc666b5d1` on actual FAC2a-merged main `cadaea60a94fb4be4a7b8afd464c5c2347080f53`: one isolated Linux synthetic test, **1 passed, 0 failed, 0 ignored**, raw exit 0. The existing `build::run` used one explicitly supplied fake direct engine; the test never discovered or invoked a known TeX/Typst compiler. The fake writes tiny auxiliary and semantic marker files in the owned stage. Marker bytes are not renderable PDFs.

| Case | Initial auxiliary state | Observed stable branch |
|---|---|---|
| Actual fresh builder, fixture V0 | Missing | A, pass 2 |
| Actual fresh builder, changed fixture V1 | Missing | B, pass 2 |
| Separate fake simulation, identical V1 (clean control) | Missing | B, passes 1 and 2 |
| Separate fake simulation, identical V1 | Exact prior generated A seed | A, passes 1 and 2 |

The two simulations use the same fake executable, working directory and non-stage argument vector and explicit environment as the actual direct build, with separate owned stages. The clean control matches the actual fresh builder. Each simulation exits zero twice, repeats its exact branch auxiliary and marker bytes and emits no rerun warning; yet the two stable outcomes differ on the same V1 bytes. Prior auxiliary and unrelated sibling markers and source bytes remain unchanged; the simulated marker never publishes. See `crates/build/src/fac3_r0.rs`, test `fac3_r0_stable_seeded_simulation_is_not_clean_equivalence`.

This is a controlled logical counterexample: stability and success alone do not prove equivalence to a clean build. It does not establish the behavior of real TeX, prove that real tools only read their stage, quantify hit rate or claim that caching speeds up compilation.

## Eligibility and fallback

The direct engine's existing bounded pass convergence is not a dependency proof. The trusted external plan may use latexmk configuration and environment; F01's source fingerprint is freshness evidence, not an authenticated complete dependency snapshot. A recorder file alone cannot establish completeness for dynamic reads, absent/new lookup candidates, system packages/fonts, environment, time or subprocesses.

The existing fresh-build path is therefore the fallback and remains the only external build path. Any later cache proposal must bind verified project/main/backend and active request, exact saved input and dependency evidence, executable/toolchain identity and effective command/options/environment, and separately owned allowlisted generated state to a fresh invocation. Never accept latexmk's no-op, old PDF/SyncTeX/log, arbitrary user auxiliary files or unverified manifests as a successful current result. Unknown, changed, incomplete, invalid, cancelled or failed evidence is a cache miss; preserve trust, dirty/recovery/reference gates, cancellation and current Session publication. A per-Session private seed, if justified later, is not a persistent shared disk cache or a new backend permission.

## Next evaluation — NOT_RUN

A real same-engine synthetic feasibility study requires separate scope and review. Use equivalent saved bytes and effective configuration in independently owned fresh and hypothetical seeded stages, with complete checked dependency/command evidence. For each qualifying paired result, compare page count/order/boxes, normalized PDF text and positions, changed and representative distant-page rasters, citations/references/numbering/links, SyncTeX and normalized diagnostics. Ignore only explicitly justified nondeterministic metadata, not semantic differences.

The matrix must include leaf edits and reflow, preamble/package/import changes, bibliography and cross-references, image/font changes, missing/new dependency lookup, tool/options/environment and configuration changes, cancellation/failure, project switch and concurrent owners. Unknown or unequal outcomes stay fresh-only. Measure correctness-qualified cold/warm timings and resources against FAC0 separately before proposing reuse. No real same-engine equivalence, performance matrix, eligible runtime reuse, native acceptance or persistent cache has been run or established by this R0 test.

The test-only inputs are owned synthetic source/state and fake process receipts; the boundary is the existing fresh builder versus an isolated hypothetical seed, with no new product authority. The loss risk evaluated is incorrect output from treating convergence as proof. Malformed, substituted, stale or otherwise unverified real cache ownership/dependencies and runtime result acceptance still require separate negative and positive proof. No runtime cache, backend, dependency or permission change is approved by this evaluation.
