# Feature and product names

**Updated:** 2026-12-17. This file records the naming check from
[`standards/naming.md`](https://github.com/storytold/craft-contrib/blob/main/standards/naming.md)
for names this project uses. It is a record of a check, not legal advice.

## PHO Typeset (display name)

- **Date:** 2026-12-17
- **Decision:** use **PHO Typeset** as the display name and `pho-typeset` as the technical id:
  **PHO** = Productivity – Human-AI Collaboration – Openness, **Typeset** = the app. Technical ids:
  crate names, the `pho-typeset` / `pho-typeset-cli` binaries, the `ai.storyteller.pho-typeset` app
  id, `pho-typeset.toml`, the window title and the per-user state/recovery directories. This is a
  breaking rename of configs, drafts and package names; legacy `pho-typeset` files are not read.
- **Why:** "Typeset" is an ordinary descriptive verb for what the app does with both LaTeX and
  Typst, so the name does not privilege one format. "PHO" states the three principles of the
  project. Format names remain in compatibility statements ("opens LaTeX and Typst projects").
- **Rejected alternatives:** `LaTeXCraft` / `TypTexCraft` / `ManuscriptCraft` (name one format, two
  products, or a different product category).

### Search performed

- **Not yet performed for "PHO Typeset".** "PHO" is a common word and abbreviation, so a collision
  is likely; do not present the name as cleared.
- **Open before a public release:** exact-phrase web search for "PHO Typeset" and "PHO"; owner
  trademark lists, USPTO / EUIPO eSearch / TMview and the WIPO Global Brand Database for both
  marks; and a check that upstream `craft-*` package names from `storytold/craft-libs` appear only
  as dependency aliases and attribution (`NOTICE`, `ATTRIBUTION.md`).
- **Where used:** window title, About, welcome screen, README, docs, CLI help, samples, packaging
  metadata, attribution and notices.

## Format names

LaTeX and Typst are the user's formats. Use their names in descriptions, file filters, help and
compatibility statements, not as our feature's name. "LaTeX" and "Typst" remain in technical
crate names, file extensions and existing stored ids.
