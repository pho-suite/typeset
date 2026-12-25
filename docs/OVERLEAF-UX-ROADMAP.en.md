# PHO Typeset — Overleaf-inspired UI/UX roadmap

**Vietnamese:** [OVERLEAF-UX-ROADMAP.vi.md](OVERLEAF-UX-ROADMAP.vi.md).
**Date:** 2026-12-24 · **Baseline:** main `79220b45ead88e756bd1d0503171b17aca9009dd` (PR22–46).
**Status:** visual plan; [VUX-1 logo palette/style](VUX1-STYLE-EVIDENCE.en.md) merged PR63, [VUX-0b1 editor evidence](VUX0B-EDITOR.en.md) merged PR64. Owner clarification 24 Dec 21:47–21:48: small refinements only; keep rounded, separated panes. [VUX-2a refined small change](VUX2A-REFINED.en.md) merged PR66 (`af024ab`; 48/48 matched captures, no golden updates); [VUX-0b2a toolbar baseline](VUX0B-TOOLBAR.en.md) merged PR68 (`d654d63`); [VUX-0b3b PDF Find observation](VUX0B3B-PDF-FIND.en.md) merged PR69 (`cae9c2e`), 12/12 clipped-field cases (not geometry acceptance); [VUX-0b3 PDF toolbar baseline](VUX0B3-PDF-TOOLBAR.en.md) local 28/28 actual controls and 36/36 synthetic PNGs on its recorded PR67 test source, full gate/merge pending. Compact Find correction merged in PR70 (`b54085b`); [adaptive editor toolbar](VUX2B1-TOOLBAR.en.md) merged in PR71 (`ed282eb`; 966 passed, 15 ignored). [Six-root-menu baseline](VUX0B-ROOT-MENU.en.md) merged PR72 (`796d441`); [Heading/More popup polish](VUX2B2-POPUPS.en.md) merged PR73 (`3da2b6e`); palette pointer fix PR74 (`d1ede6f`) and [File/Edit grouping](M1B-FILE-EDIT.en.md) PR75 (`f78151e`) merged. Zoom popup width/focus, remaining menu grouping, and native acceptance remain separate.

**Companion:** [Workflow and menu roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) maps the six observed menus to real local commands and proposed feature PRs. VUX-4 owns visual treatment; FP1 owns command routing.

[Current roadmap status index](ROADMAP-STATUS.en.md): the original capture/evidence baseline below is unchanged; merge status is kept separate.

**Merged VUX-0a evidence (PR62, main `de12f7d`):** see [synthetic workspace baseline](VUX0A-BASELINE.en.md) for the exact tested SHA, 32 PNGs, 24 compact geometry cases and limitations. The older reference/measurement below is historical; the remaining state matrix VUX-0b and native acceptance are still open. The earlier green/neutral proposals are superseded by the owner's latest logo-aligned violet/lavender direction; the separate VUX-1 PR owns the detailed palette/style, not VUX-0a.

## 1. Goal and evidence

Owner goal: make the writing workspace as familiar to Overleaf users as practical, including the
button hierarchy, proportions, menu density, focus/hover/selection and
interactions. Preserve the PHO name, logo, licensed icons, local-first workflow, native desktop
lifecycle and EN/VI accessibility. This supersedes the earlier layout-only *design goal*, not the
prohibition on copying source/assets/branding or on weakening a security boundary.
**Owner clarification (24 Dec, 19:54):** style equivalent to Overleaf, colours that suit the
existing Typeset logo. The observed Overleaf greens below remain historical reference evidence,
not the product palette. The earlier tentative green direction is superseded by the existing
PHO Typeset violet/lavender mark; never change the logo to suit a reference.

