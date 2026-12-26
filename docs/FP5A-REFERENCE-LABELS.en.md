# FP5a — accurate Bibliography empty states (R1)

[Tiếng Việt](FP5A-REFERENCE-LABELS.vi.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md)

The existing Bibliography panel's empty action opened the RIS/CSL-JSON file
picker despite saying `.bib`, and its hint incorrectly placed DOI import in
File. A populated bibliography filtered to zero matches also showed the same
empty-bibliography message. This slice corrects those three labels only:

- No entries: **No bibliography entries yet**. For an actual `.bib` file,
  use File → Import → Import file; DOI import lives under Insert → References.
- Existing entries, no search matches: **No matching bibliography entries.**
  Try a different search or clear it.
- The existing **Import RIS/CSL-JSON…** button remains in both empty states,
  with exactly its prior picker/handler and enablement. No new route is added.

The machine-local reference library and Find references retain their existing
explicit entry points and dialogs. Opening either dialog is not an import or
provider request. The current Insert submenu, Typst/LaTeX predicates, 22 public
palette/JSON command IDs, sidebar layout and all other actions stay unchanged.

No new source write, metadata change, dependency, provider, network request,
preference or automatic import/Save/Compile is introduced. The legacy
DOI/Zotero/discovery/RIS add semantics are **not** hardened here: changing
request ownership/cancellation, checked target selection or insertion and
manual-save behavior requires a separate approved R2. Local Git and Review
workflow changes are likewise outside this PR.

Regression: the actual compact Code workspace at 900×600 exercises EN/VI,
light/dark, no entries and populated-to-filtered-zero states. The regression
uses real AccessKit rail/field/button actions and Escape to open/cancel the
existing reference-library and discovery dialogs. The native import picker and
provider request buttons are not activated. It checks the localized CTA and
hint, preserved source buffers/revision, settings, recovery and disposable
project/private fixture bytes, and absence of provider/build jobs. Synthetic
UI evidence does not certify native device AT/IME, compositor or picker behavior.

Actual result on source/test commit `adbc171d2d00183ff1d3e8fd3969f2c55be87708`:
1/1 test passed, 8/8 cases, 16/16 real dialog opens and independent Escape
press/release closes. Each case checks that the CTA is enabled, has its full
accessible name and bounds within the viewport; it does not claim raster/font
paint or native AT acceptance. The exact test ran offline in a private home,
without network or GPU, and exited 0. Targeted log SHA-256:
`cf1cdba0a340aa76a8e8cd9b3b0be75d44e6420457528df18f52048b26def8ab`.
Earlier test-only attempts corrected a private-field assertion and an invalid
unreleased Escape across modal transitions; the production change was unchanged.
UI ratchet, i18n, formatting and diff checks passed; the independent review, full
local security gate and CI remain separate merge gates.

Rollback: revert this label-only PR; no migration or user-data cleanup needed.
