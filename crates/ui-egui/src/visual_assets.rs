//! Pictures for Visual mode (UI-PLAN V2): display formulas compiled by the local TeX install, and
//! the figures `\includegraphics` names. One job runs at a time on its own thread; the editor
//! asks for what its folded blocks need and draws each picture once it is ready.
//!
//! A formula runs TeX, so it waits until the user has approved builds for the project; a figure is
//! only read (PNG, or the first page of a PDF) from inside the project folder.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::{Duration, Instant, SystemTime},
};

use egui::{ColorImage, TextureHandle, TextureId, TextureOptions, Vec2};
use pho_typeset_build::Toolchain;
use pho_typeset_engine::{
    Session,
    asset_boundary::{AssetPreviewBinding, ExactAssetContext, ExactAssetPin, ExactAssetRequest},
};

/// A picture a folded block can show.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Asset {
    /// Display math with its delimiters, as `math_preview` compiles it.
    Math(String),
    /// A path as `\includegraphics` writes it, relative to the main file's folder.
    Graphic(String),
    /// Reviewed direct ordinary source. Never resolved by the legacy path
    /// lookup or satisfied by its texture cache.
    ExactGraphic(Box<ExactAssetRequest>),
}

/// The pictures that are ready, by asset, with their size in points.
#[derive(Default)]
pub(crate) struct Ready {
    pictures: HashMap<Asset, (TextureId, Vec2)>,
    /// Bumped whenever a picture arrives, so the editor lays its blocks out again.
    pub generation: u64,
}

impl Ready {
    pub(crate) fn get(&self, asset: &Asset) -> Option<(TextureId, Vec2)> {
        self.pictures.get(asset).copied()
    }
}

#[cfg(test)]
type FakeMathSender = std::sync::mpsc::Sender<Result<ColorImage, String>>;

struct Job {
    asset: Asset,
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<ColorImage, String>>,
}

#[derive(Default)]
pub(crate) struct Assets {
    ready: Ready,
    textures: VecDeque<(Asset, TextureHandle)>,
    wanted: HashSet<Asset>,
    errors: HashMap<Asset, String>,
    /// Everything asked for: queued, running, ready or failed. Not asked twice.
    known: HashSet<Asset>,
    queue: VecDeque<Asset>,
    job: Option<Job>,
    /// The folder the current pictures belong to; a new project starts over.
    root: Option<PathBuf>,
    /// What formulas were compiled with (the preamble's macros): when it changes, formulas are
    /// made again and failed ones retried.
    math_key: u64,
    /// The modification time of each figure's file when it was read (`None`: not found), and when
    /// the files were last looked at.
    stamps: HashMap<Asset, Option<SystemTime>>,
    looked: Option<Instant>,
    exact_context: Option<ExactAssetContext>,
    // Keep selected pins through offscreen eviction for this source
    // generation; scrolling back cannot silently re-pin a replaced file.
    exact_pins: HashMap<Asset, ExactAssetPin>,
    /// A sealed post-Apply selected binding, retained even when offscreen
    /// or hidden in Code; a missing pin for this identity must not repin.
    selected_request: Option<ExactAssetRequest>,
    exact_looked: Option<Instant>,
    exact_seen: bool,
}

// ponytail: budget RGBA texture payloads, not driver overhead; profile GPU allocations before tuning.
const MAX_TEXTURE_BYTES: usize = 128 * 1024 * 1024;
/// How often figure files are looked at for changes.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// Bound descriptor retention even in a document with many nested images.
const MAX_EXACT_HANDLES: usize = 256;

/// The figure files Visual reads: PNG, JPEG and the first page of a PDF.
const READABLE: [&str; 4] = ["png", "jpg", "jpeg", "pdf"];

#[cfg(test)]
thread_local! {
    static FORBID_AGENT_ASSET_INPUTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn without_agent_asset_inputs_for_test<T>(test: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FORBID_AGENT_ASSET_INPUTS.set(false);
        }
    }
    assert!(!FORBID_AGENT_ASSET_INPUTS.replace(true));
    let _reset = Reset;
    test()
}

impl Assets {
    pub(crate) fn ready(&self) -> &Ready {
        &self.ready
    }

    /// Retire only live math work for a held source, before its next paint.
    /// Ready math textures can still serve unrelated sources; the active
    /// held editor excludes their lookup. The canceled job drains normally.
    pub(crate) fn suspend_math_view(&mut self) {
        let math = |asset: &Asset| matches!(asset, Asset::Math(_));
        self.wanted.retain(|asset| !math(asset));
        self.queue.retain(|asset| !math(asset));
        if let Some(job) = &self.job
            && math(&job.asset)
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.known.retain(|asset| !math(asset) || self.ready.pictures.contains_key(asset));
        self.errors.retain(|asset, _| !math(asset));
    }

    /// Infallible installation of a successful checked edit's sealed
    /// descriptor, before the next layout or worker can request its scope.
    pub(crate) fn install_selected_pin(&mut self, binding: AssetPreviewBinding) {
        let (request, pin, root) = binding.into_parts();
        self.set_exact_context(Some(request.context.clone()));
        self.switch_root(Some(&root));
        self.exact_pins.insert(Asset::ExactGraphic(Box::new(request.clone())), pin);
        self.selected_request = Some(request);
    }

