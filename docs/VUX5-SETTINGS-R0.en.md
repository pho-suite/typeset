# VUX-5 Settings R0 — synthetic dialog baseline

Status: **prepared test-only baseline; execution and measurements pending**. This does not implement Settings changes or close the VUX-5 acceptance checklist.

## Boundaries

The harness renders the actual application Settings dialog host using a disposable synthetic LaTeX or Typst project, LineEditor and a generated PDF. Preferences enter the application as an explicitly assembled synthetic draft (including fictional AI providers/models/URLs/key availability and dictionary names). This is **not** a test of the live Settings entry route: that route can read environment keys and the system keychain even from a non-AI tab. It is intentionally not invoked. The real dialog's tabs, controls, keyboard/accessibility events, scroll and dismiss routes run after this setup.

No Save, key Remember/Forget, Send, reference-library opening/picker, real compiler, real user project, network or real settings persistence. The draft may change only inside the host. Test assertions compare live app preferences, source/revision/dirty status, private recovery and UI-settings/registry file bytes, build state and accepted PDF before/after activity. The actual reference action and AI key actions are observed but not activated. No production, goldens, dependencies or color/pane tokens are changed.

The normal control test invokes one exact ignored child of its own test binary with a fresh private temp/home/XDG directory and scrubbed environment. The child owns its PID-scoped test settings path and runs all three matrices, avoiding races with unrelated parallel CI tests. The raster entry remains separate and opt-in.

## Planned evidence

- 168 page observations: six Settings tabs across 28 EN/VI, light/dark, 900x600 and 1024x768 @ 100/125/150%, plus 1920x1080 @ 100%. Record retained AT separately from registered widget bounds, clipping/hit evidence, focus and actual matching text paint. Record AI scrolling only through physical wheel events.
- 16 compact variant observations: missing dictionaries, unavailable AI, Typst and non-draft-capable LaTeX selections. Assert disabled/enabled semantics on their real controls.
- 8 real control flows: pointer/AT/keyboard tab and draft changes, Cancel/close-overlay/Escape dismissal, source/live settings invariants and explicitly synthetic reopen. Real keyboard focus and route outcomes are recorded; a missing geometry/paint/route is not a successful pointer test.
- 40 opt-in actual Vulkan images, private ignored target directory: 24 base compact pages, 4 Typst compiler pages, 8 compact variant/after-wheel observations, 2 wide AI and 2 scaled AI. No snapshot updates.
- Native entry/real keychain/provider interactions, assistive technology and native three-OS acceptance remain separate and unverified.
