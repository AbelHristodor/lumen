//! Program tab state. The deck, its preview, the music slot and the volume.

use crate::app::App;
use crate::msg::{Msg, ProgramMsg};
use ::image::RgbaImage;
use iced::Task;
use iced::widget::image;
use sda_core::bible::{Bible, Reference};
use sda_core::deck::{Deck, Item};
use sda_core::media::{self, Kind};
use sda_core::model::Hymn;
use sda_core::present::{Presentation, Source};
use sda_core::program::{self as saved, Look, Point, Program, Screen};
use sda_core::resolve::{ResolvedSlide, SlideContent, resolve};
use sda_core::theme::{Background, Theme};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

/// A deck item id, its page and a theme cache key.
type PreviewKey = (u64, usize, u64);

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
    /// The deck item it belongs to. `None` once its row is gone.
    pub id: Option<u64>,
    /// The item id it was opened for. `MusicOpened` matches it, also after the row is gone.
    pub opened: u64,
    pub path: PathBuf,
    /// `None` while it opens.
    pub player: Option<Arc<sda_media::Player>>,
    /// Seconds under the music seek bar while it is dragged.
    pub scrub: Option<f32>,
    /// The name the strip shows. `None` shows the file name.
    pub name: Option<String>,
}

/// The program menu card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Menu {
    pub filter: String,
    /// Index into the shown rows of `menu_rows`.
    pub at: usize,
    /// The name being typed while a rename runs.
    pub rename: Option<String>,
    pub confirm_delete: bool,
}

/// Text input id of the menu filter.
pub const MENU_FILTER_ID: &str = "program-menu-filter";
/// Text input id of the rename field.
pub const RENAME_ID: &str = "program-rename";

/// The most rows of each result group.
const REFERENCE_MAX: usize = 2;
const HYMN_MAX: usize = 6;
const VERSE_MAX: usize = 5;
const FILE_MAX: usize = 3;
/// Characters a verse snippet keeps before the match.
const SNIPPET_LEAD: usize = 22;
/// The fewest letters that search the verse text.
const VERSE_MIN_LETTERS: usize = 3;

/// One result of the add box.
#[derive(Debug, Clone, PartialEq)]
pub enum AddHit {
    /// A typed reference, a range or a whole chapter.
    Reference(Reference),
    /// The path of an indexed hymn.
    Hymn(PathBuf),
    /// One verse that holds the query, with a one line snippet.
    Verse(Reference, String),
    /// A file of the download folder.
    File(PathBuf),
    /// A new text slide titled by the query.
    NewText,
}

/// The group of a result. `results` lists the groups in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Reference,
    Hymns,
    VerseText,
    Files,
    New,
}

pub fn hit_group(hit: &AddHit) -> Group {
    match hit {
        AddHit::Reference(_) => Group::Reference,
        AddHit::Hymn(_) => Group::Hymns,
        AddHit::Verse(..) => Group::VerseText,
        AddHit::File(_) => Group::Files,
        AddHit::NewText => Group::New,
    }
}

/// The add box at the top of the list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AddBox {
    pub query: String,
    pub results: Vec<AddHit>,
    /// Index of the highlighted result.
    pub at: usize,
    /// The results show. Escape closes them and keeps the text.
    pub open: bool,
    /// The item whose point the next pick replaces.
    pub replace: Option<u64>,
    /// The first slide of the highlighted result, packed when the highlight moves.
    pub preview: Option<SlideContent>,
    /// The footer title of `preview`.
    pub preview_title: Option<String>,
}

/// True while the add box results show.
pub fn results_shown(app: &App) -> bool {
    let add = &app.program.add;
    add.open && !add.results.is_empty()
}

/// Escape in the add box. It closes open results first, then clears the text.
/// False when the box had nothing to drop.
pub fn add_escape(app: &mut App) -> bool {
    let add = &mut app.program.add;
    // Open with text means the results or the no match card show.
    if add.open && !add.query.trim().is_empty() {
        add.open = false;
        add.preview = None;
        add.preview_title = None;
        return true;
    }
    if add.query.is_empty() && add.replace.is_none() {
        return false;
    }
    *add = AddBox::default();
    true
}

pub struct ProgramState {
    /// The add box.
    pub add: AddBox,
    /// The program menu while it is open.
    pub menu: Option<Menu>,
    /// Every saved program, sorted. Never empty.
    pub programs: Vec<Program>,
    /// Index of the open program in `programs`.
    pub open: usize,
    /// The runtime list of the open program.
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
    /// The pptx item whose render runs now. One runs at a time.
    rendering: Option<u64>,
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
    /// The sound that went live last. Only another sound point or
    /// `MusicClose` replaces it.
    pub music: Option<Music>,
    /// The file and the reason of the last failed open of a sound with no row.
    pub music_error: Option<(PathBuf, String)>,
    /// The resolved page of the previewed pptx by item id, page and theme
    /// key, so the renderer sees one `Arc` and keeps its texture.
    preview_text: Mutex<Option<(PreviewKey, Arc<ResolvedSlide>)>>,
    /// The item id of the live point, the last point that went live.
    pub place: Option<u64>,
    /// Item ids of the points that went live before the live point.
    pub done: HashSet<u64>,
    /// The page of the selected point the preview shows.
    pub preview_page: usize,
    /// Bible versions of the points that are not the main Bible, by code.
    pub bibles: HashMap<String, Arc<Bible>>,
    /// Codes of the versions that are loading for the points.
    bible_loads: HashSet<String>,
    /// The row and the point of the last removal.
    pub undo: Option<(usize, Point)>,
    /// What is wrong with the look of each text item, by item id. Set on
    /// events so no view reads the disk.
    pub issues: HashMap<u64, LookIssue>,
    /// Pictures of text looks that are decoding for the previews.
    picture_loads: HashSet<PathBuf>,
    /// The short note that shows after a removal or an add.
    pub toast: Option<Toast>,
    /// The sequence number of the last toast.
    toast_seq: u64,
}

