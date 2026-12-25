# FP3b — external compile: fresh staging, no sibling sweep (R2)

## Scope

The external LaTeX/Typst build path already creates a fresh `.pho-typeset-build-*` TempDir every run. There is no verified reusable generated-file cache to clear in this path. A name prefix, a 24-hour age rule and a writable marker never established ownership of every file within an older directory. Remove the sweep and its now-unused ownership marker; leave every previous or foreign directory alone. Only the current invocation's TempDir participates in its existing normal cleanup. An interrupted process can leave files behind; this is deliberate preservation, not a successful cache deletion.

Settings → Compiler reports this fact as passive EN/VI text. Use the existing Compile/Stop route for a later build; opening Settings does not compile, confirm trust, perform a cleanup preview or delete anything. No new operation, shell invocation, auto build, dependency, permission or change to output publication. Keep the existing last-good PDF and SyncTeX policy; log publication still follows existing build behavior, including failure/cancellation. The experimental retex worker's preamble snapshot and third-party compiler caches are outside this slice.

## Threat check

1. **Untrusted input:** pre-existing build output names, markers (including symlinks), timestamps, directory contents, and another running build. They do not grant deletion authority.
2. **Escape:** no sibling enumeration or recursive removal based on those inputs. The same existing process and output-path checks remain; this does not introduce a general filesystem deletion primitive or claim to harden arbitrary path replacement of a *current* TempDir by a trusted external compiler.
3. **Loss/leak:** preserve source, user data, private/recovery fixtures, other stages, and last-good PDF/SyncTeX; no new telemetry or network. Crash leftovers may accumulate; report honestly instead of guessing ownership. Do not add a cleanup button until a verified owned-artifact design is approved.
4. **Proof:** actual external-build path with synthetic fake latexmk/Typst in isolated temp directories: aged forged markers, symlink markers, unmarked prefix siblings, recent siblings, nested user files, regular file and linked directory; multiple fresh builds with only own stage cleanup; a simultaneously active stage with old mtime survives another build; cancellation and failed output preserve the last-good published PDF/SyncTeX as applicable. Real Settings layout inventory verifies the passive note in both languages. No actual user directory or external toolchain is part of these fixtures.

R2: independent review, standard full gate including cargo-deny, CI, human CODEOWNERS approval and separately recorded native QA still apply. Rollback should preserve the sweep removal: revert the informational UI/doc changes separately if needed; do not restore unsafe automatic deletion. Any future owned cache, deletion preview or cleanup behavior requires a new approved R2 design.
