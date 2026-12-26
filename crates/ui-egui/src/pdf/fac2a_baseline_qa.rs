//! Synthetic, test-only diagnostic baseline for visible-first raster demand.
//! No compiler, native window, external PDF, file writes or timing benchmark.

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

fn body_frame(pane: &mut PdfPane, ctx: &egui::Context, size: Vec2, max_side: usize) {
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

#[derive(Debug)]
struct Request {
    generation: u64,
    page: usize,
    scale_milli: u32,
    thumbnail: bool,
}

/// Observe the actual commands emitted by the real pane geometry, with a bounded
/// channel of the same capacity. Only this frame's receiver is a test observer;
/// the decoder was genuinely accepted by the original worker.
fn observe_body(pane: &mut PdfPane, ctx: &egui::Context, size: Vec2) -> Vec<Request> {
    // No fake renderer replied to the earlier observed frame; retire its
    // undelivered requests so this frame can express its actual missing work.
    pane.pending.clear();
    pane.thumbnail_pending.clear();
    let (observer, requests) = mpsc::sync_channel(32);
    let actual_sender = std::mem::replace(&mut pane.tx, observer);
    body_frame(pane, ctx, size, 4096);
    pane.tx = actual_sender;
    let requests = requests
        .try_iter()
        .map(|command| match command {
            Command::Render { generation, page, scale_milli, thumbnail } => Request { generation, page, scale_milli, thumbnail },
            _ => panic!("only real render requests should be issued by this observed body frame"),
        })
        .collect::<Vec<_>>();
    assert!(requests.len() <= 32);
    assert!(requests.iter().all(|request| request.generation == pane.display_generation && request.page < pane.page_count()));
    requests
}

fn assert_visible_reading_request(pane: &PdfPane, requests: &[Request]) -> usize {
    let reading = pane.current_page - 1;
    let layout = pane.reading_layout.expect("actual reading geometry");
    let paper = pane.last_pages.1[reading];
    assert!(layout.inner_rect.intersects(paper), "reading page must actually intersect the viewport");
    assert!(pane.view_anchor.is_some_and(|(page, ..)| page as usize == reading + 1));
    assert!(
        requests.iter().any(|request| !request.thumbnail && request.page == reading && request.scale_milli == pane.scale_milli),
        "the actual frame must request a missing raster for its visible reading page: {requests:?}"
    );
    reading
}

#[test]
fn fac2a_baseline_visible_reading_raster_precedes_thumbnails() {
    let mut pane = accepted_pane(4, 300);
    let ctx = context();
    pane.set_zoom(1.0);
    pane.show_thumbnails = true;
    let requests = observe_body(&mut pane, &ctx, vec2(800.0, 420.0));
    let reading = assert_visible_reading_request(&pane, &requests);
    assert!(requests.iter().any(|request| request.thumbnail), "actual open drawer must request at least one missing thumbnail: {requests:?}");
    let first = requests.first().expect("actual missing work");
    assert!(!first.thumbnail && first.page == reading, "visible reading raster must precede drawer work: {requests:?}");
}

#[test]
fn fac2a_baseline_visible_reading_raster_precedes_offscreen_fringe() {
    let mut pane = accepted_pane(4, 300);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(720.0, 220.0);
    let _ = observe_body(&mut pane, &ctx, size);
    pane.go_to_page(3);
    // A deferred jump is observed in real scroll geometry on subsequent
    // frames; no sleeps or manually constructed page/clip rectangles.
    let mut requests = Vec::new();
    for _ in 0..4 {
        requests = observe_body(&mut pane, &ctx, size);
        if pane.current_page == 3 && pane.scroll_to.is_none() {
            break;
        }
    }
    assert_eq!(pane.current_page, 3, "actual page jump must settle");
    let reading = assert_visible_reading_request(&pane, &requests);
    let clip = pane.reading_layout.unwrap().inner_rect;
    assert!(
        requests.iter().any(|request| {
            !request.thumbnail
                && request.page < reading
                && !clip.intersects(pane.last_pages.1[request.page])
                && clip.expand(250.0).intersects(pane.last_pages.1[request.page])
        }),
        "the earlier paper must really be offscreen but inside the retained fringe: {requests:?}; clip={clip:?}; pages={:?}",
        pane.last_pages.1
    );
    let first = requests.first().expect("actual missing work");
    assert!(!first.thumbnail && first.page == reading, "visible center must precede earlier offscreen fringe: {requests:?}");
}

fn rendered_reply(pane: &PdfPane, expect_error: bool) -> (Message, (usize, u32), [usize; 2]) {
    let message = pane.rx.recv_timeout(WAIT).expect("real raster worker response");
    let Message::Rendered { generation, page, scale_milli, width, height, rgba, thumbnail, error } = &message else {
        panic!("expected actual raster response")
    };
    assert_eq!(*generation, pane.display_generation);
    assert_eq!(*page, pane.current_page - 1);
    assert_eq!(*scale_milli, pane.scale_milli);
    assert!(!*thumbnail && pane.pending.contains(&(*page, *scale_milli)));
    let size = [*width as usize, *height as usize];
    if expect_error {
        assert!(error.as_ref().is_some_and(|error| error.contains("output size limit")), "expected bounded renderer rejection: {error:?}");
        assert_eq!(size, [0, 0]);
        assert!(rgba.is_empty(), "rejected geometry must not allocate returned pixels");
    } else {
        assert!(error.is_none(), "{error:?}");
        assert!(size.iter().all(|side| (1..=256).contains(side)), "tiny fixture output: {size:?}");
        assert_eq!(rgba.len(), size[0] * size[1] * 4);
        let center = ((size[1] / 2) * size[0] + size[0] / 2) * 4;
        let [r, g, b, a]: [u8; 4] = rgba[center..center + 4].try_into().unwrap();
        assert!(r > 200 && g < 40 && b < 40 && a == 255, "real red synthetic page center");
    }
    let key = (*page, *scale_milli);
    (message, key, size)
}

/// Delay actual captured bounded worker messages until after a real view
/// mutation; exercise the exact existing UI drain, not a replacement handler.
fn drain_replies(pane: &mut PdfPane, ctx: &egui::Context, replies: Vec<Message>) {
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

#[test]
fn fac2a_baseline_current_wanted_raster_is_adopted() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    body_frame(&mut pane, &ctx, vec2(480.0, 320.0), 4096);
    let (reply, key, size) = rendered_reply(&pane, false);
    assert!(pane.textures.is_empty());
    drain_replies(&mut pane, &ctx, vec![reply]);
    assert_eq!(pane.textures.get(&key).map(TextureHandle::size), Some(size));
    assert!(!pane.pending.contains(&key));
    assert!(pane.error.is_none());
    assert!(pane.reading_texture_ready_for_test());
}

#[test]
fn fac2a_baseline_obsolete_zoom_reply_cannot_upload_or_remove_new_demand() {
    let mut pane = accepted_pane(1, 72);
    let ctx = context();
    pane.set_zoom(1.0);
    let size = vec2(480.0, 320.0);
    body_frame(&mut pane, &ctx, size, 4096);
    let generation = pane.display_generation;
    let (old_reply, old_key, _) = rendered_reply(&pane, false);
    // Exact actual manual zoom invalidation followed by a new body request.
    pane.zoom_in();
    assert!(!pane.pending.contains(&old_key));
    body_frame(&mut pane, &ctx, size, 4096);
    let (current_reply, current_key, current_size) = rendered_reply(&pane, false);
    assert_ne!(old_key, current_key);
    assert_eq!(pane.display_generation, generation, "same accepted document, different raster demand");
    assert!(pane.textures.is_empty());
    drain_replies(&mut pane, &ctx, vec![old_reply]);
    assert!(pane.pending.contains(&current_key), "obsolete result must not retire the actual current request");
    drain_replies(&mut pane, &ctx, vec![current_reply]);
    assert_eq!(pane.textures.get(&current_key).map(TextureHandle::size), Some(current_size), "actual new raster must remain usable");
    assert!(pane.reading_texture_ready_for_test());
    assert!(!pane.pending.contains(&current_key));
    assert!(!pane.textures.contains_key(&old_key), "obsolete same-generation zoom reply must not upload into the current demand/cache");
}

#[test]
fn fac2a_baseline_obsolete_zoom_error_cannot_poison_current_view() {
    // A short PDF with a large paper box only. The real worker rejects the
    // requested >8192 side in Craft raster::dimensions, before pixel allocation.
    let mut pane = accepted_pane(1, 4000);
    let ctx = context();
    pane.set_zoom(3.0);
    let size = vec2(480.0, 320.0);
    body_frame(&mut pane, &ctx, size, 16384);
    assert!(pane.scale_milli > 2048, "the actual old request must exceed the Craft output side cap");
    let generation = pane.display_generation;
    let (old_error, old_key, _) = rendered_reply(&pane, true);
    assert!(pane.error.is_none());
    pane.set_zoom(0.25);
    assert!(!pane.pending.contains(&old_key));
    // Observe the real *new* body request but don't allocate this larger
    // fixture's new raster: its normal positive case is tested on the tiny PDF.
    let requests = observe_body(&mut pane, &ctx, size);
    let reading = assert_visible_reading_request(&pane, &requests);
    let current_key = (reading, pane.scale_milli);
    assert_ne!(old_key, current_key);
    assert_eq!(pane.display_generation, generation);
    assert!(pane.pending.contains(&current_key));
    drain_replies(&mut pane, &ctx, vec![old_error]);
    assert!(pane.pending.contains(&current_key));
    assert!(pane.textures.is_empty());
    assert!(pane.error.is_none(), "obsolete same-generation render failure must not poison current view: {:?}", pane.error);
}