Inputs inspected locally: the 33 reference captures in `ChatGPTReview/overleaf-ui-2026-12-22/`
(2026-12-22, 1920×1080, predominantly light) and that folder's prior PLAN/CLASSIFICATION.
Compare the existing Typeset capture set `ChatGPTReview/workspace-egui-2026-12-24/`
(900/1366/1920) and synthetic rendered headless workspace evidence from the 2026-12-24
WORKSPACE-QA run (900×600, 1024×768, 1366×768, 1920×1080, light/dark). Those captures predate
some merged changes. A fresh synthetic capture on 24 Dec at 14:39 used the main UI from
79220b4 plus the separately reviewed ProjectStore lock-only candidate (no UI code change),
via the existing ignored `workspace_pictures` test. Eight actual rendered PNGs at the four
listed viewports in both themes were inspected; the test passed (1/1), fixture PDF adopted
unverified and source bytes unchanged, build untrusted/autosave off. This refreshed workspace
evidence, not a native desktop screenshot: synthetic viewport cannot establish native caption
visibility or OS behavior. P0 still needs the other matched synthetic states and fresh captures
for subsequent exact candidates before style changes. Never commit/reproduce the reference images, personal project
titles, account names, document content, URLs, or private local screenshots in the repo.
Compare equivalent synthetic UI states, exclude browser/OS frame and document-specific pixels.

The earlier 22 Dec PLAN focused on missing functionality. PR22–46 already delivered collapsible
Workspace, search options, Code/Visual semantic editor, Review and history, dashboard polish,
local References, feedback, PDF-fit anchoring, and integrated title bar. Do not reimplement those
flows or treat cloud-only controls as gaps. This is a separate visual/interaction pass.

### Reference observations (sampled from solid screenshot interiors, not web CSS)

| Role | Overleaf light sample | PHO light sample (fresh 1366 workspace) | Target direction |
|---|---|---|---|
| Compile / New project / selected mode | `#098842` | `#1B77D7` | brand-violet primary pill, white label in Light |
| White page/editor/menu | `#FFFFFF` | `#FFFFFF` | restrained white surfaces |
| PDF/workspace canvas | `#F4F5F6` | `#D6D6D6` PDF, `#F0F0F0` frame | lighter neutral, visible page |
| Selected tree/nav row | `#EAF6EF`, ink near `#195936` | `#CCCCCC`, blue icon | soft brand-tinted fill and independent selected marker |
| Mode track / dividers | `#E7E9EE` | neutral gray | cool subtle divider and track |
| Main ink | near `#1B222C` | `#2A2C30` editor | readable neutral, never faint active text |

These numbers are sample observations, not a copied colour specification. The production
logo asset `assets/brand/pho-typeset.svg`, used by `icons.rs::APP_ICON_SVG` and last replaced by
#21 (`fb75596`), is the source of brand colour: bowl, pen and chopsticks `#6D28D9`; steam and
highlights `#C4B5FD`. VUX-1 uses the exact supplied violet and lavender in the two appearances,
with original accessible state shades and restrained tinted neutrals. No matching Overleaf dark
reference was observed. Candidate semantic roles:

| Role | Light | Dark |
|---|---|---|
| Primary / hover / pressed; ink | `#6D28D9` / `#5B21B6` / `#4C1D95`; white | `#C4B5FD` / `#D3C6FE` / `#AD99F0`; `#251548` |
| Frame / surface / PDF canvas / raised | `#F2F1F6` / white / `#F4F3F8` / white | `#201A2C` / `#2A2438` / `#2A2438` / `#342C44` |
| Main / secondary ink | `#252038` / `#59536C` | `#F0ECF8` / `#D2CADF` |
| Selected / independent marker | `#E9E0FB` / `#5B21B6` | `#4A3A63` / `#D5C5FF` |
| Outline / separator / focus on neutral | `#7A718A` / `#DCD8E7` / `#49316F` | `#BAAACF` / `#51445F` / `#D6C6FF` |
| Hover / pressed neutral | `#EEEAF5` / `#E3D9F5` | `#3A2F4C` / `#514069` |
| Source text selection plate (separate from solid accent) | `#F6F0FF` | `#3B2356` |

