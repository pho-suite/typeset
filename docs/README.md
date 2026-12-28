# PHO Typeset documentation

**Updated:** 2026-12-27. Documents separate implemented behavior, evidence and planned work; the status index records the audited main. Docs are in
Vietnamese and English: each topic below has a `.vi.md` and `.en.md` pair. The naming record is
not translated.

| Document | Tiếng Việt | English | Read it for |
|---|---|---|---|
| Product | [PRODUCT.vi.md](PRODUCT.vi.md) | [PRODUCT.en.md](PRODUCT.en.md) | What the app is, what works today, what is out of scope |
| Architecture | [ARCHITECTURE.vi.md](ARCHITECTURE.vi.md) | [ARCHITECTURE.en.md](ARCHITECTURE.en.md) | Crates, data flow, storage, commands, security, decisions, tech debt |
| Design system | [DESIGN-SYSTEM.vi.md](DESIGN-SYSTEM.vi.md) | [DESIGN-SYSTEM.en.md](DESIGN-SYSTEM.en.md) | Colour layers, sizes, type, icons, widgets, layout, shortcuts, UI checklist |
| UI plan | [UI-PLAN.vi.md](UI-PLAN.vi.md) | [UI-PLAN.en.md](UI-PLAN.en.md) | UI plan: verified Preview 2 baseline, Preview 3 lifecycle/UX (§1.1) and the Preview 4 backlog from the 10/12 review (§1.2), phases P0–P8 and V, performance budget, guards |
| Roadmap status index | [ROADMAP-STATUS.vi.md](ROADMAP-STATUS.vi.md) | [ROADMAP-STATUS.en.md](ROADMAP-STATUS.en.md) | Current audited main, runtime versus evidence/plan, pending PRs, native QA and next slices |
| Overleaf feature roadmap | [OVERLEAF-FEATURE-ROADMAP.vi.md](OVERLEAF-FEATURE-ROADMAP.vi.md) | [OVERLEAF-FEATURE-ROADMAP.en.md](OVERLEAF-FEATURE-ROADMAP.en.md) | Delivered local workflow versus conditional features and removed rich export |
| Overleaf UI/UX roadmap | [OVERLEAF-UX-ROADMAP.vi.md](OVERLEAF-UX-ROADMAP.vi.md) | [OVERLEAF-UX-ROADMAP.en.md](OVERLEAF-UX-ROADMAP.en.md) | Logo-violet, rounded separate panes, VUX/M2 synthetic versus native acceptance |
| Fast Auto Compile | [FAST-AUTO-COMPILE.vi.md](FAST-AUTO-COMPILE.vi.md) | [FAST-AUTO-COMPILE.en.md](FAST-AUTO-COMPILE.en.md) | FAC1/2 delivered scoped guards/render, FAC3–5 conditional; no speed claim |
| FAC0 benchmark | [FAC0-BENCHMARK.vi.md](FAC0-BENCHMARK.vi.md) | [FAC0-BENCHMARK.en.md](FAC0-BENCHMARK.en.md) | Historical smoke, merged test-only protocol and handoff; full matrix/actual capture NOT_RUN |
| FAC1/2 scoped evidence | [FAC1A-BUILD-PUBLICATION.vi.md](FAC1A-BUILD-PUBLICATION.vi.md) | [FAC1A-BUILD-PUBLICATION.en.md](FAC1A-BUILD-PUBLICATION.en.md) | Earlier publication slice; current scope and PR links in roadmap status |
| FAC2 visible raster | [FAC2A-VISIBLE-RASTER.vi.md](FAC2A-VISIBLE-RASTER.vi.md) | [FAC2A-VISIBLE-RASTER.en.md](FAC2A-VISIBLE-RASTER.en.md) | Visible-first raster baseline, limits |
| FAC3 R0 cache | [FAC3-R0-CACHE-EVALUATION.vi.md](FAC3-R0-CACHE-EVALUATION.vi.md) | [FAC3-R0-CACHE-EVALUATION.en.md](FAC3-R0-CACHE-EVALUATION.en.md) | Logical counterexample, fresh fallback; no runtime cache |
| M2 synthetic route QA | [M2-ROUTE-QA.vi.md](M2-ROUTE-QA.vi.md) | [M2-ROUTE-QA.en.md](M2-ROUTE-QA.en.md) | Exact synthetic command/route verification |
| VUX6 final synthetic QA | [VUX6-FINAL-SYNTHETIC.vi.md](VUX6-FINAL-SYNTHETIC.vi.md) | [VUX6-FINAL-SYNTHETIC.en.md](VUX6-FINAL-SYNTHETIC.en.md) | Final scoped headless workspace/PDF evidence, native separate |
| VUX-0a evidence | [VUX0A-BASELINE.vi.md](VUX0A-BASELINE.vi.md) | [VUX0A-BASELINE.en.md](VUX0A-BASELINE.en.md) | 32 synthetic workspace raster cases, 24 compact geometry cases, provenance and remaining QA |
| VUX-0b1 editor evidence | [VUX0B-EDITOR.vi.md](VUX0B-EDITOR.vi.md) | [VUX0B-EDITOR.en.md](VUX0B-EDITOR.en.md) | Five editor states, 48 real synthetic raster cases, 120 compact input/geometry cases; remaining menus/PDF/native QA |
| VUX-0b2a toolbar evidence | [VUX0B-TOOLBAR.vi.md](VUX0B-TOOLBAR.vi.md) | [VUX0B-TOOLBAR.en.md](VUX0B-TOOLBAR.en.md) | 32 real before captures, popup/formatting/Undo baseline |
| VUX-2b1 adaptive toolbar historical evidence | [VUX2B1-TOOLBAR.vi.md](VUX2B1-TOOLBAR.vi.md) | [VUX2B1-TOOLBAR.en.md](VUX2B1-TOOLBAR.en.md) | Actual direct/overflow geometry, 32 matched after captures, reviewed ordinary goldens, 22/22 post-copy comparisons; historical candidate evidence; merge status in current index |
| VUX-0b3b PDF Find observation | [VUX0B3B-PDF-FIND.vi.md](VUX0B3B-PDF-FIND.vi.md) | [VUX0B3B-PDF-FIND.en.md](VUX0B3B-PDF-FIND.en.md) | 12 real compact cases with clipped field/Close, source/PDF invariants, no geometry/native acceptance |
| VUX-0b4 Dashboard evidence | [VUX0B-DASHBOARD.vi.md](VUX0B-DASHBOARD.vi.md) | [VUX0B-DASHBOARD.en.md](VUX0B-DASHBOARD.en.md) | 32 private render cases, 28 geometry, 8 pointer flows and 4 dirty Resume; empty CTA label observation |
| VUX-3a Dashboard CTA | [VUX3A-DASHBOARD-CTA.vi.md](VUX3A-DASHBOARD-CTA.vi.md) | [VUX3A-DASHBOARD-CTA.en.md](VUX3A-DASHBOARD-CTA.en.md) | Actual 24 full-label/focus cases, 2 constrained stack cases, 32 matched captures; historical candidate evidence; merge status in current index |
| VUX-4 Review R0 | [VUX4-REVIEW-R0.vi.md](VUX4-REVIEW-R0.vi.md) | [VUX4-REVIEW-R0.en.md](VUX4-REVIEW-R0.en.md) | 28 actual geometries, 16 legacy/versioned fixture flows, 32 private captures; retain existing sidebar design |
| Libraries | [LIBRARIES.vi.md](LIBRARIES.vi.md) | [LIBRARIES.en.md](LIBRARIES.en.md) | Libraries in use, pinned revisions, candidates, cloud |
| Security | [SECURITY.vi.md](SECURITY.vi.md) | [SECURITY.en.md](SECURITY.en.md) | Threat model, security invariants and abuse cases |
| Secure SDLC | [SECURE-SDLC.vi.md](SECURE-SDLC.vi.md) | [SECURE-SDLC.en.md](SECURE-SDLC.en.md) | Secure SDLC and AgentDLC: risk classes, gates, agent rules |
| AI plan | [AI-PLAN.vi.md](AI-PLAN.vi.md) | [AI-PLAN.en.md](AI-PLAN.en.md) | AI boundaries, what exists (A0/A1/A2/A5), what comes later (A3/A4) |
| Toolchain setup | [TOOLCHAIN-SETUP.vi.md](TOOLCHAIN-SETUP.vi.md) | [TOOLCHAIN-SETUP.en.md](TOOLCHAIN-SETUP.en.md) | Installing Typst, TinyTeX and biber when a machine lacks them: sources, checksums, folders, UI and CLI |
| Feature names | [feature-names.md](feature-names.md) | — | Display name and trademark check |

Security reporting policy: [`SECURITY.md`](../SECURITY.md) (English).

## Screenshots

[Dashboard](images/dashboard.png) · [Code editor and PDF preview](images/editor.png) ·
[Visual editor and PDF preview](images/visual.png).

Captured 2026-12-27 from the packaged PHO Typeset 0.1.0 application built at
`b2f2317`, on an isolated Linux Xvfb display (1440×900 app window, English, dark
theme). These are actual application-window captures, not a normal desktop
session or mock-ups. The Dashboard is a fresh empty library; the editor images
use the original bundled sample and its PDF built offline outside the app with
shell escape disabled, then adopted from disk and displayed as unverified.

## Rules for these docs

- Describe what the code does now; mark planned work as planned.
- One home per topic: tokens in DESIGN-SYSTEM, decisions in ARCHITECTURE, plans in UI-PLAN. Link
  instead of copying.
- Update the "Updated" date and the facts when the code changes. Delete a document when it stops
  being true rather than keeping it as history.
- Keep the Vietnamese and English versions in step; add both language links at the top of each pair.
