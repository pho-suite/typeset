# M1b-2 — Compact Insert, View, Format and Help (R1 candidate)

[Tiếng Việt](M1B-OTHER-MENUS.vi.md) · [File/Edit](M1B-FILE-EDIT.en.md) · [Historical before](VUX0B-ROOT-MENU.en.md) · [Command ledger](OVERLEAF-MENU-LEDGER.en.md)

**Scope:** keep the six roots, rounded separated panes, logo palette and all existing leaf actions/shortcuts. This child of M1b-1 has no changes to File/Edit dispatch, Dashboard, top Layout, editor/PDF toolbar or the 22 public catalog IDs. No new dependencies, providers, permissions, or commands.

| Root | Direct actions | One-level groups |
|---|---|---|
| Insert (LaTeX, 17 leaves) | Citation…, Link, Cross reference, Snippets…, Symbol… | References: Refresh bibliography, Find references…, Import DOI…, Import from Zotero…, Import bibliography file…; Math: Math, Equation, Equation designer…; Figure & Table: Figure, Table, Figure designer…, Table designer… |
| Insert (Typst, 11 leaves) | Math, Link, Cross reference, Figure, Table, Equation, Snippets… | References: discovery and three imports (no Refresh bibliography) |
| View | Command palette…, Vim keys, Present | Language (two self-names); Theme (System/Light/Dark); Editor tools (Symbol info, Table cells…, Headings…, Go to definition, semantic Find references); Review (Review comments, Comments…); Layout (the existing shared top Layout handler); PDF zoom & navigation (Zoom in, Zoom out, Fit width, Jump PDF to cursor) |
| Format (15 LaTeX / 12 Typst leaves) | Bold, Italics, Bullet list, Numbered list, Increase indentation, Decrease indentation | Styles (Normal through Subparagraph); Alignment (LaTeX-only Center, Flush left, Flush right) |
| Help (4 leaves) | Install compilers…, MCP server…, Keyboard shortcuts, About PHO Typeset | None |

Actual View leaves: 28 non-Typst / 27 Typst with a project and eligible integrated chrome; closing the active document retains the project and preserves the disabled document predicates. No-project and ineligible title-bar states retain the actual conditional rendering. Semantic Find references is distinct from References discovery. Citation still requires an active document and bibliography entries; reference import/discovery still require a project; the quick Insert actions remain visibly enabled with their existing document guards. Figure Designer still requires a project; Equation Designer preview still requires build trust. Format categories are navigation-only even without an active document; every editing leaf remains disabled. Present still needs decoded pages; zoom follows the unchanged palette PDF predicate; SyncTeX still requires current verified PDF and its existing handler guard. Review/Manage follows the same project and pending-feedback/versioned protections. Language names are measured in their own language; Theme, Layout and Vim changes remain immediate, not new Settings drafts.

## Verification plan (execution pending)

- Extend the actual 28-case LaTeX + 4 Typst/no-active six-root matrix, 900×480 narrow tests, and one synthetic no-project/no-native-chrome case. Count all leaves exactly once, check enabled/disabled predicates, category and leaf paint room, actual clipped hit geometry, child bounds and native Left/Right/Escape focus with a stationary pointer; verify the actual live focus owner as well as accessibility focus.
- Preserve the existing root menu pointer/AT palette, File/Edit, PDF Find and safe open/cancel tests. Exercise actual DOI menu opener/cancel (no fetch), View Layout action and restore via separate top Layout, Styles pointer and keyboard edits in both languages/formats with one Undo, and disabled Styles activation without a project. Check source bytes, PDF identity, trust/permissions and dialog state. No actual provider request, native picker, install or compile.
- Repeat the original 24 root raster captures on the actual integrated base and candidate. Explicitly capture 44 child-menu states (four locale/theme/viewport combinations × 11 categories) in separate fresh private output, no golden regeneration. No substitution of the historical VUX-0b2b evidence with current branch captures. Run full exact security gate, independent review and both CI checks before merge.

This plan is not a passing test result or native keyboard/AT/IME/window-manager acceptance.
