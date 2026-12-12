//! Bible tab state: installed versions, the loaded Bible, the browsing
//! position, the verse selection, search, and the Manage view.

use crate::app::App;
use crate::msg::{BibleMsg, Msg};
use iced::Task;
use iced::widget::{self, operation, scrollable::RelativeOffset};
use sda_core::bible::{
    self, Bible, MAX_VERSIONS, Reference, SEPARATOR_LINE, VersionInfo, fits_heuristic,
    format_reference, merge_versions, pack_verses, parse_reference, same_chapter_shape,
    verse_slides,
};
use sda_core::history::{self, VerseHistoryEntry};
use sda_core::i18n::Language;
use sda_core::present::{Presentation, Source};
use sda_core::program::Point;
use sda_core::resolve::{ResolvedSlide, SlideContent, verse_box_pt};
use sda_core::sync::{sync_bible, sync_file};
use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct BibleState {
    pub input: String,
    /// Code of the loaded version, for example `en_kjv`.
    pub version: Option<String>,
    pub bible: Option<Arc<Bible>>,
    /// Extra versions that are loaded, by code. `cfg.bible_extra` holds the
    /// wanted list and its order.
    pub extra: Vec<(String, Arc<Bible>)>,
    pub book: usize,
    pub chapter: u32,
    pub selected: BTreeSet<u32>,
    /// Last verse clicked without Shift. Shift click and drag range from it.
    pub anchor: Option<u32>,
    /// True between `Press` and `Release`. `Enter` extends the range then.
    pub dragging: bool,
    /// The selection right after the press that began the drag. Each
    /// `Enter` rebuilds the selection from it plus the drag range.
    pub drag_base: BTreeSet<u32>,
    /// The verse of a plain press in the live chapter. Its release shows the
    /// verse, unless the press turned into a drag.
    pub pressed: Option<u32>,
    /// `LiveState::shown` at the press. A release after any live change shows nothing.
    pub press_live: u64,
    /// The verse row under the cursor.
    pub hovered: Option<u32>,
    /// Text mode: the bar searches verse text instead of parsing a reference.
    pub text_mode: bool,
    /// Which packed slide the preview pane shows.
    pub preview_slide: usize,
    pub results: Vec<(Reference, String)>,
    pub manage_open: bool,
    /// Filter text of the Bibles dialog.
    pub manage_filter: String,
    pub index: Vec<VersionInfo>,
    /// The index was fetched in this session. The library gains versions,
    /// so the copy on disk is fetched again once per run.
    pub index_fetched: bool,
    /// Codes of the version files on disk.
    pub installed: Vec<String>,
    /// Code of the version being downloaded or loaded.
    pub busy: Option<String>,
    pub error: Option<String>,
    /// The History card asks before it clears.
    pub history_clear: bool,
    /// Resolved verse slides by key. The renderer keys its textures by
    /// `Arc` address, so the view must hand it the same `Arc` every frame.
    /// The Program tab thumbnails share it.
    pub preview_cache: Mutex<HashMap<u64, Arc<ResolvedSlide>>>,
    /// The scrollable of the verses list.
    pub scroll: widget::Id,
}

impl Default for BibleState {
    fn default() -> Self {
        BibleState {
            input: String::new(),
            version: None,
            bible: None,
            extra: Vec::new(),
            book: 0,
            chapter: 1,
            selected: BTreeSet::new(),
            anchor: None,
            dragging: false,
            drag_base: BTreeSet::new(),
            pressed: None,
            press_live: 0,
            hovered: None,
            text_mode: false,
            preview_slide: 0,
            results: Vec::new(),
            manage_open: false,
            manage_filter: String::new(),
            index: Vec::new(),
            index_fetched: false,
            installed: Vec::new(),
            busy: None,
            error: None,
            history_clear: false,
            preview_cache: Mutex::new(HashMap::new()),
            scroll: widget::Id::new("bible_verses"),
        }
    }
}

const SEARCH_LIMIT: usize = 50;
/// Resolved verse slides kept before the cache starts over.
const SCENE_CAP: usize = 64;

/// Language of a version code by its prefix, `ro_vdc` is Romanian.
pub fn version_language(code: &str) -> Language {
    Language::from_locale(code.split('_').next().unwrap_or(code))
}

impl BibleState {
    /// Upper case abbreviation of a version code, from the index when known
    /// and from the code suffix otherwise, so `en_kjv` reads `KJV`.
    pub fn abbreviation(&self, code: &str) -> String {
        self.index
            .iter()
            .find(|v| v.code == code)
            .map(|v| v.abbreviation.as_str())
            .unwrap_or_else(|| code.rsplit('_').next().unwrap_or(code))
            .to_uppercase()
    }

