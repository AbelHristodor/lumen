//! Background work. Every function returns a `Task` that runs the blocking
//! core call on a tokio blocking thread and ends in exactly one `Msg`.

use crate::msg::explorer::Picture;
use crate::msg::{
    BackgroundAsset, BgTarget, EditorMsg, ExplorerMsg, Handoff, HymnalsMsg, Msg, SettingsMsg,
};
use crate::state::core::Core;
use crate::state::live::LiveState;
use iced::Task;
use sda_core::accompaniment;
use sda_core::asis;
use sda_core::downloader;
use sda_core::hymnal::HymnalInfo;
use sda_core::refresh;
use sda_core::search::Searcher;
use sda_core::sync::SyncOutcome;
use sda_core::theme::Background;
use sda_core::update::{self, UpdateOutcome};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Read one folder for the media explorer.
pub fn explorer_list(seq: u64, dir: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || sda_core::media::list_dir(&dir).map_err(|e| e.to_string())),
        move |r| Msg::Explorer(ExplorerMsg::Listed(seq, r.and_then(|inner| inner))),
    )
}

/// Pick the start folder of the explorer and list it.
pub fn explorer_start(seq: u64, saved: Option<PathBuf>) -> Task<Msg> {
    Task::perform(blocking(move || start_folder(saved)), move |r| match r {
        Ok(start) => Msg::Explorer(ExplorerMsg::Started(seq, start)),
        Err(e) => Msg::Explorer(ExplorerMsg::Listed(seq, Err(e))),
    })
}

/// The blocking part of `explorer_start`. A saved folder on a share that
/// went offline can hang here, so it never runs on the UI thread.
pub fn start_folder(saved: Option<PathBuf>) -> crate::msg::explorer::Start {
    let home = sda_core::library::home_dir();
    let (dir, gone) = sda_core::media::start_dir(saved.as_deref(), &home);
    let listing = sda_core::media::list_dir(&dir).map_err(|e| e.to_string());
    crate::msg::explorer::Start {
        dir,
        home,
        gone,
        listing,
    }
}

/// Load the picture of one explorer tile. `conv` is given only while the
/// tile holds the converter gate.
pub fn explorer_picture(path: PathBuf, conv: Option<asis::Converter>, cache: PathBuf) -> Task<Msg> {
    let file = path.clone();
    Task::perform(
        blocking(move || tile_picture(&file, conv.as_ref(), &cache)),
        move |r| Msg::Explorer(ExplorerMsg::Pictured(path, r.and_then(|inner| inner))),
    )
}

/// The picture of `path` for its tile. A slide file reads a finished
/// render first, then renders with `conv`, then falls back to its parsed
/// first page.
pub fn tile_picture(
    path: &Path,
    conv: Option<&asis::Converter>,
    cache: &Path,
) -> Result<Picture, String> {
    use sda_core::media::Kind;
    let max = crate::state::explorer::TILE_PX;
    match sda_core::media::kind_of(path) {
        Some(Kind::Image) => decode_image(path, max).map(|l| Picture::Image(l.full)),
        Some(Kind::Video) => {
            // Never download ffmpeg for a tile. The tile keeps its icon.
            let Some(ffmpeg) = downloader::find_existing("ffmpeg") else {
                return Ok(Picture::Icon);
            };
            sda_media::thumb(&ffmpeg, path, max)
                .map(|(_, frame)| Picture::Image(Arc::new(frame)))
                .map_err(|e| e.to_string())
        }
        Some(Kind::Pptx) => {
            let size = crate::state::present::ASIS_SIZE;
            let mtime = sda_core::index::mtime_secs(path);
            let out = asis::cache_dir_for(cache, path, mtime, size);
            let pngs = asis::cached(&out).or_else(|| {
                let pngs = asis::render(conv?, path, &out, size);
                pngs.inspect_err(|e| log::warn!("tile render of {} failed: {e}", path.display()))
                    .ok()
            });
            if let Some(first) = pngs.as_ref().and_then(|p| p.first()) {
                return decode_image(first, max).map(|l| Picture::Image(l.full));
            }
            let slides = sda_core::pptx::extract(path)
                .map_err(|e| e.to_string())?
                .slides;
            let first = slides.into_iter().next().ok_or("no slides")?;
            Ok(Picture::Slide(Box::new(first)))
        }
        _ => Err(format!("{}: no picture", path.display())),
    }
}

