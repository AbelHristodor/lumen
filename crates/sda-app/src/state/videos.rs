//! Videos tab state. Owned by the Videos tab task. Probe and download run
//! off the UI thread and come back as `VideosMsg` events.

use crate::app::App;
use crate::msg::{Msg, VideosMsg};
use ::image::RgbaImage;
use iced::Task;
use iced::futures::channel::mpsc;
use iced::futures::{StreamExt, stream};
use iced::widget::image;
use sda_core::deck::Deck;
use sda_core::downloader::{self, DownloadEvent, DownloadRecord, Probe};
use sda_core::library;
use sda_core::media::{self, Kind};
use sda_core::present::{Presentation, Source};
use sda_core::resolve::{ResolvedSlide, SlideContent, resolve};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

/// Download records kept, newest first.
pub const DOWNLOADS_CAP: usize = 50;

/// A deck item id and a theme cache key.
type PreviewKey = (u64, u64);

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Probing,
    Ready,
    Downloading,
    Done(PathBuf),
    Failed,
}

/// A row drag in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    /// The dragged item.
    pub id: u64,
    /// The item order from before the press, for Esc.
    pub before: Vec<u64>,
}

/// The sound loaded in the music player of the Live strip.
pub struct Music {
    /// The deck item it belongs to.
    pub id: u64,
    pub path: PathBuf,
    /// `None` while it opens.
    pub player: Option<Arc<sda_media::Player>>,
    /// Seconds under the music seek bar while it is dragged.
    pub scrub: Option<f32>,
}

pub struct VideosState {
    pub url: String,
    pub probe: Option<Probe>,
    pub format_id: Option<String>,
    /// Empty until first used, then the config folder or the OS Downloads.
    pub dir: PathBuf,
    pub phase: Phase,
    pub percent: f32,
    pub speed: String,
    pub eta: String,
    pub title: String,
    pub message: String,
    /// Decoded probe thumbnail. Empty until fetched or when the fetch failed.
    pub thumbnail: Option<image::Handle>,
    /// The media deck. Lives for the session only.
    pub deck: Deck,
    /// Index of the selected deck row.
    pub selected: Option<usize>,
    /// Decoded deck images by path. The live state prunes its own map, so
    /// the deck keeps these and shares the `Arc` on Present.
    pub images: HashMap<PathBuf, Arc<RgbaImage>>,
    /// Row thumbnails by item id.
    pub thumbs: HashMap<u64, image::Handle>,
    /// Video durations by item id.
    pub durations: HashMap<u64, Duration>,
    /// Item ids waiting for their loader.
    queue: VecDeque<u64>,
    /// True while one loader runs.
    loading: bool,
    /// Pptx item ids waiting for their render.
    render_queue: VecDeque<u64>,
    /// True while one pptx render runs.
    rendering: bool,
    /// Files of the last add that are not media.
    pub skipped: usize,
    /// Clear was pressed once and waits for the second press.
    pub confirm_clear: bool,
    /// The row drag in progress.
    pub drag: Option<Drag>,
    /// Files hover over the window. The deck card shows an accent edge.
    pub hover: bool,
    /// The preview player. `Present` hands this same `Arc` to the live state.
    pub player: Option<Arc<sda_media::Player>>,
    pub opening: bool,
    /// Why the last open failed, shown under the picker.
    pub error: Option<String>,
    /// Playback volume, 0.0 to 1.0, from the config.
    pub volume: f32,
    /// Seconds under the seek slider while it is dragged.
    pub scrub: Option<f32>,
    /// The sound row loaded in the music player. Only another sound row
    /// replaces it.
    pub music: Option<Music>,
    /// The resolved first page of the previewed pptx by item id and theme
    /// key, so the renderer sees one `Arc` and keeps its texture.
    preview_text: Mutex<Option<(PreviewKey, Arc<ResolvedSlide>)>>,
}

impl Default for VideosState {
    fn default() -> Self {
        VideosState {
            url: String::new(),
            probe: None,
            format_id: None,
            dir: PathBuf::new(),
            phase: Phase::default(),
            percent: 0.0,
            speed: String::new(),
            eta: String::new(),
            title: String::new(),
            message: String::new(),
            thumbnail: None,
            deck: Deck::default(),
            selected: None,
            images: HashMap::new(),
            thumbs: HashMap::new(),
            durations: HashMap::new(),
            queue: VecDeque::new(),
            loading: false,
            render_queue: VecDeque::new(),
            rendering: false,
            skipped: 0,
            confirm_clear: false,
            drag: None,
            hover: false,
            player: None,
            opening: false,
            error: None,
            volume: 1.0,
            scrub: None,
            music: None,
            preview_text: Mutex::new(None),
        }
    }
}