impl Default for ProgramState {
    fn default() -> Self {
        ProgramState {
            add: AddBox::default(),
            menu: None,
            programs: Vec::new(),
            open: 0,
            deck: Deck::default(),
            selected: None,
            images: HashMap::new(),
            thumbs: HashMap::new(),
            durations: HashMap::new(),
            queue: VecDeque::new(),
            loading: false,
            render_queue: VecDeque::new(),
            rendering: None,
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
            music_error: None,
            preview_text: Mutex::new(None),
            place: None,
            done: HashSet::new(),
            preview_page: 0,
            bibles: HashMap::new(),
            bible_loads: HashSet::new(),
            undo: None,
            issues: HashMap::new(),
            picture_loads: HashSet::new(),
            toast: None,
            toast_seq: 0,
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
    app.program
        .player
        .as_ref()
        .is_some_and(|p| p.state() == sda_media::State::Playing || p.frame_pending())
}

/// How often the strip refreshes while the music plays.
pub const MUSIC_TICK: Duration = Duration::from_millis(250);

/// The open player of the loaded sound.
pub fn music_player(app: &App) -> Option<&Arc<sda_media::Player>> {
    app.program.music.as_ref()?.player.as_ref()
}

pub fn music_playing(app: &App) -> bool {
    music_player(app).is_some_and(|p| p.state() == sda_media::State::Playing)
}

/// Play the music. A playing video pauses first, so one sound plays.
fn play_music(app: &App) {
    let Some(p) = music_player(app) else {
        return;
    };
    for other in [&app.program.player, &app.live.player]
        .into_iter()
        .flatten()
    {
        other.pause();
    }
    p.play();
}

fn plays(p: &Option<Arc<sda_media::Player>>) -> bool {
    p.as_ref()
        .is_some_and(|p| p.state() == sda_media::State::Playing)
}

/// Pause the music when the preview video or the live video plays.
pub fn one_sound(app: &mut App) {
    if music_playing(app)
        && (plays(&app.program.player) || plays(&app.live.player))
        && let Some(p) = music_player(app)
    {
        p.pause();
    }
}

/// Per frame. The live state ticks the same player when it is live. A
/// second tick in one frame is harmless.
pub fn tick(app: &App) {
    if let Some(p) = &app.program.player {
        p.tick();
    }
}

/// Whether a pptx render runs and how many wait behind it.
pub fn renders(app: &App) -> (bool, usize) {
    (
        app.program.rendering.is_some(),
        app.program.render_queue.len(),
    )
}

/// The deck index of the item that is live.
pub fn live_item(app: &App) -> Option<usize> {
    app.program.deck.index_of(app.live.present.point?)
}

/// The slide of the selected point the preview draws.
pub fn preview_slide(app: &App) -> Option<&SlideContent> {
    let v = &app.program;
    v.deck.items().get(v.selected?)?.slides.get(v.preview_page)
}

/// The frame the preview card draws for the selected item. `None` while
/// its image or its player is not ready.
pub fn preview_scene(app: &App) -> Option<Arc<sda_render::Scene>> {
    use sda_render::{BackgroundState, Layer, Scene};
    let v = &app.program;
    let item = v.deck.items().get(v.selected?)?;
    if let Point::Hymn { path, .. } = &item.point {
        let hymn = app.core.searcher.as_ref()?.hymn_at(path)?;
        return super::present::hymn_scene(app, hymn, v.preview_page, (1280, 720));
    }
    if let Point::Bible { .. } = &item.point {
        return bible_page_scene(app, item, v.preview_page, (1280, 720));
    }
    let layer = match preview_slide(app)? {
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
        page @ (SlideContent::Styled(_) | SlideContent::Text { .. }) => {
            let own = match &item.point {
                Point::Text { look, .. } => {
                    let gone = v.issues.get(&item.id) == Some(&LookIssue::PictureGone);
                    look_theme_as(app, look, gone).0
                }
                _ => None,
            };
            let theme = own.as_ref().unwrap_or(&app.live.theme);
            let key = (item.id, v.preview_page, theme.cache_key());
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
                preview_bitmaps(app, theme),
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
    let v = &app.program;
    let Some(item) = v.selected.and_then(|i| v.deck.items().get(i)) else {
        return false;
    };
    if let Point::Bible { version, .. } = &item.point {
        return !item.missing && bible_for(app, version).is_none();
    }
    item.kind() != Some(Kind::Audio)
        && !item.missing
        && item.error.is_none()
        && v.error.is_none()
        && (v.opening || item.kind() != Some(Kind::Video))
}

fn selected_path(app: &App) -> Option<PathBuf> {
    let v = &app.program;
    Some(v.deck.items().get(v.selected?)?.path()?.to_path_buf())
}

/// The row title: the file name, the hymn number and title, or the
/// Bible reference.
pub fn title(app: &App, item: &Item) -> String {
    point_title(&app.core.strings, &item.point)
}

fn point_title(s: &sda_core::i18n::Strings, point: &Point) -> String {
    match point {
        Point::File { path, .. } => path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        Point::Hymn { number, title, .. } => match number {
            Some(n) => format!("{n} {title}"),
            None => title.clone(),
        },
        Point::Bible {
            version,
            book,
            chapter,
            verses,
        } => sda_core::bible::format_reference(
            &point_reference(*book, *chapter, verses),
            super::bible::version_language(version),
        ),
        Point::Text { .. } => point
            .text_title()
            .unwrap_or(&s.text_editor_title)
            .to_string(),
    }
}

/// Write the deck into the open program on disk. A failed write is only logged.
fn save_open(app: &mut App) {
    let v = &mut app.program;
    let Some(p) = v.programs.get_mut(v.open) else {
        return;
    };
    let points = v.deck.points();
    // Loader results edit the deck too but leave the points as they are.
    if p.points == points {
        return;
    }
    p.points = points;
    if let Err(e) = saved::save(&app.core.paths.programs, p) {
        log::warn!("saving program {} failed: {e}", p.id);
    }
}

/// What a toast tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    /// A point was removed. The footer shows it with Undo.
    Removed,
    /// A point came from another tab. The top bar shows it.
    Added,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// Its timer hides only the toast with this number.
    pub seq: u64,
    pub kind: ToastKind,
    /// The removed title, or the whole added note.
    pub text: String,
}

/// How long the removal toast stays up.
pub const TOAST_SECS: u64 = 5;
/// How long the toast of an add from another tab stays up.
pub const ADDED_TOAST_SECS: u64 = 3;

/// Show `text` as a toast of `kind` for `secs`. Its timer hides only this toast.
pub fn show_toast(app: &mut App, kind: ToastKind, text: String, secs: u64) -> Task<Msg> {
    let v = &mut app.program;
    v.toast_seq += 1;
    let seq = v.toast_seq;
    v.toast = Some(Toast { seq, kind, text });
    Task::perform(
        async move { tokio::time::sleep(Duration::from_secs(secs)).await },
        move |_| Msg::Program(ProgramMsg::ToastGone(seq)),
    )
}

/// The toast an add from another tab shows.
pub fn added_toast(app: &mut App) -> Task<Msg> {
    let v = &app.program;
    let name = v.programs.get(v.open).map_or("", |p| p.name.as_str());
    let text = app.core.strings.program_added_fmt.replace("{}", name);
    show_toast(app, ToastKind::Added, text, ADDED_TOAST_SECS)
}

/// The removed title while the toast is the removal one.
pub fn removal_toast(app: &App) -> Option<&str> {
    let t = app.program.toast.as_ref()?;
    (t.kind == ToastKind::Removed).then_some(t.text.as_str())
}

/// Read the saved programs, pick the one the config names and build its
/// deck. Its loaders wait in the queue until `load_next` runs.
pub fn load(app: &mut App) {
    let mut programs = saved::load_all(&app.core.paths.programs);
    if programs.is_empty() {
        // Not written until its first edit.
        programs.push(Program {
            id: saved::fresh_id(&[]),
            name: app.core.strings.program_default_name.clone(),
            points: Vec::new(),
        });
    }
    let want = app.core.cfg.program.as_deref();
    let v = &mut app.program;
    v.open = programs
        .iter()
        .position(|p| Some(p.id.as_str()) == want)
        .unwrap_or(0);
    v.programs = programs;
    v.deck = Deck::from_points(v.programs[v.open].points.clone(), v.deck.next_id());
    v.queue.extend(v.deck.ids());
    refresh_files(app);
    refresh_texts(app);
}

/// Open program `index`. The live point and the music keep playing.
pub fn open_program(app: &mut App, index: usize) -> Task<Msg> {
    let v = &mut app.program;
    let Some(p) = v.programs.get(index) else {
        return Task::none();
    };
    app.core.cfg.program = Some(p.id.clone());
    v.deck = Deck::from_points(p.points.clone(), v.deck.next_id());
    v.open = index;
    v.selected = None;
    v.place = None;
    v.done.clear();
    v.player = None;
    v.opening = false;
    v.error = None;
    v.scrub = None;
    v.drag = None;
    v.confirm_clear = false;
    if removal_toast(app).is_some() {
        app.program.toast = None;
    }
    let v = &mut app.program;
    v.undo = None;
    if let Some(m) = v.music.as_mut() {
        m.id = None;
    }
    v.queue = v.deck.ids().into();
    // The live state keeps its own clones of what it shows.
    v.thumbs.clear();
    v.durations.clear();
    let deck = &v.deck;
    v.images.retain(|path, _| in_use(deck, path));
    app.core.save_cfg();
    refresh_files(app);
    refresh_hymns(app);
    refresh_texts(app);
    let bibles = refresh_bibles(app);
    Task::batch([bibles, load_next(app)])
}

/// The point of a hymn picked on the Hymns tab.
pub fn hymn_point(hymn: &Hymn) -> Point {
    Point::Hymn {
        path: hymn.path.clone(),
        number: hymn.number.clone(),
        title: hymn.title.clone(),
        library: hymn.library.clone(),
    }
}

/// Give hymn points the slides of their indexed hymn. A hymn whose file is
/// gone moves to the hymn with the same number and title, else it is missing.
/// With no index yet nothing is known, so nothing changes.
pub fn refresh_hymns(app: &mut App) {
    let Some(searcher) = app.core.searcher.as_ref() else {
        return;
    };
    let mut moved = false;
    for id in app.program.deck.ids() {
        let Some(item) = app.program.deck.item_mut(id) else {
            continue;
        };
        let Point::Hymn {
            path,
            number,
            title,
            ..
        } = &mut item.point
        else {
            continue;
        };
        if !searcher.has_path(path)
            && let Some(found) = searcher.path_of(number.as_deref(), title)
        {
            *path = found.to_path_buf();
            moved = true;
        }
        match searcher.hymn_at(path) {
            Some(h) => {
                item.slides = h.slides.iter().cloned().map(SlideContent::Styled).collect();
                item.missing = false;
            }
            None => {
                item.slides.clear();
                item.missing = true;
            }
        }
    }
    if moved {
        save_open(app);
    }
}

/// What is wrong with the look of a text point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookIssue {
    PictureGone,
    ThemeGone,
}

/// True when the picture of `look` is not on disk. It reads the disk, so
/// only events call it, never a view.
pub fn picture_gone(look: &Look) -> bool {
    matches!(look, Look::Picture { path } if !path.exists())
}

/// The theme a text point shows under and what is wrong with its look.
/// `None` as theme means the live theme as it is. It reads the disk.
pub fn look_theme(app: &App, look: &Look) -> (Option<Theme>, Option<LookIssue>) {
    look_theme_as(app, look, picture_gone(look))
}

/// `look_theme` with a stored answer for the picture, for the views.
pub fn look_theme_as(
    app: &App,
    look: &Look,
    picture_gone: bool,
) -> (Option<Theme>, Option<LookIssue>) {
    match look {
        Look::LiveTheme => (None, None),
        Look::Theme { name } => match app.core.theme_named(name) {
            Some(t) => (Some(t.clone()), None),
            None => (None, Some(LookIssue::ThemeGone)),
        },
        Look::Picture { path } if !picture_gone => {
            let theme = Theme {
                background: Background::Image(path.clone()),
                ..app.live.theme.clone()
            };
            (Some(theme), None)
        }
        Look::Picture { .. } => (None, Some(LookIssue::PictureGone)),
    }
}

/// The decoded pictures a preview under `theme` draws from: the deck ones
/// when they hold its picture, else the live ones.
pub fn preview_bitmaps<'a>(app: &'a App, theme: &Theme) -> &'a HashMap<PathBuf, Arc<RgbaImage>> {
    match &theme.background {
        Background::Image(p) if app.program.images.contains_key(p) => &app.program.images,
        _ => &app.live.bitmaps,
    }
}

/// The picture a look shows over, its own or that of its named theme.
fn look_image(app: &App, look: &Look, gone: bool) -> Option<PathBuf> {
    match look_theme_as(app, look, gone).0?.background {
        Background::Image(p) => Some(p),
        _ => None,
    }
}

/// Decode the picture of `look` for the previews, unless it is decoded or
/// on its way.
pub fn load_look(app: &mut App, look: &Look, gone: bool) -> Task<Msg> {
    let Some(path) = look_image(app, look, gone) else {
        return Task::none();
    };
    let v = &app.program;
    if v.images.contains_key(&path)
        || app.live.bitmaps.contains_key(&path)
        || v.picture_loads.contains(&path)
    {
        return Task::none();
    }
    let max = projector_size(app);
    app.program.picture_loads.insert(path.clone());
    crate::workers::load_picture(path, max)
}