    /// Language of the loaded version from its code prefix, `ro_vdc` is
    /// Romanian. Book names follow the Bible, not the UI. Unknown prefixes
    /// read English, the only names on hand.
    pub fn language(&self) -> Language {
        self.version
            .as_deref()
            .map_or(Language::En, version_language)
    }

    /// The selection as one reference. A gap inside the selection still
    /// prints as the outer range, the presented verses are the chosen ones.
    pub fn reference(&self) -> Reference {
        let verses = match (self.selected.first(), self.selected.last()) {
            (Some(a), Some(b)) => Some((*a, *b)),
            _ => None,
        };
        Reference {
            book: self.book,
            chapter: self.chapter,
            verses,
        }
    }

    /// The loaded extra versions in the order of `wanted`.
    pub fn extras(&self, wanted: &[String]) -> Vec<&(String, Arc<Bible>)> {
        wanted
            .iter()
            .filter_map(|c| self.extra.iter().find(|(e, _)| e == c))
            .collect()
    }

    /// Number of chapters in the current book.
    pub fn chapter_count(&self) -> u32 {
        self.bible
            .as_ref()
            .and_then(|b| b.books.get(self.book))
            .map(|b| b.chapters.len() as u32)
            .unwrap_or(0)
    }

    /// Verses of the current chapter as `(number, text)`.
    pub fn chapter_verses(&self) -> Vec<(u32, String)> {
        let Some(b) = &self.bible else {
            return Vec::new();
        };
        bible::verses(
            b,
            &Reference {
                book: self.book,
                chapter: self.chapter,
                verses: None,
            },
        )
    }

    fn jump(&mut self, r: Reference) {
        self.book = r.book;
        self.chapter = r.chapter.max(1);
        self.selected = match r.verses {
            Some((a, b)) => (a..=b).collect(),
            None => BTreeSet::new(),
        };
        self.anchor = None;
        self.end_press();
        self.selection_changed();
    }

    /// The preview starts over on the first slide.
    fn selection_changed(&mut self) {
        self.preview_slide = 0;
    }

    /// End a press or a drag. Every path that cancels the gesture or
    /// changes the pane calls this, so a later release shows nothing.
    pub fn end_press(&mut self) {
        self.pressed = None;
        self.dragging = false;
    }

    /// Replace the drag range. Verses selected before the drag began stay.
    pub fn drag_to(&mut self, n: u32) {
        let Some(a) = self.anchor else { return };
        self.selected = self.drag_base.clone();
        self.selected.extend(a.min(n)..=a.max(n));
        self.selection_changed();
    }
}

fn version_path(dir: &Path, code: &str) -> PathBuf {
    dir.join(format!("{code}.json"))
}

fn stamp_path(dir: &Path, code: &str) -> PathBuf {
    dir.join(format!("{code}.etag"))
}

/// Codes of every `*.json` in the bibles dir except the index, sorted.
pub fn installed_versions(dir: &Path) -> Vec<String> {
    let mut codes: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .filter(|s| s != "index")
                .collect()
        })
        .unwrap_or_default();
    codes.sort();
    codes
}

/// Run `f` off the UI thread. A panic inside becomes an `Err` string.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| format!("worker failed: {e}"))
}

fn flatten<T>(r: Result<Result<T, String>, String>) -> Result<T, String> {
    r.and_then(|inner| inner)
}

/// Download the version index under `base` and parse it.
pub fn bible_index(dir: PathBuf, base: String) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            let dest = dir.join("index.json");
            sync_file(&bible::index_url(&base), &dest, &dir.join("index.etag")).map_err(reason)?;
            read_index(&dest)
        }),
        |r| Msg::Bible(BibleMsg::IndexLoaded(flatten(r))),
    )
}

/// The cause of a sync error without its URL.
fn reason(e: anyhow::Error) -> String {
    sda_core::sync::short_reason(&format!("{e:#}"))
}

fn read_index(path: &Path) -> Result<Vec<VersionInfo>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    bible::parse_index(&text).map_err(|e| e.to_string())
}

/// Download the zip of one version and keep its JSON file.
pub fn bible_download(dir: PathBuf, code: String, base: String) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            sync_bible(
                &bible::version_url(&base, &code),
                &version_path(&dir, &code),
                &stamp_path(&dir, &code),
            )
            .map(|_| code)
            .map_err(reason)
        }),
        |r| Msg::Bible(BibleMsg::Downloaded(flatten(r))),
    )
}

type LoadDone = fn(String, Result<Arc<Bible>, String>) -> BibleMsg;