/// Output size of video backgrounds. The renderer covers the target.
pub const VIDEO_SIZE: (u32, u32) = (1920, 1080);

/// Run `f` off the UI thread. A panic inside becomes an `Err` string.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| format!("worker failed: {e}"))
}

/// The one way a worker builds a searcher. It lays the local fixes over
/// the hymns after the index cache is written.
pub fn searcher(
    mut hymns: Vec<sda_core::model::Hymn>,
    libraries: &[sda_core::library::Library],
    edits: &Path,
) -> Handoff<Searcher> {
    let edited = sda_core::edits::overlay(&mut hymns, libraries, edits);
    Handoff::new(Searcher::new(hymns).with_edited(edited))
}

/// Index from disk, then bring the hymnals up to date, then check for a
/// new app version. A first run has no `hymnals` folder yet. It installs
/// the catalog default for the app language in place of the sync.
/// Converter detection, the font list, the ffmpeg fetch and the check for
/// new hymnals run beside that chain. A first run skips the check for new
/// hymnals.
pub fn boot(core: &mut Core) -> Task<Msg> {
    let generation = core.next_index_gen();
    let cfg = core.cfg.clone();
    let hymnals_dir = core.paths.hymnals_dir.clone();
    let edits = core.paths.edits_dir.clone();
    let index = {
        let (cfg, edits) = (cfg.clone(), edits.clone());
        Task::perform(
            blocking(move || searcher(refresh::index_enabled(&cfg, false), &cfg.libraries, &edits)),
            move |r| Msg::Indexed(generation, r),
        )
    };
    // A first run has no saved index to compare with.
    let present = hymnals_dir.is_dir();
    let news = if present {
        hymnal_news(cfg.hymnals_url.clone(), hymnals_dir.clone())
    } else {
        Task::none()
    };
    let sync = if present {
        sync_task(generation, move || {
            let (outcome, error) = refresh::sync_installed(&cfg);
            let changed = outcome == SyncOutcome::Downloaded;
            let fresh = changed
                .then(|| searcher(refresh::index_enabled(&cfg, false), &cfg.libraries, &edits))
                .and_then(|h| h.take());
            (fresh, error)
        })
    } else {
        let lang = core.language.code();
        Task::perform(
            blocking(move || {
                refresh::first_run(&cfg.hymnals_url, lang, &hymnals_dir)
                    .map_err(|e| format!("{e:#}"))
            }),
            |r| Msg::Hymnals(HymnalsMsg::Seeded(r.and_then(|inner| inner))),
        )
    };
    Task::batch([
        index.chain(sync).chain(update_check(core)),
        news,
        accompaniments(core),
        converter_detect(),
        fonts_list(),
        ffmpeg_ahead(),
    ])
}

/// Bring the saved accompaniment index of each hymnal up to date and load
/// it. A failed fetch keeps the saved copy. Most hymnals have no release
/// and answer 404, so a failure is only a debug line.
pub fn accompaniments(core: &Core) -> Task<Msg> {
    let base = core.cfg.accompaniments_url.clone();
    let root = core.paths.accompaniments_dir.clone();
    let codes: Vec<String> = core
        .cfg
        .libraries
        .iter()
        .filter_map(|l| l.code.clone())
        .collect();
    Task::perform(
        blocking(move || {
            codes
                .iter()
                .filter_map(|code| {
                    if let Err(e) = accompaniment::sync_index(&base, code, &root) {
                        log::debug!("no accompaniment index for {code}: {e:#}");
                    }
                    accompaniment::load(&root, code)
                })
                .collect()
        }),
        |r| {
            Msg::Hymnals(HymnalsMsg::Accompaniments(r.unwrap_or_else(|e| {
                log::warn!("accompaniments: {e}");
                Vec::new()
            })))
        },
    )
}

