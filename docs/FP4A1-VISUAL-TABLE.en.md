# FP4a-1 — contextual Visual table cells (R2)

Scope: after FP4a-0, show one compact **Edit table cells** control for each
eligible live closed LaTeX table fold. Existing Code/Visual, rounded separate
panes, global Table cells and its legacy raw commands remain unchanged. No new
externally routable command, MCP, JSON, dependency, provider, network permission,
source publication or compiler execution.

- Only standalone unstarred literal `tabular` with 1–8 rows × 1–8 columns,
  rectangular scanner cells, simple l/c/r/vertical-rule spec, unique exact
  UTF-8 ranges and checked outer rules. Unsupported headers, merged/nested/
  ragged/starred tables, math, literal/comment-hidden contexts, non-direct
  arguments, unknown controls/environments and ambiguous source stay in Code.
- The pure internal app–engine adapter uses the shared lexer and table scanner;
  bounded source (256 KiB, 2,048 backslashes, 256 begin/end starts, 4 KiB
  argument line). Direct context is a top-level fragment or a document body,
  optionally within an ordinary table float. The conservative known-control
  allowlist and complete arguments may hide actions in more complex documents.
  Only complete inline \verb with a nonletter/nonspace delimiter and exact
  standalone ordinary verbatim/verbatim* without options are treated as inert;
  package listing environments and ambiguous opaque math fail closed.
  This is lexical eligibility, not a TeX macro evaluator/sandbox.
- Raw original folded first/last line byte boundaries must match a single engine
  extent, never a rendered text string, table ordinal or cooked row. The action
  identity is bound to active file, activation epoch, revision, digest and
  selection generation. Normal table clicks still behave as before. Opening a
  control reads no user data beyond the existing checked active-source stamp;
  render-time detection is pure, cached with the Visual scan and does no disk I/O.
- The existing Table cells modal is scoped to that one table. Only SetCell and
  dedicated Undo are available, not paste/structure/alignment/rules. Pure
  prospective validation verifies the actual existing SetCell splice still
  produces the same eligible table before calling the FP4a-0 checked Apply.
  Reopen the updated exact extent; store prior/after scope with the ordinary
  receipt and Undo only that scoped transaction. No fallback to another table.
  Preserve source/disk checks, exact undo/dirty state, recovery and manual Save
  hold. No-op/cancel/stale/unsupported action causes no mutation.
- QA: two identical rendered tables with distinct Unicode-preceded source
  ranges, pointer and AccessKit activation and focus, EN/VI × compact/wide ×
  light/dark, exact single-buffer change and Undo, no source/PDF publication.
  Stale selection/activation/revision/disk replacement, unsupported folds and
  Code/Typst absence. Synthetic headless interaction evidence is not native
  accessibility, IME or physical display acceptance.

Rollback: revert this PR as a unit; preserve FP4a-0 checked table boundary and
never delete or revert explicitly saved source or pending recovery drafts.
