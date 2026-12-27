//! Synthetic regressions for visible-first raster demand (including the frozen red baseline oracles).
//! No compiler, native window, user PDF or timing benchmark; checked-app fixtures write only their own temporary synthetic files.

use super::*;
use std::{io::Write as _, time::Duration};

const WAIT: Duration = Duration::from_secs(10);

fn synthetic_pdf(pages: usize, side: u32) -> Vec<u8> {
    assert!((1..=4).contains(&pages));
    assert!([72, 300, 4000].contains(&side));
    let kids = (0..pages).map(|page| format!("{} 0 R", 3 + page * 2)).collect::<Vec<_>>().join(" ");
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_owned(), format!("<< /Type /Pages /Count {pages} /Kids [{kids}] >>")];
    for page in 0..pages {
        let content = 4 + page * 2;
        let color = ["1 0 0", "0 1 0", "0 0 1", "1 1 0"][page];
        let stream = format!("q {color} rg 0 0 {side} {side} re f Q\n");
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {side} {side}] /Resources << >> /Contents {content} 0 R >>"));
        objects.push(format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()));
    }
    let mut bytes = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0];
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        writeln!(bytes, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    let start = bytes.len();
    writeln!(bytes, "xref\n0 {}\n0000000000 65535 f ", offsets.len()).unwrap();
    for offset in offsets.iter().skip(1) {
        writeln!(bytes, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(bytes, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF", offsets.len()).unwrap();
    assert!(bytes.len() < 4096);
    bytes
}

fn accepted_pane(pages: usize, side: u32) -> PdfPane {
    let mut pane = PdfPane::new();
    let bytes = synthetic_pdf(pages, side);
    let fingerprint = crate::editor::pdf_content_fingerprint(&bytes);
    pane.load(bytes);
    // A genuine worker read/parse/extraction result, not fabricated page metadata.
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("real synthetic PDF load") else {
        panic!("expected the load result before any render")
    };
    assert_eq!(result.generation, pane.generation);
    assert!(result.file.is_none() && result.error.is_none(), "{:?}", result.error);
    assert_eq!(result.fingerprint, fingerprint);
    assert_eq!(result.pages, vec![[side as f32, side as f32]; pages]);
    assert_eq!(result.texts.len(), pages);
    pane.accept_load(result);
    assert_eq!(pane.display_generation, pane.generation);
    assert_eq!(pane.page_count(), pages);
    assert!(!pane.loading && pane.textures.is_empty());
    pane
}

fn context() -> egui::Context {
    let ctx = crate::fonts::test_context();
    ctx.set_pixels_per_point(1.0);
    ctx
}

fn body_geometry(pane: &mut PdfPane, ctx: &egui::Context, size: Vec2, max_side: usize) {
    pane.begin_render_frame();
    crate::fonts::pho_input(ctx);
    let mut output = ctx.run_ui(
        egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)), max_texture_side: Some(max_side), ..Default::default() },
        |ui| {
            // Deterministic real scroll geometry, without waiting for animation.
            ui.style_mut().scroll_animation = egui::style::ScrollAnimation::none();
            pane.body(ui, false);
        },
    );
    output.textures_delta.clear();
}

fn body_frame(pane: &mut PdfPane, ctx: &egui::Context, size: Vec2, max_side: usize) {
    body_geometry(pane, ctx, size, max_side);
    pane.finish_render_frame(ctx);
}

/// One-shot test-only barrier at the actual worker's selection/return.
/// No sleeps; release on unwind so a failed assertion cannot strand it.
struct Probe {
    selected: Receiver<Arc<RenderTicket>>,
    proceed: SyncSender<()>,
}

impl Probe {
    fn install(pane: &PdfPane, point: RenderProbePoint) -> Self {
        let (selected_tx, selected) = mpsc::sync_channel(1);
        let (proceed, proceed_rx) = mpsc::sync_channel(1);
        let mut probe = pane.mailbox.render_probe.lock().unwrap();
        assert!(probe.is_none());
        *probe = Some(RenderProbe { point, selected: selected_tx, proceed: proceed_rx });
        Self { selected, proceed }
    }

    fn ticket(&self) -> Arc<RenderTicket> {
        self.selected.recv_timeout(WAIT).expect("actual worker ticket barrier")
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.proceed.try_send(());
    }
}

fn tickets(pane: &PdfPane) -> Vec<Arc<RenderTicket>> {
    pane.mailbox.demand().tickets()
}

fn has_ticket(pane: &PdfPane, ticket: &Arc<RenderTicket>) -> bool {
    tickets(pane).iter().any(|candidate| Arc::ptr_eq(candidate, ticket))
}

fn key_of(ticket: &RenderTicket) -> (usize, u32) {
    (ticket.key.page, ticket.key.scale_milli)
}

fn assert_visible_reading_request(pane: &PdfPane, requests: &[Arc<RenderTicket>]) -> usize {
    let reading = pane.current_page - 1;
    let layout = pane.reading_layout.expect("actual reading geometry");
    assert!(layout.inner_rect.intersects(pane.last_pages.1[reading]), "reading page must actually intersect the viewport");
    assert!(pane.view_anchor.is_some_and(|(page, ..)| page as usize == reading + 1));
    assert!(
        requests.iter().any(|request| !request.key.thumbnail && key_of(request) == (reading, pane.scale_milli)),
        "actual frame must request missing visible reading raster: {requests:?}"
    );
    assert!(requests.len() <= 32);
    assert!(requests.iter().all(|request| request.key.generation == pane.display_generation && request.key.page < pane.page_count()));
    reading
}

#[test]
fn fac2a_baseline_visible_reading_raster_precedes_thumbnails() {
    let mut pane = accepted_pane(4, 300);
    let ctx = context();
    pane.set_zoom(1.0);
    pane.show_thumbnails = true;
    let probe = Probe::install(&pane, RenderProbePoint::Before);
    body_frame(&mut pane, &ctx, vec2(800.0, 420.0), 4096);
    let first = probe.ticket();
    let requests = tickets(&pane);
    let reading = assert_visible_reading_request(&pane, &requests);
    assert!(requests.iter().any(|request| request.key.thumbnail), "actual open drawer requests at least one missing thumbnail: {requests:?}");
    assert!(!first.key.thumbnail && first.key.page == reading, "visible reading raster precedes drawer work: {requests:?}");
    pane.clear();
}

#[test]
fn fac2a_baseline_visible_reading_raster_precedes_offscreen_fringe() {
    let mut pane = accepted_pane(4, 300);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(720.0, 220.0);
    // Settle real scroll geometry before committing the measured frame.
    body_geometry(&mut pane, &ctx, size, 4096);
    pane.go_to_page(3);
    for _ in 0..4 {
        body_geometry(&mut pane, &ctx, size, 4096);
        if pane.current_page == 3 && pane.scroll_to.is_none() {
            break;
        }
    }
    assert_eq!(pane.current_page, 3, "actual page jump must settle");
    let probe = Probe::install(&pane, RenderProbePoint::Before);
    pane.finish_render_frame(&ctx);
    let first = probe.ticket();
    let requests = tickets(&pane);
    let reading = assert_visible_reading_request(&pane, &requests);
    let clip = pane.reading_layout.unwrap().inner_rect;
    assert!(
        requests.iter().any(|request| {
            let page = request.key.page;
            !request.key.thumbnail
                && page < reading
                && !clip.intersects(pane.last_pages.1[page])
                && clip.expand(250.0).intersects(pane.last_pages.1[page])
        }),
        "earlier paper really offscreen inside retained fringe: {requests:?}; clip={clip:?}; pages={:?}",
        pane.last_pages.1
    );
    assert!(!first.key.thumbnail && first.key.page == reading, "visible center precedes earlier offscreen fringe: {requests:?}");
    pane.clear();
}