/// Download one accompaniment. Progress comes as messages, one per percent,
/// and the stream ends in exactly one `AccompanimentFetched`.
pub fn accompaniment_fetch(
    seq: u64,
    base: String,
    code: String,
    file: accompaniment::File,
    root: PathBuf,
    stop: Arc<std::sync::atomic::AtomicBool>,
) -> Task<Msg> {
    use iced::futures::channel::{mpsc, oneshot};
    use iced::futures::{StreamExt, stream};
    let (tx, rx) = mpsc::unbounded();
    let (done_tx, done_rx) = oneshot::channel();
    let (fetched, name) = (code.clone(), file.name.clone());
    // The thread starts when the task runs, so a dropped task fetches nothing.
    let start = stream::once(async move {
        std::thread::spawn(move || {
            let mut last = 0;
            let progress = |bytes: u64| {
                let percent = bytes * 100 / file.bytes.max(1);
                if percent != last {
                    last = percent;
                    let _ = tx.unbounded_send(bytes);
                }
            };
            let r = accompaniment::download(&base, &code, &file, &root, progress, &stop)
                .map(|_| ())
                .map_err(|e| format!("{e:#}"));
            let _ = done_tx.send(r);
        });
    })
    .filter_map(|()| async { None });
    let events = start
        .chain(rx)
        .map(move |bytes| Msg::Hymnals(HymnalsMsg::AccompanimentProgress(seq, bytes)))
        .chain(stream::once(async move {
            // A panic drops the sender, so the stream still ends here.
            let r = done_rx
                .await
                .unwrap_or_else(|_| Err("worker failed".into()));
            Msg::Hymnals(HymnalsMsg::AccompanimentFetched(seq, fetched, name, r))
        }));
    Task::run(events, |m| m)
}

/// Download `files` of hymnal `code` one after another. Each file that
/// lands comes as a message and the stream ends in exactly one
/// `AccompanimentsDone`.
pub fn accompaniments_download(
    seq: u64,
    base: String,
    code: String,
    files: Vec<accompaniment::File>,
    root: PathBuf,
    stop: Arc<std::sync::atomic::AtomicBool>,
) -> Task<Msg> {
    use iced::futures::channel::{mpsc, oneshot};
    use iced::futures::{StreamExt, stream};
    let (tx, rx) = mpsc::unbounded();
    let (done_tx, done_rx) = oneshot::channel();
    let (landed, finished, total) = (code.clone(), code.clone(), files.len());
    // The thread starts when the task runs, so a dropped task fetches nothing.
    let start = stream::once(async move {
        std::thread::spawn(move || {
            let each = |name: &str| {
                let _ = tx.unbounded_send(name.to_string());
            };
            let summary = accompaniment::download_all(&base, &code, &files, &root, each, &stop);
            for (name, e) in &summary.failed {
                log::warn!("accompaniment {code}/{name} failed: {e}");
            }
            let _ = done_tx.send(summary.failed.len());
        });
    })
    .filter_map(|()| async { None });
    let events = start
        .chain(rx)
        .map(move |name| Msg::Hymnals(HymnalsMsg::AccompanimentsLanded(seq, landed.clone(), name)))
        .chain(stream::once(async move {
            // shortcut: a panic counts every file as failed, count what landed if it ever happens.
            let failed = done_rx.await.unwrap_or(total);
            Msg::Hymnals(HymnalsMsg::AccompanimentsDone(seq, finished, failed))
        }));
    Task::run(events, |m| m)
}

/// Fetch ffmpeg at start when the machine has none. A video then loads
/// later with no network. A failure is only logged and the import of a
/// video tries again.
fn ffmpeg_ahead() -> Task<Msg> {
    Task::future(blocking(|| {
        if let Err(e) = downloader::ensure_ffmpeg() {
            log::warn!("ffmpeg was not fetched at start: {e:#}");
        }
    }))
    .discard()
}

