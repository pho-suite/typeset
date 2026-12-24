# M1b — Command palette opening click (R1)

[Tiếng Việt](M1B-PALETTE-OPEN.vi.md) ·
[Root-menu baseline](VUX0B-ROOT-MENU.en.md) · [M0 route ledger](OVERLEAF-MENU-LEDGER.en.md)

The historical VUX-0b2b baseline observed View → Command palette via an
actual pointer click did not leave the palette open in 32/32 cases;
separate actual AccessKit activation and Escape passed 32/32. The
menu handler opens the palette earlier in the same frame than the
palette's own outside-click dismissal. Those historical results and
manifest remain unchanged.

**R1 scope:** the first actual display of a newly opened palette records
the egui cumulative frame number. Suppress only outside-pointer-click
dismissal during that opening frame, including any repeated layout
passes; the next frame has the original outside-click behavior.
Opening again resets the marker. Escape, chosen row handling, focus
setup/restoration, keyboard shortcut, command catalog and enabled
predicates are unchanged. No menu regrouping, new route/command ID,
source action, persistence, dependency, permission or network change.

**Regression proposal (execution pending):** strengthen the historical
matrix's actual View pointer and separate AT route to require the
palette's named, enabled, focused field to remain open, then Escape.
Add one actual compact/wide EN/VI case matrix (900×600 @125% EN light,
@150% VI dark; 1920×1080 @100% EN dark/VI light): pointer open and Escape;
pointer reopen followed by a separate click on a noninteractive
status-bar point outside the actual palette and current clipped input
regions; existing Ctrl/⌘ K then Escape with restoration to the previously
focused root; separate AT click then Escape. Verify synthetic file set
and bytes, open source text/dirty/revision, accepted Unverified PDF
identity/generation, locale/theme and build trust unchanged. Never press
Enter, invoke Compile, open pickers, select a command, or use a real
project. Existing guard/catalog and File-tail tests remain intact.
Local/full gate, independent review and native acceptance are separate.