    pub(crate) fn selected_request(&self) -> Option<&ExactAssetRequest> {
        self.selected_request.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn has_graphic_request(&self) -> bool {
        self.wanted.iter().chain(self.known.iter()).any(|asset| matches!(asset, Asset::Graphic(_) | Asset::ExactGraphic(_)))
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn exact_requests_for_test(&self) -> Vec<ExactAssetRequest> {
        self.wanted
            .iter()
            .filter_map(|asset| match asset {
                Asset::ExactGraphic(request) => Some(request.as_ref().clone()),
                _ => None,
            })
            .collect()
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn exact_ready_for_test(&self) -> bool {
        self.ready.pictures.keys().any(|asset| matches!(asset, Asset::ExactGraphic(_)))
    }

    // Exercise immediate layout invalidation independently of the normal
    // periodic metadata poll, which could otherwise mask a stale galley.
    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn mark_exact_poll_recent_for_test(&mut self) {
        self.exact_looked = Some(Instant::now());
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn legacy_graphic_for_test(&self) -> bool {
        self.wanted.iter().any(|asset| matches!(asset, Asset::Graphic(_)))
    }

    #[cfg(test)]
    pub(crate) fn seed_math_cache_for_test(&mut self, ctx: &egui::Context, formula: &str) {
        let asset = Asset::Math(formula.to_owned());
        self.known.insert(asset.clone());
        self.cache_image(ctx, asset, ColorImage::new([4, 4], vec![crate::theme::ink(255); 16]), MAX_TEXTURE_BYTES);
    }

    #[cfg(test)]
    pub(crate) fn seed_math_job_for_test(&mut self, formula: &str) -> (Arc<AtomicBool>, FakeMathSender) {
        assert!(self.job.is_none(), "synthetic job must not replace real work");
        let asset = Asset::Math(formula.to_owned());
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        self.wanted.insert(asset.clone());
        self.known.insert(asset.clone());
        self.queue.push_back(asset.clone());
        self.job = Some(Job { asset, cancel: cancel.clone(), rx });
        (cancel, tx)
    }

    #[cfg(test)]
    pub(crate) fn seed_graphic_cache_for_test(&mut self, ctx: &egui::Context, path: &str) {
        let asset = Asset::Graphic(path.to_owned());
        self.known.insert(asset.clone());
        self.cache_image(ctx, asset, ColorImage::new([4, 4], vec![crate::theme::ink(255); 16]), MAX_TEXTURE_BYTES);
    }

    #[cfg(test)]
    pub(crate) fn seed_graphic_job_for_test(&mut self, path: &str) -> (Arc<AtomicBool>, FakeMathSender) {
        assert!(self.job.is_none(), "synthetic job must not replace real work");
        let asset = Asset::Graphic(path.to_owned());
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        self.wanted.insert(asset.clone());
        self.known.insert(asset.clone());
        self.queue.push_back(asset.clone());
        self.job = Some(Job { asset, cancel: cancel.clone(), rx });
        (cancel, tx)
    }

    #[cfg(test)]
    pub(crate) fn graphic_wanted_for_test(&self) -> bool {
        self.wanted.iter().chain(self.queue.iter()).any(|asset| matches!(asset, Asset::Graphic(_) | Asset::ExactGraphic(_)))
    }

    #[cfg(test)]
    pub(crate) fn math_wanted_for_test(&self) -> bool {
        self.wanted.iter().chain(self.queue.iter()).any(|asset| matches!(asset, Asset::Math(_)))
    }

    pub(crate) fn errors(&self) -> impl Iterator<Item = &str> {
        self.errors.iter().filter(|(asset, _)| self.wanted.contains(*asset)).map(|(_, error)| error.as_str())
    }

    pub(crate) fn retry_failed(&mut self) {
        for (asset, _) in self.errors.drain() {
            self.known.remove(&asset);
            self.stamps.remove(&asset);
        }
    }

    /// Forgets every formula when what they compile with changes (`key`), so they are made again.
    pub(crate) fn set_math_key(&mut self, key: u64) {
        if key == self.math_key {
            return;
        }
        self.math_key = key;
        let math = |asset: &Asset| matches!(asset, Asset::Math(_));
        self.known.retain(|asset| !math(asset));
        self.errors.retain(|asset, _| !math(asset));
        self.queue.retain(|asset| !math(asset));
        self.textures.retain(|(asset, _)| !math(asset));
        if self.ready.pictures.keys().any(math) {
            self.ready.pictures.retain(|asset, _| !math(asset));
            self.ready.generation += 1;
        }
        if let Some(job) = &self.job
            && math(&job.asset)
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// The context is set once from the current lexical generation, even
    /// when all exact folds are offscreen. Retire old handles/keys on change.
    pub(crate) fn begin_exact_frame(&mut self) {
        self.exact_seen = false;
    }

    pub(crate) fn finish_exact_frame(&mut self, session: &Session) {
        if self.exact_context.as_ref().is_some_and(|context| {
            context.revision != session.revision()
                || context.activation != session.visual_edit_activation()
                || !session.exact_graphic_context_enabled()
        }) {
            self.retire_exact_context();
        } else if !self.exact_seen {
            self.suspend_exact_view();
        }
    }

    pub(crate) fn set_exact_context(&mut self, context: Option<ExactAssetContext>) {
        self.exact_seen = true;
        let Some(context) = context else {
            // Code or a hidden viewport is not a new source/session.
            self.suspend_exact_view();
            return;
        };
        if self.exact_context.as_ref() != Some(&context) {
            self.retire_exact_context();
            self.exact_context = Some(context);
        }
    }

    fn suspend_exact_view(&mut self) {
        let exact = |asset: &Asset| matches!(asset, Asset::ExactGraphic(_));
        if let Some(job) = &self.job
            && exact(&job.asset)
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.wanted.retain(|asset| !exact(asset));
        self.queue.retain(|asset| !exact(asset));
        // Retain the selected exact descriptors and sticky failures until
        // the actual source/session generation changes. A hide/Code toggle
        // cannot grant permission to repin a replaced file silently.
        self.known.retain(|asset| !exact(asset) || self.errors.contains_key(asset));
        self.textures.retain(|(asset, _)| !exact(asset));
        if self.ready.pictures.keys().any(exact) {
            self.ready.pictures.retain(|asset, _| !exact(asset));
            self.ready.generation += 1;
        }
        self.exact_looked = None;
    }

    fn retire_exact_context(&mut self) {
        self.suspend_exact_view();
        self.known.retain(|asset| !matches!(asset, Asset::ExactGraphic(_)));
        self.errors.retain(|asset, _| !matches!(asset, Asset::ExactGraphic(_)));
        self.exact_pins.clear();
        self.selected_request = None;
        self.exact_context = None;
    }

    fn exact_failure(&mut self, asset: Asset) {
        if let Some(job) = &self.job
            && job.asset == asset
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        if self.ready.pictures.remove(&asset).is_some() {
            self.ready.generation += 1;
        }
        self.textures.retain(|(cached, _)| cached != &asset);
        self.known.insert(asset.clone());
        self.errors.insert(asset, crate::i18n::t("Exact figure unavailable; reopen or check its indexed file.").to_owned());
    }

    /// Metadata-only periodic validation, before painting. No repinning
    /// after a named entry or selected stamp has changed.
    pub(crate) fn revalidate_exact_ready(&mut self, session: &Session) {
        #[cfg(test)]
        assert!(!FORBID_AGENT_ASSET_INPUTS.get(), "held AI source requested exact asset metadata");
        if self.exact_looked.is_some_and(|looked| looked.elapsed() < LOOK_EVERY) {
            return;
        }
        self.exact_looked = Some(Instant::now());
        let invalid: Vec<_> = self
            .exact_pins
            .iter()
            .filter_map(|(asset, pin)| {
                let Asset::ExactGraphic(request) = asset else { return None };
                (self.wanted.contains(asset)
                    && (self.ready.pictures.contains_key(asset) || self.job.as_ref().is_some_and(|job| &job.asset == asset))
                    && session.verify_exact_graphic(request, pin).is_err())
                .then_some(asset.clone())
            })
            .collect();
        for asset in invalid {
            self.exact_failure(asset);
        }
    }

    /// Forgets figures whose file changed, appeared or went since it was read; the editor asks
    /// for them again when it lays their blocks out again.
    fn look_at_figures(&mut self, folder: &Path) {
        if self.looked.is_some_and(|looked| looked.elapsed() < LOOK_EVERY) {
            return;
        }
        self.looked = Some(Instant::now());
        let changed: Vec<Asset> = self
            .stamps
            .iter()
            .filter(|(asset, stamp)| match asset {
                Asset::Graphic(path) => stamp_of(folder, path) != **stamp,
                Asset::Math(_) | Asset::ExactGraphic(_) => false,
            })
            .map(|(asset, _)| asset.clone())
            .collect();
        for asset in changed {
            if let Some(job) = &self.job
                && job.asset == asset
            {
                job.cancel.store(true, Ordering::Relaxed);
            }
            self.stamps.remove(&asset);
            self.errors.remove(&asset);
            self.known.remove(&asset);
            self.ready.pictures.remove(&asset);
            self.textures.retain(|(cached, _)| cached != &asset);
            self.ready.generation += 1;
        }
    }

    /// Reconciles the complete viewport request, including pictures already cached.
    pub(crate) fn request(&mut self, mut wanted: Vec<Asset>) {
        wanted.retain(|asset| match asset {
            Asset::ExactGraphic(request) => self.exact_context.as_ref() == Some(&request.context),
            _ => true,
        });
        self.wanted = wanted.iter().cloned().collect();
        // Exact offscreen textures cannot be painted stale on the frame a
        // fold re-enters the viewport. Keep its authority but recheck/reread
        // the same descriptor before publishing a fresh texture.
        let retired: Vec<_> =
            self.ready.pictures.keys().filter(|asset| matches!(asset, Asset::ExactGraphic(_)) && !self.wanted.contains(*asset)).cloned().collect();
        for asset in retired {
            self.ready.pictures.remove(&asset);
            self.textures.retain(|(cached, _)| cached != &asset);
            self.known.remove(&asset);
            self.ready.generation += 1;
        }
        self.queue.clear();
        if let Some(job) = &self.job
            && !self.wanted.contains(&job.asset)
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.known.retain(|asset| {
            self.wanted.contains(asset)
                || self.ready.pictures.contains_key(asset)
                || matches!(asset, Asset::ExactGraphic(_)) && self.errors.contains_key(asset)
        });
        self.errors.retain(|asset, _| self.wanted.contains(asset) || matches!(asset, Asset::ExactGraphic(_)));
        self.stamps.retain(|asset, _| self.known.contains(asset));
        // Touch visible textures, keeping offscreen entries first for eviction.
        for asset in &wanted {
            if let Some(index) = self.textures.iter().position(|(cached, _)| cached == asset)
                && let Some(texture) = self.textures.remove(index)
            {
                self.textures.push_back(texture);
            }
        }
        let mut queued = HashSet::new();
        for asset in wanted {
            let running = self.job.as_ref().is_some_and(|job| job.asset == asset);
            if !self.known.contains(&asset) && !running && queued.insert(asset.clone()) {
                self.queue.push_back(asset);
            }
        }
    }

    fn cache_image(&mut self, ctx: &egui::Context, asset: Asset, image: ColorImage, budget: usize) {
        // One handle per asset, including replacement results arriving after invalidation.
        self.textures.retain(|(cached, _)| cached != &asset);
        if self.ready.pictures.remove(&asset).is_some() {
            self.ready.generation += 1;
        }
        self.errors.remove(&asset);
        let bytes = image.pixels.len().saturating_mul(4);
        if bytes > budget {
            self.errors.insert(asset, crate::i18n::t("Visual preview exceeds the texture memory budget").to_owned());
            return;
        }
        let mut used: usize = self.textures.iter().map(|(_, texture)| texture.size()[0] * texture.size()[1] * 4).sum();
        while used > budget - bytes {
            // Do not cycle forever when the viewport itself exceeds the budget.
            let Some(index) = self.textures.iter().position(|(asset, _)| !self.wanted.contains(asset)) else {
                self.errors.insert(asset, crate::i18n::t("Visual preview exceeds the texture memory budget").to_owned());
                return;
            };
            let Some((old, texture)) = self.textures.remove(index) else { return };
            used -= texture.size()[0] * texture.size()[1] * 4;
            self.ready.pictures.remove(&old);
            self.ready.generation += 1;
            self.known.remove(&old);
            self.stamps.remove(&old);
        }
        let texture = ctx.load_texture("pho-typeset-visual", image, TextureOptions::LINEAR);
        let size = texture.size_vec2() / ctx.pixels_per_point();
        self.ready.pictures.insert(asset.clone(), (texture.id(), size));
        self.textures.push_back((asset, texture));
        self.ready.generation += 1;
    }

    fn requeue_cancelled(&mut self, ctx: &egui::Context, asset: Asset) {
        // Invalidated exact pins never acquire a new identity through the
        // canceled-job requeue path.
        if matches!(&asset, Asset::ExactGraphic(request)
            if self.exact_context.as_ref() != Some(&request.context) || self.errors.contains_key(&asset))
        {
            return;
        }
        self.known.remove(&asset);
        if self.wanted.contains(&asset) && !self.queue.contains(&asset) {
            self.queue.push_back(asset);
            ctx.request_repaint();
        }
    }

    fn switch_root(&mut self, folder: Option<&Path>) {
        if self.root.as_deref() != folder {
            let draining_exact = self.job.take().and_then(|job| {
                job.cancel.store(true, Ordering::Relaxed);
                // Exact decoding can be non-preemptible after the bounded
                // read. Retain the receiver across root changes until it
                // exits; never launch another decoder while it is draining.
                matches!(job.asset, Asset::ExactGraphic(_)).then_some(job)
            });
            let wanted = self.wanted.iter().cloned().collect();
            // Exact handles belong to their source generation, not the
            // legacy folder cache. In particular a transferred selected
            // pin must survive the first folder reset even if requested
            // before the initial renderer update. A changed generation
            // has already retired its handles via set_exact_context.
            let exact_pins = std::mem::take(&mut self.exact_pins);
            let selected_request = self.selected_request.take();
            let errors: HashMap<_, _> =
                std::mem::take(&mut self.errors).into_iter().filter(|(asset, _)| matches!(asset, Asset::ExactGraphic(_))).collect();
            let known = errors.keys().cloned().collect();
            *self = Self {
                root: folder.map(Path::to_path_buf),
                ready: Ready { generation: self.ready.generation + 1, ..Ready::default() },
                math_key: self.math_key,
                exact_context: self.exact_context.clone(),
                exact_seen: self.exact_seen,
                job: draining_exact,
                exact_pins,
                selected_request,
                errors,
                known,
                ..Self::default()
            };
            self.request(wanted);
        }
    }

    /// Collects a finished job and starts the next one. `folder` is the main file's folder;
    /// formulas run only with `compile` (builds approved), `start` gives their toolchain and macros.
    pub(crate) fn update(
        &mut self,
        ctx: &egui::Context,
        folder: Option<&Path>,
        compile: bool,
        session: &mut Session,
        start: impl FnOnce(&mut Session) -> (Toolchain, String),
    ) {
        #[cfg(test)]
        assert!(!FORBID_AGENT_ASSET_INPUTS.get(), "held AI source requested visual asset maintenance or worker");
        self.switch_root(folder);
        if let Some(folder) = folder {
            self.look_at_figures(folder);
        }
        if self.wanted.iter().any(|asset| matches!(asset, Asset::ExactGraphic(_)) && self.ready.pictures.contains_key(asset)) {
            ctx.request_repaint_after(LOOK_EVERY);
        }
        if let Some(job) = &self.job {
            match job.rx.try_recv() {
                Ok(result) => {
                    let asset = job.asset.clone();
                    let cancelled = job.cancel.load(Ordering::Relaxed);
                    self.job = None;
                    ctx.request_repaint();
                    if cancelled {
                        self.requeue_cancelled(ctx, asset);
                    } else {
                        match result {
                            Ok(image) => {
                                if let Asset::ExactGraphic(request) = &asset {
                                    let current = self.wanted.contains(&asset)
                                        && self.exact_context.as_ref() == Some(&request.context)
                                        && self.exact_pins.get(&asset).is_some_and(|pin| session.verify_exact_graphic(request, pin).is_ok());
                                    if !current {
                                        self.exact_failure(asset);
                                        return;
                                    }
                                }
                                self.cache_image(ctx, asset, image, MAX_TEXTURE_BYTES);
                            }
                            Err(error) => {
                                self.errors.insert(asset, error);
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    ctx.request_repaint();
                    if job.cancel.load(Ordering::Relaxed) {
                        let asset = job.asset.clone();
                        self.requeue_cancelled(ctx, asset);
                    } else {
                        self.errors.insert(job.asset.clone(), crate::i18n::t("Visual preview worker stopped").to_owned());
                    }
                    self.job = None;
                }
            }
        }
        // The next job it may run: a figure always, a formula only with builds approved.
        let Some(index) = self.queue.iter().position(|asset| compile || matches!(asset, Asset::Graphic(_) | Asset::ExactGraphic(_))) else { return };
        let Some(asset) = self.queue.remove(index) else { return };
        self.known.insert(asset.clone());
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (flag, repaint, pixels) = (cancel.clone(), ctx.clone(), ctx.pixels_per_point());
        match &asset {
            Asset::Math(formula) => {
                let (toolchain, macros) = start(session);
                let formula = formula.clone();
                std::thread::spawn(move || {
                    let result = pho_typeset_build::render_math(&toolchain, &formula, &macros, &flag)
                        .map_err(|error| error.to_string())
                        .and_then(|pdf| pdf.ok_or_else(|| "cancelled".to_owned()))
                        .and_then(|bytes| crate::math_preview::rasterize_at(&bytes, 1.4 * pixels))
                        .map(mask);
                    let _ = tx.send(result);
                    repaint.request_repaint();
                });
            }
            Asset::ExactGraphic(request) => {
                let pin = if let Some(pin) = self.exact_pins.get(&asset) {
                    session.verify_exact_graphic(request, pin).map(|()| pin.clone())
                } else if self.selected_request.as_ref() == Some(request.as_ref()) {
                    // A committed explicit choice cannot silently acquire
                    // another descriptor, even for a plain path.
                    Err(std::io::Error::other("selected figure pin unavailable"))
                } else {
                    let used: usize = self
                        .exact_pins
                        .keys()
                        .map(|asset| match asset {
                            Asset::ExactGraphic(request) => request.scope.path.split('/').count() + 1,
                            _ => 0,
                        })
                        .sum();
                    if used + request.scope.path.split('/').count() + 1 > MAX_EXACT_HANDLES {
                        Err(std::io::Error::other("exact figure handle limit exceeded"))
                    } else {
                        session.pin_exact_graphic(request)
                    }
                };
                let Ok(pin) = pin else {
                    self.exact_failure(asset);
                    ctx.request_repaint();
                    return;
                };
                self.exact_pins.insert(asset.clone(), pin.clone());
                let path = request.scope.path.clone();
                std::thread::spawn(move || {
                    if flag.load(Ordering::Relaxed) {
                        drop(pin);
                        return;
                    }
                    let result =
                        pin.read_bytes(&flag).map_err(|error| error.to_string()).and_then(|bytes| decode_figure(bytes, Path::new(&path), pixels));
                    // Release worker ownership of the descriptor before
                    // signaling completion and allowing the next job.
                    drop(pin);
                    let _ = tx.send(result);
                    repaint.request_repaint();
                });
            }
            Asset::Graphic(path) => {
                let file = folder.and_then(|folder| resolve(folder, path));
                let base = folder.and_then(|folder| folder.canonicalize().ok());
                self.stamps.insert(asset.clone(), folder.and_then(|folder| stamp_of(folder, path)));
                std::thread::spawn(move || {
                    if flag.load(Ordering::Relaxed) {
                        return;
                    }
                    let result =
                        file.zip(base).ok_or_else(|| "figure not found".to_owned()).and_then(|(file, base)| load_figure(&base, &file, pixels));
                    let _ = tx.send(result);
                    repaint.request_repaint();
                });
            }
        }
        self.job = Some(Job { asset, cancel, rx });
    }
}

/// The file `\includegraphics{path}` means: as written, or with a readable extension added; only
/// inside `folder`.
fn resolve(folder: &Path, path: &str) -> Option<PathBuf> {
    let base = folder.canonicalize().ok()?;
    let written = folder.join(path);
    let candidates = std::iter::once(written.clone()).chain(READABLE.iter().map(|extension| written.with_extension(extension)));
    candidates.filter_map(|candidate| candidate.canonicalize().ok()).find(|candidate| candidate.is_file() && candidate.starts_with(&base)).filter(
        |file| {
            file.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| READABLE.contains(&extension.to_ascii_lowercase().as_str()))
        },
    )
}

/// A formula typeset black on white as a mask: white where the ink is, clear elsewhere, so the
/// editor draws it in the theme's text colour (a tint), never as a white card on a dark editor.
fn mask(image: ColorImage) -> ColorImage {
    let pixels = image
        .pixels
        .iter()
        .map(|pixel| {
            let ink = 255 - pixel.r().min(pixel.g()).min(pixel.b());
            crate::theme::ink(ink)
        })
        .collect();
    ColorImage { pixels, ..image }
}

/// When the file a figure names was last changed; `None` when there is none.
fn stamp_of(folder: &Path, path: &str) -> Option<SystemTime> {
    resolve(folder, path).and_then(|file| std::fs::metadata(file).ok()).and_then(|metadata| metadata.modified().ok())
}

/// A figure as an image: a PNG as is, a PDF's first page at screen resolution.
///
/// `file` was checked to lie inside `base` before; a folder on its way could have been swapped for
/// a link since. So the file is opened first, read through that handle, and kept only if what was
/// opened is still the file at a path inside `base` (same device and inode).
fn load_figure(base: &Path, file: &Path, pixels_per_point: f32) -> Result<ColorImage, String> {
    use std::io::Read as _;
    // A figure larger than this is not read: Visual shows a thumbnail, not the file.
    const LIMIT: u64 = 32 * 1024 * 1024;
    #[cfg(unix)]
    let handle = {
        use rustix::fs::{Mode, OFlags, open};
        std::fs::File::from(
            open(file, OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK, Mode::empty()).map_err(|error| error.to_string())?,
        )
    };
    #[cfg(windows)]
    let handle = {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: inspect the final link instead of following it.
        std::fs::OpenOptions::new().read(true).custom_flags(0x0020_0000).open(file).map_err(|error| error.to_string())?
    };
    #[cfg(not(any(unix, windows)))]
    let handle = std::fs::File::open(file).map_err(|error| error.to_string())?;
    let opened = handle.metadata().map_err(|error| error.to_string())?;
    if !opened.is_file() {
        return Err("figure is not a regular file".to_owned());
    }
    let now = file.canonicalize().map_err(|error| error.to_string())?;
    if !now.starts_with(base) || !same_file(&handle, &now).map_err(|error| error.to_string())? {
        return Err("figure is outside the project".to_owned());
    }
    if opened.len() > LIMIT {
        return Err("figure too large".to_owned());
    }
    let mut bytes = Vec::with_capacity(opened.len() as usize);
    handle.take(LIMIT + 1).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("figure too large".to_owned());
    }
    decode_figure(bytes, file, pixels_per_point)
}

/// Decode only with the supplied explicit extension and existing resource
/// limits. The exact branch supplies bytes from its checked descriptor,
/// never a pathname for this decoder to open.
fn decode_figure(bytes: Vec<u8>, file: &Path, pixels_per_point: f32) -> Result<ColorImage, String> {
    let pdf = file.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    if pdf {
        return crate::math_preview::rasterize_at(&bytes, pixels_per_point);
    }
    // A small file can claim a huge picture: decoding stops past 8,192 pixels a side or 256 MiB.
    let jpeg = file.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg"));
    let format = if jpeg { image::ImageFormat::Jpeg } else { image::ImageFormat::Png };
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(&bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|error| error.to_string())?.to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw()))
}

/// Compare the opened image with the file currently at its checked project path.
fn same_file(handle: &std::fs::File, path: &Path) -> std::io::Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let a = handle.metadata()?;
        let b = std::fs::metadata(path)?;
        Ok(a.dev() == b.dev() && a.ino() == b.ino())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reject every reparse type, not only symlinks. Compare actual handle identities.
        if handle.metadata()?.file_attributes() & 0x0400 != 0 {
            return Ok(false);
        }
        Ok(same_file::Handle::from_file(handle.try_clone()?)? == same_file::Handle::from_path(path)?)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (handle, path);
        Err(std::io::Error::other("figure identity verification is unsupported on this platform"))
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "visual_assets_exact_tests.rs"]
mod exact_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> ColorImage {
        ColorImage::new([4, 4], vec![crate::theme::ink(255); 16])
    }

    #[test]
    fn cache_budget_evicts_offscreen_lru_and_releases_invalidated_textures() {
        let ctx = egui::Context::default();
        let mut assets = Assets::default();
        let a = Asset::Math("a".into());
        let b = Asset::Math("b".into());
        let c = Asset::Graphic("c.png".into());
        for asset in [&a, &b] {
            assets.known.insert(asset.clone());
            assets.cache_image(&ctx, asset.clone(), picture(), 128);
        }
        assets.request(vec![a.clone()]);
        assets.cache_image(&ctx, c.clone(), picture(), 128);
        assert!(assets.ready.get(&a).is_some());
        assert!(assets.ready.get(&b).is_none());
        assert!(!assets.known.contains(&b));
        assert_eq!(assets.textures.len(), 2);
        assets.set_math_key(1);
        assert!(assets.ready.get(&a).is_none());
        assert_eq!(assets.textures.len(), 1);
        assert_eq!(assets.textures[0].0, c);
    }

    #[test]
    fn eviction_invalidates_layout_even_when_incoming_image_is_rejected() {
        let ctx = egui::Context::default();
        let mut assets = Assets::default();
        let offscreen = Asset::Graphic("old.png".into());
        let visible = Asset::Graphic("visible.png".into());
        assets.cache_image(&ctx, offscreen.clone(), picture(), 128);
        assets.cache_image(&ctx, visible.clone(), picture(), 128);
        assets.request(vec![visible.clone()]);
        let generation = assets.ready.generation;
        let incoming = ColorImage::new([5, 5], vec![crate::theme::ink(255); 25]);
        assets.cache_image(&ctx, Asset::Graphic("new.png".into()), incoming, 128);
        assert!(assets.ready.get(&offscreen).is_none());
        assert!(assets.ready.get(&visible).is_some());
        assert!(assets.ready.generation > generation);
        assert_eq!(assets.textures.len(), 1);
    }

    #[test]
    fn cache_refuses_oversized_images_and_does_not_thrash_visible_pictures() {
        let ctx = egui::Context::default();
        let mut assets = Assets::default();
        let a = Asset::Math("a".into());
        let b = Asset::Math("b".into());
        assets.cache_image(&ctx, a.clone(), picture(), 63);
        assert!(assets.textures.is_empty());
        assets.request(vec![a.clone(), b.clone()]);
        assets.cache_image(&ctx, a.clone(), picture(), 64);
        assets.cache_image(&ctx, b.clone(), picture(), 64);
        assert!(assets.ready.get(&a).is_some());
        assert!(assets.ready.get(&b).is_none());
        assert_eq!(assets.textures.len(), 1);
    }

    #[test]
    fn invalidated_formula_is_requeued_when_cancelled_worker_finishes() {
        for disconnected in [false, true] {
            let ctx = egui::Context::default();
            let mut assets = Assets::default();
            let asset = Asset::Math("x".into());
            let (tx, rx) = channel();
            assets.known.insert(asset.clone());
            assets.job = Some(Job { asset: asset.clone(), cancel: Arc::new(AtomicBool::new(false)), rx });
            assets.set_math_key(1);
            assets.request(vec![asset.clone()]);
            assert!(assets.queue.is_empty());
            if !disconnected {
                tx.send(Ok(picture())).unwrap();
            }
            drop(tx);
            assets.update(&ctx, None, false, &mut Session::default(), |_| panic!("no build approval"));
            assert!(assets.job.is_none());
            assert_eq!(assets.queue, VecDeque::from([asset.clone()]));
            assert!(assets.ready.get(&asset).is_none());
        }
    }

    #[cfg(unix)]
    #[test]
    fn figure_replaced_with_fifo_does_not_block_worker() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("figure.png");
        std::fs::write(&file, b"original").unwrap();
        let resolved = resolve(dir.path(), "figure.png").unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(&file).status().unwrap().success());
        assert!(load_figure(dir.path(), &resolved, 1.0).unwrap_err().contains("regular file"));
    }

