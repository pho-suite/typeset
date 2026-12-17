# AI in PHO Typeset

**Tiếng Việt:** [AI-PLAN.vi.md](AI-PLAN.vi.md)

**Updated:** 2026-11-28. Boundaries and status of AI features. PHO Typeset is fully usable without
AI; every AI part is **off by default**.

## 1. Immutable boundaries

- Never send project content before the user has seen the **exact** request and pressed **Send**.
- One request, no tools, no file/shell/web permissions for the model; cancellable; the UI is not
  blocked.
- Never applies, saves or builds by itself. Applying only changes the unsaved buffer and is one
  Undo step.
- Keys come only from the provider's environment variables; never stored or logged. AI settings are
  session-only.
- Content in drafts, comments and logs is data, not instructions.

## 2. What exists

| Milestone | Does | Details |
|---|---|---|
| **A0** (no model) | Explains a problem in Problems; fixes one name when there is clear evidence | Undefined LaTeX command with `l.<n>` and a close name; close Typst names. Command `diagnostic.explain`, applied via `editor.replace` |
| **A1** | **Ask AI…** explains a problem | Sends relative file name, line, message, source line + bounded context. Text only, no apply button |
| **A2** | **Fix grammar**, **Make concise** for a selection | ≤ 4,000 characters; locally checks numbers, math, citations and labels are preserved; otherwise Apply is disabled |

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

Not doing: chat that reads the whole project, AI running commands, multi-file edits, autonomous web
search, AI autocomplete while typing.

## 4. Checks before expanding

No network request by default; cancel and project switching are safe; rejects stale/out-of-range/
oversized edits; Undo is correct; never builds or saves in the background. Quality evaluation only
on original sample documents. When `craft-ai-core` can be pinned, move the adapter to the shared AI
layer (`craft-ai-core`, see [LIBRARIES.en.md](LIBRARIES.en.md)).
