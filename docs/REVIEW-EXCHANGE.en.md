# Local review exchange format (P2) — design proposal

**Status:** R2-1 bounded wire codec, R2-2 checked private local envelope and
merge/backup primitives, R2-3A pure stable local actions, and R2-3B1 checked
snapshot/preview adapter are implemented. R2-3B2 connects the actual local Review
controller: local v1 remains the default until the user explicitly previews and
confirms an upgrade. Versioned local editing, navigation and guarded decisions
are enabled only after that upgrade. R2-3C2 enables explicit portable packet
import in upgraded projects using the checked C1 preview; R2-3D3 enables explicit
portable v2 export and receipt retry using D2. Legacy projects retain the v1 workflow.
Native end-to-end offline/picker/platform/AT qualification remains open.
No automatic upgrade, network, CLI/MCP exchange command, automatic source save. Vietnamese: [REVIEW-EXCHANGE.vi.md](REVIEW-EXCHANGE.vi.md).

## 1. Purpose and constraints

Exchange feedback files manually between copies of a local project. The useful unit is a thread, its replies, its proposed replacement and the version of the source that was reviewed. Importing an identical packet twice must not duplicate feedback; receiving a later or divergent version must not lose a reply or status. No account, identity provider, server, cloud synchronization, network request, automatic source save, compilation, or transfer is part of this feature.

In legacy mode `comments_store.rs` stores a bare list locally and exports `{"version":1,"comments":[...]}`; it also reads a bare list. A reply uses an optional parent **array index**, including the older string-only reply representation. The existing merge detects duplicates by file/range/body/proposal, not stable IDs or reply/status versions. Local Review has separate, durable Pending/Accepted/Rejected decisions and an in-memory exact Undo receipt. A Pending marker is not proof of saved source. That boundary must survive the format upgrade.

## 2. Proposed portable JSON v2

UTF-8 JSON, one object with exactly these required keys; nullable fields below are present as JSON null. No floating-point values, duplicate object keys, unknown v2 fields, or unknown versions. Reject, rather than silently ignore, invalid records, IDs, duplicate thread/reply IDs, cycles and inconsistent digests. JSON field/array ordering and insignificant whitespace are not identity; canonical encodings are defined below. File extension is a convenience, not authority.

```json
{
  "format": "pho-typeset-review-exchange",
  "version": 2,
  "series_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "exchange_id": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  "previous_exchange_id": null,
  "manifest_sha256": "36b0d59c532de3165c164c3680d348e5cb511ee237ac5107369bc3e823619cee",
  "payload_sha256": "de0099905e11380d843449b4544a0514801882b84cd3ad6f18d84885f1bddb86",
  "source_versions": [
    {
      "path": "chapters/intro.tex",
      "byte_len": 14,
      "sha256": "ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85"
    }
  ],
  "threads": [
    {
      "thread_id": "cccccccccccccccccccccccccccccccc",
      "revision": "a769a786ffee1e52bc22108383a3a6cb1abff46a9894b3076042dfd9ff7c21ff",
      "base_revision": null,
      "anchor": {
        "path": "chapters/intro.tex",
        "source_sha256": "ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85",
        "start_char": 6,
        "end_char": 13,
        "quote": "Results"
      },
      "body": "Clarify the result.",
      "proposal": "Findings",
      "status": "open",
      "replies": [
        {
          "reply_id": "dddddddddddddddddddddddddddddddd",
          "parent_reply_id": null,
          "revision": "efef46d1747e269ce4ff08eb371b03bcc759021d329d5dbcdee8e4c54375ea4d",
          "base_revision": null,
          "order_hint": 0,
          "body": "Will review."
        }
      ]
    }
  ]
}
```

This is a synthetic interoperability vector: the exact UTF-8 source bytes are `Intro\nResults\n` (14 bytes, LF), range [6,13) selects “Results”. Repeated-hex IDs are illustrative test values, not an ID generation technique. The digest values are computed from the framing in §3.

| Field | Meaning |
|---|---|
| `format`, `version` | Fixed discriminator and integer 2, separate from legacy v1. |
| `series_id` | Opaque local exchange-series ID. User explicitly links a series to a selected local project; no inferred global project identity. A project can have several series. An enrolled thread belongs to one series; sharing it in a different series is an explicit copy with new thread/reply IDs. |
| `exchange_id`, `previous_exchange_id` | ID of one issued packet, and optional preceding issued packet in that series (a lineage hint, not authorization). New payload/version means a new ID; retry of the identical issued packet retains the ID. |
| `source_versions` | List of referenced project-relative path + exact source byte length + SHA-256 pairs, including distinct revisions of the same path if needed. No source file payload. |
| `manifest_sha256`, `payload_sha256` | Recomputed manifest and packet fingerprints. Include exact source length, anchor, text, proposal, status, reply identity/parent/order and revisions through the prescribed encoding. Not signatures. |
| `thread_id`, `reply_id` | Opaque stable IDs, independent of text, position, list order and status. IDs are 32 lowercase hex chars from 128 random bits generated once with an approved OS randomness mechanism. Scope is (series, thread), with reply IDs unique within the series and parent references within their thread. Collision or conflicting reuse is an error/conflict, never identity proof. No machine name, absolute path, timestamp-derived ID or account data. |
| `revision`, `base_revision` | A content revision (64 lowercase hex SHA-256) and its direct predecessor, or null at creation. Core and replies have independent revisions. A new revision is minted on edit/status/re-anchor, with the previous revision as base; merely exporting/importing unchanged content does not change it. |
| `anchor` | Exact relative path, original file fingerprint (null = explicitly detached/unverified), scalar-character start inclusive/end exclusive, exact nonempty quote. Non-null fingerprint must reference one exact path+hash in `source_versions`; every manifest tuple must be referenced by at least one non-detached anchor (no unrelated manifest reads). |
| `body`, `proposal`, `status` | Nonblank comment; proposed replacement text or null (empty replacement is valid deletion proposal); shared feedback status open/resolved only. **Never** Pending/Accepted/Rejected or Undo state. |
| Reply `parent_reply_id`, `order_hint`, `body` | Null means thread-root reply; otherwise an existing reply ID in the same packet/thread. Parent and nonnegative creation-order hint are immutable for the reply ID; display parent before children, then siblings by order hint and ID. Order hints are not time or precedence. Reply body is nonblank. |

Shared status is distinct from the local record's resolved projection when a local decision is protected. During migration the old resolved flag becomes an open/resolved feedback hint; it is never an acceptance claim. A later local Review decision does not silently publish a shared status revision: export previews the shared status and lets the user explicitly publish a resolved/open update, without changing or exposing the local decision.