    #[test]
    fn request_reconciles_queue_and_waits_for_cancelled_worker() {
        let mut assets = Assets::default();
        let a = Asset::Math("old".into());
        let b = Asset::Math("current".into());
        assets.request(vec![a.clone(), a.clone()]);
        assert_eq!(assets.queue.len(), 1);
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        assets.job = Some(Job { asset: a.clone(), cancel: cancel.clone(), rx });
        assets.known.insert(a.clone());
        assets.request(vec![b.clone(), b.clone()]);
        assert!(cancel.load(Ordering::Relaxed));
        assert!(assets.job.is_some());
        assert_eq!(assets.queue, VecDeque::from([b.clone()]));
        tx.send(Ok(picture())).unwrap();
        // No build approval: collect the stale result without starting another TeX process.
        assets.update(&egui::Context::default(), None, false, &mut Session::default(), |_| panic!("must not start TeX"));
        assert!(assets.ready.get(&a).is_none());
        assert!(assets.job.is_none());
        assets.request(vec![b]);
        assert_eq!(assets.queue.len(), 1);
        assets.request(Vec::new());
        assert!(assets.queue.is_empty());
    }

    #[test]
    fn final_failed_preview_requests_another_frame_for_error_controls() {
        for disconnected in [false, true] {
            let ctx = crate::fonts::test_context();
            let mut assets = Assets::default();
            let asset = Asset::Math("broken".into());
            let (tx, rx) = channel();
            assets.wanted.insert(asset.clone());
            assets.known.insert(asset.clone());
            assets.job = Some(Job { asset, cancel: Arc::new(AtomicBool::new(false)), rx });
            if !disconnected {
                tx.send(Err("missing package".into())).unwrap();
            }
            drop(tx);
            // Drain initial repaint requests before observing this update's request.
            ctx.begin_pass(egui::RawInput::default());
            ctx.end_pass().textures_delta.clear();
            ctx.begin_pass(egui::RawInput::default());
            assets.update(&ctx, None, false, &mut Session::default(), |_| panic!("must not run TeX"));
            assert_eq!(assets.errors().count(), 1);
            assert!(assets.queue.is_empty());
            assert!(ctx.has_requested_repaint());
            ctx.end_pass().textures_delta.clear();
        }
    }

