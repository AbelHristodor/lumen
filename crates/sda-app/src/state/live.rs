//! What is live right now and how it is drawn. The Live strip and the
//! projector both read this state and build a `Scene` from it.

use crate::msg::BackgroundAsset;
use image::RgbaImage;
use sda_core::bible::Bible;
use sda_core::present::Presentation;
use sda_core::program::Look;
use sda_core::resolve::{ResolvedSlide, SlideContent, resolve};
use sda_core::theme::{Background, Rgba, Theme, TransitionKind};
use sda_media::{Player, State as PlayState};
use sda_render::{BackgroundState, FrameSource, Layer, Scene};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// What a live Bible presentation reads from. One chapter per live slide.
pub struct Reading {
    pub bible: Arc<Bible>,
    pub book: usize,
    /// The chapter of each slide of `present.slides`, same order and length.
    pub chapters: Vec<u32>,
    /// A step was taken. From then on the title names the slide on screen.
    pub stepped: bool,
    /// The chapter of the slide that was on screen after the last move.
    pub seen_chapter: u32,
    /// How many slides were added in front of the first slide that went live.
    pub before: usize,
    /// The selection when this reading went live. Empty after a chapter change.
    pub picked: BTreeSet<u32>,
}

pub struct LiveState {
    pub present: Presentation,
    /// Set while the live presentation can grow by one verse at either end.
    pub reading: Option<Reading>,
    pub theme: Theme,
    /// The look of a live text point. Wins over `theme` while set. `go`,
    /// `go_deck` and `stop` drop it.
    pub own: Option<Theme>,
    /// The look of the live text point, kept apart from its row so a
    /// removed row still follows the active theme. Dropped with `own`.
    pub look: Option<Look>,
    /// When the last slide change happened. Drives the transition.
    pub started: Option<Instant>,
    /// Counts every change of what the output shows: each slide step, each
    /// swap of the live slides and each theme change. A pending click checks it.
    pub shown: u64,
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
            reading: None,
            theme: Theme::default(),
            own: None,
            look: None,
            started: None,
            shown: 0,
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
        let before = self.marks();
        self.theme = theme;
        self.restyled(before);
    }

    /// Show the live point under its own look, or under `theme` with `None`.
    pub fn set_own(&mut self, theme: Option<Theme>) {
        if self.own == theme {
            return;
        }
        let before = self.marks();
        self.own = theme;
        self.restyled(before);
    }

    /// The theme the output draws with: `own` when set, else `theme`.
    pub fn shown_theme(&self) -> &Theme {
        self.own.as_ref().unwrap_or(&self.theme)
    }

    /// The background `video` decodes. A text point over a picture keeps
    /// the video of the theme, so the theme comes back with no black gap.
    pub fn video_for(&self) -> &Background {
        match self.own.as_ref().map(|t| &t.background) {
            Some(bg @ Background::Video { .. }) => bg,
            _ => &self.theme.background,
        }
    }

    fn marks(&self) -> (Background, Background) {
        (
            self.shown_theme().background.clone(),
            self.video_for().clone(),
        )
    }

    /// After `theme` or `own` changed from `before`. Drops a decoder that no
    /// longer fits and the load marks of a background no longer shown.
    fn restyled(&mut self, before: (Background, Background)) {
        self.drop_stale(before);
        self.clear_cache();
        self.prune_bitmaps();
        self.changed();
    }

    fn drop_stale(&mut self, (shown, video): (Background, Background)) {
        if *self.video_for() != video {
            self.video = None;
        }
        if self.shown_theme().background != shown {
            self.started_for = None;
            self.failed_for = None;
        }
    }

    /// Drop the look of a text point. No prune, so the next point keeps a
    /// picture it shares with this one.
    fn clear_own(&mut self) {
        let before = self.marks();
        self.own = None;
        self.look = None;
        self.drop_stale(before);
        self.clear_cache();
    }

    /// Drop every decoded image the current presentation and themes do not
    /// use, so old as is slides and old image backgrounds free their memory.
    fn prune_bitmaps(&mut self) {
        let path = |t: &Theme| match &t.background {
            Background::Image(p) | Background::Video { path: p } => Some(p.clone()),
            _ => None,
        };
        let backgrounds = [path(&self.theme), self.own.as_ref().and_then(path)];
        let slides = &self.present.slides;
        self.bitmaps.retain(|path, _| {
            backgrounds.iter().any(|b| b.as_ref() == Some(path))
                || slides.iter().any(
                    |s| matches!(s, SlideContent::Bitmap(p) | SlideContent::Image(p) if p == path),
                )
        });
    }

    /// True when the background needs a worker: a video with no decoder
    /// and no still yet, or an image not decoded yet. False while a worker
    /// runs for it or after one failed for it.
    pub fn background_pending(&self) -> bool {
        let bg = &self.shown_theme().background;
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
        self.started_for = Some(self.shown_theme().background.clone());
    }

    /// The worker for `for_background` failed. Ignored when the theme moved
    /// on, else the file is not retried until the background changes.
    pub fn background_failed(&mut self, for_background: &Background) {
        if self.shown_theme().background == *for_background {
            self.started_for = None;
            self.failed_for = Some(for_background.clone());
        }
    }

    /// Put a worker result in place. Ignored when neither the shown
    /// background nor the kept video wants it any more.
    pub fn install_background(&mut self, for_background: &Background, asset: BackgroundAsset) {
        if self.shown_theme().background != *for_background && self.video_for() != for_background {
            return;
        }
        if self.started_for.as_ref() == Some(for_background) {
            self.started_for = None;
        }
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
        if self.video.is_some() || self.video_for() != other.video_for() {
            return;
        }
        if let (Background::Video { .. }, Some(src)) = (self.video_for(), &other.video) {
            self.video = Some(src.clone());
        }
    }

    /// Set the live title. The footer draws it, so cached slides go stale.
    pub fn set_title(&mut self, title: String) {
        if self.present.title != title {
            self.present.title = title;
            self.clear_cache();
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
        self.changed();
    }

    /// The output changed. No transition starts here.
    fn changed(&mut self) {
        self.shown += 1;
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
        self.reading = None;
        self.clear_cache();
        self.prune_bitmaps();
        self.clear_own();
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
        self.reading = None;
        if slides.is_empty() {
            self.stop();
            return;
        }
        self.present.index = index.min(slides.len() - 1);
        self.present.slides = slides;
        self.clear_cache();
        self.prune_bitmaps();
        self.sync_player();
        self.changed();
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
        self.reading = None;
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
        self.clear_own();
        self.step(prev);
    }

    /// Read on from the presentation that is live now. Every slide is in `chapter`.
    pub fn read(&mut self, bible: Arc<Bible>, book: usize, chapter: u32) {
        self.reading = Some(Reading {
            bible,
            book,
            chapters: vec![chapter; self.present.slides.len()],
            stepped: false,
            seen_chapter: chapter,
            before: 0,
            picked: BTreeSet::new(),
        });
    }

    /// Add a slide at the end and move to it from any live slide.
    pub fn append(&mut self, slide: SlideContent, chapter: u32) {
        if self.reading.is_none() {
            return;
        }
        let prev = self.snapshot();
        if let Some(r) = &mut self.reading {
            r.chapters.push(chapter);
            r.stepped = true;
        }
        self.present.slides.push(slide);
        self.present.index = self.present.slides.len() - 1;
        self.sync_player();
        self.step(prev);
    }

    /// Add a slide in front and show it.
    pub fn prepend(&mut self, slide: SlideContent, chapter: u32) {
        if self.reading.is_none() {
            return;
        }
        let prev = self.snapshot();
        if let Some(r) = &mut self.reading {
            r.chapters.insert(0, chapter);
            r.stepped = true;
            r.before += 1;
        }
        self.present.slides.insert(0, slide);
        self.present.index = 0;
        // The cache is keyed by slide index and every index moved.
        self.clear_cache();
        self.sync_player();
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
        let transition = self.shown_theme().transition;
        if transition.kind == TransitionKind::None {
            return None;
        }
        let duration = transition.duration_ms as f32 / 1000.0;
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
        self.started.is_some() || self.shown_theme().background.is_animated() || video
    }

    fn footer(&self) -> Option<&str> {
        self.shown_theme()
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
        let theme = self.shown_theme();
        let key = (index, theme.cache_key());
        let mut cache = self.resolved.lock().ok()?;
        let slide = match cache.get(&key) {
            Some(s) => s.clone(),
            None => {
                let s = Arc::new(resolve(theme, content, self.footer())?);
                cache.insert(key, s.clone());
                s
            }
        };
        Some(Layer::Text(slide))
    }

    fn background(&self) -> BackgroundState {
        match &self.shown_theme().background {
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
            self.shown_theme().background_opacity
        };
        Arc::new(Scene {
            size,
            background,
            background_opacity,
            current,
            outgoing,
            transition: self.shown_theme().transition,
            blank: self.present.blank,
            now_secs: now.saturating_duration_since(self.epoch).as_secs_f32(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verse(n: u32) -> SlideContent {
        SlideContent::Verses {
            reference: format!("X 1:{n}"),
            verses: vec![(n, "t".into())],
            stacked: false,
        }
    }

    fn bible() -> Arc<Bible> {
        Arc::new(Bible {
            code: "x".into(),
            books: Vec::new(),
        })
    }

    fn reading_live() -> LiveState {
        let mut live = LiveState::new(Theme::default());
        live.go(Presentation {
            slides: vec![verse(3), verse(4)],
            ..Presentation::default()
        });
        live.read(bible(), 0, 1);
        // Distinct chapters so a test sees their order.
        live.reading.as_mut().unwrap().chapters = vec![1, 2];
        live
    }

    #[test]
    fn append_adds_a_slide_at_the_end_and_shows_it_with_a_transition() {
        let mut live = reading_live();
        live.next();
        live.started = None;
        live.append(verse(5), 3);
        assert_eq!(live.present.slides.len(), 3);
        assert_eq!(live.present.index, 2);
        assert_eq!(live.present.current(), Some(&verse(5)));
        assert_eq!(live.outgoing, Some(verse(4)));
        assert!(live.started.is_some());
        assert_eq!(live.reading.as_ref().unwrap().chapters, [1, 2, 3]);
    }

    #[test]
    fn append_from_the_first_slide_shows_the_new_slide() {
        let mut live = reading_live();
        live.started = None;
        live.append(verse(5), 3);
        assert_eq!(live.present.index, 2);
        assert_eq!(live.present.current(), Some(&verse(5)));
        assert_eq!(live.outgoing, Some(verse(3)));
        assert!(live.started.is_some());
    }

    #[test]
    fn prepend_adds_a_slide_in_front_and_shows_it_with_a_transition() {
        let mut live = reading_live();
        live.started = None;
        live.prepend(verse(2), 7);
        assert_eq!(live.present.index, 0);
        assert_eq!(live.present.current(), Some(&verse(2)));
        assert_eq!(live.present.slides[1], verse(3));
        assert_eq!(live.outgoing, Some(verse(3)));
        assert!(live.started.is_some());
        let r = live.reading.as_ref().unwrap();
        assert_eq!(r.before, 1);
        assert_eq!(r.chapters, [7, 1, 2]);
    }

    #[test]
    fn a_new_presentation_and_stop_drop_the_reading() {
        let mut live = reading_live();
        live.go(Presentation {
            slides: vec![verse(1)],
            ..Presentation::default()
        });
        assert!(live.reading.is_none());
        let mut live = reading_live();
        live.stop();
        assert!(live.reading.is_none());
        let mut live = reading_live();
        live.replace_slides(vec![verse(9)], 0);
        assert!(live.reading.is_none());
    }

    #[test]
    fn stop_with_nothing_loaded_drops_the_reading() {
        let mut live = LiveState::new(Theme::default());
        live.read(bible(), 0, 1);
        live.stop();
        assert!(live.reading.is_none());
    }

    #[test]
    fn append_and_prepend_do_nothing_without_a_reading() {
        let mut live = LiveState::new(Theme::default());
        live.go(Presentation {
            slides: vec![verse(3)],
            ..Presentation::default()
        });
        live.started = None;
        live.append(verse(4), 1);
        live.prepend(verse(2), 1);
        assert_eq!(live.present.slides, [verse(3)]);
        assert_eq!(live.present.index, 0);
        assert!(live.started.is_none());
        assert!(live.reading.is_none());
    }

    #[test]
    fn the_video_of_the_theme_runs_on_under_a_picture_and_shows_at_once_after() {
        let video = Background::Video {
            path: PathBuf::from("/tmp/bg.mp4"),
        };
        let mut live = LiveState::new(Theme {
            background: video.clone(),
            ..Theme::default()
        });
        live.install_background(&video, BackgroundAsset::Video(FrameSource::new((16, 9))));
        live.go(Presentation {
            slides: vec![verse(1)],
            ..Presentation::default()
        });
        live.set_own(Some(Theme {
            background: Background::Image(PathBuf::from("/tmp/bg.png")),
            ..live.theme.clone()
        }));
        assert!(live.video.is_some());
        let now = Instant::now();
        assert!(matches!(
            live.scene((16, 9), now).background,
            BackgroundState::Solid(_)
        ));
        live.go(Presentation {
            slides: vec![verse(2)],
            ..Presentation::default()
        });
        assert!(live.own.is_none());
        assert!(!live.background_pending());
        assert!(matches!(
            live.scene((16, 9), now).background,
            BackgroundState::Video(_)
        ));
    }

    #[test]
    fn a_text_point_with_its_own_video_drops_it_when_it_leaves() {
        let mut live = LiveState::new(Theme::default());
        let own = Background::Video {
            path: PathBuf::from("/tmp/own.mp4"),
        };
        live.go(Presentation {
            slides: vec![verse(1)],
            ..Presentation::default()
        });
        live.set_own(Some(Theme {
            background: own.clone(),
            ..Theme::default()
        }));
        live.install_background(&own, BackgroundAsset::Video(FrameSource::new((16, 9))));
        assert!(live.video.is_some());
        live.stop();
        assert!(live.own.is_none());
        assert!(live.video.is_none());
    }

    #[test]
    fn append_keeps_blank_on() {
        let mut live = reading_live();
        live.next();
        live.blank();
        live.append(verse(5), 1);
        assert!(live.present.blank);
        assert_eq!(live.present.current(), Some(&verse(5)));
    }
}
