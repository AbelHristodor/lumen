//! What is live right now and how it is drawn. The Live strip and the
//! projector both read this state and build a `Scene` from it.

use crate::msg::BackgroundAsset;
use image::RgbaImage;
use sda_core::present::Presentation;
use sda_core::resolve::{ResolvedSlide, SlideContent, resolve};
use sda_core::theme::{Background, Rgba, Theme, TransitionKind};
use sda_media::{Player, State as PlayState};
use sda_render::{BackgroundState, FrameSource, Layer, Scene};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub struct LiveState {
    pub present: Presentation,
    pub theme: Theme,
    /// When the last slide change happened. Drives the transition.
    pub started: Option<Instant>,
    /// The slide on its way out.
    pub outgoing: Option<SlideContent>,
    pub video: Option<Arc<FrameSource>>,
    /// The player of the current video slide. Set by `go_deck` and
    /// `install_player`. Dropped when the slide changes, by `stop` and by
    /// any `go`. The Program tab may share the Arc, so it is paused first.
    pub player: Option<Arc<Player>>,
    /// Blank paused the live video. Only then does unblank resume it.
    paused_by_blank: bool,
    /// The video slide a worker is opening a player for.
    opening: Option<PathBuf>,
    /// The video slide whose last open failed. Cleared on a slide change.
    open_failed: Option<PathBuf>,
    /// Decoded images for bitmap slides and image backgrounds.
    pub bitmaps: HashMap<PathBuf, Arc<RgbaImage>>,
    /// The background a worker is loading right now. Blocks a second worker
    /// for the same file until the result lands.
    started_for: Option<Background>,
    /// The background whose worker failed. Not retried until the theme
    /// moves to another background.
    failed_for: Option<Background>,
    epoch: Instant,
    /// The outgoing slide resolved once when it left, so it never collides
    /// with the cache of the presentation that replaced it.
    outgoing_layer: Option<Layer>,
    /// Resolved slides by slide index and theme key, so the renderer sees
    /// the same `Arc` every frame and keeps its texture cache warm.
    resolved: Mutex<HashMap<(usize, u64), Arc<ResolvedSlide>>>,
}

impl LiveState {
    pub fn new(theme: Theme) -> Self {
        let mut live = LiveState {
            present: Presentation::default(),
            theme: Theme::default(),
            started: None,
            outgoing: None,
            video: None,
            player: None,
            paused_by_blank: false,
            opening: None,
            open_failed: None,
            bitmaps: HashMap::new(),
            started_for: None,
            failed_for: None,
            epoch: Instant::now(),
            outgoing_layer: None,
            resolved: Mutex::new(HashMap::new()),
        };
        live.set_theme(theme);
        live
    }

    /// Switch themes. A changed background drops the running video. Image
    /// and video files are loaded by a worker, see `background_pending`.
    pub fn set_theme(&mut self, theme: Theme) {
        if theme.background != self.theme.background {
            self.video = None;
            self.started_for = None;
            self.failed_for = None;
        }
        self.theme = theme;
        self.clear_cache();
        self.prune_bitmaps();
    }

    /// Drop every decoded image the current presentation and theme do not
    /// use, so old as is slides and old image backgrounds free their memory.
    fn prune_bitmaps(&mut self) {
        let background = match &self.theme.background {
            Background::Image(p) | Background::Video { path: p } => Some(p),
            _ => None,
        };
        let slides = &self.present.slides;
        self.bitmaps.retain(|path, _| {
            background == Some(path)
                || slides.iter().any(
                    |s| matches!(s, SlideContent::Bitmap(p) | SlideContent::Image(p) if p == path),
                )
        });
    }

    /// True when the background needs a worker: a video with no decoder
    /// and no still yet, or an image not decoded yet. False while a worker
    /// runs for it or after one failed for it.
    pub fn background_pending(&self) -> bool {
        let bg = &self.theme.background;
        if self.started_for.as_ref() == Some(bg) || self.failed_for.as_ref() == Some(bg) {
            return false;
        }
        match bg {
            Background::Video { path } => {
                self.video.is_none()
                    && !self.bitmaps.contains_key(path)
                    && !path.as_os_str().is_empty()
            }
            Background::Image(path) => {
                !self.bitmaps.contains_key(path) && !path.as_os_str().is_empty()
            }
            _ => false,
        }
    }

