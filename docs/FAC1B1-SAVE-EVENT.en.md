# FAC1b1 — verified Save event, one automatic request (R2)

[Tiếng Việt](FAC1B1-SAVE-EVENT.vi.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.en.md) · [FAC1a publication](FAC1A-BUILD-PUBLICATION.en.md) · [Secure SDLC](SECURE-SDLC.en.md)

## Scope

The existing checked Save/Save All/native-path autosave operation returns its actual successful write count to the in-process GUI. Only a positive, completed checked write (including its existing recovery checkpoint) can issue a one-use notification. No-op, partial/error and reference Save do not issue automatic notifications; existing returned errors, history/recovery behavior, manual holds and public JSON/ordinary Rust Save return shapes remain unchanged.

A receipt is an opaque, non-recycled live object with its actual Autosave or Explicit origin, project activation, root/main and post-save revision. Only that exact current receipt can be consumed; an older token cannot retire a newer one. Source/session invalidation, another actual Save operation or build ownership retirement discards an unused receipt. Consume before build planning, F01 sampling, cancellation or dispatch, even if the route is blocked. Distinct positive Save operations remain distinct even if their bytes or F01 sample match (including unavailable samples).

The Save-triggered route checks the existing automatic setting, lifecycle, exact manual Save exclusions, A5 held-dirty/batch, local-reference/cleanup and pending recovery/review state. A recovery draft left unopened by Later does not prevent unrelated ordinary autosave, but that Save cannot trigger automatic Compile while recovery remains pending. If a checked review source Save succeeds and its metadata finalization remains pending, do not automatically Compile. Clean nonmain preview holds alone still allow unrelated configured automatic builds. Autosave keeps its existing 1.5 s edit debounce and trust/clean-buffer policy. Explicit Save preserves the existing dirty/Trust/retex confirmation route where otherwise eligible, and a deliberate user-confirmed/manual Compile is always a fresh action under existing checks; no new debounce, backend, retry, implicit save or trust change.

## Threat check

1. **Inputs:** a verified Save result, stale/repeated notification, project activation/revision, pending recovery/held edits, reference and review completion.
2. **Boundary:** typed private-in-practice Rust receipt from the actual successful checked write, exact live identity and one-use consumption; no new command/JSON/MCP route and no arbitrary content or new write authority.
3. **Loss/leak:** do not accidentally cancel/restart a build, promote stale fingerprint evidence, publish a held source, dispatch after partial Save or treat a failed metadata finalization as automatic authority. Keep existing explicit user confirmations and manual Compile.
4. **Proof:** synthetic checked Save/Auto/manual routes, partial prefix/conflict, real pending recovery Later, same-byte distinct Save, stale/replayed event, project reopen and actual existing fake owner/Stop, plus validated UI command-boundary fake (no real compiler/provider).

## Evidence and limits

Diagnostic-only baseline `06022b7f7d559b20c81a610186b485116ace103b` on actual FAC1a-merged main `8d1eec518a4501d6b49909e2bdb9dbd793c2d76a`: 6 executed, 5 passed, 1 intended failed, raw101, no forbidden Toolchain lookup/invocation observed. The sole red assertion was an **attempted early build() route** (1 instead of 0) after unrelated checked autosave and a pending recovery draft preserved through Later. The five positive cases show existing debounce/no-op behavior, distinct actual same-byte write, partial Save All refusal and manual/interactive confirmation. This is not proof of an actual backend dispatch, duplicate runtime notification, compiler speedup, native acceptance or full output correctness.

The correction needs exact focused tests, strict/full security gate, independent review and official CI. Receipt identity deduplicates only the same Save notification; it is not source/dependency attestation or a guarantee that an active worker saw an immutable saved project. FAC1b2 known saved-mutation ownership (including changes without a new request), FAC1b3 request-specific F01 evidence, FAC2–5 and the 100/200/300-page benchmark/native acceptance remain separate. No new dependencies, permission, backend or network.
