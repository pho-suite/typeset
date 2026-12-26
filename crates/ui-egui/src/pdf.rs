//! PDF preview: a background renderer using the shared `craft-pdf` stack.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
};

use crate::pdf_annotations::PdfAnnotation;
use crate::pdf_text::{self, PageText};
use egui::{
    Align, Align2, Color32, ColorImage, FontId, Key, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
    emath::GuiRounding as _, pos2, vec2,
};
use pho_pdf::{
    open_slice,
    raster::{self, Options, RenderCache},
};

mod render_demand;
use render_demand::{Candidate as RenderCandidate, Demand as RenderDemand, Key as RenderKey, Priority as RenderPriority, Ticket as RenderTicket};

const MAX_PAGE_TEXTURES: usize = 24;
const MAX_THUMBNAILS: usize = 160;
const MAX_PDF_SEARCH_MATCHES: usize = 500;
/// An icon button's side on the PDF bar.
const ICON: f32 = 24.0;
/// The page box with its "/ N" and the gap before it.
const PAGE_GROUP: f32 = 80.0;

enum Command {
    Wake,
    Shutdown,
}

enum Message {
    Loaded(LoadResult),
    Rendered { ticket: Arc<RenderTicket>, width: u32, height: u32, rgba: Vec<u8>, error: Option<String> },
    RendererRetired { generation: u64 },
}

#[cfg(test)]
#[derive(Clone, Copy, Eq, PartialEq)]
enum RenderProbePoint {
    Before,
    After,
}

#[cfg(test)]
struct RenderProbe {
    point: RenderProbePoint,
    selected: SyncSender<Arc<RenderTicket>>,
    proceed: Receiver<()>,
}

/// One latest control request, rather than a queue of PDF contents. The worker
/// also checks the generation between bounded reads and after parser calls.
enum LoadSource {
    File(Arc<pho_typeset_engine::pdf_preview::PreviewFile>),
    #[cfg(test)]
    Bytes(Vec<u8>),
}
enum LoadControl {
    Load { generation: u64, source: LoadSource },
    Clear,
    Cancel,
}
#[derive(Default)]
struct LoadMailbox {
    request: Mutex<Option<LoadControl>>,
    generation: AtomicU64,
    accepted: AtomicU64,
    closed: AtomicBool,
    render: Mutex<RenderDemand>,
    #[cfg(test)]
    pause: AtomicBool,
    #[cfg(test)]
    render_probe: Mutex<Option<RenderProbe>>,
    #[cfg(test)]
    fail_next_renderer: AtomicBool,
}

impl LoadMailbox {
    fn demand(&self) -> std::sync::MutexGuard<'_, RenderDemand> {
        self.render.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn rendering(&self, ticket: &Arc<RenderTicket>) -> bool {
        !self.closed.load(Ordering::Acquire) && self.accepted.load(Ordering::Acquire) == ticket.key.generation && self.demand().rendering(ticket)
    }

    #[cfg(test)]
    fn probe(&self, point: RenderProbePoint, ticket: &Arc<RenderTicket>) {
        let probe = {
            let mut slot = self.render_probe.lock().unwrap_or_else(|error| error.into_inner());
            if slot.as_ref().is_some_and(|probe| probe.point == point) { slot.take() } else { None }
        };
        if let Some(probe) = probe
            && probe.selected.send(ticket.clone()).is_ok()
        {
            let _ = probe.proceed.recv_timeout(std::time::Duration::from_secs(10));
        }
    }
}
struct ActiveRaster<'a> {
    mailbox: &'a LoadMailbox,
    ticket: Arc<RenderTicket>,
}

impl Drop for ActiveRaster<'_> {
    fn drop(&mut self) {
        self.mailbox.demand().finish_active(&self.ticket);
    }
}

pub(crate) struct LoadResult {
    pub(crate) generation: u64,
    pub(crate) file: Option<Arc<pho_typeset_engine::pdf_preview::PreviewFile>>,
    pub(crate) fingerprint: String,
    pages: Vec<[f32; 2]>,
    texts: Vec<PageText>,
    pub(crate) error: Option<String>,
}

/// Canvas left on each side of the widest page: the fit-width zoom leaves it, and a page zoomed
/// wider than the pane keeps it inside the horizontal scroll.
const PAGE_SIDE_MARGIN: f32 = 14.0;

pub struct PdfPane {
    tx: SyncSender<Command>,
    rx: Receiver<Message>,
    generation: u64,
    display_generation: u64,
    mailbox: Arc<LoadMailbox>,
    completed: Option<LoadResult>,
    worker_closed: bool,
    pages: Vec<Vec2>,
    texts: Vec<PageText>,
    textures: HashMap<(usize, u32), TextureHandle>,
    texture_order: VecDeque<(usize, u32)>,
    thumbnails: HashMap<usize, TextureHandle>,
    thumbnail_order: VecDeque<usize>,
    frame_demands: Vec<RenderCandidate>,
    protected_pages: HashSet<(usize, u32)>,
    show_thumbnails: bool,
    invert: bool,
    zoom: f32,
    fit_width: bool,
    // Fit both axes for an entire page, neither for manual zoom.
    pub(crate) fit_height: bool,
    zoom_input: String,
    /// A zoom change is waiting to centre the pages horizontally, so zooming keeps the middle of
    /// the page in view rather than jumping to its left edge.
    center_after_zoom: bool,
    scale_milli: u32,
    loading: bool,
    load_error: Option<String>,
    scroll_offset: f32,
    pending_offset: Option<f32>,
    scroll_to: Option<usize>,
    current_page: usize,
    /// The page point at the centre of the visible area, for jumping from the PDF to the code.
    view_anchor: Option<(u32, f32, f32)>,
    /// Actual geometry of the previous preview, including the scroll offset at
    /// which its page rectangles were drawn (before end-of-frame wheel input).
    reading_layout: Option<ReadingLayout>,
    highlight: Option<(u32, f32, f32)>,
    click: Option<(u32, f32, f32)>,
    query: String,
    page_input: String,
    matches: Vec<PdfMatch>,
    current_match: usize,
    search_limited: bool,
    search_open: bool,
    search_focus: bool,
    selection: Option<PdfSelection>,
    selection_drag: bool,
    /// The text runs given to screen readers last frame: (page, line) of each run node.
    a11y_runs: HashMap<egui::accesskit::NodeId, (usize, usize)>,
    /// Last frame's page ids and rectangles, for keys handled before the pages are drawn.
    last_pages: (Vec<egui::Id>, Vec<Rect>),
    annotations: Vec<PdfAnnotation>,
    annotate: bool,
    annotation_start: Option<(usize, Vec2)>,
    pending_annotation: Option<(u32, [f32; 4])>,
}

#[derive(Clone, Copy, Debug)]
struct ReadingLayout {
    zoom: f32,
    available_size: Vec2,
    inner_rect: Rect,
    drawn_offset: f32,
    content_height: f32,
}

impl ReadingLayout {
    /// The old page rectangles give the real layout, including fixed gaps,
    /// margins and rounding. Only paper heights scale; do not multiply the
    /// absolute scroll offset (which includes those fixed gaps) by the zoom.
    fn reflow_offset(self, pages: &[Vec2], rects: &[Rect], scroll_offset: f32, zoom: f32, available_size: Vec2) -> Option<f32> {
        let scale_delta = zoom - self.zoom;
        if (scale_delta == 0.0 && (available_size.y - self.available_size.y).abs() < 0.01) || pages.len() != rects.len() {
            return None;
        }
        // Scrolling may have changed the stored offset *after* the last page
        // rectangles were painted. Honour that deliberate movement instead of
        // restoring the previous frame's visual centre.
        let center = self.inner_rect.center().y + scroll_offset - self.drawn_offset;
        let (index, point) = reading_point(rects, center, self.zoom)?;
        let old_top = rects[index].top() - self.inner_rect.top() + self.drawn_offset;
        let before_page: f32 = pages[..index].iter().map(|page| page.y).sum();
        let paper_height: f32 = pages.iter().map(|page| page.y).sum();
        // The inner viewport can exclude scrollbar space. Retain the measured
        // inset from the previous layout rather than counting the toolbar as
        // part of the viewing area.
        let height = (available_size.y - (self.available_size.y - self.inner_rect.height())).max(1.0);
        let content_height = self.content_height + paper_height * scale_delta;
        let desired = old_top + before_page * scale_delta + point.y * zoom - height / 2.0;
        if desired.is_finite() && content_height.is_finite() {
            // At the beginning/end the exact point may no longer be centreable.
            // Never temporarily paint beyond the content just to retain it.
            Some(desired.clamp(0.0, (content_height - height).max(0.0)))
        } else {
            None
        }
    }
}

/// Page-local reading point at the viewport's vertical centre. For uneven
/// page heights, a page containing the centre wins over a nearer short page's
/// centre. In a gap, choose the nearest paper edge.
fn reading_point(rects: &[Rect], center: f32, zoom: f32) -> Option<(usize, Vec2)> {
    let distance = |rect: &Rect| (rect.top() - center).max(center - rect.bottom()).max(0.0);
    let (index, rect) = rects.iter().enumerate().min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))?;
    let point = pos2(rect.center().x, center.clamp(rect.top(), rect.bottom()));
    Some((index, screen_to_page(*rect, zoom, point)))
}