IDs correlate versions only within the explicitly linked series. They and SHA-256 do not authenticate a reviewer, author, computer, source ownership or trust. No last-writer-wins based on clocks; a sender can forge an ID, status, base or hash. Names, author attribution and real-time ordering are out of scope.

### Source and anchor boundary

Canonical portable paths use literal UTF-8 forward-slash-separated normal components; reject absolute paths, drive/UNC prefixes, empty/repeated separators, dot/parent segments, backslashes, colon/ADS, NUL/control chars, Windows-forbidden ASCII characters `< > " | ? *`, trailing spaces/dots in a segment and Windows reserved device aliases (case-insensitive CON, PRN, AUX, NUL, COM1–9, LPT1–9, superscript-digit forms, CONIN$, CONOUT$, including extension forms). Do not case-fold, NFC-normalize, URL-decode, expand tilde, or repair into a different path. Require exact path spelling and unique membership in the pinned current project's index, using the existing guarded Review source traversal (regular, bounded UTF-8 source; no followed final/parent symlink, reparse point, FIFO or root substitution). Initial v2 exchange targets indexed TeX/Typst/Bib/Class/Style source; other local comments remain local or legacy-compatible export, without silently omitting them. Only explicitly included, referenced files may be read.

Source digest is SHA-256 over the exact UTF-8 bytes (including BOM, LF/CRLF and final newline), not over displayed or normalized text. Path and byte length are part of version identity. A detached anchor has a null digest; no invented historical fingerprint. Existing comments may bind a new version only after an explicit checked re-anchor or confirmation of the sampled exact range on the chosen current source. A stored historical digest may be transmitted with its original anchor even when current source differs; label that version, do not replace its hash with today's. A matching old quote alone does not establish a matching file version.

Import preview reports **matching version and exact unique quote**, changed-version/ambiguous anchor, detached/unavailable source, dirty-disk conflict or unresolved recovery. Unicode offsets count scalar values, not bytes, graphemes or UTF-16; range length must equal quote scalar count; verify exact original text and uniqueness including overlapping matches. Compare to checked live buffer when open; dirty samples must be explicitly identified and checked against saved/original bytes with the guarded per-file boundary before any actionable binding. If that check is unavailable, keep feedback read-only/detached until explicit re-anchor. Do not read unrelated paths or use general path-based open. A mismatch stays metadata-only, even if the quote matches exactly or moves uniquely. No automatic relocation/re-anchoring from an imported manifest.

## 3. Deterministic digests (normative)

Do not hash arbitrary JSON serialization. Use the following typed binary framing to make semantic equality independent of formatting and key order:

- `U(n)` = unsigned 64-bit big-endian integer; `S(s)` = U(exact UTF-8 byte count) followed by those UTF-8 bytes; `O(s)` = byte 0 for null, otherwise byte 1 followed by S(s); `A(items)` = U(item count) followed by their encoded entries. No text normalization. `H(domain, fields...)` = lowercase hex SHA-256 of S(domain) followed by the concatenated field encodings. Digests and IDs in S/O are their lowercase hex strings.
- `manifest_sha256 = H("PHO-REVIEW-SOURCES/2", A(S(path), U(byte_len), S(sha256)))`, each array entry is the concatenation of those fields; sort entries by UTF-8 path bytes then hash. Reject duplicate path+hash entries.
- Thread `revision = H("PHO-REVIEW-THREAD/2", S(series_id), S(thread_id), O(base_revision), S(anchor.path), O(anchor.source_sha256), U(start_char), U(end_char), S(quote), S(body), O(proposal), S(status))`. Reply revisions are deliberately independent from the core thread revision.
- Reply `revision = H("PHO-REVIEW-REPLY/2", S(series_id), S(thread_id), S(reply_id), O(base_revision), O(parent_reply_id), U(order_hint), S(body))`.
- `payload_sha256 = H("PHO-REVIEW-PACKET/2", S(series_id), S(exchange_id), O(previous_exchange_id), S(manifest_sha256), A(thread_entries))`. Each thread entry is S(thread_id), S(revision), A(reply_entries); each reply entry is S(reply_id), S(revision). Sort threads and each thread's replies by their ID bytes. Recompute all nested digests before accepting the packet. No digest includes itself.
- Verify the content under a known revision matches the stored canonical fields, not merely a hash or an asserted base. Base links must not be self-referential, cyclic, or point to a different entity when known. An unknown base is divergence, not proof of succession.

SHA-256 is a version fingerprint only. The workspace already uses SHA-256 in setup and has randomness primitives in its lockfile, not necessarily direct dependencies in Review. This design does not add, repin or enable them; a later implementation must identify an approved existing primitive/wiring, or seek separate manifest/dependency approval per R3. No homemade crypto, FNV/version hint used as source authorization, or global authentication claim.

## 4. Import preview and merge — never replace silently

1. After the user chooses the JSON file, parse/validate one bounded packet with the existing checked state-file read boundary. Verify IDs, parent graph, fields and all digests. Explicitly choose the open project and link the series; a foreign/conflicting series mapping is not silently transferred. Preview all proposed metadata changes, reply versions/status, exact target paths, source availability and quote/replacement diff. No source write, tab activation, recovery checkpoint, or auto-accept on preview.
2. Compare against fresh persisted local state, not a stale dialog or UI cache. Build a pure plan for the whole packet. No partial import on malformed data/limit failure. Re-check checked project identity, exact local state/decisions, chosen file bytes, source sample/anchor state and limits at Confirm; if anything changed, abort and show a refreshed preview. Metadata-only commit under the existing cooperating project lock, one staged bounded, validated atomic local-state replacement in the checked private state directory. Recheck exact expected bytes/identity and reject link/special-file or directory substitution at commit; prefer existing vetted directory-relative/atomic helpers and document platform limits. Report uncertainty after a possible commit and reload checked state, never retry blindly. No cross-process CAS guarantee or write to the recovery store.
3. Apply this deterministic table to the composite identity (series, thread, reply if any). Replies with distinct stable IDs are independently unioned; one reply's conflict does not erase another. Preserve existing display order, append otherwise-new siblings deterministically by order hint/ID, always parent before child. No omission means deletion.