/// Ask the catalog for hymnals the saved index does not list. Any failure
/// means no news.
pub fn hymnal_news(base: String, dir: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || refresh::new_hymnals(&base, &dir).map_err(|e| format!("{e:#}"))),
        |r| {
            let news = match r.and_then(|inner| inner) {
                Ok(list) => !list.is_empty(),
                Err(e) => {
                    log::debug!("hymnal news check failed: {e}");
                    false
                }
            };
            Msg::Hymnals(HymnalsMsg::News(news))
        },
    )
}

/// The messages a sync worker ends with. A new searcher is installed even
/// when a hymnal failed, then the error is shown. `Synced` comes last
/// because it clears the busy flag.
pub fn sync_messages(
    generation: u64,
    searcher: Option<Searcher>,
    error: Option<String>,
) -> Vec<Msg> {
    let searcher = searcher.map(Handoff::new);
    match (searcher, error) {
        (searcher, None) => vec![Msg::Synced(generation, Ok(searcher))],
        (Some(h), Some(e)) => vec![
            Msg::Reindexed(generation, Ok(h)),
            Msg::Synced(generation, Err(e)),
        ],
        (None, Some(e)) => vec![Msg::Synced(generation, Err(e))],
    }
}

/// Run a sync off the UI thread and send its messages in order. `work`
/// returns the new searcher when the disk changed, and the first error.
fn sync_task(
    generation: u64,
    work: impl FnOnce() -> (Option<Searcher>, Option<String>) + Send + 'static,
) -> Task<Msg> {
    Task::perform(blocking(work), move |r| match r {
        Ok((searcher, error)) => sync_messages(generation, searcher, error),
        Err(e) => vec![Msg::Synced(generation, Err(e))],
    })
    .then(|msgs| {
        msgs.into_iter()
            .fold(Task::none(), |task, msg| task.chain(Task::done(msg)))
    })
}

/// Delete every downloaded hymnal and the cache, then download and index
/// again. User folders stay. The index is rebuilt even when a download
/// failed, since the disk changed.
pub fn force_sync(core: &mut Core) -> Task<Msg> {
    let generation = core.next_index_gen();
    let cfg = core.cfg.clone();
    let edits = core.paths.edits_dir.clone();
    sync_task(generation, move || {
        let cache = sda_core::library::index_cache_path();
        refresh::force_clean_installed(&cfg, cache.as_deref());
        let (_, error) = refresh::sync_installed(&cfg);
        let hymns = refresh::index_enabled(&cfg, true);
        (searcher(hymns, &cfg.libraries, &edits).take(), error)
    })
}

/// Reindex after the library list changed.
pub fn reindex(core: &mut Core) -> Task<Msg> {
    let generation = core.next_index_gen();
    let cfg = core.cfg.clone();
    let edits = core.paths.edits_dir.clone();
    Task::perform(
        blocking(move || searcher(refresh::index_enabled(&cfg, false), &cfg.libraries, &edits)),
        move |r| Msg::Reindexed(generation, r),
    )
}

/// Write the fix of `hymn` under the edits folder. `linked` is the fix
/// the searcher shows for it.
pub fn editor_save(
    edits: PathBuf,
    lib: sda_core::library::Library,
    hymn: sda_core::model::Hymn,
    draft: sda_core::edits::Draft,
    linked: Option<PathBuf>,
    strings: sda_core::i18n::Strings,
) -> Task<Msg> {
    Task::perform(
        blocking(move || save_fix(&edits, &lib, &hymn, &draft, linked.as_deref(), &strings)),
        |r| Msg::Editor(EditorMsg::Saved(r.and_then(|inner| inner))),
    )
}

/// The blocking part of `editor_save`.
pub fn save_fix(
    edits: &Path,
    lib: &sda_core::library::Library,
    hymn: &sda_core::model::Hymn,
    draft: &sda_core::edits::Draft,
    linked: Option<&Path>,
    strings: &sda_core::i18n::Strings,
) -> Result<(), String> {
    sda_core::edits::save(edits, lib, hymn, draft, linked)
        .map_err(|e| crate::state::editor::save_error(strings, &e))
}

