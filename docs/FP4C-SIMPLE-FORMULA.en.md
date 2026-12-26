# FP4c — checked simple display-formula preparation (R2)

[Tiếng Việt](FP4C-SIMPLE-FORMULA.vi.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [Secure SDLC](SECURE-SDLC.en.md)

**Scope approved 26 December 2026; preparation only.** Base main
6527292ecea2e888c7c42ebf1adc8ab0ad4b359c. Existing Equation Designer inserts a
new equation; the older structures helper enumerates multiple math kinds,
checks balanced braces/some delimiters, trims edits and compares one old
body, not the exact document. Neither is a safe authority for editing an
existing Visual fold. This slice adds only a pure private test module,
simple_formula.rs, under #[cfg(test)]. It does not change either legacy
path or enable a runtime/UI/JSON/MCP command.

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
  well-delimited literal spans are not candidates; literal listings cannot
  carry options (minted may carry a simple language argument), alltt is
  refused. Inspect skipped math control words against a broader read-only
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

Before runtime, reuse the accepted FP4a shared typed document/transaction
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
No new automatic save, compile, preview, permission, file IO or network
request. Unrelated documents retain their normal configured behavior; do
not enable autosave or trusted preview implicitly. No renderer, dependency,
schema, privilege, API, UI or persistence change in this preparation.

Future actual UI acceptance: one supported fold edit with named pointer,
Enter and AccessKit route, EN/VI compact/wide light/dark; exact bytes and
unchanged disk with autosave disabled; cancel/Escape/Undo, stale/no-op and
ownership rejection; Code fallback and unchanged existing Insert Equation
route, normal PDF lifecycle. Native IME/AT and three-OS acceptance separate.

## Pure evidence, not runtime completion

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
warnings, not a workspace Clippy result. Workspace test, strict Clippy, full
security gate, independent review, CI and FP4a/runtime integration remain
required. Rollback is reverting this test/docs slice, with no state migration.
