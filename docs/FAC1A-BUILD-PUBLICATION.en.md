# FAC1a — Session-owned build publication (R2)

[Tiếng Việt](FAC1A-BUILD-PUBLICATION.vi.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.en.md) · [Secure SDLC](SECURE-SDLC.en.md)

## Scope

FAC1a is request-lifecycle correctness for one Session, not full saved-input attestation or a compiler speed improvement. Preserve the existing one running job and one replaceable latest queued request, trusted Compile/Stop flow, backend/toolchain choices, explicit manual compile, dirty/recovery/reference/A5 holds and 1.5 second autosave debounce.

The immutable requested plan is tied to a non-recycled request ID and exact project activation (including reopen), checked root/main and output paths. The active spawn may create a missing checked output directory; a revoked request has no new canonical-publication authority. The external and retex workers redirect only managed artifact paths to a new owned private outer stage. Existing external fresh inner staging, compiler invocation and its cleanup remain unchanged. Standalone build::run, CLI, FAC0 and template rendering are not changed into Session-owned publication.

The completed worker seals the actual known artifact identities and parses SyncTeX from the held private file on the worker. Only the current Session poll may publish after verifying the exact active request, checked project/root/main/parent, staging and canonical destination receipts. Stop, supersession, project switch/reopen and Session drop reject unpublished candidates and obsolete progress. A valid commit already accepted before Stop remains valid. A current unsuccessful compiler may publish its own diagnostic logs, never its PDF/SyncTeX; absent/malformed SyncTeX cannot carry the prior index into a new PDF.

Publish checked sidecars before PDF-last, then recheck all moved receipts with fresh post-move metadata and retained prior PDF/SyncTeX receipts before applying success. An observed prior canonical root/parent/PDF/SyncTeX mismatch or uncertain partial publication invalidates current artifact authority until verified success or a new project activation. Clear engine SyncTeX and symbol authority and prevent UI pending loads, current export/sync/analysis/annotation/Presenter authority from treating uncertain bytes as Current. Already accepted previous pixels may remain visible as explicitly stale; source findings and user drafts remain distinct from prior PDF findings. An ordinary failed compile/private-stage failure with still-verified prior PDF/SyncTeX is not itself a partial-publication failure.

Outer-stage cleanup inspects only bounded expected entries, unlinks only checked owned regular artifacts and removes only an empty checked stage; preserve unknown, incomplete or identity-mismatched stages. No sibling sweep or cache deletion.

## Threat check

1. **Inputs:** source/project/backend options, compiler output files/metadata, queued and obsolete results/progress, path substitutions and incomplete publication.
2. **Boundary:** reject wrong root/main/activation/owner, non-regular or observed substituted artifact/parent/stage/destination receipts, including known aliases and hardlinks where supported. Exclusive creation for expected absent destinations; checked replacement and immediate/final receipt comparisons. Worker outputs remain private until owner poll.
3. **Loss/leak:** avoid overwriting prior canonical PDF/log/BLG/SyncTeX by a revoked worker; preserve verified previous bytes where possible, fail visibly and revoke current authority if partial or uncertain. Never delete an unknown staging tree. No new dependency, provider, backend, network, source mutation or permission.
4. **Proof:** deterministic synthetic actual external worker-to-Session handoff (fixed marker PDF/log/BLG, valid gzip SyncTeX) and typed retex candidate fixtures, with current vs stale progress, pending completion before Stop/drop/switch/reopen, latest queued owner, substitutions and partial failure before/after PDF-last, missing/malformed SyncTeX and UI stale-authority tests.

## Evidence and limits

Historical diagnostic baseline: test-only `9c4736443c8253cff92a6194eee314d249559a77` on actual A5 main `f6d4ac860b96125a03accc73a05c3156d8b88c15` before Presenter #113. Exact isolated offline Linux fake-only run exited 101 after successful compilation: 11 executed, 2 positive passed, 9 intended failed, 0 ignored. Six artifact-byte failures show all four canonical outputs replaced before owner acceptance/revocation (including gzip page1→page2); three failures show obsolete progress instead of no progress. The test patch rebased byte-identically on Presenter-merged main `d9c521e9ebe6fc3b8c78b8d55fe7ae1beab13bcc`. These are measured baseline regressions, **not** implementation validation.

The correction requires exact integrated focused regression results, unchanged full security gate, independent review and official CI. Synthetic marker PDF/SyncTeX fixtures are not real compiler, native desktop, renderer equivalence, large-document or performance evidence.

This is not a race-proof sandbox for arbitrary trusted external compiler scripts, cryptographic source/dependency attestation, compare-and-swap against arbitrary noncooperating same-UID filesystem mutations, cross-process writer lease, atomic multi-file transaction, or crash rollback. A final observed mismatch may mean the new PDF is on disk but is not accepted as current. A private stage may deliberately remain if its identity or contents cannot be verified. Existing F01 freshness sampling still permits manual compile with unavailable evidence, without declaring Current. FAC1b saved-input generation/dedupe (including saved changes with no new request), FAC2–FAC5, the 100/200/300-page matrix, benchmark budgets and native acceptance remain separate. Reverting this slice would reopen its observed Session publication defect; do not silently fall back to worker canonical writes.