| Condition | Planned result (must be shown before Confirm) |
|---|---|
| Known exchange ID and identical canonical payload | No-op. Same ID with different payload is a hard conflict: refuse the packet, preserve original receipt and data. New exchange with entirely known revisions is duplicates/no data change; record its receipt only on explicit confirmation. |
| Unknown thread/reply ID, valid content | Add once with the received identity. Source mismatch/unknown anchor is non-actionable metadata, not permission to alter a source. Reply parent must belong to same thread; no invented parent. |
| Known entity, identical known revision/content | No-op; an older previously known revision does not replace the active one. |
| Incoming direct base equals local active revision, no protected local decision/anchor conflict | After preview, fast-forward just this core/reply's metadata revision, retain lineage. Reply additions are independent. Changed anchor/proposal/version on a changed or unavailable source is held for explicit conflict/re-anchor, not actionable. Shared status moves only as reviewed metadata, never a local decision. |
| Unknown base, divergent known base, same entity ID with different branch, changed immutable reply parent/order, or valid out-of-order packet | Keep active local version unchanged and preserve complete incoming variant (body, quote, proposal, reply, status, base, provenance). Show both alternatives. Do not duplicate an actionable thread or discard an incoming reply. Later known lineage may help a user resolve, never auto-select a winner on a timestamp or asserted ancestry. |
| Local Pending/Accepted/Rejected record | Freeze the exact local record/decision, including its quote, proposal, reply order and status. Store incoming replies/core/status as separate read-only variants in the **same** local metadata envelope; they must not appear as updates to the protected record or alter its local resolved flag. User may inspect/reconcile manually (existing local Review controls); import never attaches an Undo receipt, clears Pending, marks Accepted/Rejected, reapplies a proposal or infers a saved edit from source text. |
| Tombstoned locally removed entity | Show “previously removed”; do not resurrect on replay. User may explicitly restore/copy later. V2 contains no deletion command; omitted thread/reply is not a tombstone. |

Conflict UX: display both complete versions and their known relation. User can keep the local active version, explicitly adopt a metadata alternative (only unprotected record, fresh state and valid anchor), or copy to a separate thread with new stable IDs and recorded provenance. Preserve other variants/history even after choosing an active one, within bounds. Re-anchor or local decision reconciliation is a separate explicit action; accepting a suggestion is **only** the existing guarded unsaved Review transaction after exact current-version/source/range/unique-quote revalidation, no automatic publication. Imported resolved is shared feedback state, not acceptance. The import never calls source edit/save/build APIs or changes autosave/recovery exclusion.

## 5. Durable local state and v1 compatibility

Stable IDs, lineage, conflict versions and replay state must survive reopen/crash. Propose a **versioned local envelope** at the existing project comments-store location, not a second sidecar with cross-file consistency risk. Conceptual fields: `local_format`, `version`, `local_threads` (stable local/series/thread/reply IDs and validated projection of existing Comment/Reply fields), `versions` (core/reply revisions and conflict variants), `series_links` (local project association), `received` (exchange ID + digest/receipt), `issued` (outbound version receipt), `legacy_aliases`, and local `tombstones`. Local-only decision and recovery bindings stay local and are never portable; the live Undo receipt is never serialized. Any reply-index projection must validate stable parent IDs and preserve old order, use stable IDs for changes thereafter.

No automatic upgrade on merely opening Review. Explicit opt-in migration with a preview and exact original regular-file backup under existing private state; read/validate raw list, do not silently filter a malformed decision/blank record, collapse ambiguous duplicates, rewrite quote, lose reply nesting/status, or reinterpret accepted proposals. Migrate valid records by assigning stable IDs once and mapping each old parent index deterministically to its reply ID (legacy string reply has no parent); preserve exact logical old Comment and decision data, validate and read back new state. If unsupported/corrupt/over limit/backup or publish fails, retain exact old state or report post-publication uncertainty; leave source and recovery untouched. Older builds must refuse unknown local envelope (no auto-downgrade). The implementation plan must update every local read/edit/save/relocate/Accept/Reject path to respect frozen decision invariants; every intentional portable core or reply change creates its own revision with the prior current revision as base; no use of generic v1 whole-list save that would discard IDs or variants.

Read both v1 objects and bare comment arrays with the documented legacy fields and string/index replies. Treat any local `decision` in a legacy input as non-authoritative and strip it; terminal resolved is only a shared status hint, never local acceptance. Legacy has neither stable ID nor file-version proof. Use `legacy_digest = H("PHO-REVIEW-LEGACY/1", S(path), U(start), U(end), S(quote), S(body), O(proposal), S(status), A(reply_entries))`, where status is open/resolved from the portable resolved flag (never local decision), missing suggestion/replies use null/empty, and each reply entry is optional parent index (byte 0 if null, otherwise byte 1 then U(index)) followed by S(body), in original list order. The legacy string reply maps to null parent. This complete portable-content fingerprint includes **all** replies, not the partial v1 merge tuple; retain per-series legacy fingerprint→stable ID/receipt in the same bounded local envelope. An identical unambiguous complete record can be associated once and a replay is a no-op. Similar v1 identity with changed reply/status/body is only a candidate: show both and require explicit association or separate copy, never the old partial merge-key skip/overwrite. Ambiguous identical multiplicities or invalid/out-of-range/forward/cyclic legacy parents or unsafe paths cannot be repaired silently: reject the packet and keep incoming file for correction. Legacy source anchors require explicit checked re-anchor before actionable use; do not retroactively claim a historical source digest. Keep explicit legacy v1 export as a lossy compatibility copy, after preview warns that IDs, lineage and conflict details do not travel; if unresolved alternatives cannot be represented, require v2 or explicitly selected representable comments. No silent conflict flattening.

Export v2 only by explicit selection of threads/series and user-picked new destination. Preview exact relative paths, quotes, replies, proposals, versions/digests, any unsaved sampled source and local metadata/IDs to be assigned. V2 permits one revision per entity ID in a packet; if unresolved local variants exist, require explicit variant selection (or separate packets) with a list of not-included alternatives, never flatten or delete them locally. No full source file or absolute root, state/recovery/draft paths, account, author or host data. Quote/feedback/path/hash may itself disclose private information; user decides what leaves their machine. A checked version unavailable at export stays marked detached/historical, not fabricated; offer safe re-anchor first. Stage ID/issued receipt metadata locally before publishing the chosen packet (single envelope), then bounded atomic no-clobber publication to selected parent, never overwrite existing destination/symlink/FIFO or copy arbitrary source files. If file publication fails, report it and keep metadata/proposals; retry identical issued content only with same ID, otherwise issue a new ID after confirmation. Local metadata and exported file are separate files, not a global transaction. No network/send action; the user transfers the file themselves.

### R2-2 implemented private state (foundation)

The envelope uses `local_format: "pho-typeset-local-review"`, `version: 2`, the exact
canonical private `root` discriminator, `rows`, `removed`, `series_links`, `cores`,
`reply_versions`, `received`, `issued`, `legacy_aliases`, `reply_tombstones`,
`retained_variants` and `local_reply_tombstones`.
Each row has an opaque local ID, optional series/enrollment (active core/reply revisions),
the legacy logical projection and stable local reply IDs in its exact display order,
plus its separate nullable local decision. Migration assigns IDs independently even to
identical existing local rows; it does **not** use the portable decoder, collapse duplicate
records or strip local decisions. No migrated legacy row acquires a historical source
fingerprint. Whole removed rows and leaf reply tombstones retain identity/history.

