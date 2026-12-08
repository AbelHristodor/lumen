//! The media explorer of the Program tab. Folder reads run off the UI
//! thread and come back as `ExplorerMsg::Listed`.

use crate::app::App;
use crate::msg::{ExplorerMsg, Msg};
use crate::state::program;
use crate::workers;
use iced::Task;
use iced::widget;
use sda_core::i18n::Strings;
use sda_core::library;
use sda_core::media::{self, Listing};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const MAX_TILES: usize = 200;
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
    /// Empty until the Program tab first opens.
    pub dir: PathBuf,
    pub body: Body,
    /// Name of the folder shown in place of a saved folder that is gone.
    pub gone: Option<String>,
    /// Counts folder requests. A result with another number is dropped.
    pub seq: u64,
    /// The last added file and when. Guards a double click.
    pub last_add: Option<(PathBuf, Instant)>,
    pub scroll: widget::Id,
    // Task 7 adds the tile pictures.
}

impl Default for ExplorerState {
    fn default() -> Self {
        ExplorerState {
            dir: PathBuf::new(),
            body: Body::default(),
            gone: None,
            seq: 0,
            last_add: None,
            scroll: widget::Id::new("explorer"),
        }
    }
}

/// Runs when the Program tab opens. The first time it picks the start folder.
pub fn opened(app: &mut App) -> Task<Msg> {
    let v = &mut app.explorer;
    if v.dir.as_os_str().is_empty() {
        let saved = app.core.cfg.media_dir.as_deref().map(Path::new);
        let (dir, gone) = media::start_dir(saved, &library::home_dir());
        v.gone = gone.then(|| {
            dir.file_name()
                .unwrap_or(dir.as_os_str())
                .to_string_lossy()
                .into_owned()
        });
        v.dir = dir;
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
    // A dropped or typed path may name a file.
    let dir = match dir.parent() {
        Some(p) if dir.is_file() => p.to_path_buf(),
        _ => dir,
    };
    app.core.cfg.media_dir = Some(dir.to_string_lossy().into_owned());
    app.core.save_cfg();
    let v = &mut app.explorer;
    v.dir = dir;
    v.gone = None;
    v.body = Body::Opening;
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
        ExplorerMsg::Refresh => return refresh(app),
        ExplorerMsg::Listed(seq, r) => {
            if seq != app.explorer.seq {
                return Task::none();
            }
            app.explorer.body = match r {
                Ok(l) => Body::Listed(l),
                Err(e) => {
                    log::warn!("reading {} failed: {e}", app.explorer.dir.display());
                    Body::Unreadable
                }
            };
        }
        ExplorerMsg::Add(path) => {
            if media::kind_of(&path).is_none() {
                return Task::none();
            }
            let now = Instant::now();
            if let Some((p, t)) = &app.explorer.last_add
                && *p == path
                && now.duration_since(*t) < DOUBLE_CLICK
            {
                return Task::none();
            }
            if !path.is_file() {
                return refresh(app);
            }
            app.explorer.last_add = Some((path.clone(), now));
            return program::add(app, vec![path]);
        }
        ExplorerMsg::Pictured(..) => {}
    }
    Task::none()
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

/// The count line under the tiles when some are not drawn.
pub fn more_line(s: &Strings, l: &Listing) -> Option<String> {
    (l.files.len() > MAX_TILES).then(|| {
        s.media_more_fmt
            .replacen("{}", &MAX_TILES.to_string(), 1)
            .replacen("{}", &l.files.len().to_string(), 1)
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
