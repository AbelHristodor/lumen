//! The Hymnals dialog and the current library of the Hymns tab.

use crate::app::App;
use crate::msg::{HymnalsMsg, Msg, Tab};
use crate::state::present;
use crate::workers;
use iced::Task;
use sda_core::accompaniment;
use sda_core::hymnal::HymnalInfo;
use sda_core::library::{self, Library};
use sda_core::refresh;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The Hymnals dialog. The same fields the Bibles dialog keeps.
#[derive(Debug, Default)]
pub struct HymnalsState {
    pub open: bool,
    pub filter: String,
    /// The catalog, loaded when the dialog first opens.
    pub index: Vec<HymnalInfo>,
    /// Code of the hymnal that downloads, or `index` while the catalog loads.
    pub busy: Option<String>,
    pub error: Option<String>,
    /// The catalog has hymnals the dialog has not shown yet. Opening the
    /// dialog clears it.
    pub news: bool,
    /// The one accompaniment that downloads for a play.
    pub fetch: Option<Fetch>,
    /// Bumped by every fetch. A result with an older number plays nothing.
    pub fetch_seq: u64,
    /// The code, the file name and the reason of the last failed fetch.
    pub fetch_failed: Option<(String, String, String)>,
    /// The one Download all run across every hymnal.
    pub run: Option<Run>,
    /// Bumped by every run. A message with an older number counts nothing.
    pub run_seq: u64,
    /// The code and the failed file count of the last run with failures.
    pub run_failed: Option<(String, usize)>,
    /// The code whose accompaniments the dialog asks to remove.
    pub remove_ask: Option<String>,
}

/// A Download all run of one hymnal.
#[derive(Debug)]
pub struct Run {
    pub code: String,
    pub seq: u64,
    pub done: usize,
    /// The files that were missing when the run started.
    pub total: usize,
    pub stop: Arc<AtomicBool>,
}

/// Stop and forget the run of `code`, if one goes.
fn cancel_run(app: &mut App, code: &str) {
    if let Some(r) = app.hymnals.run.take_if(|r| r.code == code) {
        r.stop.store(true, Ordering::Relaxed);
    }
}

/// An accompaniment that downloads and plays once it is on disk.
#[derive(Debug)]
pub struct Fetch {
    pub code: String,
    pub name: String,
    /// The name the music slot shows.
    pub title: String,
    pub seq: u64,
    pub done: u64,
    pub total: u64,
    pub stop: Arc<AtomicBool>,
}

impl Fetch {
    /// Ask the worker to stop. Its result then plays nothing.
    fn cancel(self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Save the library list, rebuild the index and load the accompaniments.
fn libraries_changed(app: &mut App) -> Task<Msg> {
    app.core.save_cfg();
    app.status.library = app.core.strings.status_indexing.clone();
    Task::batch([
        workers::reindex(&mut app.core),
        workers::accompaniments(&app.core),
    ])
}

/// What the Play accompaniment button of one hymn can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accompaniment {
    /// The hymn has none, as every hymn of a user folder.
    Absent,
    /// The index lists one and its file is not on disk.
    NotOnDisk,
    OnDisk(PathBuf),
}

/// The hymnal code and the file name of the accompaniment of the hymn at
/// `path` of the library named `library`, when its index lists one.
fn key<'a>(app: &'a App, library: &str, path: &Path) -> Option<(&'a str, String)> {
    let code = app
        .core
        .cfg
        .libraries
        .iter()
        .find(|l| l.name == library)?
        .code
        .as_deref()?;
    let name = accompaniment::stem(path)?;
    app.core
        .accompaniments
        .get(code)?
        .index
        .bytes(&name)
        .map(|_| (code, name))
}