fn rendered_reply(pane: &PdfPane, expect_error: bool) -> (Message, Arc<RenderTicket>, [usize; 2]) {
    let message = pane.rx.recv_timeout(WAIT).expect("real raster worker response");
    let Message::Rendered { ticket, width, height, rgba, error } = &message else { panic!("expected actual raster response") };
    assert_eq!(ticket.key.generation, pane.display_generation);
    assert_eq!(ticket.key.page, pane.current_page - 1);
    assert_eq!(ticket.key.scale_milli, pane.scale_milli);
    assert!(!ticket.key.thumbnail && pane.mailbox.demand().rendering(ticket));
    let size = [*width as usize, *height as usize];
    if expect_error {
        assert!(error.as_ref().is_some_and(|error| error.contains("output size limit")), "expected bounded renderer rejection: {error:?}");
        assert_eq!(size, [0, 0]);
        assert!(rgba.is_empty(), "rejected geometry returns no pixels");
    } else {
        assert!(error.is_none(), "{error:?}");
        assert!(size.iter().all(|side| (1..=256).contains(side)), "tiny fixture output: {size:?}");
        assert_eq!(rgba.len(), size[0] * size[1] * 4);
        let center = ((size[1] / 2) * size[0] + size[0] / 2) * 4;
        let [r, g, b, a]: [u8; 4] = rgba[center..center + 4].try_into().unwrap();
        assert!(r > 200 && g < 40 && b < 40 && a == 255, "real red synthetic page center");
    }
    let ticket = ticket.clone();
    (message, ticket, size)
}

/// Delay captured actual bounded worker messages until after a real view
/// mutation; exercise the exact UI drain, not a replacement handler.
pub(super) fn drain_replies(pane: &mut PdfPane, ctx: &egui::Context, replies: Vec<Message>) {
    assert!((1..=2).contains(&replies.len()));
    let (sender, receiver) = mpsc::sync_channel(2);
    let real_receiver = std::mem::replace(&mut pane.rx, receiver);
    for reply in replies {
        sender.send(reply).unwrap();
    }
    pane.drain(ctx);
    pane.rx = real_receiver;
    drop(sender);
    assert!(!pane.worker_closed);
}

fn assert_adopted(pane: &PdfPane, ticket: &Arc<RenderTicket>, size: [usize; 2]) {
    assert_eq!(pane.textures.get(&key_of(ticket)).map(TextureHandle::size), Some(size));
    assert!(!has_ticket(pane, ticket));
    assert!(pane.load_error.is_none());
    assert!(pane.renderer_retired().is_none());
    assert!(pane.reading_texture_ready_for_test());
}

#[test]
fn fac2a_baseline_current_wanted_raster_is_adopted() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reply, ticket, size) = rendered_reply(&pane, false);
    assert!(pane.textures.is_empty());
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &ticket, size);
}

#[test]
fn fac2a_baseline_obsolete_zoom_reply_cannot_upload_or_remove_new_demand() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    body_frame(&mut pane, &ctx, size, 4096);
    let generation = pane.display_generation;
    let (old_reply, old_ticket, _) = rendered_reply(&pane, false);
    pane.zoom_in();
    assert!(!has_ticket(&pane, &old_ticket));
    body_frame(&mut pane, &ctx, size, 4096);
    let (current_reply, current_ticket, current_size) = rendered_reply(&pane, false);
    assert_ne!(old_ticket.key, current_ticket.key);
    assert_eq!(pane.display_generation, generation, "same accepted document, different raster demand");
    assert!(pane.textures.is_empty());
    drain_replies(&mut pane, &ctx, vec![old_reply]);
    assert!(has_ticket(&pane, &current_ticket), "obsolete result cannot retire actual current request");
    drain_replies(&mut pane, &ctx, vec![current_reply]);
    assert_adopted(&pane, &current_ticket, current_size);
    assert!(!pane.textures.contains_key(&key_of(&old_ticket)), "obsolete same-generation zoom reply must not upload");
}

#[test]
fn fac2a_baseline_obsolete_zoom_error_cannot_poison_current_view() {
    // Short synthetic PDF, large paper box only; Craft rejects the old
    // >8192 side before pixel allocation.
    let mut pane = accepted_pane(1, 4000);
    let ctx = context();
    pane.set_zoom(3.0);
    let size = vec2(480.0, 320.0);
    body_frame(&mut pane, &ctx, size, 16384);
    assert!(pane.scale_milli > 2048);
    let generation = pane.display_generation;
    let (old_error, old_ticket, _) = rendered_reply(&pane, true);
    assert!(pane.render_failure(old_ticket.key, old_ticket.cap).is_none());
    pane.set_zoom(0.25);
    assert!(!has_ticket(&pane, &old_ticket));
    // Genuine new body demand, held before any larger raster allocation.
    let probe = Probe::install(&pane, RenderProbePoint::Before);
    body_frame(&mut pane, &ctx, size, 4096);
    let current = probe.ticket();
    assert_visible_reading_request(&pane, &tickets(&pane));
    assert_ne!(old_ticket.key, current.key);
    assert_eq!(pane.display_generation, generation);
    drain_replies(&mut pane, &ctx, vec![old_error]);
    assert!(has_ticket(&pane, &current));
    assert!(pane.textures.is_empty());
    assert!(pane.load_error.is_none() && pane.renderer_retired().is_none());
    assert!(pane.render_failure(current.key, current.cap).is_none(), "obsolete render error cannot poison current view");
    pane.clear();
}

