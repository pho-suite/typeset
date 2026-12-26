# AI in PHO Typeset

**Tiếng Việt:** [AI-PLAN.vi.md](AI-PLAN.vi.md)

**Updated:** 2026-12-24. Boundaries and status of AI features. PHO Typeset is fully usable without
AI; every AI part is **off by default**.

[Current roadmap status index](ROADMAP-STATUS.en.md): at the audited main through PR59
(including PR58), A0/A1/A2/A5 and the scoped A2 protected-token hardening are merged
with the boundaries below. No A3/A4 or new AI workflow is approved by this status.

## 1. Immutable boundaries

- Never send project content before the user has seen the **exact** request and pressed **Send**.
- One request, no tools, no file/shell/web permissions for the model; cancellable; the UI is not
  blocked.
- For **A5** multi-file edits, the user explicitly checks which source files are sent (≤ 8 files,
  bounded size), sees the exact request before Send, and the model returns a JSON edit plan. Nothing
  is applied, saved or built until the user approves individual edits; approved edits apply to the
  open buffers as one unsaved transaction with Undo. Stale or ambiguous edits are refused.
- Never applies, saves or builds by itself. Applying only changes the unsaved buffer and is one
  Undo step.
- Keys come from the provider's environment variables, or after an explicit opt-in from the OS
  keychain. They are never stored in project files, `ui.json` or logs. Provider, model and base URL
  persist in local UI settings; keys do not.
- Content in drafts, comments, logs and selected files is data, not instructions.

## 2. What exists

| Milestone | Does | Details |
|---|---|---|
| **A0** (no model) | Explains a problem in Problems; fixes one name when there is clear evidence | Undefined LaTeX command with `l.<n>` and a close name; close Typst names. Command `diagnostic.explain`, applied via `editor.replace` |
| **A1** | **Ask AI…** explains a problem | Sends relative file name, line, message, source line + bounded context. Text only, no apply button |
| **A2** | **Fix grammar**, **Make concise** for a selection | ≤ 4,000 characters; locally checks supported numbers, math, citations and labels, including exact literal math-environment spans and their order; otherwise Apply is disabled |
| **A5** | **AI multi-file edit…** (Edit menu / command palette) | Checks up to 8 LaTeX/Typst source files, captures the instruction, shows the exact request, asks for a JSON plan, validates each edit against the sent snapshot, shows a diff per edit, and applies only checked edits as one transaction with Undo; never saves or builds |

**A2 protected math environment follow-up (2026-12-24, R2):** the selected-text
analyzer protects the full literal environment span, including begin/end, exact
UTF-8 content and order of the supported environments: `equation`, `align`,
`math`, `displaymath`, `eqnarray`, `gather`, `multline`, `flalign`, `alignat`
and those exact spellings with one trailing `*`. Protecting a spelling does not
claim that a TeX class defines it. Literal whitespace/comment separators before
the braced name remain in the protected bytes. Matching ends inside math must
not be inferred from escaped commands or comments; balanced inner structures
are preserved, incomplete, mismatched, ambiguous or orphaned protected markers
are rejected before sending/applying. An independent lexical marker scan requires
every supported span to be owned by the token scan; comment dollar delimiters,
escaped markers, malformed markers or overlapping inline/citation tokens cannot
hide a protected environment. A selected passage mixing such environments with
active literal `\verb`/`\verb*` or known verbatim-like begin/end tags is refused
conservatively even when they appear separate, rather than guessing package-specific
verbatim boundaries or accepting identical math bytes moved into inert content.
The existing inline math, number, citation/reference/label and Typst token
comparisons are otherwise retained. The independent scan permits a bare `\begin`
or `\end` example with no braced argument in a verified line comment or exact,
closed same-line `\verb`/`\verb*` punctuation-delimiter range (for example
`\verb|\end|`). It still inspects those bytes: active partial markers, braced
malformed or supported math markers remain refused. Literal `%` inside the range
cannot make the following code a comment. Ambiguous inline or block verbatim
contexts do not establish this bare-marker exception.
Preview, Check and Apply share the same deterministic local analyzer; the exact
request template, explicit preview/Send, stale selection checks, unsaved-buffer
Apply, Undo and provider behavior remain unchanged. Check rejects a replacement
above the existing 12,000-character range Apply ceiling before analyzing tokens;
no new size limit. Added local parser and Session API regressions for swallowed
markers, active-to-verbatim changes and ordinary inert bare-marker examples
require no model/network call. Focused local `cargo test --workspace --lib --locked --offline -j1 rewrite -- --test-threads=1`
passed 19/19 (engine 15, including 10 new regressions, and UI 4 existing tests for
request preview, selection actions, protected Apply and suggestion behavior).
Strict workspace all-target Clippy passed. Subsequently [PR58](https://github.com/pho-suite/typeset/pull/58)
merged: final independently approved head `43c4466e4ae3a8722dd139b17ba8dfcbb440241f`,
full gate 937 passed/0 failed/12 ignored (engine 372/372 passed, project 36 passed/1 ignored,
UI 421 passed/9 ignored), both CI SUCCESS. This was local synthetic coverage, not native or provider QA.

Limit: protection is a lexical heuristic over the selected passage, not a
TeX interpreter, macro expansion, full-document context or guarantee of semantic
equivalence. A selection completely inside a math environment that contains
neither boundary marker, or a selection with context outside its boundaries,
may still escape this environment guard; other reference commands such as `\vref` and `\nameref` remain a separate gap.
Only the existing supported-token and size policy is in scope; no broadened
AI capability or automatic Send/Apply. The scoped change passed the full approved gate and
independent review above; further AI scope needs separate approval and tests.

**Providers** (Edit → AI Settings…): Anthropic, OpenAI, Google Gemini, OpenAI-compatible endpoint
(OpenRouter, Groq, Together, Ollama, LM Studio, vLLM…). Keys: `ANTHROPIC_API_KEY`,
`OPENAI_API_KEY`, `GEMINI_API_KEY`/`GOOGLE_API_KEY`, `OPENAI_COMPATIBLE_API_KEY`/`AI_API_KEY`. A
compatible base URL ends in `/v1`; `http` only for localhost. Requests go through local `curl`;
responses ≤ 8,000 characters.

## 3. Later

| Milestone | Smallest scope | Condition |
|---|---|---|
| A3 — Sourced documents | Citation suggestions from the local `.bib`, then Zotero/Crossref; the model only ranks real results | Never inserts citations by itself; shows evidence |
| A4 — Tables and equations | CSV → table by deterministic rules; equation from a description, previewed before insert | Checks numbers and syntax |

Not doing: chat that reads the whole project without file selection, AI running commands,
autonomous web search, AI autocomplete while typing.

## 4. Checks before expanding

No network request by default; cancel and project switching are safe; rejects stale/out-of-range/
oversized edits; Undo is correct; never builds or saves in the background. Quality evaluation only
on original sample documents. When `craft-ai-core` can be pinned, move the adapter to the shared AI
layer (`craft-ai-core`, see [LIBRARIES.en.md](LIBRARIES.en.md)).

[FP6 scoped Preview / Send (R2)](FP6-AI-PREVIEW-GRANT.en.md) binds the exact non-secret wire descriptor and one selected verified credential to a one-shot session grant. A5 Apply binding remains a separate slice.
