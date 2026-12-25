# PHO Typeset — roadmap status index

[Tiếng Việt](ROADMAP-STATUS.vi.md) · [UI plan](UI-PLAN.en.md) · [Security](SECURITY.en.md) · [AI plan](AI-PLAN.en.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md) · [Feature roadmap](OVERLEAF-FEATURE-ROADMAP.en.md) · [M0 ledger](OVERLEAF-MENU-LEDGER.en.md)

**As of the audited main:** `50a831a5076cac040ee41ad067fb4ee72afa617c` (24 December 2026,
PR22–59, including PR59 followed by PR58). This R0 index is a point-in-time view, not a live PR query, new implementation,
release sign-off, or authorization for future changes. Read the linked plans for details;
historical implementation logs and old screenshot baselines are preserved.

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
| Visual direction | [#48](https://github.com/pho-suite/typeset/pull/48) is the visual **plan**. Owner clarified 24 Dec 19:54: Overleaf-like style, existing Typeset-logo violet/lavender colours (not green). [VUX-0a #62](https://github.com/pho-suite/typeset/pull/62) merged `de12f7d` (24 compact + 32 synthetic rasters), [evidence](VUX0A-BASELINE.en.md). [VUX-1 #63](https://github.com/pho-suite/typeset/pull/63) merged `2e51427`, owner-reviewed [palette/style](VUX1-STYLE-EVIDENCE.en.md). [VUX-0b1 #64](https://github.com/pho-suite/typeset/pull/64) merged `a1a5123`, full gate 950/0/14; [120 compact + 48 raster baseline](VUX0B-EDITOR.en.md). Owner clarified 21:47–21:48: keep rounded separated panes; earlier flat candidate rejected, not delivered. [VUX-2a refined #66](VUX2A-REFINED.en.md) merged `af024ab`, only extends existing two rule paints: 32+2+24+120 actual cases, M1a4, 48 matched captures with unchanged selected geometry, 22 ordinary snapshot tests pass without regeneration. [VUX-0b2a #68](VUX0B-TOOLBAR.en.md) merged `d654d63`: 80 geometry/160 popup cancels, 20 edit/Undo, 32 PNGs, prior 120 compact. [VUX-0b3b PDF Find #69](VUX0B3B-PDF-FIND.en.md) merged `cae9c2e`: 12/12 clipped-field observations, not geometry acceptance. [VUX-0b3 local PDF toolbar baseline](VUX0B3-PDF-TOOLBAR.en.md) passed 28/28 checked controls and 36/36 raster cases on recorded PR67 test source; no production/golden change, measured popup density/focus and cancelled Export mismatch with actual stale guard intact. Full gate/merge pending. Compact Find fix merged PR70 (`b54085b`); adaptive editor toolbar merged PR71 (`ed282eb`). [Six-root baseline #72](VUX0B-ROOT-MENU.en.md) merged `796d441`; [Heading/More popup #73](VUX2B2-POPUPS.en.md) merged `3da2b6e`. PDF zoom VUX-2c2, Dashboard, VUX-3–6 and native QA remain open. |
| Feature/menu direction | [#49](https://github.com/pho-suite/typeset/pull/49) roadmap and [#54](https://github.com/pho-suite/typeset/pull/54) **M0 inventory** delivered (22 existing stable palette IDs, six top-level menus), no command rerouted or removed. [M1a-1 #65](https://github.com/pho-suite/typeset/pull/65) merged at `be68925` (full gate 954 passed/0 failed/14 ignored): [equivalent File destinations (§9)](OVERLEAF-MENU-LEDGER.en.md), workspace recovery strip, explicit project-root New file, active-file Compare/Reload aliases and bounded menu scroll; existing routes and stable IDs retained. [M1a-2 #67](https://github.com/pho-suite/typeset/pull/67) merged `d2bfd1c`: [guarded Dashboard Quit and local reference-library aliases (§10)](OVERLEAF-MENU-LEDGER.en.md); Palette pointer fix #74 merged `d1ede6f`; [M1b-1 File/Edit #75](M1B-FILE-EDIT.en.md) merged `f78151e`. M1b-2, M2 and native route acceptance remain open. |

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
  optional A3/A4, FP7 secondary native viewer and rich exports. Existing literal search,
  source ZIP, Presenter, PDF export, references, local Git and AI are real; the proposed
  extensions are not. No accounts, remote collaboration, shared cloud storage, billing,
  GPU/parser/backend swaps or automatic sends in this plan.

## 4. Recommended next reviewable slices

1. **VUX-0 (R0 evidence):** record exact main and reconcile the old M0 ledger with
   F05 #50/F04 #55 metadata, F07 #52 and F01 #59 accepted/current PDF gates,
   History #51, and the merged A2 #58 guard. Keep historical route predicates at their
   audited SHA. Capture synthetic matched dashboard/full/empty, Code/Visual split/overflow,
   search, Review, History, settings, compile/log/PDF states; EN/VI light/dark 900×600,
   1024×768, 1366×768, 1920×1080 logical, compact 100/125/150%. Include component geometry,
   actual contrast roles, keyboard/AT and stable fixture/raster provenance; no private reference
   screenshots, project/account content or copied assets in Git. Native capture only with
   separately authorized access; it does not close native acceptance automatically.
2. **VUX-1 (R1 style only):** Typeset-local semantic palette and buttons, logo violet/lavender/neutral,
   split Compile/Stop, outline/ghost/selected/hover/focus/disabled. Use existing kit/tokens and
   the logo-derived palette in the visual roadmap, preserve semantic warning/error/diff colors,
   dark/PDF paper preferences. Verify effective composited enabled text ≥4.5:1, focus/control
   ≥3:1, existing separator ≥1.15, positive AccessKit targets, both themes and all
   fixture states. Owner reviews comparable before/after style evidence before VUX-2; no new
   preference schema or shared dependency.
3. **VUX-2 (R1 chrome/density):** deterministic rail/file/outline/tabs/editor and PDF toolbar
   width/overflow, show useful actions at wide width, named reachable controls at compact width.
   Respect existing 4 pt inter-pane gap unless separately accepted, History caption row/gutter,
   native fallback, drag/hitboxes, checked close, Code|Visual and build/freshness controls.
   Test zero source edits on navigation, focus and resize; compare idle/typing/resize p50/p95
   without extrapolating headless numbers to native.
4. **M1a (R1 reachability first):** can follow reconciled M0 alongside separately isolated
   visual work; add **aliases only** using existing checked handlers/predicates with no legacy
   deletion until mouse/keyboard/AT replacement passes. Keep recovery prominent even with no
   document, active File actions distinct from explicit folder/row targets, References
   globally named including Typst/no-project library where supported, transient Vim/retex
   distinct from Settings draft/Save, current Review/AI/PDF/export trust and guards.
   M1b grouping follows tested M1a, M2 exact route matrix + keyboard/AT/compact checks
   (with VUX-4 visual treatment); no second styling implementation. Continue VUX-3/4/5 then
   VUX-6 acceptance using the original roadmap; no new functionality hidden inside navigation.

**Review/approval boundary:** every slice has a separately reviewed PR, exact base/head,
risk class, evidence with limitations, unchanged `REQUIRE_SNAPSHOTS=1 ./scripts/security-check.sh`,
both CI green and no unresolved P1/P2 before merge. No self-review or weaker gate; native
release evidence stays explicit. R1 here changes only routing/style, not security semantics.
New persistence/source-write/registry/network or AI scope requires a separately approved
R2 threat-check/negative-test plan and independent review; build permission/confirmation,
dependency/revision/CI/release policy, new backend/native extra viewer or cloud service
decisions are separate human-approved R3 work (see [Secure SDLC](SECURE-SDLC.en.md)).
Approval of prior targeted R2 fixes does not authorize the future features.