    /// A worker was started for the current background.
    pub fn background_started(&mut self) {
        self.started_for = Some(self.theme.background.clone());
    }

    /// The worker for `for_background` failed. Ignored when the theme moved
    /// on, else the file is not retried until the background changes.
    pub fn background_failed(&mut self, for_background: &Background) {
        if self.theme.background == *for_background {
            self.started_for = None;
            self.failed_for = Some(for_background.clone());
        }
    }

    /// Put a worker result in place. Ignored when the theme moved on to a
    /// different background while the worker ran.
    pub fn install_background(&mut self, for_background: &Background, asset: BackgroundAsset) {
        if self.theme.background != *for_background {
            return;
        }
        self.started_for = None;
        match asset {
            BackgroundAsset::Video(src) => {
                // Two workers for one path can both land. The first decoder
                // stays and the dropped Arc kills its ffmpeg.
                if self.video.is_none() {
                    self.video = Some(src);
                }
            }
            BackgroundAsset::Still(path, img) => {
                self.bitmaps.insert(path, img);
            }
        }
    }

    /// Reuse `other`'s running decoder when both show the same video, so
    /// one ffmpeg feeds the projector and the Themes preview.
    pub fn adopt_video(&mut self, other: &LiveState) {
        if self.video.is_some() || self.theme.background != other.theme.background {
            return;
        }
        if let (Background::Video { .. }, Some(src)) = (&self.theme.background, &other.video) {
            self.video = Some(src.clone());
        }
    }

    fn clear_cache(&self) {
        if let Ok(mut c) = self.resolved.lock() {
            c.clear();
        }
    }

    /// The current slide and its layer, captured before a change.
    fn snapshot(&self) -> (Option<SlideContent>, Option<Layer>) {
        let slide = self.present.current().cloned();
        let layer = slide
            .as_ref()
            .and_then(|s| self.layer(self.present.index, s));
        (slide, layer)
    }

    /// Remember the previous slide as outgoing and restart the transition.
    fn step(&mut self, prev: (Option<SlideContent>, Option<Layer>)) {
        self.outgoing = prev.0;
        self.outgoing_layer = prev.1;
        self.started = Some(Instant::now());
    }

    pub fn go(&mut self, presentation: Presentation) {
        // Snapshot first so a video on its way out keeps its last frame.
        let prev = self.snapshot();
        if let Some(p) = self.player.take() {
            p.pause();
        }
        self.paused_by_blank = false;
        self.opening = None;
        self.open_failed = None;
        self.present = presentation;
        self.clear_cache();
        self.prune_bitmaps();
        self.step(prev);
    }

    /// Put a program point live. `player` is taken when it plays the video
    /// of the first slide, so a previewed video goes live where it stands.
    pub fn go_deck(&mut self, presentation: Presentation, player: Option<Arc<Player>>) {
        self.go(presentation);
        let fits = match (&player, self.current_video()) {
            (Some(p), Some(path)) => p.file() == path,
            _ => false,
        };
        if fits && let Some(p) = player {
            p.play();
            self.player = Some(p);
        }
    }

    fn current_video(&self) -> Option<&Path> {
        match self.present.current() {
            Some(SlideContent::Video(p)) => Some(p),
            _ => None,
        }
    }

    /// True when the current slide is a video, with or without a player.
    pub fn on_video(&self) -> bool {
        self.current_video().is_some()
    }

    /// After a slide change. Drops a player whose video is not the current
    /// slide and forgets an open that ran or failed for another slide.
    fn sync_player(&mut self) {
        let current = self.current_video().map(Path::to_path_buf);
        if self.player.as_ref().map(|p| p.file()) != current.as_deref()
            && let Some(p) = self.player.take()
        {
            p.pause();
            self.paused_by_blank = false;
        }
        if self.opening != current {
            self.opening = None;
        }
        if self.open_failed != current {
            self.open_failed = None;
        }
    }

