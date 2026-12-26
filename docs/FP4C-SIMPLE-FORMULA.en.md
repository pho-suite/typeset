# FP4c — checked simple display-formula edit (R2)

[Tiếng Việt](FP4C-SIMPLE-FORMULA.vi.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [Secure SDLC](SECURE-SDLC.en.md)

**Scope approved 26 December 2026.** Historical pure preparation base
6527292ecea2e888c7c42ebf1adc8ab0ad4b359c. Existing Equation Designer inserts a
new equation; the older structures helper enumerates multiple math kinds,
checks balanced braces/some delimiters, trims edits and compares one old
body, not the exact document. Neither is a safe authority for editing an
existing Visual fold. The original pure test-only planner is retained and now consumed by the
checked source-only Visual boundary. Neither legacy insertion/structures
route changes. No new JSON/CLI/MCP command or compiler is introduced.

## Narrow editable grammar

- LaTeX input only (explicit test mode; not inferred from content). Exactly one
  simple expression on one physical line of a standalone unstarred equation
  or bracket display. Support an entire standalone display on one line, or
  separate delimiter lines with optional blank/comment lines. Numbered
  equation permits one separate following literal label (ASCII letters,
  digits, colon, dot, underscore, hyphen). Inline math, double-dollar display,
  starred/other math environments, nested/inline display, multi-line bodies,
  optional/duplicate/complex labels, Typst and unsupported formulas are
  never editable here.
- Expression tokens are ASCII letters, integer or digits-dot-digits
  numbers, + - = < > / *, balanced nonempty braces and parentheses,
  juxtaposition, and at most one subscript and superscript per atom. Scripts
  are a single atom/single digit or a nonempty brace group; multi-digit
  unbraced scripts are refused. Only the exact math_word control-word list
  is admitted: selected Greek/symbol/function names and binary/sign
  operators, plus frac with two brace arguments and sqrt with one. No
  arbitrary commands, control-symbol escapes, text mode, row/alignment
  separators, comments, newline, raw Unicode math or leading/trailing
  horizontal padding in the edited field. This is a deliberately small
  token grammar, not a computer algebra system or TeX semantic verifier.
- Existing indentation, line endings, delimiters, literal label, comments
  including trailing expression comments, and every other source byte
  remain unchanged. Locate candidates with the existing lexer, verify the
  current enclosing context and exact display range, never
  search a duplicated formula string. The pure one-use plan compares the
  entire reviewed source and lexes/validates the actual candidate splice,
  matching its original start, expected end/body range and new expression.
  A stale edit or stale no-op is refused; an identical expression returns
  no replacement.
- Explicit bounded lexical source context: at most 256 KiB source, 256
  potential math/environment/literal starts and 2,048 backslashes; at most
  128 candidates, 16 KiB per display, 4 KiB per expression, 1,024 expression
  tokens, nesting depth 8, outer argument scan 4 KiB and label 256 bytes.
  Recognize only explicitly known outer commands/environments. Required
  arguments must be physically braced on one line; unknown controls,
  explicit grouping/terminators, definitions, conditionals, catcode changes,
  raw TeX ^^ preprocessing (even in comments), bare CR/control characters
  and ambiguous/unbalanced contexts fail closed. An explicit document
  wrapper must be unique and top-level; only its body is eligible. A
  top-level included fragment with no wrapper is allowed. Comments and
  well-delimited literal spans are not candidates; the runtime narrows literal handling to the shared checked complete
  inline verb or ordinary own-line verbatim/verbatim* only. Minted,
  lstlisting, alltt and other opaque/package forms are refused. Inspect skipped math control words against a broader read-only
  list, rejecting arbitrary active commands instead of relying on a hidden
  token. Strip its exact outer wrapper before inspecting arguments: known
  frac/sqrt, label/text/style/tag/brace commands require bounded braced
  arguments, scripts require complete arguments, and left/right must take
  explicit paired delimiters. Inner array/subarray/alignedat require simple
  column/count arguments; outer tabular/tabular*/minipage require bounded
  same-line column specifications or literal widths (and at most a simple
  optional position). Missing/partial arguments and raw active #/$ within
  skipped math fail closed; complete read-only neighbors remain untouched.
  Comment text cannot close a live brace/environment.
- The lexical checks are intentionally conservative and may reject an entire
  document containing unknown commands, complicated arguments, literal
  options, unsupported math controls, or unmatched contexts. No assertion
  about arbitrary installed packages, class definitions, macro semantics or
  external includes is made. Code remains the lossless fallback; this is
  not a security boundary for running TeX.

## Transaction gate and acceptance

The runtime reuses the accepted FP4a shared typed document/transaction
guard, not an independent authority based on this parser. Confirm trusted
project root/session and open epoch, active LaTeX document identity/path,
revision, exact reviewed source and range, one-use grant, no pending drafts
or conflicting work. Reject stale, replayed, switched, reopened, identical
bytes in another document and unsupported targets. Explicit Apply makes one
checked unsaved edit through the common Undo/refresh rules and target-specific
manual-save exclusion. Even when ordinary autosave/build-on-save is enabled,
the edited target remains held out until explicit Save. Explicit Undo must
restore the previous exclusion, exact bytes and dirty state under the common
validated transaction. Cancel/no-op/reject does not dirty or consume Undo.
No new automatic source/PDF publication, compile, preview, permission or
network request. The shared explicit checked source pin reads the active
source; existing comment-anchor relocation and recovery draft checkpoint
remain the established safety mechanisms. Unrelated documents retain their normal configured behavior; do
not enable autosave or trusted preview implicitly. No renderer, dependency,
schema, privilege, external API or persistence change; the scoped Visual
action and hold are the only new user-facing routes.

Synthetic UI acceptance: one supported fold edit with named pointer,
Enter and AccessKit route, EN/VI compact/wide light/dark; exact bytes and
unchanged disk with autosave disabled; cancel/Escape/Undo, stale/no-op and
ownership rejection; Code fallback and unchanged existing Insert Equation
route, normal PDF lifecycle. Native IME/AT and three-OS acceptance separate.

## Scoped Visual runtime

- Only a current direct supported display fold whose **raw physical line
  extent** exactly matches a unique engine candidate receives Edit equation.
  The extent includes indentation/trailing comment/CR and excludes final LF;
  the whole formula and payload byte ranges remain independently exact.
  Rendered formula text, ordinal and comment-stripped projection never
  authorize a target. Raw active dollar/hash, malformed literal/unknown
  controls, non-own-line document wrappers and depth mismatches fail closed.
  A bounded reviewed math-neighbor grammar is checked, not TeX semantics.
- The internal Rust adapter uses the shared source/disk pin, revision and
  activation, and one-use formula grant; stale/canceled/replayed input is
  refused. The modal has a non-recycled view identity and a per-draft
  nonwrapping action epoch (including A→B→A) so old pointer/accessibility
  actions cannot apply a different draft. A stale same-key replacement
  Cancel cannot revoke a newer live grant; genuine dismissal or mode loss
  revokes it. The modal has no live render or external route. Apply validates the entire prospective exact source replacement
  before one buffer-only checked transaction; no-op/rejection preserves
  prior Undo. Dedicated Undo checks its exact formula receipt and restores
  prior dirty state/bytes and the prior app autosave exclusion; generic Undo
  cannot bypass it.
- Apply **and Undo**, including clean Undo, synchronously hold the affected
  document's equation preview separately from dirty/autosave state. Existing
  caret/Visual Math work is canceled, unwanted/queued Math is suppressed,
  cached formula galleys are invalidated before the next paint, and no new
  math inputs/macros are read or Math worker requested while held. A text
  placeholder explains the hold. Same-source Code/Visual, hide/show, tab
  changes and edits do not release it; rename follows the path, deletion and
  genuine project reopen clear it. Only a successful verified **dirty
  explicit Save of that requested path** releases the hold; clean/no-op,
  partial/unrelated Save does not. Clean Undo therefore remains preview-held
  until genuine project reopen or a later verified dirty explicit Save.
  The separate existing recovery checkpoint may still retain a safe draft;
  it does not publish the document/PDF. Unrelated documents' normal trusted
  previews, graphics, pre-existing Insert Equation Designer, global
  preferences and explicit Compile trust stay unchanged.
- Synthetic acceptance covers exact duplicate raw fold selection with CRLF
  and Unicode before it, named pointer/AccessKit/keyboard and draft epochs
  in eight EN/VI, compact/wide, light/dark profiles and a separate actual
  multiline numbered equation with label/comment preservation, Cancel/Escape, one exact
  Apply and Undo, source disk/PDF unchanged before Save, stale and unsupported
  source/context, prior dirty/hold, explicit Save retirement. A fake cached
  math image/worker tests first held paint under trusted settings; a guard
  refuses any actual macro-input/TeX start in that synthetic test. Native
  platform/IME/AT and arbitrary installed TeX semantics remain separate.
  Revert code/docs for rollback; no persistence or schema migration.

## Historical pure evidence (before runtime integration)

Final source/test 94d8b911648c3c76f87babf4d995f934a330676f tested with exact
simple_formula.rs and existing tex_lexer.rs in a standalone Rust test
harness inside an offline masked-home/network/user namespace, private
HOME/TMP/XDG/DBUS, read-only checkout, no user source/TeX compiler/network/GPU.
14 passed, 0 failed (12 formula tests and 2 existing lexer tests), status 0.
Raw log dot-fp4c-94d8b91-pure.log SHA-256
8aadf9eb6adc618e05b75702a4b4e50aa1a78708f074ba6958953929f973a35a.
Independent review identified incomplete arguments in skipped math and
outer tabular/minipage. Test-only red 5ccda20 reproduced 17 malformed math
and 5 malformed outer forms incorrectly admitted, 12 passed / 2 failed,
status 101. Raw log dot-fp4c-5ccda20-pure.log SHA-256
641f3c261920c452cb4973502418cbda5e469576c47522aa1f8dc73c3cdc8cae.
The final source refuses all 22 cases and retains 8 complete read-only
neighbors. The previous source abd199d passed 11/11.
Earlier source 3ab5168 passed 10/10; the tighter argument/literal/context
guard at 835fa66 produced 10 passes and one old oracle failure (it expected
an empty result instead of a conservative error for multiline outer
arguments); the final oracle requires rejection for those cases and still
requires empty successful scans for inert literals, comments and ordinary
nested syntax. Unused lexer items in the standalone harness are expected
warnings, not a workspace Clippy result. These historical pure counts are not a verdict on the new runtime; exact
workspace tests, strict Clippy, security gate, independent review and CI
are required for this slice.