Stored core and reply versions are independent. A core retains its exact manifest tuple,
including declared source byte length; a conflicting length for the same path/hash is a
hard conflict across packets even with an equal core revision. Receipts store canonical
core/reply revision references sufficient to reconstruct the complete originally received
metadata packet (including held variants), not duplicate full bodies. The planner validates
known base ownership/cycles, active parent/order, source tuples and all receipt references.
A previously held revision does not become active by replay. New replies append in
deterministic parent-before-child order; an unavailable, removed or too-deep active parent
holds the incoming child variant. Unseen legacy complete fingerprints require an explicit
copy/association choice (bounded candidate list); associations preserve the entire incoming
variant and never edit the local record. All protected decision projections/active revisions
remain exact; no plan gives source/decision authority. The `issued` ledger is validated
and recognized for replay, but outbound issuance is still R2-3.

A checked store snapshot is tied to the actual open project's root, the private state
directory identity, the currently named file identity/bytes/permissions, and the live
cooperating recovery lock's actual checked named handle. Keep the existing regular-file
descriptor live through the final pinned comparison (prevent unlink/inode reuse on Unix).
Windows releases the extra destination pin only before the helper's final checked
replacement; the non-exchange race limitation still applies. Merely loading missing/raw/v2
state is read-only. An explicit upgrade plan requires distinct supplied IDs, refuses a
live engine acceptance receipt, and verifies a no-clobber exact raw backup in the existing
private directory before replacing an old list. A missing store has no original to back up.
A plan is consumed at publication, with staged checked replacement/readback and the
same no-exchange platform race limitation as History. On uncertain publication a checked
reload of the same pinned location reports its observation, never durable success or
an automatic retry; the raw verified backup remains. No source/recovery write. Tests
use synthetic roots for byte/identity substitution, link/FIFO, actual held lock replacement,
backup collision/failure, capacity, and post-publication uncertainty. Native platform
qualification and UI-side live receipt/fresh-source validation are still required.

### R2-3A implemented pure local actions (foundation)

Local actions address a stable local row/reply ID and require the full exact expected
current row, including enrollment revisions, parent order and local decision. Publication
still requires the existing checked full store snapshot; a stale row or same-text
version mismatch is not editable. A local-only row can optionally hold a `local_source`
tuple from an explicit exact source sample; enrolled rows use the core's manifest tuple.
Migrated rows remain detached. Samples validate byte length, digest, exact scalar range
and unique quote over supplied text, not path authority: future controllers must obtain
fresh guarded indexed source and prove the applicable source/recovery/receipt checks.
An imported detached/mismatched anchor needs an explicit checked re-anchor before
acceptance; no automatic relocation. Ordinary edits/replies/removal reject protected rows.

Intentional enrolled core edits (body/proposal/status or explicit re-anchor) and reply
body edits mint direct-base revisions; stable reply parent/order cannot change. A known
same-entity core variant can be explicitly adopted only with its exact bound sample;
reply adoption keeps parent/order unchanged. Every displaced enrolled composition,
including unissued local versions, is retained with its row/series and ordered active
revision references. No cap-driven pruning; retained compositions count toward the
4,000 version/provenance limit, and local-only deleted leaf replies retain stable ID,
parent and body under the tombstone limit. No implicit deletion/reparenting of children.
Copying a conflict to a separate new thread/series with provenance and outbound issuance
remain future explicit preview actions.

Named local decision plans begin Pending or record Reject, clear the exact Pending
after verified rollback, finalize Pending after verified explicit Save, or reconcile/
reopen after explicit confirmation. They preserve the portable core/replies, proposal
and shared status. A local-only `local_reopened` flag can represent a locally open
proposal whose enrolled shared core is resolved; reopening is never an undo of source.
Only an intentional shared-status edit changes shared status. The pure marker is not
an engine Undo token or proof of a saved source. Future integration must preserve the
existing guarded source transaction, recovery/checkpoint and exact live receipt
semantics. No legacy writer has been switched; activate migration only when every local
reader/writer and decision caller uses the same checked versioned store.

### R2-3B1 implemented checked local adapter (foundation)

`review_exchange_store/adapter.rs` gives a future controller checked missing/raw/versioned
views without converting or writing them. A migration preview contains actual pinned
prior file/root/private-state identities, prepared opaque IDs, exact proposed logical
rows and reply/decision counts, and whether a backup is required. Drop the preview to
cancel; confirm consumes it once and rechecks the same pinned snapshot, rejects a live
UI or engine acceptance receipt, and uses the verified no-clobber raw backup and
publication from R2-2. A same-byte replacement is not the same file. An uncertain
publication is not success or authority to retry. No legacy UI writer is changed.

A versioned view borrows the full exact stable row and projects replies by stable local
ID and stable parent ID, not text or array index. Shared status, local decision and
asserted historical source tuple are distinct. Each explicit typed local change
(add/edit, re-anchor, reply, remove, adopt) consumes that view to form a one-shot
preview; confirmation checks the actual original store identity and bytes again.
Even an unrelated row change invalidates the old preview. No generic vector save
or portable issuance entry point is introduced.

Only a chosen anchor/path is sampled, through the existing guarded indexed regular-file
reader. For a live document, independently read bounded saved bytes and require its
original to match them; a clean document must also match its saved text. Pending recovery
or a conflicting disk baseline blocks binding. Check the literal path, current UTF-8
digest, scalar range and unique quote; an already detached/mismatched row stays
non-actionable until explicit re-anchor. Local addition explicitly chooses a checked
current binding or a detached record; failure is not silently converted to detached.
Read each chosen path once per sampling batch, limit every source to 8 MiB, charge at
most 64 MiB of sampled source work (including repeated anchor checks); retain only
evidence metadata in the preview. Recheck live/saved versions and dirty state at
confirmation. A fingerprint is not persistent filesystem authority.