/// True while a text item or the editor shows over `path`.
fn picture_wanted(app: &App, path: &Path) -> bool {
    let v = &app.program;
    let rows = v.deck.items().iter().any(|it| match &it.point {
        Point::Text { look, .. } => {
            let gone = v.issues.get(&it.id) == Some(&LookIssue::PictureGone);
            look_image(app, look, gone).as_deref() == Some(path)
        }
        _ => false,
    });
    let editor = app
        .editor
        .as_ref()
        .and_then(|e| e.text())
        .is_some_and(|t| look_image(app, &t.look, t.picture_gone).as_deref() == Some(path));
    rows || editor
}

/// Give the live text point its look again under the live theme.
pub fn restyle_live(app: &mut App) {
    if let Some(look) = &app.live.look {
        let own = look_theme(app, look).0;
        app.live.set_own(own);
    }
}

/// Give each text point its one slide, or none while it has no text, and
/// warn on its row when its picture or its theme is gone.
pub fn refresh_texts(app: &mut App) {
    for id in app.program.deck.ids() {
        let deck = &app.program.deck;
        let issue = match deck.index_of(id).map(|i| &deck.items()[i].point) {
            Some(Point::Text { look, .. }) => look_theme(app, look).1,
            _ => continue,
        };
        match issue {
            Some(i) => app.program.issues.insert(id, i),
            None => app.program.issues.remove(&id),
        };
        let s = &app.core.strings;
        let note = issue.map(|i| match i {
            LookIssue::PictureGone => s.picture_missing_row.clone(),
            LookIssue::ThemeGone => s.theme_missing_row.clone(),
        });
        let Some(item) = app.program.deck.item_mut(id) else {
            continue;
        };
        let Point::Text { title, body, .. } = &item.point else {
            continue;
        };
        let empty = title.text.trim().is_empty() && body.text.trim().is_empty();
        item.slides = if empty {
            Vec::new()
        } else {
            vec![SlideContent::Text {
                title: title.clone(),
                body: body.clone(),
            }]
        };
        item.note = note;
    }
    let deck = &app.program.deck;
    app.program
        .issues
        .retain(|id, _| deck.index_of(*id).is_some());
    if let Some(t) = app.editor.as_mut().and_then(|e| e.text_mut()) {
        t.picture_gone = picture_gone(&t.look);
    }
}

/// Mark each file point whose file is gone as missing. A file that came
/// back queues its loader, since the loaders skip a missing point.
pub fn refresh_files(app: &mut App) {
    let v = &mut app.program;
    for id in v.deck.ids() {
        let Some(item) = v.deck.item_mut(id) else {
            continue;
        };
        let Point::File { path, .. } = &item.point else {
            continue;
        };
        let gone = !path.exists();
        if item.missing && !gone {
            v.queue.push_back(id);
        }
        item.missing = gone;
    }
}

/// The add box results for `query`, group by group: a typed reference,
/// hymns with the current hymnal first, verses that hold the words, then
/// files of the download folder. A blank query finds nothing.
pub fn add_hits(app: &mut App, query: &str) -> Vec<AddHit> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let reference = sda_core::bible::parse_reference(query, app.bible.language());
    if main_version(app).is_some()
        && let Some(r) = reference
    {
        out.push(AddHit::Reference(r));
        if r.verses.is_some() {
            out.push(AddHit::Reference(Reference { verses: None, ..r }));
        }
        out.truncate(REFERENCE_MAX);
    }
    let current = sda_core::library::current(&app.core.cfg).map(|l| l.name.clone());
    if let Some(s) = app.core.searcher.as_mut() {
        let hymns = s.search_in(query, current.as_deref(), false);
        out.extend(
            hymns
                .iter()
                .take(HYMN_MAX)
                .map(|h| AddHit::Hymn(h.entry.path.clone())),
        );
    }
    // A bare number has no letters, so this rule also keeps it out.
    let letters = q.chars().filter(|c| c.is_alphabetic()).count();
    if reference.is_none()
        && letters >= VERSE_MIN_LETTERS
        && let Some(b) = &app.bible.bible
    {
        let verses = sda_core::bible::search(b, q, VERSE_MAX);
        out.extend(
            verses
                .into_iter()
                .map(|(r, text)| AddHit::Verse(r, snippet(&text, q))),
        );
    }
    let folded = sda_core::fold::fold(q);
    // shortcut: reads the download folder on every keystroke, cache the list if big folders lag.
    let files = media::list_media(&super::downloads::dir(app))
        .into_iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| sda_core::fold::fold(&n.to_string_lossy()).contains(&folded))
        })
        .take(FILE_MAX)
        .map(AddHit::File);
    out.extend(files);
    // With no match the no match card offers it instead.
    if !out.is_empty() {
        out.push(AddHit::NewText);
    }
    out
}

/// One line of `text` from about `SNIPPET_LEAD` characters before the
/// first match of `query`. A cut front starts with `…`.
fn snippet(text: &str, query: &str) -> String {
    let q = sda_core::fold::fold(query);
    let chars: Vec<char> = text.chars().collect();
    // Fold can turn one character into more, so match on the folded form.
    let mut folded = String::new();
    let mut starts = Vec::with_capacity(chars.len());
    for c in &chars {
        starts.push(folded.len());
        folded.push_str(&sda_core::fold::fold(&c.to_string()));
    }
    let byte = folded.find(&q).unwrap_or(0);
    let at = starts.partition_point(|s| *s <= byte).saturating_sub(1);
    let start = at.saturating_sub(SNIPPET_LEAD);
    let line: String = chars[start..]
        .iter()
        .map(|c| if c.is_whitespace() { ' ' } else { *c })
        .collect();
    if start == 0 {
        line
    } else {
        format!("…{}", line.trim_start())
    }
}

/// The code of the main Bible: the loaded one, else the config choice.
fn main_version(app: &App) -> Option<String> {
    app.bible
        .bible
        .as_ref()
        .map(|b| b.code.clone())
        .or_else(|| app.core.cfg.bible_version.clone())
}

/// The reference of a Bible result.
fn hit_reference(hit: &AddHit) -> Option<Reference> {
    match hit {
        AddHit::Reference(r) | AddHit::Verse(r, _) => Some(*r),
        _ => None,
    }
}

/// The title of an add box result: the reference, the hymn number and
/// title, or the file name.
pub fn hit_label(app: &App, hit: &AddHit) -> String {
    match hit {
        AddHit::Reference(r) | AddHit::Verse(r, _) => {
            let lang = main_version(app)
                .map_or(app.bible.language(), |c| super::bible::version_language(&c));
            sda_core::bible::format_reference(r, lang)
        }
        AddHit::Hymn(path) => app
            .core
            .searcher
            .as_ref()
            .and_then(|s| s.hymn_at(path))
            .map(super::present::title_of)
            .unwrap_or_default(),
        AddHit::File(path) => path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        AddHit::NewText => app.core.strings.text_new.clone(),
    }
}

/// The second line of an add box result: the verse count of a reference,
/// the snippet of a verse, the hymnal of a hymn, the kind of a file.
pub fn hit_detail(app: &App, hit: &AddHit) -> String {
    let s = &app.core.strings;
    match hit {
        AddHit::Reference(r) => {
            let n = match r.verses {
                Some((a, b)) => b.saturating_sub(a) as usize + 1,
                None => match &app.bible.bible {
                    Some(b) => sda_core::bible::verses(b, r).len(),
                    None => return String::new(),
                },
            };
            if n == 1 {
                s.program_one_verse.clone()
            } else {
                s.program_verses_fmt.replace("{}", &n.to_string())
            }
        }
        AddHit::Verse(_, snippet) => snippet.clone(),
        AddHit::Hymn(path) => app
            .core
            .searcher
            .as_ref()
            .and_then(|s| s.hymn_at(path))
            .map(|h| h.library.clone())
            .unwrap_or_default(),
        // shortcut: no length, a probe per file on each keystroke costs too much, add it once the list is cached.
        AddHit::File(path) => media::kind_of(path)
            .map(|k| {
                let kind = kind_word(s, &Point::file(path.clone(), k));
                format!("{} · {kind}", s.settings_downloads)
            })
            .unwrap_or_default(),
        AddHit::NewText => s
            .text_new_detail_fmt
            .replace("{}", app.program.add.query.trim()),
    }
}

/// The source tag of an add box result: the hymnal abbreviation or the
/// main version. A file has none.
pub fn hit_tag(app: &App, hit: &AddHit) -> Option<String> {
    match hit {
        AddHit::Reference(_) | AddHit::Verse(..) => {
            main_version(app).map(|c| app.bible.abbreviation(&c))
        }
        AddHit::Hymn(path) => {
            let lib = app.core.searcher.as_ref()?.library_of(path)?;
            let found = app.core.cfg.libraries.iter().find(|l| l.name == lib);
            Some(
                found
                    .and_then(|l| l.abbreviation.clone())
                    .unwrap_or_else(|| lib.to_string()),
            )
        }
        AddHit::File(_) | AddHit::NewText => None,
    }
}

/// The kind word of a point: hymn, Bible, image, video, sound, presentation.
pub fn kind_word(s: &sda_core::i18n::Strings, point: &Point) -> String {
    match point {
        Point::Hymn { .. } => s.theme_sample_hymn.clone(),
        Point::Bible { .. } => s.theme_sample_bible.clone(),
        Point::File { kind, .. } => match kind {
            Kind::Image => s.theme_bg_image.clone(),
            Kind::Video => s.theme_bg_video.clone(),
            Kind::Audio => s.program_kind_sound.clone(),
            Kind::Pptx => s.program_kind_pptx.clone(),
        },
        Point::Text { .. } => s.program_kind_text.clone(),
    }
}