/// The largest picture the live output needs, the output with the most
/// pixels or 1080p.
pub fn projector_size(app: &App) -> (u32, u32) {
    crate::state::projector::outputs(app)
        .into_iter()
        .filter_map(|i| app.displays.iter().find(|d| d.index == i))
        .map(|d| {
            let (_, _, w, h) = d.rect;
            ((w as f32 * d.scale) as u32, (h as f32 * d.scale) as u32)
        })
        .max_by_key(|(w, h)| *w as u64 * *h as u64)
        .unwrap_or((1920, 1080))
}

/// True while the preview needs the frame clock: it plays, or it is
/// paused and its segment can still show its first frame.
pub fn preview_playing(app: &App) -> bool {
    app.videos
        .player
        .as_ref()
        .is_some_and(|p| p.state() == sda_media::State::Playing || p.frame_pending())
}

/// How often the strip refreshes while the music plays.
pub const MUSIC_TICK: Duration = Duration::from_millis(250);

/// The open player of the loaded sound.
pub fn music_player(app: &App) -> Option<&Arc<sda_media::Player>> {
    app.videos.music.as_ref()?.player.as_ref()
}

pub fn music_playing(app: &App) -> bool {
    music_player(app).is_some_and(|p| p.state() == sda_media::State::Playing)
}

fn plays(p: &Option<Arc<sda_media::Player>>) -> bool {
    p.as_ref()
        .is_some_and(|p| p.state() == sda_media::State::Playing)
}

/// Pause the music when the preview video or the live video plays.
pub fn one_sound(app: &mut App) {
    if music_playing(app)
        && (plays(&app.videos.player) || plays(&app.live.player))
        && let Some(p) = music_player(app)
    {
        p.pause();
    }
}

/// Per frame. The live state ticks the same player when it is live. A
/// second tick in one frame is harmless.
pub fn tick(app: &App) {
    if let Some(p) = &app.videos.player {
        p.tick();
    }
}

/// Whether a pptx render runs and how many wait behind it.
pub fn renders(app: &App) -> (bool, usize) {
    (app.videos.rendering, app.videos.render_queue.len())
}

/// True while the media deck is what is live.
pub fn deck_live(app: &App) -> bool {
    app.live.present.source == Source::Deck
}

/// The deck item the live slide belongs to.
pub fn live_item(app: &App) -> Option<usize> {
    if !deck_live(app) {
        return None;
    }
    app.videos.deck.item_of_slide(app.live.present.index)
}

/// The frame the preview card draws for the selected item. `None` while
/// its image or its player is not ready.
pub fn preview_scene(app: &App) -> Option<Arc<sda_render::Scene>> {
    use sda_render::{BackgroundState, Layer, Scene};
    let v = &app.videos;
    let item = v.deck.items().get(v.selected?)?;
    let layer = match item.slides.first()? {
        SlideContent::Image(p) => Layer::Image(v.images.get(p)?.clone()),
        SlideContent::Video(_) => Layer::Video(v.player.as_ref()?.frames()),
        SlideContent::Bitmap(p) => {
            let layer = Layer::Bitmap(v.images.get(p)?.clone());
            return Some(super::present::still(
                &app.live.theme,
                &app.live.bitmaps,
                layer,
                (1280, 720),
            ));
        }
        page @ SlideContent::Styled(_) => {
            let theme = &app.live.theme;
            let key = (item.id, theme.cache_key());
            let mut cache = v.preview_text.lock().ok()?;
            let slide = match cache.as_ref().filter(|(k, _)| *k == key) {
                Some((_, slide)) => slide.clone(),
                None => {
                    let slide = Arc::new(resolve(theme, page, None)?);
                    *cache = Some((key, slide.clone()));
                    slide
                }
            };
            return Some(super::present::still(
                theme,
                &app.live.bitmaps,
                Layer::Text(slide),
                (1280, 720),
            ));
        }
        SlideContent::Verses { .. } => return None,
    };
    Some(Arc::new(Scene {
        size: (1280, 720),
        background: BackgroundState::Solid(sda_core::theme::Rgba::BLACK),
        background_opacity: 1.0,
        current: Some(layer),
        outgoing: None,
        transition: sda_core::theme::Transition::default(),
        blank: false,
        now_secs: 0.0,
    }))
}