The Pending preview uses the same fresh bound evidence and rejects live acceptance/
pending reference state (including an unrestored flagged References recovery draft
or an unverified post-Save recovery cleanup on any file); it can publish only the
durable no-reapply marker. The other
named decision plans require the actual controller's independently verified conditions
before publication. This adapter never edits source, constructs Undo receipts, clears
recovery or proves a successful Save/rollback. B2 must connect the existing exact live
receipt, guarded source transaction, autosave exclusion, synchronous checkpoint,
explicit Save and reconciliation, and discard all previews on project/session change.
It must switch every sidebar/modal/add/relocation/decision caller atomically, preserve
legacy mode until confirmed upgrade, and disable v2 import/export until their explicit
preview/issuance implementation; there is no partial migration activation in B1.
Synthetic tests cover cancel/duplicate/decisions/backup, old file same-byte
replacement and stale full state, guarded dirty original and changed versions, pending
recovery, indexed link/FIFO, ambiguity, sample budget and marker-only publication.
B1 itself did not activate the v2 UI/keyboard/AT path.
Separately, the existing v1 Review Accept controller uses the same full pending
References guard before its marker (including unrestored flagged drafts and uncertain
recovery cleanup). Headless AccessKit tests activate the real legacy Accept button
and check the proposal, source and recovery remain unchanged. No v2 activation.


### R2-3D1 pure outbound issuance planning (not an export workflow)

`review_exchange_store/issuance.rs` prepares one immutable typed metadata plan and
its complete canonical v2 packet preview for an explicitly selected series and
nonempty set of exact current local rows. Each enrolled thread requires an explicit
core revision and reply-version selection, accepting at most one revision per reply
identity. A missing/foreign parent, duplicate selection, stale exact row, foreign
series, removed thread/reply for new issuance, or size/record-cap failure rejects the
whole plan. No implicit active/latest variant choice, reply union, dependency read,
source reconstruction, decision change or whole-list save. The packet codec validates
complete graph and canonical fingerprints, and arrays are sorted by their stable
wire identities (source tuples by path/hash) for reproducible encoding. The private
preview lists omitted core and reply revisions, complete active/retained/receipt
compositions, legacy aliases and locally removed legacy reply IDs; the original
records, variants, provenance and tombstones stay in the local envelope.

An **explicit** enrollment of an unprotected local-only row uses new portable thread
and reply IDs from the supplied bounded pool, checking collisions against existing
local and exchange identities. The row's stable local IDs, exact projection, reply
order and parents, legacy associations and asserted source tuple survive; its
portable source binding uses the existing tuple verbatim or stays detached. The
shared status on an already enrolled thread is its selected immutable portable
core's status, never a locally overridden resolved flag or Pending/Accepted/Rejected
marker. Protected local-only rows cannot be enrolled by this planner; any separately
approved copy/reconciliation would need explicit identity/provenance and decision
safety before export. No cross-series reassignment/copy, implicit enrollment, new
v1 lossy export or local deletion is introduced in this slice.

The source preview distinguishes detached, historical/unavailable, and an exact
match to the **supplied** source sample (including supplied unsaved status). A
sample must match the selected existing literal anchor and full path/hash/length
tuple exactly; it cannot attach a fingerprint to a detached row, re-anchor an old
variant or establish persistent source authority. The future controller must use
fresh guarded indexed live/disk evidence and reconfirm it; omission of evidence
leaves a historical version marked unverified. No source file, full source text,
absolute root, local decision, local IDs/projection, recovery status, unsaved preview
flag or private omission list is added to the portable packet. Selected portable
path/quote/body/proposals and replies are themselves sensitive and need review.

The new plan stages one exact `issued` receipt in the same bounded `LocalState`
envelope, including the canonical selected versions and manifest/payload fingerprints.
A new series link requires explicit permission, a new exchange ID may not collide
with any retained identity and an optional predecessor must be a known receipt in
that series. A received ID cannot be reused for local issuance. Reusing an issued
ID with the same complete canonical content is an unchanged metadata plan; different
content is a hard conflict, not a new version of that ID. Explicit retry requires
the exact retained issued receipt, validates the whole store and reconstructs the
byte-identical prior packet even after later local edits/removal; possible prior
removed thread/reply identities appear in the local preview, no resurrection occurs.
There is no receipt eviction at capacity. Dropping the plan is Cancel. D1 performs
no I/O or ID generation; the typed plan has no publication authority itself.

D2 must expose the actual variant/omission preview and explicit confirmation, verify
the same pinned prior store, project/session and chosen evidence with no live
acceptance receipt, publish the guarded metadata first, and reload/reconstruct the
exact issued receipt before checked no-clobber destination publication. A failure or
uncertain metadata publication is not authority to write a packet or blindly retry;
reopen checked state and reconfirm. Wire file publication remains a separate action
and is not an atomic transaction with local metadata. Exact retries are explicit,
not automatic. Actual UI, destination verification, portable file publication and
offline two-project/keyboard/AT/native workflow are not implemented by D1. V1
lossy selected representable export and cross-series copy can be decided separately.
Synthetic coverage: 9 D1 tests, 63/63 total focused `review_exchange` engine tests
passed against the B1 base, including exact local encode/decode/retry, detached and
historical tuples, new identity collisions, omitted composition, protected/local
reopen status, parent/removed reply, stale selection, and independent receipt and
encoded-envelope capacity. No runtime/native acceptance is implied.


### R2-3C1 checked portable import preview/confirmation adapter (not activated)

`review_exchange_store/import_preview.rs` keeps the actual chosen regular-file
and parent-directory handles alive before the bounded 512 KiB read, verifies exact
bytes/identity/permissions and strictly decodes the selected portable packet before
any source read. The explicit picker path must be an absolute checked local path;
reject link/reparse/FIFO, ancestor substitution, traversal and unsafe stream/device
aliases. Another same-byte real file or directory is not the selected identity. The
selection also owns the checked **versioned** store, exact project root/state identity,
main and editor revision; missing/raw stores are not upgraded. Selection and legacy
candidate discovery are read-only. The v2 series must match the user-selected series
and new project link must be chosen explicitly; legacy requires a selected series
and explicit per-new-record copy/association. No legacy status becomes a local
decision, and invalid choices never turn into a partial import.

The next one-shot preview takes an explicit deduplicated subset of exact packet-
referenced paths; no path outside that set is sampled, and paths are not opened on
selection, decode or candidate discovery alone. For each path, require the existing
exact indexed source boundary, project-root and checked descriptor-relative parent
and regular-file pins, read saved bytes at most once, and run the same B1 shared
live-buffer/original and pending-recovery checks. Source parent/file pins persist
through confirmation, including on same-byte unlink/recreation. Each read is bounded
by 8 MiB and at most 64 MiB of aggregate work: charge each attempted read (a failed
read consumes its full allowance), each literal-anchor check, and each additional
exact-version proof pass **before** checking it. The preview retains only saved/live
fingerprints, lengths, dirty state and status/identity evidence, not full source.
An unavailable/unsampled path has no proof and remains metadata-only. Distinguish
current exact declared tuple and unique literal range, changed historical version,
detached anchor, malformed range and repeated quote; even a unique literal match
on legacy/detached data never creates a fingerprint or reanchors it. Explicit sample
proof for an exact v2 version may only inform the existing pure metadata merge,
never authorize navigation or acceptance. No unrelated path read, implicit build,
source edit/save, recovery write, or network.

