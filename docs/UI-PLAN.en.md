**Tiếng Việt:** [UI-PLAN.vi.md](UI-PLAN.vi.md) · **English:** [UI-PLAN.en.md](UI-PLAN.en.md)

# PHO Typeset UI Plan

**Updated:** 2026-12-24. **Scope:** interface, interface performance and project workflow
(Preview 3, §1.1; Preview 4 backlog, §1.2). The lifecycle part may need small changes in engine/registry plus regression tests;
no compiler architecture change, no bundling TeX/Typst, no unrequested expansion into cloud/AI.

**Goal:** one **modern, consistent** style across every screen — looking at any corner still
recognizes the same product — and **fast**: no CPU spent when idle, typing does not lag on large files.

**New visual roadmap (2026-12-24, plan only):** [Overleaf-inspired UI/UX roadmap](OVERLEAF-UX-ROADMAP.en.md), including Typeset-local palette, buttons, baseline and staged acceptance. Existing reliability and R2 scope stay separate.

**Workflow and menu plan (plan only):** [Feature roadmap, menu routes and PR acceptance](OVERLEAF-FEATURE-ROADMAP.en.md). FP0–FP7 separate capabilities from visual polish; M0–M2 cover command reachability and compact menus. No new implementation or security approval.

**Current merge/acceptance status:** [Roadmap status index](ROADMAP-STATUS.en.md) distinguishes runtime, evidence-only, pending work and manual release QA. The dated sections below retain their historical scope.

This file describes the *destination* and the *order of work*. Anything finished moves into
[DESIGN-SYSTEM.en.md](DESIGN-SYSTEM.en.md) (which describes what exists now).

---

## 1. Status (2026-12-17)

| Part | Status |
|---|---|
| P0–P7: measurement, kit, toolbar, menu, guardrails, snapshot | Done; guardrails in §8 run in `scripts/ui-check.sh` |
| P2b: fast editor | own editor (`line_editor.rs`) is default for Code (~1.5 ms); `--text-edit` returns to TextEdit (~3.5 ms, 5,000 lines) |
| P8: review fixes | All 9 steps done; Codex 7.5/10 (`reviews/2026-11-29-p8-codex.md`) |
| Phase V: Visual | V1–V5 done, fixed per Codex review; still optional, Code is default |
| After P8 | Log search, PDF page skeleton, dashboard thumbnails, scroll palette, keyboard and screen-reader PDF reading/selection, Overleaf-style shortcuts, consistent "Compile" label |

**Remaining:**

- Manual testing: typing Vietnamese with a real input method in Visual (entering/leaving folded blocks), real Ctrl+K (focus loop), Orca/NVDA (needs desktop accessibility enabled).
- agy review of Visual and gallery when quota is available.
- Serif font for Visual (needs download).

Per-phase details, measurements and issues encountered are in §10.

## 1.1. Preview 3 — integration plan for the 07/12/2026 review

### Baseline and verified evidence

