# Threat model and security invariants

**Tiếng Việt:** [SECURITY.vi.md](SECURITY.vi.md)

**Updated:** 2026-12-25. PHO Typeset's threat model, invariants to preserve and abuse-case groups
to test. The workflow is in [SECURE-SDLC.en.md](SECURE-SDLC.en.md); report security bugs per
[`SECURITY.md`](../SECURITY.md). Architecture and data flow are in
[ARCHITECTURE.en.md](ARCHITECTURE.en.md).

## 1. Assumptions

- The user runs the app on their own machine; data is local-first, no accounts, no server.
- Projects, opened files, imported files (`.bib`, logs, SyncTeX, comments, templates, CSV, ZIP), AI
  responses and MCP requests from external clients are all **untrusted data**.
- TeX/Typst/biber are external programs: once the user has approved trust and pressed build, they
  can read/write files and Typst may use the network. Approval is not a sandbox.
- Code-writing (AI) agents are untrusted contributors: least privilege, every change goes through
  mechanical gates and human approval.

## 2. Threat surfaces

| Surface | Main threats | Required controls |
|---|---|---|
| File/project (`crates/project`, `engine`, `ui-egui` stores) | path traversal, symlinks, FIFOs, TOCTOU, overwriting outside the project, data loss | one containment helper (canonicalize + reject symlinks), atomic write, size cap, re-check before rename, no blocking reads on the UI thread |
| External processes (`crates/build`, `setup`, `tex`) | argument/command injection, cancel not killing the process tree, tampered downloads | process group + kill whole group, separate argv (no shell), SHA-256/size pinned in the manifest, entry-by-entry tar unpack, atomic install, retex sandbox (Landlock), `-shell-escape` only when trusted + opted in |
| Untrusted input parsers (`log`, `bib`, `synctex`, `tex_lexer`, `zipread`, `comments_store`, `tables`, `completion`) | UTF-8 boundary panics, mixed byte/char offsets, loops, zip slip, duplicate names on case-insensitive FS | offsets with explicit units, return `Result` instead of panicking, size/entry/depth caps, negative tests + fuzzing |
| MCP (`crates/mcp`) | writing files outside the project, stale token, build permission, roots, audit log growth/spoofing | read-only by default, `--allow-write` needs preview + atomically re-checked token, `--allow-build` **and** `--trust-project` for the `build` tool, `confirm=true`, fail-closed roots, audit log escaping + rotation |
| Opt-in AI (`engine/ai.rs`, `ui-egui/ai_flow.rs`) | leaking keys/content, config injection, applying a wrong edit | keys from env or opt-in OS keychain, never stored in project/`ui.json`/logs, curl `-q` + 0600 config, strip env key, send only after preview + Send, A1 never applies, A2 checks numbers/math/citations/labels before Apply |
| Git (`engine/git.rs`, `ui-egui`) | credentials in output, unintended commands | remote redaction, fetch/push/delete remote branch always confirmed, no stored credentials |
| UI/a11y | trapped focus, untranslated strings, lost drafts | AccessKit tests, `ui-check.sh`, i18n check, local recovery drafts, never delete files without confirmation |
| Supply chain | forbidden licences (GPL/LGPL/AGPL), drifting revs, CVEs | craft-libs/egui/winit revs pinned, `deny.toml` + `cargo deny check` in CI, `scripts/third-party-licenses.py`, pin changes are separate PRs |

## 3. Invariants

1. No `unsafe` (`unsafe_code = "forbid"` at workspace and crate level).
2. Never store/log secrets in project files, settings JSON or logs; AI keys come from environment variables or, after explicit opt-in, the OS keychain.
3. Never delete user data by itself: archive/trash are metadata; delete/overwrite needs confirmation;
   every file write is atomic; if a file on disk changed externally, refuse to overwrite
   (`SourceChanged`).
   Read-only external status/dedup never authorizes a write, marks a dirty buffer clean, or
   replaces its original baseline. No dirty-conflict warning is not proof that disk is
   readable or safe to overwrite; existing checked Save/recovery/merge guards remain mandatory.
4. Every path from untrusted data must stay inside the project root after canonicalization, and a
   symlink is never treated as a project file.
5. Network only when the user asks and has seen the request (DOI, Zotero, AI, Git, compiler
   downloads).
6. Every child process runs in its own process group; Cancel/timeout kills the whole group.
7. Every input is bounded (file ≤ 8 MiB, search/response/AI/import/audit log have caps).
8. No GPL/LGPL/AGPL in code read/linked (dual-licensed with an MIT/Apache branch is allowed).
9. Never bundle/link TeX Live, MiKTeX, MacTeX or Typst; TexLab is not used.
10. UI behaviour changes must pass the `scripts/ui-check.sh` ratchet and have i18n strings.

## 4. Abuse cases by surface (negative tests required when touching them)

- **Project/IO**: names with `..`/absolute paths; symlinks pointing outside; a file replaced by a
  symlink or FIFO after the scan; a file growing between metadata read and open; `pho-typeset.toml`
  is a symlink; main deleted/renamed; ZIP with `../` entries, names differing only in case, Windows
  device names.
