//! The media explorer of the Program tab. Folder reads run off the UI
//! thread and come back as `ExplorerMsg::Listed`.

use crate::app::App;
use crate::msg::explorer::Picture;
use crate::msg::{ExplorerMsg, Msg};
use crate::state::program;
use crate::workers;
use iced::Task;
use iced::widget;
use sda_core::asis::Converter;
use sda_core::i18n::Strings;
use sda_core::media::{self, Kind, Listing};
use sda_core::model::Slide;
use sda_core::resolve::{ResolvedSlide, SlideContent, resolve};
use sda_render::{Layer, Scene};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const MAX_TILES: usize = 200;
/// The size a tile picture is loaded at, twice the drawn tile.
pub const TILE_PX: (u32, u32) = (256, 144);

/// The picture of a file tile. A file with no entry shows its kind icon.
pub enum Tile {
    Image(widget::image::Handle),
    /// The parsed first page of a slide file.
    Slide(Box<Slide>),
    Failed,
}
pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);

#[derive(Default)]
pub enum Body {
    /// A folder read is running.
    #[default]
    Opening,
    Listed(Listing),
    Unreadable,
}

pub struct ExplorerState {
    /// Empty until the first folder read lands.
    pub dir: PathBuf,
    /// The home folder as the first folder read found it.
    pub home: PathBuf,
    pub body: Body,
    /// Name of the folder shown in place of a saved folder that is gone.
    pub gone: Option<String>,
    /// Counts folder requests. A result with another number is dropped.
    pub seq: u64,
    /// The last added file and when. Guards a double click.
    pub last_add: Option<(PathBuf, Instant)>,
    pub scroll: widget::Id,
    // shortcut: pictures of the open folder only, keep an LRU over folders if going back to a big folder feels slow
    pub pictures: HashMap<PathBuf, Tile>,
    /// The modification time of each listed file when it was queued.
    stamps: HashMap<PathBuf, i64>,
    /// Files whose picture waits, in list order.
    pub queue: VecDeque<PathBuf>,
    /// The file whose picture loads now. One loads at a time.
    pub loading: Option<PathBuf>,
    /// A tile render holds the converter. No deck render starts meanwhile.
    pub converting: bool,
    /// Slide tiles resolved under the theme whose key is first.
    slide_text: Mutex<(u64, HashMap<PathBuf, Arc<ResolvedSlide>>)>,
}

impl Default for ExplorerState {
    fn default() -> Self {
        ExplorerState {
            dir: PathBuf::new(),
            home: PathBuf::new(),
            body: Body::default(),
            gone: None,
            seq: 0,
            last_add: None,
            scroll: widget::Id::new("explorer"),
            pictures: HashMap::new(),
            stamps: HashMap::new(),
            queue: VecDeque::new(),
            loading: None,
            converting: false,
            slide_text: Mutex::default(),
        }
    }
}

/// Runs when the Program tab opens. Until a folder is known the worker
/// picks the start folder, since a saved folder may sit on a dead share.
pub fn opened(app: &mut App) -> Task<Msg> {
    let v = &mut app.explorer;
    if v.dir.as_os_str().is_empty() {
        v.seq += 1;
        let saved = app.core.cfg.media_dir.clone().map(PathBuf::from);
        return workers::explorer_start(v.seq, saved, app.core.paths.inbox.clone());
    }
    refresh(app)
}

/// Read the folder again and keep the shown body until the result lands.
fn refresh(app: &mut App) -> Task<Msg> {
    let v = &mut app.explorer;
    v.seq += 1;
    workers::explorer_list(v.seq, v.dir.clone())
}

fn open(app: &mut App, dir: PathBuf) -> Task<Msg> {
    app.core.cfg.media_dir = Some(dir.to_string_lossy().into_owned());
    app.core.save_cfg();
    let v = &mut app.explorer;
    v.dir = dir;
    v.gone = None;
    v.body = Body::Opening;
    v.pictures.clear();
    v.stamps.clear();
    v.queue.clear();
    if let Ok(c) = v.slide_text.get_mut() {
        c.1.clear();
    }
    refresh(app)
}