/// True while the selected item is still getting ready for its preview:
/// a video that opens, an image that decodes, a pptx that loads. A sound
/// has no preview.
pub fn preview_waiting(app: &App) -> bool {
    let v = &app.videos;
    let Some(item) = v.selected.and_then(|i| v.deck.items().get(i)) else {
        return false;
    };
    item.kind != Kind::Audio
        && item.error.is_none()
        && v.error.is_none()
        && (v.opening || item.kind != Kind::Video)
}

fn selected_path(app: &App) -> Option<PathBuf> {
    let v = &app.videos;
    v.deck.items().get(v.selected?).map(|i| i.path.clone())
}

/// Hand the decoded deck images to the live state. Clones of an `Arc`.
fn share_images(app: &mut App) {
    let images = app
        .videos
        .images
        .iter()
        .map(|(p, i)| (p.clone(), i.clone()));
    app.live.bitmaps.extend(images);
}

/// Change the deck through `f`. A live deck gets the new slides at once
/// and keeps the slide on screen, found again by item and page.
pub(super) fn edit_deck(app: &mut App, f: impl FnOnce(&mut Deck)) {
    let live = deck_live(app);
    let at = live
        .then(|| app.videos.deck.position_of(app.live.present.index))
        .flatten();
    f(&mut app.videos.deck);
    if !live {
        return;
    }
    let deck = &app.videos.deck;
    let found = at.and_then(|(id, page)| deck.slide_at(id, page));
    // The live item lost its slides. The same index now shows the next item.
    let index = found.unwrap_or(app.live.present.index);
    let slides = deck.slides();
    share_images(app);
    app.live.replace_slides(slides, index);
    if found.is_none() {
        follow_live(app);
    }
}

/// After a live slide change on the deck. The selection, the Live strip
/// title and the transport follow the live slide.
pub fn follow_live(app: &mut App) {
    let Some(i) = live_item(app) else {
        return;
    };
    let item = &app.videos.deck.items()[i];
    let (name, path) = (item.name(), item.path.clone());
    app.live.present.title = name;
    let v = &mut app.videos;
    v.selected = Some(i);
    v.scrub = None;
    v.opening = false;
    v.error = None;
    v.player = app.live.player.clone().filter(|p| p.file() == path);
}

/// Show `error` on the row of the live item.
pub fn note_live(app: &mut App, error: String) {
    let Some(i) = live_item(app) else {
        return;
    };
    let id = app.videos.deck.items()[i].id;
    if let Some(item) = app.videos.deck.item_mut(id) {
        item.note = Some(error);
    }
}

/// Drop the note on the row of the live item, after its player opened.
pub fn clear_live_note(app: &mut App) {
    let Some(i) = live_item(app) else {
        return;
    };
    let id = app.videos.deck.items()[i].id;
    if let Some(item) = app.videos.deck.item_mut(id) {
        item.note = None;
    }
}

fn thumb_handle(img: &RgbaImage) -> image::Handle {
    image::Handle::from_rgba(img.width(), img.height(), img.as_raw().clone())
}

/// Mark item `id` as failed. It keeps its row and loses its slides.
fn fail(app: &mut App, id: u64, error: String) {
    log::warn!("media item failed to load: {error}");
    edit_deck(app, |deck| {
        if let Some(item) = deck.item_mut(id) {
            item.slides.clear();
            item.error = Some(error);
        }
    });
}

/// Add files and the media inside folders to the end of the deck.
fn add(app: &mut App, paths: Vec<PathBuf>) -> Task<Msg> {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            files.extend(media::list_media(&p));
        } else {
            files.push(p);
        }
    }
    let mut ids = Vec::new();
    let mut skipped = 0;
    edit_deck(app, |deck| {
        for p in files {
            match media::kind_of(&p) {
                Some(kind) => ids.push(deck.push(p, kind)),
                None => skipped += 1,
            }
        }
    });
    let v = &mut app.videos;
    v.skipped += skipped;
    v.confirm_clear = false;
    v.queue.extend(ids);
    let first = v.selected.is_none() && !v.deck.is_empty();
    let selected = if first { select(app, 0, true) } else { Task::none() };
    Task::batch([selected, load_next(app)])
}

