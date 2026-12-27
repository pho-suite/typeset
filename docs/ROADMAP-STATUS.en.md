# PHO Typeset — roadmap status index

[Tiếng Việt](ROADMAP-STATUS.vi.md) · [UI plan](UI-PLAN.en.md) · [Security](SECURITY.en.md) · [AI plan](AI-PLAN.en.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [M0 ledger](OVERLEAF-MENU-LEDGER.en.md)

## Current acceptance audit (27 December 2026)

Audited product main `48f58bca2685a868be95f7cc35268fcd7bd6ce95` (tree `c093b0abf8b442bbf11a67a50eb69f2d6c2ebc56`); PRs #81–127 below are merged, not proposed. The final exact reviewed PR127 head `456394044d79780a334ffd90ca3a7a83fc3469b9` has the identical tree: full local gate 1,353 ordinary Rust passes + 2 nested F01 child passes, 0 failures, 41 ignored; fmt/strict/MSRV/deny and both official CI jobs passed. Its separate focused gate passed 18 Rust + 47 pure Python tests (65), including no-run compilation; those are not native or actual FAC0 execution. Previous scoped gates and logs remain historical evidence.

| Scope | Current decision and limit |
|---|---|
| UI/UX | VUX4–6/M2/Word Count/Layout/About synthetic routes and evidence delivered. Keep logo-violet/lavender, rounded separate panes and **Code / Visual**. No page-perfect general WYSIWYG, exact Overleaf visual or native QA claim. |
| Features | FP2 regex Find, FP3a saved-source Copy, FP3b preserve-only fresh staging; FP4 checked simple table/caption/image/equation actions with Undo (unsupported → Code); FP5 explicit labels, FP6 exact Preview Send and reviewed A5 Apply/Undo, FP7a fullscreen Presenter. No new automatic network, general editable TeX tree or cloud collaboration. |
| Export | #111 removed Markdown/HTML/DOCX from the active roadmap, **not deferred**. PDF, source ZIP and Presenter stay in scope; #125 in-project new ZIP allowed, existing in-project destination refused; outside behavior unchanged. Extra secondary native viewer remains optional R3. |
| Fast Auto Compile | FAC1 request-bound publication, Save/source-attempt retirement and accepted artifact/SyncTeX identity through #124/#125; FAC2 visible-first render and exact-scale texture reuse within the same generation #116/#123. Not compiler-wide atomic attestation or cross-generation cache; no speed claim. |
| FAC0 | #101 historical 3-page smoke, #119 matrix protocol, #126/#127 checked snapshot and synchronous capture handoff/pure parser/supervisor. Actual new pilot capture, complete six-check oracle, 100/200/300 page counts, 20 qualified phase observations per cell (60 cold/warm pairs total), p50/p95/CPU/RSS/disk/native display **NOT_RUN**. Trusted tool/namespace execution channel could not be proven in current isolation. Separate pure metadata-verifier checkpoint (54/54 synthetic) is private, unmerged and does not grant authority. Existing strict UID0 tool-owner guard unchanged. |
| FAC3–5 | FAC3 R0 #118 establishes a logical counterexample, not real same-engine equivalence. Keep fresh external full-document fallback; no production incremental cache. Long-lived Typst/retex evaluation (FAC4) and optional current-page provisional preview (FAC5) are conditional, not shipped or a page-only/full-output promise. |
| Native release | Linux candidate package static verification passed (details below); staged read-only CLI smoke passed, real GUI/native Linux acceptance not established. Windows/macOS native QA **NOT_RUN**. W01–08, QA-01/02 (P0), QA-03 (P1), real IME/AT/WM/DPI, crash/recovery and actual filesystem/PDF export remain separate. Synthetic/CI/package-static is not a release sign-off. |

**Linux package candidate (static verification only, 27 December 2026):** source `48f58bca2685a868be95f7cc35268fcd7bd6ce95` and tree `c093b0abf8b442bbf11a67a50eb69f2d6c2ebc56`; Debian package version 0.1.0 amd64, 35,739,060 bytes, SHA-256 `5c58dce693054b10ec2c71817005a286266d81979e3da7b232de7d5b1054e85c`. Both payloads are ELF64 x86-64 and require at most GLIBC 2.39; GUI SHA-256 `77d45899706c55d957d426c74d3ed8dcf3e797d958cc7c35d54efc58474b0d87`, CLI `aa56f33ce9b274344f70a0fce059e4b84f47e4edb635d922f0a007880d541ca2`. All 13 declared dependencies, desktop entry, icon and five licence files were checked; the original multiarch verifier failure is retained, corrected verifier exit 0 independently reviewed. Installed binary hashes unchanged. Staged read-only CLI smoke of that exact payload hash passed: `--version`, `--help` and synthetic bibliography JSON from both folder (`--main main.tex`) and file. All four commands exit 0, empty stderr; folder/file return the same source-defined one-entry book JSON without issues. Fixture and original installation unchanged; actual raw/outer/post status 0, receipt manifest SHA-256 `15c2268b42f2c5f934c59a34c051e92c03e250e23a7e6a87df2000ef9135c063`. No GUI launch, installation, rollback, published release, compiler exercise, native GUI/IME/AT/WM acceptance or benchmark evidence.

### Merged change ledger (PR81–127)

| PR | Main commit | Scope |
|---|---|---|
| [#81](https://github.com/pho-suite/typeset/pull/81) | `bc7ec55` | Typeset: reconcile bilingual UI roadmap with merged PR62–80 |
| [#82](https://github.com/pho-suite/typeset/pull/82) | `51276b3` | Typeset: establish Review pane interactions and visual baseline |
| [#83](https://github.com/pho-suite/typeset/pull/83) | `425bb7d` | Typeset: establish History comparison and visual baseline |
| [#84](https://github.com/pho-suite/typeset/pull/84) | `57175a6` | Typeset: cancel focused History label on Escape |
| [#85](https://github.com/pho-suite/typeset/pull/85) | `921492c` | Typeset: establish Project Search interaction and visual baseline |
| [#86](https://github.com/pho-suite/typeset/pull/86) | `2a415ab` | Typeset: preserve editor focus after Project Search pointer navigation |
| [#87](https://github.com/pho-suite/typeset/pull/87) | `c755752` | Typeset: distinguish dirty edits from external file conflicts (R2) |
| [#88](https://github.com/pho-suite/typeset/pull/88) | `0a1c6ef` | Typeset: establish Settings dialog interaction and visual baseline |
| [#89](https://github.com/pho-suite/typeset/pull/89) | `6241517` | Typeset: fit Settings controls in compact windows |
| [#90](https://github.com/pho-suite/typeset/pull/90) | `b21800c` | Typeset: establish Log and PDF guarded interaction baseline |
| [#91](https://github.com/pho-suite/typeset/pull/91) | `16259d3` | Typeset: disable Copy when the raw compile log is empty |
| [#92](https://github.com/pho-suite/typeset/pull/92) | `1ffb3b2` | Typeset: M2 synthetic command and route verification |
| [#93](https://github.com/pho-suite/typeset/pull/93) | `95776f0` | Typeset: VUX6 final synthetic workspace and PDF QA |
| [#94](https://github.com/pho-suite/typeset/pull/94) | `ecad4cc` | Typeset: isolate repeated Word Count measuring widget IDs |
| [#95](https://github.com/pho-suite/typeset/pull/95) | `5a5575b` | Typeset: restore Layout opener focus on Escape |
| [#96](https://github.com/pho-suite/typeset/pull/96) | `2375095` | Typeset: isolate repeated About measuring widget IDs |
| [#97](https://github.com/pho-suite/typeset/pull/97) | `13bf303` | Typeset: bounded regex project search (FP2 R2) |
| [#98](https://github.com/pho-suite/typeset/pull/98) | `938d799` | Docs: Fast Auto Compile and Current Page Preview roadmap (FP3c R0) |
| [#99](https://github.com/pho-suite/typeset/pull/99) | `6527292` | Build: preserve unverified staging and document fresh compile (FP3b R2) |
| [#100](https://github.com/pho-suite/typeset/pull/100) | `0dedd95` | Typeset: copy saved project sources safely (FP3a) |
| [#101](https://github.com/pho-suite/typeset/pull/101) | `80bc2c2` | Typeset: add FAC-0 synthetic benchmark harness and smoke baseline |
| [#102](https://github.com/pho-suite/typeset/pull/102) | `5ef3b68` | Typeset: harden existing Table cells edit and Undo boundary (FP4a-0) |
| [#103](https://github.com/pho-suite/typeset/pull/103) | `e39c279` | Typeset: add scoped Visual Table cells action (FP4a-1) |
| [#104](https://github.com/pho-suite/typeset/pull/104) | `4b7f467` | Typeset: checked existing figure captions in Visual (FP4b1) |
| [#105](https://github.com/pho-suite/typeset/pull/105) | `4d34299` | FP4b2-R2a: read exact indexed figure thumbnails through retained pins (Linux) |
| [#106](https://github.com/pho-suite/typeset/pull/106) | `449fe73` | FP4b2: checked Visual Change Image with safe Undo |
| [#107](https://github.com/pho-suite/typeset/pull/107) | `519fce4` | FP4c: checked Visual simple equation edits with source-only Undo |
| [#108](https://github.com/pho-suite/typeset/pull/108) | `a215505` | Typeset: clarify existing reference labels and empty bibliography states |
| [#109](https://github.com/pho-suite/typeset/pull/109) | `29ce2c3` | Typeset: clarify local Git metadata and explicit network operation labels |
| [#110](https://github.com/pho-suite/typeset/pull/110) | `39878d8` | FP6: bind AI Preview Send to exact one-shot consent |
| [#111](https://github.com/pho-suite/typeset/pull/111) | `f519b47` | docs: remove rich export proposal from Typeset roadmap |
| [#112](https://github.com/pho-suite/typeset/pull/112) | `f6d4ac8` | AI: bind reviewed multi-file proposals to atomic Apply/Undo |
| [#113](https://github.com/pho-suite/typeset/pull/113) | `d9c521e` | Presenter: bind fullscreen window to accepted project/PDF lifecycle |
| [#114](https://github.com/pho-suite/typeset/pull/114) | `8d1eec5` | Bind Session build artifact publication to the active request (FAC1a) |
| [#115](https://github.com/pho-suite/typeset/pull/115) | `6a8c361` | FAC1b1: consume an exact verified Save event before auto compile |
| [#116](https://github.com/pho-suite/typeset/pull/116) | `cadaea6` | FAC2a: prioritize visible PDF rasters and reject obsolete render work |
| [#117](https://github.com/pho-suite/typeset/pull/117) | `3216f00` | FAC1b2a: retire pending builds after ordinary checked source writes |
| [#118](https://github.com/pho-suite/typeset/pull/118) | `cbaa6a3` | FAC3 R0: document clean-build equivalence and test a cache counterexample |
| [#119](https://github.com/pho-suite/typeset/pull/119) | `371d601` | FAC0: add planned benchmark evidence protocol foundation |
| [#120](https://github.com/pho-suite/typeset/pull/120) | `92870a3` | FAC1b2b1: retire stale builds after checked Reference and History source attempts |
| [#121](https://github.com/pho-suite/typeset/pull/121) | `e80a77d` | FAC1b2: retire obsolete compile owners after known source file attempts |
| [#122](https://github.com/pho-suite/typeset/pull/122) | `e5c3020` | FAC1b3: bind PDF freshness evidence to the accepted build request |
| [#123](https://github.com/pho-suite/typeset/pull/123) | `fe9f071` | FAC2b: retain adopted exact-scale PDF textures within a generation |
| [#124](https://github.com/pho-suite/typeset/pull/124) | `e8cccac` | F01 phase 2: bind accepted PDF and SyncTeX artifact identity |
| [#125](https://github.com/pho-suite/typeset/pull/125) | `7bdec3e` | FAC1b2 B4: safe archive import and ZIP publication |
| [#126](https://github.com/pho-suite/typeset/pull/126) | `3af6d70` | FAC0 P0/P1a: checked snapshot handoff and partial PDF oracle preparation |
| [#127](https://github.com/pho-suite/typeset/pull/127) | `48f58bc` | FAC0 P1a: bounded capture handoff and pure supervisor validation |

## Historical audit through PR80 (retained; superseded by current audit above)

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