Confirm consumes the preview, including packet pin/bytes, actual StoreSnapshot,
chosen link/legacy choices, selected path evidence and exact supplied IDs. Check
again the current root/store identity, held recovery lock, exact state/receipts,
main/revision and absence of a live controller or engine acceptance receipt. Re-read
the selected packet and only the selected sources through their checked boundaries;
require exact pinned file/dir (for previously available samples), saved/live tuple,
dirty state and availability/status to match. An unavailable observation is not
proof that a source is unchanged. The deterministic pure plan is recomputed with
the same input/choices/IDs and full before/after/summary equality required before
one checked metadata publication. Cancel drops the selection or preview; stale
or uncertain confirm consumes it, never retries blindly. An identical replay is a
checked no-op. Future C2 must discard previews on project/session changes, wire the
actual explicit file/project/series/legacy-choice/source-sample and change/diff
preview with separate confirmation, and report stale/uncertain results. C1 is only
an inert engine adapter; no UI/CLI/MCP or runtime migration/import activation.
Fourteen new synthetic adapter tests pass within the 77 focused exchange tests
on Linux, including cancel, selected-only path and aggregate budget, strict
packet and same-byte packet/store/source identity substitution, dirty/recovery
and live acceptance, explicit legacy choices/protected variants and exact replay.
No native Windows/macOS or UI import usability claim.

### R2-3B2 local runtime cutover

Opening Review never upgrades the store. A legacy list stays in the existing modal;
only a clean dialog permits **Upgrade local feedback…**, and the strict raw-local
migration preview must match the current legacy list and the actual checked recovery
store path. It displays counts, decisions, the exact backup requirement and the older
app compatibility warning. Cancel/Escape drops the pinned preview with no write.
Confirm consumes the real one-shot snapshot, rechecks identity/bytes and live receipt,
and publishes only after the exact raw backup is verified. The UI reports its backup
path. A different valid file with identical bytes is still stale. A malformed or
oversize legacy store cannot be migrated; keep the original. The portable codec is
not used for migration, so even identical local duplicates and local decisions survive.

Local mode is determined from the existing private comments file: an object must
pass the strict v2 reader or fail closed, never fall back to a v1 list. Project change,
dashboard entry and a completed/uncertain upgrade clear the UI generation; the v2
modal holds a pinned adapter view in a single-use app slot, not a cloned store handle.
Clean Close, Escape and Cancel discard that slot. Unsaved author fields block
row/reply switches, source navigation, status/destructive/decision actions, release
and close; the user can explicitly copy or discard them. A field-specific Save
preserves every other unsubmitted field, tied to the exact proposed stable row
and reply ID; a stale reload keeps the remaining text read-only rather than
rebinding it. Legacy modal results and manual/AI
suggestions carry project/mode generation; stale legacy edits can be copied read-only
but never saved over v2 or used to open an import/export picker. Existing legacy
whole-list writes are gated and reject versioned objects. Legacy export writes
only a new external file: the chosen existing canonical parent and its checked
ancestor identities must be outside both the private app-state root and configured recovery root
(including aliases to different actual locations); no directory creation, clobber or fallback. External staging uses the same exclusive no-replace rename and actual
pinned-byte readback as D2, with cleanup disabled and only a diagnostic stage
candidate on failure; no link/unlink fallback or deletion of uncertain names. A
hostile concurrent directory or stage-name move is not a global CAS. Stale, unverified or failed authored manual/AI suggestions
retain their input as copy-only draft text, including failures in legacy mode.
V2 suggestions and local
comment/reply/proposal/status/remove actions use typed exact snapshot plans instead.
New checked additions must match the exact source; a detached local comment is an
explicit separate choice. Failed authored changes can be copied as read-only draft
text, not re-published automatically. No auto-relocation of versioned anchors;
explicit selected-source re-anchor/adoption previews require separate confirmation
and a fresh guarded sample. Retain all IDs, parents, prior versions and protected
decisions. Local shared status edits are intentional, not Accept/Reject/Reopen.

The nonmodal Review sidebar selects stable row IDs, including identical duplicate
rows, shows the local decision and distinct shared status, and reads only the selected
bound source after checked state resolution. Jump and Apply require an exact current
binding, dirty-original/disk check and no pending recovery; detached or changed-version
anchors need explicit re-anchor. The Manage dialog offers stable reply IDs and typed
actions; unsaved modal fields block acceptance, protected records cannot be edited
or removed. B2 was local-only; C2/D3 below connect portable Import/Export.

Acceptance publishes the durable Pending marker first, then reopens and rechecks
that exact marker and guarded source for the existing unsaved single Review
transaction. Live receipt is mode-tagged with the exact Legacy or V2 marker; preserve
autosave exclusion, synchronous recovery checkpoint, exact transaction-specific
Undo and explicit Save verification. Failure after marker publication leaves the
proposal and Pending for explicit reconciliation unless a verified rollback and
checkpoint permit clearing it; metadata failure after a verified source Save is not
reported as failed source publication. Reconcile requires a separate confirmation
and exact current snapshot, no dirty/pending source, and for marking accepted a
checked saved source. Reopen never undoes source. Full pending References state
blocks both modes. No new source write, network, endpoint, dependency or permission;
the existing explicit source Save remains the user's action.

Headless regressions exercise real upgrade/cancel, unchanged backup bytes, duplicate
stable IDs and explicit re-anchor, guarded acceptance/Undo/Save, stale cross-mode
actions and same-byte replacement, malformed raw metadata, pending marker across
discard/reopen, unrelated edit invalidating Undo and source Save vs failed review
publication. Native platform/picker/AT/DPI QA remains open. Subsequent C2/D3
connect portable import/export preview, explicit series/variant selection,
legacy association/copy, replay/conflict UI and issuance; no flattening or fallback
export for v2 stores. Cross-series copy remains separately scoped.


### R2-3D2 checked outbound preview and publication adapter (not activated)

An inert engine export selection owns the actual versioned StoreSnapshot and the
explicit user-picked local absolute **new .json** path. It requires an existing
canonical checked regular directory (never follows a parent link or creates a
directory), pins its actual identity, and checks absence of the basename without
opening any existing entry, including symlink/FIFO/directory/alias. Choose an
external export directory, outside the open project and the private application
state parent (including the configured host alias); exporting cannot create or
replace a project source, settings, history or recovery file. Reject unsupported
device/UNC/ADS/traversal names; never overwrite any existing name.