/// The hymnals the add box can switch between: name, short label and
/// whether it is the current one.
pub fn add_hymnals(app: &App) -> Vec<(String, String, bool)> {
    let current = sda_core::library::current(&app.core.cfg).map(|l| l.name.as_str());
    app.core
        .cfg
        .libraries
        .iter()
        .filter(|l| l.enabled)
        .map(|l| {
            let label = l.abbreviation.clone().unwrap_or_else(|| l.name.clone());
            (l.name.clone(), label, Some(l.name.as_str()) == current)
        })
        .collect()
}

/// The first slide of an add box result and its footer title. `None` for a
/// file and for a Bible version that is not loaded. Nothing is decoded.
fn hit_slide(app: &App, hit: &AddHit) -> Option<(SlideContent, String)> {
    match hit {
        AddHit::Hymn(path) => {
            let hymn = app.core.searcher.as_ref()?.hymn_at(path)?;
            let first = SlideContent::Styled(hymn.slides.first()?.clone());
            Some((first, super::present::title_of(hymn)))
        }
        AddHit::Reference(_) | AddHit::Verse(..) => {
            let r = hit_reference(hit)?;
            let Point::Bible {
                version, verses, ..
            } = hit_point(app, hit)?
            else {
                return None;
            };
            let b = bible_for(app, &version)?;
            let first = super::bible::slides_for(app, &b, &r, &verses)
                .into_iter()
                .next()?;
            Some((first, shown_title(&b, r, &verses)))
        }
        AddHit::File(_) | AddHit::NewText => None,
    }
}

/// Store the slide of the highlighted result, so a redraw packs nothing.
fn set_preview(app: &mut App) {
    let add = &app.program.add;
    let slide = add.results.get(add.at).and_then(|h| hit_slide(app, h));
    let add = &mut app.program.add;
    (add.preview, add.preview_title) = slide.unzip();
}

/// Run the add box query again and highlight the first hymn row.
fn requery(app: &mut App) {
    let query = app.program.add.query.clone();
    let results = add_hits(app, &query);
    let add = &mut app.program.add;
    add.at = results
        .iter()
        .position(|h| hit_group(h) == Group::Hymns)
        .unwrap_or(0);
    add.results = results;
    set_preview(app);
}

/// The stored slide of the highlighted result under the live theme.
pub fn hit_scene(app: &App) -> Option<Arc<sda_render::Scene>> {
    let add = &app.program.add;
    let title = add.preview_title.as_deref().unwrap_or_default();
    super::bible::verse_scene(app, add.preview.as_ref()?, title, (1280, 720))
}

/// The point an add box result adds. `None` when the hymn left the index.
fn hit_point(app: &App, hit: &AddHit) -> Option<Point> {
    match hit {
        AddHit::Hymn(path) => Some(hymn_point(app.core.searcher.as_ref()?.hymn_at(path)?)),
        AddHit::File(path) => Some(Point::file(path.clone(), media::kind_of(path)?)),
        AddHit::Reference(r) | AddHit::Verse(r, _) => Some(Point::Bible {
            version: main_version(app)?,
            book: r.book,
            chapter: r.chapter,
            verses: r.verses.map(|(a, b)| (a..=b).collect()).unwrap_or_default(),
        }),
        AddHit::NewText => None,
    }
}

/// Add result `i`, or put it in place of the item the box replaces. The
/// box empties and its field keeps the focus for the next point.
fn pick(app: &mut App, i: usize) -> Task<Msg> {
    if app.program.add.results.get(i) == Some(&AddHit::NewText) {
        let title = app.program.add.query.trim().to_string();
        app.program.add = AddBox::default();
        return super::editor::update(app, crate::msg::EditorMsg::NewText(title));
    }
    let Some(point) = app
        .program
        .add
        .results
        .get(i)
        .and_then(|h| hit_point(app, h))
    else {
        return Task::none();
    };
    let v = &mut app.program;
    let replace = v.add.replace.filter(|id| v.deck.index_of(*id).is_some());
    v.add = AddBox::default();
    let done = match replace {
        Some(id) => replace_point(app, id, point),
        None => add_points(app, vec![point]),
    };
    let focus: Task<Msg> =
        iced::widget::operation::focus(iced::widget::Id::new(crate::view::program::ADD_ID));
    Task::batch([done, focus])
}

/// Give item `id` a new point on the same row and load it again.
fn replace_point(app: &mut App, id: u64, point: Point) -> Task<Msg> {
    edit(app, |deck| {
        if let Some(item) = deck.item_mut(id) {
            item.point = point;
            item.slides.clear();
            item.missing = false;
            item.error = None;
            item.note = None;
        }
    });
    let v = &mut app.program;
    v.thumbs.remove(&id);
    v.durations.remove(&id);
    if let Some(m) = v.music.as_mut().filter(|m| m.id == Some(id)) {
        m.id = None;
    }
    v.queue.push_back(id);
    let row = v.deck.index_of(id);
    refresh_hymns(app);
    let bibles = refresh_bibles(app);
    let selected = match row {
        Some(i) if app.program.selected == Some(i) => select(app, i),
        _ => Task::none(),
    };
    Task::batch([bibles, selected, load_next(app)])
}

/// Give text item `id` the point the editor saved. A live one shows it at
/// once with its look, with no transition.
pub fn set_text(app: &mut App, id: u64, point: Point) {
    let Point::Text { look, .. } = &point else {
        return;
    };
    let look = look.clone();
    edit(app, |deck| {
        if let Some(item) = deck.item_mut(id) {
            item.point = point;
        }
    });
    refresh_texts(app);
    forget_preview(app);
    let Some(i) = app.program.deck.index_of(id) else {
        return;
    };
    if app.live.present.point != Some(id) {
        return;
    }
    let item = &app.program.deck.items()[i];
    let (slides, name) = (item.slides.clone(), title(app, item));
    app.live.replace_slides(slides, 0);
    app.live.present.title = name;
    app.live.look = Some(look);
    restyle_live(app);
}

/// Drop the resolved page of the preview, its text changed under the same key.
fn forget_preview(app: &App) {
    if let Ok(mut cache) = app.program.preview_text.lock() {
        *cache = None;
    }
}

/// Insert `points` after the selected row, or at the end with no
/// selection, and select the last one so the next add follows it.
pub fn add_points(app: &mut App, points: Vec<Point>) -> Task<Msg> {
    if points.is_empty() {
        return Task::none();
    }
    let mut at = app.program.selected.map_or(usize::MAX, |i| i + 1);
    let mut ids = Vec::new();
    edit(app, |deck| {
        for p in points {
            let id = deck.insert(at, p);
            at = deck.index_of(id).unwrap_or(at) + 1;
            ids.push(id);
        }
    });
    refresh_hymns(app);
    refresh_texts(app);
    let bibles = refresh_bibles(app);
    let v = &mut app.program;
    v.confirm_clear = false;
    let row = ids.last().and_then(|id| v.deck.index_of(*id));
    v.queue.extend(ids);
    let selected = row.map_or_else(Task::none, |i| select(app, i));
    Task::batch([bibles, selected, load_next(app)])
}

/// The loaded Bible of version `code`: the main one or one the points loaded.
pub fn bible_for(app: &App, code: &str) -> Option<Arc<Bible>> {
    match &app.bible.bible {
        Some(b) if b.code == code => Some(b.clone()),
        _ => app.program.bibles.get(code).cloned(),
    }
}

/// The reference of a Bible point, a range from its lowest to its highest verse.
pub fn point_reference(book: usize, chapter: u32, verses: &[u32]) -> Reference {
    Reference {
        book,
        chapter,
        verses: verses
            .iter()
            .min()
            .zip(verses.iter().max())
            .map(|(a, b)| (*a, *b)),
    }
}

/// The title a Bible point goes live with, trimmed to the verses with text.
fn shown_title(b: &Bible, r: Reference, verses: &[u32]) -> String {
    sda_core::bible::format_reference(
        &super::bible::trimmed(b, r, verses),
        super::bible::version_language(&b.code),
    )
}

/// Page `page` of a Bible point under the live theme.
pub fn bible_page_scene(
    app: &App,
    item: &Item,
    page: usize,
    size: (u32, u32),
) -> Option<Arc<sda_render::Scene>> {
    let Point::Bible {
        version,
        book,
        chapter,
        verses,
    } = &item.point
    else {
        return None;
    };
    let b = bible_for(app, version)?;
    let title = shown_title(&b, point_reference(*book, *chapter, verses), verses);
    super::bible::verse_scene(app, item.slides.get(page)?, &title, size)
}

/// Pack Bible points under the live theme. A point whose version is not
/// installed is missing. A version not loaded yet starts its load.
/// The projector keeps what a live point shows until it goes live again.
pub fn refresh_bibles(app: &mut App) -> Task<Msg> {
    let dir = app.core.paths.bibles_dir.clone();
    let installed = super::bible::installed_versions(&dir);
    let mut filled = Vec::new();
    let mut loads = Vec::new();
    for item in app.program.deck.items() {
        let Point::Bible {
            version,
            book,
            chapter,
            verses,
        } = &item.point
        else {
            continue;
        };
        if !installed.contains(version) {
            filled.push((item.id, None));
            continue;
        }
        match bible_for(app, version) {
            Some(b) => {
                let r = point_reference(*book, *chapter, verses);
                filled.push((item.id, Some(super::bible::slides_for(app, &b, &r, verses))));
            }
            None if !app.program.bible_loads.contains(version) && !loads.contains(version) => {
                loads.push(version.clone());
            }
            None => {}
        }
    }
    let v = &mut app.program;
    for (id, slides) in filled {
        let Some(item) = v.deck.item_mut(id) else {
            continue;
        };
        item.missing = slides.is_none();
        item.slides = slides.unwrap_or_default();
    }
    v.bibles.retain(|code, _| installed.contains(code));
    v.bible_loads.extend(loads.iter().cloned());
    Task::batch(loads.into_iter().map(|code| {
        let done = code.clone();
        Task::perform(super::bible::read_version(dir.clone(), code), move |r| {
            Msg::Program(ProgramMsg::BibleLoaded(done.clone(), r))
        })
    }))
}