/// Parse one installed version file off the UI thread.
pub async fn read_version(dir: PathBuf, code: String) -> Result<Arc<Bible>, String> {
    flatten(
        blocking(move || {
            bible::load(&version_path(&dir, &code))
                .map(Arc::new)
                .map_err(|e| e.to_string())
        })
        .await,
    )
}

/// Parse one installed version file and end in `done`.
fn load_version(dir: PathBuf, code: String, done: LoadDone) -> Task<Msg> {
    let for_code = code.clone();
    Task::perform(read_version(dir, code), move |r| {
        Msg::Bible(done(for_code.clone(), r))
    })
}

/// Parse one installed version file as the main version.
pub fn bible_load(dir: PathBuf, code: String) -> Task<Msg> {
    load_version(dir, code, BibleMsg::Loaded)
}

/// Forget `code` as an extra version. Saves the config when it changed.
fn drop_extra(app: &mut App, code: &str) {
    app.bible.extra.retain(|(c, _)| c != code);
    let before = app.core.cfg.bible_extra.len();
    app.core.cfg.bible_extra.retain(|c| c != code);
    if app.core.cfg.bible_extra.len() != before {
        app.core.save_cfg();
    }
}

/// Keep the wanted extras that are installed and not the main version,
/// then load the ones not loaded yet.
fn load_extras(app: &mut App) -> Task<Msg> {
    let mut wanted: Vec<String> = Vec::new();
    for c in &app.core.cfg.bible_extra {
        if app.bible.installed.contains(c)
            && app.bible.version.as_ref() != Some(c)
            && !wanted.contains(c)
            && wanted.len() < MAX_VERSIONS - 1
        {
            wanted.push(c.clone());
        }
    }
    if wanted != app.core.cfg.bible_extra {
        app.core.cfg.bible_extra = wanted.clone();
        app.core.save_cfg();
    }
    app.bible.extra.retain(|(c, _)| wanted.contains(c));
    let dir = app.core.paths.bibles_dir.clone();
    // ponytail: a load that still runs starts again. The late result is dropped.
    Task::batch(
        wanted
            .into_iter()
            .filter(|c| !app.bible.extra.iter().any(|(e, _)| e == c))
            .map(|c| load_version(dir.clone(), c, BibleMsg::ExtraLoaded)),
    )
}

/// Start loading `code` and remember it as the chosen version.
fn switch_version(app: &mut App, code: String) -> Task<Msg> {
    let dir = app.core.paths.bibles_dir.clone();
    app.bible.end_press();
    app.bible.error = None;
    app.bible.busy = Some(code.clone());
    app.bible.version = Some(code.clone());
    // The main version never shows twice.
    drop_extra(app, &code);
    if app.core.cfg.bible_version.as_deref() != Some(&code) {
        app.core.cfg.bible_version = Some(code.clone());
        app.core.save_cfg();
    }
    bible_load(dir, code)
}

/// Load the saved version when nothing is loaded yet. Load the wanted extra
/// versions too. Safe to call often.
/// `app.rs` calls this at start and on `Msg::Tab(Tab::Bible)`.
pub fn opened(app: &mut App) -> Task<Msg> {
    let dir = app.core.paths.bibles_dir.clone();
    app.bible.installed = installed_versions(&dir);
    if app.bible.index.is_empty()
        && let Ok(index) = read_index(&dir.join("index.json"))
    {
        app.bible.index = index;
    }
    let main = if app.bible.bible.is_some() || app.bible.busy.is_some() {
        Task::none()
    } else {
        load_saved(app)
    };
    Task::batch([main, load_extras(app)])
}

fn load_saved(app: &mut App) -> Task<Msg> {
    let saved = app
        .bible
        .version
        .clone()
        .or_else(|| app.core.cfg.bible_version.clone())
        .filter(|c| app.bible.installed.contains(c))
        // With versions on disk and no saved pick, the first one is better
        // than an empty tab that claims nothing is installed.
        .or_else(|| app.bible.installed.first().cloned());
    match saved {
        Some(code) => switch_version(app, code),
        None => Task::none(),
    }
}

/// Esc on the Bible tab. Closes the Bibles dialog when open, otherwise
/// drops the selection and the typed text.
pub fn clear(app: &mut App) -> Task<Msg> {
    if app.bible.manage_open {
        app.bible.manage_open = false;
        app.bible.manage_filter.clear();
        return Task::none();
    }
    app.bible.selected.clear();
    app.bible.anchor = None;
    app.bible.end_press();
    app.bible.input.clear();
    app.bible.selection_changed();
    run_search(app);
    Task::none()
}