- **Dirty external-change warning (R2, 2026-12-25)**: distinguish a memory-only edit
  from an actual readable disk conflict without changing Save or the public meaning of
  `file.external_status.changed`. No extra file read, command, dependency or permission.
  Four-question threat check:
  1. **Input:** current source, saved original, current dirty buffer, checked disk sample,
     and the typed JSON status/notification identity are untrusted inputs. A normal local
     edit must not generate or consume a real external-conflict notification.
  2. **Boundary:** use the existing single bounded readable sample (file check, exact
     canonical path match, 8 MiB limit, UTF-8) and derive `dirty_conflict` only if dirty
     and that same sample differs from both original and buffer. Preserve existing
     `changed`, `deleted` and `unreadable`; nonregular/missing paths retain the
     existing deleted classification; a regular path with canonical mismatch, read/UTF-8
     failure or oversize stays unreadable. Only a complete typed readable dirty/changed
     row with explicit false conflict suppresses the old warning; malformed or missing
     flags fall back conservatively. Existing canonical check-to-read race limits,
     polling cadence and clean-tab checked reload remain unchanged.
  3. **Data:** dirty status processing only changes notification/dedup state, never
     source/original/revision/dirty status; baseline/converged text clears dedup without
     a Save. Later divergence warns once, dirty deletion remains first independent,
     and failed/absent status does not clear outstanding dedup. No new Save/merge/recovery
     authorization. Checked explicit save, stale conflict resolution and recovery
     semantics remain unchanged.
  4. **Tests:** regression-first red and actual synthetic engine/UI poll green cover
     original vs dirty vs divergent/converged disk, real toast paint and synthetic AT
     announcement, warning dedup and unavailable status, clean hidden reload,
     deleted/invalid/oversized files, directory/FIFO (Linux)/dangling and outside-target
     symlinks (Unix), stale Save, recovered and merged base. Verify exact buffer,
     dirty flag, revision, stored baseline and disk/sentinel bytes as applicable.
     Existing safety and Search R0/R1 regressions remain; the unchanged-disk dirty Search
     fixture now has no false warning. Full local integrated gate, independent review,
     maintainer approval and native platform qualification remain separate. See
     [R2 external-warning evidence](R2-EXTERNAL-WARNING.en.md).
- **Build/cancel**: cancel/timeout while a child process (latexmk → pdflatex, tlmgr → perl) is
  running; a path with no `/bin/kill`; publish failing while the PDF is open; SyncTeX/PDF version
  mismatch.
- **Setup**: destination folder created by someone else during download; wrong checksum/size;
  archive with escaping entries; failure while replacing an old install; cancel during
  download/unpack; decoy file with a marker-like name.
- **MCP**: missing root/updated roots; `--allow-build` without `--trust-project`; `confirm=false`;
  stale token after the file changed; file > 1 MiB or growing during write; tool name with a
  newline; audit log over 1 MiB; huge response id.
- **AI**: missing key; `http` base URL other than localhost; control char/newline in URL; cancel
  mid-request; selection changing between preview and apply; A2 changing numbers/math (`align*`,
  `equation*`, `\vref`, `\nameref`) and citations/labels.
- **Parsers**: multi-byte UTF-8 before/after e.g. completion or citation; malformed table `\\[`, a
  missing `\n`; log with `Warning:` inside a source line, biber `WARN -`; `.bib` with missing `}`,
  `@string`, `@booklet`; SyncTeX missing records or records after Content; comment import with a
  `file` outside the project.
- **Unicode completion (R2, 2026-12-24)**: the current source text, UI/JSON cursor and
  selected suggestion are untrusted for a buffer edit. The cursor and returned caret count
  Unicode scalar values, while both local command and reference/path parsers return exact
  UTF-8 byte ranges. Before mutation, verify the selected local candidate, checked cursor
  byte offset, UTF-8 slice and exact prefix; reject out-of-range or stale candidates and a
  cursor inside a reference key/path or command rather than splice an unrelated suffix.
  TeX single-file arguments retain embedded spaces/commas and require a closing brace or
  end of buffer at the cursor; multi-file `\bibliography` also permits a comma between
  paths, while reference-key comma/whitespace separators remain unchanged. Command and
  Typst `@` completion conservatively reject an adjacent non-ASCII non-whitespace suffix
  (including combining marks) without broadening their token grammar. Failure does
  not change the buffer, original, dirty flag or revision; successful completion changes
  only that prefix in the active buffer (existing ordinary Save/autosave and UI Undo policy,
  no new write, permission, provider or network route). Regression-first engine JSON tests
  reproduce the former invalid-boundary panic and Unicode mid-token acceptance, then
  exercise TeX citations/labels/paths and Typst references/include with accented text,
  non-ASCII whitespace, Unicode filenames with embedded spaces/commas, and existing
  decomposed bibliography keys or commands with an ambiguous adjacent letter/mark.
  Headless AccessKit selection and one-step
  Undo cover both existing Code editor backends; native IME/AT remain unverified.
