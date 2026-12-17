## Risk class

<!-- R0 docs/tests/cosmetic · R1 internal logic · R2 security boundary (see docs/SECURE-SDLC.vi.md) · R3 dependency pin/CI/release, human only -->
Risk: R

## What and why

## Threat check (required for R2+)

1. Untrusted input:
2. Can it leave the project / process / data boundary?
3. Could it lose user data or expose a secret?
4. Tests proving it is blocked:

## Evidence

<!-- Paste the real output of `./scripts/security-check.sh` (or ui-check.sh + cargo deny check)
     and any CLI/build smoke you ran. Do not claim a check you did not run. -->

## Docs

- [ ] Behaviour-change docs updated (`docs/ARCHITECTURE.vi.md`, `PRODUCT.vi.md`, `DESIGN-SYSTEM.vi.md`)
- [ ] New security risk or invariant recorded in `docs/SECURITY.vi.md`
- [ ] No new `#[allow]`, no dependency/pin/CI change mixed in without an R3 note

## Rollback / follow-up