/// Delete the fix of the hymn at `hymn`. `missing` is the error when no
/// fix was there.
pub fn editor_reset(
    edits: PathBuf,
    lib: sda_core::library::Library,
    hymn: PathBuf,
    linked: Option<PathBuf>,
    missing: String,
) -> Task<Msg> {
    Task::perform(
        blocking(move || reset_fix(&edits, &lib, &hymn, linked.as_deref(), missing)),
        |r| Msg::Editor(EditorMsg::ResetDone(r.and_then(|inner| inner))),
    )
}

/// The blocking part of `editor_reset`.
pub fn reset_fix(
    edits: &Path,
    lib: &sda_core::library::Library,
    hymn: &Path,
    linked: Option<&Path>,
    missing: String,
) -> Result<(), String> {
    match sda_core::edits::reset(edits, lib, hymn, linked) {
        Ok(true) => Ok(()),
        Ok(false) => Err(missing),
        Err(e) => Err(e.to_string()),
    }
}

/// Read the hymnal catalog.
pub fn hymnal_index(base: String, dir: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || refresh::fetch_index(&base, &dir).map_err(|e| format!("{e:#}"))),
        |r| Msg::Hymnals(HymnalsMsg::IndexLoaded(r.and_then(|inner| inner))),
    )
}

/// Download one hymnal of the catalog.
pub fn hymnal_download(base: String, info: HymnalInfo, dir: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || refresh::install(&base, &info, &dir).map_err(|e| format!("{e:#}"))),
        |r| Msg::Hymnals(HymnalsMsg::Downloaded(r.and_then(|inner| inner))),
    )
}

/// Ask GitHub for a newer release and stage it. The message is already
/// translated so `update` only stores it.
pub fn update_check(core: &Core) -> Task<Msg> {
    let s = core.strings.clone();
    Task::perform(blocking(update::check_and_stage_update), move |r| {
        let (text, staged, restart) = match r {
            Ok(Ok(UpdateOutcome::UpToDate)) => (s.update_up_to_date, false, false),
            Ok(Ok(UpdateOutcome::Updated { version })) => {
                (s.update_staged_fmt.replace("{}", &version), true, true)
            }
            Ok(Ok(UpdateOutcome::Available { version })) => {
                (s.update_ready_fmt.replace("{}", &version), true, false)
            }
            Ok(Ok(UpdateOutcome::CheckUnavailable)) => (s.update_unavailable, false, false),
            Ok(Err(e)) => {
                log::warn!("update check failed: {e}");
                (s.update_failed, false, false)
            }
            Err(e) => {
                log::warn!("{e}");
                (s.update_failed, false, false)
            }
        };
        Msg::UpdateChecked(text, staged, restart)
    })
}

/// Probe for a wgpu device once. False turns on the text fallbacks.
pub fn gpu_probe() -> Task<Msg> {
    Task::perform(blocking(|| sda_render::headless::device().is_some()), |r| {
        Msg::GpuProbed(r.unwrap_or(false))
    })
}

/// Load what `live`'s background needs from disk: start ffmpeg for a
/// video, decode an image. `Task::none()` when nothing is pending or a
/// worker already runs for this background.
pub fn background(target: BgTarget, live: &mut LiveState) -> Task<Msg> {
    if !live.background_pending() {
        return Task::none();
    }
    live.background_started();
    let bg = live.shown_theme().background.clone();
    let work = bg.clone();
    Task::perform(blocking(move || load_background(&work)), move |r| {
        Msg::BackgroundReady(target, bg.clone(), r.and_then(|inner| inner))
    })
}