#[test]
fn fac2a_same_key_aba_cannot_consume_new_ticket() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    body_frame(&mut pane, &ctx, size, 4096);
    let (old_reply, old, _) = rendered_reply(&pane, false);
    // An actual empty demand commit models the pane being hidden, then
    // the same accepted PDF/scale becomes visible again.
    pane.begin_render_frame();
    pane.finish_render_frame(&ctx);
    assert!(tickets(&pane).is_empty());
    body_frame(&mut pane, &ctx, size, 4096);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    assert_eq!(old.key, current.key);
    assert!(!Arc::ptr_eq(&old, &current));
    drain_replies(&mut pane, &ctx, vec![old_reply]);
    assert!(pane.textures.is_empty() && has_ticket(&pane, &current));
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_worker_rechecks_ticket_after_actual_raster_and_services_latest() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    let old_gate = Probe::install(&pane, RenderProbePoint::After);
    body_frame(&mut pane, &ctx, size, 4096);
    let old = old_gate.ticket();
    pane.begin_render_frame();
    pane.finish_render_frame(&ctx);
    let next_gate = Probe::install(&pane, RenderProbePoint::Before);
    body_frame(&mut pane, &ctx, size, 4096);
    drop(old_gate);
    let next = next_gate.ticket();
    assert_eq!(old.key, next.key);
    assert!(!Arc::ptr_eq(&old, &next));
    assert!(matches!(pane.rx.try_recv(), Err(mpsc::TryRecvError::Empty)), "obsolete completed raster was not sent");
    drop(next_gate);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    assert!(Arc::ptr_eq(&next, &current));
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_worker_load_control_precedes_remaining_retired_demand() {
    let mut pane = accepted_pane(4, 300);
    let ctx = context();
    pane.set_zoom(1.0);
    pane.show_thumbnails = true;
    let gate = Probe::install(&pane, RenderProbePoint::Before);
    body_frame(&mut pane, &ctx, vec2(800.0, 420.0), 4096);
    let obsolete = gate.ticket();
    assert!(tickets(&pane).len() > 1);
    pane.cancel_load();
    pane.load(synthetic_pdf(1, 72));
    assert!(tickets(&pane).is_empty());
    drop(gate);
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("latest actual load") else {
        panic!("obsolete queued raster preceded latest load")
    };
    assert!(result.error.is_none() && result.generation != obsolete.key.generation);
    pane.accept_load(result);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_current_render_failure_is_local_and_not_retried_each_frame() {
    let mut pane = accepted_pane(1, 4000);
    let ctx = context();
    pane.set_zoom(3.0);
    let size = vec2(480.0, 320.0);
    body_frame(&mut pane, &ctx, size, 16384);
    let (reply, failed, _) = rendered_reply(&pane, true);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert!(pane.render_failure(failed.key, failed.cap).is_some());
    assert!(pane.load_error.is_none() && pane.renderer_retired().is_none());
    assert!(!pane.mailbox.demand().pending());
    body_frame(&mut pane, &ctx, size, 16384);
    assert!(has_ticket(&pane, &failed) && !pane.mailbox.demand().pending());
    assert!(matches!(pane.rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
    pane.clear();
}

#[test]
fn fac2a_fatal_renderer_retires_only_accepted_generation_and_fresh_load_recovers() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    let generation = pane.display_generation;
    pane.mailbox.fail_next_renderer.store(true, Ordering::Release);
    body_frame(&mut pane, &ctx, size, 4096);
    let fatal = pane.rx.recv_timeout(WAIT).expect("synthetic fatal renderer outcome");
    assert!(matches!(&fatal, Message::RendererRetired { generation: failed } if *failed == generation));
    drain_replies(&mut pane, &ctx, vec![fatal]);
    assert!(pane.renderer_retired().is_some() && tickets(&pane).is_empty());
    pane.zoom_in();
    body_frame(&mut pane, &ctx, size, 4096);
    assert!(tickets(&pane).is_empty() && pane.renderer_retired().is_some());
    pane.load(synthetic_pdf(1, 72));
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("explicit fresh accepted decoder") else {
        panic!("retired decoder must not render further")
    };
    assert!(result.error.is_none() && result.generation != generation);
    pane.accept_load(result);
    assert!(pane.renderer_retired().is_none());
    body_frame(&mut pane, &ctx, size, 4096);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_stale_fatal_cannot_poison_fresh_generation() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    let gate = Probe::install(&pane, RenderProbePoint::After);
    pane.mailbox.fail_next_renderer.store(true, Ordering::Release);
    body_frame(&mut pane, &ctx, size, 4096);
    let failed = gate.ticket();
    pane.clear();
    pane.load(synthetic_pdf(1, 72));
    drop(gate);
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("fresh load after stale fatal") else {
        panic!("a retired generation's fatal result must not poison fresh load")
    };
    assert!(result.error.is_none() && result.generation != failed.key.generation);
    pane.accept_load(result);
    body_frame(&mut pane, &ctx, size, 4096);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_bounded_ranked_candidates_protect_primary_and_merge_surface_caps() {
    let mut candidates = Vec::new();
    for page in 0..100 {
        for thumbnail in [true, false] {
            let key = RenderKey { generation: 1, page, scale_milli: 1000, thumbnail };
            render_demand::offer(
                &mut candidates,
                RenderCandidate {
                    key,
                    cap: 4096,
                    priority: if thumbnail { RenderPriority::Thumbnail } else { RenderPriority::Fringe },
                    distance: page as f32,
                },
                MAX_PAGE_TEXTURES,
            );
        }
    }
    let primary = RenderKey { generation: 1, page: 99, scale_milli: 1000, thumbnail: false };
    for cap in [8192, 2048] {
        render_demand::offer(
            &mut candidates,
            RenderCandidate { key: primary, cap, priority: RenderPriority::Primary, distance: 0.0 },
            MAX_PAGE_TEXTURES,
        );
    }
    assert_eq!(candidates.len(), 32);
    assert_eq!(candidates.iter().filter(|candidate| !candidate.key.thumbnail).count(), MAX_PAGE_TEXTURES);
    assert_eq!(candidates.first().unwrap().key, primary);
    assert_eq!(candidates.first().unwrap().cap, 2048);
}

#[test]
fn fac2a_malformed_current_pixels_are_rejected_before_upload() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reply, ticket, _) = rendered_reply(&pane, false);
    // Genuine selected ticket, deliberately malformed transport shape.
    let Message::Rendered { width, height, .. } = reply else { unreachable!() };
    drain_replies(&mut pane, &ctx, vec![Message::Rendered { ticket: ticket.clone(), width, height, rgba: vec![0], error: None }]);
    assert!(pane.textures.is_empty() && !pane.mailbox.demand().pending());
    assert!(pane.render_failure(ticket.key, ticket.cap).is_some());
    assert!(pane.load_error.is_none());
}

fn checked_app() -> (tempfile::TempDir, tempfile::TempDir, crate::PhoTypesetApp, egui::Context) {
    assert!(crate::i18n::set_language("en"));
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("main.tex"), b"synthetic source only").unwrap();
    std::fs::write(root.path().join("main.pdf"), synthetic_pdf(1, 300)).unwrap();
    let ctx = context();
    ctx.enable_accesskit();
    ctx.set_embed_viewports(true);
    let mut app = crate::PhoTypesetApp::empty();
    app.session = pho_typeset_engine::Session::with_recovery(state.path().join("recovery"));
    app.autosave = false;
    app.build_on_save = false;
    assert!(app.open_project(root.path().into(), None, false));
    let loaded = app.pdf.rx.recv_timeout(WAIT).expect("actual checked-file worker load");
    assert!(matches!(&loaded, Message::Loaded(result) if result.file.is_some() && result.error.is_none()));
    drain_replies(&mut app.pdf, &ctx, vec![loaded]);
    app.poll_pdf_load(&ctx);
    assert!(app.pending_pdf_load.is_none() && app.current_pdf_key().is_some() && !app.build_trusted);
    (root, state, app, ctx)
}