Static sRGB candidate contrast: primary/hover/pressed text 7.10/8.98/10.95:1 Light,
8.89/10.38/6.71:1 Dark; selected marker 7.07:1 Light, 6.39:1 Dark. These are nominal
role-pair calculations, not a rendered-state or native QA pass. Check actual resolved and
composited colours, including primary on-fill focus, minimum 4.5:1 enabled text, 3:1
control/focus/active indicator, separator at least 1.15 against frame/surface and existing
layer-separation test. The separate opaque, subtle source-selection plate prevents cumulative
tint over the active line, preserves existing Code syntax glyph colours and uses a contrasting
1 pt range marker and caret. Selected folded Visual blocks use an outline rather than a veil
over text/images; the classic TextEdit keeps its existing selected-text ink convention. The
faint menu hover plate is not a keyboard focus marker: enabled focused rows have an explicit
2 pt ring. Keep PDF paper, PDF selection, syntax, semantic success/warning/error and diff
colours; branding is not a reason to recolour meaning. No shared theme or preference schema change.

## 2. Gap matrix and design intent

| Reference capture group | Current behavior (main or baseline captures) | Visual/interaction target, not a feature rewrite |
|---|---|---|
| 01–06 dashboard | Local All/Workspace/Favorites/Templates/Archive/Trash, tags and search; suite styling | near-white navigation + pale canvas; compact rows and soft selected tag, count, search with inline icon, brand-accent New project pill; local metadata, no account/owner/upgrade/Shared |
| 07 editor | rail, resizable file/outline/editor/PDF, Code/Visual, merged native-caption behavior; visible blue compile/mode and gray selection | reference panels are flat, but per latest owner choice retain rounded, separate Typeset panes and current 4-point gap; thin rules, visually aligned top/tab/toolbar/PDF rows, brand-accent active mode, low-noise icons and high-density source; restore appropriate full toolbar on wide panes (fresh 1920 capture still has many actions in More) |
| 08 search | case/word/keyboard search and result grouping implemented | compact input + Search button, toggle markers, centered/padded result/empty states, clearly active result |
| 09–13 side panels | local integration/review/AI/help circuits; review/sidebar and guarded decisions implemented | consistent rail icons and selection surface, clear panel title/close, bottom tab affordance for review Current file/Overview where supported; local-only actions, no collaborator chat or fake integration |
| 14–19 settings | editor/compiler/appearance/references etc. local settings | roomy but compact two-column tabs/fields, muted descriptions, brand-accent on/off states and clear control border; no subscriptions/accounts/notifications beyond existing local truth |
| 20–26 menus | command catalog, editors, insertion and format actions | unfilled icon/text buttons by default, hover/checked/disabled states, grouped separators, right-aligned shortcuts, bounded popup and predictable menu nesting; no new destructive behavior |
| 27 history | local timeline, labels and safe compare already shipped (#27–28); caption-row Back and gutter #51 merged | clearly distinct historical view, compact left file list, center read-only diff, right timeline/label filters, safe restore language; no premium gate |
| 28 layout | split/editor-only/PDF-only/focus, integrated caption | concise checked Layout popover, icon + label + shortcut, keep integrated caption buttons right of Layout on supported desktops; retain native fallback |
| 29–32 compile/log/PDF | guarded compile/Stop, last-good PDF, logs/zoom/download, F07 checked worker (#52) and F01 fail-closed source evidence (#59) merged | brand-accent split Compile primary and separate dropdown, compact toolbar, counts/filter/diagnostic hierarchy, clear Back to PDF, page/zoom controls at right, scrollable narrow preset popover; freshness/trust/error not obscured |
| 33 AI | opt-in existing AI | style existing controls only, no TeXGPT identity, new model/service or automatic send |

## 3. Component and geometry targets

- Measure within application content, not browser chrome. References at 1920 show approximately
  40 px rail and 280 px file sidebar, with code and PDF sharing the remaining width (~40%/40%
  of content); the current app must remain responsive and resizable. Treat numbers as logical
  point targets, not device-pixel assertions. Start rail 40–44 pt, sidebar 240–280 pt at wide
  sizes, 32–36 pt tab/toolbar rows, 36–40 pt main header, 28–32 pt file/menu rows, 4/8/12 pt rhythm.
  Keep usable click/focus targets at least 28–32 pt, keyboard/AT names independent of ellipsis,
  don't reduce accessibility to match a dense screenshot. No horizontal clipping or tiny hit areas.
- Primary pill/split action (Compile, New project, explicit safe confirm where appropriate):
  28–32 pt visual height, radius ~half-height, bold readable label, distinct dropdown divider
  and independently focusable action/chevron. Keep Stop/error/destructive colors semantic.
  Secondary outline/neutral buttons have 4–6 pt radius, restrained border; icon-only toolbar
  controls flat when idle, muted hover, clear focus and active state. Code/Visual is one
  segmented track with brand-accent active pill, no third mode. Dialog buttons/inputs keep predictable
  sizes; menu uses flat lines/selection and modest shadow, no double panel decoration.
- Align pane headers and tabs; per the owner’s 21:47–21:48 clarification retain the existing
  rounded, visually separate Typeset panes, fills/geometry and established 4 pt inter-pane gap
  (§10.3). Small refinements only; do not square/flatten the panes. On the fresh 1920 capture the visible formatting toolbar is still
mostly Undo/Redo/Heading/B/I/More, while the 900/1024 captures intentionally overflow. VUX-2
should make the width-dependent affordance deterministic and show more supported actions at wide
width without reimplementing commands. Slim splitters keep larger disjoint drag/resize
  targets, accessible names and double-click/focus semantics. At 900/1024 hide or move secondary
  actions into named overflow; Layout, compile/stop, essential editor mode, close and page controls
  remain reachable. Keep existing native caption drag/resize/dirty close behavior and OS fallback;
  never mimic a browser window/header or copy Overleaf branding/icons.
- Centralize one **Typeset-local** appearance definition in `theme.rs` using existing
  `craft-theme` pins/`RootEnv` and semantic `Tokens`, so both craft-ui controls and custom
  `widgets.rs` receive the same palette. Change no shared suite dependency/revision/default
  for other PHO apps. Existing system/light/dark preference remains functional. If a separate
  saved classic/suite palette choice is wanted, scope it separately as settings R2; do not add
  a second global state for this visual pass. Do not change PHO logo or shared asset package.
- Proposed UI-specific implementation files: `theme.rs`, `components.rs`, `widgets.rs`,
  `icons.rs`, `shell.rs`, `window_chrome.rs`, `editor.rs`, `dashboard.rs`,
  `dialogs.rs`/`app_dialogs.rs`, `review_panel.rs`, `review_runtime.rs`,
  `history_view.rs`, `pdf_pane.rs`, `pdf.rs`, relevant i18n and snapshot/test modules.
  Keep visual changes separate from F07 PDF worker, F05 metadata and lock fixes; don't rebuild
  security logic or introduce new backend functionality to match a screenshot.

## 4. Ordered implementation roadmap (separate, reviewable PRs)

| Phase | Priority / risk | Scope and exit criterion |
|---|---|---|
| VUX-0 baseline and component inventory | P0 R0 | [VUX-0a](VUX0A-BASELINE.en.md) merged in PR62 with 32 real production-default Code (LineEditor)/split raster cases and 24 compact AccessKit cases (EN/VI, both themes, 100/125/150% compact) on the recorded exact test candidate. [VUX-0b1 editor evidence](VUX0B-EDITOR.en.md) merged PR64 (`a1a5123`, full gate 950 passed/0 failed/14 ignored), 48 matched PNGs and 120 compact cases on five actual states, with limits. [VUX-0b2a toolbar evidence](VUX0B-TOOLBAR.en.md) merged PR68 (`d654d63`): recorded before 80 geometry/160 popup cancels, 20 edit/Undo, 32 matched PNGs and prior 120 compact regression; historical manifest unchanged. [VUX-0b3b PDF Find baseline](VUX0B3B-PDF-FIND.en.md) merged PR69 (`cae9c2e`), 12 measured compact cases expose clipped field/Close; the separate PR70 compact Find correction is merged (`b54085b`). [VUX-0b3 PDF toolbar](VUX0B3-PDF-TOOLBAR.en.md) recorded 28/28 controls and 36/36 PNGs on PR67-based test source; historical geometry/focus observations do not certify a zoom popup fix. Six-root-menu VUX-0b2b baseline merged PR72; its historical records remain separate. Dashboard and other matched states remain open. Native capture only with owner permission; no desktop-wide capture. Test/evidence only; no runtime/style change. |
| VUX-1 palette + buttons | P1 R1 | Typeset-only logo-violet/lavender/neutral semantic pins, primary/split/outline/ghost/toggle/segmented states, contrast/focus disabled/pressed badges. Local [9 focused tests, 24+32 matched checks and eight golden comparisons](VUX1-STYLE-EVIDENCE.en.md) verified; palette reviewed by owner. Merged PR63 (`2e51427`); VUX-0b and later phases separate. |
| VUX-2 editor chrome and density | P1 R1 | [VUX-2a revised small refinement](VUX2A-REFINED.en.md): retain rounded, separated panes and original rail, sizing, tab styling and palette; only extend existing sidebar rule paint through its padding. Actual 32+2+24+120 cases, 4 M1a tests and 48 matched PNGs pass; selected geometry/state unchanged, 22 ordinary snapshot tests pass without regeneration; merged PR66 (`af024ab`), native acceptance separate. Prior square/flat candidate rejected, not delivered; no old golden reuse. Adaptive editor toolbar VUX-2b1 merged PR71; Heading/More popup polish VUX-2b2 merged PR73. VUX-2c PDF popup width/return focus candidates measured in VUX-0b3; separate Find reachability defect recorded PR69 (no new behavior in R0). Preserve Code/Visual, split/focus/titlebar, dirty close, keyboard and source semantics. |
| VUX-3 dashboard | P1 R1 | Navigation/search/table/tag/empty/count/footer styling and responsive layout (existing local metadata semantics). Favorites/Templates/Archive/Trash remain; no Share/Upgrade/account. Tests include active project/metadata guards, hidden filter and keyboard selection; any new metadata mutation R2 separate. |
| VUX-4 search, Review, History + menus | P1 R1 visual, R2 if behavior changes | Panel hierarchy, thin rules, tabs, timeline/diff, separators, menu density/selection shortcuts, scroll/overflow. Test stale generations, guarded Accept/Reject/Undo/Restore and non-destructive paths, no portable format changes. |
| VUX-5 settings and PDFs/logs | P1 R1 visual, R2 if behavior changes | Grouped fields/tabs/toggles/scroll/footer, consistent popup styles, log and PDF toolbar counts/back/zoom/export affordances. Depends on F07 worker stability; preserve build trust, warnings, stop/freshness, receipt-first/no-clobber exports. |
| VUX-6 QA and evidence | P0/P1 R0 | Rerender before/after matched synthetic UI states in both themes and scales, inspect all states; exact gate and native QA W01–08 incl accessibility/IME/window manager. Compare content/capture area not project-specific pixels; do not claim 1:1 or native pass from headless. |

**VUX-2b1 adaptive editor-toolbar slice (R1, implementation candidate):** replace the previous
post-Undo/Redo width threshold with a deterministic logical-point budget from the existing icon,
heading menu face and localized Code|Visual selector measurements. Reserve Undo/Redo, More,
Code|Visual and Find first; admit whole Heading, Bold+Italic, Settings and list-pair groups in that
order when their measured widths fit. Heading and emphasis not admitted, and the displaced list
pair, remain in More exactly once. Heading overflow is the existing flat level list, not a nested
popup; other insert actions and the LaTeX/Typst gates remain unchanged. Compact settings retain
Edit → Settings. The exceptional too-small core uses two toolbar rows; pane minima/gap and
semantics are unchanged. A change of partition, active project/file or Escape closes only an open
toolbar-owned popup. Explicit row IDs are scoped to the action, partition and active project/file
rather than the reused menu position; the insertion icon strip wraps in the available menu width.
One deferred intent uses the existing handlers, with no added command ID, source-write/build or
persistence path. Deterministic tests cover width boundaries, direct and overflow
mouse/AccessKit/keyboard activation, reopened stale row targets after resize/tab switch, compact
900-point EN/VI pointer reachability at 100/125/150%, cancellation, Unicode selections and one
Undo through existing Code/Visual editors, unchanged disk and no compiler. The matched live VUX-0b2a QA now checks the actual direct group partition and exact direct/More complement, duplicate-free action identities, wrapped row/real clipped hit bounds, and the same 80 geometry/160 popup cancels and 20 explicit edit/Undo cases (including four physical Numbered-list clicks, direct or overflow by observed group), with the same 32 capture IDs. Existing VUX-0a/b1 geometry retains same-row order or actual non-overlapping vertical rows. The historical before manifest stays unchanged. [Actual focused and matched after evidence](VUX2B1-TOOLBAR.en.md): 4 ordinary tests,
80/160/20 matched checks (including four physical clicks), 32 PNGs, prior 24+120 and strict Clippy
pass on the recorded candidate before PR69 rebase. Four intentional ordinary golden differences
were individually reviewed and copied. The PR69-rebased exact candidate passed 22/22 ordinary
snapshot tests, 4 candidate + 80/160/20 + 24/120 and strict Clippy. The final
PR70-rebased full gate/CI and independent review remain required before merge; no native IME/window-manager/AT or performance claim.
**VUX-2b1 merged in PR71** after independent review, a 966-pass local gate (15 ignored) and green test/package-linux CI. **VUX-2b2: editor Heading/More** now sizes rows to their content and restores focus to the live opener only on explicit Escape. [Paired measurements, tests and limitations](VUX2B2-POPUPS.en.md): 11 strict popup variants, 160/160 Escape focus returns, 20 edits/Undo and 32 matched raster pairs; no new goldens or change to pane shape. VUX-2b2 still needs its integrated gate, independent review and CI. Optional insert promotion and wider toolbar/breadcrumb evidence remain separate, as do Dashboard, PDF and root menus.

The Owner requested a roadmap, not permission to add R2/R3 new features. Any new backend,
dependency, shared-theme package rev, native extra PDF window, network/account service,
AI automatic send, source-write semantic change, or new settings/registry field is separate
scope and required approval. Optional P3 remains in the existing UI plan.

## 5. Acceptance and review rubric

- Every PR: independent reviewer, unchanged full gate (`REQUIRE_SNAPSHOTS=1
  ./scripts/security-check.sh`), both CI green, no P1/P2 findings, regenerated snapshots
  only for expected changes and inspected before merge. No raw colors/spacing outside kit,
  no new unavailable controls, no copied screenshot assets. Local app continues working.
- Reference comparable visual states: dashboard full/empty/tag/search; editor split/only/PDF-only,
  code/visual, narrow overflow; search populated/empty, review no/active comments & dirty guard,
  history snapshot/diff; settings Editor/Compiler/Appearance/References; Layout/Recompile/PDF
  zoom and menu popovers; logs/errors/warning/compile running/Stop and outdated/unverified PDF.
  Do not capture actual user document or account data. Capture with synthetic fixtures only.
- Measurable: existing app contrast ratchet ≥4.5:1 primary/secondary/enabled text & on-primary,
  >=3:1 control edge/focus/active indicator, existing layer separation tests and syntax/diff
  readability. Main bars logically aligned with <=2 pt unexplained drift; no menu/header/button
  clipping at 900×600 and 1024×768 logical with EN/VI 100/125/150% scaling. AccessKit positive
  bounds, keyboard Tab/Enter/Space/Esc, disabled state and menu shortcuts, no hidden source
  insertion on Space. Expand tests to verify focus/hover/pressed/selected/disabled states (not all covered by the current contrast test); label icon with tooltip/name.
- Keep performance budget and responsiveness: no per-frame IO, no added network on style change,
  track idle CPU, typing latency and PDF render/resize peak memory with existing fixture and F03/F07.
  Compare p50/p95 before/after, report actual machine/scale and unchanged/meaningful regression.
- Native: Linux/X11/Wayland + Windows/macOS actual package (drag/min/max/restore/close, snap,
  monitor DPI, IME, Orca/NVDA/VoiceOver and clean install/recover) required before closing release
  acceptance, not promised by headless screenshot. Owner can review screenshot styling separately.

Decision: prioritize VUX-0/1/2 so the colour/button/chrome discrepancy improves immediately and
the existing functionality remains safe. Reconcile the design-system implementation table only
after each visual PR merges. F03 measurement-only (#53), F05 Remove (#50), F04 open-project Trash (#55), F07 worker
(#52) and ProjectStore lock (#47) are now merged separately; platform/native QA, actual slow-I/O
and UI-thread measurements remain distinct open work. No redesign mixed into those R2 patches.
