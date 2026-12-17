# Secure SDLC and AgentDLC process

**Tiếng Việt:** [SECURE-SDLC.vi.md](SECURE-SDLC.vi.md)

**Updated:** 2026-12-17. How PHO Typeset ensures quality and security for every change, whether
written by a human or an agent. The threat model and abuse cases are in
[SECURITY.en.md](SECURITY.en.md).

## 1. Principles

- Every change goes through the same set of mechanical gates and a review matrix by **risk class**.
- Agents are untrusted contributors: least privilege, never self-approve/merge/publish, must prove
  claims with real command output.
- Independent reviewer: another person or another agent with a clean context, given the diff, not
  the author's conclusions.
- Gates are fail-closed: missing tool or missing evidence stops the change, no guessing.

## 2. Risk class

| Class | Scope | Extra gate |
|---|---|---|
| **R0** | docs, comments, tests, UI cosmetic, i18n | normal gate |
| **R1** | internal engine/UI logic not touching a trust boundary | normal gate + 1 review |
| **R2** | `crates/project`, `crates/build`, `crates/setup`, `crates/tex`, `crates/mcp`, `engine` AI/Git/zip/recovery branches, `comments_store`/`snippets_store`/`settings`/`workspace`, `scripts/`, `.github/` | approved plan, 4-question threat-check, negative/abuse test, independent review, `cargo deny`, human CODEOWNERS |
| **R3** | dependency/rev/SHA-256 manifest, CI/release workflows, signing/release, build permissions or confirmation | human only; separate PR; never mixed with normal changes |

## 3. Secure SDLC — phases

### 3.1. Intake
- Issue/PR states the risk class and the 4 threat-check questions for R2+:
  1. What is the untrusted input?
  2. Can it get outside the project/process/data?
  3. Can the user lose data or leak a secret?
  4. Which test proves it is blocked?

### 3.2. Design
- The invariants in [SECURITY.en.md](SECURITY.en.md) §3 are the design checklist.
- One helper per mechanism: containment in `crates/project`, shared atomic writes, process spawn
  through `build::run`, offsets with explicit units (byte/char).
- New security decisions go into the decision table of [ARCHITECTURE.en.md](ARCHITECTURE.en.md) §7.

### 3.3. Development
- Existing standards: `forbid(unsafe)`, clippy deny `unwrap_used`/`expect_used`, `scripts/ui-check.sh`
  ratchet, strings through `i18n::t`. No new `#[allow]` to dodge a lint; if unavoidable, state why
  in the PR and keep the `#[allow]` count from growing.
- Bug fixes have a regression test reproducing the bug before the fix. Security/boundary bugs add a
  negative test (SECURITY §4).
- Never mix in one PR: dependency pin changes, CI/release changes, loosening trust/sandbox, deleting
  tests.

### 3.4. Verification
- Required gates: `./scripts/ui-check.sh` (raw colours, UI ratchet, i18n, fmt, clippy `-D warnings`,
  `cargo test --workspace`), `python3 -I scripts/check-msrv.py`, `cargo deny check`.
- `./scripts/security-check.sh` bundles the steps above for CI and agents.
- Touching build/CLI: also run `pho-typeset-cli build/diagnose/bib sample/*` when the machine has
  TeX/Typst.
- Fuzzing/property tests for parsers and a coverage floor for R2 crates are future work (not yet on
  in CI).
- A release needs manual smoke on 3 OSes per UI-PLAN P0 (install → open → edit/save → trust/build →
  PDF → quit/reopen), recording OS/package/toolchain.

### 3.5. Release
- `release.yml`: gate runs `security-check.sh`; publishes only when every package job on 3 OSes is
  green.
- Packages include licence/attribution/`THIRD-PARTY-LICENSES.txt` and SHA-256; unsigned/notarized
  status is stated in the release notes. Tags are not edited again.

### 3.6. Operations
- Report security bugs per [`SECURITY.md`](../SECURITY.md): private advisory, acknowledgement
  ≤ 72 hours, fix in a preview ≤ 30 days after confirmation; publish after a fix exists.
- Dependencies/advisories: `cargo deny check` in CI; raising a rev is a separate R3 PR.

### 3.7. Periodic review (quarterly)
- Periodic audit (like PR #81/#82), update [SECURITY.en.md](SECURITY.en.md) §5, check docs match
  code, measure: open HIGH/MEDIUM count, time to close, number of `#[allow]`, R2 crate test
  coverage.

## 4. AgentDLC

### 4.1. 7-step lifecycle

| Step | Who | Work | Gate |
|---|---|---|---|
| 0. Setup | Human | `CLAUDE.md`; least privilege: network when needed, never read/echo secrets, never publish/tag | green session |
| 1. Receive task | Human/agent | Issue/PR states goal, risk class, acceptance, expected files, prohibitions | risk class assigned |
| 2. Plan | Agent | Relevant invariants, tests to add (positive + negative), rollback; R2+ with the 4 threat-check questions | human approval for R2+ |
| 3. Execute | Agent | Small diff, reuse helpers, regression-first, no scope creep, no dep/CI changes | touches only scope |
| 4. Self-check | Agent | Run `./scripts/security-check.sh` + CLI smoke when touching build; paste real output in the PR | all green + evidence |
| 5. Adversarial review | Another agent (clean context) or human | Hunt: byte/char offsets, containment/TOCTOU/symlink/FIFO, atomicity, killing the process tree, caps, i18n, docs sync, new `#[allow]` | 0 HIGH/MEDIUM findings |
| 6. Approve & merge | Human | CODEOWNERS for R2/R3; PR template complete with risk/evidence; commit attribution; squash merge; no auto-merge | R0/R1: 1 review; R2: human + independent; R3: human only |
| 7. After merge | Human/agent | Update docs with the behaviour change, release note, record in `docs/reviews/` if a process failure was found | closing checklist |

### 4.2. Prohibited for agents

- Self-merging, tagging, publishing, changing dependency/rev/CI pins without R3 approval.
- Editing/deleting tests to pass, adding `#[allow]` to dodge lints, turning off the ratchet/colour/
  i18n guards.
- Turning off build-trust confirmation, the `-shell-escape` gate, the retex sandbox, MCP roots or
  size limits.
- Writing keys/secrets into files, logs, commits or prompts sent to external services.
- Running download scripts from the network (`curl | sh`) or building untrusted projects.
- Claiming verification without command output in the PR.

### 4.3. Roles

- **Author agent**: does the task, runs the gates.
- **Reviewer agent**: reads only the diff + description, edits nothing; returns findings with
  file:line and a scenario.
- **Human maintainer**: approves R2/R3, holds merge/tag/advisory rights, runs release smoke.

### 4.4. PR template

Use `.github/pull_request_template.md`: risk class, threat-check, description, command evidence,
docs updated, rollback/monitoring.