fn app_frame(
    app: &mut crate::PhoTypesetApp,
    ctx: &egui::Context,
    frame: &mut eframe::Frame,
    events: Vec<egui::Event>,
) -> egui::accesskit::TreeUpdate {
    use eframe::App as _;
    crate::fonts::pho_input(ctx);
    let mut output = ctx.run_ui(
        egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))),
            max_texture_side: Some(4096),
            ..Default::default()
        },
        |ui| app.ui(ui, frame),
    );
    output.textures_delta.clear();
    output.platform_output.accesskit_update.expect("actual app AccessKit frame")
}

fn retry_button(tree: &egui::accesskit::TreeUpdate) -> Option<egui::accesskit::NodeId> {
    tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Retry PDF preview")).map(|(id, _)| *id)
}

#[test]
fn fac2a_actual_root_and_presenter_union_then_hidden_demand_retirement() {
    let (root, _state, mut app, ctx) = checked_app();
    let key = app.current_pdf_key().unwrap();
    app.pane_layout = crate::PaneLayout::Split;
    app.pdf.set_zoom(1.0);
    app.start_presenting(&ctx);
    assert!(app.presenter_open_id().is_some());
    let mut frame = eframe::Frame::_new_kittest();
    // Use the pinned panel's actual fully expanded/collapsed states,
    // not a transitional slide frame whose real reading body still runs.
    ctx.global_style_mut(|style| style.animation_time = 0.0);
    let gate = Probe::install(&app.pdf, RenderProbePoint::Before);
    let reading_node = |tree: &egui::accesskit::TreeUpdate| {
        tree.nodes.iter().find(|(_, node)| node.role() == egui::Role::Document && node.label() == Some("Page 1 of 1")).map(|(id, _)| *id)
    };
    let mut root_tree = None;
    for _ in 0..4 {
        root_tree = Some(app_frame(&mut app, &ctx, &mut frame, vec![]));
        if !tickets(&app.pdf).is_empty() {
            break;
        }
    }
    let first = gate.ticket();
    let mut requests = tickets(&app.pdf);
    // The embedded child may have an invisible first sizing pass; only the
    // actual live root+child frame can contribute both requests.
    for _ in 0..4 {
        if requests.len() == 2 && root_tree.as_ref().and_then(reading_node).is_some() {
            break;
        }
        root_tree = Some(app_frame(&mut app, &ctx, &mut frame, vec![]));
        requests = tickets(&app.pdf);
    }
    let old_reading = root_tree.as_ref().and_then(reading_node).expect("actual exposed root reading PDF document");
    let reading_scale = app.pdf.scale_milli;
    assert_eq!(requests.len(), 2, "actual root reading + immediate Presenter demand: {requests:?}");
    assert!(requests.iter().all(|ticket| !ticket.key.thumbnail && ticket.key.generation == app.pdf.display_generation));
    assert!(requests.iter().any(|ticket| ticket.key.scale_milli == reading_scale));
    assert!(requests.iter().any(|ticket| ticket.key.scale_milli != reading_scale));
    assert!(has_ticket(&app.pdf, &first));
    app.pane_layout = crate::PaneLayout::EditorOnly;
    let mut presenter_only = Vec::new();
    let mut fully_hidden = false;
    for _ in 0..4 {
        // Panel::show_collapsible runs its real body during a slide.
        // Deterministic test-local animation setting, existing real layout.
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let tree = app_frame(&mut app, &ctx, &mut frame, vec![]);
        presenter_only = tickets(&app.pdf);
        fully_hidden = reading_node(&tree).is_none() && tree.nodes.iter().all(|(id, _)| *id != old_reading);
        if presenter_only.len() == 1 && fully_hidden {
            break;
        }
    }
    assert_eq!(app.pane_layout, crate::PaneLayout::EditorOnly);
    assert!(fully_hidden, "actual root tree no longer exposes the reading document");
    assert_eq!(presenter_only.len(), 1, "actual hidden reading pane leaves only Presenter: {presenter_only:?}");
    assert_ne!(presenter_only[0].key.scale_milli, reading_scale);
    assert!(app.presenter_open_id().is_some());
    app.stop_presenting(&ctx);
    let _ = app_frame(&mut app, &ctx, &mut frame, vec![]);
    assert!(tickets(&app.pdf).is_empty() && !has_ticket(&app.pdf, &first));
    assert!(app.presenter_open_id().is_none());
    assert_eq!(app.current_pdf_key(), Some(key));
    assert!(app.can_export_preview() && !app.session.has_build_worker());
    assert_eq!(std::fs::read(root.path().join("main.pdf")).unwrap(), synthetic_pdf(1, 300));
    assert_eq!(std::fs::read(root.path().join("main.tex")).unwrap(), b"synthetic source only");
}

fn retire_checked_renderer(app: &mut crate::PhoTypesetApp, ctx: &egui::Context, frame: &mut eframe::Frame) {
    app.pane_layout = crate::PaneLayout::PdfOnly;
    app.pdf.set_zoom(1.0);
    let gate = Probe::install(&app.pdf, RenderProbePoint::After);
    app.pdf.mailbox.fail_next_renderer.store(true, Ordering::Release);
    for _ in 0..4 {
        let _ = app_frame(app, ctx, frame, vec![]);
        if !tickets(&app.pdf).is_empty() {
            break;
        }
    }
    let failed = gate.ticket();
    drop(gate);
    let fatal = app.pdf.rx.recv_timeout(WAIT).expect("synthetic typed BackendPanic retirement");
    assert!(matches!(&fatal, Message::RendererRetired { generation } if *generation == failed.key.generation));
    drain_replies(&mut app.pdf, ctx, vec![fatal]);
    assert!(app.pdf.renderer_retired().is_some() && tickets(&app.pdf).is_empty());
}

#[test]
fn fac2a_actual_explicit_checked_retry_recovers_renderer_without_file_taint() {
    let (root, _state, mut app, ctx) = checked_app();
    let original = app.current_pdf_key().unwrap();
    let freshness = app.pdf_freshness;
    let generation = app.pdf.display_generation;
    let mut frame = eframe::Frame::_new_kittest();
    retire_checked_renderer(&mut app, &ctx, &mut frame);
    assert_eq!(app.current_pdf_key().as_ref(), Some(&original));
    assert_eq!(app.pdf_freshness, freshness);
    assert!(app.can_export_preview() && !app.pdf_publication_unverified());
    // Require the enabled node from the actual latest live frame;
    // a sizing-frame or stale earlier node is not click authority.
    let mut retry = None;
    for _ in 0..4 {
        let live = app_frame(&mut app, &ctx, &mut frame, vec![]);
        retry = live
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::Role::Button && node.label() == Some("Retry PDF preview") && !node.is_disabled())
            .map(|(id, _)| *id);
        if retry.is_some() {
            break;
        }
    }
    let retry = retry.expect("actual explicit enabled Retry button in current frame");
    assert!(app.pending_pdf_load.is_none(), "retired renderer never automatically reloads");
    let _ = app_frame(
        &mut app,
        &ctx,
        &mut frame,
        vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_node: retry,
            target_tree: egui::accesskit::TreeId::ROOT,
            data: None,
        })],
    );
    assert!(app.pending_pdf_load.is_some(), "explicit Retry starts checked file load");
    let loaded = app.pdf.rx.recv_timeout(WAIT).expect("actual Retry file decode");
    assert!(matches!(&loaded, Message::Loaded(result) if result.file.is_some() && result.error.is_none()));
    drain_replies(&mut app.pdf, &ctx, vec![loaded]);
    app.poll_pdf_load(&ctx);
    assert!(app.pdf.renderer_retired().is_none() && app.pdf.display_generation != generation);
    assert_eq!(app.current_pdf_key(), Some(original));
    assert!(app.can_export_preview() && !app.session.has_build_worker());
    assert_eq!(std::fs::read(root.path().join("main.pdf")).unwrap(), synthetic_pdf(1, 300));
}