#[derive(Clone, Debug)]
struct PdfMatch {
    page: usize,
    rects: Vec<[f32; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SelectionPoint {
    page: usize,
    glyph: usize,
}

#[derive(Clone, Debug)]
struct PdfSelection {
    anchor: SelectionPoint,
    focus: SelectionPoint,
    /// A reading caret at `focus` (before that glyph) with nothing selected, as the keyboard
    /// leaves it; a drag or Shift selects from `anchor` to `focus`, both included.
    collapsed: bool,
}

impl PdfSelection {
    fn ordered(&self) -> (SelectionPoint, SelectionPoint) {
        if (self.anchor.page, self.anchor.glyph) <= (self.focus.page, self.focus.glyph) {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }
}

impl Drop for PdfPane {
    fn drop(&mut self) {
        self.mailbox.closed.store(true, Ordering::Release);
        self.mailbox.generation.store(self.generation.wrapping_add(1), Ordering::Release);
        self.mailbox.demand().revoke();
        let _ = self.tx.try_send(Command::Shutdown);
    }
}

impl Default for PdfPane {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfPane {
    pub fn new() -> Self {
        let (tx, command_rx) = mpsc::sync_channel(1);
        let (message_tx, rx) = mpsc::sync_channel(2);
        let mailbox = Arc::new(LoadMailbox::default());
        let worker_mailbox = mailbox.clone();
        thread::spawn(move || worker(command_rx, message_tx, worker_mailbox));
        Self {
            tx,
            rx,
            generation: 0,
            display_generation: 0,
            mailbox,
            completed: None,
            worker_closed: false,
            pages: Vec::new(),
            texts: Vec::new(),
            textures: HashMap::new(),
            texture_order: VecDeque::new(),
            thumbnails: HashMap::new(),
            thumbnail_order: VecDeque::new(),
            frame_demands: Vec::new(),
            protected_pages: HashSet::new(),
            show_thumbnails: false,
            invert: false,
            zoom: 1.0,
            fit_width: true,
            fit_height: false,
            zoom_input: String::new(),
            center_after_zoom: false,
            scale_milli: 0,
            loading: false,
            load_error: None,
            scroll_offset: 0.0,
            pending_offset: None,
            scroll_to: None,
            current_page: 1,
            view_anchor: None,
            reading_layout: None,
            highlight: None,
            click: None,
            query: String::new(),
            page_input: "1".to_owned(),
            matches: Vec::new(),
            current_match: 0,
            search_limited: false,
            search_open: false,
            search_focus: false,
            selection: None,
            selection_drag: false,
            a11y_runs: HashMap::new(),
            last_pages: (Vec::new(), Vec::new()),
            annotations: Vec::new(),
            annotate: false,
            annotation_start: None,
            pending_annotation: None,
        }
    }

    fn control(&mut self, request: LoadControl) {
        {
            let mut slot = self.mailbox.request.lock().unwrap_or_else(|error| error.into_inner());
            self.mailbox.generation.store(self.generation, Ordering::Release);
            *slot = Some(request);
        }
        // One pending signal is enough: the worker checks latest control and
        // demand before every selection. Never block the UI.
        let _ = self.tx.try_send(Command::Wake);
    }

    fn reset_document_interactions(&mut self) {
        self.close_search();
        self.selection = None;
        self.selection_drag = false;
        self.annotate = false;
        self.annotation_start = None;
        self.pending_annotation = None;
        self.a11y_runs.clear();
        self.last_pages = (Vec::new(), Vec::new());
        self.click = None;
        self.highlight = None;
        self.page_input.clear();
        self.scroll_to = None;
        self.center_after_zoom = false;
    }

    fn begin_load(&mut self, source: LoadSource) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.completed = None;
        self.reset_document_interactions();
        self.loading = true;
        self.load_error = None;
        self.control(LoadControl::Load { generation: self.generation, source });
        self.generation
    }

    #[cfg(test)]
    pub fn load(&mut self, bytes: Vec<u8>) {
        self.begin_load(LoadSource::Bytes(bytes));
    }

    pub(crate) fn load_file(&mut self, file: Arc<pho_typeset_engine::pdf_preview::PreviewFile>) -> u64 {
        self.begin_load(LoadSource::File(file))
    }

    /// Keep the accepted old document, never the unaccepted candidate.
    pub(crate) fn cancel_load(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.completed = None;
        self.loading = false;
        self.revoke_rasters(false);
        self.control(LoadControl::Cancel);
    }

    /// Revoke pending candidate and interaction authority without clearing the
    /// worker's old accepted document, textures or display generation.
    pub(crate) fn retire_current_authority(&mut self) {
        self.cancel_load();
        self.annotate = false;
        self.annotation_start = None;
        self.pending_annotation = None;
        self.click = None;
        self.highlight = None;
    }

    pub(crate) fn take_file_result(&mut self, ctx: &egui::Context) -> Option<LoadResult> {
        self.drain(ctx);
        self.completed.take()
    }

    #[cfg(test)]
    pub(crate) fn pause_load_for_test(&self, pause: bool) {
        self.mailbox.pause.store(pause, Ordering::Release);
    }

    #[cfg(test)]
    pub(crate) fn file_result_ready_for_test(&mut self, ctx: &egui::Context) -> bool {
        self.drain(ctx);
        self.completed.is_some()
    }

    /// The current accepted reading page has an actual texture at its current scale.
    #[cfg(test)]
    pub(crate) fn accepted_text_for_test(&self) -> String {
        self.texts.iter().map(|page| page.text.as_str()).collect::<Vec<_>>().join("\n")
    }

    #[cfg(test)]
    pub(crate) fn reading_texture_ready_for_test(&self) -> bool {
        self.current_page > 0
            && self.view_anchor.is_some_and(|(page, ..)| page as usize == self.current_page)
            && self.textures.contains_key(&(self.current_page - 1, self.scale_milli))
    }

    pub(crate) fn worker_closed(&self) -> bool {
        self.worker_closed
    }

    pub(crate) fn display_generation(&self) -> u64 {
        self.display_generation
    }

    pub(crate) fn interaction_generation(&self) -> u64 {
        self.generation
    }

    #[cfg(test)]
    pub(crate) fn set_view_anchor_for_test(&mut self, point: (u32, f32, f32)) {
        self.view_anchor = Some(point);
    }

    pub(crate) fn accept_load(&mut self, result: LoadResult) {
        if result.generation != self.generation || result.error.is_some() {
            return;
        }
        // The worker can now promote this exact candidate before rasterizing.
        {
            // Reset old decoder retirement/tickets with the acceptance
            // generation change under the same small demand lock.
            let mut demand = self.mailbox.demand();
            demand.reset();
            self.mailbox.accepted.store(result.generation, Ordering::Release);
        }
        self.frame_demands.clear();
        self.protected_pages.clear();
        let _ = self.tx.try_send(Command::Wake);
        self.display_generation = result.generation;
        self.reset_document_interactions();
        self.loading = false;
        self.load_error = None;
        self.pages = result.pages.into_iter().map(|[w, h]| vec2(w.max(1.0), h.max(1.0))).collect();
        self.texts = result.texts;
        self.current_page = self.current_page.clamp(1, self.pages.len().max(1));
        self.textures.clear();
        self.texture_order.clear();
        self.thumbnails.clear();
        self.thumbnail_order.clear();
        self.scale_milli = 0;
        self.highlight = None;
        self.click = None;
        self.pending_offset = Some(self.scroll_offset);
        self.reading_layout = None;
        self.view_anchor = None;
        self.last_pages = (Vec::new(), Vec::new());
        self.search();
    }

    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.display_generation = self.generation;
        {
            let mut demand = self.mailbox.demand();
            demand.reset();
            self.mailbox.accepted.store(0, Ordering::Release);
        }
        self.frame_demands.clear();
        self.protected_pages.clear();
        self.completed = None;
        self.control(LoadControl::Clear);
        self.reset_document_interactions();
        self.pages.clear();
        self.texts.clear();
        self.textures.clear();
        self.texture_order.clear();
        self.thumbnails.clear();
        self.thumbnail_order.clear();
        self.matches.clear();
        self.close_search();
        self.selection = None;
        self.selection_drag = false;
        self.loading = false;
        self.load_error = None;
        self.highlight = None;
        self.click = None;
        self.scroll_to = None;
        self.current_page = 1;
        self.scroll_offset = 0.0;
        self.pending_offset = Some(0.0);
        self.reading_layout = None;
        self.view_anchor = None;
        self.last_pages = (Vec::new(), Vec::new());
        self.annotate = false;
        self.annotation_start = None;
        self.pending_annotation = None;
    }

    pub(crate) fn workspace_view(&self) -> (usize, f32, bool) {
        (self.current_page, self.zoom, self.fit_width)
    }

    pub(crate) fn restore_workspace_view(&mut self, view: (usize, f32, bool)) {
        self.zoom = view.1.clamp(0.25, 4.0);
        self.fit_width = view.2;
        self.fit_height = false;
        if !self.pages.is_empty() {
            self.go_to_page(view.0);
        }
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn zoom_in(&mut self) {
        self.set_zoom((self.zoom * 1.2).min(4.0));
    }

    pub fn zoom_out(&mut self) {
        self.set_zoom((self.zoom / 1.2).max(0.25));
    }

    pub fn fit_width(&mut self) {
        self.fit_width = true;
        self.fit_height = false;
    }

    pub fn set_highlight(&mut self, page: u32, x: f32, y: f32) {
        self.highlight = Some((page, x, y));
        self.current_page = page as usize;
        self.scroll_to = Some(page as usize);
    }

    pub fn previous_page(&mut self) {
        self.step_page(-1);
    }

    pub fn next_page(&mut self) {
        self.step_page(1);
    }

    fn step_page(&mut self, delta: isize) {
        if self.pages.is_empty() {
            return;
        }
        self.current_page = (self.current_page as isize + delta).clamp(1, self.pages.len() as isize) as usize;
        self.scroll_to = Some(self.current_page);
    }

    /// The page and page point at the centre of the visible area.
    pub fn view_anchor(&self) -> Option<(u32, f32, f32)> {
        self.view_anchor
    }

    /// An old main-pane scroll anchor may point to the previous page after
    /// presenter navigation. Use the actual presented page and its center
    /// until that page has a matching measured view anchor.
    pub(crate) fn presenter_anchor(&self) -> Option<(u32, f32, f32)> {
        let page = u32::try_from(self.current_page).ok()?;
        let size = self.pages.get(self.current_page.checked_sub(1)?)?;
        self.view_anchor.filter(|(anchor_page, _, _)| *anchor_page == page).or(Some((page, size.x / 2.0, size.y / 2.0)))
    }

    pub fn take_click(&mut self) -> Option<(u32, f32, f32)> {
        self.click.take()
    }

    pub fn set_annotations(&mut self, annotations: Vec<PdfAnnotation>) {
        self.annotations = annotations;
    }

    pub fn annotations(&self) -> &[PdfAnnotation] {
        &self.annotations
    }

    pub fn toggle_annotate(&mut self) {
        if self.loading {
            return;
        }
        self.annotate = !self.annotate;
        self.annotation_start = None;
        self.pending_annotation = None;
        if self.annotate {
            self.selection = None;
            self.selection_drag = false;
        }
    }

    pub fn take_annotation_draft(&mut self) -> Option<(u32, [f32; 4])> {
        self.pending_annotation.take()
    }

    fn set_zoom(&mut self, zoom: f32) {
        self.fit_width = false;
        self.fit_height = false;
        let zoom = zoom.clamp(0.25, 4.0);
        if (zoom - self.zoom).abs() > 0.001 {
            self.zoom = zoom;
            self.center_after_zoom = true;
            // A retired decoder cannot supply a replacement scale. Keep
            // only already accepted pixels for its explicit previous view.
            if self.revoke_rasters(true) {
                self.textures.clear();
                self.texture_order.clear();
                self.scale_milli = 0;
            }
        }
    }

    /// Collect an actual root frame, including the synchronous immediate
    /// Presenter, before replacing the worker's previous viewport demand.
    pub(crate) fn begin_render_frame(&mut self) {
        self.frame_demands.clear();
    }

    pub(crate) fn finish_render_frame(&mut self, ctx: &egui::Context) {
        // An egui sizing/discarded pass is not the displayed viewport. The
        // previous live demand stays in effect until the actionable pass.
        if ctx.will_discard() {
            self.frame_demands.clear();
            return;
        }
        let accepted = self.mailbox.accepted.load(Ordering::Acquire);
        self.protected_pages.clear();
        if self.worker_closed || accepted == 0 || accepted != self.display_generation {
            self.frame_demands.clear();
            self.mailbox.demand().revoke();
            return;
        }
        // Keep the bounded frame allocation across steady frames; only
        // missing selected keys enter the worker mailbox.
        let (pages, thumbnails, protected, candidates) = (&self.textures, &self.thumbnails, &mut self.protected_pages, &mut self.frame_demands);
        candidates.retain(|candidate| {
            let key = candidate.key;
            if key.generation != accepted {
                return false;
            }
            let cached = if key.thumbnail {
                thumbnails.get(&key.page)
            } else {
                protected.insert((key.page, key.scale_milli));
                pages.get(&(key.page, key.scale_milli))
            };
            !cached.is_some_and(|texture| texture.size().into_iter().all(|side| side <= candidate.cap))
        });
        // Sample actual accepted activity and fatal state under the same
        // lock as replacement. An obsolete in-flight call can still retire
        // its decoder after its ticket was removed from this frame's wants.
        let (pending, active, fatal, announce) = {
            let mut demand = self.mailbox.demand();
            demand.replace(candidates);
            (demand.pending(), demand.active_for(accepted), demand.fatal_error(accepted).is_some(), demand.take_fatal_notice(accepted))
        };
        candidates.clear();
        if pending {
            let _ = self.tx.try_send(Command::Wake);
        }
        if announce {
            ctx.request_repaint();
        } else if !fatal && (pending || active) {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn offer_raster(&mut self, key: RenderKey, cap: usize, priority: RenderPriority, distance: f32) {
        render_demand::offer(&mut self.frame_demands, RenderCandidate { key, cap, priority, distance }, MAX_PAGE_TEXTURES);
    }

    /// For scale invalidation, report whether the decoder was still live
    /// at the same lock boundary as the ticket revocation.
    fn revoke_rasters(&mut self, pages_only: bool) -> bool {
        self.protected_pages.clear();
        let mut demand = self.mailbox.demand();
        let live = demand.fatal_error(self.display_generation).is_none();
        if pages_only {
            self.frame_demands.retain(|candidate| candidate.key.thumbnail);
            demand.revoke_pages();
        } else {
            self.frame_demands.clear();
            demand.revoke();
        }
        live
    }

    fn render_failure(&self, key: RenderKey, cap: usize) -> Option<String> {
        self.mailbox.demand().failure(key, cap).map(str::to_owned)
    }

    pub(crate) fn renderer_retired(&self) -> Option<String> {
        self.mailbox
            .demand()
            .fatal_error(self.display_generation)
            .map(|_| crate::i18n::t("PDF renderer failed internally. Reload the PDF preview.").to_owned())
    }

    /// The ordinary viewer uses only the exact current scale. If that
    /// accepted decoder was retired, its previously adopted same-page
    /// pixels may be stretched under the explicit error cue, never rerendered.
    fn page_texture(&self, page: usize, scale: u32, cap: usize, retired: bool) -> Option<&TextureHandle> {
        let usable = |texture: &&TextureHandle| texture.size().into_iter().all(|side| side <= cap);
        let exact = self.textures.get(&(page, scale)).filter(usable);
        if exact.is_some() || !retired {
            return exact;
        }
        self.texture_order.iter().rev().filter(|(index, _)| *index == page).find_map(|key| self.textures.get(key).filter(usable))
    }

    fn paint_render_failure(&self, ui: &Ui, page: Rect, key: RenderKey, cap: usize) {
        if let Some(error) = self.render_failure(key, cap) {
            ui.painter().with_clip_rect(ui.clip_rect().intersect(page)).text(
                page.center(),
                Align2::CENTER_CENTER,
                error,
                FontId::proportional(crate::theme::text::SMALL),
                crate::theme::error(ui),
            );
        }
    }

    fn drain(&mut self, ctx: &egui::Context) {
        // Bound per-frame upload work; the small sync channel backpressures the worker.
        for _ in 0..4 {
            let message = match self.rx.try_recv() {
                Ok(message) => message,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker_closed = true;
                    self.revoke_rasters(false);
                    break;
                }
            };
            match message {
                Message::Loaded(result) => {
                    if result.generation != self.generation {
                        continue;
                    }
                    if result.file.is_none() {
                        // Only direct synthetic byte fixtures use this branch.
                        self.loading = false;
                        if let Some(error) = result.error.as_ref() {
                            self.load_error = Some(error.clone());
                        } else {
                            self.accept_load(result);
                        }
                    } else {
                        self.completed = Some(result);
                    }
                }
                Message::RendererRetired { generation } => {
                    // A fatal decoder failure is generation-scoped, not
                    // ticket-scoped. The mailbox has already revoked its work.
                    if generation == self.display_generation && self.mailbox.demand().take_fatal_notice(generation) {
                        ctx.request_repaint();
                    }
                }
                Message::Rendered { ticket, width, height, mut rgba, error } => {
                    let key = ticket.key;
                    if key.generation != self.display_generation || !self.mailbox.rendering(&ticket) {
                        continue;
                    }
                    if let Some(error) = error {
                        self.mailbox.demand().fail(&ticket, error);
                        continue;
                    }
                    let cap = ticket.cap.min(ctx.input(|input| input.max_texture_side));
                    let Some(size) = checked_raster_size(width, height, rgba.len(), cap) else {
                        self.mailbox
                            .demand()
                            .fail(&ticket, crate::i18n::t("PDF raster exceeds the output size limit or has invalid dimensions").to_owned());
                        continue;
                    };
                    if !self.mailbox.demand().complete(&ticket) {
                        continue;
                    }
                    if self.invert {
                        for pixel in rgba.as_chunks_mut::<4>().0 {
                            pixel[0] = 255 - pixel[0];
                            pixel[1] = 255 - pixel[1];
                            pixel[2] = 255 - pixel[2];
                        }
                    }
                    let image = ColorImage::from_rgba_premultiplied(size, &rgba);
                    // Pages are drawn one texel per pixel, so nearest sampling keeps glyph edges
                    // sharp; thumbnails are scaled and keep linear sampling.
                    let options = if key.thumbnail { TextureOptions::LINEAR } else { TextureOptions::NEAREST };
                    let texture = ctx.load_texture(format!("pdf-{}-{}-{}", key.generation, key.page, key.scale_milli), image, options);
                    if key.thumbnail {
                        if self.thumbnails.insert(key.page, texture).is_none() {
                            self.thumbnail_order.push_back(key.page);
                        }
                        while self.thumbnail_order.len() > MAX_THUMBNAILS {
                            if let Some(old) = self.thumbnail_order.pop_front() {
                                self.thumbnails.remove(&old);
                            }
                        }
                    } else {
                        let texture_key = (key.page, key.scale_milli);
                        if self.textures.insert(texture_key, texture).is_none() {
                            self.texture_order.push_back(texture_key);
                        }
                        while self.texture_order.len() > MAX_PAGE_TEXTURES {
                            let old = self.texture_order.iter().position(|old| !self.protected_pages.contains(old));
                            if let Some(old) = old.and_then(|index| self.texture_order.remove(index)).or_else(|| self.texture_order.pop_front()) {
                                self.textures.remove(&old);
                            }
                        }
                    }
                }
            }
        }
        if self.loading || self.mailbox.demand().pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn search(&mut self) {
        self.matches.clear();
        self.current_match = 0;
        self.search_limited = false;
        let query = self.query.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let mut found = Vec::new();
        'pages: for (page_index, page) in self.texts.iter().enumerate() {
            let (haystack, map) = fold(&page.text);
            for (start, _) in haystack.match_indices(&query) {
                let end = start + query.len();
                let Some(original_start) = map.get(start).copied() else { continue };
                let original_end = map.get(end).copied().unwrap_or(page.text.len());
                let rects = self.text_rects(page_index, original_start, original_end);
                found.push(PdfMatch { page: page_index, rects });
                if found.len() >= MAX_PDF_SEARCH_MATCHES {
                    self.search_limited = true;
                    break 'pages;
                }
            }
        }
        self.matches = found;
        if let Some(first) = self.matches.first() {
            self.scroll_to = Some(first.page + 1);
        }
    }

    fn next_match(&mut self, delta: isize) {
        if self.matches.is_empty() {
            return;
        }
        let len = self.matches.len() as isize;
        self.current_match = (self.current_match as isize + delta).rem_euclid(len) as usize;
        self.scroll_to = Some(self.matches[self.current_match].page + 1);
    }

    fn selected_text(&self) -> Option<String> {
        let selection = self.selection.as_ref().filter(|selection| !selection.collapsed)?;
        let (first, last) = selection.ordered();
        let mut text = String::new();
        for page_index in first.page..=last.page {
            let page = self.texts.get(page_index)?;
            if page.glyphs.is_empty() {
                continue;
            }
            let start = if page_index == first.page { first.glyph } else { 0 };
            let end = if page_index == last.page { last.glyph } else { page.glyphs.len().checked_sub(1)? };
            let byte_start = *page.starts.get(start)?;
            let byte_end = page.starts.get(end)? + page.glyphs.get(end)?.text.len();
            if page_index > first.page {
                text.push('\n');
            }
            text.push_str(page.text.get(byte_start..byte_end)?);
        }
        let text = text.trim_end().to_string();
        (!text.is_empty()).then_some(text)
    }

    fn glyph_at(&self, page_index: usize, point: Vec2) -> Option<usize> {
        let glyphs = &self.texts.get(page_index)?.glyphs;
        let mut nearest = None;
        let mut nearest_distance = 36.0_f32;
        for (index, glyph) in glyphs.iter().enumerate() {
            let [left, top, right, bottom] = glyph.rect;
            if right - left < 0.01 || bottom - top < 0.01 {
                continue;
            }
            if point.x >= left - 1.0 && point.x <= right + 1.0 && point.y >= top - 1.0 && point.y <= bottom + 1.0 {
                return Some(index);
            }
            let center = vec2((left + right) / 2.0, (top + bottom) / 2.0);
            let distance = (center - point).length_sq();
            if distance < nearest_distance {
                nearest_distance = distance;
                nearest = Some(index);
            }
        }
        nearest
    }

    fn text_rects(&self, page_index: usize, start: usize, end: usize) -> Vec<[f32; 4]> {
        let Some(page) = self.texts.get(page_index) else { return Vec::new() };
        let mut rects = Vec::new();
        for (index, glyph) in page.glyphs.iter().enumerate() {
            let glyph_start = page.starts[index];
            let glyph_end = glyph_start + glyph.text.len();
            if glyph_end <= start {
                continue;
            }
            if glyph_start >= end {
                break;
            }
            if glyph.rect[2] > glyph.rect[0] && glyph.rect[3] > glyph.rect[1] {
                rects.push(glyph.rect);
            }
        }
        merge_rects(rects)
    }

    fn current_match_rects(&self, page_index: usize) -> Vec<[f32; 4]> {
        let Some(item) = self.matches.get(self.current_match).filter(|item| item.page == page_index) else { return Vec::new() };
        item.rects.clone()
    }

    fn search_rects(&self, page_index: usize) -> Vec<[f32; 4]> {
        self.matches.iter().filter(|item| item.page == page_index).flat_map(|item| item.rects.iter().copied()).collect()
    }

    fn selection_rects(&self, page_index: usize) -> Vec<[f32; 4]> {
        let Some(page) = self.texts.get(page_index) else { return Vec::new() };
        let Some((start, end)) = self.selection_range(page_index, page.glyphs.len()) else { return Vec::new() };
        let mut rects = Vec::new();
        for glyph in page.glyphs.iter().take(end + 1).skip(start) {
            if glyph.rect[2] > glyph.rect[0] && glyph.rect[3] > glyph.rect[1] {
                rects.push(glyph.rect);
            }
        }
        merge_rects(rects)
    }

    fn selection_range(&self, page_index: usize, glyphs: usize) -> Option<(usize, usize)> {
        let selection = self.selection.as_ref().filter(|selection| !selection.collapsed)?;
        if glyphs == 0 {
            return None;
        }
        let (first, last) = selection.ordered();
        if page_index < first.page || page_index > last.page {
            return None;
        }
        if first.page == last.page {
            return Some((first.glyph.min(glyphs - 1), last.glyph.min(glyphs - 1)));
        }
        if page_index == first.page {
            Some((first.glyph.min(glyphs - 1), glyphs - 1))
        } else if page_index == last.page {
            Some((0, last.glyph.min(glyphs - 1)))
        } else {
            Some((0, glyphs - 1))
        }
    }

    fn glyph_at_screen(&self, page_rects: &[Rect], pointer: egui::Pos2) -> Option<(usize, usize)> {
        for (page_index, page_rect) in page_rects.iter().enumerate() {
            if page_rect.contains(pointer) {
                let point = screen_to_page(*page_rect, self.zoom, pointer);
                return self.glyph_at(page_index, point).map(|glyph| (page_index, glyph));
            }
        }
        None
    }

    fn show_thumbnail_drawer(&mut self, ui: &mut Ui, retired: bool) {
        if !self.show_thumbnails || self.pages.len() <= 1 {
            return;
        }
        let pages = self.pages.clone();
        ui.allocate_ui_with_layout(vec2(92.0, ui.available_height()), Layout::top_down(Align::Center), |ui| {
            ScrollArea::vertical().id_salt("pdf-thumbnails").show(ui, |ui| {
                for (index, page_size) in pages.iter().enumerate() {
                    let width = 72.0;
                    let height = (page_size.y / page_size.x * width).clamp(24.0, 96.0);
                    let (rect, response) = ui.allocate_exact_size(vec2(width + 8.0, height + 18.0), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tf("Page {page}", &[("page", &(index + 1).to_string())]))
                    });
                    let thumbnail = Rect::from_min_size(pos2(rect.min.x + 4.0, rect.min.y + 2.0), vec2(width, height));
                    if ui.clip_rect().intersects(rect) {
                        let cap = ui.ctx().input(|input| input.max_texture_side);
                        let key = RenderKey { generation: self.display_generation, page: index, scale_milli: 250, thumbnail: true };
                        if !retired && !ui.is_sizing_pass() {
                            self.offer_raster(key, cap, RenderPriority::Thumbnail, (rect.center().y - ui.clip_rect().center().y).abs());
                        }
                        if let Some(texture) = self.thumbnails.get(&index).filter(|texture| texture.size().into_iter().all(|side| side <= cap)) {
                            ui.painter().image(texture.id(), thumbnail, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(thumbnail, 1.0, crate::theme::pdf_page(ui));
                            ui.painter().text(
                                thumbnail.center(),
                                Align2::CENTER_CENTER,
                                "…",
                                FontId::proportional(crate::theme::text::TITLE),
                                crate::theme::pdf_page_text(ui),
                            );
                            self.paint_render_failure(ui, thumbnail, key, cap);
                        }
                        let selected = self.current_page == index + 1;
                        let color = if selected { crate::theme::pdf_sync_stroke(ui) } else { crate::theme::pdf_page_border(ui) };
                        ui.painter().rect_stroke(thumbnail, 1.0, Stroke::new(if selected { 2.0 } else { 1.0 }, color), StrokeKind::Outside);
                        ui.painter().text(
                            pos2(rect.center().x, thumbnail.bottom() + 3.0),
                            Align2::CENTER_TOP,
                            (index + 1).to_string(),
                            FontId::proportional(crate::theme::text::MICRO),
                            crate::theme::pdf_page_number(ui),
                        );
                    }
                    if response.clicked() {
                        self.scroll_to = Some(index + 1);
                    }
                }
            });
        });
    }

    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_focus = true;
    }

    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_focus = false;
        self.query.clear();
        self.matches.clear();
        self.current_match = 0;
        self.search_limited = false;
    }

    pub fn toggle_invert(&mut self) {
        self.invert = !self.invert;
        self.textures.clear();
        self.texture_order.clear();
        self.thumbnails.clear();
        self.thumbnail_order.clear();
        self.revoke_rasters(false);
    }

    pub fn go_to_page(&mut self, page: usize) {
        if self.pages.is_empty() {
            return;
        }
        self.current_page = page.clamp(1, self.pages.len());
        self.scroll_to = Some(self.current_page);
    }

    fn parse_zoom(text: &str) -> Option<f32> {
        let value = text.trim();
        let percent: f32 = value.strip_suffix('%').unwrap_or(value).trim().replace(',', ".").parse().ok()?;
        (25.0..=400.0).contains(&percent).then_some(percent / 100.0)
    }

    /// The zoom popup is the first owner of Escape while it is open. Return
    /// whether it cancelled so the separate PDF Find strip does not also close
    /// on the toolkit's same-pass Escape report.
    pub fn toolbar(&mut self, ui: &mut Ui, escape_enabled: bool, annotation_allowed: bool) -> bool {
        self.drain(ui.ctx());
        let mut zoom_cancelled = false;
        ui.horizontal(|ui| {
            let compact = ui.available_width() < 384.0;
            if !compact && let Some(text) = self.selected_text() {
                let (kind, density) = (crate::components::Kind::Secondary, crate::components::Density::Compact);
                let copy = crate::components::button_with(ui, crate::i18n::t("Copy text"), kind, None, density, true);
                copy.response.clone().on_hover_text(crate::i18n::t("Copy selected PDF text"));
                if copy.clicked() {
                    ui.ctx().copy_text(text);
                }
            }
            let annotate_label = if self.annotate { crate::i18n::t("Annotating PDF") } else { crate::i18n::t("Annotate PDF") };
            let annotate_kind = if self.annotate { crate::components::Kind::Primary } else { crate::components::Kind::Secondary };
            if !compact
                && crate::components::button_with(
                    ui,
                    annotate_label,
                    annotate_kind,
                    None,
                    crate::components::Density::Compact,
                    self.page_count() > 0 && !self.loading && annotation_allowed,
                )
                .clicked()
            {
                self.toggle_annotate();
            }
            if self.loading {
                crate::components::spinner(ui);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let zoom_text = format!("{:.0}%", self.zoom * 100.0);
                let zoom = crate::components::menu_button(ui, &zoom_text, Some("400%"));
                zoom.response.clone().on_hover_text(crate::i18n::t("Zoom"));
                let loaded = self.page_count() > 0;
                if zoom.clicked() {
                    self.zoom_input = zoom_text.clone();
                }
                let popup_id = egui::Popup::default_response_id(&zoom.response);
                zoom_cancelled = escape_enabled
                    && egui::Popup::is_id_open(ui.ctx(), popup_id)
                    && (crate::widgets::escape_pressed(ui) || pho_ui::runtime::keys::escape_mods(ui.ctx()).is_some());
                let mut menu = crate::components::menu_for(&zoom);
                if zoom_cancelled {
                    // Only the popup that owned the Escape returns focus. An
                    // outside click or choosing a row still uses egui's normal
                    // dismissal/activation path.
                    menu = menu.open_memory(Some(egui::SetOpenCommand::Bool(false)));
                }
                menu.align(egui::RectAlign::BOTTOM_END).width(280.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    // Override the Area's broad default width. Measure the
                    // localized rows using their actual menu font/columns
                    // and reserve the scrollbar instead of clipping them
                    // when the final presets need a scroll viewport.
                    let menu_width = Self::zoom_menu_row_width(ui) + ui.spacing().scroll.allocated_width().ceil() + 2.0;
                    ui.set_width(menu_width);
                    let menu_height = (ui.ctx().content_rect().height() - 3.0 * crate::theme::size::TOOLBAR).max(96.0);
                    ScrollArea::vertical()
                        .id_salt("pdf-zoom-menu-scroll")
                        .max_width(menu_width)
                        .max_height(menu_height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if loaded {
                                let field = crate::components::field(
                                    ui,
                                    crate::i18n::t("Zoom percentage"),
                                    &mut self.zoom_input,
                                    crate::components::FieldOptions { width: Some(180.0), ..Default::default() },
                                );
                                if let Some(scale) = Self::parse_zoom(&self.zoom_input) {
                                    if field.submitted {
                                        self.set_zoom(scale);
                                        ui.close();
                                    }
                                } else {
                                    ui.colored_label(crate::theme::error(ui), crate::i18n::t("Enter 25–400%."));
                                }
                            }
                            if crate::components::menu_item_key(ui, crate::i18n::t("Zoom in"), &crate::components::chord("="), loaded).clicked() {
                                self.zoom_in();
                                ui.close();
                            }
                            if crate::components::menu_item_key(ui, crate::i18n::t("Zoom out"), &crate::components::chord("-"), loaded).clicked() {
                                self.zoom_out();
                                ui.close();
                            }
                            if crate::components::menu_item_key(ui, crate::i18n::t("Fit width"), &crate::components::chord("0"), loaded).clicked() {
                                self.fit_width();
                                ui.close();
                            }
                            for (label, width) in [(crate::i18n::t("Fit height"), false), (crate::i18n::t("Fit page"), true)] {
                                if crate::components::menu_item(ui, label, loaded).clicked() {
                                    self.fit_width = width;
                                    self.fit_height = true;
                                    self.center_after_zoom = true;
                                    self.scroll_to = Some(self.current_page);
                                    ui.close();
                                }
                            }
                            if compact && loaded {
                                if crate::components::menu_item(ui, annotate_label, !self.loading && annotation_allowed).clicked() {
                                    self.toggle_annotate();
                                    ui.close();
                                }
                                if let Some(text) = self.selected_text()
                                    && crate::components::menu_item(ui, crate::i18n::t("Copy text"), true).clicked()
                                {
                                    ui.ctx().copy_text(text);
                                    ui.close();
                                }
                            }
                            crate::components::menu_separator(ui);
                            // The view options, here too: the bar shows them only when the pane is wide enough.
                            let count = self.page_count();
                            if count > 1 {
                                let mut thumbnails = self.show_thumbnails;
                                if crate::components::menu_check(ui, &mut thumbnails, crate::i18n::t("Page thumbnails")) {
                                    self.show_thumbnails = thumbnails;
                                    ui.close();
                                }
                            }
                            let mut invert = self.invert;
                            if crate::components::menu_check(ui, &mut invert, crate::i18n::t("Invert PDF preview colors")) {
                                self.toggle_invert();
                                ui.close();
                            }
                            if count > 1 {
                                crate::components::menu_separator(ui);
                                if crate::components::menu_item(ui, crate::i18n::t("Previous page"), true).clicked() {
                                    self.previous_page();
                                    ui.close();
                                }
                                if crate::components::menu_item(ui, crate::i18n::t("Next page"), true).clicked() {
                                    self.next_page();
                                    ui.close();
                                }
                            }
                            crate::components::menu_separator(ui);
                            if loaded {
                                for percent in [50, 75, 100, 125, 150, 200, 400] {
                                    let selected = !self.fit_height && !self.fit_width && (self.zoom * 100.0 - percent as f32).abs() < 0.5;
                                    if crate::components::menu_radio(ui, &format!("{percent}%"), selected).clicked() {
                                        self.set_zoom(percent as f32 / 100.0);
                                        ui.close();
                                    }
                                }
                            }
                        });
                });
                if zoom_cancelled {
                    pho_ui::runtime::focus::request(ui.ctx(), pho_ui::runtime::focus::FocusTarget::Id(zoom.response.id));
                    ui.ctx().request_repaint();
                }
                // As Overleaf's PDF bar, right to left from the zoom menu: [Invert] [Previous Next]
                // [page / N] [Zoom out, Zoom in] [zoom ▾]; 4 points inside a group, 8 between
                // groups. Prioritize the page box; the other groups show in this order while
                // they fit (zoom buttons, then page buttons, then invert), and the zoom menu holds
                // them all for a narrow pane.
                let count = self.page_count();
                ui.spacing_mut().item_spacing.x = crate::theme::spacing::XS;
                let pair = ICON * 2.0 + crate::theme::spacing::XS * 2.0 + crate::theme::spacing::SM;
                let page_box = if count > 0 { PAGE_GROUP } else { 0.0 };
                let fits = |ui: &Ui, width: f32, reserve: f32| ui.available_width() >= width + reserve;
                let zoom_buttons = count > 0 && fits(ui, pair, page_box);
                if zoom_buttons {
                    ui.add_space(crate::theme::spacing::XS);
                    if crate::icons::icon_button(ui, crate::icons::PLUS, crate::i18n::t("Zoom in")).clicked() {
                        self.zoom_in();
                    }
                    if crate::icons::icon_button(ui, crate::icons::MINUS, crate::i18n::t("Zoom out")).clicked() {
                        self.zoom_out();
                    }
                }
                if count > 0 && ui.available_width() >= PAGE_GROUP {
                    ui.add_space(crate::theme::spacing::SM);
                    ui.label(format!("/ {count}"));
                    // The page box, drawn here so it is exactly as tall as the buttons (24), with the
                    // controls' 4 px corners and edge. At rest the number is painted in the box's
                    // middle, on the line of "/ N"; a click opens a field over it for typing a page.
                    // (egui's framed field was 26 tall and drew its text 2 px low.)
                    let tokens = crate::theme::tokens(ui);
                    let (frame, boxed) = ui.allocate_exact_size(egui::vec2(32.0, crate::theme::size::SLIM), egui::Sense::click());
                    let field_id = ui.make_persistent_id(("pdf-page-field", self.display_generation));
                    if boxed.clicked() {
                        ui.memory_mut(|memory| memory.request_focus(field_id));
                    }
                    let editing = ui.memory(|memory| memory.has_focus(field_id));
                    let field = if editing {
                        // The field draws its row 2 px below the centre it is given; lift it so the
                        // number does not move when typing starts.
                        let place = frame.shrink2(egui::vec2(crate::theme::spacing::XS, 0.0)).translate(egui::vec2(0.0, -2.0));
                        ui.put(
                            place,
                            egui::TextEdit::singleline(&mut self.page_input)
                                .id(field_id)
                                .frame(egui::Frame::NONE)
                                .margin(egui::Margin::ZERO)
                                .align(egui::Align2::CENTER_CENTER),
                        )
                    } else {
                        let font = ui.style().text_styles.get(&egui::TextStyle::Body).cloned().unwrap_or_default();
                        ui.painter().text(frame.center(), egui::Align2::CENTER_CENTER, &self.page_input, font, tokens.text_primary);
                        boxed.on_hover_cursor(egui::CursorIcon::Text)
                    };
                    let edge = if editing { tokens.focus_ring } else { tokens.control_border };
                    ui.painter().rect_stroke(frame, crate::theme::radius::MD, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
                    field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, count > 1, crate::i18n::t("Page")));
                    if !field.has_focus() {
                        self.page_input = self.current_page.min(count).to_string();
                    } else if ui.input(|input| input.key_pressed(Key::Enter))
                        && let Ok(page) = self.page_input.trim().parse::<usize>()
                    {
                        self.go_to_page(page);
                    }
                    if fits(ui, pair, 0.0) {
                        ui.add_space(crate::theme::spacing::SM);
                        let multiple = count > 1;
                        if crate::icons::icon_button_enabled(ui, crate::icons::CHEVRON_DOWN, crate::i18n::t("Next page"), multiple).clicked() {
                            self.next_page();
                        }
                        if crate::icons::icon_button_enabled(ui, crate::icons::CHEVRON_UP, crate::i18n::t("Previous page"), multiple).clicked() {
                            self.previous_page();
                        }
                    }
                }
                if fits(ui, ICON + crate::theme::spacing::SM + crate::theme::spacing::XS, 0.0) {
                    ui.add_space(crate::theme::spacing::SM);
                    if crate::icons::icon_toggle(ui, crate::icons::CONTRAST, crate::i18n::t("Invert PDF preview colors"), self.invert).clicked() {
                        self.toggle_invert();
                    }
                }
            });
        });
        zoom_cancelled
    }

    /// Space for the widest supported localized label, mark, optional
    /// shortcut, and a clear gap between label and shortcut. Keep a modest
    /// common row width at normal size, allowing wider text at larger font
    /// sizes without changing the shared menu component.
    fn zoom_menu_row_width(ui: &Ui) -> f32 {
        let spacing = crate::theme::spacing::SM;
        let mut width = 248.0_f32;
        for (label, shortcut) in [
            ("Zoom in", Some("=")),
            ("Zoom out", Some("-")),
            ("Fit width", Some("0")),
            ("Fit height", None),
            ("Fit page", None),
            ("Annotate PDF", None),
            ("Annotating PDF", None),
            ("Copy text", None),
            ("Page thumbnails", None),
            ("Invert PDF preview colors", None),
            ("Previous page", None),
            ("Next page", None),
        ] {
            let label = egui::WidgetText::from(crate::i18n::t(label))
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body)
                .size()
                .x;
            let keys = shortcut.map_or(0.0, |key| {
                egui::WidgetText::from(egui::RichText::new(crate::components::chord(key)).small())
                    .into_galley(ui, None, f32::INFINITY, egui::TextStyle::Small)
                    .size()
                    .x
            });
            // Mark column 14 + two 8pt insets, right inset, and a
            // separate gap even where a shortcut is present.
            width = width.max((label + keys + 14.0 + 4.0 * spacing).ceil());
        }
        width
    }

    /// The existing Find strip is a separate row below Compile and the
    /// PDF controls, with the whole padded PDF pane available. Reserve the
    /// real count/navigation/close widths before allocating the field.
    pub fn search_toolbar(&mut self, ui: &mut Ui, escape_enabled: bool) {
        if !self.search_open {
            return;
        }
        use pho_ui::contract::{Bind, Props as _, Show as _, Sizing};
        let generation = self.display_generation;
        ui.push_id(("pdf-find", generation), |ui| {
            let gap = crate::theme::spacing::XS;
            let mut sample = String::new();
            let field_min = pho_ui::text::TextField::search(crate::i18n::t("Find in PDF"), Bind::bound(&mut sample))
                .submits()
                .placeholder(crate::i18n::t("in PDF"))
                .sizing(Sizing::FillWidth)
                .measure_in(ui, pho_behavior::Proposal::Min)
                .x;
            let icon =
                pho_ui::buttons::IconButton::new(pho_behavior::IconId::new(crate::icons::CLOSE)).measure_in(ui, pho_behavior::Proposal::Ideal).x;
            let font = egui::TextStyle::Body.resolve(ui.style());
            let measure = |text: String| ui.painter().layout_no_wrap(text, font.clone(), Color32::PLACEHOLDER).size().x;
            // The count can appear in the very frame in which the user
            // types. Reserve the widest possible bounded count, not the
            // previous frame's empty label; also avoid resizing the caret.
            let digit = ('0'..='9').map(|ch| measure(ch.to_string())).fold(0.0_f32, f32::max);
            let digits = MAX_PDF_SEARCH_MATCHES.to_string().len() as f32;
            let count = (digit * digits * 2.0 + measure("/+".to_owned())).ceil();
            let reserve = count + icon * 3.0 + gap * 4.0 + 2.0;
            let available = ui.available_width();
            let stacked = available < field_min + reserve;
            // Retain the previous field's preferred 200-point width; shrink
            // only to leave room for the existing controls. Below the
            // measured minimum for a single row use a wrapped second row.
            let preferred = 200.0_f32.max(field_min);
            let field_width = (if stacked { available } else { available - reserve }).min(preferred).max(1.0);
            let mut close_search = false;
            let submitted = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let search = crate::components::field(
                        ui,
                        crate::i18n::t("Find in PDF"),
                        &mut self.query,
                        crate::components::FieldOptions {
                            search: true,
                            placeholder: Some(crate::i18n::t("in PDF")),
                            width: Some(field_width),
                            focus: std::mem::take(&mut self.search_focus),
                            ..Default::default()
                        },
                    );
                    if search.changed {
                        self.search();
                    }
                    if !stacked {
                        close_search = self.search_toolbar_controls(ui, search.submitted, escape_enabled);
                    }
                    search.submitted
                })
                .inner;
            if stacked {
                close_search = ui
                    .horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        self.search_toolbar_controls(ui, submitted, escape_enabled)
                    })
                    .inner;
            }
            if close_search {
                self.close_search();
            }
        });
    }

    /// Existing search actions, in the same order and with the same guards.
    /// Semantic scopes also prevent moving rows from reusing another action's
    /// identity; the outer search scope belongs to the accepted PDF generation.
    fn search_toolbar_controls(&mut self, ui: &mut Ui, submitted: bool, escape_enabled: bool) -> bool {
        if !self.query.trim().is_empty() {
            if self.matches.is_empty() {
                ui.label("0");
            } else {
                ui.label(format!("{}/{}{}", self.current_match + 1, self.matches.len(), if self.search_limited { "+" } else { "" }));
                if ui
                    .push_id("find-previous", |ui| {
                        crate::icons::icon_button(ui, crate::icons::CHEVRON_LEFT, crate::i18n::t("Previous search match")).clicked()
                    })
                    .inner
                {
                    self.next_match(-1);
                }
                if ui
                    .push_id("find-next", |ui| {
                        crate::icons::icon_button(ui, crate::icons::CHEVRON_RIGHT, crate::i18n::t("Next search match")).clicked()
                    })
                    .inner
                {
                    self.next_match(1);
                }
            }
            if submitted {
                self.next_match(if ui.input(|input| input.modifiers.shift) { -1 } else { 1 });
            }
        }
        let escape = escape_enabled && (crate::widgets::escape_pressed(ui) || pho_ui::runtime::keys::escape_mods(ui.ctx()).is_some());
        ui.push_id("find-close", |ui| crate::icons::icon_button(ui, crate::icons::CLOSE, crate::i18n::t("Close PDF search")).clicked()).inner
            || escape
    }

    /// Draws only the current page fitted into the presenter viewport, with optional notes and
    /// overlay counter; used by the separate presenter window instead of the scrollable pane.
    pub fn present(&mut self, ui: &mut Ui, notes: Option<&str>, overlay: Option<(u32, u32)>) {
        self.drain(ui.ctx());
        let tokens = crate::theme::tokens(ui);
        ui.painter().rect_filled(ui.max_rect(), 0.0, tokens.canvas);
        if let Some(error) = &self.load_error {
            ui.colored_label(crate::theme::error(ui), error);
            return;
        }
        if self.pages.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(if self.loading {
                    crate::i18n::t("Rendering preview…")
                } else {
                    crate::i18n::t("No PDF yet. Compile the project to see the preview.")
                });
            });
            return;
        }
        let retired = self.renderer_retired();
        if let Some(error) = &retired {
            ui.colored_label(crate::theme::error(ui), error);
        }
        let retired = retired.is_some();
        let page_index = self.current_page.saturating_sub(1).min(self.pages.len() - 1);
        let page_size = self.pages[page_index];
        let ppp = ui.ctx().pixels_per_point();
        let full = ui.available_rect_before_wrap();
        let notes_height = if notes.is_some() { 96.0_f32.min(full.height() * 0.3) } else { 0.0 };
        let area = Rect::from_min_size(full.min, vec2(full.width(), (full.height() - notes_height).max(80.0)));
        let scale = (area.width() / page_size.x).min(area.height() / page_size.y).clamp(0.05, 8.0);
        let display = page_size * scale;
        let page_rect = Rect::from_center_size(area.center(), display);
        let largest = page_size.x.max(page_size.y);
        let gpu_cap = ui.ctx().input(|input| input.max_texture_side);
        let cap = gpu_cap as f32 / largest;
        let scale_milli = ((scale * ppp).clamp(0.25, 3.0).min(cap) * 1000.0) as u32;
        let key = RenderKey { generation: self.display_generation, page: page_index, scale_milli, thumbnail: false };
        if !retired && !ui.is_sizing_pass() {
            self.offer_raster(key, gpu_cap, RenderPriority::Primary, 0.0);
        }
        ui.painter().rect_filled(page_rect.translate(vec2(0.0, 3.0)).expand(4.0), 3.0, crate::theme::shadow(90));
        if let Some(texture) = self.page_texture(page_index, scale_milli, gpu_cap, retired) {
            ui.painter().image(texture.id(), page_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            ui.painter().rect_filled(page_rect, 1.0, crate::theme::pdf_page(ui));
            self.paint_render_failure(ui, page_rect, key, gpu_cap);
        }
        ui.painter().rect_stroke(page_rect, 1.0, Stroke::new(1.0, crate::theme::pdf_page_border(ui)), StrokeKind::Inside);
        if let Some((index, count)) = overlay {
            ui.painter().text(
                pos2(full.right() - 16.0, full.top() + 16.0),
                Align2::RIGHT_TOP,
                crate::i18n::tf("Overlay {index}/{count}", &[("index", &index.to_string()), ("count", &count.to_string())]),
                FontId::proportional(crate::theme::text::BODY),
                tokens.text_secondary,
            );
        }
        if let Some(notes) = notes {
            let notes_rect = Rect::from_min_size(pos2(full.left(), area.bottom()), vec2(full.width(), notes_height));
            ui.painter().rect_filled(notes_rect, 0.0, tokens.raised);
            ui.painter().text(
                pos2(notes_rect.left() + 16.0, notes_rect.top() + 12.0),
                Align2::LEFT_TOP,
                notes,
                FontId::proportional(crate::theme::text::BODY),
                tokens.text_secondary,
            );
        }
    }

    pub fn body(&mut self, ui: &mut Ui, sync_enabled: bool) {
        // The pane draws the rule under its toolbar; a second one here doubled it.

        if let Some(error) = &self.load_error {
            ui.colored_label(crate::theme::error(ui), error);
            ui.add_space(crate::theme::spacing::XS);
        }
        // Sample once: only a frame which actually shows this cue may
        // paint an explicit retired-only previous-scale fallback.
        let retired = self.renderer_retired();
        if let Some(error) = &retired {
            ui.colored_label(crate::theme::error(ui), error);
            ui.add_space(crate::theme::spacing::XS);
        }
        let retired = retired.is_some();
        if self.pages.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(if self.loading {
                    crate::i18n::t("Rendering preview…")
                } else {
                    crate::i18n::t("No PDF yet. Compile the project to see the preview.")
                });
            });
            return;
        }

        if self.show_thumbnails && self.pages.len() > 1 {
            ui.horizontal_top(|ui| {
                self.show_thumbnail_drawer(ui, retired);
                crate::theme::vrule_full(ui);
                self.show_pages(ui, sync_enabled, retired);
            });
        } else {
            self.show_pages(ui, sync_enabled, retired);
        }
    }
    fn show_pages(&mut self, ui: &mut Ui, sync_enabled: bool, retired: bool) {
        let available_size = ui.available_size();
        if self.fit_width || self.fit_height {
            let largest = self.pages.iter().copied().fold(Vec2::splat(1.0), Vec2::max);
            let width = (ui.available_width() - 2.0 * PAGE_SIDE_MARGIN) / largest.x;
            let height = (ui.available_height() - 2.0 * PAGE_SIDE_MARGIN) / largest.y;
            let scale = if !self.fit_height {
                width
            } else if self.fit_width {
                width.min(height)
            } else {
                height
            };
            self.zoom = scale.clamp(0.25, 4.0);
        }
        let ppp = ui.ctx().pixels_per_point();
        // A page's texture may not exceed the GPU's largest side (egui panics on a bigger one); past
        // it the page renders at the largest scale that fits and is drawn stretched, a little soft.
        let largest_page_side = self.pages.iter().map(|page| page.x.max(page.y)).fold(1.0_f32, f32::max);
        let gpu_cap = ui.ctx().input(|input| input.max_texture_side);
        let texture_cap = gpu_cap as f32 / largest_page_side;
        let scale_milli = ((self.zoom * ppp).clamp(0.25, 3.0).min(texture_cap) * 1000.0) as u32;
        // Stretch the current texture while dragging instead of queuing a raster per pixel.
        let resizing = self.scale_milli != 0 && self.fit_width && ui.input(|input| input.pointer.primary_down());
        if !retired && !ui.is_sizing_pass() && !resizing && scale_milli != self.scale_milli && self.revoke_rasters(true) {
            self.scale_milli = scale_milli;
            self.textures.clear();
            self.texture_order.clear();
        }
        // If retirement raced with the healthy cue sample, keeping the
        // old cache must not silently draw a different-scale fallback in
        // this frame. The next frame with the explicit cue may stretch it.
        let render_scale = if !retired && !resizing && !ui.is_sizing_pass() { scale_milli } else { self.scale_milli };

        // Pages wider than the pane scroll sideways inside the card. A vertical-only scroll area
        // is clipped by egui only vertically, so a zoomed page spilled past the card's right edge
        // (over the gap and the window's edge), and centring it cut off its left side for good.
        let available_width = ui.available_width();
        let widest_page = self.pages.iter().map(|page| page.x * self.zoom).fold(0.0_f32, f32::max);
        let content_width = available_width.max(widest_page + 2.0 * PAGE_SIDE_MARGIN);
        let mut scroll = ScrollArea::both().id_salt("pdf-preview").auto_shrink([false, false]);
        if let Some(offset) = self.pending_offset.take() {
            scroll = scroll.vertical_scroll_offset(offset);
        } else if (self.fit_width || self.fit_height)
            && self.scroll_to.is_none()
            && let Some(layout) = self.reading_layout
            && let Some(offset) = layout.reflow_offset(&self.pages, &self.last_pages.1, self.scroll_offset, self.zoom, available_size)
        {
            // Only reflowing fitted geometry requests an offset. Explicit page
            // jumps, workspace restore/load, manual zoom and ordinary scrolling
            // keep their existing paths; a steady layout never fights scrolling.
            scroll = scroll.vertical_scroll_offset(offset);
        }
        if std::mem::take(&mut self.center_after_zoom) {
            scroll = scroll.horizontal_scroll_offset(((content_width - available_width) / 2.0).max(0.0));
        }
        let mut page_rects = Vec::with_capacity(self.pages.len());
        let mut page_ids: Vec<egui::Id> = Vec::with_capacity(self.pages.len());
        let mut runs = HashMap::new();
        self.a11y_set_selection(ui);
        // Keys on a focused page move the reading caret and select text; handled before the pages
        // are drawn, so this frame's accessibility tree already reports the new caret.
        let (last_ids, last_rects) = std::mem::take(&mut self.last_pages);
        if let Some(page) = last_ids.iter().position(|id| ui.memory(|memory| memory.has_focus(*id))) {
            self.keyboard(ui, page, &last_ids, &last_rects);
        }
        // Pages sit on the canvas layer, one step back from the toolbar above them.
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, crate::theme::tokens(ui).canvas);
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.add_space(crate::theme::spacing::XS);
            for (page_index, page_size) in self.pages.clone().into_iter().enumerate() {
                let display = vec2(page_size.x * self.zoom, page_size.y * self.zoom);
                let row_height = display.y + 22.0;
                let (rect, response) = ui.allocate_exact_size(vec2(content_width, row_height), Sense::hover());
                // From a pixel corner, so the page's texels meet screen pixels exactly.
                let page_rect = Rect::from_min_size(Rect::from_center_size(rect.center(), display).min.round_to_pixels(ppp), display);
                page_rects.push(page_rect);
                let response = ui.interact(page_rect, response.id.with(("text", self.display_generation)), Sense::click_and_drag());
                page_ids.push(response.id);
                let selection = self.a11y_selection(page_index, response.id);
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_role(egui::Role::Document);
                    node.set_label(crate::i18n::tf(
                        "Page {page} of {count}",
                        &[("page", &(page_index + 1).to_string()), ("count", &self.pages.len().to_string())],
                    ));
                    if let Some(selection) = selection {
                        node.set_text_selection(selection);
                    }
                });
                // The page's text for screen readers: each line a text run inside the page, with
                // each character's place, where it is drawn; the page reports the caret and the
                // selection in them (pages in view, and those near).
                if ui.clip_rect().intersects(rect.expand(250.0))
                    && let Some(text) = self.texts.get(page_index)
                {
                    for (index, line) in text.text_lines().into_iter().enumerate() {
                        let line_id = run_id(response.id, index);
                        runs.insert(line_id.accesskit_id(), (page_index, index));
                        ui.ctx().register_accesskit_parent(line_id, response.id);
                        let bounds = line.bounds;
                        let min = page_to_screen(page_rect, self.zoom, vec2(bounds[0], bounds[1]));
                        let max = page_to_screen(page_rect, self.zoom, vec2(bounds[2], bounds[3]));
                        let (lengths, positions, widths) = text.char_metrics(&line);
                        let zoom = self.zoom;
                        ui.ctx().accesskit_node_builder(line_id, |node| {
                            node.set_role(egui::Role::TextRun);
                            node.set_value(line.text.clone());
                            node.set_character_lengths(lengths);
                            node.set_character_positions(positions.into_iter().map(|x| x * zoom).collect::<Vec<f32>>());
                            node.set_character_widths(widths.into_iter().map(|x| x * zoom).collect::<Vec<f32>>());
                            node.set_bounds(egui::accesskit::Rect { x0: min.x.into(), y0: min.y.into(), x1: max.x.into(), y1: max.y.into() });
                        });
                    }
                }
                let visible = ui.clip_rect().intersects(rect.expand(250.0));
                let scale = render_scale;

                if visible {
                    let clip = ui.clip_rect();
                    let center = clip.center().y;
                    // Match the reading anchor's distance to paper edges.
                    // Actually visible pages outrank the retained 250pt fringe.
                    let distance = (page_rect.top() - center).max(center - page_rect.bottom()).max(0.0);
                    let priority = if clip.intersects(page_rect) {
                        if distance == 0.0 { RenderPriority::Primary } else { RenderPriority::Visible }
                    } else {
                        RenderPriority::Fringe
                    };
                    let key = RenderKey { generation: self.display_generation, page: page_index, scale_milli: scale, thumbnail: false };
                    if !retired && !ui.is_sizing_pass() {
                        self.offer_raster(key, gpu_cap, priority, distance);
                    }
                    let shadow = page_rect.translate(vec2(0.0, 2.0)).expand(3.0);
                    let alpha = if ui.visuals().dark_mode { 90 } else { 22 };
                    ui.painter().rect_filled(shadow, 3.0, crate::theme::shadow(alpha));
                    if let Some(texture) = self.page_texture(page_index, scale, gpu_cap, retired) {
                        // One texel per screen pixel: the page was rendered at this zoom and
                        // pixel density, so it is drawn at its own pixel size from a pixel corner.
                        // Stretched to the page rectangle instead (a pixel or so larger, from
                        // rounding), every pixel was resampled and the text went soft.
                        // A texture capped by the GPU's size limit is smaller than the page: stretch
                        // that one over the page instead.
                        let texels = texel_rect(page_rect.min, texture.size(), ppp);
                        let exact = (texels.width() - page_rect.width()).abs() <= 2.0;
                        ui.painter().image(
                            texture.id(),
                            if exact { texels } else { page_rect },
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        // While the page renders: a skeleton of text lines on the page, not a label.
                        ui.painter().rect_filled(page_rect, 1.0, crate::theme::pdf_page(ui));
                        paint_page_skeleton(ui, page_rect);
                        self.paint_render_failure(ui, page_rect, key, gpu_cap);
                    }
                    ui.painter().rect_stroke(page_rect, 1.0, Stroke::new(1.0, crate::theme::pdf_page_border(ui)), StrokeKind::Outside);
                    ui.painter().text(
                        pos2(page_rect.center().x, page_rect.bottom() + 5.0),
                        Align2::CENTER_TOP,
                        (page_index + 1).to_string(),
                        FontId::proportional(crate::theme::text::MICRO),
                        crate::theme::pdf_page_number(ui),
                    );
                    paint_rects(ui, page_rect, self.zoom, &self.search_rects(page_index), crate::theme::pdf_search(ui));
                    paint_rects(ui, page_rect, self.zoom, &self.current_match_rects(page_index), crate::theme::pdf_search_current(ui));
                    paint_rects(ui, page_rect, self.zoom, &self.selection_rects(page_index), crate::theme::pdf_selection(ui));
                    // With keyboard focus: the focus ring around the page, and the reading caret.
                    if ui.memory(|memory| memory.has_focus(response.id)) {
                        let ring = crate::theme::tokens(ui).focus_ring;
                        ui.painter().rect_stroke(page_rect, 1.0, Stroke::new(2.0, ring), StrokeKind::Outside);
                        if let Some(caret) = self.caret_rect(page_index)
                            && self.selection.as_ref().is_some_and(|selection| selection.collapsed)
                        {
                            let top = page_to_screen(page_rect, self.zoom, vec2(caret[0], caret[1]));
                            let bottom = page_to_screen(page_rect, self.zoom, vec2(caret[0], caret[3]));
                            ui.painter().line_segment([top, bottom], Stroke::new(1.5, ring));
                        }
                    }
                    if let Some((page, x, y)) = self.highlight
                        && page as usize == page_index + 1
                    {
                        let position = page_to_screen(page_rect, self.zoom, vec2(x, y));
                        ui.painter().circle_filled(position, 6.0, crate::theme::pdf_sync_fill(ui));
                        ui.painter().circle_stroke(position, 7.0, Stroke::new(1.5, crate::theme::pdf_sync_stroke(ui)));
                    }
                    for (index, annotation) in self.annotations.iter().enumerate().filter(|(_, annotation)| annotation.page == page_index as u32 + 1)
                    {
                        let rect = Rect::from_min_max(
                            page_to_screen(page_rect, self.zoom, vec2(annotation.x, annotation.y)),
                            page_to_screen(page_rect, self.zoom, vec2(annotation.x + annotation.width, annotation.y + annotation.height)),
                        );
                        ui.painter().rect_filled(rect, 2.0, crate::theme::pdf_sync_fill(ui));
                        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.5, crate::theme::pdf_sync_stroke(ui)), StrokeKind::Inside);
                        ui.painter().text(
                            rect.left_top() + vec2(3.0, 2.0),
                            Align2::LEFT_TOP,
                            (index + 1).to_string(),
                            FontId::proportional(crate::theme::text::MICRO),
                            crate::theme::pdf_sync_stroke(ui),
                        );
                        let note = ui.interact(rect, response.id.with(("pdf-annotation", index)), Sense::hover());
                        let label =
                            crate::i18n::tf("Annotation {number}: {text}", &[("number", &(index + 1).to_string()), ("text", &annotation.text)]);
                        note.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
                        ui.ctx().register_accesskit_parent(note.id, response.id);
                        note.on_hover_text(&annotation.text);
                    }
                    if let Some((start_page, start)) = self.annotation_start
                        && start_page == page_index
                        && let Some(pointer) = ui.input(|input| input.pointer.interact_pos())
                    {
                        let end = screen_to_page(page_rect, self.zoom, pointer);
                        let page_size = self.pages.get(page_index).copied().unwrap_or(vec2(1.0, 1.0));
                        let end = vec2(end.x.clamp(0.0, page_size.x), end.y.clamp(0.0, page_size.y));
                        let rect = Rect::from_min_max(
                            page_to_screen(page_rect, self.zoom, vec2(start.x.min(end.x), start.y.min(end.y))),
                            page_to_screen(page_rect, self.zoom, vec2(start.x.max(end.x), start.y.max(end.y))),
                        );
                        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.5, crate::theme::pdf_sync_stroke(ui)), StrokeKind::Inside);
                    }
                }

                if self.annotate
                    && response.drag_started()
                    && let Some(pointer) = response.interact_pointer_pos()
                    && page_rect.contains(pointer)
                {
                    self.annotation_start = Some((page_index, screen_to_page(page_rect, self.zoom, pointer)));
                    self.selection = None;
                    self.selection_drag = false;
                }
                if !self.annotate
                    && response.drag_started()
                    && let Some(pointer) = response.interact_pointer_pos()
                    && page_rect.contains(pointer)
                    && let Some(glyph) = self.glyph_at(page_index, screen_to_page(page_rect, self.zoom, pointer))
                {
                    let point = SelectionPoint { page: page_index, glyph };
                    self.selection = Some(PdfSelection { anchor: point, focus: point, collapsed: false });
                    self.selection_drag = true;
                }
                if !self.annotate
                    && response.clicked()
                    && let Some(pointer) = response.interact_pointer_pos()
                    && page_rect.contains(pointer)
                {
                    self.selection = None;
                    self.selection_drag = false;
                    if sync_enabled {
                        let local = screen_to_page(page_rect, self.zoom, pointer);
                        self.click = Some((page_index as u32 + 1, local.x, local.y));
                    }
                }
                if self.scroll_to == Some(page_index + 1) {
                    ui.scroll_to_rect(rect, Some(Align::Center));
                    self.scroll_to = None;
                }
            }
            ui.add_space(crate::theme::spacing::SM);
            viewport.min.y
        });
        self.scroll_offset = output.state.clamped_offset().y;
        self.reading_layout = Some(ReadingLayout {
            zoom: self.zoom,
            available_size,
            inner_rect: output.inner_rect,
            drawn_offset: output.inner,
            content_height: output.content_size.y,
        });
        self.a11y_runs = runs;
        if self.annotate {
            if ui.input(|input| input.pointer.any_released())
                && let Some((start_page, start)) = self.annotation_start.take()
                && let (Some(page_rect), Some(pointer)) = (page_rects.get(start_page), ui.input(|input| input.pointer.interact_pos()))
            {
                let end = screen_to_page(*page_rect, self.zoom, pointer);
                let page_size = self.pages.get(start_page).copied().unwrap_or(vec2(1.0, 1.0));
                let (x0, x1) = (start.x.min(end.x).max(0.0), start.x.max(end.x).min(page_size.x));
                let (y0, y1) = (start.y.min(end.y).max(0.0), start.y.max(end.y).min(page_size.y));
                if x1 - x0 > 4.0 && y1 - y0 > 4.0 {
                    self.pending_annotation = Some((start_page as u32 + 1, [x0, y0, x1, y1]));
                }
            }
        } else {
            self.annotation_start = None;
        }
        self.last_pages = (page_ids, page_rects.clone());
        if self.selection_drag {
            if let Some(pointer) = ui.input(|input| input.pointer.interact_pos())
                && let Some((page, glyph)) = self.glyph_at_screen(&page_rects, pointer)
                && let Some(selection) = self.selection.as_mut()
            {
                selection.focus = SelectionPoint { page, glyph };
            }
            if ui.input(|input| input.pointer.any_released()) {
                self.selection_drag = false;
            }
        }
        let center = output.inner_rect.center().y;
        if let Some((index, local)) = reading_point(&page_rects, center, self.zoom) {
            self.current_page = index + 1;
            self.view_anchor = Some((index as u32 + 1, local.x, local.y));
            // Bind the primary reading demand to the same measured viewport
            // center used by navigation/SyncTeX, including uneven paper sizes.
            if !retired && !ui.is_sizing_pass() && output.inner_rect.intersects(page_rects[index]) {
                let key = RenderKey { generation: self.display_generation, page: index, scale_milli: render_scale, thumbnail: false };
                self.offer_raster(key, gpu_cap, RenderPriority::Primary, 0.0);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn pdf_pages_and_thumbnails_expose_accessible_names() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut pane = PdfPane::new();
    pane.pages = vec![vec2(100.0, 120.0); 2];
    pane.texts = vec![
        PageText::from_glyphs(vec![crate::pdf_text::TextGlyph { text: "Hello".into(), rect: [4.0, 4.0, 40.0, 14.0] }]),
        PageText::from_glyphs(vec![crate::pdf_text::TextGlyph { text: "World".into(), rect: [4.0, 4.0, 40.0, 14.0] }]),
    ];
    pane.show_thumbnails = true;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 700.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        let zoom_cancelled = pane.toolbar(ui, true, true);
        pane.search_toolbar(ui, !zoom_cancelled);
        pane.begin_render_frame();
        pane.body(ui, false);
        pane.finish_render_frame(ui.ctx());
    });
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update.unwrap();
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Document && node.label() == Some("Page 1 of 2")));
    assert!(tree.nodes.iter().any(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Page 1")));
}

#[cfg(test)]
#[test]
fn search_and_selection_use_the_extracted_sample_text() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sample/hello/main.pdf");
    let Ok(bytes) = std::fs::read(&path) else { return };
    let pdf = pho_pdf::open_slice(&bytes, None).unwrap();
    let mut pane = PdfPane::new();
    pane.pages = vec![vec2(612.0, 792.0); pdf.pages().len()];
    pane.texts = pdf_text::extract(&pdf);
    pane.query = "PHO Typeset Sample".into();
    pane.search();
    assert!(!pane.matches.is_empty());
    assert_eq!(pane.matches[0].page, 0);
    pane.next_match(1);
    assert_eq!(pane.current_match, 1 % pane.matches.len());

    let page = &pane.texts[0];
    let start = page.text.find("Welcome").unwrap();
    let end = start + "Welcome".len();
    let first = page.starts.partition_point(|offset| *offset <= start) - 1;
    let last = page.starts.partition_point(|offset| *offset < end) - 1;
    pane.selection =
        Some(PdfSelection { anchor: SelectionPoint { page: 0, glyph: first }, focus: SelectionPoint { page: 0, glyph: last }, collapsed: false });
    assert!(pane.selected_text().is_some_and(|text| text.contains("Welcome")));
    assert!(!pane.selection_rects(0).is_empty());
}