For new issuance, validate the exact D1 row/series/reply/core selection, IDs,
retained alternatives and canonical bounded packet before optional source
sampling. Only a separately explicit subset of referenced paths is sampled
through the C1 pinned source and charged literal/proof budget, at most 8 MiB/path
and 64 MiB aggregate work, with dirty original and pending recovery protection.
Only an exact selected version and unique range produce the supplied sample;
historical/unavailable/detached remains indicated in local preview. Preview
exposes exact portable content, omitted alternatives and local source status
including unsaved samples, without adding local-only metadata to packet bytes.
Sampling must not change a source tuple, packet or issued receipt. Explicit retry
instead selects an existing issued receipt, reconstructs its canonical original
packet even after row/reply edit/removal, and does **not** sample any original
source or assign a new ID. Cancel leaves the store and destination untouched.

Confirm consumes the exact preview; recheck actual pinned store/root, destination
parent and absent name, editor revision/main and live acceptance guard, re-sample
only the chosen paths with the same available source pins, and recompute the
deterministic plan with the same choices/IDs. Require equality of before/after
state, receipt, preview and encoded packet. Publish the checked issued receipt
first. Any metadata error/uncertainty must stop before the external file stage.
Reload the same pinned project/private location and exact proposed state; verify
its issued receipt reconstructs the identical bytes. Only then stage the bounded
packet in the chosen checked parent, recheck store and parent/absence, publish
exclusively using the existing no-replace rename primitive (directory-relative
on Linux/Android/Apple, exclusive on Windows), with no link/unlink fallback even
on unsupported filesystems/platforms, and read back the exact bytes through
the actual staged-file pin (not an arbitrary replacement). If the
verified receipt exists but the file step fails, keep it, distinguish no attempted
final publication from possible unverified publication, and report the selected
receipt/path for an explicit fresh retry. Report the known candidate stage
name (if created) as diagnostic only; it may still contain the packet or belong
to another process. External stage cleanup is disabled from creation; never
unlink an uncertain stage or final name. No blind overwrite, removal, retry or
reissue; an existing name needs a different selected path. Two files are not a
global transaction. The stage name can still be substituted by a noncooperating
process after identity check and before exclusive rename, including on Unix;
the actual file pin and bounded readback detect a mismatched final result.
A store or parent could also change after its final check. No stronger
cross-process CAS guarantee. Existing History/backup staging is unchanged.
No source/recovery writes, network, UI/CLI/MCP caller, auto-save/build or new
dependencies; C2/D3 still need explicit UI choice, privacy preview and
confirmation plus failure/retry presentation. Explicit lossy v1 and cross-series
copy remain separate choices, not implicit v2 behavior. Fifteen new synthetic
D2 tests pass within 92 focused exchange tests on Linux, including cancellation,
exact output/privacy with dirty source, unsafe destinations and stale identity,
receipt-first uncertainty, retry after removal without source reads, retained
variants, deterministic post-check substitution and post-rename old-name reuse,
atomic no-replace and retained candidate reporting. No native Windows/macOS or
GUI export claim.

### R2-3C2 explicit portable import runtime

Only clean Versioned local feedback offers **Import feedback…**. Its actual
pinned Manage snapshot is verified before the native file picker and transferred
to the checked import selection (not reopened as an independent store).
The controller compares in-memory project/session/epoch and live acceptance;
the typed pinned store determines versioned mode, with no redundant path-based
mode read before its identity check. The selection, options and final preview share a generation-keyed one-use runtime
slot; rendered dialogs contain display/choice copies, not handles. Dirty author
fields disable import; a stale result cannot discard fields or cross a mode or
project change. Closing, Escape, cancelling a picker/preview or switching the
project drops the actual pins. No automatic upgrade, raw fallback or retry.

For a v2 packet show the exact series ID; require explicit linking if new.
For strict v1 or bare-list packets, choose a linked series or explicitly create
a new one, then choose copy or associate for each new fingerprint. Candidate
labels distinguish exact, partial and removed rows, show stable local IDs and
the selected local content/decision; association preserves the local record and
the complete incoming variant. Known aliases are read-only replay associations.
Reusing the same legacy series is necessary for replay identity; no global author
identity is inferred. Incoming legacy decision fields are not local decisions.

Source sampling defaults to **none**. Only explicitly selected packet-referenced
paths are passed to C1, never arbitrary typed/imported paths as authority.
Show declared and sampled fingerprints, dirty/saved state, historical/changed/
detached, missing/unavailable, exact/ambiguous/invalid range, or not sampled
(metadata only). The final metadata preview separately shows new/link/receipt/
update/replay/held/protected/removed/association counts, incoming body/proposal/
replies and active/prior local records when applicable. Inactive versions remain
available, not silently substituted; no sample grants Jump or Apply authority.
Long paths are wrapped without changing identities, source/series/candidate lists
are paginated, detail and overall content scroll, footer remains separate.

Confirm consumes the preview, repeating the exact C1 store/root/packet/source
identity, revision, evidence and deterministic plan checks; stale or uncertain
results report the error and require a fresh selection, never blind retry.
Publication changes only the private review envelope, not packet bytes, source
files/buffers, recovery checkpoints/drafts or another project. It does not save, re-anchor, compile,
or make a network request. Existing live acceptance exclusion and protected
decision invariant remain in force. Replay with unchanged state is reported as
such. C2 adds import only; D3 below adds the separate export flow.

Headless AccessKit tests exercise the actual Manage import action (synthetic
native-picker return only), explicit series/link/copy/associate, source opt-in,
Cancel/Escape, metadata Confirm and replay/retained conflict, dirty source
unchanged, protected legacy decision, stale packet/store/sample/project switch.
Unix synthetic replaced store/private parent tests verify no raw mode probe or
replacement-byte read before picker, preview or confirmation. Native picker,
platform filesystem/rename, keyboard/AT and DPI qualification remain open.

### R2-3D3 explicit outbound export runtime

A clean upgraded Versioned local feedback Manage view offers **Export feedback**.
Unsaved authored fields block the action (the existing defensive copy path also
preserves authored input if an action is stale). The nonclone actual versioned
Manage snapshot stays in a generation-keyed runtime slot throughout the options
and picker; transfer it into D2 instead of opening a second metadata authority.
The controller's project/epoch/revision and live acceptance/lifecycle checks
are in-memory, with no extra unpinned mode-file probe. Cancel, Escape, picker
cancel, stale results and project/session changes discard the exact handle.

