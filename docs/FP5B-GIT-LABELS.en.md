# FP5b — accurate Git dialog copy (R1)

[Tiếng Việt](FP5B-GIT-LABELS.vi.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md)

The existing Git dialog should not say that creating a repository changes no
files, or that PHO Typeset does not push when a separate explicit Push action
already exists. The existing File → Project tools → Version control… leaf
continues into the same **Git version control** dialog. It now says that
creating a repository initializes local `.git` metadata and Commit records
staged changes, while Fetch, Push and remote branch deletion are separately
confirmed network actions. The existing machine-credential details remain in
the explicit confirmations and forge-request preview.

No action, enabled predicate, confirmation, Git/forge subprocess, worker,
scope, trust rule, repository metadata schema, project setting, dependency,
menu leaf, 22 public palette IDs or JSON route is changed. There is no automatic
open, refresh, init, staging, commit, fetch or push. The existing local status
inspection is **not** hardened by this copy change; arbitrary repository/Git
configuration, stale target ownership, resource bounds and safe local read
behavior require a separately approved R2. No claim of isolation from arbitrary
configured helpers, hooks or lazy network access is made here.

Regression: actual File menu, Project tools submenu, AccessKit Version control
activation and Escape dismissal at 1920×1080, EN/VI, light/dark. An isolated
Unix child has fake-only PATH and disposable project/state, covering unavailable
Git, non-repository and a simulated repository with local refs and forge
availability. It checks localized passive copy and existing enabled/disabled
controls; exact inspection-only argv/cwd are recorded (including fake CLI
version checks), no real Git/forge, mutation or network button is invoked.
Source, buffers/revision, accepted PDF, recovery/test settings and fixture bytes
are preserved. Opening an ordinary project or menu and dismissing the modal
must not add CLI invocations. This is neither native AT/IME/WM nor real Git or
remote-operation acceptance, and does not claim compact/raster evidence.

Actual result on source/test commit `3e84ef61503d7d174d7faa1254b84b30b539d7d3`:
1/1 outer test, 3/3 isolated children and **12/12** actual menu→dialog→Escape
flows. The fake log records **84** inspection-only invocations (8 unavailable,
12 non-repository, 64 simulated repository), with exact argv/cwd and no further
calls on ordinary project opening, menu browsing or dismissal. The first
candidate's test-only text oracle omitted AccessKit value; the corrected oracle
uses accessible name or value, with production copy unchanged. The test ran
with private home/XDG, no network and no GPU; outer exit was 0. Targeted log
SHA-256: `e4cfa469c99c4391b4c0b7011fda3e88e26d6029c7984e984467866e3de08211`.
UI ratchet, i18n, formatting and diff checks passed. Independent review, the full
local security gate and CI are separate merge gates.

Rollback: revert this presentation slice; there is no data or migration cleanup.