#[cfg(test)]
#[test]
fn selection_can_span_pages_and_copy_with_separators() {
    let mut pane = PdfPane::new();
    pane.texts = vec![
        PageText::from_glyphs(vec![
            crate::pdf_text::TextGlyph { text: "one".into(), rect: [0.0, 0.0, 10.0, 10.0] },
            crate::pdf_text::TextGlyph { text: "two".into(), rect: [12.0, 0.0, 22.0, 10.0] },
        ]),
        PageText::from_glyphs(vec![crate::pdf_text::TextGlyph { text: "three".into(), rect: [0.0, 0.0, 15.0, 10.0] }]),
    ];
    pane.selection =
        Some(PdfSelection { anchor: SelectionPoint { page: 0, glyph: 1 }, focus: SelectionPoint { page: 1, glyph: 0 }, collapsed: false });
    assert_eq!(pane.selected_text().as_deref(), Some("two\nthree"));
    assert!(!pane.selection_rects(0).is_empty());
    assert!(!pane.selection_rects(1).is_empty());
}

#[cfg(test)]
#[test]
fn line_rects_merge_and_separate_rows() {
    let rects = merge_rects(vec![[0.0, 0.0, 5.0, 10.0], [6.0, 0.0, 12.0, 10.0], [0.0, 20.0, 5.0, 30.0]]);
    assert_eq!(rects, vec![[0.0, 0.0, 12.0, 10.0], [0.0, 20.0, 5.0, 30.0]]);
}