- **Review**: an imported comment's path and char range are untrusted data. Exercise absolute and
  traversal names, names absent from the exact current project index, symlink or FIFO replacement
  of an indexed file, swapped parent directories, invalid UTF-8/char ranges, empty/stale/overlapping
  quotes, duplicates, and changing the file between inspection and navigation. Reading and opening
  use non-following directory-relative traversal starting at the filesystem root, reject reparse
  points and retain ancestor directory handles on Windows, verify the file/root handle against its
  current project path before and after bounded reading, prefer a checked open buffer, and re-check
  content before activating a tab. Stale uniquely moved quotes can navigate; legacy Apply requires
  an exact, unique quote plus a fresh, uniquely identified stored record. The read-only reader
  does not send or write source. State-file reads use a fixed local state path or the explicit
  file-picker selection, resolve the authorized parent once and securely traverse that canonical
  parent, reject final links/FIFOs, and re-check the parent and handle before/after bounded reading.
  Test state-file symlinks/FIFOs, invalid/oversized source and deletion of the last comment.
  Local Accept pins the opened root identity across the session, publishes a checked Pending
  marker before one unsaved editor transaction, retains the original proposal, and excludes its
  buffer from autosave until explicit Save. Undo requires the exact live receipt; recovery or
  metadata failures preserve the proposal and report uncertainty rather than infer a decision;
  any remaining Pending marker blocks replay. Reject and confirmed manual
  reconciliation change metadata only. Test malformed decision records, same-path root
  replacement, stale receipts, checked-save and checkpoint failures, and unrelated symlink/FIFO
  substitution; Review Accept/Undo must not reload unrelated source. The separate stores and
  Unix path checks are not an atomic cross-process transaction; native Windows QA remains open.
- **Git**: URL with `@` in the password; switching branch while files are modified/deleted.
- **History**: reject an incomplete capture (failed/invalid UTF-8 source read, stale index, aliases,
  raw or encoded size over 64 MiB); validate every stored relative source path and reject
  duplicates and missing targets. Exercise parent/final symlink or FIFO replacement, fingerprint
  collisions, timestamp collisions, externally changed dirty buffers, pending recovery, and
  target changes before replacement. Restore requires an exact readable new backup including
  checked unsaved buffer text, stages all existing targets before overwriting, and rechecks each
  target's bytes, identity and permissions. The original project-root identity is pinned across
  the session so replacement with a different real directory cannot pass preflight. A partial failure reports the known committed prefix and any
  uncertain path; only known committed buffers become clean. Directory-relative staging on Unix,
  retained no-reparse directory handles on Windows, and a post-exchange check where supported
  reduce the write race; without exchange (including Windows) a concurrent final-name or content
  change between the last check and rename remains possible. Post-replacement verification reports
  uncertainty, not a guarantee against concurrent writers. Do not claim a project-wide atomic
  restore. Invalid or changed label metadata must not authorize pruning or overwriting other labels.
  Read-only comparison of selected History IDs or a Current sample uses the same guarded
  root and complete bounded source reader, including checked unsaved source buffers.
  An unavailable side or unchecked draft is an error, not an empty snapshot; absent paths
  in legacy snapshots are not evidence of addition/deletion. Compare does not write source
  or history/recovery state or trigger restore: restore the exact selected snapshot only
  after its separate confirmation. Negative tests include same-path root replacement,
  symlink/FIFO, recovery and dirty conflict, unavailable snapshot, and display-size bounds.
- **Local reference library (R2-A)**: treat picker result, remembered metadata, direct filenames,
  .bib text, citation keys and project index as untrusted. Source is a deliberate local file or
  folder selection, not authority supplied by a bibliography field or project TOML; a saved path
  is displayed but not opened until an explicit action. List bounded direct regular .bib names
  only, read only the chosen file using checked no-follow handles. Pin the chosen directory and directly picked file identity; a click on a listed filename samples the current checked regular file inside the pinned directory. Reject
  symlink/reparse/FIFO, replaced real root/file, unsafe names/ADS/device/UNC and invalid UTF-8,
  malformed/oversize/ambiguous entries or unsupported macros. The raw entry is sampled
  without rewriting or expansion. Sample duplicate status only over checked indexed .bib disk
  sources and compatible buffers; pending recovery, unavailable source, stale disk or unsupported
  syntax cannot establish absence. No source or library writes, no auto-import/save/compile or
  network. Store only a bounded local choice in the checked private machine state directory,
  compare exact prior bytes and use the guarded staged publication/readback; invalid/changed
  state cannot authorize replacement. Same check-to-rename limitation on platforms without
  exchange as History above; report uncertain metadata save, never auto-retry. No changes to
  generic ui.json I/O. Separate R2-B approval/implementation must prove a fresh guarded,
  recoverable buffer-only import and explicit Save; no such action exists here.
- **Feedback exchange codec (R2-1)**: strict bounded byte-level v2/legacy JSON only;
  require object shapes, explicit nullable v2 fields, exact portable paths, unique IDs,
  referenced manifests and bounded acyclic reply graphs. Recompute canonical SHA-256
  fingerprints using the separately approved locked primitive; IDs use approved OS
  randomness, neither authenticates a sender. Strip imported legacy decision metadata;
  source samples need exact version and unique scalar quote, never automatic relocation.
  Synthetic tests cover the design vector, format/order changes, duplicate/unknown/missing
  fields and positional arrays, malformed paths, graph/revision/digest/limit failures,
  legacy parent/status/reply identity, Unicode and overlapping quotes. No file or project
  access, merge, store upgrade, source edit, user-facing API or UI action in this slice;
  the later guarded store/planner and preview/confirmation remain separate R2 work.