#[test]
fn fac2a_actual_publication_taint_disallows_renderer_retry() {
    let (_root, _state, mut app, ctx) = checked_app();
    let mut frame = eframe::Frame::_new_kittest();
    retire_checked_renderer(&mut app, &ctx, &mut frame);
    crate::with_pdf_publication_unverified_for_test(true, || {
        let first = app_frame(&mut app, &ctx, &mut frame, vec![]);
        let live = app_frame(&mut app, &ctx, &mut frame, vec![]);
        assert!(retry_button(&first).is_none() && retry_button(&live).is_none());
        assert!(app.pdf_load_notice.is_some() && app.current_pdf_key().is_none() && !app.can_export_preview());
        assert!(app.pending_pdf_load.is_none() && app.pdf.renderer_retired().is_some());
        assert!(!app.session.has_build_worker());
    });
}

#[test]
fn fac2a_actual_captured_prior_pdf_raster_cannot_cross_acceptance() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    body_frame(&mut pane, &ctx, size, 4096);
    let (old_reply, old, _) = rendered_reply(&pane, false);
    pane.load(synthetic_pdf(1, 72));
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("new actual accepted PDF") else { panic!("expected new load") };
    assert!(result.error.is_none() && result.generation != old.key.generation);
    pane.accept_load(result);
    body_frame(&mut pane, &ctx, size, 4096);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    assert_eq!(key_of(&old), key_of(&current));
    assert_ne!(old.key.generation, current.key.generation);
    drain_replies(&mut pane, &ctx, vec![old_reply]);
    assert!(pane.textures.is_empty() && has_ticket(&pane, &current));
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_obsolete_ticket_fatal_still_retires_same_decoder() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    let gate = Probe::install(&pane, RenderProbePoint::After);
    pane.mailbox.fail_next_renderer.store(true, Ordering::Release);
    body_frame(&mut pane, &ctx, size, 4096);
    let old = gate.ticket();
    pane.zoom_in();
    body_frame(&mut pane, &ctx, size, 4096);
    let current = tickets(&pane);
    assert_eq!(current.len(), 1);
    assert_eq!(old.key.generation, current[0].key.generation);
    assert_ne!(old.key, current[0].key);
    drop(gate);
    let fatal = pane.rx.recv_timeout(WAIT).expect("fatal still belongs to the accepted decoder");
    assert!(matches!(&fatal, Message::RendererRetired { generation } if *generation == old.key.generation));
    drain_replies(&mut pane, &ctx, vec![fatal]);
    assert!(pane.renderer_retired().is_some() && tickets(&pane).is_empty());
    assert!(!has_ticket(&pane, &current[0]));
}

#[test]
fn fac2a_pixel_shape_and_actual_surface_cap_do_not_expand_existing_bounds() {
    assert_eq!(checked_raster_size(72, 72, 72 * 72 * 4, 256), Some([72, 72]));
    assert_eq!(checked_raster_size(72, 72, 72 * 72 * 4, 64), None);
    assert_eq!(checked_raster_size(72, 72, 72 * 72 * 4 - 1, 256), None);
    assert_eq!(checked_raster_size(0, 72, 0, 256), None);
    assert_eq!(checked_raster_size(8193, 1, 8193 * 4, 16384), None);
    assert_eq!(checked_raster_size(8192, 8192, 8192 * 8192 * 4, 16384), None);
}

#[test]
fn fac2a_steady_visible_frames_keep_one_actual_worker_ticket() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    let gate = Probe::install(&pane, RenderProbePoint::Before);
    body_frame(&mut pane, &ctx, size, 4096);
    let first = gate.ticket();
    for _ in 0..5 {
        body_frame(&mut pane, &ctx, size, 4096);
        let wanted = tickets(&pane);
        assert_eq!(wanted.len(), 1);
        assert!(Arc::ptr_eq(&wanted[0], &first));
    }
    drop(gate);
    let (reply, actual, dimensions) = rendered_reply(&pane, false);
    assert!(Arc::ptr_eq(&actual, &first));
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &actual, dimensions);
}

#[test]
fn fac2a_actual_visible_cached_page_is_not_evicted_by_second_surface() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reading_reply, reading, dimensions) = rendered_reply(&pane, false);
    drain_replies(&mut pane, &ctx, vec![reading_reply]);
    assert_adopted(&pane, &reading, dimensions);
    let reading_key = key_of(&reading);
    // Saturate the existing bounded cache with harmless tiny synthetic
    // textures behind the actual visible reading page, the oldest entry.
    for scale in 1001..1001 + (MAX_PAGE_TEXTURES as u32 - 1) {
        let key = (0, scale);
        let texture = ctx.load_texture(format!("fac2-test-{scale}"), ColorImage::filled([1, 1], Color32::WHITE), TextureOptions::NEAREST);
        pane.textures.insert(key, texture);
        pane.texture_order.push_back(key);
    }
    assert_eq!(pane.textures.len(), MAX_PAGE_TEXTURES);
    assert_eq!(pane.texture_order.front(), Some(&reading_key));
    pane.begin_render_frame();
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 360.0))),
            max_texture_side: Some(4096),
            ..Default::default()
        },
        |ui| {
            ui.horizontal_top(|ui| {
                ui.allocate_ui(vec2(300.0, 320.0), |ui| pane.body(ui, false));
                ui.allocate_ui(vec2(300.0, 320.0), |ui| pane.present(ui, None, None));
            });
        },
    );
    output.textures_delta.clear();
    pane.finish_render_frame(&ctx);
    assert!(pane.protected_pages.contains(&reading_key));
    let reply = pane.rx.recv_timeout(WAIT).expect("actual second-surface raster");
    let Message::Rendered { ticket, error, .. } = &reply else { panic!("expected second-surface raster") };
    assert!(error.is_none());
    let presenter_key = key_of(ticket);
    assert_ne!(presenter_key, reading_key);
    assert!(pane.protected_pages.contains(&presenter_key));
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_eq!(pane.textures.len(), MAX_PAGE_TEXTURES);
    assert!(pane.textures.contains_key(&reading_key) && pane.textures.contains_key(&presenter_key));
    assert!(!pane.textures.contains_key(&(0, 1001)), "oldest non-wanted cached page is evicted instead");
}