fn run_search(app: &mut App) {
    app.bible.results = match &app.bible.bible {
        Some(b) if app.bible.text_mode && !app.bible.input.trim().is_empty() => {
            bible::search(b, &app.bible.input, SEARCH_LIMIT)
        }
        _ => Vec::new(),
    };
}

/// Another version loads while the old one stays on screen.
fn version_loading(app: &App) -> bool {
    app.bible
        .bible
        .as_ref()
        .is_some_and(|b| app.bible.version.as_ref().is_some_and(|v| *v != b.code))
}

/// Put the selection live. `record` adds it to the verse history.
fn present(app: &mut App, record: bool) {
    let Some(b) = app.bible.bible.clone() else {
        return;
    };
    // While another version loads the old text must not go out under it.
    if version_loading(app) {
        return;
    }
    let slides = preview_slides(app);
    if slides.is_empty() {
        return;
    }
    let reference = format_reference(&shown_reference(app), app.bible.language());
    let version = app.bible.version.clone().unwrap_or_else(|| b.code.clone());
    let subtitle = subtitle_for(app, &b, &app.bible.reference());
    if record {
        record_slides(app, &version, app.bible.book, app.bible.chapter, &slides);
    }
    app.live.go(Presentation {
        title: reference.clone(),
        subtitle: Some(subtitle),
        slides,
        source: Source::Bible { version, reference },
        ..Presentation::default()
    });
    app.live.read(b, app.bible.book, app.bible.chapter);
    if let Some(r) = &mut app.live.reading {
        r.picked = app.bible.selected.clone();
    }
}

/// A click in the live chapter shows verse `n` alone and makes it the selection.
fn show_clicked(app: &mut App, n: u32) {
    if !chapter_is_live(app) || version_loading(app) || live_verses(app) == [n] {
        return;
    }
    app.bible.selected = BTreeSet::from([n]);
    app.bible.anchor = Some(n);
    app.bible.selection_changed();
    // The click changes the verse under a blank and keeps the blank.
    let blank = app.live.present.blank;
    present(app, false);
    app.live.present.blank = blank;
}

/// Verse `verse` of chapter `chapter` alone on one slide, with the extras
/// that fit that chapter. None when the verse has no text.
pub fn verse_slide(
    app: &App,
    bible: &Bible,
    book: usize,
    chapter: u32,
    verse: u32,
) -> Option<SlideContent> {
    let r = Reference {
        book,
        chapter,
        verses: Some((verse, verse)),
    };
    slides_for(app, bible, &r, &[verse]).into_iter().next()
}

/// Add the verse after the last live slide or before the first one and
/// show it. True when a slide was added. Off the ends it does nothing.
pub fn read_on(app: &mut App, forward: bool) -> bool {
    let present = &app.live.present;
    let Some(r) = &app.live.reading else {
        return false;
    };
    let n = present.slides.len();
    // A reading that lost track of its slides must not guess a chapter.
    if r.chapters.len() != n || n == 0 {
        return false;
    }
    let at = if forward { n - 1 } else { 0 };
    if present.index != at {
        return false;
    }
    let Some(SlideContent::Verses { verses, .. }) = present.slides.get(at) else {
        return false;
    };
    let numbers = verses.iter().map(|(v, _)| *v);
    let Some(edge) = (if forward {
        numbers.max()
    } else {
        numbers.min()
    }) else {
        return false;
    };
    let (bible, book, chapter) = (r.bible.clone(), r.book, r.chapters[at]);
    let step = if forward {
        bible::next_verse(&bible, book, chapter, edge)
    } else {
        bible::prev_verse(&bible, book, chapter, edge)
    };
    let Some((chapter, verse)) = step else {
        return false;
    };
    let Some(slide) = verse_slide(app, &bible, book, chapter, verse) else {
        return false;
    };
    if forward {
        app.live.append(slide, chapter);
    } else {
        app.live.prepend(slide, chapter);
    }
    true
}

/// Once a step was taken the title and the subtitle follow the slide on
/// screen and the pane follows the reading. Returns the scroll to the live verse.
pub fn after_live_move(app: &mut App) -> Task<Msg> {
    follow_reading(app);
    snap_to_live(app)
}