- **Local reference buffer insertion (R2-B)**: only a confirmed exact previously sampled entry
  and an existing indexed .bib target, fresh metadata set/checked disk and unsaved buffer
  sample, reject duplicate ASCII-case-insensitive keys, same-file library/destination alias,
  substituted root/parent/file, malformed/overlimit input or pending/dirty recovery conflict.
  No automatic source write/build or network. Publish the full bounded private recovery draft
  with a manual-reference flag before altering the editor (including exact prior other drafts
  and checked state directory/expected bytes); on uncertainty no editor mutation and possible
  draft preserved for explicit recovery. Engine/UI autosave must skip that draft, including
  after reopening; unrelated ordinary autosaves continue. Undo is available only with an exact
  live unchanged receipt and verified rollback checkpoint, never a reconstructed receipt.
  Explicit Save counts each current .bib buffer once, checks the root, target parent/file pin,
  original bytes and library sample identity, and replaces only that regular existing file
  through a checked staged publication. Verified source publication and later uncertain recovery
  cleanup are distinct; preserve clean source and user warning, pause automatic retries/build
  and retain recovery for restart. On discard, rebuild a checked projection after buffer removal
  or fail closed with an issue and no stale keys/unchecked live fallback. A recovered draft has no surviving external-library
  file handle: do not reopen it automatically, recheck the current project/destination and
  original bytes, keep external hardlink names unchanged through atomic per-file replacement.
  No cross-restart identity claim, project-wide atomicity or absolute protection against a
  noncooperating writer. Block implicit build/save (including Build on Save for the reference),
  pending-file rename/delete, conflict overwrite and unsafe interleavings until explicit
  resolution. Tests should force recovery substitution/uncertain post-publication failure,
  crash recovery and exact dirty Undo, stale/aliased destination/source/index and duplicate
  Save, related and unrelated autosave, and real headless confirmation. Existing ordinary
  recovery lock/quarantine/legacy writer behavior is outside this targeted read/checkpoint
  hardening; native recovery/rename acceptance remains pending.
- **Feedback private envelope/planner (R2-2)**: strict raw local v1 is distinct from
  the portable decoder; preserve duplicate local rows, exact decisions/parent order
  and legacy bytes in a verified no-clobber backup before an explicit upgrade. Store
  load is read-only. Require actual project/private-directory identity, current named
  recovery lock matching the held lock, exact prior state bytes/file identity/permissions;
  retain the live file descriptor through final pinned read (no Unix inode reuse; release
  extra Windows destination pin only before final checked replacement). Staged bounded
  replacement and checked readback, no global/non-exchange CAS.
  Uncertain publication consumes its plan, attempts checked reload of the same pinned
  location, reports observations without claiming durability or retrying. Preserve
  all conflicts/history/receipt references and local Pending/Accepted/Rejected records;
  compare known fields plus exact path/hash/length manifest tuple, refuse conflicting
  identity and capacity without partial merge/eviction. New reply variants cannot
  orphan/reparent or overflow the active depth; tombstones prevent replay resurrection.
  Tests cover duplicate local migration, manifest-length reuse, canonical replay,
  protected/conflicting variants, same-byte real file/root/lock substitution, symlink/FIFO,
  backup collision/readback and post-publication uncertainty. No source/recovery writes,
  runtime migration/import action, legacy caller changes, API endpoint or network;
  actual UI, outbound issuance and guarded live source proof are deferred to R2-3.
- **Feedback local actions (R2-3A)**: inert pure plans require stable local IDs and
  full expected current row plus checked whole-store publication. Explicit sample
  validates exact bounded UTF-8 digest/range/unique quote, not read/edit authority.
  Detached/mismatch must be explicitly re-anchored; ordinary actions cannot mutate
  protected decisions. Enrolled edit uses direct-base revision; preserve immutable
  reply parent/order, displaced unissued compositions, local-only leaf tombstones
  and limits without pruning. Named local marker transitions leave shared status,
  core/replies and proposal intact; local reopen is not source Undo. Future
  controller must verify actual guarded source, exact live receipt, rollback/Save
  checkpoint and explicit reconcile before publishing those transitions. Tests
  cover stale same-text revision, duplicate stable IDs, retained displaced branches,
  reply identity/tombstones, detached/ambiguous source and frozen local decisions.
  No runtime activation, source/recovery I/O, new dependency, API or network.
- **Feedback local checked adapter (R2-3B1)**: inert exact snapshot-owned
  presentation/one-shot upgrade and local-action previews; cancel does not
  write, confirm revalidates the same pinned file even for identical bytes,
  and upgrade backs up raw local records via the checked existing publisher.
  Stable row/reply/parent ID and full expected row/state, no generic list save.
  Explicit selected anchor source only, bounded indexed saved read, compare
  live original and clean text with saved disk, reject pending recovery/unsafe
  source, recheck exact sample and dirty/baseline at confirm. At most 8 MiB each,
  64 MiB aggregate sampled work, no broad file scan. Pending preview publishes
  only the no-reapply marker and blocks unresolved flagged References recovery
  or unverified post-Save recovery cleanup, even on unrelated files; other
  named decision publication depends on the
  future independently verified live controller. No source/recovery I/O writes,
  runtime migration/v2 UI/new command/network/dependency. Separately tighten the
  existing v1 Review Accept guard to the same full pending References predicate;
  headless real legacy Accept activation blocks both non-live states before marking
  Pending and preserves proposal, source and recovery. B2 must discard previews
  on project/session changes and atomically switch all legacy callers before
  enabling upgrade (including receipt/checkpoint/Undo/explicit Save).
