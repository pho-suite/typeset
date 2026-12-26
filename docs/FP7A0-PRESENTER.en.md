# FP7a-0 — existing Presenter lifetime (R2)

This slice fixes the existing fullscreen Presenter only, not FP7's proposed
non-fullscreen secondary window. One existing PdfPane renderer/worker,
controls, native fullscreen builder, root Present menu and navigation keys are
retained. No new process, dependency, viewport type, layout/geometry
persistence, trust/build permission, source write, export, clipboard,
annotation or network operation.

Before this slice, an unowned presenting boolean could remain true after
successful project/main replacement, allowing the old extra window to show an
unrelated new project. A fixed viewport ID also did not distinguish successive
opens. The root close confirmation must not also stop a presentation when the
user cancels it.

## Four threat questions

1. **Untrusted input:** project/root/main identity, PDF pathname/content,
   pending/late/failed/cancelled work and close/key events from different
   viewport opens. At explicit Present, require an accepted checked displayed
   PDF (file pin, fingerprint and display generation); a pending/failed
   replacement cannot open a new Presenter using old pixels.
2. **Boundary:** each open owns its own transient viewport ID and exact
   accepted artifact; recheck the pinned project/main and accepted
   generation/Arc/content receipt before painting. Only the normal accepted
   load may update this receipt within the same actual project/main. The
   narrower root-identity check permits already-rendered previous pixels
   during same-project reload/failure; never grants a file read, SyncTeX,
   export or current-PDF authority. New code opens no arbitrary PDF path and
   introduces no loader. Recheck actual regular-file provenance for a new
   open; existing F07 source-name and same-inode race limitations remain.
3. **Loss/leak:** close/invalidate the owned auxiliary view on successful
   actual project/main change, Dashboard/History or approved quit, before
   accepting any new PDF; keep it unchanged on failed or cancelled dirty
   release. Never send a Close to ROOT or a later open. Same-project
   pending/failed old preview remains labelled previous, adopted or stale
   source gets its existing named warning, with notes/overlay subject to
   existing accepted/current freshness restrictions. A dirty-release modal
   owns root Escape; normal presenter root page keys and the documented root
   Escape stop remain. Root Cancel is handled after root controls, only for the
   same eligible open, with modifier-free raw/unused toolkit Cancel; Settings,
   palette, popup, focused text and cancelled release cannot spill into
   Presenter. Prior root-pass live text candidate identity (including the
   exact active source editor in default Code and Visual) covers egui
   clearing focus before App::ui; nothing is persisted, and a fresh
   subsequent free Escape remains available. A focused owned child can close itself while a root release
   confirmation remains pending, without answering that decision. An embedded
   callback does not treat root native Close/key events as child events. No source, clipboard, annotation, export or trust mutation.
4. **Proof:** private synthetic PDFs A/B and same-project replacements with
   actual parsed distinct text; pending/cancel/failure/late results;
   source write checks; approved/cancelled dirty project switch and root quit,
   same-root main change, Dashboard/History/active project close,
   failed open; owned close ID replay, root page navigation/Escape and
   AccessKit-visible stale warnings, focused Settings/palette/source text
   (default Code, Visual and raw TextEdit fallback), free root unmodified vs
   modified Escape, and distinct synthetic child-viewport
   raw/intent Cancel while a dirty root confirmation is pending. Checked root replacement and main
   mismatch tests separate previous-project identity from current-file
   authority. Existing real synthetic SyncTeX notes-generation regression
   must remain green.

## Acceptance and rollback

Run targeted engine and UI Presenter cases, full security gate, independent
review and both CI checks on exact SHA. Headless/parser and embedded view
checks cannot prove a native extra window opened, closed or focused correctly.
Native QA remains separate: clean packages on Linux X11/Wayland, Windows and
macOS; fullscreen enter/exit, monitoring/DPI, close/quit Cancel and approval,
project/main switch, old PDF warning and current notes, real keyboard/AT and
worker shutdown. No underlying renderer-memory/latency guarantee.

Rollback by reverting this slice's app boundary and tests as a unit. No
migration/persisted Presenter state or cleanup of PDFs, user source, recovery
or history. Preserve the shipped PDF/Presenter behavior and outstanding native
QA requirements. FP7a-1 non-fullscreen viewer remains a distinct human R3
decision; this does not authorize it.