#[test]
fn fac2a_load_control_wins_even_while_prior_accepted_wants_remain_eligible() {
    let mut pane = accepted_pane(4, 300);
    let ctx = context();
    pane.set_zoom(1.0);
    pane.show_thumbnails = true;
    let gate = Probe::install(&pane, RenderProbePoint::After);
    body_frame(&mut pane, &ctx, vec2(800.0, 420.0), 4096);
    let active = gate.ticket();
    assert!(tickets(&pane).len() > 1);
    // Direct load control retains the old accepted decoder until the new
    // candidate is checked/accepted. Other old wants still exist here.
    pane.load(synthetic_pdf(1, 72));
    assert!(tickets(&pane).len() > 1 && pane.mailbox.demand().rendering(&active));
    drop(gate);
    let prior = pane.rx.recv_timeout(WAIT).expect("one already-active prior raster may finish");
    assert!(matches!(&prior, Message::Rendered { ticket, error: None, .. } if Arc::ptr_eq(ticket, &active)));
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("load control before remaining eligible old rasters") else {
        panic!("another old raster ran ahead of load control")
    };
    assert!(result.error.is_none() && result.generation != active.key.generation);
    pane.accept_load(result);
    drain_replies(&mut pane, &ctx, vec![prior]);
    assert!(pane.textures.is_empty() && pane.page_count() == 1 && tickets(&pane).is_empty());
    // Other previous rasters may have been in transport before acceptance;
    // current-generation positive rendering is covered by the separate
    // control/retired-demand fixture.
    pane.clear();
}

fn paints_texture(output: &egui::FullOutput, texture: egui::TextureId) -> bool {
    fn uses(shape: &egui::Shape, texture: egui::TextureId) -> bool {
        match shape {
            egui::Shape::Mesh(mesh) => mesh.texture_id == texture,
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| uses(shape, texture)),
            _ => false,
        }
    }
    output.shapes.iter().any(|clipped| uses(&clipped.shape, texture))
}

fn surface_frame(pane: &mut PdfPane, ctx: &egui::Context, size: Vec2, presenter: bool) -> egui::FullOutput {
    crate::fonts::pho_input(ctx);
    let mut output = ctx.run_ui(
        egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)), max_texture_side: Some(4096), ..Default::default() },
        |ui| {
            pane.begin_render_frame();
            if presenter {
                pane.present(ui, None, None);
            } else {
                pane.body(ui, false);
            }
            pane.finish_render_frame(ui.ctx());
        },
    );
    output.textures_delta.clear();
    output
}

#[test]
fn fac2a_fatal_previous_same_page_pixels_survive_fit_zoom_and_presenter_only_until_invert_or_accept() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reply, old, dimensions) = rendered_reply(&pane, false);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &old, dimensions);
    let key = key_of(&old);
    let texture = pane.textures[&key].id();
    let generation = pane.display_generation;

    // A genuinely different Presenter scale fails fatally on the same
    // accepted decoder after the prior reading pixels were adopted.
    pane.mailbox.fail_next_renderer.store(true, Ordering::Release);
    let _ = surface_frame(&mut pane, &ctx, vec2(620.0, 420.0), true);
    let fatal = pane.rx.recv_timeout(WAIT).expect("actual fatal distinct-surface outcome");
    assert!(matches!(&fatal, Message::RendererRetired { generation: retired } if *retired == generation));
    drain_replies(&mut pane, &ctx, vec![fatal]);
    assert!(pane.renderer_retired().is_some() && tickets(&pane).is_empty());
    assert_eq!(pane.textures[&key].id(), texture);
    assert!(pane.page_texture(key.0, 3000, 64, true).is_none(), "retired fallback cannot exceed actual surface cap");
    assert!(pane.page_texture(key.0 + 1, 3000, 4096, true).is_none(), "retired fallback cannot use another page");
    assert!(pane.page_texture(key.0, 3000, 4096, false).is_none(), "healthy exact-scale policy never uses the retired fallback");

    // A new fitted geometry and manual zoom cannot discard the only
    // previous accepted raster or ask the retired decoder for more.
    pane.fit_width = false;
    pane.fit_height = true;
    let fitted = surface_frame(&mut pane, &ctx, vec2(580.0, 400.0), false);
    assert!(paints_texture(&fitted, texture), "actual fitted reading frame retains previous pixel texture");
    pane.zoom_in();
    let zoomed = surface_frame(&mut pane, &ctx, vec2(420.0, 260.0), false);
    assert!(paints_texture(&zoomed, texture));
    let presented = surface_frame(&mut pane, &ctx, vec2(460.0, 340.0), true);
    assert!(paints_texture(&presented, texture), "actual Presenter can paint same-page previous pixels at unavailable exact scale");
    assert_eq!(pane.display_generation, generation);
    assert!(tickets(&pane).is_empty() && pane.renderer_retired().is_some());

    // Inversion cannot paint prior-color pixels as though they were new.
    pane.toggle_invert();
    let inverted = surface_frame(&mut pane, &ctx, vec2(460.0, 340.0), true);
    assert!(pane.textures.is_empty() && !paints_texture(&inverted, texture));
    assert!(pane.renderer_retired().is_some() && tickets(&pane).is_empty());
    pane.toggle_invert();
    pane.load(synthetic_pdf(1, 72));
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("actual fresh decoder") else { panic!("expected fresh load") };
    assert!(result.error.is_none());
    pane.accept_load(result);
    assert_ne!(pane.display_generation, generation);
    assert!(pane.renderer_retired().is_none() && pane.textures.is_empty());
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_actual_discarded_pass_does_not_commit_transient_geometry() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    let gate = Probe::install(&pane, RenderProbePoint::Before);
    let mut passes = 0;
    let mut old_scale = 0;
    let mut final_scale = 0;
    crate::fonts::pho_input(&ctx);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(480.0, 320.0))),
            max_texture_side: Some(4096),
            ..Default::default()
        },
        |ui| {
            passes += 1;
            pane.begin_render_frame();
            pane.set_zoom(if passes == 1 { 1.0 } else { 1.2 });
            pane.body(ui, false);
            if passes == 1 {
                old_scale = pane.scale_milli;
                ui.ctx().request_discard("synthetic actual sizing pass");
                assert!(ui.ctx().will_discard());
            } else {
                final_scale = pane.scale_milli;
                assert!(!ui.ctx().will_discard());
            }
            pane.finish_render_frame(ui.ctx());
            if passes == 1 {
                assert!(tickets(&pane).is_empty(), "discarded geometry must never authorize a raster");
            }
        },
    );
    output.textures_delta.clear();
    assert_eq!(passes, 2);
    assert_ne!(old_scale, final_scale);
    let ticket = gate.ticket();
    assert_eq!(ticket.key.scale_milli, final_scale);
    assert_eq!(tickets(&pane).len(), 1);
    pane.clear();
}

#[test]
fn fac2a_invisible_sizing_child_offers_no_reading_or_presenter_demand() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(480.0, 320.0))),
            max_texture_side: Some(4096),
            ..Default::default()
        },
        |ui| {
            pane.begin_render_frame();
            ui.scope_builder(egui::UiBuilder::new().sizing_pass(), |ui| {
                assert!(ui.is_sizing_pass());
                pane.body(ui, false);
                pane.present(ui, None, None);
            });
            pane.finish_render_frame(ui.ctx());
        },
    );
    output.textures_delta.clear();
    assert!(tickets(&pane).is_empty());
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