/// The accompaniment of the hymn at `path` of the library named `library`.
pub fn accompaniment(app: &App, library: &str, path: &Path) -> Accompaniment {
    let Some((code, name)) = key(app, library, path) else {
        return Accompaniment::Absent;
    };
    if app.core.accompaniments[code].on_disk.contains(&name) {
        Accompaniment::OnDisk(accompaniment::file_path(
            &app.core.paths.accompaniments_dir,
            code,
            &name,
        ))
    } else {
        Accompaniment::NotOnDisk
    }
}

/// The running fetch of the accompaniment of this hymn.
pub fn fetching<'a>(app: &'a App, library: &str, path: &Path) -> Option<&'a Fetch> {
    let (code, name) = key(app, library, path)?;
    app.hymnals
        .fetch
        .as_ref()
        .filter(|f| f.code == code && f.name == name)
}

/// Why the last fetch or the last open of the accompaniment of this hymn
/// failed.
pub fn failure<'a>(app: &'a App, library: &str, path: &Path) -> Option<&'a str> {
    let (code, name) = key(app, library, path)?;
    if let Some((c, n, e)) = &app.hymnals.fetch_failed
        && *c == code
        && *n == name
    {
        return Some(e);
    }
    let file = accompaniment::file_path(&app.core.paths.accompaniments_dir, code, &name);
    match &app.program.music_error {
        Some((p, e)) if *p == file => Some(e),
        _ => None,
    }
}

/// Play the accompaniment of a hymn in the music slot under its number and
/// title. A file not on disk downloads first and plays when it lands. A
/// press on the hymn that downloads cancels it. Any other press wins over
/// a running fetch. Nothing else changes.
pub fn play_accompaniment(
    app: &mut App,
    library: &str,
    path: &Path,
    number: Option<&str>,
    title: &str,
) -> Task<Msg> {
    let Some((code, name)) = key(app, library, path).map(|(c, n)| (c.to_string(), n)) else {
        return Task::none();
    };
    let answer = accompaniment(app, library, path);
    let h = &mut app.hymnals;
    h.fetch_failed = None;
    if let Some(f) = h.fetch.take() {
        let same = f.code == code && f.name == name;
        f.cancel();
        if same {
            return Task::none();
        }
    }
    let title = match number {
        Some(n) => format!("{n} {title}"),
        None => title.to_string(),
    };
    match answer {
        Accompaniment::OnDisk(file) => super::program::play_sound(app, title, file),
        Accompaniment::NotOnDisk => {
            let total = app.core.accompaniments[&code]
                .index
                .bytes(&name)
                .unwrap_or_default();
            h.fetch_seq += 1;
            let stop = Arc::new(AtomicBool::new(false));
            h.fetch = Some(Fetch {
                code: code.clone(),
                name: name.clone(),
                title,
                seq: h.fetch_seq,
                done: 0,
                total,
                stop: stop.clone(),
            });
            workers::accompaniment_fetch(
                h.fetch_seq,
                app.core.cfg.accompaniments_url.clone(),
                code,
                accompaniment::File { name, bytes: total },
                app.core.paths.accompaniments_dir.clone(),
                stop,
            )
        }
        Accompaniment::Absent => Task::none(),
    }
}

/// Add a downloaded hymnal. One with the same code is replaced. Hymnals
/// stay ahead of the user folders. A user folder with the name of the
/// hymnal gets a new name, so every library name stays unique. A library
/// with no code is ignored.
fn add_library(app: &mut App, lib: Library) -> Task<Msg> {
    if lib.code.is_none() {
        return Task::none();
    }
    let cfg = &mut app.core.cfg;
    cfg.libraries.retain(|l| l.code != lib.code);
    for at in 0..cfg.libraries.len() {
        let folder = &cfg.libraries[at];
        if folder.code.is_some() || folder.name != lib.name {
            continue;
        }
        let renamed = library::unique_name(&cfg.libraries, &lib.name);
        if cfg.hymnal.as_deref() == Some(cfg.libraries[at].name.as_str()) {
            cfg.hymnal = Some(renamed.clone());
        }
        cfg.libraries[at].name = renamed;
    }
    let libraries = &mut cfg.libraries;
    let at = libraries
        .iter()
        .position(|l| l.code.is_none())
        .unwrap_or(libraries.len());
    libraries.insert(at, lib);
    libraries_changed(app)
}