    #[test]
    fn failed_asset_is_reported_and_only_requeued_on_explicit_retry() {
        let ctx = egui::Context::default();
        let mut assets = Assets::default();
        let asset = Asset::Math("broken".into());
        let (tx, rx) = channel();
        assets.request(vec![asset.clone()]);
        assets.queue.clear();
        assets.known.insert(asset.clone());
        assets.job = Some(Job { asset: asset.clone(), cancel: Arc::new(AtomicBool::new(false)), rx });
        tx.send(Err("missing package".into())).unwrap();
        assets.update(&ctx, None, false, &mut Session::default(), |_| panic!("must not start TeX"));
        assert_eq!(assets.errors().collect::<Vec<_>>(), vec!["missing package"]);
        assets.request(vec![asset.clone()]);
        assert!(assets.queue.is_empty());
        assets.retry_failed();
        assets.request(vec![asset.clone()]);
        assert!(assets.errors().next().is_none());
        assert_eq!(assets.queue, VecDeque::from([asset]));
    }

    #[test]
    fn changed_figure_cancels_inflight_result_and_replacement_has_one_texture() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut assets = Assets::default();
        let asset = Asset::Graphic("missing.png".into());
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        assets.request(vec![asset.clone()]);
        assets.queue.clear();
        assets.known.insert(asset.clone());
        assets.stamps.insert(asset.clone(), Some(SystemTime::UNIX_EPOCH));
        assets.job = Some(Job { asset: asset.clone(), cancel: cancel.clone(), rx });
        assets.look_at_figures(dir.path());
        assert!(cancel.load(Ordering::Relaxed));
        tx.send(Ok(picture())).unwrap();
        assets.update(&ctx, None, false, &mut Session::default(), |_| panic!("no TeX"));
        assert!(assets.ready.get(&asset).is_none());
        // update starts the replacement graphic immediately, without another interaction.
        assert!(assets.job.as_ref().is_some_and(|job| job.asset == asset));
        assets.cache_image(&ctx, asset.clone(), picture(), 64);
        assets.cache_image(&ctx, asset.clone(), picture(), 64);
        assert_eq!(assets.textures.len(), 1);
        assert_eq!(assets.textures[0].0, asset);
        assert!(assets.ready.get(&asset).is_some());
    }

    #[test]
    fn changed_figure_drops_texture_and_cached_picture() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut assets = Assets::default();
        let asset = Asset::Graphic("missing.png".into());
        assets.cache_image(&ctx, asset.clone(), picture(), 64);
        assets.known.insert(asset.clone());
        assets.stamps.insert(asset.clone(), Some(SystemTime::UNIX_EPOCH));
        assets.look_at_figures(dir.path());
        assert!(assets.textures.is_empty());
        assert!(assets.ready.get(&asset).is_none());
        assert!(!assets.known.contains(&asset));
    }

    #[test]
    fn a_figure_resolves_inside_the_project_only() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir_all(root.join("figs")).unwrap();
        std::fs::write(root.join("figs/plot.png"), b"x").unwrap();
        std::fs::write(dir.path().join("outside.png"), b"x").unwrap();
        std::fs::write(root.join("photo.jpg"), b"x").unwrap();
        assert_eq!(resolve(&root, "figs/plot").unwrap().file_name().unwrap(), "plot.png");
        assert_eq!(resolve(&root, "figs/plot.png").unwrap().file_name().unwrap(), "plot.png");
        assert!(resolve(&root, "../outside").is_none());
        assert_eq!(resolve(&root, "photo").unwrap().file_name().unwrap(), "photo.jpg");
    }

    #[test]
    fn figure_identity_rejects_other_file_even_with_same_size_and_mtime() {
        let dir = tempfile::tempdir().unwrap();
        let inside = dir.path().join("inside.png");
        let outside = dir.path().join("outside.png");
        std::fs::write(&inside, b"same").unwrap();
        std::fs::write(&outside, b"size").unwrap();
        let handle = std::fs::File::open(&outside).unwrap();
        std::fs::File::options().write(true).open(&inside).unwrap().set_modified(handle.metadata().unwrap().modified().unwrap()).unwrap();
        assert_eq!(std::fs::metadata(&inside).unwrap().len(), handle.metadata().unwrap().len());
        assert!(same_file(&handle, &outside).unwrap());
        assert!(!same_file(&handle, &inside).unwrap());
    }

    #[test]
    fn a_jpeg_figure_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let picture = image::RgbImage::from_pixel(8, 6, image::Rgb([200, 40, 40]));
        picture.save(dir.path().join("photo.jpg")).unwrap();
        let base = dir.path().canonicalize().unwrap();
        let file = resolve(dir.path(), "photo").unwrap();
        let image = load_figure(&base, &file, 1.0).unwrap();
        assert_eq!(image.size, [8, 6]);
    }

    /// A file swapped for a link to one outside the project after the check is not read.
    #[cfg(unix)]
    #[test]
    fn a_figure_swapped_for_an_outside_file_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir_all(root.join("figs")).unwrap();
        let picture = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
        picture.save(root.join("figs/plot.png")).unwrap();
        picture.save(dir.path().join("secret.png")).unwrap();
        let base = root.canonicalize().unwrap();
        let file = resolve(&root, "figs/plot").unwrap();
        assert!(load_figure(&base, &file, 1.0).is_ok());
        // The folder is replaced by a link to the outside between the check and the read.
        std::fs::remove_dir_all(root.join("figs")).unwrap();
        std::fs::create_dir(dir.path().join("elsewhere")).unwrap();
        std::fs::rename(dir.path().join("secret.png"), dir.path().join("elsewhere/plot.png")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("elsewhere"), root.join("figs")).unwrap();
        assert!(load_figure(&base, &file, 1.0).is_err());
    }
}