    /// True when the current slide is a video whose last open failed.
    pub fn video_failed(&self) -> bool {
        self.current_video()
            .is_some_and(|p| self.open_failed.as_deref() == Some(p))
    }

    /// The video of the current slide when it needs a worker: no player,
    /// none opening and no failed open for it.
    pub fn video_pending(&self) -> Option<PathBuf> {
        let path = self.current_video()?;
        let busy = self.player.is_some()
            || self.opening.as_deref() == Some(path)
            || self.open_failed.as_deref() == Some(path);
        (!busy).then(|| path.to_path_buf())
    }

    /// A worker was started for the video at `path`.
    pub fn video_started(&mut self, path: PathBuf) {
        self.opening = Some(path);
    }

    /// Put a worker result in place and play it. A result for a slide that
    /// is no longer current is dropped. Returns the error of a failed open
    /// for the current slide.
    pub fn install_player(
        &mut self,
        path: &Path,
        result: Result<Arc<Player>, String>,
    ) -> Option<String> {
        if self.opening.as_deref() == Some(path) {
            self.opening = None;
        }
        if self.current_video() != Some(path) || self.player.is_some() {
            return None;
        }
        match result {
            Ok(p) => {
                if self.present.blank {
                    self.paused_by_blank = true;
                } else {
                    p.play();
                }
                self.player = Some(p);
                None
            }
            Err(e) => {
                self.open_failed = Some(path.to_path_buf());
                Some(e)
            }
        }
    }

    /// Swap the slides of what is live and show slide `index`. No
    /// transition runs. An empty list stops the output.
    pub fn replace_slides(&mut self, slides: Vec<SlideContent>, index: usize) {
        if slides.is_empty() {
            self.stop();
            return;
        }
        self.present.index = index.min(slides.len() - 1);
        self.present.slides = slides;
        self.clear_cache();
        self.prune_bitmaps();
        self.sync_player();
    }

