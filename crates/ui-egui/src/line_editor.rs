//! Spike for UI-PLAN P2b (`--line-editor`): a source editor that lays out a line only when it is
//! first needed and paints only the lines on screen, instead of egui's `TextEdit`, which copies
//! and re-measures the whole buffer on every keystroke.
//!
//! What it keeps from `TextEdit`, so the rest of the app does not notice the swap:
//! - the cursor and selection live in egui's [`TextEditState`] under the editor id, so the app's
//!   go-to-line, find, completion and format code that reads or sets them works unchanged;
//! - IME goes through the fork's [`ImeContextTracker`]: pre-edit text is shown in the buffer,
//!   a commit replaces it, surrounding text and the caret rectangle go to the platform;
//! - undo steps are the differences between frames, so an edit made by the app (format menu,
//!   rewrite, replace all) becomes one step like typing; typed characters merge into one step.
//!
//! Screen readers get text runs for the lines on screen (and the cursor's), the selection, and
//! the set-value, replace-selection and set-selection actions.
//!
//! Known gaps (spike): no cursor blink, Home goes to the line start (not the first non-blank).

use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
};

use egui::{
    Align2, CursorIcon, Event, EventFilter, FontId, Galley, IMEPurpose, Id, ImeEvent, Key, Rect, Response, Sense, Ui, Vec2,
    ime_context::{CommittedText, ImeContextTracker, ImeMutationStamp, ImeObservation, ImeTarget},
    output::IMEOutput,
    pos2,
    text::{CCursor, CCursorRange, LayoutJob},
    text_edit::TextEditState,
    vec2,
};

use egui::{accesskit, epaint::text::PlacedRow};

use crate::{highlight, text_index::TextIndex, theme};

/// AccessKit counts word starts in `u8`, so a text run holds at most this many chars.
const MAX_RUN: usize = 255;

/// The text runs of a row as column ranges, as egui's text widgets split them: one bidi level
/// each, at most [`MAX_RUN`] chars. `newline` adds the line's `\n` to the last run; a row
/// always has at least one run.
fn row_runs(row: &PlacedRow, newline: bool) -> Vec<Range<usize>> {
    let glyphs = row.glyphs.len();
    let total = glyphs + usize::from(newline);
    let mut runs = Vec::new();
    let mut start = 0;
    for at in 1..glyphs {
        if row.glyphs[at].bidi_level != row.glyphs[at - 1].bidi_level || at - start == MAX_RUN {
            runs.push(start..at);
            start = at;
        }
    }
    if total - start > MAX_RUN {
        runs.push(start..glyphs);
        start = glyphs;
    }
    runs.push(start..total);
    runs
}

/// The AccessKit node of run `run` of row `row` of line `line`.
fn run_id(editor: Id, line: usize, row: usize, run: usize) -> Id {
    editor.with(("text-run", line, row, run))
}

/// Room left of the text for line numbers, and the padding around the text; the same as the
/// classic editor's margins.
const GUTTER: f32 = 48.0;
const PAD: f32 = 8.0;
/// Width the classic editor leaves for the scroll bar when wrapping.
const SCROLL_BAR: f32 = 14.0;
/// Upper bound on events a macro may queue, so a self-replaying macro cannot loop forever.
const MAX_MACRO_STEPS: usize = 10_000;

/// One undo step: `removed` at `at` became `inserted`; the cursors are `(cursor, anchor)`.
#[derive(Clone, Debug)]
struct Edit {
    at: usize,
    removed: String,
    inserted: String,
    before: (usize, usize),
    after: (usize, usize),
}

pub(crate) struct Options<'a> {
    pub font: &'a FontId,
    pub palette: &'a highlight::Palette,
    pub typst: bool,
    pub wrap: bool,
    pub interactive: bool,
    /// Whether Escape stays with the editor (the completion list uses it).
    pub escape: bool,
    /// Misspelled words to underline, as char ranges of the current text.
    pub spelling: &'a [(usize, usize)],
    pub spelling_color: egui::Color32,
    /// Visual mode: lines away from the caret drawn formatted (`visual.rs`), the caret's own line
    /// as source.
    pub visual: bool,
    /// WYSIWYG mode: the caret's own line is drawn formatted too and edited through the displayed
    /// characters, keeping hidden markup.
    pub wysiwyg: bool,
    /// Active Session revision for a contextual structured action, only in Visual TeX.
    pub structured_revision: Option<u64>,
    pub structured_activation: Option<pho_typeset_engine::table_boundary::VisualEditActivation>,
    /// Read-free exact renderer context for Linux direct root-main source.
    pub exact_graphics: Option<(u64, pho_typeset_engine::table_boundary::VisualEditActivation)>,
    /// Sealed explicit selected-asset request installed after checked Apply.
    pub selected_asset: Option<pho_typeset_engine::asset_boundary::ExactAssetRequest>,
    /// Pictures for Visual's folded formulas and figures that are ready.
    pub pictures: Option<&'a crate::visual_assets::Ready>,
    /// Shown under a formula while it has no picture: why (builds not approved yet, or rendering).
    pub math_note: Option<&'a str>,
    /// Held source: never paint a cached Math image or request its worker.
    pub math_held: bool,
    /// A5 held source: do not paint or request legacy or exact figures.
    pub assets_held: bool,
    /// Vim keys: Normal mode swallows typing and interprets a small command set.
    pub vim: bool,
}

/// A laid-out line and whether its galley carries spelling underlines.
#[derive(Clone)]
struct Slot {
    galley: Arc<Galley>,
    underlined: bool,
    /// A formatted (Visual or WYSIWYG) line: the source byte, within the line, behind each
    /// character shown.
    map: Option<Arc<Vec<usize>>>,
    /// WYSIWYG hides a line that holds only structural markup (`\begin{itemize}`, `\centering`).
    /// Caret movement skips it; it takes no room.
    hidden: bool,
    /// WYSIWYG editable formatted line: source byte for each visual caret boundary, and each
    /// displayed character's source span (`None` for generated decoration).
    caret: Option<Arc<Vec<usize>>>,
    spans: Option<Arc<Vec<Option<Range<usize>>>>>,
    /// A WYSIWYG formatted line that is generated from elsewhere (`\maketitle`): its shown text
    /// is not source, so the caret stays at its end and edits do not touch the line's markup.
    locked: bool,
    /// A folded line's height when it is not the galley's: 0 inside a closed fold, the block's
    /// height on its first line.
    height: Option<f32>,
    /// What a closed fold's first line paints in place of its galley.
    block: Option<Block>,
}

type SemanticLine = (Arc<Vec<usize>>, Arc<Vec<Option<Range<usize>>>>);

/// The replacement a WYSIWYG selection applies: `insert` replaces the selected displayed
/// characters of `text`; `typed` lets consecutive plain typing merge into one undo step.
struct SemanticEdit<'a> {
    text: &'a mut String,
    insert: &'a str,
    typed: bool,
}

/// A picture or a table drawn for a closed fold (Visual).
#[derive(Clone)]
enum Block {
    /// A formula is a mask drawn in the text colour and centred, as display math is; a figure
    /// keeps its colours and starts at the text's left edge.
    Picture { texture: egui::TextureId, size: Vec2, formula: bool },
    /// Each row's cells with the columns each spans.
    Table { cells: Vec<Vec<(Arc<Galley>, usize)>>, widths: Vec<f32>, heights: Vec<f32> },
    /// The folded preamble: a full-width bar holding the line's text and a chevron.
    Bar { label: Arc<Galley> },
}

/// Space around a block, and inside a table cell.
const BLOCK_PAD: f32 = 6.0;
const STRUCTURED_ACTION_HEIGHT: f32 = theme::size::SLIM + BLOCK_PAD;

#[derive(Clone)]
pub(crate) enum VisualEditTarget {
    Table(Range<usize>),
    Caption(pho_typeset_engine::table_boundary::VisualCaptionScope),
    Asset(pho_typeset_engine::asset_boundary::VisualAssetScope),
    Formula(pho_typeset_engine::table_boundary::VisualFormulaScope),
}

impl VisualEditTarget {
    fn label(&self) -> &'static str {
        match self {
            Self::Table(_) => crate::i18n::t("Edit table cells"),
            Self::Caption(_) => crate::i18n::t("Edit caption"),
            Self::Asset(_) => crate::i18n::t("Change image"),
            Self::Formula(_) => crate::i18n::t("Edit equation"),
        }
    }

    fn identity_extent(&self) -> (&'static str, &Range<usize>) {
        match self {
            Self::Table(extent) => ("table", extent),
            Self::Caption(scope) => ("caption", &scope.graphic_line),
            Self::Asset(scope) => ("asset", &scope.graphic_line),
            Self::Formula(scope) => ("formula", &scope.physical),
        }
    }
}

#[derive(Clone)]
pub(crate) struct VisualEditRequest {
    pub target: VisualEditTarget,
    pub revision: u64,
    pub activation: pho_typeset_engine::table_boundary::VisualEditActivation,
    pub source_digest: String,
}

#[derive(PartialEq, Eq)]
struct StructuredActionIdentity {
    revision: u64,
    activation: pho_typeset_engine::table_boundary::VisualEditActivation,
    digest: String,
    cursor: usize,
    anchor: usize,
    extras: Vec<Range<usize>>,
}

pub(crate) struct Output {
    pub response: Response,
    /// The text changed by typing, IME, paste, cut or undo this frame.
    pub changed: bool,
    /// Primary and secondary cursor as char offsets, while focused.
    pub cursor: Option<(usize, usize)>,
    /// The primary cursor on screen.
    pub caret: Option<Rect>,
    /// Pictures Visual's folds would show and the app has not been asked for yet.
    pub wanted: Vec<crate::visual_assets::Asset>,
    pub exact_context: Option<pho_typeset_engine::asset_boundary::ExactAssetContext>,
    /// Character offset under a resting mouse pointer and its screen position.
    pub hover: Option<(usize, egui::Pos2)>,
    pub structured_request: Option<VisualEditRequest>,
}

/// What a file keeps while another file is shown: its undo steps and the text they apply to.
#[derive(Default)]
struct History {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    seen: String,
}

#[derive(Default)]
pub(crate) struct LineEditor {
    path: Option<PathBuf>,
    /// The undo history of every other file shown since start. A file changed while away (a
    /// reload, a replace in all files) comes back with that change as one more undo step.
    histories: std::collections::HashMap<PathBuf, History>,
    /// One galley per line, laid out on first use; `None` after an edit touched the line.
    galleys: Vec<Option<Slot>>,
    /// Visual mode and the line drawn as source (the caret's).
    visual: bool,
    wysiwyg: bool,
    raw_line: Option<usize>,
    /// Visual (LaTeX): the document's lists and folds, whether it matches the text, the fold the
    /// caret is in (drawn as source), the pictures asked for, and the picture generation drawn.
    scan: crate::visual::Scan,
    scan_valid: bool,
    open_fold: Option<usize>,
    /// A fold disclosure opened `open_fold` this frame; invalidate layouts after painting.
    fold_refresh: bool,
    structured_action_identity: Option<StructuredActionIdentity>,
    structured_action_generation: u64,
    wanted: Vec<crate::visual_assets::Asset>,
    pictures_generation: u64,
    exact_graphics: Option<(u64, pho_typeset_engine::table_boundary::VisualEditActivation)>,
    /// A file just shown, or Visual just turned on: a caret at the very start moves below the
    /// preamble, so the preamble starts folded, as Overleaf opens a document.
    after_preamble: bool,
    /// The text runs given to screen readers last frame: line, row and the run's first column.
    runs: std::collections::HashMap<accesskit::NodeId, (usize, usize, usize)>,
    /// Spelling underlines in bytes, sorted, and what they were made from.
    spelling: Vec<Range<usize>>,
    spelling_key: u64,
    layout_key: u64,
    /// With wrapping: the top of every line and the bottom of the last; empty when stale.
    tops: Vec<f32>,
    row_height: f32,
    wrap_width: Option<f32>,
    /// The text as of the last frame, to notice edits made elsewhere.
    seen: String,
    seen_valid: bool,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// The last undo step may grow with the next typed character.
    typing: bool,
    /// Byte range of the IME pre-edit text in the buffer.
    preedit: Option<Range<usize>>,
    ime: Option<ImeContextTracker>,
    /// Bumped when the document is replaced, for the IME target.
    epoch: u64,
    /// The x the caret keeps while moving up and down.
    desired_x: Option<f32>,
    /// Cursor and anchor in bytes, valid during [`Self::show`].
    cursor: usize,
    anchor: usize,
    /// Vim mode: enabled, normal rather than insert, visual mode (linewise or not), and the
    /// operator waiting for its second key.
    vim: bool,
    vim_normal: bool,
    vim_visual: bool,
    vim_linewise: bool,
    vim_pending: Option<char>,
    vim_count: Option<usize>,
    vim_search_input: Option<String>,
    vim_search: Option<String>,
    vim_search_forward: bool,
    vim_search_asking_forward: bool,
    vim_registers: std::collections::HashMap<char, String>,
    vim_macros: std::collections::HashMap<char, Vec<Event>>,
    vim_register: Option<char>,
    vim_unnamed: String,
    vim_recording: Option<(char, Vec<Event>)>,
    vim_replay_left: usize,
    /// Extra selections for multi-cursor editing, the text they match, and where to search next.
    extras: Vec<Range<usize>>,
    multi_pattern: Option<String>,
    multi_next: usize,
    /// Start offset of an Alt+drag rectangular (column) selection.
    column_anchor: Option<usize>,
}