#[cfg(test)]
#[test]
fn workspace_pdf_view_waits_for_pages_and_clamps_page_after_load() {
    let mut pane = PdfPane::new();
    pane.restore_workspace_view((9, 1.5, false));
    assert_eq!(pane.workspace_view(), (1, 1.5, false));
    pane.pages = vec![vec2(100.0, 100.0); 3];
    pane.restore_workspace_view((9, 1.5, false));
    assert_eq!(pane.workspace_view(), (3, 1.5, false));
    pane.clear();
    assert_eq!(pane.page_count(), 0);
}

#[cfg(test)]
#[test]
fn deferred_workspace_page_keeps_zoom_and_fit_changed_before_load() {
    let ctx = crate::fonts::test_context();
    let mut app = crate::PhoTypesetApp::empty();
    app.pdf.restore_workspace_view((9, 1.5, false));
    app.workspace_pdf_pending = Some(9);
    app.pdf.zoom_in();
    app.pdf.pages = vec![vec2(100.0, 100.0); 3];
    let mut frame = eframe::Frame::_new_kittest();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| eframe::App::ui(&mut app, ui, &mut frame));
    output.textures_delta.clear();
    assert!(app.workspace_pdf_pending.is_none());
    let view = app.pdf.workspace_view();
    assert_eq!(view.0, 3);
    assert!((view.1 - 1.8).abs() < 0.001);
    assert!(!view.2);
}