fn load_background(bg: &Background) -> Result<BackgroundAsset, String> {
    match bg {
        Background::Image(path) => still(path),
        Background::Video { path } => {
            // Same lookup as the media player: PATH, the tools dir, else a
            // download. A theme with a video background must work on a
            // machine that never played a video.
            let spawned = downloader::ensure_ffmpeg()
                .map_err(|e| format!("ffmpeg unavailable: {e}"))
                .and_then(|ffmpeg| {
                    sda_render::spawn_decoder(&ffmpeg, path, VIDEO_SIZE).map_err(|e| e.to_string())
                });
            match spawned {
                Ok(src) => Ok(BackgroundAsset::Video(src)),
                Err(e) => {
                    log::warn!("video background {} failed: {e}", path.display());
                    still(path).map_err(|_| e)
                }
            }
        }
        _ => Err("background needs no file".into()),
    }
}

fn still(path: &Path) -> Result<BackgroundAsset, String> {
    image::open(path)
        .map(|img| BackgroundAsset::Still(path.to_path_buf(), Arc::new(img.to_rgba8())))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Find LibreOffice, PowerPoint or DeckCraft for as-is slides.
pub fn converter_detect() -> Task<Msg> {
    Task::perform(blocking(asis::detect), |r| {
        Msg::Settings(SettingsMsg::Detected(r.ok().flatten()))
    })
}

/// Sorted unique font family names on this machine, for the theme editor.
pub fn fonts_list() -> Task<Msg> {
    Task::perform(
        blocking(|| {
            let system = cosmic_text::FontSystem::new();
            let mut names: Vec<String> = system
                .db()
                .faces()
                .flat_map(|f| f.families.iter().map(|(name, _)| name.clone()))
                .collect();
            names.sort();
            names.dedup();
            names
        }),
        |r| Msg::FontsListed(r.unwrap_or_default()),
    )
}

fn open_player(file: &Path, max: (u32, u32)) -> Result<Arc<sda_media::Player>, String> {
    let ffmpeg = downloader::ensure_ffmpeg().map_err(|e| e.to_string())?;
    sda_media::Player::open(&ffmpeg, file, max)
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

/// Open `file` in a preview player sized for `max`. Downloads ffmpeg first
/// when it is missing, the same way the downloader does.
pub fn open_video(file: PathBuf, max: (u32, u32)) -> Task<Msg> {
    Task::perform(blocking(move || open_player(&file, max)), |r| {
        Msg::Program(crate::msg::ProgramMsg::Opened(r.and_then(|inner| inner)))
    })
}

/// Open the sound of deck item `id` in the music player. It has no
/// picture, so the frame size is the smallest.
pub fn open_music(id: u64, file: PathBuf) -> Task<Msg> {
    Task::perform(blocking(move || open_player(&file, (2, 2))), move |r| {
        Msg::Program(crate::msg::ProgramMsg::MusicOpened(
            id,
            r.and_then(|inner| inner),
        ))
    })
}

/// Open the player the live video slide waits for. `Task::none()` when no
/// slide waits.
pub fn live_video(live: &mut LiveState, max: (u32, u32)) -> Task<Msg> {
    let Some(path) = live.video_pending() else {
        return Task::none();
    };
    live.video_started(path.clone());
    let file = path.clone();
    Task::perform(blocking(move || open_player(&file, max)), move |r| {
        Msg::LiveVideoOpened(path.clone(), r.and_then(|inner| inner))
    })
}

/// The size of a row thumbnail.
pub const THUMB: (u32, u32) = (160, 90);

/// Decode the image of deck item `id` and scale it down to fit `max`.
pub fn load_image(id: u64, path: PathBuf, max: (u32, u32)) -> Task<Msg> {
    Task::perform(blocking(move || decode_image(&path, max)), move |r| {
        Msg::Program(crate::msg::ProgramMsg::ImageLoaded(
            id,
            r.and_then(|inner| inner),
        ))
    })
}

/// Decode the picture of a text look for the previews and fit it inside `max`.
pub fn load_picture(path: PathBuf, max: (u32, u32)) -> Task<Msg> {
    let work = path.clone();
    Task::perform(blocking(move || decode_image(&work, max)), move |r| {
        Msg::Program(crate::msg::ProgramMsg::PictureLoaded(
            path.clone(),
            r.and_then(|inner| inner),
        ))
    })
}

/// Decode `path`, turn it by its EXIF orientation and fit it inside `max`.
/// A smaller image keeps its size.
fn decode_image(path: &Path, max: (u32, u32)) -> Result<crate::msg::program::LoadedImage, String> {
    use image::ImageDecoder;
    let text = |e: image::ImageError| format!("{}: {e}", path.display());
    let mut decoder = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| format!("{}: {e}", path.display()))?
        .into_decoder()
        .map_err(text)?;
    let orientation = decoder.orientation().map_err(text)?;
    let mut img = image::DynamicImage::from_decoder(decoder).map_err(text)?;
    img.apply_orientation(orientation);
    if img.width() > max.0 || img.height() > max.1 {
        img = img.resize(max.0, max.1, image::imageops::FilterType::Triangle);
    }
    let thumb = img.thumbnail(THUMB.0, THUMB.1).into_rgba8();
    Ok(crate::msg::program::LoadedImage {
        full: Arc::new(img.into_rgba8()),
        thumb: Arc::new(thumb),
    })
}

/// Probe the video of deck item `id` and grab one frame for its row.
pub fn video_meta(id: u64, path: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            let ffmpeg = downloader::ensure_ffmpeg().map_err(|e| e.to_string())?;
            sda_media::thumb(&ffmpeg, &path, THUMB)
                .map(|(info, frame)| (info.duration, Some(Arc::new(frame))))
                .map_err(|e| e.to_string())
        }),
        move |r| {
            Msg::Program(crate::msg::ProgramMsg::VideoProbed(
                id,
                r.and_then(|inner| inner),
            ))
        },
    )
}