pub fn update(app: &mut App, msg: ExplorerMsg) -> Task<Msg> {
    match msg {
        ExplorerMsg::Open(dir) => return open(app, dir),
        ExplorerMsg::Up => {
            if let Some(p) = app.explorer.dir.parent() {
                let p = p.to_path_buf();
                return open(app, p);
            }
        }
        ExplorerMsg::Refresh => return opened(app),
        ExplorerMsg::Started(seq, start) => {
            let v = &mut app.explorer;
            v.home = start.home;
            if seq != v.seq {
                return Task::none();
            }
            v.gone = start.gone.then(|| {
                start
                    .dir
                    .file_name()
                    .unwrap_or(start.dir.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            });
            v.dir = start.dir;
            return listed(app, start.listing);
        }
        ExplorerMsg::Listed(seq, r) => {
            if seq != app.explorer.seq {
                return Task::none();
            }
            return listed(app, r);
        }
        ExplorerMsg::Add(path) => {
            if media::kind_of(&path).is_none() {
                return Task::none();
            }
            if !path.is_file() {
                return refresh(app);
            }
            let now = Instant::now();
            if let Some((p, t)) = &app.explorer.last_add
                && *p == path
                && now.duration_since(*t) < DOUBLE_CLICK
            {
                return Task::none();
            }
            app.explorer.last_add = Some((path.clone(), now));
            return program::add(app, vec![path]);
        }
        ExplorerMsg::Pictured(path, r) => return pictured(app, path, r),
    }
    Task::none()
}

/// Take the listing of the open folder. Pictures of files that are still
/// listed and unchanged stay.
fn listed(app: &mut App, r: Result<Listing, String>) -> Task<Msg> {
    let v = &mut app.explorer;
    v.body = match r {
        Ok(l) => {
            let files = &l.files[..shown(&l).1];
            let stamps: HashMap<PathBuf, i64> = files
                .iter()
                .cloned()
                .zip(l.modified.iter().copied())
                .collect();
            // A file replaced since its picture loaded loads again.
            let changed = |f: &PathBuf| v.stamps.get(f) != stamps.get(f);
            v.pictures
                .retain(|p, _| stamps.contains_key(p) && v.stamps.get(p) == stamps.get(p));
            let waiting: HashSet<PathBuf> = v.queue.drain(..).collect();
            v.queue = files
                .iter()
                .filter(|f| {
                    media::kind_of(f) != Some(Kind::Audio)
                        && (waiting.contains(*f)
                            || (!v.pictures.contains_key(*f)
                                && (v.loading.as_ref() != Some(*f) || changed(f))))
                })
                .cloned()
                .collect();
            v.stamps = stamps;
            Body::Listed(l)
        }
        Err(e) => {
            log::warn!("reading {} failed: {e}", v.dir.display());
            v.pictures.clear();
            v.stamps.clear();
            v.queue.clear();
            Body::Unreadable
        }
    };
    picture_next(app)
}

fn pictured(app: &mut App, path: PathBuf, r: Result<Picture, String>) -> Task<Msg> {
    let conv_waits = tile_converter(app).is_some() || !app.core.converter_checked;
    let v = &mut app.explorer;
    v.loading = None;
    let converted = std::mem::take(&mut v.converting);
    // A picture of a folder the operator left is dropped.
    if path.parent() == Some(v.dir.as_path()) {
        // A parsed or failed slide file waits for its true first page.
        let again = !converted
            && conv_waits
            && media::kind_of(&path) == Some(Kind::Pptx)
            && !matches!(r, Ok(Picture::Image(_)));
        let tile = match r {
            Ok(Picture::Image(img)) => Some(Tile::Image(widget::image::Handle::from_rgba(
                img.width(),
                img.height(),
                img.as_raw().clone(),
            ))),
            Ok(Picture::Slide(s)) => Some(Tile::Slide(s)),
            Ok(Picture::Icon) => None,
            Err(e) => {
                log::warn!("tile picture of {} failed: {e}", path.display());
                Some(Tile::Failed)
            }
        };
        if let Some(tile) = tile {
            v.pictures.insert(path.clone(), tile);
        }
        if again {
            v.queue.push_back(path);
        }
    }
    // The deck renders go before the next tile render.
    let deck = if converted {
        program::render_next(app)
    } else {
        Task::none()
    };
    Task::batch([deck, picture_next(app)])
}

/// True when the next load of a queued slide file runs the converter.
fn gated(pictures: &HashMap<PathBuf, Tile>, path: &Path) -> bool {
    media::kind_of(path) == Some(Kind::Pptx)
        && (media::needs_converter(path) || pictures.contains_key(path))
}

/// The converter a tile may run. PowerPoint opens a window on the
/// operator's screen for each deck, so browsing never drives it.
fn tile_converter(app: &App) -> Option<Converter> {
    app.core
        .converter
        .clone()
        .filter(|c| matches!(c, Converter::LibreOffice(_) | Converter::DeckCraft(_)))
}

/// A tile may run the converter. No deck render runs or waits, no other
/// tile converts and no live video plays.
fn gate_open(app: &App) -> bool {
    tile_converter(app).is_some()
        && program::renders(app) == (false, 0)
        && !app.explorer.converting
        && !app.live.video_playing()
}

/// Start the next tile picture in list order. A slide file that needs
/// the converter waits for the gate and the files behind it go first.
pub fn picture_next(app: &mut App) -> Task<Msg> {
    let settled = app.core.converter_checked && tile_converter(app).is_none();
    let v = &mut app.explorer;
    // With no converter a tile may run, a waiting slide tile keeps what it shows.
    if settled {
        v.queue.retain(|p| !gated(&v.pictures, p));
    }
    if v.loading.is_some() {
        return Task::none();
    }
    let open = gate_open(app);
    let cache = app.core.paths.asis_cache.clone();
    let v = &mut app.explorer;
    let Some(i) = v.queue.iter().position(|p| open || !gated(&v.pictures, p)) else {
        return Task::none();
    };
    let Some(path) = v.queue.remove(i) else {
        return Task::none();
    };
    let conv = if gated(&v.pictures, &path) {
        v.converting = true;
        tile_converter(app)
    } else {
        None
    };
    app.explorer.loading = Some(path.clone());
    workers::explorer_picture(path, conv, cache)
}

/// Runs after every message. A tile that waited for the gate starts once
/// a deck render ends or a live video stops on any path.
pub fn resume(app: &mut App) -> Task<Msg> {
    let v = &app.explorer;
    if v.loading.is_some() || v.queue.is_empty() || !gate_open(app) {
        return Task::none();
    }
    picture_next(app)
}

/// Whether a tile picture loads and how many wait.
pub fn loads(app: &App) -> (bool, usize) {
    (app.explorer.loading.is_some(), app.explorer.queue.len())
}

/// True while a tile render holds the converter.
pub fn converts(app: &App) -> bool {
    app.explorer.converting
}

/// The parsed first page of a slide tile under the live theme.
pub fn slide_scene(app: &App, path: &Path, slide: &Slide) -> Option<Arc<Scene>> {
    let theme = &app.live.theme;
    let key = theme.cache_key();
    let mut c = app.explorer.slide_text.lock().ok()?;
    if c.0 != key {
        *c = (key, HashMap::new());
    }
    let r = match c.1.get(path) {
        Some(r) => r.clone(),
        None => {
            let r = Arc::new(resolve(theme, &SlideContent::Styled(slide.clone()), None)?);
            c.1.insert(path.to_path_buf(), r.clone());
            r
        }
    };
    Some(super::present::still(
        theme,
        &app.live.bitmaps,
        Layer::Text(r),
        TILE_PX,
    ))
}

/// The file is a point of the open program. Its tile shows a mark.
pub fn in_program(app: &App, path: &Path) -> bool {
    app.program
        .deck
        .items()
        .iter()
        .any(|i| i.path() == Some(path))
}

/// The tile warns that only a converter shows this file and none was found.
pub fn needs_converter(app: &App, path: &Path) -> bool {
    media::needs_converter(path) && app.core.converter.is_none() && app.core.converter_checked
}

/// The muted line under the empty message. Only a folder that shows
/// nothing names its hidden files.
pub fn hidden_line(s: &Strings, l: &Listing) -> Option<String> {
    if !l.folders.is_empty() || !l.files.is_empty() {
        return None;
    }
    match l.other {
        0 => None,
        1 => Some(s.media_hidden_one.clone()),
        n => Some(s.media_hidden_fmt.replace("{}", &n.to_string())),
    }
}

/// How many folder rows and file tiles are built. Folders take the cap
/// first, so a folder of many folders never builds them all.
pub fn shown(l: &Listing) -> (usize, usize) {
    let folders = l.folders.len().min(MAX_TILES);
    (folders, l.files.len().min(MAX_TILES - folders))
}

/// The count line under the tiles when some entries are not drawn.
pub fn more_line(s: &Strings, l: &Listing) -> Option<String> {
    let (folders, files) = shown(l);
    let total = l.folders.len() + l.files.len();
    (total > folders + files).then(|| {
        s.media_more_fmt
            .replacen("{}", &(folders + files).to_string(), 1)
            .replacen("{}", &total.to_string(), 1)
    })
}

/// `t` cut from the left to at most `max` characters.
fn cut_left(t: &str, max: usize) -> String {
    let n = t.chars().count();
    if n <= max {
        return t.to_string();
    }
    let keep = max.saturating_sub(1);
    format!("…{}", t.chars().skip(n - keep).collect::<String>())
}

/// The parent name and the folder name of the path row, together at most
/// `max` characters with the " / " between them. The home folder reads
/// `home_label`. The name keeps its room first, so the parent is cut.
pub fn path_label(dir: &Path, home: &Path, home_label: &str, max: usize) -> (String, String) {
    let name_of = |p: &Path| {
        if p == home {
            home_label.to_string()
        } else {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string())
        }
    };
    let name = name_of(dir);
    let parent = dir.parent().map(name_of).unwrap_or_default();
    let n = name.chars().count();
    if n + 3 >= max || parent.is_empty() {
        return (String::new(), cut_left(&name, max));
    }
    let room = max - n - 3;
    let parent = if room < 2 {
        String::new()
    } else {
        cut_left(&parent, room)
    };
    (parent, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(folders: usize, files: usize, other: usize) -> Listing {
        Listing {
            folders: (0..folders)
                .map(|i| PathBuf::from(format!("d{i}")))
                .collect(),
            files: (0..files)
                .map(|i| PathBuf::from(format!("f{i}.jpg")))
                .collect(),
            other,
            modified: Vec::new(),
        }
    }

    #[test]
    fn the_hidden_line_shows_only_when_the_folder_shows_nothing() {
        let s = Strings::for_language(sda_core::i18n::Language::En);
        assert_eq!(hidden_line(&s, &listing(0, 0, 0)), None);
        assert_eq!(
            hidden_line(&s, &listing(0, 0, 1)),
            Some(s.media_hidden_one.clone())
        );
        assert_eq!(
            hidden_line(&s, &listing(0, 0, 3)),
            Some(s.media_hidden_fmt.replace("{}", "3"))
        );
        assert_eq!(hidden_line(&s, &listing(1, 0, 3)), None, "only sub folders");
        assert_eq!(hidden_line(&s, &listing(0, 1, 3)), None);
    }

    #[test]
    fn folders_take_the_cap_before_files() {
        assert_eq!(shown(&listing(0, 230, 0)), (0, 200));
        assert_eq!(shown(&listing(150, 100, 0)), (150, 50));
        assert_eq!(shown(&listing(230, 10, 0)), (200, 0));
        let s = Strings::for_language(sda_core::i18n::Language::En);
        let l = more_line(&s, &listing(150, 100, 0)).unwrap();
        assert!(l.contains("200") && l.contains("250"), "{l}");
    }

    #[test]
    fn the_count_line_shows_past_the_tile_limit() {
        let s = Strings::for_language(sda_core::i18n::Language::En);
        assert_eq!(more_line(&s, &listing(0, MAX_TILES, 0)), None);
        let l = more_line(&s, &listing(0, MAX_TILES + 1, 0)).unwrap();
        assert!(l.contains("200") && l.contains("201"), "{l}");
    }

    #[test]
    fn the_path_row_names_home_and_cuts_the_parent_from_the_left() {
        let home = Path::new("/Users/ana");
        let (p, n) = path_label(Path::new("/Users/ana/Church"), home, "Home", 40);
        assert_eq!((p.as_str(), n.as_str()), ("Home", "Church"));
        let (p, n) = path_label(home, home, "Home", 40);
        assert_eq!((p.as_str(), n.as_str()), ("Users", "Home"));
        let (p, n) = path_label(Path::new("/"), home, "Home", 40);
        assert_eq!((p.as_str(), n.as_str()), ("", "/"));
        let dir = Path::new("/a/a very long parent folder name/Sabbath");
        let (p, n) = path_label(dir, home, "Home", 20);
        assert_eq!(n, "Sabbath");
        assert!(p.starts_with('…') && p.ends_with("name"), "{p}");
        assert!(p.chars().count() + 3 + n.chars().count() <= 20);
        let (p, n) = path_label(
            Path::new("/x/a folder name that is far too long"),
            home,
            "Home",
            12,
        );
        assert_eq!(p, "");
        assert_eq!(n.chars().count(), 12);
        assert!(n.starts_with('…') && n.ends_with("long"));
    }
}