- **Feedback pure outbound issuance (R2-3D1)**: bounded explicit series/row/core/reply
  selection against exact prior local state; preserve every omitted version/composition,
  legacy alias and tombstone, no automatic enrollment/copy or protected local decision
  change. Only explicit unprotected local enrollment assigns fresh noncolliding wire
  IDs and retains local provenance and exact detached/historical source tuple. A
  supplied sample must match the chosen tuple, not create or authorize source access.
  Canonical packet contains only selected portable fields, never private root/local IDs,
  decision, recovery or omission/unsaved preview flags. Stage exact issued receipt in
  the same envelope; reject ID/payload conflict/capacity, exact verified receipt retry
  reconstructs identical bytes even after local removal without resurrecting anything.
  Nine synthetic tests; no runtime caller, source/recovery read/write, destination I/O,
  dependency or network. D2 must freshly confirm pinned state/evidence, verify metadata
  publication/reload before explicit no-clobber export; no automatic uncertain retry.
- **Feedback checked import preview (R2-3C1)**: inert one-shot engine preview;
  only an explicit picked local packet, checked directory/regular-file lifetime
  pins, bounded strict decode before source sampling. Exact series/link/legacy
  record choices. Only an explicit subset of packet-referenced indexed source
  paths can be sampled, matching B1 live/disk/recovery checks with retained
  parent/file pins, and charged bounded literal/proof work. Unavailable and
  detached metadata never grants source authority. Confirm repeats exact packet,
  store/root, source identity/evidence and deterministic plan with the same IDs;
  stale aborts, replay is a checked no-op, uncertain publication is not retried.
  Metadata publisher only, no runtime caller/source/recovery write or network.
- **Feedback checked export preview/publication (R2-3D2)**: inert explicit
  versioned-store selection and external new .json name, pinned checked existing
  parent, reject project/private state tree and any existing entry without
  opening it. Exact D1 selection first, optional explicit referenced C1 bounded
  sample, no invented tuple; retry exact issued receipt with no source reads.
  Recheck actual state/parent/absence/source evidence and deterministic plan.
  Publish verified issued metadata and reload same location/exact receipt
  before any external stage; no external publication on uncertain metadata.
  Exclusive no-replace rename, no link/unlink fallback, bounded same-file-pinned
  byte readback. External stage cleanup disabled from creation; report candidate
  name without asserting current ownership. Separate verified receipt/file
  outcomes, no overwrite/deletion of uncertain names or blind retry; uncertainty
  never implies absence. Source-name check-to-rename can still race even on Unix;
  actual-pin readback reports mismatches. No global/cross-process CAS, runtime
  caller, source/recovery write, network or dependency; History staging unchanged.


- **Feedback local runtime (R2-3B2)**: raw v1 defaults until explicit clean-dialog
  upgrade preview and one-shot confirmation with checked raw backup. Versioned
  object never falls back to legacy whole-list writes or v1 exchange; all legacy
  modal/suggestion results carry project/mode epoch. Versioned modal, sidebar
  and typed actions retain actual pinned views or previews, stable row/reply IDs,
  reject stale state, discard handles on clean Cancel/Escape/project change.
  Dirty fields block switch/action/release/close unless explicitly saved or
  discarded; a single-field Save keeps other drafts only against the exact
  proposed stable row, otherwise copy-only. Failed or stale authored input
  (including legacy/AI) remains read-only. Legacy export only publishes a new
  external filename via checked existing canonical directory, private app and
  configured recovery root/ancestor identity refusal (including aliases), no mkdir and
  D2 external exclusive no-replace rename with actual pinned bounded readback; no
  link/unlink or cleanup of uncertain names; no global directory/stage-move CAS. Selected exact checked anchor
  only, guarded disk/original/live source proof again after Pending, explicit
  re-anchor/adoption, no auto-relocation or new source writer. Both local marker
  modes use the existing exact live receipt/recovery checkpoint/autosave
  exclusion/explicit Save/Undo and named protected metadata steps; no inferred
  saved source, both block pending References. Separate confirmed reconcile
  exact snapshot; no unsafe export fallback or source mutation by metadata
  action. Headless actual upgrade/backup, stale state, duplicate selection,
  source acceptance/rollback/Save and uncertainty regressions. No v2 exchange,
  network, dependency or permission until separately reviewed C/D.
- **Feedback portable import runtime (R2-3C2)**: clean upgraded Manage only,
  explicit picked strict packet; transfer its existing exact pinned store snapshot
  into C1 instead of independently reopening it. In-memory scope checks never
  read mode from a substituted state path; the typed pinned snapshot is the mode
  authority. Nonclone selection/preview pins
  in a generation slot dropped on Cancel/Escape/project change. Explicit series
  linking, legacy copy/association per new digest and optional referenced source
  subset (default none). Display proposed metadata, retained conflicts, protected
  local decisions, source match/historical/dirty/unavailable/not-sampled status;
  bounded paginated lists and scrollable details do not alter identities. Confirm
  one-use exact C1 recheck; stale/uncertain fail visibly, no retry or legacy fallback.
  Replay idempotent, no source/recovery-checkpoint/packet mutation or source autosave, re-anchor,
  compile, network, dependency or new permission.
  Synthetic actual AccessKit and C1 checked adapter regression evidence; native
  picker/platform/AT qualification remains open.