#[cfg(test)]
#[test]
fn manual_zoom_validates_percent_and_disables_fitting_even_at_current_scale() {
    assert_eq!(PdfPane::parse_zoom("125%"), Some(1.25));
    assert_eq!(PdfPane::parse_zoom(" 87,5 %"), Some(0.875));
    for invalid in ["", "NaN", "inf", "24", "401%", "75%%"] {
        assert_eq!(PdfPane::parse_zoom(invalid), None);
    }
    let mut pane = PdfPane::new();
    pane.fit_height = true;
    pane.set_zoom(pane.zoom);
    assert!(!pane.fit_width && !pane.fit_height);
}

#[cfg(test)]
#[test]
fn narrow_pdf_zoom_menu_scrolls_to_the_last_preset() {
    let ctx = crate::fonts::test_context();
    ctx.enable_accesskit();
    let mut pane = PdfPane::new();
    pane.pages = vec![vec2(612.0, 792.0); 2];
    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
    let step = |pane: &mut PdfPane, events| {
        crate::fonts::pho_input(&ctx);
        let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            ui.style_mut().animation_time = 0.0;
            ui.add_space(crate::theme::size::TOOLBAR * 3.0);
            ui.allocate_ui(vec2(300.0, 36.0), |ui| pane.toolbar(ui, true, true));
        });
        output.textures_delta.clear();
        output.platform_output.accesskit_update.unwrap()
    };
    let bounds = |tree: &egui::accesskit::TreeUpdate, role, label| {
        tree.nodes.iter().find_map(|(_, node)| (node.role() == role && node.label() == Some(label)).then(|| node.bounds()).flatten())
    };
    let center = |r: egui::accesskit::Rect| pos2(((r.x0 + r.x1) / 2.0) as f32, ((r.y0 + r.y1) / 2.0) as f32);
    let pointer = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let first = step(&mut pane, vec![]);
    let zoom = center(bounds(&first, egui::Role::Button, "100%").unwrap());
    step(&mut pane, vec![egui::Event::PointerMoved(zoom), pointer(zoom, true)]);
    let mut tree = step(&mut pane, vec![pointer(zoom, false)]);
    if bounds(&tree, egui::Role::MenuItem, "Fit page").is_none() {
        tree = step(&mut pane, vec![]);
    }
    let hover = center(bounds(&tree, egui::Role::MenuItem, "Fit page").unwrap());
    let mut last = None;
    for _ in 0..12 {
        let tree = step(
            &mut pane,
            vec![
                egui::Event::PointerMoved(hover),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, -600.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                },
            ],
        );
        if let Some(r) = bounds(&tree, egui::Role::MenuItemRadio, "400%") {
            let point = center(r);
            if screen.contains(point) {
                last = Some(point);
            }
        }
    }
    let last = last.expect("the last zoom preset scrolls into the window");
    step(&mut pane, vec![egui::Event::PointerMoved(last), pointer(last, true)]);
    step(&mut pane, vec![pointer(last, false)]);
    assert_eq!(pane.zoom, 4.0);
    assert!(!pane.fit_height && !pane.fit_width);
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[cfg(test)]
#[test]
fn page_navigation_stays_within_the_document() {
    let mut pane = PdfPane::new();
    pane.pages = vec![vec2(100.0, 100.0); 3];
    pane.previous_page();
    assert_eq!(pane.current_page, 1);
    pane.next_page();
    assert_eq!((pane.current_page, pane.scroll_to), (2, Some(2)));
    pane.next_page();
    pane.next_page();
    assert_eq!(pane.current_page, 3);
    pane.previous_page();
    assert_eq!((pane.current_page, pane.scroll_to), (2, Some(2)));
}