Choose existing/new series (a new link is explicit) or an issued receipt to retry.
Choose each outgoing row individually: an unprotected unenrolled local row can
be explicitly enrolled with all its current replies, preserving its local IDs
and asserted source tuple. For an enrolled row select one retained core revision
explicitly and the individual reply identity/revision(s), default none; parent
replies must be included and the whole graph is checked by D1. A protected
unenrolled row, another series' row, or a removed row/reply is not eligible for
new issuance. A protected enrolled row's selected shared version may be sent,
never its local decision. No implicit cross-series copy, latest-version choice,
reply union, flattening or dropping local omissions. Optional previous exchange
is a selected known receipt in that series. Only requested referenced source
paths are sampled, default none; changing selected versions removes obsolete
opt-ins. D2/C1 guard the same source tuple/dirty original and recheck all evidence.
Detached/historical/unavailable remains such; sampling is not source authority.

A user-picked **new external .json name** is checked by D2 using the same actual
snapshot, pinned existing local parent and absent basename; project/private
trees and occupied/linked/unsafe names are refused. Preview exposes exact
portable packet bytes in bounded UTF-8 pages, IDs/lineage/fingerprints,
selected path/version/quote/body/proposal/reply and saved/unsaved/historical/
detached/unavailable status, explicitly assigned identities and ordered local
omitted core/reply/composition alternatives. Local-only association/tombstone
data stays local. Series/row/core/reply/path/receipt/omission lists are bounded
and paginated, details scroll, the confirmation footer is separate. Selected
feedback/relative paths/quotes/hashes may be private; no full source file,
private root, local decision, recovery, account/author/host metadata leaves
the machine. The user independently transfers the file; no network/send action.

Confirm consumes the one-use D2 preview and publishes/reloads a verified issued
receipt before attempting the separate exclusive file publication and readback.
Stale/uncertain metadata stops before file creation and requires reopen, never
automatic reissue. If the receipt was verified but the final filename was not
published or publication remains unverified, distinctly report those states,
the chosen location and diagnostic candidate stage path (not ownership).
Never delete or overwrite an uncertain stage/final entry. Explicit retry
reloads a fresh checked versioned store and the exact issued receipt, chooses
an explicitly selected currently absent external filename and shows a separate immutable-packet preview
and Confirm: same ID/bytes even after local changes/removal, no source sampling.
Retry requires an absent destination at confirmation; the original path is not
historically reserved if it is now absent. The two files are not a global transaction; preserve the D2 noncooperating
source-name race and native platform limitations. No automatic source save/edit,
recovery mutation, compilation, new dependency or permission.

Minimum regression coverage: actual Manage and picker-seam AccessKit choices,
cancel/confirm, explicitly selected core and reply version with omissions and
protected decisions, selected dirty source disclosure/no source mutation,
no-clobber/private/project/stale pinned store/destination/project switch,
receipt retained upon a synthetic external publication failure and explicit
same-ID retry. Native picker/keyboard/AT, platform rename/readback and DPI
qualification remain open. Explicit lossy v1 export from versioned state and
cross-series copy remain separate choices, not part of D3 or auto fallback.
Existing raw v1 mode remains guarded independently.

## 6. Explicit caps and threat check (implementation gate)

Initial limits are conservative, enforced before allocation/parse/commit and on encoded output. Existing store/export max 512 KiB; retain this cap for v2 portable JSON and local envelope including receipts, lineage and conflicts. A legacy store that cannot fit after ID migration remains unchanged. Max 500 distinct threads, 500 source-version tuples, 128 replies/thread and 2,000 replies across a packet; valid parent depth ≤8. Path ≤4 KiB UTF-8, ≤64 components; each body/quote/proposal/reply ≤12,000 Unicode scalars, nonblank bodies/nonempty quote; numeric offsets within 8 MiB source cap. Validate strings and graph before source reads, bound each checked source ≤8 MiB and aggregate comparison reads ≤64 MiB, read each referenced current path once per sample. No source archive or attachment payload, recursive unknown structure or unbounded diff; preview capped with explicit unavailable/too-large messages (never fake empty diff/counts). Max 4,000 version records (including conflicts), 1,024 issued/received receipts combined, 2,000 legacy aliases/tombstones combined, all within local byte cap. At capacity reject the whole plan without pruning unseen conflicts, replay receipts or user feedback; user can export/select smaller packets or make an explicitly approved archival/cleanup decision later. No partial “up to limit” merge.

| R2 threat question | Required behavior / synthetic test evidence |
|---|---|
| What is untrusted? | Chosen JSON, IDs/base/revision/parent, source manifest and metadata labels, legacy arrays, paths, proposal text, local file/tree/decision changes. Reject duplicate/unknown keys, bad versions, forged digest/ID reuse, malformed fields, invalid UTF-8/limits and reply cycles/foreign parents. |
| Can it get outside project/process/data? | Reject traversal, absolute/UNC/ADS/backslash/device aliases, ambiguous normalization, unindexed targets and same-path replacement root, symlink/reparse/FIFO, oversized file and unsafe state/export destination. Tests use temp project/outside dummy and root/parent/final swaps; no reading external source bytes, no filesystem traversal from imported paths. |
| Can data be lost or a secret leaked? | Preserve exact legacy backup/local decisions, conflict variants, parent links/replies/status, no silently pruned receipt or tombstone; re-import identical packet no new thread/reply; divergent status/reply, unknown/out-of-order base, changed source/disk conflict, missing version and repeated quote never overwrite or apply. Export preview reveals selected quote/proposal/path/fingerprint/unsaved status only, no source bundle, root, local IDs other than opaque exchange identities, recovery or credentials; no automatic file/source save/compile/network. |
| Which tests prove it? | Golden digest vectors (including JSON reorder), v1/object/bare string/index replies and repeated imports, migration backup/read-after-write/limit failures and malformed local decision, duplicate IDs and same-ID/different payload refusal, direct-base update vs divergent/unknown ancestor, distinct reply union/nesting, deleted-local tombstone replay, protected Pending/Accepted/Rejected with incoming status/replies, changed source/newline/BOM/Unicode range/overlapping quote/dirty conflict/pending recovery, stale preview store/root swapped, staged-write or sync/readback failure before/after commit, no source/dirty/recovery or other project mutation; headless preview/Cancel/Confirm and keyboard/AT, native Windows/macOS/Linux offline smoke. |

**Release decision:** the format design was R0; R2-1, R2-2, R2-3A, R2-3B1 and R2-3B2
provide the codec, checked local store/plans/adapter and opt-in local runtime.
C2 enables explicit import and legacy association/copy; D3 enables explicit
selected portable v2 export and exact receipt retry. Native offline round-trip,
platform picker/AT/DPI/rename QA remain outstanding. Optional cross-series copy
and explicit lossy versioned-to-v1 export are separate choices.
Independent review, normal full security gate, cargo-deny and human CODEOWNERS required;
any further dependency/manifest, primitive/pin, sandbox/permissions or network scope
is R3, separate human approval. SHA-256/entropy edges were approved and merged in a
distinct R3 PR; these R2 slices do not change dependencies.