- **Feedback outbound export runtime (R2-3D3)**: clean versioned Manage only;
  actual pinned nonclone view transfers through explicit new path picker, no
  unpinned mode probe. In-memory generation/project/epoch/revision/live
  acceptance guard, explicit new/existing series, row/core/reply/parent choice,
  no implicit enrollment/copy/union/flatten or selected source by default.
  Preview paged exact portable bytes and retained omissions, dirty/historical/
  detached/unavailable sample status; no private decisions or recovery/source
  files exported. Confirm once via D2 verified receipt-before-file and actual
  no-replace checked readback; distinguish unverified metadata, verified receipt
  with not-published/unverified file and diagnostic stage name. No cleanup of
  unknown names; explicit fresh checked exact receipt retry to an explicitly chosen currently absent external name,
  same ID/content, no source reads on retry. Cancel/Escape/project change drops
  pins. No source/recovery write, compile, network, dependency, privilege or
  legacy fallback; D2 name race/native qualification still open.
- **Project library lock lifecycle (R2)**: a nonblocking lock at the existing
  private `projects.lock` path is owned only after successful acquisition.
  Explicit best-effort unlock of that exact descriptor at store lifetime end
  (including registry load failure) precedes normal descriptor close. A live
  duplicate/fork-inherited descriptor can otherwise retain a Unix flock after
  the owning store closes. Contention, a replaced lock name and registry
  read/save failure are untrusted conditions: failed acquisition does not
  unlock; a store drop never reopens, removes or unlocks a different named
  file, never saves metadata implicitly, and never touches project sources.
  If unlock fails, normal close remains the fallback; a later WouldBlock is
  still an error, not permission to bypass the lock. Existing directory,
  registry size and atomic-save policy are unchanged. This is a lifecycle fix,
  not a claim of name-substitution protection against a noncooperating writer.
  Unix synthetic regression reproduced actual store reopen WouldBlock with
  a live duplicated descriptor before the fix; after fix verifies exclusive
  live ownership, prior descriptor closure cannot unlock a newer owner, and
  a renamed/replaced lock name remains held by its separate owner. Corrupt
  load and failed save preserve bytes and do not prematurely drop another
  owner's exclusion. The existing UI registry reopen regression checks the
  saved selected main and no persisted build trust. This mechanism is relevant
  to intermittent lock contention in parallel tests, not proof of the exact
  prior failure cause; native platform lock qualification remains open.
- **Project library Trash of open projects (R2 F04 follow-up)**: the active session
  and every inactive open tab share the existing F05 root guard for single and bulk
  Trash. Only the existing applicable visible selected records are targeted; stale
  IDs or any blocked/uncertain root reject that whole Trash request before setting
  any metadata flag. Restore/Archive and F05 removal remain independent.
  Four-question threat check:
  1. **Input:** registry row IDs and roots, visible filter/selection, active and
     inactive open roots; names/aliases may change between the UI frame and action.
  2. **Boundary:** exact root match first; canonicalize only affected record roots
     and open root names. Reject an open-root alias, changed spelling or uncertain
     path, including a vanished open root. A missing closed record is still eligible
     with no open-root ambiguity. No source traversal, network or privilege change;
     same conservative canonical rule as F05, not proof against noncooperating
     identity/name races.
  3. **Data:** refuse before flag mutation and registry save if any relevant root
     cannot be verified; no silent close, Save or Build, and no source, file/folder
     or recovery deletion. Existing metadata-only Trash and its registry save/error
     semantics after successful guard are unchanged.
  4. **Tests:** direct whole-request guard and actual AccessKit row/bulk actions
     check active/inactive tab, mixed eligible selection, Unix alias substitution
     and unavailable open root after menu render; compare exact registry bytes
     and source/recovery fixtures, verify closed-record Trash and open-record
     Archive/Restore succeed. Focused local `dashboard` workspace filter passed
     27/27 serial tests (including F05 regressions); strict workspace all-target
     Clippy passed. Full approved gate and independent review remain required;
     native three-OS path/picker/AT qualification remains open.
- **Project library Remove (R2 F05)**: titles, IDs, roots, current visible
  filters, selection, open tabs and registry failure are untrusted for removal.
  Explicit count and paged exact title/root/ID preview for single or bulk
  metadata removal. Reject duplicate/ambiguous identities, invalid or changed
  full records, stale filters/selection, and any selected active/open root
  (including checked root aliases; uncertain open roots fail closed).
  Missing records remain eligible with no open-root ambiguity. Archive/Trash
  are metadata states, not permission to delete a file; all visible records
  use the same removal policy. Validate the whole request first under the
  acquired ProjectStore lock, build a bounded readable candidate preserving
  order and unrelated records, write it once with the existing private
  atomic registry replacement. A pre-rename failure leaves the in-memory
  records/visible selection unchanged; a failed exclusive temp create cannot
  authorize cleanup of that name. Successful rename adopts the candidate;
  attempted directory open/sync failure reports durability uncertainty, not
  an unchanged disk or permission to retry the old plan. Local cooperating
  lock/rename semantics, not a hostile name-substitution CAS or new path
  readback claim. No project files, folders, recovery drafts or source
  mutation; no dependency, permission or network. Synthetic engine tests
  check duplicate/stale/cap/prepublication and both postrename open/sync
  faults. Actual AccessKit exercises cancel/confirm, visible mixed/hidden
  rows, active/inactive open tabs, stale preview, error preserving/adjusting
  selection and localized compact footer. Native platform rename/sync and
  keyboard/AT qualification remain open.