/// Hand the decoded deck images to the live state. Clones of an `Arc`.
fn share_images(app: &mut App) {
    let images = app
        .program
        .images
        .iter()
        .map(|(p, i)| (p.clone(), i.clone()));
    app.live.bitmaps.extend(images);
}

/// Change the deck through `f`. The live item hands new slides to the
/// projector, such as the rendered pages of a pptx, on the same page.
pub(super) fn edit(app: &mut App, f: impl FnOnce(&mut Deck)) {
    let before = live_item(app).map(|i| app.program.deck.items()[i].slides.clone());
    f(&mut app.program.deck);
    save_open(app);
    let Some(i) = live_item(app) else {
        return;
    };
    share_images(app);
    let slides = app.program.deck.items()[i].slides.clone();
    // A live item that failed keeps what the projector shows.
    if before.as_ref() != Some(&slides) && !slides.is_empty() {
        let index = app.live.present.index;
        app.live.replace_slides(slides, index);
    }
}

/// After a live slide change of a point. The selection and the transport
/// follow the live item.
pub fn follow_live(app: &mut App) {
    let Some(i) = live_item(app) else {
        return;
    };
    let path = app.program.deck.items()[i].path().map(Path::to_path_buf);
    let page = page_of_live(app, i);
    let v = &mut app.program;
    v.selected = Some(i);
    v.preview_page = page;
    v.scrub = None;
    v.opening = false;
    v.error = None;
    v.player = app
        .live
        .player
        .clone()
        .filter(|p| Some(p.file()) == path.as_deref());
}

// A reading adds slides around the point. These two map between a page of
// the point and a live slide index, so they must change together.

/// The page of live item `i` the live slide stands on.
fn page_of_live(app: &App, i: usize) -> usize {
    let index = app.live.present.index;
    match &app.live.reading {
        Some(r) => index
            .saturating_sub(r.before)
            .min(app.program.deck.items()[i].slides.len().saturating_sub(1)),
        None => index,
    }
}

/// The live slide index of page `page` of live item `i`. `None` when that
/// slide no longer shows the page, as after a theme change repacked the point.
fn live_of_page(app: &App, i: usize, page: usize) -> Option<usize> {
    let Some(r) = &app.live.reading else {
        return Some(page);
    };
    let index = page + r.before;
    let slide = app.program.deck.items()[i].slides.get(page)?;
    (app.live.present.slides.get(index) == Some(slide)).then_some(index)
}

/// The page of live item `i` that the live slide shows, for the LIVE tag.
pub fn live_page(app: &App, i: usize) -> Option<usize> {
    let index = app.live.present.index;
    let page = index.checked_sub(app.live.reading.as_ref().map_or(0, |r| r.before))?;
    (live_of_page(app, i, page) == Some(index)).then_some(page)
}

/// Show `error` on the row of the live item.
pub fn note_live(app: &mut App, error: String) {
    let Some(i) = live_item(app) else {
        return;
    };
    let id = app.program.deck.items()[i].id;
    if let Some(item) = app.program.deck.item_mut(id) {
        item.note = Some(error);
    }
}

/// Drop the note on the row of the live item, after its player opened.
pub fn clear_live_note(app: &mut App) {
    let Some(i) = live_item(app) else {
        return;
    };
    let id = app.program.deck.items()[i].id;
    if let Some(item) = app.program.deck.item_mut(id) {
        item.note = None;
    }
}

fn thumb_handle(img: &RgbaImage) -> image::Handle {
    image::Handle::from_rgba(img.width(), img.height(), img.as_raw().clone())
}

/// Mark item `id` as failed. It keeps its row and loses its slides.
fn fail(app: &mut App, id: u64, error: String) {
    log::warn!("media item failed to load: {error}");
    edit(app, |deck| {
        if let Some(item) = deck.item_mut(id) {
            item.slides.clear();
            item.error = Some(error);
        }
    });
}

/// Add files and the media inside folders as file points.
pub fn add(app: &mut App, paths: Vec<PathBuf>) -> Task<Msg> {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            files.extend(media::list_media(&p));
        } else {
            files.push(p);
        }
    }
    let mut points = Vec::new();
    let mut skipped = 0;
    for p in files {
        match media::kind_of(&p) {
            Some(kind) => points.push(Point::file(p, kind)),
            None => skipped += 1,
        }
    }
    app.program.skipped += skipped;
    add_points(app, points)
}

/// Start the loader of the next queued item. One file loads at a time, so
/// a drop of 200 photos never decodes them all at once.
pub fn load_next(app: &mut App) -> Task<Msg> {
    if app.program.loading {
        return Task::none();
    }
    let max = projector_size(app);
    let mut renders = Task::none();
    while let Some(id) = app.program.queue.pop_front() {
        let Some(item) = app.program.deck.items().iter().find(|i| i.id == id) else {
            continue;
        };
        // A gone file would only replace the warning with a decode error.
        if item.missing {
            continue;
        }
        // Hymn and Bible points have no loader yet.
        let (Some(path), Some(kind)) = (item.path().map(Path::to_path_buf), item.kind()) else {
            continue;
        };
        // The pptx reader cannot open these. Only the converter shows them,
        // and converter_changed queues them again once the check ends.
        if kind == Kind::Pptx && media::needs_converter(&path) {
            if app.core.converter.is_some() {
                if !render_pending(&app.program, id) {
                    app.program.render_queue.push_back(id);
                }
                renders = Task::batch([renders, render_next(app)]);
            } else if app.core.converter_checked {
                let e = app.core.strings.program_needs_converter.clone();
                fail(app, id, e);
            }
            continue;
        }
        let task = match kind {
            Kind::Image => crate::workers::load_image(id, path, max),
            Kind::Video => crate::workers::video_meta(id, path),
            Kind::Audio => crate::workers::audio_meta(id, path),
            Kind::Pptx => crate::workers::deck_pptx(id, path),
        };
        app.program.loading = true;
        return Task::batch([renders, task]);
    }
    renders
}

/// Load the rows that wait on the converter again after a check ended.
/// render_next drops its queue while no converter exists, so the parsed
/// pptx rows go back on it too.
pub fn converter_changed(app: &mut App) -> Task<Msg> {
    let found = app.core.converter.is_some();
    // A render of the live point would swap the hall to pages that may not
    // line up with the text pages.
    // shortcut: the live point renders only at the next Detect or start.
    // Render it once it leaves the projector if users miss the pages.
    let live = app.live.present.point;
    let v = &mut app.program;
    let mut load = Vec::new();
    let mut render = Vec::new();
    for item in v.deck.items() {
        if item.kind() != Some(Kind::Pptx) || render_pending(v, item.id) || live == Some(item.id) {
            continue;
        }
        if unconverted(item) {
            if !item.missing {
                load.push(item.id);
            }
        } else if found
            && item.path().is_some_and(|p| !media::needs_converter(p))
            && item.error.is_none()
            && !item.slides.is_empty()
            && !item
                .slides
                .iter()
                .any(|s| matches!(s, SlideContent::Bitmap(_)))
        {
            render.push(item.id);
        }
    }
    for id in &load {
        if let Some(item) = v.deck.item_mut(*id) {
            item.error = None;
        }
    }
    v.queue.extend(load);
    v.render_queue.extend(render);
    let rendered = render_next(app);
    Task::batch([rendered, load_next(app)])
}

/// True when item `id` waits for its render or renders now.
fn render_pending(v: &ProgramState, id: u64) -> bool {
    v.rendering == Some(id) || v.render_queue.contains(&id)
}

/// True for a slide file that only the converter can show and that has
/// no pages yet.
fn unconverted(item: &Item) -> bool {
    item.kind() == Some(Kind::Pptx)
        && item.slides.is_empty()
        && item.path().is_some_and(media::needs_converter)
}

/// True when the row of `item` warns that it needs a converter. It reads
/// the state and not the error text, so a language switch keeps it.
pub fn waits_on_converter(app: &App, item: &Item) -> bool {
    unconverted(item) && !item.missing && app.core.converter_checked && app.core.converter.is_none()
}

/// True while the converter renders the first pages of `item`.
pub fn converting(app: &App, item: &Item) -> bool {
    unconverted(item) && app.core.converter.is_some()
}