/// Start the loader of the next queued item. One file loads at a time, so
/// a drop of 200 photos never decodes them all at once.
fn load_next(app: &mut App) -> Task<Msg> {
    if app.videos.loading {
        return Task::none();
    }
    let max = projector_size(app);
    let v = &mut app.videos;
    while let Some(id) = v.queue.pop_front() {
        let Some(item) = v.deck.items().iter().find(|i| i.id == id) else {
            continue;
        };
        let path = item.path.clone();
        let task = match item.kind {
            Kind::Image => crate::workers::load_image(id, path, max),
            Kind::Video => crate::workers::video_meta(id, path),
            Kind::Audio => crate::workers::audio_meta(id, path),
            Kind::Pptx => crate::workers::deck_pptx(id, path),
        };
        v.loading = true;
        return task;
    }
    Task::none()
}

/// Start the render of the next queued pptx. One render runs at a time,
/// so two copies of one file never write the same cache folder together.
/// The second copy then finds the finished cache and only decodes it.
fn render_next(app: &mut App) -> Task<Msg> {
    if app.videos.rendering {
        return Task::none();
    }
    let Some(conv) = app.core.converter.clone() else {
        app.videos.render_queue.clear();
        return Task::none();
    };
    let cache = app.core.paths.asis_cache.clone();
    let v = &mut app.videos;
    while let Some(id) = v.render_queue.pop_front() {
        let Some(i) = v.deck.index_of(id) else {
            continue;
        };
        let path = v.deck.items()[i].path.clone();
        v.rendering = true;
        return crate::workers::deck_pptx_render(id, conv, path, cache);
    }
    Task::none()
}

/// The row thumbnail of a rendered page, inside `THUMB` with its aspect.
fn page_thumb(page: &RgbaImage) -> RgbaImage {
    let (w, h) = sda_media::decode::fit_size(page.dimensions(), crate::workers::THUMB);
    ::image::imageops::thumbnail(page, w, h)
}

/// Select row `i` and get its preview ready. A video opens a preview
/// player, or shares the live one when it is the live slide. A sound
/// loads the music player instead, but only when `music` is set.
fn select(app: &mut App, i: usize, music: bool) -> Task<Msg> {
    let Some(item) = app.videos.deck.items().get(i) else {
        return Task::none();
    };
    let ok = item.error.is_none();
    let sound = item.kind == Kind::Audio && ok;
    let video = item.kind == Kind::Video && ok;
    let (id, path) = (item.id, item.path.clone());
    let live = app
        .live
        .player
        .clone()
        .filter(|p| live_item(app) == Some(i) && p.file() == path);
    let max = projector_size(app);
    let v = &mut app.videos;
    v.selected = Some(i);
    v.scrub = None;
    v.error = None;
    if !video {
        v.player = None;
        v.opening = false;
        if !sound || !music || v.music.as_ref().is_some_and(|m| m.id == id) {
            return Task::none();
        }
        v.music = Some(Music {
            id,
            path: path.clone(),
            player: None,
            scrub: None,
        });
        return crate::workers::open_music(id, path);
    }
    if let Some(p) = live {
        v.player = Some(p);
        v.opening = false;
        return Task::none();
    }
    if v.player.as_ref().is_some_and(|p| p.file() == path) {
        return Task::none();
    }
    v.player = None;
    v.opening = true;
    crate::workers::open_video(path, max)
}

/// True when a row has `path` as its file or as one of its pages.
fn in_use(deck: &Deck, path: &Path) -> bool {
    deck.items().iter().any(|item| {
        item.path == path
            || item
                .slides
                .iter()
                .any(|s| matches!(s, SlideContent::Bitmap(p) if p == path))
    })
}

