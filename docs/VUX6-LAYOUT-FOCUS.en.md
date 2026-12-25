# VUX6 R1: Escape returns to Layout

[Tiếng Việt](VUX6-LAYOUT-FOCUS.vi.md) · [R1 evidence](VUX6-LAYOUT-FOCUS.manifest.json) · [Historical R0](VUX6-FINAL-SYNTHETIC.en.md)

In the workspace, press Escape inside the top-bar **Layout** menu: the menu closes and keyboard/assistive focus returns to the same Layout button. In Focus mode, the first Escape closes only the menu; a second Escape leaves Focus mode. Clicking outside or choosing a layout does not force focus back to the button.

The handler is local to the top bar. The current enabled button must own the exact open popup and no dialog, lifecycle decision or command palette may own Escape. It consumes the existing unmodified Escape/Cancel, closes that popup and requests Craft focus after the opener registers in this pass. It does not keep an opener ID for later. No change to View → Layout, menu actions, widths, colors, panes, keyboard bindings, dependencies or storage.

## Verification

- The test-only red commit reproduced the historical result: the actual popup closed in **36/36**, but none of the three opener-focus signals returned (**0/36**); the More comparator returned all three **36/36**. The new source returned **36/36** for AccessKit, egui and Craft together. The test first focuses an actual row of that exact popup.
- 900×600, 1024×768 and 1366×768; 100/125/150%; English/Vietnamese; light/dark. Each case exercises a pointer-opened Layout menu, then uses either Enter on its focused button or AccessKit activation in Focus mode (18 each), and tests the two separate Escape presses.
- Representative compact and wide profiles cover pointer-outside dismissal, selecting Editor only and Split view, opener toggle, resizing across the compact boundary, Escape in the command palette, and no deferred focus grab. A pass-level probe of the real top bar confirms that a host dialog or pending confirmation retains its Escape; it does **not** claim to render/dismiss those surfaces. Separately, the full workspace exercises the actual Keyboard shortcuts modal and Escape on two M2 profiles. One wide synthetic system-title layout also returns focus; it uses no native window.
- All 36 popup rectangles and all 324 role/label/target/clip/hit records match R0 and the freshly reproduced red run. All fixtures retain the same source bytes, buffer, revision, caret/selection, PDF identity/generation and private recovery contents. Tests use an offline masked-home namespace and exact isolated children. No user project, compiler, native dialog, display/GPU, external output or golden update.
- Focused shell regression, M2 route inventory, existing host-Escape regression, mixed-size PDF matrix, unchanged static policy, fmt/i18n and strict workspace all-target Clippy: see [the manifest](VUX6-LAYOUT-FOCUS.manifest.json) for exact tested sources and logs. Integrated full gate/CI and native OS/AT acceptance are separate.

An exploratory attempt to render Word Count hit its separately tracked strict/debug ID-clash diagnostic. About also reached an ID clash while Craft measured its label. Neither was treated as a passing native modal or fixed by suppressing a warning. Popup density and splitter-label localization remain outside this change. Rollback: revert this R1; there is no state migration.