/// Start the render of the next queued pptx. One render runs at a time,
/// so two copies of one file never write the same cache folder together.
/// The second copy then finds the finished cache and only decodes it.
pub(crate) fn render_next(app: &mut App) -> Task<Msg> {
    // A tile render holds the converter. Its end calls this again.
    if app.program.rendering.is_some() || app.explorer.converting {
        return Task::none();
    }
    let Some(conv) = app.core.converter.clone() else {
        app.program.render_queue.clear();
        return Task::none();
    };
    let cache = app.core.paths.asis_cache.clone();
    let v = &mut app.program;
    while let Some(id) = v.render_queue.pop_front() {
        let Some(path) = v
            .deck
            .items()
            .iter()
            .find(|i| i.id == id)
            .and_then(|i| i.path().map(Path::to_path_buf))
        else {
            continue;
        };
        v.rendering = Some(id);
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
/// loads nothing. Only Go Live plays it.
fn select(app: &mut App, i: usize) -> Task<Msg> {
    let Some(item) = app.program.deck.items().get(i) else {
        return Task::none();
    };
    if let Point::Text { look, .. } = &item.point {
        let gone = app.program.issues.get(&item.id) == Some(&LookIssue::PictureGone);
        let look = look.clone();
        let v = &mut app.program;
        v.selected = Some(i);
        v.preview_page = 0;
        v.scrub = None;
        v.error = None;
        v.player = None;
        v.opening = false;
        return load_look(app, &look, gone);
    }
    let video = item.kind() == Some(Kind::Video) && item.error.is_none();
    let path = item.path().map(Path::to_path_buf).unwrap_or_default();
    let live = app
        .live
        .player
        .clone()
        .filter(|p| live_item(app) == Some(i) && p.file() == path);
    let max = projector_size(app);
    let v = &mut app.program;
    v.selected = Some(i);
    v.preview_page = 0;
    v.scrub = None;
    v.error = None;
    if !video {
        v.player = None;
        v.opening = false;
        return Task::none();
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
        item.path() == Some(path)
            || item
                .slides
                .iter()
                .any(|s| matches!(s, SlideContent::Bitmap(p) if p == path))
    })
}

/// Remove row `i`. The projector keeps showing a live item.
fn remove(app: &mut App, i: usize) -> Task<Msg> {
    let mut gone = None;
    edit(app, |deck| gone = deck.remove(i));
    let Some(item) = gone else {
        return Task::none();
    };
    let v = &mut app.program;
    v.undo = Some((i, item.point.clone()));
    let toast = show_toast(
        app,
        ToastKind::Removed,
        point_title(&app.core.strings, &item.point),
        TOAST_SECS,
    );
    let done = removed(app, i, item);
    Task::batch([toast, done])
}

/// Drop what removed row `i` held and move the selection.
fn removed(app: &mut App, i: usize, item: Item) -> Task<Msg> {
    let v = &mut app.program;
    v.confirm_clear = false;
    if v.place == Some(item.id) {
        // Next point then takes the item that followed the removed one.
        v.place = i.checked_sub(1).map(|j| v.deck.items()[j].id);
    }
    if let Some(m) = v.music.as_mut().filter(|m| m.id == Some(item.id)) {
        m.id = None;
    }
    v.thumbs.remove(&item.id);
    v.durations.remove(&item.id);
    let pages = item.slides.iter().filter_map(|s| match s {
        SlideContent::Bitmap(page) => Some(page),
        _ => None,
    });
    for path in item.path().into_iter().chain(pages.map(PathBuf::as_path)) {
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
        return select(app, next);
    }
    if sel > i {
        v.selected = Some(sel - 1);
    }
    Task::none()
}

/// Put the last removed point back on its row, or the last row when the
/// list got shorter.
fn undo(app: &mut App) -> Task<Msg> {
    let Some((i, point)) = app.program.undo.take() else {
        return Task::none();
    };
    let at = i.min(app.program.deck.len());
    let mut id = 0;
    edit(app, |deck| id = deck.insert(at, point));
    let v = &mut app.program;
    v.toast = None;
    v.confirm_clear = false;
    v.queue.push_back(id);
    refresh_hymns(app);
    refresh_texts(app);
    let bibles = refresh_bibles(app);
    let selected = select(app, at);
    Task::batch([bibles, selected, load_next(app)])
}

/// True when the item at `i` can go live. A sound has no slides.
pub fn ready(deck: &Deck, i: usize) -> bool {
    deck.items().get(i).is_some_and(|it| {
        (!it.slides.is_empty() || it.kind() == Some(Kind::Audio))
            && it.error.is_none()
            && !it.missing
    })
}

/// Make item `id` the live point. The one before it is done.
fn take_place(v: &mut ProgramState, id: u64) {
    v.preview_page = 0;
    if let Some(old) = v.place.replace(id)
        && old != id
    {
        v.done.insert(old);
    }
}

/// Play sound item `i` in the music slot from the start and show its screen.
fn sound_live(app: &mut App, i: usize) -> Task<Msg> {
    let it = &app.program.deck.items()[i];
    let (id, name) = (it.id, title(app, it));
    let path = it.path().map(Path::to_path_buf).unwrap_or_default();
    let screen = match it.point {
        Point::File { screen, .. } => screen,
        _ => Screen::Black,
    };
    let v = &mut app.program;
    v.music_error = None;
    let open = match v.music.as_mut() {
        Some(m) if m.id == Some(id) && m.player.is_some() => {
            m.scrub = None;
            if let Some(p) = &m.player {
                p.seek(Duration::ZERO);
            }
            Task::none()
        }
        _ => {
            v.music = Some(Music {
                id: Some(id),
                opened: id,
                path: path.clone(),
                player: None,
                scrub: None,
                name: None,
            });
            crate::workers::open_music(id, path)
        }
    };
    take_place(v, id);
    let selected = select(app, i);
    if screen != Screen::Keep {
        let mut p = Presentation::default();
        let empty = SlideContent::Styled(sda_core::model::Slide::default());
        p.load(name, None, vec![empty], Source::Program);
        p.blank = screen == Screen::Black;
        p.point = Some(id);
        app.live.go(p);
    }
    play_music(app);
    Task::batch([open, selected])
}

/// Play a sound that no row owns in the music slot from the start. What is
/// live stays as it is.
pub fn play_sound(app: &mut App, name: String, path: PathBuf) -> Task<Msg> {
    let v = &mut app.program;
    v.music_error = None;
    let open = match v.music.as_mut() {
        // A sound point whose row is gone has no name. It is another sound.
        Some(m) if m.name.is_some() && m.path == path && m.player.is_some() => {
            m.scrub = None;
            if let Some(p) = &m.player {
                p.seek(Duration::ZERO);
            }
            Task::none()
        }
        _ => {
            let opened = v.deck.take_id();
            v.music = Some(Music {
                id: None,
                opened,
                path: path.clone(),
                player: None,
                scrub: None,
                name: Some(name),
            });
            crate::workers::open_music(opened, path)
        }
    };
    play_music(app);
    open
}

/// Put item `item` live as its own presentation and make it the live point.
pub fn go_live(app: &mut App, item: usize) -> Task<Msg> {
    if !ready(&app.program.deck, item) {
        return Task::none();
    }
    let it = &app.program.deck.items()[item];
    if it.kind() == Some(Kind::Audio) {
        return sound_live(app, item);
    }
    let id = it.id;
    let mut p = Presentation::default();
    let mut verses_shown = None;
    let mut reading = None;
    let hymn = match &it.point {
        Point::Hymn { path, .. } => {
            let Some(h) = app.core.searcher.as_ref().and_then(|s| s.hymn_at(path)) else {
                return Task::none();
            };
            Some(h.clone())
        }
        Point::Bible {
            version,
            book,
            chapter,
            verses,
        } => {
            let Some(b) = bible_for(app, version) else {
                return Task::none();
            };
            let r = point_reference(*book, *chapter, verses);
            let slides = super::bible::slides_for(app, &b, &r, verses);
            if slides.is_empty() {
                return Task::none();
            }
            let reference = shown_title(&b, r, verses);
            let subtitle = super::bible::subtitle_for(app, &b, &r);
            p.load(
                reference.clone(),
                Some(subtitle),
                slides.clone(),
                Source::Bible {
                    version: version.clone(),
                    reference,
                },
            );
            verses_shown = Some((version.clone(), *book, *chapter, slides));
            reading = Some((b, *book, *chapter));
            None
        }
        _ => {
            p.load(title(app, it), None, it.slides.clone(), Source::Program);
            None
        }
    };
    if let Some(h) = &hymn {
        let slides = super::present::hymn_slides(app, h);
        // Source::Hymn lets the as is swap find the live hymn.
        p.load(
            super::present::title_of(h),
            Some(h.library.clone()),
            slides,
            Source::Hymn(h.path.clone()),
        );
    }
    p.point = Some(id);
    take_place(&mut app.program, id);
    share_images(app);
    let player = app.program.player.clone();
    app.live.go_deck(p, player);
    if let Point::Text { look, .. } = &app.program.deck.items()[item].point {
        app.live.look = Some(look.clone());
        restyle_live(app);
    }
    if let Some((b, book, chapter)) = reading {
        app.live.read(b, book, chapter);
    }
    follow_live(app);
    if let Some(h) = &hymn {
        super::present::record_hymn(app, h);
    }
    if let Some((version, book, chapter, slides)) = &verses_shown {
        super::bible::record_slides(app, version, *book, *chapter, slides);
    }
    let max = projector_size(app);
    let video = crate::workers::live_video(&mut app.live, max);
    Task::batch([super::present::pending_load(app), video])
}

/// Go live on the next ready item after the live point, or the one before.
fn step_point(app: &mut App, forward: bool) -> Task<Msg> {
    let deck = &app.program.deck;
    let at = app.program.place.and_then(|id| deck.index_of(id));
    let found = if forward {
        (at.map_or(0, |i| i + 1)..deck.len()).find(|i| ready(deck, *i))
    } else {
        at.and_then(|i| (0..i).rev().find(|i| ready(deck, *i)))
    };
    match found {
        Some(i) => go_live(app, i),
        None => Task::none(),
    }
}

/// Indices into `programs` of the menu rows: the names that hold the
/// filter, case and accents ignored.
pub fn menu_rows(app: &App) -> Vec<usize> {
    let v = &app.program;
    let q = v
        .menu
        .as_ref()
        .map(|m| sda_core::fold::fold(m.filter.trim()))
        .unwrap_or_default();
    v.programs
        .iter()
        .enumerate()
        .filter(|(_, p)| sda_core::fold::fold(&p.name).contains(&q))
        .map(|(i, _)| i)
        .collect()
}

/// Escape while the menu is open. It ends a rename first, then the menu.
pub fn menu_escape(app: &mut App) {
    let v = &mut app.program;
    match v.menu.as_mut() {
        Some(m) if m.rename.is_some() => m.rename = None,
        _ => v.menu = None,
    }
}

fn focus_all(id: &'static str) -> Task<Msg> {
    use iced::widget::{Id, operation};
    operation::focus(Id::new(id)).chain(operation::select_all(Id::new(id)))
}

/// Show every program with the cursor on the open one and start a rename.
fn start_rename(app: &mut App) -> Task<Msg> {
    let v = &mut app.program;
    let Some(p) = v.programs.get(v.open) else {
        return Task::none();
    };
    v.menu = Some(Menu {
        at: v.open,
        rename: Some(p.name.clone()),
        ..Menu::default()
    });
    focus_all(RENAME_ID)
}

fn switch(app: &mut App, index: usize) -> Task<Msg> {
    app.program.menu = None;
    if index == app.program.open {
        return Task::none();
    }
    open_program(app, index)
}

fn new_program(app: &mut App) -> Task<Msg> {
    let v = &mut app.program;
    let p = Program {
        id: saved::fresh_id(&v.programs),
        name: app.core.strings.program_new.clone(),
        points: Vec::new(),
    };
    if let Err(e) = saved::save(&app.core.paths.programs, &p) {
        log::warn!("saving program {} failed: {e}", p.id);
    }
    let id = p.id.clone();
    v.programs.push(p);
    saved::sort(&mut v.programs);
    let i = v.programs.iter().position(|p| p.id == id).unwrap_or(0);
    let opened = open_program(app, i);
    Task::batch([opened, start_rename(app)])
}

fn rename_done(app: &mut App) {
    let v = &mut app.program;
    let Some(name) = v
        .menu
        .take_if(|m| m.rename.is_some())
        .and_then(|m| m.rename)
    else {
        return;
    };
    let name = name.trim();
    let Some(p) = v.programs.get_mut(v.open) else {
        return;
    };
    if name.is_empty() || name == p.name {
        return;
    }
    p.name = name.to_string();
    if let Err(e) = saved::save(&app.core.paths.programs, p) {
        log::warn!("saving program {} failed: {e}", p.id);
    }
    let id = p.id.clone();
    saved::sort(&mut v.programs);
    v.open = v.programs.iter().position(|p| p.id == id).unwrap_or(0);
}

fn delete_open(app: &mut App) -> Task<Msg> {
    let dir = app.core.paths.programs.clone();
    let v = &mut app.program;
    let Some(id) = v.programs.get(v.open).map(|p| p.id.clone()) else {
        return Task::none();
    };
    // A program never edited has no file, so only a file left on disk is a failure.
    if let Err(e) = saved::delete(&dir, &id)
        && dir.join(format!("{id}.json")).exists()
    {
        log::warn!("deleting program {id} failed: {e}");
        return Task::none();
    }
    v.programs.remove(v.open);
    if v.programs.is_empty() {
        v.programs.push(Program {
            id: saved::fresh_id(&[]),
            name: app.core.strings.program_default_name.clone(),
            points: Vec::new(),
        });
    }
    v.menu = None;
    let i = v.open.min(v.programs.len() - 1);
    open_program(app, i)
}

/// The program menu messages, and the keys the menu takes while it is open.
fn menu_update(app: &mut App, msg: ProgramMsg) -> Task<Msg> {
    let rows = menu_rows(app);
    let v = &mut app.program;
    match msg {
        ProgramMsg::MenuToggle if v.menu.is_some() => v.menu = None,
        ProgramMsg::MenuToggle => {
            v.menu = Some(Menu {
                at: v.open,
                ..Menu::default()
            });
            return focus_all(MENU_FILTER_ID);
        }
        ProgramMsg::MenuFilter(text) => {
            if let Some(m) = v.menu.as_mut() {
                m.filter = text;
                m.at = 0;
            }
        }
        ProgramMsg::MenuMove(by) | ProgramMsg::MoveSelection(by) => {
            if let Some(m) = v.menu.as_mut() {
                let last = rows.len().saturating_sub(1) as i64;
                m.at = (m.at as i64 + by as i64).clamp(0, last) as usize;
            }
        }
        ProgramMsg::Switch(index) => return switch(app, index),
        ProgramMsg::GoLive => {
            let Some(m) = v.menu.as_ref() else {
                return Task::none();
            };
            if m.rename.is_some() {
                rename_done(app);
            } else if let Some(i) = rows.get(m.at) {
                return switch(app, *i);
            }
        }
        ProgramMsg::New => return new_program(app),
        ProgramMsg::RenameStart => return start_rename(app),
        ProgramMsg::RenameEdit(text) => {
            if let Some(r) = v.menu.as_mut().and_then(|m| m.rename.as_mut()) {
                *r = text;
            }
        }
        ProgramMsg::RenameDone => rename_done(app),
        ProgramMsg::DeleteAsk => {
            if let Some(m) = v.menu.as_mut() {
                m.rename = None;
                m.confirm_delete = true;
            }
        }
        ProgramMsg::DeleteConfirm => return delete_open(app),
        _ => {}
    }
    Task::none()
}

pub fn update(app: &mut App, msg: ProgramMsg) -> Task<Msg> {
    if app.program.confirm_clear && matches!(msg, ProgramMsg::GoLive) {
        return update(app, ProgramMsg::Clear);
    }
    if app.program.menu.is_some()
        && matches!(msg, ProgramMsg::MoveSelection(_) | ProgramMsg::GoLive)
    {
        return menu_update(app, msg);
    }
    if let (ProgramMsg::MoveSelection(by), false) = (&msg, app.program.add.results.is_empty()) {
        let add = &mut app.program.add;
        if add.open {
            let last = add.results.len() as i64 - 1;
            add.at = (add.at as i64 + *by as i64).clamp(0, last) as usize;
        }
        add.open = true;
        set_preview(app);
        return Task::none();
    }
    let v = &mut app.program;
    match msg {
        ProgramMsg::Add => {
            v.skipped = 0;
            let start = selected_path(app)
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| super::downloads::dir(app));
            return Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_directory(start)
                        .pick_files()
                        .await
                        .map(|hs| hs.iter().map(|h| h.path().to_path_buf()).collect())
                        .unwrap_or_default()
                },
                |p: Vec<PathBuf>| Msg::Program(ProgramMsg::FilesChosen(p)),
            );
        }
        ProgramMsg::FilesChosen(paths) => return add(app, paths),
        ProgramMsg::AddPoint(point) => {
            let done = add_points(app, vec![point]);
            if app.tab == crate::msg::Tab::Program {
                return done;
            }
            return Task::batch([done, added_toast(app)]);
        }
        ProgramMsg::BibleLoaded(code, result) => {
            v.bible_loads.remove(&code);
            match result {
                Ok(b) => {
                    v.bibles.insert(code, b);
                    return refresh_bibles(app);
                }
                Err(e) => log::warn!("loading bible {code} for the program failed: {e}"),
            }
        }
        ProgramMsg::PreviewPage(page) => {
            v.preview_page = page;
            if let Some(i) = v.selected.filter(|i| Some(*i) == live_item(app))
                && let Some(index) = live_of_page(app, i, page)
            {
                app.live.jump(index + 1);
                let scroll = super::bible::after_live_move(app);
                follow_live(app);
                return scroll;
            }
        }
        ProgramMsg::Select(i) => {
            v.confirm_clear = false;
            return select(app, i);
        }
        ProgramMsg::Press(i) => {
            v.confirm_clear = false;
            let Some(id) = v.deck.items().get(i).map(|item| item.id) else {
                return Task::none();
            };
            v.drag = Some(Drag {
                id,
                before: v.deck.ids(),
            });
            return select(app, i);
        }
        ProgramMsg::Enter(to) => {
            let Some(from) = v.drag.as_ref().and_then(|d| v.deck.index_of(d.id)) else {
                return Task::none();
            };
            if from != to && to < v.deck.len() {
                edit(app, |deck| deck.move_item(from, to));
                app.program.selected = Some(to);
            }
        }
        ProgramMsg::Release => {
            if v.drag.take().is_some() {
                save_open(app);
            }
        }
        ProgramMsg::CancelDrag => {
            v.confirm_clear = false;
            if let Some(drag) = v.drag.take() {
                edit(app, |deck| deck.reorder(&drag.before));
                app.program.selected = app.program.deck.index_of(drag.id);
            }
        }
        ProgramMsg::MoveSelection(by) => {
            let len = v.deck.len();
            if len == 0 {
                return Task::none();
            }
            let cur = v.selected.unwrap_or(0) as i64;
            let next = (cur + by as i64).clamp(0, len as i64 - 1) as usize;
            return select(app, next);
        }
        ProgramMsg::MoveSelected(by) => {
            let Some(from) = v.selected else {
                return Task::none();
            };
            let to = (from as i64 + by as i64).clamp(0, v.deck.len() as i64 - 1) as usize;
            edit(app, |deck| deck.move_item(from, to));
            app.program.selected = Some(to);
        }
        ProgramMsg::Remove(i) => return remove(app, i),
        ProgramMsg::Undo => return undo(app),
        ProgramMsg::ToastGone(seq) => {
            if v.toast.as_ref().is_some_and(|t| t.seq == seq) {
                v.toast = None;
            }
        }
        ProgramMsg::RemoveSelected => {
            if let Some(i) = v.selected {
                return remove(app, i);
            }
        }
        ProgramMsg::Clear => {
            if app.program.deck.is_empty() {
                return Task::none();
            }
            let v = &mut app.program;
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
            if let Some(m) = v.music.as_mut() {
                m.id = None;
            }
            v.place = None;
            v.done.clear();
            if removal_toast(app).is_some() {
                app.program.toast = None;
            }
            app.program.undo = None;
            save_open(app);
        }
        ProgramMsg::ImageLoaded(id, result) => {
            v.loading = false;
            match result {
                Ok(img) => {
                    if let Some(i) = v.deck.index_of(id) {
                        if let Some(path) = v.deck.items()[i].path() {
                            v.images.insert(path.to_path_buf(), img.full);
                        }
                        v.thumbs.insert(id, thumb_handle(&img.thumb));
                        // A live item draws the image as soon as it is decoded.
                        edit(app, |_| {});
                    }
                }
                Err(e) => fail(app, id, e),
            }
            return load_next(app);
        }
        ProgramMsg::PictureLoaded(path, result) => {
            v.picture_loads.remove(&path);
            match result {
                // A late result for a look no row and no editor shows is dropped.
                Ok(img) if picture_wanted(app, &path) => {
                    app.program.images.insert(path, img.full);
                }
                Ok(_) => {}
                Err(e) => log::warn!("picture for a preview failed: {e}"),
            }
        }
        ProgramMsg::VideoProbed(id, result) => {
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
        ProgramMsg::PptxParsed(id, result) => {
            v.loading = false;
            let render = match result {
                Ok(slides) => {
                    edit(app, |deck| {
                        if let Some(item) = deck.item_mut(id) {
                            item.slides = slides.into_iter().map(SlideContent::Styled).collect();
                        }
                    });
                    app.program.render_queue.push_back(id);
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
        ProgramMsg::PptxRendered(id, result) => {
            v.rendering = None;
            match result {
                Ok(pages) if v.deck.index_of(id).is_some() => {
                    if let Some((_, first)) = pages.first() {
                        v.thumbs.insert(id, thumb_handle(&page_thumb(first)));
                    }
                    let pngs: Vec<PathBuf> = pages.iter().map(|(p, _)| p.clone()).collect();
                    v.images.extend(pages);
                    edit(app, |deck| {
                        if let Some(item) = deck.item_mut(id) {
                            item.slides = pngs.into_iter().map(SlideContent::Bitmap).collect();
                        }
                    });
                }
                // The row is gone. Its pages are not kept.
                Ok(_) => {}
                Err(e) => {
                    log::warn!("pptx render failed: {e}");
                    let failed = app.core.strings.program_convert_failed.clone();
                    match v.deck.item_mut(id) {
                        Some(item) if item.slides.is_empty() => item.error = Some(failed),
                        Some(item) => item.note = Some(e),
                        None => {}
                    }
                }
            }
            let deck = render_next(app);
            return Task::batch([deck, super::explorer::picture_next(app)]);
        }
        // A result for an older selection is dropped. The newer one is
        // still opening.
        ProgramMsg::Opened(Ok(player)) => {
            let wanted = selected_path(app).as_deref() == Some(player.file());
            let v = &mut app.program;
            if v.opening && wanted {
                v.opening = false;
                v.scrub = None;
                player.set_volume(v.volume);
                v.player = Some(player);
            }
        }
        ProgramMsg::Opened(Err(e)) => {
            v.scrub = None;
            if v.opening {
                v.opening = false;
                v.error = Some(e);
            }
        }
        // A result for a sound that is no longer loaded is dropped.
        ProgramMsg::MusicOpened(id, Ok(player)) => {
            if let Some(m) = v
                .music
                .as_mut()
                .filter(|m| m.opened == id && m.player.is_none())
            {
                player.set_volume(v.volume);
                m.player = Some(player);
                play_music(app);
            }
        }
        ProgramMsg::MusicOpened(id, Err(e)) => {
            if let Some(m) = v.music.take_if(|m| m.opened == id) {
                if m.id.is_none() {
                    log::warn!("sound failed to open: {e}");
                    v.music_error = Some((m.path, e));
                } else {
                    fail(app, id, e);
                }
            }
        }
        ProgramMsg::Toggle => {
            v.scrub = None;
            if let Some(p) = &v.player {
                p.toggle();
            }
        }
        ProgramMsg::Scrub(secs) => v.scrub = Some(secs),
        ProgramMsg::Seek(secs) => {
            // The release value from the view can lag the last scrub in one batch.
            let target = v.scrub.take().unwrap_or(secs);
            if let Some(p) = &v.player {
                p.seek(Duration::from_secs_f32(target.max(0.0)));
            }
        }
        ProgramMsg::Step(by) => {
            v.scrub = None;
            if let Some(p) = &v.player {
                p.step(by);
            }
        }
        ProgramMsg::Volume(vol) => {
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
        ProgramMsg::MusicToggle => {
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
                play_music(app);
            }
        }
        ProgramMsg::MusicScrub(secs) => {
            if let Some(m) = v.music.as_mut() {
                m.scrub = Some(secs);
            }
        }
        ProgramMsg::MusicSeek(secs) => {
            if let Some(m) = v.music.as_mut() {
                // The release value can lag the last scrub in one batch.
                let target = m.scrub.take().unwrap_or(secs);
                if let Some(p) = &m.player {
                    p.seek(Duration::from_secs_f32(target.max(0.0)));
                }
            }
        }
        ProgramMsg::MusicTick => {
            if let Some(p) = music_player(app) {
                p.tick();
            }
        }
        ProgramMsg::MusicClose => {
            v.music = None;
            v.music_error = None;
        }
        ProgramMsg::PlayAccompaniment => {
            let hymn = v
                .selected
                .and_then(|i| v.deck.items().get(i))
                .and_then(|it| match &it.point {
                    Point::Hymn {
                        path,
                        number,
                        title,
                        library,
                    } => Some((path.clone(), number.clone(), title.clone(), library.clone())),
                    _ => None,
                });
            if let Some((path, number, title, library)) = hymn {
                return super::hymnals::play_accompaniment(
                    app,
                    &library,
                    &path,
                    number.as_deref(),
                    &title,
                );
            }
        }
        ProgramMsg::GoLive => {
            let i = v.selected.unwrap_or(0);
            return go_live(app, i);
        }
        ProgramMsg::GoLiveAt(i) => return go_live(app, i),
        ProgramMsg::EditPoint(i) => {
            let id = v
                .deck
                .items()
                .get(i)
                .filter(|it| matches!(it.point, Point::Text { .. }))
                .map(|it| it.id);
            if let Some(id) = id {
                return super::editor::update(app, crate::msg::EditorMsg::OpenText(id));
            }
        }
        ProgramMsg::Screen(choice) => {
            let Some(id) = v
                .selected
                .and_then(|i| v.deck.items().get(i))
                .map(|it| it.id)
            else {
                return Task::none();
            };
            edit(app, |deck| {
                if let Some(Point::File {
                    kind: Kind::Audio,
                    screen,
                    ..
                }) = deck.item_mut(id).map(|it| &mut it.point)
                {
                    *screen = choice;
                }
            });
        }
        ProgramMsg::NextPoint => return step_point(app, true),
        ProgramMsg::PrevPoint => return step_point(app, false),
        ProgramMsg::Query(text) => {
            app.program.add.results = add_hits(app, &text);
            let add = &mut app.program.add;
            add.query = text;
            add.at = 0;
            add.open = true;
            set_preview(app);
        }
        ProgramMsg::ResultPick(i) => return pick(app, i),
        ProgramMsg::ResultsClose => {
            let add = &mut app.program.add;
            add.open = false;
            add.preview = None;
            add.preview_title = None;
        }
        ProgramMsg::AddHymnal(name) => {
            let picked = super::hymnals::update(app, crate::msg::HymnalsMsg::Pick(name));
            requery(app);
            return picked;
        }
        ProgramMsg::NextHymnal => {
            let names = add_hymnals(app);
            let Some(at) = names.iter().position(|(_, _, current)| *current) else {
                return Task::none();
            };
            let (next, _, _) = names[(at + 1) % names.len()].clone();
            return update(app, ProgramMsg::AddHymnal(next));
        }
        ProgramMsg::Locate(row) => {
            let Some(item) = app.program.deck.items().get(row) else {
                return Task::none();
            };
            let id = item.id;
            let (Point::File { path, .. }
            | Point::Text {
                look: Look::Picture { path },
                ..
            }) = &item.point
            else {
                if let Point::Text { .. } = item.point {
                    return Task::none();
                }
                let typed = title(app, item);
                app.program.add.replace = Some(id);
                let _ = update(app, ProgramMsg::Query(typed));
                return iced::widget::operation::focus(iced::widget::Id::new(
                    crate::view::program::ADD_ID,
                ));
            };
            let start = path.parent().filter(|d| d.is_dir()).map(Path::to_path_buf);
            let start = start.unwrap_or_else(|| super::downloads::dir(app));
            return Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_directory(start)
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                move |p| Msg::Program(ProgramMsg::Located(id, p)),
            );
        }
        ProgramMsg::Located(id, Some(path)) => {
            let Some(kind) = media::kind_of(&path) else {
                return Task::none();
            };
            let point = v.deck.index_of(id).map(|i| &v.deck.items()[i].point);
            if let Some(Point::Text { .. }) = point {
                if kind == Kind::Image {
                    edit(app, |deck| {
                        if let Some(Point::Text { look, .. }) =
                            deck.item_mut(id).map(|it| &mut it.point)
                        {
                            *look = Look::Picture { path };
                        }
                    });
                    refresh_texts(app);
                    forget_preview(app);
                }
                return Task::none();
            }
            let Some(Point::File { screen, .. }) = point.cloned() else {
                return Task::none();
            };
            return replace_point(app, id, Point::File { path, kind, screen });
        }
        ProgramMsg::Located(_, None) => {}
        m @ (ProgramMsg::MenuToggle
        | ProgramMsg::MenuFilter(_)
        | ProgramMsg::MenuMove(_)
        | ProgramMsg::Switch(_)
        | ProgramMsg::New
        | ProgramMsg::RenameStart
        | ProgramMsg::RenameEdit(_)
        | ProgramMsg::RenameDone
        | ProgramMsg::DeleteAsk
        | ProgramMsg::DeleteConfirm) => return menu_update(app, m),
    }
    Task::none()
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