/// Remove row `i`. The live item stays.
fn remove(app: &mut App, i: usize) -> Task<Msg> {
    if live_item(app) == Some(i) {
        return Task::none();
    }
    let mut gone = None;
    edit_deck(app, |deck| gone = deck.remove(i));
    let Some(item) = gone else {
        return Task::none();
    };
    let v = &mut app.videos;
    v.confirm_clear = false;
    if v.music.as_ref().is_some_and(|m| m.id == item.id) {
        v.music = None;
    }
    v.thumbs.remove(&item.id);
    v.durations.remove(&item.id);
    let pages = item.slides.iter().filter_map(|s| match s {
        SlideContent::Bitmap(page) => Some(page),
        _ => None,
    });
    for path in std::iter::once(&item.path).chain(pages) {
        if !in_use(&v.deck, path) {
            v.images.remove(path);
        }
    }
    let Some(sel) = v.selected else {
        return Task::none();
    };
    if v.deck.is_empty() {
        v.selected = None;
        v.player = None;
        v.opening = false;
        return Task::none();
    }
    if sel == i {
        let next = i.min(v.deck.len() - 1);
        // The operator never chose this row, so it never swaps the music.
        return select(app, next, false);
    }
    if sel > i {
        v.selected = Some(sel - 1);
    }
    Task::none()
}

/// Send the deck live, starting at the first slide of item `item`.
fn present_from(app: &mut App, item: usize) -> Task<Msg> {
    let deck = &app.videos.deck;
    let slides = deck.slides();
    let has_slides = deck.items().get(item).is_some_and(|i| !i.slides.is_empty());
    if !has_slides {
        return Task::none();
    }
    let start = deck.slide_range(item).start.min(slides.len() - 1);
    let mut p = Presentation::default();
    p.load(String::new(), None, slides, Source::Deck);
    p.jump(start + 1);
    share_images(app);
    let player = app.videos.player.clone();
    app.live.go_deck(p, player);
    follow_live(app);
    let max = projector_size(app);
    crate::workers::live_video(&mut app.live, max)
}

/// The folder downloads go to. Falls back to the config when `dir` is unset.
pub fn dir(app: &App) -> PathBuf {
    if app.videos.dir.as_os_str().is_empty() {
        library::downloads_dir(&app.core.cfg)
    } else {
        app.videos.dir.clone()
    }
}