#[cfg(test)]
#[test]
fn fitted_reflow_uses_paper_heights_fixed_gaps_and_latest_scroll_offset() {
    let pages = [vec2(100.0, 300.0), vec2(100.0, 500.0), vec2(100.0, 200.0)];
    // Actual preceding paint at zoom 1.0, with a fixed 26-point gap,
    // 17-point initial inset, the viewport beginning below a toolbar,
    // and a four-point horizontal scrollbar reservation.
    let rects = [
        Rect::from_min_size(pos2(0.0, -256.0), pages[0]),
        Rect::from_min_size(pos2(0.0, 70.0), pages[1]),
        Rect::from_min_size(pos2(0.0, 596.0), pages[2]),
    ];
    let layout = ReadingLayout {
        zoom: 1.0,
        available_size: vec2(600.0, 404.0),
        inner_rect: Rect::from_min_size(pos2(0.0, 100.0), vec2(600.0, 400.0)),
        drawn_offset: 373.0,
        content_height: 1086.0,
    };
    let (index, point) = reading_point(&rects, 300.0, 1.0).unwrap();
    assert_eq!((index, point.y), (1, 230.0));
    let small = vec2(300.0, 204.0);
    // Page 2 starts at document y=343, then at y=193 after shrinking.
    // Local paper point 230*0.5 becomes 115; viewport centre is 100.
    assert_eq!(layout.reflow_offset(&pages, &rects, 373.0, 0.5, small), Some(208.0));
    // A wheel movement after drawing added 40 old points. It contributes
    // 20 at the new zoom, rather than snapping to the earlier anchor.
    assert_eq!(layout.reflow_offset(&pages, &rects, 413.0, 0.5, small), Some(228.0));
    // Height-only changes also preserve the paper point, even at the same zoom.
    assert_eq!(layout.reflow_offset(&pages, &rects, 373.0, 1.0, small), Some(473.0));
    assert_eq!(layout.reflow_offset(&pages, &rects, 413.0, 1.0, layout.available_size), None);
    // Boundary clamping never scrolls beyond the available paper stack.
    let tall = vec2(300.0, 504.0);
    assert_eq!(layout.reflow_offset(&pages, &rects, 0.0, 0.5, tall), Some(0.0));
    assert_eq!(layout.reflow_offset(&pages, &rects, 686.0, 0.5, tall), Some(86.0));
    // Mixed-height pages: a point still on the tall page must not pick a
    // shorter neighbour simply because its centre happens to be nearer.
    let (index, point) = reading_point(&rects, 560.0, 1.0).unwrap();
    assert_eq!((index, point.y), (1, 490.0));
}