    /// True while the live video plays. The frame clock must run then.
    pub fn video_playing(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| p.state() == PlayState::Playing)
    }

    /// Per frame: pull frames up to the clock. The projector goes black at
    /// the end on its own because the player clears its frame source.
    pub fn tick_video(&self) {
        if let Some(p) = &self.player {
            p.tick();
        }
    }

    pub fn next(&mut self) {
        let prev = self.snapshot();
        let before = self.present.index;
        self.present.next();
        if self.present.index != before {
            self.sync_player();
            self.step(prev);
        }
    }

    pub fn prev(&mut self) {
        let prev = self.snapshot();
        let before = self.present.index;
        self.present.prev();
        if self.present.index != before {
            self.sync_player();
            self.step(prev);
        }
    }

    pub fn jump(&mut self, n: usize) {
        let prev = self.snapshot();
        let before = self.present.index;
        self.present.jump(n);
        if self.present.index != before {
            self.sync_player();
            self.step(prev);
        }
    }

    pub fn blank(&mut self) {
        if !self.present.is_loaded() {
            return;
        }
        let prev = self.snapshot();
        self.present.toggle_blank();
        if let Some(p) = &self.player {
            if self.present.blank {
                if p.state() == PlayState::Playing {
                    p.pause();
                    self.paused_by_blank = true;
                }
            } else if self.paused_by_blank {
                p.play();
                self.paused_by_blank = false;
            }
        }
        self.step(prev);
    }

    pub fn stop(&mut self) {
        if !self.present.is_loaded() {
            return;
        }
        let prev = self.snapshot();
        if let Some(p) = self.player.take() {
            p.pause();
        }
        self.paused_by_blank = false;
        self.opening = None;
        self.open_failed = None;
        self.present = Presentation::default();
        self.clear_cache();
        self.step(prev);
    }

    /// Drop the outgoing slide once the transition has run its course at
    /// `now`, so `animating` turns false and the frame clock can stop.
    pub fn settle(&mut self, now: Instant) {
        if self.started.is_some() && self.progress(now).is_none() {
            self.started = None;
            self.outgoing = None;
            self.outgoing_layer = None;
        }
    }

    /// Progress of the running transition in 0..1, or `None` when settled.
    fn progress(&self, now: Instant) -> Option<f32> {
        let started = self.started?;
        if self.theme.transition.kind == TransitionKind::None {
            return None;
        }
        let duration = self.theme.transition.duration_ms as f32 / 1000.0;
        if duration <= 0.0 {
            return None;
        }
        let elapsed = now.saturating_duration_since(started).as_secs_f32();
        (elapsed < duration).then_some(elapsed / duration)
    }

    /// True while a transition runs or the background moves on its own.
    /// A started transition counts until `settle` clears it on a tick, so
    /// the frame clock always delivers the final frame.
    pub fn animating(&self) -> bool {
        // A paused seek ticks until its new frame shows or its segment
        // can yield none.
        let video = self
            .player
            .as_ref()
            .is_some_and(|p| p.state() == PlayState::Playing || p.frame_pending());
        self.started.is_some() || self.theme.background.is_animated() || video
    }

    fn footer(&self) -> Option<&str> {
        self.theme
            .footer
            .then_some(self.present.title.as_str())
            .filter(|t| !t.is_empty())
    }

    fn layer(&self, index: usize, content: &SlideContent) -> Option<Layer> {
        if let SlideContent::Video(_) = content {
            return self.player.as_ref().map(|p| Layer::Video(p.frames()));
        }
        if let SlideContent::Image(path) = content {
            return self.bitmaps.get(path).map(|b| Layer::Image(b.clone()));
        }
        if let SlideContent::Bitmap(path) = content {
            return self.bitmaps.get(path).map(|b| Layer::Bitmap(b.clone()));
        }
        let key = (index, self.theme.cache_key());
        let mut cache = self.resolved.lock().ok()?;
        let slide = match cache.get(&key) {
            Some(s) => s.clone(),
            None => {
                let s = Arc::new(resolve(&self.theme, content, self.footer())?);
                cache.insert(key, s.clone());
                s
            }
        };
        Some(Layer::Text(slide))
    }

    fn background(&self) -> BackgroundState {
        match &self.theme.background {
            Background::Solid(c) => BackgroundState::Solid(*c),
            Background::Gradient {
                stops,
                angle,
                drift,
            } => BackgroundState::Gradient {
                stops: stops.clone(),
                angle: *angle,
                drift: *drift,
            },
            Background::Particles {
                base,
                color,
                count,
                speed,
            } => BackgroundState::Particles {
                base: *base,
                color: *color,
                count: *count,
                speed: *speed,
            },
            Background::Scene {
                kind,
                colors,
                speed,
                intensity,
            } => BackgroundState::Scene {
                kind: *kind,
                colors: *colors,
                speed: *speed,
                intensity: *intensity,
            },
            Background::Image(path) => self
                .bitmaps
                .get(path)
                .map(|b| BackgroundState::Image(b.clone()))
                .unwrap_or(BackgroundState::Solid(Rgba::BLACK)),
            Background::Video { path } => self
                .video
                .clone()
                .map(BackgroundState::Video)
                .or_else(|| {
                    self.bitmaps
                        .get(path)
                        .map(|b| BackgroundState::Image(b.clone()))
                })
                .unwrap_or(BackgroundState::Solid(Rgba::BLACK)),
        }
    }

    /// The frame to draw at `now` for a target of `size` pixels.
    pub fn scene(&self, size: (u32, u32), now: Instant) -> Arc<Scene> {
        let current = self
            .present
            .current()
            .and_then(|c| self.layer(self.present.index, c));
        let outgoing = self
            .progress(now)
            .and_then(|p| Some((self.outgoing_layer.clone()?, p)));
        // A video and an image ignore the theme and fill black around them.
        let is_video = matches!(
            self.present.current(),
            Some(SlideContent::Video(_) | SlideContent::Image(_))
        );
        let background = if is_video {
            BackgroundState::Solid(Rgba::BLACK)
        } else {
            self.background()
        };
        let background_opacity = if is_video {
            1.0
        } else {
            self.theme.background_opacity
        };
        Arc::new(Scene {
            size,
            background,
            background_opacity,
            current,
            outgoing,
            transition: self.theme.transition,
            blank: self.present.blank,
            now_secs: now.saturating_duration_since(self.epoch).as_secs_f32(),
        })
    }
}
