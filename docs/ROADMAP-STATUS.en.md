# PHO Typeset — roadmap status index

[Tiếng Việt](ROADMAP-STATUS.vi.md) · [UI plan](UI-PLAN.en.md) · [Security](SECURITY.en.md) · [AI plan](AI-PLAN.en.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [M0 ledger](OVERLEAF-MENU-LEDGER.en.md)

**As of the audited main:** `e30e678de4f27cbe647efb059b8cedfb863db473` (25 December 2026, PR22–80). R0 status index, not a live PR query, new implementation, release sign-off or authorization for future changes. The earlier PR22–59 audit was on `50a831a5076cac040ee41ad067fb4ee72afa617c` (24 December); historical source/evidence logs below retain their original provenance.

## 1. Delivered on main

| Area | Merged runtime / other evidence | Limit |
|---|---|---|
| Workspace and search | [#22](https://github.com/pho-suite/typeset/pull/22) collapse/focus/PDF navigation; [#23](https://github.com/pho-suite/typeset/pull/23) Unicode, case/whole-word and keyboard project search; [#24](https://github.com/pho-suite/typeset/pull/24) Code and semantic Visual | Exactly two modes; no page-perfect PDF authoring guarantee or general editable table/figure/equation tree. Project Find is literal; regex Replace already exists. |
| Local Review and History | [#25](https://github.com/pho-suite/typeset/pull/25) guarded reader/anchors; [#26](https://github.com/pho-suite/typeset/pull/26) Accept/Reject/Undo; [#27](https://github.com/pho-suite/typeset/pull/27) checked history backup/restore; [#28](https://github.com/pho-suite/typeset/pull/28) comparison and current sample | Local and explicit; not shared cloud history. Finer-grained retention and native acceptance are separate. |
| Dashboard and registry | [#29](https://github.com/pho-suite/typeset/pull/29) tags/Recent/compact rows; [#47](https://github.com/pho-suite/typeset/pull/47) release the acquired lock; [#50](https://github.com/pho-suite/typeset/pull/50) exact visible single/bulk F05 Remove; [#55](https://github.com/pho-suite/typeset/pull/55) F04 Trash rejects active **and inactive open** projects/aliases | Registry metadata only; no source/recovery deletion or close-and-trash. F05 all-or-none eligible selection is distinct from applicable-subset flag actions. Lock fix is not a global cross-process transaction guarantee. |
| References and feedback | [#33](https://github.com/pho-suite/typeset/pull/33) local library preview, [#35](https://github.com/pho-suite/typeset/pull/35) guarded unsaved reference insertion; [#34](https://github.com/pho-suite/typeset/pull/34), [#36](https://github.com/pho-suite/typeset/pull/36)–[#37](https://github.com/pho-suite/typeset/pull/37), [#39](https://github.com/pho-suite/typeset/pull/39)–[#43](https://github.com/pho-suite/typeset/pull/43), [#45](https://github.com/pho-suite/typeset/pull/45)–[#46](https://github.com/pho-suite/typeset/pull/46) bounded feedback v2 codec/store/plans/runtime/import/export | [#31](https://github.com/pho-suite/typeset/pull/31) design documentation and [#32](https://github.com/pho-suite/typeset/pull/32) locked-dependency preparation preceded implementation. Manual portable feedback transfer, not live collaboration. Existing reference networking remains explicit, not triggered by navigation. |
| PDF and native chrome | [#38](https://github.com/pho-suite/typeset/pull/38) reading anchor; [#44](https://github.com/pho-suite/typeset/pull/44) integrated caption/native fallback; [#51](https://github.com/pho-suite/typeset/pull/51) History Back on caption row/themed invisible resize gutter; [#52](https://github.com/pho-suite/typeset/pull/52) F07 checked bounded worker/generation/cancellation; [#59](https://github.com/pho-suite/typeset/pull/59) F01 fresh complete checked source samples, failing closed on missing/changed/unreadable/ambiguous evidence; last accepted PDF remains visible and old export explicitly confirmed | F01 PR59 final full gate 927 passed/0 failed/12 ignored, both CI SUCCESS. Not compiler-wide attestation/CAS: scanner exclusions/dynamic inputs, metadata-only large/binary policy, scan races and UI-thread fingerprint cost remain; positive native case-insensitive filesystem branch still open. F07 parser/decoded-memory, native WM/ACL, slow devices and separate preflight analyzer limits remain. |
| Narrow source safety | [#56](https://github.com/pho-suite/typeset/pull/56) row operations stay in checked table body; [#57](https://github.com/pho-suite/typeset/pull/57) Unicode completion range/suffix safety | Not a full TeX parser, new stale-dialog anchor identity guarantee, or blanket security closure. |
| Pre-existing code | F02 resume; ED-01 checked external-change/reload/merge; workspace identity and live bibliography; F06 partial command registry; local Git | Retain residual save/CAS limits and native acceptance; F06 shared catalog is not a verified route for every menu item. See UI-PLAN §1.2, §10. |
| AI | A0 local explanation, A1 explanation request, A2 selected-text rewrite, A5 selected multi-file edits; [#58](https://github.com/pho-suite/typeset/pull/58) A2 checks exact supported literal math-environment spans and order through request Preview, Check and Apply, rejects malformed/ambiguous/hidden markers and unsafe verbatim mixes | Off by default; exact preview + Send, checked selection (A5 ≤8 files), per-edit approval/Undo, no automatic save/build/tools. A2 remains a selected-passage lexical heuristic, not macro expansion or semantic validation; math selections missing both boundaries and other reference commands remain out of scope. |

**Five approved priority R2 fixes are merged:** F04 Trash guard for all open project tabs (#55),
table row boundaries (#56), Unicode completion (#57), F01 PDF freshness (#59) and
A2 protected math (#58). The last of those, PR58, passed the final exact reviewed
head `43c4466e4ae3a8722dd139b17ba8dfcbb440241f` full gate: 937 passed/0 failed/12
ignored (engine 372/372 passed, project 36 passed/1 ignored, UI 421 passed/9 ignored),
both CI SUCCESS and independent review approved. These are scoped controls, not blanket security closure or native
release evidence.

## 2. Evidence/plan work versus remaining implementation

| Item | Status at the audited SHA |
|---|---|
| W01–W08 acceptance | [#30](https://github.com/pho-suite/typeset/pull/30) added synthetic scale/locale test and headless evidence matrix. W05 later real multi-page headless evidence in #38/#52. **No native end-to-end sign-off for W01–W08.** |
| F03 benchmark | [#53](https://github.com/pho-suite/typeset/pull/53): measurement-only complete; 20 samples/FS, 3,901 included files NTFS3 p95 open/refresh 37.345/6.566 ms, tmpfs 31.930/4.033 ms; actual 4,000 accepted/4,001 ScanLimit. [Full report](F03-SCAN-BENCHMARK.en.md). No cap/scan change, slow/cold-I/O or UI-thread latency claim. |
| Visual direction | [#48](https://github.com/pho-suite/typeset/pull/48) is the visual plan. The owner chose Overleaf-like style with Typeset logo violet/lavender (not green), then clarified small incremental changes only, retaining rounded separated panes and their gap. Scoped VUX-0a/0b baseline, VUX-1 and VUX-2 editor/PDF control refinements are merged below. Earlier flat candidate not shipped. Broader Search/Review/History/settings/log state coverage and native acceptance stay open. |
| Feature/menu direction | [#49](https://github.com/pho-suite/typeset/pull/49) roadmap, [#54](https://github.com/pho-suite/typeset/pull/54) M0 inventory, and scoped M1a/M1b merged; current paths in [File/Edit](M1B-FILE-EDIT.en.md) and [other editor roots](M1B-OTHER-MENUS.en.md). All legacy leaf actions, existing guards and 22 public palette IDs/shortcuts retained; Dashboard menu remains distinct. Comprehensive M2/native route acceptance remains open. |
| Dashboard | [VUX-0b4 baseline](VUX0B-DASHBOARD.en.md) merged PR79 and [approved narrow VUX-3a empty CTA label/layout correction](VUX3A-DASHBOARD-CTA.en.md) merged PR80 (`e30e678`). Both existing actions and registry/lifecycle guards retained; no broader Dashboard restyling or metadata change. Populated geometry unchanged. |

### Merged approved UI slices (PR62–80)

The gate column is the actual final local gate's **passed/failed/ignored Rust tests**, not the number of parameter cases or native tests. Each PR below is merged on main; linked evidence pages retain their recorded tested source, including pre-integration observations and limitations.

| PR and main | Scope and actual focused/evidence result | Full local gate |
|---|---|---:|
| [#62](https://github.com/pho-suite/typeset/pull/62) `de12f7d` | [VUX-0a](VUX0A-BASELINE.en.md): 24 compact / 32 PNGs; synthetic default editor | 938/0/13 |
| [#63](https://github.com/pho-suite/typeset/pull/63) `2e51427` | [VUX-1](VUX1-STYLE-EVIDENCE.en.md): Logo palette and button style; 9 focused, 24 compact / 32 PNGs | 949/0/13 |
| [#64](https://github.com/pho-suite/typeset/pull/64) `a1a5123` | [VUX-0b1](VUX0B-EDITOR.en.md): 120 compact / 48 PNGs on actual editor states | 950/0/14 |
| [#65](https://github.com/pho-suite/typeset/pull/65) `be68925` | [M1a-1](OVERLEAF-MENU-LEDGER.en.md): Guarded recovery and active File aliases (§9); retain legacy routes | 954/0/14 |
| [#66](https://github.com/pho-suite/typeset/pull/66) `af024ab` | [VUX-2a](VUX2A-REFINED.en.md): Two rule-paint extensions only; 48 matched PNGs; rounded separated panes retained | 956/0/14 |
| [#67](https://github.com/pho-suite/typeset/pull/67) `d2bfd1c` | [M1a-2](OVERLEAF-MENU-LEDGER.en.md): Guarded Dashboard Quit and global local-reference library (§10) | 958/0/14 |
| [#68](https://github.com/pho-suite/typeset/pull/68) `d654d63` | [VUX-0b2a](VUX0B-TOOLBAR.en.md): 80 geometry / 160 popup cancels / 20 edit-Undo / 32 PNGs baseline | 959/0/15 |
| [#69](https://github.com/pho-suite/typeset/pull/69) `cae9c2e` | [VUX-0b3b](VUX0B3B-PDF-FIND.en.md): 12 compact PDF Find observations, clipped field/Close, not acceptance | 961/0/15 |
| [#70](https://github.com/pho-suite/typeset/pull/70) `b54085b` | VUX-2c1: Actual compact PDF Find fix; strict 12 cases and stale target regression | 962/0/15 |
| [#71](https://github.com/pho-suite/typeset/pull/71) `ed282eb` | [VUX-2b1](VUX2B1-TOOLBAR.en.md): Adaptive toolbar; 80/160/20 matched controls, 32 matched rasters; four reviewed goldens | 966/0/15 |
| [#72](https://github.com/pho-suite/typeset/pull/72) `796d441` | [VUX-0b2b](VUX0B-ROOT-MENU.en.md): 32 cases, 192 root inventories, 24 PNGs; historical palette pointer failure recorded | 968/0/16 |
| [#73](https://github.com/pho-suite/typeset/pull/73) `3da2b6e` | [VUX-2b2](VUX2B2-POPUPS.en.md): Heading/More 11 strict variants, 160/160 Escape focus, 32 matched PNGs | 969/0/16 |
| [#74](https://github.com/pho-suite/typeset/pull/74) `d1ede6f` | [M1b palette](M1B-PALETTE-OPEN.en.md): 32/32 pointer and separate AT routes, four focused cases including real query text | 970/0/16 |
| [#75](https://github.com/pho-suite/typeset/pull/75) `f78151e` | [M1b-1](M1B-FILE-EDIT.en.md): 32 cases / 256 child inventories, 704 leaves; 40 rasters; preserve 23/22 File and 15 Edit leaves | 972/0/17 |
| [#76](https://github.com/pho-suite/typeset/pull/76) `708bdbf` | [M1b-2](M1B-OTHER-MENUS.en.md): Remaining four editor roots; full six-root matrix 32 cases / 602 child inventories / 2,152 leaves; 24 root + 44 child PNGs | 976/0/18 |
| [#77](https://github.com/pho-suite/typeset/pull/77) `8da8b32` | [VUX-0b3](VUX0B3-PDF-TOOLBAR.en.md): 28 control cases / 36 raster baseline, observed Zoom width/focus and cancelled Export mismatch | 977/0/19 |
| [#78](https://github.com/pho-suite/typeset/pull/78) `c74c65a` | [VUX-2c2](VUX2C2-PDF-ZOOM.en.md): 28/28 Escape focus, four typed zoom/Find cases, 36 actual same-base matched pairs | 978/0/19 |
| [#79](https://github.com/pho-suite/typeset/pull/79) `f8273a5` | [VUX-0b4](VUX0B-DASHBOARD.en.md): 28 geometry / 8 pointer / 4 dirty Resume / 32 PNGs; empty Import label truncation observed | 979/0/20 |
| [#80](https://github.com/pho-suite/typeset/pull/80) `e30e678` | [VUX-3a](VUX3A-DASHBOARD-CTA.en.md): 24 actual shell / 2 constrained component cases, 32 matched PNGs and 22 ordinary snapshot tests; populated geometry unchanged, no golden updates | 981/0/20 |

## 3. Not complete / separate decisions

- **Release QA:** actual clean packages on supported Linux/X11 and Wayland, Windows, macOS;
  recovery/autosave through real crash; Vietnamese IME, Orca/NVDA/VoiceOver, real caption drag/
  resize/snap/dirty close, narrow menus, HiDPI/multi-monitor, native PDF open/export permission
  behavior. Native user approval/testing is not replaceable by headless tests. UI-PLAN QA-01/02
  are P0 release gates; QA-03 P1.
- **Security leftovers:** see SECURITY §5 at the audited SHA: general path/containment and
  project config handling, dirty-delete/history retention/recovery duplicates, setup rollback,
  build stop/retex publication, MCP audit/trust/TOCTOU, confirmation-dialog Cancel focus, i18n,
  and A2's remaining reference-command, macro-expansion and selection-context limits. Do not
  infer their closure from the scoped R2 fixes or F05/F07; F07 native/slow I/O,
  preflight analyzer scheduling and destination CAS remain separate limits.
- **Feature proposals:** FP2 bounded regex Find, FP3a safe Copy, FP3b generated-cache cleanup
  and recompile, FP4 richer structured Visual, FP5/6 new local workflow/AI routes and
  optional A3/A4, FP7 secondary native viewer. Existing literal search,
  source ZIP, Presenter, PDF export, references, local Git and AI are real; the proposed
  extensions are not. No accounts, remote collaboration, shared cloud storage, billing,
  GPU/parser/backend swaps or automatic sends in this plan.
- **Scope update (26 December 2026, not a new main audit):** the former FP7b Markdown,
  HTML and DOCX export proposal is removed from the active Typeset roadmap, not deferred.
  Existing PDF export, source ZIP and Presenter are retained; the optional secondary
  native PDF viewer remains a distinct R3 decision. See [feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md).
  The audited SHA, delivered evidence and other historical results above remain unchanged.

## 4. Remaining reviewable slices (not authorization)

The owner-approved narrow Dashboard slice VUX-3a is complete (#80). Final exact reviewed head `ff1070dae553e5c9cb40032447025ac223777058` had full gate 981 passed/0 failed/20 ignored (inventory engine 372/project 37/UI 482), both CI SUCCESS; the merged tree is identical. This does not authorize a broader Dashboard redesign. R0's sampled populated header/table/search already fit; keep the card, rows, selection, registry and all handlers.

1. **VUX-4 (R0 evidence then scoped R1):** separately approve the Search/Review/History panel/layout refinement. Capture current synthetic populated/empty/review/history/diff and guarded dirty/stale states first; no actual user documents. Preserve Accept/Reject/Undo/Restore, semantic editing, review anchors and portable formats. M1b root-menu grouping is already delivered; do not reopen it simply for redundant visual work.
2. **VUX-5 (R0 evidence then scoped R1):** separately review Settings and log/PDF affordances, including build/freshness/receipt-first/no-clobber/cancelled Export limitations. The approved compact PDF Find and Zoom fixes are already merged; no trust, write, persistence or permission change under visual work.
3. **M2 and VUX-6 (R0 QA):** reconcile exact current routes, all 22 IDs/chords, disabled/checked states, keyboard ownership, safe cancellation and state/raster invariants after the relevant UI slices. Complete broader matched synthetic matrix and independently review real native W01–08, QA-01/02 P0 and QA-03 P1 for supported systems. Rerun package/open/save/crash-recovery and IME/AT/WM tests; don't infer them from headless. Optional wider toolbar/insert promotion, breadcrumbs, real performance and slow-I/O measurement remain separately scoped.
4. **FP2–FP7 / residual R2/R3:** retain existing proposal/risk gates in the feature and security plans; no implicit approval or native/backend/network change.

**Review/approval boundary:** every slice has a separately reviewed PR, exact base/head,
risk class, evidence with limitations, unchanged `REQUIRE_SNAPSHOTS=1 ./scripts/security-check.sh`,
both CI green and no unresolved P1/P2 before merge. No self-review or weaker gate; native
release evidence stays explicit. R1 here changes only routing/style, not security semantics.
New persistence/source-write/registry/network or AI scope requires a separately approved
R2 threat-check/negative-test plan and independent review; build permission/confirmation,
dependency/revision/CI/release policy, new backend/native extra viewer or cloud service
decisions are separate human-approved R3 work (see [Secure SDLC](SECURE-SDLC.en.md)).
Approval of prior targeted R2 fixes does not authorize the future features.