/// The duration of the sound file of deck item `id`. A sound has no thumb.
pub fn audio_meta(id: u64, path: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            let ffmpeg = downloader::ensure_ffmpeg().map_err(|e| e.to_string())?;
            sda_media::probe::probe(&ffmpeg, &path)
                .map(|info| (info.duration, None))
                .map_err(|e| e.to_string())
        }),
        move |r| {
            Msg::Program(crate::msg::ProgramMsg::VideoProbed(
                id,
                r.and_then(|inner| inner),
            ))
        },
    )
}

/// Parse the text pages of the pptx of deck item `id`.
pub fn deck_pptx(id: u64, path: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            sda_core::pptx::extract(&path)
                .map(|p| p.slides)
                .map_err(|e| e.to_string())
        }),
        move |r| {
            Msg::Program(crate::msg::ProgramMsg::PptxParsed(
                id,
                r.and_then(|inner| inner),
            ))
        },
    )
}

/// Render the pages of the pptx of deck item `id` with `conv` and decode
/// them. A finished cache under `cache` is reused.
pub fn deck_pptx_render(
    id: u64,
    conv: asis::Converter,
    pptx: PathBuf,
    cache: PathBuf,
) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            let size = crate::state::present::ASIS_SIZE;
            let mtime = sda_core::index::mtime_secs(&pptx);
            let out = asis::cache_dir_for(&cache, &pptx, mtime, size);
            let pngs = match asis::cached(&out) {
                Some(pngs) => pngs,
                None => asis::render(&conv, &pptx, &out, size).map_err(|e| e.to_string())?,
            };
            crate::state::present::decode(pngs)
        }),
        move |r| {
            Msg::Program(crate::msg::ProgramMsg::PptxRendered(
                id,
                r.and_then(|inner| inner),
            ))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_image_fits_inside_max_and_never_upscales() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.png");
        image::RgbaImage::new(400, 100).save(&big).unwrap();
        let out = decode_image(&big, (200, 200)).unwrap();
        assert_eq!(out.full.dimensions(), (200, 50));
        assert!(out.thumb.width() <= THUMB.0 && out.thumb.height() <= THUMB.1);
        let small = dir.path().join("small.png");
        image::RgbaImage::new(8, 6).save(&small).unwrap();
        assert_eq!(
            decode_image(&small, (200, 200)).unwrap().full.dimensions(),
            (8, 6)
        );
        assert!(decode_image(&dir.path().join("missing.png"), (200, 200)).is_err());
    }
}