- **F07 PDF loading (R2)**: only the current project's intended published PDF,
  with actual regular-file/parent and pinned-session-root identity before content
  read. Refuse symlink/reparse, FIFO/directory, oversized (>256 MiB) or replaced
  named file; bounded chunked reads and SHA-256 on the existing renderer,
  latest-only load mailbox and bounded command/results. Same-byte new inode is
  stale. Only the checked generation/current session accepts pages/provenance;
  cancel/reload/quit/project switches discard stale results, never spawn
  additional loaders. Prior rendered PDF is labeled previous, freshness not
  asserted; preflight/explicit stale export only use checked displayed-file
  evidence. Save As checks exact source bytes before opening the selected
  no-follow regular target without truncating, refuses an actual source alias,
  restricts Unix creation by pinned original ∩ live mode and umask, and
  tightens existing target mode by intersection before writing. Recheck actual
  target/name; no absolute destination CAS or native ACL claim. Old selection,
  drag/search/annotation draft and AT node identity cannot cross acceptance;
  annotation Save rejects the stale request generation. Presenter notes/overlay
  require accepted current session-built provenance, not a pending old preview
  mapped through new SyncTeX. No automatic source/recovery mutation, new permission, dependency,
  network or build. Remaining trust boundary: noncooperating same-inode writes
  can race metadata checks; artifact substitution before preview pin remains
  outside the pin's proof. An already-open preflight report can still display
  previous evidence until reopened (new actions check the current key).
  Parser internals/kernel-blocked reads are not
  interruptible or sandboxed by this change, input cap is not a decoded memory
  cap. Native Windows/macOS/Linux guard/picker/AT QA remains open.