#[cfg(test)]
#[test]
fn synctex_near_the_top_stays_near_the_top_at_any_zoom() {
    for zoom in [0.5, 2.0] {
        let page = Rect::from_min_size(pos2(20.0, 30.0), vec2(200.0, 300.0) * zoom);
        let near_top = vec2(40.0, 50.0);
        let screen = page_to_screen(page, zoom, near_top);
        assert!(page.contains(screen) && screen.y < page.center().y);
        assert_eq!(screen_to_page(page, zoom, screen), near_top);
    }
}

// SyncTeX and the preview both measure downwards from the page top.
/// Grey bars where a page's text lines will be: a title, then paragraphs of lines of varied
/// length, inside the page's margins.
fn paint_page_skeleton(ui: &Ui, page: Rect) {
    let fill = crate::theme::pdf_page_text(ui).gamma_multiply(0.12);
    let margin = page.width() * 0.12;
    let line = (page.height() * 0.018).max(2.0);
    let pitch = line * 2.2;
    let mut y = page.top() + page.height() * 0.1;
    let left = page.left() + margin;
    let width = page.width() - 2.0 * margin;
    // The title, centred and short.
    ui.painter().rect_filled(Rect::from_center_size(pos2(page.center().x, y), vec2(width * 0.5, line * 1.6)), line / 2.0, fill);
    y += pitch * 2.5;
    let lengths = [1.0, 0.96, 0.99, 0.62];
    let mut index = 0;
    while y < page.bottom() - page.height() * 0.1 {
        let length = lengths[index % lengths.len()];
        ui.painter().rect_filled(Rect::from_min_size(pos2(left, y), vec2(width * length, line)), line / 2.0, fill);
        y += pitch;
        index += 1;
        if index % lengths.len() == 0 {
            y += pitch;
        }
    }
}

/// Where a page texture of `size` pixels is drawn from `min`: from the pixel corner at or before
/// `min`, exactly `size` pixels large.
fn texel_rect(min: egui::Pos2, size: [usize; 2], pixels_per_point: f32) -> Rect {
    let size = vec2(size[0] as f32, size[1] as f32) / pixels_per_point;
    Rect::from_min_size(min.round_to_pixels(pixels_per_point), size)
}

#[test]
fn a_page_texture_is_drawn_one_texel_per_pixel() {
    for ppp in [1.0, 1.25, 2.0] {
        let rect = texel_rect(pos2(822.4, 80.3), [435, 563], ppp);
        let pixels = rect.size() * ppp;
        assert!((pixels.x - 435.0).abs() < 1e-3 && (pixels.y - 563.0).abs() < 1e-3, "{ppp}: {pixels:?}");
        let corner = rect.min.to_vec2() * ppp;
        assert!((corner.x - corner.x.round()).abs() < 1e-3 && (corner.y - corner.y.round()).abs() < 1e-3, "{ppp}: {corner:?}");
    }
}

fn page_to_screen(page: Rect, zoom: f32, point: Vec2) -> egui::Pos2 {
    page.min + point * zoom
}

fn screen_to_page(page: Rect, zoom: f32, point: egui::Pos2) -> Vec2 {
    (point - page.min) / zoom
}

fn paint_rects(ui: &Ui, page: Rect, zoom: f32, rects: &[[f32; 4]], color: Color32) {
    let painter = ui.painter();
    for [left, top, right, bottom] in rects {
        let min = page.min + vec2(*left, *top) * zoom;
        let max = page.min + vec2(*right, *bottom) * zoom;
        painter.rect_filled(Rect::from_min_max(min, max), 1.0, color);
    }
}

pub(crate) fn fold(text: &str) -> (String, Vec<usize>) {
    let mut folded = String::with_capacity(text.len());
    let mut map = Vec::with_capacity(text.len() + 1);
    for (index, ch) in text.char_indices() {
        if ch == '\n' {
            folded.push(' ');
            map.push(index);
            continue;
        }
        for lower in ch.to_lowercase() {
            folded.push(lower);
            for _ in 0..lower.len_utf8() {
                map.push(index);
            }
        }
    }
    map.push(text.len());
    (folded, map)
}

fn merge_rects(mut rects: Vec<[f32; 4]>) -> Vec<[f32; 4]> {
    rects.retain(|rect| rect.iter().all(|value| value.is_finite()) && rect[2] > rect[0] && rect[3] > rect[1]);
    rects.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
    let mut merged: Vec<[f32; 4]> = Vec::with_capacity(rects.len());
    for rect in rects {
        if let Some(last) = merged.last_mut()
            && (rect[1] - last[1]).abs() <= 2.0
            && rect[0] <= last[2] + 2.0
            && rect[2] >= last[0] - 2.0
        {
            last[0] = last[0].min(rect[0]);
            last[1] = last[1].min(rect[1]);
            last[2] = last[2].max(rect[2]);
            last[3] = last[3].max(rect[3]);
            continue;
        }
        merged.push(rect);
    }
    merged
}

fn checked_raster_size(width: u32, height: u32, bytes: usize, cap: usize) -> Option<[usize; 2]> {
    let [w, h] = [usize::try_from(width).ok()?, usize::try_from(height).ok()?];
    if w == 0 || h == 0 || width > raster::MAX_SIDE || height > raster::MAX_SIDE || w > cap || h > cap {
        return None;
    }
    let pixels = u64::from(width).checked_mul(u64::from(height))?;
    if pixels > raster::MAX_PIXELS || w.checked_mul(h)?.checked_mul(4)? != bytes {
        return None;
    }
    Some([w, h])
}

fn render_ticket(document: &pho_pdf::syntax::Pdf, ticket: &RenderTicket, _mailbox: &LoadMailbox) -> Result<raster::Raster, raster::Error> {
    let page = document.pages().get(ticket.key.page).ok_or(raster::Error::InvalidPage)?;
    let scale = ticket.key.scale_milli as f32 / 1000.0;
    let options = Options { scale: [scale, scale], background: [255; 4], ..Default::default() };
    // The pinned raster contract validates its own side/area limit before
    // allocation. Also apply the originating surface's actual texture cap.
    let [w, h] = raster::dimensions(page, &options)?;
    let bytes = usize::try_from(u64::from(w) * u64::from(h)).ok().and_then(|pixels| pixels.checked_mul(4)).ok_or(raster::Error::OutputLimit)?;
    checked_raster_size(w, h, bytes, ticket.cap).ok_or(raster::Error::OutputLimit)?;
    #[cfg(test)]
    if _mailbox.fail_next_renderer.swap(false, Ordering::AcqRel) {
        return Err(raster::Error::BackendPanic);
    }
    raster::render(page, &RenderCache::new(), &Default::default(), &options)
}

fn worker(rx: Receiver<Command>, tx: SyncSender<Message>, mailbox: Arc<LoadMailbox>) {
    let mut pdf: Option<(u64, pho_pdf::syntax::Pdf)> = None;
    let mut candidate: Option<(u64, pho_pdf::syntax::Pdf)> = None;
    while !mailbox.closed.load(Ordering::Acquire) {
        let request = mailbox.request.lock().unwrap_or_else(|error| error.into_inner()).take();
        let accepted = mailbox.accepted.load(Ordering::Acquire);
        // Clear can be coalesced with Cancel before a new project's load is
        // pinned. No old project's accepted decoder remains in that case.
        if accepted == 0 {
            pdf = None;
        }
        if candidate.as_ref().is_some_and(|(generation, _)| *generation == accepted) {
            pdf = candidate.take();
        }
        match request {
            Some(LoadControl::Clear) => {
                pdf = None;
                candidate = None;
            }
            Some(LoadControl::Cancel) => candidate = None,
            Some(LoadControl::Load { generation, source }) => {
                candidate = None;
                let cancelled = || mailbox.generation.load(Ordering::Acquire) != generation;
                #[cfg(test)]
                while mailbox.pause.load(Ordering::Acquire) && !cancelled() {
                    thread::sleep(std::time::Duration::from_millis(1));
                }
                if cancelled() {
                    continue;
                }
                let file = match &source {
                    LoadSource::File(file) => Some(file.clone()),
                    #[cfg(test)]
                    LoadSource::Bytes(_) => None,
                };
                // New project or cleared pane: do not retain the old worker PDF
                // even if its Clear request was coalesced with this load.
                if accepted == 0 || pdf.as_ref().is_some_and(|(id, _)| *id != accepted) {
                    pdf = None;
                }
                let loaded = match source {
                    LoadSource::File(file) => file.read(cancelled),
                    #[cfg(test)]
                    LoadSource::Bytes(bytes) => Ok(Some(bytes)),
                };
                let mut result = LoadResult { generation, file, fingerprint: String::new(), pages: Vec::new(), texts: Vec::new(), error: None };
                match loaded {
                    Ok(Some(bytes)) if !cancelled() => {
                        result.fingerprint = crate::editor::pdf_content_fingerprint(&bytes);
                        if cancelled() {
                            continue;
                        }
                        match open_slice(&bytes, None) {
                            Ok(document) if !cancelled() => {
                                result.pages = document
                                    .pages()
                                    .iter()
                                    .map(|page| {
                                        let (width, height) = page.render_dimensions();
                                        [width.max(1.0), height.max(1.0)]
                                    })
                                    .collect();
                                // Parser/text extraction cannot be interrupted internally.
                                result.texts = pdf_text::extract(&document);
                                if cancelled() {
                                    continue;
                                }
                                if let Some(error) = result.file.as_ref().and_then(|file| file.verify().err()) {
                                    result.error = Some(error.to_string());
                                } else {
                                    candidate = Some((generation, document));
                                }
                            }
                            Ok(_) => continue,
                            Err(error) => result.error = Some(error.to_string()),
                        }
                    }
                    Ok(_) => continue,
                    Err(error) => result.error = Some(error.to_string()),
                }
                if cancelled() {
                    continue;
                }
                if tx.send(Message::Loaded(result)).is_err() {
                    break;
                }
            }
            None => {}
        }
        // At each selection, a pending load/cancel/clear wins over
        // raster work. The control lock is held only during bounded metadata
        // selection, never during parsing, rendering or sends.
        let accepted = mailbox.accepted.load(Ordering::Acquire);
        let ticket = {
            let control = mailbox.request.lock().unwrap_or_else(|error| error.into_inner());
            if control.is_some() {
                continue;
            }
            if pdf.as_ref().is_some_and(|(generation, _)| *generation == accepted) { mailbox.demand().take_next(accepted) } else { None }
        };
        if let Some(ticket) = ticket {
            let _active = ActiveRaster { mailbox: &mailbox, ticket: ticket.clone() };
            #[cfg(test)]
            mailbox.probe(RenderProbePoint::Before, &ticket);
            if !mailbox.rendering(&ticket) {
                continue;
            }
            let key = ticket.key;
            // The accepted decoder cannot be replaced on this worker
            // while one call into the renderer is active. If the local
            // invariant is unavailable, fail this exact ticket closed.
            let Some((_, document)) = pdf.as_ref().filter(|(generation, _)| *generation == key.generation) else {
                if mailbox.rendering(&ticket) {
                    mailbox.demand().fail(&ticket, "PDF decoder is unavailable".to_owned());
                }
                continue;
            };
            let result = render_ticket(document, &ticket, &mailbox);
            #[cfg(test)]
            mailbox.probe(RenderProbePoint::After, &ticket);
            if matches!(&result, Err(raster::Error::BackendPanic)) {
                // The pinned raster API requires the caller to discard the
                // parser and render cache after BackendPanic. Even an
                // obsolete ticket is fatal to that *decoder*, not the pinned
                // file or a different accepted generation.
                pdf = None;
                let retired = {
                    let mut demand = mailbox.demand();
                    if mailbox.accepted.load(Ordering::Acquire) == key.generation {
                        demand.retire_generation(key.generation, "PDF renderer failed internally. Reload the PDF preview.".to_owned());
                        true
                    } else {
                        false
                    }
                };
                if retired && tx.send(Message::RendererRetired { generation: key.generation }).is_err() {
                    break;
                }
                continue;
            }
            if !mailbox.rendering(&ticket) {
                continue;
            }
            let message = match result {
                Ok(raster) => Message::Rendered { ticket, width: raster.width, height: raster.height, rgba: raster.bytes().to_vec(), error: None },
                Err(error) => Message::Rendered {
                    ticket,
                    width: 0,
                    height: 0,
                    rgba: Vec::new(),
                    error: Some(format!("could not render page {}: {error}", key.page + 1)),
                },
            };
            if tx.send(message).is_err() {
                break;
            }
            continue;
        }
        // Wake is only a signal; if there is already eligible work, the
        // worker never needs further per-job wake messages.
        match rx.recv() {
            Ok(Command::Wake) => {}
            Ok(Command::Shutdown) | Err(_) => break,
        }
    }
}