fn hash_of(value: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Byte offset of char `chars` in `line`.
fn byte_of_char(line: &str, chars: usize) -> usize {
    line.char_indices().nth(chars).map_or(line.len(), |(byte, _)| byte)
}

impl LineEditor {
    /// Replaces the primary selection and every extra selection as one undo step. Returns whether
    /// the text changed.
    fn replace_many(&mut self, text: &mut String, edits: Vec<(Range<usize>, String)>, typed: bool) -> bool {
        if self.extras.is_empty() {
            let (range, insert) = edits.into_iter().next().unwrap_or((0..0, String::new()));
            self.replace(text, range, &insert, true, typed);
            return true;
        }
        let mut edits = edits;
        edits.retain(|(range, _)| range.start <= range.end && range.end <= text.len());
        edits.sort_by_key(|(range, _)| range.start);
        if edits.is_empty() {
            return false;
        }
        // Overlapping selections cannot be replaced independently; keep the first.
        let mut kept: Vec<(Range<usize>, String)> = Vec::new();
        for (range, insert) in edits {
            if kept.last().is_some_and(|(last, _)| range.start < last.end) {
                continue;
            }
            kept.push((range, insert));
        }
        let mut positions = Vec::with_capacity(kept.len());
        let mut delta = 0isize;
        for (range, insert) in &kept {
            positions.push(((range.start as isize + delta) as usize).saturating_add(insert.len()));
            delta += insert.len() as isize - (range.end - range.start) as isize;
        }
        let mut next = text.clone();
        for (range, insert) in kept.iter().rev() {
            next.replace_range(range.clone(), insert);
        }
        self.replace(text, 0..text.len(), &next, true, false);
        self.cursor = positions.first().copied().unwrap_or(self.cursor).min(text.len());
        self.anchor = self.cursor;
        self.extras = positions.iter().skip(1).map(|position| *position..*position).collect();
        self.multi_next = self.extras.last().map_or(self.cursor, |range| range.end);
        true
    }

    /// Adds the next occurrence of the current selection (or word) as another selection.
    fn add_occurrence(&mut self, text: &str) {
        let selected = self.selection();
        if self.multi_pattern.is_none() {
            let pattern = if selected.is_empty() {
                let start = text[..self.cursor].char_indices().rev().take_while(|(_, ch)| is_word(*ch)).last().map_or(self.cursor, |(byte, _)| byte);
                let end = self.cursor + text[self.cursor..].chars().take_while(|ch| is_word(*ch)).map(char::len_utf8).sum::<usize>();
                if start == end {
                    return;
                }
                self.anchor = start;
                self.cursor = end;
                text[start..end].to_owned()
            } else {
                text[selected.clone()].to_owned()
            };
            self.multi_pattern = Some(pattern);
            self.multi_next = self.cursor.max(self.anchor);
            return;
        }
        let Some(pattern) = self.multi_pattern.clone() else { return };
        let Some(offset) = text[self.multi_next.min(text.len())..].find(&pattern) else { return };
        let start = self.multi_next + offset;
        let end = start + pattern.len();
        if self.selection() != (start..end) && !self.extras.contains(&(start..end)) {
            self.extras.push(start..end);
            self.multi_next = end;
        }
    }

    /// `NORMAL`/`INSERT` while Vim mode is on, for the status bar.
    pub(crate) fn vim_mode(&self) -> Option<&'static str> {
        self.vim.then_some(match (self.vim_visual, self.vim_linewise) {
            (true, true) => "VISUAL LINE",
            (true, false) => "VISUAL",
            _ if self.vim_normal => "NORMAL",
            _ => "INSERT",
        })
    }

    /// The status-bar text: `NORMAL`/`VISUAL`, or `/pattern`/`?pattern` while typing a search.
    pub(crate) fn vim_prompt(&self) -> Option<String> {
        if let Some(input) = &self.vim_search_input {
            let prefix = if self.vim_search_asking_forward { '/' } else { '?' };
            return Some(format!("{prefix}{input}"));
        }
        self.vim_mode().map(str::to_owned)
    }

    /// Stores yanked or deleted text in the unnamed register and the selected named register.
    fn vim_remember(&mut self, value: &str) {
        if !value.is_empty() {
            self.vim_unnamed = value.to_owned();
        }
        if let Some(register) = self.vim_register.take()
            && !value.is_empty()
        {
            self.vim_registers.insert(register, value.to_owned());
        }
    }

    fn vim_find(text: &str, cursor: usize, pattern: &str, forward: bool) -> Option<usize> {
        if pattern.is_empty() {
            return None;
        }
        // Vim searches are patterns; if the pattern is not valid Rust regex syntax, search
        // literally instead of failing the motion.
        if let Ok(regex) = regex::Regex::new(pattern) {
            if forward {
                let from = text[cursor..].char_indices().nth(1).map_or(text.len(), |(offset, _)| cursor + offset);
                return regex.find(&text[from..]).map(|matched| from + matched.start()).or_else(|| regex.find(text).map(|matched| matched.start()));
            }
            return regex
                .find_iter(text)
                .take_while(|matched| matched.start() < cursor)
                .last()
                .map(|matched| matched.start())
                .or_else(|| regex.find_iter(text).last().map(|matched| matched.start()));
        }
        if forward {
            let from = text[cursor..].char_indices().nth(1).map_or(text.len(), |(offset, _)| cursor + offset);
            text.get(from..).and_then(|rest| rest.find(pattern)).map(|offset| from + offset).or_else(|| text.find(pattern))
        } else {
            text[..cursor].rfind(pattern).or_else(|| text.rfind(pattern))
        }
    }

    /// External reload starts a new undo baseline for this file, not an undoable edit.
    pub(crate) fn forget_document(&mut self, path: &Path) {
        self.histories.remove(path);
        if self.path.as_deref() == Some(path) {
            *self = Self { histories: std::mem::take(&mut self.histories), epoch: self.epoch.wrapping_add(1), ..Self::default() };
        }
    }

    /// Shows another file: keeps this file's undo history and brings back the other's.
    fn switch_to(&mut self, path: &Path) {
        if let Some(old) = self.path.take()
            && self.seen_valid
        {
            let history =
                History { undo: std::mem::take(&mut self.undo), redo: std::mem::take(&mut self.redo), seen: std::mem::take(&mut self.seen) };
            self.histories.insert(old, history);
        }
        let History { undo, redo, seen } = self.histories.remove(path).unwrap_or_default();
        let seen_valid = !undo.is_empty() || !redo.is_empty();
        *self = Self {
            path: Some(path.to_path_buf()),
            histories: std::mem::take(&mut self.histories),
            epoch: self.epoch + 1,
            ime: self.ime.take(),
            undo,
            redo,
            seen,
            seen_valid,
            after_preamble: true,
            ..Self::default()
        };
    }

    /// Brings colouring, the line index and the line galleys up to date with `text`, and records
    /// an edit made elsewhere as an undo step.
    #[allow(clippy::too_many_arguments)]
    fn sync(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        cache: &mut highlight::Cache,
        index: &mut TextIndex,
        opts: &Options,
        wrap_width: Option<f32>,
    ) {
        index.update(text);
        if self.seen_valid && self.seen != text {
            let (old, new) = (self.seen.as_bytes(), text.as_bytes());
            let mut prefix = crate::text_index::common_prefix(old, new);
            while !text.is_char_boundary(prefix) || !self.seen.is_char_boundary(prefix) {
                prefix -= 1;
            }
            let room = old.len().min(new.len()) - prefix;
            let mut suffix = crate::text_index::common_suffix(old, new, room);
            while !text.is_char_boundary(new.len() - suffix) || !self.seen.is_char_boundary(old.len() - suffix) {
                suffix -= 1;
            }
            let end = new.len() - suffix;
            self.undo.push(Edit {
                at: prefix,
                removed: self.seen[prefix..old.len() - suffix].to_owned(),
                inserted: text[prefix..end].to_owned(),
                before: (old.len() - suffix, old.len() - suffix),
                after: (end, end),
            });
            self.redo.clear();
            self.typing = false;
            if self.preedit.take().is_some() {
                ctx.memory_mut(|memory| memory.interrupt_ime());
            }
        }
        if !self.seen_valid || self.seen != text {
            self.seen.clear();
            self.seen.push_str(text);
            self.seen_valid = true;
        }
        let change = cache.sync(text, opts.typst, opts.font, opts.palette);
        let atlas = ctx.fonts(|fonts| (fonts.atlas_generation(), fonts.font_image_size()));
        let key = hash_of((
            opts.font,
            opts.palette.background.to_array(),
            opts.typst,
            opts.visual,
            opts.wysiwyg,
            opts.math_held,
            opts.assets_held,
            wrap_width.map(f32::to_bits),
            atlas,
            ctx.pixels_per_point().to_bits(),
        ));
        let lines = index.line_count();
        if opts.visual && !self.visual {
            self.after_preamble = true;
        }
        let was_wysiwyg = self.wysiwyg;
        self.visual = opts.visual;
        self.wysiwyg = opts.wysiwyg;
        if opts.wysiwyg && !was_wysiwyg {
            self.open_fold = None;
        }
        if key != self.layout_key {
            self.layout_key = key;
            self.galleys.clear();
            self.tops.clear();
            self.scan_valid = false;
        }
        let rescan = !self.scan_valid || !matches!(change, highlight::Change::None) || self.exact_graphics.is_some() != opts.exact_graphics.is_some();
        match change {
            highlight::Change::None => {}
            highlight::Change::Lines { first, old_end, new_len } => {
                let end = old_end.min(self.galleys.len());
                let first = first.min(end);
                self.galleys.splice(first..end, std::iter::repeat_n(None, new_len));
                self.tops.clear();
            }
            highlight::Change::All => {
                self.galleys.clear();
                self.tops.clear();
            }
        }
        if self.galleys.len() != lines {
            self.galleys.resize(lines, None);
            self.tops.clear();
        }
        if opts.visual && !opts.typst {
            if rescan {
                self.rescan(text, opts.exact_graphics.is_some());
            }
            if self.exact_graphics != opts.exact_graphics {
                self.exact_graphics.clone_from(&opts.exact_graphics);
                for line in self.scan.exact_assets.keys().chain(self.scan.asset_actions.keys()) {
                    if let Some(slot) = self.galleys.get_mut(*line) {
                        *slot = None;
                    }
                }
                self.tops.clear();
            }
            let generation = opts.pictures.map_or(0, |pictures| pictures.generation);
            if generation != self.pictures_generation {
                // A picture arrived: lay the folds' first lines out again.
                self.pictures_generation = generation;
                for fold in &self.scan.folds {
                    if let Some(slot) = self.galleys.get_mut(fold.lines.start) {
                        *slot = None;
                    }
                }
                self.tops.clear();
            }
        } else if self.scan_valid || !self.scan.folds.is_empty() {
            self.scan = crate::visual::Scan::default();
            self.open_fold = None;
            self.scan_valid = false;
        }
        // The pitch `TextEdit` uses: the height of a laid-out line, rounded to pixels, which can
        // differ a little from the font's row height.
        self.row_height =
            ctx.fonts_mut(|fonts| fonts.layout_job(LayoutJob::simple_singleline("x".into(), opts.font.clone(), opts.palette.text)).rect.height());
        self.wrap_width = wrap_width;
    }

    /// Scans the document again (Visual, LaTeX) and lays out again only the lines whose list place
    /// changed; a change of folds or title lays out everything.
    fn rescan(&mut self, text: &str, asset_actions: bool) {
        let scan = if asset_actions { crate::visual::scan_latex_asset_actions(text, true) } else { crate::visual::scan_latex(text) };
        if scan.folds != self.scan.folds
            || scan.table_actions != self.scan.table_actions
            || scan.caption_actions != self.scan.caption_actions
            || scan.exact_assets != self.scan.exact_assets
            || scan.asset_actions != self.scan.asset_actions
            || scan.formula_actions != self.scan.formula_actions
            || ((!scan.exact_assets.is_empty() || !scan.asset_actions.is_empty()) && scan.edit_source_digest != self.scan.edit_source_digest)
            || (&scan.title, &scan.author, &scan.date) != (&self.scan.title, &self.scan.author, &self.scan.date)
        {
            self.galleys.iter_mut().for_each(|slot| *slot = None);
            self.tops.clear();
        } else {
            for (line, info) in scan.lines.iter().enumerate() {
                if self.scan.lines.get(line) != Some(info)
                    && let Some(slot) = self.galleys.get_mut(line)
                {
                    *slot = None;
                    self.tops.clear();
                }
            }
        }
        self.scan = scan;
        self.scan_valid = true;
        self.open_fold = if self.wysiwyg {
            self.open_fold.filter(|&fold| self.scan.folds.get(fold).is_some_and(|fold| self.raw_line.is_some_and(|line| fold.lines.contains(&line))))
        } else {
            self.raw_line.and_then(|line| self.scan.fold_of(line))
        };
    }

    fn look<'b>(ctx: &egui::Context, opts: &'b Options) -> crate::visual::Look<'b> {
        let tokens = theme::tokens_ctx(ctx);
        crate::visual::Look { size: opts.font.size + 1.0, palette: opts.palette, accent: tokens.accent_text, chip: tokens.hover }
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn exact_picture_block_for_test(&self) -> bool {
        self.scan
            .exact_assets
            .keys()
            .chain(self.scan.asset_actions.keys())
            .any(|line| self.galleys.get(*line).and_then(Option::as_ref).is_some_and(|slot| matches!(slot.block, Some(Block::Picture { .. }))))
    }

    #[cfg(test)]
    pub(crate) fn graphic_picture_block_for_test(&self) -> bool {
        self.scan
            .folds
            .iter()
            .filter(|fold| matches!(fold.kind, crate::visual::FoldKind::Graphic { .. } | crate::visual::FoldKind::CaptionGraphic))
            .any(|fold| {
                self.galleys
                    .get(fold.lines.start)
                    .and_then(Option::as_ref)
                    .is_some_and(|slot| matches!(slot.block, Some(Block::Picture { formula: false, .. })))
            })
    }

    #[cfg(test)]
    pub(crate) fn math_picture_block_for_test(&self) -> bool {
        self.scan.folds.iter().filter(|fold| matches!(fold.kind, crate::visual::FoldKind::Math { .. })).any(|fold| {
            self.galleys
                .get(fold.lines.start)
                .and_then(Option::as_ref)
                .is_some_and(|slot| matches!(slot.block, Some(Block::Picture { formula: true, .. })))
        })
    }

    fn exact_context(&self, opts: &Options) -> Option<pho_typeset_engine::asset_boundary::ExactAssetContext> {
        let (revision, activation) = opts.exact_graphics.as_ref()?;
        (!self.scan.exact_assets.is_empty() || !self.scan.asset_actions.is_empty()).then_some(pho_typeset_engine::asset_boundary::ExactAssetContext {
            revision: *revision,
            activation: activation.clone(),
            source_digest: self.scan.edit_source_digest.clone()?,
        })
    }

    /// One identity for layout, wanted enumeration and the worker. An exact
    /// line cannot consume a legacy texture, even while its preview is missing.
    fn fold_asset(&self, fold: &crate::visual::Fold, opts: &Options) -> Option<crate::visual_assets::Asset> {
        use crate::visual_assets::Asset;
        match &fold.kind {
            crate::visual::FoldKind::Math { formula } => (!opts.math_held).then(|| Asset::Math(formula.clone())),
            crate::visual::FoldKind::Graphic { path } => {
                if opts.assets_held {
                    return None;
                }
                if opts.exact_graphics.is_some()
                    && let Some(scope) = self.scan.exact_assets.get(&fold.lines.start)
                {
                    return Some(Asset::ExactGraphic(Box::new(pho_typeset_engine::asset_boundary::ExactAssetRequest {
                        context: self.exact_context(opts)?,
                        scope: scope.clone(),
                    })));
                }
                Some(Asset::Graphic(path.clone()))
            }
            crate::visual::FoldKind::CaptionGraphic => {
                if opts.assets_held {
                    return None;
                }
                // A pathless detokenize anchor renders ONLY for a sealed
                // explicit post-Apply binding of this exact current scope.
                let selected = opts.selected_asset.as_ref()?;
                let scope = self.scan.asset_actions.get(&fold.lines.start)?;
                (scope.detokenized && scope == &selected.scope && self.exact_context(opts).as_ref() == Some(&selected.context))
                    .then(|| Asset::ExactGraphic(Box::new(selected.clone())))
            }
            _ => None,
        }
    }

    /// A line of a closed fold: its first line shows the block, the others take no room.
    fn fold_galley(&mut self, ctx: &egui::Context, line: usize, fold: usize, opts: &Options) -> Arc<Galley> {
        let fold = self.scan.folds[fold].clone();
        let width = self.wrap_width.unwrap_or(f32::INFINITY);
        if line != fold.lines.start {
            let galley = ctx.fonts_mut(|fonts| fonts.layout_job(LayoutJob::simple(String::new(), opts.font.clone(), opts.palette.text, width)));
            self.galleys[line] = Some(Slot {
                galley: galley.clone(),
                underlined: false,
                map: Some(Arc::new(vec![0])),
                hidden: self.wysiwyg,
                caret: None,
                spans: None,
                locked: self.wysiwyg,
                height: Some(0.0),
                block: None,
            });
            return galley;
        }
        let look = Self::look(ctx, opts);
        let asset = self.fold_asset(&fold, opts);
        let picture = asset.as_ref().and_then(|asset| opts.pictures.and_then(|pictures| pictures.get(asset)));
        let note = match &asset {
            _ if opts.math_held && matches!(fold.kind, crate::visual::FoldKind::Math { .. }) => opts.math_note,
            _ if opts.assets_held && matches!(fold.kind, crate::visual::FoldKind::Graphic { .. }) => {
                Some(crate::i18n::t("Preview paused until Save"))
            }
            Some(crate::visual_assets::Asset::Math(_)) if picture.is_none() => opts.math_note,
            Some(crate::visual_assets::Asset::ExactGraphic(_)) if picture.is_none() => Some(crate::i18n::t("Exact preview unavailable")),
            _ => None,
        };
        let mut visual = crate::visual::fold_line(&fold, &look, note);
        visual.job.wrap.max_width = width;
        let mut block = None;
        if let Some((texture, size)) = picture {
            // A figure shows as a thumbnail; a formula at its own size, both within the text width.
            let limit = if matches!(fold.kind, crate::visual::FoldKind::Graphic { .. } | crate::visual::FoldKind::CaptionGraphic) {
                vec2(360.0, 240.0)
            } else {
                vec2(f32::INFINITY, 400.0)
            };
            let room = vec2((width - 2.0 * BLOCK_PAD).min(limit.x), limit.y);
            let scale = (room.x / size.x).min(room.y / size.y).min(1.0);
            block = Some(Block::Picture { texture, size: size * scale, formula: matches!(fold.kind, crate::visual::FoldKind::Math { .. }) });
        }
        if let crate::visual::FoldKind::Table { rows, spans } = &fold.kind {
            block = Some(Self::table(ctx, rows, spans, width, opts));
        }
        let galley = ctx.fonts_mut(|fonts| fonts.layout_job(visual.job));
        if matches!(fold.kind, crate::visual::FoldKind::Preamble) {
            block = Some(Block::Bar { label: galley.clone() });
        }
        let height = match &block {
            Some(Block::Bar { label }) => Some(label.rect.height().max(self.row_height) + 3.0 * BLOCK_PAD),
            Some(Block::Picture { size, .. }) => Some(size.y + 2.0 * BLOCK_PAD),
            Some(Block::Table { heights, .. }) => Some(heights.iter().sum::<f32>() + 2.0 * BLOCK_PAD),
            None => None,
        };
        // Reserve separate compact rows for source-bound controls. A
        // caption and Change image action never share overlapping hitboxes.
        let height = if self.wysiwyg && self.scan.has_edit_action(line) {
            Some(
                height.unwrap_or_else(|| galley.rect.height().max(self.row_height))
                    + STRUCTURED_ACTION_HEIGHT * self.scan.edit_action_count(line) as f32,
            )
        } else {
            height
        };
        self.galleys[line] = Some(Slot {
            galley: galley.clone(),
            underlined: false,
            map: Some(Arc::new(visual.map)),
            hidden: false,
            caret: None,
            spans: None,
            locked: self.wysiwyg,
            height,
            block,
        });
        galley
    }

    /// A table's cells laid out, with each column's width and each row's height; the first row,
    /// usually the header, is semibold.
    fn table(ctx: &egui::Context, rows: &[Vec<String>], spans: &[Vec<usize>], width: f32, opts: &Options) -> Block {
        let columns = spans.iter().map(|row| row.iter().sum::<usize>()).max().unwrap_or(1).max(1);
        let cell_width = ((width - 2.0 * BLOCK_PAD) / columns as f32 - 2.0 * BLOCK_PAD).max(40.0);
        let font = FontId::proportional(opts.font.size + 1.0);
        let header = FontId::new(opts.font.size + 1.0, crate::fonts::semibold_family());
        // Every row fills all columns: a short row ends in empty cells.
        let cells: Vec<Vec<(Arc<Galley>, usize)>> = rows
            .iter()
            .zip(spans)
            .enumerate()
            .map(|(row, (texts, spans))| {
                let mut out = Vec::new();
                let mut used = 0;
                for (text, span) in texts.iter().zip(spans) {
                    let span = (*span).min(columns - used.min(columns)).max(1);
                    let font = if row == 0 { header.clone() } else { font.clone() };
                    let room = cell_width * span as f32 + 2.0 * BLOCK_PAD * (span - 1) as f32;
                    out.push((ctx.fonts_mut(|fonts| fonts.layout_job(LayoutJob::simple(text.clone(), font, opts.palette.text, room))), span));
                    used += span;
                }
                while used < columns {
                    out.push((
                        ctx.fonts_mut(|fonts| fonts.layout_job(LayoutJob::simple(String::new(), font.clone(), opts.palette.text, cell_width))),
                        1,
                    ));
                    used += 1;
                }
                out
            })
            .collect();
        // Columns take the width of their one-column cells; a spanning cell that needs more widens
        // the last column it covers.
        let mut widths = vec![2.0 * BLOCK_PAD; columns];
        for row in &cells {
            let mut column = 0;
            for (cell, span) in row {
                if *span == 1 && column < columns {
                    widths[column] = widths[column].max(cell.rect.width() + 2.0 * BLOCK_PAD);
                }
                column += span;
            }
        }
        for row in &cells {
            let mut column = 0;
            for (cell, span) in row {
                let end = (column + span).min(columns);
                let have: f32 = widths[column.min(columns)..end].iter().sum();
                let need = cell.rect.width() + 2.0 * BLOCK_PAD;
                if need > have && end > 0 {
                    widths[end - 1] += need - have;
                }
                column = end;
            }
        }
        let heights = cells.iter().map(|row| row.iter().map(|(cell, _)| cell.rect.height()).fold(0.0, f32::max) + 2.0 * BLOCK_PAD).collect();
        Block::Table { cells, widths, heights }
    }

    /// The source layout of a line (`start`, line text) with spelling underlines; returns the job
    /// and whether it has underlines.
    fn source_job(&self, source: &(usize, LayoutJob), opts: &Options) -> (LayoutJob, bool) {
        let (start, job) = source;
        let mut job = job.clone();
        let end = start + job.text.len();
        let first = self.spelling.partition_point(|range| range.end <= *start);
        let ranges: Vec<Range<usize>> = self.spelling[first..]
            .iter()
            .take_while(|range| range.start < end)
            .map(|range| range.start.max(*start) - *start..range.end.min(end) - *start)
            .collect();
        let underlined = !ranges.is_empty();
        highlight::underline(&mut job, &ranges, opts.spelling_color);
        (job, underlined)
    }

    fn galley(&mut self, ctx: &egui::Context, cache: &highlight::Cache, line: usize, opts: &Options) -> Arc<Galley> {
        if let Some(slot) = &self.galleys[line] {
            return slot.galley.clone();
        }
        if self.visual
            && !opts.typst
            && let Some(fold) = self.scan.fold_of(line)
            && self.open_fold != Some(fold)
        {
            return self.fold_galley(ctx, line, fold, opts);
        }
        let mut underlined = false;
        let mut map = None;
        let mut hidden = false;
        let mut caret = None;
        let mut spans = None;
        let mut locked = false;
        let mut height = None;
        // In Visual, the caret's line and the open fold (the block being edited) are source.
        // In WYSIWYG the caret's line is formatted too when its text maps back to source.
        let in_open_fold = self.open_fold.is_some_and(|fold| self.scan.folds[fold].lines.contains(&line));
        let active = self.raw_line == Some(line);
        let formatted = self.visual && (!active || self.wysiwyg) && !in_open_fold;
        let source = cache.editor_line_job(line, self.wrap_width);
        let job = if let Some(source) = &source
            && formatted
        {
            let look = Self::look(ctx, opts);
            let mut visual = if opts.typst {
                crate::visual::typst_line(&source.1.text, &look)
            } else {
                crate::visual::latex_line(&source.1.text, &look, &self.scan.info(line), &self.scan)
            };
            let empty_display = visual.job.text.trim().is_empty() && !source.1.text.trim().is_empty();
            // A generated block (`\maketitle`) is not editable source on its line, but WYSIWYG
            // still draws it formatted: it is a read-only semantic line whose caret stays at the
            // command's end, never exposing the raw `\maketitle`.
            let generated = !visual.editable && !empty_display;
            let structural_hidden = self.wysiwyg && visual.editable && empty_display;
            let semantic = self.wysiwyg && (visual.editable || generated) && !empty_display;
            if semantic || structural_hidden || !self.wysiwyg || !active {
                visual.job.wrap.max_width = self.wrap_width.unwrap_or(f32::INFINITY);
                // A line of markup alone (`\begin{itemize}`, `\centering`) shows nothing and takes
                // no room; a blank source line keeps its height, as a paragraph break.
                if empty_display {
                    height = Some(0.0);
                    hidden = structural_hidden;
                }
                map = Some(Arc::new(visual.map));
                if self.wysiwyg && semantic {
                    caret = Some(Arc::new(visual.caret));
                    spans = Some(Arc::new(visual.spans));
                    locked = generated;
                }
                visual.job
            } else {
                let (job, underlined_now) = self.source_job(source, opts);
                underlined = underlined_now;
                job
            }
        } else if let Some(source) = &source {
            let (job, underlined_now) = self.source_job(source, opts);
            underlined = underlined_now;
            job
        } else {
            // The empty line after a final `\n`.
            LayoutJob::simple(String::new(), opts.font.clone(), opts.palette.text, self.wrap_width.unwrap_or(f32::INFINITY))
        };
        let galley = ctx.fonts_mut(|fonts| fonts.layout_job(job));
        self.galleys[line] = Some(Slot { galley: galley.clone(), underlined, map, hidden, caret, spans, locked, height, block: None });
        galley
    }

    /// Takes the spelling marks for this frame. Lines that lose or gain a mark are laid out again;
    /// the others keep their galleys.
    fn set_spelling(&mut self, index: &TextIndex, spelling: &[(usize, usize)], color: egui::Color32) {
        let key = hash_of((spelling, color.to_array()));
        if key == self.spelling_key {
            return;
        }
        self.spelling_key = key;
        let mut ranges: Vec<Range<usize>> = spelling
            .iter()
            .map(|(start, end)| index.char_to_byte(*start)..index.char_to_byte(*end))
            .filter(|range| range.start < range.end)
            .collect();
        ranges.sort_by_key(|range| range.start);
        for slot in &mut self.galleys {
            if slot.as_ref().is_some_and(|slot| slot.underlined) {
                *slot = None;
            }
        }
        for range in &ranges {
            for line in index.line_of_byte(range.start)..=index.line_of_byte(range.end).min(self.galleys.len().saturating_sub(1)) {
                self.galleys[line] = None;
            }
        }
        self.spelling = ranges;
    }

    /// Line heights vary (wrapping, or Visual's headings), so line tops are measured.
    fn variable(&self) -> bool {
        self.wrap_width.is_some() || self.visual
    }

    /// In Visual mode, draws `line` (the caret's, while the editor has focus) as source and the
    /// line it leaves formatted; `None` draws every line formatted, as Overleaf does until the
    /// editor is focused.
    fn set_raw_line(&mut self, line: Option<usize>) {
        if !self.visual || self.raw_line == line {
            return;
        }
        for old in [self.raw_line, line].into_iter().flatten() {
            if let Some(slot) = self.galleys.get_mut(old) {
                *slot = None;
            }
        }
        self.raw_line = line;
        // In Visual, entering a fold opens it as source; leaving one closes it into its block.
        // In WYSIWYG only an explicitly disclosed preamble stays open; other folds stay blocks.
        let fold = if self.wysiwyg {
            self.open_fold.filter(|&fold| self.scan.folds.get(fold).is_some_and(|fold| line.is_some_and(|line| fold.lines.contains(&line))))
        } else {
            line.and_then(|line| self.scan.fold_of(line))
        };
        if fold != self.open_fold {
            for index in [self.open_fold, fold].into_iter().flatten() {
                for line in self.scan.folds[index].lines.clone() {
                    if let Some(slot) = self.galleys.get_mut(line) {
                        *slot = None;
                    }
                }
            }
            self.open_fold = fold;
        }
        self.tops.clear();
    }

    /// The galley column of source byte `byte` in `line` (laid out first): through the shown
    /// characters' source bytes on a formatted line.
    fn char_in_line(&self, text: &str, index: &TextIndex, line: usize, byte: usize) -> usize {
        let bytes = index.line_bytes(line);
        let offset = byte.clamp(bytes.start, bytes.end) - bytes.start;
        match self.galleys.get(line).and_then(Option::as_ref).and_then(|slot| slot.map.as_ref()) {
            Some(map) => map.partition_point(|source| *source < offset),
            None => text[bytes.start..bytes.start + offset].chars().count(),
        }
    }

    /// The source byte of galley column `column` in `line` (laid out first).
    fn byte_in_line(&self, text: &str, index: &TextIndex, line: usize, column: usize) -> usize {
        let bytes = index.line_bytes(line);
        let slot = self.galleys.get(line).and_then(Option::as_ref);
        if self.wysiwyg
            && let Some(caret) = slot.and_then(|slot| slot.caret.as_ref())
        {
            return bytes.start + caret[column.min(caret.len() - 1)];
        }
        match slot.and_then(|slot| slot.map.as_ref()) {
            Some(map) => bytes.start + map[column.min(map.len() - 1)],
            None => bytes.start + byte_of_char(&text[bytes], column),
        }
    }

    /// A WYSIWYG line's caret boundaries and displayed characters' source spans, if `line` is
    /// formatted and editable through those mappings.
    fn semantic_line(&mut self, ctx: &egui::Context, cache: &highlight::Cache, line: usize, opts: &Options) -> Option<SemanticLine> {
        if !self.wysiwyg || line >= self.galleys.len() {
            return None;
        }
        self.galley(ctx, cache, line, opts);
        let slot = self.galleys.get(line)?.as_ref()?;
        Some((slot.caret.clone()?, slot.spans.clone()?))
    }

    /// Whether a WYSIWYG line hides only structural markup.
    fn structural_hidden(&mut self, ctx: &egui::Context, cache: &highlight::Cache, line: usize, opts: &Options) -> bool {
        if !self.wysiwyg || line >= self.galleys.len() {
            return false;
        }
        if self.galleys[line].is_none() {
            self.galley(ctx, cache, line, opts);
        }
        self.galleys.get(line).and_then(Option::as_ref).is_some_and(|slot| slot.hidden)
    }

    /// Whether a laid-out WYSIWYG line is a generated, read-only block (`\maketitle`) or a
    /// closed fold block (and the hidden continuation lines of a folded block).
    fn line_locked(&self, line: usize) -> bool {
        self.wysiwyg && self.galleys.get(line).and_then(Option::as_ref).is_some_and(|slot| slot.locked)
    }

    /// Lays out `line` if needed, then reports whether WYSIWYG locks it read-only.
    fn locked_line(&mut self, ctx: &egui::Context, cache: &highlight::Cache, line: usize, opts: &Options) -> bool {
        if !self.wysiwyg || line >= self.galleys.len() {
            return false;
        }
        if self.galleys[line].is_none() {
            self.galley(ctx, cache, line, opts);
        }
        self.line_locked(line)
    }

    /// The source byte a read-only block's caret rests at: the command's line end for
    /// `\maketitle`, or the folded block's first line end (the block is one visual row).
    fn locked_boundary(&self, index: &TextIndex, line: usize) -> usize {
        let line = self.scan.fold_of(line).map_or(line, |fold| self.scan.folds[fold].lines.start);
        index.line_bytes(line).end
    }

    /// Whether the caret sits on a generated/read-only WYSIWYG line.
    fn cursor_on_locked(&mut self, ctx: &egui::Context, cache: &highlight::Cache, index: &TextIndex, opts: &Options) -> bool {
        if !self.wysiwyg {
            return false;
        }
        let line = index.line_of_byte(self.cursor);
        self.locked_line(ctx, cache, line, opts)
    }

    /// Moves the caret and anchor off the inside of a generated/read-only line to its locked
    /// boundary, where the source command/block is whole.
    fn snap_locked_cursor(&mut self, ctx: &egui::Context, cache: &highlight::Cache, index: &TextIndex, opts: &Options) -> bool {
        if !self.wysiwyg || self.galleys.is_empty() {
            return false;
        }
        let mut snapped = false;
        let line = index.line_of_byte(self.cursor);
        if self.locked_line(ctx, cache, line, opts) {
            let at = self.locked_boundary(index, line);
            if at != self.cursor {
                self.cursor = at;
                snapped = true;
            }
        }
        let line = index.line_of_byte(self.anchor);
        if self.locked_line(ctx, cache, line, opts) {
            let at = self.locked_boundary(index, line);
            if at != self.anchor {
                self.anchor = at;
                snapped = true;
            }
        }
        snapped
    }

    /// The next non-hidden line at or after `start` in `forward` direction.
    #[allow(clippy::too_many_arguments)]
    fn adjacent_visible_line(
        &mut self,
        ctx: &egui::Context,
        cache: &highlight::Cache,
        index: &TextIndex,
        start: usize,
        forward: bool,
        opts: &Options,
    ) -> Option<usize> {
        let count = index.line_count();
        let mut line = start;
        loop {
            if line >= count {
                return None;
            }
            if !self.structural_hidden(ctx, cache, line, opts) {
                return Some(line);
            }
            if forward {
                line += 1;
            } else if line == 0 {
                return None;
            } else {
                line -= 1;
            }
        }
    }

    /// Source byte at the start/end boundary of a visible line.
    fn semantic_line_boundary(
        &mut self,
        ctx: &egui::Context,
        cache: &highlight::Cache,
        index: &TextIndex,
        line: usize,
        at_start: bool,
        opts: &Options,
    ) -> usize {
        let bytes = index.line_bytes(line);
        let offset = match self.semantic_line(ctx, cache, line, opts) {
            Some((caret, _)) if at_start => caret.first().copied().unwrap_or(0),
            Some((caret, _)) => caret.last().copied().unwrap_or(bytes.end - bytes.start),
            None if at_start => 0,
            None => bytes.end - bytes.start,
        };
        bytes.start + offset
    }

    /// Moves a caret left on a hidden structural WYSIWYG line to the nearest visible boundary.
    fn snap_hidden_cursor(&mut self, ctx: &egui::Context, cache: &highlight::Cache, index: &TextIndex, opts: &Options) -> bool {
        if !self.wysiwyg || self.galleys.is_empty() {
            return false;
        }
        let line = index.line_of_byte(self.cursor);
        if self.locked_line(ctx, cache, line, opts) || !self.structural_hidden(ctx, cache, line, opts) {
            return false;
        }
        let target = self
            .adjacent_visible_line(ctx, cache, index, line + 1, true, opts)
            .map(|next| self.semantic_line_boundary(ctx, cache, index, next, true, opts))
            .or_else(|| {
                line.checked_sub(1)
                    .and_then(|previous| self.adjacent_visible_line(ctx, cache, index, previous, false, opts))
                    .map(|previous| self.semantic_line_boundary(ctx, cache, index, previous, false, opts))
            })
            .unwrap_or_else(|| index.line_bytes(index.line_count().saturating_sub(1)).end);
        self.cursor = target;
        self.anchor = target;
        true
    }

    /// The column of a source byte in a semantic caret boundary list.
    fn semantic_column(caret: &[usize], offset: usize) -> usize {
        caret.partition_point(|boundary| *boundary <= offset).saturating_sub(1).min(caret.len().saturating_sub(1))
    }

    /// Maps any source byte on a semantic WYSIWYG line to its canonical caret boundary byte.
    fn semantic_byte(&mut self, ctx: &egui::Context, cache: &highlight::Cache, index: &TextIndex, opts: &Options, byte: usize) -> usize {
        if !self.wysiwyg {
            return byte;
        }
        let line = index.line_of_byte(byte);
        let bytes = index.line_bytes(line);
        let Some((caret, _)) = self.semantic_line(ctx, cache, line, opts) else { return byte };
        let offset = (byte.clamp(bytes.start, bytes.end) - bytes.start).min(bytes.end.saturating_sub(bytes.start));
        bytes.start + caret[Self::semantic_column(&caret, offset)]
    }

    /// Moves one displayed character left or right on a semantic line, skipping hidden markup.
    /// `None` when the line is not edited through semantic mappings.
    fn semantic_step(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        cache: &highlight::Cache,
        index: &TextIndex,
        opts: &Options,
        right: bool,
    ) -> Option<usize> {
        if !self.wysiwyg {
            return None;
        }
        let line = index.line_of_byte(self.cursor);
        if self.locked_line(ctx, cache, line, opts) {
            let range = self.scan.fold_of(line).map_or(line..line + 1, |fold| self.scan.folds[fold].lines.clone());
            return Some(if right {
                match self.adjacent_visible_line(ctx, cache, index, range.end, true, opts) {
                    Some(next) => self.semantic_line_boundary(ctx, cache, index, next, true, opts),
                    None => text.len(),
                }
            } else if let Some(previous) =
                range.start.checked_sub(1).and_then(|previous| self.adjacent_visible_line(ctx, cache, index, previous, false, opts))
            {
                self.semantic_line_boundary(ctx, cache, index, previous, false, opts)
            } else {
                0
            });
        }
        let bytes = index.line_bytes(line);
        let (caret, _) = self.semantic_line(ctx, cache, line, opts)?;
        let offset = (self.cursor.clamp(bytes.start, bytes.end) - bytes.start).min(bytes.end.saturating_sub(bytes.start));
        let col = Self::semantic_column(&caret, offset);
        if right {
            if let Some(next) = caret.iter().skip(col + 1).copied().find(|boundary| *boundary > offset) {
                Some(bytes.start + next)
            } else if let Some(next) = self.adjacent_visible_line(ctx, cache, index, line + 1, true, opts) {
                Some(self.semantic_line_boundary(ctx, cache, index, next, true, opts))
            } else {
                Some(text.len())
            }
        } else if let Some(previous) = caret.iter().take(col).copied().rev().find(|boundary| *boundary < offset) {
            Some(bytes.start + previous)
        } else if line > 0
            && let Some(previous) = self.adjacent_visible_line(ctx, cache, index, line - 1, false, opts)
        {
            Some(self.semantic_line_boundary(ctx, cache, index, previous, false, opts))
        } else {
            Some(0)
        }
    }

    /// The visual start or end of the caret's semantic line; `None` when it is a source line.
    fn semantic_home_end(&mut self, ctx: &egui::Context, cache: &highlight::Cache, index: &TextIndex, opts: &Options, end: bool) -> Option<usize> {
        if !self.wysiwyg {
            return None;
        }
        let line = index.line_of_byte(self.cursor);
        if self.locked_line(ctx, cache, line, opts) {
            return Some(self.locked_boundary(index, line));
        }
        let bytes = index.line_bytes(line);
        let (caret, _) = self.semantic_line(ctx, cache, line, opts)?;
        let boundary = if end { caret.last().copied()? } else { caret.first().copied()? };
        Some(bytes.start + boundary)
    }

    /// The source range a Backspace or Delete removes on a WYSIWYG line for one empty caret:
    /// `Some(Some(range))` deletes only a displayed character's source bytes, `Some(None)` keeps
    /// hidden markup intact, and `None` falls back to raw line joining at a plain edge.
    fn semantic_delete_char(
        &mut self,
        ctx: &egui::Context,
        cache: &highlight::Cache,
        index: &TextIndex,
        opts: &Options,
        at: usize,
        backspace: bool,
    ) -> Option<Option<Range<usize>>> {
        if !self.wysiwyg {
            return None;
        }
        let line = index.line_of_byte(at);
        let bytes = index.line_bytes(line);
        if self.locked_line(ctx, cache, line, opts) {
            return Some(None);
        }
        let (caret, spans) = self.semantic_line(ctx, cache, line, opts)?;
        let offset = (at.clamp(bytes.start, bytes.end) - bytes.start).min(bytes.end.saturating_sub(bytes.start));
        let col = Self::semantic_column(&caret, offset);
        let span = if backspace {
            if col == 0 {
                if at > bytes.start {
                    return Some(None);
                }
                if line > 0 && (self.structural_hidden(ctx, cache, line - 1, opts) || self.locked_line(ctx, cache, line - 1, opts)) {
                    return Some(None);
                }
                return None;
            }
            spans.get(col - 1).cloned().flatten()
        } else {
            if col >= spans.len() {
                if at < bytes.end {
                    return Some(None);
                }
                if line + 1 < index.line_count()
                    && (self.structural_hidden(ctx, cache, line + 1, opts) || self.locked_line(ctx, cache, line + 1, opts))
                {
                    return Some(None);
                }
                return None;
            }
            spans.get(col).cloned().flatten()
        };
        Some(span.filter(|range| range.start < range.end).map(|range| bytes.start + range.start..bytes.start + range.end))
    }

    /// Replaces the visible selected characters on WYSIWYG lines with `insert`, keeping hidden
    /// markup: a selection across `\textbf{...}` (one line or several) leaves valid commands;
    /// selected newlines are removed with the visible text. `None` when a touched line is not
    /// semantic or the selection is plain contiguous source, so the caller uses its raw path.
    fn semantic_replace(
        &mut self,
        ctx: &egui::Context,
        cache: &highlight::Cache,
        index: &TextIndex,
        opts: &Options,
        edit: SemanticEdit<'_>,
    ) -> Option<bool> {
        let SemanticEdit { text, insert, typed } = edit;
        if !self.wysiwyg {
            return None;
        }
        let selected = self.selection();
        if selected.is_empty() {
            return None;
        }
        let start_line = index.line_of_byte(selected.start);
        let end_line = index.line_of_byte(selected.end.saturating_sub(1));
        let region_start = index.line_bytes(start_line).start;
        // A selected trailing newline lies just past the last line's bytes; include it in the
        // replaced region so deleting the selection removes it too.
        let region_end = index.line_bytes(end_line).end.max(selected.end.min(text.len()));
        let mut chosen: Vec<Range<usize>> = Vec::new();
        let mut newlines: Vec<usize> = Vec::new();
        for line in start_line..=end_line {
            let bytes = index.line_bytes(line);
            let locked = self.locked_line(ctx, cache, line, opts);
            if !locked && !self.structural_hidden(ctx, cache, line, opts) {
                let (_, spans) = self.semantic_line(ctx, cache, line, opts)?;
                for span in spans.iter().flatten() {
                    let absolute = bytes.start + span.start..bytes.start + span.end;
                    if absolute.start >= selected.start && absolute.end <= selected.end {
                        chosen.push(absolute);
                    }
                }
            }
            let newline = bytes.end;
            if !locked && newline < text.len() && newline >= selected.start && newline < selected.end && text.as_bytes().get(newline) == Some(&b'\n')
            {
                newlines.push(newline);
            }
        }
        if start_line == end_line && newlines.is_empty() && !chosen.is_empty() {
            let contiguous = chosen.windows(2).all(|pair| pair[0].end == pair[1].start);
            if contiguous && chosen[0].start == selected.start && chosen.last().is_some_and(|span| span.end == selected.end) {
                return None;
            }
        }
        if chosen.is_empty() && newlines.is_empty() {
            return Some(false);
        }
        let insertion = chosen.first().map_or(selected.start, |span| span.start);
        let mut deletions: Vec<Range<usize>> = chosen.iter().map(|span| span.start - region_start..span.end - region_start).collect();
        deletions.extend(newlines.iter().map(|newline| newline - region_start..newline - region_start + 1));
        deletions.sort_by_key(|range| range.start);
        let insertion_relative = insertion - region_start;
        let removed_before: usize = deletions.iter().filter(|range| range.end <= insertion_relative).map(|range| range.end - range.start).sum();
        let mut new_region = text[region_start..region_end].to_owned();
        for range in deletions.iter().rev() {
            if range.end <= new_region.len() {
                new_region.replace_range(range.clone(), "");
            }
        }
        let insertion_after = insertion_relative.saturating_sub(removed_before).min(new_region.len());
        if !insert.is_empty() {
            new_region.insert_str(insertion_after, insert);
        }
        let cursor = region_start + insertion_after + insert.len();
        let old_cursor = (self.cursor, self.anchor);
        self.replace(text, region_start..region_end, &new_region, true, false);
        if let Some(edit) = self.undo.last_mut() {
            edit.before = old_cursor;
            edit.after = (cursor, cursor);
        }
        self.cursor = cursor.min(text.len());
        self.anchor = self.cursor;
        self.typing = typed && !insert.contains('\n');
        Some(true)
    }

    /// The visible text of the WYSIWYG selection (source characters without hidden markup,
    /// decorations, or selected line breaks where not selected); `None` if not semantic.
    fn semantic_selected_text(
        &mut self,
        ctx: &egui::Context,
        cache: &highlight::Cache,
        index: &TextIndex,
        opts: &Options,
        text: &str,
    ) -> Option<String> {
        if !self.wysiwyg {
            return None;
        }
        let selected = self.selection();
        if selected.is_empty() {
            return None;
        }
        let start_line = index.line_of_byte(selected.start);
        let end_line = index.line_of_byte(selected.end.saturating_sub(1));
        let mut visible = String::new();
        for line in start_line..=end_line {
            let bytes = index.line_bytes(line);
            let locked = self.locked_line(ctx, cache, line, opts);
            if !locked && !self.structural_hidden(ctx, cache, line, opts) {
                let (_, spans) = self.semantic_line(ctx, cache, line, opts)?;
                for span in spans.iter().flatten() {
                    let absolute = bytes.start + span.start..bytes.start + span.end;
                    if absolute.start >= selected.start && absolute.end <= selected.end {
                        visible.push_str(&text[absolute]);
                    }
                }
            }
            let newline = bytes.end;
            if !locked && newline < text.len() && newline >= selected.start && newline < selected.end && text.as_bytes().get(newline) == Some(&b'\n')
            {
                visible.push('\n');
            }
        }
        Some(visible)
    }

    /// IME DeleteSurrounding on a semantic WYSIWYG line: removes only displayed source
    /// characters around the composition (never hidden braces/commands), keeping the preedit
    /// and caret shifted to match. Returns false when the line is not semantic, for the raw path.
    fn semantic_ime_delete_around(
        &mut self,
        ctx: &egui::Context,
        cache: &highlight::Cache,
        index: &TextIndex,
        opts: &Options,
        text: &mut String,
        counts: (usize, usize, bool),
    ) -> bool {
        if !self.wysiwyg {
            return false;
        }
        let around = self.preedit.clone().unwrap_or(self.cursor..self.cursor);
        let line = index.line_of_byte(around.start.min(text.len()));
        let bytes = index.line_bytes(line);
        if around.end > bytes.end {
            return false;
        }
        if self.locked_line(ctx, cache, line, opts) {
            return true;
        }
        let Some((_, spans)) = self.semantic_line(ctx, cache, line, opts) else { return false };
        let actual: Vec<Range<usize>> = spans.iter().flatten().map(|span| bytes.start + span.start..bytes.start + span.end).collect();
        let (before_count, after_count, bytes) = counts;
        let pick = |iter: &mut dyn Iterator<Item = &Range<usize>>, count: usize, bytes: bool| -> Vec<Range<usize>> {
            let mut picked = Vec::new();
            let mut used = 0;
            for range in iter {
                if bytes {
                    let length = range.end - range.start;
                    if used + length > count {
                        break;
                    }
                    used += length;
                    picked.push(range.clone());
                    if used == count {
                        break;
                    }
                } else {
                    picked.push(range.clone());
                    if picked.len() == count {
                        break;
                    }
                }
            }
            picked
        };
        let mut deletions = pick(&mut actual.iter().rev().filter(|range| range.end <= around.start), before_count, bytes);
        deletions.extend(pick(&mut actual.iter().filter(|range| range.start >= around.end), after_count, bytes));
        if deletions.is_empty() {
            return true;
        }
        deletions.sort_by_key(|range| range.start);
        let old_cursor = (self.cursor, self.anchor);
        let old_preedit = self.preedit.clone();
        for range in deletions.iter().rev() {
            self.replace(text, range.clone(), "", true, false);
        }
        let shift =
            |position: usize| position - deletions.iter().filter(|range| range.end <= position).map(|range| range.end - range.start).sum::<usize>();
        self.cursor = shift(old_cursor.0).min(text.len());
        self.anchor = shift(old_cursor.1).min(text.len());
        if let Some(preedit) = old_preedit {
            self.preedit = Some(shift(preedit.start).min(text.len())..shift(preedit.end).min(text.len()));
        }
        true
    }

    /// At the end of a WYSIWYG line, Enter starts a new line after the whole source line (after
    /// a heading's closing brace), not inside hidden markup.
    fn semantic_enter_range(&mut self, ctx: &egui::Context, cache: &highlight::Cache, index: &TextIndex, opts: &Options) -> Option<Range<usize>> {
        if !self.wysiwyg {
            return None;
        }
        let line = index.line_of_byte(self.cursor);
        let bytes = index.line_bytes(line);
        if self.locked_line(ctx, cache, line, opts) {
            let end = self.scan.fold_of(line).map_or(bytes.end, |fold| {
                let last = self.scan.folds[fold].lines.end.saturating_sub(1);
                index.line_bytes(last).end
            });
            return Some(end..end);
        }
        let (caret, spans) = self.semantic_line(ctx, cache, line, opts)?;
        let offset = (self.cursor.clamp(bytes.start, bytes.end) - bytes.start).min(bytes.end.saturating_sub(bytes.start));
        let col = Self::semantic_column(&caret, offset);
        (col >= spans.len() && caret.last().copied() == Some(offset)).then_some(bytes.end..bytes.end)
    }

    /// With wrapping, lays out every line once to know where each starts.
    fn ensure_tops(&mut self, ctx: &egui::Context, cache: &highlight::Cache, opts: &Options) {
        if !self.variable() || self.tops.len() == self.galleys.len() + 1 {
            return;
        }
        let mut tops = Vec::with_capacity(self.galleys.len() + 1);
        let mut y = 0.0;
        for line in 0..self.galleys.len() {
            tops.push(y);
            y += self.line_height(ctx, cache, line, opts);
        }
        tops.push(y);
        self.tops = tops;
    }

    /// A line's height: its galley's (at least one row), or a fold's own.
    fn line_height(&mut self, ctx: &egui::Context, cache: &highlight::Cache, line: usize, opts: &Options) -> f32 {
        let galley = self.galley(ctx, cache, line, opts);
        self.galleys[line].as_ref().and_then(|slot| slot.height).unwrap_or_else(|| galley.rect.height().max(self.row_height))
    }

    fn top(&self, line: usize) -> f32 {
        if self.variable() { self.tops[line] } else { line as f32 * self.row_height }
    }

    fn line_at(&self, y: f32) -> usize {
        let last = self.galleys.len().saturating_sub(1);
        if self.variable() {
            self.tops.partition_point(|top| *top <= y).saturating_sub(1).min(last)
        } else {
            ((y / self.row_height).floor().max(0.0) as usize).min(last)
        }
    }

    /// The caret rectangle for byte `byte`, relative to the text origin.
    fn caret(&mut self, ctx: &egui::Context, text: &str, cache: &highlight::Cache, index: &TextIndex, byte: usize, opts: &Options) -> Rect {
        let line = index.line_of_byte(byte);
        let galley = self.galley(ctx, cache, line, opts);
        let chars = self.char_in_line(text, index, line, byte);
        galley.pos_from_cursor(CCursor::new(chars)).translate(vec2(0.0, self.top(line)))
    }

    /// The byte under `pos`, relative to the text origin.
    fn hit(&mut self, ctx: &egui::Context, text: &str, cache: &highlight::Cache, index: &TextIndex, pos: Vec2, opts: &Options) -> usize {
        let line = self.line_at(pos.y);
        let galley = self.galley(ctx, cache, line, opts);
        let cursor = galley.cursor_from_pos(vec2(pos.x, pos.y - self.top(line)));
        self.byte_in_line(text, index, line, cursor.index.into())
    }

    /// Replaces `range` with `insert`, keeping the copy used to notice outside edits in step.
    /// `typed` lets consecutive typed characters merge into one undo step.
    fn replace(&mut self, text: &mut String, range: Range<usize>, insert: &str, record: bool, typed: bool) {
        let removed = text[range.clone()].to_owned();
        text.replace_range(range.clone(), insert);
        self.seen.replace_range(range.clone(), insert);
        let after = range.start + insert.len();
        if record {
            let merge = typed && self.typing && removed.is_empty();
            match self.undo.last_mut() {
                Some(last) if merge && last.removed.is_empty() && last.at + last.inserted.len() == range.start => {
                    last.inserted.push_str(insert);
                    last.after = (after, after);
                }
                _ => self.undo.push(Edit {
                    at: range.start,
                    removed,
                    inserted: insert.to_owned(),
                    before: (self.cursor, self.anchor),
                    after: (after, after),
                }),
            }
            self.redo.clear();
        }
        self.typing = typed && !insert.contains('\n');
        self.cursor = after;
        self.anchor = after;
    }

    fn selection(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    /// Undoes (or redoes) one step; `false` when there is none.
    fn step(&mut self, text: &mut String, redo: bool) -> bool {
        let Some(edit) = (if redo { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let (range, insert, cursor) = if redo {
            (edit.at..edit.at + edit.removed.len(), &edit.inserted, edit.after)
        } else {
            (edit.at..edit.at + edit.inserted.len(), &edit.removed, edit.before)
        };
        if range.end > text.len() || !text.is_char_boundary(range.start) || !text.is_char_boundary(range.end) {
            // The history no longer fits the text; drop it rather than corrupt the buffer.
            self.undo.clear();
            self.redo.clear();
            return false;
        }
        text.replace_range(range.clone(), insert);
        self.seen.replace_range(range, insert);
        (self.cursor, self.anchor) = cursor;
        self.typing = false;
        if redo {
            self.undo.push(edit)
        } else {
            self.redo.push(edit)
        }
        true
    }

    /// Undo or redo from a menu or toolbar: applies one step and moves the stored cursor.
    pub(crate) fn undo_redo(&mut self, ctx: &egui::Context, id: Id, text: &mut String, redo: bool) -> bool {
        let mut state = TextEditState::load(ctx, id).unwrap_or_default();
        if let Some(range) = state.cursor.char_range() {
            let (primary, secondary): (usize, usize) = (range.primary.index.into(), range.secondary.index.into());
            self.cursor = byte_of_char(text, primary);
            self.anchor = byte_of_char(text, secondary);
        }
        if !self.step(text, redo) {
            return false;
        }
        let (cursor, anchor) = (text[..self.cursor].chars().count(), text[..self.anchor].chars().count());
        state.cursor.set_char_range(Some(CCursorRange { primary: CCursor::new(cursor), secondary: CCursor::new(anchor), h_pos: None }));
        state.store(ctx, id);
        true
    }

    /// The start of the word left of `at`; at a line start, the end of the line before.
    /// The text selected in Visual mode; charwise includes the cursor character, linewise
    /// expands both ends to whole lines.
    fn vim_visual_range(&self, text: &str, index: &TextIndex, linewise: bool) -> Range<usize> {
        let (from, to) = (self.anchor.min(self.cursor), self.anchor.max(self.cursor));
        if linewise {
            let first = index.line_of_byte(from);
            let last = index.line_of_byte(to);
            let start = index.line_bytes(first).start;
            let line_end = index.line_bytes(last).end;
            let end = if line_end < text.len() { line_end + 1 } else { line_end };
            start..end
        } else {
            let end = to + text[to..].chars().next().map_or(0, char::len_utf8);
            from..end.min(text.len())
        }
    }

    fn word_left(text: &str, at: usize) -> usize {
        let mut chars = text[..at].char_indices().rev().peekable();
        let mut start = at;
        while let Some((byte, _)) = chars.next_if(|(_, ch)| !is_word(*ch) && *ch != '\n') {
            start = byte;
        }
        if start == at
            && let Some((byte, '\n')) = chars.peek().copied()
        {
            return byte;
        }
        while let Some((byte, _)) = chars.next_if(|(_, ch)| is_word(*ch)) {
            start = byte;
        }
        start
    }

    /// The end of the word right of `at`; at a line end, the start of the line after.
    fn word_right(text: &str, at: usize) -> usize {
        let rest = &text[at..];
        if rest.starts_with('\n') {
            return at + 1;
        }
        let mut chars = rest.char_indices().peekable();
        while chars.next_if(|(_, ch)| !is_word(*ch) && *ch != '\n').is_some() {}
        while chars.next_if(|(_, ch)| is_word(*ch)).is_some() {}
        at + chars.peek().map_or(rest.len(), |(byte, _)| *byte)
    }

    /// The word under a double-click at `at`, without crossing the space before it.
    fn click_word(text: &str, at: usize) -> std::ops::Range<usize> {
        let end = Self::word_right(text, at);
        Self::word_left(text, end)..end
    }

    /// Rectangular selections between two byte offsets, one per line at equal character columns.
    fn column_ranges(text: &str, anchor: usize, current: usize) -> Vec<Range<usize>> {
        let anchor = anchor.min(text.len());
        let current = current.min(text.len());
        let mut starts = vec![0usize];
        for (index, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(index + 1);
            }
        }
        let line_bounds = |offset: usize| {
            let line = starts.iter().rposition(|start| *start <= offset).unwrap_or(0);
            let start = starts[line];
            let end = if line + 1 < starts.len() { starts[line + 1] - 1 } else { text.len() };
            (line, start, end)
        };
        let (anchor_line, anchor_start, _) = line_bounds(anchor);
        let (current_line, current_start, _) = line_bounds(current);
        let anchor_col = text[anchor_start..anchor].chars().count();
        let current_col = text[current_start..current].chars().count();
        let (first, last, min_col, max_col) = if anchor_line <= current_line {
            (anchor_line, current_line, anchor_col.min(current_col), anchor_col.max(current_col))
        } else {
            (current_line, anchor_line, anchor_col.min(current_col), anchor_col.max(current_col))
        };
        (first..=last)
            .map(|line| {
                let start = starts[line];
                let end = if line + 1 < starts.len() { starts[line + 1] - 1 } else { text.len() };
                let line_text = &text[start..end];
                let from = start + byte_of_char(line_text, min_col.min(line_text.chars().count()));
                let to = start + byte_of_char(line_text, max_col.min(line_text.chars().count()));
                from..to
            })
            .collect()
    }

    /// Moves the caret one row up or down, keeping its x.
    #[allow(clippy::too_many_arguments)]
    fn vertical(&mut self, ctx: &egui::Context, text: &str, cache: &highlight::Cache, index: &TextIndex, opts: &Options, down: bool) -> usize {
        let line = index.line_of_byte(self.cursor);
        let galley = self.galley(ctx, cache, line, opts);
        let ccursor = CCursor::new(self.char_in_line(text, index, line, self.cursor));
        let x = self.desired_x.unwrap_or_else(|| galley.pos_from_cursor(ccursor).center().x);
        self.desired_x = Some(x);
        if self.locked_line(ctx, cache, line, opts) {
            let range = self.scan.fold_of(line).map_or(line..line + 1, |fold| self.scan.folds[fold].lines.clone());
            let (target_line, row) = if down {
                let Some(next) = self.adjacent_visible_line(ctx, cache, index, range.end, true, opts) else { return text.len() };
                (next, 0)
            } else {
                let Some(previous) =
                    range.start.checked_sub(1).and_then(|previous| self.adjacent_visible_line(ctx, cache, index, previous, false, opts))
                else {
                    return 0;
                };
                (previous, usize::MAX)
            };
            let target = self.galley(ctx, cache, target_line, opts);
            let row = if row == usize::MAX { target.rows.len().saturating_sub(1) } else { row.min(target.rows.len().saturating_sub(1)) };
            let cursor = target.rows.get(row).map_or(0, |target_row| target.cursor_from_pos(vec2(x, target_row.rect().center().y)).index.into());
            return self.byte_in_line(text, index, target_line, cursor);
        }
        let row = galley.layout_from_cursor(ccursor).row;
        let in_line = |galley: &Galley, row: usize| galley.cursor_from_pos(vec2(x, galley.rows[row].rect().center().y));
        let (line, target) = if down && row + 1 < galley.rows.len() {
            (line, in_line(&galley, row + 1))
        } else if !down && row > 0 {
            (line, in_line(&galley, row - 1))
        } else if down {
            let Some(next_line) = self.adjacent_visible_line(ctx, cache, index, line + 1, true, opts) else { return text.len() };
            let next = self.galley(ctx, cache, next_line, opts);
            (next_line, in_line(&next, 0))
        } else if line > 0
            && let Some(previous_line) = self.adjacent_visible_line(ctx, cache, index, line - 1, false, opts)
        {
            let previous = self.galley(ctx, cache, previous_line, opts);
            (previous_line, in_line(&previous, previous.rows.len() - 1))
        } else {
            return 0;
        };
        self.byte_in_line(text, index, line, target.index.into())
    }

    /// The byte one page (`view` points less a row) above or below the caret, by the lines as
    /// they are drawn: a closed fold counts as its block's height, not its source lines, and the
    /// caret keeps its x.
    #[allow(clippy::too_many_arguments)]
    fn page(&mut self, ctx: &egui::Context, text: &str, cache: &highlight::Cache, index: &TextIndex, opts: &Options, view: f32, down: bool) -> usize {
        let caret = self.caret(ctx, text, cache, index, self.cursor, opts);
        let x = *self.desired_x.get_or_insert(caret.center().x);
        let step = (view - self.row_height).max(self.row_height);
        let y = caret.center().y + if down { step } else { -step };
        let lines = self.galleys.len();
        let total = if self.variable() { self.tops.get(lines).copied().unwrap_or_default() } else { lines as f32 * self.row_height };
        if y < 0.0 {
            0
        } else if y >= total {
            text.len()
        } else {
            self.hit(ctx, text, cache, index, vec2(x, y), opts)
        }
    }

    fn refresh_structured_action_identity(&mut self, opts: &Options) {
        let identity = if self.wysiwyg && opts.interactive && !opts.typst {
            opts.structured_revision.zip(opts.structured_activation.as_ref()).zip(self.scan.edit_source_digest.as_ref()).map(
                |((revision, activation), digest)| StructuredActionIdentity {
                    revision,
                    activation: activation.clone(),
                    digest: digest.clone(),
                    cursor: self.cursor,
                    anchor: self.anchor,
                    extras: self.extras.clone(),
                },
            )
        } else {
            None
        };
        if self.structured_action_identity != identity {
            self.structured_action_generation = self.structured_action_generation.wrapping_add(1);
            self.structured_action_identity = identity;
        }
    }

    pub(crate) fn retire_structured_actions(&mut self) {
        if self.structured_action_identity.take().is_some() {
            self.structured_action_generation = self.structured_action_generation.wrapping_add(1);
        }
    }

    fn structured_action_slot(&self, origin: egui::Pos2, line: usize, width: f32, row: usize) -> Rect {
        Rect::from_min_size(
            pos2(origin.x, origin.y + self.top(line) + BLOCK_PAD / 2.0 + row as f32 * STRUCTURED_ACTION_HEIGHT),
            vec2(width, theme::size::SLIM),
        )
    }

    fn pointer_on_structured_action(&self, pointer: egui::Pos2, origin: egui::Pos2, width: f32) -> bool {
        if self.structured_action_identity.is_none() {
            return false;
        }
        let line = self.line_at(pointer.y - origin.y);
        self.scan.has_edit_action(line)
            && self.scan.fold_of(line).is_some_and(|fold| self.open_fold != Some(fold))
            && (0..self.scan.edit_action_count(line)).any(|row| self.structured_action_slot(origin, line, width, row).contains(pointer))
    }

    #[allow(clippy::too_many_lines, clippy::too_many_arguments)]
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        id: Id,
        path: &Path,
        text: &mut String,
        cache: &mut highlight::Cache,
        index: &mut TextIndex,
        opts: &Options,
    ) -> Output {
        let ctx = ui.ctx().clone();
        if self.path.as_deref() != Some(path) {
            self.switch_to(path);
        }
        // Visual always wraps, as prose does.
        let wrap_width = (opts.wrap || opts.visual).then(|| (ui.available_width() - SCROLL_BAR - GUTTER - PAD).max(80.0));
        self.sync(&ctx, text, cache, index, opts, wrap_width);
        self.set_spelling(index, opts.spelling, opts.spelling_color);
        self.ensure_tops(&ctx, cache, opts);

        // The cursor lives in egui's text-edit state, where the rest of the app reads and sets it.
        let mut state = TextEditState::load(&ctx, id).unwrap_or_default();
        let (primary, secondary) = state.cursor.char_range().map_or((0, 0), |range| (range.primary.index.into(), range.secondary.index.into()));
        let to_byte = |chars: usize| index.char_to_byte(chars.min(index.char_count()));
        (self.cursor, self.anchor) = (to_byte(primary), to_byte(secondary));
        if self.preedit.as_ref().is_some_and(|range| range.end > text.len()) {
            self.preedit = None;
        }
        if std::mem::take(&mut self.after_preamble)
            && self.visual
            && !opts.typst
            && (self.cursor, self.anchor) == (0, 0)
            && let Some(fold) = self.scan.folds.first().filter(|fold| matches!(fold.kind, crate::visual::FoldKind::Preamble))
            && fold.lines.end < index.line_count()
        {
            let body = index.line_bytes(fold.lines.end).start;
            (self.cursor, self.anchor) = (body, body);
        }
        let has_focus = opts.interactive && ctx.memory(|memory| memory.has_focus(id));
        self.set_raw_line(has_focus.then(|| index.line_of_byte(self.cursor)));
        self.ensure_tops(&ctx, cache, opts);
        if self.snap_hidden_cursor(&ctx, cache, index, opts) {
            self.set_raw_line(has_focus.then(|| index.line_of_byte(self.cursor)));
            self.ensure_tops(&ctx, cache, opts);
        }
        if self.snap_locked_cursor(&ctx, cache, index, opts) {
            self.set_raw_line(has_focus.then(|| index.line_of_byte(self.cursor)));
            self.ensure_tops(&ctx, cache, opts);
        }

        let lines = self.galleys.len();
        let height = if self.variable() { self.tops[lines] } else { lines as f32 * self.row_height };
        let char_width = ctx.fonts_mut(|fonts| fonts.glyph_width(opts.font, 'x'));
        let width = if self.variable() {
            ui.available_width()
        } else {
            ui.available_width().max(GUTTER + index.longest_line() as f32 * char_width + 2.0 * PAD + SCROLL_BAR)
        };
        let (rect, _) = ui.allocate_exact_size(vec2(width, height + 2.0 * PAD), Sense::hover());
        let sense = if opts.interactive { Sense::click_and_drag() } else { Sense::hover() };
        let response = ui.interact(rect, id, sense);
        let origin = rect.min + vec2(GUTTER, PAD);
        self.refresh_structured_action_identity(opts);
        let initial_structured_generation = self.structured_action_generation;
        let table_width = self.wrap_width.unwrap_or(width);
        if response.hovered() && opts.interactive {
            ctx.set_cursor_icon(CursorIcon::Text);
        }

        let viewport = ctx.viewport_id();
        let frame_nr = ctx.cumulative_frame_nr_for(viewport);
        let target = ImeTarget::new(id, self.epoch);
        let mut ime = self.ime.take().unwrap_or_default();
        let mut changed = false;
        let mut moved = false;

        // Pointer: press places the caret (Shift extends), drag selects, double and triple click
        // select a word and a line; Alt+click adds a caret and Alt+drag selects a column.
        if opts.interactive && !ui.input(|input| input.pointer.primary_down()) {
            self.column_anchor = None;
        }
        if opts.interactive
            && let Some(pointer) = response.interact_pointer_pos()
            // This reserved child control is not an editor click. In
            // particular a press must not retire its own selection/ID.
            && !self.pointer_on_structured_action(pointer, origin, table_width)
        {
            let hit = self.hit(&ctx, text, cache, index, pointer - origin, opts);
            let shift = ui.input(|input| input.modifiers.shift);
            let alt = ui.input(|input| input.modifiers.alt);
            let pressed = ui.input(|input| input.pointer.primary_pressed());
            if response.triple_clicked() {
                let bytes = index.line_bytes(index.line_of_byte(hit));
                (self.anchor, self.cursor) = (bytes.start, (bytes.end + 1).min(text.len()));
            } else if response.double_clicked() {
                let range = Self::click_word(text, hit);
                (self.anchor, self.cursor) = (range.start, range.end);
            } else if alt && pressed {
                response.request_focus();
                self.column_anchor = Some(hit);
                if self.cursor != hit && !self.extras.iter().any(|range| range.start == hit && range.end == hit) {
                    self.extras.push(hit..hit);
                }
            } else if alt && response.dragged() {
                if let Some(anchor) = self.column_anchor {
                    let mut ranges = Self::column_ranges(text, anchor, hit).into_iter();
                    if let Some(first) = ranges.next() {
                        self.anchor = first.start;
                        self.cursor = first.end;
                    }
                    self.extras = ranges.collect();
                    self.multi_pattern = None;
                }
            } else if pressed {
                response.request_focus();
                self.cursor = hit;
                if !shift {
                    self.anchor = hit;
                }
            } else if response.dragged() {
                self.cursor = hit;
            }
            if !alt && (pressed || response.double_clicked() || response.triple_clicked()) {
                self.extras.clear();
                self.multi_pattern = None;
            }
            self.desired_x = None;
            self.typing = false;
            if self.preedit.take().is_some() {
                ctx.memory_mut(|memory| memory.interrupt_ime());
            }
        }

        let hover = if opts.interactive
            && response.hovered()
            && !ui.input(|input| input.pointer.any_down())
            && let Some(pointer) = ui.input(|input| input.pointer.hover_pos())
            && rect.contains(pointer)
        {
            let hit = self.hit(&ctx, text, cache, index, pointer - origin, opts);
            Some((index.byte_to_char(hit), pointer))
        } else {
            None
        };

        // Screen readers: set the whole value, replace the selection, or move the selection, by
        // positions in the text runs given out last frame.
        if opts.interactive {
            let requests: Vec<accesskit::ActionRequest> = ui.input(|input| {
                input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        Event::AccessKitActionRequest(request)
                            if request.target_node == id.accesskit_id() && request.target_tree == accesskit::TreeId::ROOT =>
                        {
                            Some(request.clone())
                        }
                        _ => None,
                    })
                    .collect()
            });
            for request in requests {
                match (request.action, request.data) {
                    (accesskit::Action::SetValue, Some(accesskit::ActionData::Value(value))) => {
                        self.replace(text, 0..text.len(), &value, true, false);
                    }
                    (accesskit::Action::ReplaceSelectedText, Some(accesskit::ActionData::Value(value))) => {
                        self.replace(text, self.selection(), &value, true, false);
                    }
                    (accesskit::Action::SetTextSelection, Some(accesskit::ActionData::SetTextSelection(selection))) => {
                        let anchor = self.byte_at(&ctx, text, cache, index, &selection.anchor, opts);
                        let focus = self.byte_at(&ctx, text, cache, index, &selection.focus, opts);
                        if let (Some(anchor), Some(focus)) = (anchor, focus) {
                            (self.anchor, self.cursor) = (anchor, focus);
                            self.typing = false;
                            moved = true;
                        }
                        continue;
                    }
                    _ => continue,
                }
                changed = true;
                moved = true;
                if self.preedit.take().is_some() {
                    ctx.memory_mut(|memory| memory.interrupt_ime());
                }
                ime.note_application_change(viewport, frame_nr, target);
                self.sync(&ctx, text, cache, index, opts, wrap_width);
                self.set_spelling(index, &[], opts.spelling_color);
                self.ensure_tops(&ctx, cache, opts);
            }
        }

        let focused = opts.interactive && ctx.memory(|memory| memory.has_focus(id));
        if !focused {
            // A composition ends with the focus; its text stays as typed.
            self.preedit = None;
        }
        if focused {
            ctx.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: opts.escape || opts.vim },
                )
            });
            if opts.vim && !self.vim {
                self.vim_normal = true;
            }
            self.vim = opts.vim;
            if !opts.vim {
                self.vim_normal = false;
                self.vim_pending = None;
                self.vim_recording = None;
            }
            let events = ui.input(|input| input.events.clone());
            let word_key = |modifiers: egui::Modifiers| if cfg!(target_os = "macos") { modifiers.alt } else { modifiers.ctrl };
            let mut queue: std::collections::VecDeque<Event> = events.into_iter().collect();
            while let Some(event) = queue.pop_front() {
                let replaying = self.vim_replay_left > 0;
                if replaying {
                    self.vim_replay_left -= 1;
                }
                if self.vim_recording.is_some() && !replaying {
                    let stop_q = self.vim_normal && matches!(&event, Event::Text(text) if text == "q");
                    let recordable = matches!(&event, Event::Text(_) | Event::Paste(_))
                        || matches!(&event, Event::Key { key: Key::Escape | Key::Enter | Key::Backspace | Key::Delete, pressed: true, .. });
                    if !stop_q
                        && recordable
                        && let Some((_, recorded)) = &mut self.vim_recording
                    {
                        recorded.push(event.clone());
                    }
                }
                let mut mutated = false;
                let mut ime_receipt = None;
                match &event {
                    Event::Key { key: Key::Escape, pressed: true, .. } if self.vim => {
                        if self.vim_search_input.is_some() {
                            self.vim_search_input = None;
                            self.vim_count = None;
                            self.vim_pending = None;
                            self.vim_normal = true;
                            continue;
                        }
                        self.vim_count = None;
                        if self.vim_visual {
                            self.vim_visual = false;
                            self.vim_linewise = false;
                            self.anchor = self.cursor;
                        } else if !self.vim_normal && !text[..self.cursor].ends_with('\n') && self.cursor > 0 {
                            self.cursor -= text[..self.cursor].chars().next_back().map_or(0, char::len_utf8);
                            self.anchor = self.cursor;
                            self.desired_x = None;
                            moved = true;
                        }
                        self.vim_normal = true;
                        self.vim_pending = None;
                    }
                    Event::Key { key: Key::Escape, pressed: true, .. } if !self.vim => {
                        self.extras.clear();
                        self.multi_pattern = None;
                    }
                    Event::Key { key: Key::Enter, pressed: true, .. } if self.vim && self.vim_search_input.is_some() => {
                        let input = self.vim_search_input.take().unwrap_or_default();
                        self.vim_count = None;
                        self.vim_normal = true;
                        if !input.is_empty() {
                            let forward = self.vim_search_asking_forward;
                            if let Some(at) = Self::vim_find(text, self.cursor, &input, forward) {
                                self.cursor = at;
                                self.anchor = at;
                                self.desired_x = None;
                                moved = true;
                            }
                            self.vim_search = Some(input);
                            self.vim_search_forward = forward;
                        }
                    }
                    Event::Key { key: Key::Backspace, pressed: true, .. } if self.vim && self.vim_search_input.is_some() => {
                        if let Some(input) = &mut self.vim_search_input {
                            input.pop();
                        }
                    }
                    // Vim commands are ordinary characters in Normal and Visual modes.
                    Event::Text(typed) if self.vim && (self.vim_normal || self.vim_visual) => {
                        let Some(command) = typed.chars().next() else { continue };
                        if let Some(input) = &mut self.vim_search_input {
                            if !command.is_control() {
                                input.push(command);
                            }
                            continue;
                        }
                        if self.vim_pending == Some('"') {
                            self.vim_pending = None;
                            if command.is_ascii_lowercase() {
                                self.vim_register = Some(command);
                            }
                            continue;
                        }
                        if command == '"' && self.vim_pending.is_none() {
                            self.vim_pending = Some('"');
                            continue;
                        }
                        if let Some(digit) = command.to_digit(10)
                            && (digit > 0 || self.vim_count.is_some())
                        {
                            let count = self.vim_count.unwrap_or(0).saturating_mul(10).saturating_add(digit as usize);
                            self.vim_count = Some(count.min(9999));
                            continue;
                        }
                        let explicit = self.vim_count.take();
                        let count = explicit.unwrap_or(1).max(1);
                        let line = index.line_of_byte(self.cursor);
                        let bytes = index.line_bytes(line);
                        let last_line = index.line_count().saturating_sub(1);
                        let next = self.cursor + text[self.cursor..].chars().next().map_or(0, char::len_utf8);
                        let run = |command: char, at: usize, count: usize| -> usize {
                            match command {
                                'h' => (0..count).fold(at, |at, _| at - text[..at].chars().next_back().map_or(0, char::len_utf8)),
                                'l' => (0..count).fold(at, |at, _| {
                                    if text[at..].starts_with('\n') { at } else { at + text[at..].chars().next().map_or(0, char::len_utf8) }
                                }),
                                'w' => (0..count).fold(at, |at, _| Self::word_right(text, at)),
                                'b' => (0..count).fold(at, |at, _| Self::word_left(text, at)),
                                _ => at,
                            }
                        };
                        let mut caret = None;
                        if self.vim_visual {
                            match command {
                                'h' if !self.vim_linewise => caret = Some(run('h', self.cursor, count)),
                                'l' if !self.vim_linewise => caret = Some(run('l', self.cursor, count)),
                                'j' | 'k' => {
                                    if self.vim_linewise {
                                        let target = if command == 'j' { (line + count).min(last_line) } else { line.saturating_sub(count) };
                                        caret = Some(index.line_bytes(target).end);
                                    } else {
                                        let mut at = self.cursor;
                                        for _ in 0..count {
                                            self.cursor = at;
                                            at = self.vertical(&ctx, text, cache, index, opts, command == 'j');
                                        }
                                        caret = Some(at);
                                    }
                                }
                                '0' => caret = Some(bytes.start),
                                '$' => caret = Some(bytes.end),
                                'w' => caret = Some(run('w', self.cursor, count)),
                                'b' => caret = Some(run('b', self.cursor, count)),
                                'G' => {
                                    caret = Some(match explicit {
                                        Some(line_number) => index.line_bytes((line_number.saturating_sub(1)).min(last_line)).start,
                                        None => text.len(),
                                    });
                                }
                                'd' | 'x' | 'c' | 'y' => {
                                    let range = self.vim_visual_range(text, index, self.vim_linewise);
                                    let removed = text[range.clone()].to_owned();
                                    if command == 'y' {
                                        if !removed.is_empty() {
                                            ctx.copy_text(removed.clone());
                                        }
                                        self.vim_remember(&removed);
                                    } else {
                                        self.vim_remember(&removed);
                                        self.replace(text, range.clone(), "", true, false);
                                        mutated = true;
                                        if command == 'c' {
                                            self.vim_normal = false;
                                        }
                                    }
                                    self.vim_visual = false;
                                    self.vim_linewise = false;
                                    if command != 'c' {
                                        self.vim_normal = true;
                                    }
                                    caret = Some(range.start);
                                }
                                'v' | 'V' => {
                                    self.vim_visual = false;
                                    self.vim_linewise = false;
                                }
                                _ => {}
                            }
                        } else if command == 'q' && self.vim_recording.is_some() {
                            if let Some((register, recorded)) = self.vim_recording.take() {
                                self.vim_macros.insert(register, recorded);
                            }
                            self.vim_pending = None;
                        } else if matches!(command, '/' | '?') {
                            self.vim_search_input = Some(String::new());
                            self.vim_search_asking_forward = command == '/';
                            self.vim_visual = false;
                            self.vim_normal = true;
                            continue;
                        } else if matches!(command, 'n' | 'N') {
                            if let Some(pattern) = self.vim_search.clone() {
                                let forward = if command == 'n' { self.vim_search_forward } else { !self.vim_search_forward };
                                if let Some(at) = Self::vim_find(text, self.cursor, &pattern, forward) {
                                    caret = Some(at);
                                }
                            }
                        } else {
                            match (self.vim_pending.take(), command) {
                                (Some('d'), 'd') => {
                                    let end_line = (line + count - 1).min(last_line);
                                    let end = index.line_bytes(end_line).end;
                                    let end = if end < text.len() { end + 1 } else { end };
                                    if end > bytes.start {
                                        let removed = text[bytes.start..end].to_owned();
                                        self.vim_remember(&removed);
                                        self.replace(text, bytes.start..end, "", true, false);
                                        mutated = true;
                                    } else {
                                        let _ = self.vim_register.take();
                                    }
                                    caret = Some(bytes.start.min(text.len()));
                                }
                                (Some('g'), 'g') => {
                                    caret = Some(match explicit {
                                        Some(line_number) => index.line_bytes((line_number.saturating_sub(1)).min(last_line)).start,
                                        None => 0,
                                    });
                                }
                                (Some('q'), register) if register.is_ascii_lowercase() => {
                                    self.vim_recording = Some((register, Vec::new()));
                                }
                                (Some('@'), register) if register.is_ascii_lowercase() => {
                                    if let Some(recorded) = self.vim_macros.get(&register).cloned()
                                        && !recorded.is_empty()
                                        && self.vim_replay_left < MAX_MACRO_STEPS
                                    {
                                        let take = recorded.len().min(MAX_MACRO_STEPS - self.vim_replay_left);
                                        for macro_event in recorded[..take].iter().rev() {
                                            queue.push_front(macro_event.clone());
                                        }
                                        self.vim_replay_left += take;
                                    }
                                }
                                (Some(_), _) => {}
                                (None, 'd') => {
                                    self.vim_pending = Some('d');
                                    self.vim_count = explicit;
                                }
                                (None, 'g') => {
                                    self.vim_pending = Some('g');
                                    self.vim_count = explicit;
                                }
                                (None, 'v') => {
                                    self.vim_visual = true;
                                    self.vim_linewise = false;
                                    self.anchor = self.cursor;
                                }
                                (None, 'V') => {
                                    self.vim_visual = true;
                                    self.vim_linewise = true;
                                    self.anchor = bytes.start;
                                    caret = Some(bytes.end);
                                }
                                (None, 'p' | 'P') => {
                                    let pasted = match self.vim_register.take() {
                                        Some(register) => self.vim_registers.get(&register).cloned().unwrap_or_default(),
                                        None => self.vim_unnamed.clone(),
                                    };
                                    if !pasted.is_empty() {
                                        let at = if command == 'p' { next.min(text.len()) } else { self.cursor };
                                        self.replace(text, at..at, &pasted, true, false);
                                        caret = Some(self.cursor);
                                        mutated = true;
                                    }
                                }
                                (None, 'q') => self.vim_pending = Some('q'),
                                (None, '@') => self.vim_pending = Some('@'),
                                (None, 'i') => self.vim_normal = false,
                                (None, 'a') => {
                                    if next > self.cursor {
                                        caret = Some(next);
                                    }
                                    self.vim_normal = false;
                                }
                                (None, 'h') => caret = Some(run('h', self.cursor, count)),
                                (None, 'l') => caret = Some(run('l', self.cursor, count)),
                                (None, 'j' | 'k') => {
                                    let mut at = self.cursor;
                                    for _ in 0..count {
                                        self.cursor = at;
                                        at = self.vertical(&ctx, text, cache, index, opts, command == 'j');
                                    }
                                    caret = Some(at);
                                }
                                (None, '0') => caret = Some(bytes.start),
                                (None, '$') => {
                                    let last = if bytes.end > bytes.start {
                                        text[..bytes.end].char_indices().next_back().map_or(bytes.start, |(byte, _)| byte)
                                    } else {
                                        bytes.start
                                    };
                                    caret = Some(last);
                                }
                                (None, 'w') => caret = Some(run('w', self.cursor, count)),
                                (None, 'b') => caret = Some(run('b', self.cursor, count)),
                                (None, 'x') => {
                                    let mut end = self.cursor;
                                    for _ in 0..count {
                                        if end >= bytes.end || text[end..].starts_with('\n') {
                                            break;
                                        }
                                        end += text[end..].chars().next().map_or(0, char::len_utf8);
                                    }
                                    if end > self.cursor {
                                        let removed = text[self.cursor..end].to_owned();
                                        self.vim_remember(&removed);
                                        self.replace(text, self.cursor..end, "", true, false);
                                        mutated = true;
                                    } else {
                                        let _ = self.vim_register.take();
                                    }
                                }
                                (None, 'o') => {
                                    self.replace(text, bytes.end..bytes.end, "\n", true, false);
                                    caret = Some(bytes.end + 1);
                                    self.vim_normal = false;
                                    mutated = true;
                                }
                                (None, 'O') => {
                                    self.replace(text, bytes.start..bytes.start, "\n", true, false);
                                    caret = Some(bytes.start);
                                    self.vim_normal = false;
                                    mutated = true;
                                }
                                (None, 'G') => {
                                    caret = Some(match explicit {
                                        Some(line_number) => index.line_bytes((line_number.saturating_sub(1)).min(last_line)).start,
                                        None => text.len(),
                                    });
                                }
                                (None, 'u') => mutated = self.step(text, false),
                                _ => {}
                            }
                        }
                        if let Some(caret) = caret {
                            self.cursor = caret;
                            if !self.vim_visual {
                                self.anchor = caret;
                            }
                            self.extras.clear();
                            self.multi_pattern = None;
                            self.desired_x = None;
                            self.typing = false;
                            moved = true;
                        }
                    }
                    Event::Key { key: Key::Backspace | Key::Delete | Key::Enter | Key::Tab, pressed: true, .. } if self.vim && self.vim_normal => {}
                    Event::Text(typed) if !typed.is_empty() && !typed.chars().any(char::is_control) && self.preedit.is_none() => {
                        let selected = self.selection();
                        if selected.is_empty() && self.extras.is_empty() && self.cursor_on_locked(&ctx, cache, index, opts) {
                            continue;
                        }
                        let semantic = (self.extras.is_empty() && !selected.is_empty())
                            .then(|| self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: typed, typed: true }))
                            .flatten();
                        if let Some(changed) = semantic {
                            mutated = changed;
                        } else {
                            let mut edits = vec![(selected, typed.clone())];
                            edits.extend(self.extras.iter().map(|range| (range.clone(), typed.clone())));
                            mutated = self.replace_many(text, edits, true);
                        }
                    }
                    Event::Paste(pasted) => {
                        let pasted = pasted.replace("\r\n", "\n");
                        let selected = self.selection();
                        if selected.is_empty() && self.extras.is_empty() && self.cursor_on_locked(&ctx, cache, index, opts) {
                            continue;
                        }
                        let semantic = (self.extras.is_empty() && !selected.is_empty())
                            .then(|| self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: &pasted, typed: false }))
                            .flatten();
                        if let Some(changed) = semantic {
                            mutated = changed;
                        } else {
                            let mut edits = vec![(selected, pasted.clone())];
                            edits.extend(self.extras.iter().map(|range| (range.clone(), pasted.clone())));
                            mutated = self.replace_many(text, edits, false);
                        }
                    }
                    Event::Copy | Event::Cut => {
                        let selected = self.selection();
                        if !selected.is_empty() {
                            let visible = self.extras.is_empty().then(|| self.semantic_selected_text(&ctx, cache, index, opts, text)).flatten();
                            ctx.copy_text(visible.clone().unwrap_or_else(|| text[selected.clone()].to_owned()));
                            if matches!(event, Event::Cut) {
                                let semantic = (self.extras.is_empty() && visible.is_some())
                                    .then(|| self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: "", typed: false }))
                                    .flatten();
                                if let Some(changed) = semantic {
                                    mutated = changed;
                                } else {
                                    self.replace(text, selected, "", true, false);
                                    mutated = true;
                                }
                                self.extras.clear();
                                self.multi_pattern = None;
                            }
                        }
                    }
                    Event::Ime(ime_event) => {
                        self.extras.clear();
                        self.multi_pattern = None;
                        if self.preedit.is_none() && self.selection().is_empty() && self.cursor_on_locked(&ctx, cache, index, opts) {
                            continue;
                        }
                        let committed =
                            |editor: &Self, text: &str| ImeMutationStamp::from_committed(text, editor.cursor, editor.anchor, editor.preedit.clone());
                        match ime_event {
                            ImeEvent::Preedit { text: preedit, .. } | ImeEvent::Commit(preedit)
                                if (preedit.is_empty() && self.preedit.is_none()) || preedit == "\n" || preedit == "\r" => {}
                            ImeEvent::Preedit { text: preedit, .. } => {
                                let previous = self.preedit.take();
                                let semantic = (previous.is_none() && self.extras.is_empty() && !preedit.is_empty())
                                    .then(|| self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: preedit, typed: false }))
                                    .flatten();
                                if let Some(changed) = semantic {
                                    if changed {
                                        let start = self.cursor.saturating_sub(preedit.len());
                                        self.preedit = Some(start..self.cursor);
                                    }
                                    mutated = changed;
                                } else {
                                    let range = previous.unwrap_or_else(|| self.selection());
                                    let start = range.start;
                                    self.replace(text, range, preedit, false, false);
                                    if !preedit.is_empty() {
                                        self.preedit = Some(start..start + preedit.len());
                                    }
                                    mutated = true;
                                }
                            }
                            ImeEvent::Commit(commit) => {
                                let receipt_before = committed(self, text);
                                let previous = self.preedit.take();
                                let semantic = (previous.is_none() && self.extras.is_empty() && !commit.is_empty())
                                    .then(|| self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: commit, typed: true }))
                                    .flatten();
                                if let Some(changed) = semantic {
                                    ime_receipt = Some((receipt_before, committed(self, text)));
                                    mutated = changed;
                                } else {
                                    let range = previous.unwrap_or_else(|| self.selection());
                                    self.replace(text, range.clone(), "", false, false);
                                    self.replace(text, range.start..range.start, commit, true, false);
                                    ime_receipt = Some((receipt_before, committed(self, text)));
                                    mutated = true;
                                }
                            }
                            ImeEvent::DeleteSurrounding { before_chars, after_chars } => {
                                let receipt_before = committed(self, text);
                                let handled = self.semantic_ime_delete_around(&ctx, cache, index, opts, text, (*before_chars, *after_chars, false));
                                if !handled {
                                    let around = self.preedit.clone().unwrap_or(self.cursor..self.cursor);
                                    let start =
                                        around.start - text[..around.start].chars().rev().take(*before_chars).map(char::len_utf8).sum::<usize>();
                                    let end = around.end + text[around.end..].chars().take(*after_chars).map(char::len_utf8).sum::<usize>();
                                    self.delete_around(text, start..around.start, around.end..end);
                                }
                                ime_receipt = Some((receipt_before, committed(self, text)));
                                mutated = true;
                            }
                            ImeEvent::DeleteSurroundingBytes { before_bytes, after_bytes } => {
                                let receipt_before = committed(self, text);
                                let handled = self.semantic_ime_delete_around(&ctx, cache, index, opts, text, (*before_bytes, *after_bytes, true));
                                if !handled {
                                    let around = self.preedit.clone().unwrap_or(self.cursor..self.cursor);
                                    let mut start = around.start.saturating_sub(*before_bytes);
                                    while !text.is_char_boundary(start) {
                                        start -= 1;
                                    }
                                    let mut end = (around.end + after_bytes).min(text.len());
                                    while !text.is_char_boundary(end) {
                                        end += 1;
                                    }
                                    self.delete_around(text, start..around.start, around.end..end);
                                }
                                ime_receipt = Some((receipt_before, committed(self, text)));
                                mutated = true;
                            }
                            #[expect(deprecated)]
                            ImeEvent::Enabled | ImeEvent::Disabled => {}
                        }
                    }
                    Event::Key { key, pressed: true, modifiers, .. } if self.preedit.is_none() => {
                        let shift = modifiers.shift;
                        let selected = self.selection();
                        let mut caret = None;
                        match key {
                            Key::D if modifiers.command => {
                                self.add_occurrence(text);
                                moved = true;
                            }
                            Key::Enter if modifiers.is_none() || shift => {
                                let semantic: Option<bool> = if self.extras.is_empty() {
                                    if selected.is_empty() {
                                        self.semantic_enter_range(&ctx, cache, index, opts).map(|range| {
                                            self.replace(text, range, "\n", true, false);
                                            true
                                        })
                                    } else {
                                        self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: "\n", typed: false })
                                    }
                                } else {
                                    None
                                };
                                if let Some(changed) = semantic {
                                    mutated = changed;
                                } else {
                                    let mut edits = vec![(selected.clone(), "\n".to_owned())];
                                    edits.extend(self.extras.iter().map(|range| (range.clone(), "\n".to_owned())));
                                    mutated = self.replace_many(text, edits, false);
                                }
                            }
                            Key::Tab if modifiers.is_none() => {
                                if selected.is_empty() && self.extras.is_empty() && self.cursor_on_locked(&ctx, cache, index, opts) {
                                    continue;
                                }
                                let semantic = (self.extras.is_empty() && !selected.is_empty())
                                    .then(|| self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: "\t", typed: true }))
                                    .flatten();
                                if let Some(changed) = semantic {
                                    mutated = changed;
                                } else {
                                    let mut edits = vec![(selected.clone(), "\t".to_owned())];
                                    edits.extend(self.extras.iter().map(|range| (range.clone(), "\t".to_owned())));
                                    mutated = self.replace_many(text, edits, true);
                                }
                            }
                            Key::Backspace | Key::Delete => {
                                if selected.is_empty() && self.extras.is_empty() && self.cursor_on_locked(&ctx, cache, index, opts) {
                                    continue;
                                }
                                let mut selections = vec![selected.clone()];
                                selections.extend(self.extras.iter().cloned());
                                let backspace = *key == Key::Backspace;
                                let mut edits = Vec::new();
                                for selection in selections {
                                    let caret = selection.start;
                                    if !selection.is_empty()
                                        && selection == selected
                                        && self.extras.is_empty()
                                        && let Some(changed) =
                                            self.semantic_replace(&ctx, cache, index, opts, SemanticEdit { text, insert: "", typed: false })
                                    {
                                        mutated |= changed;
                                        continue;
                                    }
                                    let range = if !selection.is_empty() {
                                        Some(selection)
                                    } else if word_key(*modifiers) {
                                        if backspace {
                                            let start = Self::word_left(text, caret);
                                            let start = self.semantic_byte(&ctx, cache, index, opts, start);
                                            (start < caret).then_some(start..caret)
                                        } else {
                                            let end = Self::word_right(text, caret);
                                            let end = self.semantic_byte(&ctx, cache, index, opts, end);
                                            (end > caret).then_some(caret..end)
                                        }
                                    } else if let Some(semantic) = self.semantic_delete_char(&ctx, cache, index, opts, caret, backspace) {
                                        semantic
                                    } else if backspace {
                                        let start = caret - text[..caret].chars().next_back().map_or(0, char::len_utf8);
                                        Some(start..caret)
                                    } else {
                                        let end = caret + text[caret..].chars().next().map_or(0, char::len_utf8);
                                        Some(caret..end)
                                    };
                                    if let Some(range) = range
                                        && !range.is_empty()
                                    {
                                        edits.push((range, String::new()));
                                    }
                                }
                                if !edits.is_empty() {
                                    mutated = self.replace_many(text, edits, false) || mutated;
                                }
                            }
                            Key::ArrowLeft | Key::ArrowRight => {
                                let right = *key == Key::ArrowRight;
                                let moved_to = if !shift && !selected.is_empty() {
                                    if right { selected.end } else { selected.start }
                                } else if word_key(*modifiers) {
                                    let raw = if right { Self::word_right(text, self.cursor) } else { Self::word_left(text, self.cursor) };
                                    self.semantic_byte(&ctx, cache, index, opts, raw)
                                } else if let Some(step) = self.semantic_step(&ctx, text, cache, index, opts, right) {
                                    step
                                } else if right {
                                    self.cursor + text[self.cursor..].chars().next().map_or(0, char::len_utf8)
                                } else {
                                    self.cursor - text[..self.cursor].chars().next_back().map_or(0, char::len_utf8)
                                };
                                caret = Some(moved_to);
                                self.desired_x = None;
                            }
                            Key::ArrowUp | Key::ArrowDown => {
                                caret = Some(self.vertical(&ctx, text, cache, index, opts, *key == Key::ArrowDown));
                            }
                            Key::PageUp | Key::PageDown => {
                                caret = Some(self.page(&ctx, text, cache, index, opts, ui.clip_rect().height(), *key == Key::PageDown));
                            }
                            Key::Home | Key::End => {
                                let end = *key == Key::End;
                                let moved_to = if modifiers.command {
                                    if end { text.len() } else { 0 }
                                } else if let Some(position) = self.semantic_home_end(&ctx, cache, index, opts, end) {
                                    position
                                } else {
                                    let bytes = index.line_bytes(index.line_of_byte(self.cursor));
                                    if end { bytes.end } else { bytes.start }
                                };
                                caret = Some(moved_to);
                                self.desired_x = None;
                            }
                            Key::A if modifiers.command => {
                                (self.anchor, self.cursor) = (0, text.len());
                                moved = true;
                            }
                            Key::Z | Key::Y if modifiers.command => {
                                mutated = self.step(text, *key == Key::Y || shift);
                            }
                            _ => {}
                        }
                        if let Some(caret) = caret {
                            self.cursor = caret;
                            if !shift {
                                self.anchor = caret;
                            }
                            self.extras.clear();
                            self.multi_pattern = None;
                            self.typing = false;
                            moved = true;
                        }
                    }
                    _ => {}
                }
                if mutated {
                    changed = true;
                    moved = true;
                    if !matches!(event, Event::Key { key: Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown, .. }) {
                        self.desired_x = None;
                    }
                    match ime_receipt {
                        Some((before, after)) => {
                            ime.note_input_method_apply(viewport, frame_nr, target, before, after);
                        }
                        None if !matches!(event, Event::Ime(_)) => {
                            ime.note_application_change(viewport, frame_nr, target);
                        }
                        None => {}
                    }
                    self.sync(&ctx, text, cache, index, opts, wrap_width);
                    // The marks belong to the checked text; an edit drops them, as it does in the
                    // classic editor from the next frame on.
                    self.set_spelling(index, &[], opts.spelling_color);
                    self.ensure_tops(&ctx, cache, opts);
                }
            }
        }

        // The caret may have moved to another line: draw that one as source.
        self.snap_hidden_cursor(&ctx, cache, index, opts);
        self.snap_locked_cursor(&ctx, cache, index, opts);
        self.set_raw_line(ctx.memory(|memory| memory.has_focus(id)).then(|| index.line_of_byte(self.cursor)));
        self.ensure_tops(&ctx, cache, opts);
        // Paint the lines on screen: active line, selection, text, pre-edit underline, numbers.
        let painter = ui.painter_at(rect.intersect(ui.clip_rect()));
        let visible = ui.clip_rect().intersect(rect);
        let lines = self.galleys.len();
        let first = self.line_at(visible.top() - origin.y);
        let last = self.line_at(visible.bottom() - origin.y);
        let cursor_line = index.line_of_byte(self.cursor);
        self.refresh_structured_action_identity(opts);
        let mut structured_request = None;
        let mut multiple_structured_requests = false;
        let selected = self.selection();
        let selection_fill = ui.visuals().selection.bg_fill;
        let selection_marker = ui.visuals().selection.stroke;
        for line in first..=last.min(lines.saturating_sub(1)) {
            let galley = self.galley(&ctx, cache, line, opts);
            let top = origin.y + self.top(line);
            let line_height = self.line_height(&ctx, cache, line, opts);
            if line_height == 0.0 {
                // A line folded into the block above.
                continue;
            }
            if line == cursor_line {
                painter.rect_filled(Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), line_height)), 0.0, theme::editor_active_line(ui));
            }
            let bytes = index.line_bytes(line);
            // A closed fold's block: a selection that reaches into it covers the whole block,
            // painted over it below, not the characters of its stand-in text.
            let closed = self.visual.then(|| self.scan.fold_of(line)).flatten().filter(|fold| self.open_fold != Some(*fold));
            let block_selected = closed.is_some_and(|fold| {
                let lines = &self.scan.folds[fold].lines;
                let range = index.line_bytes(lines.start).start..index.line_bytes(lines.end - 1).end;
                !selected.is_empty() && selected.start <= range.end && selected.end >= range.start
            });
            let to_chars = |byte: usize| self.char_in_line(text, index, line, byte);
            let mut spans =
                if closed.is_some() { Vec::new() } else { vec![(selected.clone(), None), (self.preedit.clone().unwrap_or(0..0), Some(()))] };
            if closed.is_none() {
                spans.extend(self.extras.iter().map(|range| (range.clone(), None)));
            }
            for (span, underline) in spans {
                if span.is_empty() || span.end < bytes.start || span.start > bytes.end {
                    continue;
                }
                let (from, to) = (to_chars(span.start), to_chars(span.end));
                let past_end = span.end > bytes.end;
                let mut row_start = 0;
                for row in &galley.rows {
                    let row_end = row_start + usize::from(row.char_count_excluding_newline());
                    if to >= row_start && from <= row_end && (from < to || past_end) {
                        let left = galley.pos_from_cursor(CCursor::new(from.max(row_start))).left();
                        let right = if past_end && row_end <= to {
                            row.rect().right() + char_width / 2.0
                        } else {
                            galley.pos_from_cursor(CCursor::new(to.min(row_end))).left()
                        };
                        let y = top + row.pos.y;
                        let area = Rect::from_min_max(pos2(origin.x + left, y), pos2(origin.x + right, y + row.size.y));
                        if underline.is_some() {
                            painter.line_segment([area.left_bottom(), area.right_bottom()], egui::Stroke::new(1.0, opts.palette.text));
                        } else {
                            // A pale, syntax-safe plate plus a distinct range
                            // marker. Paint before the original syntax glyphs.
                            painter.rect(area, 0.0, selection_fill, selection_marker, egui::StrokeKind::Inside);
                        }
                    }
                    row_start = row_end + 1;
                }
            }
            let block = self.galleys[line].as_ref().and_then(|slot| slot.block.clone());
            // The folded preamble is a disclosure button of its own: Tab reaches it, Enter, Space,
            // a click or a screen reader's press opens the preamble (the caret moves into it).
            let mut bar = (false, false);
            if let Some(Block::Bar { label }) = &block
                && opts.interactive
            {
                let area = self.bar_rect(ui, pos2(origin.x, top), label);
                let button = ui.interact(area, id.with("preamble-disclosure"), Sense::click());
                let name = label.text().to_owned();
                button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                ui.ctx().accesskit_node_builder(button.id, |node| node.set_expanded(false));
                if button.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if button.clicked() {
                    let start = index.line_bytes(line).start;
                    (self.cursor, self.anchor) = (start, start);
                    if opts.wysiwyg
                        && let Some(fold) = self.scan.fold_of(line)
                    {
                        self.open_fold = Some(fold);
                        self.fold_refresh = true;
                    }
                    self.desired_x = None;
                    moved = true;
                    ctx.memory_mut(|memory| memory.request_focus(id));
                    ctx.request_repaint();
                }
                bar = (button.hovered(), button.has_focus());
            }
            let mut block_at = pos2(origin.x, top);
            let mut edit_targets = Vec::new();
            if self.wysiwyg && closed.is_some() {
                if matches!(&block, Some(Block::Table { .. })) {
                    if let Some(extent) = self.scan.table_actions.get(&line) {
                        edit_targets.push(VisualEditTarget::Table(extent.clone()));
                    }
                } else {
                    if let Some(scope) = self.scan.caption_actions.get(&line) {
                        edit_targets.push(VisualEditTarget::Caption(scope.clone()));
                    }
                    if let Some(scope) = self.scan.asset_actions.get(&line) {
                        edit_targets.push(VisualEditTarget::Asset(scope.clone()));
                    }
                    if let Some(scope) = self.scan.formula_actions.get(&line) {
                        edit_targets.push(VisualEditTarget::Formula(scope.clone()));
                    }
                }
            }
            block_at.y += STRUCTURED_ACTION_HEIGHT * edit_targets.len() as f32;
            for (row, target) in edit_targets.into_iter().enumerate() {
                // Each independent named action has a source-bound identity
                // and stacked slot, even when its figure has no preview.
                let slot = self.structured_action_slot(origin, line, table_width, row);
                let (kind, extent) = target.identity_extent();
                if let Some(identity) = self.structured_action_identity.as_ref()
                    && visible.top() <= slot.top()
                    && slot.bottom() <= visible.bottom()
                    && let Some(button) = crate::components::contextual_button_at(
                        ui,
                        id.with((
                            "visual-structured",
                            kind,
                            path,
                            self.epoch,
                            self.structured_action_generation,
                            identity.revision,
                            &identity.digest,
                            extent.start,
                            extent.end,
                        )),
                        target.label(),
                        slot.intersect(visible),
                    )
                    && button.clicked()
                    && self.structured_action_generation == initial_structured_generation
                    && !changed
                    && !moved
                    && self.preedit.is_none()
                {
                    if structured_request.is_some() {
                        multiple_structured_requests = true;
                        structured_request = None;
                    } else if !multiple_structured_requests {
                        structured_request = Some(VisualEditRequest {
                            target,
                            revision: identity.revision,
                            activation: identity.activation.clone(),
                            source_digest: identity.digest.clone(),
                        });
                    }
                }
            }
            match block {
                Some(block) => self.paint_block(ui, &painter, &block, block_at, opts, bar),
                None => {
                    painter.galley(block_at, galley, opts.palette.text);
                }
            }
            if block_selected {
                let area = Rect::from_min_size(pos2(origin.x, top), vec2(self.wrap_width.unwrap_or(rect.width()), line_height));
                // This shape is painted after the block's actual contents.
                // An outline, not an opaque veil, preserves its text/images.
                painter.rect_stroke(area, theme::radius::SM, selection_marker, egui::StrokeKind::Inside);
            }
            let number_color = if line == cursor_line { opts.palette.text } else { opts.palette.gutter };
            painter.text(pos2(origin.x - 12.0, top), Align2::RIGHT_TOP, (line + 1).to_string(), opts.font.clone(), number_color);
        }
        let gutter_x = origin.x - 6.0;
        painter
            .line_segment([pos2(gutter_x, visible.top()), pos2(gutter_x, visible.bottom())], egui::Stroke::new(1.0, theme::editor_gutter_line(ui)));

        let caret = self.caret(&ctx, text, cache, index, self.cursor, opts).translate(origin.to_vec2());
        if focused {
            let stroke = ui.visuals().text_cursor.stroke;
            painter.line_segment([caret.center_top(), caret.center_bottom()], stroke);
            let extras: Vec<usize> = self.extras.iter().map(|range| range.end).collect();
            for end in extras {
                let extra = self.caret(&ctx, text, cache, index, end, opts).translate(origin.to_vec2());
                painter.line_segment([extra.center_top(), extra.center_bottom()], stroke);
            }
            if moved {
                ui.scroll_to_rect(caret.expand2(vec2(PAD, self.row_height)), None);
            }
            let committed = CommittedText::new(text, self.cursor, self.anchor);
            let committed = match self.preedit.clone() {
                Some(range) => committed.with_preedit(range),
                None => committed,
            };
            let observation =
                ImeObservation::new(frame_nr, ctx.cumulative_pass_nr_for(viewport), target).purpose(IMEPurpose::Normal).committed(Some(committed));
            if let Some(update) = ime.observe(viewport, Some(observation)) {
                let to_global = ctx.layer_transform_to_global(ui.layer_id()).unwrap_or_default();
                ctx.output_mut(|output| {
                    output.ime = Some(IMEOutput {
                        owner: update.owner,
                        context_generation: update.context_generation,
                        purpose: update.purpose,
                        rect: to_global * rect,
                        cursor_rect: to_global * caret,
                        should_interrupt_composition: false,
                        reset_request: None,
                        change_cause: update.change_cause,
                        surrounding_text: update.surrounding_text,
                    });
                });
            }
        } else {
            ime.observe(viewport, None);
        }
        self.ime = Some(ime);
        let mut lines: Vec<usize> = (first..=last.min(lines.saturating_sub(1))).collect();
        for byte in [self.cursor, self.anchor] {
            let line = index.line_of_byte(byte);
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        lines.sort_unstable();
        self.update_accesskit(&ctx, id, text, cache, index, &lines, origin, opts);
        if std::mem::take(&mut self.fold_refresh) {
            self.galleys.iter_mut().for_each(|slot| *slot = None);
            self.tops.clear();
        }

        let (cursor, anchor) = (index.byte_to_char(self.cursor), index.byte_to_char(self.anchor));
        state.cursor.set_char_range(Some(CCursorRange { primary: CCursor::new(cursor), secondary: CCursor::new(anchor), h_pos: None }));
        state.store(&ctx, id);
        let mut response = response;
        if changed {
            response.mark_changed();
        }
        self.wanted.clear();
        if self.visual {
            // Include cached folds too: layout only runs when a galley is invalidated.
            for (index, fold) in self.scan.folds.iter().enumerate() {
                if self.open_fold == Some(index) || fold.lines.start > last || fold.lines.end <= first {
                    continue;
                }
                if let Some(asset) = self.fold_asset(fold, opts) {
                    self.wanted.push(asset);
                }
            }
        }
        Output {
            response,
            changed,
            cursor: focused.then_some((cursor, anchor)),
            caret: Some(caret),
            wanted: std::mem::take(&mut self.wanted),
            exact_context: self.exact_context(opts),
            hover,
            structured_request,
        }
    }

    /// The column of `byte` in its line's galley: (line, row, column within the row).
    #[allow(clippy::too_many_arguments)]
    /// Paints a fold's picture or table with its top-left at `at`, centred in the text width.
    /// Where the folded preamble's bar is drawn for a line whose top-left is `at`.
    fn bar_rect(&self, ui: &Ui, at: egui::Pos2, label: &Galley) -> Rect {
        let width = self.wrap_width.unwrap_or(ui.available_width());
        Rect::from_min_size(pos2(at.x, at.y + BLOCK_PAD / 2.0), vec2(width, label.rect.height().max(self.row_height) + 2.0 * BLOCK_PAD))
    }

    /// `bar`: whether the preamble bar is under the pointer and has keyboard focus.
    fn paint_block(&self, ui: &Ui, painter: &egui::Painter, block: &Block, at: egui::Pos2, opts: &Options, bar: (bool, bool)) {
        let width = self.wrap_width.unwrap_or(ui.available_width());
        match block {
            Block::Bar { label } => {
                let tokens = theme::tokens_ctx(ui.ctx());
                let rect = self.bar_rect(ui, at, label);
                let (hovered, focused) = bar;
                // A quiet disclosure row: a hairline box, the label, a chevron; the item hover
                // under the pointer, the focus ring with keyboard focus.
                let fill = if hovered { tokens.hover } else { tokens.hover.gamma_multiply(0.5) };
                let edge = if focused { egui::Stroke::new(2.0, tokens.focus_ring) } else { egui::Stroke::new(1.0, tokens.separator) };
                painter.rect(rect, theme::radius::MD, fill, edge, egui::StrokeKind::Inside);
                painter.galley(pos2(rect.left() + 2.0 * BLOCK_PAD, rect.center().y - label.rect.height() / 2.0), label.clone(), opts.palette.text);
                let chevron = Rect::from_center_size(pos2(rect.right() - 2.0 * BLOCK_PAD - 7.0, rect.center().y), vec2(14.0, 14.0));
                crate::widgets::paint_symbol(ui, crate::icons::CHEVRON_DOWN, chevron, tokens.text_secondary);
            }
            Block::Picture { texture, size, formula } => {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                if *formula {
                    let left = at.x + ((width - size.x) / 2.0).max(BLOCK_PAD);
                    let rect = Rect::from_min_size(pos2(left, at.y + BLOCK_PAD), *size);
                    painter.image(*texture, rect, uv, opts.palette.text);
                } else {
                    let rect = Rect::from_min_size(pos2(at.x, at.y + BLOCK_PAD), *size);
                    painter.image(*texture, rect, uv, egui::Color32::WHITE);
                    let tokens = theme::tokens_ctx(ui.ctx());
                    painter.rect_stroke(rect, theme::radius::SM, egui::Stroke::new(1.0, tokens.separator), egui::StrokeKind::Outside);
                }
            }
            Block::Table { cells, widths, heights } => {
                let total = widths.iter().sum::<f32>();
                // At the text's left edge, as prose: only display math is centred.
                let left = at.x;
                let top = at.y + BLOCK_PAD;
                let rule = egui::Stroke::new(1.0, opts.palette.gutter.gamma_multiply(0.6));
                let outer = Rect::from_min_size(pos2(left, top), vec2(total, heights.iter().sum()));
                painter.rect_stroke(outer, theme::radius::SM, rule, egui::StrokeKind::Inside);
                let mut y = top;
                for (row, height) in cells.iter().zip(heights) {
                    let mut x = left;
                    let mut column = 0;
                    for (cell, span) in row {
                        painter.galley(pos2(x + BLOCK_PAD, y + BLOCK_PAD), cell.clone(), opts.palette.text);
                        let end = (column + span).min(widths.len());
                        x += widths[column.min(widths.len())..end].iter().sum::<f32>();
                        column = end;
                        // No rule inside a cell that spans columns.
                        if x < outer.right() - 1.0 {
                            painter.vline(x, y..=y + height, rule);
                        }
                    }
                    y += height;
                    if y < outer.bottom() - 1.0 {
                        painter.hline(left..=left + total, y, rule);
                    }
                }
            }
        }
    }

    fn layout_of(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        cache: &highlight::Cache,
        index: &TextIndex,
        byte: usize,
        opts: &Options,
    ) -> (usize, usize, usize) {
        let line = index.line_of_byte(byte);
        let galley = self.galley(ctx, cache, line, opts);
        let layout = galley.layout_from_cursor(CCursor::new(self.char_in_line(text, index, line, byte)));
        (line, layout.row, layout.column.into())
    }

    /// Where `byte` is for a screen reader: a text run and a char index in it.
    #[allow(clippy::too_many_arguments)]
    fn text_position(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        text: &str,
        cache: &highlight::Cache,
        index: &TextIndex,
        byte: usize,
        opts: &Options,
    ) -> accesskit::TextPosition {
        let (line, row, column) = self.layout_of(ctx, text, cache, index, byte, opts);
        let galley = self.galley(ctx, cache, line, opts);
        let newline = line + 1 < index.line_count() && row + 1 == galley.rows.len();
        let runs = row_runs(&galley.rows[row], newline);
        let run = runs.iter().position(|run| column <= run.end).unwrap_or(runs.len() - 1);
        accesskit::TextPosition { node: run_id(id, line, row, run).accesskit_id(), character_index: column - runs[run].start }
    }

    /// The byte a screen reader's text position points at, if it names a run we gave it.
    #[allow(clippy::too_many_arguments)]
    fn byte_at(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        cache: &highlight::Cache,
        index: &TextIndex,
        position: &accesskit::TextPosition,
        opts: &Options,
    ) -> Option<usize> {
        let (line, row, run_start) = *self.runs.get(&position.node)?;
        if line >= index.line_count() {
            return None;
        }
        let galley = self.galley(ctx, cache, line, opts);
        let row_start: usize = galley.rows.get(..row)?.iter().map(|row| row.glyphs.len()).sum();
        let shown = galley.rows.iter().map(|row| row.glyphs.len()).sum::<usize>();
        let column = (row_start + run_start + position.character_index).min(shown);
        Some(self.byte_in_line(text, index, line, column))
    }

    /// Gives screen readers the text runs of `lines` (in order) and the selection, as egui's
    /// text widgets do for a whole galley. Only the lines asked for get nodes.
    #[allow(clippy::too_many_arguments)]
    fn update_accesskit(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        text: &str,
        cache: &highlight::Cache,
        index: &TextIndex,
        lines: &[usize],
        origin: egui::Pos2,
        opts: &Options,
    ) {
        let selection = ctx.accesskit_node_builder(id, |_| ()).is_some().then(|| {
            (self.text_position(ctx, id, text, cache, index, self.anchor, opts), self.text_position(ctx, id, text, cache, index, self.cursor, opts))
        });
        let Some((anchor, focus)) = selection else {
            self.runs.clear();
            return;
        };
        ctx.accesskit_node_builder(id, |node| {
            node.set_role(accesskit::Role::MultilineTextInput);
            if opts.interactive {
                node.add_action(accesskit::Action::SetValue);
                node.add_action(accesskit::Action::ReplaceSelectedText);
                node.add_action(accesskit::Action::SetTextSelection);
            } else {
                node.set_read_only();
            }
            node.set_value(text);
            node.set_text_selection(accesskit::TextSelection { anchor, focus });
        });
        self.runs.clear();
        for &line in lines {
            let galley = self.galley(ctx, cache, line, opts);
            let top = origin + vec2(0.0, self.top(line));
            let last_row = galley.rows.len() - 1;
            for (row_index, row) in galley.rows.iter().enumerate() {
                // A wrapped row starts at a word boundary; a line's first row gets one from
                // AccessKit itself.
                let mut after_word = row_index > 0;
                let mut word_starts = Vec::new();
                for (at, glyph) in row.glyphs.iter().enumerate() {
                    let word = is_word(glyph.chr);
                    if word && after_word {
                        word_starts.push(at);
                    }
                    after_word = !word;
                }
                let newline = row_index == last_row && line + 1 < index.line_count();
                let runs = row_runs(row, newline);
                let row_rect = row.rect_without_leading_space();
                for (run_index, run) in runs.iter().enumerate() {
                    let glyphs = &row.glyphs[run.start..run.end.min(row.glyphs.len())];
                    let rtl = glyphs.first().is_some_and(|glyph| glyph.is_rtl());
                    let (x0, x1) = if glyphs.is_empty() {
                        (row_rect.min.x - row.pos.x, row_rect.max.x - row.pos.x)
                    } else {
                        glyphs.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(x0, x1), glyph| (x0.min(glyph.pos.x), x1.max(glyph.max_x())))
                    };
                    let mut value = String::with_capacity(run.len());
                    let (mut lengths, mut positions, mut widths) = (Vec::new(), Vec::new(), Vec::new());
                    for glyph in glyphs {
                        lengths.push(glyph.chr.len_utf8() as u8);
                        value.push(glyph.chr);
                        positions.push(if rtl { x1 - glyph.max_x() } else { glyph.pos.x - x0 });
                        widths.push(glyph.advance_width);
                    }
                    if glyphs.len() < run.len() {
                        value.push('\n');
                        lengths.push(1);
                        positions.push(x1 - x0);
                        widths.push(0.0);
                    }
                    let node_id = run_id(id, line, row_index, run_index);
                    self.runs.insert(node_id.accesskit_id(), (line, row_index, run.start));
                    ctx.register_accesskit_parent(node_id, id);
                    let bounds =
                        Rect::from_min_max(pos2(row.pos.x + x0, row_rect.min.y), pos2(row.pos.x + x1, row_rect.max.y)).translate(top.to_vec2());
                    ctx.accesskit_node_builder(node_id, |node| {
                        node.set_role(accesskit::Role::TextRun);
                        node.set_text_direction(if rtl { accesskit::TextDirection::RightToLeft } else { accesskit::TextDirection::LeftToRight });
                        if run_index > 0 {
                            node.set_previous_on_line(run_id(id, line, row_index, run_index - 1).accesskit_id());
                        }
                        if run_index + 1 < runs.len() {
                            node.set_next_on_line(run_id(id, line, row_index, run_index + 1).accesskit_id());
                        }
                        node.set_bounds(accesskit::Rect {
                            x0: bounds.min.x.into(),
                            y0: bounds.min.y.into(),
                            x1: bounds.max.x.into(),
                            y1: bounds.max.y.into(),
                        });
                        node.set_value(value);
                        node.set_character_lengths(lengths);
                        node.set_character_positions(positions);
                        node.set_character_widths(widths);
                        node.set_word_starts(
                            word_starts.iter().filter(|start| run.contains(start)).map(|start| (start - run.start) as u8).collect::<Vec<u8>>(),
                        );
                    });
                }
            }
        }
    }

    /// Deletes `before` and `after` around the caret or pre-edit, as the IME asked.
    fn delete_around(&mut self, text: &mut String, before: Range<usize>, after: Range<usize>) {
        let shift = before.len();
        let (cursor, anchor) = (self.cursor, self.anchor);
        self.replace(text, after, "", true, false);
        self.replace(text, before, "", true, false);
        (self.cursor, self.anchor) = (cursor - shift, anchor - shift);
        if let Some(preedit) = &mut self.preedit {
            *preedit = preedit.start - shift..preedit.end - shift;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One editor in a headless context, shown at 600 × 400.
    struct Rig {
        ctx: egui::Context,
        editor: LineEditor,
        cache: highlight::Cache,
        index: TextIndex,
        text: String,
        path: PathBuf,
        id: Id,
        copied: Vec<String>,
        spelling: Vec<(usize, usize)>,
        visual: bool,
        vim: bool,
        ime: Option<IMEOutput>,
        accesskit: Option<accesskit::TreeUpdate>,
        wanted: Vec<crate::visual_assets::Asset>,
        hover: Option<(usize, egui::Pos2)>,
        shapes: Vec<egui::epaint::ClippedShape>,
    }

    impl Rig {
        fn new(text: &str) -> Self {
            let ctx = crate::fonts::test_context();
            let mut rig = Self {
                ctx,
                editor: LineEditor::default(),
                cache: highlight::Cache::default(),
                index: TextIndex::default(),
                text: text.to_owned(),
                path: PathBuf::from("main.tex"),
                id: Id::unique("line-editor-test"),
                spelling: Vec::new(),
                visual: false,
                vim: false,
                copied: Vec::new(),
                ime: None,
                accesskit: None,
                wanted: Vec::new(),
                hover: None,
                shapes: Vec::new(),
            };
            rig.frame(vec![]);
            rig.ctx.memory_mut(|memory| memory.request_focus(rig.id));
            rig.frame(vec![]);
            rig
        }

        fn frame(&mut self, events: Vec<Event>) -> bool {
            let palette = highlight::Palette::from_visuals(&self.ctx.global_style().visuals);
            let font = FontId::monospace(13.0);
            let spelling = self.spelling.clone();
            let options = Options {
                font: &font,
                palette: &palette,
                typst: false,
                wrap: false,
                interactive: true,
                escape: false,
                spelling: &spelling,
                spelling_color: egui::Color32::RED,
                visual: self.visual,
                wysiwyg: false,
                structured_revision: None,
                structured_activation: None,
                exact_graphics: None,
                selected_asset: None,
                pictures: None,
                math_note: None,
                math_held: false,
                assets_held: false,
                vim: self.vim,
            };
            let mut changed = false;
            let mut wanted = Vec::new();
            let mut hover = None;
            let input = egui::RawInput { events, screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))), ..Default::default() };
            let (editor, cache, index, text, path, id) = (&mut self.editor, &mut self.cache, &mut self.index, &mut self.text, &self.path, self.id);
            let mut output = self.ctx.run_ui(input, |ui| {
                egui::ScrollArea::both().show(ui, |ui| {
                    let result = editor.show(ui, id, path, text, cache, index, &options);
                    changed = result.changed;
                    wanted = result.wanted;
                    hover = result.hover;
                });
            });
            output.textures_delta.clear();
            for command in &output.platform_output.commands {
                if let egui::OutputCommand::CopyText(copied) = command {
                    self.copied.push(copied.clone());
                }
            }
            self.wanted = wanted;
            self.hover = hover;
            self.ime = output.platform_output.ime.clone();
            self.accesskit = output.platform_output.accesskit_update.take();
            self.shapes = output.shapes;
            changed
        }

        /// The stored cursor and anchor, as char offsets.
        fn cursor(&self) -> (usize, usize) {
            let range = TextEditState::load(&self.ctx, self.id).and_then(|state| state.cursor.char_range()).unwrap();
            (range.primary.index.into(), range.secondary.index.into())
        }

        fn place(&mut self, chars: usize) {
            let mut state = TextEditState::load(&self.ctx, self.id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(chars))));
            state.store(&self.ctx, self.id);
        }

        fn key(&mut self, key: Key, modifiers: egui::Modifiers) -> bool {
            self.frame(vec![
                Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers },
                Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers },
            ])
        }
    }

    const NONE: egui::Modifiers = egui::Modifiers::NONE;
    const COMMAND: egui::Modifiers =
        egui::Modifiers { ctrl: !cfg!(target_os = "macos"), mac_cmd: cfg!(target_os = "macos"), command: true, alt: false, shift: false };
    const WORD: egui::Modifiers = egui::Modifiers {
        ctrl: !cfg!(target_os = "macos"),
        alt: cfg!(target_os = "macos"),
        command: !cfg!(target_os = "macos"),
        mac_cmd: false,
        shift: false,
    };

    #[test]
    fn vux1_actual_selected_source_and_folded_visual_paint_keep_glyphs_and_marker() {
        fn text_shapes<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::epaint::TextShape>) {
            match shape {
                egui::Shape::Text(text) => out.push(text),
                egui::Shape::Vec(items) => {
                    for item in items {
                        text_shapes(item, out);
                    }
                }
                _ => (),
            }
        }
        let source = r"\documentclass{article}