fn follow_reading(app: &mut App) {
    let Some(r) = app.live.reading.as_ref().filter(|r| r.stepped) else {
        return;
    };
    let index = app.live.present.index;
    let (Some(chapter), Some(SlideContent::Verses { reference, .. })) =
        (r.chapters.get(index), app.live.present.current())
    else {
        return;
    };
    let (bible, chapter, title) = (r.bible.clone(), *chapter, reference.clone());
    let (book, seen) = (r.book, r.seen_chapter);
    let at = Reference {
        book,
        chapter,
        verses: None,
    };
    let subtitle = subtitle_for(app, &bible, &at);
    app.live.set_title(title);
    app.live.present.subtitle = Some(subtitle);
    let shown = app
        .bible
        .bible
        .as_ref()
        .is_some_and(|b| b.code == bible.code)
        && app.bible.book == book
        && app.bible.chapter == seen;
    if chapter != seen && shown {
        app.bible.chapter = chapter;
        app.bible.selected.clear();
        app.bible.anchor = None;
        app.bible.end_press();
        app.bible.selection_changed();
    }
    if let Some(r) = &mut app.live.reading {
        // The picked numbers belong to the chapter that went live first.
        if chapter != seen {
            r.picked.clear();
        }
        r.seen_chapter = chapter;
    }
}

/// Scroll the verses list to the first live verse when the live chapter is shown.
fn snap_to_live(app: &App) -> Task<Msg> {
    let Some(first) = live_verses(app).first().copied() else {
        return Task::none();
    };
    let verses = app.bible.chapter_verses();
    let Some(at) = verses.iter().position(|(n, _)| *n == first) else {
        return Task::none();
    };
    if verses.len() < 2 {
        return Task::none();
    }
    // shortcut: rows have unequal heights so the offset is approximate, measure the rows if operators report a verse out of view
    let y = at as f32 / (verses.len() - 1) as f32;
    operation::snap_to(app.bible.scroll.clone(), RelativeOffset { x: 0.0, y })
}

/// The tab shows the chapter of the live slide in the version the reading uses.
pub fn chapter_is_live(app: &App) -> bool {
    let (Some(r), Some(b)) = (&app.live.reading, &app.bible.bible) else {
        return false;
    };
    r.bible.code == b.code
        && r.book == app.bible.book
        && r.chapters.get(app.live.present.index) == Some(&app.bible.chapter)
}

/// The Preview shows the live picture: the live chapter is shown and the
/// selection is empty or the one that went live.
pub fn follows_live(app: &App) -> bool {
    let picked = app.live.reading.as_ref().map(|r| &r.picked);
    chapter_is_live(app) && (app.bible.selected.is_empty() || picked == Some(&app.bible.selected))
}

/// The verse numbers on the live slide while `chapter_is_live` holds.
pub fn live_verses(app: &App) -> Vec<u32> {
    match app.live.present.current() {
        Some(SlideContent::Verses { verses, .. }) if chapter_is_live(app) => {
            verses.iter().map(|(n, _)| *n).collect()
        }
        _ => Vec::new(),
    }
}

/// Add the verses on `slides` to the verse history and save it.
pub fn record_slides(
    app: &mut App,
    version: &str,
    book: usize,
    chapter: u32,
    slides: &[SlideContent],
) {
    let presented: Vec<u32> = slides
        .iter()
        .flat_map(|s| match s {
            SlideContent::Verses { verses, .. } => verses.iter().map(|(n, _)| *n).collect(),
            _ => Vec::new(),
        })
        .collect();
    history::record_verses(
        &mut app.core.verse_history,
        VerseHistoryEntry {
            version: version.to_string(),
            book,
            chapter,
            verses: presented,
            presented_at: history::unix_now(),
        },
    );
    app.core.save_verse_history();
}

/// The selection as a program point. None while another version loads.
pub fn selection_point(app: &App) -> Option<Point> {
    let b = app.bible.bible.as_ref()?;
    if app.bible.version.as_ref().is_some_and(|v| *v != b.code) {
        return None;
    }
    Some(Point::Bible {
        version: b.code.clone(),
        book: app.bible.book,
        chapter: app.bible.chapter,
        verses: app.bible.selected.iter().copied().collect(),
    })
}

/// The loaded extras that fit the current chapter, in config order. An
/// extra with other books or another verse split is left out.
pub fn shown_extras(app: &App) -> Vec<&(String, Arc<Bible>)> {
    let Some(main) = &app.bible.bible else {
        return Vec::new();
    };
    extras_for(app, main, &app.bible.reference())
}

/// The loaded extras that fit chapter `r` of `main`, in config order.
fn extras_for<'a>(app: &'a App, main: &Bible, r: &Reference) -> Vec<&'a (String, Arc<Bible>)> {
    app.bible
        .extras(&app.core.cfg.bible_extra)
        .into_iter()
        .filter(|(c, e)| *c != main.code && same_chapter_shape(main, e, r))
        .collect()
}

/// The packed slides the preview pane shows: the selection, or the whole
/// chapter when nothing is selected. Resolved under the live theme.
pub fn preview_slides(app: &App) -> Vec<SlideContent> {
    let Some(b) = &app.bible.bible else {
        return Vec::new();
    };
    let picked: Vec<u32> = app.bible.selected.iter().copied().collect();
    slides_for(app, b, &app.bible.reference(), &picked)
}