/// The AccessKit id of line `line`'s text run on the page whose node is `page`.
fn run_id(page: egui::Id, line: usize) -> egui::Id {
    page.with(("line", line))
}

impl PdfPane {
    #[cfg(test)]
    pub(crate) fn selected_text_for_test(&self) -> Option<String> {
        self.selected_text()
    }

    /// The glyph after `point` in reading order, across pages (`None` at the end).
    fn next_glyph(&self, point: SelectionPoint) -> Option<SelectionPoint> {
        let glyphs = self.texts.get(point.page).map_or(0, |page| page.glyphs.len());
        if point.glyph + 1 < glyphs {
            return Some(SelectionPoint { page: point.page, glyph: point.glyph + 1 });
        }
        (point.page + 1..self.texts.len()).find(|page| !self.texts[*page].glyphs.is_empty()).map(|page| SelectionPoint { page, glyph: 0 })
    }

    /// The glyph before `point` in reading order, across pages (`None` at the start).
    fn previous_glyph(&self, point: SelectionPoint) -> Option<SelectionPoint> {
        if point.glyph > 0 {
            return Some(SelectionPoint { page: point.page, glyph: point.glyph - 1 });
        }
        (0..point.page)
            .rev()
            .find(|page| !self.texts[*page].glyphs.is_empty())
            .map(|page| SelectionPoint { page, glyph: self.texts[page].glyphs.len() - 1 })
    }

    /// The glyph on the line above or below `point`, nearest to it across the page (crossing to
    /// the neighbouring page at the first or last line).
    fn vertical_glyph(&self, point: SelectionPoint, down: bool) -> Option<SelectionPoint> {
        let page = self.texts.get(point.page)?;
        let lines = page.text_lines();
        let line = lines.iter().position(|line| line.glyphs.contains(&point.glyph))?;
        let x = page.glyphs.get(point.glyph).map_or(0.0, |glyph| (glyph.rect[0] + glyph.rect[2]) / 2.0);
        let nearest = |page: usize, line: &pdf_text::TextLine| {
            let glyphs = &self.texts[page].glyphs;
            line.glyphs.clone().min_by(|a, b| {
                let distance = |glyph: usize| ((glyphs[glyph].rect[0] + glyphs[glyph].rect[2]) / 2.0 - x).abs();
                distance(*a).total_cmp(&distance(*b))
            })
        };
        let target = if down { line + 1 } else { line.checked_sub(1).unwrap_or(usize::MAX) };
        if let Some(next) = lines.get(target) {
            return nearest(point.page, next).map(|glyph| SelectionPoint { page: point.page, glyph });
        }
        // Past the page's first or last line: the nearest glyph on the next or previous page's
        // first or last line.
        let pages: Vec<usize> = if down { (point.page + 1..self.texts.len()).collect() } else { (0..point.page).rev().collect() };
        let page = pages.into_iter().find(|page| !self.texts[*page].text_lines().is_empty())?;
        let lines = self.texts[page].text_lines();
        let line = if down { lines.first()? } else { lines.last()? };
        nearest(page, line).map(|glyph| SelectionPoint { page, glyph })
    }

    /// The first or last glyph of `point`'s line.
    fn line_edge(&self, point: SelectionPoint, end: bool) -> Option<SelectionPoint> {
        let line = self.texts.get(point.page)?.text_lines().into_iter().find(|line| line.glyphs.contains(&point.glyph))?;
        Some(SelectionPoint { page: point.page, glyph: if end { line.glyphs.end - 1 } else { line.glyphs.start } })
    }

    /// The caret's box (the glyph it stands before) on `page`, in page points.
    fn caret_rect(&self, page: usize) -> Option<[f32; 4]> {
        let selection = self.selection.as_ref()?;
        (selection.focus.page == page).then(|| self.texts.get(page)?.glyphs.get(selection.focus.glyph).map(|glyph| glyph.rect))?
    }

    /// Arrow keys, Home and End move the reading caret on a focused page (Shift selects), Ctrl/⌘
    /// A selects the page, Ctrl/⌘ C copies; the caret stays in view, moving focus between pages.
    fn keyboard(&mut self, ui: &mut Ui, page: usize, page_ids: &[egui::Id], page_rects: &[Rect]) {
        use egui::{Key, Modifiers};
        let first = self.texts.get(page).filter(|text| !text.glyphs.is_empty()).map(|_| SelectionPoint { page, glyph: 0 });
        let caret = self.selection.as_ref().map(|selection| selection.focus).or(first);
        let Some(caret) = caret else { return };
        let shift = ui.input(|input| input.modifiers.shift);
        let mut moved: Option<SelectionPoint> = None;
        for (key, step) in [(Key::ArrowRight, 0), (Key::ArrowLeft, 1), (Key::ArrowDown, 2), (Key::ArrowUp, 3), (Key::End, 4), (Key::Home, 5)] {
            let pressed = ui.input_mut(|input| input.consume_key(Modifiers::NONE, key) || input.consume_key(Modifiers::SHIFT, key));
            if !pressed {
                continue;
            }
            moved = match step {
                0 => self.next_glyph(caret),
                1 => self.previous_glyph(caret),
                2 => self.vertical_glyph(caret, true),
                3 => self.vertical_glyph(caret, false),
                4 => self.line_edge(caret, true),
                _ => self.line_edge(caret, false),
            }
            .or(Some(caret));
        }
        if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::A))
            && let Some(text) = self.texts.get(page).filter(|text| !text.glyphs.is_empty())
        {
            let last = text.glyphs.len() - 1;
            self.selection =
                Some(PdfSelection { anchor: SelectionPoint { page, glyph: 0 }, focus: SelectionPoint { page, glyph: last }, collapsed: false });
        }
        if ui.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::Copy)))
            && let Some(text) = self.selected_text()
        {
            ui.ctx().copy_text(text);
        }
        let Some(point) = moved else { return };
        let anchor = match &self.selection {
            Some(selection) if shift && !selection.collapsed => selection.anchor,
            _ => caret,
        };
        self.selection = Some(if shift {
            PdfSelection { anchor, focus: point, collapsed: false }
        } else {
            PdfSelection { anchor: point, focus: point, collapsed: true }
        });
        if point.page != page
            && let Some(id) = page_ids.get(point.page)
        {
            ui.memory_mut(|memory| memory.request_focus(*id));
        }
        if let (Some(rect), Some(page_rect)) = (self.caret_rect(point.page), page_rects.get(point.page)) {
            let min = page_to_screen(*page_rect, self.zoom, vec2(rect[0], rect[1]));
            let max = page_to_screen(*page_rect, self.zoom, vec2(rect[2], rect[3]));
            ui.scroll_to_rect(Rect::from_min_max(min, max).expand(24.0), None);
        }
        ui.ctx().request_repaint();
    }

    /// The selection (or caret) for the page node `page_id`, as AccessKit positions in its runs.
    fn a11y_selection(&self, page: usize, page_id: egui::Id) -> Option<egui::accesskit::TextSelection> {
        let selection = self.selection.as_ref()?;
        let text = self.texts.get(page)?;
        let lines = text.text_lines();
        let position = |point: SelectionPoint, after: bool| -> Option<egui::accesskit::TextPosition> {
            let glyph = if point.page == page {
                point.glyph
            } else if (point.page, point.glyph) < (page, 0) {
                0
            } else {
                text.glyphs.len().checked_sub(1)?
            };
            let (index, line) = lines.iter().enumerate().find(|(_, line)| line.glyphs.contains(&glyph))?;
            let mut character_index = text.char_of_glyph(line, glyph);
            if after {
                character_index += text.glyphs[glyph].text.chars().count();
            }
            Some(egui::accesskit::TextPosition { node: run_id(page_id, index).accesskit_id(), character_index })
        };
        let (first, last) = selection.ordered();
        if !selection.collapsed && (page < first.page || page > last.page) {
            return None;
        }
        if selection.collapsed {
            let caret = position(selection.focus, false)?;
            return (selection.focus.page == page).then_some(egui::accesskit::TextSelection { anchor: caret, focus: caret });
        }
        let forward = (selection.anchor.page, selection.anchor.glyph) <= (selection.focus.page, selection.focus.glyph);
        Some(egui::accesskit::TextSelection { anchor: position(selection.anchor, !forward)?, focus: position(selection.focus, forward)? })
    }

    /// A screen reader setting the selection (or placing its caret) in a page's text runs.
    fn a11y_set_selection(&mut self, ui: &Ui) {
        let requests: Vec<egui::accesskit::TextSelection> = ui.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::SetTextSelection,
                        data: Some(egui::accesskit::ActionData::SetTextSelection(selection)),
                        ..
                    }) => Some(*selection),
                    _ => None,
                })
                .collect()
        });
        for request in requests {
            let point = |position: egui::accesskit::TextPosition| -> Option<SelectionPoint> {
                let (page, line) = *self.a11y_runs.get(&position.node)?;
                let text = self.texts.get(page)?;
                let line = text.text_lines().into_iter().nth(line)?;
                let byte = line.text.char_indices().nth(position.character_index).map_or(line.text.len(), |(byte, _)| byte);
                Some(SelectionPoint { page, glyph: text.glyph_of_byte(&line, line.start + byte) })
            };
            if let (Some(anchor), Some(focus)) = (point(request.anchor), point(request.focus)) {
                self.selection = Some(PdfSelection { anchor, focus, collapsed: request.anchor == request.focus });
            }
        }
    }
}

#[test]
fn pdf_search_state_closes_and_resets_with_the_document() {
    let mut pane = PdfPane::new();
    pane.open_search();
    pane.query = "needle".into();
    pane.matches = vec![PdfMatch { page: 1, rects: vec![] }];
    pane.close_search();
    assert!(!pane.search_open);
    assert!(pane.query.is_empty() && pane.matches.is_empty());
    pane.open_search();
    pane.query = "old".into();
    pane.load(b"%PDF-1.4".to_vec());
    assert!(!pane.search_open);
    assert!(pane.query.is_empty());
}

#[test]
fn pdf_find_bar_closes_on_escape_and_resets_search() {
    let ctx = crate::fonts::test_context();
    let mut pane = PdfPane::new();
    pane.open_search();
    pane.query = "needle".into();
    pane.matches = vec![PdfMatch { page: 1, rects: vec![] }];
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 700.0));
    let escape = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    crate::fonts::pho_input(&ctx);
    let mut output = ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE), escape],
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| {
            let zoom_cancelled = pane.toolbar(ui, true, true);
            pane.search_toolbar(ui, !zoom_cancelled);
        },
    );
    output.textures_delta.clear();
    assert!(!pane.search_open);
    assert!(pane.query.is_empty() && pane.matches.is_empty());
}

#[cfg(test)]
mod fac2a_baseline_qa;

#[cfg(test)]
mod multipage_qa;

#[test]
fn pdf_preview_acceptance_clears_old_document_interactions_but_keeps_reading_preferences() {
    let mut pane = PdfPane::new();
    pane.generation = 3;
    pane.display_generation = 1;
    pane.pages = vec![vec2(200.0, 300.0); 4];
    pane.zoom = 1.25;
    pane.fit_width = false;
    pane.fit_height = false;
    pane.show_thumbnails = true;
    pane.scroll_offset = 100.0;
    pane.current_page = 4;
    pane.page_input = "4".into();
    pane.scroll_to = Some(4);
    pane.center_after_zoom = true;
    pane.search_open = true;
    pane.search_focus = true;
    pane.query = "previous page search".into();
    pane.matches = vec![PdfMatch { page: 3, rects: vec![] }];
    pane.current_match = 0;
    pane.search_limited = true;
    let point = SelectionPoint { page: 3, glyph: 2 };
    pane.selection = Some(PdfSelection { anchor: point, focus: point, collapsed: false });
    pane.selection_drag = true;
    pane.annotate = true;
    pane.annotation_start = Some((3, vec2(1.0, 2.0)));
    pane.pending_annotation = Some((4, [1.0, 2.0, 9.0, 10.0]));
    pane.a11y_runs.insert(egui::Id::unique("old-text").accesskit_id(), (3, 0));
    pane.last_pages = (vec![egui::Id::unique("old-page")], vec![Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::ZERO)]);
    pane.click = Some((4, 1.0, 2.0));
    pane.highlight = Some((4, 1.0, 2.0));
    pane.view_anchor = Some((4, 1.0, 2.0));
    pane.accept_load(LoadResult {
        generation: 3,
        file: None,
        fingerprint: "new".into(),
        pages: vec![[200.0, 300.0]],
        texts: Vec::new(),
        error: None,
    });
    assert_eq!(pane.display_generation, 3);
    assert_eq!(pane.current_page, 1);
    assert!(pane.page_input.is_empty() && pane.scroll_to.is_none() && !pane.center_after_zoom);
    assert!(!pane.search_open && !pane.search_focus && pane.query.is_empty() && pane.matches.is_empty() && !pane.search_limited);
    assert!(pane.selection.is_none() && !pane.selection_drag && pane.a11y_runs.is_empty() && pane.last_pages.0.is_empty());
    assert!(!pane.annotate && pane.annotation_start.is_none() && pane.take_annotation_draft().is_none());
    assert!(pane.click.is_none() && pane.highlight.is_none() && pane.view_anchor.is_none());
    assert_eq!(pane.zoom, 1.25);
    assert!(!pane.fit_width && !pane.fit_height && pane.show_thumbnails);
    assert_eq!(pane.pending_offset, Some(100.0));
}
