# PHO Typeset design system

**Tiếng Việt:** [DESIGN-SYSTEM.vi.md](DESIGN-SYSTEM.vi.md)

**Updated:** 2026-12-17. Mandatory rules for every UI: colour, sizes, type, icons, widgets,
keyboard and accessibility. Planned work is in [UI-PLAN.vi.md](UI-PLAN.vi.md).

## 1. Principles

1. **One colour source:** only `crates/ui-egui/src/theme.rs` creates `Color32`; `scripts/ui-check.sh`
   blocks raw colours elsewhere.
2. **Semantic:** use `theme::tokens(ui)` by role (layer, text, state), not by colour name.
3. **One widget set:** buttons, badges, dialogs from `craft-ui` (through `components.rs`/`icons.rs`);
   rail, tabs, rows, toggles drawn in `widgets.rs`. Screens do not build their own widgets.
4. **Keyboard and AccessKit** for every control: focus, Enter/Space, name, role, state.
5. **Both themes** light/dark are always checked together.
6. **Clean-room PHO identity:** never copy code, logos, exact colour specifications or assets from Overleaf/TexCraft. The owner-requested visual direction may reference observed palette roles, button hierarchy and layout to derive an original accessible PHO palette. See [OVERLEAF-UX-ROADMAP.en.md](OVERLEAF-UX-ROADMAP.en.md); the implementation rules and current token table stay in force until separately reviewed visual PRs merge.
7. **Strings** go through `i18n::t`/`i18n::tf`; add the Vietnamese row to
   `crates/ui-egui/i18n/vi/pho-typeset.tsv`; missing rows show English.

## 2. Colour (`theme::Tokens`)

Taken from `craft-theme` (the suite default theme, Compact, Small text). Only `theme.rs` knows the
values.

### 2.1. Four background layers

| Layer | Used for | Dark | Light |
|---|---|---|---|
| `frame` | Window background, top bar, rail, status bar, gap between panes, open tab | `surface.background` | `surface.panel` |
| `surface` | Side panel, editor, toolbar, card, dashboard table, dashboard sidebar | `surface.canvas` | `surface.sunken` (white) |
| `canvas` | Background behind a PDF page | `surface.canvas` | `surface.canvas` |
| `raised` | Menus, popups, dialogs, toasts, equation preview | `surface.raised` | `surface.sunken` + border + shadow |

### 2.2. Rules, text, state

| Token | Used for | Source |
|---|---|---|
| `separator` | Rule between regions, card/menu border | dark `surface.panel`, light `line.border` |
| `divider` | Rule on raised layers: under dialog titles and between dialog columns, menu separators (in dark `separator` matches `raised`) | `line.divider` |
| `control_border` | Field, checkbox border, hover stroke | dark `text.muted`, light `text.faint` |
| `text_primary` / `text_secondary` / `text_muted` | Main text / secondary and hints / faint | `text.normal` / `muted` / `faint` |
| `accent`, `on_accent` | Primary button and text on it | `accent.strong`, `text.on_strong` |
| `accent_text` | Selected icon, selection bar, links | `accent.text` |
| `hover`, `pressed`, `selected` | Item states (faint, usable on every layer) | `text.normal`/`accent.strong` with alpha |
| `success`, `warning`, `error` | Build, diagnostics, toasts | `status.*.fg` |
| `focus_ring` | 2 px focus ring | `line.focus` |

Specialised colours have their own functions in `theme.rs`: syntax palette, PDF page, PDF search
highlight, selection/SyncTeX, current line and editor gutter.

### 2.3. Contrast (test `tokens_meet_contrast_on_every_layer`, both themes)

- `text_primary`, `text_secondary` ≥ 4.5:1 on all four layers; `control_border` ≥ 3:1 on all four
  layers.
- Text ≥ 4.5:1 and `accent_text` ≥ 3:1 on `selected`/`pressed` overlaid on `frame` and `surface`.
- `success`/`warning`/`error` ≥ 4.5:1 on `raised`; `on_accent` ≥ 4.5:1 on `accent`.
- `separator` ≥ 1.15:1 on `frame`/`surface`; `surface`, `raised`, `selected` separate from the
  background by ≥ 1.1:1.
- The syntax palette has its own test. A new colour needs a new assertion.

## 3. Sizes, spacing, type

Every size is a multiple of the **4 px grid** (`theme::size::UNIT`). Bars keep fixed heights.