- **Table row deletion (R2, narrow source-preservation fix)**: the selected cell's
  byte offset is resolved again by the engine against the current buffer. Record
  raw row spans from the existing lexer and restrict the line/terminator to
  that table's body; accept only an unambiguous same-line optional row-spacing
  bracket, and consume only its row, optional horizontal space and at most one
  LF/CRLF (or stop at the body's end). No search for a newline or option close
  across the closing environment. For spacing, find the first of `]`, CR or LF
  and validate only that immediate option, not the remaining physical line per
  row (packed-row quadratic rescan avoided). Before either row mutation, use the
  existing column-spec helper only to locate a candidate range before body_start;
  raw counting alone is insufficient. Refuse comment/escaped-brace ambiguity
  before the candidate close, including earlier width/position arguments; lex the
  bounded header and require its candidate depth-zero opening and its first actual
  depth-one closing brace to be the exact pair. Only horizontal space or a genuine
  trailing header-line comment may follow that pair before the newline.
  Fail closed for partial/multiline or inline-data headers, shared row lines,
  ambiguous inline trailing text, standalone rule/comment mixed into a raw row,
  unclosed/malformed spacing, and the only remaining data row. Rules outside the selected
  row, environment delimiters and all following source are preserved. This also
  bounds the shared row insertion helper, without adding a new action.
  Threat-check: (1) untrusted current TeX bytes, row markers/spacing and selected
  cell offsets; (2) checked UTF-8 slice within the current parsed body, no access
  to files outside the buffer or separate disk write; (3) prevent loss of the
  closing delimiter, adjacent rows/rules/remarks and subsequent source, or panic
  on a body-crossing option; a successful edit is one existing undo transaction,
  not an implicit source save/build; (4) module regressions check Unicode,
  LF/CRLF/EOF, closer-adjacent last rows, optional spacing and negative malformed/
  inline cases, and Session command regressions check exact buffer/disk, undo,
  and unchanged revision on rejection. Additional regressions cover 512 packed
  options, multiline/header-inline data and commented/escaped fake closing-brace
  refusal (with Session buffer/disk/revision regressions), and a valid trailing
  header comment. This is not a general TeX parser proof
  or a new identity token binding a previously displayed dialog cell to a later
  buffer; unsupported or ambiguous source remains available in Code mode.
- **F01 source evidence (R2):** fresh complete input scan required; reject
  ScanLimit/IO errors, missing main, skipped-but-present optional config, invalid
  artifact scope, required file unreadable/changed or timestamp failure. Use
  pinned session root and checked parent/regular file, no symlink/FIFO bytes.
  Exact scan spelling first; alternate case spelling for main/config/artifacts
  requires actual no-follow identity plus bounded direct name proof, not case
  folding or a distinct unscanned hardlink. No new content scope.
  Existing ≤2 MiB text/Other digest and larger/binary metadata policy retained
  without downgrading a failed read. Only two successful matching samples
  authorize current freshness; incomplete evidence gets separate warning,
  last accepted PDF stays visible and stale export still needs confirmation.
  No current SyncTeX/presenter mapping on failed evidence. Tests target a real
  cap exceed after successful capture, scan-to-read substitution/read denial,
  true config absence, matching scan recovery and pending preview. Local
  focused PDF 56/56 (4 ignored) and preflight 14/14 passed, including actual
  case-sensitive late-config/hardlink separation and read denial; strict
  workspace all-target Clippy passed. Subsequently [PR59](https://github.com/pho-suite/typeset/pull/59)
  merged (exact reviewed full gate 927 passed/0 failed/12 ignored, both CI SUCCESS).
  Positive case-insensitive filesystem branch remains unverified. Existing ignored/dynamic
  input policy and metadata-only/scan race limitations remain;
  checked sampling remains on the UI-thread path, not covered by F03's scan-only
  timings. Native case-insensitive filesystem qualification remains open.
  No broad path reads, source/recovery write, dependency, permission or network.
- **A2 protected math environments (R2 follow-up)**: the approved scoped fix for
  selected-text rewriting recognizes the established literal math environment
  names and exact single-star variants, keeping complete source spans and their
  sequence. The same analyzer runs before request preview, returned proposal Check
  and explicit Apply; no provider/request-consent/config/secret or automatic edit,
  save, build, network or dependency change. Four-question threat check:
  1. **Input:** selected source, malformed/partial environment markers, comments,
     escaped markers, nested environment boundaries, literal verbatim wrappers and
     model-proposed replacement are untrusted, including attempts to remove, reorder,
     alter formulae, hide their markers in other tokens or make them inert.
  2. **Boundary:** use bounded selected passage only; literal matching supported
     begin/end (one optional trailing star), balanced inner tags and concrete
     order, reject malformed, mismatched, orphaned or ambiguous markers rather
     than treating them as prose. The independent marker scan rejects supported
     spans swallowed by inline/citation tokens, including comment dollar delimiters;
     mixed supported math and active literal `\verb`/`\verb*` or known verbatim-like
     begin/end tags in the selection are conservatively refused even if apparently
     separate. No guessing package-specific verbatim boundaries. Only an inert
     bare command without a braced argument in a verified line comment or exact
     closed same-line `\verb`/`\verb*` punctuation-delimiter range is exempt; still
     inspect every literal marker there, reject actual/malformed braced math and
     active partial markers, and do not let a literal `%` in that range hide later
     code. Ambiguous verbatim context does not authorize the bare exception.
     Check uses the existing range Apply 12,000-character replacement ceiling
     before analysis.
     No TeX interpreter/macro expansion, full-document traversal or tool calls.
     Existing inline math/number/citation/label and Typst comparisons remain unchanged.
  3. **Data:** exact protected span changes or missing/reordered spans block Apply;
     existing selection/path/pending-draft guards and unsaved-buffer transaction
     still apply. No changed source bytes on rejected proposals, no automatic
     Send/Apply/Save/Build. Selection wholly inside a math environment but with
     neither marker, or relevant context outside the selected passage, is outside
     this heuristic; no claim of semantic equivalence.
  4. **Tests:** local parser tests for star spelling/body/order, malformed and
     mismatched/split markers, nested tags, comment/escaped closers, overlapping
     tokens, mixed verbatim and inert bare-marker examples; actual synthetic
     Session preview/check/apply covers comment-dollar-hidden, active-to-verbatim,
     active bare marker after literal `%`, and ordinary prose with inert examples.
     Rejected proposals leave buffer, revision and disk unchanged; the existing
     size ceiling is enforced and valid prose-only rewrites stay unsaved.
     Focused local workspace-lib `rewrite` filter passed 19/19 serial tests
     (engine 15, UI 4), strict workspace all-target Clippy passed. No model/provider
     call. Subsequently [PR58](https://github.com/pho-suite/typeset/pull/58) merged:
     independently approved exact head `43c4466e4ae3a8722dd139b17ba8dfcbb440241f`,
     full gate 937 passed/0 failed/12 ignored (engine 372/372 passed, project 36
     passed/1 ignored, UI 421 passed/9 ignored), both CI SUCCESS. No native/provider QA claim; other reference
     commands and the lexical/context limitations above remain separate scope.
- **UI stores**: `ui.json`/`comments-*.json`/`snippets.json` being a FIFO/symlink/corrupt/too big.

## 5. Known gaps to improve (from the 2026-12-17 review)

Current narrow controls since this audit: FAC1 request-bound publication/source-attempt retirement and accepted PDF/SyncTeX identity (#114–125) and FAC2 same-generation raster authority (#116/#123) are merged. These do not establish compiler-wide attestation, cross-process CAS or blanket closure of the legacy gaps below. FAC0 test-only preparation (#126/127) grants no tool authority: actual capture/benchmark NOT_RUN, default strict UID0 guard unchanged. See [current roadmap audit](ROADMAP-STATUS.en.md).

The items below do not yet meet the invariants in §3 and need a regression test when fixed:

The Unicode completion range issue is addressed by the focused R2 control and regressions
in §4 above; this does not close the other parser/editing or native acceptance gaps.

- Imported comment metadata can retain unavailable paths as untrusted data. The review reader
  and legacy comment listing/jump/apply now enforce exact indexed containment before source
  access (`crates/engine/src/review_source.rs`); the general `Project::contains` lexical comparison
  and general `open_file` policy remain separate gaps. Local transactional decisions are guarded
  as above; multi-round import, cross-process atomicity and native desktop acceptance remain open.
- A2 other reference commands (e.g. `\vref`, `\nameref`), macro expansion and
  selections within math without either boundary remain outside the selected-text heuristic
  (`rewrite.rs`); the literal starred environments are covered by the scoped follow-up above.
- The confirmation dialog keeps focus on Cancel every frame (`crates/ui-egui/src/dialogs.rs`).
- `setup::install_archive` does not re-check the destination just before replacing; rollback
  swallows errors.
- `build::stop_child` fallback kills only the leader when `/bin/kill` is missing; retex writes the
  PDF non-atomically.
- MCP: audit log only rotates on open, tool name is not escaped, the `build` tool is exposed
  without `--trust-project`, `apply_write` fallback has a TOCTOU on filesystems without
  `RENAME_EXCHANGE`.
- `project`: `main` is stale after delete/rename; symlinked config is read; `main.typ` comparison is
  case-sensitive.
- `history`: labelled snapshots are not pruned; `delete_file` drops dirty buffers; `recovery`
  duplicate paths.
- i18n: `relative_time` and engine errors are still English; `check-i18n.py` only checks literals.