/// The verses of `r` in `main` that are in `picked`, with the extras that
/// fit stacked under them, packed under the live theme. An empty `picked`
/// takes every verse.
pub fn slides_for(app: &App, main: &Bible, r: &Reference, picked: &[u32]) -> Vec<SlideContent> {
    let verses: Vec<(u32, String)> = bible::verses(main, r)
        .into_iter()
        .filter(|(n, _)| picked.is_empty() || picked.contains(n))
        .collect();
    let others: Vec<Vec<(u32, String)>> = extras_for(app, main, r)
        .into_iter()
        .map(|(_, e)| bible::verses(e, r))
        .collect();
    let stacked = !others.is_empty();
    let verses = if stacked {
        let separator = app
            .core
            .cfg
            .bible_separator
            .as_deref()
            .unwrap_or(SEPARATOR_LINE);
        merge_versions(&verses, &others, separator)
    } else {
        verses
    };
    let theme = &app.live.theme;
    let groups = pack_verses(&verses, fits_heuristic(theme, verse_box_pt(theme), stacked));
    verse_slides(r, &groups, version_language(&main.code), stacked)
}

/// The abbreviations of `main` and the extras that fit `r`, joined by " · ".
pub fn subtitle_for(app: &App, main: &Bible, r: &Reference) -> String {
    std::iter::once(main.code.as_str())
        .chain(
            extras_for(app, main, r)
                .into_iter()
                .map(|(c, _)| c.as_str()),
        )
        .map(|c| app.bible.abbreviation(c))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The selection as one reference, trimmed to the verses that have text,
/// so a title never names a verse the slides leave out.
pub fn shown_reference(app: &App) -> Reference {
    let r = app.bible.reference();
    match &app.bible.bible {
        Some(b) => trimmed(
            b,
            r,
            &app.bible.selected.iter().copied().collect::<Vec<_>>(),
        ),
        None => r,
    }
}

/// `r` trimmed to the verses of `picked` that have text in `main`.
pub fn trimmed(main: &Bible, mut r: Reference, picked: &[u32]) -> Reference {
    if r.verses.is_some() {
        let shown: Vec<u32> = bible::verses(main, &r)
            .into_iter()
            .map(|(n, _)| n)
            .filter(|n| picked.contains(n))
            .collect();
        r.verses = shown.first().zip(shown.last()).map(|(a, z)| (*a, *z));
    }
    r
}

/// A static scene of one verses slide under the live theme, same shape the
/// Present preview uses.
pub fn preview_scene(
    app: &App,
    content: &SlideContent,
    size: (u32, u32),
) -> Option<Arc<sda_render::Scene>> {
    let title = format_reference(&shown_reference(app), app.bible.language());
    verse_scene(app, content, &title, size)
}

/// A static scene of one verses slide under the live theme with `title`
/// in the footer when the theme draws one.
pub fn verse_scene(
    app: &App,
    content: &SlideContent,
    title: &str,
    size: (u32, u32),
) -> Option<Arc<sda_render::Scene>> {
    let theme = &app.live.theme;
    // Same footer the projector draws: the presented title, empty dropped.
    let footer = theme
        .footer
        .then(|| title.to_string())
        .filter(|f| !f.is_empty());
    let mut h = DefaultHasher::new();
    theme.cache_key().hash(&mut h);
    match content {
        SlideContent::Verses {
            reference,
            verses,
            stacked,
        } => {
            reference.hash(&mut h);
            verses.hash(&mut h);
            stacked.hash(&mut h);
        }
        other => format!("{other:?}").hash(&mut h),
    }
    footer.hash(&mut h);
    let key = h.finish();
    let mut cache = app.bible.preview_cache.lock().ok()?;
    if cache.len() > SCENE_CAP {
        cache.clear();
    }
    let resolved = match cache.get(&key) {
        Some(r) => r.clone(),
        None => {
            let r = Arc::new(sda_core::resolve::resolve(
                theme,
                content,
                footer.as_deref(),
            )?);
            cache.insert(key, r.clone());
            r
        }
    };
    drop(cache);
    Some(crate::state::present::still(
        theme,
        &app.live.bitmaps,
        sda_render::Layer::Text(resolved),
        size,
    ))
}

pub fn update(app: &mut App, msg: BibleMsg) -> Task<Msg> {
    let dir = app.core.paths.bibles_dir.clone();
    match msg {
        BibleMsg::Opened => return opened(app),
        BibleMsg::Input(text) => {
            app.bible.input = text;
            if app.bible.text_mode {
                run_search(app);
            } else if let Some(r) = parse_reference(&app.bible.input, app.bible.language()) {
                app.bible.jump(r);
            }
        }
        BibleMsg::Submit => {
            // Text mode: the first Enter jumps to the top hit, the next one
            // presents it. Reference mode jumps while typing, so Enter
            // presents right away.
            let first = app.bible.results.first().map(|(r, _)| *r);
            let on_hit = first.is_some_and(|r| {
                r.book == app.bible.book
                    && r.chapter == app.bible.chapter
                    && r.verses.map(|(a, _)| a) == app.bible.selected.first().copied()
            });
            match first {
                Some(r) if app.bible.text_mode && !on_hit => app.bible.jump(r),
                _ => present(app, true),
            }
        }
        BibleMsg::TextMode(on) => {
            if on == app.bible.text_mode {
                return Task::none();
            }
            app.bible.text_mode = on;
            app.bible.input.clear();
            run_search(app);
        }
        BibleMsg::PreviewSlide(i) => {
            let n = preview_slides(app).len();
            app.bible.preview_slide = i.min(n.saturating_sub(1));
        }
        BibleMsg::PreviewStep(d) => {
            let n = preview_slides(app).len();
            let i = app.bible.preview_slide as i64 + d as i64;
            app.bible.preview_slide = i.clamp(0, n.saturating_sub(1) as i64) as usize;
        }
        BibleMsg::ManageFilter(q) => app.bible.manage_filter = q,
        BibleMsg::Jump(r) => app.bible.jump(r),
        BibleMsg::HistoryClearAsk => {
            app.bible.history_clear = !app.core.verse_history.is_empty();
        }
        BibleMsg::HistoryClearConfirm => {
            app.core.verse_history.clear();
            app.core.save_verse_history();
            app.bible.history_clear = false;
        }
        BibleMsg::HistoryClearCancel => app.bible.history_clear = false,
        BibleMsg::OpenHistory(i) => {
            let Some(e) = app.core.verse_history.get(i).cloned() else {
                return Task::none();
            };
            app.bible.book = e.book;
            app.bible.chapter = e.chapter.max(1);
            app.bible.selected = e.verses.iter().copied().collect();
            app.bible.anchor = None;
            app.bible.end_press();
            app.bible.preview_slide = 0;
            if app.bible.version.as_deref() != Some(&e.version)
                && app.bible.installed.contains(&e.version)
                && app.bible.busy.is_none()
            {
                return switch_version(app, e.version);
            }
        }
        BibleMsg::Version(code) => {
            if app.bible.busy.is_some() {
                return Task::none();
            }
            if app.bible.version.as_deref() != Some(&code) || app.bible.bible.is_none() {
                return switch_version(app, code);
            }
        }
        BibleMsg::Book(i) => {
            app.bible.book = i;
            app.bible.chapter = 1;
            app.bible.selected.clear();
            app.bible.anchor = None;
            app.bible.end_press();
            app.bible.selection_changed();
        }
        BibleMsg::Chapter(c) => {
            app.bible.chapter = c.max(1);
            app.bible.selected.clear();
            app.bible.anchor = None;
            app.bible.end_press();
            app.bible.selection_changed();
        }
        BibleMsg::Press(n) => {
            if app.modifiers.shift()
                && let Some(a) = app.bible.anchor
            {
                app.bible.selected.extend(a.min(n)..=a.max(n));
            } else if !app.modifiers.shift() && !app.modifiers.command() && chapter_is_live(app) {
                // A press changes nothing here. Its release shows the verse.
                app.bible.pressed = Some(n);
                app.bible.press_live = app.live.shown;
                app.bible.anchor = Some(n);
                app.bible.drag_base = app.bible.selected.clone();
                app.bible.dragging = true;
            } else {
                if !app.bible.selected.remove(&n) {
                    app.bible.selected.insert(n);
                }
                app.bible.anchor = Some(n);
                app.bible.drag_base = app.bible.selected.clone();
                app.bible.dragging = true;
            }
            app.bible.selection_changed();
        }
        BibleMsg::Enter(n) => {
            app.bible.hovered = Some(n);
            if app.bible.dragging && app.bible.pressed != Some(n) {
                // A move to another verse makes the press a drag that only selects.
                app.bible.pressed = None;
                app.bible.drag_to(n);
            }
        }
        BibleMsg::Exit(n) => {
            if app.bible.hovered == Some(n) {
                app.bible.hovered = None;
            }
            // Sliding off the pressed verse cancels the click.
            if app.bible.pressed == Some(n) {
                app.bible.pressed = None;
            }
        }
        BibleMsg::Release => {
            let pressed = app.bible.pressed;
            app.bible.end_press();
            // The release shows the verse only while the press is still what the operator meant.
            if let Some(n) = pressed
                && app.tab == crate::msg::Tab::Bible
                && app.live.shown == app.bible.press_live
                && app.bible.chapter_verses().iter().any(|(v, _)| *v == n)
            {
                show_clicked(app, n);
            }
        }
        BibleMsg::ClearSelection => {
            app.bible.selected.clear();
            app.bible.anchor = None;
            app.bible.end_press();
            app.bible.selection_changed();
        }
        BibleMsg::Present => present(app, true),
        BibleMsg::ManageOpen => {
            app.bible.manage_open = true;
            app.bible.error = None;
            app.bible.installed = installed_versions(&dir);
            if !app.bible.index_fetched && app.bible.busy.is_none() {
                app.bible.busy = Some("index".into());
                return bible_index(dir, app.core.cfg.bibles_url.clone());
            }
        }
        BibleMsg::ManageClose => {
            app.bible.manage_open = false;
            app.bible.manage_filter.clear();
        }
        BibleMsg::Download(code) => {
            if app.bible.busy.is_none() {
                app.bible.error = None;
                app.bible.busy = Some(code.clone());
                return bible_download(dir, code, app.core.cfg.bibles_url.clone());
            }
        }
        BibleMsg::Remove(code) => {
            let _ = std::fs::remove_file(version_path(&dir, &code));
            let _ = std::fs::remove_file(stamp_path(&dir, &code));
            app.bible.installed = installed_versions(&dir);
            drop_extra(app, &code);
            if app.bible.version.as_deref() == Some(&code) {
                app.bible.version = None;
                app.bible.bible = None;
                app.bible.results.clear();
                app.core.cfg.bible_version = None;
                app.core.save_cfg();
            }
            return crate::state::program::refresh_bibles(app);
        }
        BibleMsg::IndexLoaded(r) => {
            app.bible.busy = None;
            match r {
                Ok(index) => {
                    app.bible.index = index;
                    app.bible.index_fetched = true;
                }
                Err(e) => app.bible.error = Some(e),
            }
        }
        BibleMsg::Downloaded(r) => {
            app.bible.busy = None;
            match r {
                Ok(code) => {
                    app.bible.installed = installed_versions(&dir);
                    let points = crate::state::program::refresh_bibles(app);
                    if app.bible.bible.is_none() {
                        return Task::batch([points, switch_version(app, code)]);
                    }
                    return points;
                }
                Err(e) => app.bible.error = Some(e),
            }
        }
        BibleMsg::Loaded(code, r) => {
            if app.bible.version.as_deref() != Some(&code) {
                log::debug!("dropping stale bible load for {code}");
                return Task::none();
            }
            app.bible.busy = None;
            match r {
                Ok(b) => {
                    if !bible::has_book(&b, app.bible.book) {
                        app.bible.book = bible::first_book(&b);
                        app.bible.chapter = 1;
                        app.bible.selected.clear();
                        app.bible.anchor = None;
                    }
                    app.bible.end_press();
                    app.bible.bible = Some(b);
                    run_search(app);
                    return crate::state::program::refresh_bibles(app);
                }
                Err(e) => {
                    app.bible.error = Some(e);
                    // The Bible still on screen stays the main version.
                    app.bible.version = app.bible.bible.as_ref().map(|b| b.code.clone());
                }
            }
        }
        BibleMsg::AddVersion(code) => {
            let cfg = &app.core.cfg;
            if app.bible.version.as_deref() == Some(&code)
                || cfg.bible_extra.contains(&code)
                || !app.bible.installed.contains(&code)
                || cfg.bible_extra.len() >= MAX_VERSIONS - 1
            {
                return Task::none();
            }
            app.core.cfg.bible_extra.push(code.clone());
            app.core.save_cfg();
            return load_version(dir, code, BibleMsg::ExtraLoaded);
        }
        BibleMsg::ExtraLoaded(code, r) => {
            if !app.core.cfg.bible_extra.contains(&code)
                || app.bible.extra.iter().any(|(c, _)| *c == code)
            {
                log::debug!("dropping stale extra bible load for {code}");
                return Task::none();
            }
            match r {
                Ok(b) => app.bible.extra.push((code, b)),
                Err(e) => {
                    drop_extra(app, &code);
                    app.bible.error = Some(e);
                }
            }
        }
        BibleMsg::RemoveVersion(code) => drop_extra(app, &code),
        BibleMsg::Separator(sep) => {
            app.core.cfg.bible_separator = sep;
            app.core.save_cfg();
        }
    }
    Task::none()
}