| `theme::size` | Value | Used for |
|---|---|---|
| `TOP_BAR` / `TAB_BAR` | 36 / 32 | Menu + project name; tab row |
| `TOOLBAR` | 36 | Editor toolbar and PDF toolbar (equal) |
| `STATUS_BAR` | 24 | Status bar |
| `RAIL` / `RAIL_BUTTON` | 44 / 36 | Left rail and each button cell (hit area ≥ 24) |
| `ROW` | 28 | File tree, outline and list rows |
| `SIDE_PANEL` / `PDF_PANE` | 272 / 480 | Default widths, resizable |
| `PAD` | 8 | Horizontal padding inside panels/toolbars |

- **Spacing** (`theme::spacing`): 4, 8, 12, 16, 24, 32. Default item spacing (8, 6).
- **Radius** (`theme::radius`): `SM 4` small things, `MD 4` controls, `CONTAINER 8` cards/tables,
  `PANE 6` shell panes (rail + file panel, editor, PDF), `FLOATING 8` menus/popups/toasts,
  `DIALOG 12`, `PILL 99` status badges. Corner radii of egui widgets (buttons, menus, windows) are
  set in `theme::install`.
- **Elevation** (`theme::elevation`): only two shadows — `floating` (y 4, blur 12) for
  menus/popups/toasts, `dialog` (y 12, blur 32). Cards and panes cast no shadow.