pub fn update(app: &mut App, msg: VideosMsg) -> Task<Msg> {
    let v = &mut app.videos;
    match msg {
        VideosMsg::Url(u) => v.url = u,
        VideosMsg::Fetch => {
            let url = v.url.trim().to_string();
            // A probe or a download is still running. Starting another probe
            // would clear the state the running job reports into.
            if url.is_empty() || matches!(v.phase, Phase::Probing | Phase::Downloading) {
                return Task::none();
            }
            v.phase = Phase::Probing;
            v.probe = None;
            v.format_id = None;
            v.thumbnail = None;
            v.message.clear();
            return probe(url);
        }
        VideosMsg::Probed(Ok(p)) => {
            v.format_id = p.qualities.first().map(|q| q.format_id.clone());
            v.title = p.title.clone();
            let thumb = p.thumbnail.clone();
            v.probe = Some(p);
            v.phase = Phase::Ready;
            if let Some(url) = thumb {
                return thumbnail(url);
            }
        }
        VideosMsg::Thumbnail(bytes) => {
            // Drop a late thumbnail when the probe it belongs to is gone.
            if v.probe.is_some() {
                v.thumbnail = bytes.map(image::Handle::from_bytes);
            }
        }
        VideosMsg::Probed(Err(e)) => {
            v.phase = Phase::Failed;
            v.message = format!("{}{e}", app.core.strings.download_failed_prefix);
        }
        VideosMsg::Quality(id) => v.format_id = Some(id),
        VideosMsg::ChooseFolder => {
            let start = dir(app);
            return Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_directory(start)
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                |p| Msg::Videos(VideosMsg::FolderChosen(p)),
            );
        }
        VideosMsg::FolderChosen(Some(p)) => {
            v.dir = p.clone();
            app.core.cfg.download_dir = Some(p.to_string_lossy().into_owned());
            app.core.save_cfg();
        }
        VideosMsg::FolderChosen(None) => {}
        VideosMsg::Download => {
            if v.probe.is_none() || v.phase == Phase::Downloading {
                return Task::none();
            }
            v.phase = Phase::Downloading;
            v.percent = 0.0;
            v.speed.clear();
            v.eta.clear();
            v.message.clear();
            let url = v.url.trim().to_string();
            let format_id = v.format_id.clone();
            return download(url, format_id, dir(app));
        }
        VideosMsg::Event(ev) => match ev {
            DownloadEvent::Resolving => {
                v.phase = Phase::Downloading;
                v.message = app.core.strings.setting_up_downloader.clone();
            }
            DownloadEvent::Title(t) => v.title = t,
            DownloadEvent::Progress(p) => {
                v.message.clear();
                v.percent = p.percent;
                v.speed = p.speed;
                v.eta = p.eta;
                if !p.title.is_empty() {
                    v.title = p.title;
                }
            }
            DownloadEvent::Done { path } => {
                v.percent = 100.0;
                v.phase = Phase::Done(path.clone());
                v.message = app.core.strings.download_complete.clone();
                let at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64);
                // One row per file. A repeat download moves it to the top.
                app.core
                    .downloads
                    .retain(|r| r.path != path || r.title != v.title);
                app.core.downloads.insert(
                    0,
                    DownloadRecord {
                        title: v.title.clone(),
                        path,
                        at,
                    },
                );
                app.core.downloads.truncate(DOWNLOADS_CAP);
                app.core.save_downloads();
            }
            DownloadEvent::Failed { message } => {
                v.phase = Phase::Failed;
                v.message = format!("{}{message}", app.core.strings.download_failed_prefix);
            }
        },
        VideosMsg::Ended => {
            // The worker went away without a Done or a Failed. Never leave the
            // tab stuck on Downloading.
            if v.phase == Phase::Downloading {
                v.phase = Phase::Failed;
                v.message = format!("{}yt-dlp", app.core.strings.download_failed_prefix);
            }
        }
        VideosMsg::Add => {
            v.skipped = 0;
            let start = selected_path(app)
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| dir(app));
            return Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_directory(start)
                        .pick_files()
                        .await
                        .map(|hs| hs.iter().map(|h| h.path().to_path_buf()).collect())
                        .unwrap_or_default()
                },
                |p: Vec<PathBuf>| Msg::Videos(VideosMsg::FilesChosen(p)),
            );
        }
        VideosMsg::FilesChosen(paths) => return add(app, paths),
        VideosMsg::Select(i) => {
            v.confirm_clear = false;
            return select(app, i, true);
        }
        VideosMsg::Press(i) => {
            v.confirm_clear = false;
            let Some(id) = v.deck.items().get(i).map(|item| item.id) else {
                return Task::none();
            };
            v.drag = Some(Drag {
                id,
                before: v.deck.ids(),
            });
            return select(app, i, true);
        }
        VideosMsg::Enter(to) => {
            let Some(from) = v.drag.as_ref().and_then(|d| v.deck.index_of(d.id)) else {
                return Task::none();
            };
            if from != to && to < v.deck.len() {
                edit_deck(app, |deck| deck.move_item(from, to));
                app.videos.selected = Some(to);
            }
        }
        VideosMsg::Release => v.drag = None,
        VideosMsg::CancelDrag => {
            v.confirm_clear = false;
            if let Some(drag) = v.drag.take() {
                edit_deck(app, |deck| deck.reorder(&drag.before));
                app.videos.selected = app.videos.deck.index_of(drag.id);
            }
        }
        VideosMsg::MoveSelection(by) => {
            let len = v.deck.len();
            if len == 0 {
                return Task::none();
            }
            let cur = v.selected.unwrap_or(0) as i64;
            let next = (cur + by as i64).clamp(0, len as i64 - 1) as usize;
            return select(app, next, true);
        }
        VideosMsg::MoveSelected(by) => {
            let Some(from) = v.selected else {
                return Task::none();
            };
            let to = (from as i64 + by as i64).clamp(0, v.deck.len() as i64 - 1) as usize;
            edit_deck(app, |deck| deck.move_item(from, to));
            app.videos.selected = Some(to);
        }
        VideosMsg::Remove(i) => return remove(app, i),
        VideosMsg::RemoveSelected => {
            if let Some(i) = v.selected {
                return remove(app, i);
            }
        }
        VideosMsg::Clear => {
            if deck_live(app) || app.videos.deck.is_empty() {
                return Task::none();
            }
            let v = &mut app.videos;
            if !v.confirm_clear {
                v.confirm_clear = true;
                return Task::none();
            }
            v.deck.clear();
            v.selected = None;
            v.images.clear();
            v.thumbs.clear();
            v.durations.clear();
            v.queue.clear();
            v.render_queue.clear();
            v.skipped = 0;
            v.confirm_clear = false;
            v.drag = None;
            v.player = None;
            v.opening = false;
            v.error = None;
            v.music = None;
        }
        VideosMsg::ImageLoaded(id, result) => {
            v.loading = false;
            match result {
                Ok(img) => {
                    if let Some(i) = v.deck.index_of(id) {
                        let path = v.deck.items()[i].path.clone();
                        v.images.insert(path, img.full);
                        v.thumbs.insert(id, thumb_handle(&img.thumb));
                        // A live deck draws the image as soon as it is decoded.
                        edit_deck(app, |_| {});
                    }
                }
                Err(e) => fail(app, id, e),
            }
            return load_next(app);
        }
        VideosMsg::VideoProbed(id, result) => {
            v.loading = false;
            match result {
                Ok((duration, frame)) => {
                    if v.deck.index_of(id).is_some() {
                        v.durations.insert(id, duration);
                        if let Some(frame) = frame {
                            v.thumbs.insert(id, thumb_handle(&frame));
                        }
                    }
                }
                Err(e) => fail(app, id, e),
            }
            return load_next(app);
        }
        VideosMsg::PptxParsed(id, result) => {
            v.loading = false;
            let render = match result {
                Ok(slides) => {
                    edit_deck(app, |deck| {
                        if let Some(item) = deck.item_mut(id) {
                            item.slides = slides.into_iter().map(SlideContent::Styled).collect();
                        }
                    });
                    app.videos.render_queue.push_back(id);
                    render_next(app)
                }
                Err(e) => {
                    fail(app, id, e);
                    Task::none()
                }
            };
            // The render can take long. The next file loads beside it.
            return Task::batch([render, load_next(app)]);
        }
        VideosMsg::PptxRendered(id, result) => {
            v.rendering = false;
            match result {
                Ok(pages) if v.deck.index_of(id).is_some() => {
                    if let Some((_, first)) = pages.first() {
                        v.thumbs.insert(id, thumb_handle(&page_thumb(first)));
                    }
                    let pngs: Vec<PathBuf> = pages.iter().map(|(p, _)| p.clone()).collect();
                    v.images.extend(pages);
                    edit_deck(app, |deck| {
                        if let Some(item) = deck.item_mut(id) {
                            item.slides = pngs.into_iter().map(SlideContent::Bitmap).collect();
                        }
                    });
                }
                // The row is gone. Its pages are not kept.
                Ok(_) => {}
                Err(e) => {
                    log::warn!("pptx render failed: {e}");
                    if let Some(item) = v.deck.item_mut(id) {
                        item.note = Some(e);
                    }
                }
            }
            return render_next(app);
        }
        // A result for an older selection is dropped. The newer one is
        // still opening.
        VideosMsg::Opened(Ok(player)) => {
            let wanted = selected_path(app).as_deref() == Some(player.file());
            let v = &mut app.videos;
            if v.opening && wanted {
                v.opening = false;
                v.scrub = None;
                player.set_volume(v.volume);
                v.player = Some(player);
            }
        }
        VideosMsg::Opened(Err(e)) => {
            v.scrub = None;
            if v.opening {
                v.opening = false;
                v.error = Some(e);
            }
        }
        // A result for a sound that is no longer loaded is dropped.
        VideosMsg::MusicOpened(id, Ok(player)) => {
            if let Some(m) = v
                .music
                .as_mut()
                .filter(|m| m.id == id && m.player.is_none())
            {
                player.set_volume(v.volume);
                m.player = Some(player);
            }
        }
        VideosMsg::MusicOpened(id, Err(e)) => {
            if v.music.as_ref().is_some_and(|m| m.id == id) {
                v.music = None;
                fail(app, id, e);
            }
        }
        VideosMsg::Toggle => {
            v.scrub = None;
            if let Some(p) = &v.player {
                p.toggle();
            }
        }
        VideosMsg::Scrub(secs) => v.scrub = Some(secs),
        VideosMsg::Seek(secs) => {
            // The release value from the view can lag the last scrub in one batch.
            let target = v.scrub.take().unwrap_or(secs);
            if let Some(p) = &v.player {
                p.seek(Duration::from_secs_f32(target.max(0.0)));
            }
        }
        VideosMsg::Step(by) => {
            v.scrub = None;
            if let Some(p) = &v.player {
                p.step(by);
            }
        }
        VideosMsg::Volume(vol) => {
            v.volume = vol.clamp(0.0, 1.0);
            if let Some(p) = &v.player {
                p.set_volume(v.volume);
            }
            if let Some(p) = v.music.as_ref().and_then(|m| m.player.as_ref()) {
                p.set_volume(v.volume);
            }
            app.core.cfg.video_volume = v.volume;
            app.core.save_cfg();
        }
        VideosMsg::MusicToggle => {
            let Some(m) = v.music.as_mut() else {
                return Task::none();
            };
            m.scrub = None;
            let Some(p) = m.player.clone() else {
                return Task::none();
            };
            if p.state() == sda_media::State::Playing {
                p.pause();
            } else {
                for other in [&v.player, &app.live.player].into_iter().flatten() {
                    other.pause();
                }
                p.play();
            }
        }
        VideosMsg::MusicScrub(secs) => {
            if let Some(m) = v.music.as_mut() {
                m.scrub = Some(secs);
            }
        }
        VideosMsg::MusicSeek(secs) => {
            if let Some(m) = v.music.as_mut() {
                // The release value can lag the last scrub in one batch.
                let target = m.scrub.take().unwrap_or(secs);
                if let Some(p) = &m.player {
                    p.seek(Duration::from_secs_f32(target.max(0.0)));
                }
            }
        }
        VideosMsg::MusicTick => {
            if let Some(p) = music_player(app) {
                p.tick();
            }
        }
        VideosMsg::MusicClose => v.music = None,
        VideosMsg::Present => {
            let i = v.selected.unwrap_or(0);
            return present_from(app, i);
        }
        VideosMsg::PresentFrom(i) => return present_from(app, i),
        VideosMsg::Reveal(p) => {
            if !p.exists() {
                app.core.prune_downloads();
                return Task::none();
            }
            let target = if p.is_file() {
                p.parent().map(PathBuf::from).unwrap_or(p)
            } else {
                p
            };
            if let Err(e) = open::that_detached(&target) {
                log::warn!("reveal failed for {}: {e}", target.display());
            }
        }
    }
    Task::none()
}