- Execution baseline: `bf2998b16e7581e17b35a409057b516ac07a5390`, tag
  [`v0.1.0-preview.2`](https://github.com/pho-suite/typeset/releases/tag/v0.1.0-preview.2).
  **Already published**, no longer "packaging/unpublished" like the snapshot in the input report.
- [Release run 47686045502](https://github.com/pho-suite/typeset/actions/runs/47686045502):
  Ubuntu 24.04, Windows 2022, macOS 15 and publish all succeeded, using Rust 1.98.0.
  Assets: Linux amd64 `.deb`, Windows x64 `.zip`, macOS **arm64** `.zip` with SHA-256;
  macOS ad-hoc signed, not notarized, **no** universal/Intel package.
- [CI 47686045491](https://github.com/pho-suite/typeset/actions/runs/47686045491) green at the same
  commit: `scripts/ui-check.sh` runs fmt, clippy, workspace tests and Linux snapshots with
  `REQUIRE_SNAPSHOTS=1`. Native release runs **engine/project/bib** tests and package/CLI smoke;
  this does not imply UI snapshots ran or manual GUI testing on Windows/macOS happened.
- `main` at the 07/12 planning baseline was `c6cee12`; the current review baseline for §1.2 is
  `e300e5f`. `packaging/linux-deb` was then 4 ahead / 1 behind. The only main-side commit is
  the PR #6 merge; diff must be compared, without concluding by commit count that a feature is
  missing. `origin/ci/cache-and-dedupe` has separate CI workflow changes (cache, dedupe,
  concurrency, reduced debug info) not yet on the release branch.
- There are already implementation and regression tests for New Project conflict/staging,
  Dashboard keeping a dirty session, internal Open File as a tab, explicit-main registry,
  visible-only selection, removal of whole-row double-click and import warnings. Do not redo
  these items as new features.
- Keep the Preview 2 guardrails: committed mutations are not rolled back by unlinking pathnames;
  no-clobber, recovery path reservation/checkpoint, explicit build approval, AI off by default,
  Visual keeps source intact and the 128 MiB budget counts only RGBA payload.

### How to read the status

This plan synthesizes three 05/12 reviews and the updated 07/12 review supplied by the user,
cross-checked against source at the baseline and GitHub Actions. The original reports at root
are currently untracked; this part is a self-contained backlog and does not depend on those
personal files being committed.
The 8.2/10 score, "security 9.0" and the number of fixed groups are reviewer assessments,
**not** measurements, security certification or release gates. Clean-machine GUI smoke,
IME/screen reader and Visual stress have still not been independently confirmed. The plan
update pass did not build/test/GUI again and did not merge, commit, push or release.

### Remaining findings checked against source

| Item | Evidence at `bf2998b` | Classification / work needed |
|---|---|---|
| Active project reopen click | `dashboard.rs:670`, `app_dialogs.rs:35–38`, `lib.rs:918–977`: routes to Open, does not short-circuit same identity, resets trust/editor state | Lifecycle bug: Resume before dirty guard if root + effective main are unchanged |
| Autosave while on Dashboard | `shell.rs:754–758` returns before `autosave_tick()` at `849–852` | Autosave is delayed, data loss not proven; move tick into shared lifecycle, test clock on/off |
| Remembered explicit main | `lib.rs:920–925`, `project/src/lib.rs:183–189`: remembered goes through explicit before config; project still validates fully after UI existence/root check | Existing policy needs display and Reset, not to be called missing full validation |
| Enter / Missing | `dashboard.rs:386–388` opens a result without checking missing; title supports Enter at `551–553` | Fix predicate, do not claim Enter is absent; row navigation for multiple results is polish |
| Archive / Trash | `dashboard.rs:602–618,677–710`: has archive/trash/restore/bulk and only changes metadata | Already exists; remaining work is consistent Open/Restore/predicate, not re-implementing |
| Templates | `dashboard.rs:335–360`: fixed 6-column gallery, shared search does not filter templates; `dialogs.rs:302–317` has Cancel | Search/preview/responsive are feature gaps; Cancel exists, must keep draft when native picker closes |
| Sample in package | `scripts/package-linux.sh`, `package-windows.ps1`, `package-macos.sh` do not copy sample; `sample_dir()` in UI relies on checkout/CWD, release notes state the limitation | Packaging gap has source evidence; testing the actual install still has not run |

### Order and deployment gates

1. **P0 — Integration and release evidence.** Compare `main`/release/CI branch, integrate
   needed changes via PR as separately requested; do not merge or retag Preview 2 yourself. Run
   full UI check at the integration commit; native regression/package on three OSes; run
   `python3 -I scripts/check-msrv.py` and verify a build with MSRV 1.98.
   Manual smoke on a clean machine: install/launch → new/open → edit/save → trust/compile with
   an installed compiler → PDF → quit/reopen. Record OS/CPU/package/toolchain and actual results;
   CI runners do not replace desktop install testing. Block release on data loss, overwrite,
   inability to install/launch or native test failure; do not skip tests to get assets.
2. **P1a — Fix existing navigation before adding screens.** Same-project Resume, autosave
   on Dashboard, unified Open condition for Missing/Archive/Trash and main override
   validation. Do not fold wizard or broad persistence into this fix.
3. **P1b — Minimize Create/Open workflow.** Share the New entry point from Dashboard,
   Editor, palette and Templates; owned-state dialog via `AppDialog`. Minimal form: name,
   location, LaTeX/Typst and template; path preview, new subfolder default. Compiler
   is an optional choice, no automatic install/download/build. Folder with main: conflict;
   non-empty folder: explicit confirmation, do not modify existing files. Cancel creates no
   files; stage only publishes no-clobber after validation; if published but open fails, keep
   files and report location. Resolver only appears when main is ambiguous, keeps the old
   session on cancel/error; reuse existing candidate detection, do not write a second
   parser/detection.
4. **P1c — Main selector and bounded persistence.** Set Main / Reset to Project Default,
   show the selection source (explicit/remembered/config/detection), validate extension and
   confinement; never silently write `pho-typeset.toml`. Only after that restore tab/active/caret/
   scroll/layout/PDF page+zoom with schema version, validate missing/changed files and bounded checkpoint.
   Do not persist trust, AI keys or temporary settings. Recovery draft remains a separate layer;
   do not overwrite source on workspace restore and do not replace external conflict handling.
5. **P2 — Polish with clear acceptance.** Gallery search/filter/responsive and read-only preview;
   closing the native picker does not lose the template draft. Sample packaged as resource or
   embedded original data, opened as a writable copy without modifying the original sample.
   Shortcut/menu/palette share handler and enable predicate before considering command-registry refactor.
   Reset the meaning of Workspace/All and Archive/Trash per the agreed navigation model.
6. **P2 with its own design — Cached PDF.** Currently the engine deliberately does not adopt a
   PDF on disk at open, but the UI's `load_pdf` still falls back to an existing `main.pdf`; the UI
   does not distinguish this session's PDF from an old PDF. Proposed design (not implemented):
   - `PdfSource::SessionBuilt { build_revision }` only after a successful build in the session;
     every other source is `PdfSource::OnDisk { modified, source_fingerprint }`.
   - Workspace snapshot stores source and fingerprint (main's path + size/mtime); on restore,
     PDF only appears labeled "last built"/"stale" and does not auto-enable Export/SyncTeX from an old source.
   - SyncTeX inverse only enabled when `SessionBuilt` or `OnDisk` has a matching fingerprint.
     Export PDF still allows exporting an old version, but stale/unverified must warn and require
     explicit confirmation; on fingerprint mismatch the pane is read-only with a stale banner.
   - Do not change engine guards; this is a UI + metadata feature, not removing checks.

### Local implementation progress (2026-12-07)

- P0: compared main's separate commit (PR #6 merge), ported the CI cache/dedupe/concurrency
  changes into the working tree, pinned Rust 1.98.0 and added MSRV check metadata. Have not
  merged branch/PR, have not pushed, so no CI for the new diff; clean-machine GUI smoke on three OSes still open.
- P1a: working tree has same-project Resume before dirty guard, autosave tick before early
  return on Dashboard, shared Open predicate (not missing/trashed), extension validation for
  remembered main. New regression tests for keeping dirty/tabs/trust, different explicit main
  triggering dirty guard, Dashboard autosave on/off and state predicates.
- After the user allowed tests: P1a had 355 tests pass, 5 ignored; clippy and UI check with
  `REQUIRE_SNAPSHOTS=1` pass. MSRV metadata/fmt/diff checks pass.
- P1b: owned New Project dialog (name, parent, LaTeX/Typst template, path preview, new
  subfolder), shared entry point for Templates; ambiguous-main picker reuses scanner. Wizard draft
  is kept after dirty-guard Cancel/Save failure and creation failure; owned dialog uses craft controls,
  initial focus, AccessKit labels and Escape. Regression for cancel/create Typst, conflict sentinel,
  draft retry, ambiguous dirty-session guard, accessible controls/Escape pass headless.
  Compiler install/build not automatic; minimal form always uses a new subfolder, folder reuse not offered yet.
- P1c has started: Project menu → Main document, Set Main and Reset to project default;
  displays config/detection/remembered source, reset only clears registry after successful switch
  or resume with the same main; Cancel keeps override/dirty buffer. Regression for reset/cancel/trust.
  First version of workspace persistence exists: per-user JSON v1 keyed by root+main, max 64 tabs/256 KiB,
  atomic write, checkpoint at most every 2 seconds when state changes and before switch/dashboard/quit.
  Restore tab/active/caret/scroll, pane preset/show-left/editor mode, PDF page/zoom when PDF available;
  drop missing/outside-root files, reread current source, do not save text/trust/keys. Recovery stays separate.
  Tests for roundtrip/version/size/path rejection and reopen with missing file/external change/trust reset.
  Added tab-order/closed-main, per-tab activation, active >64 still kept, splitter schema,
  restore after recovery with caret per draft, PDF clear-on-transition/read failure and idle checkpoint.
  New regressions for these groups; GUI/native not tried. **P1c review not complete.**
  Fixed 8 review findings: closing active tab reactivates; explicit line navigation clears restored cursor/
  scroll; pending splitter independent per pane; Escape confirm uses same Cancel handler; Resume resolves
  effective main/config; wizard create-dir exclusive; project workspace does not write layout into global
  defaults; caret capture uses current-frame value. 7 additional regression tests cover these groups.
  Then fixed 5 findings: real Escape does not drop pending before Cancel; empty workspace is saved;
  Save failure disarms Main Reset; wizard retries unfinished directory only with same identity and still empty;
  wizard error uses theme error + AccessKit live region. 5 new regressions, including Escape across frames.
  Then fixed 6 findings from the last review: caret draft not overwritten by recovery frame; restore tab uses
  saved viewport directly within one frame and explicit navigation wins; selecting explicit main equal to
  current main still writes override; PDF only defers page count, keeps user-changed zoom/fit before first load;
  wizard Cancel/Escape returns the draft being edited; ambiguous main Reset goes through resolver, only clears
  registry after successful switch. Headless regressions for all six groups.
  Next review fixed 1 important + 8 nits: "Later" only blocks persistence while awaiting recovery decision
  instead of the whole session; manual restore does not jump to old workspace tab; only save splitter when
  user drags; missing active tab still restores current tab's caret; workspace save error does not repeat
  toast every 2 seconds; Main selector rescans files; Resume with no open tabs reopens project; wizard Cancel
  clears old validation error; snapshot error goes through i18n; block Windows device names. Added regressions.
  Third review round fixed 3 important + 9 nits: main/reset with no open tabs not short-circuited;
  entry point template beats old wizard draft; failed recovery prompt still reopens persistence;
  Open main that is active selects its tab; error snapshot renamed `.invalid` instead of overwritten; closing tabs
  in bulk with one command; schedule repaint settle instead of waking every 2 seconds; skip missing tabs only
  showing normal indicator; drafts no longer usable after publish-open failure are deleted; stale main source not labeled
  remembered; re-align PDF zoom; save splitter even on AccessKit resize.
  Later rounds fixed: resume refreshes file/config and keeps current main when new detection is
  ambiguous; close_all keeps draft according to discard and does not lose recovery; unreadable snapshot
  not overwritten; old `.invalid` quarantine is also pruned; diagnostics do not clear Go To line;
  wizard returns draft/leaves no orphan directory; selector uses fresh scan and correct source label.
  Final review round: **no must-fix issues remain**.
  P2 has started: Dashboard Templates filter by search (label/description/engine), column count responsive
  to width, empty state; wizard has read-only template preview. Sample is now seeded as a writable copy in
  the user directory with atomic no-clobber, so the package does not need to copy sample and does not
  modify `sample/hello` in the checkout. Templates have their own query (project search does not filter
  templates), grid computes columns from real card/gap size and filters translated descriptions too;
  archived card has badge in All; "All projects" = library minus Trash, Archive is a subset. Main selector
  has a source filter field; every PDF zoom entry point uses the same has-PDF predicate; sample copy is placed
  by content hash (`samples/<hash>/hello`) so sample fixes reach old installs, temp fallback when the
  state directory is not writable. `sample/hello/main.tex` duplicated 14
  times from the original commit was fixed down to one section; PDF test uses the checkout sample when a build
  exists instead of silently skipping. Cached PDF is designed in item 6 but not implemented; full shortcut
  registry still deferred. Separate review of the P2 diff is clean (no must-fix); P2 is committed at `67971b5`
  and pushed to PR #7.
  Crash smoke with X11 package: Restore and Later→manual Restore keep text, do not write source.
  Per later review, workspace stores draft positions separately (`drafts`) across Later/close-reopen, autosave
  excludes just-restored drafts until explicit Save but still saves other tabs, restore refreshes
  label/bibliography from buffer, wizard has visible label and width limit.
  P1c review is clean and committed at `2eee85a`; GUI/native still not manually accepted.
- Latest UI check: **410 tests pass, 5 ignored**, fmt/clippy/ratchet/required snapshots pass.
  An earlier run failed due to fixture setup `Text file busy`, retry passed; no tests removed from gate.
  Have not tried real GUI/IME or native three OSes/clean machine for this diff; headless is not install smoke.

### Acceptance and verification

- [ ] Integration: main/release diff reviewed; CI on integration commit green; no separate changes lost;
  cache/dedupe does not make PR or main lose checks.
- [ ] Same identity: same canonical root + effective main means Resume keeps dirty buffers,
  tabs, undo, caret, PDF and current trust. A different explicit main is still a switch with dirty guard;
  no trust granted to a new session or after restart.
- [ ] Autosave on/off honored on both Dashboard/Editor, does not auto-build without trust; save failure
  keeps dirty buffer and notifies; recovery checkpoint is not treated as source autosave.
- [ ] Create/Open: every entry point keeps draft on cancel/failure; main sentinel unchanged;
  invalid config/permission/scan limit does not report false success; post-publish failure reports kept path.
- [ ] Ambiguous TeX/Typst: picker selects the right main; cancel keeps old session; invalid or missing
  remembered override offers reset, does not bypass validation.
- [ ] Main selector: test explicit → remembered → reset → config changed; rename/delete does not
  make old config unable to reopen; registry backcompat and does not persist trust.
- [ ] Missing project: title/menu/Enter use same enable predicate; Trash needs explicit Restore;
  Archive/Trash/Remove are metadata-only, do not delete data on disk.
- [ ] Visible-only selection stays correct across tag/search/section; checkbox/menu do not open project.
- [ ] Workspace restore: restart does not lose dirty draft, does not overwrite external edit, missing file
  has recoverable state; does not auto-launch compiler/network or trust project.
- [ ] New UI passes i18n English/Vietnamese, craft-ui/theme, keyboard/focus/AccessKit/live-region/contrast;
  test both light/dark, small viewport and native IME, not only screenshots.
- [ ] Packaged sample present in all three packages and editable in user directory; test without checkout/CWD.
- [ ] Visual stress: fast scroll, edit formula/macros, replace figure, failure/retry and project switch;
  measure CPU/RAM/texture bytes/median+p95 on fixture, check stale worker does not publish into another
  session; do not use the payload budget to claim whole-app VRAM is capped at 128 MiB.

### Outside the Preview 3 round

Table/Equation Designer, Git, MCP and the command catalog (`engine::commands()`) already exist. Have not
implemented advanced semantic completion, plugins or AI expansion beyond A1/A2 merely because the reviewer's
roadmap table suggested them. This is backlog needing its own scope decision; no stack rewrite, no self-built
typesetting engine, no cloud/collaboration expansion and no v0.2 milestone commitment.

## 1.2. Preview 4 — verified backlog (2026-12-10)

Checked the updated review report of 10/12 supplied by the user (personal copy, not included
in the repo) against source at `e300e5f`. Scores/roadmap in the review are qualitative assessments. Only **F01–F07** below were confirmed
in code and need regressions when fixed; QA-01/02/03, ED-01 and the WIZ/DASH/TPL/ARCH/ED-02 groups are
backlog/manual QA, not reproduced findings. One backlog, prioritizing data risk
before polish:

1. **P0 — QA-01/02 (release gate).** Clean-machine install smoke on three OSes + recovery/autosave across
   a real crash, including the published `v0.1.0-preview.3`. IME/accessibility is **separate QA-03 (P1)**,
   not folded into the install gate.
2. **P1 — F01 PDF freshness.** Exactly per the design in §1.1 item 6 (not item 6 of this document):
   `SessionBuilt { build_revision }` and `OnDisk { modified, source_fingerprint }`; labels
   Up-to-date/Outdated/Unverified; keep the last-good PDF on build failure; exporting an old PDF is still allowed
   but with warning/confirmation; SyncTeX only used on matching fingerprint.
   **F01 checked-input follow-up (R2; merged PR59):** incomplete fresh scan/read evidence can
   never match a build-start fingerprint; see §10.18.
3. **P1 — F04 Trash active session.** Block trashing an open project or route through close guard;
   Cancel or Save failure does not change metadata; Archive still works if clearly explained; all operations
   metadata-only.
   **Local implementation (2026-12-10):** chose policy blocking Trash while project is still open, applied to
   row and bulk before any mutation; Archive is still allowed. Back to editor is not shown for
   a missing/trashed record. Has guard regression and AccessKit bulk/error live-region, checks
   registry on disk/source unchanged; native QA on three OSes not confirmed. Automatic close-and-trash not
   implemented, no added dialog or silent save/build. Local checks pass: workspace
   tests, clippy `-D warnings`, fmt, `REQUIRE_SNAPSHOTS=1 sh scripts/ui-check.sh` (snapshots
   actually ran), LaTeX sample build + diagnose with no diagnostics. Typst smoke skipped because
   no compiler; GUI/manual QA not run. F02/ED-01/Rope/retex not implemented in this step.
   **F04 all-open-project follow-up (2026-12-24, R2; merged PR55):** the original guard checked only
   the active session. Both row and bulk Trash now use the complete active session and
   inactive open-tab roots supplied to the dashboard (the same F05 checked root guard).
   Resolve all applicable visible selected IDs before any flag update. Exact open path
   or canonical alias rejects the entire applicable Trash request; an unavailable or
   noncanonical open root, changed selected alias or unresolved non-missing path also
   rejects it. A missing closed record remains metadata-action eligible when there is
   no open-root ambiguity. Keep existing visible/applicable-subset selection semantics,
   Archive/Unarchive/Restore, Back-to-editor and F05 Remove checks; no automatic project
   closure, source/recovery deletion, Save/Build, permission or dependency change.
   Registry flag/save failure semantics outside this precheck are unchanged, not a
   new transaction/CAS or filesystem identity proof. Added direct and actual AccessKit
   tests cover both open-tab routes, mixed selections, Unix alias substitution/vanished
   root between render and action, exact unchanged registry bytes and recovery/source
   fixtures on refusal, and successful closed-record Trash plus open-record Archive/
   Restore. Baseline inspection confirms the old active-only predicate would let the
   inactive-tab row and mixed bulk request reach flag/save; baseline was not executed.
   Local `cargo test --workspace --locked --offline -j1 dashboard -- --test-threads=1`
   passed 27/27 (including F05 regressions); strict workspace all-target Clippy passed.
   Full reviewed gate/CI and native three-OS QA are required; this follow-up does not
   assert a native acceptance or close-and-trash implementation.
4. **P1 — F02 Resume vs Back to editor.** One `OpenProject`/`ReturnToEditor` with clear semantics,
   refresh scan and unified empty-tab policy; keep buffer on Cancel or Save failure.
   **Local implementation (2026-12-10):** Back to editor uses `return_to_editor`, refreshes scan
   and reopens main tab if all tabs were closed; refresh/config/main-file failure does not block
   access to the buffer and does not reopen/reset session to a new main. Explicit Open keeps its own main-selection/close
   guard flow. Regression checks UI action, external file addition, invalid/changed config,
   missing main, dirty text/revision/cursor/trust; review fixed two lifecycle regressions and
   re-review found no findings. Workspace tests/clippy/fmt/required UI snapshots all pass;
   native manual QA still open.
5. **P1 — ED-01 external changes.** Detect files changed outside the editor, no silent overwrite;
   reload/merge policy and recovery interact correctly.
   **Baseline checked (2026-12-10):** engine Save already compares disk content with `original`/buffer,
   rejects external edit and deletion instead of overwriting/recreating; added regression checking dirty
   text/revision and disk left unchanged. This is not complete ED-01 yet: background detection,
   compare/keep mine/take theirs/save copy UI and save-race guarantees remain open.
   **Engine clean reload:** added `reload_clean_document(index)`; unchanged content is a no-op,
   changes update original/text/revision and indexes; dirty/deleted/unreadable keep buffer.
   Unicode/dirty/deletion regression, workspace tests/clippy/fmt pass, diff review no findings.
   **Explicit UI reload:** File → File on disk → Reload clean file from disk, disabled for dirty/pending draft;
   uses command `file.reload_clean`, resets Source/line/Visual undo and stale Find match when content
   changes, deferred Source undo reset if editor has not rendered. No per-frame polling.
   Fixed stale Find/PDF-only undo findings and test path canonicalization; re-review clean,
   workspace/clippy/fmt/required UI snapshots pass. Background detection and dirty conflict UI remain open.
   Also fixed Replace/Replace All incrementing revision so autosave does not miss edits, with regression.
   **Read-only compare:** `file.compare_disk` returns base/ours/theirs without mutating; File →
   Compare file with disk opens `AppDialog::FileComparison`, `source_snapshot` in component kit
   allows Tab to region, Arrow/PageUp/PageDown scrolling, AccessKit role Group. When buffer is clean,
   dialog is read-only; background detection not automatic yet.
   **Conflict v1 (dirty):** compare dialog now shows three clear choices: `Use disk version`
   (`file.take_disk`, discard buffer), `Keep my version` (`file.keep_mine`, overwrite disk),
   `Save my version as copy` (`file.save_conflict_copy`, create sibling `*.conflict.*` with
   `create_new`, touch neither file). Both take/keep take the exact `theirs` that was viewed and return
   `SourceChanged` if disk changes again; take/keep reset undo/Search like reload. Has regression
   for stale-snapshot and preserving both sides in engine.
   **Background detection:** `file.external_status` retains the public `changed` field (readable disk
   differs from current buffer for every tab), and adds typed `dirty_conflict` only when a dirty tab's
   same checked readable disk sample differs from both saved `original` and current text. App polls
   bounded every 2 seconds while on Editor and no dialog/pending (no per-frame I/O).
   Clean tabs still self-run `file.reload_clean` (including hidden tabs, resetting corresponding undo).
   Dirty/deleted tabs only notify once per path: normal unsaved edits do not notify or consume the
   notification for later real divergence. A return to the original or byte-identical current text
   clears conflict dedup, without marking clean, updating the baseline or writing source. Only a
   complete typed readable dirty/changed row with explicit false `dirty_conflict` suppresses the
   existing dirty-change warning; missing/malformed/contradictory flags keep the old behavior.
   Existing bounded load/UTF-8/oversize/canonical mismatch errors for a path that is a file are
   `unreadable`; missing or non-file paths (including directory, FIFO, dangling link) retain the
   established `deleted` classification. Dirty deletion handling and Save/recovery/merge/CAS are
   unchanged. A status result is not write authorization. See
   [R2 external-warning evidence](R2-EXTERNAL-WARNING.en.md).
   **Three-way merge v2 (2026-12-12):** compare dialog (when dirty) adds `Merge…`; engine
   `file.merge_preview` merges `original` (base) + buffer (ours) + disk (theirs) using `diffy`
   (MIT/Apache-2.0), returns merged text, conflict flag and hash token of all three; dialog previews,
   enables Apply only when clean, conflicts show raw `<<<<<<<` markers and are not applied. `file.merge_apply`
   rejects stale token or buffer/disk changed after preview, applies via transaction so undo is one
   step; disk changes only on Save. Engine and UI regressions.
   **Disk race guard (2026-12-15):** `file.merge_apply` rereads disk after transaction and rolls back
   if file changed during apply; Save on Linux/Android/Apple uses `renameat2`/`renameatx_np`
   `EXCHANGE` to swap temp file with target, verifies old content after swap and swaps back
   if mismatched (`SourceChanged`), other platforms reread just before rename. Remaining window is very narrow:
   another writer writes right at the post-swap/rollback check (not a complete atomic compare-and-swap);
   there is a test helper for save stale expectation.
6. **P1 — QA-03 IME/accessibility.** fcitx5/IBus Telex, Orca/NVDA/VoiceOver, HiDPI and
   multi-monitor on the real package.
7. **P2 — F06 command registry.** One command table for palette/menu/shortcut/toolbar with enable
   predicate and handler; Dashboard/Editor shortcuts consistent, do not cross dialogs.
   **Local increment (2026-12-10):** palette catalog is now the shared source for enabled predicate
   and handler; Save/Save all/Find/Find+replace/Find in project/Compile/Open project/
   Zoom/Show PDF/Show log shortcuts call `run_command` and only run when `command_enabled`, so no
   shortcut path bypasses predicate (e.g. zoom without a PDF). Toolbar/menu entries not yet unified
   with catalog, no typed ID/JSON adapter yet, no end-to-end keyboard test for every item;
   dialogs still block shortcuts via `open_dialogs().is_empty()`.
   **Typed ID/JSON + menu/toolbar (2026-12-15):** each `palette::Command` has a stable id (`file.save`,
   `build.run`, …), `from_id`, `from_json` (bare id or `{"id":"…"}`), `as_json`; `run_command_json`
   applies `command_enabled` predicate; palette searches ids too; File/Edit/View menus and toolbar
   (Find/Settings/Compile/Stop) use catalog helpers `command_menu_item`/`run_command` instead of
   duplicated predicates. Tests for unique ids/JSON roundtrip and JSON id + enabled gate.
8. **P2 — F07 bounded PDF load.** Regular-file/identity check, bounded or worker load, cancel and
   stale-result guard; measure CPU/RAM before setting a budget.
   **Local increment (2026-12-10):** `read_regular_pdf` rejects non-regular (FIFO/device), limit
   256 MiB, reads via handle and verifies exact byte count; thumbnails also accept regular file only.
   Historical residual at that increment: path replacement between metadata and open,
   UI-thread loading and no cancellation. See §10.17 for F07 checked worker implementation.
   **F01 freshness follow-up:** dirty buffer now makes PDF `Outdated` (not just comparing disk file),
   Export warns correctly; bidirectional SyncTeX checks freshness at click time instead of using
   cached state. Regressions for both. Detecting newly added source files outside the app was
   still open at that increment; see later fresh scan and merged F01 §10.18.
   **Fingerprint fresh scan (2026-12-11):** `pdf_fingerprint` rescans root (`scan_root`) instead
   of using cached list, so files added outside the app make PDF `Outdated`/Export warns.
   The historical fallback to cached files on scan errors/ScanLimit is removed by §10.18.
   Has regression. Cost at that increment: one scan per fingerprint calculation
   (debounce 1 s after edit, check 5 s, build/export), ~0.8 ms/100 files and ~30 ms/3,900 files measured
   at that F03 increment — UI thread; not moved to worker. PR53 below later measures isolated scan p95, not end-to-end UI fingerprint latency.
9. **P2 — F03 scan performance.** Measure scan timings on real local storage and tmpfs, then assess whether slow I/O needs a separate investigation; optimize only after numbers exist. See [F03 measurement protocol](F03-SCAN-BENCHMARK.en.md).
   **Local measurement (2026-12-10, release, 1 run, local tempdir):** `Project::open` 100 files
   ~0.82 ms, 1,000 files ~7.9 ms, 3,900 files ~30.5 ms; `refresh_files` respectively ~0.13 / 1.2 /
   5.2 ms. The old timing labels are filler files plus one main: actual totals 101/1,001/3,901. **4,000 included files are allowed; the 4,001st is rejected** (guard before appending when `files.len() >= 4000`). p95/slow I/O/non-tmpfs FS not measured in the old run; scan code path unchanged.
   **F03 follow-up measured (2026-12-24; evidence-only PR53 merged):** release, 20 samples on NTFS3 and tmpfs each.
   At 3,901 total files, NTFS3 open/refresh p95 37.345/6.566 ms, tmpfs 31.930/4.033 ms.
   Actual 4,000-file open/refresh succeeded; 4,001 returned ScanLimit without changing the
   exact previous list. See [full p50/p95/min/max, protocol and limitations](F03-SCAN-BENCHMARK.en.md).
   Keep cap/scanner; slow I/O and actual UI-thread timing remain separately unmeasured.
10. **P2 — F05 bulk actions.** Archive/Unarchive/Trash/Restore/Remove per section and record state;
    mixed selection has a policy; changing filter does not affect hidden items.
    **Local increment (2026-12-10):** section bulk buttons — Archive/Unarchive/Trash in
    All/Workspace, Unarchive in Archive, Restore in Trash; mixed selection only changes records the action
    applies to, count reports exact number changed; active-project guard runs only on applicable list. Has
    unit test for policy.
    **F05 metadata Remove increment (merged PR50):** single and bulk Remove form one exact,
    paged title/root/ID confirmation over the selected visible records. Available
    in every real project section, including Archive and Trash (All still hides
    Trash); mixed visible states can be removed, never silently skip targets.
    Filter/section/selection changes cancel the plan; the template page clears
    hidden project selection. Reject the whole batch if any target is active or
    in an open project tab, changed, unavailable to verify or ambiguous.
    One checked atomic registry replacement; pre-publication error preserves
    records and selection, verified rename adopts the candidate even if
    directory sync is uncertain (explicit warning, no retry). No source/project
    directory or recovery draft changes. AccessKit cancel/confirm, mixed/
    hidden, open-tabs, stale and error regressions, plus compact VI layout.
    Other bulk flag commands retain their existing separate policy.
11. **P2 — Workspace identity + bibliography buffer.** Project identity token in snapshot so a
    recreated project at the same path is not restored by mistake; `\cite` sees entries in the open `.bib`.
    **Bibliography buffer (2026-12-10):** `Bibliography::load_with_buffers` (bib crate) accepts
    text buffer for an open path; engine refresh/complete use dirty buffer instead of disk, so unsaved
    entries (including recovered drafts) appear in citation completion; has regression. Workspace
    identity token not done yet.
    **Panel uses buffer (2026-12-11):** public `Session::live_bibliography()` and Bibliography/citation window panel
    read it instead of cache, so edits to an unsaved `.bib` show immediately in the
    panel; entry editor/source jump still rely on that key. Engine regression.
    **Workspace identity (2026-12-10):** v2 snapshot carries `identity` = hash(canonical root +
    creation time); a project recreated at the same path does not restore the old layout/caret. Has
    regression (skipped when filesystem lacks creation time). v1 snapshot is treated as invalid
    so current users lose one layout restore — layout/caret only, no source loss;
    fallback limitation documented in code.
12. **P2 — Linux packaging CI.** Build/extract `.deb`, `pho-typeset-cli --version`,
    `desktop-file-validate`; upgrade actions to Node 24 (checkout/upload-artifact/cache).
    **Local increment (2026-12-10):** `ci.yml` adds `package-linux` job building `.deb` with the existing
    script, extracting then running binary `pho-typeset-cli --version`, validating desktop
    entry from the package and uploading artifact; workflow uses `actions/checkout@v7`,
    `actions/upload-artifact@v7` (latest major per registry), `Swatinem/rust-cache@v2`.
    YAML parse passes; **not yet run on GitHub Actions** because not pushed, needs real CI to confirm action
    major and package build.
13. **P3 — WIZ/DASH/TPL/ARCH/ED-02.** Inline wizard validation, Recent/Favorites, multi-file/rendered template
    preview with license, split application lifecycle by responsibility, Equation/Table
    Designer. This is where §1.2 **deliberately lowered** WIZ-01/DASH-01/ARCH-01 from the review's P2 to P3
    to prioritize data/QA first; the review did not rank them P3.
    **WIZ-01 (2026-12-10):** New Project dialog validates read-only as the name is typed, shows inline
    error (live region) and disables Create until target is valid; old submit error still shows if
    no inline error. Has AccessKit disabled test.
    **DASH-01 Favorites (2026-12-10):** record has `favorite` flag (serde default, metadata only,
    `set_favorite`); dashboard adds Favorites section (bookmark icon), row menu Add/Remove,
    filter hides trash; tests for registry roundtrip and filter. Recent already exists via Modified sort;
    no separate Recent table added. TPL/ARCH/ED-02 not done.
    **ED-02 designer v1 (2026-12-11):** Insert → Table designer (1–8 rows/columns, header,
    booktabs, caption, label, edit each cell; escape `& % $ # _ { } \ ~ ^`; booktabs inserts a comment
    reminding `\usepackage{booktabs}`) and Equation designer (formula, numbered, label). **Insert
    only** at cursor via `file.insert`; does not edit existing tables/equations, no auto-apply.
    Unit tests for source/escape/limit; Typst still uses snippet; no live preview in dialog yet
    and no editing cells of an existing table (needs TC06 roundtrip).
    **TC07 table cell v1 (2026-12-11):** View → Table cells… lists cells of `tabular`/
`tabular*`/`tabularx`/`array` with exact byte range (respects `\&`, `$…$`, brace depth,
rule rows; ignores nested tables). Editing one cell replaces only that range via transaction; blocks
newline/unescaped `&`/unbalanced brace/stale; engine + UI tests. **Rows v1 (2026-12-12):** dialog
has "Insert row below"/"Delete row"; engine finds row by cell offset, inserts/deletes only when table is
multi-line (inline table rejected), new row uses column count, via transaction/undo; deleting the only
remaining data row is blocked. **R2 row boundary (2026-12-24):** row ranges now come from the lexer’s
raw spans in the current table body, with bounded same-line row-break spacing and LF/CRLF/EOF
handling. Last data row adjacent to its closing environment can be deleted when another row exists;
the closer and subsequent bytes remain exact. Shared lines, ambiguous rules/comments and malformed
spacing fall back to Code without changing the buffer; successful deletion is one undo transaction
and not an implicit save. See the four threat checks in [SECURITY](SECURITY.en.md).
Independent-review follow-up: the candidate column spec must end before the first newline, with
its actual lexer opening/closing pair checked (not raw brace counting alone). Reject comment/escaped
brace ambiguity before the close; only horizontal space or a genuine trailing header comment may
follow. Otherwise row mutation refuses the ambiguous body start.
The immediate spacing search stops at the first `]`/CR/LF even with many rows on a single physical
line; no repeated scan to the whole line's end. Pre-review focused Linux evidence: the original
reproducer removed the closer; after the initial fix it and the module/lexer suite passed (14/14),
as did workspace filters 20/20 engine `table_` (six new tests), 11/11 `tables::tests` (overlapping),
9/9 related UI and one related project test; 351 engine and 426 UI tests discovered, strict engine
Clippy passed at that prior source tree. Review separately reproduced deletion of part of a
multiline column spec, including two fake closing braces inside a comment or escape. After the
lexical header check all three exact module harnesses passed 16/16 each (overlapping), including
the packed options, partial/ambiguous header refusal and genuine CRLF trailing-comment tests. The new Session header refusal test and
updated whole tree still need the Cargo gate; neither these focused results nor the prior gate
are a complete suite/native acceptance for the reviewed follow-up.
**Columns v1 (2026-12-12):** "Insert column right"/"Delete column" apply to simple
specs (letters only, e.g. `ll`, `Xc`), add/remove exactly one spec character and one cell per row, still via
transaction/undo; specs with `|`, `@`, `>`, `p{}`, `*{}` are rejected for manual editing. **Format v1
(2026-12-12):** dialog has per-column Left/Center/Right alignment and Booktabs rules checkbox; engine
`tables.set_alignment`/`tables.set_rules` only edit letter specs and rules on their own line, convert
`\hline` ↔ top/mid/bottom by position, add top+bottom when table has no rules, reject mixed style
and inline tables; one transaction/undo per operation. **CSV/TSV v1 (2026-12-13):** Table designer
has multi-line paste box + "Fill table from pasted text"; parser auto-selects tab if first row has tab,
supports quoted fields (commas/newlines/`""`), strips CR, resizes max 8×8, reports unclosed
quote or over-limit errors. **Specs with rules/fixed width (2026-12-13):** spec parser ignores `|` so
`|l|c|` still accepts column alignment; `p{…}`/`m{…}`/`b{…}` count as one column for insert/delete (no
alignment change), and deleting a column with two adjacent `|` removes one `|`; previously `@`, `>`, `<`, `*`
left for manual edit.
Unit tests for bars, fixed width and decorated specs. **Decorated/repeat specs (2026-12-15):**
`@{}` ignored when counting columns, `>{…}`/`<{…}` attach to the adjacent column so alignment only changes
the core character and insert/delete preserve decoration; `*{n}{spec}` expanded on read (alignment shows all columns,
cap 256) and on edit rewrites the whole spec in explicit form; malformed/oversized spec still returns `None`
for manual edit (source fallback). Unit tests for decorated/repeated/malformed. **Merged cells (2026-12-15):**
tables with `\multicolumn`/`\multirow` are marked `complex` in `tables.cells`; every structured edit
(`set_cell`, row–column insert/delete, paste, alignment/rules) is rejected in engine and the Table cells dialog
only shows a message to edit in source (no cell editing). Tests for `complex` + engine rejection keeping
text unchanged. **Typst table (2026-12-13):** designer recognizes
a Typst project and generates `#table(columns: n, table.header(...), …)`; with caption/label wraps
`#figure(...) <label>`; cell escape `\ [ ] # $ @`; Booktabs hidden. Has source unit test. **Paste into
existing table (2026-12-14):** Table cells dialog has CSV/TSV paste box + "Paste into cells", using the shared
parser; engine `tables.paste_cells` fills from selected cell right/down, rejects overflow or cells with unescaped `&`,
`\\`, newline, unbalanced brace; one transaction/undo. Tables, engine/UI tests. No automatic escaping of raw data yet.

**TC08 live preview v1 (2026-12-12):** Equation designer dialog shows a preview right under the
formula field: 400 ms debounce, runs in background via `pho-typeset_build::render_math` in temp
directory (standalone + amsmath/amssymb/mathtools + single-line macros from main file preamble), cancels old
run when formula changes, does not modify source and does not call TC05. Only runs when project has approved
compile; otherwise dialog shows a hint. Compile error shown verbatim. Limitations: other preamble packages
not in preview (single-line macros only), environment-style formulas inserted as-is, number/label not shown
in image yet. **Typst preview (2026-12-13):** `render_typst_math` compiles
a temp document (`#set page(auto)`, `$ formula $`) with external Typst; MathPreview uses same
debounce/cancel, designer recognizes a Typst project and inserts `$ formula $` + `<label>` (hides numbered
checkbox). Real compile test runs when Typst is present (passed on this machine). **Typst macros
(2026-12-15):** `typst_macros` extracts single-line `#let` definitions (or multi-line with balanced braces,
cap 50/16 KiB) from Typst main buffer/file, `render_typst_math` prepends them before `$ formula $`; tests
for source document + extraction. **Number/label in preview (2026-12-15):** preview uses
`EquationDesigner::preview_body`: LaTeX equation with Numbered compiles as `\begin{equation}`
(shows `(1)`) plus `\label`; Typst with label adds `#set math.equation(numbering: "(1)")` and
`<label>` in temp document; dialog also shows "Equation label: …" line under preview when label exists.
Unit test for preview body. Does not load `#set` from Typst preamble yet.

**TC09 Figure designer (2026-12-11):** Insert → Figure designer… (LaTeX): choose image via
    file picker and save project-relative path, caption/label, width full/half/natural;
    `\includegraphics{\detokenize{…}}` so names with `_`/space still read. Absolute path/`..`
    blocked in dialog; app checks image exists and is inside root (canonicalize) before inserting.
    Unit test + app regression; compile smoke using latexmk with real PDF image. No custom
    placement beyond `[htbp]`, does not edit existing figures.
    **TPL multi-file v1 (2026-12-11):** Report/Book templates have extra `sections/*`/`chapters/*`,
    main `\input`s them; dialog shows file list (`Template files: …`); creating project writes main
    + each subfile via staged `persist_noclobber` in the new folder, blocks non-project-relative path,
    rolls back written files if one fails. Regression for subfiles and compile smoke with latexmk
    (PDF created). No offline/rendered gallery preview, license/dependency metadata or ZIP template import yet.
    **TPL provenance (2026-12-11):** dialog shows each template's provenance
    ("Original PHO Typeset template · MIT OR Apache-2.0", with Vietnamese translation); does not claim
    third-party publisher or assets. Rendered preview/gallery and ZIP import still open.
    **ARCH-01 increment (2026-12-11):** release/quit flow (`request_release`,
    `request_main_reset`, `finish_release`, `finish_quit`) moved to `lifecycle.rs`; condition
    "awaiting decision/quit approved" consolidated in `lifecycle_blocked()`, shared by dashboard,
    build guard and shortcuts. Behavior unchanged, all old lifecycle tests still run; `AppDialog` host
    or session/build not separated from the app struct yet.

F01–F07 verification table (code read, not just review):

| ID | Evidence at `e300e5f` |
|---|---|
| F01 | `pdf_pane.rs` uses `last_good_pdf().or(main.pdf)`; Export gate `loaded_pdf`, no provenance/stale |
| F02 | `DashboardAction::Resume` only changes `screen`; project click goes through `resume_project` with refresh/empty-tab |
| F03 | `resume_project` calls `Project::open_with_main` multiple times; opening project also preflights + refreshes |
| F04 | `can_open` blocks trashed records but Back to editor bypasses session/record policy |
| F05 | Bulk Archive/Trash appear in every section, not by record state |
| F06 | Dashboard returns before shortcut handler; menu/palette/shortcut do not share command table |
| F07 | `std::fs::read` reads the whole PDF, including disk-adopted PDF, no bound/identity |

Gate: `cargo test --workspace`, clippy `-D warnings`, fmt,
`REQUIRE_SNAPSHOTS=1 sh scripts/ui-check.sh`; every PDF/recovery change must have a regression.

## 1.3. Expanded roadmap — selective TeXCraft ideas (2026-12-10)

Integrates proposals from the TeXCraft addendum as requested; this is **proposed backlog, not a
done feature, approved dependency or release commitment**. This section is the main tracking place,
no duplicate tickets for §1.2. TeXCraft reference at revision
`210b1f195b3c2e889866ff8aff8dca33d5b8a5c3`: rechecked README, workspace/buffer
manifests, integration notes and testing docs. Did not read external implementation source, run
benchmarks or native QA; conclusions below distinguish upstream documentation from runtime verification.

Local comparison baseline: `94a75e2b1c16750b4f704279293232a8a3e5d251` on
`feat/pdf-freshness`. F01 has an implementation, pending regression and acceptance/runtime at
release; the evidence table at `e300e5f` in §1.2 is history, not a basis to conclude F01 is undone.
PR #10 merge commit `1d015df` is in the local object database but is not an ancestor
of this HEAD; remote state was not verified during this update.

### Order and boundaries

- **Do not change §1.2 priority:** QA-01/02 P0; F04, F02, ED-01 and QA-03 P1 before F06 P2.
  F07/F03/F05, workspace identity/bibliography buffer and packaging were backlog at this
  review; see the later F05 metadata Remove increment in §1.2 and F07 implementation in §10.17.
  WIZ/DASH/TPL/ARCH/ED-02 remain Preview 4 P3; TC labels do not raise their priority.
- Local-first, LaTeX **and** Typst; Source is canonical data, Visual is only a projection.
  Do not force both languages to share a parser or generate LaTeX in Typst files.
- **License gate before reading source/cloning/building:** check license/NOTICE and dependency closure
  at the specific revision. Do not read/link GPL/LGPL/AGPL source; do not use TexLab. Unclear license
  stops at metadata/documentation; running an external process does not exempt this rule.
- Compiler remains an external process; do not bundle/link TeX distribution or Typst. Do not change
  pinned craft-libs/egui revision in this feature; upgrading the revision is a separate change.
- New UI uses `craft-ui`/`craft-theme`, `AppDialog`, `i18n::t` + Vietnamese translation and
  keyboard/focus/AccessKit/live-region/contrast checklist. New assets must have license and be in `ATTRIBUTION.md`.
- AI off-by-default; keep exact request preview and explicit Send per `AI-PLAN.vi.md`.
  No manuscript transmission, network enablement, build or trust grant implicitly through automation.

### retex license check result (2026-12-10)

- `git ls-remote` identifies upstream `main`/HEAD as
  `50ab4fb6060cd8ff4d8d038413497653e9775b3b`.
  [LICENSE at this revision](https://gitlab.com/severin-lemaignan/retex/-/raw/50ab4fb6060cd8ff4d8d038413497653e9775b3b/LICENSE)
  is **CC0 1.0 Universal**;
  [workspace manifest](https://gitlab.com/severin-lemaignan/retex/-/raw/50ab4fb6060cd8ff4d8d038413497653e9775b3b/Cargo.toml)
  declares `CC0-1.0`, and the
  [retex-engine manifest](https://gitlab.com/severin-lemaignan/retex/-/raw/50ab4fb6060cd8ff4d8d038413497653e9775b3b/crates/retex-engine/Cargo.toml)
  inherits the workspace license. **TC05 is no longer blocked by unclear original license**; CC0 is not in
  the GPL/LGPL/AGPL group excluded by the repo.
- Checked dependency/feature metadata and upstream lockfile in the section below; the result is a
  **registry license review**, not a clearness of per-file provenance, third-party notices,
  fixtures/fonts/packages or final feature/target graph. Do not infer all dependencies
  are CC0; `retex-data` has its own license and is excluded from the POC configuration.
- TC05 stays **conditional research**: next step is finalizing feature/target graph, NOTICE and
  a minimal external-worker design. Do not link/bundle TeX distribution or Typst; an external
  process is not automatically a sandbox. No new dependency, binary distribution or production approved yet.
- **TexLab differs from retex:** [TexLab](https://github.com/latex-lsp/texlab) is an LSP language server
  for LaTeX/BibTeX, not a PDF-building compiler. Upstream repo states **GPL-3.0**; policy
  `CLAUDE.md` still excludes TexLab, unchanged by retex's CC0 result.

### retex 2.10.4 dependency review (2026-12-10)

**Scope:** crates.io metadata for release `2.10.4` and
[upstream Cargo.lock at `50ab4fb`](https://gitlab.com/severin-lemaignan/retex/-/raw/50ab4fb6060cd8ff4d8d038413497653e9775b3b/Cargo.lock).
The lockfile contains **242 packages: 215 registry + 27 workspace**, including dev/optional/WASM/Python
and many targets; not all of it is the worker's runtime closure. Lockfile SHA-256:
`8a3f5d9fed756c430c855a342f908e5fe8bfb1194db68c71cd79cbc46a2da896`.
Read metadata only, did not download implementation source, run build scripts or compile.

**Scan result for 215 registry packages:** queried each `name/version` via
`https://crates.io/api/v1/crates/{name}/{version}`; **215/215 have a license declaration**, no
fetch errors, registry checksums matched all 215 lockfile checksums. This is metadata comparison only,
archive content not verified. No mandatory GPL/LGPL/AGPL declaration in this set:
`r-efi 6.0.0` has `MIT OR Apache-2.0 OR LGPL-2.1-or-later` so MIT/Apache can be chosen instead of
LGPL; do not block just because the license string contains LGPL. Workspace packages, especially
`retex-data`, **are not part of this 215 registry package conclusion**.

Obligations that must not be dropped when creating NOTICE for the actual artifact:

| Package/version in lockfile | License declaration / work needed |
|---|---|
| `jpeg-encoder 0.7.1` | `(MIT OR Apache-2.0) AND IJG`: choose MIT/Apache **and** keep IJG obligation |
| `ring 0.17.14` | `Apache-2.0 AND ISC`: must satisfy both, do not pick one |
| `unicode-ident 1.0.27` | `(MIT OR Apache-2.0) AND Unicode-3.0`; keep Unicode notice when present in artifact |
| `yoke 0.8.3`, `yoke-derive 0.8.4`, `zerofrom 0.1.8`, `zerofrom-derive 0.1.8` | `Unicode-3.0`; check specific version and notice in final graph |
| `webpki-roots 1.0.11` | `CDLA-Permissive-2.0`; trust roots data has its own license, do not call it MIT |
| `target-lexicon 0.13.5` | `Apache-2.0 WITH LLVM-exception`; keep license/exception text |
| `brotli-decompressor 5.0.3` and legacy declarations with `/` | Do not rewrite into SPDX `AND`/`OR`; check license text before distribution |

**Remaining before build/distribution:** OS/feature graph resolved in next section; needs
recheck in integrated workspace and native builds. Exact pin does not freeze transitive versions, so
a separate POC lockfile must be kept.
Review license/NOTICE and provenance of files/native payload actually packaged, not only registry
`license` field. Have not run RustSec/CVE audit or proven sandbox safety. retex metadata MSRV
is Rust 1.88, lower than the workspace's `rust-version = "1.98"`; native C toolchain still
requires separate checking. Conclusion **no mandatory copyleft blocker from scanned registry metadata**,
not production approval or full legal certification.

| Branch / metadata evidence | Conclusion for POC |
|---|---|
| [retex dependencies](https://crates.io/api/v1/crates/retex/2.10.4/dependencies): engine/font/image/lua/pdf/bib/lsp/fragments/odf/pdfx/svg/synctex/texlive plus many non-optional dependencies | Broad umbrella crate; `default-features = false` **does not** remove all engine/image/Lua or make it a small language service |
| [retex feature map](https://crates.io/api/v1/crates/retex/2.10.4): default = `download`, `jxl`; `download` enables archive + `retex-texlive/download`; `bundled` enables archive + `retex-data` | Planned POC worker config `retex = { version = "=2.10.4", default-features = false }`, no `download`/`bundled`/`jxl` before needed. Proposed config, **not yet added to Cargo.toml**. Turning off download feature does not replace network/trust enforcement at process boundary |
| [retex-data 2026.1.0](https://crates.io/api/v1/crates/retex-data/2026.1.0) declares license `non-standard`, describes TeX Live `core` bundle archive; optional dependency of `retex`, appears in workspace lockfile | **Do not enable `bundled`, do not distribute retex-data**: license not covered by the CC0 umbrella, and bundling TeX distribution violates current policy. Package in lockfile does not mean POC enabled it |
| [retex-lua dependencies](https://crates.io/api/v1/crates/retex-lua/2.10.4/dependencies): `mlua` with `lua53,vendored`; lock records `mlua 0.11.6` → `mlua-sys 0.10.0` → `lua-src 550.0.0`, `luajit-src 210.6.6+707c12b` | Has native vendored/build-tool dependency; needs C compiler and NOTICE review for actual artifact. `vendored` metadata activates both source packages, **not enough to conclude LuaJIT is compiled when choosing lua53**. Do not confuse vendored Lua with bundled TeX distribution |
| `libmimalloc-sys 0.1.49` → `cc`; `landlock` Linux only; `windows-sys` Windows only | Do not treat Rust-only or three-OS sandbox as equivalent; check native toolchain, kill/cleanup and permissions per OS. Workspace `unsafe_code = forbid` does not prove third-party native code uses no unsafe |
| [retex-lsp 2.10.4 dependencies](https://crates.io/api/v1/crates/retex-lsp/2.10.4/dependencies): normal only `retex-diag ^2.10.4` and `serde_json ^1.0`; `retex-diag` has no normal/build dependencies; retex-lsp package declares CC0-1.0 | **TC04 has a small evaluation path, separate from compiler**: choose retex-lsp directly, do not pull umbrella retex just for completion/hover. API/capability still needs POC verification; do not infer full TeX compatibility from small dependency |

### Graph by OS/features — resolver check (2026-12-10)

Ran **20 `cargo metadata --filter-platform` calls** on an independent probe project outside the repo,
root dependency exact `=2.10.4`, one separate lockfile per profile; first resolve creates lockfile,
subsequent targets use `--locked`. This is a **fresh resolution from the current registry**, not
a replay of the audited upstream Cargo.lock above; transitive versions changed. Cargo downloads
package archives to read manifests, did not read implementation manually, did not run build scripts,
`build`, `test` or binaries. Did not modify PHO Typeset dependencies/lockfile.

Unique `name/version` package counts reachable through normal/build edges from probe root after target
filter, **including retex/retex-lsp but excluding probe root or dev-only edges**:

| Profile | Linux x86_64 GNU | Windows x86_64 MSVC | macOS Intel | macOS ARM64 |
|---|---:|---:|---:|---:|
| `retex`, `default-features=false` | 131 | 130 | 128 | 128 |
| `retex`, default (`download+jxl`) | 183 | 183 | 180 | 180 |
| `retex`, no defaults + `download` | 164 | 164 | 161 | 161 |
| `retex`, no defaults + `jxl` | 150 | 149 | 147 | 147 |
| `retex-lsp`, no defaults | 7 | 7 | 7 | 7 |

Targets respectively: `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`,
`x86_64-apple-darwin`, `aarch64-apple-darwin`. Counts are dependency/build surface, **not**
number of packages linked into artifact, compile time or binary size. Cross-target
metadata run on Linux host is not a native cross-build; host/proc-macro/build-script
feature resolution and actually compiled native branch still need checking with builds on each OS.

**Branches verified in the resolve graph:**

- Minimal Linux adds `landlock 0.4.8`, `enumflags2 0.7.12`, `enumflags2_derive 0.7.12`
  compared with minimal macOS. Windows substitutes `windows-sys 0.61.2`, `windows-link 0.2.1`.
  macOS Intel/ARM64 same package set/count in this resolve; does not prove sandbox/runtime
  equivalence. No Landlock dependency on macOS/Windows.
- All four minimal graphs still contain `mlua 0.11.6` (`lua53,vendored`), `mlua-sys 0.10.0`,
  `lua-src 550.0.0`, `luajit-src 210.6.6+707c12b`, `libmimalloc-sys 0.1.49`, `cc 1.13.0`.
  Reachable LuaJIT source package does not prove LuaJIT engine is compiled; build script
  not run. Minimal has no `ureq`, `rustls`, `aws-lc-sys`, `jxl-oxide` or `retex-data`.
- `download` adds HTTP/TLS/archive: `ureq 3.6.0`, `rustls 0.23.48`, `ring 0.17.14`,
  **`aws-lc-rs 1.19.0`/`aws-lc-sys 0.47.0` and `cmake 0.1.58`**, plus `tar`, `lzma-rust2`,
  `sha2`, trust roots. Not just a Rust HTTP dependency: native crypto/build-tool surface
  grows. `aws-lc-sys` declares a compound license with multiple `AND`; must keep full third-party notices.
- `jxl` adds 19 packages on checked targets, including `jxl-oxide 0.12.6`, `jxl-*` group,
  Brotli and tracing; does not auto-enable `download`. Default combines both branches.
- Standalone LSP only 7 packages: `retex-lsp 2.10.4`, `retex-diag 2.10.4`,
  `serde_json 1.0.157`, `serde_core 1.0.230`, `itoa 1.0.19`, `memchr 2.8.4`, `zmij 1.0.23`.
  No compiler/Lua/image/network/native C dependency in this graph; still must check actual API
  before claiming it provides enough semantic features needed.
- `bundled` only ran **`cargo generate-lockfile` (index-only)**: resolve has
  `retex-data 2026.1.0`; did not download payload or run full target graph for this rejected profile.
  The `bundled → retex-data` edge is not target-gated in manifest metadata; no need to build four
  OSes to reconfirm reason for rejection. Do not report target-filtered counts for this profile.

Every package in the 20 graphs has license metadata; no mandatory GPL/LGPL/AGPL declaration.
This is registry manifest metadata checking, different from the upstream 215 package/version set and
does not replace NOTICE/provenance audit. Do not infer from `default-features=false` that features cannot
be re-enabled: if another dependency pulls the same crate with `download`, Cargo unifies features;
POC must check graph **in the actual integrated workspace** and fail when a forbidden feature appears.

**Reproduction:** minimal probe with dependency `retex = { version = "=2.10.4",
default-features = false }`; change features/root crate per table, run
`cargo metadata --format-version 1 --filter-platform <target> --locked`, walk
`resolve.nodes[].deps[].dep_kinds` normal/build from `resolve.root`. If no lockfile yet,
first resolve without `--locked`; then save lockfile, do not compare counts with a future fresh resolve.
Minimal probe lockfile SHA-256:
`b55b270a24b4ca54ba37011addf80f1cce76b0d3c542798bb6b56d8067760236`;
standalone LSP:
`f3bded4179821b6bac6d5116eae4e041cc6329355e81fb660db33fe46c926b87`.
Probe lockfiles are temporary research data, not yet added to repo; when starting POC, save the
approved lockfile and rerun these checks on native environments, do not use hashes instead of files.

**Decision:** choose minimal external worker for TC05 and standalone LSP for TC04 to try;
no default/download/bundled, JXL only after need and benchmark. Graph gate checked for
above configs; native build/cleanup/sandbox, API/compatibility, NOTICE/provenance and
RustSec/CVE remain. No production permission or automatic toolchain/package download yet.

### LICENSE/NOTICE review — actual archives (2026-12-10)

Inventoried **186 package/version** in the union of 20 graphs above, read **315 legal files**
(names LICENSE/LICENCE/COPYING/COPYRIGHT/NOTICE/AUTHORS/PATENTS/THIRD-PARTY and variants), including
legal files in vendored directories; did not read implementation/build scripts, did not extract
or run archives. Minimal + standalone LSP has **133 package/version**, found 216 legal
files; 23 packages have no file matching the naming pattern. No file with basename NOTICE found
in this inventory scope; **no file named NOTICE does not mean no attribution
obligation**, or no legal notice in README/header not checked.

| Group | Actual evidence and handling before distribution |
|---|---|
| 22 crates `retex* 2.10.4` in minimal/LSP | Archives do not include a separate legal file. `.cargo_vcs_info.json` of `retex` and `retex-lsp` points to `50ab4fb6060cd8ff4d8d038413497653e9775b3b`, matching checked upstream CC0 LICENSE. Add CC0 copy with source/revision to third-party license set when packaging; check release provenance of each other crate. Missing license file in crate **does not turn CC0 into a forbidden license**, but do not report package has self-sufficient legal materials |
| `mlua-sys 0.10.0` | Archive does not include license file. VCS metadata points to `e7fa8d75bb3947648605562694d03c1ce4c82b20`, path `mlua-sys`; [root LICENSE at exact commit](https://raw.githubusercontent.com/mlua-rs/mlua/e7fa8d75bb3947648605562694d03c1ce4c82b20/LICENSE) is MIT, copyright A. Orlenko 2019–2021 and rlua 2017. Include this exact license text with provenance in materials; check subcrate scope when approving POC |
| `mlua 0.11.6`, `lua-src 550.0.0` | Have license text: mlua keeps both Orlenko + rlua; lua-src LICENSE includes wrapper Orlenko **and Lua.org/PUC-Rio**. Do not just write "Lua — MIT" or drop native Lua copyright when distributing worker |
| `libmimalloc-sys 0.1.49` | Has wrapper `LICENSE.txt` (Octavian Oncescu) and `c_src/mimalloc/v2/LICENSE`, `v3/LICENSE` (Microsoft/Daan Leijen). Keep wrapper license + native version actually used; graph has not determined which C version is compiled |
| `luajit-src 210.6.6+707c12b` | Has wrapper LICENSE and `luajit2/COPYRIGHT`, including Mike Pall, Lua.org/PUC-Rio and dlmalloc public-domain statement. If distributing source/cache must keep those materials; reachable graph has not proven LuaJIT is in worker binary. Do not assign license to artifact from package presence alone |
| `jpeg-encoder 0.7.1` | Has MIT, Apache and `LICENSE-IJG`. IJG requires documentation when distributing executable stating **"this software is based in part on the work of the Independent JPEG Group"**; source distribution keeps legal text and states modifications. However the IJG file begins by describing itself as **"Chromium-local"**, saying upstream lacks the file: this is a provenance warning needing comparison with upstream/release archive before finalizing NOTICE, do not edit/fabricate source or treat clearance as complete |
| `unicode-ident 1.0.27`, `yoke/zerofrom` and derive crates | Have Unicode license text; keep copyright/permission notice in copies or documentation. For unicode-ident must satisfy `(MIT OR Apache-2.0) AND Unicode-3.0`, do not pick MIT to drop Unicode notice |
| Remaining MIT/BSD/ISC/Zlib group | Keep license/copyright/disclaimer exactly matching distributed file and version. BSD has binary redistribution condition and no-endorsement; a single SPDX link does not replace notice text. Choose permissive alternative for `OR`, keep all `AND` components |
| Optional `download`: `ring 0.17.14` | Legal files have `LICENSE`, `LICENSE-BoringSSL`, `LICENSE-other-bits`, once_cell licenses and fiat LICENSE (this file references AUTHORS, needs extra attribution check). If re-enabled, do not just copy top-level ISC license; keep license material for third-party code actually distributed |
| Optional `download`: `aws-lc-rs 1.19.0`, `aws-lc-sys 0.47.0`, `webpki-roots 1.0.12` | AWS-LC has large license texts including third-party conditions; inventory does not replace review of each built native part. CDLA-Permissive 2.0 of roots §2.1 requires providing agreement text when sharing Data; does not apply to every PDF output as if PDF contained the trust-root dataset |
| Optional JXL: `brotli-decompressor 5.0.3`, `alloc-stdlib 0.2.4` | Actual Brotli LICENSE is BSD-3-Clause with binary attribution + no-endorsement; do not guess `/` in registry is `AND`/`OR`. alloc-stdlib has no legal file per pattern; if enabling JXL need license/provenance for exact release before distribution |

**Additional release acceptance (not done):**

1. Save selected lockfile + package checksum, selected license branch, source/path and exact
   legal text for dependencies/native/data **actually distributed**, distinguishing runtime, build-only,
   source package and test fixture. Do not put fonts/test assets into the app merely because they are in a crate.
2. Package third-party license materials with installer/archive and allow offline opening from About/Legal;
   add IJG acknowledgement if artifact contains jpeg-encoder. Do not call this compilation a mandatory
   NOTICE file common to every license; Apache NOTICE only needs preserving if upstream has a
   relevant notice per license, beyond other LICENSE/copyright obligations.
3. Resolve missing-package legal material for retex/mlua-sys and IJG provenance warning;
   check package checksum against registry and compare release source when anything unusual appears before
   distribution. Do not conclude malicious/tampered from odd wording alone.
4. Rerun per artifact/native build of each OS after integration, review RustSec/CVE and sandbox
   separately. This pass **did not create production NOTICE or add dependencies**, did not clear binaries;
   missing items are distribution gates, not a default ban on further local research.

### TeXCraft architecture review and adoption decisions

| Upstream evidence at `210b1f1` | Conclusion for PHO Typeset |
|---|---|
| [README](https://github.com/skadge/texcraft/blob/210b1f1/README.md) describes retex as typesetting engine and language server; [workspace manifest](https://github.com/skadge/texcraft/blob/210b1f1/Cargo.toml) declares `retex = "2.10.4"`, `retex-lsp = "2.9"`, no TexLab | Do not describe TexLab as a TeXCraft component. Checked manifest/README does not prove TexLab was never used in every version; this conclusion is for the referenced baseline |
| [Integration notes](https://github.com/skadge/texcraft/blob/210b1f1/docs/retex-changes.md) describe `retex_lsp::Server` **in-process**, `Server::handle` accepts JSON-RPC notifications and typed queries for completion/hover/definition/code actions | TC04 is not by default an LSP subprocess. Spike can choose typed local API or external LSP after checking dependencies; compiler-process rule does not itself forbid in-process language service. Keep API minimal per need, do not build provider framework in advance |
| Same notes describe desktop using `retex::Worker` with preamble snapshot, progress over channel; has **in-process fallback** if worker does not start, CLI/tests also in-process; cancel keeps worker/snapshot | Only learn persistent worker/invalidation; **do not copy in-process fallback** into TC05. Unstarted build worker must report error, not switch backend or trust implicitly. Do not claim upstream worker meets project policy/sandbox before trying |
| Workspace license `MIT OR Apache-2.0`; `texcraft-buffer` inherits workspace license, declares `ropey`; workspace selects `ropey = "1.6"`, no default features, `simd` | Basis for TC03 spike; do not copy code, pin version/features or upgrade Craft per upstream automatically. This metadata is not a benchmark or clearance of every dependency |
| [Testing docs](https://github.com/skadge/texcraft/blob/210b1f1/docs/testing.md) describe random model edits + window typing/composition/undo/redo + scripted writing sessions, seed/corpus and reduced reproducer | TC06 learns the test method; use PHO Typeset's own tests/fixtures, do not treat upstream case count or results as project acceptance |

**Package metadata verified separately:** [retex 2.10.4](https://crates.io/api/v1/crates/retex/2.10.4)
and [retex-lsp 2.9.0](https://crates.io/api/v1/crates/retex-lsp/2.9.0) declare **CC0-1.0**;
[ropey 1.6.1](https://crates.io/api/v1/crates/ropey/1.6.1) declares **MIT**. These are concrete
versions checked, **not confirmation of actual versions in TeXCraft's lockfile**:
`"2.9"`/`"1.6"` are semver requirements, not exact pins. No dependency version chosen for
PHO Typeset or full closure checked. Do not use retex `main` license to infer every release.
**Update 2026-12-12:** when pinning `retex = "=2.10.4"`, cargo selects `retex-lsp 2.10.5` (not
2.9.0) because umbrella requires `^2.10.4`; pinning 2.9.0 at the same time conflicts.

**Separate goals:** TC03 is storage/transactions; TC04 is language services; TC05 is build
engine. TC04 does not need TC05 in production, TC03 does not need retex. PHO Typeset currently
has completion/definition and bibliography import; TC04 expands semantic coverage, not
replaces existing capabilities just to resemble TeXCraft. DOI/Zotero/RIS/CSL-JSON integration stays as is.

### Backlog and minimum acceptance

Groups below are exploration order **after the reliability gate**, not replacing §1.2 priority.
Every source change must have revision check, undo/recovery and reject applying stale results.

| ID | Minimum scope / mapping | Acceptance before expanding |
|---|---|---|
| TC01 | **Extends F06**, no new ticket: typed command catalog with ID, scope, enabled predicate, handler shared by menu/palette/shortcut/toolbar; JSON adapter later | Ctrl+O/New Project consistent on Dashboard/Editor; do not cross modal/text field; every entry point checks same predicate. Use existing dependency first, do not upgrade Craft just for a registry |
| TC02 | **Extends ED-01**: detect content/base and file identity, coalesce events or bounded polling; clean reload, dirty must ask. v1 compare/keep mine/take theirs/save copy; three-way merge for v2 | External edit before/during Save, delete/rename/atomic replacement, path alias, recovered draft, Cancel and undo; no silent overwrite. Keep mine must confirm overwrite; take theirs keeps recovery path. State remaining race clearly, do not treat mtime check as atomic compare-and-swap |
| TC03 | **Rope Buffer & Transactions**: transaction API with revision, non-overlapping edits, inverse and selection; plan Rope spike (`ropey` is a candidate) and integrate incrementally after benchmark/license gate, keep current buffer as baseline/rollback | Grouped typing/paste/format undo; correct UTF-8/UTF-16/grapheme, Telex/IME, tab switch and crash recovery; no full-buffer conversion every frame. Compare baseline 5k/50k/100k lines before migration decision |
| TC04 | Extend existing completion/index, then provider adapters when needed; `retex-lsp`/Tinymist are only candidates awaiting license review, **no TexLab** | Cross-file cite/label from unsaved buffers; correct offsets; revision/project-tag async result, cancel/stale invalidation; missing provider still uses fallback; quick fix only applies on selection and has undo |
| TC05 | **Conditional research**: CC0 original license and dependency metadata checked; POC `=2.10.4` no default features, no bundled/retex-data; finalize target graph/NOTICE and external-worker architecture before build; no production approval yet | Reproducible compatibility matrix + benchmark, security review, cancel/kill/cleanup on three OSes; preserve F01 provenance/last-good PDF; no silent compiler fallback, no speedup promise. If gate fails, stop and keep current external toolchain |
| TC06 | Structured edits on existing scanner/model first: source ranges and minimal transactions; do not rewrite whole document | No edit means Source→Visual→Source unchanged; bytes outside edited range stay byte-for-byte, unknown/ambiguous macro goes to Source. Random-edit/scripted-session tests with seed/reproducer, malformed input, Unicode/IME and undo/redo |
| TC07 | Table Editor, **concretizing ED-02**: `tabular` subset first, cell/row/column/alignment/caption/label, CSV/TSV paste; separate Typst adapter | Keep comments, escaped ampersand, nested math and untouched cells; unsupported structure goes to Source; one undo per operation. `tabularx`/span only added when roundtrip is safe |
| TC08 | Equation Editor, **concretizing ED-02**: palette/template, inline/block, label/numbering; preview via existing pipeline, independent of TC05 | Respect macros/preamble; error/cancel does not modify source before Apply; correct paste/undo; separate Typst renderer and syntax |
| TC09 | Figure/caption: picker/drop, relative path, width/options/caption/label via existing safe file mutation pipeline | No-clobber/path containment, image limits, missing/replaced asset; keep custom options and source undo. Cancel leaves no partial import; source undo does not delete user asset |
| TC10 | `.bib` Source/Tabular on bib service and unsaved buffer; search/sort, common fields, copy key/source jump; do not create a second bibliography store | Only edit target field; keep comments/macros/unknown fields/Unicode; incomplete entry kept and reports error; undo, do not silently delete cited entry; keep existing Zotero/DOI/RIS/CSL-JSON |
| TC11 | DOI/arXiv lookup with consent, duplicate review, missing/unused citations; multi-file key rename is a later stage after TC03 cross-file coordination | Preview affected files; malformed/conflict/stale match must block; Cancel before Apply changes nothing; apply error has clear rollback/recovery, do not assume multi-file filesystem atomicity. Do not fabricate references or auto-delete unused entries |
| TC12 | Snippets/tab stops, comments/folding and project replace preview; simple parts can come before storage migration | One undo/expansion, correct caret/tab/escaping/cancel; replace skips unchecked files and rejects stale matches; regex has resource budget; multi-cursor/Vim later after core |
| TC13 | Multi-file/publisher templates, **concretizing TPL/WIZ**: offline gallery, provenance/license/dependency and tree/rendered preview | No-clobber, Cancel writes nothing, ZIP path/size limits; per-template/font/asset license; redistribute only when allowed; personal templates later |
| TC14 | Beamer optional track: reuse PDF navigation, slide/overlay overview and presenter/fullscreen; separate editor after TC06 | Source/slide mapping not stale, correct overlay grouping, keyboard accessible, show last-good PDF state; do not claim support for every Beamer macro |
| TC15 | Local Git opt-in: detect/init/status/diff/commit/history, branch after dirty-session guard; remote/OAuth later | User selects files to commit, no auto-init/upload/credentials; no destructive reset; checkout does not overwrite dirty session; recovery independent of Git, depends on TC02 |
| TC16 | Local review comments/reply/resolve and accept/reject suggestion; separate metadata, anchor via transaction; Git optional | Rename/edit/undo anchor correct, orphan/stale shown; conflicting suggestion does not overwrite; export/share has consent. AI suggestion still follows current request boundary |
| TC17 | MCP stdio local, read-only discovery/info/search/diagnostics first; write/build only opt-in via TC01 semantics | Explicit roots and session identity, block traversal/symlink escape/disabled-command bypass; no implicit shell/network/credential; write has diff/approval, cancel/recovery; audit log contains no secret/source by default |
| TC18 | Source-aware spell/grammar, skip math/code/macros appropriately; local first, optional external per AI/privacy boundary | Offsets and stale rejection, per-rule ignore, offline fallback; do not auto-apply or send unpublished manuscript; do not fabricate citations/results |
| TC19 | Submission preflight reusing F01 + diagnostics: unresolved cite/ref, asset, overfull box, font/metadata/size when backend supports | Report warnings/errors/unknown, source links, rule/validator version and stale PDF state. PDF/UA/PDF/X only when a real validator confirms, do not trust engine claims as compliance |

### TC03 — Rope Buffer & Transactions plan

Rope is a planned item, not just an optional note; not committed to be on by default
or promising speedup before measuring. Do not add a separate abstraction/crate if the current module suffices.

1. **Baseline and license:** choose `ropey` revision/version after license/dependency check; measure
   storage edit alone and full editor frame on the same 5k/50k/100k line fixtures.
   Workload includes insert/delete start–middle–end, long lines, large paste, replace and undo/redo; record p50/p95,
   RAM and machine/build/cache config, do not equate microbenchmark with real typing speed.
2. **End-to-end spike:** transaction API usable with current storage first; connect Rope to
   an experimental editor path behind a feature flag. Use slices/chunks or needed ranges,
   do not convert whole buffer to `String` every frame; measure bridge cost with widget separately.
   Highlight/layout only invalidates affected part when feasible; Rope does not replace this step.
3. **Incremental migration:** wire search/completion, diagnostics and source mapping in turn,
   Source/Visual, undo/selection, external changes, save/recovery. Save keeps bytes,
   Unicode and line endings outside edits; write error does not lose buffer/draft. Keep old backend for
   rollback during trial, do not maintain two independent canonical texts.
4. **Regression and default decision:** one seeded test compares Rope edit sequence against
   `String` as oracle (content, ranges and undo/redo); check UTF-8/UTF-16/grapheme, Vietnamese
   Telex/IME preedit/commit/delete-surrounding, caret/selection, tab switch, stale async results and crash recovery.
   Only enable by default with measured benefit on large workloads, no regression at 5k lines, meeting
   typing frame p95 ≤ 4 ms gate and native QA. If bridge/layout eats the benefit, keep experimental,
   optimize the bottleneck or postpone migration; publish results instead of assuming Rope is faster.

**TC03 transaction lite (2026-12-11):** `BufferEdit`/`Transaction` (revision + before/after) in
engine; `apply_transaction` checks every `before` before changing buffer, `undo_last_transaction` only
reverts if revision unchanged and buffer still equals `after`; citation rename uses transaction so
one-step undo and stale-guard. Engine tests. No Rope yet, no origin tags/position marks,
UTF-16, external/AI origins or shared undo with editor.

**TC03 storage spike (2026-12-12):** `crates/engine/tests/rope_bench.rs` adds oracle of 500 random edits
(String vs `ropey`) and reports insert+delete cost in middle of buffer. Release on this machine:
50k lines String **57.7 µs/op** vs Rope **6.1 µs/op**; 100k lines **134.4** vs **5.1 µs/op**
(5k dev: 4.8 vs 0.7). Preliminary conclusion: Rope storage clearly faster but still far below 4 ms gate;
bottleneck is layout/highlight, so no basis to migrate editor just for storage yet. `ropey` is only
a dev-dependency of engine, not in production yet.

**TC03 frame harness (2026-12-12):** ignored test `editor_frame_timing` measures whole-app frame at
5k/50k/100k lines (change with `TYPESETCRAFT_PERF_LINES`), and `TYPESETCRAFT_PERF_GATE=1` fails when
typing p95 > 4 ms. **Release, this machine (wrap on):** 5k TextEdit typing p95 **3.54 ms** first,
**4.35 ms** later (median 3.2–3.8) — near/over threshold; line editor 2.31 ms. 50k: TextEdit
23.4 ms, line editor 8.5 ms; 100k: TextEdit 46.3 ms, line editor 18.4 ms; scrolling TextEdit
5k p95 5.2–5.3 ms, 100k 59 ms. Conclusion: 5k gate only passes inconsistently with TextEdit, passes with
line editor; 50k/100k far over threshold and Rope storage does not fix layout cost.
**Re-measured 5 times (2026-12-12):** TextEdit 5k typing p95 **4.65 / 3.92 / 3.97 / 3.92 / 4.22 ms**
(2/5 over); line editor **2.66 / 2.50 / 2.52 / 2.48 / 2.53 ms**. 100k: TextEdit typing p95
**46–47 ms**, line editor **18.4 ms**; scrolling TextEdit ~**59 ms** vs line editor **7.4 ms**.
Tried only laying out visible rows and skipping gutter paint: p95 nearly unchanged → cost is
whole-galley layout/paint of `TextEdit`, not line-number loop; lowering requires changing egui fork
or switching Code default to line editor.
**Decision (2026-12-12):** Code mode defaults to line editor — passes 5k gate (p95 2.48–2.66 ms)
and snapshot `snapshot_line_editor_matches_text_edit` confirms image matches TextEdit; `--text-edit`
or `TYPESETCRAFT_TEXT_EDIT=1` returns to TextEdit. 50k/100k still exceed 4 ms but line editor
is about 2.5–3 times faster and no longer regresses at 5k.

**TC11 checked rename (2026-12-31, supersedes historical rename scope below):** LaTeX-only projects, supported literal
LaTeX citation keys and exactly one unique parsed bibliography definition; checked disk/live samples
are bounded and exact, no metadata or unsupported macro edits. Preview issues a single-use token;
apply requires this token, refuses stale project/source bytes before opening tabs, changes buffers
only and keeps atomic Undo. Native confirmation and Cancel bind/revoke the token. MCP callers
must preview and pass the exact returned token to apply.

**TC11 rename v1 (2026-12-11):** Bibliography panel has Rename… per key; engine
`bib.rename.preview/apply` only changes token in cite commands of the **open buffer** (skips comments,
keeps `\ref` and other text), blocks duplicate new key or key with space/comma/brace, previews first and
confirmation lists files/count; apply marks buffer dirty, disk changes on Save; engine tests
and UI flow. Have not scanned/renamed unopened files, no one-step undo yet (waiting TC03), no entry key changes
in `.bib` or DOI/duplicate tooling. **Entry key (2026-12-13):** `bib.rename.preview/apply` now
also changes the key in `.bib` entry definition (opening buffer if not open, without changing active tab), using
`bib::key_range` to replace the exact token; preview lists the `.bib` file too, one-step undo restores both
citation and entry. **Unopened files (2026-12-15):** `bib.rename.preview` also scans every unopened `.tex`
file (reads project files, does not open tabs); `bib.rename.apply` opens those files as dirty buffers
(without changing active tab), puts them in the same transaction/undo; disk changes only on Save. Tests for preview
listing `extra.tex`, apply changing `main.tex`/`extra.tex`/`.bib` and undoing 3 edits. **Duplicate DOI
(2026-12-15):** `pho-typeset-bib` collects DOI (strips doi.org/`doi:` prefix, case-insensitive)
and adds warning issue `duplicate DOI … (also in file:line)` to Bibliography issues; DOI preview
after Crossref fetch has `duplicate_of` so dialog warns "This DOI is already in the bibliography as
{key}". Duplicate citation key already reported before. bib + engine tests.

**TC06 structured heading v1 (2026-12-11):** View → Headings… lists LaTeX headings with exact byte
range of the title (optional short title/nested braces/comment all handled); rename only
replaces that range via transaction, keeps every other byte, blocks stale range/unbalanced brace/newline;
engine + UI tests, disk changes only on Save. Added regression of 60 simulated renames checking every range after each edit, and fuzz of 200 random documents
for heading/table/preflight (range always in bounds and valid UTF-8). **Math/graphic structured
edit (2026-12-15):** `structures` scans formulas (`$…$`, `$$…$$`, `\(…\)`, `\[…\]`, math
environments) and `\includegraphics` (skips comment/escape, optional args, `\detokenize{…}`) with byte range
of body/path; engine `math.update`, `graphics.list`, `graphics.update` replace exact range via one
transaction/undo, block stale/unbalanced brace/early closing delimiter/path outside or missing image.
Unit tests for scanner + engine undo/stale tests. No Visual roundtrip yet.

**TC12 snippets v1 (2026-12-11):** Insert → Snippets… manages local snippets in
`snippets.json` in the recovery directory (bounded 256 KiB/200 items, atomic write), inserts at cursor with
`\n` as newline; storage roundtrip tests. No numbered tab stops, completion trigger,
per-project snippets yet; multi-cursor/Vim still open.

**TC10 usage v1 (2026-12-11):** Bibliography panel shows "{count} cites" for each entry via
`bib.usage`, uses the same scanner as preflight (skips comments) on open buffers and refreshes at most
once per second after revision changes; no network. **Project-wide (2026-12-13):** usage also scans
all unopened `.tex` files, caches by per-file mtime+length so unchanged files are not reread; sort
adds "Most cited"; tooltip changes to "Citations in the project". Tests for unopened files and
cache invalidation. **Typst (2026-12-13):** usage also counts `@key` in `.typ` files (skips `\@`);
same per-file cache. This is heuristic because `@key` in Typst can be a label/reference, not only
citation. **Live per revision (2026-12-15):** removed 1-second throttle; panel recalculates `bib.usage` whenever
buffer revision changes so citation counts update immediately while typing. UI test inserts citation then pumps
panel within the same second and sees count increase.

**TC12 multi-cursor v1 (2026-12-13):** Ctrl+D selects word below caret then adds next occurrence
as secondary selection; typing/paste/Enter/Tab/Backspace/Delete apply to every selection, secondary carets
are drawn and secondary selections highlighted; each operation is one undo (replaces whole buffer once). Secondary selection
is cleared on caret move/click/Esc/IME/Cut. Line editor test (two "one" → type X → one undo).
**Alt+click/column (2026-12-15):** Alt+click adds secondary caret at click position; Alt+drag creates
character-column rectangular selection across lines (clamped on short lines) as secondary selections, typing replaces
every line like multi-cursor; column ranges function test. Limitation: secondary selections not kept across
moves, replaces whole buffer so multi-cursor typing on very large files is slower than normal path.

**TC12 Vim v1 (2026-12-13):** `--vim`/`TYPESETCRAFT_VIM=1` or View → "Vim keys" enables
modal mode in Code editor (line editor): Normal/Insert, Esc (moves back one character like Vim), `i a h j k l
0 $ w b x dd gg G o O u`; status bar shows NORMAL/INSERT. Off in Visual. Line editor test.
**Visual mode (2026-12-13):** `v`/`V` select charwise/linewise, motion extends selection, `d`/`x`
delete, `y` copies to clipboard, `c` deletes and enters Insert, `v`/`V`/Esc exits; status bar shows
VISUAL/VISUAL LINE; tests for delete/yank/Esc. No count/register/macro, `/` search, multi-cursor.
**TC12 Vim count/search (2026-12-14):** count before motion/command (`3j`, `2w`, `5x`, `3dd`, `3G`/`3gg`)
in Normal and Visual; `/pattern` shown on status bar while typing, Enter searches forward, `n`/`N` repeat;
Esc cancels search field. **Backward/regex (2026-12-15):** `?pattern` searches backward (prompt `?…`), `n`/`N` keep
direction; pattern uses workspace regex (default budget), invalid regex pattern falls back
to literal. **Registers/macros (2026-12-15):** `"a` selects register for `dd`/`x`/visual `d/x/y`, `p`/`P` paste
register (or unnamed); `q{a-z}` records macro, `q` stops, `@{a-z}` replays (records Insert typing and Esc too,
capped at 10,000 events to prevent runaway/looping macros). Tests for register/paste, macro `j x`, macro typing.
**TC12 replace v1 (2026-12-11):** Edit → Replace in open files… finds/replaces **literal** in
open buffers, previews file/count, confirms then applies via transaction (one-step undo);
only Save writes disk; blocks empty results and size limits. **Regex v1:** "Use regular
expression" checkbox, workspace's existing `regex` crate, 10 MiB compile budget, `$1` replaces capture group,
invalid pattern reports verbatim, results still check file limits; preview/confirmation/apply use
same transaction so stale apply is rejected. **Per-match (2026-12-15):** preview returns `matches`
(id, file, line, text, replacement) + `token`; ReplaceMatches dialog has per-match checkbox,
all selected by default, apply sends selected id list with token, engine rejects stale token or
empty selection and only edits selected matches (still one transaction/undo). No unopened files,
no budget configuration yet; custom snippets/multi-cursor/Vim still open.

**TC13 ZIP import v1 (2026-12-11):** File → Import project from ZIP… reads archive with internal
reader (stored/deflate, entry/size limits, rejects encrypted/ZIP64/unsafe name), creates new
destination folder, rolls back folder on write error, then opens project through close guard. Tests for
roundtrip writer→reader and import. **Rendered preview v1:** New Project → Render preview… asks confirmation,
compiles template once in temp folder with external compiler then rasterizes first page and shows
it in dialog; deletes temp folder afterward, installs nothing. Runs synchronously (UI freezes ~1s for small template).
**Session cache (2026-12-12):** first-page texture remembered per template in session, viewing again
does not compile again. **Persistent cache (2026-12-13):** first-page PNG image saved in per-user state
(`template-previews/<hash>.png`, hash by template content), next open reads PNG instead
of compiling; cache read/write errors ignored. Tests for stable/per-template paths. **Gallery thumbnail (2026-12-15):** dashboard loads cached PNG
per `TemplateKind` into texture once per session (`load_cached_template_previews`), template card
draws image fitted to 136×86 frame instead of placeholder strokes when cached, still falls back to strokes when
missing; test creates cached PNG then checks texture. **Background render (2026-12-15):** uncached template
is compiled/rasterized on worker thread (`TemplateRenderJob` has `AtomicBool` cancel + result
channel, PNG cache saved in worker); UI shows "Rendering template…" then polls each frame, opens preview dialog
when done; replacing job or closing app cancels old job (stale result dropped). Tests for polling
channel and Drop cancelling job.

**TC14 separate presenter window (2026-12-15):** Present opens its own fullscreen viewport
(fixed `ViewportId` "pho-typeset-presenter", title "Presenter"); main window keeps editor,
`PdfPane::present` draws current page fitted to screen, layouts textures by its own scale, shows
`index/count` overlay at top right and notes strip at bottom; arrow/Page/Space/Home/End/Esc keys and presenter
window close button all control/close presentation; Escape on main window still stops. Tests for viewport id +
empty present. No frame-grouped thumbnails yet; thumbnail drawer still per page.
**TC14 overlay grouping v1 (2026-12-13):** `slides.frame_range` gets frame containing source line;
command `slides.overlays` maps current page + neighboring pages via SyncTeX to the same frame/file and
returns `start/end/index/count`, so presenter knows which overlay this page is and shows
"Overlay {index}/{count}" when count > 1; pages still advance per overlay as before. frame_range test.
No frame-grouped thumbnails, no separate presenter window, no handling overlay without
SyncTeX point.

**TC14 presenter lite (2026-12-11):** View → Present (when PDF loaded) switches fullscreen +
PDF-only, keeps old layout/tab so Escape restores; Arrow/Page/Space/Home/End navigate pages,
Escape exits. Thumbnail page overview already exists in PDF pane. **Notes v1:** while presenting, use
SyncTeX inverse from current page to find frame containing source line and show that frame's `\note{...}` at
top bar; hide if unmappable or no notes. No accurate overlay grouping
or separate presenter window yet.

**TC15 local Git v1 (2026-12-11):** File → Version control… runs local `git` CLI
(status/init/commit) with `GIT_TERMINAL_PROMPT=0`; no push/pull/credential. Init only on button
click and engine requires `confirmed: true`; commit only commits what user staged, no automatic `git add`.
**History v1:** dialog also reads last 10 commits (`git log` read-only, `%h %ad %s`);
repo with no commits shows "No commits yet". **Diff v1 (2026-12-12):** dialog shows unified diff
of unstaged changes (`git diff --no-color`, cut at 128 KiB) in its own scroll area, read-only. **Ignore
artifacts (2026-12-13):** button in dialog adds TeX build patterns (`*.aux`, `*.log`, `*.out`,
`*.toc`, `*.fls`, `*.fdb_latexmk`, `*.synctex.gz`, `*.nav`, `*.snm`) to `.gitignore`, skips
existing patterns, keeps old lines; engine rejects when project is not a repo. Engine tests (idempotent,
keeps custom lines). **Branch guard (2026-12-13):** dialog shows current branch + local branch picker +
"Switch branch"; engine rejects when any dirty buffer or build running, only switches known local
branch, then reloads clean buffers from disk and refreshes labels/bibliography; git errors shown
verbatim. Engine test dirty → reject, save → switch. **Staged diff (2026-12-13):** dialog also shows
`git diff --cached` (128 KiB limit) in its own scroll area; engine test stages file then checks
staged diff has `-source`/`+changed` and normal diff empty. **Remote read-only (2026-12-13):** dialog lists
remote name + URL, masks userinfo/token (`https://***@…`), and upstream/ahead/behind read from local refs
(`rev-list --left-right --count`); no fetch/push, no credential. Tests for redaction and
repo without upstream. **Fetch/push v1 (2026-12-14):** dialog has Fetch/Push, each command through separate
confirmation dialog; engine requires `confirmed:true`, runs `git fetch`/`git push` (no force) with
`GIT_TERMINAL_PROMPT=0`, stores no credentials — machine's credential helper handles them, if absent git
reports error. Test with local bare remote. **Async v1 (2026-12-14):** fetch/push run on background thread with
60 s timeout and cancel flag (kills child); dialog shows running state + "Cancel network
operation" button, app polls `git.network.poll` every 100 ms, reports result/git error then reopens dialog. Only
one network operation at a time. Engine tests for successful poll of fetch/push; no OAuth yet, no
configurable timeout, branch create/delete still out of scope.

**`.gitignore` safety (2026-12-15):** `ignore_build_artifacts` only treats NotFound as new file; existing
file must be regular, not symlink, readable and valid UTF-8, otherwise returns error and leaves as is;
atomic write temp+sync+persist (keeps old permissions) so write error does not damage old version. Tests for invalid
UTF-8, directory, symlink, permission denied and read-only directory.
**TC15 branch create/delete (2026-12-15):** dialog has "New branch" field + "Create branch" (creates local
branch at HEAD, no checkout) and "Delete branch" button for selected branch that is not current;
engine `git.create_branch` checks `git check-ref-format`, `git.delete_branch` only uses `git branch
-d` (rejects unmerged branch, no force) and rejects deleting checked-out branch. git + engine command tests.
**Delete remote branch (2026-12-15):** `git.status` returns `remote_branches`
(`git branch --remotes`, skips HEAD); dialog has remote branch picker + Danger button "Delete remote
branch", separate confirmation naming remote/branch clearly; engine `git.delete_remote_branch` requires
`confirmed:true`, runs `git push <remote> --delete <branch>` on background job/timeout/cancel like
fetch/push. git/engine tests with bare remote. OAuth still out of scope.
**TC17 diagnostics tool (2026-12-12):** added `diagnostics` tool reading `main.log`/`.blg` of the last
build and returning parsed diagnostics; does not build itself, writes nothing. MCP test.
**TC17 write v1 (2026-12-14):** `pho-typeset-cli mcp --allow-write` enables two tools
`preview_write` (bounded diff + token hash of path/current/new, no write) and `apply_write`
(only writes when token matches current content, ≤1 MiB, atomic temp+rename, rejects absolute
path/`..`/backslash/symlink or parent outside project). Default stays read-only, no build/
shell/network tool; audit still only tool name. Tests for read-only 4 tools → 6, preview/apply, stale token
and traversal. No build tool yet, no GUI.
**TC17 build tool opt-in (2026-12-14):** only `pho-typeset-cli mcp --allow-build --trust-project` adds
`build` tool; calling requires `confirm:true` (otherwise nothing is built), then runs via
`Session::execute("build.run", trusted)` reusing engine's scheduler/trust gate and waits by
polling until done; by default tool is absent and does not auto-build. Tests for opt-in/trust/confirm.
**MCP write hardening (2026-12-15):** `preview_write`/`apply_write` only accept target regular
UTF-8 file within 1 MiB (NotFound = new file; binary/bad UTF-8/directory/symlink/read error rejected,
not treated as empty); apply uses `write_atomic_if_unchanged` (exchange + old-content check,
rollback on mismatch; fallback reread before rename) so external change during apply creates conflict,
no overwrite. Tests for binary/directory/symlink/expected mismatch/new file.
**TC17 roots/audit file (2026-12-15):** when client declares `roots` capability, server sends
`roots/list` after `notifications/initialized`, only accepts tool calls if project root is inside a
root `file://` supplied by client (fail closed until reply), and re-asks on
`notifications/roots/list_changed`; paths percent-decoded, non-`file://` URIs ignored. CLI
appends audit `tool=<name>` (with timestamp, no query/source) to
`<state>/pho-typeset/mcp-audit.log`; stderr unchanged. Tests for roots changing from outside to inside
and audit file containing no query/content.
**TC17 audit rotation (2026-12-15):** before opening, if `mcp-audit.log` ≥ 1 MiB rename it to
`mcp-audit.log.1` (delete old `.1`, keep one backup) then open new file; if rename fails still append
so audit is not lost. Test for file over threshold creating backup and new log containing only new calls.
**TC17 GUI (2026-12-15):** Help → "MCP server…" opens dialog showing command
`pho-typeset-cli mcp <project-folder>` (quotes paths with spaces), Copy command button, explanation of
read-only default and flags `--allow-write`/`--allow-build --trust-project`; shows path
`mcp-audit.log` and last 50 audit lines (reads max 64 KiB tail). Tests for command/tail helpers.
**TC17 permission/audit v1 (2026-12-13):** each `tools/call` logs tool name to stderr (no query,
no file content); search limited to 256 characters; added test that symlink outside project does not appear
in `list_files` (scanner does not follow symlinks) and test that overlong query is rejected. At this step
there was no write/build tool, client-provided roots, GUI or persistent audit file (added in later
TC17 sections).

**TC17 MCP read-only v1 (2026-12-11):** crate `crates/mcp` + `pho-typeset-cli mcp <project>`
serves newline-delimited JSON-RPC: `initialize`/`ping`/`tools/list`/`tools/call` with three read-only
tools `project_info`, `list_files`, `search` (literal, 200 hit cap). No write/shell/
network tool, no credential; unknown method/tool returns JSON-RPC error, notifications get no response.
Handler tests + CLI smoke. At this step no write/build tools, no permission roots/audit log,
no GUI integration (added in later TC17 sections).

**TC04 retex-lsp adapter (2026-12-12):** `pho-typeset-tex` also returns `symbols` record when building
(worker option `symbols`); engine keeps record from successful retex build and builds
`provider::Provider` (I/O-free server, initialize/didOpen/didChange full-text, feed record) by
path + symbols hash. `semantic.hover` falls back to provider when local index returns null, returns
`kind: markdown`; `editor.completions` merges provider labels (strips leading `\`, drops
`begin`/`end` snippets, limit 12). External build without symbols keeps local index as before. Engine tests
with synthetic symbols (completion `zzz`, hover markdown). Does not use a real build record
in tests yet. **Definition/references (2026-12-15):** `editor.definition` falls back to provider
when local index has none (command definition by file/line from symbols record); new command
`semantic.references` calls `textDocument/references` (includes declaration by default, has
`include_declaration`), converts UTF-16 positions to character columns; menu "Find references" opens dialog
`References` where clicking jumps to file:line. Engine tests with synthetic symbols for both.
**Real record + Visual hover (2026-12-15):** fixture
`crates/engine/tests/fixtures/retex_symbols_real.json` taken from a real `retex` run
(reduced to command `R`, environment `equation`, file/label/places) and engine test checks hover,
definition, references via that record; line editor returns character offset + pointer position when mouse
rests over text, so semantic hover works in Visual mode too (line editor pointer test in
Visual).

**TC04 retex-lsp spike (2026-12-12):** `retex-lsp 2.10.5` is an **I/O-free** server
(`Server::handle(Input)` takes LSP messages and build records `symbols`/`diagnostic`, returns
Message/Build/Cancel; host runs retex itself and loads record; no threads, no file reading). Pinning
`retex-lsp = "=2.9.0"` **conflicts** with umbrella `retex = "=2.10.4"` (this crate requires
`retex-lsp ^2.10.4`) so 2.10.5 must be used in the lock. **Spike ran:** integration test
`crates/engine/tests/retex_lsp_spike.rs` (dev-dependency) loads a synthetic `symbols` record into
server then calls `textDocument/hover` and `textDocument/completion`: hover returns label
`sec:one`/title `One`, completion suggests `sec:one` after `\ref{`; test passes, no TeX needed. Adapter not
yet wired into UI/engine completion/hover, no real build record from retex used, and new dependency
only on test target.

**TC04 semantic v1 (2026-12-11):** reuses `nav::target` (LaTeX + Typst) and command
`semantic.hover`/`semantic.definition` returning revision-tagged results from live bibliography and label
index (citation → title/author/year/file/line, reference → defined); View → Symbol info shows result
for caret. **Hover v1 (2026-12-12):** Code editor shows card beside cursor when hovering over
citation/label, after 120 ms still, using same engine lookup; card disappears when leaving token or
dragging mouse; Visual/line editor still only caret-based. No hover for other macros, no external
provider yet (`retex-lsp`/Tinymist dependency approved but no POC yet).

**TC05 POC status (2026-12-11):** docs.rs `retex 2.10.4` confirms API `Retex::new().compile(&str)`
→ `Document::pdf()`/`errors()`, separate worker via `Worker`. Isolated POC (`=2.10.4`,
`default-features=false`) real resolve on machine: **137 active packages, 0 workspace, no
`retex-data`**, native `cc/libmimalloc-sys/lua-src/luajit-src/mlua/mlua-sys`; lockfile SHA-256
`fcd05f0bd98318b4206bf17709665951f105076cd565e013cab20ab00ac06632`. License metadata of all 137
packages: no errors, no missing license, **no GPL/MPL/CDDL** (22 CC0, rest MIT/Apache/
BSD/Zlib/Unicode/IJG). **POC ran (user granted permission):** compiled article + math fixture in `/tmp`, local
TeX Live 2023. Results: **cold 54.7 s** (including one-time LuaLaTeX format build **52.2 s**), **second run
625.5 ms**, **0 diagnostics**, PDF **32,825 bytes**. retex pins `=2.10.4` but semver pulls internal crates
**2.10.5**; lockfile still
`fcd05f0bd98318b4206bf17709665951f105076cd565e013cab20ab00ac06632`. Observation: retex accepts
TeX Live 2023 although docs say 2025/2026 — this is an **unsupported** configuration, not a
compatibility claim. **Extended measurement (format cached):** cold-in-process **1.05 s**, body runs
1/2 **896/884 ms**, preamble change **917 ms**; all four 0 diagnostics, PDF 29,053 bytes, peak RSS
process **123.5 MB** (cumulative VmHWM, not per-compile). On this small fixture body-only is not
faster and preamble change not costlier — fixed per-compile cost dominates, need larger corpus to conclude.
**Not measured:** persistent worker, cancellation/concurrency, template corpus,
per-compile memory.

**TC05 CLI slice (2026-12-12, Linux):** dependency `retex = "=2.10.4"` (no default features) is
in workspace via `crates/tex`, and `pho-typeset-cli retex <project> --trust-project` runs worker
process from the binary itself (`worker_entry` at top of `main`). **Landlock full** sandbox, downloads
`Never`, shell-escape off, timeout/cancel via `BuildHandle`; retex diagnostics mapped to
`pho-typeset-log`. Measured on `sample/hello` (TeX Live 2023): build **0.4–0.6 s**, PDF **143,826 B**,
`.synctex.gz` **3,501 B** (valid gzip), only one TL 2023 warning outside supported list; PDF only
written when no Error, log always written. **`.retex` in project (2026-12-15):** scanner explicitly skips `.retex` (though already a hidden
directory), `ignore_build_artifacts` adds `.retex/` to `.gitignore` with TeX artifacts; ZIP export already
skips hidden dirs so worker state is not packaged. project + git tests.

**TC05 corpus benchmark (2026-12-12, Linux):** corpus generated in `/tmp`: **150 sections, 2,105
lines, 220 KB** (TOC, equations, itemize, 150 labels/refs) → **91 pages**. First run: **1.95 s** (wall
2.34 s), PDF **301,799 B**, `.synctex.gz` **545,739 B**, max RSS **88,236 KB**, **1,243
diagnostics** (0 error, 52 warning, 1,191 info; mostly 2.5pt overfull in TOC). Second run with
worker/snapshot alive: **751 ms** (wall 1.07 s), RSS **87,784 KB**. Sandbox `full`, downloads off.
Observation: retex creates `.retex/` directory in project (with its own `.gitignore`; project scanner already skips
hidden dirs so file tree/ZIP do not show it), and diagnostics can point to `.retex/worker-main/*.toc`.

**TC05 engine/UI opt-in (2026-12-12, Linux):** engine adds `Backend::Retex` + `build.run`
`{"backend":"retex"}`, resident worker in `Session` (destroyed when opening another project because sandbox is bound
to old root), cancel via 50 ms watcher, retex's own timeout, `BuildReport.timed_out`; PDF/
SyncTeX still only published when no Error. UI has checkbox File → "Compile with retex
(experimental)", off by default; no fallback. CLI `retex` now runs through engine so same
path as app. Checked on a copy of `sample/hello`: **ok, sandbox full, 450 ms**, PDF 143,826 B,
valid synctex.gz; `--timeout 0.05` → exit 124, `timedOut: true`, no PDF written; SIGINT → exit
130, `cancelled: true`, old PDF preserved. **Progress:** engine turns retex Pass/Pages/
Step/File records into one status line (`pass 2`, `running biber`, …) and status bar shows it
while building. **Not done:** concurrency/large corpus/template corpus, official security review,
Windows/macOS, and decision to replace external toolchain.

**TC18 writing check v1 (2026-12-11):** preflight adds local check for adjacent repeated words
in prose (skips comments, `$…$`, command names); issue appears in Check for submission dialog with
line link, no network, no auto-apply. Scanner + preflight tests.
**Grammar v1 (2026-12-13):** adds conservative local rules: long phrases (`in order to`, `due to the
fact that`, `at this point in time`, `a large number of`, `in spite of the fact that`), `alot`,
and whitespace before punctuation; scanner strips comments, math `$…$`, `\(…\)`, `\[…\]`, command names and
braces before matching. Issue kind `grammar` in same dialog, no auto-apply. Unit tests for
scanner + preflight. **Per-rule ignore (2026-12-14):** each grammar issue has rule id (`wordy`,
`alot`, `space-punctuation`) and "Ignore rule" button; ignore list stored in `ui.json`
(`ignored_grammar_rules`), preflight filters by list; dialog lists ignored rules with
"Restore". Engine filter and UI ignore/restore tests. Full spell/grammar and external provider not done yet.

**Comments data safety (2026-12-15):** `comments_store::load` returns `Result<Vec<Comment>, LoadError>`
(NotFound = empty; TooLarge >512 KiB / TooMany >500 / Invalid JSON / other Io errors each reported separately);
`save` checks same byte/comment limits, rejects overwriting if existing file is symlink/unreadable/
corrupt JSON/over limit, then writes atomic temp+persist; export/import reject >500 instead of
truncating. `open_comments` reports error instead of treating as no comments. Tests for corrupt/oversize/too-large
save keeping old file. No `.bak` backup yet.
**TC16 comments v1 (2026-12-11):** View → Comments… stores local comments per project
(`comments-<hash>.json` in recovery directory, bounded, atomic write), anchor by char range +
quote; when quote no longer matches shows "moved" instead of misapplying; add from selection, resolve/
reopen/delete, no network. No comments moved by transaction marks yet, no jump to anchor,
no review export/import via Git.

**TC16 anchor relocation (2026-12-11):** after rename/replace/heading/table-cell transaction,
app relocates comment anchor to nearest quote occurrence (keeps old range if quote lost to
show "moved"); store tests. **Reply/suggestion v1 (2026-12-13):** comment has `replies` and
`suggestion` (serde default so old JSON still reads); dialog adds reply list, Reply field, Suggestion field
with Save/Apply/Reject. Apply opens file, replaces exact quote via `editor.replace_range`
(rejects if quote changed), updates quote/end, marks resolved and saves store; Reject only deletes suggestion.
Store backward-compatible and UI apply tests. **Export/import JSON (2026-12-15):** Comments dialog
has "Export comments…" (file `comments.json` with `version: 1` + comments, atomic temp, size
limit) and "Import comments…" (accepts version 1 file or old bare list, rejects unknown version/bad JSON/
over 512 KiB; append-only merge by file+range+text, never overwrites existing comment, cap 500;
saves then reopens dialog). Store tests for roundtrip/dedupe/version errors. **Threaded replies
(2026-12-15):** reply has `parent: Option<usize>` (parent reply index); old string-form JSON still reads
as parentless reply; dialog shows indented replies by level (depth limited), Reply button on each
reply for nested answer, shows "Replying to…" + Cancel reply; normal Reply still goes to root. Tests for
old/new roundtrip + depth. No share/via Git yet.
**Typing v1 (2026-12-12):** when revision changes, app waits 1 second then
relocates by quote on open buffers, so manual typing also moves anchor; no transaction
marks/undo integration and may run again after each typing burst. **Transaction marks/undo
(2026-12-15):** engine stores `last_delta` (prefix/suffix/before/after char counts) after every
`apply_transaction` and reverses it after `undo_last_transaction`, command `edit.last_delta` returns when
revision matches; `relocate_comment_anchors` uses delta to move anchor accurately when editing before/after
quote and move back on undo (runtime not yet wired for local editor undo outside transaction), overlapping
quote still falls back to quote relocation; engine delta/undo tests, comments EditMap and UI anchor move
then undo restore.

**TC18 external writing option (2026-12-15):** writing/grammar issue in Check for
submission dialog has "Check with AI" button; engine still `editor.rewrite.preview` A2 (exact request preview,
manual Send, key from env, protected-token check) on exact char range of issue line; local check still
runs by default, no auto-send/no auto-apply, no new provider. Tests for line range/preflight
issue. Needs AI Settings + key to send (offline still uses local).
**TC19 PDF/A-UV rule validator (2026-12-15):** added crate `page_validation = "=0.14.1"`
(MIT AND BSD-3-Clause AND Apache-2.0, MSRV 1.88) as opt-in check on request in Check
for submission dialog (choose PDF/A-1b/2b/2u/3b or PDF/UA-1 → "Validate PDF"): reports compliant/fail, rule
pass/total count, max 12 failures; UI states it only checks the crate's installed rules, not
PDF/A-X/UA certification. Input bounded by crate's default `SafetyLimits`; input/profile errors become
a message. Tests with sample PDF (skipped if missing) + unknown profile/missing file.
**TC19 preflight v1 (2026-12-11):** File → Check for submission… runs
`project.preflight` in engine: scans open buffers/project sources, skips comment lines, finds `\cite*`
missing keys in live bibliography, `\ref/\eqref/\autoref/\pageref/\cref` missing labels, and
`\includegraphics` (including optional arg) missing files; each issue has clickable file:line. Dialog
also warns PDF not current from F01. **Typeset warnings:** preflight also merges Overfull/Underfull
from last build diagnostics (already has file:line, same click to open), since this is the only
evidence of margin overflow before a validator exists. Scanner is heuristic, wording explicitly says it does not prove
PDF is ready to submit; no font/PDF-UA/X, size or real validator checks yet, and does not rebuild itself.
**PDF notes v1 (2026-12-13):** preflight reads loaded PDF and adds local warning if file > 50 MB
or pages have different sizes (uses `craft_pdf::raster::dimensions`); does not guess
font/metadata/PDF-UA/X. Smoke test on sample PDF if present. **PDF details (2026-12-15):**
`pdf_report` reads read-only metadata (Title/Author/Creator/Producer, decodes UTF-16BE BOM), page
count, first page size, file size and `/BaseFont` font list on pages; preflight
dialog shows "PDF details" section (does not claim PDF/A-X/UA). Test with sample PDF (skipped
if missing). No real validator yet, no PDF/A-X/UA/metadata compliance.

### §1.3 implementation status (2026-12-11)

This table only records parts that **have code + tests** in recent sessions; it does not mark all
acceptance complete or native QA.

| ID | Status |
|---|---|
| TC01 | Shortcut + File/Edit/View menu + Find/Settings/Compile toolbar share catalog `run_command`/predicate; commands have typed id + JSON adapter `from_json`/`run_command_json` |
| TC02 | Engine Save blocks overwrite + exchange-check against race; UI ED-01 detect/compare/conflict/clean reload; three-way merge v2 (`diffy`) preview/apply, conflict/stale blocked, re-read after apply + rollback |
| TC03 | Transaction lite + ropey oracle/cost + release frame measurement 5k/50k/100k (5k TextEdit near 4 ms, line editor passes; 50k/100k exceed). No production Rope, marks, UTF-16, layout optimization yet |
| TC04 | Cross-file completion/definition, semantic hover/definition, Symbol info dialog, mouse hover in Visual too, retex-lsp adapter wired to completion/hover/definition/references + references menu/dialog, test with reduced real retex record |
| TC05 | Linux: `crates/tex` + engine `Backend::Retex` + CLI/UI opt-in, full sandbox, timeout/cancel, 150-section/91-page corpus 1.95 s then 751 ms, RSS ~88 MB, `.retex` excluded from scan/gitignore; no Windows/macOS, security review |
| TC06 | Heading/table-cell/math/graphic structured edits by byte range + transaction, randomized range/fuzz test; no Visual roundtrip |
| TC07 | Table designer LaTeX/Typst, CSV/TSV paste into designer and existing table, cell editing, row–column insert/delete, column alignment/booktabs; specs with `|`/`p{}`/`@{}`/`>{…}`/`<{…}`/`*{n}{…}` handled, malformed/oversized spec falls back to source; `\multicolumn`/`\multirow` fall back to source |
| TC08 | Equation designer insert-only + LaTeX/Typst live preview (debounce, background, only when trusted), loads Typst `#let` macros from main, preview shows `(1)` number/label, inserts correct Typst syntax; does not load Typst `#set` yet |
| TC09 | Figure designer insert-only, path/existence guard, compile smoke |
| TC10 | Panel live from buffer, search/sort (Most cited), copy key, source jump, project-wide `.tex`/`.typ` usage with cache, updates per revision while typing |
| TC11 | Rename key preview/confirm/apply in open buffer + unopened `.tex` files + `.bib` entry, one transaction/undo; duplicate DOI/key warning and duplicate DOI preview |
| TC12 | Line comment/folding/search, literal + regex replace with per-match selection, snippets, Vim Normal/Insert/Visual + count + `/`/`?` regex search `n`/`N` + registers/macros, multi-cursor + Alt+click/column |
| TC13 | Multi-file Report/Book, provenance/license, ZIP import, first-page preview with session + persistent PNG cache + gallery thumbnail from cache + background template render with cancel/stale |
| TC14 | Presenter separate fullscreen window + page keys + SyncTeX frame notes, thumbnail overview, overlay grouping (index/count); no frame-grouped thumbnails |
| TC15 | Local Git status/diff/staged/init/commit, history, ignore artifacts, branch switch guard + local branch create/delete, remotes/upstream, fetch/push/delete remote branch async with 60 s timeout + cancel/confirm; no OAuth |
| TC16 | Local comment + quote anchor/stale marker, resolve/delete, jump, JSON save, review JSON export/import append-only merge, anchor move by transaction delta/typing burst/undo, threaded reply + suggestion apply/reject; no share/Git |
| TC17 | MCP stdio: read-only default + `--allow-write` token preview/apply + `--allow-build --trust-project` build needs `confirm:true`; client roots limit project, audit tool name to stderr + rotating 1 MiB state file, query cap, symlink test; GUI Help → MCP server |
| TC18 | Local writing check in preflight: repeated words, long phrases, `alot`, space before punctuation + per-rule ignore stored in settings; existing local spell; "Check with AI" option via A2 preview/Send + protected-token check (no auto-send/apply) |
| TC19 | Conservative preflight + stale-PDF + Overfull/Underfull + PDF >50 MB/different page sizes + PDF details (metadata/font/size) + rule-based PDF/A-1/2/3 + PDF/UA-1 validator via page_validation (opt-in, reports rule count, not full certifier) |

**TC04 Unicode completion follow-up (2026-12-24, R2):** the UI/JSON cursor stays a Unicode
scalar offset; command and reference/path replacement ranges now consistently use UTF-8 bytes.
Revalidate the exact current prefix and cursor before the buffer edit and reject a cursor inside
a key/path/command, including before ambiguous Unicode letters/combining marks or inside
a TeX filename with spaces/commas (preserving citation and multi-file bibliography separators).
Synthetic actual engine-command and AccessKit activation/Undo regressions cover
LaTeX and Typst. No change to provider, automatic Save/build, existing Undo policy or native
acceptance. See SECURITY §4; no wider parser/TC04 completion claim.

"Not done" items above are large work or depend on dependency/policy decisions; they are not
marked complete and do not block the current reliability gate.

### Sequencing and gates
1. **Preview 4:** complete reliability backlog per §1.2; add TC02/TC01 to ED-01/F06
   at proper priority, do not turn 19 proposals into current release scope.
2. **Foundation:** transaction API on current storage + basic semantic index; run
   Rope spike and gated migration per TC03 above. Pick one structured edit (heading or
   table cell), add one runnable regression then expand.
   Provider/license research can run in parallel if it does not take release gate resources; TC05
   has verified CC0 original license and run minimal POC, worker/cancel/templates/security review
   remain before any production decision.
3. **Academic productivity:** TC07/08/09/10/11; TC12/13 split by need, do not require
   Rope or TC05 completion. Multi-file rename needs separate cross-file coordination; stable review
   anchors need transaction tracking, not Git.
4. **Optional tracks:** TC15/16/17/18; TC14 separate presentation. TC19 can be independent after
   F01/diagnostics, does not wait for Git/collaboration. Web/WASM, live collaboration, remote
   forge OAuth and mobile are not in scope. The former FP7b Markdown, HTML and DOCX export
   proposal was removed from the active Typeset roadmap on 26 December 2026; retain existing
   PDF/source ZIP export and fullscreen Presenter (see the [scope decision](OVERLEAF-FEATURE-ROADMAP.en.md)).

Every implementation must have data/undo/IME regression and rollback; source hot path measured on
release build, same fixture/machine/cache, median/p95 and memory for 5k/50k/100k lines.
Keep §4 gate: **typing frame at 5,000 lines p95 ≤ 4 ms**, do not infer Rope is automatically faster. Compile
spike if approved measures cold/warm body edit/preamble invalidation, first/final artifact,
RSS, cancel and failure on same input/settings; do not infer speed from architecture/binary size.

Checks remain workspace tests, clippy `-D warnings`, fmt and
`REQUIRE_SNAPSHOTS=1 sh scripts/ui-check.sh`; LaTeX/Typst build when toolchain present and
trusted, native Linux/Windows/macOS clean install, crash recovery, Vietnamese IME,
accessibility/HiDPI on real package. Do not mark manual gates complete from CI alone.

## 2. Target design language

**Spirit:** a professional, quiet, compact tool — modern editor style (flat, layered by
color, few borders, one accent color). Content (code, PDF) is brightest; app chrome recedes.

### 2.1. Seven rules

1. **Content stands out, chrome recedes.** Text on chrome (`frame`) uses `text_secondary`; only content and
   selected items use `text_primary`.
2. **One accent color, four jobs:** primary action, selected item, focus, link. Never use accent for
   decoration. Status colors (`success`/`warning`/`error`) only for status.
3. **Depth by layers, not borders.** Two regions on different layers separate by color; only regions on the *same
   layer* need a `separator` line. Shadows only for raised things (`raised`).
4. **Geometry by size:** radius grows with object size (§2.3); nested objects use inner
   radius = outer radius − padding.
5. **One rhythm:** all spacing from the 4/8/12/16/24/32 scale; all control heights 24/28/32.
6. **Everything interactive uses one state set** (rest → hover → pressed → selected → focus → disabled), same
   colors, same transition time.
7. **Few type sizes, clear roles:** four sizes, three weights; sentences use sentence case, buttons start with a verb.

### 2.2. Type

| Role | Font | Size / line | Weight | Used for |
|---|---|---|---|---|
| Heading | Inter | 24 / 32 | 600 | Page title ("All projects") |
| Title | Inter | 16 / 24 | 600 | Dialog, panel titles |
| Body | Inter | 13 / 20 | 400 | Normal text, list items |
| Label | Inter | 13 / 20 | 500 | Buttons, tabs, field labels, column headings |
| Small | Inter | 12 / 16 | 400 | Hints, paths, status bar, badge |
| Code | JetBrains Mono | 13 / 20 (10–22) | 400/700 | Editor, raw log, code in dialogs |

Counts and times use tabular figures if the font supports them.

### 2.3. Geometry and elevation

| Object size | Examples | Radius | Border | Shadow |
|---|---|---|---|---|
| Small | badge, checkbox, color swatch | 4 | `control_border` if a control | — |
| Control | field, tab, row, segmented (button, badge, switch: craft-ui pill) | 6 | field: `control_border`; secondary button: `separator` | — |
| Container | card, pane, table | 8 | `separator` when same layer as background | — |
| Raised | menu, popup, tooltip, toast | 8 | `separator` | shadow 1: y 4, blur 12 |
| Dialog | dialog box | 12 | `separator` | shadow 2: y 12, blur 32 + scrim |

### 2.4. Density and dimensions

- Controls: **28** (`Density::Regular`), **24** (`Density::Compact`, dense toolbar). craft-ui only has two sizes, so drop size 32.
- Button horizontal padding 12 (8 if icon before text); icon–text gap 6; icon 16 in control, 20 on rail.
- Bars: top bar 32, tabs 32, toolbar 36, status 24 (kept as now).
- Dialogs have three fixed widths: 400 / 560 / 720; padding 20; group gap 16.

### 2.5. Motion

- Hover/press/select: 100 ms ease-out, background color change only.
- Folder, menu, popup open/close: 120 ms; panel hide/show: 160 ms.
- All off when reduced motion is enabled. No loops, no bounce; motion must not cause repaints once
  finished.

### 2.6. Icons and UI copy

- Material Symbols Outlined, one weight; 16 in control, 20 on rail. Icon color `text_secondary`,
  selected `accent_text`, danger `error`.
- Icon-only always has tooltip + AccessKit name. Do not use icons as decoration next to every label.
- Sentences use sentence case ("Open folder", not "Open Folder"); "…" only when opening a dialog for more input.

## 3. Component set (target)

Every screen may only use these components. Each has AccessKit + keyboard test and screenshots in
both themes.

| Component | Variants | Notes |
|---|---|---|
| `Button` | primary, secondary, ghost, danger; size 24/28/32; with icon | Replaces all `ui.button`/`egui::Button` |
| `IconButton` | ghost, toggle | 28 (16 icon), rail 36 (20 icon) — partially exists |
| `SplitButton` | primary | Compile ▾ |
| `SegmentedControl` | 2–4 items, with count | Filter errors, mode selection |
| `Tabs` | editor (closable), panel | One component for file tabs and Problems/Log tabs |
| `Row` / `TreeRow` | icon, secondary description, trailing part | Exists; add subtitle and badge |
| `Field` | text, search, number, select | Label above, error below, height 28 |
| `Checkbox`, `Switch`, `Radio` | — | Switch for on/off settings |
| `Menu` / `ContextMenu` | items, shortcuts, groups, danger item | Replaces default egui menu: item height 28, `raised` layer |
| `Tooltip` | text, text + shortcut | — |
| `Card` | normal, selectable | Project table, error card, template |
| `Table` | sortable header, selectable rows | Dashboard |
| `Dialog` | 400/560/720, right footer | On `DialogHost` (exists) |
| `Toast` | info/success/warning/error, with action | Stacked, auto-dismiss |
| `Badge` | neutral, status, count | — |
| `EmptyState` | icon, sentence, action | No blank screens |
| `Skeleton`, `Spinner`, `Progress` | — | Loading / building |
| `CommandPalette` | commands + files | Use `Row` + `KeyNav` |

craft-ui already has most of this set; kit only wraps it to apply §2 rules. Later phases keep using
craft-ui components instead of drawing their own: `ToastStack`/`Notice` for toasts, `Menu`/`MenuItem` for menus,
`FindingsList` for Problems, `CommandSearch` for command palette, `Table` for dashboard,
`Popover`/tooltip for overlays. Only draw custom when craft-ui lacks it (card, empty state, skeleton, rail,
file tab, tree row already exist).

## 4. Per-screen target

| Screen | Target |
|---|---|
| Common frame | Top bar, rail, status bar on `frame`, `text_secondary` text; panes are `surface` rounded 8 with 4 gap |
| Dashboard | Sidebar `Row`; Heading title; toolbar (search Field, primary button 32); `Table` in `Card`; page-1 thumbnail; `EmptyState` for empty Archive/Trash |
| Editor | `Tabs`; one 36 toolbar with format group · Code/Visual switch · breadcrumbs merged right; dim gutter, faint current line; floating find bar on `raised` |
| PDF | Toolbar 36: Compile `SplitButton` with progress, page `n / N`, zoom as `Menu`; page on `canvas` with light shadow; `Skeleton` while rendering |
| Problems / Log | Panel `Tabs`; filter `SegmentedControl` with counts; each error is a `Card` (severity icon, file:line, message, Explanation opens inline) |
| Settings | Dialog 720: left nav `Row`, right content in titled groups; `Switch` for toggles |
| History | Snapshot list `Row`; code-font diff, horizontal scroll, changed words highlighted |
| Notifications | One `Toast` style bottom-left; build error opens Problems from toast |

## 5. Performance ("done" condition for every phase)

Release build, sample document 5,000 lines generated in test.

| Metric | Budget |
|---|---|
| Idle (no build, no toast) | 0 repaints/second |
| One typing frame in 5,000 lines | ≤ 4 ms (p95) |
| Highlight after one key | only changed range |
| PDF scroll 3 pages at 100% | no frame > 16 ms once textures exist |
| Dashboard 200 projects | ≤ 50 ms to first frame; thumbnails load in background, disk cache |
| Motion | stop repaints as soon as done |

Measure with frame-time HUD (`F12` in debug build, counts `unstable_dt` and repaint count only); `puffin`
(MIT/Apache) only when deeper profiling is needed.

## 6. Need approval first (downloads / dependencies)

| Item | Proposal | License |
|---|---|---|
| Code font | JetBrains Mono Regular + Bold — **added** | OFL-1.1 |
| Inter Medium | Inter 500 for Label role — **added** | OFL-1.1 |
| Snapshot test | spike `egui_kittest` (present in egui fork) with wgpu/lavapipe | MIT/Apache |
| craft-libs | unify to one rev `39c7c75` (2026-11-29) | MIT/Apache |
| JPEG in Visual | `image`'s `jpeg` feature (zune-jpeg, already in lockfile via hayro) | MIT/Apache/Zlib |

New assets recorded in `ATTRIBUTION.md`; no GPL/LGPL/AGPL.

## 7. Phases

Each phase is done when: tests, clippy, fmt green; no raw color; light + dark screenshots; DESIGN-SYSTEM §8
checklist; Vietnamese row for new strings; §5 budgets do not regress; DESIGN-SYSTEM updated.

| Phase | Content | Visible result |
|---|---|---|
| **P0 Measure and hotfix** | frame-time HUD; per-range highlight cache; drop periodic repaint when idle | Smooth typing on large files, 0 CPU at idle |
| **P1 Foundation** | Type tokens (§2.2) as named `TextStyle`; radius, elevation, spacing, motion tokens; code font + Inter Medium; editor background = `surface`; one standard shadow for `raised` via `install()` | Uniform type, corners, shadows everywhere |
| **P2b Fast editor** | Stop scanning whole file every frame; per-line galley under `TextEdit`; spike own `--line-editor` (~1.5 ms typing, p95 ~2 ms); measure with `editor_frame_timing`, `highlight_timing` and HUD. Remaining: test real IME and screen reader before enabling default | Typing ≤ 4 ms at 5,000 lines |
| **P2 Component set** | Complete §3 in `components.rs`/`widgets.rs`; hidden "gallery" page (`--gallery`) showing every component, every state, both themes | One place to view and screenshot the whole set |
| **P3 Frame + Editor** | Apply §4 to frame, tabs, toolbar, breadcrumbs, gutter, find bar | Unified main screen |
| **P4 PDF + Problems** | PDF toolbar, skeleton; Problems/Log as cards, virtual-scroll raw log | — |
| **P5 Dashboard + Settings + History** | Table, thumbnails, empty state; Settings 720; horizontal-scroll diff | Every screen in one language |
| **P6 Overlays** | Toast, menu, tooltip, command palette (`Ctrl+Shift+P`) | — |
| **P7 Lock in** | §8 guardrails as CI failures; snapshot tests if §6 spike works | No regressions to old style |
| **V Visual editor** | Code \| Visual switch; Visual runs on `line_editor.rs`: edit source, non-caret lines draw formatted; steps in section V below | Compose LaTeX like Overleaf Visual |
| **P8 Review polish** | Review each screen by agy (6/10) and Codex (7/10), 2026-11-28; steps in P8 section below | No clipped text, off-kit controls or dim dialogs |

P0 and P1 first; P3–P6 can run in parallel after P2.

**P8 steps 1 and 2 done (2026-11-28):** confirmation dialogs draw with normal buttons (only background
disabled; test `a_confirmation_keeps_its_own_buttons_enabled`). All non-kit text inputs, selects, checkboxes, sliders
moved to kit `field`/`select`/`check` (dashboard, project search, bibliography,
palette, history, Settings, DOI/path/edit-bib-entry/rename/citation/spell dialogs,
find in PDF). Project search: full-panel field, Enter to search, button on line below. Editor font size is
the "13 pt" list. Three raw fields remain for a reason: find/replace fields on find bar (Shift+Enter, Escape returns
focus to editor) and PDF page number field; `raw_inputs` guard keeps that number only decreasing. Palette closes
with Escape via `escape_mods` because craft-ui retains Escape of focused text field.

**Compile bar like Overleaf (2026-11-28):** `widgets::split_action` draws Compile as a slim 26 px accent bar,
`radius::MD` corners, icon and text, thin divider, 24 px arrow part opening craft-ui menu; hover and
press independent per part. After Compile is a divider, then Log (page-with-lines icon, error count overlaid at corner) and
Export same size. On right: "1 / 3" page field matching Compile bar height, divider, zoom. The two square buttons
(thumbnail, invert colors) and two page navigation arrows moved into zoom menu. Dashboard and History also
only disable background when a confirmation dialog is open. Review after steps 1–2 (agy, Codex) in `docs/reviews/`:
unresolved are craft-ui focus ring showing only on keyboard focus (palette opened by flag has no
ring; Ctrl+K needs manual check), disabled Primary button in dark theme slightly too dark, light field border slightly faint, Provider
and Model left edges misaligned, "71% ▾" still uses ▾ character instead of icon.

**After review (2026-11-28):** format bar regrouped, margins and spacing even; Code/Reading switch
redrawn matching button height; File tree title same height as tab row and aligned with
tree; disabled primary button drawn like secondary; craft-ui control border pinned to `control_border`; Settings
rows have fixed control column, Provider/Model share edge, API key warning left-aligned. Remaining: right edge
of Model field is ~4 px shorter than select.

**P8 steps 5–8 done (2026-11-29):** status bar actually 24 px high (panel default frame eats
9 px and clips text). PDF toolbar same height as tab row, so the first three pane rules are at one height. Dialogs
use craft-ui `roomy` margin. Settings: rule under title and between nav column; every row is
title + description on left, control on right, switch ends at right edge of select cell; show real defaults
("Project default (Latexmk)", "Default (en_US)"); width constant across tabs. New token
`divider` (line.divider) for rules on raised layer, because in dark theme `separator` matches
`raised`. Kit: `kbd` key shape; Danger bold red with white text (pinned `StatusBadSolid*` and
`TextOnStatus`); neutral badge border uses `separator`; square logo 24 px. Empty state for
Bibliography (with "Import .bib file…") and for empty search results. History: "…/method.tex",
state is badge, diff always shows scrollbar. Dashboard: select-all checkbox, name and path centered.
Gallery: Code | Visual switch.

**P8 step 9 (2026-11-29):** reshot 28 screens; Codex scored 7.5/10
(`docs/reviews/2026-11-29-p8-codex.md`), confirming steps 5–8 fixes. agy could not review (quota
exhausted, send again after reset). Also fixed per Codex: light theme showed 4 px canvas strip above PDF toolbar
rule (removed gap between toolbar and rule); API key status is full-width sentence on line below instead
of squeezed in control column; Trust dialog puts path on its own line. Remaining, moved to other work:
Visual still showed raw preamble/`\input`/label keys (phase V2–V3, done); PDF text slightly
blurry at 71% (**fixed 2026-11-29:** page built at `zoom × ppp` but rounded down, e.g.
435×563 px, then stretched into 436×564.2 px cell with LINEAR filter so every pixel re-interpolated; now draws
exact texture pixel size from a pixel corner, NEAREST filter, test
`a_page_texture_is_drawn_one_texel_per_pixel`); have not screenshotted no-results search and open menu for review.

**Phase V, Visual editor (from 2026-11-28, replaces read-only Reading mode):**

- V1 (done first): Code \| Visual; Visual always uses `line_editor.rs`. Lines after `\begin{document}` not
  containing caret draw formatted: `\section`… as large heading, `\textbf`/`\textit`/`\emph`/
  `\texttt`/`\underline`, `\item` as bullet, `\label`/`\ref`/`\cite`/`\eqref` as accent-colored chips,
  `$…$` italic in math color, `\%`/`\&`/`~` as characters, comments dimmed. Line with caret shows raw source.
  Each drawn character remembers source byte position, so click, ↑/↓, selection and screen reader stay correct.
  Typst: `=` heading, `*bold*`, `_italic_`, `-` bullet.
  **V1 done (2026-11-29):** `visual.rs` (format one line, each character keeps source byte) and
  `line_editor.rs` (`Options::visual`: non-caret lines formatted, caret line source, line
  height measured per line, always wrap). Click, ↑/↓, selection, IME, undo, spell check and screen
  reader go through source byte table. Code remains `TextEdit` (or line editor with `--line-editor`);
  Visual always line editor. Read-only Reading mode removed. Not yet: image formulas, figures, tables,
  nested indented lists, `\maketitle` showing title block, testing real IME in Visual.
- V2: display formulas as images (using `math_preview` after trusting project), `figure` shows small image.
- V3: `tabular` table as view-only grid; nested lists indented by level.
  **V2 and V3 done (2026-11-29):** `visual::scan_latex` scans whole document (0.7 ms for 5,000 lines,
  reruns after each edit) to know list depth and *folded blocks*: preamble, display formulas
  (`equation`/`align`/… and `\[ \]`), `tabular`, `\includegraphics` lines. When caret is outside, folded block is one line;
  caret enters and whole block opens to source (like Overleaf). Preamble becomes line
  "› Preamble · N lines"; `\maketitle` shows title and author. Formulas are images built by TeX (only
  when build allowed; before that italic math-colored text); figures are small images (PNG, or first page of
  PDF via craft-pdf; JPEG readable since 2026-11-29, zune-jpeg decoder already in lockfile).
  `visual_assets.rs` does one job at a time on a separate thread, only reads files inside project. Tables drawn
  as grid, first row bold. Lists indent by level, bullet changes by level (• ◦ ▪), numbered lists
  use 1. / a. / i.; lines containing only structural commands (`\begin{itemize}`, `\centering`) take no space.
  `\ref`/`\cite` and `\label` are chips; `\input` is chip "→ path". View screenshot:
  `cargo test -p pho-typeset-ui-egui visual_picture -- --ignored` with `VISUAL_PICTURE=…png`.
  Not yet: `figure` captions attached to image, tables with `\multicolumn`, testing real IME in a block.
- V4: toolbar (B, I, H, …) in Visual applies to selection like Code; IME and undo like Code.
  **V4 done (2026-11-29):** already correct via shared command path (session → line editor receives external
  change as one undo step); test `visual_mode_takes_format_commands_undo_and_typing` locks it in: select text,
  Italic, one Undo/Redo restores command, keypress and Vietnamese IME into source.
  Overleaf shortcuts (2026-11-29, user's choice): Ctrl/⌘ Enter compile,
  Ctrl/⌘ B bold, Ctrl/⌘ I italic (Format menu, palette, shortcut table; test
  `overleaf_shortcuts_format_and_compile`).
- V5: screenshot comparison with Overleaf, agy/Codex review, make Visual the usual choice.
  **V5 (2026-11-29):** compared with Overleaf Visual (view only): preamble folds into wide bar
  "Show preamble ⌄" like Overleaf. Not followed: serif font and white page background (need new font,
  i.e. download; app keeps its theme). Code | Visual choice remembered between opens
  (`ui.json`, `editor_view`); default remains Code. Codex review 6/10
  (`docs/reviews/2026-11-29-visual-codex.md`, agy quota exhausted). Fixed per review: blocks only fold
  when alone on their own line (do not swallow before/after text, `\includegraphics…\caption` keeps
  source, text after `\begin{document}` leaves preamble); `\verb` and `verbatim`/`lstlisting`/`minted`
  are never structure; nested environments close correctly, unclosed blocks keep source;
  lists read in line order, `\item` outside a list keeps source; `\href` shows label only,
  `\url` underlined, unknown commands keep nested brace groups; escaped `\}` not counted. Selection across folded
  block covers whole block. Formula images keyed by preamble macros (change `\newcommand` rebuilds, error
  retries), figure stat refresh on file modification every 2 seconds, over 256 textures restarts from scratch,
  PDF page capped at 2,048 px per side before building. Formulas are masks tinted text color (no
  longer white tag in dark theme); tables and figures left-aligned like text; reference chips lightly tinted accent;
  formula without image shows reason ("Allow build to see rendered formulas").
  Three remaining review points fixed (2026-11-29): PageUp/PageDown move by displayed distance
  (folded block counted by its height; test `page_down_moves_by_what_is_drawn_not_by_folded_source_lines`);
  preamble bar is its own disclosure button (Tab-focusable, Enter/Space/mouse/screen reader open
  preamble, role Button, `expanded = false`, focus ring; test
  `the_folded_preamble_is_a_disclosure_button`); figure is opened first then opened file verified to be inside
  project (device + inode), read through that handle, decoded PNG capped at 8,192 px per side and
  256 MiB (test `a_figure_swapped_for_an_outside_file_is_not_read`). Remaining: manual Vietnamese
  IME testing inside folded blocks.
  **Added (2026-11-29):** custom environments keep `\begin{…}{…}` like Overleaf; figure,
  table, center show no bullet and hide placement option `[h]`; `\caption` shows "Caption:" then italic text;
  tables support `\multicolumn` (merged cell, no inner vertical rules).

  **WYSIWYG (2026-12-18):** Code | Visual | WYSIWYG. WYSIWYG draws the caret's line formatted and
  edits through `visual.rs` source spans/caret boundaries: typing, Paste, IME
  preedit/commit/delete-surrounding, Backspace/Delete, arrows, Enter, Copy/Cut and single- or
  multi-line selections on semantic lines keep hidden markup (including selections across
  formatting/newlines); list/ref decorations stay in source, structural-only lines
  (`\begin{itemize}`, `\end{itemize}`, `\centering`) stay hidden and navigation/selection skip
  their markup; folded blocks (preamble, display math, tables, figures) stay rendered read-only and
  locked when the caret enters, their hidden continuation lines are skipped, selection/IME ignore
  them and Enter starts after the block; the preamble bar stays an explicit disclosure button that
  opens the preamble source; `\maketitle` is drawn as the generated title/author/date block with
  the caret at the command's end and edits leave the command intact. Tests
  `wysiwyg_caret_boundaries_keep_hidden_markup`, `wysiwyg_mode_edits_formatted_lines_without_touching_markup`,
  `wysiwyg_multiline_selection_and_ime_keep_hidden_markup`, `wysiwyg_skips_hidden_structural_lines`,
  `wysiwyg_draws_maketitle_formatted_and_keeps_command_intact`,
  `wysiwyg_keeps_folded_blocks_locked`, `wysiwyg_preamble_stays_folded_until_disclosure`.
  **WYSIWYG list structure (2026-12-20):** `FormatAction::BulletList`/`NumberedList` dispatch to
  `format::apply_wysiwyg`: plain lines still create a list; inside an `itemize`/`enumerate` the
  enclosing environment converts to the target kind, or unwraps to plain item text when the
  active kind is repeated (nested/complex lists are left unchanged; Typst toggles `- `/`+ `
  markers). Other structural commands (`\centering`, figure/table markers) still need
  Code/Visual. Tests `format::tests::wysiwyg_lists_create_convert_and_remove_without_losing_items`,
  `format::tests::wysiwyg_typst_list_markers_toggle`,
  `wysiwyg_toolbar_lists_create_convert_and_remove_semantically`.
  **WYSIWYG alignment wrappers (2026-12-20):** Formatter Format menu exposes `Center`, `Flush
  left`, `Flush right` (hidden for Typst). In LaTeX they create, convert or unwrap
  `center`/`flushleft`/`flushright` environments semantically, preserve interior lines, and no-op
  when the selection cuts an existing wrapper/list, touches a fold/structural line, or creates
  inside a list; only begin/end marker names change on conversion. Tests
  `format::tests::wysiwyg_wrappers_create_convert_and_remove_without_losing_content`,
  `wysiwyg_toolbar_wrappers_create_convert_and_remove_semantically`. `\centering` declarations and
  figure/table interiors remain Code/Visual limitations.

**P8, proposed order** (both reviewers noted or re-checked on screenshots):

1. Confirmation dialog dimmed: `frame()` calls `ui.disable()` on whole window before `show_dialogs`, so
   Cancel and "Trust and build" look disabled. Disable background only.
2. Non-kit inputs and selects: `TextEdit::singleline` (dashboard, project search, bibliography,
   palette, AI model), `ComboBox` (all Settings pages), `Checkbox` (dashboard), `Slider` (font size).
   Use `search_field`, add `select` to kit with unified width; add both patterns to §8
   guardrails. Inputs must show border in both themes (light: blends into background; dark: black box).
3. Project search: button clipped to "Sea…"; full-panel input, search with Enter.
4. ~~Reading~~: replaced by Visual (phase V); Reading bugs no longer apply.
5. Frame geometry: status bar below 24 px, PDF pane missing rounded corners and extra `surface` border,
   first pane rules at three heights, editor toolbar missing `PAD`, log button uses file icon (needs
   log/diagnostics icon since Problems removed from rail).
6. Dialogs: 20 px padding, rule under Settings title and between nav column; even line rhythm;
   "13 pt"; API key warning left-aligned; show actual default values (engine, spell language).
7. Kit: `kbd` key shape, Danger button, lighter neutral badge border, square brand mark, empty
   state for Search/Bibliography with action (add `.bib`, API key guidance). Every gallery
   change sent to agy and Codex for review.
8. History and dashboard: middle-ellipsis filename (`…/method.tex`), horizontal scroll indicator in diff,
   table row padding, select all.
9. Reshoot every screen with build state, Problems/raw log, keyboard focus; review again.

Not yet agreed: palette (agy: raw input, misaligned heading, 12-line limit; Codex: fine); PDF pane
(agy only); status bar (Codex only, screenshot shows text touching bottom edge).

## 8. Guardrails to keep consistency

**Enabled** in `scripts/ui-check.sh` (runs in CI), baseline in `scripts/ui-baseline.txt`
(2026-11-28, after P7: all zero). Each number may only
decrease; increase fails script, decrease reminds to lower baseline. Goal is 0 at P7.

| Check | Allowed in |
|---|---|
| `ui.button(`, `egui::Button::new`, `selectable_label`, `CollapsingHeader`, `ui.separator()` | `components.rs`, `widgets.rs` |
| `corner_radius(<number>)`, `CornerRadius::same(<number>)` | `theme.rs`, `widgets.rs` |
| `Margin::same/symmetric(<number>)`, `add_space(<number>)` | `theme.rs`, `components.rs` |
| `.size(<number>)`, `.small()` on `RichText` | `theme.rs`, `fonts.rs` |
| `TextEdit::singleline`, `ComboBox::`, `egui::Checkbox`, `egui::Slider` (`raw_inputs`, baseline 1) | `components.rs`, `widgets.rs` |
| `Color32::from_*` | `theme.rs` (existing) |
| Unused translation rows: every key in `i18n/vi/pho-typeset.tsv` must exist in source | whole repo (added 2026-11-29) |

## 9. Out of scope

Within current UI/Preview 4 implementation scope: realtime/cloud, replacing build pipeline, deploying
LSP and user-created themes (light/dark only) remain out of scope. §1.3 TC04/TC05 only open
separate roadmap/research for language services and backend; do not bring them into release scope
or replace existing compiler/trust rules.

## 10. Progress log

Current merged scope after PR127 and separate native/benchmark acceptance: [roadmap status](ROADMAP-STATUS.en.md). Historical progress entries below retain their original tested source.

Recorded in time order, to know why the code looks as it does. Parts still true moved into
[DESIGN-SYSTEM.en.md](DESIGN-SYSTEM.en.md) and [ARCHITECTURE.en.md](ARCHITECTURE.en.md).

### 10.1. P0–P7 (2026-11-28)

Already present: four color layers with contrast tests, custom-drawn widgets (rail, tab, row, toggle) sharing one
state set, arrow keys in tree, 4 px grid for bars.

**P7 (2026-11-28):** ratchet to **0** for all four counts and locked at 0 — from now CI fails if any screen
reuses raw egui button (`ui.button`, `Button::new`, `selectable_label`, `CollapsingHeader`,
`ui.separator()`) or numeric spacing/radius/font size outside `theme.rs`/`components.rs`. Dialog buttons
by type (Primary/Secondary/Ghost), lists in dialogs become `row`/`menu_radio`, command hint
is `components::chip` (drawn with egui because it needs real focus transfer by id), logo and math/citation chips of
Reading view are kit components. **Snapshot test done:** `egui_kittest` (feature `wgpu`, not using `snapshot`) renders
gallery and editor in both themes with wgpu/lavapipe, compares with PNG in `crates/ui-egui/tests/snapshots/`
(`snapshots.rs`; threshold ~25 pixels/1.28 M — changing control radius from 6 to 3 failed test; ran
3 times with zero pixel difference). Update with `UPDATE_SNAPSHOTS=1`; machine without Vulkan skips,
unless `REQUIRE_SNAPSHOTS=1` set. CI installs `mesa-vulkan-drivers` (lavapipe), sets `REQUIRE_SNAPSHOTS=1` and
uploads `*.new.png` to `changed-snapshots` artifact on failure (not run on real CI yet). Snapshots caught three real bugs: (1) editor galley
cache kept old layout when font atlas rebuilt → garbled text (now keyed by `atlas_generation`); (2) "▾" absent
from Inter → JetBrains Mono as fallback; (3) editor had no AccessKit name (now "Source of
<file>"). Test needs craft-ui to receive theme each frame (`fonts::craft_input`) like app's `raw_input_hook`. Performance:
structural test `an_edit_recolours_only_what_it_can_affect` runs in CI; timing numbers are
`highlight_timing` test (`--ignored`, release).

**P2b measured part done (2026-11-28), p95 not met yet:** measured full app frame (test
`editor_frame_timing`, `--ignored`, release, 5,000 lines without blank lines, 100 frames) instead of only
highlight part. Turned out most time is not in `TextEdit` but in whole-file work every
frame. Fixed while keeping `TextEdit` (IME, undo, selection, AccessKit unchanged):

- find formula under caret only in local region (TeX stops math at blank line, max 200 lines each
  side) and with byte search (7 ms → ~0.1 ms);
- line count, column, longest line length from `text_index.rs`, patch changed part only;
- status bar word count waits 0.5 s after last key (5 ms per key);
- command completion finds caret byte offset by 64-byte blocks (`completion::byte_offset`);
- gutter draws only visible line numbers;
- `highlight::Cache::line_galley`: one galley per line, one key only lays out changed lines
  then concatenates (`Galley::concat`), line breaks matching egui cache. Test
  `line_galleys_match_a_whole_layout_after_every_edit` compares rows, meshes and `is_empty()` with egui whole-text
  layout. Previously, after an idle frame egui cleared section cache so next key
  laid out all 5,000 lines again.

| Frame (median / p95) | Before | After |
|---|---|---|
| Idle | 9.9 ms | 1.4 / 1.8–2.2 ms |
| Type one key | 23 ms | 3.4–3.7 / 4.6–5.3 ms |
| Scroll | 10.5 ms | 2.0–2.2 / 2.9–3.1 ms |

Median already below 4 ms; p95 not yet. Fixed remaining part is `TextEdit` in egui fork: each
key copies whole buffer a few times (`prev_text`, undo state, `ValueChanged` events), about
1.3 ms at 5,000 lines. To go lower requires changing egui fork (upstream change) or building own
editor widget. Own widget spike not done yet: main risk is Vietnamese IME. Spell check still takes
whole-text layout path, but underline only appears when text unchanged since check.

**Own editor spike (2026-11-28, `--line-editor` or `TYPESETCRAFT_LINE_EDITOR=1`):**
`line_editor.rs` replaces `TextEdit` when flag enabled. It lays out a line on first need, only draws
visible lines, does not copy whole buffer per key. Default remains `TextEdit`. Compatibility kept:

- caret and selection live in `TextEditState` with same id, so go-to-line, find, completion,
  format work unchanged;
- IME goes through fork's `egui::ime_context::ImeContextTracker`: pre-edit in buffer, commit
  replaces it, surrounding text and cursor rect sent to platform;
- undo is difference between two frames, so edits from Format menu, rewrite, replace all also become one step;
  consecutive typed characters merge into one step. Each file keeps its own undo history across tab switches; file edited while away
  (reload, replace across project) comes back with that change as an added step.
- spell underline like old editor (stroke in job section), but only relays out lines
  that gain or lose underline; typing one key removes underline in that same frame. Image comparison test: 0 pixel difference
  from `TextEdit` (`line_editor_underlines_spelling_like_text_edit`).
- screen reader gets text runs like `TextEdit` (one bidi direction per run, max 255 characters,
  newline at end of last run on line), but only visible lines plus caret line
  and other end of selection; selection set on editor node; accepts `SetTextSelection`,
  `ReplaceSelectedText`, `SetValue` (undoable). Needs testing with real Orca/NVDA/VoiceOver: reading
  whole document with reader keys may stop at edge of visible part.

Measurements same machine, same time (`editor_frame_timing` runs both, wrap on, 5,000 lines, 100 frames):

| Frame (median / p95) | `TextEdit` | `--line-editor` |
|---|---|---|
| Idle | 1.3–1.5 / 1.4–1.9 ms | 1.1 / 1.2–1.3 ms |
| Type one key | 3.1–3.2 / 3.7–4.1 ms | 1.4–1.5 / 2.0–2.2 ms |
| Scroll | 1.9 / 2.0–2.9 ms | 1.6 / 1.8–2.1 ms |

(Machine was quieter during this measurement than P2b above so `TextEdit` is lower too.)

Checked: light and dark editor snapshots of spike match `TextEdit` images
(`snapshot_line_editor_matches_text_edit`); tests for typing, keys, selection, clipboard, undo, external edits and
one "chào" typing through pre-edit (`line_editor::tests`); runs in real window with `--sample`.

Not yet, needed before enabling default:

1. Real IME test: ibus-bamboo, fcitx5-unikey on Linux, Telex on macOS and Windows; and real screen
   reader. Tests only inject simulated egui events.
2. Details: no caret blinking (idle = 0 repaint). Home only to start of line. No auto-scroll
   when dragging selection past edge. Custom word boundaries (letters, digits, `_`).

**P6 main part done (2026-11-28):** all menus (top bar, File/Edit/View/Insert/Format, Layout, file tree
menu, dashboard ⋯ and File menus, zoom) use kit menu rows (`components::menu_item`,
`menu_item_key` with shortcut column, `menu_check`, `menu_radio`, `menu_separator`, `menu_heading`); toast has
status icon, errors stay 8 s; command palette `Ctrl+K` (`palette.rs`) searches commands and files. Bug fix:
Ctrl+K and Ctrl+W now consume keys — previously old egui editor also deleted rest of line / before
caret. Ratchet: 57 raw widgets, 30 numeric spacings. Not done: P7 (snapshot test),
move to craft-ui menu/command registry.

**P5 mostly done (2026-11-28):**
- Dashboard: empty states via `components::empty_state_with` (multiple buttons, centered), each item says
  its own thing (Archive, Trash, no search match); multi-select bar, rename/add-tag form and
  remove-from-list confirmation use kit buttons; spacing on scale.
- Settings: dialog width 720 (nav 200 + page 500), page title, each on/off option is craft-ui `switch`
  with description below; rules via `theme::rule`.
- History: snapshot cards use shared selected color + accent bar; kit buttons; diff only lays out visible lines,
  long lines scroll horizontally, one code line high (P1 set control 28 px, `ui.horizontal` inherits that height
  — where it is a text line not a control must restore `interact_size.y`).
- **Not done:** page-1 thumbnail on dashboard (needs background render worker + disk cache, separate);
  dashboard table still hand-drawn (uses tokens correctly), ⋯ and File menus are P6; diff does not highlight changed words
  within line yet.

**P4 done (2026-11-28):** Compile is craft-ui `SplitButton` (Compact) with menu of checkable entries
(Auto compile, Draft mode, Stop on first error, engine LaTeX, Settings…); while building
button becomes "Cancel build" with spinner; removed hand-drawn `primary_split`. Error/warning count is `badge`.
PDF toolbar: Copy text, spinner, zoom menu use kit; removed −/+ buttons duplicating zoom menu to fit 480 px pane.
Problems: `segmented` Problems/Raw log and severity filter with counts; each error is
`components::problem_card` (severity badge, file:line, message, code-font details), one button
with full AccessKit name, ↑/↓ navigation (`KeyNav`); empty state via `empty_state`; Raw log only lays out
visible lines (`show_rows`) and has "Copy log". Not yet: find in raw log, skeleton for PDF page
(unrendered page is already white frame with "Rendering preview…" text).

**P3 editor part done (2026-11-28):** single-row editor toolbar (Undo/Redo · H/B/I/… · breadcrumbs ·
Code/Reading via `segmented` with track · settings · find), removed separate breadcrumb row (only shows
path for files in subfolders); find bar floats on `raised` with icon button and kit buttons; gap between panes
4 px; Settings nav uses `row`. Not done: top bar menus (P6).

**agy review (2026-11-28)** of kit — fixed: row radius 6 and selection bar do not clip corners, tab bar
3 px, chevron 12 px away from folder icon, unsaved dot 6 px, row hover kept when pointer over ⋯
button, ←/→ in tree redraw immediately, normal label uses `text_primary`, segmented has track, removed duplicate wrappers
in `icons.rs` and `tag_chip`, enabled §8 ratchet. Remaining, by phase: `Kbd` lacks key border, Danger
button and neutral/count badge too loud (craft-ui style), kit does not return `Response`/`enabled`
for segmented/switch/field, no disabled token, `raised` = `surface` in light theme (deliberate, relies on
border + shadow).

**Bugs found while doing P3:**
- Fixed: kit and `icons::icon_button` returned egui `Response`, whose `clicked()` ignores
  Enter/Space and AccessKit on craft-ui buttons. Now return `ButtonOutput` (uses craft-ui click rules);
  menus open via `components::menu_for`. Headless tests now install craft-ui runtime like app.
- Fixed: when craft-ui runtime runs (as in app), Escape with nothing focused, or when a
  craft-ui control has focus, is no longer an egui key but window `Cancel` intent. History
  read raw keys so Escape did not cancel edited label and did not leave History; find bar also did not close after
  pressing ↑/↓. `widgets::escape_pressed` reads both sources (via `with_window_intents`) and consumes
  key; History and find bar use it. Old test missed bug because it ran without runtime, and sending Escape
  repeatedly did not release key (runtime treats as key hold).

**P2 done (2026-11-28):** kit in `components.rs` wraps craft-ui components (Button, SplitButton,
Segmented, Switch, Checkbox, TextField, Badge, Progress, Spinner, Kbd) and draws card, empty state,
skeleton, section title; `--gallery` shows everything. Hover/press/select colors come from craft-theme so
custom-drawn widgets and craft-ui match. See [DESIGN-SYSTEM.en.md](DESIGN-SYSTEM.en.md) §5.

**P0 and P1 done (2026-11-28):** HUD `F9`; idle test no repaint; toast wakes once when
expired instead of polling 250 ms; editor galley cache; type/radius/shadow/motion tokens; JetBrains Mono
and Inter Medium; editor background = `surface`; all handwritten font sizes moved to scale. Range highlighting:
each line carries state (in math/verbatim), one keypress re-highlights only from edited line to first
matching line again; same-colored runs merged.

Measurements (release, 5,000 lines, one line with many markups on five lines; test `highlight_timing`):

| Work | Before | After |
|---|---|---|
| Frame with unchanged text | ~4–8 ms (re-highlight whole document) | 0.07 ms |
| Highlight after one key | 4.4 ms | 0.48 ms |
| Whole frame per keypress | ~10 ms | 8.7 ms |

Rest of keypress frame used to be whole-document layout in `TextEdit` (5.2 ms) and one job
copy (3.1 ms). P2b replaced with per-line galley, see P2b note above.

Measured on 2026-11-28 code:

| Indicator | Count | Consequence |
|---|---|---|
| Raw egui buttons (`ui.button`, `egui::Button`) | ~150 | Buttons one style per place, not token-based |
| craft-ui buttons (`components::*_button`) | 7 | Component system exists but barely used |
| Numeric corner radii | 16 | Corners differ between card, menu, field |
| Odd `Margin`/`add_space` numbers (5, 6, 7, 10, 44…) | ~45 | Uneven spacing rhythm |
| Handwritten font sizes (`size(..)`) | ~22 → 0 | Moved to scale (P1) |
| Custom shadows | 1 → 0 | Two standard shadows (P1) |
| `selectable_label`/`CollapsingHeader`/`ui.separator()` | ~53 | Two design languages on one screen |
| egui default code font; editor background off `surface` layer | fixed | JetBrains Mono, `surface` background (P1) |
| Whole-document syntax highlighting every frame | fixed | Galley cache + range highlighting + per-line galley (P2b) |

**Root cause:** tokens existed, but no *sufficient component set* and no *guardrails*, so
each screen built its own. Plan therefore follows: settle language → complete component set → convert
screens one by one → lock in with automated checks.

### 10.2. After P8 (2026-11-29)

**After P8 (2026-11-29):** raw log has find field (matching lines only, match highlight, line count); PDF page being
rendered is a text-line placeholder instead of "Page N" label; dashboard has page-1 thumbnail (background
thread, PNG cache in state directory keyed by path, size and modification time of PDF); palette lists all
results and scrolls after 12 lines (keyboard-selected row always in view), group heading aligns with text
of row; PDF page has text layer for screen readers (each line is a Paragraph in page node,
with position; test `pdf_pages_expose_their_text_lines_to_screen_readers`).

**After P8, round 2 (2026-11-29):** PDF can be read and selected by keyboard: Tab to page (focus
ring), arrows, Home/End move reading cursor (across pages), Shift selects, Ctrl/⌘ A selects whole page, Ctrl/⌘ C copies;
each line is a TextRun with per-character positions, page reports cursor and selection to screen
reader and accepts selection from it (test `pdf_text_is_read_and_selected_by_keyboard`). UI text
consistently says "Compile"/"Biên dịch" instead of "Build" (notifications, dialogs, status, log); CLI
commands and code names keep "build". Dashboard thumbnails regenerate automatically when project PDF changes while
list is open (recheck every 2 seconds; test `a_new_build_is_noticed_while_the_list_is_open`).

**Tried on real app (2026-11-29):** HiDPI 2× (`WINIT_X11_SCALE_FACTOR=2`): interface, PDF text and
Visual sharp. Trial exposed a fixed bug: opening a file in Visual put caret on line 1 so preamble always open;
now caret moves to first line after preamble when file opens or Visual is enabled (test
`a_file_opened_in_visual_starts_with_the_preamble_folded`). Could not test, needs a person: typing
Vietnamese with real fcitx5, real Ctrl+K (machine has no key simulation tool; per craft-ui code, key goes
through `raw_input_hook` enabling focus ring, while `palette_picture` test bypasses that layer), Orca (desktop
accessibility off so AccessKit not on AT-SPI). Project directory is not a git repo yet.

### 10.3. Collapsible writing workspace (2026-12-24, R1)

**Decision:** keep egui, craft-ui and the PHO accent. Keep a 4-point gap between the three
surfaces (rail with sidebar, editor, PDF). Do not replace the gap with a hairline. Dividers have
wider pointer targets than the visible gap; the two SyncTeX arrows are separate and require a
current, linked PDF. No new services, dependencies or compiler privileges.

**Implemented on the UI branch:**

- New split workspaces divide the remaining width equally between editor and PDF. Drag a divider
  to resize, pull toward the edge or double-click to collapse, then pull out or double-click the
  edge to reopen. Only a released drag or AccessKit resize changes the preferred width. Narrowing
  the window must not overwrite it.
- Drag the horizontal divider between the tree and outline. Closing the outline gives its space to
  the tree. The project remembers the ratio and PDF fit-height flag; old snapshots remain readable.
- **Layout → Focus mode** (`Ctrl/⌘+Shift+M`) temporarily hides the rail, sidebar, PDF, status bar
  and project tabs. File tabs and menus stay accessible. Toggle again or press Escape outside Vim
  when no overlay owns the key. **Reset layout** restores split view, sidebar and default tree ratio.
- The project menu offers PDF, ZIP and submission checks. Narrow panes move formatting into `…`
  and show a compact log filter. PDF zoom adds 25–400% entry, fit height, fit page and a 125% preset.
  Dragging reuses textures rather than queuing every intermediate scale. Build semantics are unchanged.

**Independent-review fixes:** compact editor heading choices are inline in More, the PDF zoom
menu scrolls within the viewport, and reopening a collapsed edge retains the current project's
preferred width rather than an earlier project's cached egui panel width. A completed history restore
reports recovery-checkpoint failure as a warning while refreshing the editor/indexes; retry remains
pending until the recovery store is refreshed. Regression tests cover each path.

**Acceptance follow-up:** [W01–W08 headless QA evidence and remaining manual matrix](WORKSPACE-QA.en.md);
check mouse, keyboard and AccessKit, project switching, resizing and reading position on desktop. Verify Vietnamese IME,
125/150% scaling, long menus and multi-page PDF latency on desktop. Follow with project search, review
alongside source, then history. Hosted sharing is not a release prerequisite.

### 10.4. Project search controls (R1)

The project search panel adds **Match case (Aa)**, on by default, and **Whole word**, off by
default. The engine command `project.search` accepts optional boolean `match_case` and
`whole_word` parameters; older callers retain literal, case-sensitive substring search. Input
is escaped, never interpreted as user regex. Case-insensitive matching uses Unicode simple
case folding, not accent stripping, normalization or multi-character case expansion. Whole
word uses Unicode word boundaries on word-character edges (letters, marks, numbers, connectors,
join controls); a literal leading backslash already delimits a TeX command, and `\section` does
not match `\sectional` with Whole word enabled.

The asynchronous worker keeps the 500-hit/64 MiB bounds and cancellation, uses a 10 MiB pattern-compile budget, and retains
project containment checks and open unsaved buffer precedence. Columns are original character
positions, including after CRLF and differently sized UTF-8 case variants. The panel clears
previous results when criteria change, shows the number of returned matches alongside each file
(with the partial-result warning if capped), and exposes file:line:column result names. Tab
focuses results, Up/Down and Home/End move through them, and Enter or Space opens the selected location without editing source.
The shared tree/outline/result navigation helper prevents the same arrow key from also triggering
egui's deferred geometric focus move, including the first arrow after AccessKit focus.
No network or compiler action is involved. No new dependency.

Regression coverage targets Vietnamese and combining marks, Unicode byte-length variants, TeX
commands, regex punctuation treated literally, unsaved edits, cancellation, cap, and keyboard
navigation. Desktop verification (narrow panes in en/vi, scaling, real keyboard/IME and screen
readers) remains pending. The next slices are review alongside source and history comparison.


### 10.5. Two editor modes (2026-12-24, R1)

The owner requested only **Code | Visual**, with Visual using the former semantic WYSIWYG
behavior (not the earlier mode that exposed raw source on the active line). The source remains
the single document model; no unsupported fold is made editable by changing the label. Open
preamble source via its explicit disclosure, and use Code for complex structures. Old settings
and workspace snapshots storing `visual` or `wysiwyg` both open as Visual; new snapshots use
`visual`. Code stays the default. No file-format, dependency, network or save behavior changes.
This supersedes the historical three-mode descriptions in the earlier dated entries. Test the
mode switch, legacy settings/snapshot migration, undo, IME, caret and hidden-markup invariants;
manual native IME/accessibility/scaling verification remains open.


### 10.6. Review reader alongside source (R2, first slice)

A Review rail opens a nonmodal local reader with This file/Whole project and
All/Unresolved/Resolved filters, counts, read-only quote/diff/replies, and a guarded Go to comment
action. Selection is by the existing comment's value identity (file, offsets, quote, text and
suggestion), not its row index; indistinguishable duplicates cannot navigate. The reader caches
status for the selected comment only and revalidates against the indexed path and live buffer
when Go is invoked. Stale ranges with a unique matching quote may navigate to its char offset;
invalid, missing and ambiguous anchors are visibly blocked. No source is opened while merely
listing comments in the new reader.

The first slice retains the existing separate Comments mutation dialog, makes its source reads
and jumps use the same safety boundary, refuses legacy Apply unless the current stored range/quote is
exact and unique (including overlapping repeats) and the unique stored comment list still matches
the modal snapshot, fixes the last-item delete panic, and does not add Accept/Reject or an Undo
guarantee to the sidebar. Apply is disabled while the dialog has unsaved thread edits or
uncommitted input; save and reopen the existing Comments dialog first. If the stored comments
changed, preserve the rejected snapshot in a read-only copy with an explicit Copy JSON action and
never write it over the fresh store. Comment import
format and merge semantics are unchanged. No new dependency, network, compiler privilege, or
source save action is introduced.

Minimum acceptance: verify absolute/traversal/unindexed/missing paths, project ancestor/parent/final symlink and
FIFO substitution, invalid UTF-8/oversized disk or buffer, malformed ranges/empty or overlapping duplicate quotes, source changes
between inspection and navigation, invalid attempts leaving active document/buffers untouched,
valid UTF-8 jump, reloading/switching projects without cross-project selection, keyboard and
AccessKit controls, and deleting the final legacy comment. Real desktop en/vi, light/dark, DPI,
IME and screen-reader checks are still pending. The second separately approved R2 slice will
address safe Accept/Reject and transaction/Undo behavior.


### 10.7. Local review decisions (R2, second slice)

Accept writes a local Pending decision before applying one guarded, exact and unique
replacement to the unsaved editor buffer. The original quote, proposal and replies
remain in the comments store; one Pending acceptance at a time is allowed. The file
is excluded from autosave and immediately checkpointed to recovery; only an explicit
Save can publish source. A live acceptance can undo only its own unchanged transaction;
edits, closing/reopening the project, saving or a newer transaction invalidate that
receipt. Legacy Apply/Reject use the same controller and recorded decisions are protected
from stale modal writes. Reject is metadata-only and retains the proposal. Accept and
Undo update only the checked editor buffer and do not re-read unrelated indexed files;
live completion sees open edits and persistent indexes refresh on explicit Save.
An uncertain metadata clear after Undo leaves a dirty rollback excluded from autosave.
Review pins the opened project directory identity across the session: a different real
directory at the same path blocks navigation, decisions and a live acceptance's explicit
Save. Windows retains no-delete-sharing per-operation ancestor handles; Unix checks identity
at operation boundaries, not an atomic lock against concurrent renames. Malformed local
decision records fail closed rather than being silently filtered out.

After successful explicit Save of the exact expected buffer and a checked read of saved
source, mark Accepted. If checkpoint, metadata publication or save verification fails,
the proposal remains available; an uncertain Pending decision blocks replay. On restart,
discard or later edits, Pending requires explicit metadata-only reconciliation after
inspecting source or its recovery draft. Reopen proposal does not revert source. No
undo across restart or automatic inference from a matching quote is promised.
Portable import/export preserves the proposal but not an actionable local Pending marker.
The existing recovery lock and fresh-list checks protect cooperating writers; separate
draft and comment files are not a globally atomic transaction against external writers.
No network, compiler, new dependency or automatic source publication is added.


### 10.8. History safety (R2, prerequisite to history comparison)

History now refuses incomplete snapshots: it refreshes and validates the source set, rejects
missing known sources, read errors, unsafe/aliased paths, invalid UTF-8 and oversize sources, and
requires both raw source text and encoded JSON to remain within 64 MiB. Dedup compares exact
validated file content, not just a hash. New IDs never overwrite an older entry and the published
snapshot is flushed and read back through the bounded reader before use. The existing retention
limit of 50 unlabelled entries during ordinary capture and unlimited labelled entries is unchanged.
A pre-restore backup skips pruning so it cannot remove the selected snapshot; unreadable or changed
label metadata suppresses pruning. Older snapshots captured by the previous implementation cannot
prove their historical completeness and do not imply source absence or deletion.

Restore replaces only existing, uniquely indexed source targets in the selected snapshot;
it does not create missing files or delete additional sources. The current source set, including
unsaved source-buffer content checked against its original disk text, must have a separate exact
verified backup before any overwrite. Pending recovery or an unresolved dirty disk conflict
blocks the restore. All existing targets are preflighted and staged first; each is rechecked
against its original bytes, file identity and permissions just before replacement. The original
project-root identity is pinned at project open; a different real directory replacing the same path
is rejected, even when its filenames match. Per-file replacement and
backup are durable where supported, but a project-wide restore is not globally atomic. The result
reports the backup ID, committed paths/count, uncertain paths and any stop warning. Only definitely
written open buffers are reconciled; unwritten dirty buffers remain dirty, and the recovery/index
and PDF freshness are refreshed after committed or uncertain changes. The restore invalidates
prior transaction undo and does not itself initiate source autosave.

Minimum acceptance: failed/invalid UTF-8 reads, raw and escaped-JSON caps, missing/unsafe or alias
paths, duplicate and malformed legacy records, same-second/hash collisions, stale index, dirty
disk conflict, pending recovery, forced second replacement failure, backup contents/readability,
and exact recovery of the committed/unwritten split, retention under unreadable labels, and
no restore-triggered autosave for preserved dirty sources. The new comparison/label filter UI is a
later slice; no new dependency, network, compiler privileges or autosave expansion. Comparison of legacy or
unreadable snapshots must not claim that a source was absent or deleted; the existing comparison
view still needs that treatment. Native cross-platform (especially Windows rename/share modes) and
desktop acceptance remains pending.


### 10.9. History comparison and labels (R2 read-only follow-up)

History retains stable From and To snapshot IDs independently of the All history / Labels
timeline filter. The default compares the latest and previous available snapshots; a single
snapshot is displayed as source, not as an addition from an imaginary empty version. Choose
either side on the timeline, or explicitly sample Current source (including checked unsaved
source buffers). Refresh the sample to see later changes. Comparing does not save, create a
snapshot, checkpoint a draft, restore or alter the editor/caret; ordinary configured autosave
remains independent. Snapshot now still captures saved files only.

Both historical reads and the Current sample use the existing guarded History root, source
inventory and bounded reader. Current comparison refuses unresolved recovery, dirty disk
conflicts, missing/unsafe sources, invalid text or size overflow instead of omitting data.
An unavailable chosen version never becomes an empty source set; a path present in only
one version is marked From only / To only and shown as plain text, since legacy snapshots
do not prove historical completeness. Restore is a separate confirmation for the exact To
snapshot, never Current or an unavailable selection.

Comparison rejects an implausible inventory over 4,000 files or a path over 32 KiB;
  long displayed labels/paths are shortened on Unicode character boundaries while identity
  and source lookup stay exact. An overlong stored label is read-only. History uses a
  dedicated display bound of 2 MiB combined text, 32,000 combined lines and
16 KiB per line, with an explicit limit message instead of partial counts. Very large LCS
middles are identified as approximate, and line-ending-only differences are called out.
Files and timeline lists page at 100 accessible rows, with scrolled keyboard navigation.
No Git timeline, new MCP command/external API, dependency, network, format migration or source write
is added. Tests cover stable non-adjacent selection/filter, stale/unavailable pairs, guarded
Current with and without dirty/recovery conflicts, neutral missing paths, output limits,
AccessKit selection/restore, and returning to the unchanged editor. Native desktop
light/dark, scaling and assistive-technology smoke remains pending.


### 10.10. Dashboard polish (P2)

The library now has a Recent view of previously opened, non-archived/non-trashed projects. It
uses the existing persisted `last_opened_at` timestamp, newest first by default, not directory
modification time or an invented activity log. The date header reads Last opened; All retains the
existing Last modified order. Tags use an order-independent, case-normalized palette of the
suite's soft theme tones (text remains the identifier). The row actions offer Remove tag for each
existing tag (scrollable for long lists) and the active tag heading offers Clear tag filter without
clearing the search. A failed tag-removal save restores the exact previous normalized tag list;
malformed legacy tags or ambiguous record IDs are rejected rather than normalized on rollback.

The existing Locate action and project-path line remain. Duplicate titles use the shortest
distinguishing path suffix, wrap it in narrow rows, and expose the full stored path in the Open,
Select and Actions accessibility names. Narrow tables reserve room for row actions rather than
forcing the old fixed date width; compact rows put the date beneath the path and keep both sort
commands in the heading. Compact rows show the first two color chips and an accessible count of
the remaining tags; all tags stay available in the scrollable row menu. Tests cover last-opened ordering, tag removal and clear,
keyboard/AccessKit selection and opening, filtered multiselection, metadata-only archive, and the
existing missing/locate behavior, long tag menus, and failed tag-removal saves. No project-store schema, source-file action, dependency or
permission changes. Native keyboard, screen reader, DPI and bilingual desktop QA remain pending.

### 10.11. Local reference library (R2-A, read-only acquisition)

Settings → Local reference library, Edit menu and the Bibliography panel open a separate
machine-local library browser. Choose a .bib file to sample that exact file, or choose a folder
to list direct regular .bib filenames (no recursion, no contents read until a file is selected).
The remembered choice is just path and file/folder kind in a bounded guarded
`local-reference-library.json` under the existing machine state directory, never project TOML.
Opening the app or Settings does not open that source; the user explicitly opens the displayed
remembered location or picks a new one. A state-directory or preference-write failure allows a
session-only choice with a warning, without overwriting malformed or externally changed state.
The existing `ui.json` reader/writer is untouched. Returning from the library to Settings retains
the unapplied general preferences.

**Boundary:** use the existing checked directory identity and regular-file read helpers, pinned
for the selected folder and explicitly picked file. Listing a folder pins its directory and names, not every unselected file; clicking a listed name samples the current checked regular file inside that directory. Reject symlink/reparse/FIFO, ancestor or
same-path directory replacement, unsafe/ambiguous names (including Windows ADS/device aliases,
UNC/device paths) and invalid UTF-8. No follow of a selected link into another source. Directory
enumeration is direct under the checked handle (Windows retains ancestor guards), with a 4096
visited-entry/256 bibliography-name limit. Each selected UTF-8 file is at most 2 MiB, 500
entries, 32 KiB per raw entry, 128 fields/entry. The strict local parser accepts standalone
literal braced/quoted/numeric fields, Unicode, nested braces, unknown literal fields and percent
comments, retaining the exact byte span of an entry. It refuses malformed delimiters, duplicate
case-insensitive ASCII keys or fields, macro declarations/bare macros/concatenation, preambles,
unsupported dependent entries and non-record text rather than reconstruct or expand them. This
does not replace the tolerant project bibliography reader. The local preference is capped at
16 KiB (explicit nullable selection; missing field is invalid) and checked byte-for-byte before staged metadata replacement and readback. No automatic
repair of corrupted state or writes to the library.

Select an individual entry to see its raw input text and sample duplicate status against the
current **indexed** project .bib files: exact/ASCII case-insensitive key match, or no match in
those checked files, or unavailable/unverified. The duplicate sample checks project-root identity,
fresh bounded disk and compatible unsaved buffers (128 files, 16 MiB aggregate, 2 MiB/file;
malformed/unsupported source, pending recovery or dirty disk conflict means unknown). It does
not establish absence in an unindexed file or authorize a future import. Entering the dialog
again clears the previous selected duplicate sample.

R2-A has **no Add/Save source action**: it is not the existing RIS/CSL-JSON/DOI/Zotero mutation
path. No library or source write, recovery-state change, compilation, API/network request, new
dependency or permission. R2-B must separately recheck exact source/file/project identity,
selected file sample identity and raw bytes (not just its path), refreshed index and duplicate status, destination (never the library itself or its alias) and recovery/dirty
conflicts; add only to an existing checked .bib buffer with a durable checkpoint and exclusion
from autosave until explicit Save, preserving the external original and never rewriting macros.
Treat raw BibTeX text (including TeX commands) as untrusted literal input; Add must not compile or grant build trust. R2-B is separate from A; see §10.12. Minimum acceptance includes unsafe selected parent/final file,
FIFO, path/root substitution, ADS/device aliases, oversized/invalid/malformed/duplicate entries,
exact UTF-8 raw preview, stale project disk/open buffers, corrupt/concurrently changed preferences,
and actual headless AccessKit preview/Settings return without source/revision/dirty changes.
Native Windows/macOS/Linux picker, screen reader and DPI QA remains open.

### 10.12. Local reference insertion (R2-B, manual-save-only buffer)

After an individual read-only preview the user chooses an **existing indexed project .bib**
destination, sees the checked destination and original entry, and separately confirms Add
entry to buffer. No new-file creation, whole-library import, DOI/Zotero/API request, source
save or compiler invocation is part of Add. A selected folder filename is sampled from its
pinned directory at the click; the exact sampled file identity and complete bounded bytes
are retained. Recheck them, the project identity, editor revision and chosen destination
identity/bytes at confirmation, and again after the recovery checkpoint, before editing.
Append the exact raw entry span unchanged, with newline separators outside that span only.
The 2 MiB/file and 500-entry literal subset limits still apply; no expansion or rewriting
of macros, TeX fields, unknown literal fields, or source library. Refuse same-file aliases
(including hardlinks), missing/stale index and unverified destination.

B's preflight refreshes a clone of the current project's file metadata and requires the
fresh indexed .bib set to equal the active index; if it changed, reopen the project before
retrying. It reads only these .bib contents beneath the pinned project descriptor (128 files,
16 MiB aggregate; includes changed open buffers), checks disk against original text, and
refuses malformed/unsupported inputs, pending recovery, dirty disk conflict, aliased files
or any duplicate keys. Keys are checked exactly and ASCII case-insensitively. The result must
not rely on A's earlier sample or cached bibliography. Add requires actual recovery storage
and only one manual-reference draft at a time.

**Recovery and undo:** the existing private recovery record adds a backward-compatible
`local_reference` flag only for this draft. Verify the previously published recovery snapshot
against the currently known dirty/pending buffers; if stale, wait for recovery or reopen
before retrying. The recovery directory is pinned at session open; the checked writer stages
the complete bounded recovery candidate, flushes, publishes and reads back before the editor
changes. A preflight/checkpoint failure does not change source or editor; if publication or
cleanup is uncertain, keep the possible draft for explicit recovery and report uncertainty,
not a successful Add. Unrelated dirty drafts remain in the checkpoint. The exact live
one-transaction Undo restores prior text/dirty state and durably checkpoints first; later
edits, saves/revision changes or closing the tab invalidate that receipt. Recovery after crash retains the manual-save
flag, not the ephemeral Undo receipt; recheck the indexed destination in the reopened project,
without automatically opening the external library or claiming historical file identity across
restart. Resolve the draft before downgrading to an older build that lacks this guard. If the disk differs from the original, keep a conflict for user inspection; no
overwrite. A recovered draft that exactly matches safely read disk is already saved, not re-added.

**Save boundary:** engine autosave as well as UI autosave excludes this draft; unrelated
ordinary buffers still autosave. Explicit Save/Save All uses a checked project-root,
destination-parent and regular-file identity, exact original disk bytes and a fresh all-.bib
duplicate check, counting the destination's current buffer once (including the inserted entry
and later valid edits). Recheck the selected library identity against the destination while
the live pin exists. Use a guarded per-file staged replacement preserving permissions and
other hardlink names, not a direct path-based overwrite. Report uncertainty and retain the
draft unless source publication is verified. Distinguish a verified source Save from a later
unverified recovery cleanup: keep the verified buffer clean, warn explicitly (also on a partial
Save All), pause automatic checkpoint/autosave/Compile rather than retry uncertain recovery,
and restart to inspect the retained snapshot. Explicitly saved unrelated files stay saved;
quitting after saving or explicitly discarding remaining buffers never overwrites that uncertain state. There is no project-wide atomicity or global compare-
and-swap guarantee; directory-relative staging, retained Windows directory guards and
exchange verification where supported reduce races, and ordinary rename fallback still has
a last-check-to-rename window. Native Windows/macOS share/rename behavior is not yet certified.
Explicit reference Save suppresses auto-build even if Build on Save is enabled; a Compile
request with a live or pending-recovery reference draft (including direct engine/MCP) explains that Save, Undo or discard is required first.
No new project trust. Rename/delete of the pending file, conflict-overwrite/merge and legacy
bibliography mutations, review acceptance and history restore are blocked until resolution.
The checked bibliography projection is retained while this draft is pending, avoiding
automatic unrelated .bib disk reads; usage samples may be stale until explicit Save/Undo.
Discarding a reference tab or all tabs rebuilds the bibliography after those buffers are removed,
including surviving dirty .bib buffers through checked reads. If unavailable, show an explicit
issue and no stale keys, not an unchecked fallback. The checked projection persists for this
project session (reopen to reset it). Ordinary user source editing and autosave outside a
guarded/uncertain draft remain unchanged.

Minimum acceptance: exact Unicode/CRLF raw insertion; no source/library writes at Add; live
duplicate/case/stale index and source/destination alias/substitution, fresh Save collision;
checkpoint failure before publication and uncertain after-publication recovery with no editor
mutation; unrelated autosave and drafts preserved; exact Undo of pre-existing dirty destination;
crash/reopen recovery still manual-only before explicit Save, original external library not
reopened; blocked Compile/auto-build on reference Save; actual AccessKit preview, destination
choice, explicit Add/Undo/Save; no new dependency/manifest/permission. Existing legacy recovery
lock/quarantine and ordinary checkpoint writer are not redesigned; B's flagged read/checkpoint
uses the checked directory boundary. Native picker, keyboard/AT and platform recovery/rename QA
remain open.

### 10.13. Stable local feedback and explicit store upgrade (R2-3B2)

The existing v1 Comments flow remains the default. Only an explicit upgrade on a
clean legacy dialog previews counts/decisions and verifies an exact raw backup
before activating the versioned local store. Cancel/Escape or stale state writes
nothing; no startup migration. Review and the new Versioned local feedback dialog
use stable row/reply IDs (distinct even for duplicate text), exact one-use checked
metadata plans, and guarded explicit re-anchor for historical/detached anchors.
The modal provides local text/proposal/status/reply/delete and retained-version
selection without editing source; B2 was local-only (C2/D3 add portable controls below). Local additions
are checked, or explicitly detached. A single-field Save preserves other unsaved fields against the exact proposed stable row; switches, decisions and Close/Escape require explicit Save or Discard. Failed drafts are copy-only. Legacy export is a new external filename only, never overwrite or enter private app state. The existing
unsaved Review transaction, durable Pending, exact Undo, checkpoint, explicit Save,
metadata-only Reject/reconcile and no-autosave exclusion now support the versioned
marker without changing shared status implicitly. Legacy actions cannot cross an
upgrade/project change; versioned anchors are not automatically relocated.

Acceptance tests include actual headless upgrade/cancel, exact backup, duplicate
stable selection/re-anchor, Accept/Undo/explicit Save and failure paths. Native
Windows/macOS/Linux picker, keyboard/AT, DPI and compact-layout qualification
remain open. Portable exchange import/export preview, conflicts and issuance are
implemented in the separate C/D slices below. No new dependencies, permission, automatic source save or network.

### 10.14. Integrated window title bar (R1, implemented; native QA open)

**Goal:** more editing space without losing safe, familiar window behavior. Linux and
Windows should use integrated app chrome instead of a separate native title bar.
The main Editor row places Minimize, Maximize/Restore and Close **to the right of
Layout**; Dashboard uses the same window controls at the right of its own top row.
Keep the existing menus/project context, pane controls and presenter window behavior.
On macOS retain the native left traffic lights and platform title bar/window
management; no custom duplicated close/minimize/maximize buttons there.

Use the existing egui viewport/eframe window APIs, theme tokens and named accessible
buttons; no dependency or OS permission changes. A non-interactive blank strip is
a safe drag target, with double-click toggling maximize/restore, never intercepting
menu, tab, editor, splitter, button, or text input. Preserve the ordinary native
resize edges/corners and snap/tiling where the platform/window manager supports it.
If those capabilities cannot be provided safely by the available platform APIs or
cannot be identified reliably, retain native decorations rather than shipping a
window that cannot be resized/moved/closed. Custom close must enter the same
existing dirty project/build/recovery Quit lifecycle as the operating system;
Save/Discard/Cancel and build cancellation must never be bypassed.

**Acceptance:** headless control commands, AccessKit names, keyboard activation,
safe drag/double-click/hit regions, compact 900/1024 px and DPI-scaled geometry,
no clipping of Layout or menus, both themes and dashboard/editor transitions;
native QA separately on supported Linux/X11/Wayland, Windows and native macOS
traffic lights, including 125/150% scaling, maximize/restore, monitor movement,
edge/corner resize, OS snap/tiling and dirty close/Cancel. Headless command or
layout tests cannot certify native window-manager integration.

**Implemented and headless evidence:** the root opens with native decoration and
switches only after the existing desktop policy and actual egui viewport facts
support it. Tiling/unsupported or explicitly system-selected chrome stays native;
macOS is not changed. Layout (Editor) / Edit (Dashboard) → Use system title bar
keeps a normal per-user preference through existing UI settings; no new
preferences file, dependency or OS permission. The existing `PHO_TYPESET_TITLEBAR=system`
desktop-policy override is also respected. Caption actions use existing
keyboard/AccessKit-capable theme buttons, and Close invokes the same guarded Quit
lifecycle directly. Compact widths keep Layout/History as named icon buttons;
an oversized project title is elided or becomes its named project icon. Focus
mode keeps the editor top bar. Integrated full-window History places its
Back to editor button on the same caption row as Minimize, Maximize/Restore and
Close, leaving the centre free to drag. From/To comparison labels (and current
sample status) remain below in a separate row; native-decoration History keeps
the original inline Back/From/To arrangement. Gallery keeps its standalone
caption strip and the separate Presenter is unchanged. In normal windows an
eight-point logical gutter reserves all eight resize zones outside content;
paint those exact reserved areas with the active theme frame token rather than
leaving a thick black unpainted rim. No visible extra border or new resize
geometry; maximized and fullscreen windows do not expose resize grips. Primary drag and
double-click only in free top-bar regions send viewport commands; native window
placement/snap behavior is delegated to the OS, not reimplemented (no promise
of Windows 11 maximize-hover snap flyouts).

Six focused headless tests pass on Linux: actual caption AccessKit and keyboard
Enter/Space (including printable Space without source insertion), dirty close /
Cancel and separately approved Discard (source unchanged), 900/1024 logical px
in both themes at 125/150% (including Vietnamese 900/150%), native fallback and
old preference compatibility, actual edge/corner commands, disjoint gutter
geometry, Dashboard blank drag/double-click and menu exclusion, and controls
remaining available in alternate screens. The 2026-12-24 History and gutter
follow-up adds headless checks for the same Back/caption row in EN/VI, both themes
and 900×600 at 100/125/150%, From/To below it, native fallback, blank drag and
double-click, guarded dirty Close/Cancel, Back with stale editor-only flags
but not a queued/visible host modal, and actual emitted
theme-frame paint shapes on the eight reserved zones (absent in
maximized/fullscreen/native windows). Focused Linux evidence: all **11/11 titlebar
tests** (including the five new regressions) and **16/16 History-filtered tests**
(including the extended modal/label Escape and long-label native-layout tests)
passed. The two filters overlap and each identifies exactly 415 UI tests in
the executable (matching plus filtered-out); that count is not a full-suite
pass. Strict UI Clippy (all targets, `-D warnings`) passed. No build or
permission changes. Native compositor decoration/shadow is outside this paint
and remains unverified.
**Still outstanding:** actual native
pop-os Linux/X11/Wayland, Windows, and macOS smoke; real drag, resize, minimize,
maximize/restore, OS snapping and monitor/DPI transitions, native keyboard/
assistive technology and dirty close lifecycle. No native desktop launch or
window-manager verification was performed in this slice.

### 10.15. Portable feedback import preview (R2-3C2)

After explicit local upgrade, a clean Versioned local feedback modal offers
Import feedback. Dirty author fields block it. The selected packet is checked
before showing explicit series linking (v2), or existing/new series plus
copy/association for each new v1 fingerprint. Sample checkboxes default off;
only selected referenced paths receive guarded source sampling. Preview shows
added/updated/replayed/held/protected/removed/associated metadata, incoming
and local versions, dirty/historical/detached/unavailable/not-sampled evidence,
with bounded pagination and nested scrollable detail. Footer Cancel/Confirm
remains separate from large content. Cancel/Escape/project change drops the
one-shot pins; Confirm checks the same store/packet/source and deterministic
plan, reports stale/uncertain rather than auto retry, and changes metadata only.
No source write, automatic save, re-anchor, build, network or permission change.
Legacy v1 workflow remains mode-gated; D3 below adds versioned export separately.
Headless AccessKit exercises actual import with synthetic picker selection,
explicit choices/cancel/confirm, replay/retained variants, protected decision,
dirty source and stale packet/store/sample/project scope. Native picker,
Windows/macOS/Linux filesystem and compact DPI/keyboard/AT QA remain open.

### 10.16. Explicit portable feedback export (R2-3D3)

Clean versioned Manage → existing/new linked series or exact issued receipt
retry → explicit eligible rows and individual retained core/reply versions,
parent checks and optional source sample paths (none preselected) → new external
.json picker → paged exact portable JSON, local-only omitted alternatives and
source version/dirty/detached/historical/unavailable preview → separate Confirm.
Actual pinned Manage snapshot transfers into D2; no unpinned mode probe.
Receipt is verified/reloaded first, exclusive checked new file second; distinct
failure/uncertainty and diagnostic candidate path, never blind retry/overwrite/
delete. Explicit retry reloads same retained receipt and selects an external filename absent at confirmation (not a historical name reservation),
then confirms identical ID/content without sampling source. No source/recovery
mutation, build, network, dependencies or legacy fallback. Dirty author fields
block action; cancellation/project/session switch drops pins. Native picker,
platform rename, keyboard/AT/DPI qualification remains open. Cross-series copy
and explicit lossy versioned-to-v1 export remain separate, not implied by D3.


### 10.17. F07 checked asynchronous PDF load (R2)

**Runtime merged:** [PR52](https://github.com/pho-suite/typeset/pull/52); native and separate analyzer/slow-I/O limitations remain below.

The previous synchronous preview read/hash is replaced, not the shared parser
or raster implementation. The intended current project's last successful
published PDF or configured output path is selected; no arbitrary path picker,
new source scan or fallback to an unrelated artifact. Pin the actual regular
file and project/parent identities before queuing (metadata only, no content
read on the UI thread). Read exact bounded bytes in 64 KiB chunks (existing
256 MiB input ceiling), compute SHA-256 and decode on the single existing renderer.
One latest-only load mailbox, one active decode and one unaccepted candidate
with a bounded command/result channel. Pending requests carry paths/handles,
not whole PDF buffers. New load/cancel/project change/quit invalidates the
generation; check the actual file and session again before accepting pages,
text, provenance or fingerprint. The prior accepted PDF can stay visible on a
same-project load/failure/cancel, explicitly labeled as previous and not current;
an initial missing/failed/cancelled load never pretends to have a PDF.
Cancel and Retry are named controls; the completion is polled even when the
PDF pane is hidden. Normal source edits still invalidate freshness; build-start
fingerprint is consumed only for actual build success. History restore cancels
the pending preview and leaves prior PDF unverified. Export/SyncTeX/preflight
must not read a substituted path or claim a pending replacement is current;
explicit stale export checks the accepted generation and exact file evidence.
Save As reads the checked source bytes before opening the user-selected target,
then uses a regular no-follow destination handle with no initial truncation.
Unix creation mode is limited by the pinned original and live source mode plus
umask; an existing destination's mode is intersected with the source before
writing, never widened. Refuse actual source aliases and recheck the target name;
no source reopening by the destination writer or claim of an absolute
destination CAS. The previous preview remains readable during loading, but
annotation creation is disabled. Accepted replacement clears old selection,
search/caret/drag, page input/jumps, annotation gestures and AccessKit text-run
identities. A stale annotation dialog retains its typed note for copy/cancel
and cannot publish to another generation. Presenter notes/overlay clear on
load/cancel/project/quit/stale freshness; resolve only from accepted current
session-built PDF and actual presented page using the existing freshness checks.
Fetch the notes before showing, never map the previous PDF through newly loaded
SyncTeX.

**Limits:** this is a bounded local read/queue change, not a PDF parser sandbox
or universal memory cap for decoded documents/text/rendered pixels. Filesystem
metadata/open calls are still synchronous, but not full PDF reads or hashes;
native filesystem/remote-volume latency and native AT remain unverified.
Cancel checks between read chunks and after parsing/extracting; cannot interrupt
the existing parser internally or a kernel filesystem read already blocked.
A cancelled result is discarded rather than published; one worker cannot start
unbounded overlapping parsers. Identity + observed metadata + exact digest
are not a global snapshot against noncooperating same-inode writes preserving
metadata. The pin begins at preview selection, not a stronger attestation of
compiler artifact identity if substituted before that pin. Existing source
fingerprint scan cost remains F03. The separate existing
preflight analyzer still cannot interrupt its parser and may leave a cancelled
analysis worker running; bounded analyzer scheduling is a separate follow-up.
Explicit Save As uses a checked bounded source read and existing destination
semantics, not a new atomic/no-clobber export protocol. The opened destination
can still be renamed by a noncooperating process; a name-check failure after
writing is uncertain, not permission to retry automatically. Unix permission
checks have local evidence; Windows/macOS native destination/ACL behavior
remains unverified. An already-open preflight dialog can retain a previous
displayed report until reopened; its new analysis/validation actions still
require the current checked PDF key. Updating that adjacent presentation state
is separate work. No network,
new dependency/permission, project-source/recovery write or automatic build.
Acceptance: synthetic regular/oversized/symlink/FIFO/parent/root/substituted
file and cancellation cases, actual headless AccessKit cancel/retry, old preview
retention, same-byte replacement, project switch/rapid reload and existing
PDF/Review regressions. Native Windows/macOS/Linux load/resize/keyboard/AT and
worst-case parser CPU/RAM qualification remain open.


**Local headless evidence (pop-os, 2026-12-24):** targeted PDF 48 pass /
0 fail (4 ignored), preflight 14/0, Review 192/0 (1 ignored), affected engine/UI
strict Clippy pass. Four added regressions verify private 0600→new exact bytes
and 0644→0600 overwrite/no-source-alias; per-document transient reset; actual
old glyph/AccessKit selection with pending load and stale annotation Save;
actual local pdflatex/SyncTeX A→B where pending A never exposes B's notes and
accepted current B resolves its note. The existing ignored W05 suite explicitly run separately,
3/3 pass using the 464,077-byte four-page repeat of the checked sample.
Fit width/height/page keep page 3 through 1920→900→1920 resize, splitter
794→650 logical points keeps page 3, old-generation texture barrier and
four-to-one-page replacement pass. Four representative generated frames
visually inspected: actual page 3 at narrow/wide/splitter sizes, 1/1 on the
replacement, correct unverified banner and no visible editor/PDF overlap.
W05 first fitted texture 206.71 ms including harness creation/settling;
warm wheel UI-step n=30 median 2.72 ms / p95 3.64 ms, offscreen raster/readback
median 50.32 ms / p95 59.56 ms. The ignored 8,389,307-byte three-blank-page
synthetic whitespace-padded fixture measured checked request 245 µs, read/
hash/decode/accept 26 ms; direct test process /usr/bin/time reported maxRSS
44,780 KiB including fixture, harness and parser (user/system CPU 0.02 s each).
These are single-machine test observations, not native UI latency, worst-case
PDF complexity, a guaranteed memory budget or permission to raise 256 MiB.


### 10.18. F01 fail-closed source fingerprint (R2)

**Scope:** remove the previous cached-list fallback on failed full source scan,
"missing" sentinel for a failed required input, small-text read failure fallback
to size/mtime and zero-valued missing metadata. The build-start sample and
current sample are each all-or-nothing. Keep the existing project scanner
(including its 4,000-file/depth bounds, ignored directories and build artifacts),
checked regular-file paths from that scan, and optional `pho-typeset.toml`
only when actually absent. The main input must be in the fresh scan; an optional
config skipped as a link/non-regular entry cannot be treated as absent. Exact
scanned spelling wins for main, config and configured artifact paths; a case
variant is accepted only when the no-follow lookup through the checked actual
parent denotes the same listed entry. Case folding alone is not identity.
Distinct case-sensitive names (even hardlinks) remain separate; a newly appeared
unscanned config is refused. An additional direct name listing, only for an
identity-matching alternate spelling, is bounded to 4,000 entries; uncertainty
refuses the sample rather than reading through an unscanned spelling. Config
and file labels are encoded unambiguously; unchanged prior policy uses a content
digest only for text/Other ≤2 MiB, size and modified time for larger/binary
files. No new file-content scope or higher cap. Check the pinned current-session
project root/checked parent/actual regular file before read, bound exact byte
count, verify metadata and named identity after sample. Metadata-only inputs
require an actual checked readable file, not a successful substitute default.
The current app may still compile when the capture fails, but that build does
not acquire a verified source fingerprint.

**Four threat questions.** (1) Untrusted: concurrent input names, scan errors
or limits, missing/unreadable/changed file, unsafe output/config path, timestamp
failure. (2) Boundary: only the existing scan's included regular project files,
the checked configured artifact exclusions, optional config; no following
substituted links/FIFO, cached fallback or external source reads. (3) Loss/leak:
a false match would label an unrelated/stale PDF current, allow SyncTeX or
presenter mapping and suppress the old-PDF Export warning. Refuse current
status unless both successful samples match; incomplete evidence gets a
separate named warning, last accepted raster remains visible, stale export
still requires its existing explicit confirmation and checked PDF generation.
No source/recovery mutation, new dependency, permission, automatic build or
network. (4) Focused regression coverage: synthetic actual accepted PDF with
prior valid build sample, add 4,001 empty source entries (scan exceeds existing
cap while cached list unchanged), check inaccessible/config/special-file and
scan-to-read substitution, missing main, existing small/large policy, distinct
case-sensitive config/artifact files and late config/hardlink, plus actual
case-insensitive config/main/artifact spelling only when the test volume
supports it; ensure not-current SyncTeX/explicit stale Export, pending F07 preview still old,
valid fresh comparison recovers prior matching sample. Missing build-start
sample stays unavailable even when both samples fail or a later scan succeeds.

**Local evidence (2026-12-24):** serial, offline, locked workspace library test
filters `pdf` and `preflight` passed 56/56 (4 explicitly ignored PDF QA/timing tests)
and 14/14 respectively, including 6 new engine F01 and 2 new UI F01 tests, the
F07 checked load/AccessKit/actual presenter build-generation regressions and
existing sample PDF checks. The test binaries listed 351 engine, 428 UI and
37 project tests (the filters did not execute the whole lists). Strict
workspace all-target Clippy `-D warnings` passed. The local temporary filesystem
was case-sensitive; nonprivileged mode-000 read denial was observed, and the
distinct case-sensitive file and same-inode hardlink branches ran. The positive
case-insensitive filesystem branches were not exercised locally. Synthetic
fixtures only; sample PDF copied from the existing same-source repo fixture.
These focused results alone did not claim the full gate. Subsequently [PR59](https://github.com/pho-suite/typeset/pull/59) merged after the exact reviewed full gate (927 passed, 0 failed, 12 ignored) and both CI SUCCESS; native acceptance and positive case-insensitive filesystem qualification remain open.

This is existing local freshness evidence, not an all-input compiler
attestation or an atomic filesystem snapshot. Existing scanner exclusions
(symlinks and ignored trees, dynamically referenced outside inputs), metadata-
only large/binary policy, small-text non-cryptographic digest and concurrent
file/scan changes outside observed checks remain limitations. Checked file
and alternate-spelling verification still run on the existing UI-thread freshness
path and can add I/O/latency; no background or performance redesign. F03 measured
the scan alone, not this full fingerprint, so it is not a latency benchmark for
F01. Native case-insensitive Windows/macOS/Linux filesystem qualification and
full fingerprint timing remain open; conditional tests are not native QA.