- **Motion** (`theme::motion`): `FAST 0.1 s` hover/press, `MEDIUM 0.12 s` opening menus/folders
  (egui's `animation_time`), `PANEL 0.16 s`. Hand-drawn widget hover fades with `FAST`.
- **Type** (`fonts.rs`, sizes from `theme::text`):

  | `TextStyle` | Font | Size |
  |---|---|---|
  | `Heading` (`fonts::HEADING`) | Inter SemiBold | 24 |
  | `fonts::title()` | Inter SemiBold | 16 |
  | `Body` | Inter Regular | 13 |
  | `fonts::label()`, `Button` | Inter Medium | 13 |
  | `Small` | Inter Regular | 12 |
  | `Monospace` | JetBrains Mono | 13 (editor 10–22) |
  | `fonts::code_small()` | JetBrains Mono | 12 |

  `theme::text::MICRO 10` is only for numbers in badges and page numbers under thumbnails. Do not
  call `.size(..)` in screens; use `.text_style(..)`, `.small()`, `fonts::semibold(..)`.
- **Control** height `size::CONTROL 28` (`interact_size`); scroll bars hide at rest and show at 35%
  opacity near the pointer. `ui.horizontal` uses this height as minimum: text-line regions (diff,
  log) reset `interact_size.y` to the line height.
- Separators are 1 px hairlines (`theme::rule`, `theme::bottom_rule`), not `ui.separator()`.

## 4. Icons

- **Fluent UI System Icons Regular 24** (MIT), 52 SVGs in `crates/ui-egui/icons/fluent/`,
  registered as a craft-ui app icon set with the `fluent_` prefix (`icons::install`). Each role has
  its own official glyph and pinned SHA-256 in `manifest.json`; the full licence is in `ATTRIBUTION.md`.
  Native caption conventions and the PHO brand are retained; legacy Material assets are not registered.
- `icons.rs` names icons by meaning (`FILE`, `FOLDER`, `BUILD`, `SEARCH`…); the
  `every_icon_exists_in_the_pho_ui_set` test blocks wrong names.
- `icons::icon_button` retains its 24×24 hit target and required tooltip/AccessKit label; the
  existing Craft Tool glyph role compensates the original Fluent viewBox padding without changing
  SVG bytes. Native caption marks retain the control glyph role.
- Hand-drawn widgets use `widgets::paint_symbol` (through `craft_ui::primitives::paint_icon`): rail
  glyph 22, row glyph 18 in the existing 16 pt column, tab close 16, disclosure 14 in its unchanged
  16 pt column. Glyph side is independent of layout and hit bounds.

## 5. Widgets

The component ("kit") set is in `components.rs`; every screen uses only the kit and the navigation
widgets in `widgets.rs`. See them all, in every state, in both themes:
`cargo run -p pho-typeset -- --gallery` (`gallery.rs`, a developer screen, not translated).

| Kit (`components::`) | Source | Used for |
|---|---|---|
| `button`, `button_with` (`Kind::Primary/Secondary/Ghost/Danger`, `Density::Compact/Regular`, icon, enabled) | craft-ui `Button` | Every text button; `primary_button`/`secondary_button`/`danger_button` call through here |
| `split_button`, `split_button_icon` | craft-ui `SplitButton` | Compile ▾ (markable entries, heading, separator) |
| `segmented` | craft-ui `Segmented` | Severity filter in Problems |
| `switch` / `checkbox` | craft-ui `Switch` / `Checkbox` | Settings that apply immediately / choices in forms, lists |
| `check` | craft-ui `Checkbox` without text | Row checkbox in a table; the screen-reader name is provided by the caller |
| `text_field` | craft-ui `TextField` | Simple input; search boxes are `field` with `search: true` |
| `field` + `FieldOptions` | craft-ui `TextField` | Every other input: placeholder, full row (`fill`) or fixed width (`width`), take focus, monospace (`mono`); returns `submitted` (Enter) and `changed` |
| `select` | craft-ui `Select` | Every dropdown (Settings, spelling language); width equals the longest entry and at least one field length, so inputs in a column align |
| `widgets::split_action` | hand-drawn from tokens | Compile button: 4 pt rectangular accent `size::SLIM` (24), icon + label, full-height divider, 26 px arrow part opens a craft-ui menu; separate hover and press per part |
| `widgets::count_over` | hand-drawn | Error/warning count overlaid on the log button corner |
| `menu_button` | craft-ui `Button` + `trailing_icon` | Quiet button that opens a menu (zoom, heading level): text then arrow icon, no ▾ character; `room_for` keeps the width |
| `widgets::toolbar_switch` | hand-drawn | 2–4 choice switch in a toolbar (Code/Visual): pill track high `size::SWITCH`, measures text so nothing clips, each cell is a radio for AccessKit |
| `select_with(.., fill)` | craft-ui `Select` | Select filling a Settings row's control column so select and field share both edges |
| `badge` (`Tone`), `count_badge` | craft-ui `Badge` | Status, tags, counts (`99+`) |
| `progress`, `spinner` | craft-ui | Progress, running |
| `kbd` | hand-drawn from tokens | Keycap shortcuts: `frame` background, faint control border, darker bottom edge |
| `switch_named` | craft-ui `Switch` | Textless switch in a Settings row; screen-reader name is the row title |
| `dialog_footer`, `dialogs::AppDialog` | craft-ui `Button`, `DialogHost` | Dialogs |
| `section_title`, `card`, `empty_state`, `empty_state_with`, `skeleton` | hand-drawn from tokens | Group title, container, empty state (one or more actions), loading |
| `problem_card` | `card` + `badge` | One build error: severity, file:line, message, detail; the whole card is a button |
| `chip` | hand-drawn (egui) | Command suggestion while typing; focus by egui id |
| `brand_mark` | rasterised bundled logo (`assets/brand/pho-typeset.svg`) | PHO Typeset mark, 24 px square |
| `menu_item`, `menu_item_key`, `menu_check`, `menu_radio`, `menu_separator`, `menu_heading`, `chord` | hand-drawn from tokens | Every menu row: label, tick/dot column, platform shortcut (`chord("S")` = Ctrl+S / ⌘S); MenuItem/MenuItemCheckBox/MenuItemRadio roles |

The kit also has `button_icon`, `multiline_field`, `wordmark`, `brand_mark_on`, `theme_menu`,
`source_snapshot` and `menu_for` in `components.rs`.

| Navigation (`widgets::`) | Used for |
|---|---|
| `rail_tab` / `rail_button` | Rail: switch side panel (Tab) / open another view (Button) |
| `editor_tab` | File tab; separate close button; dot = unsaved |
| `row` / `row_with_role` / `disclosure_row` / `persisted_disclosure` | File tree (TreeItem), outline, dashboard nav, History files |
| `toggle_icon` | On/off on the PDF toolbar |
| `KeyNav` | Arrow keys for lists/trees |
| `icons::icon_button` | Icon-only button (craft-ui `IconButton`) |

**Shared states:** hover, press, selection come from craft-theme's `state.hover/pressed/selected` —
same colour as craft-ui controls, so a selected row and a selected segment look alike (neutral grey).
Accent colour appears only in the 3 px selection bar (`accent_text`: left edge for rail/rows, bottom
edge for tabs) and selected icons. Item text brightens to `text_primary` when selected or holding
the caret. Focus = 2 px `focus_ring`. AccessKit reports selection with `selected`.

**Click:** kit buttons and `icons::icon_button` return craft-ui's `ButtonOutput`; call `.clicked()`
on it (covers Enter, Space, AccessKit), not on `.response`. Menus opened from kit buttons use
`components::menu_for(&button)`. Window-level Escape is read with `widgets::escape_pressed`.

**Toolbar:** groups are separated by `theme::vrule`; groups that must keep order in a right-to-left
layout use `widgets::fitted`.

**Shapes (PHO Fluent-inspired, while retaining the Overleaf workflow):** text buttons use 4 pt
control corners (Primary, Secondary, Danger, Ghost, and the 24 px Compile bar with a 26 px arrow
part and full-height divider). Toolbar switches (Code | Visual) retain the 26 px pill track with
the selected part in accent colour. `radius::MD` = 4 px also applies to fields, selects, icon buttons (craft-ui hover area
follows the button radius), tabs, rows, page number box. Status badges (main, LaTeX, Built, error
count on the log button) and switch tracks are pills (`radius::PILL`). Cards/panes `CONTAINER 8`
(Overleaf keeps them flat; here rounded following the VS Code-like request); menus/toasts
`FLOATING 8`; dialogs `DIALOG 12`. craft-ui receives the rule through `theme::root_env`
(`RadiusOffset` +1 for controls 3 → 4 px).

**`KeyNav`:** registers each row in display order, then `finish`. ↑/↓ row by row, Home/End
first/last, → opens a folder or moves to its first child, ← closes a folder or moves to the parent;
the focused row scrolls itself into view.

**No raw egui widgets remain in screens:** the ratchet in `scripts/ui-check.sh` is locked at 0.

### 5.1. Rules by type

- **Buttons:** disabled buttons are still readable; destructive actions use `danger_button` and
  always confirm.
- **Fields:** the label is always visible above; placeholder is only an example; error = `error`
  text + live region.
- **Dialogs:** visible title; focus on the first control; Tab stays inside the dialog; Esc closes
  when no data is lost; no nested dialogs.

## 6. Layout

### 6.1. Dashboard

File/Edit/Help menus. Sidebar (`surface`): All projects, Templates, Workspace, Archive, Trash, tags;
Open folder… and Open sample at the bottom. Content on `frame`: `HEADING` title, search box, New
project button, project table as `surface` cards (select, name + path, last modified, ⋯ menu).
The search is bounded to 440 logical points, keeps its left edge aligned with the content and
reserves the measured localized New project button at the right edge. When there is no room for
a 160-point search and the complete button, stack the existing controls without changing their
order or the independent project/template queries. The empty-state actions remain contextual.

### 6.2. Editor

```text
┌ top bar: File Edit View Insert Format Help │ project name ▾ │ History  Layout ┐
│rail│ side panel        │ tab │ toolbar          │ Compile ▾ … page  zoom │
│    │ file tree         │ editor Code / Visual  │ PDF on canvas          │
│    │ ▸ File outline    │                       │                        │
└ status bar: build state │ Ln, Col │ word count │ engine ┘
```

- Toolbar: `size::PAD` margins on both sides, 4 px between buttons in a group, `theme::vrule`
  between groups; all controls are the same height (icon buttons 24, Compile bar and switch 26).
  Formatting row: [Undo Redo] | [H⌄] | [B I …] … [Code Visual] | [Find Settings].
- PDF toolbar (following Overleaf): [Compile ▾] | [Log] [Export] … [Invert colours] [↑ ↓] [page box
  / N] [− +] [zoom ⌄]. The page box always shows; other groups show in the order −/+, ↑/↓, invert
  colours while there is room, and are always in the zoom menu for narrow panes. Icon buttons
  24 px, 4 px within a group, 8 px between groups.
- The left panel header row is exactly as tall as the editor tab row so the two rules meet; header
  text aligns with tree-row arrows.
- A disabled Primary or Danger button is drawn like a disabled Secondary button (`button_with`).
- Danger: deep red `#C5362C` with white text in both themes (pinned `StatusBadSolid*`,
  `TextOnStatus` in `theme::root_env`), as Primary is deep blue with white text.
- Dialogs: craft-ui `control` margin so the title row and X button balance; Settings is a fixed 720
  wide, every row is a title + description on the left and a control on the right (select, field,
  switch sharing the right edge); choice fields state the real default clearly, e.g. "Project
  default (Latexmk)".
- Empty lists use `empty_state` (icon, title, one sentence, a fill action if any), never an
  "0 items" count line.
- craft-ui field/select/checkbox borders are pinned to `text.faint` (light) / `text.muted` (dark)
  through `theme::root_env`, the same as `control_border`, reaching 3:1; the theme's original border
  is only 1.9:1 and 2.7:1.
- The three content blocks (file tree, editor, PDF) are three `surface` cards rounded on all four
  corners with `radius::CONTAINER`, separated from each other and from the status bar by a
  `size::UNIT` `frame` gap; no divider inside the gap. The code background follows the card's bottom
  corners. The PDF card uses `canvas` as background, the `surface` toolbar strip rounds its two top
  corners, and the page and log inset by half the radius so no square corner shows.
- Rail (`frame`): File tree, Project search, Bibliography; Settings, Help at the bottom. Problems is
  not on the rail: opened by the log button next to Compile.
- Side panel and editor are `surface` rounded `PANEL`, 3 px `frame` gap between them.
- Editor toolbar: Undo/Redo, heading ▾, B, I, ⋯; Code/Visual; editor settings; find.
- PDF toolbar: Compile (split, engine picker), log, download PDF, thumbnails, invert colours, page
  ↑↓ + number box, zoom − + and % menu.
- Layout: Split, editor only, PDF only (Layout menu).

## 7. Keyboard

| Key | Action |
|---|---|
| `Ctrl/Cmd+S` (`+Shift` = save all) | Save |
| `Ctrl/Cmd+Enter` | Compile (like Overleaf) |
| `Ctrl/Cmd+B` / `Ctrl/Cmd+I` | Bold / italic selection |
| `Ctrl/Cmd+F` / `Ctrl/Cmd+Shift+F` | Find / find and replace in file; `F3`, `Shift+F3` next/previous |
| `Ctrl/Cmd+Shift+G` | Find in project |
| `Ctrl/Cmd+O` | Open project |
| `Ctrl/Cmd+W`, `Ctrl/Cmd+Tab`, `Ctrl/Cmd+1…9` | Close tab, switch tab, go to tab n |
| `Ctrl/Cmd+=`/`-`/`0` | Zoom PDF in/out/fit width |
| `Ctrl/Cmd+Shift+L` / `Ctrl/Cmd+Shift+P` | Log / PDF |
| `F9` (debug builds only) | Toggle the frame-time HUD (`perf.rs`) |
| `Ctrl/Cmd+K` | Command palette (`palette.rs`): find commands and files; ↑/↓, Enter, Esc |
| `F12` | Go to definition |
| Tab to the PDF page, arrows, `Home`/`End` (`+Shift`), `Ctrl/Cmd+A`, `Ctrl/Cmd+C` | Reading cursor and text selection in the PDF |
| `PageUp`/`PageDown` | One page up/down by visible height (a Visual folded block by its own height) |
| `Tab`, ↑/↓, `Enter`, `Esc` | Suggestions: insert, choose, confirm, close |

Shortcuts that clash with egui's text-editing keys (`Ctrl+K` delete to line end, `Ctrl+W` delete
word, `Ctrl+U`, `Ctrl+H`) must be consumed (`consume_key`) before the editor draws, not only checked
with `key_pressed`. Never steal focus when a background build finishes; never keep focus outside a
modal.

## 8. Checklist before calling a UI done

- [ ] Only use the kit (`components::`) and `widgets::`; a new component goes into the kit and
      `--gallery`.
- [ ] Colour, size, radius and font size come from `theme`, no loose numbers.
- [ ] Strings go through `i18n::t` with a Vietnamese row.
- [ ] All states hover/pressed/selected/focus/disabled; hit area ≥ 24×24.
- [ ] AccessKit: name, role, state; live region for async results.
- [ ] Readable in both themes; contrast test when adding a colour.
- [ ] Walk the whole flow by keyboard; Esc/Enter correct.
- [ ] Empty/loading/error states present.
- [ ] Headless test for the main flow; snapshots (`snapshots.rs`) green — for a deliberate visual
      change run `UPDATE_SNAPSHOTS=1` and review the PNGs as you would code.
- [ ] Anything added to `--gallery` is sent to Codex and agy for review.
- [ ] Within the performance budget in UI-PLAN §5.
- [ ] `scripts/ui-check.sh` green (including the ratchet: raw widget count, literal
      spacing/radius/font sizes must not grow).
