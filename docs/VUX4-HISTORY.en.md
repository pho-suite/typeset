# VUX-4 History R0 — real synthetic screen baseline

[Tiếng Việt](VUX4-HISTORY.vi.md) · [Visual roadmap](OVERLEAF-UX-ROADMAP.en.md)

**Status:** test-only candidate; actual execution and raster evidence pending. No History runtime or visual changes in R0. Preserve the owner's rounded separated panes and Typeset logo palette. A later measured UI-only PR may refine panel density/navigation after review; this does not approve changes to History restore, storage, checkpoint, source or permissions.

The private fixture uses the production-default LineEditor and actual local checked PDF, then captures three real saved source versions through existing history.capture/list/label. Version 2 is labelled; one file is present only in Version 3. Its absence on the other side is not interpreted as creation/deletion. Reload the clean active source and add a dirty Current buffer; keep disk and snapshots separate.

- 28 populated geometry cases: 900×600/1024×768 logical at 100/125/150%, EN/VI light/dark; 1920×1080 at 100%, both languages/themes. Record actual AT and clipped widget hit rectangles, full rendered text/clip, header, file/timeline row extents and measured diff scroll clip. History has no dedicated footer, so record last timeline row/viewport gap rather than inventing a footer. Negative visual observations remain observations.
- Eight compact/wide actual pointer and keyboard cases: From/To real timeline and stable ID after Labels filter/Refresh, add/rename label typing and Cancel/Escape (never Save), restore **confirmation only** for selected To and Cancel, one-sided file selection, dirty Current/explicit Refresh current with no Restore affordance, Back or Escape. Confirm revision, buffer/dirty/caret, disk, snapshot map/entries and PDF identity unchanged.
- Opt-in 32 real Vulkan images: five 900×600 scenes (saved diff, labelled filter/rename, dirty Current, one-sided path, restore-confirm only) × four language/theme combinations, four wide saved diffs, eight at compact 125/150%. Capture synthetic state only to new ignored private outputs; no snapshot goal/golden update. Keep existing fail-closed inaccessible/missing snapshot-side test and native titlebar History acceptance separate.

No native WM/IME/accessibility sign-off, restore execution, source write outside fixture setup, compiler, network or user project.