/// Ask yt-dlp for the video metadata on a blocking thread.
fn probe(url: String) -> Task<Msg> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || downloader::probe(&url).map_err(|e| e.to_string()))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r)
        },
        |r| Msg::Videos(VideosMsg::Probed(r)),
    )
}

/// Fetch the thumbnail bytes on a blocking thread. Any failure yields `None`.
fn thumbnail(url: String) -> Task<Msg> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || {
                let mut bytes = Vec::new();
                ureq::Agent::config_builder()
                    .timeout_global(Some(Duration::from_secs(30)))
                    .build()
                    .new_agent()
                    .get(&url)
                    .call()
                    .ok()?
                    .into_body()
                    .into_reader()
                    .read_to_end(&mut bytes)
                    .ok()?;
                Some(bytes)
            })
            .await
            .ok()
            .flatten()
        },
        |b| Msg::Videos(VideosMsg::Thumbnail(b)),
    )
}

/// Run yt-dlp on its own thread and stream every event into the app. A panic
/// on the worker becomes a Failed event, and the end of the stream becomes
/// `Ended` so the tab never waits on a dead worker.
fn download(url: String, format_id: Option<String>, dir: PathBuf) -> Task<Msg> {
    let (tx, rx) = mpsc::unbounded();
    std::thread::spawn(move || {
        let emit = |ev| {
            let _ = tx.unbounded_send(ev);
        };
        let run = std::panic::AssertUnwindSafe(|| {
            downloader::start_download(&url, format_id.as_deref(), &dir, emit)
        });
        if let Err(payload) = std::panic::catch_unwind(run) {
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".to_string());
            let _ = tx.unbounded_send(DownloadEvent::Failed { message });
        }
    });
    let events = rx
        .map(|ev| Msg::Videos(VideosMsg::Event(ev)))
        .chain(stream::once(async { Msg::Videos(VideosMsg::Ended) }));
    Task::run(events, |m| m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_thumb_keeps_the_page_aspect() {
        let page = RgbaImage::new(1920, 1440);
        assert_eq!(page_thumb(&page).dimensions(), (120, 90));
    }
}