#[test]
fn fac2a_old_decoder_fatal_after_new_candidate_acceptance_cannot_retire_new_decoder() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    // Hold real B's complete load report without accepting it, then let
    // the still-accepted A decoder encounter typed synthetic fatal error.
    pane.load(synthetic_pdf(1, 72));
    let Message::Loaded(next) = pane.rx.recv_timeout(WAIT).expect("actual B load report") else { panic!("expected B candidate") };
    assert!(next.error.is_none() && next.generation != pane.display_generation);
    let gate = Probe::install(&pane, RenderProbePoint::After);
    pane.mailbox.fail_next_renderer.store(true, Ordering::Release);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let old = gate.ticket();
    pane.accept_load(next);
    assert_ne!(pane.display_generation, old.key.generation);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    drop(gate);
    // Worker discards old decoder, not the now-accepted B candidate.
    let (reply, current, dimensions) = rendered_reply(&pane, false);
    assert_ne!(current.key.generation, old.key.generation);
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_adopted(&pane, &current, dimensions);
}

fn repaint_ledger(ctx: &egui::Context) -> Arc<Mutex<Vec<Duration>>> {
    let ledger = Arc::new(Mutex::new(Vec::new()));
    let observer = ledger.clone();
    // Observe every request, including those coalesced by egui. No Context
    // calls from the observer while its internal lock is held.
    ctx.set_repaint_observer(move |info| observer.lock().unwrap().push(info.delay));
    ledger
}

fn paints_retired_cue(output: &egui::FullOutput) -> bool {
    fn visible(shape: &egui::Shape, clip: Rect) -> bool {
        match shape {
            egui::Shape::Text(text) => {
                text.galley.text().contains("PDF renderer failed internally")
                    && clip.intersects(text.galley.mesh_bounds.translate(text.pos.to_vec2()))
            }
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| visible(shape, clip)),
            _ => false,
        }
    }
    output.shapes.iter().any(|clipped| visible(&clipped.shape, clipped.clip_rect))
}

#[test]
fn fac2a_fatal_between_body_and_finish_requests_one_actual_next_paint() {
    assert!(crate::i18n::set_language("en"));
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let mut gate = Some(Probe::install(&pane, RenderProbePoint::After));
    pane.mailbox.fail_next_renderer.store(true, Ordering::Release);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let ticket = gate.as_ref().unwrap().ticket();
    let ledger = repaint_ledger(&ctx);
    let mut fatal_reply = None;
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(480.0, 320.0))), ..Default::default() };
    let mut before_cue = ctx.run_ui(input(), |ui| {
        pane.begin_render_frame();
        pane.body(ui, false);
        assert!(pane.renderer_retired().is_none(), "body genuinely sampled healthy before fatal");
        assert!(!ui.ctx().will_discard());
        drop(gate.take());
        let fatal = pane.rx.recv_timeout(WAIT).expect("actual fatal between body and final commit");
        assert!(matches!(&fatal, Message::RendererRetired { generation } if *generation == ticket.key.generation));
        fatal_reply = Some(fatal);
        assert!(pane.renderer_retired().is_some() && !pane.mailbox.demand().pending());
        ledger.lock().unwrap().clear();
        pane.finish_render_frame(ui.ctx());
        assert_eq!(*ledger.lock().unwrap(), vec![Duration::ZERO], "actual final commit requests the next paint despite no wanted entries");
    });
    before_cue.textures_delta.clear();
    assert!(!paints_retired_cue(&before_cue), "healthy-sampled body did not paint a premature fatal cue");
    let mut after_cue = ctx.run_ui(input(), |ui| {
        pane.begin_render_frame();
        pane.body(ui, false);
        ledger.lock().unwrap().clear();
        pane.finish_render_frame(ui.ctx());
        assert!(ledger.lock().unwrap().is_empty(), "observed retired generation must not spin");
    });
    after_cue.textures_delta.clear();
    assert!(paints_retired_cue(&after_cue), "the actual next body paints the fatal cue");
    ledger.lock().unwrap().clear();
    drain_replies(&mut pane, &ctx, vec![fatal_reply.unwrap()]);
    assert!(ledger.lock().unwrap().is_empty(), "draining the held fatal reply does not announce the already-observed retirement twice");
}

#[test]
fn fac2a_obsolete_actual_active_call_keeps_wake_until_late_fatal_then_stops() {
    assert!(crate::i18n::set_language("en"));
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let gate = Probe::install(&pane, RenderProbePoint::After);
    pane.mailbox.fail_next_renderer.store(true, Ordering::Release);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let ticket = gate.ticket();
    let ledger = repaint_ledger(&ctx);
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(480.0, 320.0))), ..Default::default() };
    let mut hidden_output = ctx.run_ui(input(), |ui| {
        // Real final demand is empty (hidden pane), but the already
        // executing accepted-generation call has not returned.
        pane.begin_render_frame();
        ledger.lock().unwrap().clear();
        pane.finish_render_frame(ui.ctx());
        assert!(!has_ticket(&pane, &ticket) && !pane.mailbox.demand().pending());
        assert!(pane.mailbox.demand().active_for(ticket.key.generation));
        assert!(pane.renderer_retired().is_none());
        assert_eq!(*ledger.lock().unwrap(), vec![Duration::from_millis(50)], "actual obsolete activity still schedules one bounded poll");
    });
    hidden_output.textures_delta.clear();
    drop(gate);
    let fatal = pane.rx.recv_timeout(WAIT).expect("fatal after demand removal/commit");
    assert!(matches!(&fatal, Message::RendererRetired { generation } if *generation == ticket.key.generation));
    let mut next = ctx.run_ui(input(), |ui| {
        pane.begin_render_frame();
        pane.body(ui, false);
        ledger.lock().unwrap().clear();
        pane.finish_render_frame(ui.ctx());
        assert_eq!(*ledger.lock().unwrap(), vec![Duration::ZERO], "late accepted-decoder retirement is observed once");
    });
    next.textures_delta.clear();
    assert!(paints_retired_cue(&next));
    let mut settled_output = ctx.run_ui(input(), |ui| {
        pane.begin_render_frame();
        ledger.lock().unwrap().clear();
        pane.finish_render_frame(ui.ctx());
        assert!(ledger.lock().unwrap().is_empty());
    });
    settled_output.textures_delta.clear();
    ledger.lock().unwrap().clear();
    drain_replies(&mut pane, &ctx, vec![fatal]);
    assert!(ledger.lock().unwrap().is_empty(), "no recurring retired repaint");
}

// FAC2b: actual previously adopted pixels only, within one accepted PDF.
// No changed-generation reuse, disk cache, real compiler or timing claim.
fn fac2b_adopt_current(pane: &mut PdfPane, ctx: &egui::Context) -> (Arc<RenderTicket>, TextureHandle) {
    let (reply, ticket, size) = rendered_reply(pane, false);
    drain_replies(pane, ctx, vec![reply]);
    assert_adopted(pane, &ticket, size);
    assert!(tickets(pane).is_empty());
    assert!(pane.textures.len() <= MAX_PAGE_TEXTURES);
    // Retain the actual handle in this fixture so a freed texture ID could
    // not be recycled and confused with a newly allocated renderer result.
    let texture = pane.textures[&key_of(&ticket)].clone();
    (ticket, texture)
}