\begin{document}
Body \textbf{bold} $x^2$ % comment
\end{document}";
        for egui_theme in [egui::Theme::Light, egui::Theme::Dark] {
            let mut rig = Rig::new(source);
            crate::icons::install();
            rig.ctx.set_theme(egui_theme);
            theme::install(&rig.ctx);
            rig.frame(vec![]);
            assert!(!rig.key(Key::A, COMMAND), "selection is not a source edit");
            let (cursor, anchor) = rig.cursor();
            assert_eq!((cursor, anchor), (source.chars().count(), 0));
            assert_eq!(rig.text, source);
            let style = rig.ctx.style_of(egui_theme);
            let palette = highlight::Palette::from_visuals(&style.visuals);
            let fill = style.visuals.selection.bg_fill;
            let marker = style.visuals.selection.stroke.color;
            assert!(
                theme::painted_rects(&rig.shapes).iter().any(|paint| {
                    paint.fill == fill
                        && paint.stroke.color == marker
                        && (paint.stroke.width - 1.0).abs() < 0.01
                        && paint.rect.width() > 20.0
                        && paint.rect.height() > 0.0
                }),
                "actual selected source rectangle with independent marker"
            );
            let mut painted_text = Vec::new();
            for shape in &rig.shapes {
                text_shapes(&shape.shape, &mut painted_text);
            }
            for color in [palette.text, palette.command, palette.environment, palette.comment, palette.math, palette.punctuation] {
                assert!(
                    painted_text.iter().any(|shape| {
                        shape.override_text_color.is_none()
                            && shape.galley.rows.iter().any(|row| row.visuals.mesh.vertices.iter().any(|vertex| vertex.color == color))
                    }),
                    "selected Code retains actual syntax glyph color {color:?}"
                );
            }

            // A real closed preamble block is selected when the caret stays
            // in the body. Its selection outline must not cover its contents.
            rig.visual = true;
            rig.place(source.find("Body").unwrap());
            rig.frame(vec![]);
            assert!(rig.editor.galleys[0].as_ref().is_some_and(|slot| slot.galley.text() == "Show document preamble"));
            assert!(!rig.key(Key::A, COMMAND));
            assert_eq!(rig.text, source);
            assert!(rig.editor.galleys[0].as_ref().is_some_and(|slot| slot.galley.text() == "Show document preamble"));
            assert!(
                theme::painted_rects(&rig.shapes).iter().any(|paint| {
                    paint.fill == egui::Color32::TRANSPARENT
                        && paint.stroke.color == marker
                        && (paint.stroke.width - 1.0).abs() < 0.01
                        && paint.rect.width() > 20.0
                }),
                "a selected folded block is outlined without a veil"
            );
            let mut painted_text = Vec::new();
            for shape in &rig.shapes {
                text_shapes(&shape.shape, &mut painted_text);
            }
            assert!(painted_text.iter().any(|shape| shape.galley.text() == "Show document preamble"));
        }
    }

    #[test]
    fn vim_normal_mode_moves_and_edits() {
        let mut rig = Rig::new("one\ntwo");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        assert_eq!(rig.editor.vim_mode(), Some("NORMAL"));
        rig.frame(vec![Event::Text("l".into())]);
        assert_eq!(rig.cursor().0, 1);
        rig.frame(vec![Event::Text("i".into())]);
        assert_eq!(rig.editor.vim_mode(), Some("INSERT"));
        rig.frame(vec![Event::Text("X".into())]);
        assert_eq!(rig.text, "oXne\ntwo");
        rig.key(Key::Escape, NONE);
        assert_eq!(rig.editor.vim_mode(), Some("NORMAL"));
        assert_eq!(rig.cursor().0, 1);
        rig.frame(vec![Event::Text("x".into())]);
        assert_eq!(rig.text, "one\ntwo");
        rig.frame(vec![Event::Text("d".into())]);
        rig.frame(vec![Event::Text("d".into())]);
        assert_eq!(rig.text, "two");
        rig.frame(vec![Event::Text("G".into())]);
        assert_eq!(rig.cursor().0, 3);
    }

    #[test]
    fn vim_visual_mode_deletes_yanks_and_cancels() {
        let mut rig = Rig::new("one two\nthree");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        rig.frame(vec![Event::Text("v".into())]);
        assert_eq!(rig.editor.vim_mode(), Some("VISUAL"));
        rig.frame(vec![Event::Text("l".into())]);
        rig.frame(vec![Event::Text("l".into())]);
        assert!(rig.frame(vec![Event::Text("d".into())]));
        assert_eq!(rig.text, " two\nthree");
        assert_eq!(rig.editor.vim_mode(), Some("NORMAL"));

        rig.frame(vec![Event::Text("V".into())]);
        assert_eq!(rig.editor.vim_mode(), Some("VISUAL LINE"));
        assert!(rig.frame(vec![Event::Text("d".into())]));
        assert_eq!(rig.text, "three");

        rig.place(0);
        rig.frame(vec![Event::Text("v".into())]);
        rig.frame(vec![Event::Text("l".into())]);
        rig.frame(vec![Event::Text("y".into())]);
        assert_eq!(rig.copied.last().map(String::as_str), Some("th"));
        assert_eq!(rig.text, "three");
        assert_eq!(rig.editor.vim_mode(), Some("NORMAL"));

        rig.frame(vec![Event::Text("v".into())]);
        rig.key(Key::Escape, NONE);
        assert_eq!(rig.editor.vim_mode(), Some("NORMAL"));
        assert_eq!(rig.text, "three");
    }

    #[test]
    fn double_click_selects_the_word_under_the_pointer() {
        assert_eq!(LineEditor::click_word("one two", 4), 4..7);
        assert_eq!(LineEditor::click_word("one two", 5), 4..7);
        assert_eq!(LineEditor::click_word("two", 0), 0..3);
    }

    #[test]
    fn vim_dollar_puts_the_cursor_on_the_last_character() {
        let mut rig = Rig::new("one\ntwo\n");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        rig.frame(vec![Event::Text("$".into())]);
        assert_eq!(rig.cursor().0, 2);
    }

    #[test]
    fn column_selections_span_lines_at_the_same_columns() {
        let text = "abcde\nxy\n12345\n";
        // Anchor line 0 column 1, current line 2 column 3.
        let ranges = LineEditor::column_ranges(text, 1, 12);
        let slices: Vec<&str> = ranges.iter().map(|range| &text[range.clone()]).collect();
        assert_eq!(slices, ["bc", "y", "23"]);
        let single = LineEditor::column_ranges(text, 2, 2);
        assert_eq!(single.len(), 1);
        assert!(single[0].is_empty());
    }

    #[test]
    fn hover_reports_the_source_offset_in_visual_mode() {
        let mut rig = Rig::new("alpha beta\ngamma");
        rig.visual = true;
        rig.frame(vec![]);
        let mut found = None;
        'outer: for y in [2.0, 6.0, 10.0, 14.0, 18.0, 22.0] {
            for x in [44.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0] {
                rig.frame(vec![Event::PointerMoved(pos2(x, y))]);
                if let Some((offset, _)) = rig.hover {
                    found = Some(offset);
                    break 'outer;
                }
            }
        }
        let offset = found.expect("the pointer should hover a character");
        assert!(offset <= rig.text.chars().count(), "{offset}");
    }

    #[test]
    fn vim_backward_and_regex_search() {
        let text = "item 12\nitem 345\nitem 12";
        let mut rig = Rig::new(text);
        rig.vim = true;
        rig.place(text.chars().count());
        rig.frame(vec![]);
        rig.frame(vec![Event::Text("?".into())]);
        assert_eq!(rig.editor.vim_prompt().as_deref(), Some("?"));
        for ch in "item 12".chars() {
            rig.frame(vec![Event::Text(ch.to_string())]);
        }
        assert_eq!(rig.editor.vim_prompt().as_deref(), Some("?item 12"));
        rig.key(Key::Enter, NONE);
        assert_eq!(rig.cursor().0, 17);
        rig.frame(vec![Event::Text("n".into())]);
        assert_eq!(rig.cursor().0, 0);
        rig.frame(vec![Event::Text("N".into())]);
        assert_eq!(rig.cursor().0, 17);

        let mut rig = Rig::new("a1 b22\na1 b22");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        for ch in "/a\\d+".chars() {
            rig.frame(vec![Event::Text(ch.to_string())]);
        }
        rig.key(Key::Enter, NONE);
        assert_eq!(rig.cursor().0, 7);
        rig.frame(vec![Event::Text("n".into())]);
        assert_eq!(rig.cursor().0, 0);
        rig.frame(vec![Event::Text("N".into())]);
        assert_eq!(rig.cursor().0, 7);
    }

    #[test]
    fn vim_registers_and_macros() {
        let mut rig = Rig::new("one two\n");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        for ch in "\"ax".chars() {
            rig.frame(vec![Event::Text(ch.to_string())]);
        }
        assert_eq!(rig.text, "ne two\n");
        rig.frame(vec![Event::Text("p".into())]);
        assert_eq!(rig.text, "noe two\n");

        let mut rig = Rig::new("abc\ndef\n");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        for ch in "qajxq".chars() {
            rig.frame(vec![Event::Text(ch.to_string())]);
        }
        assert_eq!(rig.text, "abc\nef\n");
        rig.place(0);
        for ch in "@a".chars() {
            rig.frame(vec![Event::Text(ch.to_string())]);
        }
        assert_eq!(rig.text, "abc\nf\n");

        let mut rig = Rig::new("ab\n");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        for ch in "qa".chars() {
            rig.frame(vec![Event::Text(ch.to_string())]);
        }
        rig.frame(vec![Event::Text("i".into())]);
        rig.frame(vec![Event::Text("X".into())]);
        rig.key(Key::Escape, NONE);
        rig.frame(vec![Event::Text("q".into())]);
        assert_eq!(rig.text, "Xab\n");
        for ch in "@a".chars() {
            rig.frame(vec![Event::Text(ch.to_string())]);
        }
        assert_eq!(rig.text, "XXab\n");
    }

    #[test]
    fn vim_counts_and_search() {
        let mut rig = Rig::new("one two three\nfour five six\nseven five nine\nlast");
        rig.vim = true;
        rig.place(0);
        rig.frame(vec![]);
        for key in ["3", "j"] {
            rig.frame(vec![Event::Text(key.into())]);
        }
        assert_eq!(rig.cursor().0, 44);
        rig.place(0);
        for key in ["5", "x"] {
            rig.frame(vec![Event::Text(key.into())]);
        }
        assert_eq!(rig.text, "wo three\nfour five six\nseven five nine\nlast");
        rig.place(0);
        rig.frame(vec![Event::Text("/".into())]);
        assert_eq!(rig.editor.vim_prompt().as_deref(), Some("/"));
        for word in ["f", "i", "v", "e"] {
            rig.frame(vec![Event::Text(word.into())]);
        }
        assert_eq!(rig.editor.vim_prompt().as_deref(), Some("/five"));
        rig.key(Key::Enter, NONE);
        assert_eq!(rig.editor.vim_prompt().as_deref(), Some("NORMAL"));
        assert_eq!(rig.cursor().0, 14);
        rig.frame(vec![Event::Text("n".into())]);
        assert_eq!(rig.cursor().0, 29);
        rig.frame(vec![Event::Text("N".into())]);
        assert_eq!(rig.cursor().0, 14);
        rig.place(0);
        for key in ["3", "d", "d"] {
            rig.frame(vec![Event::Text(key.into())]);
        }
        assert_eq!(rig.text, "last");
    }

    #[test]
    fn ctrl_d_adds_occurrences_and_typing_replaces_them_as_one_undo() {
        let mut rig = Rig::new("one two one two");
        rig.place(0);
        rig.key(Key::D, COMMAND);
        let (primary, secondary) = rig.cursor();
        assert_eq!(&rig.text[primary.min(secondary)..primary.max(secondary)], "one");
        rig.key(Key::D, COMMAND);
        assert!(rig.frame(vec![Event::Text("X".into())]));
        assert_eq!(rig.text, "X two X two");
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "one two one two");
    }

    #[test]
    fn typing_inserts_at_the_cursor_and_undo_takes_back_the_word() {
        let mut rig = Rig::new("ab\ncd");
        rig.place(1);
        assert!(rig.frame(vec![Event::Text("x".into())]));
        assert!(rig.frame(vec![Event::Text("y".into())]));
        assert_eq!(rig.text, "axyb\ncd");
        assert_eq!(rig.cursor(), (3, 3));
        rig.key(Key::Enter, NONE);
        assert_eq!(rig.text, "axy\nb\ncd");
        // Enter starts a new undo step; the two typed letters are one.
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "axyb\ncd");
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "ab\ncd");
        assert_eq!(rig.cursor(), (1, 1));
        rig.key(Key::Y, COMMAND);
        assert_eq!(rig.text, "axyb\ncd");
    }

    #[test]
    fn keys_move_select_and_delete() {
        let mut rig = Rig::new("one two\nthree");
        rig.place(4);
        rig.key(Key::ArrowDown, NONE);
        assert_eq!(rig.cursor().0, 12, "down keeps the column");
        rig.key(Key::ArrowUp, NONE);
        assert_eq!(rig.cursor().0, 4);
        rig.key(Key::End, NONE);
        assert_eq!(rig.cursor().0, 7);
        rig.key(Key::Backspace, WORD);
        assert_eq!(rig.text, "one \nthree");
        rig.key(Key::Home, NONE);
        rig.key(Key::ArrowRight, egui::Modifiers::SHIFT);
        rig.key(Key::ArrowRight, egui::Modifiers::SHIFT);
        assert_eq!(rig.cursor(), (2, 0));
        rig.frame(vec![Event::Text("ạ".into())]);
        assert_eq!(rig.text, "ạe \nthree");
        rig.key(Key::Delete, NONE);
        assert_eq!(rig.text, "ạ \nthree");
        rig.key(Key::A, COMMAND);
        rig.key(Key::Backspace, NONE);
        assert_eq!(rig.text, "");
    }

    #[test]
    fn copy_cut_and_paste() {
        let mut rig = Rig::new("hello world");
        rig.key(Key::ArrowRight, WORD.plus(egui::Modifiers::SHIFT));
        assert_eq!(rig.cursor(), (5, 0));
        rig.frame(vec![Event::Copy]);
        rig.frame(vec![Event::Cut]);
        assert_eq!(rig.copied, ["hello", "hello"]);
        assert_eq!(rig.text, " world");
        rig.key(Key::End, NONE);
        rig.frame(vec![Event::Paste("\r\nx".into())]);
        assert_eq!(rig.text, " world\nx");
    }

    #[test]
    fn a_vietnamese_composition_commits_once_and_reports_surrounding_text() {
        let mut rig = Rig::new("Xin ");
        rig.place(4);
        let preedit = |text: &str| Event::Ime(ImeEvent::Preedit { text: text.into(), active_range_chars: None });
        for step in ["c", "ch", "cha", "chà"] {
            assert!(rig.frame(vec![preedit(step)]));
            assert_eq!(rig.text, format!("Xin {step}"));
        }
        // The pre-edit is not committed text: the platform sees only what is typed for good.
        let ime = rig.ime.clone().expect("the focused editor reports to the IME");
        assert_eq!(ime.surrounding_text.available().unwrap().text, "Xin ");
        rig.frame(vec![Event::Ime(ImeEvent::Commit("chào".into()))]);
        assert_eq!(rig.text, "Xin chào");
        assert_eq!(rig.cursor(), (8, 8));
        let ime = rig.ime.clone().unwrap();
        assert_eq!(ime.surrounding_text.available().unwrap().text, "Xin chào");
        assert_eq!(ime.change_cause, egui::output::ImeChangeCause::InputMethod);
        // Pre-edit steps leave no undo history; the commit is one step.
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "Xin ");
        // An empty pre-edit cancels a composition.
        rig.frame(vec![preedit("d")]);
        rig.frame(vec![preedit("")]);
        assert_eq!(rig.text, "Xin ");
    }

    #[test]
    fn each_file_keeps_its_own_undo_history() {
        let mut rig = Rig::new("main");
        let show = |rig: &mut Rig, path: &str, text: &str| {
            rig.path = PathBuf::from(path);
            text.clone_into(&mut rig.text);
            rig.place(text.chars().count());
            rig.frame(vec![]);
        };
        show(&mut rig, "main.tex", "main");
        rig.frame(vec![Event::Text("!".into())]);
        let main = rig.text.clone();
        show(&mut rig, "other.tex", "other");
        rig.frame(vec![Event::Text("?".into())]);
        let other = rig.text.clone();
        assert_eq!((main.as_str(), other.as_str()), ("main!", "other?"));
        // Back to the first file: its typing is undone, not the other file's.
        show(&mut rig, "main.tex", &main);
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "main");
        show(&mut rig, "other.tex", &other);
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "other");
        rig.key(Key::Y, COMMAND);
        assert_eq!(rig.text, "other?");
        // A change made while the file was away (a reload, a replace in all files) is one step.
        show(&mut rig, "main.tex", "MAIN");
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "main");
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "main", "nothing older than the first edit");
    }

    #[test]
    fn spelling_marks_lay_out_only_the_lines_they_touch() {
        let mut rig = Rig::new("one\ntwo\nthree");
        let galleys = |rig: &Rig| -> Vec<(Arc<Galley>, bool)> {
            rig.editor.galleys.iter().map(|slot| slot.as_ref().map(|slot| (slot.galley.clone(), slot.underlined)).unwrap()).collect()
        };
        let plain = galleys(&rig);
        rig.spelling = vec![(4, 7)];
        rig.frame(vec![]);
        let marked = galleys(&rig);
        assert!(Arc::ptr_eq(&plain[0].0, &marked[0].0) && Arc::ptr_eq(&plain[2].0, &marked[2].0), "unmarked lines keep their galleys");
        assert!(marked[1].1 && !marked[0].1 && !marked[2].1);
        let vertices = |galley: &Galley| galley.rows.iter().map(|row| row.visuals.mesh.vertices.len()).sum::<usize>();
        assert!(vertices(&marked[1].0) > vertices(&plain[1].0), "the underline is drawn");
        // The check result goes away: the line is laid out plain again.
        rig.spelling.clear();
        rig.frame(vec![]);
        let cleared = galleys(&rig);
        assert!(!cleared[1].1 && Arc::ptr_eq(&marked[0].0, &cleared[0].0));
        // Typing drops the marks in the same frame: they belong to the checked text.
        rig.spelling = vec![(4, 7)];
        rig.frame(vec![]);
        rig.place(0);
        rig.frame(vec![Event::Text("x".into())]);
        assert!(galleys(&rig).iter().all(|(_, underlined)| !underlined));
    }

    #[test]
    fn screen_readers_read_the_lines_and_move_the_selection() {
        use accesskit::{Action, ActionData, ActionRequest, Role, TextPosition, TextSelection, TreeId};
        let mut rig = Rig::new("ab\nשלום x\nend");
        rig.ctx.enable_accesskit();
        rig.place(4);
        rig.frame(vec![]);
        let update = rig.accesskit.take().expect("AccessKit is on");
        let node = |id: accesskit::NodeId| update.nodes.iter().find(|(node, _)| *node == id).map(|(_, node)| node.clone());
        let editor = node(rig.id.accesskit_id()).unwrap();
        assert_eq!(editor.role(), Role::MultilineTextInput);
        let runs: Vec<(accesskit::NodeId, accesskit::Node)> =
            editor.children().iter().filter_map(|&id| node(id).map(|run| (id, run))).filter(|(_, run)| run.role() == Role::TextRun).collect();
        // The runs spell out the text, line breaks included, in order.
        let read: String = runs.iter().map(|(_, run)| run.value().unwrap()).collect();
        assert_eq!(read, rig.text);
        assert!(runs.iter().any(|(_, run)| run.text_direction() == Some(accesskit::TextDirection::RightToLeft)));
        // The selection points at the caret: char 1 of the Hebrew word on line 2.
        let selection = editor.text_selection().unwrap();
        let focus = runs.iter().find(|(id, _)| *id == selection.focus.node).unwrap();
        assert!(focus.1.value().unwrap().starts_with('ש') && selection.focus.character_index == 1, "{selection:?}");
        // A screen reader selects "ab" in the first run, then types over it.
        let first = runs[0].0;
        let target = rig.id.accesskit_id();
        let request =
            |action, data| Event::AccessKitActionRequest(ActionRequest { action, target_tree: TreeId::ROOT, target_node: target, data: Some(data) });
        let select =
            TextSelection { anchor: TextPosition { node: first, character_index: 0 }, focus: TextPosition { node: first, character_index: 2 } };
        rig.frame(vec![request(Action::SetTextSelection, ActionData::SetTextSelection(select))]);
        assert_eq!(rig.cursor(), (2, 0));
        assert!(rig.frame(vec![request(Action::ReplaceSelectedText, ActionData::Value("cd".into()))]));
        assert_eq!(rig.text, "cd\nשלום x\nend");
        assert!(rig.frame(vec![request(Action::SetValue, ActionData::Value("new".into()))]));
        assert_eq!(rig.text, "new");
        rig.key(Key::Z, COMMAND);
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "ab\nשלום x\nend");
    }

    #[test]
    fn visual_mode_formats_other_lines_and_edits_the_source() {
        let source = "\\begin{document}\n\\section{Intro}\nA \\textbf{bold} word\n\\end{document}";
        let mut rig = Rig::new(source);
        rig.visual = true;
        // The caret on line 3 ("A \textbf{bold} word"): that line is source, the heading is formatted.
        let line3 = source.find("A \\textbf").unwrap();
        rig.place(source[..line3].chars().count());
        rig.frame(vec![]);
        let shown = |rig: &Rig, line: usize| rig.editor.galleys[line].as_ref().map(|slot| (slot.galley.text().to_owned(), slot.map.is_some()));
        assert_eq!(shown(&rig, 1), Some(("Intro".to_owned(), true)));
        assert_eq!(shown(&rig, 2), Some(("A \\textbf{bold} word".to_owned(), false)));
        // Up from the start of line 3 lands on the heading's first shown letter: the source byte
        // after `\section{`, not column 0 of the source.
        rig.key(Key::ArrowUp, NONE);
        let heading = source.find("Intro").unwrap();
        assert_eq!(rig.cursor().0, source[..heading].chars().count());
        // Now the heading is source and line 3 formatted.
        assert_eq!(shown(&rig, 1), Some(("\\section{Intro}".to_owned(), false)));
        assert_eq!(shown(&rig, 2), Some(("A bold word".to_owned(), true)));
        // Typing edits the source itself.
        rig.frame(vec![Event::Text("My ".into())]);
        assert!(rig.text.contains("\\section{My Intro}"));
        // Away from the caret the preamble folds into one summary line.
        assert!(shown(&rig, 0).is_some_and(|(text, _)| text == "Show document preamble"));
    }

    #[test]
    fn a_file_opened_in_visual_starts_with_the_preamble_folded() {
        let source = "\\documentclass{article}\n\\usepackage{x}\n\\begin{document}\nBody\n\\end{document}";
        let mut rig = Rig::new(source);
        rig.visual = true;
        rig.frame(vec![]);
        // The caret went to the first body line, so the preamble is one folded bar.
        assert_eq!(rig.cursor().0, source.find("Body").unwrap());
        assert!(rig.editor.galleys[0].as_ref().is_some_and(|slot| slot.galley.text() == "Show document preamble"));
    }

    #[test]
    fn page_down_moves_by_what_is_drawn_not_by_folded_source_lines() {
        // A formula with 100 source lines that shows as one line while folded, then prose.
        let formula = format!("\\begin{{equation}}\nx\n{}\\end{{equation}}", "\n".repeat(100));
        let after: String = (0..60).map(|n| format!("After {n}\n")).collect();
        let source = format!("Before\n{formula}\n{after}");
        let mut rig = Rig::new(&source);
        rig.visual = true;
        rig.place(0);
        rig.frame(vec![]);
        rig.key(Key::PageDown, NONE);
        let byte = rig.text.char_indices().nth(rig.cursor().0).map_or(rig.text.len(), |(byte, _)| byte);
        let line = rig.text[..byte].matches('\n').count();
        // Past the fold (lines 1..=103), well into the prose: about one 400-point page of it.
        assert!(line > 110, "PageDown stopped at line {line}");
        // PageUp comes back above the fold.
        rig.key(Key::PageUp, NONE);
        assert_eq!(rig.cursor().0, 0);
    }

    #[test]
    fn visual_asset_requests_survive_cached_layout_and_stop_when_fold_opens() {
        let source = "Before\n\\begin{equation}\nx\n\\end{equation}\nAfter";
        let mut rig = Rig::new(source);
        rig.visual = true;
        rig.place(0);
        rig.frame(vec![]);
        assert_eq!(rig.wanted.len(), 1);
        let wanted = rig.wanted.clone();
        rig.frame(vec![]);
        assert_eq!(rig.wanted, wanted);
        rig.place(source.find("x\n").unwrap());
        rig.frame(vec![]);
        assert!(rig.wanted.is_empty());
    }

    #[test]
    fn a_fold_is_one_block_until_the_caret_enters_it() {
        let source = "\\begin{document}\nBefore\n\\begin{equation}\n  E = mc^2\n\\end{equation}\nAfter\n\\end{document}";
        let mut rig = Rig::new(source);
        rig.visual = true;
        rig.place(source.find("After").unwrap());
        rig.frame(vec![]);
        let height = |rig: &Rig, line: usize| rig.editor.galleys[line].as_ref().and_then(|slot| slot.height);
        // Closed: the first line shows the formula as text (no picture yet), the others take no room.
        assert_eq!(rig.editor.galleys[2].as_ref().unwrap().galley.text().trim_start_matches('\u{2003}'), "E = mc^2");
        assert_eq!(height(&rig, 3), Some(0.0));
        assert_eq!(height(&rig, 4), Some(0.0));
        assert_eq!(rig.editor.top(5), rig.editor.top(3));
        assert_eq!(rig.editor.open_fold, None);
        // Up from "After" enters the fold at its last line: the whole block opens as source.
        rig.key(Key::ArrowUp, NONE);
        assert_eq!(rig.cursor().0, source.find("\\end{equation}").unwrap());
        assert_eq!(rig.editor.galleys[3].as_ref().unwrap().galley.text(), "  E = mc^2");
        assert_eq!(height(&rig, 3), None);
        // Typing inside edits the source.
        rig.frame(vec![Event::Text("x".into())]);
        assert!(rig.text.contains("\\end{equation}x") || rig.text.contains("x\\end{equation}"));
    }

    #[test]
    fn an_edit_made_elsewhere_is_one_undo_step() {
        let mut rig = Rig::new("text");
        rig.text = "\\textbf{text}".into();
        rig.frame(vec![]);
        rig.key(Key::Z, COMMAND);
        assert_eq!(rig.text, "text");
    }
}