pub fn update(app: &mut App, msg: HymnalsMsg) -> Task<Msg> {
    let dir = app.core.paths.hymnals_dir.clone();
    let base = app.core.cfg.hymnals_url.clone();
    match msg {
        HymnalsMsg::Pick(name) => {
            let known = app
                .core
                .cfg
                .libraries
                .iter()
                .any(|l| l.enabled && l.name == name);
            if !known {
                return Task::none();
            }
            app.core.cfg.hymnal = Some(name);
            app.core.save_cfg();
            present::run_search(app);
        }
        HymnalsMsg::Only(on) => {
            app.core.cfg.hymnal_only = on;
            app.core.save_cfg();
            present::run_search(app);
        }
        HymnalsMsg::Open => {
            app.hymnals.news = false;
            app.tab = Tab::Hymns;
            app.hymnals.open = true;
            app.hymnals.error = None;
            if app.hymnals.index.is_empty() && app.hymnals.busy.is_none() {
                app.hymnals.busy = Some("index".into());
                return workers::hymnal_index(base, dir);
            }
        }
        HymnalsMsg::Close => close(app),
        HymnalsMsg::AccompanimentsDownload(code) => {
            let Some(set) = app.core.accompaniments.get(&code) else {
                return Task::none();
            };
            if app.hymnals.run.is_some() {
                return Task::none();
            }
            let files = accompaniment::missing(set);
            let h = &mut app.hymnals;
            h.run_failed = None;
            h.run_seq += 1;
            let stop = Arc::new(AtomicBool::new(false));
            h.run = Some(Run {
                code: code.clone(),
                seq: h.run_seq,
                done: 0,
                total: files.len(),
                stop: stop.clone(),
            });
            return workers::accompaniments_download(
                h.run_seq,
                app.core.cfg.accompaniments_url.clone(),
                code,
                files,
                app.core.paths.accompaniments_dir.clone(),
                stop,
            );
        }
        HymnalsMsg::AccompanimentsCancel => {
            if let Some(r) = app.hymnals.run.take() {
                r.stop.store(true, Ordering::Relaxed);
            }
        }
        HymnalsMsg::AccompanimentsLanded(seq, code, name) => {
            if let Some(set) = app.core.accompaniments.get_mut(&code) {
                set.on_disk.insert(name);
            }
            if let Some(r) = app.hymnals.run.as_mut().filter(|r| r.seq == seq) {
                r.done += 1;
            }
        }
        HymnalsMsg::AccompanimentsDone(seq, code, failed) => {
            if app.hymnals.run.take_if(|r| r.seq == seq).is_some() {
                app.hymnals.run_failed = (failed > 0).then_some((code, failed));
            }
        }
        HymnalsMsg::AccompanimentsRemoveAsk(code) => app.hymnals.remove_ask = Some(code),
        HymnalsMsg::AccompanimentsRemoveKeep => app.hymnals.remove_ask = None,
        HymnalsMsg::AccompanimentsRemove(code) => {
            app.hymnals.remove_ask = None;
            cancel_run(app, &code);
            accompaniment::remove_files(&app.core.paths.accompaniments_dir, &code);
            if let Some(set) = app.core.accompaniments.get_mut(&code) {
                set.on_disk.clear();
            }
        }
        HymnalsMsg::News(news) => app.hymnals.news = news,
        HymnalsMsg::Accompaniments(sets) => {
            // A worker that started before a remove may still bring the removed code.
            let libraries = &app.core.cfg.libraries;
            app.core.accompaniments = sets
                .into_iter()
                .filter(|s| {
                    libraries
                        .iter()
                        .any(|l| l.code.as_ref() == Some(&s.index.code))
                })
                .map(|s| (s.index.code.clone(), s))
                .collect();
        }
        HymnalsMsg::AccompanimentProgress(seq, bytes) => {
            if let Some(f) = app.hymnals.fetch.as_mut().filter(|f| f.seq == seq) {
                f.done = bytes;
            }
        }
        HymnalsMsg::AccompanimentFetched(seq, code, name, r) => {
            if r.is_ok()
                && let Some(set) = app.core.accompaniments.get_mut(&code)
            {
                set.on_disk.insert(name.clone());
            }
            let Some(f) = app.hymnals.fetch.take_if(|f| f.seq == seq) else {
                return Task::none();
            };
            match r {
                Ok(()) => {
                    let file =
                        accompaniment::file_path(&app.core.paths.accompaniments_dir, &code, &name);
                    return super::program::play_sound(app, f.title, file);
                }
                Err(e) => {
                    log::warn!("accompaniment {code}/{name} failed: {e}");
                    app.hymnals.fetch_failed = Some((code, name, e));
                }
            }
        }
        HymnalsMsg::Filter(text) => app.hymnals.filter = text,
        HymnalsMsg::Download(code) => {
            // A running sync owns the hymnal folders.
            if app.status.sync_busy {
                return Task::none();
            }
            let info = app.hymnals.index.iter().find(|h| h.code == code).cloned();
            if let (Some(info), None) = (info, &app.hymnals.busy) {
                app.hymnals.error = None;
                app.hymnals.busy = Some(code);
                return workers::hymnal_download(base, info, dir);
            }
        }
        HymnalsMsg::Remove(code) => {
            if app.status.sync_busy || app.hymnals.busy.is_some() {
                return Task::none();
            }
            let libraries = &mut app.core.cfg.libraries;
            let found = libraries
                .iter()
                .position(|l| l.code.as_deref() == Some(code.as_str()));
            if let Some(at) = found {
                let lib = libraries.remove(at);
                refresh::remove(&lib);
                if let Some(f) = app.hymnals.fetch.take_if(|f| f.code == code) {
                    f.cancel();
                }
                cancel_run(app, &code);
                accompaniment::remove(&app.core.paths.accompaniments_dir, &code);
                app.core.accompaniments.remove(&code);
                if app.core.cfg.hymnal.as_deref() == Some(lib.name.as_str()) {
                    app.core.cfg.hymnal = None;
                }
                return libraries_changed(app);
            }
        }
        HymnalsMsg::IndexLoaded(r) => {
            app.hymnals.busy = None;
            match r {
                Ok(mut index) => {
                    // The dialog groups rows by runs of one language.
                    index.sort_by(|a, b| a.language.cmp(&b.language));
                    app.hymnals.index = index;
                }
                Err(e) => app.hymnals.error = Some(e),
            }
        }
        HymnalsMsg::Downloaded(r) => {
            app.hymnals.busy = None;
            match r {
                Ok(lib) => return add_library(app, lib),
                Err(e) => app.hymnals.error = Some(e),
            }
        }
        HymnalsMsg::Seeded(r) => {
            // A first run ends here, so the boot sync is over.
            app.status.sync_busy = false;
            match r {
                Ok(Some(lib)) => return add_library(app, lib),
                Ok(None) => {}
                Err(e) => {
                    let reason = sda_core::sync::short_reason(&e);
                    app.status.library = app
                        .core
                        .strings
                        .status_sync_failed_fmt
                        .replace("{}", &reason);
                    app.status.library_error = true;
                    app.status.library_detail = Some(e);
                }
            }
        }
    }
    Task::none()
}

/// Close the dialog and forget its filter.
pub fn close(app: &mut App) {
    app.hymnals.open = false;
    app.hymnals.filter.clear();
    app.hymnals.run_failed = None;
    app.hymnals.remove_ask = None;
}
