//! The media explorer of the Program tab. Folder reads run off the UI
//! thread and come back as `ExplorerMsg::Listed`.

use crate::app::App;
use crate::msg::{ExplorerMsg, Msg};
use crate::state::program;
use crate::workers;
use iced::Task;
use iced::widget;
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