fn fac2b_assert_same_scale_return(
    pane: &mut PdfPane,
    ctx: &egui::Context,
    viewport: Vec2,
    first: &Arc<RenderTicket>,
    first_texture: &TextureHandle,
    second_texture: &TextureHandle,
    diagnostic: &str,
) {
    let returned = surface_frame(pane, ctx, viewport, false);
    assert_eq!(pane.display_generation, first.key.generation);
    assert_eq!(pane.scale_milli, first.key.scale_milli);
    assert_eq!(pane.current_page, first.key.page + 1);
    let cached = pane.page_texture(first.key.page, first.key.scale_milli, 4096, false).map(TextureHandle::id);
    let drew_first = paints_texture(&returned, first_texture.id());
    let drew_second = paints_texture(&returned, second_texture.id());
    let wanted = tickets(pane);
    // The known-red branch requests the same raster again. Drain the exact
    // genuine extra worker before testing the retained-handle assertion.
    if !wanted.is_empty() {
        assert_eq!(wanted.len(), 1);
        assert_eq!(wanted[0].key, first.key);
        assert!(!Arc::ptr_eq(&wanted[0], first));
        let (reply, redundant, size) = rendered_reply(pane, false);
        assert!(Arc::ptr_eq(&redundant, &wanted[0]));
        drain_replies(pane, ctx, vec![reply]);
        assert_adopted(pane, &redundant, size);
    }
    assert!(pane.textures.len() <= MAX_PAGE_TEXTURES);
    pane.clear();
    assert_eq!(cached, Some(first_texture.id()), "{diagnostic}");
    assert!(drew_first && !drew_second, "the healthy returning viewport draws only its exact previous-scale texture");
    assert!(wanted.is_empty(), "an already adopted exact texture must not request another worker raster");
}

#[test]
fn fac2b_same_generation_manual_zoom_return_reuses_adopted_texture() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    let viewport = vec2(480.0, 320.0);
    pane.set_zoom(1.0);
    let _ = surface_frame(&mut pane, &ctx, viewport, false);
    let (first, first_texture) = fac2b_adopt_current(&mut pane, &ctx);
    let steady = surface_frame(&mut pane, &ctx, viewport, false);
    assert!(paints_texture(&steady, first_texture.id()) && tickets(&pane).is_empty());
    pane.set_zoom(1.5);
    let changed = surface_frame(&mut pane, &ctx, viewport, false);
    assert_eq!(pane.display_generation, first.key.generation);
    assert_ne!(pane.scale_milli, first.key.scale_milli);
    assert!(!paints_texture(&changed, first_texture.id()), "healthy changed-scale view never stretches the old raster");
    let (second, second_texture) = fac2b_adopt_current(&mut pane, &ctx);
    assert_ne!(second.key, first.key);
    assert_ne!(second_texture.id(), first_texture.id());
    let steady = surface_frame(&mut pane, &ctx, viewport, false);
    assert!(paints_texture(&steady, second_texture.id()) && !paints_texture(&steady, first_texture.id()));
    assert!(tickets(&pane).is_empty());
    pane.set_zoom(1.0);
    fac2b_assert_same_scale_return(
        &mut pane,
        &ctx,
        viewport,
        &first,
        &first_texture,
        &second_texture,
        "FAC2b manual zoom return must retain the exact previously adopted texture",
    );
}

#[test]
fn fac2b_same_generation_fit_width_return_reuses_adopted_texture() {
    // An actual wider viewport changes its computed raster scale, without
    // invoking the manual zoom setter; keep the fixture small enough for the
    // real bounded raster helper (paper 300 pt, viewport width <=260 pt).
    let mut pane = accepted_pane(1, 300);
    let ctx = context();
    let narrow = vec2(200.0, 380.0);
    let wide = vec2(260.0, 380.0);
    pane.fit_width();
    let _ = surface_frame(&mut pane, &ctx, narrow, false);
    let (first, first_texture) = fac2b_adopt_current(&mut pane, &ctx);
    let steady = surface_frame(&mut pane, &ctx, narrow, false);
    assert!(paints_texture(&steady, first_texture.id()) && tickets(&pane).is_empty());
    let changed = surface_frame(&mut pane, &ctx, wide, false);
    assert!(pane.fit_width);
    assert_eq!(pane.display_generation, first.key.generation);
    assert_ne!(pane.scale_milli, first.key.scale_milli);
    assert!(!paints_texture(&changed, first_texture.id()), "healthy changed geometry uses no wrong-scale pixels");
    let (second, second_texture) = fac2b_adopt_current(&mut pane, &ctx);
    assert_ne!(second.key, first.key);
    assert_ne!(second_texture.id(), first_texture.id());
    let steady = surface_frame(&mut pane, &ctx, wide, false);
    assert!(paints_texture(&steady, second_texture.id()) && !paints_texture(&steady, first_texture.id()));
    assert!(tickets(&pane).is_empty());
    fac2b_assert_same_scale_return(
        &mut pane,
        &ctx,
        narrow,
        &first,
        &first_texture,
        &second_texture,
        "FAC2b fitted viewport return must retain the exact previously adopted texture",
    );
}

#[test]
fn fac2b_same_scale_hit_and_inversion_generation_invalidation_controls() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    let viewport = vec2(480.0, 320.0);
    pane.set_zoom(1.0);
    let _ = surface_frame(&mut pane, &ctx, viewport, false);
    let (first, first_texture) = fac2b_adopt_current(&mut pane, &ctx);
    let steady = surface_frame(&mut pane, &ctx, viewport, false);
    assert!(paints_texture(&steady, first_texture.id()) && tickets(&pane).is_empty());
    assert!(pane.page_texture(first.key.page, first.key.scale_milli, 1, false).is_none(), "current cap is not bypassed on a hit");

    pane.toggle_invert();
    assert!(pane.textures.is_empty() && pane.texture_order.is_empty() && pane.thumbnails.is_empty());
    let inverted = surface_frame(&mut pane, &ctx, viewport, false);
    assert!(!paints_texture(&inverted, first_texture.id()));
    let (second, second_texture) = fac2b_adopt_current(&mut pane, &ctx);
    assert_eq!(second.key, first.key);
    assert!(!Arc::ptr_eq(&second, &first));
    assert_ne!(second_texture.id(), first_texture.id());

    pane.load(synthetic_pdf(1, 72));
    let Message::Loaded(result) = pane.rx.recv_timeout(WAIT).expect("actual new accepted synthetic PDF") else {
        panic!("expected new load");
    };
    assert!(result.error.is_none());
    pane.accept_load(result);
    assert_ne!(pane.display_generation, first.key.generation);
    assert!(pane.textures.is_empty() && pane.texture_order.is_empty() && pane.thumbnails.is_empty());
    let new = surface_frame(&mut pane, &ctx, viewport, false);
    assert!(!paints_texture(&new, first_texture.id()) && !paints_texture(&new, second_texture.id()));
    let (third, _) = fac2b_adopt_current(&mut pane, &ctx);
    assert_eq!(third.key.generation, pane.display_generation);
    assert_ne!(third.key.generation, second.key.generation);
}
