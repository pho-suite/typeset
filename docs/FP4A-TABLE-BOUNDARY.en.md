# FP4a-0 — checked structured table boundary (R2)

Scope: harden existing Table cells actions only; the next FP4a-1 visual interaction
is a separate review and PR. Existing Code/Visual, menus, rounded separated panes,
legacy command IDs and normal row/column/alignment/rule APIs remain. No dependency,
network/provider access, automatic source publication or build, new MCP/public ID,
or replacement full-LaTeX parser is introduced.

## Four threat checks

1. **Range/structure integrity.** A current scanner-issued unique cell start,
   exact end, row/column/table and original UTF-8 bytes are required. Raw
   set/paste reject newline, unescaped alignment/comment, row endings, structural
   commands, ambiguous ranges, invalid braces and unsupported arguments; a
   complete re-scan must preserve table count, extent, shape, other cell text
   and other tables. A complete checked single-line header is mandatory, and only outer lexical own-line rules are converted. Structural output is also bounded. Unchanged source outside exact splices is retained. This is
   lexical, not a TeX macro sandbox; arbitrary TeX still uses existing explicit
   trust/build barriers. Unsupported syntax stays in Code.
2. **Stale/mismatched context.** Modal actions carry the session activation epoch,
   canonical indexed file and root pin, revision and source/disk digests and
   checked regular file identity. Switching A→B→A, replacing a same-offset
   document, opening a different project/session, external source substitution
   or source edits cause visible refusal. The scoped raw commands intentionally
   address the *current* live document; no stale GUI offset-only route remains.
3. **Failure/undo/recovery.** Validation precedes mutation. Cancel, refusal and
   no-op retain bytes, dirty state, revision and prior transaction. Real edits
   produce a single buffer transaction and ordinary recovery checkpoint; the
   existing manual-save exclusion prevents delayed autosave/build on the edited
   source. Explicit Undo validates current stamp, transaction, revision and disk
   identity, restores exact previous text and dirty state, and refuses after a
   later edit/save/switch. Generic Undo cannot bypass the checked receipt; raw
   legacy table commands retain their generic Undo behavior. Pending review/reference/recovery and active build
   conflicts fail closed. Legacy anchors continue only for real changes;
   versioned feedback is not rebound.
4. **Scope/resource isolation.** Read only the checked indexed active TeX source
   with the existing bounded no-follow file boundary; bounded cell/document
   lengths, no unrelated saved-index reads on Apply/Undo, no external asset/network access, no compile evaluation, no new
   privileges. Existing explicit Save/Build routes remain separate. No full
   round-trip inference for unsupported TeX or Typst; do not infer compositor,
   native IME, AT or Windows/macOS acceptance from local synthetic UI tests.

## Test/acceptance and rollback

Engine and existing modal tests: forged prose/zero-width/partial ranges, escaped
valid formatting and Unicode, structural payloads in one cell and ragged paste,
non-string paste, no-op/cancel, stale A→B→A and same-offset other document,
other session and changed disk, exact before/after bytes and undo, pending
manual Save with autosave tick, existing alignment/rules and table operation
regressions. Full local security gate and independent review/CI gate remain
required before merge. Native acceptance remains separate.

Rollback: revert this slice's commit as one unit (engine boundary, stamp, existing
modal routing, tests and translations). No migration or user-data cleanup required;
do not revert already explicitly saved source. Preserve any pending recovery draft
and inspect it via the normal restore/discard workflow; never delete it to roll back
the application. FP4a-1 depends on this boundary and must not be merged first.
